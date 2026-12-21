use crate::gemini::{
    classify_cli_failure, extract_json_object, run_agy_print_command, strip_code_fences,
    BusinessContext, BusinessContextImage,
};
use crate::image_fetch::encode_base64;
use crate::image_gen::{
    generate_images_batch_with_callback, ImagePromptInput, ImageSettings,
};
use image::imageops::FilterType;
use image::{GenericImageView, ImageFormat, Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use futures_util::future::join_all;
use tokio::sync::Semaphore;

// ---------- Domain Types & Built-in Presets ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsMode {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub style_prompt: String,
    #[serde(default)]
    pub system_rules: String,
    #[serde(default = "default_ref_strategy")]
    pub ref_strategy: String,
    #[serde(default = "default_text_mode")]
    pub default_text_mode: String,
    #[serde(default = "default_slide_count")]
    pub default_slides: usize,
    #[serde(default = "default_spec_id")]
    pub default_spec_id: String,
    #[serde(default = "default_overlay_theme")]
    pub overlay_theme: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsSpec {
    pub id: String,
    pub name: String,
    pub aspect_ratio: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct CardNewsConfig {
    #[serde(default)]
    pub custom_modes: Vec<CardNewsMode>,
    #[serde(default)]
    pub custom_specs: Vec<CardNewsSpec>,
    #[serde(default)]
    pub hidden_builtin_modes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsConfigResponse {
    pub modes: Vec<CardNewsMode>,
    pub specs: Vec<CardNewsSpec>,
    #[serde(default)]
    pub hidden_builtin_modes: Vec<String>,
    #[serde(default)]
    pub has_builtin_overrides: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct StyleBible {
    #[serde(default, deserialize_with = "de_null_default")]
    pub art_style: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub color_palette: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub lighting_mood: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub character_sheet: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub composition_rule: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub negative_rules: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeckRefImage {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub label: String,
}

fn default_bubble_kind() -> String {
    "speech".to_string()
}

fn default_slide_layout() -> String {
    "single".to_string()
}

fn default_layout_mode() -> String {
    "single".to_string()
}

fn default_fit_status() -> String {
    "ok".to_string()
}

fn default_one_usize() -> usize {
    1
}

fn de_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + serde::Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn parse_usize_from_str(raw: &str) -> Option<usize> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(v) = trimmed.parse::<usize>() {
        return Some(v);
    }
    let digits: String = trimmed
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<usize>().ok()
    }
}

fn de_flexible_usize<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Some(val) = Option::<Value>::deserialize(deserializer)? else {
        return Ok(0);
    };
    match val {
        Value::Null => Ok(0),
        Value::Number(n) => Ok(n
            .as_u64()
            .or_else(|| n.as_f64().map(|f| f.max(0.0).round() as u64))
            .unwrap_or(0) as usize),
        Value::String(s) => Ok(parse_usize_from_str(&s).unwrap_or(0)),
        _ => Ok(0),
    }
}

fn de_flexible_opt_usize<'de, D>(deserializer: D) -> Result<Option<usize>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let Some(val) = Option::<Value>::deserialize(deserializer)? else {
        return Ok(None);
    };
    match val {
        Value::Null => Ok(None),
        Value::Number(n) => Ok(n
            .as_u64()
            .or_else(|| {
                n.as_f64()
                    .filter(|f| *f >= 0.0)
                    .map(|f| f.round() as u64)
            })
            .map(|v| v as usize)),
        Value::String(s) => Ok(parse_usize_from_str(&s)),
        _ => Ok(None),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SpeechBubble {
    #[serde(default, deserialize_with = "de_null_default")]
    pub speaker: String,
    #[serde(default = "default_bubble_kind", deserialize_with = "de_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub text: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub position: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SlidePanel {
    #[serde(default, deserialize_with = "de_null_default")]
    pub camera_shot: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub scene_action: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub visual_prompt: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub headline: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub body_text: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub speech_bubbles: Vec<SpeechBubble>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoryFitDiagnosis {
    #[serde(default = "default_fit_status", deserialize_with = "de_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "de_flexible_usize")]
    pub estimated_cuts: usize,
    #[serde(default, deserialize_with = "de_flexible_usize")]
    pub planned_cuts: usize,
    #[serde(default = "default_one_usize", deserialize_with = "de_flexible_usize")]
    pub recommended_parts: usize,
    #[serde(default, deserialize_with = "de_null_default")]
    pub warning: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub reason: String,
}

impl Default for StoryFitDiagnosis {
    fn default() -> Self {
        Self {
            status: default_fit_status(),
            estimated_cuts: 0,
            planned_cuts: 0,
            recommended_parts: 1,
            warning: String::new(),
            reason: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct CardSlide {
    #[serde(default, deserialize_with = "de_flexible_usize")]
    pub index: usize,
    #[serde(default, deserialize_with = "de_null_default")]
    pub role: String,
    #[serde(default = "default_slide_layout", deserialize_with = "de_null_default")]
    pub layout: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub panel_style: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub panels: Vec<SlidePanel>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub headline: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub body_text: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub speech_bubble: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub speech_bubbles: Vec<SpeechBubble>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub camera_shot: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub scene_action: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub delta_from_prev: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub visual_prompt: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub continuity_note: String,
    #[serde(default, deserialize_with = "de_flexible_opt_usize")]
    pub biz_ref_index: Option<usize>,
    #[serde(default, deserialize_with = "de_flexible_opt_usize")]
    pub deck_ref_index: Option<usize>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub anchor_label: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub scene_continuity: String,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub generation_mode: Option<String>,
    #[serde(default)]
    pub qc_status: Option<String>,
    #[serde(default)]
    pub qc_note: Option<String>,
}

impl CardSlide {
    pub fn is_split_2cut(&self) -> bool {
        self.layout == "split_2v" && self.panels.len() >= 2
    }

    pub fn is_same_scene(&self) -> bool {
        self.index > 0 && self.scene_continuity.trim().eq_ignore_ascii_case("same_scene")
    }

    pub fn cut_count(&self) -> usize {
        if self.is_split_2cut() {
            2
        } else {
            1
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SlideReview {
    pub index: usize,
    pub status: String,
    #[serde(default)]
    pub issue: String,
    #[serde(default)]
    pub fix_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsistencyReport {
    pub overall_score: u8,
    pub style_score: u8,
    pub continuity_score: u8,
    #[serde(default)]
    pub progression_score: u8,
    pub readability_score: u8,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub contact_sheet_path: Option<String>,
    #[serde(default)]
    pub slide_reviews: Vec<SlideReview>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsUploadRecord {
    pub platform: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub target_url: Option<String>,
    #[serde(default)]
    pub post_url: Option<String>,
    pub uploaded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsDeck {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub topic: String,
    pub mode_id: String,
    pub spec_id: String,
    #[serde(default = "default_text_mode")]
    pub text_mode: String,
    #[serde(default = "default_ref_strategy")]
    pub ref_strategy: String,
    #[serde(default = "default_overlay_theme")]
    pub overlay_theme: String,
    #[serde(default = "default_layout_mode")]
    pub layout_mode: String,
    #[serde(default)]
    pub enrich_story: bool,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub ref_images: Vec<DeckRefImage>,
    #[serde(default)]
    pub style_bible: StyleBible,
    #[serde(default)]
    pub slides: Vec<CardSlide>,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: Vec<String>,
    #[serde(default)]
    pub consistency: Option<ConsistencyReport>,
    #[serde(default)]
    pub story_fit: Option<StoryFitDiagnosis>,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub series_title: Option<String>,
    #[serde(default)]
    pub part_number: Option<usize>,
    #[serde(default)]
    pub total_parts: Option<usize>,
    #[serde(default)]
    pub parent_deck_id: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub sequel_recap: String,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub uploads: Vec<CardNewsUploadRecord>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeriesPartContext {
    pub part_number: usize,
    pub total_parts: usize,
    #[serde(default)]
    pub is_sequel: bool,
    #[serde(default)]
    pub part_title: String,
    #[serde(default)]
    pub part_summary: String,
    #[serde(default)]
    pub prev_part_ending: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub prev_story_recap: String,
    #[serde(default)]
    pub next_part_hook: String,
    #[serde(default)]
    pub shared_style_bible: Option<StyleBible>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanCardNewsRequest {
    pub topic: String,
    pub mode_id: String,
    pub spec_id: String,
    #[serde(default = "default_slide_count")]
    pub slide_count: usize,
    #[serde(default = "default_layout_mode")]
    pub layout_mode: String,
    #[serde(default)]
    pub enrich_story: bool,
    #[serde(default)]
    pub text_mode: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub deck_ref_images: Vec<BusinessContextImage>,
    #[serde(default)]
    pub extra_instructions: Option<String>,
    #[serde(default)]
    pub part_context: Option<SeriesPartContext>,
    #[serde(default)]
    pub quality_directives: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanCardNewsResponse {
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub style_bible: StyleBible,
    #[serde(default, deserialize_with = "de_null_default")]
    pub slides: Vec<CardSlide>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub caption: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub hashtags: Vec<String>,
    #[serde(default)]
    pub story_fit: Option<StoryFitDiagnosis>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SplitSeriesRequest {
    pub topic: String,
    pub mode_id: String,
    pub spec_id: String,
    #[serde(default = "default_slide_count")]
    pub slides_per_part: usize,
    #[serde(default = "default_layout_mode")]
    pub layout_mode: String,
    #[serde(default)]
    pub enrich_story: bool,
    #[serde(default)]
    pub part_count: Option<usize>,
    #[serde(default)]
    pub text_mode: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub deck_ref_images: Vec<BusinessContextImage>,
    #[serde(default)]
    pub start_part_number: Option<usize>,
    #[serde(default)]
    pub existing_series_id: Option<String>,
    #[serde(default)]
    pub existing_series_title: Option<String>,
    #[serde(default)]
    pub is_sequel: bool,
    #[serde(default)]
    pub prev_part_ending: Option<String>,
    #[serde(default)]
    pub prev_story_recap: Option<String>,
    #[serde(default)]
    pub shared_style_bible: Option<StyleBible>,
    #[serde(default)]
    pub quality_directives: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeriesPartOutline {
    #[serde(default = "default_one_usize", deserialize_with = "de_flexible_usize")]
    pub part_number: usize,
    #[serde(default, deserialize_with = "de_null_default")]
    pub part_title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub part_summary: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub prev_part_ending: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub next_part_hook: String,
    #[serde(default = "default_slide_count", deserialize_with = "de_flexible_usize")]
    pub slide_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SeriesBlueprintResponse {
    #[serde(default, deserialize_with = "de_null_default")]
    pub series_title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub style_bible: StyleBible,
    #[serde(default, deserialize_with = "de_null_default")]
    pub parts: Vec<SeriesPartOutline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitSeriesPartResult {
    pub part_number: usize,
    pub total_parts: usize,
    pub part_title: String,
    pub part_summary: String,
    pub plan: PlanCardNewsResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitSeriesResponse {
    pub series_id: String,
    pub series_title: String,
    pub style_bible: StyleBible,
    pub parts: Vec<SplitSeriesPartResult>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeriesSplitProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateCardSlidesRequest {
    pub deck_id: String,
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    pub spec: CardNewsSpec,
    #[serde(default)]
    pub mode_id: String,
    #[serde(default)]
    pub mode_style_prompt: String,
    #[serde(default = "default_overlay_theme")]
    pub overlay_theme: String,
    #[serde(default = "default_text_mode")]
    pub text_mode: String,
    #[serde(default = "default_ref_strategy")]
    pub ref_strategy: String,
    pub style_bible: StyleBible,
    pub slides: Vec<CardSlide>,
    #[serde(default)]
    pub biz_ref_paths: Vec<String>,
    #[serde(default)]
    pub deck_ref_paths: Vec<String>,
    #[serde(default)]
    pub target_indices: Vec<usize>,
    #[serde(default)]
    pub fix_hints: HashMap<usize, String>,
    #[serde(default)]
    pub edit_from_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardSlideGeneratedItem {
    pub index: usize,
    pub image_path: String,
    pub provider: String,
    pub model: String,
    pub generation_mode: String,
    pub width: u32,
    pub height: u32,
    pub thumb_data_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardSlideProgress {
    pub deck_id: String,
    pub slide_index: usize,
    pub completed: usize,
    pub total: usize,
    pub stage: String,
    pub message: String,
    pub image_path: Option<String>,
    pub thumb_data_url: Option<String>,
    pub generation_mode: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftCardNewsModeRequest {
    pub idea: String,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsModeDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub style_prompt: String,
    #[serde(default)]
    pub system_rules: String,
    #[serde(default = "default_ref_strategy")]
    pub ref_strategy: String,
    #[serde(default = "default_text_mode")]
    pub default_text_mode: String,
    #[serde(default = "default_slide_count")]
    pub default_slides: usize,
    #[serde(default = "default_spec_id")]
    pub default_spec_id: String,
    #[serde(default = "default_overlay_theme")]
    pub overlay_theme: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportFilePayload {
    pub filename: String,
    #[serde(default)]
    pub data_url: Option<String>,
    #[serde(default)]
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub export_dir: String,
    pub file_count: usize,
    pub files: Vec<String>,
}

fn default_ref_strategy() -> String {
    "anchor_lock".to_string()
}

fn default_text_mode() -> String {
    "ai_render".to_string()
}

fn default_slide_count() -> usize {
    6
}

fn default_spec_id() -> String {
    "ig_4_5".to_string()
}

fn default_overlay_theme() -> String {
    "editorial".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeFormat {
    Comic,
    EditorialInfo,
    MagazinePhoto,
    ChecklistTips,
}

pub fn classify_mode_format(
    mode_id: &str,
    ref_strategy: &str,
    overlay_theme: &str,
    layout_mode: &str,
) -> ModeFormat {
    if normalize_layout_mode(layout_mode) == "webtoon_2cut" {
        return ModeFormat::Comic;
    }
    match mode_id.trim() {
        "swipe_comic" => ModeFormat::Comic,
        "info_card" => ModeFormat::EditorialInfo,
        "magazine_photo" => ModeFormat::MagazinePhoto,
        "checklist_tips" => ModeFormat::ChecklistTips,
        _ => {
            if ref_strategy.trim() == "hybrid_chain" || overlay_theme.trim() == "comic_strip" {
                ModeFormat::Comic
            } else if ref_strategy.trim() == "business_anchor"
                || overlay_theme.trim() == "magazine"
            {
                ModeFormat::MagazinePhoto
            } else if overlay_theme.trim() == "bold_card" {
                ModeFormat::ChecklistTips
            } else {
                ModeFormat::EditorialInfo
            }
        }
    }
}

pub fn builtin_modes() -> Vec<CardNewsMode> {
    vec![
        CardNewsMode {
            id: "info_card".to_string(),
            name: "정보형 카드뉴스".to_string(),
            description: "에디토리얼 그래픽·인포그래픽 메타포 · 핵심 인사이트 요약".to_string(),
            builtin: true,
            style_prompt: "modern Korean editorial graphic design, refined minimalist 3D/studio object visual metaphors, clean negative space, soft diffused studio lighting, cohesive brand palette".to_string(),
            system_rules: "정보형 에디토리얼 카드뉴스 구성 (만화/웹툰/인스타툰/캐릭터 상황극 절대 금지): 모던 에디토리얼 그래픽 디자인, 미니멀 3D/아이소메트릭 오브제 또는 감각적 스튜디오 소품 연출을 사용하세요. 1장은 시선을 끄는 핵심 키워드 표지, 2장은 문제 제기/맥락, 3~(N-1)장은 장마다 하나의 구체적 데이터·인사이트·원리를 상징하는 정제된 사물·도형·그래픽 메타포, 마지막 장은 핵심 요약과 저장 유도(CTA)로 구성하세요. 말풍선이나 만화 캐릭터 대사극 대신 간결한 정보 헤드라인과 정돈된 본문 카피로 작성하세요.".to_string(),
            ref_strategy: "anchor_lock".to_string(),
            default_text_mode: "ai_render".to_string(),
            default_slides: 6,
            default_spec_id: "ig_4_5".to_string(),
            overlay_theme: "editorial".to_string(),
        },
        CardNewsMode {
            id: "swipe_comic".to_string(),
            name: "넘겨보는 만화 · 인스타툰".to_string(),
            description: "고정 캐릭터 시트 + 기승전결 연속 컷 + 말풍선/상황극".to_string(),
            builtin: true,
            style_prompt: "warm expressive Korean Instagram webtoon illustration, clean ink outlines, soft cel shading, expressive character acting, cozy pastel color palette".to_string(),
            system_rules: "넘겨보는 1컷-1장 인스타툰 구성: 모든 컷에 동일한 주인공(character_sheet에 머리·표정·복장·소품을 구체적으로 고정)이 등장하되, 매 컷마다 사건이 시간순으로 전개되어야 합니다(기: 일상/상황 도입 → 승: 갈등/발견 → 전: 반전/행동/해결 시도 → 결: 여운/공감 마무리). 절대 1컷(표지)과 같은 정면 포즈를 반복하지 말고 매 컷 카메라 앵글과 행동, 배경 디테일을 명확히 바꾸세요.".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            default_text_mode: "ai_render".to_string(),
            default_slides: 6,
            default_spec_id: "ig_4_5".to_string(),
            overlay_theme: "comic_strip".to_string(),
        },
        CardNewsMode {
            id: "magazine_photo".to_string(),
            name: "감성 매거진 · 업체 홍보".to_string(),
            description: "35mm 실사 에디토리얼 포토 · 공간/메뉴/브랜드 무드".to_string(),
            builtin: true,
            style_prompt: "authentic 35mm editorial lifestyle photography, Kinfolk and Magazine B aesthetic, natural window daylight, shallow depth of field, rich tactile textures".to_string(),
            system_rules: "감성 매거진·로컬 브랜드 홍보 구성 (일러스트/만화/캐릭터/말풍선 절대 금지): Kinfolk·Magazine B 감성의 실제 35mm 필름·DSLR 에디토리얼 사진 화풍과 자연광, 촉각적 질감으로 구성하세요. 업체의 실제 사진과 기초자료를 바탕으로 공간 외관/시그니처 첫인상(표지) → 시그니처 디테일 매크로 클로즈업 → 즐기는 순간/라이프스타일 컷 → 공간 무드 와이드 컷 → 방문/이용 팁(마무리) 순으로 시선 흐름을 설계하세요. 톤과 색감은 통일하되 매 장 피사체 거리와 앵글이 달라야 합니다.".to_string(),
            ref_strategy: "business_anchor".to_string(),
            default_text_mode: "ai_render".to_string(),
            default_slides: 5,
            default_spec_id: "ig_4_5".to_string(),
            overlay_theme: "magazine".to_string(),
        },
        CardNewsMode {
            id: "checklist_tips".to_string(),
            name: "체크리스트 · 비교/꿀팁".to_string(),
            description: "O/X · Before-After · 고대비 실전 체크 가이드".to_string(),
            builtin: true,
            style_prompt: "crisp high-contrast overhead flat-lay and clean studio object comparison photography, tidy geometric staging, bright clean lighting, clear visual contrast".to_string(),
            system_rules: "체크리스트·비교/꿀팁 실전 가이드 카드뉴스 (만화 캐릭터/웹툰 컷/말풍선 절대 금지): 깔끔한 하이콘트라스트 스튜디오 플랫레이(overhead flat-lay), 정돈된 실물 오브제 비교(Before/After, O/X), 직관적인 단계별 사물 배치를 사용하세요. 1장은 체크포인트 선언 표지, 중간 장들은 각각 1개의 명확한 비교(O vs X, Before vs After) 또는 실천 체크리스트, 마지막 장은 최종 점검 요약·저장 CTA로 구성하세요. 매 장 다른 소품 배치와 탑뷰/매크로 구도를 사용하세요.".to_string(),
            ref_strategy: "anchor_lock".to_string(),
            default_text_mode: "ai_render".to_string(),
            default_slides: 6,
            default_spec_id: "ig_4_5".to_string(),
            overlay_theme: "bold_card".to_string(),
        },
    ]
}

pub fn builtin_specs() -> Vec<CardNewsSpec> {
    vec![
        CardNewsSpec {
            id: "ig_4_5".to_string(),
            name: "4:5 인스타 피드 권장 (1080×1350)".to_string(),
            aspect_ratio: "4:5".to_string(),
            width: 1080,
            height: 1350,
            builtin: true,
        },
        CardNewsSpec {
            id: "ig_1_1".to_string(),
            name: "1:1 정사각 피드 (1080×1080)".to_string(),
            aspect_ratio: "1:1".to_string(),
            width: 1080,
            height: 1080,
            builtin: true,
        },
        CardNewsSpec {
            id: "ig_9_16".to_string(),
            name: "9:16 릴스·스토리 (1080×1920)".to_string(),
            aspect_ratio: "9:16".to_string(),
            width: 1080,
            height: 1920,
            builtin: true,
        },
        CardNewsSpec {
            id: "ig_3_4".to_string(),
            name: "3:4 세로 카드 (1080×1440)".to_string(),
            aspect_ratio: "3:4".to_string(),
            width: 1080,
            height: 1440,
            builtin: true,
        },
    ]
}

pub fn sanitize_id(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn write_json_atomic<T: Serialize + ?Sized>(path: &Path, val: &T, label: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("{} 저장 폴더 생성 실패: {}", label, e))?;
    }
    let json =
        serde_json::to_string_pretty(val).map_err(|e| format!("{} 직렬화 실패: {}", label, e))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("{} 임시 파일 저장 실패: {}", label, e))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{} 파일 저장 실패: {}", label, e))
}

// ---------- Config & Decks Persistence ----------

pub fn load_cardnews_config_raw_from(path: &Path) -> Result<CardNewsConfig, String> {
    if !path.exists() {
        return Ok(CardNewsConfig::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("카드뉴스 설정 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(CardNewsConfig::default());
    }
    serde_json::from_str(&raw).map_err(|e| format!("카드뉴스 설정 JSON 파싱 실패: {}", e))
}

pub fn build_config_response(cfg: &CardNewsConfig) -> CardNewsConfigResponse {
    let hidden_set: HashSet<String> = cfg
        .hidden_builtin_modes
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let override_map: HashMap<String, CardNewsMode> = cfg
        .custom_modes
        .iter()
        .filter(|m| !m.id.trim().is_empty())
        .map(|m| (m.id.clone(), m.clone()))
        .collect();

    let mut modes = Vec::new();
    let mut builtin_mode_ids = HashSet::new();
    let mut has_builtin_overrides = !hidden_set.is_empty();

    for mut b in builtin_modes() {
        builtin_mode_ids.insert(b.id.clone());
        if hidden_set.contains(&b.id) {
            continue;
        }
        if let Some(ov) = override_map.get(&b.id) {
            has_builtin_overrides = true;
            b.name = ov.name.clone();
            b.description = ov.description.clone();
            b.style_prompt = ov.style_prompt.clone();
            b.system_rules = ov.system_rules.clone();
            b.ref_strategy = ov.ref_strategy.clone();
            b.default_text_mode = ov.default_text_mode.clone();
            b.default_slides = ov.default_slides.clamp(3, 10);
            b.default_spec_id = ov.default_spec_id.clone();
            b.overlay_theme = ov.overlay_theme.clone();
        }
        modes.push(b);
    }

    for m in &cfg.custom_modes {
        if !m.id.trim().is_empty() && !builtin_mode_ids.contains(m.id.as_str()) {
            let mut copy = m.clone();
            copy.builtin = false;
            modes.push(copy);
        }
    }

    let mut specs = builtin_specs();
    let builtin_spec_ids: HashSet<String> = specs.iter().map(|s| s.id.clone()).collect();
    for s in &cfg.custom_specs {
        if !s.id.trim().is_empty() && !builtin_spec_ids.contains(s.id.as_str()) {
            let mut copy = s.clone();
            copy.builtin = false;
            specs.push(copy);
        }
    }

    let mut hidden_vec: Vec<String> = hidden_set.into_iter().collect();
    hidden_vec.sort();

    CardNewsConfigResponse {
        modes,
        specs,
        hidden_builtin_modes: hidden_vec,
        has_builtin_overrides,
    }
}

pub fn load_cardnews_config_from(path: &Path) -> Result<CardNewsConfigResponse, String> {
    let cfg = load_cardnews_config_raw_from(path)?;
    Ok(build_config_response(&cfg))
}

pub fn save_cardnews_config_to(
    path: &Path,
    mut cfg: CardNewsConfig,
) -> Result<CardNewsConfigResponse, String> {
    let builtin_map: HashMap<String, CardNewsMode> = builtin_modes()
        .into_iter()
        .map(|m| (m.id.clone(), m))
        .collect();
    let builtin_s: HashSet<String> = builtin_specs().into_iter().map(|s| s.id).collect();

    cfg.hidden_builtin_modes = cfg
        .hidden_builtin_modes
        .iter()
        .map(|s| sanitize_id(s))
        .filter(|s| builtin_map.contains_key(s))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();

    let hidden_set: HashSet<String> = cfg.hidden_builtin_modes.iter().cloned().collect();
    cfg.custom_modes.iter_mut().for_each(|m| {
        m.id = sanitize_id(&m.id);
        m.name = m.name.trim().to_string();
        m.description = m.description.trim().to_string();
        m.style_prompt = m.style_prompt.trim().to_string();
        m.system_rules = m.system_rules.trim().to_string();
        m.builtin = builtin_map.contains_key(&m.id);
        m.default_slides = m.default_slides.clamp(3, 10);
    });
    cfg.custom_modes.retain(|m| {
        if m.name.is_empty() || hidden_set.contains(&m.id) {
            return false;
        }
        // Only store built-in modes if the user actually modified them.
        if let Some(orig) = builtin_map.get(&m.id) {
            return m != orig;
        }
        true
    });

    cfg.custom_specs.iter_mut().for_each(|s| {
        s.id = sanitize_id(&s.id);
        s.name = s.name.trim().to_string();
        s.aspect_ratio = s.aspect_ratio.trim().to_string();
        s.width = s.width.clamp(320, 4096);
        s.height = s.height.clamp(320, 4096);
        s.builtin = false;
    });
    cfg.custom_specs
        .retain(|s| !s.name.is_empty() && !s.aspect_ratio.is_empty() && !builtin_s.contains(&s.id));

    write_json_atomic(path, &cfg, "카드뉴스 설정")?;
    Ok(build_config_response(&cfg))
}

pub fn load_decks_from(path: &Path) -> Result<Vec<CardNewsDeck>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("카드뉴스 보관함을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut decks: Vec<CardNewsDeck> =
        serde_json::from_str(&raw).map_err(|e| format!("카드뉴스 JSON 파싱 실패: {}", e))?;
    decks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(decks)
}

pub fn upsert_deck_in(path: &Path, mut deck: CardNewsDeck) -> Result<CardNewsDeck, String> {
    deck.id = sanitize_id(&deck.id);
    deck.title = deck.title.trim().to_string();
    if deck.title.is_empty() {
        deck.title = deck.topic.trim().chars().take(36).collect();
    }
    if deck.title.is_empty() {
        deck.title = "제목 없는 카드뉴스".to_string();
    }
    let now = now_unix_ms();
    if deck.created_at == 0 {
        deck.created_at = now;
    }
    deck.updated_at = now;

    let mut decks = load_decks_from(path)?;
    if let Some(existing) = decks.iter_mut().find(|d| d.id == deck.id) {
        deck.created_at = existing.created_at;
        *existing = deck.clone();
    } else {
        decks.push(deck.clone());
    }
    decks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    write_json_atomic(path, &decks, "카드뉴스 보관함")?;
    Ok(deck)
}

pub fn delete_deck_in(
    path: &Path,
    images_root: &Path,
    deck_id: &str,
) -> Result<Vec<CardNewsDeck>, String> {
    let safe_id = sanitize_id(deck_id);
    let mut decks = load_decks_from(path)?;
    decks.retain(|d| sanitize_id(&d.id) != safe_id && d.id != deck_id);
    write_json_atomic(path, &decks, "카드뉴스 보관함")?;

    let img_dir = images_root.join(&safe_id);
    if img_dir.is_dir() {
        let _ = std::fs::remove_dir_all(img_dir);
    }
    Ok(decks)
}

pub fn set_deck_confirmed_in(
    path: &Path,
    deck_id: &str,
    confirmed: bool,
) -> Result<CardNewsDeck, String> {
    let safe_id = sanitize_id(deck_id);
    let mut decks = load_decks_from(path)?;
    let Some(target) = decks
        .iter_mut()
        .find(|d| d.id == deck_id || sanitize_id(&d.id) == safe_id)
    else {
        return Err("카드뉴스 덱을 찾을 수 없습니다.".to_string());
    };
    target.confirmed = confirmed;
    target.updated_at = now_unix_ms();
    let updated = target.clone();
    write_json_atomic(path, &decks, "카드뉴스 보관함")?;
    Ok(updated)
}

pub fn record_deck_upload_in(
    path: &Path,
    deck_id: &str,
    mut record: CardNewsUploadRecord,
) -> Result<CardNewsDeck, String> {
    let safe_id = sanitize_id(deck_id);
    let mut decks = load_decks_from(path)?;
    let Some(target) = decks
        .iter_mut()
        .find(|d| d.id == deck_id || sanitize_id(&d.id) == safe_id)
    else {
        return Err("카드뉴스 덱을 찾을 수 없습니다.".to_string());
    };
    record.platform = record.platform.trim().to_ascii_lowercase();
    if record.uploaded_at == 0 {
        record.uploaded_at = now_unix_ms() as i64;
    }
    target.uploads.push(record);
    target.updated_at = now_unix_ms();
    let updated = target.clone();
    write_json_atomic(path, &decks, "카드뉴스 보관함")?;
    Ok(updated)
}

/// Combines a deck's caption and normalized `#hashtags` into a single SNS post caption.
pub fn format_deck_caption_with_hashtags(deck: &CardNewsDeck) -> String {
    let body = deck.caption.trim();
    let tags: Vec<String> = deck
        .hashtags
        .iter()
        .map(|h| h.trim().trim_start_matches('#').trim())
        .filter(|h| !h.is_empty())
        .map(|h| format!("#{}", h.replace(' ', "")))
        .collect();
    match (body.is_empty(), tags.is_empty()) {
        (true, true) => deck.title.trim().to_string(),
        (false, true) => body.to_string(),
        (true, false) => tags.join(" "),
        (false, false) => format!("{}\n\n{}", body, tags.join(" ")),
    }
}

/// Collects existing generated slide image file paths in slide index order.
pub fn collect_deck_slide_image_paths(deck: &CardNewsDeck) -> Vec<String> {
    let mut slides: Vec<&CardSlide> = deck.slides.iter().collect();
    slides.sort_by_key(|s| s.index);
    slides
        .into_iter()
        .filter_map(|s| s.image_path.as_deref())
        .map(str::trim)
        .filter(|p| !p.is_empty() && Path::new(p).is_file())
        .map(str::to_string)
        .collect()
}

// ---------- Narrative Planning & Anti-Clone Prompt Architecture ----------

pub fn find_mode(modes: &[CardNewsMode], mode_id: &str) -> CardNewsMode {
    modes
        .iter()
        .find(|m| m.id == mode_id)
        .cloned()
        .unwrap_or_else(|| builtin_modes().into_iter().next().unwrap())
}

pub fn find_spec(specs: &[CardNewsSpec], spec_id: &str) -> CardNewsSpec {
    specs
        .iter()
        .find(|s| s.id == spec_id)
        .cloned()
        .unwrap_or_else(|| builtin_specs().into_iter().next().unwrap())
}

pub fn normalize_layout_mode(raw: &str) -> &'static str {
    if raw.trim().eq_ignore_ascii_case("webtoon_2cut") {
        "webtoon_2cut"
    } else {
        "single"
    }
}

fn append_plan_context_blocks(p: &mut String, req: &PlanCardNewsRequest, is_comic: bool) {
    if let Some(extra) = req.extra_instructions.as_deref().map(str::trim) {
        if !extra.is_empty() {
            p.push_str(&format!("사용자 추가 요청사항: {}\n", extra));
        }
    }

    if let Some(biz) = req.business_context.as_ref() {
        if !biz.name.trim().is_empty() {
            p.push_str("\n[연동 업체 기초자료]\n");
            p.push_str(&format!("- 업체명: {}\n", biz.name.trim()));
            if !biz.category.trim().is_empty() {
                p.push_str(&format!("- 업종: {}\n", biz.category.trim()));
            }
            if !biz.description.trim().is_empty() {
                p.push_str(&format!("- 상세 정보:\n{}\n", biz.description.trim()));
            }
            if !biz.ref_images.is_empty() {
                p.push_str("- 보유 업체 참고 사진 목록 (필요한 장의 biz_ref_index에 정수 지정 가능):\n");
                for img in &biz.ref_images {
                    let lbl = non_empty_or(img.label.trim(), "업체 참고 사진");
                    p.push_str(&format!("  * [{}] {}\n", img.index, lbl));
                }
            }
        }
    }

    if !req.deck_ref_images.is_empty() {
        p.push_str(if is_comic {
            "\n[이번 생성 첨부 참고 이미지 묶음 — 필요한 장의 deck_ref_index에 정수 지정]\n"
        } else {
            "\n[첨부 참고 이미지 묶음 — 필요한 장의 deck_ref_index에 정수 지정]\n"
        });
        for img in &req.deck_ref_images {
            let lbl = non_empty_or(img.label.trim(), "첨부 참고 이미지");
            p.push_str(&format!("- [{}] {}\n", img.index, lbl));
        }
        p.push_str(if is_comic {
            "위 참고/앵커 이미지 묶음의 화풍·캐릭터·제품·공간 특징을 적극 반영하세요.\n\
             - 각 슬라이드에 등장하는 인물이나 핵심 장소가 위 앵커/참고 이미지 중 하나([0], [1], ...)에 해당하면 그 슬라이드의 `deck_ref_index`에 해당 정수를 지정해 이미지 생성 시 외형·화풍 일관성을 유지하세요 (예: 3화에서 새로 등장한 조연 앵커가 [2]라면 그 인물이 나오는 4화 슬라이드에 `deck_ref_index: 2` 지정; 불필요하면 null).\n"
        } else {
            "참고 이미지의 색감·제품·공간·디자인 톤을 반영하고 필요한 슬라이드에 `deck_ref_index`를 지정하세요 (불필요하면 null).\n"
        });
    }

    let directives: Vec<&str> = req
        .quality_directives
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !directives.is_empty() {
        p.push_str("\n[이전 SNS 게시물 품질 분석 기반 자동 개선 지침 — 반드시 반영]\n");
        for rule in directives {
            p.push_str(&format!("- {}\n", rule));
        }
        p.push_str(
            "위 개선 지침을 첫 장 표지 훅·썸네일 비주얼, 슬라이드 본문 구성, 캡션, 마지막 장 CTA에 자연스럽게 반영하세요.\n",
        );
    }
}

pub fn build_cardnews_plan_prompt(
    req: &PlanCardNewsRequest,
    mode: &CardNewsMode,
    spec: &CardNewsSpec,
) -> String {
    let layout_mode = normalize_layout_mode(&req.layout_mode);
    let format = classify_mode_format(&mode.id, &mode.ref_strategy, &mode.overlay_theme, layout_mode);
    if format != ModeFormat::Comic {
        return build_non_comic_plan_prompt(req, mode, spec, format);
    }
    let count = req.slide_count.clamp(3, 10);
    let max_cuts = if layout_mode == "webtoon_2cut" {
        count * 2
    } else {
        count
    };
    let mut p = String::new();
    p.push_str(
        "당신은 인스타그램에서 저장·공유가 잘 일어나는 한국어 다장 카드뉴스/인스타툰 총괄 디렉터 겸 스토리보드 작가입니다.\n",
    );
    p.push_str(&format!("주제/스토리: {}\n", req.topic.trim()));
    p.push_str(&format!("콘텐츠 모드: {} — {}\n", mode.name, mode.description));
    if !mode.style_prompt.trim().is_empty() {
        p.push_str(&format!(
            "지정 화풍 프롬프트 (최우선 고정 — style_bible.art_style과 각 장 visual_prompt에 반드시 충실히 반영): {}\n",
            mode.style_prompt.trim()
        ));
    }
    p.push_str(&format!("모드 연출 규칙: {}\n", mode.system_rules));
    p.push_str(&format!(
        "목표 규격: {} (비율 {}, {}x{}px), 총 {}장 (컷 배치 모드: {})\n",
        spec.name,
        spec.aspect_ratio,
        spec.width,
        spec.height,
        count,
        if layout_mode == "webtoon_2cut" {
            "웹툰 2컷 분할 허용(최대 2컷/장)"
        } else {
            "기본 1장 1컷"
        }
    ));

    if let Some(pc) = req.part_context.as_ref() {
        let ep_num = pc.part_number.max(1);
        if pc.is_sequel || ep_num > 1 {
            p.push_str(&format!(
                "\n[후속작 이어쓰기 모드 — {}화 / 총 {}화 · 기존 세계관·시각 스타일 계승]\n\
                 - 이번 덱은 기존 작품을 이어 쓰는 연재 에피소드({}화)입니다.\n\
                 - 에피소드 제목/방향: {}\n\
                 - 이번 화 스토리 입력:\n{}\n",
                ep_num,
                pc.total_parts.max(ep_num),
                ep_num,
                non_empty_or(&pc.part_title, &format!("{}화", ep_num)),
                non_empty_or(&pc.part_summary, req.topic.trim())
            ));
        } else {
            p.push_str(&format!(
                "\n[연재 에피소드 지정 — {}화 / 총 {}화]\n\
                 - 이번 덱은 전체 연재 시리즈 중 {}화에 해당합니다.\n\
                 - 에피소드 제목: {}\n\
                 - 이번 화에서 다룰 사건 범위: {}\n",
                ep_num,
                pc.total_parts.max(1),
                ep_num,
                non_empty_or(&pc.part_title, &format!("{}화", ep_num)),
                non_empty_or(&pc.part_summary, req.topic.trim())
            ));
        }
        if !pc.prev_story_recap.trim().is_empty() {
            p.push_str(&format!(
                "- [직전 화들 누적 줄거리 요약 — 앞 사건/설정과 모순 없이 자연스럽게 이어 전개]:\n{}\n",
                pc.prev_story_recap.trim()
            ));
        }
        if !pc.prev_part_ending.trim().is_empty() {
            p.push_str(&format!(
                "- 직전 화 마지막 장면(자연스럽게 이어 시작): {}\n",
                pc.prev_part_ending.trim()
            ));
        }
        if pc.part_number < pc.total_parts {
            p.push_str(&format!(
                "- 다음 화 예고/클리프행어: 마지막 장({})은 억지 완결 짓지 말고 다음 화({}화)로 자연스럽게 이어지는 여운/예고({})로 마무리하세요.\n",
                count,
                ep_num + 1,
                non_empty_or(&pc.next_part_hook, "다음 화에서 계속")
            ));
        } else if pc.is_sequel {
            p.push_str(&format!(
                "- 후속 에피소드이므로 이번 화만의 사건을 기승전결 있게 밀도 있게 전개하되, 추후 다음 화로도 자연스럽게 이어질 수 있게 설정과 비주얼 일관성을 유지하세요.\n\
                 - **분량 초과 시 경고 필수**: 입력된 후속 스토리가 이번 화({}장 / 최대 {}컷)에 내용 압축·사건 생략 없이 담기에 너무 길면, 억지로 {}장 안에 구겨 넣지 말고 반드시 아래 `story_fit`에서 `status`를 `\"split_cuts\"` 또는 `\"split_parts\"`로 설정하고 `recommended_parts`(2~6)를 정직하게 보고하세요 (예: {}화 스토리가 2화 분량이면 `recommended_parts: 2`로 보고해 {}~{}화로 나눌 수 있게 안내).\n",
                count,
                max_cuts,
                count,
                ep_num,
                ep_num,
                ep_num + 1
            ));
        } else {
            p.push_str("- 완결화이므로 전체 시리즈의 여운과 마무리/CTA로 깔끔하게 완결하세요.\n");
        }
        p.push_str(&format!(
            "- [분량 꽉 채우기 필수]: 이번 화에 배정된 {}장 전체를(웹툰 2컷 모드라면 2컷 분할도 적극 활용해 넉넉한 호흡으로) **밀도 있게 꽉 채워** 전개하세요. 내용을 축약해 듬성듬성 넘기지 말고 인물 심리와 대사, 상황 설명 나레이션을 충분히 풀어내세요.\n",
            count
        ));
        if let Some(sb) = pc.shared_style_bible.as_ref() {
            p.push_str(&format!(
                "- [Living 시리즈 비주얼 바이블 — 기존 화풍과 기존 인물 외형은 유지 + 신규 인물만 누적 추가]\n\
                   art_style (고정): {}\n\
                   color_palette (고정): {}\n\
                   lighting_mood (고정): {}\n\
                   character_sheet (기존 누적 명세): {}\n\
                   composition_rule (고정): {}\n\
                   negative_rules (고정): {}\n\
                 ※ 이번 화에 새 인물·새 주요 장소·변화된 복장이 등장하면 출력 `style_bible.character_sheet`에 기존 캐릭터 설명은 절대 삭제하지 말고 그대로 둔 채 뒤에 `; [{}화 신규] 화자명 [신규 인물/외형 영문 명세]` 형식으로 누적 추가하세요.\n",
                sb.art_style,
                sb.color_palette,
                sb.lighting_mood,
                sb.character_sheet,
                sb.composition_rule,
                sb.negative_rules,
                ep_num
            ));
        }
    }

    append_plan_context_blocks(&mut p, req, true);

    p.push_str(
        "\n[신규 인물/장소 앵커 자동 갱신 태깅 — anchor_label]\n\
         - 이 화에서 **새로운 주요 인물·신규 조연·핵심 신규 장소·새 복장**이 처음 명확히 등장하는 대표 슬라이드 1장에는 `anchor_label`을 짧은 한국어 태그로 채워 주세요 (예: `\"무당(신규인물)\"`, `\"보살(조연)\"`, `\"폐건물(장소)\"`). 후속작 생성 시 이 슬라이드가 새 앵커로 자동 수집됩니다.\n\
         - 기존 인물만 반복되거나 앵커 등록이 불필요한 일반 전개 슬라이드는 `anchor_label`을 빈 문자열 `\"\"`로 두세요.\n",
    );

    p.push_str("\n[핵심 기획 원칙 — 썸네일 복제 방지 & 서사 전개 / 정적 장면 고정]\n");
    p.push_str(
        "- 절대 금지: 2장~끝장까지 1장(표지)과 비슷한 정면 인물/포스터형 썸네일 구도를 반복하지 마세요!\n\
         - 매 장은 앞 장에서 이어지는 **서사적 다음 단계(인과·시간·시점 변화)**여야 하며, 연속된 두 장은 반드시 서로 다른 `camera_shot`(예: wide establishing / over-the-shoulder / close-up hands & props / low-angle reaction / top-down flatlay / split before-after)과 서로 다른 `scene_action`(구체적 행동·사건)을 가져야 합니다.\n\
         - **`scene_continuity` (장면 전환 vs 같은 장면 연속 유지 구분 — 매우 중요!)**:\n\
           * `\"new_scene\"` (기본값, 1장은 항상 `\"new_scene\"`): 장소가 이동하거나 시간이 경과하거나 의상이 바뀌는 등 새로운 장면으로 전환될 때 지정하세요. 이때는 배경과 환경을 새 장면에 맞게 바꾸세요.\n\
           * `\"same_scene\"`: 직전 장과 **동일한 장소·방·배경 소품 배치·시간대·의상·기본 자세(예: 같은 카페 테이블 마주 앉아 대화, 같은 병실에서 시선만 이동, 같은 상담실 책상 위 대화)**가 그대로 유지된 채 **카메라 앵글/거리(`camera_shot`)와 표정·손짓·시선·대사만 이어지는 정적·연속 전개**일 때 반드시 `\"same_scene\"`으로 지정하세요! 그리고 `visual_prompt`와 `continuity_note`에 'keep the exact same background room/furniture, props, lighting, and character outfit/baseline posture from the previous slide, changing only camera framing and expression'을 명시하세요.\n\
         - `delta_from_prev`에 직전 장(및 1장 표지)과 화면 구성·행동·피사체 거리가 어떻게 달라지는지 명확히 적으세요.\n\
         - `style_bible`에는 시리즈 전체에서 절대 바뀌지 않을 화풍(`art_style`), 정확한 색감 팔레트(`color_palette`), 조명(`lighting_mood`), 인물/마스코트 고정 외형 시트(`character_sheet`), 여백·프레이밍 원칙(`composition_rule`), 금지 요소(`negative_rules`)를 작성하세요.\n\
         - **화자-외형 매핑 필수 규칙**: `style_bible.character_sheet`의 각 등장인물은 반드시 `한국어화자명 [English visual traits: hair, face/age, outfit, signature item]` 형식으로 `;`로 구분해 적으세요 (예: `엄마 [20s woman, brown bob hair with claw clip, mint sweatshirt, cream pants]; 아이 [toddler boy, short brown bangs, yellow bear-print pajamas]`). 그리고 `speech`/`thought` 말풍선의 `speech_bubbles[].speaker`에는 `character_sheet`에 적은 것과 **완전히 동일한 한국어 화자명**을 쓰세요 (`narration`/`sfx`는 빈 문자열 또는 `나레이션`/`효과음`).\n",
    );

    p.push_str(
        "\n[독자 이해도 & 맥락 전달 필수 원칙]\n\
         - 이 카드뉴스만 처음 보는 독자도 외부 배경지식 없이 이미지·나레이션·말풍선만으로 **전후 사정, 인물 관계, 시간 이동, 인과관계**를 100% 이해할 수 있어야 합니다.\n\
         - 서로 다른 사건이나 시간 경과(예: 며칠 뒤, 재방문, 새 인물 등장)를 한 컷에 우겨 넣지 마세요. 장소·시점·인물이 바뀔 때마다 `kind: \"narration\"` 자막 박스로 짧은 맥락 설명(예: '방송 이후, 제작진과 다시 찾은 살목지', '보살이 소개해 준 또 다른 무당')을 반드시 넣어 독자가 길을 잃지 않게 하세요.\n",
    );

    if req.enrich_story {
        p.push_str(
            "\n[이야기에 살 붙이기: ON — 몰입형 장면 확장]\n\
             - 입력된 주제/줄거리의 뼈대를 살리면서, 독자가 장면에 완전히 몰입하도록 **중간 연결 장면, 인물의 심리·표정 변화, 긴장감 빌드업, 주변 소품·분위기 묘사, 생생한 대사 티키타카**를 풍부하게 살을 붙여 구성하세요.\n\
             - 핵심 사건 하나당 최소 3~5컷 이상의 호흡으로 천천히 빌드업하고, 컷이 많이 필요하면 억지로 줄이지 말고 `story_fit`에서 필요한 예상 컷수와 권장 부수를 정직하게 높게 잡으세요.\n",
        );
    } else {
        p.push_str(
            "\n[이야기에 살 붙이기: OFF — 원문 사건 충실 구성]\n\
             - 사용자가 적은 설정·사건·결말을 임의로 왜곡하거나 없는 서브플롯을 추가하지 말고 원문에 충실하게 전개하세요.\n\
             - 단, 원문에 적힌 사건과 설명이 **누락되거나 압축되어 독자가 이해 못 하는 일이 없도록** 모든 주요 사건과 필수 맥락(나레이션/대사)을 촘촘히 배치하세요.\n",
        );
    }

    p.push_str(
        "\n[텍스트 표현 방식: AI 이미지 내 직접 렌더링(풍부한 나레이션·다중 말풍선·속마음·효과음)]\n\
         - 매 컷을 '나레이션 1 + 말풍선 1'로 단조롭게 제한하지 마세요! 전후 사정과 인물 감정이 자연스럽게 전달되도록 `speech_bubbles` 배열에 나레이션·대사·속마음·효과음을 **적극적으로 여러 개** 배치하세요 (1컷 슬라이드: 보통 2~5개, 최대 6개 / 2컷 분할 슬라이드: 각 컷당 2~4개).\n\
         - `kind`를 적재적소에 섞어 쓰세요: `narration`(상황/시간/배경 설명 자막 박스 — 처음 보는 독자도 이해하도록 적극 활용), `speech`(일반 말풍선), `thought`(구름 속마음), `sfx`(만화 효과음 예: '헉!', '부르릉', '철퍼덕').\n\
         - 읽는 순서(좌상단 -> 우하단, `position`: top-left / top-right / mid-left / mid-right / bottom-left / bottom-right)대로 배치하고, 각 `text`는 15~28자 내외의 자연스러운 한국어 구어체/문장으로 작성하세요 (긴 설명은 나레이션 박스 2개나 연속 말풍선으로 나누세요).\n\
         - **구도 다양성 유지 + 공간 앵커 동기화 (2인 이상 대화 컷 주의)**:\n\
           * 2인 이상이 등장하는 장면을 단조로운 좌/우 나란히 2샷이나 강제 1인 1컷으로 획일화하지 마세요! 오버더숄더(over-the-shoulder), 전경/원경 깊이 배치(foreground/background depth), 문틈 훔쳐보기, 하이/로우 앵글, 클로즈업, 대각선 구도 등 다양한 카메라 연출을 유지하세요.\n\
           * 대신 선택된 그 구도 안에서 2명 이상이 화면에 함께 보일 때는 `visual_prompt`(영어)에 각 인물의 실제 화면 위치(예: `foreground-left`, `background-right doorway`, `lower-center`, `upper-right over-the-shoulder`)를 반드시 명시하고, 각 말풍선의 `position`을 **해당 화자와 가장 가까운 화면 영역**에 맞추어 말풍선 꼬리가 다른 인물을 가로질러 엉뚱하게 붙지 않도록 설계하세요.\n\
         - `visual_prompt`(영어)에도 말풍선/자막들이 인물 얼굴을 가리지 않고 읽기 순서대로 자연스럽게 배치되도록 묘사하세요.\n",
    );

    if layout_mode == "webtoon_2cut" {
        p.push_str(&format!(
            "\n[웹툰·만화 2컷 분할 레이아웃 규칙 (최대 {}컷 / {}장)]\n\
             - 표지(index 0)와 여운/강조가 큰 클라이맥스·마무리 장은 `\"layout\": \"single\"` (`\"panels\": []`)로 두고, 사건 전개가 촘촘히 이어져야 하는 장들은 `\"layout\": \"split_2v\"`로 지정해 한 장을 만화 스타일 2컷으로 분할하세요.\n\
             - `\"layout\": \"split_2v\"`인 장은 반드시 `\"panels\"` 배열에 **정확히 2개**의 연속 컷([0]=1번 컷, [1]=2번 컷)을 작성해야 합니다.\n\
             - **단조로운 상·하 50:50 일자 분할 반복 금지!** 장면의 긴장감·속도감에 맞게 `panel_style`을 매 장 다양하게 선택하세요:\n\
               * `diagonal slash`: 역동적인 사선 분할 (급박한 전환·충격)\n\
               * `asymmetric 35/65` 또는 `asymmetric 65/35`: 큰 상황 컷 + 작은 리액션/디테일 컷\n\
               * `inset closeup overlay`: 전체 배경 컷 위에 작은 클로즈업(손·눈·소품) 박스 컷이 겹쳐 들어가는 만화 연출\n\
               * `slanted vertical`: 기울어진 좌우 분할 (대립·통화·시선 교차)\n\
               * `dramatic jagged split`: 공포·놀람 순간의 거친 파열 경계선\n\
               * `clean horizontal`: 차분한 시간 흐름을 보여줄 때만 사용\n\
             - **말풍선·나레이션·효과음이 컷 경계선을 자연스럽게 넘나들며 겹쳐도 무방**하므로(border-crossing bubbles), 각 컷당 2~4개의 대사/나레이션을 생동감 있게 배치하세요.\n\
             - 1번 컷 → 2번 컷 → 다음 장의 1번 컷으로 인과·시간·시선이 끊김 없이 이어지도록 세밀하게 쪼개고, `split_2v` 장에서도 슬라이드 최상위 `camera_shot`, `scene_action`, `visual_prompt`, `headline`에는 1번 컷 요약을 함께 채워 두세요.\n",
            max_cuts, count
        ));
    } else {
        p.push_str(
            "\n[레이아웃 규칙: 기본 1장 1컷]\n\
             - 모든 슬라이드는 `\"layout\": \"single\"`, `\"panel_style\": \"\"`, `\"panels\": []`로 구성하세요.\n",
        );
    }

    let cuts_per_beat_hint = if req.enrich_story { "3~5컷" } else { "2~3컷" };
    p.push_str(&format!(
        "\n[스토리 분량 및 장면 비약 자가 진단 — story_fit]\n\
         - 절대 긴 스토리를 현재 장수({}장)에 맞추려고 `estimated_cuts`를 낮춰 잡지 마세요! 처음 보는 독자가 전후 사정을 다 이해하려면 **사건·전환점·대화 1묶음당 {}**(상황 설명 나레이션 + 행동/대사 + 반응/전환)가 필요합니다.\n\
         - 분량 산정 기준 예시: 챕터가 6~8개(세부 사건 15~25개)인 상세한 이야기는 독자가 이해할 수 있게 풀면 보통 **32~55컷 이상(3~5부 분량)**이 필요합니다. 16컷 이하로 과소평가하지 마세요.\n\
         - 현재 슬라이드 장수({}장) 및 컷 배치 모드({})로 전후 맥락 생략 없이 자연스럽게 소화 가능하면 `status`를 `\"ok\"`로 두세요.\n\
         - 만약 현재 1장 1컷({})으로는 사건이 너무 압축·생략되지만, 1장당 웹툰 2컷 분할(최대 {}컷)을 쓰면 한 덱 안에 자연스럽게 담을 수 있다면(`{} < estimated_cuts <= {}`) `status`를 `\"split_cuts\"`로 설정하세요.\n\
         - 만약 `estimated_cuts`가 최대 2컷 분할({})로도 무리여서({} 초과) 연속성·이해도가 깨진다면 `status`를 `\"split_parts\"`로 설정하고, 권장 분할 부수(`recommended_parts`, 2~6)와 `warning`/`reason`에 어느 구간에서 장면 비약이 발생하는지 한국어로 솔직하게 경고하세요.\n",
        count,
        cuts_per_beat_hint,
        count,
        layout_mode,
        count,
        count * 2,
        count,
        count * 2,
        count * 2,
        count * 2
    ));

    p.push_str(&format!(
        "\n반드시 아래 JSON 형식만 단독으로 출력하세요 (마크다운 설명문 금지, slides 길이는 정확히 {}개):\n\
         {{\n\
           \"title\": \"카드뉴스 대표 제목\",\n\
           \"story_fit\": {{\n\
             \"status\": \"ok|split_cuts|split_parts\",\n\
             \"estimated_cuts\": {},\n\
             \"planned_cuts\": {},\n\
             \"recommended_parts\": 1,\n\
             \"warning\": \"장수가 부족해 비약이 생길 때만 짧은 한국어 경고 제목 (ok면 빈 문자열)\",\n\
             \"reason\": \"어느 전개 구간에서 장면이 건너뛰는지/왜 분할이 필요한지 한국어 1~2문장 (ok면 빈 문자열)\"\n\
           }},\n\
           \"style_bible\": {{\n\
             \"art_style\": \"영문 화풍 정의 (매체, 선 스타일, 질감)\",\n\
             \"color_palette\": \"영문 3~4색 팔레트 (주조색/보조색/포인트색)\",\n\
             \"lighting_mood\": \"영문 조명 및 분위기\",\n\
             \"character_sheet\": \"등장인물은 반드시 `한국어화자명 [English visual traits: hair, face/age, outfit, signature item]` 형식으로 `;` 구분 작성 (인물 없으면 consistent minimalist prop style)\",\n\
             \"composition_rule\": \"여백·구도 통일 원칙 (영문)\",\n\
             \"negative_rules\": \"금지 요소 (영문)\"\n\
           }},\n\
           \"slides\": [\n\
             {{\n\
               \"index\": 0,\n\
               \"role\": \"cover|setup|body|climax|cta\",\n\
               \"layout\": \"single|split_2v\",\n\
               \"panel_style\": \"split_2v일 때 영문 분할 연출 (예: diagonal slash / inset closeup overlay / asymmetric 35/65 / slanted vertical / dramatic jagged split / clean horizontal)\",\n\
               \"panels\": [\n\
                 {{\n\
                   \"camera_shot\": \"split_2v일 때 상단/하단 컷 영문 샷\",\n\
                   \"scene_action\": \"split_2v일 때 이 컷의 구체적 행동\",\n\
                   \"visual_prompt\": \"split_2v일 때 이 컷의 영문 장면 묘사\",\n\
                   \"headline\": \"overlay용 짧은 제목 (ai_render면 생략 가능)\",\n\
                   \"body_text\": \"overlay용 짧은 본문 (ai_render면 생략 가능)\",\n\
                   \"speech_bubbles\": [{{\"speaker\": \"화자\", \"kind\": \"speech|thought|narration|sfx\", \"text\": \"15자 내외 한국어\", \"position\": \"top-left\"}}]\n\
                 }}\n\
               ],\n\
               \"headline\": \"한국어 제목 (표지/컷 요약)\",\n\
               \"body_text\": \"한국어 본문 설명 또는 컷 해설\",\n\
               \"speech_bubbles\": [\n\
                 {{\"speaker\": \"엄마\", \"kind\": \"speech|thought|narration|sfx\", \"text\": \"짧은 한국어 대사 (15자 내외)\", \"position\": \"top-left\"}}\n\
               ],\n\
               \"speech_bubble\": \"(선택) 대표 대사 요약 문자열\",\n\
               \"camera_shot\": \"영문 카메라 샷 (매 장 다르게: 예 wide establishing shot / over-the-shoulder / close-up hands on desk 등)\",\n\
               \"scene_action\": \"영문 구체적 행동/사건 (정적인 포즈 금지)\",\n\
               \"delta_from_prev\": \"영문: 직전 컷 및 1장과 확연히 달라진 화면 변화\",\n\
               \"visual_prompt\": \"영문 장면 묘사 (style_bible과 별개로 이 장만의 구체적 행동·배경·소품·시점)\",\n\
               \"continuity_note\": \"직전 장에서 이어지는 소품/배경/감정선 연결 메모 (영문)\",\n\
               \"biz_ref_index\": null,\n\
               \"deck_ref_index\": null,\n\
               \"anchor_label\": \"\",\n\
               \"scene_continuity\": \"new_scene|same_scene\"\n\
             }}\n\
           ],\n\
           \"caption\": \"인스타그램 본문 캡션 (줄바꿈 포함, 저장/댓글 유도 포함)\",\n\
           \"hashtags\": [\"태그1\", \"태그2\", \"태그3\"]\n\
         }}\n",
        count, max_cuts, count
    ));

    p
}

fn build_non_comic_plan_prompt(
    req: &PlanCardNewsRequest,
    mode: &CardNewsMode,
    spec: &CardNewsSpec,
    format: ModeFormat,
) -> String {
    let count = req.slide_count.clamp(3, 10);
    let (persona, format_rules, enrich_on_guide, enrich_off_guide, art_style_hint, motif_hint, copy_hint) =
        match format {
            ModeFormat::MagazinePhoto => (
                "당신은 Kinfolk·Magazine B 스타일의 인스타그램 감성 매거진 에디터 겸 포토 아트 디렉터입니다.",
                "- **매체·화풍 절대 고정 (만화/일러스트 금지)**: 실제 35mm 필름·DSLR 에디토리얼 라이프스타일 사진(authentic editorial photography, natural daylight, shallow depth of field, tactile textures)으로만 구성하세요.\n\
                 - **절대 금지**: 만화·웹툰·인스타툰 선화, 애니메이션/카툰 캐릭터, 과장된 표정, 말풍선, 2컷 만화 분할, 가상 캐릭터 대화극을 절대 넣지 마세요.\n\
                 - **업체/참고 사진 우선 반영**: 업체 기초자료나 첨부 사진이 있으면 실제 공간·제품·메뉴의 질감과 분위기를 살려 `biz_ref_index` / `deck_ref_index`를 적극 연결하세요.\n\
                 - **비주얼 변주**: 1장(시그니처 첫인상 표지) → 2장(디테일 매크로/클로즈업) → 3~(N-1)장(경험 순간/공간 무드 와이드/시선 흐름) → N장(방문·이용 팁 마무리). 매 장 피사체 거리와 앵글이 확연히 달라야 합니다.",
                "- 주제에 담긴 공간·브랜드·경험의 감각적 디테일(빛, 소재, 향, 분위기)과 실용적인 포인트를 풍성하게 살려 에디토리얼 매거진 카피를 다듬으세요. 단, 허구의 만화 캐릭터나 상황극 대사는 절대 만들지 마세요.",
                "- 사용자가 입력한 정보와 실제 특징을 과장 없이 절제되고 감각적인 매거진 문체로 정리하세요.",
                "authentic 35mm editorial lifestyle photography, natural window light, Kinfolk/Magazine B mood",
                "consistent brand aesthetic, natural warm materials, curated interior & product mood (NO cartoon characters)",
                "절제되고 감각적인 매거진 헤드라인(8~16자)과 여운 있는 짧은 에디토리얼 캡션(20~48자)",
            ),
            ModeFormat::ChecklistTips => (
                "당신은 인스타그램에서 저장·공유를 부르는 실용 체크리스트·꿀팁 카드뉴스 콘텐츠 디렉터입니다.",
                "- **매체·화풍 절대 고정 (만화/웹툰 금지)**: 깔끔한 하이콘트라스트 스튜디오 플랫레이(overhead flat-lay), 정돈된 실물 오브제 비교(Before/After, O/X), 직관적 단계별 사물·도표 메타포로 구성하세요.\n\
                 - **절대 금지**: 만화·웹툰·인스타툰 선화, 카툰/애니 캐릭터, 말풍선, 2컷 만화 분할, 캐릭터 상황극을 절대 넣지 마세요.\n\
                 - **실천 중심 구조**: 1장(체크포인트 선언 표지) → 2~(N-1)장(장마다 딱 1개의 비교/O·X/실천 팁 + 전용 오브제 메타포) → N장(핵심 체크리스트 최종 요약 & 저장 유도 CTA). 매 장 다른 소품 조합과 구도를 쓰세요.",
                "- 핵심 주제에서 독자가 자주 놓치는 실수(X)와 바로 적용 가능한 실천 팁(O), 구체적 기준·수치를 보강해 실용도를 높이세요. 단, 만화 캐릭터나 대화극은 절대 넣지 마세요.",
                "- 사용자가 입력한 체크포인트·비교 기준을 빠짐없이 깔끔한 항목형(O/X, ✓ 체크)으로 구조화하세요.",
                "crisp high-contrast studio flat-lay photography and clean minimal graphic object staging",
                "consistent studio lighting, tidy geometric object arrangement, high-contrast color accents (NO cartoon characters)",
                "직관적인 액션 헤드라인(8~16자)과 줄바꿈으로 정리한 체크/비교 본문(예: `X 흔한 실수\\n✓ 권장 기준`, 2~3줄)",
            ),
            _ => (
                "당신은 인스타그램에서 저장·공유가 잘 일어나는 한국어 정보형 카드뉴스 에디토리얼 디렉터입니다.",
                "- **매체·화풍 절대 고정 (만화/인스타툰 금지)**: 모던 에디토리얼 그래픽 디자인, 정제된 미니멀 3D/아이소메트릭 오브제, 또는 감각적인 스튜디오 컨셉 포토그래피로 구성하세요.\n\
                 - **절대 금지**: 만화·웹툰·인스타툰 선화, 카툰/애니 캐릭터, 고정 주인공 서사극, 말풍선, 효과음, 2컷 만화 분할, 가상 대화극을 절대 넣지 마세요.\n\
                 - **정보 계층 구조**: 1장(후킹 핵심 키워드 표지) → 2장(공감/문제 제기 또는 배경) → 3~(N-1)장(장마다 1개의 핵심 인사이트·비교·원리를 상징하는 독자적 시각 메타포) → N장(핵심 요약 및 저장/공유 CTA).\n\
                 - **표지 복제 금지**: 2~N장의 구도·피사체·시점(오버헤드/매크로/아이소메트릭/사이드뷰 등)을 1장과 완전히 다르게 설계하세요.",
                "- 주제의 핵심 개념을 독자가 바로 이해할 수 있도록 구체적 근거·비유·실전 사례를 보강해 각 장의 인사이트 밀도를 높이세요. 단, 허구의 만화 캐릭터나 대화 상황극은 절대 만들지 마세요.",
                "- 사용자가 입력한 핵심 정보와 논점을 누락 없이 깔끔하고 논리적인 정보 카드로 구조화하세요.",
                "modern Korean editorial card-news design, refined minimalist 3D/studio object visual metaphor",
                "consistent editorial design system, sleek geometric & studio props, cohesive brand palette (NO cartoon characters)",
                "핵심 인사이트를 찌르는 임팩트 있는 헤드라인(10~18자)과 1~2문장 요약 카피(24~55자)",
            ),
        };

    let mut p = String::new();
    p.push_str(persona);
    p.push('\n');
    p.push_str(&format!("주제/브리프: {}\n", req.topic.trim()));
    p.push_str(&format!("콘텐츠 모드: {} — {}\n", mode.name, mode.description));
    if !mode.style_prompt.trim().is_empty() {
        p.push_str(&format!(
            "지정 화풍 프롬프트 (최우선 고정 — style_bible.art_style과 각 장 visual_prompt에 반드시 충실히 반영): {}\n",
            mode.style_prompt.trim()
        ));
    }
    p.push_str(&format!("모드 연출 규칙: {}\n", mode.system_rules));
    p.push_str(&format!(
        "목표 규격: {} (비율 {}, {}x{}px), 총 {}장 (단일 카드 레이아웃: single)\n",
        spec.name, spec.aspect_ratio, spec.width, spec.height, count
    ));

    if let Some(pc) = req.part_context.as_ref() {
        let ep_num = pc.part_number.max(1);
        p.push_str(&format!(
            "\n[연재 시리즈 {}편 / 총 {}편]\n- 소제목: {}\n- 이번 편 범위: {}\n",
            ep_num,
            pc.total_parts.max(ep_num),
            non_empty_or(&pc.part_title, &format!("{}편", ep_num)),
            non_empty_or(&pc.part_summary, req.topic.trim())
        ));
        if !pc.prev_story_recap.trim().is_empty() {
            p.push_str(&format!("- 직전 편 요약(중복 방지): {}\n", pc.prev_story_recap.trim()));
        }
        if let Some(sb) = pc.shared_style_bible.as_ref() {
            p.push_str(&format!(
                "- 고정 디자인 시스템: art_style={}, color_palette={}, lighting_mood={}\n",
                sb.art_style, sb.color_palette, sb.lighting_mood
            ));
        }
    }

    append_plan_context_blocks(&mut p, req, false);

    p.push_str(&format!("\n[비만화 모드 화풍·구성 절대 규칙]\n{}\n", format_rules));
    p.push_str(
        "- 모든 슬라이드는 `\"layout\": \"single\"`, `\"panel_style\": \"\"`, `\"panels\": []`, `\"speech_bubbles\": []`, `\"speech_bubble\": \"\"`, `\"anchor_label\": \"\"`, `\"scene_continuity\": \"new_scene\"`로 고정하세요.\n\
         - `style_bible.character_sheet`에는 만화 인물 대신 이 카드뉴스 시리즈가 공유할 비주얼 모티프·오브제·질감 규칙(영문)을 적으세요.\n\
         - `style_bible.negative_rules`에는 반드시 `comic panels, webtoon, instatoon, cartoon characters, anime style, speech bubbles, dialogue boxes`를 포함하세요.\n",
    );

    if req.enrich_story {
        p.push_str(&format!("\n[내용 보강: ON]\n{}\n", enrich_on_guide));
    } else {
        p.push_str(&format!("\n[내용 보강: OFF — 원문 충실]\n{}\n", enrich_off_guide));
    }

    let typo_guide = match format {
        ModeFormat::MagazinePhoto => {
            "- Kinfolk·Magazine B 감성의 에디토리얼 매거진 타이포그래피: 사진의 자연스러운 여백(상단·측면·중앙 포스터 등 매 장 다르게 배치)에 정제된 명조/세리프 또는 미니멀 산세리프 한글 타이포그래피가 자연스럽게 녹아들도록 `visual_prompt`(영어)에 타이포 배치 구도를 묘사하세요.\n\
             - **절대 금지**: 하단을 어둡게 덮는 단조로운 그라데이션 디밍 바(boring dark bottom dimming gradient bar), 만화 말풍선(comic speech bubbles), thought clouds, comic SFX."
        }
        ModeFormat::ChecklistTips => {
            "- 하이콘트라스트 실용 가이드 타이포그래피: 상단 배지·넘버링·O/X·Before/After 비교 구획·✓ 체크 카드 등이 플랫레이/스튜디오 구도 안에 디자이너가 만든 것처럼 선명하게 통합되도록 `visual_prompt`(영어)에 레이아웃과 타이포 배치를 묘사하세요.\n\
             - **절대 금지**: 하단을 어둡게 덮는 뻔한 그라데이션 디밍 박스(boring dark bottom overlay box), 만화 말풍선, 카툰 프레임."
        }
        _ => {
            "- 모던 에디토리얼 인포그래픽/포스터 타이포그래피: 볼드한 산세리프 한글 헤드라인, 넘버링 인덱스(`01`, `02`), 깔끔한 그리드·콜아웃·좌우 분할 등 매 장 다른 디자이너형 카드뉴스 레이아웃이 이미지 자체에 완성도 있게 렌더링되도록 `visual_prompt`(영어)에 타이포 구도를 묘사하세요.\n\
             - **절대 금지**: 모든 장 하단에 똑같은 어두운 디밍 그라데이션을 깔아 글씨를 얹는 단조로운 구도(boring repetitive bottom dimming bar), 만화 말풍선, 카툰 프레임."
        }
    };
    p.push_str(&format!(
        "\n[텍스트 표현 방식: AI 이미지 내 디자인 타이포그래피 직접 렌더링 (오버레이/말풍선 금지)]\n\
         {}\n\
         - `speech_bubbles`는 반드시 빈 배열 `[]`로 두고, {}를 작성하세요.\n",
        typo_guide, copy_hint
    ));

    p.push_str(&format!(
        "\n반드시 아래 JSON 형식만 단독으로 출력하세요 (마크다운 설명문 금지, slides 길이는 정확히 {}개):\n\
         {{\n\
           \"title\": \"카드뉴스 대표 제목\",\n\
           \"story_fit\": {{\n\
             \"status\": \"ok\",\n\
             \"estimated_cuts\": {},\n\
             \"planned_cuts\": {},\n\
             \"recommended_parts\": 1,\n\
             \"warning\": \"\",\n\
             \"reason\": \"\"\n\
           }},\n\
           \"style_bible\": {{\n\
             \"art_style\": \"영문 비주얼 스타일 정의 (예: {})\",\n\
             \"color_palette\": \"영문 3~4색 팔레트 (주조색/보조색/포인트색)\",\n\
             \"lighting_mood\": \"영문 조명 및 분위기\",\n\
             \"character_sheet\": \"영문 시각 모티프·오브제·소재 통일 규칙 (예: {})\",\n\
             \"composition_rule\": \"여백·그리드·프레이밍 통일 원칙 (영문)\",\n\
             \"negative_rules\": \"comic panels, webtoon, instatoon, cartoon characters, anime style, speech bubbles, garbled text\"\n\
           }},\n\
           \"slides\": [\n\
             {{\n\
               \"index\": 0,\n\
               \"role\": \"cover|setup|body|climax|cta\",\n\
               \"layout\": \"single\",\n\
               \"panel_style\": \"\",\n\
               \"panels\": [],\n\
               \"headline\": \"한국어 카드 헤드라인\",\n\
               \"body_text\": \"한국어 카드 본문 카피\",\n\
               \"speech_bubbles\": [],\n\
               \"speech_bubble\": \"\",\n\
               \"camera_shot\": \"영문 카메라 샷/구도 (매 장 다르게: overhead flat-lay / macro detail / wide architectural / diagonal studio shot 등)\",\n\
               \"scene_action\": \"영문 핵심 시각 컨셉 및 피사체 배치\",\n\
               \"delta_from_prev\": \"영문: 직전 장 및 1장 표지와 확연히 달라진 시각 메타포·구도 변화\",\n\
               \"visual_prompt\": \"영문 비주얼 장면 묘사 (이 장만의 고유한 피사체·소품·질감·시점·여백)\",\n\
               \"continuity_note\": \"시리즈 공통 색감·조명·브랜드 톤 연결 메모 (영문)\",\n\
               \"biz_ref_index\": null,\n\
               \"deck_ref_index\": null,\n\
               \"anchor_label\": \"\",\n\
               \"scene_continuity\": \"new_scene\"\n\
             }}\n\
           ],\n\
           \"caption\": \"인스타그램 본문 캡션 (줄바꿈 포함, 저장/공유 유도 포함)\",\n\
           \"hashtags\": [\"태그1\", \"태그2\", \"태그3\"]\n\
         }}\n",
        count, count, count, art_style_hint, motif_hint
    ));

    p
}

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

fn parse_cli_json_value<T: for<'de> Deserialize<'de>>(raw: &str, label: &str) -> Result<T, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(format!("PARSE_ERROR|{} AI 응답이 비어 있습니다.", label));
    }

    let json_slice = extract_json_object(trimmed).ok_or_else(|| {
        let snippet: String = trimmed.chars().take(300).collect();
        format!(
            "PARSE_ERROR|{} AI 응답에서 JSON을 찾지 못했습니다.|{}",
            label, snippet
        )
    })?;

    if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(json_slice) {
        if let Some(err) = env.error {
            return Err(classify_cli_failure(None, &err.to_string(), ""));
        }
        if env.status.as_deref() == Some("ERROR") && env.response.is_none() {
            return Err(classify_cli_failure(None, json_slice, ""));
        }
        if let Some(inner) = env.response {
            let stripped = strip_code_fences(inner.trim());
            let inner_slice = extract_json_object(stripped).ok_or_else(|| {
                let snippet: String = inner.trim().chars().take(300).collect();
                format!(
                    "PARSE_ERROR|{} 내부 JSON을 파싱하지 못했습니다.|{}",
                    label, snippet
                )
            })?;
            return serde_json::from_str::<T>(inner_slice).map_err(|e| {
                let snippet: String = inner_slice.chars().take(300).collect();
                format!(
                    "PARSE_ERROR|{} JSON 구조가 올바르지 않습니다.|{}: {}",
                    label, e, snippet
                )
            });
        }
    }

    serde_json::from_str::<T>(json_slice).map_err(|e| {
        let snippet: String = json_slice.chars().take(300).collect();
        format!(
            "PARSE_ERROR|{} JSON 구조가 올바르지 않습니다.|{}: {}",
            label, e, snippet
        )
    })
}

const DEFAULT_CARDNEWS_MODEL: &str = "gemini-helium-low";

fn resolve_cardnews_model(model: Option<&str>) -> &str {
    model
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or(DEFAULT_CARDNEWS_MODEL)
}

fn build_cardnews_cli_args(prompt: &str, model: Option<&str>, timeout_secs: u64) -> Vec<String> {
    let mut args = vec![
        "-p".to_string(),
        prompt.to_string(),
        "--output-format".to_string(),
        "json".to_string(),
        "--disable-slash-commands".to_string(),
        "--print-timeout".to_string(),
        format!("{}s", timeout_secs.max(30)),
    ];
    if let Some(m) = model.map(str::trim).filter(|m| !m.is_empty()) {
        args.push("--model".to_string());
        args.push(m.to_string());
    }
    args
}

async fn run_agy_cli_stdout(
    agy_path: &str,
    args: &[String],
    work_dir: &Path,
    timeout_secs: u64,
    label: &str,
) -> Result<String, String> {
    let timeout_msg = format!("TIMEOUT|{} 시간이 초과되었습니다 ({}초).", label, timeout_secs);
    run_agy_print_command(agy_path, args, work_dir, timeout_secs, &timeout_msg).await
}

fn apply_shared_style_bible(target: &mut StyleBible, shared: &StyleBible) {
    if !shared.art_style.trim().is_empty() {
        target.art_style = shared.art_style.trim().to_string();
    }
    if !shared.color_palette.trim().is_empty() {
        target.color_palette = shared.color_palette.trim().to_string();
    }
    if !shared.lighting_mood.trim().is_empty() {
        target.lighting_mood = shared.lighting_mood.trim().to_string();
    }
    if !shared.character_sheet.trim().is_empty() {
        target.character_sheet = merge_character_sheet(&shared.character_sheet, &target.character_sheet);
    }
    if !shared.composition_rule.trim().is_empty() {
        target.composition_rule = shared.composition_rule.trim().to_string();
    }
    if !shared.negative_rules.trim().is_empty() {
        target.negative_rules = shared.negative_rules.trim().to_string();
    }
}

pub async fn plan_cardnews_deck(
    agy_path: &str,
    req: &PlanCardNewsRequest,
    config: &CardNewsConfigResponse,
) -> Result<PlanCardNewsResponse, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|카드뉴스 주제 또는 스토리를 입력해 주세요.".to_string());
    }

    let mode = find_mode(&config.modes, &req.mode_id);
    let spec = find_spec(&config.specs, &req.spec_id);

    let prompt = build_cardnews_plan_prompt(req, &mode, &spec);
    let model = resolve_cardnews_model(req.model.as_deref());
    let args = build_cardnews_cli_args(&prompt, Some(model), 140);
    let stdout = run_agy_cli_stdout(
        agy_path,
        &args,
        &std::env::temp_dir(),
        150,
        "카드뉴스 스토리보드 기획",
    )
    .await?;

    let count = req.slide_count.clamp(3, 10);
    let layout_mode = normalize_layout_mode(&req.layout_mode);

    let mut plan: PlanCardNewsResponse = parse_cli_json_value(&stdout, "스토리보드")?;
    plan.title = plan.title.trim().to_string();
    if plan.title.is_empty() {
        plan.title = req.topic.trim().chars().take(36).collect();
    }
    if plan.slides.is_empty() {
        return Err("PARSE_ERROR|기획된 슬라이드가 비어 있습니다.".to_string());
    }
    if plan.style_bible.art_style.trim().is_empty() && !mode.style_prompt.trim().is_empty() {
        plan.style_bible.art_style = mode.style_prompt.trim().to_string();
    }

    if let Some(shared) = req
        .part_context
        .as_ref()
        .and_then(|pc| pc.shared_style_bible.as_ref())
    {
        apply_shared_style_bible(&mut plan.style_bible, shared);
    }

    let format = classify_mode_format(&mode.id, &mode.ref_strategy, &mode.overlay_theme, layout_mode);
    let is_comic_mode = format == ModeFormat::Comic;

    plan.slides.sort_by_key(|s| s.index);
    for (idx, s) in plan.slides.iter_mut().enumerate() {
        s.index = idx;
        if s.role.trim().is_empty() {
            s.role = if idx == 0 {
                "cover".to_string()
            } else if idx + 1 == count {
                "cta".to_string()
            } else {
                "body".to_string()
            };
        }

        if is_comic_mode && s.layout.trim().eq_ignore_ascii_case("split_2v") && s.panels.len() >= 2 {
            s.layout = "split_2v".to_string();
            s.panel_style = s.panel_style.trim().to_string();
            s.panels.truncate(2);
            for panel in &mut s.panels {
                panel.camera_shot = panel.camera_shot.trim().to_string();
                panel.scene_action = panel.scene_action.trim().to_string();
                panel.visual_prompt = panel.visual_prompt.trim().to_string();
                panel.headline = panel.headline.trim().to_string();
                panel.body_text = panel.body_text.trim().to_string();
                panel.speech_bubbles = collect_panel_bubbles(panel);
            }
        } else {
            s.layout = "single".to_string();
            s.panel_style.clear();
            s.panels.clear();
        }

        s.headline = s.headline.trim().to_string();
        s.body_text = s.body_text.trim().to_string();
        if is_comic_mode {
            s.speech_bubble = s.speech_bubble.trim().to_string();
            s.speech_bubbles = collect_slide_bubbles(s);
            if s.speech_bubble.is_empty() && !s.speech_bubbles.is_empty() {
                s.speech_bubble = s
                    .speech_bubbles
                    .iter()
                    .map(|b| b.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
            }
        } else {
            s.speech_bubble.clear();
            s.speech_bubbles.clear();
        }
        s.camera_shot = s.camera_shot.trim().to_string();
        s.scene_action = s.scene_action.trim().to_string();
        s.delta_from_prev = s.delta_from_prev.trim().to_string();
        s.visual_prompt = s.visual_prompt.trim().to_string();
        s.continuity_note = s.continuity_note.trim().to_string();
        s.anchor_label = if is_comic_mode || req.part_context.is_some() {
            s.anchor_label.trim().to_string()
        } else {
            String::new()
        };
        s.scene_continuity = if !is_comic_mode || idx == 0 {
            "new_scene".to_string()
        } else if s.scene_continuity.trim().eq_ignore_ascii_case("same_scene") {
            "same_scene".to_string()
        } else {
            "new_scene".to_string()
        };

        if s.is_split_2cut() {
            if s.camera_shot.is_empty() {
                s.camera_shot = s.panels[0].camera_shot.clone();
            }
            if s.scene_action.is_empty() {
                s.scene_action = s.panels[0].scene_action.clone();
            }
            if s.visual_prompt.is_empty() {
                s.visual_prompt = s.panels[0].visual_prompt.clone();
            }
            if s.headline.is_empty() {
                s.headline = s.panels[0].headline.clone();
            }
        }
    }
    plan.caption = plan.caption.trim().to_string();
    plan.hashtags = plan
        .hashtags
        .into_iter()
        .map(|h| h.trim().trim_start_matches('#').to_string())
        .filter(|h| !h.is_empty())
        .collect();
    if !is_comic_mode && req.part_context.is_none() {
        plan.story_fit = Some(StoryFitDiagnosis {
            status: "ok".to_string(),
            estimated_cuts: count,
            planned_cuts: count,
            recommended_parts: 1,
            warning: String::new(),
            reason: String::new(),
        });
    } else {
        let is_pre_split_bounded_part = req
            .part_context
            .as_ref()
            .map(|pc| !pc.is_sequel || pc.part_number < pc.total_parts)
            .unwrap_or(false);
        let mut raw_fit = plan.story_fit.take();
        if !is_pre_split_bounded_part {
            let floor_cuts = estimate_floor_cuts_from_story(&req.topic, req.enrich_story);
            if floor_cuts > 0 {
                let mut fit = raw_fit.unwrap_or_default();
                if fit.estimated_cuts < floor_cuts {
                    fit.estimated_cuts = floor_cuts;
                }
                raw_fit = Some(fit);
            }
        }
        plan.story_fit = Some(normalize_story_fit(
            raw_fit,
            &plan.slides,
            count,
            layout_mode,
        ));
    }

    Ok(plan)
}

/// Deterministic minimum cut floor based on story character volume and detailed beat lines,
/// preventing standalone or single-sequel drafts from silently under-reporting overflow stories.
pub fn estimate_floor_cuts_from_story(topic: &str, enrich_story: bool) -> usize {
    let char_count = topic.chars().filter(|c| !c.is_whitespace()).count();
    let beat_lines = topic
        .lines()
        .map(str::trim)
        .filter(|l| l.chars().count() >= 18)
        .count();
    if char_count < 360 && beat_lines < 6 {
        return 0;
    }
    let by_chars = char_count / if enrich_story { 42 } else { 55 };
    let by_lines = if beat_lines >= 6 {
        beat_lines * if enrich_story { 2 } else { 1 } + beat_lines / 2
    } else {
        0
    };
    by_chars.max(by_lines)
}

/// Living Style Bible helper: preserve the established series character_sheet and
/// cumulatively append any new character/costume/location descriptions planned for this episode.
pub fn merge_character_sheet(shared_sheet: &str, planned_sheet: &str) -> String {
    let shared = shared_sheet.trim();
    let planned = planned_sheet.trim();
    if shared.is_empty() {
        return planned.to_string();
    }
    if planned.is_empty() {
        return shared.to_string();
    }

    let shared_lower = shared.to_ascii_lowercase();
    let mut parts: Vec<String> = shared
        .split([';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if parts.is_empty() {
        parts.push(shared.to_string());
    }

    let mut combined_lower = shared_lower;
    for raw_seg in planned.split([';', '\n']) {
        let seg = raw_seg.trim();
        if seg.is_empty() {
            continue;
        }
        let seg_lower = seg.to_ascii_lowercase();
        if combined_lower.contains(&seg_lower) {
            continue;
        }
        parts.push(seg.to_string());
        combined_lower.push_str("; ");
        combined_lower.push_str(&seg_lower);
    }

    parts.join("; ")
}

pub fn normalize_story_fit(
    raw: Option<StoryFitDiagnosis>,
    slides: &[CardSlide],
    slide_count: usize,
    layout_mode: &str,
) -> StoryFitDiagnosis {
    let count = slide_count.clamp(3, 10);
    let planned_cuts: usize = slides.iter().map(CardSlide::cut_count).sum::<usize>().max(count);
    let max_2cut_capacity = count * 2;
    let is_2cut = normalize_layout_mode(layout_mode) == "webtoon_2cut";

    let raw = raw.unwrap_or_default();
    let estimated_cuts = raw.estimated_cuts.max(planned_cuts);
    let raw_status = raw.status.trim().to_ascii_lowercase();

    let status = if raw_status == "split_parts"
        || estimated_cuts > max_2cut_capacity
        || (is_2cut && estimated_cuts > planned_cuts + 1)
    {
        "split_parts".to_string()
    } else if raw_status == "split_cuts" || (!is_2cut && estimated_cuts > count) {
        if is_2cut {
            "split_parts".to_string()
        } else {
            "split_cuts".to_string()
        }
    } else {
        "ok".to_string()
    };

    let effective_cuts_per_part = if is_2cut {
        max_2cut_capacity.saturating_sub(2).max(count)
    } else {
        count
    };
    let recommended_parts = if status == "split_parts" {
        let min_needed = estimated_cuts.div_ceil(effective_cuts_per_part.max(1)).max(2);
        raw.recommended_parts.max(min_needed).clamp(2, 6)
    } else {
        1
    };

    let mut warning = raw.warning.trim().to_string();
    let mut reason = raw.reason.trim().to_string();
    if status == "split_parts" && recommended_parts > raw.recommended_parts {
        // Floor calculation raised recommended_parts above LLM's own estimate; clear stale text so counts match.
        warning.clear();
        reason.clear();
    }

    if status == "split_cuts" {
        if warning.is_empty() {
            warning = format!(
                "스토리가 길어 1장 1컷({}장)으로는 중간 장면 비약이 큽니다 (권장 약 {}컷)",
                count, estimated_cuts
            );
        }
        if reason.is_empty() {
            reason = format!(
                "현재 {}장 1컷 구성에서는 사건 사이가 건너뛰어 보일 수 있습니다. 웹툰 2컷 분할(최대 {}컷) 또는 연재 분할을 권장합니다.",
                count, max_2cut_capacity
            );
        }
    } else if status == "split_parts" {
        if warning.is_empty() {
            warning = format!(
                "스토리가 매우 길어 한 번에 담기 어렵습니다 (예상 {}컷 → {}화 분할 권장)",
                estimated_cuts, recommended_parts
            );
        }
        if reason.is_empty() {
            reason = format!(
                "10장(최대 20컷) 한도 안에 무리하게 담으면 전개 연속성이 깨집니다. 1화~{}화 연재로 나누어 각각 생성하는 것을 권장합니다.",
                recommended_parts
            );
        }
    } else {
        warning.clear();
        reason.clear();
    }

    StoryFitDiagnosis {
        status,
        estimated_cuts,
        planned_cuts,
        recommended_parts,
        warning,
        reason,
    }
}

fn non_comic_prompt_profile(
    mode_format: ModeFormat,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match mode_format {
        ModeFormat::MagazinePhoto => (
            "authentic 35mm editorial lifestyle photography, natural daylight, Kinfolk and Magazine B mood",
            "consistent brand space, tactile natural materials, curated product and lifestyle lighting",
            "[FORMAT & ART DIRECTION LOCK — AUTHENTIC EDITORIAL PHOTOGRAPHY ONLY]\n\
             - Render ONLY as authentic 35mm / DSLR editorial lifestyle photography with natural lighting, realistic textures, and shallow depth of field.\n\
             - STRICTLY FORBIDDEN: comic panels, webtoon/instatoon line art, 2D cartoon characters, anime faces, cel shading, speech bubbles, thought clouds, comic SFX.",
            "comic panels, webtoon, instatoon, cartoon characters, anime style, cel shading, speech bubbles",
        ),
        ModeFormat::ChecklistTips => (
            "crisp high-contrast studio flat-lay photography and clean minimal graphic object staging",
            "consistent studio lighting, tidy geometric object arrangement, crisp visual comparison props",
            "[FORMAT & ART DIRECTION LOCK — HIGH-CONTRAST PRACTICAL GUIDE / FLAT-LAY ONLY]\n\
             - Render as crisp high-contrast studio flat-lay photography, tidy object comparisons, or clean minimalist graphic metaphors.\n\
             - STRICTLY FORBIDDEN: comic panels, webtoon/instatoon line art, cartoon characters, anime faces, dialogue strips, speech bubbles, comic SFX.",
            "comic panels, webtoon, instatoon, cartoon characters, anime style, speech bubbles, dialogue boxes",
        ),
        _ => (
            "modern Korean editorial card-news graphic design, refined minimalist 3D/studio object visual metaphor",
            "consistent editorial design system, cohesive brand palette, sleek studio props",
            "[FORMAT & ART DIRECTION LOCK — MODERN EDITORIAL CARD NEWS DESIGN ONLY]\n\
             - Render as modern editorial card-news visual design, refined minimalist 3D/isometric objects, or sleek studio conceptual photography.\n\
             - STRICTLY FORBIDDEN: comic panels, webtoon/instatoon line art, cartoon characters, anime faces, character dialogue skits, speech bubbles, comic SFX.",
            "comic panels, webtoon, instatoon, cartoon characters, anime style, speech bubbles, dialogue boxes",
        ),
    }
}

fn non_comic_typography_block(
    mode_format: ModeFormat,
    headline: &str,
    body: &str,
    is_edit: bool,
) -> String {
    let (header, layout_rule) = match mode_format {
        ModeFormat::MagazinePhoto => (
            if is_edit {
                "[MAGAZINE EDITORIAL TYPOGRAPHY — PRESERVE UNLESS EDITED]"
            } else {
                "[MAGAZINE EDITORIAL TYPOGRAPHY — NO COMIC BUBBLES, NO BOTTOM DIMMING BAR]"
            },
            "Integrate crisp, refined Korean serif/clean-sans magazine typography naturally into open breathing space of the photograph (e.g., upper corner masthead, centered editorial cover title, subtle side column, or clean split spread). Strictly AVOID generic dark bottom dimming gradient bars and NEVER use comic speech bubbles.",
        ),
        ModeFormat::ChecklistTips => (
            if is_edit {
                "[CHECKLIST GUIDE TYPOGRAPHY — PRESERVE UNLESS EDITED]"
            } else {
                "[CHECKLIST GUIDE TYPOGRAPHY — NO COMIC BUBBLES, NO BOTTOM DIMMING BAR]"
            },
            "Integrate crisp high-contrast Korean guide typography, step badges, O/X or Before/After labels, and clean structured callouts directly into the graphic/flat-lay design. Strictly AVOID repetitive dark bottom dimming boxes and NEVER use comic speech bubbles.",
        ),
        _ => (
            if is_edit {
                "[EDITORIAL CARD NEWS TYPOGRAPHY — PRESERVE UNLESS EDITED]"
            } else {
                "[EDITORIAL CARD NEWS TYPOGRAPHY — NO COMIC BUBBLES, NO BOTTOM DIMMING BAR]"
            },
            "Integrate bold, designer-grade Korean editorial typography (oversized geometric headline, clean index numbering, asymmetric grid or structured callout blocks tailored to this slide) directly into the visual composition. Strictly AVOID placing a generic dark dimming gradient bar at the bottom of every slide and NEVER use comic speech bubbles.",
        ),
    };
    format!(
        "{}\n{}\n- Headline: {}\n- Body Copy: {}",
        header,
        layout_rule,
        non_empty_or(headline.trim(), "(headline)"),
        non_empty_or(body.trim(), "")
    )
}

fn build_mode_style_lock_block(mode_format: ModeFormat, custom_style: Option<&str>) -> Option<String> {
    let is_comic = mode_format == ModeFormat::Comic;
    if is_comic {
        custom_style.map(|cs| {
            format!(
                "[MODE ART STYLE DIRECTIVE — MUST FOLLOW STRICTLY]\n\
                 - Follow this exact visual art style across all slides: {}",
                cs
            )
        })
    } else if let Some(cs) = custom_style {
        Some(format!(
            "[FORMAT & ART DIRECTION LOCK — CUSTOM MODE ART STYLE]\n\
             - PRIMARY ART STYLE (MUST FOLLOW STRICTLY): {}\n\
             - STRICTLY FORBIDDEN: comic panels, comic gutters, speech bubbles, thought clouds, comic SFX, dialogue boxes.",
            cs
        ))
    } else {
        let (_, _, format_lock, _) = non_comic_prompt_profile(mode_format);
        Some(format_lock.to_string())
    }
}

fn build_style_bible_block(
    style_bible: &StyleBible,
    mode_format: ModeFormat,
    custom_style: Option<&str>,
    total_slides: usize,
    for_edit: bool,
) -> String {
    let is_comic = mode_format == ModeFormat::Comic;
    let (art_fallback, motif_fallback, neg_fallback) = if !is_comic {
        let (default_art, motif, _, neg) = non_comic_prompt_profile(mode_format);
        (custom_style.unwrap_or(default_art), motif, neg)
    } else if for_edit {
        (
            custom_style.unwrap_or("consistent series illustration style"),
            "preserve subject identity",
            "character redesign, outfit drift, style shift",
        )
    } else {
        (
            custom_style.unwrap_or("clean modern Korean webtoon line art"),
            "consistent props and visual motif",
            "blurry anatomy, distorted hands, muddy colors",
        )
    };
    let subject_label = if !is_comic {
        "Visual Motif & Design System"
    } else if for_edit {
        "Character / Subject Identity"
    } else {
        "Character / Recurring Subject Identity"
    };
    let header = if for_edit {
        "[SERIES VISUAL BIBLE TO MAINTAIN]".to_string()
    } else {
        format!(
            "[SERIES VISUAL BIBLE — KEEP CONSISTENT ACROSS ALL {} SLIDES]",
            total_slides.max(1)
        )
    };
    let (palette_fb, lighting_fb, comp_label, comp_fb) = if for_edit {
        (
            "consistent series color palette",
            "consistent series lighting",
            "Composition Rule",
            "preserve existing framing",
        )
    } else {
        (
            "warm cream, slate navy, soft coral accent",
            "soft warm studio daylight",
            "Composition & Framing",
            "clear focal hierarchy with clean margin",
        )
    };
    format!(
        "{}\n\
         - Art Style: {}\n\
         - Color Palette: {}\n\
         - Lighting & Mood: {}\n\
         - {}: {}\n\
         - {}: {}\n\
         - Avoid: {}",
        header,
        non_empty_or(&style_bible.art_style, art_fallback),
        non_empty_or(&style_bible.color_palette, palette_fb),
        non_empty_or(&style_bible.lighting_mood, lighting_fb),
        subject_label,
        non_empty_or(&style_bible.character_sheet, motif_fallback),
        comp_label,
        non_empty_or(&style_bible.composition_rule, comp_fb),
        non_empty_or(&style_bible.negative_rules, neg_fallback),
    )
}

fn build_comic_bubbles_block(
    slide: &CardSlide,
    character_sheet: &str,
    for_edit: bool,
) -> Option<String> {
    if slide.is_split_2cut() {
        let b0 = collect_panel_bubbles(&slide.panels[0]);
        let b1 = collect_panel_bubbles(&slide.panels[1]);
        let mut sec = Vec::new();
        let (c1_hdr, c2_hdr) = if for_edit {
            ("CUT 1:", "CUT 2:")
        } else {
            (
                "CUT 1 DIALOGUE (anchored to Cut 1):",
                "CUT 2 DIALOGUE (anchored to Cut 2):",
            )
        };
        if !b0.is_empty() {
            sec.push(format!("{}\n{}", c1_hdr, format_bubbles_for_prompt(&b0, character_sheet)));
        }
        if !b1.is_empty() {
            sec.push(format!("{}\n{}", c2_hdr, format_bubbles_for_prompt(&b1, character_sheet)));
        }
        if sec.is_empty() {
            return None;
        }
        return Some(if for_edit {
            format!(
                "[COMIC DIALOGUE, BUBBLES & SFX — PRESERVE UNLESS EDITED]\n{}",
                sec.join("\n\n")
            )
        } else {
            format!(
                "[COMIC DIALOGUE, BUBBLES & SFX — DYNAMIC WEBTOON FLOW]\n\
                 Speech bubbles, thought bubbles, narration boxes, and SFX MAY freely overlap and cross panel borders/gutters like an authentic manga/webtoon page to guide the reader's eye smoothly from Cut 1 to Cut 2 (never cover character faces).\n\n{}",
                sec.join("\n\n")
            )
        });
    }

    let mut bubbles = collect_slide_bubbles(slide);
    if bubbles.is_empty() && !slide.headline.trim().is_empty() {
        bubbles.push(SpeechBubble {
            speaker: String::new(),
            kind: "speech".to_string(),
            text: slide.headline.trim().to_string(),
            position: String::new(),
        });
    }
    if bubbles.is_empty() {
        return None;
    }
    let formatted = format_bubbles_for_prompt(&bubbles, character_sheet);
    Some(if for_edit {
        format!(
            "[COMIC DIALOGUE, BUBBLES & SFX — PRESERVE UNLESS EDITED]\n\
             Unless the edit instruction changes the dialogue or layout, keep these elements legible:\n{}",
            formatted
        )
    } else {
        format!(
            "[COMIC DIALOGUE, BUBBLES & SFX — RENDER IN READING ORDER]\n{}",
            formatted
        )
    })
}

pub fn build_consistent_slide_prompt(
    style_bible: &StyleBible,
    slide: &CardSlide,
    total_slides: usize,
    spec: &CardNewsSpec,
    ref_roles: &[&str],
    extra_fix_hint: Option<&str>,
    mode_format: ModeFormat,
    mode_style_prompt: Option<&str>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let is_comic = mode_format == ModeFormat::Comic;
    let custom_style = mode_style_prompt.map(str::trim).filter(|s| !s.is_empty());

    if let Some(lock_block) = build_mode_style_lock_block(mode_format, custom_style) {
        parts.push(lock_block);
    }

    parts.push(build_style_bible_block(
        style_bible,
        mode_format,
        custom_style,
        total_slides,
        false,
    ));

    if !ref_roles.is_empty() {
        let role_lines = ref_roles
            .iter()
            .enumerate()
            .map(|(i, r)| format!("- Reference #{}: {}", i + 1, r))
            .collect::<Vec<_>>()
            .join("\n");
        let anti_clone = if !is_comic && slide.index > 0 {
            format!(
                "\nCRITICAL ANTI-CLONE RULE (THIS IS INTERIOR SLIDE {} OF {}, NOT THE COVER):\n\
                 - Copy ONLY the design medium, color palette, lighting, and material aesthetic from the reference image(s).\n\
                 - DO NOT copy the cover's layout or repeat the same hero object/framing.\n\
                 - Every interior slide MUST depict a genuinely distinct visual metaphor, object staging, or camera angle matching this card's topic.",
                slide.index + 1,
                total_slides.max(slide.index + 1)
            )
        } else if slide.index > 0 && slide.is_same_scene() {
            format!(
                "\nSAME-SCENE CONTINUITY LOCK (SLIDE {} OF {} — CONTINUATION OF THE EXACT SAME SCENE/MOMENT):\n\
                 - Reference #1 is the immediately preceding camera shot inside THIS EXACT SAME CONTINUOUS SCENE.\n\
                 - STRICTLY LOCK AND PRESERVE from Reference #1: exact room/location architecture, furniture and table prop placement, weather/time lighting, and EVERY recurring character's face, hair, clothing/outfit, accessories, and baseline posture/position (e.g., if seated at a table or standing in a corner, stay in the same spot wearing the exact same clothes).\n\
                 - DO NOT change clothes, do NOT move into a different room/background, and do NOT invent new unrelated furniture/props.\n\
                 - Change ONLY the camera framing/angle (`camera_shot`), gaze direction, facial expression, and subtle hand/head micro-gesture (`scene_action`), like cutting to a second camera in the exact same movie take (do NOT clone the identical camera crop).",
                slide.index + 1,
                total_slides.max(slide.index + 1)
            )
        } else if slide.index > 0 {
            format!(
                "\nCRITICAL ANTI-CLONE RULE (THIS IS INTERIOR SLIDE {} OF {}, NOT A COVER/THUMBNAIL):\n\
                 - Copy ONLY art medium, color palette, line thickness, lighting, and character face/outfit identity from the reference image(s).\n\
                 - DO NOT copy the reference image's centered poster layout, front-facing static pose, or camera framing.\n\
                 - Every interior slide MUST depict a genuinely new narrative moment with a distinct camera shot and physical action.",
                slide.index + 1,
                total_slides.max(slide.index + 1)
            )
        } else {
            String::new()
        };
        parts.push(format!(
            "[REFERENCE IMAGE INSTRUCTIONS]\n{}{}",
            role_lines, anti_clone
        ));
    } else if slide.index == 0 {
        let anchor_msg = if is_comic {
            "[ANCHOR FRAME INSTRUCTION]\n\
             This is Slide 1 (Series Visual Anchor). Establish a crisp, cohesive art style, palette, and recognizable character/visual identity that Slides 2..N will inherit."
        } else {
            "[ANCHOR FRAME INSTRUCTION]\n\
             This is Slide 1 (Series Visual Anchor). Establish a crisp, cohesive editorial design or photographic medium, palette, and lighting that Slides 2..N will inherit."
        };
        parts.push(anchor_msg.to_string());
    }

    if is_comic && slide.is_split_2cut() {
        let p0 = &slide.panels[0];
        let p1 = &slide.panels[1];
        let panel_layout_desc = non_empty_or(
            &slide.panel_style,
            "dynamic manga/webtoon 2-panel split suited to the scene tension (e.g., diagonal slash divider, asymmetric 35/65 framing, slanted vertical split, or large background panel with an overlapping inset close-up frame — avoid repetitive plain 50/50 horizontal boxes)",
        );
        let overlay_placement =
            "Arrange Cut 1 (first in reading order, top or top-left) and Cut 2 (second in reading order, bottom or bottom-right) with clean panel borders and white/dark comic gutters.";
        let same_scene_lock_bullet = if slide.is_same_scene() {
            "- SAME-SCENE LOCK: Cut 1 continues directly from Reference #1's exact locked background, props, lighting, outfits, and baseline posture (changing only camera framing/expression), and Cut 2 keeps that same locked set and outfits.\n             "
        } else {
            ""
        };
        parts.push(format!(
            "[DYNAMIC 2-PANEL COMIC / WEBTOON PAGE LAYOUT — EXACTLY 2 CUTS]\n\
             - Compose this single page as a dynamic Korean webtoon/manga page containing EXACTLY 2 narrative cuts (Cut 1 and Cut 2).\n\
             - Panel Layout Style: {}\n\
             - {}\n\
             - STRICTLY FORBIDDEN: Do NOT draw 3 panels, 4 panels, or tiny multi-grid collages. Keep strictly 2 distinct cuts.\n\
             - Maintain strict character/outfit/lighting continuity from Cut 1 to Cut 2.\n\
             {}- Slide Position: {} of {} (Role: {}), Target Aspect Ratio: {} ({}x{})\n\
             - Continuity Link from Previous Slide: {}\n\
             - CUT 1 (1 of 2, first in reading order):\n\
               * Camera Shot: {}\n\
               * Action: {}\n\
               * Visual Description: {}\n\
             - CUT 2 (2 of 2, immediate sequential follow-up to Cut 1):\n\
               * Camera Shot: {}\n\
               * Action: {}\n\
               * Visual Description: {}",
            panel_layout_desc,
            overlay_placement,
            same_scene_lock_bullet,
            slide.index + 1,
            total_slides.max(slide.index + 1),
            non_empty_or(&slide.role, "body"),
            spec.aspect_ratio,
            spec.width,
            spec.height,
            non_empty_or(&slide.continuity_note, "matches series palette and lighting"),
            non_empty_or(&p0.camera_shot, "medium narrative shot"),
            non_empty_or(&p0.scene_action, &p0.visual_prompt),
            non_empty_or(&p0.visual_prompt, &p0.headline),
            non_empty_or(&p1.camera_shot, "distinct reaction or close-up shot"),
            non_empty_or(&p1.scene_action, &p1.visual_prompt),
            non_empty_or(&p1.visual_prompt, &p1.headline)
        ));

        if let Some(bubbles_block) =
            build_comic_bubbles_block(slide, &style_bible.character_sheet, false)
        {
            parts.push(bubbles_block);
        }
    } else if !is_comic {
        let header = match mode_format {
            ModeFormat::MagazinePhoto => "[THIS CARD'S EDITORIAL PHOTOGRAPHY SCENE]",
            ModeFormat::ChecklistTips => "[THIS CARD'S CHECKLIST / COMPARISON VISUAL]",
            _ => "[THIS CARD'S UNIQUE VISUAL CONCEPT]",
        };
        let concept_label = match mode_format {
            ModeFormat::MagazinePhoto => "Photographic Subject & Moment",
            ModeFormat::ChecklistTips => "Checklist Visual Metaphor / Comparison",
            _ => "Visual Concept & Subject",
        };
        parts.push(format!(
            "{}\n\
             - Slide Position: {} of {} (Role: {})\n\
             - Target Aspect Ratio: {} ({}x{})\n\
             - Required Camera Shot: {}\n\
             - {}: {}\n\
             - What MUST Visually Change vs Cover/Previous Slide: {}\n\
             - Visual Description: {}\n\
             - Design Continuity Link: {}",
            header,
            slide.index + 1,
            total_slides.max(slide.index + 1),
            non_empty_or(&slide.role, if slide.index == 0 { "cover" } else { "body" }),
            spec.aspect_ratio,
            spec.width,
            spec.height,
            non_empty_or(
                &slide.camera_shot,
                if slide.index == 0 {
                    "clean hero composition with clear focal anchor"
                } else {
                    "distinct overhead, macro, or angled perspective different from slide 1"
                }
            ),
            concept_label,
            non_empty_or(&slide.scene_action, &slide.visual_prompt),
            non_empty_or(
                &slide.delta_from_prev,
                "Distinct subject staging, camera angle, and visual metaphor from cover and previous card"
            ),
            non_empty_or(&slide.visual_prompt, &slide.headline),
            non_empty_or(&slide.continuity_note, "matches series color palette, lighting, and design system")
        ));

        parts.push(non_comic_typography_block(
            mode_format,
            &slide.headline,
            &slide.body_text,
            false,
        ));
    } else {
        let (delta_label, delta_fallback) = if slide.is_same_scene() {
            (
                "Camera Framing & Expression Shift (KEEP same background, props, outfit & baseline posture locked)",
                "Different camera angle/framing and subtle expression change while strictly keeping the exact same background, props, outfit, and baseline posture",
            )
        } else {
            (
                "What MUST Visually Change vs Cover/Previous Slide",
                "Distinct camera angle, changed background context, active progression of the story",
            )
        };
        parts.push(format!(
            "[THIS SLIDE'S UNIQUE SCENE & NARRATIVE PROGRESSION]\n\
             - Slide Position: {} of {} (Role: {})\n\
             - Target Aspect Ratio: {} ({}x{})\n\
             - Required Camera Shot: {}\n\
             - Specific Story Action: {}\n\
             - {}: {}\n\
             - Scene Visual Description: {}\n\
             - Continuity Link: {}",
            slide.index + 1,
            total_slides.max(slide.index + 1),
            non_empty_or(&slide.role, if slide.index == 0 { "cover" } else { "body" }),
            spec.aspect_ratio,
            spec.width,
            spec.height,
            non_empty_or(
                &slide.camera_shot,
                if slide.index == 0 {
                    "medium wide establishing shot"
                } else {
                    "dynamic narrative angle different from slide 1"
                }
            ),
            non_empty_or(&slide.scene_action, &slide.visual_prompt),
            delta_label,
            non_empty_or(&slide.delta_from_prev, delta_fallback),
            non_empty_or(&slide.visual_prompt, &slide.headline),
            non_empty_or(&slide.continuity_note, "matches series palette and lighting")
        ));

        if let Some(bubbles_block) =
            build_comic_bubbles_block(slide, &style_bible.character_sheet, false)
        {
            parts.push(bubbles_block);
        }
    }

    if let Some(hint) = extra_fix_hint.map(str::trim).filter(|h| !h.is_empty()) {
        parts.push(format!(
            "[MANDATORY CONSISTENCY / PROGRESSION CORRECTION]\n\
             Fix this issue identified in the previous draft: {}",
            hint
        ));
    }

    parts.join("\n\n")
}

pub fn build_targeted_edit_prompt(
    style_bible: &StyleBible,
    slide: &CardSlide,
    total_slides: usize,
    spec: &CardNewsSpec,
    ref_roles: &[&str],
    edit_instruction: &str,
    mode_format: ModeFormat,
    mode_style_prompt: Option<&str>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    let is_comic = mode_format == ModeFormat::Comic;
    let custom_style = mode_style_prompt.map(str::trim).filter(|s| !s.is_empty());

    if let Some(lock_block) = build_mode_style_lock_block(mode_format, custom_style) {
        parts.push(lock_block);
    }
    let role_lines = ref_roles
        .iter()
        .enumerate()
        .map(|(i, r)| format!("- Reference #{}: {}", i + 1, r))
        .collect::<Vec<_>>()
        .join("\n");

    let secondary_ref_rule = if ref_roles.len() > 1 {
        if is_comic {
            "\n- Reference #2+ are SECONDARY consistency guardrails ONLY (verify character face/hair/outfit identity and series art style — NEVER copy Reference #2+'s background, pose, or framing into Reference #1 unless the edit instruction explicitly asks to match them)."
        } else {
            "\n- Reference #2+ are SECONDARY design/tone guardrails ONLY (verify series palette, lighting, and visual medium — NEVER copy Reference #2+'s layout or subject into Reference #1 unless requested)."
        }
    } else {
        ""
    };

    let preservation_body = if is_comic {
        format!(
            "STRICT IN-PLACE PRESERVATION RULE:\n\
             - Reference #1 is the EXACT source canvas for Slide {} to edit in-place. Keep EVERY character's face, eyes, hair, age, body proportions, clothing/outfit, accessories, pose, background architecture, furniture/props, lighting, color palette, art medium, line weight, and camera framing pixel-consistently EXCEPT for the specific localized change requested below.\n\
             - Do NOT redraw the scene from scratch, invent a new character design, swap outfits, or change the camera framing/background unless explicitly instructed.{}",
            slide.index + 1,
            secondary_ref_rule
        )
    } else {
        format!(
            "STRICT IN-PLACE PRESERVATION RULE:\n\
             - Reference #1 is the EXACT source canvas for Slide {} to edit in-place. Keep the existing photographic/editorial medium, lighting, color palette, surface textures, props, and composition consistent EXCEPT for the specific localized change requested below.\n\
             - Do NOT convert this into cartoon/comic art, add speech bubbles, or redesign the entire composition from scratch unless explicitly instructed.{}",
            slide.index + 1,
            secondary_ref_rule
        )
    };

    parts.push(format!(
        "[TARGETED IMAGE EDIT ON SLIDE {} OF {}]\n\
         {}\n\n\
         {}\n\
         - Target Aspect Ratio: {} ({}x{})",
        slide.index + 1,
        total_slides.max(slide.index + 1),
        role_lines,
        preservation_body,
        spec.aspect_ratio,
        spec.width,
        spec.height
    ));

    parts.push(format!(
        "[USER EDIT INSTRUCTION — APPLY ONLY THIS CHANGE]\n\
         Apply this visual modification to Reference #1 (note: instructions may be written in Korean — interpret their visual meaning and do NOT render the instruction text itself onto the image):\n{}",
        edit_instruction.trim()
    ));

    let same_scene_note = if is_comic && slide.is_same_scene() {
        "\n- Same-Scene Continuity: Keep the locked room/background, props, lighting, and character outfits consistent with the immediately preceding slide."
    } else {
        ""
    };
    if is_comic && slide.is_split_2cut() {
        let p0 = &slide.panels[0];
        let p1 = &slide.panels[1];
        parts.push(format!(
            "[EXISTING SLIDE SCENE TO KEEP INTACT (UNLESS EXPLICITLY CHANGED ABOVE)]\n\
             - Cut 1: Shot={}, Action={}, Visual={}\n\
             - Cut 2: Shot={}, Action={}, Visual={}\n\
             - Continuity Note: {}{}",
            non_empty_or(&p0.camera_shot, "keep Reference #1 Cut 1 framing"),
            non_empty_or(&p0.scene_action, &p0.visual_prompt),
            non_empty_or(&p0.visual_prompt, &p0.headline),
            non_empty_or(&p1.camera_shot, "keep Reference #1 Cut 2 framing"),
            non_empty_or(&p1.scene_action, &p1.visual_prompt),
            non_empty_or(&p1.visual_prompt, &p1.headline),
            non_empty_or(&slide.continuity_note, "preserve exact scene continuity"),
            same_scene_note
        ));
    } else {
        parts.push(format!(
            "[EXISTING SLIDE SCENE TO KEEP INTACT (UNLESS EXPLICITLY CHANGED ABOVE)]\n\
             - Camera Shot: {}\n\
             - Visual Concept / Action: {}\n\
             - Visual Description: {}\n\
             - Continuity Note: {}{}",
            non_empty_or(&slide.camera_shot, "keep Reference #1 framing"),
            non_empty_or(&slide.scene_action, &slide.visual_prompt),
            non_empty_or(&slide.visual_prompt, &slide.headline),
            non_empty_or(&slide.continuity_note, "preserve exact visual continuity"),
            same_scene_note
        ));
    }

    parts.push(build_style_bible_block(
        style_bible,
        mode_format,
        custom_style,
        total_slides,
        true,
    ));

    if is_comic && slide.is_split_2cut() {
        parts.push(format!(
            "[2-PANEL COMIC LAYOUT PRESERVATION]\n\
             Preserve the dynamic 2-cut comic/webtoon layout ({}) and allow speech bubbles/narration boxes to cross panel borders naturally unless the edit instruction explicitly asks to change the layout.",
            non_empty_or(&slide.panel_style, "2-panel manga/webtoon split")
        ));
    }

    if !is_comic {
        parts.push(non_comic_typography_block(
            mode_format,
            &slide.headline,
            &slide.body_text,
            true,
        ));
    } else if let Some(bubbles_block) =
        build_comic_bubbles_block(slide, &style_bible.character_sheet, true)
    {
        parts.push(bubbles_block);
    }

    parts.join("\n\n")
}

fn normalize_bubble_kind(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "thought" | "속마음" => "thought".to_string(),
        "narration" | "caption" | "나레이션" => "narration".to_string(),
        "sfx" | "sound" | "효과음" => "sfx".to_string(),
        _ => "speech".to_string(),
    }
}

fn normalize_bubble_list(raw: &[SpeechBubble], limit: usize) -> Vec<SpeechBubble> {
    raw.iter()
        .filter_map(|b| {
            let text = b.text.trim();
            if text.is_empty() {
                return None;
            }
            Some(SpeechBubble {
                speaker: b.speaker.trim().to_string(),
                kind: normalize_bubble_kind(&b.kind),
                text: text.to_string(),
                position: b.position.trim().to_string(),
            })
        })
        .take(limit)
        .collect()
}

pub fn collect_panel_bubbles(panel: &SlidePanel) -> Vec<SpeechBubble> {
    normalize_bubble_list(&panel.speech_bubbles, 4)
}

pub fn collect_slide_bubbles(slide: &CardSlide) -> Vec<SpeechBubble> {
    let mut out = normalize_bubble_list(&slide.speech_bubbles, 6);

    if out.is_empty() && !slide.speech_bubble.trim().is_empty() {
        out.push(SpeechBubble {
            speaker: String::new(),
            kind: "speech".to_string(),
            text: slide.speech_bubble.trim().to_string(),
            position: String::new(),
        });
    }
    out
}

fn is_non_character_speaker(speaker: &str) -> bool {
    matches!(
        speaker.trim().to_ascii_lowercase().as_str(),
        "" | "나레이션" | "내레이션" | "narration" | "caption" | "효과음" | "sfx" | "sound"
    )
}

fn parse_character_sheet_entry(raw_seg: &str) -> Option<(Vec<String>, String)> {
    let mut seg = raw_seg.trim();
    if seg.is_empty() {
        return None;
    }
    if let Some(after_open) = seg.strip_prefix('[') {
        if let Some(close) = after_open.find(']') {
            let tag = after_open[..close].trim();
            let rest = after_open[close + 1..].trim();
            let tag_lower = tag.to_ascii_lowercase();
            let looks_like_ep_tag = tag.contains("화")
                || tag.contains("신규")
                || tag_lower.contains("ep")
                || rest.contains('[')
                || rest.contains('(')
                || rest.contains(':');
            if looks_like_ep_tag && !rest.is_empty() {
                seg = rest;
            }
        }
    }

    let (label_part, desc_part) = if let Some(open) = seg.find('[') {
        let rel_close = seg[open + 1..].find(']')?;
        (
            seg[..open].trim(),
            seg[open + 1..open + 1 + rel_close].trim(),
        )
    } else if let Some(open) = seg.find('(') {
        let rel_close = seg[open + 1..].find(')')?;
        (
            seg[..open].trim(),
            seg[open + 1..open + 1 + rel_close].trim(),
        )
    } else if let Some(colon) = seg.find(':') {
        let label = seg[..colon].trim();
        let desc = seg[colon + 1..].trim();
        if label.chars().count() > 40 {
            return None;
        }
        (label, desc)
    } else if let Some(comma) = seg.find(',') {
        let label = seg[..comma].trim();
        let desc = seg[comma + 1..].trim();
        if label.chars().count() > 30 || label.split_whitespace().count() > 3 {
            return None;
        }
        (label, desc)
    } else {
        return None;
    };

    if label_part.is_empty() || desc_part.is_empty() {
        return None;
    }
    let aliases: Vec<String> = label_part
        .split(['/', '|', '·', '(', ')'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if aliases.is_empty() {
        None
    } else {
        Some((aliases, desc_part.to_string()))
    }
}

/// Resolve a bubble's speaker label (usually Korean) to its visual description from `character_sheet`.
pub fn resolve_speaker_visual_cue(speaker: &str, character_sheet: &str) -> Option<String> {
    let speaker = speaker.trim();
    if is_non_character_speaker(speaker) || character_sheet.trim().is_empty() {
        return None;
    }
    let speaker_lower = speaker.to_lowercase();
    let entries: Vec<(Vec<String>, String)> = character_sheet
        .split([';', '\n'])
        .filter_map(parse_character_sheet_entry)
        .collect();

    for (aliases, desc) in &entries {
        if aliases.iter().any(|a| a.to_lowercase() == speaker_lower) {
            return Some(desc.clone());
        }
    }

    let speaker_chars = speaker_lower.chars().count();
    if speaker_chars < 2 {
        return None;
    }
    let mut best_match: Option<(usize, String)> = None;
    for (aliases, desc) in entries {
        for alias in aliases {
            let alias_lower = alias.to_lowercase();
            let alias_chars = alias_lower.chars().count();
            if alias_chars < 2 {
                continue;
            }
            if speaker_lower.contains(&alias_lower) || alias_lower.contains(&speaker_lower) {
                let score = alias_chars.min(speaker_chars);
                if best_match.as_ref().map_or(true, |(best, _)| score > *best) {
                    best_match = Some((score, desc.clone()));
                }
            }
        }
    }
    best_match.map(|(_, desc)| desc)
}

fn format_bubbles_for_prompt(bubbles: &[SpeechBubble], character_sheet: &str) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(bubbles.len() + 3);
    let mut has_speaker_attribution = false;
    for (idx, b) in bubbles.iter().enumerate() {
        let style = match b.kind.as_str() {
            "thought" => "fluffy cloud thought bubble",
            "narration" => "clean rectangular narration caption box",
            "sfx" => "stylized hand-lettered Korean comic sound-effect (SFX)",
            _ => "white oval comic speech bubble with pointer tail",
        };
        let mut meta = Vec::new();
        let speaker = b.speaker.trim();
        match b.kind.as_str() {
            "narration" => {
                meta.push("NO pointer tail".to_string());
            }
            "sfx" => {
                meta.push("NO speech bubble or tail".to_string());
                if !is_non_character_speaker(speaker) {
                    meta.push(format!("near: {}", speaker));
                }
            }
            "thought" => {
                if !is_non_character_speaker(speaker) {
                    has_speaker_attribution = true;
                    if let Some(cue) = resolve_speaker_visual_cue(speaker, character_sheet) {
                        meta.push(format!(
                            "thinker: {} [VISUAL IDENTITY: {}] — trailing thought-dots MUST point directly to this character's head (NOT to any other character)",
                            speaker, cue
                        ));
                    } else {
                        meta.push(format!(
                            "thinker: {} — trailing thought-dots MUST point directly to this speaker's head",
                            speaker
                        ));
                    }
                }
            }
            _ => {
                if !is_non_character_speaker(speaker) {
                    has_speaker_attribution = true;
                    if let Some(cue) = resolve_speaker_visual_cue(speaker, character_sheet) {
                        meta.push(format!(
                            "speaker: {} [VISUAL IDENTITY: {}] — pointer tail MUST point directly to this character's mouth/head (NOT to any other character)",
                            speaker, cue
                        ));
                    } else {
                        meta.push(format!(
                            "speaker: {} — pointer tail MUST point directly to this speaker's mouth/head",
                            speaker
                        ));
                    }
                }
            }
        }
        if !b.position.is_empty() {
            meta.push(format!("position: {}", b.position));
        }
        let meta_str = if meta.is_empty() {
            String::new()
        } else {
            format!(" ({})", meta.join(", "))
        };
        lines.push(format!(
            "#{} [{}]{}: exact Korean text \"{}\"",
            idx + 1,
            style,
            meta_str,
            b.text
        ));
    }
    if has_speaker_attribution {
        lines.push(
            "STRICT SPEAKER-TAIL ATTRIBUTION: Match every speech/thought bubble's pointer tail or thought-dots STRICTLY to the character described in [VISUAL IDENTITY: ...]. Place each bubble near its speaker's actual position in the frame so tails never cross over another character or attach to the wrong person."
                .to_string(),
        );
    }
    if bubbles.len() > 1 {
        lines.push(
            "Arrange all bubbles cleanly in comic reading order (top-left -> bottom-right) with comfortable spacing so bubbles never overlap each other or cover character faces.".to_string(),
        );
    }
    lines.push("Render every Korean Hangul character crisply and legibly. Do NOT add extra random or garbled text.".to_string());
    lines.join("\n")
}

fn non_empty_or<'a>(primary: &'a str, fallback: &'a str) -> &'a str {
    let t = primary.trim();
    if t.is_empty() {
        fallback.trim()
    } else {
        t
    }
}

pub fn resolve_slide_references(
    ref_strategy: &str,
    slide_idx: usize,
    anchor_path: Option<&Path>,
    prev_path: Option<&Path>,
    biz_ref_path: Option<&Path>,
    deck_ref_path: Option<&Path>,
    bundle_refs: &[PathBuf],
    provider: &str,
    same_scene: bool,
) -> (Vec<PathBuf>, Vec<&'static str>) {
    let valid = |opt: Option<&Path>| -> Option<PathBuf> {
        opt.filter(|p| p.is_file()).map(Path::to_path_buf)
    };
    let anchor = valid(anchor_path);
    let prev = valid(prev_path);
    let biz = valid(biz_ref_path);
    let deck_ref = valid(deck_ref_path);
    let valid_bundle: Vec<PathBuf> = bundle_refs.iter().filter(|p| p.is_file()).cloned().collect();
    let multi_ref_ok = !provider.trim().eq_ignore_ascii_case("deapi");

    let mut paths: Vec<PathBuf> = Vec::new();
    let mut roles: Vec<&'static str> = Vec::new();
    let max_refs = if multi_ref_ok { 3 } else { 1 };

    fn push_ref(
        paths: &mut Vec<PathBuf>,
        roles: &mut Vec<&'static str>,
        max_refs: usize,
        p: PathBuf,
        role: &'static str,
    ) {
        if paths.len() < max_refs && !paths.contains(&p) {
            paths.push(p);
            roles.push(role);
        }
    }

    if slide_idx == 0 {
        if let Some(dr) = deck_ref {
            push_ref(
                &mut paths,
                &mut roles,
                max_refs,
                dr,
                "User-attached reference image (adopt its visual subject, aesthetic mood, and design language as the series anchor)",
            );
        } else {
            for b in valid_bundle.into_iter().take(2) {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    b,
                    "User-attached reference bundle image (incorporate its subject, style, or aesthetic mood into this opening anchor)",
                );
            }
        }
        if ref_strategy == "business_anchor" || paths.is_empty() {
            if let Some(b) = biz {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    b,
                    "Real business/product reference photo (keep real subject appearance while establishing editorial tone)",
                );
            }
        }
        return (paths, roles);
    }

    if same_scene {
        if let Some(p) = prev {
            push_ref(
                &mut paths,
                &mut roles,
                max_refs,
                p,
                "IMMEDIATELY PREVIOUS SHOT OF THE EXACT SAME CONTINUOUS SCENE (LOCK exact background set, props, lighting, character outfits, hair, and baseline posture/placement — change ONLY camera framing/angle and subtle expression/gesture)",
            );
            if multi_ref_ok {
                if let Some(dr) = deck_ref {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr,
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
                if let Some(a) = anchor {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        a,
                        "Series Visual Anchor (match art medium, line weight, and color grading)",
                    );
                }
                if ref_strategy == "business_anchor" {
                    if let Some(b) = biz {
                        push_ref(
                            &mut paths,
                            &mut roles,
                            max_refs,
                            b,
                            "Real business/product reference photo (preserve real subject details in this new angle)",
                        );
                    }
                }
            }
            return (paths, roles);
        }
    }

    match ref_strategy {
        "hybrid_chain" => {
            if !multi_ref_ok {
                if let Some(dr) = deck_ref.as_ref() {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr.clone(),
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and series art style in this new action)",
                    );
                }
            }
            if let Some(a) = anchor {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    a,
                    "Series Visual Anchor / Character Sheet (preserve exact art style, line weight, palette, character identity)",
                );
            }
            if multi_ref_ok {
                if let Some(p) = prev {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        p,
                        "Immediately previous slide (maintain lighting/prop continuity, advance to the NEXT camera shot and action)",
                    );
                }
                if let Some(dr) = deck_ref {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr,
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
            }
        }
        "prev_chain" => {
            if !multi_ref_ok {
                if let Some(dr) = deck_ref.as_ref() {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr.clone(),
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
            }
            if let Some(p) = prev.or(anchor) {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    p,
                    "Previous slide (carry over style and subject, advance to the NEXT moment)",
                );
            }
            if multi_ref_ok {
                if let Some(dr) = deck_ref {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr,
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
            }
        }
        "business_anchor" => {
            if let Some(dr) = deck_ref {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    dr,
                    "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                );
            }
            if let Some(b) = biz {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    b,
                    "Real business/product reference photo (preserve real subject details in this new angle)",
                );
            }
            if let Some(a) = anchor {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    a,
                    "Series Visual Anchor (match color grading, lighting, editorial atmosphere)",
                );
            }
        }
        _ => {
            // anchor_lock
            if !multi_ref_ok {
                if let Some(dr) = deck_ref.as_ref() {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr.clone(),
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
            }
            if let Some(a) = anchor {
                push_ref(
                    &mut paths,
                    &mut roles,
                    max_refs,
                    a,
                    "Series Visual Anchor (preserve exact art style, palette, and motif; do NOT repeat cover framing)",
                );
            }
            if multi_ref_ok {
                if let Some(dr) = deck_ref {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        dr,
                        "Assigned character/scene continuity anchor reference (preserve exact face, hair, outfit, and visual identity in this new action)",
                    );
                }
                if let Some(b) = biz {
                    push_ref(
                        &mut paths,
                        &mut roles,
                        max_refs,
                        b,
                        "Real business/product photo to incorporate naturally into this slide",
                    );
                }
            }
        }
    }

    (paths, roles)
}

// ---------- 2-Wave Parallel Generation Engine ----------

pub fn should_run_wave2_parallel(ref_strategy: &str, edit_from_current: bool) -> bool {
    edit_from_current || ref_strategy.trim() != "prev_chain"
}

/// Partition Wave 2 target slide indices into parallel batches so any `same_scene` slide
/// executes after its predecessor (`idx - 1`) has produced a real `prev_ref` image, while
/// unblocked `new_scene` slides still run together in parallel.
pub fn partition_wave2_batches(wave2_targets: &[usize], slides: &[CardSlide]) -> Vec<Vec<usize>> {
    let mut pending: Vec<usize> = wave2_targets.to_vec();
    let mut batches: Vec<Vec<usize>> = Vec::new();
    while !pending.is_empty() {
        let mut ready: Vec<usize> = pending
            .iter()
            .copied()
            .filter(|&idx| {
                let is_same = slides
                    .iter()
                    .find(|s| s.index == idx)
                    .map(CardSlide::is_same_scene)
                    .unwrap_or(false);
                if !is_same || idx == 0 {
                    true
                } else {
                    !pending.contains(&(idx - 1))
                }
            })
            .collect();
        if ready.is_empty() {
            ready.push(pending[0]);
        }
        pending.retain(|idx| !ready.contains(idx));
        batches.push(ready);
    }
    batches
}

fn build_slide_prompt_input(
    req: &GenerateCardSlidesRequest,
    slide: &CardSlide,
    slide_paths: &HashMap<usize, PathBuf>,
    bundle_refs: &[PathBuf],
    total_slides: usize,
) -> (ImagePromptInput, &'static str) {
    let slide_idx = slide.index;
    let anchor_ref = slide_paths.get(&0).map(PathBuf::as_path);
    let prev_ref = if slide_idx > 0 {
        slide_paths.get(&(slide_idx - 1)).map(PathBuf::as_path)
    } else {
        None
    };
    let biz_ref = slide
        .biz_ref_index
        .and_then(|bi| req.biz_ref_paths.get(bi))
        .map(String::as_str)
        .map(Path::new)
        .filter(|p| p.is_file());
    let deck_ref = slide
        .deck_ref_index
        .and_then(|di| req.deck_ref_paths.get(di))
        .map(String::as_str)
        .map(Path::new)
        .filter(|p| p.is_file());

    let fix_hint = req
        .fix_hints
        .get(&slide_idx)
        .map(String::as_str)
        .map(str::trim)
        .filter(|h| !h.is_empty());
    let current_slide_path = slide_paths.get(&slide_idx).cloned();
    let multi_ref_ok = !req.provider.trim().eq_ignore_ascii_case("deapi");

    let mode_format = classify_mode_format(
        &req.mode_id,
        &req.ref_strategy,
        &req.overlay_theme,
        if slide.is_split_2cut() { "webtoon_2cut" } else { "single" },
    );

    let mode_style_prompt = Some(req.mode_style_prompt.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let (ref_paths, prompt, gen_mode_label) =
        if req.edit_from_current && current_slide_path.is_some() && fix_hint.is_some() {
            let cur = current_slide_path.unwrap();
            let mut edit_refs = vec![cur.clone()];
            let mut edit_roles = vec![
                "CURRENT image of this slide to modify in-place (preserve exact character faces, outfits, background, lighting, style, and composition except what the user asked to change)",
            ];
            if multi_ref_ok {
                if slide.is_same_scene() {
                    if let Some(p) = prev_ref {
                        if p != cur.as_path() && !edit_refs.contains(&p.to_path_buf()) {
                            edit_refs.push(p.to_path_buf());
                            edit_roles.push("Secondary same-scene continuity reference (verify locked room/background, props, and outfits — do NOT copy its camera crop)");
                        }
                    }
                }
                if let Some(a) = anchor_ref {
                    if a != cur.as_path()
                        && !edit_refs.contains(&a.to_path_buf())
                        && edit_refs.len() < 3
                    {
                        edit_refs.push(a.to_path_buf());
                        edit_roles.push("Secondary Series Visual Anchor (verify character identity and art style ONLY — NEVER copy its background, pose, or layout)");
                    }
                }
                if slide_idx == 0 && edit_refs.len() < 3 {
                    if let Some(sec) = deck_ref
                        .or_else(|| bundle_refs.first().map(PathBuf::as_path))
                        .or(biz_ref)
                    {
                        if sec != cur.as_path() && !edit_refs.contains(&sec.to_path_buf()) {
                            edit_refs.push(sec.to_path_buf());
                            edit_roles.push("Secondary series consistency guardrail (preserve subject identity and style — edit Reference #1 in-place)");
                        }
                    }
                } else if let Some(dr) = deck_ref.or(biz_ref) {
                    if dr != cur.as_path()
                        && !edit_refs.contains(&dr.to_path_buf())
                        && edit_refs.len() < 3
                    {
                        edit_refs.push(dr.to_path_buf());
                        edit_roles.push("Additional user-attached reference photo (secondary identity guardrail)");
                    }
                }
            }
            let edit_prompt = build_targeted_edit_prompt(
                &req.style_bible,
                slide,
                total_slides,
                &req.spec,
                &edit_roles,
                fix_hint.unwrap(),
                mode_format,
                mode_style_prompt,
            );
            (edit_refs, edit_prompt, "img2img_edit")
        } else {
            let (mut ref_paths, mut ref_roles) = resolve_slide_references(
                &req.ref_strategy,
                slide_idx,
                anchor_ref,
                prev_ref,
                biz_ref,
                deck_ref,
                bundle_refs,
                &req.provider,
                slide.is_same_scene(),
            );
            if slide_idx == 0 && ref_paths.is_empty() && req.target_indices == [0] {
                if let Some((_, existing_p)) = slide_paths
                    .iter()
                    .filter(|(&idx, p)| idx > 0 && p.is_file())
                    .min_by_key(|(&idx, _)| idx)
                {
                    ref_paths.push(existing_p.clone());
                    ref_roles.push("Existing interior slide in this deck (match art style, palette, and character identity while keeping Slide 1 cover framing)");
                }
            }
            let prompt = build_consistent_slide_prompt(
                &req.style_bible,
                slide,
                total_slides,
                &req.spec,
                &ref_roles,
                fix_hint,
                mode_format,
                mode_style_prompt,
            );
            let mode_lbl = if ref_paths.is_empty() {
                "txt2img"
            } else {
                "img2img"
            };
            (ref_paths, prompt, mode_lbl)
        };

    let primary_ref = ref_paths.first().map(|p| p.to_string_lossy().to_string());
    let extra_refs: Vec<String> = ref_paths
        .iter()
        .skip(1)
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    (
        ImagePromptInput {
            index: slide_idx,
            prompt,
            caption: slide.headline.clone(),
            ref_image_path: primary_ref,
            extra_ref_paths: extra_refs,
            aspect_ratio: Some(req.spec.aspect_ratio.clone()),
            width: Some(req.spec.width),
            height: Some(req.spec.height),
        },
        gen_mode_label,
    )
}

pub async fn generate_cardnews_slides(
    req: &GenerateCardSlidesRequest,
    settings: &ImageSettings,
    agy_path: Option<&str>,
    images_root: &Path,
    on_progress: &(dyn Fn(CardSlideProgress) + Send + Sync),
) -> Result<Vec<CardSlideGeneratedItem>, String> {
    if req.slides.is_empty() {
        return Err("INVALID_INPUT|생성할 슬라이드가 없습니다.".to_string());
    }

    let safe_deck_id = sanitize_id(&req.deck_id);
    let deck_dir = images_root.join(&safe_deck_id);
    std::fs::create_dir_all(&deck_dir)
        .map_err(|e| format!("카드뉴스 이미지 폴더 생성 실패: {}", e))?;

    let mut slide_paths: HashMap<usize, PathBuf> = HashMap::new();
    for s in &req.slides {
        if let Some(ref p_str) = s.image_path {
            let p = PathBuf::from(p_str.trim());
            if p.is_file() {
                slide_paths.insert(s.index, p);
            }
        }
    }

    let mut targets: Vec<usize> = if req.target_indices.is_empty() {
        req.slides.iter().map(|s| s.index).collect()
    } else {
        req.target_indices.clone()
    };
    targets.sort_unstable();
    targets.dedup();
    targets.retain(|idx| req.slides.iter().any(|s| s.index == *idx));

    if targets.is_empty() {
        return Err("INVALID_INPUT|생성할 대상 슬라이드가 없습니다.".to_string());
    }

    let bundle_refs: Vec<PathBuf> = req
        .deck_ref_paths
        .iter()
        .map(|p| PathBuf::from(p.trim()))
        .filter(|p| p.is_file())
        .collect();

    let total_targets = targets.len();
    let total_slides = req.slides.len();
    let mut generated = Vec::with_capacity(total_targets);
    let completed_count = AtomicUsize::new(0);

    // Wave 1: Generate Slide 0 (Visual Anchor) first when included and not editing from current image.
    let run_anchor_wave1 =
        targets.contains(&0) && !(req.edit_from_current && slide_paths.contains_key(&0));
    let mut wave2_targets = targets.clone();

    if run_anchor_wave1 {
        wave2_targets.retain(|&idx| idx != 0);
        if let Some(slide0) = req.slides.iter().find(|s| s.index == 0) {
            let (input0, mode0) =
                build_slide_prompt_input(req, slide0, &slide_paths, &bundle_refs, total_slides);
            on_progress(CardSlideProgress {
                deck_id: safe_deck_id.clone(),
                slide_index: 0,
                completed: 0,
                total: total_targets,
                stage: "generating".to_string(),
                message: if total_targets > 1 {
                    format!("1단계 앵커(1장) 우선 생성 중 ({})...", mode0)
                } else {
                    format!("1/1장 생성 중 ({})...", mode0)
                },
                image_path: None,
                thumb_data_url: None,
                generation_mode: Some(mode0.to_string()),
                provider: Some(req.provider.clone()),
                model: req.model.clone(),
            });

            let sub_progress = |_msg: &str| {};
            let mut batch_res = generate_images_batch_with_callback(
                &deck_dir,
                "slide",
                &req.provider,
                req.model.as_deref(),
                &[input0],
                settings,
                agy_path,
                &sub_progress,
                &|_| {},
            )
            .await?;

            let item = batch_res.pop().ok_or_else(|| {
                "IMAGE_GEN_ERROR|1번 슬라이드(앵커) 이미지를 생성하지 못했습니다.".to_string()
            })?;
            slide_paths.insert(0, PathBuf::from(&item.path));
            let done_now = completed_count.fetch_add(1, Ordering::SeqCst) + 1;

            on_progress(CardSlideProgress {
                deck_id: safe_deck_id.clone(),
                slide_index: 0,
                completed: done_now,
                total: total_targets,
                stage: "slide_done".to_string(),
                message: "1번 슬라이드(앵커) 생성 완료".to_string(),
                image_path: Some(item.path.clone()),
                thumb_data_url: Some(item.thumb_data_url.clone()),
                generation_mode: Some(item.mode.clone()),
                provider: Some(item.provider.clone()),
                model: Some(item.model.clone()),
            });

            generated.push(CardSlideGeneratedItem {
                index: 0,
                image_path: item.path,
                provider: item.provider,
                model: item.model,
                generation_mode: item.mode,
                width: item.width,
                height: item.height,
                thumb_data_url: item.thumb_data_url,
            });
        }
    }

    if wave2_targets.is_empty() {
        return Ok(generated);
    }

    // Wave 2: Sequential only for strict `prev_chain`, parallel for everything else!
    if !should_run_wave2_parallel(&req.ref_strategy, req.edit_from_current)
        && wave2_targets.len() > 1
    {
        for slide_idx in wave2_targets {
            let Some(slide) = req.slides.iter().find(|s| s.index == slide_idx) else {
                continue;
            };
            let (input, gen_mode_label) =
                build_slide_prompt_input(req, slide, &slide_paths, &bundle_refs, total_slides);
            let done_before = completed_count.load(Ordering::SeqCst);
            on_progress(CardSlideProgress {
                deck_id: safe_deck_id.clone(),
                slide_index: slide_idx,
                completed: done_before,
                total: total_targets,
                stage: "generating".to_string(),
                message: format!(
                    "순차 연쇄 생성 중 ({}/{}) — {}번 슬라이드",
                    done_before + 1,
                    total_targets,
                    slide_idx + 1
                ),
                image_path: None,
                thumb_data_url: None,
                generation_mode: Some(gen_mode_label.to_string()),
                provider: Some(req.provider.clone()),
                model: req.model.clone(),
            });

            let sub_progress = |_msg: &str| {};
            let mut batch_res = generate_images_batch_with_callback(
                &deck_dir,
                "slide",
                &req.provider,
                req.model.as_deref(),
                &[input],
                settings,
                agy_path,
                &sub_progress,
                &|_| {},
            )
            .await?;

            let item = batch_res.pop().ok_or_else(|| {
                format!(
                    "IMAGE_GEN_ERROR|{}번 슬라이드 이미지를 생성하지 못했습니다.",
                    slide_idx + 1
                )
            })?;
            slide_paths.insert(slide_idx, PathBuf::from(&item.path));
            let done_now = completed_count.fetch_add(1, Ordering::SeqCst) + 1;

            on_progress(CardSlideProgress {
                deck_id: safe_deck_id.clone(),
                slide_index: slide_idx,
                completed: done_now,
                total: total_targets,
                stage: "slide_done".to_string(),
                message: format!("{}번 슬라이드 생성 완료", slide_idx + 1),
                image_path: Some(item.path.clone()),
                thumb_data_url: Some(item.thumb_data_url.clone()),
                generation_mode: Some(item.mode.clone()),
                provider: Some(item.provider.clone()),
                model: Some(item.model.clone()),
            });

            generated.push(CardSlideGeneratedItem {
                index: slide_idx,
                image_path: item.path,
                provider: item.provider,
                model: item.model,
                generation_mode: item.mode,
                width: item.width,
                height: item.height,
                thumb_data_url: item.thumb_data_url,
            });
        }
    } else {
        let batches = partition_wave2_batches(&wave2_targets, &req.slides);
        let multi_batch = batches.len() > 1;
        for (batch_idx, batch) in batches.iter().enumerate() {
            let mut batch_inputs = Vec::with_capacity(batch.len());
            for &slide_idx in batch {
                if let Some(slide) = req.slides.iter().find(|s| s.index == slide_idx) {
                    let (input, _) =
                        build_slide_prompt_input(req, slide, &slide_paths, &bundle_refs, total_slides);
                    batch_inputs.push(input);
                }
            }
            if batch_inputs.is_empty() {
                continue;
            }

            let done_before = completed_count.load(Ordering::SeqCst);
            on_progress(CardSlideProgress {
                deck_id: safe_deck_id.clone(),
                slide_index: batch[0],
                completed: done_before,
                total: total_targets,
                stage: "generating".to_string(),
                message: if multi_batch {
                    format!(
                        "연속 장면 Wave {}/{} ({}장 병렬 생성)...",
                        batch_idx + 1,
                        batches.len(),
                        batch_inputs.len()
                    )
                } else {
                    format!(
                        "나머지 {}장 병렬 img2img 생성 시작 (앵커 참조)...",
                        batch_inputs.len()
                    )
                },
                image_path: None,
                thumb_data_url: None,
                generation_mode: None,
                provider: Some(req.provider.clone()),
                model: req.model.clone(),
            });

            let sub_progress = |_msg: &str| {};
            let wave2_res = generate_images_batch_with_callback(
                &deck_dir,
                "slide",
                &req.provider,
                req.model.as_deref(),
                &batch_inputs,
                settings,
                agy_path,
                &sub_progress,
                &|item| {
                    let done_now = completed_count.fetch_add(1, Ordering::SeqCst) + 1;
                    on_progress(CardSlideProgress {
                        deck_id: safe_deck_id.clone(),
                        slide_index: item.index,
                        completed: done_now,
                        total: total_targets,
                        stage: "slide_done".to_string(),
                        message: format!(
                            "{}번 슬라이드 병렬 생성 완료 ({}/{})",
                            item.index + 1,
                            done_now,
                            total_targets
                        ),
                        image_path: Some(item.path.clone()),
                        thumb_data_url: Some(item.thumb_data_url.clone()),
                        generation_mode: Some(item.mode.clone()),
                        provider: Some(item.provider.clone()),
                        model: Some(item.model.clone()),
                    });
                },
            )
            .await?;

            for item in wave2_res {
                // Record completed slide path immediately so dependent `same_scene` slides in the next batch receive it as Reference #1.
                slide_paths.insert(item.index, PathBuf::from(&item.path));
                generated.push(CardSlideGeneratedItem {
                    index: item.index,
                    image_path: item.path,
                    provider: item.provider,
                    model: item.model,
                    generation_mode: item.mode,
                    width: item.width,
                    height: item.height,
                    thumb_data_url: item.thumb_data_url,
                });
            }
        }
    }

    generated.sort_by_key(|g| g.index);
    Ok(generated)
}

// ---------- Contact Sheet & Multimodal Consistency QC ----------

pub fn build_contact_sheet(slide_paths: &[PathBuf], dest: &Path) -> Result<PathBuf, String> {
    let valid_paths: Vec<&PathBuf> = slide_paths.iter().filter(|p| p.is_file()).collect();
    if valid_paths.is_empty() {
        return Err("INVALID_INPUT|일관성을 검수할 슬라이드 이미지가 없습니다.".to_string());
    }

    let first_img = image::open(valid_paths[0])
        .map_err(|e| format!("이미지 열기 실패 ({}): {}", valid_paths[0].display(), e))?;
    let (fw, fh) = first_img.dimensions();
    let tile_w: u32 = 540;
    let tile_h: u32 = ((tile_w as f64 * (fh.max(1) as f64 / fw.max(1) as f64)).round() as u32)
        .clamp(360, 960);
    let gutter: u32 = 16;
    let cols: u32 = valid_paths.len().min(3) as u32;
    let rows: u32 = valid_paths.len().div_ceil(cols as usize) as u32;

    let canvas_w = gutter + cols * (tile_w + gutter);
    let canvas_h = gutter + rows * (tile_h + gutter);
    let mut sheet = RgbImage::from_pixel(canvas_w, canvas_h, Rgb([24, 27, 36]));

    for (idx, path) in valid_paths.iter().enumerate() {
        let img = image::open(path)
            .map_err(|e| format!("이미지 열기 실패 ({}): {}", path.display(), e))?;
        let resized = img.resize_exact(tile_w, tile_h, FilterType::Triangle).to_rgb8();
        let col = (idx as u32) % cols;
        let row = (idx as u32) / cols;
        let x0 = gutter + col * (tile_w + gutter);
        let y0 = gutter + row * (tile_h + gutter);
        image::imageops::overlay(&mut sheet, &resized, x0 as i64, y0 as i64);
    }

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("밀착 시트 폴더 생성 실패: {}", e))?;
    }

    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(sheet)
        .write_to(&mut out, ImageFormat::Jpeg)
        .map_err(|e| format!("밀착 시트 인코딩 실패: {}", e))?;
    std::fs::write(dest, out.into_inner()).map_err(|e| format!("밀착 시트 저장 실패: {}", e))?;
    Ok(dest.to_path_buf())
}

pub fn build_consistency_qc_prompt(
    deck: &CardNewsDeck,
    sheet_path: &Path,
    indexed_slides: &[(usize, PathBuf)],
    focus_indices: &[usize],
) -> String {
    let format = classify_mode_format(
        &deck.mode_id,
        &deck.ref_strategy,
        &deck.overlay_theme,
        &deck.layout_mode,
    );
    let is_comic = format == ModeFormat::Comic;

    let mut sorted_slides = deck.slides.clone();
    sorted_slides.sort_by_key(|s| s.index);

    let slide_manifest: String = sorted_slides
        .iter()
        .map(|s| {
            let bubbles_note = if is_comic {
                let items: Vec<SpeechBubble> = if s.is_split_2cut() {
                    let mut combined = collect_panel_bubbles(&s.panels[0]);
                    combined.extend(collect_panel_bubbles(&s.panels[1]));
                    combined
                } else {
                    collect_slide_bubbles(s)
                };
                if items.is_empty() {
                    String::new()
                } else {
                    let joined = items
                        .iter()
                        .map(|b| {
                            let mut tag_parts = vec![b.kind.clone()];
                            if matches!(b.kind.as_str(), "speech" | "thought")
                                && !is_non_character_speaker(&b.speaker)
                            {
                                tag_parts.push(format!("화자:{}", b.speaker.trim()));
                            }
                            if !b.position.trim().is_empty() {
                                tag_parts.push(b.position.trim().to_string());
                            }
                            format!("[{}] {}", tag_parts.join("|"), b.text)
                        })
                        .collect::<Vec<_>>()
                        .join(" | ");
                    format!(", 말풍선=\"{}\"", joined)
                }
            } else {
                String::new()
            };
            let layout_note = if is_comic && s.is_split_2cut() {
                format!(
                    " [2컷 분할 | 상단: {} / 하단: {}]",
                    non_empty_or(&s.panels[0].scene_action, &s.panels[0].headline),
                    non_empty_or(&s.panels[1].scene_action, &s.panels[1].headline)
                )
            } else {
                String::new()
            };
            let same_scene_note = if is_comic && s.is_same_scene() {
                " [같은 장면 연속 유지]"
            } else {
                ""
            };
            format!(
                "- Slide {} ({}){}{}: 제목=\"{}\", 샷=\"{}\", 변화=\"{}\"{}",
                s.index,
                s.role,
                layout_note,
                same_scene_note,
                s.headline,
                s.camera_shot,
                s.delta_from_prev,
                bubbles_note
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let tile_list: String = indexed_slides
        .iter()
        .enumerate()
        .map(|(tile_pos, (slide_idx, p))| {
            format!("- Tile #{} -> Slide {} (`{}`)", tile_pos + 1, slide_idx, p.display())
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut focus_section = String::new();
    if !focus_indices.is_empty() {
        let focus_set: HashSet<usize> = focus_indices.iter().copied().collect();
        let mut inspect_indices: Vec<usize> = Vec::new();
        if let Some((first_idx, _)) = indexed_slides.first() {
            inspect_indices.push(*first_idx);
        }
        for &fi in focus_indices {
            if fi > 0 {
                inspect_indices.push(fi - 1);
            }
            inspect_indices.push(fi);
            inspect_indices.push(fi + 1);
        }
        inspect_indices.sort_unstable();
        inspect_indices.dedup();

        let inspect_lines: Vec<String> = inspect_indices
            .iter()
            .filter_map(|idx| {
                indexed_slides
                    .iter()
                    .find(|(si, _)| si == idx)
                    .map(|(si, p)| {
                        let tag = if focus_set.contains(si) {
                            " [JUST EDITED/REGENERATED — AUDIT STRICTLY]"
                        } else if *si == 0 {
                            " [SERIES ANCHOR]"
                        } else {
                            " [NEIGHBOR REFERENCE]"
                        };
                        format!("- Slide {}{}: `{}`", si, tag, p.display())
                    })
            })
            .collect();

        if !inspect_lines.is_empty() {
            let check_desc = if is_comic {
                "Check strictly: Do the edited/regenerated slide(s) match the other slides in (a) character face, hair, age, body proportions, and outfit, (b) background room/setting architecture, props, and lighting, and (c) exact art medium, line weight, and color grading? If ANY character detail, outfit, background detail, or art style drifted from the anchor/neighbors, you MUST flag that slide as \"fail\" or \"warn\" — NEVER pass it!"
            } else {
                "Check strictly: Do the edited/regenerated slide(s) match the non-comic design system / photographic medium, color palette, and lighting of the deck without drifting into cartoon/webtoon line art or adding speech bubbles? If style drifted or comic elements leaked in, flag that slide as \"fail\" or \"warn\"!"
            };
            focus_section = format!(
                "\n[PRIORITY AUDIT FOR JUST-EDITED / REGENERATED SLIDES]\n\
                 You MUST open and compare the full-resolution image files below side-by-side (do NOT rely only on the small contact sheet or storyboard text):\n{}\n\
                 {}\n",
                inspect_lines.join("\n"),
                check_desc
            );
        }
    }

    let last_slide_idx = indexed_slides.last().map(|(i, _)| *i).unwrap_or(0);
    if !is_comic {
        let format_label = match format {
            ModeFormat::MagazinePhoto => "감성 매거진 포토 (35mm/DSLR 에디토리얼 사진)",
            ModeFormat::ChecklistTips => "체크리스트·비교/꿀팁 (스튜디오 플랫레이/오브제 비교)",
            _ => "정보형 카드뉴스 (에디토리얼 그래픽/스튜디오 컨셉)",
        };
        return format!(
            "MANDATORY VISUAL INSPECTION FIRST:\n\
             Before scoring, OPEN and visually inspect the contact sheet image at `{}` (tiles are ordered left-to-right, top-to-bottom) and any full-resolution slide files listed below using your file-reading tool. Never infer visual quality from storyboard text alone.\n\n\
             Tile Order ({} slides):\n{}\n{}\n\
             Intended Card News Info (NON-COMIC MODE — {}):\n\
             - Topic: {}\n\
             - Design System: style=\"{}\", palette=\"{}\", motif=\"{}\"\n\
             - Storyboard:\n{}\n\n\
             Critically judge 4 axes (0-100 each) for NON-COMIC editorial/magazine/checklist card news:\n\
             1. style_score: Do all slides share the EXACT same photographic/editorial design medium, color palette, and lighting — AND stay 100% FREE of cartoon/webtoon/instatoon line art or speech bubbles?\n\
             2. continuity_score: Do brand tone, space/material finishes, and design system feel cohesive across the deck? (IMPORTANT: Non-comic card news does NOT require a recurring character across slides — varied props, scenes, and metaphors are expected and good!)\n\
             3. progression_score: Does each slide 1..{} depict a genuinely distinct visual subject, metaphor, or camera angle matching its headline rather than cloning Slide 0?\n\
             4. readability_score: Verify crisp, legible Korean editorial typography integrated naturally into the card layout, ZERO garbled text, ZERO repetitive dark bottom dimming bars, and ZERO comic speech bubbles.\n\n\
             HARD FAIL / WARN RULES (MANDATORY):\n\
             - If ANY slide drifts into cartoon/webtoon/comic line art or renders comic speech bubbles -> mark that slide \"fail\" and set style_score <= 55 with fix_hint instructing to regenerate in pure editorial/photographic style without cartoon/speech bubbles.\n\
             - If ANY slide has noticeably mismatched color grading, lighting, or medium -> mark it \"fail\" or \"warn\" and set style_score <= 60.\n\
             - If 2+ interior slides repeat Slide 0's exact visual layout/subject -> mark those slides \"warn\" or \"fail\" and set progression_score <= 55.\n\
             - NEVER output \"pass\" for a slide whose `issue` mentions any mismatch, drift, or visual defect.\n\n\
             Reply ONLY with a single JSON object (Korean explanations for `summary`, `issue`, `fix_hint` — `fix_hint` must be specific enough to regenerate/fix that slide):\n\
             {{\n\
               \"overall_score\": <integer 0-100>,\n\
               \"style_score\": <integer 0-100>,\n\
               \"continuity_score\": <integer 0-100>,\n\
               \"progression_score\": <integer 0-100>,\n\
               \"readability_score\": <integer 0-100>,\n\
               \"summary\": \"전체 카드뉴스의 디자인 통일성과 장별 시각 차별화 총평 (한국어 2문장)\",\n\
               \"slide_reviews\": [\n\
                 {{\"index\": 0, \"status\": \"pass|warn|fail\", \"issue\": \"문제 요약 또는 양호\", \"fix_hint\": \"재생성 시 반영할 구체적 수정 지시(영문/한국어)\"}}\n\
               ]\n\
             }}",
            sheet_path.display(),
            indexed_slides.len(),
            tile_list,
            focus_section,
            format_label,
            deck.topic,
            deck.style_bible.art_style,
            deck.style_bible.color_palette,
            deck.style_bible.character_sheet,
            slide_manifest,
            last_slide_idx
        );
    }

    format!(
        "MANDATORY VISUAL INSPECTION FIRST:\n\
         Before scoring, OPEN and visually inspect the contact sheet image at `{}` (tiles are ordered left-to-right, top-to-bottom) and any full-resolution slide files listed below using your file-reading tool. Never infer visual quality from storyboard text alone.\n\n\
         Tile Order ({} slides):\n{}\n{}\n\
         Intended Series Info:\n\
         - Topic: {}\n\
         - Style Bible: style=\"{}\", palette=\"{}\", character=\"{}\"\n\
         - Storyboard:\n{}\n\n\
         Critically judge 4 axes (0-100 each) with ZERO leniency for broken consistency:\n\
         1. style_score: Do all slides share the EXACT same art medium, line thickness, shading, color palette, and lighting?\n\
         2. continuity_score: Do recurring characters/subjects keep consistent face, hair, eyes, proportions, and clothing/outfit, AND do background room/set details and props stay coherent? For slides tagged `[같은 장면 연속 유지]`, verify they STRICTLY keep the previous slide's background room/set, furniture/props, outfit, and baseline posture.\n\
         3. progression_score: Do slides 1..{} show genuine story/scene progression and varied camera compositions rather than repetitive front-facing cover/thumbnail clones? (Note: for slides tagged `[같은 장면 연속 유지]`, keeping the same room/outfit/posture is intentional — only verify camera framing/angle or expression/gesture visibly shifts.) If 2+ non-locked interior slides repeat cover framing or static thumbnail poses, set progression_score <= 55 and mark those slides \"warn\" or \"fail\".\n\
         4. readability_score: Is Korean text crisp and legible, and does every speech/thought bubble's pointer tail or thought-dots point directly to the intended speaker (`화자:...`) matching Style Bible's `character_sheet` (NOT to another character)?\n\n\
         HARD FAIL / WARN RULES (MANDATORY):\n\
         - If ANY slide has a noticeably different character face, hair, proportions, or clothing/outfit compared to Slide 0 / other slides -> mark that slide \"fail\" and set continuity_score <= 50.\n\
         - If ANY slide has a noticeably different art style, rendering medium, line weight, or color grading -> mark that slide \"fail\" or \"warn\" and set style_score <= 60.\n\
         - If ANY slide (especially an edited slide or `[같은 장면 연속 유지]` slide) has broken/mismatched background details, missing key props, or jarring environment mismatch -> mark it \"fail\" (clear mismatch) or \"warn\" (subtle drift) and set continuity_score <= 60.\n\
         - If ANY speech/thought bubble's pointer tail or thought-dots clearly points to the WRONG character (not the listed `화자`) or floats ambiguously -> mark that slide \"fail\" (clear wrong speaker) or \"warn\" (ambiguous tail), set readability_score <= 55, and put a concrete `fix_hint` naming the true speaker's visual traits and where the tail must point.\n\
         - NEVER output \"pass\" for a slide whose `issue` mentions any mismatch, drift, or visual defect.\n\n\
         Reply ONLY with a single JSON object (Korean explanations for `summary`, `issue`, `fix_hint` — `fix_hint` must be specific enough to regenerate/fix that slide):\n\
         {{\n\
           \"overall_score\": <integer 0-100>,\n\
           \"style_score\": <integer 0-100>,\n\
           \"continuity_score\": <integer 0-100>,\n\
           \"progression_score\": <integer 0-100>,\n\
           \"readability_score\": <integer 0-100>,\n\
           \"summary\": \"전체 덱의 일관성과 서사 전개 총평 (한국어 2문장)\",\n\
           \"slide_reviews\": [\n\
             {{\"index\": 0, \"status\": \"pass|warn|fail\", \"issue\": \"문제 요약 또는 양호\", \"fix_hint\": \"재생성 시 반영할 구체적 수정 지시(영문/한국어)\"}}\n\
           ]\n\
         }}",
        sheet_path.display(),
        indexed_slides.len(),
        tile_list,
        focus_section,
        deck.topic,
        deck.style_bible.art_style,
        deck.style_bible.color_palette,
        deck.style_bible.character_sheet,
        slide_manifest,
        last_slide_idx
    )
}

fn issue_indicates_defect(issue: &str) -> (bool, bool) {
    let lower = issue.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return (false, false);
    }
    let clear_phrases = [
        "문제 없",
        "문제없",
        "오류 없",
        "이질감 없",
        "불일치 없",
        "깨짐 없",
        "어긋남 없",
        "일관성 유지",
        "일관적",
        "양호",
        "자연스럽",
        "no issue",
        "no defect",
        "consistent",
    ];
    let is_negated_clean = clear_phrases.iter().any(|p| lower.contains(p));
    let strong_terms = [
        "불일치",
        "깨짐",
        "다른 인물",
        "다른 캐릭터",
        "다른 사람",
        "다른 배경",
        "다른 화풍",
        "이질적",
        "엉뚱한 캐릭터",
        "엉뚱한 인물",
        "잘못된 화자",
        "다른 인물에게",
        "화자 불일치",
        "mismatch",
        "inconsistent",
        "broken",
        "completely different",
        "different character",
        "different person",
        "different background",
        "wrong speaker",
        "wrong character",
        "misattributed",
    ];
    let warn_terms = [
        "다름",
        "다르",
        "달라",
        "어긋",
        "이질",
        "변경됨",
        "바뀜",
        "바뀌",
        "어색",
        "무너",
        "꼬리 방향",
        "화자 모호",
        "drift",
        "different",
        "changed",
        "garbled",
        "artifact",
        "ambiguous tail",
        "bubble tail",
    ];

    let has_strong = strong_terms.iter().any(|t| lower.contains(t));
    if has_strong
        && !lower.contains("불일치 없")
        && !lower.contains("깨짐 없")
        && !lower.contains("엉뚱한 캐릭터 없")
        && !lower.contains("잘못된 화자 없")
    {
        return (true, true);
    }
    if is_negated_clean && !has_strong {
        return (false, false);
    }
    let has_warn = warn_terms.iter().any(|t| lower.contains(t));
    (has_warn, false)
}

pub fn normalize_consistency_report(
    report: &mut ConsistencyReport,
    valid_slide_indices: &[usize],
    focus_indices: &[usize],
) {
    report.overall_score = report.overall_score.min(100);
    report.style_score = report.style_score.min(100);
    report.continuity_score = report.continuity_score.min(100);
    report.progression_score = report.progression_score.min(100);
    report.readability_score = report.readability_score.min(100);
    report.summary = report.summary.trim().to_string();

    for rev in &mut report.slide_reviews {
        let s = rev.status.trim().to_ascii_lowercase();
        rev.status = if matches!(s.as_str(), "pass" | "warn" | "fail") {
            s
        } else {
            "warn".to_string()
        };
        rev.issue = rev.issue.trim().to_string();
        rev.fix_hint = rev.fix_hint.trim().to_string();

        if rev.status == "pass" {
            let (has_defect, is_strong) = issue_indicates_defect(&rev.issue);
            if is_strong {
                rev.status = "fail".to_string();
            } else if has_defect {
                rev.status = "warn".to_string();
            }
        }
    }

    for &idx in valid_slide_indices {
        if !report.slide_reviews.iter().any(|r| r.index == idx) {
            report.slide_reviews.push(SlideReview {
                index: idx,
                status: "warn".to_string(),
                issue: "검수 응답에서 해당 슬라이드 항목이 누락되어 보완 확인이 필요합니다.".to_string(),
                fix_hint: String::new(),
            });
        }
    }
    report.slide_reviews.sort_by_key(|r| r.index);

    let min_core = report.style_score.min(report.continuity_score);
    if min_core < 65 {
        report.overall_score = report.overall_score.min(min_core.saturating_add(10));
        if report.slide_reviews.iter().all(|r| r.status == "pass") {
            let downgrade_status = if min_core < 55 { "fail" } else { "warn" };
            let target_set: HashSet<usize> = if !focus_indices.is_empty() {
                focus_indices.iter().copied().collect()
            } else {
                valid_slide_indices.iter().copied().collect()
            };
            for rev in &mut report.slide_reviews {
                if target_set.contains(&rev.index) {
                    rev.status = downgrade_status.to_string();
                    if rev.issue.is_empty() || rev.issue == "양호" {
                        rev.issue = format!(
                            "화풍({}점)·연속성({}점) 점수가 낮아 일관성 재확인이 필요합니다.",
                            report.style_score, report.continuity_score
                        );
                    }
                }
            }
        }
    }

    if report.slide_reviews.iter().any(|r| r.status == "fail") {
        report.overall_score = report.overall_score.min(65);
    } else if report.slide_reviews.iter().any(|r| r.status == "warn") {
        report.overall_score = report.overall_score.min(79);
    }
}

pub async fn review_cardnews_consistency(
    agy_path: &str,
    deck: &CardNewsDeck,
    model: Option<&str>,
    images_root: &Path,
    focus_indices: &[usize],
) -> Result<ConsistencyReport, String> {
    let mut sorted_slides = deck.slides.clone();
    sorted_slides.sort_by_key(|s| s.index);

    let indexed_slides: Vec<(usize, PathBuf)> = sorted_slides
        .iter()
        .filter_map(|s| {
            s.image_path
                .as_deref()
                .map(|p| PathBuf::from(p.trim()))
                .filter(|p| p.is_file())
                .map(|p| (s.index, p))
        })
        .collect();

    if indexed_slides.len() < 2 {
        return Err("INVALID_INPUT|일관성 검수를 위해 최소 2장 이상의 생성된 이미지가 필요합니다.".to_string());
    }

    let safe_id = sanitize_id(&deck.id);
    let deck_dir = images_root.join(&safe_id);
    std::fs::create_dir_all(&deck_dir)
        .map_err(|e| format!("검수 폴더 생성 실패: {}", e))?;
    let sheet_path = deck_dir.join("contact_sheet.jpg");
    let slide_paths: Vec<PathBuf> = indexed_slides.iter().map(|(_, p)| p.clone()).collect();
    build_contact_sheet(&slide_paths, &sheet_path)?;

    let qc_prompt = build_consistency_qc_prompt(deck, &sheet_path, &indexed_slides, focus_indices);

    let chosen_model = resolve_cardnews_model(model);
    let args: Vec<String> = [
        "-p",
        &qc_prompt,
        "--mode",
        "auto",
        "--dangerously-skip-permissions",
        "--model",
        chosen_model,
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout",
        "120s",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let stdout = run_agy_cli_stdout(agy_path, &args, &deck_dir, 130, "일관성 검수").await?;

    let mut report: ConsistencyReport = parse_cli_json_value(&stdout, "일관성 검수")?;
    let valid_indices: Vec<usize> = indexed_slides.iter().map(|(i, _)| *i).collect();
    normalize_consistency_report(&mut report, &valid_indices, focus_indices);
    report.contact_sheet_path = Some(sheet_path.to_string_lossy().to_string());

    Ok(report)
}

pub fn build_mode_draft_prompt(idea: &str, specs: &[CardNewsSpec]) -> String {
    let spec_lines = specs
        .iter()
        .map(|s| format!("- `{}`: {} ({}, {}x{}px)", s.id, s.name, s.aspect_ratio, s.width, s.height))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "당신은 인스타그램 카드뉴스·만화 스튜디오의 콘텐츠 모드 설계자입니다.\n\
         사용자가 원하는 새 모드 설명을 분석해 아래 폼의 모든 빈칸을 최적의 값으로 채운 JSON만 출력하세요.\n\n\
         사용자 요청: {}\n\n\
         선택 가능한 규격 목록:\n{}\n\n\
         허용된 필드 값:\n\
         - `ref_strategy`: `anchor_lock` (정보·브랜드 일관 화풍), `hybrid_chain` (만화 캐릭터+직전컷 연결), `prev_chain` (직전 장면 연쇄), `business_anchor` (업체 실제 사진+톤 결합) 중 택1\n\
         - `default_slides`: 3~10 사이 정수\n\
         - `default_spec_id`: 위 규격 목록의 id 중 가장 적합한 값\n\n\
         반드시 아래 JSON 형식만 단독으로 출력하세요:\n\
         {{\n\
           \"name\": \"짧고 직관적인 모드 이름 (한국어 2~14자)\",\n\
           \"description\": \"모드 설명 1줄 (한국어 10~35자)\",\n\
           \"style_prompt\": \"이미지 생성 모델에 직접 들어갈 구체적인 화풍 프롬프트(매체·질감·선화/렌즈·조명·색감 톤, 영문 권장 예: warm hand-painted watercolor illustration on cotton paper, delicate ink lines, soft pastel lighting)\",\n\
           \"system_rules\": \"AI 스토리보드 기획 프롬프트에 주입할 구체적인 연출 규칙(구도 전환, 표지 썸네일 반복 방지, 전개 구조, 말투 등 한국어 2~4문장. 만화/웹툰 모드가 아니라면 실사 포토·에디토리얼 그래픽·플랫레이·일러스트 등 비만화 매체를 명시하고 만화·말풍선 금지를 포함)\",\n\
           \"ref_strategy\": \"anchor_lock\",\n\
           \"default_text_mode\": \"ai_render\",\n\
           \"default_slides\": 6,\n\
           \"default_spec_id\": \"ig_4_5\",\n\
           \"overlay_theme\": \"editorial\"\n\
         }}",
        idea.trim(),
        spec_lines
    )
}

pub async fn draft_cardnews_mode(
    agy_path: &str,
    req: &DraftCardNewsModeRequest,
    config: &CardNewsConfigResponse,
) -> Result<CardNewsModeDraft, String> {
    if req.idea.trim().is_empty() {
        return Err("INVALID_INPUT|어떤 모드를 추가할지 설명을 입력해 주세요.".to_string());
    }
    let prompt = build_mode_draft_prompt(&req.idea, &config.specs);
    let model = resolve_cardnews_model(req.model.as_deref());
    let args = build_cardnews_cli_args(&prompt, Some(model), 85);
    let stdout =
        run_agy_cli_stdout(agy_path, &args, &std::env::temp_dir(), 90, "모드 분석").await?;

    let mut draft: CardNewsModeDraft = parse_cli_json_value(&stdout, "모드 자동 설계")?;
    draft.name = draft.name.trim().to_string();
    if draft.name.is_empty() {
        draft.name = req.idea.trim().chars().take(16).collect();
    }
    draft.description = draft.description.trim().to_string();
    draft.style_prompt = draft.style_prompt.trim().to_string();
    draft.system_rules = draft.system_rules.trim().to_string();
    draft.default_slides = draft.default_slides.clamp(3, 10);
    if !matches!(
        draft.ref_strategy.trim(),
        "anchor_lock" | "hybrid_chain" | "prev_chain" | "business_anchor"
    ) {
        draft.ref_strategy = "anchor_lock".to_string();
    }
    draft.default_text_mode = "ai_render".to_string();
    if !matches!(
        draft.overlay_theme.trim(),
        "editorial" | "bold_card" | "magazine" | "comic_strip"
    ) {
        draft.overlay_theme = "editorial".to_string();
    }
    if !config.specs.iter().any(|s| s.id == draft.default_spec_id) {
        draft.default_spec_id = config
            .specs
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_else(default_spec_id);
    }

    Ok(draft)
}

pub fn build_series_split_prompt(
    req: &SplitSeriesRequest,
    mode: &CardNewsMode,
    spec: &CardNewsSpec,
) -> String {
    let slides_per_part = req.slides_per_part.clamp(3, 10);
    let layout_mode = normalize_layout_mode(&req.layout_mode);
    let max_cuts_per_part = if layout_mode == "webtoon_2cut" {
        slides_per_part * 2
    } else {
        slides_per_part
    };
    let start_num = req.start_part_number.unwrap_or(1).max(1);
    let unit = "화";
    let is_continuation = req.is_sequel || start_num > 1;
    let part_rule = match req.part_count.map(|n| n.clamp(2, 6)) {
        Some(n) => format!(
            "반드시 정확히 {}화({}화~{}화)로 나누고(`parts` 배열 길이 정확히 {}개), 각 화 모두 정확히 {}장(총 {}장 분량)을 꽉 채워 설계하세요.",
            n,
            start_num,
            start_num + n - 1,
            n,
            slides_per_part,
            n * slides_per_part
        ),
        None if is_continuation => format!(
            "전체 사건·감정선·배경 맥락을 빠짐없이 담기에 가장 자연스러운 화수로({}화부터 시작해 2~6화 중 선택: 예 {}화~{}화) 나누고, 각 화는 {}장(최대 {}컷)을 꽉 채워 설계하세요.",
            start_num,
            start_num,
            start_num + 1,
            slides_per_part,
            max_cuts_per_part
        ),
        None => format!(
            "전체 사건·감정선·배경 맥락을 빠짐없이 담기에 가장 자연스러운 화수(2~6화 중 선택)로 나누고, 각 화는 {}장(최대 {}컷)을 꽉 채워 설계하세요.",
            slides_per_part, max_cuts_per_part
        ),
    };

    let mut p = String::new();
    p.push_str(
        "당신은 인스타그램 연재 카드뉴스·인스타툰 총괄 디렉터입니다.\n\
         주어진 긴 스토리를 **내용 압축이나 사건 생략 없이** 시간·사건 흐름대로 1화·2화... 연재 시리즈로 분할 설계하세요.\n\n",
    );
    if let Some(st) = req.existing_series_title.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        p.push_str(&format!("기존 연재 시리즈 제목: {}\n", st));
    }
    p.push_str(&format!(
        "{}전체 스토리/주제: {}\n",
        if is_continuation {
            format!("{}{} 이후 이어질 ", start_num, unit)
        } else {
            String::new()
        },
        req.topic.trim()
    ));
    p.push_str(&format!("콘텐츠 모드: {} — {}\n", mode.name, mode.description));
    if !mode.style_prompt.trim().is_empty() {
        p.push_str(&format!(
            "지정 화풍 프롬프트 (최우선 고정 — style_bible.art_style과 각 장 visual_prompt에 반드시 충실히 반영): {}\n",
            mode.style_prompt.trim()
        ));
    }
    p.push_str(&format!(
        "목표 규격: {} ({}), {}당 정확히 {}장 (컷 배치: {})\n",
        spec.name, spec.aspect_ratio, unit, slides_per_part, layout_mode
    ));
    p.push_str(&format!("분할 지침: {}\n", part_rule));
    if req.enrich_story {
        p.push_str(
            "이야기 전개 모드: [이야기에 살 붙이기 ON] — 화수가 늘어난 만큼 사건을 쪼개고 중간 빌드업·인물 심리·대사 티키타카·분위기 연출을 더 풍부하게 확장해 각 화를 꽉 채우세요.\n",
        );
    } else {
        p.push_str(
            "이야기 전개 모드: [원문 충실 구성] — 원문의 모든 사건·인물·반전이 처음 보는 독자에게도 완전히 이해되도록 화별 장면을 더 세밀하게 쪼개 배분하세요.\n",
        );
    }

    if let Some(recap) = req.prev_story_recap.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        p.push_str(&format!("\n- [직전 화들 누적 줄거리 요약 — 설정·전개 모순 금지]:\n{}\n", recap));
    }
    if let Some(ending) = req.prev_part_ending.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        p.push_str(&format!(
            "- [직전 화 마지막 장면 — {}{}가 자연스럽게 이어받을 지점]: {}\n",
            start_num, unit, ending
        ));
    }
    if let Some(sb) = req.shared_style_bible.as_ref() {
        p.push_str(&format!(
            "\n- [Living 시리즈 비주얼 바이블 — 기존 화풍·팔레트·기존 인물 외형은 유지 + 신규 등장인물만 누적 추가]\n\
               art_style (고정): {}\n\
               color_palette (고정): {}\n\
               lighting_mood (고정): {}\n\
               character_sheet (기존 누적 명세): {}\n\
               composition_rule (고정): {}\n\
               negative_rules (고정): {}\n",
            sb.art_style,
            sb.color_palette,
            sb.lighting_mood,
            sb.character_sheet,
            sb.composition_rule,
            sb.negative_rules
        ));
    }

    if let Some(biz) = req.business_context.as_ref() {
        if !biz.name.trim().is_empty() {
            p.push_str(&format!("연동 업체: {} ({})\n", biz.name.trim(), biz.category.trim()));
        }
    }
    if !req.deck_ref_images.is_empty() {
        p.push_str(&format!("첨부 참고 이미지 {}장 존재 (시리즈 전체에서 화풍·피사체 일관 유지)\n", req.deck_ref_images.len()));
    }
    let directives: Vec<&str> = req
        .quality_directives
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !directives.is_empty() {
        p.push_str("\n[이전 SNS 게시물 품질 분석 기반 자동 개선 지침 — 반드시 반영]\n");
        for rule in directives {
            p.push_str(&format!("- {}\n", rule));
        }
    }

    p.push_str(&format!(
        "\n[시리즈 분할 핵심 원칙 — 화수 증가 시 밀도 유지 필수]\n\
         - **절대 금지**: 화수가 늘어났다고 해서 각 화의 장수(`slide_count`)를 줄이거나(예: 10장 -> 6장 축소) 기존 컷 수를 쪼개어 빈약하게 만들지 마세요!\n\
         - 늘어난 화수만큼 배경 설명, 사건 전후 맥락, 인물 대사와 긴장감 빌드업을 훨씬 더 세밀하게 펼쳐서 **모든 화의 `slide_count`를 정확히 {}장으로 꽉 채우세요**.\n\
         - 각 화의 `part_summary`는 해당 화의 {}장이 채워질 수 있도록 장면별 흐름을 구체적으로(4~6문장 이상) 작성하세요.\n\
         - 시리즈 전체에서 절대 바뀌지 않을 하나의 `style_bible`을 확정하세요 (`character_sheet`는 반드시 `한국어화자명 [English visual traits]` 형식으로 `;` 구분 작성; 기존 `character_sheet`가 주어졌다면 기존 인물 외형은 유지한 채 새 등장인물만 `;`로 누적 추가).\n\
         - 각 화의 마지막은 다음 화로 넘어갈 수 있는 자연스러운 클리프행어/연결고리(`next_part_hook`)를 두고, 다음 화의 `prev_part_ending`으로 직전 끝장면을 넘기세요.\n\n\
         반드시 아래 JSON 형식만 단독으로 출력하세요:\n\
         {{\n\
           \"series_title\": \"시리즈 전체 대표 제목 (한국어)\",\n\
           \"style_bible\": {{\n\
             \"art_style\": \"영문 화풍 정의\",\n\
             \"color_palette\": \"영문 색감 팔레트\",\n\
             \"lighting_mood\": \"영문 조명/분위기\",\n\
             \"character_sheet\": \"등장인물별 `한국어화자명 [English visual traits]` 형식 고정 외형 명세 (; 구분)\",\n\
             \"composition_rule\": \"여백/구도 통일 원칙 (영문)\",\n\
             \"negative_rules\": \"금지 요소 (영문)\"\n\
           }},\n\
           \"parts\": [\n\
             {{\n\
               \"part_number\": {},\n\
               \"part_title\": \"{}{} 소제목\",\n\
               \"part_summary\": \"{}{}에서 다룰 사건의 시작부터 끝까지 장면별 상세 줄거리 (한국어 4~6문장 이상)\",\n\
               \"prev_part_ending\": \"직전 끝장면 요약\",\n\
               \"next_part_hook\": \"다음 화로 이어지는 연결 장면/대사 예고\",\n\
               \"slide_count\": {}\n\
             }}\n\
           ]\n\
         }}",
        slides_per_part, slides_per_part, start_num, start_num, unit, start_num, unit, slides_per_part
    ));

    p
}

pub async fn split_cardnews_series(
    agy_path: &str,
    req: &SplitSeriesRequest,
    config: &CardNewsConfigResponse,
    on_progress: &(dyn Fn(SeriesSplitProgress) + Send + Sync),
) -> Result<SplitSeriesResponse, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|분할할 스토리나 주제를 입력해 주세요.".to_string());
    }

    let mode = find_mode(&config.modes, &req.mode_id);
    let spec = find_spec(&config.specs, &req.spec_id);
    let slides_per_part = req.slides_per_part.clamp(3, 10);

    let start_num = req.start_part_number.unwrap_or(1).max(1);
    let unit = "화";

    on_progress(SeriesSplitProgress {
        stage: "blueprint".to_string(),
        completed: 0,
        total: 1,
        message: if req.is_sequel || start_num > 1 {
            format!("긴 후속 스토리를 {}화부터 연재 구성으로 분할 설계 중...", start_num)
        } else {
            "긴 스토리를 1화·2화... 연재 구성으로 분할 설계 중...".to_string()
        },
    });

    let prompt = build_series_split_prompt(req, &mode, &spec);
    let model = resolve_cardnews_model(req.model.as_deref());
    let args = build_cardnews_cli_args(&prompt, Some(model), 110);
    let stdout = run_agy_cli_stdout(
        agy_path,
        &args,
        &std::env::temp_dir(),
        120,
        "시리즈 분할 설계",
    )
    .await?;

    let mut blueprint: SeriesBlueprintResponse = parse_cli_json_value(&stdout, "시리즈 분할 설계")?;
    if let Some(existing_title) = req
        .existing_series_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        blueprint.series_title = existing_title.to_string();
    } else {
        blueprint.series_title = blueprint.series_title.trim().to_string();
        if blueprint.series_title.is_empty() {
            blueprint.series_title = req.topic.trim().chars().take(28).collect();
        }
    }
    if blueprint.parts.len() < 2 {
        return Err("PARSE_ERROR|시리즈가 최소 2화 이상으로 분할되지 않았습니다.".to_string());
    }

    if let Some(shared) = req.shared_style_bible.as_ref() {
        apply_shared_style_bible(&mut blueprint.style_bible, shared);
    }

    blueprint.parts.sort_by_key(|p| p.part_number);
    let target_parts = req
        .part_count
        .map(|n| n.clamp(2, 6))
        .unwrap_or_else(|| blueprint.parts.len().clamp(2, 6));
    blueprint.parts.truncate(target_parts);

    let split_count = blueprint.parts.len();
    let total_series_parts = start_num + split_count - 1;
    let base_recap = req.prev_story_recap.as_deref().unwrap_or("").trim().to_string();
    let mut cumulative_recap = base_recap;
    let mut part_recaps: Vec<String> = Vec::with_capacity(split_count);

    for (idx, part) in blueprint.parts.iter_mut().enumerate() {
        part.part_number = start_num + idx;
        part.part_title = part.part_title.trim().to_string();
        if part.part_title.is_empty() {
            part.part_title = format!("{}{}", part.part_number, unit);
        }
        part.part_summary = part.part_summary.trim().to_string();
        part.prev_part_ending = part.prev_part_ending.trim().to_string();
        if idx == 0 && part.prev_part_ending.is_empty() {
            if let Some(prev_end) = req.prev_part_ending.as_deref().map(str::trim) {
                if !prev_end.is_empty() {
                    part.prev_part_ending = prev_end.to_string();
                }
            }
        }
        part.next_part_hook = part.next_part_hook.trim().to_string();
        part.slide_count = slides_per_part;

        part_recaps.push(cumulative_recap.clone());
        if !part.part_summary.is_empty() {
            if !cumulative_recap.is_empty() {
                cumulative_recap.push('\n');
            }
            cumulative_recap.push_str(&format!(
                "[{}{}: {}] {}",
                part.part_number,
                unit,
                part.part_title,
                part.part_summary.chars().take(260).collect::<String>()
            ));
        }
    }

    on_progress(SeriesSplitProgress {
        stage: "parts".to_string(),
        completed: 0,
        total: split_count,
        message: format!(
            "분할 설계 완료 ({}{}~{}{}) — 각 {}별 스토리보드 생성 중...",
            start_num, unit, total_series_parts, unit, unit
        ),
    });

    let sem = Arc::new(Semaphore::new(2));
    let completed = AtomicUsize::new(0);
    let shared_bible = blueprint.style_bible.clone();
    let series_title_ref = &blueprint.series_title;
    let is_sequel_split = req.is_sequel;

    let futs = blueprint
        .parts
        .into_iter()
        .zip(part_recaps.into_iter())
        .map(|(part, part_recap)| {
            let sem = Arc::clone(&sem);
            let shared_bible = shared_bible.clone();
            let series_title_clone = series_title_ref.clone();
            let completed_ref = &completed;
            async move {
                let _permit = sem
                    .acquire_owned()
                    .await
                    .map_err(|_| "AI_ERROR|시리즈 작업 세마포어 오류".to_string())?;

                let part_req = PlanCardNewsRequest {
                    topic: format!(
                        "[{} - {}{}: {}] {}",
                        series_title_clone, part.part_number, unit, part.part_title, part.part_summary
                    ),
                    mode_id: req.mode_id.clone(),
                    spec_id: req.spec_id.clone(),
                    slide_count: part.slide_count,
                    layout_mode: req.layout_mode.clone(),
                    enrich_story: req.enrich_story,
                    text_mode: req.text_mode.clone(),
                    model: req.model.clone(),
                    business_context: req.business_context.clone(),
                    deck_ref_images: req.deck_ref_images.clone(),
                    extra_instructions: None,
                    quality_directives: req.quality_directives.clone(),
                    part_context: Some(SeriesPartContext {
                        part_number: part.part_number,
                        total_parts: total_series_parts,
                        is_sequel: is_sequel_split,
                        part_title: part.part_title.clone(),
                        part_summary: part.part_summary.clone(),
                        prev_part_ending: part.prev_part_ending.clone(),
                        prev_story_recap: part_recap,
                        next_part_hook: part.next_part_hook.clone(),
                        shared_style_bible: Some(shared_bible),
                    }),
                };

                let mut plan = plan_cardnews_deck(agy_path, &part_req, config).await?;
                // Each split part is already bounded; prevent re-triggering split warning on the generated part itself.
                if let Some(ref mut fit) = plan.story_fit {
                    if fit.status == "split_parts" {
                        fit.status = "ok".to_string();
                        fit.warning.clear();
                        fit.reason.clear();
                    }
                }

                let done = completed_ref.fetch_add(1, Ordering::SeqCst) + 1;
                on_progress(SeriesSplitProgress {
                    stage: "parts".to_string(),
                    completed: done,
                    total: split_count,
                    message: format!(
                        "{}{} / {}{} 스토리보드 생성 완료",
                        part.part_number, unit, total_series_parts, unit
                    ),
                });

                Ok::<SplitSeriesPartResult, String>(SplitSeriesPartResult {
                    part_number: part.part_number,
                    total_parts: total_series_parts,
                    part_title: part.part_title,
                    part_summary: part.part_summary,
                    plan,
                })
            }
        });

    let mut parts: Vec<SplitSeriesPartResult> = join_all(futs)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    parts.sort_by_key(|p| p.part_number);

    let series_id = req
        .existing_series_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("series_{}", now_unix_ms()));

    Ok(SplitSeriesResponse {
        series_id,
        series_title: blueprint.series_title,
        style_bible: blueprint.style_bible,
        parts,
    })
}

// ---------- Export & Secure Image Loading ----------

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err("INVALID_INPUT|Base64 데이터 길이가 올바르지 않습니다.".to_string());
    }

    let decode_val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("INVALID_INPUT|유효하지 않은 Base64 문자가 포함되어 있습니다.".to_string()),
        }
    };

    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let a = decode_val(chunk[0])?;
        let b = decode_val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = decode_val(chunk[2])?;
            out.push(((b & 0x0f) << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = decode_val(chunk[3])?;
                out.push(((c & 0x03) << 6) | d);
            }
        }
    }
    Ok(out)
}

fn sanitize_export_filename(raw: &str, fallback_idx: usize) -> String {
    let base = Path::new(raw.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(*c, '_' | '-' | '.'))
        .collect();
    if cleaned.is_empty() || cleaned.starts_with('.') || cleaned.contains("..") {
        format!("slide_{:02}.png", fallback_idx + 1)
    } else {
        cleaned
    }
}

pub fn export_cardnews_files_to(
    dest_dir: &Path,
    files: &[ExportFilePayload],
    caption_text: Option<&str>,
) -> Result<ExportResult, String> {
    if files.is_empty() {
        return Err("INVALID_INPUT|내보낼 이미지가 없습니다.".to_string());
    }
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("내보내기 폴더 생성 실패: {}", e))?;

    let mut written = Vec::new();
    for (idx, item) in files.iter().enumerate() {
        let safe_name = sanitize_export_filename(&item.filename, idx);
        let target = dest_dir.join(&safe_name);

        if let Some(ref data_url) = item.data_url {
            let b64 = data_url
                .split_once(',')
                .map(|(_, right)| right)
                .unwrap_or(data_url.as_str());
            let bytes = decode_base64(b64)?;
            std::fs::write(&target, bytes)
                .map_err(|e| format!("파일 저장 실패 ({}): {}", safe_name, e))?;
        } else if let Some(ref src) = item.source_path {
            let src_path = Path::new(src.trim());
            if !src_path.is_file() {
                return Err(format!("원본 이미지 파일을 찾을 수 없습니다: {}", src));
            }
            std::fs::copy(src_path, &target)
                .map_err(|e| format!("파일 복사 실패 ({}): {}", safe_name, e))?;
        } else {
            return Err(format!("내보낼 파일 데이터가 비어 있습니다 ({}).", safe_name));
        }

        written.push(target.to_string_lossy().to_string());
    }

    if let Some(cap) = caption_text.map(str::trim).filter(|c| !c.is_empty()) {
        let cap_path = dest_dir.join("caption.txt");
        std::fs::write(&cap_path, cap)
            .map_err(|e| format!("캡션 파일 저장 실패: {}", e))?;
        written.push(cap_path.to_string_lossy().to_string());
    }

    Ok(ExportResult {
        export_dir: dest_dir.to_string_lossy().to_string(),
        file_count: written.len(),
        files: written,
    })
}

pub fn open_directory_in_os(path: &Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!("존재하지 않는 폴더입니다: {}", path.display()));
    }
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(path).status();
    #[cfg(target_os = "windows")]
    let status = Command::new("explorer").arg(path).status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("xdg-open").arg(path).status();

    let res = status.map_err(|e| format!("폴더 열기 실패: {}", e))?;
    if !res.success() {
        return Err(format!("폴더 열기 명령이 실패했습니다 (종료코드 {:?}).", res.code()));
    }
    Ok(())
}

pub fn read_app_image_data_url(path: &Path, allowed_root: &Path) -> Result<String, String> {
    let canon_root = std::fs::canonicalize(allowed_root)
        .map_err(|_| "앱 데이터 폴더를 확인할 수 없습니다.".to_string())?;
    let canon_file = std::fs::canonicalize(path)
        .map_err(|e| format!("이미지 파일을 찾을 수 없습니다: {}", e))?;
    if !canon_file.starts_with(&canon_root) {
        return Err("FORBIDDEN|허용된 앱 폴더 내의 이미지만 읽을 수 있습니다.".to_string());
    }
    let bytes = std::fs::read(&canon_file)
        .map_err(|e| format!("이미지 파일을 읽지 못했습니다: {}", e))?;
    let mime = match canon_file
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    Ok(format!("data:{};base64,{}", mime, encode_base64(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_check;
    use image::DynamicImage;

    fn temp_dir(prefix: &str) -> PathBuf {
        std::env::temp_dir().join(format!("{}_{}", prefix, now_unix_ms()))
    }

    #[test]
    fn cardnews_config_and_decks_round_trip() {
        let dir = temp_dir("bp_cn_cfg_test");
        let cfg_file = dir.join("cardnews_config.json");
        let decks_file = dir.join("cardnews_decks.json");
        let img_root = dir.join("images");

        let default_cfg = load_cardnews_config_from(&cfg_file).unwrap();
        assert_eq!(default_cfg.modes.len(), 4);
        assert_eq!(default_cfg.specs.len(), 4);

        let saved_cfg = save_cardnews_config_to(
            &cfg_file,
            CardNewsConfig {
                custom_modes: vec![CardNewsMode {
                    id: "custom_story".to_string(),
                    name: "3컷 비포애프터".to_string(),
                    description: "제품 변화 중심".to_string(),
                    builtin: true, // coerced to false
                    style_prompt: "clean studio product photography".to_string(),
                    system_rules: "비포->과정->애프터".to_string(),
                    ref_strategy: "business_anchor".to_string(),
                    default_text_mode: "overlay".to_string(),
                    default_slides: 2, // clamped to 3
                    default_spec_id: "ig_4_5".to_string(),
                    overlay_theme: "bold_card".to_string(),
                }],
                custom_specs: vec![CardNewsSpec {
                    id: "naver_blog_banner".to_string(),
                    name: "커스텀 1200x1500".to_string(),
                    aspect_ratio: "4:5".to_string(),
                    width: 1200,
                    height: 1500,
                    builtin: false,
                }],
                hidden_builtin_modes: vec![],
            },
        )
        .unwrap();
        assert_eq!(saved_cfg.modes.len(), 5);
        assert_eq!(saved_cfg.specs.len(), 5);
        assert_eq!(saved_cfg.modes[4].default_slides, 3);
        assert!(!saved_cfg.modes[4].builtin);
        assert!(!saved_cfg.has_builtin_overrides);

        // Editing a built-in mode overrides it in-place; hiding a built-in mode removes it
        let mut edited_builtin = builtin_modes().into_iter().next().unwrap();
        edited_builtin.name = "수정된 정보형".to_string();
        let saved_override = save_cardnews_config_to(
            &cfg_file,
            CardNewsConfig {
                custom_modes: vec![edited_builtin],
                custom_specs: vec![],
                hidden_builtin_modes: vec!["checklist_tips".to_string()],
            },
        )
        .unwrap();
        assert_eq!(saved_override.modes.len(), 3);
        assert_eq!(saved_override.modes[0].name, "수정된 정보형");
        assert!(saved_override.has_builtin_overrides);
        assert_eq!(
            saved_override.hidden_builtin_modes,
            vec!["checklist_tips".to_string()]
        );

        let draft_prompt = build_mode_draft_prompt("고양이 마스코트 4컷 만화", &builtin_specs());
        assert!(draft_prompt.contains("고양이 마스코트 4컷 만화"));
        assert!(draft_prompt.contains("ig_4_5"));

        let deck = CardNewsDeck {
            id: "deck_1".to_string(),
            title: "테스트 덱".to_string(),
            topic: "카페 신메뉴".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            text_mode: "ai_render".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            overlay_theme: "comic_strip".to_string(),
            layout_mode: "single".to_string(),
            enrich_story: false,
            business_id: None,
            ref_images: Vec::new(),
            style_bible: StyleBible::default(),
            slides: vec![CardSlide {
                index: 0,
                role: "cover".to_string(),
                headline: "첫 장면".to_string(),
                ..Default::default()
            }],
            caption: "캡션".to_string(),
            hashtags: vec!["인스타툰".to_string()],
            consistency: None,
            story_fit: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_deck_id: None,
            sequel_recap: String::new(),
            confirmed: false,
            uploads: Vec::new(),
            created_at: 100,
            updated_at: 100,
        };
        let saved_deck = upsert_deck_in(&decks_file, deck).unwrap();
        assert_eq!(saved_deck.title, "테스트 덱");
        assert_eq!(load_decks_from(&decks_file).unwrap().len(), 1);

        let after_del = delete_deck_in(&decks_file, &img_root, "deck_1").unwrap();
        assert!(after_del.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_consistent_slide_prompt_enforces_anti_clone_and_text_rules() {
        let bible = StyleBible {
            art_style: "warm pastel Korean webtoon line art".to_string(),
            color_palette: "cream #FAF6F0, espresso brown #3B2820, coral #FF7B54".to_string(),
            lighting_mood: "soft morning café window light".to_string(),
            character_sheet: "Mina, 20s woman, short bob hair, round glasses, mustard cardigan".to_string(),
            composition_rule: "clear narrative focus".to_string(),
            negative_rules: "photorealistic skin, distorted fingers".to_string(),
        };
        let spec = builtin_specs().into_iter().next().unwrap();

        let slide2 = CardSlide {
            index: 1,
            role: "setup".to_string(),
            headline: "주문 순간".to_string(),
            speech_bubble: "오늘도 라떼 하나요!".to_string(),
            camera_shot: "over-the-shoulder shot from behind Mina looking at espresso bar".to_string(),
            scene_action: "Mina leans toward the wooden counter pointing at the menu".to_string(),
            delta_from_prev: "Camera moved behind Mina inside the cafe instead of outdoor establishing shot".to_string(),
            visual_prompt: "Mina standing at wooden counter ordering coffee from barista".to_string(),
            continuity_note: "Same mustard cardigan and round glasses".to_string(),
            ..Default::default()
        };

        let prompt = build_consistent_slide_prompt(
            &bible,
            &slide2,
            4,
            &spec,
            &["Series Anchor", "Prev Slide"],
            Some("Change pose away from front cover"),
            ModeFormat::Comic,
            None,
        );
        assert!(prompt.contains("CRITICAL ANTI-CLONE RULE"));
        assert!(!prompt.contains("STRICT ZERO-TEXT RULE"));
        assert!(prompt.contains("오늘도 라떼 하나요!"));
        assert!(prompt.contains("over-the-shoulder"));
        assert!(prompt.contains("Change pose away from front cover"));
    }

    #[test]
    fn resolve_slide_references_handles_strategies_and_deapi_limit() {
        let dir = temp_dir("bp_cn_ref_test");
        std::fs::create_dir_all(&dir).unwrap();
        let anchor = dir.join("a.jpg");
        let prev = dir.join("p.jpg");
        let biz = dir.join("b.jpg");
        let deck_r = dir.join("d.jpg");
        std::fs::write(&anchor, b"a").unwrap();
        std::fs::write(&prev, b"p").unwrap();
        std::fs::write(&biz, b"b").unwrap();
        std::fs::write(&deck_r, b"d").unwrap();

        let (p0, _) = resolve_slide_references(
            "hybrid_chain",
            0,
            Some(&anchor),
            None,
            Some(&biz),
            None,
            &[],
            "kie",
            false,
        );
        // Without explicit deck_ref/bundle in hybrid_chain, slide 0 stays pure anchor + biz fallback if empty
        assert_eq!(p0, vec![biz.clone()]);

        // Attached generation bundle applies automatically to Slide 0
        let bundle = vec![deck_r.clone()];
        let (p0_bundle, _) = resolve_slide_references(
            "anchor_lock",
            0,
            None,
            None,
            None,
            None,
            &bundle,
            "kie",
            false,
        );
        assert_eq!(p0_bundle, vec![deck_r.clone()]);

        let (p2_kie, _) = resolve_slide_references(
            "hybrid_chain",
            2,
            Some(&anchor),
            Some(&prev),
            None,
            Some(&deck_r),
            &bundle,
            "kie",
            false,
        );
        assert_eq!(p2_kie, vec![anchor.clone(), prev.clone(), deck_r.clone()]);

        let (p2_deapi, _) = resolve_slide_references(
            "hybrid_chain",
            2,
            Some(&anchor),
            Some(&prev),
            None,
            None,
            &[],
            "deapi",
            false,
        );
        assert_eq!(p2_deapi, vec![anchor.clone()]);

        let (p2_deapi_explicit, _) = resolve_slide_references(
            "anchor_lock",
            2,
            Some(&anchor),
            Some(&prev),
            None,
            Some(&deck_r),
            &bundle,
            "deapi",
            false,
        );
        assert_eq!(p2_deapi_explicit, vec![deck_r.clone()]);

        let (p_biz, _) = resolve_slide_references(
            "business_anchor",
            1,
            Some(&anchor),
            Some(&prev),
            Some(&biz),
            None,
            &[],
            "antigravity",
            false,
        );
        assert_eq!(p_biz, vec![biz, anchor]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_targeted_edit_prompt_includes_user_edit_and_preservation() {
        let bible = StyleBible {
            art_style: "warm pastel webtoon".to_string(),
            color_palette: "cream and navy".to_string(),
            ..Default::default()
        };
        let slide = CardSlide {
            index: 1,
            role: "setup".to_string(),
            speech_bubble: "커피 마시고 싶다".to_string(),
            ..Default::default()
        };
        let spec = builtin_specs().into_iter().next().unwrap();
        let prompt = build_targeted_edit_prompt(
            &bible,
            &slide,
            4,
            &spec,
            &["Current slide base", "Series anchor"],
            "배경을 비 오는 창가로 바꾸고 캐릭터가 더 놀란 표정으로 수정해줘",
            ModeFormat::Comic,
            None,
        );
        assert!(prompt.contains("[TARGETED IMAGE EDIT ON SLIDE 2 OF 4]"));
        assert!(prompt.contains("배경을 비 오는 창가로 바꾸고"));
        assert!(prompt.contains("커피 마시고 싶다"));
    }

    #[test]
    fn multi_bubble_prompt_renders_all_kinds_and_legacy_fallback() {
        let bible = StyleBible {
            art_style: "warm pastel 4-cut webtoon".to_string(),
            color_palette: "cream and coral".to_string(),
            ..Default::default()
        };
        let spec = builtin_specs().into_iter().next().unwrap();

        let slide_multi = CardSlide {
            index: 2,
            role: "climax".to_string(),
            headline: "엄마와 아이 티키타카".to_string(),
            speech_bubbles: vec![
                SpeechBubble {
                    speaker: "나레이션".to_string(),
                    kind: "narration".to_string(),
                    text: "그때였다".to_string(),
                    position: "top-left".to_string(),
                },
                SpeechBubble {
                    speaker: "엄마".to_string(),
                    kind: "speech".to_string(),
                    text: "손에 짐이 많아서...".to_string(),
                    position: "top-right".to_string(),
                },
                SpeechBubble {
                    speaker: "아이".to_string(),
                    kind: "thought".to_string(),
                    text: "그럼 간단한데?".to_string(),
                    position: "mid-left".to_string(),
                },
                SpeechBubble {
                    speaker: String::new(),
                    kind: "sfx".to_string(),
                    text: "번쩍!".to_string(),
                    position: "mid-right".to_string(),
                },
                SpeechBubble {
                    speaker: "무시".to_string(),
                    kind: "speech".to_string(),
                    text: "   ".to_string(),
                    position: String::new(),
                },
                SpeechBubble {
                    speaker: "아이".to_string(),
                    kind: "speech".to_string(),
                    text: "그럼 짐을 버려!".to_string(),
                    position: "bottom-right".to_string(),
                },
                SpeechBubble {
                    speaker: "엄마".to_string(),
                    kind: "speech".to_string(),
                    text: "그게 무슨 말이니!".to_string(),
                    position: "bottom-left".to_string(),
                },
                SpeechBubble {
                    speaker: "초과".to_string(),
                    kind: "speech".to_string(),
                    text: "7번째는 제외됨".to_string(),
                    position: String::new(),
                },
            ],
            ..Default::default()
        };

        let collected = collect_slide_bubbles(&slide_multi);
        assert_eq!(collected.len(), 6);
        assert_eq!(collected[0].kind, "narration");
        assert_eq!(collected[4].text, "그럼 짐을 버려!");
        assert_eq!(collected[5].text, "그게 무슨 말이니!");

        let gen_prompt = build_consistent_slide_prompt(
            &bible,
            &slide_multi,
            4,
            &spec,
            &["Series anchor"],
            None,
            ModeFormat::Comic,
            None,
        );
        assert!(gen_prompt.contains("[COMIC DIALOGUE, BUBBLES & SFX — RENDER IN READING ORDER]"));
        assert!(gen_prompt.contains("#1 [clean rectangular narration caption box]"));
        assert!(gen_prompt.contains("#2 [white oval comic speech bubble with pointer tail]"));
        assert!(gen_prompt.contains("#3 [fluffy cloud thought bubble]"));
        assert!(gen_prompt.contains("#4 [stylized hand-lettered Korean comic sound-effect (SFX)]"));
        assert!(gen_prompt.contains("#5 [white oval comic speech bubble with pointer tail]"));
        assert!(gen_prompt.contains("#6 [white oval comic speech bubble with pointer tail]"));
        assert!(gen_prompt.contains("그때였다"));
        assert!(gen_prompt.contains("손에 짐이 많아서..."));
        assert!(gen_prompt.contains("그럼 간단한데?"));
        assert!(gen_prompt.contains("번쩍!"));
        assert!(gen_prompt.contains("그럼 짐을 버려!"));
        assert!(gen_prompt.contains("그게 무슨 말이니!"));
        assert!(!gen_prompt.contains("7번째는 제외됨"));

        let edit_prompt = build_targeted_edit_prompt(
            &bible,
            &slide_multi,
            4,
            &spec,
            &["Current slide"],
            "아이 표정을 더 단호하게 바꿔줘",
            ModeFormat::Comic,
            None,
        );
        assert!(edit_prompt.contains("#5 [white oval comic speech bubble with pointer tail]"));
        assert!(edit_prompt.contains("그럼 짐을 버려!"));

        let legacy_slide = CardSlide {
            index: 0,
            speech_bubble: "레거시 말풍선".to_string(),
            ..Default::default()
        };
        let legacy_collected = collect_slide_bubbles(&legacy_slide);
        assert_eq!(legacy_collected.len(), 1);
        assert_eq!(legacy_collected[0].kind, "speech");
        assert_eq!(legacy_collected[0].text, "레거시 말풍선");
    }

    #[test]
    fn should_run_wave2_parallel_enables_parallel_for_all_except_prev_chain() {
        assert!(should_run_wave2_parallel("anchor_lock", false));
        assert!(should_run_wave2_parallel("hybrid_chain", false));
        assert!(should_run_wave2_parallel("business_anchor", false));
        assert!(!should_run_wave2_parallel("prev_chain", false));
        assert!(should_run_wave2_parallel("prev_chain", true));
    }

    #[test]
    fn build_contact_sheet_and_export_work_and_block_traversal() {
        let dir = temp_dir("bp_cn_sheet_test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for i in 0..4 {
            let p = dir.join(format!("s{}.jpg", i));
            DynamicImage::new_rgb8(200, 250).save(&p).unwrap();
            paths.push(p);
        }

        let sheet = dir.join("contact_sheet.jpg");
        build_contact_sheet(&paths, &sheet).unwrap();
        let meta = image::image_dimensions(&sheet).unwrap();
        // 3 columns, 2 rows, tile_w=540, tile_h=675, gutter=16 -> w = 16 + 3*556 = 1684, h = 16 + 2*691 = 1398
        assert_eq!(meta, (1684, 1398));

        let payload_bytes = b"PNG_FAKE_BYTES";
        let data_url = format!("data:image/png;base64,{}", encode_base64(payload_bytes));
        let export_dir = dir.join("export");
        let res = export_cardnews_files_to(
            &export_dir,
            &[ExportFilePayload {
                filename: "../../etc/01_cover.png".to_string(),
                data_url: Some(data_url),
                source_path: None,
            }],
            Some("인스타 본문\n#태그"),
        )
        .unwrap();
        assert_eq!(res.file_count, 2);
        assert_eq!(
            std::fs::read(export_dir.join("01_cover.png")).unwrap(),
            payload_bytes
        );
        assert_eq!(
            std::fs::read_to_string(export_dir.join("caption.txt")).unwrap(),
            "인스타 본문\n#태그"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn story_fit_and_webtoon_2cut_plan_prompt_and_normalization() {
        let mode = builtin_modes().into_iter().find(|m| m.id == "swipe_comic").unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let req = PlanCardNewsRequest {
            topic: "긴 여행 일기".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            slide_count: 6,
            layout_mode: "webtoon_2cut".to_string(),
            enrich_story: true,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            part_context: None,
            quality_directives: Vec::new(),
        };
        let prompt = build_cardnews_plan_prompt(&req, &mode, &spec);
        assert!(prompt.contains("웹툰·만화 2컷 분할 레이아웃 규칙"));
        assert!(prompt.contains("panel_style"));
        assert!(prompt.contains("border-crossing bubbles"));
        assert!(prompt.contains("story_fit"));
        assert!(prompt.contains("최대 12컷 / 6장"));
        assert!(prompt.contains("[독자 이해도 & 맥락 전달 필수 원칙]"));
        assert!(prompt.contains("[이야기에 살 붙이기: ON"));

        let mut faithful_req = req.clone();
        faithful_req.enrich_story = false;
        let faithful_prompt = build_cardnews_plan_prompt(&faithful_req, &mode, &spec);
        assert!(faithful_prompt.contains("[이야기에 살 붙이기: OFF"));

        let single_slides: Vec<CardSlide> = (0..6)
            .map(|i| CardSlide {
                index: i,
                ..Default::default()
            })
            .collect();

        let fit_ok = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "ok".to_string(),
                estimated_cuts: 6,
                planned_cuts: 6,
                recommended_parts: 1,
                warning: String::new(),
                reason: String::new(),
            }),
            &single_slides,
            6,
            "single",
        );
        assert_eq!(fit_ok.status, "ok");

        let fit_2cut = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "ok".to_string(),
                estimated_cuts: 10,
                planned_cuts: 6,
                recommended_parts: 1,
                warning: String::new(),
                reason: String::new(),
            }),
            &single_slides,
            6,
            "single",
        );
        assert_eq!(fit_2cut.status, "split_cuts");
        assert!(!fit_2cut.warning.is_empty());

        let fit_parts = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "split_parts".to_string(),
                estimated_cuts: 26,
                planned_cuts: 12,
                recommended_parts: 2,
                warning: String::new(),
                reason: String::new(),
            }),
            &single_slides,
            6,
            "webtoon_2cut",
        );
        assert_eq!(fit_parts.status, "split_parts");
        assert_eq!(fit_parts.recommended_parts, 3);

        let ten_slides: Vec<CardSlide> = (0..10)
            .map(|i| CardSlide {
                index: i,
                ..Default::default()
            })
            .collect();
        let fit_40_single = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "split_parts".to_string(),
                estimated_cuts: 40,
                planned_cuts: 10,
                recommended_parts: 2,
                warning: String::new(),
                reason: String::new(),
            }),
            &ten_slides,
            10,
            "single",
        );
        assert_eq!(fit_40_single.recommended_parts, 4);

        let fit_max_6 = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "split_parts".to_string(),
                estimated_cuts: 120,
                planned_cuts: 10,
                recommended_parts: 2,
                warning: String::new(),
                reason: String::new(),
            }),
            &ten_slides,
            10,
            "single",
        );
        assert_eq!(fit_max_6.recommended_parts, 6);
    }

    #[test]
    fn split_2v_slide_prompts_cover_ai_render_and_overlay() {
        let bible = StyleBible {
            art_style: "warm pastel Korean webtoon".to_string(),
            color_palette: "cream and coral".to_string(),
            ..Default::default()
        };
        let spec = builtin_specs().into_iter().next().unwrap();
        let split_slide = CardSlide {
            index: 2,
            role: "body".to_string(),
            layout: "split_2v".to_string(),
            panel_style: "diagonal slash".to_string(),
            panels: vec![
                SlidePanel {
                    camera_shot: "wide office shot".to_string(),
                    scene_action: "Mina checks her empty coffee mug".to_string(),
                    visual_prompt: "Mina staring at empty mug on desk".to_string(),
                    headline: "빈 컵 발견".to_string(),
                    body_text: "아침부터 커피가 떨어졌다".to_string(),
                    speech_bubbles: vec![SpeechBubble {
                        speaker: "미나".to_string(),
                        kind: "thought".to_string(),
                        text: "어떡하지?".to_string(),
                        position: "top-left".to_string(),
                    }],
                },
                SlidePanel {
                    camera_shot: "close-up rushing out".to_string(),
                    scene_action: "Mina grabs coat and runs to elevator".to_string(),
                    visual_prompt: "Mina putting on coat running toward elevator".to_string(),
                    headline: "카페로 출발".to_string(),
                    body_text: "결국 1층 카페로 뛰어갔다".to_string(),
                    speech_bubbles: vec![SpeechBubble {
                        speaker: "미나".to_string(),
                        kind: "sfx".to_string(),
                        text: "후다닥!".to_string(),
                        position: "bottom-right".to_string(),
                    }],
                },
            ],
            ..Default::default()
        };
        assert!(split_slide.is_split_2cut());
        assert_eq!(split_slide.cut_count(), 2);

        let ai_prompt = build_consistent_slide_prompt(
            &bible,
            &split_slide,
            6,
            &spec,
            &["Series Anchor"],
            None,
            ModeFormat::Comic,
            None,
        );
        assert!(ai_prompt.contains("[DYNAMIC 2-PANEL COMIC / WEBTOON PAGE LAYOUT — EXACTLY 2 CUTS]"));
        assert!(ai_prompt.contains("diagonal slash"));
        assert!(ai_prompt.contains("cross panel borders"));
        assert!(ai_prompt.contains("CUT 1 DIALOGUE"));
        assert!(ai_prompt.contains("어떡하지?"));
        assert!(ai_prompt.contains("CUT 2 DIALOGUE"));
        assert!(ai_prompt.contains("후다닥!"));
        assert!(!ai_prompt.contains("STRICT ZERO-TEXT RULE"));

        let edit_prompt = build_targeted_edit_prompt(
            &bible,
            &split_slide,
            6,
            &spec,
            &["Current slide"],
            "하단 컷 배경을 비 오는 거리로 바꿔줘",
            ModeFormat::Comic,
            None,
        );
        assert!(edit_prompt.contains("[2-PANEL COMIC LAYOUT PRESERVATION]"));
        assert!(edit_prompt.contains("후다닥!"));
    }

    #[test]
    fn series_split_prompt_and_legacy_deck_backward_compat() {
        let mode = builtin_modes().into_iter().find(|m| m.id == "swipe_comic").unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let split_req = SplitSeriesRequest {
            topic: "신입 디자이너의 첫 프로젝트 완주 대장정".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            slides_per_part: 8,
            layout_mode: "webtoon_2cut".to_string(),
            enrich_story: true,
            part_count: Some(3),
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            ..Default::default()
        };
        let prompt = build_series_split_prompt(&split_req, &mode, &spec);
        assert!(prompt.contains("정확히 3화"));
        assert!(prompt.contains("총 24장 분량"));
        assert!(prompt.contains("화수 증가 시 밀도 유지 필수"));
        assert!(prompt.contains("내용 압축이나 사건 생략 없이"));
        assert!(prompt.contains("[이야기에 살 붙이기 ON]"));
        assert!(prompt.contains("style_bible"));

        let legacy_json = r#"{
            "id": "legacy_1",
            "title": "예전 덱",
            "topic": "테스트",
            "mode_id": "swipe_comic",
            "spec_id": "ig_4_5",
            "slides": [{"index": 0, "role": "cover", "headline": "표지"}],
            "created_at": 100,
            "updated_at": 200
        }"#;
        let parsed: CardNewsDeck = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.layout_mode, "single");
        assert_eq!(parsed.slides[0].layout, "single");
        assert_eq!(parsed.slides[0].cut_count(), 1);
        assert!(parsed.series_id.is_none());
    }

    #[test]
    fn parse_plan_response_tolerates_nulls_and_string_numbers() {
        let raw_envelope = r#"{
            "status": "SUCCESS",
            "response": "```json\n{\n  \"title\": null,\n  \"story_fit\": {\n    \"status\": \"split_parts\",\n    \"estimated_cuts\": \"42\",\n    \"planned_cuts\": \"10\",\n    \"recommended_parts\": \"4\",\n    \"warning\": null,\n    \"reason\": null\n  },\n  \"style_bible\": {\n    \"art_style\": \"dark horror Korean webtoon\",\n    \"color_palette\": null,\n    \"lighting_mood\": null,\n    \"character_sheet\": null,\n    \"composition_rule\": null,\n    \"negative_rules\": null\n  },\n  \"slides\": [\n    {\n      \"role\": \"cover\",\n      \"layout\": null,\n      \"panels\": null,\n      \"headline\": null,\n      \"body_text\": null,\n      \"speech_bubble\": null,\n      \"speech_bubbles\": [\n        {\"speaker\": null, \"kind\": null, \"text\": \"내비만 믿고 갔는데...\", \"position\": null}\n      ],\n      \"camera_shot\": \"wide shot\",\n      \"scene_action\": \"car stops at reservoir\",\n      \"delta_from_prev\": null,\n      \"visual_prompt\": \"sedan at night reservoir\",\n      \"continuity_note\": null,\n      \"biz_ref_index\": \"\",\n      \"deck_ref_index\": null\n    }\n  ],\n  \"caption\": null,\n  \"hashtags\": [\"살목지\", \"심야괴담회\"]\n}\n```"
        }"#;
        let parsed: PlanCardNewsResponse = parse_cli_json_value(raw_envelope, "스토리보드").unwrap();
        assert_eq!(parsed.slides.len(), 1);
        assert_eq!(parsed.slides[0].speech_bubbles[0].text, "내비만 믿고 갔는데...");
        assert_eq!(parsed.slides[0].biz_ref_index, None);
        let fit = parsed.story_fit.unwrap();
        assert_eq!(fit.estimated_cuts, 42);
        assert_eq!(fit.recommended_parts, 4);
    }

    #[test]
    fn living_style_bible_merges_new_characters_and_sequel_prompt_tracks_anchors() {
        let ep1_sheet = "Minho (20s Korean man, messy black hair, dark navy trench coat)";
        let ep3_planned = "Minho (20s Korean man, messy black hair, dark navy trench coat); [3화 신규] Shaman Kang (50s woman, stern eyes, dark hanbok, wooden prayer beads)";
        let merged = merge_character_sheet(ep1_sheet, ep3_planned);
        assert!(merged.contains("Minho (20s Korean man"));
        assert!(merged.contains("Shaman Kang (50s woman"));
        assert_eq!(merged.matches("Minho").count(), 1);

        // Even if the planner only outputs the new character, the shared sheet is preserved.
        let ep4_only_new = "[4화 신규] Ghost Girl (pale skin, wet soaked white dress)";
        let merged_ep4 = merge_character_sheet(&merged, ep4_only_new);
        assert!(merged_ep4.contains("Minho (20s Korean man"));
        assert!(merged_ep4.contains("Shaman Kang (50s woman"));
        assert!(merged_ep4.contains("Ghost Girl (pale skin"));

        let mode = builtin_modes().into_iter().next().unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let req = PlanCardNewsRequest {
            topic: "4화: 3화에서 등장한 무당 강씨와 민호가 다시 살목지를 찾는다".to_string(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 6,
            layout_mode: "webtoon_2cut".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: vec![
                BusinessContextImage {
                    index: 0,
                    label: "1화 기준 앵커 (민호)".to_string(),
                },
                BusinessContextImage {
                    index: 1,
                    label: "3화 신규: 무당(신규인물)".to_string(),
                },
            ],
            extra_instructions: None,
            part_context: Some(SeriesPartContext {
                part_number: 4,
                total_parts: 4,
                is_sequel: true,
                part_title: "4화".to_string(),
                part_summary: "무당 강씨의 진짜 목적이 드러난다".to_string(),
                prev_part_ending: "3화 마지막: 무당이 인형을 들고 미소짓는다".to_string(),
                prev_story_recap: "[1화] 민호가 살목지에 감 [3화] 무당 강씨가 새로 등장함".to_string(),
                next_part_hook: String::new(),
                shared_style_bible: Some(StyleBible {
                    art_style: "dark Korean horror webtoon".to_string(),
                    color_palette: "charcoal, pale blue, blood red".to_string(),
                    lighting_mood: "eerie moonlight".to_string(),
                    character_sheet: merged.clone(),
                    composition_rule: "cinematic framing".to_string(),
                    negative_rules: "cute chibi".to_string(),
                }),
            }),
            quality_directives: Vec::new(),
        };

        let prompt = build_cardnews_plan_prompt(&req, &mode, &spec);
        assert!(prompt.contains("[후속작 이어쓰기 모드 — 4화"));
        assert!(prompt.contains("직전 화들 누적 줄거리 요약"));
        assert!(prompt.contains("[3화 신규] Shaman Kang"));
        assert!(prompt.contains("deck_ref_index"));
        assert!(prompt.contains("anchor_label"));
        assert!(prompt.contains("3화 신규: 무당(신규인물)"));
    }

    #[test]
    fn same_scene_continuity_locks_prev_ref_prompt_and_wave_batches() {
        let slides = vec![
            CardSlide {
                index: 0,
                scene_continuity: "same_scene".to_string(),
                ..Default::default()
            },
            CardSlide {
                index: 1,
                scene_continuity: "new_scene".to_string(),
                ..Default::default()
            },
            CardSlide {
                index: 2,
                scene_continuity: "same_scene".to_string(),
                ..Default::default()
            },
            CardSlide {
                index: 3,
                scene_continuity: "new_scene".to_string(),
                ..Default::default()
            },
            CardSlide {
                index: 4,
                scene_continuity: "same_scene".to_string(),
                ..Default::default()
            },
            CardSlide {
                index: 5,
                scene_continuity: "same_scene".to_string(),
                ..Default::default()
            },
        ];
        // Slide 0 is never treated as same_scene even if raw JSON sets it.
        assert!(!slides[0].is_same_scene());
        assert!(!slides[1].is_same_scene());
        assert!(slides[2].is_same_scene());

        // Without any same_scene interior slides, Wave 2 stays a single parallel batch.
        let single_batch = partition_wave2_batches(&[1, 3], &slides);
        assert_eq!(single_batch, vec![vec![1, 3]]);

        // Dependent same_scene slides wait only for their immediate predecessor.
        let chained_batches = partition_wave2_batches(&[1, 2, 3, 4, 5], &slides);
        assert_eq!(chained_batches, vec![vec![1, 3], vec![2, 4], vec![5]]);

        // Reference order: same_scene puts prev FIRST even under anchor_lock / deapi.
        let dir = temp_dir("bp_cn_same_scene_test");
        std::fs::create_dir_all(&dir).unwrap();
        let anchor = dir.join("a.jpg");
        let prev = dir.join("p.jpg");
        let deck_r = dir.join("d.jpg");
        std::fs::write(&anchor, b"a").unwrap();
        std::fs::write(&prev, b"p").unwrap();
        std::fs::write(&deck_r, b"d").unwrap();

        let (same_kie, same_roles) = resolve_slide_references(
            "anchor_lock",
            2,
            Some(&anchor),
            Some(&prev),
            None,
            Some(&deck_r),
            &[],
            "kie",
            true,
        );
        assert_eq!(same_kie, vec![prev.clone(), deck_r.clone(), anchor.clone()]);
        assert!(same_roles[0].contains("EXACT SAME CONTINUOUS SCENE"));

        let (same_deapi, _) = resolve_slide_references(
            "anchor_lock",
            2,
            Some(&anchor),
            Some(&prev),
            None,
            Some(&deck_r),
            &[],
            "deapi",
            true,
        );
        assert_eq!(same_deapi, vec![prev.clone()]);

        let (new_scene_kie, _) = resolve_slide_references(
            "hybrid_chain",
            3,
            Some(&anchor),
            Some(&prev),
            None,
            Some(&deck_r),
            &[],
            "kie",
            false,
        );
        assert_eq!(new_scene_kie, vec![anchor, prev, deck_r]);

        // Prompt check: same_scene locks set/outfit/posture instead of forcing background changes.
        let bible = StyleBible::default();
        let spec = builtin_specs().into_iter().next().unwrap();
        let same_prompt = build_consistent_slide_prompt(
            &bible,
            &slides[2],
            6,
            &spec,
            &[same_roles[0]],
            None,
            ModeFormat::Comic,
            None,
        );
        assert!(same_prompt.contains("SAME-SCENE CONTINUITY LOCK"));
        assert!(!same_prompt.contains("CRITICAL ANTI-CLONE RULE"));
        assert!(!same_prompt.contains("changed background context"));

        let new_prompt = build_consistent_slide_prompt(
            &bible,
            &slides[1],
            6,
            &spec,
            &["Series Visual Anchor"],
            None,
            ModeFormat::Comic,
            None,
        );
        assert!(new_prompt.contains("CRITICAL ANTI-CLONE RULE"));
        assert!(!new_prompt.contains("SAME-SCENE CONTINUITY LOCK"));

        // Planner prompt advertises `scene_continuity`.
        let mode = builtin_modes().into_iter().find(|m| m.id == "swipe_comic").unwrap();
        let req = PlanCardNewsRequest {
            topic: "카페 테이블 대화".to_string(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 4,
            layout_mode: "single".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            part_context: None,
            quality_directives: Vec::new(),
        };
        let plan_prompt = build_cardnews_plan_prompt(&req, &mode, &spec);
        assert!(plan_prompt.contains("\"scene_continuity\""));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    #[ignore = "live end-to-end consistency verification requiring agy CLI"]
    async fn live_cardnews_swipe_comic_consistency_check() {
        let env = env_check::check_environment();
        let agy_path = env.ai_cli.path.expect("agy CLI must be installed");
        let cfg = load_cardnews_config_from(&env_check::cardnews_config_file_path())
            .unwrap_or_else(|_| build_config_response(&CardNewsConfig::default()));

        let req = PlanCardNewsRequest {
            topic: "월요일 아침 카페인 없이 버티려다 결국 커피 사마시는 직장인의 4단계".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            slide_count: 4,
            layout_mode: "single".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: Some("gemini-4-hydrogen-low".to_string()),
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: Some(
                "4컷이 표지 썸네일 반복이 아니라 기(출근길 다짐)→승(점심 직후 졸음)→전(카페 앞 유혹과 주문)→결(아아 한 모금의 행복)으로 시각적 장소·앵글·행동이 완전히 달라지도록 기획".to_string(),
            ),
            part_context: None,
            quality_directives: Vec::new(),
        };

        let plan = plan_cardnews_deck(&agy_path, &req, &cfg)
            .await
            .expect("plan failed");
        println!("PLAN TITLE: {}", plan.title);
        println!("STYLE BIBLE: {:?}", plan.style_bible);
        for s in &plan.slides {
            println!(
                "  Slide {} [{}] shot={} | delta={}",
                s.index, s.role, s.camera_shot, s.delta_from_prev
            );
        }

        let live_root = PathBuf::from("/tmp/blogposter_cn_live_check");
        let deck_id = format!("live_{}", now_unix_ms());
        let spec = find_spec(&cfg.specs, "ig_4_5");
        let gen_req = GenerateCardSlidesRequest {
            deck_id: deck_id.clone(),
            provider: "antigravity".to_string(),
            model: None,
            spec: spec.clone(),
            mode_id: "swipe_comic".to_string(),
            mode_style_prompt: String::new(),
            overlay_theme: "comic_strip".to_string(),
            text_mode: "ai_render".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            style_bible: plan.style_bible.clone(),
            slides: plan.slides.clone(),
            biz_ref_paths: Vec::new(),
            deck_ref_paths: Vec::new(),
            target_indices: Vec::new(),
            fix_hints: HashMap::new(),
            edit_from_current: false,
        };

        let settings = ImageSettings::default();
        let items = generate_cardnews_slides(
            &gen_req,
            &settings,
            Some(&agy_path),
            &live_root,
            &|prog| println!("PROGRESS: {}", prog.message),
        )
        .await
        .expect("slide generation failed");

        let mut slides = plan.slides;
        for item in items {
            if let Some(s) = slides.iter_mut().find(|s| s.index == item.index) {
                s.image_path = Some(item.image_path.clone());
                s.provider = Some(item.provider);
                s.model = Some(item.model);
                s.generation_mode = Some(item.generation_mode);
            }
            println!("GENERATED SLIDE {}: {}", item.index, slides[item.index].image_path.as_deref().unwrap_or(""));
        }

        let deck = CardNewsDeck {
            id: deck_id,
            title: plan.title,
            topic: req.topic,
            mode_id: req.mode_id,
            spec_id: req.spec_id,
            text_mode: "ai_render".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            overlay_theme: "comic_strip".to_string(),
            layout_mode: "single".to_string(),
            enrich_story: false,
            business_id: None,
            ref_images: Vec::new(),
            style_bible: plan.style_bible,
            slides,
            caption: plan.caption,
            hashtags: plan.hashtags,
            consistency: None,
            story_fit: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_deck_id: None,
            sequel_recap: String::new(),
            confirmed: false,
            uploads: Vec::new(),
            created_at: now_unix_ms(),
            updated_at: now_unix_ms(),
        };

        let report = review_cardnews_consistency(
            &agy_path,
            &deck,
            Some("gemini-4-hydrogen-low"),
            &live_root,
            &[],
        )
        .await
        .expect("consistency review failed");

        println!("CONTACT SHEET: {:?}", report.contact_sheet_path);
        println!(
            "QC SCORES -> overall={}, style={}, continuity={}, progression={}, readability={}",
            report.overall_score,
            report.style_score,
            report.continuity_score,
            report.progression_score,
            report.readability_score
        );
        println!(
            "QC REPORT JSON: {}",
            serde_json::to_string_pretty(&report).unwrap()
        );
        assert_eq!(deck.slides.len(), 4);
    }

    #[test]
    fn sequel_story_fit_floor_and_continuation_split_prompt() {
        assert_eq!(estimate_floor_cuts_from_story("짧은 카페 데이트 이야기", false), 0);

        let long_story = (1..=14)
            .map(|i| {
                format!(
                    "{}. 주인공 민호가 어두운 복도 끝에서 낡은 부적을 발견하고 무당 강씨와 대치하며 진실을 추궁한다.",
                    i
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(estimate_floor_cuts_from_story(&long_story, false) >= 20);
        assert!(estimate_floor_cuts_from_story(&long_story, true) >= 24);

        // Even in webtoon_2cut 10-slide mode where planned_cuts is 18, exceeding planned_cuts triggers split_parts.
        let slides_10: Vec<CardSlide> = (0..10)
            .map(|i| CardSlide {
                index: i,
                layout: if (1..9).contains(&i) {
                    "split_2v".to_string()
                } else {
                    "single".to_string()
                },
                panels: if (1..9).contains(&i) {
                    vec![SlidePanel::default(), SlidePanel::default()]
                } else {
                    Vec::new()
                },
                ..Default::default()
            })
            .collect();
        let fit = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "ok".to_string(),
                estimated_cuts: 20,
                planned_cuts: 18,
                recommended_parts: 1,
                warning: String::new(),
                reason: String::new(),
            }),
            &slides_10,
            10,
            "webtoon_2cut",
        );
        assert_eq!(fit.status, "split_parts");
        assert!(fit.recommended_parts >= 2);

        let mode = builtin_modes().into_iter().next().unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let sequel_plan_req = PlanCardNewsRequest {
            topic: long_story.clone(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 10,
            layout_mode: "webtoon_2cut".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            quality_directives: Vec::new(),
            part_context: Some(SeriesPartContext {
                part_number: 4,
                total_parts: 4,
                is_sequel: true,
                part_title: "4화".to_string(),
                part_summary: long_story.clone(),
                prev_part_ending: "3화 마지막 장면".to_string(),
                prev_story_recap: "[1화~3화 요약]".to_string(),
                next_part_hook: String::new(),
                shared_style_bible: None,
            }),
        };
        let sequel_plan_prompt = build_cardnews_plan_prompt(&sequel_plan_req, &mode, &spec);
        assert!(sequel_plan_prompt.contains("분량 초과 시 경고 필수"));
        assert!(sequel_plan_prompt.contains("4~5화"));

        let split_req = SplitSeriesRequest {
            topic: long_story,
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slides_per_part: 10,
            layout_mode: "webtoon_2cut".to_string(),
            enrich_story: true,
            part_count: Some(3),
            text_mode: Some("ai_render".to_string()),
            start_part_number: Some(4),
            existing_series_id: Some("seq_salmokji".to_string()),
            existing_series_title: Some("살목지 괴담".to_string()),
            is_sequel: true,
            prev_part_ending: Some("3화 끝: 무당이 인형을 들고 웃는다".to_string()),
            prev_story_recap: Some("[1화] 민호가 살목지에 감\n[3화] 무당 강씨 등장".to_string()),
            shared_style_bible: Some(StyleBible {
                art_style: "dark horror webtoon".to_string(),
                character_sheet: "Minho, trench coat; Shaman Kang, dark hanbok".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let split_prompt = build_series_split_prompt(&split_req, &mode, &spec);
        assert!(split_prompt.contains("4화~6화"));
        assert!(split_prompt.contains("기존 연재 시리즈 제목: 살목지 괴담"));
        assert!(split_prompt.contains("[3화] 무당 강씨 등장"));
        assert!(split_prompt.contains("Minho, trench coat; Shaman Kang, dark hanbok"));
    }

    #[test]
    fn targeted_edit_prompt_and_refs_preserve_scene_and_avoid_copying_secondary_refs() {
        let dir = temp_dir("bp_cn_edit_ref_test");
        std::fs::create_dir_all(&dir).unwrap();
        let img0 = dir.join("s0.jpg");
        let img1 = dir.join("s1.jpg");
        let img2 = dir.join("s2.jpg");
        std::fs::write(&img0, b"0").unwrap();
        std::fs::write(&img1, b"1").unwrap();
        std::fs::write(&img2, b"2").unwrap();

        let mut slides = vec![
            CardSlide {
                index: 0,
                role: "cover".to_string(),
                image_path: Some(img0.to_string_lossy().to_string()),
                ..Default::default()
            },
            CardSlide {
                index: 1,
                role: "setup".to_string(),
                camera_shot: "medium shot at wooden cafe table".to_string(),
                scene_action: "Mina holds a ceramic mug".to_string(),
                visual_prompt: "Mina seated at wooden cafe table with yellow mug".to_string(),
                image_path: Some(img1.to_string_lossy().to_string()),
                ..Default::default()
            },
            CardSlide {
                index: 2,
                role: "body".to_string(),
                scene_continuity: "same_scene".to_string(),
                camera_shot: "close-up on Mina smiling".to_string(),
                scene_action: "Mina smiles warmly".to_string(),
                visual_prompt: "Close-up of Mina at same cafe table".to_string(),
                image_path: Some(img2.to_string_lossy().to_string()),
                ..Default::default()
            },
        ];

        let mut fix_hints = HashMap::new();
        fix_hints.insert(2, "머그컵 색상을 파란색으로 바꿔줘".to_string());
        let req = GenerateCardSlidesRequest {
            deck_id: "d_edit".to_string(),
            provider: "kie".to_string(),
            model: Some("nano-banana-3".to_string()),
            spec: builtin_specs().into_iter().next().unwrap(),
            mode_id: "swipe_comic".to_string(),
            mode_style_prompt: String::new(),
            overlay_theme: "comic_strip".to_string(),
            text_mode: "overlay".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            style_bible: StyleBible {
                art_style: "warm pastel Korean webtoon".to_string(),
                color_palette: "cream and navy".to_string(),
                lighting_mood: "morning window light".to_string(),
                character_sheet: "Mina, short bob hair, mustard cardigan".to_string(),
                composition_rule: "clean framing".to_string(),
                negative_rules: "outfit change".to_string(),
            },
            slides: slides.clone(),
            biz_ref_paths: Vec::new(),
            deck_ref_paths: Vec::new(),
            target_indices: vec![2],
            fix_hints,
            edit_from_current: true,
        };

        let mut slide_paths = HashMap::new();
        slide_paths.insert(0, img0.clone());
        slide_paths.insert(1, img1.clone());
        slide_paths.insert(2, img2.clone());

        let (input, mode_lbl) = build_slide_prompt_input(&req, &slides[2], &slide_paths, &[], 3);
        assert_eq!(mode_lbl, "img2img_edit");
        assert_eq!(input.ref_image_path.as_deref(), Some(img2.to_string_lossy().as_ref()));
        assert_eq!(input.extra_ref_paths, vec![img1.to_string_lossy().to_string(), img0.to_string_lossy().to_string()]);
        assert!(input.prompt.contains("STRICT IN-PLACE PRESERVATION RULE"));
        assert!(input.prompt.contains("NEVER copy Reference #2+'s background, pose, or framing"));
        assert!(input.prompt.contains("[EXISTING SLIDE SCENE TO KEEP INTACT"));
        assert!(input.prompt.contains("Close-up of Mina at same cafe table"));
        assert!(input.prompt.contains("Avoid: outfit change"));

        // Regenerating slide 0 alone when slides 1..2 exist should use slide 1 as style fallback
        slides[0].image_path = None;
        slide_paths.remove(&0);
        let regen0_req = GenerateCardSlidesRequest {
            target_indices: vec![0],
            fix_hints: HashMap::new(),
            edit_from_current: false,
            slides: slides.clone(),
            ..req
        };
        let (regen0_input, regen0_mode) =
            build_slide_prompt_input(&regen0_req, &slides[0], &slide_paths, &[], 3);
        assert_eq!(regen0_mode, "img2img");
        assert_eq!(regen0_input.ref_image_path.as_deref(), Some(img1.to_string_lossy().as_ref()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn consistency_qc_prompt_and_post_validation_catch_edited_defects() {
        let dir = temp_dir("bp_cn_qc_test");
        std::fs::create_dir_all(&dir).unwrap();
        let s0 = dir.join("s0.jpg");
        let s1 = dir.join("s1.jpg");
        let sheet = dir.join("contact_sheet.jpg");
        std::fs::write(&s0, b"0").unwrap();
        std::fs::write(&s1, b"1").unwrap();

        let deck = CardNewsDeck {
            id: "qc_deck".to_string(),
            title: "테스트".to_string(),
            topic: "카페 이야기".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            text_mode: "ai_render".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            overlay_theme: "comic_strip".to_string(),
            layout_mode: "single".to_string(),
            enrich_story: false,
            business_id: None,
            ref_images: Vec::new(),
            style_bible: StyleBible::default(),
            slides: vec![
                CardSlide { index: 0, role: "cover".to_string(), ..Default::default() },
                CardSlide { index: 1, role: "body".to_string(), ..Default::default() },
            ],
            caption: String::new(),
            hashtags: Vec::new(),
            consistency: None,
            story_fit: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_deck_id: None,
            sequel_recap: String::new(),
            confirmed: false,
            uploads: Vec::new(),
            created_at: 100,
            updated_at: 100,
        };

        let qc_prompt = build_consistency_qc_prompt(
            &deck,
            &sheet,
            &[(0, s0.clone()), (1, s1.clone())],
            &[1],
        );
        assert!(qc_prompt.contains("PRIORITY AUDIT FOR JUST-EDITED / REGENERATED SLIDES"));
        assert!(qc_prompt.contains(&s0.display().to_string()));
        assert!(qc_prompt.contains(&s1.display().to_string()));
        assert!(qc_prompt.contains("HARD FAIL / WARN RULES"));

        // Contradictory "pass" whose issue reports character/background mismatch must be downgraded & overall capped
        let mut rep = ConsistencyReport {
            overall_score: 88,
            style_score: 85,
            continuity_score: 84,
            progression_score: 85,
            readability_score: 90,
            summary: "전체 양호".to_string(),
            contact_sheet_path: None,
            slide_reviews: vec![
                SlideReview {
                    index: 0,
                    status: "pass".to_string(),
                    issue: "양호, 일관성 유지".to_string(),
                    fix_hint: String::new(),
                },
                SlideReview {
                    index: 1,
                    status: "pass".to_string(),
                    issue: "등장인물 얼굴과 배경 디테일이 다른 인물처럼 불일치함".to_string(),
                    fix_hint: "1번 앵커 얼굴로 재생성".to_string(),
                },
            ],
        };
        normalize_consistency_report(&mut rep, &[0, 1], &[1]);
        assert_eq!(rep.slide_reviews[0].status, "pass");
        assert_eq!(rep.slide_reviews[1].status, "fail");
        assert!(rep.overall_score <= 65);

        // Low continuity score with all rubber-stamped "pass" must downgrade focused slide
        let mut rubber_stamped = ConsistencyReport {
            overall_score: 82,
            style_score: 80,
            continuity_score: 48,
            progression_score: 80,
            readability_score: 85,
            summary: "연속성 저하".to_string(),
            contact_sheet_path: None,
            slide_reviews: vec![
                SlideReview { index: 0, status: "pass".to_string(), issue: "양호".to_string(), fix_hint: String::new() },
                SlideReview { index: 1, status: "pass".to_string(), issue: "양호".to_string(), fix_hint: String::new() },
            ],
        };
        normalize_consistency_report(&mut rubber_stamped, &[0, 1], &[1]);
        assert_eq!(rubber_stamped.slide_reviews[1].status, "fail");
        assert!(rubber_stamped.overall_score <= 58);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_story_fit_clears_stale_llm_count_and_uses_episode_units() {
        let slides_10: Vec<CardSlide> = (0..10)
            .map(|i| CardSlide {
                index: i,
                layout: if (1..9).contains(&i) {
                    "split_2v".to_string()
                } else {
                    "single".to_string()
                },
                panels: if (1..9).contains(&i) {
                    vec![SlidePanel::default(), SlidePanel::default()]
                } else {
                    Vec::new()
                },
                ..Default::default()
            })
            .collect();
        let fit = normalize_story_fit(
            Some(StoryFitDiagnosis {
                status: "split_parts".to_string(),
                estimated_cuts: 85,
                planned_cuts: 18,
                recommended_parts: 2,
                warning: "사건 밀도가 높아 10장으로는 압축됩니다".to_string(),
                reason: "6개 핵심 사건이 연속되므로 2부(총 24컷 내외)로 나누면 좋습니다.".to_string(),
            }),
            &slides_10,
            10,
            "webtoon_2cut",
        );
        assert_eq!(fit.status, "split_parts");
        assert_eq!(fit.recommended_parts, 5);
        assert!(fit.warning.contains("5화"));
        assert!(fit.reason.contains("5화"));
        assert!(!fit.reason.contains("2부"));
    }

    #[test]
    fn speaker_visual_cue_and_bubble_prompt_attribution_work_across_formats() {
        let sheet = "엄마 [20s woman, brown bob hair with claw clip, mint sweatshirt]; 아이 [toddler boy, yellow bear pajamas]; 세레나 / 대공녀 [silver long hair, burgundy gown]; [2화 신규] 무당 [50s woman, dark hanbok]; Mina, 20s woman, mustard cardigan";
        assert_eq!(
            resolve_speaker_visual_cue("엄마", sheet).as_deref(),
            Some("20s woman, brown bob hair with claw clip, mint sweatshirt")
        );
        assert_eq!(
            resolve_speaker_visual_cue("아이", sheet).as_deref(),
            Some("toddler boy, yellow bear pajamas")
        );
        assert_eq!(
            resolve_speaker_visual_cue("대공녀", sheet).as_deref(),
            Some("silver long hair, burgundy gown")
        );
        assert_eq!(
            resolve_speaker_visual_cue("무당", sheet).as_deref(),
            Some("50s woman, dark hanbok")
        );
        assert_eq!(
            resolve_speaker_visual_cue("mina", sheet).as_deref(),
            Some("20s woman, mustard cardigan")
        );
        assert_eq!(resolve_speaker_visual_cue("나레이션", sheet), None);
        assert_eq!(resolve_speaker_visual_cue("", sheet), None);

        let bubbles = vec![
            SpeechBubble {
                speaker: "나레이션".to_string(),
                kind: "narration".to_string(),
                text: "거실 테이블 앞".to_string(),
                position: "top-left".to_string(),
            },
            SpeechBubble {
                speaker: "엄마".to_string(),
                kind: "speech".to_string(),
                text: "물 줄게 잠깐만!".to_string(),
                position: "top-right".to_string(),
            },
            SpeechBubble {
                speaker: "아이".to_string(),
                kind: "thought".to_string(),
                text: "엄마 커피 마시고 싶다".to_string(),
                position: "bottom-left".to_string(),
            },
        ];
        let formatted = format_bubbles_for_prompt(&bubbles, sheet);
        assert!(formatted.contains("NO pointer tail"));
        assert!(!formatted.contains("speaker: 나레이션"));
        assert!(formatted.contains("speaker: 엄마 [VISUAL IDENTITY: 20s woman, brown bob hair with claw clip, mint sweatshirt]"));
        assert!(formatted.contains("pointer tail MUST point directly to this character's mouth/head"));
        assert!(formatted.contains("thinker: 아이 [VISUAL IDENTITY: toddler boy, yellow bear pajamas]"));
        assert!(formatted.contains("trailing thought-dots MUST point directly to this character's head"));
        assert!(formatted.contains("STRICT SPEAKER-TAIL ATTRIBUTION"));
    }

    #[test]
    fn planner_prompt_enforces_character_mapping_and_preserves_framing_diversity() {
        let mode = builtin_modes().into_iter().find(|m| m.id == "swipe_comic").unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let req = PlanCardNewsRequest {
            topic: "카페 테이블 대화".to_string(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 4,
            layout_mode: "single".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            quality_directives: Vec::new(),
            part_context: None,
        };
        let prompt = build_cardnews_plan_prompt(&req, &mode, &spec);
        assert!(prompt.contains("한국어화자명 [English visual traits"));
        assert!(prompt.contains("구도 다양성 유지 + 공간 앵커 동기화"));
        assert!(prompt.contains("오버더숄더(over-the-shoulder)"));
    }

    #[test]
    fn qc_prompt_and_normalizer_catch_misattributed_bubble_tails() {
        let dir = std::env::temp_dir().join(format!(
            "cardnews_bubble_qc_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let s0 = dir.join("slide_00.png");
        let s1 = dir.join("slide_01.png");
        let sheet = dir.join("contact.png");
        std::fs::write(&s0, b"png0").unwrap();
        std::fs::write(&s1, b"png1").unwrap();
        std::fs::write(&sheet, b"sheet").unwrap();

        let deck = CardNewsDeck {
            id: "d1".to_string(),
            title: "육아 대화".to_string(),
            topic: "육아 대화".to_string(),
            mode_id: "swipe_comic".to_string(),
            spec_id: "ig_4_5".to_string(),
            text_mode: "ai_render".to_string(),
            ref_strategy: "hybrid_chain".to_string(),
            overlay_theme: "comic_strip".to_string(),
            layout_mode: "single".to_string(),
            enrich_story: false,
            business_id: None,
            ref_images: Vec::new(),
            style_bible: StyleBible {
                character_sheet: "엄마 [mint sweatshirt]; 아이 [yellow bear pajamas]".to_string(),
                ..Default::default()
            },
            slides: vec![CardSlide {
                index: 0,
                role: "body".to_string(),
                speech_bubbles: vec![SpeechBubble {
                    speaker: "엄마".to_string(),
                    kind: "speech".to_string(),
                    text: "이건 엄마 거야!".to_string(),
                    position: "top-right".to_string(),
                }],
                ..Default::default()
            }],
            caption: String::new(),
            hashtags: Vec::new(),
            consistency: None,
            story_fit: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_deck_id: None,
            sequel_recap: String::new(),
            confirmed: false,
            uploads: Vec::new(),
            created_at: 100,
            updated_at: 100,
        };

        let qc_prompt = build_consistency_qc_prompt(&deck, &sheet, &[(0, s0)], &[]);
        assert!(qc_prompt.contains("[speech|화자:엄마|top-right] 이건 엄마 거야!"));
        assert!(qc_prompt.contains("WRONG character"));

        let mut rep = ConsistencyReport {
            overall_score: 90,
            style_score: 90,
            continuity_score: 90,
            progression_score: 90,
            readability_score: 90,
            summary: "전반적으로 양호".to_string(),
            contact_sheet_path: None,
            slide_reviews: vec![SlideReview {
                index: 0,
                status: "pass".to_string(),
                issue: "말풍선 꼬리가 엉뚱한 캐릭터를 가리킴".to_string(),
                fix_hint: "엄마 쪽으로 꼬리 수정".to_string(),
            }],
        };
        normalize_consistency_report(&mut rep, &[0], &[]);
        assert_eq!(rep.slide_reviews[0].status, "fail");

        let mut clean_rep = ConsistencyReport {
            overall_score: 92,
            style_score: 92,
            continuity_score: 92,
            progression_score: 92,
            readability_score: 92,
            summary: "이상 없음".to_string(),
            contact_sheet_path: None,
            slide_reviews: vec![SlideReview {
                index: 0,
                status: "pass".to_string(),
                issue: "화자 불일치 없음, 일관적".to_string(),
                fix_hint: String::new(),
            }],
        };
        normalize_consistency_report(&mut clean_rep, &[0], &[]);
        assert_eq!(clean_rep.slide_reviews[0].status, "pass");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn classify_mode_format_separates_builtin_and_custom_modes() {
        assert_eq!(
            classify_mode_format("swipe_comic", "hybrid_chain", "comic_strip", "single"),
            ModeFormat::Comic
        );
        assert_eq!(
            classify_mode_format("info_card", "anchor_lock", "editorial", "single"),
            ModeFormat::EditorialInfo
        );
        assert_eq!(
            classify_mode_format("magazine_photo", "business_anchor", "magazine", "single"),
            ModeFormat::MagazinePhoto
        );
        assert_eq!(
            classify_mode_format("checklist_tips", "anchor_lock", "bold_card", "single"),
            ModeFormat::ChecklistTips
        );
        // Custom modes infer from ref_strategy / overlay_theme, and webtoon_2cut forces Comic
        assert_eq!(
            classify_mode_format("custom_1", "hybrid_chain", "editorial", "single"),
            ModeFormat::Comic
        );
        assert_eq!(
            classify_mode_format("custom_2", "anchor_lock", "comic_strip", "single"),
            ModeFormat::Comic
        );
        assert_eq!(
            classify_mode_format("custom_3", "business_anchor", "editorial", "single"),
            ModeFormat::MagazinePhoto
        );
        assert_eq!(
            classify_mode_format("custom_4", "anchor_lock", "bold_card", "single"),
            ModeFormat::ChecklistTips
        );
        assert_eq!(
            classify_mode_format("custom_5", "anchor_lock", "editorial", "single"),
            ModeFormat::EditorialInfo
        );
        assert_eq!(
            classify_mode_format("info_card", "anchor_lock", "editorial", "webtoon_2cut"),
            ModeFormat::Comic
        );
    }

    #[test]
    fn non_comic_plan_prompts_are_distinct_and_block_instatoon_leakage() {
        let modes = builtin_modes();
        assert!(modes.iter().all(|m| m.default_text_mode == "ai_render"));
        let spec = builtin_specs().into_iter().next().unwrap();

        let make_req = |mode_id: &str| PlanCardNewsRequest {
            topic: "직장인 연말정산 공제 핵심 정리".to_string(),
            mode_id: mode_id.to_string(),
            spec_id: spec.id.clone(),
            slide_count: 6,
            layout_mode: "single".to_string(),
            enrich_story: true,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            quality_directives: Vec::new(),
            part_context: None,
        };

        for (mode_id, expected_marker) in [
            ("info_card", "모던 에디토리얼 그래픽 디자인"),
            ("magazine_photo", "35mm 필름·DSLR 에디토리얼 라이프스타일 사진"),
            ("checklist_tips", "하이콘트라스트 스튜디오 플랫레이"),
        ] {
            let mode = modes.iter().find(|m| m.id == mode_id).unwrap();
            let req = make_req(mode_id);
            // Even if legacy "overlay" is passed, planner always emits native AI typography without overlay dimming
            let prompt = build_cardnews_plan_prompt(&req, mode, &spec);
            assert!(prompt.contains("[비만화 모드 화풍·구성 절대 규칙]"));
            assert!(prompt.contains(expected_marker));
            assert!(prompt.contains("AI 이미지 내 디자인 타이포그래피 직접 렌더링"));
            assert!(!prompt.contains("앱 고해상도 한글 오버레이 합성"));
            assert!(!prompt.contains("엄마"));
            assert!(!prompt.contains("화자-외형 매핑"));
            assert!(!prompt.contains("살목지"));
            assert!(!prompt.contains("웹툰 2컷 분할"));
            assert!(!prompt.contains("구름 속마음"));
        }

        // Swipe comic retains full comic/instatoon instructions
        let comic_mode = modes.iter().find(|m| m.id == "swipe_comic").unwrap();
        let comic_prompt = build_cardnews_plan_prompt(&make_req("swipe_comic"), comic_mode, &spec);
        assert!(comic_prompt.contains("화자-외형 매핑 필수 규칙"));
        assert!(comic_prompt.contains("인스타툰 총괄 디렉터"));
    }

    #[test]
    fn non_comic_slide_and_qc_prompts_enforce_format_locks_and_editorial_typography() {
        let bible = StyleBible {
            art_style: "authentic 35mm editorial lifestyle photography".to_string(),
            color_palette: "warm linen, oak wood, charcoal".to_string(),
            lighting_mood: "soft morning daylight".to_string(),
            character_sheet: "consistent ceramic cup and natural wood surfaces".to_string(),
            composition_rule: "clean breathing space".to_string(),
            negative_rules: "comic panels, speech bubbles".to_string(),
        };
        let spec = builtin_specs().into_iter().next().unwrap();
        let slide = CardSlide {
            index: 1,
            role: "body".to_string(),
            headline: "아침 빛이 머무는 바 테이블".to_string(),
            body_text: "원두의 산미와 부드러운 우유 거품의 조화".to_string(),
            camera_shot: "45-degree macro close-up on pour-over dripper".to_string(),
            scene_action: "steam rising from glass carafe on oak counter".to_string(),
            visual_prompt: "Close-up of glass pour-over carafe on oak table".to_string(),
            ..Default::default()
        };

        let mag_prompt = build_consistent_slide_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Series Anchor"],
            None,
            ModeFormat::MagazinePhoto,
            None,
        );
        assert!(mag_prompt.contains("[FORMAT & ART DIRECTION LOCK — AUTHENTIC EDITORIAL PHOTOGRAPHY ONLY]"));
        assert!(mag_prompt.contains("STRICTLY FORBIDDEN: comic panels"));
        assert!(mag_prompt.contains("Visual Motif & Design System"));
        assert!(mag_prompt.contains("[MAGAZINE EDITORIAL TYPOGRAPHY — NO COMIC BUBBLES, NO BOTTOM DIMMING BAR]"));
        assert!(!mag_prompt.contains("STRICT ZERO-TEXT RULE"));
        assert!(!mag_prompt.contains("character face/outfit identity"));

        let info_prompt = build_consistent_slide_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Series Anchor"],
            None,
            ModeFormat::EditorialInfo,
            None,
        );
        assert!(info_prompt.contains("[EDITORIAL CARD NEWS TYPOGRAPHY — NO COMIC BUBBLES, NO BOTTOM DIMMING BAR]"));
        assert!(info_prompt.contains("아침 빛이 머무는 바 테이블"));
        assert!(!info_prompt.contains("[COMIC DIALOGUE, BUBBLES & SFX"));

        let edit_prompt = build_targeted_edit_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Current slide"],
            "조명을 더 따뜻하게 보정해줘",
            ModeFormat::ChecklistTips,
            None,
        );
        assert!(edit_prompt.contains("[FORMAT & ART DIRECTION LOCK — HIGH-CONTRAST PRACTICAL GUIDE / FLAT-LAY ONLY]"));
        assert!(edit_prompt.contains("[CHECKLIST GUIDE TYPOGRAPHY — PRESERVE UNLESS EDITED]"));
        assert!(!edit_prompt.contains("STRICT ZERO-TEXT RULE"));
        assert!(!edit_prompt.contains("[COMIC DIALOGUE, BUBBLES & SFX"));

        let dir = temp_dir("bp_cn_noncomic_qc_test");
        std::fs::create_dir_all(&dir).unwrap();
        let s0 = dir.join("s0.jpg");
        let s1 = dir.join("s1.jpg");
        let sheet = dir.join("sheet.jpg");
        std::fs::write(&s0, b"0").unwrap();
        std::fs::write(&s1, b"1").unwrap();
        let deck = CardNewsDeck {
            id: "noncomic_qc".to_string(),
            title: "테스트".to_string(),
            topic: "체크리스트".to_string(),
            mode_id: "checklist_tips".to_string(),
            spec_id: "ig_4_5".to_string(),
            text_mode: "overlay".to_string(),
            ref_strategy: "anchor_lock".to_string(),
            overlay_theme: "bold_card".to_string(),
            layout_mode: "single".to_string(),
            enrich_story: true,
            business_id: None,
            ref_images: Vec::new(),
            style_bible: bible,
            slides: vec![
                CardSlide { index: 0, role: "cover".to_string(), ..Default::default() },
                slide,
            ],
            caption: String::new(),
            hashtags: Vec::new(),
            consistency: None,
            story_fit: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_deck_id: None,
            sequel_recap: String::new(),
            confirmed: false,
            uploads: Vec::new(),
            created_at: 100,
            updated_at: 100,
        };
        let qc_prompt = build_consistency_qc_prompt(&deck, &sheet, &[(0, s0), (1, s1)], &[]);
        assert!(qc_prompt.contains("NON-COMIC MODE"));
        assert!(qc_prompt.contains("does NOT require a recurring character"));
        assert!(qc_prompt.contains("drifts into cartoon/webtoon/comic line art"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_mode_style_prompt_persists_and_drives_plan_slide_and_edit_prompts() {
        // 1. Legacy JSON without `style_prompt` deserializes cleanly
        let legacy_mode_json = r#"{
            "id": "legacy_custom",
            "name": "기존 커스텀 모드",
            "description": "구버전",
            "builtin": false,
            "system_rules": "구버전 규칙"
        }"#;
        let legacy_mode: CardNewsMode = serde_json::from_str(legacy_mode_json).unwrap();
        assert_eq!(legacy_mode.style_prompt, "");

        // 2. save_cardnews_config_to / load_cardnews_config_from persists custom & builtin override style_prompt
        let dir = temp_dir("bp_cn_style_prompt_test");
        std::fs::create_dir_all(&dir).unwrap();
        let cfg_file = dir.join("cfg.json");

        let watercolor_style = "warm hand-painted watercolor illustration on cotton paper, soft pastel palette, delicate ink lines";
        let custom_mode = CardNewsMode {
            id: "cm_watercolor".to_string(),
            name: "수채화 에세이 카드".to_string(),
            description: "따뜻한 수채화 감성".to_string(),
            builtin: false,
            style_prompt: format!("  {}  ", watercolor_style),
            system_rules: "각 장마다 서정적인 소품과 계절감을 담아 구성".to_string(),
            ref_strategy: "anchor_lock".to_string(),
            default_text_mode: "overlay".to_string(),
            default_slides: 5,
            default_spec_id: "ig_4_5".to_string(),
            overlay_theme: "editorial".to_string(),
        };
        let mut override_info = builtin_modes().into_iter().find(|m| m.id == "info_card").unwrap();
        override_info.style_prompt = "isometric matte 3D clay render, clean cream studio".to_string();

        let saved = save_cardnews_config_to(
            &cfg_file,
            CardNewsConfig {
                custom_modes: vec![custom_mode, override_info],
                custom_specs: vec![],
                hidden_builtin_modes: vec![],
            },
        )
        .unwrap();
        let loaded = load_cardnews_config_from(&cfg_file).unwrap();
        let loaded_custom = loaded.modes.iter().find(|m| m.id == "cm_watercolor").unwrap();
        assert_eq!(loaded_custom.style_prompt, watercolor_style);
        let loaded_info = loaded.modes.iter().find(|m| m.id == "info_card").unwrap();
        assert_eq!(loaded_info.style_prompt, "isometric matte 3D clay render, clean cream studio");
        assert!(saved.has_builtin_overrides);

        // 3. build_mode_draft_prompt advertises style_prompt
        let draft_prompt = build_mode_draft_prompt("따뜻한 수채화 감성 에세이 카드뉴스", &builtin_specs());
        assert!(draft_prompt.contains("\"style_prompt\""));

        // 4. build_cardnews_plan_prompt injects mode.style_prompt for both non-comic and comic modes
        let spec = builtin_specs().into_iter().next().unwrap();
        let non_comic_req = PlanCardNewsRequest {
            topic: "가을에 읽기 좋은 책 4권".to_string(),
            mode_id: loaded_custom.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 5,
            layout_mode: "single".to_string(),
            enrich_story: true,
            text_mode: Some("overlay".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            quality_directives: Vec::new(),
            part_context: None,
        };
        let non_comic_plan_prompt = build_cardnews_plan_prompt(&non_comic_req, loaded_custom, &spec);
        assert!(non_comic_plan_prompt.contains("지정 화풍 프롬프트"));
        assert!(non_comic_plan_prompt.contains(watercolor_style));

        let mut comic_custom = loaded_custom.clone();
        comic_custom.ref_strategy = "hybrid_chain".to_string();
        comic_custom.overlay_theme = "comic_strip".to_string();
        let comic_plan_prompt = build_cardnews_plan_prompt(&non_comic_req, &comic_custom, &spec);
        assert!(comic_plan_prompt.contains("지정 화풍 프롬프트"));
        assert!(comic_plan_prompt.contains(watercolor_style));

        // 5. build_consistent_slide_prompt & build_targeted_edit_prompt inject custom art style cleanly
        let bible = StyleBible::default();
        let slide = CardSlide {
            index: 1,
            role: "body".to_string(),
            headline: "가을 창가 독서".to_string(),
            visual_prompt: "Open hardcover book beside warm tea mug on windowsill".to_string(),
            ..Default::default()
        };
        let slide_prompt = build_consistent_slide_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Series Anchor"],
            None,
            ModeFormat::EditorialInfo,
            Some(watercolor_style),
        );
        assert!(slide_prompt.contains("[FORMAT & ART DIRECTION LOCK — CUSTOM MODE ART STYLE]"));
        assert!(slide_prompt.contains(watercolor_style));
        assert!(slide_prompt.contains("STRICTLY FORBIDDEN: comic panels, comic gutters, speech bubbles"));
        assert!(!slide_prompt.contains("modern Korean editorial card-news design"));

        let edit_prompt = build_targeted_edit_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Current slide"],
            "찻잔 옆에 단풍잎을 추가해줘",
            ModeFormat::EditorialInfo,
            Some(watercolor_style),
        );
        assert!(edit_prompt.contains("[FORMAT & ART DIRECTION LOCK — CUSTOM MODE ART STYLE]"));
        assert!(edit_prompt.contains(watercolor_style));

        let comic_slide_prompt = build_consistent_slide_prompt(
            &bible,
            &slide,
            5,
            &spec,
            &["Series Anchor"],
            None,
            ModeFormat::Comic,
            Some(watercolor_style),
        );
        assert!(comic_slide_prompt.contains("[MODE ART STYLE DIRECTIVE — MUST FOLLOW STRICTLY]"));
        assert!(comic_slide_prompt.contains(watercolor_style));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cardnews_plan_and_split_prompts_inject_quality_directives() {
        let mode = builtin_modes().into_iter().next().unwrap();
        let spec = builtin_specs().into_iter().next().unwrap();
        let req = PlanCardNewsRequest {
            topic: "신규 오픈 브런치 이벤트".to_string(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slide_count: 4,
            layout_mode: "single".to_string(),
            enrich_story: false,
            text_mode: Some("ai_render".to_string()),
            model: None,
            business_context: None,
            deck_ref_images: Vec::new(),
            extra_instructions: None,
            part_context: None,
            quality_directives: vec!["[문의전환·CTA] 마지막 슬라이드에 예약 링크 안내를 넣으세요.".to_string()],
        };
        let plan_prompt = build_cardnews_plan_prompt(&req, &mode, &spec);
        assert!(plan_prompt.contains("[이전 SNS 게시물 품질 분석 기반 자동 개선 지침 — 반드시 반영]"));
        assert!(plan_prompt.contains("예약 링크 안내를 넣으세요."));

        let split_req = SplitSeriesRequest {
            topic: "브랜드 스토리".to_string(),
            mode_id: mode.id.clone(),
            spec_id: spec.id.clone(),
            slides_per_part: 4,
            quality_directives: vec!["[제목·썸네일] 첫 장에 호기심을 끄는 질문을 배치하세요.".to_string()],
            ..Default::default()
        };
        let split_prompt = build_series_split_prompt(&split_req, &mode, &spec);
        assert!(split_prompt.contains("첫 장에 호기심을 끄는 질문을 배치하세요."));
    }
}

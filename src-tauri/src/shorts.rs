use crate::env_check;
use crate::gemini::{
    classify_cli_failure, extract_json_object, run_ai_prompt, strip_code_fences, BusinessContext,
};
use crate::image_fetch::encode_base64;
use crate::image_gen::{
    self, upload_kie_reference_audio, upload_kie_reference_image, ImagePromptInput, ImageSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const KIE_BASE_URL: &str = "https://api.kie.ai";
const KIE_USD_PER_CREDIT: f64 = 0.005;
const MAX_VIDEO_DOWNLOAD_BYTES: usize = 150 * 1024 * 1024;
const MAX_PREVIEW_VIDEO_BYTES: usize = 80 * 1024 * 1024;
pub const DEFAULT_SHORTS_MODEL: &str = "bytedance/seedance-2-fast";
pub const DEFAULT_VIDEO_RESOLUTION: &str = "720p";
pub const SEED_AUDIO_1_5_MODEL: &str = "bytedance/seed-audio-1-5-text-to-audio";

const VIDEO_RESOLUTION_RANK: &[&str] = &["480p", "720p", "1080p", "1440p", "2k", "4k"];

fn default_video_resolution() -> String {
    DEFAULT_VIDEO_RESOLUTION.to_string()
}

pub fn kie_model_resolutions(raw_model: &str) -> (&'static str, &'static [&'static str]) {
    let m = normalize_kie_video_model_alias(raw_model).to_ascii_lowercase();
    match m.as_str() {
        "bytedance/seedance-2-fast"
        | "bytedance/seedance-2-mini"
        | "bytedance/seedance-2-5-flash" => ("720p", &["480p", "720p"]),
        "bytedance/seedance-2" | "bytedance/seedance-2-5" => {
            ("720p", &["480p", "720p", "1080p", "4k"])
        }
        "bytedance/seedance-2-6-flash" | "wan/2-7-r2v" => ("720p", &["720p", "1080p"]),
        "bytedance/seedance-2-6" | "kling-4.0/reference-to-video" => {
            ("720p", &["720p", "1080p", "4k"])
        }
        "muse/video-2-0" => ("720p", &["720p"]),
        "happywan/video" => ("720p", &["480p", "720p", "1080p"]),
        "happywan/video-prime" => ("720p", &["480p", "720p", "1080p", "4k"]),
        s if s.starts_with("pixverse-v7/") => ("720p", &["480p", "720p", "1080p", "2k"]),
        s if s.starts_with("ltx/2-5-fast-") => ("720p", &["720p", "1080p", "1440p"]),
        _ => ("720p", VIDEO_RESOLUTION_RANK),
    }
}

pub fn normalize_video_resolution(raw: &str, raw_model: &str) -> String {
    let (default_res, supported) = kie_model_resolutions(raw_model);
    if supported.is_empty() {
        return default_res.to_string();
    }
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return default_res.to_string();
    }
    if supported.contains(&lower.as_str()) {
        return lower;
    }
    if let Some(target_rank) = VIDEO_RESOLUTION_RANK.iter().position(|&r| r == lower) {
        if let Some(&nearest) = supported.iter().min_by_key(|&&cand| {
            VIDEO_RESOLUTION_RANK
                .iter()
                .position(|&r| r == cand)
                .map(|r| r.abs_diff(target_rank))
                .unwrap_or(usize::MAX)
        }) {
            return nearest.to_string();
        }
    }
    default_res.to_string()
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn default_aspect_ratio() -> String {
    "9:16".to_string()
}

fn default_shorts_model() -> String {
    DEFAULT_SHORTS_MODEL.to_string()
}

fn default_duration_sec() -> u32 {
    8
}

fn default_true() -> bool {
    true
}

fn default_scene_status() -> String {
    "planned".to_string()
}

fn default_scene_role() -> String {
    "hook".to_string()
}

fn default_scene_transition() -> String {
    "cut".to_string()
}

pub fn normalize_scene_transition(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("continuous") {
        "continuous".to_string()
    } else {
        "cut".to_string()
    }
}

fn default_audio_mode() -> String {
    "auto".to_string()
}

pub fn normalize_audio_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "narration" => "narration".to_string(),
        "dialogue" => "dialogue".to_string(),
        "sfx_only" | "sfx" | "ambience" | "no_voice" => "sfx_only".to_string(),
        "silent" | "mute" | "muted" | "none" => "silent".to_string(),
        _ => "auto".to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShortsVideoModelInfo {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group: String,
    pub description: String,
    pub provider: String,
    pub supports_img2vid: bool,
    pub supports_audio: bool,
    pub default_duration: u32,
    pub durations: Vec<u32>,
    pub aspect_ratios: Vec<String>,
    #[serde(default = "default_video_resolution")]
    pub default_resolution: String,
    #[serde(default)]
    pub resolutions: Vec<String>,
    #[serde(default)]
    pub credits_per_second_by_resolution: HashMap<String, f64>,
    #[serde(default)]
    pub billing_mode: String,
    #[serde(default)]
    pub credits_per_second: Option<f64>,
    #[serde(default)]
    pub credits_per_second_muted: Option<f64>,
    #[serde(default)]
    pub credits_per_video: Option<f64>,
    pub approx_credits: Option<f64>,
    pub approx_price_usd: Option<f64>,
    pub price_display: String,
}

fn default_remotion_preset() -> String {
    "modern_pill".to_string()
}
fn default_remotion_in_effect() -> String {
    "spring_pop".to_string()
}
fn default_remotion_out_effect() -> String {
    "fade".to_string()
}
fn default_remotion_line_mode() -> String {
    "sequential".to_string()
}
fn default_remotion_position() -> String {
    "lower".to_string()
}
fn default_remotion_offset_y() -> u32 {
    76
}
fn default_remotion_align() -> String {
    "center".to_string()
}
fn default_remotion_font_size() -> u32 {
    54
}
fn default_remotion_text_color() -> String {
    "#FFFFFF".to_string()
}
fn default_remotion_accent_color() -> String {
    "#FFD43B".to_string()
}
fn default_remotion_bg_opacity() -> f64 {
    0.58
}
fn default_subtitle_start_sec() -> f64 {
    0.2
}
fn default_hook_style() -> String {
    "pill".to_string()
}
fn default_hook_font_size() -> u32 {
    36
}
fn default_hook_text_color() -> String {
    "#11131A".to_string()
}
fn default_hook_bg_color() -> String {
    "#FFD43B".to_string()
}
fn default_hook_offset_y() -> u32 {
    8
}
fn default_one_f64() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ShortsSubtitleCue {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub start_sec: f64,
    #[serde(default)]
    pub end_sec: f64,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RemotionEditorConfig {
    #[serde(default = "default_remotion_preset")]
    pub preset: String,
    #[serde(default = "default_remotion_in_effect")]
    pub in_effect: String,
    #[serde(default = "default_remotion_out_effect")]
    pub out_effect: String,
    #[serde(default = "default_remotion_line_mode")]
    pub line_mode: String,
    #[serde(default = "default_remotion_position")]
    pub position: String,
    #[serde(default = "default_remotion_offset_y")]
    pub offset_y: u32,
    #[serde(default = "default_remotion_align")]
    pub align: String,
    #[serde(default = "default_remotion_font_size")]
    pub font_size: u32,
    #[serde(default = "default_remotion_text_color")]
    pub text_color: String,
    #[serde(default = "default_remotion_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_remotion_bg_opacity")]
    pub bg_opacity: f64,
    #[serde(default = "default_true")]
    pub show_shadow: bool,
    #[serde(default = "default_true")]
    pub show_hook_badge: bool,
    #[serde(default)]
    pub hook_text: String,
    #[serde(default = "default_hook_style")]
    pub hook_style: String,
    #[serde(default = "default_hook_font_size")]
    pub hook_font_size: u32,
    #[serde(default = "default_hook_text_color")]
    pub hook_text_color: String,
    #[serde(default = "default_hook_bg_color")]
    pub hook_bg_color: String,
    #[serde(default = "default_hook_offset_y")]
    pub hook_offset_y: u32,
    #[serde(default)]
    pub hook_start_sec: f64,
    #[serde(default)]
    pub hook_end_sec: f64,
    #[serde(default)]
    pub hook_all_scenes: bool,
    #[serde(default = "default_true")]
    pub show_progress_bar: bool,
    #[serde(default = "default_true")]
    pub show_bottom_gradient: bool,
    #[serde(default = "default_true")]
    pub video_fade_in: bool,
    #[serde(default = "default_true")]
    pub video_fade_out: bool,
    #[serde(default)]
    pub video_zoom: bool,
    #[serde(default = "default_one_f64")]
    pub video_scale: f64,
    #[serde(default)]
    pub video_pos_x: f64,
    #[serde(default)]
    pub video_pos_y: f64,
    #[serde(default = "default_one_f64")]
    pub color_brightness: f64,
    #[serde(default = "default_one_f64")]
    pub color_contrast: f64,
    #[serde(default = "default_one_f64")]
    pub color_saturate: f64,
    #[serde(default = "default_one_f64")]
    pub audio_volume: f64,
    #[serde(default)]
    pub audio_muted: bool,
    #[serde(default = "default_subtitle_start_sec")]
    pub subtitle_start_sec: f64,
    #[serde(default)]
    pub subtitle_end_sec: f64,
}

impl Default for RemotionEditorConfig {
    fn default() -> Self {
        Self {
            preset: default_remotion_preset(),
            in_effect: default_remotion_in_effect(),
            out_effect: default_remotion_out_effect(),
            line_mode: default_remotion_line_mode(),
            position: default_remotion_position(),
            offset_y: default_remotion_offset_y(),
            align: default_remotion_align(),
            font_size: default_remotion_font_size(),
            text_color: default_remotion_text_color(),
            accent_color: default_remotion_accent_color(),
            bg_opacity: default_remotion_bg_opacity(),
            show_shadow: true,
            show_hook_badge: true,
            hook_text: String::new(),
            hook_style: default_hook_style(),
            hook_font_size: default_hook_font_size(),
            hook_text_color: default_hook_text_color(),
            hook_bg_color: default_hook_bg_color(),
            hook_offset_y: default_hook_offset_y(),
            hook_start_sec: 0.0,
            hook_end_sec: 0.0,
            hook_all_scenes: false,
            show_progress_bar: true,
            show_bottom_gradient: true,
            video_fade_in: true,
            video_fade_out: true,
            video_zoom: false,
            video_scale: 1.0,
            video_pos_x: 0.0,
            video_pos_y: 0.0,
            color_brightness: 1.0,
            color_contrast: 1.0,
            color_saturate: 1.0,
            audio_volume: 1.0,
            audio_muted: false,
            subtitle_start_sec: default_subtitle_start_sec(),
            subtitle_end_sec: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ShortsScene {
    #[serde(default)]
    pub index: usize,
    #[serde(default = "default_scene_role")]
    pub role: String,
    #[serde(default = "default_duration_sec")]
    pub duration_sec: u32,
    #[serde(default)]
    pub narration: String,
    #[serde(default = "default_audio_mode")]
    pub audio_mode: String,
    #[serde(default)]
    pub audio_prompt: String,
    #[serde(default)]
    pub on_screen_text: String,
    #[serde(default)]
    pub camera_motion: String,
    #[serde(default)]
    pub visual_prompt: String,
    #[serde(default)]
    pub ref_image_path: Option<String>,
    #[serde(default)]
    pub image_guidance: String,
    #[serde(default)]
    pub first_frame_prompt: String,
    #[serde(default)]
    pub storyboard_beats: Vec<String>,
    #[serde(default)]
    pub storyboard_sheet_path: Option<String>,
    #[serde(default = "default_scene_transition")]
    pub transition_from_prev: String,
    #[serde(default)]
    pub characters: Vec<String>,
    #[serde(default)]
    pub backgrounds: Vec<String>,
    #[serde(default)]
    pub character_state: String,
    #[serde(default)]
    pub audio_path: Option<String>,
    #[serde(default)]
    pub audio_url: Option<String>,
    #[serde(default)]
    pub raw_video_path: Option<String>,
    #[serde(default)]
    pub video_path: Option<String>,
    #[serde(default)]
    pub video_url: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub task_id: Option<String>,
    #[serde(default = "default_scene_status")]
    pub status: String,
    #[serde(default)]
    pub error_message: Option<String>,
    #[serde(default)]
    pub trim_start_sec: f64,
    #[serde(default)]
    pub trim_end_sec: f64,
    #[serde(default)]
    pub subtitle_cues: Vec<ShortsSubtitleCue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortsUploadRecord {
    pub platform: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub video_url: Option<String>,
    pub uploaded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortsVisualAnchor {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ShortsVisualBibleItem {
    pub name: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub keep_head_in_turnaround: bool,
    #[serde(default)]
    pub source_ref_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortsVoiceRef {
    pub speaker: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub audio_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShortsProject {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default = "default_video_format")]
    pub video_format: String,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_shorts_model")]
    pub model: String,
    #[serde(default = "default_video_resolution")]
    pub resolution: String,
    #[serde(default = "default_duration_sec")]
    pub duration_sec: u32,
    #[serde(default = "default_true")]
    pub with_audio: bool,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default)]
    pub hook_line: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: Vec<String>,
    #[serde(default)]
    pub style_direction: String,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub series_title: Option<String>,
    #[serde(default = "default_one")]
    pub part_number: usize,
    #[serde(default = "default_one")]
    pub total_parts: usize,
    #[serde(default)]
    pub parent_project_id: Option<String>,
    #[serde(default)]
    pub sequel_recap: String,
    #[serde(default)]
    pub visual_anchors: Vec<ShortsVisualAnchor>,
    #[serde(default)]
    pub character_bibles: Vec<ShortsVisualBibleItem>,
    #[serde(default)]
    pub background_bibles: Vec<ShortsVisualBibleItem>,
    #[serde(default)]
    pub voice_refs: Vec<ShortsVoiceRef>,
    #[serde(default)]
    pub scenes: Vec<ShortsScene>,
    #[serde(default)]
    pub remotion_config: Option<RemotionEditorConfig>,
    #[serde(default)]
    pub rendered_video_path: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub uploads: Vec<ShortsUploadRecord>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanShortsRequest {
    pub topic: String,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default = "default_video_format")]
    pub video_format: String,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_shorts_model")]
    pub model: String,
    #[serde(default = "default_video_resolution")]
    pub resolution: String,
    #[serde(default = "default_duration_sec")]
    pub duration_sec: u32,
    #[serde(default = "default_one")]
    pub scene_count: usize,
    #[serde(default = "default_true")]
    pub with_audio: bool,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub quality_directives: Vec<String>,
    #[serde(default)]
    pub ref_image_path: Option<String>,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default = "default_true")]
    pub generate_first_frames: bool,
    #[serde(default)]
    pub text_model: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub series_id: Option<String>,
    #[serde(default)]
    pub series_title: Option<String>,
    #[serde(default)]
    pub part_number: Option<usize>,
    #[serde(default)]
    pub total_parts: Option<usize>,
    #[serde(default)]
    pub parent_project_id: Option<String>,
    #[serde(default)]
    pub sequel_recap: Option<String>,
    #[serde(default)]
    pub inherited_style_direction: Option<String>,
    #[serde(default)]
    pub visual_anchors: Vec<ShortsVisualAnchor>,
    #[serde(default)]
    pub character_bibles: Vec<ShortsVisualBibleItem>,
    #[serde(default)]
    pub background_bibles: Vec<ShortsVisualBibleItem>,
    #[serde(default)]
    pub voice_refs: Vec<ShortsVoiceRef>,
}

impl Default for PlanShortsRequest {
    fn default() -> Self {
        Self {
            topic: String::new(),
            instructions: None,
            video_format: default_video_format(),
            aspect_ratio: default_aspect_ratio(),
            model: default_shorts_model(),
            resolution: default_video_resolution(),
            duration_sec: default_duration_sec(),
            scene_count: 1,
            with_audio: true,
            business_id: None,
            business_context: None,
            quality_directives: Vec::new(),
            ref_image_path: None,
            image_provider: None,
            image_model: None,
            generate_first_frames: false,
            text_model: None,
            project_id: None,
            series_id: None,
            series_title: None,
            part_number: None,
            total_parts: None,
            parent_project_id: None,
            sequel_recap: None,
            inherited_style_direction: None,
            visual_anchors: Vec::new(),
            character_bibles: Vec::new(),
            background_bibles: Vec::new(),
            voice_refs: Vec::new(),
        }
    }
}

fn default_one() -> usize {
    1
}

pub fn default_video_format() -> String {
    "short".to_string()
}

pub fn normalize_video_format(raw: &str, scene_count: usize) -> String {
    if raw.trim().eq_ignore_ascii_case("long") || scene_count >= 5 {
        "long".to_string()
    } else {
        "short".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortsExportResult {
    pub export_dir: String,
    pub files: Vec<String>,
    pub video_count: usize,
}

fn format_usd(usd: f64) -> String {
    if usd.abs() < 0.01 && usd != 0.0 {
        format!("${:.4}", usd)
    } else if (usd * 100.0).fract().abs() > 0.005 {
        format!("${:.3}", usd)
    } else {
        format!("${:.2}", usd)
    }
}

fn format_credits(credits: f64) -> String {
    if credits.fract().abs() > 0.005 {
        format!("{:.1}", credits)
    } else {
        format!("{:.0}", credits)
    }
}

/// Curated Kie.ai video models verified against `https://docs.kie.ai` to support
/// **both** image reference AND audio reference URL inputs.
pub fn kie_video_models() -> Vec<ShortsVideoModelInfo> {
    let specs: &[(
        &str,
        &str,
        &str,
        &str,
        bool,
        bool,
        u32,
        &[u32],
        &[&str],
        &str,
        &[(&str, f64)],
    )] = &[
        // Seedance Series (ByteDance — reference_image_urls + reference_audio_urls)
        (
            "bytedance/seedance-2-fast",
            "Seedance 2.0 Fast (추천 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "첫 프레임 이미지 + Seed Audio 1.5 음성 레퍼런스를 함께 반영하는 고속 숏폼 모델",
            true,
            true,
            5,
            &[4, 5, 8, 10, 12, 15],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 11.7), ("720p", 24.8)],
        ),
        (
            "bytedance/seedance-2-mini",
            "Seedance 2.0 Mini (가성비 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "저비용·고속 이미지+음성 레퍼런스 지원 Seedance 2.0 경량 모델",
            true,
            true,
            5,
            &[4, 5, 8, 10, 12, 15],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 3.8), ("720p", 8.2)],
        ),
        (
            "bytedance/seedance-2",
            "Seedance 2.0 (안정형 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "인물·제품 일관성과 음성 싱크가 뛰어난 Seedance 2.0 기본 모델",
            true,
            true,
            5,
            &[4, 5, 8, 10, 12, 15],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 19.0), ("720p", 41.0), ("1080p", 102.0), ("4k", 208.0)],
        ),
        (
            "bytedance/seedance-2-5-flash",
            "Seedance 2.5 Flash (고속 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "Seedance 2.5 고속 렌더링 · 이미지+음성 멀티모달 참조",
            true,
            true,
            5,
            &[4, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 18.5), ("720p", 41.0)],
        ),
        (
            "bytedance/seedance-2-5",
            "Seedance 2.5 (고품질 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "Seedance 2.5 고화질 · 이미지+음성 멀티모달 참조",
            true,
            true,
            5,
            &[4, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 28.0), ("720p", 63.0), ("1080p", 158.0), ("4k", 251.0)],
        ),
        (
            "bytedance/seedance-2-6-flash",
            "Seedance 2.6 Flash (고속 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "최신 ByteDance Seedance 2.6 고속 경량 모델 · 720p/1080p 이미지+음성 멀티모달 참조",
            true,
            true,
            5,
            &[4, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 27.5), ("1080p", 56.5)],
        ),
        (
            "bytedance/seedance-2-6",
            "Seedance 2.6 (최신 플래그십 · 이미지+음성 참조)",
            "Seedance 시리즈",
            "최신 ByteDance Seedance 2.6 · 최대 이미지/음성 멀티모달 참조",
            true,
            true,
            5,
            &[4, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 66.5), ("1080p", 167.5), ("4k", 267.0)],
        ),
        // Multimodal Reference Models (Image + Audio Reference verified on docs.kie.ai)
        (
            "muse/video-2-0",
            "Muse Video 2.0 (Meta · 이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "Meta Muse Video 2.0 · @Image1 + @Audio1 레퍼런스 동시 반영",
            true,
            true,
            5,
            &[4, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 6.0)],
        ),
        (
            "happywan/video",
            "HappyWan Video (이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "Image1 + Audio1 멀티 레퍼런스 지원 HappyWan 비디오",
            true,
            true,
            5,
            &[5, 8, 10, 15, 20, 30, 45],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 10.0), ("720p", 20.0), ("1080p", 40.0)],
        ),
        (
            "happywan/video-prime",
            "HappyWan Video Prime (고화질 · 이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "고해상도 HappyWan Prime · Image1 + Audio1 동시 참조",
            true,
            true,
            5,
            &[5, 8, 10, 15, 20, 30, 45],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 13.6), ("720p", 28.0), ("1080p", 56.0), ("4k", 102.0)],
        ),
        (
            "pixverse-v7/reference-to-video",
            "PixVerse V7 Reference (이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "@scene + @voice 네임드 레퍼런스를 지원하는 PixVerse V7 R2V",
            true,
            true,
            5,
            &[3, 5, 8, 10, 15, 20, 30, 45, 60],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("480p", 7.2), ("720p", 14.2), ("1080p", 28.4), ("2k", 53.4)],
        ),
        (
            "kling-4.0/reference-to-video",
            "Kling 4.0 Reference (이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "@image_1 + @Narrator 보이스 레퍼런스를 지원하는 Kling 4.0 R2V",
            true,
            true,
            5,
            &[3, 5, 8, 10, 15, 20, 25, 30],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 28.5), ("1080p", 42.5), ("4k", 99.0)],
        ),
        (
            "wan/2-7-r2v",
            "Alibaba Wan 2.7 R2V (이미지+음성 참조)",
            "멀티모달 레퍼런스",
            "first_frame / reference_image + reference_voice 동시 지원",
            true,
            true,
            5,
            &[2, 3, 5, 8, 10],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 16.0), ("1080p", 24.0)],
        ),
        (
            "ltx/2-5-fast-audio-to-video",
            "LTX 2.5 Fast Audio-to-Video (음성 동기화 · 이미지 참조)",
            "멀티모달 레퍼런스",
            "입력 음성에 맞춰 입 모양·동작을 동기화하고 첫 프레임 이미지를 반영",
            true,
            true,
            6,
            &[6, 8, 10, 12, 14, 16, 18, 20],
            &["9:16", "16:9", "1:1"],
            "720p",
            &[("720p", 10.8), ("1080p", 15.6), ("1440p", 22.8)],
        ),
    ];

    specs
        .iter()
        .map(
            |(
                id,
                name,
                group,
                desc,
                supports_img2vid,
                supports_audio,
                default_duration,
                durations,
                ratios,
                default_res,
                res_rates,
            )| {
                let billing_mode = "per_second";
                let primary_rate = res_rates
                    .iter()
                    .find(|(r, _)| *r == *default_res)
                    .map(|(_, rate)| *rate)
                    .or_else(|| res_rates.first().map(|(_, rate)| *rate))
                    .unwrap_or(0.0);
                let total = primary_rate * (*default_duration as f64);
                let usd = total * KIE_USD_PER_CREDIT;
                let price_display = format!(
                    "약 {} credits (~{}) · {}초 (초당 {}cr)",
                    format_credits(total),
                    format_usd(usd),
                    default_duration,
                    format_credits(primary_rate)
                );
                let resolutions: Vec<String> = res_rates.iter().map(|(r, _)| (*r).to_string()).collect();
                let credits_per_second_by_resolution: HashMap<String, f64> = res_rates
                    .iter()
                    .map(|(r, rate)| ((*r).to_string(), *rate))
                    .collect();

                ShortsVideoModelInfo {
                    id: (*id).to_string(),
                    name: (*name).to_string(),
                    group: (*group).to_string(),
                    description: (*desc).to_string(),
                    provider: "kie".to_string(),
                    supports_img2vid: *supports_img2vid,
                    supports_audio: *supports_audio,
                    default_duration: *default_duration,
                    durations: durations.to_vec(),
                    aspect_ratios: ratios.iter().map(|s| (*s).to_string()).collect(),
                    default_resolution: (*default_res).to_string(),
                    resolutions,
                    credits_per_second_by_resolution,
                    billing_mode: billing_mode.to_string(),
                    credits_per_second: Some(primary_rate),
                    credits_per_second_muted: None,
                    credits_per_video: None,
                    approx_credits: Some(total),
                    approx_price_usd: Some(usd),
                    price_display,
                }
            },
        )
        .collect()
}

/// Strictly enforces that Kie.ai API key is configured for Shorts video generation.
pub fn require_kie_api_key(settings: &ImageSettings) -> Result<String, String> {
    let key = settings.kie_api_key.trim();
    if key.is_empty() {
        return Err(
            "KIE_API_KEY_REQUIRED|쇼츠 영상 생성은 Kie.ai 전용입니다. API 설정에서 Kie.ai API 키를 먼저 입력해 주세요."
                .to_string(),
        );
    }
    Ok(key.to_string())
}

/// Migrates legacy/removed Shorts model slugs to supported image+audio reference models.
pub fn normalize_kie_video_model_alias(raw: &str) -> String {
    match raw.trim() {
        "" => DEFAULT_SHORTS_MODEL.to_string(),
        "bytedance/seedance-2-0" => "bytedance/seedance-2".to_string(),
        "bytedance/seedance-2-0-fast" => "bytedance/seedance-2-fast".to_string(),
        "bytedance/seedance-2-0-mini" => "bytedance/seedance-2-mini".to_string(),
        "bytedance/seedance-2-5-draft" => "bytedance/seedance-2-5-flash".to_string(),
        "seedance-2-6-flash" | "seedance2-6-flash" => "bytedance/seedance-2-6-flash".to_string(),
        "bytedance/seedance-1.5-pro" => "bytedance/seedance-2-fast".to_string(),
        "pixverse-v7/text-to-video" | "pixverse-v7/image-to-video" => {
            "pixverse-v7/reference-to-video".to_string()
        }
        "wan/2-7-text-to-video" | "wan/2-7-image-to-video" => "wan/2-7-r2v".to_string(),
        "ltx/2-5-fast-text-to-video" | "ltx/2-5-fast-image-to-video" => {
            "ltx/2-5-fast-audio-to-video".to_string()
        }
        "veo3_fast"
        | "veo3_lite"
        | "veo3"
        | "veo-3-1"
        | "google/gemini-omni-flash-1-2"
        | "gemini-omni-video"
        | "bytedance/v1-pro-text-to-video"
        | "bytedance/v1-lite-text-to-video"
        | "kling-4.5-preview/text-to-video"
        | "kling-3.0-omni/text-to-video"
        | "kling-3.0/video"
        | "kling/v3-turbo-text-to-video"
        | "kling-2.6/text-to-video"
        | "kling/v2-5-turbo-text-to-video-pro"
        | "kling/v2-1-pro"
        | "kling/v2-1-standard"
        | "wan/3-0-video"
        | "wan/3-0-video-prime"
        | "wan/2-6-text-to-video"
        | "wan/2-5-text-to-video"
        | "wan/2-2-a14b-text-to-video-turbo"
        | "ltx/2-5-pro-text-to-video"
        | "minimax-h3/text-to-video"
        | "hailuo/02-text-to-video-standard"
        | "grok-imagine/text-to-video"
        | "sora-2/text-to-video" => DEFAULT_SHORTS_MODEL.to_string(),
        other => other.to_string(),
    }
}

/// Resolves the wire Kie.ai model identifier given whether image/audio references are present.
pub fn resolve_kie_video_model_id(
    raw_model: &str,
    has_ref_image: bool,
    has_ref_audio: bool,
) -> String {
    let base = normalize_kie_video_model_alias(raw_model);
    if base == "ltx/2-5-fast-audio-to-video" {
        if has_ref_audio {
            return "ltx/2-5-fast-audio-to-video".to_string();
        }
        return if has_ref_image {
            "ltx/2-5-fast-image-to-video".to_string()
        } else {
            "ltx/2-5-fast-text-to-video".to_string()
        };
    }
    if base == "pixverse-v7/reference-to-video" && !has_ref_image {
        return "pixverse-v7/text-to-video".to_string();
    }
    base
}

/// Normalizes aspect ratio to one of Kie.ai's standard video aspect ratios.
pub fn normalize_video_aspect_ratio(raw: &str) -> String {
    match raw.trim() {
        "16:9" => "16:9".to_string(),
        "1:1" => "1:1".to_string(),
        _ => "9:16".to_string(),
    }
}

struct VoiceDirection {
    speaker: String,
    delivery_cue: String,
    background: String,
    ending: String,
}

fn format_mmss(sec: u32) -> String {
    format!("{:02}:{:02}", sec / 60, sec % 60)
}

fn truncate_delivery_cue(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_end_matches(['.', ',', ';', ':'])
        .trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 240 {
        return trimmed.to_string();
    }
    let slice: String = chars[..240].iter().collect();
    if let Some(pos) = slice.rfind([',', ' ']) {
        slice[..pos].trim_end_matches([',', ' ']).to_string()
    } else {
        slice
    }
}

fn resolve_voice_direction(
    audio_prompt: &str,
    visual_prompt: &str,
    style_direction: &str,
    topic: &str,
) -> VoiceDirection {
    let custom = audio_prompt.trim();
    if !custom.is_empty() {
        let mut voice_part: Option<String> = None;
        let mut speakers_part: Option<String> = None;
        let mut bg_part: Option<String> = None;
        for segment in custom.split([';', '\n']) {
            let seg = segment.trim();
            if seg.is_empty() {
                continue;
            }
            let lower = seg.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("voice:") {
                let offset = seg.len() - rest.len();
                let val = seg[offset..].trim();
                if !val.is_empty() {
                    voice_part = Some(val.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("speakers:") {
                let offset = seg.len() - rest.len();
                let val = seg[offset..].trim();
                if !val.is_empty() {
                    speakers_part = Some(val.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("background:") {
                let offset = seg.len() - rest.len();
                let val = seg[offset..].trim();
                if !val.is_empty() {
                    bg_part = Some(val.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("ambience:") {
                let offset = seg.len() - rest.len();
                let val = seg[offset..].trim();
                if !val.is_empty() {
                    bg_part = Some(val.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("soundscape:") {
                let offset = seg.len() - rest.len();
                let val = seg[offset..].trim();
                if !val.is_empty() {
                    bg_part = Some(val.to_string());
                }
            }
        }

        if voice_part.is_some() || speakers_part.is_some() || bg_part.is_some() {
            let raw_voice = voice_part.or(speakers_part).unwrap_or_else(|| {
                "Korean narrator in their late 20s to 30s, natural clear cinematic voice"
                    .to_string()
            });
            let voice_lower = raw_voice.to_ascii_lowercase();
            let speaker = if voice_lower.contains("korean") || raw_voice.contains("한국") {
                raw_voice.clone()
            } else {
                format!("Korean narrator, {}", raw_voice)
            };
            let delivery_cue = truncate_delivery_cue(&raw_voice);
            let background = bg_part.unwrap_or_else(|| {
                "Quiet minimal room tone matching the voice mood, low volume, no upbeat music."
                    .to_string()
            });
            return VoiceDirection {
                speaker,
                delivery_cue,
                background,
                ending: "Background atmosphere settles and fades out smoothly.".to_string(),
            };
        }

        return VoiceDirection {
            speaker: format!("Korean narrator — {}", custom),
            delivery_cue: truncate_delivery_cue(custom),
            background: "Subtle cinematic atmosphere matching the narrator's mood, low volume, no upbeat music.".to_string(),
            ending: "Background atmosphere settles and fades out smoothly.".to_string(),
        };
    }

    let ctx = format!("{} {} {}", topic, style_direction, visual_prompt).to_ascii_lowercase();
    let horror_kw = [
        "horror", "creepy", "eerie", "scary", "haunted", "ghost", "suspense", "thriller",
        "abandoned", "flashlight", "silhouette", "nightmare", "ominous",
        "공포", "호러", "괴담", "귀신", "폐가", "스릴러", "미스터리", "섬뜩", "소름", "오싹", "무서운", "기괴",
    ];
    if horror_kw.iter().any(|k| ctx.contains(k)) {
        return VoiceDirection {
            speaker: "Korean narrator in their 30s, low, hushed, restrained eerie voice, slow deliberate suspenseful pacing, tense quiet undertone, cinematic horror film delivery.".to_string(),
            delivery_cue: "low, hushed, tense, slow suspenseful pace".to_string(),
            background: "Quiet dark indoor ambience at night, faint cold room tone, subtle creaking floorboards and a very low ominous sub-bass rumble at low volume. No upbeat music, no bright piano, no cheerful tone.".to_string(),
            ending: "Low eerie ambient rumble lingers softly, then fades into silence.".to_string(),
        };
    }

    let doc_kw = [
        "documentary", "dramatic", "serious", "tragic", "melancholy", "storytelling", "history",
        "다큐", "진지", "감동", "역사", "사건", "실화", "인터뷰", "스토리텔링",
    ];
    if doc_kw.iter().any(|k| ctx.contains(k)) {
        return VoiceDirection {
            speaker: "Korean narrator in their 30s, grounded, composed, understated cinematic documentary voice, measured natural pacing.".to_string(),
            delivery_cue: "grounded, composed, measured pace".to_string(),
            background: "Clean, quiet studio room tone with minimal atmospheric depth at very low volume. No upbeat variety-show music.".to_string(),
            ending: "Quiet ambient room tone settles and fades cleanly.".to_string(),
        };
    }

    let energetic_kw = [
        "energetic", "upbeat", "exciting", "dynamic", "fast-paced", "viral", "party", "workout", "fitness",
        "신나는", "활기찬", "텐션", "경쾌", "유쾌", "꿀팁", "강추", "핫플", "오픈런",
    ];
    if energetic_kw.iter().any(|k| ctx.contains(k)) {
        return VoiceDirection {
            speaker: "Korean narrator in their late 20s, crisp, engaging, clear conversational voice, lively natural rhythm without exaggerated shouting.".to_string(),
            delivery_cue: "crisp, engaging, lively natural pace".to_string(),
            background: "Clean close-miked studio speech with very subtle modern ambient texture at low volume, keeping speech clearly in front.".to_string(),
            ending: "Clean fade out.".to_string(),
        };
    }

    VoiceDirection {
        speaker: "Korean narrator in their late 20s to 30s, calm, understated, intimate, clear natural Korean voice, steady unhurried pacing.".to_string(),
        delivery_cue: "calm, understated, natural steady pace".to_string(),
        background: "Clean, dry close-miked studio speech with minimal quiet room tone, low volume. No upbeat music, no radio or talk-show jingle.".to_string(),
        ending: "Quiet room tone settles and fades out smoothly.".to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DialogueTurn {
    speaker: String,
    line: String,
}

fn parse_dialogue_lines(raw: &str) -> Vec<DialogueTurn> {
    let mut turns = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let colon_pos = t.find(':').or_else(|| t.find('：'));
        let Some(pos) = colon_pos else {
            continue;
        };
        let sep_len = t[pos..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        let sp = t[..pos].trim();
        let spoken = t[pos + sep_len..]
            .trim()
            .trim_matches('"')
            .replace('"', "'")
            .trim()
            .to_string();
        let sp_len = sp.chars().count();
        if sp_len == 0
            || sp_len > 20
            || sp.contains('.')
            || sp.contains('?')
            || sp.contains('!')
            || spoken.is_empty()
        {
            continue;
        }
        turns.push(DialogueTurn {
            speaker: sp.to_string(),
            line: spoken,
        });
    }
    turns
}

pub fn resolve_scene_audio_mode(scene: &ShortsScene, with_audio: bool) -> &'static str {
    if !with_audio {
        return "silent";
    }
    match normalize_audio_mode(&scene.audio_mode).as_str() {
        "silent" => "silent",
        "sfx_only" => "sfx_only",
        "dialogue" => {
            if scene.narration.trim().is_empty() {
                "sfx_only"
            } else {
                "dialogue"
            }
        }
        "narration" => {
            if scene.narration.trim().is_empty() {
                "sfx_only"
            } else {
                "narration"
            }
        }
        _ => {
            let narr = scene.narration.trim();
            if narr.is_empty() {
                return "sfx_only";
            }
            let turns = parse_dialogue_lines(narr);
            if turns.len() >= 2
                || (turns.len() == 1 && turns[0].speaker.chars().count() <= 16)
            {
                "dialogue"
            } else {
                "narration"
            }
        }
    }
}

fn parse_dialogue_casting_hints(audio_prompt: &str) -> (Vec<(String, String)>, Option<String>) {
    let mut speakers = Vec::new();
    let mut bg = None;
    for segment in audio_prompt.split([';', '\n']) {
        let seg = segment.trim();
        if seg.is_empty() {
            continue;
        }
        let lower = seg.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("speakers:") {
            let offset = seg.len() - rest.len();
            let raw_list = seg[offset..].trim();
            for pair in raw_list.split('|') {
                if let Some((k, v)) = pair.split_once('=') {
                    let kk = k.trim();
                    let vv = v.trim();
                    if !kk.is_empty() && !vv.is_empty() {
                        speakers.push((kk.to_string(), vv.to_string()));
                    }
                }
            }
        } else if let Some(rest) = lower
            .strip_prefix("background:")
            .or_else(|| lower.strip_prefix("soundscape:"))
            .or_else(|| lower.strip_prefix("ambience:"))
        {
            let offset = seg.len() - rest.len();
            let val = seg[offset..].trim();
            if !val.is_empty() {
                bg = Some(val.to_string());
            }
        } else if let Some((k, v)) = seg.split_once('=') {
            let kk = k.trim();
            let vv = v.trim();
            if !kk.is_empty() && kk.chars().count() <= 20 && !vv.is_empty() {
                speakers.push((kk.to_string(), vv.to_string()));
            }
        }
    }
    (speakers, bg)
}

pub fn kie_model_audio_duration_bounds(raw_model: &str) -> (f64, f64) {
    let m = normalize_kie_video_model_alias(raw_model).to_ascii_lowercase();
    if m.starts_with("bytedance/seedance-2-5") || m.starts_with("bytedance/seedance-2-6") {
        (2.0, 29.5)
    } else if m.starts_with("bytedance/seedance-2") {
        // Seedance 2.0 server enforces <= 15.2s; stay safely under 14.8s
        (2.0, 14.8)
    } else if m.starts_with("happywan/") {
        (2.0, 44.5)
    } else if m.starts_with("pixverse-v7/") {
        (3.0, 29.5)
    } else if m == "wan/2-7-r2v" {
        (1.0, 9.8)
    } else if m.starts_with("ltx/2-5-fast-") {
        (2.0, 19.8)
    } else {
        (2.0, 29.5)
    }
}

/// Builds a Seed Audio 1.5 TTS payload verified against `docs.kie.ai/market/bytedance/seed-audio-1-5-text-to-audio.md`.
/// Supports both single-narrator (`narration`) and multi-speaker (`dialogue`) scripts.
/// Spoken words MUST be enclosed in quotes, and unused fields MUST be omitted.
fn attach_seed_audio_refs(mut payload: Value, voice_ref_urls: &[String]) -> Value {
    if !voice_ref_urls.is_empty() {
        if let Some(obj) = payload.get_mut("input").and_then(Value::as_object_mut) {
            obj.insert("reference_audio_urls".to_string(), json!(voice_ref_urls));
        }
    }
    payload
}

fn format_speaker_with_voice_ref(
    name: &str,
    desc: &str,
    speaker_ref_map: &HashMap<String, usize>,
) -> String {
    if let Some(&ref_num) = speaker_ref_map.get(name) {
        format!(
            "{}: Match the exact voice timbre, pitch, age, and speaking style of {} from reference audio #{} ({})",
            name, name, ref_num, desc
        )
    } else {
        format!("{}: {}", name, desc)
    }
}

pub fn build_seed_audio_payload(
    narration: &str,
    duration_sec: u32,
    audio_mode: &str,
    audio_prompt: &str,
    visual_prompt: &str,
    style_direction: &str,
    topic: &str,
) -> Value {
    let empty_urls: Vec<String> = Vec::new();
    let empty_map: HashMap<String, usize> = HashMap::new();
    build_seed_audio_payload_with_refs(
        narration,
        duration_sec,
        audio_mode,
        audio_prompt,
        visual_prompt,
        style_direction,
        topic,
        &empty_urls,
        &empty_map,
    )
}

pub fn build_seed_audio_payload_with_refs(
    narration: &str,
    duration_sec: u32,
    audio_mode: &str,
    audio_prompt: &str,
    visual_prompt: &str,
    style_direction: &str,
    topic: &str,
    voice_ref_urls: &[String],
    speaker_ref_map: &HashMap<String, usize>,
) -> Value {
    let cleaned = narration
        .replace('"', "'")
        .replace(['\n', '\r'], " ")
        .trim()
        .to_string();
    let dur = duration_sec.clamp(2, 60);
    let trimmed_audio = audio_prompt.trim();
    let norm_mode = normalize_audio_mode(audio_mode);

    let prompt = if trimmed_audio.contains("[Timeline]") {
        if !cleaned.is_empty() && !trimmed_audio.contains(&format!("\"{}\"", cleaned)) {
            format!("{}\nNarrator: \"{}\"", trimmed_audio, cleaned)
        } else {
            trimmed_audio.to_string()
        }
    } else if norm_mode == "dialogue" {
        let turns = parse_dialogue_lines(narration);
        if !turns.is_empty() {
            let dir = resolve_voice_direction(trimmed_audio, visual_prompt, style_direction, topic);
            let (hints, bg_hint) = parse_dialogue_casting_hints(trimmed_audio);
            let bg = bg_hint.unwrap_or_else(|| dir.background.clone());
            let mut distinct_speakers: Vec<String> = Vec::new();
            for t in &turns {
                if !distinct_speakers.iter().any(|s| s == &t.speaker) {
                    distinct_speakers.push(t.speaker.clone());
                }
            }
            let speakers_block = distinct_speakers
                .iter()
                .enumerate()
                .map(|(i, sp)| {
                    let desc = hints
                        .iter()
                        .find(|(k, _)| k == sp)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_else(|| {
                            if i % 2 == 0 {
                                format!("Korean character, {}", dir.delivery_cue)
                            } else {
                                format!("Korean character with a distinct natural vocal timbre, {}", dir.delivery_cue)
                            }
                        });
                    format_speaker_with_voice_ref(sp, &desc, speaker_ref_map)
                })
                .collect::<Vec<_>>()
                .join("\n");

            let end_ts = format_mmss(dur);
            let win_start = if dur >= 6 { 1u32 } else { 0u32 };
            let win_end = if dur >= 6 { dur - 1 } else { dur };
            let span = (win_end.saturating_sub(win_start)).max(1);
            let count = turns.len() as u32;
            let timeline_turns = turns
                .iter()
                .enumerate()
                .map(|(i, turn)| {
                    let i_u = i as u32;
                    let s = win_start + (span * i_u) / count;
                    let mut e = win_start + (span * (i_u + 1)) / count;
                    if e <= s {
                        e = (s + 1).min(dur);
                    }
                    format!(
                        "{}-{} {}: \"{}\"",
                        format_mmss(s),
                        format_mmss(e),
                        turn.speaker,
                        turn.line
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");

            if dur >= 6 {
                format!(
                    "Film scene, about {dur} seconds. Only speak the quoted Korean lines verbatim.\n\n\
                     [Speakers]\n\
                     {speakers_block}\n\n\
                     [Timeline]\n\
                     00:00-{end_ts} [Background] {bg}\n\
                     {timeline_turns}\n\
                     {speech_end_ts}-{end_ts} [Ending] {ending}",
                    dur = dur,
                    speakers_block = speakers_block,
                    end_ts = end_ts,
                    bg = bg,
                    timeline_turns = timeline_turns,
                    speech_end_ts = format_mmss(win_end),
                    ending = dir.ending,
                )
            } else {
                format!(
                    "Film scene, about {dur} seconds. Only speak the quoted Korean lines verbatim.\n\n\
                     [Speakers]\n\
                     {speakers_block}\n\n\
                     [Timeline]\n\
                     00:00-{end_ts} [Background] {bg}\n\
                     {timeline_turns}",
                    dur = dur,
                    speakers_block = speakers_block,
                    end_ts = end_ts,
                    bg = bg,
                    timeline_turns = timeline_turns,
                )
            }
        } else {
            let dir = resolve_voice_direction(trimmed_audio, visual_prompt, style_direction, topic);
            let end_ts = format_mmss(dur);
            format!(
                "Film scene, about {dur} seconds. Only speak the quoted Korean lines verbatim.\n\n\
                 [Speakers]\n\
                 Character: {speaker}\n\n\
                 [Timeline]\n\
                 00:00-{end_ts} [Background] {bg}\n\
                 00:00-{end_ts} Character ({cue}): \"{cleaned}\"",
                dur = dur,
                speaker = dir.speaker,
                end_ts = end_ts,
                bg = dir.background,
                cue = dir.delivery_cue,
                cleaned = cleaned,
            )
        }
    } else {
        let dir = resolve_voice_direction(trimmed_audio, visual_prompt, style_direction, topic);
        let end_ts = format_mmss(dur);
        if dur >= 6 {
            let start_ts = format_mmss(1);
            let speech_end_ts = format_mmss(dur - 1);
            format!(
                "Film scene, about {dur} seconds. Only speak the quoted Korean lines verbatim.\n\n\
                 [Speakers]\n\
                 {narr_line}\n\n\
                 [Timeline]\n\
                 00:00-{end_ts} [Background] {bg}\n\
                 {start_ts}-{speech_end_ts} Narrator ({cue}): \"{cleaned}\"\n\
                 {speech_end_ts}-{end_ts} [Ending] {ending}",
                dur = dur,
                narr_line = format_speaker_with_voice_ref("Narrator", &dir.speaker, speaker_ref_map),
                end_ts = end_ts,
                bg = dir.background,
                start_ts = start_ts,
                speech_end_ts = speech_end_ts,
                cue = dir.delivery_cue,
                cleaned = cleaned,
                ending = dir.ending,
            )
        } else {
            format!(
                "Film scene, about {dur} seconds. Only speak the quoted Korean lines verbatim.\n\n\
                 [Speakers]\n\
                 {narr_line}\n\n\
                 [Timeline]\n\
                 00:00-{end_ts} [Background] {bg}\n\
                 00:00-{end_ts} Narrator ({cue}): \"{cleaned}\"",
                dur = dur,
                narr_line = format_speaker_with_voice_ref("Narrator", &dir.speaker, speaker_ref_map),
                end_ts = end_ts,
                bg = dir.background,
                cue = dir.delivery_cue,
                cleaned = cleaned,
            )
        }
    };

    attach_seed_audio_refs(
        json!({
            "model": SEED_AUDIO_1_5_MODEL,
            "input": {
                "prompt": prompt,
                "output_format": "mp3"
            }
        }),
        voice_ref_urls,
    )
}

/// Builds a single unified Seed Audio 1.5 payload covering multiple consecutive speech scenes
/// with a 2-second quiet pause between scenes so speaker voices and tone stay consistent across
/// the entire story. Returns `(payload, expected_cut_ratios)` where each ratio is the expected
/// midpoint of a pause boundary in `(0.0, 1.0)`.
pub fn build_unified_seed_audio_payload(
    project: &ShortsProject,
    speech_scenes: &[(usize, u32, &str)],
) -> (Value, Vec<f64>) {
    let empty_urls: Vec<String> = Vec::new();
    let empty_map: HashMap<String, usize> = HashMap::new();
    build_unified_seed_audio_payload_with_refs(
        project,
        speech_scenes,
        &empty_urls,
        &empty_map,
    )
}

pub fn build_unified_seed_audio_payload_with_refs(
    project: &ShortsProject,
    speech_scenes: &[(usize, u32, &str)],
    voice_ref_urls: &[String],
    speaker_ref_map: &HashMap<String, usize>,
) -> (Value, Vec<f64>) {
    let mut speaker_order: Vec<String> = Vec::new();
    let mut speaker_descs: HashMap<String, String> = HashMap::new();
    let mut unified_bg: Option<String> = None;
    let mut timeline_lines: Vec<String> = Vec::new();
    let mut cut_times_sec: Vec<f64> = Vec::new();
    let mut cursor_sec: u32 = 0;

    let register_speaker =
        |order: &mut Vec<String>, descs: &mut HashMap<String, String>, name: &str, desc: String| {
            let key = name.trim().to_string();
            if key.is_empty() {
                return;
            }
            if !order.iter().any(|s| s == &key) {
                order.push(key.clone());
            }
            descs.entry(key).or_insert(desc);
        };

    for (pos, &(scene_idx, target_dur, mode)) in speech_scenes.iter().enumerate() {
        let Some(sc) = project.scenes.get(scene_idx) else {
            continue;
        };
        let dur_k = target_dur.clamp(2, 60);
        let win_start = cursor_sec;
        let win_end = cursor_sec + dur_k;
        let dir = resolve_voice_direction(
            sc.audio_prompt.trim(),
            &sc.visual_prompt,
            &project.style_direction,
            &project.topic,
        );
        if unified_bg.is_none() && !dir.background.trim().is_empty() {
            unified_bg = Some(dir.background.clone());
        }

        if mode == "dialogue" {
            let turns = parse_dialogue_lines(&sc.narration);
            if !turns.is_empty() {
                let (hints, bg_hint) = parse_dialogue_casting_hints(sc.audio_prompt.trim());
                if let Some(bg) = bg_hint.filter(|s| !s.trim().is_empty()) {
                    unified_bg.get_or_insert(bg);
                }
                for (si, turn) in turns.iter().enumerate() {
                    let desc = hints
                        .iter()
                        .find(|(k, _)| k == &turn.speaker)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_else(|| {
                            if si % 2 == 0 {
                                format!("Korean character, {}", dir.delivery_cue)
                            } else {
                                format!(
                                    "Korean character with a distinct natural vocal timbre, {}",
                                    dir.delivery_cue
                                )
                            }
                        });
                    register_speaker(&mut speaker_order, &mut speaker_descs, &turn.speaker, desc);
                }
                let span = (win_end.saturating_sub(win_start)).max(1);
                let count = turns.len() as u32;
                for (i, turn) in turns.iter().enumerate() {
                    let i_u = i as u32;
                    let s = win_start + (span * i_u) / count;
                    let mut e = win_start + (span * (i_u + 1)) / count;
                    if e <= s {
                        e = (s + 1).min(win_end);
                    }
                    timeline_lines.push(format!(
                        "{}-{} {}: \"{}\"",
                        format_mmss(s),
                        format_mmss(e),
                        turn.speaker,
                        turn.line
                    ));
                }
            } else {
                let cleaned = sc
                    .narration
                    .replace('"', "'")
                    .replace(['\n', '\r'], " ")
                    .trim()
                    .to_string();
                register_speaker(
                    &mut speaker_order,
                    &mut speaker_descs,
                    "Narrator",
                    dir.speaker.clone(),
                );
                timeline_lines.push(format!(
                    "{}-{} Narrator ({}): \"{}\"",
                    format_mmss(win_start),
                    format_mmss(win_end),
                    dir.delivery_cue,
                    cleaned
                ));
            }
        } else {
            let cleaned = sc
                .narration
                .replace('"', "'")
                .replace(['\n', '\r'], " ")
                .trim()
                .to_string();
            register_speaker(
                &mut speaker_order,
                &mut speaker_descs,
                "Narrator",
                dir.speaker.clone(),
            );
            timeline_lines.push(format!(
                "{}-{} Narrator ({}): \"{}\"",
                format_mmss(win_start),
                format_mmss(win_end),
                dir.delivery_cue,
                cleaned
            ));
        }

        cursor_sec = win_end;
        if pos + 1 < speech_scenes.len() {
            let pause_end = cursor_sec + 2;
            timeline_lines.push(format!(
                "{}-{} [Pause] 2 seconds of quiet pause with faint ambience only, no speech",
                format_mmss(cursor_sec),
                format_mmss(pause_end)
            ));
            cut_times_sec.push(cursor_sec as f64 + 1.0);
            cursor_sec = pause_end;
        }
    }

    let total_dur = cursor_sec.max(2);
    let end_ts = format_mmss(total_dur);
    let bg_text = unified_bg.unwrap_or_else(|| "subtle matching cinematic ambience".to_string());
    let speakers_block = speaker_order
        .iter()
        .map(|name| {
            let desc = speaker_descs
                .get(name)
                .map(String::as_str)
                .unwrap_or("Korean natural voice");
            format_speaker_with_voice_ref(name, desc, speaker_ref_map)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let ref_note = if !voice_ref_urls.is_empty() {
        " Match every recurring speaker's voice strictly to their assigned reference audio clip."
    } else {
        ""
    };
    let prompt = format!(
        "Continuous multi-scene film soundtrack, about {total_dur} seconds. Keep every speaker's voice, age, timbre, and tone strictly consistent across all scenes.{ref_note} Only speak the quoted Korean lines verbatim, and leave clear 2-second quiet pauses between scenes.\n\n\
         [Speakers]\n\
         {speakers_block}\n\n\
         [Timeline]\n\
         00:00-{end_ts} [Background] {bg_text}\n\
         {timeline}",
        total_dur = total_dur,
        ref_note = ref_note,
        speakers_block = speakers_block,
        end_ts = end_ts,
        bg_text = bg_text,
        timeline = timeline_lines.join("\n"),
    );

    let expected_cut_ratios: Vec<f64> = cut_times_sec
        .into_iter()
        .map(|t| (t / total_dur as f64).clamp(0.05, 0.95))
        .collect();

    (
        attach_seed_audio_refs(
            json!({
                "model": SEED_AUDIO_1_5_MODEL,
                "input": {
                    "prompt": prompt,
                    "output_format": "mp3"
                }
            }),
            voice_ref_urls,
        ),
        expected_cut_ratios,
    )
}

/// Builds a `POST https://api.kie.ai/api/v1/jobs/createTask` JSON payload aligned with `docs.kie.ai`
/// for image+audio reference video models (single first-frame image wrapper).
pub fn build_kie_video_create_task_payload(
    raw_model: &str,
    prompt: &str,
    aspect_ratio: &str,
    duration_sec: u32,
    with_audio: bool,
    ref_image_url: Option<&str>,
    ref_audio_url: Option<&str>,
) -> Value {
    build_kie_video_create_task_payload_with_refs(
        raw_model,
        prompt,
        aspect_ratio,
        duration_sec,
        with_audio,
        ref_image_url,
        &[],
        ref_audio_url,
        None,
    )
}

fn kie_video_max_ref_images(model_lower: &str) -> usize {
    if model_lower == "wan/2-7-r2v" {
        5
    } else if model_lower.starts_with("bytedance/seedance-2-6") {
        10
    } else if model_lower.starts_with("bytedance/seedance-2") {
        9
    } else {
        10
    }
}

fn extract_character_label_name(lbl: &str) -> Option<&str> {
    let trimmed = lbl.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("character sheet:") {
        &trimmed[trimmed.len() - r.len()..]
    } else if let Some(r) = lower.strip_prefix("character:") {
        &trimmed[trimmed.len() - r.len()..]
    } else {
        return None;
    };
    let name = rest.trim();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn collect_character_ref_tags(
    clean_extras: &[(String, String)],
    start_idx: usize,
    prefix: &str,
) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = Vec::new();
    for (i, (lbl, _)) in clean_extras.iter().enumerate() {
        if let Some(name) = extract_character_label_name(lbl) {
            if name.is_ascii() && name.len() < 2 {
                continue;
            }
            let tag = format!("{}{}", prefix, start_idx + i);
            entries.push((name.to_string(), tag));
        }
    }
    append_unambiguous_base_char_tags(&mut entries);
    entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    entries
}

fn append_unambiguous_base_char_tags(entries: &mut Vec<(String, String)>) {
    let mut base_counts: HashMap<String, usize> = HashMap::new();
    for (name, _) in entries.iter() {
        if let Some((base, _)) = name.split_once('_') {
            let b = base.trim();
            if !b.is_empty() && !(b.is_ascii() && b.len() < 2) {
                *base_counts.entry(b.to_string()).or_insert(0) += 1;
            }
        }
    }
    let existing_exact: std::collections::HashSet<String> =
        entries.iter().map(|(n, _)| n.clone()).collect();
    let mut base_additions: Vec<(String, String)> = Vec::new();
    for (name, tag) in entries.iter() {
        if let Some((base, _)) = name.split_once('_') {
            let b = base.trim();
            if !b.is_empty()
                && !(b.is_ascii() && b.len() < 2)
                && !existing_exact.contains(b)
                && base_counts.get(b).copied().unwrap_or(0) == 1
            {
                base_additions.push((b.to_string(), tag.clone()));
            }
        }
    }
    entries.extend(base_additions);
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn bind_character_ref_tags(prompt: &str, char_tags: &[(String, String)]) -> String {
    if char_tags.is_empty() || prompt.is_empty() {
        return prompt.to_string();
    }
    let mut out = String::with_capacity(prompt.len() + 64);
    let mut in_quotes = false;
    let mut pos = 0;
    let bytes = prompt.as_bytes();
    while pos < bytes.len() {
        let ch = prompt[pos..].chars().next().unwrap();
        if ch == '"' {
            in_quotes = !in_quotes;
            out.push(ch);
            pos += ch.len_utf8();
            continue;
        }
        if !in_quotes {
            let prev_ok = pos == 0
                || prompt[..pos]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !is_ident_char(c));
            if prev_ok {
                let mut matched = false;
                for (name, tag) in char_tags {
                    if prompt[pos..].starts_with(name.as_str()) {
                        let end = pos + name.len();
                        let next_ok = end == prompt.len()
                            || prompt[end..]
                                .chars()
                                .next()
                                .is_some_and(|c| !is_ident_char(c));
                        if next_ok && !out.ends_with(&format!("{} (", tag)) {
                            out.push_str(tag);
                            out.push_str(" (");
                            out.push_str(name);
                            out.push(')');
                            pos = end;
                            matched = true;
                            break;
                        }
                    }
                }
                if matched {
                    continue;
                }
            }
        }
        out.push(ch);
        pos += ch.len_utf8();
    }
    out
}

/// Builds a Kie.ai video createTask payload supporting a primary opening frame PLUS
/// additional per-character / background visual bible reference images `(label, url)`.
pub fn build_kie_video_create_task_payload_with_refs(
    raw_model: &str,
    prompt: &str,
    aspect_ratio: &str,
    duration_sec: u32,
    with_audio: bool,
    ref_image_url: Option<&str>,
    extra_ref_images: &[(String, String)],
    ref_audio_url: Option<&str>,
    resolution: Option<&str>,
) -> Value {
    let clean_ref = ref_image_url.map(str::trim).filter(|s| !s.is_empty());
    let clean_aud = ref_audio_url.map(str::trim).filter(|s| !s.is_empty());
    let is_ltx_family = normalize_kie_video_model_alias(raw_model) == "ltx/2-5-fast-audio-to-video";
    let preview_model = resolve_kie_video_model_id(
        raw_model,
        if is_ltx_family {
            clean_ref.is_some()
        } else {
            clean_ref.is_some() || !extra_ref_images.is_empty()
        },
        clean_aud.is_some(),
    )
    .to_ascii_lowercase();
    let max_total_imgs = kie_video_max_ref_images(&preview_model);
    let max_extras = max_total_imgs.saturating_sub(if clean_ref.is_some() { 1 } else { 0 });
    let clean_extras: Vec<(String, String)> = extra_ref_images
        .iter()
        .filter_map(|(lbl, url)| {
            let u = url.trim();
            if u.is_empty() || Some(u) == clean_ref {
                None
            } else {
                Some((lbl.trim().to_string(), u.to_string()))
            }
        })
        .take(max_extras)
        .collect();
    let mut all_imgs: Vec<String> = Vec::with_capacity(1 + clean_extras.len());
    if let Some(img) = clean_ref {
        all_imgs.push(img.to_string());
    }
    for (_, u) in &clean_extras {
        if !all_imgs.contains(u) {
            all_imgs.push(u.clone());
        }
    }
    let has_extras = !clean_extras.is_empty();
    let has_ref = if is_ltx_family {
        clean_ref.is_some()
    } else {
        !all_imgs.is_empty()
    };
    let has_aud = clean_aud.is_some();
    let effective_model = resolve_kie_video_model_id(raw_model, has_ref, has_aud);
    let ratio = normalize_video_aspect_ratio(aspect_ratio);
    let res = normalize_video_resolution(resolution.unwrap_or(""), &effective_model);
    let dur = duration_sec.clamp(2, 60);
    let mut final_prompt = prompt.trim().to_string();
    let lower = effective_model.to_ascii_lowercase();
    let is_dialogue = {
        let low = final_prompt.to_ascii_lowercase();
        low.contains("on-screen dialogue") || low.contains("on-screen character dialogue")
    };

    let start_idx = if clean_ref.is_some() { 2 } else { 1 };
    let extra_role_note = |prefix: &str| -> String {
        if clean_extras.is_empty() {
            return String::new();
        }
        let mut sb_notes: Vec<String> = Vec::new();
        let mut bible_parts: Vec<String> = Vec::new();
        for (i, (lbl, _)) in clean_extras.iter().enumerate() {
            let tag = format!("{}{}", prefix, start_idx + i);
            if lbl.to_ascii_lowercase().contains("storyboard") {
                sb_notes.push(format!(
                    "Use {} ({}) only as a sequential shot-by-shot composition and motion guide (left-to-right, top-to-bottom) rendered as a single full-frame live scene.",
                    tag,
                    lbl.trim()
                ));
            } else {
                bible_parts.push(format!("{} ({})", tag, lbl));
            }
        }
        let mut parts: Vec<String> = sb_notes;
        if !bible_parts.is_empty() {
            parts.push(format!(
                "Match character appearance and setting from {}.",
                bible_parts.join(", ")
            ));
        }
        parts.join(" ")
    };

    let mut input = serde_json::Map::new();
    let wire_model: String;

    if lower.starts_with("bytedance/seedance-2") {
        wire_model = effective_model;
        let max_dur = if lower.starts_with("bytedance/seedance-2-5")
            || lower.starts_with("bytedance/seedance-2-6")
        {
            30
        } else {
            15
        };
        input.insert("duration".to_string(), json!(dur.clamp(4, max_dur)));
        input.insert("resolution".to_string(), Value::String(res));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        input.insert("generate_audio".to_string(), Value::Bool(with_audio || has_aud));
        if clean_aud.is_some() || has_extras {
            // Seedance 2.x forbids combining first_frame_url with reference_*_urls
            if let Some(aud) = clean_aud {
                input.insert("reference_audio_urls".to_string(), json!([aud]));
            }
            let mut prefix_parts: Vec<String> = Vec::new();
            if !all_imgs.is_empty() {
                input.insert("reference_image_urls".to_string(), json!(all_imgs));
                if clean_ref.is_some() {
                    prefix_parts.push("Start from @Image1.".to_string());
                }
            }
            if clean_aud.is_some() {
                prefix_parts.push(if is_dialogue {
                    "Sync lip-sync and performance to @Audio1.".to_string()
                } else {
                    "Pace visuals to off-screen voiceover @Audio1.".to_string()
                });
            }
            if !all_imgs.is_empty() {
                let char_tags = collect_character_ref_tags(&clean_extras, start_idx, "@Image");
                final_prompt = bind_character_ref_tags(&final_prompt, &char_tags);
                let role_note = extra_role_note("@Image");
                if !role_note.is_empty() {
                    prefix_parts.push(role_note);
                }
            }
            if !prefix_parts.is_empty() {
                prefix_parts.push(final_prompt);
                final_prompt = prefix_parts.join(" ");
            }
        } else if let Some(img) = clean_ref {
            input.insert("first_frame_url".to_string(), Value::String(img.to_string()));
        }
    } else if lower.starts_with("muse/") {
        wire_model = effective_model;
        input.insert("ratio".to_string(), Value::String(ratio));
        input.insert("resolution".to_string(), Value::String(res));
        input.insert("duration".to_string(), json!(dur.clamp(4, 30)));
        let mut prefix_parts: Vec<String> = Vec::new();
        if let Some(aud) = clean_aud {
            input.insert("reference_audios".to_string(), json!([aud]));
            prefix_parts.push(if is_dialogue {
                "Sync lip-sync and performance to @Audio1.".to_string()
            } else {
                "Pace visuals to off-screen voiceover @Audio1.".to_string()
            });
        }
        if !all_imgs.is_empty() {
            input.insert("reference_images".to_string(), json!(all_imgs));
            if clean_ref.is_some() {
                prefix_parts.push("Start from @Image1.".to_string());
            }
            let char_tags = collect_character_ref_tags(&clean_extras, start_idx, "@Image");
            final_prompt = bind_character_ref_tags(&final_prompt, &char_tags);
            let role_note = extra_role_note("@Image");
            if !role_note.is_empty() {
                prefix_parts.push(role_note);
            }
        }
        if !prefix_parts.is_empty() {
            prefix_parts.push(final_prompt);
            final_prompt = prefix_parts.join(" ");
        }
    } else if lower.starts_with("happywan/") {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(2, 45)));
        input.insert("resolution".to_string(), Value::String(res.to_ascii_uppercase()));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        input.insert("audio".to_string(), Value::Bool(with_audio || has_aud));
        if clean_aud.is_some() || has_extras {
            // HappyWan forbids combining first_frame_url with reference_*_urls
            if let Some(aud) = clean_aud {
                input.insert("reference_audio_urls".to_string(), json!([aud]));
            }
            let mut prefix_parts: Vec<String> = Vec::new();
            if !all_imgs.is_empty() {
                input.insert("reference_image_urls".to_string(), json!(all_imgs));
                if clean_ref.is_some() {
                    prefix_parts.push("Start from Image1.".to_string());
                }
            }
            if clean_aud.is_some() {
                prefix_parts.push(if is_dialogue {
                    "Sync lip-sync and performance to Audio1.".to_string()
                } else {
                    "Pace visuals to off-screen voiceover Audio1.".to_string()
                });
            }
            if !all_imgs.is_empty() {
                let char_tags = collect_character_ref_tags(&clean_extras, start_idx, "Image");
                final_prompt = bind_character_ref_tags(&final_prompt, &char_tags);
                let role_note = extra_role_note("Image");
                if !role_note.is_empty() {
                    prefix_parts.push(role_note);
                }
            }
            if !prefix_parts.is_empty() {
                prefix_parts.push(final_prompt);
                final_prompt = prefix_parts.join(" ");
            }
        } else if let Some(img) = clean_ref {
            input.insert("first_frame_url".to_string(), Value::String(img.to_string()));
        }
    } else if lower.starts_with("pixverse-v7/") {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(3, 60)));
        input.insert("quality".to_string(), Value::String(res));
        if lower.ends_with("reference-to-video") {
            let mut prefix_parts: Vec<String> = Vec::new();
            if let Some(aud) = clean_aud {
                input.insert(
                    "audio_references".to_string(),
                    json!([{ "audio_url": aud, "ref_name": "voice" }]),
                );
                prefix_parts.push("@voice".to_string());
            }
            if !all_imgs.is_empty() {
                let mut refs_arr: Vec<Value> = Vec::with_capacity(all_imgs.len());
                let mut tags: Vec<String> = Vec::with_capacity(all_imgs.len());
                let mut has_sb = false;
                let mut sb_label = String::new();
                if let Some(img) = clean_ref {
                    refs_arr.push(json!({ "image_url": img, "ref_name": "scene" }));
                    tags.push("@scene".to_string());
                }
                let base_idx = if clean_ref.is_some() { 2 } else { 1 };
                let mut pv_char_tags: Vec<(String, String)> = Vec::new();
                for (i, (lbl, u)) in clean_extras.iter().enumerate() {
                    let rname = if lbl.to_ascii_lowercase().contains("storyboard") && !has_sb {
                        has_sb = true;
                        sb_label = lbl.trim().to_string();
                        "storyboard".to_string()
                    } else {
                        format!("ref{}", base_idx + i)
                    };
                    if let Some(char_name) = extract_character_label_name(lbl) {
                        if !(char_name.is_ascii() && char_name.len() < 2) {
                            pv_char_tags.push((char_name.to_string(), format!("@{}", rname)));
                        }
                    }
                    refs_arr.push(json!({ "image_url": u, "ref_name": rname }));
                    tags.push(format!("@{}", rname));
                }
                append_unambiguous_base_char_tags(&mut pv_char_tags);
                pv_char_tags.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
                final_prompt = bind_character_ref_tags(&final_prompt, &pv_char_tags);
                input.insert("image_references".to_string(), Value::Array(refs_arr));
                prefix_parts.push(tags.join(" "));
                if has_sb {
                    prefix_parts.push(format!(
                        "Use @storyboard ({}) only as a sequential shot-by-shot composition and motion guide (left-to-right, top-to-bottom) rendered as a single full-frame live scene.",
                        sb_label
                    ));
                }
            }
            if !prefix_parts.is_empty() {
                prefix_parts.push(final_prompt);
                final_prompt = prefix_parts.join(" ");
            }
        } else {
            input.insert("aspect_ratio".to_string(), Value::String(ratio));
            input.insert("generate_audio_switch".to_string(), Value::Bool(with_audio));
        }
    } else if lower == "kling-4.0/reference-to-video" {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(3, 30)));
        input.insert("resolution".to_string(), Value::String(res));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        let mut prefix_parts: Vec<String> = Vec::new();
        if let Some(aud) = clean_aud {
            input.insert(
                "voices".to_string(),
                json!([{ "name": "Narrator", "audio_url": aud }]),
            );
            prefix_parts.push(if is_dialogue {
                "Sync character dialogue lip-sync to @Narrator.".to_string()
            } else {
                "Use @Narrator for off-screen narration.".to_string()
            });
        }
        if !all_imgs.is_empty() {
            input.insert("image_urls".to_string(), json!(all_imgs));
            if clean_ref.is_some() {
                prefix_parts.push("Start from @image_1.".to_string());
            }
            let char_tags = collect_character_ref_tags(&clean_extras, start_idx, "@image_");
            final_prompt = bind_character_ref_tags(&final_prompt, &char_tags);
            let role_note = extra_role_note("@image_");
            if !role_note.is_empty() {
                prefix_parts.push(role_note);
            }
        }
        if !prefix_parts.is_empty() {
            prefix_parts.push(final_prompt);
            final_prompt = prefix_parts.join(" ");
        }
    } else if lower == "wan/2-7-r2v" {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(2, 10)));
        input.insert("resolution".to_string(), Value::String(res));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        if let Some(img) = clean_ref {
            input.insert("first_frame".to_string(), Value::String(img.to_string()));
        }
        if !all_imgs.is_empty() {
            input.insert("reference_image".to_string(), json!(all_imgs));
            let char_tags =
                collect_character_ref_tags(&clean_extras, start_idx, "reference image #");
            final_prompt = bind_character_ref_tags(&final_prompt, &char_tags);
            let note = extra_role_note("reference image #");
            if !note.trim().is_empty() {
                final_prompt = format!("{} {}", note.trim(), final_prompt);
            }
        }
        if let Some(aud) = clean_aud {
            input.insert("reference_voice".to_string(), Value::String(aud.to_string()));
        }
    } else if lower.starts_with("ltx/2-5-fast-") {
        wire_model = effective_model;
        input.insert("resolution".to_string(), Value::String(res.clone()));
        input.insert("fps".to_string(), json!(24));
        if lower == "ltx/2-5-fast-audio-to-video" {
            if let Some(aud) = clean_aud {
                input.insert("audio_url".to_string(), Value::String(aud.to_string()));
            }
            if let Some(img) = clean_ref {
                input.insert("image_url".to_string(), Value::String(img.to_string()));
            }
        } else {
            let max_ltx = if res == "1440p" { 10 } else { 20 };
            let clamped = dur.clamp(6, max_ltx);
            let ltx_dur = ((clamped + 1) / 2 * 2).min(max_ltx);
            input.insert("duration".to_string(), json!(ltx_dur));
            if let Some(img) = clean_ref {
                input.insert("image_url".to_string(), Value::String(img.to_string()));
            } else {
                input.insert("aspect_ratio".to_string(), Value::String(ratio));
            }
        }
    } else {
        wire_model = effective_model;
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        if resolution.map(str::trim).is_some_and(|s| !s.is_empty()) {
            input.insert("resolution".to_string(), Value::String(res));
        }
        if !all_imgs.is_empty() {
            input.insert("image_urls".to_string(), json!(all_imgs));
        }
        if let Some(aud) = clean_aud {
            input.insert("reference_audio_urls".to_string(), json!([aud]));
        }
    }

    input.insert("prompt".to_string(), Value::String(final_prompt));

    json!({
        "model": wire_model,
        "input": Value::Object(input)
    })
}

/// Extracts resulting video URL(s) from Kie.ai `recordInfo` responses across model formats.
pub fn parse_kie_video_record_info_urls(val: &Value) -> Result<Vec<String>, String> {
    let mut urls: Vec<String> = Vec::new();

    let mut push_url = |s: &str| {
        let trimmed = s.trim();
        if (trimmed.starts_with("https://") || trimmed.starts_with("http://"))
            && !urls.iter().any(|u| u == trimmed)
        {
            urls.push(trimmed.to_string());
        }
    };

    let collect_from_obj = |obj: &Value, out: &mut Vec<String>| {
        for key in ["resultUrls", "videoUrls", "audioUrls", "urls", "videos"] {
            if let Some(arr) = obj.get(key).and_then(Value::as_array) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        let t = s.trim();
                        if (t.starts_with("https://") || t.starts_with("http://"))
                            && !out.iter().any(|u| u == t)
                        {
                            out.push(t.to_string());
                        }
                    } else if let Some(s) = item.get("url").and_then(Value::as_str) {
                        let t = s.trim();
                        if (t.starts_with("https://") || t.starts_with("http://"))
                            && !out.iter().any(|u| u == t)
                        {
                            out.push(t.to_string());
                        }
                    }
                }
            }
        }
        for key in [
            "videoUrl",
            "video_url",
            "audioUrl",
            "audio_url",
            "resultUrl",
            "url",
            "downloadUrl",
        ] {
            if let Some(s) = obj.get(key).and_then(Value::as_str) {
                let t = s.trim();
                if (t.starts_with("https://") || t.starts_with("http://"))
                    && !out.iter().any(|u| u == t)
                {
                    out.push(t.to_string());
                }
            }
        }
    };

    if let Some(rj) = val
        .pointer("/data/resultJson")
        .or_else(|| val.get("resultJson"))
    {
        match rj {
            Value::String(s) if !s.trim().is_empty() => {
                if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                    collect_from_obj(&parsed, &mut urls);
                } else {
                    push_url(s);
                }
            }
            other => collect_from_obj(other, &mut urls),
        }
    }

    if let Some(data) = val.get("data") {
        collect_from_obj(data, &mut urls);
        if let Some(resp) = data.get("response") {
            collect_from_obj(resp, &mut urls);
        }
    }
    collect_from_obj(val, &mut urls);

    if urls.is_empty() {
        return Err("PARSE_ERROR|Kie.ai 영상 결과 URL을 찾지 못했습니다.".to_string());
    }
    Ok(urls)
}

// ---------- Persistence ----------

pub fn load_shorts_projects_from(path: &Path) -> Result<Vec<ShortsProject>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("쇼츠 프로젝트 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items: Vec<ShortsProject> =
        serde_json::from_str(&raw).map_err(|e| format!("쇼츠 프로젝트 JSON 파싱 실패: {}", e))?;
    for item in &mut items {
        item.model = normalize_kie_video_model_alias(&item.model);
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

pub fn save_shorts_projects_to(path: &Path, items: &[ShortsProject]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("쇼츠 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| format!("쇼츠 프로젝트 직렬화 실패: {}", e))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("쇼츠 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("쇼츠 프로젝트 파일 저장 실패: {}", e))
}

pub fn sanitize_shorts_project(mut project: ShortsProject) -> ShortsProject {
    let now = now_epoch_ms();
    project.id = project.id.trim().to_string();
    if project.id.is_empty() {
        project.id = format!("shorts_{}", now);
    }
    project.title = project.title.trim().to_string();
    project.topic = project.topic.trim().to_string();
    if project.title.is_empty() {
        project.title = if project.topic.is_empty() {
            "새 쇼츠 영상".to_string()
        } else {
            project.topic.chars().take(48).collect()
        };
    }
    project.video_format = normalize_video_format(&project.video_format, project.scenes.len());
    project.aspect_ratio = normalize_video_aspect_ratio(&project.aspect_ratio);
    project.model = normalize_kie_video_model_alias(&project.model);
    project.resolution = normalize_video_resolution(&project.resolution, &project.model);
    project.duration_sec = project.duration_sec.clamp(2, 60);
    project.business_id = project
        .business_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.hook_line = project.hook_line.trim().to_string();
    project.caption = project.caption.trim().to_string();
    project.style_direction = project.style_direction.trim().to_string();
    project.series_id = project
        .series_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.series_title = project
        .series_title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.part_number = project.part_number.max(1);
    project.total_parts = project.total_parts.max(project.part_number);
    project.parent_project_id = project
        .parent_project_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.sequel_recap = project.sequel_recap.trim().to_string();
    {
        let mut seen_paths = std::collections::HashSet::new();
        project.visual_anchors = project
            .visual_anchors
            .into_iter()
            .filter_map(|mut a| {
                a.label = a.label.trim().to_string();
                a.path = a.path.trim().to_string();
                if a.path.is_empty() || !seen_paths.insert(a.path.clone()) {
                    return None;
                }
                if a.label.is_empty() {
                    a.label = "기준 캐릭터 앵커".to_string();
                }
                Some(a)
            })
            .take(6)
            .collect();
    }
    let sanitize_bibles = |items: Vec<ShortsVisualBibleItem>, cap: usize| -> Vec<ShortsVisualBibleItem> {
        let mut seen = std::collections::HashSet::new();
        items
            .into_iter()
            .filter_map(|mut b| {
                b.name = b.name.trim().to_string();
                b.prompt = b.prompt.trim().to_string();
                b.path = b
                    .path
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty());
                b.source_ref_path = b
                    .source_ref_path
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty());
                if b.name.is_empty() {
                    return None;
                }
                let key = b.name.to_lowercase();
                if !seen.insert(key) {
                    return None;
                }
                Some(b)
            })
            .take(cap)
            .collect()
    };
    project.character_bibles = sanitize_bibles(project.character_bibles, 12);
    project.background_bibles = sanitize_bibles(project.background_bibles, 8);
    {
        let mut seen_speakers = std::collections::HashSet::new();
        project.voice_refs = project
            .voice_refs
            .into_iter()
            .filter_map(|mut v| {
                v.speaker = v.speaker.trim().to_string();
                v.description = v.description.trim().to_string();
                v.audio_path = v.audio_path.trim().to_string();
                if v.speaker.is_empty() || !seen_speakers.insert(v.speaker.clone()) {
                    return None;
                }
                Some(v)
            })
            .take(6)
            .collect();
    }
    project.hashtags = project
        .hashtags
        .into_iter()
        .map(|h| h.trim().trim_start_matches('#').to_string())
        .filter(|h| !h.is_empty())
        .take(20)
        .collect();

    for (idx, sc) in project.scenes.iter_mut().enumerate() {
        sc.index = idx;
        sc.role = sc.role.trim().to_string();
        if sc.role.is_empty() {
            sc.role = if idx == 0 {
                "hook".to_string()
            } else {
                "body".to_string()
            };
        }
        sc.duration_sec = sc.duration_sec.clamp(2, 60);
        sc.narration = sc.narration.trim().to_string();
        sc.audio_mode = normalize_audio_mode(&sc.audio_mode);
        sc.audio_prompt = sc.audio_prompt.trim().to_string();
        sc.on_screen_text = sc.on_screen_text.trim().to_string();
        sc.camera_motion = sc.camera_motion.trim().to_string();
        sc.visual_prompt = sc.visual_prompt.trim().to_string();
        sc.first_frame_prompt = sc.first_frame_prompt.trim().to_string();
        if sc.first_frame_prompt.is_empty() && !sc.visual_prompt.is_empty() {
            sc.first_frame_prompt = format!(
                "{}, opening keyframe still shot, no text, no watermark",
                sc.visual_prompt
            );
        }
        sc.storyboard_beats = std::mem::take(&mut sc.storyboard_beats)
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(24)
            .collect();
        sc.storyboard_sheet_path = sc
            .storyboard_sheet_path
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        sc.transition_from_prev = normalize_scene_transition(&sc.transition_from_prev);
        let dedup_names = |list: Vec<String>| -> Vec<String> {
            let mut seen = std::collections::HashSet::new();
            list.into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && seen.insert(s.to_lowercase()))
                .collect()
        };
        sc.characters = dedup_names(std::mem::take(&mut sc.characters));
        sc.backgrounds = dedup_names(std::mem::take(&mut sc.backgrounds));
        sc.character_state = sc.character_state.trim().to_string();
        sc.ref_image_path = sc
            .ref_image_path
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if sc.status.trim().is_empty() {
            sc.status = if sc.video_path.is_some() {
                "done".to_string()
            } else {
                "planned".to_string()
            };
        }
    }

    if project.created_at == 0 {
        project.created_at = now;
    }
    project.updated_at = now;
    project
}

pub fn upsert_shorts_project_in(
    path: &Path,
    project: ShortsProject,
) -> Result<ShortsProject, String> {
    let cleaned = sanitize_shorts_project(project);
    let mut items = load_shorts_projects_from(path)?;
    if let Some(existing) = items.iter_mut().find(|p| p.id == cleaned.id) {
        let preserved_created = existing.created_at;
        *existing = cleaned.clone();
        if preserved_created > 0 {
            existing.created_at = preserved_created;
        }
    } else {
        items.push(cleaned.clone());
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_shorts_projects_to(path, &items)?;
    Ok(cleaned)
}

pub fn delete_shorts_project_in(
    path: &Path,
    videos_root: &Path,
    id: &str,
) -> Result<Vec<ShortsProject>, String> {
    let mut items = load_shorts_projects_from(path)?;
    items.retain(|p| p.id != id);
    save_shorts_projects_to(path, &items)?;
    let safe_dir = videos_root.join(crate::business::sanitize_business_id(id));
    if safe_dir.exists() {
        let _ = std::fs::remove_dir_all(&safe_dir);
    }
    Ok(items)
}

pub fn set_shorts_confirmed_in(
    path: &Path,
    project_id: &str,
    confirmed: bool,
) -> Result<ShortsProject, String> {
    let mut items = load_shorts_projects_from(path)?;
    let Some(target) = items.iter_mut().find(|p| p.id == project_id.trim()) else {
        return Err("쇼츠 프로젝트를 찾을 수 없습니다.".to_string());
    };
    target.confirmed = confirmed;
    target.updated_at = now_epoch_ms();
    let updated = target.clone();
    save_shorts_projects_to(path, &items)?;
    Ok(updated)
}

pub fn record_shorts_upload_in(
    path: &Path,
    project_id: &str,
    mut record: ShortsUploadRecord,
) -> Result<ShortsProject, String> {
    let mut items = load_shorts_projects_from(path)?;
    let Some(target) = items.iter_mut().find(|p| p.id == project_id.trim()) else {
        return Err("쇼츠 프로젝트를 찾을 수 없습니다.".to_string());
    };
    record.platform = record.platform.trim().to_ascii_lowercase();
    if record.uploaded_at == 0 {
        record.uploaded_at = now_epoch_ms() as i64;
    }
    target.uploads.push(record);
    target.updated_at = now_epoch_ms();
    let updated = target.clone();
    save_shorts_projects_to(path, &items)?;
    Ok(updated)
}

pub fn format_shorts_caption_with_hashtags(project: &ShortsProject) -> String {
    let body = project.caption.trim();
    let tags: Vec<String> = project
        .hashtags
        .iter()
        .map(|h| h.trim().trim_start_matches('#').trim())
        .filter(|h| !h.is_empty())
        .map(|h| format!("#{}", h.replace(' ', "")))
        .collect();
    match (body.is_empty(), tags.is_empty()) {
        (true, true) => project.title.trim().to_string(),
        (false, true) => body.to_string(),
        (true, false) => tags.join(" "),
        (false, false) => format!("{}\n\n{}", body, tags.join(" ")),
    }
}

pub fn collect_shorts_video_paths(project: &ShortsProject) -> Vec<String> {
    if let Some(rendered) = project.rendered_video_path.as_deref() {
        let trimmed = rendered.trim();
        if !trimmed.is_empty() && Path::new(trimmed).is_file() {
            return vec![trimmed.to_string()];
        }
    }
    let mut scenes: Vec<&ShortsScene> = project.scenes.iter().collect();
    scenes.sort_by_key(|s| s.index);
    scenes
        .into_iter()
        .filter_map(|s| s.video_path.as_deref())
        .map(str::trim)
        .filter(|p| !p.is_empty() && Path::new(p).is_file())
        .map(str::to_string)
        .collect()
}

// ---------- AI Shorts Planning (agy CLI text model) ----------

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

pub fn build_shorts_plan_prompt(req: &PlanShortsRequest) -> String {
    let scene_count = req.scene_count.clamp(1, 12);
    let video_format = normalize_video_format(&req.video_format, scene_count);
    let is_long = video_format == "long";
    let ratio = normalize_video_aspect_ratio(&req.aspect_ratio);
    let dur = req.duration_sec.clamp(2, 60);
    let total_dur = scene_count as u32 * dur;
    let ratio_framing = match ratio.as_str() {
        "16:9" => "Widescreen 16:9",
        "1:1" => "Square 1:1",
        _ => "Vertical 9:16",
    };

    let intro = if is_long {
        format!(
            "당신은 완성도 높은 장편 스토리보드 영상(유튜브 장편 · 브랜드 필름 · 다큐/스토리 영상) 전문 감독이자 카피라이터입니다.\n\
             아래 주제를 바탕으로 스토리보드 1개당 독립 영상 클립 1개로 생성·병합할 수 있는 {scene_count}개 씬(총 약 {total_dur}초) 구성의 장편 영상 기획안을 JSON으로 작성하세요.\n\n",
            scene_count = scene_count,
            total_dur = total_dur
        )
    } else {
        format!(
            "당신은 바이럴 영상(YouTube Shorts / Instagram Reels / TikTok / 브랜드 영상) 전문 감독이자 카피라이터입니다.\n\
             아래 주제를 바탕으로 Kie.ai AI 영상 생성 모델이 바로 렌더링할 수 있는 {scene_count}개 씬 구성의 영상 기획안을 JSON으로 작성하세요.\n\n",
            scene_count = scene_count
        )
    };

    let mut prompt = format!(
        "{intro}\
         [입력 정보]\n\
         - 포맷: {format_label}\n\
         - 주제: {topic}\n\
         - 비율: {ratio}\n\
         - 씬 개수: {scene_count}개 (각 클립 약 {dur}초, 총 예상 약 {total_dur}초)\n\
         - 오디오 포함 여부: {audio}\n",
        intro = intro,
        format_label = if is_long {
            "장편 스토리보드 영상 (멀티 씬 순차 병합)"
        } else {
            "숏폼 영상"
        },
        scene_count = scene_count,
        topic = req.topic.trim(),
        ratio = ratio,
        dur = dur,
        total_dur = total_dur,
        audio = if req.with_audio {
            "포함 (배경음/효과음/자연스러운 분위기 묘사 포함)"
        } else {
            "무음 (시각적 모션 중심)"
        }
    );

    if let Some(inst) = req
        .instructions
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        prompt.push_str(&format!("- 추가 지시사항: {}\n", inst));
    }

    if req.parent_project_id.is_some() || req.part_number.unwrap_or(1) > 1 {
        let ep_num = req.part_number.unwrap_or(2).max(2);
        let st = req
            .series_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("시리즈");
        prompt.push_str(&format!(
            "\n[후속편 이어쓰기 모드 — {} / {}화 · 캐릭터 외모·의상·음성·세계관 절대 유지]\n\
             - 이전 화 사건 직후로 자연스럽게 이어지는 후속 에피소드로 구성하세요.\n\
             - 등장인물 이름·얼굴·나이·헤어스타일·의상·배경·조명·음성 톤은 **절대 변경하지 마세요**.\n",
            st, ep_num
        ));
        if let Some(recap) = req
            .sequel_recap
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            prompt.push_str(&format!("- 이전 화 줄거리 요약:\n{}\n", recap));
        }
        if let Some(bible) = req
            .inherited_style_direction
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            prompt.push_str(&format!(
                "- 계승된 스타일·캐릭터 고정 시트 (반드시 `style_direction`과 모든 씬 프롬프트에 그대로 유지): {}\n",
                bible
            ));
        }
        if !req.character_bibles.is_empty() {
            prompt.push_str("- 계승된 캐릭터 바이블 (헤어·의상이 동일한 복귀 인물은 **정확히 같은 name**을 `character_bibles`와 씬의 `characters`에 그대로 재사용하세요. 단, **헤어스타일이나 의상이 변경되는 경우**에는 반드시 `<기존이름>_<새착장/헤어>` 형식의 새 항목 — 예: `민수_겨울코트`, `지영_올림머리` — 을 추가하고 완성된 새 헤어·의상을 상세 영어로 작성한 뒤 해당 씬의 `characters`에 새 이름을 적으세요!):\n");
            for cb in &req.character_bibles {
                prompt.push_str(&format!("  · {}: {}\n", cb.name.trim(), cb.prompt.trim()));
            }
        }
        if !req.background_bibles.is_empty() {
            prompt.push_str("- 계승된 배경 바이블 (동일 공간은 **정확히 같은 name**을 재사용하고, 새로운 장소가 등장하면 화풍·색감 톤을 유지하는 새 배경 항목을 추가하세요):\n");
            for bb in &req.background_bibles {
                prompt.push_str(&format!("  · {}: {}\n", bb.name.trim(), bb.prompt.trim()));
            }
        }
        if !req.voice_refs.is_empty() {
            prompt.push_str("- 계승된 캐릭터 보이스 캐스팅 (화자명과 영문 보이스 묘사를 `audio_prompt`에 동일하게 유지):\n");
            for vr in &req.voice_refs {
                let d = if vr.description.trim().is_empty() {
                    "keep identical voice from previous episode"
                } else {
                    vr.description.trim()
                };
                prompt.push_str(&format!("  · {}: {}\n", vr.speaker.trim(), d));
            }
        }
    }

    if let Some(biz) = req.business_context.as_ref() {
        let name = biz.name.trim();
        let category = biz.category.trim();
        let desc = biz.description.trim();
        if !name.is_empty() || !desc.is_empty() {
            prompt.push_str("\n[업체 기초자료 — 반드시 적극 반영]\n");
            if !name.is_empty() {
                prompt.push_str(&format!("- 업체명: {}\n", name));
            }
            if !category.is_empty() {
                prompt.push_str(&format!("- 업종: {}\n", category));
            }
            if !desc.is_empty() {
                prompt.push_str(&format!("- 상세 소개:\n{}\n", desc));
            }
            if !biz.ref_images.is_empty() {
                prompt.push_str("- 참고 사진:\n");
                for img in &biz.ref_images {
                    let lbl = if img.label.trim().is_empty() {
                        "업체 참고 사진"
                    } else {
                        img.label.trim()
                    };
                    prompt.push_str(&format!("  · 참고 사진 {}: {}\n", img.index, lbl));
                }
            }
            prompt.push_str(
                "위 업체 기초자료의 사실을 바탕으로 제목(title), 첫 2초 후킹(hook_line), 화면 자막(on_screen_text), 내레이션(narration), 영문 visual_prompt, 캡션(caption), 해시태그(hashtags)에 업체명·업종·핵심 강점·대표 상품/공간 분위기를 구체적으로 반영하세요. 자료에 없는 가격·영업시간·주소 등은 지어내지 마세요.\n",
            );
        }
    }

    if !req.quality_directives.is_empty() {
        prompt.push_str("\n[반드시 반영할 SNS 품질 개선 지침]\n");
        for (i, line) in req.quality_directives.iter().take(8).enumerate() {
            prompt.push_str(&format!("{}. {}\n", i + 1, line.trim()));
        }
    }

    let narr_budget = match dur {
        0..=5 => "공백 포함 15~22자",
        6..=8 => "공백 포함 25~36자",
        9..=11 => "공백 포함 35~46자",
        12..=15 => "공백 포함 50~68자",
        16..=20 => "공백 포함 70~95자",
        21..=30 => "공백 포함 100~140자",
        31..=45 => "공백 포함 150~210자",
        _ => "공백 포함 210~280자",
    };

    let structure_rule = if is_long {
        format!(
            "6. **장편 스토리보드 구성 및 연속성**:\n\
                - 스토리보드 1개(`scenes[i]`)는 최종 영상의 독립 클립 1개입니다. 전체 {scene_count}개 씬이 하나의 이야기로 자연스럽게 이어지게 구성하세요.\n\
                - 역할(`role`)은 서사 흐름에 맞게 배분하세요: `hook` → `setup` → `body`/`detail` → `climax` → `ending` 또는 `cta`.\n\
                - `style_direction`에 화풍·조명·색감·카메라 톤을 고정해 모든 씬에서 일관성을 유지하세요.\n",
            scene_count = scene_count
        )
    } else {
        "6. 첫 씬(role: \"hook\")은 첫 2초 안에 시선을 끄는 명확한 시각적 훅으로 설계하세요.\n".to_string()
    };

    prompt.push_str(&format!(
        r#"
중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 호출하지 말고 아래 입력 정보만으로 즉시 JSON만 작성하세요.

[작성 규칙]
1. **`storyboard_beats` (핵심 · 시간순 연출 콘티, 영어 배열 — 최대 24컷)**:
   - 씬의 핵심 설계도입니다. 컷 수는 씬 길이와 사건 밀도에 맞게 자연스럽게 정하세요 (예: 5~6초 → 4~6컷, 8~10초 → 6~8컷, 12~20초 → 8~12컷, 중복·채우기용 컷 금지).
   - **엄격한 시간순 인과 전개**: 첫 컷은 씬의 시작 순간(직전 씬이 `"continuous"`면 마지막 컷 직후 동작, `"cut"`이면 새 구도)이고, 각 다음 컷은 시간·동작·감정이 앞으로 진행되며 `narration`/`dialogue` 순서와 맞아야 합니다. 마지막 컷은 씬을 마무리하거나 다음 씬으로 자연스럽게 넘기세요.
   - 각 컷은 간결한 **긍정형 영어 1~2문장**으로 적고, 시간 태그(`[0.0-1.5s]`)나 라벨(`Beat 1:`)은 붙이지 마세요:
     * 샷 사이즈·카메라 앵글 (wide, medium, close-up, OTS, low-angle, high-angle, POV 등 서사 리듬에 맞게 자연스럽게 변화)
     * 그 컷에 실제로 보이는 인물은 반드시 `character_bibles.name`의 정확한 이름과 짧은 외형/역할 힌트를 함께 명시 (예: `민수 (young man)`, `지영 (woman)` — 익명 표현만 쓰지 말 것; 영상 생성 시 각 캐릭터의 레퍼런스 이미지 태그에 자동 바인딩됩니다)
     * 역동적인 신체 동작·자세·제스처·표정의 정점 순간
2. **`visual_prompt` (씬 전체 시각·톤 앵커, 영어)**:
   - 1~2개의 간결한 긍정형 영어 문장으로 씬 전체의 공간, 조명, 색감, 질감, 분위기, 촬영 스타일만 묘사하세요. 개별 컷은 `storyboard_beats`에 있으므로 여기서 반복하지 말고, 마지막에 `no text, no watermark`를 붙이세요.
3. **비주얼 바이블 & 씬 연속성**:
   - `character_bibles`: 등장인물마다 1개 항목씩 작성하세요. `name`은 짧은 이름(예: `민수`), 같은 화에서 헤어·의상이 바뀌면 `<이름>_<착장/헤어명>` 변형 항목을 추가하세요. `prompt`는 아래 4가지를 순서대로 상세한 영어로 적으세요 (실존 인물·연예인·브랜드 이름 금지):
     * Face: 나이대·성별·인종·얼굴형·눈·눈썹·코·입술·피부 톤·점/주근깨/흉터
     * Hair: **완성된 헤어스타일** (길이·색·질감·앞머리·가르마·볼륨·묶은 모양·뒤에서 본 모양)
     * Expression: 캐릭터 성격이 드러나는 은은한 표정(무표정 기본 금지 — 시트 표정이 영상 연기로 이어집니다). 앞니 벌어짐·금니·교정기 등 치아/입 디테일이 있으면 반드시 **slightly parted lips**를 명시하세요
     * Outfit: **완성된 전체 의상** (아우터/상의·하의·신발·액세서리의 종류·색·소재·핏과 앞·옆·뒤에서 보이는 지퍼/주머니/무늬 디테일) 및 맨손/손가락 가시성
     * `keep_head_in_turnaround`(선택 bool): 뒤통수·특수 헤어/모자 디테일이 핵심일 때만 `true`, 기본값은 `false`(전신 턴어라운드에서 머리를 크롭해 얼굴 해상도를 유지).
   - `background_bibles`: 주요 공간을 **인물이 없는 빈 공간(empty, zero people)** 기준으로 1개 이상 상세한 영어로 작성하세요.
   - 각 씬에는 아래 필드를 포함하세요:
     * `transition_from_prev`: 직전 씬 마지막 순간에서 컷 없이 바로 이어지면 `"continuous"`, 시간 경과·장소 이동·새 앵글이면 `"cut"`. (`"cut"` 씬은 직전 씬과 다른 구도·동선으로 다양하게 연출하세요.)
     * `characters`: 이 씬 화면에 실제 등장하는 `character_bibles.name` 목록만.
     * `backgrounds`: 이 씬이 속한 `background_bibles.name` 목록.
     * `character_state`: 씬 전체에 공통인 물리적 컨디션·조명 톤만 짧게 영어로 작성하세요 (개별 포즈·행동·손에 든 소품은 `storyboard_beats`에만 적으세요).
     * `first_frame_prompt`(선택, 영어): 씬 첫 순간을 요약한 짧은 힌트. `image_guidance`(한국어): 씬 핵심 구성을 한 줄로 요약.
4. `on_screen_text`: 리모션(Remotion) 에디터 자막용. 줄바꿈(`\n`)으로 1~2줄(총 12~26자 내외).
5. **오디오 연출 (`audio_mode` & `audio_prompt`)**: 주제와 분위기에 맞게 씬마다 선택하세요.
   - `"narration"`: `narration`에 한국어 해설({narr_budget}), `audio_prompt`에 `Voice: <gender/age, timbre, emotion, pace>; Background: <ambient soundscape>`.
   - `"dialogue"`: `narration`에 `화자: 대사` 줄바꿈 형식, `audio_prompt`에 `Speakers: <name>=<voice desc> | ...; Background: <ambient soundscape>`. 멀티 씬에서 동일 화자 보이스를 일관되게 유지하세요.
   - `"sfx_only"`: `narration`은 `""`, `audio_prompt`에 `Soundscape: <English SFX/ambience/music mood>`.
   - `"silent"`: `narration`, `audio_prompt` 모두 `""`.
   - `audio_prompt`는 반드시 영어로 쓰고 숨소리·떨림·말 속도·공간 울림 등 보이스 액팅 디테일을 장면에 맞게 구체적으로 적으세요.
{structure_rule}7. `title`, `hook_line`, `caption`, `narration`, `on_screen_text`, `hashtags`는 자연스러운 한국어로 작성하세요.
8. `scenes` 배열은 정확히 {scene_count}개 항목을 포함하세요.
9. 아래 JSON 객체 1개만 출력하고 다른 설명이나 마크다운 문구는 넣지 마세요.

{{
  "title": "영상 프로젝트 제목",
  "hook_line": "첫 2초 후킹 한 줄",
  "style_direction": "전체 영상 화풍·조명·색감·카메라 톤 요약 (English)",
  "character_bibles": [
    {{
      "name": "인물1",
      "prompt": "Face: age, gender, ethnicity, face shape, eyes, brows, nose, lips, skin tone, marks; Hair: length, color, texture, bangs, part, back shape; Expression: subtle personality expression (slightly parted lips if teeth details); Outfit: top/outerwear, bottoms, shoes, accessories with front/side/back details, visible bare hands (English, no celebrity/brand names)",
      "keep_head_in_turnaround": false
    }}
  ],
  "background_bibles": [
    {{
      "name": "배경1",
      "prompt": "Multi-panel empty environment collage showing key angles of the location, materials, lighting, color palette, zero people"
    }}
  ],
  "caption": "유튜브/인스타/틱톡 업로드용 본문 캡션 (줄바꿈 포함)",
  "hashtags": ["영상", "키워드1", "키워드2", "키워드3"],
  "scenes": [
    {{
      "index": 0,
      "role": "hook",
      "duration_sec": {dur},
      "transition_from_prev": "cut",
      "characters": ["인물1"],
      "backgrounds": ["배경1"],
      "character_state": "Brief scene-wide physical condition and lighting tone only (English)",
      "audio_mode": "narration|dialogue|sfx_only|silent",
      "narration": "narration은 해설({narr_budget}), dialogue는 '화자: 대사' 줄바꿈, sfx_only/silent는 빈 문자열",
      "audio_prompt": "English audio direction matching audio_mode (Voice:/Speakers:/Soundscape: + Background:)",
      "on_screen_text": "첫 줄 자막\n둘째 줄 자막",
      "camera_motion": "예: 슬로우 푸시인 / 패닝",
      "image_guidance": "이 씬의 핵심 장면 구성 한 줄 요약(한국어)",
      "first_frame_prompt": "{ratio_framing} opening shot summary matching the first storyboard beat",
      "storyboard_beats": [
        "Wide establishing shot introducing the subject inside the main setting",
        "Medium shot showing the key physical action moving the moment forward",
        "Close-up reaction shot capturing the emotional peak or handoff to the next scene"
      ],
      "visual_prompt": "{ratio_framing} cinematic scene-wide visual anchor covering setting, lighting, palette, texture, and mood, no text, no watermark"
    }}
  ]
}}"#,
        scene_count = scene_count,
        dur = dur,
        narr_budget = narr_budget,
        ratio_framing = ratio_framing,
        structure_rule = structure_rule
    ));

    prompt
}

pub fn parse_shorts_plan_json(raw: &str, req: &PlanShortsRequest) -> Result<ShortsProject, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|AI 영상 기획 응답이 비어 있습니다. 다시 시도해 주세요.".to_string());
    }

    let outer_slice = extract_json_object(trimmed).ok_or_else(|| {
        let snippet: String = trimmed.chars().take(400).collect();
        format!(
            "PARSE_ERROR|AI 영상 기획 응답에서 JSON 형식을 찾지 못했습니다. 다시 시도해 주세요.|{}",
            snippet
        )
    })?;

    let val: Value = if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(outer_slice) {
        if let Some(err) = env.error {
            return Err(classify_cli_failure(None, &err.to_string(), ""));
        }
        if env.status.as_deref() == Some("ERROR") && env.response.is_none() {
            return Err(classify_cli_failure(None, outer_slice, ""));
        }
        if let Some(inner) = env.response {
            let stripped = strip_code_fences(inner.trim());
            let inner_slice = extract_json_object(stripped).ok_or_else(|| {
                let snippet: String = inner.trim().chars().take(400).collect();
                format!(
                    "PARSE_ERROR|AI 쇼츠 기획 내부 JSON을 파싱하지 못했습니다. 다시 시도해 주세요.|{}",
                    snippet
                )
            })?;
            serde_json::from_str(inner_slice).map_err(|e| {
                format!(
                    "PARSE_ERROR|AI 쇼츠 기획 응답 JSON 파싱에 실패했습니다.|{}: {}",
                    e,
                    inner_slice.chars().take(400).collect::<String>()
                )
            })?
        } else {
            serde_json::from_str(outer_slice).map_err(|e| {
                format!(
                    "PARSE_ERROR|AI 쇼츠 기획 응답 JSON 파싱에 실패했습니다.|{}: {}",
                    e,
                    outer_slice.chars().take(400).collect::<String>()
                )
            })?
        }
    } else {
        serde_json::from_str(outer_slice).map_err(|e| {
            format!(
                "PARSE_ERROR|AI 쇼츠 기획 응답 JSON 파싱에 실패했습니다.|{}: {}",
                e,
                outer_slice.chars().take(400).collect::<String>()
            )
        })?
    };

    let now = now_epoch_ms();
    let title = val
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| req.topic.trim().chars().take(48).collect());
    let hook_line = val
        .get("hook_line")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let style_direction = val
        .get("style_direction")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let caption = val
        .get("caption")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let hashtags: Vec<String> = val
        .get("hashtags")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().trim_start_matches('#').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let default_ref = req
        .ref_image_path
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let parse_bible_arr = |key: &str, inherited: &[ShortsVisualBibleItem]| -> Vec<ShortsVisualBibleItem> {
        let mut out: Vec<ShortsVisualBibleItem> = val
            .get(key)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let name = item.get("name").and_then(Value::as_str)?.trim().to_string();
                        if name.is_empty() {
                            return None;
                        }
                        let prompt = item
                            .get("prompt")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        let matched_inherited = inherited
                            .iter()
                            .find(|h| h.name.trim().eq_ignore_ascii_case(&name));
                        let kept_path = matched_inherited
                            .and_then(|h| h.path.as_deref())
                            .map(str::trim)
                            .filter(|p| !p.is_empty() && Path::new(p).is_file())
                            .map(str::to_string);
                        let kept_source_ref = matched_inherited
                            .and_then(|h| h.source_ref_path.as_deref())
                            .map(str::trim)
                            .filter(|p| !p.is_empty() && Path::new(p).is_file())
                            .map(str::to_string);
                        let keep_head_in_turnaround = item
                            .get("keep_head_in_turnaround")
                            .and_then(Value::as_bool)
                            .unwrap_or_else(|| {
                                matched_inherited
                                    .map(|h| h.keep_head_in_turnaround)
                                    .unwrap_or(false)
                            });
                        let merged_prompt = if !prompt.is_empty() {
                            prompt
                        } else {
                            matched_inherited
                                .map(|h| h.prompt.clone())
                                .unwrap_or_default()
                        };
                        Some(ShortsVisualBibleItem {
                            name,
                            prompt: merged_prompt,
                            path: kept_path,
                            keep_head_in_turnaround,
                            source_ref_path: kept_source_ref,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        if out.is_empty() && !inherited.is_empty() {
            out = inherited.to_vec();
        }
        out
    };
    let mut character_bibles = parse_bible_arr("character_bibles", &req.character_bibles);
    let mut background_bibles = parse_bible_arr("background_bibles", &req.background_bibles);

    let parse_str_vec = |item: &Value, key: &str| -> Vec<String> {
        item.get(key)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };

    let scenes: Vec<ShortsScene> = val
        .get("scenes")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(i, item)| {
                    let vp = item
                        .get("visual_prompt")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    ShortsScene {
                        index: i,
                        role: item
                            .get("role")
                            .and_then(Value::as_str)
                            .unwrap_or(if i == 0 { "hook" } else { "body" })
                            .trim()
                            .to_string(),
                        duration_sec: item
                            .get("duration_sec")
                            .and_then(Value::as_u64)
                            .map(|v| (v as u32).clamp(2, 60))
                            .unwrap_or(req.duration_sec.clamp(2, 60)),
                        narration: item
                            .get("narration")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        audio_mode: item
                            .get("audio_mode")
                            .and_then(Value::as_str)
                            .map(normalize_audio_mode)
                            .unwrap_or_else(|| "auto".to_string()),
                        audio_prompt: item
                            .get("audio_prompt")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        on_screen_text: item
                            .get("on_screen_text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        camera_motion: item
                            .get("camera_motion")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        visual_prompt: vp.clone(),
                        ref_image_path: if i == 0 { default_ref.clone() } else { None },
                        image_guidance: item
                            .get("image_guidance")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        first_frame_prompt: {
                            let ffp = item
                                .get("first_frame_prompt")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            if !ffp.is_empty() {
                                ffp
                            } else if !vp.is_empty() {
                                format!("{}, opening keyframe still shot, no text, no watermark", vp)
                            } else {
                                String::new()
                            }
                        },
                        storyboard_beats: parse_str_vec(item, "storyboard_beats")
                            .into_iter()
                            .take(24)
                            .collect(),
                        storyboard_sheet_path: None,
                        transition_from_prev: item
                            .get("transition_from_prev")
                            .and_then(Value::as_str)
                            .map(normalize_scene_transition)
                            .unwrap_or_else(|| "cut".to_string()),
                        characters: parse_str_vec(item, "characters"),
                        backgrounds: parse_str_vec(item, "backgrounds"),
                        character_state: item
                            .get("character_state")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        audio_path: None,
                        audio_url: None,
                        raw_video_path: None,
                        video_path: None,
                        video_url: None,
                        model: None,
                        task_id: None,
                        status: "planned".to_string(),
                        error_message: None,
                        trim_start_sec: 0.0,
                        trim_end_sec: 0.0,
                        subtitle_cues: Vec::new(),
                    }
                })
                .filter(|sc| !sc.visual_prompt.is_empty())
                .collect()
        })
        .unwrap_or_default();

    // Retain any inherited bibles still referenced by scenes
    let retain_inherited = |target: &mut Vec<ShortsVisualBibleItem>, inherited: &[ShortsVisualBibleItem], is_char: bool| {
        for h in inherited {
            let exists = target.iter().any(|t| t.name.eq_ignore_ascii_case(&h.name));
            if exists {
                continue;
            }
            let referenced = scenes.iter().any(|sc| {
                let list = if is_char { &sc.characters } else { &sc.backgrounds };
                list.iter().any(|n| n.eq_ignore_ascii_case(&h.name))
            });
            if referenced {
                target.push(h.clone());
            }
        }
    };
    retain_inherited(&mut character_bibles, &req.character_bibles, true);
    retain_inherited(&mut background_bibles, &req.background_bibles, false);

    if scenes.is_empty() {
        return Err(format!(
            "PARSE_ERROR|AI 영상 기획 응답에서 씬(scenes) 정보를 찾지 못했습니다. 다시 시도해 주세요.|{}",
            raw.chars().take(400).collect::<String>()
        ));
    }

    let resolved_format = normalize_video_format(&req.video_format, scenes.len());
    let resolved_id = req
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("shorts_{}", now));
    let inherited_style = req
        .inherited_style_direction
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    let final_style = if inherited_style.is_empty() {
        style_direction
    } else if style_direction.is_empty() {
        inherited_style.to_string()
    } else if style_direction.contains(inherited_style) {
        style_direction
    } else {
        format!("{} | {}", inherited_style, style_direction)
    };
    let part_num = req.part_number.unwrap_or(1).max(1);
    let total_parts = req.total_parts.unwrap_or(part_num).max(part_num);

    Ok(sanitize_shorts_project(ShortsProject {
        id: resolved_id,
        title,
        topic: req.topic.trim().to_string(),
        video_format: resolved_format,
        aspect_ratio: normalize_video_aspect_ratio(&req.aspect_ratio),
        model: if req.model.trim().is_empty() {
            DEFAULT_SHORTS_MODEL.to_string()
        } else {
            req.model.trim().to_string()
        },
        resolution: normalize_video_resolution(&req.resolution, &req.model),
        duration_sec: req.duration_sec.clamp(2, 60),
        with_audio: req.with_audio,
        business_id: req.business_id.clone(),
        image_provider: req.image_provider.clone(),
        image_model: req.image_model.clone(),
        hook_line,
        caption,
        hashtags,
        style_direction: final_style,
        series_id: req.series_id.clone(),
        series_title: req.series_title.clone(),
        part_number: part_num,
        total_parts,
        parent_project_id: req.parent_project_id.clone(),
        sequel_recap: req.sequel_recap.clone().unwrap_or_default(),
        visual_anchors: req.visual_anchors.clone(),
        character_bibles,
        background_bibles,
        voice_refs: req.voice_refs.clone(),
        scenes,
        remotion_config: Some(RemotionEditorConfig::default()),
        rendered_video_path: None,
        confirmed: false,
        uploads: Vec::new(),
        created_at: now,
        updated_at: now,
    }))
}

pub async fn plan_shorts_project(
    agy_path: &str,
    req: &PlanShortsRequest,
) -> Result<ShortsProject, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|영상 주제를 입력해 주세요.".to_string());
    }
    let prompt = build_shorts_plan_prompt(req);
    let work_dir = env_check::app_data_dir();
    let _ = std::fs::create_dir_all(&work_dir);
    let timeout_secs =
        if req.scene_count >= 5 || req.video_format.trim().eq_ignore_ascii_case("long") {
            180
        } else {
            120
        };
    let timeout_msg = format!(
        "TIMEOUT|AI 영상 기획 시간이 초과되었습니다 ({}초).",
        timeout_secs
    );
    let raw = run_ai_prompt(
        agy_path,
        &prompt,
        req.text_model.as_deref(),
        &work_dir,
        timeout_secs,
        &timeout_msg,
        false,
    )
    .await?;
    parse_shorts_plan_json(&raw, req)
}

// ---------- Kie.ai Video Generation Engine (Kie.ai exclusive) ----------

fn build_video_http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("BlogPosterClient/0.5")
        .build()
        .map_err(|e| format!("NETWORK_ERROR|HTTP 클라이언트 초기화 실패.|{}", e))
}

const KIE_VIDEO_POLL_INTERVAL_SECS: u64 = 4;
const KIE_VIDEO_POLL_TIMEOUT_SECS: u64 = 1800; // 30분 안전 타임아웃 (실패는 Kie.ai 에러 코드로 즉시 중단)
const KIE_VIDEO_POLL_MAX_TRANSIENT_ERRORS: u32 = 5;

#[derive(Debug, PartialEq, Eq)]
enum KiePollOutcome {
    Pending(String),
    Success,
    Failed(String),
}

fn extract_kie_fail_code(val: &Value) -> Option<String> {
    let raw = val
        .pointer("/data/failCode")
        .or_else(|| val.get("failCode"))?;
    let s = match raw {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    if s.is_empty() || s == "0" || s == "200" {
        None
    } else {
        Some(s)
    }
}

fn evaluate_kie_video_poll_response(poll_json: &Value, raw_body: &str) -> KiePollOutcome {
    let outer_code = poll_json.get("code").and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
    });
    if let Some(code) = outer_code {
        if code != 200 {
            let msg = poll_json
                .get("msg")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("알 수 없는 오류");
            let err = match code {
                401 => format!(
                    "INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다 (code 401): {}|{}",
                    msg, raw_body
                ),
                402 => format!(
                    "INSUFFICIENT_BALANCE|Kie.ai 크레딧이 부족합니다 (code 402): {}|{}",
                    msg, raw_body
                ),
                429 => format!(
                    "QUOTA_EXCEEDED|Kie.ai 요청 한도에 도달했습니다 (code 429): {}|{}",
                    msg, raw_body
                ),
                _ => format!(
                    "VIDEO_GEN_ERROR|Kie.ai 영상 상태 조회 오류 (code {}): {}|{}",
                    code, msg, raw_body
                ),
            };
            return KiePollOutcome::Failed(err);
        }
    }

    let state_str = poll_json
        .pointer("/data/state")
        .and_then(Value::as_str)
        .or_else(|| poll_json.get("state").and_then(Value::as_str))
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if matches!(state_str.as_str(), "success" | "completed" | "done") {
        return KiePollOutcome::Success;
    }

    let fail_code = extract_kie_fail_code(poll_json);
    let fail_msg = poll_json
        .pointer("/data/failMsg")
        .or_else(|| poll_json.get("failMsg"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let is_fail_state = matches!(
        state_str.as_str(),
        "fail" | "failed" | "error" | "canceled" | "cancelled" | "timeout" | "rejected"
    );

    if is_fail_state || fail_code.is_some() || fail_msg.is_some() {
        let detail = match (fail_code.as_deref(), fail_msg) {
            (Some(c), Some(m)) => format!("(code {}) {}", c, m),
            (Some(c), None) => format!("code {}", c),
            (None, Some(m)) => m.to_string(),
            (None, None) => "알 수 없는 오류".to_string(),
        };
        let prefix = match fail_code.as_deref() {
            Some("401") => "INVALID_API_KEY",
            Some("402") => "INSUFFICIENT_BALANCE",
            Some("429") => "QUOTA_EXCEEDED",
            _ => "VIDEO_GEN_ERROR",
        };
        return KiePollOutcome::Failed(format!(
            "{}|Kie.ai 영상 생성 실패: {}|{}",
            prefix, detail, raw_body
        ));
    }

    KiePollOutcome::Pending(state_str)
}

async fn submit_and_poll_kie_video_task(
    client: &reqwest::Client,
    api_key: &str,
    payload: &Value,
    dest_path: &Path,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<(String, String), String> {
    let create_url = format!("{}/api/v1/jobs/createTask", KIE_BASE_URL);
    let resp = client
        .post(&create_url)
        .bearer_auth(api_key)
        .header("Content-Type", "application/json")
        .json(payload)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai 영상 생성 요청 실패.|{}", e))?;

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 {
        return Err(
            "INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다. API 설정에서 확인해 주세요."
                .to_string(),
        );
    }
    if status.as_u16() == 402 {
        return Err(
            "INSUFFICIENT_BALANCE|Kie.ai 크레딧이 부족합니다. 충전 후 다시 시도해 주세요."
                .to_string(),
        );
    }
    if status.as_u16() == 429 {
        return Err(format!(
            "QUOTA_EXCEEDED|Kie.ai 요청 한도에 도달했습니다.|{}",
            body_text
        ));
    }
    if !status.is_success() {
        return Err(format!(
            "VIDEO_GEN_ERROR|Kie.ai 영상 생성 요청이 거부되었습니다 (HTTP {}).|{}",
            status.as_u16(),
            body_text
        ));
    }

    let submit_json: Value = serde_json::from_str(&body_text).map_err(|e| {
        format!(
            "PARSE_ERROR|Kie.ai 영상 응답 JSON 파싱 실패.|{}: {}",
            e, body_text
        )
    })?;

    let code = submit_json.get("code").and_then(Value::as_i64).unwrap_or(200);
    let msg = submit_json
        .get("msg")
        .and_then(Value::as_str)
        .unwrap_or("");
    if code == 401 {
        return Err(format!(
            "INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다.|{}",
            msg
        ));
    }
    if code == 402 {
        return Err(format!(
            "INSUFFICIENT_BALANCE|Kie.ai 크레딧이 부족합니다.|{}",
            msg
        ));
    }
    if code != 200 {
        return Err(format!(
            "VIDEO_GEN_ERROR|Kie.ai 영상 작업 생성 실패 (code {}): {}|{}",
            code, msg, body_text
        ));
    }

    let task_id = submit_json
        .pointer("/data/taskId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            format!(
                "PARSE_ERROR|Kie.ai 영상 taskId를 받지 못했습니다.|{}",
                body_text
            )
        })?
        .to_string();

    let mut poll_url = url::Url::parse(&format!("{}/api/v1/jobs/recordInfo", KIE_BASE_URL))
        .map_err(|e| format!("VIDEO_GEN_ERROR|폴링 URL 생성 실패.|{}", e))?;
    poll_url.query_pairs_mut().append_pair("taskId", &task_id);

    let started = std::time::Instant::now();
    let deadline = Duration::from_secs(KIE_VIDEO_POLL_TIMEOUT_SECS);
    let mut tick: u64 = 0;
    let mut consecutive_transient_errors: u32 = 0;
    while started.elapsed() < deadline {
        tokio::time::sleep(Duration::from_secs(KIE_VIDEO_POLL_INTERVAL_SECS)).await;
        tick += 1;

        let poll_resp = match client
            .get(poll_url.clone())
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .send()
            .await
        {
            Ok(resp) => resp,
            Err(e) => {
                consecutive_transient_errors += 1;
                if consecutive_transient_errors >= KIE_VIDEO_POLL_MAX_TRANSIENT_ERRORS {
                    return Err(format!("NETWORK_ERROR|Kie.ai 영상 상태 조회 실패.|{}", e));
                }
                continue;
            }
        };

        let p_status = poll_resp.status();
        let p_text = poll_resp.text().await.unwrap_or_default();
        if p_status.as_u16() == 401 {
            return Err(format!(
                "INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다. API 설정에서 확인해 주세요.|{}",
                p_text
            ));
        }
        if p_status.as_u16() == 402 {
            return Err(format!(
                "INSUFFICIENT_BALANCE|Kie.ai 크레딧이 부족합니다. 충전 후 다시 시도해 주세요.|{}",
                p_text
            ));
        }
        if !p_status.is_success() {
            let code_u16 = p_status.as_u16();
            if matches!(code_u16, 429 | 500 | 502 | 503 | 504) {
                consecutive_transient_errors += 1;
                if consecutive_transient_errors >= KIE_VIDEO_POLL_MAX_TRANSIENT_ERRORS {
                    if code_u16 == 429 {
                        return Err(format!(
                            "QUOTA_EXCEEDED|Kie.ai 요청 한도에 도달했습니다 (HTTP 429).|{}",
                            p_text
                        ));
                    }
                    return Err(format!(
                        "VIDEO_GEN_ERROR|Kie.ai 영상 상태 조회 오류 (HTTP {}).|{}",
                        code_u16, p_text
                    ));
                }
                continue;
            }
            return Err(format!(
                "VIDEO_GEN_ERROR|Kie.ai 영상 상태 조회 오류 (HTTP {}).|{}",
                code_u16, p_text
            ));
        }

        let poll_json: Value = serde_json::from_str(&p_text).map_err(|e| {
            format!(
                "PARSE_ERROR|Kie.ai 영상 상태 JSON 파싱 실패.|{}: {}",
                e, p_text
            )
        })?;
        consecutive_transient_errors = 0;

        match evaluate_kie_video_poll_response(&poll_json, &p_text) {
            KiePollOutcome::Success => {
                let urls = parse_kie_video_record_info_urls(&poll_json)?;
                let video_url = urls[0].clone();
                on_progress("생성 완료 · MP4 영상 다운로드 중...");
                download_video_to_path(client, &video_url, dest_path).await?;
                return Ok((task_id, video_url));
            }
            KiePollOutcome::Failed(err) => {
                return Err(err);
            }
            KiePollOutcome::Pending(state_str) => {
                if tick % 3 == 0 {
                    on_progress(&format!(
                        "Kie.ai 영상 렌더링 중... ({}초 / 최대 {}분, 상태: {})",
                        started.elapsed().as_secs(),
                        KIE_VIDEO_POLL_TIMEOUT_SECS / 60,
                        if state_str.is_empty() {
                            "진행 중"
                        } else {
                            state_str.as_str()
                        }
                    ));
                }
            }
        }
    }

    Err(format!(
        "TIMEOUT|Kie.ai 영상 생성 시간이 초과되었습니다 ({}분). 잠시 후 다시 시도해 주세요.",
        KIE_VIDEO_POLL_TIMEOUT_SECS / 60
    ))
}

async fn download_video_to_path(
    _client: &reqwest::Client,
    video_url: &str,
    dest_path: &Path,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("영상 저장 폴더 생성 실패: {}", e))?;
    }
    let dl_client = build_video_http_client(180)?;
    let resp = dl_client
        .get(video_url)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|생성된 MP4 영상 다운로드에 실패했습니다.|{}", e))?;
    if !resp.status().is_success() {
        return Err(format!(
            "NETWORK_ERROR|MP4 영상 다운로드 오류 (HTTP {}).",
            resp.status().as_u16()
        ));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_VIDEO_DOWNLOAD_BYTES {
            return Err("VIDEO_GEN_ERROR|다운로드할 영상 크기가 제한(150MB)을 초과했습니다.".to_string());
        }
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("NETWORK_ERROR|영상 바이트 수신 실패.|{}", e))?;
    if bytes.is_empty() {
        return Err("VIDEO_GEN_ERROR|다운로드된 영상 파일이 비어 있습니다.".to_string());
    }
    if bytes.len() > MAX_VIDEO_DOWNLOAD_BYTES {
        return Err("VIDEO_GEN_ERROR|다운로드된 영상 크기가 제한(150MB)을 초과했습니다.".to_string());
    }
    let tmp = dest_path.with_extension("mp4.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("영상 파일 임시 저장 실패: {}", e))?;
    std::fs::rename(&tmp, dest_path).map_err(|e| format!("영상 파일 저장 실패: {}", e))?;
    Ok(())
}

// ---------- Video Prompt Composition ----------

/// Composes the final prompt sent to Kie.ai video models, including vocal acting cues
/// and live facial micro-expression direction. Subtitles & motion effects are rendered cleanly
/// by the Remotion editor, so `no text, no watermark` is kept to avoid garbled AI Hangul.
pub fn compose_kie_video_prompt(scene: &ShortsScene, with_audio: bool) -> String {
    compose_kie_video_prompt_with_context(scene, with_audio, "", "")
}

fn strip_trailing_watermark_tags(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    loop {
        let trimmed = s.trim_end_matches([' ', ',', ';', '.']);
        let low = trimmed.to_ascii_lowercase();
        if let Some(prefix) = low
            .strip_suffix("no text, no watermark")
            .or_else(|| low.strip_suffix("no watermark, no text"))
            .or_else(|| low.strip_suffix("no watermark"))
            .or_else(|| low.strip_suffix("no text"))
        {
            s = trimmed[..prefix.len()]
                .trim_end_matches([' ', ',', ';', '.'])
                .to_string();
        } else {
            break;
        }
    }
    s
}

pub fn compose_kie_video_prompt_with_context(
    scene: &ShortsScene,
    with_audio: bool,
    style_direction: &str,
    topic: &str,
) -> String {
    let mut prompt = strip_trailing_watermark_tags(&scene.visual_prompt);
    if !prompt.is_empty() && !prompt.ends_with(['.', '!', '?']) {
        prompt.push('.');
    }
    let state = scene.character_state.trim().trim_end_matches('.');
    if !state.is_empty() && !prompt.contains(state) {
        prompt.push_str(&format!(" Scene condition: {}.", state));
    }
    let cleaned_beats: Vec<String> = scene
        .storyboard_beats
        .iter()
        .map(|b| sanitize_beat_for_still_image(b).trim_end_matches('.').to_string())
        .filter(|b| !b.is_empty())
        .collect();
    let narration = scene.narration.trim();
    let mode = resolve_scene_audio_mode(scene, with_audio);

    let append_timeline_beats = |prompt: &mut String, beats: &[String], duration_sec: u32| {
        if beats.is_empty() {
            return;
        }
        let total_dur = duration_sec.max(2) as f64;
        let n = beats.len();
        let step_sec = total_dur / (n as f64);
        let timeline = beats
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let t0 = step_sec * (i as f64);
                let t1 = if i + 1 == n {
                    total_dur
                } else {
                    step_sec * ((i + 1) as f64)
                };
                format!("[{:.1}-{:.1}s] {}", t0, t1, b)
            })
            .collect::<Vec<_>>()
            .join(" -> ");
        prompt.push_str(&format!(
            " Timeline (0.0s-{:.1}s, in order): {}.",
            total_dur, timeline
        ));
    };

    if mode != "dialogue" {
        append_timeline_beats(&mut prompt, &cleaned_beats, scene.duration_sec);
    }

    match mode {
        "narration" => {
            if !narration.is_empty() && !prompt.contains(narration) {
                let dir = resolve_voice_direction(
                    &scene.audio_prompt,
                    &scene.visual_prompt,
                    style_direction,
                    topic,
                );
                prompt.push_str(&format!(
                    " Off-screen Korean voiceover ({}): \"{}\".",
                    dir.delivery_cue, narration
                ));
                let raw_ap_lower = scene.audio_prompt.trim().to_ascii_lowercase();
                if raw_ap_lower.contains("background:")
                    || raw_ap_lower.contains("ambience:")
                    || raw_ap_lower.contains("soundscape:")
                {
                    prompt.push_str(&format!(
                        " Ambience: {}.",
                        dir.background.trim_end_matches('.')
                    ));
                }
                prompt.push_str(" On-screen subjects act silently with natural expressions.");
            }
        }
        "dialogue" => {
            let turns = if !narration.is_empty() && !prompt.contains(narration) {
                parse_dialogue_lines(narration)
            } else {
                Vec::new()
            };
            if !turns.is_empty() {
                let dir = resolve_voice_direction(
                    &scene.audio_prompt,
                    &scene.visual_prompt,
                    style_direction,
                    topic,
                );
                let (hints, bg_hint) = parse_dialogue_casting_hints(&scene.audio_prompt);
                let total_dur = scene.duration_sec.max(2);
                let win_start = if total_dur >= 6 { 1u32 } else { 0u32 };
                let win_end = if total_dur >= 6 {
                    total_dur - 1
                } else {
                    total_dur
                };
                let span = win_end.saturating_sub(win_start).max(1);
                let count = turns.len() as u32;
                let windows: Vec<(u32, u32)> = (0..turns.len())
                    .map(|i| {
                        let i_u = i as u32;
                        let s = win_start + (span * i_u) / count;
                        let mut e = win_start + (span * (i_u + 1)) / count;
                        if e <= s {
                            e = (s + 1).min(total_dur);
                        }
                        (s, e)
                    })
                    .collect();

                let mut opening_beats: Vec<String> = Vec::new();
                let mut closing_beats: Vec<String> = Vec::new();
                let mut turn_beats: Vec<Vec<String>> = vec![Vec::new(); turns.len()];
                if !cleaned_beats.is_empty() {
                    let n = cleaned_beats.len() as f64;
                    let total_f = total_dur as f64;
                    for (bi, beat) in cleaned_beats.iter().enumerate() {
                        let mid = total_f * (bi as f64 + 0.5) / n;
                        if win_start > 0 && mid <= win_start as f64 {
                            opening_beats.push(beat.clone());
                        } else if win_end < total_dur && mid >= win_end as f64 {
                            closing_beats.push(beat.clone());
                        } else {
                            let target_idx = windows
                                .iter()
                                .position(|&(s, e)| mid >= s as f64 && mid < e as f64)
                                .unwrap_or(turns.len() - 1);
                            turn_beats[target_idx].push(beat.clone());
                        }
                    }
                }

                fn char_base(s: &str) -> &str {
                    s.split('_').next().unwrap_or(s).trim()
                }
                let mut all_cast: Vec<String> = Vec::new();
                for c in scene
                    .characters
                    .iter()
                    .map(|s| s.trim())
                    .chain(turns.iter().map(|t| t.speaker.trim()))
                {
                    if !c.is_empty() && !all_cast.iter().any(|existing| existing == c) {
                        all_cast.push(c.to_string());
                    }
                }

                let mut script_lines: Vec<String> = Vec::new();
                if !opening_beats.is_empty() {
                    script_lines.push(format!(
                        "[0.0-{:.1}s] {} (Characters remain silent.)",
                        win_start as f64,
                        opening_beats.join("; ")
                    ));
                }
                for (i, turn) in turns.iter().enumerate() {
                    let (s, e) = windows[i];
                    let speaker_label =
                        if let Some((_, desc)) = hints.iter().find(|(k, _)| k == &turn.speaker) {
                            format!("{} ({})", turn.speaker, desc.trim())
                        } else {
                            turn.speaker.clone()
                        };
                    let active_base = char_base(&turn.speaker);
                    let mut silent_others: Vec<String> = Vec::new();
                    let mut seen_bases: Vec<&str> = Vec::new();
                    for c in &all_cast {
                        let b = char_base(c);
                        if b != active_base && !seen_bases.contains(&b) {
                            seen_bases.push(b);
                            silent_others.push(c.clone());
                        }
                    }
                    let beat_part = if !turn_beats[i].is_empty() {
                        format!(" — {}", turn_beats[i].join("; "))
                    } else {
                        String::new()
                    };
                    let silent_part = if !silent_others.is_empty() {
                        format!(
                            " ({} listens silently with closed mouth.)",
                            silent_others.join(", ")
                        )
                    } else {
                        String::new()
                    };
                    script_lines.push(format!(
                        "[{:.1}-{:.1}s] {} speaks: \"{}\"{}{}",
                        s as f64, e as f64, speaker_label, turn.line, beat_part, silent_part
                    ));
                }
                if !closing_beats.is_empty() {
                    script_lines.push(format!(
                        "[{:.1}-{:.1}s] {} (Characters remain silent.)",
                        win_end as f64,
                        total_dur as f64,
                        closing_beats.join("; ")
                    ));
                }

                if hints.is_empty() {
                    prompt.push_str(&format!(
                        " Korean on-screen dialogue ({}):\n{}",
                        dir.delivery_cue,
                        script_lines.join("\n")
                    ));
                } else {
                    prompt.push_str(&format!(
                        " Korean on-screen dialogue:\n{}",
                        script_lines.join("\n")
                    ));
                }
                if let Some(bg) = bg_hint.filter(|s| !s.trim().is_empty()) {
                    prompt.push_str(&format!(
                        " Ambience: {}.",
                        bg.trim().trim_end_matches('.')
                    ));
                }
                prompt.push_str(" Natural lip-sync and expressive facial acting. Only the named active speaker moves their lips in each time range.");
            } else {
                append_timeline_beats(&mut prompt, &cleaned_beats, scene.duration_sec);
                if !narration.is_empty() && !prompt.contains(narration) {
                    let dir = resolve_voice_direction(
                        &scene.audio_prompt,
                        &scene.visual_prompt,
                        style_direction,
                        topic,
                    );
                    let (hints, bg_hint) = parse_dialogue_casting_hints(&scene.audio_prompt);
                    let dialogue_str = format!("\"{}\"", narration.replace('"', "'"));
                    if hints.is_empty() {
                        prompt.push_str(&format!(
                            " Korean on-screen dialogue ({}): {}.",
                            dir.delivery_cue, dialogue_str
                        ));
                    } else {
                        prompt.push_str(&format!(" Korean on-screen dialogue: {}.", dialogue_str));
                    }
                    if let Some(bg) = bg_hint.filter(|s| !s.trim().is_empty()) {
                        prompt.push_str(&format!(
                            " Ambience: {}.",
                            bg.trim().trim_end_matches('.')
                        ));
                    }
                    prompt.push_str(" Natural lip-sync and expressive facial acting.");
                }
            }
        }
        "sfx_only" => {
            let dir = resolve_voice_direction(
                &scene.audio_prompt,
                &scene.visual_prompt,
                style_direction,
                topic,
            );
            let raw_ap = scene.audio_prompt.trim();
            let sfx_desc = if !raw_ap.is_empty() {
                let lower = raw_ap.to_ascii_lowercase();
                if let Some(rest) = lower
                    .strip_prefix("soundscape:")
                    .or_else(|| lower.strip_prefix("background:"))
                    .or_else(|| lower.strip_prefix("ambience:"))
                {
                    let offset = raw_ap.len() - rest.len();
                    raw_ap[offset..].trim()
                } else {
                    raw_ap
                }
            } else {
                dir.background.as_str()
            };
            prompt.push_str(&format!(
                " Ambient sound and SFX only: {}. No spoken voiceover.",
                sfx_desc.trim_end_matches('.')
            ));
        }
        _ => {}
    }

    if prompt.is_empty() {
        "no text, no watermark".to_string()
    } else {
        format!("{} no text, no watermark", prompt.trim())
    }
}

// ---------- Remotion Editor MP4 Rendering ----------

fn find_bin_with_fallbacks(name: &str, fallbacks: &[&str]) -> Option<PathBuf> {
    if let Ok(output) = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
        .arg(name)
        .output()
    {
        if output.status.success() {
            let line = String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !line.is_empty() && Path::new(&line).is_file() {
                return Some(PathBuf::from(line));
            }
        }
    }
    for fb in fallbacks {
        let p = PathBuf::from(fb);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

const MANAGED_NODE_VERSION: &str = "v22.14.0";

static RUNTIME_INSTALL_LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();

fn runtime_install_lock() -> &'static tokio::sync::Mutex<()> {
    RUNTIME_INSTALL_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

fn managed_node_spec() -> Option<(&'static str, &'static str, &'static str)> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return Some((
        "node-v22.14.0-darwin-arm64.tar.gz",
        "node-v22.14.0-darwin-arm64",
        "bin/node",
    ));
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return Some((
        "node-v22.14.0-darwin-x64.tar.gz",
        "node-v22.14.0-darwin-x64",
        "bin/node",
    ));
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    return Some((
        "node-v22.14.0-win-x64.zip",
        "node-v22.14.0-win-x64",
        "node.exe",
    ));
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    return Some((
        "node-v22.14.0-win-arm64.zip",
        "node-v22.14.0-win-arm64",
        "node.exe",
    ));
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return Some((
        "node-v22.14.0-linux-x64.tar.gz",
        "node-v22.14.0-linux-x64",
        "bin/node",
    ));
    #[allow(unreachable_code)]
    None
}

pub(crate) fn managed_node_bin_path() -> Option<PathBuf> {
    let (_, dir_name, node_rel) = managed_node_spec()?;
    Some(
        env_check::app_data_dir()
            .join("node-runtime")
            .join(dir_name)
            .join(node_rel),
    )
}

pub(crate) fn find_node_bin() -> Option<PathBuf> {
    let mut fallbacks: Vec<String> = vec![
        "/opt/homebrew/bin/node".to_string(),
        "/usr/local/bin/node".to_string(),
        "/usr/bin/node".to_string(),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        fallbacks.push(h.join(".volta/bin/node").to_string_lossy().to_string());
    }
    #[cfg(windows)]
    {
        fallbacks.push(r"C:\Program Files\nodejs\node.exe".to_string());
        fallbacks.push(r"C:\Program Files (x86)\nodejs\node.exe".to_string());
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            fallbacks.push(
                PathBuf::from(local)
                    .join("Programs")
                    .join("nodejs")
                    .join("node.exe")
                    .to_string_lossy()
                    .to_string(),
            );
        }
    }
    let fb_refs: Vec<&str> = fallbacks.iter().map(String::as_str).collect();
    if let Some(found) =
        find_bin_with_fallbacks(if cfg!(windows) { "node.exe" } else { "node" }, &fb_refs)
    {
        return Some(found);
    }
    managed_node_bin_path().filter(|p| p.is_file())
}

/// Returns an existing system or managed Node.js binary, or downloads and extracts
/// the official portable Node.js LTS archive into `app_data_dir()/node-runtime` once.
pub(crate) async fn ensure_node_bin(
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<PathBuf, String> {
    if let Some(p) = find_node_bin() {
        return Ok(p);
    }
    let _guard = runtime_install_lock().lock().await;
    if let Some(p) = find_node_bin() {
        return Ok(p);
    }

    let (archive_name, dir_name, node_rel) = managed_node_spec().ok_or_else(|| {
        "NODE_NOT_FOUND|이 운영체제/아키텍처용 Node.js 자동 설치를 지원하지 않습니다. Node.js를 직접 설치해 주세요."
            .to_string()
    })?;
    let runtime_root = env_check::app_data_dir().join("node-runtime");
    std::fs::create_dir_all(&runtime_root)
        .map_err(|e| format!("NODE_INSTALL_ERROR|Node.js 런타임 폴더 생성 실패: {}", e))?;

    let download_url = format!("https://nodejs.org/dist/{}/{}", MANAGED_NODE_VERSION, archive_name);
    let tmp_archive = runtime_root.join(format!("{}.tmp", archive_name));

    on_progress("Node.js 런타임 최초 1회 자동 다운로드 중...");
    let dl_res = async {
        let client = build_video_http_client(300)?;
        let resp = client
            .get(&download_url)
            .send()
            .await
            .map_err(|e| format!("NODE_INSTALL_ERROR|Node.js 다운로드 요청 실패.|{}", e))?;
        if !resp.status().is_success() {
            return Err(format!(
                "NODE_INSTALL_ERROR|Node.js 다운로드 실패 (HTTP {}).",
                resp.status().as_u16()
            ));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("NODE_INSTALL_ERROR|Node.js 데이터 수신 실패.|{}", e))?;
        if bytes.is_empty() {
            return Err("NODE_INSTALL_ERROR|다운로드한 Node.js 파일이 비어 있습니다.".to_string());
        }
        std::fs::write(&tmp_archive, &bytes)
            .map_err(|e| format!("NODE_INSTALL_ERROR|Node.js 압축 파일 저장 실패: {}", e))?;

        on_progress("Node.js 런타임 압축 해제 중...");
        let extract_ok = if archive_name.ends_with(".zip") {
            let mut tar_cmd = tokio::process::Command::new("tar");
            tar_cmd
                .arg("-xf")
                .arg(&tmp_archive)
                .arg("-C")
                .arg(&runtime_root);
            #[cfg(windows)]
            tar_cmd.creation_flags(0x0800_0000);
            let tar_ok = tar_cmd
                .status()
                .await
                .map(|s| s.success())
                .unwrap_or(false);
            if tar_ok {
                true
            } else {
                let zip_esc = tmp_archive.to_string_lossy().replace('\'', "''");
                let dst_esc = runtime_root.to_string_lossy().replace('\'', "''");
                let ps_script = format!(
                    "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                    zip_esc, dst_esc
                );
                let mut ps_cmd = tokio::process::Command::new("powershell");
                ps_cmd
                    .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script]);
                #[cfg(windows)]
                ps_cmd.creation_flags(0x0800_0000);
                ps_cmd
                    .status()
                    .await
                    .map(|s| s.success())
                    .unwrap_or(false)
            }
        } else {
            tokio::process::Command::new("tar")
                .arg("-xzf")
                .arg(&tmp_archive)
                .arg("-C")
                .arg(&runtime_root)
                .status()
                .await
                .map(|s| s.success())
                .unwrap_or(false)
        };

        if !extract_ok {
            return Err(
                "NODE_INSTALL_ERROR|Node.js 압축 해제에 실패했습니다. 인터넷 연결과 디스크 공간을 확인해 주세요."
                    .to_string(),
            );
        }
        Ok(())
    }
    .await;

    let _ = std::fs::remove_file(&tmp_archive);
    dl_res?;

    let node_path = runtime_root.join(dir_name).join(node_rel);
    if !node_path.is_file() {
        return Err(
            "NODE_INSTALL_ERROR|Node.js 자동 설치 후 실행 파일을 찾지 못했습니다.".to_string(),
        );
    }
    Ok(node_path)
}

fn find_npm_command(node_bin: &Path) -> Option<(PathBuf, Vec<String>)> {
    if let Some(dir) = node_bin.parent() {
        let win_cli_js = dir
            .join("node_modules")
            .join("npm")
            .join("bin")
            .join("npm-cli.js");
        if win_cli_js.is_file() {
            return Some((
                node_bin.to_path_buf(),
                vec![win_cli_js.to_string_lossy().to_string()],
            ));
        }
        let unix_cli_js = dir
            .join("..")
            .join("lib")
            .join("node_modules")
            .join("npm")
            .join("bin")
            .join("npm-cli.js");
        if unix_cli_js.is_file() {
            let resolved = unix_cli_js.canonicalize().unwrap_or(unix_cli_js);
            return Some((
                node_bin.to_path_buf(),
                vec![resolved.to_string_lossy().to_string()],
            ));
        }
        let sibling = dir.join(if cfg!(windows) { "npm.cmd" } else { "npm" });
        if sibling.is_file() {
            return Some((sibling, Vec::new()));
        }
    }
    #[allow(unused_mut)]
    let mut fallbacks: Vec<&str> = vec![
        "/opt/homebrew/bin/npm",
        "/usr/local/bin/npm",
        "/usr/bin/npm",
    ];
    #[cfg(windows)]
    fallbacks.push(r"C:\Program Files\nodejs\npm.cmd");
    find_bin_with_fallbacks(if cfg!(windows) { "npm.cmd" } else { "npm" }, &fallbacks)
        .map(|p| (p, Vec::new()))
}

pub(crate) fn find_ffmpeg_bin() -> Option<PathBuf> {
    find_bin_with_fallbacks(
        if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" },
        &[
            "/opt/homebrew/bin/ffmpeg",
            "/usr/local/bin/ffmpeg",
            "/usr/bin/ffmpeg",
        ],
    )
}

/// Ensures generated MP3 reference audio fits inside `[min_sec, max_sec]` using `ffmpeg`:
/// - Too short: pads trailing silence via `apad`.
/// - Too long: trims trailing silence first; if still over, crops with fade-out (<=0.35s over)
///   or gently speeds up with `atempo` (up to 1.35x) plus a hard `atrim` ceiling.
/// Returns `Ok(Some((before_sec, after_sec)))` when the file was modified.
pub(crate) fn fit_audio_to_duration_bounds(
    audio_path: &Path,
    min_sec: f64,
    max_sec: f64,
) -> Result<Option<(f64, f64)>, String> {
    let Some(actual_sec) = probe_video_duration_sec(audio_path) else {
        return Ok(None);
    };
    if actual_sec >= min_sec && actual_sec <= max_sec {
        return Ok(None);
    }
    let Some(ffmpeg) = find_ffmpeg_bin() else {
        return Ok(None);
    };

    let fit_tmp = audio_path.with_file_name(format!(
        "{}_fit.mp3",
        audio_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("voice")
    ));
    let trim_tmp = audio_path.with_file_name(format!(
        "{}_trim.mp3",
        audio_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("voice")
    ));

    let run_ffmpeg_filter = |src: &Path, dst: &Path, filter: &str| -> Result<bool, String> {
        let out = std::process::Command::new(&ffmpeg)
            .args(["-y", "-i"])
            .arg(src)
            .args(["-af", filter, "-c:a", "libmp3lame", "-q:a", "2"])
            .arg(dst)
            .output()
            .map_err(|e| format!("ffmpeg 실행 실패: {}", e))?;
        Ok(out.status.success() && dst.is_file())
    };

    let result = (|| -> Result<Option<(f64, f64)>, String> {
        if actual_sec < min_sec {
            let pad_target = (min_sec + 0.25).min(max_sec);
            let filter = format!("apad=whole_dur={:.2}", pad_target);
            if run_ffmpeg_filter(audio_path, &fit_tmp, &filter)? {
                let after = probe_video_duration_sec(&fit_tmp).unwrap_or(pad_target);
                std::fs::rename(&fit_tmp, audio_path)
                    .map_err(|e| format!("보정 음성 파일 교체 실패: {}", e))?;
                return Ok(Some((actual_sec, after)));
            }
            return Ok(None);
        }

        // First try stripping trailing silence without altering playback speed.
        let mut work_src = audio_path;
        let mut work_sec = actual_sec;
        if run_ffmpeg_filter(
            audio_path,
            &trim_tmp,
            "areverse,silenceremove=start_periods=1:start_silence=0.05:start_threshold=-40dB,areverse",
        )? {
            if let Some(trimmed_sec) = probe_video_duration_sec(&trim_tmp) {
                if trimmed_sec >= min_sec && trimmed_sec <= max_sec {
                    std::fs::rename(&trim_tmp, audio_path)
                        .map_err(|e| format!("무음 제거 음성 교체 실패: {}", e))?;
                    return Ok(Some((actual_sec, trimmed_sec)));
                }
                if trimmed_sec >= min_sec && trimmed_sec < actual_sec {
                    work_src = &trim_tmp;
                    work_sec = trimmed_sec;
                }
            }
        }

        let fade_st = (max_sec - 0.12).max(0.0);
        let filter = if work_sec - max_sec <= 0.35 {
            format!(
                "atrim=0:{:.2},afade=t=out:st={:.2}:d=0.12",
                max_sec, fade_st
            )
        } else {
            let tempo = (work_sec / (max_sec - 0.08).max(min_sec)).clamp(1.02, 1.35);
            format!(
                "atempo={:.4},atrim=0:{:.2},afade=t=out:st={:.2}:d=0.12",
                tempo, max_sec, fade_st
            )
        };
        if run_ffmpeg_filter(work_src, &fit_tmp, &filter)? {
            let after = probe_video_duration_sec(&fit_tmp).unwrap_or(max_sec);
            std::fs::rename(&fit_tmp, audio_path)
                .map_err(|e| format!("배속/크롭 음성 교체 실패: {}", e))?;
            return Ok(Some((actual_sec, after)));
        }
        Ok(None)
    })();

    let _ = std::fs::remove_file(&fit_tmp);
    let _ = std::fs::remove_file(&trim_tmp);
    result
}

/// Returns true only when replacing the video's audio track with the pristine Seed Audio 1.5
/// MP3 cannot break on-screen lip-sync or speech timing:
/// - `"narration"`: off-screen voiceover (no lip-sync dependency).
/// - `"dialogue"`: only frame-locked audio-to-video (`ltx/2-5-fast-audio-to-video`).
pub fn should_remux_pristine_audio(audio_mode: &str, wire_model: &str) -> bool {
    match normalize_audio_mode(audio_mode).as_str() {
        "narration" => true,
        "dialogue" => wire_model.trim().eq_ignore_ascii_case("ltx/2-5-fast-audio-to-video"),
        _ => false,
    }
}

/// Losslessly remuxes pristine generated audio (e.g. Seed Audio 1.5 MP3) onto a downloaded MP4
/// while copying the video stream verbatim (`-c:v copy`). Never deletes or corrupts `video_path`
/// on failure; returns `Ok(true)` only when atomically replaced.
pub(crate) fn remux_pristine_audio_onto_video(
    video_path: &Path,
    audio_path: &Path,
) -> Result<bool, String> {
    let Some(ffmpeg) = find_ffmpeg_bin() else {
        return Ok(false);
    };
    if !video_path.is_file() || !audio_path.is_file() {
        return Ok(false);
    }
    let Some(vid_dur) = probe_video_duration_sec(video_path) else {
        return Ok(false);
    };
    if vid_dur <= 0.1 {
        return Ok(false);
    }
    let aud_dur = probe_video_duration_sec(audio_path);
    let filter = if aud_dur.is_some_and(|d| d > vid_dur + 0.05) {
        let fade_st = (vid_dur - 0.12).max(0.0);
        format!(
            "aresample=async=1:first_pts=0,atrim=0:{:.3},afade=t=out:st={:.3}:d=0.12",
            vid_dur, fade_st
        )
    } else {
        format!(
            "aresample=async=1:first_pts=0,apad=whole_dur={:.3},atrim=0:{:.3}",
            vid_dur, vid_dur
        )
    };

    let tmp_out = video_path.with_file_name(format!(
        "{}_remux.mp4",
        video_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("scene")
    ));
    let status = std::process::Command::new(&ffmpeg)
        .args(["-y", "-i"])
        .arg(video_path)
        .arg("-i")
        .arg(audio_path)
        .args(["-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-af", &filter])
        .args(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart"])
        .arg(&tmp_out)
        .output();

    match status {
        Ok(out)
            if out.status.success()
                && tmp_out
                    .metadata()
                    .map(|m| m.is_file() && m.len() > 0)
                    .unwrap_or(false) =>
        {
            if std::fs::rename(&tmp_out, video_path).is_ok() {
                Ok(true)
            } else {
                let _ = std::fs::remove_file(&tmp_out);
                Ok(false)
            }
        }
        _ => {
            let _ = std::fs::remove_file(&tmp_out);
            Ok(false)
        }
    }
}

/// Finds quiet low-energy valley cut points (in seconds) near each expected pause ratio.
pub(crate) fn find_optimal_audio_cut_points(
    rms_frames: &[f64],
    frame_sec: f64,
    total_sec: f64,
    expected_ratios: &[f64],
) -> Vec<f64> {
    let n_cuts = expected_ratios.len();
    if n_cuts == 0 {
        return Vec::new();
    }
    let smoothed: Vec<f64> = (0..rms_frames.len())
        .map(|i| {
            let start = i.saturating_sub(1);
            let end = (i + 2).min(rms_frames.len());
            let sum: f64 = rms_frames[start..end].iter().sum();
            sum / (end - start) as f64
        })
        .collect();

    let mut cuts: Vec<f64> = Vec::with_capacity(n_cuts);
    for (k, &ratio) in expected_ratios.iter().enumerate() {
        let exp_t = ratio.clamp(0.05, 0.95) * total_sec;
        let prev_bound = if k == 0 { 1.2 } else { cuts[k - 1] + 1.2 };
        let remaining_needed = (n_cuts - k) as f64 * 1.2;
        let max_bound = (total_sec - remaining_needed).max(prev_bound);
        let half_w = (total_sec / ((n_cuts + 1) as f64) * 0.30).clamp(1.5, 6.0);
        let lo_t = (exp_t - half_w).max(prev_bound);
        let hi_t = (exp_t + half_w).min(max_bound);

        if smoothed.is_empty() || frame_sec <= 0.0 {
            cuts.push(exp_t.clamp(prev_bound, max_bound));
            continue;
        }

        let lo_idx = ((lo_t / frame_sec).floor() as usize).min(smoothed.len() - 1);
        let hi_idx = ((hi_t / frame_sec).ceil() as usize).min(smoothed.len() - 1);
        if lo_idx > hi_idx {
            cuts.push(exp_t.clamp(prev_bound, max_bound));
            continue;
        }

        let mut best_t = exp_t.clamp(prev_bound, max_bound);
        let mut best_score = f64::INFINITY;
        for i in lo_idx..=hi_idx {
            let t = i as f64 * frame_sec;
            if t < prev_bound || t > max_bound {
                continue;
            }
            let score = smoothed[i] + 1e-4 * (t - exp_t).abs();
            if score < best_score {
                best_score = score;
                best_t = t;
            }
        }
        cuts.push(best_t);
    }
    cuts
}

/// Slices a single unified Seed Audio 1.5 MP3 into per-scene MP3 files at low-energy pause valleys.
/// Returns `Ok(None)` if ffmpeg/ffprobe is missing, the master audio is too short, or any slice fails.
pub(crate) fn slice_master_audio_into_scenes(
    master_path: &Path,
    expected_ratios: &[f64],
    out_paths: &[PathBuf],
) -> Result<Option<Vec<(f64, f64)>>, String> {
    if out_paths.len() < 2 || out_paths.len() != expected_ratios.len() + 1 {
        return Ok(None);
    }
    let Some(total_sec) = probe_video_duration_sec(master_path) else {
        return Ok(None);
    };
    if total_sec < out_paths.len() as f64 * 1.5 {
        return Ok(None);
    }
    let Some(ffmpeg) = find_ffmpeg_bin() else {
        return Ok(None);
    };

    let pcm_out = std::process::Command::new(&ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(master_path)
        .args(["-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .output()
        .map_err(|e| format!("ffmpeg PCM 디코딩 실패: {}", e))?;
    if !pcm_out.status.success() || pcm_out.stdout.len() < 1600 {
        return Ok(None);
    }

    let frame_samples = 800usize; // 100ms at 8kHz
    let frame_bytes = frame_samples * 2;
    let rms_frames: Vec<f64> = pcm_out
        .stdout
        .chunks_exact(frame_bytes)
        .map(|chunk| {
            let sum_sq: f64 = chunk
                .chunks_exact(2)
                .map(|b| {
                    let s = i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0;
                    s * s
                })
                .sum();
            (sum_sq / frame_samples as f64).sqrt()
        })
        .collect();

    let cuts = find_optimal_audio_cut_points(&rms_frames, 0.1, total_sec, expected_ratios);
    let mut segments: Vec<(f64, f64)> = Vec::with_capacity(out_paths.len());
    let mut prev = 0.0;
    for cut in cuts {
        segments.push((prev, cut));
        prev = cut;
    }
    segments.push((prev, total_sec));

    for ((seg_start, seg_end), dst) in segments.iter().zip(out_paths.iter()) {
        let seg_len = (seg_end - seg_start).max(0.5);
        let fade_out_st = (seg_len - 0.05).max(0.0);
        let filter = format!(
            "atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS,afade=t=in:st=0:d=0.03,afade=t=out:st={:.3}:d=0.05",
            seg_start, seg_end, fade_out_st
        );
        let out = std::process::Command::new(&ffmpeg)
            .args(["-y", "-i"])
            .arg(master_path)
            .args(["-af", &filter, "-c:a", "libmp3lame", "-q:a", "2"])
            .arg(dst)
            .output()
            .map_err(|e| format!("ffmpeg 음성 분할 실행 실패: {}", e))?;
        if !out.status.success() || !dst.is_file() {
            return Ok(None);
        }
    }

    Ok(Some(segments))
}

pub(crate) fn probe_video_duration_sec(path: &Path) -> Option<f64> {
    let ffprobe = find_bin_with_fallbacks(
        if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" },
        &[
            "/opt/homebrew/bin/ffprobe",
            "/usr/local/bin/ffprobe",
            "/usr/bin/ffprobe",
        ],
    )?;
    let out = std::process::Command::new(&ffprobe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|d| *d > 0.5 && *d < 600.0)
}

/// Extracts a single JPEG frame from `video_path` using ffmpeg.
/// - When `from_end_sec` is `Some(offset)`, seeks from the end with `-sseof -{offset}` (fallback `-sseof -0.5` then `-ss 0`).
/// - When `at_ratio` is `Some(ratio)`, seeks proportionally into the clip (`0.0..=1.0`).
pub(crate) fn extract_video_frame_ffmpeg(
    video_path: &Path,
    out_path: &Path,
    from_end_sec: Option<f64>,
    at_ratio: Option<f64>,
) -> Result<PathBuf, String> {
    if !video_path.is_file() {
        return Err(format!("프레임 추출 원본 영상이 없습니다: {}", video_path.display()));
    }
    let ffmpeg = find_ffmpeg_bin()
        .ok_or_else(|| "FFMPEG_NOT_FOUND|영상 프레임 추출에 필요한 ffmpeg를 찾지 못했습니다.".to_string())?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("프레임 출력 폴더 생성 실패: {}", e))?;
    }

    let try_extract = |seek_args: &[String]| -> bool {
        let _ = std::fs::remove_file(out_path);
        let mut cmd = std::process::Command::new(&ffmpeg);
        cmd.arg("-y");
        cmd.args(seek_args);
        cmd.arg("-i")
            .arg(video_path)
            .args(["-frames:v", "1", "-q:v", "2"])
            .arg(out_path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        matches!(cmd.output(), Ok(o) if o.status.success() && out_path.is_file() && std::fs::metadata(out_path).map(|m| m.len() > 0).unwrap_or(false))
    };

    if let Some(offset) = from_end_sec {
        let off = offset.max(0.05);
        if try_extract(&["-sseof".to_string(), format!("-{:.2}", off)]) {
            return Ok(out_path.to_path_buf());
        }
        if off < 0.49 && try_extract(&["-sseof".to_string(), "-0.50".to_string()]) {
            return Ok(out_path.to_path_buf());
        }
        if try_extract(&["-ss".to_string(), "0".to_string()]) {
            return Ok(out_path.to_path_buf());
        }
        return Err(format!("영상 마지막 프레임 추출 실패: {}", video_path.display()));
    }

    let ratio = at_ratio.unwrap_or(0.5).clamp(0.0, 0.98);
    let seek = probe_video_duration_sec(video_path)
        .map(|d| (d * ratio).max(0.0))
        .unwrap_or(0.0);
    if try_extract(&["-ss".to_string(), format!("{:.2}", seek)]) {
        return Ok(out_path.to_path_buf());
    }
    if seek > 0.0 && try_extract(&["-ss".to_string(), "0".to_string()]) {
        return Ok(out_path.to_path_buf());
    }
    Err(format!("영상 대표 프레임 추출 실패: {}", video_path.display()))
}

const REMOTION_RUNTIME_VERSION: &str = "4.0.551";

const EMBEDDED_REMOTION_PACKAGE_JSON: &str = r#"{
  "name": "blogposter-remotion-runtime",
  "private": true,
  "dependencies": {
    "@remotion/bundler": "4.0.551",
    "@remotion/renderer": "4.0.551",
    "react": "19.3.1",
    "react-dom": "19.3.1",
    "remotion": "4.0.551"
  }
}
"#;

const EMBEDDED_REMOTION_FILES: &[(&str, &str)] = &[
    ("remotion/render.mjs", include_str!("../../remotion/render.mjs")),
    ("remotion/tsconfig.json", include_str!("../../remotion/tsconfig.json")),
    ("remotion/src/index.ts", include_str!("../../remotion/src/index.ts")),
    ("remotion/src/Root.tsx", include_str!("../../remotion/src/Root.tsx")),
    ("remotion/src/types.ts", include_str!("../../remotion/src/types.ts")),
    (
        "remotion/src/ShortsComposition.tsx",
        include_str!("../../remotion/src/ShortsComposition.tsx"),
    ),
    (
        "remotion/src/MotionComposition.tsx",
        include_str!("../../remotion/src/MotionComposition.tsx"),
    ),
    ("remotion/src/motionTypes.ts", include_str!("../../remotion/src/motionTypes.ts")),
    ("remotion/src/motionLayers.tsx", include_str!("../../remotion/src/motionLayers.tsx")),
    (
        "remotion/src/motionTransitions.tsx",
        include_str!("../../remotion/src/motionTransitions.tsx"),
    ),
];

fn has_installed_remotion_modules(root: &Path) -> bool {
    root.join("node_modules/@remotion/bundler/package.json").is_file()
        && root.join("node_modules/@remotion/renderer/package.json").is_file()
        && root.join("node_modules/remotion/package.json").is_file()
}

/// Writes embedded Remotion sources and runtime `package.json` into `runtime_root`
/// only when a file is missing or outdated so bundle caches remain warm.
pub(crate) fn sync_embedded_remotion_files(runtime_root: &Path) -> Result<PathBuf, String> {
    let write_if_changed = |rel: &str, content: &str| -> Result<(), String> {
        let dest = runtime_root.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("리모션 런타임 폴더 생성 실패 ({}): {}", rel, e))?;
        }
        if dest.is_file() {
            if let Ok(existing) = std::fs::read_to_string(&dest) {
                if existing == content {
                    return Ok(());
                }
            }
        }
        std::fs::write(&dest, content)
            .map_err(|e| format!("리모션 런타임 파일 저장 실패 ({}): {}", rel, e))
    };

    write_if_changed("package.json", EMBEDDED_REMOTION_PACKAGE_JSON)?;
    for (rel, content) in EMBEDDED_REMOTION_FILES {
        write_if_changed(rel, content)?;
    }
    Ok(runtime_root.join("remotion/render.mjs"))
}

pub(crate) fn locate_remotion_render_script() -> Result<PathBuf, String> {
    let mut candidates = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../remotion/render.mjs"),
        PathBuf::from("remotion/render.mjs"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("remotion/render.mjs"));
            candidates.push(dir.join("../Resources/remotion/render.mjs"));
            candidates.push(dir.join("../../remotion/render.mjs"));
        }
    }
    for c in candidates {
        if c.is_file() {
            let canon = c.canonicalize().unwrap_or(c);
            if let Some(root) = canon.parent().and_then(|p| p.parent()) {
                if has_installed_remotion_modules(root) {
                    return Ok(canon);
                }
            }
        }
    }
    Err("REMOTION_NOT_FOUND|remotion/render.mjs 스크립트를 찾을 수 없습니다.".to_string())
}

/// Resolves `(render_script, work_root)` using the local workspace in dev builds,
/// or extracting the embedded Remotion source into `app_data_dir()/remotion-runtime`
/// and running a one-time `npm install` on installed/portable PCs.
pub(crate) async fn ensure_remotion_runtime(
    node_bin: &Path,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<(PathBuf, PathBuf), String> {
    if let Ok(script) = locate_remotion_render_script() {
        if let Some(root) = script.parent().and_then(|p| p.parent()).map(Path::to_path_buf) {
            return Ok((script, root));
        }
    }

    let runtime_root = env_check::app_data_dir().join("remotion-runtime");
    let marker = runtime_root.join("node_modules/.blogposter-remotion-ver");
    let is_ready = |root: &Path| -> bool {
        let marker_ok = std::fs::read_to_string(&marker)
            .map(|s| s.trim() == REMOTION_RUNTIME_VERSION)
            .unwrap_or(false);
        has_installed_remotion_modules(root) && marker_ok
    };

    let render_script = sync_embedded_remotion_files(&runtime_root)?;
    if is_ready(&runtime_root) {
        return Ok((render_script, runtime_root));
    }

    let _guard = runtime_install_lock().lock().await;
    let render_script = sync_embedded_remotion_files(&runtime_root)?;
    if is_ready(&runtime_root) {
        return Ok((render_script, runtime_root));
    }

    on_progress("리모션 렌더링 엔진 최초 1회 설치 중... (약 1~2분 소요)");
    let (npm_bin, mut npm_prefix_args) = find_npm_command(node_bin).ok_or_else(|| {
        "NPM_NOT_FOUND|npm을 찾을 수 없습니다. Node.js(npm 포함)를 설치해 주세요.".to_string()
    })?;
    npm_prefix_args.extend(
        ["install", "--omit=dev", "--no-audit", "--no-fund"]
            .iter()
            .map(|s| (*s).to_string()),
    );

    let mut cmd = tokio::process::Command::new(&npm_bin);
    cmd.args(&npm_prefix_args)
        .current_dir(&runtime_root)
        .env("PATH", env_check::augmented_path_for_bin(Some(node_bin)))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("REMOTION_INSTALL_ERROR|리모션 런타임 설치 프로세스 실행 실패.|{}", e))?;

    if !output.status.success() || !has_installed_remotion_modules(&runtime_root) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let snippet: String = stderr.trim().chars().take(600).collect();
        return Err(format!(
            "REMOTION_INSTALL_ERROR|리모션 렌더링 엔진 자동 설치에 실패했습니다. 인터넷 연결과 Node.js 설치를 확인해 주세요.|{}",
            snippet
        ));
    }

    let _ = std::fs::write(&marker, REMOTION_RUNTIME_VERSION);
    Ok((render_script, runtime_root))
}

/// Silently ensures Node.js and Remotion runtime are ready in the background on first launch.
pub fn spawn_runtime_warmup_if_needed() {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        if locate_remotion_render_script().is_ok() {
            return;
        }
        if let Ok(node_bin) = ensure_node_bin(&|_| {}).await {
            let _ = ensure_remotion_runtime(&node_bin, &|_| {}).await;
        }
    });
}

/// Renders either a single scene (`Some(idx)`) or all scenes stitched together (`None`)
/// via Remotion 4 using the project's `remotion_config` style/effects/subtitle/placement settings.
pub async fn render_shorts_remotion(
    project: &ShortsProject,
    scene_index: Option<usize>,
    chrome_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<ShortsProject, String> {
    let node_bin = ensure_node_bin(on_progress).await?;
    let (render_script, work_root) = ensure_remotion_runtime(&node_bin, on_progress).await?;
    let mut updated = sanitize_shorts_project(project.clone());
    let cfg = updated.remotion_config.clone().unwrap_or_default();

    let indices: Vec<usize> = match scene_index {
        Some(idx) => {
            if idx >= updated.scenes.len() {
                return Err("INVALID_INPUT|선택한 씬 인덱스가 올바르지 않습니다.".to_string());
            }
            vec![idx]
        }
        None => (0..updated.scenes.len())
            .filter(|&i| {
                updated.scenes[i]
                    .raw_video_path
                    .as_deref()
                    .or(updated.scenes[i].video_path.as_deref())
                    .map(|p| Path::new(p).is_file())
                    .unwrap_or(false)
            })
            .collect(),
    };

    if indices.is_empty() {
        return Err(
            "INVALID_INPUT|리모션으로 렌더링할 원본 MP4 영상이 없습니다. 먼저 Kie.ai로 영상을 생성해 주세요."
                .to_string(),
        );
    }

    let mut spec_scenes = Vec::with_capacity(indices.len());
    for &i in &indices {
        let sc = &mut updated.scenes[i];
        let src_path_str = sc
            .raw_video_path
            .clone()
            .or_else(|| sc.video_path.clone())
            .ok_or_else(|| format!("INVALID_INPUT|씬 {}의 원본 영상 파일이 없습니다.", i + 1))?;
        let src_path = PathBuf::from(&src_path_str);
        if !src_path.is_file() {
            return Err(format!(
                "INVALID_INPUT|씬 {}의 영상 파일을 찾을 수 없습니다: {}",
                i + 1,
                src_path.display()
            ));
        }
        sc.raw_video_path = Some(src_path_str.clone());
        let dur_sec = probe_video_duration_sec(&src_path).unwrap_or(sc.duration_sec.max(2) as f64);
        let cues_json: Vec<Value> = sc
            .subtitle_cues
            .iter()
            .filter(|c| !c.text.trim().is_empty())
            .map(|c| {
                json!({
                    "startSec": c.start_sec.max(0.0),
                    "endSec": c.end_sec.max(0.0),
                    "text": c.text.trim(),
                })
            })
            .collect();
        spec_scenes.push(json!({
            "videoPath": src_path_str,
            "durationSec": dur_sec,
            "subtitleText": sc.on_screen_text,
            "hookText": updated.hook_line,
            "trimStartSec": sc.trim_start_sec.max(0.0),
            "trimEndSec": sc.trim_end_sec.max(0.0),
            "subtitleCues": cues_json,
        }));
    }

    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 출력 폴더 생성 실패: {}", e))?;

    let stamp = now_epoch_ms();
    let out_file = match scene_index {
        Some(idx) => project_dir.join(format!("scene_{:02}_{}_remotion.mp4", idx + 1, stamp)),
        None => project_dir.join(format!("shorts_full_{}_remotion.mp4", stamp)),
    };
    let spec_file = project_dir.join(format!("remotion_spec_{}.json", stamp));
    let cache_dir = env_check::app_data_dir().join("remotion-cache");

    let spec = json!({
        "aspectRatio": updated.aspect_ratio,
        "fps": 30,
        "scenes": spec_scenes,
        "config": cfg,
    });
    let spec_bytes = serde_json::to_vec_pretty(&spec)
        .map_err(|e| format!("리모션 설정 직렬화 실패: {}", e))?;
    std::fs::write(&spec_file, spec_bytes)
        .map_err(|e| format!("리모션 스펙 파일 저장 실패: {}", e))?;

    on_progress("리모션 렌더러 시작 중...");

    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut cmd = tokio::process::Command::new(&node_bin);
    cmd.arg(&render_script)
        .arg("--spec")
        .arg(&spec_file)
        .arg("--out")
        .arg(&out_file)
        .arg("--cache-dir")
        .arg(&cache_dir)
        .current_dir(&work_root)
        .env("PATH", env_check::augmented_path_for_bin(Some(&node_bin)))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    if let Some(cp) = chrome_path.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--browser").arg(cp);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("리모션 프로세스 실행 실패: {}", e))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let mut stderr_buf = String::new();
    let stderr_handle = tokio::spawn(async move {
        let mut s = String::new();
        if let Some(se) = stderr {
            let mut reader = BufReader::new(se).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if s.len() < 4000 {
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
        s
    });

    if let Some(so) = stdout {
        let mut reader = BufReader::new(so).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if let Some(rest) = line.strip_prefix("PROGRESS:") {
                let msg = rest.split_once(':').map(|(_, m)| m).unwrap_or(rest);
                on_progress(msg.trim());
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("리모션 프로세스 대기 실패: {}", e))?;
    if let Ok(collected) = stderr_handle.await {
        stderr_buf = collected;
    }
    let _ = std::fs::remove_file(&spec_file);

    if !status.success() || !out_file.is_file() {
        return Err(format!(
            "REMOTION_ERROR|리모션 렌더링에 실패했습니다.|{}",
            stderr_buf.trim().chars().take(600).collect::<String>()
        ));
    }

    let out_str = out_file.to_string_lossy().to_string();
    match scene_index {
        Some(idx) => {
            updated.scenes[idx].video_path = Some(out_str);
            if updated.scenes.len() == 1 {
                updated.rendered_video_path = updated.scenes[idx].video_path.clone();
            }
        }
        None => {
            updated.rendered_video_path = Some(out_str.clone());
            if updated.scenes.len() == 1 {
                updated.scenes[0].video_path = Some(out_str);
            }
        }
    }
    updated.remotion_config = Some(cfg);
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

fn strip_episode_suffix(title: &str) -> String {
    let trimmed = title.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    // Strip trailing " N화" or " N부"
    if let Some(&last) = chars.last() {
        if last == '화' || last == '부' {
            let mut i = chars.len() - 1;
            let mut saw_digit = false;
            while i > 0 && chars[i - 1].is_ascii_digit() {
                i -= 1;
                saw_digit = true;
            }
            if saw_digit {
                let prefix: String = chars[..i].iter().collect();
                let cleaned = prefix.trim().to_string();
                if !cleaned.is_empty() {
                    return cleaned;
                }
            }
        }
    }
    trimmed.chars().take(32).collect()
}

fn copy_ref_asset_if_needed(src: &Path, dest_dir: &Path, stem: &str, default_ext: &str) -> String {
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .unwrap_or(default_ext);
    let dst = dest_dir.join(format!("{}.{}", stem, ext));
    if src == dst {
        return dst.to_string_lossy().to_string();
    }
    if std::fs::create_dir_all(dest_dir).is_ok() && std::fs::copy(src, &dst).is_ok() {
        dst.to_string_lossy().to_string()
    } else {
        src.to_string_lossy().to_string()
    }
}

#[derive(Debug, Clone, Default)]
pub struct SequelContinuityBundle {
    pub visual_anchors: Vec<ShortsVisualAnchor>,
    pub character_bibles: Vec<ShortsVisualBibleItem>,
    pub background_bibles: Vec<ShortsVisualBibleItem>,
    pub voice_refs: Vec<ShortsVoiceRef>,
    pub inherited_style: String,
    pub sequel_recap: String,
}

/// Collects rolling visual anchors (up to 6), inherited character/background visual bibles,
/// canonical character voice refs (up to 6 speakers), inherited style direction, and story recap.
pub fn collect_sequel_continuity(
    projects: &[ShortsProject],
    source: &ShortsProject,
    dest_refs_dir: Option<&Path>,
) -> SequelContinuityBundle {
    let mut eps: Vec<&ShortsProject> = if let Some(sid) = source
        .series_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        projects
            .iter()
            .filter(|p| p.series_id.as_deref() == Some(sid) && p.part_number <= source.part_number)
            .collect()
    } else {
        vec![source]
    };
    if !eps.iter().any(|p| p.id == source.id) {
        eps.push(source);
    }
    eps.sort_by_key(|p| (p.part_number, p.created_at));

    // 1. Visual anchors (max 6): extracted last/mid frames from source video(s) first, then inherited anchors & scene cuts
    let mut anchors: Vec<ShortsVisualAnchor> = Vec::new();
    let mut seen_img_paths: Vec<PathBuf> = Vec::new();
    let push_anchor = |list: &mut Vec<ShortsVisualAnchor>,
                       seen: &mut Vec<PathBuf>,
                       label: String,
                       raw_path: &str| {
        if list.len() >= 6 {
            return;
        }
        let p = PathBuf::from(raw_path.trim());
        if raw_path.trim().is_empty() || !p.is_file() || seen.contains(&p) {
            return;
        }
        seen.push(p.clone());
        let saved_path = match dest_refs_dir {
            Some(dir) => copy_ref_asset_if_needed(
                &p,
                dir,
                &format!("anchor_{}", list.len() + 1),
                "png",
            ),
            None => p.to_string_lossy().to_string(),
        };
        list.push(ShortsVisualAnchor {
            label,
            path: saved_path,
        });
    };

    // Prefer extracting actual last frame + mid keyframe from source episode's generated videos
    if let Some(dir) = dest_refs_dir {
        if let Some(last_vid) = source
            .scenes
            .iter()
            .rev()
            .find_map(|s| {
                s.raw_video_path
                    .as_deref()
                    .or(s.video_path.as_deref())
                    .filter(|p| Path::new(p).is_file())
            })
        {
            let last_out = dir.join("source_last_frame.jpg");
            if let Ok(extracted) = extract_video_frame_ffmpeg(Path::new(last_vid), &last_out, Some(0.15), None) {
                let s = extracted.to_string_lossy().to_string();
                seen_img_paths.push(extracted);
                anchors.push(ShortsVisualAnchor {
                    label: format!("{}화 마지막 프레임", source.part_number.max(1)),
                    path: s,
                });
            }
            let mid_out = dir.join("source_key_frame.jpg");
            if let Ok(extracted) = extract_video_frame_ffmpeg(Path::new(last_vid), &mid_out, None, Some(0.5)) {
                let s = extracted.to_string_lossy().to_string();
                seen_img_paths.push(extracted);
                anchors.push(ShortsVisualAnchor {
                    label: format!("{}화 주요 컷", source.part_number.max(1)),
                    path: s,
                });
            }
        }
    }

    for ep in &eps {
        for a in &ep.visual_anchors {
            push_anchor(&mut anchors, &mut seen_img_paths, a.label.clone(), &a.path);
        }
    }
    if let Some(first_ep) = eps.first() {
        if let Some(p) = first_ep
            .scenes
            .iter()
            .find_map(|s| s.ref_image_path.as_deref().filter(|p| Path::new(p).is_file()))
        {
            push_anchor(
                &mut anchors,
                &mut seen_img_paths,
                format!("{}화 기준 캐릭터 앵커", first_ep.part_number.max(1)),
                p,
            );
        }
    }
    if let Some(p) = source
        .scenes
        .iter()
        .rev()
        .find_map(|s| s.ref_image_path.as_deref().filter(|p| Path::new(p).is_file()))
    {
        push_anchor(
            &mut anchors,
            &mut seen_img_paths,
            format!("{}화 엔딩 컷", source.part_number.max(1)),
            p,
        );
    }
    for sc in &source.scenes {
        if let Some(p) = sc.ref_image_path.as_deref() {
            push_anchor(
                &mut anchors,
                &mut seen_img_paths,
                format!("{}화 씬{} 컷", source.part_number.max(1), sc.index + 1),
                p,
            );
        }
    }

    // 1b. Inherit latest character_bibles & background_bibles across episodes (dedup by lowercase name)
    let collect_bibles = |is_char: bool, prefix: &str, cap: usize| -> Vec<ShortsVisualBibleItem> {
        let mut list: Vec<ShortsVisualBibleItem> = Vec::new();
        for ep in eps.iter().rev() {
            let src = if is_char {
                &ep.character_bibles
            } else {
                &ep.background_bibles
            };
            for item in src {
                let name = item.name.trim();
                if name.is_empty() || list.iter().any(|x| x.name.eq_ignore_ascii_case(name)) {
                    continue;
                }
                if list.len() >= cap {
                    break;
                }
                let saved_path = item
                    .path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty() && Path::new(p).is_file())
                    .map(|p| match dest_refs_dir {
                        Some(dir) => copy_ref_asset_if_needed(
                            Path::new(p),
                            dir,
                            &format!("{}_{}", prefix, list.len() + 1),
                            "jpg",
                        ),
                        None => p.to_string(),
                    });
                let saved_source_ref = item
                    .source_ref_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty() && Path::new(p).is_file())
                    .map(|p| match dest_refs_dir {
                        Some(dir) => copy_ref_asset_if_needed(
                            Path::new(p),
                            dir,
                            &format!("{}_src_{}", prefix, list.len() + 1),
                            "jpg",
                        ),
                        None => p.to_string(),
                    });
                list.push(ShortsVisualBibleItem {
                    name: name.to_string(),
                    prompt: item.prompt.trim().to_string(),
                    path: saved_path,
                    keep_head_in_turnaround: item.keep_head_in_turnaround,
                    source_ref_path: saved_source_ref,
                });
            }
        }
        list.reverse();
        list
    };
    let character_bibles = collect_bibles(true, "char_bible", 12);
    let background_bibles = collect_bibles(false, "bg_bible", 8);

    // 2. Character voice refs (max 6): earliest episode canonical casting + audio takes priority
    let mut voice_refs: Vec<ShortsVoiceRef> = Vec::new();
    let mut copied_audio_map: HashMap<String, String> = HashMap::new();
    let resolve_audio_copy = |raw_audio: &str, copied: &mut HashMap<String, String>| -> String {
        let trimmed = raw_audio.trim();
        if trimmed.is_empty() || !Path::new(trimmed).is_file() {
            return String::new();
        }
        if let Some(existing) = copied.get(trimmed) {
            return existing.clone();
        }
        let next_idx = copied.len() + 1;
        let saved = match dest_refs_dir {
            Some(dir) => copy_ref_asset_if_needed(
                Path::new(trimmed),
                dir,
                &format!("voice_{}", next_idx),
                "mp3",
            ),
            None => trimmed.to_string(),
        };
        copied.insert(trimmed.to_string(), saved.clone());
        saved
    };
    let upsert_voice = |list: &mut Vec<ShortsVoiceRef>,
                        speaker: &str,
                        desc: &str,
                        audio_path: &str,
                        copied: &mut HashMap<String, String>| {
        let sp = speaker.trim();
        if sp.is_empty() {
            return;
        }
        let saved_audio = resolve_audio_copy(audio_path, copied);
        if let Some(existing) = list.iter_mut().find(|v| v.speaker == sp) {
            if existing.description.trim().is_empty() && !desc.trim().is_empty() {
                existing.description = desc.trim().to_string();
            }
            if (existing.audio_path.trim().is_empty() || !Path::new(&existing.audio_path).is_file())
                && !saved_audio.is_empty()
            {
                existing.audio_path = saved_audio;
            }
        } else if list.len() < 6 {
            list.push(ShortsVoiceRef {
                speaker: sp.to_string(),
                description: desc.trim().to_string(),
                audio_path: saved_audio,
            });
        }
    };

    for ep in &eps {
        for vr in &ep.voice_refs {
            upsert_voice(
                &mut voice_refs,
                &vr.speaker,
                &vr.description,
                &vr.audio_path,
                &mut copied_audio_map,
            );
        }
        for sc in &ep.scenes {
            let mode = resolve_scene_audio_mode(sc, ep.with_audio);
            let sc_audio = sc.audio_path.as_deref().unwrap_or("");
            if mode == "dialogue" {
                let turns = parse_dialogue_lines(&sc.narration);
                let (hints, _) = parse_dialogue_casting_hints(sc.audio_prompt.trim());
                if !turns.is_empty() {
                    let fallback_dir = resolve_voice_direction(
                        sc.audio_prompt.trim(),
                        &sc.visual_prompt,
                        &ep.style_direction,
                        &ep.topic,
                    );
                    for t in &turns {
                        let desc = hints
                            .iter()
                            .find(|(k, _)| k == &t.speaker)
                            .map(|(_, v)| v.as_str())
                            .unwrap_or(&fallback_dir.speaker);
                        upsert_voice(
                            &mut voice_refs,
                            &t.speaker,
                            desc,
                            sc_audio,
                            &mut copied_audio_map,
                        );
                    }
                }
            } else if mode == "narration" && !sc.narration.trim().is_empty() {
                let dir = resolve_voice_direction(
                    sc.audio_prompt.trim(),
                    &sc.visual_prompt,
                    &ep.style_direction,
                    &ep.topic,
                );
                upsert_voice(
                    &mut voice_refs,
                    "Narrator",
                    &dir.speaker,
                    sc_audio,
                    &mut copied_audio_map,
                );
            }
        }
    }

    // 3. Inherited style & character bible
    let inherited_style = eps
        .iter()
        .map(|ep| ep.style_direction.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();

    // 4. Story recap across prior episodes (capped ~600 chars)
    let mut recap_lines: Vec<String> = Vec::new();
    for ep in &eps {
        let first_txt = ep
            .scenes
            .first()
            .map(|s| {
                if !s.narration.trim().is_empty() {
                    s.narration.trim()
                } else {
                    s.on_screen_text.trim()
                }
            })
            .unwrap_or("");
        let last_txt = ep
            .scenes
            .last()
            .filter(|_| ep.scenes.len() > 1)
            .map(|s| {
                if !s.narration.trim().is_empty() {
                    s.narration.trim()
                } else {
                    s.on_screen_text.trim()
                }
            })
            .unwrap_or("");
        let mut detail = Vec::new();
        if !ep.hook_line.trim().is_empty() {
            detail.push(ep.hook_line.trim().to_string());
        }
        if !first_txt.is_empty() {
            detail.push(first_txt.replace('\n', " "));
        }
        if !last_txt.is_empty() {
            detail.push(format!("엔딩: {}", last_txt.replace('\n', " ")));
        }
        recap_lines.push(format!(
            "- {}화 ({}): {}",
            ep.part_number.max(1),
            ep.title.trim(),
            detail.join(" / ")
        ));
    }
    let sequel_recap: String = recap_lines.join("\n").chars().take(600).collect();

    SequelContinuityBundle {
        visual_anchors: anchors,
        character_bibles,
        background_bibles,
        voice_refs,
        inherited_style,
        sequel_recap,
    }
}

/// Creates a sequel draft from an existing video project, copying visual anchors & voice samples
/// into the new episode's `sequel_refs/` folder so continuity survives even if parent is deleted.
pub fn build_sequel_draft_from_series(
    projects: &[ShortsProject],
    source_id: &str,
    videos_root: &Path,
) -> Result<(ShortsProject, ShortsProject), String> {
    let source = projects
        .iter()
        .find(|p| p.id == source_id)
        .ok_or_else(|| "NOT_FOUND|후속편을 만들 원본 영상 프로젝트를 찾지 못했습니다.".to_string())?;
    let now = now_epoch_ms();
    let series_id = source
        .series_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("vseq_{}", now));
    let base_series_title = source
        .series_title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| strip_episode_suffix(&source.title));
    let max_part = projects
        .iter()
        .filter(|p| p.series_id.as_deref() == Some(series_id.as_str()))
        .map(|p| p.part_number.max(1))
        .max()
        .unwrap_or_else(|| source.part_number.max(1));
    let next_part_num = max_part + 1;
    let next_total_parts = next_part_num.max(source.total_parts);

    let mut source_updated = source.clone();
    source_updated.series_id = Some(series_id.clone());
    source_updated.series_title = Some(base_series_title.clone());
    source_updated.part_number = source.part_number.max(1);
    source_updated.total_parts = next_total_parts;
    source_updated.updated_at = now;

    let new_id = format!("shorts_{}_{}", now, next_part_num);
    let refs_dir = videos_root
        .join(crate::business::sanitize_business_id(&new_id))
        .join("sequel_refs");
    let bundle = collect_sequel_continuity(projects, &source_updated, Some(&refs_dir));

    let next_draft = sanitize_shorts_project(ShortsProject {
        id: new_id,
        title: format!("{} {}화", base_series_title, next_part_num),
        topic: String::new(),
        video_format: source.video_format.clone(),
        aspect_ratio: source.aspect_ratio.clone(),
        model: source.model.clone(),
        resolution: source.resolution.clone(),
        duration_sec: source.duration_sec,
        with_audio: source.with_audio,
        business_id: source.business_id.clone(),
        image_provider: source.image_provider.clone(),
        image_model: source.image_model.clone(),
        hook_line: String::new(),
        caption: String::new(),
        hashtags: source.hashtags.clone(),
        style_direction: bundle.inherited_style,
        series_id: Some(series_id),
        series_title: Some(base_series_title),
        part_number: next_part_num,
        total_parts: next_total_parts,
        parent_project_id: Some(source.id.clone()),
        sequel_recap: bundle.sequel_recap,
        visual_anchors: bundle.visual_anchors,
        character_bibles: bundle.character_bibles,
        background_bibles: bundle.background_bibles,
        voice_refs: bundle.voice_refs,
        scenes: Vec::new(),
        remotion_config: Some(RemotionEditorConfig::default()),
        rendered_video_path: None,
        confirmed: false,
        uploads: Vec::new(),
        created_at: now,
        updated_at: now,
    });

    Ok((sanitize_shorts_project(source_updated), next_draft))
}

/// Uploads up to 6 unique character voice reference clips (2-30s each) for Seed Audio 1.5 voice cloning.
/// Returns `(reference_audio_urls, speaker_to_1based_ref_index)`.
async fn prepare_seed_audio_voice_refs(
    client: &reqwest::Client,
    api_key: &str,
    voice_refs: &[ShortsVoiceRef],
    project_dir: &Path,
) -> (Vec<String>, HashMap<String, usize>) {
    let mut urls: Vec<String> = Vec::new();
    let mut speaker_map: HashMap<String, usize> = HashMap::new();
    let mut path_to_ref_num: HashMap<String, usize> = HashMap::new();
    let mut total_sec = 0.0f64;

    for vr in voice_refs {
        let raw_p = vr.audio_path.trim();
        if raw_p.is_empty() {
            continue;
        }
        let p = PathBuf::from(raw_p);
        if !p.is_file() {
            continue;
        }
        if let Some(&existing_num) = path_to_ref_num.get(raw_p) {
            speaker_map.insert(vr.speaker.clone(), existing_num);
            continue;
        }
        if urls.len() >= 6 {
            break;
        }
        let dur = probe_video_duration_sec(&p).unwrap_or(8.0);
        if dur < 2.0 {
            continue;
        }
        let mut upload_path = p.clone();
        let mut effective_dur = dur;
        let mut temp_trimmed: Option<PathBuf> = None;
        if dur > 28.0 {
            if let Some(ffmpeg) = find_ffmpeg_bin() {
                let dst = project_dir.join(format!("vref_trim_{}.mp3", urls.len() + 1));
                let out = std::process::Command::new(&ffmpeg)
                    .args(["-y", "-i"])
                    .arg(&p)
                    .args(["-t", "25", "-c:a", "libmp3lame", "-q:a", "2"])
                    .arg(&dst)
                    .output();
                if matches!(out, Ok(o) if o.status.success()) && dst.is_file() {
                    upload_path = dst.clone();
                    effective_dur = 25.0;
                    temp_trimmed = Some(dst);
                } else {
                    continue;
                }
            } else {
                continue;
            }
        }
        if total_sec + effective_dur > 150.0 {
            if let Some(t) = temp_trimmed {
                let _ = std::fs::remove_file(t);
            }
            continue;
        }
        if let Ok(url) = upload_kie_reference_audio(client, api_key, &upload_path).await {
            let ref_num = urls.len() + 1;
            urls.push(url);
            total_sec += effective_dur;
            path_to_ref_num.insert(raw_p.to_string(), ref_num);
            speaker_map.insert(vr.speaker.clone(), ref_num);
        }
        if let Some(t) = temp_trimmed {
            let _ = std::fs::remove_file(t);
        }
    }

    (urls, speaker_map)
}

/// Finds the base character bible sheet index for a hair/outfit variant entry
/// (e.g. `민수_정장` -> `민수`, `지영 (올림머리)` -> `지영`, or sibling `민수_정장` -> `민수_평상복`).
pub fn find_base_character_bible_index(
    bibles: &[ShortsVisualBibleItem],
    target_idx: usize,
) -> Option<usize> {
    let target_name = bibles.get(target_idx)?.name.trim();
    let sep_pos = target_name.find(['_', '-', '(', '（', '/'])?;
    let stem = target_name[..sep_pos].trim();
    if stem.is_empty() || stem.len() == target_name.len() {
        return None;
    }

    let has_valid_file = |idx: usize| -> bool {
        bibles
            .get(idx)
            .and_then(|b| b.path.as_deref())
            .map(str::trim)
            .is_some_and(|p| !p.is_empty() && Path::new(p).is_file())
    };
    fn stem_of(raw: &str) -> &str {
        let t = raw.trim();
        t.find(['_', '-', '(', '（', '/'])
            .map(|i| t[..i].trim())
            .unwrap_or(t)
    }

    // 1. Prefer exact bare base name with a file on disk, else first exact bare base match.
    let mut first_bare: Option<usize> = None;
    for (j, b) in bibles.iter().enumerate() {
        if j == target_idx {
            continue;
        }
        if b.name.trim().eq_ignore_ascii_case(stem) {
            if has_valid_file(j) {
                return Some(j);
            }
            if first_bare.is_none() {
                first_bare = Some(j);
            }
        }
    }
    if first_bare.is_some() {
        return first_bare;
    }

    // 2. Fallback for sibling variants when no bare base exists: prefer one on disk, else earliest j < target_idx.
    let mut earliest_sibling: Option<usize> = None;
    for (j, b) in bibles.iter().enumerate() {
        if j == target_idx {
            continue;
        }
        if stem_of(&b.name).eq_ignore_ascii_case(stem) {
            if has_valid_file(j) {
                return Some(j);
            }
            if j < target_idx && earliest_sibling.is_none() {
                earliest_sibling = Some(j);
            }
        }
    }
    earliest_sibling
}

/// Builds a 16:9 4-panel horizontal single-character reference sheet prompt
/// (high-res front face close-up + 3 full-body turnaround views on neutral mid-gray `#808080`).
pub fn build_character_bible_sheet_prompt(
    project: &ShortsProject,
    item: &ShortsVisualBibleItem,
) -> String {
    build_character_bible_sheet_prompt_with_refs(project, item, false, false)
}

/// Same as `build_character_bible_sheet_prompt`, adding a strict face-lock directive when
/// generating a hair/outfit variant from a base character reference sheet.
pub fn build_character_bible_sheet_prompt_with_face_ref(
    project: &ShortsProject,
    item: &ShortsVisualBibleItem,
    has_base_face_ref: bool,
) -> String {
    build_character_bible_sheet_prompt_with_refs(project, item, has_base_face_ref, false)
}

/// Same as `build_character_bible_sheet_prompt`, supporting an optional base character face-lock
/// sheet and/or an attached user reference photo (`source_ref_path`).
pub fn build_character_bible_sheet_prompt_with_refs(
    project: &ShortsProject,
    item: &ShortsVisualBibleItem,
    has_base_face_ref: bool,
    has_source_ref: bool,
) -> String {
    let style = project.style_direction.trim().trim_end_matches('.');
    let desc = item.prompt.trim().trim_end_matches('.');
    let mut s1 = Vec::new();
    match (has_base_face_ref, has_source_ref) {
        (true, true) => {
            s1.push(
                "CRITICAL FACE LOCK (HAIR & OUTFIT VARIANT): Keep exact face, age, and build from ref #1 while matching the NEW hairstyle and outfit from ref #2 and the description below."
                    .to_string(),
            );
        }
        (true, false) => {
            s1.push(
                "CRITICAL FACE LOCK (HAIR & OUTFIT VARIANT): Keep exact face, age, and build from attached ref while rendering the NEW hairstyle and outfit below."
                    .to_string(),
            );
        }
        (false, true) => {
            s1.push(
                "CRITICAL FACE LOCK (REFERENCE PHOTO): Match the subject's facial features and likeness from the attached reference photo while rendering the 4-panel character sheet below."
                    .to_string(),
            );
        }
        (false, false) => {}
    }
    if !desc.is_empty() {
        s1.push(format!("Character ({}): {}.", item.name.trim(), desc));
    } else {
        s1.push(format!("Character: {}.", item.name.trim()));
    }
    if !style.is_empty() {
        s1.push(format!("Style: {}.", style));
    }
    let s2 = if item.keep_head_in_turnaround {
        "Widescreen 16:9 4-panel horizontal character sheet: Panel 1 (left, large) high-res front face close-up portrait; Panels 2-4 (right) full-body front, side profile, and 3/4 back views including full head and hair to show side/back hairstyle details, plus the exact full outfit and visible hands/fingers, never plain basics. Studio setup: seamless uniform neutral mid-gray (#808080) backdrop, no floor seam/gradients/cast shadows; soft even front-and-side diffused studio light, no backlighting/harsh shadows/blown highlights/color tint; straight-on eye-level portrait lens; neutral color balance, no cinematic grading (keep only rendering medium from Style). Single person, 100% consistent, no text/labels/watermarks."
    } else {
        "Widescreen 16:9 4-panel horizontal character sheet: Panel 1 (left, large) high-res front face close-up portrait; Panels 2-4 (right) full-body front, side profile, and 3/4 back views cropped below the neck (no heads in panels 2-4) showing the exact full outfit and visible hands/fingers, never plain basics. Studio setup: seamless uniform neutral mid-gray (#808080) backdrop, no floor seam/gradients/cast shadows; soft even front-and-side diffused studio light, no backlighting/harsh shadows/blown highlights/color tint; straight-on eye-level portrait lens; neutral color balance, no cinematic grading (keep only rendering medium from Style). Single person, 100% consistent, no text/labels/watermarks."
    };
    format!("{}\n\n{}", s1.join(" "), s2)
}

/// Builds a 16:9 multi-panel empty environment collage sheet prompt covering locations.
pub fn build_background_bible_sheet_prompt(
    project: &ShortsProject,
    item: &ShortsVisualBibleItem,
    has_style_ref: bool,
) -> String {
    let style = project.style_direction.trim().trim_end_matches('.');
    let desc = item.prompt.trim().trim_end_matches('.');
    let mut s1 = Vec::new();
    if !desc.is_empty() {
        s1.push(format!("Locations ({}): {}.", item.name.trim(), desc));
    } else {
        s1.push(format!("Locations: {}.", item.name.trim()));
    }
    if !style.is_empty() {
        s1.push(format!("Style: {}.", style));
    }
    let mut s2 = "Widescreen 16:9 empty architectural environment collage reference sheet in clean grid panels, zero people, no humans, no characters, consistent architecture/materials/lighting, no text, no labels, no watermark.".to_string();
    if has_style_ref {
        s2.push_str(" ANTI-CLONE: Copy only rendering style and lighting mood from ref; draw the NEW empty locations above.");
    }
    format!("{}\n\n{}", s1.join(" "), s2)
}

/// Returns `(label, path)` reference bible images relevant ONLY to the specified scene.
/// Only characters actually appearing in the scene are included (plus matching background sheet(s)).
pub fn resolve_scene_bible_refs(project: &ShortsProject, scene_idx: usize) -> Vec<(String, PathBuf)> {
    let Some(sc) = project.scenes.get(scene_idx) else {
        return Vec::new();
    };
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let push_if_valid = |out: &mut Vec<(String, PathBuf)>, seen: &mut Vec<PathBuf>, label: String, raw: &str| {
        if out.len() >= 10 {
            return;
        }
        let p = PathBuf::from(raw.trim());
        if !raw.trim().is_empty() && p.is_file() && !seen.contains(&p) {
            seen.push(p.clone());
            out.push((label, p));
        }
    };

    // 1. Character bibles: exact match against scene.characters, else heuristic mention check
    if !sc.characters.is_empty() {
        for wanted in &sc.characters {
            if let Some(cb) = project
                .character_bibles
                .iter()
                .find(|c| c.name.trim().eq_ignore_ascii_case(wanted.trim()))
            {
                if let Some(p) = cb.path.as_deref() {
                    push_if_valid(&mut out, &mut seen, format!("Character sheet: {}", cb.name.trim()), p);
                }
            }
        }
    } else if !project.character_bibles.is_empty() {
        let haystack = format!(
            "{} {} {} {}",
            sc.narration, sc.image_guidance, sc.first_frame_prompt, sc.visual_prompt
        )
        .to_lowercase();
        for cb in &project.character_bibles {
            let nm = cb.name.trim().to_lowercase();
            if !nm.is_empty() && haystack.contains(&nm) {
                if let Some(p) = cb.path.as_deref() {
                    push_if_valid(&mut out, &mut seen, format!("Character sheet: {}", cb.name.trim()), p);
                }
            }
        }
    }

    // 2. Background bibles: exact match against scene.backgrounds, else first existing sheet
    if !sc.backgrounds.is_empty() {
        for wanted in &sc.backgrounds {
            if let Some(bb) = project
                .background_bibles
                .iter()
                .find(|b| b.name.trim().eq_ignore_ascii_case(wanted.trim()))
            {
                if let Some(p) = bb.path.as_deref() {
                    push_if_valid(&mut out, &mut seen, format!("Background sheet: {}", bb.name.trim()), p);
                }
            }
        }
    } else if let Some(bb) = project
        .background_bibles
        .iter()
        .find(|b| b.path.as_deref().is_some_and(|p| Path::new(p).is_file()))
    {
        if let Some(p) = bb.path.as_deref() {
            push_if_valid(&mut out, &mut seen, format!("Background sheet: {}", bb.name.trim()), p);
        }
    }

    // 3. Legacy fallback when no bible files exist on disk yet
    if out.is_empty() {
        let has_any_bible = project
            .character_bibles
            .iter()
            .chain(project.background_bibles.iter())
            .any(|b| b.path.as_deref().is_some_and(|p| Path::new(p).is_file()));
        if !has_any_bible {
            for a in &project.visual_anchors {
                push_if_valid(&mut out, &mut seen, a.label.clone(), &a.path);
            }
        }
    }

    out
}

/// Generates missing or specifically targeted character/background visual bible sheets in parallel.
pub async fn generate_shorts_visual_bibles(
    project: &ShortsProject,
    target_kind: Option<&str>,
    target_index: Option<usize>,
    provider: &str,
    model: Option<&str>,
    settings: &ImageSettings,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<ShortsProject, String> {
    let mut updated = sanitize_shorts_project(project.clone());
    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 폴더 생성 실패: {}", e))?;

    let wants_char = matches!(target_kind, None | Some("character"));
    let wants_bg = matches!(target_kind, None | Some("background"));
    let needs_gen = |p: &Option<String>, force: bool| -> bool {
        force || p.as_deref().map(str::trim).map(|s| s.is_empty() || !Path::new(s).is_file()).unwrap_or(true)
    };

    if wants_char {
        let mut to_gen: Vec<usize> = Vec::new();
        for (i, cb) in updated.character_bibles.iter().enumerate() {
            if let Some(ti) = target_index {
                if target_kind == Some("character") && i != ti {
                    continue;
                }
            }
            let force = target_kind == Some("character") && target_index == Some(i);
            if needs_gen(&cb.path, force) {
                to_gen.push(i);
            }
        }
        let mut pass1: Vec<usize> = Vec::new();
        let mut pass2: Vec<usize> = Vec::new();
        for &i in &to_gen {
            let base_idx = find_base_character_bible_index(&updated.character_bibles, i);
            let waiting_on_base = base_idx.is_some_and(|bi| to_gen.contains(&bi));
            if waiting_on_base {
                pass2.push(i);
            } else {
                pass1.push(i);
            }
        }
        for (pass_num, batch) in [pass1, pass2].into_iter().enumerate() {
            if batch.is_empty() {
                continue;
            }
            let char_inputs: Vec<ImagePromptInput> = batch
                .iter()
                .map(|&i| {
                    let cb = &updated.character_bibles[i];
                    let base_ref_path = find_base_character_bible_index(&updated.character_bibles, i)
                        .and_then(|bi| updated.character_bibles.get(bi))
                        .and_then(|b| b.path.as_deref())
                        .map(str::trim)
                        .filter(|p| !p.is_empty() && Path::new(p).is_file())
                        .map(str::to_string);
                    let source_ref_path = cb
                        .source_ref_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|p| !p.is_empty() && Path::new(p).is_file())
                        .map(str::to_string);
                    let has_base_face_ref = base_ref_path.is_some();
                    let (ref_image_path, extra_ref_paths, has_source_ref) =
                        match (base_ref_path, source_ref_path) {
                            (Some(b), Some(s)) if b != s => (Some(b), vec![s], true),
                            (Some(b), _) => (Some(b), Vec::new(), false),
                            (None, Some(s)) => (Some(s), Vec::new(), true),
                            (None, None) => (None, Vec::new(), false),
                        };
                    ImagePromptInput {
                        index: i,
                        prompt: build_character_bible_sheet_prompt_with_refs(
                            &updated,
                            cb,
                            has_base_face_ref,
                            has_source_ref,
                        ),
                        caption: format!("캐릭터 시트: {}", cb.name),
                        ref_image_path,
                        extra_ref_paths,
                        aspect_ratio: Some("16:9".to_string()),
                        width: Some(1280),
                        height: Some(720),
                    }
                })
                .collect();
            on_progress(&format!(
                "캐릭터 비주얼 바이블 시트 {}장 생성 중 ({})...",
                char_inputs.len(),
                if pass_num == 0 {
                    "1인 1시트 얼굴 클로즈업 + 전신 턴어라운드 (중립 회색 배경)"
                } else {
                    "얼굴 고정 헤어·의상 변형 시트"
                }
            ));
            let results = image_gen::generate_images_batch_into(
                &project_dir,
                "char_bible",
                provider,
                model,
                &char_inputs,
                settings,
                on_progress,
            )
            .await?;
            for res in results {
                if let Some(cb) = updated.character_bibles.get_mut(res.index) {
                    cb.path = Some(res.path);
                }
            }
        }
    }

    if wants_bg {
        let existing_bg_style_refs: Vec<String> = updated
            .background_bibles
            .iter()
            .filter_map(|b| {
                b.path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty() && Path::new(p).is_file())
                    .map(str::to_string)
            })
            .chain(
                updated
                    .visual_anchors
                    .iter()
                    .filter(|a| !a.path.trim().is_empty() && Path::new(a.path.trim()).is_file())
                    .map(|a| a.path.trim().to_string()),
            )
            .take(2)
            .collect();

        let mut bg_inputs: Vec<ImagePromptInput> = Vec::new();
        for (i, bb) in updated.background_bibles.iter().enumerate() {
            if let Some(ti) = target_index {
                if target_kind == Some("background") && i != ti {
                    continue;
                }
            }
            let force = target_kind == Some("background") && target_index == Some(i);
            if needs_gen(&bb.path, force) {
                let style_refs: Vec<String> = if force {
                    Vec::new()
                } else {
                    existing_bg_style_refs
                        .iter()
                        .filter(|p| bb.path.as_deref() != Some(p.as_str()))
                        .cloned()
                        .collect()
                };
                let primary_ref = style_refs.first().cloned();
                let extra_refs = if style_refs.len() > 1 {
                    style_refs[1..].to_vec()
                } else {
                    Vec::new()
                };
                bg_inputs.push(ImagePromptInput {
                    index: i,
                    prompt: build_background_bible_sheet_prompt(&updated, bb, primary_ref.is_some()),
                    caption: format!("배경 시트: {}", bb.name),
                    ref_image_path: primary_ref,
                    extra_ref_paths: extra_refs,
                    aspect_ratio: Some("16:9".to_string()),
                    width: Some(1280),
                    height: Some(720),
                });
            }
        }
        if !bg_inputs.is_empty() {
            on_progress(&format!(
                "배경 비주얼 바이블 콜라주 시트 {}장 생성 중 (인물 없는 공간 시트)...",
                bg_inputs.len()
            ));
            let results = image_gen::generate_images_batch_into(
                &project_dir,
                "bg_bible",
                provider,
                model,
                &bg_inputs,
                settings,
                on_progress,
            )
            .await?;
            for res in results {
                if let Some(bb) = updated.background_bibles.get_mut(res.index) {
                    bb.path = Some(res.path);
                }
            }
        }
    }

    updated.image_provider = Some(provider.to_string());
    updated.image_model = model.map(str::to_string);
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

/// Builds an anti-clone opening keyframe prompt for a storyboard scene using scene-filtered visual bible sheets.
pub fn build_consistent_first_frame_prompt(
    project: &ShortsProject,
    scene_idx: usize,
    ref_labels: &[String],
) -> String {
    let sc = &project.scenes[scene_idx];
    let ratio_framing = match project.aspect_ratio.as_str() {
        "16:9" => "Widescreen 16:9",
        "1:1" => "Square 1:1",
        _ => "Vertical 9:16",
    };
    let base = if !sc.first_frame_prompt.trim().is_empty() {
        sc.first_frame_prompt.trim()
    } else {
        sc.visual_prompt.trim()
    };

    let mut s1: Vec<String> = Vec::new();
    let clean_base = base.trim_end_matches('.').trim();
    if !clean_base.is_empty() {
        s1.push(format!(
            "Scene {}/{} ({} single cinematic film still): {}.",
            scene_idx + 1,
            project.scenes.len(),
            ratio_framing,
            clean_base
        ));
    } else {
        s1.push(format!(
            "Scene {}/{} ({} single cinematic film still).",
            scene_idx + 1,
            project.scenes.len(),
            ratio_framing
        ));
    }
    if !sc.character_state.trim().is_empty() {
        s1.push(format!(
            "Character state: {}.",
            sc.character_state.trim().trim_end_matches('.')
        ));
    }
    if !sc.audio_prompt.trim().is_empty() {
        let dir = resolve_voice_direction(
            &sc.audio_prompt,
            &sc.visual_prompt,
            &project.style_direction,
            &project.topic,
        );
        let mood_cue = dir.delivery_cue.trim().trim_end_matches('.');
        if !mood_cue.is_empty() {
            s1.push(format!(
                "Emotional & vocal mood for facial expression: {}.",
                mood_cue
            ));
        }
    }
    if !project.style_direction.trim().is_empty() {
        s1.push(format!(
            "Style: {}.",
            project.style_direction.trim().trim_end_matches('.')
        ));
    }

    let mut s2: Vec<String> = Vec::new();
    if !ref_labels.is_empty() {
        let mapped: String = ref_labels
            .iter()
            .enumerate()
            .map(|(i, lbl)| format!("Reference #{} = {}", i + 1, lbl.trim()))
            .collect::<Vec<_>>()
            .join("; ");
        s2.push(format!("REFERENCE SHEETS: {}.", mapped));
        s2.push(
            "Match exact face, finished hairstyle, and full outfit from character sheets and setting from background sheets; render one full-bleed cinematic frame with natural lifelike expression."
                .to_string(),
        );
    }
    if !clean_base.to_ascii_lowercase().contains("no text, no watermark") {
        s2.push("no text, no watermark.".to_string());
    }
    if s2.is_empty() {
        s1.join(" ")
    } else {
        format!("{}\n\n{}", s1.join(" "), s2.join(" "))
    }
}

/// Generates first-frame reference images for the specified Shorts storyboard scenes
/// using ONLY each scene's matching per-character and background visual bible sheets
/// (never chaining Scene 1 or the previous scene's cut, preventing composition cloning).
pub async fn generate_shorts_first_frames(
    project: &ShortsProject,
    scene_indices: Option<&[usize]>,
    provider: &str,
    model: Option<&str>,
    settings: &ImageSettings,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<ShortsProject, String> {
    let mut updated = sanitize_shorts_project(project.clone());
    let mut targets: Vec<usize> = match scene_indices {
        Some(list) if !list.is_empty() => list
            .iter()
            .copied()
            .filter(|&i| i < updated.scenes.len())
            .collect(),
        _ => (0..updated.scenes.len())
            .filter(|&i| {
                updated.scenes[i]
                    .ref_image_path
                    .as_deref()
                    .map(str::trim)
                    .map(|p| p.is_empty() || !Path::new(p).is_file())
                    .unwrap_or(true)
            })
            .collect(),
    };
    targets.sort_unstable();
    targets.dedup();
    if targets.is_empty() {
        return Ok(updated);
    }

    // Ensure any missing visual bible sheets are generated once before rendering first frames.
    updated = generate_shorts_visual_bibles(
        &updated,
        None,
        None,
        provider,
        model,
        settings,
        on_progress,
    )
    .await?;

    let (w, h) = match updated.aspect_ratio.as_str() {
        "16:9" => (1280u32, 720u32),
        "1:1" => (1024u32, 1024u32),
        _ => (720u32, 1280u32),
    };

    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 폴더 생성 실패: {}", e))?;

    let total = targets.len();
    for (step, &idx) in targets.iter().enumerate() {
        let refs = resolve_scene_bible_refs(&updated, idx);
        let ref_labels: Vec<String> = refs.iter().map(|(l, _)| l.clone()).collect();
        let primary_ref = refs.first().map(|(_, p)| p.to_string_lossy().to_string());
        let extra_refs: Vec<String> = refs
            .iter()
            .skip(1)
            .map(|(_, p)| p.to_string_lossy().to_string())
            .collect();

        let ref_label = if refs.is_empty() {
            " · 기본 생성".to_string()
        } else {
            format!(" · 바이블 {}장 참조", refs.len())
        };
        let prompt = build_consistent_first_frame_prompt(&updated, idx, &ref_labels);
        let input = ImagePromptInput {
            index: idx,
            prompt,
            caption: format!("씬 {} 첫 프레임", idx + 1),
            ref_image_path: primary_ref,
            extra_ref_paths: extra_refs,
            aspect_ratio: Some(updated.aspect_ratio.clone()),
            width: Some(w),
            height: Some(h),
        };

        on_progress(&format!(
            "스토리보드 씬 {}/{} 시작 프레임 생성 중 ({}{})...",
            step + 1,
            total,
            provider,
            ref_label
        ));
        let results = image_gen::generate_images_batch_into(
            &project_dir,
            "first_frame",
            provider,
            model,
            &[input],
            settings,
            on_progress,
        )
        .await?;

        for res in results {
            if let Some(sc) = updated.scenes.get_mut(res.index) {
                sc.ref_image_path = Some(res.path);
            }
        }
    }

    updated.image_provider = Some(provider.to_string());
    updated.image_model = model.map(str::to_string);
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

/// Computes dynamic `(cols, rows, panel_count)` for a scene's storyboard sheet (no 8-panel cap).
pub fn storyboard_grid_for_count(count: usize) -> (usize, usize, usize) {
    let n = count.clamp(1, 24);
    match n {
        1..=3 => (n, 1, n),
        4 => (2, 2, 4),
        5..=6 => (3, 2, n),
        7..=8 => (4, 2, n),
        9..=12 => (4, 3, n),
        13..=16 => (4, 4, n),
        _ => (4, n.div_ceil(4), n),
    }
}

fn default_storyboard_beat_count_for_duration(duration_sec: u32) -> usize {
    match duration_sec {
        0..=6 => 4,
        7..=12 => 8,
        13..=20 => 12,
        _ => 16,
    }
}

fn strip_leading_time_tag(raw: &str) -> &str {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(close) = rest.find(']') {
            let tag = rest[..close].trim().to_ascii_lowercase();
            let looks_like_time = tag.chars().any(|c| c.is_ascii_digit())
                && (tag.contains('s') || tag.contains(':') || tag.contains('-'));
            if looks_like_time {
                return rest[close + 1..].trim_start_matches([' ', ':', '-']);
            }
        }
    }
    if let Some(colon_idx) = s.find(':') {
        let prefix = s[..colon_idx].trim();
        let low = prefix.to_ascii_lowercase();
        let is_bare_time = prefix.len() <= 16
            && low.ends_with('s')
            && low.chars().next().is_some_and(|c| c.is_ascii_digit())
            && low
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | 's' | ' ' | '–'));
        if is_bare_time {
            return s[colon_idx + 1..].trim_start();
        }
    }
    s
}

fn strip_leading_beat_label(raw: &str) -> &str {
    let s = raw.trim();
    let low = s.to_ascii_lowercase();
    for prefix in ["beat", "panel", "cut", "shot"] {
        if let Some(after) = low.strip_prefix(prefix) {
            let after_ws = after.trim_start();
            let digit_len = after_ws.bytes().take_while(|b| b.is_ascii_digit()).count();
            if digit_len > 0 {
                let after_digits = after_ws[digit_len..].trim_start();
                if let Some(sep) = after_digits.chars().next() {
                    if matches!(sep, ':' | '.' | ')') {
                        let offset = s.len() - after_digits[sep.len_utf8()..].len();
                        return s[offset..].trim_start_matches([' ', '-', ':']);
                    }
                }
            }
        }
    }
    s
}

/// Normalizes a storyboard beat by stripping leading time tags (e.g. `[0.0-1.5s]`) and
/// redundant labels (e.g. `Beat 1:`, `Panel 2:`) while preserving dynamic action descriptions.
pub fn sanitize_beat_for_still_image(raw: &str) -> String {
    let mut s = raw.trim();
    loop {
        let next = strip_leading_beat_label(strip_leading_time_tag(s));
        if next.len() == s.len() {
            break;
        }
        s = next;
    }
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches([' ', ',', ';', '-'])
        .trim()
        .to_string()
}

fn effective_storyboard_beats_for_scene(project: &ShortsProject, scene_idx: usize) -> Vec<String> {
    let sc = &project.scenes[scene_idx];
    let explicit: Vec<String> = sc
        .storyboard_beats
        .iter()
        .map(|s| sanitize_beat_for_still_image(s).trim_end_matches('.').to_string())
        .filter(|s| !s.is_empty())
        .take(24)
        .collect();
    if !explicit.is_empty() {
        return explicit;
    }

    let base_open = if !sc.first_frame_prompt.trim().is_empty() {
        sanitize_beat_for_still_image(&sc.first_frame_prompt)
    } else {
        sanitize_beat_for_still_image(&sc.visual_prompt)
    };
    let base_open = base_open.trim_end_matches('.');
    let base_vis = if !sc.visual_prompt.trim().is_empty() {
        sanitize_beat_for_still_image(&sc.visual_prompt)
    } else {
        base_open.to_string()
    };
    let base_vis = base_vis.trim_end_matches('.');
    let target = default_storyboard_beat_count_for_duration(sc.duration_sec);
    let templates = [
        format!("Wide establishing shot opening the scene: {}", base_open),
        format!("Medium shot as the subject moves into the action: {}", base_vis),
        format!("Over-the-shoulder angle focusing on the key interaction: {}", base_vis),
        format!("Close-up reaction shot on expressive eyes and posture: {}", base_vis),
        format!("Changed camera angle advancing the scene momentum: {}", base_vis),
        format!("Tight dynamic framing at the peak action beat: {}", base_vis),
        format!("Wide or medium shot showing the immediate consequence: {}", base_vis),
        format!("Closing composition handing off cleanly to the next scene: {}", base_vis),
    ];
    (0..target)
        .map(|i| {
            if i < templates.len() {
                templates[i].clone()
            } else {
                format!("Next chronological action beat: {}", base_vis)
            }
        })
        .collect()
}

/// Builds a clean row-by-row chronological black-and-white film storyboard sheet prompt.
/// No visual bible or opening-frame references are injected.
pub fn build_storyboard_sheet_prompt(
    project: &ShortsProject,
    scene_idx: usize,
    _ref_labels: &[String],
    _has_first_frame_ref: bool,
) -> String {
    let beats = effective_storyboard_beats_for_scene(project, scene_idx);
    let (cols, rows, panel_count) = storyboard_grid_for_count(beats.len());

    let mut lines: Vec<String> = Vec::with_capacity(rows + 1);
    lines.push(format!(
        "Storyboard sheet ({}x{} grid, {} chronological panels, left-to-right top-to-bottom):",
        cols, rows, panel_count
    ));
    for r in 0..rows {
        let start = r * cols;
        let end = (start + cols).min(beats.len());
        let row_items: Vec<String> = beats[start..end]
            .iter()
            .enumerate()
            .map(|(j, text)| format!("{}. {}", start + j + 1, text))
            .collect();
        lines.push(format!(
            "Row {} (left to right): {}",
            r + 1,
            row_items.join(" | ")
        ));
    }
    let s1 = lines.join("\n");

    let s2 = format!(
        "Clean black-and-white pencil-and-ink film storyboard on white paper, exact {}x{} grid of {} equal framed panels. Expressive dynamic figure drawing with clear lines of action, natural anatomy, foreground/background depth, cinematic lighting contrast, and smooth visual continuity from panel to panel. Clean panel borders, no text, no captions, no speech bubbles, no watermark.",
        cols, rows, panel_count
    );
    format!("{}\n\n{}", s1, s2)
}

/// Generates a dynamic `cols × rows` pure director's conti (콘티) sketch sheet
/// for each specified Shorts storyboard scene (no visual bible injection; no 8-panel cap).
pub async fn generate_shorts_storyboard_sheets(
    project: &ShortsProject,
    scene_indices: Option<&[usize]>,
    provider: &str,
    model: Option<&str>,
    settings: &ImageSettings,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<ShortsProject, String> {
    let mut updated = sanitize_shorts_project(project.clone());
    let mut targets: Vec<usize> = match scene_indices {
        Some(list) if !list.is_empty() => list
            .iter()
            .copied()
            .filter(|&i| i < updated.scenes.len())
            .collect(),
        _ => (0..updated.scenes.len())
            .filter(|&i| {
                updated.scenes[i]
                    .storyboard_sheet_path
                    .as_deref()
                    .map(str::trim)
                    .map(|p| p.is_empty() || !Path::new(p).is_file())
                    .unwrap_or(true)
            })
            .collect(),
    };
    targets.sort_unstable();
    targets.dedup();
    if targets.is_empty() {
        return Ok(updated);
    }

    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 폴더 생성 실패: {}", e))?;

    let total = targets.len();
    for (step, &idx) in targets.iter().enumerate() {
        let beat_cnt = if updated.scenes[idx].storyboard_beats.is_empty() {
            default_storyboard_beat_count_for_duration(updated.scenes[idx].duration_sec)
        } else {
            updated.scenes[idx].storyboard_beats.len()
        };
        let (cols, rows, panel_count) = storyboard_grid_for_count(beat_cnt);
        let (sheet_ratio, sheet_w, sheet_h) = match rows {
            0..=2 => ("16:9", 1280u32, 720u32),
            3 => ("4:3", 1280u32, 960u32),
            _ => ("1:1", 1024u32, 1024u32),
        };

        let prompt = build_storyboard_sheet_prompt(&updated, idx, &[], false);
        let input = ImagePromptInput {
            index: idx,
            prompt,
            caption: format!("씬 {} {}컷({}×{}) 연출 콘티", idx + 1, panel_count, cols, rows),
            ref_image_path: None,
            extra_ref_paths: Vec::new(),
            aspect_ratio: Some(sheet_ratio.to_string()),
            width: Some(sheet_w),
            height: Some(sheet_h),
        };
        on_progress(&format!(
            "스토리보드 씬 {}/{} {}컷({}×{}) 연출 콘티 생성 중 ({} · 바이블 미주입 · 구도·동작 집중)...",
            step + 1,
            total,
            panel_count,
            cols,
            rows,
            provider
        ));
        let results = image_gen::generate_images_batch_into(
            &project_dir,
            "storyboard_sheet",
            provider,
            model,
            &[input],
            settings,
            on_progress,
        )
        .await?;
        for res in results {
            if let Some(sc) = updated.scenes.get_mut(res.index) {
                sc.storyboard_sheet_path = Some(res.path);
            }
        }
    }

    updated.image_provider = Some(provider.to_string());
    updated.image_model = model.map(str::to_string);
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

/// Generates Kie.ai videos for the specified scenes (or all scenes if `scene_indices` is None).
/// Strictly requires a configured Kie.ai API key. When a scene has `narration` (and `with_audio`),
/// generates speech first via `bytedance/seed-audio-1-5-text-to-audio` and passes BOTH the audio
/// reference and the storyboard first-frame image reference into the video generation call.
pub async fn generate_shorts_videos(
    project: &ShortsProject,
    settings: &ImageSettings,
    scene_indices: Option<&[usize]>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
    on_scene_saved: &(dyn Fn(&ShortsProject) + Send + Sync),
) -> Result<ShortsProject, String> {
    let api_key = require_kie_api_key(settings)?;
    let mut updated = sanitize_shorts_project(project.clone());
    if updated.scenes.is_empty() {
        return Err("INVALID_INPUT|생성할 쇼츠 씬이 없습니다. 먼저 프롬프트를 입력하거나 AI 기획을 실행해 주세요.".to_string());
    }

    let targets: Vec<usize> = match scene_indices {
        Some(list) if !list.is_empty() => list
            .iter()
            .copied()
            .filter(|&i| i < updated.scenes.len())
            .collect(),
        _ => (0..updated.scenes.len()).collect(),
    };
    if targets.is_empty() {
        return Err("INVALID_INPUT|선택한 씬 인덱스가 올바르지 않습니다.".to_string());
    }

    let client = build_video_http_client(60)?;
    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 영상 폴더 생성 실패: {}", e))?;

    let total = targets.len();
    let (min_aud, raw_max_aud) = kie_model_audio_duration_bounds(&updated.model);
    let max_aud = if updated.model.to_ascii_lowercase().starts_with("ltx/2-5-fast-")
        && updated.resolution == "1440p"
    {
        raw_max_aud.min(9.8)
    } else {
        raw_max_aud
    };
    let img_prov = image_gen::resolve_image_provider(
        updated.image_provider.as_deref(),
        settings,
        true,
    );
    let img_model = updated.image_model.clone().filter(|s| !s.trim().is_empty());

    // Ensure missing character/background visual bible sheets are generated once upfront.
    if !updated.character_bibles.is_empty() || !updated.background_bibles.is_empty() {
        updated = generate_shorts_visual_bibles(
            &updated,
            None,
            None,
            &img_prov,
            img_model.as_deref(),
            settings,
            on_progress,
        )
        .await?;
        on_scene_saved(&updated);
    }
    let mut uploaded_bible_cache: HashMap<PathBuf, String> = HashMap::new();

    // Upload inherited sequel voice samples once for Seed Audio 1.5 voice cloning.
    let (voice_ref_urls, speaker_ref_map) = if !updated.voice_refs.is_empty() {
        let has_any_file = updated
            .voice_refs
            .iter()
            .any(|vr| !vr.audio_path.trim().is_empty() && Path::new(vr.audio_path.trim()).is_file());
        if has_any_file {
            on_progress("이전 화 캐릭터 음성 레퍼런스 업로드 중 (보이스 클로닝)...");
            prepare_seed_audio_voice_refs(&client, &api_key, &updated.voice_refs, &project_dir).await
        } else {
            (Vec::new(), HashMap::new())
        }
    } else {
        (Vec::new(), HashMap::new())
    };

    // Pre-pass: When generating >= 2 speech scenes together, synthesize ONE unified Seed Audio 1.5
    // track across the whole story and slice at quiet pause valleys for consistent voices/tone.
    let speech_targets: Vec<(usize, u32, &'static str)> = targets
        .iter()
        .filter_map(|&idx| {
            let sc = &updated.scenes[idx];
            let mode = resolve_scene_audio_mode(sc, updated.with_audio);
            if matches!(mode, "narration" | "dialogue") && !sc.narration.trim().is_empty() {
                let target_dur = if (sc.duration_sec as f64) >= max_aud {
                    (max_aud - 0.8).floor().max(min_aud) as u32
                } else {
                    sc.duration_sec
                        .clamp(min_aud.ceil() as u32, max_aud.floor().max(min_aud) as u32)
                };
                Some((idx, target_dur, mode))
            } else {
                None
            }
        })
        .collect();
    let planned_total_sec: u32 = speech_targets.iter().map(|(_, d, _)| *d).sum::<u32>()
        + 2 * speech_targets.len().saturating_sub(1) as u32;
    let mut pre_sliced_audio: HashMap<usize, PathBuf> = HashMap::new();
    if speech_targets.len() >= 2 && find_ffmpeg_bin().is_some() && planned_total_sec <= 240 {
        let master_stamp = now_epoch_ms();
        let (master_payload, expected_ratios) = build_unified_seed_audio_payload_with_refs(
            &updated,
            &speech_targets,
            &voice_ref_urls,
            &speaker_ref_map,
        );
        let master_file = project_dir.join(format!("master_{}_voice.mp3", master_stamp));
        on_progress(&format!(
            "전체 스토리 통합 음성 생성 중 (Seed Audio 1.5 · {}개 씬 통합{})...",
            speech_targets.len(),
            if !voice_ref_urls.is_empty() {
                format!(" · 보이스 클로닝 {}개", voice_ref_urls.len())
            } else {
                " · 목소리/톤 일관성 유지".to_string()
            }
        ));
        let master_cb = |msg: &str| {
            on_progress(&format!("통합 음성 · {}", msg));
        };
        let mut master_res = submit_and_poll_kie_video_task(
            &client,
            &api_key,
            &master_payload,
            &master_file,
            &master_cb,
        )
        .await;
        if master_res.is_err() && !voice_ref_urls.is_empty() {
            on_progress("레퍼런스 음성 인식 실패 — 계승된 보이스 묘사만으로 재시도 중...");
            let (fallback_payload, _) =
                build_unified_seed_audio_payload(&updated, &speech_targets);
            master_res = submit_and_poll_kie_video_task(
                &client,
                &api_key,
                &fallback_payload,
                &master_file,
                &master_cb,
            )
            .await;
        }
        match master_res {
            Ok(_) => {
                on_progress("통합 음성을 씬별 휴지 구간 기준으로 분할 중...");
                let slice_paths: Vec<PathBuf> = speech_targets
                    .iter()
                    .map(|(idx, _, _)| {
                        project_dir.join(format!("scene_{:02}_{}_voice.mp3", idx + 1, master_stamp))
                    })
                    .collect();
                let master_clone = master_file.clone();
                let paths_clone = slice_paths.clone();
                let sliced = tokio::task::spawn_blocking(move || {
                    slice_master_audio_into_scenes(&master_clone, &expected_ratios, &paths_clone)
                })
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten();
                if sliced.is_some() {
                    for ((idx, _, _), path) in speech_targets.iter().zip(slice_paths.into_iter()) {
                        pre_sliced_audio.insert(*idx, path);
                    }
                } else {
                    on_progress("통합 음성 분할을 건너뛰고 씬별 개별 음성으로 전환합니다...");
                }
            }
            Err(_) => {
                on_progress("통합 음성 생성에 실패하여 씬별 개별 음성으로 전환합니다...");
            }
        }
    }

    for (step, scene_idx) in targets.into_iter().enumerate() {
        let stamp = now_epoch_ms();
        // Step 0: Resolve start frame ONLY for `continuous` scenes:
        // - `continuous`: extract last frame of previous scene's video (or prior episode last frame for scene 0)
        // - `cut` / Scene 1: proceed without an AI-generated start frame (visual bibles + conti guide drive generation).
        let transition = normalize_scene_transition(&updated.scenes[scene_idx].transition_from_prev);
        let has_valid_first_frame = updated.scenes[scene_idx]
            .ref_image_path
            .as_deref()
            .map(str::trim)
            .is_some_and(|p| !p.is_empty() && Path::new(p).is_file());
        let is_auto_prev_frame = updated.scenes[scene_idx]
            .ref_image_path
            .as_deref()
            .map(str::trim)
            .is_some_and(|p| p.ends_with("_prev_last.jpg"));
        if transition == "continuous" && (!has_valid_first_frame || is_auto_prev_frame) {
            let mut filled = false;
            if scene_idx > 0 {
                let prev_vid = updated.scenes[scene_idx - 1]
                    .raw_video_path
                    .as_deref()
                    .or(updated.scenes[scene_idx - 1].video_path.as_deref())
                    .filter(|p| Path::new(p).is_file())
                    .map(PathBuf::from);
                if let Some(vp) = prev_vid {
                    on_progress(&format!(
                        "씬 {}/{} 직전 씬 마지막 프레임 추출 중 (continuous)...",
                        step + 1,
                        total
                    ));
                    let out_frame = project_dir
                        .join(format!("scene_{:02}_{}_prev_last.jpg", scene_idx + 1, stamp));
                    let vp_clone = vp.clone();
                    let out_clone = out_frame.clone();
                    if let Ok(Ok(extracted)) = tokio::task::spawn_blocking(move || {
                        extract_video_frame_ffmpeg(&vp_clone, &out_clone, Some(0.15), None)
                    })
                    .await
                    {
                        updated.scenes[scene_idx].ref_image_path =
                            Some(extracted.to_string_lossy().to_string());
                        filled = true;
                    }
                } else {
                    on_progress(&format!(
                        "씬 {}/{} 직전 씬 영상이 아직 없어 시작 프레임 없이 바이블·콘티로 생성합니다.",
                        step + 1,
                        total
                    ));
                }
            } else if !has_valid_first_frame {
                if let Some(anchor) = updated.visual_anchors.iter().find(|a| {
                    (a.label.contains("마지막 프레임") || a.label.contains("엔딩"))
                        && Path::new(a.path.trim()).is_file()
                }) {
                    updated.scenes[scene_idx].ref_image_path = Some(anchor.path.trim().to_string());
                    filled = true;
                }
            }
            if filled {
                on_scene_saved(&updated);
            }
        }

        // Step 0b: Ensure 4×2 (8-panel) chronological storyboard guidance image exists for this scene
        let has_valid_storyboard_sheet = updated.scenes[scene_idx]
            .storyboard_sheet_path
            .as_deref()
            .map(str::trim)
            .is_some_and(|p| !p.is_empty() && Path::new(p).is_file());
        if !has_valid_storyboard_sheet {
            updated = generate_shorts_storyboard_sheets(
                &updated,
                Some(&[scene_idx]),
                &img_prov,
                img_model.as_deref(),
                settings,
                on_progress,
            )
            .await?;
            on_scene_saved(&updated);
        }

        let scene = updated.scenes[scene_idx].clone();
        if scene.visual_prompt.trim().is_empty() {
            return Err(format!(
                "INVALID_INPUT|{}번 씬의 영상 프롬프트가 비어 있습니다.",
                scene_idx + 1
            ));
        }
        let effective_audio_mode = resolve_scene_audio_mode(&scene, updated.with_audio);
        let scene_with_audio = updated.with_audio && effective_audio_mode != "silent";
        let prompt = compose_kie_video_prompt_with_context(
            &scene,
            scene_with_audio,
            &updated.style_direction,
            &updated.topic,
        );

        // Step A: Use pre-sliced unified Seed Audio 1.5 track when available, else generate per-scene
        let mut ref_audio_url: Option<String> = None;
        if let Some(slice_file) = pre_sliced_audio.remove(&scene_idx) {
            let wire_preview = resolve_kie_video_model_id(
                &updated.model,
                scene
                    .ref_image_path
                    .as_deref()
                    .map(str::trim)
                    .is_some_and(|s| !s.is_empty()),
                true,
            );
            let effective_max = if wire_preview == "ltx/2-5-fast-audio-to-video" {
                max_aud
            } else {
                max_aud.min((scene.duration_sec as f64).max(min_aud))
            };
            let sf_clone = slice_file.clone();
            let fitted = tokio::task::spawn_blocking(move || {
                fit_audio_to_duration_bounds(&sf_clone, min_aud, effective_max)
            })
            .await
            .map_err(|e| format!("음성 길이 보정 작업 오류: {}", e))?;
            if let Some((before_sec, after_sec)) = fitted? {
                on_progress(&format!(
                    "씬 {}/{} 분할 음성 길이 보정 ({:.1}초 → {:.1}초) · 업로드 중...",
                    step + 1,
                    total,
                    before_sec,
                    after_sec
                ));
            } else {
                on_progress(&format!("씬 {}/{} 분할 음성 업로드 중...", step + 1, total));
            }
            let uploaded_url = upload_kie_reference_audio(&client, &api_key, &slice_file).await?;
            let sc = &mut updated.scenes[scene_idx];
            sc.audio_path = Some(slice_file.to_string_lossy().to_string());
            sc.audio_url = Some(uploaded_url.clone());
            ref_audio_url = Some(uploaded_url);
        } else if matches!(effective_audio_mode, "narration" | "dialogue")
            && !scene.narration.trim().is_empty()
        {
            on_progress(&format!(
                "씬 {}/{} Seed Audio 1.5 {} 생성 중...",
                step + 1,
                total,
                if effective_audio_mode == "dialogue" {
                    "대사"
                } else {
                    "음성"
                }
            ));
            let audio_file = project_dir.join(format!("scene_{:02}_{}_voice.mp3", scene_idx + 1, stamp));
            let audio_target_dur = if (scene.duration_sec as f64) >= max_aud {
                (max_aud - 0.8).floor().max(min_aud) as u32
            } else {
                scene.duration_sec.clamp(min_aud.ceil() as u32, max_aud.floor().max(min_aud) as u32)
            };
            let aud_payload = build_seed_audio_payload_with_refs(
                &scene.narration,
                audio_target_dur,
                effective_audio_mode,
                &scene.audio_prompt,
                &scene.visual_prompt,
                &updated.style_direction,
                &updated.topic,
                &voice_ref_urls,
                &speaker_ref_map,
            );
            let scene_label = format!("씬 {}/{} 음성", step + 1, total);
            let aud_cb = |msg: &str| {
                on_progress(&format!("{} · {}", scene_label, msg));
            };
            let mut aud_res =
                submit_and_poll_kie_video_task(&client, &api_key, &aud_payload, &audio_file, &aud_cb)
                    .await;
            if aud_res.is_err() && !voice_ref_urls.is_empty() {
                on_progress("레퍼런스 음성 인식 실패 — 계승된 보이스 묘사만으로 재시도 중...");
                let fb_payload = build_seed_audio_payload(
                    &scene.narration,
                    audio_target_dur,
                    effective_audio_mode,
                    &scene.audio_prompt,
                    &scene.visual_prompt,
                    &updated.style_direction,
                    &updated.topic,
                );
                aud_res = submit_and_poll_kie_video_task(
                    &client,
                    &api_key,
                    &fb_payload,
                    &audio_file,
                    &aud_cb,
                )
                .await;
            }
            match aud_res {
                Ok((_task_id, aud_url)) => {
                    let wire_preview = resolve_kie_video_model_id(
                        &updated.model,
                        scene.ref_image_path.as_deref().map(str::trim).is_some_and(|s| !s.is_empty()),
                        true,
                    );
                    let effective_max = if wire_preview == "ltx/2-5-fast-audio-to-video" {
                        max_aud
                    } else {
                        max_aud.min((scene.duration_sec as f64).max(min_aud))
                    };
                    let af_clone = audio_file.clone();
                    let fitted = tokio::task::spawn_blocking(move || {
                        fit_audio_to_duration_bounds(&af_clone, min_aud, effective_max)
                    })
                    .await
                    .map_err(|e| format!("음성 길이 보정 작업 오류: {}", e))?;

                    let final_aud_url = if let Some((before_sec, after_sec)) = fitted? {
                        on_progress(&format!(
                            "씬 {}/{} 음성 길이 자동 보정 ({:.1}초 → {:.1}초) · 업로드 중...",
                            step + 1,
                            total,
                            before_sec,
                            after_sec
                        ));
                        upload_kie_reference_audio(&client, &api_key, &audio_file).await?
                    } else {
                        aud_url
                    };

                    let sc = &mut updated.scenes[scene_idx];
                    sc.audio_path = Some(audio_file.to_string_lossy().to_string());
                    sc.audio_url = Some(final_aud_url.clone());
                    ref_audio_url = Some(final_aud_url);
                }
                Err(err) => {
                    let sc = &mut updated.scenes[scene_idx];
                    sc.status = "error".to_string();
                    sc.error_message = Some(err.clone());
                    return Err(err);
                }
            }
        }

        // Step B: Upload storyboard first-frame image reference
        let ref_url = if let Some(ref_path_str) = scene
            .ref_image_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let p = Path::new(ref_path_str);
            if p.is_file() {
                on_progress(&format!(
                    "씬 {}/{} 첫 프레임 이미지 업로드 중 (Kie.ai)...",
                    step + 1,
                    total
                ));
                Some(upload_kie_reference_image(&client, &api_key, p).await?)
            } else {
                None
            }
        } else {
            None
        };

        // Step B2: Upload this scene's 4×2 (8-panel) storyboard guide FIRST (always @Image2),
        // then matching character & background visual bible sheets (cached per file).
        let mut extra_ref_urls: Vec<(String, String)> = Vec::new();
        if let Some(sb_path_str) = scene
            .storyboard_sheet_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let pb = PathBuf::from(sb_path_str);
            if pb.is_file() {
                let beat_cnt = if scene.storyboard_beats.is_empty() {
                    default_storyboard_beat_count_for_duration(scene.duration_sec)
                } else {
                    scene.storyboard_beats.len()
                };
                let (sb_cols, sb_rows, sb_count) = storyboard_grid_for_count(beat_cnt);
                let sb_label = format!(
                    "Storyboard {}x{} ({}-panel) conti guide",
                    sb_cols, sb_rows, sb_count
                );
                if let Some(cached) = uploaded_bible_cache.get(&pb) {
                    extra_ref_urls.push((sb_label, cached.clone()));
                } else {
                    on_progress(&format!(
                        "씬 {}/{} {}컷({}×{}) 스토리보드 지시 이미지 업로드 중 (Kie.ai)...",
                        step + 1,
                        total,
                        sb_count,
                        sb_cols,
                        sb_rows
                    ));
                    let url = upload_kie_reference_image(&client, &api_key, &pb).await?;
                    uploaded_bible_cache.insert(pb, url.clone());
                    extra_ref_urls.push((sb_label, url));
                }
            }
        }
        let bible_refs = resolve_scene_bible_refs(&updated, scene_idx);
        for (lbl, pb) in bible_refs {
            if let Some(cached) = uploaded_bible_cache.get(&pb) {
                extra_ref_urls.push((lbl, cached.clone()));
                continue;
            }
            on_progress(&format!(
                "씬 {}/{} 비주얼 바이블 업로드 중 ({})...",
                step + 1,
                total,
                lbl
            ));
            if let Ok(url) = upload_kie_reference_image(&client, &api_key, &pb).await {
                uploaded_bible_cache.insert(pb, url.clone());
                extra_ref_urls.push((lbl, url));
            }
        }

        // Step C: Create video with opening frame + matching bible sheets + Seed Audio 1.5 voice reference
        let payload = build_kie_video_create_task_payload_with_refs(
            &updated.model,
            &prompt,
            &updated.aspect_ratio,
            scene.duration_sec.max(2),
            scene_with_audio,
            ref_url.as_deref(),
            &extra_ref_urls,
            ref_audio_url.as_deref(),
            Some(updated.resolution.as_str()),
        );
        let used_model = payload
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(&updated.model)
            .to_string();

        let out_file: PathBuf = project_dir.join(format!("scene_{:02}_{}_raw.mp4", scene_idx + 1, stamp));

        on_progress(&format!(
            "씬 {}/{} Kie.ai({}) 영상 생성 요청 중...",
            step + 1,
            total,
            used_model
        ));

        let scene_label = format!("씬 {}/{}", step + 1, total);
        let scene_cb = |msg: &str| {
            on_progress(&format!("{} · {}", scene_label, msg));
        };

        match submit_and_poll_kie_video_task(&client, &api_key, &payload, &out_file, &scene_cb).await
        {
            Ok((task_id, video_url)) => {
                if should_remux_pristine_audio(effective_audio_mode, &used_model) {
                    if let Some(aud_path_str) = updated.scenes[scene_idx]
                        .audio_path
                        .as_deref()
                        .map(str::trim)
                        .filter(|p| !p.is_empty() && Path::new(p).is_file())
                    {
                        on_progress(&format!(
                            "씬 {}/{} 원본 고음질 오디오(Seed Audio 1.5) 무손실 합성 중...",
                            step + 1,
                            total
                        ));
                        let out_clone = out_file.clone();
                        let aud_clone = PathBuf::from(aud_path_str);
                        let remuxed = tokio::task::spawn_blocking(move || {
                            remux_pristine_audio_onto_video(&out_clone, &aud_clone)
                        })
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                        .unwrap_or(false);
                        if !remuxed {
                            on_progress(&format!(
                                "씬 {}/{} 원본 오디오 합성을 건너뛰고 모델 출력 오디오를 유지합니다.",
                                step + 1,
                                total
                            ));
                        }
                    }
                }
                let sc = &mut updated.scenes[scene_idx];
                let raw_str = out_file.to_string_lossy().to_string();
                sc.raw_video_path = Some(raw_str.clone());
                sc.video_path = Some(raw_str);
                sc.video_url = Some(video_url);
                sc.model = Some(used_model);
                sc.task_id = Some(task_id);
                sc.status = "done".to_string();
                sc.error_message = None;
                updated.updated_at = now_epoch_ms();
                on_scene_saved(&updated);
            }
            Err(err) => {
                let sc = &mut updated.scenes[scene_idx];
                sc.status = "error".to_string();
                sc.error_message = Some(err.clone());
                return Err(err);
            }
        }
    }

    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

/// Exports generated MP4 videos and a script/caption text file into `dest_dir`.
pub fn export_shorts_project_to(
    project: &ShortsProject,
    dest_dir: &Path,
) -> Result<ShortsExportResult, String> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("내보내기 폴더 생성 실패: {}", e))?;

    let safe_title: String = project
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || ('가'..='힣').contains(&c) || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let prefix = if safe_title.trim_matches('_').is_empty() {
        "shorts".to_string()
    } else {
        safe_title.trim_matches('_').to_string()
    };

    let mut files = Vec::new();
    let mut video_count = 0usize;

    if let Some(rendered) = project.rendered_video_path.as_deref() {
        let src = Path::new(rendered);
        if src.is_file() {
            let target = dest_dir.join(format!("{}_remotion_final.mp4", prefix));
            std::fs::copy(src, &target)
                .map_err(|e| format!("렌더된 MP4 복사 실패: {}", e))?;
            files.push(target.to_string_lossy().to_string());
            video_count += 1;
        }
    }

    for (idx, scene) in project.scenes.iter().enumerate() {
        if let Some(vp) = scene.video_path.as_deref() {
            let src = Path::new(vp);
            if src.is_file() {
                let target = dest_dir.join(format!("{}_scene_{:02}.mp4", prefix, idx + 1));
                std::fs::copy(src, &target)
                    .map_err(|e| format!("MP4 파일 복사 실패: {}", e))?;
                files.push(target.to_string_lossy().to_string());
                video_count += 1;
            }
        }
    }

    if video_count == 0 {
        return Err("INVALID_INPUT|내보낼 생성 완료된 영상(MP4)이 없습니다.".to_string());
    }

    let mut script_doc = format!(
        "제목: {}\n주제: {}\n후킹: {}\n비율: {} | 모델: {}\n\n[캡션]\n{}\n\n[해시태그]\n{}\n\n[씬 구성]\n",
        project.title,
        project.topic,
        project.hook_line,
        project.aspect_ratio,
        project.model,
        project.caption,
        project
            .hashtags
            .iter()
            .map(|h| format!("#{}", h.trim_start_matches('#')))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for (i, sc) in project.scenes.iter().enumerate() {
        script_doc.push_str(&format!(
            "\n--- 씬 {} ({}, {}초, 오디오: {}) ---\n자막: {}\n내레이션/대사: {}\n{}카메라: {}\n프롬프트: {}\n",
            i + 1,
            sc.role,
            sc.duration_sec,
            if sc.audio_mode.trim().is_empty() { "auto" } else { sc.audio_mode.trim() },
            sc.on_screen_text,
            sc.narration,
            if sc.audio_prompt.trim().is_empty() {
                String::new()
            } else {
                format!("음성 연출: {}\n", sc.audio_prompt.trim())
            },
            sc.camera_motion,
            sc.visual_prompt
        ));
    }

    let txt_path = dest_dir.join(format!("{}_script_caption.txt", prefix));
    std::fs::write(&txt_path, script_doc)
        .map_err(|e| format!("대본/캡션 파일 저장 실패: {}", e))?;
    files.push(txt_path.to_string_lossy().to_string());

    Ok(ShortsExportResult {
        export_dir: dest_dir.to_string_lossy().to_string(),
        files,
        video_count,
    })
}

/// Reads a local MP4/WebM/MOV video file as a base64 `data:` URL for inline HTML5 `<video>` playback.
pub fn read_video_file_as_data_url(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("영상 파일을 찾을 수 없습니다: {}", path.display()));
    }
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("영상 파일 정보를 읽지 못했습니다: {}", e))?;
    if meta.len() as usize > MAX_PREVIEW_VIDEO_BYTES {
        return Err("영상 파일이 80MB를 초과해 앱 내 미리보기를 건너뜁니다. 폴더 열기로 재생해 주세요.".to_string());
    }
    let bytes = std::fs::read(path)
        .map_err(|e| format!("영상 파일을 읽지 못했습니다: {}", e))?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a") => "audio/mp4",
        Some("ogg") => "audio/ogg",
        _ => "video/mp4",
    };
    Ok(format!("data:{};base64,{}", mime, encode_base64(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_kie_api_key_rejects_empty_and_trims() {
        let empty = ImageSettings::default();
        let err = require_kie_api_key(&empty).unwrap_err();
        assert!(err.starts_with("KIE_API_KEY_REQUIRED|"));

        let ok = ImageSettings {
            kie_api_key: "  kie_test_123  ".to_string(),
            ..Default::default()
        };
        assert_eq!(require_kie_api_key(&ok).unwrap(), "kie_test_123");
    }

    #[test]
    fn resolve_kie_video_model_switches_to_i2v_when_ref_present() {
        assert_eq!(
            resolve_kie_video_model_id("bytedance/seedance-2-0-mini", false, false),
            "bytedance/seedance-2-mini"
        );
        assert_eq!(
            resolve_kie_video_model_id("veo3_fast", true, true),
            "bytedance/seedance-2-fast"
        );
        assert_eq!(
            resolve_kie_video_model_id("sora-2/text-to-video", false, false),
            "bytedance/seedance-2-fast"
        );
        assert_eq!(
            resolve_kie_video_model_id("ltx/2-5-fast-audio-to-video", true, true),
            "ltx/2-5-fast-audio-to-video"
        );
        assert_eq!(
            resolve_kie_video_model_id("ltx/2-5-fast-audio-to-video", true, false),
            "ltx/2-5-fast-image-to-video"
        );
        assert_eq!(
            resolve_kie_video_model_id("pixverse-v7/reference-to-video", false, false),
            "pixverse-v7/text-to-video"
        );
    }

    #[test]
    fn build_kie_video_payload_covers_models_and_refs() {
        // Seed Audio 1.5 TTS payload (default/neutral)
        let aud = build_seed_audio_payload("안녕하세요 \"반갑습니다\"", 8, "narration", "", "", "", "");
        assert_eq!(aud["model"], "bytedance/seed-audio-1-5-text-to-audio");
        assert_eq!(aud["input"]["output_format"], "mp3");
        let aud_prompt = aud["input"]["prompt"].as_str().unwrap();
        assert!(aud_prompt.contains("[Speakers]"));
        assert!(aud_prompt.contains("[Timeline]"));
        assert!(aud_prompt.contains("Only speak the quoted Korean lines"));
        assert!(aud_prompt.contains("\"안녕하세요 '반갑습니다'\""));
        assert!(aud["input"].get("audio_url").is_none());

        // Seed Audio 1.5 custom Voice/Background format
        let aud_custom = build_seed_audio_payload(
            "조용히 들어보세요.",
            10,
            "narration",
            "Voice: Korean male narrator in his 40s, gravelly whispered tone, slow pace; Background: distant rain on glass, low volume",
            "",
            "",
            "",
        );
        let custom_prompt = aud_custom["input"]["prompt"].as_str().unwrap();
        assert!(custom_prompt.contains("Korean male narrator in his 40s"));
        assert!(custom_prompt.contains("distant rain on glass"));
        assert!(custom_prompt.contains("00:01-00:09"));

        // Seed Audio 1.5 horror fallback inferred from visual_prompt
        let aud_horror = build_seed_audio_payload(
            "다들 그냥 빈 집인 줄 알았습니다.",
            12,
            "narration",
            "",
            "Vertical 9:16 first-person POV cinematic horror movie trailer shot, trembling flashlight in abandoned house hallway",
            "",
            "",
        );
        let horror_prompt = aud_horror["input"]["prompt"].as_str().unwrap();
        assert!(horror_prompt.contains("hushed"));
        assert!(horror_prompt.contains("suspenseful"));
        assert!(horror_prompt.contains("No upbeat music"));
        assert!(horror_prompt.contains("00:01-00:11"));

        // Seed Audio 1.5 multi-speaker dialogue format
        let aud_dlg = build_seed_audio_payload(
            "민수: 저기 소리 들렸어?\n지영: 잠깐, 문이 닫혔어.",
            10,
            "dialogue",
            "Speakers: 민수=Korean male 20s tense whisper | 지영=Korean female 20s scared breathy; Background: dark abandoned hallway",
            "",
            "",
            "",
        );
        let dlg_prompt = aud_dlg["input"]["prompt"].as_str().unwrap();
        assert!(dlg_prompt.contains("민수: Korean male 20s tense whisper"));
        assert!(dlg_prompt.contains("지영: Korean female 20s scared breathy"));
        assert!(dlg_prompt.contains("dark abandoned hallway"));
        assert!(dlg_prompt.contains("민수: \"저기 소리 들렸어?\""));
        assert!(dlg_prompt.contains("지영: \"잠깐, 문이 닫혔어.\""));

        // Seed Audio 1.5 supports 30s+ timelines (no longer clamped at 20s)
        let aud_30 = build_seed_audio_payload("긴 나레이션 테스트입니다.", 30, "narration", "", "", "", "");
        let p30 = aud_30["input"]["prompt"].as_str().unwrap();
        assert!(p30.contains("00:00-00:30"));
        assert!(p30.contains("00:01-00:29"));

        // Per-model reference audio bounds
        assert_eq!(kie_model_audio_duration_bounds("bytedance/seedance-2-fast"), (2.0, 14.8));
        assert_eq!(kie_model_audio_duration_bounds("bytedance/seedance-2-5"), (2.0, 29.5));
        assert_eq!(kie_model_audio_duration_bounds("wan/2-7-r2v"), (1.0, 9.8));
        assert_eq!(kie_model_audio_duration_bounds("ltx/2-5-fast-audio-to-video"), (2.0, 19.8));
        assert_eq!(kie_model_audio_duration_bounds("pixverse-v7/reference-to-video"), (3.0, 29.5));
        assert_eq!(kie_model_audio_duration_bounds("happywan/video"), (2.0, 44.5));

        // Seedance 2.0 Fast clamps 30s -> 15s, Seedance 2.5 allows 30s
        let sd2_30 = build_kie_video_create_task_payload(
            "bytedance/seedance-2-fast",
            "City night",
            "9:16",
            30,
            true,
            None,
            None,
        );
        assert_eq!(sd2_30["input"]["duration"], 15);
        let sd25_30 = build_kie_video_create_task_payload(
            "bytedance/seedance-2-5",
            "City night",
            "9:16",
            30,
            true,
            None,
            None,
        );
        assert_eq!(sd25_30["input"]["duration"], 30);

        // Muse 2.0 allows 30s, HappyWan allows 45s, PixVerse V7 allows 60s, Kling 4.0 allows 30s, Wan 2.7 clamps to 10s
        assert_eq!(
            build_kie_video_create_task_payload("muse/video-2-0", "Story", "9:16", 30, true, None, None)["input"]["duration"],
            30
        );
        assert_eq!(
            build_kie_video_create_task_payload("happywan/video", "Story", "9:16", 45, true, None, None)["input"]["duration"],
            45
        );
        assert_eq!(
            build_kie_video_create_task_payload("pixverse-v7/reference-to-video", "Story", "9:16", 60, true, Some("https://cdn.example/a.png"), None)["input"]["duration"],
            60
        );
        assert_eq!(
            build_kie_video_create_task_payload("kling-4.0/reference-to-video", "Story", "9:16", 30, true, None, None)["input"]["duration"],
            30
        );
        assert_eq!(
            build_kie_video_create_task_payload("wan/2-7-r2v", "Story", "9:16", 15, true, None, None)["input"]["duration"],
            10
        );

        let all_models = kie_video_models();
        let find_m = |id: &str| all_models.iter().find(|m| m.id == id).unwrap();
        assert!(find_m("muse/video-2-0").durations.contains(&30));
        assert!(find_m("happywan/video").durations.contains(&45));
        assert!(find_m("pixverse-v7/reference-to-video").durations.contains(&60));
        assert_eq!(*find_m("wan/2-7-r2v").durations.iter().max().unwrap(), 10);

        // Seedance 2.x with BOTH image + audio MUST use reference_image_urls (NOT first_frame_url)
        let seedance_both = build_kie_video_create_task_payload(
            "bytedance/seedance-2-fast",
            "Warm cafe interior",
            "9:16",
            8,
            true,
            Some("https://cdn.example/frame.png"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(seedance_both["model"], "bytedance/seedance-2-fast");
        assert_eq!(seedance_both["input"]["reference_image_urls"][0], "https://cdn.example/frame.png");
        assert_eq!(seedance_both["input"]["reference_audio_urls"][0], "https://cdn.example/voice.mp3");
        assert!(seedance_both["input"].get("first_frame_url").is_none());

        // Muse 2.0 with image + audio
        let muse = build_kie_video_create_task_payload(
            "muse/video-2-0",
            "Cafe morning pour",
            "9:16",
            5,
            true,
            Some("https://cdn.example/cafe.jpg"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(muse["model"], "muse/video-2-0");
        assert_eq!(muse["input"]["reference_images"][0], "https://cdn.example/cafe.jpg");
        assert_eq!(muse["input"]["reference_audios"][0], "https://cdn.example/voice.mp3");

        // HappyWan with image + audio (no first_frame_url)
        let hw = build_kie_video_create_task_payload(
            "happywan/video",
            "Bright boutique shop",
            "9:16",
            5,
            true,
            Some("https://cdn.example/shop.png"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(hw["input"]["reference_image_urls"][0], "https://cdn.example/shop.png");
        assert_eq!(hw["input"]["reference_audio_urls"][0], "https://cdn.example/voice.mp3");
        assert!(hw["input"].get("first_frame_url").is_none());

        // PixVerse V7 R2V
        let pv7 = build_kie_video_create_task_payload(
            "pixverse-v7/reference-to-video",
            "Sunset ocean",
            "9:16",
            8,
            true,
            Some("https://cdn.example/sun.png"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(pv7["model"], "pixverse-v7/reference-to-video");
        assert_eq!(pv7["input"]["image_references"][0]["image_url"], "https://cdn.example/sun.png");
        assert_eq!(pv7["input"]["audio_references"][0]["audio_url"], "https://cdn.example/voice.mp3");

        // Kling 4.0 R2V
        let k4 = build_kie_video_create_task_payload(
            "kling-4.0/reference-to-video",
            "Product showcase",
            "9:16",
            5,
            true,
            Some("https://cdn.example/p.png"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(k4["input"]["image_urls"][0], "https://cdn.example/p.png");
        assert_eq!(k4["input"]["voices"][0]["audio_url"], "https://cdn.example/voice.mp3");

        // Wan 2.7 R2V
        let wan27 = build_kie_video_create_task_payload(
            "wan/2-7-r2v",
            "Tea ceremony",
            "9:16",
            5,
            true,
            Some("https://cdn.example/tea.png"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(wan27["input"]["first_frame"], "https://cdn.example/tea.png");
        assert_eq!(wan27["input"]["reference_voice"], "https://cdn.example/voice.mp3");

        // LTX 2.5 Fast Audio-to-Video omits `duration` so video matches audio length automatically
        let ltx = build_kie_video_create_task_payload(
            "ltx/2-5-fast-audio-to-video",
            "Bakery host talking",
            "9:16",
            12,
            true,
            Some("https://cdn.example/bread.jpg"),
            Some("https://cdn.example/voice.mp3"),
        );
        assert_eq!(ltx["model"], "ltx/2-5-fast-audio-to-video");
        assert_eq!(ltx["input"]["image_url"], "https://cdn.example/bread.jpg");
        assert_eq!(ltx["input"]["audio_url"], "https://cdn.example/voice.mp3");
        assert!(ltx["input"].get("duration").is_none());

        // LTX 2.5 Fast Image-to-Video (no audio_url) keeps even `duration`
        let ltx_i2v = build_kie_video_create_task_payload(
            "ltx/2-5-fast-audio-to-video",
            "Bakery interior pan",
            "9:16",
            7,
            false,
            Some("https://cdn.example/bread.jpg"),
            None,
        );
        assert_eq!(ltx_i2v["model"], "ltx/2-5-fast-image-to-video");
        assert_eq!(ltx_i2v["input"]["duration"], 8);
        assert!(ltx_i2v["input"].get("audio_url").is_none());

        // Every model in kie_video_models() supports BOTH image + audio reference
        let models = kie_video_models();
        assert_eq!(models.len(), 14);
        for m in &models {
            assert!(m.supports_img2vid, "{} must support image ref", m.id);
            assert!(m.supports_audio, "{} must support audio ref", m.id);
            assert!(!m.resolutions.is_empty(), "{} must declare resolutions", m.id);
            assert!(
                m.resolutions.contains(&m.default_resolution),
                "{} default resolution must be in supported list",
                m.id
            );
        }

        for required in [
            "bytedance/seedance-2-fast",
            "bytedance/seedance-2-mini",
            "bytedance/seedance-2",
            "bytedance/seedance-2-5-flash",
            "bytedance/seedance-2-5",
            "bytedance/seedance-2-6-flash",
            "bytedance/seedance-2-6",
            "muse/video-2-0",
            "happywan/video",
            "happywan/video-prime",
            "pixverse-v7/reference-to-video",
            "kling-4.0/reference-to-video",
            "wan/2-7-r2v",
            "ltx/2-5-fast-audio-to-video",
        ] {
            assert!(
                models.iter().any(|m| m.id == required),
                "missing curated Kie.ai video model: {}",
                required
            );
        }
    }

    #[test]
    fn payload_without_first_frame_handles_conti_and_bibles_cleanly() {
        let extras = vec![
            (
                "Storyboard 4x2 (8-panel) conti guide".to_string(),
                "https://cdn.example/conti.png".to_string(),
            ),
            (
                "Character: 민수".to_string(),
                "https://cdn.example/char_minsu.png".to_string(),
            ),
            (
                "Background: 병원".to_string(),
                "https://cdn.example/bg_hospital.png".to_string(),
            ),
        ];

        // Seedance 2.6 Flash: no opening-frame claim, conti is @Image1
        let sd = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            "Dark corridor suspense",
            "16:9",
            8,
            true,
            None,
            &extras,
            None,
            Some("720p"),
        );
        assert_eq!(sd["input"]["reference_image_urls"][0], "https://cdn.example/conti.png");
        let sd_prompt = sd["input"]["prompt"].as_str().unwrap();
        assert!(sd_prompt.contains("Use @Image1 (Storyboard 4x2 (8-panel) conti guide) only as a sequential shot-by-shot composition and motion guide"));
        assert!(sd_prompt.contains("Match character appearance and setting from @Image2 (Character: 민수), @Image3 (Background: 병원)."));
        assert!(!sd_prompt.contains("Start from @Image1"));
        assert!(!sd_prompt.contains("opening visual frame"));
        assert!(!sd_prompt.contains("sketch lines"));
        assert!(!sd_prompt.contains("split-screen grids"));
        assert!(!sd_prompt.contains("panel borders"));
        assert!(!sd_prompt.contains("filmstrip frames"));
        assert!(!sd_prompt.contains(".."));

        // HappyWan: must NOT claim "Start from Image1" when Image1 is the monochrome conti
        let hw = build_kie_video_create_task_payload_with_refs(
            "happywan/video",
            "Dark corridor suspense",
            "16:9",
            8,
            true,
            None,
            &extras,
            None,
            Some("720P"),
        );
        let hw_prompt = hw["input"]["prompt"].as_str().unwrap();
        assert!(!hw_prompt.contains("Start from Image1"));
        assert!(hw_prompt.contains("Use Image1 (Storyboard 4x2 (8-panel) conti guide) only as a sequential shot-by-shot composition and motion guide"));

        // PixVerse V7 R2V: storyboard is first ref, prompt must NOT mention @scene
        let pv = build_kie_video_create_task_payload_with_refs(
            "pixverse-v7/reference-to-video",
            "Dark corridor suspense",
            "16:9",
            8,
            true,
            None,
            &extras,
            None,
            Some("720p"),
        );
        assert_eq!(pv["input"]["image_references"][0]["ref_name"], "storyboard");
        let pv_prompt = pv["input"]["prompt"].as_str().unwrap();
        assert!(!pv_prompt.contains("@scene"));
        assert!(pv_prompt.contains("Use @storyboard (Storyboard 4x2 (8-panel) conti guide) only as a sequential shot-by-shot composition and motion guide"));
        assert!(!pv_prompt.contains("sketch lines"));

        // LTX 2.5 Fast with no clean_ref and no audio -> text-to-video, NO image_url leak
        let ltx_t2v = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video",
            "Dark corridor suspense",
            "16:9",
            8,
            false,
            None,
            &extras,
            None,
            Some("720p"),
        );
        assert_eq!(ltx_t2v["model"], "ltx/2-5-fast-text-to-video");
        assert!(ltx_t2v["input"].get("image_url").is_none());
        assert_eq!(ltx_t2v["input"]["aspect_ratio"], "16:9");

        // LTX 2.5 Fast with no clean_ref and audio -> audio-to-video with audio_url, NO image_url leak
        let ltx_a2v = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video",
            "Dark corridor suspense",
            "16:9",
            8,
            true,
            None,
            &extras,
            Some("https://cdn.example/voice.mp3"),
            Some("720p"),
        );
        assert_eq!(ltx_a2v["model"], "ltx/2-5-fast-audio-to-video");
        assert_eq!(ltx_a2v["input"]["audio_url"], "https://cdn.example/voice.mp3");
        assert!(ltx_a2v["input"].get("image_url").is_none());

        // LTX 2.5 Fast with clean_ref (e.g. continuous last frame) and no audio -> image-to-video
        let ltx_i2v = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video",
            "Dark corridor suspense",
            "16:9",
            8,
            false,
            Some("https://cdn.example/prev_last.jpg"),
            &extras,
            None,
            Some("720p"),
        );
        assert_eq!(ltx_i2v["model"], "ltx/2-5-fast-image-to-video");
        assert_eq!(ltx_i2v["input"]["image_url"], "https://cdn.example/prev_last.jpg");
    }

    #[test]
    fn kie_video_poll_timeout_is_30_minutes_and_evaluates_error_codes() {
        assert_eq!(KIE_VIDEO_POLL_TIMEOUT_SECS, 1800);

        // Pending states with empty/null/0 failCode or empty failMsg stay Pending
        for (state, fail_code, fail_msg) in [
            ("waiting", json!(""), json!("")),
            ("queuing", json!(null), json!(null)),
            ("generating", json!(0), json!("")),
        ] {
            let v = json!({
                "code": 200,
                "data": { "state": state, "failCode": fail_code, "failMsg": fail_msg }
            });
            assert_eq!(
                evaluate_kie_video_poll_response(&v, "{}"),
                KiePollOutcome::Pending(state.to_string())
            );
        }

        // Terminal success states
        for state in ["success", "completed", "done"] {
            let v = json!({ "code": 200, "data": { "state": state } });
            assert_eq!(evaluate_kie_video_poll_response(&v, "{}"), KiePollOutcome::Success);
        }

        // Fail state with string/numeric failCode + failMsg
        let v_str = json!({
            "code": 200,
            "data": { "state": "fail", "failCode": "400", "failMsg": "Prompt caught by AI moderator" }
        });
        match evaluate_kie_video_poll_response(&v_str, "raw") {
            KiePollOutcome::Failed(err) => {
                assert!(err.starts_with("VIDEO_GEN_ERROR|"));
                assert!(err.contains("(code 400) Prompt caught by AI moderator"));
            }
            other => panic!("expected Failed, got {:?}", other),
        }

        // Fail state with empty failMsg still surfaces numeric failCode
        let v_code_only = json!({
            "code": 200,
            "data": { "state": "fail", "failCode": 501, "failMsg": "" }
        });
        match evaluate_kie_video_poll_response(&v_code_only, "raw") {
            KiePollOutcome::Failed(err) => {
                assert!(err.starts_with("VIDEO_GEN_ERROR|"));
                assert!(err.contains("code 501"));
            }
            other => panic!("expected Failed, got {:?}", other),
        }

        // Non-empty failCode fails fast even if state is empty or unexpected
        let v_unexpected_state = json!({
            "code": 200,
            "data": { "state": "", "failCode": "402", "failMsg": "Insufficient credits" }
        });
        match evaluate_kie_video_poll_response(&v_unexpected_state, "raw") {
            KiePollOutcome::Failed(err) => {
                assert!(err.starts_with("INSUFFICIENT_BALANCE|"));
                assert!(err.contains("402"));
            }
            other => panic!("expected Failed, got {:?}", other),
        }

        // Outer envelope non-200 codes fail fast
        for (code, expected_prefix) in [
            (json!(401), "INVALID_API_KEY|"),
            (json!("402"), "INSUFFICIENT_BALANCE|"),
            (json!(422), "VIDEO_GEN_ERROR|"),
            (json!(501), "VIDEO_GEN_ERROR|"),
        ] {
            let v = json!({ "code": code, "msg": "error detail" });
            match evaluate_kie_video_poll_response(&v, "raw") {
                KiePollOutcome::Failed(err) => {
                    assert!(err.starts_with(expected_prefix), "got: {}", err);
                    assert!(err.contains("error detail"));
                }
                other => panic!("expected Failed for code {:?}, got {:?}", code, other),
            }
        }
    }

    #[test]
    fn seedance_26_flash_and_per_model_resolution_payloads_work() {
        assert_eq!(
            normalize_kie_video_model_alias("seedance-2-6-flash"),
            "bytedance/seedance-2-6-flash"
        );
        assert_eq!(
            kie_model_audio_duration_bounds("bytedance/seedance-2-6-flash"),
            (2.0, 29.5)
        );
        assert_eq!(
            kie_model_resolutions("bytedance/seedance-2-6-flash"),
            ("720p", &["720p", "1080p"][..])
        );

        let all_models = kie_video_models();
        let sd26f = all_models
            .iter()
            .find(|m| m.id == "bytedance/seedance-2-6-flash")
            .unwrap();
        assert_eq!(sd26f.resolutions, vec!["720p", "1080p"]);
        assert_eq!(sd26f.credits_per_second_by_resolution.get("720p"), Some(&27.5));
        assert_eq!(sd26f.credits_per_second_by_resolution.get("1080p"), Some(&56.5));
        assert_eq!(*sd26f.durations.iter().max().unwrap(), 30);

        let sd26f_p = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            "Fox in snow",
            "9:16",
            15,
            true,
            Some("https://cdn.example/f.jpg"),
            &[],
            None,
            Some("1080p"),
        );
        assert_eq!(sd26f_p["model"], "bytedance/seedance-2-6-flash");
        assert_eq!(sd26f_p["input"]["resolution"], "1080p");
        assert_eq!(sd26f_p["input"]["duration"], 15);

        // Nearest resolution fallback
        assert_eq!(normalize_video_resolution("4k", "bytedance/seedance-2-6-flash"), "1080p");
        assert_eq!(normalize_video_resolution("1080p", "bytedance/seedance-2-fast"), "720p");
        assert_eq!(normalize_video_resolution("4K", "bytedance/seedance-2-6"), "4k");

        // HappyWan emits UPPERCASE resolution
        let hw_1080 = build_kie_video_create_task_payload_with_refs(
            "happywan/video", "p", "9:16", 5, false, None, &[], None, Some("1080p"),
        );
        assert_eq!(hw_1080["input"]["resolution"], "1080P");
        let hwp_4k = build_kie_video_create_task_payload_with_refs(
            "happywan/video-prime", "p", "9:16", 5, false, None, &[], None, Some("4k"),
        );
        assert_eq!(hwp_4k["input"]["resolution"], "4K");

        // PixVerse V7 uses `quality`
        let pv_2k = build_kie_video_create_task_payload_with_refs(
            "pixverse-v7/reference-to-video", "p", "9:16", 5, false, Some("https://cdn.example/a.png"), &[], None, Some("2k"),
        );
        assert_eq!(pv_2k["input"]["quality"], "2k");
        assert!(pv_2k["input"].get("resolution").is_none());

        // Seedance 2.6 & Kling 4.0 support 4k, Wan 2.7 supports 1080p, Muse 2.0 stays 720p
        let sd26_4k = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6", "p", "9:16", 5, true, None, &[], None, Some("4k"),
        );
        assert_eq!(sd26_4k["input"]["resolution"], "4k");
        let k4_4k = build_kie_video_create_task_payload_with_refs(
            "kling-4.0/reference-to-video", "p", "9:16", 5, true, None, &[], None, Some("4k"),
        );
        assert_eq!(k4_4k["input"]["resolution"], "4k");
        let wan_1080 = build_kie_video_create_task_payload_with_refs(
            "wan/2-7-r2v", "p", "9:16", 5, true, None, &[], None, Some("1080p"),
        );
        assert_eq!(wan_1080["input"]["resolution"], "1080p");
        let muse_fixed = build_kie_video_create_task_payload_with_refs(
            "muse/video-2-0", "p", "9:16", 5, true, None, &[], None, Some("1080p"),
        );
        assert_eq!(muse_fixed["input"]["resolution"], "720p");

        // LTX 2.5 Fast caps non-audio duration to 10s at 1440p
        let ltx_1440 = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video", "p", "9:16", 16, false, Some("https://cdn.example/a.png"), &[], None, Some("1440p"),
        );
        assert_eq!(ltx_1440["input"]["resolution"], "1440p");
        assert_eq!(ltx_1440["input"]["duration"], 10);
    }

    #[test]
    fn parse_kie_video_record_info_handles_nested_and_direct_urls() {
        let v1 = json!({
            "code": 200,
            "data": {
                "state": "success",
                "resultJson": "{\"resultUrls\":[\"https://cdn.kie.ai/v1.mp4\"]}"
            }
        });
        assert_eq!(
            parse_kie_video_record_info_urls(&v1).unwrap(),
            vec!["https://cdn.kie.ai/v1.mp4"]
        );

        let v2 = json!({
            "code": 200,
            "data": {
                "state": "success",
                "videoUrl": "https://cdn.kie.ai/v2.mp4"
            }
        });
        assert_eq!(
            parse_kie_video_record_info_urls(&v2).unwrap(),
            vec!["https://cdn.kie.ai/v2.mp4"]
        );
    }

    #[test]
    fn shorts_project_persistence_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("bp_shorts_test_{}.json", now_epoch_ms()));
        let req = PlanShortsRequest {
            topic: "성수동 말차라떼 신메뉴".to_string(),
            instructions: None,
            video_format: "short".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: "veo3_fast".to_string(),
            duration_sec: 8,
            scene_count: 1,
            with_audio: true,
            business_id: Some("biz_1".to_string()),
            business_context: None,
            quality_directives: vec![],
            ref_image_path: None,
            image_provider: None,
            image_model: None,
            generate_first_frames: false,
            text_model: None,
            ..Default::default()
        };
        let raw = r##"{"title":"말차라떼 쇼츠","hook_line":"지금 성수동 난리난 신메뉴","caption":"부드러운 말차","hashtags":["#성수카페","말차라떼"],"scenes":[{"role":"hook","duration_sec":8,"narration":"한 모금에 반하는 맛","on_screen_text":"성수동 신메뉴","camera_motion":"slow push-in","visual_prompt":"Vertical 9:16 macro pour of iced matcha latte"}]}"##;
        let parsed = parse_shorts_plan_json(raw, &req).unwrap();
        let saved = upsert_shorts_project_in(&tmp, parsed).unwrap();
        assert_eq!(saved.hashtags, vec!["성수카페", "말차라떼"]);
        let loaded = load_shorts_projects_from(&tmp).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, saved.id);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn long_form_plan_supports_up_to_12_scenes_and_backfills_first_frame_prompt() {
        let req = PlanShortsRequest {
            topic: "커피 농장에서 한 잔의 에스프레소까지 브랜드 다큐".to_string(),
            instructions: None,
            video_format: "long".to_string(),
            aspect_ratio: "16:9".to_string(),
            model: "bytedance/seedance-2-fast".to_string(),
            duration_sec: 8,
            scene_count: 8,
            with_audio: true,
            business_id: None,
            business_context: None,
            quality_directives: vec![],
            ref_image_path: None,
            image_provider: None,
            image_model: None,
            generate_first_frames: false,
            text_model: None,
            ..Default::default()
        };
        let prompt = build_shorts_plan_prompt(&req);
        assert!(prompt.contains("8개"));
        assert!(prompt.contains("Widescreen 16:9"));
        assert!(prompt.contains("장편 스토리보드 구성 및 연속성"));
        assert!(prompt.contains("비주얼 바이블 & 씬 연속성"));

        let raw = r##"{"title":"에스프레소 여정","hook_line":"한 잔에 담긴 1200km","style_direction":"warm film","caption":"브랜드 필름","hashtags":["브랜드필름"],"scenes":[
            {"role":"hook","duration_sec":8,"visual_prompt":"Widescreen 16:9 misty coffee farm at sunrise"},
            {"role":"setup","duration_sec":8,"visual_prompt":"Widescreen 16:9 farmers picking ripe cherries"},
            {"role":"body","duration_sec":8,"visual_prompt":"Widescreen 16:9 sun-dried coffee beans"},
            {"role":"detail","duration_sec":8,"visual_prompt":"Widescreen 16:9 roasting drum spinning"},
            {"role":"climax","duration_sec":8,"visual_prompt":"Widescreen 16:9 golden espresso extraction"},
            {"role":"ending","duration_sec":8,"visual_prompt":"Widescreen 16:9 warm cafe counter"}
        ]}"##;
        let parsed = parse_shorts_plan_json(raw, &req).unwrap();
        assert_eq!(parsed.video_format, "long");
        assert_eq!(parsed.scenes.len(), 6);
        assert!(parsed.scenes.iter().all(|s| !s.first_frame_prompt.trim().is_empty()));
        assert!(parsed.scenes[0]
            .first_frame_prompt
            .contains("misty coffee farm at sunrise"));
    }

    #[test]
    fn parse_shorts_plan_unwraps_cli_json_envelope_and_rejects_empty_scenes() {
        let req = PlanShortsRequest {
            topic: "업체 소개 영상".to_string(),
            instructions: None,
            video_format: "short".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: "bytedance/seedance-2-5-flash".to_string(),
            duration_sec: 8,
            scene_count: 1,
            with_audio: true,
            business_id: Some("biz_1".to_string()),
            business_context: Some(BusinessContext {
                name: "성수 브루잉 카페".to_string(),
                category: "스페셜티 카페".to_string(),
                description: "직접 로스팅한 원두와 수제 말차라떼 전문점".to_string(),
                ref_images: vec![crate::gemini::BusinessContextImage {
                    index: 0,
                    label: "매장 외관".to_string(),
                }],
                image_ref_mode: "auto".to_string(),
            }),
            quality_directives: vec![],
            ref_image_path: None,
            image_provider: None,
            image_model: None,
            generate_first_frames: false,
            text_model: None,
            ..Default::default()
        };

        let prompt = build_shorts_plan_prompt(&req);
        assert!(prompt.contains("성수 브루잉 카페"));
        assert!(prompt.contains("스페셜티 카페"));
        assert!(prompt.contains("직접 로스팅한 원두와 수제 말차라떼 전문점"));
        assert!(prompt.contains("참고 사진 0: 매장 외관"));

        let envelope = r##"Loaded cached credentials.
{
  "status": "SUCCESS",
  "response": "```json\n{\"title\":\"성수 브루잉 카페 소개\",\"hook_line\":\"성수동 로스터리 숨은 맛집\",\"caption\":\"수제 말차라떼 한 잔\",\"hashtags\":[\"#성수브루잉\",\"말차라떼\"],\"scenes\":[{\"role\":\"hook\",\"duration_sec\":8,\"narration\":\"직접 볶은 원두 향 가득\",\"audio_prompt\":\"Voice: Korean narrator in late 20s, calm cozy tone; Background: quiet morning cafe ambience\",\"on_screen_text\":\"성수 브루잉 카페\",\"camera_motion\":\"slow push-in\",\"visual_prompt\":\"Vertical 9:16 warm morning shot of specialty coffee bar in Seongsu\"}]}\n```",
  "stats": {}
}"##;
        let parsed = parse_shorts_plan_json(envelope, &req).expect("should unwrap CLI envelope");
        assert_eq!(parsed.title, "성수 브루잉 카페 소개");
        assert_eq!(parsed.hook_line, "성수동 로스터리 숨은 맛집");
        assert_eq!(parsed.caption, "수제 말차라떼 한 잔");
        assert_eq!(parsed.hashtags, vec!["성수브루잉", "말차라떼"]);
        assert_eq!(parsed.scenes.len(), 1);
        assert_eq!(
            parsed.scenes[0].audio_prompt,
            "Voice: Korean narrator in late 20s, calm cozy tone; Background: quiet morning cafe ambience"
        );
        assert!(parsed.scenes[0].visual_prompt.contains("specialty coffee bar"));

        let no_scenes = r#"{"status":"SUCCESS","response":"{\"title\":\"빈 응답\"}","stats":{}}"#;
        let err = parse_shorts_plan_json(no_scenes, &req).unwrap_err();
        assert!(err.starts_with("PARSE_ERROR|"));

        // Planner prompt is decluttered: no shaman/hanbok/horror-school contamination
        assert!(!prompt.contains("부정 표현 금지"));
        assert!(!prompt.contains("빈 옷/접힌 한복"));
        assert!(!prompt.contains("폐교_본관"));
        assert!(prompt.contains("storyboard_beats"));
        assert!(prompt.contains("on_screen_text"));
        assert!(prompt.contains("narration"));
        assert!(prompt.contains("audio_prompt"));
        assert!(prompt.contains("audio_mode"));
        assert!(prompt.contains("sfx_only"));
        assert!(prompt.contains("dialogue"));

        let sfx_env = r#"{"status":"SUCCESS","response":"{\"title\":\"문 닫히는 공포\",\"scenes\":[{\"role\":\"hook\",\"duration_sec\":8,\"audio_mode\":\"sfx_only\",\"narration\":\"\",\"audio_prompt\":\"Soundscape: rusted metal door slamming shut, dust falling, low ominous rumble\",\"on_screen_text\":\"문을 열지 마\",\"visual_prompt\":\"Vertical 9:16 abandoned hallway\"}]}","stats":{}}"#;
        let parsed_sfx = parse_shorts_plan_json(sfx_env, &req).unwrap();
        assert_eq!(parsed_sfx.scenes[0].audio_mode, "sfx_only");
        assert!(parsed_sfx.scenes[0].narration.is_empty());
    }

    #[test]
    fn compose_kie_video_prompt_keeps_no_text_and_injects_narration() {
        let sc = ShortsScene {
            index: 0,
            role: "hook".to_string(),
            duration_sec: 8,
            narration: "부산 일월대신궁에서 편안한 상담을 만나보세요.".to_string(),
            on_screen_text: "강요 없는 진심 신점\n부산 일월대신궁".to_string(),
            camera_motion: "slow push-in".to_string(),
            visual_prompt: "Vertical 9:16 bright warm tea room, soft daylight".to_string(),
            ..Default::default()
        };

        let with_audio = compose_kie_video_prompt(&sc, true);
        assert!(with_audio.ends_with("no text, no watermark"));
        assert_eq!(with_audio.matches("no text, no watermark").count(), 1);
        assert!(with_audio.contains("부산 일월대신궁에서 편안한 상담을 만나보세요."));
        assert!(!with_audio.contains("강요 없는 진심 신점"));

        let muted = compose_kie_video_prompt(&sc, false);
        assert!(!muted.contains("Off-screen Korean voiceover"));
        assert!(muted.ends_with("no text, no watermark"));

        let horror_sc = ShortsScene {
            visual_prompt: "Vertical 9:16 horror hallway with trembling flashlight, no text, no watermark".to_string(),
            narration: "다들 그냥 빈 집인 줄 알았습니다.".to_string(),
            ..sc.clone()
        };
        let horror_prompt = compose_kie_video_prompt(&horror_sc, true);
        assert!(horror_prompt.contains("hushed"));
        assert!(horror_prompt.contains("suspenseful"));
        assert!(!horror_prompt.contains("warm, calm"));
        assert!(horror_prompt.ends_with("no text, no watermark"));
        assert_eq!(horror_prompt.matches("no text, no watermark").count(), 1);

        // Auto audio mode detection & non-narration prompt composition
        let dlg_sc = ShortsScene {
            audio_mode: "auto".to_string(),
            narration: "민수: 저기 소리 들렸어?\n지영: 잠깐 멈춰.".to_string(),
            audio_prompt: "Speakers: 민수=trembling breathy whisper, shallow gasps | 지영=terrified, shaky voice; Background: dark abandoned hallway".to_string(),
            ..sc.clone()
        };
        assert_eq!(resolve_scene_audio_mode(&dlg_sc, true), "dialogue");
        let dlg_prompt = compose_kie_video_prompt(&dlg_sc, true);
        assert!(dlg_prompt.contains("Korean on-screen dialogue:"));
        assert!(dlg_prompt.contains("민수 (trembling breathy whisper, shallow gasps)"));
        assert!(dlg_prompt.contains("지영 (terrified, shaky voice)"));
        assert!(dlg_prompt.contains("Ambience: dark abandoned hallway"));
        assert!(dlg_prompt.contains("Natural lip-sync and expressive facial acting."));
        assert!(!dlg_prompt.contains("natural clear cinematic voice"));
        assert!(!dlg_prompt.contains("voiceover"));

        let narr_bg_sc = ShortsScene {
            audio_mode: "narration".to_string(),
            narration: "복도 끝에서 발소리가 들렸다.".to_string(),
            audio_prompt: "Voice: Korean male 30s, hushed shaky whisper; Background: cold wind whistling through broken glass".to_string(),
            ..sc.clone()
        };
        let narr_bg_prompt = compose_kie_video_prompt(&narr_bg_sc, true);
        assert!(narr_bg_prompt.contains("hushed shaky whisper"));
        assert!(narr_bg_prompt.contains("Ambience: cold wind whistling through broken glass"));
        assert!(narr_bg_prompt.contains("On-screen subjects act silently with natural expressions."));

        let sfx_sc = ShortsScene {
            audio_mode: "sfx_only".to_string(),
            narration: String::new(),
            audio_prompt: "Soundscape: heavy rain and distant thunder".to_string(),
            ..sc.clone()
        };
        assert_eq!(resolve_scene_audio_mode(&sfx_sc, true), "sfx_only");
        let sfx_prompt = compose_kie_video_prompt(&sfx_sc, true);
        assert!(sfx_prompt.contains("Ambient sound and SFX only: heavy rain and distant thunder."));
        assert!(sfx_prompt.contains("No spoken voiceover."));
        assert_eq!(resolve_scene_audio_mode(&sfx_sc, false), "silent");

        let cfg = RemotionEditorConfig {
            hook_style: "banner".to_string(),
            hook_font_size: 42,
            hook_text_color: "#FFFFFF".to_string(),
            hook_bg_color: "#2563EB".to_string(),
            hook_offset_y: 12,
            hook_start_sec: 0.5,
            hook_end_sec: 3.0,
            hook_all_scenes: true,
            video_scale: 1.15,
            video_pos_x: 2.0,
            video_pos_y: -3.0,
            color_brightness: 1.05,
            color_contrast: 1.12,
            color_saturate: 1.2,
            audio_volume: 0.8,
            audio_muted: false,
            ..Default::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let round: RemotionEditorConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(round, cfg);

        // Legacy JSON missing new Pro fields deserializes with defaults
        let legacy_cfg: RemotionEditorConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy_cfg.hook_style, "pill");
        assert_eq!(legacy_cfg.video_scale, 1.0);
        assert_eq!(legacy_cfg.audio_volume, 1.0);

        let sc_pro = ShortsScene {
            trim_start_sec: 0.3,
            trim_end_sec: 4.5,
            subtitle_cues: vec![ShortsSubtitleCue {
                id: "cue_1".to_string(),
                start_sec: 0.2,
                end_sec: 2.0,
                text: "첫 번째 자막".to_string(),
            }],
            ..sc
        };
        let sc_json = serde_json::to_string(&sc_pro).unwrap();
        let sc_round: ShortsScene = serde_json::from_str(&sc_json).unwrap();
        assert_eq!(sc_round, sc_pro);
    }

    #[test]
    fn fit_audio_to_duration_bounds_trims_and_pads_mp3() {
        let Some(ffmpeg) = find_ffmpeg_bin() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bp_audio_fit_test_{}", now_epoch_ms()));
        std::fs::create_dir_all(&dir).unwrap();

        let long_mp3 = dir.join("long.mp3");
        let gen_long = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=16",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "2",
            ])
            .arg(&long_mp3)
            .output()
            .unwrap();
        assert!(gen_long.status.success());
        let fit_long = fit_audio_to_duration_bounds(&long_mp3, 2.0, 14.8).unwrap();
        assert!(fit_long.is_some());
        let new_long = probe_video_duration_sec(&long_mp3).unwrap();
        assert!(new_long <= 14.9 && new_long >= 2.0, "expected <= 14.9s, got {}", new_long);

        let short_mp3 = dir.join("short.mp3");
        let gen_short = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "2",
            ])
            .arg(&short_mp3)
            .output()
            .unwrap();
        assert!(gen_short.status.success());
        let fit_short = fit_audio_to_duration_bounds(&short_mp3, 2.0, 14.8).unwrap();
        assert!(fit_short.is_some());
        let new_short = probe_video_duration_sec(&short_mp3).unwrap();
        assert!(new_short >= 2.0, "expected >= 2.0s, got {}", new_short);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_embedded_remotion_files_extracts_all_sources_and_manifest() {
        let dir = std::env::temp_dir().join(format!("bp_remotion_embed_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);

        let script = sync_embedded_remotion_files(&dir).unwrap();
        assert!(script.is_file());
        assert_eq!(script, dir.join("remotion/render.mjs"));

        let pkg = std::fs::read_to_string(dir.join("package.json")).unwrap();
        assert!(pkg.contains("@remotion/bundler"));
        assert!(pkg.contains("@remotion/renderer"));
        assert!(dir.join("remotion/tsconfig.json").is_file());
        assert!(dir.join("remotion/src/index.ts").is_file());
        assert!(dir.join("remotion/src/MotionComposition.tsx").is_file());
        assert!(dir.join("remotion/src/ShortsComposition.tsx").is_file());

        // Second sync is idempotent
        let script2 = sync_embedded_remotion_files(&dir).unwrap();
        assert_eq!(script2, script);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_node_spec_and_npm_cli_resolution_work() {
        let (archive, dir_name, node_rel) = managed_node_spec().expect("current platform spec");
        assert!(archive.contains(MANAGED_NODE_VERSION));
        assert!(dir_name.contains(MANAGED_NODE_VERSION));
        assert!(!node_rel.is_empty());

        let base = std::env::temp_dir().join(format!("bp_node_resolve_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&base);

        // Windows layout: node.exe + node_modules/npm/bin/npm-cli.js
        let win_node = base.join("win").join("node.exe");
        let win_cli = base.join("win").join("node_modules/npm/bin/npm-cli.js");
        std::fs::create_dir_all(win_cli.parent().unwrap()).unwrap();
        std::fs::write(&win_node, "").unwrap();
        std::fs::write(&win_cli, "").unwrap();
        let (bin, args) = find_npm_command(&win_node).expect("windows npm-cli");
        assert_eq!(bin, win_node);
        assert_eq!(args, vec![win_cli.to_string_lossy().to_string()]);

        // Unix layout: bin/node + lib/node_modules/npm/bin/npm-cli.js
        let unix_node = base.join("unix").join("bin/node");
        let unix_cli = base.join("unix").join("lib/node_modules/npm/bin/npm-cli.js");
        std::fs::create_dir_all(unix_node.parent().unwrap()).unwrap();
        std::fs::create_dir_all(unix_cli.parent().unwrap()).unwrap();
        std::fs::write(&unix_node, "").unwrap();
        std::fs::write(&unix_cli, "").unwrap();
        let (bin2, args2) = find_npm_command(&unix_node).expect("unix npm-cli");
        assert_eq!(bin2, unix_node);
        assert_eq!(
            PathBuf::from(&args2[0]).canonicalize().unwrap(),
            unix_cli.canonicalize().unwrap()
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn build_consistent_first_frame_prompt_injects_style_and_continuity_lock() {
        let proj = ShortsProject {
            id: "s_cont".to_string(),
            title: "폐교".to_string(),
            topic: "폐교 탐험".to_string(),
            video_format: "long".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: DEFAULT_SHORTS_MODEL.to_string(),
            resolution: default_video_resolution(),
            duration_sec: 10,
            with_audio: true,
            business_id: None,
            image_provider: None,
            image_model: None,
            hook_line: String::new(),
            caption: String::new(),
            hashtags: vec![],
            style_direction: "4 Korean friends in their 20s wearing dark casual jackets".to_string(),
            series_id: None,
            series_title: None,
            part_number: 1,
            total_parts: 1,
            parent_project_id: None,
            sequel_recap: String::new(),
            visual_anchors: vec![],
            character_bibles: vec![
                ShortsVisualBibleItem {
                    name: "민수".to_string(),
                    prompt: "Korean man early 20s wearing black windbreaker".to_string(),
                    path: Some("/tmp/char_minsu.jpg".to_string()),
                    ..Default::default()
                },
                ShortsVisualBibleItem {
                    name: "지영".to_string(),
                    prompt: "Korean woman early 20s wearing olive jacket".to_string(),
                    path: Some("/tmp/char_jiyoung.jpg".to_string()),
                    ..Default::default()
                },
            ],
            background_bibles: vec![
                ShortsVisualBibleItem {
                    name: "폐교_본관".to_string(),
                    prompt: "Empty abandoned Korean school exterior and 3rd floor hallway".to_string(),
                    path: Some("/tmp/bg_school.jpg".to_string()),
                    ..Default::default()
                },
            ],
            voice_refs: vec![],
            scenes: vec![
                ShortsScene {
                    index: 0,
                    role: "hook".to_string(),
                    duration_sec: 10,
                    narration: "민수: 여기 맞지?".to_string(),
                    audio_mode: "dialogue".to_string(),
                    audio_prompt: "Speakers: 민수=young Korean male, hushed | 지영=young Korean female, nervous".to_string(),
                    on_screen_text: String::new(),
                    camera_motion: String::new(),
                    visual_prompt: "Vertical 9:16 abandoned school hallway".to_string(),
                    image_guidance: "어두운 3층 복도에서 4명이 손전등을 비추며 이동".to_string(),
                    first_frame_prompt: "Vertical 9:16 four friends entering hallway".to_string(),
                    storyboard_beats: vec![],
                    storyboard_sheet_path: None,
                    transition_from_prev: "cut".to_string(),
                    characters: vec!["민수".to_string(), "지영".to_string()],
                    backgrounds: vec!["폐교_본관".to_string()],
                    character_state: "dry jackets, holding flashlights forward".to_string(),
                    ref_image_path: Some("/tmp/anchor.png".to_string()),
                    audio_path: None,
                    audio_url: None,
                    raw_video_path: None,
                    video_path: None,
                    video_url: None,
                    model: None,
                    task_id: None,
                    status: "planned".to_string(),
                    error_message: None,
                    trim_start_sec: 0.0,
                    trim_end_sec: 0.0,
                    subtitle_cues: vec![],
                },
                ShortsScene {
                    index: 1,
                    role: "climax".to_string(),
                    duration_sec: 10,
                    narration: "민수: 뒤돌아보지 마!\n지영: 누가 잡았어!".to_string(),
                    audio_mode: "dialogue".to_string(),
                    audio_prompt: "Speakers: 민수=young Korean male, panicked | 지영=young Korean female, trembling".to_string(),
                    on_screen_text: String::new(),
                    camera_motion: String::new(),
                    visual_prompt: "Vertical 9:16 close-up of the same four friends looking back".to_string(),
                    image_guidance: String::new(),
                    first_frame_prompt: "Vertical 9:16 close-up of friends frozen in fear".to_string(),
                    storyboard_beats: vec![],
                    storyboard_sheet_path: None,
                    transition_from_prev: "cut".to_string(),
                    characters: vec!["민수".to_string()],
                    backgrounds: vec!["폐교_본관".to_string()],
                    character_state: "sweating, damp collar, flashlight pointed down".to_string(),
                    ref_image_path: None,
                    audio_path: None,
                    audio_url: None,
                    raw_video_path: None,
                    video_path: None,
                    video_url: None,
                    model: None,
                    task_id: None,
                    status: "planned".to_string(),
                    error_message: None,
                    trim_start_sec: 0.0,
                    trim_end_sec: 0.0,
                    subtitle_cues: vec![],
                },
            ],
            remotion_config: None,
            rendered_video_path: None,
            confirmed: false,
            uploads: vec![],
            created_at: 0,
            updated_at: 0,
        };

        let p = build_consistent_first_frame_prompt(
            &proj,
            1,
            &[
                "Character sheet: 민수".to_string(),
                "Background sheet: 폐교_본관".to_string(),
            ],
        );
        assert!(p.contains("REFERENCE SHEETS: Reference #1 = Character sheet: 민수; Reference #2 = Background sheet: 폐교_본관."));
        assert!(p.contains("Match exact face, finished hairstyle, and full outfit from character sheets"));
        assert!(p.contains("render one full-bleed cinematic frame with natural lifelike expression"));
        assert!(!p.contains("NEVER copy the split-panel collage grid"));
        assert!(!p.contains("NEVER freeze into a blank or deadpan neutral stare"));
        assert!(p.contains("Emotional & vocal mood for facial expression:"));
        assert!(p.contains("sweating, damp collar, flashlight pointed down"));
        assert!(!p.contains("Continuing directly from the previous cut"));
        assert!(p.contains("Scene 2/2"));

        let cb_prompt = build_character_bible_sheet_prompt(&proj, &proj.character_bibles[0]);
        assert!(cb_prompt.contains("4-panel horizontal character sheet"));
        assert!(cb_prompt.contains("front face close-up portrait"));
        assert!(cb_prompt.contains("front, side profile, and 3/4 back views"));
        assert!(cb_prompt.contains("no heads in panels 2-4"));
        assert!(cb_prompt.contains("visible hands/fingers"));
        assert!(cb_prompt.contains("neutral mid-gray (#808080)"));
        assert!(cb_prompt.contains("no floor seam/gradients/cast shadows"));
        assert!(cb_prompt.contains("no backlighting"));
        assert!(cb_prompt.contains("no cinematic grading"));
        assert!(cb_prompt.contains("no text/labels/watermarks"));

        let cb_var_prompt =
            build_character_bible_sheet_prompt_with_face_ref(&proj, &proj.character_bibles[0], true);
        assert!(cb_var_prompt.contains("CRITICAL FACE LOCK (HAIR & OUTFIT VARIANT)"));
        assert!(!cb_prompt.to_ascii_lowercase().contains("actor"));

        let cb_src_prompt = build_character_bible_sheet_prompt_with_refs(
            &proj,
            &proj.character_bibles[0],
            false,
            true,
        );
        assert!(cb_src_prompt.contains("CRITICAL FACE LOCK (REFERENCE PHOTO)"));

        let cb_both_prompt = build_character_bible_sheet_prompt_with_refs(
            &proj,
            &proj.character_bibles[0],
            true,
            true,
        );
        assert!(cb_both_prompt.contains("ref #1"));
        assert!(cb_both_prompt.contains("ref #2"));

        let mut keep_head_item = proj.character_bibles[0].clone();
        keep_head_item.keep_head_in_turnaround = true;
        let cb_keep_head = build_character_bible_sheet_prompt(&proj, &keep_head_item);
        assert!(cb_keep_head.contains("including full head and hair"));
        assert!(!cb_keep_head.contains("no heads in panels 2-4"));

        let plan_prompt = build_shorts_plan_prompt(&PlanShortsRequest {
            topic: "테스트".to_string(),
            ..Default::default()
        });
        assert!(plan_prompt.contains("완성된 헤어스타일"));
        assert!(plan_prompt.contains("<이름>_<착장/헤어명>"));
        assert!(plan_prompt.contains("keep_head_in_turnaround"));
        assert!(plan_prompt.contains("slightly parted lips"));
        assert!(plan_prompt.contains("실존 인물·연예인·브랜드 이름 금지"));

        let bb_prompt = build_background_bible_sheet_prompt(&proj, &proj.background_bibles[0], true);
        assert!(bb_prompt.contains("zero people"));
        assert!(bb_prompt.contains("ANTI-CLONE"));
        assert!(bb_prompt.contains("collage reference sheet"));

        let (payload, ratios) =
            build_unified_seed_audio_payload(&proj, &[(0, 10, "dialogue"), (1, 10, "dialogue")]);
        assert_eq!(payload["model"], SEED_AUDIO_1_5_MODEL);
        let script = payload["input"]["prompt"].as_str().unwrap();
        assert!(script.contains("[Speakers]"));
        assert!(script.contains("[Pause]"));
        assert_eq!(script.matches("민수:").count() >= 2, true);
        assert_eq!(ratios.len(), 1);
        assert!((ratios[0] - 0.5).abs() < 0.02);
    }

    #[test]
    fn find_optimal_audio_cut_points_picks_quiet_valley_over_speech() {
        // 100 frames = 10.0s; loud everywhere except quiet valley at 4.2s..4.8s
        let mut rms = vec![0.45f64; 100];
        for i in 42..=48 {
            rms[i] = 0.01;
        }
        let cuts = find_optimal_audio_cut_points(&rms, 0.1, 10.0, &[0.5]);
        assert_eq!(cuts.len(), 1);
        assert!(
            cuts[0] >= 4.2 && cuts[0] <= 4.8,
            "expected valley cut in [4.2, 4.8], got {}",
            cuts[0]
        );
    }

    #[test]
    fn slice_master_audio_into_scenes_splits_mp3_at_quiet_gap() {
        let Some(ffmpeg) = find_ffmpeg_bin() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bp_slice_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let master = dir.join("master.mp3");
        let s1 = dir.join("s1.mp3");
        let s2 = dir.join("s2.mp3");
        let s3 = dir.join("s3.mp3");

        // 3s tone + 1.5s silence + 3s tone + 1.5s silence + 3s tone = 12.0s total
        let gen = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=mono:d=1.5",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=520:duration=3",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=mono:d=1.5",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=600:duration=3",
                "-filter_complex",
                "[0:a][1:a][2:a][3:a][4:a]concat=n=5:v=0:a=1[out]",
                "-map",
                "[out]",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "2",
            ])
            .arg(&master)
            .output()
            .unwrap();
        assert!(gen.status.success());

        let segs = slice_master_audio_into_scenes(
            &master,
            &[0.33, 0.66],
            &[s1.clone(), s2.clone(), s3.clone()],
        )
        .unwrap()
        .expect("should slice");
        assert_eq!(segs.len(), 3);
        assert!(segs[0].1 >= 2.8 && segs[0].1 <= 4.7, "cut1={}", segs[0].1);
        assert!(segs[1].1 >= 7.3 && segs[1].1 <= 9.2, "cut2={}", segs[1].1);

        let measure_rms = |p: &Path| -> f64 {
            let pcm = std::process::Command::new(&ffmpeg)
                .args(["-v", "error", "-i"])
                .arg(p)
                .args(["-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
                .output()
                .unwrap();
            assert!(pcm.status.success() && pcm.stdout.len() > 2);
            let samples = pcm.stdout.len() / 2;
            let sum_sq: f64 = pcm
                .stdout
                .chunks_exact(2)
                .map(|b| {
                    let s = i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0;
                    s * s
                })
                .sum();
            (sum_sq / samples as f64).sqrt()
        };

        for (i, sp) in [&s1, &s2, &s3].iter().enumerate() {
            assert!(sp.is_file(), "slice {} missing", i + 1);
            let dur = probe_video_duration_sec(sp).unwrap();
            assert!(dur >= 2.8, "slice {} duration={}", i + 1, dur);
            let rms = measure_rms(sp);
            assert!(rms > 0.05, "slice {} is unexpectedly silent (rms={})", i + 1, rms);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_sequel_draft_inherits_visual_anchors_voice_refs_and_recap() {
        let dir = std::env::temp_dir().join(format!("bp_sequel_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        let ep1_dir = dir.join("shorts_ep1");
        std::fs::create_dir_all(&ep1_dir).unwrap();
        let img1 = ep1_dir.join("scene1.png");
        let img2 = ep1_dir.join("scene2.png");
        let aud1 = ep1_dir.join("voice1.mp3");
        std::fs::write(&img1, b"img1").unwrap();
        std::fs::write(&img2, b"img2").unwrap();
        std::fs::write(&aud1, b"mp3data").unwrap();

        let ep1_char = ep1_dir.join("char_minsu.jpg");
        let ep1_bg = ep1_dir.join("bg_school.jpg");
        std::fs::write(&ep1_char, b"char1").unwrap();
        std::fs::write(&ep1_bg, b"bg1").unwrap();

        let ep1 = ShortsProject {
            id: "shorts_ep1".to_string(),
            title: "폐교 탐험 1화".to_string(),
            topic: "폐교 3층 탐험".to_string(),
            video_format: "long".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: DEFAULT_SHORTS_MODEL.to_string(),
            resolution: default_video_resolution(),
            duration_sec: 10,
            with_audio: true,
            business_id: None,
            image_provider: Some("gemini".to_string()),
            image_model: None,
            hook_line: "아무도 없던 3층 복도".to_string(),
            caption: String::new(),
            hashtags: vec!["공포".to_string()],
            style_direction: "4 Korean friends wearing dark casual jackets".to_string(),
            series_id: None,
            series_title: None,
            part_number: 1,
            total_parts: 1,
            parent_project_id: None,
            sequel_recap: String::new(),
            visual_anchors: vec![],
            character_bibles: vec![ShortsVisualBibleItem {
                name: "민수".to_string(),
                prompt: "Korean man in black jacket".to_string(),
                path: Some(ep1_char.to_string_lossy().to_string()),
                keep_head_in_turnaround: true,
                source_ref_path: Some(ep1_char.to_string_lossy().to_string()),
            }],
            background_bibles: vec![ShortsVisualBibleItem {
                name: "폐교_본관".to_string(),
                prompt: "Empty abandoned Korean school".to_string(),
                path: Some(ep1_bg.to_string_lossy().to_string()),
                ..Default::default()
            }],
            voice_refs: vec![],
            scenes: vec![
                ShortsScene {
                    index: 0,
                    role: "hook".to_string(),
                    duration_sec: 10,
                    narration: "민수: 여기 맞지?\n지영: 손전등 좀 비춰줘.".to_string(),
                    audio_mode: "dialogue".to_string(),
                    audio_prompt: "Speakers: 민수=young Korean male, hushed | 지영=young Korean female, nervous".to_string(),
                    on_screen_text: String::new(),
                    camera_motion: String::new(),
                    visual_prompt: "Vertical 9:16 dark school hallway".to_string(),
                    image_guidance: String::new(),
                    first_frame_prompt: "Vertical 9:16 hallway opening".to_string(),
                    storyboard_beats: vec![],
                    storyboard_sheet_path: None,
                    transition_from_prev: "cut".to_string(),
                    characters: vec!["민수".to_string()],
                    backgrounds: vec!["폐교_본관".to_string()],
                    character_state: String::new(),
                    ref_image_path: Some(img1.to_string_lossy().to_string()),
                    audio_path: Some(aud1.to_string_lossy().to_string()),
                    audio_url: None,
                    raw_video_path: None,
                    video_path: None,
                    video_url: None,
                    model: None,
                    task_id: None,
                    status: "done".to_string(),
                    error_message: None,
                    trim_start_sec: 0.0,
                    trim_end_sec: 0.0,
                    subtitle_cues: vec![],
                },
                ShortsScene {
                    index: 1,
                    role: "climax".to_string(),
                    duration_sec: 10,
                    narration: "민수: 문이 닫혔어!".to_string(),
                    audio_mode: "dialogue".to_string(),
                    audio_prompt: "Speakers: 민수=young Korean male, panicked".to_string(),
                    on_screen_text: String::new(),
                    camera_motion: String::new(),
                    visual_prompt: "Vertical 9:16 door slams shut".to_string(),
                    image_guidance: String::new(),
                    first_frame_prompt: "Vertical 9:16 door frame".to_string(),
                    storyboard_beats: vec![],
                    storyboard_sheet_path: None,
                    transition_from_prev: "continuous".to_string(),
                    characters: vec!["민수".to_string()],
                    backgrounds: vec!["폐교_본관".to_string()],
                    character_state: "panicked, breathless".to_string(),
                    ref_image_path: Some(img2.to_string_lossy().to_string()),
                    audio_path: Some(aud1.to_string_lossy().to_string()),
                    audio_url: None,
                    raw_video_path: None,
                    video_path: None,
                    video_url: None,
                    model: None,
                    task_id: None,
                    status: "done".to_string(),
                    error_message: None,
                    trim_start_sec: 0.0,
                    trim_end_sec: 0.0,
                    subtitle_cues: vec![],
                },
            ],
            remotion_config: None,
            rendered_video_path: None,
            confirmed: false,
            uploads: vec![],
            created_at: 1,
            updated_at: 1,
        };

        let (ep1_updated, ep2) =
            build_sequel_draft_from_series(&[ep1], "shorts_ep1", &dir).unwrap();
        assert_eq!(ep2.part_number, 2);
        assert_eq!(ep2.total_parts, 2);
        assert_eq!(ep2.series_id, ep1_updated.series_id);
        assert_eq!(ep2.parent_project_id.as_deref(), Some("shorts_ep1"));
        assert_eq!(ep2.visual_anchors.len(), 2);
        assert!(ep2.visual_anchors.iter().all(|a| Path::new(&a.path).is_file()));
        assert_eq!(ep2.character_bibles.len(), 1);
        assert!(ep2.character_bibles[0].path.as_deref().is_some_and(|p| Path::new(p).is_file()));
        assert_eq!(ep2.background_bibles.len(), 1);
        assert!(ep2.background_bibles[0].path.as_deref().is_some_and(|p| Path::new(p).is_file()));
        assert_eq!(ep2.voice_refs.len(), 2);
        assert!(ep2.voice_refs.iter().any(|v| v.speaker == "민수" && Path::new(&v.audio_path).is_file()));
        assert!(ep2.sequel_recap.contains("1화"));

        // Verify sequel plan prompt + voice cloning payload injection
        let req = PlanShortsRequest {
            topic: "지하실로 내려가는 두 번째 밤".to_string(),
            part_number: Some(2),
            total_parts: Some(2),
            parent_project_id: Some("shorts_ep1".to_string()),
            series_title: ep2.series_title.clone(),
            sequel_recap: Some(ep2.sequel_recap.clone()),
            inherited_style_direction: Some(ep2.style_direction.clone()),
            voice_refs: ep2.voice_refs.clone(),
            ..Default::default()
        };
        let plan_prompt = build_shorts_plan_prompt(&req);
        assert!(plan_prompt.contains("후속편 이어쓰기 모드"));
        assert!(plan_prompt.contains("민수"));

        let mut sp_map = HashMap::new();
        sp_map.insert("민수".to_string(), 1usize);
        let urls = vec!["https://example.com/minsu_ep1.mp3".to_string()];
        let p_with_ref = build_seed_audio_payload_with_refs(
            "민수: 조용히 해.",
            8,
            "dialogue",
            "Speakers: 민수=young Korean male, hushed",
            "dark hallway",
            "",
            "폐교",
            &urls,
            &sp_map,
        );
        assert_eq!(p_with_ref["input"]["reference_audio_urls"][0], "https://example.com/minsu_ep1.mp3");
        assert!(p_with_ref["input"]["prompt"].as_str().unwrap().contains("reference audio #1"));

        let p_no_ref = build_seed_audio_payload(
            "민수: 조용히 해.",
            8,
            "dialogue",
            "Speakers: 민수=young Korean male, hushed",
            "dark hallway",
            "",
            "폐교",
        );
        assert!(p_no_ref["input"].get("reference_audio_urls").is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_scene_bible_refs_filters_to_scene_characters_and_backgrounds() {
        let dir = std::env::temp_dir().join(format!("bp_bible_filter_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let c1 = dir.join("minsu.jpg");
        let c2 = dir.join("jiyoung.jpg");
        let bg1 = dir.join("school.jpg");
        std::fs::write(&c1, b"1").unwrap();
        std::fs::write(&c2, b"2").unwrap();
        std::fs::write(&bg1, b"3").unwrap();

        let proj = ShortsProject {
            id: "s_bf".to_string(),
            title: "t".to_string(),
            topic: "t".to_string(),
            video_format: "long".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: DEFAULT_SHORTS_MODEL.to_string(),
            resolution: default_video_resolution(),
            duration_sec: 8,
            with_audio: true,
            business_id: None,
            image_provider: None,
            image_model: None,
            hook_line: String::new(),
            caption: String::new(),
            hashtags: vec![],
            style_direction: String::new(),
            series_id: None,
            series_title: None,
            part_number: 1,
            total_parts: 1,
            parent_project_id: None,
            sequel_recap: String::new(),
            visual_anchors: vec![],
            character_bibles: vec![
                ShortsVisualBibleItem {
                    name: "민수".to_string(),
                    prompt: "male".to_string(),
                    path: Some(c1.to_string_lossy().to_string()),
                    ..Default::default()
                },
                ShortsVisualBibleItem {
                    name: "지영".to_string(),
                    prompt: "female".to_string(),
                    path: Some(c2.to_string_lossy().to_string()),
                    ..Default::default()
                },
            ],
            background_bibles: vec![ShortsVisualBibleItem {
                name: "폐교".to_string(),
                prompt: "empty school".to_string(),
                path: Some(bg1.to_string_lossy().to_string()),
                ..Default::default()
            }],
            voice_refs: vec![],
            scenes: vec![ShortsScene {
                characters: vec!["민수".to_string()],
                backgrounds: vec!["폐교".to_string()],
                ..Default::default()
            }],
            remotion_config: None,
            rendered_video_path: None,
            confirmed: false,
            uploads: vec![],
            created_at: 0,
            updated_at: 0,
        };

        let refs = resolve_scene_bible_refs(&proj, 0);
        assert_eq!(refs.len(), 2);
        assert!(refs[0].0.contains("민수"));
        assert!(refs[1].0.contains("폐교"));
        assert!(!refs.iter().any(|(l, _)| l.contains("지영")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_kie_video_payload_with_refs_wires_multiref_arrays() {
        let extras = vec![
            ("Character sheet: 민수".to_string(), "https://cdn.example/c1.jpg".to_string()),
            ("Background sheet: 폐교".to_string(), "https://cdn.example/bg1.jpg".to_string()),
        ];
        let sd = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-fast",
            "Wide hallway push-in",
            "9:16",
            8,
            false,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            None,
            None,
        );
        assert_eq!(sd["input"]["reference_image_urls"].as_array().unwrap().len(), 3);
        assert!(sd["input"].get("first_frame_url").is_none());
        let sd_prompt = sd["input"]["prompt"].as_str().unwrap();
        assert!(sd_prompt.contains("Start from @Image1."));
        assert!(sd_prompt.contains("Match character appearance and setting from @Image2 (Character sheet: 민수), @Image3 (Background sheet: 폐교)."));
        assert!(!sd_prompt.contains("NEVER lock or freeze"));
        assert!(!sd_prompt.contains(".."));

        let sd_dlg = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-fast",
            "Close-up hallway. Korean on-screen dialogue: 민수: \"거기 누구야?\"",
            "9:16",
            8,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            None,
        );
        let sd_dlg_prompt = sd_dlg["input"]["prompt"].as_str().unwrap();
        assert!(sd_dlg_prompt.contains("Sync lip-sync and performance to @Audio1."));
        assert!(!sd_dlg_prompt.contains("voiceover @Audio1"));

        let k4 = build_kie_video_create_task_payload_with_refs(
            "kling-4.0/reference-to-video",
            "Wide hallway push-in",
            "9:16",
            5,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            None,
        );
        assert_eq!(k4["input"]["image_urls"].as_array().unwrap().len(), 3);

        let pv = build_kie_video_create_task_payload_with_refs(
            "pixverse-v7/reference-to-video",
            "Wide hallway push-in",
            "9:16",
            8,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            None,
            None,
        );
        assert_eq!(pv["input"]["image_references"].as_array().unwrap().len(), 3);
        assert!(pv["input"]["prompt"].as_str().unwrap().contains("@scene @ref2 @ref3"));

        let muse = build_kie_video_create_task_payload_with_refs(
            "muse/video-2-0",
            "Wide hallway push-in",
            "9:16",
            5,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            None,
            None,
        );
        assert_eq!(muse["input"]["reference_images"].as_array().unwrap().len(), 3);

        let hw = build_kie_video_create_task_payload_with_refs(
            "happywan/video",
            "Wide hallway push-in",
            "9:16",
            5,
            false,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            None,
            None,
        );
        assert_eq!(hw["input"]["reference_image_urls"].as_array().unwrap().len(), 3);
        assert!(hw["input"].get("first_frame_url").is_none());

        let w27 = build_kie_video_create_task_payload_with_refs(
            "wan/2-7-r2v",
            "Wide hallway push-in",
            "9:16",
            5,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            None,
            None,
        );
        assert_eq!(w27["input"]["first_frame"], "https://cdn.example/f1.jpg");
        assert_eq!(w27["input"]["reference_image"].as_array().unwrap().len(), 3);

        let ltx = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video",
            "Wide hallway push-in",
            "9:16",
            10,
            true,
            Some("https://cdn.example/f1.jpg"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            None,
        );
        assert_eq!(ltx["input"]["image_url"], "https://cdn.example/f1.jpg");

        // 6 characters (including 도윤) + 1 background + opening frame + storyboard sheet
        let cast_extras: Vec<(String, String)> = [
            "Storyboard 4x2 (8-panel) progression guide",
            "Character sheet: 민수",
            "Character sheet: 지영",
            "Character sheet: 태현",
            "Character sheet: 서연",
            "Character sheet: 도윤",
            "Character sheet: 간호사좀비",
            "Background sheet: 폐교_지하복도",
        ]
        .iter()
        .enumerate()
        .map(|(i, lbl)| ((*lbl).to_string(), format!("https://cdn.example/r{}.jpg", i + 2)))
        .collect();

        let sd26f_full = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            "Corridor chase",
            "9:16",
            10,
            true,
            Some("https://cdn.example/f1.jpg"),
            &cast_extras,
            None,
            Some("1080p"),
        );
        assert_eq!(sd26f_full["input"]["reference_image_urls"].as_array().unwrap().len(), 9);
        assert!(sd26f_full["input"]["prompt"].as_str().unwrap().contains("도윤"));

        let wan_capped = build_kie_video_create_task_payload_with_refs(
            "wan/2-7-r2v",
            "Corridor chase",
            "9:16",
            8,
            true,
            Some("https://cdn.example/f1.jpg"),
            &cast_extras,
            None,
            Some("1080p"),
        );
        assert_eq!(wan_capped["input"]["reference_image"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn storyboard_8panel_sheet_prompt_parser_and_video_wiring_work() {
        assert_eq!(storyboard_grid_for_count(4), (2, 2, 4));
        assert_eq!(storyboard_grid_for_count(8), (4, 2, 8));
        assert_eq!(storyboard_grid_for_count(12), (4, 3, 12));
        assert_eq!(storyboard_grid_for_count(16), (4, 4, 16));

        let raw = r#"{
            "title": "카페 스토리",
            "scenes": [{
                "index": 0,
                "role": "hook",
                "duration_sec": 9,
                "character_state": "All five friends holding flashlights, Minsu leads",
                "visual_prompt": "Warm sunlit cafe pour-over coffee",
                "first_frame_prompt": "Wide shot of barista lifting copper kettle",
                "storyboard_beats": [
                    "[0.0-1.5s] Wide kettle lift",
                    "Beat 2: Push-in to spout",
                    "Beat 3: Water spirals onto bloom",
                    "Beat 4: Steam rises close-up",
                    "Beat 5: Barista focused eyes",
                    "Beat 6: Amber drip into carafe",
                    "Beat 7: Soft sunlit table pan",
                    "Beat 8: Cup lifted from counter",
                    "Beat 9: Cup served smiling"
                ]
            }]
        }"#;
        let req = PlanShortsRequest {
            topic: "카페".to_string(),
            scene_count: 1,
            ..Default::default()
        };
        let proj = parse_shorts_plan_json(raw, &req).unwrap();
        assert_eq!(proj.scenes[0].storyboard_beats.len(), 9);
        assert_eq!(proj.scenes[0].storyboard_sheet_path, None);

        let sb_prompt = build_storyboard_sheet_prompt(
            &proj,
            0,
            &["Scene opening frame (Panel 1)".to_string()],
            true,
        );
        assert!(sb_prompt.contains("Storyboard sheet (4x3 grid, 9 chronological panels, left-to-right top-to-bottom):"));
        assert!(sb_prompt.contains("Row 1 (left to right): 1. Wide kettle lift | 2. Push-in to spout | 3. Water spirals onto bloom | 4. Steam rises close-up"));
        assert!(sb_prompt.contains("Row 2 (left to right): 5. Barista focused eyes | 6. Amber drip into carafe | 7. Soft sunlit table pan | 8. Cup lifted from counter"));
        assert!(sb_prompt.contains("Row 3 (left to right): 9. Cup served smiling"));
        assert!(sb_prompt.contains("Clean black-and-white pencil-and-ink film storyboard on white paper, exact 4x3 grid of 9 equal framed panels."));
        assert!(sb_prompt.contains("Expressive dynamic figure drawing"));
        // Pure chronological storyboard sheet: no refs, no style override, no timestamps/labels, no silhouettes/arrows
        assert!(!sb_prompt.contains("REFERENCE IMAGES"));
        assert!(!sb_prompt.contains("Style:"));
        assert!(!sb_prompt.contains("[0.0-"));
        assert!(!sb_prompt.contains("Beat 2:"));
        assert!(!sb_prompt.contains("Beat 9:"));
        assert!(!sb_prompt.contains("silhouettes"));
        assert!(!sb_prompt.contains("-> arrows"));
        assert!(!sb_prompt.contains("All five friends"));

        // Sanitizer strips leading time tags and Beat/Panel/Cut/Shot labels without distorting action words
        assert_eq!(
            sanitize_beat_for_still_image("[0.0-1.5s] Beat 2: slow push-in toward the open door"),
            "slow push-in toward the open door"
        );
        assert_eq!(
            sanitize_beat_for_still_image("0.0-2.0s: Panel 3. Wide shot as she sprints forward"),
            "Wide shot as she sprints forward"
        );
        assert_eq!(
            sanitize_beat_for_still_image("Cut 4) Close-up reaction with wide eyes"),
            "Close-up reaction with wide eyes"
        );

        // Planner JSON example is genre-neutral and free of hardcoded horror/school wording
        let plan_prompt = build_shorts_plan_prompt(&PlanShortsRequest {
            topic: "카페".to_string(),
            ..Default::default()
        });
        assert!(!plan_prompt.contains("폐교_본관"));
        assert!(!plan_prompt.contains("slight camera push-in"));

        // Timed shot-by-shot timeline IS injected into the VIDEO prompt with labels stripped
        let vid_prompt = compose_kie_video_prompt(&proj.scenes[0], true);
        assert!(vid_prompt.contains("Timeline (0.0s-9.0s, in order):"));
        assert!(vid_prompt.contains("[0.0-1.0s] Wide kettle lift"));
        assert!(vid_prompt.contains("[8.0-9.0s] Cup served smiling"));
        assert!(!vid_prompt.contains("Beat 9:"));
        assert!(vid_prompt.ends_with("no text, no watermark"));

        // Fallback generates 8 panels in 2 rows for 8s duration when storyboard_beats is empty
        let mut empty_proj = proj.clone();
        empty_proj.scenes[0].duration_sec = 8;
        empty_proj.scenes[0].storyboard_beats.clear();
        let fb_prompt = build_storyboard_sheet_prompt(&empty_proj, 0, &[], false);
        assert!(fb_prompt.contains("Row 1 (left to right): 1. "));
        assert!(fb_prompt.contains("Row 2 (left to right): 5. "));
        assert!(fb_prompt.contains(" | 8. "));
        assert!(!fb_prompt.contains("[0.0-"));

        // Wiring dynamic 4x3 (12-panel) storyboard conti sketch as @Image2 across models
        let sb_extras = vec![
            (
                "Storyboard 4x3 (12-panel) conti guide".to_string(),
                "https://cdn.example/sb_12.jpg".to_string(),
            ),
            (
                "Character sheet: 민수".to_string(),
                "https://cdn.example/c1.jpg".to_string(),
            ),
        ];
        let sd = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            "Pour-over coffee clip",
            "9:16",
            12,
            true,
            Some("https://cdn.example/f1.jpg"),
            &sb_extras,
            None,
            Some("1080p"),
        );
        assert_eq!(sd["input"]["reference_image_urls"][0], "https://cdn.example/f1.jpg");
        assert_eq!(sd["input"]["reference_image_urls"][1], "https://cdn.example/sb_12.jpg");
        let sd_p = sd["input"]["prompt"].as_str().unwrap();
        assert!(sd_p.contains("Start from @Image1."));
        assert!(sd_p.contains("Use @Image2 (Storyboard 4x3 (12-panel) conti guide) only as a sequential shot-by-shot composition and motion guide"));
        assert!(!sd_p.contains("sketch lines"));
        assert!(!sd_p.contains("split-screen grids"));
        assert!(!sd_p.contains("panel borders"));
        assert!(!sd_p.contains("filmstrip frames"));

        let pv = build_kie_video_create_task_payload_with_refs(
            "pixverse-v7/reference-to-video",
            "Pour-over coffee clip",
            "9:16",
            12,
            true,
            Some("https://cdn.example/f1.jpg"),
            &sb_extras,
            None,
            Some("720p"),
        );
        assert_eq!(pv["input"]["image_references"][1]["ref_name"], "storyboard");
        assert!(pv["input"]["prompt"].as_str().unwrap().contains("Use @storyboard (Storyboard 4x3 (12-panel) conti guide) only as a sequential shot-by-shot composition and motion guide"));
        assert!(!pv["input"]["prompt"].as_str().unwrap().contains("sketch lines"));

        let wan = build_kie_video_create_task_payload_with_refs(
            "wan/2-7-r2v",
            "Pour-over coffee clip",
            "9:16",
            10,
            true,
            Some("https://cdn.example/f1.jpg"),
            &sb_extras,
            None,
            Some("1080p"),
        );
        assert!(wan["input"]["prompt"].as_str().unwrap().contains("Storyboard 4x3 (12-panel) conti guide"));

        // LTX keeps single opening frame in image_url (never the grid)
        let ltx = build_kie_video_create_task_payload_with_refs(
            "ltx/2-5-fast-audio-to-video",
            "Pour-over coffee clip",
            "9:16",
            8,
            true,
            Some("https://cdn.example/f1.jpg"),
            &sb_extras,
            Some("https://cdn.example/v1.mp3"),
            Some("720p"),
        );
        assert_eq!(ltx["input"]["image_url"], "https://cdn.example/f1.jpg");

        // 6 characters (including 도윤) + 1 background + opening frame + storyboard sheet
        let cast_extras: Vec<(String, String)> = [
            "Storyboard 4x2 (8-panel) progression guide",
            "Character sheet: 민수",
            "Character sheet: 지영",
            "Character sheet: 태현",
            "Character sheet: 서연",
            "Character sheet: 도윤",
            "Character sheet: 간호사좀비",
            "Background sheet: 폐교_지하복도",
        ]
        .iter()
        .enumerate()
        .map(|(i, lbl)| ((*lbl).to_string(), format!("https://cdn.example/r{}.jpg", i + 2)))
        .collect();

        let sd26f_full = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            "Corridor chase",
            "9:16",
            10,
            true,
            Some("https://cdn.example/f1.jpg"),
            &cast_extras,
            None,
            Some("1080p"),
        );
        assert_eq!(sd26f_full["input"]["reference_image_urls"].as_array().unwrap().len(), 9);
        assert!(sd26f_full["input"]["prompt"].as_str().unwrap().contains("도윤"));

        let wan_capped = build_kie_video_create_task_payload_with_refs(
            "wan/2-7-r2v",
            "Corridor chase",
            "9:16",
            8,
            true,
            Some("https://cdn.example/f1.jpg"),
            &cast_extras,
            None,
            Some("1080p"),
        );
        assert_eq!(wan_capped["input"]["reference_image"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn bible_and_scene_prompts_survive_z_image_980_byte_limit_with_distinct_identities() {
        let proj = ShortsProject {
            id: "s_zimg".to_string(),
            title: "테스트".to_string(),
            topic: "테스트".to_string(),
            video_format: "short".to_string(),
            aspect_ratio: "9:16".to_string(),
            model: DEFAULT_SHORTS_MODEL.to_string(),
            resolution: default_video_resolution(),
            duration_sec: 8,
            with_audio: true,
            business_id: None,
            image_provider: Some("kie".to_string()),
            image_model: Some("z-image".to_string()),
            hook_line: String::new(),
            caption: String::new(),
            hashtags: vec![],
            style_direction: "Photorealistic Korean thriller cinema".to_string(),
            series_id: None,
            series_title: None,
            part_number: 1,
            total_parts: 1,
            parent_project_id: None,
            sequel_recap: String::new(),
            visual_anchors: vec![],
            character_bibles: vec![
                ShortsVisualBibleItem {
                    name: "민수".to_string(),
                    prompt: "Single Korean man in his early 20s, sharp jawline, tanned skin, lean build, black windbreaker".to_string(),
                    path: None,
                    ..Default::default()
                },
                ShortsVisualBibleItem {
                    name: "지영".to_string(),
                    prompt: "Single Korean woman in her early 20s, oval face, fair skin, long black layered hair, olive jacket".to_string(),
                    path: None,
                    ..Default::default()
                },
            ],
            background_bibles: vec![ShortsVisualBibleItem {
                name: "폐교_본관".to_string(),
                prompt: "Abandoned Korean high school 3rd floor corridor with peeling green paint and cracked glass windows".to_string(),
                path: None,
                ..Default::default()
            }],
            voice_refs: vec![],
            scenes: vec![ShortsScene {
                first_frame_prompt: "Wide low-angle shot of Minsu and Jiyoung opening rusted school gate".to_string(),
                character_state: "holding flashlights, tense breath".to_string(),
                ..Default::default()
            }],
            remotion_config: None,
            rendered_video_path: None,
            confirmed: false,
            uploads: vec![],
            created_at: 0,
            updated_at: 0,
        };

        let limit = image_gen::kie_prompt_max_bytes("z-image");
        let p_minsu = image_gen::compact_kie_prompt(
            &build_character_bible_sheet_prompt(&proj, &proj.character_bibles[0]),
            limit,
        );
        let p_jiyoung = image_gen::compact_kie_prompt(
            &build_character_bible_sheet_prompt(&proj, &proj.character_bibles[1]),
            limit,
        );
        assert!(p_minsu.len() <= limit);
        assert!(p_jiyoung.len() <= limit);
        assert_ne!(p_minsu, p_jiyoung);
        assert!(p_minsu.contains("Korean man"));
        assert!(p_minsu.contains("black windbreaker"));
        assert!(p_jiyoung.contains("Korean woman"));
        assert!(p_jiyoung.contains("olive jacket"));
        assert!(p_minsu.contains("4-panel horizontal"));
        assert!(p_minsu.contains("#808080"));
        assert!(!p_minsu.to_ascii_lowercase().contains("actor"));

        let p_bg = image_gen::compact_kie_prompt(
            &build_background_bible_sheet_prompt(&proj, &proj.background_bibles[0], false),
            limit,
        );
        assert!(p_bg.len() <= limit);
        assert!(p_bg.contains("peeling green paint"));

        let p_ff = image_gen::compact_kie_prompt(
            &build_consistent_first_frame_prompt(
                &proj,
                0,
                &["Character sheet: 민수".to_string(), "Background sheet: 폐교_본관".to_string()],
            ),
            limit,
        );
        assert!(p_ff.len() <= limit);
        assert!(p_ff.contains("rusted school gate"));

        let mut sb_proj = proj.clone();
        sb_proj.scenes[0].storyboard_beats = vec![
            "Wide establishing shot of gate opening".to_string(),
            "Medium shot stepping into the corridor".to_string(),
            "Close-up on hand gripping door handle".to_string(),
            "Low-angle shot looking up the stairwell".to_string(),
        ];
        let p_sb = image_gen::compact_kie_prompt(
            &build_storyboard_sheet_prompt(&sb_proj, 0, &[], false),
            limit,
        );
        assert!(p_sb.len() <= limit);
        assert!(p_sb.contains("Storyboard sheet ("));
        assert!(p_sb.contains("Row 1 (left to right): 1. Wide establishing shot of gate opening"));
    }

    #[test]
    fn should_remux_pristine_audio_only_when_timing_is_safe() {
        assert!(should_remux_pristine_audio("narration", "bytedance/seedance-2-fast"));
        assert!(should_remux_pristine_audio("narration", "kling-4.0/reference-to-video"));
        assert!(should_remux_pristine_audio("dialogue", "ltx/2-5-fast-audio-to-video"));
        assert!(!should_remux_pristine_audio("dialogue", "bytedance/seedance-2-fast"));
        assert!(!should_remux_pristine_audio("dialogue", "bytedance/seedance-2-5"));
        assert!(!should_remux_pristine_audio("dialogue", "muse/video-2-0"));
        assert!(!should_remux_pristine_audio("dialogue", "happywan/video"));
        assert!(!should_remux_pristine_audio("dialogue", "kling-4.0/reference-to-video"));
        assert!(!should_remux_pristine_audio("sfx_only", "ltx/2-5-fast-audio-to-video"));
        assert!(!should_remux_pristine_audio("silent", "bytedance/seedance-2-fast"));
    }

    #[test]
    fn find_base_character_bible_index_matches_variants_and_siblings() {
        let items = vec![
            ShortsVisualBibleItem {
                name: "민수".to_string(),
                prompt: "base".to_string(),
                path: None,
                ..Default::default()
            },
            ShortsVisualBibleItem {
                name: "민수_정장".to_string(),
                prompt: "suit".to_string(),
                path: None,
                ..Default::default()
            },
            ShortsVisualBibleItem {
                name: "지영".to_string(),
                prompt: "base".to_string(),
                path: None,
                ..Default::default()
            },
            ShortsVisualBibleItem {
                name: "지영 (올림머리)".to_string(),
                prompt: "updo".to_string(),
                path: None,
                ..Default::default()
            },
        ];
        assert_eq!(find_base_character_bible_index(&items, 0), None);
        assert_eq!(find_base_character_bible_index(&items, 1), Some(0));
        assert_eq!(find_base_character_bible_index(&items, 2), None);
        assert_eq!(find_base_character_bible_index(&items, 3), Some(2));

        let siblings = vec![
            ShortsVisualBibleItem {
                name: "민수_평상복".to_string(),
                prompt: "casual".to_string(),
                path: None,
                ..Default::default()
            },
            ShortsVisualBibleItem {
                name: "민수_정장".to_string(),
                prompt: "suit".to_string(),
                path: None,
                ..Default::default()
            },
        ];
        assert_eq!(find_base_character_bible_index(&siblings, 0), None);
        assert_eq!(find_base_character_bible_index(&siblings, 1), Some(0));
    }

    #[test]
    fn remux_pristine_audio_onto_video_preserves_video_duration_and_replaces_audio() {
        let Some(ffmpeg) = find_ffmpeg_bin() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bp_remux_test_{}", now_epoch_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let vid = dir.join("scene.mp4");
        let aud_short = dir.join("short.mp3");
        let aud_long = dir.join("long.mp3");

        let mk_vid = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=320x240:d=3.0:r=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3.0",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&vid)
            .output()
            .unwrap();
        assert!(mk_vid.status.success(), "failed to create test mp4");

        let mk_short = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=880:duration=2.2",
                "-c:a",
                "libmp3lame",
            ])
            .arg(&aud_short)
            .output()
            .unwrap();
        assert!(mk_short.status.success(), "failed to create short test mp3");

        let mk_long = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=880:duration=4.2",
                "-c:a",
                "libmp3lame",
            ])
            .arg(&aud_long)
            .output()
            .unwrap();
        assert!(mk_long.status.success(), "failed to create long test mp3");

        let orig_dur = probe_video_duration_sec(&vid).unwrap();
        assert!(remux_pristine_audio_onto_video(&vid, &aud_short).unwrap());
        let dur_after_short = probe_video_duration_sec(&vid).unwrap();
        assert!(
            (dur_after_short - orig_dur).abs() < 0.35,
            "short remux duration drift: {} vs {}",
            dur_after_short,
            orig_dur
        );

        assert!(remux_pristine_audio_onto_video(&vid, &aud_long).unwrap());
        let dur_after_long = probe_video_duration_sec(&vid).unwrap();
        assert!(
            (dur_after_long - orig_dur).abs() < 0.35,
            "long remux duration drift: {} vs {}",
            dur_after_long,
            orig_dur
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_video_frame_ffmpeg_extracts_last_and_mid_frames() {
        let Some(ffmpeg) = find_ffmpeg_bin() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("bp_frame_extract_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let vid = dir.join("clip.mp4");
        let gen = std::process::Command::new(&ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:s=320x180:d=1",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&vid)
            .output()
            .unwrap();
        assert!(gen.status.success());

        let last_jpg = dir.join("last.jpg");
        let mid_jpg = dir.join("mid.jpg");
        extract_video_frame_ffmpeg(&vid, &last_jpg, Some(0.15), None).unwrap();
        extract_video_frame_ffmpeg(&vid, &mid_jpg, None, Some(0.5)).unwrap();
        assert!(last_jpg.is_file() && std::fs::metadata(&last_jpg).unwrap().len() > 0);
        assert!(mid_jpg.is_file() && std::fs::metadata(&mid_jpg).unwrap().len() > 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_shorts_plan_json_keeps_bibles_and_inherits_existing_paths() {
        let dir = std::env::temp_dir().join(format!("bp_bible_parse_test_{}", now_epoch_ms()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let existing_char = dir.join("char_minsu.jpg");
        std::fs::write(&existing_char, b"img").unwrap();

        let raw = r#"{
            "title": "폐교 2화",
            "hook_line": "다시 열린 문",
            "style_direction": "Realistic Korean thriller",
            "character_bibles": [
                { "name": "민수", "prompt": "Korean man early 20s" },
                { "name": "태호", "prompt": "New character wearing grey hoodie", "keep_head_in_turnaround": true }
            ],
            "background_bibles": [
                { "name": "지하실", "prompt": "Empty concrete basement collage" }
            ],
            "scenes": [
                {
                    "index": 0,
                    "role": "hook",
                    "duration_sec": 8,
                    "transition_from_prev": "continuous",
                    "characters": ["민수", "태호"],
                    "backgrounds": ["지하실"],
                    "character_state": "wet coat, trembling hand",
                    "visual_prompt": "Vertical 9:16 basement stairs"
                }
            ]
        }"#;
        let req = PlanShortsRequest {
            topic: "지하실".to_string(),
            character_bibles: vec![ShortsVisualBibleItem {
                name: "민수".to_string(),
                prompt: "old prompt".to_string(),
                path: Some(existing_char.to_string_lossy().to_string()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let parsed = parse_shorts_plan_json(raw, &req).unwrap();
        assert_eq!(parsed.character_bibles.len(), 2);
        assert_eq!(
            parsed.character_bibles[0].path.as_deref(),
            Some(existing_char.to_string_lossy().as_ref())
        );
        assert!(!parsed.character_bibles[0].keep_head_in_turnaround);
        assert!(parsed.character_bibles[1].path.is_none());
        assert!(parsed.character_bibles[1].keep_head_in_turnaround);
        assert_eq!(parsed.background_bibles.len(), 1);
        assert_eq!(parsed.scenes[0].transition_from_prev, "continuous");
        assert_eq!(parsed.scenes[0].characters, vec!["민수", "태호"]);
        assert_eq!(parsed.scenes[0].backgrounds, vec!["지하실"]);
        assert_eq!(parsed.scenes[0].character_state, "wet coat, trembling hand");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dialogue_script_merges_beats_and_binds_character_image_refs() {
        let sc = ShortsScene {
            index: 0,
            role: "body".to_string(),
            duration_sec: 8,
            characters: vec!["민수".to_string(), "지영".to_string()],
            audio_mode: "dialogue".to_string(),
            narration: "민수: 지영아, 저기 봐!\n지영: 잠깐 멈춰.".to_string(),
            audio_prompt: "Speakers: 민수=young man, tense whisper | 지영=woman, startled tone; Background: quiet hallway".to_string(),
            visual_prompt: "16:9 dim hallway, cool fluorescent light, no text, no watermark".to_string(),
            storyboard_beats: vec![
                "Wide establishing shot of 민수 and 지영 entering the hallway".to_string(),
                "Medium shot of 민수 pointing ahead".to_string(),
                "Close-up of 지영 freezing in place".to_string(),
                "Wide closing shot holding on both in silence".to_string(),
            ],
            ..Default::default()
        };

        let composed = compose_kie_video_prompt(&sc, true);
        assert!(!composed.contains("Timeline (0.0s-"));
        assert!(composed.contains("[0.0-1.0s] Wide establishing shot of 민수 and 지영 entering the hallway (Characters remain silent.)"));
        assert!(composed.contains("[1.0-4.0s] 민수 (young man, tense whisper) speaks: \"지영아, 저기 봐!\" — Medium shot of 민수 pointing ahead (지영 listens silently with closed mouth.)"));
        assert!(composed.contains("[4.0-7.0s] 지영 (woman, startled tone) speaks: \"잠깐 멈춰.\" — Close-up of 지영 freezing in place (민수 listens silently with closed mouth.)"));
        assert!(composed.contains("[7.0-8.0s] Wide closing shot holding on both in silence (Characters remain silent.)"));
        assert!(composed.contains("Only the named active speaker moves their lips in each time range."));
        assert!(composed.ends_with("no text, no watermark"));

        let extras = vec![
            (
                "Storyboard 2x2 (4-panel) conti guide".to_string(),
                "https://cdn.example/sb.png".to_string(),
            ),
            (
                "Character sheet: 민수".to_string(),
                "https://cdn.example/minsu.png".to_string(),
            ),
            (
                "Character sheet: 지영".to_string(),
                "https://cdn.example/jiyoung.png".to_string(),
            ),
            (
                "Background sheet: 복도".to_string(),
                "https://cdn.example/hall.png".to_string(),
            ),
        ];

        // HappyWan binds Image3/Image4 outside quotes and explicitly emits `audio` boolean
        let hw = build_kie_video_create_task_payload_with_refs(
            "happywan/video",
            &composed,
            "16:9",
            8,
            true,
            Some("https://cdn.example/f1.png"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            Some("720p"),
        );
        assert_eq!(hw["input"]["audio"], json!(true));
        let hw_prompt = hw["input"]["prompt"].as_str().unwrap();
        assert!(hw_prompt.contains("[1.0-4.0s] Image3 (민수) (young man, tense whisper) speaks: \"지영아, 저기 봐!\""));
        assert!(hw_prompt.contains("Medium shot of Image3 (민수) pointing ahead (Image4 (지영) listens silently with closed mouth.)"));
        assert!(hw_prompt.contains("[4.0-7.0s] Image4 (지영) (woman, startled tone) speaks: \"잠깐 멈춰.\""));
        assert!(!hw_prompt.contains("Image4 (지영)아"));

        let hw_muted = build_kie_video_create_task_payload_with_refs(
            "happywan/video",
            "Silent hallway",
            "16:9",
            5,
            false,
            Some("https://cdn.example/f1.png"),
            &extras,
            None,
            Some("720p"),
        );
        assert_eq!(hw_muted["input"]["audio"], json!(false));

        // Outfit-variant bible maps base speaker name when unambiguous
        let variant_extras = vec![
            (
                "Storyboard 2x2 (4-panel) conti guide".to_string(),
                "https://cdn.example/sb.png".to_string(),
            ),
            (
                "Character sheet: 민수_겨울코트".to_string(),
                "https://cdn.example/minsu_coat.png".to_string(),
            ),
        ];
        let hw_var = build_kie_video_create_task_payload_with_refs(
            "happywan/video",
            "Korean on-screen dialogue:\n[1.0-4.0s] 민수 speaks: \"추워.\"",
            "16:9",
            5,
            true,
            Some("https://cdn.example/f1.png"),
            &variant_extras,
            Some("https://cdn.example/v1.mp3"),
            Some("720p"),
        );
        assert!(hw_var["input"]["prompt"]
            .as_str()
            .unwrap()
            .contains("[1.0-4.0s] Image3 (민수) speaks: \"추워.\""));

        // Seedance 2.6 Flash & Kling 4.0 bind their native tag prefixes
        let sd = build_kie_video_create_task_payload_with_refs(
            "bytedance/seedance-2-6-flash",
            &composed,
            "16:9",
            8,
            true,
            Some("https://cdn.example/f1.png"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            Some("720p"),
        );
        assert!(sd["input"]["prompt"]
            .as_str()
            .unwrap()
            .contains("[1.0-4.0s] @Image3 (민수)"));

        let k4 = build_kie_video_create_task_payload_with_refs(
            "kling-4.0/reference-to-video",
            &composed,
            "16:9",
            8,
            true,
            Some("https://cdn.example/f1.png"),
            &extras,
            Some("https://cdn.example/v1.mp3"),
            Some("720p"),
        );
        assert!(k4["input"]["prompt"]
            .as_str()
            .unwrap()
            .contains("[1.0-4.0s] @image_3 (민수)"));
    }
}

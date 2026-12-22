use crate::env_check;
use crate::gemini::{
    build_cli_args, classify_cli_failure, extract_json_object, run_agy_print_command,
    strip_code_fences, BusinessContext,
};
use crate::image_fetch::encode_base64;
use crate::image_gen::{
    self, upload_kie_reference_audio, upload_kie_reference_image, ImagePromptInput, ImageSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const KIE_BASE_URL: &str = "https://api.kie.ai";
const KIE_USD_PER_CREDIT: f64 = 0.005;
const MAX_VIDEO_DOWNLOAD_BYTES: usize = 150 * 1024 * 1024;
const MAX_PREVIEW_VIDEO_BYTES: usize = 80 * 1024 * 1024;
pub const DEFAULT_SHORTS_MODEL: &str = "bytedance/seedance-2-fast";
pub const SEED_AUDIO_1_5_MODEL: &str = "bytedance/seed-audio-1-5-text-to-audio";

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShortsProject {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_shorts_model")]
    pub model: String,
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
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_shorts_model")]
    pub model: String,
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
}

fn default_one() -> usize {
    1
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
    let specs: &[(&str, &str, &str, &str, bool, bool, u32, &[u32], &[&str], f64)] = &[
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
            15.0,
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
            8.2,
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
            41.0,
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
            24.0,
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
            63.0,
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
            66.5,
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
            12.0,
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
            16.0,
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
            24.0,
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
            14.2,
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
            25.0,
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
            14.0,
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
            10.8,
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
                primary_rate,
            )| {
                let billing_mode = "per_second";
                let total = primary_rate * (*default_duration as f64);
                let usd = total * KIE_USD_PER_CREDIT;
                let price_display = format!(
                    "약 {} credits (~{}) · {}초 (초당 {}cr)",
                    format_credits(total),
                    format_usd(usd),
                    default_duration,
                    format_credits(*primary_rate)
                );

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
                    billing_mode: billing_mode.to_string(),
                    credits_per_second: Some(*primary_rate),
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
    if chars.len() <= 90 {
        return trimmed.to_string();
    }
    let slice: String = chars[..90].iter().collect();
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

        if voice_part.is_some() || bg_part.is_some() {
            let raw_voice = voice_part.unwrap_or_else(|| {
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
pub fn build_seed_audio_payload(
    narration: &str,
    duration_sec: u32,
    audio_mode: &str,
    audio_prompt: &str,
    visual_prompt: &str,
    style_direction: &str,
    topic: &str,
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
                    format!("{}: {}", sp, desc)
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
                 Narrator: {speaker}\n\n\
                 [Timeline]\n\
                 00:00-{end_ts} [Background] {bg}\n\
                 {start_ts}-{speech_end_ts} Narrator ({cue}): \"{cleaned}\"\n\
                 {speech_end_ts}-{end_ts} [Ending] {ending}",
                dur = dur,
                speaker = dir.speaker,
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
                 Narrator: {speaker}\n\n\
                 [Timeline]\n\
                 00:00-{end_ts} [Background] {bg}\n\
                 00:00-{end_ts} Narrator ({cue}): \"{cleaned}\"",
                dur = dur,
                speaker = dir.speaker,
                end_ts = end_ts,
                bg = dir.background,
                cue = dir.delivery_cue,
                cleaned = cleaned,
            )
        }
    };

    json!({
        "model": SEED_AUDIO_1_5_MODEL,
        "input": {
            "prompt": prompt,
            "output_format": "mp3"
        }
    })
}

/// Builds a `POST https://api.kie.ai/api/v1/jobs/createTask` JSON payload aligned with `docs.kie.ai`
/// for image+audio reference video models.
pub fn build_kie_video_create_task_payload(
    raw_model: &str,
    prompt: &str,
    aspect_ratio: &str,
    duration_sec: u32,
    with_audio: bool,
    ref_image_url: Option<&str>,
    ref_audio_url: Option<&str>,
) -> Value {
    let clean_ref = ref_image_url.map(str::trim).filter(|s| !s.is_empty());
    let clean_aud = ref_audio_url.map(str::trim).filter(|s| !s.is_empty());
    let has_ref = clean_ref.is_some();
    let has_aud = clean_aud.is_some();
    let effective_model = resolve_kie_video_model_id(raw_model, has_ref, has_aud);
    let ratio = normalize_video_aspect_ratio(aspect_ratio);
    let dur = duration_sec.clamp(2, 60);
    let mut final_prompt = prompt.trim().to_string();
    let lower = effective_model.to_ascii_lowercase();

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
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        input.insert("generate_audio".to_string(), Value::Bool(with_audio || has_aud));
        if let Some(aud) = clean_aud {
            // Seedance 2.x forbids combining first_frame_url with reference_*_urls
            input.insert("reference_audio_urls".to_string(), json!([aud]));
            if let Some(img) = clean_ref {
                input.insert("reference_image_urls".to_string(), json!([img]));
                final_prompt = format!(
                    "Use @Image1 as the opening visual style and subject, synchronized with voiceover @Audio1. {}",
                    final_prompt
                );
            } else {
                final_prompt = format!(
                    "Synchronized with voiceover @Audio1. {}",
                    final_prompt
                );
            }
        } else if let Some(img) = clean_ref {
            input.insert("first_frame_url".to_string(), Value::String(img.to_string()));
        }
    } else if lower.starts_with("muse/") {
        wire_model = effective_model;
        input.insert("ratio".to_string(), Value::String(ratio));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("duration".to_string(), json!(dur.clamp(4, 30)));
        if let Some(img) = clean_ref {
            input.insert("reference_images".to_string(), json!([img]));
            final_prompt = format!("Use @Image1 as the first frame. {}", final_prompt);
        }
        if let Some(aud) = clean_aud {
            input.insert("reference_audios".to_string(), json!([aud]));
            final_prompt = format!("Match narration rhythm to @Audio1. {}", final_prompt);
        }
    } else if lower.starts_with("happywan/") {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(2, 45)));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        if let Some(aud) = clean_aud {
            // HappyWan forbids combining first_frame_url with reference_*_urls
            input.insert("reference_audio_urls".to_string(), json!([aud]));
            if let Some(img) = clean_ref {
                input.insert("reference_image_urls".to_string(), json!([img]));
                final_prompt = format!("Follow Image1 visually and Audio1 for narration. {}", final_prompt);
            } else {
                final_prompt = format!("Follow Audio1 for narration. {}", final_prompt);
            }
        } else if let Some(img) = clean_ref {
            input.insert("first_frame_url".to_string(), Value::String(img.to_string()));
        }
    } else if lower.starts_with("pixverse-v7/") {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(3, 60)));
        input.insert("quality".to_string(), Value::String("720p".to_string()));
        if lower.ends_with("reference-to-video") {
            if let Some(img) = clean_ref {
                input.insert(
                    "image_references".to_string(),
                    json!([{ "image_url": img, "ref_name": "scene" }]),
                );
                final_prompt = format!("@scene {}", final_prompt);
            }
            if let Some(aud) = clean_aud {
                input.insert(
                    "audio_references".to_string(),
                    json!([{ "audio_url": aud, "ref_name": "voice" }]),
                );
                final_prompt = format!("@voice {}", final_prompt);
            }
        } else {
            input.insert("aspect_ratio".to_string(), Value::String(ratio));
            input.insert("generate_audio_switch".to_string(), Value::Bool(with_audio));
        }
    } else if lower == "kling-4.0/reference-to-video" {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(3, 30)));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        if let Some(img) = clean_ref {
            input.insert("image_urls".to_string(), json!([img]));
            final_prompt = format!("Use @image_1 as the scene reference. {}", final_prompt);
        }
        if let Some(aud) = clean_aud {
            input.insert(
                "voices".to_string(),
                json!([{ "name": "Narrator", "audio_url": aud }]),
            );
            final_prompt = format!("Use @Narrator voice for narration. {}", final_prompt);
        }
    } else if lower == "wan/2-7-r2v" {
        wire_model = effective_model;
        input.insert("duration".to_string(), json!(dur.clamp(2, 10)));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("aspect_ratio".to_string(), Value::String(ratio));
        if let Some(img) = clean_ref {
            input.insert("first_frame".to_string(), Value::String(img.to_string()));
            input.insert("reference_image".to_string(), json!([img]));
        }
        if let Some(aud) = clean_aud {
            input.insert("reference_voice".to_string(), Value::String(aud.to_string()));
        }
    } else if lower.starts_with("ltx/2-5-fast-") {
        wire_model = effective_model;
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("fps".to_string(), json!(24));
        if lower == "ltx/2-5-fast-audio-to-video" {
            // Per docs.kie.ai/market/ltx/2-5-fast-audio-to-video.md, omit optional `duration`
            // so the generated video automatically matches the input audio length instead of
            // failing with "The audio is too short... no shorter than the requested duration."
            if let Some(aud) = clean_aud {
                input.insert("audio_url".to_string(), Value::String(aud.to_string()));
            }
            if let Some(img) = clean_ref {
                input.insert("image_url".to_string(), Value::String(img.to_string()));
            }
        } else {
            let clamped = dur.clamp(6, 20);
            let ltx_dur = ((clamped + 1) / 2 * 2).min(20);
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
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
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
    project.aspect_ratio = normalize_video_aspect_ratio(&project.aspect_ratio);
    project.model = normalize_kie_video_model_alias(&project.model);
    project.duration_sec = project.duration_sec.clamp(2, 60);
    project.business_id = project
        .business_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.hook_line = project.hook_line.trim().to_string();
    project.caption = project.caption.trim().to_string();
    project.style_direction = project.style_direction.trim().to_string();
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
    let scene_count = req.scene_count.clamp(1, 4);
    let ratio = normalize_video_aspect_ratio(&req.aspect_ratio);
    let dur = req.duration_sec.clamp(2, 60);

    let mut prompt = format!(
        "당신은 바이럴 숏폼(YouTube Shorts / Instagram Reels / TikTok) 전문 영상 감독이자 카피라이터입니다.\n\
         아래 주제를 바탕으로 Kie.ai AI 영상 생성 모델이 바로 렌더링할 수 있는 {scene_count}개 씬 구성의 쇼츠 기획안을 JSON으로 작성하세요.\n\n\
         [입력 정보]\n\
         - 주제: {topic}\n\
         - 비율: {ratio}\n\
         - 씬 개수: {scene_count}개 (각 클립 약 {dur}초)\n\
         - 오디오 포함 여부: {audio}\n",
        scene_count = scene_count,
        topic = req.topic.trim(),
        ratio = ratio,
        dur = dur,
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

    prompt.push_str(&format!(
        r#"
중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 절대 호출하지 말고 아래 입력 정보와 보유한 지식으로 즉시 JSON만 작성하세요.

[작성 규칙]
1. `visual_prompt`는 반드시 **자연스럽고 구체적인 영어(English)** 영상 생성 프롬프트로 작성하세요. 피사체, 동작(action), 카메라 무빙(예: slow push-in, gentle pan), 조명, 질감, 색감, 분위기를 묘사하고 마지막에 `no text, no watermark`를 붙이세요. (자막과 효과는 이후 리모션 에디터에서 깔끔하게 입힙니다.)
2. **부정 표현 금지 (매우 중요)**: `visual_prompt` 안에 `without fear`, `not scary`, `no darkness`, `not creepy` 같은 부정 문구를 절대 쓰지 마세요 (영상 모델은 부정어를 무시하고 해당 공포/어두운 이미지를 그대로 생성합니다!). 원하는 밝고 긍정적인 시각 요소만 직접 쓰세요.
3. **기괴함/공포 연출 방지 (매우 중요)**: 사용자가 명시적으로 공포·호러·다크 분위기를 요청하지 않은 한, `deep charcoal shadows`, `single flickering candle in a dark room`, `eerie incense smoke`, `dark shaman shrine/altar`, 그리고 **의자·제단 위에 놓인 빈 옷/접힌 한복/빈 의상(empty/folded clothes)**을 절대 묘사하지 마세요 (AI 영상 모델이 목 없는 사람·기괴한 형상으로 왜곡합니다!). 전통·상담·명상·사주·신점·웰니스 업종이라도 기본적으로 **밝고 따뜻한 현대적·전통적 환대 공간**(햇살 가득한 원목 찻상, 따뜻한 도자기 찻잔에서 피어오르는 은은한 김, 자연광이 드는 밝은 한지 창호, 단정한 꽃병, 편안하고 밝은 실내)으로 연출하세요.
4. `on_screen_text`는 **리모션(Remotion) 에디터**가 영상 위에 깔끔한 모션 자막으로 렌더링합니다. 줄바꿈(`\n`)으로 1~2줄(총 12~26자 내외)로 간결하게 작성하세요.
5. **오디오 연출 자동 판단 (`audio_mode`) — 매우 중요**: 모든 씬을 내레이션으로 고정하지 마세요. 주제·장면·분위기에 가장 어울리는 모드를 **AI 감독이 씬마다 직접 선택**하세요(멀티 씬이면 씬별로 다르게 섞어도 됩니다):
   - `"narration"`: 성우 1인 해설/스토리텔링이 어울릴 때 → `narration`에 한국어 대사({narr_budget}), `audio_prompt`에 `Voice: <Korean narrator gender/age, vocal timbre, emotion, speaking pace>; Background: <ambient soundscape, subtle SFX/music, low volume>`.
   - `"dialogue"`: 현장 인물 대사나 2인 대화가 몰입감을 높일 때 → `narration`에 줄바꿈으로 `화자: 대사` 형식(예: `민수: 저기 소리 들렸어?\n지영: 잠깐, 문이 닫혔어.`), `audio_prompt`에 `Speakers: 민수=<voice desc> | 지영=<voice desc>; Background: <ambient soundscape>`.
   - `"sfx_only"`: 음성/내레이션 없이 현장음·ASMR·효과음·분위기 사운드만으로 연출하는 편이 더 좋을 때 → `narration`은 빈 문자열(`""`), `audio_prompt`에 `Soundscape: <detailed English SFX/ambience/music mood>`.
   - `"silent"`: 오디오 미포함 또는 의도적 무음일 때 → `narration`은 `""`, `audio_prompt`는 `""`.
6. `audio_prompt`는 반드시 **영어(English)**로 작성하고 요청된 장르·분위기와 정확히 맞추세요 (예: 공포·스릴러 -> low, hushed, eerie, slow suspenseful tone + quiet dark ambience, faint creaks, very low ominous rumble, no upbeat music; 밝은 토크쇼/경쾌한 MC 톤을 어두운 장면에 절대 쓰지 마세요).
7. `title`, `hook_line`, `caption`, `narration`, `on_screen_text`, `hashtags`는 자연스러운 한국어로 작성하세요.
8. 첫 씬(role: "hook")은 첫 2초 안에 시선을 사로잡는 강렬하고 선명한 시각적 훅 (요청된 분위기에 맞춰 연출)으로 설계하세요.
9. `scenes` 배열은 정확히 {scene_count}개 항목을 포함하세요.
10. 아래 JSON 객체 1개만 출력하고 다른 설명이나 마크다운 문구는 넣지 마세요.

{{
  "title": "쇼츠 프로젝트 제목",
  "hook_line": "첫 2초 후킹 한 줄",
  "style_direction": "전체 영상 화풍·색감·카메라 톤 요약",
  "caption": "인스타 릴스/유튜브 쇼츠 업로드용 본문 캡션 (줄바꿈 포함)",
  "hashtags": ["쇼츠", "릴스", "키워드1", "키워드2", "키워드3"],
  "scenes": [
    {{
      "index": 0,
      "role": "hook",
      "duration_sec": {dur},
      "audio_mode": "narration|dialogue|sfx_only|silent",
      "narration": "narration은 해설 대사({narr_budget}), dialogue는 '화자: 대사' 줄바꿈, sfx_only/silent는 빈 문자열",
      "audio_prompt": "English audio direction matching audio_mode (Voice:/Speakers:/Soundscape: + Background:)",
      "on_screen_text": "첫 줄 자막\n둘째 줄 자막",
      "camera_motion": "예: 슬로우 푸시인 / 클로즈업 팬",
      "image_guidance": "이 씬의 첫 프레임으로 적합한 이미지 설명(한국어, 사용자가 직접 업로드하거나 AI 생성 시 참고)",
      "first_frame_prompt": "English still-image prompt for the opening frame matching visual_prompt, bright natural lighting, no text, no watermark",
      "visual_prompt": "Vertical 9:16 bright warm cinematic shot, ... smooth camera movement, soft natural daylight, inviting peaceful atmosphere, high detail, no text, no watermark"
    }}
  ]
}}"#,
        scene_count = scene_count,
        dur = dur,
        narr_budget = narr_budget
    ));

    prompt
}

pub fn parse_shorts_plan_json(raw: &str, req: &PlanShortsRequest) -> Result<ShortsProject, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|AI 쇼츠 기획 응답이 비어 있습니다. 다시 시도해 주세요.".to_string());
    }

    let outer_slice = extract_json_object(trimmed).ok_or_else(|| {
        let snippet: String = trimmed.chars().take(400).collect();
        format!(
            "PARSE_ERROR|AI 쇼츠 기획 응답에서 JSON 형식을 찾지 못했습니다. 다시 시도해 주세요.|{}",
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
                        visual_prompt: vp,
                        ref_image_path: if i == 0 { default_ref.clone() } else { None },
                        image_guidance: item
                            .get("image_guidance")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                        first_frame_prompt: item
                            .get("first_frame_prompt")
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

    if scenes.is_empty() {
        return Err(format!(
            "PARSE_ERROR|AI 쇼츠 기획 응답에서 씬(scenes) 정보를 찾지 못했습니다. 다시 시도해 주세요.|{}",
            raw.chars().take(400).collect::<String>()
        ));
    }

    Ok(sanitize_shorts_project(ShortsProject {
        id: format!("shorts_{}", now),
        title,
        topic: req.topic.trim().to_string(),
        aspect_ratio: normalize_video_aspect_ratio(&req.aspect_ratio),
        model: if req.model.trim().is_empty() {
            DEFAULT_SHORTS_MODEL.to_string()
        } else {
            req.model.trim().to_string()
        },
        duration_sec: req.duration_sec.clamp(2, 60),
        with_audio: req.with_audio,
        business_id: req.business_id.clone(),
        image_provider: req.image_provider.clone(),
        image_model: req.image_model.clone(),
        hook_line,
        caption,
        hashtags,
        style_direction,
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
        return Err("INVALID_INPUT|쇼츠 주제를 입력해 주세요.".to_string());
    }
    let prompt = build_shorts_plan_prompt(req);
    let args = build_cli_args(&prompt, req.text_model.as_deref());
    let work_dir = env_check::app_data_dir();
    let _ = std::fs::create_dir_all(&work_dir);
    let raw = run_agy_print_command(
        agy_path,
        &args,
        &work_dir,
        120,
        "TIMEOUT|AI 쇼츠 기획 시간이 초과되었습니다 (120초).",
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

    // Video rendering takes 30s~5m; poll every 4 seconds up to ~6 minutes (90 ticks).
    for tick in 1..=90 {
        tokio::time::sleep(Duration::from_secs(4)).await;
        let poll_resp = client
            .get(poll_url.clone())
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|Kie.ai 영상 상태 조회 실패.|{}", e))?;

        let p_status = poll_resp.status();
        let p_text = poll_resp.text().await.unwrap_or_default();
        if !p_status.is_success() {
            return Err(format!(
                "VIDEO_GEN_ERROR|Kie.ai 영상 상태 조회 오류 (HTTP {}).|{}",
                p_status.as_u16(),
                p_text
            ));
        }

        let poll_json: Value = serde_json::from_str(&p_text).map_err(|e| {
            format!(
                "PARSE_ERROR|Kie.ai 영상 상태 JSON 파싱 실패.|{}: {}",
                e, p_text
            )
        })?;

        let state_str = poll_json
            .pointer("/data/state")
            .and_then(Value::as_str)
            .or_else(|| poll_json.get("state").and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        if matches!(state_str.as_str(), "fail" | "failed" | "error" | "canceled") {
            let fail_msg = poll_json
                .pointer("/data/failMsg")
                .and_then(Value::as_str)
                .or_else(|| poll_json.pointer("/data/failCode").and_then(Value::as_str))
                .unwrap_or("알 수 없는 오류");
            return Err(format!(
                "VIDEO_GEN_ERROR|Kie.ai 영상 생성 실패: {}|{}",
                fail_msg, p_text
            ));
        }

        if matches!(state_str.as_str(), "success" | "completed" | "done") {
            let urls = parse_kie_video_record_info_urls(&poll_json)?;
            let video_url = urls[0].clone();
            on_progress("생성 완료 · MP4 영상 다운로드 중...");
            download_video_to_path(client, &video_url, dest_path).await?;
            return Ok((task_id, video_url));
        }

        if tick % 3 == 0 {
            let elapsed = tick * 4;
            on_progress(&format!(
                "Kie.ai 영상 렌더링 중... ({}초 경과, 상태: {})",
                elapsed,
                if state_str.is_empty() {
                    "진행 중"
                } else {
                    state_str.as_str()
                }
            ));
        }
    }

    Err("TIMEOUT|Kie.ai 영상 생성 시간이 초과되었습니다 (6분). 잠시 후 다시 시도해 주세요.".to_string())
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

/// Composes the final prompt sent to Kie.ai video models.
/// Subtitles & motion effects are rendered cleanly by the Remotion editor, so `no text, no watermark`
/// is kept to avoid garbled AI Hangul while `narration` is still spoken when `with_audio` is true.
pub fn compose_kie_video_prompt(scene: &ShortsScene, with_audio: bool) -> String {
    let mut prompt = scene.visual_prompt.trim().to_string();
    let narration = scene.narration.trim();
    let mode = resolve_scene_audio_mode(scene, with_audio);

    match mode {
        "narration" => {
            if !narration.is_empty() && !prompt.contains(narration) {
                let dir = resolve_voice_direction(&scene.audio_prompt, &scene.visual_prompt, "", "");
                prompt.push_str(&format!(
                    " Synchronized spoken Korean voiceover narration ({}) speaking: \"{}\".",
                    dir.delivery_cue, narration
                ));
            }
        }
        "dialogue" => {
            if !narration.is_empty() && !prompt.contains(narration) {
                let dir = resolve_voice_direction(&scene.audio_prompt, &scene.visual_prompt, "", "");
                let turns = parse_dialogue_lines(narration);
                let dialogue_str = if !turns.is_empty() {
                    turns
                        .iter()
                        .map(|t| format!("{}: \"{}\"", t.speaker, t.line))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    format!("\"{}\"", narration.replace('"', "'"))
                };
                prompt.push_str(&format!(
                    " Synchronized Korean on-screen character dialogue ({}): {}.",
                    dir.delivery_cue, dialogue_str
                ));
            }
        }
        "sfx_only" => {
            let dir = resolve_voice_direction(&scene.audio_prompt, &scene.visual_prompt, "", "");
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
                " Natural ambient sound and SFX only: {}. No spoken voiceover or narration.",
                sfx_desc.trim_end_matches('.')
            ));
        }
        _ => {}
    }

    let lower = prompt.to_ascii_lowercase();
    if !lower.contains("no text") {
        prompt.push_str(" no text");
    }
    if !lower.contains("no watermark") {
        prompt.push_str(" no watermark");
    }

    prompt.trim().to_string()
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

/// Generates first-frame reference images for Shorts storyboard scenes using the chosen image model.
pub async fn generate_shorts_first_frames(
    project: &ShortsProject,
    scene_indices: Option<&[usize]>,
    provider: &str,
    model: Option<&str>,
    settings: &ImageSettings,
    agy_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<ShortsProject, String> {
    let mut updated = sanitize_shorts_project(project.clone());
    let targets: Vec<usize> = match scene_indices {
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
                    .unwrap_or("")
                    .is_empty()
            })
            .collect(),
    };
    if targets.is_empty() {
        return Ok(updated);
    }

    let (w, h) = match updated.aspect_ratio.as_str() {
        "16:9" => (1280u32, 720u32),
        "1:1" => (1024u32, 1024u32),
        _ => (720u32, 1280u32),
    };
    let prompts: Vec<ImagePromptInput> = targets
        .iter()
        .map(|&idx| {
            let sc = &updated.scenes[idx];
            let p = if !sc.first_frame_prompt.trim().is_empty() {
                sc.first_frame_prompt.trim().to_string()
            } else {
                format!("{}, still photograph, no text, no watermark", sc.visual_prompt.trim())
            };
            ImagePromptInput {
                index: idx,
                prompt: p,
                caption: format!("씬 {} 첫 프레임", idx + 1),
                ref_image_path: None,
                extra_ref_paths: Vec::new(),
                aspect_ratio: Some(updated.aspect_ratio.clone()),
                width: Some(w),
                height: Some(h),
            }
        })
        .collect();

    let project_dir = env_check::shorts_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("쇼츠 폴더 생성 실패: {}", e))?;

    on_progress(&format!(
        "스토리보드 첫 프레임 이미지 {}장 생성 중 ({})...",
        prompts.len(),
        provider
    ));
    let results = image_gen::generate_images_batch_into(
        &project_dir,
        "first_frame",
        provider,
        model,
        &prompts,
        settings,
        agy_path,
        on_progress,
    )
    .await?;

    for res in results {
        if let Some(sc) = updated.scenes.get_mut(res.index) {
            sc.ref_image_path = Some(res.path);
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
    for (step, scene_idx) in targets.into_iter().enumerate() {
        let scene = updated.scenes[scene_idx].clone();
        if scene.visual_prompt.trim().is_empty() {
            return Err(format!(
                "INVALID_INPUT|{}번 씬의 영상 프롬프트가 비어 있습니다.",
                scene_idx + 1
            ));
        }
        let effective_audio_mode = resolve_scene_audio_mode(&scene, updated.with_audio);
        let scene_with_audio = updated.with_audio && effective_audio_mode != "silent";
        let prompt = compose_kie_video_prompt(&scene, scene_with_audio);
        let stamp = now_epoch_ms();

        // Step A: Generate speech via Seed Audio 1.5 only for narration/dialogue scenes
        let mut ref_audio_url: Option<String> = None;
        if matches!(effective_audio_mode, "narration" | "dialogue")
            && !scene.narration.trim().is_empty()
        {
            let (min_aud, max_aud) = kie_model_audio_duration_bounds(&updated.model);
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
            let aud_payload = build_seed_audio_payload(
                &scene.narration,
                audio_target_dur,
                effective_audio_mode,
                &scene.audio_prompt,
                &scene.visual_prompt,
                &updated.style_direction,
                &updated.topic,
            );
            let scene_label = format!("씬 {}/{} 음성", step + 1, total);
            let aud_cb = |msg: &str| {
                on_progress(&format!("{} · {}", scene_label, msg));
            };
            match submit_and_poll_kie_video_task(&client, &api_key, &aud_payload, &audio_file, &aud_cb).await {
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

        // Step C: Create video with BOTH image reference AND Seed Audio 1.5 voice reference
        let payload = build_kie_video_create_task_payload(
            &updated.model,
            &prompt,
            &updated.aspect_ratio,
            scene.duration_sec.max(2),
            scene_with_audio,
            ref_url.as_deref(),
            ref_audio_url.as_deref(),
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
                let sc = &mut updated.scenes[scene_idx];
                let raw_str = out_file.to_string_lossy().to_string();
                sc.raw_video_path = Some(raw_str.clone());
                sc.video_path = Some(raw_str);
                sc.video_url = Some(video_url);
                sc.model = Some(used_model);
                sc.task_id = Some(task_id);
                sc.status = "done".to_string();
                sc.error_message = None;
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
        assert_eq!(models.len(), 13);
        for m in &models {
            assert!(m.supports_img2vid, "{} must support image ref", m.id);
            assert!(m.supports_audio, "{} must support audio ref", m.id);
        }

        for required in [
            "bytedance/seedance-2-fast",
            "bytedance/seedance-2-mini",
            "bytedance/seedance-2",
            "bytedance/seedance-2-5-flash",
            "bytedance/seedance-2-5",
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
    fn parse_shorts_plan_unwraps_cli_json_envelope_and_rejects_empty_scenes() {
        let req = PlanShortsRequest {
            topic: "업체 소개 영상".to_string(),
            instructions: None,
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

        // Prompt guardrails against creepy/negated phrasing & empty clothing
        assert!(prompt.contains("부정 표현 금지"));
        assert!(prompt.contains("빈 옷/접힌 한복"));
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
        assert!(with_audio.to_ascii_lowercase().contains("no text"));
        assert!(with_audio.to_ascii_lowercase().contains("no watermark"));
        assert!(with_audio.contains("부산 일월대신궁에서 편안한 상담을 만나보세요."));
        assert!(!with_audio.contains("강요 없는 진심 신점"));

        let muted = compose_kie_video_prompt(&sc, false);
        assert!(!muted.contains("Synchronized spoken Korean voiceover"));
        assert!(muted.to_ascii_lowercase().contains("no text"));

        let horror_sc = ShortsScene {
            visual_prompt: "Vertical 9:16 horror hallway with trembling flashlight".to_string(),
            narration: "다들 그냥 빈 집인 줄 알았습니다.".to_string(),
            ..sc.clone()
        };
        let horror_prompt = compose_kie_video_prompt(&horror_sc, true);
        assert!(horror_prompt.contains("hushed"));
        assert!(horror_prompt.contains("suspenseful"));
        assert!(!horror_prompt.contains("warm, calm"));

        // Auto audio mode detection & non-narration prompt composition
        let dlg_sc = ShortsScene {
            audio_mode: "auto".to_string(),
            narration: "민수: 저기 소리 들렸어?\n지영: 잠깐 멈춰.".to_string(),
            ..sc.clone()
        };
        assert_eq!(resolve_scene_audio_mode(&dlg_sc, true), "dialogue");
        let dlg_prompt = compose_kie_video_prompt(&dlg_sc, true);
        assert!(dlg_prompt.contains("on-screen character dialogue"));
        assert!(!dlg_prompt.contains("voiceover narration"));

        let sfx_sc = ShortsScene {
            audio_mode: "sfx_only".to_string(),
            narration: String::new(),
            audio_prompt: "Soundscape: heavy rain and distant thunder".to_string(),
            ..sc.clone()
        };
        assert_eq!(resolve_scene_audio_mode(&sfx_sc, true), "sfx_only");
        let sfx_prompt = compose_kie_video_prompt(&sfx_sc, true);
        assert!(sfx_prompt.contains("heavy rain and distant thunder"));
        assert!(sfx_prompt.contains("No spoken voiceover or narration"));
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
}

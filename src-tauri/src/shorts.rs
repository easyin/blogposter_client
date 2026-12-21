use crate::env_check;
use crate::gemini::{
    build_cli_args, extract_json_object, run_agy_print_command, strip_code_fences, BusinessContext,
};
use crate::image_fetch::encode_base64;
use crate::image_gen::{upload_kie_reference_image, ImageSettings};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const KIE_BASE_URL: &str = "https://api.kie.ai";
const KIE_USD_PER_CREDIT: f64 = 0.005;
const MAX_VIDEO_DOWNLOAD_BYTES: usize = 150 * 1024 * 1024;
const MAX_PREVIEW_VIDEO_BYTES: usize = 80 * 1024 * 1024;
pub const DEFAULT_SHORTS_MODEL: &str = "veo3_fast";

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
    pub approx_credits: Option<f64>,
    pub approx_price_usd: Option<f64>,
    pub price_display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ShortsScene {
    #[serde(default)]
    pub index: usize,
    #[serde(default = "default_scene_role")]
    pub role: String,
    #[serde(default = "default_duration_sec")]
    pub duration_sec: u32,
    #[serde(default)]
    pub narration: String,
    #[serde(default)]
    pub on_screen_text: String,
    #[serde(default)]
    pub camera_motion: String,
    #[serde(default)]
    pub visual_prompt: String,
    #[serde(default)]
    pub ref_image_path: Option<String>,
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

/// Curated Kie.ai video generation models for Shorts (Kie.ai exclusive — no agy video).
pub fn kie_video_models() -> Vec<ShortsVideoModelInfo> {
    let specs: &[(&str, &str, &str, &str, bool, bool, u32, &[u32], &[&str], f64)] = &[
        // Google Veo
        (
            "veo3_fast",
            "Google Veo 3 Fast (추천 · 오디오)",
            "Google Veo",
            "빠른 쇼츠 9:16 생성 · 자연스러운 움직임과 배경음/효과음 동시 생성",
            true,
            true,
            8,
            &[8],
            &["9:16", "16:9"],
            60.0,
        ),
        (
            "veo-3-1",
            "Google Veo 3.1 (최고화질 · 오디오)",
            "Google Veo",
            "시네마틱 화질 · 세로 9:16 및 고품질 사운드·립싱크 지원",
            true,
            true,
            8,
            &[8],
            &["9:16", "16:9"],
            120.0,
        ),
        // Muse Video
        (
            "muse/video-2-0",
            "Muse Video 2.0 (Meta · 멀티모달 오디오)",
            "Muse Video",
            "Meta Muse Video 2.0 · 시네마틱 영상과 동기화된 오디오·효과음 생성",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            65.0,
        ),
        // Seedance Series (ByteDance)
        (
            "bytedance/seedance-2-5",
            "Seedance 2.5 (최신 · 멀티모달 오디오)",
            "Seedance 시리즈",
            "ByteDance 최신 플래그십 · 멀티모달 참조 및 네이티브 오디오 동기화",
            true,
            true,
            5,
            &[5, 8, 10, 15],
            &["9:16", "16:9", "1:1"],
            80.0,
        ),
        (
            "bytedance/seedance-2-5-flash",
            "Seedance 2.5 Flash (고속 · 오디오)",
            "Seedance 시리즈",
            "Seedance 2.5 고속 렌더링 · 빠른 숏폼 대량 제작 최적화",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            45.0,
        ),
        (
            "bytedance/seedance-2-5-draft",
            "Seedance 2.5 Draft (초저가 프리뷰)",
            "Seedance 시리즈",
            "구도·동작 테스트용 초고속 저비용 프리뷰 모델",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            25.0,
        ),
        (
            "bytedance/seedance-2-0",
            "Seedance 2.0 (고품질 · 오디오)",
            "Seedance 시리즈",
            "안정적인 인물·제품 일관성과 자연스러운 카메라 무빙",
            true,
            true,
            5,
            &[5, 8, 10, 15],
            &["9:16", "16:9", "1:1"],
            65.0,
        ),
        (
            "bytedance/seedance-2-0-fast",
            "Seedance 2.0 Fast (고속)",
            "Seedance 시리즈",
            "Seedance 2.0 빠른 생성 버전 · 가성비 숏폼 추천",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            40.0,
        ),
        (
            "bytedance/seedance-2-0-mini",
            "Seedance 2.0 Mini (경량 · 가성비)",
            "Seedance 시리즈",
            "가볍고 빠른 Seedance 2.0 경량 버전",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            30.0,
        ),
        (
            "bytedance/seedance-1.5-pro",
            "Seedance 1.5 Pro (커머스 · 일관성)",
            "Seedance 시리즈",
            "제품·인물 일관성과 다이내믹한 숏폼 컷 전환에 최적화",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            50.0,
        ),
        (
            "bytedance/v1-pro-text-to-video",
            "Seedance V1 Pro (고품질 · 자동 i2v)",
            "Seedance 시리즈",
            "Seedance V1 프로 모델 · 시작 이미지 첨부 시 자동 i2v 전환",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            45.0,
        ),
        (
            "bytedance/v1-lite-text-to-video",
            "Seedance V1 Lite (경량 · 자동 i2v)",
            "Seedance 시리즈",
            "Seedance V1 경량 저비용 버전 · 시작 이미지 첨부 시 자동 i2v 전환",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            25.0,
        ),
        // Omni Series
        (
            "kling-3.0-omni/text-to-video",
            "Kling 3.0 Omni (멀티샷 · 오디오 · 자동 i2v)",
            "Omni 시리즈",
            "멀티샷 구성·오디오·자동 i2v 전환을 지원하는 Kling 3.0 Omni",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            95.0,
        ),
        (
            "kling-3.0-omni/reference-to-video",
            "Kling 3.0 Omni Reference (캐릭터·제품 참조)",
            "Omni 시리즈",
            "첨부 이미지의 캐릭터·제품 외형을 유지하며 숏폼 영상 생성",
            true,
            true,
            5,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            105.0,
        ),
        (
            "gemini-omni-video",
            "Gemini Omni Video (멀티모달 옴니)",
            "Omni 시리즈",
            "텍스트·이미지 멀티모달 이해력이 뛰어난 Omni 비디오 모델",
            true,
            true,
            8,
            &[5, 8, 10],
            &["9:16", "16:9", "1:1"],
            75.0,
        ),
        // Kling Series
        (
            "kling-4.5-preview/text-to-video",
            "Kling 4.5 Preview (최신 플래그십 · 자동 i2v)",
            "Kling 시리즈",
            "최신 Kling 4.5 프리뷰 · 초고화질 물리·카메라 연출 · 자동 i2v 전환",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            110.0,
        ),
        (
            "kling-3.0/video",
            "Kling 3.0 (멀티샷 · 고물리)",
            "Kling 시리즈",
            "카메라 무빙과 복잡한 물리 표현이 뛰어난 Kling 3.0",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            90.0,
        ),
        (
            "kling-2.6/text-to-video",
            "Kling 2.6 (역동적 모션 · 오디오)",
            "Kling 시리즈",
            "인물·제품 동작 표현 우수 · 시작 이미지 첨부 시 자동 i2v 전환",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            55.0,
        ),
        (
            "kling/v2-5-turbo-text-to-video-pro",
            "Kling 2.5 Turbo Pro (고속 프로 · 자동 i2v)",
            "Kling 시리즈",
            "빠른 터보 렌더링 + 프로 화질 · 시작 이미지 시 자동 i2v 전환",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            48.0,
        ),
        (
            "kling/v2-1-pro",
            "Kling 2.1 Pro (안정형 고품질)",
            "Kling 시리즈",
            "검증된 안정성과 부드러운 동작 표현의 Kling 2.1 Pro",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            45.0,
        ),
        (
            "kling/v2-1-standard",
            "Kling 2.1 Standard (가성비)",
            "Kling 시리즈",
            "저비용 테스트 및 대량 제작용 Kling 2.1 Standard",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            28.0,
        ),
        // Wan Series (Alibaba)
        (
            "wan/2-7-text-to-video",
            "Alibaba Wan 2.7 (최신 1080p · 자동 i2v)",
            "Wan 시리즈",
            "최신 Wan 2.7 · 선명한 디테일과 높은 프롬프트 충실도 · 자동 i2v 전환",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            50.0,
        ),
        (
            "wan/2-6-text-to-video",
            "Alibaba Wan 2.6 (다목적 숏폼 · 자동 i2v)",
            "Wan 시리즈",
            "안정적인 다목적 숏폼 생성 · 시작 이미지 첨부 시 자동 i2v 전환",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            40.0,
        ),
        (
            "wan/2-5-text-to-video",
            "Alibaba Wan 2.5 (안정형 · 자동 i2v)",
            "Wan 시리즈",
            "자연스러운 모션과 가성비의 Wan 2.5 · 자동 i2v 전환",
            true,
            false,
            5,
            &[5, 10],
            &["9:16", "16:9", "1:1"],
            35.0,
        ),
        (
            "wan/2-2-a14b-text-to-video-turbo",
            "Alibaba Wan 2.2 Turbo (초고속 · 자동 i2v)",
            "Wan 시리즈",
            "A14B 터보 초고속 오픈소스 모델 · 저비용 대량 생성 추천",
            true,
            false,
            5,
            &[5, 8],
            &["9:16", "16:9", "1:1"],
            22.0,
        ),
        // LTX Series (Lightricks)
        (
            "ltx/2-5-pro-text-to-video",
            "LTX 2.5 Pro (고디테일 · 네이티브 오디오 · 자동 i2v)",
            "LTX 시리즈",
            "얼굴·질감·화면 텍스트 표현력 우수 · 동기화 오디오 및 최대 15초 지원",
            true,
            true,
            6,
            &[6, 8, 10, 12, 15],
            &["9:16", "16:9", "1:1"],
            55.0,
        ),
        (
            "ltx/2-5-fast-text-to-video",
            "LTX 2.5 Fast (초고속 · 네이티브 오디오 · 자동 i2v)",
            "LTX 시리즈",
            "단일 패스 초고속 영상+오디오 동시 생성 · 자동 i2v 전환",
            true,
            true,
            6,
            &[6, 8, 10, 12, 15],
            &["9:16", "16:9", "1:1"],
            32.0,
        ),
        // Other (Sora, Hailuo)
        (
            "sora-2/text-to-video",
            "OpenAI Sora 2 (시네마틱 · 오디오)",
            "기타 (Sora · Hailuo)",
            "높은 물리 사실성과 영화 같은 장면 연출 · 시작 이미지 지원",
            true,
            true,
            5,
            &[5, 10],
            &["9:16", "16:9"],
            80.0,
        ),
        (
            "hailuo/02-text-to-video-standard",
            "MiniMax Hailuo 02 (가성비 · 고속)",
            "기타 (Sora · Hailuo)",
            "빠른 렌더링과 높은 프롬프트 충실도 · 저비용 테스트 추천",
            true,
            false,
            6,
            &[6, 10],
            &["9:16", "16:9", "1:1"],
            35.0,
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
                credits,
            )| {
                let usd = *credits * KIE_USD_PER_CREDIT;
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
                    approx_credits: Some(*credits),
                    approx_price_usd: Some(usd),
                    price_display: format!(
                        "약 {} credits (~{}/클립)",
                        format_credits(*credits),
                        format_usd(usd)
                    ),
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

/// Resolves the Kie.ai model identifier, switching text-to-video slugs to image-to-video
/// equivalents when a starting reference image is attached.
pub fn resolve_kie_video_model_id(raw_model: &str, has_ref_image: bool) -> String {
    let trimmed = raw_model.trim();
    let base = if trimmed.is_empty() {
        DEFAULT_SHORTS_MODEL
    } else {
        trimmed
    };
    if !has_ref_image {
        return base.to_string();
    }
    if base.contains("text-to-video") {
        return base.replace("text-to-video", "image-to-video");
    }
    base.to_string()
}

/// Normalizes aspect ratio to one of Kie.ai's standard video aspect ratios.
pub fn normalize_video_aspect_ratio(raw: &str) -> String {
    match raw.trim() {
        "16:9" => "16:9".to_string(),
        "1:1" => "1:1".to_string(),
        _ => "9:16".to_string(),
    }
}

/// Builds a `POST https://api.kie.ai/api/v1/jobs/createTask` JSON payload for video generation.
pub fn build_kie_video_create_task_payload(
    raw_model: &str,
    prompt: &str,
    aspect_ratio: &str,
    duration_sec: u32,
    with_audio: bool,
    ref_image_url: Option<&str>,
) -> Value {
    let clean_ref = ref_image_url.map(str::trim).filter(|s| !s.is_empty());
    let effective_model = resolve_kie_video_model_id(raw_model, clean_ref.is_some());
    let ratio = normalize_video_aspect_ratio(aspect_ratio);
    let dur = duration_sec.clamp(4, 15);
    let clean_prompt = prompt.trim();
    let lower = effective_model.to_ascii_lowercase();

    let mut input = serde_json::Map::new();
    input.insert("prompt".to_string(), Value::String(clean_prompt.to_string()));
    input.insert("aspect_ratio".to_string(), Value::String(ratio.clone()));

    if lower.starts_with("veo") || lower.starts_with("gemini-omni") {
        input.insert("duration".to_string(), json!(dur));
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
        }
    } else if lower.starts_with("muse/") {
        input.insert("duration".to_string(), json!(dur));
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
            input.insert("reference_image_urls".to_string(), json!([url]));
        }
    } else if lower.starts_with("kling-3.0-omni") {
        input.insert("duration".to_string(), json!(dur));
        input.insert("audio".to_string(), Value::Bool(with_audio));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else if lower.starts_with("kling") {
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        input.insert("sound".to_string(), Value::Bool(with_audio));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
            input.insert("image_urls".to_string(), json!([url]));
        }
    } else if lower.contains("seedance-2") {
        input.insert("duration".to_string(), json!(dur));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("generate_audio".to_string(), Value::Bool(with_audio));
        if let Some(url) = clean_ref {
            input.insert("reference_image_urls".to_string(), json!([url]));
        }
    } else if lower.contains("seedance") {
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("generate_audio".to_string(), Value::Bool(with_audio));
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
        }
    } else if lower.starts_with("bytedance/v1-") {
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else if lower.starts_with("sora") {
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_urls".to_string(), json!([url]));
        }
    } else if lower.starts_with("hailuo") {
        let hailuo_dur = if dur >= 8 { "10" } else { "6" };
        input.insert("duration".to_string(), Value::String(hailuo_dur.to_string()));
        input.insert("resolution".to_string(), Value::String("768P".to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else if lower.starts_with("wan/2-7") {
        input.insert("duration".to_string(), json!(dur));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        input.insert("ratio".to_string(), Value::String(ratio.clone()));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else if lower.starts_with("wan") {
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else if lower.starts_with("ltx/") {
        let ltx_dur = dur.clamp(6, 20);
        input.insert("duration".to_string(), json!(ltx_dur));
        input.insert("resolution".to_string(), Value::String("720p".to_string()));
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
        }
    } else {
        // Generic / custom Kie.ai video model payload
        input.insert("duration".to_string(), Value::String(dur.to_string()));
        if with_audio {
            input.insert("sound".to_string(), Value::Bool(true));
        }
        if let Some(url) = clean_ref {
            input.insert("image_url".to_string(), Value::String(url.to_string()));
            input.insert("image_urls".to_string(), json!([url]));
        }
    }

    json!({
        "model": effective_model,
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
        for key in ["resultUrls", "videoUrls", "urls", "videos"] {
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
        for key in ["videoUrl", "video_url", "resultUrl", "url", "downloadUrl"] {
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
    project.model = if project.model.trim().is_empty() {
        DEFAULT_SHORTS_MODEL.to_string()
    } else {
        project.model.trim().to_string()
    };
    project.duration_sec = project.duration_sec.clamp(4, 15);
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
        sc.duration_sec = sc.duration_sec.clamp(4, 15);
        sc.narration = sc.narration.trim().to_string();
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

pub fn build_shorts_plan_prompt(req: &PlanShortsRequest) -> String {
    let scene_count = req.scene_count.clamp(1, 4);
    let ratio = normalize_video_aspect_ratio(&req.aspect_ratio);
    let dur = req.duration_sec.clamp(4, 15);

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
        prompt.push_str(&format!(
            "\n[업체 기초자료]\n- 업체명: {}\n- 업종: {}\n- 소개: {}\n",
            biz.name.trim(),
            biz.category.trim(),
            biz.description.trim()
        ));
    }

    if !req.quality_directives.is_empty() {
        prompt.push_str("\n[반드시 반영할 SNS 품질 개선 지침]\n");
        for (i, line) in req.quality_directives.iter().take(8).enumerate() {
            prompt.push_str(&format!("{}. {}\n", i + 1, line.trim()));
        }
    }

    prompt.push_str(&format!(
        r#"
[작성 규칙]
1. `visual_prompt`는 반드시 **자연스럽고 구체적인 영어(English)** 영상 생성 프롬프트로 작성하세요. 피사체, 동작(action), 카메라 무빙(예: slow push-in, handheld tracking, macro pan), 조명, 질감, 색감, 분위기, 사운드 힌트를 포함하고 화면 위 텍스트/워터마크는 넣지 마세요 (no text, no watermark).
2. `title`, `hook_line`, `caption`, `narration`, `on_screen_text`, `hashtags`는 자연스러운 한국어로 작성하세요.
3. 첫 씬(role: "hook")은 첫 2초 안에 시선을 사로잡는 시각적 훅으로 설계하세요.
4. `scenes` 배열은 정확히 {scene_count}개 항목을 포함하세요.
5. 아래 JSON 객체 1개만 출력하고 다른 설명이나 마크다운 문구는 넣지 마세요.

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
      "narration": "한국어 내레이션 대사",
      "on_screen_text": "화면 자막 문구 (짧고 임팩트 있게)",
      "camera_motion": "예: 슬로우 푸시인 / 클로즈업 팬",
      "visual_prompt": "Vertical 9:16 cinematic shot, ... smooth camera movement, natural lighting, high detail, no text, no watermark"
    }}
  ]
}}"#,
        scene_count = scene_count,
        dur = dur
    ));

    prompt
}

pub fn parse_shorts_plan_json(raw: &str, req: &PlanShortsRequest) -> Result<ShortsProject, String> {
    let stripped = strip_code_fences(raw);
    let obj_str = extract_json_object(stripped).unwrap_or(stripped);
    let val: Value = serde_json::from_str(obj_str).map_err(|e| {
        format!(
            "PARSE_ERROR|AI 쇼츠 기획 응답 JSON 파싱에 실패했습니다.|{}: {}",
            e,
            raw.chars().take(400).collect::<String>()
        )
    })?;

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

    let mut scenes: Vec<ShortsScene> = val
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
                            .map(|v| (v as u32).clamp(4, 15))
                            .unwrap_or(req.duration_sec.clamp(4, 15)),
                        narration: item
                            .get("narration")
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
                        video_path: None,
                        video_url: None,
                        model: None,
                        task_id: None,
                        status: "planned".to_string(),
                        error_message: None,
                    }
                })
                .filter(|sc| !sc.visual_prompt.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if scenes.is_empty() {
        scenes.push(ShortsScene {
            index: 0,
            role: "hook".to_string(),
            duration_sec: req.duration_sec.clamp(4, 15),
            narration: hook_line.clone(),
            on_screen_text: title.clone(),
            camera_motion: "smooth cinematic push-in".to_string(),
            visual_prompt: format!(
                "Vertical {} cinematic short-form video about {}, dynamic natural lighting, smooth camera motion, high detail, no text, no watermark",
                normalize_video_aspect_ratio(&req.aspect_ratio),
                req.topic.trim()
            ),
            ref_image_path: default_ref,
            video_path: None,
            video_url: None,
            model: None,
            task_id: None,
            status: "planned".to_string(),
            error_message: None,
        });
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
        duration_sec: req.duration_sec.clamp(4, 15),
        with_audio: req.with_audio,
        business_id: req.business_id.clone(),
        hook_line,
        caption,
        hashtags,
        style_direction,
        scenes,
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

/// Generates Kie.ai videos for the specified scenes (or all scenes if `scene_indices` is None).
/// Strictly requires a configured Kie.ai API key.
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
        let scene = &updated.scenes[scene_idx];
        let prompt = scene.visual_prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(format!(
                "INVALID_INPUT|{}번 씬의 영상 프롬프트가 비어 있습니다.",
                scene_idx + 1
            ));
        }

        on_progress(&format!(
            "씬 {}/{} 준비 중 ({})...",
            step + 1,
            total,
            updated.model
        ));

        let ref_url = if let Some(ref_path_str) = scene
            .ref_image_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let p = Path::new(ref_path_str);
            if p.is_file() {
                on_progress(&format!(
                    "씬 {}/{} 시작 이미지 업로드 중 (Kie.ai)...",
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

        let payload = build_kie_video_create_task_payload(
            &updated.model,
            &prompt,
            &updated.aspect_ratio,
            scene.duration_sec.max(4),
            updated.with_audio,
            ref_url.as_deref(),
        );
        let used_model = payload
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(&updated.model)
            .to_string();

        let stamp = now_epoch_ms();
        let out_file: PathBuf = project_dir.join(format!("scene_{:02}_{}.mp4", scene_idx + 1, stamp));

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
                sc.video_path = Some(out_file.to_string_lossy().to_string());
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
            "\n--- 씬 {} ({}, {}초) ---\n자막: {}\n내레이션: {}\n카메라: {}\n프롬프트: {}\n",
            i + 1,
            sc.role,
            sc.duration_sec,
            sc.on_screen_text,
            sc.narration,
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
            resolve_kie_video_model_id("kling-2.6/text-to-video", false),
            "kling-2.6/text-to-video"
        );
        assert_eq!(
            resolve_kie_video_model_id("kling-2.6/text-to-video", true),
            "kling-2.6/image-to-video"
        );
        assert_eq!(
            resolve_kie_video_model_id("sora-2/text-to-video", true),
            "sora-2/image-to-video"
        );
        assert_eq!(resolve_kie_video_model_id("veo3_fast", true), "veo3_fast");
    }

    #[test]
    fn build_kie_video_payload_covers_models_and_refs() {
        let veo = build_kie_video_create_task_payload(
            "veo3_fast",
            "Vertical café latte pour",
            "9:16",
            8,
            true,
            Some("https://cdn.example/start.jpg"),
        );
        assert_eq!(veo["model"], "veo3_fast");
        assert_eq!(veo["input"]["aspect_ratio"], "9:16");
        assert_eq!(veo["input"]["image_urls"][0], "https://cdn.example/start.jpg");

        let kling = build_kie_video_create_task_payload(
            "kling-2.6/text-to-video",
            "Product reveal",
            "9:16",
            5,
            true,
            Some("https://cdn.example/ref.jpg"),
        );
        assert_eq!(kling["model"], "kling-2.6/image-to-video");
        assert_eq!(kling["input"]["sound"], true);
        assert_eq!(kling["input"]["image_url"], "https://cdn.example/ref.jpg");

        let muse = build_kie_video_create_task_payload(
            "muse/video-2-0",
            "Cafe morning pour",
            "9:16",
            5,
            true,
            Some("https://cdn.example/cafe.jpg"),
        );
        assert_eq!(muse["model"], "muse/video-2-0");
        assert_eq!(muse["input"]["duration"], 5);
        assert_eq!(muse["input"]["reference_image_urls"][0], "https://cdn.example/cafe.jpg");

        let seedance25 = build_kie_video_create_task_payload(
            "bytedance/seedance-2-5",
            "Dynamic product spin",
            "9:16",
            8,
            true,
            Some("https://cdn.example/prod.jpg"),
        );
        assert_eq!(seedance25["model"], "bytedance/seedance-2-5");
        assert_eq!(seedance25["input"]["reference_image_urls"][0], "https://cdn.example/prod.jpg");
        assert_eq!(seedance25["input"]["generate_audio"], true);

        let omni = build_kie_video_create_task_payload(
            "kling-3.0-omni/text-to-video",
            "Multi-shot food tour",
            "9:16",
            5,
            true,
            Some("https://cdn.example/dish.jpg"),
        );
        assert_eq!(omni["model"], "kling-3.0-omni/image-to-video");
        assert_eq!(omni["input"]["audio"], true);

        let wan27 = build_kie_video_create_task_payload(
            "wan/2-7-text-to-video",
            "Neon street rain",
            "9:16",
            5,
            false,
            Some("https://cdn.example/rain.jpg"),
        );
        assert_eq!(wan27["model"], "wan/2-7-image-to-video");
        assert_eq!(wan27["input"]["ratio"], "9:16");

        let ltx = build_kie_video_create_task_payload(
            "ltx/2-5-pro-text-to-video",
            "Bakery bread steam",
            "9:16",
            5,
            true,
            Some("https://cdn.example/bread.jpg"),
        );
        assert_eq!(ltx["model"], "ltx/2-5-pro-image-to-video");
        assert_eq!(ltx["input"]["duration"], 6);

        let models = kie_video_models();
        for required in [
            "muse/video-2-0",
            "bytedance/seedance-2-5",
            "bytedance/seedance-2-0",
            "bytedance/seedance-1.5-pro",
            "bytedance/v1-pro-text-to-video",
            "kling-3.0-omni/text-to-video",
            "gemini-omni-video",
            "kling-4.5-preview/text-to-video",
            "kling-3.0/video",
            "wan/2-7-text-to-video",
            "wan/2-2-a14b-text-to-video-turbo",
            "ltx/2-5-pro-text-to-video",
            "ltx/2-5-fast-text-to-video",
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
}

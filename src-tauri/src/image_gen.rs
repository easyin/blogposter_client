use crate::env_check::{self, build_agy_tokio_command, strip_ansi};
use crate::gemini::classify_cli_failure;
use crate::image_fetch::{encode_base64, is_safe_public_image_url, save_normalized_image};
use futures_util::future::join_all;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

const DEAPI_BASE_URL: &str = "https://api.deapi.ai";
const KIE_BASE_URL: &str = "https://api.kie.ai";
const KIE_UPLOAD_BASE_URL: &str = "https://kieai.redpandaai.co";
const KIE_USD_PER_CREDIT: f64 = 0.005;
const MAX_GENERATED_IMAGE_BYTES: usize = 20 * 1024 * 1024;
static KIE_UPLOAD_SEQ: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ImageSettings {
    #[serde(default)]
    pub deapi_api_key: String,
    #[serde(default)]
    pub kie_api_key: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub deapi_model: Option<String>,
    #[serde(default)]
    pub kie_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BalanceResult {
    pub provider: String,
    pub ok: bool,
    pub amount: Option<f64>,
    pub unit: String,
    pub display: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImageModelInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub default_width: u32,
    pub default_height: u32,
    pub default_steps: u32,
    pub default_guidance: Option<f64>,
    pub approx_price_usd: Option<f64>,
    pub approx_credits: Option<f64>,
    pub price_display: String,
    #[serde(default)]
    pub supports_img2img: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelPriceResult {
    pub provider: String,
    pub model: String,
    pub unit_price_usd: Option<f64>,
    pub unit_credits: Option<f64>,
    pub display: String,
    pub live: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImagePromptInput {
    pub index: usize,
    pub prompt: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub ref_image_path: Option<String>,
    #[serde(default)]
    pub extra_ref_paths: Vec<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GeneratedImageResult {
    pub index: usize,
    pub path: String,
    pub title: String,
    pub prompt: String,
    pub provider: String,
    pub model: String,
    pub width: u32,
    pub height: u32,
    pub thumb_data_url: String,
    #[serde(default)]
    pub mode: String,
}

fn clean_opt(opt: Option<String>) -> Option<String> {
    opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn normalize_settings(mut settings: ImageSettings) -> ImageSettings {
    settings.deapi_api_key = settings.deapi_api_key.trim().to_string();
    settings.kie_api_key = settings.kie_api_key.trim().to_string();
    settings.provider = clean_opt(settings.provider);
    settings.deapi_model = clean_opt(settings.deapi_model);
    settings.kie_model = clean_opt(settings.kie_model);
    settings
}

pub fn load_image_settings_from(path: &Path) -> Result<ImageSettings, String> {
    if !path.exists() {
        return Ok(ImageSettings::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("이미지 설정 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(ImageSettings::default());
    }
    let parsed: ImageSettings = serde_json::from_str(&raw)
        .map_err(|e| format!("이미지 설정 JSON 파싱 실패: {}", e))?;
    Ok(normalize_settings(parsed))
}

pub fn save_image_settings_to(
    path: &Path,
    settings: &ImageSettings,
) -> Result<ImageSettings, String> {
    let normalized = normalize_settings(settings.clone());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("이미지 설정 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("이미지 설정 직렬화 실패: {}", e))?;

    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("이미지 설정 임시 파일 저장 실패: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
    }

    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("이미지 설정 파일 저장 실패: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }

    Ok(normalized)
}

fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("BlogPosterClient/0.1")
        .build()
        .map_err(|e| format!("NETWORK_ERROR|HTTP 클라이언트 초기화 실패.|{}", e))
}

fn json_as_f64(val: Option<&Value>) -> Option<f64> {
    match val? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn json_as_u32(val: Option<&Value>) -> Option<u32> {
    match val? {
        Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        Value::String(s) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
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

// ---------- deAPI Helpers ----------

pub fn parse_deapi_balance_json(val: &Value) -> Option<(f64, String)> {
    let amount = json_as_f64(val.pointer("/data/balance"))
        .or_else(|| json_as_f64(val.get("balance")))
        .or_else(|| json_as_f64(val.pointer("/data/credits")))
        .or_else(|| json_as_f64(val.get("credits")))?;
    let currency = val
        .pointer("/data/currency")
        .and_then(Value::as_str)
        .or_else(|| val.get("currency").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("USD")
        .to_string();
    Some((amount, currency))
}

fn align_dim(val: u32, min_v: u32, max_v: u32) -> u32 {
    let clamped = val.clamp(min_v.max(256), max_v.max(256));
    let aligned = (clamped / 64) * 64;
    aligned.max(min_v.max(256)).min(max_v.max(256))
}

pub fn default_deapi_models() -> Vec<ImageModelInfo> {
    vec![
        ImageModelInfo {
            id: "Flux1schnell".to_string(),
            name: "FLUX.1 Schnell".to_string(),
            description: "빠른 생성 · 블로그 범용 추천".to_string(),
            default_width: 1024,
            default_height: 768,
            default_steps: 4,
            default_guidance: None,
            approx_price_usd: Some(0.0020),
            approx_credits: None,
            price_display: "약 $0.0014~$0.0025 / 장".to_string(),
            supports_img2img: false,
        },
        ImageModelInfo {
            id: "Flux_2_Klein_4B_BF16".to_string(),
            name: "FLUX.2 Klein 4B".to_string(),
            description: "초고속 경량 · img2img 지원".to_string(),
            default_width: 1024,
            default_height: 768,
            default_steps: 4,
            default_guidance: None,
            approx_price_usd: Some(0.0020),
            approx_credits: None,
            price_display: "약 $0.0015~$0.0030 / 장".to_string(),
            supports_img2img: true,
        },
        ImageModelInfo {
            id: "ZImageTurbo_INT8".to_string(),
            name: "Z-Image Turbo".to_string(),
            description: "자연스러운 인물·사물 묘사".to_string(),
            default_width: 1024,
            default_height: 768,
            default_steps: 8,
            default_guidance: Some(3.5),
            approx_price_usd: Some(0.0025),
            approx_credits: None,
            price_display: "약 $0.0020~$0.0040 / 장".to_string(),
            supports_img2img: false,
        },
    ]
}

pub fn parse_deapi_all_image_models_json(val: &Value) -> Vec<(ImageModelInfo, bool)> {
    let Some(items) = val.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(slug) = item
            .get("slug")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let inf_types = item.get("inference_types").and_then(Value::as_array);
        let supports_txt2img = inf_types.is_some_and(|arr| {
            arr.iter()
                .any(|t| t.as_str().is_some_and(|s| s.eq_ignore_ascii_case("txt2img")))
        });
        let supports_img2img = inf_types.is_some_and(|arr| {
            arr.iter()
                .any(|t| t.as_str().is_some_and(|s| s.eq_ignore_ascii_case("img2img")))
        });
        if !supports_txt2img && !supports_img2img {
            continue;
        }

        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(slug)
            .to_string();

        let min_w = json_as_u32(item.pointer("/info/limits/width/min")).unwrap_or(256);
        let max_w = json_as_u32(item.pointer("/info/limits/width/max")).unwrap_or(2048);
        let min_h = json_as_u32(item.pointer("/info/limits/height/min")).unwrap_or(256);
        let max_h = json_as_u32(item.pointer("/info/limits/height/max")).unwrap_or(2048);
        let min_s = json_as_u32(item.pointer("/info/limits/steps/min")).unwrap_or(1);
        let max_s = json_as_u32(item.pointer("/info/limits/steps/max")).unwrap_or(50);

        let def_w = json_as_u32(item.pointer("/info/defaults/width")).unwrap_or(1024);
        let def_h = json_as_u32(item.pointer("/info/defaults/height")).unwrap_or(768);
        // Prefer landscape 1024x768 for blog readability when model limits allow it.
        let preferred_w = if max_w >= 1024 && min_w <= 1024 {
            1024
        } else {
            align_dim(def_w, min_w, max_w)
        };
        let preferred_h = if max_h >= 768 && min_h <= 768 {
            768
        } else {
            align_dim(def_h, min_h, max_h)
        };
        let steps = json_as_u32(item.pointer("/info/defaults/steps"))
            .unwrap_or(4)
            .clamp(min_s.max(1), max_s.max(1));
        let supports_guidance = item
            .pointer("/info/features/supports_guidance")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let guidance = if supports_guidance {
            json_as_f64(item.pointer("/info/defaults/guidance")).or(Some(3.5))
        } else {
            None
        };

        out.push((
            ImageModelInfo {
                id: slug.to_string(),
                name,
                description: format!(
                    "기본 {}×{}, {} steps{}",
                    preferred_w,
                    preferred_h,
                    steps,
                    if supports_img2img { " · img2img" } else { "" }
                ),
                default_width: preferred_w,
                default_height: preferred_h,
                default_steps: steps,
                default_guidance: guidance,
                approx_price_usd: None,
                approx_credits: None,
                price_display: "실시간 단가 조회 지원".to_string(),
                supports_img2img,
            },
            supports_txt2img,
        ));
    }
    out
}

pub fn parse_deapi_models_json(val: &Value) -> Vec<ImageModelInfo> {
    parse_deapi_all_image_models_json(val)
        .into_iter()
        .filter_map(|(info, txt)| if txt { Some(info) } else { None })
        .collect()
}

pub fn pick_deapi_img2img_model(
    selected: &str,
    all_models: &[ImageModelInfo],
) -> (String, u32, Option<f64>) {
    if let Some(m) = all_models
        .iter()
        .find(|m| m.id == selected && m.supports_img2img)
    {
        return (m.id.clone(), m.default_steps, m.default_guidance);
    }
    for preferred_id in ["Flux_2_Klein_4B_BF16", "QwenImageEdit_Plus_NF4"] {
        if let Some(m) = all_models
            .iter()
            .find(|m| m.id == preferred_id && m.supports_img2img)
        {
            return (m.id.clone(), m.default_steps, m.default_guidance);
        }
    }
    if let Some(m) = all_models.iter().find(|m| m.supports_img2img) {
        return (m.id.clone(), m.default_steps, m.default_guidance);
    }
    ("Flux_2_Klein_4B_BF16".to_string(), 4, None)
}

pub fn parse_deapi_price_json(val: &Value) -> Option<f64> {
    json_as_f64(val.pointer("/data/price"))
        .or_else(|| json_as_f64(val.get("price")))
        .or_else(|| json_as_f64(val.pointer("/data/cost")))
        .or_else(|| json_as_f64(val.get("cost")))
}

pub async fn fetch_deapi_balance(api_key: &str) -> Result<BalanceResult, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Ok(BalanceResult {
            provider: "deapi".to_string(),
            ok: false,
            amount: None,
            unit: "USD".to_string(),
            display: "API 키 미입력".to_string(),
            note: Some("deAPI 키를 입력하면 잔액을 확인할 수 있습니다.".to_string()),
        });
    }

    let client = build_http_client(15)?;
    let endpoints = [
        format!("{}/api/v2/account/balance", DEAPI_BASE_URL),
        format!("{}/api/v1/client/balance", DEAPI_BASE_URL),
    ];

    let mut saw_forbidden = false;
    for url in endpoints {
        let resp = client
            .get(&url)
            .bearer_auth(key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|deAPI 잔액 조회 연결 실패.|{}", e))?;

        let status = resp.status();
        if status.as_u16() == 401 {
            return Ok(BalanceResult {
                provider: "deapi".to_string(),
                ok: false,
                amount: None,
                unit: "USD".to_string(),
                display: "인증 실패 (API 키 확인)".to_string(),
                note: Some("유효하지 않은 deAPI 키입니다.".to_string()),
            });
        }
        if status.as_u16() == 403 {
            saw_forbidden = true;
            continue;
        }
        if status.as_u16() == 404 {
            continue;
        }
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Ok(BalanceResult {
                provider: "deapi".to_string(),
                ok: false,
                amount: None,
                unit: "USD".to_string(),
                display: format!("조회 실패 (HTTP {})", status.as_u16()),
                note: Some(text.chars().take(180).collect()),
            });
        }

        if let Ok(json) = resp.json::<Value>().await {
            if let Some((amount, currency)) = parse_deapi_balance_json(&json) {
                let display = if currency.eq_ignore_ascii_case("USD") {
                    format!("{} {}", format_usd(amount), currency)
                } else {
                    format!("{:.4} {}", amount, currency)
                };
                return Ok(BalanceResult {
                    provider: "deapi".to_string(),
                    ok: true,
                    amount: Some(amount),
                    unit: currency,
                    display,
                    note: None,
                });
            }
        }
    }

    if saw_forbidden {
        return Ok(BalanceResult {
            provider: "deapi".to_string(),
            ok: false,
            amount: None,
            unit: "USD".to_string(),
            display: "권한 제한 (ADMIN 키 필요)".to_string(),
            note: Some(
                "deAPI 정책상 잔액 조회는 ADMIN 권한 키가 필요합니다. 일반 추론 API 키로도 이미지 생성은 정상 동작합니다."
                    .to_string(),
            ),
        });
    }

    Ok(BalanceResult {
        provider: "deapi".to_string(),
        ok: false,
        amount: None,
        unit: "USD".to_string(),
        display: "잔액 응답을 읽지 못했습니다".to_string(),
        note: None,
    })
}

async fn fetch_deapi_all_models(api_key: Option<&str>) -> Vec<(ImageModelInfo, bool)> {
    let Ok(client) = build_http_client(12) else {
        return default_deapi_models()
            .into_iter()
            .map(|m| (m, true))
            .collect();
    };
    let url = format!("{}/api/v2/models?limit=50", DEAPI_BASE_URL);
    let mut req = client.get(&url).header("Accept", "application/json");
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        req = req.bearer_auth(key);
    }
    if let Ok(resp) = req.send().await {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<Value>().await {
                let parsed = parse_deapi_all_image_models_json(&json);
                if !parsed.is_empty() {
                    return parsed;
                }
            }
        }
    }
    default_deapi_models()
        .into_iter()
        .map(|m| (m, true))
        .collect()
}

pub async fn fetch_deapi_models(api_key: Option<&str>) -> Vec<ImageModelInfo> {
    let all = fetch_deapi_all_models(api_key).await;
    let txt_only: Vec<ImageModelInfo> = all
        .into_iter()
        .filter_map(|(m, txt)| if txt { Some(m) } else { None })
        .collect();
    if txt_only.is_empty() {
        default_deapi_models()
    } else {
        txt_only
    }
}

pub async fn fetch_deapi_price(
    api_key: Option<&str>,
    model: &str,
    width: u32,
    height: u32,
    steps: u32,
    guidance: Option<f64>,
) -> ModelPriceResult {
    let model_id = if model.trim().is_empty() {
        "Flux1schnell"
    } else {
        model.trim()
    };
    let w = width.clamp(256, 2048);
    let h = height.clamp(256, 2048);
    let s = steps.clamp(1, 50);

    let fallback = || ModelPriceResult {
        provider: "deapi".to_string(),
        model: model_id.to_string(),
        unit_price_usd: Some(0.002),
        unit_credits: None,
        display: "약 $0.0014~$0.0050 / 장 (추정)".to_string(),
        live: false,
        note: Some(format!("{}×{}, {} steps 기준 추정치", w, h, s)),
    };

    let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) else {
        return fallback();
    };
    let Ok(client) = build_http_client(10) else {
        return fallback();
    };

    let mut payload = json!({
        "model": model_id,
        "prompt": "editorial blog illustration, natural lighting",
        "width": w,
        "height": h,
        "steps": s,
        "seed": -1
    });
    if let Some(g) = guidance {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("guidance".to_string(), json!(g));
        }
    }

    let endpoints = [
        format!("{}/api/v2/images/generations/price", DEAPI_BASE_URL),
        format!("{}/api/v1/client/txt2img/price-calculation", DEAPI_BASE_URL),
    ];

    for url in endpoints {
        let Ok(resp) = client
            .post(&url)
            .bearer_auth(key)
            .header("Accept", "application/json")
            .json(&payload)
            .send()
            .await
        else {
            continue;
        };

        if matches!(resp.status().as_u16(), 404 | 405) {
            continue;
        }
        if !resp.status().is_success() {
            break;
        }
        if let Ok(json) = resp.json::<Value>().await {
            if let Some(price) = parse_deapi_price_json(&json) {
                return ModelPriceResult {
                    provider: "deapi".to_string(),
                    model: model_id.to_string(),
                    unit_price_usd: Some(price),
                    unit_credits: None,
                    display: format!("약 {} / 장", format_usd(price)),
                    live: true,
                    note: Some(format!("{}×{}, {} steps 실시간 조회", w, h, s)),
                };
            }
        }
    }

    fallback()
}

async fn download_and_save_generated_image(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    if !is_safe_public_image_url(url) {
        return Err("IMAGE_GEN_ERROR|안전하지 않은 이미지 결과 URL입니다.".to_string());
    }
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|생성된 이미지 다운로드 실패.|{}", e))?;
    if !resp.status().is_success() || !is_safe_public_image_url(resp.url().as_str()) {
        return Err(format!(
            "IMAGE_GEN_ERROR|생성된 이미지 다운로드 응답 오류 (HTTP {}).",
            resp.status().as_u16()
        ));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_GENERATED_IMAGE_BYTES {
            return Err("IMAGE_GEN_ERROR|생성된 이미지 파일 크기가 너무 큽니다.".to_string());
        }
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("NETWORK_ERROR|이미지 데이터 수신 실패.|{}", e))?;
    if bytes.is_empty() || bytes.len() > MAX_GENERATED_IMAGE_BYTES {
        return Err("IMAGE_GEN_ERROR|수신된 이미지 데이터가 비어 있거나 제한을 초과했습니다.".to_string());
    }
    let decoded = image::load_from_memory(&bytes)
        .map_err(|e| format!("IMAGE_GEN_ERROR|생성된 이미지를 디코딩하지 못했습니다.|{}", e))?;
    save_normalized_image(decoded, dest)
}

fn extract_deapi_result_url(val: &Value) -> Option<String> {
    val.pointer("/data/result_url")
        .and_then(Value::as_str)
        .or_else(|| val.get("result_url").and_then(Value::as_str))
        .or_else(|| val.pointer("/data/output/0").and_then(Value::as_str))
        .or_else(|| val.pointer("/data/images/0").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn load_reference_jpeg_bytes(path: &Path, max_dim: u32) -> Result<Vec<u8>, String> {
    let img = image::open(path).map_err(|e| {
        format!(
            "IMAGE_GEN_ERROR|업체 참고 이미지를 열지 못했습니다 ({}): {}",
            path.display(),
            e
        )
    })?;
    let (w, h) = img.dimensions();
    let resized = if w > max_dim || h > max_dim {
        img.resize(max_dim, max_dim, FilterType::Lanczos3)
    } else {
        img
    };
    let rgb = DynamicImage::ImageRgb8(resized.to_rgb8());
    let mut buf = Vec::new();
    rgb.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
        .map_err(|e| format!("IMAGE_GEN_ERROR|참고 이미지 인코딩 실패: {}", e))?;
    Ok(buf)
}

pub fn build_multipart_form_body(
    boundary: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    filename: &str,
    mime: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(file_bytes.len() + 512);
    for (k, v) in fields {
        body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{}\"\r\n\r\n", k).as_bytes(),
        );
        body.extend_from_slice(v.as_bytes());
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\n",
            file_field, filename
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", mime).as_bytes());
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    body
}

async fn finish_deapi_job(
    client: &reqwest::Client,
    api_key: &str,
    status: reqwest::StatusCode,
    body_text: &str,
    used_v1: bool,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    if status.as_u16() == 401 {
        return Err("INVALID_API_KEY|deAPI 키가 올바르지 않습니다. 설정에서 확인해 주세요.".to_string());
    }
    if status.as_u16() == 402 {
        return Err("INSUFFICIENT_BALANCE|deAPI 잔액이 부족합니다. 잔액을 충전한 뒤 다시 시도해 주세요.".to_string());
    }
    if status.as_u16() == 429 {
        return Err(format!("QUOTA_EXCEEDED|deAPI 요청 한도에 도달했습니다.|{}", body_text));
    }
    if !status.is_success() {
        return Err(format!(
            "IMAGE_GEN_ERROR|deAPI 이미지 생성 요청이 거부되었습니다 (HTTP {}).|{}",
            status.as_u16(),
            body_text
        ));
    }

    let submit_json: Value = serde_json::from_str(body_text).map_err(|e| {
        format!(
            "PARSE_ERROR|deAPI 응답 JSON을 해석하지 못했습니다.|{}: {}",
            e, body_text
        )
    })?;

    if let Some(immediate_url) = extract_deapi_result_url(&submit_json) {
        return download_and_save_generated_image(client, &immediate_url, dest).await;
    }

    let request_id = submit_json
        .pointer("/data/request_id")
        .and_then(Value::as_str)
        .or_else(|| submit_json.get("request_id").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            format!(
                "PARSE_ERROR|deAPI 작업 ID(request_id)를 받지 못했습니다.|{}",
                body_text
            )
        })?
        .to_string();

    let poll_url = if used_v1 {
        format!("{}/api/v1/client/request-status/{}", DEAPI_BASE_URL, request_id)
    } else {
        format!("{}/api/v2/jobs/{}", DEAPI_BASE_URL, request_id)
    };

    for _ in 0..45 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let poll_resp = client
            .get(&poll_url)
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|deAPI 작업 상태 조회 실패.|{}", e))?;

        let p_status = poll_resp.status();
        let p_text = poll_resp.text().await.unwrap_or_default();
        if !p_status.is_success() {
            return Err(format!(
                "IMAGE_GEN_ERROR|deAPI 작업 상태 조회 오류 (HTTP {}).|{}",
                p_status.as_u16(),
                p_text
            ));
        }

        let p_json: Value = serde_json::from_str(&p_text).map_err(|e| {
            format!(
                "PARSE_ERROR|deAPI 작업 상태 JSON 파싱 실패.|{}: {}",
                e, p_text
            )
        })?;
        let job_status = p_json
            .pointer("/data/status")
            .and_then(Value::as_str)
            .or_else(|| p_json.get("status").and_then(Value::as_str))
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        if matches!(
            job_status.as_str(),
            "done" | "succeeded" | "completed" | "success"
        ) {
            let result_url = extract_deapi_result_url(&p_json).ok_or_else(|| {
                format!(
                    "PARSE_ERROR|deAPI 작업은 완료되었으나 결과 이미지 URL이 없습니다.|{}",
                    p_text
                )
            })?;
            return download_and_save_generated_image(client, &result_url, dest).await;
        }

        if matches!(job_status.as_str(), "error" | "failed" | "cancelled") {
            return Err(format!(
                "IMAGE_GEN_ERROR|deAPI 이미지 생성 작업이 실패했습니다.|{}",
                p_text
            ));
        }
    }

    Err("TIMEOUT|deAPI 이미지 생성 대기 시간이 초과되었습니다 (90초).".to_string())
}

async fn generate_deapi_image(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    prompt: &str,
    width: u32,
    height: u32,
    steps: u32,
    guidance: Option<f64>,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    let mut payload = json!({
        "prompt": prompt,
        "model": model,
        "width": width,
        "height": height,
        "steps": steps,
        "seed": -1
    });
    if let Some(g) = guidance {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("guidance".to_string(), json!(g));
        }
    }

    let v2_url = format!("{}/api/v2/images/generations", DEAPI_BASE_URL);
    let v1_url = format!("{}/api/v1/client/txt2img", DEAPI_BASE_URL);

    let mut used_v1 = false;
    let mut resp = client
        .post(&v2_url)
        .bearer_auth(api_key)
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|deAPI 이미지 생성 요청 실패.|{}", e))?;

    if matches!(resp.status().as_u16(), 404 | 405) {
        used_v1 = true;
        resp = client
            .post(&v1_url)
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|deAPI 이미지 생성 요청 실패.|{}", e))?;
    }

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    finish_deapi_job(client, api_key, status, &body_text, used_v1, dest).await
}

async fn generate_deapi_img2img(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    prompt: &str,
    ref_path: &Path,
    steps: u32,
    guidance: Option<f64>,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    let jpeg_bytes = load_reference_jpeg_bytes(ref_path, 1024)?;
    let steps_str = steps.clamp(1, 50).to_string();
    let guidance_str = guidance.map(|g| format!("{:.2}", g));
    let mut fields = vec![
        ("model", model),
        ("prompt", prompt),
        ("steps", steps_str.as_str()),
        ("seed", "-1"),
    ];
    if let Some(ref g) = guidance_str {
        fields.push(("guidance", g.as_str()));
    }

    let boundary = format!(
        "----BlogPosterBoundary{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1)
    );
    let body = build_multipart_form_body(
        &boundary,
        &fields,
        "image",
        "reference.jpg",
        "image/jpeg",
        &jpeg_bytes,
    );
    let content_type = format!("multipart/form-data; boundary={}", boundary);

    let v2_url = format!("{}/api/v2/images/edits", DEAPI_BASE_URL);
    let v1_url = format!("{}/api/v1/client/img2img", DEAPI_BASE_URL);

    let mut used_v1 = false;
    let mut resp = client
        .post(&v2_url)
        .bearer_auth(api_key)
        .header("Accept", "application/json")
        .header("Content-Type", &content_type)
        .body(body.clone())
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|deAPI img2img 요청 실패.|{}", e))?;

    if matches!(resp.status().as_u16(), 404 | 405) {
        used_v1 = true;
        resp = client
            .post(&v1_url)
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .header("Content-Type", &content_type)
            .body(body)
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|deAPI img2img 요청 실패.|{}", e))?;
    }

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    finish_deapi_job(client, api_key, status, &body_text, used_v1, dest).await
}

// ---------- Kie.ai Helpers ----------

pub fn parse_kie_balance_json(val: &Value) -> Result<(f64, f64), String> {
    let code = val.get("code").and_then(Value::as_i64).unwrap_or(200);
    let msg = val
        .get("msg")
        .and_then(Value::as_str)
        .unwrap_or("알 수 없는 오류");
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
        return Err(format!("IMAGE_GEN_ERROR|Kie.ai 오류 (code {}): {}", code, msg));
    }
    let credits = json_as_f64(val.get("data")).ok_or_else(|| {
        "PARSE_ERROR|Kie.ai 크레딧 수치를 파싱하지 못했습니다.".to_string()
    })?;
    let usd = credits * KIE_USD_PER_CREDIT;
    Ok((credits, usd))
}

fn format_credits(credits: f64) -> String {
    if credits.fract().abs() > 0.05 {
        format!("{:.1}", credits)
    } else {
        format!("{:.0}", credits)
    }
}

pub fn kie_models() -> Vec<ImageModelInfo> {
    let specs: &[(&str, &str, &str, f64, bool)] = &[
        ("z-image", "Z-Image (nsfw)", "빠르고 저렴한 범용 생성 (추천)", 2.0, false),
        (
            "nano-banana-3",
            "Nano Banana 3 (1K)",
            "최신 Nano Banana 3 · 1K 건당 $0.02(4cr) · 다중 img2img (추천)",
            4.0,
            true,
        ),
        (
            "seedream/5-5-text-to-image",
            "Seedream 5.5 (1K) (nsfw)",
            "최신 Seedream 5.5 · 멀티턴 일관성 편집 · 1K $0.018(3.6cr) · img2img",
            3.6,
            true,
        ),
        (
            "google/nano-banana",
            "Nano Banana (Gemini Flash)",
            "빠르고 자연스러운 일상·블로그 사진 · img2img",
            4.0,
            true,
        ),
        (
            "nano-banana-2",
            "Nano Banana 2 (1K)",
            "균형 잡힌 최신 Gemini 이미지 생성 · img2img",
            8.0,
            true,
        ),
        (
            "nano-banana-pro",
            "Nano Banana Pro (1K)",
            "고해상도·디테일 강화 · img2img",
            18.0,
            true,
        ),
        (
            "google/imagen4-fast",
            "Google Imagen 4 Fast",
            "빠른 포토리얼리스틱 생성",
            6.0,
            false,
        ),
        (
            "google/imagen4",
            "Google Imagen 4",
            "고품질 시네마틱 이미지",
            10.0,
            false,
        ),
        (
            "flux-2/pro-text-to-image",
            "FLUX.2 Pro (nsfw)",
            "실사감 높은 고품질 생성 · img2img",
            12.0,
            true,
        ),
        (
            "gpt-image/1.5-text-to-image",
            "GPT Image 1.5",
            "프롬프트 이해도가 높은 이미지 생성 · img2img",
            10.0,
            true,
        ),
        (
            "seedream/5-pro-text-to-image",
            "Seedream 5 Pro (nsfw)",
            "감성적인 색감·에디토리얼 일러스트 · img2img",
            9.0,
            true,
        ),
    ];

    specs
        .iter()
        .map(|(id, name, desc, credits, supports_img2img)| {
            let usd = credits * KIE_USD_PER_CREDIT;
            ImageModelInfo {
                id: (*id).to_string(),
                name: (*name).to_string(),
                description: (*desc).to_string(),
                default_width: 1024,
                default_height: 768,
                default_steps: 4,
                default_guidance: None,
                approx_price_usd: Some(usd),
                approx_credits: Some(*credits),
                price_display: format!(
                    "약 {} credits (~{}/장)",
                    format_credits(*credits),
                    format_usd(usd)
                ),
                supports_img2img: *supports_img2img,
            }
        })
        .collect()
}

pub fn kie_model_price(model: &str) -> ModelPriceResult {
    let target = model.trim();
    let list = kie_models();
    let matched = list
        .iter()
        .find(|m| m.id == target)
        .unwrap_or(&list[0]);
    let credits = matched.approx_credits.unwrap_or(4.0);
    let usd = matched
        .approx_price_usd
        .unwrap_or(credits * KIE_USD_PER_CREDIT);
    ModelPriceResult {
        provider: "kie".to_string(),
        model: matched.id.clone(),
        unit_price_usd: Some(usd),
        unit_credits: Some(credits),
        display: format!(
            "약 {} credits (약 {}) / 장",
            format_credits(credits),
            format_usd(usd)
        ),
        live: false,
        note: Some("Kie.ai 문서 기준 1 credit = $0.005 (해상도·옵션에 따라 변동 가능)".to_string()),
    }
}

pub fn resolve_aspect_dimensions(
    aspect_ratio: Option<&str>,
    req_w: Option<u32>,
    req_h: Option<u32>,
    fallback_w: u32,
    fallback_h: u32,
) -> (u32, u32) {
    let round16 = |v: f64| -> u32 {
        let clamped = v.clamp(512.0, 1280.0);
        ((clamped / 16.0).round() as u32 * 16).clamp(512, 1280)
    };

    if let (Some(w), Some(h)) = (req_w.filter(|&v| v > 0), req_h.filter(|&v| v > 0)) {
        let max_side = w.max(h) as f64;
        let scale = if max_side > 1040.0 { 1040.0 / max_side } else { 1.0 };
        return (round16(w as f64 * scale), round16(h as f64 * scale));
    }

    match aspect_ratio.map(str::trim).unwrap_or("") {
        "4:5" => (832, 1040),
        "1:1" => (1024, 1024),
        "9:16" => (576, 1024),
        "3:4" => (768, 1024),
        "4:3" => (1024, 768),
        "16:9" => (1024, 576),
        other => {
            if let Some((rw_str, rh_str)) = other.split_once(':') {
                if let (Ok(rw), Ok(rh)) = (rw_str.trim().parse::<f64>(), rh_str.trim().parse::<f64>()) {
                    if rw > 0.0 && rh > 0.0 {
                        if rw >= rh {
                            let w = 1024.0;
                            let h = w * (rh / rw);
                            return (round16(w), round16(h));
                        } else {
                            let h = 1040.0;
                            let w = h * (rw / rh);
                            return (round16(w), round16(h));
                        }
                    }
                }
            }
            (fallback_w, fallback_h)
        }
    }
}

fn map_gpt_image_aspect(aspect: &str) -> &'static str {
    match aspect.trim() {
        "1:1" => "1:1",
        "4:5" | "9:16" | "3:4" | "2:3" => "2:3",
        _ => "3:2",
    }
}

fn map_seedream55_aspect(aspect: &str) -> &'static str {
    match aspect.trim() {
        "1:1" => "1:1",
        "4:3" => "4:3",
        "3:4" | "4:5" => "3:4",
        "5:4" => "4:3",
        "16:9" => "16:9",
        "9:16" => "9:16",
        "2:3" => "2:3",
        "3:2" => "3:2",
        "21:9" => "21:9",
        _ => "4:3",
    }
}

pub fn kie_prompt_max_bytes(model: &str) -> usize {
    match model.trim() {
        "z-image" => 980,
        "seedream/5-pro-text-to-image" | "seedream/5-pro-image-to-image" => 2_900,
        "nano-banana-2" | "nano-banana-3" | "nano-banana-pro" => 9_800,
        "seedream/5-5-text-to-image"
        | "seedream/5-5-image-to-image"
        | "flux-2/pro-text-to-image"
        | "flux-2/pro-image-to-image"
        | "google/imagen4"
        | "google/imagen4-fast"
        | "google/nano-banana"
        | "google/nano-banana-edit"
        | "gpt-image/1.5-text-to-image"
        | "gpt-image/1.5-image-to-image"
        | _ => 4_800,
    }
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn strip_visual_identity_tags(line: &str) -> String {
    let marker = " [VISUAL IDENTITY:";
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find(marker) {
        out.push_str(&rest[..start]);
        let after_marker = &rest[start + marker.len()..];
        if let Some(close) = after_marker.find(']') {
            rest = &after_marker[close + 1..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn compact_stage1_bubble_dedup(prompt: &str) -> String {
    let has_bible = prompt.contains("[SERIES VISUAL BIBLE");
    let mut seen_strict_attr = false;
    let mut seen_arrange = false;
    let mut out_lines: Vec<String> = Vec::new();

    for line in prompt.split('\n') {
        if line.starts_with("STRICT SPEAKER-TAIL ATTRIBUTION:") {
            if seen_strict_attr {
                continue;
            }
            seen_strict_attr = true;
        }
        if line.starts_with("Arrange all bubbles cleanly in comic reading order") {
            if seen_arrange {
                continue;
            }
            seen_arrange = true;
        }

        let mut cleaned = if has_bible {
            strip_visual_identity_tags(line)
        } else {
            line.to_string()
        };
        cleaned = cleaned
            .replace(
                " — pointer tail MUST point directly to this character's mouth/head (NOT to any other character)",
                " — tail to this speaker",
            )
            .replace(
                " — pointer tail MUST point directly to this speaker's mouth/head",
                " — tail to this speaker",
            )
            .replace(
                " — trailing thought-dots MUST point directly to this character's head (NOT to any other character)",
                " — dots to this speaker",
            )
            .replace(
                " — trailing thought-dots MUST point directly to this speaker's head",
                " — dots to this speaker",
            );
        out_lines.push(cleaned);
    }

    out_lines.join("\n")
}

fn replace_ref_lock_block(section: &str, marker: &str, replacement: &str) -> Option<String> {
    if section.starts_with(marker) {
        return Some(replacement.to_string());
    }
    let needle = format!("\n{}", marker);
    section
        .find(&needle)
        .map(|idx| format!("{}\n{}", &section[..idx], replacement))
}

fn compact_stage2_boilerplate(stage1: &str) -> String {
    let mut out_sections: Vec<String> = Vec::new();

    for section in stage1.split("\n\n") {
        let mut s = section.to_string();
        if let Some(replaced) = replace_ref_lock_block(
            &s,
            "SAME-SCENE CONTINUITY LOCK (",
            "SAME-SCENE LOCK: Keep Reference #1's exact room, props, lighting, character faces/outfits & posture; change ONLY camera framing, gaze & expression.",
        ) {
            s = replaced;
        } else if let Some(replaced) = replace_ref_lock_block(
            &s,
            "CRITICAL ANTI-CLONE RULE (",
            "ANTI-CLONE: Copy ONLY art style, palette, lighting & character identity from reference; draw a NEW camera shot and action.",
        ) {
            s = replaced;
        }

        s = s.replace(
            "dynamic manga/webtoon 2-panel split suited to the scene tension (e.g., diagonal slash divider, asymmetric 35/65 framing, slanted vertical split, or large background panel with an overlapping inset close-up frame — avoid repetitive plain 50/50 horizontal boxes)",
            "dynamic asymmetric 2-panel webtoon split (avoid plain 50/50 boxes)",
        );

        let lines: Vec<String> = s
            .split('\n')
            .map(|line| {
                if line.starts_with("Speech bubbles, thought bubbles, narration boxes, and SFX MAY freely overlap") {
                    "Bubbles/SFX may overlap panel borders naturally (never cover character faces).".to_string()
                } else if line.starts_with("STRICT SPEAKER-TAIL ATTRIBUTION:") {
                    "STRICT SPEAKER-TAIL: Point every bubble tail/thought-dots strictly to its named speaker (per Character Identity above); never cross another character.".to_string()
                } else if line.starts_with("Arrange all bubbles cleanly in comic reading order") {
                    "Place bubbles in reading order (top-left -> bottom-right), no overlap, never cover faces.".to_string()
                } else {
                    line.to_string()
                }
            })
            .collect();
        out_sections.push(lines.join("\n"));
    }

    out_sections.join("\n\n")
}

fn section_priority(section: &str) -> u8 {
    if section.starts_with("[USER EDIT INSTRUCTION")
        || section.starts_with("[MANDATORY CONSISTENCY")
        || section.starts_with("[COMIC DIALOGUE")
        || section.starts_with("[STRICT ZERO-TEXT RULE")
        || section.starts_with("CUT 1 DIALOGUE")
        || section.starts_with("CUT 2 DIALOGUE")
        || section.starts_with("CUT 1:")
        || section.starts_with("CUT 2:")
    {
        2
    } else if section.starts_with("[DYNAMIC 2-PANEL")
        || section.starts_with("[THIS SLIDE'S UNIQUE SCENE")
        || section.starts_with("[EXISTING SLIDE SCENE")
        || section.starts_with("[TARGETED IMAGE EDIT")
    {
        1
    } else {
        0
    }
}

fn joined_sections_len(sections: &[String]) -> usize {
    let mut total = 0usize;
    let mut non_empty = 0usize;
    for s in sections {
        if !s.is_empty() {
            total += s.len();
            non_empty += 1;
        }
    }
    total + non_empty.saturating_sub(1) * 2
}

fn trim_sections_by_priority(
    sections: &mut [String],
    priorities: &[u8],
    target_prio: u8,
    max_bytes: usize,
) {
    for _ in 0..2 {
        let cur_len = joined_sections_len(sections);
        if cur_len <= max_bytes {
            break;
        }
        let excess = cur_len - max_bytes;
        let indices: Vec<usize> = sections
            .iter()
            .enumerate()
            .filter(|(i, s)| priorities[*i] == target_prio && !s.is_empty())
            .map(|(i, _)| i)
            .collect();
        if indices.is_empty() {
            break;
        }
        let total_prio_bytes: usize = indices.iter().map(|&i| sections[i].len()).sum();
        if total_prio_bytes <= excess {
            for i in indices {
                sections[i].clear();
            }
            continue;
        }
        for i in indices {
            let slen = sections[i].len();
            let reduce = (slen * excess).div_ceil(total_prio_bytes);
            let target_len = slen.saturating_sub(reduce);
            if target_len < 16 {
                sections[i].clear();
            } else {
                sections[i] = truncate_utf8_bytes(&sections[i], target_len)
                    .trim_end()
                    .to_string();
            }
        }
    }
}

pub fn compact_kie_prompt(prompt: &str, max_bytes: usize) -> String {
    if prompt.len() <= max_bytes {
        return prompt.to_string();
    }

    let stage1 = compact_stage1_bubble_dedup(prompt);
    if stage1.len() <= max_bytes {
        return stage1;
    }

    let stage2 = compact_stage2_boilerplate(&stage1);
    if stage2.len() <= max_bytes {
        return stage2;
    }

    let mut sections: Vec<String> = stage2.split("\n\n").map(str::to_string).collect();
    let priorities: Vec<u8> = sections.iter().map(|s| section_priority(s)).collect();

    trim_sections_by_priority(&mut sections, &priorities, 0, max_bytes);
    if joined_sections_len(&sections) > max_bytes {
        trim_sections_by_priority(&mut sections, &priorities, 1, max_bytes);
    }

    let joined = sections
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    if joined.len() > max_bytes {
        truncate_utf8_bytes(&joined, max_bytes).trim_end().to_string()
    } else {
        joined
    }
}

pub fn is_kie_text_length_limit_error(code: i64, msg: &str) -> bool {
    if code != 422 {
        return false;
    }
    let lower = msg.to_ascii_lowercase();
    lower.contains("text length")
        || lower.contains("maximum limit")
        || lower.contains("max length")
        || lower.contains("too long")
        || (lower.contains("exceed") && lower.contains("length"))
}

pub fn build_kie_create_task_payload(
    model: &str,
    prompt: &str,
    aspect_ratio: Option<&str>,
) -> Value {
    let trimmed_model = if model.trim().is_empty() {
        "z-image"
    } else {
        model.trim()
    };
    let ratio = aspect_ratio
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("4:3");
    let compacted = compact_kie_prompt(prompt, kie_prompt_max_bytes(trimmed_model));
    let prompt_val = compacted.as_str();

    let input = match trimmed_model {
        "z-image" => json!({
            "prompt": prompt_val,
            "aspect_ratio": ratio,
            "nsfw_checker": false
        }),
        "nano-banana-3" | "nano-banana-2" | "nano-banana-pro" => json!({
            "prompt": prompt_val,
            "aspect_ratio": ratio,
            "resolution": "1K"
        }),
        "flux-2/pro-text-to-image" => json!({
            "prompt": prompt_val,
            "aspect_ratio": ratio,
            "resolution": "1K",
            "nsfw_checker": false
        }),
        "gpt-image/1.5-text-to-image" => json!({
            "prompt": prompt_val,
            "aspect_ratio": map_gpt_image_aspect(ratio),
            "quality": "medium"
        }),
        "seedream/5-5-text-to-image" => json!({
            "prompt": prompt_val,
            "aspect_ratio": map_seedream55_aspect(ratio),
            "size": "1K",
            "nsfw_checker": false
        }),
        "seedream/5-pro-text-to-image" => json!({
            "prompt": prompt_val,
            "aspect_ratio": ratio,
            "quality": "basic",
            "nsfw_checker": false
        }),
        _ => json!({
            "prompt": prompt_val,
            "aspect_ratio": ratio
        }),
    };

    json!({
        "model": trimmed_model,
        "input": input
    })
}

pub fn parse_kie_record_info_urls(val: &Value) -> Result<Vec<String>, String> {
    let result_json = val
        .pointer("/data/resultJson")
        .or_else(|| val.get("resultJson"))
        .ok_or_else(|| "PARSE_ERROR|Kie.ai 응답에 resultJson이 없습니다.".to_string())?;

    let parsed_obj: Value = match result_json {
        Value::String(s) => serde_json::from_str(s).map_err(|e| {
            format!(
                "PARSE_ERROR|Kie.ai resultJson 문자열 파싱 실패.|{}: {}",
                e, s
            )
        })?,
        other => other.clone(),
    };

    let urls = parsed_obj
        .get("resultUrls")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if urls.is_empty() {
        return Err("PARSE_ERROR|Kie.ai 결과 URL(resultUrls)이 비어 있습니다.".to_string());
    }
    Ok(urls)
}

pub async fn fetch_kie_balance(api_key: &str) -> Result<BalanceResult, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Ok(BalanceResult {
            provider: "kie".to_string(),
            ok: false,
            amount: None,
            unit: "credits".to_string(),
            display: "API 키 미입력".to_string(),
            note: Some("Kie.ai API 키를 입력하면 잔여 크레딧을 확인할 수 있습니다.".to_string()),
        });
    }

    let client = build_http_client(15)?;
    let url = format!("{}/api/v1/chat/credit", KIE_BASE_URL);
    let resp = client
        .get(&url)
        .bearer_auth(key)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai 잔액 조회 연결 실패.|{}", e))?;

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 {
        return Ok(BalanceResult {
            provider: "kie".to_string(),
            ok: false,
            amount: None,
            unit: "credits".to_string(),
            display: "인증 실패 (API 키 확인)".to_string(),
            note: Some("유효하지 않은 Kie.ai API 키입니다.".to_string()),
        });
    }
    if !status.is_success() {
        return Ok(BalanceResult {
            provider: "kie".to_string(),
            ok: false,
            amount: None,
            unit: "credits".to_string(),
            display: format!("조회 실패 (HTTP {})", status.as_u16()),
            note: Some(text.chars().take(180).collect()),
        });
    }

    let json: Value = serde_json::from_str(&text)
        .map_err(|e| format!("PARSE_ERROR|Kie.ai 잔액 응답 파싱 실패.|{}", e))?;

    match parse_kie_balance_json(&json) {
        Ok((credits, usd)) => Ok(BalanceResult {
            provider: "kie".to_string(),
            ok: true,
            amount: Some(credits),
            unit: "credits".to_string(),
            display: format!("{:.1} credits (약 {})", credits, format_usd(usd)),
            note: Some("1 credit = $0.005 기준".to_string()),
        }),
        Err(err) => {
            let clean = err.split('|').nth(1).unwrap_or(&err).to_string();
            Ok(BalanceResult {
                provider: "kie".to_string(),
                ok: false,
                amount: None,
                unit: "credits".to_string(),
                display: clean,
                note: None,
            })
        }
    }
}

pub fn build_kie_img2img_task_payload(
    model: &str,
    prompt: &str,
    ref_urls: &[String],
    aspect_ratio: Option<&str>,
) -> (String, Value) {
    let trimmed = model.trim();
    let ratio = aspect_ratio
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("4:3");
    let img2img_model = match trimmed {
        "nano-banana-3" | "nano-banana-2" | "nano-banana-pro" => trimmed,
        "flux-2/pro-text-to-image" => "flux-2/pro-image-to-image",
        "gpt-image/1.5-text-to-image" => "gpt-image/1.5-image-to-image",
        "seedream/5-5-text-to-image" => "seedream/5-5-image-to-image",
        "seedream/5-pro-text-to-image" => "seedream/5-pro-image-to-image",
        _ => "google/nano-banana-edit",
    };
    let compacted = compact_kie_prompt(prompt, kie_prompt_max_bytes(img2img_model));
    let prompt_val = compacted.as_str();

    let input = match img2img_model {
        "nano-banana-3" | "nano-banana-2" | "nano-banana-pro" => json!({
            "prompt": prompt_val,
            "image_input": ref_urls,
            "aspect_ratio": ratio,
            "resolution": "1K"
        }),
        "flux-2/pro-image-to-image" => json!({
            "prompt": prompt_val,
            "input_urls": ref_urls,
            "aspect_ratio": ratio,
            "resolution": "1K",
            "nsfw_checker": false
        }),
        "gpt-image/1.5-image-to-image" => json!({
            "prompt": prompt_val,
            "input_urls": ref_urls,
            "aspect_ratio": map_gpt_image_aspect(ratio),
            "quality": "medium"
        }),
        "seedream/5-5-image-to-image" => json!({
            "prompt": prompt_val,
            "image_urls": ref_urls,
            "aspect_ratio": map_seedream55_aspect(ratio),
            "size": "1K",
            "nsfw_checker": false
        }),
        "seedream/5-pro-image-to-image" => json!({
            "prompt": prompt_val,
            "image_urls": ref_urls,
            "aspect_ratio": ratio,
            "quality": "basic",
            "nsfw_checker": false
        }),
        _ => json!({
            "prompt": prompt_val,
            "image_urls": ref_urls,
            "aspect_ratio": ratio,
            "output_format": "jpeg"
        }),
    };

    (
        img2img_model.to_string(),
        json!({
            "model": img2img_model,
            "input": input
        }),
    )
}

pub fn next_kie_ref_filename(ref_path: &Path) -> String {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = KIE_UPLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
    let raw_stem = ref_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let safe_stem: String = raw_stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    let stem = if safe_stem.is_empty() {
        "img".to_string()
    } else {
        safe_stem
    };
    format!("ref_{}_{}_{}.jpg", now_ms, seq, stem)
}

pub fn build_kie_upload_payload(data_url: &str, file_name: &str) -> Value {
    json!({
        "base64Data": data_url,
        "uploadPath": "blogposter/refs",
        "fileName": file_name
    })
}

pub(crate) async fn upload_kie_reference_image(
    client: &reqwest::Client,
    api_key: &str,
    ref_path: &Path,
) -> Result<String, String> {
    let jpeg_bytes = load_reference_jpeg_bytes(ref_path, 1280)?;
    let data_url = format!("data:image/jpeg;base64,{}", encode_base64(&jpeg_bytes));
    let upload_url = format!("{}/api/file-base64-upload", KIE_UPLOAD_BASE_URL);
    let file_name = next_kie_ref_filename(ref_path);
    let payload = build_kie_upload_payload(&data_url, &file_name);

    let resp = client
        .post(&upload_url)
        .bearer_auth(api_key)
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai 참고 이미지 업로드 실패.|{}", e))?;

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 {
        return Err("INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다. 설정에서 확인해 주세요.".to_string());
    }
    if !status.is_success() {
        return Err(format!(
            "IMAGE_GEN_ERROR|Kie.ai 참고 이미지 업로드 오류 (HTTP {}).|{}",
            status.as_u16(),
            body_text
        ));
    }

    let json: Value = serde_json::from_str(&body_text).map_err(|e| {
        format!(
            "PARSE_ERROR|Kie.ai 업로드 응답 JSON 파싱 실패.|{}: {}",
            e, body_text
        )
    })?;

    json.pointer("/data/downloadUrl")
        .and_then(Value::as_str)
        .or_else(|| json.pointer("/data/fileUrl").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "PARSE_ERROR|Kie.ai 업로드 응답에 downloadUrl이 없습니다.|{}",
                body_text
            )
        })
}

pub(crate) async fn upload_kie_reference_audio(
    client: &reqwest::Client,
    api_key: &str,
    audio_path: &Path,
) -> Result<String, String> {
    let mp3_bytes = std::fs::read(audio_path)
        .map_err(|e| format!("음성 파일을 읽지 못했습니다: {}", e))?;
    if mp3_bytes.is_empty() {
        return Err("음성 파일이 비어 있습니다.".to_string());
    }
    let data_url = format!("data:audio/mpeg;base64,{}", encode_base64(&mp3_bytes));
    let upload_url = format!("{}/api/file-base64-upload", KIE_UPLOAD_BASE_URL);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = KIE_UPLOAD_SEQ.fetch_add(1, Ordering::Relaxed);
    let raw_stem = audio_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let safe_stem: String = raw_stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    let stem = if safe_stem.is_empty() {
        "voice".to_string()
    } else {
        safe_stem
    };
    let file_name = format!("aud_{}_{}_{}.mp3", now_ms, seq, stem);
    let payload = build_kie_upload_payload(&data_url, &file_name);

    let resp = client
        .post(&upload_url)
        .bearer_auth(api_key)
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai 보정 음성 업로드 실패.|{}", e))?;

    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    if status.as_u16() == 401 {
        return Err("INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다. 설정에서 확인해 주세요.".to_string());
    }
    if !status.is_success() {
        return Err(format!(
            "VIDEO_GEN_ERROR|Kie.ai 보정 음성 업로드 오류 (HTTP {}).|{}",
            status.as_u16(),
            body_text
        ));
    }

    let json: Value = serde_json::from_str(&body_text).map_err(|e| {
        format!(
            "PARSE_ERROR|Kie.ai 음성 업로드 응답 JSON 파싱 실패.|{}: {}",
            e, body_text
        )
    })?;

    json.pointer("/data/downloadUrl")
        .and_then(Value::as_str)
        .or_else(|| json.pointer("/data/fileUrl").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "PARSE_ERROR|Kie.ai 음성 업로드 응답에 downloadUrl이 없습니다.|{}",
                body_text
            )
        })
}

async fn submit_and_poll_kie_task(
    client: &reqwest::Client,
    api_key: &str,
    payload: &Value,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    let create_url = format!("{}/api/v1/jobs/createTask", KIE_BASE_URL);
    let mut current_payload = payload.clone();
    let mut task_id_opt: Option<String> = None;

    for attempt in 0..3 {
        let resp = client
            .post(&create_url)
            .bearer_auth(api_key)
            .header("Content-Type", "application/json")
            .json(&current_payload)
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|Kie.ai 이미지 생성 요청 실패.|{}", e))?;

        let status = resp.status();
        let body_text = resp.text().await.unwrap_or_default();
        if status.as_u16() == 401 {
            return Err("INVALID_API_KEY|Kie.ai API 키가 올바르지 않습니다. 설정에서 확인해 주세요.".to_string());
        }
        if status.as_u16() == 402 {
            return Err("INSUFFICIENT_BALANCE|Kie.ai 크레딧이 부족합니다. 충전 후 다시 시도해 주세요.".to_string());
        }
        if status.as_u16() == 429 {
            return Err(format!("QUOTA_EXCEEDED|Kie.ai 요청 한도에 도달했습니다.|{}", body_text));
        }
        if status.as_u16() == 422 && is_kie_text_length_limit_error(422, &body_text) && attempt < 2 {
            if let Some(cur) = current_payload.pointer("/input/prompt").and_then(Value::as_str) {
                let next_budget = (cur.len() * 72 / 100).max(500);
                if next_budget < cur.len() {
                    let shrunk = compact_kie_prompt(cur, next_budget);
                    if let Some(input_obj) = current_payload.get_mut("input").and_then(Value::as_object_mut) {
                        input_obj.insert("prompt".to_string(), Value::String(shrunk));
                        continue;
                    }
                }
            }
        }
        if !status.is_success() {
            return Err(format!(
                "IMAGE_GEN_ERROR|Kie.ai 이미지 생성 요청이 거부되었습니다 (HTTP {}).|{}",
                status.as_u16(),
                body_text
            ));
        }

        let submit_json: Value = serde_json::from_str(&body_text).map_err(|e| {
            format!(
                "PARSE_ERROR|Kie.ai 응답 JSON을 해석하지 못했습니다.|{}: {}",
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
        if (is_kie_text_length_limit_error(code, msg)
            || is_kie_text_length_limit_error(code, &body_text))
            && attempt < 2
        {
            if let Some(cur) = current_payload.pointer("/input/prompt").and_then(Value::as_str) {
                let next_budget = (cur.len() * 72 / 100).max(500);
                if next_budget < cur.len() {
                    let shrunk = compact_kie_prompt(cur, next_budget);
                    if let Some(input_obj) = current_payload.get_mut("input").and_then(Value::as_object_mut) {
                        input_obj.insert("prompt".to_string(), Value::String(shrunk));
                        continue;
                    }
                }
            }
        }
        if code != 200 {
            return Err(format!(
                "IMAGE_GEN_ERROR|Kie.ai 작업 생성 실패 (code {}): {}|{}",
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
                    "PARSE_ERROR|Kie.ai 작업 ID(taskId)를 받지 못했습니다.|{}",
                    body_text
                )
            })?
            .to_string();
        task_id_opt = Some(task_id);
        break;
    }

    let task_id = task_id_opt.ok_or_else(|| {
        "IMAGE_GEN_ERROR|Kie.ai 작업 ID(taskId)를 받지 못했습니다.|retry exhausted".to_string()
    })?;

    let mut poll_url = url::Url::parse(&format!("{}/api/v1/jobs/recordInfo", KIE_BASE_URL))
        .map_err(|e| format!("IMAGE_GEN_ERROR|URL 생성 실패.|{}", e))?;
    poll_url.query_pairs_mut().append_pair("taskId", &task_id);

    for _ in 0..48 {
        tokio::time::sleep(Duration::from_millis(2500)).await;
        let poll_resp = client
            .get(poll_url.clone())
            .bearer_auth(api_key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("NETWORK_ERROR|Kie.ai 작업 상태 조회 실패.|{}", e))?;

        let p_status = poll_resp.status();
        let p_text = poll_resp.text().await.unwrap_or_default();
        if !p_status.is_success() {
            return Err(format!(
                "IMAGE_GEN_ERROR|Kie.ai 상태 조회 오류 (HTTP {}).|{}",
                p_status.as_u16(),
                p_text
            ));
        }

        let p_json: Value = serde_json::from_str(&p_text).map_err(|e| {
            format!(
                "PARSE_ERROR|Kie.ai 상태 JSON 파싱 실패.|{}: {}",
                e, p_text
            )
        })?;
        let state_str = p_json
            .pointer("/data/state")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();

        if state_str == "success" {
            let urls = parse_kie_record_info_urls(&p_json)?;
            return download_and_save_generated_image(client, &urls[0], dest).await;
        }
        if state_str == "fail" {
            let fail_msg = p_json
                .pointer("/data/failMsg")
                .and_then(Value::as_str)
                .unwrap_or("작업 실패");
            return Err(format!(
                "IMAGE_GEN_ERROR|Kie.ai 이미지 생성 실패: {}|{}",
                fail_msg, p_text
            ));
        }
    }

    Err("TIMEOUT|Kie.ai 이미지 생성 대기 시간이 초과되었습니다 (120초).".to_string())
}

async fn generate_kie_image(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    prompt: &str,
    aspect_ratio: Option<&str>,
    dest: &Path,
) -> Result<(u32, u32, String), String> {
    let payload = build_kie_create_task_payload(model, prompt, aspect_ratio);
    submit_and_poll_kie_task(client, api_key, &payload, dest).await
}

async fn generate_kie_img2img(
    client: &reqwest::Client,
    api_key: &str,
    model: &str,
    prompt: &str,
    ref_urls: &[String],
    aspect_ratio: Option<&str>,
    dest: &Path,
) -> Result<(String, u32, u32, String), String> {
    let (used_model, payload) = build_kie_img2img_task_payload(model, prompt, ref_urls, aspect_ratio);
    let (w, h, thumb) = submit_and_poll_kie_task(client, api_key, &payload, dest).await?;
    Ok((used_model, w, h, thumb))
}

// ---------- Antigravity CLI Image Generation ----------

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
}

fn extract_path_from_agy_stdout(stdout: &str) -> Option<PathBuf> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return None;
    }

    let find_json_obj = |s: &str| -> Option<Value> {
        let start = s.find('{')?;
        let end = s.rfind('}')?;
        if end < start {
            return None;
        }
        serde_json::from_str::<Value>(&s[start..=end]).ok()
    };

    if let Some(outer) = find_json_obj(trimmed) {
        if let Some(p) = outer.get("path").and_then(Value::as_str) {
            return Some(PathBuf::from(p.trim()));
        }
        if let Some(inner_str) = outer.get("response").and_then(Value::as_str) {
            if let Some(inner) = find_json_obj(inner_str) {
                if let Some(p) = inner.get("path").and_then(Value::as_str) {
                    return Some(PathBuf::from(p.trim()));
                }
            }
        }
    }
    None
}

pub fn discover_agy_generated_image(work_dir: &Path, stdout: &str) -> Option<PathBuf> {
    for name in ["output.png", "output.jpg", "output.jpeg", "output.webp"] {
        let candidate = work_dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(from_json) = extract_path_from_agy_stdout(stdout) {
        let resolved = if from_json.is_absolute() {
            from_json
        } else {
            work_dir.join(from_json)
        };
        if resolved.is_file() && is_image_ext(&resolved) {
            return Some(resolved);
        }
    }

    let mut newest: Option<(SystemTime, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(work_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_ref_file = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| name.starts_with("reference"));
            if p.is_file() && !is_ref_file && is_image_ext(&p) {
                let mtime = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                if newest.as_ref().is_none_or(|(t, _)| mtime > *t) {
                    newest = Some((mtime, p));
                }
            }
        }
    }
    newest.map(|(_, p)| p)
}

pub fn build_antigravity_image_prompt(
    prompt: &str,
    copied_refs: &[PathBuf],
    aspect_hint: &str,
    output_target: &Path,
    work_dir: &Path,
) -> String {
    if !copied_refs.is_empty() {
        let ref_lines: String = copied_refs
            .iter()
            .enumerate()
            .map(|(i, p)| format!("- Reference #{}: `{}`", i + 1, p.display()))
            .collect::<Vec<_>>()
            .join("\n");
        let ref_rule = if prompt.contains("[TARGETED IMAGE EDIT") {
            "IMPORTANT: Reference #1 is the EXACT source image to edit in-place. Strictly preserve Reference #1's art style, line weight, color palette, lighting, camera angle/framing, background environment, props, and EVERY character's face, hair, clothing/outfit, proportions, and pose EXCEPT for the specific localized edit requested below. If Reference #2+ are attached, use them ONLY as secondary series consistency guardrails — NEVER copy their background, pose, or layout into Reference #1."
        } else if prompt.contains("SAME-SCENE CONTINUITY LOCK") {
            "IMPORTANT: Reference #1 is the immediately preceding shot of the exact same continuous scene. Strictly keep its background room/set, props, lighting, character faces/hair/outfits, and baseline posture, changing ONLY camera angle/framing and subtle expression/gesture as requested below."
        } else {
            "IMPORTANT: Use the reference image(s) ONLY to preserve exact art style, color palette, lighting, and character/product identity. Do NOT clone the reference image's pose, framing, or cover/thumbnail composition — render the NEW camera shot and action described below."
        };
        format!(
            "Use your image generation/editing tool directly with these reference image file path(s):\n{}\n\n\
             {}\n\
             {}\n\n\
             Instruction:\n{}\n\n\
             Do not spend unnecessary turns reading files if your image tool accepts reference paths directly. Save or copy the resulting image file to `{}` (or inside `{}`) and reply ONLY with a single JSON object: {{\"path\": \"{}\"}}.",
            ref_lines,
            ref_rule,
            aspect_hint,
            prompt,
            output_target.display(),
            work_dir.display(),
            output_target.display()
        )
    } else {
        format!(
            "Use your image generation tool to create 1 high-quality illustration or editorial photo matching this description:\n{}\n\n\
             {}\n\n\
             Save or copy the resulting image file to `{}` (or inside `{}`) and reply ONLY with a single JSON object: {{\"path\": \"{}\"}}.",
            aspect_hint,
            prompt,
            output_target.display(),
            work_dir.display(),
            output_target.display()
        )
    }
}

async fn generate_antigravity_image(
    agy_path: &str,
    prompt: &str,
    ref_image_paths: &[PathBuf],
    aspect_ratio: Option<&str>,
    target_dims: Option<(u32, u32)>,
    dest: &Path,
    job_tag: &str,
) -> Result<(u32, u32, String), String> {
    let work_dir = env_check::generated_images_dir().join(format!("agy_job_{}", job_tag));
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("IMAGE_GEN_ERROR|임시 이미지 작업 폴더 생성 실패.|{}", e))?;

    let output_target = work_dir.join("output.png");
    let mut copied_refs: Vec<PathBuf> = Vec::new();
    for (idx, src) in ref_image_paths.iter().take(3).enumerate() {
        if src.is_file() {
            let jpeg_bytes = load_reference_jpeg_bytes(src, 1280)?;
            let ref_copy = work_dir.join(format!("reference_{}.jpg", idx + 1));
            std::fs::write(&ref_copy, jpeg_bytes)
                .map_err(|e| format!("IMAGE_GEN_ERROR|참고 이미지 복사 실패.|{}", e))?;
            copied_refs.push(ref_copy);
        }
    }

    let aspect_hint = match (aspect_ratio.map(str::trim).filter(|s| !s.is_empty()), target_dims) {
        (Some(ar), Some((w, h))) => format!("Target aspect ratio: {} ({}x{} framing).", ar, w, h),
        (Some(ar), None) => format!("Target aspect ratio: {}.", ar),
        (None, Some((w, h))) => format!("Target framing: {}x{}.", w, h),
        (None, None) => String::new(),
    };

    let agent_prompt = build_antigravity_image_prompt(
        prompt,
        &copied_refs,
        &aspect_hint,
        &output_target,
        &work_dir,
    );

    let mut cmd = build_agy_tokio_command(agy_path);
    cmd.args([
        "-p",
        &agent_prompt,
        "--mode",
        "auto",
        "--dangerously-skip-permissions",
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout",
        "240s",
    ])
    .current_dir(&work_dir)
    .env("CI", "true")
    .env("NO_BROWSER", "true")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);

    let run_res = async {
        let child = cmd
            .spawn()
            .map_err(|e| format!("AI_ERROR|Antigravity CLI (agy) 실행 실패.|{}", e))?;
        let output = tokio::time::timeout(Duration::from_secs(250), child.wait_with_output())
            .await
            .map_err(|_| {
                "TIMEOUT|Antigravity CLI 이미지 생성 시간이 초과되었습니다 (250초).".to_string()
            })?
            .map_err(|e| format!("AI_ERROR|Antigravity CLI 이미지 생성 오류.|{}", e))?;

        let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

        if !output.status.success() {
            return Err(classify_cli_failure(
                output.status.code(),
                &stdout,
                &stderr,
            ));
        }

        let found_path = discover_agy_generated_image(&work_dir, &stdout).ok_or_else(|| {
            let snippet: String = stdout.chars().take(240).collect();
            format!(
                "IMAGE_GEN_ERROR|Antigravity CLI가 이미지 파일을 생성하지 못했습니다. deAPI 또는 Kie.ai API 키를 등록하면 더 안정적으로 이미지를 생성할 수 있습니다.|{}",
                snippet
            )
        })?;

        let decoded = image::open(&found_path).map_err(|e| {
            format!(
                "IMAGE_GEN_ERROR|Antigravity 생성 이미지를 열지 못했습니다.|{}",
                e
            )
        })?;
        save_normalized_image(decoded, dest)
    }
    .await;

    let _ = std::fs::remove_dir_all(&work_dir);
    run_res
}

// ---------- Batch Orchestration ----------

pub fn max_concurrency_for_provider(provider: &str) -> usize {
    match provider.trim().to_ascii_lowercase().as_str() {
        "deapi" | "kie" => 4,
        "antigravity" => 3,
        _ => 2,
    }
}

pub async fn generate_images_batch(
    provider: &str,
    model: Option<&str>,
    prompts: &[ImagePromptInput],
    settings: &ImageSettings,
    agy_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<Vec<GeneratedImageResult>, String> {
    generate_images_batch_into(
        &env_check::generated_images_dir(),
        "gen",
        provider,
        model,
        prompts,
        settings,
        agy_path,
        on_progress,
    )
    .await
}

pub async fn generate_images_batch_into(
    save_dir: &Path,
    file_prefix: &str,
    provider: &str,
    model: Option<&str>,
    prompts: &[ImagePromptInput],
    settings: &ImageSettings,
    agy_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<Vec<GeneratedImageResult>, String> {
    generate_images_batch_with_callback(
        save_dir,
        file_prefix,
        provider,
        model,
        prompts,
        settings,
        agy_path,
        on_progress,
        &|_| {},
    )
    .await
}

pub async fn generate_images_batch_with_callback(
    save_dir: &Path,
    file_prefix: &str,
    provider: &str,
    model: Option<&str>,
    prompts: &[ImagePromptInput],
    settings: &ImageSettings,
    agy_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
    on_item_done: &(dyn Fn(&GeneratedImageResult) + Send + Sync),
) -> Result<Vec<GeneratedImageResult>, String> {
    if prompts.is_empty() {
        return Err("INVALID_INPUT|생성할 이미지 프롬프트가 비어 있습니다.".to_string());
    }

    let prov = provider.trim().to_ascii_lowercase();
    let deapi_all_models: Vec<ImageModelInfo> = if prov == "deapi" {
        fetch_deapi_all_models(Some(&settings.deapi_api_key))
            .await
            .into_iter()
            .map(|(m, _)| m)
            .collect()
    } else {
        Vec::new()
    };
    let deapi_models = &deapi_all_models;

    let selected_model = match prov.as_str() {
        "deapi" => {
            if settings.deapi_api_key.trim().is_empty() {
                return Err(
                    "INVALID_API_KEY|deAPI 키가 설정되어 있지 않습니다. 설정에서 API 키를 입력해 주세요."
                        .to_string(),
                );
            }
            model
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .or_else(|| settings.deapi_model.clone())
                .unwrap_or_else(|| {
                    deapi_models
                        .first()
                        .map(|m| m.id.clone())
                        .unwrap_or_else(|| "Flux1schnell".to_string())
                })
        }
        "kie" => {
            if settings.kie_api_key.trim().is_empty() {
                return Err(
                    "INVALID_API_KEY|Kie.ai API 키가 설정되어 있지 않습니다. 설정에서 API 키를 입력해 주세요."
                        .to_string(),
                );
            }
            model
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .map(str::to_string)
                .or_else(|| settings.kie_model.clone())
                .unwrap_or_else(|| "z-image".to_string())
        }
        "antigravity" => {
            if agy_path.is_none() {
                return Err(
                    "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string(),
                );
            }
            "antigravity-cli".to_string()
        }
        other => {
            return Err(format!(
                "INVALID_INPUT|지원하지 않는 AI 이미지 플랫폼입니다: {}",
                other
            ));
        }
    };

    let client = build_http_client(45)?;
    std::fs::create_dir_all(save_dir)
        .map_err(|e| format!("이미지 저장 폴더 생성 실패: {}", e))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let safe_prefix = if file_prefix.trim().is_empty() {
        "gen"
    } else {
        file_prefix.trim()
    };

    struct JobItem<'a> {
        spec: &'a ImagePromptInput,
        prompt_text: &'a str,
        ref_paths: Vec<PathBuf>,
    }

    let mut jobs: Vec<JobItem<'_>> = Vec::with_capacity(prompts.len());
    for spec in prompts {
        let prompt_text = spec.prompt.trim();
        if prompt_text.is_empty() {
            continue;
        }
        let mut all_ref_paths: Vec<PathBuf> = Vec::new();
        if let Some(p) = spec
            .ref_image_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && Path::new(p).is_file())
        {
            all_ref_paths.push(PathBuf::from(p));
        }
        for extra in &spec.extra_ref_paths {
            let trimmed = extra.trim();
            if !trimmed.is_empty() && Path::new(trimmed).is_file() {
                let pb = PathBuf::from(trimmed);
                if !all_ref_paths.contains(&pb) {
                    all_ref_paths.push(pb);
                }
            }
        }
        jobs.push(JobItem {
            spec,
            prompt_text,
            ref_paths: all_ref_paths,
        });
    }

    if jobs.is_empty() {
        return Err("INVALID_INPUT|생성할 유효한 이미지 프롬프트가 없습니다.".to_string());
    }

    let total = jobs.len();
    let max_conc = max_concurrency_for_provider(&prov);
    let sem = Semaphore::new(max_conc);
    let completed = AtomicUsize::new(0);

    // Pre-upload unique Kie.ai reference files once in parallel so concurrent jobs reuse cached URLs.
    let mut kie_uploaded_refs: HashMap<String, String> = HashMap::new();
    if prov == "kie" {
        let mut unique_refs: Vec<PathBuf> = Vec::new();
        let mut seen = HashSet::new();
        for job in &jobs {
            for p in &job.ref_paths {
                let ks = p.to_string_lossy().to_string();
                if seen.insert(ks) {
                    unique_refs.push(p.clone());
                }
            }
        }
        if !unique_refs.is_empty() {
            on_progress(&format!(
                "[kie] 참고 이미지 {}장 업로드 중...",
                unique_refs.len()
            ));
            let upload_tasks = unique_refs.into_iter().map(|ref_p| {
                let sem_ref = &sem;
                let client_ref = &client;
                let key = settings.kie_api_key.trim();
                async move {
                    let _permit = sem_ref
                        .acquire()
                        .await
                        .map_err(|_| "세마포어 오류".to_string())?;
                    let ks = ref_p.to_string_lossy().to_string();
                    let url = upload_kie_reference_image(client_ref, key, &ref_p).await?;
                    Ok::<(String, String), String>((ks, url))
                }
            });
            for res in join_all(upload_tasks).await {
                let (k, u) = res?;
                kie_uploaded_refs.insert(k, u);
            }
        }
    }

    on_progress(&format!(
        "[{}] {}장 병렬 이미지 생성 시작 (동시 최대 {}개)...",
        prov,
        total,
        max_conc.min(total)
    ));

    let tasks = jobs.into_iter().enumerate().map(|(pos, job)| {
        let sem_ref = &sem;
        let client_ref = &client;
        let completed_ref = &completed;
        let kie_refs = &kie_uploaded_refs;
        let prov_ref = prov.as_str();
        let model_ref = selected_model.as_str();

        async move {
            let _permit = sem_ref
                .acquire()
                .await
                .map_err(|_| "세마포어 오류".to_string())?;

            let spec = job.spec;
            let gen_mode = if !job.ref_paths.is_empty() {
                "img2img"
            } else {
                "txt2img"
            };
            let dest = save_dir.join(format!(
                "{}_{}_{}_{}.jpg",
                safe_prefix, prov_ref, stamp, spec.index
            ));

            on_progress(&format!(
                "[{} · {}] #{}번 생성 요청 중...",
                prov_ref,
                gen_mode,
                spec.index + 1
            ));

            let (used_model, width, height, thumb_data_url) = match prov_ref {
                "deapi" => {
                    if let Some(ref_p) = job.ref_paths.first() {
                        let (i2i_model, i2i_steps, i2i_guidance) =
                            pick_deapi_img2img_model(model_ref, deapi_models);
                        let (w, h, thumb) = generate_deapi_img2img(
                            client_ref,
                            settings.deapi_api_key.trim(),
                            &i2i_model,
                            job.prompt_text,
                            ref_p,
                            i2i_steps,
                            i2i_guidance,
                            &dest,
                        )
                        .await?;
                        (i2i_model, w, h, thumb)
                    } else {
                        let model_meta = deapi_models.iter().find(|m| m.id == model_ref);
                        let fb_w = model_meta.map(|m| m.default_width).unwrap_or(1024);
                        let fb_h = model_meta.map(|m| m.default_height).unwrap_or(768);
                        let (w, h) = resolve_aspect_dimensions(
                            spec.aspect_ratio.as_deref(),
                            spec.width,
                            spec.height,
                            fb_w,
                            fb_h,
                        );
                        let steps = model_meta.map(|m| m.default_steps).unwrap_or(4);
                        let guidance = model_meta.and_then(|m| m.default_guidance);
                        let (rw, rh, thumb) = generate_deapi_image(
                            client_ref,
                            settings.deapi_api_key.trim(),
                            model_ref,
                            job.prompt_text,
                            w,
                            h,
                            steps,
                            guidance,
                            &dest,
                        )
                        .await?;
                        (model_ref.to_string(), rw, rh, thumb)
                    }
                }
                "kie" => {
                    if !job.ref_paths.is_empty() {
                        let ref_urls: Vec<String> = job
                            .ref_paths
                            .iter()
                            .filter_map(|p| kie_refs.get(p.to_string_lossy().as_ref()).cloned())
                            .collect();
                        generate_kie_img2img(
                            client_ref,
                            settings.kie_api_key.trim(),
                            model_ref,
                            job.prompt_text,
                            &ref_urls,
                            spec.aspect_ratio.as_deref(),
                            &dest,
                        )
                        .await?
                    } else {
                        let (w, h, thumb) = generate_kie_image(
                            client_ref,
                            settings.kie_api_key.trim(),
                            model_ref,
                            job.prompt_text,
                            spec.aspect_ratio.as_deref(),
                            &dest,
                        )
                        .await?;
                        (model_ref.to_string(), w, h, thumb)
                    }
                }
                "antigravity" => {
                    let agy = agy_path.ok_or_else(|| {
                        "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string()
                    })?;
                    let tag = format!("{}_{}_{}", stamp, pos, spec.index);
                    let target_dims = if spec.aspect_ratio.is_some() || spec.width.is_some() {
                        Some(resolve_aspect_dimensions(
                            spec.aspect_ratio.as_deref(),
                            spec.width,
                            spec.height,
                            1024,
                            768,
                        ))
                    } else {
                        None
                    };
                    let (w, h, thumb) = generate_antigravity_image(
                        agy,
                        job.prompt_text,
                        &job.ref_paths,
                        spec.aspect_ratio.as_deref(),
                        target_dims,
                        &dest,
                        &tag,
                    )
                    .await?;
                    (model_ref.to_string(), w, h, thumb)
                }
                _ => unreachable!(),
            };

            let title = if !spec.caption.trim().is_empty() {
                spec.caption.trim().to_string()
            } else {
                format!("AI 이미지 {}", spec.index + 1)
            };

            let item = GeneratedImageResult {
                index: spec.index,
                path: dest.to_string_lossy().to_string(),
                title,
                prompt: job.prompt_text.to_string(),
                provider: prov_ref.to_string(),
                model: used_model,
                width,
                height,
                thumb_data_url,
                mode: gen_mode.to_string(),
            };

            let done_now = completed_ref.fetch_add(1, Ordering::SeqCst) + 1;
            on_progress(&format!(
                "[{}] 이미지 생성 완료 ({}/{})",
                prov_ref, done_now, total
            ));
            on_item_done(&item);

            Ok::<GeneratedImageResult, String>(item)
        }
    });

    let outcomes = join_all(tasks).await;
    let mut results = Vec::with_capacity(outcomes.len());
    let mut first_err: Option<String> = None;
    for res in outcomes {
        match res {
            Ok(item) => results.push(item),
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }

    if let Some(err) = first_err {
        return Err(err);
    }
    if results.is_empty() {
        return Err("IMAGE_GEN_ERROR|생성된 이미지가 없습니다.".to_string());
    }

    results.sort_by_key(|r| r.index);
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn image_settings_round_trip_and_trims_keys() {
        let dir = std::env::temp_dir().join(format!(
            "bp_img_settings_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = dir.join("image_settings.json");

        assert_eq!(load_image_settings_from(&file).unwrap(), ImageSettings::default());

        let saved = save_image_settings_to(
            &file,
            &ImageSettings {
                deapi_api_key: "  deapi_secret_123  ".to_string(),
                kie_api_key: "  kie_secret_456 ".to_string(),
                provider: Some(" deapi ".to_string()),
                deapi_model: Some(" Flux1schnell ".to_string()),
                kie_model: Some("   ".to_string()),
            },
        )
        .unwrap();

        assert_eq!(saved.deapi_api_key, "deapi_secret_123");
        assert_eq!(saved.kie_api_key, "kie_secret_456");
        assert_eq!(saved.provider.as_deref(), Some("deapi"));
        assert_eq!(saved.deapi_model.as_deref(), Some("Flux1schnell"));
        assert_eq!(saved.kie_model, None);

        let loaded = load_image_settings_from(&file).unwrap();
        assert_eq!(loaded, saved);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_deapi_models_filters_txt2img_and_normalizes_defaults() {
        let json = json!({
            "data": [
                {
                    "name": "FLUX.1 Schnell",
                    "slug": "Flux1schnell",
                    "inference_types": ["txt2img"],
                    "info": {
                        "limits": {
                            "width": { "min": 256, "max": 2048 },
                            "height": { "min": 256, "max": 2048 },
                            "steps": { "min": 1, "max": 8 }
                        },
                        "features": { "supports_guidance": false },
                        "defaults": { "width": 512, "height": 512, "steps": 4 }
                    }
                },
                {
                    "name": "Video Model",
                    "slug": "WanVideo",
                    "inference_types": ["img2video"],
                    "info": {}
                }
            ]
        });

        let models = parse_deapi_models_json(&json);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "Flux1schnell");
        assert_eq!(models[0].default_width, 1024);
        assert_eq!(models[0].default_height, 768);
        assert_eq!(models[0].default_steps, 4);
        assert_eq!(models[0].default_guidance, None);
    }

    #[test]
    fn parse_deapi_balance_and_price_handle_nested_and_numeric_strings() {
        let bal_v1 = json!({ "data": { "balance": "12.50" } });
        assert_eq!(
            parse_deapi_balance_json(&bal_v1),
            Some((12.5, "USD".to_string()))
        );

        let bal_v2 = json!({ "balance": 8.75, "currency": "USD" });
        assert_eq!(
            parse_deapi_balance_json(&bal_v2),
            Some((8.75, "USD".to_string()))
        );

        let price = json!({ "data": { "price": 0.00136 } });
        assert!((parse_deapi_price_json(&price).unwrap() - 0.00136).abs() < 1e-9);
    }

    #[test]
    fn parse_kie_balance_and_record_info_handle_stringified_result_json() {
        let ok_bal = json!({ "code": 200, "msg": "success", "data": 100.5 });
        let (credits, usd) = parse_kie_balance_json(&ok_bal).unwrap();
        assert!((credits - 100.5).abs() < 1e-9);
        assert!((usd - 0.5025).abs() < 1e-9);

        let bad_bal = json!({ "code": 401, "msg": "invalid api key" });
        assert!(parse_kie_balance_json(&bad_bal)
            .unwrap_err()
            .starts_with("INVALID_API_KEY|"));

        let record = json!({
            "code": 200,
            "data": {
                "state": "success",
                "resultJson": "{\"resultUrls\":[\"https://cdn.example.com/out.png\"]}"
            }
        });
        let urls = parse_kie_record_info_urls(&record).unwrap();
        assert_eq!(urls, vec!["https://cdn.example.com/out.png"]);
    }

    #[test]
    fn build_kie_payload_uses_model_specific_schema() {
        let p1 = build_kie_create_task_payload("nano-banana-2", "cozy cafe", Some("4:5"));
        assert_eq!(p1["model"], "nano-banana-2");
        assert_eq!(p1["input"]["resolution"], "1K");
        assert_eq!(p1["input"]["aspect_ratio"], "4:5");

        let p2 = build_kie_create_task_payload("gpt-image/1.5-text-to-image", "cozy cafe", Some("4:5"));
        assert_eq!(p2["input"]["quality"], "medium");
        assert_eq!(p2["input"]["aspect_ratio"], "2:3");

        let p3 = build_kie_create_task_payload("z-image", "cozy cafe", None);
        assert_eq!(p3["input"]["prompt"], "cozy cafe");
        assert_eq!(p3["input"]["aspect_ratio"], "4:3");
        assert!(p3["input"].get("resolution").is_none());
    }

    #[test]
    fn discover_agy_generated_image_finds_output_or_json_path() {
        let dir = std::env::temp_dir().join(format!(
            "bp_agy_img_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let custom = dir.join("custom.png");
        let img = DynamicImage::new_rgb8(64, 64);
        img.save(&custom).unwrap();

        let stdout = format!(
            r#"{{"status":"SUCCESS","response":"{{\"path\":\"{}\"}}"}}"#,
            custom.to_string_lossy().replace('\\', "\\\\")
        );
        let found = discover_agy_generated_image(&dir, &stdout).unwrap();
        assert_eq!(found, custom);

        let output_png = dir.join("output.png");
        img.save(&output_png).unwrap();
        let found_default = discover_agy_generated_image(&dir, "").unwrap();
        assert_eq!(found_default, output_png);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_multipart_form_body_formats_fields_and_binary_file() {
        let body = build_multipart_form_body(
            "TESTBOUNDARY",
            &[("model", "Flux_2_Klein_4B_BF16"), ("prompt", "sunny cafe")],
            "image",
            "ref.jpg",
            "image/jpeg",
            &[0xFF, 0xD8, 0xFF],
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--TESTBOUNDARY\r\n"));
        assert!(text.contains("name=\"model\"\r\n\r\nFlux_2_Klein_4B_BF16\r\n"));
        assert!(text.contains("name=\"image\"; filename=\"ref.jpg\"\r\nContent-Type: image/jpeg\r\n"));
        assert!(text.ends_with("--TESTBOUNDARY--\r\n"));
    }

    #[test]
    fn build_kie_img2img_payload_maps_models_and_url_fields() {
        let single_ref = vec!["https://ex.com/a.jpg".to_string()];
        let multi_ref = vec![
            "https://ex.com/anchor.jpg".to_string(),
            "https://ex.com/prev.jpg".to_string(),
        ];

        let (m1, p1) = build_kie_img2img_task_payload(
            "nano-banana-2",
            "place on marble",
            &multi_ref,
            Some("4:5"),
        );
        assert_eq!(m1, "nano-banana-2");
        assert_eq!(p1["input"]["image_input"][0], "https://ex.com/anchor.jpg");
        assert_eq!(p1["input"]["image_input"][1], "https://ex.com/prev.jpg");
        assert_eq!(p1["input"]["aspect_ratio"], "4:5");

        let (m2, p2) = build_kie_img2img_task_payload(
            "flux-2/pro-text-to-image",
            "place on marble",
            &single_ref,
            None,
        );
        assert_eq!(m2, "flux-2/pro-image-to-image");
        assert_eq!(p2["input"]["input_urls"][0], "https://ex.com/a.jpg");

        let (m3, p3) = build_kie_img2img_task_payload("z-image", "edit", &single_ref, Some("1:1"));
        assert_eq!(m3, "google/nano-banana-edit");
        assert_eq!(p3["input"]["image_urls"][0], "https://ex.com/a.jpg");
        assert_eq!(p3["input"]["aspect_ratio"], "1:1");
    }

    #[test]
    fn resolve_aspect_dimensions_handles_standard_and_custom_ratios() {
        assert_eq!(
            resolve_aspect_dimensions(Some("4:5"), None, None, 1024, 768),
            (832, 1040)
        );
        assert_eq!(
            resolve_aspect_dimensions(Some("1:1"), None, None, 1024, 768),
            (1024, 1024)
        );
        assert_eq!(
            resolve_aspect_dimensions(None, Some(1080), Some(1350), 1024, 768),
            (832, 1040)
        );
        assert_eq!(
            resolve_aspect_dimensions(None, None, None, 1024, 768),
            (1024, 768)
        );
    }

    #[test]
    fn max_concurrency_limits_providers_safely() {
        assert_eq!(max_concurrency_for_provider("deapi"), 4);
        assert_eq!(max_concurrency_for_provider("kie"), 4);
        assert_eq!(max_concurrency_for_provider("antigravity"), 3);
        assert_eq!(max_concurrency_for_provider("unknown"), 2);
    }

    #[test]
    fn pick_deapi_img2img_model_prefers_selected_or_falls_back() {
        let models = default_deapi_models();
        let (chosen_same, _, _) = pick_deapi_img2img_model("Flux_2_Klein_4B_BF16", &models);
        assert_eq!(chosen_same, "Flux_2_Klein_4B_BF16");

        let (chosen_fallback, _, _) = pick_deapi_img2img_model("Flux1schnell", &models);
        assert_eq!(chosen_fallback, "Flux_2_Klein_4B_BF16");
    }

    #[test]
    fn nano_banana_3_model_pricing_and_payloads() {
        let models = kie_models();
        let nb3 = models.iter().find(|m| m.id == "nano-banana-3").expect("nano-banana-3 missing");
        assert_eq!(nb3.approx_credits, Some(4.0));
        assert_eq!(nb3.approx_price_usd, Some(0.02));
        assert!(nb3.supports_img2img);

        let price = kie_model_price("nano-banana-3");
        assert_eq!(price.model, "nano-banana-3");
        assert_eq!(price.unit_credits, Some(4.0));
        assert_eq!(price.unit_price_usd, Some(0.02));

        let create_payload = build_kie_create_task_payload("nano-banana-3", "cozy cafe", Some("4:5"));
        assert_eq!(create_payload["model"], "nano-banana-3");
        assert_eq!(create_payload["input"]["resolution"], "1K");
        assert_eq!(create_payload["input"]["aspect_ratio"], "4:5");

        let refs = vec!["https://ex.com/a.jpg".to_string(), "https://ex.com/b.jpg".to_string()];
        let (img_model, img_payload) =
            build_kie_img2img_task_payload("nano-banana-3", "edit smile", &refs, Some("4:5"));
        assert_eq!(img_model, "nano-banana-3");
        assert_eq!(img_payload["model"], "nano-banana-3");
        assert_eq!(img_payload["input"]["image_input"][0], "https://ex.com/a.jpg");
        assert_eq!(img_payload["input"]["image_input"][1], "https://ex.com/b.jpg");
        assert_eq!(img_payload["input"]["resolution"], "1K");
        assert_eq!(img_payload["input"]["aspect_ratio"], "4:5");
    }

    #[test]
    fn build_antigravity_image_prompt_branches_on_edit_and_same_scene() {
        let refs = vec![PathBuf::from("/tmp/ref1.jpg"), PathBuf::from("/tmp/ref2.jpg")];
        let out = PathBuf::from("/tmp/out.png");
        let dir = PathBuf::from("/tmp");

        let edit_p = build_antigravity_image_prompt(
            "[TARGETED IMAGE EDIT ON SLIDE 2 OF 4]\nchange expression",
            &refs,
            "Target aspect ratio: 4:5.",
            &out,
            &dir,
        );
        assert!(edit_p.contains("EXACT source image to edit in-place"));
        assert!(!edit_p.contains("Do NOT clone the reference image's pose"));

        let same_p = build_antigravity_image_prompt(
            "SAME-SCENE CONTINUITY LOCK (SLIDE 2 OF 4)",
            &refs,
            "Target aspect ratio: 4:5.",
            &out,
            &dir,
        );
        assert!(same_p.contains("immediately preceding shot of the exact same continuous scene"));
        assert!(!same_p.contains("Do NOT clone the reference image's pose"));

        let new_p = build_antigravity_image_prompt(
            "CRITICAL ANTI-CLONE RULE",
            &refs,
            "Target aspect ratio: 4:5.",
            &out,
            &dir,
        );
        assert!(new_p.contains("Do NOT clone the reference image's pose"));
    }

    #[test]
    fn kie_ref_upload_filenames_are_unique_per_call() {
        let p = Path::new("/tmp/slide_kie_17971378_6.jpg");
        let n1 = next_kie_ref_filename(p);
        let n2 = next_kie_ref_filename(p);
        assert_ne!(n1, n2);
        assert_ne!(n1, "ref.jpg");
        assert!(n1.ends_with(".jpg"));
        assert!(n2.ends_with(".jpg"));
        assert!(n1.contains("slide_kie_17971378_6"));

        let payload = build_kie_upload_payload("data:image/jpeg;base64,abc", &n1);
        assert_eq!(payload["uploadPath"], "blogposter/refs");
        assert_eq!(payload["fileName"], n1);
    }

    #[test]
    fn seedream_55_and_nsfw_checker_disabled_by_default() {
        let models = kie_models();
        let sd55 = models
            .iter()
            .find(|m| m.id == "seedream/5-5-text-to-image")
            .expect("seedream/5-5-text-to-image missing");
        assert_eq!(sd55.approx_credits, Some(3.6));
        assert!((sd55.approx_price_usd.unwrap() - 0.018).abs() < 1e-9);
        assert!(sd55.supports_img2img);
        assert!(sd55.name.contains("(nsfw)"));
        assert!(sd55.price_display.contains("3.6 credits"));

        let nsfw_ids = [
            "z-image",
            "seedream/5-5-text-to-image",
            "flux-2/pro-text-to-image",
            "seedream/5-pro-text-to-image",
        ];
        for id in nsfw_ids {
            let info = models.iter().find(|m| m.id == id).unwrap();
            assert!(info.name.contains("(nsfw)"), "{} should be marked (nsfw)", id);
            let p = build_kie_create_task_payload(id, "test prompt", Some("4:5"));
            assert_eq!(p["input"]["nsfw_checker"], false, "{} txt2img nsfw_checker", id);
        }

        let refs = vec!["https://ex.com/a.jpg".to_string()];
        for id in [
            "seedream/5-5-text-to-image",
            "flux-2/pro-text-to-image",
            "seedream/5-pro-text-to-image",
        ] {
            let (_, p) = build_kie_img2img_task_payload(id, "edit prompt", &refs, Some("4:5"));
            assert_eq!(p["input"]["nsfw_checker"], false, "{} img2img nsfw_checker", id);
        }

        // Seedream 5.5 maps 4:5 -> 3:4 and uses 1K size
        let sd_txt = build_kie_create_task_payload("seedream/5-5-text-to-image", "p", Some("4:5"));
        assert_eq!(sd_txt["input"]["aspect_ratio"], "3:4");
        assert_eq!(sd_txt["input"]["size"], "1K");
        let (sd_i2i_model, sd_i2i) =
            build_kie_img2img_task_payload("seedream/5-5-text-to-image", "p", &refs, Some("4:5"));
        assert_eq!(sd_i2i_model, "seedream/5-5-image-to-image");
        assert_eq!(sd_i2i["input"]["aspect_ratio"], "3:4");
        assert_eq!(sd_i2i["input"]["size"], "1K");

        // Nano Banana 3 does not have nsfw_checker or (nsfw) label
        let nb3 = models.iter().find(|m| m.id == "nano-banana-3").unwrap();
        assert!(!nb3.name.contains("(nsfw)"));
        let nb3_txt = build_kie_create_task_payload("nano-banana-3", "p", Some("4:5"));
        assert!(nb3_txt["input"].get("nsfw_checker").is_none());
    }

    #[test]
    fn compact_kie_prompt_preserves_dialogue_and_respects_model_limits() {
        let short = "cozy Korean webtoon cafe scene";
        assert_eq!(compact_kie_prompt(short, 4_800), short);

        let long_prompt = format!(
            "[SERIES VISUAL BIBLE — KEEP CONSISTENT ACROSS ALL 10 SLIDES]\n\
             - Art Style: Clean modern Korean webtoon digital illustration, crisp dark-brown lineart, soft cel-shading\n\
             - Color Palette: Warm ivory (#F8F4EC), deep navy (#1E293B), soft coral-rose (#F472B6)\n\
             - Lighting & Mood: Late-evening office warm tungsten pendant lights contrasted with cool city night\n\
             - Character / Recurring Subject Identity: 지은 [early 30s Korean woman, chestnut-brown shoulder-length wavy hair with a tortoiseshell hairclip, white blouse, beige slacks]; 도현 [late 20s Korean man, neat dark-black parted hair, charcoal-navy suit, burgundy tie]\n\
             - Composition & Framing: 4:5 vertical webtoon framing with generous top/side breathing room\n\
             - Avoid: no photorealism, no 3D render, no distorted hands, no extra fingers, no watermark\n\n\
             [REFERENCE IMAGE INSTRUCTIONS]\n\
             - Reference #1: Immediately preceding slide in this continuous scene\n\
             - Reference #2: Series Visual Anchor (Slide 1)\n\
             SAME-SCENE CONTINUITY LOCK (SLIDE 4 OF 10 — CONTINUATION OF THE EXACT SAME SCENE/MOMENT):\n\
             - Reference #1 is the immediately preceding camera shot inside THIS EXACT SAME CONTINUOUS SCENE.\n\
             - STRICTLY LOCK AND PRESERVE from Reference #1: exact room/location architecture, furniture and table prop placement, weather/time lighting, and EVERY recurring character's face, hair, clothing/outfit, accessories, and baseline posture/position.\n\
             - DO NOT change clothes, do NOT move into a different room/background, and do NOT invent new unrelated furniture/props.\n\
             - Change ONLY the camera framing/angle (`camera_shot`), gaze direction, facial expression, and subtle hand/head micro-gesture (`scene_action`).\n\n\
             [DYNAMIC 2-PANEL COMIC / WEBTOON PAGE LAYOUT — EXACTLY 2 CUTS]\n\
             - Compose this single page as a dynamic Korean webtoon/manga page containing EXACTLY 2 narrative cuts (Cut 1 and Cut 2).\n\
             - Panel Layout Style: dynamic manga/webtoon 2-panel split suited to the scene tension (e.g., diagonal slash divider, asymmetric 35/65 framing, slanted vertical split, or large background panel with an overlapping inset close-up frame — avoid repetitive plain 50/50 horizontal boxes)\n\
             - Arrange Cut 1 (first in reading order, top or top-left) and Cut 2 (second in reading order, bottom or bottom-right) with clean panel borders and white/dark comic gutters.\n\
             - STRICTLY FORBIDDEN: Do NOT draw 3 panels, 4 panels, or tiny multi-grid collages. Keep strictly 2 distinct cuts.\n\
             - Maintain strict character/outfit/lighting continuity from Cut 1 to Cut 2.\n\
             - Slide Position: 4 of 10 (Role: body), Target Aspect Ratio: 4:5 (1080x1350)\n\
             - Continuity Link from Previous Slide: {}\n\
             - CUT 1 (1 of 2, first in reading order):\n\
               * Camera Shot: tight medium shot\n\
               * Action: Dohyeon steps closer beside the pantry cabinet\n\
               * Visual Description: {}\n\
             - CUT 2 (2 of 2, immediate sequential follow-up to Cut 1):\n\
               * Camera Shot: extreme close-up on eyes\n\
               * Action: Jieun holds her breath as Dohyeon leans against the wall\n\
               * Visual Description: {}\n\n\
             [COMIC DIALOGUE, BUBBLES & SFX — DYNAMIC WEBTOON FLOW]\n\
             Speech bubbles, thought bubbles, narration boxes, and SFX MAY freely overlap and cross panel borders/gutters like an authentic manga/webtoon page to guide the reader's eye smoothly from Cut 1 to Cut 2 (never cover character faces).\n\n\
             CUT 1 DIALOGUE (anchored to Cut 1):\n\
             #1 [white oval comic speech bubble with pointer tail] (speaker: 도현 [VISUAL IDENTITY: late 20s Korean man, neat dark-black parted hair, charcoal-navy suit, burgundy tie] — pointer tail MUST point directly to this character's mouth/head (NOT to any other character), position: top-right): exact Korean text \"어?! 팀장님 아직 안 가셨어요?\"\n\
             #2 [fluffy cloud thought bubble] (thinker: 지은 [VISUAL IDENTITY: early 30s Korean woman, chestnut-brown shoulder-length wavy hair with a tortoiseshell hairclip, white blouse, beige slacks] — trailing thought-dots MUST point directly to this character's head (NOT to any other character), position: bottom-left): exact Korean text \"심장 소리 들릴 것 같아...\"\n\
             STRICT SPEAKER-TAIL ATTRIBUTION: Match every speech/thought bubble's pointer tail or thought-dots STRICTLY to the character described in [VISUAL IDENTITY: ...].\n\
             Arrange all bubbles cleanly in comic reading order (top-left -> bottom-right) with comfortable spacing.\n\n\
             CUT 2 DIALOGUE (anchored to Cut 2):\n\
             #1 [white oval comic speech bubble with pointer tail] (speaker: 도현 [VISUAL IDENTITY: late 20s Korean man, neat dark-black parted hair, charcoal-navy suit, burgundy tie] — pointer tail MUST point directly to this character's mouth/head (NOT to any other character), position: top-left): exact Korean text \"대리님, 오늘 야근... 저랑 단둘이네요?\"\n\
             #2 [stylized hand-lettered Korean comic sound-effect (SFX)] (NO speech bubble or tail, position: middle-right): exact Korean text \"두근!\"\n\
             STRICT SPEAKER-TAIL ATTRIBUTION: Match every speech/thought bubble's pointer tail or thought-dots STRICTLY to the character described in [VISUAL IDENTITY: ...].\n\
             Arrange all bubbles cleanly in comic reading order (top-left -> bottom-right) with comfortable spacing.",
            "same warm pantry lighting ".repeat(12),
            "warm tungsten light across wooden pantry counter and espresso machine ".repeat(14),
            "dramatic close-up framing with soft rim light and subtle blush ".repeat(14),
        );
        assert!(long_prompt.len() > 5_000);

        let refs = vec!["https://ex.com/prev.jpg".to_string()];
        let (sd55_model, sd55_payload) = build_kie_img2img_task_payload(
            "seedream/5-5-text-to-image",
            &long_prompt,
            &refs,
            Some("4:5"),
        );
        assert_eq!(sd55_model, "seedream/5-5-image-to-image");
        let sd55_prompt = sd55_payload["input"]["prompt"].as_str().unwrap();
        assert!(sd55_prompt.len() <= 4_800, "got {} bytes", sd55_prompt.len());
        assert!(sd55_prompt.contains("어?! 팀장님 아직 안 가셨어요?"));
        assert!(sd55_prompt.contains("심장 소리 들릴 것 같아..."));
        assert!(sd55_prompt.contains("대리님, 오늘 야근... 저랑 단둘이네요?"));
        assert!(sd55_prompt.contains("두근!"));
        assert!(sd55_prompt.contains("CUT 1"));
        assert!(sd55_prompt.contains("CUT 2"));

        let sd5pro_payload = build_kie_create_task_payload(
            "seedream/5-pro-text-to-image",
            &long_prompt,
            Some("4:5"),
        );
        let sd5pro_prompt = sd5pro_payload["input"]["prompt"].as_str().unwrap();
        assert!(sd5pro_prompt.len() <= 2_900, "got {} bytes", sd5pro_prompt.len());
        assert!(sd5pro_prompt.contains("대리님, 오늘 야근... 저랑 단둘이네요?"));

        let z_payload = build_kie_create_task_payload("z-image", &long_prompt, Some("4:5"));
        let z_prompt = z_payload["input"]["prompt"].as_str().unwrap();
        assert!(z_prompt.len() <= 980, "got {} bytes", z_prompt.len());
    }

    #[test]
    fn is_kie_text_length_limit_error_matches_422_variants() {
        assert!(is_kie_text_length_limit_error(
            422,
            "The text length cannot exceed the maximum limit"
        ));
        assert!(is_kie_text_length_limit_error(
            422,
            "prompt max length exceeded"
        ));
        assert!(!is_kie_text_length_limit_error(422, "invalid aspect_ratio"));
        assert!(!is_kie_text_length_limit_error(402, "insufficient balance"));
    }
}

use crate::gemini::{
    build_cli_args, classify_cli_failure, extract_json_object, run_agy_print_command,
    strip_code_fences, BusinessContext,
};
use crate::image_fetch::encode_base64;
use crate::scheduler::ScheduleQueueItem;
use chrono::{Duration as ChronoDuration, Local, TimeZone};
use futures_util::future::join_all;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::form_urlencoded;

type HmacSha256 = Hmac<Sha256>;

const HTTP_TIMEOUT_SECS: u64 = 15;
const AGY_TIMEOUT_SECS: u64 = 140;
const NAVER_SEARCHAD_BASE: &str = "https://api.searchad.naver.com";
const NAVER_API_HUB_DATALAB_URL: &str = "https://naverapihub.apigw.ntruss.com/search-trend/v1/search";
const NAVER_API_HUB_BLOG_SEARCH_URL: &str = "https://naverapihub.apigw.ntruss.com/search/v1/blog";
const NAVER_LEGACY_DATALAB_URL: &str = "https://openapi.naver.com/v1/datalab/search";
const NAVER_LEGACY_BLOG_SEARCH_URL: &str = "https://openapi.naver.com/v1/search/blog.json";
const GOOGLE_TRENDS_HOME: &str = "https://trends.google.com/trends/";
const GOOGLE_TRENDS_EXPLORE: &str = "https://trends.google.com/trends/api/explore";
const GOOGLE_TRENDS_MULTILINE: &str = "https://trends.google.com/trends/api/widgetdata/multiline";
const GOOGLE_TRENDS_RELATED: &str =
    "https://trends.google.com/trends/api/widgetdata/relatedsearches";
const GOOGLE_TRENDS_RSS: &str = "https://trends.google.com/trending/rss";
const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct TrendApiSettings {
    #[serde(default)]
    pub naver_client_id: String,
    #[serde(default)]
    pub naver_client_secret: String,
    #[serde(default)]
    pub naver_ad_api_key: String,
    #[serde(default)]
    pub naver_ad_secret_key: String,
    #[serde(default)]
    pub naver_ad_customer_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendCredTestResult {
    pub naver_openapi_ok: bool,
    pub naver_openapi_msg: String,
    pub naver_searchad_ok: bool,
    pub naver_searchad_msg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendAnalyzeRequest {
    pub prompt: String,
    #[serde(default)]
    pub manual_keywords: Vec<String>,
    #[serde(default = "default_range")]
    pub range: String,
    #[serde(default = "default_geo")]
    pub geo: String,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub model: Option<String>,
}

fn default_range() -> String {
    "3m".to_string()
}

fn default_geo() -> String {
    "KR".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimePoint {
    pub date: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TopBlogSample {
    pub title: String,
    pub link: String,
    #[serde(default)]
    pub blogger: String,
    #[serde(default)]
    pub postdate: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeywordMetrics {
    pub keyword: String,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub naver_pc_volume: Option<u64>,
    #[serde(default)]
    pub naver_mobile_volume: Option<u64>,
    #[serde(default)]
    pub naver_total_volume: Option<u64>,
    #[serde(default)]
    pub naver_mobile_ratio: Option<f64>,
    #[serde(default)]
    pub naver_comp_idx: Option<String>,
    #[serde(default)]
    pub naver_trend: Vec<TimePoint>,
    #[serde(default)]
    pub naver_momentum_pct: Option<f64>,
    #[serde(default)]
    pub naver_blog_docs: Option<u64>,
    #[serde(default)]
    pub saturation_ratio: Option<f64>,
    #[serde(default)]
    pub top_blogs: Vec<TopBlogSample>,
    #[serde(default)]
    pub google_trend: Vec<TimePoint>,
    #[serde(default)]
    pub google_momentum_pct: Option<f64>,
    #[serde(default)]
    pub google_latest_index: Option<f64>,
    #[serde(default)]
    pub opportunity_score: u8,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub badge_label: String,
    #[serde(default)]
    pub google_lead_signal: bool,
    #[serde(default)]
    pub related_keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct DemographicSummary {
    #[serde(default)]
    pub mobile_pct: Option<f64>,
    #[serde(default)]
    pub pc_pct: Option<f64>,
    #[serde(default)]
    pub female_pct: Option<f64>,
    #[serde(default)]
    pub male_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendTopicRecommendation {
    pub id: String,
    pub title: String,
    pub main_keyword: String,
    #[serde(default)]
    pub sub_keywords: Vec<String>,
    #[serde(default = "default_rec_format")]
    pub format: String,
    #[serde(default)]
    pub angle: String,
    #[serde(default)]
    pub outline: Vec<String>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub data_badges: Vec<String>,
    #[serde(default)]
    pub suggested_cardnews_mode: Option<String>,
    #[serde(default)]
    pub custom_prompt: String,
}

fn default_rec_format() -> String {
    "both".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SourceStatus {
    #[serde(default)]
    pub naver_searchad: String,
    #[serde(default)]
    pub naver_datalab: String,
    #[serde(default)]
    pub naver_blog: String,
    #[serde(default)]
    pub google_trends: String,
    #[serde(default)]
    pub autocomplete: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrendReport {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default = "default_range")]
    pub range: String,
    #[serde(default = "default_geo")]
    pub geo: String,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub business_name: Option<String>,
    #[serde(default)]
    pub intent_summary: String,
    #[serde(default)]
    pub executive_summary: String,
    #[serde(default)]
    pub primary_keywords: Vec<String>,
    #[serde(default)]
    pub keywords: Vec<KeywordMetrics>,
    #[serde(default)]
    pub rising_queries: Vec<String>,
    #[serde(default)]
    pub daily_hot_topics: Vec<String>,
    #[serde(default)]
    pub demographics: DemographicSummary,
    #[serde(default)]
    pub recommendations: Vec<TrendTopicRecommendation>,
    #[serde(default)]
    pub source_status: SourceStatus,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn normalize_trend_settings(mut settings: TrendApiSettings) -> TrendApiSettings {
    settings.naver_client_id = settings.naver_client_id.trim().to_string();
    settings.naver_client_secret = settings.naver_client_secret.trim().to_string();
    settings.naver_ad_api_key = settings.naver_ad_api_key.trim().to_string();
    settings.naver_ad_secret_key = settings.naver_ad_secret_key.trim().to_string();
    settings.naver_ad_customer_id = settings.naver_ad_customer_id.trim().to_string();
    settings
}

pub fn load_trend_settings_from(path: &Path) -> Result<TrendApiSettings, String> {
    if !path.exists() {
        return Ok(TrendApiSettings::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("트렌드 API 설정 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(TrendApiSettings::default());
    }
    let parsed: TrendApiSettings = serde_json::from_str(&raw)
        .map_err(|e| format!("트렌드 API 설정 JSON 파싱 실패: {}", e))?;
    Ok(normalize_trend_settings(parsed))
}

pub fn save_trend_settings_to(
    path: &Path,
    settings: &TrendApiSettings,
) -> Result<TrendApiSettings, String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("트렌드 설정 폴더 생성 실패: {}", e))?;
    }
    let clean = normalize_trend_settings(settings.clone());
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("트렌드 API 설정 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("트렌드 API 설정 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("트렌드 API 설정 저장 실패: {}", e))?;
    Ok(clean)
}

pub fn load_trend_reports_from(path: &Path) -> Result<Vec<TrendReport>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("트렌드 리포트 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items: Vec<TrendReport> = serde_json::from_str(&raw)
        .map_err(|e| format!("트렌드 리포트 JSON 파싱 실패: {}", e))?;
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

pub fn save_trend_reports_to(path: &Path, reports: &[TrendReport]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("트렌드 리포트 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(reports)
        .map_err(|e| format!("트렌드 리포트 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("트렌드 리포트 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("트렌드 리포트 저장 실패: {}", e))
}

pub fn upsert_trend_report_in(path: &Path, mut incoming: TrendReport) -> Result<TrendReport, String> {
    let id_clean = incoming.id.trim().to_string();
    if id_clean.is_empty() {
        return Err("INVALID_INPUT|트렌드 리포트 ID가 비어 있습니다.".to_string());
    }
    incoming.id = id_clean;
    incoming.title = incoming.title.trim().to_string();
    if incoming.title.is_empty() {
        incoming.title = "트렌드 분석 리포트".to_string();
    }
    let now = now_epoch_ms();
    let mut items = load_trend_reports_from(path).unwrap_or_default();
    if let Some(existing) = items.iter_mut().find(|r| r.id == incoming.id) {
        incoming.created_at = if existing.created_at > 0 {
            existing.created_at
        } else {
            now
        };
        if incoming.updated_at == 0 {
            incoming.updated_at = now;
        }
        *existing = incoming.clone();
    } else {
        if incoming.created_at == 0 {
            incoming.created_at = now;
        }
        if incoming.updated_at == 0 {
            incoming.updated_at = now;
        }
        items.push(incoming.clone());
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_trend_reports_to(path, &items)?;
    Ok(incoming)
}

pub fn delete_trend_report_in(path: &Path, id: &str) -> Result<Vec<TrendReport>, String> {
    let clean_id = id.trim();
    let mut items = load_trend_reports_from(path)?;
    items.retain(|r| r.id != clean_id);
    save_trend_reports_to(path, &items)?;
    Ok(items)
}

/// Converts a saved `TrendReport` into scheduler queue items for the `trend_source` Serve Node.
pub fn build_schedule_queue_from_report(
    report: &TrendReport,
    format_filter: &str,
    include_trend_context: bool,
) -> Vec<ScheduleQueueItem> {
    let filter = format_filter.trim().to_ascii_lowercase();
    let kw_lookup: HashMap<String, &KeywordMetrics> = report
        .keywords
        .iter()
        .map(|k| (k.keyword.trim().to_ascii_lowercase(), k))
        .collect();

    report
        .recommendations
        .iter()
        .filter(|rec| {
            if filter == "blog" {
                rec.format == "blog" || rec.format == "both"
            } else if filter == "cardnews" {
                rec.format == "cardnews" || rec.format == "both"
            } else {
                true
            }
        })
        .enumerate()
        .map(|(idx, rec)| {
            let mut prompt_parts = Vec::new();
            let base = rec.custom_prompt.trim();
            if !base.is_empty() {
                prompt_parts.push(base.to_string());
            } else {
                if !rec.angle.trim().is_empty() {
                    prompt_parts.push(format!("콘텐츠 공략 각도: {}", rec.angle.trim()));
                }
                if !rec.outline.is_empty() {
                    prompt_parts.push(format!("핵심 목차: {}", rec.outline.join(" / ")));
                }
            }
            if include_trend_context {
                let mut ctx = vec![format!("메인 키워드: {}", rec.main_keyword)];
                if !rec.sub_keywords.is_empty() {
                    ctx.push(format!("서브 키워드: {}", rec.sub_keywords.join(", ")));
                }
                if let Some(m) = kw_lookup.get(&rec.main_keyword.trim().to_ascii_lowercase()) {
                    if let Some(vol) = m.naver_total_volume {
                        ctx.push(format!("네이버 월간 검색량: 약 {}회", vol));
                    }
                    if let Some(g_mom) = m.google_momentum_pct {
                        ctx.push(format!("구글 추세 변화: {:+.1}%", g_mom));
                    }
                    if let Some(n_mom) = m.naver_momentum_pct {
                        ctx.push(format!("네이버 추세 변화: {:+.1}%", n_mom));
                    }
                    if let Some(sat) = m.saturation_ratio {
                        ctx.push(format!("블로그 포화도: {:.2}", sat));
                    }
                } else if !rec.data_badges.is_empty() {
                    ctx.push(format!("근거 지표: {}", rec.data_badges.join(" · ")));
                }
                prompt_parts.push(format!("[트렌드 분석 근거]\n{}", ctx.join("\n")));
            }
            ScheduleQueueItem {
                id: if rec.id.trim().is_empty() {
                    format!("trend_item_{}", idx + 1)
                } else {
                    rec.id.clone()
                },
                topic: rec.title.trim().to_string(),
                custom_prompt: prompt_parts.join("\n\n"),
                business_id: report.business_id.clone(),
                preset_id: None,
                completed: false,
                completed_at: None,
                last_result: None,
            }
        })
        .filter(|item| !item.topic.is_empty())
        .collect()
}

/// Computes Naver SearchAd API HMAC-SHA256 Base64 signature for `{timestamp_ms}.{method}.{uri_path}`.
pub fn sign_naver_searchad(
    secret_key: &str,
    timestamp_ms: i64,
    method: &str,
    uri_path: &str,
) -> Result<String, String> {
    let message = format!("{}.{}.{}", timestamp_ms, method.to_ascii_uppercase(), uri_path);
    let mut mac = HmacSha256::new_from_slice(secret_key.as_bytes())
        .map_err(|e| format!("HMAC 키 초기화 실패: {}", e))?;
    mac.update(message.as_bytes());
    let result = mac.finalize().into_bytes();
    Ok(encode_base64(&result))
}

/// Parses Naver SearchAd volume values (integers or strings like `"< 10"`).
pub fn parse_naver_volume(val: &Value) -> Option<u64> {
    if let Some(n) = val.as_u64() {
        return Some(n);
    }
    if let Some(f) = val.as_f64() {
        if f.is_finite() && f >= 0.0 {
            return Some(f.round() as u64);
        }
    }
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if trimmed.contains('<') {
            return Some(5);
        }
        let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return digits.parse::<u64>().ok();
        }
    }
    None
}

/// Strips Google Trends XSSI guard prefix (e.g. `)]}',\n`) before the first JSON object.
pub fn strip_google_xssi_prefix(raw: &str) -> &str {
    let trimmed = raw.trim_start();
    if let Some(idx) = trimmed.find('{') {
        &trimmed[idx..]
    } else {
        trimmed
    }
}

pub fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Compares the recent 30% window average against the immediately preceding equal window.
pub fn compute_momentum_pct(points: &[TimePoint]) -> Option<f64> {
    if points.len() < 4 {
        return None;
    }
    let recent_len = ((points.len() as f64) * 0.3).round().max(2.0) as usize;
    if recent_len * 2 > points.len() {
        let mid = points.len() / 2;
        let prev_avg = points[..mid].iter().map(|p| p.value).sum::<f64>() / (mid as f64);
        let curr_avg =
            points[mid..].iter().map(|p| p.value).sum::<f64>() / ((points.len() - mid) as f64);
        return momentum_ratio(prev_avg, curr_avg);
    }
    let curr_start = points.len() - recent_len;
    let prev_start = curr_start - recent_len;
    let prev_avg =
        points[prev_start..curr_start].iter().map(|p| p.value).sum::<f64>() / (recent_len as f64);
    let curr_avg =
        points[curr_start..].iter().map(|p| p.value).sum::<f64>() / (recent_len as f64);
    momentum_ratio(prev_avg, curr_avg)
}

fn momentum_ratio(prev_avg: f64, curr_avg: f64) -> Option<f64> {
    if !prev_avg.is_finite() || !curr_avg.is_finite() {
        return None;
    }
    if prev_avg < 1.0 {
        if curr_avg < 1.0 {
            return Some(0.0);
        }
        return Some(((curr_avg - prev_avg) * 25.0).clamp(0.0, 300.0));
    }
    let pct = ((curr_avg - prev_avg) / prev_avg) * 100.0;
    Some((pct.clamp(-99.0, 500.0) * 10.0).round() / 10.0)
}

pub fn compute_saturation(blog_docs: Option<u64>, total_vol: Option<u64>) -> Option<f64> {
    let docs = blog_docs? as f64;
    let vol = (total_vol?.max(1)) as f64;
    Some(((docs / vol) * 100.0).round() / 100.0)
}

pub fn detect_google_lead(
    google_mom: Option<f64>,
    naver_mom: Option<f64>,
    naver_vol: Option<u64>,
) -> bool {
    let Some(g) = google_mom else {
        return false;
    };
    g >= 25.0 && (naver_mom.unwrap_or(0.0) < 15.0 || naver_vol.unwrap_or(0) < 10_000)
}

pub fn compute_opportunity_score(
    naver_vol: Option<u64>,
    naver_mom: Option<f64>,
    google_mom: Option<f64>,
    google_latest: Option<f64>,
    saturation: Option<f64>,
    google_lead: bool,
) -> (u8, String, String) {
    let mut weighted_sum = 0.0;
    let mut weight_total = 0.0;

    if let Some(vol) = naver_vol {
        let demand_score = if vol == 0 {
            10.0
        } else {
            (((vol as f64).log10() - 1.5) / 3.5 * 100.0).clamp(15.0, 100.0)
        };
        weighted_sum += demand_score * 0.30;
        weight_total += 0.30;
    }

    if let Some(sat) = saturation {
        let sat_score = if sat <= 0.35 {
            95.0
        } else if sat <= 1.0 {
            80.0
        } else if sat <= 3.0 {
            60.0
        } else if sat <= 10.0 {
            40.0
        } else {
            20.0
        };
        weighted_sum += sat_score * 0.25;
        weight_total += 0.25;
    }

    let mom_opt = match (naver_mom, google_mom) {
        (Some(n), Some(g)) => Some((n + g) / 2.0),
        (Some(n), None) => Some(n),
        (None, Some(g)) => Some(g),
        (None, None) => None,
    };
    if let Some(m) = mom_opt {
        let mom_score = (50.0 + m * 0.65).clamp(10.0, 100.0);
        weighted_sum += mom_score * 0.30;
        weight_total += 0.30;
    }

    if let Some(g_idx) = google_latest {
        let g_score = g_idx.clamp(10.0, 100.0);
        weighted_sum += g_score * 0.15;
        weight_total += 0.15;
    }

    let mut score = if weight_total > 0.0 {
        (weighted_sum / weight_total).round().clamp(15.0, 99.0) as u8
    } else {
        50
    };
    if google_lead {
        score = score.saturating_add(6).min(99);
    }

    let (badge, label) = if google_lead {
        ("google_lead", "🌱 구글 선행")
    } else if saturation.map(|s| s <= 1.0).unwrap_or(false)
        && naver_vol.map(|v| v >= 500).unwrap_or(false)
    {
        ("blue_ocean", "💎 블루오션")
    } else if mom_opt.map(|m| m >= 20.0).unwrap_or(false) {
        ("rising", "🔥 급상승")
    } else {
        ("steady", "📌 스테디")
    };

    (score, badge.to_string(), label.to_string())
}

fn normalize_kw_key(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn build_http_client(with_cookies: bool) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .user_agent(BROWSER_USER_AGENT);
    if with_cookies {
        builder = builder.cookie_store(true);
    }
    builder
        .build()
        .map_err(|e| format!("HTTP 클라이언트 초기화 실패: {}", e))
}

#[derive(Debug, Clone)]
struct SearchAdItem {
    keyword: String,
    pc: Option<u64>,
    mobile: Option<u64>,
    total: Option<u64>,
    comp_idx: Option<String>,
}

async fn fetch_naver_searchad(
    client: &reqwest::Client,
    settings: &TrendApiSettings,
    seeds: &[String],
) -> Result<(HashMap<String, SearchAdItem>, Vec<SearchAdItem>), String> {
    if settings.naver_ad_api_key.is_empty()
        || settings.naver_ad_secret_key.is_empty()
        || settings.naver_ad_customer_id.is_empty()
    {
        return Err("미설정".to_string());
    }
    let clean_seeds: Vec<String> = seeds
        .iter()
        .map(|s| s.chars().filter(|c| !c.is_whitespace()).collect::<String>())
        .filter(|s| !s.is_empty())
        .take(5)
        .collect();
    if clean_seeds.is_empty() {
        return Err("시드 키워드 없음".to_string());
    }

    let hint_joined = clean_seeds.join(",");
    let uri_path = "/keywordstool";
    let timestamp_ms = now_epoch_ms();
    let signature = sign_naver_searchad(
        &settings.naver_ad_secret_key,
        timestamp_ms,
        "GET",
        uri_path,
    )?;

    let query: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("hintKeywords", &hint_joined)
        .append_pair("showDetail", "1")
        .finish();
    let url = format!("{}{}?{}", NAVER_SEARCHAD_BASE, uri_path, query);

    let resp = client
        .get(&url)
        .header("X-Timestamp", timestamp_ms.to_string())
        .header("X-API-KEY", &settings.naver_ad_api_key)
        .header("X-Customer", &settings.naver_ad_customer_id)
        .header("X-Signature", signature)
        .send()
        .await
        .map_err(|e| format!("네트워크 오류: {}", e))?;

    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("응답 읽기 실패: {}", e))?;
    if !status.is_success() {
        let snippet: String = body.chars().take(160).collect();
        return Err(format!("HTTP {} ({})", status.as_u16(), snippet));
    }

    let json_val: Value =
        serde_json::from_str(&body).map_err(|e| format!("JSON 파싱 실패: {}", e))?;
    let list = json_val
        .get("keywordList")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "keywordList 누락".to_string())?;

    let mut by_norm: HashMap<String, SearchAdItem> = HashMap::new();
    let mut extras: Vec<SearchAdItem> = Vec::new();
    let seed_norms: HashSet<String> = clean_seeds.iter().map(|s| normalize_kw_key(s)).collect();

    for entry in list {
        let kw = entry
            .get("relKeyword")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if kw.is_empty() {
            continue;
        }
        let pc = entry.get("monthlyPcQcCnt").and_then(parse_naver_volume);
        let mobile = entry.get("monthlyMobileQcCnt").and_then(parse_naver_volume);
        let total = match (pc, mobile) {
            (Some(p), Some(m)) => Some(p + m),
            (Some(p), None) => Some(p),
            (None, Some(m)) => Some(m),
            (None, None) => None,
        };
        let comp_idx = entry
            .get("compIdx")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let item = SearchAdItem {
            keyword: kw.clone(),
            pc,
            mobile,
            total,
            comp_idx,
        };
        let norm = normalize_kw_key(&kw);
        by_norm.entry(norm.clone()).or_insert_with(|| item.clone());
        if !seed_norms.contains(&norm) {
            extras.push(item);
        }
    }

    extras.sort_by(|a, b| b.total.unwrap_or(0).cmp(&a.total.unwrap_or(0)));
    extras.truncate(16);
    Ok((by_norm, extras))
}

fn is_ncp_permission_denied(status: u16, body: &str) -> bool {
    status == 403 || (status == 401 && (body.contains("\"210\"") || body.contains("Permission Denied")))
}

fn is_legacy_scope_invalid(status: u16, body: &str) -> bool {
    status == 401 && (body.contains("Scope Status Invalid") || body.contains("\"024\""))
}

fn format_naver_api_http_error(api_label: &str, status: u16, body: &str) -> String {
    if is_ncp_permission_denied(status, body) {
        return format!(
            "권한 없음({}): NAVER API HUB Application에서 '{}' API 추가 필요",
            status, api_label
        );
    }
    if is_legacy_scope_invalid(status, body) {
        return format!(
            "권한 미설정(024): 기존 개발자센터 '{}' 권한 미설정(신규는 NAVER API HUB 사용)",
            api_label
        );
    }
    let snippet: String = body.chars().take(160).collect();
    format!("HTTP {} ({})", status, snippet)
}

async fn fetch_naver_datalab(
    client: &reqwest::Client,
    settings: &TrendApiSettings,
    keywords: &[String],
    range: &str,
) -> Result<HashMap<String, Vec<TimePoint>>, String> {
    if settings.naver_client_id.is_empty() || settings.naver_client_secret.is_empty() {
        return Err("미설정".to_string());
    }
    let targets: Vec<String> = keywords
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(5)
        .collect();
    if targets.is_empty() {
        return Err("키워드 없음".to_string());
    }

    let now = Local::now().date_naive();
    let (days, time_unit) = match range {
        "1m" => (30, "date"),
        "1y" => (365, "week"),
        _ => (90, "week"),
    };
    let start_date = (now - ChronoDuration::days(days)).format("%Y-%m-%d").to_string();
    let end_date = now.format("%Y-%m-%d").to_string();

    let groups: Vec<Value> = targets
        .iter()
        .map(|kw| {
            let no_space: String = kw.chars().filter(|c| !c.is_whitespace()).collect();
            let kws = if no_space != *kw && !no_space.is_empty() {
                vec![kw.clone(), no_space]
            } else {
                vec![kw.clone()]
            };
            json!({
                "groupName": kw,
                "keywords": kws,
            })
        })
        .collect();

    let payload = json!({
        "startDate": start_date,
        "endDate": end_date,
        "timeUnit": time_unit,
        "keywordGroups": groups,
    });

    let resp = client
        .post(NAVER_API_HUB_DATALAB_URL)
        .header("X-NCP-APIGW-API-KEY-ID", &settings.naver_client_id)
        .header("X-NCP-APIGW-API-KEY", &settings.naver_client_secret)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("네트워크 오류: {}", e))?;

    let status = resp.status();
    let mut body = resp
        .text()
        .await
        .map_err(|e| format!("응답 읽기 실패: {}", e))?;
    if !status.is_success() {
        let code = status.as_u16();
        if code == 401 && !is_ncp_permission_denied(code, &body) {
            let legacy_resp = client
                .post(NAVER_LEGACY_DATALAB_URL)
                .header("X-Naver-Client-Id", &settings.naver_client_id)
                .header("X-Naver-Client-Secret", &settings.naver_client_secret)
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("네트워크 오류: {}", e))?;
            let legacy_status = legacy_resp.status();
            let legacy_body = legacy_resp
                .text()
                .await
                .map_err(|e| format!("응답 읽기 실패: {}", e))?;
            if legacy_status.is_success() {
                body = legacy_body;
            } else if is_legacy_scope_invalid(legacy_status.as_u16(), &legacy_body) {
                return Err(format_naver_api_http_error(
                    "검색어 트렌드",
                    legacy_status.as_u16(),
                    &legacy_body,
                ));
            } else {
                return Err(format_naver_api_http_error("검색어 트렌드", code, &body));
            }
        } else {
            return Err(format_naver_api_http_error("검색어 트렌드", code, &body));
        }
    }

    let json_val: Value =
        serde_json::from_str(&body).map_err(|e| format!("JSON 파싱 실패: {}", e))?;
    let results = json_val
        .get("results")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "results 누락".to_string())?;

    let mut out = HashMap::new();
    for res in results {
        let title = res
            .get("title")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if title.is_empty() {
            continue;
        }
        let mut pts = Vec::new();
        if let Some(arr) = res.get("data").and_then(|v| v.as_array()) {
            for item in arr {
                let period = item
                    .get("period")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let ratio = item
                    .get("ratio")
                    .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .unwrap_or(0.0);
                if !period.is_empty() {
                    pts.push(TimePoint {
                        date: period,
                        value: (ratio * 10.0).round() / 10.0,
                    });
                }
            }
        }
        out.insert(title, pts);
    }

    Ok(out)
}

#[derive(Debug, Clone)]
struct NaverBlogStat {
    total: u64,
    samples: Vec<TopBlogSample>,
}

async fn fetch_naver_blog_stats(
    client: &reqwest::Client,
    settings: &TrendApiSettings,
    keywords: &[String],
) -> Result<HashMap<String, NaverBlogStat>, String> {
    if settings.naver_client_id.is_empty() || settings.naver_client_secret.is_empty() {
        return Err("미설정".to_string());
    }

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(5));
    let use_legacy = std::sync::Arc::new(AtomicBool::new(false));
    let targets: Vec<String> = keywords.iter().take(20).cloned().collect();
    let futs = targets.into_iter().map(|kw| {
        let client = client.clone();
        let cid = settings.naver_client_id.clone();
        let csec = settings.naver_client_secret.clone();
        let sem = sem.clone();
        let use_legacy = use_legacy.clone();
        async move {
            let _permit = sem.acquire().await.map_err(|e| e.to_string())?;
            let q: String = form_urlencoded::Serializer::new(String::new())
                .append_pair("query", &kw)
                .append_pair("display", "5")
                .append_pair("sort", "sim")
                .finish();
            let body = if !use_legacy.load(Ordering::Relaxed) {
                let url = format!("{}?{}&format=json", NAVER_API_HUB_BLOG_SEARCH_URL, q);
                let resp = client
                    .get(&url)
                    .header("X-NCP-APIGW-API-KEY-ID", &cid)
                    .header("X-NCP-APIGW-API-KEY", &csec)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let status = resp.status();
                let hub_body = resp.text().await.map_err(|e| e.to_string())?;
                if status.is_success() {
                    hub_body
                } else {
                    let code = status.as_u16();
                    if code == 401 && !is_ncp_permission_denied(code, &hub_body) {
                        let legacy_url = format!("{}?{}", NAVER_LEGACY_BLOG_SEARCH_URL, q);
                        let legacy_resp = client
                            .get(&legacy_url)
                            .header("X-Naver-Client-Id", &cid)
                            .header("X-Naver-Client-Secret", &csec)
                            .send()
                            .await
                            .map_err(|e| e.to_string())?;
                        let legacy_status = legacy_resp.status();
                        let legacy_body = legacy_resp.text().await.map_err(|e| e.to_string())?;
                        if legacy_status.is_success() {
                            use_legacy.store(true, Ordering::Relaxed);
                            legacy_body
                        } else if is_legacy_scope_invalid(legacy_status.as_u16(), &legacy_body) {
                            return Err(format_naver_api_http_error(
                                "NAVER 검색(블로그)",
                                legacy_status.as_u16(),
                                &legacy_body,
                            ));
                        } else {
                            return Err(format_naver_api_http_error(
                                "NAVER 검색(블로그)",
                                code,
                                &hub_body,
                            ));
                        }
                    } else {
                        return Err(format_naver_api_http_error(
                            "NAVER 검색(블로그)",
                            code,
                            &hub_body,
                        ));
                    }
                }
            } else {
                let legacy_url = format!("{}?{}", NAVER_LEGACY_BLOG_SEARCH_URL, q);
                let legacy_resp = client
                    .get(&legacy_url)
                    .header("X-Naver-Client-Id", &cid)
                    .header("X-Naver-Client-Secret", &csec)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let legacy_status = legacy_resp.status();
                let legacy_body = legacy_resp.text().await.map_err(|e| e.to_string())?;
                if !legacy_status.is_success() {
                    return Err(format_naver_api_http_error(
                        "NAVER 검색(블로그)",
                        legacy_status.as_u16(),
                        &legacy_body,
                    ));
                }
                legacy_body
            };
            let val: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
            let mut samples = Vec::new();
            if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
                for item in items.iter().take(5) {
                    let title = item
                        .get("title")
                        .and_then(|v| v.as_str())
                        .map(strip_html_tags)
                        .unwrap_or_default();
                    let link = item
                        .get("link")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    let blogger = item
                        .get("bloggername")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    let postdate = item
                        .get("postdate")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    if !title.is_empty() {
                        samples.push(TopBlogSample {
                            title,
                            link,
                            blogger,
                            postdate,
                        });
                    }
                }
            }
            Ok::<_, String>((kw, NaverBlogStat { total, samples }))
        }
    });

    let results = join_all(futs).await;
    let mut map = HashMap::new();
    let mut first_err: Option<String> = None;
    for res in results {
        match res {
            Ok((kw, stat)) => {
                map.insert(kw, stat);
            }
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
            }
        }
    }
    if map.is_empty() {
        return Err(first_err.unwrap_or_else(|| "블로그 검색 결과 없음".to_string()));
    }
    Ok(map)
}

#[derive(Debug, Default)]
struct GoogleTrendsData {
    series: HashMap<String, Vec<TimePoint>>,
    rising_queries: Vec<String>,
    related_by_kw: HashMap<String, Vec<String>>,
}

async fn fetch_google_trends(
    client: &reqwest::Client,
    keywords: &[String],
    range: &str,
    geo: &str,
) -> Result<GoogleTrendsData, String> {
    let targets: Vec<String> = keywords
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(5)
        .collect();
    if targets.is_empty() {
        return Err("키워드 없음".to_string());
    }

    let time_spec = match range {
        "1m" => "today 1-m",
        "1y" => "today 12-m",
        _ => "today 3-m",
    };
    let geo_clean = if geo.eq_ignore_ascii_case("US") {
        "US"
    } else {
        "KR"
    };

    // Warm up cookie jar
    let _ = client
        .get(format!("{}?geo={}", GOOGLE_TRENDS_HOME, geo_clean))
        .send()
        .await;

    let comparison_items: Vec<Value> = targets
        .iter()
        .map(|kw| json!({ "keyword": kw, "geo": geo_clean, "time": time_spec }))
        .collect();
    let explore_req = json!({
        "comparisonItem": comparison_items,
        "category": 0,
        "property": ""
    })
    .to_string();

    let explore_q: String = form_urlencoded::Serializer::new(String::new())
        .append_pair("hl", "ko")
        .append_pair("tz", "-540")
        .append_pair("req", &explore_req)
        .finish();
    let explore_url = format!("{}?{}", GOOGLE_TRENDS_EXPLORE, explore_q);

    let explore_resp = client
        .get(&explore_url)
        .header("Accept", "application/json, text/plain, */*")
        .send()
        .await
        .map_err(|e| format!("네트워크 오류: {}", e))?;

    if explore_resp.status().as_u16() == 429 {
        return Err("일시적 요청 제한(429)".to_string());
    }
    if !explore_resp.status().is_success() {
        return Err(format!("HTTP {}", explore_resp.status().as_u16()));
    }
    let explore_text = explore_resp
        .text()
        .await
        .map_err(|e| format!("응답 읽기 실패: {}", e))?;
    let explore_json_str = strip_google_xssi_prefix(&explore_text);
    let explore_val: Value =
        serde_json::from_str(explore_json_str).map_err(|e| format!("Explore JSON 파싱 실패: {}", e))?;

    let widgets = explore_val
        .get("widgets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Google Trends 위젯 누락".to_string())?;

    let mut data = GoogleTrendsData::default();

    // 1. TIMESERIES widget
    if let Some(ts_widget) = widgets
        .iter()
        .find(|w| w.get("id").and_then(|v| v.as_str()) == Some("TIMESERIES"))
    {
        if let (Some(token), Some(req_obj)) = (
            ts_widget.get("token").and_then(|v| v.as_str()),
            ts_widget.get("request"),
        ) {
            let ml_q: String = form_urlencoded::Serializer::new(String::new())
                .append_pair("hl", "ko")
                .append_pair("tz", "-540")
                .append_pair("req", &req_obj.to_string())
                .append_pair("token", token)
                .finish();
            let ml_url = format!("{}?{}", GOOGLE_TRENDS_MULTILINE, ml_q);
            if let Ok(ml_resp) = client.get(&ml_url).send().await {
                if ml_resp.status().is_success() {
                    if let Ok(ml_text) = ml_resp.text().await {
                        if let Ok(ml_val) =
                            serde_json::from_str::<Value>(strip_google_xssi_prefix(&ml_text))
                        {
                            if let Some(timeline) = ml_val
                                .get("default")
                                .and_then(|d| d.get("timelineData"))
                                .and_then(|v| v.as_array())
                            {
                                for kw in &targets {
                                    data.series.insert(kw.clone(), Vec::new());
                                }
                                for pt in timeline {
                                    let secs = pt
                                        .get("time")
                                        .and_then(|v| v.as_str())
                                        .and_then(|s| s.parse::<i64>().ok());
                                    let date_str = secs
                                        .and_then(|s| Local.timestamp_opt(s, 0).single())
                                        .map(|dt| dt.format("%Y-%m-%d").to_string())
                                        .unwrap_or_default();
                                    if date_str.is_empty() {
                                        continue;
                                    }
                                    if let Some(vals) = pt.get("value").and_then(|v| v.as_array()) {
                                        for (idx, kw) in targets.iter().enumerate() {
                                            if let Some(v) = vals.get(idx).and_then(|x| x.as_f64())
                                            {
                                                if let Some(vec) = data.series.get_mut(kw) {
                                                    vec.push(TimePoint {
                                                        date: date_str.clone(),
                                                        value: v,
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. RELATED_QUERIES widgets (up to 5)
    let mut rising_seen = HashSet::new();
    for rq_widget in widgets
        .iter()
        .filter(|w| w.get("id").and_then(|v| v.as_str()) == Some("RELATED_QUERIES"))
        .take(5)
    {
        let Some(token) = rq_widget.get("token").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(req_obj) = rq_widget.get("request") else {
            continue;
        };
        let widget_kw = req_obj
            .pointer("/restriction/complexKeywordsRestriction/keyword/0/value")
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let rq_q: String = form_urlencoded::Serializer::new(String::new())
            .append_pair("hl", "ko")
            .append_pair("tz", "-540")
            .append_pair("req", &req_obj.to_string())
            .append_pair("token", token)
            .finish();
        let rq_url = format!("{}?{}", GOOGLE_TRENDS_RELATED, rq_q);
        if let Ok(rq_resp) = client.get(&rq_url).send().await {
            if rq_resp.status().is_success() {
                if let Ok(rq_text) = rq_resp.text().await {
                    if let Ok(rq_val) =
                        serde_json::from_str::<Value>(strip_google_xssi_prefix(&rq_text))
                    {
                        if let Some(ranked_lists) = rq_val
                            .get("default")
                            .and_then(|d| d.get("rankedList"))
                            .and_then(|v| v.as_array())
                        {
                            // List 1 is Rising, List 0 is Top
                            for (list_idx, list_obj) in ranked_lists.iter().enumerate() {
                                if let Some(kws) = list_obj
                                    .get("rankedKeyword")
                                    .and_then(|v| v.as_array())
                                {
                                    for item in kws.iter().take(10) {
                                        let q = item
                                            .get("query")
                                            .and_then(|v| v.as_str())
                                            .map(str::trim)
                                            .unwrap_or("");
                                        if q.is_empty() {
                                            continue;
                                        }
                                        let fmt = item
                                            .get("formattedValue")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("");
                                        if list_idx == 1 {
                                            let label = if fmt.is_empty() {
                                                q.to_string()
                                            } else {
                                                format!("{} ({})", q, fmt)
                                            };
                                            if rising_seen.insert(q.to_string()) {
                                                data.rising_queries.push(label);
                                            }
                                        }
                                        if let Some(ref base_kw) = widget_kw {
                                            let entry = data
                                                .related_by_kw
                                                .entry(base_kw.clone())
                                                .or_default();
                                            if entry.len() < 12 && !entry.contains(&q.to_string()) {
                                                entry.push(q.to_string());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if data.series.values().all(|v| v.is_empty()) && data.rising_queries.is_empty() {
        return Err("구글 트렌드 데이터 비어 있음".to_string());
    }

    Ok(data)
}

async fn fetch_google_daily_rss(client: &reqwest::Client, geo: &str) -> Vec<String> {
    let geo_clean = if geo.eq_ignore_ascii_case("US") {
        "US"
    } else {
        "KR"
    };
    let url = format!("{}?geo={}", GOOGLE_TRENDS_RSS, geo_clean);
    let Ok(resp) = client.get(&url).send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(xml) = resp.text().await else {
        return Vec::new();
    };

    let mut topics = Vec::new();
    let mut cursor = xml.as_str();
    while let Some(item_start) = cursor.find("<item>") {
        let after_item = &cursor[item_start + 6..];
        let Some(item_end) = after_item.find("</item>") else {
            break;
        };
        let item_body = &after_item[..item_end];
        if let Some(t_start) = item_body.find("<title>") {
            let after_t = &item_body[t_start + 7..];
            if let Some(t_end) = after_t.find("</title>") {
                let raw_title = after_t[..t_end]
                    .trim()
                    .trim_start_matches("<![CDATA[")
                    .trim_end_matches("]]>")
                    .trim();
                let clean = strip_html_tags(raw_title);
                if !clean.is_empty() && !topics.contains(&clean) {
                    topics.push(clean);
                    if topics.len() >= 15 {
                        break;
                    }
                }
            }
        }
        cursor = &after_item[item_end + 7..];
    }
    topics
}

async fn fetch_autocomplete_for_keywords(
    client: &reqwest::Client,
    keywords: &[String],
) -> HashMap<String, Vec<String>> {
    let targets: Vec<String> = keywords.iter().take(10).cloned().collect();
    let futs = targets.into_iter().map(|kw| {
        let client = client.clone();
        async move {
            let mut suggestions: Vec<String> = Vec::new();
            let mut seen = HashSet::new();
            seen.insert(normalize_kw_key(&kw));

            // Naver autocomplete
            let nav_q: String = form_urlencoded::Serializer::new(String::new())
                .append_pair("q", &kw)
                .append_pair("con", "1")
                .append_pair("frm", "nv")
                .append_pair("ans", "2")
                .append_pair("r_format", "json")
                .append_pair("r_enc", "UTF-8")
                .append_pair("st", "100")
                .finish();
            let nav_url = format!("https://ac.search.naver.com/nx/ac?{}", nav_q);
            if let Ok(resp) = client.get(&nav_url).send().await {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(groups) = val.get("items").and_then(|v| v.as_array()) {
                        for group in groups {
                            if let Some(entries) = group.as_array() {
                                for entry in entries.iter().take(6) {
                                    if let Some(text) = entry
                                        .as_array()
                                        .and_then(|a| a.first())
                                        .and_then(|v| v.as_str())
                                    {
                                        let clean = text.trim().to_string();
                                        let norm = normalize_kw_key(&clean);
                                        if !clean.is_empty() && seen.insert(norm) {
                                            suggestions.push(clean);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Google autocomplete
            let gg_q: String = form_urlencoded::Serializer::new(String::new())
                .append_pair("client", "firefox")
                .append_pair("hl", "ko")
                .append_pair("q", &kw)
                .finish();
            let gg_url = format!("https://suggestqueries.google.com/complete/search?{}", gg_q);
            if let Ok(resp) = client.get(&gg_url).send().await {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(arr) = val.as_array().and_then(|a| a.get(1)).and_then(|v| v.as_array())
                    {
                        for item in arr.iter().take(6) {
                            if let Some(text) = item.as_str() {
                                let clean = text.trim().to_string();
                                let norm = normalize_kw_key(&clean);
                                if !clean.is_empty() && seen.insert(norm) {
                                    suggestions.push(clean);
                                }
                            }
                        }
                    }
                }
            }

            suggestions.truncate(12);
            (kw, suggestions)
        }
    });

    join_all(futs).await.into_iter().collect()
}

async fn run_agy_json<T: for<'de> Deserialize<'de>>(
    agy_path: &str,
    prompt: &str,
    model: Option<&str>,
) -> Result<T, String> {
    let args = build_cli_args(prompt, model);
    let stdout = run_agy_print_command(
        agy_path,
        &args,
        &std::env::temp_dir(),
        AGY_TIMEOUT_SECS,
        "TIMEOUT|AI 트렌드 분석 응답 시간이 초과되었습니다. 잠시 후 다시 시도해 주세요.",
    )
    .await?;

    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|Antigravity CLI 응답이 비어 있습니다.".to_string());
    }
    let outer_slice = extract_json_object(trimmed).ok_or_else(|| {
        format!(
            "PARSE_ERROR|AI 응답에서 JSON을 찾지 못했습니다.|{}",
            trimmed.chars().take(240).collect::<String>()
        )
    })?;

    let inner_text = if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(outer_slice) {
        if let Some(err) = env.error {
            return Err(classify_cli_failure(None, &err.to_string(), ""));
        }
        if env.status.as_deref() == Some("ERROR") && env.response.is_none() {
            return Err(classify_cli_failure(None, outer_slice, ""));
        }
        env.response.unwrap_or_else(|| outer_slice.to_string())
    } else {
        outer_slice.to_string()
    };

    let stripped = strip_code_fences(inner_text.trim());
    let json_slice = extract_json_object(stripped).ok_or_else(|| {
        format!(
            "PARSE_ERROR|내부 JSON 추출 실패|{}",
            stripped.chars().take(240).collect::<String>()
        )
    })?;

    serde_json::from_str::<T>(json_slice).map_err(|e| {
        format!(
            "PARSE_ERROR|JSON 스키마 파싱 실패|{}: {}",
            e,
            json_slice.chars().take(240).collect::<String>()
        )
    })
}

#[derive(Debug, Deserialize)]
struct ExtractedKeywordsPayload {
    #[serde(default)]
    report_title: String,
    #[serde(default)]
    intent_summary: String,
    #[serde(default)]
    primary_keywords: Vec<String>,
    #[serde(default)]
    secondary_keywords: Vec<String>,
}

async fn extract_keywords_with_ai(
    agy_path: &str,
    req: &TrendAnalyzeRequest,
) -> Result<(String, String, Vec<String>, Vec<String>), String> {
    let mut biz_block = String::new();
    if let Some(biz) = req.business_context.as_ref() {
        if !biz.name.trim().is_empty() {
            biz_block.push_str(&format!("\n[연동 업체 정보]\n- 업체명: {}\n", biz.name.trim()));
            if !biz.category.trim().is_empty() {
                biz_block.push_str(&format!("- 업종: {}\n", biz.category.trim()));
            }
            if !biz.description.trim().is_empty() {
                biz_block.push_str(&format!(
                    "- 상세: {}\n",
                    biz.description.chars().take(280).collect::<String>()
                ));
            }
        }
    }

    let prompt = format!(
        r#"당신은 한국 네이버/구글 검색 데이터 분석 전문가입니다.
아래 사용자 요청을 분석하여 검색량을 실제 조회할 핵심 키워드 5개와 확장 니치 키워드 5개(총 10개)를 도출하세요.

[사용자 요청]
{}
{}
[타겟 지역] {}

규칙:
1. 반드시 실제 사람들이 네이버/구글 검색창에 입력하는 1~3단어 검색어로 작성하세요 (조사·문장형 금지, 예: "직장인 도시락", "저당 간식", "점심 메뉴 추천").
2. primary_keywords 5개는 핵심 대표 수요 키워드, secondary_keywords 5개는 세부 니치·타겟별·상황별 확장 키워드로 서로 겹치지 않게 구성하세요.
3. 외부 도구를 호출하지 말고 아래 단일 JSON 객체만 출력하세요.

{{"report_title": "리포트 짧은 제목(25자 이내)", "intent_summary": "사용자 분석 의도 1줄 요약", "primary_keywords": ["핵심1", "핵심2", "핵심3", "핵심4", "핵심5"], "secondary_keywords": ["확장1", "확장2", "확장3", "확장4", "확장5"]}}"#,
        req.prompt.trim(),
        biz_block,
        req.geo
    );

    let parsed: ExtractedKeywordsPayload = run_agy_json(agy_path, &prompt, req.model.as_deref()).await?;
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    let mut seen = HashSet::new();
    for raw in parsed.primary_keywords {
        let clean = raw.trim().to_string();
        let norm = normalize_kw_key(&clean);
        if !clean.is_empty() && seen.insert(norm) {
            primary.push(clean);
            if primary.len() >= 5 {
                break;
            }
        }
    }
    for raw in parsed.secondary_keywords {
        let clean = raw.trim().to_string();
        let norm = normalize_kw_key(&clean);
        if !clean.is_empty() && seen.insert(norm) {
            if primary.len() < 5 {
                primary.push(clean);
            } else {
                secondary.push(clean);
                if secondary.len() >= 5 {
                    break;
                }
            }
        }
    }
    if primary.is_empty() {
        return Err("PARSE_ERROR|키워드를 추출하지 못했습니다. 프롬프트를 조금 더 구체적으로 입력해 주세요.".to_string());
    }
    let title = if parsed.report_title.trim().is_empty() {
        req.prompt.chars().take(28).collect::<String>()
    } else {
        parsed.report_title.trim().to_string()
    };
    let intent = if parsed.intent_summary.trim().is_empty() {
        req.prompt.trim().to_string()
    } else {
        parsed.intent_summary.trim().to_string()
    };
    Ok((title, intent, primary, secondary))
}

#[derive(Debug, Deserialize)]
struct AiRecommendationItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    main_keyword: String,
    #[serde(default)]
    sub_keywords: Vec<String>,
    #[serde(default)]
    format: String,
    #[serde(default)]
    angle: String,
    #[serde(default)]
    outline: Vec<String>,
    #[serde(default)]
    reason: String,
    #[serde(default)]
    data_badges: Vec<String>,
    #[serde(default)]
    suggested_cardnews_mode: Option<String>,
    #[serde(default)]
    custom_prompt: String,
}

#[derive(Debug, Deserialize)]
struct AiRecommendationPayload {
    #[serde(default)]
    executive_summary: String,
    #[serde(default)]
    recommendations: Vec<AiRecommendationItem>,
}

async fn generate_recommendations_with_ai(
    agy_path: &str,
    req: &TrendAnalyzeRequest,
    intent_summary: &str,
    metrics: &[KeywordMetrics],
    rising_queries: &[String],
    daily_hot: &[String],
) -> (String, Vec<TrendTopicRecommendation>) {
    let mut metrics_lines = Vec::new();
    for m in metrics.iter().take(20) {
        let vol_str = m
            .naver_total_volume
            .map(|v| format!("월 {}회(PC:{}, MO:{})", v, m.naver_pc_volume.unwrap_or(0), m.naver_mobile_volume.unwrap_or(0)))
            .unwrap_or_else(|| "월간검색량 미수집".to_string());
        let nm_str = m
            .naver_momentum_pct
            .map(|v| format!("네이버추세 {:+.1}%", v))
            .unwrap_or_else(|| "네이버추세 -".to_string());
        let gm_str = m
            .google_momentum_pct
            .map(|v| format!("구글추세 {:+.1}%", v))
            .unwrap_or_else(|| "구글추세 -".to_string());
        let doc_str = m
            .naver_blog_docs
            .map(|d| format!("블로그문서 {}건(포화도:{:.2})", d, m.saturation_ratio.unwrap_or(0.0)))
            .unwrap_or_else(|| "블로그문서 -".to_string());
        let sample_titles: Vec<String> = m
            .top_blogs
            .iter()
            .take(2)
            .map(|b| b.title.chars().take(36).collect())
            .collect();
        metrics_lines.push(format!(
            "- [{} | 점수 {} | {}] {} | {} | {} | {} | 연관: {} | 상위글: {}",
            m.keyword,
            m.opportunity_score,
            m.badge_label,
            vol_str,
            nm_str,
            gm_str,
            doc_str,
            m.related_keywords.iter().take(4).cloned().collect::<Vec<_>>().join(", "),
            sample_titles.join(" / ")
        ));
    }

    let mut biz_note = String::new();
    if let Some(biz) = req.business_context.as_ref() {
        if !biz.name.trim().is_empty() {
            biz_note = format!(
                "\n[연동 업체정보]\n업체명: {} ({})\n상세: {}\n→ 추천 주제와 custom_prompt에 업체 특장점이 자연스럽게 녹아들도록 설계하세요.\n",
                biz.name.trim(),
                biz.category.trim(),
                biz.description.chars().take(300).collect::<String>()
            );
        }
    }

    let prompt = format!(
        r#"당신은 데이터 기반 콘텐츠 전략가입니다.
아래 실제 네이버/구글 검색 수집 데이터만 근거로 시장 요약과 실행 가능한 콘텐츠 주제 12개를 추천하세요.

[분석 의도] {}
[기간/지역] {} / {}
{}
[수집된 실제 키워드 지표]
{}

[구글 급상승 관련 검색어] {}
[구글 일간 인기 이슈] {}

중요 규칙:
1. 숫자는 반드시 위 수집 데이터에 나온 실제 값만 인용하고 절대 지어내지 마세요.
2. recommendations는 12개를 작성하며, format은 "blog"(5개), "cardnews"(4개), "both"(3개) 비율로 고르게 구성하세요.
3. 12개 주제는 각도가 겹치지 않게 다양화하세요(초보자 입문, 제품·옵션 비교, 체크리스트/실수 방지, 실전 루틴, 비용·가성비 분석, 최신 이슈·선점, 상황별 추천, 스토리텔링 등).
4. suggested_cardnews_mode는 카드뉴스/both일 때 "info_card", "swipe_comic", "magazine_photo", "checklist_tips" 중 하나를 지정하세요.
5. custom_prompt에는 해당 주제를 블로그·카드뉴스·자동 스케줄러로 바로 생성할 수 있도록 타겟 독자, 톤앤매너, 핵심 포함 키워드, 차별화 포인트를 2~3문장으로 구체적으로 작성하세요.
6. 외부 도구 호출 없이 아래 단일 JSON 객체만 출력하세요:
{{"executive_summary": "수집 수치 근거 기반 핵심 브리핑 3~4문장", "recommendations": [{{"title": "클릭하고 싶은 구체적 콘텐츠 제목", "main_keyword": "핵심 키워드", "sub_keywords": ["서브1", "서브2"], "format": "blog|cardnews|both", "angle": "차별화 공략 각도 1문장", "outline": ["소제목/컷1", "소제목/컷2", "소제목/컷3"], "reason": "수집 수치 기반 추천 이유", "data_badges": ["배지1", "배지2"], "suggested_cardnews_mode": "info_card", "custom_prompt": "생성용 상세 지시사항"}}]}}"#,
        intent_summary,
        req.range,
        req.geo,
        biz_note,
        metrics_lines.join("\n"),
        if rising_queries.is_empty() {
            "없음".to_string()
        } else {
            rising_queries.iter().take(16).cloned().collect::<Vec<_>>().join(", ")
        },
        if daily_hot.is_empty() {
            "없음".to_string()
        } else {
            daily_hot.iter().take(10).cloned().collect::<Vec<_>>().join(", ")
        }
    );

    if let Ok(parsed) = run_agy_json::<AiRecommendationPayload>(agy_path, &prompt, req.model.as_deref()).await {
        let recs: Vec<TrendTopicRecommendation> = parsed
            .recommendations
            .into_iter()
            .enumerate()
            .filter(|(_, r)| !r.title.trim().is_empty())
            .map(|(i, r)| {
                let fmt = match r.format.trim().to_ascii_lowercase().as_str() {
                    "blog" => "blog",
                    "cardnews" => "cardnews",
                    _ => "both",
                };
                TrendTopicRecommendation {
                    id: format!("rec_{}_{}", now_epoch_ms(), i + 1),
                    title: r.title.trim().to_string(),
                    main_keyword: r.main_keyword.trim().to_string(),
                    sub_keywords: r
                        .sub_keywords
                        .into_iter()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .take(5)
                        .collect(),
                    format: fmt.to_string(),
                    angle: r.angle.trim().to_string(),
                    outline: r
                        .outline
                        .into_iter()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .take(6)
                        .collect(),
                    reason: r.reason.trim().to_string(),
                    data_badges: r
                        .data_badges
                        .into_iter()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .take(4)
                        .collect(),
                    suggested_cardnews_mode: r
                        .suggested_cardnews_mode
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),
                    custom_prompt: r.custom_prompt.trim().to_string(),
                }
            })
            .collect();

        if !recs.is_empty() {
            let summary = if parsed.executive_summary.trim().is_empty() {
                build_fallback_summary(metrics)
            } else {
                parsed.executive_summary.trim().to_string()
            };
            return (summary, recs);
        }
    }

    (build_fallback_summary(metrics), build_fallback_recommendations(metrics))
}

fn build_fallback_summary(metrics: &[KeywordMetrics]) -> String {
    if let Some(top) = metrics.first() {
        let vol = top
            .naver_total_volume
            .map(|v| format!("월간 검색량 약 {}회", v))
            .unwrap_or_else(|| "트렌드 지수 기반".to_string());
        format!(
            "총 {}개 키워드를 분석했습니다. 기회 점수가 가장 높은 '{}'({}점, {})을 메인 타겟으로 삼고 연관 롱테일 키워드를 함께 공략하는 것을 권장합니다.",
            metrics.len(),
            top.keyword,
            top.opportunity_score,
            vol
        )
    } else {
        "수집된 검색 지표를 기반으로 추천 주제를 정리했습니다.".to_string()
    }
}

fn build_fallback_recommendations(metrics: &[KeywordMetrics]) -> Vec<TrendTopicRecommendation> {
    metrics
        .iter()
        .take(10)
        .enumerate()
        .map(|(idx, m)| {
            let mut badges = vec![format!("기회 {}점", m.opportunity_score)];
            if let Some(v) = m.naver_total_volume {
                badges.push(format!("월 {}회", v));
            }
            if let Some(g) = m.google_momentum_pct {
                badges.push(format!("구글 {:+.0}%", g));
            }
            TrendTopicRecommendation {
                id: format!("rec_fb_{}_{}", now_epoch_ms(), idx + 1),
                title: format!("{} 완벽 정리: 지금 주목해야 할 핵심 포인트", m.keyword),
                main_keyword: m.keyword.clone(),
                sub_keywords: m.related_keywords.iter().take(3).cloned().collect(),
                format: if idx % 2 == 0 {
                    "blog".to_string()
                } else {
                    "cardnews".to_string()
                },
                angle: "실제 검색 수요가 확인된 핵심 키워드 중심으로 초보자도 이해하기 쉽게 정리".to_string(),
                outline: vec![
                    format!("{} 핵심 배경", m.keyword),
                    "실제 선택·비교 기준".to_string(),
                    "실전 활용 체크리스트".to_string(),
                ],
                reason: format!("{} 분류 (기회 점수 {}점)", m.badge_label, m.opportunity_score),
                data_badges: badges,
                suggested_cardnews_mode: Some("info_card".to_string()),
                custom_prompt: format!(
                    "메인 키워드 '{}'와 연관 키워드({})를 자연스럽게 포함해 독자가 바로 활용할 수 있는 실용 가이드를 작성해 주세요.",
                    m.keyword,
                    m.related_keywords.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
                ),
            }
        })
        .collect()
}

pub async fn test_naver_credentials(settings: &TrendApiSettings) -> TrendCredTestResult {
    let clean = normalize_trend_settings(settings.clone());
    let client = match build_http_client(false) {
        Ok(c) => c,
        Err(e) => {
            return TrendCredTestResult {
                naver_openapi_ok: false,
                naver_openapi_msg: e.clone(),
                naver_searchad_ok: false,
                naver_searchad_msg: e,
            }
        }
    };

    let openapi_fut = async {
        if clean.naver_client_id.is_empty() || clean.naver_client_secret.is_empty() {
            return (false, "Client ID / Secret 미입력".to_string());
        }
        let sample = vec!["블로그".to_string()];
        let (blog_res, datalab_res) = tokio::join!(
            fetch_naver_blog_stats(&client, &clean, &sample),
            fetch_naver_datalab(&client, &clean, &sample, "1m"),
        );
        match (blog_res, datalab_res) {
            (Ok(_), Ok(_)) => (true, "연결 성공 (블로그 검색·데이터랩 모두 정상)".to_string()),
            (Ok(_), Err(dl_err)) => (false, format!("블로그 검색 성공 · 데이터랩 실패 ({})", dl_err)),
            (Err(blog_err), Ok(_)) => (false, format!("데이터랩 성공 · 블로그 검색 실패 ({})", blog_err)),
            (Err(blog_err), Err(dl_err)) => (
                false,
                format!("블로그 검색 실패 ({}) · 데이터랩 실패 ({})", blog_err, dl_err),
            ),
        }
    };

    let searchad_fut = async {
        if clean.naver_ad_api_key.is_empty()
            || clean.naver_ad_secret_key.is_empty()
            || clean.naver_ad_customer_id.is_empty()
        {
            return (false, "API Key / Secret / Customer ID 미입력".to_string());
        }
        match fetch_naver_searchad(&client, &clean, &["블로그".to_string()]).await {
            Ok((map, _)) => (
                true,
                format!("연결 성공 (연관 키워드 {}건 응답)", map.len()),
            ),
            Err(e) => (false, format!("인증/호출 실패: {}", e)),
        }
    };

    let ((oa_ok, oa_msg), (ad_ok, ad_msg)) = tokio::join!(openapi_fut, searchad_fut);
    TrendCredTestResult {
        naver_openapi_ok: oa_ok,
        naver_openapi_msg: oa_msg,
        naver_searchad_ok: ad_ok,
        naver_searchad_msg: ad_msg,
    }
}

pub async fn analyze_trend_pipeline<F>(
    agy_path: &str,
    settings: &TrendApiSettings,
    req: &TrendAnalyzeRequest,
    on_progress: F,
) -> Result<TrendReport, String>
where
    F: Fn(u8, &str) + Send + Sync,
{
    let range = match req.range.trim() {
        "1m" => "1m",
        "1y" => "1y",
        _ => "3m",
    }
    .to_string();
    let geo = if req.geo.trim().eq_ignore_ascii_case("US") {
        "US".to_string()
    } else {
        "KR".to_string()
    };

    let manual_clean: Vec<String> = req
        .manual_keywords
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(10)
        .collect();

    if req.prompt.trim().is_empty() && manual_clean.is_empty() {
        return Err("INVALID_INPUT|분석할 프롬프트 또는 키워드를 입력해 주세요.".to_string());
    }

    // Step 1: Extract or validate keywords (up to 5 primary + 5 secondary = 10 seeds)
    on_progress(12, "1/4 · AI가 핵심·확장 검색 키워드 10개를 설계하는 중...");
    let (report_title, intent_summary, primary_keywords, secondary_keywords) = if !manual_clean.is_empty() {
        let title = if req.prompt.trim().is_empty() {
            manual_clean.iter().take(3).cloned().collect::<Vec<_>>().join(" · ")
        } else {
            req.prompt.trim().chars().take(28).collect()
        };
        let intent = if req.prompt.trim().is_empty() {
            format!("직접 지정 키워드({}) 비교 분석", manual_clean.join(", "))
        } else {
            req.prompt.trim().to_string()
        };
        let split_at = manual_clean.len().min(5);
        let prim = manual_clean[..split_at].to_vec();
        let sec = manual_clean[split_at..].to_vec();
        (title, intent, prim, sec)
    } else {
        extract_keywords_with_ai(agy_path, req).await?
    };

    let mut all_seeds = primary_keywords.clone();
    all_seeds.extend(secondary_keywords.clone());

    // Step 2: Parallel multi-source + multi-batch collection
    on_progress(35, "2/4 · 네이버·구글 다중 배치 검색 데이터를 병렬 수집하는 중...");
    let std_client = build_http_client(false)?;
    let google_client = build_http_client(true)?;

    let (
        searchad_res1,
        searchad_res2,
        datalab_res1,
        datalab_res2,
        google_res1,
        daily_rss,
        autocomplete_map,
    ) = tokio::join!(
        fetch_naver_searchad(&std_client, settings, &primary_keywords),
        async {
            if secondary_keywords.is_empty() {
                Err("미사용".to_string())
            } else {
                fetch_naver_searchad(&std_client, settings, &secondary_keywords).await
            }
        },
        fetch_naver_datalab(&std_client, settings, &primary_keywords, &range),
        async {
            if secondary_keywords.is_empty() {
                Err("미사용".to_string())
            } else {
                fetch_naver_datalab(&std_client, settings, &secondary_keywords, &range).await
            }
        },
        fetch_google_trends(&google_client, &primary_keywords, &range, &geo),
        fetch_google_daily_rss(&google_client, &geo),
        fetch_autocomplete_for_keywords(&std_client, &all_seeds)
    );

    let mut source_status = SourceStatus::default();
    let (mut searchad_map, mut searchad_extras) = match searchad_res1 {
        Ok((m, ex)) => {
            source_status.naver_searchad = format!("연결됨 ({}건)", m.len());
            (m, ex)
        }
        Err(err) => {
            source_status.naver_searchad = err;
            (HashMap::new(), Vec::new())
        }
    };
    if let Ok((m2, ex2)) = searchad_res2 {
        for (k, v) in m2 {
            searchad_map.entry(k).or_insert(v);
        }
        searchad_extras.extend(ex2);
        searchad_extras.sort_by(|a, b| b.total.unwrap_or(0).cmp(&a.total.unwrap_or(0)));
        if !searchad_map.is_empty() {
            source_status.naver_searchad = format!("연결됨 ({}건)", searchad_map.len());
        }
    }

    let mut datalab_map = match datalab_res1 {
        Ok(m) => {
            source_status.naver_datalab = format!("연결됨 ({}개 추이)", m.len());
            m
        }
        Err(err) => {
            source_status.naver_datalab = err;
            HashMap::new()
        }
    };
    if let Ok(m2) = datalab_res2 {
        for (k, v) in m2 {
            datalab_map.entry(k).or_insert(v);
        }
        if !datalab_map.is_empty() {
            source_status.naver_datalab = format!("연결됨 ({}개 추이)", datalab_map.len());
        }
    }

    let mut google_data = match google_res1 {
        Ok(g) => {
            source_status.google_trends = "연결됨".to_string();
            g
        }
        Err(err) => {
            source_status.google_trends = err;
            GoogleTrendsData::default()
        }
    };
    // Optional second Google Trends batch for secondary keywords when primary succeeded
    if source_status.google_trends == "연결됨" && !secondary_keywords.is_empty() {
        if let Ok(g2) = fetch_google_trends(&google_client, &secondary_keywords, &range, &geo).await
        {
            for (k, v) in g2.series {
                google_data.series.entry(k).or_insert(v);
            }
            for rq in g2.rising_queries {
                if !google_data.rising_queries.contains(&rq) {
                    google_data.rising_queries.push(rq);
                }
            }
            for (k, v) in g2.related_by_kw {
                google_data.related_by_kw.entry(k).or_insert(v);
            }
        }
    }

    let total_ac: usize = autocomplete_map.values().map(|v| v.len()).sum();
    source_status.autocomplete = format!("연관어 {}개", total_ac);

    // Build expanded candidate keyword list (target 15~22 keywords):
    // 1) primary (5) -> 2) secondary (5) -> 3) SearchAd extras (up to 10) -> 4) Google rising & autocomplete fallback
    let mut all_keywords = primary_keywords.clone();
    let mut seen_norm: HashSet<String> = primary_keywords.iter().map(|k| normalize_kw_key(k)).collect();
    for sec in &secondary_keywords {
        let norm = normalize_kw_key(sec);
        if seen_norm.insert(norm) {
            all_keywords.push(sec.clone());
        }
    }
    for ex in &searchad_extras {
        if all_keywords.len() >= 20 {
            break;
        }
        let norm = normalize_kw_key(&ex.keyword);
        if seen_norm.insert(norm) {
            all_keywords.push(ex.keyword.clone());
        }
    }
    for rq in &google_data.rising_queries {
        if all_keywords.len() >= 22 {
            break;
        }
        let stripped_rq = rq
            .rsplit_once(" (")
            .map(|(head, _)| head.trim())
            .unwrap_or_else(|| rq.trim())
            .to_string();
        if stripped_rq.is_empty() {
            continue;
        }
        let norm = normalize_kw_key(&stripped_rq);
        if seen_norm.insert(norm) {
            all_keywords.push(stripped_rq);
        }
    }
    for seed in &all_seeds {
        if all_keywords.len() >= 18 {
            break;
        }
        if let Some(ac_list) = autocomplete_map.get(seed) {
            for ac in ac_list.iter().take(2) {
                if all_keywords.len() >= 18 {
                    break;
                }
                let norm = normalize_kw_key(ac);
                if seen_norm.insert(norm) {
                    all_keywords.push(ac.clone());
                }
            }
        }
    }

    on_progress(58, "3/4 · 네이버 블로그 공급량·기회 점수를 계산하는 중...");
    let blog_stats_map = match fetch_naver_blog_stats(&std_client, settings, &all_keywords).await {
        Ok(m) => {
            source_status.naver_blog = format!("연결됨 ({}개 키워드)", m.len());
            m
        }
        Err(err) => {
            source_status.naver_blog = err;
            HashMap::new()
        }
    };

    let primary_norm_set: HashSet<String> =
        primary_keywords.iter().map(|k| normalize_kw_key(k)).collect();

    let mut keyword_metrics = Vec::new();
    let mut agg_pc: u64 = 0;
    let mut agg_mo: u64 = 0;

    for kw in &all_keywords {
        let norm = normalize_kw_key(kw);
        let is_primary = primary_norm_set.contains(&norm);
        let ad = searchad_map.get(&norm);
        let pc_vol = ad.and_then(|a| a.pc);
        let mo_vol = ad.and_then(|a| a.mobile);
        let total_vol = ad.and_then(|a| a.total);
        if is_primary {
            agg_pc = agg_pc.saturating_add(pc_vol.unwrap_or(0));
            agg_mo = agg_mo.saturating_add(mo_vol.unwrap_or(0));
        }

        let mobile_ratio = match (pc_vol, mo_vol) {
            (Some(p), Some(m)) if p + m > 0 => {
                Some(((m as f64 / (p + m) as f64) * 1000.0).round() / 10.0)
            }
            _ => None,
        };

        let naver_trend = datalab_map.get(kw).cloned().unwrap_or_default();
        let naver_momentum_pct = compute_momentum_pct(&naver_trend);

        let blog_stat = blog_stats_map.get(kw);
        let naver_blog_docs = blog_stat.map(|b| b.total);
        let saturation_ratio = compute_saturation(naver_blog_docs, total_vol);
        let top_blogs = blog_stat.map(|b| b.samples.clone()).unwrap_or_default();

        let google_trend = google_data.series.get(kw).cloned().unwrap_or_default();
        let google_momentum_pct = compute_momentum_pct(&google_trend);
        let google_latest_index = google_trend.last().map(|p| p.value);

        let google_lead_signal =
            detect_google_lead(google_momentum_pct, naver_momentum_pct, total_vol);
        let (opportunity_score, badge, badge_label) = compute_opportunity_score(
            total_vol,
            naver_momentum_pct,
            google_momentum_pct,
            google_latest_index,
            saturation_ratio,
            google_lead_signal,
        );

        let mut related = Vec::new();
        let mut rel_seen = HashSet::new();
        rel_seen.insert(norm);
        if let Some(g_rel) = google_data.related_by_kw.get(kw) {
            for r in g_rel {
                if rel_seen.insert(normalize_kw_key(r)) {
                    related.push(r.clone());
                }
            }
        }
        if let Some(ac_rel) = autocomplete_map.get(kw) {
            for r in ac_rel {
                if rel_seen.insert(normalize_kw_key(r)) {
                    related.push(r.clone());
                }
            }
        }
        related.truncate(10);

        keyword_metrics.push(KeywordMetrics {
            keyword: kw.clone(),
            is_primary,
            naver_pc_volume: pc_vol,
            naver_mobile_volume: mo_vol,
            naver_total_volume: total_vol,
            naver_mobile_ratio: mobile_ratio,
            naver_comp_idx: ad.and_then(|a| a.comp_idx.clone()),
            naver_trend,
            naver_momentum_pct,
            naver_blog_docs,
            saturation_ratio,
            top_blogs,
            google_trend,
            google_momentum_pct,
            google_latest_index,
            opportunity_score,
            badge,
            badge_label,
            google_lead_signal,
            related_keywords: related,
        });
    }

    keyword_metrics.sort_by(|a, b| {
        b.opportunity_score
            .cmp(&a.opportunity_score)
            .then_with(|| b.naver_total_volume.unwrap_or(0).cmp(&a.naver_total_volume.unwrap_or(0)))
    });

    let demographics = if agg_pc + agg_mo > 0 {
        let total_d = (agg_pc + agg_mo) as f64;
        let mo_pct = ((agg_mo as f64 / total_d) * 1000.0).round() / 10.0;
        let pc_pct = ((100.0 - mo_pct) * 10.0).round() / 10.0;
        DemographicSummary {
            mobile_pct: Some(mo_pct),
            pc_pct: Some(pc_pct),
            female_pct: None,
            male_pct: None,
        }
    } else {
        DemographicSummary::default()
    };

    // Step 4: Generate recommendations based on verified quantitative data
    on_progress(78, "4/4 · 수집된 데이터를 근거로 AI가 콘텐츠 주제를 추천하는 중...");
    let (executive_summary, recommendations) = generate_recommendations_with_ai(
        agy_path,
        req,
        &intent_summary,
        &keyword_metrics,
        &google_data.rising_queries,
        &daily_rss,
    )
    .await;

    let now = now_epoch_ms();
    on_progress(100, "트렌드 분석 완료");
    Ok(TrendReport {
        id: format!("trend_{}", now),
        title: report_title,
        prompt: req.prompt.trim().to_string(),
        range,
        geo,
        business_id: req.business_id.clone().filter(|s| !s.trim().is_empty()),
        business_name: req
            .business_context
            .as_ref()
            .map(|b| b.name.trim().to_string())
            .filter(|s| !s.is_empty()),
        intent_summary,
        executive_summary,
        primary_keywords,
        keywords: keyword_metrics,
        rising_queries: google_data.rising_queries,
        daily_hot_topics: daily_rss,
        demographics,
        recommendations,
        source_status,
        created_at: now,
        updated_at: now,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_naver_searchad_produces_expected_base64_hmac() {
        let sig = sign_naver_searchad("my_secret_key", 1700000000000, "GET", "/keywordstool").unwrap();
        // Verify deterministic non-empty standard base64 output of 32-byte HMAC-SHA256
        assert_eq!(sig.len(), 44);
        assert!(sig.ends_with('='));
        let sig2 =
            sign_naver_searchad("my_secret_key", 1700000000000, "get", "/keywordstool").unwrap();
        assert_eq!(sig, sig2);
    }

    #[test]
    fn parse_naver_volume_handles_integers_and_lt10_strings() {
        assert_eq!(parse_naver_volume(&json!(1420)), Some(1420));
        assert_eq!(parse_naver_volume(&json!("< 10")), Some(5));
        assert_eq!(parse_naver_volume(&json!("3,200")), Some(3200));
        assert_eq!(parse_naver_volume(&json!(null)), None);
    }

    #[test]
    fn strip_google_xssi_prefix_handles_standard_and_plain_json() {
        assert_eq!(
            strip_google_xssi_prefix(")]}',\n{\"default\":{\"ok\":true}}"),
            "{\"default\":{\"ok\":true}}"
        );
        assert_eq!(strip_google_xssi_prefix("{\"a\":1}"), "{\"a\":1}");
    }

    #[test]
    fn compute_momentum_saturation_and_opportunity_score_work_deterministically() {
        let pts: Vec<TimePoint> = [20.0, 22.0, 20.0, 24.0, 40.0, 48.0]
            .into_iter()
            .enumerate()
            .map(|(i, v)| TimePoint {
                date: format!("2026-10-0{}", i + 1),
                value: v,
            })
            .collect();
        let mom = compute_momentum_pct(&pts).unwrap();
        assert!(mom > 80.0, "expected strong positive momentum, got {}", mom);

        assert_eq!(compute_saturation(Some(500), Some(1000)), Some(0.5));
        assert!(detect_google_lead(Some(35.0), Some(5.0), Some(1200)));
        assert!(!detect_google_lead(Some(10.0), Some(20.0), Some(50000)));

        let (score, badge, _) = compute_opportunity_score(
            Some(4500),
            Some(12.0),
            Some(40.0),
            Some(75.0),
            Some(0.42),
            true,
        );
        assert!(score >= 70);
        assert_eq!(badge, "google_lead");
    }

    #[test]
    fn trend_settings_and_reports_roundtrip_and_delete() {
        let dir = std::env::temp_dir().join(format!("bp_trend_test_{}", now_epoch_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let settings_path = dir.join("trend_settings.json");
        let reports_path = dir.join("trend_reports.json");

        let saved_cfg = save_trend_settings_to(
            &settings_path,
            &TrendApiSettings {
                naver_client_id: "  cid  ".to_string(),
                naver_client_secret: " csec ".to_string(),
                naver_ad_api_key: " adk ".to_string(),
                naver_ad_secret_key: " ads ".to_string(),
                naver_ad_customer_id: " 12345 ".to_string(),
            },
        )
        .unwrap();
        assert_eq!(saved_cfg.naver_client_id, "cid");
        assert_eq!(load_trend_settings_from(&settings_path).unwrap(), saved_cfg);

        let report = TrendReport {
            id: "tr_1".to_string(),
            title: "테스트 트렌드".to_string(),
            prompt: "직장인 도시락".to_string(),
            range: "3m".to_string(),
            geo: "KR".to_string(),
            business_id: Some("biz_1".to_string()),
            business_name: Some("테스트샵".to_string()),
            intent_summary: "의도".to_string(),
            executive_summary: "요약".to_string(),
            primary_keywords: vec!["직장인 도시락".to_string()],
            keywords: vec![],
            rising_queries: vec![],
            daily_hot_topics: vec![],
            demographics: DemographicSummary::default(),
            recommendations: vec![TrendTopicRecommendation {
                id: "rec_1".to_string(),
                title: "고단백 도시락 5분 루틴".to_string(),
                main_keyword: "직장인 도시락".to_string(),
                sub_keywords: vec!["저당".to_string()],
                format: "blog".to_string(),
                angle: "시간 절약".to_string(),
                outline: vec!["준비물".to_string()],
                reason: "검색량 상승".to_string(),
                data_badges: vec!["월 5,000회".to_string()],
                suggested_cardnews_mode: None,
                custom_prompt: "간편식 강조".to_string(),
            }],
            source_status: SourceStatus::default(),
            created_at: 1000,
            updated_at: 1000,
        };
        let saved_rep = upsert_trend_report_in(&reports_path, report.clone()).unwrap();
        assert_eq!(saved_rep.id, "tr_1");

        let queue = build_schedule_queue_from_report(&saved_rep, "blog", true);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].topic, "고단백 도시락 5분 루틴");
        assert!(queue[0].custom_prompt.contains("간편식 강조"));
        assert!(queue[0].custom_prompt.contains("메인 키워드: 직장인 도시락"));

        let remaining = delete_trend_report_in(&reports_path, "tr_1").unwrap();
        assert!(remaining.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_naver_api_http_error_distinguishes_ncp_and_legacy_errors() {
        let ncp_210 = format_naver_api_http_error(
            "검색어 트렌드",
            401,
            r#"{"error":{"errorCode":"210","message":"Permission Denied"}}"#,
        );
        assert!(ncp_210.contains("NAVER API HUB"));
        assert!(ncp_210.contains("검색어 트렌드"));

        let ncp_403 = format_naver_api_http_error("NAVER 검색(블로그)", 403, "Forbidden");
        assert!(ncp_403.contains("NAVER API HUB"));
        assert!(ncp_403.contains("403"));

        let legacy_024 = format_naver_api_http_error(
            "검색어 트렌드",
            401,
            r#"{"errorMessage":"Scope Status Invalid : Authentication failed.","errorCode":"024"}"#,
        );
        assert!(legacy_024.contains("024"));
        assert!(legacy_024.contains("검색어 트렌드"));

        let ncp_200 = format_naver_api_http_error(
            "검색어 트렌드",
            401,
            r#"{"error":{"errorCode":"200","message":"Authentication Failed"}}"#,
        );
        assert!(ncp_200.starts_with("HTTP 401 ("));

        let err_500 = format_naver_api_http_error("검색어 트렌드", 500, "internal error");
        assert!(err_500.starts_with("HTTP 500 ("));
    }
}

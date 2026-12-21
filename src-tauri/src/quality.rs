use crate::business::BusinessProfile;
use crate::cdp::{self, CdpSession};
use crate::gemini::{
    build_cli_args, classify_cli_failure, extract_json_object, run_agy_print_command,
    strip_code_fences,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

const AGY_EVAL_TIMEOUT_SECS: u64 = 120;
const MAX_ACTIVE_DIRECTIVES_PER_SCOPE: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct EngagementMetrics {
    #[serde(default)]
    pub views: Option<u64>,
    #[serde(default)]
    pub likes: Option<u64>,
    #[serde(default)]
    pub comments: Option<u64>,
    #[serde(default)]
    pub saves: Option<u64>,
    #[serde(default)]
    pub shares: Option<u64>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub collected_at: i64,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConversionFeedback {
    #[serde(default = "default_conversion_status")]
    pub status: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub answered_at: Option<i64>,
}

impl Default for ConversionFeedback {
    fn default() -> Self {
        Self {
            status: default_conversion_status(),
            note: String::new(),
            answered_at: None,
        }
    }
}

fn default_conversion_status() -> String {
    "unasked".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SuggestedDirective {
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub rule_text: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct QualityDiagnosis {
    #[serde(default)]
    pub verdict_code: String,
    #[serde(default)]
    pub verdict_label: String,
    #[serde(default)]
    pub score: u8,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub problems: Vec<String>,
    #[serde(default)]
    pub improvements: Vec<String>,
    #[serde(default)]
    pub suggested_directives: Vec<SuggestedDirective>,
    #[serde(default)]
    pub event_ideas: Vec<String>,
    #[serde(default)]
    pub conversion_question: Option<String>,
    #[serde(default)]
    pub evaluated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct QualityAudit {
    pub id: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub source_kind: String,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content_excerpt: String,
    #[serde(default)]
    pub published_at: Option<i64>,
    #[serde(default)]
    pub metrics: EngagementMetrics,
    #[serde(default)]
    pub conversion_feedback: ConversionFeedback,
    #[serde(default)]
    pub diagnosis: Option<QualityDiagnosis>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct QualityDirective {
    pub id: String,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub rule_text: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub source_audit_id: Option<String>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct QualityStore {
    #[serde(default)]
    pub audits: Vec<QualityAudit>,
    #[serde(default)]
    pub directives: Vec<QualityDirective>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectMetricsRequest {
    pub url: String,
    #[serde(default)]
    pub platform_hint: Option<String>,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CollectMetricsResult {
    pub url: String,
    pub platform: String,
    pub channel: String,
    pub title: Option<String>,
    pub content_excerpt: Option<String>,
    pub published_at: Option<i64>,
    pub metrics: EngagementMetrics,
    pub needs_login: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateQualityRequest {
    pub audit: QualityAudit,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_true")]
    pub auto_apply_directives: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitConversionRequest {
    pub audit_id: String,
    pub status: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_true")]
    pub auto_apply_directives: bool,
}

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

pub fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn normalize_channel(raw: &str) -> &'static str {
    if raw.trim().eq_ignore_ascii_case("sns") {
        "sns"
    } else {
        "blog"
    }
}

pub fn normalize_platform(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "naver" | "naver_blog" => "naver",
        "tistory" => "tistory",
        "instagram" | "insta" => "instagram",
        "facebook" | "fb" => "facebook",
        "threads" => "threads",
        "youtube" | "yt" => "youtube",
        "tiktok" => "tiktok",
        "naver_tv" | "navertv" => "naver_tv",
        "cardnews" => "cardnews",
        _ => "other",
    }
}

pub fn normalize_category(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "title_thumbnail" => "title_thumbnail",
        "content_quality" => "content_quality",
        "conversion_cta" => "conversion_cta",
        "event_promo" => "event_promo",
        "keep_strength" => "keep_strength",
        _ => "custom",
    }
}

pub fn category_label_ko(category: &str) -> &'static str {
    match normalize_category(category) {
        "title_thumbnail" => "제목·썸네일",
        "content_quality" => "본문 품질",
        "conversion_cta" => "문의전환·CTA",
        "event_promo" => "이벤트 기획",
        "keep_strength" => "강점 유지",
        _ => "맞춤 지침",
    }
}

pub fn default_verdict_label(code: &str) -> &'static str {
    match code {
        "low_views" => "노출·클릭 개선 필요",
        "low_engagement" => "소셜 반응·콘텐츠 품질 보완",
        "ask_conversion" => "문의전환 확인 필요",
        "good_keep" => "우수 성과 · 강점 유지",
        "improve_conversion" => "전환율 개선 · 이벤트 기획 필요",
        _ => "성과 수치 부족 (초기 점검)",
    }
}

fn normalize_business_id(id: Option<&str>) -> Option<String> {
    id.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn normalize_rule_key(rule_text: &str) -> String {
    rule_text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn load_quality_store_from(path: &Path) -> Result<QualityStore, String> {
    if !path.exists() {
        return Ok(QualityStore::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("품질 평가 저장 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(QualityStore::default());
    }
    let mut store: QualityStore =
        serde_json::from_str(&raw).map_err(|e| format!("품질 평가 JSON 파싱 실패: {}", e))?;
    store.audits.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    store
        .directives
        .sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(store)
}

pub fn save_quality_store_to(path: &Path, store: &QualityStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("품질 평가 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("품질 평가 데이터 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("품질 평가 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("품질 평가 파일 저장 실패: {}", e))
}

fn sanitize_audit(mut audit: QualityAudit) -> Result<QualityAudit, String> {
    audit.id = audit.id.trim().to_string();
    if audit.id.is_empty() {
        return Err("INVALID_INPUT|품질 평가 ID가 비어 있습니다.".to_string());
    }
    audit.channel = normalize_channel(&audit.channel).to_string();
    audit.platform = normalize_platform(&audit.platform).to_string();
    audit.business_id = normalize_business_id(audit.business_id.as_deref());
    audit.profile_id = normalize_business_id(audit.profile_id.as_deref());
    audit.source_id = normalize_business_id(audit.source_id.as_deref());
    audit.url = audit.url.trim().to_string();
    audit.title = audit.title.trim().to_string();
    audit.content_excerpt = audit.content_excerpt.trim().to_string();
    if audit.source_kind.trim().is_empty() {
        audit.source_kind = "manual_url".to_string();
    } else {
        audit.source_kind = audit.source_kind.trim().to_string();
    }
    let status = audit.conversion_feedback.status.trim().to_ascii_lowercase();
    audit.conversion_feedback.status = match status.as_str() {
        "pending" | "yes" | "no" => status,
        _ => "unasked".to_string(),
    };
    audit.conversion_feedback.note = audit.conversion_feedback.note.trim().to_string();
    let now = now_epoch_ms();
    if audit.created_at == 0 {
        audit.created_at = if audit.updated_at > 0 {
            audit.updated_at
        } else {
            now
        };
    }
    if audit.updated_at == 0 {
        audit.updated_at = now;
    }
    Ok(audit)
}

pub fn upsert_audit_in(path: &Path, incoming: QualityAudit) -> Result<QualityAudit, String> {
    let mut incoming = sanitize_audit(incoming)?;
    let mut store = load_quality_store_from(path)?;
    if let Some(existing) = store.audits.iter_mut().find(|a| a.id == incoming.id) {
        incoming.created_at = existing.created_at;
        *existing = incoming.clone();
    } else {
        store.audits.push(incoming.clone());
    }
    store.audits.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_quality_store_to(path, &store)?;
    Ok(incoming)
}

pub fn delete_audit_in(path: &Path, id: &str) -> Result<QualityStore, String> {
    let mut store = load_quality_store_from(path)?;
    store.audits.retain(|a| a.id != id);
    save_quality_store_to(path, &store)?;
    Ok(store)
}

fn sanitize_directive(mut d: QualityDirective) -> Result<QualityDirective, String> {
    d.id = d.id.trim().to_string();
    if d.id.is_empty() {
        return Err("INVALID_INPUT|지침 ID가 비어 있습니다.".to_string());
    }
    d.rule_text = d.rule_text.trim().to_string();
    if d.rule_text.is_empty() {
        return Err("INVALID_INPUT|개선 지침 내용을 입력해 주세요.".to_string());
    }
    d.business_id = normalize_business_id(d.business_id.as_deref());
    d.channel = normalize_channel(&d.channel).to_string();
    d.category = normalize_category(&d.category).to_string();
    d.reason = d.reason.trim().to_string();
    d.source_audit_id = normalize_business_id(d.source_audit_id.as_deref());
    let now = now_epoch_ms();
    if d.created_at == 0 {
        d.created_at = if d.updated_at > 0 { d.updated_at } else { now };
    }
    if d.updated_at == 0 {
        d.updated_at = now;
    }
    Ok(d)
}

pub fn upsert_directive_in(
    path: &Path,
    incoming: QualityDirective,
) -> Result<QualityStore, String> {
    let mut incoming = sanitize_directive(incoming)?;
    let mut store = load_quality_store_from(path)?;
    let norm_key = normalize_rule_key(&incoming.rule_text);

    if let Some(existing) = store.directives.iter_mut().find(|d| d.id == incoming.id) {
        incoming.created_at = existing.created_at;
        *existing = incoming;
    } else if let Some(dup) = store.directives.iter_mut().find(|d| {
        d.business_id == incoming.business_id
            && d.channel == incoming.channel
            && normalize_rule_key(&d.rule_text) == norm_key
    }) {
        dup.category = incoming.category;
        if !incoming.reason.is_empty() {
            dup.reason = incoming.reason;
        }
        dup.active = incoming.active;
        dup.updated_at = incoming.updated_at;
        if incoming.source_audit_id.is_some() {
            dup.source_audit_id = incoming.source_audit_id;
        }
    } else {
        store.directives.push(incoming);
    }

    store
        .directives
        .sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_quality_store_to(path, &store)?;
    Ok(store)
}

pub fn toggle_directive_in(
    path: &Path,
    id: &str,
    active: bool,
) -> Result<QualityStore, String> {
    let mut store = load_quality_store_from(path)?;
    let target = store
        .directives
        .iter_mut()
        .find(|d| d.id == id)
        .ok_or_else(|| format!("개선 지침을 찾지 못했습니다: {}", id))?;
    target.active = active;
    target.updated_at = now_epoch_ms();
    store
        .directives
        .sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_quality_store_to(path, &store)?;
    Ok(store)
}

pub fn delete_directive_in(path: &Path, id: &str) -> Result<QualityStore, String> {
    let mut store = load_quality_store_from(path)?;
    store.directives.retain(|d| d.id != id);
    save_quality_store_to(path, &store)?;
    Ok(store)
}

pub fn apply_suggested_directives_in(
    path: &Path,
    audit_id: &str,
    business_id: Option<&str>,
    channel: &str,
    items: &[SuggestedDirective],
) -> Result<QualityStore, String> {
    let mut store = load_quality_store_from(path)?;
    let norm_biz = normalize_business_id(business_id);
    let norm_ch = normalize_channel(channel).to_string();
    let base_ms = now_epoch_ms();

    for (idx, item) in items.iter().enumerate() {
        let rule_text = item.rule_text.trim().to_string();
        if rule_text.is_empty() {
            continue;
        }
        let norm_key = normalize_rule_key(&rule_text);
        if let Some(dup) = store.directives.iter_mut().find(|d| {
            d.business_id == norm_biz
                && d.channel == norm_ch
                && normalize_rule_key(&d.rule_text) == norm_key
        }) {
            dup.active = true;
            dup.updated_at = base_ms + idx as i64;
            if !item.reason.trim().is_empty() {
                dup.reason = item.reason.trim().to_string();
            }
            continue;
        }
        store.directives.push(QualityDirective {
            id: format!("qdir_{}_{}", base_ms, idx),
            business_id: norm_biz.clone(),
            channel: norm_ch.clone(),
            category: normalize_category(&item.category).to_string(),
            rule_text,
            reason: item.reason.trim().to_string(),
            source_audit_id: Some(audit_id.to_string()),
            active: true,
            created_at: base_ms + idx as i64,
            updated_at: base_ms + idx as i64,
        });
    }

    store
        .directives
        .sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_quality_store_to(path, &store)?;
    Ok(store)
}

pub fn active_directive_lines_for(
    directives: &[QualityDirective],
    business_id: Option<&str>,
    channel: &str,
) -> Vec<String> {
    let norm_biz = normalize_business_id(business_id);
    let norm_ch = normalize_channel(channel);
    let mut matching: Vec<&QualityDirective> = directives
        .iter()
        .filter(|d| d.active && d.channel == norm_ch && d.business_id == norm_biz)
        .collect();
    matching.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));

    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for d in matching {
        let rule = d.rule_text.trim();
        if rule.is_empty() {
            continue;
        }
        if seen.insert(normalize_rule_key(rule)) {
            lines.push(format!("[{}] {}", category_label_ko(&d.category), rule));
            if lines.len() >= MAX_ACTIVE_DIRECTIVES_PER_SCOPE {
                break;
            }
        }
    }
    lines
}

pub fn load_active_directive_lines(
    path: &Path,
    business_id: Option<&str>,
    channel: &str,
) -> Vec<String> {
    match load_quality_store_from(path) {
        Ok(store) => active_directive_lines_for(&store.directives, business_id, channel),
        Err(_) => Vec::new(),
    }
}

// ---------- Pure Parsing & URL Helpers ----------

pub fn detect_platform_from_url(raw_url: &str) -> (&'static str, &'static str) {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return ("other", "blog");
    };
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host.contains("naver.com") {
        ("naver", "blog")
    } else if host.contains("tistory.com") {
        ("tistory", "blog")
    } else if host.contains("instagram.com") {
        ("instagram", "sns")
    } else if host.contains("facebook.com") || host.contains("fb.com") {
        ("facebook", "sns")
    } else if host.contains("threads.net") || host.contains("threads.com") {
        ("threads", "sns")
    } else if host.contains("youtube.com") || host.contains("youtu.be") {
        ("youtube", "sns")
    } else if host.contains("tiktok.com") {
        ("tiktok", "sns")
    } else if host.contains("tv.naver.com") || host.contains("creator.naver.com") {
        ("naver_tv", "sns")
    } else {
        ("other", "sns")
    }
}

pub fn to_naver_mobile_url(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !host.ends_with("blog.naver.com") {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|seg| !seg.is_empty()).collect())
        .unwrap_or_default();

    if segments.len() >= 2 && segments[1].chars().all(|c| c.is_ascii_digit()) {
        return Some(format!(
            "https://m.blog.naver.com/{}/{}",
            segments[0], segments[1]
        ));
    }

    let mut blog_id = None;
    let mut log_no = None;
    for (k, v) in parsed.query_pairs() {
        if k == "blogId" && !v.trim().is_empty() {
            blog_id = Some(v.trim().to_string());
        } else if k == "logNo" && v.trim().chars().all(|c| c.is_ascii_digit()) {
            log_no = Some(v.trim().to_string());
        }
    }
    if let (Some(bid), Some(lno)) = (blog_id, log_no) {
        return Some(format!("https://m.blog.naver.com/{}/{}", bid, lno));
    }
    None
}

pub fn parse_human_count(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let mut num_buf = String::new();
            let mut j = i;
            let mut has_dot = false;
            while j < chars.len() {
                let c = chars[j];
                if c.is_ascii_digit() {
                    num_buf.push(c);
                    j += 1;
                } else if c == ',' {
                    j += 1;
                } else if c == '.' && !has_dot {
                    has_dot = true;
                    num_buf.push(c);
                    j += 1;
                } else {
                    break;
                }
            }
            if let Ok(val) = num_buf.parse::<f64>() {
                let tail: String = chars[j..].iter().collect();
                let tail_trimmed = tail.trim_start();
                let multiplier = if tail_trimmed.starts_with('만') {
                    10_000.0
                } else if tail_trimmed.starts_with('천') {
                    1_000.0
                } else if tail_trimmed.starts_with('억') {
                    100_000_000.0
                } else if tail_trimmed.starts_with('k') {
                    1_000.0
                } else if tail_trimmed.starts_with('m') {
                    1_000_000.0
                } else {
                    1.0
                };
                let scaled = (val * multiplier).round();
                if scaled.is_finite() && scaled >= 0.0 {
                    return Some(scaled as u64);
                }
            }
        }
        i += 1;
    }
    None
}

fn extract_count_before_keyword(text: &str, keyword: &str) -> Option<u64> {
    let lower = text.to_ascii_lowercase();
    let kw_lower = keyword.to_ascii_lowercase();
    let mut search_start = 0usize;
    while let Some(pos) = lower[search_start..].find(&kw_lower) {
        let abs = search_start + pos;
        let prefix = &text[..abs];
        let token = prefix
            .split(|c: char| c.is_whitespace() || matches!(c, '·' | '-' | ':' | '|' | '/'))
            .map(|s| s.trim_matches(','))
            .filter(|s| !s.is_empty())
            .last();
        if let Some(tok) = token {
            if let Some(n) = parse_human_count(tok) {
                return Some(n);
            }
        }
        search_start = abs + kw_lower.len();
    }
    None
}

fn extract_count_after_keyword(text: &str, keyword: &str) -> Option<u64> {
    let lower = text.to_ascii_lowercase();
    let kw_lower = keyword.to_ascii_lowercase();
    let pos = lower.find(&kw_lower)?;
    let after = text[pos + kw_lower.len()..].trim_start_matches(|c: char| {
        c.is_whitespace() || matches!(c, ':' | '·' | '-')
    });
    let tok = after.split_whitespace().next()?;
    parse_human_count(tok)
}

pub fn parse_og_engagement_counts(text: &str) -> (Option<u64>, Option<u64>, Option<u64>) {
    let likes = extract_count_after_keyword(text, "좋아요")
        .or_else(|| extract_count_before_keyword(text, "likes"))
        .or_else(|| extract_count_before_keyword(text, "like"));
    let comments = extract_count_after_keyword(text, "댓글")
        .or_else(|| extract_count_before_keyword(text, "comments"))
        .or_else(|| extract_count_before_keyword(text, "comment"));
    let views = extract_count_after_keyword(text, "조회수")
        .or_else(|| extract_count_after_keyword(text, "조회"))
        .or_else(|| extract_count_before_keyword(text, "views"))
        .or_else(|| extract_count_before_keyword(text, "plays"));
    (likes, comments, views)
}

pub fn strip_html_to_excerpt(html: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(html.len().min(max_chars * 2));
    let mut in_tag = false;
    let mut prev_space = true;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            '>' => in_tag = false,
            _ if !in_tag => {
                if ch.is_whitespace() {
                    if !prev_space {
                        out.push(' ');
                        prev_space = true;
                    }
                } else {
                    out.push(ch);
                    prev_space = false;
                }
            }
            _ => {}
        }
        if out.chars().count() >= max_chars + 16 {
            break;
        }
    }
    let cleaned = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let truncated: String = trimmed.chars().take(max_chars).collect();
        format!("{}…", truncated.trim_end())
    }
}

pub fn compute_elapsed_days(published_at_ms: Option<i64>, now_ms: i64) -> Option<i64> {
    let pub_ms = published_at_ms?;
    if pub_ms <= 0 || now_ms < pub_ms {
        return None;
    }
    Some((now_ms - pub_ms) / 86_400_000)
}

// ---------- CDP Scraper ----------

fn cdp_extraction_script(platform: &str) -> String {
    let escaped_plat = serde_json::to_string(platform).unwrap_or_else(|_| "\"other\"".to_string());
    let tpl = r##"(() => {
  const platform = __PLATFORM__;
  const notes = [];
  const href = location.href || "";
  const pathname = location.pathname || "";
  const bodyText = (document.body && document.body.innerText) ? document.body.innerText : "";
  const meta = (sel) => document.querySelector(sel)?.getAttribute("content")?.trim() || "";
  const txt = (sel) => document.querySelector(sel)?.innerText?.trim() || "";
  const cleanExcerpt = (s) => (s || "").replace(/\s+/g, " ").trim().slice(0, 900);

  let needsLogin = false;
  if (platform === "instagram" && (pathname.includes("/accounts/login") || pathname.includes("/challenge"))) {
    needsLogin = true;
    notes.push("인스타그램 로그인이 필요합니다. '전용 Chrome 열기(로그인)'로 로그인한 뒤 다시 수집하거나 수치를 직접 입력해 주세요.");
  } else if (platform === "naver" && href.includes("nid.naver.com")) {
    needsLogin = true;
    notes.push("네이버 로그인이 필요합니다. 전용 Chrome에서 로그인 후 다시 수집해 주세요.");
  }

  let title = meta('meta[property="og:title"]') || document.title || "";
  let ogDesc = meta('meta[property="og:description"]') || meta('meta[name="description"]');
  let excerpt = "";
  let publishedRaw = meta('meta[property="article:published_time"]') || meta('meta[name="pubdate"]') || document.querySelector("time")?.getAttribute("datetime") || "";
  let viewsRaw = "";
  let likesRaw = "";
  let commentsRaw = "";
  let savesRaw = "";
  let sharesRaw = "";

  if (platform === "naver") {
    title = txt(".se-title-text") || txt(".pcol1") || title;
    const bodyEl = document.querySelector(".se-main-container") || document.querySelector("#viewTypeSelector") || document.querySelector("#postViewArea");
    excerpt = cleanExcerpt(bodyEl ? bodyEl.innerText : ogDesc);
    likesRaw = txt("em.u_cnt._count") || txt(".u_likeit_list_count") || txt(".sympathy_cnt");
    commentsRaw = txt(".btn_comment em") || txt("#commentCount") || txt("._commentCount");
    if (!publishedRaw) {
      publishedRaw = txt(".blog_date") || txt(".se_publishDate") || txt(".date");
    }
    if (!viewsRaw) {
      notes.push("네이버 블로그는 개별 글 페이지에 조회수를 공개하지 않아 좋아요·댓글·본문만 자동 수집됩니다. 조회수는 네이버 블로그 통계에서 확인 후 직접 입력해 주세요.");
    }
  } else if (platform === "tistory") {
    title = txt("h1") || txt(".title_view") || txt(".entry-title") || title;
    const bodyEl = document.querySelector(".tt_article_useless_p_margin") || document.querySelector(".entry-content") || document.querySelector("article") || document.querySelector("main");
    excerpt = cleanExcerpt(bodyEl ? bodyEl.innerText : ogDesc);
    likesRaw = txt(".uoc-count") || txt(".like_cnt") || txt("[data-like-count]");
    commentsRaw = txt('[class*="comment"] .cnt') || txt("#commentCount") || txt(".comment-count");
    if (!publishedRaw) {
      publishedRaw = txt(".date") || txt(".published") || txt("time");
    }
    notes.push("티스토리 공개 페이지에서 조회수가 노출되지 않으면 티스토리 관리 통계의 조회수를 직접 입력해 주세요.");
  } else if (platform === "instagram") {
    const art = document.querySelector("article") || document.querySelector("main");
    const cap = txt("h1") || txt("article ul li span") || ogDesc;
    excerpt = cleanExcerpt(cap || (art ? art.innerText : ""));
    const ariaEls = Array.from(document.querySelectorAll("[aria-label], span, a, button"));
    for (const el of ariaEls) {
      const t = ((el.getAttribute("aria-label") || "") + " " + (el.innerText || "")).trim();
      if (!t || t.length > 80) continue;
      if (!likesRaw && /(좋아요|likes?)/i.test(t) && /\d/.test(t)) likesRaw = t;
      if (!commentsRaw && /(댓글|comments?)/i.test(t) && /\d/.test(t)) commentsRaw = t;
      if (!viewsRaw && /(조회|재생|views?|plays?)/i.test(t) && /\d/.test(t)) viewsRaw = t;
      if (!savesRaw && /(저장|saves?)/i.test(t) && /\d/.test(t)) savesRaw = t;
    }
    if (!needsLogin && !viewsRaw) {
      notes.push("인스타그램 웹 게시물은 좋아요·댓글 위주로 노출되며, 일반 피드 게시물 조회수/저장수는 인스타그램 앱 인사이트를 확인해 직접 입력해 주세요.");
    }
  } else {
    const mainEl = document.querySelector("article") || document.querySelector("main");
    excerpt = cleanExcerpt(mainEl ? mainEl.innerText : (ogDesc || bodyText));
  }

  let publishedAtMs = null;
  if (publishedRaw) {
    const normDate = publishedRaw.replace(/\./g, "-").replace(/-\s*$/, "").trim();
    const parsed = Date.parse(publishedRaw) || Date.parse(normDate);
    if (Number.isFinite(parsed) && parsed > 0) {
      publishedAtMs = Math.round(parsed);
    }
  }

  return {
    finalUrl: href,
    title: title.slice(0, 200),
    ogDesc: ogDesc.slice(0, 500),
    excerpt,
    publishedAtMs,
    viewsRaw,
    likesRaw,
    commentsRaw,
    savesRaw,
    sharesRaw,
    needsLogin,
    notes
  };
})()"##;
    tpl.replace("__PLATFORM__", &escaped_plat)
}

pub async fn collect_metrics_on_port(
    port: u16,
    raw_url: &str,
    platform_hint: Option<&str>,
) -> Result<CollectMetricsResult, String> {
    let validated_url = crate::validate_external_url(raw_url)?;
    let (detected_platform, detected_channel) = detect_platform_from_url(&validated_url);
    let platform = platform_hint
        .map(normalize_platform)
        .filter(|p| *p != "other")
        .unwrap_or(detected_platform);
    let channel = match platform {
        "naver" | "tistory" => "blog",
        "instagram" | "threads" | "cardnews" => "sns",
        _ => detected_channel,
    };

    let navigate_url = if platform == "naver" {
        to_naver_mobile_url(&validated_url).unwrap_or_else(|| validated_url.clone())
    } else {
        validated_url.clone()
    };

    let tab = cdp::new_tab(port, &navigate_url).await?;
    let tab_id = tab.id.clone();

    let scrape_res = async {
        let ws_url = tab
            .web_socket_debugger_url
            .ok_or_else(|| "수집 탭의 WebSocket URL을 얻지 못했습니다.".to_string())?;
        let mut session = CdpSession::connect(&ws_url).await?;

        for _ in 0..30 {
            if let Ok(ready) = session
                .eval("document.readyState === 'complete'", None)
                .await
            {
                if ready.as_bool() == Some(true) {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        // Allow SPA/hydration frameworks (Naver SmartEditor / Instagram) a short settle window.
        tokio::time::sleep(Duration::from_millis(900)).await;

        let script = cdp_extraction_script(platform);
        session.eval(&script, None).await
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    let payload = scrape_res?;

    let get_str = |k: &str| {
        payload
            .get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };

    let og_desc = get_str("ogDesc").unwrap_or_default();
    let (og_likes, og_comments, og_views) = parse_og_engagement_counts(&og_desc);

    let views = get_str("viewsRaw")
        .and_then(|s| parse_human_count(&s))
        .or(og_views);
    let likes = get_str("likesRaw")
        .and_then(|s| parse_human_count(&s))
        .or(og_likes);
    let comments = get_str("commentsRaw")
        .and_then(|s| parse_human_count(&s))
        .or(og_comments);
    let saves = get_str("savesRaw").and_then(|s| parse_human_count(&s));
    let shares = get_str("sharesRaw").and_then(|s| parse_human_count(&s));

    let notes = payload
        .get("notes")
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

    let needs_login = payload
        .get("needsLogin")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Ok(CollectMetricsResult {
        url: validated_url,
        platform: platform.to_string(),
        channel: channel.to_string(),
        title: get_str("title"),
        content_excerpt: get_str("excerpt"),
        published_at: payload.get("publishedAtMs").and_then(Value::as_i64),
        metrics: EngagementMetrics {
            views,
            likes,
            comments,
            saves,
            shares,
            source: "cdp".to_string(),
            collected_at: now_epoch_ms(),
            notes,
        },
        needs_login,
    })
}

// ---------- AI Holistic Quality Evaluation ----------

fn fmt_opt_u64(v: Option<u64>) -> String {
    v.map(|n| n.to_string())
        .unwrap_or_else(|| "미수집/미입력".to_string())
}

pub fn build_quality_eval_prompt(
    audit: &QualityAudit,
    biz: Option<&BusinessProfile>,
    recent_history: &[QualityAudit],
    now_ms: i64,
) -> String {
    let channel = normalize_channel(&audit.channel);
    let channel_ko = if channel == "sns" {
        "SNS (인스타그램/스레드/카드뉴스)"
    } else {
        "블로그 (네이버/티스토리)"
    };
    let elapsed_days = compute_elapsed_days(audit.published_at, now_ms)
        .map(|d| format!("발행 후 {}일 경과", d))
        .unwrap_or_else(|| "발행일 미상".to_string());

    let mut p = String::new();
    p.push_str("당신은 블로그와 SNS 콘텐츠 성과를 진단하고 다음 제작에 바로 적용할 구체적 개선 지침을 도출하는 실전 마케팅 디렉터입니다.\n");
    p.push_str("고정된 절대 숫자 임계값에 기계적으로 의존하지 말고, 업종·채널 특성·발행 경과일·본문/제목 내용·과거 이력을 종합적으로 판단하세요.\n\n");

    p.push_str("[평가 대상 게시물]\n");
    p.push_str(&format!("- 채널: {} ({})\n", channel_ko, audit.platform));
    p.push_str(&format!("- 경과 기간: {}\n", elapsed_days));
    if !audit.url.trim().is_empty() {
        p.push_str(&format!("- 게시물 URL: {}\n", audit.url.trim()));
    }
    p.push_str(&format!(
        "- 제목: {}\n",
        if audit.title.trim().is_empty() {
            "(제목 없음)"
        } else {
            audit.title.trim()
        }
    ));
    if !audit.content_excerpt.trim().is_empty() {
        let excerpt: String = audit.content_excerpt.trim().chars().take(1200).collect();
        p.push_str(&format!("- 본문/캡션 요약:\n{}\n", excerpt));
    }

    p.push_str("\n[수집·입력된 성과 지표]\n");
    p.push_str(&format!("- 조회수(Views): {}\n", fmt_opt_u64(audit.metrics.views)));
    p.push_str(&format!("- 좋아요/공감(Likes): {}\n", fmt_opt_u64(audit.metrics.likes)));
    p.push_str(&format!("- 댓글(Comments): {}\n", fmt_opt_u64(audit.metrics.comments)));
    p.push_str(&format!("- 저장(Saves): {}\n", fmt_opt_u64(audit.metrics.saves)));
    p.push_str(&format!("- 공유(Shares): {}\n", fmt_opt_u64(audit.metrics.shares)));

    if let Some(b) = biz {
        p.push_str("\n[업체 정보]\n");
        p.push_str(&format!("- 업체명: {}\n", b.name.trim()));
        if !b.category.trim().is_empty() {
            p.push_str(&format!("- 업종: {}\n", b.category.trim()));
        }
        if !b.description.trim().is_empty() {
            let desc: String = b.description.trim().chars().take(600).collect();
            p.push_str(&format!("- 소개: {}\n", desc));
        }
    }

    if !recent_history.is_empty() {
        p.push_str("\n[같은 업체·채널의 최근 평가 기록 참고]\n");
        for prev in recent_history.iter().take(5) {
            if prev.id == audit.id {
                continue;
            }
            let prev_verdict = prev
                .diagnosis
                .as_ref()
                .map(|d| d.verdict_code.as_str())
                .unwrap_or("-");
            p.push_str(&format!(
                "- 제목: {} | 조회:{} / 좋아요:{} / 댓글:{} / 저장:{} | 판정:{}\n",
                prev.title.trim(),
                fmt_opt_u64(prev.metrics.views),
                fmt_opt_u64(prev.metrics.likes),
                fmt_opt_u64(prev.metrics.comments),
                fmt_opt_u64(prev.metrics.saves),
                prev_verdict
            ));
        }
    }

    let fb_status = audit.conversion_feedback.status.trim();
    p.push_str("\n[평가 분기 및 판정 규칙]\n");
    if fb_status == "yes" {
        p.push_str("사용자가 문의전환 확인 질문에 '예 (실제 문의전환이 잘 됨)'이라고 답했습니다.\n");
        if !audit.conversion_feedback.note.trim().is_empty() {
            p.push_str(&format!("- 사용자 메모: {}\n", audit.conversion_feedback.note.trim()));
        }
        p.push_str("- verdict_code는 반드시 \"good_keep\"으로 설정하세요.\n");
        p.push_str("- 이 게시물이 조회수·반응·실제 문의전환까지 성공한 핵심 강점을 분석하고, 다음 콘텐츠에서도 유지할 지침(category=\"keep_strength\")을 2~4개 도출하세요.\n");
    } else if fb_status == "no" {
        p.push_str("조회수와 소셜 반응은 양호하지만, 사용자가 문의전환 확인 질문에 '아니요 (실제 문의전환이 부족함)'라고 답했습니다.\n");
        if !audit.conversion_feedback.note.trim().is_empty() {
            p.push_str(&format!("- 사용자 메모: {}\n", audit.conversion_feedback.note.trim()));
        }
        p.push_str("- verdict_code는 반드시 \"improve_conversion\"으로 설정하세요.\n");
        p.push_str("- 관심과 반응은 얻었으나 실제 문의/예약/구매로 이어지지 않는 원인(CTA 부재, 신뢰/가격/혜택 정보 부족, 행동 유도 약함 등)을 진단하세요.\n");
        p.push_str("- suggested_directives에는 category=\"conversion_cta\" 또는 \"event_promo\" 중심으로 다음 글·카드뉴스에 바로 주입할 실행 지침 2~4개를 작성하세요.\n");
        p.push_str("- event_ideas 배열에는 전환율을 끌어올릴 수 있는 구체적인 이벤트/프로모션/혜택형 게시물 기획 아이디어 2~3개를 반드시 작성하세요.\n");
    } else {
        p.push_str("아직 문의전환 여부를 확인하지 않은 초기 평가 단계입니다. 아래 4가지 중 가장 타당한 verdict_code 하나를 선택하세요:\n");
        p.push_str("1) \"low_views\": 조회수(노출·유입) 자체가 경과일/업종 대비 작음 -> 썸네일(표지) 시선 집중, 더 직관적이거나 호기심·자극이 있는 제목/후킹으로 개선. (suggested_directives category=\"title_thumbnail\")\n");
        p.push_str("2) \"low_engagement\": 조회수는 괜찮은데 좋아요·댓글·저장·공유 등 소셜 반응이 작음 -> 본문 구조, 정보 밀도, 공감 포인트, 저장하고 싶은 체크리스트 등 콘텐츠 품질 재고. (suggested_directives category=\"content_quality\")\n");
        p.push_str("3) \"ask_conversion\": 조회수와 소셜 반응이 모두 양호함 -> 실제 문의전환이 잘 되는지 사용자에게 반드시 확인해야 함. conversion_question에 \"조회수와 반응이 모두 좋습니다. 실제 문의전환이 많이 되나요?\" 형태로 질문을 넣으세요.\n");
        p.push_str("4) \"insufficient_data\": 조회수·반응 수치가 전혀 입력/수집되지 않아 성과 판정이 불가능함 -> 제목/본문 사전 피드백과 수치 입력 안내를 제공.\n");
    }

    p.push_str(
        r#"
중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 절대 호출하지 말고 아래 JSON 객체 1개만 출력하세요.

출력 JSON 스키마:
{
  "verdict_code": "low_views | low_engagement | ask_conversion | good_keep | improve_conversion | insufficient_data",
  "verdict_label": "짧은 한국어 판정 요약 (예: 노출·클릭 개선 필요)",
  "score": 0,
  "summary": "2~3문장의 종합 진단 요약",
  "problems": ["구체적 문제점 1", "구체적 문제점 2"],
  "improvements": ["구체적 개선 방향 1", "구체적 개선 방향 2"],
  "suggested_directives": [
    {
      "category": "title_thumbnail | content_quality | conversion_cta | event_promo | keep_strength",
      "rule_text": "다음 AI 콘텐츠 생성 프롬프트에 바로 주입할 1문장 명령형 지침",
      "reason": "이 지침이 필요한 근거 1문장"
    }
  ],
  "event_ideas": ["전환 부족 시 이벤트/혜택성 게시물 기획안 (해당 시 2~3개, 아니면 빈 배열)"],
  "conversion_question": "verdict_code가 ask_conversion일 때만 사용자에게 묻는 질문 문자열, 그 외 null"
}
"#,
    );
    p
}

pub fn parse_quality_diagnosis_json(raw: &str, evaluated_at: i64) -> Result<QualityDiagnosis, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|품질 분석 AI 응답이 비어 있습니다.".to_string());
    }
    let outer = extract_json_object(trimmed)
        .ok_or_else(|| "PARSE_ERROR|품질 분석 응답에서 JSON을 찾지 못했습니다.".to_string())?;

    let inner_text = if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(outer) {
        if let Some(err) = env.error {
            return Err(classify_cli_failure(None, &err.to_string(), ""));
        }
        if env.status.as_deref() == Some("ERROR") && env.response.is_none() {
            return Err(classify_cli_failure(None, outer, ""));
        }
        env.response.unwrap_or_else(|| outer.to_string())
    } else {
        outer.to_string()
    };

    let stripped = strip_code_fences(inner_text.trim());
    let json_slice = extract_json_object(stripped)
        .ok_or_else(|| "PARSE_ERROR|품질 분석 내부 JSON을 찾지 못했습니다.".to_string())?;
    let val: Value = serde_json::from_str(json_slice)
        .map_err(|e| format!("PARSE_ERROR|품질 분석 JSON 파싱 실패: {}", e))?;

    let raw_code = val
        .get("verdict_code")
        .and_then(Value::as_str)
        .unwrap_or("insufficient_data")
        .trim()
        .to_ascii_lowercase();
    let verdict_code = match raw_code.as_str() {
        "low_views"
        | "low_engagement"
        | "ask_conversion"
        | "good_keep"
        | "improve_conversion"
        | "insufficient_data" => raw_code,
        _ => "insufficient_data".to_string(),
    };

    let verdict_label = val
        .get("verdict_label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_verdict_label(&verdict_code))
        .to_string();

    let score = val
        .get("score")
        .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
        .unwrap_or(60)
        .min(100) as u8;

    let summary = val
        .get("summary")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let collect_strings = |key: &str| -> Vec<String> {
        val.get(key)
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

    let suggested_directives = val
        .get("suggested_directives")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let rule_text = item
                        .get("rule_text")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    if rule_text.is_empty() {
                        return None;
                    }
                    let category = item
                        .get("category")
                        .and_then(Value::as_str)
                        .map(normalize_category)
                        .unwrap_or("custom")
                        .to_string();
                    let reason = item
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    Some(SuggestedDirective {
                        category,
                        rule_text,
                        reason,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut conversion_question = val
        .get("conversion_question")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if verdict_code == "ask_conversion" && conversion_question.is_none() {
        conversion_question = Some(
            "조회수와 소셜 반응이 모두 양호합니다. 실제 문의전환이 많이 되나요?".to_string(),
        );
    }

    Ok(QualityDiagnosis {
        verdict_code,
        verdict_label,
        score,
        summary,
        problems: collect_strings("problems"),
        improvements: collect_strings("improvements"),
        suggested_directives,
        event_ideas: collect_strings("event_ideas"),
        conversion_question,
        evaluated_at,
    })
}

pub async fn evaluate_quality_with_ai(
    agy_path: &str,
    audit: &QualityAudit,
    biz: Option<&BusinessProfile>,
    recent_history: &[QualityAudit],
    model: Option<&str>,
) -> Result<QualityDiagnosis, String> {
    let now = now_epoch_ms();
    let prompt = build_quality_eval_prompt(audit, biz, recent_history, now);
    let args = build_cli_args(&prompt, model);
    let stdout = run_agy_print_command(
        agy_path,
        &args,
        &std::env::temp_dir(),
        AGY_EVAL_TIMEOUT_SECS,
        "TIMEOUT|품질 평가 AI 응답 시간이 초과되었습니다 (120초). 잠시 후 다시 시도해 주세요.",
    )
    .await?;
    parse_quality_diagnosis_json(&stdout, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_store_crud_dedup_and_active_directive_scoping() {
        let dir = std::env::temp_dir().join(format!("bp_quality_test_{}", now_epoch_ms()));
        let path = dir.join("quality_store.json");

        assert!(load_quality_store_from(&path).unwrap().audits.is_empty());

        let audit = QualityAudit {
            id: "qa_1".to_string(),
            channel: "SNS".to_string(),
            platform: "Instagram".to_string(),
            business_id: Some(" biz_a ".to_string()),
            url: "https://www.instagram.com/p/abc/".to_string(),
            title: "연남동 카페 신메뉴".to_string(),
            updated_at: 100,
            ..Default::default()
        };
        let saved = upsert_audit_in(&path, audit).unwrap();
        assert_eq!(saved.channel, "sns");
        assert_eq!(saved.platform, "instagram");
        assert_eq!(saved.business_id.as_deref(), Some("biz_a"));

        apply_suggested_directives_in(
            &path,
            "qa_1",
            Some("biz_a"),
            "sns",
            &[
                SuggestedDirective {
                    category: "title_thumbnail".to_string(),
                    rule_text: "첫 장 표지에 핵심 혜택 숫자를 크게 배치하세요.".to_string(),
                    reason: "조회수 개선".to_string(),
                },
                SuggestedDirective {
                    category: "title_thumbnail".to_string(),
                    rule_text: "첫 장  표지에  핵심 혜택 숫자를 크게 배치하세요.".to_string(),
                    reason: "중복 테스트".to_string(),
                },
            ],
        )
        .unwrap();

        let store = load_quality_store_from(&path).unwrap();
        assert_eq!(store.directives.len(), 1);

        // Add 9 more distinct directives for biz_a + sns to verify 8-item cap & scope isolation
        let future_base = now_epoch_ms() + 10_000;
        for i in 0..9 {
            upsert_directive_in(
                &path,
                QualityDirective {
                    id: format!("d_{}", i),
                    business_id: Some("biz_a".to_string()),
                    channel: "sns".to_string(),
                    category: "conversion_cta".to_string(),
                    rule_text: format!("전환 지침 {}", i),
                    reason: String::new(),
                    source_audit_id: None,
                    active: true,
                    created_at: future_base + i,
                    updated_at: future_base + i,
                },
            )
            .unwrap();
        }
        upsert_directive_in(
            &path,
            QualityDirective {
                id: "d_blog".to_string(),
                business_id: Some("biz_a".to_string()),
                channel: "blog".to_string(),
                category: "content_quality".to_string(),
                rule_text: "블로그 전용 지침".to_string(),
                reason: String::new(),
                source_audit_id: None,
                active: true,
                created_at: 500,
                updated_at: 500,
            },
        )
        .unwrap();

        let sns_lines = load_active_directive_lines(&path, Some("biz_a"), "sns");
        assert_eq!(sns_lines.len(), 8);
        assert!(sns_lines[0].contains("전환 지침 8"));

        let blog_lines = load_active_directive_lines(&path, Some("biz_a"), "blog");
        assert_eq!(blog_lines, vec!["[본문 품질] 블로그 전용 지침".to_string()]);
        assert!(load_active_directive_lines(&path, Some("biz_other"), "sns").is_empty());

        let toggled = toggle_directive_in(&path, "d_blog", false).unwrap();
        assert!(!toggled
            .directives
            .iter()
            .find(|d| d.id == "d_blog")
            .unwrap()
            .active);
        assert!(load_active_directive_lines(&path, Some("biz_a"), "blog").is_empty());

        delete_directive_in(&path, "d_blog").unwrap();
        delete_audit_in(&path, "qa_1").unwrap();
        let final_store = load_quality_store_from(&path).unwrap();
        assert!(final_store.audits.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_human_counts_urls_and_og_engagement() {
        assert_eq!(parse_human_count("1,234"), Some(1234));
        assert_eq!(parse_human_count("좋아요 1.2만개"), Some(12000));
        assert_eq!(parse_human_count("3.5천"), Some(3500));
        assert_eq!(parse_human_count("4.2K views"), Some(4200));
        assert_eq!(parse_human_count("1.1M"), Some(1_100_000));
        assert_eq!(parse_human_count("없음"), None);

        assert_eq!(
            detect_platform_from_url("https://blog.naver.com/myid/223344"),
            ("naver", "blog")
        );
        assert_eq!(
            detect_platform_from_url("https://devlog.tistory.com/42"),
            ("tistory", "blog")
        );
        assert_eq!(
            detect_platform_from_url("https://www.instagram.com/p/C9xyz/"),
            ("instagram", "sns")
        );
        assert_eq!(
            detect_platform_from_url("https://www.threads.net/@user/post/1"),
            ("threads", "sns")
        );

        assert_eq!(
            to_naver_mobile_url("https://blog.naver.com/myid/22334455?from=post").as_deref(),
            Some("https://m.blog.naver.com/myid/22334455")
        );
        assert_eq!(
            to_naver_mobile_url("https://blog.naver.com/PostView.naver?blogId=myid&logNo=9988")
                .as_deref(),
            Some("https://m.blog.naver.com/myid/9988")
        );

        assert_eq!(
            parse_og_engagement_counts("1,240 likes, 38 comments - @cafe on Instagram"),
            (Some(1240), Some(38), None)
        );
        assert_eq!(
            parse_og_engagement_counts("좋아요 450개, 댓글 19개 · 조회수 3.2천"),
            (Some(450), Some(19), Some(3200))
        );
        assert_eq!(
            strip_html_to_excerpt("<h2>제목</h2><p>첫째&nbsp;문단</p><p>둘째</p>", 10),
            "제목 첫째 문단 둘…"
        );
    }

    #[test]
    fn builds_prompts_and_parses_diagnosis_branches() {
        let mut audit = QualityAudit {
            id: "qa_prompt".to_string(),
            channel: "blog".to_string(),
            platform: "naver".to_string(),
            title: "연남동 스페셜티 원두 가이드".to_string(),
            content_excerpt: "산미가 부드러운 원두 고르는 법".to_string(),
            published_at: Some(1_000_000),
            metrics: EngagementMetrics {
                views: Some(1200),
                likes: Some(45),
                comments: Some(12),
                ..Default::default()
            },
            ..Default::default()
        };

        let init_prompt = build_quality_eval_prompt(&audit, None, &[], 1_000_000 + 3 * 86_400_000);
        assert!(init_prompt.contains("발행 후 3일 경과"));
        assert!(init_prompt.contains("ask_conversion"));

        audit.conversion_feedback.status = "no".to_string();
        audit.conversion_feedback.note = "카톡 문의가 0건".to_string();
        let no_prompt = build_quality_eval_prompt(&audit, None, &[], 1_000_000 + 3 * 86_400_000);
        assert!(no_prompt.contains("improve_conversion"));
        assert!(no_prompt.contains("카톡 문의가 0건"));

        let ask_raw = r#"{
          "status": "SUCCESS",
          "response": "```json\n{\"verdict_code\":\"ask_conversion\",\"score\":88,\"summary\":\"반응 우수\",\"problems\":[],\"improvements\":[\"CTA 점검\"],\"suggested_directives\":[],\"event_ideas\":[]}\n```"
        }"#;
        let parsed = parse_quality_diagnosis_json(ask_raw, 1234).unwrap();
        assert_eq!(parsed.verdict_code, "ask_conversion");
        assert_eq!(parsed.score, 88);
        assert!(parsed.conversion_question.is_some());

        let weird_raw = r#"{"verdict_code":"unknown_code","score":150,"summary":"요약"}"#;
        let fallback = parse_quality_diagnosis_json(weird_raw, 5678).unwrap();
        assert_eq!(fallback.verdict_code, "insufficient_data");
        assert_eq!(fallback.score, 100);
    }
}

use crate::business::{load_businesses_from, BusinessProfile};
use crate::cardnews::{
    load_cardnews_config_from, load_decks_from, review_cardnews_consistency, upsert_deck_in,
    CardNewsDeck,
};
use crate::cdp;
use crate::env_check;
use crate::gemini::{
    build_cli_args, classify_cli_failure, extract_json_object, run_agy_print_command,
    strip_code_fences,
};
use crate::platforms::{PublishMode, Visibility};
use crate::quality::{
    self, apply_suggested_directives_in, collect_metrics_on_port, evaluate_quality_with_ai,
    load_quality_store_from, normalize_category, normalize_channel, normalize_platform,
    strip_html_to_excerpt, upsert_audit_in, upsert_directive_in, QualityAudit, QualityDirective,
    SuggestedDirective,
};
use crate::scheduler::{
    self, BlogJobConfig, CardNewsJobConfig, RunningJobInfo, ScheduleActionKind, UploadJobConfig,
};
use crate::trend::{self, TrendAnalyzeRequest, TrendReport};
use crate::{load_posts_from, load_presets_from, set_post_confirmed_in, AppState, SavedPost};
use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const AGY_AGENT_TIMEOUT_SECS: u64 = 140;
const MAX_AGENT_RUNS: usize = 50;
const MAX_AGENT_MESSAGES: usize = 60;
const MAX_AGENT_INBOX: usize = 80;
const AUDIT_COOLDOWN_MS: i64 = 12 * 3_600_000;

fn default_true() -> bool {
    true
}

fn default_autonomy_mode() -> String {
    "approval".to_string()
}

fn default_blog_platform() -> String {
    "naver".to_string()
}

fn default_visibility() -> Visibility {
    Visibility::Public
}

fn default_blog_image_count() -> usize {
    2
}

fn default_image_ref_mode() -> String {
    "auto".to_string()
}

fn default_cardnews_mode() -> String {
    "auto".to_string()
}

fn default_cardnews_spec() -> String {
    "ig_4_5".to_string()
}

fn default_cardnews_slides() -> usize {
    6
}

fn default_trend_refresh_days() -> u32 {
    7
}

fn default_audit_checkpoints_days() -> Vec<u32> {
    vec![3, 7]
}

fn default_min_interval_hours() -> u32 {
    24
}

fn default_max_interval_hours() -> u32 {
    168
}

fn default_preferred_time() -> String {
    "10:00".to_string()
}

fn default_active_weekdays() -> Vec<u8> {
    vec![1, 2, 3, 4, 5]
}

fn default_inbox_status() -> String {
    "open".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentConfig {
    #[serde(default = "default_autonomy_mode")]
    pub autonomy_mode: String,
    #[serde(default = "default_true")]
    pub enable_blog: bool,
    #[serde(default = "default_true")]
    pub enable_cardnews: bool,
    #[serde(default = "default_blog_platform")]
    pub blog_platform: String,
    #[serde(default)]
    pub blog_profile_id: Option<String>,
    #[serde(default)]
    pub blog_url: Option<String>,
    #[serde(default)]
    pub blog_name: Option<String>,
    #[serde(default = "default_visibility")]
    pub blog_visibility: Visibility,
    #[serde(default)]
    pub blog_category: Option<String>,
    #[serde(default = "default_blog_image_count")]
    pub blog_image_count: usize,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default = "default_image_ref_mode")]
    pub image_ref_mode: String,
    #[serde(default = "default_cardnews_mode")]
    pub cardnews_mode_id: String,
    #[serde(default = "default_cardnews_spec")]
    pub cardnews_spec_id: String,
    #[serde(default = "default_cardnews_slides")]
    pub cardnews_slide_count: usize,
    #[serde(default = "default_true")]
    pub cardnews_generate_images: bool,
    #[serde(default = "default_true")]
    pub cardnews_run_consistency_qc: bool,
    #[serde(default = "default_trend_refresh_days")]
    pub trend_refresh_days: u32,
    #[serde(default = "default_audit_checkpoints_days")]
    pub audit_checkpoints_days: Vec<u32>,
    #[serde(default = "default_min_interval_hours")]
    pub min_interval_hours: u32,
    #[serde(default = "default_max_interval_hours")]
    pub max_interval_hours: u32,
    #[serde(default = "default_preferred_time")]
    pub preferred_time: String,
    #[serde(default = "default_active_weekdays")]
    pub active_weekdays: Vec<u8>,
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub brand_voice: String,
    #[serde(default)]
    pub text_model: Option<String>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            autonomy_mode: default_autonomy_mode(),
            enable_blog: true,
            enable_cardnews: true,
            blog_platform: default_blog_platform(),
            blog_profile_id: None,
            blog_url: None,
            blog_name: None,
            blog_visibility: default_visibility(),
            blog_category: None,
            blog_image_count: default_blog_image_count(),
            image_provider: Some("antigravity".to_string()),
            image_model: None,
            image_ref_mode: default_image_ref_mode(),
            cardnews_mode_id: default_cardnews_mode(),
            cardnews_spec_id: default_cardnews_spec(),
            cardnews_slide_count: default_cardnews_slides(),
            cardnews_generate_images: true,
            cardnews_run_consistency_qc: true,
            trend_refresh_days: default_trend_refresh_days(),
            audit_checkpoints_days: default_audit_checkpoints_days(),
            min_interval_hours: default_min_interval_hours(),
            max_interval_hours: default_max_interval_hours(),
            preferred_time: default_preferred_time(),
            active_weekdays: default_active_weekdays(),
            goal: String::new(),
            brand_voice: String::new(),
            text_model: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct TrackedContentItem {
    pub id: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content_excerpt: String,
    #[serde(default)]
    pub published_at: i64,
    #[serde(default = "default_audit_checkpoints_days")]
    pub checkpoints_days: Vec<u32>,
    #[serde(default)]
    pub audited_checkpoints: Vec<u32>,
    #[serde(default)]
    pub last_audit_id: Option<String>,
    #[serde(default)]
    pub last_audited_at: Option<i64>,
    #[serde(default)]
    pub last_verdict_code: Option<String>,
    #[serde(default)]
    pub last_score: Option<u8>,
    #[serde(default)]
    pub last_views: Option<u64>,
    #[serde(default)]
    pub last_likes: Option<u64>,
    #[serde(default)]
    pub last_comments: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentInboxItem {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_inbox_status")]
    pub status: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub post_id: Option<String>,
    #[serde(default)]
    pub deck_id: Option<String>,
    #[serde(default)]
    pub audit_id: Option<String>,
    #[serde(default)]
    pub tracked_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub resolved_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentToolResult {
    pub tool: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub post_id: Option<String>,
    #[serde(default)]
    pub deck_id: Option<String>,
    #[serde(default)]
    pub trend_report_id: Option<String>,
    #[serde(default)]
    pub audit_id: Option<String>,
    #[serde(default)]
    pub inbox_id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub next_run_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentMessage {
    pub id: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub actions_summary: Vec<String>,
    #[serde(default)]
    pub attached_images: Vec<String>,
    #[serde(default)]
    pub tool_results: Vec<AgentToolResult>,
    #[serde(default)]
    pub suggested_followups: Vec<String>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentStepLog {
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentRunRecord {
    pub id: String,
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub started_at: i64,
    #[serde(default)]
    pub finished_at: i64,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub strategy_focus: String,
    #[serde(default)]
    pub trend_report_id: Option<String>,
    #[serde(default)]
    pub created_post_id: Option<String>,
    #[serde(default)]
    pub created_post_title: Option<String>,
    #[serde(default)]
    pub created_deck_id: Option<String>,
    #[serde(default)]
    pub created_deck_title: Option<String>,
    #[serde(default)]
    pub published_url: Option<String>,
    #[serde(default)]
    pub audited_count: usize,
    #[serde(default)]
    pub applied_directives_count: usize,
    #[serde(default)]
    pub next_run_at: Option<i64>,
    #[serde(default)]
    pub next_schedule_reason: String,
    #[serde(default)]
    pub steps: Vec<AgentStepLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ContentAgent {
    pub id: String,
    #[serde(default)]
    pub business_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub config: AgentConfig,
    #[serde(default)]
    pub strategy_summary: String,
    #[serde(default)]
    pub strategy_focus: String,
    #[serde(default)]
    pub pending_requests: Vec<String>,
    #[serde(default)]
    pub last_trend_report_id: Option<String>,
    #[serde(default)]
    pub last_trend_at: Option<i64>,
    #[serde(default)]
    pub last_run_at: Option<i64>,
    #[serde(default)]
    pub next_run_at: Option<i64>,
    #[serde(default)]
    pub next_focus_preview: String,
    #[serde(default)]
    pub next_schedule_reason: String,
    #[serde(default)]
    pub tracked_posts: Vec<TrackedContentItem>,
    #[serde(default)]
    pub inbox: Vec<AgentInboxItem>,
    #[serde(default)]
    pub messages: Vec<AgentMessage>,
    #[serde(default)]
    pub runs: Vec<AgentRunRecord>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentStore {
    #[serde(default)]
    pub agents: Vec<ContentAgent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentProgressPayload {
    pub agent_id: String,
    pub phase: String,
    pub pct: u8,
    pub stage: String,
    pub detail: String,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentStatusSnapshot {
    pub store: AgentStore,
    pub running_agent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentPlannedTask {
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub custom_prompt: String,
    #[serde(default)]
    pub cardnews_mode_id: Option<String>,
    #[serde(default)]
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentNextSchedule {
    #[serde(default)]
    pub recommended_delay_hours: u32,
    #[serde(default)]
    pub recommended_time_hhmm: String,
    #[serde(default)]
    pub next_focus_preview: String,
    #[serde(default)]
    pub schedule_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentCyclePlan {
    #[serde(default)]
    pub situation_diagnosis: String,
    #[serde(default)]
    pub run_fresh_trend: bool,
    #[serde(default)]
    pub trend_seed_prompt: String,
    #[serde(default)]
    pub trend_manual_keywords: Vec<String>,
    #[serde(default)]
    pub strategy_focus: String,
    #[serde(default)]
    pub tasks: Vec<AgentPlannedTask>,
    #[serde(default)]
    pub next_schedule: AgentNextSchedule,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct AgentToolCall {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct AgentChatReply {
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub tool_calls: Vec<AgentToolCall>,
    #[serde(default)]
    pub suggested_followups: Vec<String>,
    #[serde(default)]
    pub add_pending_request: Option<String>,
    #[serde(default)]
    pub update_goal: Option<String>,
    #[serde(default)]
    pub add_directive: Option<SuggestedDirective>,
    #[serde(default)]
    pub directive_channel: Option<String>,
    #[serde(default)]
    pub suggest_run_now: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AuditSweepSummary {
    pub agent_id: String,
    pub audited_count: usize,
    pub applied_directives_count: usize,
    pub new_inbox_count: usize,
    pub warnings: Vec<String>,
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

fn clean_opt(opt: Option<&str>) -> Option<String> {
    opt.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn normalize_autonomy_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "full_auto" => "full_auto".to_string(),
        "draft_auto" => "draft_auto".to_string(),
        _ => "approval".to_string(),
    }
}

pub fn normalize_agent_config(mut cfg: AgentConfig) -> AgentConfig {
    cfg.autonomy_mode = normalize_autonomy_mode(&cfg.autonomy_mode);
    let plat = cfg.blog_platform.trim().to_ascii_lowercase();
    cfg.blog_platform = if plat == "tistory" {
        "tistory".to_string()
    } else {
        "naver".to_string()
    };
    cfg.blog_profile_id = clean_opt(cfg.blog_profile_id.as_deref());
    cfg.blog_url = clean_opt(cfg.blog_url.as_deref());
    cfg.blog_name = clean_opt(cfg.blog_name.as_deref());
    cfg.blog_category = clean_opt(cfg.blog_category.as_deref());
    cfg.blog_image_count = cfg.blog_image_count.min(5);
    cfg.image_provider = clean_opt(cfg.image_provider.as_deref()).or_else(|| Some("antigravity".to_string()));
    cfg.image_model = clean_opt(cfg.image_model.as_deref());
    cfg.image_ref_mode = match cfg.image_ref_mode.trim() {
        "always_img2img" | "txt2img_only" => cfg.image_ref_mode.trim().to_string(),
        _ => "auto".to_string(),
    };
    if cfg.cardnews_mode_id.trim().is_empty() {
        cfg.cardnews_mode_id = "auto".to_string();
    } else {
        cfg.cardnews_mode_id = cfg.cardnews_mode_id.trim().to_string();
    }
    if cfg.cardnews_spec_id.trim().is_empty() {
        cfg.cardnews_spec_id = "ig_4_5".to_string();
    } else {
        cfg.cardnews_spec_id = cfg.cardnews_spec_id.trim().to_string();
    }
    cfg.cardnews_slide_count = cfg.cardnews_slide_count.clamp(3, 10);
    cfg.trend_refresh_days = cfg.trend_refresh_days.clamp(1, 30);

    let mut cps: Vec<u32> = cfg
        .audit_checkpoints_days
        .into_iter()
        .filter(|&d| (1..=90).contains(&d))
        .collect();
    cps.sort_unstable();
    cps.dedup();
    if cps.is_empty() {
        cps = default_audit_checkpoints_days();
    }
    cfg.audit_checkpoints_days = cps;

    cfg.min_interval_hours = cfg.min_interval_hours.clamp(6, 336);
    cfg.max_interval_hours = cfg.max_interval_hours.clamp(cfg.min_interval_hours, 336);
    cfg.preferred_time = if scheduler::parse_hhmm(&cfg.preferred_time).is_some() {
        cfg.preferred_time.trim().to_string()
    } else {
        default_preferred_time()
    };

    let mut wds: Vec<u8> = cfg
        .active_weekdays
        .into_iter()
        .filter(|d| (1..=7).contains(d))
        .collect();
    wds.sort_unstable();
    wds.dedup();
    if wds.is_empty() {
        wds = default_active_weekdays();
    }
    cfg.active_weekdays = wds;
    cfg.goal = cfg.goal.trim().to_string();
    cfg.brand_voice = cfg.brand_voice.trim().to_string();
    cfg.text_model = clean_opt(cfg.text_model.as_deref());
    cfg
}

pub fn sanitize_agent(mut agent: ContentAgent) -> Result<ContentAgent, String> {
    agent.id = agent.id.trim().to_string();
    if agent.id.is_empty() {
        return Err("INVALID_INPUT|에이전트 ID가 비어 있습니다.".to_string());
    }
    agent.business_id = agent.business_id.trim().to_string();
    agent.name = agent.name.trim().to_string();
    if agent.name.is_empty() {
        agent.name = if agent.business_id.is_empty() {
            "새 콘텐츠 에이전트".to_string()
        } else {
            "콘텐츠 총괄 에이전트".to_string()
        };
    }
    agent.config = normalize_agent_config(agent.config);
    agent.strategy_summary = agent.strategy_summary.trim().to_string();
    agent.strategy_focus = agent.strategy_focus.trim().to_string();
    agent.pending_requests = agent
        .pending_requests
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(12)
        .collect();
    agent.last_trend_report_id = clean_opt(agent.last_trend_report_id.as_deref());
    agent.next_focus_preview = agent.next_focus_preview.trim().to_string();
    agent.next_schedule_reason = agent.next_schedule_reason.trim().to_string();
    if agent.runs.len() > MAX_AGENT_RUNS {
        agent.runs.truncate(MAX_AGENT_RUNS);
    }
    if agent.messages.len() > MAX_AGENT_MESSAGES {
        let start = agent.messages.len() - MAX_AGENT_MESSAGES;
        agent.messages = agent.messages.split_off(start);
    }
    let now = now_epoch_ms();
    if agent.created_at == 0 {
        agent.created_at = if agent.updated_at > 0 {
            agent.updated_at
        } else {
            now
        };
    }
    if agent.updated_at == 0 {
        agent.updated_at = now;
    }
    Ok(agent)
}

pub fn load_agent_store_from(path: &Path) -> Result<AgentStore, String> {
    if !path.exists() {
        return Ok(AgentStore::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("에이전트 저장 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(AgentStore::default());
    }
    let mut store: AgentStore =
        serde_json::from_str(&raw).map_err(|e| format!("에이전트 JSON 파싱 실패: {}", e))?;
    store.agents.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(store)
}

pub fn save_agent_store_to(path: &Path, store: &AgentStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("에이전트 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("에이전트 데이터 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("에이전트 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("에이전트 파일 저장 실패: {}", e))
}

pub fn upsert_agent_in(path: &Path, incoming: ContentAgent) -> Result<ContentAgent, String> {
    let mut incoming = sanitize_agent(incoming)?;
    let mut store = load_agent_store_from(path)?;
    if let Some(existing) = store.agents.iter_mut().find(|a| a.id == incoming.id) {
        incoming.created_at = existing.created_at;
        // Preserve runtime collections when caller passes empty arrays from settings form unless explicitly populated
        if incoming.tracked_posts.is_empty() && !existing.tracked_posts.is_empty() {
            incoming.tracked_posts = existing.tracked_posts.clone();
        }
        if incoming.inbox.is_empty() && !existing.inbox.is_empty() {
            incoming.inbox = existing.inbox.clone();
        }
        if incoming.messages.is_empty() && !existing.messages.is_empty() {
            incoming.messages = existing.messages.clone();
        }
        if incoming.runs.is_empty() && !existing.runs.is_empty() {
            incoming.runs = existing.runs.clone();
        }
        if incoming.strategy_summary.is_empty() && !existing.strategy_summary.is_empty() {
            incoming.strategy_summary = existing.strategy_summary.clone();
        }
        if incoming.strategy_focus.is_empty() && !existing.strategy_focus.is_empty() {
            incoming.strategy_focus = existing.strategy_focus.clone();
        }
        if incoming.pending_requests.is_empty() && !existing.pending_requests.is_empty() {
            incoming.pending_requests = existing.pending_requests.clone();
        }
        if incoming.last_trend_report_id.is_none() {
            incoming.last_trend_report_id = existing.last_trend_report_id.clone();
        }
        if incoming.last_trend_at.is_none() {
            incoming.last_trend_at = existing.last_trend_at;
        }
        if incoming.last_run_at.is_none() {
            incoming.last_run_at = existing.last_run_at;
        }
        if incoming.next_run_at.is_none() && incoming.enabled {
            incoming.next_run_at = existing.next_run_at;
        }
        if incoming.next_focus_preview.is_empty() {
            incoming.next_focus_preview = existing.next_focus_preview.clone();
        }
        if incoming.next_schedule_reason.is_empty() {
            incoming.next_schedule_reason = existing.next_schedule_reason.clone();
        }
        *existing = incoming.clone();
    } else {
        if incoming.enabled && incoming.next_run_at.is_none() {
            incoming.next_run_at = Some(compute_agent_next_run_at(
                Local::now(),
                incoming.config.min_interval_hours,
                Some(&incoming.config.preferred_time),
                &incoming.config,
            ));
        }
        store.agents.push(incoming.clone());
    }
    store.agents.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_agent_store_to(path, &store)?;
    Ok(incoming)
}

pub fn delete_agent_in(path: &Path, agent_id: &str) -> Result<AgentStore, String> {
    let mut store = load_agent_store_from(path)?;
    store.agents.retain(|a| a.id != agent_id);
    save_agent_store_to(path, &store)?;
    Ok(store)
}

pub fn remove_agents_for_business_in(path: &Path, business_id: &str) -> Result<Vec<String>, String> {
    let clean_biz = business_id.trim();
    if clean_biz.is_empty() {
        return Ok(Vec::new());
    }
    let mut store = load_agent_store_from(path)?;
    let removed_ids: Vec<String> = store
        .agents
        .iter()
        .filter(|a| a.business_id == clean_biz)
        .map(|a| a.id.clone())
        .collect();
    if !removed_ids.is_empty() {
        store.agents.retain(|a| a.business_id != clean_biz);
        save_agent_store_to(path, &store)?;
    }
    Ok(removed_ids)
}

pub fn sync_tracked_posts_from_saved_posts(agent: &mut ContentAgent, posts: &[SavedPost]) -> usize {
    let mut seen_urls: HashSet<String> = agent
        .tracked_posts
        .iter()
        .map(|t| t.url.trim().trim_end_matches('/').to_ascii_lowercase())
        .collect();

    let mut added = 0usize;
    let checkpoints = if agent.config.audit_checkpoints_days.is_empty() {
        default_audit_checkpoints_days()
    } else {
        agent.config.audit_checkpoints_days.clone()
    };

    for post in posts {
        if post.business_id.as_deref().map(str::trim) != Some(agent.business_id.as_str()) {
            continue;
        }
        for up in &post.uploads {
            if !up.mode.eq_ignore_ascii_case("publish") {
                continue;
            }
            let Some(raw_url) = up.post_url.as_deref().map(str::trim).filter(|s| !s.is_empty())
            else {
                continue;
            };
            let norm = raw_url.trim_end_matches('/').to_ascii_lowercase();
            if !seen_urls.insert(norm) {
                continue;
            }
            let (det_plat, det_ch) = quality::detect_platform_from_url(raw_url);
            let plat = {
                let p = normalize_platform(&up.platform);
                if p == "other" {
                    det_plat.to_string()
                } else {
                    p.to_string()
                }
            };
            let ch = if plat == "naver" || plat == "tistory" {
                "blog".to_string()
            } else {
                det_ch.to_string()
            };
            agent.tracked_posts.insert(
                0,
                TrackedContentItem {
                    id: format!("trk_{}_{}", up.uploaded_at, added),
                    channel: ch,
                    platform: plat,
                    source_id: Some(post.id.clone()),
                    profile_id: up.profile_id.clone(),
                    url: raw_url.to_string(),
                    title: post.title.clone(),
                    content_excerpt: strip_html_to_excerpt(&post.html, 700),
                    published_at: up.uploaded_at,
                    checkpoints_days: checkpoints.clone(),
                    audited_checkpoints: Vec::new(),
                    last_audit_id: None,
                    last_audited_at: None,
                    last_verdict_code: None,
                    last_score: None,
                    last_views: None,
                    last_likes: None,
                    last_comments: None,
                },
            );
            added += 1;
        }
    }
    added
}

pub fn find_due_checkpoint(item: &TrackedContentItem, now_ms: i64) -> Option<u32> {
    if item.url.trim().is_empty() || item.published_at <= 0 || now_ms < item.published_at {
        return None;
    }
    if let Some(last_at) = item.last_audited_at {
        if now_ms - last_at < AUDIT_COOLDOWN_MS {
            return None;
        }
    }
    let elapsed_days = (now_ms - item.published_at) / 86_400_000;
    let cps = if item.checkpoints_days.is_empty() {
        default_audit_checkpoints_days()
    } else {
        item.checkpoints_days.clone()
    };
    cps.into_iter()
        .filter(|&d| elapsed_days >= d as i64 && !item.audited_checkpoints.contains(&d))
        .max()
}

pub fn find_due_audit_agent_ids_from(
    agent_path: &Path,
    posts_path: &Path,
    now_ms: i64,
) -> Vec<String> {
    let Ok(mut store) = load_agent_store_from(agent_path) else {
        return Vec::new();
    };
    let posts = load_posts_from(posts_path).unwrap_or_default();
    let mut due_ids = Vec::new();
    let mut changed = false;

    for agent in &mut store.agents {
        if sync_tracked_posts_from_saved_posts(agent, &posts) > 0 {
            changed = true;
        }
        if !agent.enabled {
            continue;
        }
        if agent
            .tracked_posts
            .iter()
            .any(|item| find_due_checkpoint(item, now_ms).is_some())
        {
            due_ids.push(agent.id.clone());
        }
    }

    if changed {
        let _ = save_agent_store_to(agent_path, &store);
    }
    due_ids
}

fn local_dt_for(date: chrono::NaiveDate, time: NaiveTime) -> Option<DateTime<Local>> {
    let naive = date.and_time(time);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())
}

pub fn compute_agent_next_run_at(
    now_dt: DateTime<Local>,
    recommended_delay_hours: u32,
    recommended_hhmm: Option<&str>,
    cfg: &AgentConfig,
) -> i64 {
    let lo = cfg.min_interval_hours.max(6);
    let hi = cfg.max_interval_hours.max(lo).min(336);
    let delay_hours = recommended_delay_hours.clamp(lo, hi);
    let earliest = now_dt + ChronoDuration::hours(delay_hours as i64);

    let (hh, mm) = recommended_hhmm
        .and_then(scheduler::parse_hhmm)
        .or_else(|| scheduler::parse_hhmm(&cfg.preferred_time))
        .unwrap_or((10, 0));
    let target_time = NaiveTime::from_hms_opt(hh, mm, 0).unwrap_or_else(|| {
        NaiveTime::from_hms_opt(10, 0, 0).expect("valid fallback time")
    });

    let weekdays: Vec<u8> = cfg
        .active_weekdays
        .iter()
        .copied()
        .filter(|d| (1..=7).contains(d))
        .collect();

    let start_date = earliest.date_naive();
    let earliest_ms = earliest.timestamp_millis();

    for offset in 0..370i64 {
        let candidate_date = start_date + ChronoDuration::days(offset);
        if !weekdays.is_empty() {
            let wd = candidate_date.weekday().number_from_monday() as u8;
            if !weekdays.contains(&wd) {
                continue;
            }
        }
        if let Some(dt) = local_dt_for(candidate_date, target_time) {
            if dt.timestamp_millis() >= earliest_ms {
                return dt.timestamp_millis();
            }
        }
    }

    earliest_ms
}

pub fn ensure_inbox_item_dedup(inbox: &mut Vec<AgentInboxItem>, item: AgentInboxItem) -> bool {
    let is_dup = inbox.iter().any(|existing| {
        if existing.status != "open" || existing.kind != item.kind {
            return false;
        }
        let audit_match = item
            .audit_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|aid| existing.audit_id.as_deref() == Some(aid))
            .unwrap_or(false);
        let post_match = item
            .post_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|pid| existing.post_id.as_deref() == Some(pid))
            .unwrap_or(false);
        let deck_match = item
            .deck_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|did| existing.deck_id.as_deref() == Some(did))
            .unwrap_or(false);
        let tracked_match = item
            .tracked_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|tid| existing.tracked_id.as_deref() == Some(tid))
            .unwrap_or(false);
        audit_match || post_match || deck_match || tracked_match
    });
    if is_dup {
        return false;
    }
    inbox.insert(0, item);
    if inbox.len() > MAX_AGENT_INBOX {
        let mut kept_open: Vec<AgentInboxItem> = Vec::new();
        let mut closed: Vec<AgentInboxItem> = Vec::new();
        for it in inbox.drain(..) {
            if it.status == "open" {
                kept_open.push(it);
            } else {
                closed.push(it);
            }
        }
        let room = MAX_AGENT_INBOX.saturating_sub(kept_open.len());
        closed.truncate(room);
        kept_open.extend(closed);
        kept_open.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        *inbox = kept_open;
    }
    true
}

// ---------- AI Strategist & Chat Prompts + Parsers ----------

pub fn build_strategist_prompt(
    agent: &ContentAgent,
    biz: Option<&BusinessProfile>,
    latest_trend: Option<&TrendReport>,
    recent_audits: &[QualityAudit],
    active_blog_directives: &[String],
    active_sns_directives: &[String],
    recent_posts: &[SavedPost],
    recent_decks: &[CardNewsDeck],
    now_ms: i64,
) -> String {
    let mut p = String::new();
    p.push_str("당신은 대한민국 중소기업/매장/브랜드의 블로그와 SNS(카드뉴스·인스타툰)를 총괄 지휘하는 최고 등급 AI 콘텐츠 디렉터입니다.\n");
    p.push_str("업체 정보, 최신 트렌드 데이터, 최근 발행 콘텐츠 성과 진단, 활성 개선 지침, 사용자 요청사항을 종합해 이번 사이클의 콘텐츠 제작 계획과 다음 실행 스케줄을 수립하세요.\n\n");

    if let Some(b) = biz {
        p.push_str("[업체 정보]\n");
        p.push_str(&format!("- 업체명: {}\n", b.name.trim()));
        if !b.category.trim().is_empty() {
            p.push_str(&format!("- 업종: {}\n", b.category.trim()));
        }
        if !b.description.trim().is_empty() {
            let desc: String = b.description.trim().chars().take(700).collect();
            p.push_str(&format!("- 상세 소개:\n{}\n", desc));
        }
        p.push_str(&format!("- 등록 참고 사진: {}장\n", b.images.len()));
    }

    p.push_str("\n[에이전트 운영 설정]\n");
    p.push_str(&format!("- 자율성 모드: {}\n", agent.config.autonomy_mode));
    p.push_str(&format!(
        "- 허용 채널: 블로그={} ({}), 카드뉴스={} (기본모드={})\n",
        agent.config.enable_blog,
        agent.config.blog_platform,
        agent.config.enable_cardnews,
        agent.config.cardnews_mode_id
    ));
    p.push_str(&format!(
        "- 스케줄 간격 범위: {}시간 ~ {}시간 (선호 시각 {})\n",
        agent.config.min_interval_hours,
        agent.config.max_interval_hours,
        agent.config.preferred_time
    ));
    if !agent.config.goal.trim().is_empty() {
        p.push_str(&format!("- 핵심 운영 목표: {}\n", agent.config.goal.trim()));
    }
    if !agent.config.brand_voice.trim().is_empty() {
        p.push_str(&format!("- 브랜드 톤/말투: {}\n", agent.config.brand_voice.trim()));
    }

    if !agent.pending_requests.is_empty() {
        p.push_str("\n[사용자의 미반영 지시·요청사항 — 최우선 반영]\n");
        for req in &agent.pending_requests {
            p.push_str(&format!("- {}\n", req));
        }
    }

    let user_msgs: Vec<&AgentMessage> = agent
        .messages
        .iter()
        .filter(|m| m.role == "user")
        .rev()
        .take(4)
        .collect();
    if !user_msgs.is_empty() {
        p.push_str("\n[최근 사용자 대화 메모]\n");
        for m in user_msgs.into_iter().rev() {
            let txt: String = m.text.trim().chars().take(180).collect();
            p.push_str(&format!("- {}\n", txt));
        }
    }

    if !active_blog_directives.is_empty() || !active_sns_directives.is_empty() {
        p.push_str("\n[현재 활성 품질 개선 지침]\n");
        for d in active_blog_directives {
            p.push_str(&format!("- (블로그) {}\n", d));
        }
        for d in active_sns_directives {
            p.push_str(&format!("- (SNS) {}\n", d));
        }
    }

    if !recent_audits.is_empty() {
        p.push_str("\n[최근 성과 분석 결과]\n");
        for a in recent_audits.iter().take(5) {
            let v = a
                .diagnosis
                .as_ref()
                .map(|d| format!("{} (점수 {})", d.verdict_label, d.score))
                .unwrap_or_else(|| "진단 전".to_string());
            let ideas = a
                .diagnosis
                .as_ref()
                .map(|d| d.event_ideas.join(" / "))
                .unwrap_or_default();
            p.push_str(&format!(
                "- [{}] {} | 조회:{:?} 좋아요:{:?} 댓글:{:?} | 판정: {}{}\n",
                a.platform,
                a.title.trim(),
                a.metrics.views,
                a.metrics.likes,
                a.metrics.comments,
                v,
                if ideas.is_empty() {
                    String::new()
                } else {
                    format!(" | 이벤트아이디어: {}", ideas)
                }
            ));
        }
    }

    if let Some(tr) = latest_trend {
        let age_days = ((now_ms - tr.updated_at).max(0)) / 86_400_000;
        p.push_str(&format!(
            "\n[최신 트렌드 리포트 ({}일 전): {}]\n",
            age_days,
            tr.title.trim()
        ));
        if !tr.executive_summary.trim().is_empty() {
            let ex: String = tr.executive_summary.trim().chars().take(450).collect();
            p.push_str(&format!("- 요약: {}\n", ex));
        }
        if !tr.keywords.is_empty() {
            p.push_str("- 상위 기회 키워드:\n");
            for kw in tr.keywords.iter().take(6) {
                p.push_str(&format!(
                    "  * {} (점수 {}, 검색량 {:?}, 문서수 {:?}, 배지 {})\n",
                    kw.keyword,
                    kw.opportunity_score,
                    kw.naver_total_volume,
                    kw.naver_blog_docs,
                    kw.badge_label
                ));
            }
        }
        if !tr.recommendations.is_empty() {
            p.push_str("- 트렌드 추천 주제:\n");
            for rec in tr.recommendations.iter().take(5) {
                p.push_str(&format!(
                    "  * [{}] {} (키워드: {}) — {}\n",
                    rec.format, rec.title, rec.main_keyword, rec.angle
                ));
            }
        }
    } else {
        p.push_str("\n[최신 트렌드 리포트]\n- 아직 저장된 리포트 없음\n");
    }

    if !recent_posts.is_empty() || !recent_decks.is_empty() {
        p.push_str("\n[기 발행·제작 완료 목록 — 중복 주제 절대 회피]\n");
        for post in recent_posts.iter().take(12) {
            p.push_str(&format!("- (블로그) {}\n", post.title.trim()));
        }
        for deck in recent_decks.iter().take(8) {
            p.push_str(&format!("- (카드뉴스) {}\n", deck.title.trim()));
        }
    }

    p.push_str("\n[이번 사이클 기획 규칙]\n");
    p.push_str("1. 허용된 채널만 tasks에 넣으세요. 블로그는 최대 1개, 카드뉴스는 최대 1개까지만 계획하세요.\n");
    p.push_str("2. 기 발행 목록과 제목·주제가 겹치지 않게 새로운 앵글이나 트렌드·성과 개선(이벤트/CTA/후킹) 포인트를 반영하세요.\n");
    p.push_str("3. next_schedule.recommended_delay_hours는 성과·트렌드 변화·업종 주기를 고려해 권장 실행 간격(시간 단위 정수)을 제시하세요.\n");
    p.push_str("4. 중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 절대 호출하지 말고 아래 JSON 객체 1개만 출력하세요.\n\n");
    p.push_str(
        r#"출력 JSON 스키마:
{
  "situation_diagnosis": "현재 성과·트렌드·보완점을 2~3문장으로 진단",
  "run_fresh_trend": false,
  "trend_seed_prompt": "추가 트렌드 분석이 필요할 때만 검색 시드 문장 (아니면 빈 문자열)",
  "trend_manual_keywords": ["선택 키워드1", "선택 키워드2"],
  "strategy_focus": "이번 사이클 핵심 전략 한 줄 요약",
  "tasks": [
    {
      "channel": "blog",
      "topic": "블로그 글 구체적 주제 (검색 키워드 포함)",
      "custom_prompt": "작성 시 꼭 반영할 소구점·구성·CTA 지시",
      "cardnews_mode_id": null,
      "rationale": "이 주제를 선정한 데이터/성과 근거 1문장"
    },
    {
      "channel": "cardnews",
      "topic": "카드뉴스/인스타툰 주제 및 핵심 스토리라인",
      "custom_prompt": "타깃 공감 포인트·비주얼/CTA 지시",
      "cardnews_mode_id": "info_card | swipe_comic | magazine_photo | checklist_tips",
      "rationale": "선정 근거 1문장"
    }
  ],
  "next_schedule": {
    "recommended_delay_hours": 48,
    "recommended_time_hhmm": "10:00",
    "next_focus_preview": "다음 사이클에서 다룰 예정 방향 1문장",
    "schedule_reason": "이 간격과 시간대를 선택한 이유 1문장"
  }
}
"#,
    );
    p
}

fn unwrap_agy_json_slice(raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|에이전트 AI 응답이 비어 있습니다.".to_string());
    }
    let outer = extract_json_object(trimmed)
        .ok_or_else(|| "PARSE_ERROR|에이전트 응답에서 JSON을 찾지 못했습니다.".to_string())?;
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
        .ok_or_else(|| "PARSE_ERROR|에이전트 내부 JSON을 찾지 못했습니다.".to_string())?;
    serde_json::from_str(json_slice)
        .map_err(|e| format!("PARSE_ERROR|에이전트 JSON 파싱 실패: {}", e))
}

pub fn parse_cycle_plan_json(raw: &str) -> Result<AgentCyclePlan, String> {
    let val = unwrap_agy_json_slice(raw)?;
    let get_str = |obj: &Value, key: &str| -> String {
        obj.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string()
    };

    let mut tasks = Vec::new();
    let mut seen_blog = false;
    let mut seen_cardnews = false;
    if let Some(arr) = val.get("tasks").and_then(Value::as_array) {
        for item in arr {
            let ch_raw = get_str(item, "channel").to_ascii_lowercase();
            let channel = if ch_raw.contains("card") || ch_raw == "sns" {
                "cardnews".to_string()
            } else if ch_raw == "blog" {
                "blog".to_string()
            } else {
                continue;
            };
            if channel == "blog" && seen_blog {
                continue;
            }
            if channel == "cardnews" && seen_cardnews {
                continue;
            }
            let topic = get_str(item, "topic");
            if topic.is_empty() {
                continue;
            }
            if channel == "blog" {
                seen_blog = true;
            } else {
                seen_cardnews = true;
            }
            tasks.push(AgentPlannedTask {
                channel,
                topic,
                custom_prompt: get_str(item, "custom_prompt"),
                cardnews_mode_id: item
                    .get("cardnews_mode_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                rationale: get_str(item, "rationale"),
            });
        }
    }

    let next_obj = val.get("next_schedule").unwrap_or(&Value::Null);
    let delay_raw = next_obj
        .get("recommended_delay_hours")
        .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)))
        .unwrap_or(48)
        .clamp(6, 336) as u32;
    let hhmm_raw = get_str(next_obj, "recommended_time_hhmm");
    let recommended_time_hhmm = if scheduler::parse_hhmm(&hhmm_raw).is_some() {
        hhmm_raw
    } else {
        default_preferred_time()
    };

    let manual_keywords = val
        .get("trend_manual_keywords")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(5)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    Ok(AgentCyclePlan {
        situation_diagnosis: get_str(&val, "situation_diagnosis"),
        run_fresh_trend: val
            .get("run_fresh_trend")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        trend_seed_prompt: get_str(&val, "trend_seed_prompt"),
        trend_manual_keywords: manual_keywords,
        strategy_focus: get_str(&val, "strategy_focus"),
        tasks,
        next_schedule: AgentNextSchedule {
            recommended_delay_hours: delay_raw,
            recommended_time_hhmm,
            next_focus_preview: get_str(next_obj, "next_focus_preview"),
            schedule_reason: get_str(next_obj, "schedule_reason"),
        },
    })
}

pub fn build_chat_prompt(
    agent: &ContentAgent,
    biz: Option<&BusinessProfile>,
    recent_audits: &[QualityAudit],
    latest_trend: Option<&TrendReport>,
    attached_images: &[String],
    recent_posts: &[SavedPost],
    recent_decks: &[CardNewsDeck],
    user_message: &str,
) -> String {
    let mut p = String::new();
    p.push_str("당신은 업체의 콘텐츠(업체등록·트렌드분석·블로그·카드뉴스·발행·성과분석·개선·스케줄)를 대화형으로 총괄 실행하는 AI 매니저입니다.\n");
    p.push_str("사용자의 프롬프트를 이해해 친절하고 구체적으로 답변하고, 실제로 실행해야 할 도구(`tool_calls`)가 있으면 아래 도구 목록에서 선택해 JSON으로 반환하세요.\n\n");

    if let Some(b) = biz {
        p.push_str(&format!("[연결된 업체] id={}, 이름=\"{}\", 업종=\"{}\"\n", b.id, b.name.trim(), b.category.trim()));
        if !b.description.trim().is_empty() {
            let desc: String = b.description.trim().chars().take(400).collect();
            p.push_str(&format!("- 업체 소개: {}\n", desc));
        }
        p.push_str(&format!("- 등록 참고 사진: {}장\n", b.images.len()));
    } else {
        p.push_str("[연결된 업체] 아직 없음 (사용자가 업체 정보를 알려주면 `create_or_update_business` 도구를 먼저 호출하세요)\n");
    }

    p.push_str(&format!(
        "[에이전트 상태] 이름=\"{}\", 활성={}, 자율성={}, 블로그={}({}), 카드뉴스={}(모드={}, {}장), 간격={}~{}h(선호 {}), 목표=\"{}\", 말투=\"{}\"\n",
        agent.name,
        agent.enabled,
        agent.config.autonomy_mode,
        agent.config.enable_blog,
        agent.config.blog_platform,
        agent.config.enable_cardnews,
        agent.config.cardnews_mode_id,
        agent.config.cardnews_slide_count,
        agent.config.min_interval_hours,
        agent.config.max_interval_hours,
        agent.config.preferred_time,
        agent.config.goal.trim(),
        agent.config.brand_voice.trim()
    ));

    if !agent.strategy_focus.trim().is_empty() {
        p.push_str(&format!("- 현재 전략 포커스: {}\n", agent.strategy_focus.trim()));
    }
    if let Some(tr) = latest_trend {
        let kws: Vec<String> = tr.keywords.iter().take(5).map(|k| k.keyword.clone()).collect();
        p.push_str(&format!("- 최근 트렌드: {} (핵심 키워드: {})\n", tr.title.trim(), kws.join(", ")));
    }
    if !recent_audits.is_empty() {
        p.push_str("- 최근 성과/진단:\n");
        for a in recent_audits.iter().take(4) {
            let lbl = a.diagnosis.as_ref().map(|d| d.verdict_label.as_str()).unwrap_or("미진단");
            p.push_str(&format!(
                "  * id={} | {} | 조회:{:?} 좋아요:{:?} 댓글:{:?} | {}\n",
                a.id, a.title.trim(), a.metrics.views, a.metrics.likes, a.metrics.comments, lbl
            ));
        }
    }
    if !recent_posts.is_empty() {
        p.push_str("- 최근 블로그 글:\n");
        for post in recent_posts.iter().take(4) {
            let uploaded = !post.uploads.is_empty();
            p.push_str(&format!("  * id={} | \"{}\" (업로드={})\n", post.id, post.title.trim(), uploaded));
        }
    }
    if !recent_decks.is_empty() {
        p.push_str("- 최근 카드뉴스:\n");
        for d in recent_decks.iter().take(3) {
            p.push_str(&format!("  * id={} | \"{}\" ({}장)\n", d.id, d.title.trim(), d.slides.len()));
        }
    }
    if !attached_images.is_empty() {
        p.push_str(&format!("- 이번 메시지에 첨부된 이미지 {}장 (업체 사진으로 자동 등록 가능)\n", attached_images.len()));
    }
    if !agent.messages.is_empty() {
        p.push_str("\n[최근 대화]\n");
        for m in agent.messages.iter().rev().take(8).rev() {
            let who = if m.role == "user" { "사용자" } else { "에이전트" };
            let txt: String = m.text.trim().chars().take(220).collect();
            p.push_str(&format!("- {}: {}\n", who, txt));
        }
    }

    p.push_str(&format!("\n[이번 사용자 프롬프트]\n{}\n\n", user_message.trim()));
    p.push_str(
        r#"[사용 가능한 도구 목록 (최대 4개까지 순서대로 실행)]
1. create_or_update_business: {"name": "업체명", "category": "업종", "description": "상세소개"} — 업체 신규 등록/수정 및 에이전트 연결 (첨부 사진 자동 포함)
2. update_agent_config: {"autonomy_mode": "approval|draft_auto|full_auto", "enable_blog": true, "enable_cardnews": true, "blog_platform": "naver|tistory", "blog_url": "주소", "blog_image_count": 2, "cardnews_mode_id": "auto|info_card|swipe_comic|magazine_photo|checklist_tips", "cardnews_slide_count": 6, "min_interval_hours": 24, "max_interval_hours": 168, "preferred_time": "10:00", "active_weekdays": [1,2,3,4,5], "goal": "목표", "brand_voice": "말투", "enabled": true} (변경할 키만 포함)
3. analyze_trend: {"prompt": "트렌드 분석 주제", "manual_keywords": ["키워드1"], "range": "3m"}
4. generate_blog_post: {"topic": "블로그 글 주제", "instructions": "추가 작성 지침", "auto_publish": false}
5. generate_cardnews: {"topic": "카드뉴스 주제/스토리", "instructions": "추가 지침", "mode_id": "auto|info_card|swipe_comic|magazine_photo|checklist_tips", "slide_count": 6}
6. publish_blog_post: {"post_id": "생략 시 최근 글", "mode": "publish|draft"}
7. audit_performance: {"force_all": true} — 추적 중인 게시물 지표 수집 + AI 성과 진단 + 지침 도출
8. record_feedback: {"audit_id": "생략 시 최근 진단", "views": 500, "conversion_status": "yes|no", "note": "메모"} — 사용자가 알려준 조회수/문의전환 반영 및 재평가
9. register_tracked_url: {"url": "https://...", "title": "제목", "channel": "blog|sns"}
10. add_quality_directive: {"channel": "blog|sns", "category": "title_thumbnail|content_quality|conversion_cta|event_promo|keep_strength|custom", "rule_text": "명령형 지침", "reason": "근거"}
11. schedule_next_run: {"delay_hours": 48, "time_hhmm": "10:00", "weekdays": [1,2,3,4,5], "next_focus_preview": "다음 예고", "reason": "이유"}
12. run_full_cycle: {} — 성과점검 → 트렌드 → 전략 → 블로그/카드뉴스 제작 → 발행/승인 → 다음 스케줄까지 전체 1사이클 실행

규칙:
- 단순 질문/아이디어 논의에는 `tool_calls: []`로 답만 하세요. 사용자가 실행·등록·제작·분석·변경·피드백을 요청할 때만 알맞은 도구를 넣으세요.
- 업체가 미연결인데 사용자가 업체 정보를 주면 `create_or_update_business`를 첫 번째 도구로 넣고, 이어서 요청한 작업(트렌드·생성·풀사이클 등)을 함께 넣으세요.
- 중요: 외부 CLI 도구를 호출하지 말고 아래 JSON 객체 1개만 출력하세요.

출력 JSON 스키마:
{
  "reply": "사용자에게 전하는 명확하고 실무적인 한국어 답변 (실행할 작업 안내 또는 질문 답변)",
  "tool_calls": [
    {"tool": "도구명", "args": {}}
  ],
  "suggested_followups": ["사용자가 이어서 누를 만한 후속 프롬프트 2~3개"],
  "add_pending_request": null,
  "update_goal": null,
  "add_directive": null,
  "directive_channel": null,
  "suggest_run_now": false
}
"#,
    );
    p
}

pub fn parse_chat_reply_json(raw: &str) -> Result<AgentChatReply, String> {
    let val = unwrap_agy_json_slice(raw)?;
    let reply = val
        .get("reply")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("요청하신 내용을 확인해 처리하겠습니다.")
        .to_string();

    let tool_calls = val
        .get("tool_calls")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let tool = item
                        .get("tool")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())?
                        .to_ascii_lowercase();
                    let args = item.get("args").cloned().unwrap_or_else(|| serde_json::json!({}));
                    Some(AgentToolCall { tool, args })
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default();

    let suggested_followups = val
        .get("suggested_followups")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .take(4)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let add_pending_request = val
        .get("add_pending_request")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let update_goal = val
        .get("update_goal")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let add_directive = val.get("add_directive").and_then(|d| {
        if d.is_null() {
            return None;
        }
        let rule_text = d
            .get("rule_text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?
            .to_string();
        let category = d
            .get("category")
            .and_then(Value::as_str)
            .map(normalize_category)
            .unwrap_or("custom")
            .to_string();
        let reason = d
            .get("reason")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("에이전트 대화 지시")
            .to_string();
        Some(SuggestedDirective {
            category,
            rule_text,
            reason,
        })
    });

    let directive_channel = val
        .get("directive_channel")
        .and_then(Value::as_str)
        .map(normalize_channel)
        .map(str::to_string);

    let suggest_run_now = val
        .get("suggest_run_now")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Ok(AgentChatReply {
        reply,
        tool_calls,
        suggested_followups,
        add_pending_request,
        update_goal,
        add_directive,
        directive_channel,
        suggest_run_now,
    })
}

// ---------- Progress & RAII Guard ----------

struct AgentRunCleanupGuard {
    app: tauri::AppHandle,
    agent_id: String,
    active: bool,
}

impl AgentRunCleanupGuard {
    fn new(app: &tauri::AppHandle, agent_id: &str) -> Self {
        let state = app.state::<AppState>();
        if let Ok(mut guard) = state.running_agent_id.lock() {
            *guard = Some(agent_id.to_string());
        }
        Self {
            app: app.clone(),
            agent_id: agent_id.to_string(),
            active: true,
        }
    }

    fn finish(mut self) {
        self.cleanup_now();
        self.active = false;
    }

    fn cleanup_now(&self) {
        let state = self.app.state::<AppState>();
        if let Ok(mut guard) = state.running_agent_id.lock() {
            if guard.as_deref() == Some(self.agent_id.as_str()) {
                *guard = None;
            }
        }
        crate::update_tray_progress(&self.app, "agent", None, None);
        let _ = self.app.emit(
            "agent-progress",
            AgentProgressPayload {
                agent_id: self.agent_id.clone(),
                phase: "done".to_string(),
                pct: 100,
                stage: "완료".to_string(),
                detail: String::new(),
                running: false,
            },
        );
    }
}

impl Drop for AgentRunCleanupGuard {
    fn drop(&mut self) {
        if self.active {
            self.cleanup_now();
        }
    }
}

async fn emit_agent_progress(
    app: &tauri::AppHandle,
    agent_id: &str,
    phase: &str,
    pct: u8,
    stage: &str,
    detail: &str,
    progress_ctx: &mut Option<&mut RunningJobInfo>,
) {
    crate::update_tray_progress(app, "agent", Some(pct), Some(stage));
    let _ = app.emit(
        "agent-progress",
        AgentProgressPayload {
            agent_id: agent_id.to_string(),
            phase: phase.to_string(),
            pct: pct.min(100),
            stage: stage.to_string(),
            detail: detail.to_string(),
            running: true,
        },
    );
    if let Some(ctx) = progress_ctx.as_deref_mut() {
        ctx.stage = stage.to_string();
        ctx.pct = pct.min(100);
        scheduler::emit_running_progress(app, ctx).await;
    }
}

async fn load_agent_by_id(app: &tauri::AppHandle, agent_id: &str) -> Result<ContentAgent, String> {
    let state = app.state::<AppState>();
    let _guard = state.agent_store_lock.lock().await;
    let id = agent_id.to_string();
    tokio::task::spawn_blocking(move || {
        let store = load_agent_store_from(&env_check::agent_store_file_path())?;
        store
            .agents
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| format!("에이전트를 찾지 못했습니다: {}", id))
    })
    .await
    .map_err(|e| format!("에이전트 로드 작업 실패: {}", e))?
}

async fn save_agent_snapshot(
    app: &tauri::AppHandle,
    agent: ContentAgent,
) -> Result<ContentAgent, String> {
    let state = app.state::<AppState>();
    let _guard = state.agent_store_lock.lock().await;
    tokio::task::spawn_blocking(move || {
        let path = env_check::agent_store_file_path();
        let mut store = load_agent_store_from(&path)?;
        let sanitized = sanitize_agent(agent)?;
        if let Some(existing) = store.agents.iter_mut().find(|a| a.id == sanitized.id) {
            *existing = sanitized.clone();
        } else {
            store.agents.push(sanitized.clone());
        }
        store.agents.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        save_agent_store_to(&path, &store)?;
        Ok::<_, String>(sanitized)
    })
    .await
    .map_err(|e| format!("에이전트 저장 작업 실패: {}", e))?
}

// ---------- Audit Sweep (Observe + Collect + Evaluate + Inbox) ----------

/// Runs due D+3/D+7 audits (or up to 3 recent items when `force_all == true`) for `agent_id`.
/// Caller MUST already hold `AppState::scheduler_exec_lock`.
pub(crate) async fn run_due_audits_inner(
    app: &tauri::AppHandle,
    agent_id: &str,
    force_all: bool,
) -> Result<AuditSweepSummary, String> {
    let mut agent = load_agent_by_id(app, agent_id).await?;
    if agent.business_id.trim().is_empty() {
        return Err("INVALID_INPUT|먼저 대화나 상단 선택창에서 업체를 연결해 주세요.".to_string());
    }
    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string())?;
    let chrome_path = env.chrome.path;

    let (biz, posts, quality_store) = tokio::task::spawn_blocking({
        let biz_id = agent.business_id.clone();
        move || {
            let biz = load_businesses_from(&env_check::businesses_file_path())
                .unwrap_or_default()
                .into_iter()
                .find(|b| b.id == biz_id);
            let posts = load_posts_from(&env_check::posts_file_path()).unwrap_or_default();
            let qs = load_quality_store_from(&env_check::quality_store_file_path())
                .unwrap_or_default();
            (biz, posts, qs)
        }
    })
    .await
    .map_err(|e| format!("성과 점검 컨텍스트 로드 실패: {}", e))?;

    let added_tracked = sync_tracked_posts_from_saved_posts(&mut agent, &posts);
    let now_ms = now_epoch_ms();

    let mut target_indices: Vec<(usize, Option<u32>)> = Vec::new();
    for (idx, item) in agent.tracked_posts.iter().enumerate() {
        if item.url.trim().is_empty() {
            continue;
        }
        if let Some(cp) = find_due_checkpoint(item, now_ms) {
            target_indices.push((idx, Some(cp)));
        } else if force_all {
            target_indices.push((idx, None));
        }
        if target_indices.len() >= 3 {
            break;
        }
    }

    let mut summary = AuditSweepSummary {
        agent_id: agent.id.clone(),
        audited_count: 0,
        applied_directives_count: 0,
        new_inbox_count: 0,
        warnings: Vec::new(),
    };

    if target_indices.is_empty() {
        if added_tracked > 0 {
            agent.updated_at = now_ms;
            let _ = save_agent_snapshot(app, agent).await?;
            let _ = app.emit("agent-store-updated", agent_id);
        }
        return Ok(summary);
    }

    for (idx, due_cp) in target_indices {
        let item = agent.tracked_posts[idx].clone();
        let prev_audit = item
            .last_audit_id
            .as_deref()
            .and_then(|aid| quality_store.audits.iter().find(|a| a.id == aid))
            .or_else(|| {
                quality_store
                    .audits
                    .iter()
                    .find(|a| a.url.trim() == item.url.trim() && a.business_id.as_deref() == Some(agent.business_id.as_str()))
            })
            .cloned();

        // Collect metrics via CDP when Chrome is available
        let mut metrics = prev_audit
            .as_ref()
            .map(|a| a.metrics.clone())
            .unwrap_or_default();
        let mut title = item.title.clone();
        let mut excerpt = item.content_excerpt.clone();
        let mut published_at = if item.published_at > 0 {
            Some(item.published_at)
        } else {
            prev_audit.as_ref().and_then(|a| a.published_at)
        };

        if let Some(ref cpath) = chrome_path {
            let profile_dir = env_check::profile_dir_for(
                Some(&agent.business_id),
                item.profile_id.as_deref(),
            );
            let existing_port = {
                let state = app.state::<AppState>();
                let mut mgr = state.chrome.lock().await;
                mgr.existing_port(&profile_dir).await
            };
            let scrape_res = if let Some(port) = existing_port {
                collect_metrics_on_port(port, &item.url, Some(&item.platform)).await
            } else {
                match cdp::EphemeralChrome::launch_headless(cpath, &profile_dir).await {
                    Ok(eph) => {
                        let r = collect_metrics_on_port(eph.port, &item.url, Some(&item.platform)).await;
                        eph.close().await;
                        r
                    }
                    Err(e) => Err(e),
                }
            };
            match scrape_res {
                Ok(collected) => {
                    if let Some(t) = collected.title.filter(|s| !s.is_empty()) {
                        title = t;
                    }
                    if let Some(ex) = collected.content_excerpt.filter(|s| !s.is_empty()) {
                        excerpt = ex;
                    }
                    if collected.published_at.is_some() {
                        published_at = collected.published_at;
                    }
                    // Preserve manual views/saves when CDP cannot see private stats
                    let prev_views = metrics.views;
                    let prev_saves = metrics.saves;
                    metrics = collected.metrics;
                    if metrics.views.is_none() {
                        metrics.views = prev_views;
                    }
                    if metrics.saves.is_none() {
                        metrics.saves = prev_saves;
                    }
                }
                Err(err) => {
                    summary.warnings.push(format!(
                        "\"{}\" 지표 수집 실패(기존 수치로 진단 진행): {}",
                        item.title, err
                    ));
                }
            }
        } else {
            summary
                .warnings
                .push("Chrome 미설치로 CDP 지표 수집을 건너뛰었습니다.".to_string());
        }

        let audit_id = prev_audit
            .as_ref()
            .map(|a| a.id.clone())
            .unwrap_or_else(|| format!("qa_ag_{}_{}", now_epoch_ms(), idx));
        let mut audit = QualityAudit {
            id: audit_id.clone(),
            channel: normalize_channel(&item.channel).to_string(),
            platform: normalize_platform(&item.platform).to_string(),
            business_id: Some(agent.business_id.clone()),
            profile_id: item.profile_id.clone(),
            source_kind: if item.source_id.is_some() {
                "agent_tracked".to_string()
            } else {
                "manual_url".to_string()
            },
            source_id: item.source_id.clone(),
            url: item.url.clone(),
            title: title.clone(),
            content_excerpt: excerpt.clone(),
            published_at,
            metrics: metrics.clone(),
            conversion_feedback: prev_audit
                .as_ref()
                .map(|a| a.conversion_feedback.clone())
                .unwrap_or_default(),
            diagnosis: prev_audit.as_ref().and_then(|a| a.diagnosis.clone()),
            created_at: prev_audit.as_ref().map(|a| a.created_at).unwrap_or(now_ms),
            updated_at: now_epoch_ms(),
        };

        let history: Vec<QualityAudit> = quality_store
            .audits
            .iter()
            .filter(|a| {
                a.id != audit.id
                    && a.business_id.as_deref() == Some(agent.business_id.as_str())
                    && normalize_channel(&a.channel) == audit.channel
                    && a.diagnosis.is_some()
            })
            .take(5)
            .cloned()
            .collect();

        match evaluate_quality_with_ai(
            &agy_path,
            &audit,
            biz.as_ref(),
            &history,
            agent.config.text_model.as_deref(),
        )
        .await
        {
            Ok(diag) => {
                if diag.verdict_code == "ask_conversion"
                    && audit.conversion_feedback.status == "unasked"
                {
                    audit.conversion_feedback.status = "pending".to_string();
                }
                audit.diagnosis = Some(diag.clone());
                audit.updated_at = now_epoch_ms();

                let should_apply = diag.verdict_code != "ask_conversion"
                    && !diag.suggested_directives.is_empty();
                let applied_n = if should_apply {
                    diag.suggested_directives.len()
                } else {
                    0
                };
                let saved_audit_res = tokio::task::spawn_blocking({
                    let to_save = audit.clone();
                    let sug = diag.suggested_directives.clone();
                    move || {
                        let qpath = env_check::quality_store_file_path();
                        let out = upsert_audit_in(&qpath, to_save)?;
                        if should_apply {
                            apply_suggested_directives_in(
                                &qpath,
                                &out.id,
                                out.business_id.as_deref(),
                                &out.channel,
                                &sug,
                            )?;
                        }
                        Ok::<_, String>(out)
                    }
                })
                .await
                .map_err(|e| format!("품질 평가 저장 실패: {}", e))?;

                match saved_audit_res {
                    Ok(saved_audit) => {
                        let _ = app.emit("quality-store-updated", &saved_audit.id);
                        summary.audited_count += 1;
                        summary.applied_directives_count += applied_n;

                        let trk = &mut agent.tracked_posts[idx];
                        trk.title = title.clone();
                        trk.content_excerpt = excerpt.clone();
                        if let Some(cp) = due_cp {
                            if !trk.audited_checkpoints.contains(&cp) {
                                trk.audited_checkpoints.push(cp);
                                trk.audited_checkpoints.sort_unstable();
                            }
                        }
                        trk.last_audit_id = Some(saved_audit.id.clone());
                        trk.last_audited_at = Some(now_epoch_ms());
                        trk.last_verdict_code = Some(diag.verdict_code.clone());
                        trk.last_score = Some(diag.score);
                        trk.last_views = metrics.views;
                        trk.last_likes = metrics.likes;
                        trk.last_comments = metrics.comments;

                        let now_item_ms = now_epoch_ms();
                        if diag.verdict_code == "ask_conversion" {
                            let q = diag.conversion_question.clone().unwrap_or_else(|| {
                                "조회수와 반응이 모두 좋습니다. 실제 문의전환이 잘 되나요?".to_string()
                            });
                            if ensure_inbox_item_dedup(
                                &mut agent.inbox,
                                AgentInboxItem {
                                    id: format!("inb_conv_{}_{}", now_item_ms, idx),
                                    kind: "ask_conversion".to_string(),
                                    status: "open".to_string(),
                                    title: format!("문의전환 확인: {}", title),
                                    summary: diag.summary.clone(),
                                    post_id: item.source_id.clone(),
                                    deck_id: None,
                                    audit_id: Some(saved_audit.id.clone()),
                                    tracked_id: Some(item.id.clone()),
                                    url: Some(item.url.clone()),
                                    question: Some(q),
                                    rationale: Some(diag.verdict_label.clone()),
                                    created_at: now_item_ms,
                                    resolved_at: None,
                                },
                            ) {
                                summary.new_inbox_count += 1;
                            }
                        } else if metrics.views.is_none()
                            && matches!(item.platform.as_str(), "naver" | "instagram" | "tistory")
                        {
                            if ensure_inbox_item_dedup(
                                &mut agent.inbox,
                                AgentInboxItem {
                                    id: format!("inb_views_{}_{}", now_item_ms, idx),
                                    kind: "need_views".to_string(),
                                    status: "open".to_string(),
                                    title: format!("조회수 입력 요청: {}", title),
                                    summary: format!(
                                        "{} 비공개 조회수를 입력해 주시면 노출/클릭 진단 정확도가 올라갑니다.",
                                        item.platform
                                    ),
                                    post_id: item.source_id.clone(),
                                    deck_id: None,
                                    audit_id: Some(saved_audit.id.clone()),
                                    tracked_id: Some(item.id.clone()),
                                    url: Some(item.url.clone()),
                                    question: Some("현재 조회수는 얼마인가요?".to_string()),
                                    rationale: Some("플랫폼 통계 비공개".to_string()),
                                    created_at: now_item_ms,
                                    resolved_at: None,
                                },
                            ) {
                                summary.new_inbox_count += 1;
                            }
                        }
                    }
                    Err(e) => summary.warnings.push(e),
                }
            }
            Err(e) => {
                summary.warnings.push(format!("\"{}\" AI 진단 실패: {}", title, e));
            }
        }
    }

    agent.updated_at = now_epoch_ms();
    save_agent_snapshot(app, agent).await?;
    let _ = app.emit("agent-store-updated", agent_id);

    if summary.new_inbox_count > 0 && !crate::is_main_window_focused(app) {
        crate::send_desktop_notification(
            app,
            "BlogPoster AI 에이전트 — 확인 요청",
            &format!(
                "성과 점검 결과 {}건의 확인/응답 요청이 인박스에 도착했습니다.",
                summary.new_inbox_count
            ),
        );
    }

    Ok(summary)
}

pub(crate) async fn run_due_audits_scheduled(
    app: &tauri::AppHandle,
    agent_id: &str,
) -> Result<AuditSweepSummary, String> {
    let state = app.state::<AppState>();
    let _exec_guard = state.scheduler_exec_lock.lock().await;
    run_due_audits_inner(app, agent_id, false).await
}

// ---------- Autonomous Full Cycle Execution ----------

/// Executes one full closed-loop ContentAgent cycle:
/// Observe/Audit -> Trend -> AI Strategist -> Produce Blog/Cardnews & QC -> Autonomy Gate -> Adapt & Sync Schedule.
/// Caller MUST already hold `AppState::scheduler_exec_lock`.
pub(crate) async fn execute_agent_cycle_inner(
    app: &tauri::AppHandle,
    agent_id: &str,
    mut progress_ctx: Option<&mut RunningJobInfo>,
    manual: bool,
) -> Result<AgentRunRecord, String> {
    let _run_guard = AgentRunCleanupGuard::new(app, agent_id);
    let started_at = now_epoch_ms();
    let mut steps: Vec<AgentStepLog> = Vec::new();
    let mut partial_warn = false;

    let mut agent = load_agent_by_id(app, agent_id).await?;
    if agent.business_id.trim().is_empty() {
        return Err("INVALID_INPUT|먼저 대화로 업체 정보를 알려주거나 상단에서 업체를 선택해 주세요.".to_string());
    }

    emit_agent_progress(
        app,
        agent_id,
        "observe",
        6,
        "환경 및 기초자료 확인 중...",
        &agent.name,
        &mut progress_ctx,
    )
    .await;

    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string())?;

    // Phase 1: Observe & Audit (5–24%)
    emit_agent_progress(
        app,
        agent_id,
        "observe",
        12,
        "발행 게시물 성과 추적 · D+3/D+7 점검 중...",
        "CDP 수집 및 품질 진단",
        &mut progress_ctx,
    )
    .await;

    let mut audited_count = 0usize;
    let mut applied_directives_count = 0usize;
    match run_due_audits_inner(app, agent_id, false).await {
        Ok(audit_sum) => {
            audited_count = audit_sum.audited_count;
            applied_directives_count = audit_sum.applied_directives_count;
            for w in &audit_sum.warnings {
                partial_warn = true;
                steps.push(AgentStepLog {
                    phase: "observe".to_string(),
                    label: "성과 수집 경고".to_string(),
                    status: "warn".to_string(),
                    detail: w.clone(),
                    timestamp: now_epoch_ms(),
                });
            }
            steps.push(AgentStepLog {
                phase: "observe".to_string(),
                label: "성과 관찰 · 진단".to_string(),
                status: if audited_count > 0 { "ok" } else { "skipped" }.to_string(),
                detail: if audited_count > 0 {
                    format!(
                        "{}건 점검 완료 · 개선 지침 {}건 자동 반영",
                        audited_count, applied_directives_count
                    )
                } else {
                    "도래한 D+3/D+7 점검 대상 없음".to_string()
                },
                timestamp: now_epoch_ms(),
            });
            // Reload agent after audit sweep modified tracked_posts/inbox
            agent = load_agent_by_id(app, agent_id).await?;
        }
        Err(err) => {
            partial_warn = true;
            steps.push(AgentStepLog {
                phase: "observe".to_string(),
                label: "성과 관찰 · 진단".to_string(),
                status: "warn".to_string(),
                detail: format!("성과 점검 중 경고(계속 진행): {}", err),
                timestamp: now_epoch_ms(),
            });
        }
    }

    // Load context after audit sweep
    let (biz_opt, presets, posts, decks, trend_reports, trend_settings, quality_store, cardnews_cfg) =
        tokio::task::spawn_blocking({
            let biz_id = agent.business_id.clone();
            move || {
                let biz = load_businesses_from(&env_check::businesses_file_path())
                    .unwrap_or_default()
                    .into_iter()
                    .find(|b| b.id == biz_id);
                let presets = load_presets_from(&env_check::presets_file_path()).unwrap_or_default();
                let posts = load_posts_from(&env_check::posts_file_path()).unwrap_or_default();
                let decks = load_decks_from(&env_check::cardnews_decks_file_path()).unwrap_or_default();
                let treps = trend::load_trend_reports_from(&env_check::trend_reports_file_path())
                    .unwrap_or_default();
                let tsettings = trend::load_trend_settings_from(&env_check::trend_settings_file_path())
                    .unwrap_or_default();
                let qs = load_quality_store_from(&env_check::quality_store_file_path())
                    .unwrap_or_default();
                let cn_cfg = load_cardnews_config_from(&env_check::cardnews_config_file_path())
                    .map_err(|_| ())
                    .ok();
                Ok::<_, String>((biz, presets, posts, decks, treps, tsettings, qs, cn_cfg))
            }
        })
        .await
        .map_err(|e| format!("에이전트 컨텍스트 로드 실패: {}", e))??;

    let biz = biz_opt.ok_or_else(|| {
        format!(
            "연결된 업체({})를 찾을 수 없습니다. 업체정보를 확인해 주세요.",
            agent.business_id
        )
    })?;

    // Phase 2: Trend Research (25–45%)
    let biz_trends: Vec<TrendReport> = trend_reports
        .into_iter()
        .filter(|r| r.business_id.as_deref() == Some(biz.id.as_str()))
        .collect();
    let mut latest_trend: Option<TrendReport> = biz_trends.into_iter().next();
    let now_ms = now_epoch_ms();
    let refresh_ms = (agent.config.trend_refresh_days.max(1) as i64) * 86_400_000;
    let user_requested_trend = agent
        .pending_requests
        .iter()
        .any(|r| r.contains("트렌드") || r.contains("키워드"));
    let need_trend_refresh = user_requested_trend
        || latest_trend
            .as_ref()
            .map(|r| now_ms - r.updated_at >= refresh_ms)
            .unwrap_or(true);

    let mut refreshed_trend_this_cycle = false;
    let mut trend_report_id = latest_trend.as_ref().map(|r| r.id.clone());

    if need_trend_refresh {
        emit_agent_progress(
            app,
            agent_id,
            "trend",
            26,
            "네이버·구글 최신 트렌드 수집 및 기회 키워드 분석 중...",
            &biz.name,
            &mut progress_ctx,
        )
        .await;

        let seed_prompt = if !agent.config.goal.trim().is_empty() {
            format!("{} ({}) — {}", biz.name, biz.category, agent.config.goal)
        } else {
            format!("{} {} 최신 소비자 관심 트렌드", biz.name, biz.category)
        };
        let treq = TrendAnalyzeRequest {
            prompt: seed_prompt,
            manual_keywords: Vec::new(),
            range: "3m".to_string(),
            geo: "KR".to_string(),
            business_id: Some(biz.id.clone()),
            business_context: scheduler::build_business_context(Some(&biz), &agent.config.image_ref_mode),
            model: scheduler::resolve_scheduler_text_model(agent.config.text_model.as_deref()),
        };

        let app_cb = app.clone();
        let aid_cb = agent_id.to_string();
        match trend::analyze_trend_pipeline(&agy_path, &trend_settings, &treq, |pct, stage| {
            let scaled = 26u8.saturating_add(((pct as f32 / 100.0) * 18.0).round() as u8).min(44);
            crate::update_tray_progress(&app_cb, "agent", Some(scaled), Some(stage));
            let _ = app_cb.emit(
                "agent-progress",
                AgentProgressPayload {
                    agent_id: aid_cb.clone(),
                    phase: "trend".to_string(),
                    pct: scaled,
                    stage: stage.to_string(),
                    detail: String::new(),
                    running: true,
                },
            );
        })
        .await
        {
            Ok(report) => {
                let saved_rep = tokio::task::spawn_blocking(move || {
                    trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report)
                })
                .await
                .map_err(|e| format!("트렌드 저장 실패: {}", e))??;
                let _ = app.emit("trend-reports-updated", &saved_rep.id);
                trend_report_id = Some(saved_rep.id.clone());
                agent.last_trend_report_id = Some(saved_rep.id.clone());
                agent.last_trend_at = Some(saved_rep.updated_at);
                latest_trend = Some(saved_rep.clone());
                refreshed_trend_this_cycle = true;
                steps.push(AgentStepLog {
                    phase: "trend".to_string(),
                    label: "트렌드 분석".to_string(),
                    status: "ok".to_string(),
                    detail: format!(
                        "\"{}\" (키워드 {}개 · 추천 주제 {}개)",
                        saved_rep.title,
                        saved_rep.keywords.len(),
                        saved_rep.recommendations.len()
                    ),
                    timestamp: now_epoch_ms(),
                });
            }
            Err(err) => {
                partial_warn = true;
                steps.push(AgentStepLog {
                    phase: "trend".to_string(),
                    label: "트렌드 분석".to_string(),
                    status: "warn".to_string(),
                    detail: format!("트렌드 수집 실패(기존 데이터/업체정보로 계속 진행): {}", err),
                    timestamp: now_epoch_ms(),
                });
            }
        }
    } else {
        steps.push(AgentStepLog {
            phase: "trend".to_string(),
            label: "트렌드 분석".to_string(),
            status: "skipped".to_string(),
            detail: "최근 트렌드 리포트 유효 (재사용)".to_string(),
            timestamp: now_epoch_ms(),
        });
    }

    // Phase 3: AI Strategist (46–56%)
    emit_agent_progress(
        app,
        agent_id,
        "strategize",
        47,
        "AI 총괄 디렉터가 콘텐츠 전략 · 다음 일정 수립 중...",
        &biz.name,
        &mut progress_ctx,
    )
    .await;

    let biz_audits: Vec<QualityAudit> = quality_store
        .audits
        .iter()
        .filter(|a| a.business_id.as_deref() == Some(biz.id.as_str()))
        .take(6)
        .cloned()
        .collect();
    let blog_directives =
        quality::active_directive_lines_for(&quality_store.directives, Some(&biz.id), "blog");
    let sns_directives =
        quality::active_directive_lines_for(&quality_store.directives, Some(&biz.id), "sns");
    let biz_posts: Vec<SavedPost> = posts
        .into_iter()
        .filter(|p| p.business_id.as_deref() == Some(biz.id.as_str()))
        .collect();
    let biz_decks: Vec<CardNewsDeck> = decks
        .into_iter()
        .filter(|d| d.business_id.as_deref() == Some(biz.id.as_str()))
        .collect();

    let strat_prompt = build_strategist_prompt(
        &agent,
        Some(&biz),
        latest_trend.as_ref(),
        &biz_audits,
        &blog_directives,
        &sns_directives,
        &biz_posts,
        &biz_decks,
        now_epoch_ms(),
    );
    let eff_model = scheduler::resolve_scheduler_text_model(agent.config.text_model.as_deref());
    let strat_args = build_cli_args(&strat_prompt, eff_model.as_deref());
    let strat_stdout = run_agy_print_command(
        &agy_path,
        &strat_args,
        &std::env::temp_dir(),
        AGY_AGENT_TIMEOUT_SECS,
        "TIMEOUT|에이전트 전략 수립 시간이 초과되었습니다 (140초).",
    )
    .await?;
    let mut plan = parse_cycle_plan_json(&strat_stdout)?;

    // Optional second-chance fresh trend if strategist explicitly asked and Phase 2 didn't just refresh
    if plan.run_fresh_trend && !refreshed_trend_this_cycle && !plan.trend_seed_prompt.trim().is_empty()
    {
        let treq2 = TrendAnalyzeRequest {
            prompt: plan.trend_seed_prompt.clone(),
            manual_keywords: plan.trend_manual_keywords.clone(),
            range: "3m".to_string(),
            geo: "KR".to_string(),
            business_id: Some(biz.id.clone()),
            business_context: scheduler::build_business_context(Some(&biz), &agent.config.image_ref_mode),
            model: eff_model.clone(),
        };
        if let Ok(rep2) = trend::analyze_trend_pipeline(&agy_path, &trend_settings, &treq2, |_, _| {}).await {
            if let Ok(saved_rep2) = tokio::task::spawn_blocking(move || {
                trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), rep2)
            })
            .await
            .map_err(|e| e.to_string())
            .and_then(|r| r)
            {
                let _ = app.emit("trend-reports-updated", &saved_rep2.id);
                trend_report_id = Some(saved_rep2.id.clone());
                agent.last_trend_report_id = Some(saved_rep2.id.clone());
                agent.last_trend_at = Some(saved_rep2.updated_at);
            }
        }
    }

    // Filter tasks strictly by agent config
    plan.tasks.retain(|t| {
        (t.channel == "blog" && agent.config.enable_blog)
            || (t.channel == "cardnews" && agent.config.enable_cardnews)
    });

    steps.push(AgentStepLog {
        phase: "strategize".to_string(),
        label: "전략 기획".to_string(),
        status: "ok".to_string(),
        detail: format!(
            "{} (생성 계획 {}건)",
            if plan.strategy_focus.is_empty() {
                "이번 사이클 전략 수립 완료"
            } else {
                plan.strategy_focus.as_str()
            },
            plan.tasks.len()
        ),
        timestamp: now_epoch_ms(),
    });

    // Phase 4 & 5: Content Production, Consistency QC & Autonomy Gate (57–93%)
    let effective_preset = scheduler::resolve_effective_preset(&presets, None, None, Some(&biz));
    let mut temp_running = RunningJobInfo {
        job_id: scheduler::agent_schedule_job_id(agent_id),
        job_name: agent.name.clone(),
        action: ScheduleActionKind::RunContentAgent,
        stage: "콘텐츠 생성 준비 중...".to_string(),
        pct: 58,
        topic: None,
        title: None,
        business_id: Some(biz.id.clone()),
        post_id: None,
        started_at,
    };

    let mut created_post_id: Option<String> = None;
    let mut created_post_title: Option<String> = None;
    let mut created_deck_id: Option<String> = None;
    let mut created_deck_title: Option<String> = None;
    let mut published_url: Option<String> = None;

    for task in &plan.tasks {
        let composed_inst = scheduler::compose_instructions(
            effective_preset.as_ref().map(|pr| pr.text.as_str()),
            &agent.config.brand_voice,
            Some(&task.custom_prompt),
        );

        if task.channel == "blog" {
            emit_agent_progress(
                app,
                agent_id,
                "produce_blog",
                60,
                &format!("블로그 글 작성 중: {}", task.topic),
                &task.rationale,
                &mut progress_ctx,
            )
            .await;

            let blog_cfg = BlogJobConfig {
                model: eff_model.clone(),
                auto_image_count: agent.config.blog_image_count.min(5),
                image_provider: agent.config.image_provider.clone(),
                image_model: agent.config.image_model.clone(),
                image_ref_mode: agent.config.image_ref_mode.clone(),
                auto_confirm: agent.config.autonomy_mode != "approval",
            };
            temp_running.topic = Some(task.topic.clone());
            let gen_res = {
                let runner = progress_ctx.as_deref_mut().unwrap_or(&mut temp_running);
                scheduler::generate_blog_post_for_job(
                    app,
                    runner,
                    &agy_path,
                    &task.topic,
                    composed_inst,
                    Some(&biz),
                    &blog_cfg,
                )
                .await
            };

            match gen_res {
                Ok((saved_post, title)) => {
                    created_post_id = Some(saved_post.id.clone());
                    created_post_title = Some(title.clone());
                    let _ = app.emit("scheduler-posts-updated", &saved_post.id);
                    steps.push(AgentStepLog {
                        phase: "produce_blog".to_string(),
                        label: "블로그 생성".to_string(),
                        status: "ok".to_string(),
                        detail: format!("\"{}\" (이미지 {}장)", title, saved_post.images.len()),
                        timestamp: now_epoch_ms(),
                    });

                    // Autonomy Gate (Phase 5)
                    let mode_str = agent.config.autonomy_mode.as_str();
                    if mode_str == "full_auto" || mode_str == "draft_auto" {
                        let pub_mode = if mode_str == "full_auto" {
                            PublishMode::Publish
                        } else {
                            PublishMode::Draft
                        };
                        emit_agent_progress(
                            app,
                            agent_id,
                            "publish",
                            84,
                            &format!(
                                "{} {} 진행 중...",
                                agent.config.blog_platform,
                                if mode_str == "full_auto" {
                                    "자동 발행"
                                } else {
                                    "임시저장 업로드"
                                }
                            ),
                            &title,
                            &mut progress_ctx,
                        )
                        .await;
                        let up_cfg = UploadJobConfig {
                            platform: agent.config.blog_platform.clone(),
                            profile_id: agent.config.blog_profile_id.clone(),
                            blog_url: agent.config.blog_url.clone(),
                            blog_name: agent.config.blog_name.clone(),
                            mode: pub_mode,
                            visibility: agent.config.blog_visibility.clone(),
                            category: agent.config.blog_category.clone(),
                        };
                        match scheduler::publish_saved_post_for_job(
                            app,
                            &saved_post,
                            Some(&biz.id),
                            &up_cfg,
                        )
                        .await
                        {
                            Ok(rec) => {
                                let _ = app.emit("scheduler-posts-updated", &saved_post.id);
                                if mode_str == "full_auto" {
                                    if let Some(ref url) = rec.post_url {
                                        published_url = Some(url.clone());
                                        let norm_url = url.trim().trim_end_matches('/').to_ascii_lowercase();
                                        if !agent.tracked_posts.iter().any(|t| {
                                            t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_url
                                        }) {
                                            agent.tracked_posts.insert(
                                                0,
                                                TrackedContentItem {
                                                    id: format!("trk_{}", rec.uploaded_at),
                                                    channel: "blog".to_string(),
                                                    platform: normalize_platform(&rec.platform).to_string(),
                                                    source_id: Some(saved_post.id.clone()),
                                                    profile_id: rec.profile_id.clone(),
                                                    url: url.clone(),
                                                    title: title.clone(),
                                                    content_excerpt: strip_html_to_excerpt(&saved_post.html, 700),
                                                    published_at: rec.uploaded_at,
                                                    checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                                                    audited_checkpoints: Vec::new(),
                                                    last_audit_id: None,
                                                    last_audited_at: None,
                                                    last_verdict_code: None,
                                                    last_score: None,
                                                    last_views: None,
                                                    last_likes: None,
                                                    last_comments: None,
                                                },
                                            );
                                        }
                                    }
                                }
                                steps.push(AgentStepLog {
                                    phase: "publish".to_string(),
                                    label: if mode_str == "full_auto" {
                                        "블로그 자동 발행"
                                    } else {
                                        "블로그 임시저장"
                                    }
                                    .to_string(),
                                    status: "ok".to_string(),
                                    detail: rec
                                        .post_url
                                        .clone()
                                        .unwrap_or_else(|| format!("{} 업로드 완료", rec.platform)),
                                    timestamp: now_epoch_ms(),
                                });
                            }
                            Err(err) => {
                                partial_warn = true;
                                steps.push(AgentStepLog {
                                    phase: "publish".to_string(),
                                    label: "블로그 업로드 실패".to_string(),
                                    status: "warn".to_string(),
                                    detail: format!("생성은 완료되었으나 업로드 실패(승인 대기로 전환): {}", err),
                                    timestamp: now_epoch_ms(),
                                });
                                let now_i = now_epoch_ms();
                                ensure_inbox_item_dedup(
                                    &mut agent.inbox,
                                    AgentInboxItem {
                                        id: format!("inb_pub_{}", now_i),
                                        kind: "approval_publish".to_string(),
                                        status: "open".to_string(),
                                        title: format!("발행 승인 필요 (업로드 재시도): {}", title),
                                        summary: strip_html_to_excerpt(&saved_post.html, 180),
                                        post_id: Some(saved_post.id.clone()),
                                        deck_id: None,
                                        audit_id: None,
                                        tracked_id: None,
                                        url: None,
                                        question: Some("검토 후 발행을 승인할까요?".to_string()),
                                        rationale: Some(format!("자동 업로드 실패: {}", err)),
                                        created_at: now_i,
                                        resolved_at: None,
                                    },
                                );
                            }
                        }
                    } else {
                        let now_i = now_epoch_ms();
                        ensure_inbox_item_dedup(
                            &mut agent.inbox,
                            AgentInboxItem {
                                id: format!("inb_pub_{}", now_i),
                                kind: "approval_publish".to_string(),
                                status: "open".to_string(),
                                title: format!("발행 승인 대기: {}", title),
                                summary: strip_html_to_excerpt(&saved_post.html, 180),
                                post_id: Some(saved_post.id.clone()),
                                deck_id: None,
                                audit_id: None,
                                tracked_id: None,
                                url: None,
                                question: Some("초안을 확인하고 바로 발행 또는 임시저장할까요?".to_string()),
                                rationale: Some(task.rationale.clone()),
                                created_at: now_i,
                                resolved_at: None,
                            },
                        );
                        steps.push(AgentStepLog {
                            phase: "publish".to_string(),
                            label: "발행 승인 요청".to_string(),
                            status: "ok".to_string(),
                            detail: "인박스에 발행 승인 대기 등록 완료".to_string(),
                            timestamp: now_epoch_ms(),
                        });
                    }
                }
                Err(err) => {
                    partial_warn = true;
                    steps.push(AgentStepLog {
                        phase: "produce_blog".to_string(),
                        label: "블로그 생성 실패".to_string(),
                        status: "warn".to_string(),
                        detail: err,
                        timestamp: now_epoch_ms(),
                    });
                }
            }
        } else if task.channel == "cardnews" {
            emit_agent_progress(
                app,
                agent_id,
                "produce_cardnews",
                72,
                &format!("카드뉴스 기획·이미지 생성 중: {}", task.topic),
                &task.rationale,
                &mut progress_ctx,
            )
            .await;

            let resolved_mode_id = if agent.config.cardnews_mode_id == "auto" {
                let candidate = task.cardnews_mode_id.as_deref().unwrap_or("info_card");
                let valid = cardnews_cfg
                    .as_ref()
                    .map(|cfg| cfg.modes.iter().any(|m| m.id == candidate))
                    .unwrap_or_else(|| {
                        matches!(
                            candidate,
                            "info_card" | "swipe_comic" | "magazine_photo" | "checklist_tips"
                        )
                    });
                if valid {
                    candidate.to_string()
                } else {
                    "info_card".to_string()
                }
            } else {
                agent.config.cardnews_mode_id.clone()
            };

            let cn_cfg = CardNewsJobConfig {
                mode_id: resolved_mode_id,
                spec_id: agent.config.cardnews_spec_id.clone(),
                slide_count: agent.config.cardnews_slide_count.clamp(3, 10),
                layout_mode: "single".to_string(),
                enrich_story: true,
                generate_images: agent.config.cardnews_generate_images,
                image_provider: agent.config.image_provider.clone(),
                image_model: agent.config.image_model.clone(),
                model: eff_model.clone(),
            };
            temp_running.topic = Some(task.topic.clone());
            let cn_res = {
                let runner = progress_ctx.as_deref_mut().unwrap_or(&mut temp_running);
                scheduler::generate_cardnews_for_job(
                    app,
                    runner,
                    &agy_path,
                    &task.topic,
                    composed_inst,
                    Some(&biz),
                    &cn_cfg,
                )
                .await
            };

            match cn_res {
                Ok(mut deck) => {
                    let mut qc_note = String::new();
                    if agent.config.cardnews_run_consistency_qc {
                        let ready_img_count = deck
                            .slides
                            .iter()
                            .filter(|s| s.image_path.as_deref().map(|p| !p.is_empty()).unwrap_or(false))
                            .count();
                        if ready_img_count >= 2 {
                            emit_agent_progress(
                                app,
                                agent_id,
                                "produce_cardnews",
                                81,
                                "카드뉴스 AI 일관성 검수 중...",
                                &deck.title,
                                &mut progress_ctx,
                            )
                            .await;
                            match review_cardnews_consistency(
                                &agy_path,
                                &deck,
                                eff_model.as_deref(),
                                &env_check::cardnews_images_dir(),
                                &[],
                            )
                            .await
                            {
                                Ok(report) => {
                                    qc_note = format!(" · 일관성 점수 {}점", report.overall_score);
                                    deck.consistency = Some(report);
                                    let deck_to_save = deck.clone();
                                    if let Ok(Ok(saved_deck)) = tokio::task::spawn_blocking(move || {
                                        upsert_deck_in(
                                            &env_check::cardnews_decks_file_path(),
                                            deck_to_save,
                                        )
                                    })
                                    .await
                                    {
                                        deck = saved_deck;
                                    }
                                }
                                Err(err) => {
                                    partial_warn = true;
                                    steps.push(AgentStepLog {
                                        phase: "produce_cardnews".to_string(),
                                        label: "카드뉴스 QC 경고".to_string(),
                                        status: "warn".to_string(),
                                        detail: format!("일관성 검수 건너뜀: {}", err),
                                        timestamp: now_epoch_ms(),
                                    });
                                }
                            }
                        }
                    }

                    let _ = app.emit("scheduler-cardnews-updated", &deck.id);
                    created_deck_id = Some(deck.id.clone());
                    created_deck_title = Some(deck.title.clone());

                    let now_i = now_epoch_ms();
                    ensure_inbox_item_dedup(
                        &mut agent.inbox,
                        AgentInboxItem {
                            id: format!("inb_cn_{}", now_i),
                            kind: "cardnews_ready".to_string(),
                            status: "open".to_string(),
                            title: format!("카드뉴스 제작 완료: {}", deck.title),
                            summary: format!(
                                "{}장 슬라이드 · 캡션 준비 완료{}",
                                deck.slides.len(),
                                qc_note
                            ),
                            post_id: None,
                            deck_id: Some(deck.id.clone()),
                            audit_id: None,
                            tracked_id: None,
                            url: None,
                            question: Some(
                                "내보내어 SNS에 업로드한 뒤 게시물 URL을 등록하면 D+3/D+7 성과를 자동 분석합니다.".to_string(),
                            ),
                            rationale: Some(task.rationale.clone()),
                            created_at: now_i,
                            resolved_at: None,
                        },
                    );
                    steps.push(AgentStepLog {
                        phase: "produce_cardnews".to_string(),
                        label: "카드뉴스 제작".to_string(),
                        status: "ok".to_string(),
                        detail: format!(
                            "\"{}\" ({}장{})",
                            deck.title,
                            deck.slides.len(),
                            qc_note
                        ),
                        timestamp: now_epoch_ms(),
                    });
                }
                Err(err) => {
                    partial_warn = true;
                    steps.push(AgentStepLog {
                        phase: "produce_cardnews".to_string(),
                        label: "카드뉴스 생성 실패".to_string(),
                        status: "warn".to_string(),
                        detail: err,
                        timestamp: now_epoch_ms(),
                    });
                }
            }
        }
    }

    // Phase 6: Adapt & Sync Next Schedule (94–100%)
    emit_agent_progress(
        app,
        agent_id,
        "schedule",
        95,
        "성과·트렌드 기반 다음 사이클 스케줄 계산 및 동기화 중...",
        &plan.next_schedule.next_focus_preview,
        &mut progress_ctx,
    )
    .await;

    let finished_at = now_epoch_ms();
    let next_run_at = if agent.enabled {
        Some(compute_agent_next_run_at(
            Local::now(),
            plan.next_schedule.recommended_delay_hours,
            Some(&plan.next_schedule.recommended_time_hhmm),
            &agent.config,
        ))
    } else {
        None
    };

    let mut summary_parts = Vec::new();
    if audited_count > 0 {
        summary_parts.push(format!("성과 점검 {}건", audited_count));
    }
    if let Some(ref t) = created_post_title {
        summary_parts.push(format!("블로그 \"{}\"", t));
    }
    if let Some(ref t) = created_deck_title {
        summary_parts.push(format!("카드뉴스 \"{}\"", t));
    }
    if summary_parts.is_empty() {
        summary_parts.push("전략 점검 및 스케줄 재조정".to_string());
    }
    let summary_text = summary_parts.join(" · ");

    let run_status = if partial_warn {
        "partial".to_string()
    } else {
        "success".to_string()
    };

    let run_record = AgentRunRecord {
        id: format!("run_{}", started_at),
        agent_id: agent.id.clone(),
        trigger: if manual {
            "manual".to_string()
        } else {
            "scheduled".to_string()
        },
        status: run_status,
        started_at,
        finished_at,
        summary: summary_text.clone(),
        strategy_focus: plan.strategy_focus.clone(),
        trend_report_id,
        created_post_id,
        created_post_title,
        created_deck_id,
        created_deck_title,
        published_url,
        audited_count,
        applied_directives_count,
        next_run_at,
        next_schedule_reason: plan.next_schedule.schedule_reason.clone(),
        steps: steps.clone(),
    };

    agent.pending_requests.clear();
    if !plan.situation_diagnosis.trim().is_empty() {
        agent.strategy_summary = plan.situation_diagnosis.clone();
    }
    if !plan.strategy_focus.trim().is_empty() {
        agent.strategy_focus = plan.strategy_focus.clone();
    }
    agent.last_run_at = Some(finished_at);
    agent.next_run_at = next_run_at;
    agent.next_focus_preview = plan.next_schedule.next_focus_preview.clone();
    agent.next_schedule_reason = plan.next_schedule.schedule_reason.clone();
    agent.updated_at = finished_at;
    agent.runs.insert(0, run_record.clone());
    if agent.runs.len() > MAX_AGENT_RUNS {
        agent.runs.truncate(MAX_AGENT_RUNS);
    }

    let saved_agent = save_agent_snapshot(app, agent).await?;
    sync_agent_with_scheduler(app, &saved_agent).await?;

    let _ = app.emit("agent-store-updated", &saved_agent.id);
    if !crate::is_main_window_focused(app) {
        crate::send_desktop_notification(
            app,
            "BlogPoster AI 에이전트 — 사이클 완료",
            &format!("[{}] {}", saved_agent.name, summary_text),
        );
    }

    _run_guard.finish();
    Ok(run_record)
}

pub(crate) async fn sync_agent_with_scheduler(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    if agent.business_id.trim().is_empty() {
        let _guard = state.scheduler_store_lock.lock().await;
        let aid = agent.id.clone();
        let _ = tokio::task::spawn_blocking(move || {
            scheduler::remove_agent_schedule_job_in(&env_check::scheduler_file_path(), &aid)
        })
        .await;
        state.scheduler_notify.notify_one();
        let _ = app.emit("scheduler-state-changed", "");
        return Ok(());
    }
    {
        let _guard = state.scheduler_store_lock.lock().await;
        let aid = agent.id.clone();
        let bid = agent.business_id.clone();
        let name = agent.name.clone();
        let enabled = agent.enabled;
        let next_run_at = agent.next_run_at;
        let pref_time = agent.config.preferred_time.clone();
        let weekdays = agent.config.active_weekdays.clone();
        tokio::task::spawn_blocking(move || {
            scheduler::upsert_agent_schedule_job_in(
                &env_check::scheduler_file_path(),
                &aid,
                &bid,
                &name,
                enabled,
                next_run_at,
                &pref_time,
                &weekdays,
            )
        })
        .await
        .map_err(|e| format!("스케줄러 동기화 작업 실패: {}", e))??;
    }
    state.scheduler_notify.notify_one();
    let _ = app.emit("scheduler-state-changed", "");
    Ok(())
}

// ---------- Inbox & Chat Actions ----------

pub(crate) async fn approve_inbox_publish(
    app: &tauri::AppHandle,
    agent_id: &str,
    inbox_id: &str,
    mode_str: &str,
) -> Result<ContentAgent, String> {
    let mut agent = load_agent_by_id(app, agent_id).await?;
    let inbox_idx = agent
        .inbox
        .iter()
        .position(|i| i.id == inbox_id)
        .ok_or_else(|| "해당 인박스 항목을 찾지 못했습니다.".to_string())?;
    let post_id = agent.inbox[inbox_idx]
        .post_id
        .clone()
        .ok_or_else(|| "승인할 블로그 글 ID가 없습니다.".to_string())?;

    let post = tokio::task::spawn_blocking({
        let pid = post_id.clone();
        move || {
            load_posts_from(&env_check::posts_file_path())?
                .into_iter()
                .find(|p| p.id == pid)
                .ok_or_else(|| format!("저장된 글을 찾지 못했습니다: {}", pid))
        }
    })
    .await
    .map_err(|e| format!("글 조회 실패: {}", e))??;

    let pub_mode = if mode_str.trim().eq_ignore_ascii_case("draft") {
        PublishMode::Draft
    } else {
        PublishMode::Publish
    };
    let up_cfg = UploadJobConfig {
        platform: agent.config.blog_platform.clone(),
        profile_id: agent.config.blog_profile_id.clone(),
        blog_url: agent.config.blog_url.clone(),
        blog_name: agent.config.blog_name.clone(),
        mode: pub_mode.clone(),
        visibility: agent.config.blog_visibility.clone(),
        category: agent.config.blog_category.clone(),
    };

    let record =
        scheduler::publish_saved_post_for_job(app, &post, Some(&agent.business_id), &up_cfg).await?;
    let _ = tokio::task::spawn_blocking({
        let pid = post.id.clone();
        move || set_post_confirmed_in(&env_check::posts_file_path(), &pid, true)
    })
    .await;

    let now = now_epoch_ms();
    if matches!(pub_mode, PublishMode::Publish) {
        if let Some(ref url) = record.post_url {
            let norm_url = url.trim().trim_end_matches('/').to_ascii_lowercase();
            if !agent
                .tracked_posts
                .iter()
                .any(|t| t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_url)
            {
                agent.tracked_posts.insert(
                    0,
                    TrackedContentItem {
                        id: format!("trk_{}", record.uploaded_at),
                        channel: "blog".to_string(),
                        platform: normalize_platform(&record.platform).to_string(),
                        source_id: Some(post.id.clone()),
                        profile_id: record.profile_id.clone(),
                        url: url.clone(),
                        title: post.title.clone(),
                        content_excerpt: strip_html_to_excerpt(&post.html, 700),
                        published_at: record.uploaded_at,
                        checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                        audited_checkpoints: Vec::new(),
                        last_audit_id: None,
                        last_audited_at: None,
                        last_verdict_code: None,
                        last_score: None,
                        last_views: None,
                        last_likes: None,
                        last_comments: None,
                    },
                );
            }
            agent.inbox[inbox_idx].url = Some(url.clone());
        }
    }
    agent.inbox[inbox_idx].status = "resolved".to_string();
    agent.inbox[inbox_idx].resolved_at = Some(now);
    agent.updated_at = now;

    let saved = save_agent_snapshot(app, agent).await?;
    let _ = app.emit("scheduler-posts-updated", &post_id);
    let _ = app.emit("agent-store-updated", agent_id);
    Ok(saved)
}

pub(crate) async fn respond_inbox_item(
    app: &tauri::AppHandle,
    agent_id: &str,
    inbox_id: &str,
    action: &str,
    conversion_status: Option<&str>,
    note: Option<&str>,
    views: Option<u64>,
) -> Result<ContentAgent, String> {
    let mut agent = load_agent_by_id(app, agent_id).await?;
    let idx = agent
        .inbox
        .iter()
        .position(|i| i.id == inbox_id)
        .ok_or_else(|| "해당 인박스 항목을 찾지 못했습니다.".to_string())?;
    let item = agent.inbox[idx].clone();
    let now = now_epoch_ms();

    if action.trim().eq_ignore_ascii_case("dismiss") {
        agent.inbox[idx].status = "dismissed".to_string();
        agent.inbox[idx].resolved_at = Some(now);
        agent.updated_at = now;
        let saved = save_agent_snapshot(app, agent).await?;
        let _ = app.emit("agent-store-updated", agent_id);
        return Ok(saved);
    }

    let audit_id = item
        .audit_id
        .clone()
        .ok_or_else(|| "연결된 성과 진단(Audit) ID가 없습니다.".to_string())?;

    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string())?;

    let (mut audit, biz, history) = tokio::task::spawn_blocking({
        let aid = audit_id.clone();
        let biz_id = agent.business_id.clone();
        move || {
            let store = load_quality_store_from(&env_check::quality_store_file_path())?;
            let target = store
                .audits
                .iter()
                .find(|a| a.id == aid)
                .cloned()
                .ok_or_else(|| format!("품질 평가 항목을 찾지 못했습니다: {}", aid))?;
            let hist: Vec<QualityAudit> = store
                .audits
                .into_iter()
                .filter(|a| {
                    a.id != aid
                        && a.business_id.as_deref() == Some(biz_id.as_str())
                        && a.channel == target.channel
                        && a.diagnosis.is_some()
                })
                .take(5)
                .collect();
            let biz = load_businesses_from(&env_check::businesses_file_path())
                .unwrap_or_default()
                .into_iter()
                .find(|b| b.id == biz_id);
            Ok::<_, String>((target, biz, hist))
        }
    })
    .await
    .map_err(|e| format!("품질 평가 로드 실패: {}", e))??;

    if action.trim().eq_ignore_ascii_case("conversion") {
        let st = match conversion_status
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "yes" => "yes",
            "no" => "no",
            _ => return Err("INVALID_INPUT|문의전환 응답은 yes 또는 no여야 합니다.".to_string()),
        };
        audit.conversion_feedback.status = st.to_string();
        audit.conversion_feedback.note = note.unwrap_or("").trim().to_string();
        audit.conversion_feedback.answered_at = Some(now);
    } else if action.trim().eq_ignore_ascii_case("views") {
        let v = views.ok_or_else(|| "INVALID_INPUT|조회수 숫자를 입력해 주세요.".to_string())?;
        audit.metrics.views = Some(v);
        audit.metrics.collected_at = now;
    } else {
        return Err(format!("지원하지 않는 인박스 응답 유형입니다: {}", action));
    }

    let diag = evaluate_quality_with_ai(
        &agy_path,
        &audit,
        biz.as_ref(),
        &history,
        agent.config.text_model.as_deref(),
    )
    .await?;

    if diag.verdict_code == "ask_conversion" && audit.conversion_feedback.status == "unasked" {
        audit.conversion_feedback.status = "pending".to_string();
    }
    audit.diagnosis = Some(diag.clone());
    audit.updated_at = now_epoch_ms();

    let should_apply =
        diag.verdict_code != "ask_conversion" && !diag.suggested_directives.is_empty();
    let saved_audit = tokio::task::spawn_blocking({
        let to_save = audit.clone();
        let sug = diag.suggested_directives.clone();
        move || {
            let qpath = env_check::quality_store_file_path();
            let out = upsert_audit_in(&qpath, to_save)?;
            if should_apply {
                apply_suggested_directives_in(
                    &qpath,
                    &out.id,
                    out.business_id.as_deref(),
                    &out.channel,
                    &sug,
                )?;
            }
            Ok::<_, String>(out)
        }
    })
    .await
    .map_err(|e| format!("재평가 저장 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", &saved_audit.id);

    if let Some(ref tid) = item.tracked_id {
        if let Some(trk) = agent.tracked_posts.iter_mut().find(|t| &t.id == tid) {
            trk.last_verdict_code = Some(diag.verdict_code.clone());
            trk.last_score = Some(diag.score);
            trk.last_views = saved_audit.metrics.views;
            trk.last_audited_at = Some(saved_audit.updated_at);
        }
    }

    agent.inbox[idx].status = "resolved".to_string();
    agent.inbox[idx].resolved_at = Some(now_epoch_ms());

    if action.trim().eq_ignore_ascii_case("views") && diag.verdict_code == "ask_conversion" {
        let now2 = now_epoch_ms();
        let q = diag.conversion_question.clone().unwrap_or_else(|| {
            "조회수와 반응이 모두 좋습니다. 실제 문의전환이 잘 되나요?".to_string()
        });
        ensure_inbox_item_dedup(
            &mut agent.inbox,
            AgentInboxItem {
                id: format!("inb_conv_{}", now2),
                kind: "ask_conversion".to_string(),
                status: "open".to_string(),
                title: format!("문의전환 확인: {}", saved_audit.title),
                summary: diag.summary.clone(),
                post_id: saved_audit.source_id.clone(),
                deck_id: None,
                audit_id: Some(saved_audit.id.clone()),
                tracked_id: item.tracked_id.clone(),
                url: Some(saved_audit.url.clone()),
                question: Some(q),
                rationale: Some(diag.verdict_label.clone()),
                created_at: now2,
                resolved_at: None,
            },
        );
    }

    agent.updated_at = now_epoch_ms();
    let saved = save_agent_snapshot(app, agent).await?;
    let _ = app.emit("agent-store-updated", agent_id);
    Ok(saved)
}

pub(crate) async fn register_tracked_url(
    app: &tauri::AppHandle,
    agent_id: &str,
    url: &str,
    channel: Option<&str>,
    platform: Option<&str>,
    source_id: Option<&str>,
    title: Option<&str>,
    inbox_id: Option<&str>,
) -> Result<ContentAgent, String> {
    let validated = crate::validate_external_url(url)?;
    let mut agent = load_agent_by_id(app, agent_id).await?;
    let (det_plat, det_ch) = quality::detect_platform_from_url(&validated);
    let eff_plat = platform
        .map(normalize_platform)
        .filter(|p| *p != "other")
        .unwrap_or(det_plat);
    let eff_ch = channel
        .map(normalize_channel)
        .unwrap_or(det_ch);
    let now = now_epoch_ms();
    let norm_url = validated.trim().trim_end_matches('/').to_ascii_lowercase();

    if let Some(existing) = agent
        .tracked_posts
        .iter_mut()
        .find(|t| t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_url)
    {
        if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
            existing.title = t.to_string();
        }
        existing.channel = eff_ch.to_string();
        existing.platform = eff_plat.to_string();
    } else {
        agent.tracked_posts.insert(
            0,
            TrackedContentItem {
                id: format!("trk_ext_{}", now),
                channel: eff_ch.to_string(),
                platform: eff_plat.to_string(),
                source_id: clean_opt(source_id),
                profile_id: None,
                url: validated.clone(),
                title: title
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("외부 게시물")
                    .to_string(),
                content_excerpt: String::new(),
                published_at: now,
                checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                audited_checkpoints: Vec::new(),
                last_audit_id: None,
                last_audited_at: None,
                last_verdict_code: None,
                last_score: None,
                last_views: None,
                last_likes: None,
                last_comments: None,
            },
        );
    }

    if let Some(iid) = inbox_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(inb) = agent.inbox.iter_mut().find(|i| i.id == iid) {
            inb.url = Some(validated);
            inb.status = "resolved".to_string();
            inb.resolved_at = Some(now);
        }
    }

    agent.updated_at = now;
    let saved = save_agent_snapshot(app, agent).await?;
    let _ = app.emit("agent-store-updated", agent_id);
    Ok(saved)
}

pub(crate) async fn chat_with_agent(
    app: &tauri::AppHandle,
    agent_id: &str,
    user_message: &str,
    attached_image_paths: &[String],
) -> Result<(ContentAgent, AgentChatReply), String> {
    let trimmed = user_message.trim();
    if trimmed.is_empty() {
        return Err("INVALID_INPUT|메시지를 입력해 주세요.".to_string());
    }

    let _run_guard = AgentRunCleanupGuard::new(app, agent_id);
    let mut dummy_ctx: Option<&mut RunningJobInfo> = None;

    let mut agent = load_agent_by_id(app, agent_id).await?;
    let user_msg_ts = now_epoch_ms();
    let clean_attached: Vec<String> = attached_image_paths
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Persist user message immediately so the chat stream shows it right away
    agent.messages.push(AgentMessage {
        id: format!("msg_u_{}", user_msg_ts),
        role: "user".to_string(),
        text: trimmed.to_string(),
        actions_summary: Vec::new(),
        attached_images: clean_attached
            .iter()
            .filter_map(|p| Path::new(p).file_name().and_then(|n| n.to_str()).map(str::to_string))
            .collect(),
        tool_results: Vec::new(),
        suggested_followups: Vec::new(),
        created_at: user_msg_ts,
    });
    agent.updated_at = user_msg_ts;
    agent = save_agent_snapshot(app, agent).await?;
    let _ = app.emit("agent-store-updated", agent_id);

    emit_agent_progress(
        app,
        agent_id,
        "chat",
        10,
        "에이전트가 요청을 분석하고 있습니다...",
        trimmed,
        &mut dummy_ctx,
    )
    .await;

    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string())?;

    let (biz_opt, audits, latest_trend, recent_posts, recent_decks) =
        tokio::task::spawn_blocking({
            let biz_id = agent.business_id.clone();
            move || {
                let biz = if biz_id.is_empty() {
                    None
                } else {
                    load_businesses_from(&env_check::businesses_file_path())
                        .unwrap_or_default()
                        .into_iter()
                        .find(|b| b.id == biz_id)
                };
                let audits: Vec<QualityAudit> = if biz_id.is_empty() {
                    Vec::new()
                } else {
                    load_quality_store_from(&env_check::quality_store_file_path())
                        .unwrap_or_default()
                        .audits
                        .into_iter()
                        .filter(|a| a.business_id.as_deref() == Some(biz_id.as_str()))
                        .take(4)
                        .collect()
                };
                let tr = if biz_id.is_empty() {
                    None
                } else {
                    trend::load_trend_reports_from(&env_check::trend_reports_file_path())
                        .unwrap_or_default()
                        .into_iter()
                        .find(|r| r.business_id.as_deref() == Some(biz_id.as_str()))
                };
                let posts: Vec<SavedPost> = if biz_id.is_empty() {
                    Vec::new()
                } else {
                    load_posts_from(&env_check::posts_file_path())
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|p| p.business_id.as_deref() == Some(biz_id.as_str()))
                        .take(5)
                        .collect()
                };
                let decks: Vec<CardNewsDeck> = if biz_id.is_empty() {
                    Vec::new()
                } else {
                    load_decks_from(&env_check::cardnews_decks_file_path())
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|d| d.business_id.as_deref() == Some(biz_id.as_str()))
                        .take(4)
                        .collect()
                };
                (biz, audits, tr, posts, decks)
            }
        })
        .await
        .map_err(|e| format!("대화 컨텍스트 로드 실패: {}", e))?;

    let prompt = build_chat_prompt(
        &agent,
        biz_opt.as_ref(),
        &audits,
        latest_trend.as_ref(),
        &clean_attached,
        &recent_posts,
        &recent_decks,
        trimmed,
    );
    let model = scheduler::resolve_scheduler_text_model(agent.config.text_model.as_deref());
    let args = build_cli_args(&prompt, model.as_deref());
    let stdout = run_agy_print_command(
        &agy_path,
        &args,
        &std::env::temp_dir(),
        AGY_AGENT_TIMEOUT_SECS,
        "TIMEOUT|에이전트 대화 응답 시간이 초과되었습니다 (140초).",
    )
    .await?;
    let parsed = parse_chat_reply_json(&stdout)?;

    let mut actions_summary: Vec<String> = Vec::new();
    let mut tool_results: Vec<AgentToolResult> = Vec::new();

    let now_base = now_epoch_ms();
    if let Some(ref req_line) = parsed.add_pending_request {
        if !agent.pending_requests.iter().any(|r| r == req_line) {
            agent.pending_requests.push(req_line.clone());
        }
        actions_summary.push(format!("다음 사이클 반영 요청 추가: {}", req_line));
    }
    if let Some(ref new_goal) = parsed.update_goal {
        agent.config.goal = new_goal.clone();
        actions_summary.push(format!("운영 목표 변경: {}", new_goal));
    }
    if let Some(ref dir) = parsed.add_directive {
        let ch = parsed
            .directive_channel
            .as_deref()
            .unwrap_or("blog")
            .to_string();
        let d_obj = QualityDirective {
            id: format!("qdir_chat_{}", now_base),
            business_id: if agent.business_id.is_empty() {
                None
            } else {
                Some(agent.business_id.clone())
            },
            channel: ch.clone(),
            category: dir.category.clone(),
            rule_text: dir.rule_text.clone(),
            reason: dir.reason.clone(),
            source_audit_id: None,
            active: true,
            created_at: now_base,
            updated_at: now_base,
        };
        let _ = tokio::task::spawn_blocking(move || {
            upsert_directive_in(&env_check::quality_store_file_path(), d_obj)
        })
        .await;
        let _ = app.emit("quality-store-updated", "");
        actions_summary.push(format!("개선 지침({}) 추가: {}", ch, dir.rule_text));
    }

    let total_tools = parsed.tool_calls.len().max(1);
    for (t_idx, tc) in parsed.tool_calls.iter().enumerate() {
        let pct = 20u8
            .saturating_add((((t_idx + 1) as f32 / total_tools as f32) * 70.0).round() as u8)
            .min(92);
        let args_obj = &tc.args;

        match tc.tool.as_str() {
            "create_or_update_business" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "tool",
                    pct,
                    "업체정보를 등록·연결하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let now_b = now_epoch_ms();
                let name = args_obj
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let category = args_obj
                    .get("category")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_string);
                let description = args_obj
                    .get("description")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_string);

                let existing_biz_id = clean_opt(Some(&agent.business_id));
                let attach_copy = clean_attached.clone();
                let res = tokio::task::spawn_blocking(move || {
                    let bpath = env_check::businesses_file_path();
                    let existing = existing_biz_id.as_deref().and_then(|bid| {
                        load_businesses_from(&bpath)
                            .unwrap_or_default()
                            .into_iter()
                            .find(|b| b.id == bid)
                    });
                    let mut profile = if let Some(mut ex) = existing {
                        if let Some(n) = name {
                            ex.name = n;
                        }
                        if let Some(c) = category {
                            if !c.is_empty() {
                                ex.category = c;
                            }
                        }
                        if let Some(d) = description {
                            if !d.is_empty() {
                                ex.description = d;
                            }
                        }
                        ex.updated_at = now_b;
                        ex
                    } else {
                        let new_id = format!("biz_{}", now_b);
                        let resolved_name = name.ok_or_else(|| {
                            "INVALID_INPUT|등록할 업체명을 말씀해 주세요.".to_string()
                        })?;
                        BusinessProfile {
                            id: new_id,
                            name: resolved_name,
                            category: category.unwrap_or_default(),
                            description: description.unwrap_or_default(),
                            images: Vec::new(),
                            default_preset_id: None,
                            extra_profiles: Vec::new(),
                            created_at: now_b,
                            updated_at: now_b,
                        }
                    };
                    if !attach_copy.is_empty() {
                        if let Ok(imported) = crate::business::import_business_images_into(
                            &env_check::business_images_dir(),
                            &profile.id,
                            &attach_copy,
                        ) {
                            for im in imported {
                                profile.images.push(crate::business::BusinessImage {
                                    id: im.id,
                                    path: im.path,
                                    label: im.label,
                                });
                            }
                        }
                    }
                    crate::business::upsert_business_in(&bpath, profile)
                })
                .await
                .map_err(|e| format!("업체 저장 작업 실패: {}", e))?;

                match res {
                    Ok(saved_biz) => {
                        agent.business_id = saved_biz.id.clone();
                        if agent.name == "새 콘텐츠 에이전트" || agent.name == "콘텐츠 총괄 에이전트" {
                            agent.name = format!("{} 총괄 에이전트", saved_biz.name);
                        }
                        let _ = app.emit("businesses-updated", &saved_biz.id);
                        actions_summary.push(format!("업체 연결: {}", saved_biz.name));
                        tool_results.push(AgentToolResult {
                            tool: "create_or_update_business".to_string(),
                            status: "ok".to_string(),
                            title: format!("업체 등록·연결 완료: {}", saved_biz.name),
                            detail: format!(
                                "{} · 참고 사진 {}장",
                                if saved_biz.category.is_empty() {
                                    "업종 미지정"
                                } else {
                                    saved_biz.category.as_str()
                                },
                                saved_biz.images.len()
                            ),
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "create_or_update_business".to_string(),
                            status: "error".to_string(),
                            title: "업체 등록 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
            }
            "update_agent_config" => {
                if let Some(m) = args_obj.get("autonomy_mode").and_then(Value::as_str) {
                    agent.config.autonomy_mode = normalize_autonomy_mode(m);
                }
                if let Some(b) = args_obj.get("enable_blog").and_then(Value::as_bool) {
                    agent.config.enable_blog = b;
                }
                if let Some(b) = args_obj.get("enable_cardnews").and_then(Value::as_bool) {
                    agent.config.enable_cardnews = b;
                }
                if let Some(p) = args_obj.get("blog_platform").and_then(Value::as_str) {
                    agent.config.blog_platform = if p.trim().eq_ignore_ascii_case("tistory") {
                        "tistory".to_string()
                    } else {
                        "naver".to_string()
                    };
                }
                if let Some(u) = args_obj.get("blog_url").and_then(Value::as_str) {
                    agent.config.blog_url = clean_opt(Some(u));
                }
                if let Some(n) = args_obj.get("blog_image_count").and_then(Value::as_u64) {
                    agent.config.blog_image_count = (n as usize).min(5);
                }
                if let Some(m) = args_obj.get("cardnews_mode_id").and_then(Value::as_str) {
                    if !m.trim().is_empty() {
                        agent.config.cardnews_mode_id = m.trim().to_string();
                    }
                }
                if let Some(n) = args_obj.get("cardnews_slide_count").and_then(Value::as_u64) {
                    agent.config.cardnews_slide_count = (n as usize).clamp(3, 10);
                }
                if let Some(n) = args_obj.get("min_interval_hours").and_then(Value::as_u64) {
                    agent.config.min_interval_hours = (n as u32).clamp(6, 336);
                }
                if let Some(n) = args_obj.get("max_interval_hours").and_then(Value::as_u64) {
                    agent.config.max_interval_hours = (n as u32).clamp(6, 336);
                }
                if let Some(t) = args_obj.get("preferred_time").and_then(Value::as_str) {
                    if scheduler::parse_hhmm(t).is_some() {
                        agent.config.preferred_time = t.trim().to_string();
                    }
                }
                if let Some(arr) = args_obj.get("active_weekdays").and_then(Value::as_array) {
                    let wds: Vec<u8> = arr
                        .iter()
                        .filter_map(|v| v.as_u64())
                        .map(|n| n as u8)
                        .filter(|d| (1..=7).contains(d))
                        .collect();
                    if !wds.is_empty() {
                        agent.config.active_weekdays = wds;
                    }
                }
                if let Some(g) = args_obj.get("goal").and_then(Value::as_str) {
                    agent.config.goal = g.trim().to_string();
                }
                if let Some(v) = args_obj.get("brand_voice").and_then(Value::as_str) {
                    agent.config.brand_voice = v.trim().to_string();
                }
                if let Some(en) = args_obj.get("enabled").and_then(Value::as_bool) {
                    agent.enabled = en;
                }
                agent.config = normalize_agent_config(agent.config);
                actions_summary.push("에이전트 운영 설정 변경".to_string());
                tool_results.push(AgentToolResult {
                    tool: "update_agent_config".to_string(),
                    status: "ok".to_string(),
                    title: "운영 설정 업데이트 완료".to_string(),
                    detail: format!(
                        "자율성: {} · 선호 시각: {}",
                        agent.config.autonomy_mode, agent.config.preferred_time
                    ),
                    ..Default::default()
                });
            }
            "analyze_trend" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "trend",
                    pct,
                    "네이버·구글 트렌드 분석 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "analyze_trend".to_string(),
                        status: "warn".to_string(),
                        title: "트렌드 분석 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중이어서 완료 후 다시 요청해 주세요.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                let (biz_now, trend_settings) = tokio::task::spawn_blocking({
                    let bid = agent.business_id.clone();
                    move || {
                        let b = if bid.is_empty() {
                            None
                        } else {
                            load_businesses_from(&env_check::businesses_file_path())
                                .unwrap_or_default()
                                .into_iter()
                                .find(|x| x.id == bid)
                        };
                        let ts = trend::load_trend_settings_from(&env_check::trend_settings_file_path())
                            .unwrap_or_default();
                        (b, ts)
                    }
                })
                .await
                .unwrap_or((None, Default::default()));

                let seed = args_obj
                    .get("prompt")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        if let Some(ref b) = biz_now {
                            format!("{} {} 최신 트렌드 분석", b.name, b.category)
                        } else {
                            trimmed.to_string()
                        }
                    });
                let manual_kws: Vec<String> = args_obj
                    .get("manual_keywords")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .take(10)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let range = args_obj
                    .get("range")
                    .and_then(Value::as_str)
                    .unwrap_or("3m")
                    .to_string();

                let treq = TrendAnalyzeRequest {
                    prompt: seed,
                    manual_keywords: manual_kws,
                    range,
                    geo: "KR".to_string(),
                    business_id: clean_opt(Some(&agent.business_id)),
                    business_context: scheduler::build_business_context(
                        biz_now.as_ref(),
                        &agent.config.image_ref_mode,
                    ),
                    model: model.clone(),
                };
                match trend::analyze_trend_pipeline(&agy_path, &trend_settings, &treq, |_, _| {}).await {
                    Ok(report) => {
                        let saved_rep = tokio::task::spawn_blocking(move || {
                            trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report)
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r);
                        if let Ok(rep) = saved_rep {
                            let _ = app.emit("trend-reports-updated", &rep.id);
                            agent.last_trend_report_id = Some(rep.id.clone());
                            agent.last_trend_at = Some(rep.updated_at);
                            actions_summary.push(format!("트렌드 분석: {}", rep.title));
                            tool_results.push(AgentToolResult {
                                tool: "analyze_trend".to_string(),
                                status: "ok".to_string(),
                                title: rep.title.clone(),
                                detail: format!(
                                    "키워드 {}개 · 추천 주제 {}개 도출",
                                    rep.keywords.len(),
                                    rep.recommendations.len()
                                ),
                                trend_report_id: Some(rep.id),
                                ..Default::default()
                            });
                        }
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "analyze_trend".to_string(),
                            status: "error".to_string(),
                            title: "트렌드 분석 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            "generate_blog_post" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "produce_blog",
                    pct,
                    "블로그 글 · 이미지를 생성하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "generate_blog_post".to_string(),
                        status: "warn".to_string(),
                        title: "블로그 생성 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중입니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                let topic = args_obj
                    .get("topic")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| trimmed.to_string());
                let extra_inst = args_obj
                    .get("instructions")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let auto_pub_flag = args_obj
                    .get("auto_publish")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                let (biz_now, presets) = tokio::task::spawn_blocking({
                    let bid = agent.business_id.clone();
                    move || {
                        let b = if bid.is_empty() {
                            None
                        } else {
                            load_businesses_from(&env_check::businesses_file_path())
                                .unwrap_or_default()
                                .into_iter()
                                .find(|x| x.id == bid)
                        };
                        let pr = load_presets_from(&env_check::presets_file_path()).unwrap_or_default();
                        (b, pr)
                    }
                })
                .await
                .unwrap_or((None, Vec::new()));

                let eff_preset = scheduler::resolve_effective_preset(&presets, None, None, biz_now.as_ref());
                let merged_inst = scheduler::compose_instructions(
                    eff_preset.as_ref().map(|p| p.text.as_str()),
                    &agent.config.brand_voice,
                    extra_inst,
                );
                let blog_cfg = BlogJobConfig {
                    model: model.clone(),
                    auto_image_count: agent.config.blog_image_count.min(5),
                    image_provider: agent.config.image_provider.clone(),
                    image_model: agent.config.image_model.clone(),
                    image_ref_mode: agent.config.image_ref_mode.clone(),
                    auto_confirm: auto_pub_flag || agent.config.autonomy_mode != "approval",
                };
                let mut temp_run = RunningJobInfo {
                    job_id: scheduler::agent_schedule_job_id(agent_id),
                    job_name: agent.name.clone(),
                    action: ScheduleActionKind::RunContentAgent,
                    stage: "블로그 글 작성 중...".to_string(),
                    pct,
                    topic: Some(topic.clone()),
                    title: None,
                    business_id: clean_opt(Some(&agent.business_id)),
                    post_id: None,
                    started_at: now_epoch_ms(),
                };
                match scheduler::generate_blog_post_for_job(
                    app,
                    &mut temp_run,
                    &agy_path,
                    &topic,
                    merged_inst,
                    biz_now.as_ref(),
                    &blog_cfg,
                )
                .await
                {
                    Ok((saved_post, title)) => {
                        let _ = app.emit("scheduler-posts-updated", &saved_post.id);
                        let mut pub_url: Option<String> = None;
                        let mut inb_id: Option<String> = None;
                        let should_pub = auto_pub_flag || agent.config.autonomy_mode == "full_auto";
                        let should_draft = !should_pub && agent.config.autonomy_mode == "draft_auto";

                        if should_pub || should_draft {
                            let up_cfg = UploadJobConfig {
                                platform: agent.config.blog_platform.clone(),
                                profile_id: agent.config.blog_profile_id.clone(),
                                blog_url: agent.config.blog_url.clone(),
                                blog_name: agent.config.blog_name.clone(),
                                mode: if should_pub { PublishMode::Publish } else { PublishMode::Draft },
                                visibility: agent.config.blog_visibility.clone(),
                                category: agent.config.blog_category.clone(),
                            };
                            if let Ok(rec) = scheduler::publish_saved_post_for_job(
                                app,
                                &saved_post,
                                clean_opt(Some(&agent.business_id)).as_deref(),
                                &up_cfg,
                            )
                            .await
                            {
                                let _ = app.emit("scheduler-posts-updated", &saved_post.id);
                                if should_pub {
                                    pub_url = rec.post_url.clone();
                                    if let Some(ref u) = pub_url {
                                        let norm_u = u.trim().trim_end_matches('/').to_ascii_lowercase();
                                        if !agent.tracked_posts.iter().any(|t| {
                                            t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_u
                                        }) {
                                            agent.tracked_posts.insert(0, TrackedContentItem {
                                                id: format!("trk_{}", rec.uploaded_at),
                                                channel: "blog".to_string(),
                                                platform: normalize_platform(&rec.platform).to_string(),
                                                source_id: Some(saved_post.id.clone()),
                                                profile_id: rec.profile_id.clone(),
                                                url: u.clone(),
                                                title: title.clone(),
                                                content_excerpt: strip_html_to_excerpt(&saved_post.html, 700),
                                                published_at: rec.uploaded_at,
                                                checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                                                audited_checkpoints: Vec::new(),
                                                ..Default::default()
                                            });
                                        }
                                    }
                                }
                            }
                        }

                        if pub_url.is_none() && !should_draft {
                            let now_i = now_epoch_ms();
                            let new_iid = format!("inb_pub_{}", now_i);
                            if ensure_inbox_item_dedup(
                                &mut agent.inbox,
                                AgentInboxItem {
                                    id: new_iid.clone(),
                                    kind: "approval_publish".to_string(),
                                    status: "open".to_string(),
                                    title: format!("발행 승인 대기: {}", title),
                                    summary: strip_html_to_excerpt(&saved_post.html, 160),
                                    post_id: Some(saved_post.id.clone()),
                                    question: Some("초안을 검토하고 발행할까요?".to_string()),
                                    created_at: now_i,
                                    ..Default::default()
                                },
                            ) {
                                inb_id = Some(new_iid);
                            }
                        }
                        actions_summary.push(format!("블로그 글 생성: {}", title));
                        tool_results.push(AgentToolResult {
                            tool: "generate_blog_post".to_string(),
                            status: "ok".to_string(),
                            title: title.clone(),
                            detail: if let Some(ref u) = pub_url {
                                format!("자동 발행 완료 ({})", u)
                            } else if should_draft {
                                format!("{} 임시저장 완료 (이미지 {}장)", agent.config.blog_platform, saved_post.images.len())
                            } else {
                                format!("초안 생성 완료 (이미지 {}장 · 발행 승인 대기)", saved_post.images.len())
                            },
                            post_id: Some(saved_post.id),
                            inbox_id: inb_id,
                            url: pub_url,
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "generate_blog_post".to_string(),
                            status: "error".to_string(),
                            title: "블로그 생성 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            "generate_cardnews" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "produce_cardnews",
                    pct,
                    "카드뉴스 스토리보드 · 이미지를 생성하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "generate_cardnews".to_string(),
                        status: "warn".to_string(),
                        title: "카드뉴스 생성 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중입니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                let topic = args_obj
                    .get("topic")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| trimmed.to_string());
                let extra_inst = args_obj
                    .get("instructions")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let req_mode = args_obj
                    .get("mode_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "auto");
                let slides_n = args_obj
                    .get("slide_count")
                    .and_then(Value::as_u64)
                    .map(|n| (n as usize).clamp(3, 10))
                    .unwrap_or(agent.config.cardnews_slide_count);

                let (biz_now, presets, cn_cfg) = tokio::task::spawn_blocking({
                    let bid = agent.business_id.clone();
                    move || {
                        let b = if bid.is_empty() {
                            None
                        } else {
                            load_businesses_from(&env_check::businesses_file_path())
                                .unwrap_or_default()
                                .into_iter()
                                .find(|x| x.id == bid)
                        };
                        let pr = load_presets_from(&env_check::presets_file_path()).unwrap_or_default();
                        let cfg = load_cardnews_config_from(&env_check::cardnews_config_file_path()).ok();
                        (b, pr, cfg)
                    }
                })
                .await
                .unwrap_or((None, Vec::new(), None));

                let resolved_mode = req_mode
                    .or_else(|| {
                        if agent.config.cardnews_mode_id == "auto" {
                            None
                        } else {
                            Some(agent.config.cardnews_mode_id.as_str())
                        }
                    })
                    .filter(|cand| {
                        cn_cfg
                            .as_ref()
                            .map(|c| c.modes.iter().any(|m| m.id == *cand))
                            .unwrap_or_else(|| {
                                matches!(*cand, "info_card" | "swipe_comic" | "magazine_photo" | "checklist_tips")
                            })
                    })
                    .unwrap_or("info_card")
                    .to_string();

                let eff_preset = scheduler::resolve_effective_preset(&presets, None, None, biz_now.as_ref());
                let merged_inst = scheduler::compose_instructions(
                    eff_preset.as_ref().map(|p| p.text.as_str()),
                    &agent.config.brand_voice,
                    extra_inst,
                );
                let cn_job_cfg = CardNewsJobConfig {
                    mode_id: resolved_mode,
                    spec_id: agent.config.cardnews_spec_id.clone(),
                    slide_count: slides_n,
                    layout_mode: "single".to_string(),
                    enrich_story: true,
                    generate_images: agent.config.cardnews_generate_images,
                    image_provider: agent.config.image_provider.clone(),
                    image_model: agent.config.image_model.clone(),
                    model: model.clone(),
                };
                let mut temp_run = RunningJobInfo {
                    job_id: scheduler::agent_schedule_job_id(agent_id),
                    job_name: agent.name.clone(),
                    action: ScheduleActionKind::RunContentAgent,
                    stage: "카드뉴스 제작 중...".to_string(),
                    pct,
                    topic: Some(topic.clone()),
                    title: None,
                    business_id: clean_opt(Some(&agent.business_id)),
                    post_id: None,
                    started_at: now_epoch_ms(),
                };
                match scheduler::generate_cardnews_for_job(
                    app,
                    &mut temp_run,
                    &agy_path,
                    &topic,
                    merged_inst,
                    biz_now.as_ref(),
                    &cn_job_cfg,
                )
                .await
                {
                    Ok(mut deck) => {
                        let mut qc_note = String::new();
                        if agent.config.cardnews_run_consistency_qc {
                            let ready_imgs = deck
                                .slides
                                .iter()
                                .filter(|s| s.image_path.as_deref().map(|p| !p.is_empty()).unwrap_or(false))
                                .count();
                            if ready_imgs >= 2 {
                                if let Ok(rep) = review_cardnews_consistency(
                                    &agy_path,
                                    &deck,
                                    model.as_deref(),
                                    &env_check::cardnews_images_dir(),
                                    &[],
                                )
                                .await
                                {
                                    qc_note = format!(" · 일관성 {}점", rep.overall_score);
                                    deck.consistency = Some(rep);
                                    let d2 = deck.clone();
                                    if let Ok(Ok(sd)) = tokio::task::spawn_blocking(move || {
                                        upsert_deck_in(&env_check::cardnews_decks_file_path(), d2)
                                    })
                                    .await
                                    {
                                        deck = sd;
                                    }
                                }
                            }
                        }
                        let _ = app.emit("scheduler-cardnews-updated", &deck.id);
                        let now_i = now_epoch_ms();
                        let new_iid = format!("inb_cn_{}", now_i);
                        let inbox_opt = if ensure_inbox_item_dedup(
                            &mut agent.inbox,
                            AgentInboxItem {
                                id: new_iid.clone(),
                                kind: "cardnews_ready".to_string(),
                                status: "open".to_string(),
                                title: format!("카드뉴스 제작 완료: {}", deck.title),
                                summary: format!("{}장 슬라이드{}", deck.slides.len(), qc_note),
                                deck_id: Some(deck.id.clone()),
                                question: Some("SNS 업로드 후 URL을 등록하면 성과를 자동 추적합니다.".to_string()),
                                created_at: now_i,
                                ..Default::default()
                            },
                        ) {
                            Some(new_iid)
                        } else {
                            None
                        };
                        actions_summary.push(format!("카드뉴스 제작: {}", deck.title));
                        tool_results.push(AgentToolResult {
                            tool: "generate_cardnews".to_string(),
                            status: "ok".to_string(),
                            title: deck.title.clone(),
                            detail: format!("{}장 제작 완료{}", deck.slides.len(), qc_note),
                            deck_id: Some(deck.id),
                            inbox_id: inbox_opt,
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "generate_cardnews".to_string(),
                            status: "error".to_string(),
                            title: "카드뉴스 제작 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            "publish_blog_post" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "publish",
                    pct,
                    "블로그 글을 업로드하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "publish_blog_post".to_string(),
                        status: "warn".to_string(),
                        title: "블로그 업로드 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중입니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                let target_pid = args_obj
                    .get("post_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let mode_str = args_obj
                    .get("mode")
                    .and_then(Value::as_str)
                    .unwrap_or("publish");
                let pub_mode = if mode_str.eq_ignore_ascii_case("draft") {
                    PublishMode::Draft
                } else {
                    PublishMode::Publish
                };

                let post_opt = tokio::task::spawn_blocking({
                    let bid = agent.business_id.clone();
                    let pid = target_pid.clone();
                    move || {
                        let posts = load_posts_from(&env_check::posts_file_path()).unwrap_or_default();
                        if let Some(id) = pid {
                            posts.into_iter().find(|p| p.id == id)
                        } else if !bid.is_empty() {
                            posts.into_iter().find(|p| p.business_id.as_deref() == Some(bid.as_str()))
                        } else {
                            posts.into_iter().next()
                        }
                    }
                })
                .await
                .unwrap_or(None);

                let Some(post) = post_opt else {
                    tool_results.push(AgentToolResult {
                        tool: "publish_blog_post".to_string(),
                        status: "warn".to_string(),
                        title: "업로드할 글 없음".to_string(),
                        detail: "발행할 저장된 블로그 글을 찾지 못했습니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                };

                let up_cfg = UploadJobConfig {
                    platform: agent.config.blog_platform.clone(),
                    profile_id: agent.config.blog_profile_id.clone(),
                    blog_url: agent.config.blog_url.clone(),
                    blog_name: agent.config.blog_name.clone(),
                    mode: pub_mode.clone(),
                    visibility: agent.config.blog_visibility.clone(),
                    category: agent.config.blog_category.clone(),
                };
                match scheduler::publish_saved_post_for_job(
                    app,
                    &post,
                    clean_opt(Some(&agent.business_id)).as_deref(),
                    &up_cfg,
                )
                .await
                {
                    Ok(rec) => {
                        let pid = post.id.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            set_post_confirmed_in(&env_check::posts_file_path(), &pid, true)
                        })
                        .await;
                        let _ = app.emit("scheduler-posts-updated", &post.id);
                        if matches!(pub_mode, PublishMode::Publish) {
                            if let Some(ref u) = rec.post_url {
                                let norm_u = u.trim().trim_end_matches('/').to_ascii_lowercase();
                                if !agent.tracked_posts.iter().any(|t| {
                                    t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_u
                                }) {
                                    agent.tracked_posts.insert(0, TrackedContentItem {
                                        id: format!("trk_{}", rec.uploaded_at),
                                        channel: "blog".to_string(),
                                        platform: normalize_platform(&rec.platform).to_string(),
                                        source_id: Some(post.id.clone()),
                                        profile_id: rec.profile_id.clone(),
                                        url: u.clone(),
                                        title: post.title.clone(),
                                        content_excerpt: strip_html_to_excerpt(&post.html, 700),
                                        published_at: rec.uploaded_at,
                                        checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                                        audited_checkpoints: Vec::new(),
                                        ..Default::default()
                                    });
                                }
                            }
                        }
                        for inb in &mut agent.inbox {
                            if inb.status == "open"
                                && inb.kind == "approval_publish"
                                && inb.post_id.as_deref() == Some(post.id.as_str())
                            {
                                inb.status = "resolved".to_string();
                                inb.resolved_at = Some(now_epoch_ms());
                                inb.url = rec.post_url.clone();
                            }
                        }
                        actions_summary.push(format!("블로그 업로드: {}", post.title));
                        tool_results.push(AgentToolResult {
                            tool: "publish_blog_post".to_string(),
                            status: "ok".to_string(),
                            title: post.title,
                            detail: rec
                                .post_url
                                .clone()
                                .unwrap_or_else(|| format!("{} 업로드 완료", rec.platform)),
                            post_id: Some(post.id),
                            url: rec.post_url,
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "publish_blog_post".to_string(),
                            status: "error".to_string(),
                            title: "블로그 업로드 실패".to_string(),
                            detail: err,
                            post_id: Some(post.id),
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            "audit_performance" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "observe",
                    pct,
                    "게시물 성과를 수집·진단하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "audit_performance".to_string(),
                        status: "warn".to_string(),
                        title: "성과 점검 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중입니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                let force_all = args_obj
                    .get("force_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                agent.updated_at = now_epoch_ms();
                agent = save_agent_snapshot(app, agent).await?;
                match run_due_audits_inner(app, agent_id, force_all).await {
                    Ok(sum) => {
                        agent = load_agent_by_id(app, agent_id).await?;
                        let latest_aid = agent
                            .tracked_posts
                            .iter()
                            .filter_map(|t| t.last_audit_id.clone())
                            .next();
                        actions_summary.push(format!("성과 점검 {}건 완료", sum.audited_count));
                        tool_results.push(AgentToolResult {
                            tool: "audit_performance".to_string(),
                            status: "ok".to_string(),
                            title: format!("성과 점검 {}건 완료", sum.audited_count),
                            detail: format!(
                                "개선 지침 {}건 자동 반영 · 새 인박스 {}건",
                                sum.applied_directives_count, sum.new_inbox_count
                            ),
                            audit_id: latest_aid,
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "audit_performance".to_string(),
                            status: "warn".to_string(),
                            title: "성과 점검 안내".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            "record_feedback" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "observe",
                    pct,
                    "피드백 수치를 반영해 재진단하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let req_aid = args_obj
                    .get("audit_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let views_opt = args_obj.get("views").and_then(Value::as_u64);
                let conv_opt = args_obj
                    .get("conversion_status")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_ascii_lowercase)
                    .filter(|s| s == "yes" || s == "no");
                let note_opt = args_obj
                    .get("note")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();

                let target_audit_opt = tokio::task::spawn_blocking({
                    let bid = agent.business_id.clone();
                    let aid = req_aid.clone();
                    move || {
                        let qs = load_quality_store_from(&env_check::quality_store_file_path())
                            .unwrap_or_default();
                        let found = if let Some(id) = aid {
                            qs.audits.iter().find(|a| a.id == id).cloned()
                        } else if !bid.is_empty() {
                            qs.audits
                                .iter()
                                .find(|a| a.business_id.as_deref() == Some(bid.as_str()))
                                .cloned()
                        } else {
                            qs.audits.first().cloned()
                        };
                        let hist: Vec<QualityAudit> = found
                            .as_ref()
                            .map(|t| {
                                qs.audits
                                    .into_iter()
                                    .filter(|a| {
                                        a.id != t.id
                                            && a.business_id == t.business_id
                                            && a.channel == t.channel
                                            && a.diagnosis.is_some()
                                    })
                                    .take(5)
                                    .collect()
                            })
                            .unwrap_or_default();
                        (found, hist)
                    }
                })
                .await
                .unwrap_or((None, Vec::new()));

                let (Some(mut target_audit), hist) = target_audit_opt else {
                    tool_results.push(AgentToolResult {
                        tool: "record_feedback".to_string(),
                        status: "warn".to_string(),
                        title: "피드백 대상 진단 없음".to_string(),
                        detail: "먼저 게시물 URL을 추적 등록하거나 성과 점검을 실행해 주세요.".to_string(),
                        ..Default::default()
                    });
                    continue;
                };

                let now_f = now_epoch_ms();
                if let Some(v) = views_opt {
                    target_audit.metrics.views = Some(v);
                    target_audit.metrics.collected_at = now_f;
                }
                if let Some(ref c) = conv_opt {
                    target_audit.conversion_feedback.status = c.clone();
                    target_audit.conversion_feedback.note = note_opt.clone();
                    target_audit.conversion_feedback.answered_at = Some(now_f);
                }

                match evaluate_quality_with_ai(
                    &agy_path,
                    &target_audit,
                    biz_opt.as_ref(),
                    &hist,
                    model.as_deref(),
                )
                .await
                {
                    Ok(diag) => {
                        if diag.verdict_code == "ask_conversion"
                            && target_audit.conversion_feedback.status == "unasked"
                        {
                            target_audit.conversion_feedback.status = "pending".to_string();
                        }
                        target_audit.diagnosis = Some(diag.clone());
                        target_audit.updated_at = now_epoch_ms();
                        let should_apply = diag.verdict_code != "ask_conversion"
                            && !diag.suggested_directives.is_empty();
                        let saved_aud = tokio::task::spawn_blocking({
                            let to_s = target_audit.clone();
                            let sug = diag.suggested_directives.clone();
                            move || {
                                let qp = env_check::quality_store_file_path();
                                let out = upsert_audit_in(&qp, to_s)?;
                                if should_apply {
                                    apply_suggested_directives_in(
                                        &qp,
                                        &out.id,
                                        out.business_id.as_deref(),
                                        &out.channel,
                                        &sug,
                                    )?;
                                }
                                Ok::<_, String>(out)
                            }
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r);

                        if let Ok(sa) = saved_aud {
                            let _ = app.emit("quality-store-updated", &sa.id);
                            for trk in &mut agent.tracked_posts {
                                if trk.last_audit_id.as_deref() == Some(sa.id.as_str()) {
                                    trk.last_views = sa.metrics.views;
                                    trk.last_verdict_code = Some(diag.verdict_code.clone());
                                    trk.last_score = Some(diag.score);
                                    trk.last_audited_at = Some(sa.updated_at);
                                }
                            }
                            for inb in &mut agent.inbox {
                                if inb.status == "open"
                                    && inb.audit_id.as_deref() == Some(sa.id.as_str())
                                    && ((views_opt.is_some() && inb.kind == "need_views")
                                        || (conv_opt.is_some() && inb.kind == "ask_conversion"))
                                {
                                    inb.status = "resolved".to_string();
                                    inb.resolved_at = Some(now_epoch_ms());
                                }
                            }
                            actions_summary.push(format!("성과 재진단 완료: {}", diag.verdict_label));
                            tool_results.push(AgentToolResult {
                                tool: "record_feedback".to_string(),
                                status: "ok".to_string(),
                                title: format!("재진단 완료: {} ({}점)", diag.verdict_label, diag.score),
                                detail: diag.summary,
                                audit_id: Some(sa.id),
                                ..Default::default()
                            });
                        }
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "record_feedback".to_string(),
                            status: "error".to_string(),
                            title: "피드백 재진단 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
            }
            "register_tracked_url" => {
                let raw_url = args_obj
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let title_opt = args_obj.get("title").and_then(Value::as_str);
                let ch_opt = args_obj.get("channel").and_then(Value::as_str);
                match crate::validate_external_url(raw_url) {
                    Ok(validated) => {
                        let (det_plat, det_ch) = quality::detect_platform_from_url(&validated);
                        let eff_ch = ch_opt.map(normalize_channel).unwrap_or(det_ch);
                        let now_t = now_epoch_ms();
                        let norm_u = validated.trim().trim_end_matches('/').to_ascii_lowercase();
                        if !agent
                            .tracked_posts
                            .iter()
                            .any(|t| t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_u)
                        {
                            agent.tracked_posts.insert(
                                0,
                                TrackedContentItem {
                                    id: format!("trk_ext_{}", now_t),
                                    channel: eff_ch.to_string(),
                                    platform: det_plat.to_string(),
                                    url: validated.clone(),
                                    title: title_opt
                                        .map(str::trim)
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or("외부 게시물")
                                        .to_string(),
                                    published_at: now_t,
                                    checkpoints_days: agent.config.audit_checkpoints_days.clone(),
                                    ..Default::default()
                                },
                            );
                        }
                        actions_summary.push(format!("URL 추적 등록: {}", validated));
                        tool_results.push(AgentToolResult {
                            tool: "register_tracked_url".to_string(),
                            status: "ok".to_string(),
                            title: "외부 URL 추적 등록 완료".to_string(),
                            detail: validated.clone(),
                            url: Some(validated),
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        tool_results.push(AgentToolResult {
                            tool: "register_tracked_url".to_string(),
                            status: "error".to_string(),
                            title: "URL 등록 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
            }
            "add_quality_directive" => {
                let rule_text = args_obj
                    .get("rule_text")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();
                if !rule_text.is_empty() {
                    let ch = args_obj
                        .get("channel")
                        .and_then(Value::as_str)
                        .map(normalize_channel)
                        .unwrap_or("blog")
                        .to_string();
                    let cat = args_obj
                        .get("category")
                        .and_then(Value::as_str)
                        .map(normalize_category)
                        .unwrap_or("custom")
                        .to_string();
                    let reason = args_obj
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .unwrap_or("대화 지시로 추가")
                        .to_string();
                    let now_d = now_epoch_ms();
                    let d_obj = QualityDirective {
                        id: format!("qdir_chat_{}", now_d),
                        business_id: clean_opt(Some(&agent.business_id)),
                        channel: ch.clone(),
                        category: cat,
                        rule_text: rule_text.clone(),
                        reason,
                        source_audit_id: None,
                        active: true,
                        created_at: now_d,
                        updated_at: now_d,
                    };
                    let _ = tokio::task::spawn_blocking(move || {
                        upsert_directive_in(&env_check::quality_store_file_path(), d_obj)
                    })
                    .await;
                    let _ = app.emit("quality-store-updated", "");
                    actions_summary.push(format!("개선 지침({}) 추가: {}", ch, rule_text));
                    tool_results.push(AgentToolResult {
                        tool: "add_quality_directive".to_string(),
                        status: "ok".to_string(),
                        title: format!(
                            "개선 지침({}) 추가 완료",
                            if ch == "sns" { "SNS" } else { "블로그" }
                        ),
                        detail: rule_text,
                        ..Default::default()
                    });
                }
            }
            "schedule_next_run" => {
                let delay = args_obj
                    .get("delay_hours")
                    .and_then(Value::as_u64)
                    .map(|n| n as u32)
                    .unwrap_or(agent.config.min_interval_hours);
                let hhmm = args_obj
                    .get("time_hhmm")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| scheduler::parse_hhmm(s).is_some());
                if let Some(t) = hhmm {
                    agent.config.preferred_time = t.to_string();
                }
                if let Some(arr) = args_obj.get("weekdays").and_then(Value::as_array) {
                    let wds: Vec<u8> = arr
                        .iter()
                        .filter_map(|v| v.as_u64())
                        .map(|n| n as u8)
                        .filter(|d| (1..=7).contains(d))
                        .collect();
                    if !wds.is_empty() {
                        agent.config.active_weekdays = wds;
                    }
                }
                let next_ts = compute_agent_next_run_at(Local::now(), delay, hhmm, &agent.config);
                agent.enabled = true;
                agent.next_run_at = Some(next_ts);
                if let Some(prev) = args_obj.get("next_focus_preview").and_then(Value::as_str) {
                    agent.next_focus_preview = prev.trim().to_string();
                }
                if let Some(rsn) = args_obj.get("reason").and_then(Value::as_str) {
                    agent.next_schedule_reason = rsn.trim().to_string();
                }
                actions_summary.push("다음 실행 스케줄 예약".to_string());
                tool_results.push(AgentToolResult {
                    tool: "schedule_next_run".to_string(),
                    status: "ok".to_string(),
                    title: "다음 실행 스케줄 예약 완료".to_string(),
                    detail: agent.next_schedule_reason.clone(),
                    next_run_at: Some(next_ts),
                    ..Default::default()
                });
            }
            "run_full_cycle" => {
                emit_agent_progress(
                    app,
                    agent_id,
                    "strategize",
                    pct,
                    "전체 자율 사이클을 실행하는 중...",
                    "",
                    &mut dummy_ctx,
                )
                .await;
                let app_state = app.state::<AppState>();
                let exec_guard = app_state.scheduler_exec_lock.try_lock();
                if exec_guard.is_err() {
                    tool_results.push(AgentToolResult {
                        tool: "run_full_cycle".to_string(),
                        status: "warn".to_string(),
                        title: "풀 사이클 실행 대기".to_string(),
                        detail: "다른 자동 작업이 실행 중입니다.".to_string(),
                        ..Default::default()
                    });
                    continue;
                }
                agent.updated_at = now_epoch_ms();
                agent = save_agent_snapshot(app, agent).await?;
                match execute_agent_cycle_inner(app, agent_id, None, true).await {
                    Ok(run) => {
                        agent = load_agent_by_id(app, agent_id).await?;
                        if let Ok(mut g) = app.state::<AppState>().running_agent_id.lock() {
                            *g = Some(agent_id.to_string());
                        }
                        actions_summary.push(format!("풀 사이클 완료: {}", run.summary));
                        tool_results.push(AgentToolResult {
                            tool: "run_full_cycle".to_string(),
                            status: if run.status == "error" { "error" } else { "ok" }.to_string(),
                            title: format!("자율 1사이클 완료: {}", run.summary),
                            detail: run.strategy_focus,
                            post_id: run.created_post_id,
                            deck_id: run.created_deck_id,
                            trend_report_id: run.trend_report_id,
                            url: run.published_url,
                            next_run_at: run.next_run_at,
                            ..Default::default()
                        });
                    }
                    Err(err) => {
                        if let Ok(mut g) = app.state::<AppState>().running_agent_id.lock() {
                            *g = Some(agent_id.to_string());
                        }
                        tool_results.push(AgentToolResult {
                            tool: "run_full_cycle".to_string(),
                            status: "error".to_string(),
                            title: "풀 사이클 실행 실패".to_string(),
                            detail: err,
                            ..Default::default()
                        });
                    }
                }
                drop(exec_guard);
            }
            other => {
                tool_results.push(AgentToolResult {
                    tool: other.to_string(),
                    status: "warn".to_string(),
                    title: format!("알 수 없는 도구 요청: {}", other),
                    detail: "지원되지 않는 도구 이름입니다.".to_string(),
                    ..Default::default()
                });
            }
        }
    }

    let final_ts = now_epoch_ms();
    agent.messages.push(AgentMessage {
        id: format!("msg_a_{}", final_ts),
        role: "agent".to_string(),
        text: parsed.reply.clone(),
        actions_summary,
        attached_images: Vec::new(),
        tool_results,
        suggested_followups: parsed.suggested_followups.clone(),
        created_at: final_ts,
    });
    agent.updated_at = final_ts;

    let saved = save_agent_snapshot(app, agent).await?;
    let _ = sync_agent_with_scheduler(app, &saved).await;
    let _ = app.emit("agent-store-updated", agent_id);
    _run_guard.finish();
    Ok((saved, parsed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UploadRecord;

    #[test]
    fn agent_store_crud_and_remove_by_business() {
        let dir = std::env::temp_dir().join(format!("bp_agent_crud_{}", now_epoch_ms()));
        let path = dir.join("agent_store.json");

        assert!(load_agent_store_from(&path).unwrap().agents.is_empty());

        let ag = ContentAgent {
            id: "ag_1".to_string(),
            business_id: "biz_1".to_string(),
            name: "  연남 카페 에이전트 ".to_string(),
            enabled: true,
            config: AgentConfig {
                autonomy_mode: "FULL_AUTO".to_string(),
                min_interval_hours: 2,
                max_interval_hours: 500,
                ..Default::default()
            },
            created_at: 1000,
            updated_at: 1000,
            ..Default::default()
        };
        let saved = upsert_agent_in(&path, ag).unwrap();
        assert_eq!(saved.name, "연남 카페 에이전트");
        assert_eq!(saved.config.autonomy_mode, "full_auto");
        assert_eq!(saved.config.min_interval_hours, 6);
        assert_eq!(saved.config.max_interval_hours, 336);
        assert!(saved.next_run_at.is_some());

        upsert_agent_in(
            &path,
            ContentAgent {
                id: "ag_2".to_string(),
                business_id: "biz_2".to_string(),
                name: "다른 업체".to_string(),
                updated_at: 2000,
                ..Default::default()
            },
        )
        .unwrap();

        let removed = remove_agents_for_business_in(&path, "biz_1").unwrap();
        assert_eq!(removed, vec!["ag_1".to_string()]);
        let after = load_agent_store_from(&path).unwrap();
        assert_eq!(after.agents.len(), 1);
        assert_eq!(after.agents[0].id, "ag_2");

        let final_store = delete_agent_in(&path, "ag_2").unwrap();
        assert!(final_store.agents.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_tracked_posts_discovers_published_urls_and_skips_drafts() {
        let mut agent = ContentAgent {
            id: "ag_sync".to_string(),
            business_id: "biz_a".to_string(),
            ..Default::default()
        };
        let posts = vec![
            SavedPost {
                id: "p_pub".to_string(),
                topic: "주제1".to_string(),
                title: "공개 발행 글".to_string(),
                html: "<p>본문 <strong>핵심</strong> 내용</p>".to_string(),
                tags: vec![],
                images: vec![],
                created_at: 1000,
                updated_at: 2000,
                business_id: Some("biz_a".to_string()),
                confirmed: true,
                uploads: vec![
                    UploadRecord {
                        platform: "naver".to_string(),
                        blog_name: "카페블로그".to_string(),
                        account: None,
                        profile_id: Some("prof_1".to_string()),
                        blog_url: None,
                        post_url: Some("https://blog.naver.com/cafe/111".to_string()),
                        mode: "publish".to_string(),
                        uploaded_at: 3000,
                    },
                    UploadRecord {
                        platform: "tistory".to_string(),
                        blog_name: "티".to_string(),
                        account: None,
                        profile_id: None,
                        blog_url: None,
                        post_url: Some("https://cafe.tistory.com/22".to_string()),
                        mode: "draft".to_string(),
                        uploaded_at: 4000,
                    },
                ],
            },
            SavedPost {
                id: "p_other_biz".to_string(),
                topic: "타업체".to_string(),
                title: "타업체 글".to_string(),
                html: "<p>내용</p>".to_string(),
                tags: vec![],
                images: vec![],
                created_at: 1000,
                updated_at: 2000,
                business_id: Some("biz_b".to_string()),
                confirmed: true,
                uploads: vec![UploadRecord {
                    platform: "naver".to_string(),
                    blog_name: "타".to_string(),
                    account: None,
                    profile_id: None,
                    blog_url: None,
                    post_url: Some("https://blog.naver.com/other/99".to_string()),
                    mode: "publish".to_string(),
                    uploaded_at: 5000,
                }],
            },
        ];

        let added = sync_tracked_posts_from_saved_posts(&mut agent, &posts);
        assert_eq!(added, 1);
        assert_eq!(agent.tracked_posts.len(), 1);
        assert_eq!(agent.tracked_posts[0].url, "https://blog.naver.com/cafe/111");
        assert_eq!(agent.tracked_posts[0].profile_id.as_deref(), Some("prof_1"));
        assert_eq!(agent.tracked_posts[0].content_excerpt, "본문 핵심 내용");

        // Second sync does not duplicate
        assert_eq!(sync_tracked_posts_from_saved_posts(&mut agent, &posts), 0);
    }

    #[test]
    fn find_due_checkpoint_respects_d3_d7_and_dedup() {
        let day_ms = 86_400_000i64;
        let pub_at = 1_700_000_000_000i64;
        let mut item = TrackedContentItem {
            id: "trk_1".to_string(),
            channel: "blog".to_string(),
            platform: "naver".to_string(),
            url: "https://blog.naver.com/a/1".to_string(),
            published_at: pub_at,
            checkpoints_days: vec![3, 7],
            ..Default::default()
        };

        assert_eq!(find_due_checkpoint(&item, pub_at + 2 * day_ms), None);
        assert_eq!(find_due_checkpoint(&item, pub_at + 3 * day_ms), Some(3));

        item.audited_checkpoints.push(3);
        item.last_audited_at = Some(pub_at + 3 * day_ms);
        assert_eq!(find_due_checkpoint(&item, pub_at + 4 * day_ms), None);
        assert_eq!(find_due_checkpoint(&item, pub_at + 7 * day_ms), Some(7));

        // Cooldown guard prevents back-to-back re-audit within 12 hours
        item.audited_checkpoints.clear();
        item.last_audited_at = Some(pub_at + 7 * day_ms - 3_600_000);
        assert_eq!(find_due_checkpoint(&item, pub_at + 7 * day_ms), None);
    }

    #[test]
    fn compute_agent_next_run_at_clamps_bounds_and_applies_weekdays_and_time() {
        let naive = chrono::NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap(); // Friday
        let now_dt = Local.from_local_datetime(&naive).earliest().unwrap();

        let cfg = AgentConfig {
            min_interval_hours: 24,
            max_interval_hours: 72,
            preferred_time: "10:00".to_string(),
            active_weekdays: vec![1, 3, 5], // Mon, Wed, Fri
            ..Default::default()
        };

        // Recommending 2 hours clamps up to min 24h (Sat 09:00), then skips weekend to Mon Dec 21 10:00
        let ts = compute_agent_next_run_at(now_dt, 2, Some("10:00"), &cfg);
        let dt = Local.timestamp_millis_opt(ts).single().unwrap();
        assert_eq!(dt.weekday().number_from_monday(), 1);
        assert_eq!(dt.format("%Y-%m-%d %H:%M").to_string(), "2026-12-21 10:00");

        // Recommending 999 hours clamps down to max 72h (Mon Dec 21 09:00) -> Mon Dec 21 11:30
        let ts_max = compute_agent_next_run_at(now_dt, 999, Some("11:30"), &cfg);
        let dt_max = Local.timestamp_millis_opt(ts_max).single().unwrap();
        assert_eq!(dt_max.format("%Y-%m-%d %H:%M").to_string(), "2026-12-21 11:30");
    }

    #[test]
    fn parse_cycle_plan_json_handles_envelope_code_fences_and_defaults() {
        let raw = r#"{
          "status": "SUCCESS",
          "response": "```json\n{\"situation_diagnosis\":\"조회수 양호, CTA 보완 필요\",\"run_fresh_trend\":true,\"trend_seed_prompt\":\"겨울 말차 디저트\",\"trend_manual_keywords\":[\"말차라떼\",\"연남동카페\"],\"strategy_focus\":\"방문 예약 CTA 강화\",\"tasks\":[{\"channel\":\"blog\",\"topic\":\"연남동 겨울 말차 디저트 추천\",\"custom_prompt\":\"하단 예약 링크 강조\",\"rationale\":\"검색량 상승\"},{\"channel\":\"blog\",\"topic\":\"중복 블로그 스킵되어야 함\"},{\"channel\":\"cardnews\",\"topic\":\"말차 페어링 4컷\",\"cardnews_mode_id\":\"swipe_comic\",\"rationale\":\"저장수 확대\"}],\"next_schedule\":{\"recommended_delay_hours\":36,\"recommended_time_hhmm\":\"14:00\",\"next_focus_preview\":\"연말 선물세트 안내\",\"schedule_reason\":\"주말 전 유입 극대화\"}}\n```"
        }"#;
        let plan = parse_cycle_plan_json(raw).unwrap();
        assert!(plan.run_fresh_trend);
        assert_eq!(plan.strategy_focus, "방문 예약 CTA 강화");
        assert_eq!(plan.tasks.len(), 2);
        assert_eq!(plan.tasks[0].channel, "blog");
        assert_eq!(plan.tasks[0].topic, "연남동 겨울 말차 디저트 추천");
        assert_eq!(plan.tasks[1].channel, "cardnews");
        assert_eq!(plan.tasks[1].cardnews_mode_id.as_deref(), Some("swipe_comic"));
        assert_eq!(plan.next_schedule.recommended_delay_hours, 36);
        assert_eq!(plan.next_schedule.recommended_time_hhmm, "14:00");
    }

    #[test]
    fn parse_chat_reply_json_extracts_reply_and_optional_mutations() {
        let raw = r#"{"reply":"네, 다음 글부터 친근한 반말 톤과 예약 링크 CTA를 반영하겠습니다.","add_pending_request":"주말 브런치 세트 집중 홍보","update_goal":null,"add_directive":{"category":"conversion_cta","rule_text":"글 마지막 문단에 네이버 예약 링크와 10% 쿠폰 안내를 넣으세요.","reason":"사용자 요청"},"directive_channel":"blog","suggest_run_now":true}"#;
        let parsed = parse_chat_reply_json(raw).unwrap();
        assert!(parsed.reply.contains("반말 톤"));
        assert_eq!(
            parsed.add_pending_request.as_deref(),
            Some("주말 브런치 세트 집중 홍보")
        );
        assert_eq!(parsed.update_goal, None);
        assert_eq!(parsed.directive_channel.as_deref(), Some("blog"));
        assert!(parsed.suggest_run_now);
        let dir = parsed.add_directive.unwrap();
        assert_eq!(dir.category, "conversion_cta");
        assert!(dir.rule_text.contains("네이버 예약"));
    }

    #[test]
    fn inbox_dedup_prevents_duplicate_open_items() {
        let mut inbox = Vec::new();
        let item1 = AgentInboxItem {
            id: "inb_1".to_string(),
            kind: "ask_conversion".to_string(),
            status: "open".to_string(),
            title: "문의전환 확인".to_string(),
            audit_id: Some("qa_100".to_string()),
            created_at: 1000,
            ..Default::default()
        };
        let item_dup = AgentInboxItem {
            id: "inb_2".to_string(),
            kind: "ask_conversion".to_string(),
            status: "open".to_string(),
            title: "문의전환 확인 중복".to_string(),
            audit_id: Some("qa_100".to_string()),
            created_at: 2000,
            ..Default::default()
        };
        assert!(ensure_inbox_item_dedup(&mut inbox, item1));
        assert!(!ensure_inbox_item_dedup(&mut inbox, item_dup));
        assert_eq!(inbox.len(), 1);

        // Once resolved, same audit_id can open a new item
        inbox[0].status = "resolved".to_string();
        let item_reopen = AgentInboxItem {
            id: "inb_3".to_string(),
            kind: "ask_conversion".to_string(),
            status: "open".to_string(),
            title: "재확인".to_string(),
            audit_id: Some("qa_100".to_string()),
            created_at: 3000,
            ..Default::default()
        };
        assert!(ensure_inbox_item_dedup(&mut inbox, item_reopen));
        assert_eq!(inbox.len(), 2);
    }

    #[test]
    fn parse_chat_reply_json_extracts_tool_calls_and_followups() {
        let raw = r#"{
          "reply": "연남동 말차 카페 업체를 등록하고 트렌드를 분석할게요.",
          "tool_calls": [
            {"tool": "CREATE_OR_UPDATE_BUSINESS", "args": {"name": "연남동 말차 카페", "category": "카페"}},
            {"tool": "analyze_trend", "args": {"prompt": "연남동 말차 디저트"}}
          ],
          "suggested_followups": ["블로그 글 1편 바로 작성해줘", "카드뉴스도 만들어줘"]
        }"#;
        let parsed = parse_chat_reply_json(raw).unwrap();
        assert_eq!(parsed.tool_calls.len(), 2);
        assert_eq!(parsed.tool_calls[0].tool, "create_or_update_business");
        assert_eq!(parsed.tool_calls[0].args["name"], "연남동 말차 카페");
        assert_eq!(parsed.tool_calls[1].tool, "analyze_trend");
        assert_eq!(parsed.suggested_followups.len(), 2);
    }

    #[test]
    fn sanitize_agent_allows_unbound_chat_agent_before_business_linked() {
        let ag = ContentAgent {
            id: "ag_unbound".to_string(),
            business_id: "   ".to_string(),
            name: "  ".to_string(),
            ..Default::default()
        };
        let sanitized = sanitize_agent(ag).unwrap();
        assert_eq!(sanitized.business_id, "");
        assert_eq!(sanitized.name, "새 콘텐츠 에이전트");
    }
}

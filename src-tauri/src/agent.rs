use crate::business::{delete_business_in, load_businesses_from, upsert_business_in, BusinessProfile};
use crate::cardnews::{
    delete_deck_in, export_cardnews_files_to, generate_cardnews_slides, load_cardnews_config_from,
    load_decks_from, review_cardnews_consistency, upsert_deck_in, CardNewsDeck, ExportFilePayload,
    GenerateCardSlidesRequest,
};
use crate::cdp;
use crate::env_check;
use crate::gemini::{
    classify_cli_failure, extract_json_object, run_ai_prompt, strip_code_fences,
};
use crate::image_gen;
use crate::platforms::{PublishMode, Visibility};
use crate::quality::{
    self, apply_suggested_directives_in, collect_metrics_on_port, delete_audit_in,
    delete_directive_in, evaluate_quality_with_ai, load_quality_store_from, normalize_category,
    normalize_channel, normalize_platform, strip_html_to_excerpt, toggle_directive_in,
    upsert_audit_in, upsert_directive_in, QualityAudit, QualityDirective, SuggestedDirective,
};
use crate::scheduler::{
    self, BlogJobConfig, CardNewsJobConfig, RunningJobInfo, ScheduleActionKind, ScheduleJob,
    UploadJobConfig,
};
use crate::trend::{self, TrendAnalyzeRequest, TrendReport};
use crate::{
    delete_post_in, load_posts_from, load_presets_from, save_presets_to, set_post_confirmed_in,
    upsert_post_in, AppState, InstructionPreset, SavedPost,
};
use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const AGY_AGENT_TIMEOUT_SECS: u64 = 140;
const MAX_AGENT_RUNS: usize = 50;
const MAX_AGENT_MESSAGES: usize = 40;
const MAX_HISTORY_MESSAGES: usize = 200;
const MAX_REACT_STEPS: usize = 4;
const MAX_TOTAL_TOOLS: usize = 10;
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
    6
}

fn default_blog_image_dynamic() -> bool {
    true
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

fn default_shorts_aspect_ratio() -> String {
    "9:16".to_string()
}

fn default_shorts_resolution() -> String {
    crate::shorts::DEFAULT_VIDEO_RESOLUTION.to_string()
}

fn default_shorts_duration() -> u32 {
    8
}

fn default_shorts_scenes() -> usize {
    1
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
    #[serde(default = "default_blog_image_dynamic")]
    pub blog_image_dynamic: bool,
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
    #[serde(default)]
    pub enable_shorts: bool,
    #[serde(default)]
    pub shorts_model: Option<String>,
    #[serde(default = "default_shorts_aspect_ratio")]
    pub shorts_aspect_ratio: String,
    #[serde(default = "default_shorts_resolution")]
    pub shorts_resolution: String,
    #[serde(default = "default_shorts_duration")]
    pub shorts_duration_sec: u32,
    #[serde(default = "default_shorts_scenes")]
    pub shorts_scene_count: usize,
    #[serde(default = "default_true")]
    pub shorts_with_audio: bool,
    #[serde(default)]
    pub cardnews_publish_platforms: Vec<String>,
    #[serde(default)]
    pub cardnews_sns_profile_id: Option<String>,
    #[serde(default)]
    pub facebook_page_url: Option<String>,
    #[serde(default)]
    pub cardnews_publish_targets: Vec<crate::platforms::sns::SnsUploadTarget>,
    #[serde(default)]
    pub shorts_publish_targets: Vec<crate::platforms::sns::SnsUploadTarget>,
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
            blog_image_dynamic: default_blog_image_dynamic(),
            image_provider: None,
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
            enable_shorts: false,
            shorts_model: Some(crate::shorts::DEFAULT_SHORTS_MODEL.to_string()),
            shorts_aspect_ratio: default_shorts_aspect_ratio(),
            shorts_resolution: default_shorts_resolution(),
            shorts_duration_sec: default_shorts_duration(),
            shorts_scene_count: default_shorts_scenes(),
            shorts_with_audio: true,
            cardnews_publish_platforms: Vec::new(),
            cardnews_sns_profile_id: None,
            facebook_page_url: None,
            cardnews_publish_targets: Vec::new(),
            shorts_publish_targets: Vec::new(),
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
    #[serde(default)]
    pub image_paths: Vec<String>,
    #[serde(default)]
    pub job_id: Option<String>,
    #[serde(default)]
    pub shorts_id: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct AgentConversationLog {
    pub agent_id: String,
    #[serde(default)]
    pub rolling_summary: String,
    #[serde(default)]
    pub archived_count: usize,
    #[serde(default)]
    pub messages: Vec<AgentMessage>,
    #[serde(default)]
    pub updated_at: i64,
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
    #[serde(default)]
    pub done: bool,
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
    cfg.blog_image_count = cfg.blog_image_count.min(crate::gemini::MAX_AUTO_BLOG_IMAGES);
    cfg.image_provider = clean_opt(cfg.image_provider.as_deref()).filter(|p| {
        !p.eq_ignore_ascii_case("antigravity") && !p.eq_ignore_ascii_case("gemini")
    });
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
    cfg.shorts_model = clean_opt(cfg.shorts_model.as_deref())
        .or_else(|| Some(crate::shorts::DEFAULT_SHORTS_MODEL.to_string()));
    cfg.shorts_aspect_ratio =
        crate::shorts::normalize_video_aspect_ratio(&cfg.shorts_aspect_ratio);
    cfg.shorts_resolution = crate::shorts::normalize_video_resolution(
        &cfg.shorts_resolution,
        cfg.shorts_model
            .as_deref()
            .unwrap_or(crate::shorts::DEFAULT_SHORTS_MODEL),
    );
    cfg.shorts_duration_sec = cfg.shorts_duration_sec.clamp(2, 60);
    cfg.shorts_scene_count = cfg.shorts_scene_count.clamp(1, 4);
    cfg.cardnews_publish_platforms =
        crate::platforms::sns::normalize_sns_platforms_list(&cfg.cardnews_publish_platforms);
    cfg.cardnews_sns_profile_id = clean_opt(cfg.cardnews_sns_profile_id.as_deref());
    cfg.facebook_page_url = clean_opt(cfg.facebook_page_url.as_deref());
    cfg.shorts_publish_targets =
        crate::platforms::video_sns::normalize_video_targets(&cfg.shorts_publish_targets);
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

pub fn load_agent_history_from(path: &Path, agent_id: &str) -> Result<AgentConversationLog, String> {
    if !path.exists() {
        return Ok(AgentConversationLog {
            agent_id: agent_id.to_string(),
            ..Default::default()
        });
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("대화 기록 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(AgentConversationLog {
            agent_id: agent_id.to_string(),
            ..Default::default()
        });
    }
    let mut log: AgentConversationLog =
        serde_json::from_str(&raw).map_err(|e| format!("대화 기록 JSON 파싱 실패: {}", e))?;
    if log.agent_id.trim().is_empty() {
        log.agent_id = agent_id.to_string();
    }
    Ok(log)
}

pub fn save_agent_history_to(path: &Path, log: &AgentConversationLog) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("대화 기록 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(log)
        .map_err(|e| format!("대화 기록 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("대화 기록 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("대화 기록 파일 저장 실패: {}", e))
}

fn summarize_evicted_message(m: &AgentMessage) -> String {
    let who = if m.role == "user" { "사용자" } else { "에이전트" };
    let clean_text: String = m
        .text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect();
    let mut extras = Vec::new();
    if !m.actions_summary.is_empty() {
        extras.push(format!("실행:[{}]", m.actions_summary.join(", ")));
    }
    for tr in &m.tool_results {
        let mut ids = Vec::new();
        if let Some(ref pid) = tr.post_id {
            ids.push(format!("post={}", pid));
        }
        if let Some(ref did) = tr.deck_id {
            ids.push(format!("deck={}", did));
        }
        if let Some(ref tid) = tr.trend_report_id {
            ids.push(format!("trend={}", tid));
        }
        if let Some(ref aid) = tr.audit_id {
            ids.push(format!("audit={}", aid));
        }
        if let Some(ref jid) = tr.job_id {
            ids.push(format!("job={}", jid));
        }
        if !tr.image_paths.is_empty() {
            ids.push(format!("imgs={}", tr.image_paths.len()));
        }
        if ids.is_empty() {
            extras.push(format!("{}:{}", tr.tool, tr.status));
        } else {
            extras.push(format!("{}:{}({})", tr.tool, tr.status, ids.join(",")));
        }
    }
    if extras.is_empty() {
        format!("- {}: {}", who, clean_text)
    } else {
        format!("- {}: {} [{}]", who, clean_text, extras.join(" | "))
    }
}

pub fn compact_conversation_log(log: &mut AgentConversationLog, max_recent: usize) {
    let keep = max_recent.max(1);
    if log.messages.len() <= keep {
        return;
    }
    let overflow = log.messages.len() - keep;
    let evicted: Vec<AgentMessage> = log.messages.drain(0..overflow).collect();
    log.archived_count = log.archived_count.saturating_add(evicted.len());

    let mut lines: Vec<String> = if log.rolling_summary.trim().is_empty() {
        Vec::new()
    } else {
        log.rolling_summary
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect()
    };
    for msg in &evicted {
        lines.push(summarize_evicted_message(msg));
    }

    // Keep newest lines within ~2,400 chars so the summary stays informative without bloating prompts.
    let mut kept_rev: Vec<String> = Vec::new();
    let mut chars_acc = 0usize;
    for line in lines.into_iter().rev() {
        let len = line.chars().count();
        if !kept_rev.is_empty() && chars_acc + len + 1 > 2400 {
            break;
        }
        chars_acc += len + 1;
        kept_rev.push(line);
    }
    kept_rev.reverse();
    log.rolling_summary = kept_rev.join("\n");
}

pub fn remove_agent_history_file(agent_id: &str) {
    let path = env_check::agent_history_file_path(agent_id);
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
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
        "- 허용 채널: 블로그={} ({}), 카드뉴스={} (기본모드={}, SNS업로드={}), 쇼츠(Kie.ai 전용)={} (모델={}, 해상도={}, {}초)\n",
        agent.config.enable_blog,
        agent.config.blog_platform,
        agent.config.enable_cardnews,
        agent.config.cardnews_mode_id,
        if agent.config.cardnews_publish_platforms.is_empty() {
            "미설정".to_string()
        } else {
            agent.config.cardnews_publish_platforms.join(",")
        },
        agent.config.enable_shorts,
        agent.config
            .shorts_model
            .as_deref()
            .unwrap_or(crate::shorts::DEFAULT_SHORTS_MODEL),
        agent.config.shorts_resolution,
        agent.config.shorts_duration_sec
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
    p.push_str("1. 허용된 채널만 tasks에 넣으세요. 블로그는 최대 1개, 카드뉴스는 최대 1개, 쇼츠(channel: \"shorts\")는 최대 1개까지만 계획하세요.\n");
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
    let mut seen_shorts = false;
    if let Some(arr) = val.get("tasks").and_then(Value::as_array) {
        for item in arr {
            let ch_raw = get_str(item, "channel").to_ascii_lowercase();
            let channel = if ch_raw.contains("short") || ch_raw.contains("video") || ch_raw == "reels" {
                "shorts".to_string()
            } else if ch_raw.contains("card") || ch_raw == "sns" {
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
            if channel == "shorts" && seen_shorts {
                continue;
            }
            let topic = get_str(item, "topic");
            if topic.is_empty() {
                continue;
            }
            if channel == "blog" {
                seen_blog = true;
            } else if channel == "cardnews" {
                seen_cardnews = true;
            } else {
                seen_shorts = true;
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

#[derive(Debug, Clone, Default)]
pub struct GlobalAppContext {
    pub businesses: Vec<BusinessProfile>,
    pub presets: Vec<InstructionPreset>,
    pub scheduler_enabled: bool,
    pub scheduler_jobs: Vec<ScheduleJob>,
    pub recent_posts: Vec<SavedPost>,
    pub recent_decks: Vec<CardNewsDeck>,
    pub recent_trends: Vec<TrendReport>,
    pub image_provider: String,
    pub has_deapi_key: bool,
    pub has_kie_key: bool,
    pub has_naver_keys: bool,
}

fn load_global_app_context_sync(business_id: &str) -> GlobalAppContext {
    let businesses = load_businesses_from(&env_check::businesses_file_path()).unwrap_or_default();
    let presets = load_presets_from(&env_check::presets_file_path()).unwrap_or_default();
    let sched_store =
        scheduler::load_scheduler_store_from(&env_check::scheduler_file_path()).unwrap_or_default();
    let all_posts = load_posts_from(&env_check::posts_file_path()).unwrap_or_default();
    let all_decks = load_decks_from(&env_check::cardnews_decks_file_path()).unwrap_or_default();
    let all_trends =
        trend::load_trend_reports_from(&env_check::trend_reports_file_path()).unwrap_or_default();
    let img_settings =
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
            .unwrap_or_default();
    let trend_settings =
        trend::load_trend_settings_from(&env_check::trend_settings_file_path()).unwrap_or_default();

    let bid = business_id.trim();
    let recent_posts = if bid.is_empty() {
        all_posts.into_iter().take(6).collect()
    } else {
        let mut filtered: Vec<SavedPost> = all_posts
            .iter()
            .filter(|p| p.business_id.as_deref() == Some(bid))
            .take(6)
            .cloned()
            .collect();
        if filtered.is_empty() {
            filtered = all_posts.into_iter().take(5).collect();
        }
        filtered
    };
    let recent_decks = if bid.is_empty() {
        all_decks.into_iter().take(5).collect()
    } else {
        let mut filtered: Vec<CardNewsDeck> = all_decks
            .iter()
            .filter(|d| d.business_id.as_deref() == Some(bid))
            .take(5)
            .cloned()
            .collect();
        if filtered.is_empty() {
            filtered = all_decks.into_iter().take(4).collect();
        }
        filtered
    };
    let recent_trends = if bid.is_empty() {
        all_trends.into_iter().take(4).collect()
    } else {
        let mut filtered: Vec<TrendReport> = all_trends
            .iter()
            .filter(|r| r.business_id.as_deref() == Some(bid))
            .take(4)
            .cloned()
            .collect();
        if filtered.is_empty() {
            filtered = all_trends.into_iter().take(3).collect();
        }
        filtered
    };

    GlobalAppContext {
        businesses,
        presets,
        scheduler_enabled: sched_store.enabled,
        scheduler_jobs: sched_store.jobs,
        recent_posts,
        recent_decks,
        recent_trends,
        image_provider: img_settings
            .provider
            .clone()
            .unwrap_or_else(|| "deapi".to_string()),
        has_deapi_key: !img_settings.deapi_api_key.trim().is_empty(),
        has_kie_key: !img_settings.kie_api_key.trim().is_empty(),
        has_naver_keys: !trend_settings.naver_client_id.trim().is_empty()
            || !trend_settings.naver_ad_api_key.trim().is_empty(),
    }
}

fn format_tool_result_brief(tr: &AgentToolResult) -> String {
    let mut refs = Vec::new();
    if let Some(ref pid) = tr.post_id {
        refs.push(format!("post_id={}", pid));
    }
    if let Some(ref did) = tr.deck_id {
        refs.push(format!("deck_id={}", did));
    }
    if let Some(ref tid) = tr.trend_report_id {
        refs.push(format!("trend_report_id={}", tid));
    }
    if let Some(ref aid) = tr.audit_id {
        refs.push(format!("audit_id={}", aid));
    }
    if let Some(ref jid) = tr.job_id {
        refs.push(format!("job_id={}", jid));
    }
    if let Some(ref url) = tr.url {
        refs.push(format!("url={}", url));
    }
    if !tr.image_paths.is_empty() {
        refs.push(format!("images={}장", tr.image_paths.len()));
    }
    if refs.is_empty() {
        format!("{}({}): {}", tr.tool, tr.status, tr.title)
    } else {
        format!("{}({}): {} [{}]", tr.tool, tr.status, tr.title, refs.join(", "))
    }
}

pub fn extract_urls_from_text(text: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find("http://").or_else(|| rest.find("https://")) {
        // Choose whichever scheme starts earliest when both exist.
        let earliest = match (rest.find("http://"), rest.find("https://")) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => pos,
        };
        let slice = &rest[earliest..];
        let end = slice
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '[' | ']' | '{' | '}')
            })
            .unwrap_or(slice.len());
        let candidate = slice[..end]
            .trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | '）'));
        if (candidate.starts_with("http://") || candidate.starts_with("https://"))
            && candidate.len() > 10
            && !urls.iter().any(|u: &String| u.eq_ignore_ascii_case(candidate))
        {
            urls.push(candidate.to_string());
            if urls.len() >= 2 {
                break;
            }
        }
        let next_start = earliest + end.max(1);
        if next_start >= rest.len() {
            break;
        }
        rest = &rest[next_start..];
    }
    urls
}

const TOOL_CATALOG_PROMPT: &str = r#"[사용 가능한 전체 도구 목록 (한 턴에 최대 6개까지 순서대로 실행)]
1. create_or_update_business: {"name": "업체명", "category": "업종", "description": "상세소개"} — 업체 신규 등록/수정 및 에이전트 연결 (첨부 사진 자동 포함)
2. update_agent_config: {"autonomy_mode": "approval|draft_auto|full_auto", "enable_blog": true, "enable_cardnews": true, "enable_shorts": false, "shorts_model": "bytedance/seedance-2-fast|bytedance/seedance-2-mini|bytedance/seedance-2|bytedance/seedance-2-5-flash|bytedance/seedance-2-5|bytedance/seedance-2-6-flash|bytedance/seedance-2-6|muse/video-2-0|happywan/video|happywan/video-prime|pixverse-v7/reference-to-video|kling-4.0/reference-to-video|wan/2-7-r2v|ltx/2-5-fast-audio-to-video", "shorts_resolution": "480p|720p|1080p|1440p|2k|4k", "shorts_duration_sec": 5, "shorts_scene_count": 1, "cardnews_publish_platforms": ["instagram","facebook","threads"], "facebook_page_url": "선택: 페이스북 페이지 URL", "blog_platform": "naver|tistory", "blog_url": "주소", "blog_image_count": "auto", "cardnews_mode_id": "auto|info_card|swipe_comic|magazine_photo|checklist_tips", "cardnews_slide_count": 6, "min_interval_hours": 24, "max_interval_hours": 168, "preferred_time": "10:00", "active_weekdays": [1,2,3,4,5], "goal": "목표", "brand_voice": "말투", "enabled": true} (변경할 키만 포함; blog_image_count는 "auto"(2000자 기준 5~8장) 또는 0~12)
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
13. generate_images: {"prompts": ["이미지 프롬프트1", "프롬프트2"], "aspect_ratio": "1:1|4:5|16:9|3:4|4:3|9:16", "provider": "deapi|kie(생략 시 설정값)", "attach_to_post_id": "선택: 생성 후 블로그 글에 첨부"} — AI 단일/배치 이미지 생성
14. manage_posts: {"action": "list|get|update|confirm|delete", "post_id": "대상 ID", "title": "제목", "html": "본문HTML", "tags": ["태그"], "confirmed": true, "limit": 10} — 저장된 블로그 글 조회·수정·확정·삭제
15. manage_cardnews: {"action": "list|get|confirm|delete|review_consistency|regenerate_slides|export", "deck_id": "덱 ID", "confirmed": true, "slide_indices": [0, 2], "fix_hints": {"0": "수정지침"}, "export_dir": "생략 시 ~/Downloads"} — 카드뉴스 목록/상세/발행승인/삭제/일관성 검수/슬라이드 재생성/파일 내보내기
16. manage_scheduler: {"action": "list|create|update|toggle|delete|run_now|toggle_global", "job_id": "작업 ID", "name": "작업명", "job_action": "generate_blog|generate_cardnews|generate_and_upload_blog|upload_confirmed_blog|generate_shorts|generate_and_upload_shorts|upload_confirmed_shorts|generate_and_upload_cardnews|upload_confirmed_cardnews|analyze_trend|run_content_agent", "topic": "주제", "custom_prompt": "추가 프롬프트", "sns_platforms": ["instagram","facebook","threads"], "sns_targets": [{"platform":"instagram","profile_id":"선택"}], "video_targets": [{"platform":"youtube|tiktok|instagram|threads|naver_tv","profile_id":"선택","visibility":"public"}], "facebook_page_url": "선택", "shorts_model": "bytedance/seedance-2-fast", "shorts_resolution": "720p", "shorts_duration_sec": 5, "fixed_time": "09:00", "weekdays": [1,2,3,4,5], "interval_days": 1, "enabled": true} — 예약 스케줄 작업 전체 제어 (쇼츠 생성·업로드 및 SNS 카드뉴스 멀티프로필 업로드 포함)
17. manage_businesses: {"action": "list|switch|update|delete", "business_id": "업체 ID", "name": "업체명", "category": "업종", "description": "소개"} — 등록된 업체 조회·전환·수정·삭제
18. manage_presets: {"action": "list|create|update|delete", "preset_id": "프리셋 ID", "name": "이름", "text": "지침 본문", "business_id": "생략 시 공용"} — 작성 지침 프리셋 조회·생성·수정·삭제
19. manage_trends: {"action": "list|get|delete|queue_to_scheduler", "report_id": "리포트 ID", "job_id": "생략 시 새 큐 작업 생성", "limit": 5} — 트렌드 리포트 조회·삭제 및 추천 주제를 스케줄러 큐로 연결
20. manage_quality: {"action": "list_audits|list_directives|toggle_directive|delete_directive|delete_audit", "id": "대상 ID", "active": true} — 성과 진단 및 품질 지침 조회·토글·삭제
21. manage_app_settings: {"action": "get_status|update_image_settings|update_agent_model|check_login", "image_provider": "deapi|kie", "deapi_model": "모델ID", "kie_model": "모델ID", "text_model": "텍스트모델ID", "platform": "naver|tistory|instagram|facebook|threads|youtube|tiktok|naver_tv", "profile_id": "선택: 특정 브라우저 프로필 ID"} — API 연동 상태 확인(Kie.ai 쇼츠 키 포함·비밀키 비노출), 모델 변경, 블로그·SNS·영상 플랫폼 브라우저 프로필별 로그인 점검
22. navigate_app: {"tab": "blog|trend|quality|cardnews|shorts|single-image|business|scheduler|agent|settings", "post_id": "선택", "deck_id": "선택", "report_id": "선택", "audit_id": "선택"} — 앱 화면 탭 전환 또는 설정 창 열기
23. browse_url: {"url": "https://..."} — 내장 브라우저로 웹페이지를 열어 제목·본문·접근 가능 여부를 확인 (사용자가 URL을 주고 질문/요약/참고/분석을 요청하면 반드시 먼저 호출, "done": false)
24. generate_shorts: {"topic": "쇼츠 영상 주제", "instructions": "추가 연출 지침", "model": "bytedance/seedance-2-fast|bytedance/seedance-2-mini|bytedance/seedance-2|bytedance/seedance-2-5-flash|bytedance/seedance-2-5|bytedance/seedance-2-6-flash|bytedance/seedance-2-6|muse/video-2-0|happywan/video|happywan/video-prime|pixverse-v7/reference-to-video|kling-4.0/reference-to-video|wan/2-7-r2v|ltx/2-5-fast-audio-to-video (생략 시 설정값)", "resolution": "480p|720p|1080p|1440p|2k|4k (모델 지원 해상도, 생략 시 설정값)", "duration_sec": 5, "scene_count": 1, "aspect_ratio": "9:16|16:9|1:1", "with_audio": true, "ref_image_path": "선택: 시작 이미지 경로"} — AI 쇼츠 기획(첫 프레임 이미지 포함) + Seed Audio 1.5 음성 생성 + Kie.ai 이미지·음성 레퍼런스 영상 생성 (Kie.ai API 키 미설정 시 설정 안내 반환)
25. manage_shorts: {"action": "list|get|confirm|delete|export", "project_id": "쇼츠 프로젝트 ID", "confirmed": true, "export_dir": "생략 시 ~/Downloads"} — 생성된 쇼츠 영상 보관함 조회·발행승인·삭제·MP4 내보내기
26. publish_cardnews: {"deck_id": "생략 시 최근 카드뉴스", "platforms": ["instagram","facebook","threads"], "targets": [{"platform":"instagram","profile_id":"선택(다른 계정 프로필)","target_url":"선택"}], "facebook_page_url": "선택: 페이스북 페이지 URL", "profile_id": "선택: 기본 프로필 ID"} — 전용 Chrome 프로필(멀티계정 지원)로 인스타그램·페이스북·쓰레드에 카드뉴스 업로드
27. publish_shorts: {"project_id": "생략 시 최근 쇼츠", "targets": [{"platform":"youtube|tiktok|instagram|threads|naver_tv","profile_id":"선택(다른 계정 프로필)","visibility":"public|unlisted|private"}], "scene_index": 0} — 전용 Chrome 프로필(멀티계정 지원)로 유튜브·틱톡·인스타그램·쓰레드·네이버TV에 쇼츠 MP4 업로드

도구 호출 엄격 규칙 (최우선):
- **일반 대화·질문·인사·설명·아이디어 논의·추천 요청**에는 반드시 `"tool_calls": []`, `"done": true`로 답만 하세요.
- 사용자가 명시적으로 "작성해줘/생성해줘/만들어줘/발행해줘/삭제해줘/수정해줘/실행해줘/예약해줘"라고 지시하지 않은 이상, **`generate_blog_post`, `generate_cardnews`, `generate_images`, `publish_blog_post`, `run_full_cycle`, `manage_*`의 create/update/delete/confirm/run_now 같은 쓰기·생성 도구를 절대 호출하지 마세요.**
- **사용자가 URL(`http://`, `https://`)을 제공**하면, 성과 추적 등록을 명시하지 않은 한 `register_tracked_url`이나 `generate_blog_post` 대신 **`browse_url`을 먼저 호출**하고 `"done": false`로 설정해 실제 페이지 내용을 읽은 뒤 답하세요.
- 앱 내부 데이터를 확인해야 답할 수 있는 질문(예: "저장된 글 뭐 있어?", "스케줄 켜져 있어?")은 읽기 전용 액션(`list`/`get`/`get_status`/`check_login`)만 `"done": false`로 호출하세요.
- 도구 실행이 실패(`error`/`warn`)하거나 웹페이지가 로그인 필요·차단·접속 불가·빈 화면이면 **내용을 추측하거나 지어내지 말고**, 실제 이유를 솔직하게 안내한 뒤 현실적인 대안(예: 본문 붙여넣기, 다른 링크 제공, 로그인 확인)을 제안하세요.
- 중요: 외부 CLI 도구를 호출하지 말고 아래 JSON 객체 1개만 출력하세요.

출력 JSON 스키마 (도구가 필요 없으면 빈 배열, 도구 호출 시 형식은 {"tool": "도구명", "args": {...}}):
{
  "reply": "사용자에게 전하는 자연스럽고 정확한 한국어 답변",
  "tool_calls": [],
  "done": true,
  "suggested_followups": ["사용자가 이어서 누를 만한 후속 프롬프트 2~3개"],
  "add_pending_request": null,
  "update_goal": null,
  "add_directive": null,
  "directive_channel": null,
  "suggest_run_now": false
}"#;

pub fn build_chat_prompt(
    agent: &ContentAgent,
    biz: Option<&BusinessProfile>,
    recent_audits: &[QualityAudit],
    latest_trend: Option<&TrendReport>,
    attached_images: &[String],
    recent_posts: &[SavedPost],
    recent_decks: &[CardNewsDeck],
    history_summary: &str,
    history_messages: &[AgentMessage],
    app_ctx: &GlobalAppContext,
    user_message: &str,
) -> String {
    let mut p = String::new();
    p.push_str("당신은 BlogPoster 프로그램의 모든 기능(업체관리·트렌드분석·블로그·카드뉴스·이미지생성·발행·성과분석·품질지침·프리셋·스케줄러·설정·화면이동)을 유기적으로 연결·통제하는 AI 총괄 매니저입니다.\n");
    p.push_str("사용자의 요청을 이해해 친절하고 구체적으로 답변하고, 필요한 도구(`tool_calls`)가 있으면 아래 22개 도구 중에서 선택해 JSON으로 반환하세요.\n\n");

    if let Some(b) = biz {
        p.push_str(&format!("[연결된 업체] id={}, 이름=\"{}\", 업종=\"{}\"\n", b.id, b.name.trim(), b.category.trim()));
        if !b.description.trim().is_empty() {
            let desc: String = b.description.trim().chars().take(400).collect();
            p.push_str(&format!("- 업체 소개: {}\n", desc));
        }
        p.push_str(&format!("- 등록 참고 사진: {}장\n", b.images.len()));
    } else {
        p.push_str("[연결된 업체] 아직 없음 (사용자가 업체 정보를 알려주거나 기존 업체 전환을 원하면 `create_or_update_business` 또는 `manage_businesses`를 호출하세요)\n");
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
        p.push_str(&format!("- 최근 트렌드(id={}): {} (핵심 키워드: {})\n", tr.id, tr.title.trim(), kws.join(", ")));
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

    let posts_src = if recent_posts.is_empty() {
        &app_ctx.recent_posts
    } else {
        recent_posts
    };
    if !posts_src.is_empty() {
        p.push_str("- 최근 블로그 글:\n");
        for post in posts_src.iter().take(6) {
            let uploaded = !post.uploads.is_empty();
            p.push_str(&format!(
                "  * id={} | \"{}\" (확정={}, 업로드={})\n",
                post.id, post.title.trim(), post.confirmed, uploaded
            ));
        }
    }

    let decks_src = if recent_decks.is_empty() {
        &app_ctx.recent_decks
    } else {
        recent_decks
    };
    if !decks_src.is_empty() {
        p.push_str("- 최근 카드뉴스:\n");
        for d in decks_src.iter().take(5) {
            p.push_str(&format!("  * id={} | \"{}\" ({}장)\n", d.id, d.title.trim(), d.slides.len()));
        }
    }

    p.push_str("\n[앱 전체 현황]\n");
    if app_ctx.businesses.is_empty() {
        p.push_str("- 등록 업체: 없음\n");
    } else {
        let biz_list: Vec<String> = app_ctx
            .businesses
            .iter()
            .take(8)
            .map(|b| format!("{} (id={}, {})", b.name.trim(), b.id, b.category.trim()))
            .collect();
        p.push_str(&format!("- 전체 업체({}개): {}\n", app_ctx.businesses.len(), biz_list.join(", ")));
    }
    if !app_ctx.presets.is_empty() {
        let pr_list: Vec<String> = app_ctx
            .presets
            .iter()
            .take(6)
            .map(|pr| format!("{} (id={})", pr.name.trim(), pr.id))
            .collect();
        p.push_str(&format!("- 지침 프리셋({}개): {}\n", app_ctx.presets.len(), pr_list.join(", ")));
    }
    let active_jobs = app_ctx.scheduler_jobs.iter().filter(|j| j.enabled).count();
    p.push_str(&format!(
        "- 스케줄러: 전역활성={}, 총 작업 {}개(활성 {}개)\n",
        app_ctx.scheduler_enabled,
        app_ctx.scheduler_jobs.len(),
        active_jobs
    ));
    for job in app_ctx.scheduler_jobs.iter().take(5) {
        p.push_str(&format!(
            "  * job_id={} | \"{}\" (활성={})\n",
            job.id, job.name.trim(), job.enabled
        ));
    }
    if !app_ctx.recent_trends.is_empty() {
        let tr_list: Vec<String> = app_ctx
            .recent_trends
            .iter()
            .take(3)
            .map(|r| format!("{} (id={})", r.title.trim(), r.id))
            .collect();
        p.push_str(&format!("- 저장된 트렌드 리포트: {}\n", tr_list.join(", ")));
    }
    p.push_str(&format!(
        "- API 연동 상태: 이미지공급자={}, deAPI키={}, Kie키={}, 네이버트렌드키={}\n",
        app_ctx.image_provider,
        if app_ctx.has_deapi_key { "연동됨" } else { "미설정" },
        if app_ctx.has_kie_key { "연동됨" } else { "미설정" },
        if app_ctx.has_naver_keys { "연동됨" } else { "미설정" },
    ));

    if !attached_images.is_empty() {
        p.push_str(&format!("- 이번 메시지에 첨부된 이미지 {}장 (업체 사진으로 자동 등록 가능)\n", attached_images.len()));
    }

    if !history_summary.trim().is_empty() {
        p.push_str("\n[누적 대화 요약]\n");
        p.push_str(history_summary.trim());
        p.push('\n');
    }

    let msgs_for_prompt = if history_messages.is_empty() {
        &agent.messages
    } else {
        history_messages
    };
    if !msgs_for_prompt.is_empty() {
        p.push_str("\n[최근 대화]\n");
        for m in msgs_for_prompt.iter().rev().take(20).rev() {
            let who = if m.role == "user" { "사용자" } else { "에이전트" };
            let txt: String = m.text.trim().chars().take(1200).collect();
            p.push_str(&format!("- {}: {}\n", who, txt));
            if !m.actions_summary.is_empty() {
                p.push_str(&format!("  · 실행: {}\n", m.actions_summary.join(" / ")));
            }
            if !m.tool_results.is_empty() {
                let tr_lines: Vec<String> = m
                    .tool_results
                    .iter()
                    .take(6)
                    .map(format_tool_result_brief)
                    .collect();
                p.push_str(&format!("  · 도구결과: {}\n", tr_lines.join(" ; ")));
            }
        }
    }

    p.push_str(&format!("\n[이번 사용자 프롬프트]\n{}\n", user_message.trim()));
    let detected_urls = extract_urls_from_text(user_message);
    if !detected_urls.is_empty() {
        p.push_str(&format!(
            "\n[메시지에서 감지된 URL]\n{}\n→ 링크 내용 확인·요약·분석이 필요하면 `browse_url`을 `\"done\": false`로 먼저 호출하세요.\n",
            detected_urls.join("\n")
        ));
    }
    p.push('\n');
    p.push_str(TOOL_CATALOG_PROMPT);
    p.push('\n');
    p
}

pub fn build_react_followup_prompt(
    agent: &ContentAgent,
    user_message: &str,
    step: usize,
    max_steps: usize,
    accumulated_results: &[AgentToolResult],
) -> String {
    let mut p = String::new();
    p.push_str(&format!(
        "당신은 BlogPoster AI 총괄 매니저입니다. 현재 멀티스텝 ReAct 추론 중입니다 (완료 단계 {}/{}).\n",
        step, max_steps
    ));
    p.push_str(&format!(
        "[에이전트 상태] 이름=\"{}\", 연결업체ID=\"{}\", 자율성={}\n",
        agent.name,
        if agent.business_id.is_empty() { "없음" } else { agent.business_id.as_str() },
        agent.config.autonomy_mode
    ));
    p.push_str(&format!("\n[원래 사용자 요청]\n{}\n", user_message.trim()));

    p.push_str("\n[지금까지 실행한 도구 결과]\n");
    if accumulated_results.is_empty() {
        p.push_str("- 없음\n");
    } else {
        for (idx, tr) in accumulated_results.iter().enumerate() {
            let det: String = tr.detail.trim().chars().take(3600).collect();
            p.push_str(&format!(
                "{}. [{}] {} — {}\n   세부: {}\n",
                idx + 1,
                tr.status,
                format_tool_result_brief(tr),
                tr.title,
                det
            ));
            if !tr.image_paths.is_empty() {
                p.push_str(&format!("   이미지경로: {}\n", tr.image_paths.join(", ")));
            }
        }
    }

    p.push_str("\n지시:\n");
    p.push_str("- 위 실제 도구 실행 결과(ID, 웹페이지 본문, 오류, 목록, 생성 결과)를 근거로 답하세요.\n");
    p.push_str("- 도구 실행이 `error`/`warn`이거나 페이지가 차단·로그인 필요·빈 화면이라면 절대 내용을 지어내지 말고, 실패 이유와 대안을 솔직하게 안내하세요.\n");
    p.push_str("- 사용자가 요청하지 않은 쓰기·생성 도구(`generate_blog_post` 등)는 절대 추가로 호출하지 마세요.\n");
    p.push_str("- 답변할 근거가 모였거나 실패 안내만 남았다면 `\"tool_calls\": []`, `\"done\": true`로 설정하고 최종 한국어 답변을 `reply`에 작성하세요.\n\n");
    p.push_str(TOOL_CATALOG_PROMPT);
    p.push('\n');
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

    let tool_calls: Vec<AgentToolCall> = val
        .get("tool_calls")
        .and_then(Value::as_array)
        .map(|arr| {
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for item in arr {
                let func_obj = item.get("function");
                let raw_name = item
                    .get("tool")
                    .or_else(|| item.get("name"))
                    .or_else(|| item.get("tool_name"))
                    .or_else(|| func_obj.and_then(|f| f.get("name")))
                    .and_then(Value::as_str);
                let Some(tool) = raw_name
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty()
                            && *s != "도구명"
                            && !s.eq_ignore_ascii_case("tool_name")
                    })
                    .map(str::to_ascii_lowercase)
                else {
                    continue;
                };
                let raw_args = item
                    .get("args")
                    .or_else(|| item.get("arguments"))
                    .or_else(|| item.get("params"))
                    .or_else(|| item.get("parameters"))
                    .or_else(|| item.get("input"))
                    .or_else(|| func_obj.and_then(|f| f.get("arguments")));
                let args = match raw_args {
                    Some(Value::String(s)) => serde_json::from_str::<Value>(s.trim())
                        .unwrap_or_else(|_| serde_json::json!({})),
                    Some(v) if !v.is_null() => v.clone(),
                    _ => serde_json::json!({}),
                };
                let dedup_key = format!("{}|{}", tool, args);
                if seen.insert(dedup_key) {
                    out.push(AgentToolCall { tool, args });
                    if out.len() >= 6 {
                        break;
                    }
                }
            }
            out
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

    let done = val
        .get("done")
        .and_then(Value::as_bool)
        .unwrap_or(tool_calls.is_empty());

    Ok(AgentChatReply {
        reply,
        tool_calls,
        suggested_followups,
        add_pending_request,
        update_goal,
        add_directive,
        directive_channel,
        suggest_run_now,
        done,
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
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;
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
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;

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
    let strat_stdout = run_ai_prompt(
        &agy_path,
        &strat_prompt,
        eff_model.as_deref(),
        &std::env::temp_dir(),
        AGY_AGENT_TIMEOUT_SECS,
        "TIMEOUT|에이전트 전략 수립 시간이 초과되었습니다 (140초).",
        false,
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
            || (t.channel == "shorts" && agent.config.enable_shorts)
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
                auto_image_count: agent.config.blog_image_count.min(crate::gemini::MAX_AUTO_BLOG_IMAGES),
                auto_image_dynamic: agent.config.blog_image_dynamic,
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

                    let sns_targets = agent.config.cardnews_publish_platforms.clone();
                    let mode_str = agent.config.autonomy_mode.as_str();
                    let now_i = now_epoch_ms();
                    if !sns_targets.is_empty() && mode_str == "full_auto" {
                        emit_agent_progress(
                            app,
                            agent_id,
                            "publish_cardnews",
                            86,
                            &format!("SNS({}) 카드뉴스 자동 업로드 중...", sns_targets.join(", ")),
                            &deck.title,
                            &mut progress_ctx,
                        )
                        .await;
                        let app_state = app.state::<AppState>();
                        match crate::publish_cardnews_sns_internal(
                            app,
                            &app_state,
                            &deck.id,
                            &sns_targets,
                            Some(&biz.id),
                            agent.config.cardnews_sns_profile_id.as_deref(),
                            None,
                            agent.config.facebook_page_url.as_deref(),
                            None,
                        )
                        .await
                        {
                            Ok(resp) if resp.success_count > 0 => {
                                let _ = app.emit("scheduler-cardnews-updated", &resp.deck.id);
                                for o in resp.outcomes.iter().filter(|o| o.ok) {
                                    if let Some(ref u) = o.url {
                                        if published_url.is_none() {
                                            published_url = Some(u.clone());
                                        }
                                        let norm_u = u.trim().trim_end_matches('/').to_ascii_lowercase();
                                        if !agent.tracked_posts.iter().any(|t| {
                                            t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_u
                                        }) {
                                            agent.tracked_posts.insert(
                                                0,
                                                TrackedContentItem {
                                                    id: format!("trk_sns_{}_{}", o.platform, now_epoch_ms()),
                                                    channel: "sns".to_string(),
                                                    platform: normalize_platform(&o.platform).to_string(),
                                                    source_id: Some(deck.id.clone()),
                                                    profile_id: o.profile_id.clone(),
                                                    url: u.clone(),
                                                    title: deck.title.clone(),
                                                    content_excerpt: deck.caption.chars().take(600).collect(),
                                                    published_at: now_epoch_ms(),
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
                                let ok_names: Vec<String> = resp
                                    .outcomes
                                    .iter()
                                    .filter(|o| o.ok)
                                    .map(|o| o.display_name.clone())
                                    .collect();
                                steps.push(AgentStepLog {
                                    phase: "publish_cardnews".to_string(),
                                    label: "카드뉴스 SNS 자동 발행".to_string(),
                                    status: "ok".to_string(),
                                    detail: format!("{} 업로드 완료: \"{}\"", ok_names.join("·"), deck.title),
                                    timestamp: now_epoch_ms(),
                                });
                            }
                            Ok(resp) => {
                                partial_warn = true;
                                let errs: Vec<String> = resp
                                    .outcomes
                                    .iter()
                                    .filter(|o| !o.ok)
                                    .map(|o| format!("{}: {}", o.display_name, o.message))
                                    .collect();
                                ensure_inbox_item_dedup(
                                    &mut agent.inbox,
                                    AgentInboxItem {
                                        id: format!("inb_cnpub_{}", now_i),
                                        kind: "cardnews_publish_approval".to_string(),
                                        status: "open".to_string(),
                                        title: format!("카드뉴스 SNS 업로드 확인: {}", deck.title),
                                        summary: format!("대상: {} · 자동 업로드 실패({})", sns_targets.join(", "), errs.join(" / ")),
                                        post_id: None,
                                        deck_id: Some(deck.id.clone()),
                                        audit_id: None,
                                        tracked_id: None,
                                        url: None,
                                        question: Some("SNS 로그인 상태를 확인한 뒤 'SNS 업로드 승인'을 눌러 발행하세요.".to_string()),
                                        rationale: Some(task.rationale.clone()),
                                        created_at: now_i,
                                        resolved_at: None,
                                    },
                                );
                            }
                            Err(err) => {
                                partial_warn = true;
                                steps.push(AgentStepLog {
                                    phase: "publish_cardnews".to_string(),
                                    label: "카드뉴스 SNS 업로드 실패".to_string(),
                                    status: "warn".to_string(),
                                    detail: err,
                                    timestamp: now_epoch_ms(),
                                });
                            }
                        }
                    } else if !sns_targets.is_empty() {
                        ensure_inbox_item_dedup(
                            &mut agent.inbox,
                            AgentInboxItem {
                                id: format!("inb_cnpub_{}", now_i),
                                kind: "cardnews_publish_approval".to_string(),
                                status: "open".to_string(),
                                title: format!("카드뉴스 SNS 발행 승인 대기: {}", deck.title),
                                summary: format!(
                                    "{}장 슬라이드{} · 대상 SNS: {}",
                                    deck.slides.len(),
                                    qc_note,
                                    sns_targets
                                        .iter()
                                        .map(|p| crate::platforms::sns::sns_display_name(p))
                                        .collect::<Vec<_>>()
                                        .join("·")
                                ),
                                post_id: None,
                                deck_id: Some(deck.id.clone()),
                                audit_id: None,
                                tracked_id: None,
                                url: None,
                                question: Some(
                                    "승인 버튼을 누르면 선택한 SNS(인스타그램·페이스북·쓰레드)에 바로 업로드합니다.".to_string(),
                                ),
                                rationale: Some(task.rationale.clone()),
                                created_at: now_i,
                                resolved_at: None,
                            },
                        );
                    } else {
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
                                    "SNS에 업로드하거나 내보낸 뒤 게시물 URL을 등록하면 D+3/D+7 성과를 자동 분석합니다.".to_string(),
                                ),
                                rationale: Some(task.rationale.clone()),
                                created_at: now_i,
                                resolved_at: None,
                            },
                        );
                    }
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
        } else if task.channel == "shorts" {
            emit_agent_progress(
                app,
                agent_id,
                "produce_shorts",
                84,
                &format!("쇼츠 영상(Kie.ai) 기획·생성 중: {}", task.topic),
                &task.rationale,
                &mut progress_ctx,
            )
            .await;

            let img_settings = tokio::task::spawn_blocking(|| {
                image_gen::load_image_settings_from(&env_check::image_settings_file_path())
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();

            if let Err(key_err) = crate::shorts::require_kie_api_key(&img_settings) {
                partial_warn = true;
                let now_i = now_epoch_ms();
                ensure_inbox_item_dedup(
                    &mut agent.inbox,
                    AgentInboxItem {
                        id: format!("inb_kie_{}", now_i),
                        kind: "kie_api_key_needed".to_string(),
                        status: "open".to_string(),
                        title: "쇼츠 영상 생성을 위해 Kie.ai API 키가 필요합니다".to_string(),
                        summary: format!("계획된 쇼츠 주제: {}", task.topic),
                        post_id: None,
                        deck_id: None,
                        audit_id: None,
                        tracked_id: None,
                        url: None,
                        question: Some("쇼츠 영상 생성은 Kie.ai 전용입니다. API 설정에서 Kie.ai API 키를 입력해 주세요.".to_string()),
                        rationale: Some(key_err.clone()),
                        created_at: now_i,
                        resolved_at: None,
                    },
                );
                steps.push(AgentStepLog {
                    phase: "produce_shorts".to_string(),
                    label: "쇼츠 생성 보류 (Kie.ai 키 필요)".to_string(),
                    status: "warn".to_string(),
                    detail: key_err,
                    timestamp: now_epoch_ms(),
                });
            } else {
                let req = crate::shorts::PlanShortsRequest {
                    topic: task.topic.clone(),
                    instructions: composed_inst,
                    video_format: crate::shorts::normalize_video_format("", agent.config.shorts_scene_count),
                    aspect_ratio: agent.config.shorts_aspect_ratio.clone(),
                    model: agent
                        .config
                        .shorts_model
                        .clone()
                        .unwrap_or_else(|| crate::shorts::DEFAULT_SHORTS_MODEL.to_string()),
                    resolution: agent.config.shorts_resolution.clone(),
                    duration_sec: agent.config.shorts_duration_sec,
                    scene_count: agent.config.shorts_scene_count,
                    with_audio: agent.config.shorts_with_audio,
                    business_id: Some(biz.id.clone()),
                    business_context: scheduler::build_business_context(Some(&biz), "auto"),
                    quality_directives: sns_directives.clone(),
                    ref_image_path: biz.images.first().map(|img| img.path.clone()),
                    image_provider: None,
                    image_model: None,
                    generate_first_frames: false,
                    text_model: eff_model.clone(),
                    ..Default::default()
                };
                match crate::shorts::plan_shorts_project(&agy_path, &req).await {
                    Ok(planned) => {
                        let app_c = app.clone();
                        let on_p = move |msg: &str| {
                            let _ = app_c.emit("shorts-progress", msg);
                        };
                        let projects_path = env_check::shorts_projects_file_path();
                        let on_saved = move |snapshot: &crate::shorts::ShortsProject| {
                            let _ = crate::shorts::upsert_shorts_project_in(&projects_path, snapshot.clone());
                        };
                        match crate::shorts::generate_shorts_videos(&planned, &img_settings, None, &on_p, &on_saved).await {
                            Ok(gen_proj) => {
                                let saved_proj = tokio::task::spawn_blocking(move || {
                                    crate::shorts::upsert_shorts_project_in(
                                        &env_check::shorts_projects_file_path(),
                                        gen_proj,
                                    )
                                })
                                .await
                                .ok()
                                .and_then(|r| r.ok())
                                .unwrap_or(planned);
                                let _ = app.emit("scheduler-shorts-updated", &saved_proj.id);
                                steps.push(AgentStepLog {
                                    phase: "produce_shorts".to_string(),
                                    label: "쇼츠 영상 제작 완료".to_string(),
                                    status: "ok".to_string(),
                                    detail: format!(
                                        "\"{}\" (Kie.ai {} · {}씬)",
                                        saved_proj.title,
                                        saved_proj.model,
                                        saved_proj.scenes.len()
                                    ),
                                    timestamp: now_epoch_ms(),
                                });

                                let vid_targets = agent.config.shorts_publish_targets.clone();
                                if !vid_targets.is_empty() {
                                    let mode_str = agent.config.autonomy_mode.as_str();
                                    let now_i = now_epoch_ms();
                                    if mode_str == "full_auto" {
                                        let app_state = app.state::<AppState>();
                                        match crate::publish_shorts_video_targets_internal(
                                            app,
                                            &app_state,
                                            &saved_proj.id,
                                            &vid_targets,
                                            Some(&biz.id),
                                            None,
                                            None,
                                            None,
                                        )
                                        .await
                                        {
                                            Ok(resp) if resp.success_count > 0 => {
                                                let _ = app.emit("scheduler-shorts-updated", &resp.project.id);
                                                let ok_names: Vec<String> = resp
                                                    .outcomes
                                                    .iter()
                                                    .filter(|o| o.ok)
                                                    .map(|o| o.display_name.clone())
                                                    .collect();
                                                steps.push(AgentStepLog {
                                                    phase: "publish_shorts".to_string(),
                                                    label: "쇼츠 영상 자동 업로드".to_string(),
                                                    status: "ok".to_string(),
                                                    detail: format!("{} 업로드 완료", ok_names.join("·")),
                                                    timestamp: now_epoch_ms(),
                                                });
                                            }
                                            _ => {
                                                partial_warn = true;
                                                ensure_inbox_item_dedup(
                                                    &mut agent.inbox,
                                                    AgentInboxItem {
                                                        id: format!("inb_shpub_{}", now_i),
                                                        kind: "shorts_publish_approval".to_string(),
                                                        status: "open".to_string(),
                                                        title: format!("쇼츠 영상 업로드 확인: {}", saved_proj.title),
                                                        summary: format!("대상 {}곳 · 로그인 확인 후 승인해 주세요.", vid_targets.len()),
                                                        post_id: None,
                                                        deck_id: Some(saved_proj.id.clone()),
                                                        audit_id: None,
                                                        tracked_id: None,
                                                        url: None,
                                                        question: Some("승인 버튼을 누르면 설정된 영상 플랫폼에 업로드합니다.".to_string()),
                                                        rationale: Some(task.rationale.clone()),
                                                        created_at: now_i,
                                                        resolved_at: None,
                                                    },
                                                );
                                            }
                                        }
                                    } else {
                                        ensure_inbox_item_dedup(
                                            &mut agent.inbox,
                                            AgentInboxItem {
                                                id: format!("inb_shpub_{}", now_i),
                                                kind: "shorts_publish_approval".to_string(),
                                                status: "open".to_string(),
                                                title: format!("쇼츠 영상 업로드 승인 대기: {}", saved_proj.title),
                                                summary: format!(
                                                    "대상: {}",
                                                    vid_targets
                                                        .iter()
                                                        .map(|t| crate::platforms::video_sns::video_platform_display_name(&t.platform))
                                                        .collect::<Vec<_>>()
                                                        .join("·")
                                                ),
                                                post_id: None,
                                                deck_id: Some(saved_proj.id.clone()),
                                                audit_id: None,
                                                tracked_id: None,
                                                url: None,
                                                question: Some("승인 버튼을 누르면 선택한 영상 플랫폼에 바로 업로드합니다.".to_string()),
                                                rationale: Some(task.rationale.clone()),
                                                created_at: now_i,
                                                resolved_at: None,
                                            },
                                        );
                                    }
                                }
                            }
                            Err(err) => {
                                partial_warn = true;
                                steps.push(AgentStepLog {
                                    phase: "produce_shorts".to_string(),
                                    label: "쇼츠 영상 생성 실패".to_string(),
                                    status: "warn".to_string(),
                                    detail: err,
                                    timestamp: now_epoch_ms(),
                                });
                            }
                        }
                    }
                    Err(err) => {
                        partial_warn = true;
                        steps.push(AgentStepLog {
                            phase: "produce_shorts".to_string(),
                            label: "쇼츠 기획 실패".to_string(),
                            status: "warn".to_string(),
                            detail: err,
                            timestamp: now_epoch_ms(),
                        });
                    }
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

    // Handle Shorts video publish approval when kind == "shorts_publish_approval"
    if agent.inbox[inbox_idx].kind == "shorts_publish_approval" {
        if let Some(proj_id) = agent.inbox[inbox_idx].deck_id.clone() {
            let targets = if agent.config.shorts_publish_targets.is_empty() {
                vec![crate::platforms::sns::SnsUploadTarget {
                    platform: "youtube".to_string(),
                    profile_id: None,
                    target_url: None,
                    visibility: Some("public".to_string()),
                }]
            } else {
                agent.config.shorts_publish_targets.clone()
            };
            let app_state = app.state::<AppState>();
            let resp = crate::publish_shorts_video_targets_internal(
                app,
                &app_state,
                &proj_id,
                &targets,
                clean_opt(Some(&agent.business_id)).as_deref(),
                None,
                None,
                None,
            )
            .await?;
            if resp.success_count == 0 {
                let errs: Vec<String> = resp
                    .outcomes
                    .iter()
                    .map(|o| format!("{}: {}", o.display_name, o.message))
                    .collect();
                return Err(format!("쇼츠 영상 업로드 실패: {}", errs.join(" | ")));
            }
            let now = now_epoch_ms();
            if let Some(first_url) = resp.outcomes.iter().find_map(|o| o.url.clone()) {
                agent.inbox[inbox_idx].url = Some(first_url);
            }
            agent.inbox[inbox_idx].status = "resolved".to_string();
            agent.inbox[inbox_idx].resolved_at = Some(now);
            agent.updated_at = now;
            let saved = save_agent_snapshot(app, agent).await?;
            let _ = app.emit("scheduler-shorts-updated", &proj_id);
            let _ = app.emit("agent-store-updated", agent_id);
            return Ok(saved);
        }
    }

    // Handle Card News SNS publish approval if deck_id is present without post_id
    if agent.inbox[inbox_idx].post_id.is_none() {
        if let Some(deck_id) = agent.inbox[inbox_idx].deck_id.clone() {
            let platforms = if agent.config.cardnews_publish_platforms.is_empty() {
                vec!["instagram".to_string()]
            } else {
                agent.config.cardnews_publish_platforms.clone()
            };
            let app_state = app.state::<AppState>();
            let resp = crate::publish_cardnews_sns_internal(
                app,
                &app_state,
                &deck_id,
                &platforms,
                clean_opt(Some(&agent.business_id)).as_deref(),
                agent.config.cardnews_sns_profile_id.as_deref(),
                None,
                agent.config.facebook_page_url.as_deref(),
                None,
            )
            .await?;
            if resp.success_count == 0 {
                let errs: Vec<String> = resp
                    .outcomes
                    .iter()
                    .map(|o| format!("{}: {}", o.display_name, o.message))
                    .collect();
                return Err(format!("카드뉴스 SNS 업로드 실패: {}", errs.join(" | ")));
            }
            let now = now_epoch_ms();
            if let Some(first_url) = resp.outcomes.iter().find_map(|o| o.url.clone()) {
                agent.inbox[inbox_idx].url = Some(first_url);
            }
            agent.inbox[inbox_idx].status = "resolved".to_string();
            agent.inbox[inbox_idx].resolved_at = Some(now);
            agent.updated_at = now;
            let saved = save_agent_snapshot(app, agent).await?;
            let _ = app.emit("scheduler-cardnews-updated", &deck_id);
            let _ = app.emit("agent-store-updated", agent_id);
            return Ok(saved);
        }
    }

    let post_id = agent.inbox[inbox_idx]
        .post_id
        .clone()
        .ok_or_else(|| "승인할 블로그 글 또는 카드뉴스 ID가 없습니다.".to_string())?;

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
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;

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

fn tool_msg(tool: &str, status: &str, title: impl Into<String>, detail: impl Into<String>) -> AgentToolResult {
    AgentToolResult {
        tool: tool.to_string(),
        status: status.to_string(),
        title: title.into(),
        detail: detail.into(),
        ..Default::default()
    }
}

fn is_inspection_only_tool(tc: &AgentToolCall) -> bool {
    let act = tc
        .args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match tc.tool.as_str() {
        "browse_url" => true,
        "manage_posts" | "manage_cardnews" | "manage_scheduler" | "manage_businesses"
        | "manage_presets" | "manage_trends" => matches!(act.as_str(), "list" | "get"),
        "manage_quality" => matches!(act.as_str(), "list_audits" | "list_directives"),
        "manage_app_settings" => matches!(act.as_str(), "get_status" | "check_login"),
        _ => false,
    }
}

fn apply_chat_reply_mutations(
    agent: &mut ContentAgent,
    parsed: &AgentChatReply,
    actions_summary: &mut Vec<String>,
) -> Option<QualityDirective> {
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
    parsed.add_directive.as_ref().map(|dir| {
        let now_base = now_epoch_ms();
        let ch = parsed
            .directive_channel
            .as_deref()
            .unwrap_or("blog")
            .to_string();
        actions_summary.push(format!("개선 지침({}) 추가: {}", ch, dir.rule_text));
        QualityDirective {
            id: format!("qdir_chat_{}", now_base),
            business_id: clean_opt(Some(&agent.business_id)),
            channel: ch,
            category: dir.category.clone(),
            rule_text: dir.rule_text.clone(),
            reason: dir.reason.clone(),
            source_audit_id: None,
            active: true,
            created_at: now_base,
            updated_at: now_base,
        }
    })
}

async fn tool_generate_images(
    app: &tauri::AppHandle,
    _agy_path: &str,
    args_obj: &Value,
    fallback_prompt: &str,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let mut prompts: Vec<String> = args_obj
        .get("prompts")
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
    if prompts.is_empty() {
        if let Some(single) = args_obj
            .get("prompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            prompts.push(single.to_string());
        } else if !fallback_prompt.trim().is_empty() {
            prompts.push(fallback_prompt.trim().to_string());
        }
    }
    if prompts.is_empty() {
        return Ok(tool_msg(
            "generate_images",
            "warn",
            "이미지 프롬프트 없음",
            "생성할 이미지 설명(prompt)을 지정해 주세요.",
        ));
    }

    let aspect = args_obj
        .get("aspect_ratio")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("1:1");
    let (w, h) = image_gen::resolve_aspect_dimensions(Some(aspect), None, None, 1024, 1024);

    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("이미지 설정 로드 실패: {}", e))?
    .unwrap_or_default();

    let provider = args_obj
        .get("provider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| *s == "deapi" || *s == "kie")
        .map(str::to_string)
        .or_else(|| settings.provider.clone())
        .unwrap_or_else(|| "deapi".to_string());

    let has_key = if provider == "kie" {
        !settings.kie_api_key.trim().is_empty()
    } else {
        !settings.deapi_api_key.trim().is_empty()
    };
    if !has_key {
        return Ok(tool_msg(
            "generate_images",
            "warn",
            "이미지 API 키 미설정",
            format!("설정 화면에서 {} API 키를 먼저 입력해 주세요.", provider),
        ));
    }

    let model = if provider == "kie" {
        settings.kie_model.clone()
    } else {
        settings.deapi_model.clone()
    };

    let inputs: Vec<image_gen::ImagePromptInput> = prompts
        .iter()
        .enumerate()
        .map(|(i, pr)| image_gen::ImagePromptInput {
            index: i,
            prompt: pr.clone(),
            caption: String::new(),
            ref_image_path: None,
            extra_ref_paths: Vec::new(),
            aspect_ratio: Some(aspect.to_string()),
            width: Some(w),
            height: Some(h),
        })
        .collect();

    let attach_pid = args_obj
        .get("attach_to_post_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match Box::pin(image_gen::generate_images_batch(
        &provider,
        model.as_deref(),
        &inputs,
        &settings,
        &|_| {},
    ))
    .await
    {
        Ok(items) => {
            let paths: Vec<String> = items.into_iter().map(|it| it.path).collect();
            let mut attached_id: Option<String> = None;
            if let Some(ref pid) = attach_pid {
                let p_clone = pid.clone();
                let paths_copy = paths.clone();
                if let Ok(Ok(Some(saved))) = tokio::task::spawn_blocking(move || {
                    let posts = load_posts_from(&env_check::posts_file_path())?;
                    let Some(mut post) = posts.into_iter().find(|p| p.id == p_clone) else {
                        return Ok::<_, String>(None);
                    };
                    for img in paths_copy {
                        if !post.images.contains(&img) {
                            post.images.push(img);
                        }
                    }
                    post.updated_at = now_epoch_ms();
                    let up = upsert_post_in(&env_check::posts_file_path(), post)?;
                    Ok(Some(up))
                })
                .await
                {
                    let _ = app.emit("scheduler-posts-updated", &saved.id);
                    attached_id = Some(saved.id);
                }
            }
            actions_summary.push(format!("AI 이미지 {}장 생성 ({})", paths.len(), provider));
            Ok(AgentToolResult {
                tool: "generate_images".to_string(),
                status: "ok".to_string(),
                title: format!("이미지 {}장 생성 완료", paths.len()),
                detail: if attached_id.is_some() {
                    format!("{} ({}) · 블로그 글에 자동 첨부됨", provider, aspect)
                } else {
                    format!("{} ({} · {}x{})", provider, aspect, w, h)
                },
                post_id: attached_id,
                image_paths: paths,
                ..Default::default()
            })
        }
        Err(err) => Ok(tool_msg("generate_images", "error", "이미지 생성 실패", err)),
    }
}

async fn tool_manage_posts(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let post_id = args_obj
        .get("post_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match action.as_str() {
        "list" => {
            let limit = args_obj.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;
            let bid = agent.business_id.clone();
            let posts = tokio::task::spawn_blocking(move || load_posts_from(&env_check::posts_file_path()))
                .await
                .map_err(|e| format!("글 목록 로드 실패: {}", e))??;
            let mut filtered: Vec<&SavedPost> = if bid.is_empty() {
                posts.iter().collect()
            } else {
                posts
                    .iter()
                    .filter(|p| p.business_id.as_deref() == Some(bid.as_str()))
                    .collect()
            };
            if filtered.is_empty() {
                filtered = posts.iter().collect();
            }
            let lines: Vec<String> = filtered
                .iter()
                .take(limit.clamp(1, 20))
                .map(|p| {
                    format!(
                        "id={} | \"{}\" (확정={}, 업로드={}건, 이미지={}장)",
                        p.id,
                        p.title.trim(),
                        p.confirmed,
                        p.uploads.len(),
                        p.images.len()
                    )
                })
                .collect();
            Ok(AgentToolResult {
                tool: "manage_posts".to_string(),
                status: "ok".to_string(),
                title: format!("블로그 글 {}건 조회", lines.len()),
                detail: if lines.is_empty() {
                    "저장된 블로그 글이 없습니다.".to_string()
                } else {
                    lines.join("\n")
                },
                post_id: filtered.first().map(|p| p.id.clone()),
                ..Default::default()
            })
        }
        "get" => {
            let pid = post_id.clone();
            let bid = agent.business_id.clone();
            let post_opt = tokio::task::spawn_blocking(move || {
                let posts = load_posts_from(&env_check::posts_file_path())?;
                Ok::<_, String>(if let Some(id) = pid {
                    posts.into_iter().find(|p| p.id == id)
                } else if !bid.is_empty() {
                    posts.into_iter().find(|p| p.business_id.as_deref() == Some(bid.as_str()))
                } else {
                    posts.into_iter().next()
                })
            })
            .await
            .map_err(|e| format!("글 조회 실패: {}", e))??;
            let Some(p) = post_opt else {
                return Ok(tool_msg("manage_posts", "warn", "글을 찾지 못함", "해당 post_id의 글이 없습니다."));
            };
            let excerpt = strip_html_to_excerpt(&p.html, 1200);
            Ok(AgentToolResult {
                tool: "manage_posts".to_string(),
                status: "ok".to_string(),
                title: p.title,
                detail: format!(
                    "태그: [{}] · 확정: {} · 업로드: {}건\n{}",
                    p.tags.join(", "),
                    p.confirmed,
                    p.uploads.len(),
                    excerpt
                ),
                post_id: Some(p.id),
                ..Default::default()
            })
        }
        "update" => {
            let Some(pid) = post_id else {
                return Ok(tool_msg("manage_posts", "warn", "post_id 필요", "수정할 글의 post_id가 필요합니다."));
            };
            let title_new = args_obj.get("title").and_then(Value::as_str).map(|s| s.trim().to_string());
            let html_new = args_obj.get("html").and_then(Value::as_str).map(str::to_string);
            let tags_new: Option<Vec<String>> = args_obj.get("tags").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            });
            let conf_new = args_obj.get("confirmed").and_then(Value::as_bool);
            let saved = tokio::task::spawn_blocking(move || {
                let posts = load_posts_from(&env_check::posts_file_path())?;
                let mut post = posts
                    .into_iter()
                    .find(|p| p.id == pid)
                    .ok_or_else(|| format!("글을 찾지 못했습니다: {}", pid))?;
                if let Some(t) = title_new.filter(|s| !s.is_empty()) {
                    post.title = t;
                }
                if let Some(h) = html_new.filter(|s| !s.trim().is_empty()) {
                    post.html = h;
                }
                if let Some(tags) = tags_new {
                    post.tags = tags;
                }
                if let Some(c) = conf_new {
                    post.confirmed = c;
                }
                post.updated_at = now_epoch_ms();
                upsert_post_in(&env_check::posts_file_path(), post)
            })
            .await
            .map_err(|e| format!("글 수정 작업 실패: {}", e))?;
            match saved {
                Ok(p) => {
                    let _ = app.emit("scheduler-posts-updated", &p.id);
                    actions_summary.push(format!("블로그 글 수정: {}", p.title));
                    Ok(AgentToolResult {
                        tool: "manage_posts".to_string(),
                        status: "ok".to_string(),
                        title: format!("글 수정 완료: {}", p.title),
                        detail: format!("id={} · 확정={}", p.id, p.confirmed),
                        post_id: Some(p.id),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_posts", "error", "글 수정 실패", err)),
            }
        }
        "confirm" => {
            let Some(pid) = post_id else {
                return Ok(tool_msg("manage_posts", "warn", "post_id 필요", "확정 상태를 변경할 post_id가 필요합니다."));
            };
            let confirmed = args_obj.get("confirmed").and_then(Value::as_bool).unwrap_or(true);
            let res = tokio::task::spawn_blocking(move || {
                set_post_confirmed_in(&env_check::posts_file_path(), &pid, confirmed)
            })
            .await
            .map_err(|e| format!("확정 변경 실패: {}", e))?;
            match res {
                Ok(p) => {
                    let _ = app.emit("scheduler-posts-updated", &p.id);
                    actions_summary.push(format!("글 확정 변경({}): {}", confirmed, p.title));
                    Ok(AgentToolResult {
                        tool: "manage_posts".to_string(),
                        status: "ok".to_string(),
                        title: format!("{} {}", p.title, if confirmed { "확정 완료" } else { "확정 해제" }),
                        detail: format!("id={}", p.id),
                        post_id: Some(p.id),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_posts", "error", "확정 상태 변경 실패", err)),
            }
        }
        "delete" => {
            let Some(pid) = post_id else {
                return Ok(tool_msg("manage_posts", "warn", "post_id 필요", "삭제할 글의 post_id가 필요합니다."));
            };
            let pid_copy = pid.clone();
            let res = tokio::task::spawn_blocking(move || {
                delete_post_in(&env_check::posts_file_path(), &pid_copy)
            })
            .await
            .map_err(|e| format!("글 삭제 작업 실패: {}", e))?;
            match res {
                Ok(rem) => {
                    let _ = app.emit("scheduler-posts-updated", &pid);
                    actions_summary.push(format!("블로그 글 삭제: {}", pid));
                    Ok(tool_msg(
                        "manage_posts",
                        "ok",
                        "블로그 글 삭제 완료",
                        format!("삭제 id={} · 남은 글 {}건", pid, rem.len()),
                    ))
                }
                Err(err) => Ok(tool_msg("manage_posts", "error", "글 삭제 실패", err)),
            }
        }
        _ => Ok(tool_msg(
            "manage_posts",
            "warn",
            "지원하지 않는 action",
            "action은 list, get, update, confirm, delete 중 하나여야 합니다.",
        )),
    }
}

async fn tool_manage_cardnews(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    agy_path: &str,
    model: Option<&str>,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let deck_id = args_obj
        .get("deck_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let find_deck = |did: Option<String>, bid: String| -> Result<Option<CardNewsDeck>, String> {
        let decks = load_decks_from(&env_check::cardnews_decks_file_path())?;
        Ok(if let Some(id) = did {
            decks.into_iter().find(|d| d.id == id)
        } else if !bid.is_empty() {
            decks.into_iter().find(|d| d.business_id.as_deref() == Some(bid.as_str()))
        } else {
            decks.into_iter().next()
        })
    };

    match action.as_str() {
        "list" => {
            let decks = tokio::task::spawn_blocking(|| load_decks_from(&env_check::cardnews_decks_file_path()))
                .await
                .map_err(|e| format!("카드뉴스 조회 실패: {}", e))??;
            let lines: Vec<String> = decks
                .iter()
                .take(10)
                .map(|d| {
                    let imgs = d.slides.iter().filter(|s| s.image_path.is_some()).count();
                    format!("id={} | \"{}\" ({}/{}장 이미지)", d.id, d.title.trim(), imgs, d.slides.len())
                })
                .collect();
            Ok(AgentToolResult {
                tool: "manage_cardnews".to_string(),
                status: "ok".to_string(),
                title: format!("카드뉴스 {}건 조회", lines.len()),
                detail: if lines.is_empty() { "저장된 카드뉴스가 없습니다.".to_string() } else { lines.join("\n") },
                deck_id: decks.first().map(|d| d.id.clone()),
                ..Default::default()
            })
        }
        "get" => {
            let bid = agent.business_id.clone();
            let d_opt = tokio::task::spawn_blocking(move || find_deck(deck_id, bid))
                .await
                .map_err(|e| format!("카드뉴스 상세 조회 실패: {}", e))??;
            let Some(d) = d_opt else {
                return Ok(tool_msg("manage_cardnews", "warn", "카드뉴스 없음", "요청한 deck_id를 찾지 못했습니다."));
            };
            let slides_desc: Vec<String> = d
                .slides
                .iter()
                .map(|s| format!("#{}: {} | {}", s.index + 1, s.headline.trim(), s.body_text.trim()))
                .collect();
            let img_paths: Vec<String> = d
                .slides
                .iter()
                .filter_map(|s| s.image_path.clone())
                .filter(|p| Path::new(p).is_file())
                .take(4)
                .collect();
            Ok(AgentToolResult {
                tool: "manage_cardnews".to_string(),
                status: "ok".to_string(),
                title: d.title,
                detail: format!("캡션: {}\n{}", d.caption.trim(), slides_desc.join("\n")),
                deck_id: Some(d.id),
                image_paths: img_paths,
                ..Default::default()
            })
        }
        "delete" => {
            let Some(did) = deck_id else {
                return Ok(tool_msg("manage_cardnews", "warn", "deck_id 필요", "삭제할 카드뉴스의 deck_id가 필요합니다."));
            };
            let did_copy = did.clone();
            let rem = tokio::task::spawn_blocking(move || {
                delete_deck_in(
                    &env_check::cardnews_decks_file_path(),
                    &env_check::cardnews_images_dir(),
                    &did_copy,
                )
            })
            .await
            .map_err(|e| format!("카드뉴스 삭제 실패: {}", e))??;
            let _ = app.emit("scheduler-cardnews-updated", &did);
            actions_summary.push(format!("카드뉴스 삭제: {}", did));
            Ok(tool_msg(
                "manage_cardnews",
                "ok",
                "카드뉴스 삭제 완료",
                format!("삭제 id={} · 남은 덱 {}건", did, rem.len()),
            ))
        }
        "review_consistency" => {
            let bid = agent.business_id.clone();
            let d_opt = tokio::task::spawn_blocking(move || find_deck(deck_id, bid))
                .await
                .map_err(|e| format!("카드뉴스 로드 실패: {}", e))??;
            let Some(mut deck) = d_opt else {
                return Ok(tool_msg("manage_cardnews", "warn", "카드뉴스 없음", "검수할 deck_id를 찾지 못했습니다."));
            };
            match Box::pin(review_cardnews_consistency(
                agy_path,
                &deck,
                model,
                &env_check::cardnews_images_dir(),
                &[],
            ))
            .await
            {
                Ok(rep) => {
                    let score = rep.overall_score;
                    let sum = rep.summary.clone();
                    deck.consistency = Some(rep);
                    let d2 = deck.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        upsert_deck_in(&env_check::cardnews_decks_file_path(), d2)
                    })
                    .await;
                    let _ = app.emit("scheduler-cardnews-updated", &deck.id);
                    actions_summary.push(format!("카드뉴스 일관성 검수 ({}점): {}", score, deck.title));
                    Ok(AgentToolResult {
                        tool: "manage_cardnews".to_string(),
                        status: "ok".to_string(),
                        title: format!("일관성 검수 {}점: {}", score, deck.title),
                        detail: sum,
                        deck_id: Some(deck.id),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_cardnews", "error", "일관성 검수 실패", err)),
            }
        }
        "regenerate_slides" => {
            let bid = agent.business_id.clone();
            let (d_opt, cfg_res, img_settings, biz_refs) = tokio::task::spawn_blocking(move || {
                let d = find_deck(deck_id, bid.clone())?;
                let cfg = load_cardnews_config_from(&env_check::cardnews_config_file_path())?;
                let img = image_gen::load_image_settings_from(&env_check::image_settings_file_path())
                    .unwrap_or_default();
                let biz_refs = if bid.is_empty() {
                    Vec::new()
                } else {
                    load_businesses_from(&env_check::businesses_file_path())
                        .unwrap_or_default()
                        .into_iter()
                        .find(|b| b.id == bid)
                        .map(|b| b.images.into_iter().map(|i| i.path).collect())
                        .unwrap_or_default()
                };
                Ok::<_, String>((d, cfg, img, biz_refs))
            })
            .await
            .map_err(|e| format!("카드뉴스 준비 실패: {}", e))??;

            let Some(mut deck) = d_opt else {
                return Ok(tool_msg("manage_cardnews", "warn", "카드뉴스 없음", "재생성할 deck_id를 찾지 못했습니다."));
            };
            let spec = cfg_res
                .specs
                .iter()
                .find(|s| s.id == deck.spec_id)
                .cloned()
                .or_else(|| cfg_res.specs.into_iter().next())
                .ok_or_else(|| "카드뉴스 규격 정보를 찾지 못했습니다.".to_string())?;
            let mode_prompt = cfg_res
                .modes
                .iter()
                .find(|m| m.id == deck.mode_id)
                .map(|m| m.style_prompt.clone())
                .unwrap_or_default();
            let provider = img_settings
                .provider
                .clone()
                .unwrap_or_else(|| "deapi".to_string());
            let img_model = if provider == "kie" {
                img_settings.kie_model.clone()
            } else {
                img_settings.deapi_model.clone()
            };
            let target_indices: Vec<usize> = args_obj
                .get("slide_indices")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_u64).map(|n| n as usize).collect())
                .unwrap_or_default();
            let mut fix_hints = std::collections::HashMap::new();
            if let Some(obj) = args_obj.get("fix_hints").and_then(Value::as_object) {
                for (k, v) in obj {
                    if let (Ok(idx), Some(hint)) = (k.parse::<usize>(), v.as_str()) {
                        if !hint.trim().is_empty() {
                            fix_hints.insert(idx, hint.trim().to_string());
                        }
                    }
                }
            }
            let req = GenerateCardSlidesRequest {
                deck_id: deck.id.clone(),
                provider,
                model: img_model,
                spec,
                mode_id: deck.mode_id.clone(),
                mode_style_prompt: mode_prompt,
                overlay_theme: deck.overlay_theme.clone(),
                text_mode: deck.text_mode.clone(),
                ref_strategy: deck.ref_strategy.clone(),
                style_bible: deck.style_bible.clone(),
                slides: deck.slides.clone(),
                biz_ref_paths: biz_refs,
                deck_ref_paths: deck.ref_images.iter().map(|r| r.path.clone()).collect(),
                target_indices,
                fix_hints,
                edit_from_current: true,
            };
            match Box::pin(generate_cardnews_slides(
                &req,
                &img_settings,
                &env_check::cardnews_images_dir(),
                &|_| {},
            ))
            .await
            {
                Ok(gen_items) => {
                    let mut updated_paths = Vec::new();
                    for item in &gen_items {
                        if let Some(sl) = deck.slides.iter_mut().find(|s| s.index == item.index) {
                            sl.image_path = Some(item.image_path.clone());
                            sl.provider = Some(item.provider.clone());
                            sl.model = Some(item.model.clone());
                            sl.generation_mode = Some(item.generation_mode.clone());
                        }
                        updated_paths.push(item.image_path.clone());
                    }
                    let d2 = deck.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        upsert_deck_in(&env_check::cardnews_decks_file_path(), d2)
                    })
                    .await;
                    let _ = app.emit("scheduler-cardnews-updated", &deck.id);
                    actions_summary.push(format!("카드뉴스 슬라이드 {}장 재생성", updated_paths.len()));
                    Ok(AgentToolResult {
                        tool: "manage_cardnews".to_string(),
                        status: "ok".to_string(),
                        title: format!("슬라이드 {}장 재생성 완료", updated_paths.len()),
                        detail: deck.title,
                        deck_id: Some(deck.id),
                        image_paths: updated_paths.into_iter().take(4).collect(),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_cardnews", "error", "슬라이드 재생성 실패", err)),
            }
        }
        "export" => {
            let bid = agent.business_id.clone();
            let d_opt = tokio::task::spawn_blocking(move || find_deck(deck_id, bid))
                .await
                .map_err(|e| format!("카드뉴스 로드 실패: {}", e))??;
            let Some(deck) = d_opt else {
                return Ok(tool_msg("manage_cardnews", "warn", "카드뉴스 없음", "내보낼 deck_id를 찾지 못했습니다."));
            };
            let files: Vec<ExportFilePayload> = deck
                .slides
                .iter()
                .filter_map(|s| {
                    let path = s.image_path.as_deref()?.trim().to_string();
                    if path.is_empty() || !Path::new(&path).is_file() {
                        return None;
                    }
                    Some(ExportFilePayload {
                        filename: format!("slide_{:02}.png", s.index + 1),
                        data_url: None,
                        source_path: Some(path),
                    })
                })
                .collect();
            let home_downloads = std::env::var("HOME")
                .map(|h| std::path::PathBuf::from(h).join("Downloads").join(&deck.id))
                .unwrap_or_else(|_| std::env::temp_dir().join(&deck.id));
            let dest_dir = args_obj
                .get("export_dir")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from)
                .unwrap_or(home_downloads);
            let cap = deck.caption.clone();
            let did = deck.id.clone();
            let res = tokio::task::spawn_blocking(move || {
                export_cardnews_files_to(&dest_dir, &files, Some(&cap))
            })
            .await
            .map_err(|e| format!("카드뉴스 내보내기 실패: {}", e))?;
            match res {
                Ok(exp) => {
                    actions_summary.push(format!("카드뉴스 {}개 파일 내보내기", exp.file_count));
                    Ok(AgentToolResult {
                        tool: "manage_cardnews".to_string(),
                        status: "ok".to_string(),
                        title: format!("{}개 파일 내보내기 완료", exp.file_count),
                        detail: exp.export_dir,
                        deck_id: Some(did),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_cardnews", "error", "내보내기 실패", err)),
            }
        }
        "confirm" => {
            let bid = agent.business_id.clone();
            let confirmed = args_obj
                .get("confirmed")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let d_opt = tokio::task::spawn_blocking(move || find_deck(deck_id, bid))
                .await
                .map_err(|e| format!("카드뉴스 로드 실패: {}", e))??;
            let Some(deck) = d_opt else {
                return Ok(tool_msg("manage_cardnews", "warn", "카드뉴스 없음", "대상 deck_id를 찾지 못했습니다."));
            };
            let did = deck.id.clone();
            let updated = tokio::task::spawn_blocking(move || {
                crate::cardnews::set_deck_confirmed_in(
                    &env_check::cardnews_decks_file_path(),
                    &did,
                    confirmed,
                )
            })
            .await
            .map_err(|e| format!("카드뉴스 승인 변경 실패: {}", e))??;
            let _ = app.emit("scheduler-cardnews-updated", &updated.id);
            actions_summary.push(format!(
                "카드뉴스 {} {}",
                updated.title,
                if confirmed { "발행 승인" } else { "승인 해제" }
            ));
            Ok(AgentToolResult {
                tool: "manage_cardnews".to_string(),
                status: "ok".to_string(),
                title: if confirmed { "카드뉴스 발행 승인 완료" } else { "카드뉴스 승인 해제" }.to_string(),
                detail: updated.title,
                deck_id: Some(updated.id),
                ..Default::default()
            })
        }
        _ => Ok(tool_msg(
            "manage_cardnews",
            "warn",
            "지원하지 않는 action",
            "action은 list, get, confirm, delete, review_consistency, regenerate_slides, export 중 하나여야 합니다.",
        )),
    }
}

fn parse_schedule_action(raw: &str) -> ScheduleActionKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "generate_cardnews" => ScheduleActionKind::GenerateCardnews,
        "generate_and_upload_blog" => ScheduleActionKind::GenerateAndUploadBlog,
        "upload_confirmed_blog" => ScheduleActionKind::UploadConfirmedBlog,
        "generate_shorts" | "shorts" => ScheduleActionKind::GenerateShorts,
        "generate_and_upload_shorts" | "shorts_upload" => {
            ScheduleActionKind::GenerateAndUploadShorts
        }
        "upload_confirmed_shorts" => ScheduleActionKind::UploadConfirmedShorts,
        "generate_and_upload_cardnews" | "cardnews_sns" => {
            ScheduleActionKind::GenerateAndUploadCardnews
        }
        "upload_confirmed_cardnews" => ScheduleActionKind::UploadConfirmedCardnews,
        "analyze_trend" => ScheduleActionKind::AnalyzeTrend,
        "run_content_agent" => ScheduleActionKind::RunContentAgent,
        _ => ScheduleActionKind::GenerateBlog,
    }
}

async fn tool_manage_scheduler(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let job_id = args_obj
        .get("job_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let state = app.state::<AppState>();
    if action == "run_now" {
        let Some(jid) = job_id else {
            return Ok(tool_msg("manage_scheduler", "warn", "job_id 필요", "즉시 실행할 job_id를 지정해 주세요."));
        };
        if let Ok(guard) = state.scheduler_exec_lock.try_lock() {
            drop(guard);
        } else {
            return Ok(tool_msg("manage_scheduler", "warn", "스케줄러 실행 대기", "다른 자동 작업이 실행 중입니다."));
        }
        match Box::pin(scheduler::run_job_and_record(app, &jid, true)).await {
            Ok(log) => {
                actions_summary.push(format!("스케줄 작업 즉시 실행: {}", log.job_name));
                return Ok(AgentToolResult {
                    tool: "manage_scheduler".to_string(),
                    status: if log.status == "error" { "error" } else { "ok" }.to_string(),
                    title: format!("스케줄 실행 완료: {}", log.job_name),
                    detail: log.message,
                    post_id: log.post_id,
                    deck_id: log.deck_id,
                    url: log.post_url,
                    job_id: Some(log.job_id),
                    ..Default::default()
                });
            }
            Err(err) => {
                return Ok(tool_msg("manage_scheduler", "error", "스케줄 실행 실패", err));
            }
        }
    }

    let _guard = state.scheduler_store_lock.lock().await;
    let out = tokio::task::spawn_blocking({
        let action = action.clone();
        let job_id = job_id.clone();
        let bid = clean_opt(Some(&agent.business_id));
        let args_c = args_obj.clone();
        move || {
            let path = env_check::scheduler_file_path();
            let mut store = scheduler::load_scheduler_store_from(&path)?;
            let now_ms = scheduler::now_epoch_ms();
            let now_dt = Local::now();
            let mut rng = rand::thread_rng();

            match action.as_str() {
                "list" => {
                    let lines: Vec<String> = store
                        .jobs
                        .iter()
                        .take(12)
                        .map(|j| {
                            format!(
                                "job_id={} | \"{}\" | 활성={} | 시각={}",
                                j.id, j.name, j.enabled, j.timing.fixed_time
                            )
                        })
                        .collect();
                    Ok::<_, String>((
                        false,
                        AgentToolResult {
                            tool: "manage_scheduler".to_string(),
                            status: "ok".to_string(),
                            title: format!(
                                "스케줄러 {} (작업 {}개)",
                                if store.enabled { "활성" } else { "일시중지" },
                                store.jobs.len()
                            ),
                            detail: if lines.is_empty() {
                                "등록된 스케줄 작업이 없습니다.".to_string()
                            } else {
                                lines.join("\n")
                            },
                            job_id: store.jobs.first().map(|j| j.id.clone()),
                            ..Default::default()
                        },
                    ))
                }
                "toggle_global" => {
                    store.enabled = args_c.get("enabled").and_then(Value::as_bool).unwrap_or(!store.enabled);
                    if store.enabled {
                        for j in &mut store.jobs {
                            if j.enabled && j.next_run_at.is_none() {
                                j.next_run_at = scheduler::compute_next_run_at(&j.timing, now_dt, j.last_run_at, &mut rng);
                            }
                        }
                    }
                    scheduler::save_scheduler_store_to(&path, &store)?;
                    Ok((
                        true,
                        tool_msg(
                            "manage_scheduler",
                            "ok",
                            if store.enabled { "전역 스케줄러 켜짐" } else { "전역 스케줄러 꺼짐" },
                            format!("총 작업 {}개", store.jobs.len()),
                        ),
                    ))
                }
                "create" | "update" => {
                    let target_id = job_id.unwrap_or_else(|| format!("job_ai_{}", now_ms));
                    let mut job = store
                        .jobs
                        .iter()
                        .find(|j| j.id == target_id)
                        .cloned()
                        .unwrap_or_else(|| ScheduleJob {
                            id: target_id.clone(),
                            name: "AI 자동 작업".to_string(),
                            enabled: true,
                            action: ScheduleActionKind::GenerateBlog,
                            business_id: bid.clone(),
                            preset_id: None,
                            topic: String::new(),
                            custom_prompt: String::new(),
                            use_queue: false,
                            queue_loop: false,
                            queue: Vec::new(),
                            blog_config: BlogJobConfig::default(),
                            cardnews_config: CardNewsJobConfig::default(),
                            upload_config: UploadJobConfig::default(),
                            trend_config: Default::default(),
                            shorts_config: Default::default(),
                            sns_upload_config: Default::default(),
                            video_upload_config: Default::default(),
                            timing: scheduler::ScheduleTiming::default(),
                            graph: None,
                            trend_report_id: None,
                            agent_id: None,
                            next_run_at: None,
                            last_run_at: None,
                            last_status: None,
                            last_message: None,
                            created_at: now_ms,
                            updated_at: now_ms,
                        });
                    if let Some(n) = args_c.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                        job.name = n.to_string();
                    }
                    if let Some(ja) = args_c.get("job_action").and_then(Value::as_str) {
                        job.action = parse_schedule_action(ja);
                    }
                    if let Some(tp) = args_c.get("topic").and_then(Value::as_str) {
                        job.topic = tp.trim().to_string();
                    }
                    if let Some(cp) = args_c.get("custom_prompt").and_then(Value::as_str) {
                        job.custom_prompt = cp.trim().to_string();
                    }
                    if let Some(en) = args_c.get("enabled").and_then(Value::as_bool) {
                        job.enabled = en;
                    }
                    if let Some(t) = args_c.get("fixed_time").and_then(Value::as_str).filter(|s| scheduler::parse_hhmm(s).is_some()) {
                        job.timing.fixed_time = t.trim().to_string();
                    }
                    if let Some(days) = args_c.get("interval_days").and_then(Value::as_u64) {
                        job.timing.cadence = scheduler::CadenceKind::IntervalDays;
                        job.timing.interval_days = (days as u32).clamp(1, 30);
                    }
                    if let Some(arr) = args_c.get("weekdays").and_then(Value::as_array) {
                        let wds: Vec<u8> = arr.iter().filter_map(Value::as_u64).map(|n| n as u8).filter(|d| (1..=7).contains(d)).collect();
                        if !wds.is_empty() {
                            job.timing.cadence = scheduler::CadenceKind::Weekdays;
                            job.timing.weekdays = wds;
                        }
                    }
                    if let Some(arr) = args_c.get("sns_platforms").and_then(Value::as_array) {
                        let plats: Vec<String> = arr
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect();
                        let norm = crate::platforms::sns::normalize_sns_platforms_list(&plats);
                        if !norm.is_empty() {
                            job.sns_upload_config.platforms = norm;
                        }
                    }
                    if let Some(fb) = args_c.get("facebook_page_url").and_then(Value::as_str) {
                        job.sns_upload_config.facebook_page_url = clean_opt(Some(fb));
                    }
                    if let Some(sm) = args_c.get("shorts_model").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                        job.shorts_config.model = Some(sm.to_string());
                    }
                    if let Some(res) = args_c.get("shorts_resolution").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                        job.shorts_config.resolution = crate::shorts::normalize_video_resolution(
                            res,
                            job.shorts_config.model.as_deref().unwrap_or(crate::shorts::DEFAULT_SHORTS_MODEL),
                        );
                    }
                    if let Some(dur) = args_c.get("shorts_duration_sec").and_then(Value::as_u64) {
                        job.shorts_config.duration_sec = (dur as u32).clamp(2, 60);
                    }
                    if let Some(sc) = args_c.get("shorts_scene_count").and_then(Value::as_u64) {
                        job.shorts_config.scene_count = (sc as usize).clamp(1, 4);
                    }
                    if let Some(ar) = args_c.get("shorts_aspect_ratio").and_then(Value::as_str) {
                        job.shorts_config.aspect_ratio = crate::shorts::normalize_video_aspect_ratio(ar);
                    }
                    if let Some(v_targets) = args_c.get("video_targets").and_then(|v| {
                        serde_json::from_value::<Vec<crate::platforms::sns::SnsUploadTarget>>(v.clone()).ok()
                    }) {
                        let norm = crate::platforms::video_sns::normalize_video_targets(&v_targets);
                        if !norm.is_empty() {
                            job.video_upload_config.targets = norm;
                        }
                    }
                    if let Some(s_targets) = args_c.get("sns_targets").and_then(|v| {
                        serde_json::from_value::<Vec<crate::platforms::sns::SnsUploadTarget>>(v.clone()).ok()
                    }) {
                        if !s_targets.is_empty() {
                            job.sns_upload_config.targets = s_targets;
                        }
                    }
                    let mut norm = scheduler::normalize_job(job, now_ms);
                    norm.next_run_at = if norm.enabled {
                        scheduler::compute_next_run_at(&norm.timing, now_dt, norm.last_run_at, &mut rng)
                    } else {
                        None
                    };
                    let next_at = norm.next_run_at;
                    let jname = norm.name.clone();
                    let jid = norm.id.clone();
                    let saved_topic = norm.topic.clone();
                    if let Some(ex) = store.jobs.iter_mut().find(|j| j.id == jid) {
                        *ex = norm;
                    } else {
                        store.jobs.push(norm);
                    }
                    scheduler::save_scheduler_store_to(&path, &store)?;
                    Ok((
                        true,
                        AgentToolResult {
                            tool: "manage_scheduler".to_string(),
                            status: "ok".to_string(),
                            title: format!("스케줄 저장: {}", jname),
                            detail: format!("id={} · 주제: {}", jid, saved_topic),
                            job_id: Some(jid),
                            next_run_at: next_at,
                            ..Default::default()
                        },
                    ))
                }
                "toggle" => {
                    let Some(jid) = job_id else {
                        return Ok((false, tool_msg("manage_scheduler", "warn", "job_id 필요", "토글할 job_id가 필요합니다.")));
                    };
                    let Some(job) = store.jobs.iter_mut().find(|j| j.id == jid) else {
                        return Ok((false, tool_msg("manage_scheduler", "warn", "작업 없음", "해당 job_id를 찾지 못했습니다.")));
                    };
                    job.enabled = args_c.get("enabled").and_then(Value::as_bool).unwrap_or(!job.enabled);
                    job.next_run_at = if job.enabled {
                        scheduler::compute_next_run_at(&job.timing, now_dt, job.last_run_at, &mut rng)
                    } else {
                        None
                    };
                    job.updated_at = now_ms;
                    let next_at = job.next_run_at;
                    let en = job.enabled;
                    let jname = job.name.clone();
                    scheduler::save_scheduler_store_to(&path, &store)?;
                    Ok((
                        true,
                        AgentToolResult {
                            tool: "manage_scheduler".to_string(),
                            status: "ok".to_string(),
                            title: format!("{} {}", jname, if en { "활성화" } else { "일시중지" }),
                            detail: format!("job_id={}", jid),
                            job_id: Some(jid),
                            next_run_at: next_at,
                            ..Default::default()
                        },
                    ))
                }
                "delete" => {
                    let Some(jid) = job_id else {
                        return Ok((false, tool_msg("manage_scheduler", "warn", "job_id 필요", "삭제할 job_id가 필요합니다.")));
                    };
                    let before = store.jobs.len();
                    store.jobs.retain(|j| j.id != jid);
                    if store.jobs.len() == before {
                        return Ok((false, tool_msg("manage_scheduler", "warn", "작업 없음", "해당 job_id를 찾지 못했습니다.")));
                    }
                    scheduler::save_scheduler_store_to(&path, &store)?;
                    Ok((
                        true,
                        tool_msg("manage_scheduler", "ok", "스케줄 작업 삭제 완료", format!("삭제 job_id={}", jid)),
                    ))
                }
                _ => Ok((
                    false,
                    tool_msg("manage_scheduler", "warn", "지원하지 않는 action", "list, create, update, toggle, delete, run_now, toggle_global 중 선택하세요."),
                )),
            }
        }
    })
    .await
    .map_err(|e| format!("스케줄러 제어 실패: {}", e))??;

    if out.0 {
        state.scheduler_notify.notify_one();
        let _ = app.emit("scheduler-state-changed", "");
        actions_summary.push(out.1.title.clone());
    }
    Ok(out.1)
}

async fn tool_manage_businesses(
    app: &tauri::AppHandle,
    agent: &mut ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let biz_id = args_obj
        .get("business_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match action.as_str() {
        "list" => {
            let list = tokio::task::spawn_blocking(|| {
                load_businesses_from(&env_check::businesses_file_path())
            })
            .await
            .map_err(|e| format!("업체 목록 로드 실패: {}", e))??;
            let lines: Vec<String> = list
                .iter()
                .map(|b| format!("id={} | \"{}\" ({}, 사진 {}장)", b.id, b.name, b.category, b.images.len()))
                .collect();
            Ok(tool_msg(
                "manage_businesses",
                "ok",
                format!("등록 업체 {}건 조회", lines.len()),
                if lines.is_empty() { "등록된 업체가 없습니다.".to_string() } else { lines.join("\n") },
            ))
        }
        "switch" => {
            let target_name = args_obj.get("name").and_then(Value::as_str).map(|s| s.trim().to_ascii_lowercase());
            let list = tokio::task::spawn_blocking(|| {
                load_businesses_from(&env_check::businesses_file_path())
            })
            .await
            .map_err(|e| format!("업체 조회 실패: {}", e))??;
            let found = list.into_iter().find(|b| {
                biz_id.as_deref() == Some(b.id.as_str())
                    || target_name.as_deref().map(|n| b.name.to_ascii_lowercase().contains(n)).unwrap_or(false)
            });
            let Some(b) = found else {
                return Ok(tool_msg("manage_businesses", "warn", "업체 없음", "전환할 업체를 찾지 못했습니다."));
            };
            agent.business_id = b.id.clone();
            if agent.name.contains("에이전트") {
                agent.name = format!("{} 총괄 에이전트", b.name);
            }
            actions_summary.push(format!("연결 업체 전환: {}", b.name));
            Ok(tool_msg(
                "manage_businesses",
                "ok",
                format!("연결 업체 전환: {}", b.name),
                format!("id={} · {}", b.id, b.category),
            ))
        }
        "update" => {
            let tid = biz_id.unwrap_or_else(|| agent.business_id.clone());
            if tid.trim().is_empty() {
                return Ok(tool_msg("manage_businesses", "warn", "business_id 필요", "수정할 업체 ID가 없습니다."));
            }
            let name_u = args_obj.get("name").and_then(Value::as_str).map(|s| s.trim().to_string());
            let cat_u = args_obj.get("category").and_then(Value::as_str).map(|s| s.trim().to_string());
            let desc_u = args_obj.get("description").and_then(Value::as_str).map(|s| s.trim().to_string());
            let saved = tokio::task::spawn_blocking(move || {
                let path = env_check::businesses_file_path();
                let mut cur = load_businesses_from(&path)?
                    .into_iter()
                    .find(|b| b.id == tid)
                    .ok_or_else(|| format!("업체를 찾지 못했습니다: {}", tid))?;
                if let Some(n) = name_u.filter(|s| !s.is_empty()) { cur.name = n; }
                if let Some(c) = cat_u.filter(|s| !s.is_empty()) { cur.category = c; }
                if let Some(d) = desc_u.filter(|s| !s.is_empty()) { cur.description = d; }
                cur.updated_at = now_epoch_ms();
                upsert_business_in(&path, cur)
            })
            .await
            .map_err(|e| format!("업체 수정 실패: {}", e))?;
            match saved {
                Ok(b) => {
                    let _ = app.emit("businesses-updated", &b.id);
                    actions_summary.push(format!("업체 정보 수정: {}", b.name));
                    Ok(tool_msg("manage_businesses", "ok", format!("업체 수정 완료: {}", b.name), b.category))
                }
                Err(err) => Ok(tool_msg("manage_businesses", "error", "업체 수정 실패", err)),
            }
        }
        "delete" => {
            let Some(bid) = biz_id else {
                return Ok(tool_msg("manage_businesses", "warn", "business_id 필요", "삭제할 business_id가 필요합니다."));
            };
            let bid_copy = bid.clone();
            let rem = tokio::task::spawn_blocking(move || {
                delete_business_in(
                    &env_check::businesses_file_path(),
                    &env_check::business_images_dir(),
                    &bid_copy,
                )
            })
            .await
            .map_err(|e| format!("업체 삭제 실패: {}", e))??;
            if agent.business_id == bid {
                agent.business_id.clear();
            }
            let _ = app.emit("businesses-updated", "");
            actions_summary.push(format!("업체 삭제: {}", bid));
            Ok(tool_msg(
                "manage_businesses",
                "ok",
                "업체 삭제 완료",
                format!("삭제 id={} · 남은 업체 {}건", bid, rem.len()),
            ))
        }
        _ => Ok(tool_msg("manage_businesses", "warn", "지원하지 않는 action", "list, switch, update, delete 중 선택하세요.")),
    }
}

async fn tool_manage_presets(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let pid = args_obj
        .get("preset_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let args_c = args_obj.clone();
    let default_bid = clean_opt(Some(&agent.business_id));

    let res = tokio::task::spawn_blocking(move || {
        let path = env_check::presets_file_path();
        let mut list = load_presets_from(&path)?;
        match action.as_str() {
            "list" => {
                let lines: Vec<String> = list
                    .iter()
                    .take(15)
                    .map(|p| {
                        let snip: String = p.text.trim().chars().take(60).collect();
                        format!("id={} | \"{}\" — {}", p.id, p.name, snip)
                    })
                    .collect();
                Ok::<_, String>((
                    false,
                    tool_msg(
                        "manage_presets",
                        "ok",
                        format!("지침 프리셋 {}건 조회", lines.len()),
                        if lines.is_empty() { "저장된 프리셋이 없습니다.".to_string() } else { lines.join("\n") },
                    ),
                ))
            }
            "create" => {
                let name = args_c.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("AI 지침 프리셋").to_string();
                let text = args_c.get("text").and_then(Value::as_str).map(str::trim).unwrap_or("").to_string();
                if text.is_empty() {
                    return Ok((false, tool_msg("manage_presets", "warn", "본문 필요", "프리셋 text 내용을 입력해 주세요.")));
                }
                let bid = args_c.get("business_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).or(default_bid);
                let new_id = format!("preset_ai_{}", now_epoch_ms());
                list.push(InstructionPreset {
                    id: new_id.clone(),
                    name: name.clone(),
                    text,
                    business_id: bid,
                });
                save_presets_to(&path, &list)?;
                Ok((true, tool_msg("manage_presets", "ok", format!("프리셋 생성: {}", name), format!("id={}", new_id))))
            }
            "update" => {
                let Some(id) = pid else {
                    return Ok((false, tool_msg("manage_presets", "warn", "preset_id 필요", "수정할 preset_id가 필요합니다.")));
                };
                let Some(pr) = list.iter_mut().find(|p| p.id == id) else {
                    return Ok((false, tool_msg("manage_presets", "warn", "프리셋 없음", "해당 preset_id를 찾지 못했습니다.")));
                };
                if let Some(n) = args_c.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    pr.name = n.to_string();
                }
                if let Some(t) = args_c.get("text").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    pr.text = t.to_string();
                }
                let pname = pr.name.clone();
                save_presets_to(&path, &list)?;
                Ok((true, tool_msg("manage_presets", "ok", format!("프리셋 수정: {}", pname), format!("id={}", id))))
            }
            "delete" => {
                let Some(id) = pid else {
                    return Ok((false, tool_msg("manage_presets", "warn", "preset_id 필요", "삭제할 preset_id가 필요합니다.")));
                };
                let before = list.len();
                list.retain(|p| p.id != id);
                if list.len() == before {
                    return Ok((false, tool_msg("manage_presets", "warn", "프리셋 없음", "해당 preset_id를 찾지 못했습니다.")));
                }
                save_presets_to(&path, &list)?;
                Ok((true, tool_msg("manage_presets", "ok", "프리셋 삭제 완료", format!("삭제 id={}", id))))
            }
            _ => Ok((false, tool_msg("manage_presets", "warn", "지원하지 않는 action", "list, create, update, delete 중 선택하세요."))),
        }
    })
    .await
    .map_err(|e| format!("프리셋 관리 실패: {}", e))??;

    if res.0 {
        let _ = app.emit("presets-updated", "");
        actions_summary.push(res.1.title.clone());
    }
    Ok(res.1)
}

async fn tool_manage_trends(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let report_id = args_obj
        .get("report_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match action.as_str() {
        "list" => {
            let reps = tokio::task::spawn_blocking(|| {
                trend::load_trend_reports_from(&env_check::trend_reports_file_path())
            })
            .await
            .map_err(|e| format!("트렌드 목록 로드 실패: {}", e))??;
            let lines: Vec<String> = reps
                .iter()
                .take(10)
                .map(|r| format!("id={} | \"{}\" (키워드 {}개 · 추천 {}개)", r.id, r.title.trim(), r.keywords.len(), r.recommendations.len()))
                .collect();
            Ok(AgentToolResult {
                tool: "manage_trends".to_string(),
                status: "ok".to_string(),
                title: format!("트렌드 리포트 {}건 조회", lines.len()),
                detail: if lines.is_empty() { "저장된 트렌드 리포트가 없습니다.".to_string() } else { lines.join("\n") },
                trend_report_id: reps.first().map(|r| r.id.clone()),
                ..Default::default()
            })
        }
        "get" => {
            let reps = tokio::task::spawn_blocking(|| {
                trend::load_trend_reports_from(&env_check::trend_reports_file_path())
            })
            .await
            .map_err(|e| format!("트렌드 조회 실패: {}", e))??;
            let found = if let Some(ref id) = report_id {
                reps.into_iter().find(|r| r.id == *id)
            } else {
                reps.into_iter().next()
            };
            let Some(rep) = found else {
                return Ok(tool_msg("manage_trends", "warn", "리포트 없음", "해당 트렌드 리포트를 찾지 못했습니다."));
            };
            let kws: Vec<String> = rep.keywords.iter().take(6).map(|k| k.keyword.clone()).collect();
            let recs: Vec<String> = rep.recommendations.iter().take(5).map(|r| format!("• {} ({})", r.title, r.format)).collect();
            Ok(AgentToolResult {
                tool: "manage_trends".to_string(),
                status: "ok".to_string(),
                title: rep.title,
                detail: format!("핵심 키워드: {}\n추천 주제:\n{}", kws.join(", "), recs.join("\n")),
                trend_report_id: Some(rep.id),
                ..Default::default()
            })
        }
        "delete" => {
            let Some(rid) = report_id else {
                return Ok(tool_msg("manage_trends", "warn", "report_id 필요", "삭제할 report_id가 필요합니다."));
            };
            let r_copy = rid.clone();
            let rem = tokio::task::spawn_blocking(move || {
                trend::delete_trend_report_in(&env_check::trend_reports_file_path(), &r_copy)
            })
            .await
            .map_err(|e| format!("트렌드 삭제 실패: {}", e))??;
            let _ = app.emit("trend-reports-updated", "");
            actions_summary.push(format!("트렌드 리포트 삭제: {}", rid));
            Ok(tool_msg("manage_trends", "ok", "트렌드 리포트 삭제 완료", format!("삭제 id={} · 남은 {}건", rid, rem.len())))
        }
        "queue_to_scheduler" => {
            let state = app.state::<AppState>();
            let _guard = state.scheduler_store_lock.lock().await;
            let job_id_arg = args_obj.get("job_id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let limit = args_obj.get("limit").and_then(Value::as_u64).unwrap_or(5).clamp(1, 15) as usize;
            let bid = clean_opt(Some(&agent.business_id));
            let res = tokio::task::spawn_blocking(move || {
                let reps = trend::load_trend_reports_from(&env_check::trend_reports_file_path())?;
                let rep = if let Some(ref rid) = report_id {
                    reps.into_iter().find(|r| r.id == *rid)
                } else {
                    reps.into_iter().next()
                }
                .ok_or_else(|| "트렌드 리포트를 찾지 못했습니다.".to_string())?;
                let mut queue = trend::build_schedule_queue_from_report(&rep, "all", true);
                queue.truncate(limit);
                let q_len = queue.len();
                let spath = env_check::scheduler_file_path();
                let mut store = scheduler::load_scheduler_store_from(&spath)?;
                let now_ms = scheduler::now_epoch_ms();
                let target_jid = job_id_arg.unwrap_or_else(|| format!("job_trend_{}", now_ms));
                if let Some(ex) = store.jobs.iter_mut().find(|j| j.id == target_jid) {
                    ex.use_queue = true;
                    ex.queue = queue;
                    ex.trend_report_id = Some(rep.id.clone());
                    ex.updated_at = now_ms;
                } else {
                    let mut job = ScheduleJob {
                        id: target_jid.clone(),
                        name: format!("트렌드 큐: {}", rep.title.chars().take(20).collect::<String>()),
                        enabled: true,
                        action: ScheduleActionKind::GenerateBlog,
                        business_id: bid,
                        preset_id: None,
                        topic: rep.title.clone(),
                        custom_prompt: String::new(),
                        use_queue: true,
                        queue_loop: false,
                        queue,
                        blog_config: BlogJobConfig::default(),
                        cardnews_config: CardNewsJobConfig::default(),
                        upload_config: UploadJobConfig::default(),
                        trend_config: Default::default(),
                        shorts_config: Default::default(),
                        sns_upload_config: Default::default(),
                        video_upload_config: Default::default(),
                        timing: scheduler::ScheduleTiming::default(),
                        graph: None,
                        trend_report_id: Some(rep.id.clone()),
                        agent_id: None,
                        next_run_at: None,
                        last_run_at: None,
                        last_status: None,
                        last_message: None,
                        created_at: now_ms,
                        updated_at: now_ms,
                    };
                    let mut rng = rand::thread_rng();
                    job.next_run_at = scheduler::compute_next_run_at(&job.timing, Local::now(), None, &mut rng);
                    store.jobs.push(scheduler::normalize_job(job, now_ms));
                }
                scheduler::save_scheduler_store_to(&spath, &store)?;
                Ok::<_, String>((target_jid, rep.id, q_len))
            })
            .await
            .map_err(|e| format!("트렌드 큐 연동 실패: {}", e))?;
            match res {
                Ok((jid, rid, q_len)) => {
                    state.scheduler_notify.notify_one();
                    let _ = app.emit("scheduler-state-changed", "");
                    actions_summary.push(format!("트렌드 추천 주제 {}건 스케줄 큐 연결", q_len));
                    Ok(AgentToolResult {
                        tool: "manage_trends".to_string(),
                        status: "ok".to_string(),
                        title: format!("트렌드 추천 {}건 스케줄러 큐 등록 완료", q_len),
                        detail: format!("job_id={}", jid),
                        trend_report_id: Some(rid),
                        job_id: Some(jid),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_trends", "error", "큐 연결 실패", err)),
            }
        }
        _ => Ok(tool_msg("manage_trends", "warn", "지원하지 않는 action", "list, get, delete, queue_to_scheduler 중 선택하세요.")),
    }
}

async fn tool_manage_quality(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list_directives")
        .trim()
        .to_ascii_lowercase();
    let target_id = args_obj
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let active = args_obj.get("active").and_then(Value::as_bool).unwrap_or(true);
    let bid = agent.business_id.clone();

    let res = tokio::task::spawn_blocking(move || {
        let qp = env_check::quality_store_file_path();
        match action.as_str() {
            "list_audits" => {
                let qs = load_quality_store_from(&qp)?;
                let lines: Vec<String> = qs
                    .audits
                    .iter()
                    .filter(|a| bid.is_empty() || a.business_id.as_deref() == Some(bid.as_str()))
                    .take(10)
                    .map(|a| {
                        let sc = a.diagnosis.as_ref().map(|d| d.score.to_string()).unwrap_or_else(|| "-".to_string());
                        format!("id={} | {} | {}점 | 조회:{:?}", a.id, a.title.trim(), sc, a.metrics.views)
                    })
                    .collect();
                Ok::<_, String>((
                    false,
                    AgentToolResult {
                        tool: "manage_quality".to_string(),
                        status: "ok".to_string(),
                        title: format!("품질 진단 {}건 조회", lines.len()),
                        detail: if lines.is_empty() { "저장된 진단이 없습니다.".to_string() } else { lines.join("\n") },
                        audit_id: qs.audits.first().map(|a| a.id.clone()),
                        ..Default::default()
                    },
                ))
            }
            "list_directives" => {
                let qs = load_quality_store_from(&qp)?;
                let lines: Vec<String> = qs
                    .directives
                    .iter()
                    .filter(|d| bid.is_empty() || d.business_id.is_none() || d.business_id.as_deref() == Some(bid.as_str()))
                    .take(15)
                    .map(|d| format!("id={} | [{}] {} (활성={})", d.id, d.channel, d.rule_text, d.active))
                    .collect();
                Ok((
                    false,
                    tool_msg(
                        "manage_quality",
                        "ok",
                        format!("품질 개선 지침 {}건 조회", lines.len()),
                        if lines.is_empty() { "등록된 지침이 없습니다.".to_string() } else { lines.join("\n") },
                    ),
                ))
            }
            "toggle_directive" => {
                let Some(id) = target_id else {
                    return Ok((false, tool_msg("manage_quality", "warn", "id 필요", "토글할 지침 id가 필요합니다.")));
                };
                toggle_directive_in(&qp, &id, active)?;
                Ok((true, tool_msg("manage_quality", "ok", format!("지침 {}", if active { "활성화" } else { "비활성화" }), format!("id={}", id))))
            }
            "delete_directive" => {
                let Some(id) = target_id else {
                    return Ok((false, tool_msg("manage_quality", "warn", "id 필요", "삭제할 지침 id가 필요합니다.")));
                };
                delete_directive_in(&qp, &id)?;
                Ok((true, tool_msg("manage_quality", "ok", "개선 지침 삭제 완료", format!("id={}", id))))
            }
            "delete_audit" => {
                let Some(id) = target_id else {
                    return Ok((false, tool_msg("manage_quality", "warn", "id 필요", "삭제할 진단 id가 필요합니다.")));
                };
                delete_audit_in(&qp, &id)?;
                Ok((true, tool_msg("manage_quality", "ok", "진단 기록 삭제 완료", format!("id={}", id))))
            }
            _ => Ok((false, tool_msg("manage_quality", "warn", "지원하지 않는 action", "list_audits, list_directives, toggle_directive, delete_directive, delete_audit 중 선택하세요."))),
        }
    })
    .await
    .map_err(|e| format!("품질 관리 실패: {}", e))??;

    if res.0 {
        let _ = app.emit("quality-store-updated", "");
        actions_summary.push(res.1.title.clone());
    }
    Ok(res.1)
}

async fn tool_manage_app_settings(
    app: &tauri::AppHandle,
    agent: &mut ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("get_status")
        .trim()
        .to_ascii_lowercase();

    match action.as_str() {
        "get_status" => {
            let (img, tr, sched_en, sched_count) = tokio::task::spawn_blocking(|| {
                let img = image_gen::load_image_settings_from(&env_check::image_settings_file_path()).unwrap_or_default();
                let tr = trend::load_trend_settings_from(&env_check::trend_settings_file_path()).unwrap_or_default();
                let sc = scheduler::load_scheduler_store_from(&env_check::scheduler_file_path()).unwrap_or_default();
                (img, tr, sc.enabled, sc.jobs.len())
            })
            .await
            .map_err(|e| format!("설정 상태 조회 실패: {}", e))?;
            let summary = format!(
                "이미지 공급자: {} (deAPI 키={}, deAPI 모델={}, Kie 키={}, Kie 모델={})\n쇼츠 영상 생성(Kie.ai 전용): {}\n네이버 트렌드 OpenAPI 키={}, SearchAd 키={}\n에이전트 텍스트 모델: {}\n전역 스케줄러: {} ({}개 작업)",
                img.provider.as_deref().unwrap_or("deapi"),
                if img.deapi_api_key.trim().is_empty() { "미설정" } else { "연동됨" },
                img.deapi_model.as_deref().unwrap_or("기본"),
                if img.kie_api_key.trim().is_empty() { "미설정" } else { "연동됨" },
                img.kie_model.as_deref().unwrap_or("기본"),
                if img.kie_api_key.trim().is_empty() { "Kie.ai API 키 미설정 (설정 필요)" } else { "사용 가능 (Kie.ai 연동됨)" },
                if tr.naver_client_id.trim().is_empty() { "미설정" } else { "연동됨" },
                if tr.naver_ad_api_key.trim().is_empty() { "미설정" } else { "연동됨" },
                agent.config.text_model.as_deref().unwrap_or("기본(gemini-helium-low)"),
                if sched_en { "활성" } else { "중지" },
                sched_count
            );
            Ok(tool_msg("manage_app_settings", "ok", "앱 설정 · 연동 상태 확인", summary))
        }
        "update_image_settings" => {
            let prov = args_obj.get("image_provider").and_then(Value::as_str).map(str::trim).filter(|s| *s == "deapi" || *s == "kie").map(str::to_string);
            let deapi_m = args_obj.get("deapi_model").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let kie_m = args_obj.get("kie_model").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let saved = tokio::task::spawn_blocking(move || {
                let path = env_check::image_settings_file_path();
                let mut img = image_gen::load_image_settings_from(&path)?;
                if let Some(p) = prov { img.provider = Some(p); }
                if let Some(dm) = deapi_m { img.deapi_model = Some(dm); }
                if let Some(km) = kie_m { img.kie_model = Some(km); }
                image_gen::save_image_settings_to(&path, &img)?;
                Ok::<_, String>(img.provider.unwrap_or_else(|| "deapi".to_string()))
            })
            .await
            .map_err(|e| format!("이미지 설정 저장 실패: {}", e))??;
            actions_summary.push(format!("이미지 설정 변경: {}", saved));
            Ok(tool_msg("manage_app_settings", "ok", "이미지 설정 변경 완료", format!("기본 공급자: {}", saved)))
        }
        "update_agent_model" => {
            let tm = args_obj
                .get("text_model")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            agent.config.text_model = tm.clone();
            actions_summary.push("에이전트 텍스트 모델 변경".to_string());
            Ok(tool_msg(
                "manage_app_settings",
                "ok",
                "텍스트 모델 변경 완료",
                tm.unwrap_or_else(|| "기본 모델".to_string()),
            ))
        }
        "check_login" => {
            let plat = args_obj
                .get("platform")
                .and_then(Value::as_str)
                .unwrap_or(agent.config.blog_platform.as_str())
                .trim()
                .to_string();
            let prof_id = args_obj
                .get("profile_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| agent.config.blog_profile_id.clone());
            let app_state = app.state::<AppState>();
            match Box::pin(crate::check_platform_login_with_state(
                &app_state,
                &plat,
                clean_opt(Some(&agent.business_id)).as_deref(),
                prof_id.as_deref(),
            ))
            .await
            {
                Ok(st) => {
                    let blog_names: Vec<String> = st.blogs.iter().map(|b| format!("{}({})", b.name, b.url)).collect();
                    Ok(tool_msg(
                        "manage_app_settings",
                        if st.logged_in { "ok" } else { "warn" },
                        format!("{} {}", plat, if st.logged_in { "로그인됨" } else { "로그인 필요" }),
                        format!(
                            "계정: {} · 블로그: {}",
                            st.account.unwrap_or_else(|| "-".to_string()),
                            if blog_names.is_empty() { "없음".to_string() } else { blog_names.join(", ") }
                        ),
                    ))
                }
                Err(err) => Ok(tool_msg("manage_app_settings", "error", "로그인 점검 실패", err)),
            }
        }
        _ => Ok(tool_msg(
            "manage_app_settings",
            "warn",
            "지원하지 않는 action",
            "get_status, update_image_settings, update_agent_model, check_login 중 선택하세요.",
        )),
    }
}

fn tool_navigate_app(
    app: &tauri::AppHandle,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> AgentToolResult {
    let tab = args_obj
        .get("tab")
        .and_then(Value::as_str)
        .unwrap_or("agent")
        .trim()
        .to_ascii_lowercase();
    let valid_tabs = [
        "blog",
        "trend",
        "quality",
        "cardnews",
        "shorts",
        "single-image",
        "business",
        "scheduler",
        "agent",
        "settings",
    ];
    let clean_tab = if valid_tabs.contains(&tab.as_str()) {
        tab.as_str()
    } else {
        "agent"
    };
    if clean_tab == "settings" {
        let _ = app.emit("open-settings", "");
    } else {
        let _ = app.emit("navigate-tab", clean_tab);
    }
    actions_summary.push(format!("화면 이동: {}", clean_tab));
    AgentToolResult {
        tool: "navigate_app".to_string(),
        status: "ok".to_string(),
        title: format!("{} 화면으로 이동", clean_tab),
        detail: "요청하신 화면을 열었습니다.".to_string(),
        post_id: args_obj.get("post_id").and_then(Value::as_str).map(str::to_string),
        deck_id: args_obj.get("deck_id").and_then(Value::as_str).map(str::to_string),
        trend_report_id: args_obj.get("report_id").and_then(Value::as_str).map(str::to_string),
        audit_id: args_obj.get("audit_id").and_then(Value::as_str).map(str::to_string),
        ..Default::default()
    }
}

struct WebpageExtractRaw {
    final_url: String,
    title: String,
    meta_desc: String,
    headings: Vec<String>,
    text: String,
    image_urls: Vec<String>,
}

fn classify_webpage_extract(requested_url: &str, raw: &WebpageExtractRaw) -> AgentToolResult {
    let req_lower = requested_url.to_ascii_lowercase();
    let final_url = if raw.final_url.trim().is_empty() {
        requested_url.trim().to_string()
    } else {
        raw.final_url.trim().to_string()
    };
    let final_lower = final_url.to_ascii_lowercase();
    let title = raw.title.trim();
    let meta = raw.meta_desc.trim();
    let text = raw.text.trim();
    let combined_lower = format!("{}\n{}", title, text).to_ascii_lowercase();
    let text_chars = text.chars().count();

    if final_lower.starts_with("chrome-error://")
        || combined_lower.contains("this site can't be reached")
        || combined_lower.contains("err_name_not_resolved")
        || combined_lower.contains("err_connection_refused")
        || combined_lower.contains("err_connection_timed_out")
    {
        return AgentToolResult {
            tool: "browse_url".to_string(),
            status: "error".to_string(),
            title: "웹페이지 접속 실패".to_string(),
            detail: format!(
                "내장 브라우저로 '{}'에 접속하지 못했습니다(네트워크·도메인 오류 또는 서버 응답 없음). 주소를 다시 확인해 주세요.",
                requested_url
            ),
            url: Some(requested_url.to_string()),
            ..Default::default()
        };
    }

    let req_is_login = req_lower.contains("login") || req_lower.contains("signin");
    let redirected_to_login = !req_is_login
        && (final_lower.contains("nidlogin")
            || final_lower.contains("/accounts/login")
            || final_lower.contains("/login")
            || final_lower.contains("/signin"));
    if redirected_to_login {
        return AgentToolResult {
            tool: "browse_url".to_string(),
            status: "warn".to_string(),
            title: "로그인 필요 페이지".to_string(),
            detail: format!(
                "요청한 페이지({})가 로그인 화면({})으로 이동했습니다. 전용 Chrome 프로필에 먼저 로그인하거나 본문을 복사해 붙여넣어 주세요.",
                requested_url, final_url
            ),
            url: Some(final_url),
            ..Default::default()
        };
    }

    let block_markers = [
        "403 forbidden",
        "404 not found",
        "access denied",
        "you don't have permission",
        "reference #",
        "just a moment",
        "verify you are human",
        "captcha",
        "attention required",
        "자동화된 접근",
        "보안 문자",
        "페이지를 찾을 수 없",
        "존재하지 않는 페이지",
        "삭제되었거나",
        "비공개 게시물",
        "접근 권한이 없",
        "접근이 거부",
    ];
    if text_chars < 900 && block_markers.iter().any(|m| combined_lower.contains(m)) {
        return AgentToolResult {
            tool: "browse_url".to_string(),
            status: "warn".to_string(),
            title: if title.is_empty() {
                "페이지 접근 제한 · 오류".to_string()
            } else {
                format!("접근 제한: {}", title)
            },
            detail: format!(
                "내장 브라우저로 '{}'을(를) 열었지만 오류·차단·비공개 페이지로 확인되었습니다.\n응답 요약: {}",
                final_url,
                text.chars().take(400).collect::<String>()
            ),
            url: Some(final_url),
            ..Default::default()
        };
    }

    if text.is_empty() && meta.is_empty() {
        return AgentToolResult {
            tool: "browse_url".to_string(),
            status: "warn".to_string(),
            title: "읽을 수 있는 본문 없음".to_string(),
            detail: format!(
                "내장 브라우저로 '{}'에 접속했지만 표시된 본문 텍스트를 추출하지 못했습니다(JS 보안 페이지, 이미지 전용, 또는 빈 문서). 본문을 직접 붙여넣어 주시면 바로 도와드리겠습니다.",
                final_url
            ),
            url: Some(final_url),
            ..Default::default()
        };
    }

    let mut sections = vec![format!("URL: {}", final_url)];
    if !meta.is_empty() {
        sections.push(format!("설명: {}", meta.chars().take(320).collect::<String>()));
    }
    if !raw.headings.is_empty() {
        sections.push(format!("소제목: {}", raw.headings.join(" / ")));
    }
    if !raw.image_urls.is_empty() {
        sections.push(format!("주요 이미지 URL:\n{}", raw.image_urls.join("\n")));
    }
    if !text.is_empty() {
        sections.push(format!(
            "본문 발췌:\n{}",
            text.chars().take(3000).collect::<String>()
        ));
    }

    AgentToolResult {
        tool: "browse_url".to_string(),
        status: "ok".to_string(),
        title: if title.is_empty() {
            "웹페이지 확인 완료".to_string()
        } else {
            title.chars().take(120).collect()
        },
        detail: sections.join("\n"),
        url: Some(final_url),
        ..Default::default()
    }
}

async fn extract_webpage_on_port(
    port: u16,
    validated_url: &str,
) -> Result<WebpageExtractRaw, String> {
    let nav_url = if validated_url.to_ascii_lowercase().contains("blog.naver.com") {
        quality::to_naver_mobile_url(validated_url).unwrap_or_else(|| validated_url.to_string())
    } else {
        validated_url.to_string()
    };

    let tab = cdp::new_tab(port, &nav_url).await?;
    let tab_id = tab.id.clone();

    let scrape_res = async {
        let ws_url = tab
            .web_socket_debugger_url
            .ok_or_else(|| "웹페이지 탭의 WebSocket URL을 얻지 못했습니다.".to_string())?;
        let mut session = cdp::CdpSession::connect(&ws_url).await?;

        for _ in 0..36 {
            if let Ok(ready) = session
                .eval("document.readyState === 'complete'", None)
                .await
            {
                if ready.as_bool() == Some(true) {
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;

        let js = r#"(() => {
  const clean = (s) => String(s || '').replace(/\s+/g, ' ').trim();
  const title = clean(document.title);
  const metaEl = document.querySelector('meta[name="description"], meta[property="og:description"]');
  const metaDesc = clean(metaEl ? metaEl.getAttribute('content') : '');
  const root =
    document.querySelector('#viewTypeSelector') ||
    document.querySelector('.se-main-container') ||
    document.querySelector('article') ||
    document.querySelector('main') ||
    document.body;
  const headings = Array.from((root || document).querySelectorAll('h1, h2, h3'))
    .map((el) => clean(el.innerText))
    .filter((t) => t.length > 0 && t.length < 120)
    .slice(0, 12);
  let text = '';
  if (root) {
    const clone = root.cloneNode(true);
    clone.querySelectorAll('script, style, noscript, svg, nav, footer').forEach((n) => n.remove());
    text = clean(clone.innerText || clone.textContent || '');
  }
  const imgSet = new Set();
  const addImg = (u) => {
    const s = clean(u);
    if (s && /^https?:\/\//i.test(s) && imgSet.size < 6) imgSet.add(s);
  };
  const ogImg = document.querySelector('meta[property="og:image"]');
  if (ogImg) addImg(ogImg.getAttribute('content'));
  Array.from((root || document).querySelectorAll('img')).forEach((el) => {
    if (imgSet.size >= 6) return;
    const rect = el.getBoundingClientRect ? el.getBoundingClientRect() : { width: 0, height: 0 };
    const w = el.naturalWidth || rect.width || 0;
    const h = el.naturalHeight || rect.height || 0;
    if (w >= 200 || h >= 200) {
      addImg(el.currentSrc || el.src || el.getAttribute('data-src'));
    }
  });
  return {
    finalUrl: String(location.href || ''),
    title,
    metaDesc,
    headings,
    imageUrls: Array.from(imgSet),
    text: text.slice(0, 4000),
  };
})()"#;
        session.eval(js, None).await
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    let payload = scrape_res?;

    Ok(WebpageExtractRaw {
        final_url: payload
            .get("finalUrl")
            .and_then(Value::as_str)
            .unwrap_or(validated_url)
            .to_string(),
        title: payload
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        meta_desc: payload
            .get("metaDesc")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        headings: payload
            .get("headings")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        text: payload
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        image_urls: payload
            .get("imageUrls")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                    .take(6)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

async fn tool_browse_url(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let raw_url = args_obj
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let validated = match crate::validate_external_url(raw_url) {
        Ok(u) => u,
        Err(err) => {
            return Ok(tool_msg(
                "browse_url",
                "error",
                "올바르지 않은 URL",
                format!("열 수 없는 주소입니다: {}", err),
            ));
        }
    };

    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let Some(chrome_path) = env.chrome.path else {
        return Ok(tool_msg(
            "browse_url",
            "error",
            "내장 브라우저(Chrome) 없음",
            "Google Chrome이 설치되어 있지 않아 URL을 직접 열 수 없습니다. Chrome을 설치하거나 페이지 본문을 붙여넣어 주세요.",
        ));
    };

    let profile_dir = env_check::profile_dir_for(
        clean_opt(Some(&agent.business_id)).as_deref(),
        agent.config.blog_profile_id.as_deref(),
    );
    let existing_port = {
        let state = app.state::<AppState>();
        let mut mgr = state.chrome.lock().await;
        mgr.existing_port(&profile_dir).await
    };

    let scrape_res = if let Some(port) = existing_port {
        extract_webpage_on_port(port, &validated).await
    } else {
        match cdp::EphemeralChrome::launch_headless(&chrome_path, &profile_dir).await {
            Ok(eph) => {
                let r = extract_webpage_on_port(eph.port, &validated).await;
                eph.close().await;
                r
            }
            Err(_) => {
                // Profile may be locked by another browser instance; retry once with an isolated temp profile.
                let temp_prof =
                    std::env::temp_dir().join(format!("bp_browse_{}", now_epoch_ms()));
                let r = match cdp::EphemeralChrome::launch_headless(&chrome_path, &temp_prof).await
                {
                    Ok(eph) => {
                        let inner = extract_webpage_on_port(eph.port, &validated).await;
                        eph.close().await;
                        inner
                    }
                    Err(e) => Err(e),
                };
                let _ = std::fs::remove_dir_all(&temp_prof);
                r
            }
        }
    };

    match scrape_res {
        Ok(raw) => {
            let result = classify_webpage_extract(&validated, &raw);
            if result.status == "ok" {
                actions_summary.push(format!("웹페이지 확인: {}", result.title));
            }
            Ok(result)
        }
        Err(err) => Ok(AgentToolResult {
            tool: "browse_url".to_string(),
            status: "error".to_string(),
            title: "웹페이지 확인 실패".to_string(),
            detail: format!(
                "내장 브라우저로 '{}'을(를) 여는 중 오류가 발생했습니다: {}",
                validated, err
            ),
            url: Some(validated),
            ..Default::default()
        }),
    }
}

async fn tool_generate_shorts(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    agy_path: &str,
    text_model: Option<&str>,
    clean_attached: &[String],
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let topic = args_obj
        .get("topic")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_default();
    if topic.is_empty() {
        return Ok(tool_msg(
            "generate_shorts",
            "warn",
            "주제 필요",
            "생성할 쇼츠 영상의 주제(topic)를 지정해 주세요.",
        ));
    }

    let img_settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default();

    if let Err(key_err) = crate::shorts::require_kie_api_key(&img_settings) {
        let _ = app.emit("open-settings", "kie");
        return Ok(tool_msg(
            "generate_shorts",
            "warn",
            "Kie.ai API 키 설정 필요",
            format!(
                "{} (API 설정 창에서 Kie.ai 키를 입력한 뒤 다시 요청해 주세요.)",
                key_err
            ),
        ));
    }

    let biz_id = clean_opt(Some(&agent.business_id));
    let biz = tokio::task::spawn_blocking({
        let bid = biz_id.clone();
        move || {
            let list = load_businesses_from(&env_check::businesses_file_path()).unwrap_or_default();
            bid.and_then(|id| list.into_iter().find(|b| b.id == id))
        }
    })
    .await
    .ok()
    .flatten();

    let directives = tokio::task::spawn_blocking({
        let bid = biz_id.clone();
        move || {
            crate::quality::load_active_directive_lines(
                &env_check::quality_store_file_path(),
                bid.as_deref(),
                "sns",
            )
        }
    })
    .await
    .unwrap_or_default();

    let ref_img = args_obj
        .get("ref_image_path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| clean_attached.first().cloned())
        .or_else(|| {
            biz.as_ref()
                .and_then(|b| b.images.first())
                .map(|i| i.path.clone())
        });

    let model = args_obj
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| agent.config.shorts_model.clone())
        .unwrap_or_else(|| crate::shorts::DEFAULT_SHORTS_MODEL.to_string());
    let resolution = args_obj
        .get("resolution")
        .and_then(Value::as_str)
        .map(|s| crate::shorts::normalize_video_resolution(s, &model))
        .unwrap_or_else(|| crate::shorts::normalize_video_resolution(&agent.config.shorts_resolution, &model));
    let aspect_ratio = args_obj
        .get("aspect_ratio")
        .and_then(Value::as_str)
        .map(crate::shorts::normalize_video_aspect_ratio)
        .unwrap_or_else(|| agent.config.shorts_aspect_ratio.clone());
    let duration_sec = args_obj
        .get("duration_sec")
        .and_then(Value::as_u64)
        .map(|v| (v as u32).clamp(2, 60))
        .unwrap_or(agent.config.shorts_duration_sec);
    let scene_count = args_obj
        .get("scene_count")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 4))
        .unwrap_or(agent.config.shorts_scene_count);
    let with_audio = args_obj
        .get("with_audio")
        .and_then(Value::as_bool)
        .unwrap_or(agent.config.shorts_with_audio);
    let instructions = args_obj
        .get("instructions")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let req = crate::shorts::PlanShortsRequest {
        topic,
        instructions,
        video_format: crate::shorts::normalize_video_format("", scene_count),
        aspect_ratio,
        model,
        resolution,
        duration_sec,
        scene_count,
        with_audio,
        business_id: biz_id,
        business_context: scheduler::build_business_context(biz.as_ref(), "auto"),
        quality_directives: directives,
        ref_image_path: ref_img,
        image_provider: None,
        image_model: None,
        generate_first_frames: false,
        text_model: text_model.map(str::to_string),
        ..Default::default()
    };

    let planned = match crate::shorts::plan_shorts_project(agy_path, &req).await {
        Ok(p) => p,
        Err(err) => {
            return Ok(tool_msg(
                "generate_shorts",
                "error",
                "쇼츠 기획 실패",
                err,
            ));
        }
    };

    let app_c = app.clone();
    let on_p = move |msg: &str| {
        let _ = app_c.emit("shorts-progress", msg);
    };
    let projects_path = env_check::shorts_projects_file_path();
    let on_saved = move |snapshot: &crate::shorts::ShortsProject| {
        let _ = crate::shorts::upsert_shorts_project_in(&projects_path, snapshot.clone());
    };
    match crate::shorts::generate_shorts_videos(&planned, &img_settings, None, &on_p, &on_saved).await {
        Ok(gen_proj) => {
            let saved = tokio::task::spawn_blocking(move || {
                crate::shorts::upsert_shorts_project_in(
                    &env_check::shorts_projects_file_path(),
                    gen_proj,
                )
            })
            .await
            .map_err(|e| format!("쇼츠 저장 실패: {}", e))??;
            let _ = app.emit("scheduler-shorts-updated", &saved.id);
            actions_summary.push(format!("쇼츠 영상 생성: {}", saved.title));
            Ok(AgentToolResult {
                tool: "generate_shorts".to_string(),
                status: "ok".to_string(),
                title: format!("쇼츠 영상 생성 완료: {}", saved.title),
                detail: format!(
                    "Kie.ai {} · {} · {}씬 MP4 저장 완료 (id={})",
                    saved.model,
                    saved.aspect_ratio,
                    saved.scenes.len(),
                    saved.id
                ),
                shorts_id: Some(saved.id),
                ..Default::default()
            })
        }
        Err(err) => Ok(tool_msg(
            "generate_shorts",
            "error",
            "쇼츠 영상 생성 실패",
            err,
        )),
    }
}

async fn tool_manage_shorts(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let action = args_obj
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("list")
        .trim()
        .to_ascii_lowercase();
    let project_id = args_obj
        .get("project_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    match action.as_str() {
        "list" => {
            let bid = clean_opt(Some(&agent.business_id));
            let items = tokio::task::spawn_blocking(move || {
                let mut all = crate::shorts::load_shorts_projects_from(
                    &env_check::shorts_projects_file_path(),
                )
                .unwrap_or_default();
                if let Some(ref b) = bid {
                    let filtered: Vec<_> = all
                        .iter()
                        .filter(|p| p.business_id.as_deref() == Some(b.as_str()))
                        .cloned()
                        .collect();
                    if !filtered.is_empty() {
                        all = filtered;
                    }
                }
                all
            })
            .await
            .unwrap_or_default();
            if items.is_empty() {
                return Ok(tool_msg(
                    "manage_shorts",
                    "ok",
                    "저장된 쇼츠 없음",
                    "아직 생성된 쇼츠 영상 프로젝트가 없습니다.",
                ));
            }
            let lines: Vec<String> = items
                .iter()
                .take(10)
                .map(|p| {
                    let done_cnt = p.scenes.iter().filter(|s| s.video_path.is_some()).count();
                    format!(
                        "- id={} | \"{}\" | {} | {}/{}씬 완료",
                        p.id,
                        p.title,
                        p.model,
                        done_cnt,
                        p.scenes.len()
                    )
                })
                .collect();
            Ok(tool_msg(
                "manage_shorts",
                "ok",
                format!("저장된 쇼츠 {}건", items.len()),
                lines.join("\n"),
            ))
        }
        "get" => {
            let pid = project_id.clone();
            let item = tokio::task::spawn_blocking(move || {
                let all = crate::shorts::load_shorts_projects_from(
                    &env_check::shorts_projects_file_path(),
                )
                .unwrap_or_default();
                match pid {
                    Some(id) => all.into_iter().find(|p| p.id == id),
                    None => all.into_iter().next(),
                }
            })
            .await
            .ok()
            .flatten();
            let Some(p) = item else {
                return Ok(tool_msg("manage_shorts", "warn", "쇼츠 없음", "해당 쇼츠 프로젝트를 찾지 못했습니다."));
            };
            Ok(AgentToolResult {
                tool: "manage_shorts".to_string(),
                status: "ok".to_string(),
                title: p.title.clone(),
                detail: format!(
                    "id={} · 모델={} · 비율={} · {}씬 · 캡션: {}",
                    p.id,
                    p.model,
                    p.aspect_ratio,
                    p.scenes.len(),
                    p.caption.chars().take(120).collect::<String>()
                ),
                shorts_id: Some(p.id),
                ..Default::default()
            })
        }
        "delete" => {
            let Some(pid) = project_id else {
                return Ok(tool_msg("manage_shorts", "warn", "ID 필요", "삭제할 project_id를 지정해 주세요."));
            };
            let pid_c = pid.clone();
            let _ = tokio::task::spawn_blocking(move || {
                crate::shorts::delete_shorts_project_in(
                    &env_check::shorts_projects_file_path(),
                    &env_check::shorts_videos_dir(),
                    &pid_c,
                )
            })
            .await
            .map_err(|e| format!("쇼츠 삭제 실패: {}", e))??;
            let _ = app.emit("scheduler-shorts-updated", "");
            actions_summary.push(format!("쇼츠 삭제: {}", pid));
            Ok(tool_msg("manage_shorts", "ok", "쇼츠 삭제 완료", format!("id={}", pid)))
        }
        "confirm" => {
            let confirmed = args_obj
                .get("confirmed")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let pid = project_id.clone();
            let target_id = tokio::task::spawn_blocking(move || {
                let all = crate::shorts::load_shorts_projects_from(
                    &env_check::shorts_projects_file_path(),
                )
                .unwrap_or_default();
                match pid {
                    Some(id) => all.into_iter().find(|p| p.id == id).map(|p| p.id),
                    None => all.into_iter().next().map(|p| p.id),
                }
            })
            .await
            .ok()
            .flatten();
            let Some(tid) = target_id else {
                return Ok(tool_msg("manage_shorts", "warn", "쇼츠 없음", "승인할 쇼츠 프로젝트를 찾지 못했습니다."));
            };
            let tid_c = tid.clone();
            let updated = tokio::task::spawn_blocking(move || {
                crate::shorts::set_shorts_confirmed_in(
                    &env_check::shorts_projects_file_path(),
                    &tid_c,
                    confirmed,
                )
            })
            .await
            .map_err(|e| format!("쇼츠 승인 변경 실패: {}", e))??;
            let _ = app.emit("scheduler-shorts-updated", &updated.id);
            Ok(AgentToolResult {
                tool: "manage_shorts".to_string(),
                status: "ok".to_string(),
                title: if confirmed { "쇼츠 발행 승인 완료" } else { "쇼츠 승인 해제" }.to_string(),
                detail: updated.title,
                shorts_id: Some(updated.id),
                ..Default::default()
            })
        }
        "export" => {
            let pid = project_id.clone();
            let item = tokio::task::spawn_blocking(move || {
                let all = crate::shorts::load_shorts_projects_from(
                    &env_check::shorts_projects_file_path(),
                )
                .unwrap_or_default();
                match pid {
                    Some(id) => all.into_iter().find(|p| p.id == id),
                    None => all.into_iter().next(),
                }
            })
            .await
            .ok()
            .flatten();
            let Some(proj) = item else {
                return Ok(tool_msg("manage_shorts", "warn", "쇼츠 없음", "내보낼 쇼츠 프로젝트를 찾지 못했습니다."));
            };
            let home_dl = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .map(|h| std::path::PathBuf::from(h).join("Downloads").join(&proj.id))
                .unwrap_or_else(|_| std::env::temp_dir().join(&proj.id));
            let dest_dir = args_obj
                .get("export_dir")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(std::path::PathBuf::from)
                .unwrap_or(home_dl);
            let pid_out = proj.id.clone();
            match tokio::task::spawn_blocking(move || {
                crate::shorts::export_shorts_project_to(&proj, &dest_dir)
            })
            .await
            .map_err(|e| format!("쇼츠 내보내기 실패: {}", e))?
            {
                Ok(res) => {
                    actions_summary.push(format!("쇼츠 MP4 {}개 내보내기", res.video_count));
                    Ok(AgentToolResult {
                        tool: "manage_shorts".to_string(),
                        status: "ok".to_string(),
                        title: format!("쇼츠 MP4 {}개 내보내기 완료", res.video_count),
                        detail: res.export_dir,
                        shorts_id: Some(pid_out),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("manage_shorts", "error", "쇼츠 내보내기 실패", err)),
            }
        }
        _ => Ok(tool_msg(
            "manage_shorts",
            "warn",
            "지원하지 않는 action",
            "list, get, delete, export 중 선택해 주세요.",
        )),
    }
}

async fn tool_publish_cardnews(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let deck_id_arg = args_obj
        .get("deck_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let bid = clean_opt(Some(&agent.business_id));
    let target_deck = tokio::task::spawn_blocking({
        let did = deck_id_arg.clone();
        let bid_c = bid.clone();
        move || {
            let decks = load_decks_from(&env_check::cardnews_decks_file_path()).unwrap_or_default();
            if let Some(id) = did {
                decks.into_iter().find(|d| d.id == id)
            } else {
                decks
                    .iter()
                    .find(|d| bid_c.as_deref().map(|b| d.business_id.as_deref() == Some(b)).unwrap_or(true))
                    .cloned()
                    .or_else(|| decks.into_iter().next())
            }
        }
    })
    .await
    .ok()
    .flatten();

    let Some(deck) = target_deck else {
        return Ok(tool_msg(
            "publish_cardnews",
            "warn",
            "업로드할 카드뉴스 없음",
            "저장된 카드뉴스 덱을 찾지 못했습니다. 먼저 카드뉴스를 생성해 주세요.",
        ));
    };

    let raw_plats: Vec<String> = args_obj
        .get("platforms")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_else(|| {
            if let Some(p) = args_obj.get("platform").and_then(Value::as_str) {
                vec![p.to_string()]
            } else if !agent.config.cardnews_publish_platforms.is_empty() {
                agent.config.cardnews_publish_platforms.clone()
            } else {
                vec!["instagram".to_string()]
            }
        });

    let profile_id = args_obj
        .get("profile_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| agent.config.cardnews_sns_profile_id.clone());

    let fb_url = args_obj
        .get("facebook_page_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| agent.config.facebook_page_url.clone());

    let app_state = app.state::<AppState>();
    let explicit_targets: Option<Vec<crate::platforms::sns::SnsUploadTarget>> = args_obj
        .get("targets")
        .and_then(|v| serde_json::from_value(v.clone()).ok());

    let pub_res = if let Some(t_list) = explicit_targets.filter(|l| !l.is_empty()) {
        crate::publish_cardnews_sns_targets_internal(
            app,
            &app_state,
            &deck.id,
            &t_list,
            bid.as_deref(),
            None,
        )
        .await
    } else if !agent.config.cardnews_publish_targets.is_empty() && args_obj.get("platforms").is_none() && args_obj.get("platform").is_none() {
        crate::publish_cardnews_sns_targets_internal(
            app,
            &app_state,
            &deck.id,
            &agent.config.cardnews_publish_targets,
            bid.as_deref(),
            None,
        )
        .await
    } else {
        crate::publish_cardnews_sns_internal(
            app,
            &app_state,
            &deck.id,
            &raw_plats,
            bid.as_deref(),
            profile_id.as_deref(),
            None,
            fb_url.as_deref(),
            None,
        )
        .await
    };
    match pub_res
    {
        Ok(resp) => {
            let _ = app.emit("scheduler-cardnews-updated", &resp.deck.id);
            let lines: Vec<String> = resp
                .outcomes
                .iter()
                .map(|o| {
                    if o.ok {
                        format!(
                            "✓ {}: {}",
                            o.display_name,
                            o.url.as_deref().unwrap_or(&o.message)
                        )
                    } else {
                        format!("✗ {}: {}", o.display_name, o.message)
                    }
                })
                .collect();
            let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
            if resp.success_count > 0 {
                actions_summary.push(format!(
                    "카드뉴스 SNS {}곳 업로드 완료",
                    resp.success_count
                ));
            }
            Ok(AgentToolResult {
                tool: "publish_cardnews".to_string(),
                status: if resp.success_count == 0 {
                    "error"
                } else if resp.success_count < resp.outcomes.len() {
                    "warn"
                } else {
                    "ok"
                }
                .to_string(),
                title: format!(
                    "카드뉴스 SNS 업로드 ({}/{} 성공)",
                    resp.success_count,
                    resp.outcomes.len()
                ),
                detail: lines.join("\n"),
                deck_id: Some(resp.deck.id),
                url: first_url,
                ..Default::default()
            })
        }
        Err(err) => Ok(tool_msg(
            "publish_cardnews",
            "error",
            "카드뉴스 SNS 업로드 실패",
            err,
        )),
    }
}

async fn tool_publish_shorts(
    app: &tauri::AppHandle,
    agent: &ContentAgent,
    args_obj: &Value,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let proj_id_arg = args_obj
        .get("project_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let bid = clean_opt(Some(&agent.business_id));

    let target_proj = tokio::task::spawn_blocking({
        let pid = proj_id_arg.clone();
        let bid_c = bid.clone();
        move || {
            let list = crate::shorts::load_shorts_projects_from(
                &env_check::shorts_projects_file_path(),
            )
            .unwrap_or_default();
            if let Some(id) = pid {
                list.into_iter().find(|p| p.id == id)
            } else {
                list.iter()
                    .find(|p| bid_c.as_deref().map(|b| p.business_id.as_deref() == Some(b)).unwrap_or(true))
                    .cloned()
                    .or_else(|| list.into_iter().next())
            }
        }
    })
    .await
    .ok()
    .flatten();

    let Some(proj) = target_proj else {
        return Ok(tool_msg(
            "publish_shorts",
            "warn",
            "업로드할 쇼츠 없음",
            "저장된 쇼츠 영상 프로젝트를 찾지 못했습니다.",
        ));
    };

    let targets: Vec<crate::platforms::sns::SnsUploadTarget> = args_obj
        .get("targets")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_else(|| {
            if let Some(arr) = args_obj.get("platforms").and_then(Value::as_array) {
                let prof = args_obj
                    .get("profile_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(|p| crate::platforms::sns::SnsUploadTarget {
                        platform: p.to_string(),
                        profile_id: prof.clone(),
                        target_url: None,
                        visibility: Some("public".to_string()),
                    })
                    .collect()
            } else if !agent.config.shorts_publish_targets.is_empty() {
                agent.config.shorts_publish_targets.clone()
            } else {
                vec![crate::platforms::sns::SnsUploadTarget {
                    platform: "youtube".to_string(),
                    profile_id: None,
                    target_url: None,
                    visibility: Some("public".to_string()),
                }]
            }
        });

    let scene_index = args_obj
        .get("scene_index")
        .and_then(Value::as_u64)
        .map(|v| v as usize);

    let app_state = app.state::<AppState>();
    match crate::publish_shorts_video_targets_internal(
        app,
        &app_state,
        &proj.id,
        &targets,
        bid.as_deref(),
        scene_index,
        None,
        None,
    )
    .await
    {
        Ok(resp) => {
            let _ = app.emit("scheduler-shorts-updated", &resp.project.id);
            let lines: Vec<String> = resp
                .outcomes
                .iter()
                .map(|o| {
                    let prof_lbl = o
                        .profile_id
                        .as_deref()
                        .map(|p| format!(" [프로필:{}]", p))
                        .unwrap_or_default();
                    if o.ok {
                        format!(
                            "✓ {}{}: {}",
                            o.display_name,
                            prof_lbl,
                            o.url.as_deref().unwrap_or(&o.message)
                        )
                    } else {
                        format!("✗ {}{}: {}", o.display_name, prof_lbl, o.message)
                    }
                })
                .collect();
            let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
            if resp.success_count > 0 {
                actions_summary.push(format!("쇼츠 영상 {}곳 업로드 완료", resp.success_count));
            }
            Ok(AgentToolResult {
                tool: "publish_shorts".to_string(),
                status: if resp.success_count == 0 {
                    "error"
                } else if resp.success_count < resp.outcomes.len() {
                    "warn"
                } else {
                    "ok"
                }
                .to_string(),
                title: format!(
                    "쇼츠 영상 업로드 ({}/{} 성공)",
                    resp.success_count,
                    resp.outcomes.len()
                ),
                detail: lines.join("\n"),
                shorts_id: Some(resp.project.id),
                url: first_url,
                ..Default::default()
            })
        }
        Err(err) => Ok(tool_msg(
            "publish_shorts",
            "error",
            "쇼츠 영상 업로드 실패",
            err,
        )),
    }
}

async fn dispatch_agent_tool(
    app: &tauri::AppHandle,
    agent_id: &str,
    agent: &mut ContentAgent,
    tc: &AgentToolCall,
    pct: u8,
    agy_path: &str,
    model: Option<&str>,
    clean_attached: &[String],
    trimmed_user_msg: &str,
    actions_summary: &mut Vec<String>,
) -> Result<AgentToolResult, String> {
    let mut dummy_ctx: Option<&mut RunningJobInfo> = None;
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
            let attach_copy = clean_attached.to_vec();

            let res = tokio::task::spawn_blocking(move || {
                let bpath = env_check::businesses_file_path();
                let current = load_businesses_from(&bpath).unwrap_or_default();
                let existing = existing_biz_id
                    .as_deref()
                    .and_then(|bid| current.iter().find(|b| b.id == bid).cloned())
                    .or_else(|| {
                        name.as_deref().and_then(|n| {
                            current
                                .iter()
                                .find(|b| b.name.eq_ignore_ascii_case(n))
                                .cloned()
                        })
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
                        default_profiles: Default::default(),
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
                    Ok(tool_msg(
                        "create_or_update_business",
                        "ok",
                        format!("업체 등록·연결 완료: {}", saved_biz.name),
                        format!(
                            "{} · 참고 사진 {}장",
                            if saved_biz.category.is_empty() {
                                "업종 미지정"
                            } else {
                                saved_biz.category.as_str()
                            },
                            saved_biz.images.len()
                        ),
                    ))
                }
                Err(err) => Ok(tool_msg(
                    "create_or_update_business",
                    "error",
                    "업체 등록 실패",
                    err,
                )),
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
            if let Some(b) = args_obj.get("enable_shorts").and_then(Value::as_bool) {
                agent.config.enable_shorts = b;
            }
            if let Some(m) = args_obj.get("shorts_model").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                agent.config.shorts_model = Some(m.to_string());
            }
            if let Some(res) = args_obj.get("shorts_resolution").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                agent.config.shorts_resolution = crate::shorts::normalize_video_resolution(
                    res,
                    agent.config.shorts_model.as_deref().unwrap_or(crate::shorts::DEFAULT_SHORTS_MODEL),
                );
            }
            if let Some(ar) = args_obj.get("shorts_aspect_ratio").and_then(Value::as_str) {
                agent.config.shorts_aspect_ratio = crate::shorts::normalize_video_aspect_ratio(ar);
            }
            if let Some(d) = args_obj.get("shorts_duration_sec").and_then(Value::as_u64) {
                agent.config.shorts_duration_sec = (d as u32).clamp(2, 60);
            }
            if let Some(sc) = args_obj.get("shorts_scene_count").and_then(Value::as_u64) {
                agent.config.shorts_scene_count = (sc as usize).clamp(1, 4);
            }
            if let Some(au) = args_obj.get("shorts_with_audio").and_then(Value::as_bool) {
                agent.config.shorts_with_audio = au;
            }
            if let Some(arr) = args_obj.get("cardnews_publish_platforms").and_then(Value::as_array) {
                let plats: Vec<String> = arr.iter().filter_map(Value::as_str).map(str::to_string).collect();
                agent.config.cardnews_publish_platforms =
                    crate::platforms::sns::normalize_sns_platforms_list(&plats);
            }
            if let Some(fb) = args_obj.get("facebook_page_url").and_then(Value::as_str) {
                agent.config.facebook_page_url = clean_opt(Some(fb));
            }
            if let Some(ct) = args_obj.get("cardnews_publish_targets").and_then(|v| {
                serde_json::from_value::<Vec<crate::platforms::sns::SnsUploadTarget>>(v.clone()).ok()
            }) {
                agent.config.cardnews_publish_targets = ct;
            }
            if let Some(st) = args_obj.get("shorts_publish_targets").and_then(|v| {
                serde_json::from_value::<Vec<crate::platforms::sns::SnsUploadTarget>>(v.clone()).ok()
            }) {
                agent.config.shorts_publish_targets =
                    crate::platforms::video_sns::normalize_video_targets(&st);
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
            if let Some(raw_cnt) = args_obj.get("blog_image_count") {
                if raw_cnt
                    .as_str()
                    .map(|s| s.trim().eq_ignore_ascii_case("auto"))
                    .unwrap_or(false)
                {
                    agent.config.blog_image_dynamic = true;
                } else if let Some(n) = raw_cnt.as_u64() {
                    agent.config.blog_image_dynamic = false;
                    agent.config.blog_image_count = (n as usize).min(crate::gemini::MAX_AUTO_BLOG_IMAGES);
                }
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
            agent.config = normalize_agent_config(agent.config.clone());
            actions_summary.push("에이전트 운영 설정 변경".to_string());
            Ok(tool_msg(
                "update_agent_config",
                "ok",
                "운영 설정 업데이트 완료",
                format!(
                    "자율성: {} · 선호 시각: {}",
                    agent.config.autonomy_mode, agent.config.preferred_time
                ),
            ))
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
                return Ok(tool_msg(
                    "analyze_trend",
                    "warn",
                    "트렌드 분석 대기",
                    "다른 자동 작업이 실행 중이어서 완료 후 다시 요청해 주세요.",
                ));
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
                        trimmed_user_msg.to_string()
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
                model: model.map(str::to_string),
            };
            let res = match Box::pin(trend::analyze_trend_pipeline(
                agy_path,
                &trend_settings,
                &treq,
                |_, _| {},
            ))
            .await
            {
                Ok(report) => {
                    let saved_rep = tokio::task::spawn_blocking(move || {
                        trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report)
                    })
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r);
                    match saved_rep {
                        Ok(rep) => {
                            let _ = app.emit("trend-reports-updated", &rep.id);
                            agent.last_trend_report_id = Some(rep.id.clone());
                            agent.last_trend_at = Some(rep.updated_at);
                            actions_summary.push(format!("트렌드 분석: {}", rep.title));
                            AgentToolResult {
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
                            }
                        }
                        Err(e) => tool_msg("analyze_trend", "error", "트렌드 저장 실패", e),
                    }
                }
                Err(err) => tool_msg("analyze_trend", "error", "트렌드 분석 실패", err),
            };
            drop(exec_guard);
            Ok(res)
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
                return Ok(tool_msg(
                    "generate_blog_post",
                    "warn",
                    "블로그 생성 대기",
                    "다른 자동 작업이 실행 중입니다.",
                ));
            }
            let topic = args_obj
                .get("topic")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| trimmed_user_msg.to_string());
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

            let eff_preset =
                scheduler::resolve_effective_preset(&presets, None, None, biz_now.as_ref());
            let merged_inst = scheduler::compose_instructions(
                eff_preset.as_ref().map(|p| p.text.as_str()),
                &agent.config.brand_voice,
                extra_inst,
            );
            let blog_cfg = BlogJobConfig {
                model: model.map(str::to_string),
                auto_image_count: agent.config.blog_image_count.min(crate::gemini::MAX_AUTO_BLOG_IMAGES),
                auto_image_dynamic: agent.config.blog_image_dynamic,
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
            let res = match Box::pin(scheduler::generate_blog_post_for_job(
                app,
                &mut temp_run,
                agy_path,
                &topic,
                merged_inst,
                biz_now.as_ref(),
                &blog_cfg,
            ))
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
                            mode: if should_pub {
                                PublishMode::Publish
                            } else {
                                PublishMode::Draft
                            },
                            visibility: agent.config.blog_visibility.clone(),
                            category: agent.config.blog_category.clone(),
                        };
                        if let Ok(rec) = Box::pin(scheduler::publish_saved_post_for_job(
                            app,
                            &saved_post,
                            clean_opt(Some(&agent.business_id)).as_deref(),
                            &up_cfg,
                        ))
                        .await
                        {
                            let _ = app.emit("scheduler-posts-updated", &saved_post.id);
                            if should_pub {
                                pub_url = rec.post_url.clone();
                                if let Some(ref u) = pub_url {
                                    let norm_u = u.trim().trim_end_matches('/').to_ascii_lowercase();
                                    if !agent.tracked_posts.iter().any(|t| {
                                        t.url.trim().trim_end_matches('/').to_ascii_lowercase()
                                            == norm_u
                                    }) {
                                        agent.tracked_posts.insert(
                                            0,
                                            TrackedContentItem {
                                                id: format!("trk_{}", rec.uploaded_at),
                                                channel: "blog".to_string(),
                                                platform: normalize_platform(&rec.platform)
                                                    .to_string(),
                                                source_id: Some(saved_post.id.clone()),
                                                profile_id: rec.profile_id.clone(),
                                                url: u.clone(),
                                                title: title.clone(),
                                                content_excerpt: strip_html_to_excerpt(
                                                    &saved_post.html,
                                                    700,
                                                ),
                                                published_at: rec.uploaded_at,
                                                checkpoints_days: agent
                                                    .config
                                                    .audit_checkpoints_days
                                                    .clone(),
                                                audited_checkpoints: Vec::new(),
                                                ..Default::default()
                                            },
                                        );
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
                    AgentToolResult {
                        tool: "generate_blog_post".to_string(),
                        status: "ok".to_string(),
                        title: title.clone(),
                        detail: if let Some(ref u) = pub_url {
                            format!("자동 발행 완료 ({})", u)
                        } else if should_draft {
                            format!(
                                "{} 임시저장 완료 (이미지 {}장)",
                                agent.config.blog_platform,
                                saved_post.images.len()
                            )
                        } else {
                            format!(
                                "초안 생성 완료 (이미지 {}장 · 발행 승인 대기)",
                                saved_post.images.len()
                            )
                        },
                        post_id: Some(saved_post.id),
                        inbox_id: inb_id,
                        url: pub_url,
                        ..Default::default()
                    }
                }
                Err(err) => tool_msg("generate_blog_post", "error", "블로그 생성 실패", err),
            };
            drop(exec_guard);
            Ok(res)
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
                return Ok(tool_msg(
                    "generate_cardnews",
                    "warn",
                    "카드뉴스 생성 대기",
                    "다른 자동 작업이 실행 중입니다.",
                ));
            }
            let topic = args_obj
                .get("topic")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| trimmed_user_msg.to_string());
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
                            matches!(
                                *cand,
                                "info_card" | "swipe_comic" | "magazine_photo" | "checklist_tips"
                            )
                        })
                })
                .unwrap_or("info_card")
                .to_string();

            let eff_preset =
                scheduler::resolve_effective_preset(&presets, None, None, biz_now.as_ref());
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
                model: model.map(str::to_string),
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
            let res = match Box::pin(scheduler::generate_cardnews_for_job(
                app,
                &mut temp_run,
                agy_path,
                &topic,
                merged_inst,
                biz_now.as_ref(),
                &cn_job_cfg,
            ))
            .await
            {
                Ok(mut deck) => {
                    let mut qc_note = String::new();
                    if agent.config.cardnews_run_consistency_qc {
                        let ready_imgs = deck
                            .slides
                            .iter()
                            .filter(|s| {
                                s.image_path.as_deref().map(|p| !p.is_empty()).unwrap_or(false)
                            })
                            .count();
                        if ready_imgs >= 2 {
                            if let Ok(rep) = Box::pin(review_cardnews_consistency(
                                agy_path,
                                &deck,
                                model,
                                &env_check::cardnews_images_dir(),
                                &[],
                            ))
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
                            question: Some(
                                "SNS 업로드 후 URL을 등록하면 성과를 자동 추적합니다.".to_string(),
                            ),
                            created_at: now_i,
                            ..Default::default()
                        },
                    ) {
                        Some(new_iid)
                    } else {
                        None
                    };
                    let slide_imgs: Vec<String> = deck
                        .slides
                        .iter()
                        .filter_map(|s| s.image_path.clone())
                        .filter(|p| Path::new(p).is_file())
                        .take(4)
                        .collect();
                    actions_summary.push(format!("카드뉴스 제작: {}", deck.title));
                    AgentToolResult {
                        tool: "generate_cardnews".to_string(),
                        status: "ok".to_string(),
                        title: deck.title.clone(),
                        detail: format!("{}장 제작 완료{}", deck.slides.len(), qc_note),
                        deck_id: Some(deck.id),
                        inbox_id: inbox_opt,
                        image_paths: slide_imgs,
                        ..Default::default()
                    }
                }
                Err(err) => tool_msg("generate_cardnews", "error", "카드뉴스 제작 실패", err),
            };
            drop(exec_guard);
            Ok(res)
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
                return Ok(tool_msg(
                    "publish_blog_post",
                    "warn",
                    "블로그 업로드 대기",
                    "다른 자동 작업이 실행 중입니다.",
                ));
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
                        posts
                            .into_iter()
                            .find(|p| p.business_id.as_deref() == Some(bid.as_str()))
                    } else {
                        posts.into_iter().next()
                    }
                }
            })
            .await
            .unwrap_or(None);

            let Some(post) = post_opt else {
                drop(exec_guard);
                return Ok(tool_msg(
                    "publish_blog_post",
                    "warn",
                    "업로드할 글 없음",
                    "발행할 저장된 블로그 글을 찾지 못했습니다.",
                ));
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
            let res = match Box::pin(scheduler::publish_saved_post_for_job(
                app,
                &post,
                clean_opt(Some(&agent.business_id)).as_deref(),
                &up_cfg,
            ))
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
                                agent.tracked_posts.insert(
                                    0,
                                    TrackedContentItem {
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
                                    },
                                );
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
                    AgentToolResult {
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
                    }
                }
                Err(err) => AgentToolResult {
                    tool: "publish_blog_post".to_string(),
                    status: "error".to_string(),
                    title: "블로그 업로드 실패".to_string(),
                    detail: err,
                    post_id: Some(post.id),
                    ..Default::default()
                },
            };
            drop(exec_guard);
            Ok(res)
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
                return Ok(tool_msg(
                    "audit_performance",
                    "warn",
                    "성과 점검 대기",
                    "다른 자동 작업이 실행 중입니다.",
                ));
            }
            let force_all = args_obj
                .get("force_all")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            agent.updated_at = now_epoch_ms();
            *agent = save_agent_snapshot(app, agent.clone()).await?;
            let res = match Box::pin(run_due_audits_inner(app, agent_id, force_all)).await {
                Ok(sum) => {
                    *agent = load_agent_by_id(app, agent_id).await?;
                    let latest_aid = agent
                        .tracked_posts
                        .iter()
                        .filter_map(|t| t.last_audit_id.clone())
                        .next();
                    actions_summary.push(format!("성과 점검 {}건 완료", sum.audited_count));
                    AgentToolResult {
                        tool: "audit_performance".to_string(),
                        status: "ok".to_string(),
                        title: format!("성과 점검 {}건 완료", sum.audited_count),
                        detail: format!(
                            "개선 지침 {}건 자동 반영 · 새 인박스 {}건",
                            sum.applied_directives_count, sum.new_inbox_count
                        ),
                        audit_id: latest_aid,
                        ..Default::default()
                    }
                }
                Err(err) => tool_msg("audit_performance", "warn", "성과 점검 안내", err),
            };
            drop(exec_guard);
            Ok(res)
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
                    let biz_now = if bid.is_empty() {
                        None
                    } else {
                        load_businesses_from(&env_check::businesses_file_path())
                            .unwrap_or_default()
                            .into_iter()
                            .find(|b| b.id == bid)
                    };
                    (found, hist, biz_now)
                }
            })
            .await
            .unwrap_or((None, Vec::new(), None));

            let (Some(mut target_audit), hist, biz_now) = target_audit_opt else {
                return Ok(tool_msg(
                    "record_feedback",
                    "warn",
                    "피드백 대상 진단 없음",
                    "먼저 게시물 URL을 추적 등록하거나 성과 점검을 실행해 주세요.",
                ));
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

            match Box::pin(evaluate_quality_with_ai(
                agy_path,
                &target_audit,
                biz_now.as_ref(),
                &hist,
                model,
            ))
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

                    match saved_aud {
                        Ok(sa) => {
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
                            Ok(AgentToolResult {
                                tool: "record_feedback".to_string(),
                                status: "ok".to_string(),
                                title: format!("재진단 완료: {} ({}점)", diag.verdict_label, diag.score),
                                detail: diag.summary,
                                audit_id: Some(sa.id),
                                ..Default::default()
                            })
                        }
                        Err(e) => Ok(tool_msg("record_feedback", "error", "재진단 저장 실패", e)),
                    }
                }
                Err(err) => Ok(tool_msg("record_feedback", "error", "피드백 재진단 실패", err)),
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
                    if !agent.tracked_posts.iter().any(|t| {
                        t.url.trim().trim_end_matches('/').to_ascii_lowercase() == norm_u
                    }) {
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
                    Ok(AgentToolResult {
                        tool: "register_tracked_url".to_string(),
                        status: "ok".to_string(),
                        title: "외부 URL 추적 등록 완료".to_string(),
                        detail: validated.clone(),
                        url: Some(validated),
                        ..Default::default()
                    })
                }
                Err(err) => Ok(tool_msg("register_tracked_url", "error", "URL 등록 실패", err)),
            }
        }
        "add_quality_directive" => {
            let rule_text = args_obj
                .get("rule_text")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            if rule_text.is_empty() {
                return Ok(tool_msg(
                    "add_quality_directive",
                    "warn",
                    "지침 내용 비어 있음",
                    "추가할 지침 문구를 알려 주세요.",
                ));
            }
            let ch = normalize_channel(args_obj.get("channel").and_then(Value::as_str).unwrap_or("blog"))
                .to_string();
            let cat = normalize_category(
                args_obj.get("category").and_then(Value::as_str).unwrap_or("custom"),
            )
            .to_string();
            let reason = args_obj
                .get("reason")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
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
            Ok(tool_msg(
                "add_quality_directive",
                "ok",
                format!("개선 지침({}) 추가 완료", if ch == "sns" { "SNS" } else { "블로그" }),
                rule_text,
            ))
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
            Ok(AgentToolResult {
                tool: "schedule_next_run".to_string(),
                status: "ok".to_string(),
                title: "다음 실행 스케줄 예약 완료".to_string(),
                detail: agent.next_schedule_reason.clone(),
                next_run_at: Some(next_ts),
                ..Default::default()
            })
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
                return Ok(tool_msg(
                    "run_full_cycle",
                    "warn",
                    "풀 사이클 실행 대기",
                    "다른 자동 작업이 실행 중입니다.",
                ));
            }
            agent.updated_at = now_epoch_ms();
            *agent = save_agent_snapshot(app, agent.clone()).await?;
            let res = match Box::pin(execute_agent_cycle_inner(app, agent_id, None, true)).await {
                Ok(run) => {
                    *agent = load_agent_by_id(app, agent_id).await?;
                    if let Ok(mut g) = app.state::<AppState>().running_agent_id.lock() {
                        *g = Some(agent_id.to_string());
                    }
                    actions_summary.push(format!("풀 사이클 완료: {}", run.summary));
                    AgentToolResult {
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
                    }
                }
                Err(err) => {
                    if let Ok(mut g) = app.state::<AppState>().running_agent_id.lock() {
                        *g = Some(agent_id.to_string());
                    }
                    tool_msg("run_full_cycle", "error", "풀 사이클 실행 실패", err)
                }
            };
            drop(exec_guard);
            Ok(res)
        }
        "generate_images" => {
            emit_agent_progress(
                app,
                agent_id,
                "images",
                pct,
                "AI 이미지를 생성하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_generate_images(
                app,
                agy_path,
                args_obj,
                trimmed_user_msg,
                actions_summary,
            ))
            .await
        }
        "manage_posts" => {
            emit_agent_progress(
                app,
                agent_id,
                "tool",
                pct,
                "블로그 글을 조회·관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_posts(app, agent, args_obj, actions_summary)).await
        }
        "manage_cardnews" => {
            emit_agent_progress(
                app,
                agent_id,
                "produce_cardnews",
                pct,
                "카드뉴스를 조회·관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_cardnews(
                app,
                agent,
                agy_path,
                model,
                args_obj,
                actions_summary,
            ))
            .await
        }
        "manage_scheduler" => {
            emit_agent_progress(
                app,
                agent_id,
                "scheduler",
                pct,
                "스케줄러 작업을 관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_scheduler(app, agent, args_obj, actions_summary)).await
        }
        "manage_businesses" => {
            emit_agent_progress(
                app,
                agent_id,
                "tool",
                pct,
                "업체 정보를 관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_businesses(app, agent, args_obj, actions_summary)).await
        }
        "manage_presets" => {
            emit_agent_progress(
                app,
                agent_id,
                "tool",
                pct,
                "작성 지침 프리셋을 관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_presets(app, agent, args_obj, actions_summary)).await
        }
        "manage_trends" => {
            emit_agent_progress(
                app,
                agent_id,
                "trend",
                pct,
                "트렌드 리포트를 조회·연결하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_trends(app, agent, args_obj, actions_summary)).await
        }
        "manage_quality" => {
            emit_agent_progress(
                app,
                agent_id,
                "observe",
                pct,
                "품질 진단·지침을 조회·관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_quality(app, agent, args_obj, actions_summary)).await
        }
        "manage_app_settings" => {
            emit_agent_progress(
                app,
                agent_id,
                "tool",
                pct,
                "앱 설정 및 연동 상태를 확인하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_app_settings(app, agent, args_obj, actions_summary)).await
        }
        "navigate_app" => Ok(tool_navigate_app(app, args_obj, actions_summary)),
        "browse_url" => {
            emit_agent_progress(
                app,
                agent_id,
                "browse",
                pct,
                "내장 브라우저로 웹페이지를 읽는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_browse_url(app, agent, args_obj, actions_summary)).await
        }
        "generate_shorts" => {
            emit_agent_progress(
                app,
                agent_id,
                "produce_shorts",
                pct,
                "쇼츠 영상(Kie.ai) 기획 및 생성 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_generate_shorts(
                app,
                agent,
                agy_path,
                model,
                clean_attached,
                args_obj,
                actions_summary,
            ))
            .await
        }
        "manage_shorts" => {
            emit_agent_progress(
                app,
                agent_id,
                "tool",
                pct,
                "쇼츠 영상 보관함을 조회·관리하는 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_manage_shorts(app, agent, args_obj, actions_summary)).await
        }
        "publish_cardnews" => {
            emit_agent_progress(
                app,
                agent_id,
                "publish_cardnews",
                pct,
                "SNS(인스타그램·페이스북·쓰레드)에 카드뉴스 업로드 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_publish_cardnews(app, agent, args_obj, actions_summary)).await
        }
        "publish_shorts" => {
            emit_agent_progress(
                app,
                agent_id,
                "publish_shorts",
                pct,
                "유튜브·틱톡·인스타그램·쓰레드·네이버TV에 쇼츠 영상 업로드 중...",
                "",
                &mut dummy_ctx,
            )
            .await;
            Box::pin(tool_publish_shorts(app, agent, args_obj, actions_summary)).await
        }
        other => Ok(tool_msg(
            other,
            "warn",
            format!("알 수 없는 도구 요청: {}", other),
            "지원되지 않는 도구 이름입니다.",
        )),
    }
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

    let user_msg = AgentMessage {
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
    };

    let mut conv_log = tokio::task::spawn_blocking({
        let aid = agent_id.to_string();
        let existing_store_msgs = agent.messages.clone();
        move || {
            let hist_path = env_check::agent_history_file_path(&aid);
            let mut log = load_agent_history_from(&hist_path, &aid)?;
            if log.messages.is_empty() && !existing_store_msgs.is_empty() {
                log.messages = existing_store_msgs;
            }
            Ok::<_, String>(log)
        }
    })
    .await
    .map_err(|e| format!("대화 기록 로드 실패: {}", e))??;

    conv_log.messages.push(user_msg.clone());
    agent.messages.push(user_msg);
    agent.updated_at = user_msg_ts;
    agent = save_agent_snapshot(app, agent).await?;
    let _ = app.emit("agent-store-updated", agent_id);

    emit_agent_progress(
        app,
        agent_id,
        "chat",
        8,
        "에이전트가 요청과 전체 앱 상태를 분석하고 있습니다...",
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
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;

    let (biz_opt, audits, latest_trend, app_ctx) = tokio::task::spawn_blocking({
        let biz_id = agent.business_id.clone();
        move || {
            let ctx = load_global_app_context_sync(&biz_id);
            let biz = if biz_id.is_empty() {
                None
            } else {
                ctx.businesses.iter().find(|b| b.id == biz_id).cloned()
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
            let tr = ctx.recent_trends.first().cloned();
            (biz, audits, tr, ctx)
        }
    })
    .await
    .map_err(|e| format!("대화 컨텍스트 로드 실패: {}", e))?;

    let model = scheduler::resolve_scheduler_text_model(agent.config.text_model.as_deref());
    let mut actions_summary: Vec<String> = Vec::new();
    let mut tool_results: Vec<AgentToolResult> = Vec::new();
    let mut final_parsed = AgentChatReply {
        done: true,
        ..Default::default()
    };
    let mut empty_tool_retry_note = false;

    for step in 0..MAX_REACT_STEPS {
        if step > 0 {
            let reflect_pct = (25 + step * 18).min(88) as u8;
            emit_agent_progress(
                app,
                agent_id,
                "reflect",
                reflect_pct,
                &format!("실행 결과를 검토하고 다음 단계를 판단 중 ({}/{})...", step + 1, MAX_REACT_STEPS),
                "",
                &mut dummy_ctx,
            )
            .await;
        }

        let prompt = if step == 0 {
            let prior_history = &conv_log.messages[..conv_log.messages.len().saturating_sub(1)];
            build_chat_prompt(
                &agent,
                biz_opt.as_ref(),
                &audits,
                latest_trend.as_ref(),
                &clean_attached,
                &app_ctx.recent_posts,
                &app_ctx.recent_decks,
                &conv_log.rolling_summary,
                prior_history,
                &app_ctx,
                trimmed,
            )
        } else {
            let mut p =
                build_react_followup_prompt(&agent, trimmed, step, MAX_REACT_STEPS, &tool_results);
            if empty_tool_retry_note {
                p.push_str("\n[주의] 직전 응답의 `tool_calls`가 비어 있어 실제 도구가 실행되지 않았습니다. 아직 확인·실행이 필요하면 반드시 `{\"tool\": \"도구명\", \"args\": {...}}` 형식으로 호출하고, 바로 답할 수 있으면 `\"done\": true`로 최종 답변을 작성하세요.\n");
                empty_tool_retry_note = false;
            }
            p
        };

        let stdout = Box::pin(run_ai_prompt(
            &agy_path,
            &prompt,
            model.as_deref(),
            &std::env::temp_dir(),
            AGY_AGENT_TIMEOUT_SECS,
            "TIMEOUT|에이전트 대화 응답 시간이 초과되었습니다 (140초).",
            false,
        ))
        .await?;
        let parsed = parse_chat_reply_json(&stdout)?;

        if let Some(d_obj) = apply_chat_reply_mutations(&mut agent, &parsed, &mut actions_summary) {
            let _ = tokio::task::spawn_blocking(move || {
                upsert_directive_in(&env_check::quality_store_file_path(), d_obj)
            })
            .await;
            let _ = app.emit("quality-store-updated", "");
        }

        final_parsed.reply = parsed.reply.clone();
        if !parsed.suggested_followups.is_empty() {
            final_parsed.suggested_followups = parsed.suggested_followups.clone();
        }
        final_parsed.suggest_run_now |= parsed.suggest_run_now;
        final_parsed.add_pending_request = parsed.add_pending_request.clone().or(final_parsed.add_pending_request);
        final_parsed.update_goal = parsed.update_goal.clone().or(final_parsed.update_goal);

        if parsed.tool_calls.is_empty() {
            if !parsed.done && step + 1 < MAX_REACT_STEPS && tool_results.len() < MAX_TOTAL_TOOLS {
                empty_tool_retry_note = true;
                continue;
            }
            final_parsed.done = true;
            break;
        }
        if tool_results.len() >= MAX_TOTAL_TOOLS {
            final_parsed.done = true;
            break;
        }

        let remaining_budget = MAX_TOTAL_TOOLS - tool_results.len();
        let batch: Vec<AgentToolCall> = parsed.tool_calls.iter().take(remaining_budget).cloned().collect();
        let batch_len = batch.len().max(1);
        let mut had_issue = false;
        let mut had_inspection = false;

        for (t_idx, tc) in batch.iter().enumerate() {
            let base_pct = 18 + step * 16;
            let pct = (base_pct + (((t_idx + 1) * 55) / batch_len)).min(92) as u8;
            if is_inspection_only_tool(tc) {
                had_inspection = true;
            }
            let res = Box::pin(dispatch_agent_tool(
                app,
                agent_id,
                &mut agent,
                tc,
                pct,
                &agy_path,
                model.as_deref(),
                &clean_attached,
                trimmed,
                &mut actions_summary,
            ))
            .await?;
            if res.status == "error" || res.status == "warn" {
                had_issue = true;
            }
            tool_results.push(res);
        }

        let should_continue = (!parsed.done || had_issue || had_inspection)
            && step + 1 < MAX_REACT_STEPS
            && tool_results.len() < MAX_TOTAL_TOOLS;
        if !should_continue {
            final_parsed.done = true;
            break;
        }
    }

    let final_ts = now_epoch_ms();
    let assistant_msg = AgentMessage {
        id: format!("msg_a_{}", final_ts),
        role: "agent".to_string(),
        text: final_parsed.reply.clone(),
        actions_summary,
        attached_images: Vec::new(),
        tool_results,
        suggested_followups: final_parsed.suggested_followups.clone(),
        created_at: final_ts,
    };

    conv_log.messages.push(assistant_msg);
    compact_conversation_log(&mut conv_log, MAX_HISTORY_MESSAGES);
    conv_log.updated_at = final_ts;

    let recent_for_store: Vec<AgentMessage> = if conv_log.messages.len() > MAX_AGENT_MESSAGES {
        conv_log.messages[conv_log.messages.len() - MAX_AGENT_MESSAGES..].to_vec()
    } else {
        conv_log.messages.clone()
    };

    tokio::task::spawn_blocking({
        let aid = agent_id.to_string();
        let log_to_save = conv_log;
        move || save_agent_history_to(&env_check::agent_history_file_path(&aid), &log_to_save)
    })
    .await
    .map_err(|e| format!("대화 기록 저장 작업 실패: {}", e))??;

    agent.messages = recent_for_store;
    agent.updated_at = final_ts;

    let saved = save_agent_snapshot(app, agent).await?;
    let _ = sync_agent_with_scheduler(app, &saved).await;
    let _ = app.emit("agent-store-updated", agent_id);
    _run_guard.finish();
    Ok((saved, final_parsed))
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

    #[test]
    fn chat_and_dispatch_futures_stay_small_for_tokio_stack() {
        fn future_bytes<F: std::future::Future>(f: impl FnOnce() -> F) -> usize {
            let _ = f;
            std::mem::size_of::<F>()
        }

        #[allow(unreachable_code)]
        let chat_bytes = future_bytes(|| {
            let app: &tauri::AppHandle = unreachable!();
            chat_with_agent(app, "ag_1", "hello", &[])
        });
        #[allow(unreachable_code)]
        let dispatch_bytes = future_bytes(|| {
            let app: &tauri::AppHandle = unreachable!();
            let ag: &mut ContentAgent = unreachable!();
            let tc: &AgentToolCall = unreachable!();
            let sum: &mut Vec<String> = unreachable!();
            dispatch_agent_tool(app, "ag_1", ag, tc, 50, "agy", None, &[], "hi", sum)
        });
        assert!(
            chat_bytes < 16 * 1024,
            "chat_with_agent future too large for Tokio stack: {} bytes",
            chat_bytes
        );
        assert!(
            dispatch_bytes < 16 * 1024,
            "dispatch_agent_tool future too large for Tokio stack: {} bytes",
            dispatch_bytes
        );
    }

    #[test]
    fn conversation_log_persists_and_compacts_rolling_summary() {
        let dir = std::env::temp_dir().join(format!("bp_agent_hist_{}", now_epoch_ms()));
        let path = dir.join("ag_hist.json");

        let empty = load_agent_history_from(&path, "ag_hist").unwrap();
        assert_eq!(empty.agent_id, "ag_hist");
        assert!(empty.messages.is_empty());

        let mut log = empty;
        for i in 0..8 {
            log.messages.push(AgentMessage {
                id: format!("m_{}", i),
                role: if i % 2 == 0 { "user" } else { "agent" }.to_string(),
                text: format!("대화 메시지 번호 {} — 매장 신메뉴 홍보 테스트", i),
                actions_summary: if i % 2 == 1 {
                    vec![format!("글 생성 #{}", i)]
                } else {
                    Vec::new()
                },
                tool_results: if i % 2 == 1 {
                    vec![AgentToolResult {
                        tool: "generate_blog_post".to_string(),
                        status: "ok".to_string(),
                        title: format!("신메뉴 소개 {}", i),
                        post_id: Some(format!("post_{}", i)),
                        ..Default::default()
                    }]
                } else {
                    Vec::new()
                },
                created_at: 1000 + i as i64,
                ..Default::default()
            });
        }

        compact_conversation_log(&mut log, 4);
        assert_eq!(log.messages.len(), 4);
        assert_eq!(log.archived_count, 4);
        assert!(log.rolling_summary.contains("신메뉴 홍보"));
        assert!(log.rolling_summary.contains("post=post_1"));

        save_agent_history_to(&path, &log).unwrap();
        let reloaded = load_agent_history_from(&path, "ag_hist").unwrap();
        assert_eq!(reloaded.archived_count, 4);
        assert_eq!(reloaded.messages.len(), 4);
        assert_eq!(reloaded.rolling_summary, log.rolling_summary);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_chat_prompt_preserves_long_history_tool_ids_and_omits_secrets() {
        let agent = ContentAgent {
            id: "ag_p".to_string(),
            name: "테스트 에이전트".to_string(),
            ..Default::default()
        };
        let long_marker = "LONG_MEMORY_TOKEN_9876543210";
        let long_text = format!("{} {}", "가나다라마바사아자차카타파하 ".repeat(35), long_marker);
        let history = vec![AgentMessage {
            id: "m_long".to_string(),
            role: "agent".to_string(),
            text: long_text,
            actions_summary: vec!["이미지 생성".to_string()],
            tool_results: vec![AgentToolResult {
                tool: "generate_images".to_string(),
                status: "ok".to_string(),
                title: "매장 전경".to_string(),
                post_id: Some("post_777".to_string()),
                image_paths: vec!["/tmp/a.png".to_string()],
                ..Default::default()
            }],
            created_at: 1000,
            ..Default::default()
        }];
        let ctx = GlobalAppContext {
            scheduler_enabled: true,
            image_provider: "deapi".to_string(),
            has_deapi_key: true,
            has_kie_key: false,
            has_naver_keys: true,
            ..Default::default()
        };

        let prompt = build_chat_prompt(
            &agent,
            None,
            &[],
            None,
            &[],
            &[],
            &[],
            "- 이전 대화 요약: 연남 카페 런칭 준비",
            &history,
            &ctx,
            "방금 만든 이미지를 확인해줘",
        );

        assert!(prompt.contains("[누적 대화 요약]"));
        assert!(prompt.contains("연남 카페 런칭 준비"));
        assert!(prompt.contains(long_marker));
        assert!(prompt.contains("post_id=post_777"));
        assert!(prompt.contains("generate_images"));
        assert!(prompt.contains("manage_scheduler"));
        assert!(prompt.contains("navigate_app"));
        assert!(prompt.contains("deAPI키=연동됨"));
    }

    #[test]
    fn react_followup_prompt_and_done_flag_parse_correctly() {
        let agent = ContentAgent {
            id: "ag_r".to_string(),
            name: "리액트 테스트".to_string(),
            ..Default::default()
        };
        let obs = vec![AgentToolResult {
            tool: "manage_posts".to_string(),
            status: "ok".to_string(),
            title: "블로그 글 1건 조회".to_string(),
            detail: "id=post_99 | \"가을 신메뉴\"".to_string(),
            post_id: Some("post_99".to_string()),
            ..Default::default()
        }];
        let followup = build_react_followup_prompt(&agent, "최근 글 발행해줘", 1, MAX_REACT_STEPS, &obs);
        assert!(followup.contains("완료 단계 1/4"));
        assert!(followup.contains("post_id=post_99"));

        let parsed_continue = parse_chat_reply_json(
            r#"{"reply":"목록을 확인했습니다.","tool_calls":[{"tool":"publish_blog_post","args":{"post_id":"post_99"}}],"done":false}"#,
        )
        .unwrap();
        assert!(!parsed_continue.done);
        assert_eq!(parsed_continue.tool_calls.len(), 1);

        let parsed_done_default = parse_chat_reply_json(r#"{"reply":"완료했습니다.","tool_calls":[]}"#).unwrap();
        assert!(parsed_done_default.done);
    }

    #[test]
    fn extract_urls_and_strict_tool_prompt_guardrails_work() {
        let urls = extract_urls_from_text(
            "이 글 (https://blog.naver.com/test/123), 그리고 https://example.com/info! 확인해줘",
        );
        assert_eq!(
            urls,
            vec![
                "https://blog.naver.com/test/123".to_string(),
                "https://example.com/info".to_string(),
            ]
        );

        let agent = ContentAgent {
            id: "ag_u".to_string(),
            name: "URL 테스트".to_string(),
            ..Default::default()
        };
        let prompt = build_chat_prompt(
            &agent,
            None,
            &[],
            None,
            &[],
            &[],
            &[],
            "",
            &[],
            &GlobalAppContext::default(),
            "https://example.com/info 요약해줘",
        );
        assert!(prompt.contains("[메시지에서 감지된 URL]"));
        assert!(prompt.contains("browse_url"));
        assert!(prompt.contains("\"tool_calls\": []"));
        assert!(prompt.contains("절대 호출하지 마세요"));

        let cleaned = parse_chat_reply_json(
            r#"{"reply":"확인할게요.","tool_calls":[{"tool":"도구명","args":{}},{"tool":"browse_url","args":{"url":"https://example.com"}},{"tool":"BROWSE_URL","args":{"url":"https://example.com"}}],"done":false}"#,
        )
        .unwrap();
        assert_eq!(cleaned.tool_calls.len(), 1);
        assert_eq!(cleaned.tool_calls[0].tool, "browse_url");
    }

    #[test]
    fn classify_webpage_extract_reports_ok_and_failure_reasons() {
        let ok = classify_webpage_extract(
            "https://example.com/post",
            &WebpageExtractRaw {
                final_url: "https://example.com/post".to_string(),
                title: "가을 카페 추천".to_string(),
                meta_desc: "연남동 디저트 모음".to_string(),
                headings: vec!["대표 메뉴".to_string()],
                text: "따뜻한 라떼와 말차 케이크가 유명한 매장입니다.".to_string(),
                image_urls: vec!["https://example.com/img/cake.jpg".to_string()],
            },
        );
        assert_eq!(ok.status, "ok");
        assert!(ok.detail.contains("대표 메뉴"));
        assert!(ok.detail.contains("말차 케이크"));
        assert!(ok.detail.contains("https://example.com/img/cake.jpg"));

        let net_err = classify_webpage_extract(
            "https://bad.invalid",
            &WebpageExtractRaw {
                final_url: "chrome-error://chromewebdata/".to_string(),
                title: String::new(),
                meta_desc: String::new(),
                headings: vec![],
                text: "ERR_NAME_NOT_RESOLVED".to_string(),
                image_urls: vec![],
            },
        );
        assert_eq!(net_err.status, "error");
        assert!(net_err.detail.contains("접속하지 못했습니다"));

        let login = classify_webpage_extract(
            "https://nid.naver.com/private",
            &WebpageExtractRaw {
                final_url: "https://nid.naver.com/nidlogin.login".to_string(),
                title: "네이버 로그인".to_string(),
                meta_desc: String::new(),
                headings: vec![],
                text: "아이디 비밀번호 로그인".to_string(),
                image_urls: vec![],
            },
        );
        assert_eq!(login.status, "warn");
        assert!(login.detail.contains("로그인"));

        let blocked = classify_webpage_extract(
            "https://example.com/secret",
            &WebpageExtractRaw {
                final_url: "https://example.com/secret".to_string(),
                title: "403 Forbidden".to_string(),
                meta_desc: String::new(),
                headings: vec![],
                text: "Access Denied".to_string(),
                image_urls: vec![],
            },
        );
        assert_eq!(blocked.status, "warn");
        assert!(blocked.detail.contains("차단"));

        let akamai = classify_webpage_extract(
            "https://www.coupang.com/vp/products/9055272564",
            &WebpageExtractRaw {
                final_url: "https://www.coupang.com/vp/products/9055272564".to_string(),
                title: "Access Denied".to_string(),
                meta_desc: String::new(),
                headings: vec![],
                text: "You don't have permission to access this server. Reference #18.12345".to_string(),
                image_urls: vec![],
            },
        );
        assert_eq!(akamai.status, "warn");
        assert!(akamai.detail.contains("차단"));

        let empty = classify_webpage_extract(
            "https://example.com/blank",
            &WebpageExtractRaw {
                final_url: "https://example.com/blank".to_string(),
                title: String::new(),
                meta_desc: String::new(),
                headings: vec![],
                text: String::new(),
                image_urls: vec![],
            },
        );
        assert_eq!(empty.status, "warn");
        assert!(empty.detail.contains("추출하지 못했습니다"));
    }

    #[test]
    fn parse_chat_reply_json_accepts_name_arguments_and_function_aliases() {
        let agy_style = r#"{
          "reply": "쿠팡 제품 링크를 먼저 확인할게요.",
          "tool_calls": [
            {"name": "browse_url", "arguments": {"url": "https://www.coupang.com/vp/products/9055272564"}}
          ],
          "done": false
        }"#;
        let p1 = parse_chat_reply_json(agy_style).unwrap();
        assert_eq!(p1.tool_calls.len(), 1);
        assert_eq!(p1.tool_calls[0].tool, "browse_url");
        assert_eq!(
            p1.tool_calls[0].args["url"],
            "https://www.coupang.com/vp/products/9055272564"
        );
        assert!(!p1.done);

        let openai_style = r#"{
          "reply": "확인 중",
          "tool_calls": [
            {"function": {"name": "manage_posts", "arguments": "{\"action\":\"list\"}"}}
          ],
          "done": false
        }"#;
        let p2 = parse_chat_reply_json(openai_style).unwrap();
        assert_eq!(p2.tool_calls.len(), 1);
        assert_eq!(p2.tool_calls[0].tool, "manage_posts");
        assert_eq!(p2.tool_calls[0].args["action"], "list");

        let string_args = r#"{
          "reply": "조회",
          "tool_calls": [
            {"tool_name": "browse_url", "args": "{\"url\":\"https://example.com\"}"}
          ]
        }"#;
        let p3 = parse_chat_reply_json(string_args).unwrap();
        assert_eq!(p3.tool_calls.len(), 1);
        assert_eq!(p3.tool_calls[0].tool, "browse_url");
        assert_eq!(p3.tool_calls[0].args["url"], "https://example.com");
    }
}

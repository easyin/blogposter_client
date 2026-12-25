use crate::business::{self, BusinessProfile};
use crate::cardnews::{
    self, CardNewsDeck, GenerateCardSlidesRequest, PlanCardNewsRequest, StyleBible,
};
use crate::env_check;
use crate::gemini::{self, BusinessContext, BusinessContextImage, GenerateRequest};
use crate::image_fetch;
use crate::image_gen::{self, ImagePromptInput};
use crate::platforms::{self, Post, PublishMode, PublishOptions, Visibility};
use crate::{
    load_posts_from, load_presets_from, record_post_upload_in, upsert_post_in, AppState,
    InstructionPreset, SavedPost, UploadRecord,
};
use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, NaiveTime, TimeZone};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};

const OVERDUE_GRACE_MS: i64 = 30 * 60 * 1000;
const UPCOMING_NOTIFY_WINDOW_MS: i64 = 10 * 60 * 1000;
const MAX_LOGS: usize = 100;
pub const DEFAULT_SCHEDULER_TEXT_MODEL: &str = "gemini-helium-low";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleActionKind {
    GenerateBlog,
    GenerateCardnews,
    GenerateAndUploadBlog,
    UploadConfirmedBlog,
    AnalyzeTrend,
    RunContentAgent,
    GenerateShorts,
    GenerateAndUploadCardnews,
    UploadConfirmedCardnews,
    GenerateAndUploadShorts,
    UploadConfirmedShorts,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CadenceKind {
    Weekdays,
    IntervalDays,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TimeWindowKind {
    Fixed,
    RandomRange,
}

fn default_weekdays() -> Vec<u8> {
    vec![1, 2, 3, 4, 5]
}

fn default_interval_days() -> u32 {
    1
}

fn default_fixed_time() -> String {
    "09:00".to_string()
}

fn default_range_start() -> String {
    "09:00".to_string()
}

fn default_range_end() -> String {
    "18:00".to_string()
}

fn default_true() -> bool {
    true
}

fn default_ref_mode() -> String {
    "auto".to_string()
}

fn default_cn_mode() -> String {
    "info_card".to_string()
}

fn default_cn_spec() -> String {
    "ig_4_5".to_string()
}

fn default_cn_slides() -> usize {
    6
}

fn default_cn_layout() -> String {
    "single".to_string()
}

fn default_platform() -> String {
    "naver".to_string()
}

fn default_publish_mode() -> PublishMode {
    PublishMode::Draft
}

fn default_trend_range() -> String {
    "3m".to_string()
}

fn default_trend_geo() -> String {
    "KR".to_string()
}

fn default_trend_format_filter() -> String {
    "all".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrendJobConfig {
    #[serde(default)]
    pub enabled_before_gen: bool,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub manual_keywords: Vec<String>,
    #[serde(default = "default_trend_range")]
    pub range: String,
    #[serde(default = "default_trend_geo")]
    pub geo: String,
    #[serde(default = "default_trend_format_filter")]
    pub format_filter: String,
    #[serde(default = "default_true")]
    pub include_trend_context: bool,
    #[serde(default)]
    pub model: Option<String>,
}

impl Default for TrendJobConfig {
    fn default() -> Self {
        Self {
            enabled_before_gen: false,
            prompt: String::new(),
            manual_keywords: Vec::new(),
            range: default_trend_range(),
            geo: default_trend_geo(),
            format_filter: default_trend_format_filter(),
            include_trend_context: true,
            model: None,
        }
    }
}

fn default_visibility() -> Visibility {
    Visibility::Public
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleTiming {
    pub cadence: CadenceKind,
    #[serde(default = "default_weekdays")]
    pub weekdays: Vec<u8>,
    #[serde(default = "default_interval_days")]
    pub interval_days: u32,
    pub time_mode: TimeWindowKind,
    #[serde(default = "default_fixed_time")]
    pub fixed_time: String,
    #[serde(default = "default_range_start")]
    pub range_start: String,
    #[serde(default = "default_range_end")]
    pub range_end: String,
}

impl Default for ScheduleTiming {
    fn default() -> Self {
        Self {
            cadence: CadenceKind::Weekdays,
            weekdays: default_weekdays(),
            interval_days: default_interval_days(),
            time_mode: TimeWindowKind::Fixed,
            fixed_time: default_fixed_time(),
            range_start: default_range_start(),
            range_end: default_range_end(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleQueueItem {
    pub id: String,
    pub topic: String,
    #[serde(default)]
    pub custom_prompt: String,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub completed_at: Option<i64>,
    #[serde(default)]
    pub last_result: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlogJobConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub auto_image_count: usize,
    #[serde(default)]
    pub auto_image_dynamic: bool,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default = "default_ref_mode")]
    pub image_ref_mode: String,
    #[serde(default)]
    pub auto_confirm: bool,
}

impl Default for BlogJobConfig {
    fn default() -> Self {
        Self {
            model: None,
            auto_image_count: 6,
            auto_image_dynamic: true,
            image_provider: None,
            image_model: None,
            image_ref_mode: default_ref_mode(),
            auto_confirm: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CardNewsJobConfig {
    #[serde(default = "default_cn_mode")]
    pub mode_id: String,
    #[serde(default = "default_cn_spec")]
    pub spec_id: String,
    #[serde(default = "default_cn_slides")]
    pub slide_count: usize,
    #[serde(default = "default_cn_layout")]
    pub layout_mode: String,
    #[serde(default = "default_true")]
    pub enrich_story: bool,
    #[serde(default = "default_true")]
    pub generate_images: bool,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

impl Default for CardNewsJobConfig {
    fn default() -> Self {
        Self {
            mode_id: default_cn_mode(),
            spec_id: default_cn_spec(),
            slide_count: default_cn_slides(),
            layout_mode: default_cn_layout(),
            enrich_story: true,
            generate_images: true,
            image_provider: None,
            image_model: None,
            model: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UploadJobConfig {
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub blog_url: Option<String>,
    #[serde(default)]
    pub blog_name: Option<String>,
    #[serde(default = "default_publish_mode")]
    pub mode: PublishMode,
    #[serde(default = "default_visibility")]
    pub visibility: Visibility,
    #[serde(default)]
    pub category: Option<String>,
}

impl Default for UploadJobConfig {
    fn default() -> Self {
        Self {
            platform: default_platform(),
            profile_id: None,
            blog_url: None,
            blog_name: None,
            mode: default_publish_mode(),
            visibility: default_visibility(),
            category: None,
        }
    }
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

fn default_sns_platforms() -> Vec<String> {
    vec!["instagram".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortsJobConfig {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_shorts_aspect_ratio")]
    pub aspect_ratio: String,
    #[serde(default = "default_shorts_resolution")]
    pub resolution: String,
    #[serde(default = "default_shorts_duration")]
    pub duration_sec: u32,
    #[serde(default = "default_shorts_scenes")]
    pub scene_count: usize,
    #[serde(default = "default_true")]
    pub with_audio: bool,
    #[serde(default)]
    pub text_model: Option<String>,
}

impl Default for ShortsJobConfig {
    fn default() -> Self {
        Self {
            model: Some(crate::shorts::DEFAULT_SHORTS_MODEL.to_string()),
            aspect_ratio: default_shorts_aspect_ratio(),
            resolution: default_shorts_resolution(),
            duration_sec: default_shorts_duration(),
            scene_count: default_shorts_scenes(),
            with_audio: true,
            text_model: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnsUploadJobConfig {
    #[serde(default = "default_sns_platforms")]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub profile_ids: HashMap<String, String>,
    #[serde(default)]
    pub facebook_page_url: Option<String>,
    #[serde(default)]
    pub targets: Vec<platforms::sns::SnsUploadTarget>,
}

impl SnsUploadJobConfig {
    pub fn resolve_targets(&self) -> Vec<platforms::sns::SnsUploadTarget> {
        if !self.targets.is_empty() {
            return self.targets.clone();
        }
        platforms::sns::normalize_sns_platforms_list(&self.platforms)
            .into_iter()
            .map(|plat| {
                let prof = self
                    .profile_ids
                    .get(&plat)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .or_else(|| clean_opt(self.profile_id.as_deref()));
                platforms::sns::SnsUploadTarget {
                    target_url: if plat == "facebook" {
                        clean_opt(self.facebook_page_url.as_deref())
                    } else {
                        None
                    },
                    platform: plat,
                    profile_id: prof,
                    visibility: None,
                }
            })
            .collect()
    }
}

impl Default for SnsUploadJobConfig {
    fn default() -> Self {
        Self {
            platforms: default_sns_platforms(),
            profile_id: None,
            profile_ids: HashMap::new(),
            facebook_page_url: None,
            targets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VideoUploadJobConfig {
    #[serde(default)]
    pub targets: Vec<platforms::sns::SnsUploadTarget>,
}

impl VideoUploadJobConfig {
    pub fn resolve_targets(&self) -> Vec<platforms::sns::SnsUploadTarget> {
        let norm = platforms::video_sns::normalize_video_targets(&self.targets);
        if norm.is_empty() {
            vec![platforms::sns::SnsUploadTarget {
                platform: "youtube".to_string(),
                profile_id: None,
                target_url: None,
                visibility: Some("public".to_string()),
            }]
        } else {
            norm
        }
    }
}

impl Default for VideoUploadJobConfig {
    fn default() -> Self {
        Self {
            targets: vec![platforms::sns::SnsUploadTarget {
                platform: "youtube".to_string(),
                profile_id: None,
                target_url: None,
                visibility: Some("public".to_string()),
            }],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScheduleJob {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub action: ScheduleActionKind,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub preset_id: Option<String>,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub custom_prompt: String,
    #[serde(default)]
    pub use_queue: bool,
    #[serde(default)]
    pub queue_loop: bool,
    #[serde(default)]
    pub queue: Vec<ScheduleQueueItem>,
    #[serde(default)]
    pub blog_config: BlogJobConfig,
    #[serde(default)]
    pub cardnews_config: CardNewsJobConfig,
    #[serde(default)]
    pub upload_config: UploadJobConfig,
    #[serde(default)]
    pub trend_config: TrendJobConfig,
    #[serde(default)]
    pub shorts_config: ShortsJobConfig,
    #[serde(default)]
    pub sns_upload_config: SnsUploadJobConfig,
    #[serde(default)]
    pub video_upload_config: VideoUploadJobConfig,
    #[serde(default)]
    pub timing: ScheduleTiming,
    #[serde(default)]
    pub graph: Option<serde_json::Value>,
    #[serde(default)]
    pub trend_report_id: Option<String>,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub next_run_at: Option<i64>,
    #[serde(default)]
    pub last_run_at: Option<i64>,
    #[serde(default)]
    pub last_status: Option<String>,
    #[serde(default)]
    pub last_message: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleRunLog {
    pub id: String,
    pub job_id: String,
    pub job_name: String,
    pub action: ScheduleActionKind,
    pub status: String,
    pub message: String,
    pub started_at: i64,
    pub finished_at: i64,
    #[serde(default)]
    pub post_id: Option<String>,
    #[serde(default)]
    pub deck_id: Option<String>,
    #[serde(default)]
    pub post_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SchedulerStore {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub jobs: Vec<ScheduleJob>,
    #[serde(default)]
    pub logs: Vec<ScheduleRunLog>,
}

impl Default for SchedulerStore {
    fn default() -> Self {
        Self {
            enabled: true,
            minimize_to_tray: true,
            jobs: Vec::new(),
            logs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunningJobInfo {
    pub job_id: String,
    pub job_name: String,
    pub action: ScheduleActionKind,
    pub stage: String,
    pub pct: u8,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub post_id: Option<String>,
    pub started_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchedulerProgressEvent {
    pub job_id: String,
    pub job_name: String,
    pub action: ScheduleActionKind,
    pub stage: String,
    pub pct: u8,
    pub topic: Option<String>,
    pub title: Option<String>,
    pub business_id: Option<String>,
    pub post_id: Option<String>,
    pub started_at: i64,
    pub finished: bool,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SchedulerStatusSnapshot {
    pub store: SchedulerStore,
    pub running_job_id: Option<String>,
    pub running_job: Option<RunningJobInfo>,
}

fn build_progress_event(
    info: &RunningJobInfo,
    finished: bool,
    status: Option<String>,
) -> SchedulerProgressEvent {
    SchedulerProgressEvent {
        job_id: info.job_id.clone(),
        job_name: info.job_name.clone(),
        action: info.action,
        stage: info.stage.clone(),
        pct: info.pct,
        topic: info.topic.clone(),
        title: info.title.clone(),
        business_id: info.business_id.clone(),
        post_id: info.post_id.clone(),
        started_at: info.started_at,
        finished,
        status,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingScheduleNotice {
    pub job_id: String,
    pub job_name: String,
    pub due_ms: i64,
    pub remaining_minutes: i64,
}

pub fn collect_upcoming_notifications(
    store: &SchedulerStore,
    now_ms: i64,
    notified: &mut HashMap<String, i64>,
) -> Vec<UpcomingScheduleNotice> {
    if !store.enabled {
        notified.clear();
        return Vec::new();
    }

    notified.retain(|job_id, &mut due_ms| {
        due_ms > now_ms && store.jobs.iter().any(|j| j.enabled && j.id == *job_id)
    });

    let mut notices = Vec::new();
    for job in &store.jobs {
        if !job.enabled {
            continue;
        }
        let Some(due_ms) = job.next_run_at else {
            continue;
        };
        let delta = due_ms - now_ms;
        if delta > 0 && delta <= UPCOMING_NOTIFY_WINDOW_MS {
            if notified.get(&job.id) != Some(&due_ms) {
                notified.insert(job.id.clone(), due_ms);
                notices.push(UpcomingScheduleNotice {
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    due_ms,
                    remaining_minutes: ((delta + 59_999) / 60_000).max(1),
                });
            }
        }
    }
    notices
}

fn format_upcoming_schedule_body(notice: &UpcomingScheduleNotice) -> String {
    if let Some(dt) = Local.timestamp_millis_opt(notice.due_ms).single() {
        format!(
            "\"{}\" 작업이 약 {}분 후({}) 실행됩니다.",
            notice.job_name,
            notice.remaining_minutes,
            dt.format("%H:%M")
        )
    } else {
        format!(
            "\"{}\" 작업이 약 {}분 후 실행됩니다.",
            notice.job_name, notice.remaining_minutes
        )
    }
}

pub(crate) async fn emit_running_progress(app: &tauri::AppHandle, info: &RunningJobInfo) {
    let state = app.state::<AppState>();
    {
        let mut running = state.running_job.lock().await;
        *running = Some(info.clone());
    }
    crate::update_tray_progress(app, "scheduler", Some(info.pct), Some(&info.stage));
    let _ = app.emit("scheduler-progress", build_progress_event(info, false, None));
}

pub(crate) async fn clear_running_progress(
    app: &tauri::AppHandle,
    info: &RunningJobInfo,
    status: String,
) {
    let state = app.state::<AppState>();
    {
        let mut running = state.running_job.lock().await;
        *running = None;
    }
    crate::update_tray_progress(app, "scheduler", None, None);
    let mut done_info = info.clone();
    done_info.pct = 100;
    let _ = app.emit(
        "scheduler-progress",
        build_progress_event(&done_info, true, Some(status)),
    );
}

pub(crate) fn emit_running_progress_sync(app: &tauri::AppHandle, info: &RunningJobInfo) {
    let state = app.state::<AppState>();
    if let Ok(mut running) = state.running_job.try_lock() {
        *running = Some(info.clone());
    }
    crate::update_tray_progress(app, "scheduler", Some(info.pct), Some(&info.stage));
    let _ = app.emit("scheduler-progress", build_progress_event(info, false, None));
}

pub(crate) fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn load_scheduler_store_from(path: &Path) -> Result<SchedulerStore, String> {
    if !path.exists() {
        return Ok(SchedulerStore::default());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("스케줄러 설정 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(SchedulerStore::default());
    }
    serde_json::from_str(&raw).map_err(|e| format!("스케줄러 JSON 파싱 실패: {}", e))
}

pub fn save_scheduler_store_to(path: &Path, store: &SchedulerStore) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("스케줄러 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("스케줄러 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("스케줄러 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("스케줄러 파일 저장 실패: {}", e))
}

pub fn push_run_log(store: &mut SchedulerStore, log: ScheduleRunLog) {
    store.logs.insert(0, log);
    if store.logs.len() > MAX_LOGS {
        store.logs.truncate(MAX_LOGS);
    }
}

pub fn parse_hhmm(raw: &str) -> Option<(u32, u32)> {
    let trimmed = raw.trim();
    let (h_str, m_str) = trimmed.split_once(':')?;
    let h: u32 = h_str.trim().parse().ok()?;
    let m: u32 = m_str.trim().parse().ok()?;
    if h < 24 && m < 60 {
        Some((h, m))
    } else {
        None
    }
}

fn local_dt_for(date: chrono::NaiveDate, time: NaiveTime) -> Option<DateTime<Local>> {
    let naive = date.and_time(time);
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive).latest())
}

/// Computes the next local execution timestamp (epoch ms) strictly after `now`.
pub fn compute_next_run_at<R: Rng>(
    timing: &ScheduleTiming,
    now: DateTime<Local>,
    last_run_at: Option<i64>,
    rng: &mut R,
) -> Option<i64> {
    let today = now.date_naive();

    let fixed_secs = parse_hhmm(&timing.fixed_time)
        .map(|(h, m)| h * 3600 + m * 60)
        .unwrap_or(9 * 3600);
    let start_secs = parse_hhmm(&timing.range_start)
        .map(|(h, m)| h * 3600 + m * 60)
        .unwrap_or(9 * 3600);
    let end_secs_raw = parse_hhmm(&timing.range_end)
        .map(|(h, m)| h * 3600 + m * 60)
        .unwrap_or(18 * 3600);
    let end_secs = end_secs_raw.max(start_secs);

    let earliest_date = match timing.cadence {
        CadenceKind::Weekdays => {
            let valid_days: Vec<u8> = timing
                .weekdays
                .iter()
                .copied()
                .filter(|d| (1..=7).contains(d))
                .collect();
            if valid_days.is_empty() {
                return None;
            }
            today
        }
        CadenceKind::IntervalDays => {
            let interval = timing.interval_days.max(1) as i64;
            if let Some(last_ms) = last_run_at {
                if let Some(last_dt) = Local.timestamp_millis_opt(last_ms).single() {
                    let min_date = last_dt.date_naive() + ChronoDuration::days(interval);
                    min_date.max(today)
                } else {
                    today
                }
            } else {
                today
            }
        }
    };

    let now_secs = now.num_seconds_from_midnight();

    let is_day_eligible = |date: chrono::NaiveDate| -> bool {
        match timing.cadence {
            CadenceKind::Weekdays => {
                let wd = date.weekday().number_from_monday() as u8;
                timing.weekdays.contains(&wd)
            }
            CadenceKind::IntervalDays => true,
        }
    };

    for offset in 0..370i64 {
        let candidate_date = earliest_date + ChronoDuration::days(offset);
        if !is_day_eligible(candidate_date) {
            continue;
        }
        let is_today = candidate_date == today;

        let chosen_secs: Option<u32> = match timing.time_mode {
            TimeWindowKind::Fixed => {
                if is_today && fixed_secs <= now_secs {
                    None
                } else {
                    Some(fixed_secs)
                }
            }
            TimeWindowKind::RandomRange => {
                if is_today {
                    let min_today = now_secs.saturating_add(60);
                    if min_today > end_secs {
                        None
                    } else {
                        let lo = start_secs.max(min_today);
                        if lo >= end_secs {
                            Some(lo)
                        } else {
                            Some(rng.gen_range(lo..=end_secs))
                        }
                    }
                } else if start_secs >= end_secs {
                    Some(start_secs)
                } else {
                    Some(rng.gen_range(start_secs..=end_secs))
                }
            }
        };

        if let Some(secs) = chosen_secs {
            let secs_clamped = secs.min(86_399);
            let time = NaiveTime::from_num_seconds_from_midnight_opt(secs_clamped, 0)?;
            if let Some(dt) = local_dt_for(candidate_date, time) {
                if dt.timestamp_millis() > now.timestamp_millis() {
                    return Some(dt.timestamp_millis());
                }
            }
        }
    }

    None
}

trait NumSecondsFromMidnightExt {
    fn num_seconds_from_midnight(&self) -> u32;
}

impl NumSecondsFromMidnightExt for DateTime<Local> {
    fn num_seconds_from_midnight(&self) -> u32 {
        chrono::Timelike::num_seconds_from_midnight(self)
    }
}

pub fn compose_instructions(
    preset_text: Option<&str>,
    job_prompt: &str,
    item_prompt: Option<&str>,
) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(p) = preset_text.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(p.to_string());
    }
    let jp = job_prompt.trim();
    if !jp.is_empty() {
        parts.push(jp.to_string());
    }
    if let Some(ip) = item_prompt.map(str::trim).filter(|s| !s.is_empty()) {
        parts.push(ip.to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n\n"))
    }
}

pub fn pick_next_queue_item_index(queue: &[ScheduleQueueItem]) -> Option<usize> {
    queue.iter().position(|item| !item.completed)
}

fn clean_opt(opt: Option<&str>) -> Option<String> {
    opt.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn resolve_scheduler_text_model(model: Option<&str>) -> Option<String> {
    clean_opt(model).or_else(|| Some(DEFAULT_SCHEDULER_TEXT_MODEL.to_string()))
}

fn is_already_uploaded_to(
    post: &SavedPost,
    platform: &str,
    blog_url: Option<&str>,
    profile_id: Option<&str>,
) -> bool {
    let norm_target_url = blog_url
        .map(|u| u.trim().trim_end_matches('/').to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let target_prof = clean_opt(profile_id);

    post.uploads.iter().any(|u| {
        if !u.platform.eq_ignore_ascii_case(platform) {
            return false;
        }
        if clean_opt(u.profile_id.as_deref()) != target_prof {
            return false;
        }
        match (&norm_target_url, &u.blog_url) {
            (Some(target), Some(recorded)) => {
                recorded.trim().trim_end_matches('/').to_ascii_lowercase() == *target
            }
            (Some(_), None) => false,
            (None, _) => true,
        }
    })
}

pub fn pick_next_confirmed_unuploaded_post(
    posts: &[SavedPost],
    business_id: Option<&str>,
    platform: &str,
    blog_url: Option<&str>,
    profile_id: Option<&str>,
) -> Option<SavedPost> {
    let biz_filter = clean_opt(business_id);
    let mut eligible: Vec<&SavedPost> = posts
        .iter()
        .filter(|p| p.confirmed)
        .filter(|p| match &biz_filter {
            Some(bid) => p.business_id.as_deref().map(str::trim) == Some(bid.as_str()),
            None => p
                .business_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_none(),
        })
        .filter(|p| !is_already_uploaded_to(p, platform, blog_url, profile_id))
        .collect();

    eligible.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
    eligible.first().map(|p| (*p).clone())
}

pub fn pick_next_confirmed_unuploaded_deck(
    decks: &[CardNewsDeck],
    business_id: Option<&str>,
    target_platforms: &[String],
    profile_id: Option<&str>,
) -> Option<(CardNewsDeck, Vec<String>)> {
    let norm_targets = platforms::sns::normalize_sns_platforms_list(target_platforms);
    if norm_targets.is_empty() {
        return None;
    }
    let biz_filter = clean_opt(business_id);
    let target_prof = clean_opt(profile_id);

    let mut eligible: Vec<(&CardNewsDeck, Vec<String>)> = decks
        .iter()
        .filter(|d| d.confirmed)
        .filter(|d| !cardnews::collect_deck_slide_image_paths(d).is_empty())
        .filter(|d| match &biz_filter {
            Some(bid) => d.business_id.as_deref().map(str::trim) == Some(bid.as_str()),
            None => d
                .business_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_none(),
        })
        .filter_map(|d| {
            let pending: Vec<String> = norm_targets
                .iter()
                .filter(|plat| {
                    !d.uploads.iter().any(|u| {
                        u.platform.eq_ignore_ascii_case(plat)
                            && clean_opt(u.profile_id.as_deref()) == target_prof
                    })
                })
                .cloned()
                .collect();
            if pending.is_empty() {
                None
            } else {
                Some((d, pending))
            }
        })
        .collect();

    eligible.sort_by(|a, b| {
        a.0.created_at
            .cmp(&b.0.created_at)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    eligible.first().map(|(d, p)| ((*d).clone(), p.clone()))
}

pub fn pick_next_confirmed_unuploaded_deck_targets(
    decks: &[CardNewsDeck],
    business_id: Option<&str>,
    targets: &[platforms::sns::SnsUploadTarget],
) -> Option<(CardNewsDeck, Vec<platforms::sns::SnsUploadTarget>)> {
    if targets.is_empty() {
        return None;
    }
    let biz_filter = clean_opt(business_id);
    let mut eligible: Vec<(&CardNewsDeck, Vec<platforms::sns::SnsUploadTarget>)> = decks
        .iter()
        .filter(|d| d.confirmed)
        .filter(|d| !cardnews::collect_deck_slide_image_paths(d).is_empty())
        .filter(|d| match &biz_filter {
            Some(bid) => d.business_id.as_deref().map(str::trim) == Some(bid.as_str()),
            None => d
                .business_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_none(),
        })
        .filter_map(|d| {
            let pending: Vec<platforms::sns::SnsUploadTarget> = targets
                .iter()
                .filter(|t| {
                    let tp = clean_opt(t.profile_id.as_deref());
                    !d.uploads.iter().any(|u| {
                        u.platform.eq_ignore_ascii_case(&t.platform)
                            && clean_opt(u.profile_id.as_deref()) == tp
                    })
                })
                .cloned()
                .collect();
            if pending.is_empty() {
                None
            } else {
                Some((d, pending))
            }
        })
        .collect();

    eligible.sort_by(|a, b| {
        a.0.created_at
            .cmp(&b.0.created_at)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    eligible.first().map(|(d, t)| ((*d).clone(), t.clone()))
}

pub fn pick_next_confirmed_unuploaded_shorts(
    projects: &[crate::shorts::ShortsProject],
    business_id: Option<&str>,
    targets: &[platforms::sns::SnsUploadTarget],
) -> Option<(crate::shorts::ShortsProject, Vec<platforms::sns::SnsUploadTarget>)> {
    let norm_targets = platforms::video_sns::normalize_video_targets(targets);
    if norm_targets.is_empty() {
        return None;
    }
    let biz_filter = clean_opt(business_id);
    let mut eligible: Vec<(&crate::shorts::ShortsProject, Vec<platforms::sns::SnsUploadTarget>)> =
        projects
            .iter()
            .filter(|p| p.confirmed)
            .filter(|p| !crate::shorts::collect_shorts_video_paths(p).is_empty())
            .filter(|p| match &biz_filter {
                Some(bid) => p.business_id.as_deref().map(str::trim) == Some(bid.as_str()),
                None => p
                    .business_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .is_none(),
            })
            .filter_map(|p| {
                let pending: Vec<platforms::sns::SnsUploadTarget> = norm_targets
                    .iter()
                    .filter(|t| {
                        let tp = clean_opt(t.profile_id.as_deref());
                        !p.uploads.iter().any(|u| {
                            u.platform.eq_ignore_ascii_case(&t.platform)
                                && clean_opt(u.profile_id.as_deref()) == tp
                        })
                    })
                    .cloned()
                    .collect();
                if pending.is_empty() {
                    None
                } else {
                    Some((p, pending))
                }
            })
            .collect();

    eligible.sort_by(|a, b| {
        a.0.created_at
            .cmp(&b.0.created_at)
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    eligible.first().map(|(p, t)| ((*p).clone(), t.clone()))
}

pub(crate) fn build_business_context(
    biz: Option<&BusinessProfile>,
    ref_mode: &str,
) -> Option<BusinessContext> {
    let b = biz?;
    Some(BusinessContext {
        name: b.name.clone(),
        category: b.category.clone(),
        description: b.description.clone(),
        ref_images: b
            .images
            .iter()
            .enumerate()
            .map(|(index, img)| BusinessContextImage {
                index,
                label: if img.label.trim().is_empty() {
                    format!("업체 사진 {}", index + 1)
                } else {
                    img.label.clone()
                },
            })
            .collect(),
        image_ref_mode: if ref_mode.trim().is_empty() {
            "auto".to_string()
        } else {
            ref_mode.trim().to_string()
        },
    })
}

pub(crate) fn resolve_effective_preset(
    presets: &[InstructionPreset],
    item_preset_id: Option<&str>,
    job_preset_id: Option<&str>,
    biz: Option<&BusinessProfile>,
) -> Option<InstructionPreset> {
    let preferred_id = clean_opt(item_preset_id)
        .or_else(|| clean_opt(job_preset_id))
        .or_else(|| biz.and_then(|b| clean_opt(b.default_preset_id.as_deref())));

    let id = preferred_id?;
    presets.iter().find(|p| p.id == id).cloned()
}

pub fn normalize_job(mut job: ScheduleJob, now_ms: i64) -> ScheduleJob {
    job.id = job.id.trim().to_string();
    job.name = job.name.trim().to_string();
    if job.name.is_empty() {
        job.name = "자동 스케줄".to_string();
    }
    job.business_id = clean_opt(job.business_id.as_deref());
    job.preset_id = clean_opt(job.preset_id.as_deref());
    job.topic = job.topic.trim().to_string();
    job.custom_prompt = job.custom_prompt.trim().to_string();
    job.trend_report_id = clean_opt(job.trend_report_id.as_deref());
    job.agent_id = clean_opt(job.agent_id.as_deref());
    job.trend_config.prompt = job.trend_config.prompt.trim().to_string();
    job.trend_config.manual_keywords = job
        .trend_config
        .manual_keywords
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(10)
        .collect();
    if job.trend_config.range.trim().is_empty() {
        job.trend_config.range = default_trend_range();
    }
    if job.trend_config.geo.trim().is_empty() {
        job.trend_config.geo = default_trend_geo();
    }
    job.timing.interval_days = job.timing.interval_days.max(1);
    job.timing.weekdays.retain(|d| (1..=7).contains(d));
    job.timing.weekdays.sort_unstable();
    job.timing.weekdays.dedup();
    job.blog_config.auto_image_count = job
        .blog_config
        .auto_image_count
        .min(gemini::MAX_AUTO_BLOG_IMAGES);
    job.cardnews_config.slide_count = job.cardnews_config.slide_count.clamp(3, 10);
    job.shorts_config.duration_sec = job.shorts_config.duration_sec.clamp(2, 60);
    job.shorts_config.scene_count = job.shorts_config.scene_count.clamp(1, 4);
    job.shorts_config.aspect_ratio =
        crate::shorts::normalize_video_aspect_ratio(&job.shorts_config.aspect_ratio);
    job.shorts_config.resolution = crate::shorts::normalize_video_resolution(
        &job.shorts_config.resolution,
        job.shorts_config
            .model
            .as_deref()
            .unwrap_or(crate::shorts::DEFAULT_SHORTS_MODEL),
    );
    job.sns_upload_config.platforms =
        platforms::sns::normalize_sns_platforms_list(&job.sns_upload_config.platforms);
    if job.sns_upload_config.platforms.is_empty() {
        job.sns_upload_config.platforms = default_sns_platforms();
    }
    if job.created_at == 0 {
        job.created_at = now_ms;
    }
    job.updated_at = now_ms;
    job
}

pub(crate) async fn generate_blog_post_for_job(
    app: &tauri::AppHandle,
    progress_ctx: &mut RunningJobInfo,
    agy_path: &str,
    topic: &str,
    instructions: Option<String>,
    biz: Option<&BusinessProfile>,
    cfg: &BlogJobConfig,
) -> Result<(SavedPost, String), String> {
    let biz_ctx = build_business_context(biz, &cfg.image_ref_mode);
    let provider = cfg
        .image_provider
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let want_images = cfg.auto_image_dynamic || cfg.auto_image_count > 0;
    let want_ai_images = want_images && provider != "web";
    let want_web_images = want_images && provider == "web";

    progress_ctx.stage = "AI 블로그 본문 작성 중...".to_string();
    progress_ctx.pct = 18;
    emit_running_progress(app, progress_ctx).await;

    let quality_directives = tokio::task::spawn_blocking({
        let biz_id = biz.map(|b| b.id.clone());
        move || {
            crate::quality::load_active_directive_lines(
                &env_check::quality_store_file_path(),
                biz_id.as_deref(),
                "blog",
            )
        }
    })
    .await
    .unwrap_or_default();

    let req = GenerateRequest {
        topic: topic.to_string(),
        instructions,
        image_paths: Vec::new(),
        model: resolve_scheduler_text_model(cfg.model.as_deref()),
        auto_image_count: if want_ai_images && !cfg.auto_image_dynamic {
            cfg.auto_image_count.min(gemini::MAX_AUTO_BLOG_IMAGES)
        } else {
            0
        },
        auto_image_dynamic: want_ai_images && cfg.auto_image_dynamic,
        business_context: biz_ctx,
        quality_directives,
    };

    let generated = gemini::generate_with_cli(agy_path, &req).await?;
    let target_img_count = if want_images {
        gemini::resolve_effective_blog_image_count(
            &generated.html,
            generated.image_prompts.len(),
            cfg.auto_image_count,
            cfg.auto_image_dynamic,
        )
    } else {
        0
    };
    let need_images = target_img_count > 0;

    let now = now_epoch_ms();
    let post_id = format!("post_sched_{}", now);
    let initial_post = SavedPost {
        id: post_id.clone(),
        topic: topic.to_string(),
        title: generated.title,
        html: generated.html,
        tags: generated.tags,
        images: Vec::new(),
        created_at: now,
        updated_at: now,
        business_id: biz.map(|b| b.id.clone()),
        confirmed: if need_images { false } else { cfg.auto_confirm },
        uploads: Vec::new(),
    };

    let posts_path = env_check::posts_file_path();
    let mut saved = tokio::task::spawn_blocking(move || upsert_post_in(&posts_path, initial_post))
        .await
        .map_err(|e| format!("글 저장 실패: {}", e))??;

    progress_ctx.post_id = Some(saved.id.clone());
    progress_ctx.title = Some(saved.title.clone());
    progress_ctx.pct = if need_images { 58 } else { 88 };
    progress_ctx.stage = if need_images {
        "본문 완료 · 이미지 생성 중...".to_string()
    } else {
        "글 생성 및 저장 완료".to_string()
    };
    emit_running_progress(app, progress_ctx).await;
    let _ = app.emit("scheduler-posts-updated", &saved.id);

    let mut image_paths = Vec::new();
    if want_ai_images && target_img_count > 0 {
        let image_settings = tokio::task::spawn_blocking(|| {
            image_gen::load_image_settings_from(&env_check::image_settings_file_path())
        })
        .await
        .map_err(|e| format!("이미지 설정 불러오기 실패: {}", e))??;

        let biz_images = biz.map(|b| b.images.as_slice()).unwrap_or(&[]);
        let mut prompts: Vec<ImagePromptInput> = generated
            .image_prompts
            .iter()
            .take(target_img_count)
            .map(|spec| {
                let ref_path = if spec.mode.as_deref() == Some("img2img") {
                    spec.ref_image_index
                        .and_then(|idx| biz_images.get(idx))
                        .map(|img| img.path.clone())
                } else if cfg.image_ref_mode == "always_img2img" && !biz_images.is_empty() {
                    let idx = spec.ref_image_index.unwrap_or(0) % biz_images.len();
                    Some(biz_images[idx].path.clone())
                } else {
                    None
                };
                ImagePromptInput {
                    index: spec.index,
                    prompt: spec.prompt.clone(),
                    caption: spec.caption.clone(),
                    ref_image_path: ref_path,
                    extra_ref_paths: Vec::new(),
                    aspect_ratio: None,
                    width: None,
                    height: None,
                }
            })
            .collect();

        if cfg.auto_image_dynamic && prompts.len() < target_img_count {
            let subject = if saved.title.trim().is_empty() {
                topic
            } else {
                saved.title.trim()
            };
            while prompts.len() < target_img_count {
                let idx = prompts.len();
                let ref_path = if cfg.image_ref_mode == "always_img2img" && !biz_images.is_empty() {
                    Some(biz_images[idx % biz_images.len()].path.clone())
                } else {
                    None
                };
                prompts.push(ImagePromptInput {
                    index: idx,
                    prompt: format!(
                        "Editorial Korean blog photograph illustrating \"{}\" (scene {}), natural daylight, clean composition, high quality, no text or watermark",
                        subject,
                        idx + 1
                    ),
                    caption: format!("{} 이미지 {}", subject, idx + 1),
                    ref_image_path: ref_path,
                    extra_ref_paths: Vec::new(),
                    aspect_ratio: None,
                    width: None,
                    height: None,
                });
            }
        }

        // Ensure every generated image has a matching [[IMG:i]] placeholder in saved.html.
        let mut missing = Vec::new();
        for i in 0..prompts.len() {
            if !saved.html.contains(&format!("[[IMG:{}]]", i)) {
                missing.push(i);
            }
        }
        if !missing.is_empty() {
            let mut parts: Vec<String> = saved
                .html
                .split("</p>")
                .map(|s| s.to_string())
                .collect();
            let block_count = parts.len().saturating_sub(1);
            if block_count > 0 {
                for (k, idx) in missing.iter().enumerate() {
                    let pos = (((k + 1) * block_count) / (missing.len() + 1)).min(block_count - 1);
                    parts[pos].push_str(&format!("</p><p>[[IMG:{}]]", idx));
                }
                saved.html = parts.join("</p>");
            } else {
                for idx in missing {
                    saved.html.push_str(&format!("<p>[[IMG:{}]]</p>", idx));
                }
            }
        }

        let app_cb = app.clone();
        let base_ctx = progress_ctx.clone();
        let tick = std::sync::atomic::AtomicU8::new(0);
        let on_img_progress = move |msg: &str| {
            let step = tick.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut next = base_ctx.clone();
            next.pct = 60u8.saturating_add((step.saturating_mul(5)).min(24));
            next.stage = msg.to_string();
            emit_running_progress_sync(&app_cb, &next);
        };
        let resolved_provider =
            image_gen::resolve_image_provider(cfg.image_provider.as_deref(), &image_settings, false);
        let items = image_gen::generate_images_batch(
            &resolved_provider,
            cfg.image_model.as_deref(),
            &prompts,
            &image_settings,
            &on_img_progress,
        )
        .await?;
        image_paths = items.into_iter().map(|i| i.path).collect();
    } else if want_web_images {
        progress_ctx.stage = "웹 이미지 검색·수집 중...".to_string();
        progress_ctx.pct = 65;
        emit_running_progress(app, progress_ctx).await;
        let fetched = image_fetch::fetch_web_images(topic, target_img_count.max(1)).await?;
        image_paths = fetched.into_iter().map(|i| i.path).collect();
    }

    if !image_paths.is_empty() || saved.confirmed != cfg.auto_confirm {
        saved.images = image_paths;
        saved.confirmed = cfg.auto_confirm;
        saved.updated_at = now_epoch_ms();
        let posts_path2 = env_check::posts_file_path();
        let to_update = saved.clone();
        saved = tokio::task::spawn_blocking(move || upsert_post_in(&posts_path2, to_update))
            .await
            .map_err(|e| format!("글 이미지 저장 실패: {}", e))??;
        let _ = app.emit("scheduler-posts-updated", &saved.id);
    }

    let title = saved.title.clone();
    Ok((saved, title))
}

pub(crate) async fn generate_cardnews_for_job(
    app: &tauri::AppHandle,
    progress_ctx: &mut RunningJobInfo,
    agy_path: &str,
    topic: &str,
    instructions: Option<String>,
    biz: Option<&BusinessProfile>,
    cfg: &CardNewsJobConfig,
) -> Result<CardNewsDeck, String> {
    let config = tokio::task::spawn_blocking(|| {
        cardnews::load_cardnews_config_from(&env_check::cardnews_config_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 불러오기 실패: {}", e))??;

    let mode = cardnews::find_mode(&config.modes, &cfg.mode_id);
    let spec = cardnews::find_spec(&config.specs, &cfg.spec_id);
    let biz_ctx = build_business_context(biz, "auto");

    progress_ctx.stage = "카드뉴스 스토리보드 기획 중...".to_string();
    progress_ctx.pct = 20;
    emit_running_progress(app, progress_ctx).await;

    let quality_directives = tokio::task::spawn_blocking({
        let biz_id = biz.map(|b| b.id.clone());
        move || {
            crate::quality::load_active_directive_lines(
                &env_check::quality_store_file_path(),
                biz_id.as_deref(),
                "sns",
            )
        }
    })
    .await
    .unwrap_or_default();

    let plan_req = PlanCardNewsRequest {
        topic: topic.to_string(),
        mode_id: mode.id.clone(),
        spec_id: spec.id.clone(),
        slide_count: cfg.slide_count.clamp(3, 10),
        layout_mode: cfg.layout_mode.clone(),
        enrich_story: cfg.enrich_story,
        text_mode: Some("ai_render".to_string()),
        model: resolve_scheduler_text_model(cfg.model.as_deref()),
        business_context: biz_ctx,
        deck_ref_images: Vec::new(),
        extra_instructions: instructions,
        part_context: None,
        quality_directives,
    };

    let planned = cardnews::plan_cardnews_deck(agy_path, &plan_req, &config).await?;
    let now = now_epoch_ms().max(0) as u64;
    let deck_id = format!("cn_sched_{}", now);

    let mut deck = CardNewsDeck {
        id: deck_id.clone(),
        title: if planned.title.trim().is_empty() {
            topic.to_string()
        } else {
            planned.title
        },
        topic: topic.to_string(),
        mode_id: mode.id.clone(),
        spec_id: spec.id.clone(),
        text_mode: "ai_render".to_string(),
        ref_strategy: mode.ref_strategy.clone(),
        overlay_theme: mode.overlay_theme.clone(),
        layout_mode: cfg.layout_mode.clone(),
        enrich_story: cfg.enrich_story,
        business_id: biz.map(|b| b.id.clone()),
        ref_images: Vec::new(),
        style_bible: StyleBible {
            art_style: planned.style_bible.art_style,
            color_palette: planned.style_bible.color_palette,
            lighting_mood: planned.style_bible.lighting_mood,
            character_sheet: planned.style_bible.character_sheet,
            composition_rule: planned.style_bible.composition_rule,
            negative_rules: planned.style_bible.negative_rules,
        },
        slides: planned.slides,
        caption: planned.caption,
        hashtags: planned.hashtags,
        consistency: None,
        story_fit: planned.story_fit,
        series_id: None,
        series_title: None,
        part_number: None,
        total_parts: None,
        parent_deck_id: None,
        sequel_recap: String::new(),
        confirmed: false,
        uploads: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    let decks_path = env_check::cardnews_decks_file_path();
    let deck_for_save = deck.clone();
    deck = tokio::task::spawn_blocking(move || cardnews::upsert_deck_in(&decks_path, deck_for_save))
        .await
        .map_err(|e| format!("카드뉴스 저장 실패: {}", e))??;

    progress_ctx.title = Some(deck.title.clone());
    progress_ctx.pct = 50;
    progress_ctx.stage = if cfg.generate_images && !deck.slides.is_empty() {
        "스토리보드 완료 · 슬라이드 이미지 생성 중...".to_string()
    } else {
        "카드뉴스 저장 완료".to_string()
    };
    emit_running_progress(app, progress_ctx).await;
    let _ = app.emit("scheduler-cardnews-updated", &deck.id);

    if cfg.generate_images && !deck.slides.is_empty() {
        let image_settings = tokio::task::spawn_blocking(|| {
            image_gen::load_image_settings_from(&env_check::image_settings_file_path())
        })
        .await
        .map_err(|e| format!("이미지 설정 불러오기 실패: {}", e))??;

        let provider =
            image_gen::resolve_image_provider(cfg.image_provider.as_deref(), &image_settings, false);

        let biz_ref_paths: Vec<String> = biz
            .map(|b| b.images.iter().map(|i| i.path.clone()).collect())
            .unwrap_or_default();

        let slide_req = GenerateCardSlidesRequest {
            deck_id: deck.id.clone(),
            provider: provider.clone(),
            model: clean_opt(cfg.image_model.as_deref()),
            spec,
            mode_id: mode.id.clone(),
            mode_style_prompt: mode.style_prompt.clone(),
            overlay_theme: deck.overlay_theme.clone(),
            text_mode: deck.text_mode.clone(),
            ref_strategy: deck.ref_strategy.clone(),
            style_bible: deck.style_bible.clone(),
            slides: deck.slides.clone(),
            biz_ref_paths,
            deck_ref_paths: Vec::new(),
            target_indices: Vec::new(),
            fix_hints: HashMap::new(),
            edit_from_current: false,
        };

        let app_cb = app.clone();
        let base_ctx = progress_ctx.clone();
        let on_slide_progress = move |prog: cardnews::CardSlideProgress| {
            let mut next = base_ctx.clone();
            let ratio = if prog.total > 0 {
                (prog.completed as f32 / prog.total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            next.pct = 52u8.saturating_add((ratio * 43.0).round() as u8).min(95);
            next.stage = if !prog.message.trim().is_empty() {
                prog.message
            } else {
                format!("카드뉴스 슬라이드 {}/{} 생성 중...", prog.completed, prog.total)
            };
            emit_running_progress_sync(&app_cb, &next);
        };
        let generated_items = cardnews::generate_cardnews_slides(
            &slide_req,
            &image_settings,
            &env_check::cardnews_images_dir(),
            &on_slide_progress,
        )
        .await?;

        for item in generated_items {
            if let Some(slide) = deck.slides.iter_mut().find(|s| s.index == item.index) {
                slide.image_path = Some(item.image_path);
                slide.provider = Some(item.provider);
                slide.model = Some(item.model);
                slide.generation_mode = Some(item.generation_mode);
            }
        }
        deck.updated_at = now_epoch_ms().max(0) as u64;
        let decks_path2 = env_check::cardnews_decks_file_path();
        let deck_for_update = deck.clone();
        deck = tokio::task::spawn_blocking(move || {
            cardnews::upsert_deck_in(&decks_path2, deck_for_update)
        })
        .await
        .map_err(|e| format!("카드뉴스 이미지 결과 저장 실패: {}", e))??;
    }

    Ok(deck)
}

pub(crate) async fn publish_saved_post_for_job(
    app: &tauri::AppHandle,
    saved_post: &SavedPost,
    business_id: Option<&str>,
    upload_cfg: &UploadJobConfig,
) -> Result<UploadRecord, String> {
    let plat = platforms::get_platform(upload_cfg.platform.trim())
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", upload_cfg.platform))?;
    let env = tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 실패: {}", e))?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "Google Chrome이 설치되어 있지 않습니다.".to_string())?;
    let prof_id = clean_opt(upload_cfg.profile_id.as_deref());
    let profile_dir = env_check::profile_dir_for(business_id, prof_id.as_deref());

    let state = app.state::<AppState>();
    let port = {
        let mut mgr = state.chrome.lock().await;
        mgr.ensure_running(&chrome_path, &profile_dir, None)
            .await?
            .port
    };

    let auth = plat.check_login(port).await?;
    if !auth.logged_in {
        let prof_desc = match (business_id, prof_id.as_deref()) {
            (Some(b), Some(p)) => format!("{} / {}", b, p),
            (Some(b), None) => b.to_string(),
            (None, Some(p)) => format!("기본 / {}", p),
            (None, None) => "미지정/기본".to_string(),
        };
        return Err(format!(
            "{} 로그인이 필요합니다 (프로필: {}).",
            plat.display_name(),
            prof_desc
        ));
    }

    let post_payload = Post {
        title: saved_post.title.clone(),
        html: saved_post.html.clone(),
        images: saved_post.images.clone(),
        tags: saved_post.tags.clone(),
    };
    let options = PublishOptions {
        mode: upload_cfg.mode.clone(),
        category: clean_opt(upload_cfg.category.as_deref()),
        visibility: upload_cfg.visibility.clone(),
        blog_url: clean_opt(upload_cfg.blog_url.as_deref()),
    };

    let app_handle = app.clone();
    let on_progress: platforms::ProgressFn = Box::new(move |msg: &str| {
        let _ = app_handle.emit("post-progress", msg);
    });

    let result = plat.publish(port, &post_payload, &options, &on_progress).await?;
    let uploaded_at = now_epoch_ms();
    let mode_str = match upload_cfg.mode {
        PublishMode::Draft => "draft".to_string(),
        PublishMode::Publish => "publish".to_string(),
    };
    let record = UploadRecord {
        platform: upload_cfg.platform.clone(),
        blog_name: clean_opt(upload_cfg.blog_name.as_deref())
            .or_else(|| auth.blogs.first().map(|b| b.name.clone()))
            .unwrap_or_else(|| plat.display_name().to_string()),
        account: auth.account,
        profile_id: prof_id,
        blog_url: clean_opt(upload_cfg.blog_url.as_deref()),
        post_url: result.url.clone(),
        mode: mode_str,
        uploaded_at,
    };

    let posts_path = env_check::posts_file_path();
    let post_id = saved_post.id.clone();
    let record_clone = record.clone();
    tokio::task::spawn_blocking(move || record_post_upload_in(&posts_path, &post_id, record_clone))
        .await
        .map_err(|e| format!("업로드 이력 저장 실패: {}", e))??;

    Ok(record)
}

async fn run_trend_analysis_for_job(
    app: &tauri::AppHandle,
    progress_ctx: &mut RunningJobInfo,
    agy_path: &str,
    prompt_override: &str,
    biz: Option<&BusinessProfile>,
    cfg: &TrendJobConfig,
    base_pct: u8,
    span_pct: u8,
) -> Result<crate::trend::TrendReport, String> {
    let settings = tokio::task::spawn_blocking(|| {
        crate::trend::load_trend_settings_from(&env_check::trend_settings_file_path())
    })
    .await
    .map_err(|e| format!("트렌드 API 설정 로드 실패: {}", e))??;

    let eff_prompt = if !prompt_override.trim().is_empty() {
        prompt_override.trim().to_string()
    } else {
        cfg.prompt.trim().to_string()
    };
    if eff_prompt.is_empty() && cfg.manual_keywords.is_empty() {
        return Err("트렌드 분석 프롬프트 또는 비교 키워드가 비어 있습니다.".to_string());
    }

    let req = crate::trend::TrendAnalyzeRequest {
        prompt: if eff_prompt.is_empty() {
            format!("{} 트렌드 분석", cfg.manual_keywords.join(", "))
        } else {
            eff_prompt
        },
        manual_keywords: cfg.manual_keywords.clone(),
        range: cfg.range.clone(),
        geo: cfg.geo.clone(),
        business_id: biz.map(|b| b.id.clone()),
        business_context: build_business_context(biz, "auto"),
        model: resolve_scheduler_text_model(cfg.model.as_deref()),
    };

    let app_cb = app.clone();
    let base_ctx = progress_ctx.clone();
    let report = crate::trend::analyze_trend_pipeline(agy_path, &settings, &req, |pct, stage| {
        let mut next = base_ctx.clone();
        let scaled = base_pct.saturating_add(((pct as f32 / 100.0) * (span_pct as f32)).round() as u8);
        next.pct = scaled.min(95);
        next.stage = stage.to_string();
        emit_running_progress_sync(&app_cb, &next);
    })
    .await?;

    let report_for_save = report.clone();
    let saved = tokio::task::spawn_blocking(move || {
        crate::trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report_for_save)
    })
    .await
    .map_err(|e| format!("트렌드 리포트 저장 실패: {}", e))??;

    let _ = app.emit("trend-reports-updated", &saved.id);
    Ok(saved)
}

async fn resolve_topic_with_optional_trend(
    app: &tauri::AppHandle,
    progress_ctx: &mut RunningJobInfo,
    agy_path: &str,
    effective_topic: &str,
    instructions: Option<String>,
    biz: Option<&BusinessProfile>,
    trend_cfg: &TrendJobConfig,
    format_filter: &str,
) -> Result<(String, Option<String>), String> {
    if !trend_cfg.enabled_before_gen {
        return Ok((effective_topic.to_string(), instructions));
    }
    let prompt_seed = if !trend_cfg.prompt.trim().is_empty() {
        trend_cfg.prompt.as_str()
    } else {
        effective_topic
    };
    let report = run_trend_analysis_for_job(
        app,
        progress_ctx,
        agy_path,
        prompt_seed,
        biz,
        trend_cfg,
        12,
        28,
    )
    .await?;

    let effective_filter = if trend_cfg.format_filter.trim() == "all" {
        format_filter
    } else {
        trend_cfg.format_filter.trim()
    };
    let items = crate::trend::build_schedule_queue_from_report(
        &report,
        effective_filter,
        trend_cfg.include_trend_context,
    );
    let picked = items.into_iter().next().ok_or_else(|| {
        format!(
            "트렌드 리포트 '{}'에서 생성할 추천 주제를 찾지 못했습니다.",
            report.title
        )
    })?;
    progress_ctx.topic = Some(picked.topic.clone());
    let merged_inst = match (instructions, picked.custom_prompt.trim()) {
        (Some(base), extra) if !extra.is_empty() => Some(format!("{}\n\n{}", base, extra)),
        (Some(base), _) => Some(base),
        (None, extra) if !extra.is_empty() => Some(extra.to_string()),
        (None, _) => None,
    };
    Ok((picked.topic, merged_inst))
}

pub async fn execute_job(app: &tauri::AppHandle, job: &ScheduleJob) -> (ScheduleRunLog, Option<usize>) {
    let started_at = now_epoch_ms();

    let (businesses, presets, posts) = match tokio::task::spawn_blocking(|| {
        let b = business::load_businesses_from(&env_check::businesses_file_path())?;
        let p = load_presets_from(&env_check::presets_file_path())?;
        let posts = load_posts_from(&env_check::posts_file_path())?;
        Ok::<_, String>((b, p, posts))
    })
    .await
    {
        Ok(Ok(data)) => data,
        Ok(Err(err)) => {
            return (
                ScheduleRunLog {
                    id: format!("log_{}", started_at),
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    action: job.action,
                    status: "error".to_string(),
                    message: err,
                    started_at,
                    finished_at: now_epoch_ms(),
                    post_id: None,
                    deck_id: None,
                    post_url: None,
                },
                None,
            );
        }
        Err(e) => {
            return (
                ScheduleRunLog {
                    id: format!("log_{}", started_at),
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    action: job.action,
                    status: "error".to_string(),
                    message: format!("데이터 로드 실패: {}", e),
                    started_at,
                    finished_at: now_epoch_ms(),
                    post_id: None,
                    deck_id: None,
                    post_url: None,
                },
                None,
            );
        }
    };

    // Resolve queue item if enabled for generation actions
    let mut queue_item_idx: Option<usize> = None;
    let queue_item: Option<&ScheduleQueueItem> = if job.use_queue
        && job.action != ScheduleActionKind::UploadConfirmedBlog
        && job.action != ScheduleActionKind::UploadConfirmedCardnews
        && job.action != ScheduleActionKind::UploadConfirmedShorts
        && job.action != ScheduleActionKind::RunContentAgent
    {
        match pick_next_queue_item_index(&job.queue) {
            Some(idx) => {
                queue_item_idx = Some(idx);
                job.queue.get(idx)
            }
            None => {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "skipped".to_string(),
                        message: "대기열의 모든 항목이 이미 완료되어 실행을 건너뛰었습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
        }
    } else {
        None
    };

    let effective_biz_id = queue_item
        .and_then(|i| clean_opt(i.business_id.as_deref()))
        .or_else(|| clean_opt(job.business_id.as_deref()));

    let biz = effective_biz_id
        .as_deref()
        .and_then(|id| businesses.iter().find(|b| b.id == id));

    let effective_preset = resolve_effective_preset(
        &presets,
        queue_item.and_then(|i| i.preset_id.as_deref()),
        job.preset_id.as_deref(),
        biz,
    );

    let effective_topic = queue_item
        .map(|i| i.topic.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| job.topic.trim().to_string());

    let instructions = compose_instructions(
        effective_preset.as_ref().map(|p| p.text.as_str()),
        &job.custom_prompt,
        queue_item.map(|i| i.custom_prompt.as_str()),
    );

    let require_agy = || async {
        let env = tokio::task::spawn_blocking(env_check::check_environment)
            .await
            .map_err(|e| format!("환경 확인 실패: {}", e))?;
        env.ai_cli
            .path
            .ok_or_else(|| "선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())
    };

    let mut progress_ctx = RunningJobInfo {
        job_id: job.id.clone(),
        job_name: job.name.clone(),
        action: job.action,
        stage: match job.action {
            ScheduleActionKind::GenerateBlog | ScheduleActionKind::GenerateAndUploadBlog => {
                "블로그 글 생성 준비 중...".to_string()
            }
            ScheduleActionKind::GenerateCardnews => "카드뉴스 기획 준비 중...".to_string(),
            ScheduleActionKind::GenerateAndUploadCardnews => {
                "카드뉴스 생성 및 SNS 업로드 준비 중...".to_string()
            }
            ScheduleActionKind::UploadConfirmedBlog => "승인 글 업로드 준비 중...".to_string(),
            ScheduleActionKind::UploadConfirmedCardnews => {
                "승인 카드뉴스 SNS 업로드 준비 중...".to_string()
            }
            ScheduleActionKind::GenerateShorts => "쇼츠 영상(Kie.ai) 기획 준비 중...".to_string(),
            ScheduleActionKind::GenerateAndUploadShorts => {
                "쇼츠 영상(Kie.ai) 생성 및 업로드 준비 중...".to_string()
            }
            ScheduleActionKind::UploadConfirmedShorts => {
                "승인 쇼츠 영상 업로드 준비 중...".to_string()
            }
            ScheduleActionKind::AnalyzeTrend => "트렌드 데이터 분석 준비 중...".to_string(),
            ScheduleActionKind::RunContentAgent => "AI 총괄 에이전트 사이클 시작 중...".to_string(),
        },
        pct: 12,
        topic: if effective_topic.is_empty() {
            None
        } else {
            Some(effective_topic.clone())
        },
        title: None,
        business_id: effective_biz_id.clone(),
        post_id: None,
        started_at,
    };
    emit_running_progress(app, &progress_ctx).await;

    match job.action {
        ScheduleActionKind::AnalyzeTrend => {
            let prompt_seed = if !job.trend_config.prompt.trim().is_empty() {
                job.trend_config.prompt.trim()
            } else {
                effective_topic.as_str()
            };
            if prompt_seed.is_empty() && job.trend_config.manual_keywords.is_empty() {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "트렌드 분석 프롬프트 또는 키워드가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let agy = require_agy().await?;
                run_trend_analysis_for_job(
                    app,
                    &mut progress_ctx,
                    &agy,
                    prompt_seed,
                    biz,
                    &job.trend_config,
                    14,
                    82,
                )
                .await
            }
            .await;

            match res {
                Ok(report) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "success".to_string(),
                        message: format!(
                            "트렌드 분석 완료: \"{}\" (키워드 {}개 · 주제 {}개 저장)",
                            report.title,
                            report.keywords.len(),
                            report.recommendations.len()
                        ),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    queue_item_idx,
                ),
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateBlog => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성할 글 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "blog",
                )
                .await?;
                generate_blog_post_for_job(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &resolved_topic,
                    resolved_inst,
                    biz,
                    &job.blog_config,
                )
                .await
            }
            .await;

            match res {
                Ok((saved, title)) => {
                    let _ = app.emit("scheduler-posts-updated", &saved.id);
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "success".to_string(),
                            message: format!("블로그 글 생성 완료: \"{}\"", title),
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: Some(saved.id),
                            deck_id: None,
                            post_url: None,
                        },
                        queue_item_idx,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateCardnews => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성할 카드뉴스 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "cardnews",
                )
                .await?;
                generate_cardnews_for_job(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &resolved_topic,
                    resolved_inst,
                    biz,
                    &job.cardnews_config,
                )
                .await
            }
            .await;

            match res {
                Ok(deck) => {
                    let _ = app.emit("scheduler-cardnews-updated", &deck.id);
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "success".to_string(),
                            message: format!(
                                "카드뉴스 생성 완료 ({}장): \"{}\"",
                                deck.slides.len(),
                                deck.title
                            ),
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: Some(deck.id),
                            post_url: None,
                        },
                        queue_item_idx,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateAndUploadBlog => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성 및 업로드할 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "blog",
                )
                .await?;
                let (saved, title) = generate_blog_post_for_job(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &resolved_topic,
                    resolved_inst,
                    biz,
                    &job.blog_config,
                )
                .await?;
                progress_ctx.stage = format!("{} 업로드 중...", job.upload_config.platform);
                progress_ctx.pct = 88;
                progress_ctx.post_id = Some(saved.id.clone());
                progress_ctx.title = Some(title.clone());
                emit_running_progress(app, &progress_ctx).await;

                let record = publish_saved_post_for_job(
                    app,
                    &saved,
                    effective_biz_id.as_deref(),
                    &job.upload_config,
                )
                .await?;
                Ok::<_, String>((saved, title, record))
            }
            .await;

            match res {
                Ok((saved, title, record)) => {
                    let _ = app.emit("scheduler-posts-updated", &saved.id);
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "success".to_string(),
                            message: format!(
                                "즉석 생성 및 {} 업로드 완료: \"{}\"",
                                record.platform, title
                            ),
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: Some(saved.id),
                            deck_id: None,
                            post_url: record.post_url,
                        },
                        queue_item_idx,
                    )
                }
                Err(err) => {
                    let _ = app.emit("scheduler-posts-updated", "");
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "error".to_string(),
                            message: err,
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: None,
                            post_url: None,
                        },
                        None,
                    )
                }
            }
        }
        ScheduleActionKind::UploadConfirmedBlog => {
            let next_post = pick_next_confirmed_unuploaded_post(
                &posts,
                effective_biz_id.as_deref(),
                &job.upload_config.platform,
                job.upload_config.blog_url.as_deref(),
                job.upload_config.profile_id.as_deref(),
            );
            let Some(post) = next_post else {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "skipped".to_string(),
                        message: "업로드 대기 중인 승인(Confirm) 글이 없어 건너뛰었습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            };

            progress_ctx.post_id = Some(post.id.clone());
            progress_ctx.title = Some(post.title.clone());
            progress_ctx.pct = 35;
            progress_ctx.stage = format!("승인 글 업로드 중: {}", post.title);
            emit_running_progress(app, &progress_ctx).await;

            match publish_saved_post_for_job(
                app,
                &post,
                effective_biz_id.as_deref(),
                &job.upload_config,
            )
            .await
            {
                Ok(record) => {
                    let _ = app.emit("scheduler-posts-updated", &post.id);
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "success".to_string(),
                            message: format!(
                                "승인 글 {} 순차 업로드 완료: \"{}\"",
                                record.platform, post.title
                            ),
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: Some(post.id),
                            deck_id: None,
                            post_url: record.post_url,
                        },
                        None,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: Some(post.id),
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::RunContentAgent => {
            let resolved_agent_id = clean_opt(job.agent_id.as_deref())
                .or_else(|| job.id.strip_prefix("sched_agent_").map(str::to_string))
                .unwrap_or_default();
            if resolved_agent_id.is_empty() {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "연결된 AI 에이전트 ID를 찾지 못했습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            match crate::agent::execute_agent_cycle_inner(
                app,
                &resolved_agent_id,
                Some(&mut progress_ctx),
                false,
            )
            .await
            {
                Ok(run) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: if run.status == "error" {
                            "error".to_string()
                        } else {
                            "success".to_string()
                        },
                        message: run.summary,
                        started_at,
                        finished_at: run.finished_at,
                        post_id: run.created_post_id,
                        deck_id: run.created_deck_id,
                        post_url: run.published_url,
                    },
                    None,
                ),
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateShorts => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성할 쇼츠 영상 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let image_settings = tokio::task::spawn_blocking(|| {
                    image_gen::load_image_settings_from(&env_check::image_settings_file_path())
                })
                .await
                .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
                crate::shorts::require_kie_api_key(&image_settings)?;

                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "cardnews",
                )
                .await?;

                progress_ctx.stage = "AI 쇼츠 대본·장면 프롬프트 기획 중...".to_string();
                progress_ctx.pct = 24;
                emit_running_progress(app, &progress_ctx).await;

                let quality_directives = tokio::task::spawn_blocking({
                    let biz_id = biz.map(|b| b.id.clone());
                    move || {
                        crate::quality::load_active_directive_lines(
                            &env_check::quality_store_file_path(),
                            biz_id.as_deref(),
                            "sns",
                        )
                    }
                })
                .await
                .unwrap_or_default();

                let req = crate::shorts::PlanShortsRequest {
                    topic: resolved_topic,
                    instructions: resolved_inst,
                    video_format: crate::shorts::normalize_video_format("", job.shorts_config.scene_count),
                    aspect_ratio: job.shorts_config.aspect_ratio.clone(),
                    model: job
                        .shorts_config
                        .model
                        .clone()
                        .unwrap_or_else(|| crate::shorts::DEFAULT_SHORTS_MODEL.to_string()),
                    resolution: job.shorts_config.resolution.clone(),
                    duration_sec: job.shorts_config.duration_sec,
                    scene_count: job.shorts_config.scene_count,
                    with_audio: job.shorts_config.with_audio,
                    business_id: biz.map(|b| b.id.clone()),
                    business_context: build_business_context(biz, "auto"),
                    quality_directives,
                    ref_image_path: biz
                        .and_then(|b| b.images.first())
                        .map(|img| img.path.clone()),
                    image_provider: None,
                    image_model: None,
                    generate_first_frames: false,
                    text_model: resolve_scheduler_text_model(
                        job.shorts_config.text_model.as_deref(),
                    ),
                    ..Default::default()
                };

                let planned = crate::shorts::plan_shorts_project(&agy, &req).await?;
                progress_ctx.title = Some(planned.title.clone());
                progress_ctx.stage = format!("Kie.ai({}) 쇼츠 영상 렌더링 중...", planned.model);
                progress_ctx.pct = 45;
                emit_running_progress(app, &progress_ctx).await;

                let app_clone = app.clone();
                let on_vid_progress = move |msg: &str| {
                    let _ = app_clone.emit("shorts-progress", msg);
                };
                let projects_path = env_check::shorts_projects_file_path();
                let on_saved = move |snapshot: &crate::shorts::ShortsProject| {
                    let _ = crate::shorts::upsert_shorts_project_in(&projects_path, snapshot.clone());
                };
                let generated = crate::shorts::generate_shorts_videos(
                    &planned,
                    &image_settings,
                    None,
                    &on_vid_progress,
                    &on_saved,
                )
                .await?;

                let saved = tokio::task::spawn_blocking(move || {
                    crate::shorts::upsert_shorts_project_in(
                        &env_check::shorts_projects_file_path(),
                        generated,
                    )
                })
                .await
                .map_err(|e| format!("쇼츠 저장 실패: {}", e))??;
                Ok::<_, String>(saved)
            }
            .await;

            match res {
                Ok(proj) => {
                    let _ = app.emit("scheduler-shorts-updated", &proj.id);
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: "success".to_string(),
                            message: format!(
                                "쇼츠 영상(Kie.ai · {}) 생성 완료 ({}씬): \"{}\"",
                                proj.model,
                                proj.scenes.len(),
                                proj.title
                            ),
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: None,
                            post_url: None,
                        },
                        queue_item_idx,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateAndUploadCardnews => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성 및 업로드할 카드뉴스 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "cardnews",
                )
                .await?;
                let mut cn_cfg = job.cardnews_config.clone();
                cn_cfg.generate_images = true;
                let deck = generate_cardnews_for_job(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &resolved_topic,
                    resolved_inst,
                    biz,
                    &cn_cfg,
                )
                .await?;

                progress_ctx.title = Some(deck.title.clone());
                progress_ctx.pct = 84;
                progress_ctx.stage = format!(
                    "SNS({}) 카드뉴스 업로드 중...",
                    job.sns_upload_config.platforms.join(", ")
                );
                emit_running_progress(app, &progress_ctx).await;

                let state = app.state::<AppState>();
                let resolved_targets = job.sns_upload_config.resolve_targets();
                let resp = crate::publish_cardnews_sns_targets_internal(
                    app,
                    &state,
                    &deck.id,
                    &resolved_targets,
                    effective_biz_id.as_deref(),
                    None,
                )
                .await?;
                Ok::<_, String>(resp)
            }
            .await;

            match res {
                Ok(resp) => {
                    let _ = app.emit("scheduler-cardnews-updated", &resp.deck.id);
                    let ok_plats: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| o.ok)
                        .map(|o| o.display_name.clone())
                        .collect();
                    let fail_notes: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| !o.ok)
                        .map(|o| format!("{}: {}", o.display_name, o.message))
                        .collect();
                    let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
                    let all_failed = resp.success_count == 0;
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: if all_failed {
                                "error".to_string()
                            } else {
                                "success".to_string()
                            },
                            message: if fail_notes.is_empty() {
                                format!(
                                    "카드뉴스 생성 및 SNS({}) 업로드 완료: \"{}\"",
                                    ok_plats.join("·"),
                                    resp.deck.title
                                )
                            } else if all_failed {
                                format!("카드뉴스 SNS 업로드 실패: {}", fail_notes.join(" | "))
                            } else {
                                format!(
                                    "카드뉴스 일부 SNS({}) 업로드 완료 (실패: {})",
                                    ok_plats.join("·"),
                                    fail_notes.join(" | ")
                                )
                            },
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: Some(resp.deck.id),
                            post_url: first_url,
                        },
                        if all_failed { None } else { queue_item_idx },
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::UploadConfirmedCardnews => {
            let decks = tokio::task::spawn_blocking(|| {
                cardnews::load_decks_from(&env_check::cardnews_decks_file_path())
            })
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();

            let resolved_targets = job.sns_upload_config.resolve_targets();
            let next_deck = pick_next_confirmed_unuploaded_deck_targets(
                &decks,
                effective_biz_id.as_deref(),
                &resolved_targets,
            );
            let Some((deck, pending_targets)) = next_deck else {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "skipped".to_string(),
                        message: "업로드 대기 중인 승인(Confirm) 카드뉴스가 없어 건너뛰었습니다."
                            .to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            };

            let plat_summary: Vec<String> = pending_targets
                .iter()
                .map(|t| t.platform.clone())
                .collect();
            progress_ctx.title = Some(deck.title.clone());
            progress_ctx.pct = 35;
            progress_ctx.stage = format!(
                "승인 카드뉴스 SNS({}) 업로드 중: {}",
                plat_summary.join(", "),
                deck.title
            );
            emit_running_progress(app, &progress_ctx).await;

            let state = app.state::<AppState>();
            match crate::publish_cardnews_sns_targets_internal(
                app,
                &state,
                &deck.id,
                &pending_targets,
                effective_biz_id.as_deref(),
                None,
            )
            .await
            {
                Ok(resp) => {
                    let _ = app.emit("scheduler-cardnews-updated", &resp.deck.id);
                    let ok_plats: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| o.ok)
                        .map(|o| o.display_name.clone())
                        .collect();
                    let fail_notes: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| !o.ok)
                        .map(|o| format!("{}: {}", o.display_name, o.message))
                        .collect();
                    let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
                    let all_failed = resp.success_count == 0;
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: if all_failed {
                                "error".to_string()
                            } else {
                                "success".to_string()
                            },
                            message: if fail_notes.is_empty() {
                                format!(
                                    "승인 카드뉴스 SNS({}) 순차 업로드 완료: \"{}\"",
                                    ok_plats.join("·"),
                                    deck.title
                                )
                            } else if all_failed {
                                format!("승인 카드뉴스 SNS 업로드 실패: {}", fail_notes.join(" | "))
                            } else {
                                format!(
                                    "승인 카드뉴스 일부 SNS({}) 업로드 완료 (실패: {})",
                                    ok_plats.join("·"),
                                    fail_notes.join(" | ")
                                )
                            },
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: Some(deck.id),
                            post_url: first_url,
                        },
                        None,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: Some(deck.id),
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::GenerateAndUploadShorts => {
            if effective_topic.is_empty() && !job.trend_config.enabled_before_gen {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: "생성 및 업로드할 쇼츠 영상 주제가 비어 있습니다.".to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            }
            let res = async {
                let image_settings = tokio::task::spawn_blocking(|| {
                    image_gen::load_image_settings_from(&env_check::image_settings_file_path())
                })
                .await
                .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
                crate::shorts::require_kie_api_key(&image_settings)?;

                let agy = require_agy().await?;
                let (resolved_topic, resolved_inst) = resolve_topic_with_optional_trend(
                    app,
                    &mut progress_ctx,
                    &agy,
                    &effective_topic,
                    instructions,
                    biz,
                    &job.trend_config,
                    "cardnews",
                )
                .await?;

                progress_ctx.stage = "AI 쇼츠 기획 중...".to_string();
                progress_ctx.pct = 20;
                emit_running_progress(app, &progress_ctx).await;

                let quality_directives = tokio::task::spawn_blocking({
                    let biz_id = biz.map(|b| b.id.clone());
                    move || {
                        crate::quality::load_active_directive_lines(
                            &env_check::quality_store_file_path(),
                            biz_id.as_deref(),
                            "sns",
                        )
                    }
                })
                .await
                .unwrap_or_default();

                let req = crate::shorts::PlanShortsRequest {
                    topic: resolved_topic,
                    instructions: resolved_inst,
                    video_format: crate::shorts::normalize_video_format("", job.shorts_config.scene_count),
                    aspect_ratio: job.shorts_config.aspect_ratio.clone(),
                    model: job
                        .shorts_config
                        .model
                        .clone()
                        .unwrap_or_else(|| crate::shorts::DEFAULT_SHORTS_MODEL.to_string()),
                    resolution: job.shorts_config.resolution.clone(),
                    duration_sec: job.shorts_config.duration_sec,
                    scene_count: job.shorts_config.scene_count,
                    with_audio: job.shorts_config.with_audio,
                    business_id: biz.map(|b| b.id.clone()),
                    business_context: build_business_context(biz, "auto"),
                    quality_directives,
                    ref_image_path: biz.and_then(|b| b.images.first()).map(|img| img.path.clone()),
                    image_provider: None,
                    image_model: None,
                    generate_first_frames: false,
                    text_model: resolve_scheduler_text_model(
                        job.shorts_config.text_model.as_deref(),
                    ),
                    ..Default::default()
                };

                let planned = crate::shorts::plan_shorts_project(&agy, &req).await?;
                progress_ctx.title = Some(planned.title.clone());
                progress_ctx.stage = format!("Kie.ai({}) 쇼츠 렌더링 중...", planned.model);
                progress_ctx.pct = 45;
                emit_running_progress(app, &progress_ctx).await;

                let app_clone = app.clone();
                let on_vid = move |msg: &str| {
                    let _ = app_clone.emit("shorts-progress", msg);
                };
                let projects_path = env_check::shorts_projects_file_path();
                let on_saved = move |snapshot: &crate::shorts::ShortsProject| {
                    let _ = crate::shorts::upsert_shorts_project_in(&projects_path, snapshot.clone());
                };
                let generated = crate::shorts::generate_shorts_videos(
                    &planned,
                    &image_settings,
                    None,
                    &on_vid,
                    &on_saved,
                )
                .await?;

                let saved = tokio::task::spawn_blocking(move || {
                    crate::shorts::upsert_shorts_project_in(
                        &env_check::shorts_projects_file_path(),
                        generated,
                    )
                })
                .await
                .map_err(|e| format!("쇼츠 저장 실패: {}", e))??;

                let targets = job.video_upload_config.resolve_targets();
                progress_ctx.stage = format!("영상 플랫폼 {}곳 업로드 중...", targets.len());
                progress_ctx.pct = 82;
                emit_running_progress(app, &progress_ctx).await;

                let state = app.state::<AppState>();
                let resp = crate::publish_shorts_video_targets_internal(
                    app,
                    &state,
                    &saved.id,
                    &targets,
                    effective_biz_id.as_deref(),
                    None,
                    None,
                    None,
                )
                .await?;
                Ok::<_, String>(resp)
            }
            .await;

            match res {
                Ok(resp) => {
                    let _ = app.emit("scheduler-shorts-updated", &resp.project.id);
                    let ok_plats: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| o.ok)
                        .map(|o| o.display_name.clone())
                        .collect();
                    let fail_notes: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| !o.ok)
                        .map(|o| format!("{}: {}", o.display_name, o.message))
                        .collect();
                    let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
                    let all_failed = resp.success_count == 0;
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: if all_failed {
                                "error".to_string()
                            } else {
                                "success".to_string()
                            },
                            message: if fail_notes.is_empty() {
                                format!(
                                    "쇼츠 생성 및 {} 업로드 완료: \"{}\"",
                                    ok_plats.join("·"),
                                    resp.project.title
                                )
                            } else if all_failed {
                                format!("쇼츠 영상 업로드 실패: {}", fail_notes.join(" | "))
                            } else {
                                format!(
                                    "쇼츠 일부({}) 업로드 완료 (실패: {})",
                                    ok_plats.join("·"),
                                    fail_notes.join(" | ")
                                )
                            },
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: None,
                            post_url: first_url,
                        },
                        if all_failed { None } else { queue_item_idx },
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
        ScheduleActionKind::UploadConfirmedShorts => {
            let projects = tokio::task::spawn_blocking(|| {
                crate::shorts::load_shorts_projects_from(&env_check::shorts_projects_file_path())
            })
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();

            let targets = job.video_upload_config.resolve_targets();
            let next_proj = pick_next_confirmed_unuploaded_shorts(
                &projects,
                effective_biz_id.as_deref(),
                &targets,
            );
            let Some((proj, pending_targets)) = next_proj else {
                return (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "skipped".to_string(),
                        message: "업로드 대기 중인 승인(Confirm) 쇼츠 영상이 없어 건너뛰었습니다."
                            .to_string(),
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                );
            };

            progress_ctx.title = Some(proj.title.clone());
            progress_ctx.pct = 35;
            progress_ctx.stage = format!("승인 쇼츠 영상 업로드 중: {}", proj.title);
            emit_running_progress(app, &progress_ctx).await;

            let state = app.state::<AppState>();
            match crate::publish_shorts_video_targets_internal(
                app,
                &state,
                &proj.id,
                &pending_targets,
                effective_biz_id.as_deref(),
                None,
                None,
                None,
            )
            .await
            {
                Ok(resp) => {
                    let _ = app.emit("scheduler-shorts-updated", &resp.project.id);
                    let ok_plats: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| o.ok)
                        .map(|o| o.display_name.clone())
                        .collect();
                    let fail_notes: Vec<String> = resp
                        .outcomes
                        .iter()
                        .filter(|o| !o.ok)
                        .map(|o| format!("{}: {}", o.display_name, o.message))
                        .collect();
                    let first_url = resp.outcomes.iter().find_map(|o| o.url.clone());
                    let all_failed = resp.success_count == 0;
                    (
                        ScheduleRunLog {
                            id: format!("log_{}", started_at),
                            job_id: job.id.clone(),
                            job_name: job.name.clone(),
                            action: job.action,
                            status: if all_failed {
                                "error".to_string()
                            } else {
                                "success".to_string()
                            },
                            message: if fail_notes.is_empty() {
                                format!(
                                    "승인 쇼츠 {} 순차 업로드 완료: \"{}\"",
                                    ok_plats.join("·"),
                                    proj.title
                                )
                            } else if all_failed {
                                format!("승인 쇼츠 업로드 실패: {}", fail_notes.join(" | "))
                            } else {
                                format!(
                                    "승인 쇼츠 일부({}) 업로드 완료 (실패: {})",
                                    ok_plats.join("·"),
                                    fail_notes.join(" | ")
                                )
                            },
                            started_at,
                            finished_at: now_epoch_ms(),
                            post_id: None,
                            deck_id: None,
                            post_url: first_url,
                        },
                        None,
                    )
                }
                Err(err) => (
                    ScheduleRunLog {
                        id: format!("log_{}", started_at),
                        job_id: job.id.clone(),
                        job_name: job.name.clone(),
                        action: job.action,
                        status: "error".to_string(),
                        message: err,
                        started_at,
                        finished_at: now_epoch_ms(),
                        post_id: None,
                        deck_id: None,
                        post_url: None,
                    },
                    None,
                ),
            }
        }
    }
}

pub fn agent_schedule_job_id(agent_id: &str) -> String {
    format!("sched_agent_{}", agent_id.trim())
}

pub(crate) fn upsert_agent_schedule_job_in(
    path: &Path,
    agent_id: &str,
    business_id: &str,
    agent_name: &str,
    enabled: bool,
    next_run_at: Option<i64>,
    preferred_time: &str,
    active_weekdays: &[u8],
) -> Result<(), String> {
    let clean_agent_id = agent_id.trim();
    if clean_agent_id.is_empty() {
        return Err("INVALID_INPUT|에이전트 ID가 비어 있습니다.".to_string());
    }
    let job_id = agent_schedule_job_id(clean_agent_id);
    let mut store = load_scheduler_store_from(path)?;
    let now_ms = now_epoch_ms();
    let weekdays: Vec<u8> = {
        let mut w: Vec<u8> = active_weekdays
            .iter()
            .copied()
            .filter(|d| (1..=7).contains(d))
            .collect();
        w.sort_unstable();
        w.dedup();
        if w.is_empty() {
            vec![1, 2, 3, 4, 5]
        } else {
            w
        }
    };
    let fixed_time = if parse_hhmm(preferred_time).is_some() {
        preferred_time.trim().to_string()
    } else {
        "10:00".to_string()
    };
    let display_name = if agent_name.trim().is_empty() {
        "[AI 에이전트] 자동 운영".to_string()
    } else if agent_name.trim().starts_with("[AI 에이전트]") {
        agent_name.trim().to_string()
    } else {
        format!("[AI 에이전트] {}", agent_name.trim())
    };
    let timing = ScheduleTiming {
        cadence: CadenceKind::Weekdays,
        weekdays,
        interval_days: 1,
        time_mode: TimeWindowKind::Fixed,
        fixed_time,
        range_start: "09:00".to_string(),
        range_end: "18:00".to_string(),
    };

    if let Some(existing) = store.jobs.iter_mut().find(|j| j.id == job_id) {
        existing.name = display_name;
        existing.enabled = enabled;
        existing.action = ScheduleActionKind::RunContentAgent;
        existing.business_id = clean_opt(Some(business_id));
        existing.agent_id = Some(clean_agent_id.to_string());
        existing.timing = timing;
        existing.next_run_at = if enabled { next_run_at } else { None };
        existing.updated_at = now_ms;
    } else {
        store.jobs.insert(
            0,
            ScheduleJob {
                id: job_id,
                name: display_name,
                enabled,
                action: ScheduleActionKind::RunContentAgent,
                business_id: clean_opt(Some(business_id)),
                preset_id: None,
                topic: String::new(),
                custom_prompt: String::new(),
                use_queue: false,
                queue_loop: false,
                queue: Vec::new(),
                blog_config: BlogJobConfig::default(),
                cardnews_config: CardNewsJobConfig::default(),
                upload_config: UploadJobConfig::default(),
                trend_config: TrendJobConfig::default(),
                shorts_config: ShortsJobConfig::default(),
                sns_upload_config: SnsUploadJobConfig::default(),
                video_upload_config: VideoUploadJobConfig::default(),
                timing,
                graph: None,
                trend_report_id: None,
                agent_id: Some(clean_agent_id.to_string()),
                next_run_at: if enabled { next_run_at } else { None },
                last_run_at: None,
                last_status: None,
                last_message: None,
                created_at: now_ms,
                updated_at: now_ms,
            },
        );
    }
    save_scheduler_store_to(path, &store)
}

pub(crate) fn remove_agent_schedule_job_in(path: &Path, agent_id: &str) -> Result<(), String> {
    let job_id = agent_schedule_job_id(agent_id);
    let mut store = load_scheduler_store_from(path)?;
    let before = store.jobs.len();
    store
        .jobs
        .retain(|j| j.id != job_id && j.agent_id.as_deref() != Some(agent_id.trim()));
    if store.jobs.len() != before {
        save_scheduler_store_to(path, &store)?;
    }
    Ok(())
}

pub(crate) fn remove_agent_schedule_jobs_for_ids_in(
    path: &Path,
    agent_ids: &[String],
) -> Result<(), String> {
    if agent_ids.is_empty() {
        return Ok(());
    }
    let mut store = load_scheduler_store_from(path)?;
    let before = store.jobs.len();
    let job_ids: std::collections::HashSet<String> =
        agent_ids.iter().map(|id| agent_schedule_job_id(id)).collect();
    store.jobs.retain(|j| {
        !job_ids.contains(&j.id)
            && !j
                .agent_id
                .as_deref()
                .map(|aid| agent_ids.iter().any(|id| id == aid))
                .unwrap_or(false)
    });
    if store.jobs.len() != before {
        save_scheduler_store_to(path, &store)?;
    }
    Ok(())
}

pub async fn run_job_and_record(
    app: &tauri::AppHandle,
    job_id: &str,
    manual: bool,
) -> Result<ScheduleRunLog, String> {
    let state = app.state::<AppState>();
    let _exec_guard = state.scheduler_exec_lock.lock().await;

    let job_snapshot = {
        let _store_guard = state.scheduler_store_lock.lock().await;
        let path = env_check::scheduler_file_path();
        let mut store = load_scheduler_store_from(&path)?;
        let idx = store
            .jobs
            .iter()
            .position(|j| j.id == job_id)
            .ok_or_else(|| format!("스케줄 작업을 찾지 못했습니다: {}", job_id))?;

        // Fallback: if this job uses a linked trend_report_id and has an empty queue, hydrate from saved trend report
        if store.jobs[idx].use_queue
            && store.jobs[idx].queue.is_empty()
            && store.jobs[idx].action != ScheduleActionKind::UploadConfirmedBlog
            && store.jobs[idx].action != ScheduleActionKind::UploadConfirmedCardnews
            && store.jobs[idx].action != ScheduleActionKind::UploadConfirmedShorts
            && store.jobs[idx].action != ScheduleActionKind::RunContentAgent
        {
            if let Some(ref report_id) = store.jobs[idx].trend_report_id {
                if let Ok(reports) =
                    crate::trend::load_trend_reports_from(&env_check::trend_reports_file_path())
                {
                    if let Some(report) = reports.iter().find(|r| r.id == *report_id) {
                        let filter = if matches!(
                            store.jobs[idx].action,
                            ScheduleActionKind::GenerateCardnews
                                | ScheduleActionKind::GenerateAndUploadCardnews
                                | ScheduleActionKind::GenerateShorts
                                | ScheduleActionKind::GenerateAndUploadShorts
                        ) {
                            "cardnews"
                        } else {
                            "blog"
                        };
                        let hydrated =
                            crate::trend::build_schedule_queue_from_report(report, filter, true);
                        if !hydrated.is_empty() {
                            store.jobs[idx].queue = hydrated;
                            let _ = save_scheduler_store_to(&path, &store);
                        }
                    }
                }
            }
        }
        store.jobs[idx].clone()
    };

    let initial_info = RunningJobInfo {
        job_id: job_snapshot.id.clone(),
        job_name: job_snapshot.name.clone(),
        action: job_snapshot.action,
        stage: "워크플로우 시작 중...".to_string(),
        pct: 5,
        topic: None,
        title: None,
        business_id: job_snapshot.business_id.clone(),
        post_id: None,
        started_at: now_epoch_ms(),
    };
    emit_running_progress(app, &initial_info).await;
    let _ = app.emit("scheduler-state-changed", &job_snapshot.id);

    let (log, consumed_idx) = execute_job(app, &job_snapshot).await;

    {
        let _store_guard = state.scheduler_store_lock.lock().await;
        let path = env_check::scheduler_file_path();
        let mut store = load_scheduler_store_from(&path).unwrap_or_default();
        if let Some(target) = store.jobs.iter_mut().find(|j| j.id == job_id) {
            target.last_run_at = Some(log.finished_at);
            target.last_status = Some(log.status.clone());
            target.last_message = Some(log.message.clone());
            target.updated_at = log.finished_at;

            if let Some(idx) = consumed_idx {
                if let Some(item) = target.queue.get_mut(idx) {
                    item.completed = true;
                    item.completed_at = Some(log.finished_at);
                    item.last_result = Some(log.message.clone());
                }
                if target.queue_loop && target.queue.iter().all(|q| q.completed) {
                    for item in &mut target.queue {
                        item.completed = false;
                    }
                }
            }

            if target.action == ScheduleActionKind::RunContentAgent {
                if target.enabled {
                    let agent_id_opt = clean_opt(target.agent_id.as_deref())
                        .or_else(|| target.id.strip_prefix("sched_agent_").map(str::to_string));
                    if let Some(ref aid) = agent_id_opt {
                        if let Ok(agent_store) = crate::agent::load_agent_store_from(
                            &env_check::agent_store_file_path(),
                        ) {
                            if let Some(ag) = agent_store.agents.iter().find(|a| a.id == *aid) {
                                target.next_run_at = ag.next_run_at;
                            }
                        }
                    }
                } else {
                    target.next_run_at = None;
                }
            } else if !manual && target.enabled {
                let mut rng = rand::thread_rng();
                target.next_run_at = compute_next_run_at(
                    &target.timing,
                    Local::now(),
                    target.last_run_at,
                    &mut rng,
                );
            }
        }
        push_run_log(&mut store, log.clone());
        let _ = save_scheduler_store_to(&path, &store);
    }

    let final_info = {
        let running = state.running_job.lock().await;
        running.clone().unwrap_or(initial_info)
    };
    clear_running_progress(app, &final_info, log.status.clone()).await;
    if !crate::is_main_window_focused(app) {
        if log.status == "success" {
            crate::send_desktop_notification(
                app,
                "BlogPoster — 자동 작업 완료",
                &format!("\"{}\" · {}", job_snapshot.name, log.message),
            );
        } else if log.status == "error" {
            crate::send_desktop_notification(
                app,
                "BlogPoster — 자동 작업 실패",
                &format!("\"{}\" · {}", job_snapshot.name, log.message),
            );
        }
    }
    let _ = app.emit("scheduler-state-changed", "");
    Ok(log)
}

pub fn spawn_scheduler_loop(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Brief startup delay so main window / updater finish initializing first
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut notified_upcoming: HashMap<String, i64> = HashMap::new();

        loop {
            let mut due_job_ids: Vec<String> = Vec::new();
            let mut upcoming_notices: Vec<UpcomingScheduleNotice> = Vec::new();
            let mut changed_store = false;
            let now_dt = Local::now();
            let now_ms = now_dt.timestamp_millis();

            {
                let state = app.state::<AppState>();
                let _guard = state.scheduler_store_lock.lock().await;
                let path = env_check::scheduler_file_path();
                if let Ok(mut store) = load_scheduler_store_from(&path) {
                    if store.enabled {
                        let mut rng = rand::thread_rng();
                        let mut skip_logs: Vec<ScheduleRunLog> = Vec::new();
                        for job in &mut store.jobs {
                            if !job.enabled {
                                continue;
                            }
                            match job.next_run_at {
                                None => {
                                    job.next_run_at = compute_next_run_at(
                                        &job.timing,
                                        now_dt,
                                        job.last_run_at,
                                        &mut rng,
                                    );
                                    changed_store = true;
                                }
                                Some(due_ms) if due_ms <= now_ms => {
                                    if now_ms - due_ms > OVERDUE_GRACE_MS {
                                        let next = compute_next_run_at(
                                            &job.timing,
                                            now_dt,
                                            job.last_run_at,
                                            &mut rng,
                                        );
                                        job.next_run_at = next;
                                        job.last_status = Some("skipped".to_string());
                                        job.last_message = Some(
                                            "예정 시각이 30분 이상 지나 다음 주기로 이동했습니다."
                                                .to_string(),
                                        );
                                        skip_logs.push(ScheduleRunLog {
                                            id: format!("log_skip_{}_{}", now_ms, job.id),
                                            job_id: job.id.clone(),
                                            job_name: job.name.clone(),
                                            action: job.action,
                                            status: "skipped".to_string(),
                                            message: "예정 시각이 지나 다음 주기로 재설정했습니다."
                                                .to_string(),
                                            started_at: now_ms,
                                            finished_at: now_ms,
                                            post_id: None,
                                            deck_id: None,
                                            post_url: None,
                                        });
                                        changed_store = true;
                                    } else {
                                        // Advance next_run_at right away so it cannot double-fire
                                        job.next_run_at = if job.action == ScheduleActionKind::RunContentAgent {
                                            Some(now_ms + 3_600_000)
                                        } else {
                                            compute_next_run_at(
                                                &job.timing,
                                                now_dt,
                                                Some(now_ms),
                                                &mut rng,
                                            )
                                        };
                                        due_job_ids.push(job.id.clone());
                                        changed_store = true;
                                    }
                                }
                                _ => {}
                            }
                        }
                        for log in skip_logs {
                            push_run_log(&mut store, log);
                        }
                    }
                    upcoming_notices =
                        collect_upcoming_notifications(&store, now_ms, &mut notified_upcoming);
                    if changed_store {
                        let _ = save_scheduler_store_to(&path, &store);
                    }
                }
            }

            for notice in upcoming_notices {
                crate::send_desktop_notification(
                    &app,
                    "BlogPoster — 스케줄 실행 임박",
                    &format_upcoming_schedule_body(&notice),
                );
            }

            if changed_store {
                let _ = app.emit("scheduler-state-changed", "");
            }

            for job_id in due_job_ids {
                let _ = run_job_and_record(&app, &job_id, false).await;
            }

            let due_audit_agents = tokio::task::spawn_blocking(move || {
                crate::agent::find_due_audit_agent_ids_from(
                    &env_check::agent_store_file_path(),
                    &env_check::posts_file_path(),
                    now_ms,
                )
            })
            .await
            .unwrap_or_default();
            for agent_id in due_audit_agents {
                let _ = crate::agent::run_due_audits_scheduled(&app, &agent_id).await;
            }

            let notify = {
                let state = app.state::<AppState>();
                state.scheduler_notify.clone()
            };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(15)) => {}
                _ = notify.notified() => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn make_local(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> DateTime<Local> {
        let naive = chrono::NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(hh, mm, ss)
            .unwrap();
        Local.from_local_datetime(&naive).earliest().unwrap()
    }

    #[test]
    fn compute_next_run_weekdays_and_fixed_time() {
        let mut rng = StdRng::seed_from_u64(42);
        // 2026-12-15 is Tuesday (weekday = 2)
        let now = make_local(2026, 12, 15, 10, 0, 0);
        let timing = ScheduleTiming {
            cadence: CadenceKind::Weekdays,
            weekdays: vec![2, 4], // Tue, Thu
            interval_days: 1,
            time_mode: TimeWindowKind::Fixed,
            fixed_time: "09:30".to_string(), // Already passed today
            ..Default::default()
        };

        let next_ms = compute_next_run_at(&timing, now, None, &mut rng).unwrap();
        let next_dt = Local.timestamp_millis_opt(next_ms).unwrap();
        // Should pick Thursday 2026-12-17 at 09:30:00
        assert_eq!(next_dt.date_naive(), chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        assert_eq!(next_dt.time(), NaiveTime::from_hms_opt(9, 30, 0).unwrap());
    }

    #[test]
    fn compute_next_run_interval_days_respects_last_run() {
        let mut rng = StdRng::seed_from_u64(7);
        let now = make_local(2026, 12, 15, 8, 0, 0);
        let last_run = make_local(2026, 12, 14, 15, 0, 0).timestamp_millis();
        let timing = ScheduleTiming {
            cadence: CadenceKind::IntervalDays,
            weekdays: vec![],
            interval_days: 3,
            time_mode: TimeWindowKind::Fixed,
            fixed_time: "11:00".to_string(),
            ..Default::default()
        };

        let next_ms = compute_next_run_at(&timing, now, Some(last_run), &mut rng).unwrap();
        let next_dt = Local.timestamp_millis_opt(next_ms).unwrap();
        assert_eq!(next_dt.date_naive(), chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap());
        assert_eq!(next_dt.time(), NaiveTime::from_hms_opt(11, 0, 0).unwrap());
    }

    #[test]
    fn compute_next_run_random_range_clamps_within_window() {
        let mut rng = StdRng::seed_from_u64(99);
        let now = make_local(2026, 12, 15, 13, 30, 0);
        let timing = ScheduleTiming {
            cadence: CadenceKind::IntervalDays,
            weekdays: vec![],
            interval_days: 1,
            time_mode: TimeWindowKind::RandomRange,
            fixed_time: "09:00".to_string(),
            range_start: "10:00".to_string(),
            range_end: "14:00".to_string(),
        };

        for _ in 0..20 {
            let next_ms = compute_next_run_at(&timing, now, None, &mut rng).unwrap();
            let next_dt = Local.timestamp_millis_opt(next_ms).unwrap();
            assert_eq!(next_dt.date_naive(), now.date_naive());
            assert!(next_dt > now);
            assert!(next_dt.time() <= NaiveTime::from_hms_opt(14, 0, 0).unwrap());
        }
    }

    #[test]
    fn compute_next_run_empty_weekdays_returns_none() {
        let mut rng = StdRng::seed_from_u64(1);
        let now = make_local(2026, 12, 15, 8, 0, 0);
        let timing = ScheduleTiming {
            cadence: CadenceKind::Weekdays,
            weekdays: vec![],
            ..Default::default()
        };
        assert!(compute_next_run_at(&timing, now, None, &mut rng).is_none());
    }

    #[test]
    fn compose_instructions_merges_preset_job_and_item_prompts() {
        assert_eq!(compose_instructions(None, "   ", None), None);
        assert_eq!(
            compose_instructions(Some("  친근한 말투  "), "핵심 요약", Some("  메뉴 강조  ")),
            Some("친근한 말투\n\n핵심 요약\n\n메뉴 강조".to_string())
        );
    }

    #[test]
    fn pick_next_confirmed_unuploaded_post_uses_fifo_and_filters_target() {
        let posts = vec![
            SavedPost {
                id: "p_unconfirmed".into(),
                topic: "t".into(),
                title: "미승인".into(),
                html: "<p>1</p>".into(),
                tags: vec![],
                images: vec![],
                created_at: 100,
                updated_at: 100,
                business_id: Some("biz1".into()),
                confirmed: false,
                uploads: vec![],
            },
            SavedPost {
                id: "p_already_naver".into(),
                topic: "t".into(),
                title: "이미네이버".into(),
                html: "<p>2</p>".into(),
                tags: vec![],
                images: vec![],
                created_at: 150,
                updated_at: 150,
                business_id: Some("biz1".into()),
                confirmed: true,
                uploads: vec![UploadRecord {
                    platform: "naver".into(),
                    blog_name: "nb".into(),
                    account: None,
                    profile_id: None,
                    blog_url: None,
                    post_url: None,
                    mode: "publish".into(),
                    uploaded_at: 160,
                }],
            },
            SavedPost {
                id: "p_newer".into(),
                topic: "t".into(),
                title: "나중글".into(),
                html: "<p>3</p>".into(),
                tags: vec![],
                images: vec![],
                created_at: 300,
                updated_at: 300,
                business_id: Some("biz1".into()),
                confirmed: true,
                uploads: vec![],
            },
            SavedPost {
                id: "p_oldest".into(),
                topic: "t".into(),
                title: "가장먼저".into(),
                html: "<p>4</p>".into(),
                tags: vec![],
                images: vec![],
                created_at: 200,
                updated_at: 500,
                business_id: Some("biz1".into()),
                confirmed: true,
                uploads: vec![],
            },
        ];

        let picked_naver =
            pick_next_confirmed_unuploaded_post(&posts, Some("biz1"), "naver", None, None).unwrap();
        assert_eq!(picked_naver.id, "p_oldest");

        // On an extra Naver profile ("acc_sub1"), p_already_naver has not been uploaded yet.
        let picked_naver_sub = pick_next_confirmed_unuploaded_post(
            &posts,
            Some("biz1"),
            "naver",
            None,
            Some("acc_sub1"),
        )
        .unwrap();
        assert_eq!(picked_naver_sub.id, "p_already_naver");

        // On tistory, p_already_naver has not been uploaded yet and is older than p_oldest.
        let picked_tistory = pick_next_confirmed_unuploaded_post(
            &posts,
            Some("biz1"),
            "tistory",
            Some("https://my.tistory.com"),
            None,
        )
        .unwrap();
        assert_eq!(picked_tistory.id, "p_already_naver");

        // Different business has none
        assert!(pick_next_confirmed_unuploaded_post(&posts, Some("other"), "naver", None, None).is_none());
        assert!(pick_next_confirmed_unuploaded_post(&posts, None, "naver", None, None).is_none());
    }

    #[test]
    fn scheduler_store_round_trip_and_queue_selection() {
        let dir = std::env::temp_dir().join(format!("bp_sched_test_{}", now_epoch_ms()));
        let file = dir.join("scheduler.json");

        let mut store = SchedulerStore::default();
        store.jobs.push(ScheduleJob {
            id: "job1".into(),
            name: "매일 블로그".into(),
            enabled: true,
            action: ScheduleActionKind::GenerateAndUploadBlog,
            business_id: Some("biz1".into()),
            preset_id: None,
            topic: String::new(),
            custom_prompt: "SEO 팁 포함".into(),
            use_queue: true,
            queue_loop: false,
            queue: vec![
                ScheduleQueueItem {
                    id: "q1".into(),
                    topic: "첫째 날".into(),
                    custom_prompt: String::new(),
                    business_id: None,
                    preset_id: None,
                    completed: true,
                    completed_at: Some(1000),
                    last_result: None,
                },
                ScheduleQueueItem {
                    id: "q2".into(),
                    topic: "둘째 날".into(),
                    custom_prompt: "사진 느낌".into(),
                    business_id: None,
                    preset_id: None,
                    completed: false,
                    completed_at: None,
                    last_result: None,
                },
            ],
            blog_config: BlogJobConfig::default(),
            cardnews_config: CardNewsJobConfig::default(),
            upload_config: UploadJobConfig::default(),
            trend_config: TrendJobConfig::default(),
            shorts_config: ShortsJobConfig::default(),
            sns_upload_config: SnsUploadJobConfig::default(),
            video_upload_config: VideoUploadJobConfig::default(),
            timing: ScheduleTiming::default(),
            graph: Some(serde_json::json!({ "nodes": [], "edges": [] })),
            trend_report_id: None,
            agent_id: None,
            next_run_at: Some(99999),
            last_run_at: None,
            last_status: None,
            last_message: None,
            created_at: 1000,
            updated_at: 1000,
        });

        save_scheduler_store_to(&file, &store).unwrap();
        let loaded = load_scheduler_store_from(&file).unwrap();
        assert_eq!(loaded, store);
        assert_eq!(pick_next_queue_item_index(&loaded.jobs[0].queue), Some(1));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_scheduler_text_model_defaults_to_fast_model() {
        assert_eq!(
            resolve_scheduler_text_model(None).as_deref(),
            Some(DEFAULT_SCHEDULER_TEXT_MODEL)
        );
        assert_eq!(
            resolve_scheduler_text_model(Some("")).as_deref(),
            Some(DEFAULT_SCHEDULER_TEXT_MODEL)
        );
        assert_eq!(
            resolve_scheduler_text_model(Some("   ")).as_deref(),
            Some(DEFAULT_SCHEDULER_TEXT_MODEL)
        );
        assert_eq!(
            resolve_scheduler_text_model(Some(" gemini-4-carbon-low ")).as_deref(),
            Some("gemini-4-carbon-low")
        );
    }

    #[test]
    fn collect_upcoming_notifications_dedups_and_prunes() {
        let now_ms = 1_700_000_000_000i64;
        let make_job = |id: &str, name: &str, enabled: bool, next_run_at: Option<i64>| ScheduleJob {
            id: id.into(),
            name: name.into(),
            enabled,
            action: ScheduleActionKind::GenerateBlog,
            business_id: None,
            preset_id: None,
            topic: String::new(),
            custom_prompt: String::new(),
            use_queue: false,
            queue_loop: false,
            queue: vec![],
            blog_config: BlogJobConfig::default(),
            cardnews_config: CardNewsJobConfig::default(),
            upload_config: UploadJobConfig::default(),
            trend_config: TrendJobConfig::default(),
            shorts_config: ShortsJobConfig::default(),
            sns_upload_config: SnsUploadJobConfig::default(),
            video_upload_config: VideoUploadJobConfig::default(),
            timing: ScheduleTiming::default(),
            graph: None,
            trend_report_id: None,
            agent_id: None,
            next_run_at,
            last_run_at: None,
            last_status: None,
            last_message: None,
            created_at: 0,
            updated_at: 0,
        };

        let mut store = SchedulerStore {
            enabled: true,
            minimize_to_tray: true,
            jobs: vec![
                make_job("j_soon", "임박 작업", true, Some(now_ms + 5 * 60 * 1000)),
                make_job("j_later", "나중 작업", true, Some(now_ms + 15 * 60 * 1000)),
                make_job("j_off", "꺼진 작업", false, Some(now_ms + 3 * 60 * 1000)),
            ],
            logs: vec![],
        };
        let mut notified = HashMap::new();
        notified.insert("j_stale".into(), now_ms - 1000);

        let first = collect_upcoming_notifications(&store, now_ms, &mut notified);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].job_id, "j_soon");
        assert_eq!(first[0].remaining_minutes, 5);
        assert!(!notified.contains_key("j_stale"));

        // Repeat tick at same due_ms must not duplicate
        let repeat = collect_upcoming_notifications(&store, now_ms + 15_000, &mut notified);
        assert!(repeat.is_empty());

        // Rescheduled due_ms within 10 minutes fires again
        store.jobs[0].next_run_at = Some(now_ms + 9 * 60 * 1000);
        let rescheduled = collect_upcoming_notifications(&store, now_ms + 20_000, &mut notified);
        assert_eq!(rescheduled.len(), 1);
        assert_eq!(rescheduled[0].remaining_minutes, 9);

        // Disabled store suppresses and clears notified state
        store.enabled = false;
        let disabled = collect_upcoming_notifications(&store, now_ms + 30_000, &mut notified);
        assert!(disabled.is_empty());
        assert!(notified.is_empty());
    }

    #[test]
    fn agent_schedule_job_upsert_and_remove_round_trip() {
        let dir = std::env::temp_dir().join(format!("bp_sched_agent_test_{}", now_epoch_ms()));
        let file = dir.join("scheduler.json");

        upsert_agent_schedule_job_in(
            &file,
            "ag_1",
            "biz_1",
            "카페 에이전트",
            true,
            Some(1_800_000_000_000),
            "10:30",
            &[1, 3, 5],
        )
        .unwrap();

        let store = load_scheduler_store_from(&file).unwrap();
        assert_eq!(store.jobs.len(), 1);
        assert_eq!(store.jobs[0].id, "sched_agent_ag_1");
        assert_eq!(store.jobs[0].action, ScheduleActionKind::RunContentAgent);
        assert_eq!(store.jobs[0].agent_id.as_deref(), Some("ag_1"));
        assert_eq!(store.jobs[0].business_id.as_deref(), Some("biz_1"));
        assert_eq!(store.jobs[0].timing.fixed_time, "10:30");
        assert_eq!(store.jobs[0].timing.weekdays, vec![1, 3, 5]);
        assert_eq!(store.jobs[0].next_run_at, Some(1_800_000_000_000));

        // Update existing job with disabled flag clears next_run_at
        upsert_agent_schedule_job_in(
            &file,
            "ag_1",
            "biz_1",
            "카페 에이전트 수정",
            false,
            Some(1_900_000_000_000),
            "09:00",
            &[2, 4],
        )
        .unwrap();
        let store2 = load_scheduler_store_from(&file).unwrap();
        assert_eq!(store2.jobs.len(), 1);
        assert!(!store2.jobs[0].enabled);
        assert_eq!(store2.jobs[0].next_run_at, None);

        remove_agent_schedule_job_in(&file, "ag_1").unwrap();
        let store3 = load_scheduler_store_from(&file).unwrap();
        assert!(store3.jobs.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

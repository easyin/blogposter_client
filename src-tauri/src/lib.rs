pub mod agent;
pub mod business;
pub mod cardnews;
pub mod cdp;
pub mod clipboard;
pub mod env_check;
pub mod gemini;
pub mod image_fetch;
pub mod image_gen;
pub mod kie_chat;
pub mod motion;
pub mod platforms;
pub mod quality;
pub mod scheduler;
pub mod shorts;
pub mod trend;

use cdp::ChromeManager;
use chrono::Local;
use env_check::EnvStatus;
use gemini::{GenerateRequest, GeneratedPost};
use platforms::{Post, ProgressFn, PublishOptions, PublishResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::{Mutex, Notify};

pub const MAIN_TRAY_ID: &str = "main-tray";
const DEFAULT_TRAY_TOOLTIP: &str = "BlogPoster — 백그라운드 실행 중";

#[derive(Debug, Default)]
pub struct TrayProgressState {
    active: HashMap<String, (u8, String)>,
    last_source: Option<String>,
}

impl TrayProgressState {
    pub fn update(
        &mut self,
        source: &str,
        pct: Option<u8>,
        label: Option<&str>,
    ) -> (Option<String>, String) {
        let key = source.trim();
        if !key.is_empty() {
            match pct {
                Some(p) => {
                    let clean_label = label
                        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                        .unwrap_or_default();
                    self.active
                        .insert(key.to_string(), (p.min(100), clean_label));
                    self.last_source = Some(key.to_string());
                }
                None => {
                    self.active.remove(key);
                    if self.last_source.as_deref() == Some(key) {
                        self.last_source = None;
                    }
                }
            }
        }
        self.render()
    }

    pub fn render(&self) -> (Option<String>, String) {
        if self.active.is_empty() {
            return (None, DEFAULT_TRAY_TOOLTIP.to_string());
        }
        let primary_key = self
            .last_source
            .as_deref()
            .filter(|k| self.active.contains_key(*k))
            .or_else(|| self.active.keys().min().map(String::as_str));

        let Some(key) = primary_key else {
            return (None, DEFAULT_TRAY_TOOLTIP.to_string());
        };
        let (pct, label) = &self.active[key];
        let title = if self.active.len() > 1 {
            format!("{}% (+{})", pct, self.active.len() - 1)
        } else {
            format!("{}%", pct)
        };
        let tooltip = if label.is_empty() {
            format!("BlogPoster — 생성 진행 중 ({}%)", pct)
        } else {
            format!("BlogPoster — {} ({}%)", label, pct)
        };
        (Some(title), tooltip)
    }
}

pub struct AppState {
    pub chrome: Mutex<ChromeManager>,
    pub cancel_gen: tokio::sync::watch::Sender<u64>,
    pub scheduler_store_lock: Mutex<()>,
    pub scheduler_exec_lock: Mutex<()>,
    pub agent_store_lock: Mutex<()>,
    pub running_job: Mutex<Option<scheduler::RunningJobInfo>>,
    pub running_agent_id: std::sync::Mutex<Option<String>>,
    pub scheduler_notify: Arc<Notify>,
    pub minimize_to_tray: AtomicBool,
    pub allow_exit: AtomicBool,
    pub tray_progress: std::sync::Mutex<TrayProgressState>,
}

impl Default for AppState {
    fn default() -> Self {
        let (cancel_gen, _) = tokio::sync::watch::channel(0);
        Self {
            chrome: Mutex::new(ChromeManager::default()),
            cancel_gen,
            scheduler_store_lock: Mutex::new(()),
            scheduler_exec_lock: Mutex::new(()),
            agent_store_lock: Mutex::new(()),
            running_job: Mutex::new(None),
            running_agent_id: std::sync::Mutex::new(None),
            scheduler_notify: Arc::new(Notify::new()),
            minimize_to_tray: AtomicBool::new(true),
            allow_exit: AtomicBool::new(false),
            tray_progress: std::sync::Mutex::new(TrayProgressState::default()),
        }
    }
}

async fn build_scheduler_snapshot(
    state: &AppState,
    store: scheduler::SchedulerStore,
) -> scheduler::SchedulerStatusSnapshot {
    let running_job = state.running_job.lock().await.clone();
    let running_job_id = running_job.as_ref().map(|r| r.job_id.clone());
    scheduler::SchedulerStatusSnapshot {
        store,
        running_job_id,
        running_job,
    }
}

pub async fn run_cancellable<T, F>(
    cancel_gen: &tokio::sync::watch::Sender<u64>,
    fut: F,
) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    let mut rx = cancel_gen.subscribe();
    let start_gen = *rx.borrow_and_update();
    tokio::select! {
        res = fut => res,
        _ = rx.wait_for(|&v| v != start_gen) => {
            Err("CANCELLED|사용자가 작업을 중단했습니다.".to_string())
        }
    }
}

#[tauri::command]
fn cancel_active_task(state: State<'_, AppState>) {
    state.cancel_gen.send_modify(|v| *v = v.wrapping_add(1));
}

#[derive(Debug, Clone, Serialize)]
pub struct AiAuthResult {
    pub authenticated: bool,
    pub message: String,
}

async fn check_env_async() -> Result<EnvStatus, String> {
    tokio::task::spawn_blocking(env_check::check_environment)
        .await
        .map_err(|e| format!("환경 확인 작업 실패: {}", e))
}

#[tauri::command]
async fn check_environment() -> Result<EnvStatus, String> {
    check_env_async().await
}

fn resolve_ai_cli_option_for_command(
    env: &EnvStatus,
    provider: Option<&str>,
) -> Option<(env_check::AiCliKind, String)> {
    let target_kind = provider
        .and_then(env_check::AiCliKind::from_id)
        .or_else(|| env_check::AiCliKind::from_id(&env.active_ai_cli))
        .unwrap_or_default();
    let opt = env
        .ai_cli_options
        .iter()
        .find(|o| o.id == target_kind.as_id())?;
    let path = opt.path.clone()?;
    Some((target_kind, path))
}

#[tauri::command]
async fn load_ai_settings() -> Result<env_check::AiCliSettings, String> {
    tokio::task::spawn_blocking(|| {
        env_check::load_ai_settings_from(&env_check::ai_settings_file_path())
    })
    .await
    .map_err(|e| format!("AI CLI 설정 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn save_ai_settings(settings: env_check::AiCliSettings) -> Result<EnvStatus, String> {
    tokio::task::spawn_blocking(move || {
        env_check::save_ai_settings_to(&env_check::ai_settings_file_path(), &settings)?;
        Ok::<EnvStatus, String>(env_check::check_environment())
    })
    .await
    .map_err(|e| format!("AI CLI 설정 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn verify_ai_auth(provider: Option<String>) -> Result<AiAuthResult, String> {
    let env = check_env_async().await?;
    let Some((kind, cli_path)) = resolve_ai_cli_option_for_command(&env, provider.as_deref()) else {
        return Ok(AiAuthResult {
            authenticated: false,
            message: "선택한 AI CLI 프로그램이 설치되어 있지 않습니다.".to_string(),
        });
    };
    let (authenticated, message) = env_check::verify_ai_cli_auth_live(kind, &cli_path).await;
    Ok(AiAuthResult {
        authenticated,
        message,
    })
}

#[tauri::command]
async fn open_ai_login(provider: Option<String>) -> Result<String, String> {
    let env = check_env_async().await?;
    let (kind, cli_path) = resolve_ai_cli_option_for_command(&env, provider.as_deref())
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 먼저 설치 안내를 따라 설치해 주세요.".to_string())?;
    tokio::task::spawn_blocking(move || env_check::launch_ai_cli_login_terminal(kind, &cli_path))
        .await
        .map_err(|e| format!("로그인 터미널 실행 실패: {}", e))?
}

#[derive(Debug, Clone, Serialize)]
pub struct BrowserProfileInfo {
    pub profile_dir: String,
    pub exists: bool,
    pub business_id: Option<String>,
    pub profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusinessBrowserProfileSummary {
    pub profile_id: Option<String>,
    pub is_default: bool,
    pub platform: String,
    pub label: String,
    pub note: String,
    pub account: Option<String>,
    pub accounts: HashMap<String, String>,
    pub profile_dir: String,
    pub exists: bool,
}

#[tauri::command]
async fn list_business_browser_profiles(
    business_id: Option<String>,
) -> Result<Vec<BusinessBrowserProfileSummary>, String> {
    tokio::task::spawn_blocking(move || {
        let cleaned_biz = business_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let biz = cleaned_biz.as_deref().and_then(|bid| {
            business::load_businesses_from(&env_check::businesses_file_path())
                .ok()
                .and_then(|list| list.into_iter().find(|b| b.id == bid))
        });

        let default_dir = env_check::profile_dir_for(cleaned_biz.as_deref(), None);
        let default_label = match &biz {
            Some(b) => format!("{} 기본 프로필", b.name.trim()),
            None => "공용 기본 프로필".to_string(),
        };

        let mut out = vec![BusinessBrowserProfileSummary {
            profile_id: None,
            is_default: true,
            platform: "all".to_string(),
            label: default_label,
            note: "이 업체의 기본 전용 Chrome 프로필".to_string(),
            account: None,
            accounts: HashMap::new(),
            profile_dir: default_dir.to_string_lossy().to_string(),
            exists: default_dir.exists(),
        }];

        if let Some(b) = biz {
            for ep in b.extra_profiles {
                let dir = env_check::profile_dir_for(Some(&b.id), Some(&ep.id));
                out.push(BusinessBrowserProfileSummary {
                    profile_id: Some(ep.id),
                    is_default: false,
                    platform: ep.platform,
                    label: ep.label,
                    note: ep.note,
                    account: ep.account,
                    accounts: ep.accounts,
                    profile_dir: dir.to_string_lossy().to_string(),
                    exists: dir.exists(),
                });
            }
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("브라우저 프로필 목록 조회 실패: {}", e))?
}

#[tauri::command]
async fn open_browser_profile_window(
    state: State<'_, AppState>,
    business_id: Option<String>,
    profile_id: Option<String>,
    url: Option<String>,
) -> Result<String, String> {
    let target_url = url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_external_url)
        .transpose()?
        .unwrap_or_else(|| "https://www.google.com/".to_string());
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다.".to_string())?;
    let profile_dir = env_check::profile_dir_for(business_id.as_deref(), profile_id.as_deref());

    let mut mgr = state.chrome.lock().await;
    let ensured = mgr
        .ensure_running(&chrome_path, &profile_dir, Some(&target_url))
        .await?;
    if !ensured.newly_launched {
        if let Ok(tab) = cdp::new_tab(ensured.port, &target_url).await {
            let _ = cdp::activate_tab(ensured.port, &tab.id).await;
        }
    }
    Ok(format!(
        "전용 Chrome 프로필을 열었습니다 ({}).",
        profile_dir.to_string_lossy()
    ))
}

#[tauri::command]
async fn get_browser_profile_info(
    business_id: Option<String>,
    profile_id: Option<String>,
) -> Result<BrowserProfileInfo, String> {
    tokio::task::spawn_blocking(move || {
        let cleaned_biz = business_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let cleaned_prof = profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let dir = env_check::profile_dir_for(cleaned_biz.as_deref(), cleaned_prof.as_deref());
        BrowserProfileInfo {
            profile_dir: dir.to_string_lossy().to_string(),
            exists: dir.exists(),
            business_id: cleaned_biz,
            profile_id: cleaned_prof,
        }
    })
    .await
    .map_err(|e| format!("프로필 정보 조회 실패: {}", e))
}

#[tauri::command]
async fn delete_browser_profile_dir(
    business_id: Option<String>,
    profile_id: String,
) -> Result<(), String> {
    let clean_prof = profile_id.trim().to_string();
    if clean_prof.is_empty() {
        return Err("INVALID_INPUT|삭제할 추가 계정 프로필 ID가 비어 있습니다.".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let dir = env_check::profile_dir_for(business_id.as_deref(), Some(&clean_prof));
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("프로필 폴더 삭제 실패: {}", e))?
}

#[tauri::command]
async fn open_login_browser(
    state: State<'_, AppState>,
    platform: String,
    business_id: Option<String>,
    profile_id: Option<String>,
) -> Result<String, String> {
    let plat = platforms::get_platform(&platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;
    let profile_dir = env_check::profile_dir_for(business_id.as_deref(), profile_id.as_deref());

    let mut mgr = state.chrome.lock().await;
    let ensured = mgr
        .ensure_running(
            &chrome_path,
            &profile_dir,
            Some(plat.login_url()),
        )
        .await?;

    // Only open a new login tab when reusing an already-running Chrome instance;
    // a freshly launched Chrome already opens `plat.login_url()` in its first tab.
    if !ensured.newly_launched {
        let targets = cdp::list_targets(ensured.port).await.unwrap_or_default();
        let login_host = url::Url::parse(plat.login_url())
            .ok()
            .and_then(|u| u.host_str().map(str::to_string));
        let already_has_login = targets.iter().any(|t| match login_host.as_deref() {
            Some(host) => t.url.contains(host),
            None => t.url == plat.login_url(),
        });
        if !already_has_login {
            if let Ok(tab) = cdp::new_tab(ensured.port, plat.login_url()).await {
                let _ = cdp::activate_tab(ensured.port, &tab.id).await;
            }
        }
    }

    Ok(format!(
        "전용 Chrome 프로필로 {} 로그인 창을 열었습니다. 로그인 후 '로그인 상태 유지'를 체크해 주세요.",
        plat.display_name()
    ))
}

pub(crate) async fn check_platform_login_with_state(
    state: &AppState,
    platform: &str,
    business_id: Option<&str>,
    profile_id: Option<&str>,
) -> Result<platforms::PlatformAuthStatus, String> {
    let plat = platforms::get_platform(platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;
    let profile_dir = env_check::profile_dir_for(business_id, profile_id);

    let mut mgr = state.chrome.lock().await;
    if let Some(port) = mgr.existing_port(&profile_dir).await {
        return plat.check_login(port).await;
    }

    let ephemeral = cdp::EphemeralChrome::launch_headless(&chrome_path, &profile_dir).await?;
    let res = plat.check_login(ephemeral.port).await;
    ephemeral.close().await;
    res
}

#[tauri::command]
async fn check_platform_login(
    state: State<'_, AppState>,
    platform: String,
    business_id: Option<String>,
    profile_id: Option<String>,
) -> Result<platforms::PlatformAuthStatus, String> {
    check_platform_login_with_state(
        &state,
        &platform,
        business_id.as_deref(),
        profile_id.as_deref(),
    )
    .await
}

#[tauri::command]
async fn generate_post(
    state: State<'_, AppState>,
    req: GenerateRequest,
) -> Result<GeneratedPost, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;

    run_cancellable(&state.cancel_gen, gemini::generate_with_cli(&agy_path, &req)).await
}

#[tauri::command]
async fn publish_post(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    platform: String,
    post: Post,
    options: PublishOptions,
    business_id: Option<String>,
    profile_id: Option<String>,
) -> Result<PublishResult, String> {
    let plat = platforms::get_platform(&platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;
    let profile_dir = env_check::profile_dir_for(business_id.as_deref(), profile_id.as_deref());

    let port = {
        let mut mgr = state.chrome.lock().await;
        mgr.ensure_running(&chrome_path, &profile_dir, None)
            .await?
            .port
    };

    let app_handle = app.clone();
    let on_progress: ProgressFn = Box::new(move |msg: &str| {
        let _ = app_handle.emit("post-progress", msg);
    });

    run_cancellable(
        &state.cancel_gen,
        plat.publish(port, &post, &options, &on_progress),
    )
    .await
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstructionPreset {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub business_id: Option<String>,
}

pub fn load_presets_from(path: &Path) -> Result<Vec<InstructionPreset>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("프리셋 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(&raw).map_err(|e| format!("프리셋 JSON 파싱 실패: {}", e))
}

pub fn save_presets_to(path: &Path, presets: &[InstructionPreset]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("프리셋 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(presets)
        .map_err(|e| format!("프리셋 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| format!("프리셋 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path).map_err(|e| format!("프리셋 파일 저장 실패: {}", e))
}

pub fn delete_presets_for_business_in(
    path: &Path,
    business_id: &str,
) -> Result<Vec<InstructionPreset>, String> {
    let mut presets = load_presets_from(path)?;
    let before = presets.len();
    presets.retain(|p| p.business_id.as_deref() != Some(business_id));
    if presets.len() != before {
        save_presets_to(path, &presets)?;
    }
    Ok(presets)
}

#[tauri::command]
async fn load_instruction_presets() -> Result<Vec<InstructionPreset>, String> {
    tokio::task::spawn_blocking(|| load_presets_from(&env_check::presets_file_path()))
        .await
        .map_err(|e| format!("프리셋 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn save_instruction_presets(presets: Vec<InstructionPreset>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || save_presets_to(&env_check::presets_file_path(), &presets))
        .await
        .map_err(|e| format!("프리셋 저장 작업 실패: {}", e))?
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UploadRecord {
    pub platform: String,
    pub blog_name: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub blog_url: Option<String>,
    #[serde(default)]
    pub post_url: Option<String>,
    pub mode: String,
    pub uploaded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPost {
    pub id: String,
    #[serde(default)]
    pub topic: String,
    pub title: String,
    pub html: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub images: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub uploads: Vec<UploadRecord>,
}

pub fn load_posts_from(path: &Path) -> Result<Vec<SavedPost>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("저장된 글 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut posts: Vec<SavedPost> =
        serde_json::from_str(&raw).map_err(|e| format!("저장된 글 JSON 파싱 실패: {}", e))?;
    posts.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(posts)
}

pub fn save_posts_to(path: &Path, posts: &[SavedPost]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("글 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(posts)
        .map_err(|e| format!("글 데이터 직렬화 실패: {}", e))?;
    // Write to a sibling temp file then rename atomically so a crash never truncates posts.json.
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json).map_err(|e| format!("글 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path).map_err(|e| format!("글 파일 저장 실패: {}", e))
}

pub fn upsert_post_in(path: &Path, mut incoming: SavedPost) -> Result<SavedPost, String> {
    if incoming.id.trim().is_empty() {
        return Err("INVALID_INPUT|저장할 글 ID가 비어 있습니다.".to_string());
    }
    let mut posts = load_posts_from(path)?;
    if let Some(existing) = posts.iter_mut().find(|p| p.id == incoming.id) {
        existing.topic = incoming.topic;
        existing.title = incoming.title;
        existing.html = incoming.html;
        existing.tags = incoming.tags;
        existing.images = incoming.images;
        existing.updated_at = incoming.updated_at;
        existing.confirmed = incoming.confirmed;
        if incoming.business_id.is_some() {
            existing.business_id = incoming.business_id;
        }
        incoming = existing.clone();
    } else {
        if incoming.created_at == 0 {
            incoming.created_at = incoming.updated_at;
        }
        posts.push(incoming.clone());
    }
    posts.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_posts_to(path, &posts)?;
    Ok(incoming)
}

pub fn delete_post_in(path: &Path, id: &str) -> Result<Vec<SavedPost>, String> {
    let mut posts = load_posts_from(path)?;
    posts.retain(|p| p.id != id);
    save_posts_to(path, &posts)?;
    Ok(posts)
}

pub fn set_post_confirmed_in(
    path: &Path,
    post_id: &str,
    confirmed: bool,
) -> Result<SavedPost, String> {
    let mut posts = load_posts_from(path)?;
    let target = posts
        .iter_mut()
        .find(|p| p.id == post_id)
        .ok_or_else(|| format!("저장된 글을 찾지 못했습니다: {}", post_id))?;
    target.confirmed = confirmed;
    let updated = target.clone();
    save_posts_to(path, &posts)?;
    Ok(updated)
}

pub fn record_post_upload_in(
    path: &Path,
    post_id: &str,
    record: UploadRecord,
) -> Result<SavedPost, String> {
    let mut posts = load_posts_from(path)?;
    let target = posts
        .iter_mut()
        .find(|p| p.id == post_id)
        .ok_or_else(|| format!("저장된 글을 찾지 못했습니다: {}", post_id))?;
    if record.uploaded_at > target.updated_at {
        target.updated_at = record.uploaded_at;
    }
    target.uploads.push(record);
    let updated = target.clone();
    posts.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_posts_to(path, &posts)?;
    Ok(updated)
}

pub fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("열 수 있는 URL이 비어 있습니다.".to_string());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| "올바른 형식의 웹 주소가 아닙니다.".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("http 또는 https 주소만 열 수 있습니다.".to_string());
    }
    Ok(parsed.to_string())
}

#[derive(Debug, Clone, Deserialize)]
pub struct FunnelValidationRequest {
    pub step: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub target_count: usize,
    #[serde(default)]
    pub blog_urls: Vec<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub manual_blog_input: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FunnelValidationResult {
    pub valid: bool,
    pub message: Option<String>,
    pub normalized: Option<String>,
}

/// Validates a single Progressive Disclosure funnel step for Optimistic UI rollback.
pub fn validate_funnel_step_sync(req: &FunnelValidationRequest) -> FunnelValidationResult {
    let fail = |msg: String| FunnelValidationResult {
        valid: false,
        message: Some(msg),
        normalized: None,
    };

    match req.step.as_str() {
        "topic" => {
            let trimmed = req.topic.trim();
            if trimmed.is_empty() {
                return fail("글 주제를 입력해 주세요.".to_string());
            }
            if trimmed.chars().any(|c| c.is_control()) {
                return fail("주제에 사용할 수 없는 제어 문자가 포함되어 있습니다.".to_string());
            }
            let len = trimmed.chars().count();
            if len < 2 {
                return fail("주제는 2글자 이상 입력해 주세요.".to_string());
            }
            if len > 200 {
                return fail("주제는 200자 이내로 입력해 주세요.".to_string());
            }
            FunnelValidationResult {
                valid: true,
                message: None,
                normalized: Some(trimmed.to_string()),
            }
        }
        "targets" => {
            if req.target_count == 0 {
                return fail("포스팅할 블로그를 1개 이상 선택해 주세요.".to_string());
            }
            for raw in &req.blog_urls {
                if !raw.trim().is_empty() {
                    if let Err(err) = validate_external_url(raw) {
                        return fail(format!("선택한 블로그 주소가 올바르지 않습니다: {}", err));
                    }
                }
            }
            FunnelValidationResult {
                valid: true,
                message: None,
                normalized: None,
            }
        }
        "options" => {
            if let Some(raw_model) = req.model.as_deref() {
                let trimmed = raw_model.trim();
                if !trimmed.is_empty() {
                    if trimmed.chars().any(|c| {
                        c.is_whitespace()
                            || c.is_control()
                            || matches!(c, ';' | '|' | '&' | '$' | '`')
                    }) {
                        return fail("AI 모델 이름에 공백이나 특수 문자를 사용할 수 없습니다.".to_string());
                    }
                    return FunnelValidationResult {
                        valid: true,
                        message: None,
                        normalized: Some(trimmed.to_string()),
                    };
                }
            }
            FunnelValidationResult {
                valid: true,
                message: None,
                normalized: None,
            }
        }
        "manual_tistory" => {
            let raw = req.manual_blog_input.as_deref().unwrap_or("");
            match platforms::tistory::normalize_tistory_base_url(raw) {
                Ok(url) => FunnelValidationResult {
                    valid: true,
                    message: None,
                    normalized: Some(url),
                },
                Err(err) => {
                    let clean = err
                        .strip_prefix("INVALID_INPUT|")
                        .unwrap_or(&err)
                        .split('|')
                        .next()
                        .unwrap_or(&err)
                        .to_string();
                    fail(clean)
                }
            }
        }
        other => fail(format!("알 수 없는 단계입니다: {}", other)),
    }
}

#[tauri::command]
async fn validate_funnel_step(req: FunnelValidationRequest) -> Result<FunnelValidationResult, String> {
    tokio::task::spawn_blocking(move || validate_funnel_step_sync(&req))
        .await
        .map_err(|e| format!("단계 검증 작업 실패: {}", e))
}

#[tauri::command]
async fn load_posts() -> Result<Vec<SavedPost>, String> {
    tokio::task::spawn_blocking(|| load_posts_from(&env_check::posts_file_path()))
        .await
        .map_err(|e| format!("저장된 글 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn upsert_post(post: SavedPost) -> Result<SavedPost, String> {
    tokio::task::spawn_blocking(move || upsert_post_in(&env_check::posts_file_path(), post))
        .await
        .map_err(|e| format!("글 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn delete_post(id: String) -> Result<Vec<SavedPost>, String> {
    tokio::task::spawn_blocking(move || delete_post_in(&env_check::posts_file_path(), &id))
        .await
        .map_err(|e| format!("글 삭제 작업 실패: {}", e))?
}

#[tauri::command]
async fn set_post_confirmed(post_id: String, confirmed: bool) -> Result<SavedPost, String> {
    tokio::task::spawn_blocking(move || {
        set_post_confirmed_in(&env_check::posts_file_path(), &post_id, confirmed)
    })
    .await
    .map_err(|e| format!("글 승인 상태 변경 실패: {}", e))?
}

#[tauri::command]
async fn record_post_upload(post_id: String, record: UploadRecord) -> Result<SavedPost, String> {
    tokio::task::spawn_blocking(move || {
        record_post_upload_in(&env_check::posts_file_path(), &post_id, record)
    })
    .await
    .map_err(|e| format!("업로드 기록 저장 실패: {}", e))?
}

#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    let validated = validate_external_url(&url)?;
    tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(&validated)
                .spawn()
                .map_err(|e| format!("브라우저 열기 실패: {}", e))?;
            Ok(())
        }
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", &validated])
                .spawn()
                .map_err(|e| format!("브라우저 열기 실패: {}", e))?;
            Ok(())
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            std::process::Command::new("xdg-open")
                .arg(&validated)
                .spawn()
                .map_err(|e| format!("브라우저 열기 실패: {}", e))?;
            Ok(())
        }
    })
    .await
    .map_err(|e| format!("브라우저 실행 작업 실패: {}", e))?
}

#[tauri::command]
async fn open_in_dedicated_chrome(
    state: State<'_, AppState>,
    url: String,
    business_id: Option<String>,
    profile_id: Option<String>,
) -> Result<(), String> {
    let validated = validate_external_url(&url)?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다.".to_string())?;
    let profile_dir = env_check::profile_dir_for(business_id.as_deref(), profile_id.as_deref());

    let mut mgr = state.chrome.lock().await;
    let ensured = mgr
        .ensure_running(&chrome_path, &profile_dir, Some(&validated))
        .await?;

    if !ensured.newly_launched {
        let tab = cdp::new_tab(ensured.port, &validated).await?;
        let _ = cdp::activate_tab(ensured.port, &tab.id).await;
    }
    Ok(())
}

#[tauri::command]
async fn fetch_web_images(
    state: State<'_, AppState>,
    query: String,
    count: usize,
) -> Result<Vec<image_fetch::FetchedImage>, String> {
    run_cancellable(&state.cancel_gen, image_fetch::fetch_web_images(&query, count)).await
}

#[tauri::command]
async fn load_image_settings() -> Result<image_gen::ImageSettings, String> {
    tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn save_image_settings(
    settings: image_gen::ImageSettings,
) -> Result<image_gen::ImageSettings, String> {
    tokio::task::spawn_blocking(move || {
        image_gen::save_image_settings_to(&env_check::image_settings_file_path(), &settings)
    })
    .await
    .map_err(|e| format!("이미지 설정 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn check_image_provider_balance(
    provider: String,
    api_key: Option<String>,
) -> Result<image_gen::BalanceResult, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))??;

    let prov = provider.trim().to_ascii_lowercase();
    let key = match api_key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
        Some(k) => k,
        None => match prov.as_str() {
            "deapi" => settings.deapi_api_key,
            "kie" => settings.kie_api_key,
            _ => String::new(),
        },
    };

    match prov.as_str() {
        "deapi" => image_gen::fetch_deapi_balance(&key).await,
        "kie" => image_gen::fetch_kie_balance(&key).await,
        other => Err(format!(
            "INVALID_INPUT|잔액 조회를 지원하지 않는 플랫폼입니다: {}",
            other
        )),
    }
}

#[tauri::command]
async fn list_image_models(provider: String) -> Result<Vec<image_gen::ImageModelInfo>, String> {
    let prov = provider.trim().to_ascii_lowercase();
    match prov.as_str() {
        "deapi" => {
            let settings = tokio::task::spawn_blocking(|| {
                image_gen::load_image_settings_from(&env_check::image_settings_file_path())
            })
            .await
            .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))??;
            let key_opt = if settings.deapi_api_key.trim().is_empty() {
                None
            } else {
                Some(settings.deapi_api_key)
            };
            Ok(image_gen::fetch_deapi_models(key_opt.as_deref()).await)
        }
        "kie" => Ok(image_gen::kie_models()),
        other => Err(format!(
            "INVALID_INPUT|지원하지 않는 이미지 플랫폼입니다: {}",
            other
        )),
    }
}

#[tauri::command]
async fn get_image_model_price(
    provider: String,
    model: String,
    width: Option<u32>,
    height: Option<u32>,
    steps: Option<u32>,
    guidance: Option<f64>,
) -> Result<image_gen::ModelPriceResult, String> {
    let prov = provider.trim().to_ascii_lowercase();
    match prov.as_str() {
        "deapi" => {
            let settings = tokio::task::spawn_blocking(|| {
                image_gen::load_image_settings_from(&env_check::image_settings_file_path())
            })
            .await
            .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))??;
            let key_opt = if settings.deapi_api_key.trim().is_empty() {
                None
            } else {
                Some(settings.deapi_api_key)
            };
            Ok(image_gen::fetch_deapi_price(
                key_opt.as_deref(),
                &model,
                width.unwrap_or(1024),
                height.unwrap_or(768),
                steps.unwrap_or(4),
                guidance,
            )
            .await)
        }
        "kie" => Ok(image_gen::kie_model_price(&model)),
        other => Err(format!(
            "INVALID_INPUT|단가 조회를 지원하지 않는 플랫폼입니다: {}",
            other
        )),
    }
}

#[tauri::command]
async fn generate_ai_images(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    provider: String,
    model: Option<String>,
    prompts: Vec<image_gen::ImagePromptInput>,
) -> Result<Vec<image_gen::GeneratedImageResult>, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))??;

    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("image-progress", msg);
    };

    run_cancellable(
        &state.cancel_gen,
        image_gen::generate_images_batch(
            &provider,
            model.as_deref(),
            &prompts,
            &settings,
            &on_progress,
        ),
    )
    .await
}

#[tauri::command]
async fn load_businesses() -> Result<Vec<business::BusinessProfile>, String> {
    tokio::task::spawn_blocking(|| {
        business::load_businesses_from(&env_check::businesses_file_path())
    })
    .await
    .map_err(|e| format!("업체정보 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn upsert_business(
    profile: business::BusinessProfile,
) -> Result<business::BusinessProfile, String> {
    tokio::task::spawn_blocking(move || {
        let path = env_check::businesses_file_path();
        let prev_profiles = business::load_businesses_from(&path)
            .unwrap_or_default()
            .into_iter()
            .find(|b| b.id == profile.id.trim())
            .map(|b| b.extra_profiles)
            .unwrap_or_default();
        let saved = business::upsert_business_in(&path, profile)?;
        let kept_ids: std::collections::HashSet<&str> = saved
            .extra_profiles
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        for old in prev_profiles {
            if !kept_ids.contains(old.id.as_str()) {
                let dir = env_check::profile_dir_for(Some(&saved.id), Some(&old.id));
                if dir.exists() {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            }
        }
        Ok(saved)
    })
    .await
    .map_err(|e| format!("업체정보 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn delete_business(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<business::BusinessProfile>, String> {
    let biz_id = id.clone();
    let remaining = tokio::task::spawn_blocking(move || {
        let remaining = business::delete_business_in(
            &env_check::businesses_file_path(),
            &env_check::business_images_dir(),
            &id,
        )?;
        env_check::remove_business_chrome_profiles(&id);
        let _ = delete_presets_for_business_in(&env_check::presets_file_path(), &id);
        Ok::<_, String>(remaining)
    })
    .await
    .map_err(|e| format!("업체정보 삭제 작업 실패: {}", e))??;

    let removed_agent_ids = {
        let _ag_guard = state.agent_store_lock.lock().await;
        let bid = biz_id.clone();
        tokio::task::spawn_blocking(move || {
            agent::remove_agents_for_business_in(&env_check::agent_store_file_path(), &bid)
        })
        .await
        .map_err(|e| format!("연동 에이전트 정리 실패: {}", e))?
        .unwrap_or_default()
    };

    if !removed_agent_ids.is_empty() {
        for aid in &removed_agent_ids {
            agent::remove_agent_history_file(aid);
        }
        let _sc_guard = state.scheduler_store_lock.lock().await;
        let ids_copy = removed_agent_ids.clone();
        let _ = tokio::task::spawn_blocking(move || {
            scheduler::remove_agent_schedule_jobs_for_ids_in(
                &env_check::scheduler_file_path(),
                &ids_copy,
            )
        })
        .await;
        state.scheduler_notify.notify_one();
        let _ = app.emit("agent-store-updated", "");
        let _ = app.emit("scheduler-state-changed", "");
    }

    Ok(remaining)
}

#[tauri::command]
async fn import_business_images(
    business_id: String,
    paths: Vec<String>,
) -> Result<Vec<business::ImportedBusinessImage>, String> {
    tokio::task::spawn_blocking(move || {
        business::import_business_images_into(
            &env_check::business_images_dir(),
            &business_id,
            &paths,
        )
    })
    .await
    .map_err(|e| format!("업체 이미지 가져오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn read_image_thumbnail(path: String) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("이미지 경로가 비어 있습니다.".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let img = image::open(&trimmed)
            .map_err(|e| format!("이미지를 여는 중 오류가 발생했습니다 ({}): {}", trimmed, e))?;
        image_fetch::build_thumb_data_url(&img)
            .ok_or_else(|| "이미지 썸네일을 생성하지 못했습니다.".to_string())
    })
    .await
    .map_err(|e| format!("썸네일 작업 실패: {}", e))?
}

#[tauri::command]
async fn load_cardnews_config() -> Result<cardnews::CardNewsConfigResponse, String> {
    tokio::task::spawn_blocking(|| {
        cardnews::load_cardnews_config_from(&env_check::cardnews_config_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn save_cardnews_config(
    config: cardnews::CardNewsConfig,
) -> Result<cardnews::CardNewsConfigResponse, String> {
    tokio::task::spawn_blocking(move || {
        cardnews::save_cardnews_config_to(&env_check::cardnews_config_file_path(), config)
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn load_cardnews_decks() -> Result<Vec<cardnews::CardNewsDeck>, String> {
    tokio::task::spawn_blocking(|| {
        cardnews::load_decks_from(&env_check::cardnews_decks_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 보관함 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn upsert_cardnews_deck(
    deck: cardnews::CardNewsDeck,
) -> Result<cardnews::CardNewsDeck, String> {
    tokio::task::spawn_blocking(move || {
        cardnews::upsert_deck_in(&env_check::cardnews_decks_file_path(), deck)
    })
    .await
    .map_err(|e| format!("카드뉴스 저장 작업 실패: {}", e))?
}

#[tauri::command]
async fn delete_cardnews_deck(id: String) -> Result<Vec<cardnews::CardNewsDeck>, String> {
    tokio::task::spawn_blocking(move || {
        cardnews::delete_deck_in(
            &env_check::cardnews_decks_file_path(),
            &env_check::cardnews_images_dir(),
            &id,
        )
    })
    .await
    .map_err(|e| format!("카드뉴스 삭제 작업 실패: {}", e))?
}

#[tauri::command]
async fn draft_cardnews_mode(
    state: State<'_, AppState>,
    req: cardnews::DraftCardNewsModeRequest,
) -> Result<cardnews::CardNewsModeDraft, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;
    let config = tokio::task::spawn_blocking(|| {
        cardnews::load_cardnews_config_from(&env_check::cardnews_config_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 불러오기 작업 실패: {}", e))??;

    run_cancellable(
        &state.cancel_gen,
        cardnews::draft_cardnews_mode(&agy_path, &req, &config),
    )
    .await
}

#[tauri::command]
async fn plan_cardnews_deck(
    state: State<'_, AppState>,
    req: cardnews::PlanCardNewsRequest,
) -> Result<cardnews::PlanCardNewsResponse, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;
    let config = tokio::task::spawn_blocking(|| {
        cardnews::load_cardnews_config_from(&env_check::cardnews_config_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 불러오기 작업 실패: {}", e))??;

    run_cancellable(
        &state.cancel_gen,
        cardnews::plan_cardnews_deck(&agy_path, &req, &config),
    )
    .await
}

#[tauri::command]
async fn split_cardnews_series(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: cardnews::SplitSeriesRequest,
) -> Result<cardnews::SplitSeriesResponse, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;
    let config = tokio::task::spawn_blocking(|| {
        cardnews::load_cardnews_config_from(&env_check::cardnews_config_file_path())
    })
    .await
    .map_err(|e| format!("카드뉴스 설정 불러오기 작업 실패: {}", e))??;

    let app_handle = app.clone();
    let on_progress = move |prog: cardnews::SeriesSplitProgress| {
        let _ = app_handle.emit("cardnews-series-progress", prog);
    };

    run_cancellable(
        &state.cancel_gen,
        cardnews::split_cardnews_series(&agy_path, &req, &config, &on_progress),
    )
    .await
}

#[tauri::command]
async fn generate_cardnews_slides(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: cardnews::GenerateCardSlidesRequest,
) -> Result<Vec<cardnews::CardSlideGeneratedItem>, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("이미지 설정 불러오기 작업 실패: {}", e))??;

    let app_handle = app.clone();
    let on_progress = move |prog: cardnews::CardSlideProgress| {
        let _ = app_handle.emit("cardnews-progress", prog);
    };

    run_cancellable(
        &state.cancel_gen,
        cardnews::generate_cardnews_slides(
            &req,
            &settings,
            &env_check::cardnews_images_dir(),
            &on_progress,
        ),
    )
    .await
}

#[tauri::command]
async fn review_cardnews_consistency(
    state: State<'_, AppState>,
    deck: cardnews::CardNewsDeck,
    model: Option<String>,
    focus_indices: Option<Vec<usize>>,
) -> Result<cardnews::ConsistencyReport, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요.".to_string())?;

    run_cancellable(
        &state.cancel_gen,
        cardnews::review_cardnews_consistency(
            &agy_path,
            &deck,
            model.as_deref(),
            &env_check::cardnews_images_dir(),
            focus_indices.as_deref().unwrap_or(&[]),
        ),
    )
    .await
}

#[tauri::command]
async fn pick_export_folder(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let path = folder
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().to_string());
        let _ = tx.send(path);
    });
    rx.await
        .map_err(|_| "폴더 선택창 응답을 받지 못했습니다.".to_string())
}

#[tauri::command]
async fn import_cardnews_ref_images(
    deck_id: String,
    paths: Vec<String>,
) -> Result<Vec<business::ImportedBusinessImage>, String> {
    tokio::task::spawn_blocking(move || {
        business::import_business_images_into(
            &env_check::cardnews_images_dir().join(cardnews::sanitize_id(&deck_id)),
            "refs",
            &paths,
        )
    })
    .await
    .map_err(|e| format!("카드뉴스 참고 이미지 가져오기 실패: {}", e))?
}

#[tauri::command]
async fn export_cardnews_files(
    dest_dir: String,
    files: Vec<cardnews::ExportFilePayload>,
    caption_text: Option<String>,
) -> Result<cardnews::ExportResult, String> {
    tokio::task::spawn_blocking(move || {
        cardnews::export_cardnews_files_to(
            Path::new(dest_dir.trim()),
            &files,
            caption_text.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("카드뉴스 내보내기 작업 실패: {}", e))?
}

#[tauri::command]
async fn open_folder_path(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || cardnews::open_directory_in_os(Path::new(path.trim())))
        .await
        .map_err(|e| format!("폴더 열기 작업 실패: {}", e))?
}

#[tauri::command]
async fn read_image_data_url(path: String) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("이미지 경로가 비어 있습니다.".to_string());
    }
    tokio::task::spawn_blocking(move || {
        cardnews::read_app_image_data_url(Path::new(&trimmed), &env_check::app_data_dir())
    })
    .await
    .map_err(|e| format!("이미지 불러오기 작업 실패: {}", e))?
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishCardNewsSnsResponse {
    pub deck: cardnews::CardNewsDeck,
    pub outcomes: Vec<platforms::sns::SnsPlatformPublishOutcome>,
    pub success_count: usize,
}

pub(crate) async fn publish_cardnews_sns_targets_internal(
    app: &tauri::AppHandle,
    state: &AppState,
    deck_id: &str,
    raw_targets: &[platforms::sns::SnsUploadTarget],
    business_id: Option<&str>,
    caption_override: Option<&str>,
) -> Result<PublishCardNewsSnsResponse, String> {
    let mut targets: Vec<platforms::sns::SnsUploadTarget> = Vec::new();
    for t in raw_targets {
        let Some(norm_plat) = platforms::sns::normalize_sns_platform(&t.platform) else {
            continue;
        };
        let prof = t
            .profile_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let turl = t
            .target_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if !targets
            .iter()
            .any(|x| x.platform == norm_plat && x.profile_id == prof && x.target_url == turl)
        {
            targets.push(platforms::sns::SnsUploadTarget {
                platform: norm_plat.to_string(),
                profile_id: prof,
                target_url: turl,
                visibility: t.visibility.clone(),
            });
        }
    }
    if targets.is_empty() {
        return Err(
            "INVALID_INPUT|업로드할 SNS 플랫폼(인스타그램·페이스북·쓰레드) 대상을 1개 이상 선택해 주세요."
                .to_string(),
        );
    }

    let decks_path = env_check::cardnews_decks_file_path();
    let deck_id_owned = deck_id.trim().to_string();
    let decks = tokio::task::spawn_blocking(move || cardnews::load_decks_from(&decks_path))
        .await
        .map_err(|e| format!("카드뉴스 불러오기 실패: {}", e))??;
    let mut deck = decks
        .into_iter()
        .find(|d| d.id == deck_id_owned)
        .ok_or_else(|| "업로드할 카드뉴스 덱을 찾을 수 없습니다.".to_string())?;

    let slide_images = cardnews::collect_deck_slide_image_paths(&deck);
    if slide_images.is_empty() {
        return Err(
            "INVALID_INPUT|생성된 카드뉴스 슬라이드 이미지가 없습니다. 먼저 이미지를 생성해 주세요."
                .to_string(),
        );
    }

    let caption = caption_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| cardnews::format_deck_caption_with_hashtags(&deck));

    let env = check_env_async().await?;
    let chrome_path = env.chrome.path.ok_or_else(|| {
        "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요."
            .to_string()
    })?;

    let eff_biz: Option<String> = business_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            deck.business_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(str::to_string);

    let sns_post = platforms::sns::SnsCardNewsPost {
        title: deck.title.clone(),
        caption,
        images: slide_images,
    };

    let mut outcomes = Vec::new();
    let mut success_count = 0usize;

    for target in targets {
        let plat = target.platform;
        let chosen_prof = target.profile_id;
        let display = platforms::sns::sns_display_name(&plat).to_string();
        let profile_dir = env_check::profile_dir_for(eff_biz.as_deref(), chosen_prof.as_deref());
        let port = {
            let mut mgr = state.chrome.lock().await;
            mgr.ensure_running(&chrome_path, &profile_dir, None)
                .await?
                .port
        };

        let opts = platforms::sns::SnsPublishOptions {
            target_url: if plat == "facebook" {
                target.target_url.clone()
            } else {
                None
            },
        };

        let app_handle = app.clone();
        let prefix = format!("[{}] ", display);
        let on_progress: ProgressFn = Box::new(move |msg: &str| {
            let _ = app_handle.emit("sns-upload-progress", format!("{}{}", prefix, msg));
        });

        match platforms::sns::publish_sns_cardnews(&plat, port, &sns_post, &opts, &on_progress).await
        {
            Ok(res) => {
                success_count += 1;
                let now_ms = chrono::Utc::now().timestamp_millis();
                let record = cardnews::CardNewsUploadRecord {
                    platform: plat.clone(),
                    profile_id: chosen_prof.clone(),
                    account: None,
                    target_url: opts.target_url.clone(),
                    post_url: res.url.clone(),
                    uploaded_at: now_ms,
                };
                let decks_path_rec = env_check::cardnews_decks_file_path();
                let did_rec = deck.id.clone();
                if let Ok(Ok(updated_deck)) = tokio::task::spawn_blocking(move || {
                    cardnews::record_deck_upload_in(&decks_path_rec, &did_rec, record)
                })
                .await
                {
                    deck = updated_deck;
                }
                outcomes.push(platforms::sns::SnsPlatformPublishOutcome {
                    platform: plat,
                    display_name: display,
                    ok: true,
                    url: res.url,
                    message: res.message,
                    images_uploaded: res.images_uploaded,
                    profile_id: chosen_prof,
                });
            }
            Err(err) => {
                outcomes.push(platforms::sns::SnsPlatformPublishOutcome {
                    platform: plat,
                    display_name: display,
                    ok: false,
                    url: None,
                    message: err,
                    images_uploaded: 0,
                    profile_id: chosen_prof,
                });
            }
        }
    }

    Ok(PublishCardNewsSnsResponse {
        deck,
        outcomes,
        success_count,
    })
}

pub(crate) async fn publish_cardnews_sns_internal(
    app: &tauri::AppHandle,
    state: &AppState,
    deck_id: &str,
    raw_platforms: &[String],
    business_id: Option<&str>,
    default_profile_id: Option<&str>,
    profile_ids_by_platform: Option<&HashMap<String, String>>,
    facebook_page_url: Option<&str>,
    caption_override: Option<&str>,
) -> Result<PublishCardNewsSnsResponse, String> {
    let target_platforms = platforms::sns::normalize_sns_platforms_list(raw_platforms);
    let targets: Vec<platforms::sns::SnsUploadTarget> = target_platforms
        .into_iter()
        .map(|plat| {
            let chosen_prof = profile_ids_by_platform
                .and_then(|m| m.get(&plat))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    default_profile_id
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                });
            platforms::sns::SnsUploadTarget {
                target_url: if plat == "facebook" {
                    facebook_page_url
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                } else {
                    None
                },
                platform: plat,
                profile_id: chosen_prof,
                visibility: None,
            }
        })
        .collect();

    publish_cardnews_sns_targets_internal(app, state, deck_id, &targets, business_id, caption_override)
        .await
}

#[tauri::command]
async fn set_cardnews_confirmed(
    deck_id: String,
    confirmed: bool,
) -> Result<cardnews::CardNewsDeck, String> {
    tokio::task::spawn_blocking(move || {
        cardnews::set_deck_confirmed_in(&env_check::cardnews_decks_file_path(), &deck_id, confirmed)
    })
    .await
    .map_err(|e| format!("카드뉴스 승인 상태 변경 실패: {}", e))?
}

#[tauri::command]
async fn publish_cardnews_sns(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    deck_id: String,
    platforms: Option<Vec<String>>,
    targets: Option<Vec<platforms::sns::SnsUploadTarget>>,
    business_id: Option<String>,
    profile_id: Option<String>,
    profile_ids_by_platform: Option<HashMap<String, String>>,
    facebook_page_url: Option<String>,
    caption_override: Option<String>,
) -> Result<PublishCardNewsSnsResponse, String> {
    if let Some(explicit_targets) = targets.filter(|t| !t.is_empty()) {
        run_cancellable(
            &state.cancel_gen,
            publish_cardnews_sns_targets_internal(
                &app,
                &state,
                &deck_id,
                &explicit_targets,
                business_id.as_deref(),
                caption_override.as_deref(),
            ),
        )
        .await
    } else {
        let plats = platforms.unwrap_or_default();
        run_cancellable(
            &state.cancel_gen,
            publish_cardnews_sns_internal(
                &app,
                &state,
                &deck_id,
                &plats,
                business_id.as_deref(),
                profile_id.as_deref(),
                profile_ids_by_platform.as_ref(),
                facebook_page_url.as_deref(),
                caption_override.as_deref(),
            ),
        )
        .await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishShortsVideoResponse {
    pub project: shorts::ShortsProject,
    pub outcomes: Vec<platforms::sns::SnsPlatformPublishOutcome>,
    pub success_count: usize,
}

pub(crate) async fn publish_shorts_video_targets_internal(
    app: &tauri::AppHandle,
    state: &AppState,
    project_id: &str,
    raw_targets: &[platforms::sns::SnsUploadTarget],
    business_id: Option<&str>,
    scene_index: Option<usize>,
    title_override: Option<&str>,
    caption_override: Option<&str>,
) -> Result<PublishShortsVideoResponse, String> {
    let targets = platforms::video_sns::normalize_video_targets(raw_targets);
    if targets.is_empty() {
        return Err(
            "INVALID_INPUT|업로드할 영상 플랫폼(유튜브·틱톡·인스타그램·쓰레드·네이버TV)을 1개 이상 선택해 주세요."
                .to_string(),
        );
    }

    let proj_path = env_check::shorts_projects_file_path();
    let pid_owned = project_id.trim().to_string();
    let list = tokio::task::spawn_blocking(move || shorts::load_shorts_projects_from(&proj_path))
        .await
        .map_err(|e| format!("쇼츠 프로젝트 조회 실패: {}", e))??;
    let mut project = list
        .into_iter()
        .find(|p| p.id == pid_owned)
        .ok_or_else(|| "업로드할 쇼츠 프로젝트를 찾을 수 없습니다.".to_string())?;

    let video_path = scene_index
        .and_then(|idx| project.scenes.get(idx))
        .and_then(|s| s.video_path.as_deref())
        .map(str::trim)
        .filter(|p| !p.is_empty() && Path::new(p).is_file())
        .map(str::to_string)
        .or_else(|| shorts::collect_shorts_video_paths(&project).into_iter().next())
        .ok_or_else(|| {
            "INVALID_INPUT|업로드할 생성 완료된 MP4 영상이 없습니다. 먼저 Kie.ai로 영상을 생성해 주세요."
                .to_string()
        })?;

    let title = title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| project.title.clone());
    let caption = caption_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| shorts::format_shorts_caption_with_hashtags(&project));

    let env = check_env_async().await?;
    let chrome_path = env.chrome.path.ok_or_else(|| {
        "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요."
            .to_string()
    })?;

    let eff_biz: Option<String> = business_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            project
                .business_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .map(str::to_string);

    let vpost = platforms::video_sns::ShortsVideoPost {
        title,
        caption,
        tags: project.hashtags.clone(),
        video_path,
    };

    let mut outcomes = Vec::new();
    let mut success_count = 0usize;

    for target in targets {
        let plat = target.platform;
        let chosen_prof = target.profile_id;
        let display = platforms::video_sns::video_platform_display_name(&plat).to_string();
        let profile_dir = env_check::profile_dir_for(eff_biz.as_deref(), chosen_prof.as_deref());
        let port = {
            let mut mgr = state.chrome.lock().await;
            mgr.ensure_running(&chrome_path, &profile_dir, None)
                .await?
                .port
        };

        let opts = platforms::video_sns::VideoPublishOptions {
            visibility: target.visibility.clone(),
            target_url: target.target_url.clone(),
        };

        let app_handle = app.clone();
        let prefix = format!("[{}] ", display);
        let on_progress: ProgressFn = Box::new(move |msg: &str| {
            let _ = app_handle.emit("video-upload-progress", format!("{}{}", prefix, msg));
        });

        let res = platforms::video_sns::publish_video_to_platform(
            &plat,
            port,
            &vpost,
            &opts,
            &on_progress,
        )
        .await;

        if let Ok(ref pub_res) = res {
            success_count += 1;
            let now_ms = chrono::Utc::now().timestamp_millis();
            let rec = shorts::ShortsUploadRecord {
                platform: plat.clone(),
                profile_id: chosen_prof.clone(),
                account: None,
                video_url: pub_res.url.clone(),
                uploaded_at: now_ms,
            };
            let proj_path_rec = env_check::shorts_projects_file_path();
            let pid_rec = project.id.clone();
            if let Ok(Ok(updated_proj)) = tokio::task::spawn_blocking(move || {
                shorts::record_shorts_upload_in(&proj_path_rec, &pid_rec, rec)
            })
            .await
            {
                project = updated_proj;
            }
        }
        outcomes.push(platforms::video_sns::make_video_outcome(
            plat,
            chosen_prof,
            res,
        ));
    }

    Ok(PublishShortsVideoResponse {
        project,
        outcomes,
        success_count,
    })
}

#[tauri::command]
async fn set_shorts_confirmed(
    project_id: String,
    confirmed: bool,
) -> Result<shorts::ShortsProject, String> {
    tokio::task::spawn_blocking(move || {
        shorts::set_shorts_confirmed_in(
            &env_check::shorts_projects_file_path(),
            &project_id,
            confirmed,
        )
    })
    .await
    .map_err(|e| format!("쇼츠 승인 상태 변경 실패: {}", e))?
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishMotionVideoResponse {
    pub project: motion::MotionProject,
    pub outcomes: Vec<platforms::sns::SnsPlatformPublishOutcome>,
    pub success_count: usize,
}

#[tauri::command]
async fn publish_motion_video(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    targets: Vec<platforms::sns::SnsUploadTarget>,
    business_id: Option<String>,
    title_override: Option<String>,
    caption_override: Option<String>,
) -> Result<PublishMotionVideoResponse, String> {
    let state_ref = &state;
    run_cancellable(&state.cancel_gen, async move {
        let targets = platforms::video_sns::normalize_video_targets(&targets);
        if targets.is_empty() {
            return Err(
                "INVALID_INPUT|업로드할 영상 플랫폼(유튜브·틱톡·인스타그램·쓰레드·네이버TV)을 1개 이상 선택해 주세요."
                    .to_string(),
            );
        }

        let proj_path = env_check::motion_projects_file_path();
        let pid_owned = project_id.trim().to_string();
        let list = tokio::task::spawn_blocking(move || motion::load_motion_projects_from(&proj_path))
            .await
            .map_err(|e| format!("모션그래픽 프로젝트 조회 실패: {}", e))??;
        let mut project = list
            .into_iter()
            .find(|p| p.id == pid_owned)
            .ok_or_else(|| "업로드할 모션그래픽 프로젝트를 찾을 수 없습니다.".to_string())?;

        let video_path = project
            .rendered_video_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && Path::new(p).is_file())
            .map(str::to_string)
            .ok_or_else(|| {
                "INVALID_INPUT|업로드할 렌더된 MP4 영상이 없습니다. 먼저 2단계에서 리모션 MP4 렌더링을 실행해 주세요."
                    .to_string()
            })?;

        let title = title_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| project.title.clone());
        let caption = caption_override
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| motion::format_motion_caption_with_hashtags(&project));

        let env = check_env_async().await?;
        let chrome_path = env.chrome.path.ok_or_else(|| {
            "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요."
                .to_string()
        })?;

        let eff_biz: Option<String> = business_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                project
                    .business_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .map(str::to_string);

        let vpost = platforms::video_sns::ShortsVideoPost {
            title,
            caption,
            tags: project.hashtags.clone(),
            video_path,
        };

        let mut outcomes = Vec::new();
        let mut success_count = 0usize;

        for target in targets {
            let plat = target.platform;
            let chosen_prof = target.profile_id;
            let display = platforms::video_sns::video_platform_display_name(&plat).to_string();
            let profile_dir = env_check::profile_dir_for(eff_biz.as_deref(), chosen_prof.as_deref());
            let port = {
                let mut mgr = state_ref.chrome.lock().await;
                mgr.ensure_running(&chrome_path, &profile_dir, None)
                    .await?
                    .port
            };

            let opts = platforms::video_sns::VideoPublishOptions {
                visibility: target.visibility.clone(),
                target_url: target.target_url.clone(),
            };

            let app_handle = app.clone();
            let prefix = format!("[{}] ", display);
            let on_progress: ProgressFn = Box::new(move |msg: &str| {
                let _ = app_handle.emit("motion-upload-progress", format!("{}{}", prefix, msg));
            });

            let res = platforms::video_sns::publish_video_to_platform(
                &plat,
                port,
                &vpost,
                &opts,
                &on_progress,
            )
            .await;

            if let Ok(ref pub_res) = res {
                success_count += 1;
                let now_ms = chrono::Utc::now().timestamp_millis();
                let rec = shorts::ShortsUploadRecord {
                    platform: plat.clone(),
                    profile_id: chosen_prof.clone(),
                    account: None,
                    video_url: pub_res.url.clone(),
                    uploaded_at: now_ms,
                };
                let proj_path_rec = env_check::motion_projects_file_path();
                let pid_rec = project.id.clone();
                if let Ok(Ok(updated_proj)) = tokio::task::spawn_blocking(move || {
                    motion::record_motion_upload_in(&proj_path_rec, &pid_rec, rec)
                })
                .await
                {
                    project = updated_proj;
                }
            }
            outcomes.push(platforms::video_sns::make_video_outcome(
                plat,
                chosen_prof,
                res,
            ));
        }

        Ok(PublishMotionVideoResponse {
            project,
            outcomes,
            success_count,
        })
    })
    .await
}

#[tauri::command]
async fn publish_shorts_video(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    targets: Vec<platforms::sns::SnsUploadTarget>,
    business_id: Option<String>,
    scene_index: Option<usize>,
    title_override: Option<String>,
    caption_override: Option<String>,
) -> Result<PublishShortsVideoResponse, String> {
    run_cancellable(
        &state.cancel_gen,
        publish_shorts_video_targets_internal(
            &app,
            &state,
            &project_id,
            &targets,
            business_id.as_deref(),
            scene_index,
            title_override.as_deref(),
            caption_override.as_deref(),
        ),
    )
    .await
}

// ---------- Shorts Video Studio Commands (Kie.ai Exclusive) ----------

#[tauri::command]
async fn list_shorts_video_models() -> Result<Vec<shorts::ShortsVideoModelInfo>, String> {
    Ok(shorts::kie_video_models())
}

#[tauri::command]
async fn load_shorts_projects() -> Result<Vec<shorts::ShortsProject>, String> {
    tokio::task::spawn_blocking(|| {
        shorts::load_shorts_projects_from(&env_check::shorts_projects_file_path())
    })
    .await
    .map_err(|e| format!("쇼츠 보관함 불러오기 실패: {}", e))?
}

#[tauri::command]
async fn upsert_shorts_project(
    project: shorts::ShortsProject,
) -> Result<shorts::ShortsProject, String> {
    tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), project)
    })
    .await
    .map_err(|e| format!("쇼츠 프로젝트 저장 실패: {}", e))?
}

#[tauri::command]
async fn delete_shorts_project(id: String) -> Result<Vec<shorts::ShortsProject>, String> {
    tokio::task::spawn_blocking(move || {
        shorts::delete_shorts_project_in(
            &env_check::shorts_projects_file_path(),
            &env_check::shorts_videos_dir(),
            &id,
        )
    })
    .await
    .map_err(|e| format!("쇼츠 프로젝트 삭제 실패: {}", e))?
}

#[tauri::command]
async fn prepare_shorts_sequel(
    source_project_id: String,
) -> Result<shorts::ShortsProject, String> {
    tokio::task::spawn_blocking(move || {
        let path = env_check::shorts_projects_file_path();
        let videos_root = env_check::shorts_videos_dir();
        let items = shorts::load_shorts_projects_from(&path)?;
        let (updated_source, next_draft) =
            shorts::build_sequel_draft_from_series(&items, &source_project_id, &videos_root)?;
        shorts::upsert_shorts_project_in(&path, updated_source)?;
        shorts::upsert_shorts_project_in(&path, next_draft)
    })
    .await
    .map_err(|e| format!("후속편 초안 생성 실패: {}", e))?
}

#[tauri::command]
async fn sync_shorts_sequel_continuity(
    project_id: String,
) -> Result<shorts::ShortsProject, String> {
    tokio::task::spawn_blocking(move || {
        let path = env_check::shorts_projects_file_path();
        let videos_root = env_check::shorts_videos_dir();
        let items = shorts::load_shorts_projects_from(&path)?;
        let mut target = items
            .iter()
            .find(|p| p.id == project_id)
            .cloned()
            .ok_or_else(|| "NOT_FOUND|영상 프로젝트를 찾지 못했습니다.".to_string())?;
        let parent_id = target
            .parent_project_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "INVALID_INPUT|이전 화가 연결되지 않은 단독 프로젝트입니다.".to_string())?;
        let source = items
            .iter()
            .find(|p| p.id == parent_id)
            .ok_or_else(|| "NOT_FOUND|연결된 이전 화 프로젝트를 찾지 못했습니다.".to_string())?;
        let refs_dir = videos_root
            .join(crate::business::sanitize_business_id(&target.id))
            .join("sequel_refs");
        let bundle = shorts::collect_sequel_continuity(&items, source, Some(&refs_dir));
        target.visual_anchors = bundle.visual_anchors;
        target.character_bibles = bundle.character_bibles;
        target.background_bibles = bundle.background_bibles;
        target.voice_refs = bundle.voice_refs;
        if !bundle.inherited_style.is_empty() {
            target.style_direction = bundle.inherited_style;
        }
        if !bundle.sequel_recap.is_empty() {
            target.sequel_recap = bundle.sequel_recap;
        }
        shorts::upsert_shorts_project_in(&path, target)
    })
    .await
    .map_err(|e| format!("이전 화 외모·음성 갱신 실패: {}", e))?
}

#[tauri::command]
async fn plan_shorts_project(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut req: shorts::PlanShortsRequest,
) -> Result<shorts::ShortsProject, String> {
    if req.business_context.is_none() {
        if let Some(bid) = req
            .business_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        {
            if let Ok(Ok(businesses)) = tokio::task::spawn_blocking(move || {
                business::load_businesses_from(&env_check::businesses_file_path())
            })
            .await
            {
                if let Some(found) = businesses.iter().find(|b| b.id == bid) {
                    req.business_context = scheduler::build_business_context(Some(found), "auto");
                }
            }
        }
    }
    let env = check_env_async().await?;
    let agy_path = env.ai_cli.path.ok_or_else(|| {
        "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요."
            .to_string()
    })?;
    let mut planned = run_cancellable(
        &state.cancel_gen,
        shorts::plan_shorts_project(&agy_path, &req),
    )
    .await?;

    // Generate per-character & background visual bibles once.
    // Opening/first-frame images are no longer AI-generated from scratch;
    // only `continuous` scenes inherit the prior episode/scene's last frame.
    {
        let settings = tokio::task::spawn_blocking(|| {
            image_gen::load_image_settings_from(&env_check::image_settings_file_path())
        })
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();
        let prov = image_gen::resolve_image_provider(
            req.image_provider.as_deref(),
            &settings,
            true,
        );
        let model = req
            .image_model
            .clone()
            .filter(|s| !s.trim().is_empty());
        let app_handle = app.clone();
        let on_progress = move |msg: &str| {
            let _ = app_handle.emit("shorts-progress", msg);
        };
        if !planned.character_bibles.is_empty() || !planned.background_bibles.is_empty() {
            on_progress("비주얼 바이블 시트(캐릭터 1인 1시트 · 배경 콜라주) 생성 중...");
            match run_cancellable(
                &state.cancel_gen,
                shorts::generate_shorts_visual_bibles(
                    &planned,
                    None,
                    None,
                    &prov,
                    model.as_deref(),
                    &settings,
                    &on_progress,
                ),
            )
            .await
            {
                Ok(with_bibles) => {
                    planned = with_bibles;
                }
                Err(e) => {
                    on_progress(&format!(
                        "일부 비주얼 바이블 생성을 건너뛰었습니다 (스토리보드에서 다시 생성 가능): {}",
                        e
                    ));
                }
            }
        }
        if !planned.scenes.is_empty() {
            let is_continuous = shorts::normalize_scene_transition(&planned.scenes[0].transition_from_prev) == "continuous";
            if is_continuous {
                if let Some(a) = planned.visual_anchors.iter().find(|a| {
                    (a.label.contains("마지막 프레임") || a.label.contains("엔딩"))
                        && std::path::Path::new(a.path.trim()).is_file()
                }) {
                    planned.scenes[0].ref_image_path = Some(a.path.trim().to_string());
                    on_progress("후속편 씬 1 시작 프레임에 이전 화 마지막 프레임을 연결했습니다.");
                }
            }
        }
    }

    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), planned)
    })
    .await
    .map_err(|e| format!("쇼츠 기획 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn generate_shorts_first_frame(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: shorts::ShortsProject,
    scene_index: Option<usize>,
    image_provider: Option<String>,
    image_model: Option<String>,
) -> Result<shorts::ShortsProject, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
    let prov = image_gen::resolve_image_provider(
        image_provider.as_deref().or(project.image_provider.as_deref()),
        &settings,
        true,
    );
    let model = image_model
        .filter(|s| !s.trim().is_empty())
        .or_else(|| project.image_model.clone());
    let indices = scene_index.map(|i| vec![i]);
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("shorts-progress", msg);
    };
    let updated = run_cancellable(
        &state.cancel_gen,
        shorts::generate_shorts_first_frames(
            &project,
            indices.as_deref(),
            &prov,
            model.as_deref(),
            &settings,
            &on_progress,
        ),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), updated)
    })
    .await
    .map_err(|e| format!("첫 프레임 이미지 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn generate_shorts_storyboard_sheet(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: shorts::ShortsProject,
    scene_index: Option<usize>,
    image_provider: Option<String>,
    image_model: Option<String>,
) -> Result<shorts::ShortsProject, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
    let prov = image_gen::resolve_image_provider(
        image_provider.as_deref().or(project.image_provider.as_deref()),
        &settings,
        true,
    );
    let model = image_model
        .filter(|s| !s.trim().is_empty())
        .or_else(|| project.image_model.clone());
    let indices = scene_index.map(|i| vec![i]);
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("shorts-progress", msg);
    };
    let updated = run_cancellable(
        &state.cancel_gen,
        shorts::generate_shorts_storyboard_sheets(
            &project,
            indices.as_deref(),
            &prov,
            model.as_deref(),
            &settings,
            &on_progress,
        ),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), updated)
    })
    .await
    .map_err(|e| format!("8컷 스토리보드 지시 이미지 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn generate_shorts_visual_bibles(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: shorts::ShortsProject,
    target_kind: Option<String>,
    target_index: Option<usize>,
    image_provider: Option<String>,
    image_model: Option<String>,
) -> Result<shorts::ShortsProject, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
    let prov = image_gen::resolve_image_provider(
        image_provider.as_deref().or(project.image_provider.as_deref()),
        &settings,
        true,
    );
    let model = image_model
        .filter(|s| !s.trim().is_empty())
        .or_else(|| project.image_model.clone());
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("shorts-progress", msg);
    };
    let updated = run_cancellable(
        &state.cancel_gen,
        shorts::generate_shorts_visual_bibles(
            &project,
            target_kind.as_deref(),
            target_index,
            &prov,
            model.as_deref(),
            &settings,
            &on_progress,
        ),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), updated)
    })
    .await
    .map_err(|e| format!("비주얼 바이블 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn generate_shorts_videos(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: shorts::ShortsProject,
    scene_indices: Option<Vec<usize>>,
) -> Result<shorts::ShortsProject, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;

    // Enforce Kie.ai API key presence upfront before starting generation.
    shorts::require_kie_api_key(&settings)?;

    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("shorts-progress", msg);
    };
    let projects_path = env_check::shorts_projects_file_path();
    let on_scene_saved = move |snapshot: &shorts::ShortsProject| {
        let _ = shorts::upsert_shorts_project_in(&projects_path, snapshot.clone());
    };

    let generated = run_cancellable(
        &state.cancel_gen,
        shorts::generate_shorts_videos(
            &project,
            &settings,
            scene_indices.as_deref(),
            &on_progress,
            &on_scene_saved,
        ),
    )
    .await?;

    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), generated)
    })
    .await
    .map_err(|e| format!("생성된 영상 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn render_shorts_remotion(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: shorts::ShortsProject,
    scene_index: Option<usize>,
) -> Result<shorts::ShortsProject, String> {
    let chrome_path = env_check::find_chrome().path;
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("shorts-progress", msg);
    };

    let rendered = run_cancellable(
        &state.cancel_gen,
        shorts::render_shorts_remotion(&project, scene_index, chrome_path.as_deref(), &on_progress),
    )
    .await?;

    let saved = tokio::task::spawn_blocking(move || {
        shorts::upsert_shorts_project_in(&env_check::shorts_projects_file_path(), rendered)
    })
    .await
    .map_err(|e| format!("리모션 렌더링 결과 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn list_motion_archetypes() -> Result<Vec<motion::MotionArchetypeInfo>, String> {
    Ok(motion::list_motion_archetypes())
}

#[tauri::command]
async fn list_motion_templates() -> Result<Vec<motion::MotionTemplateInfo>, String> {
    Ok(motion::list_motion_templates())
}

#[tauri::command]
async fn load_motion_projects() -> Result<Vec<motion::MotionProject>, String> {
    tokio::task::spawn_blocking(|| {
        motion::load_motion_projects_from(&env_check::motion_projects_file_path())
    })
    .await
    .map_err(|e| format!("모션그래픽 보관함 불러오기 실패: {}", e))?
}

#[tauri::command]
async fn save_motion_project(
    project: motion::MotionProject,
) -> Result<motion::MotionProject, String> {
    tokio::task::spawn_blocking(move || {
        motion::upsert_motion_project_in(&env_check::motion_projects_file_path(), project)
    })
    .await
    .map_err(|e| format!("모션그래픽 프로젝트 저장 실패: {}", e))?
}

#[tauri::command]
async fn delete_motion_project(id: String) -> Result<Vec<motion::MotionProject>, String> {
    tokio::task::spawn_blocking(move || {
        motion::delete_motion_project_in(
            &env_check::motion_projects_file_path(),
            &env_check::motion_videos_dir(),
            &id,
        )
    })
    .await
    .map_err(|e| format!("모션그래픽 프로젝트 삭제 실패: {}", e))?
}

#[derive(Debug, Clone, Serialize)]
pub struct PickedAudioResult {
    pub path: String,
    pub duration_sec: Option<f64>,
}

#[tauri::command]
async fn pick_audio(app: tauri::AppHandle) -> Result<Option<PickedAudioResult>, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Audio", &["mp3", "wav", "m4a", "aac", "ogg"])
        .blocking_pick_file();
    let Some(fp) = picked else {
        return Ok(None);
    };
    let path_str = fp.to_string();
    let dur = tokio::task::spawn_blocking({
        let p = path_str.clone();
        move || shorts::probe_video_duration_sec(Path::new(&p))
    })
    .await
    .ok()
    .flatten();
    Ok(Some(PickedAudioResult {
        path: path_str,
        duration_sec: dur,
    }))
}

#[tauri::command]
async fn generate_motion_slot_image(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: motion::MotionProject,
    slot_id: Option<String>,
    image_provider: Option<String>,
    image_model: Option<String>,
) -> Result<motion::MotionProject, String> {
    let settings = tokio::task::spawn_blocking(|| {
        image_gen::load_image_settings_from(&env_check::image_settings_file_path())
    })
    .await
    .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
    let prov = image_gen::resolve_image_provider(
        image_provider.as_deref().or(project.image_provider.as_deref()),
        &settings,
        false,
    );
    let model = image_model
        .filter(|s| !s.trim().is_empty())
        .or_else(|| project.image_model.clone());
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("motion-progress", msg);
    };
    let updated = run_cancellable(
        &state.cancel_gen,
        motion::generate_motion_slot_image(
            &project,
            slot_id.as_deref(),
            &prov,
            model.as_deref(),
            &settings,
            &on_progress,
        ),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        motion::upsert_motion_project_in(&env_check::motion_projects_file_path(), updated)
    })
    .await
    .map_err(|e| format!("모션 이미지 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn list_kie_chat_models() -> Result<Vec<kie_chat::KieChatModelInfo>, String> {
    Ok(kie_chat::list_kie_chat_models())
}

async fn resolve_motion_llm_target(
    llm_provider: Option<&str>,
    text_model: Option<&str>,
    reasoning_effort: Option<&str>,
) -> Result<motion::MotionLlmTarget, String> {
    if llm_provider
        .map(str::trim)
        .is_some_and(|p| p.eq_ignore_ascii_case("kie"))
    {
        let settings = tokio::task::spawn_blocking(|| {
            image_gen::load_image_settings_from(&env_check::image_settings_file_path())
        })
        .await
        .map_err(|e| format!("API 설정 불러오기 실패: {}", e))??;
        let api_key = settings.kie_api_key.trim().to_string();
        if api_key.is_empty() {
            return Err("KIE_AUTH|설정에서 Kie.ai API 키를 먼저 등록해 주세요.".to_string());
        }
        let model = text_model
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("claude-opus-5-6")
            .to_string();
        return Ok(motion::MotionLlmTarget::Kie {
            api_key,
            model,
            reasoning_effort: reasoning_effort
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
                .map(str::to_string),
        });
    }
    let env = check_env_async().await?;
    let bin_path = env.ai_cli.path.ok_or_else(|| {
        "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요."
            .to_string()
    })?;
    Ok(motion::MotionLlmTarget::Cli {
        bin_path,
        model: text_model
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    })
}

#[tauri::command]
async fn plan_motion_project(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut req: motion::PlanMotionRequest,
) -> Result<motion::MotionProject, String> {
    if req.business_context.is_none() {
        if let Some(bid) = req
            .business_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        {
            if let Ok(Ok(businesses)) = tokio::task::spawn_blocking(move || {
                business::load_businesses_from(&env_check::businesses_file_path())
            })
            .await
            {
                if let Some(found) = businesses.iter().find(|b| b.id == bid) {
                    req.business_context = scheduler::build_business_context(Some(found), "auto");
                }
            }
        }
    }
    if req.recent_effect_history.is_empty() {
        if let Ok(Ok(recent)) = tokio::task::spawn_blocking(|| {
            motion::load_motion_projects_from(&env_check::motion_projects_file_path())
        })
        .await
        {
            let mut history: Vec<String> = Vec::new();
            for p in recent.iter().take(3) {
                for item in std::iter::once(p.style_archetype.as_str())
                    .chain(std::iter::once(p.concept.as_str()))
                    .chain(std::iter::once(p.template_id.as_str()))
                    .chain(p.scenes.iter().map(|s| s.effect_type.as_str()))
                    .chain(std::iter::once(p.primary_color.as_str()))
                {
                    let trimmed = item.trim();
                    if !trimmed.is_empty() && !history.iter().any(|h| h == trimmed) {
                        history.push(trimmed.to_string());
                        if history.len() >= 12 {
                            break;
                        }
                    }
                }
                if history.len() >= 12 {
                    break;
                }
            }
            req.recent_effect_history = history;
        }
    }
    let target = resolve_motion_llm_target(
        req.llm_provider.as_deref(),
        req.text_model.as_deref(),
        req.reasoning_effort.as_deref(),
    )
    .await?;
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("motion-progress", msg);
    };
    let planned = run_cancellable(
        &state.cancel_gen,
        motion::plan_motion_project(&target, &req, &on_progress),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        motion::upsert_motion_project_in(&env_check::motion_projects_file_path(), planned)
    })
    .await
    .map_err(|e| format!("모션그래픽 기획 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn refine_motion_project(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: motion::MotionProject,
    feedback: String,
    text_model: Option<String>,
    llm_provider: Option<String>,
    reasoning_effort: Option<String>,
) -> Result<motion::MotionProject, String> {
    let target = resolve_motion_llm_target(
        llm_provider.as_deref(),
        text_model.as_deref(),
        reasoning_effort.as_deref(),
    )
    .await?;
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("motion-progress", msg);
    };
    let refined = run_cancellable(
        &state.cancel_gen,
        motion::refine_motion_project(&target, &project, &feedback, &on_progress),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        motion::upsert_motion_project_in(&env_check::motion_projects_file_path(), refined)
    })
    .await
    .map_err(|e| format!("모션그래픽 수정 결과 저장 실패: {}", e))??;
    Ok(saved)
}

#[tauri::command]
async fn render_motion_project(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: motion::MotionProject,
) -> Result<motion::MotionProject, String> {
    let chrome_path = env_check::find_chrome().path;
    let app_handle = app.clone();
    let on_progress = move |msg: &str| {
        let _ = app_handle.emit("motion-progress", msg);
    };
    let rendered = run_cancellable(
        &state.cancel_gen,
        motion::render_motion_project(&project, chrome_path.as_deref(), &on_progress),
    )
    .await?;
    let saved = tokio::task::spawn_blocking(move || {
        motion::upsert_motion_project_in(&env_check::motion_projects_file_path(), rendered)
    })
    .await
    .map_err(|e| format!("모션그래픽 렌더링 결과 저장 실패: {}", e))??;
    Ok(saved)
}

#[derive(Debug, Clone, Serialize)]
pub struct RemotionGuidePayload {
    pub path: String,
    pub content: String,
}

#[tauri::command]
async fn read_remotion_guide() -> Result<RemotionGuidePayload, String> {
    let (path, content) = tokio::task::spawn_blocking(motion::read_remotion_guide)
        .await
        .map_err(|e| format!("가이드 읽기 실패: {}", e))??;
    Ok(RemotionGuidePayload { path, content })
}

#[tauri::command]
async fn export_motion_video(
    project: motion::MotionProject,
    export_dir: String,
) -> Result<String, String> {
    let dir = export_dir.trim().to_string();
    tokio::task::spawn_blocking(move || motion::export_motion_video_to(&project, Path::new(&dir)))
        .await
        .map_err(|e| format!("모션그래픽 내보내기 실패: {}", e))?
}

#[tauri::command]
async fn export_shorts_project(
    project: shorts::ShortsProject,
    export_dir: String,
) -> Result<shorts::ShortsExportResult, String> {
    let dir = export_dir.trim().to_string();
    if dir.is_empty() {
        return Err("INVALID_INPUT|내보낼 폴더를 선택해 주세요.".to_string());
    }
    tokio::task::spawn_blocking(move || shorts::export_shorts_project_to(&project, Path::new(&dir)))
        .await
        .map_err(|e| format!("쇼츠 내보내기 작업 실패: {}", e))?
}

#[tauri::command]
async fn read_video_data_url(path: String) -> Result<String, String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("영상 경로가 비어 있습니다.".to_string());
    }
    tokio::task::spawn_blocking(move || shorts::read_video_file_as_data_url(Path::new(&trimmed)))
        .await
        .map_err(|e| format!("영상 불러오기 작업 실패: {}", e))?
}

#[tauri::command]
async fn pick_images(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
        .pick_files(move |files| {
            let paths = files
                .unwrap_or_default()
                .into_iter()
                .filter_map(|f| f.into_path().ok())
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>();
            let _ = tx.send(paths);
        });
    rx.await.map_err(|_| "파일 선택창 응답을 받지 못했습니다.".to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub date: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgressPayload {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
    pub finished: bool,
}

fn compute_update_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|&t| t > 0)?;
    let pct = ((downloaded.min(total) as u128 * 100) / total as u128) as u8;
    Some(pct.min(100))
}

#[tauri::command]
async fn check_for_update(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    let current_version = app.package_info().version.to_string();
    let updater = app
        .updater()
        .map_err(|e| format!("업데이터 초기화 실패: {}", e))?;
    let maybe_update = updater
        .check()
        .await
        .map_err(|e| format!("업데이트 확인 실패: {}", e))?;

    match maybe_update {
        Some(update) => Ok(UpdateInfo {
            available: true,
            current_version,
            version: Some(update.version),
            date: update.date.map(|d| d.to_string()),
            body: update.body,
        }),
        None => Ok(UpdateInfo {
            available: false,
            current_version,
            version: None,
            date: None,
            body: None,
        }),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if let Ok(exe) = std::env::current_exe() {
        if exe.to_string_lossy().contains("/AppTranslocation/") {
            return Err(
                "격리 경로(App Translocation)에서 실행 중이라 업데이트를 적용할 수 없습니다. BlogPoster.app을 응용 프로그램(/Applications) 폴더로 옮긴 뒤 터미널에서 `xattr -cr /Applications/BlogPoster.app` 실행 후 다시 시도해 주세요."
                    .to_string(),
            );
        }
    }

    let updater = app
        .updater()
        .map_err(|e| format!("업데이터 초기화 실패: {}", e))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("업데이트 확인 실패: {}", e))?
        .ok_or_else(|| "설치할 새 업데이트가 없습니다.".to_string())?;

    let mut downloaded: u64 = 0;
    let mut last_emitted_bytes: u64 = 0;
    let mut last_emitted_pct: Option<u8> = None;
    let app_for_progress = app.clone();
    let app_for_finish = app.clone();

    update
        .download_and_install(
            move |chunk_length, content_length| {
                let is_start = downloaded == 0;
                downloaded = downloaded.saturating_add(chunk_length as u64);
                let pct = compute_update_percent(downloaded, content_length);
                let bytes_step = downloaded.saturating_sub(last_emitted_bytes) >= 64 * 1024;
                let pct_changed = pct.is_some() && pct != last_emitted_pct;
                if is_start || bytes_step || pct_changed {
                    last_emitted_bytes = downloaded;
                    last_emitted_pct = pct;
                    let _ = app_for_progress.emit(
                        "update-progress",
                        UpdateProgressPayload {
                            downloaded,
                            total: content_length,
                            percent: pct,
                            finished: false,
                        },
                    );
                }
            },
            move || {
                let _ = app_for_finish.emit(
                    "update-progress",
                    UpdateProgressPayload {
                        downloaded: 0,
                        total: None,
                        percent: Some(100),
                        finished: true,
                    },
                );
            },
        )
        .await
        .map_err(|e| format!("업데이트 다운로드/설치 실패: {}", e))?;

    app.state::<AppState>().allow_exit.store(true, Ordering::SeqCst);
    app.restart();
}

#[tauri::command]
async fn load_scheduler_state(
    state: State<'_, AppState>,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(|| {
        scheduler::load_scheduler_store_from(&env_check::scheduler_file_path())
    })
    .await
    .map_err(|e| format!("스케줄러 불러오기 실패: {}", e))??;
    state
        .minimize_to_tray
        .store(store.minimize_to_tray, Ordering::SeqCst);
    Ok(build_scheduler_snapshot(&state, store).await)
}

#[tauri::command]
async fn update_scheduler_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
    minimize_to_tray: bool,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(move || {
        let path = env_check::scheduler_file_path();
        let mut store = scheduler::load_scheduler_store_from(&path)?;
        store.enabled = enabled;
        store.minimize_to_tray = minimize_to_tray;
        if enabled {
            let mut rng = rand::thread_rng();
            let now_dt = Local::now();
            for job in &mut store.jobs {
                if job.enabled && job.next_run_at.is_none() {
                    job.next_run_at =
                        scheduler::compute_next_run_at(&job.timing, now_dt, job.last_run_at, &mut rng);
                }
            }
        }
        scheduler::save_scheduler_store_to(&path, &store)?;
        Ok::<_, String>(store)
    })
    .await
    .map_err(|e| format!("스케줄러 설정 저장 실패: {}", e))??;

    state
        .minimize_to_tray
        .store(store.minimize_to_tray, Ordering::SeqCst);
    state.scheduler_notify.notify_one();
    let snap = build_scheduler_snapshot(&state, store).await;
    let _ = app.emit("scheduler-state-changed", "");
    Ok(snap)
}

#[tauri::command]
async fn upsert_scheduler_job(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    job: scheduler::ScheduleJob,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    if job.id.trim().is_empty() {
        return Err("INVALID_INPUT|스케줄 ID가 비어 있습니다.".to_string());
    }
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(move || {
        let path = env_check::scheduler_file_path();
        let mut store = scheduler::load_scheduler_store_from(&path)?;
        let now_ms = scheduler::now_epoch_ms();
        let mut incoming = scheduler::normalize_job(job, now_ms);

        let mut rng = rand::thread_rng();
        if incoming.enabled {
            incoming.next_run_at = scheduler::compute_next_run_at(
                &incoming.timing,
                Local::now(),
                incoming.last_run_at,
                &mut rng,
            );
        } else {
            incoming.next_run_at = None;
        }

        if let Some(existing) = store.jobs.iter_mut().find(|j| j.id == incoming.id) {
            incoming.created_at = existing.created_at;
            if incoming.last_run_at.is_none() {
                incoming.last_run_at = existing.last_run_at;
            }
            if incoming.last_status.is_none() {
                incoming.last_status = existing.last_status.clone();
            }
            if incoming.last_message.is_none() {
                incoming.last_message = existing.last_message.clone();
            }
            *existing = incoming;
        } else {
            store.jobs.insert(0, incoming);
        }
        scheduler::save_scheduler_store_to(&path, &store)?;
        Ok::<_, String>(store)
    })
    .await
    .map_err(|e| format!("스케줄 저장 실패: {}", e))??;

    state.scheduler_notify.notify_one();
    let snap = build_scheduler_snapshot(&state, store).await;
    let _ = app.emit("scheduler-state-changed", "");
    Ok(snap)
}

#[tauri::command]
async fn delete_scheduler_job(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(move || {
        let path = env_check::scheduler_file_path();
        let mut store = scheduler::load_scheduler_store_from(&path)?;
        store.jobs.retain(|j| j.id != id);
        scheduler::save_scheduler_store_to(&path, &store)?;
        Ok::<_, String>(store)
    })
    .await
    .map_err(|e| format!("스케줄 삭제 실패: {}", e))??;

    state.scheduler_notify.notify_one();
    let snap = build_scheduler_snapshot(&state, store).await;
    let _ = app.emit("scheduler-state-changed", "");
    Ok(snap)
}

#[tauri::command]
async fn toggle_scheduler_job(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(move || {
        let path = env_check::scheduler_file_path();
        let mut store = scheduler::load_scheduler_store_from(&path)?;
        let target = store
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .ok_or_else(|| format!("스케줄을 찾지 못했습니다: {}", id))?;
        target.enabled = enabled;
        target.updated_at = scheduler::now_epoch_ms();
        if enabled {
            let mut rng = rand::thread_rng();
            target.next_run_at = scheduler::compute_next_run_at(
                &target.timing,
                Local::now(),
                target.last_run_at,
                &mut rng,
            );
        } else {
            target.next_run_at = None;
        }
        scheduler::save_scheduler_store_to(&path, &store)?;
        Ok::<_, String>(store)
    })
    .await
    .map_err(|e| format!("스케줄 상태 변경 실패: {}", e))??;

    state.scheduler_notify.notify_one();
    let snap = build_scheduler_snapshot(&state, store).await;
    let _ = app.emit("scheduler-state-changed", "");
    Ok(snap)
}

#[tauri::command]
async fn run_scheduler_job_now(
    app: tauri::AppHandle,
    id: String,
) -> Result<scheduler::ScheduleRunLog, String> {
    scheduler::run_job_and_record(&app, &id, true).await
}

#[tauri::command]
async fn clear_scheduler_logs(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<scheduler::SchedulerStatusSnapshot, String> {
    let _guard = state.scheduler_store_lock.lock().await;
    let store = tokio::task::spawn_blocking(|| {
        let path = env_check::scheduler_file_path();
        let mut store = scheduler::load_scheduler_store_from(&path)?;
        store.logs.clear();
        scheduler::save_scheduler_store_to(&path, &store)?;
        Ok::<_, String>(store)
    })
    .await
    .map_err(|e| format!("실행 기록 삭제 실패: {}", e))??;

    let snap = build_scheduler_snapshot(&state, store).await;
    let _ = app.emit("scheduler-state-changed", "");
    Ok(snap)
}

pub fn sanitize_notification_text(raw: &str, max_chars: usize) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() || max_chars == 0 {
        return String::new();
    }
    let mut chars = collapsed.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", head)
    } else {
        head
    }
}

pub fn is_main_window_focused(app: &tauri::AppHandle) -> bool {
    let Some(win) = app.get_webview_window("main") else {
        return false;
    };
    win.is_visible().unwrap_or(false)
        && !win.is_minimized().unwrap_or(false)
        && win.is_focused().unwrap_or(false)
}

pub fn send_desktop_notification(app: &tauri::AppHandle, title: &str, body: &str) {
    let title = sanitize_notification_text(title, 80);
    let body = sanitize_notification_text(body, 200);
    if title.is_empty() && body.is_empty() {
        return;
    }

    let mut builder = app.notification().builder().title(&title).body(&body);
    #[cfg(target_os = "macos")]
    {
        builder = builder.sound("Glass");
    }
    if let Err(err) = builder.show() {
        eprintln!("[BlogPoster] desktop notification failed: {}", err);
    }
}

pub fn update_tray_progress(
    app: &tauri::AppHandle,
    source: &str,
    pct: Option<u8>,
    label: Option<&str>,
) {
    let (title, tooltip) = {
        let state = app.state::<AppState>();
        let mut guard = state.tray_progress.lock().unwrap_or_else(|e| e.into_inner());
        guard.update(source, pct, label)
    };
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = app_handle.tray_by_id(MAIN_TRAY_ID) {
            #[cfg(target_os = "macos")]
            let _ = tray.set_title(Some(title.as_deref().unwrap_or("")));
            #[cfg(not(target_os = "macos"))]
            let _ = title;
            let _ = tray.set_tooltip(Some(tooltip));
        }
    });
}

#[tauri::command]
async fn set_tray_progress(
    app: tauri::AppHandle,
    source: String,
    pct: Option<u8>,
    label: Option<String>,
) {
    update_tray_progress(&app, &source, pct, label.as_deref());
}

#[tauri::command]
async fn notify_if_unfocused(app: tauri::AppHandle, title: String, body: String) {
    if !is_main_window_focused(&app) {
        send_desktop_notification(&app, &title, &body);
    }
}

#[tauri::command]
async fn load_trend_settings() -> Result<trend::TrendApiSettings, String> {
    tokio::task::spawn_blocking(|| {
        trend::load_trend_settings_from(&env_check::trend_settings_file_path())
    })
    .await
    .map_err(|e| format!("트렌드 API 설정 로드 실패: {}", e))?
}

#[tauri::command]
async fn save_trend_settings(
    settings: trend::TrendApiSettings,
) -> Result<trend::TrendApiSettings, String> {
    tokio::task::spawn_blocking(move || {
        trend::save_trend_settings_to(&env_check::trend_settings_file_path(), &settings)
    })
    .await
    .map_err(|e| format!("트렌드 API 설정 저장 실패: {}", e))?
}

#[tauri::command]
async fn test_trend_api_settings(
    settings: trend::TrendApiSettings,
) -> Result<trend::TrendCredTestResult, String> {
    Ok(trend::test_naver_credentials(&settings).await)
}

#[tauri::command]
async fn load_trend_reports() -> Result<Vec<trend::TrendReport>, String> {
    tokio::task::spawn_blocking(|| {
        trend::load_trend_reports_from(&env_check::trend_reports_file_path())
    })
    .await
    .map_err(|e| format!("트렌드 리포트 목록 로드 실패: {}", e))?
}

#[tauri::command]
async fn upsert_trend_report(
    app: tauri::AppHandle,
    report: trend::TrendReport,
) -> Result<trend::TrendReport, String> {
    let saved = tokio::task::spawn_blocking(move || {
        trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report)
    })
    .await
    .map_err(|e| format!("트렌드 리포트 저장 실패: {}", e))??;
    let _ = app.emit("trend-reports-updated", &saved.id);
    Ok(saved)
}

#[tauri::command]
async fn delete_trend_report(
    app: tauri::AppHandle,
    id: String,
) -> Result<Vec<trend::TrendReport>, String> {
    let remaining = tokio::task::spawn_blocking(move || {
        trend::delete_trend_report_in(&env_check::trend_reports_file_path(), &id)
    })
    .await
    .map_err(|e| format!("트렌드 리포트 삭제 실패: {}", e))??;
    let _ = app.emit("trend-reports-updated", "");
    Ok(remaining)
}

#[derive(Debug, Clone, Serialize)]
struct TrendProgressPayload {
    pct: u8,
    stage: String,
}

#[tauri::command]
async fn analyze_trend(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: trend::TrendAnalyzeRequest,
) -> Result<trend::TrendReport, String> {
    let env = check_env_async().await?;
    let agy_path = env.ai_cli.path.ok_or_else(|| {
        "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요."
            .to_string()
    })?;
    let settings = tokio::task::spawn_blocking(|| {
        trend::load_trend_settings_from(&env_check::trend_settings_file_path())
    })
    .await
    .map_err(|e| format!("트렌드 API 설정 로드 실패: {}", e))??;

    let app_cb = app.clone();
    let report = run_cancellable(&state.cancel_gen, async move {
        trend::analyze_trend_pipeline(&agy_path, &settings, &req, |pct, stage| {
            let _ = app_cb.emit(
                "trend-progress",
                TrendProgressPayload {
                    pct,
                    stage: stage.to_string(),
                },
            );
        })
        .await
    })
    .await?;

    let report_for_save = report.clone();
    let saved = tokio::task::spawn_blocking(move || {
        trend::upsert_trend_report_in(&env_check::trend_reports_file_path(), report_for_save)
    })
    .await
    .map_err(|e| format!("트렌드 리포트 저장 실패: {}", e))??;
    let _ = app.emit("trend-reports-updated", &saved.id);
    Ok(saved)
}

#[tauri::command]
async fn load_quality_store() -> Result<quality::QualityStore, String> {
    tokio::task::spawn_blocking(|| {
        quality::load_quality_store_from(&env_check::quality_store_file_path())
    })
    .await
    .map_err(|e| format!("품질 평가 데이터 로드 실패: {}", e))?
}

#[tauri::command]
async fn upsert_quality_audit(
    app: tauri::AppHandle,
    audit: quality::QualityAudit,
) -> Result<quality::QualityAudit, String> {
    let saved = tokio::task::spawn_blocking(move || {
        quality::upsert_audit_in(&env_check::quality_store_file_path(), audit)
    })
    .await
    .map_err(|e| format!("품질 평가 저장 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", &saved.id);
    Ok(saved)
}

#[tauri::command]
async fn delete_quality_audit(
    app: tauri::AppHandle,
    id: String,
) -> Result<quality::QualityStore, String> {
    let store = tokio::task::spawn_blocking(move || {
        quality::delete_audit_in(&env_check::quality_store_file_path(), &id)
    })
    .await
    .map_err(|e| format!("품질 평가 삭제 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", "");
    Ok(store)
}

#[tauri::command]
async fn collect_post_metrics(
    state: State<'_, AppState>,
    req: quality::CollectMetricsRequest,
) -> Result<quality::CollectMetricsResult, String> {
    let validated = validate_external_url(&req.url)?;
    let env = check_env_async().await?;
    let chrome_path = env.chrome.path.ok_or_else(|| {
        "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요."
            .to_string()
    })?;
    let profile_dir =
        env_check::profile_dir_for(req.business_id.as_deref(), req.profile_id.as_deref());

    let mut mgr = state.chrome.lock().await;
    if let Some(port) = mgr.existing_port(&profile_dir).await {
        return run_cancellable(
            &state.cancel_gen,
            quality::collect_metrics_on_port(port, &validated, req.platform_hint.as_deref()),
        )
        .await;
    }

    let ephemeral = cdp::EphemeralChrome::launch_headless(&chrome_path, &profile_dir).await?;
    let res = run_cancellable(
        &state.cancel_gen,
        quality::collect_metrics_on_port(ephemeral.port, &validated, req.platform_hint.as_deref()),
    )
    .await;
    ephemeral.close().await;
    res
}

async fn load_biz_and_history_for_audit(
    audit: &quality::QualityAudit,
) -> Result<(Option<business::BusinessProfile>, Vec<quality::QualityAudit>), String> {
    let biz_id = audit.business_id.clone();
    let channel = quality::normalize_channel(&audit.channel).to_string();
    let audit_id = audit.id.clone();
    tokio::task::spawn_blocking(move || {
        let biz = if let Some(ref bid) = biz_id {
            business::load_businesses_from(&env_check::businesses_file_path())
                .unwrap_or_default()
                .into_iter()
                .find(|b| &b.id == bid)
        } else {
            None
        };
        let store = quality::load_quality_store_from(&env_check::quality_store_file_path())
            .unwrap_or_default();
        let history: Vec<quality::QualityAudit> = store
            .audits
            .into_iter()
            .filter(|a| {
                a.id != audit_id
                    && a.business_id == biz_id
                    && quality::normalize_channel(&a.channel) == channel
                    && a.diagnosis.is_some()
            })
            .take(5)
            .collect();
        Ok((biz, history))
    })
    .await
    .map_err(|e| format!("품질 평가 컨텍스트 로드 실패: {}", e))?
}

#[tauri::command]
async fn evaluate_quality_audit(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: quality::EvaluateQualityRequest,
) -> Result<quality::QualityAudit, String> {
    let env = check_env_async().await?;
    let agy_path = env.ai_cli.path.ok_or_else(|| {
        "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요."
            .to_string()
    })?;

    let audit_to_save = req.audit.clone();
    let mut saved = tokio::task::spawn_blocking(move || {
        quality::upsert_audit_in(&env_check::quality_store_file_path(), audit_to_save)
    })
    .await
    .map_err(|e| format!("품질 평가 초기 저장 실패: {}", e))??;

    let (biz, history) = load_biz_and_history_for_audit(&saved).await?;
    let diagnosis = run_cancellable(
        &state.cancel_gen,
        quality::evaluate_quality_with_ai(
            &agy_path,
            &saved,
            biz.as_ref(),
            &history,
            req.model.as_deref(),
        ),
    )
    .await?;

    if diagnosis.verdict_code == "ask_conversion" && saved.conversion_feedback.status == "unasked"
    {
        saved.conversion_feedback.status = "pending".to_string();
    }
    saved.diagnosis = Some(diagnosis.clone());
    saved.updated_at = quality::now_epoch_ms();

    let should_apply = req.auto_apply_directives
        && diagnosis.verdict_code != "ask_conversion"
        && !diagnosis.suggested_directives.is_empty();
    let to_update = saved.clone();
    let updated = tokio::task::spawn_blocking(move || {
        let store_path = env_check::quality_store_file_path();
        let out = quality::upsert_audit_in(&store_path, to_update)?;
        if should_apply {
            quality::apply_suggested_directives_in(
                &store_path,
                &out.id,
                out.business_id.as_deref(),
                &out.channel,
                &diagnosis.suggested_directives,
            )?;
        }
        Ok::<_, String>(out)
    })
    .await
    .map_err(|e| format!("품질 평가 결과 저장 실패: {}", e))??;

    let _ = app.emit("quality-store-updated", &updated.id);
    Ok(updated)
}

#[tauri::command]
async fn submit_conversion_feedback(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    req: quality::SubmitConversionRequest,
) -> Result<quality::QualityAudit, String> {
    let env = check_env_async().await?;
    let agy_path = env.ai_cli.path.ok_or_else(|| {
        "AI_NOT_FOUND|선택한 AI CLI 프로그램이 설치되어 있지 않습니다. 환경 설정에서 설치하거나 다른 AI CLI를 선택해 주세요."
            .to_string()
    })?;

    let status_norm = match req.status.trim().to_ascii_lowercase().as_str() {
        "yes" => "yes".to_string(),
        "no" => "no".to_string(),
        _ => return Err("INVALID_INPUT|문의전환 응답은 yes 또는 no여야 합니다.".to_string()),
    };

    let audit_id = req.audit_id.clone();
    let note = req.note.trim().to_string();
    let mut audit = tokio::task::spawn_blocking(move || {
        let store_path = env_check::quality_store_file_path();
        let store = quality::load_quality_store_from(&store_path)?;
        let mut target = store
            .audits
            .into_iter()
            .find(|a| a.id == audit_id)
            .ok_or_else(|| format!("품질 평가 항목을 찾지 못했습니다: {}", audit_id))?;
        target.conversion_feedback = quality::ConversionFeedback {
            status: status_norm,
            note,
            answered_at: Some(quality::now_epoch_ms()),
        };
        target.updated_at = quality::now_epoch_ms();
        quality::upsert_audit_in(&store_path, target)
    })
    .await
    .map_err(|e| format!("문의전환 응답 저장 실패: {}", e))??;

    let (biz, history) = load_biz_and_history_for_audit(&audit).await?;
    let diagnosis = run_cancellable(
        &state.cancel_gen,
        quality::evaluate_quality_with_ai(
            &agy_path,
            &audit,
            biz.as_ref(),
            &history,
            req.model.as_deref(),
        ),
    )
    .await?;

    audit.diagnosis = Some(diagnosis.clone());
    audit.updated_at = quality::now_epoch_ms();
    let should_apply = req.auto_apply_directives && !diagnosis.suggested_directives.is_empty();
    let to_update = audit.clone();
    let updated = tokio::task::spawn_blocking(move || {
        let store_path = env_check::quality_store_file_path();
        let out = quality::upsert_audit_in(&store_path, to_update)?;
        if should_apply {
            quality::apply_suggested_directives_in(
                &store_path,
                &out.id,
                out.business_id.as_deref(),
                &out.channel,
                &diagnosis.suggested_directives,
            )?;
        }
        Ok::<_, String>(out)
    })
    .await
    .map_err(|e| format!("문의전환 재평가 저장 실패: {}", e))??;

    let _ = app.emit("quality-store-updated", &updated.id);
    Ok(updated)
}

#[tauri::command]
async fn upsert_quality_directive(
    app: tauri::AppHandle,
    directive: quality::QualityDirective,
) -> Result<quality::QualityStore, String> {
    let store = tokio::task::spawn_blocking(move || {
        quality::upsert_directive_in(&env_check::quality_store_file_path(), directive)
    })
    .await
    .map_err(|e| format!("개선 지침 저장 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", "");
    Ok(store)
}

#[tauri::command]
async fn toggle_quality_directive(
    app: tauri::AppHandle,
    id: String,
    active: bool,
) -> Result<quality::QualityStore, String> {
    let store = tokio::task::spawn_blocking(move || {
        quality::toggle_directive_in(&env_check::quality_store_file_path(), &id, active)
    })
    .await
    .map_err(|e| format!("개선 지침 상태 변경 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", "");
    Ok(store)
}

#[tauri::command]
async fn delete_quality_directive(
    app: tauri::AppHandle,
    id: String,
) -> Result<quality::QualityStore, String> {
    let store = tokio::task::spawn_blocking(move || {
        quality::delete_directive_in(&env_check::quality_store_file_path(), &id)
    })
    .await
    .map_err(|e| format!("개선 지침 삭제 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", "");
    Ok(store)
}

#[tauri::command]
async fn apply_audit_directives(
    app: tauri::AppHandle,
    audit_id: String,
    directives: Vec<quality::SuggestedDirective>,
) -> Result<quality::QualityStore, String> {
    let store = tokio::task::spawn_blocking(move || {
        let store_path = env_check::quality_store_file_path();
        let existing = quality::load_quality_store_from(&store_path)?;
        let audit = existing
            .audits
            .into_iter()
            .find(|a| a.id == audit_id)
            .ok_or_else(|| format!("품질 평가 항목을 찾지 못했습니다: {}", audit_id))?;
        quality::apply_suggested_directives_in(
            &store_path,
            &audit.id,
            audit.business_id.as_deref(),
            &audit.channel,
            &directives,
        )
    })
    .await
    .map_err(|e| format!("개선 지침 일괄 적용 실패: {}", e))??;
    let _ = app.emit("quality-store-updated", "");
    Ok(store)
}

#[tauri::command]
async fn load_agent_store(state: State<'_, AppState>) -> Result<agent::AgentStatusSnapshot, String> {
    let store = {
        let _guard = state.agent_store_lock.lock().await;
        tokio::task::spawn_blocking(|| {
            agent::load_agent_store_from(&env_check::agent_store_file_path())
        })
        .await
        .map_err(|e| format!("에이전트 목록 불러오기 실패: {}", e))??
    };
    let running_agent_id = state
        .running_agent_id
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    Ok(agent::AgentStatusSnapshot {
        store,
        running_agent_id,
    })
}

#[tauri::command]
async fn upsert_content_agent(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_item: agent::ContentAgent,
) -> Result<agent::ContentAgent, String> {
    let saved = {
        let _guard = state.agent_store_lock.lock().await;
        tokio::task::spawn_blocking(move || {
            agent::upsert_agent_in(&env_check::agent_store_file_path(), agent_item)
        })
        .await
        .map_err(|e| format!("에이전트 저장 작업 실패: {}", e))??
    };
    agent::sync_agent_with_scheduler(&app, &saved).await?;
    let _ = app.emit("agent-store-updated", &saved.id);
    Ok(saved)
}

#[tauri::command]
async fn delete_content_agent(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<agent::AgentStore, String> {
    let id_for_store = id.clone();
    let id_for_hist = id.clone();
    let store = {
        let _guard = state.agent_store_lock.lock().await;
        tokio::task::spawn_blocking(move || {
            let res = agent::delete_agent_in(&env_check::agent_store_file_path(), &id_for_store)?;
            agent::remove_agent_history_file(&id_for_hist);
            Ok::<_, String>(res)
        })
        .await
        .map_err(|e| format!("에이전트 삭제 작업 실패: {}", e))??
    };
    {
        let _sc_guard = state.scheduler_store_lock.lock().await;
        let id_for_sched = id.clone();
        let _ = tokio::task::spawn_blocking(move || {
            scheduler::remove_agent_schedule_job_in(
                &env_check::scheduler_file_path(),
                &id_for_sched,
            )
        })
        .await;
    }
    state.scheduler_notify.notify_one();
    let _ = app.emit("agent-store-updated", "");
    let _ = app.emit("scheduler-state-changed", "");
    Ok(store)
}

#[tauri::command]
async fn toggle_content_agent(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<agent::ContentAgent, String> {
    let updated = {
        let _guard = state.agent_store_lock.lock().await;
        tokio::task::spawn_blocking(move || {
            let path = env_check::agent_store_file_path();
            let mut store = agent::load_agent_store_from(&path)?;
            let target = store
                .agents
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or_else(|| format!("에이전트를 찾지 못했습니다: {}", id))?;
            target.enabled = enabled;
            target.updated_at = agent::now_epoch_ms();
            if enabled {
                if target.next_run_at.is_none() {
                    target.next_run_at = Some(agent::compute_agent_next_run_at(
                        Local::now(),
                        target.config.min_interval_hours,
                        Some(&target.config.preferred_time),
                        &target.config,
                    ));
                }
            } else {
                target.next_run_at = None;
            }
            let cloned = target.clone();
            agent::save_agent_store_to(&path, &store)?;
            Ok::<_, String>(cloned)
        })
        .await
        .map_err(|e| format!("에이전트 상태 변경 실패: {}", e))??
    };
    agent::sync_agent_with_scheduler(&app, &updated).await?;
    let _ = app.emit("agent-store-updated", &updated.id);
    Ok(updated)
}

#[tauri::command]
async fn run_content_agent_now(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
) -> Result<agent::AgentRunRecord, String> {
    let _exec_guard = state.scheduler_exec_lock.try_lock().map_err(|_| {
        "BUSY|다른 자동 작업이 실행 중입니다. 완료 후 다시 시도해 주세요.".to_string()
    })?;
    run_cancellable(
        &state.cancel_gen,
        Box::pin(agent::execute_agent_cycle_inner(&app, &agent_id, None, true)),
    )
    .await
}

#[tauri::command]
async fn run_content_agent_audit_now(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    force_all: Option<bool>,
) -> Result<agent::AuditSweepSummary, String> {
    let _exec_guard = state.scheduler_exec_lock.try_lock().map_err(|_| {
        "BUSY|다른 자동 작업이 실행 중입니다. 완료 후 다시 시도해 주세요.".to_string()
    })?;
    run_cancellable(
        &state.cancel_gen,
        Box::pin(agent::run_due_audits_inner(
            &app,
            &agent_id,
            force_all.unwrap_or(true),
        )),
    )
    .await
}

#[tauri::command]
async fn chat_with_content_agent(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    message: String,
    attached_image_paths: Option<Vec<String>>,
) -> Result<(agent::ContentAgent, agent::AgentChatReply), String> {
    let paths = attached_image_paths.unwrap_or_default();
    run_cancellable(
        &state.cancel_gen,
        Box::pin(agent::chat_with_agent(&app, &agent_id, &message, &paths)),
    )
    .await
}

#[tauri::command]
async fn approve_agent_inbox_publish(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    inbox_id: String,
    mode: String,
) -> Result<agent::ContentAgent, String> {
    run_cancellable(
        &state.cancel_gen,
        Box::pin(agent::approve_inbox_publish(
            &app, &agent_id, &inbox_id, &mode,
        )),
    )
    .await
}

#[tauri::command]
async fn respond_agent_inbox_item(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    inbox_id: String,
    action: String,
    conversion_status: Option<String>,
    note: Option<String>,
    views: Option<u64>,
) -> Result<agent::ContentAgent, String> {
    run_cancellable(
        &state.cancel_gen,
        Box::pin(agent::respond_inbox_item(
            &app,
            &agent_id,
            &inbox_id,
            &action,
            conversion_status.as_deref(),
            note.as_deref(),
            views,
        )),
    )
    .await
}

#[tauri::command]
async fn register_agent_tracked_url(
    app: tauri::AppHandle,
    agent_id: String,
    url: String,
    channel: Option<String>,
    platform: Option<String>,
    source_id: Option<String>,
    title: Option<String>,
    inbox_id: Option<String>,
) -> Result<agent::ContentAgent, String> {
    agent::register_tracked_url(
        &app,
        &agent_id,
        &url,
        channel.as_deref(),
        platform.as_deref(),
        source_id.as_deref(),
        title.as_deref(),
        inbox_id.as_deref(),
    )
    .await
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle, state: State<'_, AppState>) {
    state.allow_exit.store(true, Ordering::SeqCst);
    app.exit(0);
}

fn reveal_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[cfg(target_os = "macos")]
fn harden_macos_signal_handlers() {
    // XNU strips SA_RESETHAND on SA_SIGINFO handlers, so reset both to SIG_DFL to prevent infinite re-entry in Rust's signal_handler.
    unsafe {
        let mut dfl: libc::sigaction = std::mem::zeroed();
        dfl.sa_sigaction = libc::SIG_DFL;
        libc::sigemptyset(&mut dfl.sa_mask);
        dfl.sa_flags = 0;
        for sig in [libc::SIGBUS, libc::SIGSEGV] {
            libc::sigaction(sig, &dfl, std::ptr::null_mut());
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "macos")]
    harden_macos_signal_handlers();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .setup(|app| {
            let store =
                scheduler::load_scheduler_store_from(&env_check::scheduler_file_path())
                    .unwrap_or_default();
            app.state::<AppState>()
                .minimize_to_tray
                .store(store.minimize_to_tray, Ordering::SeqCst);

            let show_item =
                MenuItem::with_id(app, "tray_show", "창 열기", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "tray_settings", "설정", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "tray_quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &settings_item, &sep, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id(MAIN_TRAY_ID)
                .menu(&menu)
                .tooltip(DEFAULT_TRAY_TOOLTIP)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "tray_show" => reveal_main_window(app),
                    "tray_settings" => {
                        reveal_main_window(app);
                        let _ = app.emit("open-settings", "");
                    }
                    "tray_quit" => {
                        app.state::<AppState>()
                            .allow_exit
                            .store(true, Ordering::SeqCst);
                        app.exit(0);
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            scheduler::spawn_scheduler_loop(app.handle().clone());
            shorts::spawn_runtime_warmup_if_needed();
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<AppState>();
                    if !state.allow_exit.load(Ordering::SeqCst)
                        && state.minimize_to_tray.load(Ordering::SeqCst)
                    {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            check_for_update,
            install_update,
            check_environment,
            load_ai_settings,
            save_ai_settings,
            verify_ai_auth,
            open_ai_login,
            get_browser_profile_info,
            list_business_browser_profiles,
            open_browser_profile_window,
            delete_browser_profile_dir,
            open_login_browser,
            check_platform_login,
            generate_post,
            publish_post,
            cancel_active_task,
            pick_images,
            load_instruction_presets,
            save_instruction_presets,
            load_posts,
            upsert_post,
            delete_post,
            set_post_confirmed,
            record_post_upload,
            open_external_url,
            open_in_dedicated_chrome,
            fetch_web_images,
            load_image_settings,
            save_image_settings,
            check_image_provider_balance,
            list_image_models,
            get_image_model_price,
            generate_ai_images,
            load_businesses,
            upsert_business,
            delete_business,
            import_business_images,
            read_image_thumbnail,
            validate_funnel_step,
            load_cardnews_config,
            save_cardnews_config,
            load_cardnews_decks,
            upsert_cardnews_deck,
            delete_cardnews_deck,
            draft_cardnews_mode,
            plan_cardnews_deck,
            split_cardnews_series,
            generate_cardnews_slides,
            review_cardnews_consistency,
            pick_export_folder,
            import_cardnews_ref_images,
            export_cardnews_files,
            set_cardnews_confirmed,
            publish_cardnews_sns,
            list_shorts_video_models,
            load_shorts_projects,
            upsert_shorts_project,
            delete_shorts_project,
            plan_shorts_project,
            prepare_shorts_sequel,
            sync_shorts_sequel_continuity,
            generate_shorts_first_frame,
            generate_shorts_storyboard_sheet,
            generate_shorts_visual_bibles,
            generate_shorts_videos,
            render_shorts_remotion,
            list_motion_archetypes,
            list_motion_templates,
            list_kie_chat_models,
            load_motion_projects,
            save_motion_project,
            delete_motion_project,
            pick_audio,
            generate_motion_slot_image,
            plan_motion_project,
            refine_motion_project,
            render_motion_project,
            read_remotion_guide,
            export_motion_video,
            export_shorts_project,
            set_shorts_confirmed,
            publish_shorts_video,
            publish_motion_video,
            read_video_data_url,
            open_folder_path,
            read_image_data_url,
            load_scheduler_state,
            update_scheduler_settings,
            upsert_scheduler_job,
            delete_scheduler_job,
            toggle_scheduler_job,
            run_scheduler_job_now,
            clear_scheduler_logs,
            load_trend_settings,
            save_trend_settings,
            test_trend_api_settings,
            load_trend_reports,
            upsert_trend_report,
            delete_trend_report,
            analyze_trend,
            load_quality_store,
            upsert_quality_audit,
            delete_quality_audit,
            collect_post_metrics,
            evaluate_quality_audit,
            submit_conversion_feedback,
            upsert_quality_directive,
            toggle_quality_directive,
            delete_quality_directive,
            apply_audit_directives,
            load_agent_store,
            upsert_content_agent,
            delete_content_agent,
            toggle_content_agent,
            run_content_agent_now,
            run_content_agent_audit_now,
            chat_with_content_agent,
            approve_agent_inbox_publish,
            respond_agent_inbox_item,
            register_agent_tracked_url,
            set_tray_progress,
            notify_if_unfocused,
            quit_app
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            reveal_main_window(app_handle);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (app_handle, event);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruction_presets_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "bp_preset_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = dir.join("instruction_presets.json");

        assert_eq!(load_presets_from(&file).unwrap(), Vec::new());

        let presets = vec![
            InstructionPreset {
                id: "1".to_string(),
                name: "10대 인터넷용어 톤".to_string(),
                text: "10대가 인터넷용어 많이 사용한 포스팅 ㄱ".to_string(),
                business_id: None,
            },
            InstructionPreset {
                id: "2".to_string(),
                name: "정보성 깔끔 톤".to_string(),
                text: "핵심 요약 포함, 차분한 존댓말".to_string(),
                business_id: Some("biz-1".to_string()),
            },
        ];
        save_presets_to(&file, &presets).unwrap();
        assert_eq!(load_presets_from(&file).unwrap(), presets);

        let after_del = delete_presets_for_business_in(&file, "biz-1").unwrap();
        assert_eq!(after_del.len(), 1);
        assert_eq!(after_del[0].id, "1");
        assert_eq!(load_presets_from(&file).unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_posts_crud_and_upload_history_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "bp_posts_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = dir.join("posts.json");

        assert_eq!(load_posts_from(&file).unwrap(), Vec::new());

        let created = upsert_post_in(
            &file,
            SavedPost {
                id: "post-1".to_string(),
                topic: "맥북 개발 세팅".to_string(),
                title: "초기 제목".to_string(),
                html: "<p>초기 본문</p>".to_string(),
                tags: vec!["맥북".to_string()],
                images: vec![],
                created_at: 1000,
                updated_at: 1000,
                business_id: None,
                confirmed: false,
                uploads: vec![],
            },
        )
        .unwrap();
        assert_eq!(created.created_at, 1000);
        assert!(!created.confirmed);

        let confirmed = set_post_confirmed_in(&file, "post-1", true).unwrap();
        assert!(confirmed.confirmed);

        let with_naver = record_post_upload_in(
            &file,
            "post-1",
            UploadRecord {
                platform: "naver".to_string(),
                blog_name: "내 네이버 블로그".to_string(),
                account: Some("naver_tester".to_string()),
                profile_id: None,
                blog_url: None,
                post_url: Some("https://blog.naver.com/test/1".to_string()),
                mode: "publish".to_string(),
                uploaded_at: 1100,
            },
        )
        .unwrap();
        assert_eq!(with_naver.uploads.len(), 1);
        assert_eq!(with_naver.uploads[0].account.as_deref(), Some("naver_tester"));

        // Editing content later must preserve created_at and existing upload records.
        let edited = upsert_post_in(
            &file,
            SavedPost {
                id: "post-1".to_string(),
                topic: "맥북 개발 세팅".to_string(),
                title: "수정된 제목".to_string(),
                html: "<p>수정된 본문</p>".to_string(),
                tags: vec!["맥북".to_string(), "세팅".to_string()],
                images: vec![],
                created_at: 2000,
                updated_at: 2000,
                business_id: None,
                confirmed: true,
                uploads: vec![],
            },
        )
        .unwrap();
        assert_eq!(edited.created_at, 1000);
        assert_eq!(edited.title, "수정된 제목");
        assert_eq!(edited.uploads.len(), 1);
        assert!(edited.confirmed);

        let with_tistory = record_post_upload_in(
            &file,
            "post-1",
            UploadRecord {
                platform: "tistory".to_string(),
                blog_name: "devlog".to_string(),
                account: Some("kakao@example.com".to_string()),
                profile_id: None,
                blog_url: Some("https://devlog.tistory.com".to_string()),
                post_url: Some("https://devlog.tistory.com/12".to_string()),
                mode: "draft".to_string(),
                uploaded_at: 2100,
            },
        )
        .unwrap();
        assert_eq!(with_tistory.uploads.len(), 2);
        assert_eq!(
            with_tistory.uploads[1].account.as_deref(),
            Some("kakao@example.com")
        );

        let remaining = delete_post_in(&file, "post-1").unwrap();
        assert!(remaining.is_empty());
        assert_eq!(load_posts_from(&file).unwrap(), Vec::new());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_external_url_allows_only_http_https() {
        assert_eq!(
            validate_external_url(" https://blog.naver.com/abc ").unwrap(),
            "https://blog.naver.com/abc"
        );
        assert_eq!(
            validate_external_url("http://example.com").unwrap(),
            "http://example.com/"
        );
        assert!(validate_external_url("").is_err());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("javascript:alert(1)").is_err());
    }

    #[tokio::test]
    async fn run_cancellable_aborts_pending_future_without_affecting_next() {
        let state = AppState::default();
        let tx = state.cancel_gen.clone();

        let task = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            tx.send_modify(|v| *v = v.wrapping_add(1));
        });

        let cancelled = run_cancellable(&state.cancel_gen, async {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            Ok::<_, String>("done")
        })
        .await;
        let _ = task.await;
        assert!(
            matches!(cancelled, Err(ref msg) if msg.starts_with("CANCELLED|")),
            "expected CANCELLED error, got {:?}",
            cancelled
        );

        let next = run_cancellable(&state.cancel_gen, async { Ok::<_, String>("ok") }).await;
        assert_eq!(next.unwrap(), "ok");
    }

    #[test]
    fn validate_funnel_step_checks_topic_targets_options_and_manual_tistory() {
        let ok_topic = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "topic".to_string(),
            topic: "  맥북 개발환경 세팅  ".to_string(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: None,
        });
        assert!(ok_topic.valid);
        assert_eq!(ok_topic.normalized.as_deref(), Some("맥북 개발환경 세팅"));

        let short_topic = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "topic".to_string(),
            topic: "글".to_string(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: None,
        });
        assert!(!short_topic.valid);
        assert!(short_topic.message.is_some());

        let ctrl_topic = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "topic".to_string(),
            topic: "주제\n줄바꿈".to_string(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: None,
        });
        assert!(!ctrl_topic.valid);

        let empty_targets = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "targets".to_string(),
            topic: String::new(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: None,
        });
        assert!(!empty_targets.valid);

        let bad_target_url = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "targets".to_string(),
            topic: String::new(),
            target_count: 1,
            blog_urls: vec!["javascript:alert(1)".to_string()],
            model: None,
            manual_blog_input: None,
        });
        assert!(!bad_target_url.valid);

        let ok_targets = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "targets".to_string(),
            topic: String::new(),
            target_count: 2,
            blog_urls: vec!["https://myblog.tistory.com".to_string()],
            model: None,
            manual_blog_input: None,
        });
        assert!(ok_targets.valid);

        let bad_model = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "options".to_string(),
            topic: String::new(),
            target_count: 0,
            blog_urls: vec![],
            model: Some("gemini-3.8;rm -rf".to_string()),
            manual_blog_input: None,
        });
        assert!(!bad_model.valid);

        let ok_model = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "options".to_string(),
            topic: String::new(),
            target_count: 0,
            blog_urls: vec![],
            model: Some(" gemini-3.8-flash-low ".to_string()),
            manual_blog_input: None,
        });
        assert!(ok_model.valid);
        assert_eq!(ok_model.normalized.as_deref(), Some("gemini-3.8-flash-low"));

        let ok_manual = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "manual_tistory".to_string(),
            topic: String::new(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: Some("devlog".to_string()),
        });
        assert!(ok_manual.valid);
        assert_eq!(ok_manual.normalized.as_deref(), Some("https://devlog.tistory.com"));

        let bad_manual = validate_funnel_step_sync(&FunnelValidationRequest {
            step: "manual_tistory".to_string(),
            topic: String::new(),
            target_count: 0,
            blog_urls: vec![],
            model: None,
            manual_blog_input: Some("   ".to_string()),
        });
        assert!(!bad_manual.valid);
    }

    #[test]
    fn compute_update_percent_handles_bounds_and_unknown_total() {
        assert_eq!(compute_update_percent(0, None), None);
        assert_eq!(compute_update_percent(512, Some(0)), None);
        assert_eq!(compute_update_percent(50, Some(200)), Some(25));
        assert_eq!(compute_update_percent(300, Some(200)), Some(100));
    }

    #[test]
    fn tray_progress_state_updates_switches_and_clears() {
        let mut tray = TrayProgressState::default();
        assert_eq!(tray.render(), (None, DEFAULT_TRAY_TOOLTIP.to_string()));

        let (title, tooltip) = tray.update("blog", Some(42), Some("블로그  생성\n중"));
        assert_eq!(title.as_deref(), Some("42%"));
        assert_eq!(tooltip, "BlogPoster — 블로그 생성 중 (42%)");

        let (title, tooltip) = tray.update("cardnews", Some(120), Some("카드뉴스"));
        assert_eq!(title.as_deref(), Some("100% (+1)"));
        assert_eq!(tooltip, "BlogPoster — 카드뉴스 (100%)");

        let (title, tooltip) = tray.update("cardnews", None, None);
        assert_eq!(title.as_deref(), Some("42%"));
        assert_eq!(tooltip, "BlogPoster — 블로그 생성 중 (42%)");

        let (title, tooltip) = tray.update("blog", None, None);
        assert_eq!(title, None);
        assert_eq!(tooltip, DEFAULT_TRAY_TOOLTIP);
    }

    #[test]
    fn sanitize_notification_text_collapses_whitespace_and_truncates() {
        assert_eq!(sanitize_notification_text("   \n\t  ", 20), "");
        assert_eq!(
            sanitize_notification_text("  첫줄\n\n둘째   줄  ", 30),
            "첫줄 둘째 줄"
        );
        assert_eq!(sanitize_notification_text("abcdef", 4), "abcd…");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn harden_macos_signal_handlers_resets_sigbus_and_sigsegv_to_dfl() {
        harden_macos_signal_handlers();
        unsafe {
            for sig in [libc::SIGBUS, libc::SIGSEGV] {
                let mut sa: libc::sigaction = std::mem::zeroed();
                assert_eq!(libc::sigaction(sig, std::ptr::null_mut(), &mut sa), 0);
                assert_eq!(sa.sa_sigaction, libc::SIG_DFL);
            }
        }
    }
}

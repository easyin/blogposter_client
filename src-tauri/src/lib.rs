pub mod cdp;
pub mod clipboard;
pub mod env_check;
pub mod gemini;
pub mod image_fetch;
pub mod platforms;

use cdp::ChromeManager;
use env_check::EnvStatus;
use gemini::{GenerateRequest, GeneratedPost};
use platforms::{Post, ProgressFn, PublishOptions, PublishResult};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{Emitter, State};
use tauri_plugin_dialog::DialogExt;
use tokio::sync::Mutex;

pub struct AppState {
    pub chrome: Mutex<ChromeManager>,
    pub cancel_gen: tokio::sync::watch::Sender<u64>,
}

impl Default for AppState {
    fn default() -> Self {
        let (cancel_gen, _) = tokio::sync::watch::channel(0);
        Self {
            chrome: Mutex::new(ChromeManager::default()),
            cancel_gen,
        }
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

#[tauri::command]
async fn verify_ai_auth() -> Result<AiAuthResult, String> {
    let env = check_env_async().await?;
    let Some(agy_path) = env.ai_cli.path else {
        return Ok(AiAuthResult {
            authenticated: false,
            message: "Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string(),
        });
    };
    let (authenticated, message) = env_check::verify_agy_auth_live(&agy_path).await;
    Ok(AiAuthResult {
        authenticated,
        message,
    })
}

#[tauri::command]
async fn open_ai_login() -> Result<String, String> {
    let env = check_env_async().await?;
    let agy_path = env
        .ai_cli
        .path
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다. 먼저 설치 안내를 따라 설치해 주세요.".to_string())?;
    tokio::task::spawn_blocking(move || env_check::launch_agy_login_terminal(&agy_path))
        .await
        .map_err(|e| format!("로그인 터미널 실행 실패: {}", e))?
}

#[tauri::command]
async fn open_login_browser(
    state: State<'_, AppState>,
    platform: String,
) -> Result<String, String> {
    let plat = platforms::get_platform(&platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;

    let mut mgr = state.chrome.lock().await;
    let ensured = mgr
        .ensure_running(
            &chrome_path,
            Path::new(&env.profile_dir),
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

#[tauri::command]
async fn check_platform_login(
    state: State<'_, AppState>,
    platform: String,
) -> Result<platforms::PlatformAuthStatus, String> {
    let plat = platforms::get_platform(&platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;
    let profile_dir = Path::new(&env.profile_dir);

    let mut mgr = state.chrome.lock().await;
    if let Some(port) = mgr.existing_port(profile_dir).await {
        return plat.check_login(port).await;
    }

    // No dedicated Chrome window is open: run a short-lived headless Chrome and close it
    // cleanly so no empty `about:blank` window or remnant browser process is left behind.
    let ephemeral = cdp::EphemeralChrome::launch_headless(&chrome_path, profile_dir).await?;
    let res = plat.check_login(ephemeral.port).await;
    ephemeral.close().await;
    res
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
        .ok_or_else(|| "AI_NOT_FOUND|Antigravity CLI (agy)가 설치되어 있지 않습니다. 설치 가이드에 따라 설치해 주세요.".to_string())?;

    run_cancellable(&state.cancel_gen, gemini::generate_with_cli(&agy_path, &req)).await
}

#[tauri::command]
async fn publish_post(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    platform: String,
    post: Post,
    options: PublishOptions,
) -> Result<PublishResult, String> {
    let plat = platforms::get_platform(&platform)
        .ok_or_else(|| format!("지원하지 않는 플랫폼입니다: {}", platform))?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다. 설치 가이드에 따라 Chrome을 설치해 주세요.".to_string())?;

    let port = {
        let mut mgr = state.chrome.lock().await;
        mgr.ensure_running(&chrome_path, Path::new(&env.profile_dir), None)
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
    std::fs::write(path, json).map_err(|e| format!("프리셋 파일 저장 실패: {}", e))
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
async fn open_in_dedicated_chrome(state: State<'_, AppState>, url: String) -> Result<(), String> {
    let validated = validate_external_url(&url)?;
    let env = check_env_async().await?;
    let chrome_path = env
        .chrome
        .path
        .ok_or_else(|| "CHROME_NOT_FOUND|Google Chrome이 설치되어 있지 않습니다.".to_string())?;

    let mut mgr = state.chrome.lock().await;
    let ensured = mgr
        .ensure_running(&chrome_path, Path::new(&env.profile_dir), Some(&validated))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            check_environment,
            verify_ai_auth,
            open_ai_login,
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
            record_post_upload,
            open_external_url,
            open_in_dedicated_chrome,
            fetch_web_images,
            read_image_thumbnail,
            validate_funnel_step
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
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
            },
            InstructionPreset {
                id: "2".to_string(),
                name: "정보성 깔끔 톤".to_string(),
                text: "핵심 요약 포함, 차분한 존댓말".to_string(),
            },
        ];
        save_presets_to(&file, &presets).unwrap();
        assert_eq!(load_presets_from(&file).unwrap(), presets);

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
                uploads: vec![],
            },
        )
        .unwrap();
        assert_eq!(created.created_at, 1000);

        let with_naver = record_post_upload_in(
            &file,
            "post-1",
            UploadRecord {
                platform: "naver".to_string(),
                blog_name: "내 네이버 블로그".to_string(),
                account: Some("naver_tester".to_string()),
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
                uploads: vec![],
            },
        )
        .unwrap();
        assert_eq!(edited.created_at, 1000);
        assert_eq!(edited.title, "수정된 제목");
        assert_eq!(edited.uploads.len(), 1);

        let with_tistory = record_post_upload_in(
            &file,
            "post-1",
            UploadRecord {
                platform: "tistory".to_string(),
                blog_name: "devlog".to_string(),
                account: Some("kakao@example.com".to_string()),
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
}

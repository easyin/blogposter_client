use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallGuide {
    pub summary: String,
    pub commands: Vec<String>,
    pub download_url: Option<String>,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolStatus {
    pub installed: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub authenticated: Option<bool>,
    pub auth_message: Option<String>,
    pub install_guide: InstallGuide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvStatus {
    pub os: String,
    pub chrome: ToolStatus,
    pub ai_cli: ToolStatus,
    pub agy_login_guide: InstallGuide,
    pub profile_dir: String,
    pub profile_exists: bool,
}

/// Returns the OS-standard local application data directory for BlogPoster.
pub fn app_data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "blogposter", "BlogPosterClient") {
        return proj.data_local_dir().to_path_buf();
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join(".blogposter_client");
    }
    std::env::temp_dir().join("blogposter_client")
}

/// Returns the dedicated Chrome user-data-dir path for BlogPoster (used when business_id is unset).
pub fn dedicated_profile_dir() -> PathBuf {
    app_data_dir().join("chrome-profile")
}

/// Returns the root directory where per-business isolated Chrome profiles are stored.
pub fn business_chrome_profiles_dir() -> PathBuf {
    app_data_dir().join("chrome-profiles")
}

/// Resolves the Chrome user-data-dir for a given optional business_id and optional extra profile_id.
/// `(None, None)` maps to `chrome-profile`, `(Some(biz), None)` to `chrome-profiles/<biz>`,
/// `(None, Some(prof))` to `chrome-profiles/_default__<prof>`, and `(Some(biz), Some(prof))` to `chrome-profiles/<biz>__<prof>`.
pub fn profile_dir_for(business_id: Option<&str>, profile_id: Option<&str>) -> PathBuf {
    let biz = business_id.map(str::trim).filter(|s| !s.is_empty());
    let prof = profile_id.map(str::trim).filter(|s| !s.is_empty());
    match (biz, prof) {
        (Some(b), Some(p)) => business_chrome_profiles_dir().join(format!(
            "{}__{}",
            crate::business::sanitize_business_id(b),
            crate::business::sanitize_business_id(p)
        )),
        (Some(b), None) => {
            business_chrome_profiles_dir().join(crate::business::sanitize_business_id(b))
        }
        (None, Some(p)) => business_chrome_profiles_dir()
            .join(format!("_default__{}", crate::business::sanitize_business_id(p))),
        (None, None) => dedicated_profile_dir(),
    }
}

/// Resolves the Chrome user-data-dir for a given optional business_id (default account profile).
pub fn profile_dir_for_business(business_id: Option<&str>) -> PathBuf {
    profile_dir_for(business_id, None)
}

/// Removes the default and all extra Chrome profile directories belonging to `business_id`.
pub fn remove_business_chrome_profiles(business_id: &str) {
    let safe = crate::business::sanitize_business_id(business_id);
    let root = business_chrome_profiles_dir();
    let base_dir = root.join(&safe);
    if base_dir.exists() {
        let _ = std::fs::remove_dir_all(&base_dir);
    }
    let prefix = format!("{}__", safe);
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if let Some(name_str) = name.to_str() {
                if name_str.starts_with(&prefix) {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
    }
}

/// Returns the path where background scheduler jobs and logs are persisted.
pub fn scheduler_file_path() -> PathBuf {
    app_data_dir().join("scheduler.json")
}

/// Returns the path where saved instruction presets are persisted.
pub fn presets_file_path() -> PathBuf {
    app_data_dir().join("instruction_presets.json")
}

/// Returns the path where locally saved blog posts and upload records are persisted.
pub fn posts_file_path() -> PathBuf {
    app_data_dir().join("posts.json")
}

/// Returns the directory where auto-fetched web images are stored locally.
pub fn fetched_images_dir() -> PathBuf {
    app_data_dir().join("fetched-images")
}

/// Returns the path where image generation provider settings and API keys are persisted.
pub fn image_settings_file_path() -> PathBuf {
    app_data_dir().join("image_settings.json")
}

/// Returns the directory where AI-generated images are stored locally.
pub fn generated_images_dir() -> PathBuf {
    app_data_dir().join("generated-images")
}

/// Returns the path where saved business profiles are persisted.
pub fn businesses_file_path() -> PathBuf {
    app_data_dir().join("businesses.json")
}

/// Returns the directory where business reference images are stored locally.
pub fn business_images_dir() -> PathBuf {
    app_data_dir().join("business-images")
}

/// Returns the path where saved card news decks are persisted.
pub fn cardnews_decks_file_path() -> PathBuf {
    app_data_dir().join("cardnews_decks.json")
}

/// Returns the path where card news modes and custom specs are persisted.
pub fn cardnews_config_file_path() -> PathBuf {
    app_data_dir().join("cardnews_config.json")
}

/// Returns the directory where generated card news slide images are stored locally.
pub fn cardnews_images_dir() -> PathBuf {
    app_data_dir().join("cardnews-images")
}

/// Returns the path where saved Shorts video projects are persisted.
pub fn shorts_projects_file_path() -> PathBuf {
    app_data_dir().join("shorts_projects.json")
}

/// Returns the directory where generated Shorts MP4 videos are stored locally.
pub fn shorts_videos_dir() -> PathBuf {
    app_data_dir().join("shorts-videos")
}

/// Returns the path where saved Remotion motion-graphics projects are persisted.
pub fn motion_projects_file_path() -> PathBuf {
    app_data_dir().join("motion_projects.json")
}

/// Returns the directory where rendered Remotion motion-graphics MP4 videos are stored locally.
pub fn motion_videos_dir() -> PathBuf {
    app_data_dir().join("motion-videos")
}

/// Returns the path where trend analysis API settings are persisted.
pub fn trend_settings_file_path() -> PathBuf {
    app_data_dir().join("trend_settings.json")
}

/// Returns the path where saved trend analysis reports are persisted.
pub fn trend_reports_file_path() -> PathBuf {
    app_data_dir().join("trend_reports.json")
}

/// Returns the path where content quality audits and active improvement directives are persisted.
pub fn quality_store_file_path() -> PathBuf {
    app_data_dir().join("quality_store.json")
}

/// Returns the path where autonomous content manager agents, tracked posts, inbox, and logs are persisted.
pub fn agent_store_file_path() -> PathBuf {
    app_data_dir().join("agent_store.json")
}

/// Returns the directory where per-agent full conversation histories and rolling summaries are persisted.
pub fn agent_history_dir_path() -> PathBuf {
    app_data_dir().join("agent_histories")
}

/// Returns the file path where a specific agent's full conversation history is persisted.
pub fn agent_history_file_path(agent_id: &str) -> PathBuf {
    agent_history_dir_path().join(format!(
        "{}.json",
        crate::business::sanitize_business_id(agent_id)
    ))
}

pub fn check_environment() -> EnvStatus {
    let os = current_os_name();
    let profile = dedicated_profile_dir();
    EnvStatus {
        os: os.to_string(),
        chrome: find_chrome(),
        ai_cli: find_agy_cli(),
        agy_login_guide: agy_login_guide(os),
        profile_dir: profile.to_string_lossy().to_string(),
        profile_exists: profile.exists(),
    }
}

fn current_os_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

pub fn chrome_install_guide(os: &str) -> InstallGuide {
    match os {
        "macos" => InstallGuide {
            summary: "네이버·티스토리 전용 프로필 자동 포스팅을 위해 Google Chrome이 필요합니다."
                .to_string(),
            commands: vec!["brew install --cask google-chrome".to_string()],
            download_url: Some("https://www.google.com/chrome/".to_string()),
            steps: vec![
                "방법 1 (간편 설치): 터미널 앱(Terminal)을 열고 위 Homebrew 명령어를 복사해 실행하세요."
                    .to_string(),
                "방법 2 (직접 설치): 아래 '공식 다운로드 열기' 버튼으로 Google Chrome.dmg를 받아 실행한 뒤 Google Chrome 아이콘을 Applications(응용 프로그램) 폴더로 드래그하세요."
                    .to_string(),
                "응용 프로그램 폴더에 Google Chrome.app이 확인되면 아래 '다시 확인' 버튼을 눌러 다음 단계로 넘어갑니다."
                    .to_string(),
            ],
        },
        "windows" => InstallGuide {
            summary: "네이버·티스토리 전용 프로필 자동 포스팅을 위해 Google Chrome이 필요합니다."
                .to_string(),
            commands: vec!["winget install Google.Chrome".to_string()],
            download_url: Some("https://www.google.com/chrome/".to_string()),
            steps: vec![
                "방법 1 (간편 설치): PowerShell 또는 명령 프롬프트를 열고 위 winget 명령어를 붙여넣어 실행하세요."
                    .to_string(),
                "방법 2 (직접 설치): 아래 '공식 다운로드 열기' 버튼으로 ChromeSetup.exe를 내려받아 실행하고 설치 마법사를 완료하세요."
                    .to_string(),
                "설치가 끝나면 아래 '다시 확인' 버튼을 눌러 다음 단계를 확인합니다.".to_string(),
            ],
        },
        _ => InstallGuide {
            summary: "전용 프로필 자동 포스팅을 위해 Google Chrome 또는 Chromium 설치가 필요합니다."
                .to_string(),
            commands: vec![],
            download_url: Some("https://www.google.com/chrome/".to_string()),
            steps: vec![
                "배포판 패키지 관리자 또는 공식 페이지에서 Google Chrome을 설치하세요.".to_string(),
                "설치 완료 후 '다시 확인' 버튼을 눌러주세요.".to_string(),
            ],
        },
    }
}

pub fn agy_install_guide(os: &str) -> InstallGuide {
    match os {
        "macos" => InstallGuide {
            summary: "AI 블로그 글 생성을 위해 Antigravity CLI (agy)를 설치해야 합니다.".to_string(),
            commands: vec![
                "brew install --cask antigravity-cli".to_string(),
                "curl -fsSL https://antigravity.google/cli/install.sh | bash".to_string(),
            ],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "Spotlight(⌘ + Space)에서 '터미널(Terminal)'을 검색해 실행합니다.".to_string(),
                "위 명령어 중 하나를 복사해 터미널에 붙여넣고 Enter를 눌러 설치를 진행합니다. (Homebrew가 없다면 두 번째 curl 명령어를 사용하세요)"
                    .to_string(),
                "설치가 끝나면 새 터미널 창에서 `agy --version` 입력 시 버전이 출력되는지 확인한 뒤 '다시 확인'을 누르세요."
                    .to_string(),
            ],
        },
        "windows" => InstallGuide {
            summary: "AI 블로그 글 생성을 위해 Antigravity CLI (agy)를 설치해야 합니다.".to_string(),
            commands: vec!["irm https://antigravity.google/cli/install.ps1 | iex".to_string()],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "시작 메뉴에서 'PowerShell'을 검색해 실행합니다.".to_string(),
                "위 설치 명령어를 복사해 PowerShell에 붙여넣고 Enter를 눌러 설치합니다."
                    .to_string(),
                "설치 완료 후 '다시 확인' 버튼을 눌러주세요. 인식되지 않으면 앱을 재시작해 주세요."
                    .to_string(),
            ],
        },
        _ => InstallGuide {
            summary: "AI 블로그 글 생성을 위해 Antigravity CLI (agy) 설치가 필요합니다.".to_string(),
            commands: vec![
                "curl -fsSL https://antigravity.google/cli/install.sh | bash".to_string(),
            ],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "터미널에서 위 설치 스크립트를 실행해 Antigravity CLI (agy)를 설치하세요."
                    .to_string(),
                "설치 완료 후 '다시 확인' 버튼을 눌러주세요.".to_string(),
            ],
        },
    }
}

pub fn agy_login_guide(os: &str) -> InstallGuide {
    match os {
        "macos" => InstallGuide {
            summary:
                "Antigravity CLI가 설치되어 있습니다. AI 글 생성을 사용하려면 Google 계정 인증을 1회 완료해야 합니다."
                    .to_string(),
            commands: vec!["agy".to_string()],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "아래 '터미널에서 로그인 열기' 버튼을 누르거나, 직접 터미널에서 `agy` 명령어를 실행하세요."
                    .to_string(),
                "자동으로 열리는 브라우저 창에서 사용할 Google 계정을 선택하고 권한 승인(Allow)을 완료하세요."
                    .to_string(),
                "터미널에 로그인 완료 프롬프트가 나타나면 이 앱으로 돌아와 '다시 확인' 버튼을 눌러주세요."
                    .to_string(),
            ],
        },
        "windows" => InstallGuide {
            summary:
                "Antigravity CLI가 설치되어 있습니다. AI 글 생성을 사용하려면 Google 계정 인증을 1회 완료해야 합니다."
                    .to_string(),
            commands: vec!["agy".to_string()],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "아래 '터미널에서 로그인 열기' 버튼을 누르거나 PowerShell에서 `agy`를 실행하세요."
                    .to_string(),
                "브라우저가 열리면 Google 계정으로 로그인하고 CLI 접근 권한을 허용해 주세요."
                    .to_string(),
                "인증이 완료되면 이 앱으로 돌아와 '다시 확인' 버튼을 눌러주세요.".to_string(),
            ],
        },
        _ => InstallGuide {
            summary: "Antigravity CLI (agy) Google 계정 인증을 완료해 주세요.".to_string(),
            commands: vec!["agy".to_string()],
            download_url: Some("https://antigravity.google/product/antigravity-cli".to_string()),
            steps: vec![
                "터미널에서 `agy`를 실행해 브라우저 안내에 따라 Google 로그인을 완료하세요."
                    .to_string(),
                "로그인 완료 후 '다시 확인' 버튼을 눌러주세요.".to_string(),
            ],
        },
    }
}

pub fn find_chrome() -> ToolStatus {
    let guide = chrome_install_guide(current_os_name());
    if let Some(path) = locate_chrome_binary() {
        let version = read_chrome_version(&path);
        ToolStatus {
            installed: true,
            path: Some(path.to_string_lossy().to_string()),
            version,
            authenticated: None,
            auth_message: None,
            install_guide: guide,
        }
    } else {
        ToolStatus {
            installed: false,
            path: None,
            version: None,
            authenticated: None,
            auth_message: None,
            install_guide: guide,
        }
    }
}

fn locate_chrome_binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ));
        if let Some(home) = std::env::var_os("HOME") {
            candidates.push(
                PathBuf::from(home)
                    .join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
            );
        }
    }

    #[cfg(target_os = "windows")]
    {
        for var in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(var) {
                candidates.push(
                    PathBuf::from(base)
                        .join("Google")
                        .join("Chrome")
                        .join("Application")
                        .join("chrome.exe"),
                );
            }
        }
    }

    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }

    for name in [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "chrome",
    ] {
        if let Some(found) = find_in_path(name) {
            return Some(found);
        }
    }

    None
}

fn read_chrome_version(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        // chrome.exe --version does not output to stdout on Windows; read PE ProductVersion instead.
        let escaped = path.to_string_lossy().replace('\'', "''");
        let script = format!("(Get-Item '{}').VersionInfo.ProductVersion", escaped);
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().ok()?;
        if out.status.success() {
            let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
        None
    }

    #[cfg(not(windows))]
    {
        let out = Command::new(path).arg("--version").output().ok()?;
        if out.status.success() {
            let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
        None
    }
}

pub fn find_agy_cli() -> ToolStatus {
    let guide = agy_install_guide(current_os_name());
    if let Some(path) = locate_agy_binary() {
        let version = read_agy_version(&path);
        ToolStatus {
            installed: true,
            path: Some(path.to_string_lossy().to_string()),
            version,
            authenticated: None,
            auth_message: None,
            install_guide: guide,
        }
    } else {
        ToolStatus {
            installed: false,
            path: None,
            version: None,
            authenticated: Some(false),
            auth_message: Some("Antigravity CLI (agy)가 설치되어 있지 않습니다.".to_string()),
            install_guide: guide,
        }
    }
}

pub fn augmented_path_for_bin(bin_path: Option<&Path>) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut seen = HashSet::new();

    let mut push_dir = |p: PathBuf| {
        if seen.insert(p.clone()) {
            dirs.push(p);
        }
    };

    if let Some(parent) = bin_path.and_then(|p| p.parent()) {
        push_dir(parent.to_path_buf());
    }

    #[cfg(not(windows))]
    {
        push_dir(PathBuf::from("/opt/homebrew/bin"));
        push_dir(PathBuf::from("/usr/local/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            push_dir(h.join(".npm-global/bin"));
            push_dir(h.join(".volta/bin"));
            push_dir(h.join(".local/bin"));
        }
    }

    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            push_dir(PathBuf::from(appdata).join("npm"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            push_dir(PathBuf::from(local).join("npm"));
        }
    }

    if let Some(existing) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&existing) {
            push_dir(p);
        }
    }

    dirs.into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(sep)
}

fn locate_agy_binary() -> Option<PathBuf> {
    let mut candidates = Vec::new();

    #[cfg(not(windows))]
    {
        candidates.push(PathBuf::from("/opt/homebrew/bin/agy"));
        candidates.push(PathBuf::from("/usr/local/bin/agy"));
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            candidates.push(h.join(".local/bin/agy"));
            candidates.push(h.join(".antigravity/bin/agy"));
        }
    }

    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let l = PathBuf::from(local);
            candidates.push(l.join("Programs").join("antigravity-cli").join("agy.exe"));
            candidates.push(l.join("antigravity-cli").join("agy.exe"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let p = PathBuf::from(profile);
            candidates.push(p.join(".local").join("bin").join("agy.exe"));
            candidates.push(p.join(".antigravity").join("bin").join("agy.exe"));
        }
    }

    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }

    #[cfg(windows)]
    let names = ["agy.exe", "agy.cmd", "agy"];
    #[cfg(not(windows))]
    let names = ["agy"];

    for name in names {
        if let Some(found) = find_in_path(name) {
            return Some(found);
        }
    }

    None
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn build_agy_command(agy_path: &str) -> Command {
    let path_obj = Path::new(agy_path);
    let path_env = augmented_path_for_bin(Some(path_obj));

    #[cfg(windows)]
    {
        let is_script = agy_path.to_ascii_lowercase().ends_with(".cmd")
            || agy_path.to_ascii_lowercase().ends_with(".bat");
        let mut cmd = if is_script {
            let mut c = Command::new("cmd");
            c.args(["/C", agy_path]);
            c
        } else {
            Command::new(agy_path)
        };
        cmd.env("PATH", path_env);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    #[cfg(not(windows))]
    {
        let mut cmd = Command::new(agy_path);
        cmd.env("PATH", path_env);
        cmd
    }
}

pub fn build_agy_tokio_command(agy_path: &str) -> tokio::process::Command {
    let path_obj = Path::new(agy_path);
    let path_env = augmented_path_for_bin(Some(path_obj));

    #[cfg(windows)]
    {
        let is_script = agy_path.to_ascii_lowercase().ends_with(".cmd")
            || agy_path.to_ascii_lowercase().ends_with(".bat");
        let mut cmd = if is_script {
            let mut c = tokio::process::Command::new("cmd");
            c.args(["/C", agy_path]);
            c
        } else {
            tokio::process::Command::new(agy_path)
        };
        cmd.env("PATH", path_env);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.kill_on_drop(true);
        cmd
    }

    #[cfg(not(windows))]
    {
        let mut cmd = tokio::process::Command::new(agy_path);
        cmd.env("PATH", path_env);
        cmd.kill_on_drop(true);
        cmd
    }
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next_c in chars.by_ref() {
                if ('@'..='~').contains(&next_c) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub async fn verify_agy_auth_live(agy_path: &str) -> (bool, String) {
    let mut cmd = build_agy_tokio_command(agy_path);
    cmd.args([
        "-p",
        "Reply with OK",
        "--effort",
        "low",
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout",
        "15s",
    ])
    .current_dir(std::env::temp_dir())
    .env("CI", "true")
    .env("NO_BROWSER", "true")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return (false, format!("Antigravity CLI 실행 실패: {}", e)),
    };

    let output = match tokio::time::timeout(Duration::from_secs(20), child.wait_with_output()).await
    {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => return (false, format!("Antigravity CLI 인증 확인 오류: {}", e)),
        Err(_) => {
            return (
                false,
                "Antigravity CLI 인증 확인 응답 시간이 초과되었습니다. 터미널에서 `agy` 로그인 상태를 확인해 주세요."
                    .to_string(),
            )
        }
    };

    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    if output.status.success() {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
            if val.get("status").and_then(|v| v.as_str()) == Some("SUCCESS") {
                return (true, "Antigravity CLI 인증이 확인되었습니다.".to_string());
            }
        } else if !stdout.trim().is_empty() {
            return (true, "Antigravity CLI 인증이 확인되었습니다.".to_string());
        }
    }

    let combined = format!("{}\n{}", stderr, stdout);
    let lower = combined.to_ascii_lowercase();

    if lower.contains("not authenticated")
        || lower.contains("sign in")
        || lower.contains("login")
        || lower.contains("log in")
        || lower.contains("unauthorized")
        || lower.contains("oauth")
        || lower.contains("credentials")
    {
        return (
            false,
            "Antigravity CLI 로그인이 필요하거나 세션이 만료되었습니다. 'Antigravity CLI 로그인' 버튼으로 로그인해 주세요."
                .to_string(),
        );
    }

    let detail = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    (false, format!("Antigravity CLI 인증 확인 실패: {}", detail))
}

pub fn launch_agy_login_terminal(agy_path: &str) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let escaped = agy_path.replace('\'', "'\\''");
        let shell_cmd = format!("'{}'", escaped).replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "tell application \"Terminal\" to activate\ntell application \"Terminal\" to do script \"{}\"",
            shell_cmd
        );
        let out = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("터미널 실행 실패: {}. 직접 터미널에서 `agy`를 실행해 로그인해 주세요.", e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!(
                "터미널 자동 열기가 허용되지 않았습니다({}). 직접 터미널 앱을 열고 `agy`를 실행해 로그인한 뒤 '다시 확인'을 눌러주세요.",
                err
            ));
        }
        Ok("터미널에서 Antigravity CLI (agy)를 열었습니다. Google 로그인을 완료한 뒤 앱에서 '다시 확인'을 눌러주세요.".to_string())
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "Antigravity CLI Login", "cmd", "/K", agy_path]);
        cmd.spawn()
            .map_err(|e| format!("명령 프롬프트 실행 실패: {}. 직접 PowerShell/CMD에서 `agy`를 실행해 로그인해 주세요.", e))?;
        Ok("명령 프롬프트에서 Antigravity CLI (agy)를 열었습니다. Google 로그인을 완료한 뒤 앱에서 '다시 확인'을 눌러주세요.".to_string())
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let _ = agy_path;
        Err("터미널에서 `agy`를 실행해 Google 로그인을 완료한 뒤 '다시 확인'을 눌러주세요.".to_string())
    }
}

fn read_agy_version(path: &Path) -> Option<String> {
    let mut cmd = build_agy_command(&path.to_string_lossy());
    cmd.arg("--version");
    let out = cmd.output().ok()?;
    if out.status.success() {
        let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !v.is_empty() {
            return Some(v);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedicated_profile_ends_with_chrome_profile() {
        let dir = dedicated_profile_dir();
        assert!(!dir.as_os_str().is_empty());
        assert_eq!(
            dir.file_name().and_then(|s| s.to_str()),
            Some("chrome-profile")
        );
    }

    #[test]
    fn profile_dir_for_business_isolates_and_sanitizes() {
        assert_eq!(profile_dir_for_business(None), dedicated_profile_dir());
        assert_eq!(profile_dir_for_business(Some("   ")), dedicated_profile_dir());

        let biz_dir = profile_dir_for_business(Some("biz_1"));
        assert_eq!(
            biz_dir,
            business_chrome_profiles_dir().join("biz_1")
        );

        let sanitized = profile_dir_for_business(Some("../evil/biz_1"));
        assert_eq!(
            sanitized,
            business_chrome_profiles_dir().join("evilbiz_1")
        );

        assert_eq!(profile_dir_for(None, None), dedicated_profile_dir());
        assert_eq!(
            profile_dir_for(None, Some("acc_2")),
            business_chrome_profiles_dir().join("_default__acc_2")
        );
        assert_eq!(
            profile_dir_for(Some("biz_1"), Some("../acc_2")),
            business_chrome_profiles_dir().join("biz_1__acc_2")
        );
    }

    #[test]
    fn install_guides_contain_expected_commands() {
        let mac_agy = agy_install_guide("macos");
        assert!(mac_agy
            .commands
            .iter()
            .any(|c| c.contains("antigravity-cli")));
        let win_agy = agy_install_guide("windows");
        assert!(win_agy
            .commands
            .iter()
            .any(|c| c.contains("antigravity.google/cli/install.ps1")));
        let mac_chrome = chrome_install_guide("macos");
        assert_eq!(
            mac_chrome.download_url.as_deref(),
            Some("https://www.google.com/chrome/")
        );
    }

    #[test]
    fn check_environment_returns_status() {
        let env = check_environment();
        assert!(!env.profile_dir.is_empty());
        assert!(env.chrome.installed, "Expected Chrome installed on test host");
        assert!(
            env.ai_cli.installed,
            "Expected Antigravity CLI (agy) installed on test host"
        );
    }

    #[test]
    fn strip_ansi_removes_escape_codes() {
        let raw = "\x1b[31mManual authorization is required\x1b[0m";
        assert_eq!(strip_ansi(raw), "Manual authorization is required");
    }

    #[tokio::test]
    async fn verify_agy_auth_live_does_not_hang() {
        let env = check_environment();
        let path = env.ai_cli.path.expect("agy cli path");
        let (ok, msg) = verify_agy_auth_live(&path).await;
        assert!(!msg.is_empty());
        assert!(ok, "Expected agy to be authenticated on test host, got: {}", msg);
    }
}

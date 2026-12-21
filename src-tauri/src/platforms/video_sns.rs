use crate::cdp::{self, CdpSession};
use crate::platforms::sns::{
    check_instagram_login, check_threads_login, truncate_threads_caption,
    SnsPlatformPublishOutcome, SnsUploadTarget,
};
use crate::platforms::{
    BlogPlatform, PlatformAuthStatus, PlatformBlog, Post, ProgressFn, PublishOptions, PublishResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

pub const YOUTUBE_LOGIN_URL: &str = "https://studio.youtube.com/";
pub const TIKTOK_LOGIN_URL: &str = "https://www.tiktok.com/login";
pub const NAVER_TV_LOGIN_URL: &str =
    "https://nid.naver.com/nidlogin.login?url=https%3A%2F%2Fcreator.naver.com%2F";

pub const SUPPORTED_VIDEO_PLATFORMS: &[&str] = &[
    "youtube",
    "tiktok",
    "instagram",
    "threads",
    "naver_tv",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortsVideoPost {
    pub title: String,
    pub caption: String,
    pub tags: Vec<String>,
    pub video_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VideoPublishOptions {
    #[serde(default)]
    pub visibility: Option<String>, // "public" | "unlisted" | "private"
    #[serde(default)]
    pub target_url: Option<String>,
}

pub fn normalize_video_platform(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "youtube" | "yt" | "유튜브" | "유튜브쇼츠" | "youtube_shorts" => Some("youtube"),
        "tiktok" | "틱톡" => Some("tiktok"),
        "instagram" | "insta" | "ig" | "reels" | "인스타그램" | "인스타" | "릴스" => {
            Some("instagram")
        }
        "threads" | "thread" | "쓰레드" | "스레드" => Some("threads"),
        "naver_tv" | "navertv" | "naver-tv" | "네이버tv" | "네이버티비" | "네이버클립" => {
            Some("naver_tv")
        }
        _ => None,
    }
}

pub fn video_platform_display_name(platform: &str) -> &'static str {
    match normalize_video_platform(platform) {
        Some("youtube") => "유튜브 (Shorts)",
        Some("tiktok") => "틱톡",
        Some("instagram") => "인스타그램 (릴스)",
        Some("threads") => "쓰레드",
        Some("naver_tv") => "네이버TV",
        _ => "영상 플랫폼",
    }
}

pub fn normalize_video_platforms_list(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        if let Some(norm) = normalize_video_platform(item) {
            if !out.iter().any(|x| x == norm) {
                out.push(norm.to_string());
            }
        }
    }
    out
}

pub fn normalize_video_targets(raw: &[SnsUploadTarget]) -> Vec<SnsUploadTarget> {
    let mut out: Vec<SnsUploadTarget> = Vec::new();
    for t in raw {
        let Some(norm_plat) = normalize_video_platform(&t.platform) else {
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
        let vis = t
            .visibility
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());
        if !out
            .iter()
            .any(|x| x.platform == norm_plat && x.profile_id == prof && x.target_url == turl)
        {
            out.push(SnsUploadTarget {
                platform: norm_plat.to_string(),
                profile_id: prof,
                target_url: turl,
                visibility: vis,
            });
        }
    }
    out
}

pub fn prepare_video_file_path(raw: &str) -> Result<String, String> {
    let p = Path::new(raw.trim());
    if !p.is_file() {
        return Err(
            "INVALID_INPUT|업로드할 MP4 영상 파일을 찾을 수 없습니다. 먼저 쇼츠 영상을 생성해 주세요."
                .to_string(),
        );
    }
    let abs = p
        .canonicalize()
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .to_string();
    Ok(abs.strip_prefix(r"\\?\").unwrap_or(&abs).to_string())
}

// ---------- BlogPlatform trait adapters (unified login browser & login status check) ----------

pub struct YouTubePlatform;
pub struct TikTokPlatform;
pub struct NaverTvPlatform;

impl BlogPlatform for YouTubePlatform {
    fn id(&self) -> &'static str {
        "youtube"
    }
    fn display_name(&self) -> &'static str {
        "유튜브"
    }
    fn login_url(&self) -> &'static str {
        YOUTUBE_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_youtube_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let vp = ShortsVideoPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            tags: post.tags.clone(),
            video_path: post.images.first().cloned().unwrap_or_default(),
        };
        let opts = VideoPublishOptions {
            visibility: Some("public".to_string()),
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_youtube_shorts(port, &vp, &opts, on_progress).await })
    }
}

impl BlogPlatform for TikTokPlatform {
    fn id(&self) -> &'static str {
        "tiktok"
    }
    fn display_name(&self) -> &'static str {
        "틱톡"
    }
    fn login_url(&self) -> &'static str {
        TIKTOK_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_tiktok_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let vp = ShortsVideoPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            tags: post.tags.clone(),
            video_path: post.images.first().cloned().unwrap_or_default(),
        };
        let opts = VideoPublishOptions {
            visibility: Some("public".to_string()),
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_tiktok_video(port, &vp, &opts, on_progress).await })
    }
}

impl BlogPlatform for NaverTvPlatform {
    fn id(&self) -> &'static str {
        "naver_tv"
    }
    fn display_name(&self) -> &'static str {
        "네이버TV"
    }
    fn login_url(&self) -> &'static str {
        NAVER_TV_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_naver_tv_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let vp = ShortsVideoPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            tags: post.tags.clone(),
            video_path: post.images.first().cloned().unwrap_or_default(),
        };
        let opts = VideoPublishOptions {
            visibility: Some("public".to_string()),
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_naver_tv_video(port, &vp, &opts, on_progress).await })
    }
}

// ---------- Shared CDP helpers ----------

async fn wait_ready(cdp: &mut CdpSession, max_iters: usize) {
    for _ in 0..max_iters {
        if let Ok(v) = cdp
            .eval(
                "document.readyState === 'complete' || document.readyState === 'interactive'",
                None,
            )
            .await
        {
            if v.as_bool() == Some(true) {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

async fn eval_point(cdp: &mut CdpSession, expr: &str) -> Result<Option<(f64, f64)>, String> {
    let val = cdp.eval(expr, None).await?;
    let Some(x) = val.get("x").and_then(Value::as_f64) else {
        return Ok(None);
    };
    let Some(y) = val.get("y").and_then(Value::as_f64) else {
        return Ok(None);
    };
    Ok(Some((x, y)))
}

async fn current_url(cdp: &mut CdpSession) -> Option<String> {
    cdp.eval("window.location.href", None)
        .await
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
}

// ---------- 1. YouTube Shorts Login & Upload ----------

pub async fn check_youtube_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://studio.youtube.com/").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "유튜브 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('accounts.google.com') || href.includes('/ServiceLogin')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        if (!href.includes('studio.youtube.com')) {
                            return { decided: false };
                        }
                        const studioReady = Boolean(
                            document.querySelector('#create-icon, ytcp-button#create-icon, #entity-name, ytcp-home-page, ytcp-app')
                        );
                        if (!studioReady) return { decided: false };
                        const nameEl = document.querySelector('#entity-name, .entity-name');
                        const account = nameEl ? (nameEl.textContent || '').trim() || null : null;
                        return { decided: true, logged_in: true, account };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val.get("account").and_then(Value::as_str).map(str::to_string);
                return Ok(PlatformAuthStatus {
                    logged_in,
                    account,
                    blogs: Vec::<PlatformBlog>::new(),
                });
            }
        }
        Ok(PlatformAuthStatus::logged_out())
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    result
}

pub async fn publish_youtube_shorts(
    port: u16,
    post: &ShortsVideoPost,
    options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let video_file = prepare_video_file_path(&post.video_path)?;
    on_progress("YouTube Studio 접속 및 로그인 확인 중...");

    let tab = cdp::new_tab(port, "https://studio.youtube.com/").await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1360, 920).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "유튜브 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1600)).await;

    let url_now = current_url(&mut cdp).await.unwrap_or_default();
    if url_now.contains("accounts.google.com") || url_now.contains("/ServiceLogin") {
        return Err(
            "YOUTUBE_LOGIN_REQUIRED|유튜브(Google) 로그인이 필요합니다. 선택한 브라우저 프로필의 로그인 창에서 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    // 1. Click Create ("만들기" / "Create") -> Upload videos ("동영상 업로드" / "Upload videos")
    on_progress("YouTube Studio 업로드 창 여는 중...");
    let mut opened_upload = false;
    for _ in 0..16 {
        if let Some((x, y)) = eval_point(
            &mut cdp,
            r#"(() => {
                const el = document.querySelector('#create-icon, ytcp-button#create-icon, #upload-icon, [aria-label*="만들기"], [aria-label*="Create"], [aria-label*="동영상 업로드"]');
                if (!el) return null;
                const r = el.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) return null;
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(600)).await;
            // Click "동영상 업로드" / "Upload videos" menu item if menu appeared
            if let Some((mx, my)) = eval_point(
                &mut cdp,
                r#"(() => {
                    const item = document.querySelector('#text-item-0, tp-yt-paper-item[test-id="upload-beta"]')
                        || Array.from(document.querySelectorAll('tp-yt-paper-item, ytcp-ve, [role="menuitem"]'))
                            .find(e => /동영상 업로드|Upload videos/i.test((e.textContent || '').trim()));
                    if (!item) return null;
                    const r = item.getBoundingClientRect();
                    if (r.width <= 0 || r.height <= 0) return null;
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            {
                cdp.click_point(mx, my).await?;
            }
            opened_upload = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !opened_upload {
        return Err("YouTube Studio '만들기 / 동영상 업로드' 버튼을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(900)).await;

    // 2. Attach MP4 file via DOM.setFileInputFiles
    on_progress("유튜브 쇼츠 MP4 파일 첨부 중...");
    let files = vec![video_file];
    let mut attached = false;
    for _ in 0..16 {
        if cdp
            .set_file_input_files(
                r#"document.querySelector('input[type="file"][name="Filedata"], ytcp-uploads-file-picker input[type="file"], input[type="file"]')"#,
                &files,
            )
            .await
            .is_ok()
        {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("YouTube Studio 파일 선택 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(2500)).await;

    // 3. Fill Title & Description (ensure #Shorts tag is present)
    on_progress("유튜브 제목 · 설명 · 아동용 설정 입력 중...");
    let mut title_text: String = post.title.trim().chars().take(95).collect();
    if title_text.is_empty() {
        title_text = "새 쇼츠 영상".to_string();
    }
    let desc_text = if post.caption.to_ascii_lowercase().contains("#shorts") {
        post.caption.trim().to_string()
    } else if post.caption.trim().is_empty() {
        "#Shorts".to_string()
    } else {
        format!("{}\n\n#Shorts", post.caption.trim())
    };

    // Wait for upload details dialog textboxes
    for _ in 0..24 {
        let ready = cdp
            .eval(
                r#"Boolean(document.querySelector('ytcp-social-suggestions-textbox #textbox, #title-textarea #textbox'))"#,
                None,
            )
            .await
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if ready {
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    if let Some((tx, ty)) = eval_point(
        &mut cdp,
        r#"(() => {
            const box = document.querySelector('#title-textarea #textbox, ytcp-video-title #textbox, ytcp-social-suggestions-textbox #textbox');
            if (!box) return null;
            const r = box.getBoundingClientRect();
            return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(18, r.height / 2) };
        })()"#,
    )
    .await?
    {
        cdp.click_point(tx, ty).await?;
        tokio::time::sleep(Duration::from_millis(150)).await;
        cdp.select_all().await?;
        tokio::time::sleep(Duration::from_millis(120)).await;
        cdp.insert_text(&title_text).await?;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    if let Some((dx, dy)) = eval_point(
        &mut cdp,
        r#"(() => {
            const box = document.querySelector('#description-textarea #textbox, ytcp-video-description #textbox')
                || document.querySelectorAll('ytcp-social-suggestions-textbox #textbox')[1];
            if (!box) return null;
            box.scrollIntoView({ block: 'center' });
            const r = box.getBoundingClientRect();
            return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(18, r.height / 2) };
        })()"#,
    )
    .await?
    {
        cdp.click_point(dx, dy).await?;
        tokio::time::sleep(Duration::from_millis(150)).await;
        cdp.insert_text(&desc_text).await?;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    // Select "Not made for kids" radio
    let _ = cdp
        .eval(
            r#"(() => {
                const r = document.querySelector('tp-yt-paper-radio-button[name="VIDEO_MADE_FOR_KIDS_NOT_MFK"]');
                if (r) { r.scrollIntoView({ block: 'center' }); r.click(); return true; }
                return false;
            })()"#,
            None,
        )
        .await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    // Grab the generated Shorts/Watch share link before publishing
    let detected_url = cdp
        .eval(
            r#"(() => {
                const a = document.querySelector('a.style-scope.ytcp-video-info[href*="youtu"], a[href*="youtube.com/shorts/"], a[href*="youtu.be/"]');
                return a ? a.href : null;
            })()"#,
            None,
        )
        .await
        .ok()
        .and_then(|v| v.as_str().map(str::to_string));

    // 4. Click Next 3 times to reach Visibility step
    for step in 1..=3 {
        on_progress(&format!("YouTube 게시 단계 이동 ({}/3)...", step));
        if let Some((nx, ny)) = eval_point(
            &mut cdp,
            r#"(() => {
                const btn = document.querySelector('#next-button');
                if (!btn) return null;
                const r = btn.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) return null;
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(nx, ny).await?;
            tokio::time::sleep(Duration::from_millis(750)).await;
        }
    }

    // 5. Choose visibility (PUBLIC / UNLISTED / PRIVATE)
    let vis_name = match options
        .visibility
        .as_deref()
        .unwrap_or("public")
        .to_ascii_lowercase()
        .as_str()
    {
        "private" => "PRIVATE",
        "unlisted" => "UNLISTED",
        _ => "PUBLIC",
    };
    let vis_js = format!(
        r#"(() => {{
            const r = document.querySelector('tp-yt-paper-radio-button[name="{}"]');
            if (r) {{ r.scrollIntoView({{ block: 'center' }}); r.click(); return true; }}
            return false;
        }})()"#,
        vis_name
    );
    let _ = cdp.eval(&vis_js, None).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    // 6. Click Done / Publish button (#done-button)
    on_progress("유튜브 쇼츠 게시 중...");
    let done_pt = eval_point(
        &mut cdp,
        r#"(() => {
            const btn = document.querySelector('#done-button');
            if (!btn) return null;
            const r = btn.getBoundingClientRect();
            if (r.width <= 0 || r.height <= 0) return null;
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "YouTube Studio '게시/저장' 버튼(#done-button)을 찾지 못했습니다.".to_string())?;
    cdp.click_point(done_pt.0, done_pt.1).await?;

    tokio::time::sleep(Duration::from_millis(3000)).await;
    let final_url = detected_url
        .or(current_url(&mut cdp).await)
        .or_else(|| Some("https://studio.youtube.com/".to_string()));

    Ok(PublishResult {
        url: final_url,
        message: format!("유튜브(Shorts · {})에 영상을 업로드했습니다.", vis_name),
        images_uploaded: 1,
    })
}

// ---------- 2. TikTok Login & Upload ----------

pub async fn check_tiktok_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://www.tiktok.com/tiktokstudio/upload").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "틱톡 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('/login') || document.querySelector('#loginContainer, [data-e2e="login-button"]')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        const hasUpload = Boolean(
                            document.querySelector('input[type="file"][accept*="video"], [data-e2e="select_video_button"], [class*="upload-btn"]')
                        );
                        if (!hasUpload) return { decided: false };
                        return { decided: true, logged_in: true, account: null };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val.get("account").and_then(Value::as_str).map(str::to_string);
                return Ok(PlatformAuthStatus {
                    logged_in,
                    account,
                    blogs: Vec::new(),
                });
            }
        }
        Ok(PlatformAuthStatus::logged_out())
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    result
}

pub async fn publish_tiktok_video(
    port: u16,
    post: &ShortsVideoPost,
    _options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let video_file = prepare_video_file_path(&post.video_path)?;
    on_progress("TikTok Studio 접속 및 로그인 확인 중...");

    let tab = cdp::new_tab(port, "https://www.tiktok.com/tiktokstudio/upload").await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1360, 920).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "틱톡 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1600)).await;

    let url_now = current_url(&mut cdp).await.unwrap_or_default();
    if url_now.contains("/login") {
        return Err(
            "TIKTOK_LOGIN_REQUIRED|틱톡 로그인이 필요합니다. 선택한 브라우저 프로필의 로그인 창에서 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    on_progress("틱톡 영상 MP4 첨부 중...");
    let files = vec![video_file];
    let mut attached = false;
    for _ in 0..20 {
        if cdp
            .set_file_input_files(
                r#"document.querySelector('input[type="file"][accept*="video"], input[type="file"]')"#,
                &files,
            )
            .await
            .is_ok()
        {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    if !attached {
        return Err("TikTok Studio 동영상 업로드 입력창을 찾지 못했습니다.".to_string());
    }

    on_progress("틱톡 영상 업로드·인코딩 대기 중...");
    tokio::time::sleep(Duration::from_millis(3500)).await;

    if !post.caption.trim().is_empty() {
        on_progress("틱톡 캡션 · 해시태그 입력 중...");
        if let Some((cx, cy)) = eval_point(
            &mut cdp,
            r#"(() => {
                const el = document.querySelector('.public-DraftEditor-content, [contenteditable="true"][role="combobox"], [contenteditable="true"]');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(20, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(cx, cy).await?;
            tokio::time::sleep(Duration::from_millis(200)).await;
            cdp.select_all().await?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.insert_text(post.caption.trim()).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    on_progress("틱톡 게시 버튼 클릭 중...");
    let mut clicked_post = false;
    for _ in 0..30 {
        if let Some((px, py)) = eval_point(
            &mut cdp,
            r#"(() => {
                const btn = document.querySelector('[data-e2e="post_video_button"]')
                    || Array.from(document.querySelectorAll('button')).find(b => {
                        if (b.disabled || b.getAttribute('aria-disabled') === 'true') return false;
                        const t = (b.innerText || '').trim();
                        return /^(게시|Post|업로드)$/i.test(t);
                    });
                if (!btn || btn.disabled || btn.getAttribute('aria-disabled') === 'true') return null;
                btn.scrollIntoView({ block: 'center' });
                const r = btn.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) return null;
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(px, py).await?;
            clicked_post = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
    }
    if !clicked_post {
        return Err("틱톡 '게시' 버튼이 활성화되지 않았습니다. 전용 Chrome 창에서 업로드 상태를 확인해 주세요.".to_string());
    }

    tokio::time::sleep(Duration::from_millis(3500)).await;
    let final_url = current_url(&mut cdp)
        .await
        .or_else(|| Some("https://www.tiktok.com/tiktokstudio/content".to_string()));
    Ok(PublishResult {
        url: final_url,
        message: "틱톡에 쇼츠 영상을 업로드했습니다.".to_string(),
        images_uploaded: 1,
    })
}

// ---------- 3. Instagram Reels Video Upload ----------

pub async fn publish_instagram_reels_video(
    port: u16,
    post: &ShortsVideoPost,
    _options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let video_file = prepare_video_file_path(&post.video_path)?;
    on_progress("인스타그램 접속 및 로그인 확인 중...");

    let tab = cdp::new_tab(port, "https://www.instagram.com/").await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1280, 900).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "인스타그램 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;

    let auth_ok = cdp
        .eval(
            r#"!location.href.includes('/accounts/login') && !document.querySelector('input[name="username"]')"#,
            None,
        )
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !auth_ok {
        return Err(
            "INSTAGRAM_LOGIN_REQUIRED|인스타그램 로그인이 필요합니다. 선택한 브라우저 프로필에서 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    on_progress("인스타그램 새 릴스 작성 창 여는 중...");
    let mut opened = false;
    for _ in 0..16 {
        if let Some((x, y)) = eval_point(
            &mut cdp,
            r#"(() => {
                const svg = document.querySelector('svg[aria-label="새로운 게시물"], svg[aria-label="New post"], svg[aria-label="만들기"], svg[aria-label="Create"]');
                let target = svg ? (svg.closest('a, button, [role="button"], [role="link"]') || svg) : null;
                if (!target) {
                    target = Array.from(document.querySelectorAll('a, button, [role="button"], span'))
                        .find(e => /^(만들기|새로운 게시물|Create|New post)$/i.test((e.innerText || '').trim()));
                }
                if (!target) return null;
                const r = target.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) return null;
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            opened = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    if !opened {
        return Err("인스타그램 '만들기' 버튼을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(700)).await;

    let has_input = cdp
        .eval(r#"Boolean(document.querySelector('[role="dialog"] input[type="file"]'))"#, None)
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !has_input {
        if let Some((x, y)) = eval_point(
            &mut cdp,
            r#"(() => {
                const item = Array.from(document.querySelectorAll('a, button, [role="menuitem"], [role="button"], span'))
                    .find(e => e.children.length === 0 && /^(게시물|Post|릴스|Reel)$/i.test((e.innerText || '').trim()));
                if (!item) return null;
                const r = item.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(800)).await;
        }
    }

    on_progress("인스타그램 릴스 MP4 첨부 중...");
    let files = vec![video_file];
    let mut attached = false;
    for _ in 0..16 {
        if cdp
            .set_file_input_files(
                r#"document.querySelector('[role="dialog"] input[type="file"], input[type="file"]')"#,
                &files,
            )
            .await
            .is_ok()
        {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("인스타그램 영상 업로드 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(2000)).await;

    // Dismiss optional "Video posts are now shared as reels" ("확인"/"OK") notice
    let _ = cdp
        .eval(
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const okBtn = Array.from(dlg.querySelectorAll('button')).find(b => /^(확인|OK)$/i.test((b.innerText || '').trim()));
                if (okBtn) { okBtn.click(); return true; }
                return false;
            })()"#,
            None,
        )
        .await;
    tokio::time::sleep(Duration::from_millis(600)).await;

    // Click Next twice
    for step in 1..=2 {
        on_progress(&format!("인스타그램 릴스 편집 단계 이동 ({}/2)...", step));
        for _ in 0..16 {
            if let Some((nx, ny)) = eval_point(
                &mut cdp,
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]') || document;
                    const el = Array.from(dlg.querySelectorAll('button, [role="button"]'))
                        .find(b => /^(다음|Next)$/i.test((b.innerText || '').trim()) && b.getBoundingClientRect().width > 0);
                    if (!el) return null;
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            {
                cdp.click_point(nx, ny).await?;
                break;
            }
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
    }

    if !post.caption.trim().is_empty() {
        on_progress("인스타그램 릴스 캡션 입력 중...");
        if let Some((cx, cy)) = eval_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = dlg.querySelector('[aria-label*="문구"], [aria-label*="caption" i], [role="textbox"][contenteditable="true"], textarea');
                if (!el) return null;
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(20, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(cx, cy).await?;
            tokio::time::sleep(Duration::from_millis(200)).await;
            cdp.insert_text(post.caption.trim()).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    on_progress("인스타그램 릴스 공유 중...");
    let share_pt = eval_point(
        &mut cdp,
        r#"(() => {
            const dlg = document.querySelector('[role="dialog"]') || document;
            const el = Array.from(dlg.querySelectorAll('button, [role="button"]'))
                .find(b => /^(공유하기|공유|Share)$/i.test((b.innerText || '').trim()) && b.getBoundingClientRect().width > 0);
            if (!el) return null;
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "인스타그램 '공유하기' 버튼을 찾지 못했습니다.".to_string())?;
    cdp.click_point(share_pt.0, share_pt.1).await?;

    on_progress("인스타그램 릴스 처리 완료 대기 중...");
    for _ in 0..75 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let done = cdp
            .eval(
                r#"(() => {
                    const txt = document.body?.innerText || '';
                    if (/릴스가 공유되었습니다|게시물이 공유되었습니다|Your reel has been shared|Your post has been shared/i.test(txt)) return true;
                    return !document.querySelector('[role="dialog"]');
                })()"#,
                None,
            )
            .await
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if done {
            break;
        }
    }

    Ok(PublishResult {
        url: current_url(&mut cdp)
            .await
            .or_else(|| Some("https://www.instagram.com/".to_string())),
        message: "인스타그램(릴스)에 쇼츠 영상을 업로드했습니다.".to_string(),
        images_uploaded: 1,
    })
}

// ---------- 4. Threads Video Upload ----------

pub async fn publish_threads_video(
    port: u16,
    post: &ShortsVideoPost,
    _options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let video_file = prepare_video_file_path(&post.video_path)?;
    let caption = truncate_threads_caption(&post.caption);
    on_progress("쓰레드 접속 및 로그인 확인 중...");

    let tab = cdp::new_tab(port, "https://www.threads.com/").await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1280, 900).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "쓰레드 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1400)).await;

    let logged_in = cdp
        .eval(
            r#"!location.href.includes('/login') && !document.querySelector('input[type="password"]')"#,
            None,
        )
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !logged_in {
        return Err(
            "THREADS_LOGIN_REQUIRED|쓰레드 로그인이 필요합니다. 선택한 브라우저 프로필에서 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    on_progress("쓰레드 새 게시물 창 여는 중...");
    for _ in 0..16 {
        if let Some((x, y)) = eval_point(
            &mut cdp,
            r#"(() => {
                const svg = document.querySelector('svg[aria-label="만들기"], svg[aria-label="Create"]');
                let t = svg ? (svg.closest('button, [role="button"], a') || svg) : null;
                if (!t) {
                    t = Array.from(document.querySelectorAll('button, [role="button"], div, span'))
                        .find(e => /^(새로운 소식이 있나요\?|What's new\?|스레드 시작하기|Start a thread)$/i.test((e.innerText || '').trim()));
                }
                if (!t) return null;
                const r = t.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) return null;
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    tokio::time::sleep(Duration::from_millis(900)).await;

    on_progress("쓰레드 영상 MP4 첨부 중...");
    let files = vec![video_file];
    let mut attached = false;
    for _ in 0..16 {
        if cdp
            .set_file_input_files(
                r#"document.querySelector('[role="dialog"] input[type="file"], input[type="file"]')"#,
                &files,
            )
            .await
            .is_ok()
        {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("쓰레드 동영상 첨부 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(3000)).await;

    if !caption.is_empty() {
        on_progress("쓰레드 캡션 입력 중...");
        if let Some((cx, cy)) = eval_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = dlg.querySelector('[role="textbox"][contenteditable="true"], [contenteditable="true"], textarea');
                if (!el) return null;
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(20, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(cx, cy).await?;
            tokio::time::sleep(Duration::from_millis(200)).await;
            cdp.insert_text(&caption).await?;
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    }

    on_progress("쓰레드 게시 중...");
    let post_pt = eval_point(
        &mut cdp,
        r#"(() => {
            const dlg = document.querySelector('[role="dialog"]') || document;
            const list = Array.from(dlg.querySelectorAll('button, [role="button"]')).filter(b => {
                if (b.disabled || b.getAttribute('aria-disabled') === 'true') return false;
                return /^(게시|Post)$/i.test((b.innerText || '').trim()) && b.getBoundingClientRect().width > 0;
            });
            const el = list[list.length - 1];
            if (!el) return null;
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "쓰레드 '게시' 버튼을 찾지 못했습니다.".to_string())?;
    cdp.click_point(post_pt.0, post_pt.1).await?;

    for _ in 0..45 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let done = cdp
            .eval(
                r#"!document.querySelector('[role="dialog"] [role="textbox"][contenteditable="true"]')"#,
                None,
            )
            .await
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if done {
            break;
        }
    }

    Ok(PublishResult {
        url: current_url(&mut cdp)
            .await
            .or_else(|| Some("https://www.threads.com/".to_string())),
        message: "쓰레드에 쇼츠 영상을 업로드했습니다.".to_string(),
        images_uploaded: 1,
    })
}

// ---------- 5. Naver TV / Clip Creator Studio Login & Upload ----------

pub async fn check_naver_tv_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://creator.naver.com/").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "네이버TV 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('nid.naver.com') || document.querySelector('#id, #pw')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        if (!href.includes('naver.com')) return { decided: false };
                        const loginBtn = Array.from(document.querySelectorAll('a, button'))
                            .find(e => /^(로그인|네이버 로그인)$/i.test((e.innerText || '').trim()));
                        if (loginBtn) return { decided: true, logged_in: false, account: null };
                        const hasStudio = Boolean(
                            document.querySelector('[class*="channel"], [class*="profile"], [class*="upload"], a[href*="upload"], nav')
                        );
                        if (!hasStudio) return { decided: false };
                        const nameEl = document.querySelector('[class*="channel_name"], [class*="nickname"], [class*="user_name"]');
                        const account = nameEl ? (nameEl.textContent || '').trim() || null : null;
                        return { decided: true, logged_in: true, account };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val.get("account").and_then(Value::as_str).map(str::to_string);
                return Ok(PlatformAuthStatus {
                    logged_in,
                    account,
                    blogs: Vec::new(),
                });
            }
        }
        Ok(PlatformAuthStatus::logged_out())
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    result
}

pub async fn publish_naver_tv_video(
    port: u16,
    post: &ShortsVideoPost,
    options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let video_file = prepare_video_file_path(&post.video_path)?;
    let start_url = options
        .target_url
        .as_deref()
        .map(str::trim)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .unwrap_or("https://creator.naver.com/");

    on_progress("네이버TV 크리에이터 스튜디오 접속 중...");
    let tab = cdp::new_tab(port, start_url).await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1360, 920).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "네이버TV 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1600)).await;

    let url_now = current_url(&mut cdp).await.unwrap_or_default();
    if url_now.contains("nid.naver.com") {
        return Err(
            "NAVER_TV_LOGIN_REQUIRED|네이버TV(네이버) 로그인이 필요합니다. 선택한 브라우저 프로필의 로그인 창에서 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    // Open video/clip upload screen if not already on an upload page
    let has_file_input = cdp
        .eval(r#"Boolean(document.querySelector('input[type="file"]'))"#, None)
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !has_file_input {
        on_progress("네이버TV 동영상 업로드 화면으로 이동 중...");
        if let Some((ux, uy)) = eval_point(
            &mut cdp,
            r#"(() => {
                const el = Array.from(document.querySelectorAll('a, button'))
                    .find(e => /동영상 업로드|클립 업로드|업로드|새 동영상|만들기/i.test((e.innerText || '').trim()) && e.getBoundingClientRect().width > 0);
                if (!el) return null;
                const r = el.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(ux, uy).await?;
            tokio::time::sleep(Duration::from_millis(1400)).await;
        }
    }

    on_progress("네이버TV MP4 파일 첨부 중...");
    let files = vec![video_file];
    let mut attached = false;
    for _ in 0..18 {
        if cdp
            .set_file_input_files(
                r#"document.querySelector('input[type="file"][accept*="video"], input[type="file"]')"#,
                &files,
            )
            .await
            .is_ok()
        {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    if !attached {
        return Err(
            "네이버TV 업로드 입력창(<input type=\"file\">)을 찾지 못했습니다. 네이버 크리에이터 스튜디오에서 채널 개설 및 업로드 권한을 확인해 주세요."
                .to_string(),
        );
    }

    on_progress("네이버TV 제목 · 설명 입력 중...");
    tokio::time::sleep(Duration::from_millis(2500)).await;

    let clean_title: String = post.title.trim().chars().take(80).collect();
    if !clean_title.is_empty() {
        if let Some((tx, ty)) = eval_point(
            &mut cdp,
            r#"(() => {
                const el = document.querySelector('input[placeholder*="제목"], input[name*="title" i], textarea[placeholder*="제목"]');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(tx, ty).await?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.select_all().await?;
            cdp.insert_text(&clean_title).await?;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    if !post.caption.trim().is_empty() {
        if let Some((dx, dy)) = eval_point(
            &mut cdp,
            r#"(() => {
                const el = document.querySelector('textarea[placeholder*="설명"], textarea[placeholder*="내용"], textarea[name*="desc" i], [contenteditable="true"]');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(24, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(dx, dy).await?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.insert_text(post.caption.trim()).await?;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    on_progress("네이버TV 게시/발행 버튼 클릭 중...");
    let pub_pt = eval_point(
        &mut cdp,
        r#"(() => {
            const btns = Array.from(document.querySelectorAll('button')).filter(b => {
                if (b.disabled) return false;
                const t = (b.innerText || '').trim();
                return /^(발행|게시|등록|저장|완료|Publish)$/i.test(t) && b.getBoundingClientRect().width > 0;
            });
            const el = btns[btns.length - 1];
            if (!el) return null;
            el.scrollIntoView({ block: 'center' });
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "네이버TV 발행/등록 버튼을 찾지 못했습니다. 전용 Chrome 창에서 필수 항목을 확인해 주세요.".to_string())?;
    cdp.click_point(pub_pt.0, pub_pt.1).await?;

    tokio::time::sleep(Duration::from_millis(3000)).await;
    Ok(PublishResult {
        url: current_url(&mut cdp)
            .await
            .or_else(|| Some("https://creator.naver.com/".to_string())),
        message: "네이버TV에 쇼츠 영상을 업로드했습니다.".to_string(),
        images_uploaded: 1,
    })
}

/// Dispatches a Shorts MP4 video upload to one of the 5 supported video platforms.
pub async fn publish_video_to_platform(
    platform: &str,
    port: u16,
    post: &ShortsVideoPost,
    options: &VideoPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    match normalize_video_platform(platform) {
        Some("youtube") => publish_youtube_shorts(port, post, options, on_progress).await,
        Some("tiktok") => publish_tiktok_video(port, post, options, on_progress).await,
        Some("instagram") => publish_instagram_reels_video(port, post, options, on_progress).await,
        Some("threads") => publish_threads_video(port, post, options, on_progress).await,
        Some("naver_tv") => publish_naver_tv_video(port, post, options, on_progress).await,
        _ => Err(format!(
            "INVALID_INPUT|지원하지 않는 영상 업로드 플랫폼입니다: {}",
            platform
        )),
    }
}

pub async fn check_video_platform_login(
    platform: &str,
    port: u16,
) -> Result<PlatformAuthStatus, String> {
    match normalize_video_platform(platform) {
        Some("youtube") => check_youtube_login(port).await,
        Some("tiktok") => check_tiktok_login(port).await,
        Some("instagram") => check_instagram_login(port).await,
        Some("threads") => check_threads_login(port).await,
        Some("naver_tv") => check_naver_tv_login(port).await,
        _ => Err(format!("지원하지 않는 플랫폼입니다: {}", platform)),
    }
}

pub fn make_video_outcome(
    platform: String,
    profile_id: Option<String>,
    res: Result<PublishResult, String>,
) -> SnsPlatformPublishOutcome {
    let display_name = video_platform_display_name(&platform).to_string();
    match res {
        Ok(r) => SnsPlatformPublishOutcome {
            platform,
            display_name,
            ok: true,
            url: r.url,
            message: r.message,
            images_uploaded: r.images_uploaded,
            profile_id,
        },
        Err(err) => SnsPlatformPublishOutcome {
            platform,
            display_name,
            ok: false,
            url: None,
            message: err,
            images_uploaded: 0,
            profile_id,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_video_platform_supports_all_five_platforms() {
        assert_eq!(normalize_video_platform("유튜브"), Some("youtube"));
        assert_eq!(normalize_video_platform("YouTube"), Some("youtube"));
        assert_eq!(normalize_video_platform("틱톡"), Some("tiktok"));
        assert_eq!(normalize_video_platform("인스타"), Some("instagram"));
        assert_eq!(normalize_video_platform("쓰레드"), Some("threads"));
        assert_eq!(normalize_video_platform("네이버TV"), Some("naver_tv"));
        assert_eq!(normalize_video_platform("naver_tv"), Some("naver_tv"));
        assert_eq!(normalize_video_platform("facebook"), None);
    }

    #[test]
    fn normalize_video_targets_allows_same_platform_with_different_profiles() {
        let targets = normalize_video_targets(&[
            SnsUploadTarget {
                platform: "youtube".to_string(),
                profile_id: None,
                target_url: None,
                visibility: Some("PUBLIC".to_string()),
            },
            SnsUploadTarget {
                platform: "youtube".to_string(),
                profile_id: Some("acc_sub".to_string()),
                target_url: None,
                visibility: Some("unlisted".to_string()),
            },
            SnsUploadTarget {
                platform: "youtube".to_string(),
                profile_id: Some("acc_sub".to_string()),
                target_url: None,
                visibility: None,
            },
        ]);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].profile_id, None);
        assert_eq!(targets[1].profile_id.as_deref(), Some("acc_sub"));
        assert_eq!(targets[1].visibility.as_deref(), Some("unlisted"));
    }
}

use crate::cdp::{self, CdpSession};
use crate::platforms::{
    BlogPlatform, PlatformAuthStatus, PlatformBlog, Post, ProgressFn, PublishOptions, PublishResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

pub const INSTAGRAM_LOGIN_URL: &str = "https://www.instagram.com/accounts/login/";
pub const FACEBOOK_LOGIN_URL: &str = "https://www.facebook.com/login/";
pub const THREADS_LOGIN_URL: &str = "https://www.threads.com/login";

pub const SUPPORTED_SNS_PLATFORMS: &[&str] = &["instagram", "facebook", "threads"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnsCardNewsPost {
    pub title: String,
    pub caption: String,
    pub images: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SnsPublishOptions {
    #[serde(default)]
    pub target_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnsUploadTarget {
    pub platform: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub target_url: Option<String>,
    #[serde(default)]
    pub visibility: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnsPlatformPublishOutcome {
    pub platform: String,
    pub display_name: String,
    pub ok: bool,
    pub url: Option<String>,
    pub message: String,
    pub images_uploaded: usize,
    pub profile_id: Option<String>,
}

pub fn normalize_sns_platform(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "instagram" | "insta" | "ig" | "인스타그램" | "인스타" => Some("instagram"),
        "facebook" | "fb" | "페이스북" | "페북" => Some("facebook"),
        "threads" | "thread" | "쓰레드" | "스레드" => Some("threads"),
        _ => None,
    }
}

pub fn sns_display_name(platform: &str) -> &'static str {
    match normalize_sns_platform(platform) {
        Some("instagram") => "인스타그램",
        Some("facebook") => "페이스북",
        Some("threads") => "쓰레드",
        _ => "SNS",
    }
}

pub fn normalize_sns_platforms_list(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        if let Some(norm) = normalize_sns_platform(item) {
            if !out.iter().any(|x| x == norm) {
                out.push(norm.to_string());
            }
        }
    }
    out
}

/// Threads enforces a 500-character limit per post. Truncates gracefully on char boundary.
pub fn truncate_threads_caption(caption: &str) -> String {
    let trimmed = caption.trim();
    if trimmed.chars().count() <= 490 {
        return trimmed.to_string();
    }
    let mut s: String = trimmed.chars().take(486).collect();
    s.push_str("...");
    s
}

/// Validates and normalizes local slide image paths for a specific SNS platform's carousel limit.
pub fn prepare_sns_image_paths(platform: &str, images: &[String]) -> Result<Vec<String>, String> {
    let max_images = match normalize_sns_platform(platform) {
        Some("instagram") => 10usize,
        Some("threads") => 20usize,
        Some("facebook") => 10usize,
        _ => 10usize,
    };
    let mut out = Vec::new();
    for raw in images {
        let p = Path::new(raw.trim());
        if p.is_file() {
            let abs = p
                .canonicalize()
                .unwrap_or_else(|_| p.to_path_buf())
                .to_string_lossy()
                .to_string();
            // Strip Windows extended-length prefix `\\?\` because Chrome DOM.setFileInputFiles expects normal paths.
            let clean = abs.strip_prefix(r"\\?\").unwrap_or(&abs).to_string();
            out.push(clean);
            if out.len() >= max_images {
                break;
            }
        }
    }
    if out.is_empty() {
        return Err(
            "INVALID_INPUT|업로드할 카드뉴스 슬라이드 이미지가 없습니다. 먼저 이미지를 생성해 주세요."
                .to_string(),
        );
    }
    Ok(out)
}

// ---------- BlogPlatform trait adapters (for unified login browser & check_platform_login) ----------

pub struct InstagramPlatform;
pub struct FacebookPlatform;
pub struct ThreadsPlatform;

impl BlogPlatform for InstagramPlatform {
    fn id(&self) -> &'static str {
        "instagram"
    }
    fn display_name(&self) -> &'static str {
        "인스타그램"
    }
    fn login_url(&self) -> &'static str {
        INSTAGRAM_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_instagram_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let sns_post = SnsCardNewsPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            images: post.images.clone(),
        };
        let sns_opts = SnsPublishOptions {
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_instagram_cardnews(port, &sns_post, &sns_opts, on_progress).await })
    }
}

impl BlogPlatform for FacebookPlatform {
    fn id(&self) -> &'static str {
        "facebook"
    }
    fn display_name(&self) -> &'static str {
        "페이스북"
    }
    fn login_url(&self) -> &'static str {
        FACEBOOK_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_facebook_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let sns_post = SnsCardNewsPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            images: post.images.clone(),
        };
        let sns_opts = SnsPublishOptions {
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_facebook_cardnews(port, &sns_post, &sns_opts, on_progress).await })
    }
}

impl BlogPlatform for ThreadsPlatform {
    fn id(&self) -> &'static str {
        "threads"
    }
    fn display_name(&self) -> &'static str {
        "쓰레드"
    }
    fn login_url(&self) -> &'static str {
        THREADS_LOGIN_URL
    }
    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_threads_login(port))
    }
    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        let sns_post = SnsCardNewsPost {
            title: post.title.clone(),
            caption: post.html.clone(),
            images: post.images.clone(),
        };
        let sns_opts = SnsPublishOptions {
            target_url: options.blog_url.clone(),
        };
        Box::pin(async move { publish_threads_cardnews(port, &sns_post, &sns_opts, on_progress).await })
    }
}

// ---------- Shared CDP helpers ----------

async fn wait_for_document_ready(cdp: &mut CdpSession, max_iters: usize) {
    for _ in 0..max_iters {
        if let Ok(v) = cdp
            .eval("document.readyState === 'complete' || document.readyState === 'interactive'", None)
            .await
        {
            if v.as_bool() == Some(true) {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

async fn eval_click_point(cdp: &mut CdpSession, expr: &str) -> Result<Option<(f64, f64)>, String> {
    let val = cdp.eval(expr, None).await?;
    let Some(x) = val.get("x").and_then(Value::as_f64) else {
        return Ok(None);
    };
    let Some(y) = val.get("y").and_then(Value::as_f64) else {
        return Ok(None);
    };
    Ok(Some((x, y)))
}

async fn current_page_url(cdp: &mut CdpSession) -> Option<String> {
    cdp.eval("window.location.href", None)
        .await
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
}

// ---------- 1. Instagram Login & Card News Carousel Upload ----------

pub async fn check_instagram_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://www.instagram.com/").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "인스타그램 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_for_document_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('/accounts/login') || document.querySelector('input[name="username"]')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        const hasCookie = document.cookie.includes('ds_user_id=');
                        const hasNav = Boolean(
                            document.querySelector('svg[aria-label="새로운 게시물"], svg[aria-label="New post"], svg[aria-label="만들기"], svg[aria-label="Create"], a[href="/direct/inbox/"], a[href*="/explore/"]')
                        );
                        if (!hasCookie && !hasNav) {
                            return { decided: false };
                        }
                        let account = null;
                        const profLinks = Array.from(document.querySelectorAll('a[href^="/"]'));
                        for (const a of profLinks) {
                            const img = a.querySelector('img[alt]');
                            if (img && (/프로필|profile/i.test(img.alt || ''))) {
                                const seg = (a.getAttribute('href') || '').replace(/^\/+|\/+$/g, '');
                                if (seg && !seg.includes('/') && !['explore','reels','direct','accounts'].includes(seg)) {
                                    account = '@' + seg;
                                    break;
                                }
                            }
                        }
                        return { decided: true, logged_in: true, account };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val
                    .get("account")
                    .and_then(Value::as_str)
                    .map(str::to_string);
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

pub async fn publish_instagram_cardnews(
    port: u16,
    post: &SnsCardNewsPost,
    _options: &SnsPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let files = prepare_sns_image_paths("instagram", &post.images)?;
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
    wait_for_document_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;

    // Verify logged in
    let login_check = cdp
        .eval(
            r#"(() => {
                if (location.href.includes('/accounts/login') || document.querySelector('input[name="username"]')) {
                    return false;
                }
                return document.cookie.includes('ds_user_id=')
                    || Boolean(document.querySelector('svg[aria-label="새로운 게시물"], svg[aria-label="New post"], svg[aria-label="만들기"], svg[aria-label="Create"], a[href="/direct/inbox/"]'));
            })()"#,
            None,
        )
        .await
        .unwrap_or(Value::Bool(false));
    if login_check.as_bool() != Some(true) {
        return Err(
            "INSTAGRAM_LOGIN_REQUIRED|인스타그램 로그인이 필요합니다. '인스타그램 로그인 창 열기'로 전용 Chrome에 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    // Dismiss optional notification/cookie popup if present
    let _ = cdp
        .eval(
            r#"(() => {
                const btns = Array.from(document.querySelectorAll('button'));
                const later = btns.find(b => /^(나중에 하기|Not Now|Decline|거절)$/i.test((b.innerText || '').trim()));
                if (later) later.click();
            })()"#,
            None,
        )
        .await;
    tokio::time::sleep(Duration::from_millis(400)).await;

    // 1. Click Create / New post button
    on_progress("인스타그램 새 게시물 작성 창 여는 중...");
    let mut opened_create = false;
    for _ in 0..16 {
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const isVis = el => {
                    if (!el) return false;
                    const r = el.getBoundingClientRect();
                    return r.width > 0 && r.height > 0;
                };
                const svg = document.querySelector('svg[aria-label="새로운 게시물"], svg[aria-label="New post"], svg[aria-label="만들기"], svg[aria-label="Create"]');
                let target = svg ? (svg.closest('a, button, [role="button"], [role="link"]') || svg) : null;
                if (!isVis(target)) {
                    target = Array.from(document.querySelectorAll('a, button, [role="button"], span'))
                        .find(el => isVis(el) && /^(만들기|새로운 게시물|Create|New post)$/i.test((el.innerText || '').trim()));
                }
                if (!isVis(target)) return null;
                target.scrollIntoView({ block: 'center' });
                const r = target.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            opened_create = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    if !opened_create {
        return Err("인스타그램 '만들기(새 게시물)' 버튼을 찾지 못했습니다. 전용 Chrome 창에서 로그인 상태를 확인해 주세요.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(700)).await;

    // If a dropdown menu ("게시물" / "Post") opened before the modal, click "게시물" / "Post"
    let has_dialog_input = cdp
        .eval(
            r#"Boolean(document.querySelector('[role="dialog"] input[type="file"], form input[type="file"]'))"#,
            None,
        )
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !has_dialog_input {
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const isVis = el => {
                    if (!el) return false;
                    const r = el.getBoundingClientRect();
                    return r.width > 0 && r.height > 0;
                };
                const item = Array.from(document.querySelectorAll('a, button, [role="menuitem"], [role="button"], span, div'))
                    .find(el => isVis(el) && el.children.length === 0 && /^(게시물|Post)$/i.test((el.innerText || '').trim()));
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

    // 2. Attach all carousel slide images via CDP DOM.setFileInputFiles
    on_progress(&format!(
        "인스타그램 카드뉴스 이미지 {}장 첨부 중...",
        files.len()
    ));
    let mut attached = false;
    for _ in 0..16 {
        let attach_res = cdp
            .set_file_input_files(
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]');
                    if (dlg) {
                        const inp = dlg.querySelector('input[type="file"][multiple], input[type="file"]');
                        if (inp) return inp;
                    }
                    const all = Array.from(document.querySelectorAll('input[type="file"]'));
                    return all.find(i => i.multiple) || all[all.length - 1] || null;
                })()"#,
                &files,
            )
            .await;
        if attach_res.is_ok() {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("인스타그램 이미지 업로드 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(1600)).await;

    // Optional: try selecting Original / 4:5 aspect ratio so vertical cardnews isn't square-cropped
    let _ = cdp
        .eval(
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]');
                if (!dlg) return false;
                const ratioSvg = dlg.querySelector('svg[aria-label*="자르기"], svg[aria-label*="crop" i], svg[aria-label*="Select crop" i]');
                const btn = ratioSvg ? ratioSvg.closest('button') : null;
                if (btn) { btn.click(); return true; }
                return false;
            })()"#,
            None,
        )
        .await;
    tokio::time::sleep(Duration::from_millis(450)).await;
    let _ = cdp
        .eval(
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const opt = Array.from(dlg.querySelectorAll('button, [role="button"], span'))
                    .find(el => /^(원본|Original|4:5)$/i.test((el.innerText || '').trim()));
                if (opt) { (opt.closest('button, [role="button"]') || opt).click(); return true; }
                return false;
            })()"#,
            None,
        )
        .await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    // 3. Click "다음" / "Next" twice (Crop -> Filters -> Caption)
    for step_idx in 1..=2 {
        on_progress(&format!("인스타그램 편집 단계 이동 ({}/2)...", step_idx));
        let mut clicked = false;
        for _ in 0..16 {
            if let Some((x, y)) = eval_click_point(
                &mut cdp,
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]') || document;
                    const btns = Array.from(dlg.querySelectorAll('button, [role="button"]'));
                    const el = btns.find(b => {
                        const t = (b.innerText || '').trim();
                        const r = b.getBoundingClientRect();
                        return r.width > 0 && r.height > 0 && /^(다음|Next)$/i.test(t);
                    });
                    if (!el) return null;
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            {
                cdp.click_point(x, y).await?;
                clicked = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        if !clicked {
            return Err(format!(
                "인스타그램 '다음' 버튼({}/2 단계)을 찾지 못했습니다.",
                step_idx
            ));
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
    }

    // 4. Fill caption
    if !post.caption.trim().is_empty() {
        on_progress("인스타그램 캡션 · 해시태그 입력 중...");
        let caption_pt = eval_click_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = dlg.querySelector('[aria-label*="문구"], [aria-label*="caption" i], [role="textbox"][contenteditable="true"], textarea');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(24, r.height / 2) };
            })()"#,
        )
        .await?;
        if let Some((x, y)) = caption_pt {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            cdp.insert_text(post.caption.trim()).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    // 5. Click "공유하기" / "Share"
    on_progress("인스타그램 게시물 공유 중...");
    let share_pt = eval_click_point(
        &mut cdp,
        r#"(() => {
            const dlg = document.querySelector('[role="dialog"]') || document;
            const btns = Array.from(dlg.querySelectorAll('button, [role="button"]'));
            const el = btns.find(b => {
                const t = (b.innerText || '').trim();
                const r = b.getBoundingClientRect();
                return r.width > 0 && r.height > 0 && /^(공유하기|공유|Share)$/i.test(t);
            });
            if (!el) return null;
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "인스타그램 '공유하기' 버튼을 찾지 못했습니다.".to_string())?;
    cdp.click_point(share_pt.0, share_pt.1).await?;

    // 6. Wait for upload completion confirmation
    on_progress("인스타그램 업로드 완료 확인 중...");
    let mut confirmed_shared = false;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let state = cdp
            .eval(
                r#"(() => {
                    const txt = (document.body?.innerText || '');
                    if (/게시물이 공유되었습니다|릴스가 공유되었습니다|Your post has been shared|Post shared/i.test(txt)) {
                        return 'shared';
                    }
                    if (!document.querySelector('[role="dialog"]')) {
                        return 'closed';
                    }
                    return 'pending';
                })()"#,
                None,
            )
            .await
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "pending".to_string());
        if state == "shared" || state == "closed" {
            confirmed_shared = true;
            break;
        }
    }

    let url = current_page_url(&mut cdp)
        .await
        .or_else(|| Some("https://www.instagram.com/".to_string()));
    Ok(PublishResult {
        url,
        message: if confirmed_shared {
            format!(
                "인스타그램에 카드뉴스({}장)를 업로드했습니다.",
                files.len()
            )
        } else {
            format!(
                "인스타그램에 카드뉴스({}장) 공유를 요청했습니다. 전용 Chrome 창에서 완료 상태를 확인해 주세요.",
                files.len()
            )
        },
        images_uploaded: files.len(),
    })
}

// ---------- 2. Facebook Login & Card News Upload ----------

pub async fn check_facebook_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://www.facebook.com/").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "페이스북 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_for_document_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('/login') || document.querySelector('input[name="email"][type="text"], input[name="pass"]')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        const hasCookie = document.cookie.includes('c_user=');
                        const hasNav = Boolean(
                            document.querySelector('[role="navigation"], [aria-label*="프로필"], [aria-label*="Your profile"], [aria-label*="Account"], [aria-label*="계정"]')
                        );
                        if (!hasCookie && !hasNav) {
                            return { decided: false };
                        }
                        let account = null;
                        const profEl = document.querySelector('a[href*="/me"], a[aria-label*="프로필"], a[aria-label*="profile" i]');
                        if (profEl) {
                            const txt = (profEl.innerText || profEl.getAttribute('aria-label') || '').trim();
                            if (txt && txt.length <= 40) account = txt;
                        }
                        return { decided: true, logged_in: true, account };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val
                    .get("account")
                    .and_then(Value::as_str)
                    .map(str::to_string);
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

pub async fn publish_facebook_cardnews(
    port: u16,
    post: &SnsCardNewsPost,
    options: &SnsPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let files = prepare_sns_image_paths("facebook", &post.images)?;
    let target_url = options
        .target_url
        .as_deref()
        .map(str::trim)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .unwrap_or("https://www.facebook.com/");

    on_progress("페이스북 접속 및 로그인 확인 중...");
    let tab = cdp::new_tab(port, target_url).await?;
    let tab_id = tab.id.clone();
    cdp::activate_tab(port, &tab_id).await?;
    cdp::ensure_window_min_size(port, &tab_id, 1280, 900).await;

    let ws = tab
        .web_socket_debugger_url
        .ok_or_else(|| "페이스북 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws).await?;
    let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
    wait_for_document_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1400)).await;

    let logged_in = cdp
        .eval(
            r#"(() => {
                if (location.href.includes('/login') || document.querySelector('input[name="email"][type="text"], input[name="pass"]')) {
                    return false;
                }
                return document.cookie.includes('c_user=') || Boolean(document.querySelector('[role="navigation"]'));
            })()"#,
            None,
        )
        .await
        .unwrap_or(Value::Bool(false));
    if logged_in.as_bool() != Some(true) {
        return Err(
            "FACEBOOK_LOGIN_REQUIRED|페이스북 로그인이 필요합니다. '페이스북 로그인 창 열기'로 전용 Chrome에 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    // 1. Open Post Composer
    on_progress("페이스북 게시물 작성 창 여는 중...");
    let mut opened = false;
    for _ in 0..16 {
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const isVis = el => {
                    if (!el) return false;
                    const r = el.getBoundingClientRect();
                    return r.width > 0 && r.height > 0;
                };
                const candidates = Array.from(document.querySelectorAll('[role="button"], button, span'));
                const el = candidates.find(e => {
                    if (!isVis(e)) return false;
                    const t = (e.innerText || e.getAttribute('aria-label') || '').trim();
                    return /사진\/동영상|Photo\/video|무슨 생각을 하고 계신가요|What's on your mind|게시물 만들기|Create post/i.test(t);
                });
                if (!el) return null;
                const btn = el.closest('[role="button"], button') || el;
                btn.scrollIntoView({ block: 'center' });
                const r = btn.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            opened = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !opened {
        return Err("페이스북 게시물 작성 버튼을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(1200)).await;

    // Ensure photo/video file input is mounted inside the composer dialog
    let has_input = cdp
        .eval(
            r#"Boolean(document.querySelector('[role="dialog"] input[type="file"][accept*="image"], [role="dialog"] input[type="file"]'))"#,
            None,
        )
        .await
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !has_input {
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = Array.from(dlg.querySelectorAll('[role="button"], button'))
                    .find(b => /사진\/동영상|Photo\/video/i.test((b.getAttribute('aria-label') || b.innerText || '').trim()));
                if (!el) return null;
                const r = el.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    }

    // 2. Attach all slide images via DOM.setFileInputFiles
    on_progress(&format!(
        "페이스북 카드뉴스 이미지 {}장 첨부 중...",
        files.len()
    ));
    let mut attached = false;
    for _ in 0..16 {
        let res = cdp
            .set_file_input_files(
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]');
                    if (dlg) {
                        const all = Array.from(dlg.querySelectorAll('input[type="file"]'));
                        const preferred = all.find(i => (i.accept || '').includes('image') && i.multiple)
                            || all.find(i => (i.accept || '').includes('image'))
                            || all[0];
                        if (preferred) return preferred;
                    }
                    const globalAll = Array.from(document.querySelectorAll('input[type="file"]'));
                    return globalAll.find(i => (i.accept || '').includes('image') && i.multiple)
                        || globalAll.find(i => (i.accept || '').includes('image'))
                        || null;
                })()"#,
                &files,
            )
            .await;
        if res.is_ok() {
            attached = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("페이스북 사진 업로드 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(2000)).await;

    // 3. Enter caption in composer textbox
    if !post.caption.trim().is_empty() {
        on_progress("페이스북 본문 캡션 · 해시태그 입력 중...");
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = dlg.querySelector('[role="textbox"][contenteditable="true"], [contenteditable="true"]');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(24, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            cdp.insert_text(post.caption.trim()).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    // 4. Click "게시" / "Post" (or "다음" -> "게시" if Facebook shows a 2-step composer)
    on_progress("페이스북 게시물 발행 중...");
    let mut posted = false;
    for _ in 0..2 {
        let btn_res = cdp
            .eval(
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]') || document;
                    const btns = Array.from(dlg.querySelectorAll('[role="button"], button'));
                    const findBy = re => btns.find(b => {
                        if (b.getAttribute('aria-disabled') === 'true' || b.disabled) return false;
                        const t = (b.getAttribute('aria-label') || b.innerText || '').trim();
                        const r = b.getBoundingClientRect();
                        return r.width > 0 && r.height > 0 && re.test(t);
                    });
                    const postBtn = findBy(/^(게시|Post|게시하기)$/i);
                    if (postBtn) {
                        const r = postBtn.getBoundingClientRect();
                        return { kind: 'post', x: r.left + r.width / 2, y: r.top + r.height / 2 };
                    }
                    const nextBtn = findBy(/^(다음|Next)$/i);
                    if (nextBtn) {
                        const r = nextBtn.getBoundingClientRect();
                        return { kind: 'next', x: r.left + r.width / 2, y: r.top + r.height / 2 };
                    }
                    return null;
                })()"#,
                None,
            )
            .await
            .unwrap_or(Value::Null);

        let kind = btn_res.get("kind").and_then(Value::as_str);
        if let (Some(k), Some(x), Some(y)) = (
            kind,
            btn_res.get("x").and_then(Value::as_f64),
            btn_res.get("y").and_then(Value::as_f64),
        ) {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(1200)).await;
            if k == "post" {
                posted = true;
                break;
            }
        } else {
            break;
        }
    }
    if !posted {
        return Err("페이스북 '게시' 버튼을 찾지 못했거나 비활성 상태입니다.".to_string());
    }

    // Wait for composer dialog to close
    on_progress("페이스북 게시 완료 대기 중...");
    for _ in 0..35 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let still_open = cdp
            .eval(
                r#"Boolean(document.querySelector('[role="dialog"] [role="textbox"][contenteditable="true"]'))"#,
                None,
            )
            .await
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !still_open {
            break;
        }
    }

    let url = current_page_url(&mut cdp)
        .await
        .or_else(|| Some(target_url.to_string()));
    Ok(PublishResult {
        url,
        message: format!("페이스북에 카드뉴스({}장)를 업로드했습니다.", files.len()),
        images_uploaded: files.len(),
    })
}

// ---------- 3. Threads Login & Card News Carousel Upload ----------

pub async fn check_threads_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, "https://www.threads.com/").await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws = tab
            .web_socket_debugger_url
            .ok_or_else(|| "쓰레드 확인 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws).await?;
        wait_for_document_ready(&mut cdp, 30).await;

        for _ in 0..24 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let val = cdp
                .eval(
                    r#"(() => {
                        const href = location.href || '';
                        if (href.includes('/login') || document.querySelector('input[type="password"]')) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        const hasCookie = document.cookie.includes('ds_user_id=');
                        const hasCompose = Boolean(
                            document.querySelector('svg[aria-label="만들기"], svg[aria-label="Create"], [aria-label="만들기"], [aria-label="Create"], a[href^="/@"]')
                        );
                        const loginBtn = Array.from(document.querySelectorAll('a, button'))
                            .find(e => /^(로그인|Log in|Instagram으로 계속|Continue with Instagram)$/i.test((e.innerText || '').trim()));
                        if (!hasCookie && !hasCompose && loginBtn) {
                            return { decided: true, logged_in: false, account: null };
                        }
                        if (!hasCookie && !hasCompose) {
                            return { decided: false };
                        }
                        let account = null;
                        const profLink = document.querySelector('nav a[href^="/@"], a[href^="/@"]');
                        if (profLink) {
                            const h = (profLink.getAttribute('href') || '').trim().replace(/^\/+/, '');
                            if (h.startsWith('@')) account = h.split('/')[0];
                        }
                        return { decided: true, logged_in: true, account };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            if val.get("decided").and_then(Value::as_bool) == Some(true) {
                let logged_in = val.get("logged_in").and_then(Value::as_bool).unwrap_or(false);
                let account = val
                    .get("account")
                    .and_then(Value::as_str)
                    .map(str::to_string);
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

pub async fn publish_threads_cardnews(
    port: u16,
    post: &SnsCardNewsPost,
    _options: &SnsPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    let files = prepare_sns_image_paths("threads", &post.images)?;
    let threads_caption = truncate_threads_caption(&post.caption);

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
    wait_for_document_ready(&mut cdp, 35).await;
    tokio::time::sleep(Duration::from_millis(1400)).await;

    let logged_in = cdp
        .eval(
            r#"(() => {
                if (location.href.includes('/login') || document.querySelector('input[type="password"]')) {
                    return false;
                }
                return document.cookie.includes('ds_user_id=')
                    || Boolean(document.querySelector('svg[aria-label="만들기"], svg[aria-label="Create"], [aria-label="만들기"], [aria-label="Create"], a[href^="/@"]'));
            })()"#,
            None,
        )
        .await
        .unwrap_or(Value::Bool(false));
    if logged_in.as_bool() != Some(true) {
        return Err(
            "THREADS_LOGIN_REQUIRED|쓰레드 로그인이 필요합니다. '쓰레드 로그인 창 열기'로 전용 Chrome에 로그인한 뒤 다시 시도해 주세요."
                .to_string(),
        );
    }

    // 1. Open Compose Dialog
    on_progress("쓰레드 새 게시물 작성 창 여는 중...");
    let mut opened = false;
    for _ in 0..16 {
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const isVis = el => {
                    if (!el) return false;
                    const r = el.getBoundingClientRect();
                    return r.width > 0 && r.height > 0;
                };
                const svg = document.querySelector('svg[aria-label="만들기"], svg[aria-label="Create"]');
                let target = svg ? (svg.closest('button, [role="button"], a') || svg) : null;
                if (!isVis(target)) {
                    target = Array.from(document.querySelectorAll('button, [role="button"], div, span'))
                        .find(el => isVis(el) && /^(새로운 소식이 있나요\?|What's new\?|스레드 시작하기|Start a thread|게시|Post)$/i.test((el.innerText || '').trim()));
                }
                if (!isVis(target)) return null;
                target.scrollIntoView({ block: 'center' });
                const r = target.getBoundingClientRect();
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            opened = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !opened {
        return Err("쓰레드 작성 버튼을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(1000)).await;

    // 2. Attach all slide images via DOM.setFileInputFiles
    on_progress(&format!(
        "쓰레드 카드뉴스 이미지 {}장 첨부 중...",
        files.len()
    ));
    let mut attached = false;
    for attempt in 0..16 {
        let res = cdp
            .set_file_input_files(
                r#"(() => {
                    const dlg = document.querySelector('[role="dialog"]');
                    if (dlg) {
                        const inp = dlg.querySelector('input[type="file"]');
                        if (inp) return inp;
                    }
                    const all = Array.from(document.querySelectorAll('input[type="file"]'));
                    return all[all.length - 1] || null;
                })()"#,
                &files,
            )
            .await;
        if res.is_ok() {
            attached = true;
            break;
        }
        if attempt == 2 {
            // Try clicking media attach icon to trigger lazy file input mount
            let _ = cdp
                .eval(
                    r#"(() => {
                        const dlg = document.querySelector('[role="dialog"]') || document;
                        const icon = dlg.querySelector('svg[aria-label*="미디어"], svg[aria-label*="media" i], [aria-label*="미디어"], [aria-label*="Attach media" i]');
                        const btn = icon ? (icon.closest('button, [role="button"]') || icon) : null;
                        if (btn) btn.click();
                    })()"#,
                    None,
                )
                .await;
        }
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    if !attached {
        return Err("쓰레드 이미지 첨부 입력창을 찾지 못했습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(2000)).await;

    // 3. Enter caption
    if !threads_caption.is_empty() {
        on_progress("쓰레드 본문 텍스트 입력 중...");
        if let Some((x, y)) = eval_click_point(
            &mut cdp,
            r#"(() => {
                const dlg = document.querySelector('[role="dialog"]') || document;
                const el = dlg.querySelector('[role="textbox"][contenteditable="true"], [contenteditable="true"], textarea');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + Math.min(40, r.width / 2), y: r.top + Math.min(20, r.height / 2) };
            })()"#,
        )
        .await?
        {
            cdp.click_point(x, y).await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            cdp.insert_text(&threads_caption).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    // 4. Click "게시" / "Post" inside compose dialog
    on_progress("쓰레드 게시물 발행 중...");
    let post_pt = eval_click_point(
        &mut cdp,
        r#"(() => {
            const dlg = document.querySelector('[role="dialog"]') || document;
            const btns = Array.from(dlg.querySelectorAll('button, [role="button"]'));
            // Prefer the last enabled "게시"/"Post" button inside the modal footer
            const matches = btns.filter(b => {
                if (b.getAttribute('aria-disabled') === 'true' || b.disabled) return false;
                const t = (b.innerText || '').trim();
                const r = b.getBoundingClientRect();
                return r.width > 0 && r.height > 0 && /^(게시|Post)$/i.test(t);
            });
            const el = matches[matches.length - 1];
            if (!el) return null;
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?
    .ok_or_else(|| "쓰레드 '게시' 버튼을 찾지 못했거나 아직 업로드 준비 중입니다.".to_string())?;
    cdp.click_point(post_pt.0, post_pt.1).await?;

    // 5. Wait for modal close or "보기"/"View" toast link
    on_progress("쓰레드 업로드 완료 확인 중...");
    let mut posted_url: Option<String> = None;
    for _ in 0..35 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let check = cdp
            .eval(
                r#"(() => {
                    const viewLink = Array.from(document.querySelectorAll('a[href*="/post/"]'))
                        .find(a => /보기|View/i.test((a.innerText || '').trim()));
                    if (viewLink && viewLink.href) {
                        return { done: true, url: viewLink.href };
                    }
                    const openDlg = document.querySelector('[role="dialog"] [role="textbox"][contenteditable="true"]');
                    if (!openDlg) {
                        return { done: true, url: null };
                    }
                    return { done: false, url: null };
                })()"#,
                None,
            )
            .await
            .unwrap_or(Value::Null);
        if check.get("done").and_then(Value::as_bool) == Some(true) {
            posted_url = check
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_string);
            break;
        }
    }

    let final_url = posted_url
        .or_else(|| None)
        .or(current_page_url(&mut cdp).await)
        .or_else(|| Some("https://www.threads.com/".to_string()));
    Ok(PublishResult {
        url: final_url,
        message: format!("쓰레드에 카드뉴스({}장)를 업로드했습니다.", files.len()),
        images_uploaded: files.len(),
    })
}

/// Dispatches a Card News upload to one of `instagram`, `facebook`, or `threads`.
pub async fn publish_sns_cardnews(
    platform: &str,
    port: u16,
    post: &SnsCardNewsPost,
    options: &SnsPublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    match normalize_sns_platform(platform) {
        Some("instagram") => publish_instagram_cardnews(port, post, options, on_progress).await,
        Some("facebook") => publish_facebook_cardnews(port, post, options, on_progress).await,
        Some("threads") => publish_threads_cardnews(port, post, options, on_progress).await,
        _ => Err(format!(
            "INVALID_INPUT|지원하지 않는 SNS 업로드 플랫폼입니다: {}",
            platform
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_sns_platform_handles_korean_and_aliases() {
        assert_eq!(normalize_sns_platform("Instagram"), Some("instagram"));
        assert_eq!(normalize_sns_platform("인스타"), Some("instagram"));
        assert_eq!(normalize_sns_platform("페이스북"), Some("facebook"));
        assert_eq!(normalize_sns_platform("FB"), Some("facebook"));
        assert_eq!(normalize_sns_platform("쓰레드"), Some("threads"));
        assert_eq!(normalize_sns_platform("스레드"), Some("threads"));
        assert_eq!(normalize_sns_platform("naver"), None);
    }

    #[test]
    fn normalize_sns_platforms_list_deduplicates_preserving_order() {
        let list = normalize_sns_platforms_list(&[
            "인스타".to_string(),
            "facebook".to_string(),
            "instagram".to_string(),
            "쓰레드".to_string(),
            "invalid".to_string(),
        ]);
        assert_eq!(list, vec!["instagram", "facebook", "threads"]);
    }

    #[test]
    fn truncate_threads_caption_respects_500_char_limit() {
        let short = "짧은 쓰레드 글";
        assert_eq!(truncate_threads_caption(short), short);
        let long = "가".repeat(600);
        let out = truncate_threads_caption(&long);
        assert!(out.chars().count() <= 490);
        assert!(out.ends_with("..."));
    }
}

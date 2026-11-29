use crate::cdp::{self, CdpSession};
use crate::clipboard;
use crate::platforms::naver::title_matches;
use crate::platforms::{
    BlogPlatform, PlatformAuthStatus, PlatformBlog, Post, ProgressFn, PublishMode, PublishOptions,
    PublishResult, Visibility,
};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;
use url::Url;

pub struct TistoryPlatform;

pub const TISTORY_LOGIN_URL: &str = "https://www.tistory.com/auth/login";

pub fn normalize_tistory_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("INVALID_INPUT|티스토리 블로그 주소(예: myblog)를 입력해 주세요.".to_string());
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else if trimmed.contains('.') {
        format!("https://{}", trimmed.trim_start_matches('/'))
    } else {
        let sub = trimmed.trim_matches('/');
        if sub.is_empty() || sub.chars().any(char::is_whitespace) {
            return Err("INVALID_INPUT|올바른 티스토리 블로그 이름을 입력해 주세요.".to_string());
        }
        format!("https://{}.tistory.com", sub)
    };

    let parsed = Url::parse(&candidate)
        .map_err(|e| format!("INVALID_INPUT|올바른 티스토리 URL 형식이 아닙니다.|{}", e))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err("INVALID_INPUT|티스토리 주소는 http 또는 https여야 합니다.".to_string());
    }
    let Some(host) = parsed.host_str() else {
        return Err("INVALID_INPUT|티스토리 블로그 호스트를 확인할 수 없습니다.".to_string());
    };

    match parsed.port() {
        Some(port) => Ok(format!("{}://{}:{}", scheme, host, port)),
        None => Ok(format!("{}://{}", scheme, host)),
    }
}

pub fn visibility_radio_id(v: &Visibility) -> &'static str {
    match v {
        Visibility::Private => "open0",
        _ => "open20",
    }
}

pub fn is_tistory_public_post_url(raw_url: &str, blog_origin: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Ok(origin) = Url::parse(blog_origin.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let Some(origin_host) = origin.host_str() else {
        return false;
    };
    if !host.eq_ignore_ascii_case(origin_host) {
        return false;
    }

    let path = parsed.path().trim_end_matches('/');
    if path.is_empty() || path == "/" {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    for blocked in [
        "/manage",
        "/m/manage",
        "/auth",
        "/category",
        "/tag",
        "/archive",
        "/guestbook",
        "/rss",
        "/notice",
    ] {
        if lower == blocked || lower.starts_with(&format!("{}/", blocked)) {
            return false;
        }
    }

    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() == 1 {
        return segs[0].chars().all(|c| c.is_ascii_digit());
    }
    if segs.len() == 2 && segs[0].eq_ignore_ascii_case("m") {
        return segs[1].chars().all(|c| c.is_ascii_digit());
    }
    if segs.len() >= 2 && segs[0].eq_ignore_ascii_case("entry") {
        return !segs[1].trim().is_empty();
    }
    false
}

pub fn pick_tistory_published_post_url(
    candidates: &[(String, String)],
    expected_title: &str,
    blog_origin: &str,
) -> Option<String> {
    let valid: Vec<(&str, &str)> = candidates
        .iter()
        .filter(|(_, href)| is_tistory_public_post_url(href, blog_origin))
        .map(|(title, href)| (title.as_str(), href.as_str()))
        .collect();

    if let Some((_, href)) = valid
        .iter()
        .find(|(title, _)| title_matches(title, expected_title))
    {
        return Some((*href).to_string());
    }

    valid.first().map(|(_, href)| (*href).to_string())
}

async fn resolve_tistory_published_url(
    cdp: &mut CdpSession,
    base_url: &str,
    expected_title: &str,
) -> Option<String> {
    let script = r#"(async () => {
        const out = [];
        try {
            const res = await fetch('/manage/posts.json?page=1&size=10', { credentials: 'include' });
            if (res.ok) {
                const data = await res.json();
                const items = data?.items || data?.posts || data?.data?.items || [];
                if (Array.isArray(items)) {
                    for (const it of items) {
                        const href = String(it?.permalink || it?.url || (it?.id ? `${location.origin}/${it.id}` : ''));
                        if (href) {
                            out.push({ title: String(it?.title || ''), href });
                        }
                    }
                }
            }
        } catch (_) {}
        for (const a of document.querySelectorAll('a[href]')) {
            if (a.href) {
                out.push({
                    title: (a.innerText || a.textContent || '').trim(),
                    href: a.href
                });
            }
        }
        return out;
    })()"#;

    for _ in 0..16 {
        if let Ok(val) = cdp.eval(script, None).await {
            if let Some(arr) = val.as_array() {
                let candidates: Vec<(String, String)> = arr
                    .iter()
                    .filter_map(|item| {
                        let href = item.get("href")?.as_str()?.trim().to_string();
                        if href.is_empty() {
                            return None;
                        }
                        let title = item
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        Some((title, href))
                    })
                    .collect();
                if let Some(found) =
                    pick_tistory_published_post_url(&candidates, expected_title, base_url)
                {
                    return Some(found);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    None
}

pub fn build_tistory_render_html(body_html: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="UTF-8">
<style>
  body {{
    font-family: -apple-system, BlinkMacSystemFont, "Apple SD Gothic Neo", "Malgun Gothic", sans-serif;
    font-size: 16px;
    line-height: 1.75;
    color: #222;
    max-width: 760px;
    margin: 24px auto;
    padding: 0 16px;
  }}
  h2 {{ font-size: 22px; font-weight: 700; margin: 24px 0 10px; }}
  h3 {{ font-size: 18px; font-weight: 700; margin: 18px 0 8px; }}
  p {{ margin: 0 0 14px; }}
  blockquote {{
    border-left: 4px solid #f97316;
    padding: 8px 14px;
    margin: 14px 0;
    color: #444;
    background: #fff7ed;
  }}
  ul, ol {{ margin: 10px 0 14px 20px; }}
</style>
</head>
<body>
{}
</body>
</html>"#,
        body_html
    )
}

impl BlogPlatform for TistoryPlatform {
    fn id(&self) -> &'static str {
        "tistory"
    }

    fn display_name(&self) -> &'static str {
        "티스토리"
    }

    fn login_url(&self) -> &'static str {
        TISTORY_LOGIN_URL
    }

    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_tistory_login(port))
    }

    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        Box::pin(publish_tistory(port, post, options, on_progress))
    }
}

fn is_login_url(url: &str) -> bool {
    url.contains("accounts.kakao.com")
        || url.contains("kauth.kakao.com")
        || url.contains("/auth/")
}

fn normalize_tistory_blogs(raw: Vec<(String, String)>) -> Vec<PlatformBlog> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for (raw_name, raw_url) in raw {
        let Ok(parsed) = Url::parse(raw_url.trim()) else {
            continue;
        };
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            continue;
        }
        let Some(host) = parsed.host_str() else {
            continue;
        };
        let host_lower = host.to_ascii_lowercase();
        if host_lower.is_empty() || EXCLUDED_TISTORY_HOSTS.contains(&host_lower.as_str()) {
            continue;
        }
        let Ok(base) = normalize_tistory_base_url(&raw_url) else {
            continue;
        };
        if seen.contains(&base) {
            continue;
        }
        seen.push(base.clone());
        let trimmed_name = raw_name.trim();
        let name = if trimmed_name.is_empty() {
            host_lower
                .strip_suffix(".tistory.com")
                .unwrap_or(&host_lower)
                .to_string()
        } else {
            trimmed_name.to_string()
        };
        out.push(PlatformBlog { name, url: base });
    }
    out
}

async fn read_tistory_account_and_blogs(cdp: &mut CdpSession) -> PlatformAuthStatus {
    let val = cdp
        .eval(
            r#"(() => {
                // shortcut: relies on Tistory home header profile (.txt_id_type2) and manage links (a[href*="/manage"], a.txt_id); update if Tistory renames header classes.
                const accountEl = document.querySelector('a[href*="/member"].txt_id_type2, a[href="https://www.tistory.com/member"], .txt_id_type2');
                const account = accountEl ? (accountEl.innerText || '').trim() : '';
                const byOrigin = new Map();
                for (const a of document.querySelectorAll('a[href*="/manage"]')) {
                    try {
                        const u = new URL(a.href);
                        if (u.pathname !== '/manage' && !u.pathname.startsWith('/manage/')) continue;
                        if (!byOrigin.has(u.origin)) {
                            const titleLink = document.querySelector(`a.txt_id[href="${u.origin}/"], a.txt_id[href="${u.origin}"]`);
                            const name = titleLink ? (titleLink.innerText || '').trim() : '';
                            byOrigin.set(u.origin, { name, url: u.origin });
                        }
                    } catch {}
                }
                return { account, blogs: Array.from(byOrigin.values()) };
            })()"#,
            None,
        )
        .await
        .unwrap_or(Value::Null);

    let account = val
        .get("account")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let raw_blogs: Vec<(String, String)> = val
        .get("blogs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let url = item.get("url").and_then(Value::as_str)?.to_string();
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Some((name, url))
                })
                .collect()
        })
        .unwrap_or_default();

    PlatformAuthStatus {
        logged_in: true,
        account,
        blogs: normalize_tistory_blogs(raw_blogs),
    }
}

pub async fn check_tistory_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, TISTORY_LOGIN_URL).await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws_url = tab
            .web_socket_debugger_url
            .ok_or_else(|| "탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws_url).await?;
        let _ = cdp.send("Page.enable", serde_json::json!({})).await;

        let mut quick_login_attempted = false;
        let mut member_only_ticks = 0usize;
        for _ in 0..32 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let url = cdp::get_tab_url(port, &tab_id).await.unwrap_or_default();
            if url.contains("accounts.kakao.com") || url.contains("kauth.kakao.com") {
                if !quick_login_attempted {
                    quick_login_attempted = true;
                    if try_kakao_quick_login(port, &tab_id, &mut cdp)
                        .await
                        .unwrap_or(false)
                    {
                        let _ = cdp.navigate("https://www.tistory.com/").await;
                        continue;
                    }
                }
                return Ok(PlatformAuthStatus::logged_out());
            }
            if url.contains("tistory.com") && !url.contains("/auth/login") {
                if let Ok(v) = cdp
                    .eval(
                        r#"(() => ({
                            hasManage: Boolean(document.querySelector('a[href*="/manage"]')),
                            hasMember: Boolean(document.querySelector('a[href*="/member/blog"]'))
                        }))()"#,
                        None,
                    )
                    .await
                {
                    let has_manage = v.get("hasManage").and_then(Value::as_bool) == Some(true);
                    let has_member = v.get("hasMember").and_then(Value::as_bool) == Some(true);
                    if has_manage {
                        return Ok(read_tistory_account_and_blogs(&mut cdp).await);
                    }
                    if has_member {
                        member_only_ticks += 1;
                        if member_only_ticks >= 3 {
                            return Ok(read_tistory_account_and_blogs(&mut cdp).await);
                        }
                    }
                }
            }
            if url.contains("/auth/login") {
                if let Ok(v) = cdp
                    .eval(
                        "Boolean(document.querySelector('a[href*=\"kauth.kakao.com\"], .btn_login, .link_kakao_id'))",
                        None,
                    )
                    .await
                {
                    if v.as_bool() == Some(true) {
                        if !quick_login_attempted {
                            quick_login_attempted = true;
                            if try_kakao_quick_login(port, &tab_id, &mut cdp)
                                .await
                                .unwrap_or(false)
                            {
                                let _ = cdp.navigate("https://www.tistory.com/").await;
                                continue;
                            }
                        }
                        return Ok(PlatformAuthStatus::logged_out());
                    }
                }
            }
        }

        Ok(PlatformAuthStatus::logged_out())
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    result
}

/// Attempts Tistory's "카카오계정으로 로그인" -> Kakao saved-account one-tap login.
/// Returns `Ok(true)` if redirected back to a non-login Tistory URL, `Ok(false)` when manual auth is required.
async fn try_kakao_quick_login(
    port: u16,
    tab_id: &str,
    cdp: &mut CdpSession,
) -> Result<bool, String> {
    let mut seen_login_url = false;
    let mut clicked_tistory_btn = false;
    let mut clicked_kakao_account = false;

    for _ in 0..48 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let url = cdp::get_tab_url(port, tab_id).await.unwrap_or_default();
        if is_login_url(&url) {
            seen_login_url = true;
        }
        if url.contains("tistory.com") && !is_login_url(&url) {
            if seen_login_url {
                return Ok(true);
            }
            if let Ok(v) = cdp
                .eval(
                    "Boolean(document.querySelector('a[href*=\"/manage\"], a[href*=\"/member/blog\"]'))",
                    None,
                )
                .await
            {
                if v.as_bool() == Some(true) {
                    return Ok(true);
                }
            }
            continue;
        }

        if url.contains("/auth/login") && !clicked_tistory_btn {
            let pt = cdp
                .eval(
                    r#"(() => {
                        const isVisible = el => {
                            if (!el) return false;
                            const r = el.getBoundingClientRect();
                            const s = getComputedStyle(el);
                            return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
                        };
                        const el = Array.from(document.querySelectorAll('a, button'))
                            .find(e => isVisible(e) && (e.innerText || '').trim().includes('카카오계정으로 로그인'))
                            || document.querySelector('a[href*="kauth.kakao.com"], .link_kakao_id, .btn_login');
                        if (!isVisible(el)) return null;
                        el.scrollIntoView({ block: 'center' });
                        const r = el.getBoundingClientRect();
                        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);
            if let (Some(x), Some(y)) = (
                pt.get("x").and_then(Value::as_f64),
                pt.get("y").and_then(Value::as_f64),
            ) {
                cdp.click_point(x, y).await?;
                clicked_tistory_btn = true;
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            continue;
        }

        if url.contains("accounts.kakao.com") || url.contains("kauth.kakao.com") {
            let res = cdp
                .eval(
                    r#"(() => {
                        const isVisible = el => {
                            if (!el) return false;
                            const r = el.getBoundingClientRect();
                            const s = getComputedStyle(el);
                            return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none';
                        };
                        const pw = document.querySelector('input[type="password"]');
                        if (pw && isVisible(pw)) return { status: 'password_required' };

                        // shortcut: relies on Kakao's account chooser rendering saved accounts under a.wrap_profile .tit_profile (separate from .btn_delete); update if Kakao changes class names or moves into Shadow DOM.
                        const excluded = el =>
                            !isVisible(el)
                            || Boolean(el.closest('.btn_delete, [class*="del"], [class*="close"], [class*="remove"], [aria-label*="삭제"]'))
                            || (el.textContent || '').includes('새로운 계정');

                        const preferred = Array.from(document.querySelectorAll('a.wrap_profile .tit_profile'))
                            .find(el => !excluded(el) && (el.textContent || '').trim().length > 0);
                        const emailRe = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
                        const emailEl = preferred || Array.from(document.querySelectorAll('a, button, li, div, span, p, strong'))
                            .filter(el => !excluded(el) && emailRe.test((el.textContent || '').trim()))
                            .sort((a, b) => a.getBoundingClientRect().width - b.getBoundingClientRect().width)[0];
                        if (!emailEl) return { status: 'waiting' };
                        emailEl.scrollIntoView({ block: 'center' });
                        const r = emailEl.getBoundingClientRect();
                        return { status: 'click', x: r.left + r.width / 2, y: r.top + r.height / 2 };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);

            match res.get("status").and_then(Value::as_str) {
                Some("password_required") => return Ok(false),
                Some("click") if !clicked_kakao_account => {
                    if let (Some(x), Some(y)) = (
                        res.get("x").and_then(Value::as_f64),
                        res.get("y").and_then(Value::as_f64),
                    ) {
                        cdp.click_point(x, y).await?;
                        clicked_kakao_account = true;
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                }
                _ => {}
            }
        }
    }

    let final_url = cdp::get_tab_url(port, tab_id).await.unwrap_or_default();
    Ok(seen_login_url && final_url.contains("tistory.com") && !is_login_url(&final_url))
}

const EXCLUDED_TISTORY_HOSTS: &[&str] = &[
    "tistory.com",
    "www.tistory.com",
    "notice.tistory.com",
    "cs.tistory.com",
    "story.tistory.com",
];

fn pick_tistory_manage_blog_url(hrefs: &[String]) -> Option<String> {
    let mut fallback: Option<String> = None;
    for href in hrefs {
        let Ok(parsed) = Url::parse(href.trim()) else {
            continue;
        };
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            continue;
        }
        let Some(host) = parsed.host_str() else {
            continue;
        };
        let host_lower = host.to_ascii_lowercase();
        if host_lower.is_empty() || EXCLUDED_TISTORY_HOSTS.contains(&host_lower.as_str()) {
            continue;
        }
        let path = parsed.path();
        if path != "/manage" && !path.starts_with("/manage/") {
            continue;
        }
        let Ok(base) = normalize_tistory_base_url(href) else {
            continue;
        };
        if path.starts_with("/manage/post") || path.starts_with("/manage/newpost") {
            return Some(base);
        }
        if fallback.is_none() {
            fallback = Some(base);
        }
    }
    fallback
}

enum DetectBlogState {
    Found(String),
    NeedLogin,
    LoginRedirect,
    NotFound,
}

async fn poll_detect_tistory_blog(
    port: u16,
    tab_id: &str,
    cdp: &mut CdpSession,
    max_polls: usize,
) -> DetectBlogState {
    let mut login_ticks = 0usize;
    for _ in 0..max_polls {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let url = cdp::get_tab_url(port, tab_id).await.unwrap_or_default();
        if is_login_url(&url) {
            return DetectBlogState::LoginRedirect;
        }

        let val = cdp
            .eval(
                r#"(() => ({
                    ready: document.readyState === 'complete',
                    hasLogin: Boolean(
                        document.querySelector('a[href*="/auth/login"], button.btn_log_info')
                        || Array.from(document.querySelectorAll('header a, header button, .btn_tistory'))
                            .some(e => {
                                const t = (e.innerText || '').trim();
                                return t === '시작하기' || t === '로그인';
                            })
                    ),
                    manageLinks: Array.from(document.querySelectorAll('a[href*="/manage"]')).map(a => a.href)
                }))()"#,
                None,
            )
            .await
            .unwrap_or(Value::Null);

        let manage_links: Vec<String> = val
            .get("manageLinks")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        if let Some(base_url) = pick_tistory_manage_blog_url(&manage_links) {
            return DetectBlogState::Found(base_url);
        }

        let ready = val.get("ready").and_then(Value::as_bool) == Some(true);
        let has_login = val.get("hasLogin").and_then(Value::as_bool) == Some(true);
        if ready && has_login {
            login_ticks += 1;
            // Allow Next.js hydration to settle before concluding the user is logged out.
            if login_ticks >= 3 {
                return DetectBlogState::NeedLogin;
            }
        } else {
            login_ticks = 0;
        }
    }
    DetectBlogState::NotFound
}

async fn detect_tistory_blog_url(port: u16) -> Result<String, String> {
    let tab = cdp::new_tab(port, "https://www.tistory.com/").await?;
    let tab_id = tab.id.clone();

    let ws_url = tab
        .web_socket_debugger_url
        .clone()
        .ok_or_else(|| "티스토리 홈 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws_url).await?;
    let _ = cdp.send("Page.enable", serde_json::json!({})).await;

    let mut state = poll_detect_tistory_blog(port, &tab_id, &mut cdp, 28).await;

    if matches!(state, DetectBlogState::LoginRedirect | DetectBlogState::NeedLogin) {
        if matches!(state, DetectBlogState::NeedLogin) {
            let _ = cdp.navigate(TISTORY_LOGIN_URL).await;
        }
        if try_kakao_quick_login(port, &tab_id, &mut cdp)
            .await
            .unwrap_or(false)
        {
            let _ = cdp.navigate("https://www.tistory.com/").await;
            state = poll_detect_tistory_blog(port, &tab_id, &mut cdp, 28).await;
        }
        if !matches!(state, DetectBlogState::Found(_)) {
            let _ = cdp::activate_tab(port, &tab_id).await;
            let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
            return Err("PLATFORM_LOGIN_REQUIRED|티스토리(카카오) 로그인이 필요합니다. 열린 전용 Chrome 창에서 '로그인 상태 유지'를 체크해 로그인한 뒤 다시 시도해 주세요.".to_string());
        }
    }

    let _ = cdp::close_tab(port, &tab_id).await;

    match state {
        DetectBlogState::Found(url) => Ok(url),
        _ => Err("INVALID_INPUT|티스토리 블로그 주소를 자동 감지하지 못했습니다. 1번 카드의 '티스토리 블로그 주소'에 직접 입력해 주세요.".to_string()),
    }
}

struct TinyMceContext {
    ctx_id: Option<i64>,
    offset_x: f64,
    offset_y: f64,
}

async fn publish_tistory(
    port: u16,
    post: &Post,
    options: &PublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    if post.title.trim().is_empty() {
        return Err("INVALID_INPUT|제목이 비어 있습니다.".to_string());
    }
    if post.html.trim().is_empty() {
        return Err("INVALID_INPUT|본문이 비어 있습니다.".to_string());
    }

    let base_url = match options
        .blog_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => normalize_tistory_base_url(raw)?,
        None => {
            on_progress("티스토리 블로그 주소 자동 감지 중...");
            detect_tistory_blog_url(port).await?
        }
    };

    let newpost_url = format!(
        "{}/manage/newpost/?type=post&returnURL=%2Fmanage%2Fposts%2F",
        base_url
    );
    on_progress("티스토리 글쓰기 페이지 여는 중...");

    let editor_tab = cdp::new_tab(port, "about:blank").await?;
    cdp::activate_tab(port, &editor_tab.id).await?;
    cdp::ensure_window_min_size(port, &editor_tab.id, 1440, 960).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let ws_url = editor_tab
        .web_socket_debugger_url
        .clone()
        .ok_or_else(|| "에디터 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws_url).await?;
    let _ = cdp.send("Page.enable", serde_json::json!({})).await;
    let _ = cdp.send("Runtime.enable", serde_json::json!({})).await;

    // Auto-dismiss Tistory's native "저장된 글이 있습니다" confirm dialog so CDP never blocks.
    let _ = cdp
        .send(
            "Page.addScriptToEvaluateOnNewDocument",
            serde_json::json!({ "source": "window.confirm = () => false;" }),
        )
        .await;

    cdp.navigate(&newpost_url).await?;

    on_progress("티스토리 에디터 로딩 대기 중...");
    let mut ready = false;
    let mut quick_login_attempted = false;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let url = cdp::get_tab_url(port, &editor_tab.id)
            .await
            .unwrap_or_default();
        if is_login_url(&url) {
            if !quick_login_attempted {
                quick_login_attempted = true;
                on_progress("카카오 간편로그인 진행 중...");
                if try_kakao_quick_login(port, &editor_tab.id, &mut cdp)
                    .await
                    .unwrap_or(false)
                {
                    let after_url = cdp::get_tab_url(port, &editor_tab.id)
                        .await
                        .unwrap_or_default();
                    if !after_url.contains("/manage/newpost") {
                        let _ = cdp.navigate(&newpost_url).await;
                    }
                    on_progress("티스토리 에디터 로딩 대기 중...");
                    continue;
                }
            }
            let _ = cdp::activate_tab(port, &editor_tab.id).await;
            let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
            return Err("PLATFORM_LOGIN_REQUIRED|티스토리(카카오) 로그인이 필요합니다. 열린 전용 Chrome 창에서 '로그인 상태 유지'를 체크해 로그인한 뒤 다시 시도해 주세요.".to_string());
        }
        if let Ok(v) = cdp
            .eval(
                "Boolean(document.querySelector('#post-title-inp, #editor-title') && document.querySelector('iframe#editor-tistory_ifr, .mce-edit-area iframe'))",
                None,
            )
            .await
        {
            if v.as_bool() == Some(true) {
                ready = true;
                break;
            }
        }
    }
    if !ready {
        return Err("티스토리 에디터 로딩 시간이 초과되었습니다. 블로그 주소가 올바른지 확인해 주세요.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(800)).await;

    if let Some(category) = options
        .category
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        on_progress(&format!("카테고리 '{}' 선택 중...", category));
        select_tistory_category(&mut cdp, category).await?;
    }

    for img_path in &post.images {
        if !Path::new(img_path).is_file() {
            return Err(format!("첨부 이미지 파일을 찾을 수 없습니다: {}", img_path));
        }
    }

    // Enter title before body chunks so title focus never steals cursor from subsequent pastes.
    on_progress("제목 입력 중...");
    input_tistory_title(&mut cdp, post.title.trim()).await?;
    tokio::time::sleep(Duration::from_millis(250)).await;

    let tinymce = resolve_tinymce_context(&mut cdp).await?;
    let segments = super::split_html_with_images(&post.html, post.images.len());
    let mut images_uploaded = 0usize;
    let mut wrote_any = false;

    for segment in segments {
        match segment {
            super::BodySegment::Html(chunk) => {
                on_progress("서식 HTML 본문 TinyMCE 에디터에 붙여넣기 중...");
                super::copy_rendered_html_doc(port, &build_tistory_render_html(&chunk)).await?;

                cdp::activate_tab(port, &editor_tab.id).await?;
                let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
                tokio::time::sleep(Duration::from_millis(220)).await;

                let before_len = cdp
                    .eval(
                        "((document.body && document.body.innerHTML) || '').length",
                        tinymce.ctx_id,
                    )
                    .await
                    .ok()
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                focus_tistory_body_end(&mut cdp, &tinymce, wrote_any).await?;
                cdp.paste().await?;
                tokio::time::sleep(Duration::from_millis(700)).await;

                let after_len = cdp
                    .eval(
                        "((document.body && document.body.innerHTML) || '').length",
                        tinymce.ctx_id,
                    )
                    .await
                    .ok()
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                if after_len <= before_len {
                    let html_lit = serde_json::to_string(&chunk).unwrap_or_default();
                    let insert_script = format!(
                        "(() => {{ const ed = window.tinymce && window.tinymce.activeEditor; if (!ed) return false; const b = ed.getBody(); if (b) {{ ed.selection.select(b, true); ed.selection.collapse(false); }} ed.insertContent({html}); return true; }})()",
                        html = html_lit
                    );
                    let _ = cdp.eval(&insert_script, None).await;
                    tokio::time::sleep(Duration::from_millis(350)).await;
                }
                wrote_any = true;
            }
            super::BodySegment::Image(idx) => {
                let path_obj = Path::new(&post.images[idx]);
                on_progress(&format!(
                    "이미지 {}/{} 클립보드 복사 및 업로드 중...",
                    images_uploaded + 1,
                    post.images.len()
                ));

                let before_count = count_tistory_uploaded_images(&mut cdp, tinymce.ctx_id).await;
                focus_tistory_body_end(&mut cdp, &tinymce, wrote_any).await?;
                clipboard::copy_image_file(path_obj)?;
                tokio::time::sleep(Duration::from_millis(180)).await;
                cdp.paste().await?;

                // Fallback: a slow/failed upload skips this image instead of aborting the whole post.
                match wait_for_tistory_image_upload(&mut cdp, tinymce.ctx_id, before_count).await {
                    Ok(()) => images_uploaded += 1,
                    Err(e) => on_progress(&format!("이미지 업로드 지연, 건너뜁니다: {}", e)),
                }
                wrote_any = true;
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
    }

    if !post.tags.is_empty() {
        on_progress(&format!("태그 {}개 입력 중...", post.tags.len()));
        // shortcut: relies on Tistory editor #tagText selector.
        let tag_pt = eval_ctx_point(
            &mut cdp,
            None,
            0.0,
            0.0,
            r#"(() => {
                const el = document.querySelector('#tagText, input[placeholder*="태그"]');
                if (!el) return null;
                el.scrollIntoView({ block: 'center' });
                const r = el.getBoundingClientRect();
                return { x: r.left + 20, y: r.top + r.height / 2 };
            })()"#,
        )
        .await?;
        if let Some((tx, ty)) = tag_pt {
            cdp.click_point(tx, ty).await?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            for tag in &post.tags {
                cdp.insert_text(tag).await?;
                tokio::time::sleep(Duration::from_millis(60)).await;
                cdp.press_enter().await?;
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
        }
    }

    match options.mode {
        PublishMode::Draft => {
            on_progress("티스토리 임시저장 버튼 클릭 중...");
            // shortcut: relies on Tistory editor .btn-draft .action / "임시저장" link.
            let draft_pt = eval_ctx_point(
                &mut cdp,
                None,
                0.0,
                0.0,
                r#"(() => {
                    const byClass = document.querySelector('.btn-draft .action, #save-draft-btn');
                    const el = byClass || Array.from(document.querySelectorAll('button, a'))
                        .find(b => (b.innerText || '').trim() === '임시저장');
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "티스토리 '임시저장' 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(draft_pt.0, draft_pt.1).await?;
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let url = cdp::get_tab_url(port, &editor_tab.id).await;
            Ok(PublishResult {
                url,
                message: "티스토리에 임시저장되었습니다.".to_string(),
                images_uploaded,
            })
        }
        PublishMode::Publish => {
            on_progress("티스토리 발행 설정 창 여는 중...");
            // shortcut: relies on Tistory #publish-layer-btn / "완료" button.
            let open_pt = eval_ctx_point(
                &mut cdp,
                None,
                0.0,
                0.0,
                r#"(() => {
                    const el = document.querySelector('#publish-layer-btn')
                        || Array.from(document.querySelectorAll('button'))
                            .find(b => (b.innerText || '').trim() === '완료');
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "티스토리 '완료'(#publish-layer-btn) 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(open_pt.0, open_pt.1).await?;

            let mut layer_open = false;
            for step in 0..24 {
                tokio::time::sleep(Duration::from_millis(200)).await;
                if step == 6 {
                    let _ = cdp
                        .eval(
                            r#"(() => {
                                if (document.querySelector('#publish-btn')) return false;
                                const el = document.querySelector('#publish-layer-btn');
                                if (el) { el.click(); return true; }
                                return false;
                            })()"#,
                            None,
                        )
                        .await;
                }
                if let Ok(v) = cdp.eval("Boolean(document.querySelector('#publish-btn'))", None).await {
                    if v.as_bool() == Some(true) {
                        layer_open = true;
                        break;
                    }
                }
            }
            if !layer_open {
                return Err("티스토리 발행 설정 레이어가 열리지 않았습니다.".to_string());
            }

            let radio_id = visibility_radio_id(&options.visibility);
            on_progress(&format!(
                "공개 설정({}) 적용 중...",
                if radio_id == "open0" { "비공개" } else { "공개" }
            ));
            let vis_script = format!(
                r#"(() => {{
                    const el = document.querySelector('label[for="{id}"], #{id}');
                    if (!el) return null;
                    el.scrollIntoView({{ block: 'center' }});
                    const r = el.getBoundingClientRect();
                    return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
                }})()"#,
                id = radio_id
            );
            if let Some(vis_pt) = eval_ctx_point(&mut cdp, None, 0.0, 0.0, &vis_script).await? {
                cdp.click_point(vis_pt.0, vis_pt.1).await?;
                tokio::time::sleep(Duration::from_millis(180)).await;
            }

            on_progress("티스토리 최종 발행 버튼 클릭 중...");
            let confirm_pt = eval_ctx_point(
                &mut cdp,
                None,
                0.0,
                0.0,
                r#"(() => {
                    const el = document.querySelector('#publish-btn')
                        || Array.from(document.querySelectorAll('button'))
                            .find(b => (b.innerText || '').trim().includes('발행'));
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "티스토리 최종 '발행'(#publish-btn) 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(confirm_pt.0, confirm_pt.1).await?;

            let mut published_url = None;
            let mut redirected_from_editor = false;
            for step in 0..40 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if step == 4 {
                    let _ = cdp
                        .eval(
                            "(() => { const el = document.querySelector('#publish-btn'); if (el) el.click(); })()",
                            None,
                        )
                        .await;
                }
                if let Some(u) = cdp::get_tab_url(port, &editor_tab.id).await {
                    if !u.is_empty() && !u.contains("/manage/newpost") {
                        redirected_from_editor = true;
                        if is_tistory_public_post_url(&u, &base_url) {
                            published_url = Some(u);
                        }
                        break;
                    }
                }
            }

            if published_url.is_none() && redirected_from_editor {
                published_url = resolve_tistory_published_url(&mut cdp, &base_url, &post.title).await;
            }
            if published_url.is_none() {
                published_url = Some(base_url.clone());
            }

            Ok(PublishResult {
                url: published_url,
                message: "티스토리 글 발행이 완료되었습니다.".to_string(),
                images_uploaded,
            })
        }
    }
}

async fn resolve_tinymce_context(cdp: &mut CdpSession) -> Result<TinyMceContext, String> {
    let tree = cdp.get_frame_tree().await?;
    let root = tree
        .get("frameTree")
        .ok_or_else(|| "프레임 트리를 읽지 못했습니다.".to_string())?;

    if let Some(frame_id) = find_tinymce_frame_id(root) {
        let root_id = root
            .pointer("/frame/id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if frame_id != root_id {
            let offset = cdp
                .eval(
                    r#"(() => {
                        const f = document.querySelector('iframe#editor-tistory_ifr, .mce-edit-area iframe');
                        if (!f) return { x: 0, y: 0 };
                        const r = f.getBoundingClientRect();
                        return { x: r.left, y: r.top };
                    })()"#,
                    None,
                )
                .await
                .unwrap_or(Value::Null);
            let ox = offset.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let oy = offset.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let ctx_id = cdp.create_isolated_world(&frame_id).await?;
            return Ok(TinyMceContext {
                ctx_id: Some(ctx_id),
                offset_x: ox,
                offset_y: oy,
            });
        }
    }

    Ok(TinyMceContext {
        ctx_id: None,
        offset_x: 0.0,
        offset_y: 0.0,
    })
}

fn find_tinymce_frame_id(node: &Value) -> Option<String> {
    let id_str = node
        .pointer("/frame/id")
        .and_then(Value::as_str)
        .unwrap_or("");
    let name = node
        .pointer("/frame/name")
        .and_then(Value::as_str)
        .unwrap_or("");
    if name.contains("editor-tistory") || name.ends_with("_ifr") {
        return Some(id_str.to_string());
    }
    if let Some(children) = node.get("childFrames").and_then(Value::as_array) {
        for child in children {
            if let Some(found) = find_tinymce_frame_id(child) {
                return Some(found);
            }
        }
    }
    None
}

async fn eval_ctx_point(
    cdp: &mut CdpSession,
    ctx_id: Option<i64>,
    ox: f64,
    oy: f64,
    expr: &str,
) -> Result<Option<(f64, f64)>, String> {
    let val = cdp.eval(expr, ctx_id).await?;
    if val.is_null() {
        return Ok(None);
    }
    let Some(x) = val.get("x").and_then(Value::as_f64) else {
        return Ok(None);
    };
    let Some(y) = val.get("y").and_then(Value::as_f64) else {
        return Ok(None);
    };
    Ok(Some((x + ox, y + oy)))
}

async fn input_tistory_title(cdp: &mut CdpSession, title: &str) -> Result<(), String> {
    let find_pt = r#"(() => {
        const el = document.querySelector('#post-title-inp, #editor-title, textarea[placeholder*="제목"]');
        if (!el) return null;
        el.scrollIntoView({ block: 'center', inline: 'center' });
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0) return null;
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()"#;

    let read_val = r#"(() => {
        const el = document.querySelector('#post-title-inp, #editor-title, textarea[placeholder*="제목"]');
        return el ? (el.value || el.innerText || '').trim() : '';
    })()"#;

    let mut last_read = String::new();
    for attempt in 0..2 {
        let pt = eval_ctx_point(cdp, None, 0.0, 0.0, find_pt)
            .await?
            .ok_or_else(|| "티스토리 제목 입력칸을 찾지 못했습니다.".to_string())?;
        cdp.click_point(pt.0, pt.1).await?;
        tokio::time::sleep(Duration::from_millis(150)).await;
        cdp.select_all().await?;
        tokio::time::sleep(Duration::from_millis(80)).await;

        if attempt == 0 {
            clipboard::copy_text(title)?;
            tokio::time::sleep(Duration::from_millis(120)).await;
            cdp.paste().await?;
        } else {
            cdp.insert_text(title).await?;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;

        last_read = cdp
            .eval(read_val, None)
            .await
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        if title_matches(&last_read, title) {
            return Ok(());
        }
    }

    Err(format!(
        "티스토리 제목 입력에 실패했습니다 (현재 제목칸: '{}').",
        last_read
    ))
}

async fn select_tistory_category(cdp: &mut CdpSession, category: &str) -> Result<(), String> {
    let open_pt = eval_ctx_point(
        cdp,
        None,
        0.0,
        0.0,
        r#"(() => {
            const el = document.querySelector('#category-btn');
            if (!el) return null;
            el.scrollIntoView({ block: 'center' });
            const r = el.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
        })()"#,
    )
    .await?;

    let Some((ox, oy)) = open_pt else {
        return Ok(());
    };
    cdp.click_point(ox, oy).await?;
    tokio::time::sleep(Duration::from_millis(250)).await;

    let cat_lit = serde_json::to_string(category).unwrap_or_default();
    let item_script = format!(
        r#"(() => {{
            const root = document.querySelector('#category-list, .mce-menu') || document.body;
            const items = Array.from(root.querySelectorAll('[role="menuitem"], .mce-menu-item, li, span, button'));
            const el = items.find(e => (e.innerText || '').trim() === {cat});
            if (!el) return null;
            el.scrollIntoView({{ block: 'center' }});
            const r = el.getBoundingClientRect();
            return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
        }})()"#,
        cat = cat_lit
    );
    if let Some((cx, cy)) = eval_ctx_point(cdp, None, 0.0, 0.0, &item_script).await? {
        cdp.click_point(cx, cy).await?;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
}

async fn count_tistory_uploaded_images(cdp: &mut CdpSession, ctx_id: Option<i64>) -> usize {
    cdp.eval(
        r#"document.querySelectorAll('img[src*="kakaocdn.net"], img[src*="daumcdn.net"], figure.imageblock img').length"#,
        ctx_id,
    )
    .await
    .ok()
    .and_then(|v| v.as_u64())
    .unwrap_or(0) as usize
}

async fn focus_tistory_body_end(
    cdp: &mut CdpSession,
    tinymce: &TinyMceContext,
    ensure_blank_line: bool,
) -> Result<(), String> {
    let script = format!(
        r#"(() => {{
            const root = document.querySelector('#tinymce') || document.body;
            if (!root) return null;
            if ({ensure}) {{
                const last = root.lastElementChild;
                const isBlankPara = last && last.tagName === 'P'
                    && !(last.textContent || '').replace(/\u200B/g, '').trim()
                    && !last.querySelector('img, figure, hr');
                if (!isBlankPara) {{
                    const p = document.createElement('p');
                    p.innerHTML = '<br>';
                    root.appendChild(p);
                }}
            }}
            const target = root.lastElementChild || root;
            target.scrollIntoView({{ block: 'center' }});
            const range = document.createRange();
            range.selectNodeContents(target);
            range.collapse(false);
            const sel = window.getSelection();
            sel.removeAllRanges();
            sel.addRange(range);
            const r = target.getBoundingClientRect();
            if ((target.textContent || '').replace(/\u200B/g, '').trim()) {{
                // Click right after the last character, never mid-paragraph.
                const walker = document.createTreeWalker(target, NodeFilter.SHOW_TEXT);
                let lastText = null, n;
                while ((n = walker.nextNode())) {{
                    if ((n.nodeValue || '').replace(/\u200B/g, '').trim()) lastText = n;
                }}
                if (lastText) {{
                    const rg = document.createRange();
                    rg.setStart(lastText, lastText.length);
                    rg.collapse(true);
                    const rects = rg.getClientRects();
                    const cr = rects.length ? rects[rects.length - 1] : rg.getBoundingClientRect();
                    if (cr && cr.height > 0) {{
                        return {{ x: Math.min(r.right - 2, cr.right + 4), y: cr.top + cr.height / 2 }};
                    }}
                }}
                return {{ x: Math.max(r.left + 4, r.right - 4), y: Math.max(r.top + 4, r.bottom - 4) }};
            }}
            return {{
                x: r.left + Math.min(24, Math.max(8, r.width / 2)),
                y: r.top + Math.max(10, Math.min(24, r.height / 2)),
            }};
        }})()"#,
        ensure = if ensure_blank_line { "true" } else { "false" }
    );
    let pt = eval_ctx_point(cdp, tinymce.ctx_id, tinymce.offset_x, tinymce.offset_y, &script)
        .await?
        .ok_or_else(|| "티스토리 본문 에디터를 찾지 못했습니다.".to_string())?;
    cdp.click_point(pt.0, pt.1).await?;
    tokio::time::sleep(Duration::from_millis(100)).await;
    cdp.move_to_document_end().await?;
    tokio::time::sleep(Duration::from_millis(80)).await;
    Ok(())
}

async fn wait_for_tistory_image_upload(
    cdp: &mut CdpSession,
    ctx_id: Option<i64>,
    before_count: usize,
) -> Result<(), String> {
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let status = cdp
            .eval(
                r#"(() => {
                    const blobs = document.querySelectorAll('img[src^="blob:"], img[src^="data:"]').length;
                    const uploaded = document.querySelectorAll('img[src*="kakaocdn.net"], img[src*="daumcdn.net"], figure.imageblock img').length;
                    return { blobs, uploaded };
                })()"#,
                ctx_id,
            )
            .await
            .unwrap_or(Value::Null);
        let blobs = status.get("blobs").and_then(Value::as_u64).unwrap_or(0);
        let uploaded = status.get("uploaded").and_then(Value::as_u64).unwrap_or(0) as usize;
        if blobs == 0 && uploaded > before_count {
            return Ok(());
        }
    }
    Err("티스토리 이미지 업로드 완료 대기 시간이 초과되었습니다.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_tistory_url_accepts_subdomain_host_and_full_url() {
        assert_eq!(
            normalize_tistory_base_url("myblog").unwrap(),
            "https://myblog.tistory.com"
        );
        assert_eq!(
            normalize_tistory_base_url("myblog.tistory.com").unwrap(),
            "https://myblog.tistory.com"
        );
        assert_eq!(
            normalize_tistory_base_url("https://myblog.tistory.com/manage/newpost").unwrap(),
            "https://myblog.tistory.com"
        );
        assert_eq!(
            normalize_tistory_base_url("https://custom.example.com/").unwrap(),
            "https://custom.example.com"
        );
        assert!(normalize_tistory_base_url("   ").is_err());
    }

    #[test]
    fn tistory_visibility_maps_public_and_private() {
        assert_eq!(visibility_radio_id(&Visibility::Public), "open20");
        assert_eq!(visibility_radio_id(&Visibility::Buddy), "open20");
        assert_eq!(visibility_radio_id(&Visibility::Private), "open0");
    }

    #[test]
    fn tistory_render_html_has_utf8_and_body() {
        let doc = build_tistory_render_html("<h2>제목</h2><p>내용</p>");
        assert!(doc.contains("charset=\"UTF-8\""));
        assert!(doc.contains("<h2>제목</h2><p>내용</p>"));
    }

    #[test]
    fn pick_tistory_manage_blog_url_ignores_notice_and_other_blogs() {
        let excluded_only = vec![
            "https://notice.tistory.com/2709".to_string(),
            "https://ribi.tistory.com/".to_string(),
            "https://www.tistory.com/manage".to_string(),
        ];
        assert_eq!(pick_tistory_manage_blog_url(&excluded_only), None);

        let mixed = vec![
            "https://notice.tistory.com/2709".to_string(),
            "https://notice.tistory.com/manage".to_string(),
            "https://eazyin.tistory.com/manage".to_string(),
            "https://eazyin.tistory.com/manage/post".to_string(),
        ];
        assert_eq!(
            pick_tistory_manage_blog_url(&mixed).as_deref(),
            Some("https://eazyin.tistory.com")
        );

        let custom = vec!["https://blog.example.kr/manage".to_string()];
        assert_eq!(
            pick_tistory_manage_blog_url(&custom).as_deref(),
            Some("https://blog.example.kr")
        );
    }

    #[test]
    fn is_login_url_matches_login_and_kakao_oauth_redirect() {
        assert!(is_login_url("https://www.tistory.com/auth/login"));
        assert!(is_login_url(
            "https://www.tistory.com/auth/kakao/redirect?code=123"
        ));
        assert!(is_login_url(
            "https://accounts.kakao.com/login/simple/#simpleLogin"
        ));
        assert!(is_login_url("https://kauth.kakao.com/oauth/authorize"));
        assert!(!is_login_url("https://www.tistory.com/"));
        assert!(!is_login_url("https://eazyin.tistory.com/manage/newpost"));
    }

    #[test]
    fn normalize_tistory_blogs_dedups_and_excludes_official_hosts() {
        let raw = vec![
            ("공지".to_string(), "https://notice.tistory.com/2709".to_string()),
            ("www".to_string(), "https://www.tistory.com/manage".to_string()),
            ("이지로그".to_string(), "https://eazyin.tistory.com".to_string()),
            ("이지로그 중복".to_string(), "https://eazyin.tistory.com/manage".to_string()),
            ("".to_string(), "https://my-second.tistory.com".to_string()),
            ("커스텀".to_string(), "https://blog.example.kr".to_string()),
        ];
        let blogs = normalize_tistory_blogs(raw);
        assert_eq!(
            blogs,
            vec![
                PlatformBlog {
                    name: "이지로그".to_string(),
                    url: "https://eazyin.tistory.com".to_string(),
                },
                PlatformBlog {
                    name: "my-second".to_string(),
                    url: "https://my-second.tistory.com".to_string(),
                },
                PlatformBlog {
                    name: "커스텀".to_string(),
                    url: "https://blog.example.kr".to_string(),
                },
            ]
        );
    }

    #[test]
    fn tistory_public_post_url_detection_and_picking() {
        let origin = "https://devlog.tistory.com";
        assert!(!is_tistory_public_post_url("https://devlog.tistory.com/manage/posts", origin));
        assert!(!is_tistory_public_post_url("https://devlog.tistory.com/manage/newpost", origin));
        assert!(!is_tistory_public_post_url("https://devlog.tistory.com/", origin));
        assert!(is_tistory_public_post_url("https://devlog.tistory.com/42", origin));
        assert!(is_tistory_public_post_url("https://devlog.tistory.com/entry/my-post", origin));

        let candidates = vec![
            (
                "글 관리".to_string(),
                "https://devlog.tistory.com/manage/posts".to_string(),
            ),
            (
                "예전 글".to_string(),
                "https://devlog.tistory.com/41".to_string(),
            ),
            (
                "방금 발행한 제목".to_string(),
                "https://devlog.tistory.com/42".to_string(),
            ),
        ];
        assert_eq!(
            pick_tistory_published_post_url(&candidates, "방금 발행한 제목", origin).as_deref(),
            Some("https://devlog.tistory.com/42")
        );
        assert_eq!(
            pick_tistory_published_post_url(&candidates, "다른 제목", origin).as_deref(),
            Some("https://devlog.tistory.com/41")
        );
    }
}

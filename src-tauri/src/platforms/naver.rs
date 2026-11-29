use crate::cdp::{self, CdpSession};
use crate::clipboard;
use crate::platforms::{
    BlogPlatform, PlatformAuthStatus, PlatformBlog, Post, ProgressFn, PublishMode, PublishOptions,
    PublishResult, Visibility,
};
use serde_json::Value;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::time::Duration;

pub struct NaverBlogPlatform;

pub const NAVER_LOGIN_URL: &str =
    "https://nid.naver.com/nidlogin.login?url=https%3A%2F%2Fblog.naver.com";
const NAVER_WRITE_URL: &str = "https://blog.naver.com/GoBlogWrite.naver";

pub fn visibility_label(v: &Visibility) -> &'static str {
    match v {
        Visibility::Public => "전체공개",
        Visibility::Buddy => "이웃공개",
        Visibility::MutualBuddy => "서로이웃공개",
        Visibility::Private => "비공개",
    }
}

const NAVER_SPACER: &str = "<p>&#8203;</p>";

/// Normalizes blank paragraphs and injects `<p>&#8203;</p>` (zero-width space)
/// between top-level HTML blocks so Naver SmartEditor ONE preserves line breaks on paste.
pub fn inject_naver_line_breaks(body_html: &str) -> String {
    let blocks = parse_top_level_blocks(body_html);
    if blocks.is_empty() {
        return body_html.trim().to_string();
    }

    // Collapse consecutive spacer blocks and insert a single spacer between non-spacer blocks.
    let mut out: Vec<String> = Vec::new();
    let mut prev_was_spacer = false;
    let mut prev_was_block = false;

    for block in blocks {
        match block {
            HtmlBlock::Spacer => {
                if !prev_was_spacer {
                    out.push(NAVER_SPACER.to_string());
                    prev_was_spacer = true;
                    prev_was_block = true;
                }
            }
            HtmlBlock::Content(html, is_block) => {
                if is_block && prev_was_block && !prev_was_spacer {
                    out.push(NAVER_SPACER.to_string());
                }
                out.push(html);
                prev_was_spacer = false;
                prev_was_block = is_block;
            }
        }
    }

    out.join("\n")
}

enum HtmlBlock {
    Spacer,
    Content(String, bool),
}

fn parse_top_level_blocks(html: &str) -> Vec<HtmlBlock> {
    let mut blocks = Vec::new();
    let mut pos = 0;
    let len = html.len();

    while pos < len {
        // Skip inter-block whitespace.
        let rest = &html[pos..];
        let trimmed_start = rest.trim_start();
        let ws_len = rest.len() - trimmed_start.len();
        pos += ws_len;
        if pos >= len {
            break;
        }

        if let Some((tag_name, is_self_closing, tag_end)) = read_tag_header(html, pos) {
            if is_self_closing {
                let raw = html[pos..tag_end].to_string();
                let is_block = tag_name == "hr";
                blocks.push(HtmlBlock::Content(raw, is_block));
                pos = tag_end;
                continue;
            }

            if is_top_block_tag(&tag_name) {
                let end_pos = find_matching_close(html, tag_end, &tag_name).unwrap_or(len);
                let slice = &html[pos..end_pos];
                if tag_name == "p" {
                    emit_paragraph_with_br_splits(slice, tag_end - pos, &mut blocks);
                } else {
                    blocks.push(HtmlBlock::Content(slice.to_string(), true));
                }
                pos = end_pos;
                continue;
            }
        }

        // Fallback: consume text/inline segment up to the next top-level opening block tag.
        let next_pos = find_next_block_start(html, pos);
        let segment = html[pos..next_pos].trim();
        if !segment.is_empty() {
            blocks.push(HtmlBlock::Content(segment.to_string(), false));
        }
        pos = next_pos;
    }

    blocks
}

fn emit_paragraph_with_br_splits(para_slice: &str, open_tag_len: usize, blocks: &mut Vec<HtmlBlock>) {
    let inner_start = open_tag_len;
    let inner_end = para_slice
        .rfind('<')
        .filter(|&i| para_slice[i..].to_ascii_lowercase().starts_with("</p"))
        .unwrap_or(para_slice.len());

    if inner_start >= inner_end {
        blocks.push(HtmlBlock::Spacer);
        return;
    }

    let open_tag = &para_slice[..inner_start];
    let close_tag = &para_slice[inner_end..];
    let inner = &para_slice[inner_start..inner_end];

    let chunks = split_double_br(inner);
    for (idx, chunk) in chunks.iter().enumerate() {
        if idx > 0 {
            blocks.push(HtmlBlock::Spacer);
        }
        if is_blank_html_fragment(chunk) {
            blocks.push(HtmlBlock::Spacer);
        } else {
            blocks.push(HtmlBlock::Content(
                format!("{}{}{}", open_tag, chunk.trim(), close_tag),
                true,
            ));
        }
    }
}

fn split_double_br(inner: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut last = 0;
    let mut i = 0;

    while i < inner.len() {
        if inner.as_bytes()[i] == b'<' {
            if let Some((tag, _, end1)) = read_tag_header(inner, i) {
                if tag == "br" {
                    let after_ws = inner[end1..].trim_start();
                    let ws_len = inner[end1..].len() - after_ws.len();
                    let second_start = end1 + ws_len;
                    if let Some((tag2, _, mut end2)) = read_tag_header(inner, second_start) {
                        if tag2 == "br" {
                            // Consume any extra consecutive <br> tags too.
                            loop {
                                let rem = inner[end2..].trim_start();
                                let extra_ws = inner[end2..].len() - rem.len();
                                if let Some((tag_n, _, next_end)) =
                                    read_tag_header(inner, end2 + extra_ws)
                                {
                                    if tag_n == "br" {
                                        end2 = next_end;
                                        continue;
                                    }
                                }
                                break;
                            }
                            parts.push(&inner[last..i]);
                            last = end2;
                            i = end2;
                            continue;
                        }
                    }
                }
            }
        }
        let ch_len = inner[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }

    parts.push(&inner[last..]);
    parts
}

fn is_blank_html_fragment(fragment: &str) -> bool {
    let mut s = String::with_capacity(fragment.len());
    let mut i = 0;
    while i < fragment.len() {
        if fragment.as_bytes()[i] == b'<' {
            if let Some(rel_end) = fragment[i..].find('>') {
                i += rel_end + 1;
                continue;
            }
        }
        let ch = fragment[i..].chars().next().unwrap();
        s.push(ch);
        i += ch.len_utf8();
    }

    let cleaned = s
        .replace(['\u{200B}', '\u{00A0}'], "")
        .replace("&#8203;", "")
        .replace("&#x200b;", "")
        .replace("&#x200B;", "")
        .replace("&ZeroWidthSpace;", "")
        .replace("&nbsp;", "");

    cleaned.trim().is_empty()
}

fn read_tag_header(html: &str, start: usize) -> Option<(String, bool, usize)> {
    if !html[start..].starts_with('<') {
        return None;
    }
    let rel_end = html[start..].find('>')?;
    let end = start + rel_end + 1;
    let inside = html[start + 1..end - 1].trim();
    if inside.is_empty() || inside.starts_with('/') || inside.starts_with('!') {
        return None;
    }
    let self_closing = inside.ends_with('/');
    let name_part = inside
        .trim_end_matches('/')
        .split(|c: char| c.is_whitespace())
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if name_part.is_empty() {
        return None;
    }
    let void_tag = matches!(name_part.as_str(), "br" | "hr" | "img");
    Some((name_part, self_closing || void_tag, end))
}

fn is_top_block_tag(tag: &str) -> bool {
    matches!(
        tag,
        "p" | "h1" | "h2" | "h3" | "h4" | "ul" | "ol" | "blockquote" | "pre"
    )
}

fn find_matching_close(html: &str, search_from: usize, tag: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut i = search_from;
    let lower_open = format!("<{}", tag);
    let lower_close = format!("</{}", tag);

    while i < html.len() {
        if html.as_bytes()[i] == b'<' {
            let slice_lower: String = html[i..].chars().take(tag.len() + 4).collect::<String>().to_ascii_lowercase();
            if slice_lower.starts_with(&lower_close) {
                let after = slice_lower.chars().nth(lower_close.len());
                if matches!(after, Some('>') | Some(' ') | Some('\t') | Some('\n')) {
                    if let Some(rel_end) = html[i..].find('>') {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + rel_end + 1);
                        }
                        i += rel_end + 1;
                        continue;
                    }
                }
            } else if slice_lower.starts_with(&lower_open) {
                let after = slice_lower.chars().nth(lower_open.len());
                if matches!(after, Some('>') | Some(' ') | Some('\t') | Some('\n') | Some('/')) {
                    depth += 1;
                }
            }
        }
        let ch_len = html[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }

    None
}

fn find_next_block_start(html: &str, from: usize) -> usize {
    let mut i = from;
    while i < html.len() {
        if i > from && html.as_bytes()[i] == b'<' {
            if let Some((tag, _, _)) = read_tag_header(html, i) {
                if is_top_block_tag(&tag) || tag == "hr" {
                    return i;
                }
            }
        }
        let ch_len = html[i..].chars().next().map(char::len_utf8).unwrap_or(1);
        i += ch_len;
    }
    html.len()
}

pub fn build_render_html(body_html: &str) -> String {
    let formatted_body = inject_naver_line_breaks(body_html);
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
    border-left: 4px solid #3b82f6;
    padding: 8px 14px;
    margin: 14px 0;
    color: #444;
    background: #f8fafc;
  }}
  ul, ol {{ margin: 10px 0 14px 20px; }}
</style>
</head>
<body>
{}
</body>
</html>"#,
        formatted_body
    )
}

impl BlogPlatform for NaverBlogPlatform {
    fn id(&self) -> &'static str {
        "naver"
    }

    fn display_name(&self) -> &'static str {
        "네이버 블로그"
    }

    fn login_url(&self) -> &'static str {
        NAVER_LOGIN_URL
    }

    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>> {
        Box::pin(check_naver_login(port))
    }

    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>> {
        Box::pin(publish_naver(port, post, options, on_progress))
    }
}

pub fn extract_naver_blog_id(raw_url: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?;
    if !host.contains("blog.naver.com") {
        return None;
    }
    for (k, v) in parsed.query_pairs() {
        if k == "blogId" {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    if let Some(mut segments) = parsed.path_segments() {
        if let Some(first) = segments.find(|s| !s.trim().is_empty()) {
            let lower = first.to_ascii_lowercase();
            if !lower.ends_with(".naver") && lower != "postwrite" && lower != "redirect" {
                return Some(first.to_string());
            }
        }
    }
    None
}

pub fn canonicalize_naver_post_url(raw_url: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !host.contains("blog.naver.com") {
        return None;
    }
    let lower = raw_url.to_ascii_lowercase();
    if lower.contains("postwrite") || lower.contains("goblogwrite") || lower.contains("nidlogin") {
        return None;
    }

    let mut q_blog_id: Option<String> = None;
    let mut q_log_no: Option<String> = None;
    for (k, v) in parsed.query_pairs() {
        let val = v.trim();
        if k == "blogId" && !val.is_empty() {
            q_blog_id = Some(val.to_string());
        } else if k == "logNo" && !val.is_empty() && val.chars().all(|c| c.is_ascii_digit()) {
            q_log_no = Some(val.to_string());
        }
    }
    if let (Some(id), Some(log_no)) = (q_blog_id, q_log_no) {
        return Some(format!("https://blog.naver.com/{}/{}", id, log_no));
    }

    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.trim().is_empty()).collect())
        .unwrap_or_default();
    if segs.len() >= 2 {
        let seg0 = segs[0].trim();
        let seg1 = segs[1].trim();
        let seg0_lower = seg0.to_ascii_lowercase();
        if !seg0_lower.ends_with(".naver")
            && seg0_lower != "postwrite"
            && seg0_lower != "redirect"
            && !seg1.is_empty()
            && seg1.chars().all(|c| c.is_ascii_digit())
        {
            return Some(format!("https://blog.naver.com/{}/{}", seg0, seg1));
        }
    }

    None
}

fn collect_frame_urls(frame_tree: &Value, out: &mut Vec<String>) {
    if let Some(u) = frame_tree.pointer("/frame/url").and_then(Value::as_str) {
        out.push(u.to_string());
    }
    if let Some(children) = frame_tree.get("childFrames").and_then(Value::as_array) {
        for child in children {
            collect_frame_urls(child, out);
        }
    }
}

fn naver_logged_in_status(url: &str) -> PlatformAuthStatus {
    match extract_naver_blog_id(url) {
        Some(id) => PlatformAuthStatus {
            logged_in: true,
            account: Some(id.clone()),
            blogs: vec![PlatformBlog {
                name: id.clone(),
                url: format!("https://blog.naver.com/{}", id),
            }],
        },
        None => PlatformAuthStatus {
            logged_in: true,
            account: None,
            blogs: vec![PlatformBlog {
                name: "내 네이버 블로그".to_string(),
                url: "https://blog.naver.com".to_string(),
            }],
        },
    }
}

/// Checks if the dedicated Chrome profile currently has an active Naver Blog login session.
pub async fn check_naver_login(port: u16) -> Result<PlatformAuthStatus, String> {
    let tab = cdp::new_tab(port, NAVER_WRITE_URL).await?;
    let tab_id = tab.id.clone();

    let result = async {
        let ws_url = tab
            .web_socket_debugger_url
            .ok_or_else(|| "탭 WebSocket URL이 없습니다.".to_string())?;
        let mut cdp = CdpSession::connect(&ws_url).await?;
        let _ = cdp.send("Page.enable", serde_json::json!({})).await;

        for _ in 0..40 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let url = match cdp::get_tab_url(port, &tab_id).await {
                Some(u) => u,
                None => current_url(&mut cdp).await.unwrap_or_default(),
            };
            if url.contains("nid.naver.com") {
                return Ok(PlatformAuthStatus::logged_out());
            }
            if url.contains("blog.naver.com")
                && !url.contains("GoBlogWrite")
                && (url.contains("postwrite")
                    || url.contains("PostWrite")
                    || url.contains("Redirect"))
            {
                let best_url = if extract_naver_blog_id(&url).is_none() {
                    current_url(&mut cdp).await.unwrap_or(url)
                } else {
                    url
                };
                return Ok(naver_logged_in_status(&best_url));
            }
            if let Ok(ready) = cdp
                .eval("Boolean(document.querySelector('#mainFrame, .se-documentTitle'))", None)
                .await
            {
                if ready.as_bool() == Some(true) {
                    let best_url = if extract_naver_blog_id(&url).is_some() {
                        url
                    } else {
                        current_url(&mut cdp).await.unwrap_or(url)
                    };
                    return Ok(naver_logged_in_status(&best_url));
                }
            }
        }
        let final_url = cdp::get_tab_url(port, &tab_id).await.unwrap_or_default();
        if !final_url.contains("nid.naver.com")
            && final_url.contains("blog.naver.com")
            && !final_url.contains("GoBlogWrite")
        {
            Ok(naver_logged_in_status(&final_url))
        } else {
            Ok(PlatformAuthStatus::logged_out())
        }
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    result
}

struct EditorContext {
    ctx_id: Option<i64>,
    offset_x: f64,
    offset_y: f64,
}

async fn publish_naver(
    port: u16,
    post: &Post,
    options: &PublishOptions,
    on_progress: &ProgressFn,
) -> Result<PublishResult, String> {
    if post.title.trim().is_empty() {
        return Err("제목이 비어 있습니다.".to_string());
    }
    if post.html.trim().is_empty() {
        return Err("본문 HTML이 비어 있습니다.".to_string());
    }

    on_progress("네이버 블로그 글쓰기 페이지 여는 중...");
    let editor_tab = cdp::new_tab(port, NAVER_WRITE_URL).await?;
    cdp::activate_tab(port, &editor_tab.id).await?;
    cdp::ensure_window_min_size(port, &editor_tab.id, 1440, 960).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    let ws_url = editor_tab
        .web_socket_debugger_url
        .clone()
        .ok_or_else(|| "에디터 탭 WebSocket URL이 없습니다.".to_string())?;
    let mut cdp = CdpSession::connect(&ws_url).await?;
    let _ = cdp.send("Page.enable", serde_json::json!({})).await;
    let _ = cdp.send("Runtime.enable", serde_json::json!({})).await;

    // Wait for redirect away from GoBlogWrite / detect login redirect.
    for _ in 0..48 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let url = match cdp::get_tab_url(port, &editor_tab.id).await {
            Some(u) => u,
            None => current_url(&mut cdp).await.unwrap_or_default(),
        };
        if url.contains("nid.naver.com") {
            return Err(
                "NAVER_LOGIN_REQUIRED|네이버 로그인이 필요합니다. '네이버 로그인 창 열기' 버튼으로 전용 Chrome에서 로그인한 뒤 다시 시도해 주세요."
                    .to_string(),
            );
        }
        if !url.is_empty() && !url.contains("GoBlogWrite") && url != "about:blank" {
            break;
        }
    }

    on_progress("SmartEditor ONE 로딩 대기 중...");
    let editor = resolve_editor_context(&mut cdp).await?;

    // Wait for SmartEditor ONE document title and body paragraph canvas.
    let mut ready = false;
    for _ in 0..60 {
        if let Ok(v) = cdp
            .eval(
                "Boolean(document.querySelector('.se-documentTitle') && document.querySelector('.se-components-wrap .se-text-paragraph'))",
                editor.ctx_id,
            )
            .await
        {
            if v.as_bool() == Some(true) {
                ready = true;
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    if !ready {
        return Err("네이버 SmartEditor ONE 로딩 시간이 초과되었습니다.".to_string());
    }
    tokio::time::sleep(Duration::from_millis(1000)).await;

    // Dismiss restore-draft popup and help panel if present.
    // shortcut: relies on SmartEditor ONE popup/help button selectors, update if Naver renames classes.
    dismiss_editor_popups(&mut cdp, &editor).await;

    for img_path in &post.images {
        if !Path::new(img_path).is_file() {
            return Err(format!("첨부 이미지 파일을 찾을 수 없습니다: {}", img_path));
        }
    }

    // Enter title before body chunks so title focus never steals cursor from subsequent pastes.
    on_progress("제목 입력 중...");
    input_naver_title(port, &editor_tab.id, &mut cdp, &editor, post.title.trim()).await?;
    tokio::time::sleep(Duration::from_millis(250)).await;

    let segments = super::split_html_with_images(&post.html, post.images.len());
    let mut images_uploaded = 0usize;
    let mut wrote_any = false;

    for segment in segments {
        match segment {
            super::BodySegment::Html(chunk) => {
                on_progress("서식 HTML 본문 붙여넣기 중...");
                copy_rendered_html(port, &chunk).await?;
                cdp::activate_tab(port, &editor_tab.id).await?;
                let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
                tokio::time::sleep(Duration::from_millis(220)).await;

                focus_naver_body_end(&mut cdp, &editor, wrote_any).await?;
                cdp.paste().await?;
                tokio::time::sleep(Duration::from_millis(750)).await;
                wrote_any = true;
            }
            super::BodySegment::Image(idx) => {
                let path_obj = Path::new(&post.images[idx]);
                on_progress(&format!(
                    "이미지 {}/{} 클립보드 복사 및 업로드 중...",
                    images_uploaded + 1,
                    post.images.len()
                ));

                let before_count = count_pstatic_images(&mut cdp, &editor).await;
                focus_naver_body_end(&mut cdp, &editor, wrote_any).await?;
                clipboard::copy_image_file(path_obj)?;
                tokio::time::sleep(Duration::from_millis(180)).await;
                cdp.paste().await?;

                // Fallback: a slow/failed upload skips this image instead of aborting the whole post.
                match wait_for_image_upload(&mut cdp, &editor, before_count).await {
                    Ok(()) => images_uploaded += 1,
                    Err(e) => on_progress(&format!("이미지 업로드 지연, 건너뜁니다: {}", e)),
                }
                wrote_any = true;
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
    }

    match options.mode {
        PublishMode::Draft => {
            on_progress("임시저장 버튼 클릭 중...");
            // shortcut: relies on SmartEditor ONE header save button text/class.
            let save_pt = eval_point(
                &mut cdp,
                &editor,
                r#"(() => {
                    const byClass = document.querySelector('.save_btn__bzc5B');
                    const btns = Array.from(document.querySelectorAll('button'));
                    const el = byClass || btns.find(b => b.innerText && b.innerText.trim() === '저장');
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "임시저장('저장') 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(save_pt.0, save_pt.1).await?;
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let url = current_url(&mut cdp).await.ok();
            Ok(PublishResult {
                url,
                message: "네이버 블로그에 임시저장되었습니다.".to_string(),
                images_uploaded,
            })
        }
        PublishMode::Publish => {
            on_progress("발행 설정 창 여는 중...");
            // shortcut: relies on SmartEditor ONE header publish button text/class.
            let open_pub_pt = eval_point(
                &mut cdp,
                &editor,
                r#"(() => {
                    const byClass = document.querySelector('.publish_btn__m9KHH');
                    const btns = Array.from(document.querySelectorAll('header button, [class*="header"] button, button'));
                    const el = byClass || btns.find(b => {
                        const t = (b.innerText || '').trim();
                        return t === '발행' && !b.closest('[class*="layer_publish"]');
                    });
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "상단 '발행' 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(open_pub_pt.0, open_pub_pt.1).await?;

            // Wait for publish layer to open; fall back to JS click if coordinate click missed.
            let mut layer_open = false;
            for step in 0..24 {
                tokio::time::sleep(Duration::from_millis(200)).await;
                if step == 6 {
                    let _ = cdp
                        .eval(
                            r#"(() => {
                                if (document.querySelector('[class*="layer_publish"], [class*="confirm_btn"]')) return false;
                                const el = document.querySelector('.publish_btn__m9KHH')
                                    || Array.from(document.querySelectorAll('button')).find(b => (b.innerText || '').trim() === '발행' && !b.closest('[class*="layer_publish"]'));
                                if (el) { el.click(); return true; }
                                return false;
                            })()"#,
                            editor.ctx_id,
                        )
                        .await;
                }
                if let Ok(v) = cdp
                    .eval(
                        r#"Boolean(document.querySelector('[class*="layer_publish"], [class*="confirm_btn"]'))"#,
                        editor.ctx_id,
                    )
                    .await
                {
                    if v.as_bool() == Some(true) {
                        layer_open = true;
                        break;
                    }
                }
            }
            if !layer_open {
                return Err("발행 설정 레이어가 열리지 않았습니다.".to_string());
            }

            if let Some(category) = options
                .category
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
            {
                on_progress(&format!("카테고리 '{}' 선택 중...", category));
                select_category(&mut cdp, &editor, category).await?;
            }

            let vis_text = visibility_label(&options.visibility);
            on_progress(&format!("공개 설정 '{}' 적용 중...", vis_text));
            let vis_literal = serde_json::to_string(vis_text).unwrap_or_default();
            let vis_script = format!(
                r#"(() => {{
                    const layer = document.querySelector('[class*="layer_publish"]') || document.body;
                    const candidates = Array.from(layer.querySelectorAll('label, span, button'));
                    const el = candidates.find(e => (e.innerText || '').trim() === {vis});
                    if (!el) return null;
                    el.scrollIntoView({{ block: 'center' }});
                    const r = el.getBoundingClientRect();
                    return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
                }})()"#,
                vis = vis_literal
            );
            if let Some(vis_pt) = eval_point(&mut cdp, &editor, &vis_script).await? {
                cdp.click_point(vis_pt.0, vis_pt.1).await?;
                tokio::time::sleep(Duration::from_millis(180)).await;
            }

            if !post.tags.is_empty() {
                on_progress(&format!("태그 {}개 입력 중...", post.tags.len()));
                let tag_pt = eval_point(
                    &mut cdp,
                    &editor,
                    r#"(() => {
                        const layer = document.querySelector('[class*="layer_publish"]') || document.body;
                        const el = layer.querySelector('#tag-input, input[placeholder*="태그"]');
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

            on_progress("최종 발행 버튼 클릭 중...");
            let confirm_pt = eval_point(
                &mut cdp,
                &editor,
                r#"(() => {
                    const layer = document.querySelector('[class*="layer_publish"], [class*="publish_layer"]');
                    const byClass = document.querySelector('[class*="layer_publish"] [class*="confirm_btn"], button[data-testid="seOnePublishBtn"]');
                    let el = byClass;
                    if (!el && layer) {
                        el = Array.from(layer.querySelectorAll('button'))
                            .find(b => (b.innerText || '').trim() === '발행');
                    }
                    if (!el) return null;
                    el.scrollIntoView({ block: 'center', inline: 'center' });
                    const r = el.getBoundingClientRect();
                    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
                })()"#,
            )
            .await?
            .ok_or_else(|| "발행 레이어 내 최종 '발행' 버튼을 찾지 못했습니다.".to_string())?;
            tokio::time::sleep(Duration::from_millis(150)).await;
            cdp.click_point(confirm_pt.0, confirm_pt.1).await?;

            // Wait for redirect to published post URL; fall back to JS click if still on editor.
            let mut published_url = None;
            let mut fallback_blog_id = None;
            for step in 0..40 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                if step == 4 {
                    let _ = cdp
                        .eval(
                            r#"(() => {
                                const layer = document.querySelector('[class*="layer_publish"], [class*="publish_layer"]');
                                const el = document.querySelector('[class*="layer_publish"] [class*="confirm_btn"], button[data-testid="seOnePublishBtn"]')
                                    || (layer && Array.from(layer.querySelectorAll('button')).find(b => (b.innerText || '').trim() === '발행'));
                                if (el) { el.click(); return true; }
                                return false;
                            })()"#,
                            editor.ctx_id,
                        )
                        .await;
                }
                let u = match cdp::get_tab_url(port, &editor_tab.id).await {
                    Some(u) => u,
                    None => current_url(&mut cdp).await.unwrap_or_default(),
                };
                if let Some(permalink) = canonicalize_naver_post_url(&u) {
                    published_url = Some(permalink);
                    break;
                }
                if !u.is_empty() && !u.contains("postwrite") && !u.contains("PostWrite") && !u.contains("GoBlogWrite") {
                    if fallback_blog_id.is_none() {
                        fallback_blog_id = extract_naver_blog_id(&u);
                    }
                    if let Ok(tree) = cdp.get_frame_tree().await {
                        if let Some(root) = tree.get("frameTree") {
                            let mut urls = Vec::new();
                            collect_frame_urls(root, &mut urls);
                            if let Some(found) = urls.iter().find_map(|fu| canonicalize_naver_post_url(fu)) {
                                published_url = Some(found);
                                break;
                            }
                        }
                    }
                    if let Ok(val) = cdp
                        .eval(
                            "(() => [document.querySelector('iframe#mainFrame')?.src || '', document.querySelector('link[rel=\"canonical\"]')?.href || ''])()",
                            None,
                        )
                        .await
                    {
                        if let Some(arr) = val.as_array() {
                            if let Some(found) = arr
                                .iter()
                                .filter_map(|v| v.as_str())
                                .find_map(canonicalize_naver_post_url)
                            {
                                published_url = Some(found);
                                break;
                            }
                        }
                    }
                }
            }
            if published_url.is_none() {
                published_url = fallback_blog_id.map(|id| format!("https://blog.naver.com/{}", id));
            }

            Ok(PublishResult {
                url: published_url,
                message: "네이버 블로그 글 발행이 완료되었습니다.".to_string(),
                images_uploaded,
            })
        }
    }
}

pub fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn title_matches(actual: &str, expected: &str) -> bool {
    let clean = |s: &str| -> String {
        s.replace(['\u{200B}', '\u{00A0}'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let actual_clean = clean(actual);
    let expected_clean = clean(expected);
    if actual_clean.is_empty() || expected_clean.is_empty() {
        return false;
    }
    let prefix: String = expected_clean.chars().take(12).collect();
    actual_clean.contains(&prefix)
}

async fn input_naver_title(
    port: u16,
    editor_tab_id: &str,
    cdp: &mut CdpSession,
    editor: &EditorContext,
    title: &str,
) -> Result<(), String> {
    let find_and_focus = r#"(() => {
        const candidates = [
            document.querySelector('.se-documentTitle .se-text-paragraph'),
            document.querySelector('.se-title-text'),
            document.querySelector('.se-documentTitle .se-placeholder'),
            document.querySelector('.se-documentTitle'),
        ];
        for (const el of candidates) {
            if (!el) continue;
            el.scrollIntoView({ block: 'center', inline: 'center' });
            const r = el.getBoundingClientRect();
            if (r.width > 0 && r.height > 0) {
                return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
            }
        }
        return null;
    })()"#;

    let read_title_script = r#"(() => {
        const el = document.querySelector('.se-documentTitle .se-text-paragraph')
            || document.querySelector('.se-title-text');
        if (!el) return '';
        const clone = el.cloneNode(true);
        clone.querySelectorAll('.se-placeholder').forEach(node => node.remove());
        return (clone.innerText || clone.textContent || '').replace(/\u200B/g, '').trim();
    })()"#;

    let mut last_read = String::new();
    for attempt in 0..3 {
        dismiss_editor_popups(cdp, editor).await;
        let _ = cdp::activate_tab(port, editor_tab_id).await;
        let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
        tokio::time::sleep(Duration::from_millis(120)).await;

        let pt = eval_point(cdp, editor, find_and_focus)
            .await?
            .ok_or_else(|| "에디터 제목 영역을 찾지 못했습니다.".to_string())?;
        tokio::time::sleep(Duration::from_millis(150)).await;
        cdp.click_point(pt.0, pt.1).await?;
        tokio::time::sleep(Duration::from_millis(220)).await;

        match attempt {
            0 => {
                clipboard::copy_text(title)?;
                tokio::time::sleep(Duration::from_millis(120)).await;
                cdp.paste().await?;
            }
            1 => {
                cdp.insert_text(title).await?;
            }
            _ => {
                let title_html = format!("<p>{}</p>", escape_html(title));
                copy_rendered_html(port, &title_html).await?;
                cdp::activate_tab(port, editor_tab_id).await?;
                let _ = cdp.send("Page.bringToFront", serde_json::json!({})).await;
                tokio::time::sleep(Duration::from_millis(200)).await;
                let pt2 = eval_point(cdp, editor, find_and_focus)
                    .await?
                    .ok_or_else(|| "에디터 제목 영역을 찾지 못했습니다.".to_string())?;
                cdp.click_point(pt2.0, pt2.1).await?;
                tokio::time::sleep(Duration::from_millis(180)).await;
                cdp.paste().await?;
            }
        }

        tokio::time::sleep(Duration::from_millis(350)).await;

        last_read = cdp
            .eval(read_title_script, editor.ctx_id)
            .await
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        if title_matches(&last_read, title) {
            return Ok(());
        }
    }

    Err(format!(
        "에디터 제목 입력에 실패했습니다 (현재 제목칸: '{}'). 전용 Chrome 창이 가려져 있지 않은지 확인한 뒤 다시 시도해 주세요.",
        last_read
    ))
}

async fn current_url(cdp: &mut CdpSession) -> Result<String, String> {
    let val = cdp.eval("window.location.href", None).await?;
    Ok(val.as_str().unwrap_or_default().to_string())
}

async fn resolve_editor_context(cdp: &mut CdpSession) -> Result<EditorContext, String> {
    let tree = cdp.get_frame_tree().await?;
    let root = tree
        .get("frameTree")
        .ok_or_else(|| "프레임 트리를 읽지 못했습니다.".to_string())?;

    if let Some(frame_id) = find_editor_frame_id(root) {
        let root_id = root
            .pointer("/frame/id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if frame_id != root_id {
            let offset = cdp
                .eval(
                    r#"(() => {
                        const f = document.querySelector('#mainFrame')
                            || document.querySelector('iframe[src*="postwrite" i], iframe[src*="PostWrite" i]');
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
            return Ok(EditorContext {
                ctx_id: Some(ctx_id),
                offset_x: ox,
                offset_y: oy,
            });
        }
    }

    Ok(EditorContext {
        ctx_id: None,
        offset_x: 0.0,
        offset_y: 0.0,
    })
}

fn find_editor_frame_id(node: &Value) -> Option<String> {
    let name = node
        .pointer("/frame/name")
        .and_then(Value::as_str)
        .unwrap_or("");
    let url = node
        .pointer("/frame/url")
        .and_then(Value::as_str)
        .unwrap_or("");
    let lower_url = url.to_ascii_lowercase();
    if name == "mainFrame" || lower_url.contains("postwrite") {
        return node
            .pointer("/frame/id")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    if let Some(children) = node.get("childFrames").and_then(Value::as_array) {
        for child in children {
            if let Some(found) = find_editor_frame_id(child) {
                return Some(found);
            }
        }
    }
    None
}

async fn eval_point(
    cdp: &mut CdpSession,
    editor: &EditorContext,
    expr: &str,
) -> Result<Option<(f64, f64)>, String> {
    let val = cdp.eval(expr, editor.ctx_id).await?;
    if val.is_null() {
        return Ok(None);
    }
    let Some(x) = val.get("x").and_then(Value::as_f64) else {
        return Ok(None);
    };
    let Some(y) = val.get("y").and_then(Value::as_f64) else {
        return Ok(None);
    };
    Ok(Some((x + editor.offset_x, y + editor.offset_y)))
}

async fn dismiss_editor_popups(cdp: &mut CdpSession, editor: &EditorContext) {
    dismiss_if_visible(cdp, editor, ".se-popup-button-cancel").await;
    dismiss_if_visible(cdp, editor, ".se-help-panel-close-button").await;
    // Also check confirm modal cancel button by text in case class name changed.
    let cancel_script = r#"(() => {
        const pop = document.querySelector('.se-popup-alert-confirm, [class*="se-popup"]');
        if (!pop) return null;
        const btn = Array.from(pop.querySelectorAll('button'))
            .find(b => (b.innerText || '').trim() === '취소');
        if (!btn) return null;
        const r = btn.getBoundingClientRect();
        if (r.width === 0 && r.height === 0) return null;
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    })()"#;
    if let Ok(Some((x, y))) = eval_point(cdp, editor, cancel_script).await {
        let _ = cdp.click_point(x, y).await;
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn dismiss_if_visible(cdp: &mut CdpSession, editor: &EditorContext, selector: &str) {
    let sel_lit = serde_json::to_string(selector).unwrap_or_default();
    let script = format!(
        r#"(() => {{
            const el = document.querySelector({sel});
            if (!el) return null;
            const r = el.getBoundingClientRect();
            if (r.width === 0 && r.height === 0) return null;
            return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
        }})()"#,
        sel = sel_lit
    );
    if let Ok(Some((x, y))) = eval_point(cdp, editor, &script).await {
        let _ = cdp.click_point(x, y).await;
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

async fn copy_rendered_html(port: u16, body_html: &str) -> Result<(), String> {
    let html_doc = build_render_html(body_html);
    super::copy_rendered_html_doc(port, &html_doc).await
}

async fn focus_naver_body_end(
    cdp: &mut CdpSession,
    editor: &EditorContext,
    ensure_blank_line: bool,
) -> Result<(), String> {
    // Exclude .se-image / .se-caption / .se-documentTitle so SmartEditor's caption paragraphs aren't mistaken for body text.
    let info = cdp
        .eval(
            r#"(() => {
                const bodyComps = Array.from(document.querySelectorAll('.se-components-wrap .se-component'))
                    .filter(el => !el.classList.contains('se-documentTitle'));
                const bodyParas = Array.from(document.querySelectorAll('.se-components-wrap .se-text-paragraph'))
                    .filter(el => !el.closest('.se-documentTitle') && !el.closest('.se-image') && !el.closest('.se-caption'));
                const lastComp = bodyComps[bodyComps.length - 1] || null;
                const lastPara = bodyParas[bodyParas.length - 1] || null;
                const lastCompIsImage = Boolean(lastComp && lastComp.classList.contains('se-image'));
                if (lastPara && !lastCompIsImage) {
                    lastPara.scrollIntoView({ block: 'center' });
                    const range = document.createRange();
                    range.selectNodeContents(lastPara);
                    range.collapse(false);
                    const sel = window.getSelection();
                    sel.removeAllRanges();
                    sel.addRange(range);
                    const r = lastPara.getBoundingClientRect();
                    const text = (lastPara.textContent || '').replace(/\u200B/g, '').trim();
                    if (text.length > 0) {
                        // Click right after the last character, never mid-paragraph.
                        const walker = document.createTreeWalker(lastPara, NodeFilter.SHOW_TEXT);
                        let lastText = null, n;
                        while ((n = walker.nextNode())) {
                            if ((n.nodeValue || '').replace(/\u200B/g, '').trim()) lastText = n;
                        }
                        let cr = null;
                        if (lastText) {
                            const rg = document.createRange();
                            rg.setStart(lastText, lastText.length);
                            rg.collapse(true);
                            const rects = rg.getClientRects();
                            cr = rects.length ? rects[rects.length - 1] : rg.getBoundingClientRect();
                        }
                        if (cr && cr.height > 0) {
                            return { kind: 'para', hasText: true,
                                x: Math.min(r.right - 2, cr.right + 4), y: cr.top + cr.height / 2 };
                        }
                        return { kind: 'para', hasText: true,
                            x: Math.max(r.left + 4, r.right - 4), y: Math.max(r.top + 4, r.bottom - 4) };
                    }
                    return {
                        kind: 'para',
                        hasText: false,
                        x: r.left + Math.min(40, Math.max(12, r.width / 2)),
                        y: r.top + Math.max(10, r.height / 2),
                    };
                }
                if (lastComp) {
                    lastComp.scrollIntoView({ block: 'center' });
                    const r = lastComp.getBoundingClientRect();
                    return {
                        kind: 'afterComp',
                        hasText: true,
                        x: r.left + Math.min(40, Math.max(12, r.width / 2)),
                        y: r.bottom + 24,
                    };
                }
                const wrap = document.querySelector('.se-components-wrap');
                if (!wrap) return null;
                wrap.scrollIntoView({ block: 'center' });
                const r = wrap.getBoundingClientRect();
                return { kind: 'wrap', hasText: false, x: r.left + 40, y: r.top + 20 };
            })()"#,
            editor.ctx_id,
        )
        .await?;

    let (Some(x), Some(y)) = (
        info.get("x").and_then(Value::as_f64),
        info.get("y").and_then(Value::as_f64),
    ) else {
        return Err("네이버 에디터 본문 끝 위치를 찾지 못했습니다.".to_string());
    };
    cdp.click_point(x + editor.offset_x, y + editor.offset_y)
        .await?;
    tokio::time::sleep(Duration::from_millis(120)).await;
    cdp.move_to_document_end().await?;
    tokio::time::sleep(Duration::from_millis(80)).await;

    let kind = info.get("kind").and_then(Value::as_str).unwrap_or("");
    let has_text = info.get("hasText").and_then(Value::as_bool).unwrap_or(false);
    if ensure_blank_line && (kind == "afterComp" || has_text) {
        cdp.press_enter().await?;
        tokio::time::sleep(Duration::from_millis(140)).await;
    }
    Ok(())
}

async fn count_pstatic_images(cdp: &mut CdpSession, editor: &EditorContext) -> usize {
    cdp.eval(
        r#"document.querySelectorAll('.se-components-wrap .se-image img:not([src^="blob:"]), .se-components-wrap img[src*="pstatic.net"]').length"#,
        editor.ctx_id,
    )
    .await
    .ok()
    .and_then(|v| v.as_u64())
    .unwrap_or(0) as usize
}

async fn wait_for_image_upload(
    cdp: &mut CdpSession,
    editor: &EditorContext,
    before_count: usize,
) -> Result<(), String> {
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let status = cdp
            .eval(
                r#"(() => {
                    const uploading = Boolean(document.querySelector('.se-image-uploading'));
                    const blobs = document.querySelectorAll('.se-components-wrap img[src^="blob:"]').length;
                    const pstatic = document.querySelectorAll('.se-components-wrap .se-image img:not([src^="blob:"]), .se-components-wrap img[src*="pstatic.net"]').length;
                    return { uploading, blobs, pstatic };
                })()"#,
                editor.ctx_id,
            )
            .await
            .unwrap_or(Value::Null);
        let uploading = status
            .get("uploading")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let blobs = status.get("blobs").and_then(Value::as_u64).unwrap_or(0);
        let pstatic = status.get("pstatic").and_then(Value::as_u64).unwrap_or(0) as usize;
        if !uploading && blobs == 0 && pstatic > before_count {
            return Ok(());
        }
    }
    Err("이미지 업로드 완료 대기 시간이 초과되었습니다.".to_string())
}

async fn select_category(
    cdp: &mut CdpSession,
    editor: &EditorContext,
    category: &str,
) -> Result<(), String> {
    let open_pt = eval_point(
        cdp,
        editor,
        r#"(() => {
            const layer = document.querySelector('[class*="layer_publish"]') || document.body;
            const el = layer.querySelector('[class*="selectbox"] button, [class*="category"] button, button[aria-haspopup]');
            if (!el) return null;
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
    let opt_script = format!(
        r#"(() => {{
            const layer = document.querySelector('[class*="layer_publish"]') || document.body;
            const items = Array.from(layer.querySelectorAll('li, label, button, span'));
            const el = items.find(e => (e.innerText || '').trim() === {cat});
            if (!el) return null;
            el.scrollIntoView({{ block: 'center' }});
            const r = el.getBoundingClientRect();
            return {{ x: r.left + r.width / 2, y: r.top + r.height / 2 }};
        }})()"#,
        cat = cat_lit
    );
    if let Some((cx, cy)) = eval_point(cdp, editor, &opt_script).await? {
        cdp.click_point(cx, cy).await?;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_html_has_utf8_and_body_with_spacers() {
        let doc = build_render_html("<h2>안녕</h2><p>테스트</p>");
        assert!(doc.contains("charset=\"UTF-8\""));
        assert!(doc.contains("<h2>안녕</h2>\n<p>&#8203;</p>\n<p>테스트</p>"));
    }

    #[test]
    fn inject_naver_line_breaks_handles_blocks_spacers_lists_and_double_br() {
        assert_eq!(
            inject_naver_line_breaks("<p>A</p><p>B</p>"),
            "<p>A</p>\n<p>&#8203;</p>\n<p>B</p>"
        );
        assert_eq!(
            inject_naver_line_breaks("<p>A</p>\n  <p>B</p>"),
            "<p>A</p>\n<p>&#8203;</p>\n<p>B</p>"
        );
        // Does not duplicate existing zero-width space spacers.
        assert_eq!(
            inject_naver_line_breaks("<p>A</p><p>&#8203;</p><p>B</p>"),
            "<p>A</p>\n<p>&#8203;</p>\n<p>B</p>"
        );
        assert_eq!(
            inject_naver_line_breaks("<p>A</p><p>\u{200B}</p><p>B</p>"),
            "<p>A</p>\n<p>&#8203;</p>\n<p>B</p>"
        );
        // Normalizes empty / <br> paragraphs and collapses consecutive spacers.
        assert_eq!(
            inject_naver_line_breaks("<p>A</p><p></p><p><br></p><p>B</p>"),
            "<p>A</p>\n<p>&#8203;</p>\n<p>B</p>"
        );
        // Keeps <li> inside <ul> intact while spacing after </ul>.
        assert_eq!(
            inject_naver_line_breaks("<ul><li>1</li><li>2</li></ul><p>후속</p>"),
            "<ul><li>1</li><li>2</li></ul>\n<p>&#8203;</p>\n<p>후속</p>"
        );
        // Converts <br><br> inside <p> into spacer paragraph.
        assert_eq!(
            inject_naver_line_breaks("<p>첫줄<br><br>둘째줄</p>"),
            "<p>첫줄</p>\n<p>&#8203;</p>\n<p>둘째줄</p>"
        );
    }

    #[test]
    fn visibility_labels_match_naver_ui() {
        assert_eq!(visibility_label(&Visibility::Public), "전체공개");
        assert_eq!(visibility_label(&Visibility::Buddy), "이웃공개");
        assert_eq!(visibility_label(&Visibility::MutualBuddy), "서로이웃공개");
        assert_eq!(visibility_label(&Visibility::Private), "비공개");
    }

    #[test]
    fn title_matches_rejects_placeholder_and_accepts_expected_title() {
        assert!(!title_matches("", "테스트 제목입니다"));
        assert!(!title_matches("제목", "테스트 제목입니다"));
        assert!(!title_matches("\u{200B}   ", "테스트 제목입니다"));
        assert!(title_matches("테스트 제목입니다", "테스트 제목입니다"));
        assert!(title_matches(
            "테스트 제목입니다 - 길어서 잘린 뒷부분",
            "테스트 제목입니다"
        ));
    }

    #[test]
    fn escape_html_escapes_special_chars() {
        assert_eq!(
            escape_html(r#"A & B <tag> "quote""#),
            "A &amp; B &lt;tag&gt; &quot;quote&quot;"
        );
    }

    #[test]
    fn extract_naver_blog_id_handles_path_and_query() {
        assert_eq!(
            extract_naver_blog_id("https://blog.naver.com/myblogid/postwrite").as_deref(),
            Some("myblogid")
        );
        assert_eq!(
            extract_naver_blog_id("https://blog.naver.com/PostWriteForm.naver?blogId=hello_123")
                .as_deref(),
            Some("hello_123")
        );
        assert_eq!(
            extract_naver_blog_id("https://blog.naver.com/GoBlogWrite.naver"),
            None
        );
        assert_eq!(
            extract_naver_blog_id("https://nid.naver.com/nidlogin.login"),
            None
        );
    }

    #[test]
    fn canonicalize_naver_post_url_handles_permalink_and_postview_and_rejects_editor() {
        assert_eq!(
            canonicalize_naver_post_url("https://blog.naver.com/myid/223456789?from=post")
                .as_deref(),
            Some("https://blog.naver.com/myid/223456789")
        );
        assert_eq!(
            canonicalize_naver_post_url(
                "https://blog.naver.com/PostView.naver?blogId=myid&logNo=223456789&redirect=Dlog"
            )
            .as_deref(),
            Some("https://blog.naver.com/myid/223456789")
        );
        assert_eq!(
            canonicalize_naver_post_url("https://blog.naver.com/myid/postwrite"),
            None
        );
        assert_eq!(
            canonicalize_naver_post_url("https://blog.naver.com/myid"),
            None
        );
    }
}

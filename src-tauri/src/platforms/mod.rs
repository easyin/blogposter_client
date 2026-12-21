pub mod naver;
pub mod sns;
pub mod tistory;
pub mod video_sns;

use crate::cdp::{self, CdpSession};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Post {
    pub title: String,
    pub html: String,
    pub images: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Buddy,
    MutualBuddy,
    Private,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PublishMode {
    Draft,
    Publish,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishOptions {
    pub mode: PublishMode,
    pub category: Option<String>,
    pub visibility: Visibility,
    #[serde(default)]
    pub blog_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublishResult {
    pub url: Option<String>,
    pub message: String,
    pub images_uploaded: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlatformBlog {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlatformAuthStatus {
    pub logged_in: bool,
    pub account: Option<String>,
    pub blogs: Vec<PlatformBlog>,
}

impl PlatformAuthStatus {
    pub fn logged_out() -> Self {
        Self {
            logged_in: false,
            account: None,
            blogs: Vec::new(),
        }
    }
}

pub type ProgressFn = Box<dyn Fn(&str) + Send + Sync>;

pub trait BlogPlatform: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn login_url(&self) -> &'static str;

    fn check_login<'a>(
        &'a self,
        port: u16,
    ) -> Pin<Box<dyn Future<Output = Result<PlatformAuthStatus, String>> + Send + 'a>>;

    fn publish<'a>(
        &'a self,
        port: u16,
        post: &'a Post,
        options: &'a PublishOptions,
        on_progress: &'a ProgressFn,
    ) -> Pin<Box<dyn Future<Output = Result<PublishResult, String>> + Send + 'a>>;
}

pub fn get_platform(id: &str) -> Option<Box<dyn BlogPlatform>> {
    match id {
        "naver" => Some(Box::new(naver::NaverBlogPlatform)),
        "tistory" => Some(Box::new(tistory::TistoryPlatform)),
        "instagram" => Some(Box::new(sns::InstagramPlatform)),
        "facebook" => Some(Box::new(sns::FacebookPlatform)),
        "threads" => Some(Box::new(sns::ThreadsPlatform)),
        "youtube" => Some(Box::new(video_sns::YouTubePlatform)),
        "tiktok" => Some(Box::new(video_sns::TikTokPlatform)),
        "naver_tv" => Some(Box::new(video_sns::NaverTvPlatform)),
        _ => None,
    }
}

/// Renders a full HTML document in a temporary browser tab, copies its formatted content
/// to the OS clipboard, and closes the temporary tab.
pub(crate) async fn copy_rendered_html_doc(port: u16, html_doc: &str) -> Result<(), String> {
    let render_path = std::env::temp_dir().join("blogposter_render.html");
    std::fs::write(&render_path, html_doc)
        .map_err(|e| format!("임시 HTML 렌더링 파일 생성 실패: {}", e))?;

    let file_url = Url::from_file_path(&render_path)
        .map_err(|_| "임시 HTML 파일 경로를 file:// URL로 변환하지 못했습니다.".to_string())?;

    let tab = cdp::new_tab(port, file_url.as_str()).await?;
    let tab_id = tab.id.clone();

    let copy_res = async {
        cdp::activate_tab(port, &tab_id).await?;
        let ws_url = tab
            .web_socket_debugger_url
            .ok_or_else(|| "렌더링 탭 WebSocket URL이 없습니다.".to_string())?;
        let mut render_cdp = CdpSession::connect(&ws_url).await?;

        for _ in 0..20 {
            if let Ok(v) = render_cdp
                .eval("document.readyState === 'complete'", None)
                .await
            {
                if v.as_bool() == Some(true) {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        let _ = render_cdp
            .eval(
                r#"(() => {
                    document.body.focus();
                    const range = document.createRange();
                    range.selectNodeContents(document.body);
                    const sel = window.getSelection();
                    sel.removeAllRanges();
                    sel.addRange(range);
                    return true;
                })()"#,
                None,
            )
            .await;
        render_cdp.select_all().await?;
        tokio::time::sleep(Duration::from_millis(120)).await;
        render_cdp.copy().await?;
        tokio::time::sleep(Duration::from_millis(300)).await;
        Ok(())
    }
    .await;

    let _ = cdp::close_tab(port, &tab_id).await;
    let _ = std::fs::remove_file(&render_path);
    copy_res
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BodySegment {
    Html(String),
    Image(usize),
}

fn is_blank_separator_or_space(s: &str) -> bool {
    let mut i = 0;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let rest = &s[i..];
        let lower = rest.to_ascii_lowercase();
        if lower.starts_with("&nbsp;") {
            i += 6;
            continue;
        }
        if lower.starts_with("<br") {
            if let Some(gt) = rest.find('>') {
                i += gt + 1;
                continue;
            }
        }
        return false;
    }
    true
}

fn is_meaningful_html_chunk(chunk: &str) -> bool {
    let lower = chunk.to_ascii_lowercase();
    if lower.contains("<hr") || lower.contains("<img") {
        return true;
    }
    let mut text = String::new();
    let mut in_tag = false;
    for ch in chunk.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }
    let cleaned = text.replace("&nbsp;", " ").replace('\u{00A0}', " ");
    !cleaned.trim().is_empty()
}

fn expand_sole_wrapper_span(html: &str, lower: &str, marker_start: usize, marker_end: usize) -> (usize, usize) {
    let before = &lower[..marker_start];
    if let Some(open_lt) = before.rfind('<') {
        if let Some(rel_gt) = before[open_lt..].find('>') {
            let open_gt = open_lt + rel_gt;
            let between_open_and_marker = &before[open_gt + 1..];
            let tag_inner = before[open_lt + 1..open_gt].trim();
            let tag_name = tag_inner.split_whitespace().next().unwrap_or("");
            if (tag_name == "p" || tag_name == "div")
                && is_blank_separator_or_space(between_open_and_marker)
            {
                let close_tag = format!("</{}>", tag_name);
                let after = &lower[marker_end..];
                if let Some(close_rel) = after.find(&close_tag) {
                    if is_blank_separator_or_space(&after[..close_rel]) {
                        let span_end = marker_end + close_rel + close_tag.len();
                        if span_end <= html.len() {
                            return (open_lt, span_end);
                        }
                    }
                }
            }
        }
    }
    (marker_start, marker_end)
}

/// Splits body HTML on `[[IMG:n]]` / `[[imgn]]` placeholders (case-insensitive)
/// into alternating HTML chunks and image indices, dropping duplicate or
/// out-of-range markers and appending any unreferenced images at the end.
pub(crate) fn split_html_with_images(html: &str, image_count: usize) -> Vec<BodySegment> {
    let lower = html.to_ascii_lowercase();
    let mut segments = Vec::new();
    let mut seen = vec![false; image_count];
    let mut cursor = 0usize;
    let mut pos = 0usize;

    while let Some(rel) = lower[pos..].find("[[img") {
        let marker_start = pos + rel;
        let mut scan = marker_start + 5;
        let bytes = lower.as_bytes();

        while scan < bytes.len() && bytes[scan].is_ascii_whitespace() {
            scan += 1;
        }
        if scan < bytes.len() && bytes[scan] == b':' {
            scan += 1;
            while scan < bytes.len() && bytes[scan].is_ascii_whitespace() {
                scan += 1;
            }
        }

        let digit_start = scan;
        while scan < bytes.len() && bytes[scan].is_ascii_digit() {
            scan += 1;
        }
        if scan == digit_start {
            pos = marker_start + 5;
            continue;
        }

        let idx_res = lower[digit_start..scan].parse::<usize>();
        while scan < bytes.len() && bytes[scan].is_ascii_whitespace() {
            scan += 1;
        }
        if scan + 1 >= bytes.len() || &bytes[scan..scan + 2] != b"]]" {
            pos = marker_start + 5;
            continue;
        }
        let marker_end = scan + 2;

        let (span_start, span_end) =
            expand_sole_wrapper_span(html, &lower, marker_start, marker_end);

        if span_start > cursor {
            let chunk = &html[cursor..span_start];
            if is_meaningful_html_chunk(chunk) {
                segments.push(BodySegment::Html(chunk.to_string()));
            }
        }

        if let Ok(idx) = idx_res {
            if idx < image_count && !seen[idx] {
                seen[idx] = true;
                segments.push(BodySegment::Image(idx));
            }
        }

        cursor = span_end;
        pos = span_end;
    }

    if cursor < html.len() {
        let tail = &html[cursor..];
        if is_meaningful_html_chunk(tail) {
            segments.push(BodySegment::Html(tail.to_string()));
        }
    }

    for (idx, used) in seen.into_iter().enumerate() {
        if !used {
            segments.push(BodySegment::Image(idx));
        }
    }

    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_html_with_images_interleaves_chunks_and_images_in_order() {
        let html = "<p>도입부</p><p>[[IMG:0]]</p><h2>중간 제목</h2><p>[[IMG:1]]</p><p>마무리</p>";
        let got = split_html_with_images(html, 2);
        assert_eq!(
            got,
            vec![
                BodySegment::Html("<p>도입부</p>".into()),
                BodySegment::Image(0),
                BodySegment::Html("<h2>중간 제목</h2>".into()),
                BodySegment::Image(1),
                BodySegment::Html("<p>마무리</p>".into()),
            ]
        );
    }

    #[test]
    fn split_html_with_images_handles_variants_unused_and_out_of_range() {
        let html = "<div> [[img0]] </div><p>본문</p><p>[[IMG:0]]</p><p>[[IMG:9]]</p><hr>";
        let got = split_html_with_images(html, 2);
        assert_eq!(
            got,
            vec![
                BodySegment::Image(0),
                BodySegment::Html("<p>본문</p>".into()),
                BodySegment::Html("<hr>".into()),
                BodySegment::Image(1),
            ]
        );
    }
}

use crate::env_check;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Cursor;
use std::net::IpAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MIN_WIDTH: u32 = 360;
const MIN_HEIGHT: u32 = 240;
const MIN_ASPECT_RATIO: f64 = 0.35;
const MAX_ASPECT_RATIO: f64 = 3.2;
const MAX_SAVED_DIMENSION: u32 = 1600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FetchedImage {
    pub path: String,
    pub title: String,
    pub image_url: String,
    pub source_url: Option<String>,
    pub width: u32,
    pub height: u32,
    pub thumb_data_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageCandidate {
    pub title: String,
    pub image_url: String,
    pub fallback_url: Option<String>,
    pub source_url: Option<String>,
}

const BLOCKED_DOMAINS: &[&str] = &[
    "shutterstock.com",
    "gettyimages.com",
    "istockphoto.com",
    "dreamstime.com",
    "alamy.com",
    "123rf.com",
    "depositphotos.com",
    "youtube.com",
    "youtu.be",
    "ytimg.com",
    "youtube-nocookie.com",
    "ggpht.com",
];

fn is_youtube_host(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    ["youtube.com", "youtu.be", "ytimg.com", "youtube-nocookie.com", "ggpht.com"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{}", d)))
}

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || oct[0] == 0
                || (oct[0] == 100 && (oct[1] & 0b1100_0000) == 64) // CGNAT 100.64.0.0/10
        }
        IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || (seg0 & 0xfe00) == 0xfc00 // fc00::/7 unique local
                || (seg0 & 0xffc0) == 0xfe80 // fe80::/10 link-local
        }
    }
}

pub fn is_safe_public_image_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if host_lower.is_empty()
        || host_lower == "localhost"
        || host_lower.ends_with(".local")
        || host_lower.ends_with(".internal")
        || host_lower.ends_with(".localhost")
    {
        return false;
    }

    if let Ok(ip) = host_lower.parse::<IpAddr>() {
        if is_disallowed_ip(ip) {
            return false;
        }
    }

    for blocked in BLOCKED_DOMAINS {
        if host_lower == *blocked || host_lower.ends_with(&format!(".{}", blocked)) {
            return false;
        }
    }

    true
}

fn unescape_html_entities(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

pub fn parse_bing_image_candidates(html: &str) -> Vec<ImageCandidate> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for marker in ["m=\"", "m='"] {
        let quote = marker.chars().last().unwrap_or('"');
        let mut rest = html;
        while let Some(idx) = rest.find(marker) {
            let after = &rest[idx + marker.len()..];
            let Some(end) = after.find(quote) else {
                break;
            };
            let raw_attr = &after[..end];
            rest = &after[end + 1..];

            if !raw_attr.contains("murl") {
                continue;
            }
            let unescaped = unescape_html_entities(raw_attr);
            let Ok(val) = serde_json::from_str::<Value>(&unescaped) else {
                continue;
            };
            let Some(murl) = val.get("murl").and_then(Value::as_str).map(str::trim) else {
                continue;
            };
            let raw_source = val.get("purl").and_then(Value::as_str).map(str::trim);
            if raw_source.is_some_and(is_youtube_host) {
                continue;
            }
            if !is_safe_public_image_url(murl) || !seen.insert(murl.to_string()) {
                continue;
            }
            let fallback_url = val
                .get("turl")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|u| is_safe_public_image_url(u))
                .map(str::to_string);
            let source_url = raw_source
                .filter(|u| is_safe_public_image_url(u))
                .map(str::to_string);
            let title = val
                .get("t")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .unwrap_or("웹 검색 이미지")
                .to_string();

            out.push(ImageCandidate {
                title,
                image_url: murl.to_string(),
                fallback_url,
                source_url,
            });
        }
    }

    out
}

pub fn parse_wikimedia_candidates(json: &Value) -> Vec<ImageCandidate> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let Some(pages) = json.pointer("/query/pages").and_then(Value::as_object) else {
        return out;
    };

    for page in pages.values() {
        let Some(info) = page
            .get("imageinfo")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
        else {
            continue;
        };

        let mime = info
            .get("mime")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(mime.as_str(), "image/jpeg" | "image/png" | "image/webp") {
            continue;
        }

        let width = info.get("width").and_then(Value::as_u64).unwrap_or(0);
        if width > 0 && width < 300 {
            continue;
        }

        let primary = info
            .get("thumburl")
            .and_then(Value::as_str)
            .or_else(|| info.get("url").and_then(Value::as_str))
            .map(str::trim)
            .unwrap_or("");
        if !is_safe_public_image_url(primary) || !seen.insert(primary.to_string()) {
            continue;
        }

        let fallback = info
            .get("url")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| *u != primary && is_safe_public_image_url(u))
            .map(str::to_string);
        let source_url = info
            .get("descriptionurl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|u| is_safe_public_image_url(u))
            .map(str::to_string);
        let raw_title = page
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("Wikimedia Commons");
        let clean_title = raw_title
            .strip_prefix("File:")
            .unwrap_or(raw_title)
            .trim()
            .to_string();

        out.push(ImageCandidate {
            title: clean_title,
            image_url: primary.to_string(),
            fallback_url: fallback,
            source_url,
        });
    }

    out
}

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn build_thumb_data_url(img: &DynamicImage) -> Option<String> {
    let thumb = img.resize(160, 120, FilterType::Triangle).to_rgb8();
    let mut buf = Vec::new();
    DynamicImage::ImageRgb8(thumb)
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
        .ok()?;
    Some(format!("data:image/jpeg;base64,{}", encode_base64(&buf)))
}

const STOPWORDS: &[&str] = &[
    "블로그", "추천", "정리", "후기", "방법", "정보", "포스팅", "이야기", "관련", "사진", "이미지",
    "the", "and", "for", "with", "how", "best", "top", "guide", "review",
];

const JUNK_KEYWORDS: &[&str] = &[
    "logo", "icon", "favicon", "banner", "button", "avatar", "profile", "qrcode", "qr-code",
    "watermark", "clipart", "template", "placeholder", "sprite", "로고", "아이콘", "배너",
    "워터마크", "광고", "프로필",
];

pub fn extract_query_tokens(query: &str) -> Vec<String> {
    let mut all_tokens = Vec::new();
    let mut filtered = Vec::new();
    let mut seen_all = HashSet::new();
    let mut seen_filtered = HashSet::new();

    for raw in query.split(|c: char| !c.is_alphanumeric()) {
        let tok = raw.to_ascii_lowercase();
        if tok.chars().count() < 2 {
            continue;
        }
        if seen_all.insert(tok.clone()) {
            all_tokens.push(tok.clone());
        }
        if !STOPWORDS.contains(&tok.as_str()) && seen_filtered.insert(tok.clone()) {
            filtered.push(tok);
        }
    }

    if !filtered.is_empty() {
        return filtered;
    }
    if !all_tokens.is_empty() {
        return all_tokens;
    }
    let fallback = query.trim().to_ascii_lowercase();
    if fallback.is_empty() {
        Vec::new()
    } else {
        vec![fallback]
    }
}

pub fn score_image_candidate(tokens: &[String], cand: &ImageCandidate) -> i32 {
    let title_lower = cand.title.to_ascii_lowercase();
    let img_url_lower = cand.image_url.to_ascii_lowercase();
    let src_url_lower = cand
        .source_url
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut score = 0i32;
    let mut title_hits = 0i32;
    let mut any_hits = 0i32;

    for tok in tokens {
        let in_title = title_lower.contains(tok.as_str());
        let in_url = img_url_lower.contains(tok.as_str()) || src_url_lower.contains(tok.as_str());
        if in_title {
            score += 12;
            title_hits += 1;
        }
        if in_url {
            score += 5;
        }
        if in_title || in_url {
            any_hits += 1;
        }
    }

    if title_hits >= 2 {
        score += 15;
    }
    if !tokens.is_empty() && any_hits == 0 {
        score -= 10;
    }

    for junk in JUNK_KEYWORDS {
        if title_lower.contains(junk) || img_url_lower.contains(junk) {
            score -= 25;
        }
    }

    if cand.title == "웹 검색 이미지" {
        score -= 8;
    }

    score
}

async fn download_valid_image(
    client: &reqwest::Client,
    url: &str,
) -> Option<(DynamicImage, u32, u32)> {
    if !is_safe_public_image_url(url) {
        return None;
    }
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() || !is_safe_public_image_url(resp.url().as_str()) {
        return None;
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_IMAGE_BYTES {
            return None;
        }
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let decoded = image::load_from_memory(&bytes).ok()?;
    let (w, h) = decoded.dimensions();
    if w < MIN_WIDTH || h < MIN_HEIGHT {
        return None;
    }
    let ratio = w as f64 / h as f64;
    if ratio < MIN_ASPECT_RATIO || ratio > MAX_ASPECT_RATIO {
        return None;
    }
    Some((decoded, w, h))
}

pub fn save_normalized_image(
    img: DynamicImage,
    dest: &std::path::Path,
) -> Result<(u32, u32, String), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("이미지 저장 폴더 생성 실패: {}", e))?;
    }
    let (w, h) = img.dimensions();
    let normalized = if w > MAX_SAVED_DIMENSION || h > MAX_SAVED_DIMENSION {
        img.resize(MAX_SAVED_DIMENSION, MAX_SAVED_DIMENSION, FilterType::Lanczos3)
    } else {
        img
    };
    let (final_w, final_h) = normalized.dimensions();
    let rgb = DynamicImage::ImageRgb8(normalized.to_rgb8());
    rgb.save_with_format(dest, ImageFormat::Jpeg)
        .map_err(|e| format!("수집 이미지 저장 실패: {}", e))?;

    let thumb_data_url = build_thumb_data_url(&rgb).unwrap_or_default();
    Ok((final_w, final_h, thumb_data_url))
}

pub async fn fetch_web_images(query: &str, count: usize) -> Result<Vec<FetchedImage>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("INVALID_INPUT|이미지를 찾을 주제 또는 검색어를 입력해 주세요.".to_string());
    }
    let limit = count.clamp(1, 20);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("NETWORK_ERROR|HTTP 클라이언트 초기화 실패.|{}", e))?;

    let mut candidates: Vec<ImageCandidate> = Vec::new();
    let mut seen_urls = HashSet::new();

    for first_offset in ["1", "36"] {
        if first_offset == "36" && candidates.len() >= limit * 4 {
            break;
        }
        if let Ok(mut bing_url) = Url::parse("https://www.bing.com/images/search") {
            bing_url
                .query_pairs_mut()
                .append_pair("q", trimmed)
                .append_pair("form", "HDRSC2")
                .append_pair("first", first_offset)
                .append_pair("safesearch", "moderate");

            if let Ok(resp) = client
                .get(bing_url)
                .header("Accept-Language", "ko-KR,ko;q=0.9,en-US;q=0.8,en;q=0.7")
                .send()
                .await
            {
                if let Ok(html) = resp.text().await {
                    for cand in parse_bing_image_candidates(&html) {
                        if seen_urls.insert(cand.image_url.clone()) {
                            candidates.push(cand);
                        }
                    }
                }
            }
        }
    }

    if candidates.len() < limit * 3 {
        let gsr_limit = (limit * 3).clamp(12, 30).to_string();
        if let Ok(mut wiki_url) = Url::parse("https://commons.wikimedia.org/w/api.php") {
            wiki_url
                .query_pairs_mut()
                .append_pair("action", "query")
                .append_pair("generator", "search")
                .append_pair("gsrnamespace", "6")
                .append_pair("gsrsearch", trimmed)
                .append_pair("gsrlimit", &gsr_limit)
                .append_pair("prop", "imageinfo")
                .append_pair("iiprop", "url|mime|size")
                .append_pair("iiurlwidth", "1200")
                .append_pair("format", "json");

            if let Ok(resp) = client.get(wiki_url).send().await {
                if let Ok(json) = resp.json::<Value>().await {
                    for cand in parse_wikimedia_candidates(&json) {
                        if seen_urls.insert(cand.image_url.clone()) {
                            candidates.push(cand);
                        }
                    }
                }
            }
        }
    }

    let tokens = extract_query_tokens(trimmed);
    let mut scored: Vec<(i32, usize, ImageCandidate)> = candidates
        .into_iter()
        .enumerate()
        .map(|(orig_idx, cand)| (score_image_candidate(&tokens, &cand), orig_idx, cand))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let non_junk_count = scored.iter().filter(|(s, _, _)| *s > -25).count();
    let ordered_candidates: Vec<ImageCandidate> = if non_junk_count >= limit {
        scored
            .into_iter()
            .filter(|(s, _, _)| *s > -25)
            .map(|(_, _, c)| c)
            .collect()
    } else {
        scored.into_iter().map(|(_, _, c)| c).collect()
    };

    let save_dir = env_check::fetched_images_dir();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let max_attempts = ordered_candidates.len().min((limit * 6).max(24));
    let mut results = Vec::new();
    for cand in ordered_candidates.into_iter().take(max_attempts) {
        if results.len() >= limit {
            break;
        }
        let downloaded = match download_valid_image(&client, &cand.image_url).await {
            Some(v) => Some((v, cand.image_url.clone())),
            None => match cand.fallback_url.as_deref() {
                Some(fb) => download_valid_image(&client, fb)
                    .await
                    .map(|v| (v, fb.to_string())),
                None => None,
            },
        };
        let Some(((img, _, _), used_url)) = downloaded else {
            continue;
        };

        let dest = save_dir.join(format!("img_{}_{}.jpg", stamp, results.len()));
        if let Ok((width, height, thumb_data_url)) = save_normalized_image(img, &dest) {
            results.push(FetchedImage {
                path: dest.to_string_lossy().to_string(),
                title: cand.title,
                image_url: used_url,
                source_url: cand.source_url,
                width,
                height,
                thumb_data_url,
            });
        }
    }

    if results.is_empty() {
        return Err(
            "IMAGE_FETCH_EMPTY|관련 외부 이미지를 찾지 못했습니다. 주제를 조금 다르게 입력하거나 직접 이미지를 추가해 주세요."
                .to_string(),
        );
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_safe_public_image_url_blocks_private_and_watermarked_hosts() {
        assert!(is_safe_public_image_url("https://images.unsplash.com/photo-1.jpg"));
        assert!(is_safe_public_image_url("http://upload.wikimedia.org/a.png"));
        assert!(!is_safe_public_image_url("file:///etc/passwd"));
        assert!(!is_safe_public_image_url("http://localhost:8080/a.jpg"));
        assert!(!is_safe_public_image_url("http://127.0.0.1/a.jpg"));
        assert!(!is_safe_public_image_url("http://192.168.0.10/a.jpg"));
        assert!(!is_safe_public_image_url("http://10.0.0.5/a.jpg"));
        assert!(!is_safe_public_image_url("http://169.254.169.254/latest"));
        assert!(!is_safe_public_image_url("https://image.shutterstock.com/sample.jpg"));
        assert!(!is_safe_public_image_url("https://media.gettyimages.com/sample.jpg"));
        assert!(!is_safe_public_image_url("https://i.ytimg.com/vi/abc123/maxresdefault.jpg"));
        assert!(!is_safe_public_image_url("https://www.youtube.com/watch?v=abc123"));
        assert!(!is_safe_public_image_url("https://youtu.be/abc123"));
    }

    #[test]
    fn parse_bing_image_candidates_extracts_and_dedups() {
        let html = r#"
            <a class="iusc" m="{&quot;murl&quot;:&quot;https://example.com/macbook.jpg&quot;,&quot;turl&quot;:&quot;https://tse1.mm.bing.net/th?id=1&quot;,&quot;purl&quot;:&quot;https://example.com/post&quot;,&quot;t&quot;:&quot;MacBook Setup&quot;}"></a>
            <a class="iusc" m="{&quot;murl&quot;:&quot;https://example.com/macbook.jpg&quot;,&quot;t&quot;:&quot;Duplicate&quot;}"></a>
            <a class="iusc" m="{&quot;murl&quot;:&quot;https://www.shutterstock.com/watermarked.jpg&quot;,&quot;t&quot;:&quot;Blocked&quot;}"></a>
            <a class="iusc" m="{&quot;murl&quot;:&quot;https://cdn.other.com/thumb.jpg&quot;,&quot;purl&quot;:&quot;https://www.youtube.com/watch?v=xyz&quot;,&quot;t&quot;:&quot;YouTube Source&quot;}"></a>
        "#;
        let list = parse_bing_image_candidates(html);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].image_url, "https://example.com/macbook.jpg");
        assert_eq!(
            list[0].fallback_url.as_deref(),
            Some("https://tse1.mm.bing.net/th?id=1")
        );
        assert_eq!(list[0].source_url.as_deref(), Some("https://example.com/post"));
        assert_eq!(list[0].title, "MacBook Setup");
    }

    #[test]
    fn parse_wikimedia_candidates_filters_valid_images() {
        let json = serde_json::json!({
            "query": {
                "pages": {
                    "1": {
                        "title": "File:Tiny.png",
                        "imageinfo": [{
                            "mime": "image/png",
                            "width": 120,
                            "url": "https://upload.wikimedia.org/tiny.png"
                        }]
                    },
                    "2": {
                        "title": "File:Vector.svg",
                        "imageinfo": [{
                            "mime": "image/svg+xml",
                            "width": 800,
                            "url": "https://upload.wikimedia.org/vector.svg"
                        }]
                    },
                    "3": {
                        "title": "File:MacBook Air desk.jpg",
                        "imageinfo": [{
                            "mime": "image/jpeg",
                            "width": 1200,
                            "thumburl": "https://upload.wikimedia.org/thumb/mac.jpg",
                            "url": "https://upload.wikimedia.org/mac.jpg",
                            "descriptionurl": "https://commons.wikimedia.org/wiki/File:MacBook_Air_desk.jpg"
                        }]
                    }
                }
            }
        });
        let list = parse_wikimedia_candidates(&json);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "MacBook Air desk.jpg");
        assert_eq!(list[0].image_url, "https://upload.wikimedia.org/thumb/mac.jpg");
        assert_eq!(
            list[0].fallback_url.as_deref(),
            Some("https://upload.wikimedia.org/mac.jpg")
        );
    }

    #[test]
    fn base64_and_thumbnail_generation_work() {
        assert_eq!(encode_base64(b"hi!"), "aGkh");
        let img = DynamicImage::new_rgb8(400, 300);
        let data_url = build_thumb_data_url(&img).expect("thumb data url");
        assert!(data_url.starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn relevance_scoring_ranks_matching_photos_above_banners_and_unrelated() {
        let tokens = extract_query_tokens("맥북 에어 M4 카페 사용 후기");
        assert_eq!(tokens, vec!["맥북", "에어", "m4", "카페", "사용"]);

        let good_photo = ImageCandidate {
            title: "맥북 에어 M4 카페 작업 사진".to_string(),
            image_url: "https://example.com/photos/macbook-cafe.jpg".to_string(),
            fallback_url: None,
            source_url: Some("https://example.com/review".to_string()),
        };
        let unrelated = ImageCandidate {
            title: "봄꽃 공원 풍경".to_string(),
            image_url: "https://example.com/flower.jpg".to_string(),
            fallback_url: None,
            source_url: None,
        };
        let banner_logo = ImageCandidate {
            title: "맥북 이벤트 배너 로고".to_string(),
            image_url: "https://example.com/banner-logo.png".to_string(),
            fallback_url: None,
            source_url: None,
        };

        let s_good = score_image_candidate(&tokens, &good_photo);
        let s_unrelated = score_image_candidate(&tokens, &unrelated);
        let s_banner = score_image_candidate(&tokens, &banner_logo);

        assert!(s_good > s_unrelated, "good={} should beat unrelated={}", s_good, s_unrelated);
        assert!(s_good > s_banner, "good={} should beat banner={}", s_good, s_banner);
        assert!(s_banner <= -25, "junk banner score={} should hit junk threshold", s_banner);
    }
}

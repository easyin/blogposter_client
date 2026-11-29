use crate::env_check::{build_agy_tokio_command, strip_ansi};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateRequest {
    pub topic: String,
    pub instructions: Option<String>,
    pub image_paths: Vec<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPost {
    pub title: String,
    pub html: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

pub fn build_prompt(req: &GenerateRequest) -> String {
    let mut prompt = String::new();
    prompt.push_str(
        "당신은 네이버 블로그에 올릴 읽기 좋고 자연스러운 한국어 블로그 글을 작성하는 에디터입니다.\n",
    );
    prompt.push_str(&format!("주제: {}\n", req.topic.trim()));

    if let Some(inst) = req.instructions.as_deref().map(str::trim) {
        if !inst.is_empty() {
            prompt.push_str(&format!("추가 요청사항: {}\n", inst));
        }
    }

    if !req.image_paths.is_empty() {
        prompt.push_str("\n첨부 이미지 목록 (본문 흐름에 맞는 위치에 배치):\n");
        for (idx, p) in req.image_paths.iter().enumerate() {
            let name = Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(p);
            prompt.push_str(&format!("- 이미지 {}: {} -> <p>[[IMG:{}]]</p>\n", idx, name, idx));
        }
        prompt.push_str(
            "위 이미지 플레이스홀더(<p>[[IMG:번호]]</p>)를 각각 독립된 문단으로 1회씩 본문 HTML에 포함하세요.\n",
        );
    }

    prompt.push_str(
        r#"
중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 절대 호출하지 말고 보유한 지식으로 즉시 블로그 글 JSON만 작성하세요.

출력 형식 규칙 (매우 중요):
1. 반드시 아래 JSON 스키마에 맞는 단일 JSON 객체만 출력하세요. 앞뒤 인사말이나 설명 문장을 절대 붙이지 마세요.
   {"title": "블로그 제목", "html": "<h2>...</h2><p>...</p>", "tags": ["태그1", "태그2"]}
2. html 필드에는 <html>, <head>, <body>, <h1> 태그를 넣지 마세요.
3. html 본문은 <h2>, <h3>, <p>, <ul>, <li>, <blockquote>, <strong>, <hr> 태그만 사용하고, 가독성을 위해 2~3문장마다 <p>...</p> 문단을 나누세요.
4. tags는 본문과 어울리는 한국어 키워드 5~10개 배열로 작성하세요 (# 기호 제외).
"#,
    );

    prompt
}

pub async fn generate_with_cli(
    agy_path: &str,
    req: &GenerateRequest,
) -> Result<GeneratedPost, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|글 주제를 입력해 주세요.".to_string());
    }

    let prompt = build_prompt(req);
    let mut cmd = build_agy_tokio_command(agy_path);
    cmd.args([
        "-p",
        &prompt,
        "--effort",
        "low",
        "--output-format",
        "json",
        "--disable-slash-commands",
        "--print-timeout",
        "90s",
    ])
    .current_dir(std::env::temp_dir())
    .env("CI", "true")
    .env("NO_BROWSER", "true")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    if let Some(model) = req.model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        cmd.args(["--model", model]);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("AI_ERROR|Antigravity CLI (agy) 실행에 실패했습니다.|{}", e))?;

    let output = tokio::time::timeout(Duration::from_secs(100), child.wait_with_output())
        .await
        .map_err(|_| {
            "TIMEOUT|글 생성 응답 시간이 초과되었습니다 (100초). 모델명을 `gemini-3.8-flash-low`로 선택하거나 잠시 후 다시 시도해 주세요."
                .to_string()
        })?
        .map_err(|e| format!("AI_ERROR|Antigravity CLI 실행 중 오류가 발생했습니다.|{}", e))?;

    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    if !output.status.success() {
        return Err(classify_cli_failure(
            output.status.code(),
            &stdout,
            &stderr,
        ));
    }

    parse_gemini_output(&stdout)
}

pub fn classify_cli_failure(code: Option<i32>, stdout: &str, stderr: &str) -> String {
    let detail = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let lower = format!("{}\n{}", stderr, stdout).to_ascii_lowercase();

    if code == Some(41)
        || lower.contains("manual authorization is required")
        || lower.contains("opening authentication page")
        || lower.contains("not authenticated")
        || lower.contains("please login")
        || lower.contains("sign in")
        || lower.contains("unauthorized")
        || lower.contains("log in")
    {
        return format!(
            "AI_AUTH_REQUIRED|Antigravity CLI 로그인이 필요하거나 세션이 만료되었습니다. 'Antigravity CLI 로그인' 버튼을 눌러 Google 로그인을 완료한 뒤 다시 시도해 주세요.|{}",
            detail
        );
    }

    if lower.contains("429")
        || lower.contains("resource_exhausted")
        || lower.contains("quota")
        || lower.contains("rate limit")
    {
        return format!(
            "QUOTA_EXCEEDED|AI 모델 사용량 한도(Quota)에 도달했습니다. 잠시 후 다시 시도하거나 다른 모델명을 지정해 보세요.|{}",
            detail
        );
    }

    if lower.contains("enotfound")
        || lower.contains("econnrefused")
        || lower.contains("etimedout")
        || lower.contains("fetch failed")
        || lower.contains("network")
    {
        return format!(
            "NETWORK_ERROR|네트워크 연결 오류로 AI 서버에 접속하지 못했습니다. 인터넷 연결 상태를 확인해 주세요.|{}",
            detail
        );
    }

    format!(
        "AI_ERROR|Antigravity CLI 실행 중 오류가 발생했습니다 (종료코드 {:?}).|{}",
        code, detail
    )
}

pub fn parse_gemini_output(raw: &str) -> Result<GeneratedPost, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("PARSE_ERROR|Antigravity CLI 응답이 비어 있습니다. 다시 시도해 주세요.".to_string());
    }

    let json_slice = extract_json_object(trimmed).ok_or_else(|| {
        let snippet: String = trimmed.chars().take(300).collect();
        format!(
            "PARSE_ERROR|AI 응답에서 JSON 형식을 찾지 못했습니다. 다시 생성 버튼을 눌러 재시도해 주세요.|{}",
            snippet
        )
    })?;

    // `agy --output-format json` returns `{ "status": "SUCCESS", "response": "..." }`.
    if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(json_slice) {
        if let Some(err) = env.error {
            return Err(classify_cli_failure(None, &err.to_string(), ""));
        }
        if env.status.as_deref() == Some("ERROR") && env.response.is_none() {
            return Err(classify_cli_failure(None, json_slice, ""));
        }
        if let Some(inner) = env.response {
            return parse_inner_post_json(&inner);
        }
    }

    parse_inner_post_json(json_slice)
}

fn parse_inner_post_json(text: &str) -> Result<GeneratedPost, String> {
    let stripped = strip_code_fences(text.trim());
    let json_slice = extract_json_object(stripped).ok_or_else(|| {
        let snippet: String = text.trim().chars().take(300).collect();
        format!(
            "PARSE_ERROR|생성된 글에서 본문 JSON을 파싱하지 못했습니다. 다시 시도해 주세요.|{}",
            snippet
        )
    })?;

    let mut post: GeneratedPost = serde_json::from_str(json_slice).map_err(|e| {
        let snippet: String = json_slice.chars().take(300).collect();
        format!(
            "PARSE_ERROR|생성된 글의 JSON 형식이 올바르지 않습니다. 다시 시도해 주세요.|{}: {}",
            e, snippet
        )
    })?;

    post.title = post.title.trim().to_string();
    post.html = post.html.trim().to_string();

    if post.title.is_empty() {
        return Err("PARSE_ERROR|생성된 글의 제목이 비어 있습니다. 다시 시도해 주세요.".to_string());
    }
    if post.html.is_empty() {
        return Err("PARSE_ERROR|생성된 글의 본문 HTML이 비어 있습니다. 다시 시도해 주세요.".to_string());
    }

    post.tags = normalize_tags(post.tags);
    Ok(post)
}

fn strip_code_fences(s: &str) -> &str {
    let trimmed = s.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let body = match after_open.find('\n') {
            Some(idx) => &after_open[idx + 1..],
            None => after_open,
        };
        if let Some(before_close) = body.trim_end().strip_suffix("```") {
            return before_close.trim();
        }
    }
    trimmed
}

fn extract_json_object(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end < start {
        return None;
    }
    Some(&s[start..=end])
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let cleaned = raw.trim().trim_start_matches('#').trim().to_string();
        if cleaned.is_empty() {
            continue;
        }
        if seen.insert(cleaned.clone()) {
            out.push(cleaned);
            if out.len() >= 30 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cli_envelope_with_code_fence_and_logs() {
        let raw = r##"Loaded cached credentials.
{
  "response": "```json\n{\"title\": \"테스트 제목\", \"html\": \"<h2>소제목</h2><p>본문</p>\", \"tags\": [\"#Rust\", \"블로그\", \"Rust\", \" \"]}\n```",
  "stats": {}
}"##;
        let post = parse_gemini_output(raw).expect("should parse envelope");
        assert_eq!(post.title, "테스트 제목");
        assert_eq!(post.html, "<h2>소제목</h2><p>본문</p>");
        assert_eq!(post.tags, vec!["Rust", "블로그"]);
    }

    #[test]
    fn parse_direct_json_and_reject_empty_title() {
        let valid = r#"{"title":"직접 응답","html":"<p>내용</p>","tags":["태그"]}"#;
        let post = parse_gemini_output(valid).expect("should parse direct json");
        assert_eq!(post.title, "직접 응답");

        let invalid = r#"{"response":"{\"title\":\"  \",\"html\":\"<p>내용</p>\",\"tags\":[]}"}"#;
        assert!(parse_gemini_output(invalid).is_err());
    }

    #[test]
    fn build_prompt_includes_image_placeholders() {
        let req = GenerateRequest {
            topic: "맥북 세팅".to_string(),
            instructions: Some("친근한 말투".to_string()),
            image_paths: vec!["/tmp/a.png".to_string(), "/tmp/b.jpg".to_string()],
            model: None,
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("[[IMG:0]]"));
        assert!(prompt.contains("[[IMG:1]]"));
        assert!(prompt.contains("친근한 말투"));
    }

    #[test]
    fn classify_cli_failure_maps_auth_and_quota() {
        let auth = classify_cli_failure(Some(41), "", "Manual authorization is required");
        assert!(auth.starts_with("AI_AUTH_REQUIRED|"));

        let quota = classify_cli_failure(Some(1), "", "Error 429 RESOURCE_EXHAUSTED");
        assert!(quota.starts_with("QUOTA_EXCEEDED|"));
    }

    #[tokio::test]
    #[ignore = "live LLM call via agy"]
    async fn live_generate_vayne_post_and_render_with_spacers() {
        let env = crate::env_check::check_environment();
        let agy_path = env.ai_cli.path.expect("agy installed");
        let req = GenerateRequest {
            topic: "증강칼바람 베인 개사기증강 추천".to_string(),
            instructions: Some("10대가 인터넷용어 많이 사용한 포스팅 ㄱ".to_string()),
            image_paths: vec![],
            model: Some("gemini-3.8-flash-low".to_string()),
        };
        let t0 = std::time::Instant::now();
        let post = generate_with_cli(&agy_path, &req)
            .await
            .expect("live generation should succeed");
        let elapsed = t0.elapsed();
        println!("Elapsed: {:.2}s", elapsed.as_secs_f64());
        println!("Title: {}", post.title);
        println!("Tags: {:?}", post.tags);
        let rendered = crate::platforms::naver::build_render_html(&post.html);
        let spacer_count = rendered.matches("<p>&#8203;</p>").count();
        println!("Spacer count: {}", spacer_count);
        assert!(!post.title.is_empty());
        assert!(!post.html.is_empty());
        assert!(spacer_count >= 1, "Expected <p>&#8203;</p> line breaks in rendered HTML");
    }
}

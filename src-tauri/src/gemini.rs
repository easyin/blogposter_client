use crate::env_check::{build_agy_tokio_command, strip_ansi, AiCliKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BusinessContextImage {
    pub index: usize,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BusinessContext {
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub ref_images: Vec<BusinessContextImage>,
    #[serde(default)]
    pub image_ref_mode: String,
}

pub const MAX_AUTO_BLOG_IMAGES: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateRequest {
    pub topic: String,
    pub instructions: Option<String>,
    pub image_paths: Vec<String>,
    pub model: Option<String>,
    #[serde(default)]
    pub auto_image_count: usize,
    #[serde(default)]
    pub auto_image_dynamic: bool,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub quality_directives: Vec<String>,
}

fn strip_html_visible_chars(html: &str) -> usize {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().count()
}

/// Returns `(min_count, target_count, max_count)` scaled to visible post length (~5–8 images at 2,000 chars).
pub fn compute_dynamic_blog_image_bounds(html: &str) -> (usize, usize, usize) {
    let chars = strip_html_visible_chars(html);
    match chars {
        0..=899 => (3, 3, 4),
        900..=1399 => (4, 4, 6),
        1400..=1799 => (5, 5, 7),
        1800..=2299 => (5, 6, 8),
        2300..=2799 => (6, 7, 9),
        2800..=3399 => (7, 8, 10),
        _ => (8, 9, MAX_AUTO_BLOG_IMAGES),
    }
}

pub fn resolve_effective_blog_image_count(
    html: &str,
    ai_prompt_count: usize,
    fixed_count: usize,
    dynamic: bool,
) -> usize {
    if !dynamic {
        return fixed_count.min(MAX_AUTO_BLOG_IMAGES);
    }
    let (min_c, target_c, max_c) = compute_dynamic_blog_image_bounds(html);
    if ai_prompt_count < min_c {
        target_c
    } else {
        ai_prompt_count.min(max_c)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImagePromptSpec {
    pub index: usize,
    pub prompt: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub ref_image_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPost {
    pub title: String,
    pub html: String,
    pub tags: Vec<String>,
    #[serde(default)]
    pub image_prompts: Vec<ImagePromptSpec>,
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

    if let Some(biz) = req.business_context.as_ref() {
        let name = biz.name.trim();
        if !name.is_empty() {
            prompt.push_str("\n[업체 기초자료]\n");
            prompt.push_str(&format!("- 업체명: {}\n", name));
            if !biz.category.trim().is_empty() {
                prompt.push_str(&format!("- 업종/소개: {}\n", biz.category.trim()));
            }
            if !biz.description.trim().is_empty() {
                prompt.push_str(&format!("- 상세 정보:\n{}\n", biz.description.trim()));
            }
            prompt.push_str(
                "위 업체 기초자료의 사실을 바탕으로 글을 자연스럽게 작성하되, 자료에 없는 가격·영업시간·주소 등은 지어내지 마세요.\n",
            );
        }
    }

    let directives: Vec<&str> = req
        .quality_directives
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if !directives.is_empty() {
        prompt.push_str("\n[이전 배포 게시물 품질 분석 기반 자동 개선 지침 — 반드시 반영]\n");
        for rule in directives {
            prompt.push_str(&format!("- {}\n", rule));
        }
        prompt.push_str(
            "위 개선 지침을 제목, 도입부, 본문 구성, 이미지 프롬프트, CTA에 자연스럽게 반영하세요.\n",
        );
    }

    let want_dynamic_images = req.image_paths.is_empty() && req.auto_image_dynamic;
    let want_auto_images =
        req.image_paths.is_empty() && (req.auto_image_dynamic || req.auto_image_count > 0);
    let biz_ref_images: &[BusinessContextImage] = req
        .business_context
        .as_ref()
        .map(|b| b.ref_images.as_slice())
        .unwrap_or(&[]);
    let image_ref_mode = req
        .business_context
        .as_ref()
        .map(|b| b.image_ref_mode.trim())
        .unwrap_or("auto");
    let use_biz_ref_images =
        want_auto_images && !biz_ref_images.is_empty() && image_ref_mode != "txt2img_only";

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
    } else if want_auto_images {
        if want_dynamic_images {
            prompt.push_str(
                "\n본문 이미지 자동 생성 설정 (글 길이 기반 동적 배치 — 시각 자료 풍부하게):\n\
                 - 본문 글자 수와 섹션 밀도에 맞춰 약 250~350자마다 1장꼴로 넉넉하게 배치하세요 (짧은 글 최소 3장, 약 2,000자 글은 **5~8장**, 장문은 최대 10~12장).\n\
                 - 각 이미지 위치(도입부 직후, 주요 <h2>/<h3> 소제목 섹션 사이, 핵심 포인트 직전 등)에 <p>[[IMG:0]]</p> 부터 <p>[[IMG:N-1]]</p> 까지 각각 독립된 문단으로 1회씩 배치하세요.\n\
                 - 배치한 모든 [[IMG:번호]] 자리의 앞뒤 문맥에 딱 맞는 고품질 영어 이미지 생성 프롬프트(image_prompts)를 index 0부터 빠짐없이 작성하세요.\n",
            );
        } else {
            let count = req.auto_image_count.min(MAX_AUTO_BLOG_IMAGES);
            prompt.push_str(&format!(
                "\n본문 이미지 자동 생성 설정 ({}장):\n\
                 - 글 내용과 맥락이 자연스럽게 어울리는 위치(도입부 직후, 주요 <h2> 소제목 섹션 사이 등)에 <p>[[IMG:0]]</p> 부터 <p>[[IMG:{}]]</p> 까지 총 {}개의 이미지 플레이스홀더를 각각 독립된 문단으로 1회씩 배치하세요.\n\
                 - 각 [[IMG:번호]] 위치의 앞뒤 문맥에 딱 맞는 고품질 영어 이미지 생성 프롬프트(image_prompts)를 정확히 {}개 작성하세요.\n",
                count,
                count - 1,
                count,
                count
            ));
        }
        if use_biz_ref_images {
            prompt.push_str("\n업체 참고 이미지 목록 (img2img 편집/변환 활용 가능):\n");
            for img in biz_ref_images {
                let lbl = if img.label.trim().is_empty() {
                    "업체 참고 사진"
                } else {
                    img.label.trim()
                };
                prompt.push_str(&format!("- 참고 이미지 {}: {}\n", img.index, lbl));
            }
            if image_ref_mode == "always_img2img" {
                prompt.push_str(
                    "- 이미지 참조 규칙: 모든 image_prompts 항목의 mode를 \"img2img\"로 설정하고, 각 장면에 가장 어울리는 ref_image_index(0 이상 정수)를 반드시 지정하세요. prompt에는 해당 참고 이미지의 실제 피사체/외형을 유지하면서 장면을 자연스럽게 연출하는 영문 지시를 작성하세요.\n",
                );
            } else {
                prompt.push_str(
                    "- 이미지 참조 규칙(자동 판단): 실제 매장/제품/메뉴를 보여줘야 자연스러운 자리에는 mode=\"img2img\"와 가장 어울리는 ref_image_index(정수)를 지정하고, 분위기·배경·정보성 삽화 자리에는 mode=\"txt2img\"와 ref_image_index=null을 지정하세요.\n",
                );
            }
        }
    }

    if want_auto_images {
        let schema_example = if use_biz_ref_images {
            r#"{"title": "블로그 제목", "html": "<h2>...</h2><p>...</p><p>[[IMG:0]]</p><p>...</p>", "tags": ["태그1", "태그2"], "image_prompts": [{"index": 0, "mode": "img2img", "ref_image_index": 0, "prompt": "Detailed English visual prompt keeping the subject from the reference photo in natural lighting, no text overlay", "caption": "짧은 한국어 이미지 설명"}]}"#
        } else {
            r#"{"title": "블로그 제목", "html": "<h2>...</h2><p>...</p><p>[[IMG:0]]</p><p>...</p>", "tags": ["태그1", "태그2"], "image_prompts": [{"index": 0, "prompt": "Detailed English visual prompt suitable for editorial blog photography/illustration, natural lighting, no text overlay", "caption": "짧은 한국어 이미지 설명"}]}"#
        };
        let rule_5 = if want_dynamic_images {
            "image_prompts 배열에는 본문에 배치한 모든 [[IMG:0]]~[[IMG:N-1]] 항목을 빠짐없이 포함하세요 (약 2,000자 기준 5~8장, 최소 3장~최대 12장). prompt는 텍스트/워터마크가 없는 자연스러운 블로그 삽화·사진 묘사 영문으로 작성하세요.".to_string()
        } else {
            let count = req.auto_image_count.min(MAX_AUTO_BLOG_IMAGES);
            format!(
                "image_prompts 배열에는 index 0부터 {}까지 총 {}개의 항목을 포함하고, prompt는 텍스트/워터마크가 없는 자연스러운 블로그 삽화·사진 묘사 영문으로 작성하세요.",
                count - 1,
                count
            )
        };
        prompt.push_str(&format!(
            r#"
중요: 외부 도구(웹 검색, 파일 읽기, 터미널 등)를 절대 호출하지 말고 보유한 지식으로 즉시 블로그 글 JSON만 작성하세요.

출력 형식 규칙 (매우 중요):
1. 반드시 아래 JSON 스키마에 맞는 단일 JSON 객체만 출력하세요. 앞뒤 인사말이나 설명 문장을 절대 붙이지 마세요.
   {}
2. html 필드에는 <html>, <head>, <body>, <h1> 태그를 넣지 마세요.
3. html 본문은 <h2>, <h3>, <p>, <ul>, <li>, <blockquote>, <strong>, <hr> 태그만 사용하고, 가독성을 위해 2~3문장마다 <p>...</p> 문단을 나누세요.
4. tags는 본문과 어울리는 한국어 키워드 5~10개 배열로 작성하세요 (# 기호 제외).
5. {}
"#,
            schema_example,
            rule_5
        ));
    } else {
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
    }

    prompt
}

pub fn sanitize_model_for_cli(kind: AiCliKind, model: Option<&str>) -> Option<&str> {
    let m = model.map(str::trim).filter(|s| !s.is_empty())?;
    if kind != AiCliKind::Antigravity {
        let lower = m.to_ascii_lowercase();
        // Ignore Antigravity-internal codenames when switching to another CLI.
        if lower.starts_with("gemini-helium-")
            || lower.starts_with("gemini-4-")
            || lower.starts_with("claude-sonnet-5-5-")
        {
            return None;
        }
    }
    Some(m)
}

#[cfg(test)]
pub(crate) fn build_cli_args(prompt: &str, model: Option<&str>) -> Vec<String> {
    build_cli_args_for_kind(AiCliKind::Antigravity, "agy", prompt, model, 130, false)
}

pub(crate) fn build_cli_args_for_kind(
    kind: AiCliKind,
    cli_path: &str,
    prompt: &str,
    model: Option<&str>,
    timeout_secs: u64,
    allow_tools: bool,
) -> Vec<String> {
    let effective_model = sanitize_model_for_cli(kind, model);
    match kind {
        AiCliKind::Antigravity => {
            let print_timeout = timeout_secs.saturating_sub(10).max(30);
            let mut args = vec![
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
                "--disable-slash-commands".to_string(),
                "--print-timeout".to_string(),
                format!("{}s", print_timeout),
            ];
            if allow_tools {
                args.push("--mode".to_string());
                args.push("auto".to_string());
                args.push("--dangerously-skip-permissions".to_string());
            }
            if let Some(m) = effective_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args
        }
        AiCliKind::Gemini => {
            let mut args = vec![
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
            ];
            if allow_tools {
                args.push("--approval-mode".to_string());
                args.push("yolo".to_string());
            }
            if let Some(m) = effective_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args
        }
        AiCliKind::Claude => {
            let mut args = vec![
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "json".to_string(),
                "--no-session-persistence".to_string(),
            ];
            if allow_tools {
                args.push("--permission-mode".to_string());
                args.push("bypassPermissions".to_string());
                args.push("--tools".to_string());
                args.push("Read".to_string());
            } else {
                args.push("--tools".to_string());
                args.push(String::new());
            }
            if let Some(m) = effective_model {
                args.push("--model".to_string());
                args.push(m.to_string());
            }
            args
        }
        AiCliKind::Gpt => {
            let stem = Path::new(cli_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if stem == "codex" {
                let mut args = vec![
                    "exec".to_string(),
                    "--skip-git-repo-check".to_string(),
                    "--json".to_string(),
                    "--sandbox".to_string(),
                    "read-only".to_string(),
                ];
                if let Some(m) = effective_model {
                    args.push("-m".to_string());
                    args.push(m.to_string());
                }
                args.push(prompt.to_string());
                args
            } else {
                let mut args = Vec::new();
                if let Some(m) = effective_model {
                    args.push("--model".to_string());
                    args.push(m.to_string());
                }
                args.push(prompt.to_string());
                args
            }
        }
    }
}

pub(crate) fn is_invalid_model_selection(stdout: &str, stderr: &str) -> bool {
    let lower = format!("{}\n{}", stderr, stdout).to_ascii_lowercase();
    lower.contains("invalid model selection")
        || lower.contains("not recognized as a known model")
        || lower.contains("unknown model")
        || lower.contains("model not found")
        || lower.contains("does not exist")
        || lower.contains("not_found_error")
        || lower.contains("invalid model")
        || lower.contains("unsupported model")
}

pub(crate) fn strip_model_arg(args: &[String]) -> Option<Vec<String>> {
    let mut out = Vec::with_capacity(args.len());
    let mut removed = false;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--model" || args[i] == "-m" {
            removed = true;
            i += 2;
            continue;
        }
        if args[i].starts_with("--model=") || args[i].starts_with("-m=") {
            removed = true;
            i += 1;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    if removed {
        Some(out)
    } else {
        None
    }
}

pub(crate) fn normalize_cli_stdout(kind: AiCliKind, stdout: &str) -> Result<String, String> {
    match kind {
        AiCliKind::Antigravity | AiCliKind::Gemini => Ok(stdout.to_string()),
        AiCliKind::Claude => {
            if let Some(json_slice) = extract_json_object(stdout.trim()) {
                if let Ok(val) = serde_json::from_str::<Value>(json_slice) {
                    if val.get("is_error").and_then(Value::as_bool) == Some(true) {
                        return Err(classify_cli_failure_for(kind, None, stdout, ""));
                    }
                    if let Some(result) = val.get("result").and_then(Value::as_str) {
                        return Ok(serde_json::json!({
                            "status": "SUCCESS",
                            "response": result
                        })
                        .to_string());
                    }
                }
            }
            Ok(stdout.to_string())
        }
        AiCliKind::Gpt => {
            let mut last_text: Option<String> = None;
            let mut last_err: Option<String> = None;
            for line in stdout.lines() {
                let t = line.trim();
                if t.is_empty() || !t.starts_with('{') {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(t) else {
                    continue;
                };
                let ev_type = val.get("type").and_then(Value::as_str).unwrap_or("");
                if ev_type == "turn.failed" {
                    let msg = val
                        .pointer("/error/message")
                        .and_then(Value::as_str)
                        .unwrap_or(t);
                    last_err = Some(msg.to_string());
                } else if ev_type == "error" {
                    let msg = val.get("message").and_then(Value::as_str).unwrap_or(t);
                    last_err = Some(msg.to_string());
                } else if ev_type == "item.completed" {
                    if val.pointer("/item/type").and_then(Value::as_str) == Some("agent_message") {
                        if let Some(txt) = val.pointer("/item/text").and_then(Value::as_str) {
                            last_text = Some(txt.to_string());
                        } else if let Some(arr) =
                            val.pointer("/item/content").and_then(Value::as_array)
                        {
                            let joined: String = arr
                                .iter()
                                .filter_map(|c| c.get("text").and_then(Value::as_str))
                                .collect::<Vec<_>>()
                                .join("\n");
                            if !joined.is_empty() {
                                last_text = Some(joined);
                            }
                        }
                    }
                } else if ev_type == "message" || ev_type == "agent_message" {
                    if let Some(txt) = val
                        .get("text")
                        .and_then(Value::as_str)
                        .or_else(|| val.get("content").and_then(Value::as_str))
                    {
                        last_text = Some(txt.to_string());
                    }
                }
            }
            if let Some(text) = last_text {
                return Ok(serde_json::json!({
                    "status": "SUCCESS",
                    "response": text
                })
                .to_string());
            }
            if let Some(err_msg) = last_err {
                return Err(classify_cli_failure_for(kind, None, &err_msg, ""));
            }
            Ok(stdout.to_string())
        }
    }
}

async fn run_agy_once(
    agy_path: &str,
    args: &[String],
    work_dir: &Path,
    timeout_secs: u64,
    timeout_err_msg: &str,
) -> Result<(Option<i32>, bool, String, String), String> {
    let kind = AiCliKind::from_binary_path(agy_path);
    let label = kind.display_name();
    let mut cmd = build_agy_tokio_command(agy_path);
    cmd.args(args)
        .current_dir(work_dir)
        .env("CI", "true")
        .env("NO_BROWSER", "true")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("AI_ERROR|{} 실행에 실패했습니다.|{}", label, e))?;
    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait_with_output())
        .await
        .map_err(|_| timeout_err_msg.to_string())?
        .map_err(|e| format!("AI_ERROR|{} 실행 중 오류가 발생했습니다.|{}", label, e))?;

    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.code(), output.status.success(), stdout, stderr))
}

pub(crate) async fn run_ai_prompt(
    cli_path: &str,
    prompt: &str,
    model: Option<&str>,
    work_dir: &Path,
    timeout_secs: u64,
    timeout_err_msg: &str,
    allow_tools: bool,
) -> Result<String, String> {
    let kind = AiCliKind::from_binary_path(cli_path);
    let args = build_cli_args_for_kind(kind, cli_path, prompt, model, timeout_secs, allow_tools);
    let (code, ok, stdout, stderr) =
        run_agy_once(cli_path, &args, work_dir, timeout_secs, timeout_err_msg).await?;
    if ok {
        return normalize_cli_stdout(kind, &stdout);
    }
    if is_invalid_model_selection(&stdout, &stderr) {
        if let Some(fallback_args) = strip_model_arg(&args) {
            let (fb_code, fb_ok, fb_stdout, fb_stderr) = run_agy_once(
                cli_path,
                &fallback_args,
                work_dir,
                timeout_secs,
                timeout_err_msg,
            )
            .await?;
            if fb_ok {
                return normalize_cli_stdout(kind, &fb_stdout);
            }
            return Err(classify_cli_failure_for(kind, fb_code, &fb_stdout, &fb_stderr));
        }
    }
    Err(classify_cli_failure_for(kind, code, &stdout, &stderr))
}

pub async fn generate_with_cli(
    cli_path: &str,
    req: &GenerateRequest,
) -> Result<GeneratedPost, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|글 주제를 입력해 주세요.".to_string());
    }

    let prompt = build_prompt(req);
    let stdout = run_ai_prompt(
        cli_path,
        &prompt,
        req.model.as_deref(),
        &std::env::temp_dir(),
        130,
        "TIMEOUT|글 생성 응답 시간이 초과되었습니다 (130초). 상단 모델을 '기본 모델 (자동)' 또는 빠른 모델로 선택한 뒤 다시 시도해 주세요.",
        false,
    )
    .await?;

    parse_gemini_output(&stdout)
}

pub fn classify_cli_failure(code: Option<i32>, stdout: &str, stderr: &str) -> String {
    classify_cli_failure_for(AiCliKind::Antigravity, code, stdout, stderr)
}

pub fn classify_cli_failure_for(
    kind: AiCliKind,
    code: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> String {
    let label = kind.display_name();
    let detail = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let lower = format!("{}\n{}", stderr, stdout).to_ascii_lowercase();

    if code == Some(41)
        || code == Some(401)
        || lower.contains("manual authorization is required")
        || lower.contains("opening authentication page")
        || lower.contains("not authenticated")
        || lower.contains("please login")
        || lower.contains("please run /login")
        || lower.contains("not logged in")
        || lower.contains("login required")
        || lower.contains("sign in")
        || lower.contains("unauthorized")
        || lower.contains("invalid api key")
        || lower.contains("openai_api_key")
        || lower.contains("anthropic_api_key")
        || lower.contains("gemini_api_key")
        || lower.contains("log in")
    {
        return format!(
            "AI_AUTH_REQUIRED|{} 로그인이 필요하거나 세션이 만료되었습니다. 환경 점검에서 로그인을 완료한 뒤 다시 시도해 주세요.|{}",
            label, detail
        );
    }

    if is_invalid_model_selection(stdout, stderr) {
        return format!(
            "INVALID_INPUT|선택한 AI 모델명을 {}에서 인식하지 못했습니다. 상단 모델 선택을 '기본 모델 (자동)'으로 바꾸거나 해당 CLI에서 지원하는 모델명을 입력해 주세요.|{}",
            label, detail
        );
    }

    if lower.contains("429")
        || lower.contains("resource_exhausted")
        || lower.contains("quota")
        || lower.contains("rate limit")
    {
        return format!(
            "QUOTA_EXCEEDED|{} 사용량 한도(Quota)에 도달했습니다. 잠시 후 다시 시도하거나 다른 모델/CLI를 선택해 보세요.|{}",
            label, detail
        );
    }

    if lower.contains("print_timeout")
        || lower.contains("print timeout")
        || lower.contains("deadline_exceeded")
    {
        return format!(
            "TIMEOUT|{} 응답 시간이 초과되었습니다. 빠른 모델을 선택하거나 잠시 후 다시 시도해 주세요.|{}",
            label, detail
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
        "AI_ERROR|{} 실행 중 오류가 발생했습니다 (종료코드 {:?}).|{}",
        label, code, detail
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
    post.image_prompts.iter_mut().for_each(|spec| {
        spec.prompt = spec.prompt.trim().to_string();
        spec.caption = spec.caption.trim().to_string();
        spec.mode = spec
            .mode
            .as_deref()
            .map(|m| m.trim().to_ascii_lowercase())
            .filter(|m| matches!(m.as_str(), "img2img" | "txt2img"));
    });
    post.image_prompts.retain(|spec| !spec.prompt.is_empty());
    post.image_prompts.sort_by_key(|spec| spec.index);
    Ok(post)
}

pub(crate) fn strip_code_fences(s: &str) -> &str {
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

pub(crate) fn extract_json_object(s: &str) -> Option<&str> {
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
            auto_image_count: 0,
            auto_image_dynamic: false,
            business_context: None,
            quality_directives: Vec::new(),
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("[[IMG:0]]"));
        assert!(prompt.contains("[[IMG:1]]"));
        assert!(prompt.contains("친근한 말투"));
    }

    #[test]
    fn build_prompt_with_auto_image_count_requests_image_prompts() {
        let req = GenerateRequest {
            topic: "가을 교토 카페 투어".to_string(),
            instructions: None,
            image_paths: vec![],
            model: None,
            auto_image_count: 3,
            auto_image_dynamic: false,
            business_context: None,
            quality_directives: Vec::new(),
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("[[IMG:0]]"));
        assert!(prompt.contains("[[IMG:2]]"));
        assert!(prompt.contains("image_prompts"));
    }

    #[test]
    fn build_prompt_includes_business_context_and_img2img_rules() {
        let req = GenerateRequest {
            topic: "주말 브런치 추천".to_string(),
            instructions: None,
            image_paths: vec![],
            model: None,
            auto_image_count: 2,
            auto_image_dynamic: false,
            business_context: Some(BusinessContext {
                name: "연남동 브런치 하우스".to_string(),
                category: "수제 브런치 카페".to_string(),
                description: "리코타 팬케이크와 핸드드립 커피가 시그니처입니다.".to_string(),
                ref_images: vec![
                    BusinessContextImage {
                        index: 0,
                        label: "리코타 팬케이크".to_string(),
                    },
                    BusinessContextImage {
                        index: 1,
                        label: "햇살 창가 좌석".to_string(),
                    },
                ],
                image_ref_mode: "auto".to_string(),
            }),
            quality_directives: Vec::new(),
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("[업체 기초자료]"));
        assert!(prompt.contains("연남동 브런치 하우스"));
        assert!(prompt.contains("참고 이미지 0: 리코타 팬케이크"));
        assert!(prompt.contains("ref_image_index"));
    }

    #[test]
    fn parse_gemini_output_extracts_img2img_mode_and_ref_index() {
        let raw = r#"{
            "title": "브런치 후기",
            "html": "<p>소개</p><p>[[IMG:0]]</p><p>[[IMG:1]]</p>",
            "tags": ["브런치"],
            "image_prompts": [
                {"index": 0, "mode": "IMG2IMG", "ref_image_index": 1, "prompt": "Sunlight brunch table", "caption": "창가"},
                {"index": 1, "mode": "txt2img", "ref_image_index": null, "prompt": "Coffee beans illustration", "caption": "원두"}
            ]
        }"#;
        let parsed = parse_gemini_output(raw).expect("should parse img2img fields");
        assert_eq!(parsed.image_prompts[0].mode.as_deref(), Some("img2img"));
        assert_eq!(parsed.image_prompts[0].ref_image_index, Some(1));
        assert_eq!(parsed.image_prompts[1].mode.as_deref(), Some("txt2img"));
        assert_eq!(parsed.image_prompts[1].ref_image_index, None);
    }

    #[test]
    fn parse_gemini_output_extracts_image_prompts_and_defaults_empty() {
        let with_prompts = r#"{
            "title": "교토 카페 투어",
            "html": "<p>도입</p><p>[[IMG:0]]</p><p>[[IMG:1]]</p>",
            "tags": ["교토", "카페"],
            "image_prompts": [
                {"index": 1, "prompt": "  Warm matcha latte on wooden table  ", "caption": " 말차 라떼 "},
                {"index": 0, "prompt": "Kyoto machiya coffee shop exterior in autumn morning", "caption": "카페 외관"},
                {"index": 2, "prompt": "   ", "caption": "빈 항목 제거"}
            ]
        }"#;
        let parsed = parse_gemini_output(with_prompts).expect("should parse image_prompts");
        assert_eq!(parsed.image_prompts.len(), 2);
        assert_eq!(parsed.image_prompts[0].index, 0);
        assert_eq!(parsed.image_prompts[1].index, 1);
        assert_eq!(
            parsed.image_prompts[1].prompt,
            "Warm matcha latte on wooden table"
        );
        assert_eq!(parsed.image_prompts[1].caption, "말차 라떼");

        let without_prompts = r#"{"title":"단독 글","html":"<p>내용</p>","tags":["테스트"]}"#;
        let parsed_empty = parse_gemini_output(without_prompts).expect("should default empty");
        assert!(parsed_empty.image_prompts.is_empty());
    }

    #[test]
    fn classify_cli_failure_maps_auth_and_quota() {
        let auth = classify_cli_failure(Some(41), "", "Manual authorization is required");
        assert!(auth.starts_with("AI_AUTH_REQUIRED|"));

        let quota = classify_cli_failure(Some(1), "", "Error 429 RESOURCE_EXHAUSTED");
        assert!(quota.starts_with("QUOTA_EXCEEDED|"));

        let bad_model = classify_cli_failure(
            Some(1),
            "",
            "error: invalid model selection (--model \"gemini-3.8-flash-low\"): not recognized as a known model",
        );
        assert!(bad_model.starts_with("INVALID_INPUT|"));
    }

    #[test]
    fn classify_cli_failure_detects_print_timeout() {
        let timeout_err = classify_cli_failure(
            Some(3),
            "",
            r#"[agy] print timeout after 1m30s with turn in progress AGY_ERROR: {"status":"DEADLINE_EXCEEDED","reason":"print_timeout"}"#,
        );
        assert!(timeout_err.starts_with("TIMEOUT|"));
    }

    #[test]
    fn build_cli_args_passes_model_without_effort() {
        let args = build_cli_args("hello", Some(" gemini-4-hydrogen-low "));
        assert!(!args.iter().any(|a| a == "--effort"));
        assert!(args.windows(2).any(|w| w == ["--model", "gemini-4-hydrogen-low"]));

        let args_no_model = build_cli_args("hello", Some("   "));
        assert!(!args_no_model.iter().any(|a| a == "--model"));
    }

    #[test]
    fn strip_model_arg_and_invalid_model_detection_work() {
        let with_flag = vec![
            "-p".to_string(),
            "hi".to_string(),
            "--model".to_string(),
            "gemini-4-hydrogen-low".to_string(),
            "--output-format".to_string(),
            "json".to_string(),
        ];
        assert_eq!(
            strip_model_arg(&with_flag).unwrap(),
            vec!["-p", "hi", "--output-format", "json"]
        );

        let with_eq = vec!["-p".to_string(), "hi".to_string(), "--model=foo".to_string()];
        assert_eq!(strip_model_arg(&with_eq).unwrap(), vec!["-p", "hi"]);

        let without = vec!["-p".to_string(), "hi".to_string()];
        assert!(strip_model_arg(&without).is_none());

        assert!(is_invalid_model_selection(
            "",
            "error: invalid model selection (--model \"gemini-4-hydrogen-low\"): not recognized"
        ));
        assert!(!is_invalid_model_selection("ok", ""));
    }

    #[test]
    fn build_prompt_injects_quality_directives_and_deserializes_legacy_req() {
        let legacy: GenerateRequest = serde_json::from_str(
            r#"{"topic":"테스트","instructions":null,"image_paths":[],"model":null}"#,
        )
        .unwrap();
        assert!(legacy.quality_directives.is_empty());

        let req = GenerateRequest {
            topic: "강남 피부관리 추천".to_string(),
            instructions: None,
            image_paths: vec![],
            model: None,
            auto_image_count: 0,
            auto_image_dynamic: false,
            business_context: None,
            quality_directives: vec!["[제목·썸네일] 첫 줄에 지역명과 핵심 혜택을 명시하세요.".to_string()],
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("[이전 배포 게시물 품질 분석 기반 자동 개선 지침 — 반드시 반영]"));
        assert!(prompt.contains("첫 줄에 지역명과 핵심 혜택을 명시하세요."));
    }

    #[test]
    fn dynamic_blog_image_bounds_and_prompt_scale_with_length() {
        let short_html = format!("<p>{}</p>", "짧은 글 ".repeat(60));
        assert_eq!(compute_dynamic_blog_image_bounds(&short_html), (3, 3, 4));

        let mid_html = format!("<h2>소개</h2><p>{}</p>", "가".repeat(2000));
        assert_eq!(compute_dynamic_blog_image_bounds(&mid_html), (5, 6, 8));

        let long_html = format!("<h2>심화</h2><p>{}</p>", "나".repeat(3800));
        assert_eq!(compute_dynamic_blog_image_bounds(&long_html), (8, 9, 12));

        // Bumps too-few AI prompts up to target (6), keeps in-range (7), clamps excess (11 -> 8)
        assert_eq!(resolve_effective_blog_image_count(&mid_html, 2, 2, true), 6);
        assert_eq!(resolve_effective_blog_image_count(&mid_html, 7, 2, true), 7);
        assert_eq!(resolve_effective_blog_image_count(&mid_html, 11, 2, true), 8);
        assert_eq!(resolve_effective_blog_image_count(&mid_html, 2, 4, false), 4);

        let req = GenerateRequest {
            topic: "성수동 카페 투어".to_string(),
            instructions: None,
            image_paths: vec![],
            model: None,
            auto_image_count: 0,
            auto_image_dynamic: true,
            business_context: None,
            quality_directives: Vec::new(),
        };
        let prompt = build_prompt(&req);
        assert!(prompt.contains("글 길이 기반 동적 배치"));
        assert!(prompt.contains("5~8장"));
        assert!(prompt.contains("image_prompts"));
    }

    #[test]
    fn multi_cli_args_sanitization_and_stdout_normalization() {
        assert_eq!(
            sanitize_model_for_cli(AiCliKind::Gemini, Some("gemini-helium-low")),
            None
        );
        assert_eq!(
            sanitize_model_for_cli(AiCliKind::Claude, Some("sonnet")),
            Some("sonnet")
        );
        assert_eq!(
            sanitize_model_for_cli(AiCliKind::Antigravity, Some("gemini-helium-low")),
            Some("gemini-helium-low")
        );

        let agy_args = build_cli_args_for_kind(
            AiCliKind::Antigravity,
            "/opt/homebrew/bin/agy",
            "hello",
            Some("gemini-helium-low"),
            130,
            true,
        );
        assert!(agy_args.contains(&"--mode".to_string()));
        assert!(agy_args.contains(&"--dangerously-skip-permissions".to_string()));

        let gem_args = build_cli_args_for_kind(
            AiCliKind::Gemini,
            "/opt/homebrew/bin/gemini",
            "hello",
            Some("gemini-2.5-flash"),
            120,
            true,
        );
        assert!(gem_args.windows(2).any(|w| w == ["--approval-mode", "yolo"]));
        assert!(gem_args.windows(2).any(|w| w == ["--model", "gemini-2.5-flash"]));

        let claude_args = build_cli_args_for_kind(
            AiCliKind::Claude,
            "/opt/homebrew/bin/claude",
            "hello",
            Some("sonnet"),
            120,
            false,
        );
        assert!(claude_args.contains(&"--no-session-persistence".to_string()));
        assert!(claude_args.windows(2).any(|w| w == ["--tools", ""]));

        let codex_args = build_cli_args_for_kind(
            AiCliKind::Gpt,
            "/opt/homebrew/bin/codex",
            "hello",
            Some("gpt-5.4"),
            120,
            false,
        );
        assert_eq!(codex_args[0], "exec");
        assert!(codex_args.contains(&"--skip-git-repo-check".to_string()));
        assert!(codex_args.windows(2).any(|w| w == ["-m", "gpt-5.4"]));
        assert_eq!(codex_args.last().map(String::as_str), Some("hello"));
        assert_eq!(
            strip_model_arg(&codex_args).unwrap().contains(&"-m".to_string()),
            false
        );

        let claude_ok = normalize_cli_stdout(
            AiCliKind::Claude,
            r#"{"type":"result","is_error":false,"result":"{\"title\":\"A\",\"html\":\"<p>B</p>\",\"tags\":[]}"}"#,
        )
        .unwrap();
        let parsed = parse_gemini_output(&claude_ok).unwrap();
        assert_eq!(parsed.title, "A");

        let claude_err = normalize_cli_stdout(
            AiCliKind::Claude,
            r#"{"type":"result","is_error":true,"result":"Please run /login"}"#,
        );
        assert!(matches!(claude_err, Err(msg) if msg.starts_with("AI_AUTH_REQUIRED|")));

        let codex_jsonl = r#"{"type":"thread.started","thread_id":"t1"}
{"type":"item.completed","item":{"type":"agent_message","text":"{\"title\":\"Codex\",\"html\":\"<p>OK</p>\",\"tags\":[]}"}}
{"type":"turn.completed"}"#;
        let codex_ok = normalize_cli_stdout(AiCliKind::Gpt, codex_jsonl).unwrap();
        assert_eq!(parse_gemini_output(&codex_ok).unwrap().title, "Codex");

        let codex_fail = normalize_cli_stdout(
            AiCliKind::Gpt,
            r#"{"type":"turn.failed","error":{"message":"401 unauthorized invalid api key"}}"#,
        );
        assert!(matches!(codex_fail, Err(msg) if msg.starts_with("AI_AUTH_REQUIRED|")));

        let err = classify_cli_failure_for(AiCliKind::Claude, Some(1), "", "not logged in");
        assert!(err.contains("Claude CLI"));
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
            model: Some("gemini-4-hydrogen-low".to_string()),
            auto_image_count: 0,
            auto_image_dynamic: false,
            business_context: None,
            quality_directives: Vec::new(),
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

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub const KIE_USD_PER_CREDIT: f64 = 0.005;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KieChatModelInfo {
    pub id: String,
    pub company_id: String,
    pub company_name: String,
    pub name: String,
    pub badge: String,
    pub endpoint: String,
    pub wire_format: String,
    pub input_credits_per_1m: f64,
    pub output_credits_per_1m: f64,
    pub price_display: String,
    #[serde(default)]
    pub reasoning_efforts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KieChatResponse {
    pub text: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub credits_consumed: Option<f64>,
}

fn model_entry(
    id: &str,
    company_id: &str,
    company_name: &str,
    name: &str,
    badge: &str,
    endpoint: &str,
    wire_format: &str,
    in_cr: f64,
    out_cr: f64,
    efforts: &[&str],
) -> KieChatModelInfo {
    KieChatModelInfo {
        id: id.to_string(),
        company_id: company_id.to_string(),
        company_name: company_name.to_string(),
        name: name.to_string(),
        badge: badge.to_string(),
        endpoint: endpoint.to_string(),
        wire_format: wire_format.to_string(),
        input_credits_per_1m: in_cr,
        output_credits_per_1m: out_cr,
        price_display: format!("입력 {} / 출력 {} cr (1M토큰)", format_cr_compact(in_cr), format_cr_compact(out_cr)),
        reasoning_efforts: efforts.iter().map(|s| s.to_string()).collect(),
    }
}

fn format_cr_compact(v: f64) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

pub fn list_kie_chat_models() -> Vec<KieChatModelInfo> {
    const CLAUDE_EP: &str = "https://api.kie.ai/claude/v1/messages";
    const OPENAI_CODEX_EP: &str = "https://api.kie.ai/codex/v1/responses";
    const OPENAI_GENERIC_EP: &str = "https://api.kie.ai/openai/v1/responses";
    const GROK_EP: &str = "https://api.kie.ai/grok/v1/responses";

    const E5: &[&str] = &["low", "medium", "high", "xhigh", "max"];
    const E4: &[&str] = &["low", "medium", "high", "xhigh"];
    const E3: &[&str] = &["low", "medium", "high"];
    const E2: &[&str] = &["low", "high"];

    vec![
        // Anthropic
        model_entry("claude-opus-5-6", "anthropic", "Anthropic", "Claude Opus 5.6", "추천 · 최상위", CLAUDE_EP, "anthropic_messages", 320.0, 1600.0, E5),
        model_entry("claude-sonnet-5-6", "anthropic", "Anthropic", "Claude Sonnet 5.6", "균형 · 추천", CLAUDE_EP, "anthropic_messages", 160.0, 800.0, E5),
        model_entry("claude-fable-5-2", "anthropic", "Anthropic", "Claude Fable 5.2", "최고 추론", CLAUDE_EP, "anthropic_messages", 640.0, 3200.0, E5),
        model_entry("claude-opus-5-5", "anthropic", "Anthropic", "Claude Opus 5.5", "고품질", CLAUDE_EP, "anthropic_messages", 320.0, 1600.0, E2),
        model_entry("claude-sonnet-5-5", "anthropic", "Anthropic", "Claude Sonnet 5.5", "균형", CLAUDE_EP, "anthropic_messages", 160.0, 800.0, E2),
        model_entry("claude-haiku-5-5", "anthropic", "Anthropic", "Claude Haiku 5.5", "초저가·빠름", CLAUDE_EP, "anthropic_messages", 12.0, 60.0, E2),
        // OpenAI
        model_entry("gpt-6-3-astra", "openai", "OpenAI", "GPT 6.3 Astra", "프론티어", OPENAI_CODEX_EP, "openai_responses", 480.0, 2400.0, E5),
        model_entry("gpt-6-2-sol", "openai", "OpenAI", "GPT 6.2 Sol", "균형", OPENAI_CODEX_EP, "openai_responses", 120.0, 600.0, E5),
        model_entry("gpt-6-1-terra", "openai", "OpenAI", "GPT 6.1 Terra", "가성비", OPENAI_CODEX_EP, "openai_responses", 60.0, 300.0, E5),
        model_entry("gpt-5-6-luna", "openai", "OpenAI", "GPT 5.6 Luna", "초저가", OPENAI_CODEX_EP, "openai_responses", 20.0, 120.0, E5),
        // Google
        model_entry("gemini-4-neon", "google", "Google", "Gemini 4 Neon", "프론티어", "https://api.kie.ai/gemini-4-neon-openai/v1/chat/completions", "openai_chat", 240.0, 1200.0, E2),
        model_entry("gemini-4-carbon", "google", "Google", "Gemini 4 Carbon", "고품질", "https://api.kie.ai/gemini-4-carbon-openai/v1/chat/completions", "openai_chat", 160.0, 800.0, E2),
        model_entry("gemini-4-hydrogen", "google", "Google", "Gemini 4 Hydrogen", "균형", "https://api.kie.ai/gemini-4-hydrogen-openai/v1/chat/completions", "openai_chat", 120.0, 600.0, E2),
        model_entry("gemini-3-8-flash", "google", "Google", "Gemini 3.8 Flash", "빠름", "https://api.kie.ai/gemini-3-8-flash-openai/v1/chat/completions", "openai_chat", 45.0, 225.0, E2),
        // xAI
        model_entry("grok-4-7", "xai", "xAI", "Grok 4.7", "최신", GROK_EP, "openai_responses", 160.0, 480.0, E4),
        model_entry("grok-4-6", "xai", "xAI", "Grok 4.6", "균형", GROK_EP, "openai_responses", 160.0, 480.0, E4),
        // DeepSeek
        model_entry("deepseek-v4-1-flash", "deepseek", "DeepSeek", "DeepSeek V4.1 Flash", "초저가", OPENAI_GENERIC_EP, "openai_responses", 24.0, 95.0, E3),
        // Moonshot AI
        model_entry("kimi-k3-1-pro", "moonshot", "Moonshot AI", "Kimi K3.1 Pro", "고품질", OPENAI_GENERIC_EP, "openai_responses", 320.0, 1600.0, E3),
        model_entry("kimi-k3", "moonshot", "Moonshot AI", "Kimi K3", "프론티어", OPENAI_GENERIC_EP, "openai_responses", 480.0, 2400.0, E3),
    ]
}

pub fn find_kie_chat_model(id: &str) -> Option<KieChatModelInfo> {
    let target = id.trim().to_ascii_lowercase().replace('.', "-");
    if target.is_empty() {
        return None;
    }
    list_kie_chat_models()
        .into_iter()
        .find(|m| m.id.to_ascii_lowercase().replace('.', "-") == target)
}

pub fn normalize_reasoning_effort(model: &KieChatModelInfo, raw: Option<&str>) -> Option<String> {
    let eff = raw.map(str::trim).filter(|s| !s.is_empty())?.to_ascii_lowercase();
    if eff == "auto" {
        return None;
    }
    if model.reasoning_efforts.is_empty() {
        return None;
    }
    if model.reasoning_efforts.iter().any(|x| x == &eff) {
        return Some(eff);
    }
    let rank = |s: &str| -> i32 {
        match s {
            "low" => 0,
            "medium" => 1,
            "high" => 2,
            "xhigh" => 3,
            "max" => 4,
            _ => 2,
        }
    };
    let want = rank(&eff);
    model
        .reasoning_efforts
        .iter()
        .min_by_key(|cand| {
            let d = (rank(cand) - want).abs();
            // On ties (e.g. medium on [low, high]), prefer higher effort for better quality.
            (d, -rank(cand))
        })
        .cloned()
}

fn uses_adaptive_anthropic_effort(model_id: &str) -> bool {
    matches!(
        model_id,
        "claude-opus-5-6" | "claude-sonnet-5-6" | "claude-fable-5-2"
    )
}

pub fn build_kie_chat_payload(
    model: &KieChatModelInfo,
    prompt: &str,
    reasoning_effort: Option<&str>,
) -> Value {
    let eff = normalize_reasoning_effort(model, reasoning_effort);
    match model.wire_format.as_str() {
        "anthropic_messages" => {
            let high_tier = matches!(eff.as_deref(), Some("high" | "xhigh" | "max"));
            let mut body = json!({
                "model": model.id,
                "max_tokens": if high_tier { 32768 } else { 16384 },
                "stream": false,
                "messages": [
                    { "role": "user", "content": prompt }
                ]
            });
            if let Some(e) = eff {
                if uses_adaptive_anthropic_effort(&model.id) {
                    body["output_config"] = json!({ "effort": e });
                } else {
                    body["thinkingFlag"] = json!(e != "low");
                }
            }
            body
        }
        "openai_responses" => {
            let mut body = json!({
                "model": model.id,
                "stream": false,
                "input": prompt,
                "text": { "format": { "type": "text" } }
            });
            if let Some(e) = eff {
                body["reasoning"] = json!({ "effort": e });
            }
            body
        }
        _ => {
            let mut body = json!({
                "stream": false,
                "messages": [
                    { "role": "user", "content": prompt }
                ]
            });
            if let Some(e) = eff {
                body["reasoning_effort"] = json!(e);
            }
            body
        }
    }
}

fn map_kie_error(code: Option<i64>, msg: &str) -> String {
    let clean = msg.trim();
    match code {
        Some(401) | Some(403) => format!("KIE_AUTH|Kie.ai API 키 인증에 실패했습니다. 설정에서 키를 확인해 주세요.|{}", clean),
        Some(402) => format!("KIE_CREDITS|Kie.ai 크레딧이 부족합니다. 잔액을 확인해 주세요.|{}", clean),
        Some(429) => format!("KIE_RATE_LIMIT|Kie.ai 요청 한도에 도달했습니다. 잠시 후 다시 시도해 주세요.|{}", clean),
        _ => {
            let lower = clean.to_ascii_lowercase();
            if lower.contains("insufficient") || lower.contains("credit") || lower.contains("balance") {
                format!("KIE_CREDITS|Kie.ai 크레딧이 부족합니다. 잔액을 확인해 주세요.|{}", clean)
            } else if lower.contains("unauthorized") || lower.contains("invalid api key") {
                format!("KIE_AUTH|Kie.ai API 키 인증에 실패했습니다. 설정에서 키를 확인해 주세요.|{}", clean)
            } else if lower.contains("rate limit") || lower.contains("too many requests") {
                format!("KIE_RATE_LIMIT|Kie.ai 요청 한도에 도달했습니다. 잠시 후 다시 시도해 주세요.|{}", clean)
            } else {
                format!("KIE_CHAT_ERROR|Kie.ai Chat API 요청이 실패했습니다.|{}", clean)
            }
        }
    }
}

fn check_error_json(val: &Value) -> Option<String> {
    if let Some(code) = val.get("code").and_then(Value::as_i64) {
        if code != 200 && code != 0 {
            let msg = val
                .get("msg")
                .or_else(|| val.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("알 수 없는 오류");
            return Some(map_kie_error(Some(code), msg));
        }
    }
    if let Some(err) = val.get("error") {
        if !err.is_null() {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .or_else(|| err.as_str())
                .unwrap_or("알 수 없는 오류");
            let code = err.get("code").and_then(Value::as_i64);
            return Some(map_kie_error(code, msg));
        }
    }
    None
}

fn as_u64(v: Option<&Value>) -> Option<u64> {
    v.and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0) as u64)))
}

fn as_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
    })
}

fn estimate_credits_from_tokens(
    in_tok: Option<u64>,
    out_tok: Option<u64>,
    model: &KieChatModelInfo,
) -> Option<f64> {
    if in_tok.is_none() && out_tok.is_none() {
        return None;
    }
    let i = in_tok.unwrap_or(0) as f64;
    let o = out_tok.unwrap_or(0) as f64;
    Some((i / 1_000_000.0) * model.input_credits_per_1m + (o / 1_000_000.0) * model.output_credits_per_1m)
}

fn extract_text_from_json(wire_format: &str, val: &Value) -> (String, Option<u64>, Option<u64>, Option<f64>) {
    let mut text = String::new();
    let in_tok;
    let out_tok;
    let credits = as_f64(val.get("credits_consumed"))
        .or_else(|| as_f64(val.pointer("/usage/credits_consumed")))
        .or_else(|| as_f64(val.pointer("/data/credits_consumed")));

    match wire_format {
        "anthropic_messages" => {
            if let Some(arr) = val.get("content").and_then(Value::as_array) {
                for item in arr {
                    if item.get("type").and_then(Value::as_str) == Some("text") {
                        if let Some(t) = item.get("text").and_then(Value::as_str) {
                            text.push_str(t);
                        }
                    }
                }
            }
            in_tok = as_u64(val.pointer("/usage/input_tokens"));
            out_tok = as_u64(val.pointer("/usage/output_tokens"));
        }
        "openai_responses" => {
            if let Some(ot) = val.get("output_text").and_then(Value::as_str) {
                text.push_str(ot);
            } else if let Some(out_arr) = val.get("output").and_then(Value::as_array) {
                for item in out_arr {
                    if let Some(c_arr) = item.get("content").and_then(Value::as_array) {
                        for c in c_arr {
                            let ctype = c.get("type").and_then(Value::as_str).unwrap_or("");
                            if ctype == "output_text" || ctype == "text" {
                                if let Some(t) = c.get("text").and_then(Value::as_str) {
                                    text.push_str(t);
                                }
                            }
                        }
                    } else if let Some(t) = item.get("text").and_then(Value::as_str) {
                        text.push_str(t);
                    }
                }
            }
            in_tok = as_u64(val.pointer("/usage/input_tokens"));
            out_tok = as_u64(val.pointer("/usage/output_tokens"));
        }
        _ => {
            if let Some(c) = val.pointer("/choices/0/message/content") {
                if let Some(s) = c.as_str() {
                    text.push_str(s);
                } else if let Some(arr) = c.as_array() {
                    for part in arr {
                        if let Some(s) = part.get("text").and_then(Value::as_str) {
                            text.push_str(s);
                        }
                    }
                }
            }
            in_tok = as_u64(val.pointer("/usage/prompt_tokens"))
                .or_else(|| as_u64(val.pointer("/usage/input_tokens")));
            out_tok = as_u64(val.pointer("/usage/completion_tokens"))
                .or_else(|| as_u64(val.pointer("/usage/output_tokens")));
        }
    }
    (text, in_tok, out_tok, credits)
}

fn parse_sse_stream(wire_format: &str, raw: &str, model: &KieChatModelInfo) -> Result<KieChatResponse, String> {
    let mut text = String::new();
    let mut in_tok = None;
    let mut out_tok = None;
    let mut credits = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        let Some(data) = trimmed.strip_prefix("data:") else {
            continue;
        };
        let payload = data.trim();
        if payload.is_empty() || payload == "[DONE]" {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(payload) else {
            continue;
        };
        if let Some(err) = check_error_json(&val) {
            return Err(err);
        }
        if let Some(cr) = as_f64(val.get("credits_consumed"))
            .or_else(|| as_f64(val.pointer("/response/credits_consumed")))
            .or_else(|| as_f64(val.pointer("/usage/credits_consumed")))
        {
            credits = Some(cr);
        }
        match wire_format {
            "anthropic_messages" => {
                if val.get("type").and_then(Value::as_str) == Some("content_block_delta")
                    && val.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta")
                {
                    if let Some(t) = val.pointer("/delta/text").and_then(Value::as_str) {
                        text.push_str(t);
                    }
                }
                if let Some(i) = as_u64(val.pointer("/message/usage/input_tokens"))
                    .or_else(|| as_u64(val.pointer("/usage/input_tokens")))
                {
                    in_tok = Some(i);
                }
                if let Some(o) = as_u64(val.pointer("/usage/output_tokens")) {
                    out_tok = Some(o);
                }
            }
            "openai_responses" => {
                if val.get("type").and_then(Value::as_str) == Some("response.output_text.delta") {
                    if let Some(d) = val.get("delta").and_then(Value::as_str) {
                        text.push_str(d);
                    }
                } else if val.get("type").and_then(Value::as_str) == Some("response.completed") {
                    if let Some(resp_obj) = val.get("response") {
                        let (rt, ri, ro, rc) = extract_text_from_json(wire_format, resp_obj);
                        if text.is_empty() && !rt.is_empty() {
                            text = rt;
                        }
                        if ri.is_some() {
                            in_tok = ri;
                        }
                        if ro.is_some() {
                            out_tok = ro;
                        }
                        if rc.is_some() {
                            credits = rc;
                        }
                    }
                }
            }
            _ => {
                if let Some(d) = val.pointer("/choices/0/delta/content").and_then(Value::as_str) {
                    text.push_str(d);
                }
                if let Some(i) = as_u64(val.pointer("/usage/prompt_tokens"))
                    .or_else(|| as_u64(val.pointer("/usage/input_tokens")))
                {
                    in_tok = Some(i);
                }
                if let Some(o) = as_u64(val.pointer("/usage/completion_tokens"))
                    .or_else(|| as_u64(val.pointer("/usage/output_tokens")))
                {
                    out_tok = Some(o);
                }
            }
        }
    }

    if text.trim().is_empty() {
        return Err("KIE_CHAT_ERROR|Kie.ai SSE 응답에서 텍스트 결과를 찾지 못했습니다.".to_string());
    }
    let final_credits = credits.or_else(|| estimate_credits_from_tokens(in_tok, out_tok, model));
    Ok(KieChatResponse {
        text,
        input_tokens: in_tok,
        output_tokens: out_tok,
        credits_consumed: final_credits,
    })
}

pub fn parse_kie_chat_body(
    wire_format: &str,
    body: &str,
    model: &KieChatModelInfo,
) -> Result<KieChatResponse, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("KIE_CHAT_ERROR|Kie.ai 응답이 비어 있습니다.".to_string());
    }
    if trimmed.starts_with("data:") || trimmed.starts_with("event:") || trimmed.contains("\ndata:") {
        return parse_sse_stream(wire_format, trimmed, model);
    }
    let val: Value = serde_json::from_str(trimmed)
        .map_err(|e| format!("KIE_CHAT_ERROR|Kie.ai 응답 JSON 파싱 실패: {}|{}", e, trimmed.chars().take(280).collect::<String>()))?;
    if let Some(err) = check_error_json(&val) {
        return Err(err);
    }
    let (text, in_tok, out_tok, credits) = extract_text_from_json(wire_format, &val);
    if text.trim().is_empty() {
        return Err(format!(
            "KIE_CHAT_ERROR|Kie.ai 응답에서 텍스트를 추출하지 못했습니다.|{}",
            trimmed.chars().take(280).collect::<String>()
        ));
    }
    let final_credits = credits.or_else(|| estimate_credits_from_tokens(in_tok, out_tok, model));
    Ok(KieChatResponse {
        text,
        input_tokens: in_tok,
        output_tokens: out_tok,
        credits_consumed: final_credits,
    })
}

pub fn format_kie_usage_summary(resp: &KieChatResponse, model: &KieChatModelInfo) -> String {
    let cr = resp
        .credits_consumed
        .or_else(|| estimate_credits_from_tokens(resp.input_tokens, resp.output_tokens, model));
    let mut parts = Vec::new();
    if let Some(c) = cr {
        let usd = c * KIE_USD_PER_CREDIT;
        let usd_txt = if usd < 0.01 && usd > 0.0 {
            format!("${:.4}", usd)
        } else {
            format!("${:.3}", usd)
        };
        parts.push(format!("약 {:.2} cr (~{})", c, usd_txt));
    }
    if resp.input_tokens.is_some() || resp.output_tokens.is_some() {
        let fmt_tok = |t: Option<u64>| -> String {
            let n = t.unwrap_or(0);
            if n >= 1000 {
                format!("{:.1}k", n as f64 / 1000.0)
            } else {
                format!("{}", n)
            }
        };
        parts.push(format!("{} in / {} out", fmt_tok(resp.input_tokens), fmt_tok(resp.output_tokens)));
    }
    parts.join(" · ")
}

pub async fn call_kie_chat_prompt(
    api_key: &str,
    model_id: &str,
    prompt: &str,
    reasoning_effort: Option<&str>,
    timeout_secs: u64,
) -> Result<KieChatResponse, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("KIE_AUTH|설정에서 Kie.ai API 키를 먼저 등록해 주세요.".to_string());
    }
    let model = find_kie_chat_model(model_id).ok_or_else(|| {
        format!("KIE_CHAT_ERROR|지원하지 않는 Kie.ai Chat 모델입니다: {}", model_id)
    })?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("BlogPosterClient/0.6")
        .build()
        .map_err(|e| format!("NETWORK_ERROR|HTTP 클라이언트 초기화 실패.|{}", e))?;
    let payload = build_kie_chat_payload(&model, prompt, reasoning_effort);
    let resp = client
        .post(&model.endpoint)
        .header("Authorization", format!("Bearer {}", key))
        .header("Content-Type", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai Chat API 연결에 실패했습니다.|{}", e))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("NETWORK_ERROR|Kie.ai 응답 본문 읽기 실패.|{}", e))?;
    if !status.is_success() {
        if let Ok(v) = serde_json::from_str::<Value>(&body) {
            if let Some(err) = check_error_json(&v) {
                return Err(err);
            }
        }
        return Err(map_kie_error(Some(status.as_u16() as i64), &body.chars().take(320).collect::<String>()));
    }
    parse_kie_chat_body(&model.wire_format, &body, &model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_six_companies_and_resolves_dotted_aliases() {
        let models = list_kie_chat_models();
        assert_eq!(models.len(), 19);
        for cid in ["anthropic", "openai", "google", "xai", "deepseek", "moonshot"] {
            assert!(models.iter().any(|m| m.company_id == cid), "missing company {}", cid);
        }
        assert_eq!(find_kie_chat_model("gpt-6.3-astra").unwrap().id, "gpt-6-3-astra");
        assert_eq!(find_kie_chat_model("CLAUDE-OPUS-5-6").unwrap().wire_format, "anthropic_messages");
        assert_eq!(find_kie_chat_model("gemini-4-neon").unwrap().wire_format, "openai_chat");
    }

    #[test]
    fn build_payload_respects_wire_format_and_reasoning_effort_rules() {
        let claude = find_kie_chat_model("claude-fable-5-2").unwrap();
        let cp = build_kie_chat_payload(&claude, "hello", Some("high"));
        assert_eq!(cp["model"], "claude-fable-5-2");
        assert_eq!(cp["stream"], false);
        assert_eq!(cp["output_config"]["effort"], "high");
        assert_eq!(cp["max_tokens"], 32768);
        assert!(cp.get("temperature").is_none());
        assert!(cp.get("thinking").is_none());

        let cp_auto = build_kie_chat_payload(&claude, "hello", Some("auto"));
        assert!(cp_auto.get("output_config").is_none());
        assert_eq!(cp_auto["max_tokens"], 16384);

        let claude55 = find_kie_chat_model("claude-opus-5-5").unwrap();
        assert_eq!(build_kie_chat_payload(&claude55, "hi", Some("low"))["thinkingFlag"], false);
        assert_eq!(build_kie_chat_payload(&claude55, "hi", Some("max"))["thinkingFlag"], true);

        let gpt = find_kie_chat_model("gpt-6-3-astra").unwrap();
        let gp = build_kie_chat_payload(&gpt, "hello", Some("xhigh"));
        assert_eq!(gp["model"], "gpt-6-3-astra");
        assert_eq!(gp["input"], "hello");
        assert_eq!(gp["reasoning"]["effort"], "xhigh");

        let kimi = find_kie_chat_model("kimi-k3-1-pro").unwrap();
        assert_eq!(build_kie_chat_payload(&kimi, "hi", Some("max"))["reasoning"]["effort"], "high");

        let gem = find_kie_chat_model("gemini-4-neon").unwrap();
        let gmp = build_kie_chat_payload(&gem, "hello", Some("medium"));
        assert!(gmp.get("model").is_none());
        assert_eq!(gmp["messages"][0]["content"], "hello");
        assert_eq!(gmp["reasoning_effort"], "high");
        assert!(build_kie_chat_payload(&gem, "hello", None).get("reasoning_effort").is_none());
    }

    #[test]
    fn parse_json_and_sse_for_all_three_wire_formats() {
        let claude = find_kie_chat_model("claude-opus-5-6").unwrap();
        let c_json = r#"{"content":[{"type":"thinking","thinking":"..."},{"type":"text","text":"OK_CLAUDE"}],"usage":{"input_tokens":1000,"output_tokens":2000}}"#;
        let cr = parse_kie_chat_body("anthropic_messages", c_json, &claude).unwrap();
        assert_eq!(cr.text, "OK_CLAUDE");
        assert!(cr.credits_consumed.unwrap() > 0.0);

        let c_sse = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"HI_\"}}\n\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"SSE\"}}\n";
        let cs = parse_kie_chat_body("anthropic_messages", c_sse, &claude).unwrap();
        assert_eq!(cs.text, "HI_SSE");

        let gpt = find_kie_chat_model("gpt-6-3-astra").unwrap();
        let g_json = r#"{"output":[{"content":[{"type":"output_text","text":"OK_GPT"}]}],"usage":{"input_tokens":500,"output_tokens":1000},"credits_consumed":2.64}"#;
        let gr = parse_kie_chat_body("openai_responses", g_json, &gpt).unwrap();
        assert_eq!(gr.text, "OK_GPT");
        assert_eq!(gr.credits_consumed, Some(2.64));

        let g_sse = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"A\"}\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"B\"}\ndata: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"input_tokens\":100,\"output_tokens\":200}}}\n";
        let gs = parse_kie_chat_body("openai_responses", g_sse, &gpt).unwrap();
        assert_eq!(gs.text, "AB");
        assert_eq!(gs.input_tokens, Some(100));

        let gem = find_kie_chat_model("gemini-4-neon").unwrap();
        let gm_json = r#"{"choices":[{"message":{"content":"OK_GEMINI"}}],"usage":{"prompt_tokens":400,"completion_tokens":800}}"#;
        let gmr = parse_kie_chat_body("openai_chat", gm_json, &gem).unwrap();
        assert_eq!(gmr.text, "OK_GEMINI");
        assert!(format_kie_usage_summary(&gmr, &gem).contains("cr"));
    }

    #[test]
    fn detects_kie_http_200_error_envelopes() {
        let model = find_kie_chat_model("claude-sonnet-5-6").unwrap();
        let e1 = parse_kie_chat_body("anthropic_messages", r#"{"code":402,"msg":"insufficient credits"}"#, &model).unwrap_err();
        assert!(e1.starts_with("KIE_CREDITS|"));
        let e2 = parse_kie_chat_body("anthropic_messages", r#"{"code":401,"msg":"bad key"}"#, &model).unwrap_err();
        assert!(e2.starts_with("KIE_AUTH|"));
    }
}

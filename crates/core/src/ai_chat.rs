//! Pure AI Companion chat logic: provider request builders (Ollama, Gemini, OpenAI-compatible),
//! streaming NDJSON/SSE & non-streaming response parsers, UTF-8-safe chunk line splitting,
//! local Ollama model discovery, RTL detection, history trimming, and clipboard quick prompts.
use crate::config::{CompanionCfg, CompanionProvider};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Maximum characters taken from clipboard into a quick prompt so tiny local models stay snappy.
pub const MAX_CLIP_CHARS: usize = 6_000;

/// Maximum non-error messages sent as conversational context.
pub const MAX_HISTORY: usize = 12;

/// Maximum non-error messages kept on disk when history persistence is enabled.
pub const MAX_SAVED_HISTORY: usize = 40;

/// Default concise system prompt when the user leaves the custom prompt empty.
pub const DEFAULT_SYSTEM_PROMPT: &str =
    "You are Smooth Companion, a helpful, concise desktop assistant living in the Windows taskbar. Reply clearly and concisely in the same language the user writes in.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub error: bool,
    /// When `true`, the bubble may show a quick `Undo` button if an agent config snapshot is active.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undoable: bool,
    /// Optional Smooth settings page / panel shortcut attached to an offline guide answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_page: Option<crate::agent::AgentPage>,
    /// Optional interactive app launch buttons when multiple apps match a launch request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<crate::agent::AppChoice>,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: ChatRole::User, text: text.into(), error: false, undoable: false, open_page: None, choices: vec![] }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self { role: ChatRole::Assistant, text: text.into(), error: false, undoable: false, open_page: None, choices: vec![] }
    }

    pub fn err(text: impl Into<String>) -> Self {
        Self { role: ChatRole::Assistant, text: text.into(), error: true, undoable: false, open_page: None, choices: vec![] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickPrompt {
    SendClipboard,
    Translate,
    Explain,
    Summarize,
}

/// A fully prepared HTTP JSON request ready to execute in `smooth-platform::web`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// Only loopback `http://` (localhost / 127.0.0.1 / ::1) may travel unencrypted.
    pub allow_http_local: bool,
}

/// Default model name for each provider when the setting is left blank.
pub fn default_model(p: CompanionProvider) -> &'static str {
    match p {
        CompanionProvider::BuiltIn => "offline",
        CompanionProvider::Ollama => "llama3.2",
        CompanionProvider::Gemini => "gemini-2.5-flash",
        CompanionProvider::OpenAi => "gpt-4o-mini",
    }
}

/// Default base endpoint URL for each provider when the setting is left blank.
pub fn default_endpoint(p: CompanionProvider) -> &'static str {
    match p {
        CompanionProvider::BuiltIn => "",
        CompanionProvider::Ollama => "http://127.0.0.1:11434",
        CompanionProvider::Gemini => "https://generativelanguage.googleapis.com",
        CompanionProvider::OpenAi => "https://api.openai.com/v1",
    }
}

/// Effective model identifier (configured or default).
pub fn effective_model(cfg: &CompanionCfg) -> String {
    let m = cfg.model.trim();
    if m.is_empty() {
        default_model(cfg.provider).into()
    } else {
        m.into()
    }
}

/// Effective base endpoint URL (configured or default), trimmed of trailing slashes.
pub fn effective_endpoint(cfg: &CompanionCfg) -> String {
    let e = cfg.endpoint.trim().trim_end_matches('/');
    if e.is_empty() {
        default_endpoint(cfg.provider).into()
    } else {
        e.into()
    }
}

/// Returns whether a URL targets a local loopback host (`localhost`, `127.0.0.1`, `[::1]`).
pub fn is_local_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if let Some(inner) = authority.strip_prefix('[') { inner.split(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

/// Whether this configuration speaks the OpenAI-compatible `/v1/chat/completions` protocol.
/// True for `OpenAi`, and also when `Ollama` is pointed at an OpenAI-compatible `/v1` endpoint
/// (such as LM Studio, llama.cpp, vLLM, or Ollama's own `/v1` server).
pub fn uses_openai_protocol(cfg: &CompanionCfg) -> bool {
    if cfg.provider == CompanionProvider::OpenAi {
        return true;
    }
    if cfg.provider == CompanionProvider::Ollama {
        let base = effective_endpoint(cfg);
        return base.ends_with("/v1") || base.ends_with("/v1/chat/completions") || base.ends_with("/chat/completions");
    }
    false
}

/// Wire protocol used to format requests and parse streaming/non-streaming responses.
pub fn effective_wire_provider(cfg: &CompanionCfg) -> CompanionProvider {
    if uses_openai_protocol(cfg) {
        CompanionProvider::OpenAi
    } else {
        cfg.provider
    }
}

/// Returns the local model listing URL (`GET .../api/tags` for native Ollama, or `GET .../models`
/// for local OpenAI-compatible `/v1` servers such as LM Studio and llama.cpp).
pub fn ollama_tags_url(cfg: &CompanionCfg) -> String {
    let base = effective_endpoint(cfg);
    if uses_openai_protocol(cfg) {
        let root = base.strip_suffix("/chat/completions").unwrap_or(&base).trim_end_matches('/');
        return format!("{root}/models");
    }
    let root = base.strip_suffix("/api/chat").or_else(|| base.strip_suffix("/api/generate")).unwrap_or(&base).trim_end_matches('/');
    format!("{root}/api/tags")
}

/// Parses either Ollama's `/api/tags` (`{"models":[{"name":...}]}`) or OpenAI's `/v1/models`
/// (`{"data":[{"id":...}]}`) JSON response into sorted local model names.
pub fn parse_ollama_tags(json_str: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(json_str) else { return vec![] };
    let mut names: Vec<String> = if let Some(list) = v.get("models").and_then(Value::as_array) {
        list.iter().filter_map(|m| m.get("name").and_then(Value::as_str)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    } else if let Some(list) = v.get("data").and_then(Value::as_array) {
        list.iter().filter_map(|m| m.get("id").and_then(Value::as_str)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    } else {
        vec![]
    };
    names.sort();
    names.dedup();
    names
}

/// Keeps the most recent non-error conversation messages up to `limit`.
pub fn recent_history(messages: &[ChatMessage], limit: usize) -> Vec<&ChatMessage> {
    let clean: Vec<&ChatMessage> = messages.iter().filter(|m| !m.error && !m.text.trim().is_empty()).collect();
    let skip = clean.len().saturating_sub(limit);
    clean[skip..].to_vec()
}

/// Returns the non-error messages worth persisting on disk (`chat.json`).
pub fn saved_history(messages: &[ChatMessage]) -> Vec<ChatMessage> {
    recent_history(messages, MAX_SAVED_HISTORY).into_iter().map(|m| ChatMessage { undoable: false, choices: vec![], ..m.clone() }).collect()
}

/// Builds the effective system prompt, combining any custom personality with the user's preferred name.
pub fn system_prompt(cfg: &CompanionCfg, user_name: &str) -> String {
    let base = if cfg.system_prompt.trim().is_empty() { DEFAULT_SYSTEM_PROMPT } else { cfg.system_prompt.trim() };
    let name = user_name.trim();
    if name.is_empty() {
        base.to_string()
    } else {
        format!("{base} The user's name is {name}; address them naturally by name when appropriate.")
    }
}

/// Builds a streaming HTTP POST request for the selected provider and conversation history.
/// Returns a translatable error key if configuration is incomplete or invalid.
pub fn build_request(cfg: &CompanionCfg, messages: &[ChatMessage], user_name: &str) -> Result<HttpRequest, &'static str> {
    let history = recent_history(messages, MAX_HISTORY);
    if history.is_empty() {
        return Err("Write a message first");
    }
    let model = effective_model(cfg);
    let base = effective_endpoint(cfg);
    let key = cfg.api_key.trim();
    let system = system_prompt(cfg, user_name);

    if !base.starts_with("https://") && !(base.starts_with("http://") && is_local_url(&base)) {
        return Err("Only https:// or local http://localhost endpoints are allowed");
    }

    match effective_wire_provider(cfg) {
        CompanionProvider::BuiltIn => Err("Built-in mode runs offline"),
        CompanionProvider::Ollama => {
            let root = base.strip_suffix("/api/chat").or_else(|| base.strip_suffix("/api/generate")).unwrap_or(&base).trim_end_matches('/');
            let url = format!("{root}/api/chat");
            let mut msgs = vec![json!({ "role": "system", "content": system })];
            for m in history {
                let role = if m.role == ChatRole::User { "user" } else { "assistant" };
                msgs.push(json!({ "role": role, "content": m.text }));
            }
            let body = json!({ "model": model, "stream": true, "messages": msgs }).to_string();
            let mut headers = vec![];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}")));
            }
            Ok(HttpRequest { url, headers, body, allow_http_local: true })
        }
        CompanionProvider::Gemini => {
            if key.is_empty() {
                return Err("Add your Gemini API key in Settings");
            }
            let root = base.strip_suffix("/v1beta").unwrap_or(&base).trim_end_matches('/');
            let clean_model = model.strip_prefix("models/").unwrap_or(&model);
            let url = format!("{root}/v1beta/models/{clean_model}:streamGenerateContent?alt=sse");
            let contents: Vec<Value> = history
                .iter()
                .map(|m| {
                    let role = if m.role == ChatRole::User { "user" } else { "model" };
                    json!({ "role": role, "parts": [{ "text": m.text }] })
                })
                .collect();
            let body = json!({
                "system_instruction": { "parts": [{ "text": system }] },
                "contents": contents,
            })
            .to_string();
            let headers = vec![("x-goog-api-key".into(), key.to_string())];
            Ok(HttpRequest { url, headers, body, allow_http_local: false })
        }
        CompanionProvider::OpenAi => {
            if key.is_empty() && !is_local_url(&base) {
                return Err("Add your API key in Settings");
            }
            let url = if base.ends_with("/chat/completions") { base } else { format!("{base}/chat/completions") };
            let mut msgs = vec![json!({ "role": "system", "content": system })];
            for m in history {
                let role = if m.role == ChatRole::User { "user" } else { "assistant" };
                msgs.push(json!({ "role": role, "content": m.text }));
            }
            let body = json!({ "model": model, "stream": true, "messages": msgs }).to_string();
            let mut headers = vec![];
            if !key.is_empty() {
                headers.push(("Authorization".into(), format!("Bearer {key}")));
            }
            Ok(HttpRequest { url, headers, body, allow_http_local: true })
        }
    }
}

/// Extracts a concise human-readable error message from a JSON error body if present.
pub fn extract_error(body: &str) -> Option<String> {
    let v = serde_json::from_str::<Value>(body).ok()?;
    if let Some(msg) = v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
        let s = msg.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(msg) = v.get("error").and_then(Value::as_str) {
        let s = msg.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    if let Some(msg) = v.get("detail").and_then(Value::as_str) {
        let s = msg.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    None
}

/// Incrementally splits raw byte chunks into complete UTF-8 lines without splitting multi-byte
/// characters (such as Arabic or CJK) across network read boundaries.
#[derive(Default)]
pub struct LineStream {
    buf: Vec<u8>,
}

impl LineStream {
    /// Appends raw bytes and returns every complete line terminated by `\n`.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(bytes);
        let mut lines = vec![];
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let mut line_bytes = self.buf.drain(..=pos).collect::<Vec<u8>>();
            while matches!(line_bytes.last(), Some(b'\n' | b'\r')) {
                line_bytes.pop();
            }
            lines.push(String::from_utf8_lossy(&line_bytes).into_owned());
        }
        lines
    }

    /// Flushes any trailing unterminated line at EOF.
    pub fn finish(&mut self) -> Option<String> {
        if self.buf.is_empty() {
            return None;
        }
        let mut rest = std::mem::take(&mut self.buf);
        while matches!(rest.last(), Some(b'\n' | b'\r')) {
            rest.pop();
        }
        let s = String::from_utf8_lossy(&rest).into_owned();
        (!s.is_empty()).then_some(s)
    }
}

/// Parses one streaming NDJSON (Ollama) or SSE `data:` (Gemini / OpenAI) line into an incremental text delta.
/// Returns `Ok(None)` for keep-alives, empty lines, metadata frames, or `[DONE]`.
pub fn parse_stream_line(provider: CompanionProvider, raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') || trimmed.starts_with("event:") {
        return Ok(None);
    }
    let payload = match trimmed.strip_prefix("data:") {
        Some(rest) => rest.trim(),
        None => trimmed,
    };
    if payload.is_empty() || payload == "[DONE]" {
        return Ok(None);
    }
    let Ok(v) = serde_json::from_str::<Value>(payload) else {
        return Ok(None);
    };
    if let Some(err) = extract_error(payload) {
        return Err(err);
    }
    let delta = match provider {
        CompanionProvider::BuiltIn => None,
        CompanionProvider::Ollama => v.get("message").and_then(|m| m.get("content")).and_then(Value::as_str).or_else(|| v.get("response").and_then(Value::as_str)).map(str::to_string),
        CompanionProvider::Gemini => v
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
            .map(|parts| parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("")),
        CompanionProvider::OpenAi => {
            v.get("choices").and_then(Value::as_array).and_then(|c| c.first()).and_then(|c| c.get("delta").or_else(|| c.get("message"))).and_then(|m| m.get("content")).and_then(|c| {
                if let Some(s) = c.as_str() {
                    Some(s.to_string())
                } else {
                    c.as_array().map(|parts| parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join(""))
                }
            })
        }
    };
    Ok(delta.filter(|s| !s.is_empty()))
}

/// Parses a complete non-streaming HTTP 200 JSON response body into the assistant's reply text.
pub fn parse_response(provider: CompanionProvider, body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "Unexpected response from AI provider".to_string())?;
    if let Some(err) = extract_error(body) {
        return Err(err);
    }
    let text = match provider {
        CompanionProvider::BuiltIn => None,
        CompanionProvider::Ollama => v.get("message").and_then(|m| m.get("content")).and_then(Value::as_str).or_else(|| v.get("response").and_then(Value::as_str)).map(str::to_string),
        CompanionProvider::Gemini => v
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
            .map(|parts| parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("")),
        CompanionProvider::OpenAi => v.get("choices").and_then(Value::as_array).and_then(|c| c.first()).and_then(|c| c.get("message")).and_then(|m| m.get("content")).and_then(|c| {
            if let Some(s) = c.as_str() {
                Some(s.to_string())
            } else {
                c.as_array().map(|parts| parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join(""))
            }
        }),
    };
    let reply = text.unwrap_or_default().trim().to_string();
    if reply.is_empty() {
        Err("The AI returned an empty answer".into())
    } else {
        Ok(reply)
    }
}

/// Detects whether text is predominantly Arabic script so smart quick-translation picks the opposite language.
pub fn is_mostly_arabic(text: &str) -> bool {
    let (mut ar, mut letters) = (0usize, 0usize);
    for ch in text.chars() {
        if ('\u{0600}'..='\u{06FF}').contains(&ch) || ('\u{0750}'..='\u{077F}').contains(&ch) || ('\u{08A0}'..='\u{08FF}').contains(&ch) {
            ar += 1;
            letters += 1;
        } else if ch.is_alphabetic() {
            letters += 1;
        }
    }
    letters > 0 && ar * 2 >= letters
}

/// Detects whether a chat message should render right-to-left (Arabic / Hebrew).
pub fn is_rtl(text: &str) -> bool {
    let (mut rtl, mut letters) = (0usize, 0usize);
    for ch in text.chars() {
        if ('\u{0590}'..='\u{05FF}').contains(&ch) || ('\u{0600}'..='\u{06FF}').contains(&ch) || ('\u{0750}'..='\u{077F}').contains(&ch) || ('\u{08A0}'..='\u{08FF}').contains(&ch) {
            rtl += 1;
            letters += 1;
        } else if ch.is_alphabetic() {
            letters += 1;
        }
    }
    letters > 0 && rtl * 2 >= letters
}

/// Formats a clipboard / quick-action prompt cleanly with safe length capping.
pub fn format_quick_prompt(kind: QuickPrompt, raw: &str, preferred_target: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let clipped: String = trimmed.chars().take(MAX_CLIP_CHARS).collect();
    let prompt = match kind {
        QuickPrompt::SendClipboard => clipped,
        QuickPrompt::Translate => {
            let target = if is_mostly_arabic(&clipped) {
                "English"
            } else if !preferred_target.is_empty() && !preferred_target.eq_ignore_ascii_case("English") {
                preferred_target
            } else {
                "Arabic"
            };
            format!("Translate the following text into natural {target}. Reply with only the translation:\n\n{clipped}")
        }
        QuickPrompt::Explain => format!("Explain this clearly and concisely:\n\n{clipped}"),
        QuickPrompt::Summarize => format!("Summarize the key points briefly:\n\n{clipped}"),
    };
    Some(prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: ChatRole, text: &str) -> ChatMessage {
        ChatMessage { role, text: text.into(), error: false, undoable: false, open_page: None, choices: vec![] }
    }

    #[test]
    fn builds_ollama_request_and_parses_chat_and_tags() {
        let cfg = CompanionCfg { provider: CompanionProvider::Ollama, ..Default::default() };
        assert_eq!(cfg.provider, CompanionProvider::Ollama);
        let req = build_request(&cfg, &[msg(ChatRole::User, "Hello")], "Alex").unwrap();
        assert_eq!(req.url, "http://127.0.0.1:11434/api/chat");
        assert!(req.allow_http_local);
        assert!(req.headers.is_empty());
        let v: Value = serde_json::from_str(&req.body).unwrap();
        assert_eq!(v["model"], "llama3.2");
        assert_eq!(v["stream"], true);
        assert_eq!(v["messages"].as_array().unwrap().len(), 2);
        assert!(v["messages"][0]["content"].as_str().unwrap().contains("Alex"));
        assert!(!system_prompt(&cfg, "   ").contains("user's name"));

        let reply = parse_response(CompanionProvider::Ollama, r#"{"message":{"role":"assistant","content":"  Hi there!  "}}"#).unwrap();
        assert_eq!(reply, "Hi there!");

        let tags = parse_ollama_tags(r#"{"models":[{"name":"qwen2.5:7b"},{"name":"llama3.2:latest"},{"name":"qwen2.5:7b"}]}"#);
        assert_eq!(tags, vec!["llama3.2:latest", "qwen2.5:7b"]);
    }

    #[test]
    fn builds_gemini_request_with_header_key_and_parses_candidates() {
        let mut cfg = CompanionCfg { provider: CompanionProvider::Gemini, ..Default::default() };
        assert!(build_request(&cfg, &[msg(ChatRole::User, "Hi")], "").is_err());

        cfg.api_key = "test-gemini-key".into();
        let req = build_request(&cfg, &[msg(ChatRole::User, "Hi"), msg(ChatRole::Assistant, "Hey"), msg(ChatRole::User, "2+2?")], "Alex").unwrap();
        assert_eq!(req.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:streamGenerateContent?alt=sse");
        assert!(!req.allow_http_local);
        assert_eq!(req.headers, vec![("x-goog-api-key".into(), "test-gemini-key".into())]);
        let v: Value = serde_json::from_str(&req.body).unwrap();
        assert_eq!(v["contents"][1]["role"], "model");
        assert!(v["system_instruction"]["parts"][0]["text"].as_str().unwrap().contains("Alex"));

        let reply = parse_response(CompanionProvider::Gemini, r#"{"candidates":[{"content":{"parts":[{"text":"Four"},{"text":" (4)"}]}}]}"#).unwrap();
        assert_eq!(reply, "Four (4)");
    }

    #[test]
    fn builds_openai_compatible_request_for_remote_and_local_endpoints() {
        let mut cfg = CompanionCfg { provider: CompanionProvider::OpenAi, ..Default::default() };
        assert!(build_request(&cfg, &[msg(ChatRole::User, "Hi")], "").is_err());

        // Local OpenAI-compatible server (e.g. LM Studio) works without an API key.
        cfg.endpoint = "http://localhost:1234/v1/".into();
        cfg.model = "local-model".into();
        let local = build_request(&cfg, &[msg(ChatRole::User, "Hi")], "Alex").unwrap();
        assert_eq!(local.url, "http://localhost:1234/v1/chat/completions");
        assert!(local.headers.is_empty());
        assert_eq!(ollama_tags_url(&cfg), "http://localhost:1234/v1/models");

        // Pointing the Ollama tab at any `/v1` OpenAI-compatible local server (e.g. LM Studio or Ollama `/v1`)
        // automatically speaks `/v1/chat/completions` and `/v1/models` instead of returning 404 on `/v1/api/chat`.
        let v1_local = CompanionCfg { provider: CompanionProvider::Ollama, endpoint: "http://127.0.0.1:1234/v1".into(), ..Default::default() };
        assert!(uses_openai_protocol(&v1_local));
        assert_eq!(effective_wire_provider(&v1_local), CompanionProvider::OpenAi);
        let v1_req = build_request(&v1_local, &[msg(ChatRole::User, "Hello")], "Alex").unwrap();
        assert_eq!(v1_req.url, "http://127.0.0.1:1234/v1/chat/completions");
        assert!(v1_req.headers.is_empty());
        assert_eq!(ollama_tags_url(&v1_local), "http://127.0.0.1:1234/v1/models");
        assert_eq!(parse_ollama_tags(r#"{"object":"list","data":[{"id":"local-model"},{"id":"qwen2.5"}]}"#), vec!["local-model", "qwen2.5"]);
        assert_eq!(extract_error(r#"{"detail":"Model not loaded"}"#).as_deref(), Some("Model not loaded"));

        // Remote OpenAI-compatible server requires HTTPS and Bearer key.
        cfg.endpoint = "https://openrouter.ai/api/v1".into();
        cfg.api_key = "sk-test".into();
        let remote = build_request(&cfg, &[msg(ChatRole::User, "Hi")], "").unwrap();
        assert_eq!(remote.url, "https://openrouter.ai/api/v1/chat/completions");
        assert_eq!(remote.headers, vec![("Authorization".into(), "Bearer sk-test".into())]);

        let reply = parse_response(CompanionProvider::OpenAi, r#"{"choices":[{"message":{"content":"Hello from OpenAI"}}]}"#).unwrap();
        assert_eq!(reply, "Hello from OpenAI");
    }

    #[test]
    fn parses_streaming_lines_across_all_providers_and_utf8_boundaries() {
        assert_eq!(parse_stream_line(CompanionProvider::Ollama, r#"{"message":{"content":"مرحب"},"done":false}"#).unwrap().as_deref(), Some("مرحب"));
        assert_eq!(parse_stream_line(CompanionProvider::Ollama, r#"{"message":{"content":""},"done":true}"#).unwrap(), None);

        assert_eq!(parse_stream_line(CompanionProvider::OpenAi, r#"data: {"choices":[{"delta":{"content":"Hi "}}]}"#).unwrap().as_deref(), Some("Hi "));
        assert_eq!(parse_stream_line(CompanionProvider::OpenAi, "data: [DONE]").unwrap(), None);
        assert_eq!(parse_stream_line(CompanionProvider::OpenAi, ": keep-alive").unwrap(), None);

        assert_eq!(parse_stream_line(CompanionProvider::Gemini, r#"data: {"candidates":[{"content":{"parts":[{"text":"السلام"}]}}]}"#).unwrap().as_deref(), Some("السلام"));
        assert!(parse_stream_line(CompanionProvider::Gemini, r#"data: {"error":{"message":"Quota exceeded"}}"#).is_err());

        // Split multi-byte Arabic UTF-8 bytes mid-character across TCP chunks.
        let wire = "data: {\"choices\":[{\"delta\":{\"content\":\"صباح الخير\"}}]}\r\ndata: [DONE]\n";
        let raw = wire.as_bytes();
        let mut stream = LineStream::default();
        let mut lines = vec![];
        for chunk in raw.chunks(5) {
            lines.extend(stream.push(chunk));
        }
        if let Some(last) = stream.finish() {
            lines.push(last);
        }
        assert_eq!(lines.len(), 2);
        assert_eq!(parse_stream_line(CompanionProvider::OpenAi, &lines[0]).unwrap().as_deref(), Some("صباح الخير"));
        assert_eq!(parse_stream_line(CompanionProvider::OpenAi, &lines[1]).unwrap(), None);
    }

    #[test]
    fn rejects_non_local_http_endpoints_and_extracts_api_errors() {
        let cfg = CompanionCfg { provider: CompanionProvider::Ollama, endpoint: "http://192.168.1.50:11434".into(), ..Default::default() };
        assert!(build_request(&cfg, &[msg(ChatRole::User, "Hi")], "").is_err());

        assert_eq!(extract_error(r#"{"error":{"message":"Invalid API key"}}"#).as_deref(), Some("Invalid API key"));
        assert_eq!(extract_error(r#"{"error":"model 'foo' not found"}"#).as_deref(), Some("model 'foo' not found"));
    }

    #[test]
    fn rtl_detection_quick_prompts_and_saved_history_work_cleanly() {
        assert!(is_rtl("صباح الخير، أتمنى لك يوماً سعيداً!"));
        assert!(!is_rtl("Good morning, hope your day goes smoothly!"));

        let to_ar = format_quick_prompt(QuickPrompt::Translate, "Good morning", "Arabic").unwrap();
        assert!(to_ar.contains("natural Arabic"));
        let to_en = format_quick_prompt(QuickPrompt::Translate, "مرحبا بك في المنزل", "Arabic").unwrap();
        assert!(to_en.contains("natural English"));
        assert!(format_quick_prompt(QuickPrompt::SendClipboard, "   ", "Arabic").is_none());

        let mut list = vec![];
        for i in 0..50 {
            list.push(ChatMessage { role: ChatRole::User, text: format!("m{i}"), error: i % 5 == 0, undoable: false, open_page: None, choices: vec![] });
        }
        let trimmed = recent_history(&list, MAX_HISTORY);
        assert_eq!(trimmed.len(), MAX_HISTORY);
        assert!(trimmed.iter().all(|m| !m.error));

        let saved = saved_history(&list);
        assert_eq!(saved.len(), MAX_SAVED_HISTORY);
        assert!(saved.iter().all(|m| !m.error));
        let round: Vec<ChatMessage> = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(round, saved);
    }
}

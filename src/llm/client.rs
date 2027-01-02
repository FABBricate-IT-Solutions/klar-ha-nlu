use super::endpoint::{LlmEndpoint, LlmProviderKind};
use super::sse::{delta_has_reasoning, delta_text, delta_tool_calls, SseBuf};
use super::target::GuardedResolver;
use super::think::{strip_think_tags, ThinkStreamFilter};
use super::types::{
    ChatRequest, CompletionTurn, LlmError, SanitizedChat, TokenUsage, ToolCallAssembler, UpstreamChat, UpstreamCompletion, UpstreamMessage,
};
use futures_util::StreamExt;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const MAX_MODELS: usize = 500;
const MAX_MODEL_ID: usize = 256;

#[derive(Clone)]
pub struct LlmClient {
    http: reqwest::Client,
    endpoint: LlmEndpoint,
}

fn http_client(timeout: Duration, connect_timeout: Duration) -> Result<reqwest::Client, LlmError> {
    http_client_with(timeout, connect_timeout, GuardedResolver::system())
}

/// Names are resolved through `resolver`, which refuses the ones that point at a blocked
/// address. Redirects are not followed, so the first host is the only host.
fn http_client_with(timeout: Duration, connect_timeout: Duration, resolver: GuardedResolver) -> Result<reqwest::Client, LlmError> {
    reqwest::Client::builder()
        .tcp_nodelay(true)
        .timeout(timeout)
        .connect_timeout(connect_timeout)
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(Arc::new(resolver))
        .build()
        .map_err(|_| LlmError::Transport)
}

/// One process-wide client for chat / stream / model list (reqwest::Client is an Arc).
fn shared_http() -> Result<reqwest::Client, LlmError> {
    static CELL: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CELL.get() {
        return Ok(client.clone());
    }
    let built = http_client(Duration::from_secs(120), Duration::from_secs(10))?;
    Ok(CELL.get_or_init(|| built).clone())
}

impl LlmClient {
    pub fn new(endpoint: LlmEndpoint) -> Result<Self, LlmError> {
        Ok(Self { http: shared_http()?, endpoint })
    }
}

pub async fn chat(endpoint: &LlmEndpoint, request: ChatRequest) -> Result<String, LlmError> {
    let turn = chat_turn(endpoint, request).await?;
    if turn.text.is_empty() && turn.tool_calls.is_empty() {
        Err(LlmError::Response)
    } else {
        Ok(turn.text)
    }
}

pub async fn chat_turn(endpoint: &LlmEndpoint, request: ChatRequest) -> Result<CompletionTurn, LlmError> {
    LlmClient::new(endpoint.clone())?.complete_turn(request).await
}

pub async fn chat_stream<F>(endpoint: &LlmEndpoint, request: ChatRequest, mut on_delta: F) -> Result<String, LlmError>
where
    F: FnMut(&str) -> bool,
{
    let turn = chat_stream_turn(endpoint, request, &mut on_delta).await?;
    if turn.text.is_empty() && turn.tool_calls.is_empty() {
        Err(LlmError::Response)
    } else {
        Ok(turn.text)
    }
}

/// `on_delta` returns `false` to abort the upstream stream (client disconnect).
pub async fn chat_stream_turn<F>(endpoint: &LlmEndpoint, request: ChatRequest, mut on_delta: F) -> Result<CompletionTurn, LlmError>
where
    F: FnMut(&str) -> bool,
{
    LlmClient::new(endpoint.clone())?.stream_turn(request, &mut on_delta).await
}

pub async fn list_models(endpoint: &LlmEndpoint) -> Result<Vec<String>, LlmError> {
    if endpoint.is_native_local() {
        return Ok(super::local::global_local_llm().status().models.into_iter().map(|m| m.key).collect());
    }
    list_models_with_http(endpoint, shared_http()?).await
}

#[cfg(test)]
pub(crate) async fn list_models_with(endpoint: &LlmEndpoint, resolver: GuardedResolver) -> Result<Vec<String>, LlmError> {
    let http = http_client_with(Duration::from_secs(20), Duration::from_secs(8), resolver)?;
    list_models_with_http(endpoint, http).await
}

async fn list_models_with_http(endpoint: &LlmEndpoint, http: reqwest::Client) -> Result<Vec<String>, LlmError> {
    let mut last_err = LlmError::Response;
    let mut saw_empty = false;
    for url in model_list_urls(&endpoint.base_url) {
        match list_models_at(&http, endpoint, &url).await {
            Ok(ids) if !ids.is_empty() => return Ok(ids),
            Ok(_) => saw_empty = true,
            Err(err) => last_err = err,
        }
    }
    if saw_empty {
        Ok(Vec::new())
    } else {
        Err(last_err)
    }
}

pub(crate) fn model_list_urls(base_url: &str) -> Vec<String> {
    let base = base_url.trim_end_matches('/');
    let mut urls = vec![format!("{base}/models")];
    if let Some(root) = base.strip_suffix("/api/v1") {
        let alt = format!("{root}/v1/models");
        if !urls.contains(&alt) {
            urls.push(alt);
        }
    } else if let Some(root) = base.strip_suffix("/v1") {
        let alt = format!("{root}/api/v1/models");
        if !urls.contains(&alt) {
            urls.push(alt);
        }
    }
    urls
}

async fn list_models_at(http: &reqwest::Client, endpoint: &LlmEndpoint, url: &str) -> Result<Vec<String>, LlmError> {
    let req = apply_provider_headers(http.get(url), endpoint);
    let response = req.send().await.map_err(LlmError::from)?;
    let status = response.status();
    if !status.is_success() {
        return Err(LlmError::Upstream(status.as_u16()));
    }
    let parsed: Value = response.json().await.map_err(|_| LlmError::Response)?;
    Ok(parse_model_ids(&parsed))
}

fn parse_model_ids(value: &Value) -> Vec<String> {
    let rows =
        value.as_array().or_else(|| value.get("data").and_then(Value::as_array)).or_else(|| value.get("models").and_then(Value::as_array));
    let Some(rows) = rows else {
        return Vec::new();
    };
    let mut parsed = Vec::new();
    for row in rows {
        let raw = row
            .as_str()
            .map(str::to_string)
            .or_else(|| ["id", "name", "model"].iter().find_map(|key| row.get(*key).and_then(Value::as_str).map(str::to_string)));
        if let Some(id) = raw.and_then(|text| sanitize_model_id(&text)) {
            parsed.push((id, row_labels(row)));
        }
    }
    let chat: Vec<String> =
        parsed.iter().filter(|(_, labels)| labels.iter().any(|label| label == "chat")).map(|(id, _)| id.clone()).collect();
    let ids = if chat.is_empty() { parsed.into_iter().map(|(id, _)| id).collect() } else { chat };
    let mut unique = BTreeSet::new();
    for id in ids {
        if unique.len() >= MAX_MODELS {
            break;
        }
        unique.insert(id);
    }
    unique.into_iter().collect()
}

fn row_labels(row: &Value) -> Vec<String> {
    row.get("labels")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_ascii_lowercase).collect())
        .unwrap_or_default()
}

fn sanitize_model_id(raw: &str) -> Option<String> {
    let id = raw.trim();
    if id.is_empty() || id.len() > MAX_MODEL_ID || id.chars().any(char::is_control) {
        None
    } else {
        Some(id.to_string())
    }
}

impl LlmClient {
    pub async fn complete(&self, request: ChatRequest) -> Result<String, LlmError> {
        let turn = self.complete_turn(request).await?;
        if turn.text.is_empty() && turn.tool_calls.is_empty() {
            Err(LlmError::Response)
        } else {
            Ok(turn.text)
        }
    }

    pub async fn complete_turn(&self, request: ChatRequest) -> Result<CompletionTurn, LlmError> {
        if self.endpoint.is_native_local() {
            return super::local::complete_local_turn(&self.endpoint.model, self.endpoint.enable_thinking, request).await;
        }
        let body = request.sanitize()?;
        let response = self.send(&body, false).await?;
        let status = response.status();
        if !status.is_success() {
            return Err(LlmError::Upstream(status.as_u16()));
        }
        let parsed: UpstreamCompletion = response.json().await.map_err(|_| LlmError::Response)?;
        let message = parsed.choices.first().and_then(|choice| choice.message.as_ref());
        let raw_text = message.map(UpstreamMessage::text).unwrap_or_default();
        let saw_reasoning = message.is_some_and(UpstreamMessage::has_reasoning);
        let (text, leaked_think_tag) = if self.endpoint.enable_thinking { (raw_text, false) } else { strip_think_tags(&raw_text) };
        let tool_calls = message.map(UpstreamMessage::tool_calls).unwrap_or_default();
        if text.is_empty() && tool_calls.is_empty() {
            if saw_reasoning || leaked_think_tag {
                Err(LlmError::ThinkingTrap)
            } else {
                Err(LlmError::Response)
            }
        } else {
            Ok(CompletionTurn {
                text,
                tool_calls,
                usage: parsed.usage.as_ref().and_then(TokenUsage::from_upstream),
                leaked_think_tag,
                ..CompletionTurn::default()
            })
        }
    }

    pub async fn stream<F>(&self, request: ChatRequest, on_delta: &mut F) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool,
    {
        let turn = self.stream_turn(request, on_delta).await?;
        if turn.text.is_empty() && turn.tool_calls.is_empty() {
            Err(LlmError::Response)
        } else {
            Ok(turn.text)
        }
    }

    pub async fn stream_turn<F>(&self, request: ChatRequest, on_delta: &mut F) -> Result<CompletionTurn, LlmError>
    where
        F: FnMut(&str) -> bool,
    {
        if self.endpoint.is_native_local() {
            return super::local::stream_local_turn(&self.endpoint.model, self.endpoint.enable_thinking, request, on_delta).await;
        }
        let body = request.sanitize()?;
        let response = self.send(&body, true).await?;
        let status = response.status();
        if !status.is_success() {
            return Err(LlmError::Upstream(status.as_u16()));
        }
        let mut buf = SseBuf::default();
        let mut out = String::new();
        let mut assembler = ToolCallAssembler::default();
        let mut usage = None;
        let mut saw_reasoning = false;
        let mut think_filter = (!self.endpoint.enable_thinking).then(ThinkStreamFilter::new);
        let mut bytes = response.bytes_stream();
        while let Some(chunk) = bytes.next().await {
            let chunk = chunk.map_err(|_| LlmError::Transport)?;
            for data in buf.push(&chunk)? {
                if data == "[DONE]" {
                    flush_think_tail(&mut think_filter, &mut out, on_delta)?;
                    return finish_stream(out, assembler, usage, saw_reasoning, think_filter);
                }
                apply_sse_data(&data, &mut out, &mut assembler, &mut usage, &mut saw_reasoning, &mut think_filter, on_delta)?;
            }
        }
        for data in buf.finish()? {
            if data == "[DONE]" {
                break;
            }
            apply_sse_data(&data, &mut out, &mut assembler, &mut usage, &mut saw_reasoning, &mut think_filter, on_delta)?;
        }
        flush_think_tail(&mut think_filter, &mut out, on_delta)?;
        finish_stream(out, assembler, usage, saw_reasoning, think_filter)
    }

    async fn send(&self, body: &SanitizedChat, stream: bool) -> Result<reqwest::Response, LlmError> {
        let extra = self.endpoint.thinking_extras();
        let req = apply_provider_headers(
            self.http.post(self.endpoint.chat_url()).json(&UpstreamChat {
                model: &self.endpoint.model,
                messages: &body.messages,
                stream,
                temperature: body.temperature,
                max_tokens: body.max_tokens,
                tools: body.tools.as_deref(),
                tool_choice: body.tool_choice.as_ref(),
                chat_template_kwargs: extra.chat_template_kwargs,
                reasoning_effort: extra.reasoning_effort,
                thinking: extra.thinking,
                think: extra.think,
                extra_body: extra.extra_body,
            }),
            &self.endpoint,
        );
        req.send().await.map_err(LlmError::from)
    }
}

fn finish_stream(
    out: String,
    assembler: ToolCallAssembler,
    usage: Option<TokenUsage>,
    saw_reasoning: bool,
    think_filter: Option<ThinkStreamFilter>,
) -> Result<CompletionTurn, LlmError> {
    let leaked_think_tag = think_filter.as_ref().is_some_and(ThinkStreamFilter::saw_think);
    let tool_calls = assembler.finish();
    if out.is_empty() && tool_calls.is_empty() {
        if saw_reasoning || leaked_think_tag {
            Err(LlmError::ThinkingTrap)
        } else {
            Err(LlmError::Response)
        }
    } else {
        Ok(CompletionTurn { text: out, tool_calls, usage, leaked_think_tag, ..CompletionTurn::default() })
    }
}

fn flush_think_tail<F: FnMut(&str) -> bool>(
    think_filter: &mut Option<ThinkStreamFilter>,
    out: &mut String,
    on_delta: &mut F,
) -> Result<(), LlmError> {
    if let Some(filter) = think_filter.as_mut() {
        let tail = filter.finish();
        if !tail.is_empty() {
            out.push_str(&tail);
            if !on_delta(&tail) {
                return Err(LlmError::Transport);
            }
        }
    }
    Ok(())
}

fn apply_sse_data<F>(
    data: &str,
    out: &mut String,
    assembler: &mut ToolCallAssembler,
    usage: &mut Option<TokenUsage>,
    saw_reasoning: &mut bool,
    think_filter: &mut Option<ThinkStreamFilter>,
    on_delta: &mut F,
) -> Result<(), LlmError>
where
    F: FnMut(&str) -> bool,
{
    if let Some(found) = usage_from_data(data) {
        *usage = Some(found);
    }
    if delta_has_reasoning(data) {
        *saw_reasoning = true;
    }
    if let Some(delta) = delta_text(data) {
        let visible = match think_filter.as_mut() {
            Some(filter) => filter.push(&delta),
            None => delta,
        };
        if !visible.is_empty() {
            out.push_str(&visible);
            if !on_delta(&visible) {
                return Err(LlmError::Transport);
            }
        }
    }
    if let Some(calls) = delta_tool_calls(data) {
        assembler.push(&calls);
    }
    Ok(())
}

fn usage_from_data(data: &str) -> Option<TokenUsage> {
    let parsed: UpstreamCompletion = serde_json::from_str(data).ok()?;
    parsed.usage.as_ref().and_then(TokenUsage::from_upstream)
}

fn apply_provider_headers(mut req: reqwest::RequestBuilder, endpoint: &LlmEndpoint) -> reqwest::RequestBuilder {
    if endpoint.api_key.is_empty() {
        return req;
    }
    match endpoint.provider {
        LlmProviderKind::Anthropic => {
            req = req.header("x-api-key", &endpoint.api_key).header("anthropic-version", "2023-06-01");
            req
        }
        _ => req.bearer_auth(&endpoint.api_key),
    }
}

#[cfg(test)]
mod shared_http_tests {
    #[test]
    fn freestanding_paths_reuse_shared_http() {
        let src = include_str!("client.rs");
        assert!(src.contains("fn shared_http"));
        assert!(src.contains("http: shared_http()?"));
        assert!(src.contains("list_models_with_http(endpoint, shared_http()?)"));
        assert!(!src.contains("http_client(Duration::from_secs(120), Duration::from_secs(10))?,\n        endpoint"));
    }
}

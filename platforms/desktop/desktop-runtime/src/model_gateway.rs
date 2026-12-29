//! Client-side OpenAI-compatible model gateway ported from `SciArk.NativeCore/ModelGateway.cs`.
//!
//! Security policy:
//! - HTTPS mandatory except plain HTTP for `localhost`, `127.0.0.1`, `[::1]`.
//! - Redirects are NEVER followed (`Policy::none()`); every 3xx is rejected.
//! - Response bodies are capped (2 MiB chat / 16 MiB embeddings / 1 MiB model list).
//! - Keys only go into the `Authorization` header and never into logs or error strings.

use crate::local_cli;
use crate::model_policy::{create_endpoint, is_cross_origin_redirect};
use crate::zero_bytes;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{Duration, Instant};

pub const MAX_CHAT_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_EMBEDDING_RESPONSE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_MODEL_LIST_RESPONSE_BYTES: usize = 1024 * 1024;
pub const MAX_MODEL_LIST_ENTRIES: usize = 500;
const MAX_MODEL_ID_LENGTH: usize = 200;
const MAX_API_KEY_LENGTH: usize = 8192;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProfileInput {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_transport")]
    pub transport: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub cli_agent: Option<String>,
}

fn default_kind() -> String {
    "chat".to_string()
}

fn default_transport() -> String {
    "byok".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsage {
    #[serde(default, alias = "prompt_tokens")]
    pub prompt_tokens: u32,
    #[serde(default, alias = "completion_tokens")]
    pub completion_tokens: u32,
    #[serde(default, alias = "total_tokens")]
    pub total_tokens: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChatResult {
    pub success: bool,
    pub content: String,
    pub model: String,
    pub usage: Option<ModelUsage>,
    pub finish_reason: Option<String>,
    pub status_code: Option<i32>,
    pub elapsed_milliseconds: u64,
    pub error: Option<String>,
}

impl ModelChatResult {
    pub fn failure(error: String, elapsed_ms: u64, status_code: Option<i32>) -> Self {
        Self {
            success: false,
            content: String::new(),
            model: String::new(),
            usage: None,
            finish_reason: None,
            status_code,
            elapsed_milliseconds: elapsed_ms,
            error: Some(error),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEmbeddingResult {
    pub success: bool,
    pub vectors: Vec<Vec<f32>>,
    pub model: String,
    pub usage: Option<ModelUsage>,
    pub status_code: Option<i32>,
    pub elapsed_milliseconds: u64,
    pub error: Option<String>,
}

impl ModelEmbeddingResult {
    fn failure(error: String, elapsed_ms: u64, status_code: Option<i32>) -> Self {
        Self {
            success: false,
            vectors: Vec::new(),
            model: String::new(),
            usage: None,
            status_code,
            elapsed_milliseconds: elapsed_ms,
            error: Some(error),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelListResult {
    pub success: bool,
    pub models: Vec<String>,
    pub status_code: Option<i32>,
    pub elapsed_milliseconds: u64,
    pub error: Option<String>,
}

impl ModelListResult {
    fn failure(error: String, elapsed_ms: u64, status_code: Option<i32>) -> Self {
        Self {
            success: false,
            models: Vec::new(),
            status_code,
            elapsed_milliseconds: elapsed_ms,
            error: Some(error),
        }
    }
}

pub struct ModelGateway {
    client: Client,
    pub chat_timeout: Duration,
    pub embedding_timeout: Duration,
    pub model_list_timeout: Duration,
}

impl Default for ModelGateway {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelGateway {
    pub fn new() -> Self {
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            chat_timeout: Duration::from_secs(60),
            embedding_timeout: Duration::from_secs(120),
            model_list_timeout: Duration::from_secs(20),
        }
    }

    fn is_local_cli(profile: &ModelProfileInput) -> bool {
        profile.transport.trim().eq_ignore_ascii_case("local-cli")
    }

    pub async fn chat(
        &self,
        profile: &ModelProfileInput,
        api_key: &str,
        messages: &[ModelChatMessage],
        temperature: Option<f64>,
        max_tokens: Option<u32>,
    ) -> ModelChatResult {
        if Self::is_local_cli(profile) {
            return local_cli::chat_local_cli(profile, messages).await;
        }
        let started = Instant::now();
        let endpoint = match validate_profile(profile, "chat", "chat/completions") {
            Ok(url) => url,
            Err(err) => return ModelChatResult::failure(err, elapsed_ms(started), None),
        };
        let key = match validate_api_key(api_key) {
            Ok(k) => k,
            Err(err) => return ModelChatResult::failure(err, elapsed_ms(started), None),
        };
        if let Err(err) = validate_chat_inputs(messages, temperature, max_tokens) {
            return ModelChatResult::failure(err, elapsed_ms(started), None);
        }

        let mut payload = json!({
            "model": profile.model.trim(),
            "messages": messages,
            "stream": false,
        });
        if let Some(t) = temperature {
            payload["temperature"] = json!(t);
        }
        if let Some(m) = max_tokens {
            payload["max_tokens"] = json!(m);
        }

        let req_body = match serde_json::to_vec(&payload) {
            Ok(b) => b,
            Err(_) => {
                return ModelChatResult::failure(
                    "无法构造聊天请求 JSON。".to_string(),
                    elapsed_ms(started),
                    None,
                );
            }
        };
        let resp = match self
            .client
            .post(endpoint.clone())
            .timeout(self.chat_timeout)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .header(CONTENT_TYPE, "application/json")
            .body(req_body)
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                return ModelChatResult::failure(
                    describe_reqwest_error(&err),
                    elapsed_ms(started),
                    None,
                );
            }
        };

        let status = resp.status().as_u16() as i32;
        if (300..400).contains(&status) {
            return ModelChatResult::failure(
                describe_redirect(&endpoint, status, &resp),
                elapsed_ms(started),
                Some(status),
            );
        }
        if !resp.status().is_success() {
            return ModelChatResult::failure(
                describe_http_status(status),
                elapsed_ms(started),
                Some(status),
            );
        }

        let mut body = match read_capped_body(resp, MAX_CHAT_RESPONSE_BYTES).await {
            Ok(bytes) => bytes,
            Err(err) => return ModelChatResult::failure(err, elapsed_ms(started), Some(status)),
        };
        let parsed: Result<Value, _> = serde_json::from_slice(&body);
        zero_bytes(&mut body);

        let Ok(root) = parsed else {
            return ModelChatResult::failure(
                "模型服务返回了无法解析的 JSON。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        };
        let choice = root
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first());
        let content = choice
            .and_then(|c| c.pointer("/message/content"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(content) = content else {
            return ModelChatResult::failure(
                "模型服务返回缺少 choices[0].message.content。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        };
        let model = root
            .get("model")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| profile.model.trim())
            .to_string();
        let finish_reason = choice
            .and_then(|c| c.get("finish_reason"))
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let usage = root
            .get("usage")
            .and_then(|u| serde_json::from_value::<ModelUsage>(u.clone()).ok());

        ModelChatResult {
            success: true,
            content: content.to_string(),
            model,
            usage,
            finish_reason,
            status_code: Some(status),
            elapsed_milliseconds: elapsed_ms(started),
            error: None,
        }
    }

    /// Stream one chat completion over SSE, invoking `on_delta` for each text chunk.
    pub async fn chat_stream<F>(
        &self,
        profile: &ModelProfileInput,
        api_key: &str,
        messages: &[ModelChatMessage],
        temperature: Option<f64>,
        max_tokens: Option<u32>,
        mut on_delta: F,
    ) -> ModelChatResult
    where
        F: FnMut(&str) + Send,
    {
        if Self::is_local_cli(profile) {
            let result = local_cli::chat_local_cli(profile, messages).await;
            if result.success && !result.content.is_empty() {
                on_delta(&result.content);
            }
            return result;
        }
        let started = Instant::now();
        let endpoint = match validate_profile(profile, "chat", "chat/completions") {
            Ok(url) => url,
            Err(err) => return ModelChatResult::failure(err, elapsed_ms(started), None),
        };
        let key = match validate_api_key(api_key) {
            Ok(k) => k,
            Err(err) => return ModelChatResult::failure(err, elapsed_ms(started), None),
        };
        if let Err(err) = validate_chat_inputs(messages, temperature, max_tokens) {
            return ModelChatResult::failure(err, elapsed_ms(started), None);
        }

        let mut payload = json!({
            "model": profile.model.trim(),
            "messages": messages,
            "stream": true,
            "stream_options": { "include_usage": true },
        });
        if let Some(t) = temperature {
            payload["temperature"] = json!(t);
        }
        if let Some(m) = max_tokens {
            payload["max_tokens"] = json!(m);
        }

        let req_body = match serde_json::to_vec(&payload) {
            Ok(b) => b,
            Err(_) => {
                return ModelChatResult::failure(
                    "无法构造聊天请求 JSON。".to_string(),
                    elapsed_ms(started),
                    None,
                );
            }
        };
        let mut resp = match self
            .client
            .post(endpoint.clone())
            .timeout(self.chat_timeout)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "text/event-stream")
            .body(req_body)
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                return ModelChatResult::failure(
                    describe_reqwest_error(&err),
                    elapsed_ms(started),
                    None,
                );
            }
        };

        let status = resp.status().as_u16() as i32;
        if (300..400).contains(&status) {
            return ModelChatResult::failure(
                describe_redirect(&endpoint, status, &resp),
                elapsed_ms(started),
                Some(status),
            );
        }
        if !resp.status().is_success() {
            return ModelChatResult::failure(
                describe_http_status(status),
                elapsed_ms(started),
                Some(status),
            );
        }
        if resp
            .content_length()
            .map(|l| l as usize > MAX_CHAT_RESPONSE_BYTES)
            .unwrap_or(false)
        {
            return ModelChatResult::failure(
                format!("模型服务响应超过 {MAX_CHAT_RESPONSE_BYTES} 字节上限。"),
                elapsed_ms(started),
                Some(status),
            );
        }

        let mut raw_buf: Vec<u8> = Vec::new();
        let mut received_bytes: usize = 0;
        let mut content = String::new();
        let mut model: Option<String> = None;
        let mut finish_reason: Option<String> = None;
        let mut usage: Option<ModelUsage> = None;
        let mut done = false;

        while !done {
            let chunk = match resp.chunk().await {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(err) => {
                    return ModelChatResult::failure(
                        describe_reqwest_error(&err),
                        elapsed_ms(started),
                        Some(status),
                    );
                }
            };
            received_bytes = received_bytes.saturating_add(chunk.len());
            if received_bytes > MAX_CHAT_RESPONSE_BYTES {
                return ModelChatResult::failure(
                    format!("模型服务响应超过 {MAX_CHAT_RESPONSE_BYTES} 字节上限。"),
                    elapsed_ms(started),
                    Some(status),
                );
            }
            raw_buf.extend_from_slice(&chunk);

            while let Some(pos) = raw_buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = raw_buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line_bytes)
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_string();
                if let Err(err) = process_sse_line(
                    &line,
                    &mut content,
                    &mut model,
                    &mut finish_reason,
                    &mut usage,
                    &mut done,
                    &mut on_delta,
                ) {
                    return ModelChatResult::failure(err, elapsed_ms(started), Some(status));
                }
                if done {
                    break;
                }
            }
        }
        if !done && !raw_buf.is_empty() {
            let line = String::from_utf8_lossy(&raw_buf)
                .trim_end_matches(&['\r', '\n'][..])
                .to_string();
            if let Err(err) = process_sse_line(
                &line,
                &mut content,
                &mut model,
                &mut finish_reason,
                &mut usage,
                &mut done,
                &mut on_delta,
            ) {
                return ModelChatResult::failure(err, elapsed_ms(started), Some(status));
            }
        }

        if content.trim().is_empty() {
            return ModelChatResult::failure(
                "模型服务未返回任何流式内容。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        }

        ModelChatResult {
            success: true,
            content: content.trim().to_string(),
            model: model.unwrap_or_else(|| profile.model.trim().to_string()),
            usage,
            finish_reason,
            status_code: Some(status),
            elapsed_milliseconds: elapsed_ms(started),
            error: None,
        }
    }

    pub async fn embeddings(
        &self,
        profile: &ModelProfileInput,
        api_key: &str,
        inputs: &[String],
        dimensions: Option<u32>,
    ) -> ModelEmbeddingResult {
        let started = Instant::now();
        if Self::is_local_cli(profile) {
            return ModelEmbeddingResult::failure(
                "local-cli 仅用于聊天模型。".to_string(),
                elapsed_ms(started),
                None,
            );
        }
        let endpoint = match validate_profile(profile, "embedding", "embeddings") {
            Ok(url) => url,
            Err(err) => return ModelEmbeddingResult::failure(err, elapsed_ms(started), None),
        };
        let key = match validate_api_key(api_key) {
            Ok(k) => k,
            Err(err) => return ModelEmbeddingResult::failure(err, elapsed_ms(started), None),
        };
        if inputs.is_empty() {
            return ModelEmbeddingResult::failure(
                "向量输入为空，未发送。".to_string(),
                elapsed_ms(started),
                None,
            );
        }

        let mut payload = json!({
            "model": profile.model.trim(),
            "input": inputs,
        });
        if let Some(d) = dimensions {
            payload["dimensions"] = json!(d);
        }

        let req_body = match serde_json::to_vec(&payload) {
            Ok(b) => b,
            Err(_) => {
                return ModelEmbeddingResult::failure(
                    "无法构造向量请求 JSON。".to_string(),
                    elapsed_ms(started),
                    None,
                );
            }
        };
        let resp = match self
            .client
            .post(endpoint.clone())
            .timeout(self.embedding_timeout)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .header(CONTENT_TYPE, "application/json")
            .body(req_body)
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                return ModelEmbeddingResult::failure(
                    describe_reqwest_error(&err),
                    elapsed_ms(started),
                    None,
                );
            }
        };

        let status = resp.status().as_u16() as i32;
        if (300..400).contains(&status) {
            return ModelEmbeddingResult::failure(
                describe_redirect(&endpoint, status, &resp),
                elapsed_ms(started),
                Some(status),
            );
        }
        if !resp.status().is_success() {
            return ModelEmbeddingResult::failure(
                describe_http_status(status),
                elapsed_ms(started),
                Some(status),
            );
        }

        let mut body = match read_capped_body(resp, MAX_EMBEDDING_RESPONSE_BYTES).await {
            Ok(bytes) => bytes,
            Err(err) => {
                return ModelEmbeddingResult::failure(err, elapsed_ms(started), Some(status));
            }
        };
        let parsed: Result<Value, _> = serde_json::from_slice(&body);
        zero_bytes(&mut body);

        let Ok(root) = parsed else {
            return ModelEmbeddingResult::failure(
                "模型服务返回了无法解析的向量 JSON。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        };
        let Some(items) = root.get("data").and_then(Value::as_array) else {
            return ModelEmbeddingResult::failure(
                "模型服务返回缺少 data 数组。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        };
        let mut ordered: Vec<(usize, Vec<f32>)> = Vec::with_capacity(items.len());
        for (pos, item) in items.iter().enumerate() {
            let idx = item
                .get("index")
                .and_then(Value::as_u64)
                .unwrap_or(pos as u64) as usize;
            let vec: Vec<f32> = item
                .get("embedding")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_f64().map(|f| f as f32))
                        .collect()
                })
                .unwrap_or_default();
            ordered.push((idx, vec));
        }
        ordered.sort_by_key(|(idx, _)| *idx);
        let vectors = ordered.into_iter().map(|(_, v)| v).collect();
        let usage = root
            .get("usage")
            .and_then(|u| serde_json::from_value::<ModelUsage>(u.clone()).ok());
        let model = root
            .get("model")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| profile.model.trim())
            .to_string();

        ModelEmbeddingResult {
            success: true,
            vectors,
            model,
            usage,
            status_code: Some(status),
            elapsed_milliseconds: elapsed_ms(started),
            error: None,
        }
    }

    pub async fn list_models(&self, profile: &ModelProfileInput, api_key: &str) -> ModelListResult {
        let started = Instant::now();
        if Self::is_local_cli(profile) {
            return ModelListResult::failure(
                "local-cli 无需拉取远端模型列表。".to_string(),
                elapsed_ms(started),
                None,
            );
        }
        let endpoint = match create_endpoint(&profile.base_url, "models") {
            Ok(url) => url,
            Err(err) => return ModelListResult::failure(err, elapsed_ms(started), None),
        };
        let key = match validate_api_key(api_key) {
            Ok(k) => k,
            Err(err) => return ModelListResult::failure(err, elapsed_ms(started), None),
        };

        let resp = match self
            .client
            .get(endpoint.clone())
            .timeout(self.model_list_timeout)
            .header(AUTHORIZATION, format!("Bearer {key}"))
            .send()
            .await
        {
            Ok(r) => r,
            Err(err) => {
                return ModelListResult::failure(
                    describe_reqwest_error(&err),
                    elapsed_ms(started),
                    None,
                );
            }
        };

        let status = resp.status().as_u16() as i32;
        if (300..400).contains(&status) {
            return ModelListResult::failure(
                describe_redirect(&endpoint, status, &resp),
                elapsed_ms(started),
                Some(status),
            );
        }
        if !resp.status().is_success() {
            return ModelListResult::failure(
                describe_http_status(status),
                elapsed_ms(started),
                Some(status),
            );
        }

        let mut body = match read_capped_body(resp, MAX_MODEL_LIST_RESPONSE_BYTES).await {
            Ok(bytes) => bytes,
            Err(err) => return ModelListResult::failure(err, elapsed_ms(started), Some(status)),
        };
        let parsed: Result<Value, _> = serde_json::from_slice(&body);
        zero_bytes(&mut body);

        let Ok(root) = parsed else {
            return ModelListResult::failure(
                "模型服务返回了无法解析的模型列表 JSON。".to_string(),
                elapsed_ms(started),
                Some(status),
            );
        };
        let mut seen = HashSet::new();
        let mut models = Vec::new();
        if let Some(arr) = root.get("data").and_then(Value::as_array) {
            for item in arr {
                if models.len() >= MAX_MODEL_LIST_ENTRIES {
                    break;
                }
                if let Some(id) = item.get("id").and_then(Value::as_str) {
                    let trimmed = id.trim();
                    if !trimmed.is_empty()
                        && trimmed.chars().count() <= MAX_MODEL_ID_LENGTH
                        && seen.insert(trimmed.to_string())
                    {
                        models.push(trimmed.to_string());
                    }
                }
            }
        }

        ModelListResult {
            success: true,
            models,
            status_code: Some(status),
            elapsed_milliseconds: elapsed_ms(started),
            error: None,
        }
    }
}

fn process_sse_line<F: FnMut(&str)>(
    line: &str,
    content: &mut String,
    model: &mut Option<String>,
    finish_reason: &mut Option<String>,
    usage: &mut Option<ModelUsage>,
    done: &mut bool,
    on_delta: &mut F,
) -> Result<(), String> {
    if line.is_empty() || line.starts_with(':') {
        return Ok(());
    }
    let Some(raw_data) = line.strip_prefix("data:") else {
        return Ok(());
    };
    let data = raw_data.trim();
    if data.is_empty() {
        return Ok(());
    }
    if data == "[DONE]" {
        *done = true;
        return Ok(());
    }
    let chunk: Value = serde_json::from_str(data)
        .map_err(|_| "模型服务返回了无法解析的流式 JSON。".to_string())?;
    if let Some(m) = chunk
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        *model = Some(m.to_string());
    }
    if let Some(u) = chunk
        .get("usage")
        .and_then(|v| serde_json::from_value::<ModelUsage>(v.clone()).ok())
    {
        *usage = Some(u);
    }
    if let Some(choice) = chunk
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
    {
        if let Some(fr) = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            *finish_reason = Some(fr.to_string());
        }
        if let Some(delta) = choice
            .pointer("/delta/content")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            if content.len().saturating_add(delta.len()) > MAX_CHAT_RESPONSE_BYTES {
                return Err(format!(
                    "模型服务响应超过 {MAX_CHAT_RESPONSE_BYTES} 字节上限。"
                ));
            }
            content.push_str(delta);
            on_delta(delta);
        }
    }
    Ok(())
}

fn validate_profile(
    profile: &ModelProfileInput,
    _expected_kind: &str,
    suffix: &str,
) -> Result<url::Url, String> {
    if profile.model.trim().is_empty() {
        return Err("模型名称不能为空。".to_string());
    }
    create_endpoint(&profile.base_url, suffix)
}

fn validate_api_key(api_key: &str) -> Result<String, String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err("尚未配置 API 密钥，请先在 OS 凭据库中保存密钥。".to_string());
    }
    if trimmed.chars().count() > MAX_API_KEY_LENGTH || trimmed.chars().any(char::is_control) {
        return Err("API 密钥格式无效。".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_chat_inputs(
    messages: &[ModelChatMessage],
    temperature: Option<f64>,
    max_tokens: Option<u32>,
) -> Result<(), String> {
    if let Some(t) = temperature {
        if !t.is_finite() || !(0.0..=2.0).contains(&t) {
            return Err("temperature 必须介于 0 和 2 之间。".to_string());
        }
    }
    if let Some(m) = max_tokens {
        if !(1..=32768).contains(&m) {
            return Err("maxTokens 必须介于 1 和 32768 之间。".to_string());
        }
    }
    if messages.is_empty() {
        return Err("请求没有消息，未发送。".to_string());
    }
    for msg in messages {
        if msg.role.trim().is_empty() {
            return Err("聊天消息缺少 role，未发送。".to_string());
        }
    }
    Ok(())
}

async fn read_capped_body(mut resp: Response, limit: usize) -> Result<Vec<u8>, String> {
    if resp
        .content_length()
        .map(|l| l as usize > limit)
        .unwrap_or(false)
    {
        return Err(format!("模型服务响应超过 {limit} 字节上限。"));
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|e| describe_reqwest_error(&e))? {
        if out.len().saturating_add(chunk.len()) > limit {
            zero_bytes(&mut out);
            return Err(format!("模型服务响应超过 {limit} 字节上限。"));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn describe_redirect(endpoint: &url::Url, status: i32, resp: &Response) -> String {
    let location = resp.headers().get("location").and_then(|v| v.to_str().ok());
    if is_cross_origin_redirect(endpoint, location) {
        format!("模型服务返回跨源重定向（HTTP {status}），已拒绝，未转发密钥或内容。")
    } else {
        format!("模型服务返回重定向（HTTP {status}），为保证安全未自动跟随。")
    }
}

fn describe_http_status(status: i32) -> String {
    match status {
        401 => "模型服务拒绝认证（HTTP 401）：密钥无效或未授权。".to_string(),
        403 => "模型服务拒绝访问（HTTP 403）：无权访问该模型。".to_string(),
        404 => "模型服务返回 404：地址或模型不存在。".to_string(),
        429 => "模型服务限流（HTTP 429）：请求过多，请稍后再试。".to_string(),
        500..=599 => format!("模型服务暂时不可用（HTTP {status}）。"),
        _ => format!("模型服务返回错误状态码（HTTP {status}）。"),
    }
}

fn describe_reqwest_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "请求超时。请检查网络或 baseUrl。".to_string()
    } else {
        "无法连接模型服务，请检查网络或 baseUrl。".to_string()
    }
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_server(raw_response: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let _ = socket.write_all(&raw_response).await;
                let _ = socket.shutdown().await;
            }
        });
        format!("http://127.0.0.1:{}/v1", addr.port())
    }

    fn profile_at(base_url: String) -> ModelProfileInput {
        ModelProfileInput {
            id: "p1".to_string(),
            label: "Mock".to_string(),
            kind: "chat".to_string(),
            transport: "byok".to_string(),
            base_url,
            model: "mock-model".to_string(),
            cli_agent: None,
        }
    }

    #[tokio::test]
    async fn chat_success_and_sse_streaming() {
        let body = r#"{"model":"mock-v1","choices":[{"message":{"content":"Hi!"},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}}"#;
        let raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let url = spawn_mock_server(raw.into_bytes()).await;
        let gw = ModelGateway::new();
        let res = gw
            .chat(
                &profile_at(url),
                "sk-mock",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "ping".to_string(),
                }],
                Some(0.2),
                Some(64),
            )
            .await;
        assert!(res.success);
        assert_eq!(res.content, "Hi!");
        assert_eq!(res.usage.unwrap().total_tokens, 5);

        let sse = concat!(
            ": keepalive\n",
            "data: {\"model\":\"mock-sse\",\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"},\"finish_reason\":\"stop\"}]}\n\n",
            "data: [DONE]\n\n"
        );
        let sse_raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}",
            sse.len()
        );
        let sse_url = spawn_mock_server(sse_raw.into_bytes()).await;
        let mut deltas = Vec::new();
        let stream_res = gw
            .chat_stream(
                &profile_at(sse_url),
                "sk-mock",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                None,
                None,
                |d| deltas.push(d.to_string()),
            )
            .await;
        assert!(stream_res.success);
        assert_eq!(deltas, vec!["Hel", "lo"]);
        assert_eq!(stream_res.content, "Hello");
    }

    #[tokio::test]
    async fn rejects_cross_origin_redirect_errors_oversize_and_http() {
        let gw = ModelGateway::new();

        // Plain non-loopback HTTP rejected before sending.
        let http_res = gw
            .chat(
                &profile_at("http://example.com/v1".to_string()),
                "sk-secret-xyz",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                None,
                None,
            )
            .await;
        assert!(!http_res.success);
        assert!(http_res.error.unwrap().contains("https://"));

        // 302 cross-origin redirect rejected.
        let redir = "HTTP/1.1 302 Found\r\nLocation: https://evil.example.com/leak\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let redir_url = spawn_mock_server(redir.as_bytes().to_vec()).await;
        let redir_res = gw
            .chat(
                &profile_at(redir_url),
                "sk-secret-xyz",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                None,
                None,
            )
            .await;
        assert!(!redir_res.success);
        assert!(redir_res.error.unwrap().contains("跨源重定向"));

        // 401 never echoes key or response body.
        let ebody = "provider secret leak";
        let unauth = format!(
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{ebody}",
            ebody.len()
        );
        let unauth_url = spawn_mock_server(unauth.into_bytes()).await;
        let unauth_res = gw
            .chat(
                &profile_at(unauth_url),
                "sk-secret-xyz",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                None,
                None,
            )
            .await;
        assert!(!unauth_res.success);
        let msg = unauth_res.error.unwrap();
        assert!(msg.contains("401"));
        assert!(!msg.contains("sk-secret-xyz"));
        assert!(!msg.contains("provider secret leak"));

        // >2 MiB body rejected.
        let huge = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            MAX_CHAT_RESPONSE_BYTES + 10
        );
        let huge_url = spawn_mock_server(huge.into_bytes()).await;
        let huge_res = gw
            .chat(
                &profile_at(huge_url),
                "sk-mock",
                &[ModelChatMessage {
                    role: "user".to_string(),
                    content: "hi".to_string(),
                }],
                None,
                None,
            )
            .await;
        assert!(!huge_res.success);
        assert!(huge_res.error.unwrap().contains("上限"));
    }

    #[tokio::test]
    async fn lists_and_dedups_models() {
        let body = r#"{"data":[{"id":"gpt-4o"},{"id":" gpt-4o "},{"id":""},{"id":"claude-3"}]}"#;
        let raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let url = spawn_mock_server(raw.into_bytes()).await;
        let gw = ModelGateway::new();
        let res = gw.list_models(&profile_at(url), "sk-mock").await;
        assert!(res.success);
        assert_eq!(res.models, vec!["gpt-4o", "claude-3"]);
    }
}

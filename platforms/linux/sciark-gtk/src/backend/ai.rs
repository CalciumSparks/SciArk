//! M4.1：AI 设置、本机密钥文件与 OpenAI 兼容的 `chat/completions` 客户端。
//!
//! 分工与契约一致：`ai.settings` / `ai.saveSettings` 由 core 持久化
//! provider/baseUrl/model/temperature/maxTokens/enabled；**API 密钥不进 core、
//! 不进数据库**，只写本机数据目录下的 `ai-key` 文件（0600）。界面上必须明确
//! 说明它是本机文件，不是系统钥匙串。
//!
//! 网络调用使用 libsoup 3（WebKitGTK 6.0 依赖树里已有 soup3 0.9，作为直接依赖
//! 不增加新 crate），在 worker 线程里同步执行，界面线程通过 mpsc + glib 超时
//! 轮询结果，和本仓库的文献检索 / LaTeX 编译线程模型一致。

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gtk::gio;
use gtk::glib;
use gtk::prelude::CancellableExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use soup::prelude::SessionExt;

use super::{CampusPageSchema, CAMPUS_PAGE_FIELDS, CAMPUS_PAGE_MAX_SELECTOR};

/// 契约允许的三个 provider。
pub const AI_PROVIDERS: [&str; 3] = ["deepseek", "openai", "custom"];

/// 密钥文件固定放在数据目录根部，名字与契约文档一致。
pub const AI_KEY_FILE_NAME: &str = "ai-key";

/// 连接测试与服务调用的超时（秒）。
pub const AI_TIMEOUT_SECONDS: u64 = 60;

/// baseUrl 与 model 的契约上限。
pub const AI_MAX_BASE_URL: usize = 300;
pub const AI_MAX_MODEL: usize = 120;

/// 探测摘要上限：绝不超过 2500 个字符，且绝不包含页面正文。
pub const AI_PROBE_SUMMARY_MAX: usize = 2500;

pub fn default_ai_provider() -> String {
    "deepseek".to_string()
}

pub fn default_ai_base_url() -> String {
    "https://api.deepseek.com/v1".to_string()
}

pub fn default_ai_model() -> String {
    "deepseek-chat".to_string()
}

pub fn default_ai_temperature() -> f64 {
    0.7
}

pub fn default_ai_max_tokens() -> u32 {
    2048
}

/// `ai.settings` / `ai.saveSettings` 的设置体（契约字段 = camelCase）。
///
/// 密钥不在这里：它只存在于本机 `ai-key` 文件里。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    #[serde(default = "default_ai_provider")]
    pub provider: String,
    #[serde(default = "default_ai_base_url")]
    pub base_url: String,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default = "default_ai_temperature")]
    pub temperature: f64,
    #[serde(default = "default_ai_max_tokens")]
    pub max_tokens: u32,
    #[serde(default)]
    pub enabled: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: default_ai_provider(),
            base_url: default_ai_base_url(),
            model: default_ai_model(),
            temperature: default_ai_temperature(),
            max_tokens: default_ai_max_tokens(),
            enabled: false,
        }
    }
}

/// 两个 AI RPC 共用的返回体：`{ "settings": AiSettings }`。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsResult {
    #[serde(default)]
    pub settings: AiSettings,
}

/// 按契约的裁剪规则做本地规范化：trim、去掉 baseUrl 末尾斜杠、temperature
/// 夹到 0–2、maxTokens 夹到 1–32768。provider/model 的合法性由
/// [`validate_ai_settings`] 报告，不在这里静默改写。
pub fn normalize_ai_settings(settings: &AiSettings) -> AiSettings {
    let mut normalized = settings.clone();
    normalized.provider = normalized.provider.trim().to_string();
    normalized.base_url = normalized
        .base_url
        .trim()
        .trim_end_matches('/')
        .to_string();
    normalized.model = normalized.model.trim().to_string();
    if !normalized.temperature.is_finite() {
        normalized.temperature = default_ai_temperature();
    }
    normalized.temperature = normalized.temperature.clamp(0.0, 2.0);
    normalized.max_tokens = normalized.max_tokens.clamp(1, 32_768);
    normalized
}

/// 与 core 的 `invalid_params` 对应的一组本地校验；保存前先给出中文提示，
/// 避免一次注定失败的 RPC。
pub fn validate_ai_settings(settings: &AiSettings) -> Result<(), String> {
    if !AI_PROVIDERS.contains(&settings.provider.as_str()) {
        return Err(format!(
            "provider 必须是 {} 之一，收到「{}」。",
            AI_PROVIDERS.join(" / "),
            settings.provider
        ));
    }
    if !(settings.base_url.starts_with("http://") || settings.base_url.starts_with("https://")) {
        return Err("baseUrl 必须以 http:// 或 https:// 开头。".to_string());
    }
    if settings.base_url.chars().count() > AI_MAX_BASE_URL {
        return Err(format!(
            "baseUrl 不能超过 {AI_MAX_BASE_URL} 个字符，当前 {} 个。",
            settings.base_url.chars().count()
        ));
    }
    if settings.model.is_empty() {
        return Err("model 不能为空。".to_string());
    }
    if settings.model.chars().count() > AI_MAX_MODEL {
        return Err(format!(
            "model 不能超过 {AI_MAX_MODEL} 个字符，当前 {} 个。",
            settings.model.chars().count()
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 本机密钥文件（0600，临时文件 + rename）
// ---------------------------------------------------------------------------

/// `ai-key` 的绝对路径。空数据目录时退回当前工作目录下的同名文件（仅测试/
/// 退化场景；正式运行时 dataDir 来自 core bootstrap）。
pub fn key_path(data_dir: &str) -> PathBuf {
    let dir = Path::new(data_dir.trim());
    if dir.as_os_str().is_empty() {
        PathBuf::from(AI_KEY_FILE_NAME)
    } else {
        dir.join(AI_KEY_FILE_NAME)
    }
}

/// 读取密钥；文件不存在或内容为空都表示「未配置」（`Ok(None)`）。
pub fn read_ai_key(data_dir: &str) -> Result<Option<String>, String> {
    let path = key_path(data_dir);
    match fs::read_to_string(&path) {
        Ok(raw) => {
            let key = raw.trim();
            if key.is_empty() {
                Ok(None)
            } else {
                Ok(Some(key.to_string()))
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("读取密钥文件 {} 失败：{error}", path.display())),
    }
}

/// 原子写入密钥：同目录临时文件（创建时即 0600）→ `fsync` → `rename` 覆盖。
///
/// 空密钥等同清除，避免留下空文件让界面误以为「已配置」。
pub fn write_ai_key(data_dir: &str, api_key: &str) -> Result<PathBuf, String> {
    let key = api_key.trim();
    if key.is_empty() {
        clear_ai_key(data_dir)?;
        return Ok(key_path(data_dir));
    }
    let dir = Path::new(data_dir.trim());
    if !dir.as_os_str().is_empty() {
        fs::create_dir_all(dir)
            .map_err(|error| format!("创建数据目录 {} 失败：{error}", dir.display()))?;
    }
    let target = key_path(data_dir);
    let tmp = target.with_file_name(format!(
        ".{AI_KEY_FILE_NAME}.tmp-{}",
        std::process::id()
    ));

    let write_result = (|| -> std::io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(key.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
        }
        fs::rename(&tmp, &target)
    })();

    if let Err(error) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入密钥文件 {} 失败：{error}", target.display()));
    }
    Ok(target)
}

/// 删除密钥文件；文件本来不存在也视为成功（清除是幂等的）。
pub fn clear_ai_key(data_dir: &str) -> Result<(), String> {
    let path = key_path(data_dir);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("删除密钥文件 {} 失败：{error}", path.display())),
    }
}

// ---------------------------------------------------------------------------
// OpenAI 兼容的 chat/completions
// ---------------------------------------------------------------------------

/// 一次成功调用的结果（界面显示耗时 / 模型 / 回复片段 / usage）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChatReply {
    pub content: String,
    pub model: String,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub elapsed: Duration,
}

/// AI 调用错误。`user_message` 给界面显示，保持与契约一致的中文映射。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    /// 本地设置校验失败（provider / baseUrl / model）。
    Settings(String),
    /// 还没有保存本机密钥。
    MissingKey,
    /// `ai.settings.enabled = false`。
    Disabled,
    /// 非 2xx 响应；detail 尽量取 `error.message`。
    Http { status: u16, detail: String },
    /// 超过 60 秒。
    Timeout(String),
    /// 连接/DNS/TLS 等传输层错误。
    Transport(String),
    /// 响应不是合法 JSON 或缺少必需字段。
    Decode(String),
}

impl AiError {
    pub fn user_message(&self) -> String {
        match self {
            AiError::Settings(message) => message.clone(),
            AiError::MissingKey => {
                "还没有配置 API 密钥：请在「设置 → AI」里填写，密钥只会保存到本机 0600 文件。"
                    .to_string()
            }
            AiError::Disabled => "AI 助手当前关闭：先到「设置 → AI」打开「启用 AI」。".to_string(),
            AiError::Http { status, detail } => match status {
                401 => format!("密钥无效或未授权（401）：{detail}"),
                403 => format!("无权访问该模型（403）：{detail}"),
                404 => format!("地址或模型不存在（404）：{detail}"),
                429 => format!("请求过多（429）：{detail}"),
                500..=599 => format!("AI 服务端错误（{status}）：{detail}"),
                _ => format!("AI 请求失败（HTTP {status}）：{detail}"),
            },
            AiError::Timeout(detail) => format!("AI 请求超时（{AI_TIMEOUT_SECONDS} 秒）：{detail}"),
            AiError::Transport(detail) => format!("无法连接 AI 服务：{detail}"),
            AiError::Decode(detail) => format!("AI 返回的数据无法解析：{detail}"),
        }
    }

    /// 从 HTTP 状态码构造错误；401/403/404/429/5xx 由 `user_message` 映射成中文。
    pub fn from_status(status: u16, body: &str) -> Self {
        AiError::Http {
            status,
            detail: api_error_detail(body),
        }
    }
}

impl std::fmt::Display for AiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.user_message())
    }
}

/// `{baseUrl}/chat/completions`；容忍用户已经写到 `/chat/completions`，也容忍
/// 末尾斜杠。空地址返回空字符串，由调用方报错。
pub fn chat_endpoint(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        String::new()
    } else if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

/// 请求体 JSON：字段与契约一致，`stream` 固定 false（同步读取）。
pub fn chat_request_body(settings: &AiSettings, prompt: &str) -> Value {
    json!({
        "model": settings.model.trim(),
        "messages": [{ "role": "user", "content": prompt }],
        "temperature": settings.temperature,
        "max_tokens": settings.max_tokens,
        "stream": false,
    })
}

fn api_error_detail(body: &str) -> String {
    let from_json = serde_json::from_str::<Value>(body).ok().and_then(|value| {
        value
            .pointer("/error/message")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|message| !message.is_empty())
            .map(str::to_string)
    });
    if let Some(message) = from_json {
        return clip(&message, 300);
    }
    let plain = body.trim();
    if plain.is_empty() {
        "（响应正文为空）".to_string()
    } else {
        clip(plain, 300)
    }
}

/// 解析成功响应：取 `choices[0].message.content` 与 `usage`。
pub fn parse_chat_response(raw: &str, elapsed: Duration) -> Result<ChatReply, AiError> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|error| AiError::Decode(format!("响应不是合法 JSON：{error}")))?;
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| AiError::Decode("响应缺少 choices[0].message.content。".to_string()))?;
    if content.trim().is_empty() {
        return Err(AiError::Decode(
            "choices[0].message.content 是空字符串。".to_string(),
        ));
    }
    let usage = value.get("usage");
    let tokens = |name: &str| {
        usage
            .and_then(|usage| usage.get(name))
            .and_then(Value::as_u64)
    };
    Ok(ChatReply {
        content: content.to_string(),
        model: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        prompt_tokens: tokens("prompt_tokens"),
        completion_tokens: tokens("completion_tokens"),
        total_tokens: tokens("total_tokens"),
        elapsed,
    })
}

/// 走 libsoup 3 的一次 AI 调用。密钥只进入 `Authorization` 头，绝不写日志。
pub fn chat(settings: &AiSettings, api_key: &str, prompt: &str) -> Result<ChatReply, AiError> {
    let settings = normalize_ai_settings(settings);
    validate_ai_settings(&settings).map_err(AiError::Settings)?;
    let key = api_key.trim();
    if key.is_empty() {
        return Err(AiError::MissingKey);
    }
    if !settings.enabled {
        return Err(AiError::Disabled);
    }
    let endpoint = chat_endpoint(&settings.base_url);
    if endpoint.is_empty() {
        return Err(AiError::Settings("baseUrl 不能为空。".to_string()));
    }
    let body = chat_request_body(&settings, prompt).to_string();
    let started = Instant::now();
    let (status, raw) = soup_post_json(&endpoint, key, &body)?;
    let elapsed = started.elapsed();
    if !(200..300).contains(&status) {
        return Err(AiError::from_status(status, &raw));
    }
    parse_chat_response(&raw, elapsed)
}

fn soup_post_json(
    endpoint: &str,
    api_key: &str,
    body: &str,
) -> Result<(u16, String), AiError> {
    let message = soup::Message::new("POST", endpoint)
        .map_err(|error| AiError::Transport(format!("无法构造请求：{error}")))?;
    message.set_request_body_from_bytes(
        Some("application/json"),
        Some(&glib::Bytes::from_owned(body.as_bytes().to_vec())),
    );
    let headers = message
        .request_headers()
        .ok_or_else(|| AiError::Transport("无法读取请求头。".to_string()))?;
    headers.append("Authorization", &format!("Bearer {api_key}"));
    headers.append("Accept", "application/json");

    let session = soup::Session::new();
    session.set_timeout(AI_TIMEOUT_SECONDS as u32);
    let cancellable = gio::Cancellable::new();

    // libsoup 的超时未必在所有内核/代理路径上触发，这里再加一个 60 秒看门狗：
    // 只取消本次 Cancellable，不阻塞界面线程。
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let watchdog = cancellable.clone();
    std::thread::spawn(move || {
        if done_rx.recv_timeout(Duration::from_secs(AI_TIMEOUT_SECONDS)).is_err() {
            watchdog.cancel();
        }
    });
    let result = session.send_and_read(&message, Some(&cancellable));
    let _ = done_tx.send(());

    let bytes = result.map_err(|error| {
        if cancellable.is_cancelled() {
            return AiError::Timeout("请求超过 60 秒仍未完成。".to_string());
        }
        let text = error.to_string();
        let lowered = text.to_lowercase();
        if lowered.contains("timed out") || lowered.contains("timeout") {
            AiError::Timeout(text)
        } else {
            AiError::Transport(text)
        }
    })?;
    let status = message.status_code() as u16;
    let raw = String::from_utf8_lossy(bytes.as_ref()).to_string();
    Ok((status, raw))
}

// ---------------------------------------------------------------------------
// M4 页面规则：探测摘要、严格 JSON 提示与选择器过滤
// ---------------------------------------------------------------------------

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// 把探测 JSON 压成 ≤2500 字符的提示词摘要。
///
/// 只包含 title / url / source、最多 10 个表单、最多 8 个结果候选（每个候选
/// 最多 3 个样例标题）。页面正文（`text` 等其它字段）一律不进入摘要。
pub fn probe_summary(probe: &Value) -> String {
    let title = clip(
        probe.get("title").and_then(Value::as_str).unwrap_or(""),
        200,
    );
    let url = clip(probe.get("url").and_then(Value::as_str).unwrap_or(""), 300);
    let source = clip(
        probe.get("source").and_then(Value::as_str).unwrap_or(""),
        80,
    );

    let forms: Vec<Value> = probe
        .get("forms")
        .and_then(Value::as_array)
        .map(|forms| {
            forms
                .iter()
                .take(10)
                .map(|form| {
                    let inputs: Vec<Value> = form
                        .get("inputs")
                        .and_then(Value::as_array)
                        .map(|inputs| {
                            inputs
                                .iter()
                                .take(12)
                                .map(|input| {
                                    json!({
                                        "name": clip(input.get("name").and_then(Value::as_str).unwrap_or(""), 80),
                                        "type": clip(input.get("type").and_then(Value::as_str).unwrap_or(""), 40),
                                        "placeholder": clip(input.get("placeholder").and_then(Value::as_str).unwrap_or(""), 80),
                                        "selector": clip(input.get("selector").and_then(Value::as_str).unwrap_or(""), CAMPUS_PAGE_MAX_SELECTOR),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "selector": clip(form.get("selector").and_then(Value::as_str).unwrap_or(""), CAMPUS_PAGE_MAX_SELECTOR),
                        "action": clip(form.get("action").and_then(Value::as_str).unwrap_or(""), 160),
                        "method": clip(form.get("method").and_then(Value::as_str).unwrap_or(""), 16),
                        "inputs": inputs,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut candidates: Vec<Value> = probe
        .get("candidates")
        .and_then(Value::as_array)
        .map(|candidates| {
            candidates
                .iter()
                .take(8)
                .map(|candidate| {
                    let titles: Vec<String> = candidate
                        .get("sampleTitles")
                        .and_then(Value::as_array)
                        .map(|titles| {
                            titles
                                .iter()
                                .take(3)
                                .filter_map(Value::as_str)
                                .map(|title| clip(title, 120))
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "selector": clip(candidate.get("selector").and_then(Value::as_str).unwrap_or(""), CAMPUS_PAGE_MAX_SELECTOR),
                        "count": candidate.get("count").cloned().unwrap_or(Value::Number(0.into())),
                        "sampleTitles": titles,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mut forms = forms;
    let mut title = title;
    let mut url = url;
    let mut source = source;

    fn build(title: &str, url: &str, source: &str, forms: &[Value], candidates: &[Value]) -> String {
        json!({
            "title": title,
            "url": url,
            "source": source,
            "forms": forms,
            "candidates": candidates,
        })
        .to_string()
    }

    let mut text = build(&title, &url, &source, &forms, &candidates);
    while text.chars().count() > AI_PROBE_SUMMARY_MAX && !candidates.is_empty() {
        candidates.pop();
        text = build(&title, &url, &source, &forms, &candidates);
    }
    while text.chars().count() > AI_PROBE_SUMMARY_MAX && !forms.is_empty() {
        forms.pop();
        text = build(&title, &url, &source, &forms, &candidates);
    }
    if text.chars().count() > AI_PROBE_SUMMARY_MAX {
        title = clip(&title, 60);
        url = clip(&url, 120);
        source = clip(&source, 40);
        text = build(&title, &url, &source, &forms, &candidates);
    }
    if text.chars().count() > AI_PROBE_SUMMARY_MAX {
        text = clip(&text, AI_PROBE_SUMMARY_MAX);
    }
    text
}

/// 严格 JSON 提示词：只包含探测摘要，不包含启发式规则或页面正文。
pub fn refine_prompt(probe: &Value) -> String {
    let field_lines = CAMPUS_PAGE_FIELDS
        .iter()
        .map(|field| format!("    \"{field}\": \"<selector 或 null>\""))
        .collect::<Vec<_>>()
        .join(",\n");
    format!(
        "你是校园学术检索页的解析助手。下面是从页面采集到的探测摘要（只有 title / url / source、\
表单选择器与结果候选选择器，不含任何正文）：\n{}\n\n\
请根据摘要选择十项页面规则字段。只能使用摘要里出现过的选择器（form 的 selector、candidate 的 \
selector、input 的 selector）；没有把握的字段填 null，不要猜测或编造。\n\n\
只输出一个严格 JSON 对象，不要 Markdown 代码块、不要解释：\n{{\n  \"fields\": {{\n{field_lines}\n  }},\n  \"notes\": \"不超过 200 字的中文说明\"\n}}",
        probe_summary(probe)
    )
}

/// AI 回复解析后的内容：十个字段（可能只出现一部分）与说明。
#[derive(Debug, Clone, PartialEq)]
pub struct Refinement {
    pub fields: Map<String, Value>,
    pub notes: String,
    /// 回复里出现但不属于契约十项的键；只用于状态提示，不会写进规则。
    pub ignored_fields: Vec<String>,
}

/// 解析 `{"fields": {...}, "notes": "..."}`；允许模型把 JSON 包在 Markdown
/// 代码块或前后说明文字里，但字段内容仍按严格结构校验。
pub fn parse_refinement_reply(raw: &str) -> Result<Refinement, String> {
    let trimmed = raw.trim();
    let json_slice = match (trimmed.find('{'), trimmed.rfind('}')) {
        (Some(start), Some(end)) if end > start => &trimmed[start..=end],
        _ => trimmed,
    };
    let value: Value =
        serde_json::from_str(json_slice).map_err(|error| format!("回复不是合法 JSON：{error}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "回复必须是一个 JSON 对象。".to_string())?;
    let fields = object
        .get("fields")
        .and_then(Value::as_object)
        .ok_or_else(|| "回复缺少 fields 对象。".to_string())?;
    let notes = object
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let ignored_fields = fields
        .keys()
        .filter(|key| !CAMPUS_PAGE_FIELDS.contains(&key.as_str()))
        .cloned()
        .collect();
    Ok(Refinement {
        fields: fields.clone(),
        notes: clip(&notes, 1_000),
        ignored_fields,
    })
}

/// AI 细化结果：应用了几个选择器、丢弃了哪些不在探测里的值。
#[derive(Debug, Clone)]
pub struct RefineOutcome {
    pub schema: CampusPageSchema,
    pub applied: Vec<String>,
    pub dropped: Vec<String>,
    pub notes: String,
}

fn schema_field_mut<'a>(
    schema: &'a mut CampusPageSchema,
    field: &str,
) -> Option<&'a mut String> {
    match field {
        "queryInputSelector" => Some(&mut schema.query_input_selector),
        "submitSelector" => Some(&mut schema.submit_selector),
        "itemSelector" => Some(&mut schema.item_selector),
        "titleSelector" => Some(&mut schema.title_selector),
        "linkSelector" => Some(&mut schema.link_selector),
        "authorsSelector" => Some(&mut schema.authors_selector),
        "yearSelector" => Some(&mut schema.year_selector),
        "venueSelector" => Some(&mut schema.venue_selector),
        "abstractSelector" => Some(&mut schema.abstract_selector),
        "nextPageSelector" => Some(&mut schema.next_page_selector),
        _ => None,
    }
}

/// 收集探测里真正出现过的选择器（递归找 `selector` 键，避免信任模型编造）。
fn probe_selectors(probe: &Value) -> BTreeSet<String> {
    fn walk(value: &Value, selectors: &mut BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    if key == "selector" {
                        if let Some(selector) = value.as_str() {
                            let selector = selector.trim();
                            if !selector.is_empty() {
                                selectors.insert(selector.to_string());
                            }
                        }
                    }
                    walk(value, selectors);
                }
            }
            Value::Array(values) => {
                for value in values {
                    walk(value, selectors);
                }
            }
            _ => {}
        }
    }
    let mut selectors = BTreeSet::new();
    walk(probe, &mut selectors);
    selectors
}

/// 把 AI 的 `fields` 合并进启发式规则：
/// - 只接受探测摘要里出现过的选择器；
/// - null / 空串 / 非字符串 / 不在探测里的值全部丢弃，保留启发式原值；
/// - 缺失的字段保留启发式；
/// - 结果标记 `generatedBy = "ai"`、`aiModel = <model>`。
pub fn refine_schema(
    probe: &Value,
    heuristic: &CampusPageSchema,
    refinement: &Refinement,
    model: &str,
) -> RefineOutcome {
    let selectors = probe_selectors(probe);
    let mut schema = heuristic.clone();
    let mut applied = Vec::new();
    let mut dropped = Vec::new();

    for field in CAMPUS_PAGE_FIELDS {
        let Some(value) = refinement.fields.get(field) else {
            continue;
        };
        let selector = match value {
            Value::Null => continue,
            Value::String(selector) => selector.trim(),
            _ => {
                dropped.push(format!("{field}（不是字符串）"));
                continue;
            }
        };
        if selector.is_empty() {
            continue;
        }
        if !selectors.contains(selector) {
            dropped.push(format!("{field}={selector}"));
            continue;
        }
        if selector.chars().count() > CAMPUS_PAGE_MAX_SELECTOR {
            dropped.push(format!("{field}（超过 {CAMPUS_PAGE_MAX_SELECTOR} 字符）"));
            continue;
        }
        if let Some(slot) = schema_field_mut(&mut schema, field) {
            *slot = selector.to_string();
            applied.push(field.to_string());
        }
    }

    schema.generated_by = "ai".to_string();
    schema.ai_model = clip(model.trim(), AI_MAX_MODEL);
    if !refinement.notes.is_empty() {
        schema.notes = refinement.notes.clone();
    }
    RefineOutcome {
        schema,
        applied,
        dropped,
        notes: refinement.notes.clone(),
    }
}

/// 界面显示回复片段：压缩换行/空白，最多 `max` 个字符。
pub fn snippet(text: &str, max: usize) -> String {
    let mut compact = String::new();
    let mut last_space = false;
    for character in text.chars() {
        if character.is_whitespace() {
            if !last_space && !compact.is_empty() {
                compact.push(' ');
            }
            last_space = true;
        } else {
            compact.push(character);
            last_space = false;
        }
    }
    clip(compact.trim(), max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_dir(label: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sciark-gtk-ai-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录");
        dir
    }

    fn sample_probe() -> Value {
        json!({
            "url": "https://example.edu/search?q=graph",
            "title": "示例检索页",
            "source": "campus-db-1",
            "loginWall": false,
            "captcha": false,
            "forms": [{
                "selector": "form#search",
                "action": "/search",
                "method": "get",
                "inputs": [
                    { "name": "q", "type": "search", "placeholder": "检索", "selector": "input[name=q]" },
                    { "name": "page", "type": "hidden", "selector": "input[name=page]" }
                ]
            }],
            "candidates": [
                { "selector": "li.result", "count": 10, "sampleTitles": ["图学习综述", "图神经网络"] },
                { "selector": "div.paper", "count": 4, "sampleTitles": ["A survey"] }
            ],
            "text": "页面正文 SECRET-BODY-TEXT 不应进入提示词",
            "capturedAt": "2026-11-22T00:00:00Z"
        })
    }

    #[test]
    fn defaults_match_m4_contract() {
        let settings = AiSettings::default();
        assert_eq!(settings.provider, "deepseek");
        assert_eq!(settings.base_url, "https://api.deepseek.com/v1");
        assert_eq!(settings.model, "deepseek-chat");
        assert_eq!(settings.temperature, 0.7);
        assert_eq!(settings.max_tokens, 2048);
        assert!(!settings.enabled);
        let json = serde_json::to_value(&settings).expect("序列化设置");
        assert_eq!(json["baseUrl"], "https://api.deepseek.com/v1");
        assert_eq!(json["maxTokens"], 2048);
        assert_eq!(json["enabled"], false);
    }

    #[test]
    fn settings_normalize_trims_and_clamps() {
        let settings = AiSettings {
            provider: " openai ".into(),
            base_url: " https://api.openai.com/v1/// ".into(),
            model: " gpt-4o-mini ".into(),
            temperature: 9.5,
            max_tokens: 0,
            enabled: true,
        };
        let normalized = normalize_ai_settings(&settings);
        assert_eq!(normalized.provider, "openai");
        assert_eq!(normalized.base_url, "https://api.openai.com/v1");
        assert_eq!(normalized.model, "gpt-4o-mini");
        assert_eq!(normalized.temperature, 2.0);
        assert_eq!(normalized.max_tokens, 1);

        let cold = AiSettings {
            temperature: -3.0,
            max_tokens: 999_999,
            ..AiSettings::default()
        };
        let normalized = normalize_ai_settings(&cold);
        assert_eq!(normalized.temperature, 0.0);
        assert_eq!(normalized.max_tokens, 32_768);
    }

    #[test]
    fn settings_validation_names_bad_fields() {
        let bad_provider = AiSettings {
            provider: "anthropic".into(),
            ..AiSettings::default()
        };
        let error = validate_ai_settings(&bad_provider).unwrap_err();
        assert!(error.contains("provider"));
        assert!(error.contains("deepseek / openai / custom"));

        let bad_url = AiSettings {
            base_url: "ftp://example.com/v1".into(),
            ..AiSettings::default()
        };
        assert!(validate_ai_settings(&bad_url)
            .unwrap_err()
            .contains("http:// 或 https://"));

        let long_url = AiSettings {
            base_url: format!("https://example.com/{}", "a".repeat(AI_MAX_BASE_URL)),
            ..AiSettings::default()
        };
        assert!(validate_ai_settings(&long_url)
            .unwrap_err()
            .contains("baseUrl"));

        let empty_model = AiSettings {
            model: "   ".into(),
            ..AiSettings::default()
        };
        assert!(validate_ai_settings(&normalize_ai_settings(&empty_model))
            .unwrap_err()
            .contains("model"));

        let long_model = AiSettings {
            model: "m".repeat(AI_MAX_MODEL + 1),
            ..AiSettings::default()
        };
        assert!(validate_ai_settings(&long_model)
            .unwrap_err()
            .contains("model"));
    }

    #[test]
    fn chat_endpoint_and_request_body_shape() {
        assert_eq!(
            chat_endpoint("https://api.deepseek.com/v1"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(
            chat_endpoint("https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(
            chat_endpoint("https://api.deepseek.com/v1/chat/completions"),
            "https://api.deepseek.com/v1/chat/completions"
        );
        assert_eq!(chat_endpoint("   "), "");

        let settings = AiSettings {
            model: " stub-chat ".into(),
            temperature: 0.3,
            max_tokens: 256,
            ..AiSettings::default()
        };
        let body = chat_request_body(&settings, "ping");
        assert_eq!(body["model"], "stub-chat");
        assert_eq!(body["temperature"], 0.3);
        assert_eq!(body["max_tokens"], 256);
        assert_eq!(body["stream"], false);
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"], "ping");
    }

    #[test]
    fn chat_response_parses_content_usage_and_model() {
        let raw = json!({
            "id": "stub-1",
            "object": "chat.completion",
            "model": "stub-chat",
            "choices": [{
                "index": 0,
                "message": { "role": "assistant", "content": "pong from stub · request 1" },
                "finish_reason": "stop"
            }],
            "usage": { "prompt_tokens": 11, "completion_tokens": 7, "total_tokens": 18 }
        })
        .to_string();
        let reply = parse_chat_response(&raw, Duration::from_millis(42)).unwrap();
        assert_eq!(reply.content, "pong from stub · request 1");
        assert_eq!(reply.model, "stub-chat");
        assert_eq!(reply.prompt_tokens, Some(11));
        assert_eq!(reply.completion_tokens, Some(7));
        assert_eq!(reply.total_tokens, Some(18));
        assert_eq!(reply.elapsed, Duration::from_millis(42));

        let missing = json!({ "choices": [] }).to_string();
        assert!(matches!(
            parse_chat_response(&missing, Duration::ZERO),
            Err(AiError::Decode(_))
        ));
    }

    #[test]
    fn http_errors_map_to_chinese_messages() {
        let cases = [
            (401, "密钥无效或未授权", "invalid key"),
            (403, "无权访问该模型", "forbidden"),
            (404, "地址或模型不存在", "missing"),
            (429, "请求过多", "slow down"),
            (503, "服务端错误", "boom"),
        ];
        for (status, expected, detail) in cases {
            let body = json!({ "error": { "message": detail } }).to_string();
            let message = AiError::from_status(status, &body).user_message();
            assert!(
                message.contains(expected) && message.contains(&status.to_string()),
                "HTTP {status} 文案不符：{message}"
            );
            assert!(message.contains(detail), "应带上服务端 detail：{message}");
        }
        assert!(AiError::Timeout("slow".into())
            .user_message()
            .contains("超时（60 秒）"));
        assert!(AiError::MissingKey.user_message().contains("本机 0600 文件"));
    }

    #[test]
    fn key_file_roundtrip_is_0600_and_atomic() {
        let dir = temp_dir("roundtrip");
        let data_dir = dir.to_string_lossy().to_string();
        assert_eq!(read_ai_key(&data_dir).unwrap(), None);

        let path = write_ai_key(&data_dir, "  sk-local-test\n").unwrap();
        assert_eq!(path, dir.join(AI_KEY_FILE_NAME));
        assert_eq!(read_ai_key(&data_dir).unwrap().as_deref(), Some("sk-local-test"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "密钥文件必须是 0600");
        }
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .collect();
        assert_eq!(entries.len(), 1, "写入完成后不应留下临时文件");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn key_file_clear_and_empty_key_means_unconfigured() {
        let dir = temp_dir("clear");
        let data_dir = dir.to_string_lossy().to_string();
        write_ai_key(&data_dir, "sk-a").unwrap();
        assert!(read_ai_key(&data_dir).unwrap().is_some());

        clear_ai_key(&data_dir).unwrap();
        assert_eq!(read_ai_key(&data_dir).unwrap(), None);
        // 幂等：再清除一次也成功。
        clear_ai_key(&data_dir).unwrap();

        // 空密钥等同清除，不留下空文件。
        write_ai_key(&data_dir, "sk-b").unwrap();
        write_ai_key(&data_dir, "   ").unwrap();
        assert!(!dir.join(AI_KEY_FILE_NAME).exists());
        assert_eq!(read_ai_key(&data_dir).unwrap(), None);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn probe_summary_is_bounded_and_never_contains_page_text() {
        let mut forms = Vec::new();
        for index in 0..24 {
            forms.push(json!({
                "selector": format!("form.f{index}"),
                "action": format!("/search?page={index}"),
                "method": "get",
                "inputs": [{
                    "name": "q",
                    "type": "search",
                    "placeholder": "检索词",
                    "selector": format!("form.f{index} input[name=q]")
                }]
            }));
        }
        let mut candidates = Vec::new();
        for index in 0..16 {
            candidates.push(json!({
                "selector": format!("li.result-{index}"),
                "count": index,
                "sampleTitles": ["标题一", "标题二", "标题三", "标题四"]
            }));
        }
        let probe = json!({
            "url": "https://example.edu/search",
            "title": "超长探测",
            "source": "campus-db-1",
            "forms": forms,
            "candidates": candidates,
            "text": "SENSITIVE-BODY-TEXT",
            "capturedAt": "2026-11-22T00:00:00Z"
        });
        let summary = probe_summary(&probe);
        assert!(
            summary.chars().count() <= AI_PROBE_SUMMARY_MAX,
            "摘要 {} 字符，超过上限",
            summary.chars().count()
        );
        assert!(!summary.contains("SENSITIVE-BODY-TEXT"));
        let parsed: Value = serde_json::from_str(&summary).expect("摘要应是 JSON");
        assert!(parsed["forms"].as_array().unwrap().len() <= 10);
        let rendered_candidates = parsed["candidates"].as_array().unwrap();
        assert!(rendered_candidates.len() <= 8);
        for candidate in rendered_candidates {
            assert!(candidate["sampleTitles"].as_array().unwrap().len() <= 3);
        }
        assert_eq!(parsed["title"], "超长探测");
        assert_eq!(parsed["source"], "campus-db-1");
    }

    #[test]
    fn refine_keeps_only_probe_selectors_and_heuristic_fallbacks() {
        let probe = sample_probe();
        let heuristic = CampusPageSchema {
            url: "https://example.edu/search?q=graph".into(),
            title: "示例检索页".into(),
            query_input_selector: "form#heuristic-input".into(),
            submit_selector: "button#heuristic-submit".into(),
            item_selector: "li.heuristic".into(),
            title_selector: "h3.heuristic".into(),
            link_selector: "a.heuristic".into(),
            generated_by: "heuristic".into(),
            confidence: 0.6,
            notes: "启发式说明".into(),
            ..CampusPageSchema::default()
        };
        let reply = json!({
            "fields": {
                "queryInputSelector": "input[name=q]",
                "submitSelector": "form#search",
                "itemSelector": "li.result",
                "titleSelector": "h3.not-in-probe",
                "linkSelector": null,
                "abstractSelector": "div.abstract-not-in-probe",
                "madeUpField": "whatever"
            },
            "notes": "搜索结果在 li.result 里"
        })
        .to_string();
        let refinement = parse_refinement_reply(&reply).unwrap();
        assert_eq!(refinement.ignored_fields, vec!["madeUpField"]);
        let outcome = refine_schema(&probe, &heuristic, &refinement, "stub-chat");

        assert_eq!(outcome.schema.query_input_selector, "input[name=q]");
        assert_eq!(outcome.schema.submit_selector, "form#search");
        assert_eq!(outcome.schema.item_selector, "li.result");
        // 模型编造的 / null 的字段保留启发式，或保留原来的空值。
        assert_eq!(outcome.schema.title_selector, "h3.heuristic");
        assert_eq!(outcome.schema.link_selector, "a.heuristic");
        assert_eq!(outcome.schema.abstract_selector, "");
        assert_eq!(outcome.schema.generated_by, "ai");
        assert_eq!(outcome.schema.ai_model, "stub-chat");
        assert_eq!(outcome.schema.notes, "搜索结果在 li.result 里");
        assert_eq!(outcome.applied.len(), 3);
        assert_eq!(outcome.dropped.len(), 2);
        assert!(outcome.dropped.iter().any(|item| item.contains("h3.not-in-probe")));
        assert!(outcome
            .dropped
            .iter()
            .any(|item| item.contains("div.abstract-not-in-probe")));
    }

    #[test]
    fn refinement_reply_accepts_markdown_fences_and_rejects_missing_fields() {
        let fenced = "```json\n{\"fields\":{\"itemSelector\":\"li.result\"},\"notes\":\"ok\"}\n```";
        let refinement = parse_refinement_reply(fenced).unwrap();
        assert_eq!(refinement.fields["itemSelector"], "li.result");
        assert_eq!(refinement.notes, "ok");

        assert!(parse_refinement_reply("not json").is_err());
        assert!(parse_refinement_reply("{\"notes\":\"no fields\"}").is_err());
    }
}

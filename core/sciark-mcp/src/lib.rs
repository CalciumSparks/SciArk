//! SciArk MCP (Model Context Protocol) server library.
//!
//! Exposes the shared `sciark-core` JSON RPC surface to AI agents over MCP. The server
//! is a stateless adapter: every tool call is dispatched through [`Core::dispatch`], so
//! the Rust core remains the only SQLite writer and the single validator of every
//! invariant. The MCP layer performs no model calls, stores no keys and never touches
//! the database directly.
//!
//! Two transports are supported:
//!
//! - stdio: newline-delimited JSON-RPC 2.0 messages ([`run_stdio`]);
//! - optional local Streamable-HTTP-style POST endpoint ([`serve_http`], [`handle_http_request`]).
//!
//! Protocol version: MCP `2025-06-18` (negotiated against `2025-03-26` and `2024-11-05`).

mod tools;

use std::io::{self, BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use sciark_core::Core;
use serde_json::{json, Map, Value};

pub use tools::write_hint;

/// MCP protocol versions this server can speak, newest first.
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Latest protocol version used when a client requests an unknown or missing version.
pub const LATEST_PROTOCOL_VERSION: &str = SUPPORTED_PROTOCOL_VERSIONS[0];
/// `serverInfo.name` reported in `initialize`.
pub const SERVER_NAME: &str = "sciark-mcp";
/// `serverInfo.version` reported in `initialize` and `GET /health`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Maximum accepted HTTP request body (1 MiB).
pub const MAX_HTTP_BODY_BYTES: usize = 1024 * 1024;
/// Maximum characters of JSON text returned in a tool result `content[0].text`.
pub const MAX_TOOL_TEXT_CHARS: usize = 120_000;
/// Maximum compact JSON byte length for which `structuredContent` is also returned.
pub const MAX_STRUCTURED_BYTES: usize = 100_000;

/// JSON-RPC 2.0 error codes used by the MCP layer.
pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;
pub const RESOURCE_NOT_FOUND: i64 = -32002;

const INSTRUCTIONS: &str = "SciArk 是本地优先的科研工作台；本 MCP 服务让智能体通过 Rust 核心访问本地 SQLite 课题库。\
先调用 sciark_status / list_projects 了解环境，再用 get_project 读取课题上下文。\
不要编造文献、引用、数字或结论；校园订阅数据库必须在用户自己的浏览器会话中检索，本服务不会登录、抓取或绕过付费墙/验证码。\
写操作（create_project、import_papers、apply_document、create_evidence、create_claim、decide_claim、apply_document、editor_* 等）会修改本地课题库，调用前必须向用户说明并取得确认；核心会校验全部不变量。\
AI 任务可用 ai_task_prepare 取得核心编译的提示词与出站范围，由你自行推理后用 ai_task_verify 校验，再以 editor_create_suggestion 提交建议。\
需要只读接入时可使用 --read-only 启动，写工具会被隐藏并拒绝。";

const GUIDE_MARKDOWN: &str = "\
# SciArk MCP 数据与边界说明

SciArk 是一个本地优先的科研工作台：课题库、附件、修订、证据卡、断言连接与复核记录都保存在用户本机的 SQLite 数据库中。
本 MCP 服务（`sciark-mcp`）只是 Rust 核心（`sciark-core`）的协议适配器：

- **核心是唯一 SQLite 写入者**：MCP 服务不直接打开或写入 `sciark.db`，所有读写都通过核心的 JSON RPC 完成，核心负责迁移、CAS 修订与全部数据校验。
- **不调用模型、不保存密钥**：MCP 服务与核心都不发起模型请求，也不知道任何 API Key。`ai_task_prepare` 只编译提示词与出站统计 `egress`；真正的推理由智能体或用户自己的客户端完成，随后用 `ai_task_verify` 做确定性校验。
- **不编造来源**：`import_papers` 只应导入 `search_literature` 或用户实际找到的真实题录；证据卡的 `quote` 必须是来源段落的字面子串；断言的 `claimText` 必须字面出现在正文段落中。
- **校园访问边界**：`literature.search` 只查询免费、免密钥的来源，不携带账号、Cookie 或令牌。30 个校园订阅数据库与 3 个渠道只能在用户自己的校园浏览器会话中由用户登录检索，本服务不自动化登录、不绕过付费墙、验证码、DRM 或数据库访问控制。
- **AI 建议与人工决定**：AI 产出只能通过 `editor_create_suggestion` 进入建议收件箱（`source: \"ai\"` 会触发保真守卫），或作为 `proposed` 断言连接；采纳/拒绝与复核处置（`editor_decide`、`decide_claim`、`review_decide`）是用户决定，调用前必须取得用户确认。
- **复核是提示而非指控**：`review_run` 只在本地按确定性规则检查文稿，不调用模型，不修改正文，也不判断作者意图；每条发现给出观察、可能的合理解释与核查建议。
- **更新检查只读**：`check_update` 只读取更新清单，绝不下载、安装或启动任何程序。
- **只读模式**：以 `--read-only` 启动时，全部写工具从 `tools/list` 中移除并被拒绝，适合只想让智能体阅读与分析的场景。

## 推荐流程

1. `sciark_status` / `list_projects` → `get_project` 了解课题与现有文献、文稿。
2. 文献：`search_literature`（外部网络）→ 人工确认 → `import_papers`；`search_passages` → `create_evidence`（字面摘录）。
3. 写作：`get_draft` 记录 `revision` → 通过 `editor_create_suggestion` 提建议；整稿保存必须携带正确的 `baseRevision`。
4. 复核：`review_run` → 用户决定 → `review_decide`。
5. 智能任务：`ai_tasks_list` → `ai_task_prepare` → 自行推理 → `ai_task_verify`。
";

/// A JSON-RPC 2.0 error produced before or during dispatch.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    pub fn parse_error(message: impl Into<String>) -> Self {
        Self::new(PARSE_ERROR, message)
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(INVALID_REQUEST, message)
    }

    pub fn method_not_found(method: &str) -> Self {
        Self::new(METHOD_NOT_FOUND, format!("Method not found: {method}"))
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(INVALID_PARAMS, message)
    }

    pub fn resource_not_found(uri: &str) -> Self {
        Self::new(RESOURCE_NOT_FOUND, format!("Resource not found: {uri}"))
            .with_data(json!({ "uri": uri }))
    }

    /// Render as a JSON-RPC 2.0 error response for `id`.
    pub fn to_response(&self, id: Value) -> Value {
        let mut error = Map::new();
        error.insert("code".to_string(), json!(self.code));
        error.insert("message".to_string(), json!(self.message));
        if let Some(data) = &self.data {
            error.insert("data".to_string(), data.clone());
        }
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": Value::Object(error),
        })
    }
}

/// Core-side failure carried as an MCP tool execution error (`isError: true`).
#[derive(Debug, Clone)]
struct CoreFailure {
    code: String,
    message: String,
    data: Option<Value>,
}

impl CoreFailure {
    fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "internal_error".to_string(),
            message: message.into(),
            data: None,
        }
    }

    fn from_envelope(value: &Value) -> Self {
        let error = value.get("error");
        let code = error
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("internal_error")
            .to_string();
        let message = error
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("core returned an error without a message")
            .to_string();
        let data = error.and_then(|e| e.get("data")).cloned();
        Self {
            code,
            message,
            data,
        }
    }

    /// The JSON document placed in `content[0].text` for a failed tool call.
    fn to_json(&self) -> Value {
        let mut error = Map::new();
        error.insert("code".to_string(), json!(self.code));
        error.insert("message".to_string(), json!(self.message));
        if let Some(data) = &self.data {
            error.insert("data".to_string(), data.clone());
        }
        json!({ "ok": false, "error": Value::Object(error) })
    }
}

/// The MCP server: a core handle plus presentation/read-only settings.
#[derive(Debug, Clone)]
pub struct McpServer {
    core: Core,
    read_only: bool,
    version: &'static str,
}

impl McpServer {
    /// Build a server over `core`. `read_only` hides and refuses every write tool.
    pub fn new(core: Core, read_only: bool) -> Self {
        Self {
            core,
            read_only,
            version: VERSION,
        }
    }

    /// Override the reported version string (used by tests).
    pub fn with_version(mut self, version: &'static str) -> Self {
        self.version = version;
        self
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    pub fn version(&self) -> &'static str {
        self.version
    }

    /// Tools currently exposed by `tools/list`, already filtered for `--read-only`.
    pub fn visible_tools(&self) -> Vec<Value> {
        tools::all_tools()
            .into_iter()
            .filter(|tool| !(self.read_only && tool.write))
            .map(|tool| tool.to_json())
            .collect()
    }

    /// Handle one already-decoded JSON value: object → single message, array → batch.
    pub fn handle_value(&self, value: &Value) -> Option<Value> {
        match value {
            Value::Array(items) => self.handle_batch(items),
            other => self.handle_message(other),
        }
    }

    /// Handle a batch (JSON-RPC array). Returns `None` when every item was a notification.
    pub fn handle_batch(&self, items: &[Value]) -> Option<Value> {
        if items.is_empty() {
            return Some(
                RpcError::invalid_request("Invalid Request: batch must not be empty")
                    .to_response(Value::Null),
            );
        }
        let mut responses = Vec::new();
        for item in items {
            if let Some(response) = self.handle_message(item) {
                responses.push(response);
            }
        }
        if responses.is_empty() {
            None
        } else {
            Some(Value::Array(responses))
        }
    }

    /// Handle one JSON-RPC message object. Returns `None` for notifications.
    pub fn handle_message(&self, message: &Value) -> Option<Value> {
        let Value::Object(object) = message else {
            return Some(
                RpcError::invalid_request("Invalid Request: message must be a JSON object")
                    .to_response(Value::Null),
            );
        };
        let id_present = object.contains_key("id");
        let id = object.get("id").cloned().unwrap_or(Value::Null);
        if !matches!(id, Value::Null | Value::String(_) | Value::Number(_)) {
            return Some(
                RpcError::invalid_request("Invalid Request: id must be a string, number or null")
                    .to_response(Value::Null),
            );
        }
        let response_id = if id_present { id.clone() } else { Value::Null };
        if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(
                RpcError::invalid_request("Invalid Request: jsonrpc must be \"2.0\"")
                    .to_response(response_id),
            );
        }
        let method = match object.get("method") {
            Some(Value::String(method)) if !method.trim().is_empty() => method.as_str(),
            _ => {
                return Some(
                    RpcError::invalid_request("Invalid Request: method must be a non-empty string")
                        .to_response(response_id),
                )
            }
        };
        if !id_present {
            // Notifications (including unknown notifications/*) never produce a response.
            return None;
        }
        let params = match object.get("params") {
            None | Some(Value::Null) => json!({}),
            Some(value @ Value::Object(_)) => value.clone(),
            Some(_) => {
                return Some(RpcError::invalid_params("params must be an object").to_response(id))
            }
        };
        match self.dispatch_request(method, &params) {
            Ok(result) => Some(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
            Err(error) => Some(error.to_response(id)),
        }
    }

    /// Handle one newline-delimited JSON line from stdio. Blank lines yield `None`.
    pub fn handle_line(&self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let value: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(err) => {
                let error = RpcError::parse_error(format!("Parse error: {err}"));
                return Some(error.to_response(Value::Null).to_string());
            }
        };
        self.handle_value(&value)
            .map(|response| response.to_string())
    }

    fn dispatch_request(&self, method: &str, params: &Value) -> Result<Value, RpcError> {
        match method {
            "initialize" => Ok(self.initialize_result(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.visible_tools() })),
            "tools/call" => self.tools_call(params),
            "resources/list" => Ok(json!({ "resources": resources_list() })),
            "resources/read" => self.resources_read(params),
            "prompts/list" => Ok(json!({ "prompts": [] })),
            "logging/setLevel" => Ok(json!({})),
            "completion/complete" => Err(RpcError::method_not_found(method)),
            _ => Err(RpcError::method_not_found(method)),
        }
    }

    fn initialize_result(&self, params: &Value) -> Value {
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        let protocol_version = negotiate_protocol_version(requested);
        json!({
            "protocolVersion": protocol_version,
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false },
                "logging": {},
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": self.version,
            },
            "instructions": INSTRUCTIONS,
        })
    }

    fn tools_call(&self, params: &Value) -> Result<Value, RpcError> {
        let Some(object) = params.as_object() else {
            return Err(RpcError::invalid_params("params must be an object"));
        };
        let name = match object.get("name") {
            Some(Value::String(name)) if !name.trim().is_empty() => name.as_str(),
            _ => {
                return Err(RpcError::invalid_params(
                    "params.name must be a non-empty string",
                ))
            }
        };
        let arguments = match object.get("arguments") {
            None | Some(Value::Null) => json!({}),
            Some(value @ Value::Object(_)) => value.clone(),
            Some(_) => {
                return Err(RpcError::invalid_params(
                    "params.arguments must be a JSON object",
                ))
            }
        };
        let catalog = tools::all_tools();
        let Some(tool) = catalog.iter().find(|tool| tool.name == name) else {
            return Err(RpcError::invalid_params(format!("Unknown tool: {name}")));
        };
        if self.read_only && tool.write {
            return Err(RpcError::invalid_params(format!(
                "Tool '{name}' is disabled in read-only mode"
            )));
        }
        let validated = match tools::validate_arguments(tool, &arguments) {
            Ok(value) => value,
            Err(err) => {
                return Ok(tool_error_text(format!("参数错误：{}", err.render())));
            }
        };
        match self.execute_tool(name, &validated) {
            Ok(result) => Ok(tool_success(result)),
            Err(failure) => {
                if failure.code == "conflict" {
                    // Surface the current revision synchronously so a model can fix CAS
                    // mistakes without an extra round-trip; the text keeps the JSON body.
                    let hint = failure
                        .data
                        .as_ref()
                        .and_then(|data| data.get("currentRevision"))
                        .map(|revision| format!("提示：文档已被更新，当前 revision 为 {revision}；请重新调用 get_draft 后再提交 baseRevision。"))
                        .unwrap_or_default();
                    let value = failure.to_json();
                    let text = if hint.is_empty() {
                        pretty(&value)
                    } else {
                        format!("{}\n\n{}", pretty(&value), hint)
                    };
                    return Ok(json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": text }],
                    }));
                }
                Ok(tool_error_value(&failure.to_json()))
            }
        }
    }

    /// Dispatch a core RPC with a fixed `id`; `ok:false` envelopes become [`CoreFailure`].
    fn core_call(&self, method: &str, params: Value) -> Result<Value, CoreFailure> {
        let request = json!({ "id": "mcp-1", "method": method, "params": params }).to_string();
        let outcome = self.core.dispatch(&request);
        let envelope: Value = serde_json::from_str(&outcome.body).map_err(|err| {
            CoreFailure::internal(format!("core returned undecodable JSON: {err}"))
        })?;
        match envelope.get("ok").and_then(Value::as_bool) {
            Some(true) => Ok(envelope.get("result").cloned().unwrap_or(Value::Null)),
            _ => Err(CoreFailure::from_envelope(&envelope)),
        }
    }

    fn status_value(&self) -> Result<Value, CoreFailure> {
        let version = self.core_call("core.version", json!({}))?;
        let bootstrap = self.core_call("app.bootstrap", json!({}))?;
        let project_count = bootstrap
            .get("projects")
            .and_then(Value::as_array)
            .map(|projects| projects.len())
            .unwrap_or(0);
        Ok(json!({
            "name": SERVER_NAME,
            "version": self.version,
            "coreVersion": version.get("version").cloned().unwrap_or(Value::Null),
            "contract": version.get("contract").cloned().unwrap_or(Value::Null),
            "dataDir": bootstrap.get("dataDir").cloned().unwrap_or(Value::Null),
            "dbPath": self.core.paths().db_path.display().to_string(),
            "projectCount": project_count,
            "readOnly": self.read_only,
            "toolCount": self.visible_tools().len(),
        }))
    }

    fn resources_read(&self, params: &Value) -> Result<Value, RpcError> {
        let uri = match params.get("uri").and_then(Value::as_str) {
            Some(uri) if !uri.trim().is_empty() => uri.trim(),
            _ => {
                return Err(RpcError::invalid_params(
                    "params.uri must be a non-empty string",
                ))
            }
        };
        match uri {
            "sciark://core/status" => {
                let value = self.status_value().map_err(Self::core_failure_to_rpc)?;
                Ok(resource_text(uri, "application/json", pretty(&value)))
            }
            "sciark://projects" => {
                let value = self
                    .core_call("projects.list", json!({}))
                    .map_err(Self::core_failure_to_rpc)?;
                Ok(resource_text(uri, "application/json", pretty(&value)))
            }
            "sciark://guide" => Ok(resource_text(
                uri,
                "text/markdown",
                GUIDE_MARKDOWN.to_string(),
            )),
            "sciark://deliverables" => {
                let value = self
                    .core_call("deliverable.list", json!({}))
                    .map_err(Self::core_failure_to_rpc)?;
                Ok(resource_text(uri, "application/json", pretty(&value)))
            }
            "sciark://plan" => Ok(resource_text(
                uri,
                "application/json",
                pretty(&json!({
                    "schema": "sciark-mcp-plan-hint@1",
                    "description": "Use tools `plan_list` or `plan_upcoming` with { projectId } to query local research plans and upcoming signals.",
                })),
            )),
            "sciark://timeline" => Ok(resource_text(
                uri,
                "application/json",
                pretty(&json!({
                    "schema": "sciark-mcp-timeline-hint@1",
                    "description": "Use tools `trace_timeline` or `trace_replay` with { projectId, draftId } to inspect read-only revision timelines.",
                })),
            )),
            "sciark://memory" => Ok(resource_text(
                uri,
                "application/json",
                pretty(&json!({
                    "schema": "sciark-mcp-memory-hint@1",
                    "description": "Use tool `memory_list` with { projectId } to read L1/L2/L3 reviewable project memory entries.",
                })),
            )),
            other => Err(RpcError::resource_not_found(other)),
        }
    }

    fn core_failure_to_rpc(failure: CoreFailure) -> RpcError {
        let data = failure.to_json();
        RpcError::new(INTERNAL_ERROR, failure.message).with_data(data)
    }

    fn execute_tool(&self, name: &str, args: &Value) -> Result<Value, CoreFailure> {
        match name {
            "sciark_status" => self.status_value(),
            "list_projects" => self.core_call("projects.list", json!({})),
            "get_project" => self.tool_get_project(args),
            "list_papers" => self.core_call("papers.list", args.clone()),
            "search_literature" => self.core_call("literature.search", args.clone()),
            "list_sources" => self.tool_list_sources(),
            "fulltext_capabilities" => self.core_call("fulltext.capabilities", json!({})),
            "campus_calibration" => self.core_call("campus.calibration", json!({})),
            "search_passages" => self.core_call("search.query", args.clone()),
            "list_evidence" => self.core_call("evidence.list", args.clone()),
            "list_claims" => self.core_call("claims.list", args.clone()),
            "get_draft" => self.core_call("document.get", args.clone()),
            "list_drafts" => self.core_call("drafts.list", args.clone()),
            "review_run" => self.core_call("review.run", args.clone()),
            "ai_tasks_list" => self.core_call("ai.tasks.list", json!({})),
            "ai_task_prepare" => self.core_call("ai.tasks.prepare", args.clone()),
            "ai_task_verify" => self.core_call("ai.verify", args.clone()),
            "connector_registry" => self.core_call("connector.registry", json!({})),
            "trace_timeline" => self.core_call("trace.timeline", args.clone()),
            "check_update" => self.core_call("app.checkUpdate", args.clone()),
            "discover_reports_list" => self.core_call("discover.reports.list", args.clone()),
            "analysis_list" => self.core_call("analysis.list", args.clone()),
            "get_analysis" => self.core_call("analysis.get", args.clone()),
            "analysis_coverage" => self.core_call("analysis.coverage", args.clone()),
            "index_status" => self.core_call("index.status", args.clone()),
            "editor_diagnostics" => self.core_call("editor.diagnostics", args.clone()),
            "longform_status" => self.tool_longform_status(args),
            // Phase 12 V2 read-only tools.
            "plan_list" => self.core_call("plan.list", args.clone()),
            "plan_upcoming" => self.core_call("plan.upcoming", args.clone()),
            "trace_replay" => self.core_call("trace.replay", args.clone()),
            "deliverable_list" => self.core_call("deliverable.list", json!({})),
            "workflow_list" => self.core_call("workflow.list", args.clone()),
            "memory_list" => self.core_call("memory.list", args.clone()),
            "screening_list" => self.core_call("screening.list", args.clone()),
            "practice_stats" => self.core_call("practice.stats", args.clone()),
            // Write tools. Hidden and refused when `self.read_only` is true.
            "create_project" => self.core_call("projects.create", args.clone()),
            "update_project" => self.core_call("projects.update", args.clone()),
            "import_papers" => self.core_call("papers.import", args.clone()),
            "save_discover_report" => self.core_call("discover.report.save", args.clone()),
            "create_evidence" => self.core_call("evidence.create", args.clone()),
            "update_evidence" => self.core_call("evidence.update", args.clone()),
            "create_claim" => self.core_call("claims.create", args.clone()),
            "decide_claim" => self.core_call("claims.decide", args.clone()),
            "review_decide" => self.core_call("review.decide", args.clone()),
            "apply_document" => self.core_call("document.apply", args.clone()),
            "editor_create_suggestion" => {
                let mut params = args.clone();
                if let Some(object) = params.as_object_mut() {
                    // MCP agents are AI callers: default the suggestion source to "ai" so
                    // the core's fidelity guard runs unless the caller says otherwise.
                    object
                        .entry("source".to_string())
                        .or_insert_with(|| json!("ai"));
                }
                self.core_call("editor.createSuggestion", params)
            }
            "editor_decide" => self.core_call("editor.decide", args.clone()),
            other => Err(CoreFailure::internal(format!("unknown tool: {other}"))),
        }
    }

    fn tool_get_project(&self, args: &Value) -> Result<Value, CoreFailure> {
        let project_id = args
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let project = self.core_call("projects.open", json!({ "id": project_id }))?;
        let papers = self.core_call(
            "papers.list",
            json!({ "projectId": project_id, "limit": 50 }),
        )?;
        let drafts = self.core_call("drafts.list", json!({ "projectId": project_id }))?;
        let index = match self.core_call("index.status", json!({ "projectId": project_id })) {
            Ok(value) => value,
            // Index-only legacy launcher projects have no native database row; a missing
            // project in index.status degrades to null instead of failing the overview.
            Err(failure) if failure.code == "not_found" => Value::Null,
            Err(failure) => return Err(failure),
        };
        let items = papers.get("papers").cloned().unwrap_or_else(|| json!([]));
        let total = papers.get("total").cloned().unwrap_or_else(|| json!(0));
        let draft_list = drafts.get("drafts").cloned().unwrap_or_else(|| json!([]));
        Ok(json!({
            "project": project,
            "papers": { "total": total, "items": items },
            "drafts": draft_list,
            "index": index,
        }))
    }

    fn tool_list_sources(&self) -> Result<Value, CoreFailure> {
        let sources = self.core_call("literature.sources", json!({}))?;
        let campus = self.core_call("literature.campusSources", json!({}))?;
        Ok(json!({
            "sources": sources.get("sources").cloned().unwrap_or_else(|| json!([])),
            "campusSources": campus.get("sources").cloned().unwrap_or_else(|| json!([])),
        }))
    }

    fn tool_longform_status(&self, args: &Value) -> Result<Value, CoreFailure> {
        let blueprint = self.core_call("longform.get", args.clone())?;
        let progress = self.core_call("longform.progress", args.clone())?;
        Ok(json!({
            "blueprint": blueprint.get("blueprint").cloned().unwrap_or(Value::Null),
            "progress": progress,
        }))
    }
}

/// Negotiate the MCP protocol version: echo supported requests, otherwise use the latest.
pub fn negotiate_protocol_version(requested: Option<&str>) -> &'static str {
    match requested {
        Some(version) if SUPPORTED_PROTOCOL_VERSIONS.contains(&version) => {
            SUPPORTED_PROTOCOL_VERSIONS
                .iter()
                .copied()
                .find(|candidate| *candidate == version)
                .unwrap_or(LATEST_PROTOCOL_VERSION)
        }
        _ => LATEST_PROTOCOL_VERSION,
    }
}

/// Static `resources/list` entries.
pub fn resources_list() -> Vec<Value> {
    vec![
        json!({
            "uri": "sciark://core/status",
            "name": "SciArk 核心状态",
            "description": "当前核心版本、契约版本、数据目录、数据库路径、课题数量、只读模式与工具数量。",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "sciark://projects",
            "name": "SciArk 课题列表",
            "description": "本地课题库中的课题列表（与 projects.list 结果一致）。",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "sciark://guide",
            "name": "SciArk 数据与边界说明",
            "description": "SciArk MCP 的数据边界、隐私约束、推荐工作流与只读模式说明（中文 Markdown）。",
            "mimeType": "text/markdown",
        }),
        json!({
            "uri": "sciark://deliverables",
            "name": "SciArk 交付物模板列表",
            "description": "6 种本地结构化交付物模板（研究报告/政策简报/系统综述/审稿回复/证据表/投稿包）。",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "sciark://plan",
            "name": "SciArk 计划日历说明",
            "description": "指引如何通过 plan_list / plan_upcoming 读取课题计划与待办信号。",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "sciark://timeline",
            "name": "SciArk 时间线与回放说明",
            "description": "指引如何通过 trace_timeline / trace_replay 读取只读时间线与修订回放。",
            "mimeType": "application/json",
        }),
        json!({
            "uri": "sciark://memory",
            "name": "SciArk 三层记忆说明",
            "description": "指引如何通过 memory_list 读取 L1/L2/L3 可审阅记忆条目。",
            "mimeType": "application/json",
        }),
    ]
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "null".to_string())
}

fn resource_text(uri: &str, mime_type: &str, text: String) -> Value {
    json!({
        "contents": [{
            "uri": uri,
            "mimeType": mime_type,
            "text": text,
        }]
    })
}

fn tool_error_text(text: String) -> Value {
    json!({
        "isError": true,
        "content": [{ "type": "text", "text": text }],
    })
}

fn tool_error_value(error: &Value) -> Value {
    tool_error_text(pretty(error))
}

fn tool_success(value: Value) -> Value {
    let compact = serde_json::to_string(&value).unwrap_or_else(|_| "null".to_string());
    let pretty_text = pretty(&value);
    let mut text = pretty_text;
    if text.chars().count() > MAX_TOOL_TEXT_CHARS {
        if compact.chars().count() <= MAX_TOOL_TEXT_CHARS {
            text = compact.clone();
        } else {
            let mut truncated: String = text.chars().take(MAX_TOOL_TEXT_CHARS).collect();
            truncated.push_str("\n…(truncated)");
            text = truncated;
        }
    }
    let mut result = json!({
        "isError": false,
        "content": [{ "type": "text", "text": text }],
    });
    if value.is_object() && compact.len() <= MAX_STRUCTURED_BYTES {
        result["structuredContent"] = value;
    }
    result
}

/// Run the stdio transport: read newline-delimited JSON-RPC from `reader`, write compact
/// single-line responses to `writer`. Blank lines are ignored and notifications produce
/// no output. Diagnostics are never written here.
pub fn run_stdio<R: BufRead, W: Write>(
    server: &McpServer,
    mut reader: R,
    writer: &mut W,
) -> io::Result<()> {
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let read = reader.read_until(b'\n', &mut buffer)?;
        if read == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buffer);
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(response) = server.handle_line(line) {
            writer.write_all(response.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// Result of one HTTP request handled by [`handle_http_request`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl HttpReply {
    fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            content_type: "application/json",
            body: value.to_string().into_bytes(),
        }
    }

    fn empty(status: u16) -> Self {
        Self {
            status,
            content_type: "",
            body: Vec::new(),
        }
    }
}

/// Handle one HTTP request against the MCP route table. The socket layer passes the
/// method, the raw request target (path plus optional query) and the decoded body.
///
/// Routes:
/// - `OPTIONS *` → 204 (CORS preflight);
/// - `GET /health` → 200 `{"status":"ok","server":"sciark-mcp","version":...}`;
/// - `POST /mcp` and `POST /` → 200 JSON-RPC response, 202 empty for notifications;
/// - known path with wrong method → 405; unknown path → 404; body > 1 MiB → 413.
pub fn handle_http_request(
    server: &McpServer,
    method: &str,
    target: &str,
    body: &[u8],
) -> HttpReply {
    let method = method.trim().to_ascii_uppercase();
    if method == "OPTIONS" {
        return HttpReply::empty(204);
    }
    let path = target.split(['?', '#']).next().unwrap_or("/");
    match (method.as_str(), path) {
        ("GET", "/health") => HttpReply::json(
            200,
            &json!({
                "status": "ok",
                "server": SERVER_NAME,
                "version": server.version,
            }),
        ),
        ("POST", "/mcp") | ("POST", "/") => {
            if body.len() > MAX_HTTP_BODY_BYTES {
                return HttpReply::json(
                    413,
                    &json!({ "error": "request body exceeds 1 MiB limit" }),
                );
            }
            let text = String::from_utf8_lossy(body);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                let error = RpcError::parse_error("Parse error: empty request body");
                return HttpReply::json(200, &error.to_response(Value::Null));
            }
            let value: Value = match serde_json::from_str(trimmed) {
                Ok(value) => value,
                Err(err) => {
                    let error = RpcError::parse_error(format!("Parse error: {err}"));
                    return HttpReply::json(200, &error.to_response(Value::Null));
                }
            };
            match server.handle_value(&value) {
                Some(response) => HttpReply::json(200, &response),
                None => HttpReply::empty(202),
            }
        }
        (_, "/health") | (_, "/mcp") | (_, "/") => HttpReply::json(
            405,
            &json!({ "error": format!("method {method} is not allowed for {path}") }),
        ),
        _ => HttpReply::json(404, &json!({ "error": format!("not found: {path}") })),
    }
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    }
}

/// Serialize a reply (status line, CORS and connection-close headers, body).
pub fn render_http_reply(reply: &HttpReply) -> Vec<u8> {
    let mut head = String::new();
    head.push_str(&format!(
        "HTTP/1.1 {} {}\r\n",
        reply.status,
        status_text(reply.status)
    ));
    if !reply.content_type.is_empty() {
        head.push_str(&format!("Content-Type: {}\r\n", reply.content_type));
    }
    head.push_str(&format!("Content-Length: {}\r\n", reply.body.len()));
    head.push_str("Connection: close\r\n");
    head.push_str("Access-Control-Allow-Origin: *\r\n");
    head.push_str("Access-Control-Allow-Headers: content-type,mcp-protocol-version\r\n");
    head.push_str("Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n");
    if reply.status == 405 {
        head.push_str("Allow: GET, POST, OPTIONS\r\n");
    }
    head.push_str("\r\n");
    let mut bytes = head.into_bytes();
    bytes.extend_from_slice(&reply.body);
    bytes
}

/// Bind `addr` (for example `127.0.0.1:8765`) and serve HTTP requests serially until the
/// listener fails. Everything about binding is reported to the caller; diagnostics go to
/// stderr in `main`.
pub fn run_http(server: &McpServer, addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(addr).map_err(|err| format!("cannot bind {addr}: {err}"))?;
    let local = listener
        .local_addr()
        .map(|addr| addr.to_string())
        .unwrap_or_else(|_| addr.to_string());
    eprintln!(
        "sciark-mcp: HTTP MCP endpoint at http://{local}/mcp (health: http://{local}/health)"
    );
    serve_http(server, listener).map_err(|err| format!("HTTP server error: {err}"))
}

/// Serve connections from an already-bound listener sequentially. Each connection is
/// handled to completion and closed (`Connection: close`), which also serializes access
/// to the local SQLite store without any extra locking.
pub fn serve_http(server: &McpServer, listener: TcpListener) -> io::Result<()> {
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                if let Err(err) = handle_http_connection(server, stream) {
                    eprintln!("sciark-mcp: HTTP connection error: {err}");
                }
            }
            Err(err) => {
                eprintln!("sciark-mcp: HTTP accept error: {err}");
            }
        }
    }
    Ok(())
}

fn handle_http_connection(server: &McpServer, mut stream: TcpStream) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let reply = match read_http_request(&mut stream) {
        Ok(Some(request)) => {
            handle_http_request(server, &request.method, &request.target, &request.body)
        }
        Ok(None) => return Ok(()),
        Err(ReadError::Closed) => return Ok(()),
        Err(ReadError::Reply(reply)) => reply,
    };
    stream.write_all(&render_http_reply(&reply))?;
    stream.flush()
}

struct HttpRequest {
    method: String,
    target: String,
    body: Vec<u8>,
}

enum ReadError {
    /// Close the connection without a response (peer closed before sending anything).
    Closed,
    Reply(HttpReply),
}

impl From<io::Error> for ReadError {
    fn from(err: io::Error) -> Self {
        if matches!(
            err.kind(),
            io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::TimedOut
                | io::ErrorKind::WouldBlock
        ) {
            ReadError::Closed
        } else {
            ReadError::Reply(HttpReply::json(
                400,
                &json!({ "error": format!("cannot read request: {err}") }),
            ))
        }
    }
}

const MAX_HEADER_BYTES: usize = 64 * 1024;

struct ConnBuffer<'a> {
    stream: &'a mut TcpStream,
    data: Vec<u8>,
    pos: usize,
}

impl<'a> ConnBuffer<'a> {
    fn fill(&mut self) -> io::Result<usize> {
        let mut chunk = [0u8; 8192];
        let read = self.stream.read(&mut chunk)?;
        if read > 0 {
            self.data.extend_from_slice(&chunk[..read]);
        }
        Ok(read)
    }

    fn pending(&self) -> &[u8] {
        &self.data[self.pos..]
    }

    fn consume(&mut self, count: usize) {
        self.pos += count;
    }

    /// Read one CRLF (or LF) terminated line from the buffer.
    fn read_line(&mut self, limit: usize) -> io::Result<Option<Vec<u8>>> {
        loop {
            if let Some(index) = self.pending().iter().position(|byte| *byte == b'\n') {
                let mut line: Vec<u8> = self.pending()[..index].to_vec();
                self.consume(index + 1);
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return Ok(Some(line));
            }
            if self.pending().len() > limit {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
            }
            if self.fill()? == 0 {
                return Ok(None);
            }
        }
    }

    fn read_exact_bytes(&mut self, count: usize) -> io::Result<Vec<u8>> {
        while self.pending().len() < count {
            if self.fill()? == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "request body ended early",
                ));
            }
        }
        let bytes = self.pending()[..count].to_vec();
        self.consume(count);
        Ok(bytes)
    }
}

fn find_header_end(bytes: &[u8]) -> Option<(usize, usize)> {
    if let Some(index) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
        return Some((index, 4));
    }
    bytes
        .windows(2)
        .position(|window| window == b"\n\n")
        .map(|index| (index, 2))
}

fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpRequest>, ReadError> {
    let mut conn = ConnBuffer {
        stream,
        data: Vec::new(),
        pos: 0,
    };
    // Read until the end of the header block.
    let (header_bytes_len, delimiter_len) = loop {
        if let Some(found) = find_header_end(conn.pending()) {
            break found;
        }
        if conn.pending().len() > MAX_HEADER_BYTES {
            return Err(ReadError::Reply(HttpReply::json(
                431,
                &json!({ "error": "request headers too large" }),
            )));
        }
        if conn.fill().map_err(ReadError::from)? == 0 {
            if conn.pending().is_empty() {
                return Ok(None);
            }
            return Err(ReadError::Closed);
        }
    };
    let header_block = conn.pending()[..header_bytes_len].to_vec();
    conn.consume(header_bytes_len + delimiter_len);
    let header_text = String::from_utf8_lossy(&header_block);
    let mut lines = header_text.split('\n');
    let request_line = lines.next().unwrap_or("").trim().trim_end_matches('\r');
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let http_version = parts.next().unwrap_or("HTTP/1.1").to_string();
    if method.is_empty() || !http_version.starts_with("HTTP/") {
        return Err(ReadError::Reply(HttpReply::json(
            400,
            &json!({ "error": "malformed request line" }),
        )));
    }
    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut expect_continue = false;
    for line in lines {
        let line = line.trim().trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "content-length" => match value.parse::<usize>() {
                Ok(length) => content_length = Some(length),
                Err(_) => {
                    return Err(ReadError::Reply(HttpReply::json(
                        400,
                        &json!({ "error": "invalid Content-Length" }),
                    )))
                }
            },
            "transfer-encoding" if value.to_ascii_lowercase().contains("chunked") => {
                chunked = true;
            }
            "expect" if value.eq_ignore_ascii_case("100-continue") => {
                expect_continue = true;
            }
            _ => {}
        }
    }
    if content_length.is_some_and(|length| length > MAX_HTTP_BODY_BYTES) {
        return Err(ReadError::Reply(HttpReply::json(
            413,
            &json!({ "error": "request body exceeds 1 MiB limit" }),
        )));
    }
    if expect_continue {
        let _ = conn.stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let body = if chunked {
        read_chunked_body(&mut conn)?
    } else {
        conn.read_exact_bytes(content_length.unwrap_or(0))
            .map_err(ReadError::from)?
    };
    Ok(Some(HttpRequest {
        method,
        target,
        body,
    }))
}

fn read_chunked_body(conn: &mut ConnBuffer<'_>) -> Result<Vec<u8>, ReadError> {
    let mut body = Vec::new();
    loop {
        let Some(line) = conn.read_line(1024).map_err(ReadError::from)? else {
            return Err(ReadError::Closed);
        };
        let line = String::from_utf8_lossy(&line);
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = match usize::from_str_radix(size_text, 16) {
            Ok(size) => size,
            Err(_) => {
                return Err(ReadError::Reply(HttpReply::json(
                    400,
                    &json!({ "error": "invalid chunk size" }),
                )))
            }
        };
        if size == 0 {
            // Consume trailers until the terminating blank line.
            while let Some(trailer) = conn.read_line(MAX_HEADER_BYTES).map_err(ReadError::from)? {
                if trailer.is_empty() {
                    break;
                }
            }
            break;
        }
        if body.len().saturating_add(size) > MAX_HTTP_BODY_BYTES {
            return Err(ReadError::Reply(HttpReply::json(
                413,
                &json!({ "error": "request body exceeds 1 MiB limit" }),
            )));
        }
        let chunk = conn.read_exact_bytes(size).map_err(ReadError::from)?;
        body.extend_from_slice(&chunk);
        // Trailing CRLF after the chunk data.
        let _ = conn.read_line(2).map_err(ReadError::from)?;
    }
    Ok(body)
}

//! M6.1 connector registry, audit events and run traces.
//!
//! Three pieces live here because they share one rule: an external tool or a long running
//! step must leave a local, readable trail.
//!
//! - [`registry`] lists the connectors the clients may call. It is static data: adding a
//!   connector is a deliberate code change, not a settings toggle.
//! - `connector_events` is an append-only audit row per call (target, parameter summary,
//!   status, whether the user confirmed, optional result path). It never stores article
//!   text, PDF bytes or credentials.
//! - `workflow_runs` + `run_frames` are the ClawsGo-style trace: a run has a kind and a
//!   status, and ordered frames carry the short summaries a client replays. A frame is an
//!   audit view, not a re-execution log.
//!
//! The core performs no network I/O here: clients call the connector, then record what
//! happened. That keeps keys and third-party credentials out of the core.

use rusqlite::{params, Connection, OptionalExtension, Row};

use serde::Deserialize;

use crate::error::CoreError;
use crate::store::now_iso8601;

/// Schema name reported by `connector.registry`.
pub const REGISTRY_SCHEMA: &str = "sciark-connectors@1";

/// Maximum length of `action`.
pub const MAX_ACTION_CHARS: usize = 40;
/// Maximum length of `target`.
pub const MAX_TARGET_CHARS: usize = 500;
/// Maximum length of the parameter summary.
pub const MAX_SUMMARY_CHARS: usize = 400;
/// Maximum length of a result path.
pub const MAX_RESULT_PATH_CHARS: usize = 500;
/// Default and maximum event page size.
pub const DEFAULT_EVENT_LIMIT: i64 = 50;
/// Maximum event page size.
pub const MAX_EVENT_LIMIT: i64 = 100;
/// Maximum length of a run title.
pub const MAX_RUN_TITLE_CHARS: usize = 200;
/// Maximum length of a run summary or error.
pub const MAX_RUN_SUMMARY_CHARS: usize = 2_000;
/// Maximum length of a frame payload (a short human-readable summary).
pub const MAX_FRAME_PAYLOAD_CHARS: usize = 4_000;

/// How a connector is used. Clients branch on this to decide whether to open a browser,
/// ask for confirmation or call a local algorithm.
pub const MODES: [&str; 6] = [
    "read_only",
    "external_open",
    "external_manual",
    "user_confirmed",
    "user_confirmed_upload",
    "local",
];

/// One connector the clients may use.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorSpec {
    /// Stable id used by `connector.record`.
    pub id: &'static str,
    /// Human readable name.
    pub name: &'static str,
    /// `fulltext`, `code`, `review`, `compliance`, `figure`, `remote`, `local`.
    pub kind: &'static str,
    /// One of [`MODES`].
    pub mode: &'static str,
    /// True when the client must pass `userConfirmed: true`.
    pub requires_confirmation: bool,
    /// True when the user needs their own third-party account; the core never stores it.
    pub requires_account: bool,
    /// RoadMap lines this connector serves (`ft`, `an`, `ed`, `gv`, `lg`, `bl`).
    pub lines: &'static [&'static str],
    /// One-sentence boundary shown next to the connector.
    pub boundary: &'static str,
}

const CONNECTORS: [ConnectorSpec; 14] = [
    ConnectorSpec {
        id: "ar5iv",
        name: "ar5iv HTML 阅读",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "仅 arXiv；HTML 解析失败时回退 PDF，不伪造公式。",
    },
    ConnectorSpec {
        id: "catalyzex",
        name: "CatalyzeX 关联代码",
        kind: "code",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["an", "ft"],
        boundary: "只返回候选仓库，用户确认后才写入课题。",
    },
    ConnectorSpec {
        id: "github1s",
        name: "GitHub1s 只读浏览",
        kind: "code",
        mode: "external_open",
        requires_confirmation: false,
        requires_account: false,
        lines: &["an", "ft"],
        boundary: "外部打开链接；不 clone、不执行、不内置完整 IDE。",
    },
    ConnectorSpec {
        id: "binder",
        name: "Binder 复现入口",
        kind: "remote",
        mode: "external_open",
        requires_confirmation: false,
        requires_account: false,
        lines: &["an", "ft"],
        boundary: "只生成链接并记事件；不保证复现成功。",
    },
    ConnectorSpec {
        id: "latexdiff",
        name: "LaTeXdiff 稿件对比",
        kind: "review",
        mode: "user_confirmed",
        requires_confirmation: true,
        requires_account: false,
        lines: &["gv", "ed"],
        boundary: "外部调用需确认；结果只作审阅辅助，不自动合并。",
    },
    ConnectorSpec {
        id: "pdf-check",
        name: "PDF 合规预检",
        kind: "compliance",
        mode: "local",
        requires_confirmation: false,
        requires_account: false,
        lines: &["gv", "ed"],
        boundary: "只做本地字体/页面/超链接检查，不替代官方检查。",
    },
    ConnectorSpec {
        id: "ieee-pdf-express",
        name: "IEEE PDF eXpress",
        kind: "compliance",
        mode: "external_manual",
        requires_confirmation: true,
        requires_account: true,
        lines: &["gv", "ed"],
        boundary: "只生成待外部检查清单；不保存 IEEE 凭据。",
    },
    ConnectorSpec {
        id: "imagetwin",
        name: "ImageTwin 图像完整性",
        kind: "compliance",
        mode: "user_confirmed_upload",
        requires_confirmation: true,
        requires_account: true,
        lines: &["ed", "an"],
        boundary: "用户逐次确认后才上传；报告只读保存，不内置图库。",
    },
    ConnectorSpec {
        id: "color-blind",
        name: "色觉模拟预览",
        kind: "figure",
        mode: "local",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ed"],
        boundary: "近似模拟，不宣称医学级诊断。",
    },
    ConnectorSpec {
        id: "oalib",
        name: "OALib 全文发现",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "免费检索≠免费全文；不抓取需登录或付费全文。",
    },
    ConnectorSpec {
        id: "highwire",
        name: "HighWire 全文发现",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "只做元数据/摘要与免费链接发现，遵守来源条款。",
    },
    ConnectorSpec {
        id: "intute",
        name: "Intute 全文发现",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "只做索引发现；不保证全文可得。",
    },
    ConnectorSpec {
        id: "findarticles",
        name: "FindaRticles 全文发现",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "只做索引发现；不保证全文可得。",
    },
    ConnectorSpec {
        id: "intechopen",
        name: "IntechOpen 全文发现",
        kind: "fulltext",
        mode: "read_only",
        requires_confirmation: false,
        requires_account: false,
        lines: &["ft"],
        boundary: "开放获取图书/章节按许可处理，不绕过条款。",
    },
];

/// `connector.registry` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryResult {
    pub schema: &'static str,
    pub connectors: Vec<ConnectorSpec>,
}

/// Static registry, in display order.
pub fn registry() -> RegistryResult {
    RegistryResult {
        schema: REGISTRY_SCHEMA,
        connectors: CONNECTORS.to_vec(),
    }
}

fn find_connector(id: &str) -> Option<&'static ConnectorSpec> {
    CONNECTORS.iter().find(|spec| spec.id == id)
}

/// An audit row returned by `connector.record` and `connector.events`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorEvent {
    pub event_id: String,
    pub project_id: String,
    pub connector_id: String,
    pub action: String,
    pub target: String,
    pub params_summary: String,
    pub status: String,
    pub user_confirmed: bool,
    pub result_path: Option<String>,
    pub error_code: Option<String>,
    pub created_at: String,
}

/// `connector.record` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordConnectorParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub connector_id: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub params_summary: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub user_confirmed: bool,
    #[serde(default)]
    pub result_path: Option<String>,
    #[serde(default)]
    pub error_code: Option<String>,
}

/// `connector.record` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordConnectorResult {
    pub event: ConnectorEvent,
}

/// `connector.events` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorEventsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `connector.events` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorEventsResult {
    pub events: Vec<ConnectorEvent>,
}

const CREATE_CONNECTOR_EVENTS: &str = "\
CREATE TABLE IF NOT EXISTS connector_events (\n\
    event_id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    connector_id TEXT NOT NULL,\n\
    action TEXT NOT NULL,\n\
    target TEXT NOT NULL DEFAULT '',\n\
    params_summary TEXT NOT NULL DEFAULT '',\n\
    status TEXT NOT NULL,\n\
    user_confirmed INTEGER NOT NULL DEFAULT 0,\n\
    result_path TEXT,\n\
    error_code TEXT,\n\
    created_at TEXT NOT NULL\n\
);";

/// Create the audit table and its index. Idempotent.
pub fn ensure_connector_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_CONNECTOR_EVENTS)
        .map_err(|err| CoreError::storage(format!("cannot create connector_events: {err}")))?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_connector_events_project \
         ON connector_events(project_id, created_at DESC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index connector_events: {err}")))?;
    Ok(())
}

fn trimmed(value: &str) -> String {
    value.trim().to_string()
}

fn limited(value: &str, max: usize, field: &str) -> Result<String, CoreError> {
    let value = trimmed(value);
    if value.chars().count() > max {
        return Err(CoreError::invalid_params(format!(
            "params.{field} must be at most {max} characters"
        )));
    }
    Ok(value)
}

fn require_project(project_id: &str) -> Result<String, CoreError> {
    let project_id = trimmed(project_id);
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("params.projectId is required"));
    }
    Ok(project_id)
}

/// Append one connector audit event.
pub fn record(
    conn: &Connection,
    input: RecordConnectorParams,
) -> Result<ConnectorEvent, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let connector_id = trimmed(&input.connector_id);
    let Some(spec) = find_connector(&connector_id) else {
        return Err(CoreError::invalid_params(format!(
            "params.connectorId is not a known connector: {connector_id}"
        )));
    };
    let action = limited(&input.action, MAX_ACTION_CHARS, "action")?;
    if action.is_empty() {
        return Err(CoreError::invalid_params("params.action is required"));
    }
    let target = limited(&input.target, MAX_TARGET_CHARS, "target")?;
    let params_summary = limited(&input.params_summary, MAX_SUMMARY_CHARS, "paramsSummary")?;
    let status = trimmed(&input.status);
    if !matches!(status.as_str(), "ok" | "failed" | "skipped") {
        return Err(CoreError::invalid_params(
            "params.status must be one of: ok, failed, skipped",
        ));
    }
    if spec.requires_confirmation && !input.user_confirmed && status != "skipped" {
        return Err(CoreError::invalid_params(format!(
            "params.userConfirmed must be true for connector '{}'",
            spec.id
        )));
    }
    let result_path = match input.result_path.as_deref() {
        Some(value) => Some(limited(value, MAX_RESULT_PATH_CHARS, "resultPath")?),
        None => None,
    }
    .filter(|value| !value.is_empty());
    let error_code = input
        .error_code
        .map(|value| limited(&value, MAX_ACTION_CHARS, "errorCode"))
        .transpose()?
        .filter(|value| !value.is_empty());

    ensure_connector_schema(conn)?;
    let event = ConnectorEvent {
        event_id: uuid::Uuid::new_v4().to_string(),
        project_id,
        connector_id,
        action,
        target,
        params_summary,
        status,
        user_confirmed: input.user_confirmed,
        result_path,
        error_code,
        created_at: now_iso8601(),
    };
    conn.execute(
        "INSERT INTO connector_events (event_id, project_id, connector_id, action, target, \
         params_summary, status, user_confirmed, result_path, error_code, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            event.event_id,
            event.project_id,
            event.connector_id,
            event.action,
            event.target,
            event.params_summary,
            event.status,
            event.user_confirmed as i64,
            event.result_path,
            event.error_code,
            event.created_at,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record connector event: {err}")))?;
    Ok(event)
}

fn event_from_row(row: &Row<'_>) -> rusqlite::Result<ConnectorEvent> {
    Ok(ConnectorEvent {
        event_id: row.get(0)?,
        project_id: row.get(1)?,
        connector_id: row.get(2)?,
        action: row.get(3)?,
        target: row.get(4)?,
        params_summary: row.get(5)?,
        status: row.get(6)?,
        user_confirmed: row.get::<_, i64>(7)? != 0,
        result_path: row.get(8)?,
        error_code: row.get(9)?,
        created_at: row.get(10)?,
    })
}

fn effective_limit(limit: Option<i64>) -> Result<i64, CoreError> {
    match limit {
        None => Ok(DEFAULT_EVENT_LIMIT),
        Some(value) if (1..=MAX_EVENT_LIMIT).contains(&value) => Ok(value),
        Some(_) => Err(CoreError::invalid_params(format!(
            "params.limit must be between 1 and {MAX_EVENT_LIMIT}"
        ))),
    }
}

/// Newest-first audit events for one project. A project with no table gets an empty list
/// (never a schema side effect on a pure read).
pub fn events(
    conn: &Connection,
    input: ConnectorEventsParams,
) -> Result<ConnectorEventsResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let limit = effective_limit(input.limit)?;
    if !table_exists(conn, "connector_events")? {
        return Ok(ConnectorEventsResult { events: Vec::new() });
    }
    let mut statement = conn
        .prepare(
            "SELECT event_id, project_id, connector_id, action, target, params_summary, status, \
             user_confirmed, result_path, error_code, created_at \
             FROM connector_events WHERE project_id = ?1 ORDER BY created_at DESC, rowid DESC \
             LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare connector events: {err}")))?;
    let rows = statement
        .query_map(params![project_id, limit], event_from_row)
        .map_err(|err| CoreError::storage(format!("cannot read connector events: {err}")))?;
    let mut events = Vec::new();
    for row in rows {
        events.push(row.map_err(|err| {
            CoreError::storage(format!("cannot read connector event row: {err}"))
        })?);
    }
    Ok(ConnectorEventsResult { events })
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool, CoreError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot inspect schema: {err}")))?;
    Ok(count > 0)
}

// ---------------------------------------------------------------------------
// Run traces
// ---------------------------------------------------------------------------

/// Run kinds accepted by `run.start`.
pub const RUN_KINDS: [&str; 8] = [
    "fulltext",
    "analysis",
    "editor",
    "vcs",
    "longform",
    "bilingual",
    "connector",
    "generic",
];

/// Terminal statuses accepted by `run.finish`.
pub const TERMINAL_STATUSES: [&str; 3] = ["succeeded", "failed", "cancelled"];

/// Frame kinds accepted by `run.frame`.
pub const FRAME_KINDS: [&str; 6] = ["input", "tool", "retrieval", "output", "failure", "note"];

/// A workflow run row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub run_id: String,
    pub project_id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub summary: String,
    pub error: String,
    pub frame_count: i64,
}

/// One ordered trace frame.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunFrame {
    pub frame_id: String,
    pub run_id: String,
    pub project_id: String,
    pub seq: i64,
    pub kind: String,
    pub title: String,
    pub payload: String,
    pub created_at: String,
}

/// `run.start` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRunParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
}

/// `run.start` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRunResult {
    pub run: RunRecord,
}

/// `run.frame` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendFrameParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub seq: Option<i64>,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub payload: String,
}

/// `run.frame` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendFrameResult {
    pub frame: RunFrame,
}

/// `run.finish` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishRunParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub error: String,
}

/// `run.finish` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishRunResult {
    pub run: RunRecord,
}

/// `run.list` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListRunsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `run.list` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListRunsResult {
    pub runs: Vec<RunRecord>,
}

/// `run.frames` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FramesParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub run_id: String,
}

/// `run.frames` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FramesResult {
    pub frames: Vec<RunFrame>,
}

/// One entry of `trace.timeline`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEntry {
    /// `run` or `connector`.
    pub entry_type: &'static str,
    pub at: String,
    pub ref_id: String,
    pub title: String,
    pub status: String,
}

/// `trace.timeline` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `trace.timeline` result, newest first.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineResult {
    pub entries: Vec<TimelineEntry>,
}

const CREATE_WORKFLOW_RUNS: &str = "\
CREATE TABLE IF NOT EXISTS workflow_runs (\n\
    run_id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    kind TEXT NOT NULL,\n\
    title TEXT NOT NULL,\n\
    status TEXT NOT NULL,\n\
    started_at TEXT NOT NULL,\n\
    finished_at TEXT,\n\
    summary TEXT NOT NULL DEFAULT '',\n\
    error TEXT NOT NULL DEFAULT '',\n\
    frame_count INTEGER NOT NULL DEFAULT 0\n\
);";

const CREATE_RUN_FRAMES: &str = "\
CREATE TABLE IF NOT EXISTS run_frames (\n\
    frame_id TEXT PRIMARY KEY,\n\
    run_id TEXT NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    seq INTEGER NOT NULL,\n\
    kind TEXT NOT NULL,\n\
    title TEXT NOT NULL,\n\
    payload TEXT NOT NULL DEFAULT '',\n\
    created_at TEXT NOT NULL,\n\
    UNIQUE(run_id, seq)\n\
);";

/// Create the two trace tables and their indexes. Idempotent.
pub fn ensure_run_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_WORKFLOW_RUNS)
        .map_err(|err| CoreError::storage(format!("cannot create workflow_runs: {err}")))?;
    conn.execute_batch(CREATE_RUN_FRAMES)
        .map_err(|err| CoreError::storage(format!("cannot create run_frames: {err}")))?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_workflow_runs_project \
         ON workflow_runs(project_id, started_at DESC);\n\
         CREATE INDEX IF NOT EXISTS idx_sciark_run_frames_run \
         ON run_frames(run_id, seq);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index run tables: {err}")))?;
    Ok(())
}

fn run_from_row(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    Ok(RunRecord {
        run_id: row.get(0)?,
        project_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        status: row.get(4)?,
        started_at: row.get(5)?,
        finished_at: row.get(6)?,
        summary: row.get(7)?,
        error: row.get(8)?,
        frame_count: row.get(9)?,
    })
}

fn frame_from_row(row: &Row<'_>) -> rusqlite::Result<RunFrame> {
    Ok(RunFrame {
        frame_id: row.get(0)?,
        run_id: row.get(1)?,
        project_id: row.get(2)?,
        seq: row.get(3)?,
        kind: row.get(4)?,
        title: row.get(5)?,
        payload: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn load_run(conn: &Connection, project_id: &str, run_id: &str) -> Result<RunRecord, CoreError> {
    if !table_exists(conn, "workflow_runs")? {
        return Err(CoreError::not_found(format!("run not found: {run_id}")));
    }
    conn.query_row(
        "SELECT run_id, project_id, kind, title, status, started_at, finished_at, summary, \
         error, frame_count FROM workflow_runs WHERE run_id = ?1 AND project_id = ?2",
        params![run_id, project_id],
        run_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read workflow run: {err}")))?
    .ok_or_else(|| CoreError::not_found(format!("run not found: {run_id}")))
}

/// Begin a run in `running` state.
pub fn start(conn: &Connection, input: StartRunParams) -> Result<RunRecord, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let kind = trimmed(&input.kind);
    if !RUN_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.kind must be one of: {}",
            RUN_KINDS.join(", ")
        )));
    }
    let title = limited(&input.title, MAX_RUN_TITLE_CHARS, "title")?;
    if title.is_empty() {
        return Err(CoreError::invalid_params("params.title is required"));
    }
    ensure_run_schema(conn)?;
    let run = RunRecord {
        run_id: uuid::Uuid::new_v4().to_string(),
        project_id,
        kind,
        title,
        status: "running".to_string(),
        started_at: now_iso8601(),
        finished_at: None,
        summary: String::new(),
        error: String::new(),
        frame_count: 0,
    };
    conn.execute(
        "INSERT INTO workflow_runs (run_id, project_id, kind, title, status, started_at, \
         finished_at, summary, error, frame_count) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, '', '', 0)",
        params![
            run.run_id,
            run.project_id,
            run.kind,
            run.title,
            run.status,
            run.started_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot start workflow run: {err}")))?;
    Ok(run)
}

/// Append a frame to a running run. `seq` is optional; when omitted the next integer is
/// used. An explicit duplicate `seq` is `invalid_params`.
pub fn frame(conn: &Connection, input: AppendFrameParams) -> Result<RunFrame, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let run_id = trimmed(&input.run_id);
    if run_id.is_empty() {
        return Err(CoreError::invalid_params("params.runId is required"));
    }
    let kind = trimmed(&input.kind);
    if !FRAME_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.kind must be one of: {}",
            FRAME_KINDS.join(", ")
        )));
    }
    let title = limited(&input.title, MAX_RUN_TITLE_CHARS, "title")?;
    if title.is_empty() {
        return Err(CoreError::invalid_params("params.title is required"));
    }
    let payload = limited(&input.payload, MAX_FRAME_PAYLOAD_CHARS, "payload")?;
    let run = load_run(conn, &project_id, &run_id)?;
    if run.status != "running" {
        return Err(CoreError::invalid_params(format!(
            "run is not running: {run_id}"
        )));
    }
    let seq = match input.seq {
        Some(value) if value > 0 => value,
        Some(_) => {
            return Err(CoreError::invalid_params(
                "params.seq must be a positive integer",
            ));
        }
        None => {
            let next: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(seq), 0) + 1 FROM run_frames WHERE run_id = ?1",
                    params![run_id],
                    |row| row.get(0),
                )
                .map_err(|err| CoreError::storage(format!("cannot choose frame seq: {err}")))?;
            next
        }
    };
    let frame = RunFrame {
        frame_id: uuid::Uuid::new_v4().to_string(),
        run_id,
        project_id,
        seq,
        kind,
        title,
        payload,
        created_at: now_iso8601(),
    };
    let inserted = conn
        .execute(
            "INSERT OR IGNORE INTO run_frames (frame_id, run_id, project_id, seq, kind, title, \
         payload, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                frame.frame_id,
                frame.run_id,
                frame.project_id,
                frame.seq,
                frame.kind,
                frame.title,
                frame.payload,
                frame.created_at,
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot append run frame: {err}")))?;
    if inserted == 0 {
        return Err(CoreError::invalid_params(format!(
            "frame seq {} already exists for run {}",
            frame.seq, frame.run_id
        )));
    }
    conn.execute(
        "UPDATE workflow_runs SET frame_count = frame_count + 1 WHERE run_id = ?1",
        params![frame.run_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot update run frame count: {err}")))?;
    Ok(frame)
}

/// Finish a running run. Finishing an already terminal run with the same status is
/// idempotent; a different status is `invalid_params`.
pub fn finish(conn: &Connection, input: FinishRunParams) -> Result<RunRecord, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let run_id = trimmed(&input.run_id);
    if run_id.is_empty() {
        return Err(CoreError::invalid_params("params.runId is required"));
    }
    let status = trimmed(&input.status);
    if !TERMINAL_STATUSES.contains(&status.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.status must be one of: {}",
            TERMINAL_STATUSES.join(", ")
        )));
    }
    let summary = limited(&input.summary, MAX_RUN_SUMMARY_CHARS, "summary")?;
    let error = limited(&input.error, MAX_RUN_SUMMARY_CHARS, "error")?;
    let run = load_run(conn, &project_id, &run_id)?;
    if run.status != "running" {
        if run.status == status {
            return Ok(run);
        }
        return Err(CoreError::invalid_params(format!(
            "run already finished as {}: {run_id}",
            run.status
        )));
    }
    conn.execute(
        "UPDATE workflow_runs SET status = ?1, finished_at = ?2, summary = ?3, error = ?4 \
         WHERE run_id = ?5 AND project_id = ?6",
        params![status, now_iso8601(), summary, error, run_id, project_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot finish workflow run: {err}")))?;
    load_run(conn, &project_id, &run_id)
}

/// Newest-first runs for one project.
pub fn list(conn: &Connection, input: ListRunsParams) -> Result<ListRunsResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let limit = effective_limit(input.limit)?;
    if !table_exists(conn, "workflow_runs")? {
        return Ok(ListRunsResult { runs: Vec::new() });
    }
    let mut statement = conn
        .prepare(
            "SELECT run_id, project_id, kind, title, status, started_at, finished_at, summary, \
             error, frame_count FROM workflow_runs WHERE project_id = ?1 \
             ORDER BY started_at DESC, rowid DESC LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare run list: {err}")))?;
    let rows = statement
        .query_map(params![project_id, limit], run_from_row)
        .map_err(|err| CoreError::storage(format!("cannot read runs: {err}")))?;
    let mut runs = Vec::new();
    for row in rows {
        runs.push(row.map_err(|err| CoreError::storage(format!("cannot read run row: {err}")))?);
    }
    Ok(ListRunsResult { runs })
}

/// Frames of one run, ordered by `seq`.
pub fn frames(conn: &Connection, input: FramesParams) -> Result<FramesResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let run_id = trimmed(&input.run_id);
    if run_id.is_empty() {
        return Err(CoreError::invalid_params("params.runId is required"));
    }
    let _run = load_run(conn, &project_id, &run_id)?;
    let mut statement = conn
        .prepare(
            "SELECT frame_id, run_id, project_id, seq, kind, title, payload, created_at \
             FROM run_frames WHERE run_id = ?1 ORDER BY seq ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot prepare frame list: {err}")))?;
    let rows = statement
        .query_map(params![run_id], frame_from_row)
        .map_err(|err| CoreError::storage(format!("cannot read frames: {err}")))?;
    let mut frames = Vec::new();
    for row in rows {
        frames
            .push(row.map_err(|err| CoreError::storage(format!("cannot read frame row: {err}")))?);
    }
    Ok(FramesResult { frames })
}

/// Newest-first audit timeline: runs plus connector events.
pub fn timeline(conn: &Connection, input: TimelineParams) -> Result<TimelineResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let limit = effective_limit(input.limit)?;
    let mut entries = Vec::new();
    if table_exists(conn, "workflow_runs")? {
        let mut statement = conn
            .prepare(
                "SELECT started_at, run_id, title, status FROM workflow_runs \
                 WHERE project_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT ?2",
            )
            .map_err(|err| CoreError::storage(format!("cannot prepare run timeline: {err}")))?;
        let rows = statement
            .query_map(params![project_id, limit], |row| {
                Ok(TimelineEntry {
                    entry_type: "run",
                    at: row.get(0)?,
                    ref_id: row.get(1)?,
                    title: row.get(2)?,
                    status: row.get(3)?,
                })
            })
            .map_err(|err| CoreError::storage(format!("cannot read run timeline: {err}")))?;
        for row in rows {
            entries.push(
                row.map_err(|err| CoreError::storage(format!("cannot read timeline run: {err}")))?,
            );
        }
    }
    if table_exists(conn, "connector_events")? {
        let mut statement = conn
            .prepare(
                "SELECT created_at, event_id, connector_id, action, status FROM connector_events \
                 WHERE project_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT ?2",
            )
            .map_err(|err| {
                CoreError::storage(format!("cannot prepare connector timeline: {err}"))
            })?;
        let rows = statement
            .query_map(params![project_id, limit], |row| {
                let connector_id: String = row.get(2)?;
                let action: String = row.get(3)?;
                Ok(TimelineEntry {
                    entry_type: "connector",
                    at: row.get(0)?,
                    ref_id: row.get(1)?,
                    title: format!("{connector_id} · {action}"),
                    status: row.get(4)?,
                })
            })
            .map_err(|err| CoreError::storage(format!("cannot read connector timeline: {err}")))?;
        for row in rows {
            entries.push(
                row.map_err(|err| {
                    CoreError::storage(format!("cannot read timeline event: {err}"))
                })?,
            );
        }
    }
    entries.sort_by(|left, right| {
        right
            .at
            .cmp(&left.at)
            .then_with(|| right.ref_id.cmp(&left.ref_id))
    });
    entries.truncate(limit as usize);
    Ok(TimelineResult { entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_non_empty_and_ids_are_unique() {
        let result = registry();
        assert_eq!(result.schema, "sciark-connectors@1");
        assert!(result.connectors.len() >= 10);
        let mut ids: Vec<&str> = result.connectors.iter().map(|spec| spec.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), result.connectors.len());
    }

    #[test]
    fn confirmation_is_enforced() {
        let conn = Connection::open_in_memory().unwrap();
        let error = record(
            &conn,
            RecordConnectorParams {
                project_id: "p1".into(),
                connector_id: "imagetwin".into(),
                action: "upload".into(),
                status: "ok".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code().as_str(), "invalid_params");
    }
}

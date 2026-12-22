//! FT-1 full-text acquisition ledger.
//!
//! The core never performs network I/O for full text: clients resolve a candidate URL,
//! fetch it, validate the bytes and extract the text, then report the outcome here. This
//! keeps credentials, TLS and rate limits in the client, while the ledger stays the single
//! auditable answer to "what do we have, where did it come from and what failed".
//!
//! - [`capabilities`] maps every known literature source to what the app may legally do
//!   (direct PDF, open-access lookup, manual download or metadata only).
//! - [`begin`]/[`finish`] implement `queued -> fetching -> parsed | needs_manual | failed |
//!   cancelled`, with the attempt counter and one `fulltext_attempts` row per try.
//! - [`get`]/[`list`]/[`read`] expose the record; the extracted text is only returned by
//!   `read`, so list responses stay small.
//!
//! Boundaries: no paywall bypass, no credentials, no silent "parsed" without text.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Deserialize;

use crate::error::CoreError;
use crate::literature::SOURCES;
use crate::store::now_iso8601;

/// Schema name reported by `fulltext.capabilities`.
pub const CAPABILITIES_SCHEMA: &str = "sciark-fulltext@1";

/// Minimum extracted characters for a record to count as `parsed`.
pub const MIN_TEXT_CHARS: usize = 200;
/// Maximum stored text (characters). Larger inputs must be split or rejected by the client.
pub const MAX_TEXT_CHARS: usize = 2_000_000;
/// Maximum URL length.
pub const MAX_URL_CHARS: usize = 500;
/// Maximum source id length.
pub const MAX_SOURCE_CHARS: usize = 80;
/// Maximum error code length.
pub const MAX_ERROR_CODE_CHARS: usize = 60;
/// Maximum error message length.
pub const MAX_ERROR_MESSAGE_CHARS: usize = 400;
/// Default and maximum list pages.
pub const DEFAULT_LIST_LIMIT: i64 = 50;
/// Maximum list page size.
pub const MAX_LIST_LIMIT: i64 = 100;

/// Accepted record states.
pub const STATES: [&str; 6] = [
    "queued",
    "fetching",
    "parsed",
    "needs_manual",
    "failed",
    "cancelled",
];

/// Accepted acquisition routes.
pub const ACQUISITIONS: [&str; 4] = ["direct_pdf", "oa_lookup", "landing", "manual"];

const CREATE_RECORDS: &str = "\
CREATE TABLE IF NOT EXISTS fulltext_records (\n\
    project_id TEXT NOT NULL,\n\
    paper_id TEXT NOT NULL,\n\
    state TEXT NOT NULL,\n\
    acquisition TEXT NOT NULL DEFAULT '',\n\
    source TEXT NOT NULL DEFAULT '',\n\
    url TEXT NOT NULL DEFAULT '',\n\
    sha256 TEXT NOT NULL DEFAULT '',\n\
    bytes INTEGER NOT NULL DEFAULT 0,\n\
    pages INTEGER NOT NULL DEFAULT 0,\n\
    chars INTEGER NOT NULL DEFAULT 0,\n\
    text TEXT NOT NULL DEFAULT '',\n\
    error_code TEXT NOT NULL DEFAULT '',\n\
    error_message TEXT NOT NULL DEFAULT '',\n\
    attempts INTEGER NOT NULL DEFAULT 0,\n\
    fetched_at TEXT,\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    PRIMARY KEY (project_id, paper_id)\n\
);";

const CREATE_ATTEMPTS: &str = "\
CREATE TABLE IF NOT EXISTS fulltext_attempts (\n\
    id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    paper_id TEXT NOT NULL,\n\
    attempt INTEGER NOT NULL,\n\
    outcome TEXT NOT NULL,\n\
    http_status INTEGER,\n\
    url TEXT NOT NULL DEFAULT '',\n\
    error_code TEXT NOT NULL DEFAULT '',\n\
    note TEXT NOT NULL DEFAULT '',\n\
    created_at TEXT NOT NULL\n\
);";

/// What a source may legally provide.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCapability {
    /// Stable source id from the literature registry.
    pub id: &'static str,
    /// Human readable name.
    pub name: &'static str,
    /// True for campus subscription sources.
    pub campus: bool,
    /// `full`, `hybrid` or `metadata`.
    pub access: &'static str,
    /// One of [`ACQUISITIONS`]; `landing` means no automatic fetch.
    pub acquisition: &'static str,
    /// One-sentence boundary shown in the client.
    pub note: &'static str,
}

/// Result of `fulltext.capabilities`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitiesResult {
    /// Schema tag.
    pub schema: &'static str,
    /// Minimum characters for `parsed`.
    pub min_chars: usize,
    /// Maximum characters accepted by `fulltext.finish`.
    pub max_chars: usize,
    /// Sources in registry order.
    pub sources: Vec<SourceCapability>,
}

/// One paper's full-text ledger record, without the text.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTextRecord {
    /// Project id.
    pub project_id: String,
    /// Paper id.
    pub paper_id: String,
    /// One of [`STATES`].
    pub state: String,
    /// One of [`ACQUISITIONS`]; empty before the first try.
    pub acquisition: String,
    /// Literature source id, empty for a manual import.
    pub source: String,
    /// Candidate or final URL.
    pub url: String,
    /// SHA-256 of the archived PDF, lowercase hex.
    pub sha256: String,
    /// PDF byte size.
    pub bytes: i64,
    /// PDF page count.
    pub pages: i64,
    /// Extracted character count.
    pub chars: i64,
    /// Failure code (`blocked`, `not_pdf`, `empty_text`, ...).
    pub error_code: String,
    /// Human readable failure reason.
    pub error_message: String,
    /// How many fetch attempts were started.
    pub attempts: i64,
    /// When the text was stored, RFC 3339.
    pub fetched_at: Option<String>,
    /// Creation time.
    pub created_at: String,
    /// Last update time.
    pub updated_at: String,
}

/// One attempt row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTextAttempt {
    /// Attempt row id.
    pub id: String,
    /// Project id.
    pub project_id: String,
    /// Paper id.
    pub paper_id: String,
    /// 1-based attempt number.
    pub attempt: i64,
    /// `started`, `ok`, `failed`, `needs_manual` or `cancelled`.
    pub outcome: String,
    /// HTTP status when a response was received.
    pub http_status: Option<i64>,
    /// URL tried.
    pub url: String,
    /// Error code for non-ok outcomes.
    pub error_code: String,
    /// Short note; never stores article text.
    pub note: String,
    /// RFC 3339 timestamp.
    pub created_at: String,
}

/// `fulltext.get` / `fulltext.read` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordResult {
    /// Null when the paper has no record yet.
    pub record: Option<FullTextRecord>,
}

/// `fulltext.read` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextResult {
    /// Record without text.
    pub record: FullTextRecord,
    /// Extracted text.
    pub text: String,
}

/// `fulltext.list` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResult {
    /// Newest update first.
    pub records: Vec<FullTextRecord>,
}

/// `fulltext.attempts` result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptsResult {
    /// Newest first.
    pub attempts: Vec<FullTextAttempt>,
}

/// Params for `fulltext.get`, `fulltext.read` and `fulltext.begin`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperParams {
    /// Project id.
    #[serde(default)]
    pub project_id: String,
    /// Paper id.
    #[serde(default)]
    pub paper_id: String,
}

/// Params for `fulltext.list`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListParams {
    /// Project id.
    #[serde(default)]
    pub project_id: String,
    /// Optional state filter.
    #[serde(default)]
    pub state: String,
    /// Page size, 1..=100.
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Params for `fulltext.attempts`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptsParams {
    /// Project id.
    #[serde(default)]
    pub project_id: String,
    /// Paper id.
    #[serde(default)]
    pub paper_id: String,
    /// Page size, 1..=100.
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Params for `fulltext.begin`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeginParams {
    /// Project id.
    #[serde(default)]
    pub project_id: String,
    /// Paper id.
    #[serde(default)]
    pub paper_id: String,
    /// One of [`ACQUISITIONS`].
    #[serde(default)]
    pub acquisition: String,
    /// Literature source id.
    #[serde(default)]
    pub source: String,
    /// URL about to be fetched.
    #[serde(default)]
    pub url: String,
}

/// Params for `fulltext.finish`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishParams {
    /// Project id.
    #[serde(default)]
    pub project_id: String,
    /// Paper id.
    #[serde(default)]
    pub paper_id: String,
    /// Terminal state: `parsed`, `needs_manual`, `failed` or `cancelled`.
    #[serde(default)]
    pub state: String,
    /// Empty keeps the value from [`begin`].
    #[serde(default)]
    pub acquisition: String,
    /// Empty keeps the value from [`begin`].
    #[serde(default)]
    pub source: String,
    /// Empty keeps the value from [`begin`].
    #[serde(default)]
    pub url: String,
    /// Lowercase hex SHA-256 of the archived file.
    #[serde(default)]
    pub sha256: String,
    /// PDF byte size.
    #[serde(default)]
    pub bytes: i64,
    /// PDF page count.
    #[serde(default)]
    pub pages: i64,
    /// Extracted text.
    #[serde(default)]
    pub text: String,
    /// Failure code.
    #[serde(default)]
    pub error_code: String,
    /// Human readable failure reason.
    #[serde(default)]
    pub error_message: String,
    /// HTTP status of the failed response, when any.
    #[serde(default)]
    pub http_status: Option<i64>,
}

/// Source capabilities in registry order.
pub fn capabilities() -> CapabilitiesResult {
    let sources = SOURCES
        .iter()
        .map(|source| {
            let (access, acquisition, note) = route_for(source.id, source.campus);
            SourceCapability {
                id: source.id,
                name: source.name,
                campus: source.campus,
                access,
                acquisition,
                note,
            }
        })
        .collect();
    CapabilitiesResult {
        schema: CAPABILITIES_SCHEMA,
        min_chars: MIN_TEXT_CHARS,
        max_chars: MAX_TEXT_CHARS,
        sources,
    }
}

fn route_for(id: &str, campus: bool) -> (&'static str, &'static str, &'static str) {
    if campus {
        return (
            "metadata",
            "manual",
            "校园订阅需要用户登录后手动下载；不自动抓取、不保存账号或 cookie。",
        );
    }
    match id {
        "arxiv" => (
            "full",
            "direct_pdf",
            "仅 arXiv；先取 /pdf/ 直链，解析失败时如实报失败，不用摘要冒充全文。",
        ),
        "europepmc" => (
            "hybrid",
            "oa_lookup",
            "只取 Europe PMC 标记为 open/free 的全文链接；其余转人工下载。",
        ),
        "pubmed" => (
            "metadata",
            "oa_lookup",
            "PubMed 本身只给题录；PMC 子集可查开放全文，其余转人工下载。",
        ),
        "openalex" => (
            "hybrid",
            "oa_lookup",
            "只用 OpenAlex 的开放获取位置；链接失效时如实失败。",
        ),
        "doaj" => (
            "metadata",
            "oa_lookup",
            "DOAJ 只证明期刊开放；具体全文是否可抓取要按返回链接再判断。",
        ),
        "crossref" => ("metadata", "landing", "仅题录；不推测全文地址。"),
        "semanticscholar" => ("metadata", "landing", "只给落地页；不自动抓取 PDF。"),
        _ => (
            "metadata",
            "landing",
            "没有可自动抓取全文的开放接口；请人工下载后导入。",
        ),
    }
}

/// Create the ledger tables when missing.
pub fn ensure_fulltext_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_RECORDS)
        .map_err(|err| CoreError::storage(format!("cannot create fulltext_records: {err}")))?;
    conn.execute_batch(CREATE_ATTEMPTS)
        .map_err(|err| CoreError::storage(format!("cannot create fulltext_attempts: {err}")))?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_fulltext_attempts_paper \
       ON fulltext_attempts(project_id, paper_id, created_at DESC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index fulltext_attempts: {err}")))?;
    Ok(())
}

/// Read one record.
pub fn get(conn: &Connection, input: PaperParams) -> Result<RecordResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let paper_id = require_paper(&input.paper_id)?;
    ensure_fulltext_schema(conn)?;
    let record = load_record(conn, &project_id, &paper_id)?;
    Ok(RecordResult { record })
}

/// Read the extracted text.
pub fn read(conn: &Connection, input: PaperParams) -> Result<TextResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let paper_id = require_paper(&input.paper_id)?;
    ensure_fulltext_schema(conn)?;
    let record = load_record(conn, &project_id, &paper_id)?
        .ok_or_else(|| CoreError::not_found("this paper has no full-text record"))?;
    let text = conn
        .query_row(
            "SELECT text FROM fulltext_records WHERE project_id = ?1 AND paper_id = ?2",
            params![project_id, paper_id],
            |row| row.get::<_, String>(0),
        )
        .map_err(storage)?;
    Ok(TextResult { record, text })
}

/// List records for a project.
pub fn list(conn: &Connection, input: ListParams) -> Result<ListResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let limit = page_limit(input.limit)?;
    let state = input.state.trim().to_string();
    if !state.is_empty() && !STATES.contains(&state.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.state must be one of: {}",
            STATES.join(", ")
        )));
    }
    ensure_fulltext_schema(conn)?;
    let mut stmt = if state.is_empty() {
        conn.prepare(
            "SELECT project_id, paper_id, state, acquisition, source, url, sha256, bytes, pages, \
       chars, error_code, error_message, attempts, fetched_at, created_at, updated_at \
       FROM fulltext_records WHERE project_id = ?1 \
       ORDER BY updated_at DESC, paper_id ASC LIMIT ?2",
        )
        .map_err(storage)?
    } else {
        conn.prepare(
            "SELECT project_id, paper_id, state, acquisition, source, url, sha256, bytes, pages, \
       chars, error_code, error_message, attempts, fetched_at, created_at, updated_at \
       FROM fulltext_records WHERE project_id = ?1 AND state = ?2 \
       ORDER BY updated_at DESC, paper_id ASC LIMIT ?3",
        )
        .map_err(storage)?
    };
    let rows = if state.is_empty() {
        stmt.query_map(params![project_id, limit], map_record)
            .map_err(storage)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(storage)?
    } else {
        stmt.query_map(params![project_id, state, limit], map_record)
            .map_err(storage)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(storage)?
    };
    Ok(ListResult { records: rows })
}

/// Start (or retry) one fetch.
pub fn begin(conn: &Connection, input: BeginParams) -> Result<RecordResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let paper_id = require_paper(&input.paper_id)?;
    let acquisition = trimmed(&input.acquisition);
    if !ACQUISITIONS.contains(&acquisition.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.acquisition must be one of: {}",
            ACQUISITIONS.join(", ")
        )));
    }
    let source = limited(&input.source, MAX_SOURCE_CHARS, "source")?;
    let url = limited(&input.url, MAX_URL_CHARS, "url")?;
    require_paper_row(conn, &project_id, &paper_id)?;
    ensure_fulltext_schema(conn)?;

    let existing = load_record(conn, &project_id, &paper_id)?;
    let attempts = existing.as_ref().map(|record| record.attempts).unwrap_or(0) + 1;
    let now = now_iso8601();
    match existing {
        Some(_existing) => {
            conn.execute(
                "UPDATE fulltext_records SET state = 'fetching', acquisition = ?3, source = ?4, \
         url = ?5, error_code = '', error_message = '', attempts = ?6, updated_at = ?7 \
         WHERE project_id = ?1 AND paper_id = ?2",
                params![
                    project_id,
                    paper_id,
                    acquisition,
                    source,
                    url,
                    attempts,
                    now
                ],
            )
            .map_err(storage)?;
        }
        None => {
            conn.execute(
        "INSERT INTO fulltext_records (project_id, paper_id, state, acquisition, source, url, \
         sha256, bytes, pages, chars, text, error_code, error_message, attempts, fetched_at, \
         created_at, updated_at) \
         VALUES (?1, ?2, 'fetching', ?3, ?4, ?5, '', 0, 0, 0, '', '', '', ?6, NULL, ?7, ?7)",
        params![project_id, paper_id, acquisition, source, url, attempts, now],
      )
      .map_err(storage)?;
        }
    }
    insert_attempt(
        conn,
        &project_id,
        &paper_id,
        attempts,
        "started",
        None,
        &url,
        "",
        "",
    )?;
    let record = load_record(conn, &project_id, &paper_id)?
        .ok_or_else(|| CoreError::storage("full-text record disappeared after begin"))?;
    Ok(RecordResult {
        record: Some(record),
    })
}

/// Record the terminal outcome of the current fetch.
pub fn finish(conn: &Connection, input: FinishParams) -> Result<RecordResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let paper_id = require_paper(&input.paper_id)?;
    let state = trimmed(&input.state);
    if !matches!(
        state.as_str(),
        "parsed" | "needs_manual" | "failed" | "cancelled"
    ) {
        return Err(CoreError::invalid_params(
            "params.state must be one of: parsed, needs_manual, failed, cancelled",
        ));
    }
    ensure_fulltext_schema(conn)?;
    let current = load_record(conn, &project_id, &paper_id)?
        .ok_or_else(|| CoreError::invalid_params("call fulltext.begin before fulltext.finish"))?;
    if current.state != "fetching" {
        return Err(CoreError::invalid_params(
            "fulltext.finish requires a record in the fetching state",
        ));
    }

    let acquisition = if input.acquisition.trim().is_empty() {
        current.acquisition.clone()
    } else {
        let value = trimmed(&input.acquisition);
        if !ACQUISITIONS.contains(&value.as_str()) {
            return Err(CoreError::invalid_params(format!(
                "params.acquisition must be one of: {}",
                ACQUISITIONS.join(", ")
            )));
        }
        value
    };
    let source = if input.source.trim().is_empty() {
        current.source.clone()
    } else {
        limited(&input.source, MAX_SOURCE_CHARS, "source")?
    };
    let url = if input.url.trim().is_empty() {
        current.url.clone()
    } else {
        limited(&input.url, MAX_URL_CHARS, "url")?
    };
    let error_code = limited(&input.error_code, MAX_ERROR_CODE_CHARS, "errorCode")?;
    let error_message = limited(
        &input.error_message,
        MAX_ERROR_MESSAGE_CHARS,
        "errorMessage",
    )?;
    let sha256 = trimmed(&input.sha256).to_ascii_lowercase();
    let bytes = input.bytes;
    let pages = input.pages;
    let text = input.text;
    let chars = text.chars().count();
    let now = now_iso8601();

    if let Some(status) = input.http_status {
        if !(100..=599).contains(&status) {
            return Err(CoreError::invalid_params(
                "params.httpStatus must be between 100 and 599",
            ));
        }
    }

    match state.as_str() {
        "parsed" => {
            if chars < MIN_TEXT_CHARS {
                return Err(CoreError::invalid_params(format!(
          "a parsed record needs at least {MIN_TEXT_CHARS} characters of extracted text · got {chars}"
        )));
            }
            if chars > MAX_TEXT_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.text must be at most {MAX_TEXT_CHARS} characters"
                )));
            }
            if bytes <= 0 {
                return Err(CoreError::invalid_params(
                    "a parsed record needs params.bytes > 0",
                ));
            }
            if pages <= 0 {
                return Err(CoreError::invalid_params(
                    "a parsed record needs params.pages > 0",
                ));
            }
            if sha256.len() != 64 || !sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
                return Err(CoreError::invalid_params(
                    "a parsed record needs a 64 character hex params.sha256",
                ));
            }
        }
        "failed" | "needs_manual" if error_code.is_empty() => {
            return Err(CoreError::invalid_params(format!(
                "a {state} record needs params.errorCode"
            )));
        }
        _ => {}
    }

    let final_error_code = if error_code.is_empty() && state == "cancelled" {
        "cancelled".to_string()
    } else {
        error_code
    };
    let fetched_at = if state == "parsed" {
        Some(now.clone())
    } else {
        current.fetched_at.clone()
    };
    conn.execute(
        "UPDATE fulltext_records SET state = ?3, acquisition = ?4, source = ?5, url = ?6, \
       sha256 = ?7, bytes = ?8, pages = ?9, chars = ?10, text = ?11, error_code = ?12, \
       error_message = ?13, fetched_at = ?14, updated_at = ?15 \
       WHERE project_id = ?1 AND paper_id = ?2",
        params![
            project_id,
            paper_id,
            state,
            acquisition,
            source,
            url,
            sha256,
            bytes,
            pages,
            chars,
            text,
            final_error_code,
            error_message,
            fetched_at,
            now
        ],
    )
    .map_err(storage)?;
    let outcome = match state.as_str() {
        "parsed" => "ok",
        "needs_manual" => "needs_manual",
        "failed" => "failed",
        _ => "cancelled",
    };
    insert_attempt(
        conn,
        &project_id,
        &paper_id,
        current.attempts,
        outcome,
        input.http_status,
        &url,
        &final_error_code,
        &error_message,
    )?;
    let record = load_record(conn, &project_id, &paper_id)?
        .ok_or_else(|| CoreError::storage("full-text record disappeared after finish"))?;
    Ok(RecordResult {
        record: Some(record),
    })
}

/// Read the attempt rows.
pub fn attempts(conn: &Connection, input: AttemptsParams) -> Result<AttemptsResult, CoreError> {
    let project_id = require_project(&input.project_id)?;
    let paper_id = require_paper(&input.paper_id)?;
    let limit = page_limit(input.limit)?;
    ensure_fulltext_schema(conn)?;
    let mut stmt = conn
    .prepare(
      "SELECT id, project_id, paper_id, attempt, outcome, http_status, url, error_code, note, \
       created_at FROM fulltext_attempts WHERE project_id = ?1 AND paper_id = ?2 \
       ORDER BY created_at DESC, attempt DESC, rowid DESC LIMIT ?3",
    )
    .map_err(storage)?;
    let attempts = stmt
        .query_map(params![project_id, paper_id, limit], |row| {
            Ok(FullTextAttempt {
                id: row.get(0)?,
                project_id: row.get(1)?,
                paper_id: row.get(2)?,
                attempt: row.get(3)?,
                outcome: row.get(4)?,
                http_status: row.get(5)?,
                url: row.get(6)?,
                error_code: row.get(7)?,
                note: row.get(8)?,
                created_at: row.get(9)?,
            })
        })
        .map_err(storage)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage)?;
    Ok(AttemptsResult { attempts })
}

#[allow(clippy::too_many_arguments)]
fn insert_attempt(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
    attempt: i64,
    outcome: &str,
    http_status: Option<i64>,
    url: &str,
    error_code: &str,
    note: &str,
) -> Result<(), CoreError> {
    let note = truncate_chars(note, MAX_ERROR_MESSAGE_CHARS);
    conn.execute(
        "INSERT INTO fulltext_attempts (id, project_id, paper_id, attempt, outcome, http_status, \
       url, error_code, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            uuid::Uuid::new_v4().to_string(),
            project_id,
            paper_id,
            attempt,
            outcome,
            http_status,
            url,
            error_code,
            note,
            now_iso8601()
        ],
    )
    .map_err(storage)?;
    Ok(())
}

fn load_record(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
) -> Result<Option<FullTextRecord>, CoreError> {
    conn.query_row(
        "SELECT project_id, paper_id, state, acquisition, source, url, sha256, bytes, pages, \
       chars, error_code, error_message, attempts, fetched_at, created_at, updated_at \
       FROM fulltext_records WHERE project_id = ?1 AND paper_id = ?2",
        params![project_id, paper_id],
        map_record,
    )
    .optional()
    .map_err(storage)
}

fn map_record(row: &Row<'_>) -> rusqlite::Result<FullTextRecord> {
    Ok(FullTextRecord {
        project_id: row.get(0)?,
        paper_id: row.get(1)?,
        state: row.get(2)?,
        acquisition: row.get(3)?,
        source: row.get(4)?,
        url: row.get(5)?,
        sha256: row.get(6)?,
        bytes: row.get(7)?,
        pages: row.get(8)?,
        chars: row.get(9)?,
        error_code: row.get(10)?,
        error_message: row.get(11)?,
        attempts: row.get(12)?,
        fetched_at: row.get(13)?,
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn require_paper_row(conn: &Connection, project_id: &str, paper_id: &str) -> Result<(), CoreError> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM papers WHERE id = ?1 AND project_id = ?2",
            params![paper_id, project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage)?;
    if exists.is_none() {
        return Err(CoreError::not_found(format!(
            "paper {paper_id} is not in this project"
        )));
    }
    Ok(())
}

fn storage(err: rusqlite::Error) -> CoreError {
    CoreError::storage(format!("full-text ledger: {err}"))
}

fn require_project(project_id: &str) -> Result<String, CoreError> {
    let project_id = trimmed(project_id);
    if project_id.is_empty() {
        return Err(CoreError::invalid_params("params.projectId is required"));
    }
    Ok(project_id)
}

fn require_paper(paper_id: &str) -> Result<String, CoreError> {
    let paper_id = trimmed(paper_id);
    if paper_id.is_empty() {
        return Err(CoreError::invalid_params("params.paperId is required"));
    }
    Ok(paper_id)
}

fn page_limit(limit: Option<i64>) -> Result<i64, CoreError> {
    let limit = limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "params.limit must be between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    Ok(limit)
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

fn truncate_chars(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE projects (id TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '');\
       CREATE TABLE papers (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, \
       title TEXT NOT NULL DEFAULT '');\
       INSERT INTO projects (id, title) VALUES ('p1', 'Demo');\
       INSERT INTO papers (id, project_id, title) VALUES ('w1', 'p1', 'Paper');",
        )
        .unwrap();
        conn
    }

    fn start_fetch(conn: &Connection) -> RecordResult {
        begin(
            conn,
            BeginParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                acquisition: "direct_pdf".into(),
                source: "arxiv".into(),
                url: "https://arxiv.org/pdf/2401.00001".into(),
            },
        )
        .unwrap()
    }

    fn parsed(conn: &Connection) {
        start_fetch(conn);
        finish(
            conn,
            FinishParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                state: "parsed".into(),
                sha256: "a".repeat(64),
                bytes: 1000,
                pages: 3,
                text: "x".repeat(MIN_TEXT_CHARS),
                ..Default::default()
            },
        )
        .unwrap();
    }

    #[test]
    fn capabilities_cover_the_registry_and_keep_campus_manual() {
        let result = capabilities();
        assert_eq!(result.schema, CAPABILITIES_SCHEMA);
        assert_eq!(result.sources.len(), SOURCES.len());
        let arxiv = result.sources.iter().find(|s| s.id == "arxiv").unwrap();
        assert_eq!(arxiv.acquisition, "direct_pdf");
        let campus = result.sources.iter().find(|s| s.campus).unwrap();
        assert_eq!(campus.acquisition, "manual");
    }

    #[test]
    fn begin_starts_a_record_and_an_attempt() {
        let conn = db();
        let result = start_fetch(&conn);
        let record = result.record.unwrap();
        assert_eq!(record.state, "fetching");
        assert_eq!(record.attempts, 1);
        let attempts = attempts(
            &conn,
            AttemptsParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                limit: None,
            },
        )
        .unwrap();
        assert_eq!(attempts.attempts.len(), 1);
        assert_eq!(attempts.attempts[0].outcome, "started");
    }

    #[test]
    fn parsed_requires_real_text_and_a_hash() {
        let conn = db();
        start_fetch(&conn);
        let short = finish(
            &conn,
            FinishParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                state: "parsed".into(),
                sha256: "a".repeat(64),
                bytes: 1000,
                pages: 2,
                text: "short".into(),
                ..Default::default()
            },
        );
        assert!(short.is_err());
        let no_hash = finish(
            &conn,
            FinishParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                state: "parsed".into(),
                bytes: 1000,
                pages: 2,
                text: "x".repeat(MIN_TEXT_CHARS),
                ..Default::default()
            },
        );
        assert!(no_hash.is_err());
    }

    #[test]
    fn finished_records_can_be_read_back_with_text() {
        let conn = db();
        parsed(&conn);
        let read = read(
            &conn,
            PaperParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
            },
        )
        .unwrap();
        assert_eq!(read.record.state, "parsed");
        assert_eq!(read.text.chars().count(), MIN_TEXT_CHARS);
        let get = get(
            &conn,
            PaperParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
            },
        )
        .unwrap()
        .record
        .unwrap();
        assert_eq!(get.pages, 3);
    }

    #[test]
    fn failed_needs_a_code_and_records_the_attempt() {
        let conn = db();
        start_fetch(&conn);
        let err = finish(
            &conn,
            FinishParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                state: "failed".into(),
                http_status: Some(403),
                ..Default::default()
            },
        );
        assert!(err.is_err());
        finish(
            &conn,
            FinishParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                state: "failed".into(),
                error_code: "blocked".into(),
                error_message: "403 from the host".into(),
                http_status: Some(403),
                ..Default::default()
            },
        )
        .unwrap();
        let attempts = attempts(
            &conn,
            AttemptsParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
                limit: None,
            },
        )
        .unwrap();
        assert_eq!(attempts.attempts.len(), 2);
        assert_eq!(attempts.attempts[0].attempt, 1);
        assert_eq!(attempts.attempts[0].outcome, "failed");
        assert_eq!(attempts.attempts[0].http_status, Some(403));
        assert_eq!(attempts.attempts[1].attempt, 1);
        assert_eq!(attempts.attempts[1].outcome, "started");
    }

    #[test]
    fn retry_increments_the_attempt_count() {
        let conn = db();
        start_fetch(&conn);
        start_fetch(&conn);
        let record = get(
            &conn,
            PaperParams {
                project_id: "p1".into(),
                paper_id: "w1".into(),
            },
        )
        .unwrap()
        .record
        .unwrap();
        assert_eq!(record.attempts, 2);
    }

    #[test]
    fn missing_or_foreign_papers_are_not_found() {
        let conn = db();
        let err = begin(
            &conn,
            BeginParams {
                project_id: "p1".into(),
                paper_id: "nope".into(),
                acquisition: "manual".into(),
                ..Default::default()
            },
        );
        assert_eq!(err.unwrap_err().code(), crate::error::ErrorCode::NotFound);
        let err = begin(
            &conn,
            BeginParams {
                project_id: "other".into(),
                paper_id: "w1".into(),
                acquisition: "manual".into(),
                ..Default::default()
            },
        );
        assert_eq!(err.unwrap_err().code(), crate::error::ErrorCode::NotFound);
    }

    #[test]
    fn list_filters_by_state_and_rejects_bad_limits() {
        let conn = db();
        parsed(&conn);
        let listed = list(
            &conn,
            ListParams {
                project_id: "p1".into(),
                state: "parsed".into(),
                limit: Some(10),
            },
        )
        .unwrap();
        assert_eq!(listed.records.len(), 1);
        let bad = list(
            &conn,
            ListParams {
                project_id: "p1".into(),
                state: "nonsense".into(),
                limit: None,
            },
        );
        assert!(bad.is_err());
        let bad_limit = list(
            &conn,
            ListParams {
                project_id: "p1".into(),
                state: String::new(),
                limit: Some(0),
            },
        );
        assert!(bad_limit.is_err());
    }
}

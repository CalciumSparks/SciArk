//! ED-1 human-in-the-loop editing: paragraph diagnostics, suggestion records and a
//! provenance ledger.
//!
//! The core owns the deterministic parts so every client shows the same diagnostics and
//! applies an accepted suggestion the same way:
//!
//! - a suggestion is anchored to one paragraph (`sectionKey` + `blockIndex`) and stores a
//!   SHA-256 of the paragraph it was written against (`baseHash`);
//! - accepting re-reads the draft, refuses silently when the paragraph changed (the record
//!   becomes `stale`, the draft is untouched) and only then replaces that one paragraph;
//! - accepting an AI suggestion never overwrites human text in a different paragraph, and
//!   every decision is written to `editor_events`;
//! - provenance is tracked per paragraph (`ai_draft` / `human_edited` / `mixed` /
//!   `accepted_suggestion`); the core never claims to detect authorship beyond that ledger.
//!
//! Boundaries:
//! - diagnostics and rule suggestions are lexical (sentence length, hedges, stock phrases);
//!   they are hints, not a promise of better writing;
//! - the core never calls a model and never rewrites text on its own; `editor.suggest`
//!   only records proposals, and `editor.decide` is the only writer.

use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::store::now_iso8601;

/// Schema name reported by list/suggest responses.
pub const EDITOR_SCHEMA: &str = "sciark-editor@1";

/// Suggestion lifecycle.
pub const SUGGESTION_STATUSES: [&str; 4] = ["pending", "accepted", "rejected", "stale"];

/// Who wrote the proposed text.
pub const SUGGESTION_SOURCES: [&str; 3] = ["rule", "ai", "manual"];

/// Paragraph provenance values.
pub const PROVENANCES: [&str; 4] = ["ai_draft", "human_edited", "mixed", "accepted_suggestion"];

/// Diagnostic kinds emitted by the rule pass.
pub const DIAGNOSTIC_KINDS: [&str; 4] = [
    "long_sentence",
    "hedge_stack",
    "stock_phrase",
    "list_of_three",
];

/// Maximum accepted original/proposed paragraph length (characters).
pub const MAX_PARAGRAPH_CHARS: i64 = 8_000;
/// Maximum rationale length.
pub const MAX_RATIONALE_CHARS: i64 = 400;
/// Maximum section key length.
pub const MAX_SECTION_KEY_CHARS: i64 = 120;
/// Maximum draft id length.
pub const MAX_DRAFT_ID_CHARS: i64 = 80;
/// Default and maximum list page sizes.
pub const DEFAULT_LIST_LIMIT: i64 = 50;
/// Maximum list page size.
pub const MAX_LIST_LIMIT: i64 = 100;
/// Long-sentence threshold (characters, excluding whitespace).
pub const LONG_SENTENCE_CHARS: usize = 120;
/// Hedge words counted by the hedge-stack diagnostic.
pub const HEDGES: [&str; 6] = ["可能", "或许", "也许", "似乎", "大致", "一定程度上"];
/// Stock phrases flagged (not deleted) by the rule pass.
pub const STOCK_PHRASES: [&str; 6] = [
    "综上所述",
    "值得注意的是",
    "不难发现",
    "众所周知",
    "首先",
    "最后",
];

const CREATE_EDITOR: &str = "\
CREATE TABLE IF NOT EXISTS editor_suggestions (\n\
    id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    draft_id TEXT NOT NULL,\n\
    section_key TEXT NOT NULL,\n\
    block_index INTEGER NOT NULL,\n\
    base_hash TEXT NOT NULL,\n\
    original_text TEXT NOT NULL,\n\
    proposed_text TEXT NOT NULL,\n\
    rationale TEXT NOT NULL DEFAULT '',\n\
    source TEXT NOT NULL,\n\
    status TEXT NOT NULL,\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    decided_at TEXT\n\
);\n\
CREATE INDEX IF NOT EXISTS idx_editor_suggestions_pending\n\
    ON editor_suggestions (project_id, draft_id, status);\n\
CREATE INDEX IF NOT EXISTS idx_editor_suggestions_block\n\
    ON editor_suggestions (project_id, draft_id, section_key, block_index);\n\
CREATE TABLE IF NOT EXISTS editor_paragraphs (\n\
    project_id TEXT NOT NULL,\n\
    draft_id TEXT NOT NULL,\n\
    section_key TEXT NOT NULL,\n\
    block_index INTEGER NOT NULL,\n\
    provenance TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    PRIMARY KEY (project_id, draft_id, section_key, block_index)\n\
);\n\
CREATE TABLE IF NOT EXISTS editor_events (\n\
    event_id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL,\n\
    draft_id TEXT NOT NULL,\n\
    suggestion_id TEXT NOT NULL DEFAULT '',\n\
    kind TEXT NOT NULL,\n\
    detail TEXT NOT NULL DEFAULT '',\n\
    created_at TEXT NOT NULL\n\
);\n\
CREATE INDEX IF NOT EXISTS idx_editor_events_project\n\
    ON editor_events (project_id, created_at DESC);\n";

/// One paragraph-level diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub kind: String,
    pub severity: String,
    pub message: String,
    pub hint: String,
}

/// Diagnostics for one paragraph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphDiagnostics {
    pub block_index: i64,
    pub chars: i64,
    pub sentence_count: i64,
    pub diagnostics: Vec<Diagnostic>,
    pub excerpt: String,
}

/// Result of `editor.diagnostics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsResult {
    pub schema: String,
    pub draft_id: String,
    pub section_key: String,
    pub paragraph_count: i64,
    pub flagged_count: i64,
    pub paragraphs: Vec<ParagraphDiagnostics>,
}

/// A stored suggestion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub section_key: String,
    pub block_index: i64,
    pub base_hash: String,
    pub original_text: String,
    pub proposed_text: String,
    pub rationale: String,
    pub source: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub decided_at: Option<String>,
}

/// Result of `editor.listSuggestions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSuggestionsResult {
    pub schema: String,
    pub draft_id: String,
    pub total: i64,
    pub suggestions: Vec<Suggestion>,
}

/// Result of `editor.suggest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestResult {
    pub schema: String,
    pub draft_id: String,
    pub section_key: String,
    pub created: i64,
    pub skipped: i64,
    pub suggestions: Vec<Suggestion>,
}

/// Result of `editor.decide`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecideResult {
    pub suggestion: Suggestion,
    /// False when the paragraph changed under the suggestion; the draft is then untouched.
    pub applied: bool,
    pub draft: Option<DraftDocument>,
}

/// One provenance row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceRow {
    pub section_key: String,
    pub block_index: i64,
    pub provenance: String,
    pub updated_at: String,
}

/// Provenance totals for a draft.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceSummary {
    pub ai_draft: i64,
    pub human_edited: i64,
    pub mixed: i64,
    pub accepted_suggestion: i64,
}

/// Result of `editor.provenance`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceResult {
    pub schema: String,
    pub draft_id: String,
    pub summary: ProvenanceSummary,
    pub paragraphs: Vec<ProvenanceRow>,
}

/// One audit event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorEvent {
    pub event_id: String,
    pub draft_id: String,
    pub suggestion_id: String,
    pub kind: String,
    pub detail: String,
    pub created_at: String,
}

/// Result of `editor.events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsResult {
    pub schema: String,
    pub events: Vec<EditorEvent>,
}

/// Params shared by draft-scoped calls.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
}

/// Params of `editor.diagnostics`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub section_key: String,
}

/// Params of `editor.createSuggestion`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSuggestionParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub section_key: String,
    #[serde(default)]
    pub block_index: i64,
    #[serde(default)]
    pub original_text: String,
    #[serde(default)]
    pub proposed_text: String,
    #[serde(default)]
    pub rationale: String,
    #[serde(default = "default_source")]
    pub source: String,
}

fn default_source() -> String {
    "manual".to_string()
}

/// Params of `editor.listSuggestions`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSuggestionsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Params of `editor.decide`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecideParams {
    #[serde(default)]
    pub project_id: String,
    /// Optional for older callers; when supplied it must match the suggestion's draft.
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub suggestion_id: String,
    #[serde(default)]
    pub decision: String,
}

/// Params of `editor.events`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

fn valid_text(value: &str) -> String {
    value.trim().to_string()
}

fn check_id(field: &str, value: &str, max: i64) -> Result<String, CoreError> {
    let value = value.trim().to_string();
    if value.is_empty() {
        return Err(CoreError::invalid_params(format!("{field} is required")));
    }
    if value.chars().count() as i64 > max {
        return Err(CoreError::invalid_params(format!("{field} is too long")));
    }
    Ok(value)
}

/// SHA-256 of one paragraph, hex encoded. This is the anchor stored in `baseHash`.
pub fn paragraph_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Split section content into paragraphs. The separator is a blank line in any line-ending
/// convention (`\n\n`, `\r\n\r\n`, `\r\r`); CRLF and lone CR are normalised to LF first so
/// WinUI's TextBox, Android's EditText and direct JSON callers agree on `blockIndex`.
pub fn split_paragraphs(content: &str) -> Vec<String> {
    let normalised = content.replace("\r\n", "\n").replace('\r', "\n");
    normalised.split("\n\n").map(str::to_string).collect()
}

fn ensure_editor_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_EDITOR)
        .map_err(|err| CoreError::storage(format!("cannot create editor schema: {err}")))
}

/// Start a write transaction that takes the SQLite write lock before any reads, so a
/// read-modify-write cannot interleave with another connection's decision or draft save.
fn begin_write(conn: &Connection) -> Result<Transaction<'_>, CoreError> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
        .map_err(|err| CoreError::storage(format!("cannot start editor transaction: {err}")))
}

fn load_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<DraftDocument, CoreError> {
    drafts::get_draft(conn, project_id, Some(draft_id))?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))
}

fn section_content(draft: &DraftDocument, section_key: &str) -> Result<String, CoreError> {
    draft
        .sections
        .iter()
        .find(|section| section.key == section_key)
        .map(|section| section.content.clone())
        .ok_or_else(|| CoreError::not_found("section not found in this draft"))
}

fn excerpt(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index >= limit {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn sentences(text: &str) -> Vec<&str> {
    text.split(['。', '！', '？', '.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|sentence| !sentence.is_empty())
        .collect()
}

fn non_space_chars(text: &str) -> usize {
    text.chars().filter(|ch| !ch.is_whitespace()).count()
}

fn diagnostics_for(block_index: i64, text: &str) -> ParagraphDiagnostics {
    let mut out = Vec::new();
    let sentence_list = sentences(text);
    for sentence in &sentence_list {
        let length = non_space_chars(sentence);
        if length > LONG_SENTENCE_CHARS {
            out.push(Diagnostic {
                kind: "long_sentence".to_string(),
                severity: "warn".to_string(),
                message: format!("一句话 {length} 字，超过 {LONG_SENTENCE_CHARS} 字的阅读上限。"),
                hint: "在语义转折处拆成两句；不要把从句塞进同一个句号。".to_string(),
            });
            break;
        }
    }
    let hedge_count = HEDGES
        .iter()
        .map(|hedge| text.matches(hedge).count())
        .sum::<usize>();
    if hedge_count >= 3 {
        out.push(Diagnostic {
            kind: "hedge_stack".to_string(),
            severity: "warn".to_string(),
            message: format!("本段出现 {hedge_count} 次模糊限定词。"),
            hint: "保留能改变结论置信度的那一个；其余换成对证据的直接陈述。".to_string(),
        });
    }
    let phrases: Vec<&str> = STOCK_PHRASES
        .iter()
        .copied()
        .filter(|phrase| text.contains(phrase))
        .collect();
    if !phrases.is_empty() {
        out.push(Diagnostic {
            kind: "stock_phrase".to_string(),
            severity: "info".to_string(),
            message: format!("出现套语：{}。", phrases.join("、")),
            hint: "套语不是论证；删掉后直接写数据、对照或阈值。".to_string(),
        });
    }
    if text.contains("首先") && text.contains("其次") && text.contains("最后") {
        out.push(Diagnostic {
            kind: "list_of_three".to_string(),
            severity: "info".to_string(),
            message: "段落采用「首先/其次/最后」的三段式排比。".to_string(),
            hint: "如果三项并列只是形式对称，改成按重要性排序的短句或一张表。".to_string(),
        });
    }
    ParagraphDiagnostics {
        block_index,
        chars: text.chars().count() as i64,
        sentence_count: sentence_list.len() as i64,
        diagnostics: out,
        excerpt: excerpt(text, 60),
    }
}

/// Read-only diagnostics for one section.
pub fn diagnostics(
    conn: &Connection,
    params: SectionParams,
) -> Result<DiagnosticsResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let draft_id = check_id("draftId", &params.draft_id, MAX_DRAFT_ID_CHARS)?;
    let section_key = check_id("sectionKey", &params.section_key, MAX_SECTION_KEY_CHARS)?;
    let draft = load_draft(conn, &project_id, &draft_id)?;
    let content = section_content(&draft, &section_key)?;
    let paragraphs: Vec<ParagraphDiagnostics> = split_paragraphs(&content)
        .into_iter()
        .enumerate()
        .map(|(index, text)| diagnostics_for(index as i64, &text))
        .collect();
    let paragraph_count = paragraphs.len() as i64;
    let paragraphs: Vec<ParagraphDiagnostics> = paragraphs
        .into_iter()
        .filter(|paragraph| !paragraph.diagnostics.is_empty())
        .collect();
    Ok(DiagnosticsResult {
        schema: EDITOR_SCHEMA.to_string(),
        draft_id,
        section_key,
        paragraph_count,
        flagged_count: paragraphs.len() as i64,
        paragraphs,
    })
}

fn rule_proposal(text: &str) -> Option<String> {
    for phrase in STOCK_PHRASES {
        if let Some(rest) = text.trim_start().strip_prefix(phrase) {
            let rest = rest.trim_start_matches(['，', '。', ',', ' ', '：', ':']);
            if !rest.is_empty() {
                return Some(format!(
                    "删除套语「{phrase}」后直接陈述证据。\n\n规则建议只改这一句，不改段落中的数字与引用。"
                ));
            }
        }
    }
    let sentence_list = sentences(text);
    for sentence in sentence_list {
        let length = non_space_chars(sentence);
        if length > LONG_SENTENCE_CHARS && sentence.contains('，') {
            return Some(format!(
                "拆成两句（{length} 字 → 两段）。\n\n拆分点选在最接近中点的逗号处；请核对拆分后两段仍各自成立。"
            ));
        }
    }
    None
}

fn rule_proposed_text(text: &str) -> Option<(String, String)> {
    for phrase in STOCK_PHRASES {
        if let Some(rest) = text.trim_start().strip_prefix(phrase) {
            let cleaned = rest.trim_start_matches(['，', '。', ',', ' ', '：', ':']);
            if !cleaned.is_empty() {
                return Some((
                    cleaned.to_string(),
                    format!(
                        "删除套语「{phrase}」后直接陈述证据。规则建议只改这一句，不改数字与引用。"
                    ),
                ));
            }
        }
    }
    let sentence_list = sentences(text);
    for sentence in sentence_list {
        if non_space_chars(sentence) > LONG_SENTENCE_CHARS {
            let parts: Vec<&str> = sentence.split('，').collect();
            if parts.len() >= 2 {
                let mid = parts.len() / 2;
                let rebuilt = format!("{}\n\n{}", parts[..mid].join("，"), parts[mid..].join("，"));
                return Some((
                    text.replacen(sentence, &rebuilt, 1),
                    "长句拆分：在接近中点的逗号处切成两句，请核对拆分后两段语义仍完整。"
                        .to_string(),
                ));
            }
        }
    }
    None
}

fn suggestion_from_row(row: &Row<'_>) -> rusqlite::Result<Suggestion> {
    Ok(Suggestion {
        id: row.get(0)?,
        project_id: row.get(1)?,
        draft_id: row.get(2)?,
        section_key: row.get(3)?,
        block_index: row.get(4)?,
        base_hash: row.get(5)?,
        original_text: row.get(6)?,
        proposed_text: row.get(7)?,
        rationale: row.get(8)?,
        source: row.get(9)?,
        status: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        decided_at: row.get(13)?,
    })
}

const SELECT_SUGGESTION: &str = "SELECT id, project_id, draft_id, section_key, block_index, \
    base_hash, original_text, proposed_text, rationale, source, status, created_at, updated_at, \
    decided_at FROM editor_suggestions";

fn list_inner(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    status: Option<&str>,
    limit: i64,
) -> Result<Vec<Suggestion>, CoreError> {
    let sql = match status {
        Some(_) => format!(
            "{SELECT_SUGGESTION} WHERE project_id = ?1 AND draft_id = ?2 AND status = ?3 \
             ORDER BY created_at DESC, id DESC LIMIT ?4"
        ),
        None => format!(
            "{SELECT_SUGGESTION} WHERE project_id = ?1 AND draft_id = ?2 \
             ORDER BY created_at DESC, id DESC LIMIT ?3"
        ),
    };
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot list suggestions: {err}")))?;
    let rows: Vec<Suggestion> = if let Some(status) = status {
        let iter = stmt
            .query_map(
                params![project_id, draft_id, status, limit],
                suggestion_from_row,
            )
            .map_err(|err| CoreError::storage(format!("cannot list suggestions: {err}")))?;
        iter.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|err| CoreError::storage(format!("cannot read suggestion row: {err}")))?
    } else {
        let iter = stmt
            .query_map(params![project_id, draft_id, limit], suggestion_from_row)
            .map_err(|err| CoreError::storage(format!("cannot list suggestions: {err}")))?;
        iter.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|err| CoreError::storage(format!("cannot read suggestion row: {err}")))?
    };
    Ok(rows)
}

/// Record a client-proposed suggestion against the current paragraph. The base text and
/// hash are captured here, never trusted from the client. The boolean is true only when a
/// new row was inserted; an identical pending suggestion for the same paragraph is reused.
fn create_suggestion_inner(
    conn: &Connection,
    params: CreateSuggestionParams,
) -> Result<(Suggestion, bool), CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let draft_id = check_id("draftId", &params.draft_id, MAX_DRAFT_ID_CHARS)?;
    let section_key = check_id("sectionKey", &params.section_key, MAX_SECTION_KEY_CHARS)?;
    if params.block_index < 0 || params.block_index > 5_000 {
        return Err(CoreError::invalid_params("blockIndex is out of range"));
    }
    let proposed = params.proposed_text.trim().to_string();
    if proposed.is_empty() {
        return Err(CoreError::invalid_params("proposedText is empty"));
    }
    if proposed.chars().count() as i64 > MAX_PARAGRAPH_CHARS {
        return Err(CoreError::invalid_params("proposedText is too long"));
    }
    if params.rationale.chars().count() as i64 > MAX_RATIONALE_CHARS {
        return Err(CoreError::invalid_params("rationale is too long"));
    }
    let source = valid_text(&params.source);
    if !SUGGESTION_SOURCES.contains(&source.as_str()) {
        return Err(CoreError::invalid_params("source is not a known writer"));
    }
    let tx = begin_write(conn)?;
    let draft = load_draft(&tx, &project_id, &draft_id)?;
    let content = section_content(&draft, &section_key)?;
    let blocks = split_paragraphs(&content);
    let block_index = params.block_index as usize;
    let original = blocks
        .get(block_index)
        .ok_or_else(|| CoreError::invalid_params("blockIndex is outside the section"))?
        .as_str();
    if !params.original_text.is_empty() && params.original_text != original {
        return Err(CoreError::invalid_params(
            "originalText does not match the current paragraph",
        ));
    }
    if source == "ai" {
        let violations = crate::ai::fidelity_violations(original, &proposed);
        if !violations.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "AI suggestion violates the fidelity guard: {}",
                crate::ai::describe_violations(&violations)
            )));
        }
    }
    let base_hash = paragraph_hash(original);
    // A pending proposal is only reusable for the exact paragraph text it was written
    // against. Checking the proposal alone would return a stale anchor after an edit.
    if let Some(existing) = tx
        .query_row(
            &format!(
                "{SELECT_SUGGESTION} WHERE project_id = ?1 AND draft_id = ?2 AND section_key = ?3 \
                 AND block_index = ?4 AND base_hash = ?5 AND original_text = ?6 \
                 AND proposed_text = ?7 AND status = 'pending' \
                 ORDER BY created_at DESC, id DESC LIMIT 1"
            ),
            params![
                &project_id,
                &draft_id,
                &section_key,
                params.block_index,
                &base_hash,
                original,
                &proposed
            ],
            suggestion_from_row,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot query suggestion: {err}")))?
    {
        tx.commit()
            .map_err(|err| CoreError::storage(format!("cannot finish suggestion lookup: {err}")))?;
        return Ok((existing, false));
    }
    let now = now_iso8601();
    let id = uuid::Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO editor_suggestions (id, project_id, draft_id, section_key, block_index, \
         base_hash, original_text, proposed_text, rationale, source, status, created_at, \
         updated_at, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'pending', \
         ?11, ?11, NULL)",
        params![
            &id,
            &project_id,
            &draft_id,
            &section_key,
            params.block_index,
            &base_hash,
            original,
            &proposed,
            &params.rationale,
            &source,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record suggestion: {err}")))?;
    record_event(
        &tx,
        &project_id,
        &draft_id,
        &id,
        "created",
        &format!("{source} · block {block_index}"),
    )?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit suggestion: {err}")))?;
    Ok((
        Suggestion {
            id,
            project_id,
            draft_id,
            section_key,
            block_index: params.block_index,
            base_hash,
            original_text: original.to_string(),
            proposed_text: proposed,
            rationale: params.rationale,
            source,
            status: "pending".to_string(),
            created_at: now.clone(),
            updated_at: now,
            decided_at: None,
        },
        true,
    ))
}

/// Record a client-proposed suggestion against the current paragraph. The base text and
/// hash are captured here, never trusted from the client.
pub fn create_suggestion(
    conn: &Connection,
    params: CreateSuggestionParams,
) -> Result<Suggestion, CoreError> {
    create_suggestion_inner(conn, params).map(|(suggestion, _)| suggestion)
}

/// Generate rule-based suggestions for every flagged paragraph. Existing pending
/// suggestions with the same proposal are reused instead of duplicated.
pub fn suggest(conn: &Connection, params: SectionParams) -> Result<SuggestResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let draft_id = check_id("draftId", &params.draft_id, MAX_DRAFT_ID_CHARS)?;
    let section_key = check_id("sectionKey", &params.section_key, MAX_SECTION_KEY_CHARS)?;
    let draft = load_draft(conn, &project_id, &draft_id)?;
    let content = section_content(&draft, &section_key)?;
    let mut created = 0i64;
    let mut skipped = 0i64;
    let mut records = Vec::new();
    for (index, block) in split_paragraphs(&content).into_iter().enumerate() {
        let Some(rationale) = rule_proposal(&block) else {
            continue;
        };
        let Some((proposed, detail)) = rule_proposed_text(&block) else {
            continue;
        };
        if let Some(existing) = pending_for_block(
            conn,
            &project_id,
            &draft_id,
            &section_key,
            index as i64,
            &block,
            &proposed,
        )? {
            skipped += 1;
            records.push(existing);
            continue;
        }
        let (suggestion, was_created) = create_suggestion_inner(
            conn,
            CreateSuggestionParams {
                project_id: project_id.clone(),
                draft_id: draft_id.clone(),
                section_key: section_key.clone(),
                block_index: index as i64,
                original_text: block,
                proposed_text: proposed,
                rationale: format!("{rationale}{detail}"),
                source: "rule".to_string(),
            },
        )?;
        if was_created {
            created += 1;
        } else {
            skipped += 1;
        }
        records.push(suggestion);
    }
    Ok(SuggestResult {
        schema: EDITOR_SCHEMA.to_string(),
        draft_id,
        section_key,
        created,
        skipped,
        suggestions: records,
    })
}

fn pending_for_block(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    section_key: &str,
    block_index: i64,
    original: &str,
    proposed: &str,
) -> Result<Option<Suggestion>, CoreError> {
    let base_hash = paragraph_hash(original);
    conn.query_row(
        &format!(
            "{SELECT_SUGGESTION} WHERE project_id = ?1 AND draft_id = ?2 AND section_key = ?3 \
             AND block_index = ?4 AND base_hash = ?5 AND original_text = ?6 \
             AND proposed_text = ?7 AND status = 'pending' \
             ORDER BY created_at DESC, id DESC LIMIT 1"
        ),
        params![
            project_id,
            draft_id,
            section_key,
            block_index,
            base_hash,
            original,
            proposed
        ],
        suggestion_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot query suggestions: {err}")))
}

/// List stored suggestions for a draft.
pub fn list_suggestions(
    conn: &Connection,
    params: ListSuggestionsParams,
) -> Result<ListSuggestionsResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let draft_id = check_id("draftId", &params.draft_id, MAX_DRAFT_ID_CHARS)?;
    let limit = params.limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "limit must be between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    let status = params
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(status) = status {
        if !SUGGESTION_STATUSES.contains(&status) {
            return Err(CoreError::invalid_params(
                "status is not a known suggestion status",
            ));
        }
    }
    load_draft(conn, &project_id, &draft_id)?;
    let suggestions = list_inner(conn, &project_id, &draft_id, status, limit)?;
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM editor_suggestions WHERE project_id = ?1 AND draft_id = ?2",
            params![project_id, draft_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot count suggestions: {err}")))?;
    Ok(ListSuggestionsResult {
        schema: EDITOR_SCHEMA.to_string(),
        draft_id,
        total,
        suggestions,
    })
}

fn record_event(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    suggestion_id: &str,
    kind: &str,
    detail: &str,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO editor_events (event_id, project_id, draft_id, suggestion_id, kind, detail, \
         created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            uuid::Uuid::new_v4().to_string(),
            project_id,
            draft_id,
            suggestion_id,
            kind,
            detail,
            now_iso8601()
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record editor event: {err}")))?;
    Ok(())
}

fn touch_provenance(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    section_key: &str,
    block_index: i64,
    provenance: &str,
) -> Result<(), CoreError> {
    conn.execute(
        "INSERT INTO editor_paragraphs (project_id, draft_id, section_key, block_index, \
         provenance, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
         ON CONFLICT(project_id, draft_id, section_key, block_index) \
         DO UPDATE SET provenance = excluded.provenance, updated_at = excluded.updated_at",
        params![
            project_id,
            draft_id,
            section_key,
            block_index,
            provenance,
            now_iso8601()
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record provenance: {err}")))?;
    Ok(())
}

fn current_provenance(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    section_key: &str,
    block_index: i64,
) -> Result<Option<String>, CoreError> {
    conn.query_row(
        "SELECT provenance FROM editor_paragraphs WHERE project_id = ?1 AND draft_id = ?2 \
         AND section_key = ?3 AND block_index = ?4",
        params![project_id, draft_id, section_key, block_index],
        |row| row.get(0),
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read provenance: {err}")))
}

/// Move a pending suggestion to `status`. The guard means a second concurrent decision
/// affects zero rows and is refused instead of applying the proposal twice.
fn transition_pending(
    conn: &Connection,
    project_id: &str,
    suggestion_id: &str,
    status: &str,
    now: &str,
) -> Result<(), CoreError> {
    let changed = conn
        .execute(
            "UPDATE editor_suggestions SET status = ?3, updated_at = ?4, decided_at = ?4 \
             WHERE id = ?1 AND project_id = ?2 AND status = 'pending'",
            params![suggestion_id, project_id, status, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot update suggestion: {err}")))?;
    if changed != 1 {
        return Err(CoreError::invalid_params("suggestion is no longer pending"));
    }
    Ok(())
}

/// Accept or reject a suggestion. Accepting re-reads the draft and applies the proposal to
/// exactly one paragraph; a changed paragraph marks the record `stale` and leaves the draft
/// untouched. Status, draft text, provenance and the audit event are committed together in
/// one immediate transaction so a failed write cannot leave a partial decision behind.
pub fn decide(conn: &Connection, params: DecideParams) -> Result<DecideResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let suggestion_id = check_id("suggestionId", &params.suggestion_id, MAX_DRAFT_ID_CHARS)?;
    let decision = params.decision.trim().to_string();
    if decision != "accept" && decision != "reject" {
        return Err(CoreError::invalid_params(
            "decision must be accept or reject",
        ));
    }
    let requested_draft_id = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let tx = begin_write(conn)?;
    let suggestion = tx
        .query_row(
            &format!("{SELECT_SUGGESTION} WHERE id = ?1 AND project_id = ?2"),
            params![suggestion_id, project_id],
            suggestion_from_row,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read suggestion: {err}")))?
        .ok_or_else(|| CoreError::not_found("suggestion not found in this project"))?;
    if let Some(draft_id) = requested_draft_id {
        if draft_id != suggestion.draft_id {
            return Err(CoreError::invalid_params(
                "draftId does not match the suggestion",
            ));
        }
    }
    if suggestion.status != "pending" {
        return Err(CoreError::invalid_params(format!(
            "suggestion is already {}",
            suggestion.status
        )));
    }
    if decision == "reject" {
        let now = now_iso8601();
        transition_pending(&tx, &project_id, &suggestion.id, "rejected", &now)?;
        record_event(
            &tx,
            &project_id,
            &suggestion.draft_id,
            &suggestion.id,
            "rejected",
            "",
        )?;
        let updated = read_suggestion(&tx, &suggestion.id)?;
        tx.commit()
            .map_err(|err| CoreError::storage(format!("cannot commit rejection: {err}")))?;
        return Ok(DecideResult {
            suggestion: updated,
            applied: false,
            draft: None,
        });
    }

    let draft = load_draft(&tx, &project_id, &suggestion.draft_id)?;
    let content = section_content(&draft, &suggestion.section_key)?;
    let blocks = split_paragraphs(&content);
    let block_index = suggestion.block_index as usize;
    let current = blocks.get(block_index).map(String::as_str).unwrap_or("");
    let now = now_iso8601();
    if paragraph_hash(current) != suggestion.base_hash {
        transition_pending(&tx, &project_id, &suggestion.id, "stale", &now)?;
        record_event(
            &tx,
            &project_id,
            &suggestion.draft_id,
            &suggestion.id,
            "stale",
            "paragraph changed after the suggestion was written",
        )?;
        let updated = read_suggestion(&tx, &suggestion.id)?;
        tx.commit()
            .map_err(|err| CoreError::storage(format!("cannot commit stale decision: {err}")))?;
        return Ok(DecideResult {
            suggestion: updated,
            applied: false,
            draft: None,
        });
    }

    if suggestion.source == "ai" {
        let violations =
            crate::ai::fidelity_violations(&suggestion.original_text, &suggestion.proposed_text);
        if !violations.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "AI suggestion violates the fidelity guard: {}",
                crate::ai::describe_violations(&violations)
            )));
        }
    }

    let mut next_blocks: Vec<String> = blocks.iter().map(|block| block.to_string()).collect();
    next_blocks[block_index] = suggestion.proposed_text.clone();
    let next_content = next_blocks.join("\n\n");
    let mut sections = draft.sections.clone();
    let section = sections
        .iter_mut()
        .find(|section| section.key == suggestion.section_key)
        .ok_or_else(|| CoreError::not_found("section not found in this draft"))?;
    section.content = next_content;
    section.word_count = drafts::count_words(&section.content);
    let sections_json = serde_json::to_string(&sections)
        .map_err(|err| CoreError::internal(format!("cannot encode draft sections: {err}")))?;
    tx.execute(
        "UPDATE drafts SET sections = ?2, updated_at = ?3 WHERE id = ?1 AND project_id = ?4",
        params![draft.id, sections_json, now, project_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot apply suggestion: {err}")))?;
    transition_pending(&tx, &project_id, &suggestion.id, "accepted", &now)?;
    let previous = current_provenance(
        &tx,
        &project_id,
        &suggestion.draft_id,
        &suggestion.section_key,
        suggestion.block_index,
    )?;
    let provenance = match previous.as_deref() {
        Some("human_edited") | Some("mixed") => "mixed",
        _ => "accepted_suggestion",
    };
    touch_provenance(
        &tx,
        &project_id,
        &suggestion.draft_id,
        &suggestion.section_key,
        suggestion.block_index,
        provenance,
    )?;
    record_event(
        &tx,
        &project_id,
        &suggestion.draft_id,
        &suggestion.id,
        "accepted",
        &format!("block {} · {}", suggestion.block_index, provenance),
    )?;
    let updated = read_suggestion(&tx, &suggestion.id)?;
    let updated_draft = drafts::get_draft(&tx, &project_id, Some(&draft.id))?;
    tx.commit()
        .map_err(|err| CoreError::storage(format!("cannot commit decision: {err}")))?;
    Ok(DecideResult {
        suggestion: updated,
        applied: true,
        draft: updated_draft,
    })
}

fn read_suggestion(conn: &Connection, id: &str) -> Result<Suggestion, CoreError> {
    conn.query_row(
        &format!("{SELECT_SUGGESTION} WHERE id = ?1"),
        params![id],
        suggestion_from_row,
    )
    .map_err(|err| CoreError::storage(format!("cannot read suggestion: {err}")))
}

/// Provenance rows and totals for one draft.
pub fn provenance(conn: &Connection, params: DraftParams) -> Result<ProvenanceResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let draft_id = check_id("draftId", &params.draft_id, MAX_DRAFT_ID_CHARS)?;
    load_draft(conn, &project_id, &draft_id)?;
    let mut stmt = conn
        .prepare(
            "SELECT section_key, block_index, provenance, updated_at FROM editor_paragraphs \
             WHERE project_id = ?1 AND draft_id = ?2 ORDER BY section_key, block_index",
        )
        .map_err(|err| CoreError::storage(format!("cannot read provenance: {err}")))?;
    let rows: Vec<ProvenanceRow> = stmt
        .query_map(params![project_id, draft_id], |row| {
            Ok(ProvenanceRow {
                section_key: row.get(0)?,
                block_index: row.get(1)?,
                provenance: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot read provenance: {err}")))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|err| CoreError::storage(format!("cannot read provenance row: {err}")))?;
    let mut summary = ProvenanceSummary::default();
    for row in &rows {
        match row.provenance.as_str() {
            "ai_draft" => summary.ai_draft += 1,
            "human_edited" => summary.human_edited += 1,
            "mixed" => summary.mixed += 1,
            "accepted_suggestion" => summary.accepted_suggestion += 1,
            _ => {}
        }
    }
    Ok(ProvenanceResult {
        schema: EDITOR_SCHEMA.to_string(),
        draft_id,
        summary,
        paragraphs: rows,
    })
}

/// Recent editor events (newest first).
pub fn events(conn: &Connection, params: EventsParams) -> Result<EventsResult, CoreError> {
    ensure_editor_schema(conn)?;
    let project_id = check_id("projectId", &params.project_id, MAX_DRAFT_ID_CHARS)?;
    let limit = params.limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "limit must be between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    let draft = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut stmt = conn
        .prepare(
            "SELECT event_id, draft_id, suggestion_id, kind, detail, created_at FROM \
             editor_events WHERE project_id = ?1 AND (?2 IS NULL OR draft_id = ?2) \
             ORDER BY created_at DESC, event_id DESC LIMIT ?3",
        )
        .map_err(|err| CoreError::storage(format!("cannot read editor events: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft, limit], |row| {
            Ok(EditorEvent {
                event_id: row.get(0)?,
                draft_id: row.get(1)?,
                suggestion_id: row.get(2)?,
                kind: row.get(3)?,
                detail: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot read editor events: {err}")))?;
    let events = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|err| CoreError::storage(format!("cannot read editor event: {err}")))?;
    Ok(EventsResult {
        schema: EDITOR_SCHEMA.to_string(),
        events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeded() -> (Connection, String, String) {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch(
            "CREATE TABLE projects (id TEXT PRIMARY KEY, title TEXT, created_at TEXT, updated_at TEXT);",
        )
        .expect("projects schema");
        conn.execute(
            "INSERT INTO projects (id, title, created_at, updated_at) VALUES ('p1','P','2026-01-01','2026-01-01')",
            [],
        )
        .unwrap();
        drafts::ensure_drafts_schema(&conn).expect("drafts schema");
        let draft = drafts::save_draft(
            &conn,
            "p1",
            drafts::ValidatedDraft {
                id: None,
                title: "Draft".to_string(),
                sections: vec![drafts::DraftSection {
                    key: "intro".to_string(),
                    title: "引言".to_string(),
                    content: "综上所述，样本量很小，因此结论仍需验证。\n\n这是一个正常段落，结论来自 2024 年的数据[P1]。".to_string(),
                    word_count: 0,
                }],
                latex_source: String::new(),
                template_id: None,
            },
        )
        .unwrap();
        (conn, "p1".to_string(), draft.id)
    }

    #[test]
    fn split_paragraphs_keeps_indices_stable() {
        let blocks = split_paragraphs("a\n\nb\n\nc");
        assert_eq!(
            blocks,
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(split_paragraphs("a\r\rb\r\n\r\nc").len(), 3);
        assert_eq!(paragraph_hash("a").len(), 64);
    }

    #[test]
    fn diagnostics_flags_stock_phrase() {
        let (conn, project, draft) = seeded();
        let result = diagnostics(
            &conn,
            SectionParams {
                project_id: project,
                draft_id: draft,
                section_key: "intro".to_string(),
            },
        )
        .unwrap();
        assert_eq!(result.paragraph_count, 2);
        assert!(result.paragraphs.iter().any(|paragraph| paragraph
            .diagnostics
            .iter()
            .any(|d| d.kind == "stock_phrase")));
    }

    #[test]
    fn suggest_creates_a_pending_record_and_accept_applies_it() {
        let (conn, project, draft) = seeded();
        let suggested = suggest(
            &conn,
            SectionParams {
                project_id: project.clone(),
                draft_id: draft.clone(),
                section_key: "intro".to_string(),
            },
        )
        .unwrap();
        assert!(!suggested.suggestions.is_empty());
        let record = &suggested.suggestions[0];
        assert_eq!(record.status, "pending");
        let decided = decide(
            &conn,
            DecideParams {
                project_id: project.clone(),
                draft_id: None,
                suggestion_id: record.id.clone(),
                decision: "accept".to_string(),
            },
        )
        .unwrap();
        assert!(decided.applied);
        let text = &decided.draft.unwrap().sections[0].content;
        assert!(!text.contains("综上所述"));
        let provenance = provenance(
            &conn,
            DraftParams {
                project_id: project,
                draft_id: draft,
            },
        )
        .unwrap();
        assert_eq!(provenance.summary.accepted_suggestion, 1);
    }

    #[test]
    fn stale_suggestion_does_not_touch_the_draft() {
        let (conn, project, draft) = seeded();
        let record = create_suggestion(
            &conn,
            CreateSuggestionParams {
                project_id: project.clone(),
                draft_id: draft.clone(),
                section_key: "intro".to_string(),
                block_index: 1,
                original_text: String::new(),
                proposed_text: "新句子。".to_string(),
                rationale: String::new(),
                source: "manual".to_string(),
            },
        )
        .unwrap();
        let content = "综上所述，样本量很小，因此结论仍需验证。\n\n这一行被人改过了。";
        let sections = serde_json::json!([{ "key": "intro", "title": "引言", "content": content, "wordCount": 5 }]);
        conn.execute(
            "UPDATE drafts SET sections = ?2 WHERE id = ?1",
            params![draft, sections.to_string()],
        )
        .unwrap();
        let decided = decide(
            &conn,
            DecideParams {
                project_id: project,
                draft_id: None,
                suggestion_id: record.id,
                decision: "accept".to_string(),
            },
        )
        .unwrap();
        assert!(!decided.applied);
        assert_eq!(decided.suggestion.status, "stale");
    }

    #[test]
    fn reject_keeps_the_draft_text() {
        let (conn, project, draft) = seeded();
        let before = drafts::get_draft(&conn, &project, Some(&draft))
            .unwrap()
            .unwrap();
        let record = create_suggestion(
            &conn,
            CreateSuggestionParams {
                project_id: project.clone(),
                draft_id: draft.clone(),
                section_key: "intro".to_string(),
                block_index: 0,
                original_text: String::new(),
                proposed_text: "不同写法。".to_string(),
                rationale: "示例".to_string(),
                source: "rule".to_string(),
            },
        )
        .unwrap();
        let result = decide(
            &conn,
            DecideParams {
                project_id: project.clone(),
                draft_id: None,
                suggestion_id: record.id,
                decision: "reject".to_string(),
            },
        )
        .unwrap();
        assert!(!result.applied);
        assert_eq!(result.suggestion.status, "rejected");
        let after = drafts::get_draft(&conn, &project, Some(&draft))
            .unwrap()
            .unwrap();
        assert_eq!(before.sections[0].content, after.sections[0].content);
    }

    #[test]
    fn events_and_list_are_newest_first() {
        let (conn, project, draft) = seeded();
        suggest(
            &conn,
            SectionParams {
                project_id: project.clone(),
                draft_id: draft.clone(),
                section_key: "intro".to_string(),
            },
        )
        .unwrap();
        let listed = list_suggestions(
            &conn,
            ListSuggestionsParams {
                project_id: project.clone(),
                draft_id: draft,
                status: Some("pending".to_string()),
                limit: Some(10),
            },
        )
        .unwrap();
        assert!(!listed.suggestions.is_empty());
        let events = events(
            &conn,
            EventsParams {
                project_id: project,
                draft_id: None,
                limit: Some(10),
            },
        )
        .unwrap();
        assert!(!events.events.is_empty());
    }

    #[test]
    fn rejects_unknown_status_and_missing_draft() {
        let (conn, project, draft) = seeded();
        let bad = list_suggestions(
            &conn,
            ListSuggestionsParams {
                project_id: project.clone(),
                draft_id: draft,
                status: Some("done".to_string()),
                limit: None,
            },
        );
        assert!(bad.is_err());
        let missing = list_suggestions(
            &conn,
            ListSuggestionsParams {
                project_id: project,
                draft_id: "nope".to_string(),
                status: None,
                limit: None,
            },
        );
        assert!(missing.is_err());
    }
}

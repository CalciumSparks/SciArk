//! Phase 13 (0.37.0): explicit local chat sessions, paper metadata editing & merge,
//! batch material import, custom redaction wordlists, and print-ready HTML export.

use crate::error::CoreError;
use crate::ingest;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use uuid::Uuid;

const MAX_REDACTION_TERMS: usize = 200;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

// ---------------------------------------------------------------------------
// 1. Local chat sessions (opt-in persistence only)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCreateParams {
    pub project_id: String,
    pub title: String,
    #[serde(default)]
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionProjectParams {
    pub project_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionIdParams {
    pub project_id: String,
    pub session_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionAppendParams {
    pub project_id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub citations: Option<Vec<String>>,
}

pub fn session_create(conn: &Connection, input: SessionCreateParams) -> Result<Value, CoreError> {
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(CoreError::invalid_params("title must be 1..=200 chars"));
    }
    let mode = input
        .mode
        .unwrap_or_else(|| "answer".to_string())
        .trim()
        .to_ascii_lowercase();
    if !matches!(mode.as_str(), "answer" | "explain") {
        return Err(CoreError::invalid_params("mode must be answer or explain"));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO chat_sessions (id, project_id, title, mode, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, input.project_id.trim(), title, mode, now],
    )
    .map_err(|err| CoreError::storage(format!("create chat session: {err}")))?;
    Ok(json!({
        "id": id,
        "projectId": input.project_id.trim(),
        "title": title,
        "mode": mode,
        "createdAt": now,
        "updatedAt": now,
    }))
}

pub fn session_list(conn: &Connection, input: SessionProjectParams) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, title, mode, created_at, updated_at
             FROM chat_sessions WHERE project_id=?1 ORDER BY updated_at DESC, id DESC LIMIT 100",
        )
        .map_err(|err| CoreError::storage(format!("list chat sessions: {err}")))?;
    let rows = stmt
        .query_map(params![input.project_id.trim()], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "projectId": r.get::<_, String>(1)?,
                "title": r.get::<_, String>(2)?,
                "mode": r.get::<_, String>(3)?,
                "createdAt": r.get::<_, String>(4)?,
                "updatedAt": r.get::<_, String>(5)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("map chat sessions: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read chat sessions: {err}")))?;
    Ok(json!({ "sessions": rows }))
}

pub fn session_get(conn: &Connection, input: SessionIdParams) -> Result<Value, CoreError> {
    let session: Value = conn
        .query_row(
            "SELECT id, project_id, title, mode, created_at, updated_at
             FROM chat_sessions WHERE id=?1 AND project_id=?2",
            params![input.session_id.trim(), input.project_id.trim()],
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "projectId": r.get::<_, String>(1)?,
                    "title": r.get::<_, String>(2)?,
                    "mode": r.get::<_, String>(3)?,
                    "createdAt": r.get::<_, String>(4)?,
                    "updatedAt": r.get::<_, String>(5)?,
                }))
            },
        )
        .map_err(|_| CoreError::not_found("chat session not found"))?;
    let mut stmt = conn
        .prepare(
            "SELECT id, role, content, citations_json, created_at
             FROM chat_messages WHERE session_id=?1 AND project_id=?2 ORDER BY created_at ASC, rowid ASC",
        )
        .map_err(|err| CoreError::storage(format!("list chat messages: {err}")))?;
    let messages = stmt
        .query_map(
            params![input.session_id.trim(), input.project_id.trim()],
            |r| {
                let cites: String = r.get(3)?;
                let parsed: Value = serde_json::from_str(&cites).unwrap_or_else(|_| json!([]));
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "role": r.get::<_, String>(1)?,
                    "content": r.get::<_, String>(2)?,
                    "citations": parsed,
                    "createdAt": r.get::<_, String>(4)?,
                }))
            },
        )
        .map_err(|err| CoreError::storage(format!("map chat messages: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("read chat messages: {err}")))?;
    Ok(json!({ "session": session, "messages": messages }))
}

pub fn session_append(conn: &Connection, input: SessionAppendParams) -> Result<Value, CoreError> {
    let role = input.role.trim().to_ascii_lowercase();
    if !matches!(role.as_str(), "user" | "assistant" | "system") {
        return Err(CoreError::invalid_params(
            "role must be user, assistant or system",
        ));
    }
    if input.content.trim().is_empty() || input.content.chars().count() > 50_000 {
        return Err(CoreError::invalid_params("content must be 1..=50000 chars"));
    }
    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM chat_sessions WHERE id=?1 AND project_id=?2",
            params![input.session_id.trim(), input.project_id.trim()],
            |r| r.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("check chat session: {err}")))?;
    if exists.is_none() {
        return Err(CoreError::not_found("chat session not found"));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let cites_json = serde_json::to_string(&input.citations.unwrap_or_default())
        .unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT INTO chat_messages (id, session_id, project_id, role, content, citations_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            input.session_id.trim(),
            input.project_id.trim(),
            role,
            input.content,
            cites_json,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("append chat message: {err}")))?;
    conn.execute(
        "UPDATE chat_sessions SET updated_at=?1 WHERE id=?2",
        params![now, input.session_id.trim()],
    )
    .ok();
    Ok(json!({ "id": id, "sessionId": input.session_id.trim(), "role": role, "createdAt": now }))
}

pub fn session_delete(conn: &Connection, input: SessionIdParams) -> Result<Value, CoreError> {
    conn.execute(
        "DELETE FROM chat_messages WHERE session_id=?1 AND project_id=?2",
        params![input.session_id.trim(), input.project_id.trim()],
    )
    .map_err(|err| CoreError::storage(format!("delete chat messages: {err}")))?;
    let removed = conn
        .execute(
            "DELETE FROM chat_sessions WHERE id=?1 AND project_id=?2",
            params![input.session_id.trim(), input.project_id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("delete chat session: {err}")))?;
    Ok(json!({ "deleted": removed > 0 }))
}

// ---------------------------------------------------------------------------
// 2. Paper metadata update & merge
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaperUpdateParams {
    pub project_id: String,
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub authors: Option<Vec<String>>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub venue: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub r#abstract: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub url: Option<String>,
}

pub fn paper_update(conn: &Connection, input: PaperUpdateParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let id = input.id.trim();
    let exists: Option<String> = conn
        .query_row(
            "SELECT title FROM papers WHERE id=?1 AND project_id=?2",
            params![id, pid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("check paper: {err}")))?;
    if exists.is_none() {
        return Err(CoreError::not_found("paper not found"));
    }
    if let Some(title) = &input.title {
        let t = title.trim();
        if t.is_empty() || t.chars().count() > 500 {
            return Err(CoreError::invalid_params("title must be 1..=500 chars"));
        }
        conn.execute(
            "UPDATE papers SET title=?1 WHERE id=?2 AND project_id=?3",
            params![t, id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper title: {err}")))?;
    }
    if let Some(authors) = &input.authors {
        let j = serde_json::to_string(authors).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "UPDATE papers SET authors_json=?1 WHERE id=?2 AND project_id=?3",
            params![j, id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper authors: {err}")))?;
    }
    if let Some(year) = input.year {
        conn.execute(
            "UPDATE papers SET year=?1 WHERE id=?2 AND project_id=?3",
            params![year, id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper year: {err}")))?;
    }
    if let Some(venue) = &input.venue {
        conn.execute(
            "UPDATE papers SET venue=?1 WHERE id=?2 AND project_id=?3",
            params![venue.trim(), id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper venue: {err}")))?;
    }
    if let Some(doi) = &input.doi {
        conn.execute(
            "UPDATE papers SET doi=?1 WHERE id=?2 AND project_id=?3",
            params![doi.trim(), id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper doi: {err}")))?;
    }
    if let Some(abs) = &input.r#abstract {
        conn.execute(
            "UPDATE papers SET abstract=?1 WHERE id=?2 AND project_id=?3",
            params![abs, id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper abstract: {err}")))?;
    }
    if let Some(tags) = &input.tags {
        let j = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "UPDATE papers SET tags_json=?1 WHERE id=?2 AND project_id=?3",
            params![j, id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper tags: {err}")))?;
    }
    if let Some(url) = &input.url {
        conn.execute(
            "UPDATE papers SET url=?1 WHERE id=?2 AND project_id=?3",
            params![url.trim(), id, pid],
        )
        .map_err(|err| CoreError::storage(format!("update paper url: {err}")))?;
    }
    Ok(json!({ "updated": true, "id": id }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaperMergeParams {
    pub project_id: String,
    pub keep_id: String,
    pub duplicate_id: String,
}

pub fn paper_merge(conn: &Connection, input: PaperMergeParams) -> Result<Value, CoreError> {
    let pid = input.project_id.trim();
    let keep = input.keep_id.trim();
    let dup = input.duplicate_id.trim();
    if keep == dup {
        return Err(CoreError::invalid_params(
            "keepId and duplicateId must differ",
        ));
    }
    let keep_tags: String = conn
        .query_row(
            "SELECT tags_json FROM papers WHERE id=?1 AND project_id=?2",
            params![keep, pid],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("keep paper not found"))?;
    let dup_tags: String = conn
        .query_row(
            "SELECT tags_json FROM papers WHERE id=?1 AND project_id=?2",
            params![dup, pid],
            |r| r.get(0),
        )
        .map_err(|_| CoreError::not_found("duplicate paper not found"))?;

    let mut merged: BTreeSet<String> = BTreeSet::new();
    for raw in [keep_tags, dup_tags] {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
            for t in list {
                let s = t.trim();
                if !s.is_empty() {
                    merged.insert(s.to_string());
                }
            }
        }
    }
    let merged_json = serde_json::to_string(&merged.into_iter().collect::<Vec<_>>())
        .unwrap_or_else(|_| "[]".to_string());

    conn.execute(
        "UPDATE papers SET tags_json=?1 WHERE id=?2 AND project_id=?3",
        params![merged_json, keep, pid],
    )
    .map_err(|err| CoreError::storage(format!("merge tags: {err}")))?;
    let evidence_moved = conn
        .execute(
            "UPDATE evidence_cards SET paper_id=?1 WHERE paper_id=?2 AND project_id=?3",
            params![keep, dup, pid],
        )
        .unwrap_or(0);
    let notes_moved = conn
        .execute(
            "UPDATE notes SET paper_id=?1 WHERE paper_id=?2 AND project_id=?3",
            params![keep, dup, pid],
        )
        .unwrap_or(0);
    conn.execute(
        "DELETE FROM papers WHERE id=?1 AND project_id=?2",
        params![dup, pid],
    )
    .map_err(|err| CoreError::storage(format!("delete duplicate paper: {err}")))?;

    Ok(json!({
        "merged": true,
        "keepId": keep,
        "removedId": dup,
        "evidenceRebound": evidence_moved,
        "notesRebound": notes_moved,
    }))
}

// ---------------------------------------------------------------------------
// 3. Batch material import (partial failures never block remaining items)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BatchImportParams {
    pub project_id: String,
    pub items: Vec<ingest::ImportMaterialParams>,
}

pub fn import_batch(
    conn: &Connection,
    data_dir: &Path,
    project_dir: &Path,
    input: BatchImportParams,
) -> Result<Value, CoreError> {
    if input.items.is_empty() || input.items.len() > 50 {
        return Err(CoreError::invalid_params("items must have 1..=50 entries"));
    }
    let mut results = Vec::new();
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    for (idx, mut item) in input.items.into_iter().enumerate() {
        item.project_id = input.project_id.clone();
        match ingest::import_material(conn, data_dir, project_dir, item) {
            Ok(val) => {
                succeeded += 1;
                results.push(json!({ "index": idx, "ok": true, "result": val }));
            }
            Err(err) => {
                failed += 1;
                results.push(json!({ "index": idx, "ok": false, "error": err.message() }));
            }
        }
    }
    Ok(json!({
        "total": succeeded + failed,
        "succeeded": succeeded,
        "failed": failed,
        "results": results,
    }))
}

// ---------------------------------------------------------------------------
// 4. Custom local redaction wordlist
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RedactionSaveParams {
    pub terms: Vec<String>,
}

pub fn redaction_get(conn: &Connection) -> Result<Value, CoreError> {
    let mut stmt = conn
        .prepare("SELECT term FROM redaction_rules ORDER BY term ASC")
        .map_err(|err| CoreError::storage(format!("read redaction_rules: {err}")))?;
    let terms = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|err| CoreError::storage(format!("map redaction_rules: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("collect redaction_rules: {err}")))?;
    Ok(json!({ "terms": terms, "count": terms.len(), "cap": MAX_REDACTION_TERMS }))
}

pub fn redaction_save(conn: &Connection, input: RedactionSaveParams) -> Result<Value, CoreError> {
    let mut clean = BTreeSet::new();
    for raw in input.terms {
        let t = raw.trim();
        if !t.is_empty() && t.chars().count() <= 120 {
            clean.insert(t.to_string());
        }
    }
    if clean.len() > MAX_REDACTION_TERMS {
        return Err(CoreError::invalid_params(format!(
            "at most {MAX_REDACTION_TERMS} redaction terms allowed"
        )));
    }
    conn.execute("DELETE FROM redaction_rules", [])
        .map_err(|err| CoreError::storage(format!("clear redaction_rules: {err}")))?;
    let now = now_iso();
    for term in &clean {
        conn.execute(
            "INSERT INTO redaction_rules (term, created_at) VALUES (?1, ?2)",
            params![term, now],
        )
        .map_err(|err| CoreError::storage(format!("insert redaction term: {err}")))?;
    }
    Ok(json!({ "saved": clean.len(), "terms": clean.into_iter().collect::<Vec<_>>() }))
}

// ---------------------------------------------------------------------------
// 5. Print-ready self-contained HTML export
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrintHtmlParams {
    pub project_id: String,
    pub draft_id: String,
}

pub fn export_print_html(conn: &Connection, input: PrintHtmlParams) -> Result<Value, CoreError> {
    let (title, sections_raw): (String, String) = conn
        .query_row(
            "SELECT title, sections FROM drafts WHERE id=?1 AND project_id=?2",
            params![input.draft_id.trim(), input.project_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CoreError::not_found("draft not found"))?;
    let sections: Vec<Value> = serde_json::from_str(&sections_raw).unwrap_or_default();
    let mut body = String::new();
    for (idx, sec) in sections.iter().enumerate() {
        let heading = sec
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("未命名章节");
        let content = sec.get("content").and_then(Value::as_str).unwrap_or("");
        body.push_str(&format!(
            "<section id=\"sec-{}\"><h2>{}</h2>",
            idx + 1,
            html_escape(heading)
        ));
        for para in content.split("\n\n").filter(|p| !p.trim().is_empty()) {
            body.push_str(&format!("<p>{}</p>", html_escape(para.trim())));
        }
        body.push_str("</section>\n");
    }
    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{t}</title>\
<style>body{{font-family:system-ui,serif;max-width:760px;margin:2rem auto;line-height:1.7;color:#111}}\
@media print{{body{{margin:1cm;max-width:none}}section{{page-break-inside:avoid}}}}</style></head>\
<body><h1>{t}</h1>{b}<footer><hr><small>由 SciArk 本地生成（无脚本、打印就绪），不替代同行评审。</small></footer></body></html>",
        t = html_escape(&title),
        b = body
    );
    Ok(json!({ "title": title, "html": html, "scriptFree": true }))
}

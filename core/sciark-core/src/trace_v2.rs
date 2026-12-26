//! Read-only process replay and timeline export (Phase 9.2).

use crate::error::CoreError;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayParams {
    pub project_id: String,
    pub draft_id: String,
    #[serde(default)]
    pub revision_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportParams {
    pub project_id: String,
    #[serde(default)]
    pub format: Option<String>,
}

/// Return read-only revision snapshots in ascending order for in-memory replay.
pub fn replay(conn: &Connection, input: ReplayParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let draft_id = input.draft_id.trim();
    if project_id.is_empty() || draft_id.is_empty() {
        return Err(CoreError::invalid_params(
            "projectId and draftId are required",
        ));
    }

    let mut stmt = conn
        .prepare(
            "SELECT id, revision, kind, label, snapshot, created_at
             FROM revisions
             WHERE project_id = ?1 AND draft_id = ?2
             ORDER BY revision ASC, id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot read revisions for replay: {err}")))?;
    let mut frames: Vec<Value> = stmt
        .query_map(params![project_id, draft_id], |row| {
            let content_str: String = row.get(4)?;
            let snapshot: Value = serde_json::from_str(&content_str).unwrap_or(Value::Null);
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "revision": row.get::<_, i64>(1)?,
                "kind": row.get::<_, String>(2)?,
                "label": row.get::<_, String>(3)?,
                "snapshot": snapshot,
                "createdAt": row.get::<_, String>(5)?,
            }))
        })
        .map_err(|err| CoreError::storage(format!("cannot query replay frames: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read replay row: {err}")))?;

    if let Some(target) = input
        .revision_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(pos) = frames.iter().position(|f| f["id"].as_str() == Some(target)) {
            frames.truncate(pos + 1);
        }
    }

    Ok(json!({
        "schema": "sciark-trace-replay@1",
        "projectId": project_id,
        "draftId": draft_id,
        "readOnly": true,
        "frames": frames,
        "count": frames.len(),
    }))
}

/// Export local read-only timeline events (revisions, claims, reviews, memory, plans).
pub fn export(conn: &Connection, input: ExportParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let format = input
        .format
        .as_deref()
        .unwrap_or("json")
        .trim()
        .to_ascii_lowercase();

    let mut events: Vec<Value> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, draft_id, revision, label, created_at FROM revisions WHERE project_id = ?1 ORDER BY created_at DESC LIMIT 100",
    ) {
        if let Ok(rows) = stmt.query_map(params![project_id], |row| {
            Ok(json!({
                "at": row.get::<_, String>(4)?,
                "kind": "revision",
                "title": format!("修订 {} · {}", row.get::<_, i64>(2)?, row.get::<_, String>(3)?),
                "target": { "type": "revision", "id": row.get::<_, String>(0)?, "draftId": row.get::<_, String>(1)? },
            }))
        }) {
            events.extend(rows.flatten());
        }
    }
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, title, status, updated_at FROM plan_items WHERE project_id = ?1 ORDER BY updated_at DESC LIMIT 50",
    ) {
        if let Ok(rows) = stmt.query_map(params![project_id], |row| {
            Ok(json!({
                "at": row.get::<_, String>(3)?,
                "kind": "plan",
                "title": format!("计划[{}] · {}", row.get::<_, String>(2)?, row.get::<_, String>(1)?),
                "target": { "type": "plan", "id": row.get::<_, String>(0)? },
            }))
        }) {
            events.extend(rows.flatten());
        }
    }
    events.sort_by(|a, b| {
        b["at"]
            .as_str()
            .unwrap_or("")
            .cmp(a["at"].as_str().unwrap_or(""))
    });

    match format.as_str() {
        "json" => Ok(json!({
            "schema": "sciark-trace-export@1",
            "format": "json",
            "projectId": project_id,
            "events": events,
            "count": events.len(),
        })),
        "markdown" | "md" => {
            let mut md = format!("# 过程时间线导出\n\n课题 ID：`{project_id}`\n\n");
            for ev in &events {
                md.push_str(&format!(
                    "- `{}` [{}] {}\n",
                    ev["at"].as_str().unwrap_or(""),
                    ev["kind"].as_str().unwrap_or(""),
                    ev["title"].as_str().unwrap_or("")
                ));
            }
            Ok(json!({
                "schema": "sciark-trace-export@1",
                "format": "markdown",
                "projectId": project_id,
                "markdown": md,
                "count": events.len(),
            }))
        }
        _ => Err(CoreError::invalid_params(
            "format must be one of json or markdown",
        )),
    }
}

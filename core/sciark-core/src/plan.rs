//! Research plan items, upcoming digest, and local RFC 5545 ICS export
//! (Phase 9.1, migration `011_plan_items`).

use crate::error::CoreError;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn validate_kind(raw: &str) -> Result<String, CoreError> {
    let k = raw.trim().to_ascii_lowercase();
    match k.as_str() {
        "task" | "milestone" | "reminder" | "review_due" => Ok(k),
        _ => Err(CoreError::invalid_params(
            "kind must be task, milestone, reminder or review_due",
        )),
    }
}

fn validate_status(raw: &str) -> Result<String, CoreError> {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "open" | "done" | "dismissed" => Ok(s),
        _ => Err(CoreError::invalid_params(
            "status must be open, done or dismissed",
        )),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub title: String,
    pub due_at: String,
    pub status: String,
    pub linked_target: String,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListParams {
    pub project_id: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateParams {
    pub project_id: String,
    #[serde(default)]
    pub kind: Option<String>,
    pub title: String,
    #[serde(default)]
    pub due_at: Option<String>,
    #[serde(default)]
    pub linked_target: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpdateParams {
    pub project_id: String,
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub due_at: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub linked_target: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpcomingParams {
    pub project_id: String,
    #[serde(default)]
    pub days: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectParams {
    pub project_id: String,
}

fn row_to_item(row: &rusqlite::Row<'_>) -> Result<PlanItem, rusqlite::Error> {
    Ok(PlanItem {
        id: row.get(0)?,
        project_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        due_at: row.get(4)?,
        status: row.get(5)?,
        linked_target: row.get(6)?,
        notes: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

pub fn list(conn: &Connection, input: ListParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let status_filter = match input
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(validate_status(s)?),
        None => None,
    };
    let from = input
        .from
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let to = input.to.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, kind, title, due_at, status, linked_target, notes, created_at, updated_at
             FROM plan_items
             WHERE project_id = ?1
               AND (?2 IS NULL OR status = ?2)
               AND (?3 IS NULL OR (due_at != '' AND due_at >= ?3))
               AND (?4 IS NULL OR (due_at != '' AND due_at <= ?4))
             ORDER BY CASE status WHEN 'open' THEN 0 ELSE 1 END, due_at ASC, created_at DESC",
        )
        .map_err(|err| CoreError::storage(format!("cannot list plan items: {err}")))?;
    let items: Vec<PlanItem> = stmt
        .query_map(params![project_id, status_filter, from, to], row_to_item)
        .map_err(|err| CoreError::storage(format!("cannot query plan items: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read plan row: {err}")))?;
    Ok(json!({ "projectId": project_id, "items": items, "count": items.len() }))
}

pub fn create(conn: &Connection, input: CreateParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let kind = validate_kind(input.kind.as_deref().unwrap_or("task"))?;
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 240 {
        return Err(CoreError::invalid_params(
            "title must be 1..=240 characters",
        ));
    }
    let due_at = input.due_at.unwrap_or_default().trim().to_string();
    let linked_target = input.linked_target.unwrap_or_default().trim().to_string();
    let notes: String = input
        .notes
        .unwrap_or_default()
        .trim()
        .chars()
        .take(2000)
        .collect();
    let id = format!("pln-{}", Uuid::new_v4().simple());
    let now = now_iso();

    conn.execute(
        "INSERT INTO plan_items (id, project_id, kind, title, due_at, status, linked_target, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'open', ?6, ?7, ?8, ?8)",
        params![id, project_id, kind, title, due_at, linked_target, notes, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot create plan item: {err}")))?;

    let item = PlanItem {
        id,
        project_id: project_id.to_string(),
        kind,
        title: title.to_string(),
        due_at,
        status: "open".into(),
        linked_target,
        notes,
        created_at: now.clone(),
        updated_at: now,
    };
    Ok(json!({ "item": item }))
}

pub fn update(conn: &Connection, input: UpdateParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let id = input.id.trim();
    let existing: PlanItem = conn
        .query_row(
            "SELECT id, project_id, kind, title, due_at, status, linked_target, notes, created_at, updated_at
             FROM plan_items WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
            row_to_item,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read plan item: {err}")))?
        .ok_or_else(|| CoreError::not_found("plan item not found"))?;

    let title = match input.title {
        Some(raw) => {
            let t = raw.trim();
            if t.is_empty() || t.chars().count() > 240 {
                return Err(CoreError::invalid_params(
                    "title must be 1..=240 characters",
                ));
            }
            t.to_string()
        }
        None => existing.title,
    };
    let status = match input.status {
        Some(raw) => validate_status(&raw)?,
        None => existing.status,
    };
    let due_at = input
        .due_at
        .map(|v| v.trim().to_string())
        .unwrap_or(existing.due_at);
    let linked_target = input
        .linked_target
        .map(|v| v.trim().to_string())
        .unwrap_or(existing.linked_target);
    let notes = input
        .notes
        .map(|v| v.trim().chars().take(2000).collect())
        .unwrap_or(existing.notes);
    let now = now_iso();

    conn.execute(
        "UPDATE plan_items
         SET title = ?1, due_at = ?2, status = ?3, linked_target = ?4, notes = ?5, updated_at = ?6
         WHERE project_id = ?7 AND id = ?8",
        params![
            title,
            due_at,
            status,
            linked_target,
            notes,
            now,
            project_id,
            id
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot update plan item: {err}")))?;

    Ok(json!({
        "item": PlanItem {
            id: existing.id,
            project_id: existing.project_id,
            kind: existing.kind,
            title,
            due_at,
            status,
            linked_target,
            notes,
            created_at: existing.created_at,
            updated_at: now,
        }
    }))
}

pub fn complete(conn: &Connection, input: IdParams) -> Result<Value, CoreError> {
    update(
        conn,
        UpdateParams {
            project_id: input.project_id,
            id: input.id,
            title: None,
            due_at: None,
            status: Some("done".into()),
            linked_target: None,
            notes: None,
        },
    )
}

pub fn delete(conn: &Connection, input: IdParams) -> Result<Value, CoreError> {
    let affected = conn
        .execute(
            "DELETE FROM plan_items WHERE project_id = ?1 AND id = ?2",
            params![input.project_id.trim(), input.id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete plan item: {err}")))?;
    if affected == 0 {
        return Err(CoreError::not_found("plan item not found"));
    }
    Ok(json!({ "deleted": true, "id": input.id.trim() }))
}

pub fn upcoming(conn: &Connection, input: UpcomingParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let days = input.days.unwrap_or(7).clamp(1, 365);
    let open = list(
        conn,
        ListParams {
            project_id: project_id.to_string(),
            status: Some("open".into()),
            from: None,
            to: None,
        },
    )?;

    let pending_claims: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM claim_links WHERE project_id = ?1 AND status = 'proposed'",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let stale_evidence: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM evidence_cards WHERE project_id = ?1 AND status != 'active'",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let pending_suggestions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM editor_suggestions WHERE project_id = ?1 AND status = 'pending'",
            params![project_id],
            |row| row.get(0),
        )
        .unwrap_or(0);

    Ok(json!({
        "schema": "sciark-plan-upcoming@1",
        "projectId": project_id,
        "days": days,
        "items": open["items"],
        "signals": {
            "pendingClaims": pending_claims,
            "staleEvidence": stale_evidence,
            "pendingSuggestions": pending_suggestions,
        },
    }))
}

fn escape_ics(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\r', "")
        .replace('\n', "\\n")
}

pub fn export_ics(conn: &Connection, input: ProjectParams) -> Result<Value, CoreError> {
    let project_id = input.project_id.trim();
    let listed = list(
        conn,
        ListParams {
            project_id: project_id.to_string(),
            status: None,
            from: None,
            to: None,
        },
    )?;
    let items: Vec<PlanItem> = serde_json::from_value(listed["items"].clone()).unwrap_or_default();

    let mut ics = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//SciArk//Research Plan//CN\r\nCALSCALE:GREGORIAN\r\n",
    );
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    for item in &items {
        let dt_digits: String = item
            .due_at
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(8)
            .collect();
        let dt = if dt_digits.len() == 8 {
            dt_digits
        } else {
            Utc::now().format("%Y%m%d").to_string()
        };
        ics.push_str("BEGIN:VEVENT\r\n");
        ics.push_str(&format!("UID:{}@sciark.local\r\n", item.id));
        ics.push_str(&format!("DTSTAMP:{stamp}\r\n"));
        ics.push_str(&format!("DTSTART;VALUE=DATE:{dt}\r\n"));
        ics.push_str(&format!("SUMMARY:{}\r\n", escape_ics(&item.title)));
        if !item.notes.is_empty() {
            ics.push_str(&format!("DESCRIPTION:{}\r\n", escape_ics(&item.notes)));
        }
        ics.push_str("END:VEVENT\r\n");
    }
    ics.push_str("END:VCALENDAR\r\n");

    Ok(json!({
        "schema": "sciark-plan-ics@1",
        "projectId": project_id,
        "count": items.len(),
        "ics": ics,
    }))
}

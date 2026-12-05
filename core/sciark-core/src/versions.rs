//! Draft history for `drafts.versions`, `drafts.snapshot` and `drafts.restore`.
//!
//! `draft_versions` is additive. It is created on the first snapshot and existing
//! columns are never dropped or rewritten. The legacy desktop app already ships a
//! `draft_versions` table without a `title` column; that column is added on the first
//! native snapshot, while legacy desktop-only columns (`template_name`, `template_plan`,
//! `longform`) are preserved untouched.
//!
//! Reads are schema-tolerant: a missing table is an empty history, an absent optional
//! column maps to its contract default, and reads never create or migrate anything.
//! Snapshot and restore are the only methods that write, and both use the same additive
//! [`ensure_versions_schema`] / [`drafts::ensure_drafts_schema`] policy as `drafts.save`.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::drafts::{
    self, get_draft, parse_sections, validate_project_id, DraftDocument, MAX_DRAFT_ID_CHARS,
};
use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// Native history table. The shared columns match legacy desktop's table; `title` is the
/// additive column this core adds so history rows keep their own title.
const CREATE_DRAFT_VERSIONS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS draft_versions (\n\
    id TEXT PRIMARY KEY,\n\
    draft_id TEXT NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,\n\
    label TEXT NOT NULL,\n\
    title TEXT NOT NULL DEFAULT '',\n\
    sections TEXT NOT NULL DEFAULT '[]',\n\
    latex_source TEXT,\n\
    template_id TEXT,\n\
    created_at TEXT NOT NULL\n\
);";

/// Columns added to an existing `draft_versions` table. The legacy desktop schema already
/// has `sections`, `latex_source`, `template_id` and `created_at`; `title` is native.
const ADDITIVE_VERSION_COLUMNS: &[(&str, &str)] = &[
    ("title", "TEXT NOT NULL DEFAULT ''"),
    ("sections", "TEXT NOT NULL DEFAULT '[]'"),
    ("latex_source", "TEXT"),
    ("template_id", "TEXT"),
    ("created_at", "TEXT NOT NULL DEFAULT ''"),
];

const REQUIRED_VERSION_COLUMNS: &[&str] = &["id", "draft_id", "label"];

/// Maximum length of a snapshot label.
pub const MAX_VERSION_LABEL_CHARS: usize = 120;
/// Maximum length of a version id (UUIDs are 36 characters).
pub const MAX_VERSION_ID_CHARS: usize = 80;
/// History is returned newest first, capped like legacy desktop's `listDraftVersions`.
pub const MAX_LISTED_VERSIONS: i64 = 30;

/// Label used when the client omits one.
pub const DEFAULT_VERSION_LABEL: &str = "未命名快照";

/// One history row returned by `drafts.versions` and `drafts.snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftVersionSummary {
    pub id: String,
    pub draft_id: String,
    pub label: String,
    pub title: String,
    pub word_count: i64,
    pub created_at: String,
}

/// `drafts.versions` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListVersionsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
}

/// `drafts.versions` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ListVersionsResult {
    pub versions: Vec<DraftVersionSummary>,
}

/// `drafts.snapshot` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    /// Omitted/null/blank becomes [`DEFAULT_VERSION_LABEL`].
    #[serde(default)]
    pub label: Option<String>,
}

/// `drafts.snapshot` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SnapshotResult {
    pub version: DraftVersionSummary,
}

/// `drafts.restore` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub version_id: String,
}

/// `drafts.restore` result: the draft after restoring the snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreResult {
    pub draft: DraftDocument,
}

fn required_id(value: &str, name: &str) -> Result<String, CoreError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(CoreError::invalid_params(format!(
            "params.{name} must be a non-empty string"
        )));
    }
    Ok(value.to_string())
}

fn validate_draft_id(value: &str) -> Result<String, CoreError> {
    let value = required_id(value, "draftId")?;
    if value.chars().count() > MAX_DRAFT_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.draftId must be at most {MAX_DRAFT_ID_CHARS} characters"
        )));
    }
    Ok(value)
}

fn validate_version_id(value: &str) -> Result<String, CoreError> {
    let value = required_id(value, "versionId")?;
    if value.chars().count() > MAX_VERSION_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.versionId must be at most {MAX_VERSION_ID_CHARS} characters"
        )));
    }
    Ok(value)
}

/// Validate `drafts.versions`.
pub fn validate_list(params: ListVersionsParams) -> Result<(String, String), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let draft_id = validate_draft_id(&params.draft_id)?;
    Ok((project_id, draft_id))
}

/// Validate `drafts.snapshot`; returns the normalized label (never empty).
pub fn validate_snapshot(params: SnapshotParams) -> Result<(String, String, String), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let draft_id = validate_draft_id(&params.draft_id)?;
    let label = params
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty());
    let label = match label {
        Some(label) => {
            if label.chars().count() > MAX_VERSION_LABEL_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.label must be at most {MAX_VERSION_LABEL_CHARS} characters"
                )));
            }
            label.to_string()
        }
        None => DEFAULT_VERSION_LABEL.to_string(),
    };
    Ok((project_id, draft_id, label))
}

/// Validate `drafts.restore`.
pub fn validate_restore(params: RestoreParams) -> Result<(String, String, String), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let draft_id = validate_draft_id(&params.draft_id)?;
    let version_id = validate_version_id(&params.version_id)?;
    Ok((project_id, draft_id, version_id))
}

/// Create (or extend) `draft_versions`. Idempotent; safe on legacy desktop-created tables.
pub fn ensure_versions_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_DRAFT_VERSIONS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create draft_versions table: {err}")))?;

    let columns = table_columns(conn, "draft_versions")?;
    let missing: Vec<&str> = REQUIRED_VERSION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing draft_versions table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    for (name, ddl) in ADDITIVE_VERSION_COLUMNS {
        if !columns.iter().any(|column| column == name) {
            conn.execute(
                &format!("ALTER TABLE draft_versions ADD COLUMN {name} {ddl}"),
                [],
            )
            .map_err(|err| {
                CoreError::storage(format!(
                    "cannot add column '{name}' to draft_versions: {err}"
                ))
            })?;
        }
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_draft_versions_draft \
         ON draft_versions(draft_id, created_at DESC, id ASC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index draft_versions: {err}")))?;
    Ok(())
}

fn readable_columns(conn: &Connection) -> Result<Option<Vec<String>>, CoreError> {
    let columns = table_columns(conn, "draft_versions")?;
    if columns.is_empty() {
        return Ok(None);
    }
    let missing: Vec<&str> = REQUIRED_VERSION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing draft_versions table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    Ok(Some(columns))
}

fn not_found_draft(draft_id: &str) -> CoreError {
    CoreError::not_found(format!("draft not found: {draft_id}"))
}

fn not_found_version(version_id: &str) -> CoreError {
    CoreError::not_found(format!("draft version not found: {version_id}"))
}

/// List one draft's history, newest first. Missing table means an empty history.
/// The draft itself must exist, even when the history is empty.
pub fn list_versions(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<ListVersionsResult, CoreError> {
    let draft =
        get_draft(conn, project_id, Some(draft_id))?.ok_or_else(|| not_found_draft(draft_id))?;
    let Some(columns) = readable_columns(conn)? else {
        return Ok(ListVersionsResult::default());
    };
    let has = |name: &str| columns.iter().any(|column| column == name);
    let title = if has("title") {
        "COALESCE(title, '')"
    } else {
        "''"
    };
    let sections = if has("sections") {
        "COALESCE(sections, '[]')"
    } else {
        "'[]'"
    };
    let created_at = if has("created_at") {
        "COALESCE(created_at, '')"
    } else {
        "''"
    };

    let sql = format!(
        "SELECT COALESCE(id, ''), COALESCE(draft_id, ''), COALESCE(label, ''), \
         {title}, {sections}, {created_at} \
         FROM draft_versions WHERE draft_id = ?1 \
         ORDER BY {created_at} DESC, id ASC LIMIT {MAX_LISTED_VERSIONS}"
    );
    let fallback_title = draft.title;
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query draft versions: {err}")))?;
    let rows = stmt
        .query_map([draft_id], |row| {
            let raw_sections: String = row.get(4)?;
            let sections = parse_sections(&raw_sections);
            let title: String = row.get(3)?;
            Ok(DraftVersionSummary {
                id: row.get(0)?,
                draft_id: row.get(1)?,
                label: row.get(2)?,
                title: if title.trim().is_empty() {
                    fallback_title.clone()
                } else {
                    title
                },
                word_count: sections.iter().map(|section| section.word_count).sum(),
                created_at: row.get(5)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query draft versions: {err}")))?;
    let versions = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read draft version row: {err}")))?;
    Ok(ListVersionsResult { versions })
}

/// Store the draft's current title, sections, LaTeX source and template id.
///
/// The draft must already exist. Snapshotting does not change the draft itself and does
/// not create a version automatically after a restore; clients decide when to snapshot.
pub fn snapshot(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    label: &str,
) -> Result<SnapshotResult, CoreError> {
    let draft =
        get_draft(conn, project_id, Some(draft_id))?.ok_or_else(|| not_found_draft(draft_id))?;
    ensure_versions_schema(conn)?;

    let id = uuid::Uuid::new_v4().to_string();
    let created_at = now_iso8601();
    let sections_json = serde_json::to_string(&draft.sections)
        .map_err(|err| CoreError::internal(format!("cannot encode draft sections: {err}")))?;
    let word_count = draft
        .sections
        .iter()
        .map(|section| section.word_count)
        .sum();

    conn.execute(
        "INSERT INTO draft_versions \
         (id, draft_id, label, title, sections, latex_source, template_id, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            draft.id,
            label,
            draft.title,
            sections_json,
            draft.latex_source,
            draft.template_id,
            created_at,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert draft version: {err}")))?;

    Ok(SnapshotResult {
        version: DraftVersionSummary {
            id,
            draft_id: draft.id,
            label: label.to_string(),
            title: draft.title,
            word_count,
            created_at,
        },
    })
}

/// Restore one snapshot into the draft. History is not deleted or truncated.
///
/// The version must belong to `draft_id`; a version owned by another draft is
/// `not_found`, not a cross-draft restore. `created_at` of the draft is preserved and
/// legacy desktop-only columns (`template_name`, `template_plan`, `longform`) are untouched.
pub fn restore(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    version_id: &str,
) -> Result<RestoreResult, CoreError> {
    let draft =
        get_draft(conn, project_id, Some(draft_id))?.ok_or_else(|| not_found_draft(draft_id))?;
    let Some(columns) = readable_columns(conn)? else {
        return Err(not_found_version(version_id));
    };
    let has = |name: &str| columns.iter().any(|column| column == name);
    let title = if has("title") {
        "COALESCE(title, '')"
    } else {
        "''"
    };
    let sections = if has("sections") {
        "COALESCE(sections, '[]')"
    } else {
        "'[]'"
    };
    let latex_source = if has("latex_source") {
        "COALESCE(latex_source, '')"
    } else {
        "''"
    };
    let template_id = if has("template_id") {
        "NULLIF(COALESCE(template_id, ''), '')"
    } else {
        "NULL"
    };

    let sql = format!(
        "SELECT {title}, {sections}, {latex_source}, {template_id} \
         FROM draft_versions WHERE id = ?1 AND draft_id = ?2"
    );
    let row = conn
        .query_row(&sql, params![version_id, draft_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read draft version: {err}")))?;
    let Some((stored_title, raw_sections, latex_source, template_id)) = row else {
        return Err(not_found_version(version_id));
    };

    let title = if stored_title.trim().is_empty() {
        draft.title
    } else {
        stored_title
    };
    let sections = parse_sections(&raw_sections);
    let sections_json = serde_json::to_string(&sections)
        .map_err(|err| CoreError::internal(format!("cannot encode draft sections: {err}")))?;
    let now = now_iso8601();

    // Restore is a write path, so it may add missing native columns to a legacy
    // `drafts` table. It never drops or rewrites existing legacy desktop columns.
    drafts::ensure_drafts_schema(conn)?;
    let changed = conn
        .execute(
            "UPDATE drafts SET title = ?2, sections = ?3, latex_source = ?4, \
             template_id = ?5, updated_at = ?6 WHERE id = ?1 AND project_id = ?7",
            params![
                draft_id,
                title,
                sections_json,
                latex_source,
                template_id,
                now,
                project_id,
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot restore draft version: {err}")))?;
    if changed == 0 {
        return Err(not_found_draft(draft_id));
    }

    let restored = get_draft(conn, project_id, Some(draft_id))?.ok_or_else(|| {
        CoreError::internal("draft was restored but could not be read back".to_string())
    })?;
    Ok(RestoreResult { draft: restored })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_label_is_used_for_blank_or_missing_values() {
        let (_, _, label) = validate_snapshot(SnapshotParams {
            project_id: "p1".to_string(),
            draft_id: "d1".to_string(),
            label: Some("   ".to_string()),
        })
        .expect("valid");
        assert_eq!(label, DEFAULT_VERSION_LABEL);

        let (_, _, label) = validate_snapshot(SnapshotParams {
            project_id: "p1".to_string(),
            draft_id: "d1".to_string(),
            label: None,
        })
        .expect("valid");
        assert_eq!(label, DEFAULT_VERSION_LABEL);
    }

    #[test]
    fn label_and_ids_are_trimmed_and_bounded() {
        let (_, _, label) = validate_snapshot(SnapshotParams {
            project_id: " p1 ".to_string(),
            draft_id: " d1 ".to_string(),
            label: Some(" before editing ".to_string()),
        })
        .expect("valid");
        assert_eq!(label, "before editing");

        let long = "x".repeat(MAX_VERSION_LABEL_CHARS + 1);
        assert_eq!(
            validate_snapshot(SnapshotParams {
                project_id: "p1".to_string(),
                draft_id: "d1".to_string(),
                label: Some(long),
            })
            .unwrap_err()
            .code()
            .as_str(),
            "invalid_params"
        );
    }
}

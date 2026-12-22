//! SQLite storage for the native core.
//!
//! The core owns the local database. Phase 1 only needs the `projects` table, but the
//! table definition mirrors the legacy desktop schema (`src/main/db.ts`) so the reference app
//! can still read a database that the native core touched. Migrations are strictly
//! additive: existing columns, rows and foreign keys are never dropped or rewritten.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::CoreError;
use crate::model::{CreateProjectParams, ProjectSummary, ResearchType, Stage};

/// How long a write waits for the legacy desktop app (or another native client) to release
/// the database lock before reporting `storage_error`.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Minimal compatible schema. Every default matches `src/main/db.ts`.
const CREATE_PROJECTS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS projects (\n\
    id TEXT PRIMARY KEY,\n\
    title TEXT NOT NULL,\n\
    field TEXT NOT NULL DEFAULT '',\n\
    question TEXT NOT NULL DEFAULT '',\n\
    summary TEXT NOT NULL DEFAULT '',\n\
    stage TEXT NOT NULL DEFAULT 'question',\n\
    research_type TEXT NOT NULL DEFAULT 'empirical',\n\
    skipped_stages TEXT NOT NULL DEFAULT '[]',\n\
    file_path TEXT,\n\
    color TEXT NOT NULL DEFAULT '#244D40',\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    archived INTEGER NOT NULL DEFAULT 0\n\
);";

/// Columns added by `SciArkDB.migrate()` over time. The native core adds the same
/// columns, with the same defaults, when it encounters an older projects table.
const PROJECTS_ACTIVE_ORDER_INDEX: &str =
    "CREATE INDEX IF NOT EXISTS idx_sciark_projects_active_updated ON projects(archived, updated_at DESC, id DESC);";

const ADDITIVE_COLUMNS: &[(&str, &str)] = &[
    ("field", "TEXT NOT NULL DEFAULT ''"),
    ("question", "TEXT NOT NULL DEFAULT ''"),
    ("summary", "TEXT NOT NULL DEFAULT ''"),
    ("stage", "TEXT NOT NULL DEFAULT 'question'"),
    ("research_type", "TEXT NOT NULL DEFAULT 'empirical'"),
    ("skipped_stages", "TEXT NOT NULL DEFAULT '[]'"),
    ("file_path", "TEXT"),
    ("color", "TEXT NOT NULL DEFAULT '#244D40'"),
    ("created_at", "TEXT NOT NULL DEFAULT ''"),
    ("updated_at", "TEXT NOT NULL DEFAULT ''"),
    ("archived", "INTEGER NOT NULL DEFAULT 0"),
];

/// Columns the core cannot synthesise. A `projects` table without these is not a
/// SciArk database; the core reports `storage_error` instead of rebuilding it.
const REQUIRED_COLUMNS: &[&str] = &["id", "title"];

/// Largest accepted length (characters) for a user-chosen project workspace directory.
pub const MAX_WORKSPACE_DIR_CHARS: usize = 1000;

/// Validate the optional `workspaceDir` supplied to `projects.create`.
///
/// Empty/blank means "not supplied" (`None`, which resolves to `<dataDir>/projects/<id>`).
/// Otherwise the value must be an absolute path (any platform's absolute form is accepted
/// as written) without NUL characters and at most [`MAX_WORKSPACE_DIR_CHARS`] characters.
/// The directory itself is created on disk by [`Store::ensure_workspace_dir`] after the row
/// is committed; a failure to create it never loses the database row.
pub fn validate_workspace_dir(raw: Option<&str>) -> Result<Option<String>, CoreError> {
    let value = raw.map(str::trim).unwrap_or("");
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > MAX_WORKSPACE_DIR_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.workspaceDir must be at most {MAX_WORKSPACE_DIR_CHARS} characters"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(CoreError::invalid_params(
            "params.workspaceDir must not contain control characters",
        ));
    }
    let bytes = value.as_bytes();
    let drive_absolute = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\');
    let unc_absolute = value.starts_with("\\\\");
    if !(value.starts_with('/') || drive_absolute || unc_absolute) {
        return Err(CoreError::invalid_params(
            "params.workspaceDir must be an absolute directory path",
        ));
    }
    Ok(Some(value.to_string()))
}

/// Resolve the project workspace directory shown to clients.
///
/// - An explicit `workspaceDir` recorded in `file_path` (directory) is returned as-is.
/// - A legacy `.sciarkproj` file path resolves to its parent directory.
/// - Otherwise `<dataDir>/projects/<id>`.
pub fn project_workspace_dir(data_dir: &Path, project_id: &str, recorded: Option<&str>) -> String {
    let recorded = recorded.map(str::trim).filter(|value| !value.is_empty());
    if let Some(value) = recorded {
        let path = Path::new(value);
        if path.is_dir() {
            return value.to_string();
        }
        if path.extension().is_some() {
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                return parent.to_string_lossy().into_owned();
            }
        }
        return value.to_string();
    }
    let data_dir = if data_dir.is_absolute() {
        data_dir.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(data_dir))
            .unwrap_or_else(|_| data_dir.to_path_buf())
    };
    data_dir
        .join("projects")
        .join(project_id)
        .to_string_lossy()
        .into_owned()
}

/// Create the project workspace directory (best effort). A failure is reported separately
/// from the already-committed database row so the client can show the real path/error.
pub fn ensure_workspace_dir(path: &str) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|err| format!("cannot create workspaceDir '{path}': {err}"))
}

const SELECT_COLUMNS: &str = "SELECT id, title, COALESCE(field, ''), COALESCE(question, ''), \
     COALESCE(summary, ''), COALESCE(stage, 'question'), \
     COALESCE(research_type, 'empirical'), file_path, COALESCE(updated_at, '') \
     FROM projects";

/// Handle to the SQLite file. A fresh connection is opened per call so the FFI surface
/// stays free of global mutable state and is safe to call from multiple threads.
#[derive(Debug, Clone)]
pub struct Store {
    db_path: PathBuf,
}

impl Store {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// Open the database, creating the parent directory and the file if needed.
    pub fn connection(&self) -> Result<Connection, CoreError> {
        if let Some(parent) = self.db_path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent).map_err(|err| {
                    CoreError::storage(format!(
                        "cannot create database directory '{}': {err}",
                        parent.display()
                    ))
                })?;
            }
        }
        let conn = Connection::open(&self.db_path).map_err(|err| {
            CoreError::storage(format!(
                "cannot open database '{}': {err}",
                self.db_path.display()
            ))
        })?;
        conn.busy_timeout(BUSY_TIMEOUT)
            .map_err(|err| CoreError::storage(format!("cannot set busy timeout: {err}")))?;
        // Per-connection pragma only; journal mode is left exactly as the legacy desktop
        // app configured it.
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|err| CoreError::storage(format!("cannot enable foreign keys: {err}")))?;
        Ok(conn)
    }

    /// Create the projects table when absent and add missing columns when present.
    /// Idempotent and safe against databases written by older app versions.
    pub fn ensure_schema(&self, conn: &Connection) -> Result<(), CoreError> {
        conn.execute_batch(CREATE_PROJECTS_TABLE)
            .map_err(|err| CoreError::storage(format!("cannot create projects table: {err}")))?;

        let columns = table_columns(conn, "projects")?;
        let missing_required: Vec<&str> = REQUIRED_COLUMNS
            .iter()
            .copied()
            .filter(|required| !columns.iter().any(|column| column == required))
            .collect();
        if !missing_required.is_empty() {
            return Err(CoreError::storage(format!(
                "existing projects table is missing required column(s): {}",
                missing_required.join(", ")
            )));
        }

        for (name, ddl) in ADDITIVE_COLUMNS {
            if !columns.iter().any(|column| column == name) {
                conn.execute(&format!("ALTER TABLE projects ADD COLUMN {name} {ddl}"), [])
                    .map_err(|err| {
                        CoreError::storage(format!("cannot add column '{name}' to projects: {err}"))
                    })?;
            }
        }
        conn.execute_batch(PROJECTS_ACTIVE_ORDER_INDEX)
            .map_err(|err| {
                CoreError::storage(format!("cannot create projects order index: {err}"))
            })?;
        Ok(())
    }

    /// Active projects, newest first — same ordering as `listProjects()` in the
    /// legacy desktop reference app.
    pub fn list_projects(&self, conn: &Connection) -> Result<Vec<ProjectSummary>, CoreError> {
        let sql = format!(
            "{SELECT_COLUMNS} WHERE COALESCE(archived, 0) = 0 \
             ORDER BY COALESCE(updated_at, '') DESC, id DESC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|err| CoreError::storage(format!("cannot query projects: {err}")))?;
        let rows = stmt
            .query_map([], map_project)
            .map_err(|err| CoreError::storage(format!("cannot query projects: {err}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read projects: {err}")))
    }

    /// Open a project by id. Archived projects stay openable (they are only hidden
    /// from the recent list), matching `getProject()` in the legacy desktop app.
    pub fn get_project(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<Option<ProjectSummary>, CoreError> {
        let sql = format!("{SELECT_COLUMNS} WHERE id = ?1");
        conn.query_row(&sql, params![id], map_project)
            .optional()
            .map_err(|err| CoreError::storage(format!("cannot read project: {err}")))
    }

    /// Insert a project with the same defaults the legacy desktop `createProject()` uses.
    pub fn create_project(
        &self,
        conn: &Connection,
        params: CreateProjectParams,
    ) -> Result<ProjectSummary, CoreError> {
        let question = params.question.trim().to_string();
        let title = {
            let trimmed = params.title.trim();
            if trimmed.is_empty() {
                // Matches `input.title.trim() || '未命名研究'` in src/main/db.ts.
                "未命名研究".to_string()
            } else {
                trimmed.to_string()
            }
        };
        let research_type = params.research_type.unwrap_or_default();
        let stage = params.stage.unwrap_or(if question.is_empty() {
            Stage::Question
        } else {
            Stage::Literature
        });
        let skipped_stages = research_type.default_skipped_stages();
        let skipped_json = serde_json::to_string(
            &skipped_stages
                .iter()
                .map(|stage| stage.as_str())
                .collect::<Vec<_>>(),
        )
        .map_err(|err| CoreError::internal(format!("cannot encode skipped stages: {err}")))?;

        let id = uuid::Uuid::new_v4().to_string();
        let now = now_iso8601();

        let workspace_dir = validate_workspace_dir(params.workspace_dir.as_deref())?;
        if let Some(directory) = workspace_dir.as_deref() {
            ensure_workspace_dir(directory).map_err(CoreError::storage)?;
        }
        conn.execute(
            "INSERT INTO projects \
             (id, title, field, question, summary, stage, research_type, skipped_stages, \
              file_path, color, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '#244D40', ?10, ?10)",
            params![
                id,
                title,
                params.field.trim(),
                question,
                params.summary.trim(),
                stage.as_str(),
                research_type.as_str(),
                skipped_json,
                workspace_dir,
                now,
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot insert project: {err}")))?;

        Ok(ProjectSummary {
            id,
            title,
            field: params.field.trim().to_string(),
            question,
            summary: params.summary.trim().to_string(),
            research_type,
            stage,
            file_path: workspace_dir.clone(),
            workspace_dir,
            updated_at: now,
        })
    }
}

fn map_project(row: &Row<'_>) -> rusqlite::Result<ProjectSummary> {
    let stage: String = row.get(5)?;
    let research_type: String = row.get(6)?;
    Ok(ProjectSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        field: row.get(2)?,
        question: row.get(3)?,
        summary: row.get(4)?,
        stage: Stage::from_db(&stage),
        research_type: ResearchType::from_db(&research_type),
        file_path: row.get(7)?,
        workspace_dir: None,
        updated_at: row.get(8)?,
    })
}

pub(crate) fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, CoreError> {
    // `table` is a compile-time constant from this module; no caller input is interpolated.
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|err| CoreError::storage(format!("cannot inspect schema: {err}")))?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| CoreError::storage(format!("cannot inspect schema: {err}")))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot inspect schema: {err}")))?;
    Ok(columns)
}

/// ISO-8601 UTC with millisecond precision, identical to `new Date().toISOString()`.
pub fn now_iso8601() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_is_iso8601_with_millis() {
        let stamp = now_iso8601();
        assert!(stamp.ends_with('Z'), "{stamp}");
        assert_eq!(stamp.len(), 24, "{stamp}");
        assert_eq!(&stamp[4..5], "-");
        assert_eq!(&stamp[10..11], "T");
    }
}

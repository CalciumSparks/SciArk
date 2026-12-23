//! Phase 2 knowledge archive: notes, glossary terms and explain history.
//!
//! Notes are markdown/snippet/archive records per project with optional file
//! attachments and links to evidence cards, materials and papers. Glossary terms are
//! project-scoped definitions with aliases, and explain history records AI/reader
//! explanations for passages and sentences.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::ingest::{
    mime_for_extension, remove_owned_file, sha256_bytes, validate_project_id, MAX_MATERIAL_BYTES,
    MAX_NOTE_BODY_CHARS,
};
use crate::paths::display_path;
use crate::store::now_iso8601;

const NOTE_KINDS: &[&str] = &["note", "screenshot", "archive"];
const TARGET_TYPES: &[&str] = &["evidence", "material", "paper"];
const EXPLAIN_KINDS: &[&str] = &["sentence", "term", "formula", "figure", "table"];
const MAX_NOTE_TITLE_CHARS: usize = 200;
const MAX_NOTE_FOLDER_CHARS: usize = 120;
const MAX_FILENAME_CHARS: usize = 200;
const MAX_QUERY_CHARS: usize = 200;
const MAX_TERM_CHARS: usize = 120;
const MAX_DEFINITION_CHARS: usize = 2000;
const MAX_ALIASES: usize = 10;
const MAX_EXPLAIN_SENTENCE_CHARS: usize = 1200;
const MAX_EXPLAIN_CONTEXT_CHARS: usize = 1600;
const MAX_EXPLAIN_BACKGROUND_CHARS: usize = 300;
const MAX_EXPLAIN_ANSWER_CHARS: usize = 20_000;
const MAX_MODEL_ID_CHARS: usize = 160;
const MAX_SOURCE_ID_CHARS: usize = 80;

fn table_exists(conn: &Connection, name: &str) -> Result<bool, CoreError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .map_err(|err| CoreError::storage(format!("cannot inspect sqlite schema: {err}")))
}

fn trim_opt(value: Option<&str>) -> &str {
    value.map(str::trim).unwrap_or("")
}

fn normalize_note_tags(tags: Option<&[String]>) -> Result<Vec<String>, CoreError> {
    let mut result = Vec::new();
    if let Some(tags) = tags {
        if tags.len() > 20 {
            return Err(CoreError::invalid_params(
                "tags may contain at most 20 entries",
            ));
        }
        for tag in tags {
            let tag = tag.trim();
            if tag.is_empty() {
                continue;
            }
            if tag.chars().count() > 60 {
                return Err(CoreError::invalid_params(
                    "each tag must be at most 60 characters",
                ));
            }
            if !result.iter().any(|existing: &String| existing == tag) {
                result.push(tag.to_string());
            }
        }
    }
    Ok(result)
}

fn exists_in_project(
    conn: &Connection,
    table: &str,
    project_id: &str,
    id: &str,
) -> Result<bool, CoreError> {
    if !table_exists(conn, table)? {
        return Ok(false);
    }
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1 AND project_id=?2)");
    conn.query_row(&sql, params![id, project_id], |row| row.get::<_, i64>(0))
        .map(|value| value != 0)
        .map_err(|err| CoreError::storage(format!("cannot check {table}: {err}")))
}

fn base_file_name(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let name = Path::new(raw)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .unwrap_or(raw);
    if name.is_empty() || name == "." || name == ".." {
        None
    } else {
        Some(name.to_string())
    }
}

fn extension_for_copy(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|ext| {
            !ext.is_empty() && ext.len() <= 10 && ext.chars().all(|ch| ch.is_ascii_alphanumeric())
        })
        .map(|ext| format!(".{ext}"))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Notes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NoteLink {
    pub target_type: String,
    pub target_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub folder: String,
    pub paper_id: String,
    pub evidence_card_id: String,
    pub file_name: String,
    pub stored_path: String,
    pub sha256: String,
    pub bytes: i64,
    pub mime: String,
    pub tags: Vec<String>,
    pub links: Vec<NoteLink>,
    pub created_at: String,
    pub updated_at: String,
}

const NOTE_COLUMNS: &str =
    "id, project_id, kind, title, body, folder, paper_id, evidence_card_id, \
     file_name, stored_path, sha256, bytes, mime, tags_json, created_at, updated_at";

fn note_from_row_without_links(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    let tags_json: String = row.get(13)?;
    Ok(Note {
        id: row.get(0)?,
        project_id: row.get(1)?,
        kind: row.get(2)?,
        title: row.get(3)?,
        body: row.get(4)?,
        folder: row.get(5)?,
        paper_id: row.get(6)?,
        evidence_card_id: row.get(7)?,
        file_name: row.get(8)?,
        stored_path: row.get(9)?,
        sha256: row.get(10)?,
        bytes: row.get(11)?,
        mime: row.get(12)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        links: Vec::new(),
        created_at: row.get(14)?,
        updated_at: row.get(15)?,
    })
}

fn load_note_links(
    conn: &Connection,
    project_id: &str,
    note_id: &str,
) -> Result<Vec<NoteLink>, CoreError> {
    let mut stmt = conn
        .prepare(
            "SELECT target_type, target_id FROM note_links WHERE project_id=?1 AND note_id=?2 \
             ORDER BY target_type ASC, target_id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot read note links: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, note_id], |row| {
            Ok(NoteLink {
                target_type: row.get(0)?,
                target_id: row.get(1)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot read note links: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read note link row: {err}")))
}

fn load_note(conn: &Connection, project_id: &str, id: &str) -> Result<Option<Note>, CoreError> {
    let mut note = conn
        .query_row(
            &format!("SELECT {NOTE_COLUMNS} FROM notes WHERE project_id=?1 AND id=?2"),
            params![project_id, id],
            note_from_row_without_links,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read note: {err}")))?;
    if let Some(note) = note.as_mut() {
        note.links = load_note_links(conn, project_id, &note.id)?;
    }
    Ok(note)
}

fn require_note(conn: &Connection, project_id: &str, id: &str) -> Result<Note, CoreError> {
    let id = id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    load_note(conn, project_id, id)?
        .ok_or_else(|| CoreError::not_found(format!("note not found in this project: {id}")))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNoteParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub evidence_card_id: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub mime: Option<String>,
}

fn copy_note_attachment(
    source: &Path,
    project_dir: &Path,
    note_id: &str,
) -> Result<(PathBuf, String), CoreError> {
    let extension = extension_for_copy(source);
    let directory = project_dir.join("materials").join("notes");
    fs::create_dir_all(&directory)
        .map_err(|err| CoreError::storage(format!("cannot create notes directory: {err}")))?;
    let destination = directory.join(format!("{note_id}{extension}"));
    let temporary = directory.join(format!("{note_id}{extension}.tmp"));
    let result = (|| {
        fs::copy(source, &temporary)
            .map_err(|err| CoreError::storage(format!("cannot copy note attachment: {err}")))?;
        fs::rename(&temporary, &destination)
            .map_err(|err| CoreError::storage(format!("cannot store note attachment: {err}")))?;
        Ok((destination.clone(), display_path(&destination)))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&destination);
    }
    result
}

/// `notes.create`.
pub fn create_note(
    conn: &Connection,
    project_dir: &Path,
    params: CreateNoteParams,
) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("note")
        .to_string();
    if !NOTE_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(
            "params.kind must be note, screenshot or archive",
        ));
    }
    let title = params.title.trim().to_string();
    if title.is_empty() || title.chars().count() > MAX_NOTE_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.title must be 1..={MAX_NOTE_TITLE_CHARS} characters"
        )));
    }
    let body = trim_opt(params.body.as_deref()).to_string();
    if body.chars().count() > MAX_NOTE_BODY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.body must be at most {MAX_NOTE_BODY_CHARS} characters"
        )));
    }
    let folder = trim_opt(params.folder.as_deref()).to_string();
    if folder.chars().count() > MAX_NOTE_FOLDER_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.folder must be at most {MAX_NOTE_FOLDER_CHARS} characters"
        )));
    }
    let tags = normalize_note_tags(params.tags.as_deref())?;
    let paper_id = trim_opt(params.paper_id.as_deref()).to_string();
    if !paper_id.is_empty() && !exists_in_project(conn, "papers", &project_id, &paper_id)? {
        return Err(CoreError::not_found(format!(
            "paper not found in this project: {paper_id}"
        )));
    }
    let evidence_card_id = trim_opt(params.evidence_card_id.as_deref()).to_string();
    if !evidence_card_id.is_empty()
        && !exists_in_project(conn, "evidence_cards", &project_id, &evidence_card_id)?
    {
        return Err(CoreError::not_found(format!(
            "evidence card not found in this project: {evidence_card_id}"
        )));
    }

    let note_id = uuid::Uuid::new_v4().to_string();
    let source_path_raw = trim_opt(params.source_path.as_deref());
    let provided_file_name = trim_opt(params.file_name.as_deref());
    if provided_file_name.chars().count() > MAX_FILENAME_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.fileName must be at most {MAX_FILENAME_CHARS} characters"
        )));
    }
    let mut file_name = provided_file_name
        .split(['/', '\\'])
        .next_back()
        .unwrap_or("")
        .trim()
        .to_string();
    let mut stored_path = String::new();
    let mut sha256 = String::new();
    let mut bytes = 0i64;
    let mut mime = trim_opt(params.mime.as_deref()).to_string();
    if !mime.is_empty() && mime.chars().count() > 120 {
        return Err(CoreError::invalid_params(
            "params.mime must be at most 120 characters",
        ));
    }
    if !source_path_raw.is_empty() {
        let source = PathBuf::from(source_path_raw);
        let metadata = fs::metadata(&source).map_err(|err| {
            CoreError::invalid_params(format!("params.sourcePath must be a readable file: {err}"))
        })?;
        if !metadata.is_file() {
            return Err(CoreError::invalid_params(
                "params.sourcePath must point to a regular file",
            ));
        }
        if metadata.len() > MAX_MATERIAL_BYTES as u64 {
            return Err(CoreError::invalid_params(format!(
                "params.sourcePath exceeds the {} MiB limit",
                MAX_MATERIAL_BYTES / (1024 * 1024)
            )));
        }
        let content = fs::read(&source).map_err(|err| {
            CoreError::invalid_params(format!("params.sourcePath must be a readable file: {err}"))
        })?;
        if content.len() > MAX_MATERIAL_BYTES {
            return Err(CoreError::invalid_params(format!(
                "params.sourcePath exceeds the {} MiB limit",
                MAX_MATERIAL_BYTES / (1024 * 1024)
            )));
        }
        bytes = content.len() as i64;
        sha256 = sha256_bytes(&content);
        let (_, display) = copy_note_attachment(&source, project_dir, &note_id)?;
        stored_path = display;
        if file_name.is_empty() {
            file_name = base_file_name(&source.to_string_lossy()).unwrap_or_default();
            file_name = file_name.chars().take(MAX_FILENAME_CHARS).collect();
        }
        if mime.is_empty() {
            let ext = source
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            mime = mime_for_extension(ext).to_string();
        }
    }

    let now = now_iso8601();
    let tags_json = serde_json::to_string(&tags)
        .map_err(|err| CoreError::internal(format!("cannot encode tags: {err}")))?;
    conn.execute(
        "INSERT INTO notes(id, project_id, kind, title, body, folder, paper_id, evidence_card_id, \
         file_name, stored_path, sha256, bytes, mime, tags_json, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)",
        params![
            note_id,
            project_id,
            kind,
            title,
            body,
            folder,
            paper_id,
            evidence_card_id,
            file_name,
            stored_path,
            sha256,
            bytes,
            mime,
            tags_json,
            now,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert note: {err}")))?;
    if !evidence_card_id.is_empty() {
        conn.execute(
            "INSERT OR IGNORE INTO note_links(id, project_id, note_id, target_type, target_id, created_at) \
             VALUES (?1, ?2, ?3, 'evidence', ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                project_id,
                note_id,
                evidence_card_id,
                now
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot link note evidence: {err}")))?;
    }
    let note = require_note(conn, &project_id, &note_id)?;
    Ok(json!({ "note": note }))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNoteParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

/// `notes.update`.
pub fn update_note(conn: &Connection, params: UpdateNoteParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let note = require_note(conn, &project_id, &params.id)?;
    let title = match params.title {
        Some(title) => {
            let title = title.trim().to_string();
            if title.is_empty() || title.chars().count() > MAX_NOTE_TITLE_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.title must be 1..={MAX_NOTE_TITLE_CHARS} characters"
                )));
            }
            title
        }
        None => note.title,
    };
    let body = match params.body {
        Some(body) => {
            let body = body.trim().to_string();
            if body.chars().count() > MAX_NOTE_BODY_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.body must be at most {MAX_NOTE_BODY_CHARS} characters"
                )));
            }
            body
        }
        None => note.body,
    };
    let folder = match params.folder {
        Some(folder) => {
            let folder = folder.trim().to_string();
            if folder.chars().count() > MAX_NOTE_FOLDER_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "params.folder must be at most {MAX_NOTE_FOLDER_CHARS} characters"
                )));
            }
            folder
        }
        None => note.folder,
    };
    let tags = match params.tags {
        Some(tags) => normalize_note_tags(Some(&tags))?,
        None => note.tags,
    };
    let tags_json = serde_json::to_string(&tags)
        .map_err(|err| CoreError::internal(format!("cannot encode tags: {err}")))?;
    conn.execute(
        "UPDATE notes SET title=?3, body=?4, folder=?5, tags_json=?6, updated_at=?7 \
         WHERE project_id=?1 AND id=?2",
        params![
            project_id,
            note.id,
            title,
            body,
            folder,
            tags_json,
            now_iso8601()
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot update note: {err}")))?;
    let note = require_note(conn, &project_id, &params.id)?;
    Ok(json!({ "note": note }))
}

/// `notes.delete`.
pub fn delete_note(
    conn: &Connection,
    data_dir: &Path,
    project_dir: &Path,
    params: NoteIdParams,
) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let note = require_note(conn, &project_id, &params.id)?;
    conn.execute(
        "DELETE FROM note_links WHERE project_id=?1 AND note_id=?2",
        params![project_id, note.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete note links: {err}")))?;
    conn.execute(
        "DELETE FROM notes WHERE project_id=?1 AND id=?2",
        params![project_id, note.id],
    )
    .map_err(|err| CoreError::storage(format!("cannot delete note: {err}")))?;
    // Only attachments under the project's own materials directory are removed.
    remove_owned_file(&note.stored_path, project_dir, data_dir);
    Ok(json!({ "deleted": true }))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteIdParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub id: String,
}

/// `notes.get`.
pub fn get_note(conn: &Connection, params: NoteIdParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let note = require_note(conn, &project_id, &params.id)?;
    Ok(json!({ "note": note }))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListNotesParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub evidence_card_id: Option<String>,
    #[serde(default)]
    pub target_type: Option<String>,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `notes.list`.
pub fn list_notes(conn: &Connection, params: ListNotesParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    // An explicit empty folder filters ungrouped notes; omitted means no folder filter.
    let folder = params.folder.as_deref().map(str::trim);
    let paper_id = params
        .paper_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let evidence_card_id = params
        .evidence_card_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let target_type = params
        .target_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let target_id = params
        .target_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if target_type.is_some() != target_id.is_some() {
        return Err(CoreError::invalid_params(
            "params.targetType and params.targetId must be provided together",
        ));
    }
    let query = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(query) = query {
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.query must be at most {MAX_QUERY_CHARS} characters"
            )));
        }
    }
    let limit = params.limit.unwrap_or(100).clamp(1, 200);
    let mut sql = format!(
        "SELECT {NOTE_COLUMNS} FROM notes n WHERE n.project_id=?1 \
         AND (?2 IS NULL OR n.kind=?2) AND (?3 IS NULL OR n.folder=?3) \
         AND (?4 IS NULL OR n.paper_id=?4) AND (?5 IS NULL OR n.evidence_card_id=?5)"
    );
    if target_type.is_some() {
        sql.push_str(
            " AND EXISTS(SELECT 1 FROM note_links l WHERE l.project_id=n.project_id \
             AND l.note_id=n.id AND l.target_type=?6 AND l.target_id=?7)",
        );
    }
    sql.push_str(" ORDER BY n.updated_at DESC, n.id DESC");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot list notes: {err}")))?;
    let mut notes: Vec<Note> = if target_type.is_some() {
        let rows = stmt
            .query_map(
                params![
                    project_id,
                    kind,
                    folder,
                    paper_id,
                    evidence_card_id,
                    target_type,
                    target_id
                ],
                note_from_row_without_links,
            )
            .map_err(|err| CoreError::storage(format!("cannot list notes: {err}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read note row: {err}")))?
    } else {
        let rows = stmt
            .query_map(
                params![project_id, kind, folder, paper_id, evidence_card_id],
                note_from_row_without_links,
            )
            .map_err(|err| CoreError::storage(format!("cannot list notes: {err}")))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read note row: {err}")))?
    };
    if let Some(query) = query {
        let needle = query.to_lowercase();
        notes.retain(|note| {
            note.title.to_lowercase().contains(&needle)
                || note.body.to_lowercase().contains(&needle)
                || note.folder.to_lowercase().contains(&needle)
                || note
                    .tags
                    .iter()
                    .any(|tag| tag.to_lowercase().contains(&needle))
        });
    }
    let mut result = Vec::with_capacity(notes.len().min(limit as usize));
    for mut note in notes.into_iter().take(limit as usize) {
        note.links = load_note_links(conn, &project_id, &note.id)?;
        result.push(note);
    }
    Ok(json!({ "notes": result }))
}

/// `notes.folders`: folder counts and kind breakdowns.
pub fn note_folders(conn: &Connection, params: ProjectParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let mut stmt = conn
        .prepare("SELECT COALESCE(folder, ''), COALESCE(kind, '') FROM notes WHERE project_id=?1")
        .map_err(|err| CoreError::storage(format!("cannot read note folders: {err}")))?;
    let rows = stmt
        .query_map([&project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| CoreError::storage(format!("cannot read note folders: {err}")))?;
    let mut folders: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i64>> =
        std::collections::BTreeMap::new();
    let mut total = 0i64;
    for row in rows {
        let (folder, kind) =
            row.map_err(|err| CoreError::storage(format!("cannot read note row: {err}")))?;
        total += 1;
        *folders.entry(folder).or_default().entry(kind).or_insert(0) += 1;
    }
    let folders_json: Vec<Value> = folders
        .into_iter()
        .map(|(folder, kinds)| {
            let count: i64 = kinds.values().sum();
            let kinds_json: Vec<Value> = kinds
                .into_iter()
                .map(|(kind, count)| json!({ "kind": kind, "count": count }))
                .collect();
            json!({ "folder": folder, "count": count, "kinds": kinds_json })
        })
        .collect();
    Ok(json!({ "folders": folders_json, "total": total }))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectParams {
    #[serde(default)]
    pub project_id: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteLinkParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub note_id: String,
    #[serde(default)]
    pub target_type: String,
    #[serde(default)]
    pub target_id: String,
}

fn validate_target(
    conn: &Connection,
    project_id: &str,
    target_type: &str,
    target_id: &str,
) -> Result<(), CoreError> {
    let target_type = target_type.trim();
    let target_id = target_id.trim();
    if !TARGET_TYPES.contains(&target_type) {
        return Err(CoreError::invalid_params(
            "params.targetType must be evidence, material or paper",
        ));
    }
    if target_id.is_empty() {
        return Err(CoreError::invalid_params("params.targetId is required"));
    }
    let (table, label) = match target_type {
        "evidence" => ("evidence_cards", "evidence card"),
        "material" => ("materials", "material"),
        _ => ("papers", "paper"),
    };
    if !exists_in_project(conn, table, project_id, target_id)? {
        return Err(CoreError::not_found(format!(
            "{label} not found in this project: {target_id}"
        )));
    }
    Ok(())
}

/// `notes.link`: idempotently link a note to an evidence card, material or paper.
pub fn link_note(conn: &Connection, params: NoteLinkParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let note = require_note(conn, &project_id, &params.note_id)?;
    validate_target(conn, &project_id, &params.target_type, &params.target_id)?;
    let target_type = params.target_type.trim();
    let target_id = params.target_id.trim();
    conn.execute(
        "INSERT OR IGNORE INTO note_links(id, project_id, note_id, target_type, target_id, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            uuid::Uuid::new_v4().to_string(),
            project_id,
            note.id,
            target_type,
            target_id,
            now_iso8601()
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot link note: {err}")))?;
    let note = require_note(conn, &project_id, &params.note_id)?;
    Ok(json!({ "note": note }))
}

/// `notes.unlink`: remove a note link; an absent link is not an error.
pub fn unlink_note(conn: &Connection, params: NoteLinkParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let note = require_note(conn, &project_id, &params.note_id)?;
    let target_type = params.target_type.trim();
    let target_id = params.target_id.trim();
    if !TARGET_TYPES.contains(&target_type) {
        return Err(CoreError::invalid_params(
            "params.targetType must be evidence, material or paper",
        ));
    }
    if target_id.is_empty() {
        return Err(CoreError::invalid_params("params.targetId is required"));
    }
    conn.execute(
        "DELETE FROM note_links WHERE project_id=?1 AND note_id=?2 AND target_type=?3 AND target_id=?4",
        params![project_id, note.id, target_type, target_id],
    )
    .map_err(|err| CoreError::storage(format!("cannot unlink note: {err}")))?;
    let note = require_note(conn, &project_id, &params.note_id)?;
    Ok(json!({ "note": note }))
}

// ---------------------------------------------------------------------------
// Glossary
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub id: String,
    pub project_id: String,
    pub term: String,
    pub definition: String,
    pub aliases: Vec<String>,
    pub source_paper_id: String,
    pub source_passage_id: String,
    pub created_at: String,
    pub updated_at: String,
}

const GLOSSARY_COLUMNS: &str = "id, project_id, term, definition, aliases_json, source_paper_id, \
     source_passage_id, created_at, updated_at";

fn glossary_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GlossaryTerm> {
    let aliases_json: String = row.get(4)?;
    Ok(GlossaryTerm {
        id: row.get(0)?,
        project_id: row.get(1)?,
        term: row.get(2)?,
        definition: row.get(3)?,
        aliases: serde_json::from_str(&aliases_json).unwrap_or_default(),
        source_paper_id: row.get(5)?,
        source_passage_id: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn normalize_term_key(term: &str) -> String {
    term.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn normalize_aliases(aliases: Option<&[String]>, term: &str) -> Result<Vec<String>, CoreError> {
    let mut result: Vec<String> = Vec::new();
    let Some(aliases) = aliases else {
        return Ok(result);
    };
    if aliases.len() > MAX_ALIASES {
        return Err(CoreError::invalid_params(format!(
            "aliases may contain at most {MAX_ALIASES} entries"
        )));
    }
    let term_lower = term.trim().to_lowercase();
    for alias in aliases {
        let alias = alias.trim().to_string();
        if alias.is_empty() {
            continue;
        }
        if alias.chars().count() > MAX_TERM_CHARS {
            return Err(CoreError::invalid_params(format!(
                "each alias must be at most {MAX_TERM_CHARS} characters"
            )));
        }
        let lower = alias.to_lowercase();
        if lower == term_lower
            || result
                .iter()
                .any(|existing| existing.to_lowercase() == lower)
        {
            continue;
        }
        result.push(alias);
    }
    Ok(result)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddGlossaryParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub term: String,
    #[serde(default)]
    pub definition: String,
    #[serde(default)]
    pub aliases: Option<Vec<String>>,
    #[serde(default)]
    pub source_paper_id: Option<String>,
    #[serde(default)]
    pub source_passage_id: Option<String>,
}

/// `glossary.add`: upsert by normalized term (created_at and id are preserved).
pub fn add_glossary_term(conn: &Connection, params: AddGlossaryParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let term = params.term.trim().to_string();
    if term.is_empty() || term.chars().count() > MAX_TERM_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.term must be 1..={MAX_TERM_CHARS} characters"
        )));
    }
    let definition = params.definition.trim().to_string();
    if definition.is_empty() || definition.chars().count() > MAX_DEFINITION_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.definition must be 1..={MAX_DEFINITION_CHARS} characters"
        )));
    }
    let aliases = normalize_aliases(params.aliases.as_deref(), &term)?;
    let source_paper_id = trim_opt(params.source_paper_id.as_deref()).to_string();
    if !source_paper_id.is_empty()
        && !exists_in_project(conn, "papers", &project_id, &source_paper_id)?
    {
        return Err(CoreError::not_found(format!(
            "paper not found in this project: {source_paper_id}"
        )));
    }
    let source_passage_id = trim_opt(params.source_passage_id.as_deref()).to_string();
    if !source_passage_id.is_empty()
        && !exists_in_project(conn, "passages", &project_id, &source_passage_id)?
    {
        return Err(CoreError::not_found(format!(
            "passage not found in this project: {source_passage_id}"
        )));
    }
    let normalized = normalize_term_key(&term);
    let aliases_json = serde_json::to_string(&aliases)
        .map_err(|err| CoreError::internal(format!("cannot encode aliases: {err}")))?;
    let now = now_iso8601();
    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM glossary_terms WHERE project_id=?1 AND normalized_term=?2",
            params![project_id, normalized],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read glossary term: {err}")))?;
    let id = match existing_id {
        Some(id) => {
            conn.execute(
                "UPDATE glossary_terms SET term=?3, definition=?4, aliases_json=?5, \
                 source_paper_id=?6, source_passage_id=?7, updated_at=?8 WHERE project_id=?1 AND id=?2",
                params![
                    project_id,
                    id,
                    term,
                    definition,
                    aliases_json,
                    source_paper_id,
                    source_passage_id,
                    now
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot update glossary term: {err}")))?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO glossary_terms(id, project_id, term, normalized_term, definition, \
                 aliases_json, source_paper_id, source_passage_id, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                params![
                    id,
                    project_id,
                    term,
                    normalized,
                    definition,
                    aliases_json,
                    source_paper_id,
                    source_passage_id,
                    now
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot insert glossary term: {err}")))?;
            id
        }
    };
    let term = load_glossary_term(conn, &project_id, &id)?
        .ok_or_else(|| CoreError::internal("glossary term disappeared after write".to_string()))?;
    Ok(json!({ "term": term }))
}

fn load_glossary_term(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<GlossaryTerm>, CoreError> {
    conn.query_row(
        &format!("SELECT {GLOSSARY_COLUMNS} FROM glossary_terms WHERE project_id=?1 AND id=?2"),
        params![project_id, id],
        glossary_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read glossary term: {err}")))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListGlossaryParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `glossary.list`.
pub fn list_glossary(conn: &Connection, params: ListGlossaryParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let query = params
        .query
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(query) = query {
        if query.chars().count() > MAX_TERM_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.query must be at most {MAX_TERM_CHARS} characters"
            )));
        }
    }
    let limit = params.limit.unwrap_or(100).clamp(1, 200);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {GLOSSARY_COLUMNS}, normalized_term FROM glossary_terms WHERE project_id=?1 \
             ORDER BY normalized_term ASC, id ASC"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list glossary terms: {err}")))?;
    let rows = stmt
        .query_map([&project_id], |row| {
            let term = glossary_from_row(row)?;
            let normalized: String = row.get(9)?;
            Ok((term, normalized))
        })
        .map_err(|err| CoreError::storage(format!("cannot list glossary terms: {err}")))?;
    let needle = query.map(str::to_lowercase);
    let mut terms = Vec::new();
    for row in rows {
        let (term, normalized) =
            row.map_err(|err| CoreError::storage(format!("cannot read glossary term: {err}")))?;
        if let Some(needle) = needle.as_deref() {
            let matches = term.term.to_lowercase().contains(needle)
                || normalized.contains(needle)
                || term.definition.to_lowercase().contains(needle)
                || term
                    .aliases
                    .iter()
                    .any(|alias| alias.to_lowercase().contains(needle));
            if !matches {
                continue;
            }
        }
        terms.push(term);
        if terms.len() >= limit as usize {
            break;
        }
    }
    Ok(json!({ "terms": terms }))
}

/// `glossary.delete`.
pub fn delete_glossary_term(conn: &Connection, params: NoteIdParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let changed = conn
        .execute(
            "DELETE FROM glossary_terms WHERE project_id=?1 AND id=?2",
            params![project_id, id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete glossary term: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found(format!(
            "glossary term not found in this project: {id}"
        )));
    }
    Ok(json!({ "deleted": true }))
}

// ---------------------------------------------------------------------------
// Explain history
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainEntry {
    pub id: String,
    pub project_id: String,
    pub paper_id: String,
    pub passage_id: String,
    pub source_type: String,
    pub source_id: String,
    pub sentence: String,
    pub kind: String,
    pub context: String,
    pub background: String,
    pub answer: String,
    pub model_id: String,
    pub verified: bool,
    pub created_at: String,
}

const EXPLAIN_COLUMNS: &str = "id, project_id, paper_id, passage_id, source_type, source_id, \
     sentence, kind, context, background, answer, model_id, verified, created_at";

fn explain_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExplainEntry> {
    Ok(ExplainEntry {
        id: row.get(0)?,
        project_id: row.get(1)?,
        paper_id: row.get(2)?,
        passage_id: row.get(3)?,
        source_type: row.get(4)?,
        source_id: row.get(5)?,
        sentence: row.get(6)?,
        kind: row.get(7)?,
        context: row.get(8)?,
        background: row.get(9)?,
        answer: row.get(10)?,
        model_id: row.get(11)?,
        verified: row.get::<_, i64>(12)? != 0,
        created_at: row.get(13)?,
    })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordExplainParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub sentence: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub answer: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub verified: bool,
}

/// `explain.record`.
pub fn record_explain(conn: &Connection, params: RecordExplainParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let sentence = params.sentence.trim().to_string();
    let sentence_chars = sentence.chars().count();
    if !(4..=MAX_EXPLAIN_SENTENCE_CHARS).contains(&sentence_chars) {
        return Err(CoreError::invalid_params(format!(
            "params.sentence must be 4..={MAX_EXPLAIN_SENTENCE_CHARS} characters"
        )));
    }
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("sentence")
        .to_string();
    if !EXPLAIN_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(
            "params.kind must be sentence, term, formula, figure or table",
        ));
    }
    let context = trim_opt(params.context.as_deref()).to_string();
    if context.chars().count() > MAX_EXPLAIN_CONTEXT_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.context must be at most {MAX_EXPLAIN_CONTEXT_CHARS} characters"
        )));
    }
    let background = trim_opt(params.background.as_deref()).to_string();
    if background.chars().count() > MAX_EXPLAIN_BACKGROUND_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.background must be at most {MAX_EXPLAIN_BACKGROUND_CHARS} characters"
        )));
    }
    let answer = params.answer.trim().to_string();
    if answer.is_empty() || answer.chars().count() > MAX_EXPLAIN_ANSWER_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.answer must be 1..={MAX_EXPLAIN_ANSWER_CHARS} characters"
        )));
    }
    let model_id = trim_opt(params.model_id.as_deref()).to_string();
    if model_id.chars().count() > MAX_MODEL_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.modelId must be at most {MAX_MODEL_ID_CHARS} characters"
        )));
    }
    let source_type = trim_opt(params.source_type.as_deref()).to_string();
    let source_id = trim_opt(params.source_id.as_deref()).to_string();
    if source_type.chars().count() > MAX_SOURCE_ID_CHARS
        || source_id.chars().count() > MAX_SOURCE_ID_CHARS
    {
        return Err(CoreError::invalid_params(format!(
            "params.sourceType and params.sourceId must be at most {MAX_SOURCE_ID_CHARS} characters"
        )));
    }
    let paper_id = trim_opt(params.paper_id.as_deref()).to_string();
    if !paper_id.is_empty() && !exists_in_project(conn, "papers", &project_id, &paper_id)? {
        return Err(CoreError::not_found(format!(
            "paper not found in this project: {paper_id}"
        )));
    }
    let passage_id = trim_opt(params.passage_id.as_deref()).to_string();
    if !passage_id.is_empty() && !exists_in_project(conn, "passages", &project_id, &passage_id)? {
        return Err(CoreError::not_found(format!(
            "passage not found in this project: {passage_id}"
        )));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_iso8601();
    conn.execute(
        "INSERT INTO explain_history(id, project_id, paper_id, passage_id, source_type, source_id, \
         sentence, kind, context, background, answer, model_id, verified, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            project_id,
            paper_id,
            passage_id,
            source_type,
            source_id,
            sentence,
            kind,
            context,
            background,
            answer,
            model_id,
            i64::from(params.verified),
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record explain history: {err}")))?;
    let entry = load_explain_entry(conn, &project_id, &id)?
        .ok_or_else(|| CoreError::internal("explain entry disappeared after insert".to_string()))?;
    Ok(json!({ "entry": entry }))
}

fn load_explain_entry(
    conn: &Connection,
    project_id: &str,
    id: &str,
) -> Result<Option<ExplainEntry>, CoreError> {
    conn.query_row(
        &format!("SELECT {EXPLAIN_COLUMNS} FROM explain_history WHERE project_id=?1 AND id=?2"),
        params![project_id, id],
        explain_from_row,
    )
    .optional()
    .map_err(|err| CoreError::storage(format!("cannot read explain history: {err}")))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplainHistoryParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `explain.history`.
pub fn explain_history(
    conn: &Connection,
    params: ExplainHistoryParams,
) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let passage_id = params
        .passage_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let paper_id = params
        .paper_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let kind = params
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let limit = params.limit.unwrap_or(50).clamp(1, 100);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {EXPLAIN_COLUMNS} FROM explain_history WHERE project_id=?1 \
             AND (?2 IS NULL OR passage_id=?2) AND (?3 IS NULL OR paper_id=?3) \
             AND (?4 IS NULL OR kind=?4) ORDER BY created_at DESC, rowid DESC LIMIT ?5"
        ))
        .map_err(|err| CoreError::storage(format!("cannot list explain history: {err}")))?;
    let rows = stmt
        .query_map(
            params![project_id, passage_id, paper_id, kind, limit],
            explain_from_row,
        )
        .map_err(|err| CoreError::storage(format!("cannot list explain history: {err}")))?;
    let entries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read explain row: {err}")))?;
    Ok(json!({ "entries": entries }))
}

/// `explain.get`.
pub fn get_explain(conn: &Connection, params: NoteIdParams) -> Result<Value, CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let entry = load_explain_entry(conn, &project_id, id)?.ok_or_else(|| {
        CoreError::not_found(format!("explain entry not found in this project: {id}"))
    })?;
    Ok(json!({ "entry": entry }))
}

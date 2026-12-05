//! Native `drafts` storage for `drafts.list`, `drafts.get` and `drafts.save`.
//!
//! The table is additive: it is created on the first save and existing columns are never
//! dropped or rewritten. Both shapes found in the field are supported:
//!
//! - a database created by this core (`sections`, `latex_source`, `template_id`,
//!   `created_at`, `updated_at`);
//! - a database written by the legacy desktop app, whose `drafts` table also carries
//!   `template_name`, `template_plan` and `longform`. Those legacy desktop-only columns are
//!   preserved untouched; the core never exposes them.
//!
//! Reads are schema-tolerant: a missing table is an empty list (or `not_found` for
//! `drafts.get`), an absent optional column maps to its contract default, and a read
//! never creates or migrates anything. Saves call [`ensure_drafts_schema`] first, which
//! only adds missing columns and an index.
//!
//! `wordCount` is always recomputed by the core and never trusted from the client:
//! every CJK ideograph/kana/Hangul syllable counts as one, and every run of other
//! alphanumeric characters counts as one token. Punctuation and whitespace do not
//! count. A draft's total is the sum of its sections; `latex_source` is a parallel
//! export and is not counted (matching the legacy desktop writing page).

use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection, OptionalExtension};

use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// Native table, compatible with the legacy desktop `drafts` table for the shared columns.
/// The index lives in [`ensure_drafts_schema`] so existing tables can be indexed too.
const CREATE_DRAFTS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS drafts (\n\
    id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,\n\
    title TEXT NOT NULL,\n\
    sections TEXT NOT NULL DEFAULT '[]',\n\
    latex_source TEXT,\n\
    template_id TEXT,\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL\n\
);";

/// Added to an existing `drafts` table when the legacy desktop app created it first (or when
/// an older native build created only the columns it used).
const ADDITIVE_DRAFT_COLUMNS: &[(&str, &str)] = &[
    ("project_id", "TEXT NOT NULL DEFAULT ''"),
    ("title", "TEXT NOT NULL DEFAULT ''"),
    ("sections", "TEXT NOT NULL DEFAULT '[]'"),
    ("latex_source", "TEXT"),
    ("template_id", "TEXT"),
    ("created_at", "TEXT NOT NULL DEFAULT ''"),
    ("updated_at", "TEXT NOT NULL DEFAULT ''"),
];

const REQUIRED_DRAFT_COLUMNS: &[&str] = &["id", "project_id", "title"];

/// Maximum number of sections accepted by `drafts.save`.
pub const MAX_SECTIONS: usize = 200;
/// Maximum content length (Unicode scalar values) of one section.
pub const MAX_SECTION_CONTENT_CHARS: usize = 1_500_000;
/// Maximum title length of a draft.
pub const MAX_TITLE_CHARS: usize = 300;
/// Maximum title length of a section.
pub const MAX_SECTION_TITLE_CHARS: usize = 300;
/// Maximum key length of a section.
pub const MAX_SECTION_KEY_CHARS: usize = 120;
/// Maximum LaTeX source length of a draft.
pub const MAX_LATEX_SOURCE_CHARS: usize = 8_000_000;
/// Maximum draft id length (same bound as the legacy desktop IPC handler).
pub const MAX_DRAFT_ID_CHARS: usize = 80;
/// Maximum template id length.
pub const MAX_TEMPLATE_ID_CHARS: usize = 120;

/// Matches `input.title.trim() || '未命名文稿'` in the legacy desktop app.
pub const DEFAULT_DRAFT_TITLE: &str = "未命名文稿";

/// One editable section of a draft, as exposed by `drafts.get` and `drafts.save`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSection {
    pub key: String,
    pub title: String,
    pub content: String,
    pub word_count: i64,
}

/// Incoming section. `wordCount` is accepted but ignored; the core recomputes it.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSectionInput {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub word_count: Option<i64>,
}

/// Incoming `draft` object of `drafts.save`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSaveInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    /// Required by the contract; missing/null is an `invalid_params` error, while `[]`
    /// is a valid blank draft.
    #[serde(default)]
    pub sections: Option<Vec<DraftSectionInput>>,
    #[serde(default)]
    pub latex_source: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
}

/// `drafts.list` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDraftsParams {
    #[serde(default)]
    pub project_id: String,
}

/// One row of `drafts.list`. Counts are computed by the core.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSummary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    pub word_count: i64,
    pub section_count: i64,
}

/// `drafts.list` result. An empty list is valid.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ListDraftsResult {
    pub drafts: Vec<DraftSummary>,
}

/// `drafts.get` params. `draftId` omitted/null/blank selects the newest draft.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetDraftParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
}

/// `drafts.save` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDraftParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft: Option<DraftSaveInput>,
}

/// A validated save request: ids trimmed, title defaulted, sections normalized and
/// `wordCount` already recomputed. `id == None` means "generate a new id".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedDraft {
    pub id: Option<String>,
    pub title: String,
    pub sections: Vec<DraftSection>,
    pub latex_source: String,
    pub template_id: Option<String>,
}

/// The full draft returned by `drafts.get` and `drafts.save`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftDocument {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub sections: Vec<DraftSection>,
    pub latex_source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Validate the `projectId` shared by all three methods.
pub fn validate_project_id(project_id: &str) -> Result<String, CoreError> {
    let project_id = project_id.trim().to_string();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.projectId must be a non-empty string",
        ));
    }
    Ok(project_id)
}

/// Validate `drafts.list`.
pub fn validate_list(params: ListDraftsParams) -> Result<String, CoreError> {
    validate_project_id(&params.project_id)
}

/// Validate `drafts.get`; returns the trimmed project id and an optional draft id.
/// Omitted, null and blank draft ids all mean "newest draft".
pub fn validate_get(params: GetDraftParams) -> Result<(String, Option<String>), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let draft_id = normalize_optional_text(params.draft_id);
    if let Some(id) = draft_id.as_deref() {
        if id.chars().count() > MAX_DRAFT_ID_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draftId must be at most {MAX_DRAFT_ID_CHARS} characters"
            )));
        }
    }
    Ok((project_id, draft_id))
}

/// Validate `drafts.save`. Returns the trimmed project id and the normalized draft.
pub fn validate_save(params: SaveDraftParams) -> Result<(String, ValidatedDraft), CoreError> {
    let project_id = validate_project_id(&params.project_id)?;
    let draft = params
        .draft
        .ok_or_else(|| CoreError::invalid_params("params.draft is required"))?;

    let id = normalize_optional_text(draft.id);
    if let Some(id) = id.as_deref() {
        if id.chars().count() > MAX_DRAFT_ID_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draft.id must be at most {MAX_DRAFT_ID_CHARS} characters"
            )));
        }
    }

    let title = draft.title.unwrap_or_default();
    let title = title.trim();
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.draft.title must be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    let title = if title.is_empty() {
        DEFAULT_DRAFT_TITLE.to_string()
    } else {
        title.to_string()
    };

    let inputs = draft
        .sections
        .ok_or_else(|| CoreError::invalid_params("params.draft.sections must be an array"))?;
    if inputs.len() > MAX_SECTIONS {
        return Err(CoreError::invalid_params(format!(
            "params.draft.sections may contain at most {MAX_SECTIONS} sections"
        )));
    }

    let mut sections = Vec::with_capacity(inputs.len());
    for (index, section) in inputs.into_iter().enumerate() {
        let key = section.key.trim().to_string();
        if key.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "params.draft.sections[{index}].key must be a non-empty string"
            )));
        }
        if key.chars().count() > MAX_SECTION_KEY_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draft.sections[{index}].key must be at most \
                 {MAX_SECTION_KEY_CHARS} characters"
            )));
        }

        let section_title = section.title.trim().to_string();
        if section_title.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "params.draft.sections[{index}].title must be a non-empty string"
            )));
        }
        if section_title.chars().count() > MAX_SECTION_TITLE_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draft.sections[{index}].title must be at most \
                 {MAX_SECTION_TITLE_CHARS} characters"
            )));
        }
        if section.content.chars().count() > MAX_SECTION_CONTENT_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draft.sections[{index}].content must be at most \
                 {MAX_SECTION_CONTENT_CHARS} characters"
            )));
        }

        sections.push(DraftSection {
            key,
            title: section_title,
            word_count: count_words(&section.content),
            content: section.content,
        });
    }

    let latex_source = draft.latex_source.unwrap_or_default();
    if latex_source.chars().count() > MAX_LATEX_SOURCE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.draft.latexSource must be at most {MAX_LATEX_SOURCE_CHARS} characters"
        )));
    }

    let template_id = normalize_optional_text(draft.template_id);
    if let Some(template_id) = template_id.as_deref() {
        if template_id.chars().count() > MAX_TEMPLATE_ID_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.draft.templateId must be at most {MAX_TEMPLATE_ID_CHARS} characters"
            )));
        }
    }

    Ok((
        project_id,
        ValidatedDraft {
            id,
            title,
            sections,
            latex_source,
            template_id,
        },
    ))
}

/// Count CJK characters plus Latin (and other alphanumeric) word tokens.
///
/// `"数字转型 hello, world 2024"` → 4 + 3 = 7. Punctuation, whitespace and symbols
/// do not count; CJK punctuation is not a CJK character for this purpose.
pub fn count_words(text: &str) -> i64 {
    let mut count = 0i64;
    let mut in_token = false;
    for ch in text.chars() {
        if is_cjk(ch) {
            count += 1;
            in_token = false;
        } else if ch.is_alphanumeric() {
            if !in_token {
                count += 1;
                in_token = true;
            }
        } else {
            in_token = false;
        }
    }
    count
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3040}'..='\u{309F}'   // Hiragana
        | '\u{30A0}'..='\u{30FF}' // Katakana
        | '\u{31F0}'..='\u{31FF}' // Katakana phonetic extensions
        | '\u{3400}'..='\u{4DBF}' // CJK Unified Ideographs Extension A
        | '\u{4E00}'..='\u{9FFF}' // CJK Unified Ideographs
        | '\u{F900}'..='\u{FAFF}' // CJK Compatibility Ideographs
        | '\u{FF66}'..='\u{FF9D}' // Halfwidth Katakana
        | '\u{1100}'..='\u{11FF}' // Hangul Jamo
        | '\u{3130}'..='\u{318F}' // Hangul Compatibility Jamo
        | '\u{AC00}'..='\u{D7AF}' // Hangul Syllables
        | '\u{20000}'..='\u{2FA1F}' // CJK Extensions B–F and supplements
    )
}

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// List one project's drafts, newest first with `id` as the deterministic tie-breaker.
///
/// An absent database file is handled by the dispatcher; an absent `drafts` table is an
/// empty list. Nothing is created or altered here.
pub fn list_drafts(conn: &Connection, project_id: &str) -> Result<ListDraftsResult, CoreError> {
    let columns = readable_columns(conn)?;
    let Some(columns) = columns else {
        return Ok(ListDraftsResult::default());
    };
    let expressions = SelectExpressions::new(&columns);

    let sql = format!(
        "SELECT COALESCE(id, ''), COALESCE(title, ''), {}, {}, {} \
         FROM drafts WHERE project_id = ?1 \
         ORDER BY {} DESC, id ASC",
        expressions.template_id,
        expressions.sections,
        expressions.updated_at,
        expressions.updated_at
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query drafts: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let raw_sections: String = row.get(3)?;
            let sections = parse_sections(&raw_sections);
            Ok(DraftSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                template_id: row.get(2)?,
                updated_at: row.get(4)?,
                word_count: sections.iter().map(|section| section.word_count).sum(),
                section_count: sections.len() as i64,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query drafts: {err}")))?;
    let drafts = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read draft row: {err}")))?;
    Ok(ListDraftsResult { drafts })
}

/// Read one draft. `draft_id == None` returns the newest draft for the project.
pub fn get_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<Option<DraftDocument>, CoreError> {
    let columns = readable_columns(conn)?;
    let Some(columns) = columns else {
        return Ok(None);
    };
    let expressions = SelectExpressions::new(&columns);

    let (filter, fallback) = match draft_id {
        Some(_) => ("AND id = ?2", String::new()),
        None => (
            "",
            format!(" ORDER BY {} DESC, id ASC LIMIT 1", expressions.updated_at),
        ),
    };
    let sql = format!(
        "SELECT COALESCE(id, ''), COALESCE(project_id, ''), COALESCE(title, ''), \
         {}, {}, {}, {}, {} \
         FROM drafts WHERE project_id = ?1 {filter}{fallback}",
        expressions.sections,
        expressions.latex_source,
        expressions.template_id,
        expressions.created_at,
        expressions.updated_at,
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query draft: {err}")))?;
    let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<DraftDocument> {
        let raw_sections: String = row.get(3)?;
        Ok(DraftDocument {
            id: row.get(0)?,
            project_id: row.get(1)?,
            title: row.get(2)?,
            sections: parse_sections(&raw_sections),
            latex_source: row.get(4)?,
            template_id: row.get(5)?,
            created_at: row.get(6)?,
            updated_at: row.get(7)?,
        })
    };
    let row = match draft_id {
        Some(id) => stmt.query_row(rusqlite::params![project_id, id], map_row),
        None => stmt.query_row([project_id], map_row),
    };
    row.optional()
        .map_err(|err| CoreError::storage(format!("cannot read draft: {err}")))
}

/// Create or update one draft. `draft.id == None` generates a new UUID.
///
/// The project row must already exist (the dispatcher checks it; the FK also enforces
/// it). An existing draft id owned by another project is `invalid_params`.
pub fn save_draft(
    conn: &Connection,
    project_id: &str,
    draft: ValidatedDraft,
) -> Result<DraftDocument, CoreError> {
    ensure_drafts_schema(conn)?;

    let now = now_iso8601();
    let id = draft
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let sections_json = serde_json::to_string(&draft.sections)
        .map_err(|err| CoreError::internal(format!("cannot encode draft sections: {err}")))?;

    let owner: Option<String> = conn
        .query_row(
            "SELECT project_id FROM drafts WHERE id = ?1",
            [&id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read draft owner: {err}")))?;

    match owner {
        Some(owner) if owner != project_id => {
            return Err(CoreError::invalid_params(format!(
                "draft id is already used by another project: {id}"
            )));
        }
        Some(_) => {
            // `created_at` is preserved; only a legacy row whose timestamp is unknown
            // (empty) gets the save timestamp so the response still carries a valid shape.
            conn.execute(
                "UPDATE drafts SET title = ?2, sections = ?3, latex_source = ?4, \
                 template_id = ?5, updated_at = ?6, \
                 created_at = CASE WHEN COALESCE(created_at, '') = '' THEN ?6 ELSE created_at END \
                 WHERE id = ?1 AND project_id = ?7",
                rusqlite::params![
                    id,
                    draft.title,
                    sections_json,
                    draft.latex_source,
                    draft.template_id,
                    now,
                    project_id,
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot update draft: {err}")))?;
        }
        None => {
            let columns = table_columns(conn, "drafts")?;
            let has = |name: &str| columns.iter().any(|column| column == name);
            let mut names: Vec<&str> = vec!["id", "project_id", "title"];
            let mut values: Vec<SqlValue> = vec![
                SqlValue::Text(id.clone()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Text(draft.title.clone()),
            ];
            let mut push = |name: &'static str, value: SqlValue| {
                if has(name) {
                    names.push(name);
                    values.push(value);
                }
            };
            push("sections", SqlValue::Text(sections_json));
            push("latex_source", SqlValue::Text(draft.latex_source.clone()));
            push(
                "template_id",
                draft
                    .template_id
                    .clone()
                    .map(SqlValue::Text)
                    .unwrap_or(SqlValue::Null),
            );
            push("created_at", SqlValue::Text(now.clone()));
            push("updated_at", SqlValue::Text(now.clone()));

            let placeholders = (1..=names.len())
                .map(|index| format!("?{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "INSERT INTO drafts ({}) VALUES ({placeholders})",
                names.join(", ")
            );
            conn.execute(&sql, params_from_iter(values.iter()))
                .map_err(|err| CoreError::storage(format!("cannot insert draft: {err}")))?;
        }
    }

    get_draft(conn, project_id, Some(&id))?.ok_or_else(|| {
        CoreError::internal("draft was written but could not be read back".to_string())
    })
}

/// Create (or extend) the `drafts` table. Idempotent; safe on legacy desktop-created tables.
pub fn ensure_drafts_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_DRAFTS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create drafts table: {err}")))?;

    let columns = table_columns(conn, "drafts")?;
    let missing: Vec<&str> = REQUIRED_DRAFT_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing drafts table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    for (name, ddl) in ADDITIVE_DRAFT_COLUMNS {
        if !columns.iter().any(|column| column == name) {
            conn.execute(&format!("ALTER TABLE drafts ADD COLUMN {name} {ddl}"), [])
                .map_err(|err| {
                    CoreError::storage(format!("cannot add column '{name}' to drafts: {err}"))
                })?;
        }
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_drafts_project \
         ON drafts(project_id, updated_at DESC, id ASC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index drafts: {err}")))?;
    Ok(())
}

/// Decode the stored `sections` JSON, tolerating malformed/legacy values.
///
/// Unknown fields are ignored, missing strings become `""`, non-object entries are
/// skipped, and `wordCount` is recomputed instead of trusted.
pub fn parse_sections(raw: &str) -> Vec<DraftSection> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str(raw) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            let object = item.as_object()?;
            let key = object
                .get("key")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            let title = object
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            let content = object
                .get("content")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(DraftSection {
                word_count: count_words(&content),
                key,
                title,
                content,
            })
        })
        .collect()
}

fn readable_columns(conn: &Connection) -> Result<Option<Vec<String>>, CoreError> {
    let columns = table_columns(conn, "drafts")?;
    if columns.is_empty() {
        return Ok(None);
    }
    let missing: Vec<&str> = REQUIRED_DRAFT_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing drafts table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    Ok(Some(columns))
}

/// SQL expressions that map any supported `drafts` shape onto the contract defaults.
struct SelectExpressions {
    sections: &'static str,
    latex_source: &'static str,
    template_id: &'static str,
    created_at: &'static str,
    updated_at: &'static str,
}

impl SelectExpressions {
    fn new(columns: &[String]) -> Self {
        let has = |name: &str| columns.iter().any(|column| column == name);
        Self {
            sections: if has("sections") {
                "COALESCE(sections, '[]')"
            } else {
                "'[]'"
            },
            latex_source: if has("latex_source") {
                "COALESCE(latex_source, '')"
            } else {
                "''"
            },
            template_id: if has("template_id") {
                "NULLIF(COALESCE(template_id, ''), '')"
            } else {
                "NULL"
            },
            created_at: if has("created_at") {
                "COALESCE(created_at, '')"
            } else {
                "''"
            },
            updated_at: match (has("updated_at"), has("created_at")) {
                (true, true) => "COALESCE(NULLIF(updated_at, ''), NULLIF(created_at, ''), '')",
                (true, false) => "COALESCE(updated_at, '')",
                (false, true) => "COALESCE(created_at, '')",
                (false, false) => "''",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_count_counts_cjk_characters_and_latin_tokens() {
        assert_eq!(count_words(""), 0);
        assert_eq!(count_words("数字转型"), 4);
        assert_eq!(count_words("数字转型 hello, world 2024"), 4 + 3);
        assert_eq!(count_words("AI驱动"), 2 + 1);
        assert_eq!(count_words("state-of-the-art"), 4);
        assert_eq!(count_words("   \t\n"), 0);
        assert_eq!(count_words("！？。，"), 0);
        assert_eq!(count_words("日本語のテスト"), 7);
        assert_eq!(count_words("한국어 테스트"), 6);
    }

    #[test]
    fn validation_defaults_and_recomputes_counts() {
        let params = SaveDraftParams {
            project_id: " p1 ".into(),
            draft: Some(DraftSaveInput {
                id: Some("  ".into()),
                title: Some("  ".into()),
                sections: Some(vec![DraftSectionInput {
                    key: " intro ".into(),
                    title: " 引言 ".into(),
                    content: "数字转型 hello".into(),
                    word_count: Some(999),
                }]),
                latex_source: None,
                template_id: Some("  ".into()),
            }),
        };
        let (project_id, draft) = validate_save(params).expect("valid");
        assert_eq!(project_id, "p1");
        assert_eq!(draft.id, None);
        assert_eq!(draft.title, DEFAULT_DRAFT_TITLE);
        assert_eq!(draft.template_id, None);
        assert_eq!(draft.sections[0].key, "intro");
        assert_eq!(draft.sections[0].title, "引言");
        assert_eq!(draft.sections[0].word_count, 4 + 1);
    }

    #[test]
    fn validation_rejects_missing_and_invalid_sections() {
        let no_sections = SaveDraftParams {
            project_id: "p1".into(),
            draft: Some(DraftSaveInput::default()),
        };
        assert_eq!(
            validate_save(no_sections).unwrap_err().message(),
            "params.draft.sections must be an array"
        );

        let empty_key = SaveDraftParams {
            project_id: "p1".into(),
            draft: Some(DraftSaveInput {
                sections: Some(vec![DraftSectionInput {
                    title: "Title".into(),
                    ..DraftSectionInput::default()
                }]),
                ..DraftSaveInput::default()
            }),
        };
        assert!(validate_save(empty_key).is_err());

        let empty_title = SaveDraftParams {
            project_id: "p1".into(),
            draft: Some(DraftSaveInput {
                sections: Some(vec![DraftSectionInput {
                    key: "key".into(),
                    ..DraftSectionInput::default()
                }]),
                ..DraftSaveInput::default()
            }),
        };
        assert!(validate_save(empty_title).is_err());
    }

    #[test]
    fn malformed_stored_sections_are_tolerated() {
        assert!(parse_sections("not json").is_empty());
        assert!(parse_sections("{}").is_empty());
        assert_eq!(
            parse_sections(r#"[{"key":"a","title":"A","content":"数字","wordCount":99},3]"#),
            vec![DraftSection {
                key: "a".into(),
                title: "A".into(),
                content: "数字".into(),
                word_count: 2,
            }]
        );
    }
}

//! Native `papers` storage for `papers.import` and `papers.list`.
//!
//! The table is additive: it is created on first import and existing columns are never
//! dropped or rewritten. Two shapes are supported because both can occur in the field:
//!
//! - a database created by this core (native columns: `authors_json`, `created_at`);
//! - a database written by the Electron app, whose `papers` table uses `authors` (JSON
//!   string), `added_at`, and `updated_at` plus `NOT NULL` columns without defaults.
//!
//! Inserts are built from `PRAGMA table_info`, so every required column of an existing
//! table is filled instead of failing the whole import. Reads are schema-tolerant too:
//! a database without a `papers` table is an empty library, never an error, and a list
//! never migrates or writes anything.

use std::collections::HashSet;

use rusqlite::types::Value as SqlValue;
use rusqlite::{params_from_iter, Connection};

use crate::error::CoreError;
use crate::literature::normalize_doi;
use crate::store::{now_iso8601, table_columns};

/// Native table, compatible with the Electron `papers` table for the shared columns.
const CREATE_PAPERS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS papers (\n\
    id TEXT PRIMARY KEY,\n\
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,\n\
    title TEXT NOT NULL,\n\
    authors_json TEXT NOT NULL DEFAULT '[]',\n\
    year INTEGER,\n\
    venue TEXT NOT NULL DEFAULT '',\n\
    doi TEXT,\n\
    abstract TEXT NOT NULL DEFAULT '',\n\
    url TEXT,\n\
    source TEXT NOT NULL DEFAULT 'manual',\n\
    created_at TEXT NOT NULL\n\
);";

/// Added to an existing `papers` table when the Electron app created it first.
const ADDITIVE_PAPER_COLUMNS: &[(&str, &str)] = &[
    ("project_id", "TEXT NOT NULL DEFAULT ''"),
    ("title", "TEXT NOT NULL DEFAULT ''"),
    ("authors_json", "TEXT NOT NULL DEFAULT '[]'"),
    ("year", "INTEGER"),
    ("venue", "TEXT NOT NULL DEFAULT ''"),
    ("doi", "TEXT"),
    ("abstract", "TEXT NOT NULL DEFAULT ''"),
    ("url", "TEXT"),
    ("source", "TEXT NOT NULL DEFAULT 'manual'"),
    ("created_at", "TEXT NOT NULL DEFAULT ''"),
];

const REQUIRED_PAPER_COLUMNS: &[&str] = &["id", "project_id", "title"];

/// Upper bound for a single import request (a literature radar page is far smaller).
pub const MAX_IMPORT_RECORDS: usize = 500;

/// One normalized literature record, as produced by `literature.search` and consumed by
/// `papers.import`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperRecord {
    pub title: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub venue: String,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default, rename = "abstract")]
    pub abstract_text: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
}

/// `papers.import` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPapersParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub records: Vec<PaperRecord>,
}

/// `papers.import` result; both counters are integers on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct ImportResult {
    pub imported: usize,
    pub duplicates: usize,
}

/// Default page size for `papers.list`.
pub const DEFAULT_LIST_LIMIT: i64 = 50;
/// Maximum page size for `papers.list` (same bound as a literature page).
pub const MAX_LIST_LIMIT: i64 = 200;

/// `papers.list` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPapersParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

/// Validated pagination for `papers.list`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListPage {
    pub limit: i64,
    pub offset: i64,
}

/// One stored paper, as exposed by `papers.list`.
///
/// The shape is deliberately non-null for `citationCount`, `tags` and `authors`: older
/// or Electron-shaped databases may lack the columns, and native clients should not have
/// to special-case their absence. `year` and `doi` keep their natural null.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperSummary {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub venue: String,
    pub doi: Option<String>,
    #[serde(rename = "abstract")]
    pub abstract_text: String,
    pub source: String,
    pub citation_count: i64,
    pub tags: Vec<String>,
    pub added_at: String,
}

/// `papers.list` result: the requested page plus the project's total row count.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ListPapersResult {
    pub total: i64,
    pub papers: Vec<PaperSummary>,
}

/// Validate `papers.list` params. `limit` defaults to 50 (1..=200) and `offset` to 0.
pub fn validate_list(params: ListPapersParams) -> Result<(String, ListPage), CoreError> {
    let project_id = params.project_id.trim().to_string();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.projectId must be a non-empty string",
        ));
    }
    let limit = params.limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "params.limit must be between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    let offset = params.offset.unwrap_or(0);
    if offset < 0 {
        return Err(CoreError::invalid_params(
            "params.offset must be greater than or equal to 0",
        ));
    }
    Ok((project_id, ListPage { limit, offset }))
}

/// List one project's papers, newest first, with `id` as the deterministic tie-breaker.
///
/// The read is schema-tolerant: an absent `papers` table is an empty library, and any
/// subset of the native/Electron columns maps to the contract defaults. Nothing is
/// created or altered here; a read must never migrate a legacy database.
pub fn list_papers(
    conn: &Connection,
    project_id: &str,
    page: ListPage,
) -> Result<ListPapersResult, CoreError> {
    let columns = table_columns(conn, "papers")?;
    if columns.is_empty() {
        return Ok(ListPapersResult::default());
    }
    let missing: Vec<&str> = REQUIRED_PAPER_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing papers table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    let has = |name: &str| columns.iter().any(|column| column == name);

    let authors = match (has("authors_json"), has("authors")) {
        (true, true) => "COALESCE(NULLIF(authors_json, ''), NULLIF(authors, ''), '[]')",
        (true, false) => "COALESCE(authors_json, '[]')",
        (false, true) => "COALESCE(authors, '[]')",
        (false, false) => "'[]'",
    };
    let year = if has("year") {
        "CAST(year AS INTEGER)"
    } else {
        "NULL"
    };
    let venue = if has("venue") {
        "COALESCE(venue, '')"
    } else {
        "''"
    };
    let doi = if has("doi") {
        "NULLIF(COALESCE(doi, ''), '')"
    } else {
        "NULL"
    };
    let abstract_text = if has("abstract") {
        "COALESCE(abstract, '')"
    } else {
        "''"
    };
    let source = if has("source") {
        "COALESCE(NULLIF(source, ''), 'manual')"
    } else {
        "'manual'"
    };
    let citation_count = if has("citation_count") {
        "COALESCE(CAST(citation_count AS INTEGER), 0)"
    } else {
        "0"
    };
    let tags = if has("tags") {
        "COALESCE(NULLIF(tags, ''), '[]')"
    } else {
        "'[]'"
    };
    let time_expr = match (has("added_at"), has("created_at")) {
        (true, true) => "COALESCE(NULLIF(added_at, ''), NULLIF(created_at, ''), '')",
        (true, false) => "COALESCE(added_at, '')",
        (false, true) => "COALESCE(created_at, '')",
        (false, false) => "''",
    };

    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM papers WHERE project_id = ?1",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot count papers: {err}")))?;
    if total == 0 {
        return Ok(ListPapersResult {
            total,
            papers: Vec::new(),
        });
    }

    let sql = format!(
        "SELECT id, title, {authors}, {year}, {venue}, {doi}, {abstract_text}, \
         {source}, {citation_count}, {tags}, {time_expr} \
         FROM papers WHERE project_id = ?1 \
         ORDER BY {time_expr} DESC, id ASC LIMIT ?2 OFFSET ?3"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map(
            rusqlite::params![project_id, page.limit, page.offset],
            |row| {
                let raw_authors: String = row.get(2)?;
                let raw_tags: String = row.get(9)?;
                Ok(PaperSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    authors: parse_string_array(&raw_authors),
                    year: row.get(3)?,
                    venue: row.get(4)?,
                    doi: row.get(5)?,
                    abstract_text: row.get(6)?,
                    source: row.get(7)?,
                    citation_count: row.get(8)?,
                    tags: parse_string_array(&raw_tags),
                    added_at: row.get(10)?,
                })
            },
        )
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;

    let papers = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read paper row: {err}")))?;
    Ok(ListPapersResult { total, papers })
}

/// Decode a JSON string array stored in a TEXT column, tolerating legacy/malformed data.
fn parse_string_array(raw: &str) -> Vec<String> {
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                serde_json::Value::String(value) if !value.trim().is_empty() => Some(value),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Trim/normalize validated records once, so inserts and de-duplication agree.
pub fn normalize_record(record: &PaperRecord) -> PaperRecord {
    PaperRecord {
        title: record.title.trim().to_string(),
        authors: record
            .authors
            .iter()
            .map(|author| author.trim().to_string())
            .filter(|author| !author.is_empty())
            .collect(),
        year: record.year,
        venue: record.venue.trim().to_string(),
        doi: record.doi.as_deref().and_then(normalize_doi),
        abstract_text: record.abstract_text.trim().to_string(),
        url: record
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(str::to_string),
        source: record
            .source
            .as_deref()
            .map(str::trim)
            .filter(|source| !source.is_empty())
            .map(str::to_string),
    }
}

/// Validate `papers.import` params. Returns the trimmed project id and normalized records.
pub fn validate_import(
    params: ImportPapersParams,
) -> Result<(String, Vec<PaperRecord>), CoreError> {
    let project_id = params.project_id.trim().to_string();
    if project_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.projectId must be a non-empty string",
        ));
    }
    if params.records.is_empty() {
        return Err(CoreError::invalid_params(
            "params.records must contain at least one record",
        ));
    }
    if params.records.len() > MAX_IMPORT_RECORDS {
        return Err(CoreError::invalid_params(format!(
            "params.records may contain at most {MAX_IMPORT_RECORDS} records"
        )));
    }
    let mut records = Vec::with_capacity(params.records.len());
    for (index, record) in params.records.iter().enumerate() {
        let normalized = normalize_record(record);
        if normalized.title.is_empty() {
            return Err(CoreError::invalid_params(format!(
                "params.records[{index}].title must be a non-empty string"
            )));
        }
        if let Some(year) = normalized.year {
            if !(0..=3000).contains(&year) {
                return Err(CoreError::invalid_params(format!(
                    "params.records[{index}].year must be between 0 and 3000"
                )));
            }
        }
        records.push(normalized);
    }
    Ok((project_id, records))
}

/// Create (or extend) the `papers` table. Idempotent; safe on Electron-created tables.
pub fn ensure_papers_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_PAPERS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create papers table: {err}")))?;

    let columns = table_columns(conn, "papers")?;
    let missing: Vec<&str> = REQUIRED_PAPER_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing papers table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    for (name, ddl) in ADDITIVE_PAPER_COLUMNS {
        if !columns.iter().any(|column| column == name) {
            conn.execute(&format!("ALTER TABLE papers ADD COLUMN {name} {ddl}"), [])
                .map_err(|err| {
                    CoreError::storage(format!("cannot add column '{name}' to papers: {err}"))
                })?;
        }
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_papers_project \
         ON papers(project_id, created_at DESC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index papers: {err}")))?;
    Ok(())
}

/// Import records into one project. Duplicates are matched by normalized DOI first,
/// then by normalized title, against both the project's existing rows and the batch.
pub fn import_papers(
    conn: &Connection,
    project_id: &str,
    records: &[PaperRecord],
) -> Result<ImportResult, CoreError> {
    ensure_papers_schema(conn)?;

    let (mut dois, mut titles) = existing_keys(conn, project_id)?;
    let columns = table_columns(conn, "papers")?;
    let has = |name: &str| columns.iter().any(|column| column == name);

    let now = now_iso8601();
    let mut imported = 0usize;
    let mut duplicates = 0usize;

    for record in records {
        let doi_key = record.doi.clone();
        let title_key = crate::literature::normalize_title_key(&record.title);
        let duplicate =
            doi_key.as_ref().is_some_and(|doi| dois.contains(doi)) || titles.contains(&title_key);
        if duplicate {
            duplicates += 1;
            continue;
        }

        let authors_json = serde_json::to_string(&record.authors)
            .map_err(|err| CoreError::internal(format!("cannot encode authors: {err}")))?;
        let mut names: Vec<&str> = vec!["id", "project_id", "title"];
        let mut values: Vec<SqlValue> = vec![
            SqlValue::Text(uuid::Uuid::new_v4().to_string()),
            SqlValue::Text(project_id.to_string()),
            SqlValue::Text(record.title.clone()),
        ];
        let mut push = |name: &'static str, value: SqlValue| {
            if has(name) {
                names.push(name);
                values.push(value);
            }
        };

        push("authors_json", SqlValue::Text(authors_json.clone()));
        // Electron app column: JSON encoded authors.
        push("authors", SqlValue::Text(authors_json));
        push(
            "year",
            record.year.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
        );
        push("venue", SqlValue::Text(record.venue.clone()));
        push(
            "doi",
            record
                .doi
                .clone()
                .map(SqlValue::Text)
                .unwrap_or(SqlValue::Null),
        );
        push("abstract", SqlValue::Text(record.abstract_text.clone()));
        push(
            "url",
            record
                .url
                .clone()
                .map(SqlValue::Text)
                .unwrap_or(SqlValue::Null),
        );
        push(
            "source",
            SqlValue::Text(
                record
                    .source
                    .clone()
                    .unwrap_or_else(|| "manual".to_string()),
            ),
        );
        push("created_at", SqlValue::Text(now.clone()));
        // Electron app columns: added_at/updated_at are NOT NULL without defaults.
        push("added_at", SqlValue::Text(now.clone()));
        push("updated_at", SqlValue::Text(now.clone()));

        let placeholders = (1..=names.len())
            .map(|index| format!("?{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "INSERT INTO papers ({}) VALUES ({placeholders})",
            names.join(", ")
        );
        conn.execute(&sql, params_from_iter(values.iter()))
            .map_err(|err| CoreError::storage(format!("cannot insert paper: {err}")))?;

        imported += 1;
        if let Some(doi) = record.doi.clone() {
            dois.insert(doi);
        }
        titles.insert(title_key);
    }

    Ok(ImportResult {
        imported,
        duplicates,
    })
}

fn existing_keys(
    conn: &Connection,
    project_id: &str,
) -> Result<(HashSet<String>, HashSet<String>), CoreError> {
    // Both native and Electron-shaped papers tables share these columns.
    let mut stmt = conn
        .prepare("SELECT doi, title FROM papers WHERE project_id = ?1")
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let doi: Option<String> = row.get(0)?;
            let title: String = row.get(1)?;
            Ok((doi, title))
        })
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;

    let mut dois = HashSet::new();
    let mut titles = HashSet::new();
    for row in rows {
        let (doi, title) =
            row.map_err(|err| CoreError::storage(format!("cannot read paper row: {err}")))?;
        if let Some(doi) = doi.as_deref().and_then(normalize_doi) {
            dois.insert(doi);
        }
        titles.insert(crate::literature::normalize_title_key(&title));
    }
    Ok((dois, titles))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_rejects_empty_titles_and_overflow_years() {
        let mut params = ImportPapersParams {
            project_id: "p1".into(),
            records: vec![PaperRecord {
                title: "  ".into(),
                ..PaperRecord::default()
            }],
        };
        assert!(validate_import(params.clone()).is_err());
        params.records = vec![PaperRecord {
            title: "A".into(),
            year: Some(9999),
            ..PaperRecord::default()
        }];
        assert!(validate_import(params).is_err());
    }

    #[test]
    fn records_are_trimmed_and_dois_normalized() {
        let params = ImportPapersParams {
            project_id: " p1 ".into(),
            records: vec![PaperRecord {
                title: " A paper ".into(),
                authors: vec![" Xin ".into(), "  ".into()],
                year: Some(2024),
                venue: " Venue ".into(),
                doi: Some("https://doi.org/10.1145/X ".into()),
                abstract_text: " abstract ".into(),
                url: Some(" ".into()),
                source: Some(" crossref ".into()),
            }],
        };
        let (project_id, records) = validate_import(params).expect("valid");
        assert_eq!(project_id, "p1");
        assert_eq!(records[0].title, "A paper");
        assert_eq!(records[0].authors, vec!["Xin"]);
        assert_eq!(records[0].doi.as_deref(), Some("10.1145/x"));
        assert_eq!(records[0].url, None);
        assert_eq!(records[0].source.as_deref(), Some("crossref"));
    }

    #[test]
    fn list_defaults_and_paging_bounds() {
        let (project_id, page) = validate_list(ListPapersParams {
            project_id: " p1 ".into(),
            limit: None,
            offset: None,
        })
        .expect("defaults");
        assert_eq!(project_id, "p1");
        assert_eq!(
            page,
            ListPage {
                limit: DEFAULT_LIST_LIMIT,
                offset: 0
            }
        );

        let (_, page) = validate_list(ListPapersParams {
            project_id: "p1".into(),
            limit: Some(MAX_LIST_LIMIT),
            offset: Some(7),
        })
        .expect("upper bound");
        assert_eq!(
            page,
            ListPage {
                limit: MAX_LIST_LIMIT,
                offset: 7
            }
        );

        for (limit, offset) in [
            (Some(0), None),
            (Some(MAX_LIST_LIMIT + 1), None),
            (None, Some(-1)),
        ] {
            let result = validate_list(ListPapersParams {
                project_id: "p1".into(),
                limit,
                offset,
            });
            assert!(result.is_err(), "limit={limit:?} offset={offset:?}");
        }

        assert!(validate_list(ListPapersParams::default()).is_err());
    }

    #[test]
    fn string_arrays_tolerate_legacy_json() {
        assert_eq!(parse_string_array("[]"), Vec::<String>::new());
        assert_eq!(
            parse_string_array(r#"[" Ada ", 7, null, ""]"#),
            vec![" Ada ".to_string()]
        );
        assert!(parse_string_array("not json").is_empty());
        assert!(parse_string_array("").is_empty());
    }
}

//! Citation nodes for `drafts.citations`, `drafts.saveCitation` and
//! `drafts.deleteCitation` (M3.3).
//!
//! A citation node is the structured sibling of an inline `[P#]` marker: the marker
//! keeps working in the plain draft text, while the node carries the paper, the locator
//! and the prose around it. Rows live in `draft_citations`, created lazily by the first
//! save; reads of a profile that never saved a citation stay side-effect free.

use rusqlite::{Connection, OptionalExtension};

use crate::error::CoreError;
use crate::papers;
use crate::store::{now_iso8601, table_columns};

/// Maximum length of a marker, key, prefix, suffix or locator (characters).
pub const MAX_CITATION_TEXT_CHARS: usize = 200;
/// Maximum length of a citation id (UUIDs are 36).
pub const MAX_CITATION_ID_CHARS: usize = 120;
/// Maximum length of a draft id.
pub const MAX_DRAFT_ID_CHARS: usize = 200;

const CREATE_CITATIONS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS draft_citations (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    draft_id TEXT NOT NULL,\n\
    paper_id TEXT NOT NULL,\n\
    marker TEXT NOT NULL,\n\
    cited_key TEXT,\n\
    prefix TEXT,\n\
    suffix TEXT,\n\
    locator TEXT,\n\
    created_at TEXT\n\
);";

/// Columns the read path needs; a table missing one is a typed storage error.
const CITATION_COLUMNS: &[&str] = &[
    "id",
    "project_id",
    "draft_id",
    "paper_id",
    "marker",
    "cited_key",
    "prefix",
    "suffix",
    "locator",
    "created_at",
];

/// `CitationNode` from the contract.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationNode {
    pub id: String,
    pub paper_id: String,
    /// `[P<n>]` by default; clients may override the exact rendered marker.
    pub marker: String,
    /// BibTeX-style citation key (`wang2024perovskite`).
    pub key: String,
    pub prefix: String,
    pub suffix: String,
    /// Page/locator, e.g. `p. 12`.
    pub locator: String,
    pub created_at: String,
}

/// The `citation` object accepted by `drafts.saveCitation`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationInput {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub paper_id: Option<String>,
    #[serde(default)]
    pub marker: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
    #[serde(default)]
    pub locator: Option<String>,
}

/// A validated citation ready to be stored. `marker == None` means "default to
/// `[P<n>]` from the paper's position in `papers.list`".
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedCitation {
    pub id: Option<String>,
    pub paper_id: String,
    pub marker: Option<String>,
    pub key: String,
    pub prefix: String,
    pub suffix: String,
    pub locator: String,
}

/// `drafts.citations` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
}

/// `drafts.saveCitation` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCitationParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub citation: Option<CitationInput>,
}

/// `drafts.deleteCitation` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteCitationParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub id: String,
}

/// `drafts.citations` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CitationsResult {
    pub citations: Vec<CitationNode>,
}

/// `drafts.saveCitation` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveCitationResult {
    pub citation: CitationNode,
    pub citations: Vec<CitationNode>,
}

/// `drafts.deleteCitation` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteCitationResult {
    pub deleted: bool,
    pub citations: Vec<CitationNode>,
}

/// Validate the `{ projectId, draftId }` pair shared by the three methods.
pub fn validate_draft_params(
    project_id: &str,
    draft_id: &str,
) -> Result<(String, String), CoreError> {
    let project_id = crate::drafts::validate_project_id(project_id)?;
    let draft_id = draft_id.trim();
    if draft_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.draftId must be a non-empty string",
        ));
    }
    if draft_id.chars().count() > MAX_DRAFT_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.draftId must be at most {MAX_DRAFT_ID_CHARS} characters"
        )));
    }
    Ok((project_id, draft_id.to_string()))
}

/// Validate `drafts.citations`.
pub fn validate_citations(params: CitationsParams) -> Result<(String, String), CoreError> {
    validate_draft_params(&params.project_id, &params.draft_id)
}

/// Validate `drafts.deleteCitation`.
pub fn validate_delete(
    params: DeleteCitationParams,
) -> Result<(String, String, String), CoreError> {
    let (project_id, draft_id) = validate_draft_params(&params.project_id, &params.draft_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.id must be a non-empty string",
        ));
    }
    if id.chars().count() > MAX_CITATION_ID_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.id must be at most {MAX_CITATION_ID_CHARS} characters"
        )));
    }
    Ok((project_id, draft_id, id.to_string()))
}

/// Validate and normalize `drafts.saveCitation`.
pub fn validate_save(
    params: SaveCitationParams,
) -> Result<(String, String, ValidatedCitation), CoreError> {
    let (project_id, draft_id) = validate_draft_params(&params.project_id, &params.draft_id)?;
    let input = params
        .citation
        .ok_or_else(|| CoreError::invalid_params("params.citation is required"))?;

    let paper_id = match input.paper_id.as_deref() {
        Some(value) if !value.trim().is_empty() => value.trim().to_string(),
        _ => {
            return Err(CoreError::invalid_params(
                "params.citation.paperId must be a non-empty string",
            ))
        }
    };

    let id = normalize_optional(input.id.as_deref());
    if let Some(id) = id.as_deref() {
        if id.chars().count() > MAX_CITATION_ID_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.citation.id must be at most {MAX_CITATION_ID_CHARS} characters"
            )));
        }
    }

    Ok((
        project_id,
        draft_id,
        ValidatedCitation {
            id,
            paper_id,
            marker: trim_capped(input.marker.as_deref()),
            key: trim_capped(input.key.as_deref()).unwrap_or_default(),
            prefix: trim_capped(input.prefix.as_deref()).unwrap_or_default(),
            suffix: trim_capped(input.suffix.as_deref()).unwrap_or_default(),
            locator: trim_capped(input.locator.as_deref()).unwrap_or_default(),
        },
    ))
}

/// Create the `draft_citations` table and its index. Idempotent.
pub fn ensure_citations_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_CITATIONS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create draft_citations: {err}")))?;
    let columns = table_columns(conn, "draft_citations")?;
    let missing: Vec<&str> = CITATION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing draft_citations table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_citations_draft \
         ON draft_citations(project_id, draft_id, created_at);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index draft_citations: {err}")))?;
    Ok(())
}

/// Read one draft's citation nodes in insertion order. A profile without the table has
/// no citations; the read never creates the table.
pub fn list_citations(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<Vec<CitationNode>, CoreError> {
    let columns = table_columns(conn, "draft_citations")?;
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let missing: Vec<&str> = CITATION_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing draft_citations table is missing required column(s): {}",
            missing.join(", ")
        )));
    }

    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(id, ''), COALESCE(paper_id, ''), COALESCE(marker, ''), \
             COALESCE(cited_key, ''), COALESCE(prefix, ''), COALESCE(suffix, ''), \
             COALESCE(locator, ''), COALESCE(created_at, '') \
             FROM draft_citations WHERE project_id = ?1 AND draft_id = ?2 \
             ORDER BY COALESCE(created_at, '') ASC, id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot query draft_citations: {err}")))?;
    let rows = stmt
        .query_map(rusqlite::params![project_id, draft_id], |row| {
            Ok(CitationNode {
                id: row.get(0)?,
                paper_id: row.get(1)?,
                marker: row.get(2)?,
                key: row.get(3)?,
                prefix: row.get(4)?,
                suffix: row.get(5)?,
                locator: row.get(6)?,
                created_at: row.get(7)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query draft_citations: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read citation row: {err}")))
}

/// Create or update one citation node, then return the stored record and the draft list.
///
/// The draft and the cited paper must both exist (an unknown paper is `not_found`); an
/// existing citation id owned by another draft is `invalid_params`.
pub fn save_citation(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    citation: ValidatedCitation,
) -> Result<SaveCitationResult, CoreError> {
    if !draft_exists(conn, project_id, draft_id)? {
        return Err(CoreError::not_found(format!("draft not found: {draft_id}")));
    }
    let position =
        papers::paper_position(conn, project_id, &citation.paper_id)?.ok_or_else(|| {
            CoreError::not_found(format!(
                "paper not found in the native database: {}",
                citation.paper_id
            ))
        })?;
    ensure_citations_schema(conn)?;

    let now = now_iso8601();
    let id = citation
        .id
        .clone()
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let marker = citation.marker.unwrap_or_else(|| format!("[P{position}]"));

    let owner: Option<(String, String)> = conn
        .query_row(
            "SELECT project_id, draft_id FROM draft_citations WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read citation owner: {err}")))?;

    match owner {
        Some((owner_project, owner_draft))
            if owner_project != project_id || owner_draft != draft_id =>
        {
            return Err(CoreError::invalid_params(format!(
                "citation id is already used by another draft: {id}"
            )));
        }
        Some(_) => {
            conn.execute(
                "UPDATE draft_citations SET paper_id = ?2, marker = ?3, cited_key = ?4, \
                 prefix = ?5, suffix = ?6, locator = ?7, \
                 created_at = CASE WHEN COALESCE(created_at, '') = '' THEN ?8 ELSE created_at END \
                 WHERE id = ?1 AND project_id = ?9 AND draft_id = ?10",
                rusqlite::params![
                    id,
                    citation.paper_id,
                    marker,
                    citation.key,
                    citation.prefix,
                    citation.suffix,
                    citation.locator,
                    now,
                    project_id,
                    draft_id,
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot update citation: {err}")))?;
        }
        None => {
            conn.execute(
                "INSERT INTO draft_citations \
                 (id, project_id, draft_id, paper_id, marker, cited_key, prefix, suffix, \
                  locator, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                rusqlite::params![
                    id,
                    project_id,
                    draft_id,
                    citation.paper_id,
                    marker,
                    citation.key,
                    citation.prefix,
                    citation.suffix,
                    citation.locator,
                    now,
                ],
            )
            .map_err(|err| CoreError::storage(format!("cannot insert citation: {err}")))?;
        }
    }

    let citations = list_citations(conn, project_id, draft_id)?;
    let citation = citations
        .iter()
        .find(|candidate| candidate.id == id)
        .cloned()
        .ok_or_else(|| {
            CoreError::internal("citation was written but could not be read back".to_string())
        })?;
    Ok(SaveCitationResult {
        citation,
        citations,
    })
}

/// Delete one citation node. Unknown ids are idempotent (`deleted: false`), never an error.
pub fn delete_citation(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
    id: &str,
) -> Result<DeleteCitationResult, CoreError> {
    let columns = table_columns(conn, "draft_citations")?;
    if columns.is_empty() {
        return Ok(DeleteCitationResult::default());
    }
    let deleted = conn
        .execute(
            "DELETE FROM draft_citations WHERE id = ?1 AND project_id = ?2 AND draft_id = ?3",
            rusqlite::params![id, project_id, draft_id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete citation: {err}")))?
        > 0;
    Ok(DeleteCitationResult {
        deleted,
        citations: list_citations(conn, project_id, draft_id)?,
    })
}

fn draft_exists(conn: &Connection, project_id: &str, draft_id: &str) -> Result<bool, CoreError> {
    let columns = table_columns(conn, "drafts")?;
    if columns.is_empty() {
        return Ok(false);
    }
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM drafts WHERE id = ?1 AND project_id = ?2",
            rusqlite::params![draft_id, project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("cannot read draft: {err}")))?;
    Ok(count > 0)
}

fn normalize_optional(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Trim and cap a user string; blanks become `None` so the caller can apply a default.
fn trim_capped(value: Option<&str>) -> Option<String> {
    let trimmed = normalize_optional(value)?;
    if trimmed.chars().count() <= MAX_CITATION_TEXT_CHARS {
        Some(trimmed)
    } else {
        Some(trimmed.chars().take(MAX_CITATION_TEXT_CHARS).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citation_text_is_trimmed_and_capped() {
        assert_eq!(trim_capped(Some("  see ")).as_deref(), Some("see"));
        assert_eq!(trim_capped(Some("   ")), None);
        let long = "x".repeat(MAX_CITATION_TEXT_CHARS + 10);
        assert_eq!(
            trim_capped(Some(&long)).unwrap_or_default().chars().count(),
            MAX_CITATION_TEXT_CHARS
        );
    }

    #[test]
    fn a_citation_requires_a_paper() {
        let params = SaveCitationParams {
            project_id: "p".into(),
            draft_id: "d".into(),
            citation: Some(CitationInput::default()),
        };
        assert!(validate_save(params).is_err());
    }
}

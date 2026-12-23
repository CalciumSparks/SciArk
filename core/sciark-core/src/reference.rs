//! External reference check: look up a DOI/title/query in public metadata and return
//! candidate matches as hints only. Nothing is written into the bibliography; a project-
//! scoped call stores the lookup as a discovery report when the caller asks for it.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::literature::{self, SearchParams};
use crate::workspace::{self, SaveReportParams};

/// Schema tag reported by `reference.check`.
pub const REFERENCE_CHECK_SCHEMA: &str = "sciark-reference-check@1";
/// Boundary notice included in every response.
pub const REFERENCE_BOUNDARY: &str =
    "仅作线索提示：匹配结果来自公开元数据，需人工核对原文；不会自动写入或补造参考文献。";
/// Maximum DOI length.
pub const MAX_DOI_CHARS: usize = 200;
/// Maximum title length.
pub const MAX_TITLE_CHARS: usize = 500;
/// Maximum query length.
pub const MAX_QUERY_CHARS: usize = 500;
/// Maximum saved report query length.
const MAX_REPORT_QUERY_CHARS: usize = 1000;
/// Maximum number of candidates returned by the lookup.
const MAX_CANDIDATES: usize = 5;

/// Params of `reference.check`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceCheckParams {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub query: Option<String>,
}

/// One candidate returned by the external lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceCandidate {
    pub index: i64,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub venue: String,
    pub doi: Option<String>,
    pub url: Option<String>,
    pub source: String,
    pub r#match: String,
}

/// Normalized validated lookup input.
#[derive(Debug, Clone)]
pub struct ValidatedReferenceCheck {
    pub project_id: String,
    pub doi: String,
    pub title: String,
    pub query: String,
    pub query_text: String,
}

/// Validate the lookup params before any network I/O.
pub fn validate(params: &ReferenceCheckParams) -> Result<ValidatedReferenceCheck, CoreError> {
    let project_id = params
        .project_id
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if project_id.chars().count() > crate::drafts::MAX_DRAFT_ID_CHARS {
        return Err(CoreError::invalid_params("projectId is too long"));
    }
    let doi = params
        .doi
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let title = params
        .title
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let query = params
        .query
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    if doi.chars().count() > MAX_DOI_CHARS {
        return Err(CoreError::invalid_params(format!(
            "doi must be at most {MAX_DOI_CHARS} characters"
        )));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "title must be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "query must be at most {MAX_QUERY_CHARS} characters"
        )));
    }
    if doi.is_empty() && title.is_empty() && query.is_empty() {
        return Err(CoreError::invalid_params(
            "one of doi, title or query is required",
        ));
    }
    let query_text = if !query.is_empty() {
        query.clone()
    } else if !doi.is_empty() {
        doi.clone()
    } else {
        title.clone()
    };
    if query_text.chars().count() < 2 {
        return Err(CoreError::invalid_params(
            "query must be at least 2 characters",
        ));
    }
    let normalized_doi = literature::normalize_doi(&doi).unwrap_or_default();
    Ok(ValidatedReferenceCheck {
        project_id,
        doi: normalized_doi,
        title,
        query,
        query_text,
    })
}

/// Classify how a candidate matches the supplied DOI/title.
pub fn classify_reference_match(
    provided_doi: Option<&str>,
    provided_title: Option<&str>,
    candidate_doi: Option<&str>,
    candidate_title: &str,
) -> &'static str {
    let normalized_provided_doi = provided_doi
        .and_then(literature::normalize_doi)
        .unwrap_or_default();
    if !normalized_provided_doi.is_empty() {
        if let Some(candidate_doi) = candidate_doi.and_then(literature::normalize_doi) {
            if candidate_doi == normalized_provided_doi {
                return "doi_match";
            }
        }
    }
    let provided_title = provided_title.map(str::trim).unwrap_or("");
    if !provided_title.is_empty() {
        let provided_key = literature::normalize_title_key(provided_title);
        let candidate_key = literature::normalize_title_key(candidate_title);
        if !provided_key.is_empty() && provided_key == candidate_key {
            return "title_match";
        }
    }
    "unconfirmed"
}

/// `reference.check`: look up public metadata and return hint candidates.
///
/// `conn` must be supplied when `projectId` is non-empty so the lookup can be saved as a
/// discovery report. Validation happens before any network request.
pub fn check(conn: Option<&Connection>, params: ReferenceCheckParams) -> Result<Value, CoreError> {
    let validated = validate(&params)?;
    if !validated.project_id.is_empty() && conn.is_none() {
        return Err(CoreError::invalid_params(
            "projectId requires a database connection",
        ));
    }
    let search_params = SearchParams {
        query: validated.query_text.chars().take(MAX_QUERY_CHARS).collect(),
        sources: vec!["crossref", "arxiv"],
        limit: MAX_CANDIDATES,
    };
    let result = literature::search(&search_params)?;
    let provided_doi = Some(validated.doi.as_str()).filter(|doi| !doi.is_empty());
    let provided_title = Some(validated.title.as_str()).filter(|title| !title.is_empty());
    let candidates: Vec<ReferenceCandidate> = result
        .results
        .into_iter()
        .enumerate()
        .map(|(index, record)| {
            let r#match = classify_reference_match(
                provided_doi,
                provided_title,
                record.doi.as_deref(),
                &record.title,
            )
            .to_string();
            ReferenceCandidate {
                index: index as i64,
                title: record.title,
                authors: record.authors,
                year: record.year,
                venue: record.venue,
                doi: record.doi,
                url: record.url,
                source: record.source,
                r#match,
            }
        })
        .collect();
    let saved_report_id: Option<String> = if validated.project_id.is_empty() {
        None
    } else {
        let conn = conn
            .ok_or_else(|| CoreError::invalid_params("projectId requires a database connection"))?;
        let saved = workspace::save_report(
            conn,
            SaveReportParams {
                project_id: Some(validated.project_id.clone()),
                kind: "search".to_string(),
                query: validated
                    .query_text
                    .chars()
                    .take(MAX_REPORT_QUERY_CHARS)
                    .collect(),
                payload: json!({
                    "purpose": "reference_check",
                    "doi": validated.doi,
                    "title": validated.title,
                    "candidates": candidates,
                    "reports": result.reports,
                }),
            },
        )?;
        saved["report"]["id"].as_str().map(str::to_string)
    };
    Ok(json!({
        "schema": REFERENCE_CHECK_SCHEMA,
        "query": validated.query_text,
        "doi": validated.doi,
        "title": validated.title,
        "candidates": candidates,
        "reports": result.reports,
        "savedReportId": saved_report_id,
        "boundary": REFERENCE_BOUNDARY
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_normalizes_doi_and_title() {
        assert_eq!(
            classify_reference_match(
                Some("https://doi.org/10.1000/ABC"),
                None,
                Some("10.1000/abc"),
                "Different title"
            ),
            "doi_match"
        );
        assert_eq!(
            classify_reference_match(
                None,
                Some("A Study: On Flows"),
                Some("10.1000/xyz"),
                "a study on flows"
            ),
            "title_match"
        );
        assert_eq!(
            classify_reference_match(None, Some("Nope"), None, "Other"),
            "unconfirmed"
        );
    }

    #[test]
    fn validation_rejects_empty_and_short_queries() {
        assert!(validate(&ReferenceCheckParams::default()).is_err());
        assert!(validate(&ReferenceCheckParams {
            query: Some("x".to_string()),
            ..ReferenceCheckParams::default()
        })
        .is_err());
    }
}

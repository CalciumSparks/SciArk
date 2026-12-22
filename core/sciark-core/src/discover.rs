//! Shared discovery-report model and validation helpers (0.23 / Phase 1).
//!
//! [`crate::workspace::save_report`] and [`crate::workspace::list_reports`] persist
//! exportable discovery reports in the `discovery_reports` table created by migration
//! `004_discovery_reports`. This module owns the pure validation rules and the wire shape
//! so they can be unit-tested without a database:
//!
//! - `kind` must be one of [`REPORT_KINDS`];
//! - `query` is trimmed and capped at [`MAX_REPORT_QUERY_CHARS`] characters;
//! - `payload` must be a JSON object whose serialization is at most
//!   [`MAX_REPORT_PAYLOAD_BYTES`] bytes;
//! - `projectId` is optional, trimmed, and when non-empty must name an existing project.
//!
//! Reports are local audit data; the core never uploads or interprets them.

use serde::Serialize;
use serde_json::Value;

use crate::error::CoreError;

/// Allowed `kind` values for saved discovery reports.
pub const REPORT_KINDS: [&str; 3] = ["search", "campus", "ai_rank"];
/// Maximum characters accepted for the report `query` field.
pub const MAX_REPORT_QUERY_CHARS: usize = 1000;
/// Maximum serialized byte length accepted for the report `payload` object.
pub const MAX_REPORT_PAYLOAD_BYTES: usize = 200_000;
/// Default row count for `discover.reports.list`.
pub const DEFAULT_REPORT_LIMIT: i64 = 20;
/// Maximum row count for `discover.reports.list`.
pub const MAX_REPORT_LIMIT: i64 = 100;

/// One stored discovery report as returned by save/list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryReport {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub query: String,
    pub payload: Value,
    pub created_at: String,
}

fn validate_kind(raw: &str) -> Result<String, CoreError> {
    let kind = raw.trim();
    if !REPORT_KINDS.contains(&kind) {
        return Err(CoreError::invalid_params(format!(
            "kind must be one of {}",
            REPORT_KINDS.join(", ")
        )));
    }
    Ok(kind.to_string())
}

fn validate_query(raw: &str) -> Result<String, CoreError> {
    let query = raw.trim();
    if query.chars().count() > MAX_REPORT_QUERY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "query must be at most {MAX_REPORT_QUERY_CHARS} characters"
        )));
    }
    Ok(query.to_string())
}

fn validate_payload(payload: &Value) -> Result<String, CoreError> {
    if !payload.is_object() {
        return Err(CoreError::invalid_params("payload must be a JSON object"));
    }
    let encoded = serde_json::to_string(payload)
        .map_err(|err| CoreError::internal(format!("cannot encode report payload: {err}")))?;
    if encoded.len() > MAX_REPORT_PAYLOAD_BYTES {
        return Err(CoreError::invalid_params(format!(
            "payload must be at most {MAX_REPORT_PAYLOAD_BYTES} bytes when serialized"
        )));
    }
    Ok(encoded)
}

/// Trim an optional project id; blank/absent values mean "not project-scoped".
pub fn normalize_project_id(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

/// Validate and normalize the report inputs, returning `(projectId, kind, query, payloadJson)`.
/// A non-empty project id must pass [`crate::drafts::validate_project_id`]; existence is
/// checked by the caller that owns a database connection.
pub fn validate_report_fields(
    project_id: Option<&str>,
    kind: &str,
    query: &str,
    payload: &Value,
) -> Result<(String, String, String, String), CoreError> {
    let kind = validate_kind(kind)?;
    let query = validate_query(query)?;
    let encoded = validate_payload(payload)?;
    let project_id = match normalize_project_id(project_id) {
        Some(id) => crate::drafts::validate_project_id(&id)?,
        None => String::new(),
    };
    Ok((project_id, kind, query, encoded))
}

/// Clamp `limit` for `discover.reports.list` to `1..=100`, defaulting to 20.
pub fn normalize_limit(limit: Option<i64>) -> i64 {
    limit
        .unwrap_or(DEFAULT_REPORT_LIMIT)
        .clamp(1, MAX_REPORT_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report_fields_validate_kind_query_payload_and_project() {
        let payload = json!({"query": "graph", "reports": []});
        let (project, kind, query, encoded) =
            validate_report_fields(Some("  p1  "), " search ", " graph ", &payload)
                .expect("valid report");
        assert_eq!(project, "p1");
        assert_eq!(kind, "search");
        assert_eq!(query, "graph");
        assert!(encoded.contains("\"reports\":[]"));

        assert!(validate_report_fields(None, "other", "", &payload).is_err());
        assert!(validate_report_fields(None, "campus", &"x".repeat(1001), &payload).is_err());
        assert!(validate_report_fields(None, "ai_rank", "", &json!([1, 2])).is_err());
        let huge = json!({"blob": "a".repeat(MAX_REPORT_PAYLOAD_BYTES)});
        assert!(validate_report_fields(None, "search", "", &huge).is_err());
        let (blank_project, _, _, _) =
            validate_report_fields(Some("   "), "search", "", &payload).expect("blank project");
        assert_eq!(blank_project, "");
    }

    #[test]
    fn report_limit_is_clamped_and_defaults() {
        assert_eq!(normalize_limit(None), 20);
        assert_eq!(normalize_limit(Some(0)), 1);
        assert_eq!(normalize_limit(Some(5)), 5);
        assert_eq!(normalize_limit(Some(500)), 100);
    }
}

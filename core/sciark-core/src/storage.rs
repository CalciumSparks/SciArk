//! Typed, actionable `storage_error` details.
//!
//! Phase 1 reported `storage_error` as `{code, message}` only; a client could tell that
//! something was wrong but not whether the data directory was missing, read-only, or
//! the database file was corrupt. M2 enriches the error with `error.data`:
//!
//! ```json
//! {
//!   "dataDir": "C:\\Users\\x\\AppData\\Roaming\\SciArk",
//!   "dbPath": "C:\\Users\\x\\AppData\\Roaming\\SciArk\\sciark.db",
//!   "storage": { "kind": "permission_denied", "writable": false, "dbExists": true },
//!   "projects": [ ...recent-index projects, best effort... ]
//! }
//! ```
//!
//! Clients branch on `error.code == "storage_error"` and `error.data.storage.kind`; the
//! message stays an English diagnostic string for logs.

use std::fs;
use std::io::Write;
use std::path::Path;

use serde::Serialize;
use serde_json::json;

use crate::error::{CoreError, ErrorCode};
use crate::model::ProjectSummary;
use crate::paths::CorePaths;

/// Coarse failure class used by the recovery UI. Stable for contract v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageKind {
    /// The SQLite file (or its parent directory) exists but could not be opened.
    OpenFailed,
    /// The process is not allowed to create/write inside the data directory.
    PermissionDenied,
    /// The file is not a SQLite database, or a table lacks the columns the core needs.
    SchemaMissing,
    /// Opening succeeded but a query/migration failed.
    QueryFailed,
}

impl StorageKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            StorageKind::OpenFailed => "open_failed",
            StorageKind::PermissionDenied => "permission_denied",
            StorageKind::SchemaMissing => "schema_missing",
            StorageKind::QueryFailed => "query_failed",
        }
    }
}

/// Result of the writability probe. `writable == false` is the strongest signal that a
/// different data directory (e.g. `%LOCALAPPDATA%\SciArk`) should be offered.
pub fn probe_writable(data_dir: &Path) -> bool {
    if !data_dir.is_dir() {
        return false;
    }
    let probe = data_dir.join(format!(".sciark-write-probe-{}", std::process::id()));
    match fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
    {
        Ok(mut file) => {
            let wrote = file.write_all(b"sciark").is_ok();
            drop(file);
            let _ = fs::remove_file(&probe);
            wrote
        }
        Err(_) => false,
    }
}

/// Classify a storage failure from its message and the data-directory probe.
///
/// Kept deliberately conservative: the kinds are advisory. `permission_denied` is only
/// reported when the directory is demonstrably not writable, so a locked or missing
/// database is not misreported as an ACL problem.
pub fn classify(message: &str, writable: bool) -> StorageKind {
    let lower = message.to_ascii_lowercase();
    let schema_hint = lower.contains("not a database")
        || lower.contains("malformed")
        || lower.contains("no such table")
        || lower.contains("missing required column")
        || lower.contains("schema");
    if schema_hint {
        return StorageKind::SchemaMissing;
    }
    let permission_hint = lower.contains("permission denied")
        || lower.contains("access is denied")
        || lower.contains("拒绝访问")
        || lower.contains("operation not permitted");
    if permission_hint {
        return StorageKind::PermissionDenied;
    }
    let open_hint = lower.contains("unable to open")
        || lower.contains("cannot open")
        || lower.contains("cannot create database")
        || lower.contains("cannot create database directory");
    if open_hint {
        return if writable {
            StorageKind::OpenFailed
        } else {
            StorageKind::PermissionDenied
        };
    }
    StorageKind::QueryFailed
}

/// Attach the typed details to a `storage_error` (no-op for other codes and for errors
/// that already carry data).
pub fn attach_storage_data(
    error: CoreError,
    paths: &CorePaths,
    fallback_projects: Vec<ProjectSummary>,
) -> CoreError {
    if error.code() != ErrorCode::StorageError || error.data().is_some() {
        return error;
    }
    let writable = probe_writable(&paths.data_dir);
    let kind = classify(error.message(), writable);
    let db_exists = paths.db_path.exists();
    let data = json!({
        "dataDir": paths.data_dir.to_string_lossy(),
        "dbPath": paths.db_path.to_string_lossy(),
        "storage": {
            "kind": kind.as_str(),
            "writable": writable,
            "dbExists": db_exists,
        },
        "projects": fallback_projects,
    });
    error.with_data(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_failures_are_classified() {
        assert_eq!(
            classify(
                "cannot open database 'x': unable to open database file",
                false
            ),
            StorageKind::PermissionDenied
        );
        assert_eq!(
            classify("cannot open database 'x': disk I/O error", true),
            StorageKind::OpenFailed
        );
        assert_eq!(
            classify("file is not a database", true),
            StorageKind::SchemaMissing
        );
        assert_eq!(
            classify(
                "existing projects table is missing required column(s): title",
                true
            ),
            StorageKind::SchemaMissing
        );
        assert_eq!(
            classify("cannot insert project: locked", true),
            StorageKind::QueryFailed
        );
    }

    #[test]
    fn probe_is_false_for_missing_dirs_and_cleans_up() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(probe_writable(dir.path()));
        let missing = dir.path().join("missing");
        assert!(!probe_writable(&missing));
        // Probe file must not be left behind.
        let leftovers = fs::read_dir(dir.path())
            .expect("read")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".sciark-write-probe")
            })
            .count();
        assert_eq!(leftovers, 0);
    }
}

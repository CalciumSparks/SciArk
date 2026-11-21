//! Shared helpers for the `sciark-core` contract tests.
//!
//! Every test gets its own temporary data directory, so no test can touch the real
//! SciArk database (`%APPDATA%\SciArk\sciark.db` or equivalent).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sciark_core::{Core, CorePaths};

/// A core wired to a throwaway data directory.
pub struct TestCore {
    dir: tempfile::TempDir,
    core: Core,
}

impl TestCore {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("create temp data dir");
        let core = Core::new(CorePaths::new(dir.path(), dir.path().join("sciark.db")));
        Self { dir, core }
    }

    pub fn dir(&self) -> &Path {
        self.dir.path()
    }

    pub fn db_path(&self) -> PathBuf {
        self.dir.path().join("sciark.db")
    }

    /// Dispatch a request and return the C ABI status plus the decoded response.
    pub fn call(&self, method: &str, params: Value) -> (i32, Value) {
        let request = json!({ "id": "test-1", "method": method, "params": params });
        self.dispatch(&request.to_string())
    }

    pub fn dispatch(&self, request: &str) -> (i32, Value) {
        let outcome = self.core.dispatch(request);
        let value: Value = serde_json::from_str(&outcome.body).expect("core always returns JSON");
        (outcome.status, value)
    }

    /// Dispatch and require `ok: true`, returning the `result` value.
    pub fn ok(&self, method: &str, params: Value) -> Value {
        let (status, value) = self.call(method, params);
        assert_eq!(status, 0, "unexpected status for {method}: {value}");
        assert_eq!(value["ok"], true, "unexpected error for {method}: {value}");
        assert_eq!(value["id"], "test-1");
        value["result"].clone()
    }

    /// Dispatch and require `ok: false`, returning the stable error code.
    pub fn err(&self, method: &str, params: Value) -> String {
        let (status, value) = self.call(method, params);
        assert_eq!(status, 0, "method errors travel in the envelope: {value}");
        assert_eq!(
            value["ok"], false,
            "expected an error for {method}: {value}"
        );
        value["error"]["code"]
            .as_str()
            .unwrap_or_else(|| panic!("missing error code: {value}"))
            .to_string()
    }
}

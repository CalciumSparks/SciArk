//! M3.1 contract: `latex.status` and `latex.compile`.
//!
//! The compile tests use a throwaway shell stub instead of requiring a Tectonic
//! installation. The stub is selected through the same `SCIARK_TECTONIC` variable the
//! real client uses, so the public dispatcher path is exercised end to end.

use std::ffi::OsString;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::{json, Value};

use sciark_core::{latex, Core, CorePaths};

static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Serialize the tests that read or write Tectonic environment variables.
struct EnvGuard {
    _lock: MutexGuard<'static, ()>,
    previous_tectonic: Option<OsString>,
    previous_cache: Option<OsString>,
}

impl EnvGuard {
    fn apply(tectonic: Option<&Path>, cache: Option<&Path>) -> Self {
        let lock = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous_tectonic = std::env::var_os(latex::TECTONIC_ENV);
        let previous_cache = std::env::var_os(latex::TECTONIC_CACHE_ENV);

        match tectonic {
            Some(path) => std::env::set_var(latex::TECTONIC_ENV, path),
            None => std::env::remove_var(latex::TECTONIC_ENV),
        }
        match cache {
            Some(path) => std::env::set_var(latex::TECTONIC_CACHE_ENV, path),
            None => std::env::remove_var(latex::TECTONIC_CACHE_ENV),
        }

        Self {
            _lock: lock,
            previous_tectonic,
            previous_cache,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.previous_tectonic.take() {
            Some(value) => std::env::set_var(latex::TECTONIC_ENV, value),
            None => std::env::remove_var(latex::TECTONIC_ENV),
        }
        match self.previous_cache.take() {
            Some(value) => std::env::set_var(latex::TECTONIC_CACHE_ENV, value),
            None => std::env::remove_var(latex::TECTONIC_CACHE_ENV),
        }
    }
}

fn test_core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().expect("create temp data dir");
    let core = Core::new(CorePaths::new(dir.path(), dir.path().join("sciark.db")));
    (dir, core)
}

fn call(core: &Core, method: &str, params: Value) -> Value {
    let request = json!({ "id": "m3-1", "method": method, "params": params }).to_string();
    let outcome = core.dispatch(&request);
    assert_eq!(
        outcome.status, 0,
        "unexpected transport status: {outcome:?}"
    );
    serde_json::from_str(&outcome.body).expect("core always returns JSON")
}

#[test]
fn status_has_stable_shape_and_does_not_create_a_database() {
    let (dir, core) = test_core();
    let _env = EnvGuard::apply(None, None);

    let value = call(&core, "latex.status", json!({}));
    assert_eq!(value["ok"], true, "{value}");
    let status = &value["result"];
    for key in ["available", "engine", "binary", "cacheDir", "reason"] {
        assert!(status.get(key).is_some(), "missing {key}: {value}");
    }
    assert_eq!(status["engine"], latex::ENGINE);
    assert!(status["available"].is_boolean(), "{value}");
    assert!(!status["cacheDir"].as_str().expect("cacheDir").is_empty());
    if status["available"].as_bool().expect("available") {
        assert!(status["binary"].is_string(), "{value}");
        assert!(status["reason"].is_null(), "{value}");
    } else {
        assert!(status["binary"].is_null(), "{value}");
        assert!(!status["reason"].as_str().expect("reason").is_empty());
    }
    assert!(!dir.path().join("sciark.db").exists());
}

#[test]
fn compile_rejects_invalid_source_before_reaching_tectonic() {
    let (dir, core) = test_core();

    for params in [
        json!({}),
        json!({ "source": "" }),
        json!({ "source": "   \n\t " }),
        json!({ "source": 42 }),
        json!({ "source": "x".repeat(latex::MAX_SOURCE_CHARS + 1) }),
    ] {
        let value = call(&core, "latex.compile", params);
        assert_eq!(value["ok"], false, "{value}");
        assert_eq!(value["error"]["code"], "invalid_params", "{value}");
    }
    assert!(!dir.path().join("sciark.db").exists());
}

#[cfg(unix)]
fn stub_engine(dir: &Path) -> PathBuf {
    let script = dir.join("tectonic-stub.sh");
    fs::write(
        &script,
        r#"#!/bin/sh
outdir=""
tex=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --outdir) outdir="$2"; shift 2 ;;
    --keep-logs) shift ;;
    *) tex="$1"; shift ;;
  esac
done
if grep -q 'FAIL_MARKER' "$tex" 2>/dev/null; then
  printf '/tmp/main.tex:12: Undefined control sequence.\n' >&2
  printf '! LaTeX Error: File missing.sty not found.\n' >&2
  printf 'Overfull \\hbox (1.0pt too wide) in paragraph at lines 12--13\n' >&2
  exit 1
fi
printf '%%PDF-1.4\nstub pdf\n%%%%EOF\n' > "$outdir/main.pdf"
printf 'main log line\n' > "$outdir/main.log"
printf 'stdout line\n'
printf 'stderr line\n' >&2
"#,
    )
    .expect("write stub");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod stub");
    script
}

#[cfg(unix)]
#[test]
fn stub_tectonic_compiles_through_the_dispatcher() {
    let (dir, core) = test_core();
    let script = stub_engine(dir.path());
    let cache = dir.path().join("tectonic-cache");
    let _env = EnvGuard::apply(Some(&script), Some(&cache));

    let status = call(&core, "latex.status", json!({}));
    assert_eq!(status["result"]["available"], true, "{status}");
    assert_eq!(
        status["result"]["binary"],
        script.to_string_lossy().as_ref(),
        "{status}"
    );
    assert_eq!(
        status["result"]["cacheDir"],
        cache.to_string_lossy().as_ref()
    );
    assert!(status["result"]["reason"].is_null(), "{status}");

    let value = call(
        &core,
        "latex.compile",
        json!({
            "source": "\\documentclass{article}\\begin{document}Hello\\end{document}",
            "documentId": "draft-1",
        }),
    );
    assert_eq!(value["ok"], true, "{value}");
    let result = &value["result"];
    assert_eq!(result["compiled"], true, "{value}");
    assert_eq!(result["engine"], latex::ENGINE);
    assert!(
        result["pdfBase64"]
            .as_str()
            .expect("pdfBase64")
            .starts_with("JVBERi0"),
        "{value}"
    );
    assert!(result["log"].as_str().expect("log").contains("stdout line"));
    assert!(result["durationMs"].as_u64().is_some(), "{value}");
    assert_eq!(result["errors"].as_array().expect("errors").len(), 0);
}

#[cfg(unix)]
#[test]
fn stub_latex_failure_is_ok_true_with_log_and_errors() {
    let (dir, core) = test_core();
    let script = stub_engine(dir.path());
    let cache = dir.path().join("tectonic-cache");
    let _env = EnvGuard::apply(Some(&script), Some(&cache));

    let value = call(
        &core,
        "latex.compile",
        json!({ "source": "% FAIL_MARKER\n\\documentclass{article}" }),
    );
    assert_eq!(value["ok"], true, "{value}");
    let result = &value["result"];
    assert_eq!(result["compiled"], false, "{value}");
    assert!(result.get("pdfBase64").is_none(), "{value}");
    assert!(result["log"].as_str().expect("log").contains("main.tex:12"));
    let errors = result["errors"].as_array().expect("errors");
    assert!(errors.iter().any(|error| error["line"] == 12
        && error["message"]
            .as_str()
            .is_some_and(|message| message.contains("Undefined control sequence"))));
    assert!(errors.iter().any(|error| error.get("line").is_none()));
    assert!(!errors.iter().any(|error| error["message"]
        .as_str()
        .is_some_and(|message| message.to_ascii_lowercase().contains("overfull"))));
}

#[test]
fn missing_binary_is_engine_unavailable_with_a_reason() {
    let (dir, core) = test_core();
    let missing = dir.path().join("no-such-tectonic");
    let cache = dir.path().join("tectonic-cache");
    let _env = EnvGuard::apply(Some(&missing), Some(&cache));

    let status = call(&core, "latex.status", json!({}));
    assert_eq!(status["result"]["available"], false, "{status}");
    assert!(status["result"]["binary"].is_null(), "{status}");
    assert!(
        status["result"]["reason"]
            .as_str()
            .expect("reason")
            .contains("does not point to a file"),
        "{status}"
    );

    let value = call(&core, "latex.compile", json!({ "source": "hello" }));
    assert_eq!(value["ok"], false, "{value}");
    assert_eq!(value["error"]["code"], "engine_unavailable", "{value}");
    let reason = value["error"]["data"]["reason"]
        .as_str()
        .expect("structured reason");
    assert!(reason.contains("does not point to a file"), "{value}");
    assert!(!dir.path().join("sciark.db").exists());
}

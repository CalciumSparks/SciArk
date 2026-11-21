//! M3.1 optional desktop typesetting through Tectonic.
//!
//! `latex.status` never touches the database: it resolves the engine from
//! `SCIARK_TECTONIC` or `PATH` and reports the cache directory the compiler will use.
//! `latex.compile` writes the source to a throwaway directory, runs Tectonic without a
//! shell, and returns the PDF as base64 plus the log tail. A LaTeX failure is still an
//! `ok: true` result with `compiled: false`; only a missing engine or a timeout is a
//! transport error.

use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::CoreError;
use crate::paths::display_path;

/// Engine name reported by `latex.status` and `latex.compile`.
pub const ENGINE: &str = "tectonic";
/// Absolute-path override for the Tectonic executable.
pub const TECTONIC_ENV: &str = "SCIARK_TECTONIC";
/// Override for the persistent Tectonic bundle/cache directory.
pub const TECTONIC_CACHE_ENV: &str = "SCIARK_TECTONIC_CACHE";
/// Cache directory used below the SciArk data directory when no override is set.
pub const CACHE_DIR_NAME: &str = "tectonic-cache";
/// Contract limit for `latex.compile.params.source`.
pub const MAX_SOURCE_CHARS: usize = 1_500_000;
/// Contract compile timeout in seconds.
pub const TIMEOUT_SECS: u64 = 75;
/// Maximum number of characters retained from the end of a compile log.
pub const LOG_TAIL_CHARS: usize = 30_000;
/// Maximum parsed errors returned for one failed compile.
pub const MAX_ERRORS: usize = 12;
/// Maximum characters in one parsed error message.
pub const MAX_ERROR_MESSAGE_CHARS: usize = 500;

const DESKTOP_ONLY_REASON: &str = "typesetting is desktop-only in M3.1";
const COMPILE_TIMEOUT: Duration = Duration::from_secs(TIMEOUT_SECS);
static COMPILE_LOCK: Mutex<()> = Mutex::new(());

// Android never bundles Tectonic. The compile-time flag also lets a desktop build
// exercise the same unavailable status without carrying the engine.
const NO_TECTONIC: bool =
    cfg!(target_os = "android") || option_env!("SCIARK_NO_TECTONIC").is_some();

/// Result of `latex.status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexStatus {
    pub available: bool,
    pub engine: &'static str,
    /// Absolute path when the engine was resolved; `null` otherwise.
    pub binary: Option<String>,
    /// Directory that will receive Tectonic's cached bundle. Always non-empty.
    pub cache_dir: String,
    /// Why the engine is unavailable; `null` when `available` is true.
    pub reason: Option<String>,
}

/// One parsed error from a failed compile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LatexCompileError {
    /// Line in `main.tex`, when the log used the `main.tex:<line>:` form.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    pub message: String,
}

/// Result of `latex.compile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexCompileResult {
    pub compiled: bool,
    pub engine: &'static str,
    /// Standard base64 PDF, present only when `compiled` is true.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_base64: Option<String>,
    /// Tail of stdout + stderr + `main.log`.
    pub log: String,
    pub errors: Vec<LatexCompileError>,
    pub duration_ms: u64,
}

/// Parameters for `latex.compile`. `documentId` is accepted for correlation only.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexParams {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub document_id: Option<String>,
}

/// Resolve the engine and cache directory for `latex.status`.
pub fn status(data_dir: &Path) -> LatexStatus {
    status_with(data_dir, NO_TECTONIC)
}

fn status_with(data_dir: &Path, disabled: bool) -> LatexStatus {
    status_with_cache(disabled, cache_dir(data_dir))
}

fn status_with_cache(disabled: bool, cache_dir: PathBuf) -> LatexStatus {
    let cache = display_path(&cache_dir);
    if disabled {
        return LatexStatus {
            available: false,
            engine: ENGINE,
            binary: None,
            cache_dir: cache,
            reason: Some(DESKTOP_ONLY_REASON.to_string()),
        };
    }

    match resolve_binary() {
        Ok(binary) => LatexStatus {
            available: true,
            engine: ENGINE,
            binary: Some(display_path(&binary)),
            cache_dir: cache,
            reason: None,
        },
        Err(reason) => LatexStatus {
            available: false,
            engine: ENGINE,
            binary: None,
            cache_dir: cache,
            reason: Some(reason),
        },
    }
}

/// Validate `latex.compile` parameters and return the source to compile.
pub fn validate(params: LatexParams) -> Result<String, CoreError> {
    let LatexParams { source, .. } = params;
    if source.trim().is_empty() {
        return Err(CoreError::invalid_params(
            "latex.compile source must not be empty",
        ));
    }
    let chars = source.chars().count();
    if chars > MAX_SOURCE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "latex.compile source is too long: {chars} characters (limit {MAX_SOURCE_CHARS})"
        )));
    }
    Ok(source)
}

/// Compile a source string with the contract's 75 second timeout.
pub fn compile(status: &LatexStatus, source: &str) -> Result<LatexCompileResult, CoreError> {
    compile_with_timeout(status, source, COMPILE_TIMEOUT)
}

fn compile_with_timeout(
    status: &LatexStatus,
    source: &str,
    timeout: Duration,
) -> Result<LatexCompileResult, CoreError> {
    let binary = match (status.available, status.binary.as_deref()) {
        (true, Some(binary)) if !binary.is_empty() => PathBuf::from(binary),
        _ => {
            let reason = status
                .reason
                .clone()
                .unwrap_or_else(|| "the Tectonic binary is not resolved".to_string());
            return Err(engine_unavailable(reason));
        }
    };

    // One compile at a time per process: Tectonic's cache and output are not
    // designed for concurrent writers. `invoke()` constructs a fresh `Core` per
    // request, so this has to be a process-global lock.
    let _guard = COMPILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let cache_dir = PathBuf::from(&status.cache_dir);
    if let Err(err) = fs::create_dir_all(&cache_dir) {
        return Err(CoreError::internal(format!(
            "cannot create Tectonic cache directory {}: {err}",
            display_path(&cache_dir)
        )));
    }

    let output_dir = env::temp_dir().join(format!("sciark-latex-{}", uuid::Uuid::new_v4()));
    if let Err(err) = fs::create_dir(&output_dir) {
        return Err(CoreError::internal(format!(
            "cannot create LaTeX output directory {}: {err}",
            display_path(&output_dir)
        )));
    }
    let _cleanup = TempDirCleanup(output_dir.clone());

    let tex_path = output_dir.join("main.tex");
    if let Err(err) = fs::write(&tex_path, source) {
        return Err(CoreError::internal(format!(
            "cannot write {}: {err}",
            display_path(&tex_path)
        )));
    }

    let started = Instant::now();
    let mut command = Command::new(&binary);
    command
        .arg("--keep-logs")
        .arg("--outdir")
        .arg(&output_dir)
        .arg(&tex_path)
        .current_dir(&output_dir)
        .env("TECTONIC_CACHE_DIR", &cache_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return Err(engine_unavailable(format!(
                "cannot execute Tectonic at {}: {err}",
                display_path(&binary)
            )));
        }
    };

    let stdout_reader = child.stdout.take().map(spawn_reader);
    let stderr_reader = child.stderr.take().map(spawn_reader);

    let deadline = started + timeout;
    let mut timed_out = false;
    let mut wait_error = None;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(err) => {
                wait_error = Some(err);
                break;
            }
        }
        if Instant::now() >= deadline {
            timed_out = true;
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    if timed_out || wait_error.is_some() {
        let _ = child.kill();
        let _ = child.wait();
    } else {
        // `try_wait` already reaped the child; `wait` returns the cached status.
        let _ = child.wait();
    }

    let stdout = stdout_reader
        .map(|handle| handle.join().unwrap_or_default())
        .unwrap_or_default();
    let stderr = stderr_reader
        .map(|handle| handle.join().unwrap_or_default())
        .unwrap_or_default();
    let duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;

    if timed_out {
        return Err(CoreError::compile_timeout(format!(
            "Tectonic compilation timed out after {} seconds",
            timeout.as_secs_f64()
        )));
    }
    if let Some(err) = wait_error {
        return Err(CoreError::internal(format!(
            "cannot wait for Tectonic to finish: {err}"
        )));
    }

    let mut log = String::new();
    append_output(&mut log, &stdout);
    append_output(&mut log, &stderr);
    if let Ok(bytes) = fs::read(output_dir.join("main.log")) {
        append_output(&mut log, &bytes);
    }

    let pdf = match fs::read(output_dir.join("main.pdf")) {
        Ok(bytes) if !bytes.is_empty() => Some(bytes),
        _ => None,
    };
    let compiled = pdf.is_some();
    let mut errors = parse_errors(&log);
    if !compiled && errors.is_empty() {
        errors.push(LatexCompileError {
            line: None,
            message: "Tectonic did not produce a PDF.".to_string(),
        });
    }

    Ok(LatexCompileResult {
        compiled,
        engine: ENGINE,
        pdf_base64: pdf.map(|bytes| base64_encode(&bytes)),
        log: tail_chars(&log, LOG_TAIL_CHARS),
        errors,
        duration_ms,
    })
}

fn spawn_reader<R: Read + Send + 'static>(mut reader: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = reader.read_to_end(&mut bytes);
        bytes
    })
}

fn append_output(log: &mut String, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if !log.is_empty() && !log.ends_with('\n') {
        log.push('\n');
    }
    log.push_str(&String::from_utf8_lossy(bytes));
}

fn engine_unavailable(reason: impl Into<String>) -> CoreError {
    let reason = reason.into();
    CoreError::engine_unavailable(format!("Tectonic is not available: {reason}"))
        .with_data(json!({ "reason": reason }))
}

fn cache_dir(data_dir: &Path) -> PathBuf {
    env_path(TECTONIC_CACHE_ENV)
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join(CACHE_DIR_NAME))
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn resolve_binary() -> Result<PathBuf, String> {
    if let Some(path) = env_path(TECTONIC_ENV) {
        if !path.is_absolute() {
            return Err(format!(
                "{TECTONIC_ENV} must be an absolute path: {}",
                display_path(&path)
            ));
        }
        if !path.is_file() {
            return Err(format!(
                "{TECTONIC_ENV} does not point to a file: {}",
                display_path(&path)
            ));
        }
        if !is_executable(&path) {
            return Err(format!(
                "{TECTONIC_ENV} is not executable: {}",
                display_path(&path)
            ));
        }
        return Ok(path);
    }

    let Some(path_var) = env::var_os("PATH") else {
        return Err(format!(
            "tectonic was not found; set {TECTONIC_ENV} to an absolute path or add it to PATH"
        ));
    };
    for dir in env::split_paths(&path_var) {
        for name in executable_names() {
            let candidate = dir.join(name);
            if candidate.is_file() && is_executable(&candidate) {
                return Ok(candidate);
            }
        }
    }
    Err(format!(
        "tectonic was not found; set {TECTONIC_ENV} to an absolute path or add it to PATH"
    ))
}

fn executable_names() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &["tectonic.exe", "tectonic"]
    }
    #[cfg(not(target_os = "windows"))]
    {
        &["tectonic"]
    }
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn tail_chars(text: &str, max: usize) -> String {
    let len = text.chars().count();
    if len <= max {
        return text.to_string();
    }
    text.chars().skip(len - max).collect()
}

fn parse_errors(log: &str) -> Vec<LatexCompileError> {
    let mut errors = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for raw in log.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((number, message)) = parse_main_tex_line(line) {
            push_error(&mut errors, &mut seen, Some(number), message);
            continue;
        }
        if let Some(message) = line.strip_prefix("! ") {
            push_error(&mut errors, &mut seen, None, message);
        }
    }
    errors
}

/// Parse the `.../main.tex:12: message` form used by Tectonic.
fn parse_main_tex_line(line: &str) -> Option<(u64, &str)> {
    const MARKER: &str = "main.tex:";
    let start = line.find(MARKER)? + MARKER.len();
    let rest = &line[start..];
    let colon = rest.find(':')?;
    let digits = rest[..colon].trim();
    if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse().ok()?;
    Some((number, &rest[colon + 1..]))
}

fn push_error(
    errors: &mut Vec<LatexCompileError>,
    seen: &mut std::collections::HashSet<String>,
    line: Option<u64>,
    message: &str,
) {
    let message = clean_message(message);
    if message.is_empty() || is_warning(&message) {
        return;
    }
    let key = format!(
        "{}|{message}",
        line.map_or_else(String::new, |value| value.to_string())
    );
    if !seen.insert(key) || errors.len() >= MAX_ERRORS {
        return;
    }
    errors.push(LatexCompileError { line, message });
}

fn clean_message(message: &str) -> String {
    let collapsed = message.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(MAX_ERROR_MESSAGE_CHARS).collect()
}

fn is_warning(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.starts_with("missing character")
        || lower.starts_with("overfull")
        || lower.starts_with("underfull")
        || lower.starts_with("latex warning")
        || lower.starts_with("font warning")
        || (lower.starts_with("package ") && lower.contains("warning"))
        || (lower.starts_with("class ") && lower.contains("warning"))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);

        encoded.push(TABLE[(first >> 2) as usize] as char);
        encoded.push(TABLE[(((first & 0x03) << 4) | (second >> 4)) as usize] as char);
        if chunk.len() > 1 {
            encoded.push(TABLE[(((second & 0x0f) << 2) | (third >> 6)) as usize] as char);
        } else {
            encoded.push('=');
        }
        if chunk.len() > 2 {
            encoded.push(TABLE[(third & 0x3f) as usize] as char);
        } else {
            encoded.push('=');
        }
    }
    encoded
}

struct TempDirCleanup(PathBuf);

impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64_encode(&[0, 255, 1]), "AP8B");
    }

    #[test]
    fn parses_errors_and_filters_tex_warnings() {
        let log = "\
warning: something\n\
/path/main.tex:12: Undefined control sequence.\n\
! LaTeX Error: File `missing.sty' not found.\n\
Overfull \\hbox (1.0pt too wide) in paragraph at lines 12--13\n\
Missing character: There is no x in font nullfont!\n\
/path/main.tex:12: Undefined control sequence.\n\
/path/main.tex:42: Extra alignment tab has been changed to \\cr.\n";
        let errors = parse_errors(log);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert_eq!(errors[0].line, Some(12));
        assert_eq!(errors[0].message, "Undefined control sequence.");
        assert_eq!(errors[1].line, None);
        assert!(errors[1].message.contains("LaTeX Error"));
        assert_eq!(errors[2].line, Some(42));
    }

    #[test]
    fn caps_error_count_and_message_length() {
        let mut log = String::new();
        for index in 0..20 {
            log.push_str(&format!("main.tex:{index}: error number {index}\n"));
        }
        let long = "x".repeat(MAX_ERROR_MESSAGE_CHARS + 100);
        log.push_str(&format!("main.tex:99: {long}\n"));
        let errors = parse_errors(&log);
        assert_eq!(errors.len(), MAX_ERRORS);
        assert_eq!(errors[0].line, Some(0));
        assert_eq!(errors[11].line, Some(11));

        let long_errors = parse_errors(&format!("main.tex:1: {long}\n"));
        assert_eq!(long_errors.len(), 1);
        assert_eq!(
            long_errors[0].message.chars().count(),
            MAX_ERROR_MESSAGE_CHARS
        );
    }

    #[test]
    fn parses_main_tex_only_with_digits_and_colon() {
        assert_eq!(parse_main_tex_line("main.tex:7: bad"), Some((7, " bad")));
        assert_eq!(parse_main_tex_line("main.tex:x: bad"), None);
        assert_eq!(parse_main_tex_line("main.tex:7 bad"), None);
        assert_eq!(parse_main_tex_line("other.tex:7: bad"), None);
    }

    #[test]
    fn tail_chars_keeps_unicode_boundaries_and_limit() {
        assert_eq!(tail_chars("abc", 5), "abc");
        assert_eq!(tail_chars("abcde", 3), "cde");
        assert_eq!(tail_chars("汉字abc", 3), "abc");
        assert_eq!(tail_chars("汉字abc", 4), "字abc");
    }

    #[test]
    fn disabled_status_reports_desktop_only_reason() {
        let dir = tempdir().expect("tempdir");
        let status = status_with_cache(true, dir.path().join(CACHE_DIR_NAME));
        assert!(!status.available);
        assert_eq!(status.engine, ENGINE);
        assert!(status.binary.is_none());
        assert_eq!(status.reason.as_deref(), Some(DESKTOP_ONLY_REASON));
        assert_eq!(
            status.cache_dir,
            display_path(&dir.path().join(CACHE_DIR_NAME))
        );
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
if grep -q 'SLEEP_MARKER' "$tex" 2>/dev/null; then
  exec sleep 5
fi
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
    fn stub_status(dir: &Path) -> LatexStatus {
        let status = LatexStatus {
            available: true,
            engine: ENGINE,
            binary: Some(display_path(&stub_engine(dir))),
            cache_dir: display_path(&dir.join(CACHE_DIR_NAME)),
            reason: None,
        };
        status
    }

    #[cfg(unix)]
    #[test]
    fn stub_compile_returns_pdf_and_combined_log() {
        let dir = tempdir().expect("tempdir");
        let result = compile_with_timeout(
            &stub_status(dir.path()),
            "% hello\n",
            Duration::from_secs(5),
        )
        .expect("stub compile");
        assert!(result.compiled);
        assert_eq!(result.engine, ENGINE);
        assert!(result
            .pdf_base64
            .as_deref()
            .expect("pdf")
            .starts_with("JVBERi0"));
        assert!(result.log.contains("stdout line"), "{}", result.log);
        assert!(result.log.contains("stderr line"), "{}", result.log);
        assert!(result.log.contains("main log line"), "{}", result.log);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert!(result.duration_ms < 5_000);
    }

    #[cfg(unix)]
    #[test]
    fn stub_failure_is_a_result_with_parsed_errors() {
        let dir = tempdir().expect("tempdir");
        let result = compile_with_timeout(
            &stub_status(dir.path()),
            "% FAIL_MARKER\n",
            Duration::from_secs(5),
        )
        .expect("stub failure is ok:true");
        assert!(!result.compiled);
        assert!(result.pdf_base64.is_none());
        assert_eq!(result.errors[0].line, Some(12));
        assert!(result.errors[0]
            .message
            .contains("Undefined control sequence"));
        assert!(result
            .errors
            .iter()
            .any(|error| error.message.contains("LaTeX Error")));
        assert!(!result
            .errors
            .iter()
            .any(|error| error.message.to_ascii_lowercase().contains("overfull")));
        assert!(result.log.contains("main.tex:12"));
    }

    #[cfg(unix)]
    #[test]
    fn stub_timeout_returns_compile_timeout() {
        let dir = tempdir().expect("tempdir");
        let error = compile_with_timeout(
            &stub_status(dir.path()),
            "% SLEEP_MARKER\n",
            Duration::from_millis(150),
        )
        .expect_err("stub sleeps past the timeout");
        assert_eq!(error.code(), ErrorCode::CompileTimeout);
        assert!(error.message().contains("timed out"), "{}", error);
    }
}

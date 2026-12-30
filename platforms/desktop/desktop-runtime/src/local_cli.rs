//! Detection and non-interactive execution for locally installed agent CLIs (`claude` and
//! `codex`), ported from `SciArk.NativeCore/LocalCliRunner.cs`.
//!
//! User prompts are always piped over stdin and never interpolated into command-line arguments.

use crate::model_gateway::{ModelChatMessage, ModelChatResult, ModelProfileInput, ModelUsage};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use uuid::Uuid;

pub const AGENT_CLAUDE: &str = "claude";
pub const AGENT_CODEX: &str = "codex";
pub const DETECT_TIMEOUT_MS: u64 = 4_000;
pub const CHAT_TIMEOUT_MS: u64 = 120_000;
pub const CLAUDE_PATH_VAR: &str = "SCIARK_CLAUDE_CLI_PATH";
pub const CODEX_PATH_VAR: &str = "SCIARK_CODEX_CLI_PATH";

const MAX_STDOUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_STDERR_BYTES: usize = 64 * 1024;
const MAX_DIAGNOSTIC_CHARS: usize = 300;
#[cfg(windows)]
const WINDOWS_EXTENSIONS: &[&str] = &[".exe", ".cmd", ".bat", ".com"];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalCliStatus {
    pub agent: String,
    pub display_name: String,
    pub installed: bool,
    pub logged_in: bool,
    pub ready: bool,
    pub version: String,
    pub executable_path: String,
    pub detail: String,
}

pub fn normalize_agent(agent: &str) -> String {
    agent.trim().to_ascii_lowercase()
}

pub fn display_name_for(agent: &str) -> &'static str {
    match normalize_agent(agent).as_str() {
        AGENT_CLAUDE => "Claude Code",
        AGENT_CODEX => "Codex CLI",
        _ => "本地 CLI",
    }
}

pub fn sanitize_version(raw: &str) -> String {
    let first = raw
        .lines()
        .map(|line| {
            line.chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    first.chars().take(60).collect()
}

pub fn is_claude_logged_in(stdout: &str) -> bool {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        return val
            .as_object()
            .and_then(|o| o.get("loggedIn"))
            .and_then(Value::as_bool)
            == Some(true);
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    compact.to_ascii_lowercase().contains("\"loggedin\":true")
}

/// Sanitize CLI diagnostic text: collapse whitespace, strip common key prefixes, cap length.
pub fn sanitize_diagnostic(raw: &str) -> String {
    let collapsed = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.is_empty() {
        return String::new();
    }
    let redacted = redact_secrets(&collapsed);
    redacted.chars().take(MAX_DIAGNOSTIC_CHARS).collect()
}

fn redact_secrets(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let lower = token.to_ascii_lowercase();
            if lower.starts_with("sk-")
                || lower.starts_with("bearer")
                || lower.contains("api_key=")
                || lower.contains("token=")
            {
                "[已隐藏]".to_string()
            } else {
                token.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve the CLI executable path from explicit env override or `PATH`.
pub fn resolve_executable(agent: &str) -> Option<PathBuf> {
    let normalized = normalize_agent(agent);
    let override_var = match normalized.as_str() {
        AGENT_CLAUDE => CLAUDE_PATH_VAR,
        AGENT_CODEX => CODEX_PATH_VAR,
        _ => return None,
    };
    if let Ok(override_path) = std::env::var(override_var) {
        let trimmed = override_path.trim().trim_matches('"');
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            return if p.is_file() { Some(p) } else { None };
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        #[cfg(windows)]
        {
            for ext in WINDOWS_EXTENSIONS {
                let candidate = dir.join(format!("{normalized}{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        #[cfg(not(windows))]
        {
            let candidate = dir.join(&normalized);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Detect both supported local agent CLIs in parallel.
pub async fn detect_all() -> Vec<LocalCliStatus> {
    let (claude, codex) = tokio::join!(detect_agent(AGENT_CLAUDE), detect_agent(AGENT_CODEX));
    vec![claude, codex]
}

/// Probe one local CLI agent (`--version` and login status) with a 4-second timeout per step.
pub async fn detect_agent(agent: &str) -> LocalCliStatus {
    let normalized = normalize_agent(agent);
    let display = display_name_for(&normalized).to_string();
    if normalized != AGENT_CLAUDE && normalized != AGENT_CODEX {
        return LocalCliStatus {
            agent: normalized,
            display_name: display,
            installed: false,
            logged_in: false,
            ready: false,
            version: String::new(),
            executable_path: String::new(),
            detail: "不支持的本地 CLI Agent；仅支持 claude 或 codex。".to_string(),
        };
    }

    let Some(exe) = resolve_executable(&normalized) else {
        let missing = if normalized == AGENT_CLAUDE {
            "未找到命令 claude；请先安装并登录 Claude Code。"
        } else {
            "未找到命令 codex；请先安装并登录 Codex CLI。"
        };
        return LocalCliStatus {
            agent: normalized,
            display_name: display,
            installed: false,
            logged_in: false,
            ready: false,
            version: String::new(),
            executable_path: String::new(),
            detail: missing.to_string(),
        };
    };

    let exe_str = exe.to_string_lossy().to_string();
    let version_probe = run_cli_process(&exe, &["--version"], None, DETECT_TIMEOUT_MS).await;
    if version_probe.timed_out || version_probe.failed_to_start || version_probe.exit_code != 0 {
        let detail = if version_probe.timed_out {
            format!("已找到 {display}，但运行 --version 超时；请检查安装是否完整。")
        } else if version_probe.failed_to_start {
            format!("已找到 {display}，但无法启动；请检查安装是否完整。")
        } else {
            format!(
                "已找到 {display}，但 --version 返回错误（退出码 {}）；请检查安装是否完整。",
                version_probe.exit_code
            )
        };
        return LocalCliStatus {
            agent: normalized,
            display_name: display,
            installed: false,
            logged_in: false,
            ready: false,
            version: String::new(),
            executable_path: exe_str,
            detail,
        };
    }
    let version = sanitize_version(&version_probe.stdout);

    let login_args: &[&str] = if normalized == AGENT_CLAUDE {
        &["auth", "status"]
    } else {
        &["login", "status"]
    };
    let login_probe = run_cli_process(&exe, login_args, None, DETECT_TIMEOUT_MS).await;
    if login_probe.timed_out || login_probe.failed_to_start {
        let detail = if login_probe.timed_out {
            format!("已安装 {display}，但检测登录状态超时；请在终端确认已登录。")
        } else {
            format!("已安装 {display}，但无法检测登录状态；请在终端确认已登录。")
        };
        return LocalCliStatus {
            agent: normalized,
            display_name: display,
            installed: true,
            logged_in: false,
            ready: false,
            version,
            executable_path: exe_str,
            detail,
        };
    }

    let logged_in = if normalized == AGENT_CLAUDE {
        login_probe.exit_code == 0 && is_claude_logged_in(&login_probe.stdout)
    } else {
        login_probe.exit_code == 0
            && !login_probe
                .stdout
                .to_ascii_lowercase()
                .contains("not logged in")
            && !login_probe
                .stderr
                .to_ascii_lowercase()
                .contains("not logged in")
    };
    let detail = if logged_in {
        "已安装并已登录；调用会使用该 Agent 自己的登录凭据，并按 Agent 订阅或 API 计费。"
            .to_string()
    } else if normalized == AGENT_CLAUDE {
        "已安装但未登录；请在终端运行 claude auth login。".to_string()
    } else {
        "已安装但未登录；请在终端运行 codex login。".to_string()
    };

    LocalCliStatus {
        agent: normalized,
        display_name: display,
        installed: true,
        logged_in,
        ready: logged_in,
        version,
        executable_path: exe_str,
        detail,
    }
}

/// Build a `cmd.exe` argument vector for Windows `.cmd`/`.bat` wrappers.
pub fn build_windows_cmd_args(executable: &Path, args: &[&str]) -> Vec<String> {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(cmd_quote(&executable.to_string_lossy()));
    for arg in args {
        parts.push(cmd_quote(arg));
    }
    vec![
        "/d".to_string(),
        "/s".to_string(),
        "/c".to_string(),
        parts.join(" "),
    ]
}

fn cmd_quote(value: &str) -> String {
    let escaped = value.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

fn format_prompt_stdin(messages: &[ModelChatMessage]) -> String {
    let mut out = String::new();
    for msg in messages {
        let role = msg.role.trim();
        out.push_str(&format!("[{role}]\n{}\n\n", msg.content));
    }
    out
}

/// Invoke `claude` or `codex` in non-interactive mode, passing messages over stdin.
pub async fn chat_local_cli(
    profile: &ModelProfileInput,
    messages: &[ModelChatMessage],
) -> ModelChatResult {
    let started = Instant::now();
    let agent = profile
        .cli_agent
        .as_deref()
        .map(normalize_agent)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| normalize_agent(&profile.model));

    if agent != AGENT_CLAUDE && agent != AGENT_CODEX {
        return ModelChatResult::failure(
            "不支持的本地 CLI Agent；仅支持 claude 或 codex。".to_string(),
            started.elapsed().as_millis() as u64,
            None,
        );
    }
    if messages.is_empty() {
        return ModelChatResult::failure(
            "请求没有消息，未发送。".to_string(),
            started.elapsed().as_millis() as u64,
            None,
        );
    }
    let Some(exe) = resolve_executable(&agent) else {
        return ModelChatResult::failure(
            format!("未找到本地 CLI 命令：{agent}。"),
            started.elapsed().as_millis() as u64,
            None,
        );
    };

    let prompt = format_prompt_stdin(messages);
    if agent == AGENT_CLAUDE {
        let args = [
            "-p",
            "--output-format",
            "json",
            "--no-session-persistence",
            "--tools",
            "",
        ];
        let run = run_cli_process(&exe, &args, Some(&prompt), CHAT_TIMEOUT_MS).await;
        if run.timed_out {
            return ModelChatResult::failure(
                "本地 Claude Code 调用超时。".to_string(),
                started.elapsed().as_millis() as u64,
                None,
            );
        }
        if run.failed_to_start {
            return ModelChatResult::failure(
                "无法启动本地 Claude Code。".to_string(),
                started.elapsed().as_millis() as u64,
                None,
            );
        }
        parse_claude_output(
            &run.stdout,
            &run.stderr,
            Some(&profile.model),
            started.elapsed().as_millis() as u64,
            run.exit_code,
        )
    } else {
        let last_msg_file =
            std::env::temp_dir().join(format!("sciark-codex-{}.txt", Uuid::new_v4()));
        let last_msg_str = last_msg_file.to_string_lossy().to_string();
        let args = [
            "exec",
            "--json",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "--output-last-message",
            &last_msg_str,
            "-",
        ];
        let run = run_cli_process(&exe, &args, Some(&prompt), CHAT_TIMEOUT_MS).await;
        let from_file = std::fs::read_to_string(&last_msg_file).ok();
        let _ = std::fs::remove_file(&last_msg_file);
        if run.timed_out {
            return ModelChatResult::failure(
                "本地 Codex CLI 调用超时。".to_string(),
                started.elapsed().as_millis() as u64,
                None,
            );
        }
        if run.failed_to_start {
            return ModelChatResult::failure(
                "无法启动本地 Codex CLI。".to_string(),
                started.elapsed().as_millis() as u64,
                None,
            );
        }
        parse_codex_output(
            &run.stdout,
            from_file.as_deref(),
            Some(&profile.model),
            started.elapsed().as_millis() as u64,
            run.exit_code,
        )
    }
}

/// Pure parser for `claude -p --output-format json`.
pub fn parse_claude_output(
    stdout: &str,
    stderr: &str,
    profile_model: Option<&str>,
    elapsed_ms: u64,
    exit_code: i32,
) -> ModelChatResult {
    let fallback_model = profile_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(AGENT_CLAUDE)
        .to_string();

    let Ok(root) = serde_json::from_str::<Value>(stdout.trim()) else {
        let diag = sanitize_diagnostic(stderr);
        let suffix = if diag.is_empty() {
            String::new()
        } else {
            format!(" {diag}")
        };
        return ModelChatResult::failure(
            format!("本地 Claude Code 调用失败（退出码 {exit_code}）。{suffix}"),
            elapsed_ms,
            Some(exit_code),
        );
    };

    let is_error = root
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let subtype = root.get("subtype").and_then(Value::as_str).unwrap_or("");
    let result = root
        .get("result")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let stop_reason = root
        .get("stop_reason")
        .or_else(|| root.get("stopReason"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let model = root
        .get("model")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_model);
    let usage = parse_token_usage(root.get("usage"));

    if exit_code == 0
        && !is_error
        && !result.is_empty()
        && (subtype.is_empty() || subtype == "success")
    {
        return ModelChatResult {
            success: true,
            content: result,
            model,
            usage,
            finish_reason: stop_reason,
            status_code: Some(exit_code),
            elapsed_milliseconds: elapsed_ms,
            error: None,
        };
    }

    let raw_diag = if is_error || !result.is_empty() {
        result.as_str()
    } else {
        stderr
    };
    let diag = sanitize_diagnostic(raw_diag);
    let suffix = if diag.is_empty() {
        String::new()
    } else {
        format!(" {diag}")
    };
    let message = if exit_code != 0 {
        format!("本地 Claude Code 调用失败（退出码 {exit_code}）。{suffix}")
    } else if is_error {
        format!("本地 Claude Code 返回错误。{suffix}")
    } else {
        format!("本地 Claude Code 未返回有效结果。{suffix}")
    };
    ModelChatResult {
        success: false,
        content: String::new(),
        model,
        usage,
        finish_reason: stop_reason,
        status_code: Some(exit_code),
        elapsed_milliseconds: elapsed_ms,
        error: Some(message),
    }
}

/// Pure parser for `codex exec --json`. Prefers `last_message_file_content` when non-empty.
pub fn parse_codex_output(
    stdout: &str,
    last_message_file_content: Option<&str>,
    profile_model: Option<&str>,
    elapsed_ms: u64,
    exit_code: i32,
) -> ModelChatResult {
    let model = profile_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(AGENT_CODEX)
        .to_string();

    let from_file = last_message_file_content.unwrap_or("").trim();
    let has_file = !from_file.is_empty();
    let mut content = if has_file {
        from_file.to_string()
    } else {
        String::new()
    };
    let mut usage: Option<ModelUsage> = None;
    let mut last_error: Option<String> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let Ok(root) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(u) = parse_token_usage(root.get("usage")) {
            usage = Some(u);
        }
        let event_type = root
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if event_type == "item.completed" {
            if let Some(item) = root.get("item").and_then(Value::as_object) {
                let item_type = item
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    item_type.as_str(),
                    "agent_message" | "assistant_message" | "message"
                ) {
                    if !has_file {
                        if let Some(text) = item
                            .get("text")
                            .or_else(|| item.get("content"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            content = text.to_string();
                        }
                    }
                } else if item_type == "error" {
                    if let Some(err) = item
                        .get("message")
                        .or_else(|| item.get("text"))
                        .and_then(Value::as_str)
                    {
                        last_error = Some(err.to_string());
                    }
                }
            }
        } else if event_type == "agent_message" || event_type == "assistant_message" {
            if !has_file {
                if let Some(text) = root
                    .get("text")
                    .or_else(|| root.get("content"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    content = text.to_string();
                }
            }
        } else if event_type == "error" || event_type == "turn.failed" {
            let msg = root
                .get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .or_else(|| root.get("message"))
                .and_then(Value::as_str);
            if let Some(m) = msg.filter(|s| !s.trim().is_empty()) {
                last_error = Some(m.to_string());
            }
        } else if content.is_empty() {
            if let Some(r) = root
                .get("result")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                content = r.to_string();
            }
        }
    }

    if exit_code == 0 && !content.is_empty() {
        return ModelChatResult {
            success: true,
            content,
            model,
            usage,
            finish_reason: None,
            status_code: Some(exit_code),
            elapsed_milliseconds: elapsed_ms,
            error: None,
        };
    }

    let diag = last_error
        .as_deref()
        .map(sanitize_diagnostic)
        .unwrap_or_default();
    let suffix = if diag.is_empty() {
        String::new()
    } else {
        format!(" {diag}")
    };
    let message = if exit_code != 0 {
        format!("本地 Codex CLI 调用失败（退出码 {exit_code}）。{suffix}")
    } else {
        format!("本地 Codex CLI 未返回有效结果。{suffix}")
    };
    ModelChatResult {
        success: false,
        content: String::new(),
        model,
        usage,
        finish_reason: None,
        status_code: Some(exit_code),
        elapsed_milliseconds: elapsed_ms,
        error: Some(message),
    }
}

fn parse_token_usage(val: Option<&Value>) -> Option<ModelUsage> {
    let obj = val?.as_object()?;
    let prompt = obj.get("input_tokens").and_then(Value::as_u64);
    let completion = obj.get("output_tokens").and_then(Value::as_u64);
    if prompt.is_none() && completion.is_none() {
        return None;
    }
    let p = prompt.unwrap_or(0) as u32;
    let c = completion.unwrap_or(0) as u32;
    Some(ModelUsage {
        prompt_tokens: p,
        completion_tokens: c,
        total_tokens: p.saturating_add(c),
    })
}

struct CliRunOutput {
    stdout: String,
    stderr: String,
    exit_code: i32,
    timed_out: bool,
    failed_to_start: bool,
}

async fn run_cli_process(
    exe: &Path,
    args: &[&str],
    stdin_data: Option<&str>,
    timeout_ms: u64,
) -> CliRunOutput {
    let mut cmd = if cfg!(windows)
        && exe
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
            .unwrap_or(false)
    {
        let mut c = Command::new("cmd.exe");
        c.args(build_windows_cmd_args(exe, args));
        c
    } else {
        let mut c = Command::new(exe);
        c.args(args);
        c
    };

    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            return CliRunOutput {
                stdout: String::new(),
                stderr: String::new(),
                exit_code: -1,
                timed_out: false,
                failed_to_start: true,
            };
        }
    };

    if let Some(payload) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.as_bytes()).await;
            let _ = stdin.shutdown().await;
        }
    }

    let mut stdout_handle = child.stdout.take();
    let mut stderr_handle = child.stderr.take();

    let wait_future = async {
        let out_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(r) = stdout_handle.as_mut() {
                let mut limited = r.take(MAX_STDOUT_BYTES as u64);
                let _ = limited.read_to_end(&mut buf).await;
            }
            String::from_utf8_lossy(&buf).to_string()
        });
        let err_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(r) = stderr_handle.as_mut() {
                let mut limited = r.take(MAX_STDERR_BYTES as u64);
                let _ = limited.read_to_end(&mut buf).await;
            }
            String::from_utf8_lossy(&buf).to_string()
        });
        let status = child.wait().await;
        let stdout = out_task.await.unwrap_or_default();
        let stderr = err_task.await.unwrap_or_default();
        (status, stdout, stderr)
    };

    match tokio::time::timeout(Duration::from_millis(timeout_ms), wait_future).await {
        Ok((Ok(status), stdout, stderr)) => CliRunOutput {
            stdout,
            stderr,
            exit_code: status.code().unwrap_or(-1),
            timed_out: false,
            failed_to_start: false,
        },
        Ok((Err(_), stdout, stderr)) => CliRunOutput {
            stdout,
            stderr,
            exit_code: -1,
            timed_out: false,
            failed_to_start: true,
        },
        Err(_) => CliRunOutput {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: -1,
            timed_out: true,
            failed_to_start: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{env_lock, TempDir};

    #[test]
    fn parses_claude_login_and_json_output() {
        assert!(is_claude_logged_in(r#"{"loggedIn":true,"email":"a@b.c"}"#));
        assert!(!is_claude_logged_in(r#"{"loggedIn":false}"#));
        assert!(!is_claude_logged_in(""));

        let ok = parse_claude_output(
            r#"{"subtype":"success","is_error":false,"result":"hello world","model":"claude-3-7","usage":{"input_tokens":12,"output_tokens":5}}"#,
            "",
            Some("claude"),
            42,
            0,
        );
        assert!(ok.success);
        assert_eq!(ok.content, "hello world");
        assert_eq!(ok.model, "claude-3-7");
        assert_eq!(ok.usage.unwrap().total_tokens, 17);

        let fail = parse_claude_output(
            "not-json",
            "fatal api_key=secret123 sk-abcdef",
            Some("claude"),
            10,
            1,
        );
        assert!(!fail.success);
        let err = fail.error.unwrap();
        assert!(!err.contains("secret123"));
        assert!(!err.contains("sk-abcdef"));
    }

    #[test]
    fn parses_codex_jsonl_and_prefers_last_message_file() {
        let jsonl = [
            r#"{"type":"item.completed","item":{"type":"agent_message","text":"from-stream"}}"#,
            r#"{"usage":{"input_tokens":20,"output_tokens":10}}"#,
        ]
        .join("\n");

        let from_file = parse_codex_output(&jsonl, Some("from-file"), Some("codex"), 99, 0);
        assert!(from_file.success);
        assert_eq!(from_file.content, "from-file");
        assert_eq!(from_file.usage.unwrap().total_tokens, 30);

        let from_stream = parse_codex_output(&jsonl, None, Some("codex"), 50, 0);
        assert!(from_stream.success);
        assert_eq!(from_stream.content, "from-stream");
    }

    #[test]
    fn sanitizes_version_and_rejects_unknown_agent() {
        assert_eq!(
            sanitize_version("\nclaude 1.2.3\x07\nextra line"),
            "claude 1.2.3"
        );
        let rt = tokio::runtime::Runtime::new().unwrap();
        let st = rt.block_on(detect_agent("unknown-agent"));
        assert!(!st.installed);
        assert!(!st.ready);
    }

    #[cfg(unix)]
    #[test]
    fn detects_mock_claude_executable() {
        use std::os::unix::fs::PermissionsExt;
        let _guard = env_lock();
        let tmp = TempDir::new("mock-claude");
        let script = tmp.path().join("claude");
        std::fs::write(
            &script,
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo \"claude 9.9.9\"; exit 0; fi\nif [ \"$1\" = \"auth\" ]; then echo '{\"loggedIn\":true}'; exit 0; fi\nexit 1\n",
        )
        .unwrap();
        let mut perms = std::fs::metadata(&script).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script, perms).unwrap();

        let prev = std::env::var_os(CLAUDE_PATH_VAR);
        std::env::set_var(CLAUDE_PATH_VAR, &script);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let status = rt.block_on(detect_agent(AGENT_CLAUDE));
        match prev {
            Some(v) => std::env::set_var(CLAUDE_PATH_VAR, v),
            None => std::env::remove_var(CLAUDE_PATH_VAR),
        }

        assert!(status.installed);
        assert!(status.logged_in);
        assert!(status.ready);
        assert_eq!(status.version, "claude 9.9.9");
    }
}

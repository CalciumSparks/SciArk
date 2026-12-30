//! Compute job runner, path guard, runtime detector, and artifact scanner ported from
//! `JobPaths.cs`, `JobRuntime.cs`, `JobArtifactScanner.cs`, and `ComputeJobRunner.cs`.

use crate::data_dir;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex};

pub const JOBS_FOLDER_NAME: &str = "jobs";
pub const LOG_FILE_NAME: &str = "job.log";
pub const MAX_ARTIFACTS: usize = 200;
pub const MAX_ARTIFACT_NAME_CHARS: usize = 300;
pub const LOG_FLUSH_INTERVAL_MS: u64 = 250;
pub const DETECT_TIMEOUT_MS: u64 = 5_000;
pub const COMPUTE_SETTINGS_PATH_VAR: &str = "SCIARK_COMPUTE_SETTINGS_PATH";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobArtifact {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobRuntimeInfo {
    pub kind: String,
    pub display_name: String,
    pub available: bool,
    pub executable_path: String,
    pub prefix_arguments: Vec<String>,
    pub version: String,
    pub hint: String,
    pub is_manual: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobRuntimeSettings {
    #[serde(default)]
    pub python_path: Option<String>,
    #[serde(default)]
    pub r_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartJobInput {
    pub project_id: String,
    pub project_file_path: Option<String>,
    pub kind: String,
    pub title: String,
    pub script_path: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub timeout_seconds: Option<u64>,
    pub artifacts_dir: Option<String>,
}

/// Abstract gateway to `sciark-core` `jobs.create` / `jobs.update`.
pub trait JobGateway: Send + Sync {
    fn create_job(&self, project_id: &str, job_payload: Value) -> Result<Value, String>;
    fn update_job(&self, project_id: &str, job_id: &str, patch: Value) -> Result<Value, String>;
}

pub fn compute_settings_path() -> PathBuf {
    if let Ok(override_path) = std::env::var(COMPUTE_SETTINGS_PATH_VAR) {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    data_dir::local_app_data_dir()
        .join("SciArk")
        .join("compute.json")
}

pub fn load_runtime_settings() -> JobRuntimeSettings {
    let path = compute_settings_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<JobRuntimeSettings>(&s).ok())
        .unwrap_or_default()
}

pub fn save_runtime_settings(settings: &JobRuntimeSettings) -> Result<(), String> {
    let path = compute_settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建计算设置目录：{e}"))?;
    }
    let clean = JobRuntimeSettings {
        python_path: settings
            .python_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
        r_path: settings
            .r_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string),
    };
    let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("序列化设置失败：{e}"))?;
    fs::write(&path, json).map_err(|e| format!("保存计算运行时设置失败：{e}"))
}

// -----------------------------------------------------------------------------
// JobPaths
// -----------------------------------------------------------------------------

pub fn resolve_project_directory(
    project_id: &str,
    project_file_path: Option<&str>,
    data_dir: &str,
) -> PathBuf {
    if let Some(fp) = project_file_path.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(fp);
        if p.is_dir() {
            return p;
        }
        if p.is_file() {
            if let Some(parent) = p.parent() {
                return parent.to_path_buf();
            }
        }
    }
    PathBuf::from(data_dir).join("projects").join(project_id)
}

/// Strip Windows extended-length verbatim prefixes (`\\?\` / `//?/`) so canonicalized and
/// non-existent lexical paths compare identically on Windows.
fn strip_verbatim_prefix(raw: String) -> String {
    if let Some(rest) = raw
        .strip_prefix("//?/UNC/")
        .or_else(|| raw.strip_prefix("//?/unc/"))
    {
        format!("//{rest}")
    } else if let Some(rest) = raw.strip_prefix("//?/") {
        rest.to_string()
    } else {
        raw
    }
}

/// Normalize path segments lexically (handling both `/` and `\`) without requiring existence.
fn lexical_normalize(path: &Path) -> PathBuf {
    let raw = strip_verbatim_prefix(path.to_string_lossy().replace('\\', "/"));
    let mut out = PathBuf::new();
    for comp in Path::new(&raw).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Containment check preventing `..` escapes and sibling prefix confusion (`/proj` vs `/proj2`).
pub fn is_inside(root: &Path, candidate: &Path) -> bool {
    let norm_root = lexical_normalize(&if root.exists() {
        fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
    } else {
        root.to_path_buf()
    });
    let norm_cand = lexical_normalize(&if candidate.exists() {
        fs::canonicalize(candidate).unwrap_or_else(|_| candidate.to_path_buf())
    } else {
        candidate.to_path_buf()
    });

    let root_str = strip_verbatim_prefix(norm_root.to_string_lossy().replace('\\', "/"))
        .trim_end_matches('/')
        .to_string();
    let cand_str = strip_verbatim_prefix(norm_cand.to_string_lossy().replace('\\', "/"))
        .trim_end_matches('/')
        .to_string();

    if root_str.is_empty() || cand_str.is_empty() {
        return false;
    }

    let (r, c) = if cfg!(windows) {
        (root_str.to_ascii_lowercase(), cand_str.to_ascii_lowercase())
    } else {
        (root_str, cand_str)
    };

    c == r || c.starts_with(&format!("{r}/"))
}

pub fn resolve_script(project_dir: &Path, script_path: &str) -> Result<PathBuf, String> {
    let trimmed = script_path.trim();
    if trimmed.is_empty() {
        return Err("请选择任务脚本。".to_string());
    }
    let candidate = {
        let p = PathBuf::from(trimmed);
        if p.is_absolute() {
            lexical_normalize(&p)
        } else {
            lexical_normalize(&project_dir.join(p))
        }
    };
    if !is_inside(project_dir, &candidate) {
        return Err("脚本必须位于项目文件夹内。".to_string());
    }
    if !candidate.is_file() {
        return Err(format!("脚本不存在：{}", candidate.to_string_lossy()));
    }
    Ok(candidate)
}

pub fn resolve_artifacts_dir(
    project_dir: &Path,
    artifacts_dir: Option<&str>,
    job_id: &str,
) -> Result<PathBuf, String> {
    let candidate = match artifacts_dir.map(str::trim).filter(|s| !s.is_empty()) {
        None => project_dir.join(JOBS_FOLDER_NAME).join(job_id.trim()),
        Some(raw) => {
            let p = PathBuf::from(raw);
            if p.is_absolute() {
                lexical_normalize(&p)
            } else {
                lexical_normalize(&project_dir.join(p))
            }
        }
    };
    if !is_inside(project_dir, &candidate) {
        return Err("产物目录必须位于项目文件夹内。".to_string());
    }
    Ok(candidate)
}

pub fn run_directory(project_dir: &Path, job_id: &str) -> Result<PathBuf, String> {
    let safe_id = job_id.trim();
    if safe_id.is_empty()
        || safe_id.contains('/')
        || safe_id.contains('\\')
        || safe_id.contains(':')
        || safe_id == "."
        || safe_id == ".."
    {
        return Err("任务 id 不能包含路径分隔符。".to_string());
    }
    Ok(project_dir.join(JOBS_FOLDER_NAME).join(safe_id))
}

pub fn default_artifacts_relative_path(job_id: &str) -> String {
    format!("{JOBS_FOLDER_NAME}/{}", job_id.trim())
}

// -----------------------------------------------------------------------------
// Artifact Scanner
// -----------------------------------------------------------------------------

pub fn scan_artifacts(dir: &Path, exclude_rel: Option<&str>, max_items: usize) -> Vec<JobArtifact> {
    if !dir.is_dir() {
        return Vec::new();
    }
    let limit = max_items.clamp(1, MAX_ARTIFACTS);
    let excluded = exclude_rel
        .unwrap_or(LOG_FILE_NAME)
        .trim()
        .replace('\\', "/");

    let mut entries: Vec<(String, u64)> = Vec::new();
    walk_artifacts(dir, dir, &excluded, &mut entries);
    entries.sort_by(|a, b| {
        a.0.to_ascii_lowercase()
            .cmp(&b.0.to_ascii_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });
    entries
        .into_iter()
        .take(limit)
        .map(|(name, bytes)| JobArtifact { name, bytes })
        .collect()
}

fn walk_artifacts(root: &Path, current: &Path, excluded: &str, out: &mut Vec<(String, u64)>) {
    let Ok(read_dir) = fs::read_dir(current) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_artifacts(root, &path, excluded, out);
        } else if path.is_file() {
            let Ok(rel_path) = path.strip_prefix(root) else {
                continue;
            };
            let rel = rel_path.to_string_lossy().replace('\\', "/");
            if !excluded.is_empty() && rel.eq_ignore_ascii_case(excluded) {
                continue;
            }
            if rel.chars().count() > MAX_ARTIFACT_NAME_CHARS {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                out.push((rel, meta.len()));
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Runtime Detection
// -----------------------------------------------------------------------------

pub async fn detect_all_runtimes(settings: &JobRuntimeSettings) -> Vec<JobRuntimeInfo> {
    let (py, r) = tokio::join!(
        detect_python(settings.python_path.as_deref()),
        detect_r(settings.r_path.as_deref())
    );
    vec![py, r]
}

pub async fn detect_for_kind(kind: &str, settings: &JobRuntimeSettings) -> Option<JobRuntimeInfo> {
    match kind {
        "python" => Some(detect_python(settings.python_path.as_deref()).await),
        "r" => Some(detect_r(settings.r_path.as_deref()).await),
        _ => None,
    }
}

pub async fn detect_python(manual_path: Option<&str>) -> JobRuntimeInfo {
    const MISSING_HINT: &str =
        "未检测到 Python。请安装 Python 3（安装时勾选加入 PATH），或在「计算任务」面板里手动指定 python.exe 路径。";
    const MANUAL_HINT: &str = "手动指定的 Python 无法执行。请检查路径（应指向 python.exe）。";

    if let Some(manual) = manual_path.map(str::trim).filter(|s| !s.is_empty()) {
        return probe_runtime(
            "python",
            "Python",
            Path::new(manual),
            &[],
            true,
            MANUAL_HINT,
        )
        .await;
    }

    let candidates: &[(&str, &[&str])] = &[("python", &[]), ("python3", &[]), ("py", &["-3"])];
    for (cmd, prefix) in candidates {
        if let Some(exe) = resolve_on_path(cmd) {
            let info = probe_runtime("python", "Python", &exe, prefix, false, MISSING_HINT).await;
            if info.available {
                return info;
            }
        }
    }
    missing_runtime("python", "Python", MISSING_HINT)
}

pub async fn detect_r(manual_path: Option<&str>) -> JobRuntimeInfo {
    const MISSING_HINT: &str =
        "未检测到 Rscript。安装 R 后把 bin 目录加入 PATH，或在「计算任务」面板里手动指定 Rscript.exe 路径。";
    const MANUAL_HINT: &str = "手动指定的 Rscript 无法执行。请检查路径（应指向 Rscript.exe）。";

    if let Some(manual) = manual_path.map(str::trim).filter(|s| !s.is_empty()) {
        return probe_runtime("r", "Rscript", Path::new(manual), &[], true, MANUAL_HINT).await;
    }

    for cmd in ["Rscript", "Rscript.exe"] {
        if let Some(exe) = resolve_on_path(cmd) {
            let info = probe_runtime("r", "Rscript", &exe, &[], false, MISSING_HINT).await;
            if info.available {
                return info;
            }
        }
    }
    missing_runtime("r", "Rscript", MISSING_HINT)
}

fn missing_runtime(kind: &str, display_name: &str, hint: &str) -> JobRuntimeInfo {
    JobRuntimeInfo {
        kind: kind.to_string(),
        display_name: display_name.to_string(),
        available: false,
        executable_path: String::new(),
        prefix_arguments: Vec::new(),
        version: String::new(),
        hint: hint.to_string(),
        is_manual: false,
    }
}

fn resolve_on_path(command: &str) -> Option<PathBuf> {
    let p = PathBuf::from(command);
    if p.is_absolute() {
        return if p.is_file() { Some(p) } else { None };
    }
    let path_var = std::env::var_os("PATH")?;
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat", ".ps1"]
    } else {
        &[""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = dir.join(format!("{command}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

async fn probe_runtime(
    kind: &str,
    display_name: &str,
    exe: &Path,
    prefix: &[&str],
    is_manual: bool,
    fail_hint: &str,
) -> JobRuntimeInfo {
    let mut cmd = Command::new(exe);
    cmd.args(prefix)
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = tokio::time::timeout(Duration::from_millis(DETECT_TIMEOUT_MS), cmd.output()).await;
    let Ok(Ok(out)) = output else {
        return missing_runtime(kind, display_name, fail_hint);
    };
    if !out.status.success() {
        return missing_runtime(kind, display_name, fail_hint);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let text = if stdout.trim().is_empty() {
        stderr.as_ref()
    } else {
        stdout.as_ref()
    };
    let Some(version) = text.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return missing_runtime(kind, display_name, fail_hint);
    };
    JobRuntimeInfo {
        kind: kind.to_string(),
        display_name: display_name.to_string(),
        available: true,
        executable_path: exe.to_string_lossy().to_string(),
        prefix_arguments: prefix.iter().map(ToString::to_string).collect(),
        version: version.to_string(),
        hint: String::new(),
        is_manual,
    }
}

fn resolve_shell_command(script: &Path) -> (String, Vec<String>) {
    #[cfg(windows)]
    {
        let ext = script
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "ps1" {
            return (
                "powershell.exe".to_string(),
                vec![
                    "-NoProfile".to_string(),
                    "-ExecutionPolicy".to_string(),
                    "Bypass".to_string(),
                    "-File".to_string(),
                ],
            );
        }
        return ("cmd.exe".to_string(), vec!["/c".to_string()]);
    }
    #[cfg(not(windows))]
    {
        let _ = script;
        ("sh".to_string(), Vec::new())
    }
}

// -----------------------------------------------------------------------------
// ComputeJobRunner
// -----------------------------------------------------------------------------

#[derive(Default)]
pub struct ComputeJobRunner {
    project_gates: StdMutex<HashMap<String, Arc<Mutex<()>>>>,
    cancels: StdMutex<HashMap<String, oneshot::Sender<()>>>,
}

impl ComputeJobRunner {
    pub fn new() -> Self {
        Self::default()
    }

    fn project_gate(&self, project_id: &str) -> Arc<Mutex<()>> {
        let mut gates = self.project_gates.lock().unwrap_or_else(|e| e.into_inner());
        gates
            .entry(project_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Request cancellation of a running or queued job by ID.
    pub fn cancel(&self, job_id: &str) -> bool {
        let mut cancels = self.cancels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = cancels.remove(job_id) {
            let _ = tx.send(());
            true
        } else {
            false
        }
    }

    /// Validate input, create the queued ledger entry via `gateway`, and spawn execution.
    pub async fn start_job(
        self: &Arc<Self>,
        gateway: Arc<dyn JobGateway>,
        input: StartJobInput,
        data_dir: &str,
        settings: &JobRuntimeSettings,
    ) -> Result<Value, String> {
        let kind = input.kind.trim().to_ascii_lowercase();
        if !matches!(kind.as_str(), "python" | "r" | "shell") {
            return Err("不支持的任务类型；仅支持 python、r 或 shell。".to_string());
        }
        let title = input.title.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err("任务标题长度须在 1..120 之间。".to_string());
        }
        let timeout_seconds = input.timeout_seconds.unwrap_or(900).clamp(1, 86_400);

        let project_dir = resolve_project_directory(
            &input.project_id,
            input.project_file_path.as_deref(),
            data_dir,
        );
        if !project_dir.is_dir() {
            return Err(format!(
                "项目文件夹不存在：{}",
                project_dir.to_string_lossy()
            ));
        }
        let script_full = resolve_script(&project_dir, &input.script_path)?;
        let _ = resolve_artifacts_dir(&project_dir, input.artifacts_dir.as_deref(), "pending")?;

        let runtime = detect_for_kind(&kind, settings).await;
        if (kind == "python" || kind == "r") && !runtime.as_ref().is_some_and(|r| r.available) {
            return Err(runtime
                .map(|r| r.hint)
                .unwrap_or_else(|| "没有可用的运行时。".to_string()));
        }

        let job_payload = json!({
            "kind": kind,
            "title": title,
            "scriptPath": input.script_path.trim(),
            "args": input.args,
            "timeoutSeconds": timeout_seconds,
            "artifactsDir": input.artifacts_dir,
        });
        let created = gateway.create_job(&input.project_id, job_payload)?;
        let job_id = created
            .pointer("/job/id")
            .or_else(|| created.get("id"))
            .and_then(Value::as_str)
            .ok_or_else(|| "核心未返回任务 id。".to_string())?
            .to_string();

        let (cancel_tx, cancel_rx) = oneshot::channel();
        {
            let mut cancels = self.cancels.lock().unwrap_or_else(|e| e.into_inner());
            cancels.insert(job_id.clone(), cancel_tx);
        }

        let runner = Arc::clone(self);
        let project_id = input.project_id.clone();
        let artifacts_opt = input.artifacts_dir.clone();
        let args = input.args.clone();
        tokio::spawn(async move {
            runner
                .execute_job(
                    gateway,
                    project_id,
                    job_id,
                    project_dir,
                    script_full,
                    args,
                    timeout_seconds,
                    artifacts_opt,
                    runtime,
                    cancel_rx,
                )
                .await;
        });

        Ok(created)
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_job(
        self: Arc<Self>,
        gateway: Arc<dyn JobGateway>,
        project_id: String,
        job_id: String,
        project_dir: PathBuf,
        script_full: PathBuf,
        args: Vec<String>,
        timeout_seconds: u64,
        artifacts_opt: Option<String>,
        runtime: Option<JobRuntimeInfo>,
        mut cancel_rx: oneshot::Receiver<()>,
    ) {
        let gate = self.project_gate(&project_id);
        let _permit = tokio::select! {
            p = gate.lock() => p,
            _ = &mut cancel_rx => {
                let _ = gateway.update_job(&project_id, &job_id, json!({
                    "status": "cancelled",
                    "message": "任务在排队期间已取消。",
                    "finishedAt": Utc::now().to_rfc3339(),
                }));
                self.remove_cancel(&job_id);
                return;
            }
        };

        let run_dir = match run_directory(&project_dir, &job_id) {
            Ok(d) => d,
            Err(err) => {
                let _ = gateway.update_job(
                    &project_id,
                    &job_id,
                    json!({
                        "status": "failed",
                        "message": err,
                        "finishedAt": Utc::now().to_rfc3339(),
                    }),
                );
                self.remove_cancel(&job_id);
                return;
            }
        };
        let _ = fs::create_dir_all(&run_dir);
        let artifacts_dir = resolve_artifacts_dir(&project_dir, artifacts_opt.as_deref(), &job_id)
            .unwrap_or_else(|_| run_dir.clone());
        let _ = fs::create_dir_all(&artifacts_dir);

        let log_path = run_dir.join(LOG_FILE_NAME);
        let mut log_file = tokio::fs::File::create(&log_path).await.ok();

        let (exe, prefix) = match runtime {
            Some(rt) => (rt.executable_path, rt.prefix_arguments),
            None => resolve_shell_command(&script_full),
        };

        let _ = gateway.update_job(
            &project_id,
            &job_id,
            json!({
                "status": "running",
                "startedAt": Utc::now().to_rfc3339(),
                "message": format!("正在运行 {}", script_full.file_name().and_then(|n| n.to_str()).unwrap_or("脚本")),
            }),
        );

        let mut cmd = Command::new(&exe);
        cmd.args(&prefix)
            .arg(&script_full)
            .args(&args)
            .current_dir(&project_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                let _ = gateway.update_job(
                    &project_id,
                    &job_id,
                    json!({
                        "status": "failed",
                        "message": format!("无法启动进程：{err}"),
                        "finishedAt": Utc::now().to_rfc3339(),
                    }),
                );
                self.remove_cancel(&job_id);
                return;
            }
        };

        let (line_tx, mut line_rx) = tokio::sync::mpsc::channel::<String>(256);
        if let Some(stdout) = child.stdout.take() {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send(format!("{line}\n")).await.is_err() {
                        break;
                    }
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx = line_tx.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if tx.send(format!("{line}\n")).await.is_err() {
                        break;
                    }
                }
            });
        }
        drop(line_tx);

        let mut flush_tick = tokio::time::interval(Duration::from_millis(LOG_FLUSH_INTERVAL_MS));
        let deadline = tokio::time::sleep(Duration::from_secs(timeout_seconds));
        tokio::pin!(deadline);

        let mut pending_log = String::new();
        let mut timed_out = false;
        let mut cancelled = false;
        let mut exit_code: Option<i64> = None;

        loop {
            tokio::select! {
                maybe_line = line_rx.recv() => {
                    match maybe_line {
                        Some(line) => {
                            if let Some(f) = log_file.as_mut() {
                                let _ = f.write_all(line.as_bytes()).await;
                            }
                            pending_log.push_str(&line);
                        }
                        None => {
                            if let Ok(status) = child.wait().await {
                                exit_code = status.code().map(i64::from);
                            }
                            break;
                        }
                    }
                }
                _ = flush_tick.tick() => {
                    if !pending_log.is_empty() {
                        let chunk = std::mem::take(&mut pending_log);
                        let _ = gateway.update_job(&project_id, &job_id, json!({ "logChunk": chunk }));
                    }
                }
                _ = &mut deadline => {
                    timed_out = true;
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    break;
                }
                _ = &mut cancel_rx => {
                    cancelled = true;
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    break;
                }
            }
        }

        if let Some(mut f) = log_file.take() {
            let _ = f.flush().await;
        }
        if !pending_log.is_empty() {
            let _ = gateway.update_job(&project_id, &job_id, json!({ "logChunk": pending_log }));
        }

        let artifacts = scan_artifacts(&artifacts_dir, Some(LOG_FILE_NAME), MAX_ARTIFACTS);
        let (final_status, message) = if cancelled {
            ("cancelled", "任务已取消。".to_string())
        } else if timed_out {
            (
                "failed",
                format!("任务超过 {timeout_seconds} 秒超时，已终止。"),
            )
        } else if exit_code == Some(0) {
            ("succeeded", "任务已完成。".to_string())
        } else {
            (
                "failed",
                format!(
                    "任务失败（退出码 {}）。",
                    exit_code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "未知".to_string())
                ),
            )
        };

        let _ = gateway.update_job(
            &project_id,
            &job_id,
            json!({
                "status": final_status,
                "exitCode": exit_code,
                "message": message,
                "artifacts": artifacts,
                "finishedAt": Utc::now().to_rfc3339(),
            }),
        );
        self.remove_cancel(&job_id);
    }

    fn remove_cancel(&self, job_id: &str) {
        let mut cancels = self.cancels.lock().unwrap_or_else(|e| e.into_inner());
        cancels.remove(job_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    struct FakeGateway {
        events: StdMutex<Vec<Value>>,
        next_id: StdMutex<u32>,
    }

    impl FakeGateway {
        fn new() -> Self {
            Self {
                events: StdMutex::new(Vec::new()),
                next_id: StdMutex::new(1),
            }
        }

        fn last_status(&self) -> Option<String> {
            self.events.lock().unwrap().iter().rev().find_map(|v| {
                v.get("status")
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
            })
        }

        fn logs(&self) -> String {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter_map(|v| v.get("logChunk").and_then(Value::as_str))
                .collect()
        }
    }

    impl JobGateway for FakeGateway {
        fn create_job(&self, project_id: &str, job_payload: Value) -> Result<Value, String> {
            let mut n = self.next_id.lock().unwrap();
            let id = format!("job-{}", *n);
            *n += 1;
            Ok(json!({
                "job": {
                    "id": id,
                    "projectId": project_id,
                    "status": "queued",
                    "payload": job_payload,
                }
            }))
        }

        fn update_job(
            &self,
            _project_id: &str,
            _job_id: &str,
            patch: Value,
        ) -> Result<Value, String> {
            self.events.lock().unwrap().push(patch.clone());
            Ok(patch)
        }
    }

    #[test]
    fn strip_verbatim_prefix_handles_windows_extended_paths() {
        assert_eq!(
            strip_verbatim_prefix("//?/C:/Users/demo/project".to_string()),
            "C:/Users/demo/project"
        );
        assert_eq!(
            strip_verbatim_prefix("//?/UNC/server/share/dir".to_string()),
            "//server/share/dir"
        );
        assert_eq!(
            strip_verbatim_prefix("/tmp/demo/project".to_string()),
            "/tmp/demo/project"
        );
    }

    #[test]
    fn path_containment_and_artifact_scanning() {
        let tmp = TempDir::new("job-paths");
        let proj = tmp.path().join("proj");
        let sibling = tmp.path().join("proj2");
        fs::create_dir_all(&proj).unwrap();
        fs::create_dir_all(&sibling).unwrap();

        let script = proj.join("run.sh");
        fs::write(&script, "echo hi").unwrap();
        assert!(is_inside(&proj, &script));
        assert!(!is_inside(&proj, &sibling));
        assert!(!is_inside(
            &proj,
            &proj.join("..").join("proj2").join("evil.sh")
        ));
        assert!(resolve_script(&proj, "../proj2/evil.sh").is_err());
        assert!(resolve_artifacts_dir(&proj, Some("../outside"), "j1").is_err());

        let art_dir = proj.join("out");
        fs::create_dir_all(&art_dir).unwrap();
        fs::write(art_dir.join(LOG_FILE_NAME), "ignore").unwrap();
        fs::write(art_dir.join("result.csv"), "a,b").unwrap();
        let scanned = scan_artifacts(&art_dir, Some(LOG_FILE_NAME), MAX_ARTIFACTS);
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].name, "result.csv");
        assert_eq!(scanned[0].bytes, 3);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn executes_succeeding_failing_timed_out_and_cancelled_jobs() {
        let tmp = TempDir::new("job-exec");
        let proj = tmp.path().join("projects").join("p1");
        fs::create_dir_all(&proj).unwrap();
        fs::write(
            proj.join("ok.sh"),
            "echo hello-job\nmkdir -p out\necho done > out/res.txt\n",
        )
        .unwrap();
        fs::write(proj.join("fail.sh"), "echo boom >&2\nexit 3\n").unwrap();
        fs::write(proj.join("slow.sh"), "echo start\nsleep 10\n").unwrap();

        let runner = Arc::new(ComputeJobRunner::new());
        let settings = JobRuntimeSettings::default();
        let data_dir = tmp.path().to_string_lossy().to_string();

        // Succeeding job
        let gw_ok = Arc::new(FakeGateway::new());
        runner
            .start_job(
                gw_ok.clone(),
                StartJobInput {
                    project_id: "p1".to_string(),
                    project_file_path: None,
                    kind: "shell".to_string(),
                    title: "ok".to_string(),
                    script_path: "ok.sh".to_string(),
                    args: vec![],
                    timeout_seconds: Some(10),
                    artifacts_dir: Some("out".to_string()),
                },
                &data_dir,
                &settings,
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
        assert_eq!(gw_ok.last_status().as_deref(), Some("succeeded"));
        assert!(gw_ok.logs().contains("hello-job"));

        // Failing job
        let gw_fail = Arc::new(FakeGateway::new());
        runner
            .start_job(
                gw_fail.clone(),
                StartJobInput {
                    project_id: "p1".to_string(),
                    project_file_path: None,
                    kind: "shell".to_string(),
                    title: "fail".to_string(),
                    script_path: "fail.sh".to_string(),
                    args: vec![],
                    timeout_seconds: Some(10),
                    artifacts_dir: None,
                },
                &data_dir,
                &settings,
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
        assert_eq!(gw_fail.last_status().as_deref(), Some("failed"));
        assert!(gw_fail.logs().contains("boom"));

        // Timeout job
        let gw_to = Arc::new(FakeGateway::new());
        runner
            .start_job(
                gw_to.clone(),
                StartJobInput {
                    project_id: "p1".to_string(),
                    project_file_path: None,
                    kind: "shell".to_string(),
                    title: "slow".to_string(),
                    script_path: "slow.sh".to_string(),
                    args: vec![],
                    timeout_seconds: Some(1),
                    artifacts_dir: None,
                },
                &data_dir,
                &settings,
            )
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(1600)).await;
        assert_eq!(gw_to.last_status().as_deref(), Some("failed"));

        // Cancelled job
        let gw_cancel = Arc::new(FakeGateway::new());
        let created = runner
            .start_job(
                gw_cancel.clone(),
                StartJobInput {
                    project_id: "p1".to_string(),
                    project_file_path: None,
                    kind: "shell".to_string(),
                    title: "cancel".to_string(),
                    script_path: "slow.sh".to_string(),
                    args: vec![],
                    timeout_seconds: Some(30),
                    artifacts_dir: None,
                },
                &data_dir,
                &settings,
            )
            .await
            .unwrap();
        let cid = created.pointer("/job/id").unwrap().as_str().unwrap();
        tokio::time::sleep(Duration::from_millis(150)).await;
        assert!(runner.cancel(cid));
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(gw_cancel.last_status().as_deref(), Some("cancelled"));
    }
}

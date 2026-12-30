//! GV-1 project-local version history.
//!
//! The core owns the deterministic parts so every client sees the same history:
//!
//! - each project gets a local Git repository under `<dataDir>/vcs/<projectId>`; the only
//!   tracked file is `.sciark/state.json`, a JSON export of the project's drafts;
//! - a commit writes that export, stages exactly one path and records a `vcs_events` row;
//! - restoring a commit is explicit (`confirm:true`), reads the state file from that commit,
//!   writes the drafts it contains back into the project database and then commits the result;
//! - the database file, attachments and PDFs are never staged, never pushed and never sent
//!   anywhere: this is a local safety net, not a collaboration or backup service.
//!
//! Boundaries:
//! - restoring rewrites and recreates the drafts present in the snapshot but does **not**
//!   delete drafts created after that commit, and never touches the citation ledger;
//! - a snapshot carries drafts (title, sections, LaTeX source, template id); other records
//!   (papers, analyses, suggestions) are not versioned in GV-1;
//! - Git must be installed and reachable on `PATH`; the core never shells out through a shell
//!   and passes every argument as a separate value.

use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// Schema name reported by status.
pub const VCS_SCHEMA: &str = "sciark-vcs@1";

/// The single tracked path inside the repository.
pub const VCS_STATE_PATH: &str = ".sciark/state.json";

/// `.gitignore` contents written on init; the database, exports and keys never enter Git.
pub const VCS_GITIGNORE: &str = "\
*.db
*.db-*
*.db-wal
*.db-shm
attachments/
snapshots/
exports/
*.log
keys/
.sciark/tmp/
.DS_Store
";

/// Maximum commit message length (characters).
pub const MAX_MESSAGE_CHARS: usize = 300;
/// Maximum author name length (characters).
pub const MAX_AUTHOR_CHARS: usize = 80;
/// Maximum number of commits returned by one log call.
pub const MAX_LOG_LIMIT: i64 = 200;
/// Maximum number of events returned by one events call.
pub const MAX_EVENT_LIMIT: i64 = 200;
/// Maximum diff length returned to a client (characters).
pub const MAX_DIFF_CHARS: usize = 20_000;

/// Repository state of one project.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatus {
    pub schema: String,
    pub project_id: String,
    pub repo_path: String,
    pub git_available: bool,
    pub initialized: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub head_short: Option<String>,
    pub head_message: Option<String>,
    pub head_at: Option<String>,
    pub dirty: bool,
    pub commits: i64,
}

/// One commit row.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitEntry {
    pub hash: String,
    pub short_hash: String,
    pub message: String,
    pub author: String,
    pub at: String,
}

/// Result of a commit call.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    pub created: bool,
    pub commit: Option<CommitEntry>,
}

/// Commit history.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsLog {
    pub commits: Vec<CommitEntry>,
}

/// Patch text of one commit.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsDiff {
    pub hash: String,
    pub patch: String,
    pub truncated: bool,
}

/// Result of restoring a commit.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored: bool,
    pub hash: String,
    pub drafts: i64,
    pub safety_commit: Option<String>,
    pub commit: Option<CommitEntry>,
}

/// One audit row.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsEvent {
    pub event_id: String,
    pub kind: String,
    pub hash: Option<String>,
    pub message: String,
    pub created_at: String,
}

/// Audit list.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VcsEvents {
    pub events: Vec<VcsEvent>,
}

/// Parameters shared by the history calls.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectParams {
    pub project_id: String,
}

/// Parameters of `vcs.init`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitParams {
    pub project_id: String,
    #[serde(default)]
    pub author: Option<String>,
}

/// Parameters of `vcs.commit`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitParams {
    pub project_id: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub author: Option<String>,
}

/// Parameters of `vcs.log`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogParams {
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// Parameters of `vcs.diff`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffParams {
    pub project_id: String,
    pub hash: String,
}

/// Parameters of `vcs.restore`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreParams {
    pub project_id: String,
    pub hash: String,
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub author: Option<String>,
}

/// One draft as stored in the version snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotDraft {
    id: String,
    title: String,
    sections: Value,
    latex_source: String,
    template_id: Option<String>,
    created_at: String,
    updated_at: String,
}

/// The JSON document committed to Git.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    schema: String,
    project_id: String,
    drafts: Vec<SnapshotDraft>,
}

/// Create the audit table. Idempotent.
pub fn ensure_vcs_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS vcs_events (\n\
         event_id TEXT PRIMARY KEY,\n\
         project_id TEXT NOT NULL,\n\
         kind TEXT NOT NULL,\n\
         hash TEXT,\n\
         message TEXT NOT NULL DEFAULT '',\n\
         created_at TEXT NOT NULL\n\
         );",
    )
    .map_err(|err| CoreError::storage(format!("cannot create vcs_events: {err}")))?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_vcs_events \
         ON vcs_events(project_id, created_at);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index vcs_events: {err}")))?;
    Ok(())
}

/// Repository root for one project.
pub fn repo_root(data_dir: &Path, project_id: &str) -> PathBuf {
    data_dir.join("vcs").join(project_id)
}

/// Build a `git` command that never flashes a console window on Windows.
fn git_command() -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Whether git can be executed at all.
pub fn git_available() -> bool {
    git_command()
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Read the repository state.
pub fn status(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
) -> Result<VcsStatus, CoreError> {
    let repo = repo_root(data_dir, project_id);
    let available = git_available();
    let mut status = VcsStatus {
        schema: VCS_SCHEMA.to_string(),
        project_id: project_id.to_string(),
        repo_path: repo.display().to_string(),
        git_available: available,
        initialized: false,
        branch: None,
        head: None,
        head_short: None,
        head_message: None,
        head_at: None,
        dirty: false,
        commits: 0,
    };
    if !available || !repo.join(".git").exists() {
        return Ok(status);
    }
    status.initialized = true;
    status.branch = run_git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    if let Ok(head) = run_git(&repo, &["rev-parse", "--verify", "HEAD"]) {
        let hash = head.trim().to_string();
        if !hash.is_empty() {
            status.head_short = run_git(&repo, &["rev-parse", "--short", "HEAD"])
                .ok()
                .map(|text| text.trim().to_string());
            status.head = Some(hash);
            let entry = latest_commit(&repo).ok().flatten();
            if let Some(entry) = entry {
                status.head_message = Some(entry.message);
                status.head_at = Some(entry.at);
            }
        }
    }
    status.commits = run_git(&repo, &["rev-list", "--count", "HEAD"])
        .ok()
        .and_then(|text| text.trim().parse::<i64>().ok())
        .unwrap_or(0);
    status.dirty = run_git(&repo, &["status", "--porcelain"])
        .map(|text| !text.trim().is_empty())
        .unwrap_or(false);
    let _ = conn;
    Ok(status)
}

/// Create the repository and commit the current drafts.
pub fn init(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
    author: Option<&str>,
) -> Result<VcsStatus, CoreError> {
    require_git()?;
    let repo = repo_root(data_dir, project_id);
    if repo.join(".git").exists() {
        return Err(CoreError::invalid_params(
            "这个课题已经有版本库了；直接提交新版本即可。",
        ));
    }
    std::fs::create_dir_all(repo.join(".sciark"))
        .map_err(|err| CoreError::storage(format!("cannot create repository: {err}")))?;
    run_git(&repo, &["init", "-q"])?;
    write_file(&repo.join(".gitignore"), VCS_GITIGNORE)?;
    write_state(conn, project_id, &repo)?;
    run_git(&repo, &["add", "--", ".gitignore", VCS_STATE_PATH])?;
    commit_repo(&repo, "初始化版本库", author)?;
    record_event(
        conn,
        project_id,
        "init",
        head_hash(&repo).ok().as_deref(),
        "初始化版本库",
    )?;
    status(conn, data_dir, project_id)
}

/// Export the current drafts and commit them.
pub fn commit(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
    message: &str,
    author: Option<&str>,
) -> Result<CommitResult, CoreError> {
    let repo = repo_root(data_dir, project_id);
    require_initialized(&repo)?;
    let message = normalized_message(message)?;
    write_state(conn, project_id, &repo)?;
    run_git(&repo, &["add", "--", VCS_STATE_PATH])?;
    if run_git_status(&repo, &["diff", "--cached", "--quiet"])? {
        let head = latest_commit(&repo)?;
        return Ok(CommitResult {
            created: false,
            commit: head,
        });
    }
    commit_repo(&repo, &message, author)?;
    let entry = latest_commit(&repo)?.ok_or_else(|| {
        CoreError::storage("commit succeeded but HEAD could not be read".to_string())
    })?;
    record_event(
        conn,
        project_id,
        "commit",
        Some(entry.hash.as_str()),
        &message,
    )?;
    Ok(CommitResult {
        created: true,
        commit: Some(entry),
    })
}

/// Newest-first commit history.
pub fn log(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
    limit: Option<i64>,
) -> Result<VcsLog, CoreError> {
    let _ = conn;
    let repo = repo_root(data_dir, project_id);
    require_initialized(&repo)?;
    let limit = match limit {
        Some(value) if (1..=MAX_LOG_LIMIT).contains(&value) => value,
        Some(_) => {
            return Err(CoreError::invalid_params(format!(
                "params.limit must be between 1 and {MAX_LOG_LIMIT}"
            )))
        }
        None => 50,
    };
    let format = "--format=%H%x1f%h%x1f%s%x1f%an%x1f%aI";
    let output = run_git(
        &repo,
        &["log", format, &format!("-n{limit}"), "--", VCS_STATE_PATH],
    )?;
    let mut commits = Vec::new();
    for line in output.lines() {
        if let Some(entry) = parse_commit(line) {
            commits.push(entry);
        }
    }
    Ok(VcsLog { commits })
}

/// Patch text of one commit limited to the state file.
pub fn diff(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
    hash: &str,
) -> Result<VcsDiff, CoreError> {
    let _ = conn;
    let repo = repo_root(data_dir, project_id);
    require_initialized(&repo)?;
    let hash = require_commit(&repo, hash)?;
    let output = run_git(
        &repo,
        &[
            "show",
            "--format=",
            "--no-color",
            &hash,
            "--",
            VCS_STATE_PATH,
        ],
    )?;
    let truncated = output.chars().count() > MAX_DIFF_CHARS;
    let patch: String = if truncated {
        output.chars().take(MAX_DIFF_CHARS).collect()
    } else {
        output
    };
    Ok(VcsDiff {
        hash,
        patch,
        truncated,
    })
}

/// Restore the drafts recorded in one commit.
pub fn restore(
    conn: &Connection,
    data_dir: &Path,
    project_id: &str,
    hash: &str,
    confirm: bool,
    author: Option<&str>,
) -> Result<RestoreResult, CoreError> {
    let repo = repo_root(data_dir, project_id);
    require_initialized(&repo)?;
    if !confirm {
        return Err(CoreError::invalid_params(
            "恢复会改写当前草稿，需要 confirm:true。",
        ));
    }
    let hash = require_commit(&repo, hash)?;
    let state_text = run_git(&repo, &["show", &format!("{hash}:{VCS_STATE_PATH}")])?;
    let snapshot: Snapshot = serde_json::from_str(&state_text).map_err(|err| {
        CoreError::invalid_params(format!("commit state is not valid JSON: {err}"))
    })?;
    if snapshot.schema != VCS_SCHEMA {
        return Err(CoreError::invalid_params(format!(
            "commit state has schema {}, expected {VCS_SCHEMA}",
            snapshot.schema
        )));
    }
    if snapshot.project_id != project_id {
        return Err(CoreError::invalid_params(
            "commit state belongs to another project",
        ));
    }

    // Keep a safety net: if the export is stale (dirty tree), commit it before rewriting.
    let mut safety_commit = None;
    if run_git(&repo, &["status", "--porcelain"])
        .map(|text| !text.trim().is_empty())
        .unwrap_or(false)
    {
        let result = commit(conn, data_dir, project_id, "恢复前自动提交", author)?;
        if result.created {
            safety_commit = result.commit.map(|entry| entry.hash);
        }
    }

    let drafts = restore_drafts(conn, project_id, &snapshot.drafts)?;
    write_state(conn, project_id, &repo)?;
    run_git(&repo, &["add", "--", VCS_STATE_PATH])?;
    let short: String = hash.chars().take(12).collect();
    // A restore can be a no-op (the snapshot is identical to the working copy); Git would fail
    // with "nothing to commit", so only create the restore commit when something is staged.
    let entry = if run_git_status(&repo, &["diff", "--cached", "--quiet"])? {
        None
    } else {
        commit_repo(&repo, &format!("恢复到 {short}"), author)?;
        latest_commit(&repo)?
    };
    record_event(
        conn,
        project_id,
        "restore",
        Some(hash.as_str()),
        &format!("恢复到 {short}"),
    )?;
    Ok(RestoreResult {
        restored: true,
        hash,
        drafts,
        safety_commit,
        commit: entry,
    })
}

/// Audit rows for one project, newest first.
pub fn events(
    conn: &Connection,
    project_id: &str,
    limit: Option<i64>,
) -> Result<VcsEvents, CoreError> {
    ensure_vcs_schema(conn)?;
    let limit = match limit {
        Some(value) if (1..=MAX_EVENT_LIMIT).contains(&value) => value,
        Some(_) => {
            return Err(CoreError::invalid_params(format!(
                "params.limit must be between 1 and {MAX_EVENT_LIMIT}"
            )))
        }
        None => 50,
    };
    let mut stmt = conn
        .prepare(
            "SELECT event_id, kind, hash, message, created_at FROM vcs_events \
             WHERE project_id = ?1 ORDER BY created_at DESC, event_id DESC LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot query vcs_events: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, limit], |row: &Row<'_>| {
            Ok(VcsEvent {
                event_id: row.get(0)?,
                kind: row.get(1)?,
                hash: row.get(2)?,
                message: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot read vcs_events: {err}")))?;
    let events = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read vcs event row: {err}")))?;
    Ok(VcsEvents { events })
}

fn require_git() -> Result<(), CoreError> {
    if git_available() {
        Ok(())
    } else {
        Err(CoreError::invalid_params(
            "git 不可用：请先在 PATH 中安装 Git，再使用版本历史。",
        ))
    }
}

fn require_initialized(repo: &Path) -> Result<(), CoreError> {
    if repo.join(".git").exists() {
        Ok(())
    } else {
        Err(CoreError::invalid_params(
            "这个课题还没有版本库；先执行 vcs.init。",
        ))
    }
}

fn require_commit(repo: &Path, hash: &str) -> Result<String, CoreError> {
    let trimmed = hash.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(CoreError::invalid_params("params.hash is invalid"));
    }
    run_git(repo, &["cat-file", "-e", &format!("{trimmed}^{{commit}}")])
        .map_err(|_| CoreError::not_found(format!("找不到这个版本：{trimmed}")))?;
    Ok(trimmed.to_string())
}

fn normalized_message(message: &str) -> Result<String, CoreError> {
    let message = message.trim();
    let message = if message.is_empty() {
        "版本快照"
    } else {
        message
    };
    if message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.message must be at most {MAX_MESSAGE_CHARS} characters"
        )));
    }
    Ok(message.replace(['\r', '\n'], " "))
}

fn normalized_author(author: Option<&str>) -> (String, String) {
    let raw = author.unwrap_or("").trim();
    let name: String = raw
        .chars()
        .filter(|ch| !matches!(ch, '\r' | '\n'))
        .take(MAX_AUTHOR_CHARS)
        .collect();
    let name = if name.is_empty() {
        "SciArk".to_string()
    } else {
        name
    };
    (name, "sciark@localhost".to_string())
}

fn write_state(_conn: &Connection, project_id: &str, repo: &Path) -> Result<(), CoreError> {
    let state = export_state(_conn, project_id)?;
    let text = serde_json::to_string_pretty(&state)
        .map_err(|err| CoreError::internal(format!("cannot serialise version state: {err}")))?;
    write_file(&repo.join(VCS_STATE_PATH), &(text + "\n"))
}

fn export_state(conn: &Connection, project_id: &str) -> Result<Snapshot, CoreError> {
    let columns = table_columns(conn, "drafts")?;
    let mut drafts = Vec::new();
    if !columns.is_empty() {
        let mut stmt = conn
            .prepare(
                "SELECT id, title, sections, COALESCE(latex_source, ''), template_id, \
                 created_at, updated_at FROM drafts WHERE project_id = ?1 \
                 ORDER BY created_at ASC, id ASC",
            )
            .map_err(|err| CoreError::storage(format!("cannot query drafts: {err}")))?;
        let rows = stmt
            .query_map(params![project_id], |row: &Row<'_>| {
                let sections: String = row.get(2)?;
                let sections = serde_json::from_str(&sections).unwrap_or_else(|_| json!([]));
                Ok(SnapshotDraft {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    sections,
                    latex_source: row.get(3)?,
                    template_id: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(|err| CoreError::storage(format!("cannot read drafts: {err}")))?;
        drafts = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| CoreError::storage(format!("cannot read draft row: {err}")))?;
    }
    Ok(Snapshot {
        schema: VCS_SCHEMA.to_string(),
        project_id: project_id.to_string(),
        drafts,
    })
}

fn restore_drafts(
    conn: &Connection,
    project_id: &str,
    drafts: &[SnapshotDraft],
) -> Result<i64, CoreError> {
    if drafts.is_empty() {
        // A fresh project has no drafts table yet; an empty snapshot restores nothing.
        return Ok(0);
    }
    if table_columns(conn, "drafts")?.is_empty() {
        return Err(CoreError::storage("drafts table does not exist"));
    }
    let transaction = conn
        .unchecked_transaction()
        .map_err(|err| CoreError::storage(format!("cannot start restore transaction: {err}")))?;
    let now = now_iso8601();
    let mut restored = 0i64;
    for draft in drafts {
        let sections = serde_json::to_string(&draft.sections)
            .map_err(|err| CoreError::internal(format!("cannot serialise sections: {err}")))?;
        transaction
            .execute(
                "INSERT INTO drafts (id, project_id, title, sections, latex_source, template_id, \
                 created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                 ON CONFLICT(id) DO UPDATE SET title = ?3, sections = ?4, latex_source = ?5, \
                 template_id = ?6, updated_at = ?8",
                params![
                    draft.id,
                    project_id,
                    draft.title,
                    sections,
                    draft.latex_source,
                    draft.template_id,
                    draft.created_at,
                    now
                ],
            )
            .map_err(|err| {
                CoreError::storage(format!("cannot restore draft {}: {err}", draft.id))
            })?;
        restored += 1;
    }
    transaction
        .commit()
        .map_err(|err| CoreError::storage(format!("cannot commit restore: {err}")))?;
    Ok(restored)
}

fn write_file(path: &Path, contents: &str) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            CoreError::storage(format!("cannot create {}: {err}", parent.display()))
        })?;
    }
    std::fs::write(path, contents)
        .map_err(|err| CoreError::storage(format!("cannot write {}: {err}", path.display())))
}

fn run_git(repo: &Path, args: &[&str]) -> Result<String, CoreError> {
    let output = git_command()
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("LC_ALL", "C")
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                CoreError::invalid_params("git 不可用：请先在 PATH 中安装 Git。")
            } else {
                CoreError::internal(format!("cannot run git: {err}"))
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message: String = stderr.trim().chars().take(400).collect();
        return Err(CoreError::invalid_params(format!("git 失败：{message}")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Run git and return whether its exit status was zero without treating a non-zero exit as an
/// error (used for `git diff --cached --quiet`, where 1 means "there are staged changes").
fn run_git_status(repo: &Path, args: &[&str]) -> Result<bool, CoreError> {
    let output = git_command()
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .output()
        .map_err(|err| CoreError::internal(format!("cannot run git: {err}")))?;
    if output.status.success() {
        return Ok(true);
    }
    match output.status.code() {
        Some(1) => Ok(false),
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(CoreError::invalid_params(format!(
                "git 失败：{}",
                stderr.trim().chars().take(400).collect::<String>()
            )))
        }
    }
}

fn commit_repo(repo: &Path, message: &str, author: Option<&str>) -> Result<(), CoreError> {
    let (name, email) = normalized_author(author);
    run_git(
        repo,
        &[
            "-c",
            &format!("user.name={name}"),
            "-c",
            &format!("user.email={email}"),
            "commit",
            "-q",
            "--no-gpg-sign",
            "-m",
            message,
        ],
    )?;
    Ok(())
}

fn head_hash(repo: &Path) -> Result<String, CoreError> {
    run_git(repo, &["rev-parse", "HEAD"]).map(|text| text.trim().to_string())
}

fn latest_commit(repo: &Path) -> Result<Option<CommitEntry>, CoreError> {
    let format = "--format=%H%x1f%h%x1f%s%x1f%an%x1f%aI";
    let output = run_git(repo, &["log", "-n1", format])?;
    Ok(output.lines().next().and_then(parse_commit))
}

fn parse_commit(line: &str) -> Option<CommitEntry> {
    let mut parts = line.split('\u{1f}');
    let hash = parts.next()?.trim().to_string();
    let short_hash = parts.next()?.trim().to_string();
    let message = parts.next().unwrap_or_default().trim().to_string();
    let author = parts.next().unwrap_or_default().trim().to_string();
    let at = parts.next().unwrap_or_default().trim().to_string();
    if hash.is_empty() {
        return None;
    }
    Some(CommitEntry {
        hash,
        short_hash,
        message,
        author,
        at,
    })
}

fn record_event(
    conn: &Connection,
    project_id: &str,
    kind: &str,
    hash: Option<&str>,
    message: &str,
) -> Result<(), CoreError> {
    ensure_vcs_schema(conn)?;
    conn.execute(
        "INSERT INTO vcs_events (event_id, project_id, kind, hash, message, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            project_id,
            kind,
            hash,
            message.chars().take(MAX_MESSAGE_CHARS).collect::<String>(),
            now_iso8601()
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot record vcs event: {err}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_message_is_normalised_and_capped() {
        assert_eq!(normalized_message("  ").unwrap(), "版本快照");
        assert_eq!(
            normalized_message("第一行\n第二行").unwrap(),
            "第一行 第二行"
        );
        let long = "x".repeat(MAX_MESSAGE_CHARS + 1);
        assert!(normalized_message(&long).is_err());
    }

    #[test]
    fn author_defaults_and_strips_newlines() {
        assert_eq!(normalized_author(None).0, "SciArk");
        assert_eq!(normalized_author(Some("王\n研")).0, "王研");
    }

    #[test]
    fn gitignore_keeps_the_database_out() {
        assert!(VCS_GITIGNORE.contains("*.db"));
        assert!(!VCS_GITIGNORE.contains(VCS_STATE_PATH));
    }
}

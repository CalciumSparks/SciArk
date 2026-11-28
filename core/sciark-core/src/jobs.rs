//! Durable compute-job ledger for `jobs.*` (M4.2).
//!
//! The core owns the record; the platform owns the process. Nothing in this module
//! starts, stops or observes a child process: a client creates the row before spawning,
//! streams output through [`jobs.update`](crate::jobs) `logChunk` patches, and writes the
//! terminal status itself. Android can therefore read the same history while running
//! nothing locally.

use rusqlite::{params_from_iter, types::Value as SqlValue, Connection, OptionalExtension};

use crate::error::CoreError;
use crate::store::{now_iso8601, table_columns};

/// `timeoutSeconds` used when the client omits it.
pub const DEFAULT_TIMEOUT_SECONDS: i64 = 900;
/// Smallest accepted `timeoutSeconds`.
pub const MIN_TIMEOUT_SECONDS: i64 = 1;
/// Largest accepted `timeoutSeconds` (24 h).
pub const MAX_TIMEOUT_SECONDS: i64 = 86_400;
/// `jobs.list` page size when the client omits `limit`.
pub const DEFAULT_LIST_LIMIT: i64 = 50;
/// Largest accepted `jobs.list` `limit`.
pub const MAX_LIST_LIMIT: i64 = 200;
/// `title` cap in characters.
pub const MAX_TITLE_CHARS: usize = 120;
/// `scriptPath` cap in characters.
pub const MAX_SCRIPT_PATH_CHARS: usize = 1000;
/// Maximum number of `args` entries.
pub const MAX_ARGS: usize = 20;
/// `args` entry cap in characters.
pub const MAX_ARG_CHARS: usize = 300;
/// `artifactsDir` cap in characters.
pub const MAX_ARTIFACTS_DIR_CHARS: usize = 1000;
/// `message` cap in characters.
pub const MAX_MESSAGE_CHARS: usize = 2000;
/// Maximum number of `artifacts` entries.
pub const MAX_ARTIFACTS: usize = 200;
/// `artifacts[].name` cap in characters.
pub const MAX_ARTIFACT_NAME_CHARS: usize = 300;
/// Largest accepted `artifacts[].bytes` (1e12).
pub const MAX_ARTIFACT_BYTES: i64 = 1_000_000_000_000;
/// Smallest accepted `exitCode`.
pub const MIN_EXIT_CODE: i64 = -1;
/// Largest accepted `exitCode`.
pub const MAX_EXIT_CODE: i64 = 2_147_483_647;
/// `logChunk` cap in characters per call.
pub const MAX_LOG_CHUNK_CHARS: usize = 60_000;
/// `logTail` cap in characters.
pub const MAX_LOG_TAIL_CHARS: usize = 200_000;
/// Prefix kept in front of a truncated `logTail` (24 characters).
pub const LOG_TRUNCATION_MARKER: &str = "[日志已截断，仅保留最后 200000 字符]\n";
/// Message written by [`reconcile_interrupted`].
pub const INTERRUPTED_MESSAGE: &str = "客户端上次退出时任务仍在运行";

const CREATE_COMPUTE_JOBS_TABLE: &str = "\
CREATE TABLE IF NOT EXISTS compute_jobs (\n\
    id TEXT PRIMARY KEY NOT NULL,\n\
    project_id TEXT NOT NULL,\n\
    kind TEXT NOT NULL,\n\
    title TEXT NOT NULL,\n\
    script_path TEXT NOT NULL,\n\
    args_json TEXT NOT NULL,\n\
    timeout_seconds INTEGER NOT NULL,\n\
    artifacts_dir TEXT,\n\
    status TEXT NOT NULL,\n\
    exit_code INTEGER,\n\
    message TEXT NOT NULL,\n\
    log_tail TEXT NOT NULL,\n\
    log_bytes INTEGER NOT NULL,\n\
    artifacts_json TEXT NOT NULL,\n\
    created_at TEXT NOT NULL,\n\
    started_at TEXT,\n\
    finished_at TEXT,\n\
    updated_at TEXT NOT NULL\n\
);";

/// Every column the read path needs. A table created by a future/older core with a
/// missing column is a typed storage error instead of a half-decoded record.
const JOB_COLUMNS: &[&str] = &[
    "id",
    "project_id",
    "kind",
    "title",
    "script_path",
    "args_json",
    "timeout_seconds",
    "artifacts_dir",
    "status",
    "exit_code",
    "message",
    "log_tail",
    "log_bytes",
    "artifacts_json",
    "created_at",
    "started_at",
    "finished_at",
    "updated_at",
];

const SELECT_JOB_COLUMNS: &str = "SELECT id, project_id, kind, title, script_path, args_json, \
     timeout_seconds, artifacts_dir, status, exit_code, message, log_tail, log_bytes, \
     artifacts_json, created_at, started_at, finished_at, updated_at FROM compute_jobs";

/// The three script kinds of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// Python script (`.py` / `.pyw`).
    Python,
    /// R script (`.r` / `.R`).
    R,
    /// Shell script (`.sh`, `.ps1`, `.bat`, `.cmd`) or an extension-less executable.
    Shell,
}

impl JobKind {
    /// Every kind, in wire order.
    pub const ALL: [JobKind; 3] = [Self::Python, Self::R, Self::Shell];

    /// Wire/database name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::R => "r",
            Self::Shell => "shell",
        }
    }

    /// Decode a wire/database value. The contract only uses lower-case names.
    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "python" => Some(Self::Python),
            "r" => Some(Self::R),
            "shell" => Some(Self::Shell),
            _ => None,
        }
    }

    /// Decode a request value into [`CoreError::invalid_params`] on an unknown kind.
    pub fn parse(value: &str) -> Result<Self, CoreError> {
        Self::from_wire(value).ok_or_else(|| {
            CoreError::invalid_params("params.job.kind must be one of python, r, shell")
        })
    }

    /// Whether `scriptPath` has an extension the contract accepts for this kind.
    pub fn accepts_script_path(self, script_path: &str) -> bool {
        let extension = std::path::Path::new(script_path)
            .extension()
            .and_then(|value| value.to_str());
        match self {
            Self::Python => matches!(extension, Some("py" | "pyw")),
            Self::R => matches!(extension, Some("r" | "R")),
            Self::Shell => matches!(extension, None | Some("sh" | "ps1" | "bat" | "cmd")),
        }
    }

    /// Requirement clause used by the `scriptPath` error message.
    pub const fn script_path_requirement(self) -> &'static str {
        match self {
            Self::Python => "must end with .py or .pyw for kind python",
            Self::R => "must end with .r or .R for kind r",
            Self::Shell => {
                "must end with .sh, .ps1, .bat, .cmd or have no extension for kind shell"
            }
        }
    }
}

/// The six statuses of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    /// Created, not started.
    Queued,
    /// The client spawned the process.
    Running,
    /// Process exited 0.
    Succeeded,
    /// Process failed (non-zero exit or the client gave up).
    Failed,
    /// The user cancelled the process.
    Cancelled,
    /// The client exited while the job was still queued/running.
    Interrupted,
}

impl JobStatus {
    /// Every status, in wire order.
    pub const ALL: [JobStatus; 6] = [
        Self::Queued,
        Self::Running,
        Self::Succeeded,
        Self::Failed,
        Self::Cancelled,
        Self::Interrupted,
    ];

    /// Wire/database name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
        }
    }

    /// Decode a wire/database value.
    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "succeeded" => Some(Self::Succeeded),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            "interrupted" => Some(Self::Interrupted),
            _ => None,
        }
    }

    /// Decode a request value into [`CoreError::invalid_params`] on an unknown status.
    pub fn parse(value: &str) -> Result<Self, CoreError> {
        Self::from_wire(value).ok_or_else(|| {
            CoreError::invalid_params(
                "params.patch.status must be one of queued, running, succeeded, failed, \
                 cancelled, interrupted",
            )
        })
    }

    /// Terminal statuses keep their record but never change status again.
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::Interrupted
        )
    }

    /// The contract's transition whitelist.
    pub const fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::Queued => matches!(
                next,
                Self::Running | Self::Cancelled | Self::Failed | Self::Interrupted
            ),
            Self::Running => matches!(
                next,
                Self::Succeeded | Self::Failed | Self::Cancelled | Self::Interrupted
            ),
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::Interrupted => false,
        }
    }
}

/// One `{ name, bytes }` artefact reported by the client after it scanned `artifactsDir`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobArtifact {
    /// File name relative to the artefacts folder.
    pub name: String,
    /// File size in bytes.
    pub bytes: i64,
}

/// A stored compute job, exactly as `jobs.create/list/get/update` return it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputeJob {
    /// Server-generated UUID.
    pub id: String,
    /// Owning project.
    pub project_id: String,
    /// `python`, `r` or `shell`.
    pub kind: String,
    /// Human-readable title.
    pub title: String,
    /// Client-resolved path, stored verbatim.
    pub script_path: String,
    /// Extra process arguments.
    pub args: Vec<String>,
    /// Client-enforced timeout.
    pub timeout_seconds: i64,
    /// Folder the client scans after the process ends.
    pub artifacts_dir: Option<String>,
    /// One of [`JobStatus`]'s wire names.
    pub status: String,
    /// Process exit code, once known.
    pub exit_code: Option<i64>,
    /// Client-written progress/error message.
    pub message: String,
    /// Newest part of the combined stdout/stderr stream.
    pub log_tail: String,
    /// Raw UTF-8 bytes ever streamed, including truncation drops.
    pub log_bytes: i64,
    /// Artefacts reported by the client.
    pub artifacts: Vec<JobArtifact>,
    /// Creation stamp (core-generated).
    pub created_at: String,
    /// Spawn stamp, when the client reported it.
    pub started_at: Option<String>,
    /// Finish stamp, when the client reported it.
    pub finished_at: Option<String>,
    /// Last write stamp (core-generated).
    pub updated_at: String,
}

/// `jobs.create` `job` input.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInput {
    /// `python`, `r` or `shell`.
    #[serde(default)]
    pub kind: String,
    /// 1..120 characters.
    #[serde(default)]
    pub title: String,
    /// 1..1000 characters, stored verbatim.
    #[serde(default)]
    pub script_path: String,
    /// 0..20 strings of at most 300 characters.
    #[serde(default)]
    pub args: Vec<String>,
    /// 1..86400, default 900.
    #[serde(default)]
    pub timeout_seconds: Option<i64>,
    /// Optional artefacts folder, 0..1000 characters.
    #[serde(default)]
    pub artifacts_dir: Option<String>,
}

/// A validated `jobs.create` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedJob {
    pub kind: JobKind,
    pub title: String,
    pub script_path: String,
    pub args: Vec<String>,
    pub timeout_seconds: i64,
    pub artifacts_dir: Option<String>,
}

/// `jobs.create` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateJobParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub job: Option<JobInput>,
}

/// `jobs.list` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListJobsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `jobs.get` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetJobParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub job_id: String,
}

/// `jobs.update` `patch` input. Absent members keep the stored value; `exitCode: null`
/// clears the code.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobPatch {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub exit_code: Option<Option<i64>>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub artifacts: Option<Vec<JobArtifact>>,
    #[serde(default)]
    pub log_chunk: Option<String>,
}

/// `jobs.update` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateJobParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub job_id: String,
    #[serde(default)]
    pub patch: Option<JobPatch>,
}

/// Decode a present field as `Some(value)` so a JSON `null` stays distinguishable from an
/// absent member (`exitCode: null` clears the stored code, no member keeps it).
fn deserialize_some<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// A validated `jobs.update` patch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidatedPatch {
    pub status: Option<JobStatus>,
    pub exit_code: Option<Option<i64>>,
    pub message: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub artifacts: Option<Vec<JobArtifact>>,
    pub log_chunk: Option<String>,
}

/// `jobs.clear` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearJobsParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub job_ids: Option<Vec<String>>,
}

/// `jobs.reconcileInterrupted` params.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileInterruptedParams {
    #[serde(default)]
    pub project_id: String,
}

/// `jobs.create` / `jobs.update` result.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEnvelope {
    pub job: ComputeJob,
}

/// `jobs.list` result.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListJobsResult {
    pub jobs: Vec<ComputeJob>,
}

/// `jobs.clear` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearJobsResult {
    pub removed: usize,
}

/// `jobs.reconcileInterrupted` result.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileInterruptedResult {
    pub interrupted: usize,
}

/// Validate `jobs.create`.
pub fn validate_create(params: CreateJobParams) -> Result<(String, ValidatedJob), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let input = params
        .job
        .ok_or_else(|| CoreError::invalid_params("params.job is required"))?;
    let kind = JobKind::parse(&input.kind)?;

    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.job.title must be 1..{MAX_TITLE_CHARS} characters"
        )));
    }

    let script_path = input.script_path;
    if script_path.trim().is_empty() || script_path.chars().count() > MAX_SCRIPT_PATH_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.job.scriptPath must be 1..{MAX_SCRIPT_PATH_CHARS} characters"
        )));
    }
    if !kind.accepts_script_path(&script_path) {
        return Err(CoreError::invalid_params(format!(
            "params.job.scriptPath {}",
            kind.script_path_requirement()
        )));
    }

    if input.args.len() > MAX_ARGS {
        return Err(CoreError::invalid_params(format!(
            "params.job.args must contain at most {MAX_ARGS} items"
        )));
    }
    for (index, argument) in input.args.iter().enumerate() {
        if argument.chars().count() > MAX_ARG_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.job.args[{index}] must be at most {MAX_ARG_CHARS} characters"
            )));
        }
    }

    let timeout_seconds = input.timeout_seconds.unwrap_or(DEFAULT_TIMEOUT_SECONDS);
    if !(MIN_TIMEOUT_SECONDS..=MAX_TIMEOUT_SECONDS).contains(&timeout_seconds) {
        return Err(CoreError::invalid_params(format!(
            "params.job.timeoutSeconds must be an integer between {MIN_TIMEOUT_SECONDS} and \
             {MAX_TIMEOUT_SECONDS}"
        )));
    }

    if let Some(directory) = input.artifacts_dir.as_deref() {
        if directory.chars().count() > MAX_ARTIFACTS_DIR_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.job.artifactsDir must be at most {MAX_ARTIFACTS_DIR_CHARS} characters"
            )));
        }
    }

    Ok((
        project_id,
        ValidatedJob {
            kind,
            title: title.to_string(),
            script_path,
            args: input.args,
            timeout_seconds,
            artifacts_dir: input.artifacts_dir,
        },
    ))
}

/// Validate `jobs.list`; returns the project id and the effective limit.
pub fn validate_list(params: ListJobsParams) -> Result<(String, i64), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let limit = params.limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "params.limit must be an integer between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    Ok((project_id, limit))
}

/// Validate `jobs.get`.
pub fn validate_get(params: GetJobParams) -> Result<(String, String), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let job_id = validate_job_id(&params.job_id)?;
    Ok((project_id, job_id))
}

/// Validate `jobs.update`.
pub fn validate_update(
    params: UpdateJobParams,
) -> Result<(String, String, ValidatedPatch), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    let job_id = validate_job_id(&params.job_id)?;
    let patch = params.patch.unwrap_or_default();

    let status = match patch.status {
        Some(status) => Some(JobStatus::parse(&status)?),
        None => None,
    };
    if let Some(Some(exit_code)) = patch.exit_code {
        if !(MIN_EXIT_CODE..=MAX_EXIT_CODE).contains(&exit_code) {
            return Err(CoreError::invalid_params(format!(
                "params.patch.exitCode must be an integer between {MIN_EXIT_CODE} and \
                 {MAX_EXIT_CODE} or null"
            )));
        }
    }
    if let Some(message) = patch.message.as_deref() {
        if message.chars().count() > MAX_MESSAGE_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.patch.message must be at most {MAX_MESSAGE_CHARS} characters"
            )));
        }
    }
    let started_at = validate_timestamp(patch.started_at, "startedAt")?;
    let finished_at = validate_timestamp(patch.finished_at, "finishedAt")?;
    let artifacts = match patch.artifacts {
        Some(artifacts) => Some(validate_artifacts(artifacts)?),
        None => None,
    };
    if let Some(chunk) = patch.log_chunk.as_deref() {
        if chunk.chars().count() > MAX_LOG_CHUNK_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.patch.logChunk must be at most {MAX_LOG_CHUNK_CHARS} characters"
            )));
        }
    }

    Ok((
        project_id,
        job_id,
        ValidatedPatch {
            status,
            exit_code: patch.exit_code,
            message: patch.message,
            started_at,
            finished_at,
            artifacts,
            log_chunk: patch.log_chunk,
        },
    ))
}

/// Validate `jobs.clear`; returns the project id and the explicit id list, if any.
pub fn validate_clear(params: ClearJobsParams) -> Result<(String, Option<Vec<String>>), CoreError> {
    let project_id = crate::drafts::validate_project_id(&params.project_id)?;
    Ok((project_id, params.job_ids))
}

/// Validate `jobs.reconcileInterrupted`.
pub fn validate_reconcile(params: ReconcileInterruptedParams) -> Result<String, CoreError> {
    crate::drafts::validate_project_id(&params.project_id)
}

fn validate_job_id(value: &str) -> Result<String, CoreError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(CoreError::invalid_params(
            "params.jobId must be a non-empty string",
        ));
    }
    Ok(value.to_string())
}

fn validate_timestamp(value: Option<String>, label: &str) -> Result<Option<String>, CoreError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim();
    if chrono::DateTime::parse_from_rfc3339(value).is_err() {
        return Err(CoreError::invalid_params(format!(
            "params.patch.{label} must be an ISO 8601 timestamp"
        )));
    }
    Ok(Some(value.to_string()))
}

fn validate_artifacts(artifacts: Vec<JobArtifact>) -> Result<Vec<JobArtifact>, CoreError> {
    if artifacts.len() > MAX_ARTIFACTS {
        return Err(CoreError::invalid_params(format!(
            "params.patch.artifacts must contain at most {MAX_ARTIFACTS} items"
        )));
    }
    let mut validated = Vec::with_capacity(artifacts.len());
    for (index, artifact) in artifacts.into_iter().enumerate() {
        let name = artifact.name.trim();
        if name.is_empty() || name.chars().count() > MAX_ARTIFACT_NAME_CHARS {
            return Err(CoreError::invalid_params(format!(
                "params.patch.artifacts[{index}].name must be 1..{MAX_ARTIFACT_NAME_CHARS} \
                 characters"
            )));
        }
        if !(0..=MAX_ARTIFACT_BYTES).contains(&artifact.bytes) {
            return Err(CoreError::invalid_params(format!(
                "params.patch.artifacts[{index}].bytes must be an integer between 0 and \
                 {MAX_ARTIFACT_BYTES}"
            )));
        }
        validated.push(JobArtifact {
            name: name.to_string(),
            bytes: artifact.bytes,
        });
    }
    Ok(validated)
}

/// Create the `compute_jobs` table and its index. Idempotent.
pub fn ensure_jobs_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_COMPUTE_JOBS_TABLE)
        .map_err(|err| CoreError::storage(format!("cannot create compute_jobs: {err}")))?;
    existing_job_columns(conn)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sciark_compute_jobs_project \
         ON compute_jobs(project_id, created_at DESC);",
    )
    .map_err(|err| CoreError::storage(format!("cannot index compute_jobs: {err}")))?;
    Ok(())
}

/// `Some(columns)` when the table exists and has every required column; `None` when the
/// table does not exist (a profile that never created a job).
fn existing_job_columns(conn: &Connection) -> Result<Option<Vec<String>>, CoreError> {
    let columns = table_columns(conn, "compute_jobs")?;
    if columns.is_empty() {
        return Ok(None);
    }
    let missing: Vec<&str> = JOB_COLUMNS
        .iter()
        .copied()
        .filter(|required| !columns.iter().any(|column| column == required))
        .collect();
    if !missing.is_empty() {
        return Err(CoreError::storage(format!(
            "existing compute_jobs table is missing required column(s): {}",
            missing.join(", ")
        )));
    }
    Ok(Some(columns))
}

/// Insert one queued job and return the stored record.
pub fn create_job(
    conn: &Connection,
    project_id: &str,
    job: ValidatedJob,
) -> Result<ComputeJob, CoreError> {
    ensure_jobs_schema(conn)?;
    let now = now_iso8601();
    let id = uuid::Uuid::new_v4().to_string();
    let args_json = serde_json::to_string(&job.args)
        .map_err(|err| CoreError::internal(format!("cannot serialize job args: {err}")))?;
    let artifacts_json = serde_json::to_string(&Vec::<JobArtifact>::new())
        .map_err(|err| CoreError::internal(format!("cannot serialize job artifacts: {err}")))?;

    conn.execute(
        "INSERT INTO compute_jobs \
         (id, project_id, kind, title, script_path, args_json, timeout_seconds, artifacts_dir, \
          status, exit_code, message, log_tail, log_bytes, artifacts_json, created_at, \
          started_at, finished_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, '', '', 0, ?10, ?11, NULL, NULL, \
          ?11)",
        rusqlite::params![
            id,
            project_id,
            job.kind.as_str(),
            job.title,
            job.script_path,
            args_json,
            job.timeout_seconds,
            job.artifacts_dir,
            JobStatus::Queued.as_str(),
            artifacts_json,
            now,
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot insert compute job: {err}")))?;

    get_job(conn, project_id, &id)?.ok_or_else(|| {
        CoreError::internal("compute job was written but could not be read back".to_string())
    })
}

/// Read one job scoped to its project.
pub fn get_job(
    conn: &Connection,
    project_id: &str,
    job_id: &str,
) -> Result<Option<ComputeJob>, CoreError> {
    if existing_job_columns(conn)?.is_none() {
        return Ok(None);
    }
    let sql = format!("{SELECT_JOB_COLUMNS} WHERE project_id = ?1 AND id = ?2");
    let raw = conn
        .query_row(
            &sql,
            rusqlite::params![project_id, job_id],
            RawJob::from_row,
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot query compute job: {err}")))?;
    raw.map(RawJob::into_job).transpose()
}

/// List one project's jobs, newest first.
pub fn list_jobs(
    conn: &Connection,
    project_id: &str,
    limit: i64,
) -> Result<Vec<ComputeJob>, CoreError> {
    if existing_job_columns(conn)?.is_none() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "{SELECT_JOB_COLUMNS} WHERE project_id = ?1 \
         ORDER BY created_at DESC, rowid DESC LIMIT ?2"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query compute jobs: {err}")))?;
    let rows = stmt
        .query_map(rusqlite::params![project_id, limit], RawJob::from_row)
        .map_err(|err| CoreError::storage(format!("cannot query compute jobs: {err}")))?;
    let raw = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read compute job row: {err}")))?;
    raw.into_iter().map(RawJob::into_job).collect()
}

/// Apply one patch, enforcing the status whitelist and appending `logChunk`.
pub fn update_job(
    conn: &Connection,
    project_id: &str,
    job_id: &str,
    patch: ValidatedPatch,
) -> Result<ComputeJob, CoreError> {
    let current = get_job(conn, project_id, job_id)?
        .ok_or_else(|| CoreError::not_found(format!("job not found: {job_id}")))?;
    let current_status = JobStatus::from_wire(&current.status)
        .ok_or_else(|| CoreError::storage(format!("unknown job status: {}", current.status)))?;

    let status = match patch.status {
        Some(next) => {
            if !current_status.can_transition_to(next) {
                return Err(CoreError::invalid_params(format!(
                    "job status cannot change from {} to {}",
                    current_status.as_str(),
                    next.as_str()
                )));
            }
            next.as_str().to_string()
        }
        None => current.status.clone(),
    };
    let exit_code = match patch.exit_code {
        Some(exit_code) => exit_code,
        None => current.exit_code,
    };
    let message = patch.message.unwrap_or(current.message);
    let started_at = patch.started_at.or(current.started_at);
    let finished_at = patch.finished_at.or(current.finished_at);
    let artifacts = patch.artifacts.unwrap_or(current.artifacts);
    let artifacts_json = serde_json::to_string(&artifacts)
        .map_err(|err| CoreError::internal(format!("cannot serialize job artifacts: {err}")))?;

    let mut log_tail = current.log_tail;
    let mut log_bytes = current.log_bytes;
    if let Some(chunk) = patch.log_chunk {
        log_bytes = log_bytes.saturating_add(chunk.len() as i64);
        log_tail.push_str(&chunk);
        if log_tail.chars().count() > MAX_LOG_TAIL_CHARS {
            log_tail = truncated_log(&log_tail);
        }
    }

    let now = now_iso8601();
    let updated = conn
        .execute(
            "UPDATE compute_jobs SET status = ?2, exit_code = ?3, message = ?4, log_tail = ?5, \
             log_bytes = ?6, artifacts_json = ?7, started_at = ?8, finished_at = ?9, \
             updated_at = ?10 WHERE id = ?1 AND project_id = ?11",
            rusqlite::params![
                job_id,
                status,
                exit_code,
                message,
                log_tail,
                log_bytes,
                artifacts_json,
                started_at,
                finished_at,
                now,
                project_id,
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot update compute job: {err}")))?;
    if updated == 0 {
        return Err(CoreError::not_found(format!("job not found: {job_id}")));
    }

    get_job(conn, project_id, job_id)?.ok_or_else(|| {
        CoreError::internal("compute job was updated but could not be read back".to_string())
    })
}

/// Remove jobs: only terminal rows when `job_ids` is `None`, the listed rows otherwise.
pub fn clear_jobs(
    conn: &Connection,
    project_id: &str,
    job_ids: Option<&[String]>,
) -> Result<usize, CoreError> {
    if existing_job_columns(conn)?.is_none() {
        return Ok(0);
    }
    let removed = match job_ids {
        None => conn.execute(
            "DELETE FROM compute_jobs WHERE project_id = ?1 AND status IN \
             (?2, ?3, ?4, ?5)",
            rusqlite::params![
                project_id,
                JobStatus::Succeeded.as_str(),
                JobStatus::Failed.as_str(),
                JobStatus::Cancelled.as_str(),
                JobStatus::Interrupted.as_str(),
            ],
        ),
        Some([]) => Ok(0),
        Some(ids) => {
            let placeholders = (0..ids.len())
                .map(|index| format!("?{}", index + 2))
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "DELETE FROM compute_jobs WHERE project_id = ?1 AND id IN ({placeholders})"
            );
            let mut values: Vec<SqlValue> = Vec::with_capacity(ids.len() + 1);
            values.push(SqlValue::Text(project_id.to_string()));
            values.extend(ids.iter().cloned().map(SqlValue::Text));
            conn.execute(&sql, params_from_iter(values))
        }
    }
    .map_err(|err| CoreError::storage(format!("cannot clear compute jobs: {err}")))?;
    Ok(removed)
}

/// Turn every `queued`/`running` job of one project into `interrupted`.
pub fn reconcile_interrupted(conn: &Connection, project_id: &str) -> Result<usize, CoreError> {
    if existing_job_columns(conn)?.is_none() {
        return Ok(0);
    }
    let now = now_iso8601();
    let updated = conn
        .execute(
            "UPDATE compute_jobs SET status = 'interrupted', message = ?2, finished_at = ?3, \
             updated_at = ?3 WHERE project_id = ?1 AND status IN ('queued', 'running')",
            rusqlite::params![project_id, INTERRUPTED_MESSAGE, now],
        )
        .map_err(|err| CoreError::storage(format!("cannot reconcile compute jobs: {err}")))?;
    Ok(updated)
}

fn truncated_log(log: &str) -> String {
    let chars: Vec<char> = log.chars().collect();
    let start = chars.len().saturating_sub(MAX_LOG_TAIL_CHARS);
    let tail: String = chars[start..].iter().collect();
    format!("{LOG_TRUNCATION_MARKER}{tail}")
}

/// Row shape as read from SQLite, before the JSON columns are decoded.
struct RawJob {
    id: String,
    project_id: String,
    kind: String,
    title: String,
    script_path: String,
    args_json: String,
    timeout_seconds: i64,
    artifacts_dir: Option<String>,
    status: String,
    exit_code: Option<i64>,
    message: String,
    log_tail: String,
    log_bytes: i64,
    artifacts_json: String,
    created_at: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    updated_at: String,
}

impl RawJob {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            project_id: row.get(1)?,
            kind: row.get(2)?,
            title: row.get(3)?,
            script_path: row.get(4)?,
            args_json: row.get(5)?,
            timeout_seconds: row.get(6)?,
            artifacts_dir: row.get(7)?,
            status: row.get(8)?,
            exit_code: row.get(9)?,
            message: row.get(10)?,
            log_tail: row.get(11)?,
            log_bytes: row.get(12)?,
            artifacts_json: row.get(13)?,
            created_at: row.get(14)?,
            started_at: row.get(15)?,
            finished_at: row.get(16)?,
            updated_at: row.get(17)?,
        })
    }

    fn into_job(self) -> Result<ComputeJob, CoreError> {
        JobKind::from_wire(&self.kind)
            .ok_or_else(|| CoreError::storage(format!("unknown job kind: {}", self.kind)))?;
        JobStatus::from_wire(&self.status)
            .ok_or_else(|| CoreError::storage(format!("unknown job status: {}", self.status)))?;
        let args: Vec<String> = serde_json::from_str(&self.args_json).map_err(|err| {
            CoreError::storage(format!("compute job {} has invalid args: {err}", self.id))
        })?;
        let artifacts: Vec<JobArtifact> =
            serde_json::from_str(&self.artifacts_json).map_err(|err| {
                CoreError::storage(format!(
                    "compute job {} has invalid artifacts: {err}",
                    self.id
                ))
            })?;
        Ok(ComputeJob {
            id: self.id,
            project_id: self.project_id,
            kind: self.kind,
            title: self.title,
            script_path: self.script_path,
            args,
            timeout_seconds: self.timeout_seconds,
            artifacts_dir: self.artifacts_dir,
            status: self.status,
            exit_code: self.exit_code,
            message: self.message,
            log_tail: self.log_tail,
            log_bytes: self.log_bytes,
            artifacts,
            created_at: self.created_at,
            started_at: self.started_at,
            finished_at: self.finished_at,
            updated_at: self.updated_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_whitelist_matches_the_contract() {
        for status in JobStatus::ALL {
            for next in JobStatus::ALL {
                let expected = matches!(
                    (status, next),
                    (
                        JobStatus::Queued,
                        JobStatus::Running
                            | JobStatus::Cancelled
                            | JobStatus::Failed
                            | JobStatus::Interrupted
                    ) | (
                        JobStatus::Running,
                        JobStatus::Succeeded
                            | JobStatus::Failed
                            | JobStatus::Cancelled
                            | JobStatus::Interrupted
                    )
                );
                assert_eq!(status.can_transition_to(next), expected);
            }
        }
        assert!(!JobStatus::Queued.is_terminal());
        assert!(JobStatus::Succeeded.is_terminal());
        assert!(JobStatus::Failed.is_terminal());
        assert!(JobStatus::Cancelled.is_terminal());
        assert!(JobStatus::Interrupted.is_terminal());
    }

    #[test]
    fn script_extensions_follow_the_contract() {
        assert!(JobKind::Python.accepts_script_path("code/fit.py"));
        assert!(JobKind::Python.accepts_script_path("code/fit.pyw"));
        assert!(!JobKind::Python.accepts_script_path("code/fit.PY"));
        assert!(JobKind::R.accepts_script_path("code/fit.r"));
        assert!(JobKind::R.accepts_script_path("code/fit.R"));
        assert!(!JobKind::R.accepts_script_path("code/fit.Rmd"));
        assert!(JobKind::Shell.accepts_script_path("run"));
        assert!(JobKind::Shell.accepts_script_path("scripts/run.sh"));
        assert!(JobKind::Shell.accepts_script_path("scripts/run.ps1"));
        assert!(JobKind::Shell.accepts_script_path("scripts/run.bat"));
        assert!(JobKind::Shell.accepts_script_path("scripts/run.cmd"));
        assert!(!JobKind::Shell.accepts_script_path("scripts/run.py"));
        assert!(!JobKind::Shell.accepts_script_path("scripts/run."));
    }

    #[test]
    fn truncation_keeps_the_newest_chars_and_one_marker() {
        let body = "日".repeat(MAX_LOG_TAIL_CHARS + 10);
        let truncated = truncated_log(&body);
        assert_eq!(truncated.chars().count(), MAX_LOG_TAIL_CHARS + 24);
        assert!(truncated.starts_with(LOG_TRUNCATION_MARKER));
        let body_part: String = truncated.chars().skip(24).collect();
        assert_eq!(body_part.chars().count(), MAX_LOG_TAIL_CHARS);
        assert!(body_part.chars().all(|value| value == '日'));
        assert_eq!(
            truncated.trim_start_matches(LOG_TRUNCATION_MARKER),
            body_part
        );
    }
}

//! Tauri commands exposing `sciark-desktop-runtime` services strictly to the trusted `main`
//! window (the `campus-browser` window remains excluded from all capabilities / zero IPC).

use crate::core_bridge::{call_core_sync, CoreState};
use sciark_core::Core;
use sciark_desktop_runtime::compute_jobs::{
    detect_all_runtimes, load_runtime_settings, save_runtime_settings, ComputeJobRunner,
    JobGateway, JobRuntimeInfo, JobRuntimeSettings, StartJobInput,
};
use sciark_desktop_runtime::data_dir::{self, DataDirStatus};
use sciark_desktop_runtime::local_cli::{self, LocalCliStatus};
use sciark_desktop_runtime::model_gateway::{
    ModelChatMessage, ModelChatResult, ModelGateway, ModelListResult, ModelProfileInput,
};
use sciark_desktop_runtime::model_vault::ModelKeyVault;
use sciark_desktop_runtime::update_rules::{
    download_and_verify, is_allowed_download_url, normalize_sha256, safe_version_directory,
    validate_asset_file_name, validate_github_repo, UpdateDownloadResult, MAX_ASSET_BYTES,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Clone)]
pub struct RuntimeState {
    pub gateway: Arc<ModelGateway>,
    pub job_runner: Arc<ComputeJobRunner>,
}

impl RuntimeState {
    pub fn new() -> Self {
        Self {
            gateway: Arc::new(ModelGateway::new()),
            job_runner: Arc::new(ComputeJobRunner::new()),
        }
    }
}

struct CoreJobGateway {
    core: Arc<Core>,
    app: AppHandle,
}

impl JobGateway for CoreJobGateway {
    fn create_job(&self, project_id: &str, job_payload: Value) -> Result<Value, String> {
        let res = call_core_sync(
            &self.core,
            "jobs.create",
            json!({
                "projectId": project_id,
                "job": job_payload,
            }),
        )?;
        let _ = self.app.emit_to("main", "jobs:updated", &res);
        Ok(res)
    }

    fn update_job(&self, project_id: &str, job_id: &str, patch: Value) -> Result<Value, String> {
        let res = call_core_sync(
            &self.core,
            "jobs.update",
            json!({
                "projectId": project_id,
                "jobId": job_id,
                "patch": patch,
            }),
        )?;
        let _ = self.app.emit_to("main", "jobs:updated", &res);
        Ok(res)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobRuntimesResponse {
    pub settings: JobRuntimeSettings,
    pub runtimes: Vec<JobRuntimeInfo>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartJobRequest {
    pub project_id: String,
    pub kind: String,
    pub title: String,
    pub script_path: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub timeout_seconds: Option<u64>,
    pub artifacts_dir: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateValidationSummary {
    pub github_repo_ok: bool,
    pub url_allowed: bool,
    pub file_name_ok: bool,
    pub sha256_ok: bool,
    pub errors: Vec<String>,
}

// -----------------------------------------------------------------------------
// Data directory preference
// -----------------------------------------------------------------------------

#[tauri::command]
pub fn desktop_data_dir_status() -> Result<DataDirStatus, String> {
    Ok(data_dir::describe_current_target())
}

#[tauri::command]
pub fn desktop_data_dir_set(directory: String) -> Result<DataDirStatus, String> {
    let saved = data_dir::save_preference(&directory)?;
    data_dir::apply_directory(Some(&saved));
    Ok(data_dir::describe_current_target())
}

#[tauri::command]
pub fn desktop_data_dir_reset() -> Result<DataDirStatus, String> {
    data_dir::clear_preference()?;
    data_dir::reset_environment();
    Ok(data_dir::describe_current_target())
}

// -----------------------------------------------------------------------------
// OS DPAPI model key vault (keys never re-enter JS or SQLite)
// -----------------------------------------------------------------------------

#[tauri::command]
pub fn model_key_save(profile_id: String, base_url: String, api_key: String) -> Result<(), String> {
    let vault = ModelKeyVault::default_vault()?;
    vault.save_key(&profile_id, &base_url, &api_key)
}

#[tauri::command]
pub fn model_key_has(profile_id: String, base_url: String) -> Result<bool, String> {
    let vault = ModelKeyVault::default_vault()?;
    Ok(vault.has_key(&profile_id, &base_url))
}

#[tauri::command]
pub fn model_key_clear(profile_id: String, base_url: String) -> Result<(), String> {
    let vault = ModelKeyVault::default_vault()?;
    vault.clear_key(&profile_id, &base_url)
}

fn load_profile_key(profile: &ModelProfileInput) -> Result<String, String> {
    if profile.transport.trim().eq_ignore_ascii_case("local-cli") {
        return Ok(String::new());
    }
    let vault = ModelKeyVault::default_vault()?;
    vault
        .load_key(&profile.id, &profile.base_url)?
        .ok_or_else(|| "尚未为该模型配置保存 API 密钥。".to_string())
}

// -----------------------------------------------------------------------------
// Model gateway & local CLI
// -----------------------------------------------------------------------------

#[tauri::command]
pub async fn model_list_remote(
    state: State<'_, RuntimeState>,
    profile: ModelProfileInput,
) -> Result<ModelListResult, String> {
    let key = load_profile_key(&profile)?;
    Ok(state.gateway.list_models(&profile, &key).await)
}

#[tauri::command]
pub async fn model_chat(
    state: State<'_, RuntimeState>,
    profile: ModelProfileInput,
    messages: Vec<ModelChatMessage>,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
) -> Result<ModelChatResult, String> {
    let key = load_profile_key(&profile)?;
    Ok(state
        .gateway
        .chat(&profile, &key, &messages, temperature, max_tokens)
        .await)
}

#[tauri::command]
pub async fn model_chat_stream(
    app: AppHandle,
    state: State<'_, RuntimeState>,
    request_id: String,
    profile: ModelProfileInput,
    messages: Vec<ModelChatMessage>,
    temperature: Option<f64>,
    max_tokens: Option<u32>,
) -> Result<ModelChatResult, String> {
    let key = load_profile_key(&profile)?;
    let req_id = request_id;
    let res = state
        .gateway
        .chat_stream(
            &profile,
            &key,
            &messages,
            temperature,
            max_tokens,
            |delta| {
                let _ = app.emit_to(
                    "main",
                    "model:delta",
                    json!({
                        "requestId": req_id,
                        "delta": delta,
                    }),
                );
            },
        )
        .await;
    Ok(res)
}

#[tauri::command]
pub async fn local_cli_detect_all() -> Result<Vec<LocalCliStatus>, String> {
    Ok(local_cli::detect_all().await)
}

// -----------------------------------------------------------------------------
// Compute jobs
// -----------------------------------------------------------------------------

#[tauri::command]
pub async fn jobs_detect_runtimes() -> Result<JobRuntimesResponse, String> {
    let settings = load_runtime_settings();
    let runtimes = detect_all_runtimes(&settings).await;
    Ok(JobRuntimesResponse { settings, runtimes })
}

#[tauri::command]
pub async fn jobs_save_runtimes(
    python_path: Option<String>,
    r_path: Option<String>,
) -> Result<JobRuntimesResponse, String> {
    let settings = JobRuntimeSettings {
        python_path,
        r_path,
    };
    save_runtime_settings(&settings)?;
    let stored = load_runtime_settings();
    let runtimes = detect_all_runtimes(&stored).await;
    Ok(JobRuntimesResponse {
        settings: stored,
        runtimes,
    })
}

#[tauri::command]
pub async fn jobs_start(
    app: AppHandle,
    core_state: State<'_, CoreState>,
    runtime_state: State<'_, RuntimeState>,
    params: StartJobRequest,
) -> Result<Value, String> {
    let core = Arc::clone(&core_state.core);
    let project_id = params.project_id.clone();

    let (data_dir_str, project_file_path) = tokio::task::spawn_blocking(move || {
        let status = data_dir::describe_current_target();
        let file_path = call_core_sync(&core, "projects.get", json!({ "id": project_id }))
            .ok()
            .and_then(|v| {
                v.pointer("/project/filePath")
                    .or_else(|| v.get("filePath"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
            })
            .or_else(|| {
                call_core_sync(&core, "app.bootstrap", json!({}))
                    .ok()
                    .and_then(|boot| {
                        boot.get("projects")
                            .and_then(Value::as_array)
                            .and_then(|arr| {
                                arr.iter().find(|p| {
                                    p.get("id").and_then(Value::as_str) == Some(project_id.as_str())
                                })
                            })
                            .and_then(|p| p.get("filePath").and_then(Value::as_str))
                            .map(ToString::to_string)
                    })
            });
        (status.data_dir, file_path)
    })
    .await
    .map_err(|e| format!("读取课题路径失败：{e}"))?;

    let settings = load_runtime_settings();
    let gateway: Arc<dyn JobGateway> = Arc::new(CoreJobGateway {
        core: Arc::clone(&core_state.core),
        app,
    });

    runtime_state
        .job_runner
        .start_job(
            gateway,
            StartJobInput {
                project_id: params.project_id,
                project_file_path,
                kind: params.kind,
                title: params.title,
                script_path: params.script_path,
                args: params.args,
                timeout_seconds: params.timeout_seconds,
                artifacts_dir: params.artifacts_dir,
            },
            &data_dir_str,
            &settings,
        )
        .await
}

#[tauri::command]
pub fn jobs_cancel(state: State<'_, RuntimeState>, job_id: String) -> Result<bool, String> {
    Ok(state.job_runner.cancel(&job_id))
}

// -----------------------------------------------------------------------------
// Verified update rules & download
// -----------------------------------------------------------------------------

#[tauri::command]
pub fn desktop_update_validate(
    github_repo: String,
    url: String,
    file_name: String,
    sha256: String,
) -> Result<UpdateValidationSummary, String> {
    let mut errors = Vec::new();
    let github_repo_ok = match validate_github_repo(&github_repo) {
        Ok(()) => true,
        Err(e) => {
            errors.push(e);
            false
        }
    };
    let url_allowed = is_allowed_download_url(&url);
    if !url_allowed {
        errors.push("更新包地址必须是 https://（本地测试仅允许回环 http://）。".to_string());
    }
    let file_name_ok = match validate_asset_file_name(&file_name, "windows") {
        Ok(_) => true,
        Err(e) => {
            errors.push(e);
            false
        }
    };
    let sha256_ok = normalize_sha256(&sha256).is_some();
    if !sha256_ok {
        errors.push("更新包 SHA-256 必须是 64 位十六进制字符。".to_string());
    }
    Ok(UpdateValidationSummary {
        github_repo_ok,
        url_allowed,
        file_name_ok,
        sha256_ok,
        errors,
    })
}

#[tauri::command]
pub async fn desktop_update_download(
    url: String,
    file_name: String,
    expected_sha256: String,
    expected_bytes: Option<u64>,
    version: String,
) -> Result<UpdateDownloadResult, String> {
    let safe_name = validate_asset_file_name(&file_name, "windows")?;
    let safe_ver = safe_version_directory(&version);
    let dest = data_dir::local_app_data_dir()
        .join("SciArk")
        .join("updates")
        .join(&safe_ver)
        .join(&safe_name);
    download_and_verify(
        &url,
        &dest,
        &expected_sha256,
        expected_bytes,
        MAX_ASSET_BYTES,
        &version,
        &safe_name,
    )
    .await
}

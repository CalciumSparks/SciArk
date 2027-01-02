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
        let file_path = call_core_sync(&core, "app.bootstrap", json!({}))
            .ok()
            .and_then(|boot| {
                boot.get("projects")
                    .and_then(Value::as_array)
                    .and_then(|arr| {
                        arr.iter().find(|p| {
                            p.get("id").and_then(Value::as_str) == Some(project_id.as_str())
                        })
                    })
                    .and_then(|p| {
                        p.get("filePath")
                            .and_then(Value::as_str)
                            .filter(|s| !s.trim().is_empty())
                            .or_else(|| {
                                p.get("workspaceDir")
                                    .and_then(Value::as_str)
                                    .filter(|s| !s.trim().is_empty())
                            })
                    })
                    .map(ToString::to_string)
            });
        let resolved_dir = sciark_desktop_runtime::compute_jobs::resolve_project_directory(
            &project_id,
            file_path.as_deref(),
            &status.data_dir,
        );
        if !resolved_dir.exists()
            && sciark_desktop_runtime::compute_jobs::is_inside(
                std::path::Path::new(&status.data_dir),
                &resolved_dir,
            )
        {
            let _ = std::fs::create_dir_all(&resolved_dir);
        }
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

fn current_update_platform() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "linux"
    }
}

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
    let file_name_ok = match validate_asset_file_name(&file_name, current_update_platform()) {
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
    let safe_name = validate_asset_file_name(&file_name, current_update_platform())?;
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

// -----------------------------------------------------------------------------
// Safe PDF reading (only paths returned by sciark-core), RIS file import, reveal
// -----------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperPdfBytesResponse {
    pub base64: String,
    pub file_name: String,
    pub bytes: usize,
    pub path: String,
}

#[tauri::command]
pub async fn desktop_read_paper_pdf(
    core_state: State<'_, CoreState>,
    project_id: String,
    paper_id: String,
) -> Result<PaperPdfBytesResponse, String> {
    use base64::engine::general_purpose::STANDARD as BASE64;
    use base64::Engine;

    const MAX_PDF_BYTES: u64 = 50 * 1024 * 1024;
    let core = Arc::clone(&core_state.core);
    tokio::task::spawn_blocking(move || {
        let res = call_core_sync(
            &core,
            "papers.pdf",
            json!({ "projectId": project_id, "paperId": paper_id }),
        )?;
        let path_str = res
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| "核心未返回 PDF 路径。".to_string())?
            .to_string();
        let file_path = std::path::PathBuf::from(&path_str);
        let meta = std::fs::metadata(&file_path).map_err(|e| format!("无法读取 PDF：{e}"))?;
        if meta.len() > MAX_PDF_BYTES {
            return Err("PDF 文件超过 50 MiB 预览上限。".to_string());
        }
        let bytes = std::fs::read(&file_path).map_err(|e| format!("读取 PDF 失败：{e}"))?;
        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("paper.pdf")
            .to_string();
        Ok(PaperPdfBytesResponse {
            base64: BASE64.encode(&bytes),
            file_name,
            bytes: bytes.len(),
            path: path_str,
        })
    })
    .await
    .map_err(|e| format!("读取 PDF 任务失败：{e}"))?
}

#[tauri::command]
pub async fn desktop_import_ris_file(
    core_state: State<'_, CoreState>,
    project_id: String,
    file_path: String,
) -> Result<Value, String> {
    const MAX_RIS_BYTES: u64 = 10 * 1024 * 1024;
    let core = Arc::clone(&core_state.core);
    tokio::task::spawn_blocking(move || {
        let p = std::path::PathBuf::from(file_path.trim());
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "ris" {
            return Err("仅支持导入 .ris 文件。".to_string());
        }
        let meta = std::fs::metadata(&p).map_err(|e| format!("无法读取 RIS 文件：{e}"))?;
        if meta.len() > MAX_RIS_BYTES {
            return Err("RIS 文件超过 10 MiB 上限。".to_string());
        }
        let text = std::fs::read_to_string(&p).map_err(|e| format!("读取 RIS 文本失败：{e}"))?;
        call_core_sync(
            &core,
            "papers.importRis",
            json!({
                "projectId": project_id,
                "ris": text,
                "source": "campus",
                "tags": ["Campus"],
            }),
        )
    })
    .await
    .map_err(|e| format!("导入 RIS 任务失败：{e}"))?
}

#[tauri::command]
pub async fn desktop_import_uploaded_file(
    core_state: State<'_, CoreState>,
    project_id: String,
    file_name: String,
    base64: String,
    target: String,
) -> Result<Value, String> {
    use base64::engine::general_purpose::STANDARD as BASE64;
    use base64::Engine;
    use std::sync::atomic::{AtomicU64, Ordering};

    static UPLOAD_COUNTER: AtomicU64 = AtomicU64::new(1);
    const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;

    let safe_name = std::path::Path::new(file_name.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "文件名无效。".to_string())?;
    let clean_name: String = safe_name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();

    let ext = std::path::Path::new(&clean_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "pdf" && ext != "docx" {
        return Err("仅支持上传导入 .pdf 或 .docx 文件。".to_string());
    }

    let target_norm = target.trim().to_ascii_lowercase();
    if target_norm != "paper_pdf" && target_norm != "material" {
        return Err("未知的导入目标类型。".to_string());
    }
    if target_norm == "paper_pdf" && ext != "pdf" {
        return Err("文献 PDF 仅支持 .pdf 文件。".to_string());
    }

    let core = Arc::clone(&core_state.core);
    tokio::task::spawn_blocking(move || {
        let bytes = BASE64
            .decode(base64.trim())
            .map_err(|e| format!("文件编码解析失败：{e}"))?;
        if bytes.is_empty() {
            return Err("上传的文件内容为空。".to_string());
        }
        if bytes.len() > MAX_UPLOAD_BYTES {
            return Err("文件超过 50 MiB 导入上限。".to_string());
        }

        let seq = UPLOAD_COUNTER.fetch_add(1, Ordering::Relaxed);
        let stamp = chrono::Utc::now().timestamp_millis();
        let temp_dir = std::env::temp_dir()
            .join("sciark-uploads")
            .join(format!("{stamp}-{seq}"));
        std::fs::create_dir_all(&temp_dir).map_err(|e| format!("无法创建临时目录：{e}"))?;
        let temp_file = temp_dir.join(&clean_name);

        let result = (|| -> Result<Value, String> {
            std::fs::write(&temp_file, &bytes).map_err(|e| format!("写入临时文件失败：{e}"))?;
            let path_str = temp_file.to_string_lossy().to_string();
            if target_norm == "paper_pdf" {
                call_core_sync(
                    &core,
                    "papers.importPdf",
                    json!({
                        "projectId": project_id,
                        "sourcePath": path_str,
                    }),
                )
            } else {
                call_core_sync(
                    &core,
                    "materials.import",
                    json!({
                        "projectId": project_id,
                        "format": ext,
                        "fileName": clean_name,
                        "sourcePath": path_str,
                    }),
                )
            }
        })();

        let _ = std::fs::remove_file(&temp_file);
        let _ = std::fs::remove_dir_all(&temp_dir);
        result
    })
    .await
    .map_err(|e| format!("导入文件任务失败：{e}"))?
}

#[tauri::command]
pub fn desktop_reveal_file(core_state: State<'_, CoreState>, path: String) -> Result<(), String> {
    let target = std::path::PathBuf::from(path.trim());
    if !target.exists() {
        return Err("目标文件不存在。".to_string());
    }
    let data_root = std::path::PathBuf::from(data_dir::describe_current_target().data_dir);
    let updates_root = data_dir::local_app_data_dir()
        .join("SciArk")
        .join("updates");
    let mut inside_allowed = sciark_desktop_runtime::compute_jobs::is_inside(&data_root, &target)
        || sciark_desktop_runtime::compute_jobs::is_inside(&updates_root, &target);
    if !inside_allowed {
        if let Ok(boot) = call_core_sync(&core_state.core, "app.bootstrap", json!({})) {
            if let Some(projects) = boot.get("projects").and_then(Value::as_array) {
                for p in projects {
                    if let Some(ws) = p.get("workspaceDir").and_then(Value::as_str) {
                        let ws_path = std::path::PathBuf::from(ws.trim());
                        if !ws.trim().is_empty()
                            && sciark_desktop_runtime::compute_jobs::is_inside(&ws_path, &target)
                        {
                            inside_allowed = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    if !inside_allowed {
        return Err(
            "出于安全考虑，仅允许在资源管理器中定位 SciArk 数据目录、课题目录或更新目录内的文件。"
                .to_string(),
        );
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", target.to_string_lossy()))
            .spawn()
            .map_err(|e| format!("无法打开资源管理器：{e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R"])
            .arg(&target)
            .spawn()
            .map_err(|e| format!("无法打开 Finder：{e}"))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let dir = target.parent().unwrap_or(&target);
        std::process::Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("无法打开文件管理器：{e}"))?;
        Ok(())
    }
}

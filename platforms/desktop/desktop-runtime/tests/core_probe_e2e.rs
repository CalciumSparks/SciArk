//! Native Rust end-to-end probe suite replacing `SciArk.NativeCore.Probe` (Stage 3 of C#
//! removal). Wires `sciark-desktop-runtime` and `sciark-campus-core` directly to a real
//! `sciark-core::Core` backed by an isolated temporary SQLite database.

use chrono::{DateTime, Utc};
use sciark_campus_core::campus_policy::{CampusOriginAllowlist, SchoolAllowlistInput};
use sciark_core::{Core, CorePaths};
#[cfg(unix)]
use sciark_desktop_runtime::compute_jobs::{
    ComputeJobRunner, JobGateway, JobRuntimeSettings, StartJobInput,
};
use sciark_desktop_runtime::lan::{
    create_secret, is_valid_grant_id, LanGuestClient, LanHostBackend, LanHostError, LanHostService,
    LanInviteBoard, LanInviteResolveError, LanPairDevice, LanPairHostDevice, LanPairRequest,
    LanPairResponse, LanSecretStore, LanSummaryCounts, LanSummaryDraft, LanSummaryProject,
    LanSummaryResponse,
};
use sciark_desktop_runtime::model_gateway::{ModelChatMessage, ModelGateway, ModelProfileInput};
use sciark_desktop_runtime::model_vault::{KeyCipher, ModelKeyVault};
use sciark_desktop_runtime::update_rules::{
    is_allowed_download_url, normalize_sha256, safe_version_directory, validate_asset_file_name,
    validate_github_repo,
};
use serde_json::{json, Value};
use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(unix)]
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sciark-e2e-{prefix}-{}", Uuid::new_v4()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(not(windows))]
struct TestEntropyCipher;

#[cfg(not(windows))]
impl KeyCipher for TestEntropyCipher {
    fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plaintext
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ entropy[i % entropy.len()] ^ 0x3C)
            .collect())
    }

    fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        self.protect(ciphertext, entropy)
    }
}

#[cfg(windows)]
type SuiteCipher = sciark_desktop_runtime::model_vault::PlatformKeyCipher;
#[cfg(not(windows))]
type SuiteCipher = TestEntropyCipher;

fn suite_cipher() -> SuiteCipher {
    #[cfg(windows)]
    {
        sciark_desktop_runtime::model_vault::PlatformKeyCipher
    }
    #[cfg(not(windows))]
    {
        TestEntropyCipher
    }
}

fn new_core(dir: &Path) -> Arc<Core> {
    let paths = CorePaths::new(dir.to_path_buf(), dir.join("sciark.db"));
    Arc::new(Core::new(paths))
}

fn call_ok(core: &Core, method: &str, params: Value) -> Value {
    let req = json!({
        "id": "e2e-probe",
        "method": method,
        "params": params,
    })
    .to_string();
    let out = core.dispatch(&req);
    let env: Value = serde_json::from_str(&out.body).expect("valid core JSON");
    assert_eq!(
        env.get("ok").and_then(Value::as_bool),
        Some(true),
        "{method} failed: {}",
        out.body
    );
    env.get("result").cloned().unwrap_or(Value::Null)
}

fn call_raw(core: &Core, method: &str, params: Value) -> Value {
    let req = json!({
        "id": "e2e-probe",
        "method": method,
        "params": params,
    })
    .to_string();
    let out = core.dispatch(&req);
    serde_json::from_str(&out.body).expect("valid core JSON")
}

async fn spawn_http_mock(raw_response: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf).await;
            let _ = sock.write_all(&raw_response).await;
            let _ = sock.shutdown().await;
        }
    });
    format!("http://127.0.0.1:{}/v1", addr.port())
}

#[test]
fn core_contract_bootstrap_demo_and_error_envelopes() {
    let tmp = TempDir::new("contract");
    let core = new_core(tmp.path());

    let ver = call_ok(&core, "core.version", json!({}));
    assert_eq!(ver.get("contract").and_then(Value::as_i64), Some(1));
    assert!(!ver
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty());

    let boot = call_ok(&core, "app.bootstrap", json!({}));
    assert!(boot.get("projects").and_then(Value::as_array).is_some());
    assert!(boot.get("settings").and_then(Value::as_object).is_some());
    assert!(!boot
        .get("dataDir")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty());

    let seeded = call_ok(&core, "sandbox.seedDemo", json!({}));
    let project_id = seeded
        .get("projectId")
        .and_then(Value::as_str)
        .expect("demo projectId");
    let listed = call_ok(&core, "projects.list", json!({}));
    assert!(listed.as_array().is_some_and(|arr| arr
        .iter()
        .any(|p| p.get("id").and_then(Value::as_str) == Some(project_id))));

    let unknown = call_raw(&core, "nonexistent.method.probe", json!({}));
    assert_eq!(unknown.get("ok").and_then(Value::as_bool), Some(false));
    assert!(unknown
        .pointer("/error/code")
        .and_then(Value::as_str)
        .is_some_and(|c| !c.is_empty()));

    let missing = call_raw(&core, "projects.open", json!({ "id": "does-not-exist" }));
    assert_eq!(missing.get("ok").and_then(Value::as_bool), Some(false));
}

#[tokio::test]
async fn model_profiles_zero_secret_vault_and_loopback_gateway_e2e() {
    let tmp = TempDir::new("models");
    let core = new_core(tmp.path());
    let chat_body = r#"{"model":"mock-e2e","choices":[{"message":{"content":"probe-ok"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2,"total_tokens":6}}"#;
    let chat_raw = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{chat_body}",
        chat_body.len()
    );
    let base_url = spawn_http_mock(chat_raw.into_bytes()).await;

    let saved = call_ok(
        &core,
        "models.profiles.save",
        json!({
            "label": "E2E Mock",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": base_url,
            "model": "mock-e2e",
            "enabled": true,
        }),
    );
    let profile_id = saved
        .pointer("/profile/id")
        .or_else(|| saved.get("id"))
        .and_then(Value::as_str)
        .expect("saved profile id")
        .to_string();

    let vault = ModelKeyVault::new(tmp.path().join("model-keys"), suite_cipher());
    let secret = "sk-e2e-never-in-sqlite-999";
    vault
        .save_key(&profile_id, &base_url, secret)
        .expect("save key");

    let profiles_json = call_ok(&core, "models.profiles.get", json!({})).to_string();
    assert!(!profiles_json.contains(secret));
    let settings_path = tmp.path().join("settings.json");
    if settings_path.exists() {
        let settings_text = fs::read_to_string(&settings_path).unwrap();
        assert!(!settings_text.contains(secret));
    }

    let loaded_key = vault
        .load_key(&profile_id, &base_url)
        .expect("load key")
        .expect("key exists");
    let gw = ModelGateway::new();
    let profile = ModelProfileInput {
        id: profile_id.clone(),
        label: "E2E Mock".to_string(),
        kind: "chat".to_string(),
        transport: "byok".to_string(),
        base_url: base_url.clone(),
        model: "mock-e2e".to_string(),
        cli_agent: None,
    };
    let chat_res = gw
        .chat(
            &profile,
            &loaded_key,
            &[ModelChatMessage {
                role: "user".to_string(),
                content: "ping".to_string(),
            }],
            Some(0.1),
            Some(32),
        )
        .await;
    assert!(chat_res.success, "chat failed: {:?}", chat_res.error);
    assert_eq!(chat_res.content, "probe-ok");
    assert_eq!(chat_res.usage.unwrap().total_tokens, 6);

    let sse = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"A\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"B\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n"
    );
    let sse_raw = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse}",
        sse.len()
    );
    let sse_url = spawn_http_mock(sse_raw.into_bytes()).await;
    let sse_profile = ModelProfileInput {
        base_url: sse_url,
        ..profile
    };
    let mut deltas = Vec::new();
    let stream_res = gw
        .chat_stream(
            &sse_profile,
            &loaded_key,
            &[ModelChatMessage {
                role: "user".to_string(),
                content: "stream".to_string(),
            }],
            None,
            None,
            |d| deltas.push(d.to_string()),
        )
        .await;
    assert!(stream_res.success);
    assert_eq!(deltas, vec!["A", "B"]);

    call_ok(&core, "models.profiles.delete", json!({ "id": profile_id }));
}

#[cfg(unix)]
struct RealCoreJobGateway {
    core: Arc<Core>,
}

#[cfg(unix)]
impl JobGateway for RealCoreJobGateway {
    fn create_job(&self, project_id: &str, job_payload: Value) -> Result<Value, String> {
        Ok(call_ok(
            &self.core,
            "jobs.create",
            json!({ "projectId": project_id, "job": job_payload }),
        ))
    }

    fn update_job(&self, project_id: &str, job_id: &str, patch: Value) -> Result<Value, String> {
        Ok(call_ok(
            &self.core,
            "jobs.update",
            json!({ "projectId": project_id, "jobId": job_id, "patch": patch }),
        ))
    }
}

#[cfg(unix)]
#[tokio::test]
async fn compute_jobs_real_core_ledger_and_reconcile_e2e() {
    let tmp = TempDir::new("jobs");
    let core = new_core(tmp.path());
    let created_proj = call_ok(
        &core,
        "projects.create",
        json!({
            "title": "Job E2E",
            "field": "CS",
            "question": "Does job ledger persist?",
        }),
    );
    let project_id = created_proj
        .pointer("/project/id")
        .or_else(|| created_proj.get("id"))
        .and_then(Value::as_str)
        .expect("project id")
        .to_string();

    let proj_dir = tmp.path().join("projects").join(&project_id);
    fs::create_dir_all(&proj_dir).unwrap();
    fs::write(
        proj_dir.join("probe.sh"),
        "echo real-core-job\nmkdir -p out\necho ok > out/result.csv\n",
    )
    .unwrap();

    let runner = Arc::new(ComputeJobRunner::new());
    let gateway: Arc<dyn JobGateway> = Arc::new(RealCoreJobGateway {
        core: Arc::clone(&core),
    });
    let created = runner
        .start_job(
            gateway,
            StartJobInput {
                project_id: project_id.clone(),
                project_file_path: None,
                kind: "shell".to_string(),
                title: "E2E Shell Probe".to_string(),
                script_path: "probe.sh".to_string(),
                args: vec![],
                timeout_seconds: Some(10),
                artifacts_dir: Some("out".to_string()),
            },
            &tmp.path().to_string_lossy(),
            &JobRuntimeSettings::default(),
        )
        .await
        .expect("start job");
    let job_id = created
        .pointer("/job/id")
        .and_then(Value::as_str)
        .expect("job id")
        .to_string();

    tokio::time::sleep(Duration::from_millis(800)).await;
    let fetched = call_ok(
        &core,
        "jobs.get",
        json!({ "projectId": project_id, "jobId": job_id }),
    );
    assert_eq!(
        fetched.pointer("/job/status").and_then(Value::as_str),
        Some("succeeded")
    );
    assert_eq!(
        fetched.pointer("/job/exitCode").and_then(Value::as_i64),
        Some(0)
    );
    assert!(fetched
        .pointer("/job/logTail")
        .and_then(Value::as_str)
        .is_some_and(|s| s.contains("real-core-job")));
    let artifacts = fetched
        .pointer("/job/artifacts")
        .and_then(Value::as_array)
        .expect("artifacts array");
    assert!(artifacts
        .iter()
        .any(|a| a.get("name").and_then(Value::as_str) == Some("result.csv")));
    assert!(!artifacts
        .iter()
        .any(|a| a.get("name").and_then(Value::as_str) == Some("job.log")));

    // Reconcile interrupted job
    let running_job = call_ok(
        &core,
        "jobs.create",
        json!({
            "projectId": project_id,
            "job": {
                "kind": "shell",
                "title": "Interrupted Job",
                "scriptPath": "probe.sh",
                "timeoutSeconds": 60,
            }
        }),
    );
    let run_id = running_job
        .pointer("/job/id")
        .and_then(Value::as_str)
        .expect("run id");
    call_ok(
        &core,
        "jobs.update",
        json!({
            "projectId": project_id,
            "jobId": run_id,
            "patch": { "status": "running" }
        }),
    );
    call_ok(
        &core,
        "jobs.reconcileInterrupted",
        json!({ "projectId": project_id }),
    );
    let reconciled = call_ok(
        &core,
        "jobs.get",
        json!({ "projectId": project_id, "jobId": run_id }),
    );
    assert_eq!(
        reconciled.pointer("/job/status").and_then(Value::as_str),
        Some("interrupted")
    );
}

struct RealCoreLanBackend {
    core: Arc<Core>,
    board: Arc<LanInviteBoard>,
    secrets_dir: PathBuf,
    project_id: String,
}

impl LanHostBackend for RealCoreLanBackend {
    fn handle_pair(&self, req: LanPairRequest) -> Result<LanPairResponse, LanHostError> {
        let entry = self
            .board
            .resolve(&req.code, Utc::now().timestamp())
            .map_err(|e| match e {
                LanInviteResolveError::Expired => LanHostError::new(400, "invite code expired"),
                LanInviteResolveError::NotFound => {
                    LanHostError::new(400, "invite code does not match")
                }
            })?;
        let redeemed = call_ok(
            &self.core,
            "lan.redeemInvite",
            json!({
                "inviteId": entry.invite_id,
                "code": req.code,
                "peer": {
                    "deviceId": req.device.device_id,
                    "name": req.device.name,
                }
            }),
        );
        let grant_id = redeemed
            .pointer("/grant/grantId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let secret = create_secret().map_err(|e| LanHostError::new(500, e))?;
        LanSecretStore::new(vec![self.secrets_dir.clone()], suite_cipher())
            .save_secret(&grant_id, &secret)
            .map_err(|e| LanHostError::new(500, e))?;
        self.board.forget(&entry.invite_id);
        let id_val = call_ok(&self.core, "lan.identity", json!({}));
        Ok(LanPairResponse {
            grant_id,
            project_id: redeemed
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            project_title: redeemed
                .get("projectTitle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            role: redeemed
                .pointer("/grant/role")
                .and_then(Value::as_str)
                .unwrap_or("participant")
                .to_string(),
            host_device: LanPairHostDevice {
                device_id: id_val
                    .pointer("/device/deviceId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                name: id_val
                    .pointer("/device/name")
                    .and_then(Value::as_str)
                    .unwrap_or("SciArk")
                    .to_string(),
            },
            secret,
        })
    }

    fn secret_lookup(&self, grant_id: &str) -> Option<String> {
        if !is_valid_grant_id(grant_id) {
            return None;
        }
        LanSecretStore::new(vec![self.secrets_dir.clone()], suite_cipher())
            .load_secret(grant_id)
            .ok()
            .flatten()
    }

    fn grant_project_lookup(&self, grant_id: &str) -> Option<String> {
        let res = call_ok(&self.core, "lan.grants", json!({}));
        res.get("grants")
            .and_then(Value::as_array)?
            .iter()
            .find(|g| g.get("grantId").and_then(Value::as_str) == Some(grant_id))
            .and_then(|g| g.get("projectId").and_then(Value::as_str))
            .map(ToString::to_string)
    }

    fn is_grant_revoked(&self, grant_id: &str) -> bool {
        let res = call_ok(&self.core, "lan.grants", json!({}));
        res.get("grants")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter()
                    .find(|g| g.get("grantId").and_then(Value::as_str) == Some(grant_id))
            })
            .and_then(|g| g.get("revokedAt").and_then(Value::as_str))
            .is_some_and(|s| !s.is_empty())
    }

    fn build_summary(&self, project_id: &str) -> Option<LanSummaryResponse> {
        if project_id != self.project_id {
            return None;
        }
        let papers = call_ok(
            &self.core,
            "papers.list",
            json!({ "projectId": project_id, "limit": 50, "offset": 0 }),
        );
        let paper_list = papers
            .get("papers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut annotations = 0usize;
        for p in &paper_list {
            if let Some(pid) = p.get("id").and_then(Value::as_str) {
                let a = call_ok(
                    &self.core,
                    "papers.annotations",
                    json!({ "projectId": project_id, "paperId": pid }),
                );
                annotations += a
                    .get("annotations")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
            }
        }
        let drafts = call_ok(
            &self.core,
            "drafts.list",
            json!({ "projectId": project_id }),
        );
        let draft_list = drafts
            .get("drafts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Some(LanSummaryResponse {
            project: LanSummaryProject {
                id: project_id.to_string(),
                title: "LAN E2E".to_string(),
                updated_at: Utc::now().to_rfc3339(),
            },
            counts: LanSummaryCounts {
                papers: paper_list.len(),
                drafts: draft_list.len(),
                annotations,
                jobs: 0,
            },
            recent_drafts: draft_list
                .iter()
                .take(3)
                .map(|d| LanSummaryDraft {
                    title: d
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    updated_at: d
                        .get("updatedAt")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                })
                .collect(),
        })
    }
}

#[tokio::test]
async fn lan_host_guest_real_core_pair_summary_revoke_and_audit_e2e() {
    let tmp = TempDir::new("lan-e2e");
    let core = new_core(tmp.path());
    let seeded = call_ok(&core, "sandbox.seedDemo", json!({}));
    let project_id = seeded
        .get("projectId")
        .and_then(Value::as_str)
        .expect("projectId")
        .to_string();

    let papers = call_ok(
        &core,
        "papers.list",
        json!({ "projectId": project_id, "limit": 10, "offset": 0 }),
    );
    let paper_id = papers
        .pointer("/papers/0/id")
        .and_then(Value::as_str)
        .expect("paper id")
        .to_string();
    call_ok(
        &core,
        "papers.saveAnnotation",
        json!({
            "projectId": project_id,
            "paperId": paper_id,
            "annotation": {
                "page": 1,
                "kind": "note",
                "color": "#c8a24a",
                "opacity": 0.9,
                "rect": { "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.05 },
                "note": "LAN E2E annotation",
            }
        }),
    );

    call_ok(&core, "lan.saveIdentity", json!({ "name": "Host-E2E" }));
    call_ok(
        &core,
        "lan.saveAccount",
        json!({ "email": "host@sciark.edu", "displayName": "Host" }),
    );
    let invite = call_ok(
        &core,
        "lan.createInvite",
        json!({ "projectId": project_id, "role": "participant", "ttlMinutes": 10 }),
    );
    let invite_id = invite
        .pointer("/invite/inviteId")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let code = invite
        .pointer("/invite/code")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let exp_unix = invite
        .pointer("/invite/expiresAt")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp())
        .unwrap_or_else(|| Utc::now().timestamp() + 600);

    let board = Arc::new(LanInviteBoard::new());
    board.record(invite_id, project_id.clone(), &code, exp_unix);

    let host_backend = Arc::new(RealCoreLanBackend {
        core: Arc::clone(&core),
        board,
        secrets_dir: tmp.path().join("lan-secrets-host"),
        project_id: project_id.clone(),
    });
    let host = LanHostService::start(host_backend, IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
        .await
        .expect("start host");
    let guest = LanGuestClient::new();

    let paired = guest
        .pair(
            "127.0.0.1",
            host.port(),
            &code,
            LanPairDevice {
                device_id: "guest-device-e2e".to_string(),
                name: "Guest-E2E".to_string(),
            },
            None,
        )
        .await
        .expect("pair");

    let summary = guest
        .fetch_summary(
            "127.0.0.1",
            host.port(),
            &paired.grant_id,
            &paired.secret,
            &project_id,
        )
        .await
        .expect("summary");
    assert!(summary.counts.papers >= 1);
    assert!(summary.counts.annotations >= 1);

    // Cross-project -> 403
    let cross = guest
        .fetch_summary(
            "127.0.0.1",
            host.port(),
            &paired.grant_id,
            &paired.secret,
            "other-project",
        )
        .await
        .unwrap_err();
    assert!(cross.contains("403"), "expected 403, got {cross}");

    // Revoke -> 401
    call_ok(
        &core,
        "lan.revokeGrant",
        json!({ "projectId": project_id, "grantId": paired.grant_id }),
    );
    let revoked_err = guest
        .fetch_summary(
            "127.0.0.1",
            host.port(),
            &paired.grant_id,
            &paired.secret,
            &project_id,
        )
        .await
        .unwrap_err();
    assert!(
        revoked_err.contains("401"),
        "expected 401, got {revoked_err}"
    );

    let audit = call_ok(&core, "lan.audit", json!({ "limit": 20 }));
    let events: Vec<&str> = audit
        .get("events")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(|e| e.get("event").and_then(Value::as_str))
        .collect();
    assert!(events.contains(&"invite.created"));
    assert!(events.contains(&"invite.redeemed"));
    assert!(events.contains(&"grant.revoked"));

    host.stop();
}

#[test]
fn campus_catalog_and_fail_closed_allowlist_e2e() {
    let tmp = TempDir::new("campus");
    let core = new_core(tmp.path());

    let sources_val = call_ok(&core, "literature.campusSources", json!({}));
    let source_urls: Vec<String> = sources_val
        .get("sources")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(|s| {
            s.get("searchUrl")
                .or_else(|| s.get("url"))
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .collect();
    assert!(!source_urls.is_empty());

    let schools = call_ok(
        &core,
        "campus.searchSchools",
        json!({ "query": "", "limit": 5 }),
    );
    let school_name = schools
        .pointer("/schools/0/name")
        .and_then(Value::as_str)
        .expect("at least one school")
        .to_string();
    call_ok(&core, "campus.applySchool", json!({ "name": school_name }));
    let selected = call_ok(&core, "campus.selectedSchool", json!({}));
    let school_root = selected
        .pointer("/school/rootDomain")
        .or_else(|| selected.pointer("/school/domain"))
        .and_then(Value::as_str)
        .unwrap_or("example.edu.cn")
        .to_string();

    let allowlist = CampusOriginAllowlist::build(
        &source_urls,
        Some(&SchoolAllowlistInput {
            roots: vec![school_root.clone()],
            vpn_host: selected
                .pointer("/school/webvpnHost")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            ..Default::default()
        }),
    );

    assert!(allowlist
        .allows(&format!("https://evil-{school_root}/login"))
        .is_err());
    assert!(allowlist.allows("file:///etc/passwd").is_err());
    assert!(allowlist.allows("javascript:alert(1)").is_err());
    assert!(allowlist.allows("tauri://localhost").is_err());
}

#[test]
fn annotations_cas_draft_review_compliance_and_update_rules_e2e() {
    let tmp = TempDir::new("workflow");
    let core = new_core(tmp.path());
    let seeded = call_ok(&core, "sandbox.seedDemo", json!({}));
    let project_id = seeded
        .get("projectId")
        .and_then(Value::as_str)
        .expect("projectId")
        .to_string();

    // CAS document patch + stale revision rejection
    let drafts = call_ok(&core, "drafts.list", json!({ "projectId": project_id }));
    if let Some(draft_id) = drafts.pointer("/drafts/0/id").and_then(Value::as_str) {
        let doc = call_ok(
            &core,
            "document.get",
            json!({ "projectId": project_id, "draftId": draft_id }),
        );
        let rev = doc
            .pointer("/document/revision")
            .or_else(|| doc.get("revision"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let section_key = doc
            .pointer("/document/sections/0/sectionKey")
            .or_else(|| doc.pointer("/document/sections/0/key"))
            .and_then(Value::as_str)
            .unwrap_or("intro")
            .to_string();

        let patched = call_ok(
            &core,
            "document.patchSection",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "sectionKey": section_key,
                "content": "Updated via Rust E2E probe.",
                "baseRevision": rev,
            }),
        );
        let next_rev = patched
            .pointer("/revision")
            .or_else(|| patched.pointer("/document/revision"))
            .and_then(Value::as_i64)
            .unwrap_or(rev + 1);
        assert!(next_rev > rev);

        let stale = call_raw(
            &core,
            "document.patchSection",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "sectionKey": section_key,
                "content": "Should fail due to stale revision.",
                "baseRevision": rev,
            }),
        );
        assert_eq!(stale.get("ok").and_then(Value::as_bool), Some(false));
    }

    let review = call_ok(&core, "review.run", json!({ "projectId": project_id }));
    assert!(review.get("findings").and_then(Value::as_array).is_some());

    let passport = call_ok(
        &core,
        "compliance.passport",
        json!({ "projectId": project_id, "templateId": "nature" }),
    );
    assert!(passport.is_object());

    let upd = call_ok(&core, "app.updateSettings", json!({}));
    assert!(upd.get("settings").is_some());

    assert!(validate_github_repo("CalciumSparks/SciArk").is_ok());
    assert!(is_allowed_download_url(
        "https://github.com/CalciumSparks/SciArk/releases/download/v1.0.0/SciArk-1.0.0-win-x64.zip"
    ));
    assert!(validate_asset_file_name("SciArk-1.0.0-win-x64.zip", "windows").is_ok());
    assert!(normalize_sha256(&"a".repeat(64)).is_some());
    assert_eq!(safe_version_directory("1.0.0"), "1.0.0");
}

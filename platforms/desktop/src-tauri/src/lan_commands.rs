//! Tauri commands for M4.3 LAN collaboration (`sciark-desktop-runtime::lan`).
//!
//! Secrets are DPAPI-protected inside Rust (`LanSecretStore`) and never cross into the webview.
//! All commands remain restricted to the trusted `main` window (`campus-browser` has zero IPC).

use crate::core_bridge::{call_core_sync, CoreState};
use chrono::{DateTime, Utc};
use sciark_core::Core;
use sciark_desktop_runtime::lan::{
    create_secret, format_code, is_valid_grant_id, LanDiscoveryService, LanGuestClient,
    LanHostBackend, LanHostError, LanHostService, LanInviteBoard, LanInviteResolveError,
    LanPairDevice, LanPairHostDevice, LanPairRequest, LanPairResponse, LanPeerAccount,
    LanPeerSnapshot, LanSecretStore, LanSummaryCounts, LanSummaryDraft, LanSummaryProject,
    LanSummaryResponse, DEFAULT_HOST_PORT, DISCOVERY_PORT,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, RwLock};
use tauri::State;

#[derive(Clone)]
pub struct LanState {
    board: Arc<LanInviteBoard>,
    guest: Arc<LanGuestClient>,
    active_project_id: Arc<RwLock<Option<String>>>,
    host: Arc<RwLock<Option<LanHostService>>>,
    discovery: Arc<RwLock<Option<LanDiscoveryService>>>,
    last_error: Arc<RwLock<Option<String>>>,
}

impl LanState {
    pub fn new() -> Self {
        Self {
            board: Arc::new(LanInviteBoard::new()),
            guest: Arc::new(LanGuestClient::new()),
            active_project_id: Arc::new(RwLock::new(None)),
            host: Arc::new(RwLock::new(None)),
            discovery: Arc::new(RwLock::new(None)),
            last_error: Arc::new(RwLock::new(None)),
        }
    }

    fn status_snapshot(&self) -> LanHostStatus {
        let host_guard = self.host.read().ok();
        let port = host_guard
            .as_ref()
            .and_then(|g| g.as_ref())
            .map(LanHostService::port);
        let running = port.is_some();

        let disc_guard = self.discovery.read().ok();
        let discovery_running = disc_guard.as_ref().and_then(|g| g.as_ref()).is_some();
        let peers = disc_guard
            .as_ref()
            .and_then(|g| g.as_ref())
            .map(LanDiscoveryService::peers)
            .unwrap_or_default();
        let last_error = self.last_error.read().ok().and_then(|g| g.clone());

        LanHostStatus {
            running,
            port,
            discovery_running,
            peers,
            last_error,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanHostStatus {
    pub running: bool,
    pub port: Option<u16>,
    pub discovery_running: bool,
    pub peers: Vec<LanPeerSnapshot>,
    pub last_error: Option<String>,
}

struct CoreLanBackend {
    core: Arc<Core>,
    board: Arc<LanInviteBoard>,
    active_project_id: Arc<RwLock<Option<String>>>,
}

impl LanHostBackend for CoreLanBackend {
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

        let mut peer = json!({
            "deviceId": req.device.device_id,
            "name": req.device.name,
        });
        if let Some(acc) = req.account {
            peer["account"] = json!({
                "email": acc.email,
                "displayName": acc.display_name,
            });
        }

        let redeemed = call_core_sync(
            &self.core,
            "lan.redeemInvite",
            json!({
                "inviteId": entry.invite_id,
                "code": req.code,
                "peer": peer,
            }),
        )
        .map_err(|e| LanHostError::new(400, e))?;

        let grant_id = redeemed
            .pointer("/grant/grantId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let project_id = redeemed
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or(&entry.project_id)
            .to_string();
        let project_title = redeemed
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let role = redeemed
            .pointer("/grant/role")
            .and_then(Value::as_str)
            .unwrap_or("participant")
            .to_string();

        if grant_id.is_empty() {
            return Err(LanHostError::new(500, "pairing failed"));
        }

        let secret = create_secret().map_err(|e| LanHostError::new(500, e))?;
        let store = LanSecretStore::default_store();
        if let Err(err) = store.save_secret(&grant_id, &secret) {
            let _ = call_core_sync(
                &self.core,
                "lan.revokeGrant",
                json!({ "projectId": project_id, "grantId": grant_id }),
            );
            return Err(LanHostError::new(500, err));
        }

        self.board.forget(&entry.invite_id);

        let identity = call_core_sync(&self.core, "lan.identity", json!({}))
            .map_err(|_| LanHostError::new(500, "pairing failed"))?;
        let host_id = identity
            .pointer("/device/deviceId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let host_name = identity
            .pointer("/device/name")
            .and_then(Value::as_str)
            .unwrap_or("SciArk")
            .to_string();

        Ok(LanPairResponse {
            grant_id,
            project_id,
            project_title,
            role,
            host_device: LanPairHostDevice {
                device_id: host_id,
                name: host_name,
            },
            secret,
        })
    }

    fn secret_lookup(&self, grant_id: &str) -> Option<String> {
        if !is_valid_grant_id(grant_id) {
            return None;
        }
        LanSecretStore::default_store()
            .load_secret(grant_id)
            .ok()
            .flatten()
    }

    fn grant_project_lookup(&self, grant_id: &str) -> Option<String> {
        let res = call_core_sync(&self.core, "lan.grants", json!({})).ok()?;
        res.get("grants")
            .and_then(Value::as_array)?
            .iter()
            .find(|g| g.get("grantId").and_then(Value::as_str) == Some(grant_id))
            .and_then(|g| g.get("projectId").and_then(Value::as_str))
            .map(ToString::to_string)
    }

    fn is_grant_revoked(&self, grant_id: &str) -> bool {
        let Ok(res) = call_core_sync(&self.core, "lan.grants", json!({})) else {
            return false;
        };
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
        let active = self.active_project_id.read().ok().and_then(|g| g.clone());
        if active.as_deref() != Some(project_id) {
            return None;
        }
        let boot = call_core_sync(&self.core, "app.bootstrap", json!({})).ok()?;
        let project = boot
            .get("projects")
            .and_then(Value::as_array)?
            .iter()
            .find(|p| p.get("id").and_then(Value::as_str) == Some(project_id))?;

        let papers_val = call_core_sync(
            &self.core,
            "papers.list",
            json!({ "projectId": project_id, "limit": 200, "offset": 0 }),
        )
        .ok()?;
        let papers = papers_val
            .get("papers")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut ann_count = 0usize;
        for paper in papers.iter().take(100) {
            if let Some(pid) = paper.get("id").and_then(Value::as_str) {
                if let Ok(a_val) = call_core_sync(
                    &self.core,
                    "papers.annotations",
                    json!({ "projectId": project_id, "paperId": pid }),
                ) {
                    ann_count += a_val
                        .get("annotations")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                }
            }
        }

        let drafts_val = call_core_sync(
            &self.core,
            "drafts.list",
            json!({ "projectId": project_id }),
        )
        .ok()?;
        let drafts = drafts_val
            .get("drafts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let jobs_val = call_core_sync(
            &self.core,
            "jobs.list",
            json!({ "projectId": project_id, "limit": 200 }),
        )
        .ok()?;
        let jobs_count = jobs_val
            .get("jobs")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);

        let mut recent_drafts: Vec<LanSummaryDraft> = drafts
            .iter()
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
            .collect();
        recent_drafts.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        recent_drafts.truncate(3);

        Some(LanSummaryResponse {
            project: LanSummaryProject {
                id: project_id.to_string(),
                title: project
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                updated_at: project
                    .get("updatedAt")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            },
            counts: LanSummaryCounts {
                papers: papers.len(),
                drafts: drafts.len(),
                annotations: ann_count,
                jobs: jobs_count,
            },
            recent_drafts,
        })
    }
}

#[tauri::command]
pub fn lan_set_active_project(
    state: State<'_, LanState>,
    project_id: Option<String>,
) -> Result<(), String> {
    if let Ok(mut guard) = state.active_project_id.write() {
        *guard = project_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }
    Ok(())
}

#[tauri::command]
pub async fn lan_host_start(
    core_state: State<'_, CoreState>,
    lan_state: State<'_, LanState>,
    port: Option<u16>,
) -> Result<LanHostStatus, String> {
    let preferred_port = port.unwrap_or(DEFAULT_HOST_PORT);
    let backend: Arc<dyn LanHostBackend> = Arc::new(CoreLanBackend {
        core: Arc::clone(&core_state.core),
        board: Arc::clone(&lan_state.board),
        active_project_id: Arc::clone(&lan_state.active_project_id),
    });

    if lan_state
        .host
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(LanHostService::port))
        .is_none()
    {
        let service =
            LanHostService::start(backend, IpAddr::V4(Ipv4Addr::UNSPECIFIED), preferred_port)
                .await?;
        let bound_port = service.port();
        if let Ok(mut g) = lan_state.host.write() {
            *g = Some(service);
        }

        // Best-effort UDP discovery beacon.
        let core = Arc::clone(&core_state.core);
        let (device_id, device_name, account_email, version, proj_count) =
            tokio::task::spawn_blocking(move || {
                let id_val = call_core_sync(&core, "lan.identity", json!({})).unwrap_or_default();
                let ver_val = call_core_sync(&core, "core.version", json!({})).unwrap_or_default();
                let boot = call_core_sync(&core, "app.bootstrap", json!({})).unwrap_or_default();
                (
                    id_val
                        .pointer("/device/deviceId")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    id_val
                        .pointer("/device/name")
                        .and_then(Value::as_str)
                        .unwrap_or("SciArk")
                        .to_string(),
                    id_val
                        .pointer("/account/email")
                        .and_then(Value::as_str)
                        .map(ToString::to_string),
                    ver_val
                        .get("version")
                        .and_then(Value::as_str)
                        .unwrap_or(env!("CARGO_PKG_VERSION"))
                        .to_string(),
                    boot.get("projects")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len),
                )
            })
            .await
            .unwrap_or_default();

        if !device_id.is_empty() {
            match LanDiscoveryService::start(
                device_id,
                device_name,
                account_email,
                version,
                bound_port,
                proj_count,
                DISCOVERY_PORT,
            )
            .await
            {
                Ok(disc) => {
                    if let Ok(mut g) = lan_state.discovery.write() {
                        *g = Some(disc);
                    }
                    if let Ok(mut e) = lan_state.last_error.write() {
                        *e = None;
                    }
                }
                Err(err) => {
                    if let Ok(mut e) = lan_state.last_error.write() {
                        *e = Some(err);
                    }
                }
            }
        }
    }

    Ok(lan_state.status_snapshot())
}

#[tauri::command]
pub fn lan_host_stop(lan_state: State<'_, LanState>) -> Result<LanHostStatus, String> {
    if let Ok(mut g) = lan_state.discovery.write() {
        if let Some(d) = g.take() {
            d.stop();
        }
    }
    if let Ok(mut g) = lan_state.host.write() {
        if let Some(h) = g.take() {
            h.stop();
        }
    }
    Ok(lan_state.status_snapshot())
}

#[tauri::command]
pub fn lan_host_status(lan_state: State<'_, LanState>) -> Result<LanHostStatus, String> {
    Ok(lan_state.status_snapshot())
}

#[tauri::command]
pub async fn lan_create_invite(
    core_state: State<'_, CoreState>,
    lan_state: State<'_, LanState>,
    project_id: String,
    role: Option<String>,
    ttl_minutes: Option<i64>,
) -> Result<Value, String> {
    let core = Arc::clone(&core_state.core);
    let pid = project_id.clone();
    let r = role.unwrap_or_else(|| "participant".to_string());
    let ttl = ttl_minutes.unwrap_or(10);

    let res = tokio::task::spawn_blocking(move || {
        call_core_sync(
            &core,
            "lan.createInvite",
            json!({
                "projectId": pid,
                "role": r,
                "ttlMinutes": ttl,
            }),
        )
    })
    .await
    .map_err(|e| format!("创建配对码失败：{e}"))??;

    if let (Some(invite_id), Some(code)) = (
        res.pointer("/invite/inviteId").and_then(Value::as_str),
        res.pointer("/invite/code").and_then(Value::as_str),
    ) {
        let expires_unix = res
            .pointer("/invite/expiresAt")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.timestamp())
            .unwrap_or_else(|| Utc::now().timestamp() + ttl * 60);
        lan_state
            .board
            .record(invite_id.to_string(), project_id, code, expires_unix);
    }

    let formatted = res
        .pointer("/invite/code")
        .and_then(Value::as_str)
        .map(format_code);
    let mut out = res;
    if let (Some(obj), Some(fc)) = (out.as_object_mut(), formatted) {
        obj.insert("formattedCode".to_string(), Value::String(fc));
    }
    Ok(out)
}

#[tauri::command]
pub async fn lan_guest_pair(
    core_state: State<'_, CoreState>,
    lan_state: State<'_, LanState>,
    host: String,
    port: u16,
    code: String,
) -> Result<Value, String> {
    let core = Arc::clone(&core_state.core);
    let (device, account) = tokio::task::spawn_blocking(move || {
        let id_val = call_core_sync(&core, "lan.identity", json!({}))?;
        let dev = LanPairDevice {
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
        };
        let acc = id_val.get("account").and_then(|a| {
            if a.is_null() {
                None
            } else {
                Some(LanPeerAccount {
                    email: a
                        .get("email")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    display_name: a
                        .get("displayName")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                })
            }
        });
        Ok::<_, String>((dev, acc))
    })
    .await
    .map_err(|e| format!("读取本机设备身份失败：{e}"))??;

    let peer_email = account.as_ref().map(|a| a.email.clone());
    let paired = lan_state
        .guest
        .pair(&host, port, &code, device, account)
        .await?;

    LanSecretStore::default_store().save_secret(&paired.grant_id, &paired.secret)?;

    let core_import = Arc::clone(&core_state.core);
    let imported = tokio::task::spawn_blocking(move || {
        call_core_sync(
            &core_import,
            "lan.importGrant",
            json!({
                "projectId": paired.project_id,
                "projectTitle": paired.project_title,
                "grant": {
                    "grantId": paired.grant_id,
                    "projectId": paired.project_id,
                    "role": paired.role,
                    "hostDeviceId": paired.host_device.device_id,
                    "hostName": paired.host_device.name,
                    "peerEmail": peer_email,
                }
            }),
        )
    })
    .await
    .map_err(|e| format!("导入授权记录失败：{e}"))??;

    Ok(imported)
}

#[tauri::command]
pub async fn lan_guest_summary(
    lan_state: State<'_, LanState>,
    host: String,
    port: u16,
    grant_id: String,
    project_id: String,
) -> Result<LanSummaryResponse, String> {
    let secret = LanSecretStore::default_store()
        .load_secret(&grant_id)?
        .ok_or_else(|| "本机未保存该设备的配对密钥。".to_string())?;
    lan_state
        .guest
        .fetch_summary(&host, port, &grant_id, &secret, &project_id)
        .await
}

#[tauri::command]
pub async fn lan_revoke_grant(
    core_state: State<'_, CoreState>,
    project_id: String,
    grant_id: String,
) -> Result<Value, String> {
    let core = Arc::clone(&core_state.core);
    let gid = grant_id.clone();
    let res = tokio::task::spawn_blocking(move || {
        call_core_sync(
            &core,
            "lan.revokeGrant",
            json!({ "projectId": project_id, "grantId": gid }),
        )
    })
    .await
    .map_err(|e| format!("撤销授权失败：{e}"))??;
    let _ = LanSecretStore::default_store().clear_secret(&grant_id);
    Ok(res)
}

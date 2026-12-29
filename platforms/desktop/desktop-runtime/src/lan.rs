//! M4.3 LAN collaboration runtime ported from `LanContracts.cs`, `LanSecretStore.cs`,
//! `LanDiscovery.cs`, `LanInviteBoard.cs`, `LanHostService.cs`, and `LanGuestClient.cs`.
//!
//! Security boundaries:
//! - Secrets (32 random bytes, base64) are DPAPI-protected per grant (`lan-secret-<grantId>.bin`,
//!   entropy `SciArk.LAN.Secret.v1`) and never enter SQLite, logs, or frontend JS.
//! - Invite codes are stored only as SHA-256 hashes in `sciark-core`; `LanInviteBoard` keeps
//!   the short-lived plaintext code strictly in memory while the invite is open.
//! - The read-only summary endpoint enforces HMAC-SHA256 signatures, ±300s timestamp window,
//!   project binding (403 on cross-project), and revocation status (401 on revoked).

use crate::data_dir;
use crate::model_vault::{KeyCipher, PlatformKeyCipher};
use crate::{hex_lower, replace_file, zero_bytes};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{watch, Semaphore};
use uuid::Uuid;

pub const PROTOCOL: &str = "sciark-lan@1";
pub const APP_NAME: &str = "SciArk";
pub const BEACON_MAX_BYTES: usize = 1200;
pub const DISCOVERY_PORT: u16 = 47899;
pub const DEFAULT_HOST_PORT: u16 = 47900;
pub const CLOCK_SKEW_SECONDS: i64 = 300;
pub const LAN_SECRET_ENTROPY: &[u8] = b"SciArk.LAN.Secret.v1";
pub const CODE_LENGTH: usize = 8;
pub const CODE_ALPHABET: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub const FILE_PREFIX: &str = "lan-secret-";
pub const FILE_SUFFIX: &str = ".bin";
pub const MAX_HEADER_BYTES: usize = 8192;
pub const MAX_BODY_BYTES: usize = 4096;
pub const MAX_CONNECTIONS: usize = 16;
pub const REQUEST_TIMEOUT_SECS: u64 = 5;
pub const PEER_TTL_SECS: i64 = 15;
pub const BROADCAST_INTERVAL_SECS: u64 = 3;

// -----------------------------------------------------------------------------
// Wire DTOs
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPairDevice {
    pub device_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPeerAccount {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanPairRequest {
    pub code: String,
    pub device: LanPairDevice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<LanPeerAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPairHostDevice {
    pub device_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPairResponse {
    pub grant_id: String,
    pub project_id: String,
    pub project_title: String,
    pub role: String,
    pub host_device: LanPairHostDevice,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanSummaryProject {
    pub id: String,
    pub title: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanSummaryCounts {
    pub papers: usize,
    pub drafts: usize,
    pub annotations: usize,
    pub jobs: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanSummaryDraft {
    pub title: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanSummaryResponse {
    pub project: LanSummaryProject,
    pub counts: LanSummaryCounts,
    pub recent_drafts: Vec<LanSummaryDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanBeacon {
    pub proto: String,
    pub device_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    pub app: String,
    pub version: String,
    pub pair_port: u16,
    pub project_count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPeerSnapshot {
    pub device_id: String,
    pub name: String,
    pub account: Option<String>,
    pub address: String,
    pub host: String,
    pub pair_port: u16,
    pub project_count: usize,
    pub version: String,
    pub last_seen_unix: i64,
}

// -----------------------------------------------------------------------------
// Invite codes & random secrets
// -----------------------------------------------------------------------------

pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(|c| !matches!(c, ' ' | '-' | '\t'))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn is_well_formed_code(code: &str) -> bool {
    let norm = normalize_code(code);
    norm.len() == CODE_LENGTH && norm.chars().all(|c| CODE_ALPHABET.contains(c))
}

pub fn format_code(code: &str) -> String {
    let norm = normalize_code(code);
    if norm.len() == CODE_LENGTH {
        format!("{}-{}", &norm[..4], &norm[4..])
    } else {
        norm
    }
}

pub fn create_secret() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|e| format!("无法生成随机配对密钥：{e}"))?;
    let encoded = BASE64.encode(bytes);
    zero_bytes(&mut bytes);
    Ok(encoded)
}

pub fn is_well_formed_secret(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    match BASE64.decode(trimmed) {
        Ok(mut bytes) => {
            let ok = (16..=128).contains(&bytes.len());
            zero_bytes(&mut bytes);
            ok
        }
        Err(_) => false,
    }
}

// -----------------------------------------------------------------------------
// RFC 2104 HMAC-SHA256 signing & constant-time verification
// -----------------------------------------------------------------------------

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let digest = Sha256::digest(key);
        k_block[..32].copy_from_slice(&digest);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(message);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    let out_digest = outer.finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&out_digest);
    zero_bytes(&mut k_block);
    zero_bytes(&mut ipad);
    zero_bytes(&mut opad);
    out
}

pub fn build_sign_payload(grant_id: &str, timestamp: &str, method: &str, path: &str) -> String {
    format!(
        "{grant_id}\n{timestamp}\n{}\n{path}",
        method.to_ascii_uppercase()
    )
}

pub fn compute_signature_hex(
    secret_base64: &str,
    grant_id: &str,
    timestamp: &str,
    method: &str,
    path: &str,
) -> Result<String, String> {
    let mut key = BASE64
        .decode(secret_base64.trim())
        .map_err(|_| "配对密钥格式无效。".to_string())?;
    let payload = build_sign_payload(grant_id, timestamp, method, path);
    let mac = hmac_sha256(&key, payload.as_bytes());
    zero_bytes(&mut key);
    Ok(hex_lower(&mac))
}

pub fn verify_signature_hex(
    secret_base64: &str,
    grant_id: &str,
    timestamp: &str,
    method: &str,
    path: &str,
    supplied_hex: &str,
) -> bool {
    let trimmed = supplied_hex.trim();
    if trimmed.len() != 64 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    let Ok(expected) = compute_signature_hex(secret_base64, grant_id, timestamp, method, path)
    else {
        return false;
    };
    let a = expected.as_bytes();
    let b_lower = trimmed.to_ascii_lowercase();
    let b = b_lower.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn is_timestamp_fresh(ts_text: &str, now_unix: i64, skew_seconds: i64) -> bool {
    ts_text
        .trim()
        .parse::<i64>()
        .map(|ts| (now_unix - ts).abs() <= skew_seconds)
        .unwrap_or(false)
}

// -----------------------------------------------------------------------------
// Beacon codec & email validation
// -----------------------------------------------------------------------------

pub fn is_valid_account_email(address: &str) -> bool {
    if address.is_empty() || address.chars().count() > 200 {
        return false;
    }
    if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(at) = address.find('@') else {
        return false;
    };
    if at == 0 || address.rfind('@') != Some(at) || at + 1 == address.len() {
        return false;
    }
    let domain = &address[at + 1..];
    match domain.rfind('.') {
        Some(dot) => dot > 0 && dot + 1 < domain.len(),
        None => false,
    }
}

pub fn validate_beacon(beacon: &LanBeacon) -> Result<(), String> {
    if beacon.proto != PROTOCOL {
        return Err(format!("协议不匹配：{}", beacon.proto));
    }
    if beacon.app != APP_NAME {
        return Err(format!("应用标识不匹配：{}", beacon.app));
    }
    if beacon.device_id.trim().is_empty()
        || beacon.device_id.chars().count() > 64
        || beacon.device_id.chars().any(char::is_control)
    {
        return Err("deviceId 缺失或无效。".to_string());
    }
    let name = beacon.name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err("设备名称必须为 1..60 个可见字符。".to_string());
    }
    if let Some(acc) = beacon.account.as_deref() {
        if acc.chars().count() > 200 || acc.chars().any(char::is_control) || !acc.contains('@') {
            return Err("account 标签必须是长度不超过 200 的邮箱。".to_string());
        }
    }
    if beacon.pair_port == 0 {
        return Err("pairPort 必须为 1..65535。".to_string());
    }
    if beacon.version.trim().is_empty() || beacon.version.chars().count() > 32 {
        return Err("version 缺失或过长。".to_string());
    }
    Ok(())
}

pub fn serialize_beacon(beacon: &LanBeacon) -> Result<String, String> {
    validate_beacon(beacon)?;
    let text = serde_json::to_string(beacon).map_err(|e| format!("序列化信标失败：{e}"))?;
    if text.len() > BEACON_MAX_BYTES {
        return Err(format!("发现信标超过 {BEACON_MAX_BYTES} 字节上限。"));
    }
    Ok(text)
}

pub fn parse_beacon(raw: &str) -> Result<LanBeacon, String> {
    if raw.trim().is_empty() {
        return Err("信标为空。".to_string());
    }
    if raw.len() > BEACON_MAX_BYTES {
        return Err(format!("信标超过 {BEACON_MAX_BYTES} 字节上限。"));
    }
    let beacon: LanBeacon =
        serde_json::from_str(raw).map_err(|e| format!("信标 JSON 无效：{e}"))?;
    validate_beacon(&beacon)?;
    Ok(beacon)
}

// -----------------------------------------------------------------------------
// DPAPI secret store (compatible with WinUI 3 LanSecretStore)
// -----------------------------------------------------------------------------

pub fn is_valid_grant_id(grant_id: &str) -> bool {
    let trimmed = grant_id.trim();
    (8..=64).contains(&trimmed.len())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

pub fn lan_secret_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !dirs.iter().any(|d: &PathBuf| d == &p) {
            dirs.push(p);
        }
    };
    push_unique(data_dir::local_app_data_dir().join("SciArk").join("lan"));
    push_unique(PathBuf::from(data_dir::describe_current_target().data_dir).join("lan"));
    push_unique(std::env::temp_dir().join("SciArk").join("lan"));
    dirs
}

pub struct LanSecretStore<C: KeyCipher = PlatformKeyCipher> {
    dirs: Vec<PathBuf>,
    cipher: C,
}

impl LanSecretStore<PlatformKeyCipher> {
    pub fn default_store() -> Self {
        Self {
            dirs: lan_secret_candidate_dirs(),
            cipher: PlatformKeyCipher,
        }
    }
}

impl<C: KeyCipher> LanSecretStore<C> {
    pub fn new(dirs: Vec<PathBuf>, cipher: C) -> Self {
        Self { dirs, cipher }
    }

    fn file_name(grant_id: &str) -> String {
        format!("{FILE_PREFIX}{grant_id}{FILE_SUFFIX}")
    }

    fn find_existing(&self, grant_id: &str) -> Option<PathBuf> {
        if !is_valid_grant_id(grant_id) {
            return None;
        }
        let name = Self::file_name(grant_id.trim());
        self.dirs
            .iter()
            .map(|d| d.join(&name))
            .find(|p| p.is_file())
    }

    pub fn has_secret(&self, grant_id: &str) -> bool {
        self.find_existing(grant_id).is_some()
    }

    pub fn save_secret(&self, grant_id: &str, secret_base64: &str) -> Result<(), String> {
        let id = grant_id.trim();
        if !is_valid_grant_id(id) {
            return Err("授权编号无效。".to_string());
        }
        if !is_well_formed_secret(secret_base64) {
            return Err("配对密钥格式无效。".to_string());
        }
        let mut plaintext = secret_base64.trim().as_bytes().to_vec();
        let ciphertext = self.cipher.protect(&plaintext, LAN_SECRET_ENTROPY);
        zero_bytes(&mut plaintext);
        let mut ciphertext = ciphertext?;

        let name = Self::file_name(id);
        let mut saved_at = None;
        for dir in &self.dirs {
            if fs::create_dir_all(dir).is_err() {
                continue;
            }
            let dest = dir.join(&name);
            let tmp = dir.join(format!("{name}.{}.tmp", Uuid::new_v4().simple()));
            if fs::write(&tmp, &ciphertext).is_ok() && replace_file(&tmp, &dest).is_ok() {
                saved_at = Some(dest);
                break;
            }
            let _ = fs::remove_file(&tmp);
        }
        zero_bytes(&mut ciphertext);

        let Some(chosen) = saved_at else {
            return Err("保存配对密钥失败：无法写入任何候选目录。".to_string());
        };
        for dir in &self.dirs {
            let other = dir.join(&name);
            if other != chosen && other.exists() {
                let _ = fs::remove_file(other);
            }
        }
        Ok(())
    }

    pub fn load_secret(&self, grant_id: &str) -> Result<Option<String>, String> {
        let Some(path) = self.find_existing(grant_id) else {
            return Ok(None);
        };
        let mut ciphertext = fs::read(&path).map_err(|e| format!("读取本机配对密钥失败：{e}"))?;
        let decrypted = self.cipher.unprotect(&ciphertext, LAN_SECRET_ENTROPY);
        zero_bytes(&mut ciphertext);
        let mut plaintext = decrypted?;
        let parsed = std::str::from_utf8(&plaintext)
            .map(|s| s.trim().to_string())
            .map_err(|_| "本机配对密钥格式无效。".to_string());
        zero_bytes(&mut plaintext);
        let value = parsed?;
        if !is_well_formed_secret(&value) {
            return Err("本机配对密钥无效。".to_string());
        }
        Ok(Some(value))
    }

    pub fn clear_secret(&self, grant_id: &str) -> Result<(), String> {
        if !is_valid_grant_id(grant_id) {
            return Ok(());
        }
        let name = Self::file_name(grant_id.trim());
        for dir in &self.dirs {
            let path = dir.join(&name);
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// In-memory invite board (matches incoming 8-char code to inviteId)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LanInviteEntry {
    pub invite_id: String,
    pub project_id: String,
    pub code: String,
    pub expires_at_unix: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanInviteResolveError {
    NotFound,
    Expired,
}

#[derive(Default)]
pub struct LanInviteBoard {
    entries: StdMutex<HashMap<String, LanInviteEntry>>,
}

impl LanInviteBoard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, invite_id: String, project_id: String, code: &str, expires_at_unix: i64) {
        let entry = LanInviteEntry {
            invite_id: invite_id.clone(),
            project_id,
            code: normalize_code(code),
            expires_at_unix,
        };
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(invite_id, entry);
    }

    pub fn resolve(
        &self,
        code: &str,
        now_unix: i64,
    ) -> Result<LanInviteEntry, LanInviteResolveError> {
        let norm = normalize_code(code);
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let mut saw_expired = false;
        for entry in guard.values() {
            if constant_time_str_eq(&entry.code, &norm) {
                if entry.expires_at_unix < now_unix {
                    saw_expired = true;
                } else {
                    return Ok(entry.clone());
                }
            }
        }
        if saw_expired {
            Err(LanInviteResolveError::Expired)
        } else {
            Err(LanInviteResolveError::NotFound)
        }
    }

    pub fn forget(&self, invite_id: &str) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(invite_id);
    }
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..ab.len() {
        diff |= ab[i] ^ bb[i];
    }
    diff == 0
}

// -----------------------------------------------------------------------------
// UDP discovery tracker & service
// -----------------------------------------------------------------------------

#[derive(Default)]
pub struct LanPeerTracker {
    peers: StdMutex<HashMap<String, LanPeerSnapshot>>,
}

impl LanPeerTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(
        &self,
        beacon: &LanBeacon,
        addr: SocketAddr,
        now_unix: i64,
        own_device_id: &str,
    ) -> bool {
        if beacon.proto != PROTOCOL || beacon.app != APP_NAME {
            return false;
        }
        if beacon.device_id.eq_ignore_ascii_case(own_device_id) {
            return false;
        }
        let snapshot = LanPeerSnapshot {
            device_id: beacon.device_id.clone(),
            name: beacon.name.trim().to_string(),
            account: beacon
                .account
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            address: addr.to_string(),
            host: addr.ip().to_string(),
            pair_port: beacon.pair_port,
            project_count: beacon.project_count,
            version: beacon.version.clone(),
            last_seen_unix: now_unix,
        };
        self.peers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(beacon.device_id.clone(), snapshot);
        true
    }

    pub fn expire(&self, now_unix: i64, ttl_secs: i64) {
        self.peers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, p| now_unix - p.last_seen_unix <= ttl_secs);
    }

    pub fn snapshot(&self, now_unix: i64, ttl_secs: i64) -> Vec<LanPeerSnapshot> {
        let mut list: Vec<LanPeerSnapshot> = self
            .peers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|p| now_unix - p.last_seen_unix <= ttl_secs)
            .cloned()
            .collect();
        list.sort_by_key(|p| std::cmp::Reverse(p.last_seen_unix));
        list
    }
}

pub struct LanDiscoveryService {
    tracker: Arc<LanPeerTracker>,
    stop_tx: watch::Sender<bool>,
}

impl LanDiscoveryService {
    pub async fn start(
        own_device_id: String,
        device_name: String,
        account_email: Option<String>,
        version: String,
        pair_port: u16,
        project_count: usize,
        discovery_port: u16,
    ) -> Result<Self, String> {
        let socket = UdpSocket::bind(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            discovery_port,
        ))
        .await
        .map_err(|e| format!("无法监听 UDP {discovery_port}：{e}"))?;
        let _ = socket.set_broadcast(true);
        let socket = Arc::new(socket);
        let tracker = Arc::new(LanPeerTracker::new());
        let (stop_tx, mut stop_rx_recv) = watch::channel(false);
        let mut stop_rx_send = stop_tx.subscribe();

        let beacon = LanBeacon {
            proto: PROTOCOL.to_string(),
            device_id: own_device_id.clone(),
            name: device_name,
            account: account_email,
            app: APP_NAME.to_string(),
            version,
            pair_port,
            project_count,
        };
        let payload = serialize_beacon(&beacon)?;

        let recv_sock = Arc::clone(&socket);
        let recv_tracker = Arc::clone(&tracker);
        tokio::spawn(async move {
            let mut buf = [0u8; 2048];
            loop {
                tokio::select! {
                    _ = stop_rx_recv.changed() => break,
                    res = recv_sock.recv_from(&mut buf) => {
                        if let Ok((len, addr)) = res {
                            if let Ok(text) = std::str::from_utf8(&buf[..len]) {
                                if let Ok(parsed) = parse_beacon(text) {
                                    recv_tracker.observe(&parsed, addr, Utc::now().timestamp(), &own_device_id);
                                }
                            }
                        }
                    }
                }
            }
        });

        let send_sock = Arc::clone(&socket);
        let send_tracker = Arc::clone(&tracker);
        let bcast_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), discovery_port);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(BROADCAST_INTERVAL_SECS));
            loop {
                tokio::select! {
                    _ = stop_rx_send.changed() => break,
                    _ = tick.tick() => {
                        let _ = send_sock.send_to(payload.as_bytes(), bcast_addr).await;
                        send_tracker.expire(Utc::now().timestamp(), PEER_TTL_SECS);
                    }
                }
            }
        });

        Ok(Self { tracker, stop_tx })
    }

    pub fn peers(&self) -> Vec<LanPeerSnapshot> {
        self.tracker.snapshot(Utc::now().timestamp(), PEER_TTL_SECS)
    }

    pub fn stop(&self) {
        let _ = self.stop_tx.send(true);
    }
}

// -----------------------------------------------------------------------------
// HTTP/1.1 LAN Host Service (pair + HMAC-signed read-only summary)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LanHostError {
    pub status: u16,
    pub message: String,
}

impl LanHostError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

pub trait LanHostBackend: Send + Sync {
    fn handle_pair(&self, request: LanPairRequest) -> Result<LanPairResponse, LanHostError>;
    fn secret_lookup(&self, grant_id: &str) -> Option<String>;
    fn grant_project_lookup(&self, grant_id: &str) -> Option<String>;
    fn is_grant_revoked(&self, grant_id: &str) -> bool;
    fn build_summary(&self, project_id: &str) -> Option<LanSummaryResponse>;
}

pub struct LanHostService {
    port: u16,
    stop_tx: watch::Sender<bool>,
}

impl LanHostService {
    /// Start listening on `preferred_port..=preferred_port+10` (or ephemeral when `0`).
    pub async fn start(
        backend: Arc<dyn LanHostBackend>,
        bind_ip: IpAddr,
        preferred_port: u16,
    ) -> Result<Self, String> {
        let attempts = if preferred_port == 0 {
            vec![0u16]
        } else {
            (0..=10u16)
                .filter_map(|offset| preferred_port.checked_add(offset))
                .collect()
        };

        let mut bound_listener = None;
        let mut last_err = String::new();
        for p in attempts {
            match TcpListener::bind(SocketAddr::new(bind_ip, p)).await {
                Ok(listener) => {
                    bound_listener = Some(listener);
                    break;
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        let Some(listener) = bound_listener else {
            return Err(format!("无法监听配对端口 {preferred_port}：{last_err}"));
        };
        let port = listener
            .local_addr()
            .map_err(|e| format!("无法获取监听端口：{e}"))?
            .port();

        let (stop_tx, mut stop_rx) = watch::channel(false);
        let sem = Arc::new(Semaphore::new(MAX_CONNECTIONS));

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stop_rx.changed() => break,
                    accepted = listener.accept() => {
                        let Ok((stream, _)) = accepted else {
                            continue;
                        };
                        let Ok(permit) = Arc::clone(&sem).try_acquire_owned() else {
                            continue;
                        };
                        let be = Arc::clone(&backend);
                        tokio::spawn(async move {
                            let _p = permit;
                            let _ = tokio::time::timeout(
                                Duration::from_secs(REQUEST_TIMEOUT_SECS),
                                handle_http_connection(stream, be),
                            )
                            .await;
                        });
                    }
                }
            }
        });

        Ok(Self { port, stop_tx })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stop(&self) {
        let _ = self.stop_tx.send(true);
    }
}

async fn handle_http_connection(mut stream: TcpStream, backend: Arc<dyn LanHostBackend>) {
    let Ok((method, target, headers, body)) = read_http_request(&mut stream).await else {
        let _ = write_json_response(&mut stream, 400, r#"{"error":"invalid request"}"#).await;
        return;
    };

    if method == "POST" && target == "/sciark-lan/v1/pair" {
        let Ok(req) = serde_json::from_slice::<LanPairRequest>(&body) else {
            let _ = write_json_response(&mut stream, 400, r#"{"error":"invalid pairing request"}"#)
                .await;
            return;
        };
        match backend.handle_pair(req) {
            Ok(resp) => {
                if let Ok(json) = serde_json::to_string(&resp) {
                    let _ = write_json_response(&mut stream, 200, &json).await;
                } else {
                    let _ = write_json_response(&mut stream, 500, r#"{"error":"pairing failed"}"#)
                        .await;
                }
            }
            Err(err) => {
                let json = serde_json::json!({ "error": err.message }).to_string();
                let _ = write_json_response(&mut stream, err.status, &json).await;
            }
        }
        return;
    }

    if method == "GET" && target.starts_with("/sciark-lan/v1/summary") {
        let project_id = extract_query_param(&target, "projectId").unwrap_or_default();
        if project_id.trim().is_empty() {
            let _ = write_json_response(&mut stream, 400, r#"{"error":"missing projectId"}"#).await;
            return;
        }
        let grant_id = headers.get("x-sciark-grant").cloned().unwrap_or_default();
        let timestamp = headers
            .get("x-sciark-timestamp")
            .cloned()
            .unwrap_or_default();
        let signature = headers
            .get("x-sciark-signature")
            .cloned()
            .unwrap_or_default();

        if grant_id.is_empty() || timestamp.is_empty() || signature.is_empty() {
            let _ =
                write_json_response(&mut stream, 401, r#"{"error":"missing signature headers"}"#)
                    .await;
            return;
        }
        if !is_timestamp_fresh(&timestamp, Utc::now().timestamp(), CLOCK_SKEW_SECONDS) {
            let _ = write_json_response(&mut stream, 401, r#"{"error":"timestamp expired"}"#).await;
            return;
        }
        let Some(secret) = backend.secret_lookup(&grant_id) else {
            let _ = write_json_response(&mut stream, 401, r#"{"error":"unknown grant"}"#).await;
            return;
        };
        if !verify_signature_hex(&secret, &grant_id, &timestamp, "GET", &target, &signature) {
            let _ = write_json_response(&mut stream, 401, r#"{"error":"invalid signature"}"#).await;
            return;
        }
        if backend.is_grant_revoked(&grant_id) {
            let _ = write_json_response(&mut stream, 401, r#"{"error":"grant revoked"}"#).await;
            return;
        }
        match backend.grant_project_lookup(&grant_id) {
            Some(bound) if bound == project_id => {}
            _ => {
                let _ =
                    write_json_response(&mut stream, 403, r#"{"error":"project mismatch"}"#).await;
                return;
            }
        }
        match backend.build_summary(&project_id) {
            Some(summary) => {
                if let Ok(json) = serde_json::to_string(&summary) {
                    let _ = write_json_response(&mut stream, 200, &json).await;
                } else {
                    let _ = write_json_response(&mut stream, 500, r#"{"error":"internal error"}"#)
                        .await;
                }
            }
            None => {
                let _ =
                    write_json_response(&mut stream, 404, r#"{"error":"project not found"}"#).await;
            }
        }
        return;
    }

    let _ = write_json_response(&mut stream, 404, r#"{"error":"not found"}"#).await;
}

async fn read_http_request(
    stream: &mut TcpStream,
) -> Result<(String, String, HashMap<String, String>, Vec<u8>), ()> {
    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    let header_end = loop {
        let n = stream.read(&mut tmp).await.map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > MAX_HEADER_BYTES {
            return Err(());
        }
    };

    let head_str = std::str::from_utf8(&buf[..header_end]).map_err(|_| ())?;
    let mut lines = head_str.split("\r\n");
    let req_line = lines.next().ok_or(())?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next().ok_or(())?.to_ascii_uppercase();
    let target = parts.next().ok_or(())?.to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let content_len = headers
        .get("content-length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY_BYTES {
        return Err(());
    }

    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut tmp).await.map_err(|_| ())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
        if body.len() > MAX_BODY_BYTES {
            return Err(());
        }
    }
    body.truncate(content_len);
    Ok((method, target, headers, body))
}

fn extract_query_param(target: &str, name: &str) -> Option<String> {
    let (_, query) = target.split_once('?')?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == name {
            return url::form_urlencoded::parse(format!("v={v}").as_bytes())
                .next()
                .map(|(_, val)| val.into_owned());
        }
    }
    None
}

async fn write_json_response(
    stream: &mut TcpStream,
    status: u16,
    body: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        501 => "Not Implemented",
        _ => "Internal Server Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.shutdown().await
}

// -----------------------------------------------------------------------------
// Guest HTTP client
// -----------------------------------------------------------------------------

pub struct LanGuestClient {
    http: Client,
}

impl Default for LanGuestClient {
    fn default() -> Self {
        Self::new()
    }
}

impl LanGuestClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    pub async fn pair(
        &self,
        host: &str,
        port: u16,
        code: &str,
        device: LanPairDevice,
        account: Option<LanPeerAccount>,
    ) -> Result<LanPairResponse, String> {
        let h = host.trim();
        if h.is_empty() || port == 0 {
            return Err("配对地址或端口无效。".to_string());
        }
        let norm_code = normalize_code(code);
        if !is_well_formed_code(&norm_code) {
            return Err("配对码应为 8 位字母或数字（不含 I、O、0、1）。".to_string());
        }
        let url = format!("http://{h}:{port}/sciark-lan/v1/pair");
        let req_body = serde_json::to_vec(&LanPairRequest {
            code: norm_code,
            device,
            account,
        })
        .map_err(|e| format!("构造配对请求失败：{e}"))?;

        let resp = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .body(req_body)
            .send()
            .await
            .map_err(|e| format!("无法连接 {h}:{port}：{e}"))?;

        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(format!(
                "配对失败（HTTP {status}）：{}",
                extract_error_text(&text)
            ));
        }
        let pair: LanPairResponse =
            serde_json::from_str(&text).map_err(|_| "主机返回的配对结果无法解析。".to_string())?;
        if pair.grant_id.trim().is_empty()
            || pair.project_id.trim().is_empty()
            || !is_well_formed_secret(&pair.secret)
        {
            return Err("主机返回的配对结果不完整或密钥无效。".to_string());
        }
        Ok(pair)
    }

    pub async fn fetch_summary(
        &self,
        host: &str,
        port: u16,
        grant_id: &str,
        secret_base64: &str,
        project_id: &str,
    ) -> Result<LanSummaryResponse, String> {
        let h = host.trim();
        if h.is_empty() || port == 0 {
            return Err("主机地址无效。".to_string());
        }
        if !is_well_formed_secret(secret_base64) {
            return Err("本机未保存该设备的配对密钥。".to_string());
        }
        let encoded_pid: String =
            url::form_urlencoded::byte_serialize(project_id.as_bytes()).collect();
        let target = format!("/sciark-lan/v1/summary?projectId={encoded_pid}");
        let ts = Utc::now().timestamp().to_string();
        let sig = compute_signature_hex(secret_base64, grant_id, &ts, "GET", &target)?;

        let url = format!("http://{h}:{port}{target}");
        let resp = self
            .http
            .get(&url)
            .header("X-SciArk-Grant", grant_id)
            .header("X-SciArk-Timestamp", &ts)
            .header("X-SciArk-Signature", &sig)
            .send()
            .await
            .map_err(|e| format!("无法连接 {h}:{port}：{e}"))?;

        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if !(200..300).contains(&status) {
            return Err(format!(
                "读取摘要失败（HTTP {status}）：{}",
                extract_error_text(&text)
            ));
        }
        serde_json::from_str(&text).map_err(|_| "主机返回的摘要无法解析。".to_string())
    }
}

fn extract_error_text(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(serde_json::Value::as_str)
                .map(ToString::to_string)
        })
        .unwrap_or_else(|| "未知错误".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    struct XorCipher;

    impl KeyCipher for XorCipher {
        fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
            Ok(plaintext
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ entropy[i % entropy.len()] ^ 0x5A)
                .collect())
        }

        fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
            self.protect(ciphertext, entropy)
        }
    }

    struct FakeBackend {
        grant_id: String,
        project_id: String,
        secret: String,
        revoked: StdMutex<bool>,
    }

    impl LanHostBackend for FakeBackend {
        fn handle_pair(&self, req: LanPairRequest) -> Result<LanPairResponse, LanHostError> {
            if normalize_code(&req.code) != "ABCD2345" {
                return Err(LanHostError::new(400, "invite code does not match"));
            }
            Ok(LanPairResponse {
                grant_id: self.grant_id.clone(),
                project_id: self.project_id.clone(),
                project_title: "Demo Project".to_string(),
                role: "participant".to_string(),
                host_device: LanPairHostDevice {
                    device_id: "host-1".to_string(),
                    name: "Host".to_string(),
                },
                secret: self.secret.clone(),
            })
        }

        fn secret_lookup(&self, grant_id: &str) -> Option<String> {
            (grant_id == self.grant_id).then(|| self.secret.clone())
        }

        fn grant_project_lookup(&self, grant_id: &str) -> Option<String> {
            (grant_id == self.grant_id).then(|| self.project_id.clone())
        }

        fn is_grant_revoked(&self, grant_id: &str) -> bool {
            grant_id == self.grant_id && *self.revoked.lock().unwrap()
        }

        fn build_summary(&self, project_id: &str) -> Option<LanSummaryResponse> {
            (project_id == self.project_id).then(|| LanSummaryResponse {
                project: LanSummaryProject {
                    id: self.project_id.clone(),
                    title: "Demo Project".to_string(),
                    updated_at: "2026-12-29T00:00:00Z".to_string(),
                },
                counts: LanSummaryCounts {
                    papers: 3,
                    drafts: 1,
                    annotations: 2,
                    jobs: 0,
                },
                recent_drafts: vec![LanSummaryDraft {
                    title: "Draft 1".to_string(),
                    updated_at: "2026-12-29T00:00:00Z".to_string(),
                }],
            })
        }
    }

    #[test]
    fn codes_beacons_emails_and_tracker_rules() {
        assert!(is_well_formed_code("abcd-2345"));
        assert!(!is_well_formed_code("ABCD-0O1I"));
        assert_eq!(format_code("abcd2345"), "ABCD-2345");

        assert!(is_valid_account_email("alice@example.edu.cn"));
        assert!(!is_valid_account_email("not-an-email"));
        assert!(!is_valid_account_email("a b@example.com"));

        let beacon = LanBeacon {
            proto: PROTOCOL.to_string(),
            device_id: "dev-other".to_string(),
            name: "Peer".to_string(),
            account: Some("peer@uni.edu".to_string()),
            app: APP_NAME.to_string(),
            version: "1.0.0".to_string(),
            pair_port: 47900,
            project_count: 2,
        };
        let encoded = serialize_beacon(&beacon).unwrap();
        assert_eq!(parse_beacon(&encoded).unwrap(), beacon);

        let tracker = LanPeerTracker::new();
        let addr: SocketAddr = "192.168.1.5:47899".parse().unwrap();
        assert!(!tracker.observe(&beacon, addr, 100, "dev-other"));
        assert!(tracker.observe(&beacon, addr, 100, "dev-self"));
        assert_eq!(tracker.snapshot(110, 15).len(), 1);
        assert_eq!(tracker.snapshot(120, 15).len(), 0);
    }

    #[test]
    fn hmac_signing_and_secret_store_round_trip() {
        let secret = create_secret().unwrap();
        assert!(is_well_formed_secret(&secret));
        let now = 1_700_000_000i64;
        let ts = now.to_string();
        let sig = compute_signature_hex(
            &secret,
            "grant-1234",
            &ts,
            "GET",
            "/sciark-lan/v1/summary?projectId=p1",
        )
        .unwrap();
        assert!(verify_signature_hex(
            &secret,
            "grant-1234",
            &ts,
            "GET",
            "/sciark-lan/v1/summary?projectId=p1",
            &sig
        ));
        assert!(!verify_signature_hex(
            &secret,
            "grant-1234",
            &ts,
            "GET",
            "/sciark-lan/v1/summary?projectId=p2",
            &sig
        ));
        assert!(is_timestamp_fresh(&ts, now + 299, 300));
        assert!(!is_timestamp_fresh(&ts, now + 301, 300));

        let tmp = TempDir::new("lan-secret");
        let store = LanSecretStore::new(vec![tmp.path().to_path_buf()], XorCipher);
        assert!(!is_valid_grant_id("../bad"));
        store.save_secret("grant-12345678", &secret).unwrap();
        assert!(store.has_secret("grant-12345678"));
        let disk = fs::read(tmp.path().join("lan-secret-grant-12345678.bin")).unwrap();
        assert!(!disk.windows(secret.len()).any(|w| w == secret.as_bytes()));
        assert_eq!(
            store.load_secret("grant-12345678").unwrap().as_deref(),
            Some(secret.as_str())
        );
        store.clear_secret("grant-12345678").unwrap();
        assert!(!store.has_secret("grant-12345678"));
    }

    #[tokio::test]
    async fn loopback_host_and_guest_pair_and_signed_summary() {
        let secret = create_secret().unwrap();
        let backend = Arc::new(FakeBackend {
            grant_id: "grant-loopback-1".to_string(),
            project_id: "proj-1".to_string(),
            secret: secret.clone(),
            revoked: StdMutex::new(false),
        });
        let host = LanHostService::start(backend.clone(), IpAddr::V4(Ipv4Addr::LOCALHOST), 0)
            .await
            .expect("bind loopback host");
        let port = host.port();
        let client = LanGuestClient::new();

        // Wrong code -> 400
        assert!(client
            .pair(
                "127.0.0.1",
                port,
                "ZZZZ-9999",
                LanPairDevice {
                    device_id: "g1".to_string(),
                    name: "Guest".to_string(),
                },
                None,
            )
            .await
            .is_err());

        // Valid pair -> 200
        let paired = client
            .pair(
                "127.0.0.1",
                port,
                "abcd-2345",
                LanPairDevice {
                    device_id: "g1".to_string(),
                    name: "Guest".to_string(),
                },
                None,
            )
            .await
            .expect("pair ok");
        assert_eq!(paired.grant_id, "grant-loopback-1");

        // Signed summary -> 200
        let summary = client
            .fetch_summary(
                "127.0.0.1",
                port,
                &paired.grant_id,
                &paired.secret,
                "proj-1",
            )
            .await
            .expect("summary ok");
        assert_eq!(summary.counts.papers, 3);
        assert_eq!(summary.counts.annotations, 2);

        // Wrong secret -> 401
        let bad_secret = create_secret().unwrap();
        assert!(client
            .fetch_summary("127.0.0.1", port, &paired.grant_id, &bad_secret, "proj-1")
            .await
            .unwrap_err()
            .contains("401"));

        // Cross-project -> 403
        assert!(client
            .fetch_summary(
                "127.0.0.1",
                port,
                &paired.grant_id,
                &paired.secret,
                "proj-2"
            )
            .await
            .unwrap_err()
            .contains("403"));

        // Revoked grant -> 401
        *backend.revoked.lock().unwrap() = true;
        assert!(client
            .fetch_summary(
                "127.0.0.1",
                port,
                &paired.grant_id,
                &paired.secret,
                "proj-1"
            )
            .await
            .unwrap_err()
            .contains("401"));

        host.stop();
    }

    #[cfg(windows)]
    #[test]
    fn windows_dpapi_lan_secret_round_trip() {
        let tmp = TempDir::new("lan-win-dpapi");
        let store = LanSecretStore::new(vec![tmp.path().to_path_buf()], PlatformKeyCipher);
        let secret = create_secret().unwrap();
        store.save_secret("grant-win-1234", &secret).expect("save");
        assert_eq!(
            store.load_secret("grant-win-1234").unwrap().as_deref(),
            Some(secret.as_str())
        );
        store.clear_secret("grant-win-1234").expect("clear");
    }
}

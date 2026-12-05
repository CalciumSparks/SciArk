//! M4.3 LAN 协作协议中与界面无关的部分：发现广播包、邀请码规范化、
//! HMAC-SHA256 签名、授权密钥文件的 0600 存储，以及给 GTK 客户端用的最小
//! HTTP/1.1 客户端（配对 POST 与签名摘要 GET）。
//!
//! core 契约见 `protocol/native-core-v1.md` 的 “M4.3 additions”。core 只保存
//! grant 记录，配对密钥由两端自己保管：GTK 写在
//! `<dataDir>/lan/<sha256(grantId)[..32]>.secret`，权限 0600，原子替换。

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 发现广播使用的协议标记；旧 legacy desktop 版本的 `sciark-lan-v1` 会被忽略。
pub const BEACON_PROTO: &str = "sciark-lan@1";
/// 广播包固定应用名。
pub const BEACON_APP: &str = "SciArk";
/// UDP 发现端口。
pub const DISCOVERY_PORT: u16 = 47899;
/// 广播间隔（毫秒）。
pub const BEACON_INTERVAL_MS: u64 = 3_000;
/// 超过这个时间没再收到广播就从列表里移除（毫秒）。
pub const PEER_TTL_MS: u64 = 15_000;
/// 单个广播包上限，与契约一致。
pub const MAX_BEACON_BYTES: usize = 1_200;
/// 配对路径。
pub const PAIR_PATH: &str = "/sciark-lan/v1/pair";
/// 只读摘要路径。
pub const SUMMARY_PATH: &str = "/sciark-lan/v1/summary";
pub const GRANT_HEADER: &str = "X-SciArk-Grant";
pub const TIMESTAMP_HEADER: &str = "X-SciArk-Timestamp";
pub const SIGNATURE_HEADER: &str = "X-SciArk-Signature";
/// 签名时间戳允许的偏差（秒）。
pub const TIMESTAMP_SKEW_SECONDS: i64 = 300;
/// 邀请码长度与字母表（去掉 I/O/0/1）。
pub const INVITE_CODE_LEN: usize = 8;
pub const INVITE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// 配对密钥的随机字节数。
pub const SECRET_BYTES: usize = 32;
/// 本地 HTTP 客户端默认超时。
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
/// 读取响应体的上限，防止对端返回无界数据。
pub const MAX_HTTP_BODY: usize = 1_048_576;

/// 当前 Unix 秒。
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

/// 广播里出现的账号标签。只带邮箱与显示名，契约允许整个 `account` 缺省。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BeaconAccount {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: String,
}

/// UDP 发现广播包。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Beacon {
    pub proto: String,
    pub device_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<BeaconAccount>,
    pub app: String,
    pub version: String,
    pub pair_port: u16,
    pub project_count: u32,
}

impl Beacon {
    /// 按契约校验后编码；超过 1200 字节或字段非法时返回错误。
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|error| format!("广播包编码失败：{error}"))?;
        if bytes.len() > MAX_BEACON_BYTES {
            return Err(format!(
                "广播包 {} 字节，超过 {} 字节上限",
                bytes.len(),
                MAX_BEACON_BYTES
            ));
        }
        Ok(bytes)
    }

    /// 发现线程的过滤条件：协议/字段合法、名称非空（排除本机由调用方再做）。
    pub fn valid_for_discovery(&self) -> bool {
        self.validate().is_ok() && !self.name.trim().is_empty()
    }

    /// 发现线程的完整过滤：合法、非空、且不是本机广播。
    pub fn accepted_from(&self, local_device_id: &str) -> bool {
        self.valid_for_discovery() && self.device_id != local_device_id
    }

    fn validate(&self) -> Result<(), String> {
        if self.proto != BEACON_PROTO {
            return Err("广播协议不匹配".into());
        }
        if self.app != BEACON_APP {
            return Err("广播应用名不匹配".into());
        }
        validate_short_text(&self.device_id, 120, "deviceId")?;
        validate_short_text(&self.name, 60, "设备名")?;
        if self.pair_port == 0 {
            return Err("pairPort 不能为 0".into());
        }
        if let Some(account) = &self.account {
            if account.email.chars().count() > 200 {
                return Err("广播账号邮箱过长".into());
            }
            if account.display_name.chars().count() > 60 {
                return Err("广播账号显示名过长".into());
            }
        }
        Ok(())
    }
}

/// 解析一个广播包，非法包返回可读原因（调用方丢弃即可）。
pub fn decode_beacon(bytes: &[u8]) -> Result<Beacon, String> {
    if bytes.is_empty() || bytes.len() > MAX_BEACON_BYTES {
        return Err(format!("广播包大小非法：{} 字节", bytes.len()));
    }
    let beacon: Beacon =
        serde_json::from_slice(bytes).map_err(|error| format!("广播包不是合法 JSON：{error}"))?;
    beacon.validate()?;
    Ok(beacon)
}

fn validate_short_text(value: &str, max_chars: usize, field: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} 不能为空"));
    }
    if trimmed.chars().count() > max_chars {
        return Err(format!("{field} 超过 {max_chars} 字符"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!("{field} 含有控制字符"));
    }
    Ok(())
}

/// 规范化邀请码：去掉空白与连字符，转大写（与 core 的归一化一致）。
pub fn normalize_invite_code(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

/// 是否是契约允许的 8 位邀请码。
pub fn is_invite_code(code: &str) -> bool {
    let normalized = normalize_invite_code(code);
    normalized.chars().count() == INVITE_CODE_LEN
        && normalized.bytes().all(|byte| INVITE_ALPHABET.contains(&byte))
}

/// HMAC-SHA256（RFC 2104），块长 64 字节。
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key);
        key_block[..digest.len()].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    let mut outer = Sha256::new();
    for byte in key_block {
        inner.update([byte ^ 0x36]);
        outer.update([byte ^ 0x5c]);
    }
    inner.update(message);
    let inner_digest = inner.finalize();
    outer.update(inner_digest);
    outer.finalize().into()
}

/// 小写十六进制，签名头使用。
pub fn hex_lower(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// 定长比较，避免按字节提前返回。
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

/// 签名原文：`grantId\ntimestamp\nMETHOD\npath`。
pub fn signature_message(grant_id: &str, timestamp: i64, method: &str, path: &str) -> String {
    format!("{grant_id}\n{timestamp}\n{method}\n{path}")
}

/// 计算签名头。
pub fn signature_hex(secret: &[u8], grant_id: &str, timestamp: i64, method: &str, path: &str) -> String {
    let message = signature_message(grant_id, timestamp, method, path);
    hex_lower(&hmac_sha256(secret, message.as_bytes()))
}

/// 校验签名；十六进制大小写不敏感。
pub fn verify_signature(
    secret: &[u8],
    grant_id: &str,
    timestamp: i64,
    method: &str,
    path: &str,
    provided: &str,
) -> bool {
    let expected = signature_hex(secret, grant_id, timestamp, method, path);
    constant_time_eq(expected.as_bytes(), provided.trim().to_ascii_lowercase().as_bytes())
}

/// 时间戳是否在 ±300 秒窗口内。
pub fn timestamp_fresh(timestamp: i64, now: i64) -> bool {
    (now - timestamp).abs() <= TIMESTAMP_SKEW_SECONDS
}

/// 配对密钥的 HMAC key：base64 文本解码为 32 字节；失败时退回原始字节。
pub fn secret_bytes(secret_text: &str) -> Vec<u8> {
    let trimmed = secret_text.trim();
    if let Ok(bytes) = BASE64.decode(trimmed) {
        if bytes.len() == SECRET_BYTES {
            return bytes;
        }
    }
    trimmed.as_bytes().to_vec()
}

/// 生成 32 字节随机密钥，返回（base64 文本，原始字节）。
pub fn random_secret() -> Result<(String, Vec<u8>), String> {
    let mut bytes = [0u8; SECRET_BYTES];
    let mut file = OpenOptions::new()
        .read(true)
        .open("/dev/urandom")
        .map_err(|error| format!("读取系统随机源失败：{error}"))?;
    file.read_exact(&mut bytes)
        .map_err(|error| format!("读取系统随机源失败：{error}"))?;
    Ok((BASE64.encode(bytes), bytes.to_vec()))
}

/// 邮箱校验，与契约的正则同义：无空白、单个 `@`、域名带点。
pub fn valid_email(email: &str) -> bool {
    let email = email.trim();
    let mut pieces = email.split('@');
    let (Some(local), Some(domain), None) = (pieces.next(), pieces.next(), pieces.next()) else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !email.chars().any(char::is_whitespace)
        && email.chars().count() <= 200
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// 授权密钥/对端地址在本地数据目录里的位置。
pub fn lan_dir(data_dir: &str) -> PathBuf {
    Path::new(data_dir).join("lan")
}

/// grantId → 文件名前缀（SHA-256 前 32 个十六进制字符）。
pub fn grant_slug(grant_id: &str) -> String {
    hex_lower(&Sha256::digest(grant_id.as_bytes()))[..32].to_string()
}

pub fn secret_path(data_dir: &str, grant_id: &str) -> PathBuf {
    lan_dir(data_dir).join(format!("{}.secret", grant_slug(grant_id)))
}

pub fn endpoint_path(data_dir: &str, grant_id: &str) -> PathBuf {
    lan_dir(data_dir).join(format!("{}.peer", grant_slug(grant_id)))
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("创建 {} 失败：{error}", dir.display()))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("设置目录权限失败：{error}"))?;
    Ok(())
}

fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|error| format!("写入 {} 失败：{error}", tmp.display()))?;
        file.write_all(data)
            .map_err(|error| format!("写入 {} 失败：{error}", tmp.display()))?;
        file.sync_all()
            .map_err(|error| format!("同步 {} 失败：{error}", tmp.display()))?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    fs::rename(&tmp, path).map_err(|error| format!("替换 {} 失败：{error}", path.display()))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    Ok(())
}

/// 保存配对密钥（0600，临时文件 + rename）。
pub fn save_secret(data_dir: &str, grant_id: &str, secret: &str) -> Result<PathBuf, String> {
    let path = secret_path(data_dir, grant_id);
    write_private(&path, secret.trim().as_bytes())?;
    Ok(path)
}

/// 读取配对密钥；不存在返回 `None`。
pub fn load_secret(data_dir: &str, grant_id: &str) -> Result<Option<String>, String> {
    let path = secret_path(data_dir, grant_id);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text.trim().to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("读取 {} 失败：{error}", path.display())),
    }
}

pub fn delete_secret(data_dir: &str, grant_id: &str) {
    let _ = fs::remove_file(secret_path(data_dir, grant_id));
}

/// 对端地址：加入邀请后保存，签名摘要从这里发起。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerEndpoint {
    pub host: String,
    pub port: u16,
}

pub fn save_endpoint(
    data_dir: &str,
    grant_id: &str,
    endpoint: &PeerEndpoint,
) -> Result<PathBuf, String> {
    let path = endpoint_path(data_dir, grant_id);
    let bytes = serde_json::to_vec(endpoint).map_err(|error| format!("对端地址编码失败：{error}"))?;
    write_private(&path, &bytes)?;
    Ok(path)
}

pub fn load_endpoint(data_dir: &str, grant_id: &str) -> Result<Option<PeerEndpoint>, String> {
    let path = endpoint_path(data_dir, grant_id);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("{} 不是合法对端地址：{error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("读取 {} 失败：{error}", path.display())),
    }
}

pub fn delete_grant_files(data_dir: &str, grant_id: &str) {
    delete_secret(data_dir, grant_id);
    let _ = fs::remove_file(endpoint_path(data_dir, grant_id));
}

/// 配对请求体。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairDevice {
    pub device_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairAccount {
    pub email: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairRequest {
    pub code: String,
    pub device: PairDevice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<PairAccount>,
}

/// 配对响应里的主机设备。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairHost {
    pub device_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PairResponse {
    pub grant_id: String,
    pub project_id: String,
    pub project_title: String,
    pub role: String,
    pub host_device: PairHost,
    pub secret: String,
}

/// 只读摘要。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryProject {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryCounts {
    #[serde(default)]
    pub papers: u64,
    #[serde(default)]
    pub drafts: u64,
    #[serde(default)]
    pub annotations: u64,
    #[serde(default)]
    pub jobs: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryDraft {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    #[serde(default)]
    pub project: SummaryProject,
    #[serde(default)]
    pub counts: SummaryCounts,
    #[serde(default)]
    pub recent_drafts: Vec<SummaryDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Value,
}

/// 最小 HTTP/1.1 客户端；只处理本协议需要的 GET/POST JSON。
pub fn http_json(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    timeout: Duration,
) -> Result<HttpResponse, String> {
    if !path.starts_with('/') || path.bytes().any(|byte| byte == b'\r' || byte == b'\n' || byte == b' ') {
        return Err("HTTP 路径非法".into());
    }
    if !matches!(method, "GET" | "POST") {
        return Err(format!("不支持的 HTTP 方法 {method}"));
    }
    let addresses: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|error| format!("解析 {host}:{port} 失败：{error}"))?
        .collect();
    if addresses.is_empty() {
        return Err(format!("解析 {host}:{port} 失败：没有地址"));
    }
    let mut last_error = String::new();
    let mut stream = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(candidate) => {
                stream = Some(candidate);
                break;
            }
            Err(error) => last_error = format!("连接 {address} 失败：{error}"),
        }
    }
    let mut stream = stream.ok_or(last_error)?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n");
    for (name, value) in headers {
        if name.bytes().any(|byte| byte == b'\r' || byte == b'\n')
            || value.bytes().any(|byte| byte == b'\r' || byte == b'\n')
        {
            return Err("HTTP 头非法".into());
        }
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = body {
        request.push_str("Content-Type: application/json\r\n");
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("发送请求失败：{error}"))?;
    if let Some(body) = body {
        stream
            .write_all(body)
            .map_err(|error| format!("发送请求体失败：{error}"))?;
    }
    stream.flush().map_err(|error| format!("发送请求失败：{error}"))?;

    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                raw.extend_from_slice(&chunk[..read]);
                if raw.len() > MAX_HTTP_BODY {
                    return Err("响应超过 1 MiB 上限".into());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(format!("读取响应失败：{error}")),
        }
    }
    parse_http_response(&raw)
}

fn parse_http_response(raw: &[u8]) -> Result<HttpResponse, String> {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("响应缺少头部结束标记")?;
    let head = String::from_utf8_lossy(&raw[..split]);
    let mut lines = head.lines();
    let status_line = lines.next().ok_or("响应没有状态行")?;
    let mut parts = status_line.split_whitespace();
    let _version = parts.next();
    let status: u16 = parts
        .next()
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| format!("响应状态行非法：{status_line}"))?;
    let mut chunked = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            }
        }
    }
    let body_bytes = &raw[split + 4..];
    let body_bytes = if chunked {
        decode_chunked(body_bytes)?
    } else {
        body_bytes.to_vec()
    };
    let body = if body_bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body_bytes).map_err(|error| {
            format!("响应不是 JSON：{error}；原始内容：{}", String::from_utf8_lossy(&body_bytes))
        })?
    };
    Ok(HttpResponse { status, body })
}

fn decode_chunked(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut rest = raw;
    let mut out = Vec::new();
    loop {
        let line_end = rest
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or("chunked 响应缺少分块长度")?;
        let size_text = String::from_utf8_lossy(&rest[..line_end]);
        let size_hex = size_text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16)
            .map_err(|_| format!("chunked 分块长度非法：{size_text}"))?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if rest.len() < size + 2 {
            return Err("chunked 响应提前结束".into());
        }
        out.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

fn error_message(body: &Value) -> Option<String> {
    body.get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| body.get("message").and_then(Value::as_str).map(str::to_string))
}

/// 加入邀请：POST /sciark-lan/v1/pair。
pub fn http_pair(
    host: &str,
    port: u16,
    request: &PairRequest,
    timeout: Duration,
) -> Result<PairResponse, String> {
    let body = serde_json::to_vec(request).map_err(|error| format!("配对请求编码失败：{error}"))?;
    let response = http_json(host, port, "POST", PAIR_PATH, &[], Some(&body), timeout)?;
    if response.status != 200 {
        return Err(error_message(&response.body)
            .unwrap_or_else(|| format!("配对失败：HTTP {}", response.status)));
    }
    serde_json::from_value(response.body)
        .map_err(|error| format!("配对响应字段与契约不符：{error}"))
}

/// 读取只读摘要：带签名头的 GET。
pub fn http_fetch_summary(
    host: &str,
    port: u16,
    secret_text: &str,
    grant_id: &str,
    project_id: &str,
    timeout: Duration,
) -> Result<Summary, String> {
    let secret = secret_bytes(secret_text);
    let timestamp = unix_now();
    // 契约 1 的签名原文使用实际请求目标：路径 + 查询串，和 Windows 主机一致。
    let path = format!("{SUMMARY_PATH}?projectId={}", url_encode(project_id));
    let signature = signature_hex(&secret, grant_id, timestamp, "GET", &path);
    let timestamp_text = timestamp.to_string();
    let response = http_json(
        host,
        port,
        "GET",
        &path,
        &[
            (GRANT_HEADER, grant_id),
            (TIMESTAMP_HEADER, &timestamp_text),
            (SIGNATURE_HEADER, &signature),
        ],
        None,
        timeout,
    )?;
    if response.status != 200 {
        return Err(error_message(&response.body)
            .unwrap_or_else(|| format!("读取摘要失败：HTTP {}", response.status)));
    }
    serde_json::from_value(response.body)
        .map_err(|error| format!("摘要字段与契约不符：{error}"))
}

/// 百分号编码，只保留 RFC 3986 的 unreserved 集合。
pub fn url_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// 摘要面板展示用的固定文案（纯函数便于测试）。
#[cfg(test)]
pub fn summary_lines(summary: &Summary) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!(
        "{}（{}）",
        if summary.project.title.is_empty() { "未命名课题" } else { &summary.project.title },
        if summary.project.updated_at.is_empty() {
            "更新时间未知".to_string()
        } else {
            crate::format::timestamp_label(&summary.project.updated_at)
        }
    ));
    lines.push(format!(
        "文献 {} · 草稿 {} · 批注 {} · 任务 {}",
        summary.counts.papers, summary.counts.drafts, summary.counts.annotations, summary.counts.jobs
    ));
    if summary.recent_drafts.is_empty() {
        lines.push("最近草稿：暂无".into());
    } else {
        lines.push("最近草稿：".into());
        for draft in summary.recent_drafts.iter().take(5) {
            lines.push(format!(
                "· {}（{}）",
                draft.title,
                crate::format::timestamp_label(&draft.updated_at)
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn hmac_matches_rfc4231_vectors() {
        // RFC 4231 test case 2。
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex_lower(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // 长于块长的 key 先哈希。
        let long_key = vec![0xaa; 131];
        let mac = hmac_sha256(&long_key, b"Test Using Larger Than Block-Size Key - Hash Key First");
        assert_eq!(
            hex_lower(&mac),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn constant_time_compare_and_timestamp_window() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(timestamp_fresh(1_000, 1_300));
        assert!(timestamp_fresh(1_000, 700));
        assert!(!timestamp_fresh(1_000, 1_301));
        assert!(!timestamp_fresh(1_000, 699));
    }

    #[test]
    fn invite_codes_normalize_and_validate() {
        assert_eq!(normalize_invite_code(" ab-cd ef23 "), "ABCDEF23");
        assert!(is_invite_code("ABCDEF23"));
        assert!(is_invite_code("abcd-ef23"));
        assert!(!is_invite_code("ABCDEF2"));
        assert!(!is_invite_code("ABCDEF2I"));
        assert!(!is_invite_code("ABCDEF20"));
        assert_eq!(url_encode("p/1 中文"), "p%2F1%20%E4%B8%AD%E6%96%87");
    }

    #[test]
    fn signature_has_stable_shape() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let signature = signature_hex(secret, "g-1", 1_700_000_000, "GET", SUMMARY_PATH);
        assert_eq!(signature.len(), 64);
        assert!(verify_signature(secret, "g-1", 1_700_000_000, "GET", SUMMARY_PATH, &signature));
        assert!(verify_signature(
            secret,
            "g-1",
            1_700_000_000,
            "GET",
            SUMMARY_PATH,
            &signature.to_uppercase()
        ));
        assert!(!verify_signature(secret, "g-2", 1_700_000_000, "GET", SUMMARY_PATH, &signature));
        assert_eq!(
            signature_message("g-1", 42, "GET", "/x"),
            "g-1\n42\nGET\n/x"
        );
    }

    #[test]
    fn beacon_roundtrip_and_limits() {
        let beacon = Beacon {
            proto: BEACON_PROTO.into(),
            device_id: "d-1".into(),
            name: "GTK 工作站".into(),
            account: Some(BeaconAccount {
                email: "lab@example.dev".into(),
                display_name: "协作实验室".into(),
            }),
            app: BEACON_APP.into(),
            version: "0.1.0".into(),
            pair_port: 45_123,
            project_count: 3,
        };
        let bytes = beacon.encode().expect("应能编码");
        assert!(bytes.len() <= MAX_BEACON_BYTES);
        assert_eq!(decode_beacon(&bytes).expect("应能解码"), beacon);

        let mut legacy = beacon.clone();
        legacy.proto = "sciark-lan-v1".into();
        assert!(decode_beacon(&legacy.encode().unwrap_or_default()).is_err());

        let mut overlong = beacon.clone();
        overlong.name = "x".repeat(61);
        assert!(overlong.encode().is_err());

        let mut zero_port = beacon;
        zero_port.pair_port = 0;
        assert!(zero_port.encode().is_err());
    }

    #[test]
    fn email_validation_matches_contract() {
        assert!(valid_email("a@b.co"));
        assert!(valid_email("first.last+tag@sub.example.org"));
        assert!(!valid_email("a@b"));
        assert!(!valid_email("a b@c.co"));
        assert!(!valid_email("a@@b.co"));
        assert!(!valid_email("a@.co"));
        assert!(!valid_email("@b.co"));
    }

    #[test]
    fn secret_files_are_private_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("sciark-lan-test-{}", std::process::id()));
        let data_dir = dir.to_string_lossy().to_string();
        let _ = fs::remove_dir_all(&dir);

        let (secret, raw) = random_secret().expect("随机源应可用");
        assert_eq!(BASE64.decode(&secret).unwrap().len(), SECRET_BYTES);
        assert_eq!(secret_bytes(&secret), raw);

        let path = save_secret(&data_dir, "grant-1", &secret).expect("应写入密钥");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "密钥文件必须是 0600");
        assert_eq!(load_secret(&data_dir, "grant-1").unwrap().as_deref(), Some(secret.as_str()));
        assert!(load_secret(&data_dir, "grant-2").unwrap().is_none());

        let endpoint = PeerEndpoint { host: "192.168.1.9".into(), port: 47899 };
        save_endpoint(&data_dir, "grant-1", &endpoint).expect("应写入对端地址");
        assert_eq!(load_endpoint(&data_dir, "grant-1").unwrap(), Some(endpoint));
        assert_eq!(
            fs::metadata(endpoint_path(&data_dir, "grant-1")).unwrap().permissions().mode() & 0o777,
            0o600
        );

        delete_grant_files(&data_dir, "grant-1");
        assert!(load_secret(&data_dir, "grant-1").unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn http_client_posts_pair_and_reads_signed_summary() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("应能监听");
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            for _ in 0..2 {
                let (stream, _) = listener.accept().expect("应收到请求");
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request_line = String::new();
                reader.read_line(&mut request_line).unwrap();
                let mut content_length = 0usize;
                let mut signature = String::new();
                let mut grant = String::new();
                let mut timestamp = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            content_length = value.trim().parse().unwrap();
                        }
                        if name.eq_ignore_ascii_case(SIGNATURE_HEADER) {
                            signature = value.trim().to_string();
                        }
                        if name.eq_ignore_ascii_case(GRANT_HEADER) {
                            grant = value.trim().to_string();
                        }
                        if name.eq_ignore_ascii_case(TIMESTAMP_HEADER) {
                            timestamp = value.trim().to_string();
                        }
                    }
                }
                let mut body = vec![0u8; content_length];
                if content_length > 0 {
                    reader.read_exact(&mut body).unwrap();
                }
                let (status, response_body) = if request_line.starts_with("POST ") {
                    let request: PairRequest = serde_json::from_slice(&body).expect("配对体应可解析");
                    assert_eq!(request.code, "ABCDEF23");
                    assert_eq!(request.device.device_id, "g-1");
                    (
                        "200 OK",
                        r#"{"grantId":"g-1","projectId":"p-1","projectTitle":"示例","role":"participant","hostDevice":{"deviceId":"h-1","name":"主机"},"secret":"c2VjcmV0"}"#,
                    )
                } else {
                    assert_eq!(signature.len(), 64, "GET 应带签名头");
                    assert!(request_line.contains("projectId=p1"), "应带 projectId 查询串");
                    // 主机与客户端必须对「含查询串的请求目标」逐字签名。
                    let target = request_line
                        .split_whitespace()
                        .nth(1)
                        .expect("请求行应含目标");
                    assert_eq!(target, "/sciark-lan/v1/summary?projectId=p1");
                    let expected = signature_hex(
                        &secret_bytes("c2VjcmV0"),
                        &grant,
                        timestamp.parse().expect("时间戳应为整数"),
                        "GET",
                        target,
                    );
                    assert_eq!(signature, expected, "签名原文应包含查询串");
                    (
                        "200 OK",
                        r#"{"project":{"id":"p1","title":"示例","updatedAt":""},"counts":{"papers":2,"drafts":1,"annotations":3,"jobs":4},"recentDrafts":[]}"#,
                    )
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                    response_body.len(),
                );
                let mut stream = stream;
                stream.write_all(response.as_bytes()).unwrap();
            }
        });

        let pair = PairRequest {
            code: "ABCDEF23".into(),
            device: PairDevice { device_id: "g-1".into(), name: "平板".into() },
            account: None,
        };
        let response = http_pair("127.0.0.1", port, &pair, Duration::from_secs(2)).expect("配对应成功");
        assert_eq!(response.grant_id, "g-1");
        assert_eq!(response.host_device.name, "主机");

        let summary = http_fetch_summary(
            "127.0.0.1",
            port,
            "c2VjcmV0",
            "g-1",
            "p1",
            Duration::from_secs(2),
        )
        .expect("摘要应成功");
        assert_eq!(summary.counts.jobs, 4);
        handle.join().unwrap();
    }

    #[test]
    fn summary_wire_shape_uses_camel_case() {
        let summary: Summary = serde_json::from_value(json!({
            "project": { "id": "p1", "title": "数字转型", "updatedAt": "2026-11-29T09:00:00Z" },
            "counts": { "papers": 12, "drafts": 3, "annotations": 7, "jobs": 2 },
            "recentDrafts": [{ "title": "引言", "updatedAt": "2026-11-29T08:00:00Z" }]
        }))
        .expect("摘要字段应可用");
        assert_eq!(summary.counts.annotations, 7);
        assert_eq!(summary.recent_drafts[0].title, "引言");
        let lines = summary_lines(&summary);
        assert!(lines[1].contains("批注 7"));
    }

    #[test]
    fn pair_wire_shape_uses_camel_case() {
        let response: PairResponse = serde_json::from_value(json!({
            "grantId": "g-1",
            "projectId": "p-1",
            "projectTitle": "示例",
            "role": "participant",
            "hostDevice": { "deviceId": "h-1", "name": "主机" },
            "secret": "c2VjcmV0"
        }))
        .expect("配对响应字段应可用");
        assert_eq!(response.host_device.device_id, "h-1");
        assert_eq!(response.grant_id, "g-1");
    }
}

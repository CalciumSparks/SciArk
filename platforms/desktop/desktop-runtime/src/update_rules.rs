//! Update URL/filename/SHA-256 validation rules and verified streaming downloader ported from
//! `SciArk.NativeCore/UpdateDownloader.cs`.

use crate::model_policy::is_loopback_host;
use crate::{hex_lower, replace_file};
use reqwest::header::USER_AGENT;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use url::Url;

pub const DEFAULT_GITHUB_REPO: &str = "CalciumSparks/SciArk";
pub const MAX_GITHUB_REPO_LENGTH: usize = 100;
pub const MAX_ASSET_FILE_NAME_LENGTH: usize = 200;
pub const MAX_ASSET_BYTES: u64 = 1_000_000_000;
pub const UPDATER_USER_AGENT: &str = "SciArkUpdater/1";
const MAX_REDIRECT_HOPS: usize = 5;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadResult {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub version: String,
    pub file_name: String,
}

/// Validate `owner/repo` syntax. Empty string is allowed (unconfigured).
pub fn validate_github_repo(raw: &str) -> Result<(), String> {
    let repo = raw.trim();
    if repo.is_empty() {
        return Ok(());
    }
    if repo.chars().count() > MAX_GITHUB_REPO_LENGTH {
        return Err(format!(
            "GitHub 仓库需为 owner/repo 形式，最长 {MAX_GITHUB_REPO_LENGTH} 个字符。"
        ));
    }
    let parts: Vec<&str> = repo.split('/').collect();
    if parts.len() != 2 || !is_safe_repo_segment(parts[0]) || !is_safe_repo_segment(parts[1]) {
        return Err(
            "GitHub 仓库需为 owner/repo 形式（仅字母、数字与 - _ .，且不能以点开头或结尾）。"
                .to_string(),
        );
    }
    Ok(())
}

fn is_safe_repo_segment(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.starts_with('.')
        && !part.ends_with('.')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Allow HTTPS URLs or loopback HTTP (`localhost` / `127.0.0.1` / `[::1]`) without userinfo.
pub fn is_allowed_download_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let Ok(url) = Url::parse(trimmed) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.is_empty() {
        return false;
    }
    match url.scheme() {
        "https" => true,
        "http" => is_loopback_host(host),
        _ => false,
    }
}

/// Validate a release asset filename (no separators, colons, control chars; `.zip` on Windows).
pub fn validate_asset_file_name(file_name: &str, platform: &str) -> Result<String, String> {
    let name = file_name.trim();
    if name.is_empty() {
        return Err("更新包文件名不能为空。".to_string());
    }
    if name.chars().count() > MAX_ASSET_FILE_NAME_LENGTH {
        return Err(format!(
            "更新包文件名最长 {MAX_ASSET_FILE_NAME_LENGTH} 个字符。"
        ));
    }
    if name == "." || name == ".." {
        return Err("更新包文件名无效。".to_string());
    }
    if name
        .chars()
        .any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
    {
        return Err("更新包文件名不能包含路径分隔符、冒号或控制字符。".to_string());
    }
    let plat = if platform.trim().is_empty() {
        "windows"
    } else {
        platform.trim()
    };
    if plat.eq_ignore_ascii_case("windows") && !name.to_ascii_lowercase().ends_with(".zip") {
        return Err("Windows 更新包必须是 .zip 文件。".to_string());
    }
    Ok(name.to_string())
}

/// Normalize a 64-character SHA-256 hex digest to lowercase.
pub fn normalize_sha256(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

/// Convert a version string into a single safe directory name.
pub fn safe_version_directory(version: &str) -> String {
    let cleaned: String = version
        .trim()
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Stream-download an update package to `<dest>.part`, verify byte size and SHA-256, and
/// atomically promote to `dest_path`. Any failure removes the temporary `.part` file.
pub async fn download_and_verify(
    url: &str,
    dest_path: &Path,
    expected_sha256: &str,
    expected_bytes: Option<u64>,
    max_bytes: u64,
    version: &str,
    file_name: &str,
) -> Result<UpdateDownloadResult, String> {
    if !is_allowed_download_url(url) {
        return Err("更新包地址必须是 https://（本地测试仅允许回环 http://）。".to_string());
    }
    let expected_hash = normalize_sha256(expected_sha256)
        .ok_or_else(|| "更新包缺少合法的 64 位 SHA-256 校验值。".to_string())?;
    let cap = max_bytes.min(MAX_ASSET_BYTES);

    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= MAX_REDIRECT_HOPS {
            return attempt.error("重定向次数过多");
        }
        if !is_allowed_download_url(attempt.url().as_str()) {
            return attempt.error("重定向目标不是合法的 https:// 地址");
        }
        attempt.follow()
    });
    let client = reqwest::Client::builder()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("初始化下载客户端失败：{e}"))?;

    let mut resp = client
        .get(url.trim())
        .header(USER_AGENT, UPDATER_USER_AGENT)
        .send()
        .await
        .map_err(|e| format!("下载更新包失败：{e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "下载更新包失败（HTTP {}）。",
            resp.status().as_u16()
        ));
    }
    if let Some(len) = resp.content_length() {
        if len > cap {
            return Err("更新包超过最大允许大小上限。".to_string());
        }
        if let Some(exp) = expected_bytes.filter(|&b| b > 0) {
            if len != exp {
                return Err(
                    "更新包校验失败：大小或 SHA-256 与发布清单不一致，已丢弃下载文件。".to_string(),
                );
            }
        }
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建更新目录：{e}"))?;
    }
    let part_path = dest_path.with_file_name(format!(
        "{}.part",
        dest_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("update.zip")
    ));
    let mut part_file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("无法写入临时更新文件：{e}"))?;

    let mut hasher = Sha256::new();
    let mut total: u64 = 0;

    let stream_res: Result<(), String> = async {
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("读取更新包数据失败：{e}"))?
        {
            total = total.saturating_add(chunk.len() as u64);
            if total > cap {
                return Err("更新包超过最大允许大小上限。".to_string());
            }
            hasher.update(&chunk);
            part_file
                .write_all(&chunk)
                .await
                .map_err(|e| format!("写入更新包失败：{e}"))?;
        }
        part_file
            .flush()
            .await
            .map_err(|e| format!("刷新更新包失败：{e}"))?;
        Ok(())
    }
    .await;
    drop(part_file);

    if let Err(err) = stream_res {
        let _ = fs::remove_file(&part_path);
        return Err(err);
    }

    let actual_hash = hex_lower(&hasher.finalize());
    let size_mismatch = expected_bytes
        .filter(|&b| b > 0)
        .is_some_and(|exp| total != exp);
    if size_mismatch || actual_hash != expected_hash {
        let _ = fs::remove_file(&part_path);
        return Err(
            "更新包校验失败：大小或 SHA-256 与发布清单不一致，已丢弃下载文件。".to_string(),
        );
    }

    if let Err(err) = replace_file(&part_path, dest_path) {
        let _ = fs::remove_file(&part_path);
        return Err(format!("提交更新包失败：{err}"));
    }

    Ok(UpdateDownloadResult {
        path: dest_path.to_string_lossy().to_string(),
        sha256: actual_hash,
        bytes: total,
        version: version.to_string(),
        file_name: file_name.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn serve_bytes(payload: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let _ = socket.read(&mut buf).await;
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&payload).await;
                let _ = socket.shutdown().await;
            }
        });
        format!("http://127.0.0.1:{}/SciArk-1.0.0-win-x64.zip", addr.port())
    }

    #[test]
    fn validates_repo_urls_names_and_hashes() {
        assert!(validate_github_repo(DEFAULT_GITHUB_REPO).is_ok());
        assert!(validate_github_repo("").is_ok());
        assert!(validate_github_repo("bad/repo/extra").is_err());
        assert!(validate_github_repo(".hidden/repo").is_err());

        assert!(is_allowed_download_url("https://github.com/a/b/c.zip"));
        assert!(is_allowed_download_url("http://127.0.0.1:8080/a.zip"));
        assert!(is_allowed_download_url("http://localhost:8080/a.zip"));
        assert!(!is_allowed_download_url("http://example.com/a.zip"));
        assert!(!is_allowed_download_url("https://u:p@github.com/a.zip"));

        assert!(validate_asset_file_name("SciArk-1.0.0-win-x64.zip", "windows").is_ok());
        assert!(validate_asset_file_name("../evil.zip", "windows").is_err());
        assert!(validate_asset_file_name("SciArk.exe", "windows").is_err());
        assert_eq!(safe_version_directory("../1.0.0 beta"), "_1.0.0_beta");
        assert!(normalize_sha256(&"A".repeat(64)).is_some());
        assert!(normalize_sha256("short").is_none());
    }

    #[tokio::test]
    async fn downloads_verifies_and_cleans_part_on_mismatch() {
        let tmp = TempDir::new("update-dl");
        let payload = b"fake-zip-bytes-for-test".to_vec();
        let good_sha = hex_lower(&Sha256::digest(&payload));

        // Success
        let url_ok = serve_bytes(payload.clone()).await;
        let dest_ok = tmp.path().join("ok.zip");
        let res = download_and_verify(
            &url_ok,
            &dest_ok,
            &good_sha,
            Some(payload.len() as u64),
            1024 * 1024,
            "1.0.0",
            "ok.zip",
        )
        .await
        .expect("download ok");
        assert_eq!(res.sha256, good_sha);
        assert_eq!(fs::read(&dest_ok).unwrap(), payload);

        // SHA-256 mismatch cleans up .part
        let url_bad_sha = serve_bytes(payload.clone()).await;
        let dest_bad_sha = tmp.path().join("bad-sha.zip");
        let err = download_and_verify(
            &url_bad_sha,
            &dest_bad_sha,
            &"0".repeat(64),
            Some(payload.len() as u64),
            1024 * 1024,
            "1.0.0",
            "bad-sha.zip",
        )
        .await
        .unwrap_err();
        assert!(err.contains("校验失败"));
        assert!(!dest_bad_sha.exists());
        assert!(!tmp.path().join("bad-sha.zip.part").exists());

        // Size mismatch cleans up .part
        let url_bad_len = serve_bytes(payload.clone()).await;
        let dest_bad_len = tmp.path().join("bad-len.zip");
        let err_len = download_and_verify(
            &url_bad_len,
            &dest_bad_len,
            &good_sha,
            Some(999),
            1024 * 1024,
            "1.0.0",
            "bad-len.zip",
        )
        .await
        .unwrap_err();
        assert!(err_len.contains("校验失败"));
        assert!(!dest_bad_len.exists());
        assert!(!tmp.path().join("bad-len.zip.part").exists());
    }
}

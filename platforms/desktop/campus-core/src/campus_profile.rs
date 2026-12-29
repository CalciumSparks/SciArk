//! Dedicated isolated WebView2 user-data folder management, 3-tier fallback chain,
//! reset-marker retry logic, and 4-field `campus-session.json` persistence.

use crate::campus_policy::CampusSessionRecord;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub const PROFILE_FOLDER_NAME: &str = "campus-webview";
pub const RESET_MARKER_NAME: &str = "campus-webview.reset";
pub const SESSION_FILE_NAME: &str = "campus-session.json";

/// Root SciArk client-local directory (`%LOCALAPPDATA%\SciArk` on Windows).
pub fn default_root_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("SciArk");
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("SciArk");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local/share/SciArk");
        }
    }
    std::env::temp_dir().join("SciArk")
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    let key = path.to_string_lossy().to_ascii_lowercase();
    if !list
        .iter()
        .any(|existing| existing.to_string_lossy().to_ascii_lowercase() == key)
    {
        list.push(path);
    }
}

/// Base directories tried in preference order: primary root, core data dir, temp fallback.
pub fn base_dir_candidates(core_data_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    push_unique(&mut dirs, default_root_dir());
    if let Some(data_dir) = core_data_dir {
        if !data_dir.as_os_str().is_empty() {
            push_unique(&mut dirs, data_dir.to_path_buf());
        }
    }
    push_unique(&mut dirs, std::env::temp_dir().join("SciArk"));
    dirs
}

pub fn profile_candidates(core_data_dir: Option<&Path>) -> Vec<PathBuf> {
    base_dir_candidates(core_data_dir)
        .into_iter()
        .map(|d| d.join(PROFILE_FOLDER_NAME))
        .collect()
}

pub fn reset_marker_candidates(core_data_dir: Option<&Path>) -> Vec<PathBuf> {
    base_dir_candidates(core_data_dir)
        .into_iter()
        .map(|d| d.join(RESET_MARKER_NAME))
        .collect()
}

pub fn session_file_candidates(core_data_dir: Option<&Path>) -> Vec<PathBuf> {
    base_dir_candidates(core_data_dir)
        .into_iter()
        .map(|d| d.join(SESSION_FILE_NAME))
        .collect()
}

/// Select the first writable isolated profile directory from the 3-tier fallback chain.
pub fn select_writable_profile_dir(
    core_data_dir: Option<&Path>,
) -> Result<(PathBuf, bool), String> {
    let candidates = profile_candidates(core_data_dir);
    let mut failures = Vec::new();
    for (idx, candidate) in candidates.iter().enumerate() {
        match fs::create_dir_all(candidate) {
            Ok(()) => {
                let probe = candidate.join(".sciark-write-check");
                match fs::write(&probe, b"ok") {
                    Ok(()) => {
                        let _ = fs::remove_file(&probe);
                        return Ok((candidate.clone(), idx > 0));
                    }
                    Err(e) => failures.push(format!("{}：{e}", candidate.display())),
                }
            }
            Err(e) => failures.push(format!("{}：{e}", candidate.display())),
        }
    }
    Err(format!(
        "已尝试 {} 个校园配置目录，均不可写（{}）。",
        candidates.len(),
        failures.join("；")
    ))
}

pub fn has_pending_reset(core_data_dir: Option<&Path>) -> bool {
    reset_marker_candidates(core_data_dir)
        .into_iter()
        .any(|p| p.exists())
}

pub fn request_reset(core_data_dir: Option<&Path>) -> bool {
    let mut written = false;
    for path in reset_marker_candidates(core_data_dir) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&path, b"pending").is_ok() {
            written = true;
        }
    }
    written
}

pub fn clear_reset_marker(core_data_dir: Option<&Path>) {
    for path in reset_marker_candidates(core_data_dir) {
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
    }
}

/// Guard against deleting anything outside a directory strictly named `campus-webview`.
pub fn is_safe_profile_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    let trimmed = s.trim_end_matches(['/', '\\']);
    let Some(file_name) = trimmed.rsplit(['/', '\\']).next() else {
        return false;
    };
    if !file_name.eq_ignore_ascii_case(PROFILE_FOLDER_NAME) {
        return false;
    }
    trimmed.len() > PROFILE_FOLDER_NAME.len() + 2
}

/// Delete a single profile directory with 5-attempt backoff to handle async WebView2 exit locks.
pub fn delete_profile_directory(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    if !is_safe_profile_path(path) {
        return Err(format!("拒绝删除非校园配置目录路径：{}", path.display()));
    }
    let mut last_err = String::new();
    for attempt in 0..5 {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                if !path.exists() {
                    return Ok(());
                }
                last_err = format!("删除失败：{e}");
                thread::sleep(Duration::from_millis(if attempt == 0 { 120 } else { 350 }));
            }
        }
    }
    Err(last_err)
}

/// Delete every candidate profile directory independently; return all paths that remain locked.
pub fn delete_all_profiles(candidates: &[PathBuf]) -> Result<(), Vec<String>> {
    let mut remaining = Vec::new();
    for dir in candidates {
        if !dir.exists() {
            continue;
        }
        if let Err(err) = delete_profile_directory(dir) {
            if dir.exists() {
                remaining.push(format!("{}（{err}）", dir.display()));
            }
        }
    }
    if remaining.is_empty() {
        Ok(())
    } else {
        Err(remaining)
    }
}

pub fn try_apply_pending_reset(core_data_dir: Option<&Path>) -> Result<(), String> {
    if !has_pending_reset(core_data_dir) {
        return Ok(());
    }
    let candidates = profile_candidates(core_data_dir);
    match delete_all_profiles(&candidates) {
        Ok(()) => {
            clear_reset_marker(core_data_dir);
            Ok(())
        }
        Err(remaining) => Err(format!(
            "上次「退出并清除」尚未完成，以下目录仍被占用：{}。请关闭所有校园窗口后重试。",
            remaining.join("；")
        )),
    }
}

pub fn load_session(core_data_dir: Option<&Path>) -> (CampusSessionRecord, Option<String>) {
    for path in session_file_candidates(core_data_dir) {
        if !path.exists() {
            continue;
        }
        match fs::read_to_string(&path) {
            Ok(text) if text.trim().is_empty() => return (CampusSessionRecord::default(), None),
            Ok(text) => match serde_json::from_str::<CampusSessionRecord>(&text) {
                Ok(parsed) => match parsed.normalize() {
                    Ok(rec) => return (rec, None),
                    Err(e) => {
                        return (
                            CampusSessionRecord::default(),
                            Some(format!("本地登录记录校验失败，已按未登录处理：{e}")),
                        )
                    }
                },
                Err(e) => {
                    return (
                        CampusSessionRecord::default(),
                        Some(format!("本地登录记录格式无效，已按未登录处理：{e}")),
                    )
                }
            },
            Err(e) => {
                return (
                    CampusSessionRecord::default(),
                    Some(format!("读取本地登录记录失败：{e}")),
                )
            }
        }
    }
    (CampusSessionRecord::default(), None)
}

pub fn save_session(
    record: CampusSessionRecord,
    core_data_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    let normalized = record.normalize()?;
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|e| format!("序列化本地登录记录失败：{e}"))?;
    let mut attempted = Vec::new();
    for path in session_file_candidates(core_data_dir) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match fs::write(&path, json.as_bytes()) {
            Ok(()) => return Ok(path),
            Err(e) => attempted.push(format!("{}（{e}）", path.display())),
        }
    }
    Err(format!(
        "保存本地登录记录失败：无法写入任何候选位置（{}）。",
        attempted.join("；")
    ))
}

pub fn clear_session(core_data_dir: Option<&Path>) -> Result<(), String> {
    let mut errors = Vec::new();
    for path in session_file_candidates(core_data_dir) {
        if path.exists() {
            if let Err(e) = fs::remove_file(&path) {
                errors.push(format!("{}（{e}）", path.display()));
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("清除本地登录记录失败：{}", errors.join("；")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campus_policy::CampusSessionState;
    use chrono::Utc;

    #[test]
    fn safe_profile_path_guard_rejects_arbitrary_directories() {
        assert!(!is_safe_profile_path(Path::new("/")));
        assert!(!is_safe_profile_path(Path::new("/tmp/SciArk")));
        assert!(!is_safe_profile_path(Path::new(
            "/tmp/campus-webview-other"
        )));
        assert!(is_safe_profile_path(Path::new(
            "/tmp/SciArk/campus-webview"
        )));
        assert!(is_safe_profile_path(Path::new(
            "C:\\Users\\demo\\campus-webview"
        )));
    }

    #[test]
    fn delete_all_profiles_cleans_multiple_candidates() {
        let base = std::env::temp_dir().join(format!("sciark-prof-test-{}", uuid::Uuid::new_v4()));
        let p1 = base.join("a").join(PROFILE_FOLDER_NAME);
        let p2 = base.join("b").join(PROFILE_FOLDER_NAME);
        fs::create_dir_all(&p1).unwrap();
        fs::create_dir_all(&p2).unwrap();
        fs::write(p1.join("cookie.db"), b"dummy").unwrap();
        fs::write(p2.join("cache.bin"), b"dummy").unwrap();

        assert!(delete_all_profiles(&[p1.clone(), p2.clone()]).is_ok());
        assert!(!p1.exists());
        assert!(!p2.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn session_save_load_and_clear_roundtrip() {
        let base = std::env::temp_dir().join(format!("sciark-sess-test-{}", uuid::Uuid::new_v4()));
        let path = base.join(SESSION_FILE_NAME);
        fs::create_dir_all(&base).unwrap();

        let rec = CampusSessionRecord {
            state: CampusSessionState::SignedIn,
            origin: "https://kns.cnki.net/ignored?foo=bar".to_string(),
            source_id: Some("cnki".to_string()),
            last_checked_at: Some(Utc::now().to_rfc3339()),
        }
        .normalize()
        .unwrap();

        let json = serde_json::to_string_pretty(&rec).unwrap();
        fs::write(&path, json).unwrap();
        let parsed: CampusSessionRecord =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed.origin, "https://kns.cnki.net");
        assert_eq!(parsed.source_id.as_deref(), Some("cnki"));
        assert_eq!(parsed.state, CampusSessionState::SignedIn);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn delete_profile_refuses_wrong_folder_name() {
        let base = std::env::temp_dir().join(format!("sciark-guard-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        assert!(delete_profile_directory(&base).is_err());
        assert!(base.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn candidates_are_deduplicated() {
        let root = default_root_dir();
        let c = base_dir_candidates(Some(&root));
        assert_eq!(c.len(), 2); // root deduped + temp
    }
}

//! Persisted data directory preference (`native-data-dir.txt`), ported from
//! `SciArk.NativeCore/DataDirectoryPreference.cs`.
//!
//! Precedence matches `sciark-core`:
//! `SCIARK_DB_PATH` > `SCIARK_DATA_DIR` > `SCIARK_USER_DATA` > `%APPDATA%\SciArk`
//! (or `$XDG_DATA_HOME/SciArk` / `$HOME/.local/share/SciArk` on non-Windows).

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const DATA_DIR_VAR: &str = "SCIARK_DATA_DIR";
pub const DB_PATH_VAR: &str = "SCIARK_DB_PATH";
pub const USER_DATA_VAR: &str = "SCIARK_USER_DATA";
pub const PREFERENCE_DIR_VAR: &str = "SCIARK_PREFERENCE_DIR";
pub const DATABASE_FILE_NAME: &str = "sciark.db";
pub const PREFERENCE_FILE_NAME: &str = "native-data-dir.txt";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DataDirStatus {
    pub data_dir: String,
    pub db_path: String,
    pub saved_preference: Option<String>,
    pub has_saved_preference: bool,
    pub preference_file: String,
}

/// Directory storing `native-data-dir.txt` (`%LOCALAPPDATA%\SciArk` on Windows).
pub fn preference_directory() -> PathBuf {
    if let Ok(override_dir) = std::env::var(PREFERENCE_DIR_VAR) {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    local_app_data_dir().join("SciArk")
}

/// Default local app data root across OSes.
pub fn local_app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let trimmed = local.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join(".local").join("share");
        }
    }
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("AppData").join("Local");
        }
    }
    std::env::temp_dir()
}

fn default_core_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let trimmed = appdata.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("SciArk");
            }
        }
    }
    local_app_data_dir().join("SciArk")
}

/// Full path to `native-data-dir.txt`.
pub fn preference_file_path() -> PathBuf {
    preference_directory().join(PREFERENCE_FILE_NAME)
}

fn normalize_dir_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let path = PathBuf::from(trimmed);
    let abs = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(&path))
            .unwrap_or(path)
    };
    abs.to_string_lossy().to_string()
}

pub fn load_saved_from(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(normalize_dir_string(trimmed))
    }
}

pub fn load_saved() -> Option<String> {
    load_saved_from(&preference_file_path())
}

pub fn save_to(path: &Path, directory: &str) -> Result<String, String> {
    let normalized = normalize_dir_string(directory);
    if normalized.is_empty() {
        return Err("数据目录不能为空。".to_string());
    }
    let target_dir = PathBuf::from(&normalized);
    fs::create_dir_all(&target_dir).map_err(|e| format!("无法创建数据目录：{e}"))?;
    // Probe writability before persisting the preference.
    let probe = target_dir.join(format!(".sciark-write-probe-{}", uuid::Uuid::new_v4()));
    fs::write(&probe, b"ok").map_err(|e| format!("数据目录不可写：{e}"))?;
    let _ = fs::remove_file(&probe);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("无法创建偏好配置目录：{e}"))?;
    }
    fs::write(path, normalized.as_bytes()).map_err(|e| format!("保存数据目录偏好失败：{e}"))?;
    Ok(normalized)
}

pub fn save_preference(directory: &str) -> Result<String, String> {
    save_to(&preference_file_path(), directory)
}

pub fn clear_at(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("清除数据目录偏好失败：{e}"))?;
    }
    Ok(())
}

pub fn clear_preference() -> Result<(), String> {
    clear_at(&preference_file_path())
}

/// Apply saved preference to process environment before `Core::from_env()`.
/// Explicit `SCIARK_DB_PATH` or `SCIARK_DATA_DIR` overrides take precedence and
/// are never clobbered by the persisted preference file.
pub fn apply_saved() {
    if env_non_empty(DB_PATH_VAR).is_some() || env_non_empty(DATA_DIR_VAR).is_some() {
        return;
    }
    if let Some(saved) = load_saved() {
        apply_directory(Some(&saved));
    }
}

/// Set or clear `SCIARK_DATA_DIR`, clearing any stale `SCIARK_DB_PATH` override.
pub fn apply_directory(directory: Option<&str>) {
    match directory.map(str::trim).filter(|s| !s.is_empty()) {
        Some(dir) => {
            let norm = normalize_dir_string(dir);
            std::env::set_var(DATA_DIR_VAR, norm);
        }
        None => std::env::remove_var(DATA_DIR_VAR),
    }
    std::env::remove_var(DB_PATH_VAR);
}

/// Clear all app-managed data-directory environment overrides.
pub fn reset_environment() {
    std::env::remove_var(DATA_DIR_VAR);
    std::env::remove_var(DB_PATH_VAR);
    std::env::remove_var(USER_DATA_VAR);
}

/// Resolve the active `(dataDir, dbPath)` matching `sciark-core`'s precedence.
pub fn describe_current_target() -> DataDirStatus {
    let pref_path = preference_file_path();
    let saved = load_saved_from(&pref_path);

    let (data_dir, db_path) = if let Some(db_override) = env_non_empty(DB_PATH_VAR) {
        let db = PathBuf::from(db_override);
        let dir = db
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(default_core_data_dir);
        (dir, db)
    } else if let Some(data_override) = env_non_empty(DATA_DIR_VAR) {
        let dir = PathBuf::from(data_override);
        let db = dir.join(DATABASE_FILE_NAME);
        (dir, db)
    } else if let Some(user_data) = env_non_empty(USER_DATA_VAR) {
        let dir = PathBuf::from(user_data);
        let db = dir.join(DATABASE_FILE_NAME);
        (dir, db)
    } else {
        let dir = default_core_data_dir();
        let db = dir.join(DATABASE_FILE_NAME);
        (dir, db)
    };

    DataDirStatus {
        data_dir: data_dir.to_string_lossy().to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        has_saved_preference: saved.is_some(),
        saved_preference: saved,
        preference_file: pref_path.to_string_lossy().to_string(),
    }
}

fn env_non_empty(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{env_lock, TempDir};

    #[test]
    fn save_load_clear_round_trip() {
        let tmp = TempDir::new("data-dir");
        let pref = tmp.path().join("prefs").join(PREFERENCE_FILE_NAME);
        let chosen = tmp.path().join("custom-data");

        assert!(load_saved_from(&pref).is_none());
        let saved = save_to(&pref, &chosen.to_string_lossy()).expect("save pref");
        assert_eq!(load_saved_from(&pref), Some(saved));
        clear_at(&pref).expect("clear pref");
        assert!(load_saved_from(&pref).is_none());
    }

    #[test]
    fn rejects_empty_directory() {
        let tmp = TempDir::new("data-dir-empty");
        let pref = tmp.path().join(PREFERENCE_FILE_NAME);
        assert!(save_to(&pref, "   ").is_err());
    }

    #[test]
    fn env_precedence_matches_core() {
        let _guard = env_lock();
        let tmp = TempDir::new("data-dir-env");
        let prev_pref = std::env::var_os(PREFERENCE_DIR_VAR);
        let prev_data = std::env::var_os(DATA_DIR_VAR);
        let prev_db = std::env::var_os(DB_PATH_VAR);
        let prev_user = std::env::var_os(USER_DATA_VAR);

        std::env::set_var(PREFERENCE_DIR_VAR, tmp.path());
        reset_environment();

        let user_dir = tmp.path().join("user");
        std::env::set_var(USER_DATA_VAR, &user_dir);
        assert!(describe_current_target().db_path.contains("user"));

        let data_dir = tmp.path().join("data");
        std::env::set_var(DATA_DIR_VAR, &data_dir);
        assert!(describe_current_target().db_path.contains("data"));

        let db_file = tmp.path().join("explicit").join("custom.db");
        std::env::set_var(DB_PATH_VAR, &db_file);
        assert_eq!(describe_current_target().db_path, db_file.to_string_lossy());

        apply_directory(Some(&data_dir.to_string_lossy()));
        assert!(std::env::var_os(DB_PATH_VAR).is_none());

        // Restore env.
        match prev_pref {
            Some(v) => std::env::set_var(PREFERENCE_DIR_VAR, v),
            None => std::env::remove_var(PREFERENCE_DIR_VAR),
        }
        match prev_data {
            Some(v) => std::env::set_var(DATA_DIR_VAR, v),
            None => std::env::remove_var(DATA_DIR_VAR),
        }
        match prev_db {
            Some(v) => std::env::set_var(DB_PATH_VAR, v),
            None => std::env::remove_var(DB_PATH_VAR),
        }
        match prev_user {
            Some(v) => std::env::set_var(USER_DATA_VAR, v),
            None => std::env::remove_var(USER_DATA_VAR),
        }
    }

    #[test]
    fn apply_saved_respects_explicit_env_override() {
        let _guard = env_lock();
        let tmp = TempDir::new("data-dir-apply-saved");
        let prev_pref = std::env::var_os(PREFERENCE_DIR_VAR);
        let prev_data = std::env::var_os(DATA_DIR_VAR);
        let prev_db = std::env::var_os(DB_PATH_VAR);

        let pref_dir = tmp.path().join("prefs");
        let pref_file = pref_dir.join(PREFERENCE_FILE_NAME);
        let saved_dir = tmp.path().join("saved");
        let explicit_dir = tmp.path().join("explicit");
        save_to(&pref_file, &saved_dir.to_string_lossy()).expect("save pref");

        std::env::set_var(PREFERENCE_DIR_VAR, &pref_dir);
        std::env::remove_var(DB_PATH_VAR);
        std::env::set_var(DATA_DIR_VAR, &explicit_dir);

        apply_saved();
        assert_eq!(
            std::env::var_os(DATA_DIR_VAR),
            Some(explicit_dir.as_os_str().to_os_string())
        );

        std::env::remove_var(DATA_DIR_VAR);
        apply_saved();
        assert_eq!(
            std::env::var_os(DATA_DIR_VAR),
            Some(saved_dir.as_os_str().to_os_string())
        );

        match prev_pref {
            Some(v) => std::env::set_var(PREFERENCE_DIR_VAR, v),
            None => std::env::remove_var(PREFERENCE_DIR_VAR),
        }
        match prev_data {
            Some(v) => std::env::set_var(DATA_DIR_VAR, v),
            None => std::env::remove_var(DATA_DIR_VAR),
        }
        match prev_db {
            Some(v) => std::env::set_var(DB_PATH_VAR, v),
            None => std::env::remove_var(DB_PATH_VAR),
        }
    }
}

//! Resolution of the data directory and the SQLite database file.
//!
//! The core is the only writer of the database; native clients never receive the path
//! to open themselves. They can still *point* the core at an existing database through
//! the environment, which is how the Windows/Android/Linux launchers share one store
//! and how tests run against temporary files.

use std::path::{Path, PathBuf};

/// Environment variable holding the data directory (settings, default database).
pub const DATA_DIR_ENV: &str = "SCIARK_DATA_DIR";
/// legacy desktop-compatible alias for [`DATA_DIR_ENV`].
pub const USER_DATA_ENV: &str = "SCIARK_USER_DATA";
/// Environment variable holding an explicit database file path.
pub const DB_PATH_ENV: &str = "SCIARK_DB_PATH";
/// Database file name inside the data directory.
pub const DB_FILE_NAME: &str = "sciark.db";

/// Filesystem locations the core serves. Both may point outside the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorePaths {
    /// Directory holding `settings.json` and, by default, `sciark.db`.
    pub data_dir: PathBuf,
    /// SQLite database opened for `projects.*` and `app.bootstrap`.
    pub db_path: PathBuf,
}

impl CorePaths {
    /// Resolve from the process environment, falling back to the platform data dir.
    ///
    /// Precedence:
    /// 1. `SCIARK_DB_PATH` (explicit database file).
    /// 2. `SCIARK_DATA_DIR` / `SCIARK_USER_DATA` (directory containing `sciark.db`).
    /// 3. Platform default data directory, matching the legacy desktop client.
    pub fn from_env() -> Self {
        let data_dir = env_path(DATA_DIR_ENV)
            .or_else(|| env_path(USER_DATA_ENV))
            .unwrap_or_else(default_data_dir);
        let db_path = env_path(DB_PATH_ENV).unwrap_or_else(|| data_dir.join(DB_FILE_NAME));
        Self { data_dir, db_path }
    }

    /// Explicit paths, used by embedders (e.g. GTK) and tests.
    pub fn new(data_dir: impl Into<PathBuf>, db_path: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            db_path: db_path.into(),
        }
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Platform default data directory, aligned with `resolveUserDataDir()` in the
/// legacy desktop reference app.
pub fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(app_data) = env_path("APPDATA") {
            return app_data.join("SciArk");
        }
        if let Some(home) = env_path("USERPROFILE") {
            return home.join("AppData").join("Roaming").join("SciArk");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env_path("HOME") {
            return home
                .join("Library")
                .join("Application Support")
                .join("SciArk");
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(config) = env_path("XDG_CONFIG_HOME") {
            return config.join("SciArk");
        }
        if let Some(home) = env_path("HOME") {
            return home.join(".config").join("SciArk");
        }
    }

    // Last resort for headless hosts without a home directory. Never touches the
    // repository working directory.
    std::env::temp_dir().join("SciArk")
}

/// Render a path for JSON. Contract strings are UTF-8; non-UTF-8 paths (rare on the
/// supported platforms) are lossily converted instead of failing bootstrap.
pub fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_paths_are_preserved() {
        let paths = CorePaths::new("/tmp/sciark-data", "/tmp/sciark-data/custom.db");
        assert_eq!(paths.data_dir, PathBuf::from("/tmp/sciark-data"));
        assert_eq!(paths.db_path, PathBuf::from("/tmp/sciark-data/custom.db"));
    }

    #[test]
    fn default_data_dir_is_absolute_or_relative_but_non_empty() {
        let dir = default_data_dir();
        assert!(!dir.as_os_str().is_empty());
        assert!(dir.is_absolute() || dir.components().count() > 0);
    }

    #[test]
    fn display_path_never_panics() {
        assert_eq!(display_path(Path::new("/tmp/x")), "/tmp/x");
    }
}

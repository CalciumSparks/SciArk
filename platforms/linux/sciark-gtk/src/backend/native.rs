//! Native backend: the shared `sciark-core` crate linked as a path dependency.
//!
//! This is a thin adapter, deliberately free of business logic: the core owns the
//! JSON method table, SQLite store and migrations. The GTK layer only translates
//! *bytes in → bytes out* and lets [`crate::backend::CoreClient`] decode envelopes.
use sciark_core::Core;

use crate::backend::{CoreError, Transport};

/// Transport over the shared core dispatcher.
pub struct NativeTransport {
    core: Core,
}

impl NativeTransport {
    /// Resolve the database from `SCIARK_DB_PATH` / `SCIARK_DATA_DIR` /
    /// `SCIARK_USER_DATA`, matching the Windows and Android clients.
    pub fn from_env() -> Self {
        Self { core: Core::from_env() }
    }

    pub fn database_path(&self) -> String {
        self.core.paths().db_path.display().to_string()
    }
}

impl Transport for NativeTransport {
    fn backend_label(&self) -> &'static str {
        "native core"
    }

    fn backend_detail(&self) -> String {
        format!(
            "sciark-core {} · SQLite {}",
            sciark_core::VERSION,
            self.database_path()
        )
    }

    fn invoke(&self, request: &str) -> Result<String, CoreError> {
        let outcome = self.core.dispatch(request);
        match outcome.status {
            // 0: contract-shaped response. 1: malformed envelope, still a JSON
            // response the client can turn into a user-facing error.
            0 | 1 => Ok(outcome.body),
            code => Err(CoreError::Transport(format!(
                "sciark-core 返回状态 {code}：{}",
                outcome.body
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sciark_core::CorePaths;

    use crate::backend::{CoreClient, CreateProjectInput, CONTRACT_VERSION};
    /// 端到端校验：客户端序列化 → core 方法表 → SQLite → 读取。
    #[test]
    fn native_core_round_trips_contract_methods() {
        let dir = std::env::temp_dir().join(format!(
            "sciark-gtk-native-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(NativeTransport { core });

        let version = client.version().expect("core.version");
        assert_eq!(version.contract, CONTRACT_VERSION);

        let bootstrap = client.bootstrap().expect("app.bootstrap");
        assert!(bootstrap.projects.is_empty(), "新建数据库应为空");

        let created = client
            .create_project(&CreateProjectInput {
                title: "GTK 契约冒烟测试".into(),
                field: "测试".into(),
                question: "native core 是否按契约落库？".into(),
                summary: String::new(),
                research_type: "empirical".into(),
                stage: "question".into(),
            })
            .expect("projects.create");
        assert_eq!(created.title, "GTK 契约冒烟测试");
        assert_eq!(created.stage, "question");

        let projects = client.list_projects().expect("projects.list");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].id, created.id);

        let opened = client.open_project(&created.id).expect("projects.open");
        assert_eq!(opened.id, created.id);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

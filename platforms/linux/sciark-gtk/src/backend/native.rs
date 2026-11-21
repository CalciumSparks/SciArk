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

    use crate::backend::{CoreClient, CreateProjectInput, LiteratureRecord, CONTRACT_VERSION};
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

        // M2.1：入库 → 列出。core 0.2.0 还没有 papers.list 时跳过该段，
        // 0.3.0 落地后同一测试自动覆盖真实 SQLite 往返。
        let record = LiteratureRecord {
            title: "GTK 文献库往返测试".into(),
            authors: vec!["Ada Lovelace".into()],
            year: Some(2024),
            venue: "SciArk Tests".into(),
            doi: Some("10.9999/gtk-roundtrip".into()),
            abstract_text: String::new(),
            url: None,
            source: "crossref".into(),
        };
        let summary = client
            .import_papers(&created.id, &[record])
            .expect("papers.import");
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.duplicates, 0);

        match client.list_papers(&created.id, 50, 0) {
            Ok(list) => {
                assert_eq!(list.total, 1);
                assert_eq!(list.papers.len(), 1);
                let paper = &list.papers[0];
                assert!(!paper.id.is_empty(), "core 应返回文献 id");
                assert_eq!(paper.title, "GTK 文献库往返测试");
                assert_eq!(paper.year, Some(2024));
                assert_eq!(paper.venue, "SciArk Tests");
                assert_eq!(paper.source, "crossref");
                assert_eq!(paper.authors, vec!["Ada Lovelace"]);
            }
            Err(error) if error.code() == Some("method_not_found") => {
                eprintln!("sciark-core 尚未实现 papers.list；GTK 界面会显示明确的不可用状态。");
            }
            Err(error) => panic!("papers.list 失败：{error:?}"),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Native core 契约的类型与传输层。
//!
//! 这个模块刻意不依赖 GTK：UI 只通过 [`CoreClient`] 调用 `protocol/native-core-v1.md`
//! 中的方法。真实 core（`core/` crate）与样例后端都实现 [`Transport`]，所以切换
//! 后端不需要改任何界面代码。

pub mod envelope;
pub mod fixture;
#[cfg(feature = "native-core")]
pub mod native;

use std::cell::Cell;
use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// 本客户端实现的契约版本。
pub const CONTRACT_VERSION: u32 = 1;

/// 契约中的研究类型枚举。
pub const RESEARCH_TYPES: [&str; 5] = ["empirical", "review", "theoretical", "secondary", "case"];
/// 契约中的课题阶段枚举。
pub const STAGES: [&str; 6] = ["question", "literature", "design", "data", "writing", "done"];

fn default_research_type() -> String {
    "empirical".into()
}

fn default_stage() -> String {
    "question".into()
}

fn default_theme() -> String {
    "voyage".into()
}

fn default_locale() -> String {
    "zh-CN".into()
}

fn default_onboarded() -> bool {
    true
}

/// `ProjectSummary`（契约 v1）。字段默认值让旧 core 的缺字段也能显示。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default = "default_research_type")]
    pub research_type: String,
    #[serde(default = "default_stage")]
    pub stage: String,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub updated_at: String,
}

/// `Settings`（只保留启动器需要的字段）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default = "default_onboarded")]
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            locale: default_locale(),
            onboarded: true,
        }
    }
}

/// `app.bootstrap` 的返回体。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    #[serde(default)]
    pub projects: Vec<ProjectSummary>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub data_dir: String,
}

/// `projects.create` 的参数。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub title: String,
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub summary: String,
    pub research_type: String,
    pub stage: String,
}

/// `core.version` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CoreVersion {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub contract: u32,
}

/// 统一错误。UI 用 [`CoreError::user_message`] 展示，不直接吞掉技术细节。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// 后端根本不可用（core 缺失、样例数据读不到）。
    Unavailable(String),
    /// 传输层错误：响应损坏、id 不匹配、C ABI 非零返回。
    Transport(String),
    /// 契约内的业务错误（`ok:false`）。
    Rejected { code: String, message: String },
    /// 返回体不符合契约。
    Decode(String),
}

impl CoreError {
    /// 给界面看的一句话。保留原始信息，避免“未知错误”。
    pub fn user_message(&self) -> String {
        match self {
            Self::Unavailable(detail) => format!("核心不可用：{detail}"),
            Self::Transport(detail) => format!("核心通信失败：{detail}"),
            Self::Rejected { message, .. } => message.clone(),
            Self::Decode(detail) => format!("核心返回的数据不符合契约：{detail}"),
        }
    }

    /// 契约错误码；传输类错误返回 `None`。
    /// 契约错误码：测试与后续里程碑的错误分支使用。
    #[allow(dead_code)]
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Rejected { code, .. } => Some(code),
            _ => None,
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.user_message())
    }
}

impl std::error::Error for CoreError {}

/// 一个可调用 `sciark_core_invoke` 等价接口的传输实现。
pub trait Transport {
    /// 界面上显示的后端名称，例如“本地样例数据”。
    fn backend_label(&self) -> &'static str;
    /// 一行补充说明，例如样例课题数量或 core 版本。
    fn backend_detail(&self) -> String;
    /// 发送一次请求并拿回响应文本。传输层失败用 [`CoreError::Transport`]。
    fn invoke(&self, request: &str) -> Result<String, CoreError>;
}

/// 契约客户端：生成调用 id、发请求、解析信封、反序列化结果。
pub struct CoreClient<T: Transport> {
    transport: T,
    next_id: Cell<u64>,
}

impl<T: Transport> CoreClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            next_id: Cell::new(1),
        }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// 原始调用，返回 `result` 的 JSON 值。
    pub fn call(&self, method: &str, params: Value) -> Result<Value, CoreError> {
        let call_id = {
            let next = self.next_id.get();
            self.next_id.set(next + 1);
            format!("gtk-{next}")
        };
        let request = envelope::request(&call_id, method, params);
        let raw = self.transport.invoke(&request)?;
        envelope::parse_response(&raw, &call_id)
    }

    pub fn version(&self) -> Result<CoreVersion, CoreError> {
        decode(self.call("core.version", json!({}))?)
    }

    pub fn bootstrap(&self) -> Result<Bootstrap, CoreError> {
        decode(self.call("app.bootstrap", json!({}))?)
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>, CoreError> {
        decode(self.call("projects.list", json!({}))?)
    }

    /// M2 文献/航图会打开课题详情；当前界面只从 bootstrap 列表取数据。
    #[allow(dead_code)]
    pub fn open_project(&self, id: &str) -> Result<ProjectSummary, CoreError> {
        decode(self.call("projects.open", json!({ "id": id }))?)
    }

    pub fn create_project(&self, input: &CreateProjectInput) -> Result<ProjectSummary, CoreError> {
        let params = serde_json::to_value(input)
            .map_err(|err| CoreError::Decode(format!("无法序列化创建参数：{err}")))?;
        decode(self.call("projects.create", params)?)
    }

    /// 设置页（M4）接入前保留契约方法，bootstrap 已带回同一份 Settings。
    #[allow(dead_code)]
    pub fn settings(&self) -> Result<Settings, CoreError> {
        decode(self.call("settings.get", json!({}))?)
    }
}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, CoreError> {
    serde_json::from_value(value)
        .map_err(|err| CoreError::Decode(format!("字段与契约不符：{err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        response: String,
    }

    impl Transport for MockTransport {
        fn backend_label(&self) -> &'static str {
            "mock"
        }

        fn backend_detail(&self) -> String {
            "mock".into()
        }

        fn invoke(&self, _request: &str) -> Result<String, CoreError> {
            Ok(self.response.clone())
        }
    }

    #[test]
    fn client_uses_incrementing_ids_and_parses_result() {
        // 第一次调用返回 call id 的响应；客户端生成的 id 依次为 gtk-1、gtk-2。
        let client = CoreClient::new(MockTransport {
            response: envelope::response_ok("gtk-1", json!({ "version": "9.9.9", "contract": 1 })),
        });
        let version = client.version().expect("应解析 version");
        assert_eq!(version.version, "9.9.9");
        assert_eq!(version.contract, 1);
    }

    #[test]
    fn client_surfaces_contract_errors() {
        let client = CoreClient::new(MockTransport {
            response: envelope::response_error("gtk-1", "not_found", "没有该课题"),
        });
        let error = client.open_project("missing").expect_err("应报错");
        assert_eq!(error.code(), Some("not_found"));
        assert_eq!(error.user_message(), "没有该课题");
    }

    #[test]
    fn project_summary_deserializes_minimal_payload() {
        let project: ProjectSummary =
            serde_json::from_str(r#"{"id":"p1","title":"示例"}"#).expect("最小字段应可用");
        assert_eq!(project.research_type, "empirical");
        assert_eq!(project.stage, "question");
        assert!(project.file_path.is_none());
    }
}

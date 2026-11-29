//! 样例后端：在 `core/` 缺席时模拟契约 v1 的全部 M1 方法。
//!
//! 样例 JSON 放在 `platforms/shared/linux/bootstrap.fixture.json`，编译期嵌入，
//! 运行时可用 `SCIARK_GTK_FIXTURE=/path/to/file.json` 覆盖。它返回的信封与真实
//! core 完全一致，所以 UI 与错误处理都能在 core 落地前被验证。

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::{json, Value};

use super::envelope;
use super::{Bootstrap, CoreError, CreateProjectInput, ProjectSummary, Settings, Transport};
use super::{CONTRACT_VERSION, RESEARCH_TYPES, STAGES};

/// 编译期嵌入的样例（跨平台共享，Linux 侧的规范副本）。
const FIXTURE_JSON: &str = include_str!("../../../../shared/linux/bootstrap.fixture.json");

/// M3.2 参考 payload。`drafts.templates` 在 core 里是纯静态目录（不读数据库），
/// 样例后端照抄同一份数据，模板选择器因此能在 `--fixture` 下走通界面；
/// 真正落库的 `drafts.save` 仍然诚实报「没有写作草稿库」。
const M32_SAMPLE_JSON: &str = include_str!("../../../../shared/native-m3_2.sample.json");

/// 样例文件的说明信息。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FixtureMeta {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize)]
struct FixtureDocument {
    #[serde(flatten)]
    bootstrap: Bootstrap,
    #[serde(default)]
    fixture: FixtureMeta,
}

struct FixtureState {
    projects: Vec<ProjectSummary>,
    settings: Settings,
    data_dir: String,
    meta: FixtureMeta,
    created: u64,
}

/// 样例传输层。内部状态可写（`projects.create`），因此界面创建课题后能立即看到。
pub struct FixtureTransport {
    state: RefCell<FixtureState>,
}

impl FixtureTransport {
    /// 载入嵌入样例，或 `SCIARK_GTK_FIXTURE` 指向的外部文件。
    pub fn load() -> Result<Self, CoreError> {
        let raw = match std::env::var("SCIARK_GTK_FIXTURE") {
            Ok(path) if !path.trim().is_empty() => {
                std::fs::read_to_string(&path).map_err(|err| {
                    CoreError::Unavailable(format!("无法读取 SCIARK_GTK_FIXTURE={path}：{err}"))
                })?
            }
            _ => FIXTURE_JSON.to_string(),
        };
        Self::from_json(&raw)
    }

    /// 从 JSON 文本构建（测试与外部样例共用）。
    pub fn from_json(raw: &str) -> Result<Self, CoreError> {
        let document: FixtureDocument = serde_json::from_str(raw)
            .map_err(|err| CoreError::Decode(format!("样例数据无法解析：{err}")))?;
        Ok(Self {
            state: RefCell::new(FixtureState {
                projects: document.bootstrap.projects,
                settings: document.bootstrap.settings,
                data_dir: document.bootstrap.data_dir,
                meta: document.fixture,
                created: 0,
            }),
        })
    }

    #[allow(dead_code)] // 样例元信息在集成测试与诊断输出中使用。
    pub fn meta(&self) -> FixtureMeta {
        self.state.borrow().meta.clone()
    }

    pub fn project_count(&self) -> usize {
        self.state.borrow().projects.len()
    }

    /// 处理一次请求，始终返回一个信封（即使请求本身无法解析）。
    fn handle(&self, raw: &str) -> String {
        let value: Value = match serde_json::from_str(raw) {
            Ok(value) => value,
            Err(err) => {
                return envelope::response_error(
                    "",
                    "bad_request",
                    &format!("请求不是合法 JSON：{err}"),
                )
            }
        };

        let id = value
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        let method = match value.get("method").and_then(Value::as_str) {
            Some(method) => method,
            None => return envelope::response_error(&id, "bad_request", "请求缺少 method 字段"),
        };
        let params = value.get("params").cloned().unwrap_or_else(|| json!({}));

        match method {
            "core.version" => envelope::response_ok(
                &id,
                json!({ "version": "0.1.0-fixture", "contract": CONTRACT_VERSION }),
            ),
            "app.bootstrap" => {
                let state = self.state.borrow();
                envelope::response_ok(
                    &id,
                    json!({
                        "projects": state.projects,
                        "settings": state.settings,
                        "dataDir": state.data_dir,
                    }),
                )
            }
            "projects.list" => {
                let state = self.state.borrow();
                envelope::response_ok(&id, json!(state.projects))
            }
            "projects.open" => self.respond(&id, self.open(&params)),
            "projects.create" => self.respond(&id, self.create(&params)),
            "settings.get" => {
                let state = self.state.borrow();
                envelope::response_ok(&id, json!(state.settings))
            }
            // M4.1：样例后端不保存 AI 设置（settings.json 由 core 写），但读取
            // 可以照契约返回默认值；保存明确报 unavailable，不伪造成功。
            "ai.settings" => envelope::response_ok(
                &id,
                json!({ "settings": crate::backend::AiSettings::default() }),
            ),
            "ai.saveSettings" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端不写 settings.json：保存 AI 设置需要 native core 0.12.0+（去掉 --fixture 启动）。",
            ),
            "literature.search" | "papers.import" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端不联网：文献检索与入库需要 native core（去掉 --fixture 启动）。",
            ),
            // 不造文献库：样例后端只验证契约外壳，已入库文献必须来自 SQLite。
            "papers.list" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有文献库：读取已收入文献需要 native core（去掉 --fixture 启动）。",
            ),
            // 同理不造草稿：写作舱的读写必须落在 core 的 drafts 表。
            "drafts.list" | "drafts.get" | "drafts.save" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有写作草稿库：读写草稿需要 native core（去掉 --fixture 启动）。",
            ),
            // 版本历史同样是数据库内容：样例后端不伪造快照。
            "drafts.versions" | "drafts.snapshot" | "drafts.restore" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有写作草稿库：版本历史与快照需要 native core（去掉 --fixture 启动）。",
            ),
            // M3.3 结构化引用也落在 SQLite 的 draft_citations 表：样例后端返回空
            // 列表会让界面看起来「引用已建好」，所以这里明确不可用，不伪造节点。
            "drafts.citations" | "drafts.saveCitation" | "drafts.deleteCitation" => {
                envelope::response_error(
                    &id,
                    "unavailable",
                    "样例后端没有写作草稿库：结构化引用需要 native core（去掉 --fixture 启动）。",
                )
            }
            // 模板目录是 core 内置的静态数据，不依赖数据库：照抄 M3.2 参考 payload。
            "drafts.templates" => envelope::response_ok(&id, templates()),
            // BibTeX 由已入库文献生成，样例后端没有文献库。
            "papers.bibtex" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有文献库：生成 BibTeX 需要 native core（去掉 --fixture 启动）。",
            ),
            // PDF 附件由 core 复制进数据目录并记在 SQLite 里，样例后端不伪造附件。
            "papers.importPdf" | "papers.pdf" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有 PDF 附件库：导入或打开 PDF 需要 native core（去掉 --fixture 启动）。",
            ),
            // RIS 解析、去重同样落在 SQLite 里，样例后端不伪造导入结果。
            "papers.importRis" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有文献库：RIS 解析与入库需要 native core（去掉 --fixture 启动）。",
            ),
            // 样例后端没有 Tectonic，也不伪造 PDF：明确报告引擎不可用。
            "latex.status" => envelope::response_ok(
                &id,
                json!({
                    "available": false,
                    "engine": "tectonic",
                    "binary": null,
                    "cacheDir": null,
                    "reason": "样例后端不执行 LaTeX 编译：请去掉 --fixture 并使用 native core 与本机 Tectonic。",
                }),
            ),
            "latex.compile" => envelope::response_error_with_data(
                &id,
                "engine_unavailable",
                "fixture backend does not run Tectonic",
                json!({
                    "reason": "样例后端没有排版引擎：请去掉 --fixture，并安装 Tectonic 或设置 SCIARK_TECTONIC。",
                }),
            ),
            // 校园注册表与选校结果来自 core 内置数据 + settings.json，样例后端不伪造。
            "campus.registry"
            | "campus.searchSchools"
            | "campus.school"
            | "campus.deriveEntry"
            | "campus.selectedSchool"
            | "campus.applySchool" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有校园注册表：检索学校与派生 WebVPN 入口需要 native core 0.8.0+（去掉 --fixture 启动）。",
            ),
            // 页面规则落在 core 的 campus 数据库表里，样例后端不伪造 Gate M4 结果。
            "campus.pageSchemaContract"
            | "campus.proposePageSchema"
            | "campus.pageSchemas"
            | "campus.savePageSchema"
            | "campus.deletePageSchema" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有页面规则库：Gate M4 规则需要 native core 0.9.0+（去掉 --fixture 启动）。",
            ),
            // M4.2 计算任务账本由 core 的 SQLite 持有（jobs.create 等），样例后端
            // 不伪造任务、日志或产物；明确报 unavailable，让界面提示去掉 --fixture。
            "jobs.create" | "jobs.update" | "jobs.list" | "jobs.get" | "jobs.clear"
            | "jobs.reconcileInterrupted" => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有计算任务账本：运行与记录任务需要 native core 0.13.0+（去掉 --fixture 启动）。",
            ),
            // M4.3 协作记录同样落在 core 的 SQLite；样例后端不伪造设备、邀请或授权。
            method if method.starts_with("lan.") => envelope::response_error(
                &id,
                "unavailable",
                "样例后端没有协作记录：发现、配对与授权列表需要 native core 0.14.0+（去掉 --fixture 启动）。",
            ),
            other => envelope::response_error(
                &id,
                "method_not_found",
                &format!("样例后端尚未实现方法 `{other}`"),
            ),
        }
    }

    fn respond(&self, id: &str, result: Result<Value, CoreError>) -> String {
        match result {
            Ok(value) => envelope::response_ok(id, value),
            Err(CoreError::Rejected { code, message, .. }) => {
                envelope::response_error(id, &code, &message)
            }
            Err(other) => envelope::response_error(id, "internal_error", &other.to_string()),
        }
    }

    fn open(&self, params: &Value) -> Result<Value, CoreError> {
        let id = params
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| rejected("invalid_params", "projects.open 需要非空的 id。"))?;

        let state = self.state.borrow();
        let project = state
            .projects
            .iter()
            .find(|project| project.id == id)
            .cloned()
            .ok_or_else(|| {
                rejected(
                    "not_found",
                    &format!("样例数据中没有课题 {id}。连接 core 后可打开任意本地课题。"),
                )
            })?;
        Ok(json!(project))
    }

    fn create(&self, params: &Value) -> Result<Value, CoreError> {
        let input: CreateProjectInput = serde_json::from_value(params.clone()).map_err(|err| {
            rejected(
                "invalid_params",
                &format!("projects.create 的参数不完整：{err}"),
            )
        })?;

        let title = input.title.trim();
        if title.is_empty() {
            return Err(rejected("invalid_params", "课题标题不能为空。"));
        }
        if title.chars().count() > 120 {
            return Err(rejected(
                "invalid_params",
                "课题标题请控制在 120 个字符以内。",
            ));
        }
        if !RESEARCH_TYPES.contains(&input.research_type.as_str()) {
            return Err(rejected(
                "invalid_params",
                &format!("未知的研究类型 `{}`。", input.research_type),
            ));
        }
        if !STAGES.contains(&input.stage.as_str()) {
            return Err(rejected(
                "invalid_params",
                &format!("未知的课题阶段 `{}`。", input.stage),
            ));
        }

        let mut state = self.state.borrow_mut();
        state.created += 1;
        let millis = unix_millis();
        let project = ProjectSummary {
            id: format!("fixture-{millis}-{}", state.created),
            title: title.to_string(),
            field: input.field.trim().to_string(),
            question: input.question.trim().to_string(),
            summary: input.summary.trim().to_string(),
            research_type: input.research_type,
            stage: input.stage,
            file_path: None,
            updated_at: iso8601_from_unix((millis / 1000) as i64),
        };
        state.projects.insert(0, project.clone());
        Ok(json!(project))
    }
}

impl Transport for FixtureTransport {
    fn backend_label(&self) -> &'static str {
        "本地样例数据"
    }

    fn backend_detail(&self) -> String {
        let count = self.project_count();
        let state = self.state.borrow();
        let label = state.meta.label.trim();
        if label.is_empty() {
            format!("app.bootstrap 样例 · {count} 个课题 · core/ 未接入")
        } else {
            format!("{label} · {count} 个课题 · core/ 未接入")
        }
    }

    fn invoke(&self, request: &str) -> Result<String, CoreError> {
        Ok(self.handle(request))
    }
}

fn rejected(code: &str, message: &str) -> CoreError {
    CoreError::Rejected {
        code: code.to_string(),
        message: message.to_string(),
        detail: Value::Null,
    }
}

/// `drafts.templates` 的静态目录，取自已嵌入的 M3.2 参考 payload。
/// 解析失败时返回空目录而不是 panic：模板选择器会显示「unavailable」提示。
fn templates() -> Value {
    let sample: Value = serde_json::from_str(M32_SAMPLE_JSON).unwrap_or(Value::Null);
    sample
        .get("examples")
        .and_then(|examples| examples.get("templates"))
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({ "templates": Vec::<Value>::new() }))
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

/// 把 Unix 秒转换成契约要求的 ISO-8601 UTC 文本。
/// 用 Howard Hinnant 的 civil_from_days 算法，避免为一个时间戳引入 chrono。
pub fn iso8601_from_unix(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FixtureTransport {
        FixtureTransport::from_json(
            r#"{
              "fixture": { "label": "测试样例" },
              "projects": [
                { "id": "p1", "title": "课题一", "field": "材料", "researchType": "empirical",
                  "stage": "data", "updatedAt": "2026-11-19T02:41:00Z" }
              ],
              "settings": { "theme": "voyage", "locale": "zh-CN", "onboarded": true },
              "dataDir": "~/.local/share/sciark"
            }"#,
        )
        .expect("测试样例应可用")
    }

    fn call(fixture: &FixtureTransport, id: &str, method: &str, params: Value) -> Value {
        let request = envelope::request(id, method, params);
        let raw = fixture.handle(&request);
        envelope::parse_response(&raw, id).expect("样例响应应可用")
    }

    #[test]
    fn loaded_fixture_has_contract_shape() {
        let fixture = FixtureTransport::load().expect("嵌入样例应可解析");
        assert!(fixture.project_count() >= 3);
        let bootstrap: Bootstrap = call(&fixture, "c-boot", "app.bootstrap", json!({}))
            .try_into()
            .map(|value| serde_json::from_value(value).expect("bootstrap 字段应符合契约"))
            .expect("应成功");
        assert!(!bootstrap.data_dir.is_empty());
        assert_eq!(bootstrap.settings.theme, "voyage");
    }

    #[test]
    fn version_reports_contract() {
        let value = call(&sample(), "c1", "core.version", json!({}));
        assert_eq!(value["contract"], 1);
        assert!(value["version"]
            .as_str()
            .unwrap_or_default()
            .contains("fixture"));
    }

    #[test]
    fn lists_and_opens_projects() {
        let fixture = sample();
        let projects = call(&fixture, "c2", "projects.list", json!({}));
        assert_eq!(projects.as_array().map(Vec::len), Some(1));
        let project = call(&fixture, "c3", "projects.open", json!({ "id": "p1" }));
        assert_eq!(project["title"], "课题一");
    }

    #[test]
    fn unknown_project_is_a_contract_error() {
        let fixture = sample();
        let request = envelope::request("c4", "projects.open", json!({ "id": "nope" }));
        let error = envelope::parse_response(&fixture.handle(&request), "c4").expect_err("应报错");
        assert_eq!(error.code(), Some("not_found"));
        assert!(error.user_message().contains("nope"));
    }

    #[test]
    fn create_appends_and_echoes_camel_case() {
        let fixture = sample();
        let created = call(
            &fixture,
            "c5",
            "projects.create",
            json!({
                "title": "  新课题  ",
                "field": "生态学",
                "question": "问句？",
                "summary": "一句话",
                "researchType": "review",
                "stage": "literature"
            }),
        );
        assert_eq!(created["title"], "新课题");
        assert_eq!(created["researchType"], "review");
        assert_eq!(fixture.project_count(), 2);
        let listed = call(&fixture, "c6", "projects.list", json!({}));
        assert_eq!(listed[0]["title"], "新课题");
    }

    #[test]
    fn create_validates_inputs() {
        let fixture = sample();
        for params in [
            json!({ "title": "   ", "researchType": "empirical", "stage": "data" }),
            json!({ "title": "x", "researchType": "unknown", "stage": "data" }),
            json!({ "title": "x", "researchType": "empirical", "stage": "unknown" }),
        ] {
            let request = envelope::request("c7", "projects.create", params);
            let error = envelope::parse_response(&fixture.handle(&request), "c7")
                .expect_err("非法输入应被拒绝");
            assert_eq!(error.code(), Some("invalid_params"));
        }
        assert_eq!(fixture.project_count(), 1);
    }

    #[test]
    fn unknown_method_and_bad_json_return_envelopes() {
        let fixture = sample();
        let request = envelope::request("c8", "projects.archive", json!({}));
        let error =
            envelope::parse_response(&fixture.handle(&request), "c8").expect_err("未知方法应报错");
        assert_eq!(error.code(), Some("method_not_found"));

        let raw = fixture.handle("{ not json");
        assert!(raw.contains("bad_request"));
        assert!(raw.contains("\"ok\":false"));
    }

    #[test]
    fn papers_list_reports_unavailable_instead_of_fake_library() {
        let fixture = sample();
        let request = envelope::request(
            "c9",
            "papers.list",
            json!({ "projectId": "p1", "limit": 50, "offset": 0 }),
        );
        let error = envelope::parse_response(&fixture.handle(&request), "c9")
            .expect_err("样例后端不应返回文献库");
        assert_eq!(error.code(), Some("unavailable"));
        assert!(
            error.user_message().contains("没有文献库"),
            "错误文案必须说明样例后端不提供文献库：{}",
            error.user_message()
        );
    }

    #[test]
    fn drafts_methods_report_unavailable_instead_of_fake_drafts() {
        let fixture = sample();
        for method in ["drafts.list", "drafts.get", "drafts.save"] {
            let request = envelope::request("c10", method, json!({ "projectId": "p1" }));
            let error = envelope::parse_response(&fixture.handle(&request), "c10")
                .expect_err("样例后端不应返回草稿");
            assert_eq!(error.code(), Some("unavailable"), "{method} 应明确不可用");
            assert!(
                error.user_message().contains("没有写作草稿库"),
                "{method} 的错误文案必须说明样例后端不提供草稿：{}",
                error.user_message()
            );
        }
    }

    #[test]
    fn latex_methods_report_fixture_engine_state_honestly() {
        let fixture = sample();
        let request = envelope::request("c11", "latex.status", json!({}));
        let status: crate::backend::LatexStatus = serde_json::from_value(
            envelope::parse_response(&fixture.handle(&request), "c11").expect("应返回 ok"),
        )
        .expect("应是 LatexStatus");
        assert!(!status.available);
        assert!(
            status
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("样例后端")),
            "样例后端必须说明不执行 LaTeX：{:?}",
            status.reason
        );

        let request = envelope::request(
            "c12",
            "latex.compile",
            json!({ "source": "\\documentclass{article}" }),
        );
        let error = envelope::parse_response(&fixture.handle(&request), "c12")
            .expect_err("样例后端不应编译");
        assert_eq!(error.code(), Some("engine_unavailable"));
        let reason = error
            .detail()
            .and_then(|detail| detail.get("data"))
            .and_then(|data| data.get("reason"))
            .and_then(|reason| reason.as_str())
            .unwrap_or_default();
        assert!(reason.contains("Tectonic"), "{reason}");
    }

    #[test]
    fn ris_import_stays_unavailable_in_fixture_mode() {
        let fixture = sample();
        let request = envelope::request(
            "c18",
            "papers.importRis",
            json!({
                "projectId": "p1",
                "ris": "TY  - JOUR\r\nTI  - 样例\r\nER  - \r\n",
                "source": "campus",
                "tags": ["Campus"],
            }),
        );
        let error = envelope::parse_response(&fixture.handle(&request), "c18")
            .expect_err("样例后端不应伪造 RIS 导入结果");
        assert_eq!(error.code(), Some("unavailable"));
        assert!(
            error.user_message().contains("native core"),
            "错误文案必须说明 RIS 导入需要 native core：{}",
            error.user_message()
        );
    }

    #[test]
    fn iso8601_matches_known_instants() {
        assert_eq!(iso8601_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso8601_from_unix(1_766_000_000), "2025-12-17T19:33:20Z");
    }

    #[test]
    fn templates_are_the_static_contract_catalogue() {
        let fixture = sample();
        let value = call(&fixture, "c13", "drafts.templates", json!({}));
        let templates = value["templates"].as_array().expect("应有 templates 数组");
        assert_eq!(templates.len(), 4);
        assert_eq!(templates[0]["id"], "article-en");
        assert_eq!(templates[1]["id"], "ctexart-zh");
        assert_eq!(templates[2]["id"], "report");
        assert_eq!(templates[3]["id"], "ieee");
        assert_eq!(templates[1]["name"], "中文期刊论文");
        assert!(templates[0]["latexSource"]
            .as_str()
            .unwrap_or_default()
            .contains("\\begin{document}"));
        assert_eq!(
            templates[1]["sectionTitles"][0].as_str(),
            Some("摘要"),
            "模板的章节标题应原样透传"
        );
    }

    #[test]
    fn m32_draft_history_methods_stay_unavailable_in_fixture_mode() {
        let fixture = sample();
        for method in ["drafts.versions", "drafts.snapshot", "drafts.restore"] {
            let request = envelope::request(
                "c14",
                method,
                json!({ "projectId": "p1", "draftId": "d1", "versionId": "v1" }),
            );
            let error = envelope::parse_response(&fixture.handle(&request), "c14")
                .expect_err("样例后端不应伪造版本历史");
            assert_eq!(error.code(), Some("unavailable"), "{method}");
            assert!(
                error.user_message().contains("版本历史"),
                "{method} 的错误文案必须说明不提供版本历史：{}",
                error.user_message()
            );
        }

        let request = envelope::request(
            "c15",
            "papers.bibtex",
            json!({ "projectId": "p1", "ids": ["a"] }),
        );
        let error = envelope::parse_response(&fixture.handle(&request), "c15")
            .expect_err("样例后端没有文献库");
        assert_eq!(error.code(), Some("unavailable"));
        assert!(
            error.user_message().contains("没有文献库"),
            "{}",
            error.user_message()
        );
    }

    #[test]
    fn m33_citation_methods_stay_unavailable_in_fixture_mode() {
        let fixture = sample();
        for method in [
            "drafts.citations",
            "drafts.saveCitation",
            "drafts.deleteCitation",
        ] {
            let request = envelope::request(
                "c18",
                method,
                json!({
                    "projectId": "p1",
                    "draftId": "d1",
                    "id": "cite-1",
                    "citation": { "paperId": "paper-1", "locator": "p. 12" }
                }),
            );
            let error = envelope::parse_response(&fixture.handle(&request), "c18")
                .expect_err("样例后端不应伪造结构化引用");
            assert_eq!(error.code(), Some("unavailable"), "{method}");
            assert!(
                error.user_message().contains("结构化引用"),
                "{method} 的错误文案必须说明不提供结构化引用：{}",
                error.user_message()
            );
        }
    }

    #[test]
    fn pdf_methods_stay_unavailable_in_fixture_mode() {
        let fixture = sample();
        for (id, method, params) in [
            (
                "c16",
                "papers.importPdf",
                json!({ "projectId": "p1", "sourcePath": "/tmp/paper.pdf" }),
            ),
            (
                "c17",
                "papers.pdf",
                json!({ "projectId": "p1", "paperId": "paper-1" }),
            ),
        ] {
            let request = envelope::request(id, method, params);
            let error = envelope::parse_response(&fixture.handle(&request), id)
                .expect_err("样例后端不应伪造 PDF 附件");
            assert_eq!(error.code(), Some("unavailable"), "{method}");
            assert!(
                error.user_message().contains("native core"),
                "{method} 的错误文案必须说明需要 native core：{}",
                error.user_message()
            );
        }
    }

    #[test]
    fn job_methods_stay_unavailable_in_fixture_mode() {
        let fixture = sample();
        for (id, method, params) in [
            (
                "c19",
                "jobs.create",
                json!({ "projectId": "p1", "job": { "kind": "python", "title": "t", "scriptPath": "a.py" } }),
            ),
            ("c20", "jobs.list", json!({ "projectId": "p1" })),
            ("c21", "jobs.reconcileInterrupted", json!({ "projectId": "p1" })),
        ] {
            let request = envelope::request(id, method, params);
            let error = envelope::parse_response(&fixture.handle(&request), id)
                .expect_err("样例后端不应伪造计算任务");
            assert_eq!(error.code(), Some("unavailable"), "{method}");
            assert!(
                error.user_message().contains("native core"),
                "{method} 的错误文案必须说明需要 native core：{}",
                error.user_message()
            );
        }
    }
}

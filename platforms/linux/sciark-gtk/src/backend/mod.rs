//! Native core 契约的类型与传输层。
//!
//! 除 M4.1 的 [`ai`] 模块（AI 网络调用需要 glib/gio 类型）外，这个模块刻意不依赖
//! GTK：UI 只通过 [`CoreClient`] 调用 `protocol/native-core-v1.md` 中的方法。真实
//! core（`core/` crate）与样例后端都实现 [`Transport`]，所以切换后端不需要改任何
//! 界面代码。

pub mod ai;
pub mod envelope;
pub mod fixture;
#[cfg(feature = "native-core")]
pub mod native;

use std::cell::Cell;
use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use ai::{AiSettings, AiSettingsResult};

/// 本客户端实现的契约版本。
pub const CONTRACT_VERSION: u32 = 1;

/// 契约中的研究类型枚举。
pub const RESEARCH_TYPES: [&str; 5] = ["empirical", "review", "theoretical", "secondary", "case"];
/// 契约中的课题阶段枚举。
pub const STAGES: [&str; 6] = [
    "question",
    "literature",
    "design",
    "data",
    "writing",
    "done",
];

/// M5.1：`manifestUrl` 的字符上限（与 core `app.saveUpdateSettings` 一致）。
pub const UPDATE_MANIFEST_URL_MAX: usize = 500;
/// M5.1：GTK 客户端固定检查的发布平台。
pub const UPDATE_PLATFORM: &str = "linux";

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

/// M2 文献来源（`literature.sources` 数组的元素）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiteratureSource {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub campus: bool,
    /// 禁用原因；M2 只开放 Crossref / OpenAlex。
    #[serde(default)]
    pub reason: Option<String>,
}

fn default_true() -> bool {
    true
}

impl LiteratureSource {
    /// 界面在 core 不可用时使用的本地兜底来源（与 M2 契约一致）。
    pub fn enabled(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            enabled: true,
            campus: false,
            reason: None,
        }
    }
}

/// `literature.sources` 的返回体。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiteratureSources {
    #[serde(default)]
    pub sources: Vec<LiteratureSource>,
}

/// `literature.campusSources` 的一个入口。`search_url` 只用于在系统浏览器打开；
/// 客户端不接收、不保存账号或 Cookie。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CampusSource {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub search_url: Option<String>,
    #[serde(default)]
    pub manual: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSources {
    #[serde(default)]
    pub sources: Vec<CampusSource>,
}

// ---------------------------------------------------------------------------
// M2.4：校园注册表、选校与派生入口
// ---------------------------------------------------------------------------

/// 与 core 契约一致的十项页面选择器（Gate M4）。
pub const CAMPUS_PAGE_FIELDS: [&str; 10] = [
    "queryInputSelector",
    "submitSelector",
    "itemSelector",
    "titleSelector",
    "linkSelector",
    "authorsSelector",
    "yearSelector",
    "venueSelector",
    "abstractSelector",
    "nextPageSelector",
];

/// `campus.pageSchemaContract.generatedBy` 允许的三个来源。
pub const CAMPUS_PAGE_GENERATED_BY: [&str; 3] = ["heuristic", "ai", "user"];

/// core 会把选择器裁剪到 400 个字符；客户端保存前保持同一上限。
pub const CAMPUS_PAGE_MAX_SELECTOR: usize = 400;

/// `campus.searchSchools` 结果中的一所学校。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CampusSchoolSummary {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub vpn_host: String,
    /// 人类可读的 WebVPN 产品名，例如“网瑞达 WebVPN (wengine)”。
    #[serde(default)]
    pub vpn_product: String,
    #[serde(default)]
    pub carsi_idp: String,
    #[serde(default)]
    pub entry_count: u64,
    /// `webvpn` / `carsi` / `portal` / `none`。
    #[serde(default)]
    pub access: String,
}

impl CampusSchoolSummary {
    /// 学校结果行的中文认证方式。
    pub fn access_label(&self) -> &'static str {
        access_label(&self.access)
    }
}

/// `campus.searchSchools` 的返回体。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSchoolSearch {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub schools: Vec<CampusSchoolSummary>,
}

/// 已保存的学校选择（`campus.selectedSchool` / `campus.applySchool`）。
///
/// 它与 legacy desktop 的 `CampusSchoolSelection` 完全同形，core 存在
/// `settings.json` 的 `campus.school` 下。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CampusSchoolSelection {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub vpn_host: String,
    #[serde(default)]
    pub vpn_type: String,
    #[serde(default)]
    pub vpn_login: String,
    #[serde(default)]
    pub carsi_idp: String,
    /// `campus-db-1` .. `campus-db-30` 加 `cnki` / `wanfang` / `scholar`。
    #[serde(default)]
    pub templates: std::collections::BTreeMap<String, String>,
    /// 学校已验证的平台入口（platform id -> URL）。
    #[serde(default)]
    pub entries: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub derived_at: String,
}

impl CampusSchoolSelection {
    /// 已派生的入口数量；没有 WebVPN 主机的学校为 0。
    pub fn derived_count(&self) -> usize {
        self.templates.len()
    }

    /// 从该校模板里取一个入口的派生 URL；没有选中学校或该校无 WebVPN 时返回 `None`。
    pub fn template(&self, id: &str) -> Option<&str> {
        self.templates
            .get(id)
            .map(String::as_str)
            .filter(|url| !url.trim().is_empty())
    }
}

/// `campus.selectedSchool` 的返回体：未选校时 `school` 为 `null`。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSelectedSchool {
    #[serde(default)]
    pub school: Option<CampusSchoolSelection>,
}

/// `campus.applySchool` 的返回体。客户端只消费 `school`，`settings` 仍由
/// `app.bootstrap` / `settings.get` 提供，避免在两个地方维护 Settings 解析。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusApplySchool {
    #[serde(default)]
    pub school: Option<CampusSchoolSelection>,
}

pub fn access_label(access: &str) -> &'static str {
    match access {
        "webvpn" => "WebVPN",
        "carsi" => "CARSI",
        "portal" => "门户",
        "none" => "无认证",
        _ => "未知",
    }
}

// ---------------------------------------------------------------------------
// M2.5：Gate M4 页面提取规则
// ---------------------------------------------------------------------------

/// 一条校园结果页的提取规则（`campus.pageSchemas` 的元素）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CampusPageSchema {
    /// 空 id 表示由 core 生成 UUID；同一 id 重复保存是 upsert。
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub school: String,
    /// `campus-db-N` 或 `cnki` / `wanfang` / `scholar`。
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub platform_id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub query_input_selector: String,
    #[serde(default)]
    pub submit_selector: String,
    #[serde(default)]
    pub item_selector: String,
    #[serde(default)]
    pub title_selector: String,
    #[serde(default)]
    pub link_selector: String,
    #[serde(default)]
    pub authors_selector: String,
    #[serde(default)]
    pub year_selector: String,
    #[serde(default)]
    pub venue_selector: String,
    #[serde(default)]
    pub abstract_selector: String,
    #[serde(default)]
    pub next_page_selector: String,
    /// `heuristic` / `ai` / `user`。
    #[serde(default)]
    pub generated_by: String,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub ai_model: String,
    #[serde(default)]
    pub captured_at: String,
    #[serde(default)]
    pub notes: String,
}

/// `campus.pageSchemas` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusPageSchemas {
    #[serde(default)]
    pub schemas: Vec<CampusPageSchema>,
}

/// `campus.savePageSchema` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusPageSaveResult {
    #[serde(default)]
    pub schema: Option<CampusPageSchema>,
    #[serde(default)]
    pub schemas: Vec<CampusPageSchema>,
}

/// `campus.deletePageSchema` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusPageDeleteResult {
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub schemas: Vec<CampusPageSchema>,
}

/// `campus.proposePageSchema` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusPageProposal {
    #[serde(default)]
    pub schema: Option<CampusPageSchema>,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub notes: String,
}

/// 解析并校验一份手工编辑/导入的页面规则 JSON。
///
/// 校验与 core 的保存规则一致：十项选择器必须存在且为字符串，item/title/link
/// 不能为空；`generatedBy` 必须是契约允许的值；`confidence` 必须是 0.0–1.0 的
/// 有限数字；`url` 不能为空。选择器会像 core 一样裁剪到 400 个字符。
pub fn parse_campus_page_schema(raw: &str) -> Result<CampusPageSchema, Vec<String>> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|error| vec![format!("JSON 解析失败：{error}")])?;
    let Some(object) = value.as_object() else {
        return Err(vec!["规则必须是一个 JSON 对象。".into()]);
    };
    let mut errors = Vec::new();
    let schema = CampusPageSchema {
        id: take_schema_string(object, "id", false, &mut errors),
        school: take_schema_string(object, "school", false, &mut errors),
        source: take_schema_string(object, "source", false, &mut errors),
        platform_id: take_schema_string(object, "platformId", false, &mut errors),
        url: take_schema_string(object, "url", true, &mut errors),
        title: take_schema_string(object, "title", false, &mut errors),
        query_input_selector: take_schema_selector(object, "queryInputSelector", &mut errors),
        submit_selector: take_schema_selector(object, "submitSelector", &mut errors),
        item_selector: take_schema_selector(object, "itemSelector", &mut errors),
        title_selector: take_schema_selector(object, "titleSelector", &mut errors),
        link_selector: take_schema_selector(object, "linkSelector", &mut errors),
        authors_selector: take_schema_selector(object, "authorsSelector", &mut errors),
        year_selector: take_schema_selector(object, "yearSelector", &mut errors),
        venue_selector: take_schema_selector(object, "venueSelector", &mut errors),
        abstract_selector: take_schema_selector(object, "abstractSelector", &mut errors),
        next_page_selector: take_schema_selector(object, "nextPageSelector", &mut errors),
        generated_by: take_schema_string(object, "generatedBy", true, &mut errors),
        confidence: 0.0,
        ai_model: take_schema_string(object, "aiModel", false, &mut errors),
        captured_at: take_schema_string(object, "capturedAt", false, &mut errors),
        notes: take_schema_string(object, "notes", false, &mut errors),
    };

    if schema.url.is_empty() {
        errors.push("url 不能为空：规则要绑定到一个校园结果页。".into());
    }
    if !CAMPUS_PAGE_GENERATED_BY.contains(&schema.generated_by.as_str()) {
        errors.push(format!(
            "generatedBy 必须是 {} 之一，收到“{}”。",
            CAMPUS_PAGE_GENERATED_BY.join(" / "),
            schema.generated_by
        ));
    }
    let confidence = match object.get("confidence") {
        Some(value) => match value.as_f64() {
            Some(number) if number.is_finite() && (0.0..=1.0).contains(&number) => Some(number),
            Some(number) => {
                errors.push(format!("confidence 必须在 0.0–1.0 之间，收到 {number}。"));
                None
            }
            None => {
                errors.push("confidence 必须是数字。".into());
                None
            }
        },
        None => {
            errors.push("缺少字段 confidence。".into());
            None
        }
    };
    for (label, value) in [
        ("itemSelector", schema.item_selector.as_str()),
        ("titleSelector", schema.title_selector.as_str()),
        ("linkSelector", schema.link_selector.as_str()),
    ] {
        if value.is_empty() {
            errors.push(format!(
                "{label} 不能为空：结果列表、标题和链接是提取的最少字段。"
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(CampusPageSchema {
        confidence: confidence.unwrap_or(0.0),
        ..schema
    })
}

fn take_schema_string(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    required: bool,
    errors: &mut Vec<String>,
) -> String {
    match object.get(key) {
        Some(serde_json::Value::String(value)) => value.trim().to_string(),
        Some(_) => {
            errors.push(format!("字段 {key} 必须是字符串。"));
            String::new()
        }
        None if required => {
            errors.push(format!("缺少字段 {key}。"));
            String::new()
        }
        None => String::new(),
    }
}

fn take_schema_selector(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    errors: &mut Vec<String>,
) -> String {
    let value = take_schema_string(object, key, true, errors);
    value.chars().take(CAMPUS_PAGE_MAX_SELECTOR).collect()
}

/// 单个来源的检索状态（`literature.search` 的 `reports`）。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceReport {
    #[serde(default)]
    pub source: String,
    /// `ok` / `empty` / `error`。
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub ms: u64,
    /// 仅 error/warning 时出现。
    #[serde(default)]
    pub message: Option<String>,
}

/// 归一化后的文献记录（`literature.search.results` 的元素）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LiteratureRecord {
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_authors")]
    pub authors: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_year")]
    pub year: Option<i32>,
    #[serde(default)]
    pub venue: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub doi: Option<String>,
    /// JSON 字段名是 `abstract`（Rust 关键字冲突）。
    #[serde(rename = "abstract", default)]
    pub abstract_text: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub url: Option<String>,
    #[serde(default)]
    pub source: String,
}

impl LiteratureRecord {
    /// 引入库时只带 core 接受的字段；空值省略，避免把 null 写进请求。
    pub fn compact_json(&self) -> Value {
        let mut value = serde_json::Map::new();
        value.insert("title".into(), json!(self.title));
        if !self.authors.is_empty() {
            value.insert("authors".into(), json!(self.authors));
        }
        if let Some(year) = self.year {
            value.insert("year".into(), json!(year));
        }
        if !self.venue.trim().is_empty() {
            value.insert("venue".into(), json!(self.venue));
        }
        if let Some(doi) = self.doi.as_deref().filter(|doi| !doi.trim().is_empty()) {
            value.insert("doi".into(), json!(doi));
        }
        if !self.abstract_text.trim().is_empty() {
            value.insert("abstract".into(), json!(self.abstract_text));
        }
        if let Some(url) = self.url.as_deref().filter(|url| !url.trim().is_empty()) {
            value.insert("url".into(), json!(url));
        }
        if !self.source.trim().is_empty() {
            value.insert("source".into(), json!(self.source));
        }
        Value::Object(value)
    }
}

/// `literature.search` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiteratureSearch {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub results: Vec<LiteratureRecord>,
    #[serde(default)]
    pub reports: Vec<SourceReport>,
    #[serde(default)]
    pub total_before_dedupe: u64,
    #[serde(default)]
    pub duplicates_removed: u64,
}

/// `papers.import` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    #[serde(default)]
    pub imported: u64,
    #[serde(default)]
    pub duplicates: u64,
}

/// `papers.importRis` 的返回体（契约 v1，core 0.7.0 起）。
///
/// 与 `papers.import` 形状相同：`imported` 是新增条数，`duplicates` 是按 DOI 或
/// 标题命中已有记录的条数。core 负责解析 RIS、去重与写入；客户端只把文件文本转交。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RisImport {
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub imported: u64,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub duplicates: u64,
}

/// `papers.list` 中一篇已入库文献（契约 v1，core 0.3.0 起）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredPaper {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_authors")]
    pub authors: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_year")]
    pub year: Option<i32>,
    #[serde(default)]
    pub venue: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub doi: Option<String>,
    /// JSON 字段名是 `abstract`（Rust 关键字冲突）。
    #[serde(rename = "abstract", default)]
    pub abstract_text: String,
    #[serde(default)]
    pub source: String,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub citation_count: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub added_at: String,
    /// M2.2：是否已绑定 PDF 附件（core 0.6.0 起；旧 core 不返回该字段时为 false）。
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub has_pdf: bool,
    /// M2.2：PDF 字节数；没有附件时为 `None`。
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_u64"
    )]
    pub pdf_size: Option<u64>,
}

/// `papers.list` 的返回体：`total` 是课题库总数，`papers` 是当前分页。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PaperList {
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub total: u64,
    #[serde(default)]
    pub papers: Vec<StoredPaper>,
}

/// `papers.importPdf` 的返回体（契约 v1，core 0.6.0 起）。
///
/// `duplicate:true` 表示库里已有同一篇文献，core 把 PDF 挂到已有记录上而不是新建；
/// 两种情况都会返回可用的 `paperId` 与 `hasPdf/pdfSize`。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PdfImport {
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub has_pdf: bool,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub pdf_size: u64,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub duplicate: bool,
}

/// `papers.pdf` 的返回体：core 把附件路径交给客户端自己去打开。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PdfFile {
    #[serde(default)]
    pub path: String,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub size: u64,
    #[serde(default)]
    pub file_name: String,
}

/// `drafts.list` 中的草稿摘要（契约 v1，core 0.4.0 起）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub template_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub word_count: u64,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub section_count: u64,
}

/// 草稿里的一个章节。`wordCount` 是 core 的可选统计值，客户端不把它当作必填。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftSection {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_u64"
    )]
    pub word_count: Option<u64>,
}

impl DraftSection {
    /// 保存时只提交契约字段；标题为空时给一个可读的兜底，避免 core 拒绝空标题。
    pub fn new(key: &str, title: &str, content: &str) -> Self {
        Self {
            key: key.to_string(),
            title: title.to_string(),
            content: content.to_string(),
            word_count: None,
        }
    }
}

/// `drafts.get` / `drafts.save` 返回的完整草稿。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub sections: Vec<DraftSection>,
    #[serde(default)]
    pub latex_source: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub template_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    /// 契约的完整草稿形状不强制携带 `wordCount`；有则直接展示 core 口径，
    /// 没有时界面用本地 CJK 统计并在保存后重新读取 core 的值。
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_u64"
    )]
    pub word_count: Option<u64>,
}

/// `drafts.save` 的参数里嵌套的草稿。`id` 缺省表示新建，`templateId` 按需携带。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftSaveInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub sections: Vec<DraftSection>,
    #[serde(default)]
    pub latex_source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
}

impl DraftSaveInput {
    /// 从当前编辑中的草稿构造保存请求：标题为空时回退到「未命名草稿」。
    pub fn from_draft(
        draft: &Draft,
        title: &str,
        sections: Vec<DraftSection>,
        latex_source: &str,
    ) -> Self {
        let title = title.trim();
        Self {
            id: Some(draft.id.clone()).filter(|id| !id.trim().is_empty()),
            title: if title.is_empty() {
                "未命名草稿".to_string()
            } else {
                title.to_string()
            },
            sections,
            latex_source: latex_source.to_string(),
            template_id: draft.template_id.clone(),
        }
    }
}

/// `drafts.list` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftList {
    #[serde(default)]
    pub drafts: Vec<DraftSummary>,
}

/// `drafts.templates` 中的一个空白模板（M3.2，契约 v1）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftTemplate {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub latex_source: String,
    #[serde(default)]
    pub section_titles: Vec<String>,
}

/// `drafts.templates` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftTemplateList {
    #[serde(default)]
    pub templates: Vec<DraftTemplate>,
}

/// `drafts.versions` 中一条版本历史（M3.2，契约 v1）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftVersionSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub word_count: u64,
    #[serde(default)]
    pub created_at: String,
}

/// `drafts.versions` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftVersionList {
    #[serde(default)]
    pub versions: Vec<DraftVersionSummary>,
}

/// `drafts.snapshot` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftSnapshot {
    #[serde(default)]
    pub version: DraftVersionSummary,
}

/// `drafts.restore` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DraftRestore {
    #[serde(default)]
    pub draft: Draft,
}

/// M9：一条段落级诊断（`editor.diagnostics`）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorDiagnostic {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub hint: String,
}

/// M9：一段的诊断结果。`blockIndex` 是该段落在章节里的 0 基序号。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorParagraph {
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub block_index: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub chars: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub sentence_count: u32,
    #[serde(default)]
    pub excerpt: String,
    #[serde(default)]
    pub diagnostics: Vec<EditorDiagnostic>,
}

/// `editor.diagnostics` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorDiagnosticsResult {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub section_key: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub paragraph_count: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub flagged_count: u32,
    #[serde(default)]
    pub paragraphs: Vec<EditorParagraph>,
}

/// M9：账本里的一条建议。`status` 是 pending / accepted / rejected / stale。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorSuggestion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub section_key: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub block_index: u32,
    #[serde(default)]
    pub base_hash: String,
    #[serde(default)]
    pub original_text: String,
    #[serde(default)]
    pub proposed_text: String,
    #[serde(default)]
    pub rationale: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default, deserialize_with = "deserialize_optional_string")]
    pub decided_at: Option<String>,
}

/// `editor.listSuggestions` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorSuggestionList {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub total: u32,
    #[serde(default)]
    pub suggestions: Vec<EditorSuggestion>,
}

/// `editor.suggest` 的返回体。`created` 是新写入的建议数，`skipped` 是重复跳过数。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorSuggestResult {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub section_key: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub created: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub skipped: u32,
    #[serde(default)]
    pub suggestions: Vec<EditorSuggestion>,
}

/// `editor.decide` 的返回体。`applied=false` 时草稿没有被改动（拒绝或原文已变）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorDecideResult {
    #[serde(default)]
    pub suggestion: EditorSuggestion,
    #[serde(default)]
    pub applied: bool,
    #[serde(default)]
    pub draft: Option<Value>,
}

/// `editor.provenance` 的溯源计数。core 只回四项；`paragraphs/untracked`
/// 带默认值，供新 core 或界面本地推算时使用。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorProvenanceSummary {
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub paragraphs: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub ai_draft: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub human_edited: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub mixed: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub accepted_suggestion: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub untracked: u32,
}

/// 一段的溯源标记。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorProvenanceRow {
    #[serde(default)]
    pub section_key: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub block_index: u32,
    #[serde(default)]
    pub provenance: String,
    #[serde(default)]
    pub updated_at: String,
}

/// `editor.provenance` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorProvenanceResult {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub summary: EditorProvenanceSummary,
    #[serde(default)]
    pub paragraphs: Vec<EditorProvenanceRow>,
}

/// M9：一条账本审计事件。core 的字段名是 `eventId`。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorEvent {
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub draft_id: String,
    #[serde(default)]
    pub suggestion_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub created_at: String,
}

/// `editor.events` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorEventsResult {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub events: Vec<EditorEvent>,
}

/// `papers.bibtex` 中的一条 BibTeX 条目（M3.2，契约 v1）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BibtexEntry {
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub bibtex: String,
}

/// `papers.bibtex` 的返回体；`thebibliography` 可直接放进 LaTeX 源码。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BibtexResult {
    #[serde(default)]
    pub entries: Vec<BibtexEntry>,
    #[serde(default)]
    pub thebibliography: String,
}

/// `drafts.citations` / `drafts.saveCitation` 里的一条结构化引用（M3.3，契约 v1）。
///
/// `marker` 是正文里的引用标记（缺省由 core 生成 `[P<n>]`，n 是文献在
/// `papers.list` 里的 1 基序号）；`key` 是 `papers.bibtex` 的稳定 key，可空。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CitationNode {
    /// 空表示新建：`id` 与 `createdAt` 由 core 生成，请求里不出现这两个字段。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub marker: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
    #[serde(default)]
    pub locator: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created_at: String,
}

impl CitationNode {
    /// 新建一条引用：`id`/`createdAt` 交给 core 生成，界面不伪造时间戳。
    pub fn for_paper(paper_id: &str, marker: &str) -> Self {
        Self {
            id: String::new(),
            paper_id: paper_id.to_string(),
            marker: marker.to_string(),
            ..Self::default()
        }
    }
}

/// `drafts.citations` 的返回体。空列表是合法状态（该草稿还没有结构化引用）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Citations {
    #[serde(default)]
    pub citations: Vec<CitationNode>,
}

/// `drafts.saveCitation` 的返回体：保存后的节点 + 该草稿的最新列表。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CitationSave {
    #[serde(default)]
    pub citation: CitationNode,
    #[serde(default)]
    pub citations: Vec<CitationNode>,
}

/// `drafts.deleteCitation` 的返回体：`deleted=false` 表示 id 本来就不存在（幂等）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CitationDelete {
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub citations: Vec<CitationNode>,
}

/// 归一化矩形：坐标是页面宽高的 0..1 比例，原点在左上角（契约 M3.3）。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NormRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl NormRect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// 两个对角点围成的矩形（拖动时用），始终返回非负的宽高。
    pub fn from_corners(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x: x0.min(x1),
            y: y0.min(y1),
            w: (x1 - x0).abs(),
            h: (y1 - y0).abs(),
        }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    /// 四个角的并集，用于多矩形（`quads`）的命中测试与外接框。
    pub fn union(&self, other: &Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(x, y, right - x, bottom - y)
    }
}

/// 归一化点：0..1 比例，原点在左上角。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NormPoint {
    pub x: f64,
    pub y: f64,
}

impl NormPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x: clamp_unit(x),
            y: clamp_unit(y),
        }
    }
}

/// 把一个任意实数夹到 0..1；界面坐标越界（拖出页面）时也要能收敛回契约范围。
pub fn clamp_unit(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// 契约里的缺省标注颜色与不透明度（core 的 `DEFAULT_*` 同值）。
pub const DEFAULT_ANNOTATION_COLOR: &str = "#f2c14e";
pub const DEFAULT_ANNOTATION_OPACITY: f64 = 0.35;
pub const DEFAULT_ANNOTATION_STROKE: f64 = 0.003;

/// `papers.annotations` / `papers.saveAnnotation` 里的一条标注（M3.3，契约 v1）。
///
/// 界面「回传收到的对象」而不是重新拼一个：`id`/`createdAt`/`updatedAt` 由服务端
/// 维护，`paperId` 必须与请求参数一致。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PaperAnnotation {
    /// 空表示新建：`id` 与时间戳由 core 生成，请求里不出现该字段。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(default)]
    pub paper_id: String,
    /// 1 基页码。
    #[serde(default)]
    pub page: u32,
    /// `highlight` / `ink` / `note` / `rect`。
    #[serde(default)]
    pub kind: String,
    /// `#rrggbb`，小写。
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub opacity: f64,
    /// `highlight`/`rect`/`note` 必填，`ink` 为 null。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<NormRect>,
    /// 有 `rect` 时至少一项；缺省由 core 存成 `[rect]`。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quads: Vec<NormRect>,
    /// `ink` 需要 2..4000 个点，其它类型为空。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<NormPoint>,
    #[serde(default)]
    pub stroke_width: f64,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub quote: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub updated_at: String,
}

impl PaperAnnotation {
    /// 新建一条标注的骨架：只填界面能决定的字段，其余走 core 缺省值
    /// （颜色 `#f2c14e`、不透明度 0.35、笔宽 0.003）。
    pub fn draft(paper_id: &str, page: u32, kind: &str) -> Self {
        Self {
            paper_id: paper_id.to_string(),
            page: page,
            kind: kind.to_string(),
            color: DEFAULT_ANNOTATION_COLOR.to_string(),
            opacity: DEFAULT_ANNOTATION_OPACITY,
            stroke_width: DEFAULT_ANNOTATION_STROKE,
            ..Self::default()
        }
    }

    /// 命中所用的外接框：`rect` 与 `quads` 的并集，`ink` 用点集的包围盒。
    pub fn bounds(&self) -> Option<NormRect> {
        let mut bounds: Option<NormRect> = match &self.rect {
            Some(rect) => Some(*rect),
            None => None,
        };
        for quad in &self.quads {
            bounds = Some(match bounds {
                Some(current) => current.union(quad),
                None => *quad,
            });
        }
        if let Some(first) = self.points.first() {
            let mut boxed = NormRect::new(first.x, first.y, 0.0, 0.0);
            for point in &self.points[1..] {
                boxed = boxed.union(&NormRect::new(point.x, point.y, 0.0, 0.0));
            }
            bounds = Some(match bounds {
                Some(current) => current.union(&boxed),
                None => boxed,
            });
        }
        bounds
    }

    /// 点击是否落在标注上。`ink` 用点集包围盒，其它类型用外接框；
    /// `slack` 是命中宽容度（归一化单位），方便点中细线。
    pub fn hit(&self, x: f64, y: f64, slack: f64) -> bool {
        let Some(bounds) = self.bounds() else {
            return false;
        };
        let padded = NormRect::new(
            bounds.x - slack,
            bounds.y - slack,
            bounds.w + slack * 2.0,
            bounds.h + slack * 2.0,
        );
        padded.contains(x, y)
    }
}

/// `papers.annotations` 的返回体。空列表是合法状态（该论文还没有标注）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Annotations {
    #[serde(default)]
    pub annotations: Vec<PaperAnnotation>,
}

/// `papers.saveAnnotation` 的返回体：保存后的标注 + 该论文的最新列表。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationSave {
    #[serde(default)]
    pub annotation: PaperAnnotation,
    #[serde(default)]
    pub annotations: Vec<PaperAnnotation>,
}

/// `papers.deleteAnnotation` 的返回体：`deleted=false` 表示 id 本来就不存在（幂等）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationDelete {
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub annotations: Vec<PaperAnnotation>,
}

/// `papers.annotatedPdf` 的返回体：带标注的 PDF 副本。
///
/// `includedPages` 是 M3.4 新增字段（core 0.11.0）；旧 core 不返回它，
/// 界面据此如实说明「页码范围没有被采纳」。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnnotatedPdf {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub pages: usize,
    #[serde(default)]
    pub annotations: usize,
    #[serde(default, deserialize_with = "deserialize_optional_pages")]
    pub included_pages: Vec<u32>,
}

/// `includedPages` 缺省或为 `null` 时都当成「core 没有报告」，而不是解析失败。
fn deserialize_optional_pages<'de, D>(deserializer: D) -> Result<Vec<u32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| item.as_u64())
            .filter_map(|page| u32::try_from(page).ok())
            .collect(),
        Some(other) => {
            return Err(serde::de::Error::custom(format!(
                "includedPages 应为数组，实际是 {other}"
            )))
        }
    })
}

/// `drafts.bibliography` 里的一条参考文献（M3.4，契约 v1）。
///
/// `aliases` 是同一篇论文的其它 marker（正文里重复引用时后来者进别名），
/// `text` 是可直接排版的「作者. 标题. 出处, 年份.」。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BibliographyEntry {
    #[serde(default)]
    pub marker: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub key: String,
    /// core 已经把作者拼成展示用的单行文本（`陈明, Wang Lei`），客户端不再拆分。
    #[serde(default)]
    pub authors: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub venue: String,
    #[serde(default, deserialize_with = "deserialize_year")]
    pub year: Option<i32>,
    /// core 的 `doi` / `url` 是可选字符串，缺省会发 `null`；这里统一折成空串。
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub doi: String,
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub url: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// `drafts.bibliography` 的返回体。`latex` 是完整的 `thebibliography` 环境。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Bibliography {
    #[serde(default)]
    pub entries: Vec<BibliographyEntry>,
    #[serde(default)]
    pub latex: String,
    #[serde(default)]
    pub plain_text: String,
    #[serde(default)]
    pub missing_papers: Vec<String>,
}

/// `drafts.renumberCitations.mapping` 的一项：`from` 是旧编号，`to` 是新编号。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CitationRenumber {
    #[serde(default)]
    pub id: String,
    #[serde(default, rename = "from")]
    pub from_marker: i64,
    #[serde(default)]
    pub to: i64,
}

/// `drafts.renumberCitations` 的返回体。`orphans` 是正文有、账本没有的标记。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenumberResult {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub changed: bool,
    #[serde(default)]
    pub mapping: Vec<CitationRenumber>,
    #[serde(default)]
    pub orphans: Vec<String>,
}

/// `latex.status` 的返回体（M3.1）。`available=false` 时 `reason` 说明原因。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexStatus {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub binary: Option<String>,
    #[serde(default)]
    pub cache_dir: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// 编译器按 `main.tex:<line>:` 解析出的错误行。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LatexCompileError {
    #[serde(default, deserialize_with = "deserialize_optional_u64")]
    pub line: Option<u64>,
    #[serde(default)]
    pub message: String,
}

/// `latex.compile` 的返回体。失败是成功传输：`compiled=false`，日志照常返回。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexCompileResult {
    #[serde(default)]
    pub compiled: bool,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub pdf_base64: Option<String>,
    #[serde(default)]
    pub log: String,
    #[serde(default)]
    pub errors: Vec<LatexCompileError>,
    #[serde(default, deserialize_with = "deserialize_optional_u64")]
    pub duration_ms: Option<u64>,
}

/// `authors` 契约是字符串数组；容错接收单个字符串和对象数组，避免旧 core 直接崩掉。
fn deserialize_authors<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let value = Option::<Value>::deserialize(deserializer)?;
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(text)) => Ok(vec![text]),
        Some(Value::Array(items)) => items
            .into_iter()
            .map(|item| match item {
                Value::String(text) => Ok(text),
                Value::Object(object) => object
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| D::Error::custom("作者对象缺少 name")),
                other => Err(D::Error::custom(format!("无法识别的作者：{other}"))),
            })
            .collect(),
        Some(other) => Err(D::Error::custom(format!(
            "authors 应为数组，实际是 {other}"
        ))),
    }
}

fn deserialize_year<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let value = Option::<Value>::deserialize(deserializer)?;
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_i64()
            .and_then(|year| i32::try_from(year).ok())
            .map(Some)
            .ok_or_else(|| D::Error::custom("年份超出范围")),
        Some(Value::String(text)) => {
            let digits: String = text.chars().filter(char::is_ascii_digit).collect();
            Ok(digits.get(0..4).and_then(|year| year.parse().ok()))
        }
        Some(other) => Err(D::Error::custom(format!(
            "year 应为数字或 null，实际是 {other}"
        ))),
    }
}

fn deserialize_optional_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text),
        Some(other) => Some(other.to_string()),
    })
}

/// 可选字符串折成 `String`：缺字段 / `null` / 非字符串都当成空串。
fn deserialize_string_or_null<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text,
        Some(other) => other.to_string(),
    })
}

fn deserialize_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => 0,
        Some(Value::Number(number)) => number.as_u64().unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        Some(_) => 0,
    })
}

/// 可选计数：缺字段 / null 表示 core 未提供，而不是 0 字。
fn deserialize_optional_u64<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => None,
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        Some(_) => None,
    })
}

/// M2.2 的布尔字段（`hasPdf` / `duplicate`）：旧 core 不返回时按 false 处理，
/// 也容忍 0/1 与 "true"/"false" 这类宽松编码。
fn deserialize_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => flag,
        Some(Value::Number(number)) => number.as_u64().is_some_and(|n| n != 0),
        Some(Value::String(text)) => {
            let text = text.trim();
            text.eq_ignore_ascii_case("true") || text == "1"
        }
        Some(_) => false,
    })
}

/// M7 的无符号计数（`minChars`/`maxChars`）：缺字段按 0。
fn deserialize_u32<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => 0,
        Some(Value::Number(number)) => number.as_u64().unwrap_or(0).min(u64::from(u32::MAX)) as u32,
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        Some(_) => 0,
    })
}

/// M7 的有符号计数（页数 / 字节 / 字符）：缺字段按 0。
fn deserialize_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => 0,
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        Some(_) => 0,
    })
}

/// M7 的可选整数（HTTP 状态码）：缺字段 / null 表示未收到响应。
fn deserialize_optional_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => None,
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        Some(_) => None,
    })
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

/// M4.2：计算任务种类（与契约 `kind` 一致）。
pub const JOB_KIND_PYTHON: &str = "python";
pub const JOB_KIND_R: &str = "r";
pub const JOB_KIND_SHELL: &str = "shell";

/// M4.2：默认超时（秒），与契约一致。
pub const JOB_DEFAULT_TIMEOUT_SECONDS: u32 = 900;
/// M4.2：`jobs.update.logChunk` 单次上限（字符数），与契约一致。
pub const JOB_LOG_CHUNK_LIMIT: usize = 60_000;
/// M4.2：`logTail` 在 core 中保留的最大字符数。
pub const JOB_LOG_TAIL_LIMIT: usize = 200_000;

fn default_job_timeout_seconds() -> u32 {
    JOB_DEFAULT_TIMEOUT_SECONDS
}

fn default_job_status() -> String {
    "queued".into()
}

/// M4.2：任务产物条目。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobArtifact {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub bytes: i64,
}

/// M4.2：`jobs.create` 的输入。`scriptPath` 相对项目目录，由客户端校验。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobInput {
    pub kind: String,
    pub title: String,
    pub script_path: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_job_timeout_seconds")]
    pub timeout_seconds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts_dir: Option<String>,
}

/// M4.2：`jobs.update` 的补丁；未设置的字段不会进入请求。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifacts: Option<Vec<JobArtifact>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_chunk: Option<String>,
}

/// M4.2：计算任务记录（`jobs.*` 返回体）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ComputeJob {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub script_path: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_job_timeout_seconds")]
    pub timeout_seconds: u32,
    #[serde(default)]
    pub artifacts_dir: Option<String>,
    #[serde(default = "default_job_status")]
    pub status: String,
    #[serde(default)]
    pub exit_code: Option<i64>,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub log_tail: String,
    #[serde(default)]
    pub log_bytes: u64,
    #[serde(default)]
    pub artifacts: Vec<JobArtifact>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub updated_at: String,
}

impl ComputeJob {
    /// 是否处于终态（可清理、可再次创建）。
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.status.as_str(),
            "succeeded" | "failed" | "cancelled" | "interrupted"
        )
    }

    /// 是否仍在运行或排队。
    pub fn is_active(&self) -> bool {
        matches!(self.status.as_str(), "queued" | "running")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobEnvelope {
    pub job: ComputeJob,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobListResult {
    #[serde(default)]
    pub jobs: Vec<ComputeJob>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobClearResult {
    #[serde(default)]
    pub removed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JobReconcileResult {
    #[serde(default)]
    pub interrupted: u32,
}

// ---------------------------------------------------------------------------
// M4.3 LAN 协作：core 只保存非密钥记录（身份、邀请哈希、授权、审计），
// 配对密钥与发现广播由客户端自己处理（见 crate::lan）。
// ---------------------------------------------------------------------------

pub const LAN_ROLE_OWNER: &str = "owner";
pub const LAN_ROLE_PARTICIPANT: &str = "participant";
pub const LAN_INVITE_DEFAULT_TTL_MINUTES: u32 = 10;
pub const LAN_INVITE_MIN_TTL_MINUTES: u32 = 5;
pub const LAN_INVITE_MAX_TTL_MINUTES: u32 = 1_440;
pub const LAN_AUDIT_DEFAULT_LIMIT: u32 = 50;
pub const LAN_AUDIT_MAX_LIMIT: u32 = 200;

/// 本机设备身份。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanDevice {
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

/// 账号标签（只在本机存，不随 core 外发）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanAccount {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanIdentity {
    #[serde(default)]
    pub device: LanDevice,
    #[serde(default)]
    pub account: Option<LanAccount>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanDeviceEnvelope {
    #[serde(default)]
    pub device: LanDevice,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanAccountEnvelope {
    #[serde(default)]
    pub account: Option<LanAccount>,
}

/// 邀请码只在创建时返回一次，core 只存 SHA-256。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanInvite {
    #[serde(default)]
    pub invite_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub expires_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanCreateInviteResult {
    #[serde(default)]
    pub invite: LanInvite,
}

/// `lan.redeemInvite` 里的 peer.account。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPeerAccount {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanPeer {
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<LanPeerAccount>,
}

/// core 里的授权记录。`revokedAt` / `lastSeenAt` 允许为空。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanGrant {
    #[serde(default)]
    pub grant_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_title: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub account_email: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub revoked_at: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
}

impl LanGrant {
    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_owner(&self) -> bool {
        self.role == LAN_ROLE_OWNER
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanGrantEnvelope {
    #[serde(default)]
    pub grant: LanGrant,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanRedeemResult {
    #[serde(default)]
    pub grant: LanGrant,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_title: String,
}

/// 访客本地保存的“加入关系”：主机设备而不是本机设备写入 `deviceId`。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanImportGrant {
    pub grant_id: String,
    pub project_id: String,
    pub role: String,
    pub host_device_id: String,
    pub host_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_email: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanGrantsResult {
    #[serde(default)]
    pub grants: Vec<LanGrant>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanTransferResult {
    #[serde(default)]
    pub owner_grant_id: String,
    #[serde(default)]
    pub previous_owner_grant_id: String,
}

/// 审计事件；`detail` 的形态由 core 决定（字符串或对象），界面按文本渲染。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanAuditEvent {
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub event: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub detail: Value,
}

impl LanAuditEvent {
    /// 事件中文名。
    pub fn label(&self) -> &'static str {
        match self.event.as_str() {
            "invite.created" => "邀请已创建",
            "invite.redeemed" => "邀请已兑换",
            "grant.imported" => "访客已导入授权",
            "grant.revoked" => "授权已撤销",
            "ownership.transferred" => "所有权已转移",
            _ => "协作事件",
        }
    }

    /// `detail` 为字符串时直接取，为对象时压成紧凑 JSON。
    pub fn detail_text(&self) -> String {
        match &self.detail {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanAuditResult {
    #[serde(default)]
    pub events: Vec<LanAuditEvent>,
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

/// M5.1：`app.updateSettings` / `app.saveUpdateSettings` 的设置体。
///
/// `manifestUrl` 为空串表示未配置；否则是 http(s) URL 或本机绝对路径。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    #[serde(default)]
    pub manifest_url: String,
}

/// 两个更新设置 RPC 共用的返回体：`{ "settings": UpdateSettings }`。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsResult {
    #[serde(default)]
    pub settings: UpdateSettings,
}

/// 发布清单里当前平台的资产（`app.checkUpdate.asset`）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAsset {
    #[serde(default)]
    pub file: String,
    #[serde(default, deserialize_with = "deserialize_u64")]
    pub bytes: u64,
    #[serde(default)]
    pub sha256: String,
}

/// `app.checkUpdate` 的返回体。只读结果：不含下载进度或安装状态。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    #[serde(default)]
    pub current: String,
    #[serde(default)]
    pub latest: String,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub available: bool,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub notes: String,
    /// `platform` 省略/为空、或清单里没有该平台条目时为 `None`。
    #[serde(default)]
    pub asset: Option<UpdateAsset>,
    #[serde(default)]
    pub checked_at: String,
}

/// M6：`connector.registry` 的一个连接器条目（`sciark-connectors@1`）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorSpec {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub requires_confirmation: bool,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub requires_account: bool,
    #[serde(default)]
    pub lines: Vec<String>,
    #[serde(default)]
    pub boundary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorRegistryResult {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub connectors: Vec<ConnectorSpec>,
}

/// M6：`trace.timeline` 的一条记录，`entryType` 是 `run` 或 `connector`。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TraceEntry {
    #[serde(default)]
    pub entry_type: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub ref_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TraceTimelineResult {
    #[serde(default)]
    pub entries: Vec<TraceEntry>,
}

/// `fulltext.capabilities` 中一个文献来源的抓取能力（M7，core 0.17.0 起）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullTextSourceCapability {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "deserialize_bool")]
    pub campus: bool,
    /// `full`、`hybrid` 或 `metadata`。
    #[serde(default)]
    pub access: String,
    /// `direct_pdf`、`oa_lookup`、`landing` 或 `manual`。
    #[serde(default)]
    pub acquisition: String,
    #[serde(default)]
    pub note: String,
}

/// `fulltext.capabilities` 的返回体。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullTextCapabilities {
    #[serde(default)]
    pub schema: String,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub min_chars: u32,
    #[serde(default, deserialize_with = "deserialize_u32")]
    pub max_chars: u32,
    #[serde(default)]
    pub sources: Vec<FullTextSourceCapability>,
}

/// 一篇文献的全文账本记录（不含正文，M7）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullTextRecord {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    /// `queued`、`fetching`、`parsed`、`needs_manual`、`failed` 或 `cancelled`。
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub acquisition: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub bytes: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub pages: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub chars: i64,
    #[serde(default)]
    pub error_code: String,
    #[serde(default)]
    pub error_message: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub attempts: i64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_string"
    )]
    pub fetched_at: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

/// `fulltext.get` 的返回体；没有记录时 `record` 为 `None`。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTextRecordResult {
    #[serde(default)]
    pub record: Option<FullTextRecord>,
}

/// `fulltext.list` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTextListResult {
    #[serde(default)]
    pub records: Vec<FullTextRecord>,
}

/// 一次抓取尝试（M7）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullTextAttempt {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub attempt: i64,
    #[serde(default)]
    pub outcome: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_optional_i64"
    )]
    pub http_status: Option<i64>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub error_code: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub created_at: String,
}

/// `fulltext.attempts` 的返回体，新到旧。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullTextAttemptsResult {
    #[serde(default)]
    pub attempts: Vec<FullTextAttempt>,
}

/// `fulltext.begin` 的输入（M7）。
#[derive(Debug, Clone, Copy)]
pub struct FullTextBeginInput<'a> {
    pub project_id: &'a str,
    pub paper_id: &'a str,
    pub acquisition: &'a str,
    pub source: &'a str,
    pub url: &'a str,
}

/// `fulltext.finish` 的输入（M7）；`parsed` 需要 `sha256`、`bytes`、`pages`、`text`。
#[derive(Debug, Clone, Copy)]
pub struct FullTextFinishInput<'a> {
    pub project_id: &'a str,
    pub paper_id: &'a str,
    pub state: &'a str,
    pub acquisition: &'a str,
    pub source: &'a str,
    pub url: &'a str,
    pub sha256: &'a str,
    pub bytes: i64,
    pub pages: i64,
    pub text: &'a str,
    pub error_code: &'a str,
    pub error_message: &'a str,
    pub http_status: Option<i64>,
}

/// M8：规则引擎给出的一个分析标签（`labels[]`）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisLabel {
    /// 维度，例如 `design`、`topic`、`direction`。
    #[serde(default)]
    pub axis: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub confidence: f64,
    /// `rule` 或 `manual`。
    #[serde(default = "default_analysis_label_source")]
    pub source: String,
}

fn default_analysis_label_source() -> String {
    "rule".to_string()
}

fn default_analysis_design() -> String {
    "unknown".to_string()
}

fn default_analysis_stance() -> String {
    "unclear".to_string()
}

fn default_analysis_evidence() -> String {
    "unknown".to_string()
}

fn default_analysis_engine() -> String {
    "manual".to_string()
}

/// M8：一篇文献的结构化分析（规则引擎从题录与摘要生成）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PaperAnalysis {
    #[serde(default)]
    pub question: String,
    /// `meta_analysis`、`systematic_review`、`rct`、`cohort`、`case_control`、
    /// `cross_sectional`、`experiment`、`qualitative`、`review`、`theoretical` 或 `unknown`。
    #[serde(default = "default_analysis_design")]
    pub design: String,
    #[serde(default)]
    pub sample: String,
    /// `supports`、`mixed`、`refutes` 或 `unclear`。
    #[serde(default = "default_analysis_stance")]
    pub stance: String,
    /// `high`、`moderate`、`low` 或 `unknown`。
    #[serde(default = "default_analysis_evidence")]
    pub evidence: String,
    /// `high`、`medium`、`low` 或 `unknown`。
    #[serde(default = "default_analysis_replicability")]
    pub replicability: String,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub findings: Vec<String>,
    #[serde(default)]
    pub limitations: Vec<String>,
    #[serde(default)]
    pub missing: Vec<String>,
    #[serde(default)]
    pub labels: Vec<AnalysisLabel>,
    #[serde(default)]
    pub confidence: f64,
    /// `rule` 或 `manual`。
    #[serde(default = "default_analysis_engine")]
    pub engine: String,
    #[serde(default)]
    pub model: String,
}

fn default_analysis_replicability() -> String {
    "unknown".to_string()
}

/// M8：入库的结构化分析记录。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAnalysis {
    #[serde(default)]
    #[allow(dead_code)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub paper_title: String,
    #[serde(default)]
    pub analysis: PaperAnalysis,
    #[serde(default)]
    pub updated_at: String,
}

/// `analysis.get` 的返回体；没有分析时 `analysis` 为 `None`。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    #[serde(default)]
    pub analysis: Option<StoredAnalysis>,
}

/// `analysis.list` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisListResult {
    #[serde(default)]
    #[allow(dead_code)]
    pub schema: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    #[allow(dead_code)]
    pub total: i64,
    #[serde(default)]
    pub records: Vec<StoredAnalysis>,
}

/// 主题覆盖表的一行（M8）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CoverageRow {
    #[serde(default)]
    pub topic: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub total: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub supports: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub mixed: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub refutes: i64,
    /// 未分析文献按“不明确”计入。
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub unclear: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub missing_analysis: i64,
    #[serde(default)]
    pub designs: Vec<String>,
}

/// 覆盖缺口（M8）；`kind` 为 `thin`、`no_support`、`weak_design`、
/// `missing_analysis` 或 `no_abstract`。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CoverageGap {
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub detail: String,
}

/// `analysis.coverage` 的返回体。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageReport {
    #[serde(default)]
    #[allow(dead_code)]
    pub schema: String,
    #[serde(default)]
    #[allow(dead_code)]
    pub project_id: String,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub total_papers: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub analyzed: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub missing_analysis: i64,
    #[serde(default, deserialize_with = "deserialize_i64")]
    pub no_abstract: i64,
    #[serde(default)]
    pub rows: Vec<CoverageRow>,
    #[serde(default)]
    pub gaps: Vec<CoverageGap>,
    /// 可直接展示的覆盖率声明（Markdown）。
    #[serde(default)]
    pub markdown: String,
    #[serde(default)]
    pub generated_at: String,
}

/// `analysis.get` / `analysis.run` 的输入（M8）。
#[derive(Debug, Clone, Copy)]
pub struct AnalysisPaperInput<'a> {
    pub project_id: &'a str,
    pub paper_id: &'a str,
}

/// `vcs.status` / `vcs.init` 的返回体（M10）。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsStatus {
    #[serde(default)]
    pub schema: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub repo_path: String,
    #[serde(default)]
    pub git_available: bool,
    #[serde(default)]
    pub initialized: bool,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub head_short: Option<String>,
    pub head_message: Option<String>,
    pub head_at: Option<String>,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub commits: i64,
}

/// 一条提交记录。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsCommitEntry {
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub short_hash: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub at: String,
}

/// `vcs.commit` 的返回体；没有变化时 `created=false`，`commit` 是当前 HEAD。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsCommitResult {
    #[serde(default)]
    pub created: bool,
    pub commit: Option<VcsCommitEntry>,
}

/// `vcs.log` 的返回体，最新在前。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsLog {
    #[serde(default)]
    pub commits: Vec<VcsCommitEntry>,
}

/// `vcs.diff` 的返回体；`patch` 由 core 截断到 20000 字符。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsDiff {
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub patch: String,
    #[serde(default)]
    pub truncated: bool,
}

/// `vcs.restore` 的返回体；`safetyCommit` 是恢复前的自动提交哈希。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsRestoreResult {
    #[serde(default)]
    pub restored: bool,
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub drafts: i64,
    pub safety_commit: Option<String>,
    pub commit: Option<VcsCommitEntry>,
}

/// 一条版本控制审计事件。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsEvent {
    #[serde(default)]
    pub event_id: String,
    #[serde(default)]
    pub kind: String,
    pub hash: Option<String>,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub created_at: String,
}

/// `vcs.events` 的返回体，新到旧。
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VcsEvents {
    #[serde(default)]
    pub events: Vec<VcsEvent>,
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
    /// 契约内的业务错误（`ok:false`）。`detail` 保留 error 对象里的额外字段，
    /// 例如 `storage_error` 携带的 `data.dataDir / data.dbPath`。
    Rejected {
        code: String,
        message: String,
        detail: Value,
    },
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
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Rejected { code, .. } => Some(code),
            _ => None,
        }
    }

    /// 错误对象里的额外字段（`storage_error` 的 `data` 等）。
    pub fn detail(&self) -> Option<&Value> {
        match self {
            Self::Rejected { detail, .. } if !detail.is_null() => Some(detail),
            _ => None,
        }
    }

    /// 数据库不可用时界面要给出可行动的恢复路径，而不是一张空列表。
    pub fn is_storage_error(&self) -> bool {
        self.code() == Some("storage_error")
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

    /// M4.1：读取 AI 设置。core 始终返回完整设置（缺省字段已填默认值），密钥
    /// 不在这份数据里。
    pub fn ai_settings(&self) -> Result<AiSettings, CoreError> {
        let result: AiSettingsResult = decode(self.call("ai.settings", json!({}))?)?;
        Ok(result.settings)
    }

    /// M4.1：保存 AI 设置。core 负责校验、裁剪并保留 settings.json 的其它键；
    /// 返回值是规范化后的完整设置。
    pub fn ai_save_settings(&self, settings: &AiSettings) -> Result<AiSettings, CoreError> {
        let result: AiSettingsResult =
            decode(self.call("ai.saveSettings", json!({ "settings": settings }))?)?;
        Ok(result.settings)
    }

    /// M5.1：读取已保存的发布清单地址（空串 = 未配置）。
    pub fn update_settings(&self) -> Result<UpdateSettings, CoreError> {
        let result: UpdateSettingsResult = decode(self.call("app.updateSettings", json!({}))?)?;
        Ok(result.settings)
    }

    /// M5.1：保存清单地址。core 负责校验与规范化（trim、长度、协议），返回值
    /// 是保存后的设置。
    pub fn save_update_settings(&self, manifest_url: &str) -> Result<UpdateSettings, CoreError> {
        let result: UpdateSettingsResult = decode(
            self.call(
                "app.saveUpdateSettings",
                json!({ "manifestUrl": manifest_url }),
            )?,
        )?;
        Ok(result.settings)
    }

    /// M5.1：只读检查发布清单。平台固定为 `linux`；`manifest_url` 为 `None`
    /// 或空串时使用已保存的地址（core 契约：单次参数优先，不落盘）。
    pub fn check_update(&self, manifest_url: Option<&str>) -> Result<UpdateCheck, CoreError> {
        let mut params = json!({ "platform": UPDATE_PLATFORM });
        if let Some(url) = manifest_url.filter(|url| !url.trim().is_empty()) {
            params["manifestUrl"] = json!(url.trim());
        }
        decode(self.call("app.checkUpdate", params)?)
    }

    /// M6：内核内置的外部工具连接器目录。静态数据，只读。
    pub fn connector_registry(&self) -> Result<ConnectorRegistryResult, CoreError> {
        decode(self.call("connector.registry", json!({}))?)
    }

    /// M6：课题的合并时间线（运行轨迹与连接器事件，新到旧）。
    pub fn trace_timeline(
        &self,
        project_id: &str,
        limit: u32,
    ) -> Result<TraceTimelineResult, CoreError> {
        decode(self.call(
            "trace.timeline",
            json!({ "projectId": project_id, "limit": limit }),
        )?)
    }

    /// M7：每个文献来源的全文获取能力（只登记，不发起请求）。
    pub fn fulltext_capabilities(&self) -> Result<FullTextCapabilities, CoreError> {
        decode(self.call("fulltext.capabilities", json!({}))?)
    }

    /// M7：课题已有全文记录，新到旧；`state` 为空表示不过滤。
    pub fn fulltext_list(
        &self,
        project_id: &str,
        state: &str,
        limit: u32,
    ) -> Result<FullTextListResult, CoreError> {
        let mut params = json!({ "projectId": project_id, "limit": limit });
        if !state.trim().is_empty() {
            params["state"] = json!(state.trim());
        }
        decode(self.call("fulltext.list", params)?)
    }

    /// M7：单篇文献的全文记录；没有记录时 `record` 为 `None`。
    pub fn fulltext_get(
        &self,
        project_id: &str,
        paper_id: &str,
    ) -> Result<FullTextRecordResult, CoreError> {
        decode(self.call(
            "fulltext.get",
            json!({ "projectId": project_id, "paperId": paper_id }),
        )?)
    }

    /// M7：开始一次抓取（递增尝试次数并写 started 记录）。
    pub fn fulltext_begin(
        &self,
        input: FullTextBeginInput<'_>,
    ) -> Result<FullTextRecordResult, CoreError> {
        decode(self.call(
            "fulltext.begin",
            json!({
                "projectId": input.project_id,
                "paperId": input.paper_id,
                "acquisition": input.acquisition,
                "source": input.source,
                "url": input.url,
            }),
        )?)
    }

    /// M7：结束一次抓取；`parsed` 需要 sha256、字节数、页数与正文。
    pub fn fulltext_finish(
        &self,
        input: FullTextFinishInput<'_>,
    ) -> Result<FullTextRecordResult, CoreError> {
        decode(self.call(
            "fulltext.finish",
            json!({
                "projectId": input.project_id,
                "paperId": input.paper_id,
                "state": input.state,
                "acquisition": input.acquisition,
                "source": input.source,
                "url": input.url,
                "sha256": input.sha256,
                "bytes": input.bytes,
                "pages": input.pages,
                "text": input.text,
                "errorCode": input.error_code,
                "errorMessage": input.error_message,
                "httpStatus": input.http_status,
            }),
        )?)
    }

    /// M7：一篇文献的抓取尝试，新到旧。
    pub fn fulltext_attempts(
        &self,
        project_id: &str,
        paper_id: &str,
        limit: u32,
    ) -> Result<FullTextAttemptsResult, CoreError> {
        decode(self.call(
            "fulltext.attempts",
            json!({ "projectId": project_id, "paperId": paper_id, "limit": limit }),
        )?)
    }

    /// M8：单篇文献的结构化分析；没有分析时 `analysis` 为 `None`。
    pub fn analysis_get(
        &self,
        input: AnalysisPaperInput<'_>,
    ) -> Result<AnalysisResult, CoreError> {
        decode(self.call(
            "analysis.get",
            json!({
                "projectId": input.project_id,
                "paperId": input.paper_id,
            }),
        )?)
    }

    /// M8：运行规则分析并入库，返回最新记录。
    pub fn analysis_run(
        &self,
        input: AnalysisPaperInput<'_>,
    ) -> Result<StoredAnalysis, CoreError> {
        decode(self.call(
            "analysis.run",
            json!({
                "projectId": input.project_id,
                "paperId": input.paper_id,
            }),
        )?)
    }

    /// M8：课题已入库的分析记录，新到旧；`limit` 省略时用 core 默认值。
    pub fn analysis_list(
        &self,
        project_id: &str,
        limit: Option<u32>,
    ) -> Result<AnalysisListResult, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(limit) = limit {
            params["limit"] = json!(limit);
        }
        decode(self.call("analysis.list", params)?)
    }

    /// M8：课题的主题覆盖报告（按标签聚合，未分析按“不明确”计）。
    pub fn analysis_coverage(&self, project_id: &str) -> Result<CoverageReport, CoreError> {
        decode(self.call("analysis.coverage", json!({ "projectId": project_id }))?)
    }

    /// M2：可用文献来源（Crossref / OpenAlex；校园源在 native M2 不可用）。
    pub fn literature_sources(&self) -> Result<Vec<LiteratureSource>, CoreError> {
        let sources: LiteratureSources = decode(self.call("literature.sources", json!({}))?)?;
        Ok(sources.sources)
    }

    /// M2.3：33 个校园认证源目录，仅用于在系统浏览器打开登录/检索页。
    pub fn campus_sources(&self) -> Result<Vec<CampusSource>, CoreError> {
        let sources: CampusSources = decode(self.call("literature.campusSources", json!({}))?)?;
        Ok(sources.sources)
    }

    /// M2.4：按校名/别名/域名检索 core 内置的 WebVPN 注册表。
    pub fn search_campus_schools(
        &self,
        query: &str,
        limit: u32,
    ) -> Result<CampusSchoolSearch, CoreError> {
        decode(self.call(
            "campus.searchSchools",
            json!({ "query": query, "limit": limit }),
        )?)
    }

    /// M2.4：读取 settings 中已保存的学校选择；未选校时返回 `None`。
    pub fn selected_campus_school(&self) -> Result<Option<CampusSchoolSelection>, CoreError> {
        let selected: CampusSelectedSchool =
            decode(self.call("campus.selectedSchool", json!({}))?)?;
        Ok(selected.school)
    }

    /// M2.4：选校并让 core 派生 33 个校园入口。core 目前没有清除学校的方法。
    pub fn apply_campus_school(&self, name: &str) -> Result<CampusSchoolSelection, CoreError> {
        let applied: CampusApplySchool =
            decode(self.call("campus.applySchool", json!({ "name": name }))?)?;
        applied
            .school
            .ok_or_else(|| CoreError::Decode("campus.applySchool 没有返回 school".into()))
    }

    /// M2.5：读取已保存的 Gate M4 页面规则。
    pub fn campus_page_schemas(&self) -> Result<Vec<CampusPageSchema>, CoreError> {
        let list: CampusPageSchemas = decode(self.call("campus.pageSchemas", json!({}))?)?;
        Ok(list.schemas)
    }

    /// M2.5：从一份 `CampusPageProbe` JSON 生成启发式规则。
    pub fn propose_campus_page_schema(
        &self,
        probe: &Value,
    ) -> Result<CampusPageProposal, CoreError> {
        decode(self.call("campus.proposePageSchema", json!({ "probe": probe }))?)
    }

    /// M2.5：保存（upsert）一条页面规则，返回规范化后的规则与最新列表。
    pub fn save_campus_page_schema(
        &self,
        schema: &CampusPageSchema,
    ) -> Result<(CampusPageSchema, Vec<CampusPageSchema>), CoreError> {
        let schema = serde_json::to_value(schema)
            .map_err(|error| CoreError::Decode(format!("无法序列化页面规则：{error}")))?;
        let saved: CampusPageSaveResult =
            decode(self.call("campus.savePageSchema", json!({ "schema": schema }))?)?;
        let schema = saved
            .schema
            .ok_or_else(|| CoreError::Decode("campus.savePageSchema 没有返回 schema".into()))?;
        Ok((schema, saved.schemas))
    }

    /// M2.5：删除一条页面规则；空 id 由 core 报 `invalid_params`。
    pub fn delete_campus_page_schema(&self, id: &str) -> Result<CampusPageDeleteResult, CoreError> {
        decode(self.call("campus.deletePageSchema", json!({ "id": id }))?)
    }

    /// M2：检索文献。`sources` 为空表示全部已启用来源；`limit` 契约范围 1..=50。
    pub fn literature_search(
        &self,
        query: &str,
        sources: &[String],
        limit: u32,
    ) -> Result<LiteratureSearch, CoreError> {
        let params = json!({
            "query": query,
            "sources": sources,
            "limit": limit,
        });
        decode(self.call("literature.search", params)?)
    }

    /// M2：把选中的文献写入当前课题；返回新增与重复数量。
    pub fn import_papers(
        &self,
        project_id: &str,
        records: &[LiteratureRecord],
    ) -> Result<ImportSummary, CoreError> {
        let records: Vec<Value> = records.iter().map(LiteratureRecord::compact_json).collect();
        decode(self.call(
            "papers.import",
            json!({ "projectId": project_id, "records": records }),
        )?)
    }

    /// M2.1：读取课题已入库文献。core 契约默认 `limit` 50、范围 1..=200，
    /// 按入库时间倒序返回；界面一次展示一页，用 `total` 说明库总量。
    pub fn list_papers(
        &self,
        project_id: &str,
        limit: u32,
        offset: u32,
    ) -> Result<PaperList, CoreError> {
        decode(self.call(
            "papers.list",
            json!({ "projectId": project_id, "limit": limit, "offset": offset }),
        )?)
    }

    /// M2.2：把一个本地 PDF 交给 core 复制进数据目录并绑定到文献记录。
    ///
    /// `title` 省略时由 core 自行处理（一般是取文件名）；`duplicate:true` 说明库里
    /// 已有同一篇文献，core 会复用那条记录而不是新建。
    pub fn import_pdf(
        &self,
        project_id: &str,
        source_path: &str,
        title: Option<&str>,
    ) -> Result<PdfImport, CoreError> {
        let mut params = json!({ "projectId": project_id, "sourcePath": source_path });
        if let Some(title) = title.map(str::trim).filter(|title| !title.is_empty()) {
            params["title"] = json!(title);
        }
        decode(self.call("papers.importPdf", params)?)
    }

    /// M2.3a：把 RIS 文本交给 core 解析、去重并写入当前课题（core 0.7.0 起）。
    ///
    /// 客户端不解析 RIS：新增与重复的判定完全以 core 的返回为准。`source` 与 `tags`
    /// 为空时不会出现在请求里；空白标签会被丢弃，避免写进无意义的标记。
    pub fn import_ris(
        &self,
        project_id: &str,
        ris: &str,
        source: Option<&str>,
        tags: &[String],
    ) -> Result<RisImport, CoreError> {
        let mut params = json!({ "projectId": project_id, "ris": ris });
        if let Some(source) = source.map(str::trim).filter(|source| !source.is_empty()) {
            params["source"] = json!(source);
        }
        let tags: Vec<&str> = tags
            .iter()
            .map(|tag| tag.trim())
            .filter(|tag| !tag.is_empty())
            .collect();
        if !tags.is_empty() {
            params["tags"] = json!(tags);
        }
        decode(self.call("papers.importRis", params)?)
    }

    /// M2.2：取某篇文献的 PDF 绝对路径与大小；没有附件时 core 返回 `not_found`。
    pub fn paper_pdf(&self, project_id: &str, paper_id: &str) -> Result<PdfFile, CoreError> {
        decode(self.call(
            "papers.pdf",
            json!({ "projectId": project_id, "paperId": paper_id }),
        )?)
    }

    /// M3：当前课题的草稿摘要（最新在前）。空列表是合法状态，创建空白草稿由界面用
    /// `drafts.save` 完成，客户端不伪造草稿。
    pub fn list_drafts(&self, project_id: &str) -> Result<DraftList, CoreError> {
        decode(self.call("drafts.list", json!({ "projectId": project_id }))?)
    }

    /// M3：读取完整草稿。`draft_id` 缺省时由 core 返回最新草稿（没有则 `not_found`）。
    pub fn get_draft(&self, project_id: &str, draft_id: Option<&str>) -> Result<Draft, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(id) = draft_id.filter(|id| !id.trim().is_empty()) {
            params["draftId"] = json!(id);
        }
        decode(self.call("drafts.get", params)?)
    }

    /// M3：新建或更新草稿。整个草稿一次提交，core 负责生成 id、时间戳与字数。
    pub fn save_draft(&self, project_id: &str, draft: &DraftSaveInput) -> Result<Draft, CoreError> {
        let draft = serde_json::to_value(draft)
            .map_err(|err| CoreError::Decode(format!("无法序列化草稿：{err}")))?;
        decode(self.call(
            "drafts.save",
            json!({ "projectId": project_id, "draft": draft }),
        )?)
    }
    /// M3.2：读取 core 内置的空白草稿模板。纯静态数据，不依赖数据库。
    pub fn draft_templates(&self) -> Result<Vec<DraftTemplate>, CoreError> {
        let list: DraftTemplateList = decode(self.call("drafts.templates", json!({}))?)?;
        Ok(list.templates)
    }

    /// M3.2：某个草稿的版本历史，core 按创建时间倒序返回（最多 30 条）。
    pub fn draft_versions(
        &self,
        project_id: &str,
        draft_id: &str,
    ) -> Result<Vec<DraftVersionSummary>, CoreError> {
        let list: DraftVersionList = decode(self.call(
            "drafts.versions",
            json!({ "projectId": project_id, "draftId": draft_id }),
        )?)?;
        Ok(list.versions)
    }

    /// M3.2：为当前草稿创建快照。空白标签按契约交给 core 生成「未命名快照」。
    pub fn snapshot_draft(
        &self,
        project_id: &str,
        draft_id: &str,
        label: Option<&str>,
    ) -> Result<DraftVersionSummary, CoreError> {
        let mut params = json!({ "projectId": project_id, "draftId": draft_id });
        if let Some(label) = label.filter(|label| !label.trim().is_empty()) {
            params["label"] = json!(label.trim());
        }
        let snapshot: DraftSnapshot = decode(self.call("drafts.snapshot", params)?)?;
        Ok(snapshot.version)
    }

    /// M3.2：把草稿恢复到某个快照。core 不会隐式创建「恢复前快照」，界面负责先显式保存。
    pub fn restore_draft(
        &self,
        project_id: &str,
        draft_id: &str,
        version_id: &str,
    ) -> Result<Draft, CoreError> {
        let restored: DraftRestore = decode(self.call(
            "drafts.restore",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "versionId": version_id
            }),
        )?)?;
        Ok(restored.draft)
    }

    /// M3.2：把已入库文献转换为 BibTeX。ids 的顺序就是返回条目的顺序，
    /// 任何一篇不存在都会让 core 返回 `not_found`。
    pub fn papers_bibtex(
        &self,
        project_id: &str,
        paper_ids: &[String],
    ) -> Result<BibtexResult, CoreError> {
        decode(self.call(
            "papers.bibtex",
            json!({ "projectId": project_id, "ids": paper_ids }),
        )?)
    }

    /// M3.3：某个草稿的结构化引用。core 按插入顺序返回；空列表是合法状态，
    /// 界面不伪造引用行（fixture 后端对这三个方法一律返回 `unavailable`）。
    pub fn draft_citations(
        &self,
        project_id: &str,
        draft_id: &str,
    ) -> Result<Vec<CitationNode>, CoreError> {
        let list: Citations = decode(self.call(
            "drafts.citations",
            json!({ "projectId": project_id, "draftId": draft_id }),
        )?)?;
        Ok(list.citations)
    }

    /// M3.3：新增或更新一条结构化引用（带 `id` 即更新，保留原 `createdAt`）。
    /// `marker` 留空时由 core 按文献在 `papers.list` 的位置生成 `[P<n>]`。
    pub fn save_citation(
        &self,
        project_id: &str,
        draft_id: &str,
        citation: &CitationNode,
    ) -> Result<CitationSave, CoreError> {
        let citation = serde_json::to_value(citation)
            .map_err(|err| CoreError::Decode(format!("无法序列化引用：{err}")))?;
        decode(self.call(
            "drafts.saveCitation",
            json!({ "projectId": project_id, "draftId": draft_id, "citation": citation }),
        )?)
    }

    /// M3.3：删除一条结构化引用。core 对不存在的 id 返回 `deleted=false` 而不是报错。
    pub fn delete_citation(
        &self,
        project_id: &str,
        draft_id: &str,
        id: &str,
    ) -> Result<CitationDelete, CoreError> {
        decode(self.call(
            "drafts.deleteCitation",
            json!({ "projectId": project_id, "draftId": draft_id, "id": id }),
        )?)
    }

    /// M3.4：读取某篇论文的全部标注（按页与创建时间排序由 core 决定）。
    pub fn paper_annotations(
        &self,
        project_id: &str,
        paper_id: &str,
    ) -> Result<Vec<PaperAnnotation>, CoreError> {
        let list: Annotations = decode(self.call(
            "papers.annotations",
            json!({ "projectId": project_id, "paperId": paper_id }),
        )?)?;
        Ok(list.annotations)
    }

    /// M3.4：新增或更新一条标注（带 `id` 即更新，服务端保留原 `createdAt`）。
    ///
    /// 传入的必须是界面上「收到的那个对象」：只改几何/颜色/备注，不重拼时间戳。
    pub fn save_paper_annotation(
        &self,
        project_id: &str,
        paper_id: &str,
        annotation: &PaperAnnotation,
    ) -> Result<AnnotationSave, CoreError> {
        let annotation = serde_json::to_value(annotation)
            .map_err(|err| CoreError::Decode(format!("无法序列化标注：{err}")))?;
        decode(self.call(
            "papers.saveAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "annotation": annotation }),
        )?)
    }

    /// M3.4：删除一条标注。core 对不存在的 id 返回 `deleted=false` 而不是报错。
    pub fn delete_paper_annotation(
        &self,
        project_id: &str,
        paper_id: &str,
        id: &str,
    ) -> Result<AnnotationDelete, CoreError> {
        decode(self.call(
            "papers.deleteAnnotation",
            json!({ "projectId": project_id, "paperId": paper_id, "id": id }),
        )?)
    }

    /// M3.4：导出一份把标注压平进去的 PDF 副本。
    ///
    /// `pages` 是 1 基页号子集（空表示全文）；`include_notes` 默认 true。
    /// 原 PDF 只读，导出写到课题目录下的新文件。
    pub fn paper_annotated_pdf(
        &self,
        project_id: &str,
        paper_id: &str,
        pages: &[u32],
        include_notes: bool,
    ) -> Result<AnnotatedPdf, CoreError> {
        let mut params = json!({
            "projectId": project_id,
            "paperId": paper_id,
            "includeNotes": include_notes,
        });
        if !pages.is_empty() {
            params["pages"] = json!(pages);
        }
        decode(self.call("papers.annotatedPdf", params)?)
    }

    /// M3.4：按正文里的 marker 顺序生成参考文献表。
    pub fn draft_bibliography(
        &self,
        project_id: &str,
        draft_id: &str,
    ) -> Result<Bibliography, CoreError> {
        decode(self.call(
            "drafts.bibliography",
            json!({ "projectId": project_id, "draftId": draft_id }),
        )?)
    }

    /// M3.4：把正文里的 `[P<n>]` 按引用账本重新编号。只返回新正文，
    /// 是否写回草稿由界面在用户确认后自己 `drafts.save`。
    pub fn renumber_citations(
        &self,
        project_id: &str,
        draft_id: &str,
        text: &str,
    ) -> Result<RenumberResult, CoreError> {
        decode(self.call(
            "drafts.renumberCitations",
            json!({ "projectId": project_id, "draftId": draft_id, "text": text }),
        )?)
    }

    /// M3.1：查询本机排版引擎（Tectonic）是否可用。返回 `available=false` 是正常状态，
    /// 界面保留 LaTeX 源码编辑器并禁用「编译预览」。
    pub fn latex_status(&self) -> Result<LatexStatus, CoreError> {
        decode(self.call("latex.status", json!({}))?)
    }

    /// M3.1：把 LaTeX 源码编译为 PDF。只读源码，不写草稿；失败通过 `compiled=false`
    /// 与编译器日志返回，只有引擎缺失/超时才走错误通道。
    pub fn latex_compile(
        &self,
        source: &str,
        document_id: Option<&str>,
    ) -> Result<LatexCompileResult, CoreError> {
        let mut params = json!({ "source": source });
        if let Some(id) = document_id.filter(|id| !id.trim().is_empty()) {
            params["documentId"] = json!(id);
        }
        decode(self.call("latex.compile", params)?)
    }

    /// M4.2：创建计算任务。`script_path` 由调用方解析并保证位于项目目录内。
    pub fn jobs_create(&self, project_id: &str, input: &JobInput) -> Result<ComputeJob, CoreError> {
        let result: JobEnvelope = decode(self.call(
            "jobs.create",
            json!({ "projectId": project_id, "job": input }),
        )?)?;
        Ok(result.job)
    }

    /// M4.2：更新任务状态、时间、产物或追加日志块。
    pub fn jobs_update(
        &self,
        project_id: &str,
        job_id: &str,
        patch: &JobPatch,
    ) -> Result<ComputeJob, CoreError> {
        let result: JobEnvelope = decode(self.call(
            "jobs.update",
            json!({ "projectId": project_id, "jobId": job_id, "patch": patch }),
        )?)?;
        Ok(result.job)
    }

    /// M4.2：列出项目下最近的任务（newest first）。
    pub fn jobs_list(
        &self,
        project_id: &str,
        limit: Option<u32>,
    ) -> Result<Vec<ComputeJob>, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(limit) = limit {
            params["limit"] = json!(limit);
        }
        let result: JobListResult = decode(self.call("jobs.list", params)?)?;
        Ok(result.jobs)
    }

    /// M4.2：读取单个任务，未知 id 返回 `CORE_NOT_FOUND`。
    pub fn jobs_get(&self, project_id: &str, job_id: &str) -> Result<ComputeJob, CoreError> {
        let result: JobEnvelope = decode(self.call(
            "jobs.get",
            json!({ "projectId": project_id, "jobId": job_id }),
        )?)?;
        Ok(result.job)
    }

    /// M4.2：清理任务。`job_ids=None` 时只清理终态任务。
    pub fn jobs_clear(
        &self,
        project_id: &str,
        job_ids: Option<&[String]>,
    ) -> Result<u32, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(ids) = job_ids {
            params["jobIds"] = json!(ids);
        }
        let result: JobClearResult = decode(self.call("jobs.clear", params)?)?;
        Ok(result.removed)
    }

    /// M4.2：把上次退出时遗留的 queued/running 任务标记为 interrupted。
    pub fn jobs_reconcile_interrupted(&self, project_id: &str) -> Result<u32, CoreError> {
        let result: JobReconcileResult = decode(self.call(
            "jobs.reconcileInterrupted",
            json!({ "projectId": project_id }),
        )?)?;
        Ok(result.interrupted)
    }

    // ---- M4.3 LAN 协作记录 ----

    /// 读取本机身份；首次调用时 core 会创建设备行。
    pub fn lan_identity(&self) -> Result<LanIdentity, CoreError> {
        decode(self.call("lan.identity", json!({}))?)
    }

    /// 保存设备名（trim 后 1..60）。
    pub fn lan_save_identity(&self, name: &str) -> Result<LanDevice, CoreError> {
        let result: LanDeviceEnvelope =
            decode(self.call("lan.saveIdentity", json!({ "name": name }))?)?;
        Ok(result.device)
    }

    /// 保存账号标签；displayName 允许为空。
    pub fn lan_save_account(&self, email: &str, display_name: &str) -> Result<LanAccount, CoreError> {
        let result: LanAccountEnvelope = decode(self.call(
            "lan.saveAccount",
            json!({ "email": email, "displayName": display_name }),
        )?)?;
        result
            .account
            .ok_or_else(|| CoreError::Decode("saveAccount 未返回 account".into()))
    }

    /// 清空账号标签。
    pub fn lan_clear_account(&self) -> Result<Option<LanAccount>, CoreError> {
        let result: LanAccountEnvelope = decode(self.call("lan.clearAccount", json!({}))?)?;
        Ok(result.account)
    }

    /// 创建邀请（role 只允许 `participant`，ttlMinutes 5..1440，默认 10）。
    pub fn lan_create_invite(
        &self,
        project_id: &str,
        role: &str,
        ttl_minutes: Option<u32>,
    ) -> Result<LanInvite, CoreError> {
        let mut params = json!({ "projectId": project_id, "role": role });
        if let Some(ttl) = ttl_minutes {
            params["ttlMinutes"] = json!(ttl);
        }
        let result: LanCreateInviteResult =
            decode(self.call("lan.createInvite", params)?)?;
        Ok(result.invite)
    }

    /// 兑换邀请；成功后返回访客授权与项目标题。
    pub fn lan_redeem_invite(
        &self,
        invite_id: &str,
        code: &str,
        peer: &LanPeer,
    ) -> Result<LanRedeemResult, CoreError> {
        decode(self.call(
            "lan.redeemInvite",
            json!({ "inviteId": invite_id, "code": code, "peer": peer }),
        )?)
    }

    /// 访客保存本地授权副本。
    pub fn lan_import_grant(
        &self,
        project_id: &str,
        project_title: &str,
        grant: &LanImportGrant,
    ) -> Result<LanGrant, CoreError> {
        let result: LanGrantEnvelope = decode(self.call(
            "lan.importGrant",
            json!({
                "projectId": project_id,
                "projectTitle": project_title,
                "grant": grant,
            }),
        )?)?;
        Ok(result.grant)
    }

    /// 列出授权，新到旧；project_id 为空时列全部。
    pub fn lan_grants(&self, project_id: Option<&str>) -> Result<Vec<LanGrant>, CoreError> {
        let params = match project_id {
            Some(id) => json!({ "projectId": id }),
            None => json!({}),
        };
        let result: LanGrantsResult = decode(self.call("lan.grants", params)?)?;
        Ok(result.grants)
    }

    /// 撤销授权，幂等。
    pub fn lan_revoke_grant(
        &self,
        project_id: &str,
        grant_id: &str,
    ) -> Result<LanGrant, CoreError> {
        let result: LanGrantEnvelope = decode(self.call(
            "lan.revokeGrant",
            json!({ "projectId": project_id, "grantId": grant_id }),
        )?)?;
        Ok(result.grant)
    }

    /// 转移所有权；actor 必须是当前 owner。
    pub fn lan_transfer_ownership(
        &self,
        project_id: &str,
        to_grant_id: &str,
        actor_device_id: &str,
    ) -> Result<LanTransferResult, CoreError> {
        decode(self.call(
            "lan.transferOwnership",
            json!({
                "projectId": project_id,
                "toGrantId": to_grant_id,
                "actorDeviceId": actor_device_id,
            }),
        )?)
    }

    /// 审计事件，新到旧；limit 默认 50、上限 200。
    pub fn lan_audit(
        &self,
        project_id: Option<&str>,
        limit: Option<u32>,
    ) -> Result<Vec<LanAuditEvent>, CoreError> {
        let mut params = json!({});
        if let Some(id) = project_id {
            params["projectId"] = json!(id);
        }
        if let Some(limit) = limit {
            params["limit"] = json!(limit);
        }
        let result: LanAuditResult = decode(self.call("lan.audit", params)?)?;
        Ok(result.events)
    }

    /// M9：只读段落诊断。不写库、不建建议，刷新多少次都一样。
    pub fn editor_diagnostics(
        &self,
        project_id: &str,
        draft_id: &str,
        section_key: &str,
    ) -> Result<EditorDiagnosticsResult, CoreError> {
        decode(self.call(
            "editor.diagnostics",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "sectionKey": section_key,
            }),
        )?)
    }

    /// M9：为一节生成规则建议。core 只记 pending，不自动应用。
    pub fn editor_suggest(
        &self,
        project_id: &str,
        draft_id: &str,
        section_key: &str,
    ) -> Result<EditorSuggestResult, CoreError> {
        decode(self.call(
            "editor.suggest",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "sectionKey": section_key,
            }),
        )?)
    }

    /// M9：按状态列建议；`status` 为空表示全部（core 默认 50 条，上限 100）。
    pub fn editor_list_suggestions(
        &self,
        project_id: &str,
        draft_id: &str,
        status: Option<&str>,
    ) -> Result<EditorSuggestionList, CoreError> {
        let mut params = json!({ "projectId": project_id, "draftId": draft_id });
        if let Some(status) = status.filter(|value| !value.trim().is_empty()) {
            params["status"] = json!(status.trim());
        }
        decode(self.call("editor.listSuggestions", params)?)
    }

    /// M9：接受或拒绝一条建议。core 是唯一写草稿的一方；原文已改时返回 stale。
    pub fn editor_decide(
        &self,
        project_id: &str,
        draft_id: &str,
        suggestion_id: &str,
        decision: &str,
    ) -> Result<EditorDecideResult, CoreError> {
        decode(self.call(
            "editor.decide",
            json!({
                "projectId": project_id,
                "draftId": draft_id,
                "suggestionId": suggestion_id,
                "decision": decision,
            }),
        )?)
    }

    /// M9：段落溯源计数与逐段标记。
    pub fn editor_provenance(
        &self,
        project_id: &str,
        draft_id: &str,
    ) -> Result<EditorProvenanceResult, CoreError> {
        decode(self.call(
            "editor.provenance",
            json!({ "projectId": project_id, "draftId": draft_id }),
        )?)
    }

    /// M9：审计事件，新到旧。
    pub fn editor_events(
        &self,
        project_id: &str,
        draft_id: &str,
    ) -> Result<EditorEventsResult, CoreError> {
        decode(self.call(
            "editor.events",
            json!({ "projectId": project_id, "draftId": draft_id }),
        )?)
    }

    /// M9：草稿下拉数据源，最新在前。
    pub fn drafts_list(&self, project_id: &str) -> Result<DraftList, CoreError> {
        decode(self.call("drafts.list", json!({ "projectId": project_id }))?)
    }

    /// M9：读取完整草稿；`draft_id` 为空时 core 返回最新草稿。
    pub fn drafts_get(&self, project_id: &str, draft_id: Option<&str>) -> Result<Draft, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(id) = draft_id.filter(|id| !id.trim().is_empty()) {
            params["draftId"] = json!(id);
        }
        decode(self.call("drafts.get", params)?)
    }
    /// M10：项目本地 Git 状态；未初始化时 `initialized=false`，其余字段为空。
    pub fn vcs_status(&self, project_id: &str) -> Result<VcsStatus, CoreError> {
        decode(self.call("vcs.status", json!({ "projectId": project_id }))?)
    }

    /// M10：创建仓库、写入 `.gitignore` 与首个提交「初始化版本库」。
    pub fn vcs_init(&self, project_id: &str) -> Result<VcsStatus, CoreError> {
        decode(self.call("vcs.init", json!({ "projectId": project_id }))?)
    }

    /// M10：提交当前草稿导出；`message` 为空时由 core 使用默认文案。
    pub fn vcs_commit(
        &self,
        project_id: &str,
        message: &str,
    ) -> Result<VcsCommitResult, CoreError> {
        let mut params = json!({ "projectId": project_id });
        let message = message.trim();
        if !message.is_empty() {
            params["message"] = json!(message);
        }
        decode(self.call("vcs.commit", params)?)
    }

    /// M10：提交历史，最新在前；`limit` 为空时用 core 默认值。
    pub fn vcs_log(&self, project_id: &str, limit: Option<u32>) -> Result<VcsLog, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(limit) = limit {
            params["limit"] = json!(limit);
        }
        decode(self.call("vcs.log", params)?)
    }

    /// M10：某个提交的补丁文本。
    pub fn vcs_diff(&self, project_id: &str, hash: &str) -> Result<VcsDiff, CoreError> {
        decode(self.call("vcs.diff", json!({ "projectId": project_id, "hash": hash }))?)
    }

    /// M10：恢复草稿到指定提交。core 要求显式 `confirm:true`。
    pub fn vcs_restore(&self, project_id: &str, hash: &str) -> Result<VcsRestoreResult, CoreError> {
        decode(self.call(
            "vcs.restore",
            json!({ "projectId": project_id, "hash": hash, "confirm": true }),
        )?)
    }

    /// M10：版本控制审计事件，新到旧。
    pub fn vcs_events(&self, project_id: &str, limit: Option<u32>) -> Result<VcsEvents, CoreError> {
        let mut params = json!({ "projectId": project_id });
        if let Some(limit) = limit {
            params["limit"] = json!(limit);
        }
        decode(self.call("vcs.events", params)?)
    }

}

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, CoreError> {
    serde_json::from_value(value).map_err(|err| CoreError::Decode(format!("字段与契约不符：{err}")))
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

    /// 记录最后一次请求的 mock，用来核对发出去的方法名与 params。
    struct CapturingTransport {
        response: String,
        request: std::rc::Rc<std::cell::RefCell<String>>,
    }

    impl Transport for CapturingTransport {
        fn backend_label(&self) -> &'static str {
            "capture"
        }

        fn backend_detail(&self) -> String {
            "capture".into()
        }

        fn invoke(&self, request: &str) -> Result<String, CoreError> {
            *self.request.borrow_mut() = request.to_string();
            Ok(self.response.clone())
        }
    }

    fn capturing_client(
        response: Value,
    ) -> (
        CoreClient<CapturingTransport>,
        std::rc::Rc<std::cell::RefCell<String>>,
    ) {
        let request = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let client = CoreClient::new(CapturingTransport {
            response: envelope::response_ok("gtk-1", response),
            request: request.clone(),
        });
        (client, request)
    }

    fn sample_job(id: &str, status: &str) -> Value {
        json!({
            "id": id,
            "projectId": "p-1",
            "kind": "python",
            "title": "回归脚本",
            "scriptPath": "scripts/run.py",
            "args": ["--fast", "数据.csv"],
            "timeoutSeconds": 120,
            "artifactsDir": "jobs/1",
            "status": status,
            "exitCode": null,
            "message": "",
            "logTail": "",
            "logBytes": 0,
            "artifacts": [],
            "createdAt": "2026-11-28T09:00:00Z",
            "startedAt": null,
            "finishedAt": null,
            "updatedAt": "2026-11-28T09:00:00Z"
        })
    }

    #[test]
    fn literature_search_serializes_contract_params_and_parses_result() {
        let (client, request) = capturing_client(json!({
            "query": "digital transformation",
            "results": [{
                "title": "Digital transformation and innovation",
                "authors": ["Ada Lovelace", "Alan Turing"],
                "year": 2020,
                "venue": "Research Policy",
                "doi": "10.1016/j.respol.2020.103920",
                "abstract": "Study of …",
                "url": "https://doi.org/10.1016/j.respol.2020.103920",
                "source": "crossref"
            }],
            "reports": [
                { "source": "crossref", "status": "ok", "count": 2, "ms": 143 },
                { "source": "openalex", "status": "empty", "count": 0, "ms": 88 }
            ],
            "totalBeforeDedupe": 3,
            "duplicatesRemoved": 1
        }));

        let result = client
            .literature_search("digital transformation", &["crossref".to_string()], 5)
            .expect("应解析检索结果");
        assert_eq!(result.results.len(), 1);
        assert_eq!(
            result.results[0].authors,
            vec!["Ada Lovelace", "Alan Turing"]
        );
        assert_eq!(result.results[0].year, Some(2020));
        assert_eq!(result.results[0].abstract_text, "Study of …");
        assert_eq!(result.reports[1].status, "empty");
        assert_eq!(result.total_before_dedupe, 3);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "literature.search");
        assert_eq!(sent["params"]["query"], "digital transformation");
        assert_eq!(sent["params"]["sources"][0], "crossref");
        assert_eq!(sent["params"]["limit"], 5);
    }

    #[test]
    fn paper_import_omits_empty_optional_fields() {
        let (client, request) = capturing_client(json!({ "imported": 1, "duplicates": 0 }));
        let record = LiteratureRecord {
            title: "A paper".into(),
            authors: vec!["Ada Lovelace".into()],
            year: None,
            venue: String::new(),
            doi: None,
            abstract_text: String::new(),
            url: None,
            source: "crossref".into(),
        };
        let summary = client
            .import_papers("p1", &[record])
            .expect("应解析导入结果");
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.duplicates, 0);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.import");
        assert_eq!(sent["params"]["projectId"], "p1");
        let record = &sent["params"]["records"][0];
        assert_eq!(record["title"], "A paper");
        assert_eq!(record["authors"][0], "Ada Lovelace");
        assert_eq!(record["source"], "crossref");
        assert!(
            record.get("venue").is_none(),
            "空字符串不应出现在导入请求里"
        );
        assert!(record.get("doi").is_none());
        assert!(record.get("year").is_none());
    }

    #[test]
    fn ris_import_serializes_campus_source_and_tags() {
        let (client, request) = capturing_client(json!({ "imported": 2, "duplicates": 1 }));
        let ris = "TY  - JOUR
TI  - A paper
ER  - 
";
        let summary = client
            .import_ris("p1", ris, Some("campus"), &["Campus".to_string()])
            .expect("应解析 RIS 导入结果");
        assert_eq!(summary.imported, 2);
        assert_eq!(summary.duplicates, 1);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.importRis");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["ris"], ris);
        assert_eq!(sent["params"]["source"], "campus");
        assert_eq!(sent["params"]["tags"][0], "Campus");
    }

    #[test]
    fn ris_import_omits_blank_source_and_tags() {
        let (client, request) = capturing_client(json!({ "imported": 0, "duplicates": 0 }));
        let summary = client
            .import_ris("p1", "TY  - JOUR
ER  - 
", None, &[])
            .expect("应解析空结果");
        assert_eq!(summary, RisImport::default());

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.importRis");
        assert!(
            sent["params"].get("source").is_none(),
            "空白 source 不应出现在请求里：{}",
            sent["params"]
        );
        assert!(
            sent["params"].get("tags").is_none(),
            "空 tags 不应出现在请求里：{}",
            sent["params"]
        );
    }

    #[test]
    fn storage_error_keeps_typed_detail() {
        let raw = r#"{"id":"gtk-1","ok":false,"error":{"code":"storage_error","message":"cannot open database","data":{"dataDir":"/tmp/sciark","dbPath":"/tmp/sciark/sciark.db","storage":{"kind":"permission_denied","writable":false,"dbExists":true},"projects":[]}}}"#;
        let error = envelope::parse_response(raw, "gtk-1").expect_err("应报错");
        assert_eq!(error.code(), Some("storage_error"));
        assert!(error.is_storage_error());
        let detail = error.detail().expect("应保留 data");
        assert_eq!(detail["data"]["storage"]["kind"], "permission_denied");
        assert_eq!(detail["data"]["dbPath"], "/tmp/sciark/sciark.db");
    }

    #[test]
    fn literature_sources_deserializes_catalogue() {
        let (client, _) = capturing_client(json!({
            "sources": [
                { "id": "crossref", "name": "Crossref", "enabled": true, "campus": false },
                { "id": "campus-cnki", "name": "校园 · 知网", "enabled": false, "campus": true, "reason": "not available in native M2" }
            ]
        }));
        let sources = client.literature_sources().expect("应解析来源目录");
        assert_eq!(sources.len(), 2);
        assert!(sources[0].enabled);
        assert!(!sources[1].enabled);
        assert!(sources[1].campus);
        assert_eq!(
            sources[1].reason.as_deref(),
            Some("not available in native M2")
        );
    }

    #[test]
    fn papers_list_serializes_contract_params_and_parses_result() {
        let (client, request) = capturing_client(json!({
            "total": 3,
            "papers": [
                {
                    "id": "paper-1",
                    "title": "Digital transformation and innovation",
                    "authors": ["Ada Lovelace", "Alan Turing"],
                    "year": 2020,
                    "venue": "Research Policy",
                    "doi": "10.1016/j.respol.2020.103920",
                    "abstract": "Study of …",
                    "source": "crossref",
                    "citationCount": 42,
                    "tags": ["digital", "innovation"],
                    "addedAt": "2026-11-20T10:00:00Z"
                },
                {
                    "id": "paper-2",
                    "title": "Second paper",
                    "authors": "Grace Hopper",
                    "year": "2019",
                    "venue": "IEEE Annals",
                    "source": "openalex"
                }
            ]
        }));

        let list = client.list_papers("p1", 50, 100).expect("应解析文献库列表");
        assert_eq!(list.total, 3);
        assert_eq!(list.papers.len(), 2);
        let first = &list.papers[0];
        assert_eq!(first.authors, vec!["Ada Lovelace", "Alan Turing"]);
        assert_eq!(first.year, Some(2020));
        assert_eq!(first.doi.as_deref(), Some("10.1016/j.respol.2020.103920"));
        assert_eq!(first.abstract_text, "Study of …");
        assert_eq!(first.citation_count, 42);
        assert_eq!(first.tags, vec!["digital", "innovation"]);
        assert_eq!(first.added_at, "2026-11-20T10:00:00Z");

        // 旧/精简 payload：缺省的可选字段不应让界面崩溃。
        let second = &list.papers[1];
        assert_eq!(second.authors, vec!["Grace Hopper"]);
        assert_eq!(second.year, Some(2019));
        assert_eq!(second.citation_count, 0);
        assert!(second.tags.is_empty());
        assert!(second.doi.is_none());

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.list");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["limit"], 50);
        assert_eq!(sent["params"]["offset"], 100);
    }

    #[test]
    fn paper_list_tolerates_null_counts() {
        let list: PaperList = serde_json::from_value(json!({
            "total": null,
            "papers": [{ "id": "p1", "title": "T", "citationCount": null }]
        }))
        .expect("null 计数应退化为 0");
        assert_eq!(list.total, 0);
        assert_eq!(list.papers[0].citation_count, 0);
    }

    #[test]
    fn drafts_list_parses_camel_case_summaries() {
        let (client, request) = capturing_client(json!({
            "drafts": [
                {
                    "id": "d-2",
                    "title": "数字转型与创新生态：初稿",
                    "updatedAt": "2026-11-21T10:30:00Z",
                    "templateId": "empirical-v1",
                    "wordCount": 1234,
                    "sectionCount": 3
                },
                { "id": "d-1", "title": "旧稿", "updatedAt": "2026-11-20T08:00:00Z" }
            ]
        }));

        let list = client.list_drafts("p1").expect("应解析草稿列表");
        assert_eq!(list.drafts.len(), 2);
        assert_eq!(list.drafts[0].word_count, 1234);
        assert_eq!(list.drafts[0].section_count, 3);
        assert_eq!(list.drafts[0].template_id.as_deref(), Some("empirical-v1"));
        // 旧/精简 payload 不应让界面崩溃。
        assert_eq!(list.drafts[1].word_count, 0);
        assert_eq!(list.drafts[1].section_count, 0);
        assert!(list.drafts[1].template_id.is_none());

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.list");
        assert_eq!(sent["params"]["projectId"], "p1");
    }

    #[test]
    fn drafts_get_omits_missing_draft_id_and_parses_full_draft() {
        let (client, request) = capturing_client(json!({
            "id": "d-1",
            "projectId": "p1",
            "title": "初稿",
            "sections": [
                { "key": "intro", "title": "引言", "content": "数字转型改变了创新生态。", "wordCount": 12 },
                { "key": "methods", "title": "方法", "content": "访谈 + 问卷。" }
            ],
            "latexSource": "\\documentclass{ctexart}\n\\begin{document}\n...",
            "createdAt": "2026-11-20T08:00:00Z",
            "updatedAt": "2026-11-21T09:00:00Z",
            "wordCount": null
        }));

        let draft = client.get_draft("p1", None).expect("应解析完整草稿");
        assert_eq!(draft.id, "d-1");
        assert_eq!(draft.sections.len(), 2);
        assert_eq!(draft.sections[0].title, "引言");
        assert_eq!(draft.sections[0].word_count, Some(12));
        assert_eq!(draft.sections[1].word_count, None);
        assert_eq!(draft.word_count, None);
        assert!(draft.latex_source.contains("ctexart"));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.get");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert!(
            sent["params"].get("draftId").is_none(),
            "缺省 draftId 不应发空字符串，由 core 返回最新草稿"
        );

        // 指定 draftId 时按契约发送。
        let (client, request) = capturing_client(json!({
            "id": "d-2", "projectId": "p1", "title": "第二稿",
            "sections": [], "latexSource": ""
        }));
        let draft = client.get_draft("p1", Some("d-2")).expect("应解析草稿");
        assert_eq!(draft.title, "第二稿");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"]["draftId"], "d-2");
    }

    #[test]
    fn drafts_save_nests_draft_and_uses_contract_field_names() {
        let (client, request) = capturing_client(json!({
            "id": "d-9",
            "projectId": "p1",
            "title": "新的初稿",
            "sections": [{ "key": "intro", "title": "引言", "content": "", "wordCount": 0 }],
            "latexSource": "\\section{引言}",
            "createdAt": "2026-11-21T10:00:00Z",
            "updatedAt": "2026-11-21T10:00:01Z",
            "wordCount": 0
        }));

        let input = DraftSaveInput {
            id: None,
            title: "新的初稿".into(),
            sections: vec![
                DraftSection::new("intro", "引言", ""),
                DraftSection::new("methods", "方法", "半结构访谈。"),
            ],
            latex_source: "\\section{引言}".into(),
            template_id: None,
        };
        let draft = client.save_draft("p1", &input).expect("应解析保存结果");
        assert_eq!(draft.id, "d-9");
        assert_eq!(draft.word_count, Some(0));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.save");
        assert_eq!(sent["params"]["projectId"], "p1");
        let payload = &sent["params"]["draft"];
        assert_eq!(payload["title"], "新的初稿");
        assert_eq!(payload["latexSource"], "\\section{引言}");
        assert_eq!(payload["sections"][1]["content"], "半结构访谈。");
        assert!(
            payload.get("id").is_none(),
            "新建草稿不应发 id，core 会生成"
        );
        assert!(
            payload["sections"][0].get("wordCount").is_none(),
            "客户端不应把本地的空字数写回 core"
        );
    }

    #[test]
    fn draft_save_input_rejects_blank_title_and_keeps_template() {
        let draft = Draft {
            id: "d-1".into(),
            template_id: Some("empirical-v1".into()),
            ..Draft::default()
        };
        let input = DraftSaveInput::from_draft(
            &draft,
            "   ",
            vec![DraftSection::new("intro", "引言", "")],
            "",
        );
        assert_eq!(input.title, "未命名草稿");
        assert_eq!(input.template_id.as_deref(), Some("empirical-v1"));
        assert_eq!(input.id.as_deref(), Some("d-1"));

        // 章节的字数只在响应里出现；请求中缺省即省略。
        let section = serde_json::to_value(&input.sections[0]).expect("章节应可序列化");
        assert_eq!(section["title"], "引言");
        assert!(section.get("wordCount").is_none());
    }

    #[test]
    fn latex_status_parses_available_and_unavailable_payloads() {
        let (client, request) = capturing_client(json!({
            "available": true,
            "engine": "tectonic",
            "binary": "/home/blueice/.local/bin/tectonic",
            "cacheDir": "/tmp/sciark-data/tectonic-cache",
            "reason": null
        }));
        let status = client.latex_status().expect("应解析排版引擎状态");
        assert!(status.available);
        assert_eq!(status.engine.as_deref(), Some("tectonic"));
        assert_eq!(
            status.binary.as_deref(),
            Some("/home/blueice/.local/bin/tectonic")
        );
        assert!(status.reason.is_none());
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "latex.status");
        assert_eq!(sent["params"], json!({}));

        let status: LatexStatus = serde_json::from_value(json!({
            "available": false,
            "engine": "tectonic",
            "binary": null,
            "cacheDir": "/tmp/sciark-data/tectonic-cache",
            "reason": "SCIARK_TECTONIC 指向的文件不可执行"
        }))
        .expect("不可用状态也应可解析");
        assert!(!status.available);
        assert_eq!(
            status.reason.as_deref(),
            Some("SCIARK_TECTONIC 指向的文件不可执行")
        );
    }

    #[test]
    fn latex_compile_parses_result_and_omits_blank_document_id() {
        let (client, request) = capturing_client(json!({
            "compiled": true,
            "engine": "tectonic",
            "pdfBase64": "JVBERi0xLjQK",
            "log": "note: Running TeX …",
            "errors": [
                { "line": 12, "message": "Undefined control sequence." },
                { "message": "! Emergency stop." }
            ],
            "durationMs": 1234
        }));
        let result = client
            .latex_compile("\\documentclass{article}", None)
            .expect("应解析编译结果");
        assert!(result.compiled);
        assert_eq!(result.pdf_base64.as_deref(), Some("JVBERi0xLjQK"));
        assert_eq!(result.errors.len(), 2);
        assert_eq!(result.errors[0].line, Some(12));
        assert_eq!(result.errors[1].line, None);
        assert_eq!(result.duration_ms, Some(1234));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "latex.compile");
        assert_eq!(sent["params"]["source"], "\\documentclass{article}");
        assert!(
            sent["params"].get("documentId").is_none(),
            "没有草稿时不发空的 documentId"
        );

        // 失败编译是成功传输：compiled=false，没有 pdfBase64。
        let (client, request) = capturing_client(json!({
            "compiled": false,
            "engine": "tectonic",
            "log": "error: main.tex:3: Undefined control sequence.",
            "errors": [{ "line": 3, "message": "Undefined control sequence." }],
            "durationMs": 800
        }));
        let result = client
            .latex_compile("\\begin{document}", Some("d-1"))
            .expect("编译失败也应返回结构化结果");
        assert!(!result.compiled);
        assert!(result.pdf_base64.is_none());
        assert_eq!(result.errors[0].line, Some(3));
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"]["documentId"], "d-1");
    }

    // ---- M3.2 ------------------------------------------------------------
    //
    // 这里的 payload 直接取自 platforms/shared/native-m3_2.sample.json：它是
    // Windows / Android / GTK 三个客户端共用的参考数据，用它核对客户端既能保证
    // camelCase 字段名，也能保证请求参数（尤其 `papers.bibtex` 的 `ids`）与契约一致。

    /// M3.2 参考 payload（跨平台共享）。
    const M32_SAMPLE: &str = include_str!("../../../../shared/native-m3_2.sample.json");

    fn sample_example(name: &str) -> Value {
        let sample: Value = serde_json::from_str(M32_SAMPLE).expect("参考 payload 应是 JSON");
        let value = &sample["examples"][name];
        assert!(!value.is_null(), "参考 payload 缺少 examples.{name}");
        value.clone()
    }

    #[test]
    fn draft_templates_parse_the_shared_reference_payload() {
        let (client, request) = capturing_client(sample_example("templates"));
        let templates = client.draft_templates().expect("应解析模板列表");
        assert_eq!(templates.len(), 4);
        assert_eq!(templates[0].id, "article-en");
        assert_eq!(templates[1].id, "ctexart-zh");
        assert_eq!(templates[2].id, "report");
        assert_eq!(templates[3].id, "ieee");
        assert_eq!(templates[1].name, "中文期刊论文");
        assert_eq!(templates[1].language, "zh");
        assert_eq!(
            templates[1].section_titles,
            vec!["摘要", "引言", "方法", "结果", "讨论", "结论"]
        );
        assert!(templates[0].latex_source.contains("\\begin{document}"));
        assert!(!templates[0].description.trim().is_empty());

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.templates");
        assert_eq!(sent["params"], json!({}));
    }

    #[test]
    fn draft_versions_and_snapshot_follow_contract() {
        let (client, request) = capturing_client(sample_example("versions"));
        let versions = client.draft_versions("p1", "d-1").expect("应解析版本历史");
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].label, "结构调整");
        assert_eq!(versions[0].title, "数字转型与创新生态（修订）");
        assert_eq!(versions[0].word_count, 20);
        assert_eq!(versions[1].label, "初稿");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.versions");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["draftId"], "d-1");

        let (client, request) = capturing_client(sample_example("snapshot"));
        let version = client
            .snapshot_draft("p1", "d-1", Some("  初稿  "))
            .expect("应解析快照");
        assert_eq!(version.label, "初稿");
        assert_eq!(version.word_count, 18);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.snapshot");
        assert_eq!(sent["params"]["label"], "初稿", "标签应按契约去掉首尾空白");

        // 空白标签交给 core 生成「未命名快照」：请求里不出现空字符串。
        let (client, request) = capturing_client(sample_example("snapshot"));
        let _ = client
            .snapshot_draft("p1", "d-1", Some("   "))
            .expect("应解析快照");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert!(sent["params"].get("label").is_none());

        let (client, request) = capturing_client(sample_example("restore"));
        let draft = client
            .restore_draft("p1", "d-1", "v-1")
            .expect("应解析恢复结果");
        assert_eq!(draft.id, "c6e29f1e-2fd4-4784-b081-86f5728448f7");
        assert_eq!(draft.title, "数字转型与创新生态");
        assert_eq!(draft.template_id.as_deref(), Some("ctexart-zh"));
        assert_eq!(draft.sections.len(), 2);
        assert_eq!(draft.sections[0].word_count, Some(11));
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.restore");
        assert_eq!(sent["params"]["versionId"], "v-1");
    }

    #[test]
    fn papers_bibtex_sends_ids_and_parses_thebibliography() {
        let (client, request) = capturing_client(sample_example("bibtex"));
        let result = client
            .papers_bibtex("p1", &["a".to_string(), "b".to_string()])
            .expect("应解析 BibTeX");
        assert_eq!(result.entries.len(), 2);
        assert_eq!(
            result.entries[0].paper_id,
            "88e657ef-945b-4199-8e22-295f445cfb2b"
        );
        assert_eq!(result.entries[0].key, "lovelace2024a");
        assert_eq!(result.entries[1].key, "hopper2023conference");
        assert!(result.entries[0]
            .bibtex
            .starts_with("@article{lovelace2024a,"));
        assert!(result
            .thebibliography
            .starts_with("\\begin{thebibliography}{200}"));
        assert!(result
            .thebibliography
            .contains("\\bibitem{hopper2023conference}"));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.bibtex");
        assert_eq!(sent["params"]["ids"], json!(["a", "b"]));
        assert!(
            sent["params"].get("paperIds").is_none(),
            "契约字段是 ids；客户端曾误发 paperIds"
        );
    }

    // ---- M3.3 ------------------------------------------------------------
    //
    // 同样使用跨平台共享的参考 payload：camelCase 字段名、`marker` 的 `[P<n>]`
    // 形状以及 `drafts.deleteCitation` 的 `{deleted, citations}` 都由它固定下来。

    /// M3.3 参考 payload（跨平台共享）。
    const M33_SAMPLE: &str = include_str!("../../../../shared/native-m3_3.sample.json");

    fn m33_example(name: &str) -> Value {
        let sample: Value = serde_json::from_str(M33_SAMPLE).expect("M3.3 参考 payload 应是 JSON");
        let value = &sample["examples"][name];
        assert!(!value.is_null(), "M3.3 参考 payload 缺少 examples.{name}");
        value.clone()
    }

    #[test]
    fn draft_citations_parse_the_shared_m33_payload() {
        let (client, request) = capturing_client(m33_example("citations"));
        let nodes = client.draft_citations("p1", "d-1").expect("应解析引用列表");
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].marker, "[P1]");
        assert_eq!(nodes[0].paper_id, "88e657ef-945b-4199-8e22-295f445cfb2b");
        assert_eq!(nodes[0].key, "lovelace2024a");
        assert_eq!(nodes[0].prefix, "see ");
        assert_eq!(nodes[0].suffix, "");
        assert_eq!(nodes[0].locator, "p. 12");
        assert_eq!(nodes[0].created_at, "2026-11-24T09:20:11.058Z");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.citations");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["draftId"], "d-1");

        // `{annotations: [], citations: []}` 也是合法返回：空列表不是错误，
        // 界面显示「尚未插入结构化引用」，另外的字段被忽略。
        let (client, _) = capturing_client(m33_example("empty"));
        assert!(client
            .draft_citations("p1", "d-1")
            .expect("空列表应解析成功")
            .is_empty());
    }

    #[test]
    fn save_citation_posts_camel_case_node_and_returns_the_new_list() {
        let (client, request) = capturing_client(m33_example("saveCitation"));
        let mut node = CitationNode::for_paper("88e657ef-945b-4199-8e22-295f445cfb2b", "[P1]");
        node.key = "lovelace2024a".into();
        node.prefix = "see ".into();
        node.locator = "p. 12".into();
        let saved = client
            .save_citation("p1", "d-1", &node)
            .expect("应解析保存结果");
        assert_eq!(saved.citation.id, "b9a1f0c5-62a3-4fd4-9d7b-1c0e2f3a4b5c");
        assert_eq!(saved.citation.marker, "[P1]");
        assert_eq!(saved.citation.created_at, "2026-11-24T09:20:11.058Z");
        assert_eq!(saved.citations.len(), 1, "core 回传该草稿的最新列表");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.saveCitation");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["draftId"], "d-1");
        let citation = &sent["params"]["citation"];
        assert_eq!(citation["paperId"], "88e657ef-945b-4199-8e22-295f445cfb2b");
        assert_eq!(citation["marker"], "[P1]");
        assert_eq!(citation["locator"], "p. 12");
        assert_eq!(citation["prefix"], "see ");
        assert!(
            citation.get("id").is_none(),
            "新建时不应把空 id 发给 core：{}",
            citation
        );
        assert!(
            citation.get("createdAt").is_none(),
            "createdAt 由 core 生成，客户端不伪造"
        );
        assert!(
            citation.get("paper_id").is_none(),
            "契约字段是 camelCase 的 paperId"
        );
    }

    #[test]
    fn delete_citation_returns_deleted_flag_and_refreshed_list() {
        let (client, request) = capturing_client(m33_example("deleteCitation"));
        let result = client
            .delete_citation("p1", "d-1", "b9a1f0c5-62a3-4fd4-9d7b-1c0e2f3a4b5c")
            .expect("应解析删除结果");
        assert!(result.deleted);
        assert!(result.citations.is_empty(), "删除后列表应刷新为空");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.deleteCitation");
        assert_eq!(sent["params"]["draftId"], "d-1");
        assert_eq!(sent["params"]["id"], "b9a1f0c5-62a3-4fd4-9d7b-1c0e2f3a4b5c");
    }

    // ---- M3.4 ------------------------------------------------------------
    //
    // 共享参考 payload 固定了 M3.4 的字段：`drafts.bibliography` 的
    // `{entries, latex, plainText, missingPapers}`、`drafts.renumberCitations` 的
    // 数字型 `from`/`to`，以及 `papers.annotatedPdf` 的 `includedPages`。

    /// M3.4 参考 payload（跨平台共享）。
    const M34_SAMPLE: &str = include_str!("../../../../shared/native-m3_4.sample.json");

    fn m34_example(name: &str) -> Value {
        let sample: Value = serde_json::from_str(M34_SAMPLE).expect("M3.4 参考 payload 应是 JSON");
        let value = &sample["examples"][name];
        assert!(!value.is_null(), "M3.4 参考 payload 缺少 examples.{name}");
        value.clone()
    }

    #[test]
    fn bibliography_parses_the_shared_m34_payload() {
        let (client, request) = capturing_client(m34_example("bibliography"));
        let result = client
            .draft_bibliography("p1", "d-1")
            .expect("应解析参考文献");
        assert_eq!(result.entries.len(), 2);
        assert_eq!(result.entries[0].marker, "[P2]");
        assert_eq!(result.entries[0].authors, "Grace Hopper");
        assert_eq!(result.entries[0].year, Some(2023));
        assert_eq!(result.entries[0].doi, "10.1145/1234567.1234568");
        assert_eq!(result.entries[0].aliases, vec!["[P4]".to_string()]);
        // `url: null` 不能把整条参考文献打成解析错误。
        assert_eq!(result.entries[0].url, "");
        assert_eq!(result.entries[1].marker, "[P7]");
        assert_eq!(result.entries[1].year, Some(2024));
        assert!(result.missing_papers.is_empty());
        assert!(result.latex.starts_with("\\begin{thebibliography}{99}"));
        assert!(result.latex.ends_with("\\end{thebibliography}"));
        assert!(result.plain_text.starts_with("[1] Grace Hopper."));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.bibliography");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["draftId"], "d-1");
    }

    #[test]
    fn bibliography_missing_title_payload_is_readable() {
        let (client, _) = capturing_client(m34_example("bibliographyMissingTitle"));
        let result = client
            .draft_bibliography("p1", "d-1")
            .expect("缺题名的条目也应解析");
        assert_eq!(
            result.missing_papers,
            vec!["88e657ef-945b-4199-8e22-295f445cfb2b".to_string()]
        );
        assert_eq!(result.entries[0].year, None);
        assert_eq!(result.entries[0].doi, "");
        assert!(result.entries[0]
            .key
            .starts_with("p88e657ef-945b-4199-8e22-295f445cfb2b"));

        // 正文没有任何引用时 core 返回空 entries + 空的 thebibliography。
        let (client, _) = capturing_client(m34_example("emptyBibliography"));
        let empty = client
            .draft_bibliography("p1", "d-1")
            .expect("空参考文献应解析");
        assert!(empty.entries.is_empty());
        assert!(empty.latex.contains("thebibliography"));
    }

    #[test]
    fn renumber_citations_parse_numeric_mapping_and_orphans() {
        let (client, request) = capturing_client(m34_example("renumberCitations"));
        let text = "Section 1 [P7] ...";
        let result = client
            .renumber_citations("p1", "d-1", text)
            .expect("应解析重新编号结果");
        assert!(result.changed);
        assert_eq!(result.mapping.len(), 3);
        assert_eq!(result.mapping[0].from_marker, 7);
        assert_eq!(result.mapping[0].to, 1);
        assert_eq!(result.mapping[0].id, "b9a1f0c5-62a3-4fd4-9d7b-1c0e2f3a4b5c");
        assert_eq!(result.orphans, vec!["[P9]".to_string()]);
        assert!(result.text.contains("[P1]"));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "drafts.renumberCitations");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["draftId"], "d-1");
        assert_eq!(sent["params"]["text"], text);

        // 只有孤立标记时 changed=false，客户端据此不写回、不保存。
        let (client, _) = capturing_client(m34_example("renumberCitationsOrphansOnly"));
        let result = client
            .renumber_citations("p1", "d-1", "Only orphans here: [P9] and [P12].")
            .expect("应解析");
        assert!(!result.changed);
        assert_eq!(result.orphans.len(), 2);
    }

    #[test]
    fn annotated_pdf_sends_page_options_and_parses_included_pages() {
        let (client, request) = capturing_client(m34_example("annotatedPdf"));
        let export = client
            .paper_annotated_pdf("p1", "paper-1", &[3, 1], true)
            .expect("应解析导出结果");
        assert_eq!(export.pages, 2);
        assert_eq!(export.annotations, 2);
        assert_eq!(export.included_pages, vec![3, 1]);
        assert!(export.path.ends_with("-annotated.pdf"));

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.annotatedPdf");
        assert_eq!(sent["params"]["paperId"], "paper-1");
        assert_eq!(sent["params"]["pages"], json!([3, 1]));
        assert_eq!(sent["params"]["includeNotes"], true);

        // 全文导出：pages 不出现，includedPages 为空数组。
        let (client, request) = capturing_client(m34_example("annotatedPdfFull"));
        let full = client
            .paper_annotated_pdf("p1", "paper-1", &[], false)
            .expect("全文导出应解析");
        assert_eq!(full.pages, 12);
        assert!(full.included_pages.is_empty());
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert!(sent["params"].get("pages").is_none(), "全部页时不发 pages");
        assert_eq!(sent["params"]["includeNotes"], false);

        // 0.10.0 的旧 core 不返回 includedPages，也不能当成错误。
        let (client, _) = capturing_client(json!({
            "path": "/tmp/x-annotated.pdf",
            "pages": 1,
            "annotations": 0
        }));
        let legacy = client
            .paper_annotated_pdf("p1", "paper-1", &[], true)
            .expect("缺 includedPages 的旧返回应可解析");
        assert!(legacy.included_pages.is_empty());
    }

    #[test]
    fn import_pdf_sends_contract_params_and_parses_the_attachment() {
        let (client, request) = capturing_client(json!({
            "paperId": "b1f0c3d4-1111-4222-8333-944455556666",
            "title": "A Study of Things",
            "hasPdf": true,
            "pdfSize": 1572864,
            "duplicate": false
        }));
        let result = client
            .import_pdf(
                "p1",
                "/tmp/A Study of Things.pdf",
                Some("  A Study of Things  "),
            )
            .expect("应解析 PDF 导入结果");
        assert_eq!(result.paper_id, "b1f0c3d4-1111-4222-8333-944455556666");
        assert_eq!(result.title, "A Study of Things");
        assert!(result.has_pdf);
        assert_eq!(result.pdf_size, 1_572_864);
        assert!(!result.duplicate);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.importPdf");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["sourcePath"], "/tmp/A Study of Things.pdf");
        // title 会 trim 后再发送；authors/year/doi 是可选项，不传就不出现。
        assert_eq!(sent["params"]["title"], "A Study of Things");
        for absent in ["authors", "year", "doi"] {
            assert!(
                sent["params"].get(absent).is_none(),
                "{absent} 没有填就不该出现在请求里"
            );
        }
    }

    #[test]
    fn import_pdf_drops_a_blank_title_so_core_can_derive_one() {
        let (client, request) = capturing_client(json!({ "paperId": "p9", "hasPdf": true }));
        let result = client
            .import_pdf("p1", "/tmp/scan.pdf", Some("   "))
            .expect("应解析 PDF 导入结果");
        // 精简 payload：缺省字段退化为空/false，而不是解析失败。
        assert_eq!(result.title, "");
        assert_eq!(result.pdf_size, 0);
        assert!(!result.duplicate);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert!(sent["params"].get("title").is_none());
    }

    #[test]
    fn papers_pdf_parses_path_size_and_file_name() {
        let (client, request) = capturing_client(json!({
            "path": "/home/blueice/.local/share/sciark/attachments/p1/b1f0c3d4.pdf",
            "size": 204800,
            "fileName": "b1f0c3d4.pdf"
        }));
        let file = client
            .paper_pdf("p1", "paper-1")
            .expect("应解析 PDF 文件信息");
        assert_eq!(
            file.path,
            "/home/blueice/.local/share/sciark/attachments/p1/b1f0c3d4.pdf"
        );
        assert_eq!(file.size, 204_800);
        assert_eq!(file.file_name, "b1f0c3d4.pdf");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "papers.pdf");
        assert_eq!(sent["params"]["projectId"], "p1");
        assert_eq!(sent["params"]["paperId"], "paper-1");
    }

    #[test]
    fn papers_list_reads_pdf_columns_and_defaults_for_old_core() {
        let list: PaperList = serde_json::from_value(json!({
            "total": 2,
            "papers": [
                { "id": "p1", "title": "有附件", "hasPdf": true, "pdfSize": 1048576 },
                { "id": "p2", "title": "旧 core 记录" }
            ]
        }))
        .expect("应解析含 PDF 列的文献库");
        assert!(list.papers[0].has_pdf);
        assert_eq!(list.papers[0].pdf_size, Some(1_048_576));
        // 旧 core 不返回 hasPdf/pdfSize：按「没有附件」处理，而不是解析失败。
        assert!(!list.papers[1].has_pdf);
        assert!(list.papers[1].pdf_size.is_none());
    }

    /// M2.2 的官方参考负载（`platforms/shared/native-m2_2.sample.json`）。
    /// 客户端必须原样吃下 new / duplicate / papers.pdf / legacy 四种形态。
    #[test]
    fn pdf_payloads_match_the_shared_reference_contract() {
        const SAMPLE: &str = include_str!("../../../../shared/native-m2_2.sample.json");
        let sample: Value = serde_json::from_str(SAMPLE).expect("样例负载是 JSON");
        let example = |name: &str| sample["examples"][name].clone();

        let new: PdfImport =
            serde_json::from_value(example("papers.importPdf.new")).expect("应解析新建导入结果");
        assert_eq!(new.paper_id, "3f0f9b7c-4e2a-4a5e-8a1d-1c2b3d4e5f60");
        assert_eq!(new.title, "Attention Is All You Need");
        assert!(new.has_pdf);
        assert_eq!(new.pdf_size, 524_288);
        assert!(!new.duplicate);

        let duplicate: PdfImport = serde_json::from_value(example("papers.importPdf.duplicate"))
            .expect("应解析重复导入结果");
        assert!(duplicate.duplicate);
        // 重复导入挂到同一条文献记录上，UI 因此不会多出一行。
        assert_eq!(duplicate.paper_id, new.paper_id);

        let file: PdfFile =
            serde_json::from_value(example("papers.pdf")).expect("应解析 papers.pdf 结果");
        assert_eq!(file.size, 524_288);
        assert_eq!(file.file_name, "3f0f9b7c-4e2a-4a5e-8a1d-1c2b3d4e5f60.pdf");
        assert!(
            file.path.ends_with(&file.file_name),
            "附件路径应指向返回的文件名：{}",
            file.path
        );

        let list: PaperList =
            serde_json::from_value(example("papers.list")).expect("应解析含附件的文献库");
        assert_eq!(list.total, 1);
        assert!(list.papers[0].has_pdf);
        assert_eq!(list.papers[0].pdf_size, Some(524_288));
        assert_eq!(list.papers[0].source, "pdf");

        // legacy：core 明确给 false/0，客户端必须按「没有附件」渲染徽标。
        let legacy: PaperList =
            serde_json::from_value(example("papers.list.legacy")).expect("应解析旧记录");
        assert!(!legacy.papers[0].has_pdf);
        assert_eq!(legacy.papers[0].pdf_size, Some(0));
    }
    #[test]
    fn campus_sources_deserialize_catalogue() {
        let (client, _) = capturing_client(json!({
            "sources": [
                { "id": "campus-db-1", "label": "Web of Science", "group": "foreign", "searchUrl": "http://webofscience.clarivate.cn/", "manual": false },
                { "id": "campus-db-8", "label": "DDS", "group": "foreign", "searchUrl": null, "manual": true }
            ]
        }));
        let sources = client.campus_sources().expect("应解析校园源目录");
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].label, "Web of Science");
        assert_eq!(
            sources[0].search_url.as_deref(),
            Some("http://webofscience.clarivate.cn/")
        );
        assert!(sources[1].manual);
    }

    // ---- M2.4 / M2.5 ------------------------------------------------------

    /// M2.4 共享参考负载；与 WinUI/Android 使用同一份注册表响应。
    const M24_SAMPLE: &str = include_str!("../../../../shared/native-m2_4.sample.json");

    #[test]
    fn campus_school_search_uses_the_shared_m2_4_sample() {
        let sample: Value = serde_json::from_str(M24_SAMPLE).expect("M2.4 参考负载应是 JSON");
        let (client, request) =
            capturing_client(sample["examples"]["campus.searchSchools"].clone());

        let result = client
            .search_campus_schools("青岛科技", 5)
            .expect("应解析 campus.searchSchools");
        assert_eq!(result.total, 2);
        assert_eq!(result.schools[0].name, "青岛科技大学");
        assert_eq!(result.schools[0].vpn_host, "wvpn.qust.edu.cn");
        assert_eq!(result.schools[0].vpn_product, "网瑞达 WebVPN (wengine)");
        assert_eq!(result.schools[0].entry_count, 30);
        assert_eq!(result.schools[0].access, "webvpn");
        assert_eq!(result.schools[0].access_label(), "WebVPN");
        assert_eq!(result.schools[1].access_label(), "无认证");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.searchSchools");
        assert_eq!(sent["params"], json!({ "query": "青岛科技", "limit": 5 }));
    }

    #[test]
    fn campus_selection_and_apply_follow_the_contract_shape() {
        let (client, request) = capturing_client(json!({ "school": null }));
        assert!(client
            .selected_campus_school()
            .expect("应解析未选校状态")
            .is_none());
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.selectedSchool");
        assert_eq!(sent["params"], json!({}));

        let selection = json!({
            "name": "青岛科技大学",
            "roots": ["qust.edu.cn"],
            "vpnHost": "wvpn.qust.edu.cn",
            "vpnType": "wengine",
            "vpnLogin": "https://wvpn.qust.edu.cn/login",
            "carsiIdp": "https://idp.qust.edu.cn/idp/shibboleth",
            "templates": {
                "campus-db-1": "https://wvpn.qust.edu.cn/https/abc/wos/woscc/basic-search",
                "cnki": "https://wvpn.qust.edu.cn/https/abc/?kw={q}"
            },
            "entries": { "web_of_science": "https://wvpn.qust.edu.cn/https/abc/" },
            "derivedAt": "2026-11-22T00:00:00.000Z"
        });
        let (client, request) = capturing_client(json!({
            "school": selection,
            "settings": { "profiles": [] }
        }));
        let applied = client
            .apply_campus_school("青岛科技大学")
            .expect("应解析 campus.applySchool");
        assert_eq!(applied.name, "青岛科技大学");
        assert_eq!(applied.vpn_type, "wengine");
        assert_eq!(applied.derived_count(), 2);
        assert_eq!(
            applied.template("campus-db-1"),
            Some("https://wvpn.qust.edu.cn/https/abc/wos/woscc/basic-search")
        );
        assert_eq!(applied.template("campus-db-2"), None);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.applySchool");
        assert_eq!(sent["params"], json!({ "name": "青岛科技大学" }));
    }

    const VALID_PAGE_SCHEMA: &str = r#"{
        "id": "",
        "school": "青岛科技大学",
        "source": "campus-db-1",
        "platformId": "web_of_science",
        "url": "https://wvpn.qust.edu.cn/https/abc/wos/woscc/basic-search",
        "title": "Web of Science",
        "queryInputSelector": "input#search-q",
        "submitSelector": "form#search-form button[type=submit]",
        "itemSelector": "div.result-item",
        "titleSelector": "a.title",
        "linkSelector": "a.title",
        "authorsSelector": "span.authors",
        "yearSelector": "span.year",
        "venueSelector": "span.venue",
        "abstractSelector": "div.abstract",
        "nextPageSelector": "a.next-page",
        "generatedBy": "user",
        "confidence": 1.0,
        "aiModel": "",
        "capturedAt": "2026-11-22T00:00:00.000Z",
        "notes": "手工编辑"
    }"#;

    #[test]
    fn page_schema_parser_accepts_the_contract_shape_and_trims_selectors() {
        let schema = parse_campus_page_schema(VALID_PAGE_SCHEMA).expect("规则应通过校验");
        assert_eq!(schema.school, "青岛科技大学");
        assert_eq!(schema.query_input_selector, "input#search-q");
        assert_eq!(schema.generated_by, "user");
        assert_eq!(schema.confidence, 1.0);

        let mut value: Value = serde_json::from_str(VALID_PAGE_SCHEMA).expect("规则是 JSON");
        value["itemSelector"] = json!("x".repeat(CAMPUS_PAGE_MAX_SELECTOR + 50));
        let trimmed = parse_campus_page_schema(&value.to_string()).expect("超长选择器应被裁剪");
        assert_eq!(
            trimmed.item_selector.chars().count(),
            CAMPUS_PAGE_MAX_SELECTOR
        );
    }

    #[test]
    fn page_schema_parser_reports_every_missing_or_invalid_field() {
        let mut value: Value = serde_json::from_str(VALID_PAGE_SCHEMA).expect("规则是 JSON");
        value
            .as_object_mut()
            .expect("对象")
            .remove("nextPageSelector");
        value["generatedBy"] = json!("magic");
        value["confidence"] = json!(1.5);
        value["itemSelector"] = json!("");
        let errors = parse_campus_page_schema(&value.to_string()).expect_err("应报告错误");
        let joined = errors.join("\n");
        assert!(joined.contains("缺少字段 nextPageSelector"), "{joined}");
        assert!(joined.contains("generatedBy"), "{joined}");
        assert!(joined.contains("confidence 必须在 0.0–1.0"), "{joined}");
        assert!(joined.contains("itemSelector 不能为空"), "{joined}");

        let without_confidence = VALID_PAGE_SCHEMA.replace("\"confidence\": 1.0,", "");
        let errors = parse_campus_page_schema(&without_confidence).expect_err("应缺字段报错");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("缺少字段 confidence")),
            "{errors:?}"
        );
        assert!(
            parse_campus_page_schema("not json").is_err(),
            "非 JSON 应报错"
        );
    }

    #[test]
    fn page_schema_calls_serialize_contract_methods_and_params() {
        let schema: CampusPageSchema =
            parse_campus_page_schema(VALID_PAGE_SCHEMA).expect("规则应通过校验");

        let (client, request) = capturing_client(json!({ "schemas": [schema.clone()] }));
        let list = client.campus_page_schemas().expect("应解析规则列表");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].source, "campus-db-1");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.pageSchemas");
        assert_eq!(sent["params"], json!({}));

        let saved_json = json!({
            "schema": {
                "id": "rule-1",
                "school": "青岛科技大学",
                "source": "campus-db-1",
                "platformId": "web_of_science",
                "url": "https://wvpn.qust.edu.cn/https/abc/wos/woscc/basic-search",
                "title": "Web of Science",
                "queryInputSelector": "input#search-q",
                "submitSelector": "form#search-form button[type=submit]",
                "itemSelector": "div.result-item",
                "titleSelector": "a.title",
                "linkSelector": "a.title",
                "authorsSelector": "span.authors",
                "yearSelector": "span.year",
                "venueSelector": "span.venue",
                "abstractSelector": "div.abstract",
                "nextPageSelector": "a.next-page",
                "generatedBy": "user",
                "confidence": 1.0,
                "aiModel": "",
                "capturedAt": "2026-11-22T00:00:00.000Z",
                "notes": "手工编辑"
            },
            "schemas": []
        });
        let (client, request) = capturing_client(saved_json);
        let (saved, all) = client
            .save_campus_page_schema(&schema)
            .expect("应解析保存结果");
        assert_eq!(saved.id, "rule-1");
        assert!(all.is_empty());
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.savePageSchema");
        assert_eq!(sent["params"]["schema"]["generatedBy"], "user");
        assert_eq!(
            sent["params"]["schema"]["queryInputSelector"],
            "input#search-q"
        );

        let (client, request) = capturing_client(json!({
            "deleted": true,
            "schemas": []
        }));
        let deleted = client
            .delete_campus_page_schema("rule-1")
            .expect("应解析删除结果");
        assert!(deleted.deleted);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.deletePageSchema");
        assert_eq!(sent["params"], json!({ "id": "rule-1" }));

        let probe = json!({
            "url": "https://wvpn.qust.edu.cn/https/abc/wos/woscc/basic-search",
            "title": "Web of Science",
            "source": "campus-db-1",
            "platformId": "web_of_science",
            "loginWall": false,
            "captcha": false,
            "forms": [],
            "candidates": [],
            "text": "",
            "capturedAt": "2026-11-22T00:00:00.000Z"
        });
        let (client, request) = capturing_client(json!({
            "schema": schema,
            "confidence": 0.7,
            "notes": "网页表单提供了查询框"
        }));
        let proposal = client
            .propose_campus_page_schema(&probe)
            .expect("应解析启发式规则");
        assert_eq!(proposal.confidence, 0.7);
        assert_eq!(
            proposal.schema.as_ref().expect("schema").generated_by,
            "user"
        );
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "campus.proposePageSchema");
        assert_eq!(sent["params"]["probe"]["url"], probe["url"]);
    }

    /// `platforms/shared/native-m2_5.sample.json` 是真实 core 0.9.0 的响应。
    /// 这里用它锁定客户端类型与本地校验器，避免共享契约样例漂移。
    #[test]
    fn shared_m2_5_sample_round_trips_page_schema_types() {
        const SAMPLE: &str = include_str!("../../../../shared/native-m2_5.sample.json");
        let sample: Value = serde_json::from_str(SAMPLE).expect("M2.5 样例应为 JSON");

        let request_schema = &sample["requests"]["campus.savePageSchema"]["schema"];
        let parsed = parse_campus_page_schema(&request_schema.to_string())
            .expect("共享样例中的规则应通过本地校验");
        assert_eq!(parsed.id, "page-075432d3841a156f");
        assert_eq!(parsed.generated_by, "heuristic");
        assert!((parsed.confidence - 0.9).abs() < f64::EPSILON);
        assert!(parsed.item_selector.contains("search-results-item"));
        assert_eq!(parsed.link_selector, "div.search-results-item a");

        let proposal: CampusPageProposal =
            serde_json::from_value(sample["examples"]["campus.proposePageSchema"].clone())
                .expect("应解析共享 propose 样例");
        let proposed = proposal.schema.expect("propose 样例应带规则");
        assert_eq!(proposed.id, parsed.id);
        assert_eq!(proposed.generated_by, "heuristic");
        assert!((0.2..=0.9).contains(&proposal.confidence));
        assert!(!proposal.notes.is_empty());

        let listed: CampusPageSchemas =
            serde_json::from_value(sample["examples"]["campus.pageSchemas"].clone())
                .expect("应解析共享 pageSchemas 样例");
        assert!(listed.schemas.is_empty());

        let saved: CampusPageSaveResult =
            serde_json::from_value(sample["examples"]["campus.savePageSchema"].clone())
                .expect("应解析共享 save 样例");
        assert_eq!(saved.schema.expect("save 样例应带规则").id, parsed.id);
        assert_eq!(saved.schemas.len(), 1);
        assert_eq!(saved.schemas[0].id, parsed.id);

        let deleted: CampusPageDeleteResult =
            serde_json::from_value(sample["examples"]["campus.deletePageSchema"].clone())
                .expect("应解析共享 delete 样例");
        assert!(deleted.deleted);
        assert!(deleted.schemas.is_empty());
    }

    #[test]
    fn ai_settings_rpc_parses_defaults_and_camel_case() {
        let (client, request) = capturing_client(json!({
            "settings": {
                "provider": "custom",
                "baseUrl": "http://127.0.0.1:18765/v1",
                "model": "stub-chat",
                "temperature": 0.2,
                "maxTokens": 512,
                "enabled": true
            }
        }));
        let settings = client.ai_settings().expect("应解析 AI 设置");
        assert_eq!(settings.provider, "custom");
        assert_eq!(settings.base_url, "http://127.0.0.1:18765/v1");
        assert_eq!(settings.model, "stub-chat");
        assert_eq!(settings.temperature, 0.2);
        assert_eq!(settings.max_tokens, 512);
        assert!(settings.enabled);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "ai.settings");
        assert_eq!(sent["params"], json!({}));

        // 缺省字段按契约补默认值（core 0.12.0 也总是返回完整设置）。
        let (client, _) = capturing_client(json!({ "settings": {} }));
        let settings = client.ai_settings().expect("空设置应回落默认值");
        assert_eq!(settings, AiSettings::default());
    }

    #[test]
    fn ai_save_settings_rpc_sends_contract_payload() {
        let settings = AiSettings {
            provider: "custom".into(),
            base_url: "http://127.0.0.1:18765/v1".into(),
            model: "stub-chat".into(),
            temperature: 0.4,
            max_tokens: 1024,
            enabled: true,
        };
        let (client, request) = capturing_client(json!({ "settings": settings }));
        let saved = client
            .ai_save_settings(&settings)
            .expect("应解析保存结果");
        assert_eq!(saved.model, "stub-chat");
        assert!(saved.enabled);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "ai.saveSettings");
        assert_eq!(sent["params"]["settings"]["provider"], "custom");
        assert_eq!(
            sent["params"]["settings"]["baseUrl"],
            "http://127.0.0.1:18765/v1"
        );
        assert_eq!(sent["params"]["settings"]["maxTokens"], 1024);
        assert_eq!(sent["params"]["settings"]["temperature"], 0.4);
        // 密钥字段绝不进入 core 请求。
        assert!(sent["params"]["settings"].get("apiKey").is_none());
        assert!(sent["params"]["settings"].get("key").is_none());
    }

    #[test]
    fn update_settings_rpc_parses_camel_case_and_sends_empty_params() {
        let (client, request) = capturing_client(json!({
            "settings": { "manifestUrl": "https://releases.example.com/sciark-release.json" }
        }));
        let settings = client.update_settings().expect("应解析更新设置");
        assert_eq!(
            settings.manifest_url,
            "https://releases.example.com/sciark-release.json"
        );
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "app.updateSettings");
        assert_eq!(sent["params"], json!({}));

        // 缺省字段是空地址（= 未配置），不是解析失败。
        let (client, _) = capturing_client(json!({ "settings": {} }));
        assert_eq!(
            client.update_settings().expect("空设置应回落默认值"),
            UpdateSettings::default()
        );
    }

    #[test]
    fn save_update_settings_rpc_sends_manifest_url_and_parses_reply() {
        let url = "https://releases.example.com/sciark-release.json";
        let (client, request) = capturing_client(json!({
            "settings": { "manifestUrl": url }
        }));
        let saved = client.save_update_settings(url).expect("应解析保存结果");
        assert_eq!(saved.manifest_url, url);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "app.saveUpdateSettings");
        assert_eq!(sent["params"], json!({ "manifestUrl": url }));
    }

    #[test]
    fn check_update_rpc_serializes_linux_platform_and_parses_result() {
        let sha = "a".repeat(64);
        let (client, request) = capturing_client(json!({
            "current": "0.14.0",
            "latest": "0.15.0",
            "available": true,
            "channel": "stable",
            "notes": "GTK 更新检查往返",
            "asset": {
                "file": "sciark-gtk-0.15.0-linux-x86_64.tar.gz",
                "bytes": 123_456_789,
                "sha256": sha
            },
            "checkedAt": "2026-12-01T00:00:00Z"
        }));
        let check = client
            .check_update(Some(" https://releases.example.com/sciark-release.json "))
            .expect("应解析检查结果");
        assert_eq!(check.current, "0.14.0");
        assert_eq!(check.latest, "0.15.0");
        assert!(check.available);
        assert_eq!(check.channel, "stable");
        assert_eq!(check.notes, "GTK 更新检查往返");
        assert_eq!(check.checked_at, "2026-12-01T00:00:00Z");
        let asset = check.asset.as_ref().expect("linux 资产应保留");
        assert_eq!(asset.file, "sciark-gtk-0.15.0-linux-x86_64.tar.gz");
        assert_eq!(asset.bytes, 123_456_789);
        assert_eq!(asset.sha256, sha);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "app.checkUpdate");
        assert_eq!(sent["params"]["platform"], "linux");
        assert_eq!(
            sent["params"]["manifestUrl"],
            "https://releases.example.com/sciark-release.json"
        );

        // 未传单次地址时只带 platform，由 core 读已保存的 manifestUrl；
        // asset 省略/为 null 都表示当前平台没有发布条目。
        let (client, request) = capturing_client(json!({
            "current": "0.15.0",
            "latest": "0.15.0",
            "available": false,
            "channel": "stable",
            "checkedAt": "2026-12-01T00:00:01Z",
            "asset": null
        }));
        let check = client.check_update(None).expect("应解析无资产结果");
        assert!(!check.available);
        assert_eq!(check.asset, None);
        assert_eq!(check.notes, "");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"], json!({ "platform": "linux" }));

        // 序列化也必须使用 camelCase 与 null asset，供界面与测试共用。
        let rendered = serde_json::to_value(&check).expect("应序列化检查结果");
        assert_eq!(rendered["checkedAt"], "2026-12-01T00:00:01Z");
        assert!(rendered["asset"].is_null());
        assert_eq!(rendered["available"], false);
    }

    #[test]
    fn jobs_create_serializes_contract_params_and_parses_job() {
        let mut job = sample_job("job-1", "queued");
        job["artifacts"] = json!([{ "name": "summary.csv", "bytes": 2048 }]);
        let (client, request) = capturing_client(json!({ "job": job }));
        let input = JobInput {
            kind: JOB_KIND_PYTHON.into(),
            title: "回归脚本".into(),
            script_path: "scripts/run.py".into(),
            args: vec!["--fast".into(), "数据.csv".into()],
            timeout_seconds: 120,
            artifacts_dir: Some("jobs/1".into()),
        };

        let job = client.jobs_create("p-1", &input).expect("应解析创建结果");
        assert_eq!(job.id, "job-1");
        assert_eq!(job.status, "queued");
        assert_eq!(job.timeout_seconds, 120);
        assert_eq!(job.args, vec!["--fast", "数据.csv"]);
        assert_eq!(job.artifacts[0].name, "summary.csv");
        assert!(job.is_active());

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.create");
        assert_eq!(sent["params"]["projectId"], "p-1");
        assert_eq!(sent["params"]["job"]["kind"], "python");
        assert_eq!(sent["params"]["job"]["scriptPath"], "scripts/run.py");
        assert_eq!(sent["params"]["job"]["timeoutSeconds"], 120);
        assert_eq!(sent["params"]["job"]["artifactsDir"], "jobs/1");
        assert!(sent["params"]["job"].get("script_path").is_none());
    }

    #[test]
    fn jobs_update_serializes_patch_and_omits_unset_fields() {
        let (client, request) = capturing_client(json!({ "job": sample_job("job-1", "running") }));
        let patch = JobPatch {
            status: Some("running".into()),
            started_at: Some("2026-11-28T09:00:01Z".into()),
            log_chunk: Some("第一行日志\n".into()),
            ..JobPatch::default()
        };
        client
            .jobs_update("p-1", "job-1", &patch)
            .expect("应解析更新结果");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.update");
        assert_eq!(sent["params"]["jobId"], "job-1");
        assert_eq!(
            sent["params"]["patch"],
            json!({
                "status": "running",
                "startedAt": "2026-11-28T09:00:01Z",
                "logChunk": "第一行日志\n"
            })
        );

        let mut finished = sample_job("job-1", "succeeded");
        finished["exitCode"] = json!(0);
        finished["message"] = json!("脚本执行完成");
        finished["artifacts"] = json!([{ "name": "plot.png", "bytes": 88 }]);
        let (client, request) = capturing_client(json!({ "job": finished }));
        let patch = JobPatch {
            status: Some("succeeded".into()),
            exit_code: Some(0),
            message: Some("脚本执行完成".into()),
            finished_at: Some("2026-11-28T09:00:09Z".into()),
            artifacts: Some(vec![JobArtifact {
                name: "plot.png".into(),
                bytes: 88,
            }]),
            ..JobPatch::default()
        };
        let job = client
            .jobs_update("p-1", "job-1", &patch)
            .expect("应解析完成结果");
        assert!(job.is_terminal());
        assert_eq!(job.exit_code, Some(0));
        assert_eq!(job.artifacts[0].bytes, 88);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"]["patch"]["exitCode"], 0);
        assert_eq!(sent["params"]["patch"]["message"], "脚本执行完成");
        assert_eq!(sent["params"]["patch"]["artifacts"][0]["name"], "plot.png");
        assert_eq!(sent["params"]["patch"]["finishedAt"], "2026-11-28T09:00:09Z");
    }

    #[test]
    fn jobs_list_and_get_serialize_params_and_parse_results() {
        let (client, request) = capturing_client(json!({
            "jobs": [sample_job("job-2", "failed"), sample_job("job-1", "succeeded")]
        }));
        let jobs = client.jobs_list("p-1", Some(2)).expect("应解析任务列表");
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].id, "job-2");
        assert!(jobs[0].is_terminal());
        assert!(!jobs[0].is_active());
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.list");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "limit": 2 }));

        let (client, request) =
            capturing_client(json!({ "job": sample_job("job-9", "interrupted") }));
        let job = client.jobs_get("p-1", "job-9").expect("应解析单个任务");
        assert_eq!(job.status, "interrupted");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.get");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "jobId": "job-9" }));
    }

    #[test]
    fn jobs_clear_and_reconcile_return_counts_and_params() {
        let (client, request) = capturing_client(json!({ "removed": 3 }));
        let removed = client
            .jobs_clear("p-1", Some(&["job-1".to_string(), "job-2".to_string()]))
            .expect("应解析清理数量");
        assert_eq!(removed, 3);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.clear");
        assert_eq!(sent["params"]["projectId"], "p-1");
        assert_eq!(sent["params"]["jobIds"], json!(["job-1", "job-2"]));

        let (client, request) = capturing_client(json!({ "removed": 1 }));
        client.jobs_clear("p-1", None).expect("应解析清理数量");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));

        let (client, request) = capturing_client(json!({ "interrupted": 2 }));
        let interrupted = client
            .jobs_reconcile_interrupted("p-1")
            .expect("应解析中断数量");
        assert_eq!(interrupted, 2);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "jobs.reconcileInterrupted");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));
    }

    #[test]
    fn compute_job_defaults_optional_fields_for_old_core() {
        let (client, _) = capturing_client(json!({ "job": { "id": "job-1" } }));
        let job = client.jobs_get("p-1", "job-1").expect("缺字段应回落默认值");
        assert_eq!(job.timeout_seconds, JOB_DEFAULT_TIMEOUT_SECONDS);
        assert_eq!(job.status, "queued");
        assert!(job.args.is_empty());
        assert!(job.artifacts.is_empty());
        assert!(job.message.is_empty());
        assert_eq!(job.log_bytes, 0);
        assert!(job.exit_code.is_none());
    }

    #[test]
    fn jobs_error_channel_keeps_core_code() {
        let request = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let client = CoreClient::new(CapturingTransport {
            response: envelope::response_error("gtk-1", "CORE_NOT_FOUND", "任务不存在"),
            request: request.clone(),
        });
        let error = client
            .jobs_get("p-1", "job-404")
            .expect_err("未知任务应报错");
        assert_eq!(error.code(), Some("CORE_NOT_FOUND"));
        assert!(error.user_message().contains("任务不存在"));
    }

    #[test]
    fn analysis_get_decodes_record_and_labels() {
        let (client, _) = capturing_client(json!({
            "analysis": {
                "projectId": "p-1",
                "paperId": "paper-1",
                "paperTitle": "数字转型与创新绩效",
                "analysis": {
                    "question": "数字转型是否提升创新绩效？",
                    "design": "rct",
                    "sample": "120 家企业",
                    "stance": "supports",
                    "evidence": "moderate",
                    "replicability": "medium",
                    "methods": ["问卷", "回归"],
                    "findings": ["正向效应"],
                    "limitations": ["样本集中在制造业"],
                    "missing": ["长期随访"],
                    "labels": [
                        { "axis": "topic", "label": "数字转型", "confidence": 0.82, "source": "rule" },
                        { "axis": "direction", "label": "正向" }
                    ],
                    "confidence": 0.74,
                    "engine": "rule",
                    "model": ""
                },
                "updatedAt": "2026-12-01T08:00:00Z"
            }
        }));
        let result = client
            .analysis_get(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-1",
            })
            .expect("应解析分析记录");
        let stored = result.analysis.expect("应有分析");
        assert_eq!(stored.paper_title, "数字转型与创新绩效");
        assert_eq!(stored.analysis.design, "rct");
        assert_eq!(stored.analysis.labels.len(), 2);
        assert_eq!(stored.analysis.labels[0].axis, "topic");
        assert_eq!(stored.analysis.labels[0].confidence, 0.82);
        assert_eq!(stored.analysis.labels[1].source, "rule");
        assert_eq!(stored.analysis.methods, vec!["问卷", "回归"]);
        assert_eq!(stored.analysis.confidence, 0.74);
        assert_eq!(stored.analysis.engine, "rule");
    }

    #[test]
    fn analysis_missing_analysis_decodes_as_none() {
        let (client, _) = capturing_client(json!({ "analysis": null }));
        let result = client
            .analysis_get(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-404",
            })
            .expect("空分析应可解码");
        assert!(result.analysis.is_none());

        let (client, _) = capturing_client(json!({}));
        let result = client
            .analysis_get(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-404",
            })
            .expect("缺字段应回落空分析");
        assert!(result.analysis.is_none());
    }

    #[test]
    fn analysis_requests_use_contract_methods_and_params() {
        let (client, request) = capturing_client(json!({}));
        client
            .analysis_get(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-1",
            })
            .expect("get 应解码");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "analysis.get");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "paperId": "paper-1" })
        );

        let (client, request) = capturing_client(json!({}));
        client
            .analysis_run(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-1",
            })
            .expect("run 应解码");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "analysis.run");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "paperId": "paper-1" })
        );

        let (client, request) = capturing_client(json!({}));
        client
            .analysis_list("p-1", Some(200))
            .expect("list 应解码");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "analysis.list");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "limit": 200 }));

        let (client, request) = capturing_client(json!({}));
        client.analysis_list("p-1", None).expect("list 应解码");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));

        let (client, request) = capturing_client(json!({}));
        client.analysis_coverage("p-1").expect("coverage 应解码");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "analysis.coverage");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));
    }

    #[test]
    fn analysis_coverage_decodes_rows_and_gaps() {
        let (client, _) = capturing_client(json!({
            "schema": "sciark-analysis@1",
            "projectId": "p-1",
            "totalPapers": 12,
            "analyzed": 9,
            "missingAnalysis": 3,
            "noAbstract": 2,
            "rows": [{
                "topic": "数字转型",
                "total": 7,
                "supports": 4,
                "mixed": 1,
                "refutes": 1,
                "unclear": 1,
                "missingAnalysis": 1,
                "designs": ["rct", "cohort"]
            }],
            "gaps": [{
                "topic": "数字转型",
                "kind": "thin",
                "detail": "只有 7 篇，主题证据偏薄"
            }],
            "markdown": "## 主题覆盖声明\n\n本课题共 12 篇文献。",
            "generatedAt": "2026-12-01T08:00:00Z"
        }));
        let report = client.analysis_coverage("p-1").expect("应解析覆盖报告");
        assert_eq!(report.total_papers, 12);
        assert_eq!(report.analyzed, 9);
        assert_eq!(report.missing_analysis, 3);
        assert_eq!(report.no_abstract, 2);
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.rows[0].supports, 4);
        assert_eq!(report.rows[0].missing_analysis, 1);
        assert_eq!(report.rows[0].designs, vec!["rct", "cohort"]);
        assert_eq!(report.gaps[0].kind, "thin");
        assert!(report.markdown.contains("主题覆盖声明"));
        assert_eq!(report.generated_at, "2026-12-01T08:00:00Z");
    }

    #[test]
    fn analysis_payload_defaults_tolerate_missing_fields() {
        let (client, _) = capturing_client(json!({
            "analysis": {
                "paperId": "paper-1",
                "analysis": {}
            }
        }));
        let result = client
            .analysis_get(AnalysisPaperInput {
                project_id: "p-1",
                paper_id: "paper-1",
            })
            .expect("缺字段应回落契约默认值");
        let stored = result.analysis.expect("记录存在");
        assert_eq!(stored.paper_title, "");
        assert_eq!(stored.analysis.design, "unknown");
        assert_eq!(stored.analysis.stance, "unclear");
        assert_eq!(stored.analysis.evidence, "unknown");
        assert_eq!(stored.analysis.replicability, "unknown");
        assert_eq!(stored.analysis.engine, "manual");
        assert_eq!(stored.analysis.confidence, 0.0);
        assert!(stored.analysis.methods.is_empty());
        assert!(stored.analysis.labels.is_empty());
    }

    #[test]
    fn editor_diagnostics_rpc_parses_camel_case_and_sends_section() {
        let (client, request) = capturing_client(json!({
            "schema": "sciark-editor@1",
            "draftId": "d-1",
            "sectionKey": "intro",
            "paragraphCount": 3,
            "flaggedCount": 1,
            "paragraphs": [{
                "blockIndex": 2,
                "chars": 140,
                "sentenceCount": 1,
                "excerpt": "综上所述，数字转型……",
                "diagnostics": [{
                    "kind": "stock_phrase",
                    "severity": "info",
                    "message": "段落以套语开头",
                    "hint": "删掉套语后直接写证据。"
                }]
            }]
        }));
        let result = client
            .editor_diagnostics("p-1", "d-1", "intro")
            .expect("应解析诊断结果");
        assert_eq!(result.schema, "sciark-editor@1");
        assert_eq!(result.paragraph_count, 3);
        assert_eq!(result.flagged_count, 1);
        assert_eq!(result.paragraphs[0].block_index, 2);
        assert_eq!(result.paragraphs[0].chars, 140);
        assert_eq!(result.paragraphs[0].sentence_count, 1);
        assert_eq!(result.paragraphs[0].diagnostics[0].kind, "stock_phrase");
        assert_eq!(result.paragraphs[0].diagnostics[0].severity, "info");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "editor.diagnostics");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "draftId": "d-1", "sectionKey": "intro" })
        );
    }

    #[test]
    fn editor_decide_decodes_applied_and_stale_results() {
        let applied = json!({
            "suggestion": {
                "id": "s-1",
                "projectId": "p-1",
                "draftId": "d-1",
                "sectionKey": "intro",
                "blockIndex": 0,
                "baseHash": "abc",
                "originalText": "综上所述，结果显著。",
                "proposedText": "结果显著。",
                "rationale": "删除套语。",
                "source": "rule",
                "status": "accepted",
                "createdAt": "2026-12-01T08:00:00Z",
                "updatedAt": "2026-12-01T08:01:00Z",
                "decidedAt": "2026-12-01T08:01:00Z"
            },
            "applied": true,
            "draft": { "id": "d-1", "title": "草稿", "sections": [] }
        });
        let (client, request) = capturing_client(applied);
        let result = client
            .editor_decide("p-1", "d-1", "s-1", "accept")
            .expect("应解析接受结果");
        assert!(result.applied);
        assert_eq!(result.suggestion.status, "accepted");
        assert_eq!(
            result.suggestion.decided_at.as_deref(),
            Some("2026-12-01T08:01:00Z")
        );
        assert!(result.draft.is_some(), "接受成功时 core 回完整草稿");

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "editor.decide");
        assert_eq!(sent["params"]["suggestionId"], "s-1");
        assert_eq!(sent["params"]["decision"], "accept");

        // stale：原文已改，applied=false、draft=null、status=stale。
        let (client, _) = capturing_client(json!({
            "suggestion": {
                "id": "s-2",
                "status": "stale",
                "proposedText": "结果显著。",
                "originalText": "综上所述，结果显著。",
                "decidedAt": "2026-12-01T08:02:00Z"
            },
            "applied": false,
            "draft": null
        }));
        let stale = client
            .editor_decide("p-1", "d-1", "s-2", "accept")
            .expect("stale 也是合法响应");
        assert!(!stale.applied);
        assert_eq!(stale.suggestion.status, "stale");
        assert!(stale.draft.is_none());
    }

    #[test]
    fn editor_ledger_rpcs_send_contract_params() {
        let (client, request) = capturing_client(json!({ "schema": "sciark-editor@1", "suggestions": [] }));
        client
            .editor_list_suggestions("p-1", "d-1", Some("pending"))
            .expect("应解析建议列表");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "editor.listSuggestions");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "draftId": "d-1", "status": "pending" })
        );

        let (client, request) = capturing_client(json!({ "schema": "sciark-editor@1", "events": [] }));
        client.editor_events("p-1", "d-1").expect("应解析事件");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "editor.events");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "draftId": "d-1" }));

        let (client, request) = capturing_client(json!({
            "schema": "sciark-editor@1",
            "draftId": "d-1",
            "summary": { "aiDraft": 1, "humanEdited": 2, "mixed": 1, "acceptedSuggestion": 3 },
            "paragraphs": [{ "sectionKey": "intro", "blockIndex": 0, "provenance": "accepted_suggestion", "updatedAt": "2026-12-01T08:00:00Z" }]
        }));
        let provenance = client
            .editor_provenance("p-1", "d-1")
            .expect("应解析溯源");
        assert_eq!(provenance.summary.accepted_suggestion, 3);
        assert_eq!(provenance.paragraphs[0].provenance, "accepted_suggestion");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "editor.provenance");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "draftId": "d-1" }));
    }

    #[test]
    fn vcs_status_and_log_decode_contract_fields() {
        let (client, request) = capturing_client(json!({
            "schema": "sciark-vcs@1",
            "projectId": "p-1",
            "repoPath": "/data/vcs/p-1",
            "gitAvailable": true,
            "initialized": true,
            "branch": "main",
            "head": "0123456789abcdef0123456789abcdef01234567",
            "headShort": "0123456",
            "headMessage": "写作诊断后的第一版",
            "headAt": "2026-12-05T08:00:00Z",
            "dirty": true,
            "commits": 2
        }));
        let status = client.vcs_status("p-1").expect("应解析版本控制状态");
        assert_eq!(status.schema, "sciark-vcs@1");
        assert_eq!(status.project_id, "p-1");
        assert_eq!(status.repo_path, "/data/vcs/p-1");
        assert!(status.git_available);
        assert!(status.initialized);
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.head_short.as_deref(), Some("0123456"));
        assert_eq!(status.head_message.as_deref(), Some("写作诊断后的第一版"));
        assert_eq!(status.head_at.as_deref(), Some("2026-12-05T08:00:00Z"));
        assert!(status.dirty);
        assert_eq!(status.commits, 2);

        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.status");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));

        let (client, request) = capturing_client(json!({
            "commits": [{
                "hash": "0123456789abcdef0123456789abcdef01234567",
                "shortHash": "0123456",
                "message": "补充结果段",
                "author": "SciArk GTK",
                "at": "2026-12-05T08:10:00Z"
            }]
        }));
        let log = client.vcs_log("p-1", Some(20)).expect("应解析提交历史");
        assert_eq!(log.commits.len(), 1);
        assert_eq!(log.commits[0].short_hash, "0123456");
        assert_eq!(log.commits[0].message, "补充结果段");
        assert_eq!(log.commits[0].author, "SciArk GTK");
        assert_eq!(log.commits[0].at, "2026-12-05T08:10:00Z");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.log");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "limit": 20 }));
    }

    #[test]
    fn vcs_status_tolerates_uninitialized_optional_fields() {
        let (client, _) = capturing_client(json!({
            "schema": "sciark-vcs@1",
            "projectId": "p-1",
            "repoPath": "/data/vcs/p-1",
            "gitAvailable": true,
            "initialized": false,
            "dirty": false,
            "commits": 0
        }));
        let status = client.vcs_status("p-1").expect("未初始化状态应可解析");
        assert!(!status.initialized);
        assert!(status.branch.is_none());
        assert!(status.head.is_none());
        assert!(status.head_short.is_none());
        assert!(status.head_message.is_none());
        assert!(status.head_at.is_none());
        assert_eq!(status.commits, 0);

        // 事件里的 hash 可缺省；列表为空同样是合法响应。
        let (client, _) = capturing_client(json!({
            "events": [{
                "eventId": "e-1",
                "kind": "init",
                "message": "初始化版本库",
                "createdAt": "2026-12-05T08:00:00Z"
            }]
        }));
        let events = client.vcs_events("p-1", None).expect("事件应可解析");
        assert_eq!(events.events.len(), 1);
        assert_eq!(events.events[0].kind, "init");
        assert!(events.events[0].hash.is_none());

        let (client, _) = capturing_client(json!({}));
        let empty = client.vcs_log("p-1", None).expect("空历史应可解析");
        assert!(empty.commits.is_empty());

        let (client, _) = capturing_client(json!({}));
        let restore = client
            .vcs_restore("p-1", "deadbeef")
            .expect("空恢复结果应可解析");
        assert!(!restore.restored);
        assert!(restore.safety_commit.is_none());
        assert!(restore.commit.is_none());
    }

    #[test]
    fn vcs_restore_surfaces_contract_error() {
        let client = CoreClient::new(MockTransport {
            response: envelope::response_error("gtk-1", "not_found", "没有该提交"),
        });
        let error = client
            .vcs_restore("p-1", "deadbeef")
            .expect_err("未知提交应报错");
        assert_eq!(error.code(), Some("not_found"));
        assert_eq!(error.user_message(), "没有该提交");
    }

    #[test]
    fn vcs_mutations_send_contract_params() {
        let (client, request) = capturing_client(json!({
            "schema": "sciark-vcs@1",
            "projectId": "p-1",
            "repoPath": "/data/vcs/p-1",
            "gitAvailable": true,
            "initialized": true,
            "dirty": false,
            "commits": 1
        }));
        client.vcs_init("p-1").expect("应解析初始化结果");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.init");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));

        let (client, request) = capturing_client(json!({
            "created": true,
            "commit": {
                "hash": "abcdef",
                "shortHash": "abc",
                "message": "补充结果段",
                "author": "SciArk GTK",
                "at": "2026-12-05T08:10:00Z"
            }
        }));
        let result = client
            .vcs_commit("p-1", "  补充结果段  ")
            .expect("应解析提交结果");
        assert!(result.created);
        assert_eq!(
            result.commit.as_ref().map(|c| c.short_hash.as_str()),
            Some("abc")
        );
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.commit");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "message": "补充结果段" })
        );

        // 空消息不发给 core，由 core 使用默认文案。
        let (client, request) = capturing_client(json!({ "created": false, "commit": null }));
        client.vcs_commit("p-1", "   ").expect("空消息也应可提交");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["params"], json!({ "projectId": "p-1" }));

        let (client, request) = capturing_client(json!({
            "hash": "abcdef",
            "patch": "diff --git a/.sciark/state.json b/.sciark/state.json\n",
            "truncated": true
        }));
        let diff = client.vcs_diff("p-1", "abcdef").expect("应解析差异");
        assert!(diff.patch.contains("state.json"));
        assert!(diff.truncated);
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.diff");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "hash": "abcdef" })
        );

        let (client, request) = capturing_client(json!({
            "restored": true,
            "hash": "abcdef",
            "drafts": 2,
            "safetyCommit": "fedcba",
            "commit": {
                "hash": "999999",
                "shortHash": "999999",
                "message": "恢复到 abcdef",
                "author": "SciArk GTK",
                "at": "2026-12-05T08:20:00Z"
            }
        }));
        let restored = client.vcs_restore("p-1", "abcdef").expect("应解析恢复结果");
        assert!(restored.restored);
        assert_eq!(restored.drafts, 2);
        assert_eq!(restored.safety_commit.as_deref(), Some("fedcba"));
        assert_eq!(
            restored.commit.as_ref().map(|c| c.message.as_str()),
            Some("恢复到 abcdef")
        );
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.restore");
        assert_eq!(
            sent["params"],
            json!({ "projectId": "p-1", "hash": "abcdef", "confirm": true })
        );

        let (client, request) = capturing_client(json!({ "events": [] }));
        client.vcs_events("p-1", Some(5)).expect("应解析事件");
        let sent: Value = serde_json::from_str(&request.borrow()).expect("请求是 JSON");
        assert_eq!(sent["method"], "vcs.events");
        assert_eq!(sent["params"], json!({ "projectId": "p-1", "limit": 5 }));
    }

    /// 真实 core 的 M9 端到端：drafts.save → suggestions.suggest →
    /// decide(accept) → provenance/events。用一个本地 Transport 包住 core，
    /// 保证走的是 CoreClient 的完整信封与解码路径。
    #[cfg(feature = "native-core")]
    #[test]
    fn native_core_round_trips_editor_suggestions() {
        use sciark_core::{Core, CorePaths};

        struct CoreTransport(Core);

        impl Transport for CoreTransport {
            fn backend_label(&self) -> &'static str {
                "native core"
            }

            fn backend_detail(&self) -> String {
                "native core".into()
            }

            fn invoke(&self, request: &str) -> Result<String, CoreError> {
                let outcome = self.0.dispatch(request);
                match outcome.status {
                    0 | 1 => Ok(outcome.body),
                    code => Err(CoreError::Transport(format!(
                        "sciark-core 返回状态 {code}：{}",
                        outcome.body
                    ))),
                }
            }
        }

        let dir = std::env::temp_dir().join(format!(
            "sciark-gtk-editor-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp data dir");

        let core = Core::new(CorePaths::new(&dir, dir.join("sciark.db")));
        let client = CoreClient::new(CoreTransport(core));

        let project = client
            .create_project(&CreateProjectInput {
                title: "写作诊断往返".into(),
                field: "研究基础设施".into(),
                question: String::new(),
                summary: String::new(),
                research_type: "empirical".into(),
                stage: "writing".into(),
            })
            .expect("projects.create");

        let long = "数字转型不仅改变了企业的组织结构、资源配置方式与绩效评价口径，而且在创新生态、知识流动、人才集聚、区域协同与制度环境等多个层面同时施加影响，因此需要一个能够同时刻画直接效应、间接效应与时间滞后效应的分析框架；本文因此把网络位置、知识流动与协作策略放在同一个模型中讨论，并显式区分短期调整与长期结构变化。";
        let draft = client
            .save_draft(
                &project.id,
                &DraftSaveInput {
                    id: None,
                    title: "M9 诊断草稿".into(),
                    sections: vec![DraftSection::new(
                        "intro",
                        "引言",
                        &format!("综上所述，数字转型显著提升了企业创新绩效。\n\n{long}"),
                    )],
                    latex_source: String::new(),
                    template_id: None,
                },
            )
            .expect("drafts.save");

        let diagnostics = client
            .editor_diagnostics(&project.id, &draft.id, "intro")
            .expect("editor.diagnostics");
        assert_eq!(diagnostics.paragraph_count, 2);
        assert!(diagnostics.flagged_count >= 1, "套语与长句都应被标记");
        let kinds: Vec<_> = diagnostics
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.diagnostics.iter())
            .map(|diagnostic| diagnostic.kind.as_str())
            .collect();
        assert!(kinds.contains(&"stock_phrase"), "kinds={kinds:?}");
        assert!(kinds.contains(&"long_sentence"), "kinds={kinds:?}");

        let suggested = client
            .editor_suggest(&project.id, &draft.id, "intro")
            .expect("editor.suggest");
        assert!(suggested.created >= 1, "应生成至少一条规则建议");
        let pending = suggested
            .suggestions
            .iter()
            .find(|suggestion| suggestion.status == "pending")
            .expect("应有 pending 建议")
            .clone();

        let accepted = client
            .editor_decide(&project.id, &draft.id, &pending.id, "accept")
            .expect("editor.decide accept");
        assert!(accepted.applied, "原文未改时应应用成功");
        assert_eq!(accepted.suggestion.status, "accepted");
        assert!(accepted.draft.is_some(), "接受成功应回完整草稿");

        let provenance = client
            .editor_provenance(&project.id, &draft.id)
            .expect("editor.provenance");
        assert!(provenance.summary.accepted_suggestion >= 1);

        let events = client
            .editor_events(&project.id, &draft.id)
            .expect("editor.events");
        assert!(events
            .events
            .iter()
            .any(|event| event.kind == "accepted"));

        // 再次接受同一条：已决建议不能重复应用，core 以 invalid_params 拒绝。
        let again = client.editor_decide(&project.id, &draft.id, &pending.id, "accept");
        assert!(again.is_err(), "已决建议不应重复应用");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

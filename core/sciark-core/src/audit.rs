//! Phase 5 (0.28.0) audit layer: exportable review reports with local history
//! (`review.report*`) and the per-draft integrity report (`integrity.report`).
//!
//! The report content is deterministic for a given database state except for timestamps:
//! `inputHash` is computed by `review::review_input_hash`, and `contentHash` is computed over
//! the canonical report object with `generatedAt` removed, so re-running the same review
//! produces the same hash and the same exported body apart from the timestamp line.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::evidence;
use crate::review::{self, ReviewAnchor, ReviewFinding, ReviewResult};
use crate::store::{now_iso8601, table_columns};

const MAX_LABEL_CHARS: usize = 200;
const MAX_REPORT_LIMIT: i64 = 100;
const DEFAULT_REPORT_LIMIT: i64 = 20;
const MAX_PREFLIGHT_PAPERS: usize = 25;
const BOUNDARY_TEXT: &str =
    "本报告为本地确定性规则复核线索，不是同行评审、学术不端判定或出版保证；是否采纳由作者判断。";

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Titles of review findings that are backed directly by the evidence/claim ledger.
const VERIFIED_FINDING_TITLES: &[&str] = &[
    "证据卡待复核",
    "断言连接已过期",
    "断言连接尚未确认",
    "断言锚点已超出当前章节",
    "断言连接已被拒绝，正文仍保留该主张",
];

// ---------------------------------------------------------------------------
// `review.report`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    pub format: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub save: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportMeta {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub draft_title: String,
    pub format: String,
    pub label: String,
    pub content_hash: String,
    pub rule_version: String,
    pub input_hash: String,
    pub created_at: String,
    pub findings: usize,
    pub reviewed: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportResult {
    pub report: ReportMeta,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportListParams {
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportListResult {
    pub reports: Vec<ReportMeta>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportIdParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredReport {
    pub id: String,
    pub project_id: String,
    pub draft_id: String,
    pub draft_title: String,
    pub format: String,
    pub label: String,
    pub content_hash: String,
    pub rule_version: String,
    pub input_hash: String,
    pub created_at: String,
    pub findings: usize,
    pub reviewed: usize,
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportGetResult {
    pub report: StoredReport,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReportDeleteResult {
    pub deleted: bool,
}

fn validate_report_format(raw: &str) -> Result<String, CoreError> {
    let format = raw.trim().to_ascii_lowercase();
    if !matches!(format.as_str(), "json" | "html" | "markdown") {
        return Err(CoreError::invalid_params(
            "format must be json, html or markdown",
        ));
    }
    Ok(format)
}

fn validate_label(raw: Option<&str>) -> Result<String, CoreError> {
    let label = raw.unwrap_or_default().trim().to_string();
    if label.chars().count() > MAX_LABEL_CHARS {
        return Err(CoreError::invalid_params(format!(
            "label must be at most {MAX_LABEL_CHARS} characters"
        )));
    }
    Ok(label)
}

fn decisions_from_findings(findings: &[ReviewFinding]) -> Value {
    let mut decisions: Vec<&ReviewFinding> = findings
        .iter()
        .filter(|finding| finding.disposition != review::DISPOSITION_PENDING)
        .collect();
    decisions.sort_by(|a, b| a.fingerprint.cmp(&b.fingerprint));
    Value::Array(
        decisions
            .into_iter()
            .map(|finding| {
                json!({
                    "fingerprint": finding.fingerprint,
                    "disposition": finding.disposition,
                    "note": finding.note,
                })
            })
            .collect(),
    )
}

/// The canonical export object. `generatedAt` is the only timestamp.
fn report_object(result: &ReviewResult) -> Value {
    json!({
        "schema": review::REPORT_SCHEMA,
        "ruleVersion": result.rule_version,
        "inputHash": result.input_hash,
        "generatedAt": result.checked_at,
        "projectId": result.project_id,
        "draftId": result.draft_id,
        "draftTitle": result.draft_title,
        "summary": result.summary,
        "findings": result.findings,
        "decisions": decisions_from_findings(&result.findings),
    })
}

/// Content hash over the canonical report object without the timestamp.
fn report_content_hash(report: &Value) -> String {
    let mut canonical = report.clone();
    if let Some(object) = canonical.as_object_mut() {
        object.remove("generatedAt");
    }
    sha256_hex(&canonical.to_string())
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn severity_label(severity: &str) -> &'static str {
    match severity {
        "high" => "高优先待核查",
        "clarify" => "建议澄清",
        _ => "细节备忘",
    }
}

fn category_label(category: &str) -> &'static str {
    match category {
        "citation" => "引文与证据",
        "statistics" => "统计与数字",
        "logic" => "逻辑与论证",
        "language" => "措辞",
        _ => "结构",
    }
}

fn disposition_label(disposition: &str) -> &'static str {
    match disposition {
        "resolved" => "已处理",
        "needs_material" => "需补充材料",
        "false_positive" => "误报",
        "cannot_verify" => "无法核验",
        _ => "待处理",
    }
}

fn escape_md(text: &str) -> String {
    text.replace('\n', " ").trim().to_string()
}

fn render_markdown(report: &Value, label: &str) -> String {
    let title = report["draftTitle"].as_str().unwrap_or("");
    let mut out = String::new();
    out.push_str(&format!("# SciArk 复核报告 · {}\n\n", escape_md(title)));
    if !label.is_empty() {
        out.push_str(&format!("- 标签：{}\n", escape_md(label)));
    }
    out.push_str(&format!("- 文稿：{}\n", escape_md(title)));
    out.push_str(&format!(
        "- 复核时间：{}\n",
        report["generatedAt"].as_str().unwrap_or("")
    ));
    out.push_str(&format!(
        "- 规则版本：{}\n",
        report["ruleVersion"].as_str().unwrap_or("")
    ));
    out.push_str(&format!(
        "- 输入哈希：{}\n",
        report["inputHash"].as_str().unwrap_or("")
    ));
    out.push_str(&format!("- 内容哈希：{}\n", report_content_hash(report)));
    out.push_str(&format!(
        "- 文稿 ID：{}\n\n",
        report["draftId"].as_str().unwrap_or("")
    ));

    let summary = &report["summary"];
    out.push_str("## 汇总\n\n");
    out.push_str(&format!(
        "- 发现总数：{}（高优先 {}，建议澄清 {}，备忘 {}）\n",
        summary["total"].as_u64().unwrap_or(0),
        summary["high"].as_u64().unwrap_or(0),
        summary["clarify"].as_u64().unwrap_or(0),
        summary["note"].as_u64().unwrap_or(0),
    ));
    out.push_str(&format!(
        "- 已处置：{}\n",
        summary["reviewed"].as_u64().unwrap_or(0)
    ));
    out.push_str(&format!(
        "- 章节 {}，段落 {}，断言 {}，证据卡 {}（有效 {}，待复核 {}）\n\n",
        summary["sections"].as_u64().unwrap_or(0),
        summary["paragraphs"].as_u64().unwrap_or(0),
        summary["claims"].as_u64().unwrap_or(0),
        summary["evidence"].as_u64().unwrap_or(0),
        summary["activeEvidence"].as_u64().unwrap_or(0),
        summary["staleEvidence"].as_u64().unwrap_or(0),
    ));

    out.push_str("## 发现\n\n");
    let findings = report["findings"].as_array().cloned().unwrap_or_default();
    if findings.is_empty() {
        out.push_str("本次复核未发现需要核查的线索。\n\n");
    }
    for finding in &findings {
        out.push_str(&format!(
            "### {} · {}\n\n",
            finding["id"].as_str().unwrap_or(""),
            escape_md(finding["title"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 严重级别：{}（{}）\n",
            finding["severity"].as_str().unwrap_or(""),
            severity_label(finding["severity"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 类别：{}（{}）\n",
            finding["category"].as_str().unwrap_or(""),
            category_label(finding["category"].as_str().unwrap_or(""))
        ));
        let anchor = &finding["anchor"];
        out.push_str(&format!(
            "- 锚点：章节「{}」（{}）第 {} 段\n",
            escape_md(anchor["sectionTitle"].as_str().unwrap_or("")),
            anchor["sectionKey"].as_str().unwrap_or(""),
            anchor["paragraphIndex"].as_i64().unwrap_or(-1)
        ));
        out.push_str(&format!(
            "- 原文摘录：{}\n",
            escape_md(anchor["snippet"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 观察：{}\n",
            escape_md(finding["observation"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 可能的合理解释：{}\n",
            escape_md(finding["alternative"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 建议核查：{}\n",
            escape_md(finding["question"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 处置：{}（{}）\n",
            finding["disposition"].as_str().unwrap_or(""),
            disposition_label(finding["disposition"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 备注：{}\n",
            escape_md(finding["note"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "- 指纹：{}\n\n",
            finding["fingerprint"].as_str().unwrap_or("")
        ));
    }

    out.push_str("## 边界说明\n\n");
    out.push_str(BOUNDARY_TEXT);
    out.push('\n');
    out
}

fn render_html(report: &Value, label: &str) -> String {
    let title = report["draftTitle"].as_str().unwrap_or("");
    let summary = &report["summary"];
    let mut out = String::new();
    out.push_str("<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str(&format!(
        "<title>SciArk 复核报告 · {}</title>\n",
        escape_html(title)
    ));
    out.push_str(
        "<style>\
body{font-family:system-ui,-apple-system,'Segoe UI','Microsoft YaHei',sans-serif;max-width:920px;margin:2rem auto;padding:0 1rem;color:#1f2933;line-height:1.6}\
h1{font-size:1.5rem}h2{font-size:1.15rem;margin-top:2rem;border-bottom:1px solid #d9e2ec;padding-bottom:.3rem}\
h3{font-size:1rem;margin:1.4rem 0 .4rem}\
.meta{color:#52606d;font-size:.9rem}.meta span{margin-right:1rem}\
table{border-collapse:collapse;margin:.6rem 0}td,th{border:1px solid #d9e2ec;padding:.3rem .6rem;text-align:left}\
.finding{border:1px solid #d9e2ec;border-radius:6px;padding:.8rem 1rem;margin:1rem 0;white-space:normal}\
.snippet{background:#f5f7fa;padding:.3rem .5rem;border-radius:4px;white-space:pre-wrap;font-family:ui-monospace,Consolas,monospace;font-size:.85rem}\
.footer{margin-top:2.5rem;padding-top:1rem;border-top:1px solid #d9e2ec;color:#52606d;font-size:.9rem}\
@media print{body{margin:0;max-width:none}}\
</style>\n</head>\n<body>\n",
    );
    out.push_str(&format!(
        "<h1>SciArk 复核报告 · {}</h1>\n",
        escape_html(title)
    ));
    out.push_str("<p class=\"meta\">");
    if !label.is_empty() {
        out.push_str(&format!("<span>标签：{}</span>", escape_html(label)));
    }
    out.push_str(&format!(
        "<span>文稿：{}</span><span>复核时间：{}</span><span>规则版本：{}</span><span>输入哈希：{}</span><span>内容哈希：{}</span><span>文稿 ID：{}</span>",
        escape_html(title),
        escape_html(report["generatedAt"].as_str().unwrap_or("")),
        escape_html(report["ruleVersion"].as_str().unwrap_or("")),
        escape_html(report["inputHash"].as_str().unwrap_or("")),
        escape_html(&report_content_hash(report)),
        escape_html(report["draftId"].as_str().unwrap_or("")),
    ));
    out.push_str("</p>\n");

    out.push_str("<h2>汇总</h2>\n<table>\n<tr><th>发现总数</th><th>高优先待核查</th><th>建议澄清</th><th>细节备忘</th><th>已处置</th></tr>\n");
    out.push_str(&format!(
        "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n</table>\n",
        summary["total"].as_u64().unwrap_or(0),
        summary["high"].as_u64().unwrap_or(0),
        summary["clarify"].as_u64().unwrap_or(0),
        summary["note"].as_u64().unwrap_or(0),
        summary["reviewed"].as_u64().unwrap_or(0),
    ));
    out.push_str(&format!(
        "<p class=\"meta\"><span>章节 {}</span><span>段落 {}</span><span>断言 {}</span><span>证据卡 {}（有效 {}，待复核 {}）</span></p>\n",
        summary["sections"].as_u64().unwrap_or(0),
        summary["paragraphs"].as_u64().unwrap_or(0),
        summary["claims"].as_u64().unwrap_or(0),
        summary["evidence"].as_u64().unwrap_or(0),
        summary["activeEvidence"].as_u64().unwrap_or(0),
        summary["staleEvidence"].as_u64().unwrap_or(0),
    ));

    out.push_str("<h2>发现</h2>\n");
    let findings = report["findings"].as_array().cloned().unwrap_or_default();
    if findings.is_empty() {
        out.push_str("<p>本次复核未发现需要核查的线索。</p>\n");
    }
    for finding in &findings {
        let anchor = &finding["anchor"];
        out.push_str("<div class=\"finding\">\n");
        out.push_str(&format!(
            "<h3>{} · {}</h3>\n",
            escape_html(finding["id"].as_str().unwrap_or("")),
            escape_html(finding["title"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "<p class=\"meta\"><span>严重级别：{}（{}）</span><span>类别：{}（{}）</span><span>锚点：章节「{}」（{}）第 {} 段</span><span>处置：{}（{}）</span></p>\n",
            escape_html(finding["severity"].as_str().unwrap_or("")),
            escape_html(severity_label(finding["severity"].as_str().unwrap_or(""))),
            escape_html(finding["category"].as_str().unwrap_or("")),
            escape_html(category_label(finding["category"].as_str().unwrap_or(""))),
            escape_html(anchor["sectionTitle"].as_str().unwrap_or("")),
            escape_html(anchor["sectionKey"].as_str().unwrap_or("")),
            anchor["paragraphIndex"].as_i64().unwrap_or(-1),
            escape_html(finding["disposition"].as_str().unwrap_or("")),
            escape_html(disposition_label(finding["disposition"].as_str().unwrap_or(""))),
        ));
        out.push_str(&format!(
            "<div class=\"snippet\">{}</div>\n",
            escape_html(anchor["snippet"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "<p><strong>观察：</strong>{}</p>\n",
            escape_html(finding["observation"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "<p><strong>可能的合理解释：</strong>{}</p>\n",
            escape_html(finding["alternative"].as_str().unwrap_or(""))
        ));
        out.push_str(&format!(
            "<p><strong>建议核查：</strong>{}</p>\n",
            escape_html(finding["question"].as_str().unwrap_or(""))
        ));
        if finding["note"]
            .as_str()
            .is_some_and(|note| !note.is_empty())
        {
            out.push_str(&format!(
                "<p><strong>备注：</strong>{}</p>\n",
                escape_html(finding["note"].as_str().unwrap_or(""))
            ));
        }
        out.push_str(&format!(
            "<p class=\"meta\"><span>指纹：{}</span></p>\n</div>\n",
            escape_html(finding["fingerprint"].as_str().unwrap_or(""))
        ));
    }
    out.push_str(&format!(
        "<p class=\"footer\">{}</p>\n</body>\n</html>\n",
        escape_html(BOUNDARY_TEXT)
    ));
    out
}

fn render_report(report: &Value, format: &str, label: &str) -> String {
    match format {
        "json" => report.to_string(),
        "html" => render_html(report, label),
        _ => render_markdown(report, label),
    }
}

/// `review.report`: render a deterministic review report in json / html / markdown and,
/// when `save` is true, keep a local snapshot in `review_reports`.
pub fn report(conn: &Connection, params: ReportParams) -> Result<ReportResult, CoreError> {
    let format = validate_report_format(&params.format)?;
    let label = validate_label(params.label.as_deref())?;
    let review = review::run_review(
        conn,
        review::ReviewRunParams {
            project_id: params.project_id.clone(),
            draft_id: params.draft_id.clone(),
        },
    )?;
    let object = report_object(&review);
    let content_hash = report_content_hash(&object);
    let content = render_report(&object, &format, &label);
    let created_at = now_iso8601();
    let save = params.save.unwrap_or(false);
    let id = if save {
        let id = uuid::Uuid::new_v4().to_string();
        let payload = object.to_string();
        conn.execute(
            "INSERT INTO review_reports(id, project_id, draft_id, kind, label, format, payload, content_hash, rule_version, created_at)
             VALUES (?1,?2,?3,'review',?4,?5,?6,?7,?8,?9)",
            params![
                id,
                review.project_id,
                review.draft_id,
                label,
                format,
                payload,
                content_hash,
                review.rule_version,
                created_at
            ],
        )
        .map_err(|err| CoreError::storage(format!("cannot save review report: {err}")))?;
        id
    } else {
        String::new()
    };
    Ok(ReportResult {
        report: ReportMeta {
            id,
            project_id: review.project_id,
            draft_id: review.draft_id,
            draft_title: review.draft_title,
            format,
            label,
            content_hash,
            rule_version: review.rule_version,
            input_hash: review.input_hash,
            created_at,
            findings: review.findings.len(),
            reviewed: review.summary.reviewed,
        },
        content,
    })
}

#[derive(Clone)]
struct ReportRow {
    id: String,
    project_id: String,
    draft_id: String,
    label: String,
    format: String,
    payload: String,
    content_hash: String,
    rule_version: String,
    created_at: String,
}

fn report_meta_from_row(row: ReportRow) -> ReportMeta {
    let parsed: Value = serde_json::from_str(&row.payload).unwrap_or(Value::Null);
    let draft_title = parsed["draftTitle"].as_str().unwrap_or("").to_string();
    let findings = parsed["findings"].as_array().map(Vec::len).unwrap_or(0);
    let reviewed = parsed["summary"]["reviewed"].as_u64().unwrap_or(0) as usize;
    let input_hash = parsed["inputHash"].as_str().unwrap_or("").to_string();
    let rule_version = if row.rule_version.is_empty() {
        parsed["ruleVersion"].as_str().unwrap_or("").to_string()
    } else {
        row.rule_version
    };
    ReportMeta {
        id: row.id,
        project_id: row.project_id,
        draft_id: row.draft_id,
        draft_title,
        format: row.format,
        label: row.label,
        content_hash: row.content_hash,
        rule_version,
        input_hash,
        created_at: row.created_at,
        findings,
        reviewed,
    }
}

/// `review.reports`: saved review report snapshots, newest first.
pub fn list_reports(
    conn: &Connection,
    params: ReportListParams,
) -> Result<ReportListResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let limit = params
        .limit
        .unwrap_or(DEFAULT_REPORT_LIMIT)
        .clamp(1, MAX_REPORT_LIMIT);
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, draft_id, label, format, payload, content_hash, rule_version, created_at
             FROM review_reports WHERE project_id=?1 AND kind='review'
             ORDER BY created_at DESC, id DESC LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot query review reports: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, limit], |row| {
            Ok(ReportRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                draft_id: row.get(2)?,
                label: row.get(3)?,
                format: row.get(4)?,
                payload: row.get(5)?,
                content_hash: row.get(6)?,
                rule_version: row.get(7)?,
                created_at: row.get(8)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query review reports: {err}")))?;
    let mut reports = Vec::new();
    for row in rows {
        let row =
            row.map_err(|err| CoreError::storage(format!("cannot read review report: {err}")))?;
        reports.push(report_meta_from_row(row));
    }
    Ok(ReportListResult { reports })
}

/// `review.reportGet`: one saved report including its canonical JSON payload.
pub fn get_report(conn: &Connection, params: ReportIdParams) -> Result<ReportGetResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let row = conn
        .query_row(
            "SELECT id, project_id, draft_id, label, format, payload, content_hash, rule_version, created_at
             FROM review_reports WHERE project_id=?1 AND id=?2",
            params![project_id, id],
            |row| {
                Ok(ReportRow {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    draft_id: row.get(2)?,
                    label: row.get(3)?,
                    format: row.get(4)?,
                    payload: row.get(5)?,
                    content_hash: row.get(6)?,
                    rule_version: row.get(7)?,
                    created_at: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read review report: {err}")))?;
    let Some(row) = row else {
        return Err(CoreError::not_found(format!(
            "review report not found: {id}"
        )));
    };
    let meta = report_meta_from_row(row.clone());
    let payload_value: Value = serde_json::from_str(&row.payload).map_err(|err| {
        CoreError::storage(format!("stored review report is not valid JSON: {err}"))
    })?;
    Ok(ReportGetResult {
        report: StoredReport {
            id: row.id,
            project_id: row.project_id,
            draft_id: row.draft_id,
            draft_title: meta.draft_title,
            format: row.format,
            label: row.label,
            content_hash: row.content_hash,
            rule_version: meta.rule_version,
            input_hash: meta.input_hash,
            created_at: row.created_at,
            findings: meta.findings,
            reviewed: meta.reviewed,
            payload: payload_value,
        },
    })
}

/// `review.reportDelete`: remove one saved report snapshot.
pub fn delete_report(
    conn: &Connection,
    params: ReportIdParams,
) -> Result<ReportDeleteResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("params.id is required"));
    }
    let changed = conn
        .execute(
            "DELETE FROM review_reports WHERE project_id=?1 AND id=?2",
            params![project_id, id],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete review report: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found(format!(
            "review report not found: {id}"
        )));
    }
    Ok(ReportDeleteResult { deleted: true })
}

// ---------------------------------------------------------------------------
// `integrity.report`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityItem {
    pub kind: String,
    /// `warning` or `verified_finding`.
    pub level: String,
    pub title: String,
    pub detail: String,
    pub reference_id: String,
    pub anchor: Option<ReviewAnchor>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityCounts {
    pub warnings: usize,
    pub verified_findings: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegritySection {
    pub id: String,
    pub title: String,
    pub items: Vec<IntegrityItem>,
    pub counts: IntegrityCounts,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegritySummary {
    pub warnings: usize,
    pub verified_findings: usize,
    pub high: usize,
    pub clarify: usize,
    pub note: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub generated_at: String,
    pub rule_version: String,
    pub status: String,
    pub sections: Vec<IntegritySection>,
    pub summary: IntegritySummary,
}

const SECTION_IDS: &[(&str, &str)] = &[
    ("evidence", "证据卡状态"),
    ("claims", "待确认断言连接"),
    ("evidence_status", "断言连接状态"),
    ("suggestions", "未审阅的改写建议"),
    ("review", "复核发现"),
    ("sources", "来源与资料缺口"),
    ("pdf", "本地 PDF 预检"),
];

fn section_builder(title: &str) -> (String, Vec<IntegrityItem>) {
    (title.to_string(), Vec::new())
}

fn push_item(
    sections: &mut HashMap<String, (String, Vec<IntegrityItem>)>,
    id: &str,
    item: IntegrityItem,
) {
    if let Some((_, items)) = sections.get_mut(id) {
        items.push(item);
    }
}

struct PendingSuggestionRow {
    id: String,
    section_key: String,
    block_index: i64,
    original_text: String,
    source: String,
    rationale: String,
}

fn pending_suggestions(
    conn: &Connection,
    project_id: &str,
    draft_id: &str,
) -> Result<Vec<PendingSuggestionRow>, CoreError> {
    let columns = table_columns(conn, "editor_suggestions")?;
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, section_key, block_index, original_text, source, rationale
             FROM editor_suggestions WHERE project_id=?1 AND draft_id=?2 AND status='pending'
             ORDER BY section_key ASC, block_index ASC, id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot query suggestions: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, draft_id], |row| {
            Ok(PendingSuggestionRow {
                id: row.get(0)?,
                section_key: row.get(1)?,
                block_index: row.get(2)?,
                original_text: row.get(3)?,
                source: row.get(4)?,
                rationale: row.get(5)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query suggestions: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read suggestion row: {err}")))
}

struct SourcePaperRow {
    id: String,
    title: String,
    abstract_text: String,
    has_pdf: bool,
}

fn project_papers_for_integrity(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<SourcePaperRow>, CoreError> {
    let columns = table_columns(conn, "papers")?;
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let has = |name: &str| columns.iter().any(|column| column == name);
    if !has("id") || !has("project_id") {
        return Ok(Vec::new());
    }
    let title_expr = if has("title") {
        "COALESCE(title, '')"
    } else {
        "''"
    };
    let abstract_expr = if has("abstract") {
        "COALESCE(abstract, '')"
    } else if has("abstract_text") {
        "COALESCE(abstract_text, '')"
    } else {
        "''"
    };
    let has_pdf_expr = match (has("pdf_path"), has("pdf_size")) {
        (true, true) => {
            "CASE WHEN COALESCE(pdf_path, '') <> '' OR COALESCE(pdf_size, 0) > 0 THEN 1 ELSE 0 END"
                .to_string()
        }
        (true, false) => "CASE WHEN COALESCE(pdf_path, '') <> '' THEN 1 ELSE 0 END".to_string(),
        (false, true) => "CASE WHEN COALESCE(pdf_size, 0) > 0 THEN 1 ELSE 0 END".to_string(),
        (false, false) => "0".to_string(),
    };
    let sql = format!(
        "SELECT id, {title_expr}, {abstract_expr}, {has_pdf_expr} FROM papers WHERE project_id=?1 ORDER BY id ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            Ok(SourcePaperRow {
                id: row.get(0)?,
                title: row.get(1)?,
                abstract_text: row.get(2)?,
                has_pdf: row.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read paper row: {err}")))
}

struct MaterialAttentionRow {
    id: String,
    file_name: String,
    status: String,
    error_message: String,
}

fn attention_materials(
    conn: &Connection,
    project_id: &str,
) -> Result<Vec<MaterialAttentionRow>, CoreError> {
    let columns = table_columns(conn, "materials")?;
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, COALESCE(file_name, ''), status, COALESCE(error_message, '')
             FROM materials WHERE project_id=?1 AND status IN ('failed', 'needs_manual')
             ORDER BY id ASC",
        )
        .map_err(|err| CoreError::storage(format!("cannot query materials: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            Ok(MaterialAttentionRow {
                id: row.get(0)?,
                file_name: row.get(1)?,
                status: row.get(2)?,
                error_message: row.get(3)?,
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query materials: {err}")))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| CoreError::storage(format!("cannot read material row: {err}")))
}

/// `integrity.report`: aggregate stale evidence, pending claims, unreviewed suggestions,
/// review findings, source gaps and local PDF preflight warnings for one draft.
pub fn integrity_report(
    conn: &Connection,
    data_dir: &Path,
    params: IntegrityParams,
) -> Result<IntegrityResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id_filter = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let draft: DraftDocument = drafts::get_draft(conn, &project_id, draft_id_filter)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let cards = evidence::cards_for_project(conn, &project_id)?;
    let claims = evidence::claims_for_draft(conn, &project_id, &draft.id)?;
    let decisions: HashMap<String, review::StoredDecision> = HashMap::new();
    let review = review::build_review(&project_id, &draft, &cards, &claims, &decisions);

    let section_title = |key: &str| -> String {
        draft
            .sections
            .iter()
            .find(|section| section.key == key)
            .map(|section| section.title.clone())
            .unwrap_or_default()
    };

    let mut sections: HashMap<String, (String, Vec<IntegrityItem>)> = HashMap::new();
    for (id, title) in SECTION_IDS {
        sections.insert((*id).to_string(), section_builder(title));
    }

    // evidence: stale evidence cards.
    for card in cards.iter().filter(|card| card.status != "active") {
        push_item(
            &mut sections,
            "evidence",
            IntegrityItem {
                kind: "stale_evidence".to_string(),
                level: "warning".to_string(),
                title: "证据卡待复核".to_string(),
                detail: format!(
                    "证据卡因来源变化待复核（状态 {}）：{}",
                    card.status,
                    review::snippet(&card.quote)
                ),
                reference_id: card.id.clone(),
                anchor: Some(ReviewAnchor {
                    section_key: String::new(),
                    section_title: String::new(),
                    paragraph_index: -1,
                    snippet: review::snippet(&card.quote),
                }),
            },
        );
    }

    // claims: proposed claim links awaiting a decision.
    for claim in claims.iter().filter(|claim| claim.status == "proposed") {
        push_item(
            &mut sections,
            "claims",
            IntegrityItem {
                kind: "pending_claim".to_string(),
                level: "warning".to_string(),
                title: "断言连接尚未确认".to_string(),
                detail: format!(
                    "断言「{}」与来源段落的关系为「{}」，当前状态为待确认。",
                    review::snippet(&claim.claim_text),
                    claim.relation
                ),
                reference_id: claim.id.clone(),
                anchor: Some(ReviewAnchor {
                    section_key: claim.section_key.clone(),
                    section_title: section_title(&claim.section_key),
                    paragraph_index: claim.block_index,
                    snippet: review::snippet(&claim.claim_text),
                }),
            },
        );
    }

    // evidence_status: stale or rejected claim links.
    for claim in claims
        .iter()
        .filter(|claim| claim.status == "stale" || claim.status == "rejected")
    {
        let (title, detail) = if claim.status == "stale" {
            (
                "断言连接已过期",
                format!(
                    "断言「{}」在正文中已无法按原样定位，连接被标记为过期。",
                    review::snippet(&claim.claim_text)
                ),
            )
        } else {
            (
                "断言连接已被拒绝",
                format!(
                    "断言「{}」的连接已被拒绝，但相同文字仍可能保留在正文中。",
                    review::snippet(&claim.claim_text)
                ),
            )
        };
        push_item(
            &mut sections,
            "evidence_status",
            IntegrityItem {
                kind: format!("claim_{}", claim.status),
                level: "warning".to_string(),
                title: title.to_string(),
                detail,
                reference_id: claim.id.clone(),
                anchor: Some(ReviewAnchor {
                    section_key: claim.section_key.clone(),
                    section_title: section_title(&claim.section_key),
                    paragraph_index: claim.block_index,
                    snippet: review::snippet(&claim.claim_text),
                }),
            },
        );
    }

    // suggestions: pending editor suggestions for this draft.
    for suggestion in pending_suggestions(conn, &project_id, &draft.id)? {
        push_item(
            &mut sections,
            "suggestions",
            IntegrityItem {
                kind: "unreviewed_suggestion".to_string(),
                level: "warning".to_string(),
                title: "未审阅的改写建议".to_string(),
                detail: format!(
                    "段落「{}」第 {} 段有一条待审阅建议（来源 {}）：{}；原文：{}",
                    section_title(&suggestion.section_key),
                    suggestion.block_index,
                    suggestion.source,
                    review::snippet(&suggestion.rationale),
                    review::snippet(&suggestion.original_text)
                ),
                reference_id: suggestion.id.clone(),
                anchor: Some(ReviewAnchor {
                    section_key: suggestion.section_key.clone(),
                    section_title: section_title(&suggestion.section_key),
                    paragraph_index: suggestion.block_index,
                    snippet: review::snippet(&suggestion.original_text),
                }),
            },
        );
    }

    // review: deterministic review findings.
    let mut review_high = 0usize;
    let mut review_clarify = 0usize;
    let mut review_note = 0usize;
    for finding in &review.findings {
        match finding.severity.as_str() {
            "high" => review_high += 1,
            "clarify" => review_clarify += 1,
            _ => review_note += 1,
        }
        let verified = VERIFIED_FINDING_TITLES.contains(&finding.title.as_str());
        push_item(
            &mut sections,
            "review",
            IntegrityItem {
                kind: format!("review_{}", finding.category),
                level: if verified {
                    "verified_finding".to_string()
                } else {
                    "warning".to_string()
                },
                title: finding.title.clone(),
                detail: finding.observation.clone(),
                reference_id: finding.fingerprint.clone(),
                anchor: Some(finding.anchor.clone()),
            },
        );
    }

    // sources: paper library gaps and materials needing manual attention.
    let papers = project_papers_for_integrity(conn, &project_id)?;
    for paper in &papers {
        if paper.abstract_text.trim().is_empty() {
            push_item(
                &mut sections,
                "sources",
                IntegrityItem {
                    kind: "missing_abstract".to_string(),
                    level: "warning".to_string(),
                    title: "文献缺少摘要".to_string(),
                    detail: format!("文献「{}」没有摘要。", paper.title),
                    reference_id: paper.id.clone(),
                    anchor: None,
                },
            );
        }
        if !paper.has_pdf {
            push_item(
                &mut sections,
                "sources",
                IntegrityItem {
                    kind: "missing_pdf".to_string(),
                    level: "warning".to_string(),
                    title: "文献没有本地 PDF 副本".to_string(),
                    detail: format!("文献「{}」尚未关联本地 PDF 副本。", paper.title),
                    reference_id: paper.id.clone(),
                    anchor: None,
                },
            );
        }
    }
    for material in attention_materials(conn, &project_id)? {
        let error = if material.error_message.trim().is_empty() {
            String::new()
        } else {
            format!("（{}）", material.error_message)
        };
        push_item(
            &mut sections,
            "sources",
            IntegrityItem {
                kind: "material_needs_attention".to_string(),
                level: "warning".to_string(),
                title: "资料需要人工处理".to_string(),
                detail: format!(
                    "资料「{}」状态为 {}{error}。",
                    material.file_name, material.status
                ),
                reference_id: material.id.clone(),
                anchor: None,
            },
        );
    }

    // pdf: local preflight for the first project PDFs (sorted by paper id).
    for paper in papers
        .iter()
        .filter(|paper| paper.has_pdf)
        .take(MAX_PREFLIGHT_PAPERS)
    {
        match crate::annotated_pdf::preflight_paper_pdf(conn, data_dir, &project_id, &paper.id) {
            Ok(result) => {
                if result.status == "failed" {
                    let detail = result
                        .checks
                        .iter()
                        .find(|check| check.status == "fail")
                        .map(|check| format!("{}：{}", check.label, check.detail))
                        .unwrap_or_else(|| "PDF 预检失败。".to_string());
                    push_item(
                        &mut sections,
                        "pdf",
                        IntegrityItem {
                            kind: "pdf_preflight_error".to_string(),
                            level: "warning".to_string(),
                            title: "PDF 预检失败".to_string(),
                            detail,
                            reference_id: paper.id.clone(),
                            anchor: None,
                        },
                    );
                } else {
                    for check in result.checks.iter().filter(|check| check.status == "warn") {
                        push_item(
                            &mut sections,
                            "pdf",
                            IntegrityItem {
                                kind: "pdf_preflight".to_string(),
                                level: "warning".to_string(),
                                title: format!("{}：{}", check.label, check.id),
                                detail: check.detail.clone(),
                                reference_id: paper.id.clone(),
                                anchor: None,
                            },
                        );
                    }
                }
            }
            Err(err) if err.code() == crate::error::ErrorCode::NotFound => {
                push_item(
                    &mut sections,
                    "pdf",
                    IntegrityItem {
                        kind: "pdf_preflight_error".to_string(),
                        level: "warning".to_string(),
                        title: "PDF 预检失败".to_string(),
                        detail: err.message().to_string(),
                        reference_id: paper.id.clone(),
                        anchor: None,
                    },
                );
            }
            Err(_) => {
                push_item(
                    &mut sections,
                    "pdf",
                    IntegrityItem {
                        kind: "pdf_preflight_error".to_string(),
                        level: "warning".to_string(),
                        title: "PDF 预检失败".to_string(),
                        detail: "PDF 预检无法完成。".to_string(),
                        reference_id: paper.id.clone(),
                        anchor: None,
                    },
                );
            }
        }
    }

    let mut total_warnings = 0usize;
    let mut total_verified = 0usize;
    let mut ordered_sections = Vec::with_capacity(SECTION_IDS.len());
    for (id, _) in SECTION_IDS {
        let (title, items) = sections.remove(*id).unwrap_or_default();
        let warnings = items.iter().filter(|item| item.level == "warning").count();
        let verified_findings = items
            .iter()
            .filter(|item| item.level == "verified_finding")
            .count();
        total_warnings += warnings;
        total_verified += verified_findings;
        ordered_sections.push(IntegritySection {
            id: (*id).to_string(),
            title,
            items,
            counts: IntegrityCounts {
                warnings,
                verified_findings,
            },
        });
    }

    let status = if total_warnings == 0 {
        "verified".to_string()
    } else {
        "warning".to_string()
    };

    Ok(IntegrityResult {
        schema: review::INTEGRITY_SCHEMA.to_string(),
        project_id,
        draft_id: draft.id,
        generated_at: now_iso8601(),
        rule_version: review::REVIEW_RULE_VERSION.to_string(),
        status,
        sections: ordered_sections,
        summary: IntegritySummary {
            warnings: total_warnings,
            verified_findings: total_verified,
            high: review_high,
            clarify: review_clarify,
            note: review_note,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_escaping_covers_markup_and_quotes() {
        assert_eq!(
            escape_html("<script>\"x\" & 'y'</script>"),
            "&lt;script&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/script&gt;"
        );
    }

    #[test]
    fn content_hash_ignores_timestamp_only() {
        let base = json!({
            "schema": "sciark-report@1",
            "generatedAt": "2026-01-01T00:00:00.000Z",
            "findings": [],
        });
        let mut later = base.clone();
        later["generatedAt"] = json!("2026-02-02T00:00:00.000Z");
        assert_eq!(report_content_hash(&base), report_content_hash(&later));
        let mut edited = base.clone();
        edited["findings"] = json!([{ "id": "review-001" }]);
        assert_ne!(report_content_hash(&base), report_content_hash(&edited));
    }
}

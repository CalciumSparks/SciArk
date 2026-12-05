//! AN-1 structured paper analysis, classification and topic coverage.
//!
//! The core owns the deterministic rule engine so every client produces the same labels
//! from the same title/abstract/tags. A client may refine an analysis with a model and
//! send it back through `analysis.save` (`engine: "ai"`), or send a hand-edited one
//! (`engine: "manual"`); the rule engine never touches the network.
//!
//! Boundaries:
//! - Missing information is written into `missing` ("未报告"), never invented.
//! - Labels carry their axis, confidence and source; `stance` is the paper's own
//!   direction (supports / mixed / refutes / unclear), not a judgement about a claim.
//! - Coverage counts only stored analyses plus their papers; papers without an analysis
//!   are reported as missing rather than silently classified.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::store::now_iso8601;

/// Schema name reported by coverage and list responses.
pub const ANALYSIS_SCHEMA: &str = "sciark-analysis@1";

/// Classification axes.
pub const AXES: [&str; 5] = ["design", "topic", "direction", "population", "evidence"];

/// Accepted research designs (rule engine vocabulary).
pub const DESIGNS: [&str; 11] = [
    "meta_analysis",
    "systematic_review",
    "rct",
    "cohort",
    "case_control",
    "cross_sectional",
    "experiment",
    "qualitative",
    "review",
    "theoretical",
    "unknown",
];

/// Paper-level direction labels used by the coverage report.
pub const STANCES: [&str; 4] = ["supports", "mixed", "refutes", "unclear"];

/// Evidence levels.
pub const EVIDENCE_LEVELS: [&str; 4] = ["high", "moderate", "low", "unknown"];

/// Reproducibility levels.
pub const REPLICABILITY_LEVELS: [&str; 4] = ["high", "medium", "low", "unknown"];

/// Producers of an analysis.
pub const ENGINES: [&str; 3] = ["rule", "ai", "manual"];

/// Maximum length of free-text fields.
pub const MAX_TEXT_CHARS: usize = 1_000;
/// Maximum list items per structured field.
pub const MAX_ITEMS: usize = 12;
/// Maximum length of one list item.
pub const MAX_ITEM_CHARS: usize = 500;
/// Maximum number of labels.
pub const MAX_LABELS: usize = 20;
/// Maximum length of a label value.
pub const MAX_LABEL_CHARS: usize = 60;
/// Default and maximum list pages.
pub const DEFAULT_LIST_LIMIT: i64 = 50;
/// Maximum list page size.
pub const MAX_LIST_LIMIT: i64 = 100;

const CREATE_ANALYSES: &str = "\
CREATE TABLE IF NOT EXISTS paper_analyses (\n\
    project_id TEXT NOT NULL,\n\
    paper_id TEXT NOT NULL,\n\
    paper_title TEXT NOT NULL DEFAULT '',\n\
    payload TEXT NOT NULL,\n\
    engine TEXT NOT NULL,\n\
    model TEXT NOT NULL DEFAULT '',\n\
    created_at TEXT NOT NULL,\n\
    updated_at TEXT NOT NULL,\n\
    PRIMARY KEY (project_id, paper_id)\n\
);\n\
CREATE INDEX IF NOT EXISTS idx_paper_analyses_updated\n\
    ON paper_analyses (project_id, updated_at DESC);\n";

/// One classification label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisLabel {
    pub axis: String,
    pub label: String,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default = "default_rule_source")]
    pub source: String,
}

fn default_rule_source() -> String {
    "rule".to_string()
}

/// The stored structured analysis of one paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperAnalysis {
    #[serde(default)]
    pub question: String,
    #[serde(default = "default_design")]
    pub design: String,
    #[serde(default)]
    pub sample: String,
    #[serde(default = "default_stance")]
    pub stance: String,
    #[serde(default = "default_evidence")]
    pub evidence: String,
    #[serde(default = "default_replicability")]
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
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub model: String,
}

fn default_design() -> String {
    "unknown".to_string()
}
fn default_stance() -> String {
    "unclear".to_string()
}
fn default_evidence() -> String {
    "unknown".to_string()
}
fn default_replicability() -> String {
    "unknown".to_string()
}
fn default_engine() -> String {
    "manual".to_string()
}

impl Default for PaperAnalysis {
    fn default() -> Self {
        Self {
            question: String::new(),
            design: default_design(),
            sample: String::new(),
            stance: default_stance(),
            evidence: default_evidence(),
            replicability: default_replicability(),
            methods: Vec::new(),
            findings: Vec::new(),
            limitations: Vec::new(),
            missing: Vec::new(),
            labels: Vec::new(),
            confidence: 0.0,
            engine: default_engine(),
            model: String::new(),
        }
    }
}

/// A stored analysis together with its paper title.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAnalysis {
    pub project_id: String,
    pub paper_id: String,
    pub paper_title: String,
    pub analysis: PaperAnalysis,
    pub updated_at: String,
}

/// `analysis.get` / `analysis.run` / `analysis.save` params share this shape.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    #[serde(default)]
    pub analysis: Option<PaperAnalysis>,
}

/// `analysis.get` result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AnalysisResult {
    pub analysis: Option<StoredAnalysis>,
}

/// `analysis.list` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// `analysis.coverage` params.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageParams {
    #[serde(default)]
    pub project_id: String,
}

/// `analysis.list` result.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResult {
    pub schema: String,
    pub total: i64,
    pub records: Vec<StoredAnalysis>,
}

/// One topic row in the coverage report.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageRow {
    pub topic: String,
    pub total: i64,
    pub supports: i64,
    pub mixed: i64,
    pub refutes: i64,
    pub unclear: i64,
    pub missing_analysis: i64,
    pub designs: Vec<String>,
}

/// One gap in the coverage report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoverageGap {
    pub topic: String,
    pub kind: String,
    pub detail: String,
}

/// `analysis.coverage` result.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageReport {
    pub schema: String,
    pub project_id: String,
    pub total_papers: i64,
    pub analyzed: i64,
    pub missing_analysis: i64,
    pub no_abstract: i64,
    pub rows: Vec<CoverageRow>,
    pub gaps: Vec<CoverageGap>,
    pub markdown: String,
    pub generated_at: String,
}

struct PaperRow {
    title: String,
    abstract_text: String,
    tags: Vec<String>,
}

/// Ensure the analysis table exists. Additive only.
pub fn ensure_schema(conn: &Connection) -> Result<(), CoreError> {
    conn.execute_batch(CREATE_ANALYSES)
        .map_err(|err| CoreError::storage(format!("failed to create paper_analyses: {err}")))
}

fn non_empty(value: &str, field: &str) -> Result<String, CoreError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(CoreError::invalid_params(format!(
            "{field} must be a non-empty string"
        )));
    }
    Ok(trimmed.to_string())
}

fn require_paper_row(
    conn: &Connection,
    project_id: &str,
    paper_id: &str,
) -> Result<PaperRow, CoreError> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM papers WHERE id = ?1 AND project_id = ?2",
            params![paper_id, project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("failed to read papers: {err}")))?;
    if exists.is_none() {
        return Err(CoreError::not_found(format!(
            "paper {paper_id} does not exist in project {project_id}"
        )));
    }
    let columns = crate::store::table_columns(conn, "papers")?;
    let has_tags = columns.iter().any(|column| column == "tags_json");
    let sql = if has_tags {
        "SELECT COALESCE(title, ''), COALESCE(abstract, ''), COALESCE(tags_json, '[]') \
         FROM papers WHERE id = ?1 AND project_id = ?2"
    } else {
        "SELECT COALESCE(title, ''), COALESCE(abstract, ''), '[]' \
         FROM papers WHERE id = ?1 AND project_id = ?2"
    };
    conn.query_row(sql, params![paper_id, project_id], |row| {
        let title: String = row.get(0)?;
        let abstract_text: String = row.get(1)?;
        let tags_raw: String = row.get(2)?;
        Ok(PaperRow {
            title,
            abstract_text,
            tags: parse_tags(&tags_raw),
        })
    })
    .map_err(|err| CoreError::storage(format!("failed to read paper: {err}")))
}

fn parse_tags(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        if matches!(ch, '.' | '!' | '?' | '。' | '！' | '？' | ';' | '；') {
            let sentence = current.trim().to_string();
            if sentence.chars().count() >= 12 {
                out.push(sentence);
            }
            current.clear();
        }
    }
    let tail = current.trim();
    if tail.chars().count() >= 12 {
        out.push(tail.to_string());
    }
    out
}

fn collect_matching(sentences: &[String], keywords: &[&str], limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for sentence in sentences {
        let lower = sentence.to_lowercase();
        if keywords.iter().any(|keyword| lower.contains(keyword)) {
            let text = truncate(sentence, MAX_ITEM_CHARS);
            if !out.iter().any(|existing| existing == &text) {
                out.push(text);
            }
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

fn truncate(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars).collect();
    out.push('…');
    out
}

fn design_for(lower: &str) -> &'static str {
    if lower.contains("meta-analysis") || lower.contains("meta analysis") || lower.contains("系统评价")
    {
        "meta_analysis"
    } else if lower.contains("systematic review") || lower.contains("系统综述") {
        "systematic_review"
    } else if lower.contains("randomized") || lower.contains("randomised") || lower.contains("随机")
    {
        "rct"
    } else if lower.contains("cohort") || lower.contains("队列") {
        "cohort"
    } else if lower.contains("case-control") || lower.contains("case control") || lower.contains("病例对照")
    {
        "case_control"
    } else if lower.contains("cross-sectional") || lower.contains("cross sectional")
        || lower.contains("横断面")
    {
        "cross_sectional"
    } else if lower.contains("experiment") || lower.contains("in vitro") || lower.contains("in vivo")
        || lower.contains("assay") || lower.contains("实验")
    {
        "experiment"
    } else if lower.contains("qualitative") || lower.contains("interview") || lower.contains("focus group")
        || lower.contains("质性")
    {
        "qualitative"
    } else if lower.contains("review") || lower.contains("综述") {
        "review"
    } else if lower.contains("theoretical") || lower.contains("framework") || lower.contains("model")
        || lower.contains("理论")
    {
        "theoretical"
    } else {
        "unknown"
    }
}

fn stance_for(lower: &str) -> &'static str {
    if lower.contains("no significant")
        || lower.contains("no difference")
        || lower.contains("not significant")
        || lower.contains("无显著")
    {
        "refutes"
    } else if lower.contains("mixed") || lower.contains("inconsistent") || lower.contains("partially")
        || lower.contains("部分")
    {
        "mixed"
    } else if lower.contains("significantly higher")
        || lower.contains("significantly lower")
        || lower.contains("significantly increase")
        || lower.contains("significantly decrease")
        || lower.contains("significantly improved")
        || lower.contains("significantly reduced")
        || lower.contains("显著")
    {
        "supports"
    } else {
        "unclear"
    }
}

fn evidence_for(design: &str) -> &'static str {
    match design {
        "meta_analysis" | "systematic_review" | "rct" => "high",
        "cohort" | "case_control" => "moderate",
        "cross_sectional" | "experiment" | "qualitative" | "review" | "theoretical" => "low",
        _ => "unknown",
    }
}

fn population_for(lower: &str) -> Option<&'static str> {
    if lower.contains("older adult") || lower.contains("elderly") || lower.contains("老年") {
        Some("older_adults")
    } else if lower.contains("adolescen") || lower.contains("青少年") {
        Some("adolescents")
    } else if lower.contains("children") || lower.contains("儿童") {
        Some("children")
    } else if lower.contains("student") || lower.contains("学生") {
        Some("students")
    } else if lower.contains("patient") || lower.contains("患者") {
        Some("patients")
    } else if lower.contains("adult") || lower.contains("成人") {
        Some("adults")
    } else if lower.contains("mice") || lower.contains("mouse") || lower.contains("小鼠") {
        Some("mice")
    } else if lower.contains("rats") || lower.contains("大鼠") {
        Some("rats")
    } else if lower.contains("cell") || lower.contains("in vitro") || lower.contains("细胞") {
        Some("cells")
    } else {
        None
    }
}

fn extract_sample(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for marker in [" n = ", " n=", "n = ", "sample of ", "samples of ", "共 ", "participants:"] {
        if let Some(index) = lower.find(marker) {
            let rest = &lower[index + marker.len()..];
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return Some(format!("n = {digits}"));
            }
        }
    }
    for marker in [
        " participants",
        " patients",
        " subjects",
        " adults",
        " children",
        " students",
        " workers",
        " volunteers",
        " teachers",
        " mice",
        " rats",
        " samples",
    ] {
        if let Some(index) = lower.find(marker) {
            let head = &lower[..index];
            let digits: String = head
                .chars()
                .rev()
                .take_while(|ch| ch.is_ascii_digit())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if !digits.is_empty() {
                return Some(format!("n = {digits}"));
            }
        }
    }
    None
}

fn replicability_for(lower: &str) -> &'static str {
    let data = lower.contains("open data")
        || lower.contains("data availability")
        || lower.contains("data are available")
        || lower.contains("数据公开")
        || lower.contains("数据可获取");
    let code = lower.contains("code availability")
        || lower.contains("github")
        || lower.contains("代码公开")
        || lower.contains("代码可获取");
    let prereg = lower.contains("preregist") || lower.contains("pre-regist") || lower.contains("预注册");
    if data && code {
        "high"
    } else if data || code || prereg {
        "medium"
    } else {
        "unknown"
    }
}

/// Deterministic rule analysis from title/abstract/tags. Never invents a number.
pub fn rule_analysis(title: &str, abstract_text: &str, tags: &[String]) -> PaperAnalysis {
    let combined = format!("{title}. {abstract_text}");
    let lower = combined.to_lowercase();
    let sentences = sentences(&combined);
    let design = design_for(&lower);
    let stance = stance_for(&lower);
    let evidence = evidence_for(design);
    let replicability = replicability_for(&lower);
    let sample = extract_sample(&combined);
    let population = population_for(&lower);
    let topic = tags.first().cloned();

    let question = sentences
        .iter()
        .find(|sentence| sentence.trim_end().ends_with('?') || sentence.trim_end().ends_with('？'))
        .map(|sentence| truncate(sentence, MAX_TEXT_CHARS))
        .unwrap_or_else(|| truncate(title, MAX_TEXT_CHARS));

    let methods = collect_matching(
        &sentences,
        &[
            "we used", "we measured", "we collected", "was measured", "were measured", "survey",
            "interview", "assay", "randomized", "randomised", "采用", "测量", "问卷", "访谈",
        ],
        3,
    );
    let findings = collect_matching(
        &sentences,
        &[
            "we found", "results show", "results showed", "our results", "significantly",
            "p =", "p<", "p <", "我们发现", "结果显示", "显著",
        ],
        3,
    );
    let limitations = collect_matching(
        &sentences,
        &[
            "limitation", "however", "small sample", "future work", "further research",
            "局限", "不足", "未来研究",
        ],
        3,
    );

    let mut missing: Vec<String> = Vec::new();
    if abstract_text.trim().is_empty() {
        missing.push("摘要".to_string());
    }
    if design == "unknown" {
        missing.push("研究设计".to_string());
    }
    if sample.is_none() {
        missing.push("样本量".to_string());
    }
    if population.is_none() {
        missing.push("人群或样本类型".to_string());
    }
    if findings.is_empty() {
        missing.push("结论或发现".to_string());
    }
    if limitations.is_empty() {
        missing.push("局限".to_string());
    }
    if replicability == "unknown" {
        missing.push("可复现性信息".to_string());
    }
    if topic.is_none() {
        missing.push("主题标签".to_string());
    }
    if stance == "unclear" {
        missing.push("方向或覆盖结论".to_string());
    }

    let mut labels = Vec::new();
    labels.push(AnalysisLabel {
        axis: "design".to_string(),
        label: design.to_string(),
        confidence: if design == "unknown" { 0.3 } else { 0.8 },
        source: "rule".to_string(),
    });
    labels.push(AnalysisLabel {
        axis: "topic".to_string(),
        label: topic.clone().unwrap_or_else(|| "未归类".to_string()),
        confidence: if topic.is_some() { 0.9 } else { 0.2 },
        source: "rule".to_string(),
    });
    labels.push(AnalysisLabel {
        axis: "direction".to_string(),
        label: stance.to_string(),
        confidence: if stance == "unclear" { 0.3 } else { 0.7 },
        source: "rule".to_string(),
    });
    if let Some(population) = population {
        labels.push(AnalysisLabel {
            axis: "population".to_string(),
            label: population.to_string(),
            confidence: 0.7,
            source: "rule".to_string(),
        });
    }
    labels.push(AnalysisLabel {
        axis: "evidence".to_string(),
        label: evidence.to_string(),
        confidence: if evidence == "unknown" { 0.3 } else { 0.8 },
        source: "rule".to_string(),
    });

    let mut confidence: f64 = 0.2;
    if !abstract_text.trim().is_empty() {
        confidence += if abstract_text.chars().count() >= 200 { 0.3 } else { 0.15 };
    }
    if design != "unknown" {
        confidence += 0.15;
    }
    if stance != "unclear" {
        confidence += 0.1;
    }
    if topic.is_some() {
        confidence += 0.1;
    }
    if sample.is_some() {
        confidence += 0.1;
    }
    let confidence = (confidence.min(0.95) * 100.0).round() / 100.0;

    PaperAnalysis {
        question,
        design: design.to_string(),
        sample: sample.unwrap_or_default(),
        stance: stance.to_string(),
        evidence: evidence.to_string(),
        replicability: replicability.to_string(),
        methods,
        findings,
        limitations,
        missing,
        labels,
        confidence,
        engine: "rule".to_string(),
        model: String::new(),
    }
}

fn validate_list_items(items: &[String], field: &str) -> Result<Vec<String>, CoreError> {
    if items.len() > MAX_ITEMS {
        return Err(CoreError::invalid_params(format!(
            "analysis.{field} must have at most {MAX_ITEMS} items"
        )));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > MAX_ITEM_CHARS {
            return Err(CoreError::invalid_params(format!(
                "analysis.{field} items must be at most {MAX_ITEM_CHARS} characters"
            )));
        }
        out.push(trimmed.to_string());
    }
    Ok(out)
}

fn validate_choice(value: &str, allowed: &[&str], field: &str) -> Result<String, CoreError> {
    let trimmed = value.trim();
    if !allowed.contains(&trimmed) {
        return Err(CoreError::invalid_params(format!(
            "analysis.{field} must be one of {}",
            allowed.join(", ")
        )));
    }
    Ok(trimmed.to_string())
}

/// Validate a client-supplied analysis and normalise whitespace.
pub fn validate_analysis(analysis: PaperAnalysis) -> Result<PaperAnalysis, CoreError> {
    if analysis.question.chars().count() > MAX_TEXT_CHARS {
        return Err(CoreError::invalid_params(format!(
            "analysis.question must be at most {MAX_TEXT_CHARS} characters"
        )));
    }
    if analysis.sample.chars().count() > MAX_TEXT_CHARS {
        return Err(CoreError::invalid_params(format!(
            "analysis.sample must be at most {MAX_TEXT_CHARS} characters"
        )));
    }
    if analysis.model.chars().count() > 120 {
        return Err(CoreError::invalid_params(
            "analysis.model must be at most 120 characters",
        ));
    }
    if !(0.0..=1.0).contains(&analysis.confidence) {
        return Err(CoreError::invalid_params(
            "analysis.confidence must be between 0 and 1",
        ));
    }
    if analysis.labels.len() > MAX_LABELS {
        return Err(CoreError::invalid_params(format!(
            "analysis.labels must have at most {MAX_LABELS} items"
        )));
    }
    let mut labels = Vec::with_capacity(analysis.labels.len());
    for label in analysis.labels {
        labels.push(AnalysisLabel {
            axis: validate_choice(&label.axis, &AXES, "labels[].axis")?,
            label: non_empty(&label.label, "analysis.labels[].label")?,
            confidence: {
                if !(0.0..=1.0).contains(&label.confidence) {
                    return Err(CoreError::invalid_params(
                        "analysis.labels[].confidence must be between 0 and 1",
                    ));
                }
                label.confidence
            },
            source: validate_choice(
                &label.source,
                &["rule", "ai", "manual"],
                "labels[].source",
            )?,
        });
        if labels
            .last()
            .map(|label| label.label.chars().count() > MAX_LABEL_CHARS)
            .unwrap_or(false)
        {
            return Err(CoreError::invalid_params(format!(
                "analysis.labels[].label must be at most {MAX_LABEL_CHARS} characters"
            )));
        }
    }

    Ok(PaperAnalysis {
        question: analysis.question.trim().to_string(),
        design: validate_choice(&analysis.design, &DESIGNS, "design")?,
        sample: analysis.sample.trim().to_string(),
        stance: validate_choice(&analysis.stance, &STANCES, "stance")?,
        evidence: validate_choice(&analysis.evidence, &EVIDENCE_LEVELS, "evidence")?,
        replicability: validate_choice(
            &analysis.replicability,
            &REPLICABILITY_LEVELS,
            "replicability",
        )?,
        methods: validate_list_items(&analysis.methods, "methods")?,
        findings: validate_list_items(&analysis.findings, "findings")?,
        limitations: validate_list_items(&analysis.limitations, "limitations")?,
        missing: validate_list_items(&analysis.missing, "missing")?,
        labels,
        confidence: analysis.confidence,
        engine: validate_choice(&analysis.engine, &ENGINES, "engine")?,
        model: analysis.model.trim().to_string(),
    })
}

fn validate_params(
    params: PaperParams,
    require_analysis: bool,
) -> Result<(String, String, Option<PaperAnalysis>), CoreError> {
    let project_id = non_empty(&params.project_id, "params.projectId")?;
    let paper_id = non_empty(&params.paper_id, "params.paperId")?;
    let analysis = if require_analysis {
        let analysis = params
            .analysis
            .ok_or_else(|| CoreError::invalid_params("params.analysis is required"))?;
        Some(validate_analysis(analysis)?)
    } else {
        None
    };
    Ok((project_id, paper_id, analysis))
}

fn stored_from_row(row: &Row<'_>) -> rusqlite::Result<StoredAnalysis> {
    let project_id: String = row.get(0)?;
    let paper_id: String = row.get(1)?;
    let paper_title: String = row.get(2)?;
    let payload: String = row.get(3)?;
    let updated_at: String = row.get(4)?;
    let analysis: PaperAnalysis = serde_json::from_str(&payload).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(err))
    })?;
    Ok(StoredAnalysis {
        project_id,
        paper_id,
        paper_title,
        analysis,
        updated_at,
    })
}

const SELECT_ANALYSIS: &str = "\
SELECT a.project_id, a.paper_id, COALESCE(p.title, a.paper_title), a.payload, a.updated_at \
FROM paper_analyses a \
LEFT JOIN papers p ON p.id = a.paper_id AND p.project_id = a.project_id";

/// Read one stored analysis, or `None` when the paper has not been analysed yet.
pub fn get(conn: &Connection, params: PaperParams) -> Result<AnalysisResult, CoreError> {
    let (project_id, paper_id, _) = validate_params(params, false)?;
    require_paper_row(conn, &project_id, &paper_id)?;
    ensure_schema(conn)?;
    let sql = format!("{SELECT_ANALYSIS} WHERE a.project_id = ?1 AND a.paper_id = ?2");
    let analysis = conn
        .query_row(&sql, params![project_id, paper_id], stored_from_row)
        .optional()
        .map_err(|err| CoreError::storage(format!("failed to read analysis: {err}")))?;
    Ok(AnalysisResult { analysis })
}

/// Write a validated analysis (engine `rule`, `ai` or `manual`).
pub fn save(conn: &Connection, params: PaperParams) -> Result<StoredAnalysis, CoreError> {
    let (project_id, paper_id, analysis) = validate_params(params, true)?;
    let analysis = analysis.expect("validated above");
    let paper = require_paper_row(conn, &project_id, &paper_id)?;
    ensure_schema(conn)?;
    let now = now_iso8601();
    let payload = serde_json::to_string(&analysis)
        .map_err(|err| CoreError::storage(format!("failed to encode analysis: {err}")))?;
    conn.execute(
        "INSERT INTO paper_analyses \
         (project_id, paper_id, paper_title, payload, engine, model, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7) \
         ON CONFLICT(project_id, paper_id) DO UPDATE SET \
           paper_title = excluded.paper_title, payload = excluded.payload, \
           engine = excluded.engine, model = excluded.model, updated_at = excluded.updated_at",
        params![
            project_id,
            paper_id,
            &paper.title,
            payload,
            &analysis.engine,
            &analysis.model,
            now
        ],
    )
    .map_err(|err| CoreError::storage(format!("failed to save analysis: {err}")))?;
    Ok(StoredAnalysis {
        project_id,
        paper_id,
        paper_title: paper.title,
        analysis,
        updated_at: now,
    })
}

/// Run the deterministic rule engine for one paper and persist the result.
pub fn run(conn: &Connection, params: PaperParams) -> Result<StoredAnalysis, CoreError> {
    let (project_id, paper_id, _) = validate_params(params, false)?;
    let paper = require_paper_row(conn, &project_id, &paper_id)?;
    let analysis = rule_analysis(&paper.title, &paper.abstract_text, &paper.tags);
    save(
        conn,
        PaperParams {
            project_id,
            paper_id,
            analysis: Some(analysis),
        },
    )
}

/// List stored analyses, newest first.
pub fn list(conn: &Connection, params: ListParams) -> Result<ListResult, CoreError> {
    let project_id = non_empty(&params.project_id, "params.projectId")?;
    let limit = params.limit.unwrap_or(DEFAULT_LIST_LIMIT);
    if !(1..=MAX_LIST_LIMIT).contains(&limit) {
        return Err(CoreError::invalid_params(format!(
            "params.limit must be between 1 and {MAX_LIST_LIMIT}"
        )));
    }
    ensure_schema(conn)?;
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM paper_analyses WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .map_err(|err| CoreError::storage(format!("failed to count analyses: {err}")))?;
    let sql = format!(
        "{SELECT_ANALYSIS} WHERE a.project_id = ?1 ORDER BY a.updated_at DESC, a.paper_id ASC LIMIT ?2"
    );
    let mut statement = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("failed to prepare analysis list: {err}")))?;
    let records = statement
        .query_map(params![project_id, limit], stored_from_row)
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|err| CoreError::storage(format!("failed to list analyses: {err}")))?;
    Ok(ListResult {
        schema: ANALYSIS_SCHEMA.to_string(),
        total,
        records,
    })
}

fn topic_of(tags: &[String]) -> String {
    tags.first()
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| "未归类".to_string())
}

/// Build the topic coverage report. Only stored analyses contribute a stance; every
/// paper contributes to its topic so missing analyses stay visible.
pub fn coverage(conn: &Connection, project_id: &str) -> Result<CoverageReport, CoreError> {
    ensure_schema(conn)?;
    let columns = crate::store::table_columns(conn, "papers")?;
    if columns.is_empty() {
        return Err(CoreError::not_found(format!(
            "project {project_id} has no paper library yet"
        )));
    }
    let has_tags = columns.iter().any(|column| column == "tags_json");
    let has_abstract = columns.iter().any(|column| column == "abstract");
    let tags_expr = if has_tags {
        "COALESCE(tags_json, '[]')"
    } else {
        "'[]'"
    };
    let abstract_expr = if has_abstract {
        "COALESCE(abstract, '')"
    } else {
        "''"
    };
    let paper_sql = format!(
        "SELECT id, COALESCE(title, ''), {abstract_expr}, {tags_expr} FROM papers WHERE project_id = ?1"
    );
    let mut statement = conn
        .prepare(&paper_sql)
        .map_err(|err| CoreError::storage(format!("failed to prepare coverage: {err}")))?;
    let papers = statement
        .query_map(params![project_id], |row| {
            let id: String = row.get(0)?;
            let title: String = row.get(1)?;
            let abstract_text: String = row.get(2)?;
            let tags_raw: String = row.get(3)?;
            Ok((id, title, abstract_text, parse_tags(&tags_raw)))
        })
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|err| CoreError::storage(format!("failed to read coverage papers: {err}")))?;

    let analysis_sql = "SELECT paper_id, payload FROM paper_analyses WHERE project_id = ?1";
    let mut statement = conn
        .prepare(analysis_sql)
        .map_err(|err| CoreError::storage(format!("failed to prepare coverage analyses: {err}")))?;
    let analyses: Vec<(String, PaperAnalysis)> = statement
        .query_map(params![project_id], |row| {
            let paper_id: String = row.get(0)?;
            let payload: String = row.get(1)?;
            let analysis: PaperAnalysis = serde_json::from_str(&payload).map_err(|err| {
                rusqlite::Error::FromSqlConversionFailure(
                    1,
                    rusqlite::types::Type::Text,
                    Box::new(err),
                )
            })?;
            Ok((paper_id, analysis))
        })
        .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
        .map_err(|err| CoreError::storage(format!("failed to read coverage analyses: {err}")))?;

    let by_paper: std::collections::HashMap<&str, &PaperAnalysis> = analyses
        .iter()
        .map(|(paper_id, analysis)| (paper_id.as_str(), analysis))
        .collect();

    let total_papers = papers.len() as i64;
    let analyzed = analyses.len() as i64;
    let no_abstract = papers
        .iter()
        .filter(|(_, _, abstract_text, _)| abstract_text.trim().is_empty())
        .count() as i64;

    let mut rows: std::collections::BTreeMap<String, CoverageRow> = std::collections::BTreeMap::new();
    for (id, _title, _abstract_text, tags) in &papers {
        let topic = topic_of(tags);
        let row = rows.entry(topic.clone()).or_insert_with(|| CoverageRow {
            topic,
            total: 0,
            supports: 0,
            mixed: 0,
            refutes: 0,
            unclear: 0,
            missing_analysis: 0,
            designs: Vec::new(),
        });
        row.total += 1;
        match by_paper.get(id.as_str()) {
            Some(analysis) => {
                match analysis.stance.as_str() {
                    "supports" => row.supports += 1,
                    "mixed" => row.mixed += 1,
                    "refutes" => row.refutes += 1,
                    _ => row.unclear += 1,
                }
                if analysis.design != "unknown" && !row.designs.contains(&analysis.design) {
                    row.designs.push(analysis.design.clone());
                }
            }
            None => {
                row.missing_analysis += 1;
                row.unclear += 1;
            }
        }
    }
    let rows: Vec<CoverageRow> = rows.into_values().collect();

    let mut gaps = Vec::new();
    for row in &rows {
        if row.total < 2 {
            gaps.push(CoverageGap {
                topic: row.topic.clone(),
                kind: "thin".to_string(),
                detail: format!("只有 {} 篇，主题证据偏薄", row.total),
            });
        }
        if row.supports == 0 {
            gaps.push(CoverageGap {
                topic: row.topic.clone(),
                kind: "no_support".to_string(),
                detail: "没有标记为支持的论文".to_string(),
            });
        }
        let strong = rows_design_is_strong(row);
        if !strong {
            gaps.push(CoverageGap {
                topic: row.topic.clone(),
                kind: "weak_design".to_string(),
                detail: "没有元分析、系统综述、随机对照或队列设计".to_string(),
            });
        }
        if row.missing_analysis > 0 {
            gaps.push(CoverageGap {
                topic: row.topic.clone(),
                kind: "missing_analysis".to_string(),
                detail: format!("{} 篇尚未分析", row.missing_analysis),
            });
        }
    }
    if no_abstract > 0 {
        gaps.push(CoverageGap {
            topic: "全部".to_string(),
            kind: "no_abstract".to_string(),
            detail: format!("{no_abstract} 篇没有摘要，规则分类置信度会偏低"),
        });
    }

    let mut markdown = String::new();
    markdown.push_str("## 主题覆盖声明\n\n");
    markdown.push_str(&format!(
        "本课题共 {total_papers} 篇文献，其中 {analyzed} 篇有结构化分析、{} 篇尚未分析。\n\n",
        total_papers - analyzed
    ));
    markdown.push_str("| 主题 | 篇数 | 支持 | 混合 | 否定 | 不明确 | 未分析 | 设计 |\n");
    markdown.push_str("| --- | --- | --- | --- | --- | --- | --- | --- |\n");
    for row in &rows {
        markdown.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row.topic,
            row.total,
            row.supports,
            row.mixed,
            row.refutes,
            row.unclear,
            row.missing_analysis,
            if row.designs.is_empty() {
                "未识别".to_string()
            } else {
                row.designs.join("、")
            }
        ));
    }
    if gaps.is_empty() {
        markdown.push_str("\n未发现覆盖缺口。\n");
    } else {
        markdown.push_str("\n缺口：\n");
        for gap in &gaps {
            markdown.push_str(&format!("- {}（{}）：{}\n", gap.topic, gap.kind, gap.detail));
        }
    }
    markdown.push_str(
        "\n> 计数来自题录/摘要的规则分类与已保存的分析，不代表对全文结论的最终判定；\
         未分析文献按“不明确”计。引用与页码仍需回到原文核对。\n",
    );

    Ok(CoverageReport {
        schema: ANALYSIS_SCHEMA.to_string(),
        project_id: project_id.to_string(),
        total_papers,
        analyzed,
        missing_analysis: total_papers - analyzed,
        no_abstract,
        rows,
        gaps,
        markdown,
        generated_at: now_iso8601(),
    })
}

fn rows_design_is_strong(row: &CoverageRow) -> bool {
    row.designs.iter().any(|design| {
        matches!(
            design.as_str(),
            "meta_analysis" | "systematic_review" | "rct" | "cohort" | "case_control"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch(
            "CREATE TABLE papers (\n\
                id TEXT PRIMARY KEY,\n\
                project_id TEXT NOT NULL,\n\
                title TEXT NOT NULL DEFAULT '',\n\
                abstract TEXT NOT NULL DEFAULT '',\n\
                tags_json TEXT NOT NULL DEFAULT '[]'\n\
            );",
        )
        .expect("papers schema");
        ensure_schema(&conn).expect("analysis schema");
        conn.execute(
            "INSERT INTO papers (id, project_id, title, abstract, tags_json) VALUES \
             ('p1', 'proj', 'Sleep restriction and cognition', \
              'We randomized 120 adults. The intervention significantly improved working memory. \
               However the sample was small. Data availability: open data. Code available on GitHub.', \
              '[\"sleep\"]'), \
             ('p2', 'proj', 'A cohort of older adults', \
              'This cohort study followed 300 patients for two years. No significant difference was found.', \
              '[\"sleep\",\"aging\"]'), \
             ('p3', 'proj', 'A narrative review', 'We review the literature.', '[]')",
            [],
        )
        .expect("seed papers");
        conn
    }

    #[test]
    fn rule_analysis_extracts_design_stance_and_missing() {
        let analysis = rule_analysis(
            "Sleep restriction and cognition",
            "We randomized 120 adults. The intervention significantly improved working memory. \
             However the sample was small. Data availability: open data.",
            &["sleep".to_string()],
        );
        assert_eq!(analysis.design, "rct");
        assert_eq!(analysis.stance, "supports");
        assert_eq!(analysis.evidence, "high");
        assert_eq!(analysis.sample, "n = 120");
        assert_eq!(analysis.replicability, "medium");
        assert!(analysis.labels.iter().any(|label| label.axis == "topic" && label.label == "sleep"));
        assert!(analysis.missing.is_empty(), "unexpected missing: {:?}", analysis.missing);
    }

    #[test]
    fn extract_sample_reads_student_counts() {
        assert_eq!(extract_sample("We randomized 80 students."), Some("n = 80".to_string()));
        assert_eq!(extract_sample("A cohort of 300 patients was followed."), Some("n = 300".to_string()));
        assert_eq!(extract_sample("No numeric detail here."), None);
    }

    #[test]
    fn rule_analysis_reports_missing_instead_of_inventing() {
        let analysis = rule_analysis("A narrative review", "We review the literature.", &[]);
        assert_eq!(analysis.design, "review");
        assert_eq!(analysis.stance, "unclear");
        assert_eq!(analysis.sample, "");
        assert!(analysis.missing.contains(&"样本量".to_string()));
        assert!(analysis.missing.contains(&"主题标签".to_string()));
        assert!(analysis.confidence < 0.6);
    }

    #[test]
    fn run_persists_and_get_reads_back() {
        let conn = setup();
        let stored = run(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: None,
            },
        )
        .expect("run");
        assert_eq!(stored.analysis.engine, "rule");
        let found = get(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: None,
            },
        )
        .expect("get");
        assert_eq!(found.analysis.expect("stored").analysis.design, "rct");
    }

    #[test]
    fn save_rejects_invalid_choice_and_confidence() {
        let conn = setup();
        let mut analysis = rule_analysis("x", "abstract", &["t".to_string()]);
        analysis.design = "not-a-design".into();
        let err = save(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: Some(analysis),
            },
        )
        .expect_err("invalid design");
        assert_eq!(err.code(), crate::error::ErrorCode::InvalidParams);

        let mut analysis = rule_analysis("x", "abstract", &["t".to_string()]);
        analysis.confidence = 1.5;
        let err = save(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: Some(analysis),
            },
        )
        .expect_err("bad confidence");
        assert_eq!(err.code(), crate::error::ErrorCode::InvalidParams);
    }

    #[test]
    fn unknown_paper_is_not_found() {
        let conn = setup();
        let err = run(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "missing".into(),
                analysis: None,
            },
        )
        .expect_err("missing paper");
        assert_eq!(err.code(), crate::error::ErrorCode::NotFound);
    }

    #[test]
    fn coverage_counts_stances_and_gaps() {
        let conn = setup();
        run(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: None,
            },
        )
        .expect("run p1");
        let report = coverage(&conn, "proj").expect("coverage");
        assert_eq!(report.total_papers, 3);
        assert_eq!(report.analyzed, 1);
        assert_eq!(report.missing_analysis, 2);
        let sleep = report.rows.iter().find(|row| row.topic == "sleep").expect("sleep row");
        assert_eq!(sleep.total, 2);
        assert_eq!(sleep.supports, 1);
        assert_eq!(sleep.unclear, 1);
        assert!(report.gaps.iter().any(|gap| gap.kind == "missing_analysis"));
        assert!(report.markdown.contains("主题覆盖声明"));
    }

    #[test]
    fn list_returns_newest_first_and_caps_limit() {
        let conn = setup();
        for paper in ["p1", "p2"] {
            run(
                &conn,
                PaperParams {
                    project_id: "proj".into(),
                    paper_id: paper.into(),
                    analysis: None,
                },
            )
            .expect("run");
        }
        let listed = list(
            &conn,
            ListParams {
                project_id: "proj".into(),
                limit: Some(10),
            },
        )
        .expect("list");
        assert_eq!(listed.total, 2);
        assert_eq!(listed.records.len(), 2);
        let err = list(
            &conn,
            ListParams {
                project_id: "proj".into(),
                limit: Some(0),
            },
        )
        .expect_err("limit 0");
        assert_eq!(err.code(), crate::error::ErrorCode::InvalidParams);
    }

    #[test]
    fn ai_save_keeps_engine_and_model() {
        let conn = setup();
        let mut analysis = rule_analysis("x", "abstract", &["t".to_string()]);
        analysis.engine = "ai".into();
        analysis.model = "deepseek-chat".into();
        let stored = save(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: Some(analysis),
            },
        )
        .expect("save ai");
        assert_eq!(stored.analysis.engine, "ai");
        assert_eq!(stored.analysis.model, "deepseek-chat");
    }

    #[test]
    fn save_requires_analysis_payload() {
        let conn = setup();
        let err = save(
            &conn,
            PaperParams {
                project_id: "proj".into(),
                paper_id: "p1".into(),
                analysis: None,
            },
        )
        .expect_err("missing analysis");
        assert_eq!(err.code(), crate::error::ErrorCode::InvalidParams);
    }
}

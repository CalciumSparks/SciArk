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
//! - The rule layer is conservative and negation-aware: a negated safety statement is not
//!   a refutation of efficacy, explicit data/code unavailability lowers replicability,
//!   and rule evidence is capped at `moderate` (high requires a manual/model appraisal).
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
    let tags_expr = paper_tags_expression(&columns);
    let sql = format!(
        "SELECT COALESCE(title, ''), COALESCE(abstract, ''), {tags_expr} \
         FROM papers WHERE id = ?1 AND project_id = ?2"
    );
    conn.query_row(sql.as_str(), params![paper_id, project_id], |row| {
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

fn paper_tags_expression(columns: &[String]) -> &'static str {
    let has_tags_json = columns.iter().any(|column| column == "tags_json");
    let has_legacy_tags = columns.iter().any(|column| column == "tags");
    match (has_tags_json, has_legacy_tags) {
        (true, true) => "COALESCE(NULLIF(tags_json, ''), NULLIF(tags, ''), '[]')",
        (true, false) => "COALESCE(tags_json, '[]')",
        (false, true) => "COALESCE(NULLIF(tags, ''), '[]')",
        (false, false) => "'[]'",
    }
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
    if lower.contains("meta-analysis")
        || lower.contains("meta analysis")
        || lower.contains("系统评价")
    {
        "meta_analysis"
    } else if lower.contains("systematic review") || lower.contains("系统综述") {
        "systematic_review"
    } else if lower.contains("randomized") || lower.contains("randomised") || lower.contains("随机")
    {
        "rct"
    } else if lower.contains("cohort") || lower.contains("队列") {
        "cohort"
    } else if lower.contains("case-control")
        || lower.contains("case control")
        || lower.contains("病例对照")
    {
        "case_control"
    } else if lower.contains("cross-sectional")
        || lower.contains("cross sectional")
        || lower.contains("横断面")
    {
        "cross_sectional"
    } else if lower.contains("experiment")
        || lower.contains("in vitro")
        || lower.contains("in vivo")
        || lower.contains("assay")
        || lower.contains("实验")
    {
        "experiment"
    } else if lower.contains("qualitative")
        || lower.contains("interview")
        || lower.contains("focus group")
        || lower.contains("质性")
    {
        "qualitative"
    } else if lower.contains("review") || lower.contains("综述") {
        "review"
    } else if lower.contains("theoretical")
        || lower.contains("framework")
        || lower.contains("model")
        || lower.contains("理论")
    {
        "theoretical"
    } else {
        "unknown"
    }
}

// ---------------------------------------------------------------------------
// Deterministic, negation-aware lexical scans
// ---------------------------------------------------------------------------

fn is_contrast_boundary(token: &str) -> bool {
    matches!(
        token,
        "but"
            | "however"
            | "although"
            | "though"
            | "whereas"
            | "yet"
            | "while"
            | "nevertheless"
            | "nonetheless"
    )
}

fn is_stance_boundary(token: &str) -> bool {
    is_contrast_boundary(token) || matches!(token, "and" | "or")
}

fn is_negator(token: &str) -> bool {
    matches!(
        token,
        "no" | "not"
            | "never"
            | "none"
            | "neither"
            | "nor"
            | "without"
            | "cannot"
            | "cant"
            | "can't"
            | "couldn't"
            | "didn't"
            | "doesn't"
            | "don't"
            | "won't"
            | "wouldn't"
            | "shouldn't"
            | "isn't"
            | "wasn't"
            | "weren't"
            | "aren't"
            | "hasn't"
            | "haven't"
            | "hadn't"
            | "unable"
            | "lack"
            | "lacks"
            | "lacked"
            | "lacking"
            | "absence"
            | "absent"
            | "failed"
            | "fail"
            | "fails"
            | "non"
            | "unavailable"
            | "inaccessible"
            | "declined"
            | "refused"
    )
}

fn normalize_scan_text(text: &str) -> String {
    let mut normalized = text
        .replace('’', "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for filler in ["however", "though", "nevertheless", "nonetheless"] {
        normalized = normalized.replace(&format!(", {filler}, "), " ");
    }
    normalized
}

fn scan_clauses(text: &str) -> Vec<String> {
    normalize_scan_text(text)
        .split(|character: char| {
            matches!(
                character,
                '.' | '!' | '?' | ';' | ',' | '。' | '！' | '？' | '；' | '，'
            )
        })
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn word_tokens(clause: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for character in clause.chars() {
        if character.is_alphanumeric() || character == '\'' {
            current.extend(character.to_lowercase());
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn negated_before(tokens: &[String], start: usize, window: usize) -> bool {
    let mut index = start;
    let mut remaining = window;
    while index > 0 && remaining > 0 {
        index -= 1;
        remaining -= 1;
        let token = tokens[index].as_str();
        // "not only" is additive, not a negation of the following claim.
        if token == "only" && index > 0 && tokens[index - 1] == "not" {
            index -= 1;
            continue;
        }
        if is_stance_boundary(token) {
            break;
        }
        if is_negator(token) {
            return true;
        }
    }
    false
}

fn negated_after(tokens: &[String], start: usize) -> bool {
    let mut seen = 0;
    let mut index = start;
    while index < tokens.len() && seen < 3 {
        let token = tokens[index].as_str();
        if is_stance_boundary(token) {
            break;
        }
        if token == "not" && tokens.get(index + 1).is_some_and(|next| next == "only") {
            index += 2;
            seen += 2;
            continue;
        }
        if matches!(token, "not" | "never") {
            return true;
        }
        seen += 1;
        index += 1;
    }
    false
}

fn is_harm_word(token: &str) -> bool {
    token.starts_with("advers")
        || token.starts_with("harm")
        || token.starts_with("toxicit")
        || matches!(
            token,
            "safety" | "tolerability" | "complication" | "complications"
        )
}

/// Whether the tokens after a cue name an adverse/safety outcome. Stop at a
/// qualifier ("without ...", "and ...") so benefits reported alongside a clean
/// safety profile are not mistaken for harm outcomes.
fn has_harm_outcome(tokens: &[String], after: usize, max_tokens: usize) -> bool {
    let end = (after + max_tokens).min(tokens.len());
    let mut index = after;
    while index < end {
        let token = tokens[index].as_str();
        if matches!(
            token,
            "without"
                | "no"
                | "not"
                | "never"
                | "and"
                | "or"
                | "but"
                | "yet"
                | "although"
                | "though"
        ) {
            break;
        }
        if is_harm_word(token) {
            return true;
        }
        if token == "side"
            && index + 1 < tokens.len()
            && matches!(tokens[index + 1].as_str(), "effect" | "effects")
        {
            return true;
        }
        index += 1;
    }
    false
}

fn is_positive_outcome(token: &str) -> bool {
    matches!(
        token,
        "improved"
            | "improves"
            | "improve"
            | "improving"
            | "improvement"
            | "improvements"
            | "reduced"
            | "reduces"
            | "reduce"
            | "reducing"
            | "reduction"
            | "reductions"
            | "increased"
            | "increases"
            | "increase"
            | "increasing"
            | "decreased"
            | "decreases"
            | "decrease"
            | "decreasing"
            | "higher"
            | "lower"
            | "greater"
            | "better"
            | "effective"
            | "efficacious"
            | "efficacy"
            | "benefit"
            | "benefits"
            | "beneficial"
            | "benefited"
            | "benefitted"
            | "superior"
            | "outperformed"
            | "outperforms"
            | "outperform"
    )
}

/// Positive words that are meaningful efficacy claims without "significantly".
/// Direction-ambiguous comparatives (higher/lower/increase) stay gated on the
/// significance cue so "higher mortality" is not turned into support.
fn is_standalone_support_outcome(token: &str) -> bool {
    matches!(
        token,
        "improved"
            | "improves"
            | "improve"
            | "improving"
            | "improvement"
            | "improvements"
            | "reduced"
            | "reduces"
            | "reduce"
            | "reducing"
            | "reduction"
            | "reductions"
            | "effective"
            | "efficacious"
            | "efficacy"
            | "benefit"
            | "benefits"
            | "beneficial"
            | "benefited"
            | "benefitted"
            | "superior"
            | "outperformed"
            | "outperforms"
            | "outperform"
    )
}

fn is_negative_outcome_word(token: &str) -> bool {
    matches!(
        token,
        "ineffective" | "inefficacious" | "inferior" | "worse" | "worsened" | "worsens"
    )
}

fn is_mixed_word(token: &str) -> bool {
    matches!(
        token,
        "mixed" | "inconsistent" | "partially" | "partial" | "conflicting" | "contradictory"
    )
}

fn has_plain_negative_claim(tokens: &[String]) -> bool {
    const PATTERNS: &[&[&str]] = &[
        &["no", "difference"],
        &["no", "differences"],
        &["no", "effect"],
        &["no", "effects"],
        &["no", "association"],
        &["no", "associations"],
        &["no", "advantage"],
        &["not", "different"],
        &["did", "not", "differ"],
    ];
    for pattern in PATTERNS {
        if tokens.len() < pattern.len() {
            continue;
        }
        for start in 0..=tokens.len() - pattern.len() {
            if pattern
                .iter()
                .zip(&tokens[start..start + pattern.len()])
                .all(|(expected, actual)| *expected == actual.as_str())
                && !has_harm_outcome(tokens, start + pattern.len(), 5)
            {
                return true;
            }
        }
    }
    false
}

fn scan_stance_chinese(clause: &str, support: &mut bool, refute: &mut bool, mixed: &mut bool) {
    let harm_terms = ["不良反应", "不良事件", "副作用", "毒性", "毒副", "安全性"];
    if (clause.contains("部分") || clause.contains("不一致"))
        && !clause.contains("并非不一致")
        && !clause.contains("无不一致")
    {
        *mixed = true;
    }
    for (index, _) in clause.match_indices("显著") {
        let prefix: String = clause[..index]
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let prefix = prefix
            .replace("不但", "")
            .replace("不仅", "")
            .replace("不只", "")
            .replace("不光", "");
        let negated = ["无", "未", "不", "没", "非"]
            .iter()
            .any(|marker| prefix.contains(marker));
        let suffix: String = clause[index + "显著".len()..].chars().take(10).collect();
        if harm_terms.iter().any(|term| suffix.contains(term)) {
            continue;
        }
        if negated {
            *refute = true;
        } else {
            *support = true;
        }
    }
    let clause_mentions_harm = harm_terms.iter().any(|term| clause.contains(term));
    if !clause_mentions_harm
        && [
            "无统计学意义",
            "未改善",
            "未提高",
            "未降低",
            "未减少",
            "无改善",
            "无疗效",
            "未见效",
            "无效",
            "无明显改善",
            "无明显效果",
            "无明显差异",
            "无差异",
        ]
        .iter()
        .any(|phrase| clause.contains(phrase))
    {
        *refute = true;
    }
}

fn scan_stance_clause(clause: &str, support: &mut bool, refute: &mut bool, mixed: &mut bool) {
    let tokens = word_tokens(clause);
    for (index, token) in tokens.iter().enumerate() {
        let token = token.as_str();
        if matches!(token, "significant" | "significantly") {
            if negated_before(&tokens, index, 6) {
                // "No significant adverse effects" is a safety statement, not a
                // refutation of efficacy.
                if !has_harm_outcome(&tokens, index + 1, 7) {
                    *refute = true;
                }
            } else if !has_harm_outcome(&tokens, index + 1, 4) {
                let end = (index + 4).min(tokens.len());
                if tokens[index + 1..end]
                    .iter()
                    .any(|next| is_positive_outcome(next))
                {
                    if negated_after(&tokens, index + 1) {
                        *refute = true;
                    } else {
                        *support = true;
                    }
                }
            }
        }
        if is_positive_outcome(token) {
            let negated = negated_before(&tokens, index, 6) || negated_after(&tokens, index + 1);
            let harm = has_harm_outcome(&tokens, index + 1, 3);
            if !harm {
                if negated {
                    *refute = true;
                } else if is_standalone_support_outcome(token) {
                    *support = true;
                }
            }
        }
        if is_negative_outcome_word(token) && !negated_before(&tokens, index, 4) {
            *refute = true;
        }
        if is_mixed_word(token) {
            let negated = negated_before(&tokens, index, 4) || negated_after(&tokens, index + 1);
            if !negated {
                *mixed = true;
            }
        }
    }
    if has_plain_negative_claim(&tokens) {
        *refute = true;
    }
    scan_stance_chinese(clause, support, refute, mixed);
}

fn stance_for(text: &str) -> &'static str {
    let mut support = false;
    let mut refute = false;
    let mut mixed = false;
    for clause in scan_clauses(text) {
        scan_stance_clause(&clause, &mut support, &mut refute, &mut mixed);
    }
    if mixed || (support && refute) {
        "mixed"
    } else if support {
        "supports"
    } else if refute {
        "refutes"
    } else {
        "unclear"
    }
}

fn has_reporting_detail(lower: &str, sample_known: bool) -> bool {
    if sample_known {
        return true;
    }
    const SIGNALS: &[&str] = &[
        "confidence interval",
        "95% ci",
        "95%ci",
        "effect size",
        "odds ratio",
        "hazard ratio",
        "risk ratio",
        "relative risk",
        "standardized mean",
        "mean difference",
        "p =",
        "p<",
        "p <",
        "p=",
        "p-value",
        "p value",
        "pooled",
        "random-effects",
        "fixed-effects",
        "risk of bias",
        "preregistered",
        "pre-registered",
        "double-blind",
        "double blind",
        "placebo",
        "control group",
        "randomly assigned",
        "randomly allocated",
    ];
    SIGNALS.iter().any(|signal| lower.contains(signal))
}

/// Rule evidence is deliberately capped at `moderate`: a title/abstract keyword
/// scan cannot appraise risk of bias or verify the outcome data, so `high` stays
/// reserved for a manual or model-assisted appraisal. Even `moderate` requires
/// a reportable detail (sample size, estimate/interval, or design detail) beyond
/// the design keyword itself. Observational and exploratory designs stay `low`.
fn evidence_for(
    design: &str,
    abstract_text: &str,
    lower: &str,
    sample_known: bool,
) -> &'static str {
    if abstract_text.trim().is_empty() {
        return "unknown";
    }
    match design {
        "meta_analysis" | "systematic_review" | "rct" => {
            if has_reporting_detail(lower, sample_known) {
                "moderate"
            } else {
                "low"
            }
        }
        "unknown" => "unknown",
        _ => "low",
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
    for marker in [
        " n = ",
        " n=",
        "n = ",
        "sample of ",
        "samples of ",
        "共 ",
        "participants:",
    ] {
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
            let digits = digits_before_role(&lower[..index]);
            if !digits.is_empty() {
                return Some(format!("n = {digits}"));
            }
        }
    }
    None
}

/// Read a count immediately before a role noun, tolerating up to two plain
/// modifier words such as "180 shift workers" or "120 older adults". Stopwords
/// and non-alphabetic tokens end the walk so unrelated nearby numbers (years,
/// section labels) are never mistaken for sample sizes.
fn digits_before_role(head: &str) -> String {
    let mut offset = head.len();
    let mut words = 0usize;
    while words < 2 {
        let trimmed = head[..offset].trim_end_matches([' ', '\t']);
        if trimmed.is_empty()
            || !trimmed.ends_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '-')
        {
            return String::new();
        }
        let word_start = trimmed
            .char_indices()
            .rev()
            .find(|(_, ch)| !ch.is_ascii_alphanumeric() && *ch != '-')
            .map(|(index, ch)| index + ch.len_utf8())
            .unwrap_or(0);
        let word = &trimmed[word_start..];
        if word.chars().all(|ch| ch.is_ascii_digit()) {
            return word.to_string();
        }
        if !word.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '-') {
            return String::new();
        }
        if is_role_stopword(word) {
            return String::new();
        }
        words += 1;
        offset = word_start;
    }
    // The token before the modifiers must be a standalone count.
    trailing_ascii_digits(&head[..offset])
}

fn trailing_ascii_digits(text: &str) -> String {
    let trimmed = text.trim_end_matches([' ', '\t']);
    trimmed
        .chars()
        .rev()
        .take_while(|ch| ch.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

fn is_role_stopword(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "of"
            | "in"
            | "on"
            | "at"
            | "to"
            | "for"
            | "with"
            | "from"
            | "by"
            | "and"
            | "or"
            | "we"
            | "they"
            | "were"
            | "was"
            | "are"
            | "is"
            | "study"
            | "trial"
            | "cohort"
            | "group"
            | "groups"
    )
}

#[derive(Debug, Default, Clone, Copy)]
struct AvailabilityArtifacts {
    data: bool,
    code: bool,
}

#[derive(Debug, Default)]
struct ReplicabilitySignals {
    data_positive: bool,
    data_negative: bool,
    data_restricted: bool,
    code_positive: bool,
    code_negative: bool,
    code_restricted: bool,
    preregistered: bool,
}

impl ReplicabilitySignals {
    fn mark_positive(&mut self, artifacts: AvailabilityArtifacts, restricted: bool) {
        if artifacts.data {
            self.data_positive = true;
            self.data_restricted |= restricted;
        }
        if artifacts.code {
            self.code_positive = true;
            self.code_restricted |= restricted;
        }
    }

    fn mark_negative(&mut self, artifacts: AvailabilityArtifacts) {
        if artifacts.data {
            self.data_negative = true;
        }
        if artifacts.code {
            self.code_negative = true;
        }
        self.data_restricted &= !artifacts.data;
        self.code_restricted &= !artifacts.code;
    }
}

fn is_data_word(token: &str) -> bool {
    matches!(token, "data" | "dataset" | "datasets")
}

fn is_code_word(token: &str) -> bool {
    matches!(token, "code" | "codes" | "script" | "scripts" | "software")
}

fn is_code_platform(token: &str) -> bool {
    matches!(token, "github" | "gitlab")
}

fn is_repository_platform(token: &str) -> bool {
    matches!(
        token,
        "github" | "gitlab" | "zenodo" | "osf" | "figshare" | "dryad" | "repository"
    )
}

/// A predicate that can affirmatively state availability. The noun
/// "availability" is intentionally absent: a heading alone proves nothing.
fn is_availability_predicate(token: &str) -> bool {
    matches!(
        token,
        "available"
            | "open"
            | "openly"
            | "public"
            | "publicly"
            | "accessible"
            | "accessed"
            | "obtainable"
            | "obtained"
            | "shared"
            | "share"
            | "sharing"
            | "shares"
            | "deposited"
            | "deposit"
            | "deposits"
            | "released"
            | "release"
            | "releases"
            | "provided"
            | "provide"
            | "provides"
            | "downloadable"
            | "downloaded"
            | "download"
            | "supplementary"
            | "accompanying"
    )
}

fn is_negative_availability_token(token: &str) -> bool {
    matches!(
        token,
        "unavailable"
            | "inaccessible"
            | "unshared"
            | "restricted"
            | "withheld"
            | "proprietary"
            | "absent"
            | "missing"
            | "none"
    )
}

fn negated_before_availability(tokens: &[String], start: usize) -> bool {
    let mut index = start;
    let mut seen = 0;
    let mut saw_artifact = false;
    while index > 0 && seen < 7 {
        index -= 1;
        seen += 1;
        let token = tokens[index].as_str();
        if is_contrast_boundary(token) {
            break;
        }
        // A preceding predicate belongs to another clause once an artifact was
        // encountered; modifiers such as "publicly" are crossed on purpose.
        if (is_availability_predicate(token) || is_repository_platform(token))
            && saw_artifact
            && !matches!(token, "open" | "openly" | "public" | "publicly")
        {
            break;
        }
        if is_negator(token) {
            return true;
        }
        if is_data_word(token) || is_code_word(token) {
            saw_artifact = true;
        }
    }
    false
}

fn artifacts_before_cue(tokens: &[String], cue_index: usize) -> AvailabilityArtifacts {
    let mut artifacts = AvailabilityArtifacts::default();
    let mut index = cue_index;
    let mut seen = 0;
    while index > 0 && seen < 8 {
        index -= 1;
        seen += 1;
        let token = tokens[index].as_str();
        if is_contrast_boundary(token) {
            break;
        }
        if is_data_word(token) {
            artifacts.data = true;
        }
        if is_code_word(token) || is_code_platform(token) {
            artifacts.code = true;
        }
        if (is_availability_predicate(token)
            || is_repository_platform(token)
            || is_negative_availability_token(token))
            && (artifacts.data || artifacts.code)
        {
            break;
        }
    }
    if !artifacts.data && !artifacts.code {
        for token in tokens.iter().skip(cue_index + 1).take(2) {
            if is_data_word(token) {
                artifacts.data = true;
            }
            if is_code_word(token) || is_code_platform(token) {
                artifacts.code = true;
            }
        }
    }
    artifacts
}

fn scan_replicability_chinese(clause: &str, signals: &mut ReplicabilitySignals) {
    let cues = [
        "公开",
        "开放",
        "可获取",
        "可获得",
        "可用",
        "可访问",
        "可下载",
        "可共享",
        "已上传",
        "已共享",
        "已提供",
        "共享",
        "提供",
        "获取",
        "下载",
        "开源",
        "github",
        "gitlab",
        "zenodo",
        "osf",
    ];
    let negation_markers = [
        "不", "未", "无", "没", "非", "无法", "不可", "不能", "拒绝", "禁止",
    ];
    let restricted_markers = ["请求", "申请", "索取", "合理要求"];
    for (keyword, is_data) in [("数据", true), ("代码", false)] {
        for (keyword_index, _) in clause.match_indices(keyword) {
            let start = clause[..keyword_index]
                .char_indices()
                .rev()
                .nth(11)
                .map(|(index, _)| index)
                .unwrap_or(0);
            let after_keyword = keyword_index + keyword.len();
            let end = clause[after_keyword..]
                .char_indices()
                .nth(20)
                .map(|(index, _)| after_keyword + index)
                .unwrap_or(clause.len());
            let window = &clause[start..end];
            let restricted = restricted_markers
                .iter()
                .any(|marker| window.contains(marker));
            for cue in cues {
                for (cue_index, _) in window.match_indices(cue) {
                    let prefix_start = window[..cue_index]
                        .char_indices()
                        .rev()
                        .nth(3)
                        .map(|(index, _)| index)
                        .unwrap_or(0);
                    let prefix = &window[prefix_start..cue_index];
                    let negated = negation_markers
                        .iter()
                        .any(|marker| prefix.contains(marker));
                    let artifacts = AvailabilityArtifacts {
                        data: is_data,
                        code: !is_data,
                    };
                    if negated {
                        signals.mark_negative(artifacts);
                    } else {
                        signals.mark_positive(artifacts, restricted);
                    }
                }
            }
        }
    }
}

fn scan_replicability_clause(clause: &str, signals: &mut ReplicabilitySignals) {
    let tokens = word_tokens(clause);
    if tokens
        .windows(2)
        .any(|pair| pair[0] == "n" && pair[1] == "a")
    {
        let artifacts = AvailabilityArtifacts {
            data: tokens.iter().any(|token| is_data_word(token)) || clause.contains("数据"),
            code: tokens.iter().any(|token| is_code_word(token)) || clause.contains("代码"),
        };
        signals.mark_negative(artifacts);
    }
    let has_explicit_predicate = tokens.iter().any(|token| is_availability_predicate(token));
    let restricted = tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "request" | "requests" | "requested" | "requesting"
        )
    }) || ["请求", "申请", "索取"]
        .iter()
        .any(|marker| clause.contains(marker));

    for (index, token) in tokens.iter().enumerate() {
        let token = token.as_str();
        let mut cue: Option<bool> = None;
        let mut implicit_code = false;
        if is_negative_availability_token(token)
            || (matches!(token, "applicable" | "availability")
                && negated_before_availability(&tokens, index))
        {
            cue = Some(false);
        } else if is_availability_predicate(token) {
            cue = Some(!negated_before_availability(&tokens, index));
        } else if is_repository_platform(token) && !has_explicit_predicate {
            cue = Some(!negated_before_availability(&tokens, index));
            implicit_code = is_code_platform(token);
        }
        if let Some(positive) = cue {
            let mut artifacts = artifacts_before_cue(&tokens, index);
            if implicit_code && !artifacts.data && !artifacts.code {
                artifacts.code = true;
            }
            if !artifacts.data && !artifacts.code {
                continue;
            }
            if positive {
                signals.mark_positive(artifacts, restricted);
            } else {
                signals.mark_negative(artifacts);
            }
        }
    }

    for (index, token) in tokens.iter().enumerate() {
        let token = token.as_str();
        let is_prereg = token.starts_with("preregist")
            || token.starts_with("pre-regist")
            || token == "preregistration"
            || (token == "pre"
                && tokens
                    .get(index + 1)
                    .is_some_and(|next| next.starts_with("regist")));
        if is_prereg && !negated_before(&tokens, index, 4) {
            signals.preregistered = true;
        }
    }
    let prereg_negative_markers = ["未", "没有", "无", "不", "没"];
    for phrase in ["预注册", "预先注册"] {
        for (index, _) in clause.match_indices(phrase) {
            let prefix: String = clause[..index].chars().rev().take(4).collect();
            if !prereg_negative_markers
                .iter()
                .any(|marker| prefix.contains(marker))
            {
                signals.preregistered = true;
            }
        }
    }

    scan_replicability_chinese(clause, signals);
}

fn replicability_for(text: &str) -> &'static str {
    let mut signals = ReplicabilitySignals::default();
    for clause in scan_clauses(text) {
        scan_replicability_clause(&clause, &mut signals);
    }
    if signals.data_positive
        && signals.code_positive
        && !signals.data_negative
        && !signals.code_negative
        && !signals.data_restricted
        && !signals.code_restricted
    {
        "high"
    } else if signals.data_positive || signals.code_positive || signals.preregistered {
        "medium"
    } else if signals.data_negative || signals.code_negative {
        "low"
    } else {
        "unknown"
    }
}

/// Conservative deterministic rule analysis from title/abstract/tags. Never invents a
/// number, never upgrades a design keyword to `high` evidence, and ignores negated
/// safety claims when deciding whether the paper supports or refutes a benefit.
pub fn rule_analysis(title: &str, abstract_text: &str, tags: &[String]) -> PaperAnalysis {
    let combined = format!("{title}. {abstract_text}");
    let lower = combined.to_lowercase();
    let sentences = sentences(&combined);
    let design = design_for(&lower);
    let stance = stance_for(&lower);
    let sample = extract_sample(&combined);
    let evidence = evidence_for(design, abstract_text, &lower, sample.is_some());
    let replicability = replicability_for(&lower);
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
            "we used",
            "we measured",
            "we collected",
            "was measured",
            "were measured",
            "survey",
            "interview",
            "assay",
            "randomized",
            "randomised",
            "采用",
            "测量",
            "问卷",
            "访谈",
        ],
        3,
    );
    let findings = collect_matching(
        &sentences,
        &[
            "we found",
            "results show",
            "results showed",
            "our results",
            "significantly",
            "p =",
            "p<",
            "p <",
            "我们发现",
            "结果显示",
            "显著",
        ],
        3,
    );
    let limitations = collect_matching(
        &sentences,
        &[
            "limitation",
            "however",
            "small sample",
            "future work",
            "further research",
            "局限",
            "不足",
            "未来研究",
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
        confidence: if design == "unknown" { 0.3 } else { 0.7 },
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
        confidence: if stance == "unclear" { 0.3 } else { 0.55 },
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
        confidence: match evidence {
            "moderate" => 0.55,
            "low" => 0.4,
            "unknown" => 0.3,
            _ => 0.3,
        },
        source: "rule".to_string(),
    });

    let mut confidence: f64 = 0.2;
    if !abstract_text.trim().is_empty() {
        confidence += if abstract_text.chars().count() >= 200 {
            0.3
        } else {
            0.15
        };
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
    // Lexical rules should not present near-certainty; leave that to verified appraisals.
    let confidence = (confidence.min(0.8) * 100.0).round() / 100.0;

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
            source: validate_choice(&label.source, &["rule", "ai", "manual"], "labels[].source")?,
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
    let has_abstract = columns.iter().any(|column| column == "abstract");
    let tags_expr = paper_tags_expression(&columns);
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

    let mut rows: std::collections::BTreeMap<String, CoverageRow> =
        std::collections::BTreeMap::new();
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
            markdown.push_str(&format!(
                "- {}（{}）：{}\n",
                gap.topic, gap.kind, gap.detail
            ));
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
        // Keyword rules can report a moderate signal, never a high evidence grade.
        assert_eq!(analysis.evidence, "moderate");
        assert_eq!(analysis.sample, "n = 120");
        assert_eq!(analysis.replicability, "medium");
        assert!(analysis
            .labels
            .iter()
            .any(|label| label.axis == "topic" && label.label == "sleep"));
        assert!(
            analysis.missing.is_empty(),
            "unexpected missing: {:?}",
            analysis.missing
        );
    }

    #[test]
    fn load_paper_falls_back_to_legacy_tags_when_json_tags_are_empty() {
        let conn = Connection::open_in_memory().expect("memory db");
        conn.execute_batch(
            "CREATE TABLE papers (
                id TEXT PRIMARY KEY,
                project_id TEXT NOT NULL,
                title TEXT NOT NULL DEFAULT '',
                abstract TEXT NOT NULL DEFAULT '',
                tags TEXT NOT NULL DEFAULT '',
                tags_json TEXT NOT NULL DEFAULT ''
            );",
        )
        .expect("papers schema");
        ensure_schema(&conn).expect("analysis schema");
        conn.execute(
            "INSERT INTO papers (id, project_id, title, abstract, tags, tags_json)
             VALUES ('legacy', 'proj', 'Sleep trial',
                     'We randomized 40 adults and found improved sleep quality.',
                     '[\"sleep\"]', '')",
            [],
        )
        .expect("seed paper");

        let stored = run(
            &conn,
            PaperParams {
                project_id: "proj".to_string(),
                paper_id: "legacy".to_string(),
                analysis: None,
            },
        )
        .expect("run analysis");
        assert!(stored
            .analysis
            .labels
            .iter()
            .any(|label| label.axis == "topic" && label.label == "sleep"));
    }

    #[test]
    fn extract_sample_reads_student_counts() {
        assert_eq!(
            extract_sample("We randomized 80 students."),
            Some("n = 80".to_string())
        );
        assert_eq!(
            extract_sample("A cohort of 300 patients was followed."),
            Some("n = 300".to_string())
        );
        assert_eq!(
            extract_sample("We used a randomized controlled trial of 180 shift workers."),
            Some("n = 180".to_string())
        );
        assert_eq!(
            extract_sample("We enrolled 120 older adults."),
            Some("n = 120".to_string())
        );
        assert_eq!(extract_sample("No numeric detail here."), None);
        assert_eq!(extract_sample("In 2023, patients were enrolled."), None);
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
        let sleep = report
            .rows
            .iter()
            .find(|row| row.topic == "sleep")
            .expect("sleep row");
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

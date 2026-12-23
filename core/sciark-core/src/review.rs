//! Deterministic, neutral pre-submission review ("复核") of a structured draft.
//!
//! The review is a pure read of the project's draft, evidence cards and claim links. It never
//! calls a model and never accuses an author of misconduct: every finding pairs a verifiable
//! textual observation with a benign alternative explanation and an actionable clarification
//! question, following the dual-track review pattern (data/fact track + logic/argument track)
//! of the super-anon-sci paper-detective workflow.
//!
//! Reviewers can record a disposition per finding (pending, resolved, needs_material,
//! false_positive, cannot_verify) through `review.decide`; the decision is keyed by a stable
//! fingerprint derived from the finding's category, title and anchor, so it survives re-runs
//! and follows edits to the underlying text.
//!
//! `checkedAt` and decision timestamps are the only non-deterministic fields; re-running the
//! review over the same database state yields the same findings in the same order.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::evidence::{self, ClaimLink, EvidenceCard};
use crate::store::now_iso8601;

/// Schema tag returned by `review.run`.
pub const REVIEW_SCHEMA: &str = "sciark-review@1";
/// Rule version reported by `review.run`, `review.report` and `integrity.report`.
pub const REVIEW_RULE_VERSION: &str = "sciark-review-rules@1";
/// Rule version of `statcheck.run`.
pub const STAT_RULE_VERSION: &str = "sciark-statcheck@1";
/// Schema tag of audit / review report payloads.
pub const AUDIT_SCHEMA: &str = "sciark-audit@1";
/// Schema tag of `integrity.report`.
pub const INTEGRITY_SCHEMA: &str = "sciark-integrity@1";
/// Schema tag of `figure.*` payloads.
pub const FIGURE_SCHEMA: &str = "sciark-figures@1";
/// Schema tag of `papers.preflight`.
pub const PREFLIGHT_SCHEMA: &str = "sciark-pdf-preflight@1";
/// Schema tag of the exported review report object.
pub const REPORT_SCHEMA: &str = "sciark-report@1";
/// Upper bound on returned findings; `summary.truncated` is true when the cap applies.
pub const MAX_FINDINGS: usize = 200;
const SNIPPET_CHARS: usize = 160;
const MAX_NOTE_CHARS: usize = 1000;

/// Reviewer dispositions for a finding.
pub const DISPOSITION_PENDING: &str = "pending";
pub const DISPOSITION_RESOLVED: &str = "resolved";
pub const DISPOSITION_NEEDS_MATERIAL: &str = "needs_material";
pub const DISPOSITION_FALSE_POSITIVE: &str = "false_positive";
pub const DISPOSITION_CANNOT_VERIFY: &str = "cannot_verify";
const DISPOSITIONS: &[&str] = &[
    DISPOSITION_PENDING,
    DISPOSITION_RESOLVED,
    DISPOSITION_NEEDS_MATERIAL,
    DISPOSITION_FALSE_POSITIVE,
    DISPOSITION_CANNOT_VERIFY,
];

/// Absolute / overclaiming wording that is worth restating with a scope or hedged verb.
const OVERCLAIM_TERMS: &[&str] = &[
    "首次",
    "前所未有",
    "史无前例",
    "填补空白",
    "完全证明",
    "彻底证明",
    "彻底解决",
    "百分之百",
    "毫无疑问",
    "毋庸置疑",
    "无可争议",
    "世界领先",
    "国际领先",
    "最先进",
    "完美",
];

/// Subjective or accusatory wording. The review only asks for neutral restatement; it never
/// repeats the accusation as a conclusion.
const ACCUSATORY_TERMS: &[&str] = &[
    "造假",
    "伪造",
    "篡改",
    "抄袭",
    "学术不端",
    "欺诈",
    "骗局",
    "骗子",
];

/// Expressions that usually rely on a source, a measurement or a study.
const ASSERTION_TERMS: &[&str] = &[
    "表明",
    "显示",
    "证明",
    "发现",
    "导致",
    "引起",
    "提高",
    "降低",
    "促进",
    "抑制",
    "显著",
    "研究表明",
    "结果显示",
    "数据表明",
    "已有研究",
    "文献指出",
    "据统计",
    "正相关",
    "负相关",
];

/// English limitation markers are matched case-insensitively against lowercased text.
const LIMITATION_TERMS: &[&str] = &["局限", "不足", "限制", "未来研究", "展望", "limitation"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewRunParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDecideParams {
    pub project_id: String,
    pub fingerprint: String,
    pub disposition: String,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewAnchor {
    pub section_key: String,
    pub section_title: String,
    /// Paragraph index inside the section (aligned with claim `blockIndex`); `-1` when the
    /// finding is not anchored to a paragraph.
    pub paragraph_index: i64,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFinding {
    pub id: String,
    /// Stable 16-hex fingerprint of category + title + anchor; used by `review.decide`.
    pub fingerprint: String,
    /// `high` (高优先待核查), `clarify` (建议澄清) or `note` (细节备忘).
    pub severity: String,
    /// `citation`, `statistics`, `logic`, `language` or `structure`.
    pub category: String,
    pub title: String,
    pub anchor: ReviewAnchor,
    /// Verifiable textual observation produced by the deterministic check.
    pub observation: String,
    /// Plausible non-misconduct explanation for the observation.
    pub alternative: String,
    /// Actionable check or neutral clarification question for the author.
    pub question: String,
    /// Reviewer disposition: `pending`, `resolved`, `needs_material`, `false_positive` or
    /// `cannot_verify`.
    pub disposition: String,
    /// Optional reviewer note explaining the disposition.
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCategoryCounts {
    pub citation: usize,
    pub statistics: usize,
    pub logic: usize,
    pub language: usize,
    pub structure: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDispositionCounts {
    pub pending: usize,
    pub resolved: usize,
    pub needs_material: usize,
    pub false_positive: usize,
    pub cannot_verify: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummary {
    pub total: usize,
    pub high: usize,
    pub clarify: usize,
    pub note: usize,
    pub by_category: ReviewCategoryCounts,
    pub by_disposition: ReviewDispositionCounts,
    /// Count of findings whose disposition is not `pending`.
    pub reviewed: usize,
    pub truncated: bool,
    pub sections: usize,
    pub paragraphs: usize,
    pub claims: usize,
    pub accepted_claims: usize,
    pub pending_claims: usize,
    pub evidence: usize,
    pub active_evidence: usize,
    pub stale_evidence: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub draft_title: String,
    pub checked_at: String,
    /// Rule version of the deterministic checks (additive 0.28).
    pub rule_version: String,
    /// SHA-256 over the canonical review inputs (additive 0.28).
    pub input_hash: String,
    pub summary: ReviewSummary,
    pub findings: Vec<ReviewFinding>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDecisionResult {
    pub fingerprint: String,
    pub disposition: String,
    pub note: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct StoredDecision {
    pub disposition: String,
    pub note: String,
}

struct SectionView {
    key: String,
    title: String,
    /// Raw blank-line blocks; the index matches `claim_links.block_index`.
    blocks: Vec<String>,
}

struct FindingDraft {
    severity: &'static str,
    category: &'static str,
    title: &'static str,
    anchor: ReviewAnchor,
    observation: String,
    alternative: &'static str,
    question: &'static str,
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "high" => 0,
        "clarify" => 1,
        _ => 2,
    }
}

pub(crate) fn snippet(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= SNIPPET_CHARS {
        return collapsed;
    }
    let mut cut: String = collapsed.chars().take(SNIPPET_CHARS).collect();
    cut.push('…');
    cut
}

fn anchor(section: Option<&SectionView>, index: i64, text: &str) -> ReviewAnchor {
    ReviewAnchor {
        section_key: section.map(|s| s.key.clone()).unwrap_or_default(),
        section_title: section.map(|s| s.title.clone()).unwrap_or_default(),
        paragraph_index: index,
        snippet: snippet(text),
    }
}

fn root_anchor(text: &str) -> ReviewAnchor {
    ReviewAnchor {
        section_key: String::new(),
        section_title: String::new(),
        paragraph_index: -1,
        snippet: snippet(text),
    }
}

fn matched_terms<'a>(text: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    let mut found = Vec::new();
    for term in terms {
        if text.contains(term) {
            found.push(*term);
        }
    }
    found
}

fn quote_terms(terms: &[&str]) -> String {
    terms
        .iter()
        .take(6)
        .map(|term| format!("「{term}」"))
        .collect::<Vec<_>>()
        .join("、")
}

/// Extract quantitative expressions worth tracing back to an evidence quote:
/// percentages, decimals, values after `=`, `<`, `>`, `≈`, `±`, and `倍` ratios.
/// Plain integers (years, counts of sections, citation labels like `P3`) are ignored so the
/// review does not drown in noise.
/// Quantitative tokens with their character ranges `(token, start, end)`.
pub(crate) fn quantitative_token_spans(text: &str) -> Vec<(String, usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens: Vec<(String, usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_number = c.is_ascii_digit()
            || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit());
        if !starts_number {
            i += 1;
            continue;
        }
        // Digits glued to a Latin identifier (P3, T1, R2, COVID-19) are labels, not quantities.
        if i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',') {
            i += 1;
        }
        while i > start && matches!(chars[i - 1], '.' | ',') {
            i -= 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let number: String = chars[start..i].iter().collect();
        let mut token = number.replace(',', "");
        if token.starts_with('.') {
            token.insert(0, '0');
        }
        let mut end = i;
        let mut j = end;
        while j < chars.len() && chars[j] == ' ' {
            j += 1;
        }
        if j < chars.len() && chars[j] == '%' {
            token.push('%');
            end = j + 1;
        }
        let mut k = end;
        while k < chars.len() && chars[k] == ' ' {
            k += 1;
        }
        if k < chars.len() && chars[k] == '倍' {
            token.push('倍');
            end = k + 1;
        }
        i = end;
        let mut p = start;
        while p > 0 && chars[p - 1] == ' ' {
            p -= 1;
        }
        let before = if p > 0 { chars[p - 1] } else { ' ' };
        let quantitative = token.contains('%')
            || token.contains('倍')
            || token.contains('.')
            || matches!(before, '=' | '<' | '>' | '≈' | '±');
        if quantitative {
            tokens.push((token, start, end));
        }
    }
    tokens
}

pub(crate) fn quantitative_tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (token, _, _) in quantitative_token_spans(text) {
        if seen.insert(token.clone()) {
            tokens.push(token);
        }
    }
    tokens
}

fn limitation_present(text: &str) -> bool {
    let lower = text.to_lowercase();
    LIMITATION_TERMS.iter().any(|term| lower.contains(term))
}

pub(crate) fn split_blocks(content: &str) -> Vec<String> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    // Same separator as `evidence::find_block` so `blockIndex` stays aligned with claims.
    normalized
        .split("\n\n")
        .map(|block| block.trim().to_string())
        .collect()
}

fn relation_label(relation: &str) -> &str {
    match relation {
        "support" => "支持",
        "contradict" => "矛盾",
        _ => "提及",
    }
}

fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Stable identity of a finding: same category, title and anchor => same fingerprint.
fn finding_fingerprint(category: &str, title: &str, anchor: &ReviewAnchor) -> String {
    let material = format!(
        "{category}\u{1f}{title}\u{1f}{}\u{1f}{}\u{1f}{}",
        anchor.section_key, anchor.paragraph_index, anchor.snippet
    );
    sha256_hex(&material)[..16].to_string()
}

fn validate_fingerprint(raw: &str) -> Result<String, CoreError> {
    let value = raw.trim().to_ascii_lowercase();
    if value.is_empty() || value.len() > 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(CoreError::invalid_params(
            "fingerprint must be 1..=64 hexadecimal characters",
        ));
    }
    Ok(value)
}

/// `review.decide`: record (or reset) the reviewer disposition of one finding.
pub fn decide(
    conn: &Connection,
    params: ReviewDecideParams,
) -> Result<ReviewDecisionResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let fingerprint = validate_fingerprint(&params.fingerprint)?;
    let disposition = params.disposition.trim().to_string();
    if !DISPOSITIONS.contains(&disposition.as_str()) {
        return Err(CoreError::invalid_params(
            "disposition must be pending, resolved, needs_material, false_positive or cannot_verify",
        ));
    }
    let note = params.note.unwrap_or_default().trim().to_string();
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(CoreError::invalid_params(format!(
            "note must be at most {MAX_NOTE_CHARS} characters"
        )));
    }
    let now = now_iso8601();
    if disposition == DISPOSITION_PENDING {
        conn.execute(
            "DELETE FROM review_decisions WHERE project_id=?1 AND fingerprint=?2",
            params![project_id, fingerprint],
        )
        .map_err(|err| CoreError::storage(format!("cannot reset review decision: {err}")))?;
        return Ok(ReviewDecisionResult {
            fingerprint,
            disposition,
            note: String::new(),
            updated_at: now,
        });
    }
    conn.execute(
        "INSERT INTO review_decisions(project_id, fingerprint, disposition, note, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?5)
         ON CONFLICT(project_id, fingerprint) DO UPDATE SET disposition=?3, note=?4, updated_at=?5",
        params![project_id, fingerprint, disposition, note, now],
    )
    .map_err(|err| CoreError::storage(format!("cannot save review decision: {err}")))?;
    Ok(ReviewDecisionResult {
        fingerprint,
        disposition,
        note,
        updated_at: now,
    })
}

fn load_decisions(
    conn: &Connection,
    project_id: &str,
) -> Result<HashMap<String, StoredDecision>, CoreError> {
    let mut stmt = conn
        .prepare("SELECT fingerprint, disposition, note FROM review_decisions WHERE project_id=?1")
        .map_err(|err| CoreError::storage(format!("cannot query review decisions: {err}")))?;
    let rows = stmt
        .query_map(params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                StoredDecision {
                    disposition: row.get(1)?,
                    note: row.get(2)?,
                },
            ))
        })
        .map_err(|err| CoreError::storage(format!("cannot query review decisions: {err}")))?;
    let mut decisions = HashMap::new();
    for row in rows {
        let (fingerprint, decision) =
            row.map_err(|err| CoreError::storage(format!("cannot read review decision: {err}")))?;
        decisions.insert(fingerprint, decision);
    }
    Ok(decisions)
}

/// `review.run`: deterministic neutral review of a draft.
pub fn run_review(conn: &Connection, params: ReviewRunParams) -> Result<ReviewResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft_id = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let draft: DraftDocument = drafts::get_draft(conn, &project_id, draft_id)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))?;
    let cards = evidence::cards_for_project(conn, &project_id)?;
    let claims = evidence::claims_for_draft(conn, &project_id, &draft.id)?;
    let decisions = load_decisions(conn, &project_id)?;
    Ok(build_review(
        &project_id,
        &draft,
        &cards,
        &claims,
        &decisions,
    ))
}

/// Pure part of `review.run`, kept separate so tests can exercise rule edge cases directly.
pub fn build_review(
    project_id: &str,
    draft: &DraftDocument,
    cards: &[EvidenceCard],
    claims: &[ClaimLink],
    decisions: &HashMap<String, StoredDecision>,
) -> ReviewResult {
    let sections: Vec<SectionView> = draft
        .sections
        .iter()
        .map(|section| SectionView {
            key: section.key.clone(),
            title: section.title.clone(),
            blocks: split_blocks(&section.content),
        })
        .collect();

    let active_cards: Vec<&EvidenceCard> = cards
        .iter()
        .filter(|card| card.status == "active")
        .collect();
    let mut evidence_tokens: HashSet<String> = HashSet::new();
    for card in &active_cards {
        for token in quantitative_tokens(&card.quote) {
            evidence_tokens.insert(token);
        }
    }

    let mut findings: Vec<FindingDraft> = Vec::new();

    if sections.is_empty() {
        findings.push(FindingDraft {
            severity: "note",
            category: "structure",
            title: "文稿尚无章节",
            anchor: root_anchor(&draft.title),
            observation: format!(
                "文稿「{}」当前没有任何章节，也没有可复核的正文段落。",
                draft.title.trim()
            ),
            alternative: "可能还没有开始撰写，或内容仍在其他文稿、模板或本地文件中。",
            question: "如果准备投稿，请先在成稿页建立章节并写入正文，再重新复核。",
        });
    }

    let mut paragraph_total = 0usize;
    let mut has_limitations = false;

    for section in &sections {
        let non_empty: Vec<(usize, &String)> = section
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| !block.is_empty())
            .collect();
        if non_empty.is_empty() {
            findings.push(FindingDraft {
                severity: "note",
                category: "structure",
                title: "章节尚未填写正文",
                anchor: anchor(Some(section), -1, &section.title),
                observation: format!(
                    "章节「{}」（{}）没有正文段落。",
                    section.title.trim(),
                    section.key
                ),
                alternative: "可能是稍后撰写的占位章节，或内容暂存在其他文稿或模板中。",
                question: "这是否是投稿前的预期状态？如不需要该章节，可在成稿页移除或补充内容。",
            });
            continue;
        }

        for (index, block) in non_empty {
            paragraph_total += 1;
            if limitation_present(block) {
                has_limitations = true;
            }
            let section_anchor = Some(section);
            let paragraph_index = index as i64;
            let chars = block.chars().count();
            let quantities = quantitative_tokens(block);

            // Track A (data/fact): quantitative wording that no active evidence quote supports.
            if !quantities.is_empty() {
                let unsupported: Vec<String> = quantities
                    .iter()
                    .filter(|token| !evidence_tokens.contains(*token))
                    .cloned()
                    .collect();
                if !unsupported.is_empty() {
                    let listed = unsupported
                        .iter()
                        .take(6)
                        .map(|token| format!("「{token}」"))
                        .collect::<Vec<_>>()
                        .join("、");
                    let more = if unsupported.len() > 6 { " 等" } else { "" };
                    findings.push(FindingDraft {
                        severity: "clarify",
                        category: "statistics",
                        title: "数字或统计表述未见于证据摘录",
                        anchor: anchor(section_anchor, paragraph_index, block),
                        observation: format!(
                            "段落包含定量表述{listed}{more}，但在当前课题 {} 张有效证据卡的摘录中未找到相同数值。",
                            active_cards.len()
                        ),
                        alternative: "这些数值可能来自尚未摘录的表格、图注、补充材料、标准阈值（如 p<0.05）或作者自行计算的结果。",
                        question: "请确认这些数值的出处与计算口径；若来自外部资料，建议在研读页保存为证据卡并在综合页确认对应断言。",
                    });
                }
            }

            // Logic/argument track: absolute or overclaiming wording.
            let overclaims = matched_terms(block, OVERCLAIM_TERMS);
            if !overclaims.is_empty() {
                findings.push(FindingDraft {
                    severity: "clarify",
                    category: "language",
                    title: "绝对化或过度声称的表述",
                    anchor: anchor(section_anchor, paragraph_index, block),
                    observation: format!(
                        "段落包含绝对化或强声称措辞：{}。",
                        quote_terms(&overclaims)
                    ),
                    alternative: "该表述可能只在本次检索范围、样本或实验条件下成立，也可能是翻译腔或行文习惯。",
                    question: "是否可改为带范围的表述（如「在本研究范围内」「提示」），并补充支持该强度的依据？",
                });
            }

            // Objective neutrality: accusatory wording in the manuscript itself.
            let accusatory = matched_terms(block, ACCUSATORY_TERMS);
            if !accusatory.is_empty() {
                findings.push(FindingDraft {
                    severity: "clarify",
                    category: "language",
                    title: "可能带有指控或主观定性色彩的措辞",
                    anchor: anchor(section_anchor, paragraph_index, block),
                    observation: format!(
                        "段落出现措辞：{}。复核只记录字面事实，不对作者或研究对象作任何定性。",
                        quote_terms(&accusatory)
                    ),
                    alternative: "该词可能是在转述他人观点、引用政策文件，或是研究对象的领域术语（例如金融欺诈研究）。",
                    question: "请确认它是否为转述或领域术语；若是作者判断，建议改为客观描述并附可核验的具体证据。",
                });
            }

            // Logic/argument track: assertion wording with no claim link at all.
            let has_claim = claims.iter().any(|claim| {
                claim.section_key == section.key && claim.block_index == paragraph_index
            });
            if !has_claim && chars >= 40 {
                let assertions = matched_terms(block, ASSERTION_TERMS);
                if !assertions.is_empty() || !quantities.is_empty() {
                    let trigger = if !assertions.is_empty() {
                        format!("表述{}", quote_terms(&assertions))
                    } else {
                        "定量表述".to_string()
                    };
                    findings.push(FindingDraft {
                        severity: "clarify",
                        category: "citation",
                        title: "事实或因果表述尚未连接证据",
                        anchor: anchor(section_anchor, paragraph_index, block),
                        observation: format!(
                            "段落共 {chars} 字，包含{trigger}，但该段尚未建立任何断言—证据连接。"
                        ),
                        alternative: "该段可能是背景铺垫、研究设计说明或作者的方法学陈述，本来就不需要引用。",
                        question: "该段是否依赖具体文献或数据？若是，请先在研读页摘为证据卡，再到综合页确认断言连接；若为作者的方法说明，可忽略本条。",
                    });
                }
            }

            // Additive 0.28 statistics consistency checks: appended after the existing
            // per-paragraph checks so the stable sort keeps the original finding order.
            for stat_finding in crate::statcheck::review_findings_for_block(block) {
                findings.push(FindingDraft {
                    severity: "clarify",
                    category: "statistics",
                    title: stat_finding.title,
                    anchor: anchor(section_anchor, paragraph_index, block),
                    observation: stat_finding.observation,
                    alternative: stat_finding.alternative,
                    question: stat_finding.question,
                });
            }
        }
    }

    // Claim links: pending, rejected, stale, or anchored outside the current section.
    for claim in claims {
        let section = sections.iter().find(|view| view.key == claim.section_key);
        let in_range = section
            .map(|view| claim.block_index >= 0 && (claim.block_index as usize) < view.blocks.len())
            .unwrap_or(false);
        let section_title = section.map(|view| view.title.clone()).unwrap_or_default();
        let claim_anchor = ReviewAnchor {
            section_key: claim.section_key.clone(),
            section_title,
            paragraph_index: claim.block_index,
            snippet: snippet(&claim.claim_text),
        };
        if !in_range {
            findings.push(FindingDraft {
                severity: "clarify",
                category: "citation",
                title: "断言锚点已超出当前章节",
                anchor: claim_anchor,
                observation: format!(
                    "断言「{}」锚定在章节「{}」第 {} 段（从 0 起），但该章节当前不存在这一段。",
                    snippet(&claim.claim_text),
                    claim.section_key,
                    claim.block_index
                ),
                alternative: "正文可能已经过正常删改或重排，旧断言文本不再位于原段落。",
                question: "请回到综合页检查这条断言；若主张仍保留在正文中，请重新建立断言连接，否则可忽略。",
            });
            continue;
        }
        match claim.status.as_str() {
            "proposed" => findings.push(FindingDraft {
                severity: "clarify",
                category: "logic",
                title: "断言连接尚未确认",
                anchor: claim_anchor,
                observation: format!(
                    "断言「{}」与来源段落的关系为「{}」，当前状态为待确认。",
                    snippet(&claim.claim_text),
                    relation_label(&claim.relation)
                ),
                alternative: "连接可能刚由分析或 AI 建议生成，尚未来得及逐条对照原文。",
                question: "请对照来源段落，在综合页接受或拒绝这条断言连接，再继续成稿。",
            }),
            "rejected" => findings.push(FindingDraft {
                severity: "note",
                category: "logic",
                title: "断言连接已被拒绝，正文仍保留该主张",
                anchor: claim_anchor,
                observation: format!(
                    "断言「{}」的「{}」连接已被拒绝，但相同文字仍在当前段落中。",
                    snippet(&claim.claim_text),
                    relation_label(&claim.relation)
                ),
                alternative: "拒绝可能只表示这条证据不足以支撑关系，正文表述本身也许成立，但需要换一个来源。",
                question: "请确认正文是否仍需要这条主张；若是，请补充更合适的证据卡并重新建立连接。",
            }),
            "stale" => findings.push(FindingDraft {
                severity: "high",
                category: "citation",
                title: "断言连接已过期",
                anchor: claim_anchor,
                observation: format!(
                    "断言「{}」在正文中已无法按原样定位，连接被标记为过期。",
                    snippet(&claim.claim_text)
                ),
                alternative: "正文可能已正常修订，原句被改写或移动。",
                question: "请重新检查该段的断言是否仍有证据支撑，并重新建立连接。",
            }),
            _ => {}
        }
    }

    // Evidence cards invalidated by a changed source passage.
    for card in cards.iter().filter(|card| card.status != "active") {
        findings.push(FindingDraft {
            severity: "clarify",
            category: "citation",
            title: "证据卡待复核",
            anchor: root_anchor(&card.quote),
            observation: format!(
                "证据卡「{}」因来源段落变化被标记为「{}」，当前不再作为有效证据。",
                snippet(&card.quote),
                card.status
            ),
            alternative: "来源全文或摘要在索引同步后发生更新，属于正常的修订流程。",
            question: "请回到研读页重新验证这条证据卡是否仍与原文一致，或删除不再适用的卡片。",
        });
    }

    // Structure: a finished draft is expected to discuss its limitations somewhere.
    if paragraph_total > 0 && !has_limitations {
        findings.push(FindingDraft {
            severity: "note",
            category: "structure",
            title: "未发现局限性讨论",
            anchor: root_anchor(&draft.title),
            observation: format!(
                "通读当前文稿的 {paragraph_total} 个非空段落，未发现「局限 / 不足 / 限制 / 未来研究 / 展望 / limitation」等讨论。"
            ),
            alternative: "局限可能写在讨论章节之外的小节、投稿系统的独立字段，或该文稿类型（如研究计划）本不需要此节。",
            question: "是否需要在讨论中补充研究局限与未来方向，以便审稿人判断结论的适用范围？",
        });
    }

    findings.sort_by_key(|finding| severity_rank(finding.severity));

    let total = findings.len();
    let truncated = total > MAX_FINDINGS;
    let mut by_category = ReviewCategoryCounts::default();
    let mut by_disposition = ReviewDispositionCounts::default();
    let mut high = 0usize;
    let mut clarify = 0usize;
    let mut note = 0usize;
    let mut reviewed = 0usize;

    let mut resolved_findings: Vec<ReviewFinding> = Vec::with_capacity(total);
    for (index, finding) in findings.into_iter().enumerate() {
        match finding.severity {
            "high" => high += 1,
            "clarify" => clarify += 1,
            _ => note += 1,
        }
        match finding.category {
            "citation" => by_category.citation += 1,
            "statistics" => by_category.statistics += 1,
            "logic" => by_category.logic += 1,
            "language" => by_category.language += 1,
            _ => by_category.structure += 1,
        }
        let fingerprint = finding_fingerprint(finding.category, finding.title, &finding.anchor);
        let stored = decisions.get(&fingerprint);
        let disposition = stored
            .map(|decision| decision.disposition.clone())
            .filter(|value| DISPOSITIONS.contains(&value.as_str()))
            .unwrap_or_else(|| DISPOSITION_PENDING.to_string());
        let note_text = stored
            .map(|decision| decision.note.clone())
            .unwrap_or_default();
        match disposition.as_str() {
            DISPOSITION_RESOLVED => {
                by_disposition.resolved += 1;
                reviewed += 1;
            }
            DISPOSITION_NEEDS_MATERIAL => {
                by_disposition.needs_material += 1;
                reviewed += 1;
            }
            DISPOSITION_FALSE_POSITIVE => {
                by_disposition.false_positive += 1;
                reviewed += 1;
            }
            DISPOSITION_CANNOT_VERIFY => {
                by_disposition.cannot_verify += 1;
                reviewed += 1;
            }
            _ => by_disposition.pending += 1,
        }
        resolved_findings.push(ReviewFinding {
            id: format!("review-{:03}", index + 1),
            fingerprint,
            severity: finding.severity.to_string(),
            category: finding.category.to_string(),
            title: finding.title.to_string(),
            anchor: finding.anchor,
            observation: finding.observation,
            alternative: finding.alternative.to_string(),
            question: finding.question.to_string(),
            disposition,
            note: note_text,
        });
    }
    let all_count = resolved_findings.len();

    let accepted_claims = claims
        .iter()
        .filter(|claim| claim.status == "accepted")
        .count();
    let pending_claims = claims
        .iter()
        .filter(|claim| claim.status == "proposed")
        .count();
    let summary = ReviewSummary {
        total,
        high,
        clarify,
        note,
        by_category,
        by_disposition,
        reviewed,
        truncated,
        sections: sections.len(),
        paragraphs: paragraph_total,
        claims: claims.len(),
        accepted_claims,
        pending_claims,
        evidence: cards.len(),
        active_evidence: active_cards.len(),
        stale_evidence: cards.len() - active_cards.len(),
    };
    debug_assert_eq!(all_count, total);
    let input_hash = review_input_hash(draft, cards, claims, decisions);

    ReviewResult {
        schema: REVIEW_SCHEMA.to_string(),
        project_id: project_id.to_string(),
        draft_id: draft.id.clone(),
        draft_title: draft.title.clone(),
        checked_at: now_iso8601(),
        rule_version: REVIEW_RULE_VERSION.to_string(),
        input_hash,
        summary,
        findings: resolved_findings.into_iter().take(MAX_FINDINGS).collect(),
    }
}

/// Canonical SHA-256 over the review inputs, ignoring timestamps and row ids:
/// draft sections, evidence card quote hashes and statuses, claim links and decisions.
/// Re-running after an edit to the draft, evidence, claims or decisions yields a new hash.
pub fn review_input_hash(
    draft: &DraftDocument,
    cards: &[EvidenceCard],
    claims: &[ClaimLink],
    decisions: &HashMap<String, StoredDecision>,
) -> String {
    let sections: Vec<serde_json::Value> = draft
        .sections
        .iter()
        .map(|section| {
            serde_json::json!({
                "key": section.key,
                "title": section.title,
                "content": section.content,
            })
        })
        .collect();
    let mut evidence: Vec<&EvidenceCard> = cards.iter().collect();
    evidence.sort_by(|a, b| a.id.cmp(&b.id));
    let evidence: Vec<serde_json::Value> = evidence
        .iter()
        .map(|card| {
            serde_json::json!({
                "id": card.id,
                "quoteHash": card.quote_hash,
                "status": card.status,
            })
        })
        .collect();
    let mut links: Vec<&ClaimLink> = claims.iter().collect();
    links.sort_by(|a, b| a.id.cmp(&b.id));
    let claim_values: Vec<serde_json::Value> = links
        .iter()
        .map(|claim| {
            serde_json::json!({
                "id": claim.id,
                "claimHash": claim.claim_hash,
                "sectionKey": claim.section_key,
                "blockIndex": claim.block_index,
                "relation": claim.relation,
                "status": claim.status,
                "evidenceCardId": claim.evidence_card_id,
                "passageId": claim.passage_id,
            })
        })
        .collect();
    let mut decision_rows: Vec<(&String, &StoredDecision)> = decisions.iter().collect();
    decision_rows.sort_by(|a, b| a.0.cmp(b.0));
    let decision_values: Vec<serde_json::Value> = decision_rows
        .iter()
        .map(|(fingerprint, decision)| {
            serde_json::json!({
                "fingerprint": fingerprint,
                "disposition": decision.disposition,
                "note": decision.note,
            })
        })
        .collect();
    let canonical = serde_json::json!({
        "draftId": draft.id,
        "title": draft.title,
        "sections": sections,
        "evidence": evidence,
        "claims": claim_values,
        "decisions": decision_values,
    });
    sha256_hex(&canonical.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantitative_tokens_keep_measures_and_skip_labels_and_years() {
        let tokens = quantitative_tokens(
            "In 2024 the P3 group showed a 37.5% gain (p < 0.05, n = 120); R2 was 0.81 and 2.5倍 faster.",
        );
        assert!(tokens.contains(&"37.5%".to_string()));
        assert!(tokens.contains(&"0.05".to_string()));
        assert!(tokens.contains(&"120".to_string()));
        assert!(tokens.contains(&"0.81".to_string()));
        assert!(tokens.contains(&"2.5倍".to_string()));
        assert!(!tokens.iter().any(|token| token == "2024"));
        assert!(!tokens.iter().any(|token| token == "3" || token == "2"));
    }

    #[test]
    fn limitation_markers_match_chinese_and_english_case_insensitively() {
        assert!(limitation_present("本研究存在样本量不足的局限。"));
        assert!(limitation_present(
            "A key LIMITATION of this design is recall bias."
        ));
        assert!(!limitation_present("实验结果完全一致。"));
    }

    #[test]
    fn fingerprints_depend_on_category_title_and_anchor_only() {
        let first = ReviewAnchor {
            section_key: "intro".to_string(),
            section_title: "引言".to_string(),
            paragraph_index: 2,
            snippet: "第一版摘录".to_string(),
        };
        let same = first.clone();
        let moved = ReviewAnchor {
            paragraph_index: 3,
            ..first.clone()
        };
        let edited = ReviewAnchor {
            snippet: "第二版摘录".to_string(),
            ..first.clone()
        };
        assert_eq!(
            finding_fingerprint("citation", "证据卡待复核", &first),
            finding_fingerprint("citation", "证据卡待复核", &same)
        );
        assert_ne!(
            finding_fingerprint("citation", "证据卡待复核", &first),
            finding_fingerprint("citation", "证据卡待复核", &moved)
        );
        assert_ne!(
            finding_fingerprint("citation", "证据卡待复核", &first),
            finding_fingerprint("citation", "证据卡待复核", &edited)
        );
        assert_ne!(
            finding_fingerprint("citation", "证据卡待复核", &first),
            finding_fingerprint("language", "证据卡待复核", &first)
        );
    }
}

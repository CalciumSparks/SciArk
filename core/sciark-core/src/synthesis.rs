//! Phase 3 synthesis: deterministic claim matrix, evidence graph, multi-source conflict
//! hints and paragraph recomputation.
//!
//! Everything here is a pure, deterministic read over the project's drafts, claim links,
//! evidence cards, passages and papers. Conflicts are reported neutrally: each one pairs
//! a verifiable observation with a benign alternative explanation and a neutral check
//! question, never an accusation. Only `generatedAt` varies between identical calls.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::bibtex;
use crate::drafts::{self, DraftDocument};
use crate::error::CoreError;
use crate::evidence::{self, ClaimLink, EvidenceCard};
use crate::review;
use crate::store::{now_iso8601, table_columns};
use crate::workspace;

/// Schema tag returned by `synthesis.matrix`, `synthesis.graph` and `synthesis.conflicts`.
pub const SYNTHESIS_SCHEMA: &str = "sciark-synthesis@1";
/// Schema tag returned by `synthesis.recompute`.
pub const RECOMPUTE_SCHEMA: &str = "sciark-recompute@1";

const PASSAGE_TEXT_CHARS: usize = 4000;

/// Shared params for `synthesis.matrix`, `synthesis.graph` and `synthesis.conflicts`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesisParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
}

/// `synthesis.recompute` params.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeParams {
    pub project_id: String,
    #[serde(default)]
    pub draft_id: Option<String>,
    #[serde(default)]
    pub section_key: Option<String>,
    #[serde(default)]
    pub block_index: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixEvidence {
    pub card_id: Option<String>,
    pub passage_id: String,
    pub passage_text: String,
    pub passage_hash: Option<String>,
    pub quote: Option<String>,
    pub quote_hash: Option<String>,
    pub evidence_status: Option<String>,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub locator: Option<Value>,
    pub paper_id: String,
    pub paper_title: String,
    pub paper_authors: Vec<String>,
    pub paper_year: Option<i64>,
    pub citation_key: String,
    pub page: Option<i64>,
    pub linked_note_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRow {
    pub id: String,
    pub claim_text: String,
    pub claim_hash: String,
    pub section_key: String,
    pub block_index: i64,
    pub relation: String,
    pub confidence: f64,
    pub status: String,
    pub anchor_in_range: bool,
    pub evidence_card_id: Option<String>,
    pub passage_id: String,
    pub evidence: Option<MatrixEvidence>,
    pub source_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictSource {
    pub claim_id: String,
    pub passage_id: String,
    pub evidence_card_id: Option<String>,
    pub relation: String,
    pub status: String,
    pub paper_id: String,
    pub paper_title: String,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub id: String,
    pub kind: String,
    pub claim_text: String,
    pub section_key: String,
    pub block_index: i64,
    pub summary: String,
    pub alternative: String,
    pub question: String,
    pub supports: Vec<ConflictSource>,
    pub contradicts: Vec<ConflictSource>,
    pub needs_material: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixSummary {
    pub claims: usize,
    pub accepted: usize,
    pub proposed: usize,
    pub rejected: usize,
    pub stale: usize,
    pub evidence_cards: usize,
    pub active_evidence: usize,
    pub stale_evidence: usize,
    pub papers: usize,
    pub conflicts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub draft_title: String,
    pub generated_at: String,
    pub revision: i64,
    pub summary: MatrixSummary,
    pub rows: Vec<ClaimRow>,
    pub conflicts: Vec<Conflict>,
    pub evidence: Vec<MatrixEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    pub label: String,
    pub paper_id: String,
    pub section_key: Option<String>,
    pub block_index: Option<i64>,
    pub status: Option<String>,
    pub meta: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphSummary {
    pub nodes: usize,
    pub edges: usize,
    pub claims: usize,
    pub evidence: usize,
    pub papers: usize,
    pub conflicts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub generated_at: String,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub summary: GraphSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictsSummary {
    pub conflicts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConflictsResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub generated_at: String,
    pub conflicts: Vec<Conflict>,
    pub summary: ConflictsSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeSource {
    pub passage_id: Option<String>,
    pub evidence_card_id: Option<String>,
    pub paper_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeAnchor {
    pub section_key: String,
    pub section_title: String,
    pub paragraph_index: i64,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeItem {
    pub id: String,
    pub kind: String,
    pub verdict: String,
    pub claim: String,
    pub detail: String,
    pub inputs: Vec<String>,
    pub source: RecomputeSource,
    pub anchor: RecomputeAnchor,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeSummary {
    pub total: usize,
    #[serde(rename = "match")]
    pub matched: usize,
    pub mismatch: usize,
    pub cannot_verify: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeFilters {
    pub section_key: Option<String>,
    pub block_index: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecomputeResult {
    pub schema: String,
    pub project_id: String,
    pub draft_id: String,
    pub generated_at: String,
    pub items: Vec<RecomputeItem>,
    pub summary: RecomputeSummary,
    pub filters: RecomputeFilters,
}

struct PassageInfo {
    source_type: String,
    source_id: String,
    paper_id: String,
    locator: Value,
    text: String,
    text_hash: String,
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, CoreError> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|value| value != 0)
    .map_err(|err| CoreError::storage(format!("cannot inspect sqlite schema: {err}")))
}

fn normalize_claim_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn short_label(text: &str, max_chars: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= max_chars {
        return collapsed;
    }
    let take = max_chars.saturating_sub(1);
    let mut cut: String = collapsed.chars().take(take).collect();
    cut.push('…');
    cut
}

fn bounded_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    text.chars().take(max_chars).collect()
}

pub(crate) fn resolve_draft(
    conn: &Connection,
    project_id: &str,
    draft_id: Option<&str>,
) -> Result<DraftDocument, CoreError> {
    let draft_id = draft_id.map(str::trim).filter(|value| !value.is_empty());
    drafts::get_draft(conn, project_id, draft_id)?
        .ok_or_else(|| CoreError::not_found("draft not found in this project"))
}

fn load_passage_map(
    conn: &Connection,
    project_id: &str,
) -> Result<HashMap<String, PassageInfo>, CoreError> {
    let mut map = HashMap::new();
    if !table_exists(conn, "passages")? {
        return Ok(map);
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, source_type, source_id, paper_id, locator_json, text, text_hash
             FROM passages WHERE project_id=?1",
        )
        .map_err(|err| CoreError::storage(format!("cannot query passages: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let locator_json: String = row.get(4)?;
            Ok((
                row.get::<_, String>(0)?,
                PassageInfo {
                    source_type: row.get(1)?,
                    source_id: row.get(2)?,
                    paper_id: row.get(3)?,
                    locator: serde_json::from_str(&locator_json).unwrap_or_else(|_| json!({})),
                    text: row.get(5)?,
                    text_hash: row.get(6)?,
                },
            ))
        })
        .map_err(|err| CoreError::storage(format!("cannot query passages: {err}")))?;
    for row in rows {
        let (id, info) =
            row.map_err(|err| CoreError::storage(format!("cannot read passage: {err}")))?;
        map.insert(id, info);
    }
    Ok(map)
}

fn passage_page(locator: &Option<Value>) -> Option<i64> {
    locator
        .as_ref()
        .and_then(|value| value.get("page"))
        .and_then(Value::as_i64)
}

fn matrix_evidence_from_card(card: &EvidenceCard, passage: Option<&PassageInfo>) -> MatrixEvidence {
    MatrixEvidence {
        card_id: Some(card.id.clone()),
        passage_id: card.passage_id.clone(),
        passage_text: passage
            .map(|info| bounded_text(&info.text, PASSAGE_TEXT_CHARS))
            .unwrap_or_default(),
        passage_hash: passage.map(|info| info.text_hash.clone()),
        quote: Some(card.quote.clone()),
        quote_hash: Some(card.quote_hash.clone()),
        evidence_status: Some(card.status.clone()),
        source_type: card.source_type.clone(),
        source_id: card.source_id.clone(),
        locator: card.locator.clone(),
        paper_id: card.paper_id.clone(),
        paper_title: card.paper_title.clone(),
        paper_authors: card.paper_authors.clone(),
        paper_year: card.paper_year,
        citation_key: card.citation_key.clone(),
        page: card.page.or_else(|| passage_page(&card.locator)),
        linked_note_ids: card.linked_note_ids.clone(),
    }
}

fn matrix_evidence_from_passage(
    passage_id: &str,
    passage: Option<&PassageInfo>,
    paper: Option<&bibtex::PaperRecord>,
) -> MatrixEvidence {
    let paper_id = passage
        .map(|info| info.paper_id.clone())
        .or_else(|| paper.map(|record| record.id.clone()))
        .unwrap_or_default();
    let (paper_title, paper_authors, paper_year, citation_key) = match paper {
        Some(record) => (
            record.title.clone(),
            record.authors.clone(),
            record.year,
            bibtex::citation_base(record),
        ),
        None => (String::new(), Vec::new(), None, String::new()),
    };
    let locator = passage.map(|info| info.locator.clone());
    MatrixEvidence {
        card_id: None,
        passage_id: passage_id.to_string(),
        passage_text: passage
            .map(|info| bounded_text(&info.text, PASSAGE_TEXT_CHARS))
            .unwrap_or_default(),
        passage_hash: passage.map(|info| info.text_hash.clone()),
        quote: None,
        quote_hash: None,
        evidence_status: None,
        source_type: passage.map(|info| info.source_type.clone()),
        source_id: passage.map(|info| info.source_id.clone()),
        locator: locator.clone(),
        paper_id,
        paper_title,
        paper_authors,
        paper_year,
        citation_key,
        page: passage_page(&locator),
        linked_note_ids: Vec::new(),
    }
}

fn build_rows(
    conn: &Connection,
    project_id: &str,
    draft: Option<&DraftDocument>,
    cards: &[EvidenceCard],
    claims: &[ClaimLink],
) -> Result<Vec<ClaimRow>, CoreError> {
    let sections: Vec<(String, usize, Vec<String>)> = draft
        .map(|draft| {
            draft
                .sections
                .iter()
                .enumerate()
                .map(|(index, section)| {
                    (
                        section.key.clone(),
                        index,
                        review::split_blocks(&section.content),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let card_map: HashMap<&str, &EvidenceCard> =
        cards.iter().map(|card| (card.id.as_str(), card)).collect();
    let passages = load_passage_map(conn, project_id)?;

    // Bibliographic records for claims that anchor to a passage without an evidence card.
    let mut needed_paper_ids: Vec<String> = Vec::new();
    for claim in claims {
        let has_card = claim
            .evidence_card_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|id| card_map.contains_key(id))
            .unwrap_or(false);
        if has_card {
            continue;
        }
        if let Some(passage) = passages.get(claim.passage_id.as_str()) {
            if !passage.paper_id.is_empty()
                && !needed_paper_ids.iter().any(|id| id == &passage.paper_id)
            {
                needed_paper_ids.push(passage.paper_id.clone());
            }
        }
    }
    let paper_records = bibtex::fetch_papers_optional(conn, project_id, &needed_paper_ids)?;

    let mut keyed: Vec<((usize, i64, String, String), ClaimRow)> = Vec::with_capacity(claims.len());
    for claim in claims {
        let section = sections
            .iter()
            .find(|(key, _, _)| key == &claim.section_key);
        let anchor_in_range = section
            .map(|(_, _, blocks)| {
                claim.block_index >= 0 && (claim.block_index as usize) < blocks.len()
            })
            .unwrap_or(false);
        let passage = passages.get(claim.passage_id.as_str());
        let card = claim
            .evidence_card_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .and_then(|id| card_map.get(id).copied());
        let (evidence, source_status) = match card {
            Some(card) => {
                let status = if !anchor_in_range {
                    "anchor_out_of_range"
                } else if claim.status == "stale" {
                    "claim_stale"
                } else if card.status == "active" {
                    "ok"
                } else {
                    "evidence_missing"
                };
                let evidence = matrix_evidence_from_card(card, passage);
                (Some(evidence), status.to_string())
            }
            None => {
                let status = if !anchor_in_range {
                    "anchor_out_of_range"
                } else if claim.status == "stale" {
                    "claim_stale"
                } else {
                    "evidence_missing"
                };
                let paper = passage
                    .and_then(|info| paper_records.get(&info.paper_id))
                    .or_else(|| {
                        passage
                            .map(|info| info.paper_id.clone())
                            .and_then(|paper_id| paper_records.get(&paper_id))
                    });
                let evidence = matrix_evidence_from_passage(&claim.passage_id, passage, paper);
                (Some(evidence), status.to_string())
            }
        };
        let section_rank = section.map(|(_, index, _)| *index).unwrap_or(usize::MAX);
        let row = ClaimRow {
            id: claim.id.clone(),
            claim_text: claim.claim_text.clone(),
            claim_hash: claim.claim_hash.clone(),
            section_key: claim.section_key.clone(),
            block_index: claim.block_index,
            relation: claim.relation.clone(),
            confidence: claim.score,
            status: claim.status.clone(),
            anchor_in_range,
            evidence_card_id: claim.evidence_card_id.clone(),
            passage_id: claim.passage_id.clone(),
            evidence,
            source_status,
        };
        keyed.push((
            (
                section_rank,
                claim.block_index,
                claim.created_at.clone(),
                claim.id.clone(),
            ),
            row,
        ));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, row)| row).collect())
}

fn conflict_source(claim: &ClaimLink, row: Option<&ClaimRow>) -> ConflictSource {
    let evidence = row.and_then(|row| row.evidence.as_ref());
    let paper_id = evidence.map(|ev| ev.paper_id.clone()).unwrap_or_default();
    let paper_title = evidence
        .map(|ev| ev.paper_title.clone())
        .unwrap_or_default();
    let quote = match evidence {
        Some(ev) => match ev.quote.as_ref() {
            Some(quote) => quote.clone(),
            None => bounded_text(&ev.passage_text, PASSAGE_TEXT_CHARS),
        },
        None => String::new(),
    };
    ConflictSource {
        claim_id: claim.id.clone(),
        passage_id: claim.passage_id.clone(),
        evidence_card_id: claim.evidence_card_id.clone(),
        relation: claim.relation.clone(),
        status: claim.status.clone(),
        paper_id,
        paper_title,
        quote,
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        let mut root = x;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        while self.parent[x] != x {
            let next = self.parent[x];
            self.parent[x] = root;
            x = next;
        }
        root
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

fn compute_conflicts(claims: &[ClaimLink], rows: &[ClaimRow]) -> Vec<Conflict> {
    let mut finder = UnionFind::new(claims.len());
    let mut first_for_key: HashMap<String, usize> = HashMap::new();
    for (index, claim) in claims.iter().enumerate() {
        let mut keys = vec![format!("t:{}", normalize_claim_text(&claim.claim_text))];
        let hash = claim.claim_hash.trim();
        if !hash.is_empty() {
            keys.push(format!("h:{hash}"));
        }
        for key in keys {
            if let Some(&first) = first_for_key.get(&key) {
                finder.union(first, index);
            } else {
                first_for_key.insert(key, index);
            }
        }
    }
    let row_map: HashMap<&str, &ClaimRow> = rows.iter().map(|row| (row.id.as_str(), row)).collect();
    // The conflict anchor follows draft order (section order, then block index) rather than
    // random claim UUIDs, so the same database state always yields the same anchor.
    let row_position: HashMap<&str, usize> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| (row.id.as_str(), index))
        .collect();

    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..claims.len() {
        let root = finder.find(index);
        groups.entry(root).or_default().push(index);
    }

    let mut conflicts: Vec<(String, Conflict)> = Vec::new();
    for members in groups.values() {
        let active: Vec<usize> = members
            .iter()
            .copied()
            .filter(|&index| {
                let status = claims[index].status.as_str();
                status != "rejected" && status != "stale"
            })
            .collect();
        let supports: Vec<usize> = active
            .iter()
            .copied()
            .filter(|&index| claims[index].relation == "support")
            .collect();
        let contradicts: Vec<usize> = active
            .iter()
            .copied()
            .filter(|&index| claims[index].relation == "contradict")
            .collect();
        if supports.is_empty() || contradicts.is_empty() {
            continue;
        }
        let first_index = *active
            .iter()
            .min_by_key(|&&index| {
                let claim = &claims[index];
                (
                    row_position
                        .get(claim.id.as_str())
                        .copied()
                        .unwrap_or(usize::MAX),
                    claim.id.as_str(),
                )
            })
            .expect("active group is non-empty");
        let first_claim = &claims[first_index];
        let claim_text = first_claim.claim_text.trim().to_string();
        let normalized = normalize_claim_text(&claim_text);
        let id =
            evidence::sha256_hex(&format!("relation_conflict\u{1f}{normalized}"))[..16].to_string();
        let sources = |indices: &[usize]| -> Vec<ConflictSource> {
            let mut ordered: Vec<&ClaimLink> = indices.iter().map(|&i| &claims[i]).collect();
            ordered.sort_by(|a, b| a.id.cmp(&b.id));
            ordered
                .into_iter()
                .map(|claim| conflict_source(claim, row_map.get(claim.id.as_str()).copied()))
                .collect()
        };
        let conflict = Conflict {
            id: id.clone(),
            kind: "relation_conflict".to_string(),
            claim_text: claim_text.clone(),
            section_key: first_claim.section_key.clone(),
            block_index: first_claim.block_index,
            summary: "同一断言在课题中同时存在支持与矛盾的证据连接。".to_string(),
            alternative: "可能来自不同样本、剂量、人群或测量口径，也可能两条连接指向不同表述。"
                .to_string(),
            question: "请对照两条来源段落的原文与实验条件，确认断言适用范围或改写为带条件的表述。"
                .to_string(),
            supports: sources(&supports),
            contradicts: sources(&contradicts),
            needs_material: vec![
                "复核支持与矛盾来源的研究条件（样本、剂量、时间、人群）是否可比".to_string(),
                "如结论仅适用于部分条件，请改写断言并补充限定".to_string(),
            ],
        };
        conflicts.push((normalized, conflict));
    }
    conflicts.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    conflicts
        .into_iter()
        .map(|(_, conflict)| conflict)
        .collect()
}

fn build_matrix(
    conn: &Connection,
    project_id: &str,
    draft: &DraftDocument,
    cards: &[EvidenceCard],
    claims: &[ClaimLink],
) -> Result<MatrixResult, CoreError> {
    let rows = build_rows(conn, project_id, Some(draft), cards, claims)?;
    let conflicts = compute_conflicts(claims, &rows);
    let (revision, _) = workspace::read_meta(conn, &draft.id)?;

    let accepted = claims.iter().filter(|c| c.status == "accepted").count();
    let proposed = claims.iter().filter(|c| c.status == "proposed").count();
    let rejected = claims.iter().filter(|c| c.status == "rejected").count();
    let stale = claims.iter().filter(|c| c.status == "stale").count();
    let active_evidence = cards.iter().filter(|c| c.status == "active").count();
    let stale_evidence = cards.iter().filter(|c| c.status == "stale").count();

    let mut unique_evidence: BTreeMap<(String, String, String), MatrixEvidence> = BTreeMap::new();
    let mut papers: HashSet<String> = HashSet::new();
    for row in &rows {
        if let Some(ev) = row.evidence.as_ref() {
            if !ev.paper_id.is_empty() {
                papers.insert(ev.paper_id.clone());
            }
            let key = (
                ev.paper_id.clone(),
                ev.card_id.clone().unwrap_or_default(),
                ev.passage_id.clone(),
            );
            unique_evidence.entry(key).or_insert_with(|| ev.clone());
        }
    }
    let evidence_list: Vec<MatrixEvidence> = unique_evidence.into_values().collect();

    let summary = MatrixSummary {
        claims: claims.len(),
        accepted,
        proposed,
        rejected,
        stale,
        evidence_cards: cards.len(),
        active_evidence,
        stale_evidence,
        papers: papers.len(),
        conflicts: conflicts.len(),
    };

    Ok(MatrixResult {
        schema: SYNTHESIS_SCHEMA.to_string(),
        project_id: project_id.to_string(),
        draft_id: draft.id.clone(),
        draft_title: draft.title.clone(),
        generated_at: now_iso8601(),
        revision,
        summary,
        rows,
        conflicts,
        evidence: evidence_list,
    })
}

/// `synthesis.matrix`: claim rows, unique evidence records and neutral conflict hints.
pub fn matrix(conn: &Connection, params: SynthesisParams) -> Result<MatrixResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let cards = evidence::cards_for_project(conn, &project_id)?;
    let claims = evidence::claims_for_draft(conn, &project_id, &draft.id)?;
    build_matrix(conn, &project_id, &draft, &cards, &claims)
}

/// Conflict hints for one draft, shared with the research map.
pub(crate) fn conflicts_for_draft(
    conn: &Connection,
    project_id: &str,
    draft: Option<&DraftDocument>,
    cards: &[EvidenceCard],
    claims: &[ClaimLink],
) -> Result<Vec<Conflict>, CoreError> {
    let rows = build_rows(conn, project_id, draft, cards, claims)?;
    Ok(compute_conflicts(claims, &rows))
}

struct NodeCollector {
    nodes: HashMap<String, (u8, GraphNode)>,
    edges: HashMap<String, GraphEdge>,
}

impl NodeCollector {
    fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: HashMap::new(),
        }
    }

    fn add_node(&mut self, node: GraphNode, rank: u8) {
        self.nodes.entry(node.id.clone()).or_insert((rank, node));
    }

    fn add_edge(&mut self, from: &str, to: &str, kind: &str, label: &str) {
        let id = format!("{from}->{to}:{kind}:{label}");
        self.edges.entry(id.clone()).or_insert_with(|| GraphEdge {
            id,
            from: from.to_string(),
            to: to.to_string(),
            kind: kind.to_string(),
            label: label.to_string(),
        });
    }
}

fn node_rank(node_type: &str) -> u8 {
    match node_type {
        "claim" => 0,
        "evidence" => 1,
        "passage" => 2,
        "paper" => 3,
        "material" => 4,
        "note" => 5,
        "conflict" => 6,
        _ => 7,
    }
}

/// `synthesis.graph`: deterministic node/edge view of claims, evidence, papers, notes and
/// conflicts for one draft.
pub fn graph(conn: &Connection, params: SynthesisParams) -> Result<GraphResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let cards = evidence::cards_for_project(conn, &project_id)?;
    let claims = evidence::claims_for_draft(conn, &project_id, &draft.id)?;
    let rows = build_rows(conn, &project_id, Some(&draft), &cards, &claims)?;
    let conflicts = compute_conflicts(&claims, &rows);

    let card_map: HashMap<&str, &EvidenceCard> =
        cards.iter().map(|card| (card.id.as_str(), card)).collect();

    let mut notes: HashMap<String, String> = HashMap::new();
    if table_exists(conn, "notes")? {
        let mut stmt = conn
            .prepare("SELECT id, COALESCE(title, '') FROM notes WHERE project_id=?1")
            .map_err(|err| CoreError::storage(format!("cannot query notes: {err}")))?;
        let rows = stmt
            .query_map([&project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|err| CoreError::storage(format!("cannot query notes: {err}")))?;
        for row in rows {
            let (id, title) =
                row.map_err(|err| CoreError::storage(format!("cannot read note: {err}")))?;
            notes.insert(id, title);
        }
    }
    let mut paper_note_links: HashMap<String, Vec<String>> = HashMap::new();
    if table_exists(conn, "note_links")? {
        let mut stmt = conn
            .prepare(
                "SELECT note_id, target_id FROM note_links
                 WHERE project_id=?1 AND target_type='paper' ORDER BY note_id ASC",
            )
            .map_err(|err| CoreError::storage(format!("cannot query note links: {err}")))?;
        let rows = stmt
            .query_map([&project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|err| CoreError::storage(format!("cannot query note links: {err}")))?;
        for row in rows {
            let (note_id, target_id) =
                row.map_err(|err| CoreError::storage(format!("cannot read note link: {err}")))?;
            if !notes.contains_key(&note_id) {
                continue;
            }
            paper_note_links.entry(target_id).or_default().push(note_id);
        }
    }

    let mut collector = NodeCollector::new();

    let ensure_note = |collector: &mut NodeCollector, note_id: &str| {
        if let Some(title) = notes.get(note_id) {
            let label = if title.trim().is_empty() {
                "笔记".to_string()
            } else {
                short_label(title, 120)
            };
            collector.add_node(
                GraphNode {
                    id: format!("note:{note_id}"),
                    node_type: "note".to_string(),
                    label,
                    paper_id: String::new(),
                    section_key: None,
                    block_index: None,
                    status: None,
                    meta: json!({ "noteId": note_id }),
                },
                node_rank("note"),
            );
        }
    };

    let add_paper = |collector: &mut NodeCollector, ev: &MatrixEvidence| {
        if ev.paper_id.is_empty() {
            return;
        }
        let label = if ev.paper_title.trim().is_empty() {
            ev.paper_id.clone()
        } else {
            short_label(&ev.paper_title, 120)
        };
        collector.add_node(
            GraphNode {
                id: format!("paper:{}", ev.paper_id),
                node_type: "paper".to_string(),
                label,
                paper_id: ev.paper_id.clone(),
                section_key: None,
                block_index: None,
                status: None,
                meta: json!({
                    "year": ev.paper_year,
                    "citationKey": ev.citation_key,
                }),
            },
            node_rank("paper"),
        );
    };

    for row in &rows {
        let claim_node_id = format!("claim:{}", row.id);
        let paper_id = row
            .evidence
            .as_ref()
            .map(|ev| ev.paper_id.clone())
            .unwrap_or_default();
        collector.add_node(
            GraphNode {
                id: claim_node_id.clone(),
                node_type: "claim".to_string(),
                label: short_label(&row.claim_text, 120),
                paper_id,
                section_key: Some(row.section_key.clone()),
                block_index: Some(row.block_index),
                status: Some(row.status.clone()),
                meta: json!({
                    "relation": row.relation,
                    "confidence": row.confidence,
                    "sourceStatus": row.source_status,
                    "claimHash": row.claim_hash,
                }),
            },
            node_rank("claim"),
        );

        let card = row
            .evidence_card_id
            .as_deref()
            .and_then(|id| card_map.get(id).copied());
        match (card, row.evidence.as_ref()) {
            (Some(card), Some(ev)) => {
                let evidence_node_id = format!("evidence:{}", card.id);
                collector.add_node(
                    GraphNode {
                        id: evidence_node_id.clone(),
                        node_type: "evidence".to_string(),
                        label: short_label(&card.quote, 80),
                        paper_id: card.paper_id.clone(),
                        section_key: None,
                        block_index: None,
                        status: Some(card.status.clone()),
                        meta: json!({
                            "quoteHash": card.quote_hash,
                            "evidenceStatus": card.status,
                            "page": ev.page,
                            "citationKey": card.citation_key,
                            "sourceType": card.source_type,
                        }),
                    },
                    node_rank("evidence"),
                );
                collector.add_edge(
                    &claim_node_id,
                    &evidence_node_id,
                    "claim_evidence",
                    &row.relation,
                );
                add_paper(&mut collector, ev);
                if !ev.paper_id.is_empty() {
                    collector.add_edge(
                        &evidence_node_id,
                        &format!("paper:{}", ev.paper_id),
                        "evidence_paper",
                        "anchored to",
                    );
                }
                for note_id in &card.linked_note_ids {
                    if notes.contains_key(note_id) {
                        ensure_note(&mut collector, note_id);
                        collector.add_edge(
                            &format!("note:{note_id}"),
                            &evidence_node_id,
                            "note_evidence",
                            "linked",
                        );
                    }
                }
            }
            (_, Some(ev)) => {
                let passage_node_id = format!("passage:{}", row.passage_id);
                collector.add_node(
                    GraphNode {
                        id: passage_node_id.clone(),
                        node_type: "passage".to_string(),
                        label: short_label(&ev.passage_text, 80),
                        paper_id: ev.paper_id.clone(),
                        section_key: None,
                        block_index: None,
                        status: None,
                        meta: json!({
                            "passageHash": ev.passage_hash,
                            "page": ev.page,
                        }),
                    },
                    node_rank("passage"),
                );
                collector.add_edge(
                    &claim_node_id,
                    &passage_node_id,
                    "claim_evidence",
                    &row.relation,
                );
                add_paper(&mut collector, ev);
                if !ev.paper_id.is_empty() {
                    collector.add_edge(
                        &passage_node_id,
                        &format!("paper:{}", ev.paper_id),
                        "evidence_paper",
                        "anchored to",
                    );
                }
            }
            _ => {}
        }
    }

    // Notes linked to papers already present in the graph.
    let graph_paper_ids: Vec<String> = collector
        .nodes
        .values()
        .filter(|(_, node)| node.node_type == "paper")
        .map(|(_, node)| node.paper_id.clone())
        .collect();
    for paper_id in graph_paper_ids {
        if let Some(note_ids) = paper_note_links.get(&paper_id) {
            for note_id in note_ids {
                ensure_note(&mut collector, note_id);
                collector.add_edge(
                    &format!("note:{note_id}"),
                    &format!("paper:{paper_id}"),
                    "note_paper",
                    "linked",
                );
            }
        }
    }

    for conflict in &conflicts {
        let conflict_node_id = format!("conflict:{}", conflict.id);
        collector.add_node(
            GraphNode {
                id: conflict_node_id.clone(),
                node_type: "conflict".to_string(),
                label: short_label(&conflict.summary, 120),
                paper_id: String::new(),
                section_key: Some(conflict.section_key.clone()),
                block_index: Some(conflict.block_index),
                status: None,
                meta: json!({
                    "kind": conflict.kind,
                    "claimText": conflict.claim_text,
                    "supports": conflict.supports.len(),
                    "contradicts": conflict.contradicts.len(),
                }),
            },
            node_rank("conflict"),
        );
        for source in conflict.supports.iter().chain(conflict.contradicts.iter()) {
            let claim_node_id = format!("claim:{}", source.claim_id);
            if collector.nodes.contains_key(&claim_node_id) {
                collector.add_edge(
                    &claim_node_id,
                    &conflict_node_id,
                    "claim_conflict",
                    "relation_conflict",
                );
            }
        }
    }

    let mut node_list: Vec<(u8, GraphNode)> = collector.nodes.into_values().collect();
    node_list.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    let nodes: Vec<GraphNode> = node_list.into_iter().map(|(_, node)| node).collect();
    let mut edges: Vec<GraphEdge> = collector.edges.into_values().collect();
    edges.sort_by(|a, b| {
        a.from
            .cmp(&b.from)
            .then_with(|| a.to.cmp(&b.to))
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.id.cmp(&b.id))
    });

    let count_type = |node_type: &str| -> usize {
        nodes
            .iter()
            .filter(|node| node.node_type == node_type)
            .count()
    };
    let summary = GraphSummary {
        nodes: nodes.len(),
        edges: edges.len(),
        claims: count_type("claim"),
        evidence: count_type("evidence"),
        papers: count_type("paper"),
        conflicts: count_type("conflict"),
    };

    Ok(GraphResult {
        schema: SYNTHESIS_SCHEMA.to_string(),
        project_id,
        draft_id: draft.id.clone(),
        generated_at: now_iso8601(),
        nodes,
        edges,
        summary,
    })
}

/// `synthesis.conflicts`: neutral conflict hints for one draft (same objects as the matrix).
pub fn conflicts(conn: &Connection, params: SynthesisParams) -> Result<ConflictsResult, CoreError> {
    let result = matrix(conn, params)?;
    Ok(ConflictsResult {
        schema: SYNTHESIS_SCHEMA.to_string(),
        project_id: result.project_id,
        draft_id: result.draft_id,
        generated_at: result.generated_at,
        summary: ConflictsSummary {
            conflicts: result.conflicts.len(),
        },
        conflicts: result.conflicts,
    })
}

// ---------------------------------------------------------------------------
// Recompute: deterministic arithmetic / percentage / sample size / citation checks
// ---------------------------------------------------------------------------

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "arithmetic" => 0,
        "percentage" => 1,
        "sample_size" => 2,
        "citation_p" => 3,
        "citation_key" => 4,
        _ => 5,
    }
}

struct LocalItem {
    start: usize,
    kind: &'static str,
    verdict: &'static str,
    claim: String,
    detail: String,
    inputs: Vec<String>,
    source: RecomputeSource,
}

fn empty_source() -> RecomputeSource {
    RecomputeSource {
        passage_id: None,
        evidence_card_id: None,
        paper_title: None,
    }
}

fn card_source(card: &EvidenceCard) -> RecomputeSource {
    RecomputeSource {
        passage_id: Some(card.passage_id.clone()),
        evidence_card_id: Some(card.id.clone()),
        paper_title: Some(card.paper_title.clone()),
    }
}

fn paper_source(title: &str) -> RecomputeSource {
    RecomputeSource {
        passage_id: None,
        evidence_card_id: None,
        paper_title: Some(title.to_string()),
    }
}

fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = (value * 10_000.0).round() / 10_000.0;
    if (rounded - rounded.round()).abs() < 1e-9 {
        return format!("{}", rounded.round() as i64);
    }
    let text = format!("{rounded:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn normalize_number_text(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|ch| *ch != ',').collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        return String::new();
    }
    let (integer, fraction) = match cleaned.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (cleaned, None),
    };
    let integer_trimmed = integer.trim_start_matches('0');
    let integer = if integer_trimmed.is_empty() {
        "0"
    } else {
        integer_trimmed
    };
    match fraction {
        Some(fraction) => {
            let fraction = fraction.trim_end_matches('0');
            if fraction.is_empty() {
                integer.to_string()
            } else {
                format!("{integer}.{fraction}")
            }
        }
        None => integer.to_string(),
    }
}

/// Plain numeric strings found in an evidence quote, normalised (commas and leading zeros
/// removed, trailing fractional zeros trimmed).
fn extract_plain_numbers(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        if i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',') {
            i += 1;
        }
        if i < chars.len()
            && chars[i] == '.'
            && i + 1 < chars.len()
            && chars[i + 1].is_ascii_digit()
        {
            i += 1;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
        }
        let raw: String = chars[start..i].iter().collect();
        let normalized = normalize_number_text(&raw);
        if !normalized.is_empty() && !out.contains(&normalized) {
            out.push(normalized);
        }
    }
    out
}

fn number_at(chars: &[char], start: usize) -> (f64, String, usize, usize) {
    // `start` must point at a digit; consumes digits, thousands commas and one decimal part.
    let mut i = start;
    while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',') {
        i += 1;
    }
    while i > start && chars[i - 1] == ',' {
        i -= 1;
    }
    let mut decimals = 0usize;
    if i < chars.len() && chars[i] == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
        i += 1;
        let fraction_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        decimals = i - fraction_start;
    }
    let raw: String = chars[start..i].iter().collect();
    let value: f64 = raw.replace(',', "").parse().unwrap_or(f64::NAN);
    (value, raw, decimals, i)
}

fn is_equation_op(ch: char) -> bool {
    matches!(ch, '+' | '-' | '*' | '×' | 'x' | 'X' | '/' | '÷')
}

fn apply_op(acc: &mut f64, op: char, rhs: f64, div_zero: &mut bool) {
    match op {
        '+' => *acc += rhs,
        '-' => *acc -= rhs,
        '*' | '×' | 'x' | 'X' => *acc *= rhs,
        '/' | '÷' => {
            if rhs == 0.0 {
                *div_zero = true;
            } else {
                *acc /= rhs;
            }
        }
        _ => {}
    }
}

fn skip_ws(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

fn preceded_by_word_char(chars: &[char], start: usize) -> bool {
    let mut p = start;
    while p > 0 && chars[p - 1].is_whitespace() {
        p -= 1;
    }
    if p == 0 {
        return false;
    }
    let prev = chars[p - 1];
    prev.is_ascii_alphanumeric() || prev == '_'
}

fn parse_signed_number(
    chars: &[char],
    i: usize,
    allow_negative: bool,
) -> Option<(f64, String, usize, usize, bool)> {
    let mut j = i;
    let mut negative = false;
    if allow_negative && j < chars.len() && chars[j] == '-' {
        // Only a unary minus: the next character must be a digit and the minus must not be
        // glued to a preceding operand (the caller already skipped whitespace after an op).
        if j + 1 < chars.len() && chars[j + 1].is_ascii_digit() {
            negative = true;
            j += 1;
        } else {
            return None;
        }
    }
    if j >= chars.len() || !chars[j].is_ascii_digit() {
        return None;
    }
    let (mut value, raw, decimals, end) = number_at(chars, j);
    if negative {
        value = -value;
    }
    let raw = if negative { format!("-{raw}") } else { raw };
    Some((value, raw, decimals, end, negative))
}

fn tolerance_for(decimals: usize) -> f64 {
    if decimals == 0 {
        0.01
    } else {
        0.5 * 10f64.powi(-(decimals as i32)) + 1e-9
    }
}

struct ArithmeticMatch {
    start: usize,
    end: usize,
    verdict: &'static str,
    claim: String,
    detail: String,
    inputs: Vec<String>,
    target_plain: String,
}

fn scan_arithmetic(chars: &[char]) -> Vec<ArithmeticMatch> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !c.is_ascii_digit()
            && !(c == '-' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            i += 1;
            continue;
        }
        if preceded_by_word_char(chars, i) {
            i += 1;
            continue;
        }
        let allow_negative = i == 0
            || chars[i - 1].is_whitespace()
            || chars[i - 1] == '='
            || chars[i - 1] == '('
            || chars[i - 1] == '（'
            || chars[i - 1] == '，'
            || chars[i - 1] == ',';
        let Some((first, first_raw, _, mut j, _)) = parse_signed_number(chars, i, allow_negative)
        else {
            i += 1;
            continue;
        };
        let start = i;
        let mut acc = first;
        let mut div_zero = false;
        let mut inputs = vec![first_raw];
        let mut ops_count = 0usize;
        let mut matched: Option<(usize, String, usize)> = None;
        loop {
            j = skip_ws(chars, j);
            if j >= chars.len() {
                break;
            }
            let ch = chars[j];
            if ch == '=' {
                if j + 1 < chars.len() && chars[j + 1] == '=' {
                    break;
                }
                if ops_count == 0 {
                    break;
                }
                let k = skip_ws(chars, j + 1);
                let Some((_, target_raw, target_decimals, target_end, _)) =
                    parse_signed_number(chars, k, true)
                else {
                    break;
                };
                let k = skip_ws(chars, target_end);
                // `X / Y = Z%` is a percentage, not an arithmetic equation; a following
                // `%`, `倍` or another operator means this is not a plain `A op B = C`.
                if k < chars.len()
                    && matches!(
                        chars[k],
                        '%' | '倍' | '+' | '-' | '*' | '×' | 'x' | 'X' | '/' | '÷' | '.'
                    )
                {
                    break;
                }
                // Reject equations whose target is directly glued to a word (e.g. `= 20mg`).
                if target_end < chars.len()
                    && (chars[target_end].is_ascii_alphabetic() || chars[target_end] == '_')
                {
                    break;
                }
                matched = Some((target_end, target_raw, target_decimals));
                break;
            }
            if !is_equation_op(ch) {
                break;
            }
            let k = skip_ws(chars, j + 1);
            let Some((rhs, rhs_raw, _, rhs_end, _)) = parse_signed_number(chars, k, true) else {
                break;
            };
            apply_op(&mut acc, ch, rhs, &mut div_zero);
            inputs.push(ch.to_string());
            inputs.push(rhs_raw);
            ops_count += 1;
            j = rhs_end;
        }
        if let Some((end, target_raw, target_decimals)) = matched {
            let claim: String = chars[start..end].iter().collect();
            let target_value = target_raw.parse::<f64>().unwrap_or(f64::NAN);
            let (verdict, detail) = if div_zero {
                (
                    "cannot_verify",
                    "除数为 0，无法按段落内算式核验。".to_string(),
                )
            } else if (acc - target_value).abs() <= tolerance_for(target_decimals) {
                (
                    "match",
                    "按段落内算式重算，结果与所写数值一致。".to_string(),
                )
            } else {
                (
                    "mismatch",
                    format!(
                        "按段落内算式重算，得到 {}，与段落所写 {} 不一致。",
                        format_number(acc),
                        target_raw
                    ),
                )
            };
            let target_plain = normalize_number_text(&target_raw);
            matches.push(ArithmeticMatch {
                start,
                end,
                verdict,
                claim,
                detail,
                inputs,
                target_plain,
            });
            i = end;
        } else {
            i = start + 1;
        }
    }
    matches
}

struct PercentMatch {
    start: usize,
    end: usize,
    verdict: &'static str,
    claim: String,
    detail: String,
    inputs: Vec<String>,
    target_token: String,
}

fn scan_percent(chars: &[char]) -> Vec<PercentMatch> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        if preceded_by_word_char(chars, i) {
            i += 1;
            continue;
        }
        let Some((a, a_raw, _, a_end, _)) = parse_signed_number(chars, i, false) else {
            i += 1;
            continue;
        };
        let start = i;
        let mut j = skip_ws(chars, a_end);
        let (b, b_raw, c, c_raw, c_decimals, end, b_zero_ok) = if j < chars.len()
            && chars[j] == '占'
        {
            j = skip_ws(chars, j + 1);
            let Some((b, b_raw, _, b_end, _)) = parse_signed_number(chars, j, false) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, b_end);
            if j >= chars.len() || chars[j] != '的' {
                i = start + 1;
                continue;
            }
            j = skip_ws(chars, j + 1);
            let Some((c, c_raw, c_decimals, c_end, _)) = parse_signed_number(chars, j, false)
            else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, c_end);
            if j >= chars.len() || chars[j] != '%' {
                i = start + 1;
                continue;
            }
            (b, b_raw, c, c_raw, c_decimals, j + 1, true)
        } else if j < chars.len() && (chars[j] == '/' || chars[j] == '÷') {
            j = skip_ws(chars, j + 1);
            let Some((b, b_raw, _, b_end, _)) = parse_signed_number(chars, j, false) else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, b_end);
            if j >= chars.len() || chars[j] != '=' || (j + 1 < chars.len() && chars[j + 1] == '=') {
                i = start + 1;
                continue;
            }
            j = skip_ws(chars, j + 1);
            let Some((c, c_raw, c_decimals, c_end, _)) = parse_signed_number(chars, j, false)
            else {
                i = start + 1;
                continue;
            };
            j = skip_ws(chars, c_end);
            if j >= chars.len() || chars[j] != '%' {
                i = start + 1;
                continue;
            }
            (b, b_raw, c, c_raw, c_decimals, j + 1, true)
        } else {
            i = start + 1;
            continue;
        };
        let _ = b_zero_ok;
        let claim: String = chars[start..end].iter().collect();
        let (verdict, detail) = if b == 0.0 {
            (
                "cannot_verify",
                "除数为 0，无法按段落内比例核验。".to_string(),
            )
        } else {
            let computed = a / b * 100.0;
            let tolerance = if c_decimals == 0 {
                0.1
            } else {
                0.5 * 10f64.powi(-(c_decimals as i32)) + 1e-9
            };
            if (computed - c).abs() <= tolerance {
                (
                    "match",
                    "按段落内比例重算，结果与所写百分比一致。".to_string(),
                )
            } else {
                (
                    "mismatch",
                    format!(
                        "按段落内比例重算，得到 {}%，与段落所写 {}% 不一致。",
                        format_number(computed),
                        c_raw
                    ),
                )
            }
        };
        matches.push(PercentMatch {
            start,
            end,
            verdict,
            claim,
            detail,
            inputs: vec![a_raw, b_raw, format!("{c_raw}%")],
            target_token: format!("{}%", normalize_number_text(&c_raw)),
        });
        i = end;
    }
    matches
}

struct SampleMatch {
    start: usize,
    end: usize,
    claim: String,
    number: String,
}

fn append_sample_match(
    matches: &mut Vec<SampleMatch>,
    start: usize,
    end: usize,
    chars: &[char],
    number: String,
) {
    if matches
        .iter()
        .any(|existing| start < existing.end && end > existing.start)
    {
        return;
    }
    let claim: String = chars[start..end].iter().collect();
    matches.push(SampleMatch {
        start,
        end,
        claim: claim.trim().to_string(),
        number,
    });
}

fn starts_with_chars(chars: &[char], at: usize, needle: &str) -> bool {
    let needle_chars: Vec<char> = needle.chars().collect();
    if at + needle_chars.len() > chars.len() {
        return false;
    }
    chars[at..at + needle_chars.len()] == needle_chars[..]
}

fn scan_sample_size(chars: &[char]) -> Vec<SampleMatch> {
    let mut matches: Vec<SampleMatch> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // `n = 120` / `N = 1,200`
        if (c == 'n' || c == 'N')
            && (i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_'))
            && (i + 1 >= chars.len()
                || !(chars[i + 1].is_ascii_alphanumeric() || chars[i + 1] == '_'))
        {
            let mut j = skip_ws(chars, i + 1);
            if j < chars.len() && chars[j] == '=' && !(j + 1 < chars.len() && chars[j + 1] == '=') {
                j = skip_ws(chars, j + 1);
                if j < chars.len() && chars[j].is_ascii_digit() {
                    let (_, raw, _, end) = number_at(chars, j);
                    let number = normalize_number_text(&raw);
                    append_sample_match(&mut matches, i, end, chars, number);
                    i = end;
                    continue;
                }
            }
        }
        // `样本量 90`, `样本量为 90`, `样本量：90`
        if starts_with_chars(chars, i, "样本量") && !preceded_by_word_char(chars, i) {
            let mut j = skip_ws(chars, i + 3);
            if j < chars.len() && matches!(chars[j], '为' | '是' | '=' | '：' | ':') {
                j = skip_ws(chars, j + 1);
            }
            if j < chars.len() && chars[j].is_ascii_digit() {
                let (_, raw, _, end) = number_at(chars, j);
                let number = normalize_number_text(&raw);
                append_sample_match(&mut matches, i, end, chars, number);
                i = end;
                continue;
            }
        }
        // `共 120 名`
        if c == '共' && !preceded_by_word_char(chars, i) {
            let j = skip_ws(chars, i + 1);
            if j < chars.len() && chars[j].is_ascii_digit() {
                let (_, raw, _, end) = number_at(chars, j);
                let mut k = skip_ws(chars, end);
                if k < chars.len() && chars[k] == '名' {
                    k += 1;
                    let number = normalize_number_text(&raw);
                    append_sample_match(&mut matches, i, k, chars, number);
                    i = k;
                    continue;
                }
            }
        }
        // `120 名受试者` / `120 名参与者` / `120 名患者` / `120 名样本`
        if c.is_ascii_digit()
            && (i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_'))
        {
            let (_, raw, _, end) = number_at(chars, i);
            let j = skip_ws(chars, end);
            if j < chars.len() && chars[j] == '名' {
                let k = j + 1;
                for noun in ["受试者", "参与者", "患者", "样本", "受试", "对象", "被试"]
                {
                    if starts_with_chars(chars, k, noun) {
                        let noun_end = k + noun.chars().count();
                        let number = normalize_number_text(&raw);
                        append_sample_match(&mut matches, i, noun_end, chars, number);
                        break;
                    }
                }
            }
        }
        i += 1;
    }
    matches.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.end.cmp(&b.end)));
    matches
}

struct KeyMatch {
    start: usize,
    claim: String,
    key: String,
}

fn is_key_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, ':' | '_' | '-')
}

fn scan_citation_keys(chars: &[char]) -> Vec<KeyMatch> {
    let mut matches = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && starts_with_chars(chars, i, "\\cite{") {
            let content_start = i + "\\cite{".len();
            let mut j = content_start;
            while j < chars.len() && chars[j] != '}' && chars[j] != '\n' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '}' {
                let content: String = chars[content_start..j].iter().collect();
                let end = j + 1;
                for raw_key in content.split(',') {
                    let key = raw_key.trim();
                    if key.chars().count() >= 2 && key.chars().all(is_key_char) {
                        matches.push(KeyMatch {
                            start: i,
                            claim: format!("\\cite{{{key}}}"),
                            key: key.to_string(),
                        });
                    }
                }
                i = end;
                continue;
            }
        }
        if chars[i] == '@' {
            let prev_ok = i == 0
                || !(chars[i - 1].is_ascii_alphanumeric()
                    || chars[i - 1] == '_'
                    || chars[i - 1] == '@'
                    || chars[i - 1] == '\\');
            if prev_ok {
                let mut j = i + 1;
                while j < chars.len() && is_key_char(chars[j]) {
                    j += 1;
                }
                let key: String = chars[i + 1..j].iter().collect();
                let looks_like_domain =
                    j + 1 < chars.len() && chars[j] == '.' && chars[j + 1].is_ascii_alphabetic();
                if key.chars().count() >= 2
                    && key.chars().any(|ch| ch.is_ascii_alphabetic())
                    && !looks_like_domain
                {
                    matches.push(KeyMatch {
                        start: i,
                        claim: format!("@{key}"),
                        key,
                    });
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    matches
}

struct PaperList {
    /// `(paper id, title)` in `papers.list` order.
    papers: Vec<(String, String)>,
}

impl PaperList {
    fn title_of(&self, paper_id: &str) -> Option<&str> {
        self.papers
            .iter()
            .find(|(id, _)| id == paper_id)
            .map(|(_, title)| title.as_str())
    }
}

fn papers_order_expr(columns: &[String]) -> &'static str {
    let has = |name: &str| columns.iter().any(|column| column == name);
    match (has("added_at"), has("created_at")) {
        (true, true) => "COALESCE(NULLIF(added_at, ''), NULLIF(created_at, ''), '')",
        (true, false) => "COALESCE(added_at, '')",
        (false, true) => "COALESCE(created_at, '')",
        (false, false) => "''",
    }
}

/// Project papers in `papers.list` order (so `[Pn]` matches the library's numbering).
/// `None` means the `papers` table does not exist in this database.
fn load_paper_list(conn: &Connection, project_id: &str) -> Result<Option<PaperList>, CoreError> {
    let columns = table_columns(conn, "papers")?;
    if columns.is_empty() {
        return Ok(None);
    }
    let has = |name: &str| columns.iter().any(|column| column == name);
    if !has("id") || !has("project_id") {
        return Ok(None);
    }
    let title_expr = if has("title") {
        "COALESCE(title, '')"
    } else {
        "''"
    };
    let order = papers_order_expr(&columns);
    let sql = format!(
        "SELECT id, {title_expr} FROM papers WHERE project_id = ?1 ORDER BY {order} DESC, id ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let mut papers = Vec::new();
    for row in rows {
        papers.push(row.map_err(|err| CoreError::storage(format!("cannot read paper: {err}")))?);
    }
    Ok(Some(PaperList { papers }))
}

/// BibTeX keys for every paper in the library. `None` when the library is unreadable.
fn load_bibtex_keys(
    conn: &Connection,
    project_id: &str,
    papers: &PaperList,
) -> Result<Option<HashMap<String, String>>, CoreError> {
    let ids: Vec<String> = papers.papers.iter().map(|(id, _)| id.clone()).collect();
    if ids.is_empty() {
        return Ok(Some(HashMap::new()));
    }
    let result = match bibtex::bibtex(conn, project_id, &ids) {
        Ok(result) => result,
        Err(err) if err.code() == crate::error::ErrorCode::StorageError => return Ok(None),
        Err(err) => return Err(err),
    };
    let mut keys = HashMap::new();
    for entry in result.entries {
        let title = papers.title_of(&entry.paper_id).unwrap_or("").to_string();
        keys.insert(entry.key, title);
    }
    Ok(Some(keys))
}

fn recompute_paragraph(
    block: &str,
    active_cards: &[&EvidenceCard],
    paper_list: Option<&PaperList>,
    bibtex_keys: Option<&HashMap<String, String>>,
    anchor_base: (&str, &str, i64),
) -> Vec<RecomputeItem> {
    let chars: Vec<char> = block.chars().collect();
    let mut locals: Vec<LocalItem> = Vec::new();
    let mut occupied: Vec<(usize, usize)> = Vec::new();

    let arithmetic = scan_arithmetic(&chars);
    for item in &arithmetic {
        occupied.push((item.start, item.end));
    }
    let percent = scan_percent(&chars);
    for item in &percent {
        occupied.push((item.start, item.end));
    }
    let samples = scan_sample_size(&chars);
    for item in &samples {
        occupied.push((item.start, item.end));
    }

    let first_card_with_number = |number: &str| -> Option<&EvidenceCard> {
        active_cards.iter().copied().find(|card| {
            extract_plain_numbers(&card.quote)
                .iter()
                .any(|n| n == number)
        })
    };
    let first_card_with_token = |token: &str| -> Option<&EvidenceCard> {
        active_cards.iter().copied().find(|card| {
            review::quantitative_tokens(&card.quote)
                .iter()
                .any(|candidate| candidate == token)
        })
    };

    for item in &arithmetic {
        let source = first_card_with_number(&item.target_plain)
            .map(card_source)
            .unwrap_or_else(empty_source);
        locals.push(LocalItem {
            start: item.start,
            kind: "arithmetic",
            verdict: item.verdict,
            claim: item.claim.clone(),
            detail: item.detail.clone(),
            inputs: item.inputs.clone(),
            source,
        });
    }
    for item in &percent {
        let source = first_card_with_token(&item.target_token)
            .map(card_source)
            .unwrap_or_else(empty_source);
        locals.push(LocalItem {
            start: item.start,
            kind: "percentage",
            verdict: item.verdict,
            claim: item.claim.clone(),
            detail: item.detail.clone(),
            inputs: item.inputs.clone(),
            source,
        });
    }
    for item in &samples {
        let (verdict, detail, source) = if let Some(card) = first_card_with_number(&item.number) {
            (
                "match",
                "有效证据摘录中出现了该样本量数值。".to_string(),
                card_source(card),
            )
        } else if active_cards.is_empty() {
            (
                "cannot_verify",
                "课题中没有有效证据卡，无法核验样本量。".to_string(),
                empty_source(),
            )
        } else {
            (
                "cannot_verify",
                "有效证据摘录中没有出现该样本量数值，无法仅凭摘录核验。".to_string(),
                empty_source(),
            )
        };
        locals.push(LocalItem {
            start: item.start,
            kind: "sample_size",
            verdict,
            claim: item.claim.clone(),
            detail,
            inputs: vec![item.number.clone()],
            source,
        });
    }

    // [Pn] citation markers.
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' && i + 1 < chars.len() && chars[i + 1] == 'P' {
            let mut j = i + 2;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 2 && j < chars.len() && chars[j] == ']' {
                let digits: String = chars[i + 2..j].iter().collect();
                let number: usize = digits.parse().unwrap_or(0);
                let claim: String = chars[i..j + 1].iter().collect();
                let (verdict, detail, source) = match paper_list {
                    None => (
                        "cannot_verify",
                        "无法读取课题文献库，无法核验引用编号。".to_string(),
                        empty_source(),
                    ),
                    Some(papers) => {
                        if number >= 1 && number <= papers.papers.len() {
                            let title = papers.papers[number - 1].1.clone();
                            (
                                "match",
                                format!("引用编号 [P{number}] 可在课题文献库中定位。"),
                                paper_source(&title),
                            )
                        } else {
                            (
                                "mismatch",
                                format!(
                                    "引用编号 [P{number}] 超出当前课题文献库的 {} 篇文献。",
                                    papers.papers.len()
                                ),
                                empty_source(),
                            )
                        }
                    }
                };
                occupied.push((i, j + 1));
                locals.push(LocalItem {
                    start: i,
                    kind: "citation_p",
                    verdict,
                    claim: claim.clone(),
                    detail,
                    inputs: vec![claim],
                    source,
                });
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }

    // \cite{...} and @key markers.
    let keys = scan_citation_keys(&chars);
    for item in &keys {
        let (verdict, detail, source) = match bibtex_keys {
            None => (
                "cannot_verify",
                "无法读取课题文献库，无法核验引用键。".to_string(),
                empty_source(),
            ),
            Some(keys_map) => match keys_map.get(&item.key) {
                Some(title) => (
                    "match",
                    format!("引用键 {} 出现在当前课题的 BibTeX 键中。", item.key),
                    paper_source(title),
                ),
                None => (
                    "mismatch",
                    format!("引用键 {} 未出现在当前课题的 BibTeX 键中。", item.key),
                    empty_source(),
                ),
            },
        };
        locals.push(LocalItem {
            start: item.start,
            kind: "citation_key",
            verdict,
            claim: item.claim.clone(),
            detail,
            inputs: vec![item.key.clone()],
            source,
        });
    }

    // Quantitative tokens not already covered by a structured expression above.
    let token_spans = review::quantitative_token_spans(block);
    let mut seen_tokens: HashSet<String> = HashSet::new();
    for (token, start, end) in token_spans {
        let overlap = occupied.iter().any(|&(s, e)| start < e && end > s);
        if overlap {
            continue;
        }
        if !seen_tokens.insert(token.clone()) {
            continue;
        }
        let (verdict, detail, source) = if let Some(card) = first_card_with_token(&token) {
            (
                "match",
                "有效证据摘录中出现了该数值。".to_string(),
                card_source(card),
            )
        } else if active_cards.is_empty() {
            (
                "cannot_verify",
                "课题中没有有效证据卡，无法核验该数值。".to_string(),
                empty_source(),
            )
        } else {
            (
                "cannot_verify",
                "有效证据摘录中没有出现该数值，无法仅凭摘录核验。".to_string(),
                empty_source(),
            )
        };
        locals.push(LocalItem {
            start,
            kind: "number",
            verdict,
            claim: token.clone(),
            detail,
            inputs: vec![token],
            source,
        });
    }

    locals.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| kind_rank(a.kind).cmp(&kind_rank(b.kind)))
            .then_with(|| a.claim.cmp(&b.claim))
    });
    let mut seen: HashSet<(String, String)> = HashSet::new();
    locals.retain(|item| seen.insert((item.kind.to_string(), item.claim.clone())));

    let (section_key, section_title, paragraph_index) = anchor_base;
    let snippet = review::snippet(block);
    locals
        .into_iter()
        .map(|item| {
            let mut inputs = item.inputs;
            inputs.retain(|value| !value.is_empty());
            RecomputeItem {
                id: String::new(),
                kind: item.kind.to_string(),
                verdict: item.verdict.to_string(),
                claim: item.claim,
                detail: item.detail,
                inputs,
                source: item.source,
                anchor: RecomputeAnchor {
                    section_key: section_key.to_string(),
                    section_title: section_title.to_string(),
                    paragraph_index,
                    snippet: snippet.clone(),
                },
            }
        })
        .collect()
}

/// `synthesis.recompute`: deterministic recomputation of arithmetic, percentages, sample
/// sizes, quantitative values and citation markers in draft paragraphs.
pub fn recompute(conn: &Connection, params: RecomputeParams) -> Result<RecomputeResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let draft = resolve_draft(conn, &project_id, params.draft_id.as_deref())?;
    let section_key = params
        .section_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let block_index = params.block_index;
    if let Some(index) = block_index {
        if index < 0 {
            return Err(CoreError::invalid_params(
                "blockIndex must be greater than or equal to 0",
            ));
        }
    }
    let sections: Vec<(String, String, Vec<String>)> = draft
        .sections
        .iter()
        .map(|section| {
            (
                section.key.clone(),
                section.title.clone(),
                review::split_blocks(&section.content),
            )
        })
        .collect();
    if let Some(key) = section_key.as_deref() {
        let section = sections
            .iter()
            .find(|(section_key, _, _)| section_key == key)
            .ok_or_else(|| CoreError::not_found(format!("section not found: {key}")))?;
        if let Some(index) = block_index {
            if index as usize >= section.2.len() {
                return Err(CoreError::invalid_params(
                    "blockIndex is outside this section",
                ));
            }
        }
    }

    let cards = evidence::cards_for_project(conn, &project_id)?;
    let mut active_cards: Vec<&EvidenceCard> = cards
        .iter()
        .filter(|card| card.status == "active")
        .collect();
    active_cards.sort_by(|a, b| a.id.cmp(&b.id));
    let paper_list = load_paper_list(conn, &project_id)?;
    let bibtex_keys = match paper_list.as_ref() {
        Some(papers) => load_bibtex_keys(conn, &project_id, papers)?,
        None => None,
    };

    let mut items: Vec<RecomputeItem> = Vec::new();
    for (key, title, blocks) in &sections {
        if let Some(filter) = section_key.as_deref() {
            if key != filter {
                continue;
            }
        }
        for (index, block) in blocks.iter().enumerate() {
            if let Some(filter) = block_index {
                if filter as usize != index {
                    continue;
                }
            }
            if block.trim().is_empty() {
                continue;
            }
            let local = recompute_paragraph(
                block,
                &active_cards,
                paper_list.as_ref(),
                bibtex_keys.as_ref(),
                (key, title, index as i64),
            );
            for item in local {
                items.push(item);
            }
        }
    }
    for (index, item) in items.iter_mut().enumerate() {
        item.id = format!("recompute-{:03}", index + 1);
    }

    let matched = items.iter().filter(|item| item.verdict == "match").count();
    let mismatch = items
        .iter()
        .filter(|item| item.verdict == "mismatch")
        .count();
    let cannot_verify = items
        .iter()
        .filter(|item| item.verdict == "cannot_verify")
        .count();
    let summary = RecomputeSummary {
        total: items.len(),
        matched,
        mismatch,
        cannot_verify,
    };

    Ok(RecomputeResult {
        schema: RECOMPUTE_SCHEMA.to_string(),
        project_id,
        draft_id: draft.id.clone(),
        generated_at: now_iso8601(),
        items,
        summary,
        filters: RecomputeFilters {
            section_key,
            block_index,
        },
    })
}

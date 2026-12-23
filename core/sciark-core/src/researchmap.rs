//! Phase 3 research maps: deterministic topic/method/population coverage summaries with
//! gaps and controversies, persisted as versioned snapshots for comparison.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::analysis::{self, PaperAnalysis};
use crate::drafts;
use crate::error::CoreError;
use crate::evidence;
use crate::store::{now_iso8601, table_columns};
use crate::synthesis;
use crate::workspace;

/// Schema tag of a generated research map.
pub const RESEARCHMAP_SCHEMA: &str = "sciark-researchmap@1";
/// Schema tag of a research map diff.
pub const RESEARCHMAP_DIFF_SCHEMA: &str = "sciark-researchmap-diff@1";
const MAX_POPULATION_ITEM_CHARS: usize = 120;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateParams {
    pub project_id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub draft_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListParams {
    pub project_id: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdParams {
    pub project_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffParams {
    pub project_id: String,
    pub from_id: String,
    pub to_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapStances {
    pub supports: usize,
    pub mixed: usize,
    pub refutes: usize,
    pub unclear: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapPaper {
    pub paper_id: String,
    pub title: String,
    pub year: Option<i64>,
    pub stance: String,
    pub design: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapTopic {
    pub topic: String,
    pub paper_count: usize,
    pub analyzed: usize,
    pub missing_analysis: usize,
    pub stances: MapStances,
    pub designs: Vec<String>,
    pub methods: Vec<String>,
    pub populations: Vec<String>,
    pub evidence_count: usize,
    pub active_evidence: usize,
    pub claim_count: usize,
    pub papers: Vec<MapPaper>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapCount {
    pub name: String,
    pub count: usize,
    pub paper_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapGap {
    pub topic: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MapCounts {
    pub papers: usize,
    pub analyzed: usize,
    pub missing_analysis: usize,
    pub evidence: usize,
    pub active_evidence: usize,
    pub stale_evidence: usize,
    pub claims: usize,
    pub accepted_claims: usize,
    pub pending_claims: usize,
    pub materials: usize,
    pub notes: usize,
    pub glossary_terms: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResearchMap {
    pub schema: String,
    pub project_id: String,
    pub label: String,
    pub draft_id: String,
    pub revision: i64,
    pub generated_at: String,
    pub topics: Vec<MapTopic>,
    pub methods: Vec<MapCount>,
    pub populations: Vec<MapCount>,
    pub controversies: Vec<synthesis::Conflict>,
    pub gaps: Vec<MapGap>,
    pub evidence_gaps: Vec<MapGap>,
    pub counts: MapCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResearchMapMeta {
    pub id: String,
    pub project_id: String,
    pub label: String,
    pub draft_id: String,
    pub revision: i64,
    pub content_hash: String,
    pub created_at: String,
    pub counts: MapCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResearchMapSnapshot {
    pub id: String,
    pub project_id: String,
    pub label: String,
    pub draft_id: String,
    pub revision: i64,
    pub content_hash: String,
    pub created_at: String,
    pub counts: MapCounts,
    pub payload: ResearchMap,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MapFieldChange {
    pub name: String,
    pub before: Value,
    pub after: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TopicChange {
    pub topic: String,
    pub change: String,
    pub fields: Vec<MapFieldChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CountChange {
    pub name: String,
    pub before: usize,
    pub after: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiffResult {
    pub schema: String,
    pub from: ResearchMapMeta,
    pub to: ResearchMapMeta,
    pub same_content: bool,
    pub topics_added: Vec<String>,
    pub topics_removed: Vec<String>,
    pub topic_changes: Vec<TopicChange>,
    pub methods_added: Vec<String>,
    pub methods_removed: Vec<String>,
    pub gaps_added: Vec<MapGap>,
    pub gaps_removed: Vec<MapGap>,
    pub controversies_added: Vec<synthesis::Conflict>,
    pub controversies_removed: Vec<synthesis::Conflict>,
    pub counts: Vec<CountChange>,
    pub summary: String,
}

struct PaperRow {
    id: String,
    title: String,
    year: Option<i64>,
    tags: Vec<String>,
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

fn table_count(conn: &Connection, table: &str, project_id: &str) -> Result<usize, CoreError> {
    // `table` is a compile-time constant; no caller input is interpolated.
    if !table_exists(conn, table)? {
        return Ok(0);
    }
    let columns = table_columns(conn, table)?;
    if !columns.iter().any(|column| column == "project_id") {
        return Ok(0);
    }
    let sql = format!("SELECT COUNT(*) FROM {table} WHERE project_id = ?1");
    let count: i64 = conn
        .query_row(&sql, [project_id], |row| row.get(0))
        .map_err(|err| CoreError::storage(format!("cannot count {table}: {err}")))?;
    Ok(count.max(0) as usize)
}

fn topic_of(tags: &[String]) -> String {
    tags.first()
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| "未归类".to_string())
}

fn load_paper_rows(conn: &Connection, project_id: &str) -> Result<Vec<PaperRow>, CoreError> {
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
    let year_expr = if has("year") { "year" } else { "NULL" };
    let tags_expr = match (has("tags_json"), has("tags")) {
        (true, true) => "COALESCE(NULLIF(NULLIF(tags_json, ''), '[]'), NULLIF(tags, ''), '[]')",
        (true, false) => "COALESCE(tags_json, '[]')",
        (false, true) => "COALESCE(NULLIF(tags, ''), '[]')",
        (false, false) => "'[]'",
    };
    let sql = format!(
        "SELECT id, {title_expr}, {year_expr}, {tags_expr} FROM papers WHERE project_id = ?1 ORDER BY id ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            let tags_raw: String = row.get(3)?;
            Ok(PaperRow {
                id: row.get(0)?,
                title: row.get(1)?,
                year: row.get(2)?,
                tags: serde_json::from_str::<Vec<String>>(&tags_raw).unwrap_or_default(),
            })
        })
        .map_err(|err| CoreError::storage(format!("cannot query papers: {err}")))?;
    let mut papers = Vec::new();
    for row in rows {
        papers.push(row.map_err(|err| CoreError::storage(format!("cannot read paper: {err}")))?);
    }
    Ok(papers)
}

fn load_analyses(
    conn: &Connection,
    project_id: &str,
) -> Result<HashMap<String, PaperAnalysis>, CoreError> {
    let mut map = HashMap::new();
    if !table_exists(conn, "paper_analyses")? {
        return Ok(map);
    }
    let mut stmt = conn
        .prepare("SELECT paper_id, payload FROM paper_analyses WHERE project_id = ?1")
        .map_err(|err| CoreError::storage(format!("cannot query analyses: {err}")))?;
    let rows = stmt
        .query_map([project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| CoreError::storage(format!("cannot query analyses: {err}")))?;
    for row in rows {
        let (paper_id, payload) =
            row.map_err(|err| CoreError::storage(format!("cannot read analysis: {err}")))?;
        if let Ok(analysis) = serde_json::from_str::<PaperAnalysis>(&payload) {
            map.insert(paper_id, analysis);
        }
    }
    Ok(map)
}

fn bounded(value: &str, max_chars: usize) -> String {
    let trimmed = value.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn paper_populations(analysis: &PaperAnalysis) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let sample = bounded(&analysis.sample, MAX_POPULATION_ITEM_CHARS);
    if !sample.is_empty() {
        out.push(sample);
    }
    for label in &analysis.labels {
        if label.axis == "population" {
            let value = bounded(&label.label, MAX_POPULATION_ITEM_CHARS);
            if !value.is_empty() && !out.contains(&value) {
                out.push(value);
            }
        }
    }
    out
}

fn check_label(label: Option<&str>) -> Result<String, CoreError> {
    workspace::check_label(label)
}

fn build_counts(
    conn: &Connection,
    project_id: &str,
    coverage_papers: usize,
    coverage_analyzed: usize,
    cards: &[evidence::EvidenceCard],
    claims: &[evidence::ClaimLink],
) -> Result<MapCounts, CoreError> {
    let active_evidence = cards.iter().filter(|card| card.status == "active").count();
    let stale_evidence = cards.iter().filter(|card| card.status == "stale").count();
    let accepted_claims = claims
        .iter()
        .filter(|claim| claim.status == "accepted")
        .count();
    let pending_claims = claims
        .iter()
        .filter(|claim| claim.status == "proposed")
        .count();
    Ok(MapCounts {
        papers: coverage_papers,
        analyzed: coverage_analyzed,
        missing_analysis: coverage_papers.saturating_sub(coverage_analyzed),
        evidence: cards.len(),
        active_evidence,
        stale_evidence,
        claims: claims.len(),
        accepted_claims,
        pending_claims,
        materials: table_count(conn, "materials", project_id)?,
        notes: table_count(conn, "notes", project_id)?,
        glossary_terms: table_count(conn, "glossary_terms", project_id)?,
    })
}

/// `researchmap.generate`: read-only deterministic research map.
pub fn generate(conn: &Connection, params: GenerateParams) -> Result<ResearchMap, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let label = check_label(params.label.as_deref())?;
    let draft_id_filter = params
        .draft_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let draft = if draft_id_filter.is_some() {
        Some(synthesis::resolve_draft(
            conn,
            &project_id,
            draft_id_filter,
        )?)
    } else {
        drafts::get_draft(conn, &project_id, None)?
    };
    let (draft_id, revision) = match draft.as_ref() {
        Some(draft) => (draft.id.clone(), workspace::read_meta(conn, &draft.id)?.0),
        None => (String::new(), 0),
    };

    let papers = load_paper_rows(conn, &project_id)?;
    let analyses = load_analyses(conn, &project_id)?;
    let cards = evidence::cards_for_project(conn, &project_id)?;
    let claims = match draft.as_ref() {
        Some(draft) => evidence::claims_for_draft(conn, &project_id, &draft.id)?,
        None => Vec::new(),
    };

    // Paper-id -> topic map and per-topic paper membership.
    let mut paper_topic: HashMap<String, String> = HashMap::new();
    let mut topic_papers: BTreeMap<String, Vec<&PaperRow>> = BTreeMap::new();
    for paper in &papers {
        let topic = topic_of(&paper.tags);
        paper_topic.insert(paper.id.clone(), topic.clone());
        topic_papers.entry(topic).or_default().push(paper);
    }

    // Card -> paper -> topic mapping (card.paper_id, falling back to the passage's paper).
    let mut passage_paper: HashMap<String, String> = HashMap::new();
    if table_exists(conn, "passages")? {
        let mut stmt = conn
            .prepare("SELECT id, paper_id FROM passages WHERE project_id = ?1")
            .map_err(|err| CoreError::storage(format!("cannot query passages: {err}")))?;
        let rows = stmt
            .query_map([&project_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|err| CoreError::storage(format!("cannot query passages: {err}")))?;
        for row in rows {
            let (id, paper_id) =
                row.map_err(|err| CoreError::storage(format!("cannot read passage: {err}")))?;
            if !paper_id.is_empty() {
                passage_paper.insert(id, paper_id);
            }
        }
    }
    let card_paper = |card: &evidence::EvidenceCard| -> String {
        if !card.paper_id.is_empty() {
            card.paper_id.clone()
        } else {
            passage_paper
                .get(&card.passage_id)
                .cloned()
                .unwrap_or_default()
        }
    };
    let card_map: HashMap<&str, &evidence::EvidenceCard> =
        cards.iter().map(|card| (card.id.as_str(), card)).collect();

    let mut evidence_by_topic: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for card in &cards {
        let paper_id = card_paper(card);
        let Some(topic) = paper_topic.get(&paper_id) else {
            continue;
        };
        let entry = evidence_by_topic.entry(topic.clone()).or_insert((0, 0));
        entry.0 += 1;
        if card.status == "active" {
            entry.1 += 1;
        }
    }

    let mut claims_by_topic: BTreeMap<String, usize> = BTreeMap::new();
    let mut pending_by_topic: BTreeMap<String, usize> = BTreeMap::new();
    for claim in &claims {
        let paper_id = claim
            .evidence_card_id
            .as_deref()
            .and_then(|id| card_map.get(id).copied())
            .map(card_paper)
            .filter(|paper_id| !paper_id.is_empty())
            .or_else(|| passage_paper.get(&claim.passage_id).cloned())
            .unwrap_or_default();
        let Some(topic) = paper_topic.get(&paper_id) else {
            continue;
        };
        *claims_by_topic.entry(topic.clone()).or_insert(0) += 1;
        if claim.status == "proposed" {
            *pending_by_topic.entry(topic.clone()).or_insert(0) += 1;
        }
    }

    // Methods / populations aggregated across the project's analyzed papers.
    let mut method_papers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut population_papers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for paper in &papers {
        let Some(analysis) = analyses.get(&paper.id) else {
            continue;
        };
        for method in &analysis.methods {
            let name = bounded(method, MAX_POPULATION_ITEM_CHARS);
            if !name.is_empty() {
                method_papers
                    .entry(name)
                    .or_default()
                    .insert(paper.id.clone());
            }
        }
        for population in paper_populations(analysis) {
            population_papers
                .entry(population)
                .or_default()
                .insert(paper.id.clone());
        }
    }
    let to_counts = |map: BTreeMap<String, BTreeSet<String>>| -> Vec<MapCount> {
        map.into_iter()
            .map(|(name, paper_ids)| MapCount {
                name,
                count: paper_ids.len(),
                paper_ids: paper_ids.into_iter().collect(),
            })
            .collect()
    };
    let methods = to_counts(method_papers);
    let populations = to_counts(population_papers);

    let mut topic_list: Vec<MapTopic> = Vec::new();
    for (topic, members) in &topic_papers {
        let mut stances = MapStances {
            supports: 0,
            mixed: 0,
            refutes: 0,
            unclear: 0,
        };
        let mut analyzed = 0usize;
        let mut designs: BTreeSet<String> = BTreeSet::new();
        let mut topic_methods: BTreeSet<String> = BTreeSet::new();
        let mut topic_populations: BTreeSet<String> = BTreeSet::new();
        let mut map_papers: Vec<MapPaper> = Vec::new();
        for paper in members {
            let (stance, design) = match analyses.get(&paper.id) {
                Some(analysis) => {
                    analyzed += 1;
                    if analysis.design != "unknown" {
                        designs.insert(analysis.design.clone());
                    }
                    for method in &analysis.methods {
                        let name = bounded(method, MAX_POPULATION_ITEM_CHARS);
                        if !name.is_empty() {
                            topic_methods.insert(name);
                        }
                    }
                    for population in paper_populations(analysis) {
                        topic_populations.insert(population);
                    }
                    (analysis.stance.clone(), analysis.design.clone())
                }
                None => ("unclear".to_string(), "unknown".to_string()),
            };
            match stance.as_str() {
                "supports" => stances.supports += 1,
                "mixed" => stances.mixed += 1,
                "refutes" => stances.refutes += 1,
                _ => stances.unclear += 1,
            }
            map_papers.push(MapPaper {
                paper_id: paper.id.clone(),
                title: paper.title.clone(),
                year: paper.year,
                stance,
                design,
            });
        }
        map_papers.sort_by(|a, b| a.paper_id.cmp(&b.paper_id));
        let (evidence_count, active_evidence) =
            evidence_by_topic.get(topic).copied().unwrap_or((0, 0));
        topic_list.push(MapTopic {
            topic: topic.clone(),
            paper_count: members.len(),
            analyzed,
            missing_analysis: members.len().saturating_sub(analyzed),
            stances,
            designs: designs.into_iter().collect(),
            methods: topic_methods.into_iter().collect(),
            populations: topic_populations.into_iter().collect(),
            evidence_count,
            active_evidence,
            claim_count: claims_by_topic.get(topic).copied().unwrap_or(0),
            papers: map_papers,
        });
    }

    // Coverage gaps from the analysis rule report; when the papers table is absent the
    // coverage report is not available, so only the honest empty list is returned.
    let gaps: Vec<MapGap> = match analysis::coverage(conn, &project_id) {
        Ok(report) => report
            .gaps
            .into_iter()
            .map(|gap| MapGap {
                topic: gap.topic,
                kind: gap.kind,
                detail: gap.detail,
            })
            .collect(),
        Err(err) if err.code() == crate::error::ErrorCode::NotFound && papers.is_empty() => {
            Vec::new()
        }
        Err(err) => return Err(err),
    };

    let total_papers = papers.len();
    let total_analyzed = papers
        .iter()
        .filter(|paper| analyses.contains_key(&paper.id))
        .count();
    let counts = build_counts(
        conn,
        &project_id,
        total_papers,
        total_analyzed,
        &cards,
        &claims,
    )?;

    let mut evidence_gaps: Vec<MapGap> = Vec::new();
    for topic in &topic_list {
        if topic.paper_count > 0 && topic.active_evidence == 0 {
            evidence_gaps.push(MapGap {
                topic: topic.topic.clone(),
                kind: "no_evidence".to_string(),
                detail: "该主题尚无有效证据卡。".to_string(),
            });
        }
        let (_, active) = evidence_by_topic
            .get(&topic.topic)
            .copied()
            .unwrap_or((0, 0));
        let stale = topic.evidence_count.saturating_sub(active);
        if stale > 0 {
            evidence_gaps.push(MapGap {
                topic: topic.topic.clone(),
                kind: "stale_evidence".to_string(),
                detail: format!("该主题有 {stale} 条证据因来源变化待复核。"),
            });
        }
        let pending = pending_by_topic.get(&topic.topic).copied().unwrap_or(0);
        if pending > 0 {
            evidence_gaps.push(MapGap {
                topic: topic.topic.clone(),
                kind: "pending_claims".to_string(),
                detail: format!("该主题有 {pending} 条断言连接待确认。"),
            });
        }
    }

    let controversies =
        synthesis::conflicts_for_draft(conn, &project_id, draft.as_ref(), &cards, &claims)?;

    Ok(ResearchMap {
        schema: RESEARCHMAP_SCHEMA.to_string(),
        project_id,
        label,
        draft_id,
        revision,
        generated_at: now_iso8601(),
        topics: topic_list,
        methods,
        populations,
        controversies,
        gaps,
        evidence_gaps,
        counts,
    })
}

fn content_hash(map: &ResearchMap) -> Result<String, CoreError> {
    let mut value = serde_json::to_value(map)
        .map_err(|err| CoreError::internal(format!("cannot encode research map: {err}")))?;
    // `generatedAt` and `label` are excluded so the same database state and label choices
    // produce the same content hash.
    if let Some(object) = value.as_object_mut() {
        object.remove("generatedAt");
        object.remove("label");
    }
    let encoded = serde_json::to_string(&value)
        .map_err(|err| CoreError::internal(format!("cannot encode research map: {err}")))?;
    Ok(evidence::sha256_hex(&encoded))
}

/// `researchmap.generate` result: the map itself wrapped in `{ "map": ... }`.
pub fn generate_result(conn: &Connection, params: GenerateParams) -> Result<Value, CoreError> {
    let map = generate(conn, params)?;
    Ok(json!({ "map": map }))
}

/// `researchmap.save`: persist a snapshot of the current research map.
pub fn save(conn: &Connection, params: GenerateParams) -> Result<Value, CoreError> {
    let map = generate(conn, params)?;
    let hash = content_hash(&map)?;
    let payload = serde_json::to_string(&map)
        .map_err(|err| CoreError::internal(format!("cannot encode research map: {err}")))?;
    let id = uuid::Uuid::new_v4().to_string();
    let created_at = now_iso8601();
    let meta = ResearchMapMeta {
        id: id.clone(),
        project_id: map.project_id.clone(),
        label: map.label.clone(),
        draft_id: map.draft_id.clone(),
        revision: map.revision,
        content_hash: hash.clone(),
        created_at: created_at.clone(),
        counts: map.counts.clone(),
    };
    conn.execute(
        "INSERT INTO research_maps(id, project_id, label, draft_id, revision, payload, content_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            meta.project_id,
            meta.label,
            meta.draft_id,
            meta.revision,
            payload,
            hash,
            created_at
        ],
    )
    .map_err(|err| CoreError::storage(format!("cannot save research map: {err}")))?;
    Ok(json!({ "snapshot": meta }))
}

#[derive(Debug, Clone)]
struct StoredRow {
    meta: ResearchMapMeta,
    payload: ResearchMap,
}

#[allow(clippy::too_many_arguments)]
fn row_to_parts(
    id: String,
    project_id: String,
    label: String,
    draft_id: String,
    revision: i64,
    payload: String,
    content_hash: String,
    created_at: String,
) -> Result<StoredRow, CoreError> {
    let payload_map = serde_json::from_str::<ResearchMap>(&payload).map_err(|err| {
        CoreError::internal(format!("stored research map payload is unreadable: {err}"))
    })?;
    let counts = payload_map.counts.clone();
    Ok(StoredRow {
        meta: ResearchMapMeta {
            id,
            project_id,
            label,
            draft_id,
            revision,
            content_hash,
            created_at,
            counts,
        },
        payload: payload_map,
    })
}

fn load_row(conn: &Connection, project_id: &str, id: &str) -> Result<Option<StoredRow>, CoreError> {
    let row = conn
        .query_row(
            "SELECT id, project_id, label, draft_id, revision, payload, content_hash, created_at
             FROM research_maps WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            },
        )
        .optional()
        .map_err(|err| CoreError::storage(format!("cannot read research map: {err}")))?;
    match row {
        Some((id, project_id, label, draft_id, revision, payload, content_hash, created_at)) => {
            Ok(Some(row_to_parts(
                id,
                project_id,
                label,
                draft_id,
                revision,
                payload,
                content_hash,
                created_at,
            )?))
        }
        None => Ok(None),
    }
}

/// `researchmap.list`: newest snapshots first.
pub fn list(conn: &Connection, params: ListParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let limit = params.limit.unwrap_or(20).clamp(1, 100);
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, label, draft_id, revision, payload, content_hash, created_at
             FROM research_maps WHERE project_id = ?1
             ORDER BY created_at DESC, id DESC LIMIT ?2",
        )
        .map_err(|err| CoreError::storage(format!("cannot query research maps: {err}")))?;
    let rows = stmt
        .query_map(params![project_id, limit], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|err| CoreError::storage(format!("cannot query research maps: {err}")))?;
    let mut snapshots = Vec::new();
    for row in rows {
        let (id, project_id, label, draft_id, revision, payload, content_hash, created_at) =
            row.map_err(|err| CoreError::storage(format!("cannot read research map: {err}")))?;
        snapshots.push(
            row_to_parts(
                id,
                project_id,
                label,
                draft_id,
                revision,
                payload,
                content_hash,
                created_at,
            )?
            .meta,
        );
    }
    Ok(json!({ "snapshots": snapshots }))
}

/// `researchmap.get`: one snapshot with its stored map payload.
pub fn get(conn: &Connection, params: IdParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let id = params.id.trim();
    let row = load_row(conn, &project_id, id)?
        .ok_or_else(|| CoreError::not_found("research map snapshot not found"))?;
    Ok(json!({
        "snapshot": {
            "id": row.meta.id,
            "projectId": row.meta.project_id,
            "label": row.meta.label,
            "draftId": row.meta.draft_id,
            "revision": row.meta.revision,
            "contentHash": row.meta.content_hash,
            "createdAt": row.meta.created_at,
            "counts": row.meta.counts,
            "payload": row.payload,
        }
    }))
}

/// `researchmap.delete`: remove one snapshot.
pub fn delete(conn: &Connection, params: IdParams) -> Result<Value, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let changed = conn
        .execute(
            "DELETE FROM research_maps WHERE project_id = ?1 AND id = ?2",
            params![project_id, params.id.trim()],
        )
        .map_err(|err| CoreError::storage(format!("cannot delete research map: {err}")))?;
    if changed == 0 {
        return Err(CoreError::not_found("research map snapshot not found"));
    }
    Ok(json!({ "deleted": true }))
}

fn normalize_claim(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn join_or_empty(values: &[String]) -> String {
    values.join("、")
}

fn topic_fields(before: &MapTopic, after: &MapTopic) -> Vec<MapFieldChange> {
    let mut fields = Vec::new();
    let mut push = |name: &str, b: Value, a: Value| {
        if b != a {
            fields.push(MapFieldChange {
                name: name.to_string(),
                before: b,
                after: a,
            });
        }
    };
    push(
        "paperCount",
        json!(before.paper_count),
        json!(after.paper_count),
    );
    push("analyzed", json!(before.analyzed), json!(after.analyzed));
    push(
        "missingAnalysis",
        json!(before.missing_analysis),
        json!(after.missing_analysis),
    );
    push(
        "supports",
        json!(before.stances.supports),
        json!(after.stances.supports),
    );
    push(
        "mixed",
        json!(before.stances.mixed),
        json!(after.stances.mixed),
    );
    push(
        "refutes",
        json!(before.stances.refutes),
        json!(after.stances.refutes),
    );
    push(
        "unclear",
        json!(before.stances.unclear),
        json!(after.stances.unclear),
    );
    push(
        "designs",
        json!(join_or_empty(&before.designs)),
        json!(join_or_empty(&after.designs)),
    );
    push(
        "methods",
        json!(join_or_empty(&before.methods)),
        json!(join_or_empty(&after.methods)),
    );
    push(
        "populations",
        json!(join_or_empty(&before.populations)),
        json!(join_or_empty(&after.populations)),
    );
    push(
        "evidenceCount",
        json!(before.evidence_count),
        json!(after.evidence_count),
    );
    push(
        "activeEvidence",
        json!(before.active_evidence),
        json!(after.active_evidence),
    );
    push(
        "claimCount",
        json!(before.claim_count),
        json!(after.claim_count),
    );
    fields
}

fn gap_key(gap: &MapGap) -> (String, String) {
    (gap.topic.clone(), gap.kind.clone())
}

/// `researchmap.diff`: compare two saved snapshots of the same project.
pub fn diff(conn: &Connection, params: DiffParams) -> Result<DiffResult, CoreError> {
    let project_id = drafts::validate_project_id(&params.project_id)?;
    let from_id = params.from_id.trim();
    let to_id = params.to_id.trim();
    if from_id.is_empty() || to_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.fromId and params.toId must be non-empty strings",
        ));
    }
    let from = load_row(conn, &project_id, from_id)?
        .ok_or_else(|| CoreError::not_found("research map snapshot not found: fromId"))?;
    let to = load_row(conn, &project_id, to_id)?
        .ok_or_else(|| CoreError::not_found("research map snapshot not found: toId"))?;

    let from_topics: BTreeMap<&str, &MapTopic> = from
        .payload
        .topics
        .iter()
        .map(|topic| (topic.topic.as_str(), topic))
        .collect();
    let to_topics: BTreeMap<&str, &MapTopic> = to
        .payload
        .topics
        .iter()
        .map(|topic| (topic.topic.as_str(), topic))
        .collect();
    let mut topics_added = Vec::new();
    let mut topics_removed = Vec::new();
    let mut topic_changes: Vec<TopicChange> = Vec::new();
    for (name, topic) in &to_topics {
        match from_topics.get(name) {
            Some(old) => {
                let fields = topic_fields(old, topic);
                if !fields.is_empty() {
                    topic_changes.push(TopicChange {
                        topic: topic.topic.clone(),
                        change: "changed".to_string(),
                        fields,
                    });
                }
            }
            None => {
                topics_added.push(topic.topic.clone());
                topic_changes.push(TopicChange {
                    topic: topic.topic.clone(),
                    change: "added".to_string(),
                    fields: Vec::new(),
                });
            }
        }
    }
    for (name, topic) in &from_topics {
        if !to_topics.contains_key(name) {
            topics_removed.push(topic.topic.clone());
            topic_changes.push(TopicChange {
                topic: topic.topic.clone(),
                change: "removed".to_string(),
                fields: Vec::new(),
            });
        }
    }
    topic_changes.sort_by(|a, b| a.topic.cmp(&b.topic).then_with(|| a.change.cmp(&b.change)));

    let from_methods: BTreeMap<&str, usize> = from
        .payload
        .methods
        .iter()
        .map(|method| (method.name.as_str(), method.count))
        .collect();
    let to_methods: BTreeMap<&str, usize> = to
        .payload
        .methods
        .iter()
        .map(|method| (method.name.as_str(), method.count))
        .collect();
    let mut methods_added: Vec<String> = Vec::new();
    let mut methods_removed: Vec<String> = Vec::new();
    for name in to_methods.keys() {
        if !from_methods.contains_key(name) {
            methods_added.push(name.to_string());
        }
    }
    for name in from_methods.keys() {
        if !to_methods.contains_key(name) {
            methods_removed.push(name.to_string());
        }
    }
    methods_added.sort();
    methods_removed.sort();

    let from_gaps: BTreeMap<(String, String), MapGap> = from
        .payload
        .gaps
        .iter()
        .chain(from.payload.evidence_gaps.iter())
        .map(|gap| (gap_key(gap), gap.clone()))
        .collect();
    let to_gaps: BTreeMap<(String, String), MapGap> = to
        .payload
        .gaps
        .iter()
        .chain(to.payload.evidence_gaps.iter())
        .map(|gap| (gap_key(gap), gap.clone()))
        .collect();
    let mut gaps_added: Vec<MapGap> = Vec::new();
    let mut gaps_removed: Vec<MapGap> = Vec::new();
    for (key, gap) in &to_gaps {
        match from_gaps.get(key) {
            Some(old) if old == gap => {}
            Some(old) => {
                gaps_removed.push(old.clone());
                gaps_added.push(gap.clone());
            }
            None => gaps_added.push(gap.clone()),
        }
    }
    for (key, gap) in &from_gaps {
        if !to_gaps.contains_key(key) {
            gaps_removed.push(gap.clone());
        }
    }
    gaps_added.sort_by(|a, b| {
        a.topic
            .cmp(&b.topic)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.detail.cmp(&b.detail))
    });
    gaps_removed.sort_by(|a, b| {
        a.topic
            .cmp(&b.topic)
            .then_with(|| a.kind.cmp(&b.kind))
            .then_with(|| a.detail.cmp(&b.detail))
    });

    let from_controversies: HashSet<String> = from
        .payload
        .controversies
        .iter()
        .map(|conflict| normalize_claim(&conflict.claim_text))
        .collect();
    let to_controversies: HashSet<String> = to
        .payload
        .controversies
        .iter()
        .map(|conflict| normalize_claim(&conflict.claim_text))
        .collect();
    let controversies_added: Vec<synthesis::Conflict> = to
        .payload
        .controversies
        .iter()
        .filter(|conflict| !from_controversies.contains(&normalize_claim(&conflict.claim_text)))
        .cloned()
        .collect();
    let controversies_removed: Vec<synthesis::Conflict> = from
        .payload
        .controversies
        .iter()
        .filter(|conflict| !to_controversies.contains(&normalize_claim(&conflict.claim_text)))
        .cloned()
        .collect();

    let before_counts = &from.payload.counts;
    let after_counts = &to.payload.counts;
    let count_pairs = [
        ("papers", before_counts.papers, after_counts.papers),
        ("analyzed", before_counts.analyzed, after_counts.analyzed),
        (
            "missingAnalysis",
            before_counts.missing_analysis,
            after_counts.missing_analysis,
        ),
        ("evidence", before_counts.evidence, after_counts.evidence),
        (
            "activeEvidence",
            before_counts.active_evidence,
            after_counts.active_evidence,
        ),
        (
            "staleEvidence",
            before_counts.stale_evidence,
            after_counts.stale_evidence,
        ),
        ("claims", before_counts.claims, after_counts.claims),
        (
            "acceptedClaims",
            before_counts.accepted_claims,
            after_counts.accepted_claims,
        ),
        (
            "pendingClaims",
            before_counts.pending_claims,
            after_counts.pending_claims,
        ),
        ("materials", before_counts.materials, after_counts.materials),
        ("notes", before_counts.notes, after_counts.notes),
        (
            "glossaryTerms",
            before_counts.glossary_terms,
            after_counts.glossary_terms,
        ),
    ];
    let counts: Vec<CountChange> = count_pairs
        .into_iter()
        .map(|(name, before, after)| CountChange {
            name: name.to_string(),
            before,
            after,
        })
        .collect();

    let changed_count = topic_changes
        .iter()
        .filter(|change| change.change == "changed")
        .count();
    let summary = format!(
        "主题 +{} · -{} · 变更 {}；方法 +{} -{}；缺口 +{} -{}；争议 +{} -{}",
        topics_added.len(),
        topics_removed.len(),
        changed_count,
        methods_added.len(),
        methods_removed.len(),
        gaps_added.len(),
        gaps_removed.len(),
        controversies_added.len(),
        controversies_removed.len(),
    );

    let same_content = from.meta.content_hash == to.meta.content_hash;
    Ok(DiffResult {
        schema: RESEARCHMAP_DIFF_SCHEMA.to_string(),
        from: from.meta,
        to: to.meta,
        same_content,
        topics_added,
        topics_removed,
        topic_changes,
        methods_added,
        methods_removed,
        gaps_added,
        gaps_removed,
        controversies_added,
        controversies_removed,
        counts,
        summary,
    })
}

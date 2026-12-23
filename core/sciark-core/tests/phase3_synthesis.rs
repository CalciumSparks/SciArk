//! Phase 3 (0.26.0): synthesis matrix/graph/conflicts/recompute, research map snapshots
//! and diff, and migration `006_research_maps`. Offline temporary databases only.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn import_paper(
    tc: &TestCore,
    project: &str,
    title: &str,
    authors: &[&str],
    year: i64,
    abstract_text: &str,
) -> String {
    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{
                "title": title,
                "authors": authors,
                "year": year,
                "venue": "Journal of Tests",
                "abstract": abstract_text,
                "source": "manual"
            }]
        }),
    );
    let listed = tc.ok("papers.list", json!({ "projectId": project }));
    listed["papers"]
        .as_array()
        .expect("papers")
        .iter()
        .find(|paper| paper["title"] == title)
        .and_then(|paper| paper["id"].as_str())
        .expect("paper id")
        .to_string()
}

fn set_tags(tc: &TestCore, project: &str, paper: &str, tags: &[&str]) {
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open test db");
    let encoded = serde_json::to_string(tags).expect("tags json");
    conn.execute(
        "UPDATE papers SET tags_json = ?1 WHERE id = ?2 AND project_id = ?3",
        rusqlite::params![encoded, paper, project],
    )
    .expect("set tags");
}

fn sync_and_first_passage(tc: &TestCore, project: &str, query: &str) -> String {
    tc.ok("index.sync", json!({ "projectId": project }));
    let found = tc.ok(
        "search.query",
        json!({ "projectId": project, "query": query }),
    );
    found["hits"][0]["passageId"]
        .as_str()
        .expect("passage id")
        .to_string()
}

fn create_draft(tc: &TestCore, project: &str, title: &str, sections: Value) -> String {
    let draft = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "title": title,
            "sections": sections,
            "latexSource": "",
            "baseRevision": 0
        }),
    );
    draft["id"].as_str().expect("draft id").to_string()
}

#[allow(clippy::too_many_arguments)]
fn create_claim(
    tc: &TestCore,
    project: &str,
    draft: &str,
    section_key: &str,
    block_index: i64,
    claim_text: &str,
    passage_id: &str,
    card_id: Option<&str>,
    relation: &str,
) -> String {
    let mut params = json!({
        "projectId": project,
        "draftId": draft,
        "sectionKey": section_key,
        "blockIndex": block_index,
        "claimText": claim_text,
        "passageId": passage_id,
        "relation": relation
    });
    if let Some(card) = card_id {
        params["evidenceCardId"] = json!(card);
    }
    tc.ok("claims.create", params)["id"]
        .as_str()
        .expect("claim id")
        .to_string()
}

fn strip_generated(value: Value) -> Value {
    match value {
        Value::Object(mut object) => {
            object.remove("generatedAt");
            Value::Object(
                object
                    .into_iter()
                    .map(|(key, item)| (key, strip_generated(item)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(strip_generated).collect()),
        other => other,
    }
}

fn sample_analysis(paper_id: &str, project: &str, design: &str, stance: &str) -> Value {
    json!({
        "projectId": project,
        "paperId": paper_id,
        "analysis": {
            "question": "Does the intervention work?",
            "design": design,
            "sample": "n = 120",
            "stance": stance,
            "evidence": "moderate",
            "replicability": "medium",
            "methods": ["randomized trial", "问卷"],
            "findings": ["improved working memory"],
            "limitations": ["small sample"],
            "missing": [],
            "labels": [
                { "axis": "design", "label": design, "confidence": 0.9, "source": "manual" },
                { "axis": "direction", "label": stance, "confidence": 0.8, "source": "manual" },
                { "axis": "population", "label": "adults", "confidence": 0.8, "source": "manual" }
            ],
            "confidence": 0.8,
            "engine": "manual",
            "model": ""
        }
    })
}

#[test]
fn migration_006_creates_research_maps_table_and_ledger_idempotently() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Migration 006");
    let _ = tc.ok("researchmap.list", json!({ "projectId": project }));
    // Second call must be idempotent.
    let _ = tc.ok("researchmap.list", json!({ "projectId": project }));
    let conn = rusqlite::Connection::open(tc.db_path()).expect("open db");
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='research_maps'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    let ledger: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM _sciark_migrations WHERE id='006_research_maps'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(ledger, 1);
    let index: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_research_maps_project_created'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(index, 1);
    let mut stmt = conn.prepare("PRAGMA table_info(research_maps)").unwrap();
    let columns: Vec<String> = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    for column in [
        "id",
        "project_id",
        "label",
        "draft_id",
        "revision",
        "payload",
        "content_hash",
        "created_at",
    ] {
        assert!(columns.contains(&column.to_string()), "missing {column}");
    }
    // Pre-existing projects data stays intact and a pre-migration backup is produced.
    let created: String = conn
        .query_row(
            "SELECT created_at FROM projects WHERE id=?1",
            [&project],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!created.is_empty());
    let backups = std::fs::read_dir(tc.dir().join("backups")).expect("backup dir");
    assert!(backups.count() >= 1);
}

#[test]
fn matrix_rows_summary_evidence_and_conflicts_are_deterministic() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Synthesis matrix");
    let paper = import_paper(
        &tc,
        &project,
        "Microplastic sedimentation in urban rivers",
        &["A. River"],
        2024,
        "The dosage of 20 mg reduced turbidity by 35% in 120 river samples. The effect was significant.",
    );
    let passage_id = sync_and_first_passage(&tc, &project, "turbidity");
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();

    let draft = create_draft(
        &tc,
        &project,
        "综合样稿",
        json!([
            {
                "key": "intro",
                "title": "引言",
                "content": "该剂量降低了浊度。\n\n该剂量未降低浊度。\n\n该剂量未降低浊度，但该连接已被拒绝。"
            },
            {
                "key": "discussion",
                "title": "讨论",
                "content": "该剂量降低了浊度。"
            }
        ]),
    );

    // support (accepted), contradict (proposed) on the same normalized claim text
    let support_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        0,
        "该剂量降低了浊度",
        &passage_id,
        Some(&card_id),
        "support",
    );
    tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": support_id, "decision": "accept" }),
    );
    let contradict_id = create_claim(
        &tc,
        &project,
        &draft,
        "discussion",
        0,
        "  该剂量降低了浊度  ",
        &passage_id,
        Some(&card_id),
        "contradict",
    );
    // rejected contradict must not create a conflict
    let rejected_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        2,
        "该剂量未降低浊度",
        &passage_id,
        Some(&card_id),
        "contradict",
    );
    tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": rejected_id, "decision": "reject" }),
    );
    // mention claim with a stale card? Use a second claim without a card for evidence_missing.
    let no_card_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        1,
        "该剂量未降低浊度",
        &passage_id,
        None,
        "mention",
    );
    // claim anchor out of range
    let out_of_range_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        0,
        "该剂量降低了浊度",
        &passage_id,
        Some(&card_id),
        "support",
    );
    // Reject duplicate support so only support+contradict remain active.
    tc.ok(
        "claims.decide",
        json!({ "projectId": project, "id": out_of_range_id, "decision": "reject" }),
    );
    // Move the block out of range by rewriting the intro section to a single paragraph.
    let current = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    let revision = current["revision"].as_i64().unwrap();
    tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft,
            "title": "综合样稿",
            "sections": [
                { "key": "intro", "title": "引言", "content": "该剂量降低了浊度。" },
                { "key": "discussion", "title": "讨论", "content": "该剂量降低了浊度。" }
            ],
            "latexSource": "",
            "baseRevision": revision
        }),
    );

    let matrix = tc.ok(
        "synthesis.matrix",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(matrix["schema"], "sciark-synthesis@1");
    assert_eq!(matrix["draftId"], draft.as_str());
    assert_eq!(matrix["draftTitle"], "综合样稿");
    assert_eq!(matrix["revision"], revision + 1);
    assert!(matrix["generatedAt"].as_str().is_some());

    let rows = matrix["rows"].as_array().unwrap();
    // Order: section order then blockIndex then createdAt/id.
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0]["id"], support_id.as_str());
    assert_eq!(rows[0]["status"], "accepted");
    assert_eq!(rows[0]["anchorInRange"], true);
    assert_eq!(rows[0]["sourceStatus"], "ok");
    assert_eq!(rows[0]["relation"], "support");
    assert_eq!(rows[0]["evidenceCardId"], card_id.as_str());
    assert_eq!(rows[0]["evidence"]["cardId"], card_id.as_str());
    assert_eq!(rows[0]["evidence"]["paperId"], paper.as_str());
    assert_eq!(
        rows[0]["evidence"]["paperTitle"],
        "Microplastic sedimentation in urban rivers"
    );
    assert_eq!(rows[0]["evidence"]["citationKey"], "river2024microplastic");
    assert_eq!(rows[0]["evidence"]["paperYear"], 2024);
    assert_eq!(rows[0]["evidence"]["page"], Value::Null);
    assert!(rows[0]["evidence"]["passageText"]
        .as_str()
        .unwrap()
        .contains("35%"));
    assert!(rows[0]["evidence"]["quote"]
        .as_str()
        .unwrap()
        .contains("35%"));

    // Second row in intro is block 1 (now out of range -> anchor_out_of_range).
    let blocked = rows
        .iter()
        .find(|row| row["id"] == no_card_id.as_str())
        .unwrap();
    assert_eq!(blocked["anchorInRange"], false);
    assert_eq!(blocked["sourceStatus"], "anchor_out_of_range");
    assert_eq!(blocked["evidenceCardId"], Value::Null);
    assert_eq!(blocked["evidence"]["cardId"], Value::Null);
    assert_eq!(blocked["evidence"]["quote"], Value::Null);

    let rejected = rows
        .iter()
        .find(|row| row["id"] == rejected_id.as_str())
        .unwrap();
    assert_eq!(rejected["status"], "rejected");
    assert_eq!(rejected["anchorInRange"], false);
    assert_eq!(rejected["sourceStatus"], "anchor_out_of_range");

    // Last row belongs to the discussion section (section order after intro).
    let last = rows.last().unwrap();
    assert_eq!(last["id"], contradict_id.as_str());
    assert_eq!(last["sectionKey"], "discussion");
    assert_eq!(last["sourceStatus"], "ok");

    // Summary counts.
    let summary = &matrix["summary"];
    assert_eq!(summary["claims"], 5);
    assert_eq!(summary["accepted"], 1);
    assert_eq!(summary["proposed"], 2);
    assert_eq!(summary["rejected"], 2);
    assert_eq!(summary["stale"], 0);
    assert_eq!(summary["evidenceCards"], 1);
    assert_eq!(summary["activeEvidence"], 1);
    assert_eq!(summary["staleEvidence"], 0);
    assert_eq!(summary["papers"], 1);
    assert_eq!(summary["conflicts"], 1);

    // One conflict grouping support + contradict, ignoring rejected claims.
    let conflicts = matrix["conflicts"].as_array().unwrap();
    assert_eq!(conflicts.len(), 1);
    let conflict = &conflicts[0];
    assert_eq!(conflict["kind"], "relation_conflict");
    assert_eq!(conflict["claimText"], "该剂量降低了浊度");
    // Anchor comes from the first claim by id, which is the contradict claim in discussion.
    assert_eq!(conflict["sectionKey"], "discussion");
    assert_eq!(conflict["blockIndex"], 0);
    assert_eq!(conflict["id"].as_str().unwrap().len(), 16);
    assert!(conflict["summary"].as_str().unwrap().contains("支持"));
    assert!(!conflict["alternative"].as_str().unwrap().is_empty());
    assert!(!conflict["question"].as_str().unwrap().is_empty());
    assert!(conflict["needsMaterial"].as_array().unwrap().len() >= 2);
    let supports = conflict["supports"].as_array().unwrap();
    let contradicts = conflict["contradicts"].as_array().unwrap();
    assert_eq!(supports.len(), 1);
    assert_eq!(supports[0]["claimId"], support_id.as_str());
    assert_eq!(contradicts.len(), 1);
    assert_eq!(contradicts[0]["claimId"], contradict_id.as_str());
    assert_eq!(
        contradicts[0]["paperTitle"],
        "Microplastic sedimentation in urban rivers"
    );

    // Evidence list dedup and ordering.
    let evidence = matrix["evidence"].as_array().unwrap();
    assert_eq!(evidence.len(), 2);
    let card_ev = evidence
        .iter()
        .find(|ev| ev["cardId"] == card_id.as_str())
        .unwrap();
    assert_eq!(
        card_ev["paperTitle"],
        "Microplastic sedimentation in urban rivers"
    );
    let passage_only = evidence.iter().find(|ev| ev["cardId"].is_null()).unwrap();
    assert_eq!(passage_only["passageId"], passage_id.as_str());

    // Determinism: two calls identical except generatedAt.
    let again = tc.ok(
        "synthesis.matrix",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(strip_generated(matrix.clone()), strip_generated(again));

    // Conflicts endpoint matches the matrix conflicts.
    let conflicts_result = tc.ok(
        "synthesis.conflicts",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(conflicts_result["schema"], "sciark-synthesis@1");
    assert_eq!(conflicts_result["summary"]["conflicts"], 1);
    assert_eq!(conflicts_result["conflicts"].as_array().unwrap(), conflicts);

    // Default draft: omitting draftId uses the newest draft.
    let default_matrix = tc.ok("synthesis.matrix", json!({ "projectId": project }));
    assert_eq!(default_matrix["draftId"], draft.as_str());
}

#[test]
fn graph_nodes_edges_and_conflict_connections_are_deterministic() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Synthesis graph");
    let _paper = import_paper(
        &tc,
        &project,
        "Sleep restriction and cognition",
        &["B. Sleep"],
        2023,
        "The intervention significantly improved working memory in 120 adults.",
    );
    let passage_id = sync_and_first_passage(&tc, &project, "working");
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    let note = tc.ok(
        "notes.create",
        json!({ "projectId": project, "title": "摘录笔记", "body": "关键数据" }),
    );
    let note_id = note["note"]["id"].as_str().unwrap().to_string();
    tc.ok(
        "notes.link",
        json!({
            "projectId": project,
            "noteId": note_id,
            "targetType": "evidence",
            "targetId": card_id
        }),
    );

    let draft = create_draft(
        &tc,
        &project,
        "图样稿",
        json!([{
            "key": "results",
            "title": "结果",
            "content": "干预改善了工作记忆。\n\n干预改善了工作记忆。"
        }]),
    );
    let support_id = create_claim(
        &tc,
        &project,
        &draft,
        "results",
        0,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "support",
    );
    let contradict_id = create_claim(
        &tc,
        &project,
        &draft,
        "results",
        1,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "contradict",
    );

    let graph = tc.ok(
        "synthesis.graph",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(graph["schema"], "sciark-synthesis@1");
    let nodes = graph["nodes"].as_array().unwrap();
    let edges = graph["edges"].as_array().unwrap();
    let node_ids: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert!(node_ids.contains(&format!("claim:{support_id}").as_str()));
    assert!(node_ids.contains(&format!("claim:{contradict_id}").as_str()));
    assert!(node_ids.contains(&format!("evidence:{card_id}").as_str()));
    assert!(node_ids.contains(&format!("note:{note_id}").as_str()));
    assert!(node_ids.iter().any(|id| id.starts_with("paper:")));
    assert!(node_ids.iter().any(|id| id.starts_with("conflict:")));
    // Sorted by type order then id.
    let types: Vec<&str> = nodes.iter().map(|n| n["type"].as_str().unwrap()).collect();
    let rank = |t: &str| match t {
        "claim" => 0,
        "evidence" => 1,
        "passage" => 2,
        "paper" => 3,
        "note" => 5,
        "conflict" => 6,
        _ => 7,
    };
    for pair in types.windows(2) {
        assert!(rank(pair[0]) <= rank(pair[1]), "type order {types:?}");
    }

    let edge_kinds: Vec<&str> = edges.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert!(edge_kinds.contains(&"claim_evidence"));
    assert!(edge_kinds.contains(&"evidence_paper"));
    assert!(edge_kinds.contains(&"note_evidence"));
    assert!(edge_kinds.contains(&"claim_conflict"));
    // claim_evidence edge carries the relation label.
    let claim_edge = edges
        .iter()
        .find(|e| e["from"] == format!("claim:{support_id}") && e["kind"] == "claim_evidence")
        .unwrap();
    assert_eq!(claim_edge["label"], "support");
    assert_eq!(claim_edge["to"], format!("evidence:{card_id}"));

    let conflict_id = nodes.iter().find(|n| n["type"] == "conflict").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let conflict_edges: Vec<&Value> = edges
        .iter()
        .filter(|e| e["kind"] == "claim_conflict" && e["to"] == conflict_id.as_str())
        .collect();
    assert_eq!(conflict_edges.len(), 2);

    let summary = &graph["summary"];
    assert_eq!(summary["nodes"], nodes.len());
    assert_eq!(summary["edges"], edges.len());
    assert_eq!(summary["claims"], 2);
    assert_eq!(summary["evidence"], 1);
    assert_eq!(summary["papers"], 1);
    assert_eq!(summary["conflicts"], 1);

    let again = tc.ok(
        "synthesis.graph",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(strip_generated(graph), strip_generated(again));
}

#[test]
fn segmentation_errors_and_no_draft_paths() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Errors");
    assert_eq!(
        tc.err("synthesis.matrix", json!({ "projectId": project })),
        "not_found"
    );
    assert_eq!(
        tc.err("synthesis.graph", json!({ "projectId": project })),
        "not_found"
    );
    assert_eq!(
        tc.err("synthesis.conflicts", json!({ "projectId": project })),
        "not_found"
    );
    assert_eq!(
        tc.err("synthesis.recompute", json!({ "projectId": project })),
        "not_found"
    );
    assert_eq!(
        tc.err("synthesis.matrix", json!({ "projectId": "" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("synthesis.matrix", json!({ "projectId": "missing" })),
        "not_found"
    );
    // researchmap.generate works on a project with no draft and no papers.
    let map = tc.ok("researchmap.generate", json!({ "projectId": project }));
    assert_eq!(map["map"]["schema"], "sciark-researchmap@1");
    assert_eq!(map["map"]["draftId"], "");
    assert_eq!(map["map"]["topics"].as_array().unwrap().len(), 0);
    assert_eq!(map["map"]["counts"]["papers"], 0);
    // saving without a draft works too
    let saved = tc.ok("researchmap.save", json!({ "projectId": project }));
    assert_eq!(saved["snapshot"]["draftId"], "");
    assert!(saved["snapshot"]["contentHash"].as_str().unwrap().len() == 64);
}

#[test]
fn recompute_checks_arithmetic_percentages_samples_numbers_and_citations() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Recompute");
    let paper = import_paper(
        &tc,
        &project,
        "Sleep restriction and cognition",
        &["Smith, J."],
        2020,
        "The trial enrolled 120 adults and reduced errors by 37.5% (n = 120).",
    );
    let second = import_paper(
        &tc,
        &project,
        "Another paper",
        &["Doe, A."],
        2021,
        "A second abstract.",
    );
    let _ = second;
    let excursion = tc.ok(
        "papers.bibtex",
        json!({ "projectId": project, "ids": [paper] }),
    );
    let key = excursion["entries"][0]["key"]
        .as_str()
        .expect("bibtex key")
        .to_string();
    assert_eq!(key, "smith2020sleep");

    let passage_id = sync_and_first_passage(&tc, &project, "enrolled");
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();

    let draft = create_draft(
        &tc,
        &project,
        "核验样稿",
        json!([
            {
                "key": "methods",
                "title": "方法",
                "content": "共计 12 + 8 = 20 只。\n\n错误算式 12 + 8 = 21。\n\n比例 3 / 4 = 75%，错误比例 3 / 4 = 70%。\n\n样本量 n = 120，另有样本量 90。",
            },
            {
                "key": "results",
                "title": "结果",
                "content": "误差下降 37.5%，另报 42.5%。引用 [P1] 与 [P9]。参见 \\cite{smith2020sleep} 与 @nope。",
            }
        ]),
    );

    let result = tc.ok(
        "synthesis.recompute",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(result["schema"], "sciark-recompute@1");
    assert_eq!(result["draftId"], draft.as_str());
    assert_eq!(result["filters"]["sectionKey"], Value::Null);
    assert_eq!(result["filters"]["blockIndex"], Value::Null);
    let items = result["items"].as_array().unwrap();

    let find = |kind: &str, claim: &str| -> &Value {
        items
            .iter()
            .find(|item| item["kind"] == kind && item["claim"].as_str().unwrap().contains(claim))
            .unwrap_or_else(|| panic!("missing {kind} {claim} in {items:?}"))
    };

    let arith_ok = find("arithmetic", "12 + 8 = 20");
    assert_eq!(arith_ok["verdict"], "match");
    assert_eq!(arith_ok["anchor"]["sectionKey"], "methods");
    assert_eq!(arith_ok["anchor"]["sectionTitle"], "方法");
    assert_eq!(arith_ok["anchor"]["paragraphIndex"], 0);
    assert_eq!(arith_ok["anchor"]["snippet"], "共计 12 + 8 = 20 只。");
    assert!(arith_ok["inputs"]
        .as_array()
        .unwrap()
        .contains(&json!("12")));

    let arith_bad = find("arithmetic", "12 + 8 = 21");
    assert_eq!(arith_bad["verdict"], "mismatch");
    assert!(arith_bad["detail"].as_str().unwrap().contains("20"));
    assert!(arith_bad["detail"].as_str().unwrap().contains("21"));

    let pct_ok = find("percentage", "3 / 4 = 75%");
    assert_eq!(pct_ok["verdict"], "match");
    let pct_bad = find("percentage", "3 / 4 = 70%");
    assert_eq!(pct_bad["verdict"], "mismatch");

    let sample_ok = find("sample_size", "n = 120");
    assert_eq!(sample_ok["verdict"], "match");
    assert_eq!(sample_ok["source"]["evidenceCardId"], card_id.as_str());
    assert_eq!(sample_ok["anchor"]["paragraphIndex"], 3);

    let sample_missing = find("sample_size", "样本量 90");
    assert_eq!(sample_missing["verdict"], "cannot_verify");
    assert!(sample_missing["source"]["evidenceCardId"].is_null());

    let number_ok = find("number", "37.5%");
    assert_eq!(number_ok["verdict"], "match");
    assert_eq!(number_ok["anchor"]["sectionKey"], "results");
    let number_missing = find("number", "42.5%");
    assert_eq!(number_missing["verdict"], "cannot_verify");

    let cite_ok = find("citation_p", "[P1]");
    assert_eq!(cite_ok["verdict"], "match");
    // papers.list is newest-first, so P1 is the most recently imported paper.
    assert_eq!(cite_ok["source"]["paperTitle"], "Another paper");
    let cite_bad = find("citation_p", "[P9]");
    assert_eq!(cite_bad["verdict"], "mismatch");
    assert!(cite_bad["detail"].as_str().unwrap().contains("2 篇"));

    let key_ok = find("citation_key", "smith2020sleep");
    assert_eq!(key_ok["verdict"], "match");
    assert_eq!(
        key_ok["source"]["paperTitle"],
        "Sleep restriction and cognition"
    );
    let key_bad = find("citation_key", "nope");
    assert_eq!(key_bad["verdict"], "mismatch");

    // Arithmetic/percentage/sample spans do not leak extra `number` items.
    let number_claims: Vec<&str> = items
        .iter()
        .filter(|item| item["kind"] == "number")
        .map(|item| item["claim"].as_str().unwrap())
        .collect();
    assert_eq!(number_claims, vec!["37.5%", "42.5%"]);

    // Sequential ids and summary counts.
    for (index, item) in items.iter().enumerate() {
        assert_eq!(item["id"], format!("recompute-{:03}", index + 1));
        assert!(["match", "mismatch", "cannot_verify"].contains(&item["verdict"].as_str().unwrap()));
        assert!(!item["detail"].as_str().unwrap().is_empty());
    }
    let summary = &result["summary"];
    assert_eq!(summary["total"], items.len());
    let matched = items.iter().filter(|i| i["verdict"] == "match").count();
    let mismatch = items.iter().filter(|i| i["verdict"] == "mismatch").count();
    let cannot = items
        .iter()
        .filter(|i| i["verdict"] == "cannot_verify")
        .count();
    assert_eq!(summary["match"], matched);
    assert_eq!(summary["mismatch"], mismatch);
    assert_eq!(summary["cannotVerify"], cannot);
    assert_eq!(matched, 6);
    assert_eq!(mismatch, 4);
    assert_eq!(cannot, 2);

    // Deterministic across calls.
    let again = tc.ok(
        "synthesis.recompute",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(strip_generated(result.clone()), strip_generated(again));

    // Filter by sectionKey and blockIndex.
    let filtered = tc.ok(
        "synthesis.recompute",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "results" }),
    );
    assert_eq!(filtered["filters"]["sectionKey"], "results");
    assert!(filtered["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["anchor"]["sectionKey"] == "results"));

    let single = tc.ok(
        "synthesis.recompute",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "methods", "blockIndex": 1 }),
    );
    assert_eq!(single["filters"]["blockIndex"], 1);
    let single_items = single["items"].as_array().unwrap();
    assert_eq!(single_items.len(), 1);
    assert_eq!(single_items[0]["claim"], "12 + 8 = 21");
    assert_eq!(single_items[0]["id"], "recompute-001");

    // Error paths.
    assert_eq!(
        tc.err(
            "synthesis.recompute",
            json!({ "projectId": project, "draftId": draft, "sectionKey": "nope" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "synthesis.recompute",
            json!({ "projectId": project, "draftId": draft, "sectionKey": "methods", "blockIndex": 99 })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "synthesis.recompute",
            json!({ "projectId": project, "draftId": draft, "blockIndex": -1 })
        ),
        "invalid_params"
    );
}

#[test]
fn recompute_without_evidence_cards_marks_values_cannot_verify() {
    let tc = TestCore::new();
    let project = new_project(&tc, "No evidence");
    let draft = create_draft(
        &tc,
        &project,
        "无证据",
        json!([{
            "key": "body",
            "title": "正文",
            "content": "样本 n = 88，比例 37.5%，并引用 [P1]。"
        }]),
    );
    let result = tc.ok(
        "synthesis.recompute",
        json!({ "projectId": project, "draftId": draft }),
    );
    let items = result["items"].as_array().unwrap();
    let sample = items.iter().find(|i| i["kind"] == "sample_size").unwrap();
    assert_eq!(sample["verdict"], "cannot_verify");
    assert!(sample["detail"].as_str().unwrap().contains("有效证据卡"));
    let number = items.iter().find(|i| i["kind"] == "number").unwrap();
    assert_eq!(number["verdict"], "cannot_verify");
    assert!(number["detail"].as_str().unwrap().contains("有效证据卡"));
    let cite = items.iter().find(|i| i["kind"] == "citation_p").unwrap();
    assert_eq!(cite["verdict"], "cannot_verify");
    assert!(cite["detail"].as_str().unwrap().contains("无法读取"));
}

#[test]
fn researchmap_generate_topics_methods_gaps_and_counts() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Research map");
    let paper_a = import_paper(
        &tc,
        &project,
        "Sleep restriction and cognition",
        &["Alice Sleep"],
        2024,
        "We randomized 120 adults. The intervention significantly improved working memory.",
    );
    let paper_b = import_paper(
        &tc,
        &project,
        "A cohort of older adults",
        &["Bob Cohort"],
        2022,
        "This cohort study followed 300 patients. No significant difference was found.",
    );
    set_tags(&tc, &project, &paper_a, &["sleep"]);
    set_tags(&tc, &project, &paper_b, &["sleep", "aging"]);
    tc.ok(
        "analysis.save",
        sample_analysis(&paper_a, &project, "rct", "supports"),
    );
    tc.ok(
        "analysis.save",
        sample_analysis(&paper_b, &project, "cohort", "refutes"),
    );

    let passage_id = sync_and_first_passage(&tc, &project, "randomized");
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    tc.ok(
        "glossary.add",
        json!({ "projectId": project, "term": "浊度", "definition": "浑浊程度" }),
    );
    tc.ok(
        "notes.create",
        json!({ "projectId": project, "title": "笔记一", "body": "内容" }),
    );

    let draft = create_draft(
        &tc,
        &project,
        "地图样稿",
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "干预改善了工作记忆。\n\n干预改善了工作记忆。"
        }]),
    );
    let support_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        0,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "support",
    );
    let contradict_id = create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        1,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "contradict",
    );

    let generated = tc.ok(
        "researchmap.generate",
        json!({ "projectId": project, "label": "  初稿  " }),
    );
    let map = &generated["map"];
    assert_eq!(map["schema"], "sciark-researchmap@1");
    assert_eq!(map["label"], "初稿");
    assert_eq!(map["draftId"], draft.as_str());
    assert!(map["revision"].as_i64().unwrap() >= 1);
    assert_eq!(map["topics"].as_array().unwrap().len(), 1);
    let topic = &map["topics"][0];
    assert_eq!(topic["topic"], "sleep");
    assert_eq!(topic["paperCount"], 2);
    assert_eq!(topic["analyzed"], 2);
    assert_eq!(topic["missingAnalysis"], 0);
    assert_eq!(topic["stances"]["supports"], 1);
    assert_eq!(topic["stances"]["refutes"], 1);
    assert_eq!(topic["stances"]["unclear"], 0);
    assert_eq!(topic["designs"], json!(["cohort", "rct"]));
    assert_eq!(topic["methods"], json!(["randomized trial", "问卷"]));
    assert_eq!(topic["populations"], json!(["adults", "n = 120"]));
    assert_eq!(topic["evidenceCount"], 1);
    assert_eq!(topic["activeEvidence"], 1);
    assert_eq!(topic["claimCount"], 2);
    assert_eq!(topic["papers"].as_array().unwrap().len(), 2);
    let first_paper = topic["papers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["paperId"] == paper_a.as_str())
        .expect("paper a in topic");
    assert_eq!(first_paper["stance"], "supports");
    assert_eq!(first_paper["design"], "rct");
    assert_eq!(first_paper["year"], 2024);

    let methods = map["methods"].as_array().unwrap();
    assert_eq!(methods.len(), 2);
    let method_names: Vec<&str> = methods
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert!(method_names.contains(&"randomized trial"));
    assert!(method_names.contains(&"问卷"));
    let populations = map["populations"].as_array().unwrap();
    let population_names: Vec<&str> = populations
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(population_names.contains(&"adults"));
    assert!(population_names.contains(&"n = 120"));
    let adults = populations
        .iter()
        .find(|p| p["name"] == "adults")
        .unwrap_or_else(|| panic!("populations: {populations:?}"));
    assert_eq!(adults["count"], 2);
    assert_eq!(adults["paperIds"].as_array().unwrap().len(), 2);

    assert_eq!(map["gaps"].as_array().unwrap().len(), 0);
    let evidence_gaps = map["evidenceGaps"].as_array().unwrap();
    assert_eq!(evidence_gaps.len(), 1);
    assert_eq!(evidence_gaps[0]["kind"], "pending_claims");
    assert!(evidence_gaps[0]["detail"]
        .as_str()
        .unwrap()
        .contains("2 条"));

    let controversies = map["controversies"].as_array().unwrap();
    assert_eq!(controversies.len(), 1);
    assert_eq!(controversies[0]["claimText"], "干预改善了工作记忆");
    assert_eq!(
        controversies[0]["supports"][0]["claimId"],
        support_id.as_str()
    );
    assert_eq!(
        controversies[0]["contradicts"][0]["claimId"],
        contradict_id.as_str()
    );

    let counts = &map["counts"];
    assert_eq!(counts["papers"], 2);
    assert_eq!(counts["analyzed"], 2);
    assert_eq!(counts["missingAnalysis"], 0);
    assert_eq!(counts["evidence"], 1);
    assert_eq!(counts["activeEvidence"], 1);
    assert_eq!(counts["staleEvidence"], 0);
    assert_eq!(counts["claims"], 2);
    assert_eq!(counts["acceptedClaims"], 0);
    assert_eq!(counts["pendingClaims"], 2);
    assert_eq!(counts["materials"], 0);
    assert_eq!(counts["notes"], 1);
    assert_eq!(counts["glossaryTerms"], 1);

    // Determinism ignoring generatedAt.
    let again = tc.ok(
        "researchmap.generate",
        json!({ "projectId": project, "label": "初稿" }),
    );
    assert_eq!(strip_generated(generated.clone()), strip_generated(again));
}

#[test]
fn researchmap_save_list_get_delete_and_stable_content_hash() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Snapshots");
    import_paper(
        &tc,
        &project,
        "Paper A",
        &["A. Author"],
        2020,
        "We randomized 60 adults.",
    );
    let first = tc.ok(
        "researchmap.save",
        json!({ "projectId": project, "label": "第一次" }),
    );
    let first_meta = &first["snapshot"];
    let first_id = first_meta["id"].as_str().unwrap().to_string();
    assert_eq!(first_meta["projectId"], project.as_str());
    assert_eq!(first_meta["label"], "第一次");
    assert_eq!(first_meta["draftId"], "");
    assert_eq!(first_meta["revision"], 0);
    assert_eq!(first_meta["contentHash"].as_str().unwrap().len(), 64);
    assert_eq!(first_meta["counts"]["papers"], 1);
    assert!(first_meta["createdAt"].as_str().is_some());

    // Identical state, different label -> same content hash (label excluded).
    let second = tc.ok(
        "researchmap.save",
        json!({ "projectId": project, "label": "重命名" }),
    );
    let second_meta = &second["snapshot"];
    assert_eq!(first_meta["contentHash"], second_meta["contentHash"]);
    assert_ne!(first_meta["id"], second_meta["id"]);

    let listed = tc.ok("researchmap.list", json!({ "projectId": project }));
    let snapshots = listed["snapshots"].as_array().unwrap();
    assert_eq!(snapshots.len(), 2);
    // Newest first (ids distinct; insert order has increasing created_at).
    assert_eq!(snapshots[1]["id"], first_meta["id"]);
    let limited = tc.ok(
        "researchmap.list",
        json!({ "projectId": project, "limit": 1 }),
    );
    assert_eq!(limited["snapshots"].as_array().unwrap().len(), 1);

    let fetched = tc.ok(
        "researchmap.get",
        json!({ "projectId": project, "id": first_id }),
    );
    let snapshot = &fetched["snapshot"];
    assert_eq!(snapshot["id"], first_id.as_str());
    assert_eq!(snapshot["contentHash"], first_meta["contentHash"]);
    assert_eq!(snapshot["payload"]["schema"], "sciark-researchmap@1");
    assert_eq!(snapshot["payload"]["counts"], snapshot["counts"]);
    assert_eq!(snapshot["payload"]["topics"][0]["topic"], "未归类");

    // Unknown ids are not_found.
    assert_eq!(
        tc.err(
            "researchmap.get",
            json!({ "projectId": project, "id": "nope" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "researchmap.delete",
            json!({ "projectId": project, "id": "nope" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err(
            "researchmap.diff",
            json!({ "projectId": project, "fromId": first_id, "toId": "nope" })
        ),
        "not_found"
    );

    let deleted = tc.ok(
        "researchmap.delete",
        json!({ "projectId": project, "id": first_id }),
    );
    assert_eq!(deleted["deleted"], true);
    assert_eq!(
        tc.err(
            "researchmap.get",
            json!({ "projectId": project, "id": first_id })
        ),
        "not_found"
    );
    let listed = tc.ok("researchmap.list", json!({ "projectId": project }));
    assert_eq!(listed["snapshots"].as_array().unwrap().len(), 1);

    // A second project cannot see this project's snapshots.
    let other = new_project(&tc, "Other");
    let other_list = tc.ok("researchmap.list", json!({ "projectId": other }));
    assert_eq!(other_list["snapshots"].as_array().unwrap().len(), 0);
    assert_eq!(
        tc.err(
            "researchmap.get",
            json!({ "projectId": other, "id": second_meta["id"] })
        ),
        "not_found"
    );
}

#[test]
fn researchmap_diff_reports_topic_method_gap_controversy_and_count_changes() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Diff");
    let paper_a = import_paper(
        &tc,
        &project,
        "Sleep restriction and cognition",
        &["Alice Sleep"],
        2024,
        "We randomized 120 adults. The intervention significantly improved working memory.",
    );
    set_tags(&tc, &project, &paper_a, &["sleep"]);
    tc.ok(
        "analysis.save",
        sample_analysis(&paper_a, &project, "rct", "supports"),
    );
    let baseline = tc.ok(
        "researchmap.save",
        json!({ "projectId": project, "label": "基线" }),
    );
    let from_id = baseline["snapshot"]["id"].as_str().unwrap().to_string();

    // Same state -> sameContent true, empty diff.
    let duplicate = tc.ok(
        "researchmap.save",
        json!({ "projectId": project, "label": "基线副本" }),
    );
    let dup_id = duplicate["snapshot"]["id"].as_str().unwrap().to_string();
    let same = tc.ok(
        "researchmap.diff",
        json!({ "projectId": project, "fromId": from_id, "toId": dup_id }),
    );
    assert_eq!(same["schema"], "sciark-researchmap-diff@1");
    assert_eq!(same["sameContent"], true);
    assert!(same["topicsAdded"].as_array().unwrap().is_empty());
    assert!(same["topicsRemoved"].as_array().unwrap().is_empty());
    assert!(same["topicChanges"].as_array().unwrap().is_empty());
    assert!(same["controversiesAdded"].as_array().unwrap().is_empty());
    assert!(same["gapsAdded"].as_array().unwrap().is_empty());
    assert_eq!(same["counts"].as_array().unwrap().len(), 12);

    // Change state: add a paper in a new topic, a second analysis for sleep with a new method,
    // evidence cards and a claim conflict.
    let paper_b = import_paper(
        &tc,
        &project,
        "Melatonin timing",
        &["Bob Melatonin"],
        2023,
        "A cohort study of 80 older adults.",
    );
    set_tags(&tc, &project, &paper_b, &["melatonin"]);
    let mut analysis_a = sample_analysis(&paper_a, &project, "rct", "supports");
    analysis_a["analysis"]["methods"] = json!(["randomized trial", "new method"]);
    analysis_a["analysis"]["stance"] = json!("mixed");
    tc.ok("analysis.save", analysis_a);
    tc.ok(
        "analysis.save",
        sample_analysis(&paper_b, &project, "cohort", "supports"),
    );

    let passage_id = sync_and_first_passage(&tc, &project, "randomized");
    let card = tc.ok(
        "evidence.create",
        json!({ "projectId": project, "passageId": passage_id }),
    );
    let card_id = card["id"].as_str().unwrap().to_string();
    let draft = create_draft(
        &tc,
        &project,
        "差异稿",
        json!([{
            "key": "intro",
            "title": "引言",
            "content": "干预改善了工作记忆。\n\n干预改善了工作记忆。"
        }]),
    );
    create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        0,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "support",
    );
    create_claim(
        &tc,
        &project,
        &draft,
        "intro",
        1,
        "干预改善了工作记忆",
        &passage_id,
        Some(&card_id),
        "contradict",
    );
    tc.ok(
        "glossary.add",
        json!({ "projectId": project, "term": "睡眠", "definition": "休息状态" }),
    );

    let after = tc.ok(
        "researchmap.save",
        json!({ "projectId": project, "label": "进展" }),
    );
    let to_id = after["snapshot"]["id"].as_str().unwrap().to_string();
    assert_ne!(
        baseline["snapshot"]["contentHash"],
        after["snapshot"]["contentHash"]
    );

    let diff = tc.ok(
        "researchmap.diff",
        json!({ "projectId": project, "fromId": from_id, "toId": to_id }),
    );
    assert_eq!(diff["sameContent"], false);
    assert_eq!(diff["from"]["id"], from_id.as_str());
    assert_eq!(diff["to"]["id"], to_id.as_str());
    assert_eq!(diff["topicsAdded"], json!(["melatonin"]));
    assert!(diff["topicsRemoved"].as_array().unwrap().is_empty());

    let changes = diff["topicChanges"].as_array().unwrap();
    let sleep_change = changes
        .iter()
        .find(|change| change["topic"] == "sleep")
        .expect("sleep topic change");
    assert_eq!(sleep_change["change"], "changed");
    let field_names: Vec<&str> = sleep_change["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field["name"].as_str().unwrap())
        .collect();
    assert!(field_names.contains(&"supports"));
    assert!(field_names.contains(&"mixed"));
    assert!(field_names.contains(&"methods"));
    assert!(field_names.contains(&"activeEvidence"));
    let mixed_field = sleep_change["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["name"] == "mixed")
        .unwrap();
    assert_eq!(mixed_field["before"], 0);
    assert_eq!(mixed_field["after"], 1);
    let added_change = changes
        .iter()
        .find(|change| change["topic"] == "melatonin")
        .expect("melatonin added");
    assert_eq!(added_change["change"], "added");

    assert_eq!(diff["methodsAdded"], json!(["new method"]));
    assert!(diff["methodsRemoved"].as_array().unwrap().is_empty());
    assert!(!diff["gapsAdded"].as_array().unwrap().is_empty());
    assert_eq!(diff["controversiesAdded"].as_array().unwrap().len(), 1);
    assert!(diff["controversiesRemoved"].as_array().unwrap().is_empty());

    let counts: Vec<&Value> = diff["counts"].as_array().unwrap().iter().collect();
    let diff_count = |name: &str| -> (i64, i64) {
        let entry = counts
            .iter()
            .find(|count| count["name"] == name)
            .unwrap_or_else(|| panic!("missing count {name}"));
        (
            entry["before"].as_i64().unwrap(),
            entry["after"].as_i64().unwrap(),
        )
    };
    assert_eq!(diff_count("papers"), (1, 2));
    assert_eq!(diff_count("evidence"), (0, 1));
    assert_eq!(diff_count("claims"), (0, 2));
    assert_eq!(diff_count("glossaryTerms"), (0, 1));

    let summary = diff["summary"].as_str().unwrap();
    assert!(summary.contains("主题 +1"), "{summary}");
    assert!(summary.contains("方法 +1"), "{summary}");
    assert!(summary.contains("争议 +1"), "{summary}");
}

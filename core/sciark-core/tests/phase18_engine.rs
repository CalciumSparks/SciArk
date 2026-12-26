//! Phase 18 (0.42.0) integration tests: verifiable extraction tables, 2-hop citation traversal,
//! consensus meter, and deterministic lexical rerank fallback.

mod common;

use common::TestCore;
use serde_json::json;

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

#[test]
fn extraction_table_verifies_quotes_and_exports_csv() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Extraction Matrix");

    let table = tc.ok(
        "extract.table.create",
        json!({ "projectId": project, "title": "系统综述抽取表", "columns": ["样本量", "方法"] }),
    );
    let tid = table["id"].as_str().unwrap().to_string();

    // Missing quote/passage marks cell unverified.
    let c1 = tc.ok(
        "extract.table.setCell",
        json!({
            "projectId": project,
            "tableId": tid,
            "paperId": "p1",
            "columnName": "样本量",
            "value": "n=120",
            "status": "extracted"
        }),
    );
    assert_eq!(c1["verified"], false);

    // Explicit not_reported is honestly verified.
    let c2 = tc.ok(
        "extract.table.setCell",
        json!({
            "projectId": project,
            "tableId": tid,
            "paperId": "p1",
            "columnName": "方法",
            "value": "未报告",
            "status": "not_reported"
        }),
    );
    assert_eq!(c2["verified"], true);

    let verify = tc.ok(
        "extract.table.verify",
        json!({ "projectId": project, "tableId": tid }),
    );
    assert_eq!(verify["verified"], 1);
    assert_eq!(verify["unverified"], 1);

    let csv = tc.ok(
        "extract.table.exportCsv",
        json!({ "projectId": project, "tableId": tid }),
    );
    assert!(csv["csv"].as_str().unwrap().contains("n=120"));
}

#[test]
fn citation_traversal_consensus_and_rerank_fallback() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Citation Graph");

    tc.ok(
        "citations.graph.upsert",
        json!({ "projectId": project, "fromPaperKey": "A", "toPaperKey": "B" }),
    );
    tc.ok(
        "citations.graph.upsert",
        json!({ "projectId": project, "fromPaperKey": "B", "toPaperKey": "C" }),
    );
    let trav = tc.ok(
        "citations.graph.traverse",
        json!({ "projectId": project, "seedPaperKey": "A", "maxHops": 2 }),
    );
    assert_eq!(trav["nodes"].as_array().unwrap().len(), 3);

    let meter = tc.ok("citations.graph.consensus", json!({ "projectId": project }));
    assert_eq!(meter["total"], 0);

    let status = tc.ok("rerank.status", json!({}));
    assert_eq!(status["activeEngine"], "deterministic-lexical-fallback");
    let ranked = tc.ok(
        "rerank.score",
        json!({ "query": "microplastic rainfall", "candidates": ["unrelated note", "microplastic rainfall flux"] }),
    );
    assert_eq!(ranked["ranked"][0]["index"], 1);
}

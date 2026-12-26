//! Phase 17 (0.41.0) integration tests: PDF parser adapters, bbox anchors, and Web Clipper.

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
fn pdf_parsers_bbox_round_trip_and_bounds_validation() {
    let tc = TestCore::new();
    let project = new_project(&tc, "PDF bbox");

    let parsers = tc.ok("pdf.parsers", json!({}));
    assert_eq!(parsers["defaultFallback"], "lopdf-builtin");
    assert_eq!(parsers["parsers"].as_array().unwrap().len(), 4);

    let err = tc.err(
        "pdf.ingestStructured",
        json!({
            "projectId": project,
            "paperId": "p1",
            "parserId": "docling-local",
            "blocks": [{ "passageId": "ps1", "page": 2, "bbox": [0.1, 0.2, 1.5, 0.8] }]
        }),
    );
    assert_eq!(err, "invalid_params");

    let ok = tc.ok(
        "pdf.ingestStructured",
        json!({
            "projectId": project,
            "paperId": "p1",
            "parserId": "mineru-local",
            "blocks": [{ "passageId": "ps1", "page": 3, "bbox": [0.1, 0.2, 0.9, 0.45], "kind": "formula", "text": "E=mc^2" }]
        }),
    );
    assert_eq!(ok["storedBlocks"], 1);

    let located = tc.ok(
        "evidence.locateBbox",
        json!({ "projectId": project, "passageId": "ps1" }),
    );
    assert_eq!(located["page"], 3);
    assert_eq!(located["kind"], "formula");
}

#[test]
fn web_clipper_pair_and_ingest_adds_metadata_only() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Clipper");

    let pair = tc.ok(
        "clipper.pair",
        json!({ "projectId": project, "label": "Edge MV3" }),
    );
    let token = pair["token"].as_str().unwrap().to_string();
    assert_eq!(pair["loopbackOnly"], true);

    let bad = tc.err(
        "clipper.ingest",
        json!({ "token": "wrong", "title": "Paper" }),
    );
    assert_eq!(bad, "not_found");

    let res = tc.ok(
        "clipper.ingest",
        json!({
            "token": token,
            "title": "Clipped Open Paper",
            "doi": "10.1000/clipped",
            "authors": ["Alice"],
            "year": 2026
        }),
    );
    assert_eq!(res["ingested"], true);
    let list = tc.ok("papers.list", json!({ "projectId": project }));
    assert_eq!(list["total"], 1);
}

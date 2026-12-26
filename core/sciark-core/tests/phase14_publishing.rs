//! Phase 14 (0.38.0) integration tests.

mod common;

use common::TestCore;
use serde_json::json;
use sha2::{Digest, Sha256};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reference_styles_and_render_cover_all_5_styles() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Ref styles");

    tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [{ "title": "Ocean Plastic", "authors": ["Li Wei"], "year": 2024 }]
        }),
    );

    let styles = tc.ok("reference.styles", json!({}));
    assert_eq!(styles["styles"].as_array().unwrap().len(), 5);

    for style in [
        "numeric-brackets",
        "author-date-apa",
        "gb-t-7714",
        "ieee",
        "mla-9",
    ] {
        let rendered = tc.ok(
            "reference.render",
            json!({ "projectId": project, "style": style }),
        );
        assert!(rendered["output"]
            .as_str()
            .unwrap()
            .contains("Ocean Plastic"));
    }
}

#[test]
fn suggest_scope_batch_apply_export_letter_and_figure_eval() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Publishing");

    let original = "随着社会的发展，微塑料问题凸显。";
    let draft = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "投稿稿件",
                "sections": [{ "key": "intro", "title": "引言", "content": original }]
            }
        }),
    );
    let did = draft["id"].as_str().unwrap().to_string();

    let scope = tc.ok(
        "editor.suggestScope",
        json!({ "projectId": project, "draftId": did }),
    );
    assert!(!scope["suggestions"].as_array().unwrap().is_empty());

    // Wrong hash aborts atomically.
    let err = tc.err(
        "editor.batchApply",
        json!({
            "projectId": project,
            "draftId": did,
            "items": [{ "sectionKey": "intro", "blockIndex": 0, "expectedHash": "deadbeef", "newText": "x" }]
        }),
    );
    assert_eq!(err, "conflict");

    let ok_apply = tc.ok(
        "editor.batchApply",
        json!({
            "projectId": project,
            "draftId": did,
            "items": [{ "sectionKey": "intro", "blockIndex": 0, "expectedHash": sha256_hex(original), "newText": "近年观测显示微塑料检出率上升。" }]
        }),
    );
    assert_eq!(ok_apply["applied"], 1);

    let exported = tc.ok(
        "drafts.export",
        json!({ "projectId": project, "draftId": did, "format": "docx" }),
    );
    assert!(std::path::Path::new(exported["path"].as_str().unwrap()).is_file());

    let letter = tc.ok(
        "letter.draft",
        json!({ "projectId": project, "kind": "cover", "journal": "Env Sci" }),
    );
    assert_eq!(letter["authorConfirmationRequired"], true);

    let fig = tc.ok(
        "figure.save",
        json!({ "projectId": project, "figureKey": "fig1", "title": "分布图" }),
    )["figure"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let lib = tc.ok("figure.library", json!({ "projectId": project }));
    assert_eq!(lib["figures"].as_array().unwrap().len(), 1);
    let eval = tc.ok(
        "figure.evaluate",
        json!({ "projectId": project, "figureId": fig }),
    );
    assert_eq!(eval["checks"].as_array().unwrap().len(), 3);
}

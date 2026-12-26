//! Phase 11 (0.35.0) integration tests: SRS practice decks and block-level note suggestions.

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
fn practice_deck_generates_idempotently_and_schedules_srs() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Practice SRS");

    tc.ok(
        "glossary.add",
        json!({
            "projectId": project,
            "term": "微塑料",
            "definition": "粒径小于 5 毫米的塑料颗粒"
        }),
    );

    let gen1 = tc.ok("practice.deck.generate", json!({ "projectId": project }));
    assert_eq!(gen1["created"], 1);
    let gen2 = tc.ok("practice.deck.generate", json!({ "projectId": project }));
    assert_eq!(gen2["created"], 0);
    assert_eq!(gen2["skipped"], 1);

    let due = tc.ok("practice.due", json!({ "projectId": project }));
    let card_id = due["cards"][0]["id"].as_str().unwrap().to_string();

    let att = tc.ok(
        "practice.attempt",
        json!({ "projectId": project, "cardId": card_id, "rating": "good" }),
    );
    assert_eq!(att["intervalDays"], 3);

    let att2 = tc.ok(
        "practice.attempt",
        json!({ "projectId": project, "cardId": card_id, "rating": "again" }),
    );
    assert_eq!(att2["intervalDays"], 1);
    assert_eq!(att2["lapses"], 1);

    let stats = tc.ok("practice.stats", json!({ "projectId": project }));
    assert_eq!(stats["total"], 1);
    assert_eq!(stats["attempts"], 2);
}

#[test]
fn note_block_suggestion_applies_and_detects_stale_blocks() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Note blocks");

    let note = tc.ok(
        "notes.create",
        json!({
            "projectId": project,
            "title": "实验记录",
            "body": "第一段原始文本。\n\n第二段内容保持不变。"
        }),
    )["note"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let sugg = tc.ok(
        "notes.suggestEdit",
        json!({ "projectId": project, "noteId": note, "blockIndex": 0 }),
    );
    let sugg_id = sugg["id"].as_str().unwrap().to_string();
    let applied = tc.ok(
        "notes.applyBlockSuggestion",
        json!({ "projectId": project, "suggestionId": sugg_id }),
    );
    assert_eq!(applied["applied"], true);

    let sugg2 = tc.ok(
        "notes.suggestEdit",
        json!({ "projectId": project, "noteId": note, "blockIndex": 0 }),
    );
    let sugg2_id = sugg2["id"].as_str().unwrap().to_string();
    tc.ok(
        "notes.update",
        json!({ "projectId": project, "id": note, "body": "用户已手动改写第一段。\n\n第二段内容保持不变。" }),
    );
    let err = tc.err(
        "notes.applyBlockSuggestion",
        json!({ "projectId": project, "suggestionId": sugg2_id }),
    );
    assert_eq!(err, "conflict");
}

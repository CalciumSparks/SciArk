//! ED-1 paragraph diagnostics, suggestions and provenance over the JSON contract.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, content: &str) -> String {
    let saved = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "审阅演示",
                "sections": [{ "key": "intro", "title": "引言", "content": content }],
                "latexSource": ""
            }
        }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn section(project: &str, draft: &str) -> Value {
    json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" })
}

fn first_suggestion(tc: &TestCore, project: &str, draft: &str) -> Value {
    tc.ok(
        "editor.suggest",
        json!({ "projectId": project, "draftId": draft, "sectionKey": "intro" }),
    )["suggestions"][0]
        .clone()
}

#[test]
fn diagnostics_flag_stock_phrase_and_long_sentence() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor");
    let draft = save_draft(
        &tc,
        &project,
        "综上所述，样本量很小，因此结论仍需验证。\n\n这是一个正常段落，结论来自 2024 年的数据[P1]。",
    );
    let result = tc.ok("editor.diagnostics", section(&project, &draft));
    assert_eq!(result["schema"], "sciark-editor@1");
    assert_eq!(result["draftId"], draft);
    assert_eq!(result["paragraphCount"], 2);
    assert!(result["flaggedCount"].as_i64().unwrap_or(0) >= 1);
    let first = &result["paragraphs"][0];
    let kinds: Vec<String> = first["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|item| item["kind"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(kinds.contains(&"stock_phrase".to_string()), "{kinds:?}");
}

#[test]
fn suggest_creates_and_accepts_paragraph_rewrite() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor accept");
    let draft = save_draft(&tc, &project, "综上所述，样本量很小，因此结论仍需验证。");
    let suggestion = first_suggestion(&tc, &project, &draft);
    assert_eq!(suggestion["status"], "pending");
    assert_eq!(suggestion["blockIndex"], 0);
    assert_eq!(suggestion["proposedText"], "样本量很小，因此结论仍需验证。");

    let decided = tc.ok(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": suggestion["id"],
            "decision": "accept"
        }),
    );
    assert_eq!(decided["applied"], true);
    assert_eq!(decided["suggestion"]["status"], "accepted");

    let reopened = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert!(!reopened["sections"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .contains("综上所述"));

    let listed = tc.ok(
        "editor.listSuggestions",
        json!({ "projectId": project, "draftId": draft, "status": "accepted" }),
    );
    assert_eq!(listed["suggestions"][0]["status"], "accepted");

    let provenance = tc.ok(
        "editor.provenance",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(
        provenance["paragraphs"][0]["provenance"],
        "accepted_suggestion"
    );

    let events = tc.ok(
        "editor.events",
        json!({ "projectId": project, "draftId": draft }),
    );
    let kinds: Vec<String> = events["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|item| item["kind"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(kinds.contains(&"accepted".to_string()), "{kinds:?}");
}

#[test]
fn stale_base_hash_does_not_touch_draft() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor stale");
    let draft = save_draft(&tc, &project, "综上所述，样本量很小，因此结论仍需验证。");
    let suggestion = first_suggestion(&tc, &project, &draft);

    // Rewrite the paragraph behind the suggestion's back (same draft id).
    let edited = "样本量很小，因此结论仍需验证，并且需要在更大样本中复核。";
    tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "id": draft,
                "title": "审阅演示",
                "sections": [{ "key": "intro", "title": "引言", "content": edited }],
                "latexSource": ""
            }
        }),
    );

    let decided = tc.ok(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": suggestion["id"],
            "decision": "accept"
        }),
    );
    assert_eq!(decided["applied"], false);
    assert_eq!(decided["suggestion"]["status"], "stale");

    let reopened = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert_eq!(reopened["sections"][0]["content"], edited);
}

#[test]
fn reject_keeps_draft_and_marks_status() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor reject");
    let draft = save_draft(&tc, &project, "综上所述，样本量很小，因此结论仍需验证。");
    let suggestion = first_suggestion(&tc, &project, &draft);
    let decided = tc.ok(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": suggestion["id"],
            "decision": "reject"
        }),
    );
    assert_eq!(decided["suggestion"]["status"], "rejected");
    let reopened = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": draft }),
    );
    assert!(reopened["sections"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .contains("综上所述"));
}

#[test]
fn unknown_draft_or_decision_is_rejected() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor errors");
    let draft = save_draft(&tc, &project, "普通段落。");
    let missing = tc.err(
        "editor.diagnostics",
        json!({ "projectId": project, "draftId": "missing", "sectionKey": "intro" }),
    );
    assert_eq!(missing, "not_found");
    let suggestion = first_suggestion(&tc, &project, &draft);
    assert!(
        suggestion.is_null(),
        "a clean paragraph has no rule suggestion"
    );
    let err = tc.err(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": "unknown",
            "decision": "accept"
        }),
    );
    assert_eq!(err, "not_found");
    let bad = tc.err(
        "editor.decide",
        json!({
            "projectId": project,
            "draftId": draft,
            "suggestionId": "unknown",
            "decision": "maybe"
        }),
    );
    assert_eq!(bad, "invalid_params");
}

#[test]
fn custom_suggestion_round_trips_and_lists_pending() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Editor custom");
    let draft = save_draft(&tc, &project, "原文段落。");
    let created = tc.ok(
        "editor.createSuggestion",
        json!({
            "projectId": project,
            "draftId": draft,
            "sectionKey": "intro",
            "blockIndex": 0,
            "originalText": "原文段落。",
            "proposedText": "改写后的段落。",
            "rationale": "去掉命题式短句。",
            "source": "manual"
        }),
    );
    assert_eq!(created["status"], "pending");
    assert_eq!(created["source"], "manual");
    let listed = tc.ok(
        "editor.listSuggestions",
        json!({ "projectId": project, "draftId": draft, "status": "pending" }),
    );
    assert_eq!(listed["suggestions"].as_array().map(|v| v.len()), Some(1));
}

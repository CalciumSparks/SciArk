//! Phase 13 (0.37.0) integration tests.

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
fn chat_sessions_round_trip_and_usage_summary_includes_daily_and_recent() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Chat & Usage");

    let s = tc.ok(
        "chat.session.create",
        json!({ "projectId": project, "title": "文献问答", "mode": "answer" }),
    );
    let sid = s["id"].as_str().unwrap().to_string();
    tc.ok(
        "chat.session.append",
        json!({ "projectId": project, "sessionId": sid, "role": "user", "content": "主要结论是什么？" }),
    );
    let loaded = tc.ok(
        "chat.session.get",
        json!({ "projectId": project, "sessionId": sid }),
    );
    assert_eq!(loaded["messages"].as_array().unwrap().len(), 1);
    tc.ok(
        "chat.session.delete",
        json!({ "projectId": project, "sessionId": sid }),
    );

    tc.ok(
        "ai.usage.record",
        json!({ "projectId": project, "taskId": "copilot.answer", "modelId": "m1", "promptTokens": 100, "completionTokens": 50 }),
    );
    let summary = tc.ok("ai.usage.summary", json!({ "projectId": project }));
    assert_eq!(summary["totalTokens"], 150);
    assert_eq!(summary["avgTokensPerCall"], 150.0);
    assert!(!summary["daily"].as_array().unwrap().is_empty());
    assert_eq!(summary["recent"].as_array().unwrap().len(), 1);
}

#[test]
fn paper_update_merge_redaction_and_print_html() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Paper Governance");

    let imported = tc.ok(
        "papers.import",
        json!({
            "projectId": project,
            "records": [
                { "title": "Paper A", "authors": ["Alice"], "year": 2024, "tags": ["t1"] },
                { "title": "Paper B", "authors": ["Bob"], "year": 2023, "tags": ["t2"] }
            ]
        }),
    );
    assert_eq!(imported["imported"], 2);
    let list = tc.ok("papers.list", json!({ "projectId": project }));
    let p1 = list["papers"][0]["id"].as_str().unwrap().to_string();
    let p2 = list["papers"][1]["id"].as_str().unwrap().to_string();

    tc.ok(
        "papers.update",
        json!({ "projectId": project, "id": p1, "venue": "Nature Test" }),
    );
    let merged = tc.ok(
        "papers.merge",
        json!({ "projectId": project, "keepId": p1, "duplicateId": p2 }),
    );
    assert_eq!(merged["merged"], true);
    let after = tc.ok("papers.list", json!({ "projectId": project }));
    assert_eq!(after["total"], 1);

    tc.ok("redaction.save", json!({ "terms": ["机密项目X", "张三"] }));
    let red = tc.ok("redaction.get", json!({}));
    assert_eq!(red["count"], 2);

    let draft = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "打印稿 <script>x</script>",
                "sections": [{ "key": "intro", "title": "引言", "content": "第一段。\n\n第二段。" }]
            }
        }),
    );
    let did = draft["id"].as_str().unwrap().to_string();
    let printed = tc.ok(
        "drafts.exportPrintHtml",
        json!({ "projectId": project, "draftId": did }),
    );
    assert_eq!(printed["scriptFree"], true);
    assert!(!printed["html"].as_str().unwrap().contains("<script>"));
}

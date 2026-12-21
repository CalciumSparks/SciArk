//! AI usage ledger and daily token budget over the public RPC surface.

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
fn usage_record_validates_and_summarizes_by_task_and_model() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Usage");
    let other = new_project(&tc, "Other");

    let first = tc.ok(
        "ai.usage.record",
        json!({
            "projectId": project,
            "taskId": "copilot.answer",
            "version": "1",
            "modelId": "profile-a:deepseek-chat",
            "promptTokens": 120,
            "completionTokens": 30,
            "elapsedMs": 850,
            "outcome": "ok"
        }),
    );
    assert_eq!(first["schema"], "sciark-ai-usage@1");
    assert_eq!(first["totalTokens"], 150);

    tc.ok(
        "ai.usage.record",
        json!({
            "projectId": project,
            "taskId": "review.paragraph",
            "version": "1",
            "modelId": "profile-a:deepseek-chat",
            "promptTokens": 200,
            "completionTokens": 50,
            "totalTokens": 260,
            "elapsedMs": 200,
            "outcome": "ok"
        }),
    );
    tc.ok(
        "ai.usage.record",
        json!({
            "projectId": project,
            "taskId": "copilot.answer",
            "modelId": "profile-b:local",
            "promptTokens": 10,
            "completionTokens": 0,
            "outcome": "cancelled"
        }),
    );
    // Global (no project) usage is counted in the global summary but not in a project summary.
    tc.ok(
        "ai.usage.record",
        json!({ "taskId": "copilot.answer", "modelId": "profile-c", "promptTokens": 7, "completionTokens": 3 }),
    );
    tc.ok(
        "ai.usage.record",
        json!({
            "projectId": other,
            "taskId": "copilot.answer",
            "modelId": "profile-a:deepseek-chat",
            "promptTokens": 5,
            "completionTokens": 5
        }),
    );

    let summary = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(summary["schema"], "sciark-ai-usage@1");
    assert_eq!(summary["calls"], 3);
    assert_eq!(summary["promptTokens"], 330);
    assert_eq!(summary["completionTokens"], 80);
    assert_eq!(summary["totalTokens"], 420);
    assert_eq!(summary["elapsedMs"], 1050);
    let by_task = summary["byTask"].as_array().unwrap();
    assert_eq!(by_task.len(), 2);
    assert_eq!(by_task[0]["taskId"], "review.paragraph");
    assert_eq!(by_task[0]["totalTokens"], 260);
    assert_eq!(by_task[1]["taskId"], "copilot.answer");
    assert_eq!(by_task[1]["calls"], 2);
    assert_eq!(by_task[1]["totalTokens"], 160);
    let by_model = summary["byModel"].as_array().unwrap();
    assert_eq!(by_model.len(), 2);
    assert_eq!(by_model[0]["modelId"], "profile-a:deepseek-chat");
    assert_eq!(by_model[0]["totalTokens"], 410);

    let global = tc.ok("ai.usage.summary", json!({}));
    assert_eq!(global["calls"], 5);
    assert_eq!(global["totalTokens"], 440);

    // A future lower bound selects nothing.
    let empty = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2999-01-01T00:00:00Z" }),
    );
    assert_eq!(empty["calls"], 0);
    assert_eq!(empty["totalTokens"], 0);

    assert_eq!(
        tc.err(
            "ai.usage.record",
            json!({ "projectId": "missing", "taskId": "copilot.answer" })
        ),
        "not_found"
    );
    assert_eq!(
        tc.err("ai.usage.summary", json!({ "projectId": "missing" })),
        "not_found"
    );
}

#[test]
fn usage_record_rejects_bad_values() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Usage validation");
    for params in [
        json!({ "taskId": "" }),
        json!({ "taskId": "x".repeat(81) }),
        json!({ "taskId": "copilot.answer", "promptTokens": -1 }),
        json!({ "taskId": "copilot.answer", "totalTokens": -1 }),
        json!({ "taskId": "copilot.answer", "totalTokens": 2_000_000_000_i64 }),
        json!({ "taskId": "copilot.answer", "elapsedMs": 3_600_001 }),
        json!({ "taskId": "copilot.answer", "outcome": "unknown" }),
        json!({ "taskId": "copilot.answer", "modelId": "m".repeat(161) }),
        json!({ "projectId": project, "taskId": "copilot.answer", "version": "v".repeat(41) }),
    ] {
        assert_eq!(tc.err("ai.usage.record", params), "invalid_params");
    }

    let recorded = tc.ok(
        "ai.usage.record",
        json!({
            "projectId": project,
            "taskId": "copilot.answer",
            "modelId": "m",
            "promptTokens": 120,
            "completionTokens": 30,
            "totalTokens": 149
        }),
    );
    assert_eq!(recorded["totalTokens"], 150);
    let summary = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(summary["totalTokens"], 150);
    assert_eq!(
        tc.err("ai.usage.summary", json!({ "since": "not a timestamp!" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "ai.usage.summary",
            json!({ "since": "2026-01-01T00:00:00Z; DROP" })
        ),
        "invalid_params"
    );
    let summary = tc.ok("ai.usage.summary", json!({}));
    assert_eq!(summary["calls"], 1);
    assert_eq!(summary["totalTokens"], 150);
}

#[test]
fn budget_is_persisted_non_secret_and_blocks_when_exhausted() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Budget");
    // Seed unrelated settings to prove the budget write preserves them.
    std::fs::write(
        tc.dir().join("settings.json"),
        r#"{"ui":{"theme":"voyage"},"modelProfiles":[{"id":"p1","label":"X","kind":"chat","transport":"openai","baseUrl":"https://example.invalid/v1","model":"m"}]}"#,
    )
    .unwrap();

    let initial = tc.ok("ai.budget.get", json!({}));
    assert_eq!(initial["budget"]["dailyTokenLimit"], 0);

    let set = tc.ok("ai.budget.set", json!({ "dailyTokenLimit": 1000 }));
    assert_eq!(set["budget"]["dailyTokenLimit"], 1000);
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(tc.dir().join("settings.json")).unwrap())
            .unwrap();
    assert_eq!(raw["ui"]["theme"], "voyage");
    assert_eq!(raw["modelProfiles"][0]["id"], "p1");
    assert_eq!(raw["aiBudget"]["dailyTokenLimit"], 1000);

    let summary = tc.ok("ai.budget.get", json!({}));
    assert_eq!(summary["budget"]["dailyTokenLimit"], 1000);

    // Fresh window: nothing used yet.
    let before = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(before["budget"]["exceeded"], false);
    assert_eq!(before["budget"]["usedInWindow"], 0);
    assert_eq!(before["budget"]["remaining"], 1000);

    tc.ok(
        "ai.usage.record",
        json!({ "projectId": project, "taskId": "copilot.answer", "modelId": "m", "promptTokens": 600, "completionTokens": 300 }),
    );
    let partial = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(partial["budget"]["usedInWindow"], 900);
    assert_eq!(partial["budget"]["remaining"], 100);
    assert_eq!(partial["budget"]["exceeded"], false);

    tc.ok(
        "ai.usage.record",
        json!({ "projectId": project, "taskId": "review.paragraph", "modelId": "m", "promptTokens": 60, "completionTokens": 40 }),
    );
    let exhausted = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(exhausted["budget"]["usedInWindow"], 1000);
    assert_eq!(exhausted["budget"]["remaining"], 0);
    assert_eq!(exhausted["budget"]["exceeded"], true);

    // The window respects "since": a future lower bound reports no usage in that window.
    let future = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2999-01-01T00:00:00Z" }),
    );
    assert_eq!(future["budget"]["usedInWindow"], 0);
    assert_eq!(future["budget"]["exceeded"], false);

    // Zero clears the limit (unlimited again).
    tc.ok("ai.budget.set", json!({ "dailyTokenLimit": 0 }));
    let unlimited = tc.ok(
        "ai.usage.summary",
        json!({ "projectId": project, "since": "2000-01-01T00:00:00Z" }),
    );
    assert_eq!(unlimited["budget"]["dailyTokenLimit"], 0);
    assert_eq!(unlimited["budget"]["exceeded"], false);
    assert!(unlimited["budget"]["remaining"].is_null());

    for bad in [json!(-1), json!(1_000_000_001_i64), json!("lots")] {
        assert_eq!(
            tc.err("ai.budget.set", json!({ "dailyTokenLimit": bad })),
            "invalid_params"
        );
    }
    let still = tc.ok("ai.budget.get", json!({}));
    assert_eq!(still["budget"]["dailyTokenLimit"], 0);
}

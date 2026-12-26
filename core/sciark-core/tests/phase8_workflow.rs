//! Phase 8 (0.32.0) integration tests: adversarial review, model profile role, and workflow checkpoints.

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
fn model_profile_role_allows_executor_reviewer_and_rejects_local_cli_reviewer() {
    let tc = TestCore::new();

    let reviewer = tc.ok(
        "models.profiles.save",
        json!({
            "label": "Reviewer",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://api.example.com/v1",
            "model": "model-r",
            "role": "reviewer"
        }),
    );
    assert_eq!(reviewer["profile"]["role"], "reviewer");

    let bad_cli = tc.call(
        "models.profiles.save",
        json!({
            "label": "CLI Reviewer",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude",
            "role": "reviewer"
        }),
    );
    assert_eq!(bad_cli.1["ok"], false);
}

#[test]
fn adversarial_review_prepare_and_verify_guards_quotes_and_language() {
    let tc = TestCore::new();
    let content = "我们的实验显示去除率为 82%，样本量有限。";
    let prep = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "paper.adversarialReview",
            "inputs": {
                "draftTitle": "测试稿件",
                "sections": [{ "key": "results", "title": "结果", "content": content }]
            }
        }),
    );
    assert_eq!(prep["taskId"], "paper.adversarialReview");

    let good = tc.ok(
        "ai.verify",
        json!({
            "taskId": "paper.adversarialReview",
            "payload": {
                "sections": [{ "key": "results", "content": content }],
                "reply": "{\"summary\":\"需补充样本量说明\",\"verdict\":\"revise\",\"findings\":[{\"severity\":\"clarify\",\"category\":\"statistics\",\"title\":\"样本量未说明\",\"sectionKey\":\"results\",\"paragraphIndex\":0,\"quote\":\"去除率为 82%\",\"observation\":\"未见分组 n\",\"alternative\":\"可能在附录报告\",\"question\":\"请确认分组 n？\"}]}"
            }
        }),
    );
    assert_eq!(good["ok"], true);

    let bad_quote = tc.ok(
        "ai.verify",
        json!({
            "taskId": "paper.adversarialReview",
            "payload": {
                "sections": [{ "key": "results", "content": content }],
                "reply": "{\"summary\":\"s\",\"verdict\":\"revise\",\"findings\":[{\"severity\":\"clarify\",\"category\":\"citation\",\"title\":\"t\",\"sectionKey\":\"results\",\"paragraphIndex\":0,\"quote\":\"原文不存在的句子\",\"observation\":\"o\",\"alternative\":\"a\",\"question\":\"q\"}]}"
            }
        }),
    );
    assert_eq!(bad_quote["ok"], false);

    let accusatory = tc.ok(
        "ai.verify",
        json!({
            "taskId": "paper.adversarialReview",
            "payload": {
                "sections": [{ "key": "results", "content": content }],
                "reply": "{\"summary\":\"s\",\"verdict\":\"major\",\"findings\":[{\"severity\":\"high\",\"category\":\"logic\",\"title\":\"疑似数据造假\",\"sectionKey\":\"results\",\"paragraphIndex\":0,\"quote\":\"去除率为 82%\",\"observation\":\"o\",\"alternative\":\"a\",\"question\":\"q\"}]}"
            }
        }),
    );
    assert_eq!(accusatory["ok"], false);
}

#[test]
fn workflow_templates_checkpoint_option_rerun_and_cancel_round_trip() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Workflow test");

    let tpl = tc.ok("workflow.templates", json!({}));
    assert_eq!(tpl["templates"].as_array().unwrap().len(), 5);

    let created = tc.ok(
        "workflow.create",
        json!({
            "projectId": project,
            "templateId": "review-draft",
            "stepProfiles": { "draft": "prof-writer" }
        }),
    );
    let run_id = created["run"]["id"].as_str().unwrap();
    assert_eq!(created["run"]["status"], "awaiting_confirm");
    assert_eq!(created["run"]["steps"][0]["status"], "awaiting_confirm");
    assert_eq!(created["run"]["steps"][4]["profileId"], "prof-writer");

    // Confirm step 0 with option selection
    let after_confirm = tc.ok(
        "workflow.updateCheckpoint",
        json!({
            "projectId": project,
            "id": run_id,
            "stepId": "protocol",
            "decision": "confirm",
            "selectedOption": "pico",
            "note": "采用 PICO"
        }),
    );
    assert_eq!(after_confirm["run"]["steps"][0]["status"], "done");
    assert_eq!(after_confirm["run"]["steps"][0]["selectedOption"], "pico");
    assert_eq!(
        after_confirm["run"]["steps"][1]["status"],
        "awaiting_confirm"
    );

    // Rerun step 0 increments attempt and preserves previous artifact
    let rerun = tc.ok(
        "workflow.rerunStep",
        json!({
            "projectId": project,
            "id": run_id,
            "stepId": "protocol",
            "note": "重跑调整范围"
        }),
    );
    assert_eq!(rerun["run"]["steps"][0]["attempt"], 2);
    assert_eq!(rerun["run"]["steps"][0]["status"], "awaiting_confirm");

    let artifact = tc.ok(
        "workflow.stepArtifact",
        json!({ "projectId": project, "id": run_id, "stepId": "protocol" }),
    );
    assert_eq!(artifact["artifacts"].as_array().unwrap().len(), 1);

    // Cancel marks remaining active steps cancelled
    let cancelled = tc.ok(
        "workflow.cancel",
        json!({ "projectId": project, "id": run_id }),
    );
    assert_eq!(cancelled["run"]["status"], "cancelled");

    let bad_after_cancel = tc.call(
        "workflow.rerunStep",
        json!({ "projectId": project, "id": run_id, "stepId": "protocol" }),
    );
    assert_eq!(bad_after_cancel.1["ok"], false);
}

//! Phase 7 (0.31.0) integration tests: 3-layer memory, memory.summarize, copilot.clarify, and skills.

mod common;

use common::TestCore;
use serde_json::json;

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok(
        "projects.create",
        json!({
            "title": title,
            "question": "How do rainfall events affect microplastic flux?",
            "stage": "literature"
        }),
    )["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

#[test]
fn memory_refresh_is_idempotent_and_layers_enforce_boundaries() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Memory test");

    let first = tc.ok("memory.refresh", json!({ "projectId": project }));
    assert_eq!(first["refreshed"], 4);
    assert_eq!(first["changed"], 4);
    assert_eq!(first["entries"].as_array().unwrap().len(), 4);

    // Repeating refresh without changes produces 0 changes and no duplicates.
    let second = tc.ok("memory.refresh", json!({ "projectId": project }));
    assert_eq!(second["changed"], 0);
    assert_eq!(second["entries"].as_array().unwrap().len(), 4);

    // Direct L1 content edit is rejected; pinning is allowed.
    let l1_id = first["entries"][0]["id"].as_str().unwrap();
    let bad_edit = tc.call(
        "memory.update",
        json!({ "projectId": project, "id": l1_id, "content": "hacked" }),
    );
    assert_eq!(bad_edit.1["ok"], false);

    let pinned = tc.ok(
        "memory.update",
        json!({ "projectId": project, "id": l1_id, "pinned": true }),
    );
    assert_eq!(pinned["entry"]["pinned"], true);

    // Cannot create L1 directly.
    let bad_l1 = tc.call(
        "memory.update",
        json!({ "projectId": project, "layer": "L1", "surface": "fake", "title": "x", "content": "y" }),
    );
    assert_eq!(bad_l1.1["ok"], false);

    // Explicitly create L2 and L3 (preferences).
    let l2 = tc.ok(
        "memory.update",
        json!({
            "projectId": project,
            "layer": "L2",
            "surface": "evidence",
            "title": "关键结论摘要",
            "content": "降雨事件显著增加沉降通量（待核验样本量）。",
            "sourceRefs": [format!("project:{project}")]
        }),
    );
    let l2_id = l2["entry"]["id"].as_str().unwrap();

    let l3 = tc.ok(
        "memory.update",
        json!({
            "projectId": project,
            "layer": "L3",
            "surface": "preferences",
            "title": "写作偏好",
            "content": "优先使用中性客观学术表述。",
            "sourceRefs": [l2_id]
        }),
    );
    let l3_id = l3["entry"]["id"].as_str().unwrap();

    let graph = tc.ok("memory.graph", json!({ "projectId": project }));
    assert_eq!(graph["schema"], "sciark-memory-graph@1");
    assert!(graph["edges"].as_array().unwrap().len() >= 2);

    let md = tc.ok(
        "memory.export",
        json!({ "projectId": project, "format": "markdown" }),
    );
    assert!(md["markdown"].as_str().unwrap().contains("关键结论摘要"));
    assert!(md["markdown"].as_str().unwrap().contains("写作偏好"));

    tc.ok(
        "memory.delete",
        json!({ "projectId": project, "id": l3_id }),
    );
    let after_del = tc.ok(
        "memory.list",
        json!({ "projectId": project, "layer": "L3" }),
    );
    assert_eq!(after_del["count"], 0);
}

#[test]
fn copilot_clarify_and_memory_summarize_verify_contracts() {
    let tc = TestCore::new();

    // Prepare copilot.clarify
    let prep = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "copilot.clarify",
            "inputs": { "question": "帮我分析这篇文章" }
        }),
    );
    assert_eq!(prep["taskId"], "copilot.clarify");

    let no_need = tc.ok(
        "ai.verify",
        json!({ "taskId": "copilot.clarify", "payload": { "reply": "{\"needClarification\":false}" } }),
    );
    assert_eq!(no_need["ok"], true);

    let good_need = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.clarify",
            "payload": {
                "reply": "{\"needClarification\":true,\"questions\":[{\"id\":\"q1\",\"question\":\"你更关注哪个部分？\",\"options\":[\"方法\",\"结果\",\"局限\"]}]}"
            }
        }),
    );
    assert_eq!(good_need["ok"], true);

    let too_many = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.clarify",
            "payload": {
                "reply": "{\"needClarification\":true,\"questions\":[{\"id\":\"q1\",\"question\":\"a\"},{\"id\":\"q2\",\"question\":\"b\"},{\"id\":\"q3\",\"question\":\"c\"},{\"id\":\"q4\",\"question\":\"d\"}]}"
            }
        }),
    );
    assert_eq!(too_many["ok"], false);

    let bad_opts = tc.ok(
        "ai.verify",
        json!({
            "taskId": "copilot.clarify",
            "payload": {
                "reply": "{\"needClarification\":true,\"questions\":[{\"id\":\"q1\",\"question\":\"a\",\"options\":[\"only-one\"]}]}"
            }
        }),
    );
    assert_eq!(bad_opts["ok"], false);

    // memory.summarize
    let mem_prep = tc.ok(
        "ai.tasks.prepare",
        json!({
            "taskId": "memory.summarize",
            "inputs": {
                "surface": "evidence",
                "items": [{ "id": "ev-1", "title": "E1", "summary": "S1" }]
            }
        }),
    );
    assert_eq!(mem_prep["egress"]["itemCount"], 1);

    let mem_ok = tc.ok(
        "ai.verify",
        json!({
            "taskId": "memory.summarize",
            "payload": {
                "reply": "{\"title\":\"T\",\"content\":\"摘要\",\"sourceRefs\":[\"ev-1\"]}",
                "allowedSourceRefs": ["ev-1"]
            }
        }),
    );
    assert_eq!(mem_ok["ok"], true);

    let mem_no_ref = tc.ok(
        "ai.verify",
        json!({
            "taskId": "memory.summarize",
            "payload": {
                "reply": "{\"title\":\"T\",\"content\":\"摘要\",\"sourceRefs\":[]}",
                "allowedSourceRefs": ["ev-1"]
            }
        }),
    );
    assert_eq!(mem_no_ref["ok"], false);

    let mem_unknown_ref = tc.ok(
        "ai.verify",
        json!({
            "taskId": "memory.summarize",
            "payload": {
                "reply": "{\"title\":\"T\",\"content\":\"摘要\",\"sourceRefs\":[\"fake-99\"]}",
                "allowedSourceRefs": ["ev-1"]
            }
        }),
    );
    assert_eq!(mem_unknown_ref["ok"], false);
}

#[test]
fn skills_builtin_crud_and_validation_guard_boundaries() {
    let tc = TestCore::new();

    let listed = tc.ok("skills.list", json!({}));
    assert_eq!(listed["executable"], false);
    assert_eq!(listed["count"], 7);

    // Validate rejects invalid name and unknown frontmatter key
    let bad_name = tc.ok(
        "skills.validate",
        json!({ "name": "../evil", "description": "d", "body": "b" }),
    );
    assert_eq!(bad_name["ok"], false);

    let bad_fm = tc.ok(
        "skills.validate",
        json!({ "markdown": "---\nname: my-skill\ndescription: ok\nexec: rm -rf /\n---\n\nbody" }),
    );
    assert_eq!(bad_fm["ok"], false);

    // Cannot overwrite or delete built-in skill
    let overwrite = tc.call(
        "skills.save",
        json!({ "name": "systematic-review-outline", "description": "x", "body": "y" }),
    );
    assert_eq!(overwrite.1["ok"], false);
    let del_builtin = tc.call(
        "skills.delete",
        json!({ "name": "systematic-review-outline" }),
    );
    assert_eq!(del_builtin.1["ok"], false);

    // Save, read, list, delete user skill
    let saved = tc.ok(
        "skills.save",
        json!({
            "name": "lab-protocol-check",
            "description": "核对实验协议关键步骤",
            "tags": ["lab", "protocol"],
            "allowedTools": ["evidence.list"],
            "body": "# 实验协议检查\n请列出空白对照与重复次数。"
        }),
    );
    assert_eq!(saved["skill"]["builtin"], false);
    assert_eq!(saved["skill"]["executable"], false);

    let fetched = tc.ok("skills.get", json!({ "name": "lab-protocol-check" }));
    assert!(fetched["markdown"]
        .as_str()
        .unwrap()
        .contains("实验协议检查"));

    let after_save = tc.ok("skills.list", json!({}));
    assert_eq!(after_save["count"], 8);

    tc.ok("skills.delete", json!({ "name": "lab-protocol-check" }));
    let after_del = tc.ok("skills.list", json!({}));
    assert_eq!(after_del["count"], 7);
}

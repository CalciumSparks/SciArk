//! Workspace v2: editable projects, optimistic documents, revisions and model profiles.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

#[test]
fn projects_update_edits_metadata_and_validates_enums() {
    let tc = TestCore::new();
    let project = new_project(&tc, "初始课题");
    let updated = tc.ok(
        "projects.update",
        json!({
            "id": project,
            "question": "新研究问题",
            "stage": "literature",
            "researchType": "review",
            "summary": "已收束的范围"
        }),
    );
    assert_eq!(updated["title"], "初始课题");
    assert_eq!(updated["question"], "新研究问题");
    assert_eq!(updated["stage"], "literature");
    assert_eq!(updated["researchType"], "review");
    assert_eq!(updated["summary"], "已收束的范围");
    assert!(updated["updatedAt"].as_str().is_some());

    assert_eq!(
        tc.err(
            "projects.update",
            json!({ "id": project, "stage": "unknown" })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "projects.update",
            json!({ "id": "missing", "question": "x" })
        ),
        "not_found"
    );
}

fn draft_payload(title: &str, content: &str) -> Value {
    json!({
        "projectId": "",
        "draft": {
            "title": title,
            "sections": [
                { "key": "intro", "title": "引言", "content": content },
                { "key": "method", "title": "方法", "content": "方法段落。" }
            ],
            "latexSource": ""
        }
    })
}

#[test]
fn document_apply_is_cas_and_revisions_are_append_only() {
    let tc = TestCore::new();
    let project = new_project(&tc, "文档并发");
    let mut payload = draft_payload("论文草稿", "第一版引言。");
    payload["projectId"] = json!(project);
    let draft = tc.ok("drafts.save", payload);
    let draft_id = draft["id"].as_str().expect("draft id").to_string();

    let before = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(before["revision"], 0);
    assert_eq!(before["mode"], "structured");
    assert_eq!(before["sections"][1]["content"], "方法段落。");

    let rev1 = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "baseRevision": 0,
            "kind": "manual",
            "label": "第二版",
            "title": "论文草稿 v2",
            "sections": [
                { "key": "intro", "title": "引言", "content": "第二版引言。" },
                { "key": "method", "title": "方法", "content": "方法段落。" }
            ],
            "latexSource": "\\section{Intro} v2"
        }),
    );
    assert_eq!(rev1["revision"], 1);
    assert_eq!(rev1["title"], "论文草稿 v2");
    assert!(rev1["headRevisionId"].as_str().is_some());
    let head1 = rev1["headRevisionId"].as_str().unwrap().to_string();

    // A stale writer cannot overwrite revision 1.
    let conflict = tc.call(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "baseRevision": 0,
            "sections": [{ "key": "intro", "title": "引言", "content": "过期覆盖。" }]
        }),
    );
    assert_eq!(conflict.0, 0);
    assert_eq!(conflict.1["ok"], false);
    assert_eq!(conflict.1["error"]["code"], "conflict");
    assert_eq!(conflict.1["error"]["data"]["currentRevision"], 1);

    let after_conflict = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(after_conflict["revision"], 1);
    assert_eq!(after_conflict["sections"][0]["content"], "第二版引言。");

    // Section patch only changes one section and bumps the revision.
    let rev2 = tc.ok(
        "document.patchSection",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "sectionKey": "intro",
            "baseRevision": 1,
            "content": "第三版引言。"
        }),
    );
    assert_eq!(rev2["revision"], 2);
    assert_eq!(rev2["sections"][0]["content"], "第三版引言。");
    assert_eq!(rev2["sections"][1]["content"], "方法段落。");

    let history = tc.ok(
        "revisions.list",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(history["revision"], 2);
    let revisions = history["revisions"].as_array().expect("revisions");
    assert_eq!(revisions.len(), 2);
    assert_eq!(revisions[0]["revision"], 2);
    assert_eq!(revisions[1]["id"], head1);

    // Restoring revision 1 appends revision 3 instead of erasing history.
    let restored = tc.ok(
        "document.restore",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "revisionId": head1,
            "baseRevision": 2
        }),
    );
    assert_eq!(restored["revision"], 3);
    assert_eq!(restored["sections"][0]["content"], "第二版引言。");
    assert_eq!(restored["title"], "论文草稿 v2");
    let history3 = tc.ok(
        "revisions.list",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(history3["revisions"].as_array().unwrap().len(), 3);
    assert_eq!(history3["revisions"][0]["kind"], "restore");

    // Stale restore is also refused.
    assert_eq!(
        tc.err(
            "document.restore",
            json!({ "projectId": project, "draftId": draft_id, "revisionId": head1, "baseRevision": 2 })
        ),
        "conflict"
    );

    // Legacy drafts.save after history is recorded as a new revision and does not break CAS.
    tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "id": draft_id,
                "title": "旧客户端保存",
                "sections": [{ "key": "intro", "title": "引言", "content": "旧客户端内容。" }],
                "latexSource": ""
            }
        }),
    );
    let latest = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(latest["revision"], 4);
    let history4 = tc.ok(
        "document.history",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(history4["revisions"].as_array().unwrap().len(), 4);

    // Migration created a backup next to the data directory.
    let backups = std::fs::read_dir(tc.dir().join("backups")).expect("backups dir");
    assert!(backups.count() >= 1);
}

#[test]
fn document_create_and_raw_latex_mode_are_supported() {
    let tc = TestCore::new();
    let project = new_project(&tc, "新建文稿");
    let created = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "baseRevision": 0,
            "title": "纯 LaTeX 稿",
            "sections": [],
            "latexSource": "\\documentclass{article}\\begin{document}Hi\\end{document}"
        }),
    );
    assert_eq!(created["revision"], 1);
    assert_eq!(created["mode"], "raw-latex");
    let draft_id = created["id"].as_str().unwrap();
    let got = tc.ok(
        "document.get",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(got["revision"], 1);
    assert_eq!(got["mode"], "raw-latex");
}

#[test]
fn model_profiles_are_nonsecret_and_enforce_transport_policy() {
    let tc = TestCore::new();
    let remote_https = tc.ok(
        "models.profiles.save",
        json!({
            "label": "DeepSeek Chat",
            "kind": "chat",
            "transport": "openai",
            "baseUrl": "https://api.deepseek.com/v1/",
            "model": "deepseek-chat"
        }),
    )["profile"]
        .clone();
    assert_eq!(remote_https["baseUrl"], "https://api.deepseek.com/v1");
    assert_eq!(remote_https["enabled"], true);

    let local = tc.ok(
        "models.profiles.save",
        json!({
            "label": "Local Embedding",
            "kind": "embedding",
            "transport": "local-onnx",
            "model": "multilingual-e5-small-int8",
            "dimensions": 384
        }),
    )["profile"]
        .clone();
    assert_eq!(local["dimensions"], 384);

    let loopback = tc.ok(
        "models.profiles.save",
        json!({
            "label": "Ollama",
            "kind": "chat",
            "transport": "openai",
            "baseUrl": "http://127.0.0.1:11434/v1",
            "model": "qwen2.5"
        }),
    );
    assert_eq!(loopback["profile"]["baseUrl"], "http://127.0.0.1:11434/v1");

    // Plain HTTP to a remote host is rejected.
    assert_eq!(
        tc.err(
            "models.profiles.save",
            json!({
                "label": "Insecure",
                "kind": "chat",
                "transport": "openai",
                "baseUrl": "http://example.com/v1",
                "model": "x"
            })
        ),
        "invalid_params"
    );
    // Secrets are never accepted by the core profile endpoint.
    assert_eq!(
        tc.err(
            "models.profiles.save",
            json!({
                "label": "Leak",
                "kind": "chat",
                "transport": "openai",
                "baseUrl": "https://example.com/v1",
                "model": "x",
                "apiKey": "sk-secret"
            })
        ),
        "invalid_params"
    );
    let profiles = tc.ok("models.profiles.get", json!({}));
    assert_eq!(profiles["profiles"].as_array().unwrap().len(), 3);
    let removed = tc.ok("models.profiles.delete", json!({ "id": local["id"] }));
    assert_eq!(removed["deleted"], true);
    assert_eq!(
        tc.err("models.profiles.delete", json!({ "id": local["id"] })),
        "not_found"
    );
    // ai.saveSettings shares the https-except-loopback policy.
    assert_eq!(
        tc.err(
            "ai.saveSettings",
            json!({ "settings": { "provider": "custom", "baseUrl": "http://remote.example/v1", "model": "x" } })
        ),
        "invalid_params"
    );
}

//! LG-1 long-form blueprint, chapter contracts, digests and progress over the JSON contract.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, sections: Value) -> String {
    let saved = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "长文演示",
                "sections": sections,
                "latexSource": ""
            }
        }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn chapters(tc: &TestCore, project: &str) -> Value {
    tc.ok("longform.get", json!({ "projectId": project }))["blueprint"]["chapters"].clone()
}

#[test]
fn unbuilt_blueprint_is_null_and_unknown_project_is_not_found() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    let result = tc.ok("longform.get", json!({ "projectId": project }));
    assert_eq!(result["blueprint"], Value::Null);
    assert_eq!(
        tc.err("longform.get", json!({ "projectId": "missing" })),
        "not_found"
    );
    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["built"], false);
    assert_eq!(progress["chapters"], 0);
}

#[test]
fn build_turns_each_draft_section_into_a_contracted_chapter() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    save_draft(
        &tc,
        &project,
        json!([
            { "key": "intro", "title": "引言", "content": "研究背景与问题。" },
            { "key": "method", "title": "方法", "content": "样本、变量与模型。" }
        ]),
    );
    let blueprint = tc.ok("longform.build", json!({ "projectId": project }))["blueprint"].clone();
    assert_eq!(blueprint["schema"], "sciark-longform@1");
    assert_eq!(blueprint["volumes"][0]["id"], "main");
    let chapters = blueprint["chapters"].as_array().expect("chapters");
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0]["sectionKey"], "intro");
    assert_eq!(chapters[0]["status"], "planned");
    assert!(chapters[0]["targetWords"].as_i64().unwrap() >= 100);
    assert_eq!(chapters[0]["contract"]["papers"], 5);
    assert_eq!(chapters[0]["volumeId"], "main");
    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["built"], true);
    assert_eq!(progress["chapters"], 2);
    assert_eq!(progress["nextChapter"]["id"], chapters[0]["id"]);
}

#[test]
fn build_without_a_draft_creates_one_placeholder_chapter() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    let blueprint = tc.ok("longform.build", json!({ "projectId": project }))["blueprint"].clone();
    let chapters = blueprint["chapters"].as_array().expect("chapters");
    assert_eq!(chapters.len(), 1);
    assert_eq!(chapters[0]["title"], "正文");
    assert_eq!(chapters[0]["targetWords"], 3000);
}

#[test]
fn save_replaces_the_plan_but_rejects_broken_references() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    tc.ok("longform.build", json!({ "projectId": project }));
    let saved = tc.ok(
        "longform.save",
        json!({
            "projectId": project,
            "title": "改过的蓝图",
            "volumes": [{ "id": "main", "title": "正文", "targetWords": 5000 }],
            "chapters": [{
                "id": "chapter-a",
                "order": 1,
                "volumeId": "main",
                "title": "引言",
                "sectionKey": "intro",
                "targetWords": 5000,
                "status": "drafting",
                "contract": { "papers": 8, "citations": 6, "figures": 2 },
                "purpose": "交代问题",
                "note": "",
                "words": 400
            }]
        }),
    );
    assert_eq!(saved["blueprint"]["title"], "改过的蓝图");
    assert_eq!(saved["blueprint"]["chapters"][0]["status"], "drafting");
    let broken = tc.err(
        "longform.save",
        json!({
            "projectId": project,
            "volumes": [{ "id": "main", "title": "正文", "targetWords": 5000 }],
            "chapters": [{
                "id": "chapter-a", "order": 1, "volumeId": "other",
                "title": "引言", "targetWords": 5000, "status": "planned",
                "contract": { "papers": 0, "citations": 0, "figures": 0 }
            }]
        }),
    );
    assert_eq!(broken, "invalid_params");
}

#[test]
fn chapter_updates_are_partial_and_persisted() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    tc.ok("longform.build", json!({ "projectId": project }));
    let chapter_id = chapters(&tc, &project)[0]["id"]
        .as_str()
        .expect("chapter id")
        .to_string();
    let updated = tc.ok(
        "longform.chapter",
        json!({
            "projectId": project,
            "chapterId": chapter_id,
            "status": "drafting",
            "targetWords": 4000,
            "purpose": "把问题说清楚",
            "evidence": { "papers": 9, "citations": 7, "figures": 3 }
        }),
    );
    assert_eq!(updated["chapter"]["status"], "drafting");
    assert_eq!(updated["chapter"]["targetWords"], 4000);
    assert_eq!(updated["chapter"]["contract"]["papers"], 9);
    let stored = chapters(&tc, &project);
    assert_eq!(stored[0]["purpose"], "把问题说清楚");
}

#[test]
fn digest_marks_progress_and_lists_newest_first() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    save_draft(
        &tc,
        &project,
        json!([{ "key": "intro", "title": "引言", "content": "研究背景。" }]),
    );
    tc.ok("longform.build", json!({ "projectId": project }));
    let chapter_id = chapters(&tc, &project)[0]["id"]
        .as_str()
        .expect("chapter id")
        .to_string();
    let first = tc.ok(
        "longform.digest",
        json!({
            "projectId": project,
            "chapterId": chapter_id,
            "summary": "写完引言初稿，待补两条引用。",
            "citations": 2,
            "words": 900
        }),
    );
    assert_eq!(first["chapter"]["words"], 900);
    let second = tc.ok(
        "longform.digest",
        json!({
            "projectId": project,
            "chapterId": chapter_id,
            "summary": "补齐引用并收束。",
            "citations": 4,
            "words": 1200,
            "markDone": true
        }),
    );
    assert_eq!(second["chapter"]["status"], "done");
    let listed = tc.ok("longform.digests", json!({ "projectId": project }));
    let digests = listed["digests"].as_array().expect("digests");
    assert_eq!(digests.len(), 2);
    assert_eq!(digests[0]["summary"], "补齐引用并收束。");
    let progress = tc.ok("longform.progress", json!({ "projectId": project }));
    assert_eq!(progress["done"], 1);
    assert_eq!(progress["words"], 1200);
}

#[test]
fn digest_validates_summary_chapter_and_limit() {
    let tc = TestCore::new();
    let project = new_project(&tc, "LG");
    tc.ok("longform.build", json!({ "projectId": project }));
    let chapter_id = chapters(&tc, &project)[0]["id"]
        .as_str()
        .expect("chapter id")
        .to_string();
    let empty = tc.err(
        "longform.digest",
        json!({ "projectId": project, "chapterId": chapter_id, "summary": "   " }),
    );
    assert_eq!(empty, "invalid_params");
    let missing = tc.err(
        "longform.digest",
        json!({ "projectId": project, "chapterId": "nope", "summary": "摘要" }),
    );
    assert_eq!(missing, "not_found");
    let bad_limit = tc.err(
        "longform.digests",
        json!({ "projectId": project, "limit": 0 }),
    );
    assert_eq!(bad_limit, "invalid_params");
}

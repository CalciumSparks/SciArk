//! GV-1 project-local Git history over the JSON contract.
//!
//! These tests run the real `git` binary against throwaway repositories; Git is part of the
//! documented runtime requirement for version history.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn save_draft(tc: &TestCore, project: &str, id: Option<&str>, content: &str) -> String {
    let mut draft = json!({
        "title": "版本演示",
        "sections": [{ "key": "intro", "title": "引言", "content": content }],
        "latexSource": ""
    });
    if let Some(id) = id {
        draft["id"] = json!(id);
    }
    let saved = tc.ok(
        "drafts.save",
        json!({ "projectId": project, "draft": draft }),
    );
    saved["id"].as_str().expect("draft id").to_string()
}

fn init(tc: &TestCore, project: &str) -> Value {
    tc.ok(
        "vcs.init",
        json!({ "projectId": project, "author": "测试作者" }),
    )
}

fn head(tc: &TestCore, project: &str) -> String {
    tc.ok("vcs.status", json!({ "projectId": project }))["head"]
        .as_str()
        .expect("head hash")
        .to_string()
}

#[test]
fn status_before_init_reports_no_repository() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS");
    let status = tc.ok("vcs.status", json!({ "projectId": project }));
    assert_eq!(status["schema"], "sciark-vcs@1");
    assert_eq!(status["initialized"], false);
    assert_eq!(status["commits"], 0);
    assert!(status["repoPath"].as_str().unwrap().contains(&project));
    // A project that does not exist is refused before touching the filesystem.
    let missing = tc.err("vcs.status", json!({ "projectId": "nope" }));
    assert_eq!(missing, "not_found");
}

#[test]
fn init_commits_the_current_drafts() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS init");
    save_draft(&tc, &project, None, "初始段落。");
    let status = init(&tc, &project);
    assert_eq!(status["initialized"], true);
    assert_eq!(status["commits"], 1);
    assert_eq!(status["dirty"], false);
    assert!(status["head"].is_string());
    assert_eq!(status["headMessage"], "初始化版本库");

    let log = tc.ok("vcs.log", json!({ "projectId": project }));
    assert_eq!(log["commits"].as_array().unwrap().len(), 1);
    assert_eq!(log["commits"][0]["author"], "测试作者");
    assert_eq!(log["commits"][0]["message"], "初始化版本库");

    // A second init is refused rather than silently reusing the repository.
    let code = tc.err("vcs.init", json!({ "projectId": project }));
    assert_eq!(code, "invalid_params");
}

#[test]
fn commit_skips_an_unchanged_tree_and_records_the_message() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS commit");
    let draft = save_draft(&tc, &project, None, "第一版。");
    init(&tc, &project);

    let unchanged = tc.ok(
        "vcs.commit",
        json!({ "projectId": project, "message": "空提交", "author": "测试作者" }),
    );
    assert_eq!(unchanged["created"], false);
    assert_eq!(unchanged["commit"]["message"], "初始化版本库");

    save_draft(&tc, &project, Some(&draft), "第二版，加入了新的结果。");
    let created = tc.ok(
        "vcs.commit",
        json!({ "projectId": project, "message": "补充结果", "author": "测试作者" }),
    );
    assert_eq!(created["created"], true);
    assert_eq!(created["commit"]["message"], "补充结果");
    assert_eq!(created["commit"]["author"], "测试作者");
    assert_ne!(head(&tc, &project), "");

    let log = tc.ok("vcs.log", json!({ "projectId": project, "limit": 10 }));
    assert_eq!(log["commits"].as_array().unwrap().len(), 2);
    assert_eq!(log["commits"][0]["message"], "补充结果");
}

#[test]
fn diff_contains_the_changed_paragraph() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS diff");
    let draft = save_draft(&tc, &project, None, "旧段落。");
    init(&tc, &project);
    save_draft(&tc, &project, Some(&draft), "新段落，引用 [P1]。");
    let commit = tc.ok(
        "vcs.commit",
        json!({ "projectId": project, "message": "改写" }),
    );
    let hash = commit["commit"]["hash"].as_str().unwrap().to_string();
    let diff = tc.ok("vcs.diff", json!({ "projectId": project, "hash": hash }));
    assert_eq!(diff["hash"], hash);
    assert!(diff["patch"].as_str().unwrap().contains("新段落"));
    assert_eq!(diff["truncated"], false);

    let missing = tc.err(
        "vcs.diff",
        json!({ "projectId": project, "hash": "0000000000000000000000000000000000000000" }),
    );
    assert_eq!(missing, "not_found");
}

#[test]
fn restore_requires_confirmation() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS confirm");
    save_draft(&tc, &project, None, "第一版。");
    init(&tc, &project);
    let hash = head(&tc, &project);
    let code = tc.err(
        "vcs.restore",
        json!({ "projectId": project, "hash": hash, "confirm": false }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn restore_rewrites_the_recorded_drafts_and_keeps_later_ones() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS restore");
    let original = save_draft(&tc, &project, None, "恢复前的段落。");
    init(&tc, &project);
    let hash = head(&tc, &project);
    save_draft(&tc, &project, Some(&original), "提交后的新段落。");
    tc.ok(
        "vcs.commit",
        json!({ "projectId": project, "message": "新段落" }),
    );
    let later = save_draft(&tc, &project, None, "提交之后新建的草稿。");

    let restored = tc.ok(
        "vcs.restore",
        json!({
            "projectId": project,
            "hash": hash,
            "confirm": true,
            "author": "测试作者"
        }),
    );
    assert_eq!(restored["restored"], true);
    assert_eq!(restored["hash"], hash);
    assert_eq!(restored["drafts"], 1);
    assert!(restored["commit"]["message"]
        .as_str()
        .unwrap()
        .starts_with("恢复到 "));

    let drafts = tc.ok("drafts.list", json!({ "projectId": project }));
    let list = drafts["drafts"].as_array().unwrap();
    let by_id: std::collections::BTreeMap<&str, &Value> = list
        .iter()
        .map(|draft| (draft["id"].as_str().unwrap(), draft))
        .collect();
    let saved = tc.ok(
        "drafts.get",
        json!({ "projectId": project, "draftId": original }),
    );
    let sections = saved["sections"]
        .as_array()
        .unwrap_or_else(|| panic!("sections must be an array: {saved:?}"));
    assert_eq!(sections[0]["content"], "恢复前的段落。");
    // A draft created after the snapshot is not deleted; the restore is additive.
    assert!(by_id.contains_key(later.as_str()));

    let events = tc.ok("vcs.events", json!({ "projectId": project, "limit": 10 }));
    let kinds: Vec<&str> = events["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"restore"));
    assert!(kinds.contains(&"init"));
}

#[test]
fn restoring_an_empty_snapshot_twice_is_a_no_op_instead_of_a_git_error() {
    let tc = TestCore::new();
    let project = new_project(&tc, "VCS empty restore");
    init(&tc, &project);
    let hash = head(&tc, &project);

    // The export already matches the snapshot, so there is nothing to commit. Before the fix
    // this surfaced as a Git failure with an empty stderr.
    let first = tc.ok(
        "vcs.restore",
        json!({ "projectId": project, "hash": hash, "confirm": true }),
    );
    assert_eq!(first["restored"], true);
    assert_eq!(first["drafts"], 0);
    assert!(first["commit"].is_null());

    let second = tc.ok(
        "vcs.restore",
        json!({ "projectId": project, "hash": hash, "confirm": true }),
    );
    assert_eq!(second["restored"], true);
    assert!(second["commit"].is_null());
}

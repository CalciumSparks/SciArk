//! Phase 9 (0.33.0) integration tests: plan calendar/ICS, trace replay/export, and figure pack revisions.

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
fn plan_crud_upcoming_and_ics_export() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Plan test");

    let created = tc.ok(
        "plan.create",
        json!({
            "projectId": project,
            "kind": "milestone",
            "title": "完成初稿复核,提交导师",
            "dueAt": "2026-12-31",
            "notes": "检查统计与引用"
        }),
    );
    let item_id = created["item"]["id"].as_str().unwrap();

    let upcoming = tc.ok("plan.upcoming", json!({ "projectId": project, "days": 14 }));
    assert_eq!(upcoming["items"].as_array().unwrap().len(), 1);
    assert_eq!(upcoming["signals"]["pendingClaims"], 0);

    let ics = tc.ok("plan.exportIcs", json!({ "projectId": project }));
    let ics_text = ics["ics"].as_str().unwrap();
    assert!(ics_text.contains("BEGIN:VCALENDAR"));
    assert!(ics_text.contains("DTSTART;VALUE=DATE:20261231"));
    assert!(ics_text.contains("完成初稿复核\\,提交导师"));

    let done = tc.ok(
        "plan.complete",
        json!({ "projectId": project, "id": item_id }),
    );
    assert_eq!(done["item"]["status"], "done");

    tc.ok(
        "plan.delete",
        json!({ "projectId": project, "id": item_id }),
    );
    let listed = tc.ok("plan.list", json!({ "projectId": project }));
    assert_eq!(listed["count"], 0);
}

#[test]
fn trace_replay_and_export_are_read_only() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Replay test");

    let draft = tc.ok(
        "drafts.save",
        json!({
            "projectId": project,
            "draft": {
                "title": "V0",
                "sections": [{ "key": "intro", "title": "引言", "content": "初始版。" }]
            }
        }),
    );
    let draft_id = draft["id"].as_str().unwrap();

    let d1 = tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "baseRevision": 0,
            "title": "V1",
            "sections": [{ "key": "intro", "title": "引言", "content": "第一版。" }]
        }),
    );
    let rev1 = d1["revision"].as_i64().unwrap();

    tc.ok(
        "document.apply",
        json!({
            "projectId": project,
            "draftId": draft_id,
            "baseRevision": rev1,
            "title": "V2",
            "sections": [{ "key": "intro", "title": "引言", "content": "第二版。" }]
        }),
    );

    let replay = tc.ok(
        "trace.replay",
        json!({ "projectId": project, "draftId": draft_id }),
    );
    assert_eq!(replay["readOnly"], true);
    assert_eq!(replay["count"], 2);

    let md = tc.ok(
        "trace.export",
        json!({ "projectId": project, "format": "markdown" }),
    );
    assert!(md["markdown"].as_str().unwrap().contains("过程时间线导出"));
}

#[test]
fn figure_pack_revisions_and_export_never_execute_scripts() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Figure pack test");

    let fig = tc.ok(
        "figure.save",
        json!({
            "projectId": project,
            "figureKey": "fig1",
            "title": "通量分布",
            "kind": "chart",
            "colors": ["#1b4d63", "#e8b23c"]
        }),
    );
    let fig_id = fig["figure"]["id"].as_str().unwrap();

    let rev = tc.ok(
        "figure.revision.add",
        json!({
            "projectId": project,
            "figureId": fig_id,
            "item": "增加误差线说明",
            "anchor": "caption",
            "script": "import matplotlib.pyplot as plt",
            "environment": "Python 3.12 / matplotlib 3.9"
        }),
    );
    let rev_id = rev["revision"]["id"].as_str().unwrap();
    assert_eq!(rev["revision"]["version"], 1);

    tc.ok(
        "figure.revision.resolve",
        json!({
            "projectId": project,
            "figureId": fig_id,
            "revisionId": rev_id,
            "status": "done"
        }),
    );

    let pack = tc.ok(
        "figure.exportPack",
        json!({ "projectId": project, "figureId": fig_id }),
    );
    assert_eq!(pack["schema"], "sciark-figure-pack@1");
    assert_eq!(pack["pack"]["executable"], false);
    assert_eq!(pack["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(pack["pack"]["revisions"][0]["status"], "done");
}

//! M6.1 connector registry, audit events and run traces.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "M6 Trace" }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn error_of(tc: &TestCore, method: &str, params: Value) -> (String, String) {
    let (status, value) = tc.call(method, params);
    assert_eq!(status, 0, "method errors travel in the envelope: {value}");
    assert_eq!(value["ok"], false, "expected an error: {value}");
    (
        value["error"]["code"]
            .as_str()
            .expect("error code")
            .to_string(),
        value["error"]["message"]
            .as_str()
            .expect("error message")
            .to_string(),
    )
}

#[test]
fn registry_is_stable_and_unique() {
    let tc = TestCore::new();
    let result = tc.ok("connector.registry", json!({}));

    assert_eq!(result["schema"], "sciark-connectors@1");
    let connectors = result["connectors"].as_array().expect("connector array");
    assert!(connectors.len() >= 10);

    let mut ids: Vec<&str> = connectors
        .iter()
        .map(|spec| spec["id"].as_str().expect("connector id"))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), connectors.len(), "connector ids must be unique");

    let ar5iv = connectors
        .iter()
        .find(|spec| spec["id"] == "ar5iv")
        .expect("ar5iv entry");
    assert_eq!(ar5iv["mode"], "read_only");
    assert_eq!(ar5iv["requiresConfirmation"], false);

    let imagetwin = connectors
        .iter()
        .find(|spec| spec["id"] == "imagetwin")
        .expect("imagetwin entry");
    assert_eq!(imagetwin["mode"], "user_confirmed_upload");
    assert_eq!(imagetwin["requiresConfirmation"], true);
    assert_eq!(imagetwin["requiresAccount"], true);
}

#[test]
fn record_rejects_unknown_connector_and_missing_project() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let (code, message) = error_of(
        &tc,
        "connector.record",
        json!({
            "projectId": project,
            "connectorId": "no-such-tool",
            "action": "open",
            "status": "ok"
        }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("connectorId is not a known connector"));

    let (code, _) = error_of(
        &tc,
        "connector.record",
        json!({
            "projectId": "",
            "connectorId": "ar5iv",
            "action": "open",
            "status": "ok"
        }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn record_requires_confirmation_for_account_tools() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let (code, message) = error_of(
        &tc,
        "connector.record",
        json!({
            "projectId": project,
            "connectorId": "imagetwin",
            "action": "upload",
            "status": "ok"
        }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("userConfirmed"));

    let skipped = tc.ok(
        "connector.record",
        json!({
            "projectId": project,
            "connectorId": "imagetwin",
            "action": "upload",
            "status": "skipped"
        }),
    );
    assert_eq!(skipped["event"]["status"], "skipped");
    assert_eq!(skipped["event"]["userConfirmed"], false);

    let ok = tc.ok(
        "connector.record",
        json!({
            "projectId": project,
            "connectorId": "imagetwin",
            "action": "upload",
            "target": "figure-3.png",
            "paramsSummary": "one figure, 1.2 MB",
            "status": "ok",
            "userConfirmed": true,
            "resultPath": "attachments/imagetwin-report.json"
        }),
    );
    let event = &ok["event"];
    assert_eq!(event["connectorId"], "imagetwin");
    assert_eq!(event["userConfirmed"], true);
    assert_eq!(event["target"], "figure-3.png");
    assert_eq!(event["resultPath"], "attachments/imagetwin-report.json");
    assert!(event["errorCode"].is_null());
}

#[test]
fn events_are_newest_first_and_audited_in_sqlite() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    for action in ["open-abs", "open-pdf"] {
        tc.ok(
            "connector.record",
            json!({
                "projectId": project,
                "connectorId": "ar5iv",
                "action": action,
                "status": "ok"
            }),
        );
    }

    let events_value = tc.ok("connector.events", json!({ "projectId": project }));
    let events = events_value["events"].as_array().expect("events");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "open-pdf");
    assert_eq!(events[1]["action"], "open-abs");

    let conn = rusqlite::Connection::open(tc.db_path()).expect("open test database");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM connector_events", [], |row| {
            row.get(0)
        })
        .expect("count events");
    assert_eq!(count, 2);
}

#[test]
fn events_limit_is_validated() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    for limit in [0, 101] {
        let (code, _) = error_of(
            &tc,
            "connector.events",
            json!({ "projectId": project, "limit": limit }),
        );
        assert_eq!(code, "invalid_params");
    }

    let empty = tc.ok(
        "connector.events",
        json!({ "projectId": project, "limit": 1 }),
    );
    assert!(empty["events"].as_array().expect("events").is_empty());
}

#[test]
fn run_lifecycle_appends_frames_and_finishes() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let started = tc.ok(
        "run.start",
        json!({ "projectId": project, "kind": "fulltext", "title": "Fetch PDF for DOI" }),
    );
    let run = &started["run"];
    let run_id = run["runId"].as_str().expect("run id").to_string();
    assert_eq!(run["status"], "running");
    assert_eq!(run["frameCount"], 0);

    let first = tc.ok(
        "run.frame",
        json!({
            "projectId": project,
            "runId": run_id,
            "kind": "input",
            "title": "picked paper",
            "payload": "doi:10.1000/example"
        }),
    );
    assert_eq!(first["frame"]["seq"], 1);

    let second = tc.ok(
        "run.frame",
        json!({
            "projectId": project,
            "runId": run_id,
            "kind": "retrieval",
            "title": "downloaded PDF",
            "payload": "42 pages, 1.2 MB"
        }),
    );
    assert_eq!(second["frame"]["seq"], 2);

    let finished = tc.ok(
        "run.finish",
        json!({
            "projectId": project,
            "runId": run_id,
            "status": "succeeded",
            "summary": "parsed 42 pages"
        }),
    );
    assert_eq!(finished["run"]["status"], "succeeded");
    assert_eq!(finished["run"]["frameCount"], 2);
    assert!(finished["run"]["finishedAt"].is_string());

    let frames = tc.ok(
        "run.frames",
        json!({ "projectId": project, "runId": run_id }),
    )["frames"]
        .clone();
    let frames = frames.as_array().expect("frames");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0]["seq"], 1);
    assert_eq!(frames[1]["kind"], "retrieval");

    let runs = tc.ok("run.list", json!({ "projectId": project }))["runs"]
        .as_array()
        .expect("runs")
        .to_vec();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["runId"], run_id);
    assert_eq!(runs[0]["status"], "succeeded");

    let idempotent = tc.ok(
        "run.finish",
        json!({ "projectId": project, "runId": run_id, "status": "succeeded" }),
    );
    assert_eq!(idempotent["run"]["status"], "succeeded");
}

#[test]
fn frame_seq_must_be_positive_and_unique() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let run_id = tc.ok(
        "run.start",
        json!({ "projectId": project, "kind": "analysis", "title": "classify" }),
    )["run"]["runId"]
        .as_str()
        .expect("run id")
        .to_string();

    tc.ok(
        "run.frame",
        json!({ "projectId": project, "runId": run_id, "seq": 1, "kind": "note", "title": "a" }),
    );

    let (code, message) = error_of(
        &tc,
        "run.frame",
        json!({ "projectId": project, "runId": run_id, "seq": 1, "kind": "note", "title": "b" }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("already exists"));

    let (code, _) = error_of(
        &tc,
        "run.frame",
        json!({ "projectId": project, "runId": run_id, "seq": 0, "kind": "note", "title": "c" }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn frames_are_rejected_after_finish() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let run_id = tc.ok(
        "run.start",
        json!({ "projectId": project, "kind": "vcs", "title": "commit" }),
    )["run"]["runId"]
        .as_str()
        .expect("run id")
        .to_string();

    tc.ok(
        "run.finish",
        json!({ "projectId": project, "runId": run_id, "status": "failed", "error": "no changes" }),
    );

    let (code, message) = error_of(
        &tc,
        "run.frame",
        json!({ "projectId": project, "runId": run_id, "kind": "note", "title": "late" }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("not running"));
}

#[test]
fn finish_cannot_change_terminal_status() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let run_id = tc.ok(
        "run.start",
        json!({ "projectId": project, "kind": "generic", "title": "smoke" }),
    )["run"]["runId"]
        .as_str()
        .expect("run id")
        .to_string();

    tc.ok(
        "run.finish",
        json!({ "projectId": project, "runId": run_id, "status": "succeeded" }),
    );
    let (code, message) = error_of(
        &tc,
        "run.finish",
        json!({ "projectId": project, "runId": run_id, "status": "failed" }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("already finished"));
}

#[test]
fn run_start_validates_kind_and_title() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let (code, _) = error_of(
        &tc,
        "run.start",
        json!({ "projectId": project, "kind": "teleport", "title": "x" }),
    );
    assert_eq!(code, "invalid_params");

    let (code, _) = error_of(
        &tc,
        "run.start",
        json!({ "projectId": project, "kind": "generic", "title": "   " }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn unknown_run_is_not_found() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let (code, _) = error_of(
        &tc,
        "run.frames",
        json!({ "projectId": project, "runId": "missing-run" }),
    );
    assert_eq!(code, "not_found");
}

#[test]
fn timeline_merges_runs_and_connector_events() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    tc.ok(
        "connector.record",
        json!({
            "projectId": project,
            "connectorId": "binder",
            "action": "open",
            "status": "ok"
        }),
    );
    tc.ok(
        "run.start",
        json!({ "projectId": project, "kind": "longform", "title": "blueprint" }),
    );

    let timeline = tc.ok("trace.timeline", json!({ "projectId": project }))["entries"]
        .as_array()
        .expect("timeline")
        .clone();
    assert_eq!(timeline.len(), 2);
    let kinds: Vec<&str> = timeline
        .iter()
        .map(|entry| entry["entryType"].as_str().expect("entry type"))
        .collect();
    assert!(kinds.contains(&"run"));
    assert!(kinds.contains(&"connector"));

    let limited = tc.ok(
        "trace.timeline",
        json!({ "projectId": project, "limit": 1 }),
    )["entries"]
        .as_array()
        .expect("timeline")
        .len();
    assert_eq!(limited, 1);
}

#[test]
fn project_scoped_methods_require_an_existing_project() {
    let tc = TestCore::new();

    for (method, params) in [
        ("connector.events", json!({ "projectId": "missing" })),
        (
            "run.start",
            json!({ "projectId": "missing", "kind": "generic", "title": "x" }),
        ),
        ("trace.timeline", json!({ "projectId": "missing" })),
    ] {
        let (code, message) = error_of(&tc, method, params);
        assert_eq!(code, "not_found", "{method}");
        assert!(message.contains("project not found"), "{method}: {message}");
    }
}

#[test]
fn run_list_limit_is_validated() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for limit in [0, 101] {
        let (code, _) = error_of(
            &tc,
            "run.list",
            json!({ "projectId": project, "limit": limit }),
        );
        assert_eq!(code, "invalid_params");
    }
}

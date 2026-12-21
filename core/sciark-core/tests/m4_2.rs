//! M4.2 contract: the durable compute-job ledger (`jobs.*`).
//!
//! The core persists what a desktop client reports; it never spawns a process. These tests
//! therefore drive the public JSON surface only and exercise the wire shapes, the status
//! whitelist, log truncation and the read/clear/reconcile helpers exactly as a native client
//! would. Every test owns a throwaway data directory.

mod common;

use common::TestCore;
use serde_json::{json, Value};

use sciark_core::{CONTRACT_VERSION, VERSION};

/// Dispatch and require `ok: false`; returns `(code, message)`.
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

fn new_project(tc: &TestCore) -> String {
    tc.ok("projects.create", json!({ "title": "Compute" }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

/// A valid `job` body for `jobs.create`.
fn job(kind: &str, script_path: &str) -> Value {
    json!({
        "kind": kind,
        "title": "Fit curve",
        "scriptPath": script_path,
    })
}

fn create(tc: &TestCore, project: &str, job: Value) -> Value {
    tc.ok("jobs.create", json!({ "projectId": project, "job": job }))["job"].clone()
}

fn update(tc: &TestCore, project: &str, id: &str, patch: Value) -> Value {
    tc.ok(
        "jobs.update",
        json!({ "projectId": project, "jobId": id, "patch": patch }),
    )["job"]
        .clone()
}

fn get(tc: &TestCore, project: &str, id: &str) -> Value {
    tc.ok("jobs.get", json!({ "projectId": project, "jobId": id }))["job"].clone()
}

fn list(tc: &TestCore, project: &str, limit: Option<i64>) -> Vec<Value> {
    let mut params = json!({ "projectId": project });
    if let Some(limit) = limit {
        params["limit"] = json!(limit);
    }
    tc.ok("jobs.list", params)["jobs"]
        .as_array()
        .expect("jobs array")
        .clone()
}

fn ids(jobs: &[Value]) -> Vec<String> {
    jobs.iter()
        .map(|job| job["id"].as_str().expect("job id").to_string())
        .collect()
}

fn unix_stamp(value: &Value, field: &str) -> String {
    let stamp = value[field].as_str().expect("timestamp string");
    assert!(stamp.ends_with('Z'), "{field} is not UTC: {stamp}");
    assert!(
        chrono::DateTime::parse_from_rfc3339(stamp).is_ok(),
        "{field} is not RFC 3339: {stamp}"
    );
    stamp.to_string()
}

// ---------------------------------------------------------------------------
// jobs.create
// ---------------------------------------------------------------------------

#[test]
fn create_returns_a_queued_job_with_contract_defaults() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let created = create(&tc, &project, job("python", "scripts/fit.py"));

    assert_eq!(created["projectId"], project);
    assert_eq!(created["kind"], "python");
    assert_eq!(created["title"], "Fit curve");
    assert_eq!(created["scriptPath"], "scripts/fit.py");
    assert_eq!(created["args"], json!([]));
    assert_eq!(created["timeoutSeconds"], 900);
    assert_eq!(created["artifactsDir"], Value::Null);
    assert_eq!(created["status"], "queued");
    assert_eq!(created["exitCode"], Value::Null);
    assert_eq!(created["message"], "");
    assert_eq!(created["logTail"], "");
    assert_eq!(created["logBytes"], 0);
    assert_eq!(created["artifacts"], json!([]));
    assert_eq!(created["startedAt"], Value::Null);
    assert_eq!(created["finishedAt"], Value::Null);
}

#[test]
fn create_uses_a_uuid_and_core_generated_timestamps() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let created = create(&tc, &project, job("r", "scripts/model.R"));

    let id = created["id"].as_str().expect("job id");
    assert_eq!(id.len(), 36, "expected a UUID: {id}");
    assert_eq!(id.chars().filter(|value| *value == '-').count(), 4);

    let created_at = unix_stamp(&created, "createdAt");
    let updated_at = unix_stamp(&created, "updatedAt");
    assert_eq!(created_at, updated_at);
}

#[test]
fn create_accepts_every_kind_and_documented_extension() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    for (kind, script_path) in [
        ("python", "code/one.py"),
        ("python", "code/two.pyw"),
        ("r", "code/one.r"),
        ("r", "code/two.R"),
        ("shell", "code/one.sh"),
        ("shell", "code/two.ps1"),
        ("shell", "code/three.bat"),
        ("shell", "code/four.cmd"),
        ("shell", "code/extensionless"),
    ] {
        let created = create(&tc, &project, job(kind, script_path));
        assert_eq!(created["kind"], kind);
        assert_eq!(created["scriptPath"], script_path);
        assert_eq!(created["status"], "queued");
    }
}

#[test]
fn create_keeps_the_script_path_verbatim() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let path = "C:\\Users\\me\\My Scripts\\fit.py";
    let created = create(
        &tc,
        &project,
        json!({
            "kind": "python",
            "title": "Verbatim",
            "scriptPath": path,
            "artifactsDir": "",
            "args": ["--alpha", "", "beta"],
            "timeoutSeconds": 1,
        }),
    );
    assert_eq!(created["scriptPath"], path);
    assert_eq!(created["artifactsDir"], "");
    assert_eq!(created["args"], json!(["--alpha", "", "beta"]));
    assert_eq!(created["timeoutSeconds"], 1);
}

#[test]
fn create_trims_the_title_and_accepts_the_boundaries() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let trimmed = create(
        &tc,
        &project,
        json!({
            "kind": "python",
            "title": "  Fit curve  ",
            "scriptPath": "fit.py",
            "timeoutSeconds": 86400,
        }),
    );
    assert_eq!(trimmed["title"], "Fit curve");
    assert_eq!(trimmed["timeoutSeconds"], 86400);

    let longest = "x".repeat(120);
    let created = create(
        &tc,
        &project,
        json!({ "kind": "r", "title": longest, "scriptPath": "model.r" }),
    );
    assert_eq!(created["title"], "x".repeat(120));

    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({
            "projectId": project,
            "job": { "kind": "r", "title": "x".repeat(121), "scriptPath": "model.r" },
        }),
    );
    assert_eq!(code, "invalid_params");

    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({ "projectId": project, "job": { "kind": "r", "title": "   ", "scriptPath": "model.r" } }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn create_rejects_unknown_kinds() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for kind in ["", "Python", "julia", "node"] {
        let (code, _) = error_of(
            &tc,
            "jobs.create",
            json!({ "projectId": project, "job": job(kind, "run.py") }),
        );
        assert_eq!(code, "invalid_params", "kind {kind:?} must be rejected");
    }
}

#[test]
fn create_rejects_a_script_extension_that_does_not_match_the_kind() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for (kind, script_path) in [
        ("python", "run.R"),
        ("python", "run"),
        ("r", "run.py"),
        ("r", "run.Rmd"),
        ("shell", "run.py"),
        ("shell", "run."),
    ] {
        let (code, message) = error_of(
            &tc,
            "jobs.create",
            json!({ "projectId": project, "job": job(kind, script_path) }),
        );
        assert_eq!(code, "invalid_params", "{kind} must reject {script_path}");
        assert!(
            message.contains("scriptPath"),
            "error should name the field: {message}"
        );
    }
}

#[test]
fn create_rejects_missing_fields_and_empty_ids() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let (code, message) = error_of(&tc, "jobs.create", json!({ "projectId": project }));
    assert_eq!(code, "invalid_params");
    assert!(message.contains("job"));

    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({ "projectId": "   ", "job": job("python", "fit.py") }),
    );
    assert_eq!(code, "invalid_params");

    for job in [
        json!({ "title": "x", "scriptPath": "fit.py" }),
        json!({ "kind": "python", "title": "x", "scriptPath": "   " }),
        json!({ "kind": "python", "title": "x", "scriptPath": "x".repeat(1001) }),
    ] {
        let (code, _) = error_of(
            &tc,
            "jobs.create",
            json!({ "projectId": project, "job": job }),
        );
        assert_eq!(code, "invalid_params");
    }
}

#[test]
fn create_rejects_too_many_or_too_long_args() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let too_many: Vec<String> = (0..21).map(|index| format!("{index}")).collect();
    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({
            "projectId": project,
            "job": { "kind": "python", "title": "x", "scriptPath": "fit.py", "args": too_many },
        }),
    );
    assert_eq!(code, "invalid_params");

    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({
            "projectId": project,
            "job": {
                "kind": "python",
                "title": "x",
                "scriptPath": "fit.py",
                "args": ["x".repeat(301)],
            },
        }),
    );
    assert_eq!(code, "invalid_params");

    let accepted: Vec<String> = (0..20).map(|_| "x".repeat(300)).collect();
    let created = create(
        &tc,
        &project,
        json!({
            "kind": "python",
            "title": "x",
            "scriptPath": "fit.py",
            "args": accepted,
        }),
    );
    assert_eq!(created["args"].as_array().expect("args").len(), 20);
}

#[test]
fn create_rejects_timeouts_outside_the_contract_range() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for timeout in [0, -1, 86401] {
        let (code, _) = error_of(
            &tc,
            "jobs.create",
            json!({
                "projectId": project,
                "job": {
                    "kind": "python",
                    "title": "x",
                    "scriptPath": "fit.py",
                    "timeoutSeconds": timeout,
                },
            }),
        );
        assert_eq!(code, "invalid_params");
    }
}

#[test]
fn create_rejects_an_overlong_artifacts_dir() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (code, _) = error_of(
        &tc,
        "jobs.create",
        json!({
            "projectId": project,
            "job": {
                "kind": "python",
                "title": "x",
                "scriptPath": "fit.py",
                "artifactsDir": "d".repeat(1001),
            },
        }),
    );
    assert_eq!(code, "invalid_params");
}

// ---------------------------------------------------------------------------
// jobs.update
// ---------------------------------------------------------------------------

#[test]
fn update_moves_queued_to_running_and_appends_log() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("python", "fit.py"))["id"]
        .as_str()
        .expect("job id")
        .to_string();

    let running = update(
        &tc,
        &project,
        &id,
        json!({
            "status": "running",
            "startedAt": "2026-11-28T08:00:00.000Z",
            "logChunk": "epoch 1\n",
        }),
    );
    assert_eq!(running["status"], "running");
    assert_eq!(running["startedAt"], "2026-11-28T08:00:00.000Z");
    assert_eq!(running["logTail"], "epoch 1\n");
    assert_eq!(running["logBytes"], 8);

    let more = update(&tc, &project, &id, json!({ "logChunk": "epoch 2\n" }));
    assert_eq!(more["logTail"], "epoch 1\nepoch 2\n");
    assert_eq!(more["logBytes"], 16);
    assert_eq!(more["status"], "running");
}

#[test]
fn update_records_the_terminal_state_with_exit_code_message_and_artifacts() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("shell", "run.sh"))["id"]
        .as_str()
        .expect("job id")
        .to_string();

    update(&tc, &project, &id, json!({ "status": "running" }));
    let finished = update(
        &tc,
        &project,
        &id,
        json!({
            "status": "succeeded",
            "exitCode": 0,
            "message": "completed",
            "finishedAt": "2026-11-28T08:05:00.000Z",
            "artifacts": [
                { "name": "figure.png", "bytes": 12 },
                { "name": "tables/out.csv", "bytes": 1000000000000i64 },
            ],
        }),
    );
    assert_eq!(finished["status"], "succeeded");
    assert_eq!(finished["exitCode"], 0);
    assert_eq!(finished["message"], "completed");
    assert_eq!(finished["finishedAt"], "2026-11-28T08:05:00.000Z");
    assert_eq!(
        finished["artifacts"],
        json!([
            { "name": "figure.png", "bytes": 12 },
            { "name": "tables/out.csv", "bytes": 1000000000000i64 },
        ])
    );
    assert_eq!(finished["createdAt"], get(&tc, &project, &id)["createdAt"]);
    unix_stamp(&finished, "updatedAt");
}

#[test]
fn update_allows_cancelling_and_failing_a_queued_job() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let cancelled = create(&tc, &project, job("r", "a.r"));
    let cancelled_id = cancelled["id"].as_str().expect("id").to_string();
    let cancelled = update(
        &tc,
        &project,
        &cancelled_id,
        json!({ "status": "cancelled" }),
    );
    assert_eq!(cancelled["status"], "cancelled");

    let failed = create(&tc, &project, job("r", "b.r"));
    let failed_id = failed["id"].as_str().expect("id").to_string();
    let failed = update(
        &tc,
        &project,
        &failed_id,
        json!({ "status": "failed", "message": "missing package", "exitCode": 1 }),
    );
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["exitCode"], 1);
    assert_eq!(failed["message"], "missing package");

    let interrupted = create(&tc, &project, job("r", "c.r"));
    let interrupted_id = interrupted["id"].as_str().expect("id").to_string();
    let interrupted = update(
        &tc,
        &project,
        &interrupted_id,
        json!({ "status": "interrupted" }),
    );
    assert_eq!(interrupted["status"], "interrupted");
}

#[test]
fn update_rejects_every_illegal_transition() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let queued = create(&tc, &project, job("python", "a.py"));
    let queued_id = queued["id"].as_str().expect("id").to_string();
    for next in ["queued", "succeeded"] {
        let (code, _) = error_of(
            &tc,
            "jobs.update",
            json!({ "projectId": project, "jobId": queued_id, "patch": { "status": next } }),
        );
        assert_eq!(code, "invalid_params", "queued -> {next} must fail");
    }

    update(&tc, &project, &queued_id, json!({ "status": "running" }));
    for next in ["queued", "running"] {
        let (code, _) = error_of(
            &tc,
            "jobs.update",
            json!({ "projectId": project, "jobId": queued_id, "patch": { "status": next } }),
        );
        assert_eq!(code, "invalid_params", "running -> {next} must fail");
    }

    let succeeded = update(
        &tc,
        &project,
        &queued_id,
        json!({ "status": "succeeded", "exitCode": 0 }),
    );
    assert_eq!(succeeded["status"], "succeeded");
    for next in ["running", "failed", "succeeded"] {
        let (code, _) = error_of(
            &tc,
            "jobs.update",
            json!({ "projectId": project, "jobId": queued_id, "patch": { "status": next } }),
        );
        assert_eq!(code, "invalid_params", "terminal -> {next} must fail");
    }
}

#[test]
fn update_rejects_an_unknown_status() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("python", "fit.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    for status in ["", "done", "SUCCESS"] {
        let (code, message) = error_of(
            &tc,
            "jobs.update",
            json!({ "projectId": project, "jobId": id, "patch": { "status": status } }),
        );
        assert_eq!(code, "invalid_params");
        assert!(message.contains("status"), "{message}");
    }
}

#[test]
fn update_rejects_out_of_range_patch_values() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("python", "fit.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let bad_artifacts: Vec<Value> = (0..201)
        .map(|index| json!({ "name": format!("f{index}"), "bytes": 1 }))
        .collect();
    let bad_patches = [
        json!({ "exitCode": -2 }),
        json!({ "exitCode": 2147483648i64 }),
        json!({ "message": "m".repeat(2001) }),
        json!({ "logChunk": "l".repeat(60001) }),
        json!({ "startedAt": "yesterday" }),
        json!({ "finishedAt": "2026-13-01T00:00:00Z" }),
        json!({ "artifacts": bad_artifacts }),
        json!({ "artifacts": [{ "name": "", "bytes": 1 }] }),
        json!({ "artifacts": [{ "name": "n".repeat(301), "bytes": 1 }] }),
        json!({ "artifacts": [{ "name": "f", "bytes": -1 }] }),
        json!({ "artifacts": [{ "name": "f", "bytes": 1000000000001i64 }] }),
        json!({ "artifacts": [{ "name": "f" }] }),
    ];
    for patch in bad_patches {
        let (code, _) = error_of(
            &tc,
            "jobs.update",
            json!({ "projectId": project, "jobId": id, "patch": patch }),
        );
        assert_eq!(code, "invalid_params", "patch must be rejected: {patch}");
    }

    let capped = update(&tc, &project, &id, json!({ "logChunk": "x".repeat(60000) }));
    assert_eq!(capped["logBytes"], 60_000);
}

#[test]
fn update_allows_terminal_jobs_to_keep_logs_but_never_their_status() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("python", "fit.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &id, json!({ "status": "running" }));
    update(
        &tc,
        &project,
        &id,
        json!({ "status": "succeeded", "exitCode": 0, "message": "done" }),
    );

    let patched = update(
        &tc,
        &project,
        &id,
        json!({ "logChunk": "late log\n", "message": "done (annotated)" }),
    );
    assert_eq!(patched["status"], "succeeded");
    assert_eq!(patched["logTail"], "late log\n");
    assert_eq!(patched["message"], "done (annotated)");

    let (code, _) = error_of(
        &tc,
        "jobs.update",
        json!({ "projectId": project, "jobId": id, "patch": { "status": "running" } }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn update_with_an_empty_patch_keeps_the_stored_values() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let created = create(
        &tc,
        &project,
        json!({
            "kind": "python",
            "title": "Stable",
            "scriptPath": "fit.py",
            "args": ["--x"],
            "timeoutSeconds": 5,
            "artifactsDir": "out",
        }),
    );
    let id = created["id"].as_str().expect("id").to_string();

    update(
        &tc,
        &project,
        &id,
        json!({ "status": "running", "startedAt": "2026-11-28T08:00:00.000Z" }),
    );
    let patched = update(&tc, &project, &id, json!({}));
    assert_eq!(patched["title"], "Stable");
    assert_eq!(patched["args"], json!(["--x"]));
    assert_eq!(patched["timeoutSeconds"], 5);
    assert_eq!(patched["artifactsDir"], "out");
    assert_eq!(patched["startedAt"], "2026-11-28T08:00:00.000Z");
    assert_eq!(patched["status"], "running");
}

#[test]
fn update_clears_the_exit_code_with_null() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("shell", "run"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(
        &tc,
        &project,
        &id,
        json!({ "status": "failed", "exitCode": 127 }),
    );
    let cleared = update(&tc, &project, &id, json!({ "exitCode": null }));
    assert_eq!(cleared["exitCode"], Value::Null);
}

#[test]
fn update_rejects_unknown_jobs_and_foreign_projects() {
    let tc = TestCore::new();
    let first = new_project(&tc);
    let second = new_project(&tc);
    let id = create(&tc, &first, job("python", "fit.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let missing = "00000000-0000-4000-8000-000000000000";
    let (code, _) = error_of(
        &tc,
        "jobs.update",
        json!({ "projectId": first, "jobId": missing, "patch": { "status": "running" } }),
    );
    assert_eq!(code, "not_found");

    let (code, _) = error_of(
        &tc,
        "jobs.update",
        json!({ "projectId": second, "jobId": id, "patch": { "status": "running" } }),
    );
    assert_eq!(code, "not_found");

    let (code, _) = error_of(
        &tc,
        "jobs.update",
        json!({ "projectId": first, "jobId": "", "patch": { "status": "running" } }),
    );
    assert_eq!(code, "invalid_params");
}

// ---------------------------------------------------------------------------
// jobs.get / jobs.list / jobs.clear / reconcile
// ---------------------------------------------------------------------------

#[test]
fn get_returns_the_job_and_reports_unknown_ids() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let created = create(&tc, &project, job("r", "model.r"));
    let id = created["id"].as_str().expect("id").to_string();

    assert_eq!(get(&tc, &project, &id), created);
    let (code, _) = error_of(
        &tc,
        "jobs.get",
        json!({ "projectId": project, "jobId": "00000000-0000-4000-8000-000000000000" }),
    );
    assert_eq!(code, "not_found");
    let (code, _) = error_of(&tc, "jobs.get", json!({ "projectId": project }));
    assert_eq!(code, "invalid_params");
}

#[test]
fn list_is_newest_first_and_honours_the_limit() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let first = create(&tc, &project, job("python", "a.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let second = create(&tc, &project, job("python", "b.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let third = create(&tc, &project, job("python", "c.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    assert_eq!(
        ids(&list(&tc, &project, None)),
        vec![third.clone(), second.clone(), first.clone()]
    );
    assert_eq!(ids(&list(&tc, &project, Some(2))), vec![third, second]);
    assert_eq!(ids(&list(&tc, &project, Some(200))).len(), 3);
}

#[test]
fn list_defaults_to_fifty_and_rejects_bad_limits() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for _ in 0..55 {
        create(&tc, &project, job("shell", "run"));
    }
    assert_eq!(list(&tc, &project, None).len(), 50);
    assert_eq!(list(&tc, &project, Some(200)).len(), 55);

    for limit in [0, -1, 201] {
        let (code, _) = error_of(
            &tc,
            "jobs.list",
            json!({ "projectId": project, "limit": limit }),
        );
        assert_eq!(code, "invalid_params");
    }
    let (code, _) = error_of(
        &tc,
        "jobs.list",
        json!({ "projectId": project, "limit": 1.5 }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn list_is_scoped_to_the_project() {
    let tc = TestCore::new();
    let first = new_project(&tc);
    let second = new_project(&tc);
    let kept = create(&tc, &first, job("python", "a.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    create(&tc, &second, job("r", "b.r"));

    assert_eq!(ids(&list(&tc, &first, None)), vec![kept]);
    assert_eq!(list(&tc, &second, None).len(), 1);

    let (code, _) = error_of(&tc, "jobs.list", json!({ "projectId": "   " }));
    assert_eq!(code, "invalid_params");
}

#[test]
fn clear_without_ids_removes_only_terminal_jobs() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let queued_id = create(&tc, &project, job("python", "queued.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let running_id = create(&tc, &project, job("python", "running.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &running_id, json!({ "status": "running" }));
    let succeeded_id = create(&tc, &project, job("python", "ok.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &succeeded_id, json!({ "status": "running" }));
    update(
        &tc,
        &project,
        &succeeded_id,
        json!({ "status": "succeeded" }),
    );
    let failed_id = create(&tc, &project, job("python", "bad.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &failed_id, json!({ "status": "failed" }));
    let cancelled_id = create(&tc, &project, job("python", "stop.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(
        &tc,
        &project,
        &cancelled_id,
        json!({ "status": "cancelled" }),
    );
    let interrupted_id = create(&tc, &project, job("python", "lost.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(
        &tc,
        &project,
        &interrupted_id,
        json!({ "status": "interrupted" }),
    );

    let removed = tc.ok("jobs.clear", json!({ "projectId": project }));
    assert_eq!(removed["removed"], 4);

    let remaining = ids(&list(&tc, &project, None));
    assert_eq!(remaining.len(), 2);
    assert!(remaining.contains(&queued_id));
    assert!(remaining.contains(&running_id));

    let again = tc.ok("jobs.clear", json!({ "projectId": project }));
    assert_eq!(again["removed"], 0);
}

#[test]
fn clear_with_ids_removes_any_status_and_stays_in_the_project() {
    let tc = TestCore::new();
    let first = new_project(&tc);
    let second = new_project(&tc);
    let queued_id = create(&tc, &first, job("python", "queued.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let running_id = create(&tc, &first, job("python", "running.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &first, &running_id, json!({ "status": "running" }));
    let kept_id = create(&tc, &first, job("python", "kept.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let foreign_id = create(&tc, &second, job("r", "foreign.r"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let removed = tc.ok(
        "jobs.clear",
        json!({
            "projectId": first,
            "jobIds": [queued_id, running_id, foreign_id],
        }),
    );
    assert_eq!(removed["removed"], 2);
    assert_eq!(ids(&list(&tc, &first, None)), vec![kept_id]);
    assert_eq!(ids(&list(&tc, &second, None)), vec![foreign_id]);

    let none = tc.ok("jobs.clear", json!({ "projectId": first, "jobIds": [] }));
    assert_eq!(none["removed"], 0);
}

#[test]
fn reconcile_interrupts_every_active_job() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let queued_id = create(&tc, &project, job("python", "queued.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let running_id = create(&tc, &project, job("python", "running.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &running_id, json!({ "status": "running" }));
    let succeeded_id = create(&tc, &project, job("python", "ok.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    update(&tc, &project, &succeeded_id, json!({ "status": "running" }));
    update(
        &tc,
        &project,
        &succeeded_id,
        json!({ "status": "succeeded" }),
    );

    let result = tc.ok("jobs.reconcileInterrupted", json!({ "projectId": project }));
    assert_eq!(result["interrupted"], 2);

    for id in [queued_id, running_id] {
        let job = get(&tc, &project, &id);
        assert_eq!(job["status"], "interrupted");
        assert_eq!(job["message"], "客户端上次退出时任务仍在运行");
        unix_stamp(&job, "finishedAt");
    }
    let succeeded = get(&tc, &project, &succeeded_id);
    assert_eq!(succeeded["status"], "succeeded");
    assert_eq!(succeeded["message"], "");

    let again = tc.ok("jobs.reconcileInterrupted", json!({ "projectId": project }));
    assert_eq!(again["interrupted"], 0);
}

#[test]
fn reconcile_is_project_scoped() {
    let tc = TestCore::new();
    let first = new_project(&tc);
    let second = new_project(&tc);
    let first_id = create(&tc, &first, job("python", "a.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();
    let second_id = create(&tc, &second, job("r", "b.r"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let result = tc.ok("jobs.reconcileInterrupted", json!({ "projectId": first }));
    assert_eq!(result["interrupted"], 1);
    assert_eq!(get(&tc, &first, &first_id)["status"], "interrupted");
    assert_eq!(get(&tc, &second, &second_id)["status"], "queued");
}

#[test]
fn missing_database_reads_are_empty_without_creating_it() {
    let tc = TestCore::new();
    let project = "project-without-database";

    assert_eq!(
        tc.ok("jobs.list", json!({ "projectId": project })),
        json!({ "jobs": [] })
    );
    assert_eq!(
        tc.ok("jobs.clear", json!({ "projectId": project })),
        json!({ "removed": 0 })
    );
    assert_eq!(
        tc.ok("jobs.reconcileInterrupted", json!({ "projectId": project })),
        json!({ "interrupted": 0 })
    );
    let (code, _) = error_of(
        &tc,
        "jobs.get",
        json!({ "projectId": project, "jobId": "00000000-0000-4000-8000-000000000000" }),
    );
    assert_eq!(code, "not_found");
    let id = "00000000-0000-4000-8000-000000000000";
    let (code, _) = error_of(
        &tc,
        "jobs.update",
        json!({ "projectId": project, "jobId": id, "patch": { "status": "running" } }),
    );
    assert_eq!(code, "not_found");
    assert!(
        !tc.db_path().exists(),
        "read-only calls must not create the database"
    );

    create(&tc, project, job("python", "fit.py"));
    assert!(
        tc.db_path().exists(),
        "jobs.create must create the database"
    );
}

// ---------------------------------------------------------------------------
// Logs and artefacts
// ---------------------------------------------------------------------------

#[test]
fn log_tail_is_truncated_to_the_newest_200000_characters() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("python", "noisy.py"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    for _ in 0..3 {
        update(&tc, &project, &id, json!({ "logChunk": "a".repeat(60000) }));
    }
    let job = update(&tc, &project, &id, json!({ "logChunk": "b".repeat(60000) }));

    let tail = job["logTail"].as_str().expect("log tail");
    assert!(tail.starts_with("[日志已截断，仅保留最后 200000 字符]\n"));
    let body: String = tail.chars().skip(24).collect();
    assert_eq!(body.chars().count(), 200_000);
    assert_eq!(body.chars().next(), Some('a'));
    assert!(body.ends_with(&"b".repeat(60000)));
    assert_eq!(job["logBytes"], 240_000);

    let next = update(&tc, &project, &id, json!({ "logChunk": "z" }));
    let tail = next["logTail"].as_str().expect("log tail");
    assert_eq!(tail.chars().count(), 200_024);
    assert!(tail.starts_with("[日志已截断，仅保留最后 200000 字符]\n"));
    assert!(tail.ends_with('z'));
    assert_eq!(next["logBytes"], 240_001);
}

#[test]
fn log_bytes_count_raw_utf8_even_when_the_tail_is_truncated() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("r", "model.r"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let job = update(&tc, &project, &id, json!({ "logChunk": "hé日" }));
    assert_eq!(job["logBytes"], 6);
    assert_eq!(job["logTail"], "hé日");

    let job = update(&tc, &project, &id, json!({ "logChunk": "x".repeat(60000) }));
    assert_eq!(job["logBytes"], 60_006);
}

#[test]
fn artifacts_accept_two_hundred_entries_and_replace_the_list() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let id = create(&tc, &project, job("shell", "run"))["id"]
        .as_str()
        .expect("id")
        .to_string();

    let artifacts: Vec<Value> = (0..200)
        .map(|index| json!({ "name": format!("out/{index}.bin"), "bytes": index }))
        .collect();
    let job = update(
        &tc,
        &project,
        &id,
        json!({ "status": "running", "artifacts": artifacts }),
    );
    assert_eq!(job["artifacts"].as_array().expect("artifacts").len(), 200);

    let replaced = update(
        &tc,
        &project,
        &id,
        json!({ "artifacts": [{ "name": "final.txt", "bytes": 3 }] }),
    );
    assert_eq!(
        replaced["artifacts"],
        json!([{ "name": "final.txt", "bytes": 3 }])
    );
}

// ---------------------------------------------------------------------------
// Release plumbing
// ---------------------------------------------------------------------------

#[test]
fn version_reports_the_m4_2_release() {
    let tc = TestCore::new();
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(CONTRACT_VERSION, 1);

    let result = tc.ok("core.version", json!({}));
    assert_eq!(result["version"], VERSION);
    assert_eq!(result["contract"], 1);
}

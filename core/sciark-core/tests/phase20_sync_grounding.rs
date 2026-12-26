//! Phase 20 (0.44.0) integration tests: conflict-preserving E2EE sync ledger and live data grounding.

mod common;

use common::TestCore;
use serde_json::json;
use sha2::{Digest, Sha256};

fn new_project(tc: &TestCore, title: &str) -> String {
    tc.ok("projects.create", json!({ "title": title }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn sha256_hex(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sync_delta_verifies_hash_and_preserves_conflicts() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Sync Test");

    let c1 = "ZW5jcnlwdGVkLXYx";
    let c2 = "ZW5jcnlwdGVkLXYy";
    let bad = tc.err(
        "sync.applyDelta",
        json!({
            "projectId": project,
            "peerId": "android-1",
            "ops": [{ "id": "op1", "entityType": "draft", "entityId": "d1", "hlc": 10, "payloadHash": "bad", "ciphertextB64": c1 }]
        }),
    );
    assert_eq!(bad, "invalid_params");

    let ok1 = tc.ok(
        "sync.applyDelta",
        json!({
            "projectId": project,
            "peerId": "android-1",
            "ops": [{ "id": "op1", "entityType": "draft", "entityId": "d1", "hlc": 10, "payloadHash": sha256_hex(c1), "ciphertextB64": c1 }]
        }),
    );
    assert_eq!(ok1["applied"], 1);

    let ok2 = tc.ok(
        "sync.applyDelta",
        json!({
            "projectId": project,
            "peerId": "windows-2",
            "ops": [{ "id": "op2", "entityType": "draft", "entityId": "d1", "hlc": 10, "payloadHash": sha256_hex(c2), "ciphertextB64": c2 }]
        }),
    );
    assert_eq!(ok2["conflicts"], 1);

    let conflicts = tc.ok("sync.conflicts", json!({ "projectId": project }));
    let cid = conflicts["conflicts"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let res = tc.ok(
        "sync.resolveConflict",
        json!({ "projectId": project, "conflictId": cid, "choice": "keep_both" }),
    );
    assert_eq!(res["resolved"], true);

    let exported = tc.ok("sync.exportDelta", json!({ "projectId": project }));
    assert_eq!(exported["containsPlaintext"], false);
    assert_eq!(exported["count"], 1);
}

#[test]
fn live_data_binding_detects_upstream_change_and_reconciles() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Grounding Test");
    let dir = tempfile::tempdir().unwrap();
    let csv = dir.path().join("results.csv");
    std::fs::write(&csv, "metric,value\nflux,12.5\n").unwrap();

    let bound = tc.ok(
        "data.bind",
        json!({
            "projectId": project,
            "targetAnchor": "results:0",
            "artifactPath": csv.to_string_lossy(),
            "artifactKind": "csv",
            "boundValue": "12.5"
        }),
    );
    let bid = bound["id"].as_str().unwrap().to_string();

    assert_eq!(
        tc.ok("data.check", json!({ "projectId": project }))["stale"],
        0
    );

    // Mutate upstream artifact -> must mark binding stale!
    std::fs::write(&csv, "metric,value\nflux,18.2\n").unwrap();
    assert_eq!(
        tc.ok("data.check", json!({ "projectId": project }))["stale"],
        1
    );

    let rec = tc.ok(
        "data.reconcile",
        json!({ "projectId": project, "bindingId": bid, "newValue": "18.2" }),
    );
    assert_eq!(rec["status"], "fresh");
}

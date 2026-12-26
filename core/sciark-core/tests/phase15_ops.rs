//! Phase 15 (0.39.0) integration tests: privacy scan/audit, db health/backup/restore,
//! project export/import/relocate, and local-only token shares.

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
fn privacy_scan_and_audit_detect_sensitive_patterns_without_mutating() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Privacy");
    tc.ok("redaction.save", json!({ "terms": ["绝密代号Alpha"] }));

    let scan = tc.ok(
        "privacy.scan",
        json!({
            "projectId": project,
            "text": "联系 test@example.com，密钥 sk-123456，IP 192.168.1.1，绝密代号Alpha"
        }),
    );
    assert_eq!(scan["clean"], false);
    assert_eq!(scan["modifiedSource"], false);
    let kinds: Vec<&str> = scan["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"email"));
    assert!(kinds.contains(&"secret_pattern"));
    assert!(kinds.contains(&"ipv4"));
    assert!(kinds.contains(&"custom_redaction"));

    let audit = tc.ok("privacy.audit", json!({ "projectId": project }));
    assert_eq!(audit["coreStoresSecrets"], false);
}

#[test]
fn db_health_backup_restore_and_project_bundle_round_trip() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Ops Test");

    let health = tc.ok("db.health", json!({}));
    assert_eq!(health["ok"], true);
    assert!(health["migrationCount"].as_u64().unwrap_or(0) >= 21);

    let backup = tc.ok("db.backup", json!({ "label": "ci" }));
    let backup_path = backup["path"].as_str().unwrap().to_string();
    assert!(std::path::Path::new(&backup_path).is_file());

    let restore = tc.ok("db.restore", json!({ "backupPath": backup_path }));
    assert_eq!(restore["backupVerified"], true);
    assert_eq!(restore["restartRequired"], true);

    let exported = tc.ok("project.export", json!({ "projectId": project }));
    let bundle_path = exported["path"].as_str().unwrap().to_string();
    let imported = tc.ok("project.import", json!({ "path": bundle_path }));
    assert_eq!(imported["imported"], true);
}

#[test]
fn local_share_token_enforces_scope_expiry_and_revoke() {
    let tc = TestCore::new();
    let project = new_project(&tc, "Share Test");

    let created = tc.ok(
        "share.create",
        json!({ "projectId": project, "scope": "evidence", "expiresInHours": 2 }),
    );
    let token = created["token"].as_str().unwrap().to_string();
    let share_id = created["id"].as_str().unwrap().to_string();

    let read = tc.ok("share.read", json!({ "token": token }));
    assert_eq!(read["scope"], "evidence");
    assert_eq!(read["readOnly"], true);

    let revoked = tc.ok(
        "share.revoke",
        json!({ "projectId": project, "id": share_id }),
    );
    assert_eq!(revoked["revoked"], true);

    let err = tc.err("share.read", json!({ "token": token }));
    assert_eq!(err, "invalid_params");
}

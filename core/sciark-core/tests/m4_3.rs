//! M4.3 contract: LAN collaboration records (`lan.*`).
//!
//! The core keeps the durable half of LAN collaboration: the local device identity, the
//! account label, invite hashes, the grant ledger and the audit trail. Discovery, pairing
//! and the shared secret never reach this layer, so these tests drive the public JSON
//! surface exactly as a native client would. Every test owns a throwaway data directory.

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
    tc.ok("projects.create", json!({ "title": "LAN Lab" }))["id"]
        .as_str()
        .expect("project id")
        .to_string()
}

fn identity(tc: &TestCore) -> Value {
    tc.ok("lan.identity", json!({}))
}

fn device_id(tc: &TestCore) -> String {
    identity(tc)["device"]["deviceId"]
        .as_str()
        .expect("device id")
        .to_string()
}

fn save_account(tc: &TestCore, email: &str, display_name: Option<&str>) -> Value {
    let mut params = json!({ "email": email });
    if let Some(display_name) = display_name {
        params["displayName"] = json!(display_name);
    }
    tc.ok("lan.saveAccount", params)["account"].clone()
}

fn create_invite(tc: &TestCore, project: &str, ttl_minutes: Option<i64>) -> Value {
    let mut params = json!({ "projectId": project, "role": "participant" });
    if let Some(ttl_minutes) = ttl_minutes {
        params["ttlMinutes"] = json!(ttl_minutes);
    }
    tc.ok("lan.createInvite", params)["invite"].clone()
}

fn redeem(tc: &TestCore, invite_id: &str, code: &str, peer_id: &str, peer_name: &str) -> Value {
    tc.ok(
        "lan.redeemInvite",
        json!({
            "inviteId": invite_id,
            "code": code,
            "peer": { "deviceId": peer_id, "name": peer_name },
        }),
    )["grant"]
        .clone()
}

fn import_grant(
    tc: &TestCore,
    project: &str,
    title: &str,
    grant_id: &str,
    role: &str,
    host_device: &str,
    host_name: &str,
) -> Value {
    import_grant_with_email(
        tc,
        project,
        title,
        grant_id,
        role,
        host_device,
        host_name,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn import_grant_with_email(
    tc: &TestCore,
    project: &str,
    title: &str,
    grant_id: &str,
    role: &str,
    host_device: &str,
    host_name: &str,
    peer_email: Option<&str>,
) -> Value {
    let mut grant = json!({
        "grantId": grant_id,
        "projectId": project,
        "role": role,
        "hostDeviceId": host_device,
        "hostName": host_name,
    });
    if let Some(peer_email) = peer_email {
        grant["peerEmail"] = json!(peer_email);
    }
    tc.ok(
        "lan.importGrant",
        json!({ "projectId": project, "projectTitle": title, "grant": grant }),
    )["grant"]
        .clone()
}

fn grants(tc: &TestCore, project: Option<&str>) -> Vec<Value> {
    let params = match project {
        Some(project) => json!({ "projectId": project }),
        None => json!({}),
    };
    tc.ok("lan.grants", params)["grants"]
        .as_array()
        .expect("grants array")
        .clone()
}

fn audit_events(tc: &TestCore, project: Option<&str>, limit: Option<i64>) -> Vec<Value> {
    let mut params = json!({});
    if let Some(project) = project {
        params["projectId"] = json!(project);
    }
    if let Some(limit) = limit {
        params["limit"] = json!(limit);
    }
    tc.ok("lan.audit", params)["events"]
        .as_array()
        .expect("events array")
        .clone()
}

fn open_db(tc: &TestCore) -> rusqlite::Connection {
    rusqlite::Connection::open(tc.db_path()).expect("open the test database")
}

fn count(conn: &rusqlite::Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0))
        .expect("count query")
}

fn starts_a_project(tc: &TestCore) -> String {
    let project = new_project(tc);
    let local = device_id(tc);
    import_grant(
        tc,
        &project,
        "LAN Lab",
        "owner-grant",
        "owner",
        &local,
        "Host",
    );
    project
}

// ---------------------------------------------------------------------------
// Identity and account
// ---------------------------------------------------------------------------

#[test]
fn identity_creates_a_device_row_on_first_call() {
    let tc = TestCore::new();
    let result = identity(&tc);
    let device = &result["device"];

    assert!(!device["deviceId"].as_str().expect("device id").is_empty());
    assert_eq!(device["name"], "SciArk");
    let created = device["createdAt"].as_str().expect("createdAt");
    assert_eq!(created.len(), 24);
    assert!(created.ends_with('Z'));
    assert_eq!(device["createdAt"], device["updatedAt"]);
    assert!(result["account"].is_null());

    let conn = open_db(&tc);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM lan_identity"), 1);
}

#[test]
fn identity_is_stable_across_calls() {
    let tc = TestCore::new();
    let first = identity(&tc)["device"].clone();
    let second = identity(&tc)["device"].clone();

    assert_eq!(first["deviceId"], second["deviceId"]);
    assert_eq!(first["createdAt"], second["createdAt"]);
    let conn = open_db(&tc);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM lan_identity"), 1);
}

#[test]
fn save_identity_trims_the_name_and_keeps_the_device() {
    let tc = TestCore::new();
    let before = identity(&tc)["device"].clone();

    let device = tc.ok("lan.saveIdentity", json!({ "name": "  Field Mac  " }))["device"].clone();
    assert_eq!(device["name"], "Field Mac");
    assert_eq!(device["deviceId"], before["deviceId"]);
    assert_eq!(device["createdAt"], before["createdAt"]);
    assert!(device["updatedAt"]
        .as_str()
        .expect("updatedAt")
        .ends_with('Z'));

    let after = identity(&tc)["device"].clone();
    assert_eq!(after["name"], "Field Mac");
}

#[test]
fn save_identity_rejects_an_empty_name() {
    let tc = TestCore::new();
    let (code, message) = error_of(&tc, "lan.saveIdentity", json!({ "name": "   " }));
    assert_eq!(code, "invalid_params");
    assert_eq!(message, "params.name must be 1..60 characters");
}

#[test]
fn save_identity_rejects_a_long_name() {
    let tc = TestCore::new();
    let (code, message) = error_of(&tc, "lan.saveIdentity", json!({ "name": "n".repeat(61) }));
    assert_eq!(code, "invalid_params");
    assert_eq!(message, "params.name must be 1..60 characters");
}

#[test]
fn save_account_round_trips_through_identity() {
    let tc = TestCore::new();
    let account = save_account(&tc, " ada@example.org ", Some("Ada"));
    assert_eq!(account["email"], "ada@example.org");
    assert_eq!(account["displayName"], "Ada");
    assert!(account["updatedAt"]
        .as_str()
        .expect("updatedAt")
        .ends_with('Z'));

    let seen = identity(&tc)["account"].clone();
    assert_eq!(seen["email"], "ada@example.org");
    assert_eq!(seen["displayName"], "Ada");
}

#[test]
fn save_account_allows_an_empty_display_name() {
    let tc = TestCore::new();
    let account = save_account(&tc, "anon@example.org", None);
    assert_eq!(account["displayName"], "");

    let explicit = save_account(&tc, "anon@example.org", Some("   "));
    assert_eq!(explicit["displayName"], "");

    let conn = open_db(&tc);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM lan_account"), 1);
}

#[test]
fn save_account_rejects_malformed_emails() {
    let tc = TestCore::new();
    for email in [
        "plain",
        "a b@example.org",
        "a@b",
        "@example.org",
        "a@.org",
        "a@@b.org",
    ] {
        let (code, message) = error_of(&tc, "lan.saveAccount", json!({ "email": email }));
        assert_eq!(code, "invalid_params", "email: {email}");
        assert_eq!(
            message, "params.email must be a valid email address",
            "email: {email}"
        );
    }
}

#[test]
fn save_account_rejects_a_long_email() {
    let tc = TestCore::new();
    let email = format!("{}@example.org", "a".repeat(200));
    let (code, message) = error_of(&tc, "lan.saveAccount", json!({ "email": email }));
    assert_eq!(code, "invalid_params");
    assert_eq!(message, "params.email must be at most 200 characters");
}

#[test]
fn save_account_rejects_a_long_display_name() {
    let tc = TestCore::new();
    let (code, message) = error_of(
        &tc,
        "lan.saveAccount",
        json!({ "email": "ada@example.org", "displayName": "d".repeat(61) }),
    );
    assert_eq!(code, "invalid_params");
    assert_eq!(message, "params.displayName must be at most 60 characters");
}

#[test]
fn clear_account_is_idempotent() {
    let tc = TestCore::new();
    save_account(&tc, "ada@example.org", Some("Ada"));

    let cleared = tc.ok("lan.clearAccount", json!({}));
    assert!(cleared["account"].is_null());
    assert!(identity(&tc)["account"].is_null());

    let again = tc.ok("lan.clearAccount", json!({}));
    assert!(again["account"].is_null());
    assert!(identity(&tc)["account"].is_null());
}

// ---------------------------------------------------------------------------
// Invites
// ---------------------------------------------------------------------------

#[test]
fn create_invite_returns_an_eight_character_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);

    assert!(!invite["inviteId"].as_str().expect("invite id").is_empty());
    assert_eq!(invite["projectId"], project);
    assert_eq!(invite["role"], "participant");
    let code = invite["code"].as_str().expect("invite code");
    assert_eq!(code.chars().count(), 8);
    assert!(code
        .chars()
        .all(|character| "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".contains(character)));
    let expires = invite["expiresAt"].as_str().expect("expiresAt");
    assert_eq!(expires.len(), 24);
    assert!(expires.ends_with('Z'));
}

#[test]
fn create_invite_rejects_the_owner_role() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let (code, message) = error_of(
        &tc,
        "lan.createInvite",
        json!({ "projectId": project, "role": "owner" }),
    );
    assert_eq!(code, "invalid_params");
    assert_eq!(
        message,
        "params.role must be \"participant\": one owner only"
    );

    let (code, _) = error_of(
        &tc,
        "lan.createInvite",
        json!({ "projectId": new_project(&tc), "role": "" }),
    );
    assert_eq!(code, "invalid_params");
}

#[test]
fn create_invite_enforces_the_ttl_bounds() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    for ttl in [4, 1441] {
        let (code, message) = error_of(
            &tc,
            "lan.createInvite",
            json!({ "projectId": project, "role": "participant", "ttlMinutes": ttl }),
        );
        assert_eq!(code, "invalid_params");
        assert_eq!(
            message,
            "params.ttlMinutes must be an integer between 5 and 1440"
        );
    }
    for ttl in [5, 1440] {
        let invite = create_invite(&tc, &project, Some(ttl));
        assert!(invite["expiresAt"]
            .as_str()
            .expect("expiresAt")
            .ends_with('Z'));
    }
}

#[test]
fn create_invite_defaults_to_ten_minutes() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let with_default = create_invite(&tc, &project, None);
    let five_minutes = create_invite(&tc, &project, Some(5));
    let day = create_invite(&tc, &project, Some(1440));

    let default_expiry = with_default["expiresAt"].as_str().expect("expiresAt");
    let five_expiry = five_minutes["expiresAt"].as_str().expect("expiresAt");
    let day_expiry = day["expiresAt"].as_str().expect("expiresAt");
    assert!(default_expiry > five_expiry);
    assert!(day_expiry > default_expiry);
}

#[test]
fn create_invite_rejects_an_unknown_project() {
    let tc = TestCore::new();
    let (code, message) = error_of(
        &tc,
        "lan.createInvite",
        json!({ "projectId": "missing-project", "role": "participant" }),
    );
    assert_eq!(code, "not_found");
    assert_eq!(
        message,
        "project not found in the native database: missing-project"
    );
}

#[test]
fn create_invite_stores_only_the_sha256_hash() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");

    let conn = open_db(&tc);
    let hash: String = conn
        .query_row(
            "SELECT code_hash FROM lan_invites WHERE id = ?1",
            rusqlite::params![invite_id],
            |row| row.get(0),
        )
        .expect("stored hash");
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|character| character.is_ascii_hexdigit()));
    assert!(hash
        .chars()
        .all(|character| !character.is_ascii_uppercase()));
    assert_ne!(hash, code);
    assert_eq!(
        count(
            &conn,
            &format!("SELECT COUNT(*) FROM lan_invites WHERE code_hash = '{code}'"),
        ),
        0
    );
}

#[test]
fn redeem_invite_creates_a_participant_grant() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");

    let result = tc.ok(
        "lan.redeemInvite",
        json!({
            "inviteId": invite_id,
            "code": code,
            "peer": { "deviceId": "peer-1", "name": "Guest Laptop" },
        }),
    );
    let grant = &result["grant"];
    assert_eq!(grant["projectId"], project);
    assert_eq!(grant["projectTitle"], "LAN Lab");
    assert_eq!(grant["role"], "participant");
    assert_eq!(grant["deviceId"], "peer-1");
    assert_eq!(grant["deviceName"], "Guest Laptop");
    assert!(grant["accountEmail"].is_null());
    assert!(grant["revokedAt"].is_null());
    assert!(grant["lastSeenAt"].is_null());
    assert_eq!(result["projectId"], project);
    assert_eq!(result["projectTitle"], "LAN Lab");
    assert!(grant["createdAt"]
        .as_str()
        .expect("createdAt")
        .ends_with('Z'));

    let conn = open_db(&tc);
    let used_at: Option<String> = conn
        .query_row(
            "SELECT used_at FROM lan_invites WHERE id = ?1",
            rusqlite::params![invite_id],
            |row| row.get(0),
        )
        .expect("used_at");
    assert!(used_at.is_some());
    assert_eq!(grants(&tc, Some(&project)).len(), 1);
}

#[test]
fn redeem_invite_accepts_a_normalised_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");
    let messy = format!(
        " {} - {} ",
        code[..4].to_lowercase(),
        code[4..].to_lowercase()
    );

    let grant = redeem(&tc, invite_id, &messy, "peer-1", "Guest");
    assert_eq!(grant["role"], "participant");
}

#[test]
fn redeem_invite_rejects_a_wrong_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");
    let wrong: String = code
        .chars()
        .enumerate()
        .map(|(index, character)| {
            if index == 0 {
                if character == 'A' {
                    'B'
                } else {
                    'A'
                }
            } else {
                character
            }
        })
        .collect();

    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": invite_id,
            "code": wrong,
            "peer": { "deviceId": "peer-1", "name": "Guest" },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "invite code does not match");
    assert_eq!(grants(&tc, Some(&project)).len(), 0);
}

#[test]
fn redeem_invite_rejects_an_unknown_invite() {
    let tc = TestCore::new();
    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": "missing-invite",
            "code": "ABCDEFGH",
            "peer": { "deviceId": "peer-1", "name": "Guest" },
        }),
    );
    assert_eq!(error, "not_found");
    assert_eq!(message, "invite not found: missing-invite");
}

#[test]
fn redeem_invite_rejects_a_used_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");
    redeem(&tc, invite_id, code, "peer-1", "Guest");

    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": invite_id,
            "code": code,
            "peer": { "deviceId": "peer-2", "name": "Other Guest" },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "invite code already used");
    assert_eq!(grants(&tc, Some(&project)).len(), 1);
}

#[test]
fn redeem_invite_rejects_an_expired_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code");

    let conn = open_db(&tc);
    conn.execute(
        "UPDATE lan_invites SET expires_at = ?1 WHERE id = ?2",
        rusqlite::params!["2000-01-01T00:00:00.000Z", invite_id],
    )
    .expect("expire the invite");

    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": invite_id,
            "code": code,
            "peer": { "deviceId": "peer-1", "name": "Guest" },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "invite code expired");
}

#[test]
fn redeem_invite_records_the_peer_account() {
    let tc = TestCore::new();
    let project = new_project(&tc);

    let bare = create_invite(&tc, &project, None);
    let grant = tc.ok(
        "lan.redeemInvite",
        json!({
            "inviteId": bare["inviteId"],
            "code": bare["code"],
            "peer": {
                "deviceId": "peer-1",
                "name": "Guest",
                "account": "guest@example.org",
            },
        }),
    )["grant"]
        .clone();
    assert_eq!(grant["accountEmail"], "guest@example.org");

    let labelled = create_invite(&tc, &project, None);
    let grant = tc.ok(
        "lan.redeemInvite",
        json!({
            "inviteId": labelled["inviteId"],
            "code": labelled["code"],
            "peer": {
                "deviceId": "peer-2",
                "name": "Guest Two",
                "account": { "email": "two@example.org", "displayName": "Two" },
            },
        }),
    )["grant"]
        .clone();
    assert_eq!(grant["accountEmail"], "two@example.org");

    let empty = create_invite(&tc, &project, None);
    let grant = tc.ok(
        "lan.redeemInvite",
        json!({
            "inviteId": empty["inviteId"],
            "code": empty["code"],
            "peer": {
                "deviceId": "peer-3",
                "name": "Guest Three",
                "account": { "email": "", "displayName": "" },
            },
        }),
    )["grant"]
        .clone();
    assert!(grant["accountEmail"].is_null());
}

#[test]
fn redeem_invite_requires_a_peer_and_a_code() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);

    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": invite["inviteId"],
            "code": invite["code"],
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "params.peer is required");

    let (error, message) = error_of(
        &tc,
        "lan.redeemInvite",
        json!({
            "inviteId": invite["inviteId"],
            "code": "   ",
            "peer": { "deviceId": "peer-1", "name": "Guest" },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "params.code must be a non-empty string");
}

// ---------------------------------------------------------------------------
// Grants
// ---------------------------------------------------------------------------

#[test]
fn grants_are_empty_before_any_lan_write() {
    let tc = TestCore::new();
    assert!(grants(&tc, None).is_empty());
    assert!(audit_events(&tc, None, None).is_empty());
}

#[test]
fn import_grant_round_trips_and_keeps_created_at_on_reimport() {
    let tc = TestCore::new();
    let grant = import_grant_with_email(
        &tc,
        "project-a",
        "Project A",
        "grant-a",
        "participant",
        "host-device",
        "Host",
        Some("guest@example.org"),
    );
    assert_eq!(grant["grantId"], "grant-a");
    assert_eq!(grant["projectId"], "project-a");
    assert_eq!(grant["projectTitle"], "Project A");
    assert_eq!(grant["role"], "participant");
    assert_eq!(grant["deviceId"], "host-device");
    assert_eq!(grant["deviceName"], "Host");
    assert_eq!(grant["accountEmail"], "guest@example.org");
    assert!(grant["revokedAt"].is_null());
    assert!(grant["lastSeenAt"].is_null());
    let created = grant["createdAt"].as_str().expect("createdAt").to_string();

    let refreshed = import_grant_with_email(
        &tc,
        "project-a",
        "Project A (renamed)",
        "grant-a",
        "participant",
        "host-device",
        "Host",
        Some("guest@example.org"),
    );
    assert_eq!(refreshed["createdAt"], created);
    assert_eq!(refreshed["projectTitle"], "Project A (renamed)");
    assert_eq!(grants(&tc, None).len(), 1);
}

#[test]
fn import_grant_rejects_a_project_mismatch() {
    let tc = TestCore::new();
    let (error, message) = error_of(
        &tc,
        "lan.importGrant",
        json!({
            "projectId": "project-a",
            "projectTitle": "Project A",
            "grant": {
                "grantId": "grant-a",
                "projectId": "project-b",
                "role": "participant",
                "hostDeviceId": "host-device",
                "hostName": "Host",
            },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(
        message,
        "params.grant.projectId must match params.projectId"
    );
}

#[test]
fn import_grant_rejects_an_unknown_role() {
    let tc = TestCore::new();
    let (error, message) = error_of(
        &tc,
        "lan.importGrant",
        json!({
            "projectId": "project-a",
            "projectTitle": "Project A",
            "grant": {
                "grantId": "grant-a",
                "projectId": "project-a",
                "role": "admin",
                "hostDeviceId": "host-device",
                "hostName": "Host",
            },
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "params.grant.role must be participant or owner");
}

#[test]
fn grants_are_newest_first_and_filter_by_project() {
    let tc = TestCore::new();
    import_grant(
        &tc,
        "project-a",
        "Project A",
        "grant-1",
        "participant",
        "host-a",
        "Host A",
    );
    import_grant(
        &tc,
        "project-b",
        "Project B",
        "grant-2",
        "participant",
        "host-b",
        "Host B",
    );
    import_grant(
        &tc,
        "project-a",
        "Project A",
        "grant-3",
        "participant",
        "host-c",
        "Host C",
    );

    let all = grants(&tc, None);
    assert_eq!(all.len(), 3);
    assert_eq!(all[0]["grantId"], "grant-3");
    assert_eq!(all[1]["grantId"], "grant-2");
    assert_eq!(all[2]["grantId"], "grant-1");

    let project_a = grants(&tc, Some("project-a"));
    assert_eq!(project_a.len(), 2);
    assert_eq!(project_a[0]["grantId"], "grant-3");
    assert_eq!(project_a[1]["grantId"], "grant-1");

    let project_b = grants(&tc, Some("project-b"));
    assert_eq!(project_b.len(), 1);
    assert_eq!(project_b[0]["grantId"], "grant-2");
}

// ---------------------------------------------------------------------------
// Revocation
// ---------------------------------------------------------------------------

#[test]
fn revoke_grant_stamps_once_and_is_idempotent() {
    let tc = TestCore::new();
    import_grant(
        &tc,
        "project-a",
        "Project A",
        "grant-a",
        "participant",
        "host",
        "Host",
    );

    let revoked = tc.ok(
        "lan.revokeGrant",
        json!({ "projectId": "project-a", "grantId": "grant-a" }),
    )["grant"]
        .clone();
    let revoked_at = revoked["revokedAt"]
        .as_str()
        .expect("revokedAt")
        .to_string();
    assert!(revoked_at.ends_with('Z'));

    let again = tc.ok(
        "lan.revokeGrant",
        json!({ "projectId": "project-a", "grantId": "grant-a" }),
    )["grant"]
        .clone();
    assert_eq!(again["revokedAt"], revoked_at);

    let events = audit_events(&tc, Some("project-a"), None);
    let revokes = events
        .iter()
        .filter(|event| event["event"] == "grant.revoked")
        .count();
    assert_eq!(revokes, 1);
}

#[test]
fn revoke_grant_rejects_an_unknown_or_foreign_grant() {
    let tc = TestCore::new();
    import_grant(
        &tc,
        "project-a",
        "Project A",
        "grant-a",
        "participant",
        "host",
        "Host",
    );

    let (error, message) = error_of(
        &tc,
        "lan.revokeGrant",
        json!({ "projectId": "project-a", "grantId": "missing-grant" }),
    );
    assert_eq!(error, "not_found");
    assert_eq!(message, "grant not found: missing-grant");

    let (error, _) = error_of(
        &tc,
        "lan.revokeGrant",
        json!({ "projectId": "project-b", "grantId": "grant-a" }),
    );
    assert_eq!(error, "not_found");
}

// ---------------------------------------------------------------------------
// Ownership transfer
// ---------------------------------------------------------------------------

#[test]
fn transfer_ownership_promotes_the_target_and_demotes_the_actor() {
    let tc = TestCore::new();
    let project = starts_a_project(&tc);
    let local = device_id(&tc);
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "guest-grant",
        "participant",
        "peer-device",
        "Guest",
    );

    let result = tc.ok(
        "lan.transferOwnership",
        json!({
            "projectId": project,
            "toGrantId": "guest-grant",
            "actorDeviceId": local,
        }),
    );
    assert_eq!(result["ownerGrantId"], "guest-grant");
    assert_eq!(result["previousOwnerGrantId"], "owner-grant");

    let ledger = grants(&tc, Some(&project));
    let guest = ledger
        .iter()
        .find(|grant| grant["grantId"] == "guest-grant")
        .expect("guest grant");
    let owner = ledger
        .iter()
        .find(|grant| grant["grantId"] == "owner-grant")
        .expect("owner grant");
    assert_eq!(guest["role"], "owner");
    assert_eq!(owner["role"], "participant");
}

#[test]
fn transfer_ownership_rejects_a_non_owner_actor() {
    let tc = TestCore::new();
    let project = starts_a_project(&tc);
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "guest-grant",
        "participant",
        "peer-device",
        "Guest",
    );

    let (error, message) = error_of(
        &tc,
        "lan.transferOwnership",
        json!({
            "projectId": project,
            "toGrantId": "guest-grant",
            "actorDeviceId": "stranger",
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "actor is not the owner");
}

#[test]
fn transfer_ownership_rejects_a_revoked_target() {
    let tc = TestCore::new();
    let project = starts_a_project(&tc);
    let local = device_id(&tc);
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "guest-grant",
        "participant",
        "peer-device",
        "Guest",
    );
    tc.ok(
        "lan.revokeGrant",
        json!({ "projectId": project, "grantId": "guest-grant" }),
    );

    let (error, message) = error_of(
        &tc,
        "lan.transferOwnership",
        json!({
            "projectId": project,
            "toGrantId": "guest-grant",
            "actorDeviceId": local,
        }),
    );
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "target grant is revoked");
}

#[test]
fn transfer_ownership_rejects_an_unknown_target() {
    let tc = TestCore::new();
    let project = starts_a_project(&tc);
    let local = device_id(&tc);

    let (error, message) = error_of(
        &tc,
        "lan.transferOwnership",
        json!({
            "projectId": project,
            "toGrantId": "missing-grant",
            "actorDeviceId": local,
        }),
    );
    assert_eq!(error, "not_found");
    assert_eq!(message, "grant not found: missing-grant");
}

// ---------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------

#[test]
fn audit_captures_every_m4_3_event_newest_first() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let local = device_id(&tc);
    let invite = create_invite(&tc, &project, None);
    redeem(
        &tc,
        invite["inviteId"].as_str().expect("invite id"),
        invite["code"].as_str().expect("invite code"),
        "peer-a",
        "Peer A",
    );
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "owner-grant",
        "owner",
        &local,
        "Host",
    );
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "guest-grant",
        "participant",
        "peer-a",
        "Peer A",
    );
    import_grant(
        &tc,
        &project,
        "LAN Lab",
        "doomed-grant",
        "participant",
        "peer-b",
        "Peer B",
    );
    tc.ok(
        "lan.revokeGrant",
        json!({ "projectId": project, "grantId": "doomed-grant" }),
    );
    tc.ok(
        "lan.transferOwnership",
        json!({ "projectId": project, "toGrantId": "guest-grant", "actorDeviceId": local }),
    );

    let events = audit_events(&tc, Some(&project), None);
    let names: Vec<&str> = events
        .iter()
        .map(|event| event["event"].as_str().expect("event name"))
        .collect();
    for expected in [
        "invite.created",
        "invite.redeemed",
        "grant.imported",
        "grant.revoked",
        "ownership.transferred",
    ] {
        assert!(
            names.contains(&expected),
            "missing audit event {expected}: {names:?}"
        );
    }
    assert_eq!(names[0], "ownership.transferred", "newest event first");
    for event in &events {
        assert_eq!(event["projectId"], project);
        assert!(!event["eventId"].as_str().expect("event id").is_empty());
        assert!(event["at"].as_str().expect("at").ends_with('Z'));
        assert!(!event["detail"].as_str().expect("detail").is_empty());
    }
}

#[test]
fn audit_honours_the_limit_and_project_filter() {
    let tc = TestCore::new();
    let project_a = new_project(&tc);
    let project_b = new_project(&tc);
    for iter in 0..3 {
        import_grant(
            &tc,
            &project_a,
            "Project A",
            &format!("grant-a-{iter}"),
            "participant",
            "host-a",
            "Host A",
        );
        import_grant(
            &tc,
            &project_b,
            "Project B",
            &format!("grant-b-{iter}"),
            "participant",
            "host-b",
            "Host B",
        );
    }

    let all = audit_events(&tc, None, Some(50));
    assert_eq!(all.len(), 6);
    assert_eq!(audit_events(&tc, None, Some(2)).len(), 2);

    let only_a = audit_events(&tc, Some(&project_a), Some(50));
    assert_eq!(only_a.len(), 3);
    assert!(only_a.iter().all(|event| event["projectId"] == *project_a));

    let (error, message) = error_of(&tc, "lan.audit", json!({ "limit": 0 }));
    assert_eq!(error, "invalid_params");
    assert_eq!(message, "params.limit must be an integer between 1 and 200");

    let (error, _) = error_of(&tc, "lan.audit", json!({ "limit": 201 }));
    assert_eq!(error, "invalid_params");
}

#[test]
fn audit_details_never_leak_the_invite_code_or_hash() {
    let tc = TestCore::new();
    let project = new_project(&tc);
    let invite = create_invite(&tc, &project, None);
    let invite_id = invite["inviteId"].as_str().expect("invite id");
    let code = invite["code"].as_str().expect("invite code").to_string();
    redeem(&tc, invite_id, &code, "peer-a", "Peer A");

    let conn = open_db(&tc);
    let hash: String = conn
        .query_row(
            "SELECT code_hash FROM lan_invites WHERE id = ?1",
            rusqlite::params![invite_id],
            |row| row.get(0),
        )
        .expect("stored hash");

    let details: Vec<String> = audit_events(&tc, Some(&project), None)
        .iter()
        .map(|event| event["detail"].as_str().expect("detail").to_string())
        .collect();
    let joined = details.join(" | ");
    assert!(!joined.contains(&code), "audit detail leaked the code");
    assert!(!joined.contains(&hash), "audit detail leaked the hash");
    assert!(details.iter().any(|detail| detail.contains(invite_id)));
}

// ---------------------------------------------------------------------------
// Release plumbing
// ---------------------------------------------------------------------------

#[test]
fn version_reports_the_m4_3_release() {
    let tc = TestCore::new();
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(CONTRACT_VERSION, 1);

    let result = tc.ok("core.version", json!({}));
    assert_eq!(result["version"], VERSION);
    assert_eq!(result["contract"], 1);
}

//! Phase 21 (1.0.0 GA) integration tests: AI Compliance Passport, publisher templates,
//! approved loopback MCP client registry, and local performance micro-benchmark.

mod common;

use common::TestCore;
use serde_json::json;

#[test]
fn compliance_templates_and_passport_roundtrip() {
    let tc = TestCore::new();
    let created = tc.ok("projects.create", json!({ "title": "GA Compliance Test" }));
    let pid = created["id"].as_str().expect("project id");

    let templates = tc.ok("compliance.templates", json!({}));
    assert_eq!(templates["count"].as_u64(), Some(6));

    let passport = tc.ok(
        "compliance.passport",
        json!({ "projectId": pid, "templateId": "nsfc" }),
    );
    assert_eq!(passport["templateId"].as_str(), Some("nsfc"));
    assert_eq!(passport["containsSecrets"].as_bool(), Some(false));
    assert!(passport["passportHash"]
        .as_str()
        .is_some_and(|h| h.len() == 64));
    assert!(passport["markdown"]
        .as_str()
        .is_some_and(|m| m.contains("NSFC")));
}

#[test]
fn mcp_client_registry_and_perf_benchmark() {
    let tc = TestCore::new();

    // Reject non-loopback HTTP endpoints.
    let bad = tc.err(
        "mcp.client.approve",
        json!({ "name": "Bad", "endpoint": "https://evil.example/mcp" }),
    );
    assert_eq!(bad, "invalid_params");

    let approved = tc.ok(
        "mcp.client.approve",
        json!({
            "name": "Local Claude",
            "endpoint": "stdio://sciark-mcp",
            "scopes": ["read:library", "read:evidence"]
        }),
    );
    let cid = approved["id"].as_str().expect("client id");
    assert_eq!(approved["status"].as_str(), Some("approved"));

    let listed = tc.ok("mcp.client.list", json!({}));
    assert_eq!(listed["count"].as_u64(), Some(1));

    let revoked = tc.ok("mcp.client.revoke", json!({ "id": cid }));
    assert_eq!(revoked["status"].as_str(), Some("revoked"));

    let bench = tc.ok("perf.benchmark", json!({}));
    assert!(bench["tables"].as_i64().unwrap_or(0) > 10);
    assert!(bench["withinBudget"].as_bool().unwrap_or(false));
}

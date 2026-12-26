//! Phase 16 (0.40.0) integration test: offline synthetic sandbox demo project seeding.

mod common;

use common::TestCore;
use serde_json::json;

#[test]
fn sandbox_seed_demo_creates_complete_offline_project() {
    let tc = TestCore::new();
    let seeded = tc.ok("sandbox.seedDemo", json!({}));
    assert_eq!(seeded["isDemo"], true);
    let pid = seeded["projectId"].as_str().unwrap().to_string();

    let papers = tc.ok("papers.list", json!({ "projectId": pid }));
    assert_eq!(papers["total"], 6);

    let plans = tc.ok("plan.list", json!({ "projectId": pid }));
    assert_eq!(plans["items"].as_array().unwrap().len(), 2);

    let stats = tc.ok("practice.stats", json!({ "projectId": pid }));
    assert_eq!(stats["total"], 2);

    let drafts = tc.ok("drafts.list", json!({ "projectId": pid }));
    assert_eq!(drafts["drafts"].as_array().unwrap().len(), 1);
}

//! M2.5 contract tests: deterministic page-schema heuristics and their
//! persistence in `settings.json` next to the campus school selection.

mod common;

use std::fs;

use common::TestCore;
use serde_json::{json, Value};

const SEARCH_URL: &str = "https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852/wos/woscc/basic-search";

const PAGE_SCHEMA_KEYS: [&str; 21] = [
    "id",
    "school",
    "source",
    "platformId",
    "url",
    "title",
    "queryInputSelector",
    "submitSelector",
    "itemSelector",
    "titleSelector",
    "linkSelector",
    "authorsSelector",
    "yearSelector",
    "venueSelector",
    "abstractSelector",
    "nextPageSelector",
    "generatedBy",
    "confidence",
    "aiModel",
    "capturedAt",
    "notes",
];

fn search_probe() -> Value {
    json!({
        "url": SEARCH_URL,
        "title": "Web of Science - 检索",
        "source": "campus-db-1",
        "platformId": "web_of_science",
        "loginWall": false,
        "captcha": false,
        "capturedAt": "2026-11-22T00:00:00.000Z",
        "forms": [{
            "selector": "form#search-form",
            "action": "/wos/woscc/basic-search",
            "method": "get",
            "inputs": [
                { "name": "q", "type": "text", "placeholder": "检索论文标题", "selector": "input#searchInput" },
                { "name": "searchType", "type": "hidden", "placeholder": "title", "selector": "input[name=\"searchType\"]" },
                { "name": "", "type": "submit", "placeholder": "", "selector": "button#search-button" }
            ]
        }],
        "candidates": [{
            "selector": "div.search-results-item",
            "count": 12,
            "sampleTitles": [
                "A Review of Deep Learning for Scientific Discovery",
                "Campus Access and Federated Identity",
                "Bibliometrics in Practice"
            ]
        }],
        "text": "Web of Science 检索 结果 12 条"
    })
}

/// A fully populated Electron payload with every key of `CampusPageSchema`.
fn electron_schema(id: &str) -> Value {
    json!({
        "id": id,
        "school": "青岛科技大学",
        "source": "campus-db-1",
        "platformId": "web_of_science",
        "url": SEARCH_URL,
        "title": "Web of Science results",
        "queryInputSelector": "input#searchInput",
        "submitSelector": "button[type=\"submit\"]",
        "itemSelector": "div.search-results-item",
        "titleSelector": "div.search-results-item a",
        "linkSelector": "div.search-results-item a",
        "authorsSelector": "div.search-results-item .authors",
        "yearSelector": "div.search-results-item .year",
        "venueSelector": "div.search-results-item .journal",
        "abstractSelector": "div.search-results-item .abstract",
        "nextPageSelector": "a[rel=\"next\"]",
        "generatedBy": "ai",
        "confidence": 0.87,
        "aiModel": "deepseek-chat",
        "capturedAt": "2026-11-22T00:00:00.000Z",
        "notes": "Model refined selectors."
    })
}

fn assert_electron_shape(schema: &Value) {
    let object = schema.as_object().expect("schema must be an object");
    assert_eq!(
        object.len(),
        PAGE_SCHEMA_KEYS.len(),
        "unexpected schema keys: {object:?}"
    );
    for key in PAGE_SCHEMA_KEYS {
        assert!(object.contains_key(key), "schema is missing {key}");
    }
}

#[test]
fn propose_derives_the_gate_m4_selectors_from_form_and_candidates() {
    let tc = TestCore::new();
    let proposed = tc.ok(
        "campus.proposePageSchema",
        json!({ "probe": search_probe() }),
    );

    let schema = &proposed["schema"];
    assert_electron_shape(schema);
    assert_eq!(schema["generatedBy"], "heuristic");
    assert_eq!(schema["source"], "campus-db-1");
    assert_eq!(schema["platformId"], "web_of_science");
    assert_eq!(schema["url"], SEARCH_URL);
    assert_eq!(schema["queryInputSelector"], "input#searchInput");
    assert_eq!(schema["submitSelector"], "button#search-button");
    assert_eq!(schema["itemSelector"], "div.search-results-item");
    assert_eq!(schema["titleSelector"], "div.search-results-item a");
    assert_eq!(schema["linkSelector"], "div.search-results-item a");
    assert_eq!(
        schema["authorsSelector"],
        "div.search-results-item [class*=\"author\"], div.search-results-item .authors"
    );
    assert_eq!(
        schema["yearSelector"],
        "div.search-results-item [class*=\"year\"], div.search-results-item .date"
    );
    assert_eq!(
        schema["venueSelector"],
        "div.search-results-item [class*=\"source\"], div.search-results-item [class*=\"journal\"], div.search-results-item .journal"
    );
    assert_eq!(
        schema["abstractSelector"],
        "div.search-results-item [class*=\"abstract\"], div.search-results-item .abstract, div.search-results-item .summary"
    );
    assert_eq!(
        schema["nextPageSelector"],
        "a[rel=\"next\"], .pagination a.next, a[class*=\"next\"], a[title*=\"下一页\"], a[title*=\"Next\"]"
    );
    assert_eq!(proposed["confidence"], 0.9);
    assert_eq!(schema["confidence"], 0.9);
    // URL-derived ids keep repeated proposals for one page on the same row.
    assert_eq!(schema["id"], "page-075432d3841a156f");
    assert_eq!(
        proposed["notes"],
        "来源：校内数据库 1。 启发式捕获：1 个表单、1 组候选条目。"
    );
    assert_eq!(schema["notes"], proposed["notes"]);

    // The heuristics are deterministic: the same probe yields the same schema.
    let again = tc.ok(
        "campus.proposePageSchema",
        json!({ "probe": search_probe() }),
    );
    assert_eq!(again, proposed);
    // Proposing never writes settings.json.
    assert!(!tc.dir().join("settings.json").exists());
}

#[test]
fn login_wall_and_captcha_lower_confidence_and_appear_in_notes() {
    let tc = TestCore::new();
    let mut probe = search_probe();
    probe["loginWall"] = json!(true);
    probe["captcha"] = json!(true);

    let proposed = tc.ok("campus.proposePageSchema", json!({ "probe": probe }));
    assert_eq!(proposed["confidence"], 0.6);
    let notes = proposed["notes"].as_str().expect("notes");
    assert!(notes.contains("检测到登录墙"), "notes: {notes}");
    assert!(notes.contains("检测到验证码/人机验证"), "notes: {notes}");
    assert!(
        proposed["confidence"]
            .as_f64()
            .expect("confidence")
            .clamp(0.2, 0.9)
            == 0.6
    );

    // A wall without candidates is still clamped into the published range.
    let bare = tc.ok(
        "campus.proposePageSchema",
        json!({ "probe": { "url": SEARCH_URL, "loginWall": true } }),
    );
    assert_eq!(bare["confidence"], 0.2);
    let notes = bare["notes"].as_str().expect("notes");
    assert!(
        notes.contains("未识别到稳定的结果条目容器"),
        "notes: {notes}"
    );
}

#[test]
fn sparse_probe_keeps_empty_item_selectors() {
    let tc = TestCore::new();
    let probe = json!({
        "url": SEARCH_URL,
        "forms": [{
            "selector": "form",
            "inputs": [
                { "name": "keyword", "type": "text", "placeholder": "", "selector": "" },
                { "name": "", "type": "submit", "placeholder": "", "selector": "" }
            ]
        }],
        "candidates": [
            { "selector": "div.too-small", "count": 2, "sampleTitles": ["one"] }
        ]
    });
    let proposed = tc.ok("campus.proposePageSchema", json!({ "probe": probe }));
    let schema = &proposed["schema"];

    assert_eq!(schema["queryInputSelector"], "input[name=\"keyword\"]");
    assert_eq!(schema["submitSelector"], "input[type=\"submit\"]");
    assert_eq!(schema["itemSelector"], "");
    assert_eq!(schema["titleSelector"], "");
    assert_eq!(schema["linkSelector"], "");
    assert_eq!(schema["nextPageSelector"], "");
    assert_eq!(proposed["confidence"], 0.45);
    assert!(proposed["notes"]
        .as_str()
        .expect("notes")
        .contains("未识别到稳定的结果条目容器"));
}

#[test]
fn propose_requires_a_non_empty_probe_url() {
    let tc = TestCore::new();
    assert_eq!(
        tc.err("campus.proposePageSchema", json!({})),
        "invalid_params"
    );
    assert_eq!(
        tc.err("campus.proposePageSchema", json!({ "probe": {} })),
        "invalid_params"
    );
    assert_eq!(
        tc.err(
            "campus.proposePageSchema",
            json!({ "probe": { "url": "   ", "title": "空白" } })
        ),
        "invalid_params"
    );
    assert_eq!(
        tc.err("campus.proposePageSchema", json!({ "probe": [] })),
        "invalid_params"
    );
}

#[test]
fn page_schemas_round_trip_through_settings_json() {
    let tc = TestCore::new();
    fs::write(
        tc.dir().join("settings.json"),
        r#"{"version":2,"ui":{"theme":"herbarium"},"ai":{"baseUrl":"https://example.invalid"},"campus":{"school":{"name":"青岛科技大学"}}}"#,
    )
    .expect("seed settings");

    let listed = tc.ok("campus.pageSchemas", json!({}));
    assert_eq!(listed["schemas"], json!([]));

    let mut schema = electron_schema("");
    schema["id"] = json!("");
    let saved = tc.ok("campus.savePageSchema", json!({ "schema": schema }));
    let id = saved["schema"]["id"].as_str().expect("generated id");
    assert_eq!(id.len(), 36, "expected a UUID: {id}");
    assert_eq!(id.matches('-').count(), 4, "expected a UUID: {id}");
    assert_eq!(saved["schema"]["generatedBy"], "ai");
    assert_eq!(saved["schemas"].as_array().expect("schemas").len(), 1);

    let listed = tc.ok("campus.pageSchemas", json!({}));
    assert_eq!(listed["schemas"], saved["schemas"]);
    assert_eq!(listed["schemas"][0]["id"], id);

    // The list lives under campus.pageSchemas and everything else is preserved.
    let raw: Value =
        serde_json::from_str(&fs::read_to_string(tc.dir().join("settings.json")).expect("read"))
            .expect("settings json");
    assert_eq!(
        raw["campus"]["pageSchemas"]
            .as_array()
            .expect("array")
            .len(),
        1
    );
    assert_eq!(raw["campus"]["pageSchemas"][0]["id"], id);
    assert_eq!(raw["campus"]["school"]["name"], "青岛科技大学");
    assert_eq!(raw["ai"]["baseUrl"], "https://example.invalid");
    assert_eq!(raw["ui"]["theme"], "herbarium");

    let settings = tc.ok("settings.get", json!({}));
    assert_eq!(settings["theme"], "herbarium");

    let deleted = tc.ok("campus.deletePageSchema", json!({ "id": id }));
    assert_eq!(deleted["deleted"], true);
    assert_eq!(deleted["schemas"], json!([]));
    let raw: Value =
        serde_json::from_str(&fs::read_to_string(tc.dir().join("settings.json")).expect("read"))
            .expect("settings json");
    assert_eq!(raw["campus"]["pageSchemas"], json!([]));
    assert_eq!(raw["campus"]["school"]["name"], "青岛科技大学");

    let again = tc.ok("campus.deletePageSchema", json!({ "id": id }));
    assert_eq!(again["deleted"], false);
    assert_eq!(
        tc.err("campus.deletePageSchema", json!({ "id": "  " })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("campus.deletePageSchema", json!({})),
        "invalid_params"
    );
}

#[test]
fn save_is_an_upsert_by_id() {
    let tc = TestCore::new();
    let mut schema = electron_schema("page-upsert");
    schema["title"] = json!("First capture");
    let first = tc.ok("campus.savePageSchema", json!({ "schema": schema }));
    assert_eq!(first["schema"]["title"], "First capture");

    let mut updated = electron_schema("page-upsert");
    updated["title"] = json!("Refined capture");
    updated["confidence"] = json!(0.5);
    let second = tc.ok("campus.savePageSchema", json!({ "schema": updated }));
    assert_eq!(second["schema"]["title"], "Refined capture");
    assert_eq!(second["schema"]["confidence"], 0.5);
    assert_eq!(second["schemas"].as_array().expect("schemas").len(), 1);
    assert_eq!(second["schemas"][0]["title"], "Refined capture");

    // Unknown provenance degrades to the heuristic label instead of storing noise.
    let mut unknown = electron_schema("page-unknown");
    unknown["generatedBy"] = json!("robot");
    let saved = tc.ok("campus.savePageSchema", json!({ "schema": unknown }));
    assert_eq!(saved["schema"]["generatedBy"], "heuristic");
}

#[test]
fn save_accepts_electron_payloads_trims_selectors_and_strips_unknown_fields() {
    let tc = TestCore::new();
    let mut schema = electron_schema("page-electron");
    schema["legacySelector"] = json!("div.legacy");
    schema["itemSelector"] = json!("i".repeat(500));
    schema["confidence"] = json!(4.2);
    schema["notes"] = json!("  padded notes  ");

    let saved = tc.ok("campus.savePageSchema", json!({ "schema": schema }));
    let stored = &saved["schema"];

    assert_electron_shape(stored);
    assert_eq!(
        stored["itemSelector"].as_str().expect("selector").len(),
        400
    );
    assert_eq!(stored["confidence"], 1.0);
    assert_eq!(stored["notes"], "padded notes");
    assert_eq!(stored["aiModel"], "deepseek-chat");
    assert_eq!(stored["school"], "青岛科技大学");
    assert!(stored.get("legacySelector").is_none());

    assert_eq!(tc.err("campus.savePageSchema", json!({})), "invalid_params");
    assert_eq!(
        tc.err("campus.savePageSchema", json!({ "schema": [] })),
        "invalid_params"
    );
}

#[test]
fn page_schemas_are_capped_at_one_hundred_entries() {
    let tc = TestCore::new();
    for index in 0..101 {
        let mut schema = electron_schema(&format!("page-{index:03}"));
        schema["title"] = json!(format!("Capture {index}"));
        tc.ok("campus.savePageSchema", json!({ "schema": schema }));
    }

    let listed = tc.ok("campus.pageSchemas", json!({}));
    let schemas = listed["schemas"].as_array().expect("schemas");
    assert_eq!(schemas.len(), 100);
    assert_eq!(schemas[0]["id"], "page-001");
    assert_eq!(schemas[99]["id"], "page-100");
}

#[test]
fn malformed_settings_are_not_overwritten_by_page_schemas() {
    let tc = TestCore::new();
    fs::write(tc.dir().join("settings.json"), "{not json").expect("seed");

    let listed = tc.ok("campus.pageSchemas", json!({}));
    assert_eq!(listed["schemas"], json!([]));
    assert_eq!(
        tc.err(
            "campus.savePageSchema",
            json!({ "schema": electron_schema("page-broken") })
        ),
        "storage_error"
    );

    let raw = fs::read_to_string(tc.dir().join("settings.json")).expect("settings");
    assert_eq!(raw, "{not json");
}

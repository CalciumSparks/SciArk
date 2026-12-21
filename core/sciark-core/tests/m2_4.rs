//! M2.4 contract tests: bundled campus registry, WebVPN derivation and school
//! selection persistence.

mod common;

use std::fs;

use common::TestCore;
use sciark_core::campus;
use serde_json::{json, Value};

const WOS_TOKEN: &str = "77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852";
const LIBRARY_TOKEN: &str =
    "77726476706e69737468656265737421fcfe438e2622711e6f1d9ab8d6502720771750";

fn hex_bytes(value: &str) -> Vec<u8> {
    assert_eq!(value.len() % 2, 0, "odd hex length");
    (0..value.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&value[index..index + 2], 16).expect("hex"))
        .collect()
}

#[test]
fn registry_exposes_the_bundled_stats_and_platforms() {
    let tc = TestCore::new();
    let registry = tc.ok("campus.registry", json!({}));

    assert_eq!(registry["schema"], "sciark-campus-registry@1");
    assert_eq!(registry["stats"]["schools"], 3278);
    assert_eq!(registry["stats"]["withWebvpn"], 835);
    assert_eq!(registry["stats"]["entries"], 8730);
    assert_eq!(registry["stats"]["withEntries"], 291);
    assert_eq!(registry["stats"]["carsi"], 993);
    assert_eq!(
        registry["platforms"].as_array().expect("platforms").len(),
        30
    );
    assert_eq!(registry["platforms"][0]["id"], "web_of_science");
}

#[test]
fn qust_detail_derives_thirty_database_templates_plus_channels() {
    let tc = TestCore::new();
    let detail = tc.ok("campus.school", json!({ "name": "青岛科技大学" }));

    assert_eq!(detail["name"], "青岛科技大学");
    assert_eq!(detail["access"], "webvpn");
    assert_eq!(detail["vpn"]["host"], "wvpn.qust.edu.cn");
    assert_eq!(detail["entries"].as_object().expect("entries").len(), 30);
    assert_eq!(detail["entryCount"], 30);
    assert_eq!(
        detail["entries"]["web_of_science"],
        format!("https://wvpn.qust.edu.cn/https/{WOS_TOKEN}/")
    );

    let templates = detail["templates"].as_object().expect("templates");
    assert_eq!(templates.len(), 33);
    for index in 1..=30 {
        assert!(
            templates.contains_key(&format!("campus-db-{index}")),
            "missing campus-db-{index}"
        );
    }
    assert!(templates.contains_key("cnki"));
    assert!(templates.contains_key("wanfang"));
    assert!(templates.contains_key("scholar"));
    assert_eq!(
        templates["campus-db-1"],
        format!("https://wvpn.qust.edu.cn/https/{WOS_TOKEN}/wos/woscc/basic-search")
    );
    assert!(templates["campus-db-30"]
        .as_str()
        .expect("db-30 template")
        .starts_with("https://wvpn.qust.edu.cn/https/"));
    assert!(templates["cnki"]
        .as_str()
        .expect("cnki")
        .contains("?kw={q}"));
    assert!(templates["wanfang"]
        .as_str()
        .expect("wanfang")
        .contains("?q={q}"));
    assert!(templates["scholar"]
        .as_str()
        .expect("scholar")
        .contains("?q={q}"));
}

#[test]
fn derive_entry_matches_both_reference_tokens() {
    let tc = TestCore::new();
    let wos = tc.ok(
        "campus.deriveEntry",
        json!({ "vpnHost": "wvpn.qust.edu.cn", "target": "www.webofscience.com" }),
    );
    assert_eq!(wos["token"], WOS_TOKEN);
    assert_eq!(wos["host"], "www.webofscience.com");
    assert_eq!(wos["path"], "/");
    assert_eq!(
        wos["url"],
        format!("https://wvpn.qust.edu.cn/https/{WOS_TOKEN}/")
    );

    let library = tc.ok(
        "campus.deriveEntry",
        json!({
            "vpnHost": "wvpn.qust.edu.cn",
            "key": "wrdvpnisthebest!",
            "target": "https://library.qust.edu.cn/"
        }),
    );
    assert_eq!(library["token"], LIBRARY_TOKEN);
    assert_eq!(library["host"], "library.qust.edu.cn");
    assert_eq!(
        library["url"],
        format!("https://wvpn.qust.edu.cn/https/{LIBRARY_TOKEN}/")
    );

    // A path and query are appended to the derived URL unchanged.
    let search = tc.ok(
        "campus.deriveEntry",
        json!({
            "host": "wvpn.qust.edu.cn",
            "target": "https://www.sciencedirect.com/search?qs={q}"
        }),
    );
    assert!(search["url"]
        .as_str()
        .expect("url")
        .ends_with("/search?qs={q}"));

    assert_eq!(
        tc.err(
            "campus.deriveEntry",
            json!({ "vpnHost": "wvpn.qust.edu.cn", "key": "too-short", "target": "x" })
        ),
        "invalid_params"
    );
}

#[test]
fn aes_128_matches_the_fips_197_vector() {
    let key: [u8; 16] = hex_bytes("000102030405060708090a0b0c0d0e0f")
        .try_into()
        .expect("key");
    let plaintext: [u8; 16] = hex_bytes("00112233445566778899aabbccddeeff")
        .try_into()
        .expect("plaintext");
    assert_eq!(
        campus::aes::hex(&campus::aes::encrypt_block(&key, &plaintext)),
        "69c4e0d86a7b0430d8cdb78070b4c55a"
    );
}

#[test]
fn search_ranks_by_name_prefix_and_alias() {
    let tc = TestCore::new();

    let exact = tc.ok(
        "campus.searchSchools",
        json!({ "query": "青岛科技大学", "limit": 5 }),
    );
    assert_eq!(exact["total"], 2);
    assert_eq!(exact["schools"][0]["name"], "青岛科技大学");
    assert_eq!(exact["schools"][0]["vpnHost"], "wvpn.qust.edu.cn");
    assert_eq!(exact["schools"][0]["entryCount"], 30);
    assert_eq!(exact["schools"][0]["access"], "webvpn");
    assert_eq!(exact["schools"][1]["name"], "青岛科技大学高密校区");

    let prefix = tc.ok("campus.searchSchools", json!({ "query": "青岛科技" }));
    assert_eq!(prefix["total"], 2);
    assert_eq!(prefix["schools"][0]["name"], "青岛科技大学");

    let alias = tc.ok(
        "campus.searchSchools",
        json!({ "query": "安徽大学 - 研究生", "limit": 5 }),
    );
    assert_eq!(alias["schools"][0]["name"], "安徽大学");

    let root = tc.ok("campus.searchSchools", json!({ "query": "qust.edu.cn" }));
    let names: Vec<&str> = root["schools"]
        .as_array()
        .expect("schools")
        .iter()
        .map(|school| school["name"].as_str().expect("name"))
        .collect();
    assert!(names.contains(&"青岛科技大学"));
}

#[test]
fn search_filters_access_and_clamps_the_limit() {
    let tc = TestCore::new();

    let webvpn = tc.ok(
        "campus.searchSchools",
        json!({ "filter": "webvpn", "limit": 5 }),
    );
    assert_eq!(webvpn["total"], 835);
    assert_eq!(webvpn["schools"].as_array().expect("schools").len(), 5);
    for school in webvpn["schools"].as_array().expect("schools") {
        assert!(!school["vpnHost"].as_str().expect("vpnHost").is_empty());
    }

    let carsi = tc.ok(
        "campus.searchSchools",
        json!({ "filter": "carsi", "limit": 3 }),
    );
    assert_eq!(carsi["total"], 993);
    assert_eq!(carsi["schools"].as_array().expect("schools").len(), 3);
    for school in carsi["schools"].as_array().expect("schools") {
        assert!(!school["carsiIdp"].as_str().expect("carsiIdp").is_empty());
    }

    let none = tc.ok(
        "campus.searchSchools",
        json!({ "access": "none", "limit": 4 }),
    );
    assert_eq!(none["total"], 288);
    for school in none["schools"].as_array().expect("schools") {
        assert_eq!(school["access"], "none");
    }

    let all = tc.ok("campus.searchSchools", json!({ "limit": 500 }));
    assert_eq!(all["total"], 3278);
    assert_eq!(all["schools"].as_array().expect("schools").len(), 200);

    assert_eq!(
        tc.err("campus.searchSchools", json!({ "filter": "bogus" })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("campus.searchSchools", json!({ "limit": 0 })),
        "invalid_params"
    );
}

#[test]
fn unknown_school_is_not_found() {
    let tc = TestCore::new();
    assert_eq!(
        tc.err("campus.school", json!({ "name": "不存在的大学" })),
        "not_found"
    );
    assert_eq!(
        tc.err("campus.school", json!({ "name": "  " })),
        "invalid_params"
    );
    assert_eq!(
        tc.err("campus.applySchool", json!({ "name": "不存在的大学" })),
        "not_found"
    );
}

#[test]
fn apply_school_persists_the_selection_and_preserves_settings() {
    let tc = TestCore::new();
    fs::write(
        tc.dir().join("settings.json"),
        r#"{"version":2,"ui":{"theme":"herbarium"},"ai":{"baseUrl":"https://example.invalid"}}"#,
    )
    .expect("seed settings");

    let before = tc.ok("campus.selectedSchool", json!({}));
    assert!(before["school"].is_null());

    let applied = tc.ok("campus.applySchool", json!({ "name": "青岛科技大学" }));
    assert_eq!(applied["school"]["name"], "青岛科技大学");
    assert_eq!(applied["school"]["vpnHost"], "wvpn.qust.edu.cn");
    assert_eq!(applied["school"]["vpnType"], "wrdvpn");
    assert_eq!(
        applied["school"]["templates"]
            .as_object()
            .expect("templates")
            .len(),
        33
    );
    assert_eq!(
        applied["school"]["entries"]
            .as_object()
            .expect("entries")
            .len(),
        30
    );
    assert!(!applied["school"]["derivedAt"]
        .as_str()
        .expect("derivedAt")
        .is_empty());
    assert_eq!(
        applied["settings"]["campus"]["school"]["name"],
        "青岛科技大学"
    );
    assert_eq!(applied["settings"]["theme"], "herbarium");

    let after = tc.ok("campus.selectedSchool", json!({}));
    assert_eq!(after["school"], applied["school"]);

    let raw: Value =
        serde_json::from_str(&fs::read_to_string(tc.dir().join("settings.json")).expect("read"))
            .expect("settings json");
    assert_eq!(raw["ai"]["baseUrl"], "https://example.invalid");
    assert_eq!(raw["campus"]["school"]["name"], "青岛科技大学");
}

#[test]
fn page_schema_contract_exposes_the_gate_m4_vocabulary() {
    let tc = TestCore::new();
    let contract = tc.ok("campus.pageSchemaContract", json!({}));

    assert_eq!(contract["version"], 1);
    assert_eq!(
        contract["fields"],
        json!([
            "queryInputSelector",
            "submitSelector",
            "itemSelector",
            "titleSelector",
            "linkSelector",
            "authorsSelector",
            "yearSelector",
            "venueSelector",
            "abstractSelector",
            "nextPageSelector"
        ])
    );
    assert_eq!(contract["generatedBy"], json!(["heuristic", "ai", "user"]));
    assert_eq!(contract["confidence"]["min"], 0.0);
    assert_eq!(contract["confidence"]["max"], 1.0);
    assert!(contract["note"]
        .as_str()
        .expect("note")
        .contains("native clients"));
    assert_eq!(contract["sample"]["generatedBy"], "heuristic");
    for field in contract["fields"].as_array().expect("fields") {
        let name = field.as_str().expect("field name");
        assert!(
            contract["sample"][name]
                .as_str()
                .is_some_and(|value| !value.is_empty()),
            "sample is missing {name}"
        );
    }
}

#[test]
fn database_map_has_thirty_rows() {
    assert_eq!(campus::database_count(), 30);
}

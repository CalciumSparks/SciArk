//! M4.1 contract: AI settings (`ai.settings` / `ai.saveSettings`).
//!
//! Like the other milestone suites these tests only use the public JSON surface, so the
//! wire shapes and the `invalid_params` field names are exercised exactly as a native
//! client would see them. Every test owns a throwaway data directory; nothing here talks
//! to a paid endpoint or to the real profile.

mod common;

use std::fs;

use common::TestCore;
use serde_json::{json, Value};

use sciark_core::{CONTRACT_VERSION, VERSION};

/// The complete contract-default `ai` object.
fn default_ai() -> Value {
    json!({
        "provider": "tokendance",
        "baseUrl": "https://tokendance.space/gateway/v1",
        "model": "deepseek-flash-latest",
        "temperature": 0.7,
        "maxTokens": 2048,
        "enabled": false
    })
}

/// Contract defaults with a few members overridden.
fn ai_with(overrides: Value) -> Value {
    let mut settings = default_ai();
    let target = settings.as_object_mut().expect("defaults are an object");
    for (key, value) in overrides.as_object().expect("overrides are an object") {
        target.insert(key.clone(), value.clone());
    }
    settings
}

fn seed_settings(tc: &TestCore, value: &Value) {
    fs::write(
        tc.dir().join("settings.json"),
        serde_json::to_string_pretty(value).expect("serialize settings"),
    )
    .expect("seed settings.json");
}

fn read_settings(tc: &TestCore) -> Value {
    serde_json::from_str(
        &fs::read_to_string(tc.dir().join("settings.json")).expect("read settings.json"),
    )
    .expect("settings.json is JSON")
}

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

fn save_ai(tc: &TestCore, settings: Value) -> Value {
    tc.ok("ai.saveSettings", json!({ "settings": settings }))["settings"].clone()
}

// ---------------------------------------------------------------------------
// Defaults and persistence
// ---------------------------------------------------------------------------

#[test]
fn ai_settings_fill_every_default_on_a_fresh_profile() {
    let tc = TestCore::new();
    let settings = tc.ok("ai.settings", json!({}))["settings"].clone();

    assert_eq!(settings, default_ai());
    assert_eq!(
        settings.as_object().expect("settings object").len(),
        6,
        "ai.settings always answers the six contract fields"
    );
    assert!(
        !tc.dir().join("settings.json").exists(),
        "reading AI settings must not create settings.json"
    );
}

#[test]
fn legacy_settings_without_ai_still_load_defaults() {
    let tc = TestCore::new();
    seed_settings(
        &tc,
        &json!({
            "version": 2,
            "onboarded": true,
            "locale": "en-US",
            "ui": { "theme": "herbarium" }
        }),
    );

    let settings = tc.ok("ai.settings", json!({}))["settings"].clone();
    assert_eq!(settings, default_ai());

    // A read is read-only: the legacy file keeps its shape.
    let raw = read_settings(&tc);
    assert!(raw.get("ai").is_none());
    assert_eq!(raw["ui"]["theme"], "herbarium");
}

#[test]
fn save_settings_round_trips_through_the_file() {
    let tc = TestCore::new();
    let saved = save_ai(
        &tc,
        ai_with(json!({
            "provider": " OpenAI ",
            "baseUrl": " https://api.openai.com/v1/ ",
            "model": " gpt-4o-mini ",
            "temperature": 1.25,
            "maxTokens": 4096,
            "enabled": true
        })),
    );

    assert_eq!(
        saved["provider"], "openai",
        "provider is trimmed and lowercased"
    );
    assert_eq!(saved["baseUrl"], "https://api.openai.com/v1");
    assert_eq!(saved["model"], "gpt-4o-mini");
    assert_eq!(saved["temperature"].as_f64(), Some(1.25));
    assert_eq!(saved["maxTokens"], 4096);
    assert_eq!(saved["enabled"], true);

    assert_eq!(tc.ok("ai.settings", json!({}))["settings"], saved);
    assert_eq!(read_settings(&tc)["ai"], saved);
}

#[test]
fn save_settings_preserves_unrelated_keys_including_the_legacy_ai_key() {
    let tc = TestCore::new();
    seed_settings(
        &tc,
        &json!({
            "version": 2,
            "onboarded": true,
            "locale": "en-US",
            "ui": { "theme": "herbarium", "sidebar": "wide" },
            "searchUrls": { "cnki": "https://example.invalid/cnki" },
            "campus": { "school": { "name": "青岛科技大学" } },
            "ai": { "apiKey": "never-read-but-kept" }
        }),
    );

    save_ai(
        &tc,
        ai_with(json!({ "provider": "custom", "enabled": true })),
    );

    let raw = read_settings(&tc);
    assert_eq!(raw["version"], 2);
    assert_eq!(raw["onboarded"], true);
    assert_eq!(raw["locale"], "en-US");
    assert_eq!(raw["ui"]["theme"], "herbarium");
    assert_eq!(raw["ui"]["sidebar"], "wide");
    assert_eq!(raw["searchUrls"]["cnki"], "https://example.invalid/cnki");
    assert_eq!(raw["campus"]["school"]["name"], "青岛科技大学");
    assert_eq!(
        raw["ai"]["apiKey"], "never-read-but-kept",
        "only the six ai members are written"
    );
    assert_eq!(raw["ai"]["provider"], "custom");
    assert_eq!(raw["ai"]["enabled"], true);

    // `settings.get` keeps its documented shape (`ai` is read via `ai.settings` only).
    let settings = tc.ok("settings.get", json!({}));
    assert!(
        settings.get("ai").is_none(),
        "ai must stay out of settings.get: {settings}"
    );
    assert_eq!(settings["theme"], "herbarium");
    assert_eq!(settings["campus"]["school"]["name"], "青岛科技大学");
}

#[test]
fn enabled_is_persisted_as_a_boolean_both_ways() {
    let tc = TestCore::new();
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "enabled": true })))["enabled"],
        true
    );
    assert_eq!(read_settings(&tc)["ai"]["enabled"], true);

    assert_eq!(
        save_ai(&tc, ai_with(json!({ "enabled": false })))["enabled"],
        false
    );
    assert_eq!(read_settings(&tc)["ai"]["enabled"], false);
}

// ---------------------------------------------------------------------------
// Validation and clamping
// ---------------------------------------------------------------------------

#[test]
fn unknown_provider_is_invalid_params() {
    let tc = TestCore::new();
    let (code, message) = error_of(
        &tc,
        "ai.saveSettings",
        json!({ "settings": ai_with(json!({ "provider": "anthropic" })) }),
    );
    assert_eq!(code, "invalid_params");
    assert!(
        message.contains("params.settings.provider"),
        "message names the field: {message}"
    );
    assert!(
        !tc.dir().join("settings.json").exists(),
        "a rejected save must not write settings.json"
    );
}

#[test]
fn base_url_must_be_http_or_https() {
    let tc = TestCore::new();
    for bad in ["ftp://example.invalid/v1", "api.deepseek.com/v1", "   "] {
        let (code, message) = error_of(
            &tc,
            "ai.saveSettings",
            json!({ "settings": ai_with(json!({ "baseUrl": bad })) }),
        );
        assert_eq!(code, "invalid_params", "{bad:?}");
        assert!(
            message.contains("params.settings.baseUrl"),
            "message names the field for {bad:?}: {message}"
        );
    }
}

#[test]
fn base_url_trims_trailing_slashes_and_is_capped_at_300_chars() {
    let tc = TestCore::new();
    let saved = save_ai(
        &tc,
        ai_with(json!({ "baseUrl": "https://example.invalid/v1///" })),
    );
    assert_eq!(saved["baseUrl"], "https://example.invalid/v1");

    // Exactly 300 characters is accepted; one more is rejected.
    let prefix = "https://example.invalid/";
    let max = format!("{prefix}{}", "a".repeat(300 - prefix.len()));
    assert_eq!(max.chars().count(), 300);
    let saved = save_ai(&tc, ai_with(json!({ "baseUrl": max })));
    assert_eq!(
        saved["baseUrl"].as_str().expect("baseUrl").chars().count(),
        300
    );

    let over = format!("{prefix}{}", "a".repeat(301 - prefix.len()));
    assert_eq!(over.chars().count(), 301);
    let (code, message) = error_of(
        &tc,
        "ai.saveSettings",
        json!({ "settings": ai_with(json!({ "baseUrl": over })) }),
    );
    assert_eq!(code, "invalid_params");
    assert!(
        message.contains("params.settings.baseUrl"),
        "message names the field: {message}"
    );
}

#[test]
fn model_is_trimmed_and_between_1_and_120_chars() {
    let tc = TestCore::new();
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "model": "  deepseek-reasoner  " })))["model"],
        "deepseek-reasoner"
    );

    for bad in [String::new(), "   ".to_string(), "m".repeat(121)] {
        let (code, message) = error_of(
            &tc,
            "ai.saveSettings",
            json!({ "settings": ai_with(json!({ "model": bad })) }),
        );
        assert_eq!(code, "invalid_params", "{bad:?}");
        assert!(
            message.contains("params.settings.model"),
            "message names the field: {message}"
        );
    }

    let longest = "m".repeat(120);
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "model": longest })))["model"],
        longest
    );
}

#[test]
fn temperature_is_clamped_to_0_2() {
    let tc = TestCore::new();
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "temperature": -1.5 })))["temperature"].as_f64(),
        Some(0.0)
    );
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "temperature": 3.25 })))["temperature"].as_f64(),
        Some(2.0)
    );
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "temperature": 0.35 })))["temperature"].as_f64(),
        Some(0.35)
    );
    assert_eq!(
        read_settings(&tc)["ai"]["temperature"].as_f64(),
        Some(0.35),
        "the clamped value is what landed on disk"
    );
}

#[test]
fn max_tokens_is_clamped_to_1_32768() {
    let tc = TestCore::new();
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "maxTokens": 0 })))["maxTokens"],
        1
    );
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "maxTokens": 999_999 })))["maxTokens"],
        32768
    );
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "maxTokens": -5 })))["maxTokens"],
        1,
        "negative values are clamped instead of rejected"
    );
    assert_eq!(
        save_ai(&tc, ai_with(json!({ "maxTokens": 4096 })))["maxTokens"],
        4096
    );
}

#[test]
fn missing_settings_object_is_invalid_params() {
    let tc = TestCore::new();
    assert_eq!(tc.err("ai.saveSettings", json!({})), "invalid_params");
    assert_eq!(
        tc.err("ai.saveSettings", json!({ "settings": null })),
        "invalid_params"
    );
}

#[test]
fn project_id_is_validated_when_present_but_optional_and_global() {
    let tc = TestCore::new();
    let (code, message) = error_of(
        &tc,
        "ai.saveSettings",
        json!({ "projectId": "  ", "settings": default_ai() }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("params.projectId"), "{message}");

    // AI settings are profile-global: a syntactically valid id that does not exist yet
    // (or no id at all) still saves and reads back.
    let with_id = tc.ok(
        "ai.saveSettings",
        json!({
            "projectId": "0b6f4c1e-9d2a-4a7b-8c3d-2f1e0a9b8c7d",
            "settings": ai_with(json!({ "provider": "custom" })),
        }),
    );
    assert_eq!(with_id["settings"]["provider"], "custom");
    assert_eq!(
        tc.ok("ai.settings", json!({}))["settings"]["provider"],
        "custom"
    );
    assert_eq!(
        tc.ok("ai.saveSettings", json!({ "settings": default_ai() }))["settings"],
        default_ai()
    );
}

// ---------------------------------------------------------------------------
// Release plumbing
// ---------------------------------------------------------------------------

#[test]
fn core_version_reports_the_current_release() {
    let tc = TestCore::new();
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(CONTRACT_VERSION, 1);

    let result = tc.ok("core.version", json!({}));
    assert_eq!(result["version"], VERSION);
    assert_eq!(result["contract"], 1);
}

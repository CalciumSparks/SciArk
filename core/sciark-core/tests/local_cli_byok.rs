//! BYOK and local-CLI model profile transports: validation, persistence and round-trips.

mod common;

use common::TestCore;
use serde_json::{json, Value};

fn save_profile(tc: &TestCore, params: Value) -> Value {
    tc.ok("models.profiles.save", params)["profile"].clone()
}

/// Dispatch a request expected to fail and return `(code, message)`.
fn profile_error(tc: &TestCore, params: Value) -> (String, String) {
    let (status, value) = tc.call("models.profiles.save", params);
    assert_eq!(status, 0, "method errors travel in the envelope: {value}");
    assert_eq!(value["ok"], false, "expected an error: {value}");
    (
        value["error"]["code"]
            .as_str()
            .unwrap_or_else(|| panic!("missing error code: {value}"))
            .to_string(),
        value["error"]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("missing error message: {value}"))
            .to_string(),
    )
}

fn assert_invalid_params(tc: &TestCore, params: Value, expected_message: Option<&str>) {
    let (code, message) = profile_error(tc, params);
    assert_eq!(code, "invalid_params", "unexpected code: {message}");
    if let Some(expected) = expected_message {
        assert_eq!(message, expected);
    }
}

#[test]
fn byok_chat_profile_is_nonsecret_and_trims_base_url() {
    let tc = TestCore::new();
    let profile = save_profile(
        &tc,
        json!({
            "label": "BYOK DeepSeek",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://api.deepseek.com/v1/",
            "model": "deepseek-chat"
        }),
    );
    assert_eq!(profile["transport"], "byok");
    assert_eq!(profile["baseUrl"], "https://api.deepseek.com/v1");
    assert_eq!(profile["model"], "deepseek-chat");
    assert_eq!(profile["enabled"], true);
    assert!(
        profile.get("cliAgent").is_none(),
        "cliAgent must be omitted"
    );
    assert!(!profile.as_object().unwrap().contains_key("cliAgent"));
    assert!(profile.get("dimensions").is_none());

    let fetched = tc.ok("models.profiles.get", json!({}));
    let profiles = fetched["profiles"].as_array().expect("profiles list");
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0]["id"], profile["id"]);
    assert!(!profiles[0].as_object().unwrap().contains_key("cliAgent"));

    // BYOK keys stay in the client keychain; the core never persists them.
    let raw = std::fs::read_to_string(tc.dir().join("settings.json")).expect("settings.json");
    assert!(raw.contains("modelProfiles"));
    assert!(!raw.contains("apiKey"));
    assert!(!raw.contains("sk-"));
}

#[test]
fn byok_allows_loopback_http_and_rejects_insecure_or_incomplete_profiles() {
    let tc = TestCore::new();
    let loopback = save_profile(
        &tc,
        json!({
            "label": "BYOK Ollama",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "http://127.0.0.1:11434/v1",
            "model": "qwen2.5"
        }),
    );
    assert_eq!(loopback["transport"], "byok");
    assert_eq!(loopback["baseUrl"], "http://127.0.0.1:11434/v1");

    let localhost = save_profile(
        &tc,
        json!({
            "label": "BYOK Localhost",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "http://localhost:8080/v1/",
            "model": "llama3"
        }),
    );
    assert_eq!(localhost["baseUrl"], "http://localhost:8080/v1");

    // Plain HTTP to a remote host is rejected for BYOK just like TokenDance.
    assert_invalid_params(
        &tc,
        json!({
            "label": "Insecure BYOK",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "http://example.com/v1",
            "model": "x"
        }),
        None,
    );
    // Missing, blank and oversized models are rejected.
    assert_invalid_params(
        &tc,
        json!({
            "label": "No Model",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://example.com/v1"
        }),
        Some("model must be 1..=160 characters"),
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "Blank Model",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "   "
        }),
        Some("model must be 1..=160 characters"),
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "Long Model",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "m".repeat(161)
        }),
        Some("model must be 1..=160 characters"),
    );
    // Missing baseUrl is rejected too.
    assert_invalid_params(
        &tc,
        json!({
            "label": "No URL",
            "kind": "chat",
            "transport": "byok",
            "model": "m"
        }),
        None,
    );
    // cliAgent is meaningless outside local-cli transport.
    assert_invalid_params(
        &tc,
        json!({
            "label": "BYOK with CLI agent",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "m",
            "cliAgent": "claude"
        }),
        Some("cliAgent is only valid for local-cli profiles"),
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "TokenDance with CLI agent",
            "kind": "chat",
            "transport": "openai",
            "baseUrl": "https://example.com/v1",
            "model": "m",
            "cliAgent": "codex"
        }),
        Some("cliAgent is only valid for local-cli profiles"),
    );
    // A blank cliAgent is treated as absent and allowed for non-local-cli transports.
    let blank_agent = save_profile(
        &tc,
        json!({
            "label": "BYOK blank agent",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "m",
            "cliAgent": "   "
        }),
    );
    assert!(blank_agent.get("cliAgent").is_none());

    // Only the valid profiles were persisted.
    let profiles = tc.ok("models.profiles.get", json!({}));
    assert_eq!(profiles["profiles"].as_array().unwrap().len(), 3);
}

#[test]
fn local_cli_claude_and_codex_profiles_round_trip() {
    let tc = TestCore::new();
    let claude = save_profile(
        &tc,
        json!({
            "label": "Claude Code",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "Claude"
        }),
    );
    assert_eq!(claude["transport"], "local-cli");
    assert_eq!(claude["kind"], "chat");
    assert_eq!(claude["model"], "");
    assert_eq!(claude["cliAgent"], "claude");
    assert_eq!(claude["baseUrl"], "");
    assert_eq!(claude["enabled"], true);

    let codex = save_profile(
        &tc,
        json!({
            "label": "Codex",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": " codex ",
            "baseUrl": "",
            "model": " gpt-5 "
        }),
    );
    assert_eq!(codex["transport"], "local-cli");
    assert_eq!(codex["cliAgent"], "codex");
    assert_eq!(codex["model"], "gpt-5");
    assert_eq!(codex["baseUrl"], "");

    // Explicit empty model behaves the same as an absent one.
    let explicit_empty = save_profile(
        &tc,
        json!({
            "label": "Claude explicit empty",
            "kind": "chat",
            "transport": "LOCAL-CLI",
            "cliAgent": "claude",
            "model": "  "
        }),
    );
    assert_eq!(explicit_empty["transport"], "local-cli");
    assert_eq!(explicit_empty["model"], "");

    let fetched = tc.ok("models.profiles.get", json!({}));
    let profiles = fetched["profiles"].as_array().expect("profiles list");
    assert_eq!(profiles.len(), 3);
    let claude_row = profiles
        .iter()
        .find(|item| item["id"] == claude["id"])
        .expect("claude profile");
    assert_eq!(claude_row["transport"], "local-cli");
    assert_eq!(claude_row["model"], "");
    assert_eq!(claude_row["cliAgent"], "claude");
    assert_eq!(claude_row["baseUrl"], "");
    let codex_row = profiles
        .iter()
        .find(|item| item["id"] == codex["id"])
        .expect("codex profile");
    assert_eq!(codex_row["cliAgent"], "codex");
    assert_eq!(codex_row["model"], "gpt-5");

    let removed = tc.ok("models.profiles.delete", json!({ "id": codex["id"] }));
    assert_eq!(removed["deleted"], true);
    let after_delete = tc.ok("models.profiles.get", json!({}));
    assert_eq!(after_delete["profiles"].as_array().unwrap().len(), 2);
    assert!(!after_delete["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["id"] == codex["id"]));
}

#[test]
fn local_cli_rejects_missing_unknown_agent_and_forbidden_fields() {
    let tc = TestCore::new();
    let agent_error = Some("local-cli profiles require cliAgent claude or codex");
    // Missing and unknown cliAgent.
    assert_invalid_params(
        &tc,
        json!({
            "label": "No agent",
            "kind": "chat",
            "transport": "local-cli"
        }),
        agent_error,
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "Blank agent",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "   "
        }),
        agent_error,
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "Gemini",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "gemini"
        }),
        agent_error,
    );
    // local-cli does not use baseUrl or dimensions.
    assert_invalid_params(
        &tc,
        json!({
            "label": "With URL",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude",
            "baseUrl": "https://example.com/v1"
        }),
        Some("local-cli profiles do not use baseUrl"),
    );
    assert_invalid_params(
        &tc,
        json!({
            "label": "With dimensions",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude",
            "dimensions": 384
        }),
        Some("local-cli profiles do not use dimensions"),
    );
    // Local CLI agents are chat-only.
    for kind in ["embedding", "rerank"] {
        assert_invalid_params(
            &tc,
            json!({
                "label": "Non-chat CLI",
                "kind": kind,
                "transport": "local-cli",
                "cliAgent": "claude"
            }),
            Some("local-cli profiles are only valid for chat"),
        );
    }
    assert_invalid_params(
        &tc,
        json!({
            "label": "Layout CLI",
            "kind": "layout",
            "transport": "local-cli",
            "cliAgent": "claude"
        }),
        None,
    );
    // Oversized model override is rejected for local-cli.
    assert_invalid_params(
        &tc,
        json!({
            "label": "Long CLI model",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude",
            "model": "m".repeat(161)
        }),
        Some("model must be at most 160 characters"),
    );
    // Nothing was stored by any of these rejected saves.
    let profiles = tc.ok("models.profiles.get", json!({}));
    assert_eq!(profiles["profiles"].as_array().unwrap().len(), 0);
}

#[test]
fn kind_transport_matrix_and_unknown_transport_are_enforced() {
    let tc = TestCore::new();
    // Unknown transport message lists all four transports.
    assert_invalid_params(
        &tc,
        json!({ "label": "Bad", "kind": "chat", "transport": "anthropic", "model": "m" }),
        Some("transport must be openai, byok, local-cli or local-onnx"),
    );
    // Chat rejects local-onnx.
    assert_invalid_params(
        &tc,
        json!({ "label": "Chat onnx", "kind": "chat", "transport": "local-onnx", "model": "m" }),
        Some("chat profiles use an openai, byok or local-cli transport"),
    );
    // Layout requires local-onnx; openai and byok are rejected.
    for transport in ["openai", "byok"] {
        assert_invalid_params(
            &tc,
            json!({
                "label": "Layout",
                "kind": "layout",
                "transport": transport,
                "baseUrl": "https://example.com/v1",
                "model": "m"
            }),
            Some("layout profiles use a local-onnx transport"),
        );
    }
    // Embedding and rerank accept TokenDance, BYOK and local-onnx, not local-cli.
    let embedding = save_profile(
        &tc,
        json!({
            "label": "BYOK Embedding",
            "kind": "embedding",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "text-embedding-3-small",
            "dimensions": 1536
        }),
    );
    assert_eq!(embedding["transport"], "byok");
    assert_eq!(embedding["dimensions"], 1536);
    let rerank = save_profile(
        &tc,
        json!({
            "label": "BYOK Rerank",
            "kind": "rerank",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "rerank-v1"
        }),
    );
    assert_eq!(rerank["transport"], "byok");
    let layout = save_profile(
        &tc,
        json!({
            "label": "Layout ONNX",
            "kind": "layout",
            "transport": "local-onnx",
            "model": "layout-int8"
        }),
    );
    assert_eq!(layout["transport"], "local-onnx");
    assert!(!layout.as_object().unwrap().contains_key("cliAgent"));

    // Existing dimensions bounds still apply to non-local-cli transports.
    assert_invalid_params(
        &tc,
        json!({
            "label": "Zero dims",
            "kind": "embedding",
            "transport": "byok",
            "baseUrl": "https://example.com/v1",
            "model": "m",
            "dimensions": 0
        }),
        Some("dimensions must be between 1 and 4096"),
    );
    assert_eq!(
        tc.ok("models.profiles.get", json!({}))["profiles"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn updating_by_id_preserves_id_and_switches_fields() {
    let tc = TestCore::new();
    let byok = save_profile(
        &tc,
        json!({
            "label": "BYOK",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://api.example.com/v1/",
            "model": "model-a"
        }),
    );
    let byok_id = byok["id"].as_str().expect("byok id").to_string();
    let updated_byok = save_profile(
        &tc,
        json!({
            "id": byok_id,
            "label": "BYOK Updated",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://api.example.org/v2/",
            "model": "model-b",
            "enabled": false
        }),
    );
    assert_eq!(updated_byok["id"], byok_id);
    assert_eq!(updated_byok["label"], "BYOK Updated");
    assert_eq!(updated_byok["baseUrl"], "https://api.example.org/v2");
    assert_eq!(updated_byok["model"], "model-b");
    assert_eq!(updated_byok["enabled"], false);
    assert!(updated_byok.get("cliAgent").is_none());

    let cli = save_profile(
        &tc,
        json!({
            "label": "CLI",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude"
        }),
    );
    let cli_id = cli["id"].as_str().expect("cli id").to_string();
    // Switch claude -> codex while keeping the same id and adding a model override.
    let updated_cli = save_profile(
        &tc,
        json!({
            "id": cli_id,
            "label": "CLI Codex",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "Codex",
            "model": "gpt-5"
        }),
    );
    assert_eq!(updated_cli["id"], cli_id);
    assert_eq!(updated_cli["cliAgent"], "codex");
    assert_eq!(updated_cli["model"], "gpt-5");
    assert_eq!(updated_cli["baseUrl"], "");

    let profiles = tc.ok("models.profiles.get", json!({}));
    let rows = profiles["profiles"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "updates must not duplicate profiles");
    assert_eq!(rows[0]["id"], byok_id);
    assert_eq!(rows[0]["model"], "model-b");
    assert_eq!(rows[1]["id"], cli_id);
    assert_eq!(rows[1]["cliAgent"], "codex");

    // The persisted settings.json contains no secret fields.
    let raw = std::fs::read_to_string(tc.dir().join("settings.json")).expect("settings.json");
    assert!(!raw.contains("apiKey"));
}

#[test]
fn secrets_are_rejected_and_other_settings_persist() {
    let tc = TestCore::new();
    // Seed unrelated settings and a legacy-style profile to prove writes preserve them.
    std::fs::write(
        tc.dir().join("settings.json"),
        r#"{"ui":{"theme":"voyage"},"modelProfiles":[{"id":"p1","label":"X","kind":"chat","transport":"openai","baseUrl":"https://example.invalid/v1","model":"m"}]}"#,
    )
    .expect("seed settings.json");

    for transport in ["openai", "byok"] {
        assert_invalid_params(
            &tc,
            json!({
                "label": "Leak",
                "kind": "chat",
                "transport": transport,
                "baseUrl": "https://example.com/v1",
                "model": "x",
                "apiKey": "sk-secret"
            }),
            None,
        );
    }
    assert_invalid_params(
        &tc,
        json!({
            "label": "Leak CLI",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude",
            "apiKey": "sk-secret"
        }),
        None,
    );

    let added = save_profile(
        &tc,
        json!({
            "label": "BYOK Chat",
            "kind": "chat",
            "transport": "byok",
            "baseUrl": "https://api.example.com/v1",
            "model": "m1"
        }),
    );
    let cli = save_profile(
        &tc,
        json!({
            "label": "Claude Code",
            "kind": "chat",
            "transport": "local-cli",
            "cliAgent": "claude"
        }),
    );

    let raw: Value =
        serde_json::from_str(&std::fs::read_to_string(tc.dir().join("settings.json")).unwrap())
            .unwrap();
    assert_eq!(raw["ui"]["theme"], "voyage");
    assert_eq!(raw["modelProfiles"].as_array().unwrap().len(), 3);
    assert_eq!(raw["modelProfiles"][0]["id"], "p1");
    let raw_text = raw.to_string();
    assert!(!raw_text.contains("apiKey"));
    assert!(!raw_text.contains("sk-secret"));
    // Only the local-cli profile carries cliAgent; non-CLI profiles omit the key.
    assert!(raw["modelProfiles"][0].get("cliAgent").is_none());
    assert!(raw["modelProfiles"][1].get("cliAgent").is_none());
    assert_eq!(raw["modelProfiles"][2]["cliAgent"], "claude");

    let fetched = tc.ok("models.profiles.get", json!({}));
    let rows = fetched["profiles"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().any(|item| item["id"] == added["id"]));
    assert!(rows.iter().any(|item| item["id"] == cli["id"]));
    assert!(rows
        .iter()
        .all(|item| item.get("apiKey").is_none() && item.get("api_key").is_none()));

    // Deleting the legacy profile still works and leaves the new transports intact.
    assert_eq!(
        tc.ok("models.profiles.delete", json!({ "id": "p1" }))["deleted"],
        true
    );
    let remaining = tc.ok("models.profiles.get", json!({}));
    assert_eq!(remaining["profiles"].as_array().unwrap().len(), 2);
}

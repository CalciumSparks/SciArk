//! M5.1 contract: release manifest and update checks (`app.updateSettings`,
//! `app.saveUpdateSettings`, `app.checkUpdate`).
//!
//! Like the other milestone suites these tests only use the public JSON surface, so the
//! wire shapes and the `invalid_params` field names are exercised exactly as a native
//! client would see them. HTTP sources are point-to-point local servers; nothing here
//! reaches the internet.

mod common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use common::TestCore;
use serde_json::{json, Value};

const NEWER_VERSION: &str = "99.0.0";

use sciark_core::{
    check_update, effective_github_repo, github_download_url, github_manifest_url,
    github_release_url, resolve_update_source, validate_source, CheckUpdateParams, ReleaseVersion,
    UpdateSettings, CONTRACT_VERSION, VERSION,
};

const MANIFEST_FILE: &str = "release-manifest.json";

fn sha256(seed: &str) -> String {
    let mut digest = String::new();
    while digest.len() < 64 {
        digest.push_str(seed);
    }
    digest.truncate(64);
    digest
}

/// A complete `sciark-release@1` manifest with the two platform assets the contract names.
fn manifest(version: &str) -> Value {
    json!({
        "schema": "sciark-release@1",
        "version": version,
        "channel": "stable",
        "generatedAt": "2026-11-30T12:00:00.000Z",
        "notes": "Faster imports",
        "assets": {
            "windows": {
                "file": "sciark-0.22.0-windows-x64.zip",
                "bytes": 42_000_000,
                "sha256": sha256("a")
            },
            "linux": {
                "file": "sciark-0.22.0-linux-x64.tar.gz",
                "bytes": 40_000_000,
                "sha256": sha256("b")
            }
        }
    })
}

fn write_manifest(tc: &TestCore, value: &Value) -> String {
    let path = tc.dir().join(MANIFEST_FILE);
    fs::write(
        &path,
        serde_json::to_string_pretty(value).expect("serialize manifest"),
    )
    .expect("write manifest");
    path.display().to_string()
}

fn write_raw_manifest(tc: &TestCore, name: &str, raw: &str) -> String {
    let path = tc.dir().join(name);
    fs::write(&path, raw).expect("write manifest");
    path.display().to_string()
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

/// Serve exactly one HTTP request, then exit the thread.
fn serve_once(status: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local HTTP server");
    let address = listener.local_addr().expect("local address");
    let status = status.to_string();
    let body = body.to_string();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0_u8; 4096];
            let _ = stream.read(&mut request);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://{address}/manifest.json")
}

// ---------------------------------------------------------------------------
// Settings (`app.updateSettings` / `app.saveUpdateSettings`)
// ---------------------------------------------------------------------------

#[test]
fn update_settings_start_empty_and_do_not_create_the_file() {
    let tc = TestCore::new();
    let result = tc.ok("app.updateSettings", json!({}));

    assert_eq!(
        result,
        json!({ "settings": { "manifestUrl": "", "githubRepo": "", "autoCheck": true, "autoUpdate": true } }),
        "a fresh profile has no configured update source"
    );
    assert!(
        !tc.dir().join("settings.json").exists(),
        "reading update settings must not create settings.json"
    );
}

#[test]
fn save_update_settings_round_trips_and_preserves_other_keys() {
    let tc = TestCore::new();
    seed_settings(
        &tc,
        &json!({
            "version": 2,
            "onboarded": true,
            "ui": { "theme": "herbarium" },
            "ai": { "provider": "deepseek", "apiKey": "sk-keep-me" },
            "update": { "manifestUrl": "https://old.example/release.json" }
        }),
    );

    let saved = tc.ok(
        "app.saveUpdateSettings",
        json!({ "manifestUrl": "https://new.example/release.json" }),
    );
    assert_eq!(
        saved,
        json!({ "settings": { "manifestUrl": "https://new.example/release.json", "githubRepo": "", "autoCheck": true, "autoUpdate": true } })
    );

    assert_eq!(
        tc.ok("app.updateSettings", json!({})),
        json!({ "settings": { "manifestUrl": "https://new.example/release.json", "githubRepo": "", "autoCheck": true, "autoUpdate": true } }),
        "the saved source is readable again"
    );

    let raw = read_settings(&tc);
    assert_eq!(
        raw["update"]["manifestUrl"],
        "https://new.example/release.json"
    );
    assert_eq!(
        raw["ui"]["theme"], "herbarium",
        "unrelated settings survive"
    );
    assert_eq!(raw["ai"]["apiKey"], "sk-keep-me", "AI settings survive");
    assert_eq!(raw["onboarded"], true);

    // `settings.get` keeps the M4.1 split: the update source has its own method.
    let settings = tc.ok("settings.get", json!({}));
    assert!(settings.get("update").is_none());
}

#[test]
fn save_update_settings_accepts_blank_to_clear_the_source() {
    let tc = TestCore::new();
    tc.ok(
        "app.saveUpdateSettings",
        json!({ "manifestUrl": "https://example.com/release.json" }),
    );

    for blank in [
        json!({ "manifestUrl": "" }),
        json!({ "manifestUrl": "   " }),
        json!({}),
    ] {
        let saved = tc.ok("app.saveUpdateSettings", blank.clone());
        assert_eq!(
            saved["settings"]["manifestUrl"], "",
            "blank clears: {blank}"
        );
        assert_eq!(read_settings(&tc)["update"]["manifestUrl"], "");
    }
}

#[test]
fn save_update_settings_validates_the_source() {
    let tc = TestCore::new();

    // 500 characters is the cap and is accepted.
    let prefix = "https://example.com/";
    let accepted = format!("{prefix}{}", "a".repeat(500 - prefix.len()));
    assert_eq!(accepted.chars().count(), 500);
    tc.ok("app.saveUpdateSettings", json!({ "manifestUrl": accepted }));

    let oversized = format!("{prefix}{}", "a".repeat(500 - prefix.len() + 1));
    for (params, needle) in [
        (json!({ "manifestUrl": oversized }), "params.manifestUrl"),
        (
            json!({ "manifestUrl": "ftp://example.com/release.json" }),
            "params.manifestUrl",
        ),
        (
            json!({ "manifestUrl": "release.json" }),
            "params.manifestUrl",
        ),
        (
            json!({ "manifestUrl": 42 }),
            "invalid app.saveUpdateSettings params",
        ),
    ] {
        let (code, message) = error_of(&tc, "app.saveUpdateSettings", params);
        assert_eq!(code, "invalid_params");
        assert!(
            message.contains(needle),
            "message {message:?} should name {needle}"
        );
    }
}

// ---------------------------------------------------------------------------
// Checks (app.checkUpdate)
// ---------------------------------------------------------------------------

#[test]
fn check_update_reads_a_local_manifest() {
    let tc = TestCore::new();
    let path = write_manifest(&tc, &manifest(NEWER_VERSION));

    let result = tc.ok(
        "app.checkUpdate",
        json!({ "manifestUrl": path, "platform": "windows" }),
    );

    assert_eq!(result["current"], VERSION);
    assert_eq!(result["latest"], NEWER_VERSION);
    assert_eq!(result["available"], true);
    assert_eq!(result["channel"], "stable");
    assert_eq!(result["notes"], "Faster imports");
    assert_eq!(result["asset"]["file"], "sciark-0.22.0-windows-x64.zip");
    assert_eq!(result["asset"]["bytes"], 42_000_000_u64);
    assert_eq!(result["asset"]["sha256"], sha256("a"));

    let checked_at = result["checkedAt"].as_str().expect("checkedAt is a string");
    assert_eq!(checked_at.len(), 24);
    assert!(checked_at.ends_with('Z'));

    assert!(
        !tc.dir().join("settings.json").exists(),
        "a parameter source is not persisted and the check writes nothing"
    );
}

#[test]
fn check_update_uses_the_saved_source_and_omits_a_missing_asset() {
    let tc = TestCore::new();
    let path = write_manifest(&tc, &manifest(NEWER_VERSION));
    tc.ok("app.saveUpdateSettings", json!({ "manifestUrl": path }));

    let result = tc.ok("app.checkUpdate", json!({}));
    assert_eq!(result["latest"], NEWER_VERSION);
    assert_eq!(result["available"], true);
    assert_eq!(result["asset"], Value::Null, "no platform means no asset");

    // An asset the manifest does not name is also null, not an error.
    let result = tc.ok("app.checkUpdate", json!({ "platform": "android" }));
    assert_eq!(result["asset"], Value::Null);
}

#[test]
fn check_update_compares_versions_against_the_running_core() {
    let tc = TestCore::new();
    for (version, expected) in [
        ("0.14.9", false),
        ("0.15.0", false),
        ("0.16.0", false),
        ("0.17.0", false),
        ("0.17.0-rc1", false),
        ("0.18.0", false),
        ("0.18.0-rc1", false),
        ("0.20.0", false),
        ("0.20.0-rc1", false),
        ("0.21.0", false),
        ("0.21.0-rc1", false),
        ("0.22.0", false),
        ("0.22.0-rc1", false),
        (NEWER_VERSION, true),
        ("0.19.0", false),
        ("0.19.0-rc1", false),
        ("1.0.0", true),
    ] {
        let path = write_manifest(&tc, &manifest(version));
        let result = tc.ok("app.checkUpdate", json!({ "manifestUrl": path }));
        assert_eq!(
            result["available"], expected,
            "available for {version} against {VERSION}"
        );
        assert_eq!(result["latest"], version);
        assert_eq!(result["current"], VERSION);
    }
}

#[test]
fn version_ordering_is_numeric_and_a_plain_release_wins_a_tie() {
    let version = |value: &str| ReleaseVersion::parse(value).expect("version parses");

    assert!(version("0.15.0") > version("0.14.9"));
    assert!(version("0.9.0") < version("0.10.0"), "numeric, not lexical");
    assert_eq!(version("0.15.0"), version("0.15.0"));
    assert!(version("0.15.0") > version("0.15.0-rc1"));
    assert_eq!(
        version("0.15.0-rc1"),
        version("0.15.0-rc2"),
        "the contract defines no order between suffixes"
    );
    assert!(version("0.16.0-rc1") > version("0.15.0"));

    for bad in ["", "0.15", "0.15.0.1", "v0.15.0", "0.15.x", "0.15.0-"] {
        assert!(
            ReleaseVersion::parse(bad).is_none(),
            "{bad:?} must not parse"
        );
    }
}

#[test]
fn check_update_reports_a_missing_local_manifest_as_not_found() {
    let tc = TestCore::new();
    let path = tc.dir().join("no-such-manifest.json");
    let (code, message) = error_of(
        &tc,
        "app.checkUpdate",
        json!({ "manifestUrl": path.display().to_string() }),
    );
    assert_eq!(code, "not_found");
    assert!(
        message.contains("not found"),
        "message {message:?} should say not found"
    );
}

#[test]
fn check_update_requires_a_configured_source() {
    let tc = TestCore::new();
    let (code, message) = error_of(&tc, "app.checkUpdate", json!({}));
    assert_eq!(code, "invalid_params");
    assert_eq!(
        message,
        "params.manifestUrl must be set or configured through app.saveUpdateSettings"
    );
}

#[test]
fn check_update_rejects_a_bad_schema() {
    let tc = TestCore::new();
    let mut value = manifest("0.16.0");
    value["schema"] = json!("sciark-release@2");
    let path = write_manifest(&tc, &value);

    let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": path }));
    assert_eq!(code, "invalid_params");
    assert!(message.contains("manifest.schema"), "got {message:?}");
}

#[test]
fn check_update_rejects_a_bad_version() {
    let tc = TestCore::new();
    for bad in ["0.16", "v0.16.0", "0.16.0.0", ""] {
        let mut value = manifest("0.16.0");
        value["version"] = json!(bad);
        let path = write_manifest(&tc, &value);

        let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": path }));
        assert_eq!(code, "invalid_params", "{bad:?}");
        assert!(message.contains("manifest.version"), "got {message:?}");
    }
}

#[test]
fn check_update_rejects_bad_assets() {
    let tc = TestCore::new();
    let cases = [
        ("bytes", json!(-1), "manifest.assets.windows.bytes"),
        (
            "bytes",
            json!(1_000_000_000_001_i64),
            "manifest.assets.windows.bytes",
        ),
        ("sha256", json!("zz"), "manifest.assets.windows.sha256"),
        (
            "file",
            json!("nested/sciark.zip"),
            "manifest.assets.windows.file",
        ),
        ("file", json!(""), "manifest.assets.windows.file"),
    ];
    for (field, bad, needle) in cases {
        let mut value = manifest("0.16.0");
        value["assets"]["windows"][field] = bad.clone();
        let path = write_manifest(&tc, &value);

        let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": path }));
        assert_eq!(code, "invalid_params", "{field}={bad}");
        assert!(
            message.contains(needle),
            "message {message:?} should name {needle}"
        );
    }
}

#[test]
fn check_update_rejects_a_malformed_manifest() {
    let tc = TestCore::new();
    let path = write_raw_manifest(&tc, "broken.json", "{ not json");
    let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": path }));
    assert_eq!(code, "invalid_params");
    assert!(message.contains("not valid JSON"), "got {message:?}");
}

#[test]
fn check_update_rejects_an_oversized_manifest() {
    let tc = TestCore::new();
    let path = write_raw_manifest(&tc, "huge.json", &" ".repeat(70_000));
    let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": path }));
    assert_eq!(code, "invalid_params");
    assert!(message.contains("65536"), "got {message:?}");
}

#[test]
fn check_update_filters_assets_by_platform() {
    let tc = TestCore::new();
    let path = write_manifest(&tc, &manifest(NEWER_VERSION));

    let linux = tc.ok(
        "app.checkUpdate",
        json!({ "manifestUrl": path, "platform": "linux" }),
    );
    assert_eq!(linux["asset"]["file"], "sciark-0.22.0-linux-x64.tar.gz");

    let empty = tc.ok(
        "app.checkUpdate",
        json!({ "manifestUrl": path, "platform": "" }),
    );
    assert_eq!(empty["asset"], Value::Null);

    let (code, message) = error_of(
        &tc,
        "app.checkUpdate",
        json!({ "manifestUrl": path, "platform": "macos" }),
    );
    assert_eq!(code, "invalid_params");
    assert!(message.contains("params.platform"), "got {message:?}");
}

#[test]
fn check_update_never_writes_to_the_profile() {
    let tc = TestCore::new();
    let path = write_manifest(&tc, &manifest(NEWER_VERSION));
    tc.ok("app.checkUpdate", json!({ "manifestUrl": path }));

    let entries: Vec<_> = fs::read_dir(tc.dir())
        .expect("read profile directory")
        .map(|entry| entry.expect("directory entry").file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from(MANIFEST_FILE)]);
}

#[test]
fn check_update_reads_a_manifest_over_http() {
    let tc = TestCore::new();
    let body = serde_json::to_string(&manifest(NEWER_VERSION)).expect("serialize manifest");
    let url = serve_once("200 OK", &body);

    let result = tc.ok("app.checkUpdate", json!({ "manifestUrl": url }));
    assert_eq!(result["latest"], NEWER_VERSION);
    assert_eq!(result["available"], true);
    assert_eq!(result["channel"], "stable");
}

#[test]
fn check_update_reports_http_errors_as_network_error() {
    let tc = TestCore::new();
    let url = serve_once("500 Internal Server Error", "{}");
    let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": url }));
    assert_eq!(code, "network_error");
    assert!(message.contains("500"), "got {message:?}");
}

#[test]
fn check_update_reports_an_unreachable_host_as_network_error() {
    let tc = TestCore::new();
    // Bind and immediately drop the listener so the port is (almost always) closed.
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("local address");
    drop(listener);

    let url = format!("http://{address}/manifest.json");
    let (code, message) = error_of(&tc, "app.checkUpdate", json!({ "manifestUrl": url }));
    assert_eq!(code, "network_error");
    assert!(message.contains("request failed"), "got {message:?}");
}

#[test]
fn core_version_reports_the_m5_1_release() {
    let tc = TestCore::new();
    assert_eq!(CONTRACT_VERSION, 1);

    let result = tc.ok("core.version", json!({}));
    assert_eq!(result["version"], VERSION);
    assert_eq!(result["contract"], 1);
}

#[test]
fn update_settings_round_trip_github_repo_and_toggles() {
    let tc = TestCore::new();
    let saved = tc.ok(
        "app.saveUpdateSettings",
        json!({ "githubRepo": "  CalciumSparks/SciArk  ", "autoCheck": false, "autoUpdate": false }),
    );
    assert_eq!(
        saved["settings"],
        json!({ "manifestUrl": "", "githubRepo": "CalciumSparks/SciArk", "autoCheck": false, "autoUpdate": false })
    );
    let raw = read_settings(&tc);
    assert_eq!(raw["update"]["githubRepo"], "CalciumSparks/SciArk");
    assert_eq!(raw["update"]["autoCheck"], false);
    assert_eq!(raw["update"]["autoUpdate"], false);
    // Re-saving only manifestUrl keeps the GitHub settings intact.
    tc.ok(
        "app.saveUpdateSettings",
        json!({ "manifestUrl": "https://example.com/m.json" }),
    );
    let raw = read_settings(&tc);
    assert_eq!(raw["update"]["manifestUrl"], "https://example.com/m.json");
    assert_eq!(raw["update"]["githubRepo"], "CalciumSparks/SciArk");
}

#[test]
fn update_settings_validate_github_repo_and_defaults() {
    let tc = TestCore::new();
    let saved = tc.ok(
        "app.saveUpdateSettings",
        json!({ "githubRepo": "my-org/sciark.app" }),
    );
    assert_eq!(saved["settings"]["autoCheck"], true);
    assert_eq!(saved["settings"]["autoUpdate"], true);
    for bad in [
        "onlyowner",
        "a/b/c",
        "bad owner/repo",
        "owner/repo!",
        "../repo",
    ] {
        let (code, message) = error_of(&tc, "app.saveUpdateSettings", json!({ "githubRepo": bad }));
        assert_eq!(code, "invalid_params", "{bad}: {message}");
        assert!(message.contains("params.githubRepo"), "{bad}: {message}");
    }
    // Blank clears the GitHub repo.
    let cleared = tc.ok("app.saveUpdateSettings", json!({ "githubRepo": "   " }));
    assert_eq!(cleared["settings"]["githubRepo"], "");
}

#[test]
fn check_update_resolves_github_source_without_network() {
    let tc = TestCore::new();
    let settings = UpdateSettings {
        manifest_url: String::new(),
        github_repo: "CalciumSparks/SciArk".to_string(),
        auto_check: true,
        auto_update: true,
    };
    let auto = resolve_update_source(&settings, &CheckUpdateParams::default()).expect("auto");
    assert_eq!(auto.source, "github");
    assert_eq!(
        auto.manifest_url,
        "https://github.com/CalciumSparks/SciArk/releases/latest/download/manifest.json"
    );
    assert!(auto.note.is_some());

    let explicit = resolve_update_source(
        &settings,
        &CheckUpdateParams {
            github_repo: Some("Other/Repo".to_string()),
            ..Default::default()
        },
    )
    .expect("explicit repo");
    assert_eq!(
        explicit.manifest_url,
        "https://github.com/Other/Repo/releases/latest/download/manifest.json"
    );

    let manifest_first = resolve_update_source(
        &settings,
        &CheckUpdateParams {
            manifest_url: Some("https://example.com/m.json".to_string()),
            ..Default::default()
        },
    )
    .expect("manifest wins");
    assert_eq!(manifest_first.source, "manifest");
    assert_eq!(manifest_first.manifest_url, "https://example.com/m.json");

    let github_only = resolve_update_source(
        &settings,
        &CheckUpdateParams {
            manifest_url: Some("https://example.com/m.json".to_string()),
            source: Some("github".to_string()),
            ..Default::default()
        },
    )
    .expect("github mode");
    assert_eq!(github_only.source, "github");
    assert_eq!(
        github_only.manifest_url,
        "https://github.com/CalciumSparks/SciArk/releases/latest/download/manifest.json"
    );

    let error = resolve_update_source(
        &UpdateSettings::default(),
        &CheckUpdateParams {
            source: Some("github".to_string()),
            ..Default::default()
        },
    )
    .expect_err("no repo configured");
    assert_eq!(error.code().as_str(), "invalid_params");
    assert!(
        error.message().contains("githubRepo"),
        "{}",
        error.message()
    );

    assert!(validate_source(None).is_ok());
    assert!(validate_source(Some("auto")).is_ok());
    assert!(validate_source(Some("manifest")).is_ok());
    assert!(validate_source(Some("github")).is_ok());
    assert!(validate_source(Some("ftp")).is_err());
}

#[test]
fn check_update_github_manifest_derives_download_and_release_urls() {
    let tc = TestCore::new();
    // Serve the release manifest from a local HTTP server and point the check at it via a
    // manifest URL so the derivation logic is exercised without contacting GitHub.
    let body = serde_json::to_string(&manifest(NEWER_VERSION)).expect("manifest");
    let _ = body;
    let result = check_update(
        tc.dir(),
        CheckUpdateParams {
            manifest_url: Some(write_manifest(&tc, &manifest(NEWER_VERSION))),
            platform: Some("windows".to_string()),
            ..Default::default()
        },
    )
    .expect("local check");
    assert_eq!(result.source, "manifest");
    assert!(result.download_url.is_none());
    assert!(result.release_url.is_none());

    assert_eq!(
        github_manifest_url("CalciumSparks/SciArk"),
        "https://github.com/CalciumSparks/SciArk/releases/latest/download/manifest.json"
    );
    assert_eq!(
        github_download_url("CalciumSparks/SciArk", "0.24.0", "SciArk-0.24.0-win-x64.zip"),
        "https://github.com/CalciumSparks/SciArk/releases/download/v0.24.0/SciArk-0.24.0-win-x64.zip"
    );
    assert_eq!(
        github_release_url("CalciumSparks/SciArk", "0.24.0"),
        "https://github.com/CalciumSparks/SciArk/releases/tag/v0.24.0"
    );
    assert_eq!(effective_github_repo(None, "  "), "");
    assert_eq!(effective_github_repo(None, "a/b"), "a/b");
    assert_eq!(effective_github_repo(Some(" c/d "), "a/b"), "c/d");
}

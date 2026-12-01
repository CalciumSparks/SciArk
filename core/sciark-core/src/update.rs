//! M5.1 release manifest parsing and update checks (`app.updateSettings`,
//! `app.saveUpdateSettings`, `app.checkUpdate`).
//!
//! The core owns the manifest schema and the version comparison so the three clients do
//! not grow three different semver parsers. A check is strictly read-only: it fetches (or
//! reads) at most [`MAX_MANIFEST_BYTES`], compares the manifest version with the running
//! core version and answers. It never writes the manifest to disk, never downloads an
//! asset and never launches an installer.
//!
//! The stored source lives in `settings.json` → `update.manifestUrl`; like the M4.1 `ai`
//! block it is kept out of the `settings.get` payload and read through its own method.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::error::CoreError;
use crate::settings::{read_settings_object, write_settings_object};
use crate::store::now_iso8601;

/// Running core version; `app.checkUpdate` reports it as `current`.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The only manifest schema this core understands.
pub const MANIFEST_SCHEMA: &str = "sciark-release@1";
/// Hard cap on the manifest body, enforced for both file and HTTP sources.
pub const MAX_MANIFEST_BYTES: usize = 65_536;
/// `manifestUrl` length cap (characters, after trimming).
pub const MAX_MANIFEST_URL_CHARS: usize = 500;
/// Release notes cap from the manifest contract.
pub const MAX_NOTES_CHARS: usize = 2_000;
/// Platform asset `file` length cap.
pub const MAX_ASSET_FILE_CHARS: usize = 200;
/// Platform asset size cap: 1 TB.
pub const MAX_ASSET_BYTES: u64 = 1_000_000_000_000;
/// Time an `http(s)` manifest source gets to respond.
pub const MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Asset platforms the contract knows; other manifest keys are ignored.
pub const ASSET_PLATFORMS: [&str; 3] = ["windows", "linux", "android"];

/// `settings.json` → `update`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    /// Empty means "no configured source".
    pub manifest_url: String,
}

/// `app.saveUpdateSettings` params. Omitted/null/blank all mean "clear the source".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveUpdateSettingsParams {
    #[serde(default)]
    pub manifest_url: Option<String>,
}

/// `app.checkUpdate` params: both members are optional.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckUpdateParams {
    /// Overrides the stored source for this call only.
    #[serde(default)]
    pub manifest_url: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
}

/// One platform entry of the manifest, echoed back by `app.checkUpdate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateAsset {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
}

/// `app.checkUpdate` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckUpdateResult {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub channel: String,
    pub notes: String,
    /// `None` when `platform` was omitted/empty or the manifest has no entry.
    pub asset: Option<UpdateAsset>,
    pub checked_at: String,
}

/// A validated `sciark-release@1` manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub version: String,
    pub channel: String,
    pub notes: String,
    pub assets: BTreeMap<String, UpdateAsset>,
}

/// `MAJOR.MINOR.PATCH` with an optional `-suffix`.
///
/// Comparison is numeric on the three parts; the suffix only breaks ties and a plain
/// release is newer than the same version with any suffix. Two different suffixes are
/// equal here because the contract defines no ordering between them.
#[derive(Debug, Clone)]
pub struct ReleaseVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub suffix: Option<String>,
}

impl ReleaseVersion {
    /// Parse `MAJOR.MINOR.PATCH[-suffix]`; `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let (core, suffix) = match value.split_once('-') {
            Some((core, suffix)) => (core, Some(suffix)),
            None => (value, None),
        };
        if let Some(suffix) = suffix {
            let valid = !suffix.is_empty()
                && suffix.chars().count() <= 64
                && suffix
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-');
            if !valid {
                return None;
            }
        }
        let mut parts = core.split('.');
        let major = parse_version_part(parts.next()?)?;
        let minor = parse_version_part(parts.next()?)?;
        let patch = parse_version_part(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            suffix: suffix.map(str::to_string),
        })
    }
}

fn parse_version_part(part: &str) -> Option<u64> {
    if part.is_empty() || !part.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

impl PartialEq for ReleaseVersion {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for ReleaseVersion {}

impl Ord for ReleaseVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.suffix, &other.suffix) {
                (None, None) | (Some(_), Some(_)) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
            })
    }
}

impl PartialOrd for ReleaseVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(suffix) = &self.suffix {
            write!(f, "-{suffix}")?;
        }
        Ok(())
    }
}

/// Read the stored source without failing: a missing/malformed `settings.json` is
/// "not configured".
pub fn load_update_settings(data_dir: &Path) -> UpdateSettings {
    let path = data_dir.join("settings.json");
    let manifest_url = read_settings_object(&path)
        .ok()
        .as_ref()
        .and_then(|root| root.get("update"))
        .and_then(|update| update.get("manifestUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
        .to_string();
    UpdateSettings { manifest_url }
}

/// Validate one `manifestUrl`: empty, an `http(s)` URL, or an absolute path; at most
/// [`MAX_MANIFEST_URL_CHARS`] characters. `field` names the offending member.
pub fn validate_manifest_url(value: &str, field: &str) -> Result<String, CoreError> {
    let trimmed = value.trim();
    if trimmed.chars().count() > MAX_MANIFEST_URL_CHARS {
        return Err(CoreError::invalid_params(format!(
            "{field} must be at most {MAX_MANIFEST_URL_CHARS} characters"
        )));
    }
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if is_http_source(trimmed) {
        return match reqwest::Url::parse(trimmed) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(trimmed.to_string()),
            _ => Err(CoreError::invalid_params(format!(
                "{field} must be an http(s) URL or an absolute path"
            ))),
        };
    }
    if Path::new(trimmed).is_absolute() {
        return Ok(trimmed.to_string());
    }
    Err(CoreError::invalid_params(format!(
        "{field} must be an http(s) URL or an absolute path"
    )))
}

/// Validate `app.saveUpdateSettings` and return the URL to store.
pub fn validate_save_update_settings(
    params: SaveUpdateSettingsParams,
) -> Result<String, CoreError> {
    validate_manifest_url(
        params.manifest_url.as_deref().unwrap_or_default(),
        "params.manifestUrl",
    )
}

/// Persist `update.manifestUrl` in `settings.json`, preserving every other key.
pub fn save_update_settings(
    data_dir: &Path,
    manifest_url: &str,
) -> Result<UpdateSettings, CoreError> {
    let manifest_url = validate_manifest_url(manifest_url, "params.manifestUrl")?;
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let update = root
        .entry("update".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !update.is_object() {
        *update = Value::Object(Map::new());
    }
    update
        .as_object_mut()
        .expect("update value was replaced with an object")
        .insert("manifestUrl".to_string(), json!(manifest_url));
    write_settings_object(data_dir, &path, &root)?;
    Ok(UpdateSettings { manifest_url })
}

/// Run one read-only check.
///
/// Source resolution: `params.manifestUrl` when non-empty, otherwise the stored value.
/// Both empty is the contract's `invalid_params`. The manifest is fetched (10 s, 64 KiB)
/// or read from disk, validated, and compared with [`CURRENT_VERSION`].
pub fn check_update(
    data_dir: &Path,
    params: CheckUpdateParams,
) -> Result<CheckUpdateResult, CoreError> {
    let provided = params.manifest_url.as_deref().map(str::trim).unwrap_or("");
    let (source, field) = if provided.is_empty() {
        (
            load_update_settings(data_dir).manifest_url,
            "settings.update.manifestUrl",
        )
    } else {
        (provided.to_string(), "params.manifestUrl")
    };
    if source.is_empty() {
        return Err(CoreError::invalid_params(
            "params.manifestUrl must be set or configured through app.saveUpdateSettings",
        ));
    }
    let source = validate_manifest_url(&source, field)?;
    let platform = validate_platform(params.platform.as_deref())?;
    let raw = read_manifest_source(&source)?;
    let manifest = parse_manifest(&raw)?;

    let current = ReleaseVersion::parse(CURRENT_VERSION).ok_or_else(|| {
        CoreError::internal(format!(
            "running core version is not a release version: {CURRENT_VERSION}"
        ))
    })?;
    let latest = ReleaseVersion::parse(&manifest.version).ok_or_else(|| {
        CoreError::internal(format!(
            "validated manifest version no longer parses: {}",
            manifest.version
        ))
    })?;
    let asset = platform.and_then(|platform| manifest.assets.get(platform).cloned());
    Ok(CheckUpdateResult {
        current: CURRENT_VERSION.to_string(),
        latest: manifest.version,
        available: latest > current,
        channel: manifest.channel,
        notes: manifest.notes,
        asset,
        checked_at: now_iso8601(),
    })
}

fn validate_platform(value: Option<&str>) -> Result<Option<&'static str>, CoreError> {
    let platform = value.map(str::trim).unwrap_or("");
    if platform.is_empty() {
        return Ok(None);
    }
    let platform = platform.to_ascii_lowercase();
    ASSET_PLATFORMS
        .iter()
        .find(|known| **known == platform)
        .copied()
        .map(Some)
        .ok_or_else(|| {
            CoreError::invalid_params(format!(
                "params.platform must be one of {}",
                ASSET_PLATFORMS.join(", ")
            ))
        })
}

fn is_http_source(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn oversized_manifest() -> CoreError {
    CoreError::invalid_params(format!(
        "manifest is larger than {MAX_MANIFEST_BYTES} bytes"
    ))
}

fn read_manifest_source(source: &str) -> Result<String, CoreError> {
    if is_http_source(source) {
        fetch_manifest(source)
    } else {
        read_local_manifest(Path::new(source))
    }
}

fn read_local_manifest(path: &Path) -> Result<String, CoreError> {
    let meta = fs::metadata(path).map_err(|err| {
        CoreError::not_found(format!(
            "update manifest not found at {}: {err}",
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(CoreError::not_found(format!(
            "update manifest not found at {}: not a regular file",
            path.display()
        )));
    }
    if meta.len() > MAX_MANIFEST_BYTES as u64 {
        return Err(oversized_manifest());
    }
    let bytes = fs::read(path).map_err(|err| {
        CoreError::not_found(format!(
            "cannot read update manifest at {}: {err}",
            path.display()
        ))
    })?;
    String::from_utf8(bytes).map_err(|_| CoreError::invalid_params("manifest is not valid UTF-8"))
}

fn fetch_manifest(url: &str) -> Result<String, CoreError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(MANIFEST_TIMEOUT)
        .no_proxy()
        .build()
        .map_err(|err| CoreError::internal(format!("cannot initialize HTTP client: {err}")))?;
    let response = client
        .get(url)
        .send()
        .map_err(|err| CoreError::network(format!("manifest request failed: {err}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(CoreError::network(format!(
            "manifest request returned HTTP {status}"
        )));
    }
    let mut body = Vec::new();
    response
        .take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|err| CoreError::network(format!("cannot read manifest response: {err}")))?;
    if body.len() > MAX_MANIFEST_BYTES {
        return Err(oversized_manifest());
    }
    String::from_utf8(body).map_err(|_| CoreError::invalid_params("manifest is not valid UTF-8"))
}

/// Parse and validate a `sciark-release@1` manifest. Every failure names the field:
/// `manifest.schema`, `manifest.version`, `manifest.channel`, `manifest.notes`,
/// `manifest.assets.<platform>.<field>`.
pub fn parse_manifest(raw: &str) -> Result<ReleaseManifest, CoreError> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|err| CoreError::invalid_params(format!("manifest is not valid JSON: {err}")))?;
    let Value::Object(object) = value else {
        return Err(CoreError::invalid_params("manifest must be a JSON object"));
    };

    if object.get("schema").and_then(Value::as_str) != Some(MANIFEST_SCHEMA) {
        return Err(CoreError::invalid_params(format!(
            "manifest.schema must be \"{MANIFEST_SCHEMA}\""
        )));
    }

    let version_text = object
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(bad_manifest_version)?;
    let version = ReleaseVersion::parse(version_text).ok_or_else(bad_manifest_version)?;

    let channel = match object.get("channel") {
        None | Some(Value::Null) => "stable".to_string(),
        Some(Value::String(channel)) if !channel.trim().is_empty() => channel.trim().to_string(),
        Some(Value::String(_)) => "stable".to_string(),
        Some(_) => {
            return Err(CoreError::invalid_params(
                "manifest.channel must be a string",
            ))
        }
    };

    let notes = match object.get("notes") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(notes)) => {
            if notes.chars().count() > MAX_NOTES_CHARS {
                return Err(CoreError::invalid_params(format!(
                    "manifest.notes must be at most {MAX_NOTES_CHARS} characters"
                )));
            }
            notes.clone()
        }
        Some(_) => return Err(CoreError::invalid_params("manifest.notes must be a string")),
    };

    let mut assets = BTreeMap::new();
    match object.get("assets") {
        None | Some(Value::Null) => {}
        Some(Value::Object(entries)) => {
            for platform in ASSET_PLATFORMS {
                let Some(entry) = entries.get(platform) else {
                    continue;
                };
                if entry.is_null() {
                    continue;
                }
                assets.insert(platform.to_string(), parse_asset(platform, entry)?);
            }
        }
        Some(_) => {
            return Err(CoreError::invalid_params(
                "manifest.assets must be an object",
            ))
        }
    }

    Ok(ReleaseManifest {
        version: version.to_string(),
        channel,
        notes,
        assets,
    })
}

fn bad_manifest_version() -> CoreError {
    CoreError::invalid_params("manifest.version must be MAJOR.MINOR.PATCH with an optional -suffix")
}

fn parse_asset(platform: &str, value: &Value) -> Result<UpdateAsset, CoreError> {
    let Value::Object(entry) = value else {
        return Err(CoreError::invalid_params(format!(
            "manifest.assets.{platform} must be an object"
        )));
    };

    let file = entry.get("file").and_then(Value::as_str).unwrap_or("");
    let file_valid = !file.is_empty()
        && file.chars().count() <= MAX_ASSET_FILE_CHARS
        && !file.contains('/')
        && !file.contains('\\');
    if !file_valid {
        return Err(CoreError::invalid_params(format!(
            "manifest.assets.{platform}.file must be 1..{MAX_ASSET_FILE_CHARS} characters without path separators"
        )));
    }

    let bytes = match entry.get("bytes").and_then(Value::as_u64) {
        Some(bytes) if bytes <= MAX_ASSET_BYTES => bytes,
        _ => {
            return Err(CoreError::invalid_params(format!(
                "manifest.assets.{platform}.bytes must be an integer in 0..{MAX_ASSET_BYTES}"
            )))
        }
    };

    let sha256 = entry.get("sha256").and_then(Value::as_str).unwrap_or("");
    if sha256.len() != 64 || !sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(CoreError::invalid_params(format!(
            "manifest.assets.{platform}.sha256 must be 64 hex characters"
        )));
    }

    Ok(UpdateAsset {
        file: file.to_string(),
        bytes,
        sha256: sha256.to_ascii_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(value: &str) -> ReleaseVersion {
        ReleaseVersion::parse(value).unwrap_or_else(|| panic!("{value} should parse"))
    }

    #[test]
    fn versions_compare_numerically_and_suffixes_only_break_ties() {
        assert!(version("0.15.0") > version("0.14.9"));
        assert!(version("0.9.0") < version("0.10.0"));
        assert_eq!(version("0.15.0"), version("0.15.0"));
        assert!(version("0.15.0") > version("0.15.0-rc1"));
        assert_eq!(version("0.15.0-rc1"), version("0.15.0-rc2"));
        assert!(version("0.16.0-rc1") > version("0.15.0"));
    }

    #[test]
    fn bad_versions_are_rejected() {
        for bad in ["", "0.15", "0.15.0.1", "v0.15.0", "0.15.x", "0.15.0-"] {
            assert!(ReleaseVersion::parse(bad).is_none(), "{bad} must not parse");
        }
    }

    #[test]
    fn manifest_defaults_channel_and_notes() {
        let manifest = parse_manifest(
            r#"{"schema":"sciark-release@1","version":"0.16.0","assets":{"windows":null}}"#,
        )
        .expect("valid manifest");
        assert_eq!(manifest.version, "0.16.0");
        assert_eq!(manifest.channel, "stable");
        assert_eq!(manifest.notes, "");
        assert!(manifest.assets.is_empty());
    }
}

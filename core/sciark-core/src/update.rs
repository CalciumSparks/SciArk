//! M5.1 release manifest parsing and update checks (`app.updateSettings`,
//! `app.saveUpdateSettings`, `app.checkUpdate`).
//!
//! The core owns the manifest schema and the version comparison so the three clients do
//! not grow three different semver parsers. A check is strictly read-only: it fetches (or
//! reads) at most [`MAX_MANIFEST_BYTES`], compares the manifest version with the running
//! core version and answers. It never writes the manifest to disk, never downloads an
//! asset and never launches an installer.
//!
//! The stored source lives in `settings.json` → `update.*` (`manifestUrl`, `githubRepo`,
//! `autoCheck`, `autoUpdate`); like the M4.1 `ai` block it is kept out of the `settings.get`
//! payload and read through its own method.
//!
//! GitHub Release integration (0.24): when `update.githubRepo` is configured (or a caller
//! passes `source:"github"` / `githubRepo`), the check reads
//! `https://github.com/<owner/repo>/releases/latest/download/manifest.json`, validates the
//! same `sciark-release@1` manifest and derives the asset download URL and release page.
//! The check itself still downloads nothing; the clients stream the asset, verify size and
//! SHA-256 before staging and install only a verified package with the user's consent.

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
/// Default GitHub repository for update checks when no manifest URL is configured.
pub const DEFAULT_GITHUB_REPO: &str = "CalciumSparks/SciArk";
/// Maximum accepted length for an `owner/repo` GitHub repository slug.
pub const MAX_GITHUB_REPO_CHARS: usize = 100;

/// `settings.json` → `update`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    /// Empty means "no configured source".
    pub manifest_url: String,
    /// GitHub `owner/repo` used when no explicit manifest URL is configured. Empty means the
    /// GitHub Release source is not configured (the check keeps requiring a manifest URL); the
    /// clients offer the bundled `CalciumSparks/SciArk` default explicitly.
    #[serde(default)]
    pub github_repo: String,
    /// Whether startup checks for updates through the configured source.
    #[serde(default = "default_auto_check")]
    pub auto_check: bool,
    /// Whether clients may download and stage a verified update automatically.
    #[serde(default = "default_auto_update")]
    pub auto_update: bool,
}

fn default_auto_check() -> bool {
    true
}

fn default_auto_update() -> bool {
    true
}

/// `app.saveUpdateSettings` params. Omitted/null/blank all mean "clear the source".
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveUpdateSettingsParams {
    #[serde(default)]
    pub manifest_url: Option<String>,
    #[serde(default)]
    pub github_repo: Option<String>,
    #[serde(default)]
    pub auto_check: Option<bool>,
    #[serde(default)]
    pub auto_update: Option<bool>,
}

/// Validated update settings accepted by `app.saveUpdateSettings`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedUpdateSettings {
    pub manifest_url: String,
    pub github_repo: String,
    pub auto_check: bool,
    pub auto_update: bool,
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
    /// `auto` (default): manifestUrl → GitHub latest release → bundled repo. `manifest`: only
    /// manifestUrl. `github`: only the GitHub release API.
    #[serde(default)]
    pub source: Option<String>,
    /// When true bypass any cached GitHub release response.
    #[serde(default)]
    pub refresh: bool,
    /// Overrides the stored GitHub `owner/repo` for this call only.
    #[serde(default)]
    pub github_repo: Option<String>,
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
    /// Where the check came from: `manifest` or `github`.
    pub source: String,
    /// Direct download URL when the source is a GitHub release asset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    /// Release page (GitHub) when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    /// Human-readable fallback reason when auto mode fell back from one source to another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_note: Option<String>,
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
    let root = read_settings_object(&path).ok();
    let update = root.as_ref().and_then(|value| value.get("update"));
    let manifest_url = update
        .and_then(|value| value.get("manifestUrl"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
        .to_string();
    let github_repo = update
        .and_then(|value| value.get("githubRepo"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let auto_check = update
        .and_then(|value| value.get("autoCheck"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let auto_update = update
        .and_then(|value| value.get("autoUpdate"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    UpdateSettings {
        manifest_url,
        github_repo,
        auto_check,
        auto_update,
    }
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

/// Validate `app.saveUpdateSettings` and return the normalized settings to store.
/// Omitted fields keep their defaults: manifestUrl "", githubRepo "" (bundled default repo),
/// autoCheck true, autoUpdate true.
pub fn validate_save_update_settings(
    current: &UpdateSettings,
    params: SaveUpdateSettingsParams,
) -> Result<ValidatedUpdateSettings, CoreError> {
    let manifest_url = match params.manifest_url {
        Some(_) => validate_manifest_url(
            params.manifest_url.as_deref().unwrap_or_default(),
            "params.manifestUrl",
        )?,
        None => current.manifest_url.clone(),
    };
    let github_repo = match params.github_repo {
        Some(_) => validate_github_repo(params.github_repo.as_deref().unwrap_or_default())?,
        None => current.github_repo.clone(),
    };
    Ok(ValidatedUpdateSettings {
        manifest_url,
        github_repo,
        auto_check: params.auto_check.unwrap_or(current.auto_check),
        auto_update: params.auto_update.unwrap_or(current.auto_update),
    })
}

/// Validate an optional GitHub repository slug (`owner/repo`). Empty means "use the bundled
/// default repository"; anything else must have exactly one slash and safe characters.
pub fn validate_github_repo(value: &str) -> Result<String, CoreError> {
    let repo = value.trim();
    if repo.is_empty() {
        return Ok(String::new());
    }
    if repo.chars().count() > MAX_GITHUB_REPO_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.githubRepo must be at most {MAX_GITHUB_REPO_CHARS} characters"
        )));
    }
    let valid = {
        let mut parts = repo.split('/');
        let owner = parts.next().unwrap_or("");
        let name = parts.next().unwrap_or("");
        let safe_part = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.starts_with('.')
                && !part.ends_with('.')
                && part
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        };
        parts.next().is_none() && safe_part(owner) && safe_part(name)
    };
    if !valid {
        return Err(CoreError::invalid_params(
            "params.githubRepo must be a GitHub owner/repo slug",
        ));
    }
    Ok(repo.to_string())
}

/// Effective GitHub repository for one check (an explicit override wins, then the stored
/// setting, then [`DEFAULT_GITHUB_REPO`]).
pub fn effective_github_repo(explicit: Option<&str>, stored: &str) -> String {
    let chosen = explicit
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| Some(stored.trim()).filter(|value| !value.is_empty()))
        .unwrap_or("");
    chosen.to_string()
}

/// Manifest URL served by the latest GitHub Release of `repo`.
pub fn github_manifest_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest/download/manifest.json")
}

/// Direct download URL for one release asset published by the CI release job.
pub fn github_download_url(repo: &str, version: &str, file: &str) -> String {
    format!("https://github.com/{repo}/releases/download/v{version}/{file}")
}

/// Release tag page for `repo` and `version`.
pub fn github_release_url(repo: &str, version: &str) -> String {
    format!("https://github.com/{repo}/releases/tag/v{version}")
}

/// Persist the update settings in `settings.json`, preserving every other key.
pub fn save_update_settings(
    data_dir: &Path,
    settings: &ValidatedUpdateSettings,
) -> Result<UpdateSettings, CoreError> {
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let update = root
        .entry("update".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !update.is_object() {
        *update = Value::Object(Map::new());
    }
    let entry = update
        .as_object_mut()
        .expect("update value was replaced with an object");
    entry.insert("manifestUrl".to_string(), json!(settings.manifest_url));
    entry.insert("githubRepo".to_string(), json!(settings.github_repo));
    entry.insert("autoCheck".to_string(), json!(settings.auto_check));
    entry.insert("autoUpdate".to_string(), json!(settings.auto_update));
    write_settings_object(data_dir, &path, &root)?;
    Ok(UpdateSettings {
        manifest_url: settings.manifest_url.clone(),
        github_repo: settings.github_repo.clone(),
        auto_check: settings.auto_check,
        auto_update: settings.auto_update,
    })
}

/// Where a check request should read its manifest from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedUpdateSource {
    /// `manifest` or `github`.
    pub source: &'static str,
    /// Manifest URL (or absolute local path for manifest sources).
    pub manifest_url: String,
    /// Effective GitHub repository for GitHub-derived download URLs.
    pub github_repo: String,
    /// Optional fallback explanation for `auto` checks.
    pub note: Option<String>,
}

/// Validate the `source` parameter: `auto` (default), `manifest` or `github`.
pub fn validate_source(value: Option<&str>) -> Result<&'static str, CoreError> {
    match value
        .map(str::trim)
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "" | "auto" => Ok("auto"),
        "manifest" => Ok("manifest"),
        "github" => Ok("github"),
        other => Err(CoreError::invalid_params(format!(
            "params.source must be auto, manifest or github, got '{other}'"
        ))),
    }
}

/// Resolve one check request into a concrete manifest source without any network I/O.
///
/// - `manifest`: a provided or stored `manifestUrl` is required.
/// - `github`: always uses the GitHub Release latest manifest for the resolved repository.
/// - `auto`: a provided or stored `manifestUrl` wins; otherwise the GitHub latest release is
///   used with the bundled default repository (or the configured override).
pub fn resolve_update_source(
    settings: &UpdateSettings,
    params: &CheckUpdateParams,
) -> Result<ResolvedUpdateSource, CoreError> {
    let mode = validate_source(params.source.as_deref())?;
    let provided = params.manifest_url.as_deref().map(str::trim).unwrap_or("");
    let repo_override = params.github_repo.as_deref();
    if let Some(raw) = repo_override {
        validate_github_repo(raw)?;
    }
    let github_repo = effective_github_repo(repo_override, &settings.github_repo);
    match mode {
        "github" => {
            if github_repo.is_empty() {
                return Err(CoreError::invalid_params(
                    "params.githubRepo or app.saveUpdateSettings githubRepo must be set for source=github",
                ));
            }
            Ok(ResolvedUpdateSource {
                source: "github",
                manifest_url: github_manifest_url(&github_repo),
                github_repo,
                note: None,
            })
        }
        "manifest" => {
            let (raw, field) = if provided.is_empty() {
                (
                    settings.manifest_url.trim().to_string(),
                    "settings.update.manifestUrl",
                )
            } else {
                (provided.to_string(), "params.manifestUrl")
            };
            if raw.is_empty() {
                return Err(CoreError::invalid_params(
                    "params.manifestUrl must be set or configured through app.saveUpdateSettings",
                ));
            }
            let manifest_url = validate_manifest_url(&raw, field)?;
            Ok(ResolvedUpdateSource {
                source: "manifest",
                manifest_url,
                github_repo,
                note: None,
            })
        }
        _ => {
            if !provided.is_empty() {
                let manifest_url = validate_manifest_url(provided, "params.manifestUrl")?;
                return Ok(ResolvedUpdateSource {
                    source: "manifest",
                    manifest_url,
                    github_repo,
                    note: None,
                });
            }
            if !settings.manifest_url.trim().is_empty() {
                let manifest_url =
                    validate_manifest_url(&settings.manifest_url, "settings.update.manifestUrl")?;
                return Ok(ResolvedUpdateSource {
                    source: "manifest",
                    manifest_url,
                    github_repo,
                    note: None,
                });
            }
            if github_repo.is_empty() {
                return Err(CoreError::invalid_params(
                    "params.manifestUrl must be set or configured through app.saveUpdateSettings",
                ));
            }
            Ok(ResolvedUpdateSource {
                source: "github",
                manifest_url: github_manifest_url(&github_repo),
                github_repo,
                note: Some("未配置发布清单地址，已改用 GitHub Release 最新版本清单。".to_string()),
            })
        }
    }
}

/// Run one read-only check.
///
/// Source resolution is documented on [`resolve_update_source`]. The manifest is fetched
/// (10 s, 64 KiB, at most five redirects) or read from disk, validated, and compared with
/// [`CURRENT_VERSION`]. For GitHub sources the result also carries the derived asset download
/// URL and release page so clients can download, verify the SHA-256 and install.
pub fn check_update(
    data_dir: &Path,
    params: CheckUpdateParams,
) -> Result<CheckUpdateResult, CoreError> {
    let settings = load_update_settings(data_dir);
    let resolved = resolve_update_source(&settings, &params)?;
    let platform = validate_platform(params.platform.as_deref())?;
    let raw = read_manifest_source(&resolved.manifest_url)?;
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
    let (download_url, release_url) = if resolved.source == "github" {
        let download = asset.as_ref().map(|asset| {
            github_download_url(&resolved.github_repo, &manifest.version, &asset.file)
        });
        let release = github_release_url(&resolved.github_repo, &manifest.version);
        (download, Some(release))
    } else {
        (None, None)
    };
    Ok(CheckUpdateResult {
        current: CURRENT_VERSION.to_string(),
        latest: manifest.version,
        available: latest > current,
        channel: manifest.channel,
        notes: manifest.notes,
        asset,
        checked_at: now_iso8601(),
        source: resolved.source.to_string(),
        download_url,
        release_url,
        source_note: resolved.note,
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
        .redirect(reqwest::redirect::Policy::limited(5))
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

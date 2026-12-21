//! Non-secret model profiles shared by Windows and Android. Keys never enter this module.
//!
//! A profile describes what a client should run: an OpenAI-compatible chat/embedding/rerank
//! endpoint or a local ONNX model pack. URL policy is enforced here as well as in clients:
//! plain HTTP is accepted only for loopback hosts.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::settings::{read_settings_object, write_settings_object, MAX_SETTINGS_BYTES};

pub const PROFILE_KINDS: [&str; 4] = ["chat", "embedding", "rerank", "layout"];
pub const PROFILE_TRANSPORTS: [&str; 2] = ["openai", "local-onnx"];
const SETTINGS_KEY: &str = "modelProfiles";

/// Validate an http(s) endpoint with the project transport policy.
/// Non-loopback plain HTTP is rejected because it would expose keys and manuscript text.
pub fn validate_endpoint_url(value: &str, field: &str) -> Result<String, CoreError> {
    let base = value.trim().trim_end_matches('/');
    if base.is_empty() || base.chars().count() > 300 || base.chars().any(char::is_whitespace) {
        return Err(CoreError::invalid_params(format!(
            "{field} must be an http(s) URL of at most 300 characters"
        )));
    }
    let lower = base.to_ascii_lowercase();
    let (scheme, rest) = if let Some(rest) = lower.strip_prefix("https://") {
        ("https", rest)
    } else if let Some(rest) = lower.strip_prefix("http://") {
        ("http", rest)
    } else {
        return Err(CoreError::invalid_params(format!(
            "{field} must be an http(s) URL"
        )));
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err(CoreError::invalid_params(format!("{field} has no host")));
    }
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|value| format!("{value}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err(CoreError::invalid_params(format!("{field} has no host")));
    }
    if scheme == "http" && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        return Err(CoreError::invalid_params(format!(
            "{field} must use https:// except for localhost/127.0.0.1/[::1]"
        )));
    }
    // Preserve the caller's original host casing while storing a trailing-slash-free URL.
    Ok(base.to_string())
}

pub fn is_loopback_url(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .map(|v| format!("{v}]"))
            .unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or("").to_string()
    };
    matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelProfile {
    #[serde(default)]
    pub id: String,
    pub label: String,
    pub kind: String,
    pub transport: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<u32>,
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveProfileParams {
    #[serde(default)]
    pub id: Option<String>,
    pub label: String,
    pub kind: String,
    pub transport: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub dimensions: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesResult {
    pub profiles: Vec<ModelProfile>,
}

fn settings_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("settings.json")
}

fn read_profiles_from_root(root: &serde_json::Map<String, Value>) -> Vec<ModelProfile> {
    root.get(SETTINGS_KEY)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| serde_json::from_value::<ModelProfile>(item.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_profiles(data_dir: &Path) -> ProfilesResult {
    let path = settings_path(data_dir);
    let root = match read_settings_object(&path) {
        Ok(root) => root,
        Err(_) => {
            return ProfilesResult {
                profiles: Vec::new(),
            }
        }
    };
    ProfilesResult {
        profiles: read_profiles_from_root(&root),
    }
}

fn validate_profile(
    params: SaveProfileParams,
    existing_id: Option<&str>,
) -> Result<ModelProfile, CoreError> {
    let label = params.label.trim();
    if label.is_empty() || label.chars().count() > 80 {
        return Err(CoreError::invalid_params("label must be 1..=80 characters"));
    }
    let kind = params.kind.trim().to_ascii_lowercase();
    if !PROFILE_KINDS.contains(&kind.as_str()) {
        return Err(CoreError::invalid_params(
            "kind must be chat, embedding, rerank or layout",
        ));
    }
    let transport = params.transport.trim().to_ascii_lowercase();
    if !PROFILE_TRANSPORTS.contains(&transport.as_str()) {
        return Err(CoreError::invalid_params(
            "transport must be openai or local-onnx",
        ));
    }
    if kind == "chat" && transport != "openai" {
        return Err(CoreError::invalid_params(
            "chat profiles use an OpenAI-compatible transport",
        ));
    }
    if kind == "layout" && transport != "local-onnx" {
        return Err(CoreError::invalid_params(
            "layout profiles use a local-onnx transport",
        ));
    }
    let base_url = params.base_url.unwrap_or_default().trim().to_string();
    let base_url = if transport == "openai" {
        validate_endpoint_url(&base_url, "baseUrl")?
    } else if base_url.is_empty() {
        String::new()
    } else {
        validate_endpoint_url(&base_url, "baseUrl").unwrap_or_default()
    };
    let model = params.model.unwrap_or_default().trim().to_string();
    if model.is_empty() || model.chars().count() > 160 {
        return Err(CoreError::invalid_params(
            "model must be 1..=160 characters",
        ));
    }
    if let Some(dim) = params.dimensions {
        if !(1..=4096).contains(&dim) {
            return Err(CoreError::invalid_params(
                "dimensions must be between 1 and 4096",
            ));
        }
    }
    let id = params
        .id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .or(existing_id)
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if id.chars().count() > 80 {
        return Err(CoreError::invalid_params(
            "id must be at most 80 characters",
        ));
    }
    Ok(ModelProfile {
        id,
        label: label.to_string(),
        kind,
        transport,
        base_url,
        model,
        enabled: params.enabled.unwrap_or(true),
        dimensions: params.dimensions,
    })
}

pub fn save_profile(data_dir: &Path, params: SaveProfileParams) -> Result<ModelProfile, CoreError> {
    let path = settings_path(data_dir);
    let mut root = read_settings_object(&path)?;
    let mut profiles = read_profiles_from_root(&root);
    let explicit_id = params
        .id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string);
    let profile = validate_profile(params, explicit_id.as_deref())?;
    if let Some(index) = profiles.iter().position(|item| item.id == profile.id) {
        profiles[index] = profile.clone();
    } else {
        profiles.push(profile.clone());
    }
    let value = serde_json::to_value(&profiles)
        .map_err(|err| CoreError::internal(format!("cannot serialize model profiles: {err}")))?;
    root.insert(SETTINGS_KEY.to_string(), value);
    write_settings_object(data_dir, &path, &root)?;
    Ok(profile)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProfileParams {
    pub id: String,
}

pub fn delete_profile(data_dir: &Path, params: DeleteProfileParams) -> Result<Value, CoreError> {
    let path = settings_path(data_dir);
    let mut root = read_settings_object(&path)?;
    let id = params.id.trim();
    if id.is_empty() {
        return Err(CoreError::invalid_params("id is required"));
    }
    let mut profiles = read_profiles_from_root(&root);
    let before = profiles.len();
    profiles.retain(|item| item.id != id);
    if profiles.len() == before {
        return Err(CoreError::not_found("model profile not found"));
    }
    root.insert(SETTINGS_KEY.to_string(), json!(profiles));
    write_settings_object(data_dir, &path, &root)?;
    Ok(json!({ "deleted": true }))
}

/// Reject oversized or corrupted settings before any model profile write.
pub fn check_settings_readable(data_dir: &Path) -> Result<(), CoreError> {
    let path = settings_path(data_dir);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_SETTINGS_BYTES {
            return Err(CoreError::storage("settings.json is too large"));
        }
    }
    Ok(())
}

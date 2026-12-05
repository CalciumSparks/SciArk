//! Read/write access to the `settings.json` written by the legacy desktop reference app.
//!
//! The native launcher only needs `theme`, `locale`, `onboarded`, the M2.4 `campus`
//! selection and the M4.1 `ai` block. Everything else in that file (campus URLs, profile
//! fields, model preferences) stays untouched and is never logged. Secrets live in
//! `secrets.bin` / the OS keychain and are deliberately never opened by this module: the
//! AI API key stays in the client process, `ai` only carries the non-secret provider
//! shape.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::error::CoreError;
use crate::model::{
    AiSettings, CampusSchoolSelection, CampusSettings, Settings, Theme, AI_PROVIDERS,
    DEFAULT_AI_TEMPERATURE, DEFAULT_LOCALE, MAX_AI_BASE_URL_LEN, MAX_AI_MAX_TOKENS,
    MAX_AI_MODEL_LEN, MIN_AI_MAX_TOKENS,
};

/// Settings files larger than this are ignored instead of loaded into memory.
pub const MAX_SETTINGS_BYTES: u64 = 4 * 1024 * 1024;
/// Locale strings are short BCP-47-ish tags; anything longer is junk.
const MAX_LOCALE_LEN: usize = 35;

/// Load launcher settings without ever failing: a missing, unreadable, oversized or
/// malformed file yields [`Settings::default`].
pub fn load_settings(data_dir: &Path) -> Settings {
    let path = data_dir.join("settings.json");
    let raw = match fs::metadata(&path) {
        Ok(meta) if meta.is_file() && meta.len() <= MAX_SETTINGS_BYTES => {
            fs::read_to_string(&path).ok()
        }
        _ => None,
    };
    raw.and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|value| parse_settings(&value))
        .unwrap_or_default()
}

fn parse_settings(value: &Value) -> Settings {
    let theme = value
        .get("ui")
        .and_then(|ui| ui.get("theme"))
        .and_then(Value::as_str)
        .map(Theme::from_db)
        .unwrap_or_default();

    let locale = value
        .get("locale")
        .or_else(|| value.get("ui").and_then(|ui| ui.get("locale")))
        .and_then(Value::as_str)
        .and_then(sanitize_locale)
        .unwrap_or_else(|| DEFAULT_LOCALE.to_string());

    let onboarded = value
        .get("onboarded")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Settings {
        theme,
        locale,
        onboarded,
        campus: parse_campus(value),
        ai: parse_ai(value),
    }
}

/// Read the M2.4 campus selection. Older stores have no `campus` section and keep
/// loading as before.
fn parse_campus(value: &Value) -> Option<CampusSettings> {
    let school = value.get("campus")?.get("school")?;
    if school.is_null() {
        return None;
    }
    let selection = serde_json::from_value::<CampusSchoolSelection>(school.clone()).ok()?;
    Some(CampusSettings {
        school: Some(selection.normalized()?),
    })
}

/// Read the persisted campus selection, or `None` when this profile has not picked a
/// school yet.
pub fn load_campus_school(data_dir: &Path) -> Option<CampusSchoolSelection> {
    load_settings(data_dir)
        .campus
        .and_then(|campus| campus.school)
}

/// Read the M4.1 `ai` block. Missing sections, missing fields and unusable stored values
/// all fall back to the contract defaults, so `ai.settings` always answers completely.
fn parse_ai(value: &Value) -> AiSettings {
    value
        .get("ai")
        .cloned()
        .and_then(|ai| serde_json::from_value::<AiSettings>(ai).ok())
        .map(AiSettings::normalized)
        .unwrap_or_default()
}

/// The persisted AI selection (defaults filled in).
pub fn load_ai_settings(data_dir: &Path) -> AiSettings {
    load_settings(data_dir).ai
}

/// `ai.saveSettings` parameters. `projectId` is accepted for symmetry with the other
/// native methods and validated when present, but AI settings are profile-global.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAiSettingsParams {
    #[serde(default)]
    pub project_id: Option<String>,
    /// Required; omitted here and enforced by [`validate_save_ai_settings`].
    #[serde(default)]
    pub settings: Option<AiSettings>,
}

/// Validate and clamp one AI selection. Bad values are `invalid_params` and name the
/// offending field (`params.settings.<field>`), matching the M4.1 contract examples.
pub fn validate_ai_settings(settings: AiSettings) -> Result<AiSettings, CoreError> {
    let provider = settings.provider.trim().to_ascii_lowercase();
    if !AI_PROVIDERS.contains(&provider.as_str()) {
        return Err(CoreError::invalid_params(format!(
            "params.settings.provider must be one of {}",
            AI_PROVIDERS.join(", ")
        )));
    }

    let base_url = settings.base_url.trim();
    let base_url = base_url.trim_end_matches('/');
    let http = base_url.starts_with("http://") || base_url.starts_with("https://");
    if base_url.is_empty() || !http || base_url.chars().any(char::is_whitespace) {
        return Err(CoreError::invalid_params(
            "params.settings.baseUrl must be an http(s) URL",
        ));
    }
    if base_url.chars().count() > MAX_AI_BASE_URL_LEN {
        return Err(CoreError::invalid_params(format!(
            "params.settings.baseUrl must be at most {MAX_AI_BASE_URL_LEN} characters"
        )));
    }

    let model = settings.model.trim();
    if model.is_empty() || model.chars().count() > MAX_AI_MODEL_LEN {
        return Err(CoreError::invalid_params(format!(
            "params.settings.model must be 1..{MAX_AI_MODEL_LEN} characters"
        )));
    }

    let temperature = if settings.temperature.is_finite() {
        settings.temperature.clamp(0.0, 2.0)
    } else {
        DEFAULT_AI_TEMPERATURE
    };

    Ok(AiSettings {
        provider,
        base_url: base_url.to_string(),
        model: model.to_string(),
        temperature,
        max_tokens: settings
            .max_tokens
            .clamp(MIN_AI_MAX_TOKENS, MAX_AI_MAX_TOKENS),
        enabled: settings.enabled,
    })
}

/// Validate and resolve `ai.saveSettings` parameters.
pub fn validate_save_ai_settings(params: SaveAiSettingsParams) -> Result<AiSettings, CoreError> {
    if let Some(project_id) = params.project_id.as_deref() {
        crate::drafts::validate_project_id(project_id)?;
    }
    let settings = params.settings.ok_or_else(|| {
        CoreError::invalid_params("params.settings is required for ai.saveSettings")
    })?;
    validate_ai_settings(settings)
}

/// Persist the AI selection under `settings.json` → `ai`, preserving every other key.
///
/// The whole file is read as a JSON object first and only the six `ai` members are
/// written, so `ui`, `campus`, legacy desktop-only keys and even a legacy `ai.apiKey` survive.
/// The write itself is the same temp-file + rename used by the campus selection.
pub fn save_ai_settings(data_dir: &Path, settings: &AiSettings) -> Result<AiSettings, CoreError> {
    let stored = validate_ai_settings(settings.clone())?;
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let ai = root
        .entry("ai".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !ai.is_object() {
        *ai = Value::Object(Map::new());
    }
    let ai = ai
        .as_object_mut()
        .expect("ai value was replaced with an object");
    ai.insert("provider".to_string(), json!(stored.provider));
    ai.insert("baseUrl".to_string(), json!(stored.base_url));
    ai.insert("model".to_string(), json!(stored.model));
    ai.insert("temperature".to_string(), json!(stored.temperature));
    ai.insert("maxTokens".to_string(), json!(stored.max_tokens));
    ai.insert("enabled".to_string(), json!(stored.enabled));
    write_settings_object(data_dir, &path, &root)?;
    Ok(stored)
}

/// Persist `campus.school` into `settings.json` without discarding unrelated fields.
///
/// Existing files are read as a JSON object first, so legacy desktop preferences such as
/// `ui`, `ai` or `searchUrls` survive. A missing file starts from an empty object.
/// Malformed or oversized files are a `storage_error` instead of being overwritten.
pub fn save_campus_selection(
    data_dir: &Path,
    selection: &CampusSchoolSelection,
) -> Result<Settings, CoreError> {
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let campus = root
        .entry("campus".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !campus.is_object() {
        *campus = Value::Object(Map::new());
    }
    let school = serde_json::to_value(selection)
        .map_err(|err| CoreError::internal(format!("cannot serialize campus selection: {err}")))?;
    campus
        .as_object_mut()
        .expect("campus value was replaced with an object")
        .insert("school".to_string(), school);
    write_settings_object(data_dir, &path, &root)?;
    Ok(parse_settings(&Value::Object(root)))
}

pub(crate) fn read_settings_object(path: &Path) -> Result<Map<String, Value>, CoreError> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let meta = fs::metadata(path)
        .map_err(|err| CoreError::storage(format!("cannot inspect settings.json: {err}")))?;
    if !meta.is_file() {
        return Err(CoreError::storage(
            "settings.json exists but is not a regular file",
        ));
    }
    if meta.len() > MAX_SETTINGS_BYTES {
        return Err(CoreError::storage(format!(
            "settings.json is larger than {MAX_SETTINGS_BYTES} bytes; refusing to overwrite it"
        )));
    }
    let text = fs::read_to_string(path)
        .map_err(|err| CoreError::storage(format!("cannot read settings.json: {err}")))?;
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    let value: Value = serde_json::from_str(&text).map_err(|err| {
        CoreError::storage(format!(
            "settings.json is not valid JSON; refusing to overwrite it: {err}"
        ))
    })?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(CoreError::storage(
            "settings.json must contain a JSON object; refusing to overwrite it",
        )),
    }
}

pub(crate) fn write_settings_object(
    data_dir: &Path,
    path: &Path,
    root: &Map<String, Value>,
) -> Result<(), CoreError> {
    fs::create_dir_all(data_dir)
        .map_err(|err| CoreError::storage(format!("cannot create the data directory: {err}")))?;
    let mut text = serde_json::to_string_pretty(&Value::Object(root.clone()))
        .map_err(|err| CoreError::internal(format!("cannot serialize settings.json: {err}")))?;
    text.push('\n');
    let temp = data_dir.join(format!("settings.json.{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&temp, text)
        .map_err(|err| CoreError::storage(format!("cannot write settings.json: {err}")))?;
    if let Err(err) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(CoreError::storage(format!(
            "cannot replace settings.json: {err}"
        )));
    }
    Ok(())
}

/// Accept only short, printable language tags such as `zh-CN`; reject control
/// characters and path-like junk.
fn sanitize_locale(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_LOCALE_LEN {
        return None;
    }
    let valid = trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    valid.then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_theme_locale_and_onboarded() {
        let value = serde_json::json!({
            "onboarded": true,
            "locale": "en-US",
            "ui": { "theme": "herbarium" }
        });
        let settings = parse_settings(&value);
        assert_eq!(settings.theme, Theme::Herbarium);
        assert_eq!(settings.locale, "en-US");
        assert!(settings.onboarded);
    }

    #[test]
    fn falls_back_for_unknown_or_hostile_values() {
        let value = serde_json::json!({
            "onboarded": "yes",
            "locale": "../../etc/passwd",
            "ui": { "theme": "neon" }
        });
        let settings = parse_settings(&value);
        assert_eq!(settings.theme, Theme::Voyage);
        assert_eq!(settings.locale, DEFAULT_LOCALE);
        assert!(!settings.onboarded);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let dir = std::env::temp_dir().join(format!("sciark-settings-{}", uuid::Uuid::new_v4()));
        assert_eq!(load_settings(&dir), Settings::default());
    }

    #[test]
    fn campus_selection_round_trips_and_preserves_unrelated_settings() {
        let dir = std::env::temp_dir().join(format!("sciark-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("temp dir");
        fs::write(
            dir.join("settings.json"),
            r#"{"version":2,"ui":{"theme":"celadon"},"ai":{"apiKey":"keep-me"}}"#,
        )
        .expect("seed settings");

        let selection = CampusSchoolSelection {
            name: "青岛科技大学".into(),
            roots: vec!["qust.edu.cn".into()],
            vpn_host: "wvpn.qust.edu.cn".into(),
            vpn_type: "wrdvpn".into(),
            vpn_login: "https://wvpn.qust.edu.cn/login".into(),
            carsi_idp: "https://idp.qust.edu.cn/idp/shibboleth".into(),
            templates: [(
                "cnki".to_string(),
                "https://example.invalid/cnki".to_string(),
            )]
            .into_iter()
            .collect(),
            entries: [(
                "web_of_science".to_string(),
                "https://example.invalid/wos".to_string(),
            )]
            .into_iter()
            .collect(),
            derived_at: "2026-11-22T00:00:00.000Z".into(),
        };

        let saved = save_campus_selection(&dir, &selection).expect("save selection");
        assert_eq!(
            saved.campus.as_ref().and_then(|c| c.school.as_ref()),
            Some(&selection)
        );
        let loaded = load_campus_school(&dir).expect("load selection");
        assert_eq!(loaded, selection);

        let raw: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).expect("read"))
                .expect("json");
        assert_eq!(raw["ui"]["theme"], "celadon");
        assert_eq!(raw["ai"]["apiKey"], "keep-me");
        assert_eq!(raw["campus"]["school"]["name"], "青岛科技大学");
    }

    #[test]
    fn malformed_settings_are_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("sciark-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("temp dir");
        fs::write(dir.join("settings.json"), "{not json").expect("seed settings");
        let selection = CampusSchoolSelection {
            name: "青岛科技大学".into(),
            ..CampusSchoolSelection::default()
        };
        let error = save_campus_selection(&dir, &selection).expect_err("must refuse");
        assert_eq!(error.code(), crate::error::ErrorCode::StorageError);
        assert_eq!(
            fs::read_to_string(dir.join("settings.json")).expect("read"),
            "{not json"
        );
    }
}

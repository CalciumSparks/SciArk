//! Serde models for the native-core contract v1.
//!
//! Field names and enum spellings are part of `protocol/native-core-v1.md`. The JSON
//! representation stays camelCase; Rust fields use snake_case and rename explicitly.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version of the JSON contract implemented by this core.
pub const CONTRACT_VERSION: u32 = 1;

/// Valid `researchType` values (same set as `src/shared/types.ts`).
pub const RESEARCH_TYPES: [&str; 5] = ["empirical", "review", "theoretical", "secondary", "case"];
/// Valid `stage` values (same set as `src/shared/types.ts`).
pub const STAGES: [&str; 6] = [
    "question",
    "literature",
    "design",
    "data",
    "writing",
    "done",
];
/// Theme ids shipped by SciArk 2.0.
pub const THEMES: [&str; 4] = ["voyage", "observatory", "herbarium", "celadon"];
/// Fallback locale for hosts that have no explicit preference.
pub const DEFAULT_LOCALE: &str = "zh-CN";

/// Providers accepted by the M4.1 `ai` settings section.
pub const AI_PROVIDERS: [&str; 4] = ["tokendance", "deepseek", "openai", "custom"];
/// Default AI provider (`settings.json` → `ai.provider`).
pub const DEFAULT_AI_PROVIDER: &str = "tokendance";
/// Default OpenAI-compatible base URL (`ai.baseUrl`).
pub const DEFAULT_AI_BASE_URL: &str = "https://tokendance.space/gateway/v1";
/// Default model identifier (`ai.model`).
pub const DEFAULT_AI_MODEL: &str = "deepseek-flash-latest";
/// Default sampling temperature (`ai.temperature`).
pub const DEFAULT_AI_TEMPERATURE: f64 = 0.7;
/// Default completion budget (`ai.maxTokens`).
pub const DEFAULT_AI_MAX_TOKENS: u32 = 2048;
/// Longest accepted `ai.baseUrl`, in characters.
pub const MAX_AI_BASE_URL_LEN: usize = 300;
/// Longest accepted `ai.model`, in characters.
pub const MAX_AI_MODEL_LEN: usize = 120;
/// Inclusive `ai.maxTokens` floor.
pub const MIN_AI_MAX_TOKENS: u32 = 1;
/// Inclusive `ai.maxTokens` ceiling.
pub const MAX_AI_MAX_TOKENS: u32 = 32_768;

/// Kind of study; drives which route stages make sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ResearchType {
    #[default]
    Empirical,
    Review,
    Theoretical,
    Secondary,
    Case,
}

impl ResearchType {
    pub const fn as_str(self) -> &'static str {
        match self {
            ResearchType::Empirical => "empirical",
            ResearchType::Review => "review",
            ResearchType::Theoretical => "theoretical",
            ResearchType::Secondary => "secondary",
            ResearchType::Case => "case",
        }
    }

    /// Lenient read used for rows written by older/other clients. Unknown values fall
    /// back to `empirical` (the legacy desktop default) instead of failing the whole list.
    pub fn from_db(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "review" => ResearchType::Review,
            "theoretical" => ResearchType::Theoretical,
            "secondary" => ResearchType::Secondary,
            "case" => ResearchType::Case,
            _ => ResearchType::Empirical,
        }
    }

    /// Mirrors `defaultSkippedStages()` in `src/shared/researchRoute.ts` so rows created
    /// by the native core route the same way in the legacy desktop reference app.
    pub fn default_skipped_stages(self) -> Vec<Stage> {
        match self {
            ResearchType::Review => vec![Stage::Design, Stage::Data],
            ResearchType::Theoretical => vec![Stage::Data],
            ResearchType::Secondary => vec![Stage::Design],
            ResearchType::Empirical | ResearchType::Case => Vec::new(),
        }
    }
}

/// Research route stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    #[default]
    Question,
    Literature,
    Design,
    Data,
    Writing,
    Done,
}

impl Stage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Stage::Question => "question",
            Stage::Literature => "literature",
            Stage::Design => "design",
            Stage::Data => "data",
            Stage::Writing => "writing",
            Stage::Done => "done",
        }
    }

    /// Lenient read for existing databases. Unknown stages fall back to `question`
    /// so a future stage value cannot make every project list fail.
    pub fn from_db(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "literature" => Stage::Literature,
            "design" => Stage::Design,
            "data" => Stage::Data,
            "writing" => Stage::Writing,
            "done" => Stage::Done,
            _ => Stage::Question,
        }
    }
}

/// UI theme id. Unknown stored themes fall back to `voyage`, the product default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Voyage,
    Observatory,
    Herbarium,
    Celadon,
}

impl Theme {
    pub const fn as_str(self) -> &'static str {
        match self {
            Theme::Voyage => "voyage",
            Theme::Observatory => "observatory",
            Theme::Herbarium => "herbarium",
            Theme::Celadon => "celadon",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "observatory" => Theme::Observatory,
            "herbarium" => Theme::Herbarium,
            "celadon" => Theme::Celadon,
            _ => Theme::Voyage,
        }
    }
}

/// `ProjectSummary` from the contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub id: String,
    pub title: String,
    pub field: String,
    pub question: String,
    pub summary: String,
    #[serde(rename = "researchType")]
    pub research_type: ResearchType,
    pub stage: Stage,
    #[serde(rename = "filePath")]
    pub file_path: Option<String>,
    /// Directory that owns this project's on-disk materials (exports/attachments/jobs).
    /// Defaults to `<dataDir>/projects/<id>`; `projects.create` accepts an explicit absolute
    /// `workspaceDir`, and later calls resolve it from `file_path` when present.
    #[serde(rename = "workspaceDir", default)]
    pub workspace_dir: Option<String>,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
}

/// Subset of the legacy desktop `AppSettings` that the native launcher needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    pub locale: String,
    pub onboarded: bool,
    /// M2.4 campus selection. Missing in older stores, hence optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campus: Option<CampusSettings>,
    /// M4.1 AI selection. It is persisted in `settings.json` but deliberately kept out
    /// of the `settings.get` / `app.bootstrap` payload: the contract's `Settings` object
    /// stays `{theme, locale, onboarded}` and clients read the AI block through
    /// `ai.settings` instead.
    #[serde(default, skip_serializing)]
    pub ai: AiSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Voyage,
            locale: DEFAULT_LOCALE.to_string(),
            onboarded: false,
            campus: None,
            ai: AiSettings::default(),
        }
    }
}

/// M4.1 non-secret AI selection (`settings.json` → `ai`).
///
/// The core never stores or reads the API key: the key lives in the platform key store
/// and the HTTP call happens in the client process. Every field defaults, so a missing
/// or partial `ai` object still loads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    #[serde(default = "default_ai_provider")]
    pub provider: String,
    #[serde(default = "default_ai_base_url")]
    pub base_url: String,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default = "default_ai_temperature")]
    pub temperature: f64,
    #[serde(
        default = "default_ai_max_tokens",
        deserialize_with = "deserialize_max_tokens"
    )]
    pub max_tokens: u32,
    #[serde(default)]
    pub enabled: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: DEFAULT_AI_PROVIDER.to_string(),
            base_url: DEFAULT_AI_BASE_URL.to_string(),
            model: DEFAULT_AI_MODEL.to_string(),
            temperature: DEFAULT_AI_TEMPERATURE,
            max_tokens: DEFAULT_AI_MAX_TOKENS,
            enabled: false,
        }
    }
}

impl AiSettings {
    /// Sanitize a value read from disk without failing.
    ///
    /// Unknown providers, non-http(s) URLs and empty/overlong model ids fall back to the
    /// defaults; numbers are clamped. Old or hand-edited `settings.json` files therefore
    /// still answer `ai.settings` with a complete, usable object.
    #[must_use]
    pub fn normalized(self) -> Self {
        let fallback = AiSettings::default();

        let provider = self.provider.trim().to_ascii_lowercase();
        let provider = if AI_PROVIDERS.contains(&provider.as_str()) {
            provider
        } else {
            fallback.provider
        };

        let base_url = normalize_base_url(&self.base_url).unwrap_or(fallback.base_url);
        let model = normalize_model(&self.model).unwrap_or(fallback.model);
        let temperature = if self.temperature.is_finite() {
            self.temperature.clamp(0.0, 2.0)
        } else {
            fallback.temperature
        };

        AiSettings {
            provider,
            base_url,
            model,
            temperature,
            max_tokens: self.max_tokens.clamp(MIN_AI_MAX_TOKENS, MAX_AI_MAX_TOKENS),
            enabled: self.enabled,
        }
    }
}

/// Trim, length-check and scheme-check a stored `baseUrl`; `None` means "not usable".
fn normalize_base_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let trimmed = trimmed.trim_end_matches('/');
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_AI_BASE_URL_LEN
        || trimmed.chars().any(char::is_whitespace)
        || !(trimmed.starts_with("http://") || trimmed.starts_with("https://"))
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Trim and length-check a stored `model`; `None` means "not usable".
fn normalize_model(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_AI_MODEL_LEN {
        return None;
    }
    Some(trimmed.to_string())
}

fn default_ai_provider() -> String {
    DEFAULT_AI_PROVIDER.to_string()
}

fn default_ai_base_url() -> String {
    DEFAULT_AI_BASE_URL.to_string()
}

fn default_ai_model() -> String {
    DEFAULT_AI_MODEL.to_string()
}

fn default_ai_temperature() -> f64 {
    DEFAULT_AI_TEMPERATURE
}

fn default_ai_max_tokens() -> u32 {
    DEFAULT_AI_MAX_TOKENS
}

/// Accept any JSON number for `maxTokens` and coerce it into the `u32` range.
///
/// Validation clamps the result to `1..=32768`; parsing is this tolerant so that a
/// negative or oversized value is clamped instead of failing the whole request.
fn deserialize_max_tokens<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    let number = value
        .as_f64()
        .ok_or_else(|| serde::de::Error::custom("expected a number of max tokens"))?;
    Ok(number.clamp(0.0, f64::from(u32::MAX)).round() as u32)
}

/// `campus` section of `settings.json`; the legacy desktop app uses the same nesting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSettings {
    #[serde(default)]
    pub school: Option<CampusSchoolSelection>,
}

/// Selected school, matching legacy desktop's `CampusSchoolSelection`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSchoolSelection {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub vpn_host: String,
    #[serde(default)]
    pub vpn_type: String,
    #[serde(default)]
    pub vpn_login: String,
    #[serde(default)]
    pub carsi_idp: String,
    #[serde(default)]
    pub templates: BTreeMap<String, String>,
    #[serde(default)]
    pub entries: BTreeMap<String, String>,
    #[serde(default)]
    pub derived_at: String,
}

impl CampusSchoolSelection {
    /// Normalize a selection read from disk the same way legacy desktop's
    /// `normalizeCampusSchoolSelection` does: a non-empty trimmed name is required,
    /// strings are trimmed and empty template/entry values are dropped.
    pub fn normalized(mut self) -> Option<Self> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            return None;
        }
        self.vpn_host = self.vpn_host.trim().to_string();
        self.vpn_type = self.vpn_type.trim().to_string();
        self.vpn_login = self.vpn_login.trim().to_string();
        self.carsi_idp = self.carsi_idp.trim().to_string();
        self.derived_at = self.derived_at.trim().to_string();
        self.roots.retain(|root| !root.trim().is_empty());
        self.templates.retain(|_, url| !url.trim().is_empty());
        self.entries.retain(|_, url| !url.trim().is_empty());
        Some(self)
    }
}

/// `app.bootstrap` result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bootstrap {
    pub projects: Vec<ProjectSummary>,
    pub settings: Settings,
    #[serde(rename = "dataDir")]
    pub data_dir: String,
}

/// `projects.create` params. Every field is optional in JSON so callers can omit
/// defaults; invalid enum spellings still fail with `invalid_params`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectParams {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub research_type: Option<ResearchType>,
    #[serde(default)]
    pub stage: Option<Stage>,
    /// Optional absolute directory chosen by the user for this project's files. When omitted,
    /// the project uses `<dataDir>/projects/<projectId>`.
    #[serde(default)]
    pub workspace_dir: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn research_type_wire_values_and_skipped_stages() {
        assert_eq!(ResearchType::Review.as_str(), "review");
        assert_eq!(
            ResearchType::default_skipped_stages(ResearchType::Review),
            vec![Stage::Design, Stage::Data]
        );
        assert_eq!(
            ResearchType::default_skipped_stages(ResearchType::Empirical),
            Vec::<Stage>::new()
        );
        assert_eq!(ResearchType::from_db("CASE"), ResearchType::Case);
        assert_eq!(ResearchType::from_db("bogus"), ResearchType::Empirical);
    }

    #[test]
    fn stage_and_theme_fallbacks() {
        assert_eq!(Stage::from_db("writing"), Stage::Writing);
        assert_eq!(Stage::from_db("future-stage"), Stage::Question);
        assert_eq!(Theme::from_db("herbarium"), Theme::Herbarium);
        assert_eq!(Theme::from_db("unknown"), Theme::Voyage);
    }

    #[test]
    fn project_summary_uses_camel_case_keys() {
        let summary = ProjectSummary {
            id: "p1".into(),
            title: "T".into(),
            field: "F".into(),
            question: "Q".into(),
            summary: "S".into(),
            research_type: ResearchType::Case,
            stage: Stage::Data,
            file_path: None,
            workspace_dir: None,
            updated_at: "2026-01-01T00:00:00.000Z".into(),
        };
        let value = serde_json::to_value(&summary).expect("serialize");
        assert_eq!(value["researchType"], "case");
        assert_eq!(value["stage"], "data");
        assert!(value.get("filePath").is_some());
        assert!(value.get("updatedAt").is_some());
    }

    #[test]
    fn settings_defaults() {
        let settings = Settings::default();
        assert_eq!(settings.theme, Theme::Voyage);
        assert_eq!(settings.locale, "zh-CN");
        assert!(!settings.onboarded);
    }

    #[test]
    fn ai_settings_defaults_and_camel_case_wire_shape() {
        let ai = AiSettings::default();
        assert_eq!(ai.provider, "tokendance");
        assert_eq!(ai.base_url, "https://tokendance.space/gateway/v1");
        assert_eq!(ai.model, "deepseek-flash-latest");
        assert_eq!(ai.temperature, 0.7);
        assert_eq!(ai.max_tokens, 2048);
        assert!(!ai.enabled);

        let value = serde_json::to_value(&ai).expect("serialize");
        assert_eq!(value["baseUrl"], "https://tokendance.space/gateway/v1");
        assert_eq!(value["maxTokens"], 2048);
        assert_eq!(
            value.as_object().expect("object").len(),
            6,
            "ai has exactly the six contract fields"
        );

        // A partial object fills every missing field from the defaults.
        let partial: AiSettings =
            serde_json::from_value(serde_json::json!({ "enabled": true })).expect("deserialize");
        assert_eq!(partial.provider, "tokendance");
        assert_eq!(partial.model, "deepseek-flash-latest");
        assert!(partial.enabled);
    }

    #[test]
    fn ai_settings_normalization_repairs_stored_values() {
        let repaired = AiSettings {
            provider: "  OpenAI ".into(),
            base_url: " https://api.openai.com/v1// ".into(),
            model: "  gpt-4o-mini  ".into(),
            temperature: 9.5,
            max_tokens: 0,
            enabled: true,
        }
        .normalized();
        assert_eq!(repaired.provider, "openai");
        assert_eq!(repaired.base_url, "https://api.openai.com/v1");
        assert_eq!(repaired.model, "gpt-4o-mini");
        assert_eq!(repaired.temperature, 2.0);
        assert_eq!(repaired.max_tokens, 1);
        assert!(repaired.enabled);

        let fallen_back = AiSettings {
            provider: "bogus".into(),
            base_url: "ftp://example.invalid".into(),
            model: "   ".into(),
            temperature: f64::NAN,
            max_tokens: 2048,
            enabled: false,
        }
        .normalized();
        assert_eq!(fallen_back, AiSettings::default());
    }

    #[test]
    fn settings_keep_ai_out_of_the_wire_shape() {
        let value = serde_json::to_value(Settings::default()).expect("serialize");
        assert!(
            value.get("ai").is_none(),
            "settings.get shape stays three keys"
        );
    }
}

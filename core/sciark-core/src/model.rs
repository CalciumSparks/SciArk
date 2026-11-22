//! Serde models for the native-core contract v1.
//!
//! Field names and enum spellings are part of `protocol/native-core-v1.md`. The JSON
//! representation stays camelCase; Rust fields use snake_case and rename explicitly.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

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
    /// back to `empirical` (the Electron default) instead of failing the whole list.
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
    /// by the native core route the same way in the Electron reference app.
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
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
}

/// Subset of the Electron `AppSettings` that the native launcher needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    pub locale: String,
    pub onboarded: bool,
    /// M2.4 campus selection. Missing in older stores, hence optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campus: Option<CampusSettings>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Voyage,
            locale: DEFAULT_LOCALE.to_string(),
            onboarded: false,
            campus: None,
        }
    }
}

/// `campus` section of `settings.json`; the Electron app uses the same nesting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusSettings {
    #[serde(default)]
    pub school: Option<CampusSchoolSelection>,
}

/// Selected school, matching Electron's `CampusSchoolSelection`.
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
    /// Normalize a selection read from disk the same way Electron's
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
}

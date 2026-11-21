//! Read-only access to the `settings.json` written by the Electron reference app.
//!
//! The native launcher only needs `theme`, `locale` and `onboarded`. Everything else in
//! that file (campus URLs, profile fields, model preferences) stays untouched and is
//! never logged. Secrets live in `secrets.bin` / the OS keychain and are deliberately
//! never opened by this module.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::model::{Settings, Theme, DEFAULT_LOCALE};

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
    }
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
}

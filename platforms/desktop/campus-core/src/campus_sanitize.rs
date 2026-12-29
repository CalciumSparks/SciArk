//! Pure cross-platform bridge payload sanitization and embedded shared script.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Single source of truth shared byte-for-byte with WinUI 3 and Android.
pub const CAMPUS_BRIDGE_JS: &str = include_str!("../../../shared/campus-page.js");
pub const BRIDGE_VERSION: &str = "sciark-campus-page@1";
pub const MAX_BRIDGE_BYTES: usize = 2 * 1024 * 1024; // 2 MiB hard ceiling

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("校园浏览器窗口尚未打开或已关闭")]
    WindowClosed,
    #[error("页面脚本执行超时（>{0}s）")]
    Timeout(u64),
    #[error("页面返回数据超出安全上限（{0} 字节）")]
    PayloadTooLarge(usize),
    #[error("页面脚本未能注入（version={0}）")]
    BridgeUnavailable(String),
    #[error("当前平台暂不支持原生校园脚本拉取")]
    UnsupportedPlatform,
    #[error("WebView2 桥接错误：{0}")]
    Platform(String),
    #[error("页面返回的 JSON 无效：{0}")]
    InvalidJson(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedRecord {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub year: i32,
    #[serde(default)]
    pub venue: String,
    #[serde(default)]
    pub doi: String,
    #[serde(default)]
    pub r#abstract: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusExtractPayload {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub extraction: String,
    #[serde(default)]
    pub adapter: String,
    #[serde(default)]
    pub records: Vec<ExtractedRecord>,
    #[serde(default)]
    pub warning: Option<String>,
}

impl CampusExtractPayload {
    /// Sanitize untrusted records returned from a third-party campus DOM.
    pub fn sanitize(mut self, max_records: usize) -> Self {
        let cap = max_records.clamp(1, 50);
        self.records.retain(|r| !r.title.trim().is_empty());
        self.records.truncate(cap);
        for rec in &mut self.records {
            rec.title = rec.title.trim().chars().take(500).collect();
            rec.authors = rec
                .authors
                .iter()
                .map(|a| a.trim().chars().take(120).collect::<String>())
                .filter(|a| !a.is_empty())
                .take(40)
                .collect();
            rec.venue = rec.venue.trim().chars().take(300).collect();
            rec.doi = rec.doi.trim().chars().take(160).collect();
            rec.r#abstract = rec.r#abstract.trim().chars().take(4000).collect();
            let clean_url = rec.url.trim();
            if clean_url.starts_with("https://") || clean_url.starts_with("http://") {
                rec.url = clean_url.chars().take(1000).collect();
            } else {
                rec.url.clear();
            }
            if rec.year < 0 || rec.year > 2100 {
                rec.year = 0;
            }
        }
        self
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusAutoSearchPayload {
    #[serde(default)]
    pub submitted: bool,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub adapter: String,
}

/// Escape an untrusted query string safely as a JSON/JS string literal.
pub fn js_string_literal(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_bridge_contains_expected_version() {
        assert!(CAMPUS_BRIDGE_JS.contains(BRIDGE_VERSION));
        assert!(CAMPUS_BRIDGE_JS.len() > 10_000);
    }

    #[test]
    fn js_string_literal_escapes_quotes_and_script_breaks() {
        let out = js_string_literal("a\"b\\c\n'd");
        assert!(out.starts_with('"') && out.ends_with('"'));
        assert!(out.contains("\\\""));
        assert!(out.contains("\\\\"));
        assert!(out.contains("\\n"));
    }

    #[test]
    fn sanitize_strips_non_http_urls_and_truncates() {
        let payload = CampusExtractPayload {
            records: vec![
                ExtractedRecord {
                    title: "  ".to_string(),
                    ..Default::default()
                },
                ExtractedRecord {
                    title: "Valid Paper".to_string(),
                    url: "javascript:alert(1)".to_string(),
                    year: 9999,
                    ..Default::default()
                },
                ExtractedRecord {
                    title: "Good Paper".to_string(),
                    url: "https://example.edu/paper/1".to_string(),
                    year: 2026,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
        .sanitize(50);

        assert_eq!(payload.records.len(), 2);
        assert_eq!(payload.records[0].url, "");
        assert_eq!(payload.records[0].year, 0);
        assert_eq!(payload.records[1].url, "https://example.edu/paper/1");
        assert_eq!(payload.records[1].year, 2026);
    }
}

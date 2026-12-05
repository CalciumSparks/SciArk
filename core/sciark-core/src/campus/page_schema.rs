//! Gate M4 page schemas: deterministic heuristics and `settings.json` persistence.
//!
//! legacy desktop probes the live DOM from the hidden campus `webview` and may refine the
//! result with the configured model; the native core reproduces the deterministic
//! heuristic half of `src/main/campusPageProbe.ts` here and persists the accepted
//! [`PageSchema`] values under `campus.pageSchemas` in the same `settings.json` that
//! stores the campus school selection. The JSON payload is exactly the legacy desktop
//! `CampusPageSchema`, so both clients can exchange saved schemas unchanged.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::error::CoreError;
use crate::settings::{read_settings_object, write_settings_object};
use crate::store::now_iso8601;

/// Maximum number of persisted page schemas; the oldest entry is dropped first.
pub const MAX_PAGE_SCHEMAS: usize = 100;
/// Selectors are trimmed to this many characters before they are stored.
pub const MAX_SELECTOR_CHARS: usize = 400;
/// Confidence range published by the protocol for heuristic proposals.
pub const MIN_CONFIDENCE: f64 = 0.2;
/// Confidence range published by the protocol for heuristic proposals.
pub const MAX_CONFIDENCE: f64 = 0.9;

const NOTES_MAX_CHARS: usize = 500;

/// A DOM probe collected by the shared page bridge (`platforms/shared/campus-page.js`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageProbe {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub platform_id: String,
    #[serde(default)]
    pub login_wall: bool,
    #[serde(default)]
    pub captcha: bool,
    #[serde(default)]
    pub forms: Vec<ProbeForm>,
    #[serde(default)]
    pub candidates: Vec<ProbeCandidate>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub captured_at: String,
}

/// One `<form>` captured by the probe.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeForm {
    #[serde(default)]
    pub selector: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub inputs: Vec<ProbeInput>,
}

/// One form control captured by the probe.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeInput {
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub selector: String,
}

/// One repeated result-item container detected by the probe.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeCandidate {
    #[serde(default)]
    pub selector: String,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub sample_titles: Vec<String>,
}

/// The legacy desktop `CampusPageSchema` shape, shared verbatim with the TS client.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSchema {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub school: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub platform_id: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub query_input_selector: String,
    #[serde(default)]
    pub submit_selector: String,
    #[serde(default)]
    pub item_selector: String,
    #[serde(default)]
    pub title_selector: String,
    #[serde(default)]
    pub link_selector: String,
    #[serde(default)]
    pub authors_selector: String,
    #[serde(default)]
    pub year_selector: String,
    #[serde(default)]
    pub venue_selector: String,
    #[serde(default)]
    pub abstract_selector: String,
    #[serde(default)]
    pub next_page_selector: String,
    #[serde(default)]
    pub generated_by: String,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub ai_model: String,
    #[serde(default)]
    pub captured_at: String,
    #[serde(default)]
    pub notes: String,
}

/// `campus.proposePageSchema`: `{probe}` → `{schema,confidence,notes}`.
///
/// The derivation only looks at the probe payload, so the same probe always yields
/// the same schema (the probe's `capturedAt` is echoed, and a URL-derived id keeps
/// repeated proposals on the same row).
pub fn propose(params: &Value) -> Result<Value, CoreError> {
    let raw = params
        .get("probe")
        .ok_or_else(|| CoreError::invalid_params("params.probe is required"))?;
    let probe: PageProbe = serde_json::from_value(raw.clone())
        .map_err(|err| CoreError::invalid_params(format!("params.probe is invalid: {err}")))?;
    if probe.url.trim().is_empty() {
        return Err(CoreError::invalid_params(
            "probe.url must be a non-empty string",
        ));
    }

    let schema = heuristic_schema(&probe);
    Ok(json!({
        "schema": schema,
        "confidence": schema.confidence,
        "notes": schema.notes,
    }))
}

/// `campus.pageSchemas`: `{}` → `{schemas}`.
pub fn list(data_dir: &Path) -> Result<Value, CoreError> {
    Ok(json!({ "schemas": load(data_dir) }))
}

/// `campus.savePageSchema`: `{schema}` → `{schema,schemas}` (upsert by id).
pub fn save(data_dir: &Path, params: &Value) -> Result<Value, CoreError> {
    let raw = params
        .get("schema")
        .ok_or_else(|| CoreError::invalid_params("params.schema is required"))?;
    if !raw.is_object() {
        return Err(CoreError::invalid_params(
            "params.schema must be a JSON object",
        ));
    }
    let schema = serde_json::from_value::<PageSchema>(raw.clone())
        .map_err(|err| CoreError::invalid_params(format!("params.schema is invalid: {err}")))?;
    let schema = normalize_schema(schema);
    let schema = if schema.id.is_empty() {
        PageSchema {
            id: uuid::Uuid::new_v4().to_string(),
            ..schema
        }
    } else {
        schema
    };

    let mut schemas = load(data_dir);
    match schemas.iter().position(|existing| existing.id == schema.id) {
        Some(index) => schemas[index] = schema.clone(),
        None => {
            schemas.push(schema.clone());
            if schemas.len() > MAX_PAGE_SCHEMAS {
                let overflow = schemas.len() - MAX_PAGE_SCHEMAS;
                schemas.drain(0..overflow);
            }
        }
    }
    persist(data_dir, &schemas)?;
    Ok(json!({ "schema": schema, "schemas": schemas }))
}

/// `campus.deletePageSchema`: `{id}` → `{deleted,schemas}`.
pub fn delete(data_dir: &Path, params: &Value) -> Result<Value, CoreError> {
    let id = params
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.id must be a non-empty string",
        ));
    }

    let mut schemas = load(data_dir);
    let before = schemas.len();
    schemas.retain(|schema| schema.id != id);
    let deleted = schemas.len() != before;
    if deleted {
        persist(data_dir, &schemas)?;
    }
    Ok(json!({ "deleted": deleted, "schemas": schemas }))
}

fn heuristic_schema(probe: &PageProbe) -> PageSchema {
    let search_form = probe
        .forms
        .iter()
        .find(|form| form.inputs.iter().any(is_search_input))
        .or_else(|| probe.forms.iter().find(|form| !form.inputs.is_empty()));
    let search_input =
        search_form.and_then(|form| form.inputs.iter().find(|input| is_search_input(input)));

    let query_input_selector = search_input.map(input_selector).unwrap_or_default();
    let submit_selector = match (search_form, search_input) {
        (Some(form), Some(_)) => button_selector(form),
        _ => String::new(),
    };

    let best = best_candidate(&probe.candidates);
    let item_selector = best
        .map(|candidate| candidate.selector.trim().to_string())
        .unwrap_or_default();

    let (
        title_selector,
        link_selector,
        authors_selector,
        year_selector,
        venue_selector,
        abstract_selector,
    ) = if item_selector.is_empty() {
        (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        )
    } else {
        (
                format!("{item_selector} a"),
                format!("{item_selector} a"),
                format!("{item_selector} [class*=\"author\"], {item_selector} .authors"),
                format!("{item_selector} [class*=\"year\"], {item_selector} .date"),
                format!(
                    "{item_selector} [class*=\"source\"], {item_selector} [class*=\"journal\"], {item_selector} .journal"
                ),
                format!(
                    "{item_selector} [class*=\"abstract\"], {item_selector} .abstract, {item_selector} .summary"
                ),
            )
    };
    let next_page_selector = if item_selector.is_empty() {
        String::new()
    } else {
        "a[rel=\"next\"], .pagination a.next, a[class*=\"next\"], a[title*=\"下一页\"], a[title*=\"Next\"]"
            .to_string()
    };

    // Mirrors the legacy desktop scoring: 0.15 base, form/item evidence adds weight,
    // login walls, captchas and empty probes subtract; the protocol clamps the
    // heuristic result into 0.2..=0.9 and rounds to two decimals.
    let mut score = 0.15_f64;
    if !query_input_selector.is_empty() {
        score += 0.2;
    }
    if !submit_selector.is_empty() {
        score += 0.1;
    }
    if !item_selector.is_empty() {
        score += 0.35;
    }
    if !item_selector.is_empty() && !title_selector.is_empty() {
        score += 0.1;
    }
    if probe.login_wall {
        score -= 0.25;
    }
    if probe.captcha {
        score -= 0.05;
    }
    if probe.forms.is_empty() && probe.candidates.is_empty() {
        score -= 0.1;
    }
    let confidence = (score.clamp(MIN_CONFIDENCE, MAX_CONFIDENCE) * 100.0).round() / 100.0;

    let mut notes = Vec::new();
    let source = source_label(&probe.source, &probe.platform_id);
    if !source.is_empty() {
        notes.push(format!("来源：{source}。"));
    }
    notes.push(format!(
        "启发式捕获：{} 个表单、{} 组候选条目。",
        probe.forms.len(),
        probe.candidates.len()
    ));
    if probe.login_wall {
        notes.push("检测到登录墙，需先在校园窗口完成登录。".to_string());
    }
    if probe.captcha {
        notes.push("检测到验证码/人机验证，自动提取可能失败。".to_string());
    }
    if item_selector.is_empty() {
        notes.push("未识别到稳定的结果条目容器。".to_string());
    }
    let notes = truncate_chars(&notes.join(" "), NOTES_MAX_CHARS);

    let captured_at = {
        let explicit = probe.captured_at.trim();
        if explicit.is_empty() {
            now_iso8601()
        } else {
            explicit.to_string()
        }
    };

    PageSchema {
        id: stable_id(probe.url.trim()),
        school: String::new(),
        source: probe.source.trim().to_string(),
        platform_id: probe.platform_id.trim().to_string(),
        url: probe.url.trim().to_string(),
        title: probe.title.trim().to_string(),
        query_input_selector,
        submit_selector,
        item_selector,
        title_selector,
        link_selector,
        authors_selector,
        year_selector,
        venue_selector,
        abstract_selector,
        next_page_selector,
        generated_by: "heuristic".to_string(),
        confidence,
        ai_model: String::new(),
        captured_at,
        notes,
    }
}

fn is_search_input(input: &ProbeInput) -> bool {
    let kind = if input.kind.trim().is_empty() {
        "text"
    } else {
        input.kind.trim()
    };
    let kind = kind.to_ascii_lowercase();
    if !matches!(kind.as_str(), "text" | "search" | "textarea" | "url") {
        return false;
    }
    let haystack =
        format!("{} {} {}", input.name, input.placeholder, input.selector).to_lowercase();
    const NEEDLES: [&str; 10] = [
        "kw",
        "keyword",
        "query",
        "search",
        "word",
        "检索",
        "搜索",
        "关键词",
        "题名",
        "主题",
    ];
    NEEDLES.iter().any(|needle| haystack.contains(needle)) || contains_word(&haystack, "q")
}

/// `\bq\b`-style match for the one-letter search field used by many OPACs.
fn contains_word(haystack: &str, word: &str) -> bool {
    haystack.match_indices(word).any(|(index, _)| {
        let before = haystack[..index].chars().next_back();
        let after = haystack[index + word.len()..].chars().next();
        !is_word_character(before) && !is_word_character(after)
    })
}

fn is_word_character(character: Option<char>) -> bool {
    character.is_some_and(|character| character.is_alphanumeric() || character == '_')
}

fn input_selector(input: &ProbeInput) -> String {
    let selector = input.selector.trim();
    if !selector.is_empty() {
        return selector.to_string();
    }
    let name = input.name.trim();
    if !name.is_empty() {
        return format!("input[name=\"{}\"]", escape_selector_value(name));
    }
    let kind = input.kind.trim();
    if !kind.is_empty() {
        return format!("input[type=\"{}\"]", escape_selector_value(kind));
    }
    String::new()
}

fn button_selector(form: &ProbeForm) -> String {
    if let Some(button) = form.inputs.iter().find(|input| {
        let kind = input.kind.trim().to_ascii_lowercase();
        kind == "submit" || kind == "button"
    }) {
        return input_selector(button);
    }
    let base = form.selector.trim();
    let form_selector = if base.is_empty() { "form" } else { base };
    format!("{form_selector} button[type=\"submit\"], {form_selector} button")
}

fn escape_selector_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn best_candidate(candidates: &[ProbeCandidate]) -> Option<&ProbeCandidate> {
    let mut eligible: Vec<&ProbeCandidate> = candidates
        .iter()
        .filter(|candidate| !candidate.selector.trim().is_empty() && candidate.count >= 3)
        .collect();
    eligible.sort_by(|left, right| {
        right
            .sample_titles
            .len()
            .cmp(&left.sample_titles.len())
            .then_with(|| right.count.cmp(&left.count))
            .then_with(|| left.selector.cmp(&right.selector))
    });
    eligible.first().copied()
}

fn source_label(source: &str, platform_id: &str) -> String {
    let source = source.trim();
    if !source.is_empty() {
        return known_source_label(source);
    }
    platform_id.trim().to_string()
}

fn known_source_label(source: &str) -> String {
    match source {
        "cnki" | "campus-cnki" => "中国知网".to_string(),
        "wanfang" | "campus-wanfang" => "万方".to_string(),
        "scholar" | "campus-scholar" => "Google Scholar".to_string(),
        other if other.starts_with("campus-db-") => {
            let index = &other["campus-db-".len()..];
            if index.is_empty() || !index.chars().all(|character| character.is_ascii_digit()) {
                other.to_string()
            } else {
                format!("校内数据库 {index}")
            }
        }
        other => other.to_string(),
    }
}

/// Deterministic FNV-1a id so repeated proposals for the same URL upsert one row
/// instead of accumulating timestamp ids the way the legacy desktop helper does.
fn stable_id(url: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("page-{hash:016x}")
}

fn truncate_chars(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    value.chars().take(limit).collect()
}

fn normalize_schema(mut schema: PageSchema) -> PageSchema {
    schema.id = schema.id.trim().to_string();
    schema.school = schema.school.trim().to_string();
    schema.source = schema.source.trim().to_string();
    schema.platform_id = schema.platform_id.trim().to_string();
    schema.url = schema.url.trim().to_string();
    schema.title = schema.title.trim().to_string();
    schema.ai_model = schema.ai_model.trim().to_string();
    schema.captured_at = schema.captured_at.trim().to_string();
    schema.notes = schema.notes.trim().to_string();
    for selector in selector_fields_mut(&mut schema) {
        let trimmed = selector.trim().to_string();
        *selector = truncate_chars(&trimmed, MAX_SELECTOR_CHARS);
    }
    schema.generated_by = match schema.generated_by.trim() {
        "ai" => "ai".to_string(),
        "user" => "user".to_string(),
        _ => "heuristic".to_string(),
    };
    schema.confidence = if schema.confidence.is_finite() {
        schema.confidence.clamp(0.0, 1.0)
    } else {
        0.0
    };
    schema
}

fn selector_fields_mut(schema: &mut PageSchema) -> [&mut String; 10] {
    [
        &mut schema.query_input_selector,
        &mut schema.submit_selector,
        &mut schema.item_selector,
        &mut schema.title_selector,
        &mut schema.link_selector,
        &mut schema.authors_selector,
        &mut schema.year_selector,
        &mut schema.venue_selector,
        &mut schema.abstract_selector,
        &mut schema.next_page_selector,
    ]
}

fn load(data_dir: &Path) -> Vec<PageSchema> {
    let root = match read_settings_object(&data_dir.join("settings.json")) {
        Ok(root) => root,
        Err(_) => return Vec::new(),
    };
    parse_schemas(&root)
}

fn parse_schemas(root: &Map<String, Value>) -> Vec<PageSchema> {
    let entries = root
        .get("campus")
        .and_then(Value::as_object)
        .and_then(|campus| campus.get("pageSchemas"))
        .and_then(Value::as_array);
    let Some(entries) = entries else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| serde_json::from_value::<PageSchema>(entry.clone()).ok())
        .map(normalize_schema)
        .collect()
}

fn persist(data_dir: &Path, schemas: &[PageSchema]) -> Result<(), CoreError> {
    let path = data_dir.join("settings.json");
    let mut root = read_settings_object(&path)?;
    let campus = root
        .entry("campus".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !campus.is_object() {
        *campus = Value::Object(Map::new());
    }
    let campus = campus
        .as_object_mut()
        .ok_or_else(|| CoreError::internal("campus settings must be a JSON object"))?;
    let value = serde_json::to_value(schemas)
        .map_err(|err| CoreError::internal(format!("cannot serialize page schemas: {err}")))?;
    campus.insert("pageSchemas".to_string(), value);
    write_settings_object(data_dir, &path, &root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_id_is_deterministic_and_shaped_like_a_page_id() {
        let id = stable_id("https://example.edu/search");
        assert_eq!(id, stable_id("https://example.edu/search"));
        assert_ne!(id, stable_id("https://example.edu/other"));
        assert!(id.starts_with("page-"));
        assert_eq!(id.len(), "page-".len() + 16);
    }

    #[test]
    fn search_inputs_cover_common_opac_and_chinese_names() {
        let probe = |name: &str, kind: &str, placeholder: &str| ProbeInput {
            name: name.to_string(),
            kind: kind.to_string(),
            placeholder: placeholder.to_string(),
            selector: String::new(),
        };
        assert!(is_search_input(&probe("q", "text", "")));
        assert!(is_search_input(&probe("kw", "search", "")));
        assert!(is_search_input(&probe("searchType", "text", "")));
        assert!(is_search_input(&probe("", "text", "检索论文标题")));
        assert!(!is_search_input(&probe("email", "text", "账号")));
        assert!(!is_search_input(&probe("q", "password", "")));
        assert!(!is_search_input(&probe("requestId", "text", "")));
    }

    #[test]
    fn candidate_ranking_prefers_richer_sample_titles_then_count() {
        let candidate = |selector: &str, count: u64, samples: usize| ProbeCandidate {
            selector: selector.to_string(),
            count,
            sample_titles: (0..samples).map(|index| format!("t{index}")).collect(),
        };
        let candidates = vec![
            candidate("div.a", 9, 1),
            candidate("div.b", 4, 3),
            candidate("div.c", 12, 2),
            candidate("div.small", 2, 5),
        ];
        assert_eq!(
            best_candidate(&candidates).map(|best| best.selector.as_str()),
            Some("div.b")
        );
        assert!(best_candidate(&candidates[3..]).is_none());
    }

    #[test]
    fn normalize_strips_unknown_generated_by_and_clamps_confidence() {
        let schema = PageSchema {
            id: " page-1 ".to_string(),
            generated_by: "robot".to_string(),
            confidence: 7.5,
            query_input_selector: "x".repeat(MAX_SELECTOR_CHARS + 30),
            ..PageSchema::default()
        };
        let schema = normalize_schema(schema);
        assert_eq!(schema.id, "page-1");
        assert_eq!(schema.generated_by, "heuristic");
        assert_eq!(schema.confidence, 1.0);
        assert_eq!(
            schema.query_input_selector.chars().count(),
            MAX_SELECTOR_CHARS
        );
    }
}

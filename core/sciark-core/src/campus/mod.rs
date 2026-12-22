//! Campus registry: bundled university WebVPN data and `campus.*` methods.
//!
//! The registry and the database map are generated assets under `resources/campus/`.
//! Both are embedded at compile time with `include_str!` and parsed once behind
//! [`OnceLock`]; the core never fetches them from the network and stores no
//! credentials.
//!
//! The only transformation is the wengine (网瑞达 WebVPN) URL scheme: the target host
//! is encrypted with AES-128-CFB using the school's 16-byte key as both key and IV,
//! then the URL is `https://{vpnHost}/https/{hex(key) + hex(ciphertext)}{path}`.
//! See [`aes`] for the dependency-free implementation.

pub mod aes;
pub mod page_schema;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::CoreError;
use crate::model::CampusSchoolSelection;
use crate::store::now_iso8601;

/// The wengine default token key used by most schools.
pub const DEFAULT_KEY: &str = "wrdvpnisthebest!";
/// `campus.searchSchools` default and maximum `limit`.
pub const DEFAULT_SEARCH_LIMIT: usize = 30;
pub const MAX_SEARCH_LIMIT: usize = 200;
/// Gate M4 page-schema contract version.
pub const PAGE_SCHEMA_VERSION: u32 = 1;
/// The ten selector fields shared with `src/shared/campusRegistry.ts`.
pub const PAGE_FIELDS: [&str; 10] = [
    "queryInputSelector",
    "submitSelector",
    "itemSelector",
    "titleSelector",
    "linkSelector",
    "authorsSelector",
    "yearSelector",
    "venueSelector",
    "abstractSelector",
    "nextPageSelector",
];
/// Allowed values of `generatedBy` in a campus page schema.
pub const PAGE_GENERATED_BY: [&str; 3] = ["heuristic", "ai", "user"];

const REGISTRY_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../resources/campus/university-wvpn.json"
));
const DATABASE_MAP_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../resources/campus/database-map.json"
));
const CALIBRATION_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../resources/campus/calibration.json"
));
/// Schema tag required in `resources/campus/calibration.json`.
pub const CALIBRATION_SCHEMA: &str = "sciark-campus-calibration@1";

static REGISTRY: OnceLock<Registry> = OnceLock::new();
static DATABASE_MAP: OnceLock<DatabaseMap> = OnceLock::new();

fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| {
        serde_json::from_str(REGISTRY_JSON).expect("embedded campus registry must be valid JSON")
    })
}

fn database_map() -> &'static DatabaseMap {
    DATABASE_MAP.get_or_init(|| {
        serde_json::from_str(DATABASE_MAP_JSON).expect("embedded database map must be valid JSON")
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Registry {
    schema: String,
    generated_at: String,
    #[serde(default)]
    source: Value,
    stats: Stats,
    platforms: Vec<Platform>,
    schools: Vec<School>,
}

/// Aggregate counts shipped with the registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub schools: u64,
    pub with_webvpn: u64,
    pub with_entries: u64,
    pub carsi: u64,
    pub entries: u64,
}

/// One database platform known by the registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Platform {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub carsi_likely: bool,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct School {
    #[serde(default)]
    name: String,
    #[serde(default)]
    roots: Vec<String>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    jwc: String,
    #[serde(default)]
    carsi: Option<Carsi>,
    #[serde(default)]
    vpn: Option<Vpn>,
    #[serde(default)]
    entries: BTreeMap<String, String>,
    #[serde(default)]
    unsupported: Option<Unsupported>,
}

/// CARSI federation identity provider for a school.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Carsi {
    #[serde(default)]
    pub idp: String,
    #[serde(default)]
    pub online_since: String,
}

/// WebVPN gateway advertised by a school.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vpn {
    #[serde(default)]
    pub host: String,
    #[serde(default, rename = "type")]
    pub r#type: String,
    #[serde(default)]
    pub product: String,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub custom_key: bool,
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub source: String,
}

/// Why a school has no direct entry, with a suggested workaround.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unsupported {
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub workaround: String,
}

#[derive(Debug, Deserialize)]
struct DatabaseMap {
    #[serde(default)]
    databases: Vec<DatabaseRow>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DatabaseRow {
    index: u32,
    #[serde(default)]
    host: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    query: String,
}

/// How a school can be reached: WebVPN, CARSI, its own portal, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Webvpn,
    Carsi,
    Portal,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Webvpn,
    Carsi,
    Portal,
    None,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchParams {
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    filter: Option<String>,
    #[serde(default)]
    access: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NameParams {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeriveParams {
    #[serde(default)]
    vpn_host: Option<String>,
    /// Accepted as an alias so a caller can say `{ "host": ... }`.
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    target: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RegistryResult<'a> {
    schema: &'a str,
    generated_at: &'a str,
    source: &'a Value,
    stats: &'a Stats,
    platforms: &'a [Platform],
}

/// Summary row returned by `campus.searchSchools`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolSummary {
    pub name: String,
    pub roots: Vec<String>,
    pub vpn_host: String,
    pub vpn_product: String,
    pub carsi_idp: String,
    pub entry_count: usize,
    pub access: Access,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    query: String,
    total: usize,
    schools: Vec<SchoolSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SchoolDetail {
    name: String,
    roots: Vec<String>,
    aliases: Vec<String>,
    jwc: String,
    carsi: Option<Carsi>,
    vpn: Option<Vpn>,
    entries: BTreeMap<String, String>,
    templates: BTreeMap<String, String>,
    access: Access,
    unsupported: Option<Unsupported>,
    entry_count: usize,
}

/// `campus.registry`: schema metadata, stats, platforms and the source block.
///
/// The source block is an addition to the protocol's `{schema, generatedAt, stats,
/// platforms}` shape; clients that only know the protocol ignore it.
pub fn registry_result() -> Result<Value, CoreError> {
    let registry = registry();
    to_value(
        &RegistryResult {
            schema: &registry.schema,
            generated_at: &registry.generated_at,
            source: &registry.source,
            stats: &registry.stats,
            platforms: &registry.platforms,
        },
        "campus registry",
    )
}

/// `campus.calibration`: validated per-adapter calibration ledger embedded from
/// `resources/campus/calibration.json`. Every entry is honestly marked `calibrated: false`
/// until a real-site verification has been recorded.
pub fn calibration_result() -> Result<Value, CoreError> {
    let value: Value = serde_json::from_str(CALIBRATION_JSON).map_err(|err| {
        CoreError::internal(format!("embedded campus calibration is invalid: {err}"))
    })?;
    let schema = value.get("schema").and_then(Value::as_str);
    let platforms = value.get("platforms").and_then(Value::as_array);
    if !value.is_object()
        || schema != Some(CALIBRATION_SCHEMA)
        || !platforms.is_some_and(|items| items.iter().all(Value::is_object))
    {
        return Err(CoreError::internal(format!(
            "embedded campus calibration must be an object with schema {CALIBRATION_SCHEMA} and a platforms array"
        )));
    }
    Ok(value)
}

/// Number of rows in the embedded `database-map.json` (30).
pub fn database_count() -> usize {
    database_map().databases.len()
}

fn to_value<T: Serialize>(value: &T, what: &str) -> Result<Value, CoreError> {
    serde_json::to_value(value)
        .map_err(|err| CoreError::internal(format!("cannot serialize {what}: {err}")))
}

/// `campus.searchSchools`.
pub fn search_schools(params: Value) -> Result<Value, CoreError> {
    let input: SearchParams = serde_json::from_value(params).map_err(|err| {
        CoreError::invalid_params(format!("invalid campus.searchSchools params: {err}"))
    })?;
    let query = input.query.unwrap_or_default().trim().to_string();
    let limit = match input.limit {
        None => DEFAULT_SEARCH_LIMIT,
        Some(value) if value < 1 => {
            return Err(CoreError::invalid_params(
                "invalid campus.searchSchools params: limit must be at least 1",
            ));
        }
        Some(value) => (value as usize).min(MAX_SEARCH_LIMIT),
    };
    let filter_text = input
        .filter
        .or(input.access)
        .unwrap_or_else(|| "all".to_string());
    let filter = parse_filter(&filter_text)?;
    let needle = query.to_lowercase();

    let mut matches: Vec<(u32, &'static School)> = registry()
        .schools
        .iter()
        .filter(|school| matches_filter(school, filter))
        .filter_map(|school| {
            let score = score(school, &needle);
            (score > 0).then_some((score, school))
        })
        .collect();
    matches.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.name.cmp(&right.1.name))
    });

    let total = matches.len();
    let schools = matches
        .into_iter()
        .take(limit)
        .map(|(_, school)| summary(school))
        .collect();
    to_value(
        &SearchResult {
            query,
            total,
            schools,
        },
        "campus school search",
    )
}

/// `campus.school`.
pub fn school_detail(params: Value) -> Result<Value, CoreError> {
    let name = required_name("campus.school", &params)?;
    let school = find_school(&name)
        .ok_or_else(|| CoreError::not_found(format!("unknown school: {name}")))?;
    let detail = SchoolDetail {
        name: school.name.clone(),
        roots: school.roots.clone(),
        aliases: school.aliases.clone(),
        jwc: school.jwc.clone(),
        carsi: school.carsi.clone(),
        vpn: school.vpn.clone(),
        entries: school.entries.clone(),
        templates: templates_for(school),
        access: access(school),
        unsupported: school.unsupported.clone(),
        entry_count: school.entries.len(),
    };
    to_value(&detail, "campus school detail")
}

/// `campus.deriveEntry`.
pub fn derive_entry(params: Value) -> Result<Value, CoreError> {
    let input: DeriveParams = serde_json::from_value(params).map_err(|err| {
        CoreError::invalid_params(format!("invalid campus.deriveEntry params: {err}"))
    })?;
    let raw_vpn_host = input.vpn_host.or(input.host).unwrap_or_default();
    let vpn_host = normalize_vpn_host(&raw_vpn_host)?;
    let target = input.target.unwrap_or_default();
    let (host, path, query) = parse_target(&target)?;
    let key_string = input.key.unwrap_or_else(|| DEFAULT_KEY.to_string());
    let key = key_array(&key_string).ok_or_else(|| {
        CoreError::invalid_params(format!(
            "invalid campus.deriveEntry params: key must be exactly 16 bytes, got {}",
            key_string.len()
        ))
    })?;
    let token = aes::webvpn_token(&key, &host);
    let mut url = format!("https://{vpn_host}/https/{token}{path}");
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query);
    }
    Ok(json!({
        "url": url,
        "token": token,
        "host": host,
        "path": path,
    }))
}

/// Decode and resolve `campus.applySchool` params into a persisted selection shape.
pub fn selection_from_params(params: Value) -> Result<CampusSchoolSelection, CoreError> {
    let name = required_name("campus.applySchool", &params)?;
    selection_for_school(&name)
}

fn selection_for_school(name: &str) -> Result<CampusSchoolSelection, CoreError> {
    let school =
        find_school(name).ok_or_else(|| CoreError::not_found(format!("unknown school: {name}")))?;
    let vpn = school.vpn.as_ref();
    Ok(CampusSchoolSelection {
        name: school.name.clone(),
        roots: school.roots.clone(),
        vpn_host: vpn.map(|value| value.host.clone()).unwrap_or_default(),
        vpn_type: vpn.map(|value| value.r#type.clone()).unwrap_or_default(),
        vpn_login: vpn.map(|value| value.login.clone()).unwrap_or_default(),
        carsi_idp: school
            .carsi
            .as_ref()
            .map(|value| value.idp.clone())
            .unwrap_or_default(),
        templates: templates_for(school),
        entries: school.entries.clone(),
        derived_at: now_iso8601(),
    })
}

/// `campus.pageSchemaContract` (Gate M4).
pub fn page_schema_contract() -> Value {
    json!({
        "version": PAGE_SCHEMA_VERSION,
        "fields": PAGE_FIELDS,
        "generatedBy": PAGE_GENERATED_BY,
        "confidence": { "min": 0.0, "max": 1.0 },
        "note": "legacy desktop performs the DOM probe and optional AI refinement; native clients must honor these field names, generatedBy values and the 0-1 confidence range.",
        "sample": {
            "id": "page-qust-web-of-science",
            "school": "青岛科技大学",
            "source": "campus-db-1",
            "platformId": "web_of_science",
            "url": "https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421e7e056d230356a5f781b8aa59d5b20301c1db852/wos/woscc/basic-search",
            "title": "Web of Science results",
            "queryInputSelector": "input#searchInput",
            "submitSelector": "button[type=submit]",
            "itemSelector": "div.search-results-item",
            "titleSelector": "a.title",
            "linkSelector": "a.title",
            "authorsSelector": "span.authors",
            "yearSelector": "span.year",
            "venueSelector": "span.venue",
            "abstractSelector": "div.abstract",
            "nextPageSelector": "a.next-page",
            "generatedBy": "heuristic",
            "confidence": 0.82,
            "aiModel": "",
            "capturedAt": "2026-11-22T00:00:00.000Z",
            "notes": "Selectors are CSS selectors relative to itemSelector; an empty string means not applicable."
        }
    })
}

fn parse_filter(value: &str) -> Result<Filter, CoreError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "all" => Ok(Filter::All),
        "webvpn" => Ok(Filter::Webvpn),
        "carsi" => Ok(Filter::Carsi),
        "portal" => Ok(Filter::Portal),
        "none" => Ok(Filter::None),
        other => Err(CoreError::invalid_params(format!(
            "invalid campus.searchSchools filter: {other}"
        ))),
    }
}

fn matches_filter(school: &School, filter: Filter) -> bool {
    match filter {
        Filter::All => true,
        Filter::Webvpn => school
            .vpn
            .as_ref()
            .is_some_and(|vpn| !vpn.host.trim().is_empty()),
        Filter::Carsi => school
            .carsi
            .as_ref()
            .is_some_and(|carsi| !carsi.idp.trim().is_empty()),
        Filter::Portal => access(school) == Access::Portal,
        Filter::None => access(school) == Access::None,
    }
}

fn access(school: &School) -> Access {
    if school
        .vpn
        .as_ref()
        .is_some_and(|vpn| !vpn.host.trim().is_empty())
    {
        Access::Webvpn
    } else if school
        .carsi
        .as_ref()
        .is_some_and(|carsi| !carsi.idp.trim().is_empty())
    {
        Access::Carsi
    } else if school.roots.iter().any(|root| !root.trim().is_empty()) {
        Access::Portal
    } else {
        Access::None
    }
}

/// Ranking mirrors `campusSchoolScore` in `src/shared/campusRegistry.ts`.
fn score(school: &School, needle: &str) -> u32 {
    if needle.is_empty() {
        return 1;
    }
    let name = school.name.to_lowercase();
    if name == needle {
        return 100;
    }
    if name.starts_with(needle) {
        return 80;
    }
    if name.contains(needle) {
        return 60;
    }
    let aliases: Vec<String> = school
        .aliases
        .iter()
        .map(|alias| alias.to_lowercase())
        .collect();
    if aliases.iter().any(|alias| alias == needle) {
        return 70;
    }
    if aliases.iter().any(|alias| alias.contains(needle)) {
        return 40;
    }
    if school
        .roots
        .iter()
        .any(|root| root.to_lowercase().contains(needle))
    {
        return 30;
    }
    if school
        .vpn
        .as_ref()
        .is_some_and(|vpn| vpn.host.to_lowercase().contains(needle))
    {
        return 20;
    }
    0
}

fn summary(school: &School) -> SchoolSummary {
    SchoolSummary {
        name: school.name.clone(),
        roots: school.roots.clone(),
        vpn_host: school
            .vpn
            .as_ref()
            .map(|vpn| vpn.host.clone())
            .unwrap_or_default(),
        vpn_product: school
            .vpn
            .as_ref()
            .map(|vpn| vpn.product.clone())
            .unwrap_or_default(),
        carsi_idp: school
            .carsi
            .as_ref()
            .map(|carsi| carsi.idp.clone())
            .unwrap_or_default(),
        entry_count: school.entries.len(),
        access: access(school),
    }
}

fn required_name(method: &str, params: &Value) -> Result<String, CoreError> {
    let input: NameParams = serde_json::from_value(params.clone())
        .map_err(|err| CoreError::invalid_params(format!("invalid {method} params: {err}")))?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err(CoreError::invalid_params(format!(
            "invalid {method} params: name is required"
        )));
    }
    Ok(name.to_string())
}

fn find_school(name: &str) -> Option<&'static School> {
    registry()
        .schools
        .iter()
        .find(|school| school.name == name)
        .or_else(|| {
            registry()
                .schools
                .iter()
                .find(|school| school.name.eq_ignore_ascii_case(name))
        })
}

fn key_array(value: &str) -> Option<[u8; 16]> {
    value.as_bytes().try_into().ok()
}

/// Build all 30 database templates plus the three literature channels.
///
/// Returns an empty map when the school has no WebVPN host, per the protocol.
fn templates_for(school: &School) -> BTreeMap<String, String> {
    let Some(vpn) = school.vpn.as_ref() else {
        return BTreeMap::new();
    };
    let vpn_host = vpn.host.trim();
    let Some(key) = key_array(&vpn.key) else {
        return BTreeMap::new();
    };
    if vpn_host.is_empty() {
        return BTreeMap::new();
    }

    let map = database_map();
    let mut templates = BTreeMap::new();
    for row in &map.databases {
        templates.insert(
            format!("campus-db-{}", row.index),
            template_url(vpn_host, &key, &row.host, &row.path, &row.query),
        );
    }
    if let Some(row) = map.databases.iter().find(|row| row.index == 13) {
        templates.insert(
            "cnki".to_string(),
            template_url(vpn_host, &key, "www.cnki.net", &row.path, &row.query),
        );
    }
    if let Some(row) = map.databases.iter().find(|row| row.index == 18) {
        templates.insert(
            "wanfang".to_string(),
            template_url(
                vpn_host,
                &key,
                "www.wanfangdata.com.cn",
                &row.path,
                &row.query,
            ),
        );
    }
    templates.insert(
        "scholar".to_string(),
        template_url(vpn_host, &key, "scholar.google.com", "/scholar", "q={q}"),
    );
    templates
}

fn template_url(
    vpn_host: &str,
    key: &[u8; 16],
    target_host: &str,
    path: &str,
    query: &str,
) -> String {
    let path = normalize_target_path(path);
    let token = aes::webvpn_token(key, target_host);
    let mut url = format!("https://{vpn_host}/https/{token}{path}");
    if !query.is_empty() {
        url.push('?');
        url.push_str(query);
    }
    url
}

fn normalize_target_path(path: &str) -> String {
    let path = path
        .trim()
        .replace("%7Bq%7D", "{q}")
        .replace("%7bq%7d", "{q}");
    if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    }
}

fn normalize_vpn_host(raw: &str) -> Result<String, CoreError> {
    let mut host = raw.trim();
    for prefix in ["https://", "http://", "HTTPS://", "HTTP://"] {
        if let Some(rest) = host.strip_prefix(prefix) {
            host = rest;
            break;
        }
    }
    let host = host.trim_end_matches('/');
    if host.is_empty()
        || host.contains('/')
        || host.contains('?')
        || host.contains('#')
        || host.chars().any(char::is_whitespace)
    {
        return Err(CoreError::invalid_params(
            "invalid campus.deriveEntry params: vpnHost must be a bare host name",
        ));
    }
    Ok(host.to_string())
}

/// Split a bare host or absolute URL into `(host, path, query)`.
///
/// A bare host (`www.example.com`) yields path `/` and an empty query. Fragments are
/// discarded; the query keeps its original percent-encoding and `{q}` placeholders.
fn parse_target(raw: &str) -> Result<(String, String, String), CoreError> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(CoreError::invalid_params(
            "invalid campus.deriveEntry params: target is required",
        ));
    }
    let rest = match raw.find("://") {
        Some(index) => &raw[index + 3..],
        None => raw,
    };
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..split].trim();
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(CoreError::invalid_params(
            "invalid campus.deriveEntry params: target host is empty",
        ));
    }
    let tail = &rest[split..];
    let tail = tail.split('#').next().unwrap_or("");
    let (path, query) = match tail.split_once('?') {
        Some((path, query)) => (path, query),
        None => (tail, ""),
    };
    let path = if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    Ok((host.to_string(), path, query.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_registry_and_database_map_are_complete() {
        let registry = registry();
        assert_eq!(registry.schema, "sciark-campus-registry@1");
        assert_eq!(registry.stats.schools, 3278);
        assert_eq!(registry.stats.with_webvpn, 835);
        assert_eq!(registry.stats.entries, 8730);
        assert_eq!(registry.platforms.len(), 30);
        assert_eq!(registry.schools.len(), 3278);
        assert_eq!(database_count(), 30);
    }

    #[test]
    fn qust_has_webvpn_and_all_templates() {
        let school = find_school("青岛科技大学").expect("QUST");
        let vpn = school.vpn.as_ref().expect("QUST WebVPN");
        assert_eq!(vpn.host, "wvpn.qust.edu.cn");
        assert_eq!(school.entries.len(), 30);
        let templates = templates_for(school);
        assert_eq!(templates.len(), 33);
        assert!(templates.contains_key("campus-db-1"));
        assert!(templates.contains_key("cnki"));
        assert!(templates.contains_key("wanfang"));
        assert!(templates.contains_key("scholar"));
    }

    #[test]
    fn target_parsing_handles_hosts_urls_and_queries() {
        assert_eq!(
            parse_target("www.webofscience.com").unwrap(),
            (
                "www.webofscience.com".to_string(),
                "/".to_string(),
                String::new()
            )
        );
        assert_eq!(
            parse_target("https://onlinelibrary.wiley.com/action/doSearch?AllField={q}").unwrap(),
            (
                "onlinelibrary.wiley.com".to_string(),
                "/action/doSearch".to_string(),
                "AllField={q}".to_string()
            )
        );
    }
}

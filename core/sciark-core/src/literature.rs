//! Literature radar: `literature.sources` and `literature.search`.
//!
//! Two providers are implemented for M2, matching the legacy desktop reference app's free
//! sources: **Crossref** and **OpenAlex**. Requests are plain GETs with a descriptive
//! `User-Agent`, a 15 s timeout, and **no credentials, cookies, or API keys**. The
//! provider JSON is normalized to one record shape and de-duplicated by DOI, then by
//! normalized title only for DOI-less records with a compatible first-author surname
//! and year, before being returned.
//!
//! The parsing and de-duplication functions are pure so tests never touch the network:
//! see `tests/fixtures/*.json` and `tests/m2_literature.rs`.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::CoreError;

/// Per-provider HTTP timeout. Two sources run sequentially, so a fully dead network
/// surfaces within ~30 s and each failure is reported per source.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Descriptive UA required by the Crossref/OpenAlex polite pools; no contact PII.
pub const USER_AGENT: &str = concat!(
    "SciArkNativeCore/",
    env!("CARGO_PKG_VERSION"),
    " (academic literature search; local desktop application)"
);
/// Sources implemented by the native core in M2.
pub const IMPLEMENTED_SOURCES: [&str; 2] = ["crossref", "openalex"];
/// Default provider set for `literature.search`.
pub const DEFAULT_SOURCES: [&str; 2] = ["crossref", "openalex"];
/// Default result count for `literature.search`.
pub const DEFAULT_LIMIT: usize = 10;
/// Maximum accepted `limit`.
pub const MAX_LIMIT: usize = 50;
/// Longest accepted query, in characters.
pub const MAX_QUERY_CHARS: usize = 500;

const CROSSREF_SELECT: &str =
    "DOI,title,author,abstract,issued,published-print,published-online,container-title,URL";
const OPENALEX_SELECT: &str = "id,title,display_name,authorships,publication_year,\
                               primary_location,doi,abstract_inverted_index";

/// One provider known to the launcher UI, including ones this phase cannot search.
#[derive(Debug, Clone, Copy)]
pub struct SourceDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub enabled: bool,
    pub campus: bool,
}

/// Order and ids mirror `src/shared/sources.ts`; only the free, implemented providers
/// are `enabled` in M2.
pub const SOURCES: &[SourceDefinition] = &[
    SourceDefinition {
        id: "crossref",
        name: "Crossref",
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "europepmc",
        name: "Europe PMC",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "arxiv",
        name: "arXiv",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "pubmed",
        name: "PubMed",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "openalex",
        name: "OpenAlex",
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "doaj",
        name: "DOAJ",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "semanticscholar",
        name: "Semantic Scholar",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "google-scholar",
        name: "Google Scholar",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "google-research",
        name: "Google Research",
        enabled: false,
        campus: false,
    },
    SourceDefinition {
        id: "campus-cnki",
        name: "校园 · 知网",
        enabled: false,
        campus: true,
    },
    SourceDefinition {
        id: "campus-wanfang",
        name: "校园 · 万方",
        enabled: false,
        campus: true,
    },
    SourceDefinition {
        id: "campus-scholar",
        name: "校园 · 学术搜索",
        enabled: false,
        campus: true,
    },
];

const FREE_UNAVAILABLE_REASON: &str = "not available in native M2";
const CAMPUS_UNAVAILABLE_REASON: &str =
    "campus sources require an institutional network and are not available in native M2";

/// `literature.sources` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub campus: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `literature.sources` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourcesResult {
    pub sources: Vec<SourceInfo>,
}

/// Build the stable source catalogue. Enabled flags are facts about the running core,
/// not user preferences (those stay in the UI settings).
pub fn sources() -> SourcesResult {
    let sources = SOURCES
        .iter()
        .map(|source| SourceInfo {
            id: source.id.to_string(),
            name: source.name.to_string(),
            enabled: source.enabled,
            campus: source.campus,
            reason: if source.enabled {
                None
            } else if source.campus {
                Some(CAMPUS_UNAVAILABLE_REASON.to_string())
            } else {
                Some(FREE_UNAVAILABLE_REASON.to_string())
            },
        })
        .collect();
    SourcesResult { sources }
}

/// One campus source exposed by `literature.campusSources`.
///
/// `searchUrl` is a template: `{q}` is replaced with the URL-encoded query. Sources
/// without `{q}` (or without any URL) are entry-only, so `manual` is `true` and the UI
/// must guide the user instead of building a search URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CampusSource {
    pub id: String,
    pub label: String,
    pub group: String,
    #[serde(rename = "searchUrl", skip_serializing_if = "Option::is_none")]
    pub search_url: Option<String>,
    pub manual: bool,
}

/// `literature.campusSources` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CampusSourcesResult {
    pub sources: Vec<CampusSource>,
}

/// Static campus source definition; ids/labels keep the legacy desktop catalog order so a
/// native client and the legacy desktop UI describe the same 33 sources.
struct CampusDefinition {
    id: &'static str,
    label: &'static str,
    group: &'static str,
    search_url: Option<&'static str>,
}

/// 33 campus sources: 3 built-in channels plus the 30 subscription databases from
/// `src/shared/sources.ts`. No credentials are carried; URLs are public entry points.
const CAMPUS_SOURCES: &[CampusDefinition] = &[
    CampusDefinition {
        id: "campus-cnki",
        label: "中国知网",
        group: "channel",
        search_url: Some("https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU"),
    },
    CampusDefinition {
        id: "campus-wanfang",
        label: "万方",
        group: "channel",
        search_url: Some("https://s.wanfangdata.com.cn/paper?q={q}"),
    },
    CampusDefinition {
        id: "campus-scholar",
        label: "Google Scholar",
        group: "channel",
        search_url: Some("https://scholar.google.com/scholar?q={q}"),
    },
    CampusDefinition {
        id: "campus-db-1",
        label: "Web of Science",
        group: "foreign",
        search_url: Some("https://www.webofscience.com/wos/woscc/basic-search"),
    },
    CampusDefinition {
        id: "campus-db-2",
        label: "ScienceDirect",
        group: "foreign",
        search_url: Some("https://www.sciencedirect.com/search?qs={q}"),
    },
    CampusDefinition {
        id: "campus-db-3",
        label: "SciFinder",
        group: "foreign",
        search_url: Some("https://scifinder-n.cas.org/search"),
    },
    CampusDefinition {
        id: "campus-db-4",
        label: "WILEY",
        group: "foreign",
        search_url: Some("https://onlinelibrary.wiley.com/action/doSearch?AllField={q}"),
    },
    CampusDefinition {
        id: "campus-db-5",
        label: "ACS",
        group: "foreign",
        search_url: Some("https://pubs.acs.org/action/doSearch?AllField={q}"),
    },
    CampusDefinition {
        id: "campus-db-6",
        label: "RSC",
        group: "foreign",
        search_url: Some("https://pubs.rsc.org/en/results?searchtext={q}"),
    },
    CampusDefinition {
        id: "campus-db-7",
        label: "IEEE legacy desktopic Library (IEL)",
        group: "foreign",
        search_url: Some("https://ieeexplore.ieee.org/search/searchresult.jsp?queryText={q}"),
    },
    CampusDefinition {
        id: "campus-db-8",
        label: "国道博硕论文库 DDS",
        group: "foreign",
        search_url: Some("https://dds.guodao.cn/result?fast={q}"),
    },
    CampusDefinition {
        id: "campus-db-9",
        label: "Metel 国道教学资源库",
        group: "foreign",
        search_url: Some("https://www.metel.cn/search/fast/course?complex={q}"),
    },
    CampusDefinition {
        id: "campus-db-10",
        label: "外文电子图书",
        group: "foreign",
        search_url: Some("https://www.iresearchbook.cn/"),
    },
    CampusDefinition {
        id: "campus-db-11",
        label: "优秀传统文化视频库",
        group: "chinese",
        search_url: Some("https://www.hnhzjcm.com/huazhijie_pc/#/searchResult/{q}"),
    },
    CampusDefinition {
        id: "campus-db-12",
        label: "研知科研支持数据库",
        group: "chinese",
        search_url: Some("https://yanzhi.kingbooks.com.cn/paper/zs.py?k=TI%3A{q}&co=0&zh=&m=1"),
    },
    CampusDefinition {
        id: "campus-db-13",
        label: "CNKI 中国知网",
        group: "chinese",
        search_url: Some("https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU"),
    },
    CampusDefinition {
        id: "campus-db-14",
        label: "国研网",
        group: "chinese",
        search_url: Some("https://www.drcnet.com.cn/"),
    },
    CampusDefinition {
        id: "campus-db-15",
        label: "高校财经数据库",
        group: "chinese",
        search_url: Some("http://www.bjinfobank.com/indexShow.do?method=index"),
    },
    CampusDefinition {
        id: "campus-db-16",
        label: "北大法宝",
        group: "chinese",
        search_url: Some("https://www.pkulaw.com/"),
    },
    CampusDefinition {
        id: "campus-db-17",
        label: "维普期刊",
        group: "chinese",
        search_url: Some("https://qikan.cqvip.com/Qikan/Search/Index?key={q}"),
    },
    CampusDefinition {
        id: "campus-db-18",
        label: "万方数据",
        group: "chinese",
        search_url: Some("https://s.wanfangdata.com.cn/paper?q={q}"),
    },
    CampusDefinition {
        id: "campus-db-19",
        label: "超星图书",
        group: "chinese",
        search_url: Some("http://www.sslibrary.com/book/search?sw={q}&Field=1"),
    },
    CampusDefinition {
        id: "campus-db-20",
        label: "方正图书",
        group: "chinese",
        search_url: Some("https://www.apabi.com/"),
    },
    CampusDefinition {
        id: "campus-db-21",
        label: "知心心理资源平台",
        group: "trial",
        search_url: Some("https://zxpsy.net/"),
    },
    CampusDefinition {
        id: "campus-db-22",
        label: "智博（外文学术·科研服务）平台",
        group: "trial",
        search_url: Some("https://www.zbscholar.cn/"),
    },
    CampusDefinition {
        id: "campus-db-23",
        label: "掌阅精选数字图书馆",
        group: "trial",
        search_url: Some("https://se.zhangyue.com/channel/index"),
    },
    CampusDefinition {
        id: "campus-db-24",
        label: "京东读书专业版",
        group: "trial",
        search_url: Some("https://m-tob.jd.com/search_dosearch?serch={q}"),
    },
    CampusDefinition {
        id: "campus-db-25",
        label: "书香中国",
        group: "trial",
        search_url: Some("https://www.chineseall.cn/search/keyword"),
    },
    CampusDefinition {
        id: "campus-db-26",
        label: "QQ阅读",
        group: "trial",
        search_url: Some("https://jinghecx.com/responsive/list?keyword={q}"),
    },
    CampusDefinition {
        id: "campus-db-27",
        label: "化学工业出版社电子图书馆",
        group: "trial",
        search_url: Some("https://www.cipread.cn/#/classify"),
    },
    CampusDefinition {
        id: "campus-db-28",
        label: "电子工业出版社（知阅）在线电子书",
        group: "trial",
        search_url: Some("https://www.zhiyuebook.com/result?k={q}&type=keyword"),
    },
    CampusDefinition {
        id: "campus-db-29",
        label: "懒人听书线上资源",
        group: "trial",
        search_url: Some("https://www.lrts.me/"),
    },
    CampusDefinition {
        id: "campus-db-30",
        label: "软件通",
        group: "trial",
        search_url: Some("https://rjt.softtone.cn/index/search/{q}"),
    },
];

/// Build the campus catalogue. `manual` is derived from the URL template so a UI and the
/// legacy desktop catalog agree on which 13 databases require a hand-copied query.
pub fn campus_sources() -> CampusSourcesResult {
    let sources = CAMPUS_SOURCES
        .iter()
        .map(|source| CampusSource {
            id: source.id.to_string(),
            label: source.label.to_string(),
            group: source.group.to_string(),
            search_url: source.search_url.map(str::to_string),
            manual: !source.search_url.is_some_and(|url| url.contains("{q}")),
        })
        .collect();
    CampusSourcesResult { sources }
}

/// One normalized record. Also used as the `papers.import` record shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRecord {
    pub title: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub venue: String,
    #[serde(default)]
    pub doi: Option<String>,
    #[serde(default, rename = "abstract")]
    pub abstract_text: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub source: String,
}

/// Per-provider outcome. `count` is the number of records the provider returned before
/// de-duplication; `message` is only present for `error` (and diagnostic warnings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportStatus {
    Ok,
    Empty,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceReport {
    pub source: String,
    pub status: ReportStatus,
    pub count: usize,
    pub ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// `literature.search` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub query: String,
    pub results: Vec<SearchRecord>,
    pub reports: Vec<SourceReport>,
    pub total_before_dedupe: usize,
    pub duplicates_removed: usize,
}

/// Validated `literature.search` params.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchParams {
    pub query: String,
    pub sources: Vec<&'static str>,
    pub limit: usize,
}

/// Parse and validate the method params. Validation happens before any network I/O so
/// invalid requests never leave the machine.
pub fn parse_search_params(params: &Value) -> Result<SearchParams, CoreError> {
    let object: &Map<String, Value> = params
        .as_object()
        .ok_or_else(|| CoreError::invalid_params("literature.search params must be an object"))?;

    let query = object
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or_else(|| CoreError::invalid_params("params.query must be a non-empty string"))?;
    let query_chars = query.chars().count();
    if query_chars < 2 {
        return Err(CoreError::invalid_params(
            "params.query must contain at least 2 characters",
        ));
    }
    if query_chars > MAX_QUERY_CHARS {
        return Err(CoreError::invalid_params(format!(
            "params.query may contain at most {MAX_QUERY_CHARS} characters"
        )));
    }

    let sources = match object.get("sources") {
        None | Some(Value::Null) => DEFAULT_SOURCES.to_vec(),
        Some(Value::Array(values)) => {
            if values.is_empty() {
                DEFAULT_SOURCES.to_vec()
            } else {
                let mut selected: Vec<&'static str> = Vec::new();
                for value in values {
                    let raw = value.as_str().ok_or_else(|| {
                        CoreError::invalid_params("params.sources must be an array of strings")
                    })?;
                    let id = select_source(raw)?;
                    if !selected.contains(&id) {
                        selected.push(id);
                    }
                }
                selected
            }
        }
        Some(_) => {
            return Err(CoreError::invalid_params(
                "params.sources must be an array of strings",
            ))
        }
    };

    let limit = match object.get("limit") {
        None | Some(Value::Null) => DEFAULT_LIMIT,
        Some(value) => {
            let limit = value.as_u64().ok_or_else(|| {
                CoreError::invalid_params("params.limit must be an integer between 1 and 50")
            })?;
            if !(1..=MAX_LIMIT as u64).contains(&limit) {
                return Err(CoreError::invalid_params(
                    "params.limit must be an integer between 1 and 50",
                ));
            }
            limit as usize
        }
    };

    Ok(SearchParams {
        query: query.to_string(),
        sources,
        limit,
    })
}

fn select_source(raw: &str) -> Result<&'static str, CoreError> {
    let id = raw.trim().to_ascii_lowercase();
    let Some(source) = SOURCES.iter().find(|source| source.id == id) else {
        return Err(CoreError::invalid_params(format!(
            "unknown literature source '{raw}'; valid sources: {}",
            IMPLEMENTED_SOURCES.join(", ")
        )));
    };
    if !source.enabled {
        return Err(CoreError::invalid_params(format!(
            "literature source '{}' is not available in native M2",
            source.id
        )));
    }
    Ok(source.id)
}

/// Run a literature search. Provider failures are reported in `reports` and do not fail
/// the whole request; only an unusable HTTP client (TLS setup) returns an error.
pub fn search(params: &SearchParams) -> Result<SearchResult, CoreError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
        .map_err(|err| CoreError::internal(format!("cannot initialize HTTP client: {err}")))?;

    // Ask for enough rows that de-duplication still leaves `limit` results.
    let rows = (params.limit * 2).clamp(5, MAX_LIMIT);
    let mut records: Vec<SearchRecord> = Vec::new();
    let mut reports: Vec<SourceReport> = Vec::new();
    let mut total_before_dedupe = 0usize;

    for source in &params.sources {
        let started = Instant::now();
        let outcome = match *source {
            "crossref" => fetch_crossref(&client, &params.query, rows),
            "openalex" => fetch_openalex(&client, &params.query, rows),
            other => Err(format!("source '{other}' is not implemented")),
        };
        let ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
        match outcome {
            Ok(found) => {
                let count = found.len();
                total_before_dedupe += count;
                records.extend(found);
                reports.push(SourceReport {
                    source: (*source).to_string(),
                    status: if count == 0 {
                        ReportStatus::Empty
                    } else {
                        ReportStatus::Ok
                    },
                    count,
                    ms,
                    message: None,
                });
            }
            Err(message) => reports.push(SourceReport {
                source: (*source).to_string(),
                status: ReportStatus::Error,
                count: 0,
                ms,
                message: Some(sanitize_message(&message)),
            }),
        }
    }

    let (mut results, duplicates_removed) = dedupe(records);
    results.truncate(params.limit);

    Ok(SearchResult {
        query: params.query.clone(),
        results,
        reports,
        total_before_dedupe,
        duplicates_removed,
    })
}

fn sanitize_message(message: &str) -> String {
    let single_line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    single_line.chars().take(300).collect()
}

fn fetch_crossref(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("query.bibliographic", query.to_string()),
        ("rows", rows.to_string()),
        ("select", CROSSREF_SELECT.to_string()),
        ("filter", "type:journal-article".to_string()),
    ];
    let value = http_get_json(client, "https://api.crossref.org/works", &params)?;
    parse_crossref_value(value).map_err(|_| "crossref returned an unexpected payload".to_string())
}

fn fetch_openalex(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("search", query.to_string()),
        ("per-page", rows.to_string()),
        ("select", OPENALEX_SELECT.to_string()),
    ];
    let value = http_get_json(client, "https://api.openalex.org/works", &params)?;
    parse_openalex_value(value).map_err(|_| "openalex returned an unexpected payload".to_string())
}

fn http_get_json(
    client: &reqwest::blocking::Client,
    url: &str,
    query: &[(&str, String)],
) -> Result<Value, String> {
    let response = client
        .get(url)
        .query(query)
        .send()
        .map_err(|err| format!("request failed: {err}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    let body = response
        .text()
        .map_err(|err| format!("cannot read response: {err}"))?;
    serde_json::from_str(&body).map_err(|_| "response was not valid JSON".to_string())
}

// ---------------------------------------------------------------------------
// Pure parsing / normalization (offline-testable)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
struct CrossrefResponse {
    #[serde(default)]
    message: CrossrefMessage,
}

#[derive(Debug, Default, Deserialize)]
struct CrossrefMessage {
    #[serde(default)]
    items: Vec<CrossrefItem>,
}

#[derive(Debug, Default, Deserialize)]
struct CrossrefItem {
    #[serde(rename = "DOI", default)]
    doi: Option<String>,
    #[serde(default)]
    title: Vec<String>,
    #[serde(default)]
    author: Vec<CrossrefAuthor>,
    #[serde(default, rename = "abstract")]
    abstract_text: Option<String>,
    #[serde(default)]
    issued: Option<CrossrefDate>,
    #[serde(default, rename = "published-print")]
    published_print: Option<CrossrefDate>,
    #[serde(default, rename = "published-online")]
    published_online: Option<CrossrefDate>,
    #[serde(default, rename = "container-title")]
    container_title: Vec<String>,
    #[serde(default, rename = "URL")]
    url: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct CrossrefAuthor {
    #[serde(default)]
    given: Option<String>,
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct CrossrefDate {
    #[serde(default, rename = "date-parts")]
    date_parts: Vec<Vec<i64>>,
}

impl CrossrefDate {
    fn year(&self) -> Option<i64> {
        self.date_parts
            .first()
            .and_then(|parts| parts.first())
            .copied()
            .filter(|year| (0..=3000).contains(year))
    }
}

/// Parse a Crossref `/works` response body.
pub fn parse_crossref(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(|err| {
        CoreError::internal(format!("crossref response is not valid JSON: {err}"))
    })?;
    parse_crossref_value(value)
}

fn parse_crossref_value(value: Value) -> Result<Vec<SearchRecord>, CoreError> {
    let response: CrossrefResponse = serde_json::from_value(value).map_err(|err| {
        CoreError::internal(format!("crossref response has an unexpected shape: {err}"))
    })?;
    Ok(response
        .message
        .items
        .into_iter()
        .filter_map(|item| {
            let title = item.title.first().map(|title| strip_markup(title))?;
            let title = collapse_whitespace(&title);
            if title.is_empty() {
                return None;
            }
            let year = item
                .issued
                .as_ref()
                .and_then(CrossrefDate::year)
                .or_else(|| item.published_print.as_ref().and_then(CrossrefDate::year))
                .or_else(|| item.published_online.as_ref().and_then(CrossrefDate::year));
            let venue = item
                .container_title
                .first()
                .map(|venue| collapse_whitespace(&strip_markup(venue)))
                .unwrap_or_default();
            let doi = item.doi.as_deref().and_then(normalize_doi);
            Some(SearchRecord {
                title,
                authors: crossref_authors(&item.author),
                year,
                venue,
                doi: doi.clone(),
                abstract_text: item
                    .abstract_text
                    .as_deref()
                    .map(clean_abstract)
                    .unwrap_or_default(),
                url: item
                    .url
                    .filter(|url| !url.trim().is_empty())
                    .map(|url| url.trim().to_string())
                    .or_else(|| doi.map(|doi| format!("https://doi.org/{doi}"))),
                source: "crossref".to_string(),
            })
        })
        .collect())
}

fn crossref_authors(authors: &[CrossrefAuthor]) -> Vec<String> {
    authors
        .iter()
        .filter_map(|author| {
            let combined = match (&author.given, &author.family) {
                (Some(given), Some(family)) => format!("{given} {family}"),
                (None, Some(family)) => family.clone(),
                (Some(given), None) => given.clone(),
                (None, None) => author.name.clone().unwrap_or_default(),
            };
            let combined = collapse_whitespace(combined.trim());
            (!combined.is_empty()).then_some(combined)
        })
        .collect()
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexResponse {
    #[serde(default)]
    results: Vec<OpenAlexWork>,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexWork {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "display_name")]
    display_name: Option<String>,
    #[serde(default)]
    doi: Option<String>,
    #[serde(default)]
    publication_year: Option<i64>,
    #[serde(default)]
    authorships: Vec<OpenAlexAuthorship>,
    #[serde(default)]
    primary_location: Option<OpenAlexLocation>,
    #[serde(default)]
    abstract_inverted_index: Option<BTreeMap<String, Vec<i64>>>,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexAuthorship {
    #[serde(default)]
    author: Option<OpenAlexAuthor>,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexAuthor {
    #[serde(default, rename = "display_name")]
    display_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexLocation {
    #[serde(default)]
    landing_page_url: Option<String>,
    #[serde(default)]
    source: Option<OpenAlexSource>,
}

#[derive(Debug, Default, Deserialize)]
struct OpenAlexSource {
    #[serde(default, rename = "display_name")]
    display_name: Option<String>,
}

/// Parse an OpenAlex `/works` response body.
pub fn parse_openalex(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(|err| {
        CoreError::internal(format!("openalex response is not valid JSON: {err}"))
    })?;
    parse_openalex_value(value)
}

fn parse_openalex_value(value: Value) -> Result<Vec<SearchRecord>, CoreError> {
    let response: OpenAlexResponse = serde_json::from_value(value).map_err(|err| {
        CoreError::internal(format!("openalex response has an unexpected shape: {err}"))
    })?;
    Ok(response
        .results
        .into_iter()
        .filter_map(|work| {
            let title = work
                .title
                .or(work.display_name)
                .map(|title| collapse_whitespace(&strip_markup(&title)))
                .unwrap_or_default();
            if title.is_empty() {
                return None;
            }
            let doi = work.doi.as_deref().and_then(normalize_doi);
            let landing = work
                .primary_location
                .as_ref()
                .and_then(|location| location.landing_page_url.clone())
                .filter(|url| !url.trim().is_empty());
            let venue = work
                .primary_location
                .as_ref()
                .and_then(|location| location.source.as_ref())
                .and_then(|source| source.display_name.as_deref())
                .map(|venue| collapse_whitespace(&strip_markup(venue)))
                .unwrap_or_default();
            let authors = work
                .authorships
                .iter()
                .filter_map(|authorship| {
                    authorship
                        .author
                        .as_ref()
                        .and_then(|author| author.display_name.as_deref())
                        .map(collapse_whitespace)
                        .filter(|name| !name.is_empty())
                })
                .collect();
            Some(SearchRecord {
                title,
                authors,
                year: work
                    .publication_year
                    .filter(|year| (0..=3000).contains(year)),
                venue,
                doi: doi.clone(),
                abstract_text: work
                    .abstract_inverted_index
                    .as_ref()
                    .map(rebuild_abstract)
                    .unwrap_or_default(),
                url: landing
                    .map(|url| url.trim().to_string())
                    .or_else(|| {
                        work.id
                            .map(|id| id.trim().to_string())
                            .filter(|id| id.starts_with("http"))
                    })
                    .or_else(|| doi.map(|doi| format!("https://doi.org/{doi}"))),
                source: "openalex".to_string(),
            })
        })
        .collect())
}

fn rebuild_abstract(index: &BTreeMap<String, Vec<i64>>) -> String {
    let mut words: Vec<(i64, &str)> = Vec::new();
    for (word, positions) in index {
        for position in positions {
            words.push((*position, word.as_str()));
        }
    }
    words.sort_by_key(|(position, _)| *position);
    let joined = words
        .into_iter()
        .map(|(_, word)| word)
        .collect::<Vec<_>>()
        .join(" ");
    clean_abstract(&joined)
}

/// Lowercase, strip DOI URL prefixes, drop trailing punctuation; `None` when empty.
pub fn normalize_doi(value: &str) -> Option<String> {
    let mut doi = value.trim().to_ascii_lowercase();
    for prefix in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
    ] {
        if let Some(rest) = doi.strip_prefix(prefix) {
            doi = rest.trim().to_string();
        }
    }
    let doi = doi.trim_end_matches(['.', ',', ';', ' ']).to_string();
    (!doi.is_empty()).then_some(doi)
}

/// De-duplication key for titles: markup removed, `&amp;` → `and`, lowercase, and only
/// alphanumeric characters kept (matches the legacy desktop `normalizeTitleKey`).
pub fn normalize_title_key(title: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    let mut in_tag = false;
    for character in title.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            other if !in_tag => cleaned.push(other),
            _ => {}
        }
    }
    cleaned
        .replace("&amp;", "and")
        .to_lowercase()
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

/// Strip HTML/JATS markup and decode the few entities that appear in provider metadata.
pub fn strip_markup(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_tag = false;
    for character in input.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            other if !in_tag => output.push(other),
            _ => {}
        }
    }
    decode_entities(&output)
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_abstract(raw: &str) -> String {
    let stripped = collapse_whitespace(&strip_markup(raw));
    let text = trimmed_abstract_prefix(&stripped).trim();
    text.chars().take(8000).collect()
}

fn trimmed_abstract_prefix(text: &str) -> &str {
    if text
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("abstract"))
    {
        &text[8..]
    } else {
        text
    }
}

/// Normalize the first author's family name for the conservative title fallback:
/// the part before the first comma (`Lovelace, Ada`), otherwise the last whitespace
/// token (`Ada Lovelace`). Missing authors yield `None`.
fn first_author_surname(record: &SearchRecord) -> Option<String> {
    let author = record.authors.iter().find(|name| !name.trim().is_empty())?;
    let trimmed = author.trim();
    let family = match trimmed.split_once(',') {
        Some((family, _given)) => family.trim(),
        None => trimmed.split_whitespace().last().unwrap_or("").trim(),
    };
    let surname: String = family
        .chars()
        .flat_map(|character| character.to_lowercase())
        .filter(|character| character.is_alphanumeric())
        .collect();
    (!surname.is_empty()).then_some(surname)
}

/// A title fallback is only safe when both records are DOI-less and both provide
/// the same normalized title, first-author surname and year. Missing metadata is
/// not treated as evidence that two generic same-title records are the same work.
fn title_fallback_key(record: &SearchRecord) -> Option<(String, String, i64)> {
    let title = normalize_title_key(&record.title);
    if title.is_empty() {
        return None;
    }
    let surname = first_author_surname(record)?;
    let year = record.year?;
    Some((title, surname, year))
}

/// De-duplicate by normalized DOI; merge missing fields and keep the longer abstract.
/// Records with different non-empty DOIs never merge, directly or transitively. Only
/// DOI-less records may use the title fallback, and only when normalized title,
/// first-author surname and year are all present and equal. Output keeps the first
/// occurrence position and input order is deterministic.
pub fn dedupe(records: Vec<SearchRecord>) -> (Vec<SearchRecord>, usize) {
    let total = records.len();
    let mut doi_index: HashMap<String, usize> = HashMap::new();
    let mut title_index: HashMap<(String, String, i64), usize> = HashMap::new();
    let mut merged: Vec<SearchRecord> = Vec::with_capacity(total);

    for record in records {
        let doi_key = record.doi.as_deref().and_then(normalize_doi);
        // A record with a DOI is matched only by that DOI. It is never registered in
        // or matched against the title index, which rules out transitive DOI mixing.
        let existing = if let Some(doi) = doi_key.as_ref() {
            doi_index.get(doi).copied()
        } else {
            title_fallback_key(&record).and_then(|key| title_index.get(&key).copied())
        };

        if let Some(position) = existing {
            merge_record(&mut merged[position], record);
        } else {
            let position = merged.len();
            if let Some(doi) = doi_key {
                doi_index.insert(doi, position);
            } else if let Some(key) = title_fallback_key(&record) {
                title_index.insert(key, position);
            }
            merged.push(record);
        }
    }

    let duplicates = total.saturating_sub(merged.len());
    (merged, duplicates)
}

fn merge_record(primary: &mut SearchRecord, candidate: SearchRecord) {
    if primary.title.is_empty() {
        primary.title = candidate.title;
    }
    if primary.authors.is_empty() {
        primary.authors = candidate.authors;
    }
    if primary.year.is_none() {
        primary.year = candidate.year;
    }
    if primary.venue.is_empty() {
        primary.venue = candidate.venue;
    }
    if primary.doi.is_none() {
        primary.doi = candidate.doi;
    }
    if candidate.abstract_text.len() > primary.abstract_text.len() {
        primary.abstract_text = candidate.abstract_text;
    }
    if primary.url.is_none() {
        primary.url = candidate.url;
    }
    if primary.source.is_empty() {
        primary.source = candidate.source;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn params_validation_is_strict() {
        assert!(parse_search_params(&json!({})).is_err());
        assert!(parse_search_params(&json!({"query":"a"})).is_err());
        assert!(parse_search_params(&json!({"query":"ab","limit":0})).is_err());
        assert!(parse_search_params(&json!({"query":"ab","limit":51})).is_err());
        assert!(parse_search_params(&json!({"query":"ab","sources":["nope"]})).is_err());
        // Known but not implemented in M2.
        assert!(parse_search_params(&json!({"query":"ab","sources":["europepmc"]})).is_err());
        let params = parse_search_params(&json!({"query":" graph neural networks "})).expect("ok");
        assert_eq!(params.query, "graph neural networks");
        assert_eq!(params.sources, DEFAULT_SOURCES.to_vec());
        assert_eq!(params.limit, DEFAULT_LIMIT);
    }

    #[test]
    fn source_catalogue_has_two_enabled_sources() {
        let catalogue = sources();
        let enabled: Vec<_> = catalogue
            .sources
            .iter()
            .filter(|source| source.enabled)
            .map(|source| source.id.as_str())
            .collect();
        assert_eq!(enabled, IMPLEMENTED_SOURCES.to_vec());
        let campus = catalogue
            .sources
            .iter()
            .find(|source| source.id == "campus-cnki")
            .expect("campus source");
        assert!(campus.campus && !campus.enabled);
        assert!(campus.reason.is_some());
    }

    #[test]
    fn doi_and_title_normalization() {
        assert_eq!(
            normalize_doi(" https://doi.org/10.1145/ABC.123 "),
            Some("10.1145/abc.123".into())
        );
        assert_eq!(normalize_doi("10.1/x."), Some("10.1/x".into()));
        assert_eq!(normalize_doi("   "), None);
        assert_eq!(
            normalize_title_key("Attention <i>Is</i> All You &amp; Need?"),
            "attentionisallyouandneed"
        );
        assert_eq!(
            normalize_title_key("Attention is all you need"),
            "attentionisallyouneed"
        );
    }

    #[test]
    fn dedupe_matches_doi_then_title_and_merges_abstracts() {
        let records = vec![
            SearchRecord {
                title: "Attention Is All You Need".into(),
                doi: Some("10.1/x".into()),
                abstract_text: "short".into(),
                source: "crossref".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "attention is all you need".into(),
                doi: Some("10.1/X".into()),
                abstract_text: "a much longer abstract".into(),
                venue: "NeurIPS".into(),
                source: "openalex".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "A different paper".into(),
                ..SearchRecord::default()
            },
        ];
        let (merged, duplicates) = dedupe(records);
        assert_eq!(duplicates, 1);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].abstract_text, "a much longer abstract");
        assert_eq!(merged[0].venue, "NeurIPS");
        assert_eq!(merged[0].source, "crossref");
    }
}

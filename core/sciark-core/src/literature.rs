//! Literature radar: `literature.sources`, `literature.search` and campus catalogues.
//!
//! Free providers are queried in parallel with plain GETs, a descriptive `User-Agent`,
//! a 15 s per-request timeout, and **no credentials, cookies, or API keys**. Provider JSON,
//! Atom/XML and public result HTML are normalized to one record shape and de-duplicated by
//! DOI, then by normalized title only for DOI-less records with a compatible first-author
//! surname and year, before being returned. Campus subscription databases require the
//! user's own institutional session and are searched in the client's campus browser, never
//! by the core.
//!
//! The parsing and de-duplication functions are pure so tests never touch the network:
//! see `tests/fixtures/*.json` and `tests/m2_literature.rs`.

use std::collections::{BTreeMap, HashMap};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::CoreError;

/// Per-provider HTTP timeout. Free sources are queried in parallel, so a fully dead network
/// surfaces within roughly one timeout and each failure is reported per source.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Descriptive UA required by polite pools and public metadata endpoints; no contact PII.
pub const USER_AGENT: &str = concat!(
    "SciArkNativeCore/",
    env!("CARGO_PKG_VERSION"),
    " (academic literature search; local desktop application)"
);
/// Free sources implemented by the native core.
pub const IMPLEMENTED_SOURCES: [&str; 9] = [
    "crossref",
    "europepmc",
    "arxiv",
    "pubmed",
    "openalex",
    "doaj",
    "semanticscholar",
    "google-scholar",
    "google-research",
];
/// Default provider set for `literature.search`: all free sources (aggregated search).
pub const DEFAULT_SOURCES: [&str; 9] = IMPLEMENTED_SOURCES;
/// Default result count for `literature.search`.
pub const DEFAULT_LIMIT: usize = 10;
/// Maximum accepted `limit`.
pub const MAX_LIMIT: usize = 50;
/// Longest accepted query, in characters.
pub const MAX_QUERY_CHARS: usize = 500;

const CROSSREF_SELECT: &str =
    "DOI,title,author,abstract,issued,published-print,published-online,container-title,URL";

/// One provider known to the launcher UI, including campus channels this core cannot search.
#[derive(Debug, Clone, Copy)]
pub struct SourceDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub enabled: bool,
    pub campus: bool,
}

/// Order and ids mirror the shared source catalogue; every free source is enabled, while
/// campus subscription channels stay disabled in the core because they require the user's
/// own institutional browser session (see `literature.campusSources`).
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
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "arxiv",
        name: "arXiv",
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "pubmed",
        name: "PubMed",
        enabled: true,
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
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "semanticscholar",
        name: "Semantic Scholar",
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "google-scholar",
        name: "Google Scholar",
        enabled: true,
        campus: false,
    },
    SourceDefinition {
        id: "google-research",
        name: "Google Research",
        enabled: true,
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

const CAMPUS_UNAVAILABLE_REASON: &str =
    "campus sources require the client campus browser session; use literature.campusSources";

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
            } else {
                Some(CAMPUS_UNAVAILABLE_REASON.to_string())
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
        label: "IEEE Electronic Library (IEL)",
        group: "foreign",
        search_url: Some("https://ieeexplore.ieee.org/search/searchresult.jsp?queryText={q}"),
    },
    CampusDefinition {
        id: "campus-db-8",
        label: "国道博硕论文库--DDS",
        group: "foreign",
        search_url: Some("https://dds.guodao.cn/result?fast={q}"),
    },
    CampusDefinition {
        id: "campus-db-9",
        label: "Metel国道教学资源库",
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
        label: "知识视界智库系统",
        group: "trial",
        search_url: Some("https://zk.libvideo.com/"),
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

/// Classify one provider error into a rate-limit flag and an actionable Chinese hint.
/// Pure so tests never need to reach the network.
pub fn classify_provider_error(message: &str) -> (bool, String) {
    let lower = message.to_ascii_lowercase();
    if lower.contains("429")
        || lower.contains("rate limit")
        || lower.contains("rate-limit")
        || lower.contains("rate_limit")
        || lower.contains("too many requests")
        || message.contains("限流")
    {
        return (
            true,
            "该来源触发限流，请稍后重试或减少同时查询的来源数量。".to_string(),
        );
    }
    if lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("time out")
        || lower.contains("network")
        || lower.contains("connection")
        || lower.contains("dns")
        || lower.contains("tls")
        || lower.contains("eof")
        || lower.contains("request failed")
        || lower.contains("cannot read response")
        || message.contains("超时")
        || message.contains("网络")
    {
        return (
            false,
            "检查网络连接或稍后重试；其他来源不受影响。".to_string(),
        );
    }
    (
        false,
        "该来源暂时不可用，可稍后重试或换用其他来源。".to_string(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceReport {
    pub source: String,
    pub status: ReportStatus,
    pub count: usize,
    pub ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub rate_limited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// Per-source contribution to an aggregated search after de-duplication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceContribution {
    pub source: String,
    pub before_dedupe: usize,
    pub unique: usize,
    pub merged: usize,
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
    pub contributions: Vec<SourceContribution>,
    pub total_unique: usize,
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
            "literature source '{}' requires the client campus browser session and is not searched by the core",
            source.id
        )));
    }
    Ok(source.id)
}

/// Run an aggregated literature search across the selected free providers in parallel.
/// Provider failures are reported in `reports` and do not fail the whole request; only an
/// unusable HTTP client (TLS setup) returns an error.
type SourceOutcome<'a> = (&'a str, Result<Vec<SearchRecord>, String>, u64);

pub fn search(params: &SearchParams) -> Result<SearchResult, CoreError> {
    let client = reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
        .map_err(|err| CoreError::internal(format!("cannot initialize HTTP client: {err}")))?;

    // Ask for enough rows that de-duplication still leaves `limit` results.
    let rows = (params.limit * 2).clamp(10, MAX_LIMIT);
    let outcomes: Vec<SourceOutcome<'static>> = thread::scope(|scope| {
        let handles: Vec<_> = params
            .sources
            .iter()
            .map(|source| {
                let client = &client;
                let source = *source;
                let query = params.query.as_str();
                scope.spawn(move || {
                    let started = Instant::now();
                    let outcome = fetch_source(client, source, query, rows);
                    let ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
                    (source, outcome, ms)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or(("unknown", Err("provider worker panicked".to_string()), 0))
            })
            .collect()
    });

    let mut per_source: Vec<Vec<SearchRecord>> = Vec::new();
    let mut before_by_source: Vec<(String, usize)> = Vec::new();
    let mut reports: Vec<SourceReport> = Vec::new();
    let mut total_before_dedupe = 0usize;
    for (source, outcome, ms) in outcomes {
        match outcome {
            Ok(found) => {
                let count = found.len();
                total_before_dedupe += count;
                before_by_source.push((source.to_string(), count));
                per_source.push(found);
                reports.push(SourceReport {
                    source: source.to_string(),
                    status: if count == 0 {
                        ReportStatus::Empty
                    } else {
                        ReportStatus::Ok
                    },
                    count,
                    ms,
                    message: None,
                    rate_limited: false,
                    suggestion: None,
                });
            }
            Err(message) => {
                before_by_source.push((source.to_string(), 0));
                let (rate_limited, suggestion) = classify_provider_error(&message);
                reports.push(SourceReport {
                    source: source.to_string(),
                    status: ReportStatus::Error,
                    count: 0,
                    ms,
                    message: Some(sanitize_message(&message)),
                    rate_limited,
                    suggestion: Some(suggestion),
                });
            }
        }
    }

    // Interleave providers by rank so one fast provider cannot fill the whole result page;
    // de-duplication still merges the same paper when it appears from several providers.
    let records = interleave_results(&per_source);
    let (mut results, duplicates_removed, unique_by_source) = dedupe_detailed(records);
    let total_unique = results.len();
    let contributions = params
        .sources
        .iter()
        .map(|source| {
            let before = before_by_source
                .iter()
                .find(|(id, _)| id.as_str() == *source)
                .map(|(_, count)| *count)
                .unwrap_or(0);
            let unique = unique_by_source.get(*source).copied().unwrap_or(0);
            SourceContribution {
                source: (*source).to_string(),
                before_dedupe: before,
                unique,
                merged: before.saturating_sub(unique),
            }
        })
        .collect();
    results.truncate(params.limit);

    Ok(SearchResult {
        query: params.query.clone(),
        results,
        reports,
        total_before_dedupe,
        duplicates_removed,
        contributions,
        total_unique,
    })
}

fn interleave_results(per_source: &[Vec<SearchRecord>]) -> Vec<SearchRecord> {
    let max_len = per_source.iter().map(Vec::len).max().unwrap_or(0);
    let mut records = Vec::new();
    for rank in 0..max_len {
        for group in per_source {
            if let Some(record) = group.get(rank) {
                records.push(record.clone());
            }
        }
    }
    records
}

fn fetch_source(
    client: &reqwest::blocking::Client,
    source: &str,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    match source {
        "crossref" => fetch_crossref(client, query, rows),
        "europepmc" => fetch_europepmc(client, query, rows),
        "arxiv" => fetch_arxiv(client, query, rows),
        "pubmed" => fetch_pubmed(client, query, rows),
        "openalex" => fetch_openalex(client, query, rows),
        "doaj" => fetch_doaj(client, query, rows),
        "semanticscholar" => fetch_semantic_scholar(client, query, rows),
        "google-scholar" => fetch_google_scholar(client, query, rows),
        "google-research" => fetch_google_research(client, query, rows),
        other => Err(format!("source '{other}' is not implemented")),
    }
}

fn sanitize_message(message: &str) -> String {
    let single_line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    single_line.chars().take(300).collect()
}

const OPENALEX_SELECT: &str = "id,title,display_name,authorships,publication_year,\
primary_location,doi,abstract_inverted_index,cited_by_count,open_access,best_oa_location";
const GOOGLE_RESEARCH_INSTITUTION: &str = "institutions.id:I1291425158";

fn fetch_crossref(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("query.bibliographic", query_for_source("crossref", query)),
        ("rows", rows.to_string()),
        ("select", CROSSREF_SELECT.to_string()),
        ("filter", "type:journal-article".to_string()),
    ];
    let value = http_get_json(client, "https://api.crossref.org/works", &params)?;
    parse_crossref_value(value).map_err(|_| "crossref returned an unexpected payload".to_string())
}

fn fetch_europepmc(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("query", query.to_string()),
        ("format", "json".to_string()),
        ("pageSize", rows.to_string()),
        ("resultType", "core".to_string()),
        ("synonym", "true".to_string()),
    ];
    let value = http_get_json(
        client,
        "https://www.ebi.ac.uk/europepmc/webservices/rest/search",
        &params,
    )?;
    parse_europepmc_value(value).map_err(|_| "europepmc returned an unexpected payload".to_string())
}

fn fetch_arxiv(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("search_query", query_for_source("arxiv", query)),
        ("start", "0".to_string()),
        ("max_results", rows.to_string()),
        ("sortBy", "relevance".to_string()),
        ("sortOrder", "descending".to_string()),
    ];
    let body = http_get_text(
        client,
        "https://export.arxiv.org/api/query",
        &params,
        "application/atom+xml",
    )?;
    parse_arxiv(&body).map_err(|_| "arxiv returned an unexpected payload".to_string())
}

fn fetch_pubmed(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let base = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils";
    let esearch_params = vec![
        ("db", "pubmed".to_string()),
        ("tool", "SciArk".to_string()),
        ("email", "sciark@example.invalid".to_string()),
        ("term", query.to_string()),
        ("retmode", "json".to_string()),
        ("retmax", rows.to_string()),
        ("sort", "relevance".to_string()),
    ];
    let esearch = http_get_json(client, &format!("{base}/esearch.fcgi"), &esearch_params)?;
    let ids = parse_pubmed_esearch_ids(&esearch);
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let joined = ids.join(",");
    let summary_params = vec![
        ("db", "pubmed".to_string()),
        ("tool", "SciArk".to_string()),
        ("email", "sciark@example.invalid".to_string()),
        ("id", joined.clone()),
        ("retmode", "json".to_string()),
    ];
    let summary = http_get_json(client, &format!("{base}/esummary.fcgi"), &summary_params)?;
    let fetch_params = vec![
        ("db", "pubmed".to_string()),
        ("tool", "SciArk".to_string()),
        ("email", "sciark@example.invalid".to_string()),
        ("id", joined),
        ("retmode", "xml".to_string()),
    ];
    let abstracts = match http_get_text(
        client,
        &format!("{base}/efetch.fcgi"),
        &fetch_params,
        "application/xml",
    ) {
        Ok(xml) => parse_pubmed_abstracts(&xml),
        Err(_) => HashMap::new(),
    };
    parse_pubmed_summary_value(&summary, &abstracts)
        .map_err(|_| "pubmed returned an unexpected payload".to_string())
}

fn fetch_openalex(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("search", query_for_source("openalex", query)),
        ("per-page", rows.to_string()),
        ("select", OPENALEX_SELECT.to_string()),
    ];
    let value = http_get_json(client, "https://api.openalex.org/works", &params)?;
    parse_openalex_value_with_source(value, "openalex")
        .map_err(|_| "openalex returned an unexpected payload".to_string())
}

fn doaj_search_url(query: &str, rows: usize) -> Result<reqwest::Url, String> {
    let mut url = reqwest::Url::parse("https://doaj.org/api/v3/search/articles/")
        .map_err(|err| format!("cannot build DOAJ URL: {err}"))?;
    url.path_segments_mut()
        .map_err(|_| "cannot build DOAJ URL".to_string())?
        .pop_if_empty()
        .push(&query_for_source("doaj", query));
    url.query_pairs_mut()
        .append_pair("pageSize", &rows.to_string());
    Ok(url)
}

fn fetch_doaj(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let url = doaj_search_url(query, rows)?;
    let value = http_get_json(client, url.as_str(), &[])?;
    parse_doaj_value(value).map_err(|_| "doaj returned an unexpected payload".to_string())
}

fn fetch_semantic_scholar(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("query", query_for_source("semanticscholar", query)),
        ("limit", rows.min(100).to_string()),
        (
            "fields",
            "title,abstract,year,venue,authors,externalIds,openAccessPdf,citationCount,url,isOpenAccess,publicationTypes"
                .to_string(),
        ),
    ];
    let value = match http_get_json(
        client,
        "https://api.semanticscholar.org/graph/v1/paper/search",
        &params,
    ) {
        Ok(value) => value,
        Err(message) if message.contains("429") => {
            return Err(
                "Semantic Scholar 暂限流（HTTP 429）。请稍后重试；其余来源不受影响。".to_string(),
            )
        }
        Err(message) => return Err(message),
    };
    parse_semantic_scholar_value(value)
        .map_err(|_| "semantischolar returned an unexpected payload".to_string())
}

fn fetch_google_scholar(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("q", query_for_source("google-scholar", query)),
        ("hl", "en".to_string()),
        ("num", rows.min(20).to_string()),
        ("as_sdt", "0,5".to_string()),
    ];
    let body = match http_get_text(
        client,
        "https://scholar.google.com/scholar",
        &params,
        "text/html,application/xhtml+xml",
    ) {
        Ok(body) => body,
        Err(message) if message.contains("403") => {
            return Err(
                "Google Scholar 拒绝访问（HTTP 403，可能需要人机验证）。请先在系统浏览器完成验证或稍后重试；其余来源不受影响。"
                    .to_string(),
            )
        }
        Err(message) => return Err(message),
    };
    if google_scholar_challenge(&body) {
        return Err(
            "Google Scholar 要求人机验证。请先在系统浏览器打开 scholar.google.com 完成验证后重试；其余来源不受影响。"
                .to_string(),
        );
    }
    parse_google_scholar(&body)
        .map_err(|_| "google-scholar returned an unexpected payload".to_string())
}

fn fetch_google_research(
    client: &reqwest::blocking::Client,
    query: &str,
    rows: usize,
) -> Result<Vec<SearchRecord>, String> {
    let params = vec![
        ("search", query_for_source("google-research", query)),
        ("per-page", rows.to_string()),
        ("select", OPENALEX_SELECT.to_string()),
        ("filter", GOOGLE_RESEARCH_INSTITUTION.to_string()),
    ];
    let value = http_get_json(client, "https://api.openalex.org/works", &params)?;
    parse_openalex_value_with_source(value, "google-research")
        .map_err(|_| "google-research returned an unexpected payload".to_string())
}

fn http_get_json(
    client: &reqwest::blocking::Client,
    url: &str,
    query: &[(&str, String)],
) -> Result<Value, String> {
    let body = http_get_text(client, url, query, "application/json")?;
    serde_json::from_str(&body).map_err(|_| "response was not valid JSON".to_string())
}

fn http_get_text(
    client: &reqwest::blocking::Client,
    url: &str,
    query: &[(&str, String)],
    accept: &str,
) -> Result<String, String> {
    let response = client
        .get(url)
        .query(query)
        .header(reqwest::header::ACCEPT, accept)
        .header(
            reqwest::header::ACCEPT_LANGUAGE,
            "en-US,en;q=0.9,zh-CN;q=0.8",
        )
        .send()
        .map_err(|err| format!("request failed: {err}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(if status.as_u16() == 429 {
            "HTTP 429 Too Many Requests".to_string()
        } else {
            format!("HTTP {status}")
        });
    }
    response
        .text()
        .map_err(|err| format!("cannot read response: {err}"))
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
    best_oa_location: Option<OpenAlexLocation>,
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
    parse_openalex_value_with_source(value, "openalex")
}

fn parse_openalex_value_with_source(
    value: Value,
    source: &str,
) -> Result<Vec<SearchRecord>, CoreError> {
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
                .filter(|url| !url.trim().is_empty())
                .or_else(|| {
                    work.best_oa_location
                        .as_ref()
                        .and_then(|location| location.landing_page_url.clone())
                        .filter(|url| !url.trim().is_empty())
                });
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
                source: source.to_string(),
            })
        })
        .collect())
}

/// Parse a Google Research response (OpenAlex filtered by Google's institution id).
pub fn parse_google_research(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(|err| {
        CoreError::internal(format!("google-research response is not valid JSON: {err}"))
    })?;
    parse_openalex_value_with_source(value, "google-research")
}

// ---------------------------------------------------------------------------
// Additional free providers: Europe PMC, arXiv, PubMed, DOAJ, Semantic Scholar,
// Google Scholar. All parsers are pure so network-free tests can cover them.
// ---------------------------------------------------------------------------

const QUERY_STOPWORDS: &[&str] = &[
    "and", "or", "not", "the", "of", "in", "on", "for", "with", "a", "an", "to", "by", "from",
    "as", "is", "are",
];

/// Reduce database boolean syntax to provider-friendly query terms, mirroring the legacy
/// `queryForSource` rules (keeps the raw wording when nothing usable remains).
pub fn query_for_source(source: &str, query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let cleaned = trimmed.replace(
        [
            '[', ']', '(', ')', '{', '}', '"', '\'', '“', '”', '*', '?', '+', '~', '^',
        ],
        " ",
    );
    let mut terms: Vec<String> = Vec::new();
    for raw in cleaned.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | '|' | '/')) {
        let term = raw
            .trim_matches(|ch: char| matches!(ch, '-' | '–' | '—' | ':'))
            .trim();
        if term.ends_with('=') || term.chars().count() < 2 || term.contains("://") {
            continue;
        }
        if QUERY_STOPWORDS
            .iter()
            .any(|word| term.eq_ignore_ascii_case(word))
        {
            continue;
        }
        if !terms
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(term))
        {
            terms.push(term.to_string());
        }
    }
    if terms.is_empty() {
        return trimmed.chars().take(200).collect();
    }
    match source {
        "arxiv" => terms
            .iter()
            .take(8)
            .map(|term| {
                if term.chars().any(char::is_whitespace) {
                    format!("all:\"{term}\"")
                } else {
                    format!("all:{term}")
                }
            })
            .collect::<Vec<_>>()
            .join(" AND "),
        "doaj" => terms
            .iter()
            .take(8)
            .map(|term| term.replace(['"', '\''], ""))
            .collect::<Vec<_>>()
            .join(" AND "),
        _ => terms.iter().take(10).cloned().collect::<Vec<_>>().join(" "),
    }
}

fn json_str<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn json_array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn pointer_array<'a>(value: &'a Value, pointer: &str) -> &'a [Value] {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn parse_year_value(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number.as_i64().filter(|year| (1000..=2999).contains(year)),
        Some(Value::String(text)) => parse_year_str(text),
        _ => None,
    }
}

fn parse_year_str(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    for index in 0..=bytes.len() - 4 {
        let slice = &bytes[index..index + 4];
        if slice.iter().all(u8::is_ascii_digit) {
            let Ok(text) = std::str::from_utf8(slice) else {
                continue;
            };
            if let Ok(year) = text.parse::<i64>() {
                if (1000..=2999).contains(&year) {
                    return Some(year);
                }
            }
        }
    }
    None
}

/// Locate the first opening tag (not closing/comment/self-closing) and return
/// `(open_start, content_start)` relative to `source`.
fn find_open_tag(source: &str, tag: &str) -> Option<(usize, usize)> {
    let mut search = 0usize;
    while let Some(relative) = source[search..].find('<') {
        let start = search + relative;
        let after_lt = &source[start + 1..];
        if after_lt.starts_with('/') || after_lt.starts_with('!') || after_lt.starts_with('?') {
            search = start + 1;
            continue;
        }
        let tag_bytes = tag.as_bytes();
        let after_bytes = after_lt.as_bytes();
        if after_bytes.len() >= tag_bytes.len()
            && after_bytes[..tag_bytes.len()].eq_ignore_ascii_case(tag_bytes)
        {
            let delimiter = after_lt[tag_bytes.len()..].chars().next();
            if matches!(
                delimiter,
                Some(' ') | Some('\t') | Some('\n') | Some('\r') | Some('>') | Some('/')
            ) {
                let gt_relative = after_lt.find('>')?;
                let gt = start + 1 + gt_relative;
                let self_closing = source[start..gt].trim_end().ends_with('/');
                if !self_closing {
                    return Some((start, gt + 1));
                }
                search = gt + 1;
                continue;
            }
        }
        search = start + 1;
    }
    None
}

fn find_tag_block<'a>(source: &'a str, tag: &str) -> Option<&'a str> {
    let (_, content_start) = find_open_tag(source, tag)?;
    let rest = &source[content_start..];
    let lower_rest = rest.to_ascii_lowercase();
    let close_marker = format!("</{tag}").to_ascii_lowercase();
    let close_relative = lower_rest.find(&close_marker)?;
    Some(&rest[..close_relative])
}

fn collect_tag_blocks<'a>(mut source: &'a str, tag: &str) -> Vec<&'a str> {
    let mut blocks = Vec::new();
    let close_marker = format!("</{tag}").to_ascii_lowercase();
    while let Some((_, content_start)) = find_open_tag(source, tag) {
        let rest = &source[content_start..];
        let lower_rest = rest.to_ascii_lowercase();
        let Some(close_relative) = lower_rest.find(&close_marker) else {
            break;
        };
        blocks.push(&rest[..close_relative]);
        let after = &rest[close_relative..];
        let Some(gt_relative) = after.find('>') else {
            break;
        };
        source = &after[gt_relative + 1..];
    }
    blocks
}

fn find_html_tag_with_class<'a>(source: &'a str, tag: &str, class: &str) -> Option<&'a str> {
    let mut cursor = 0usize;
    while cursor < source.len() {
        let (open_relative, content_relative) = find_open_tag(&source[cursor..], tag)?;
        let open_start = cursor + open_relative;
        let content_start = cursor + content_relative;
        let gt = content_start.saturating_sub(1);
        let open_tag = source[open_start..=gt].to_ascii_lowercase();
        let class = class.to_ascii_lowercase();
        let matches_class = open_tag.contains(&format!("class=\"{class}"))
            || open_tag.contains(&format!("class='{class}"));
        if matches_class {
            let rest = &source[content_start..];
            let lower_rest = rest.to_ascii_lowercase();
            let close_marker = format!("</{tag}").to_ascii_lowercase();
            let close_relative = lower_rest.find(&close_marker)?;
            return Some(&rest[..close_relative]);
        }
        cursor = content_start;
    }
    None
}

fn remove_tag_blocks(source: &str, tag: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    loop {
        let lower = rest.to_ascii_lowercase();
        let open_marker = format!("<{tag}");
        let Some(open_relative) = lower.find(&open_marker) else {
            out.push_str(rest);
            break;
        };
        let after_name = &rest[open_relative + open_marker.len()..];
        if !matches!(
            after_name.chars().next(),
            Some(' ') | Some('>') | Some('\t') | Some('\n') | Some('\r')
        ) {
            out.push_str(&rest[..open_relative + 1]);
            rest = &rest[open_relative + 1..];
            continue;
        }
        out.push_str(&rest[..open_relative]);
        let Some((_, content_start)) = find_open_tag(&rest[open_relative..], tag) else {
            rest = &rest[open_relative + 1..];
            continue;
        };
        let content_start = open_relative + content_start;
        let after_open = &rest[content_start..];
        let lower_after = after_open.to_ascii_lowercase();
        let close_marker = format!("</{tag}");
        let Some(close_relative) = lower_after.find(&close_marker) else {
            break;
        };
        let close_start = content_start + close_relative;
        let Some(gt_relative) = rest[close_start..].find('>') else {
            break;
        };
        rest = &rest[close_start + gt_relative + 1..];
    }
    out
}

fn extract_href(fragment: &str) -> Option<String> {
    let lower = fragment.to_ascii_lowercase();
    let mut search = 0usize;
    while let Some(relative) = lower[search..].find("href") {
        let index = search + relative;
        let before_ok = index == 0 || !lower.as_bytes()[index - 1].is_ascii_alphanumeric();
        if !before_ok {
            search = index + 4;
            continue;
        }
        let after = fragment[index + 4..].trim_start();
        if let Some(rest) = after.strip_prefix('=') {
            let rest = rest.trim_start();
            if let Some(quote) = rest.chars().next().filter(|ch| *ch == '"' || *ch == '\'') {
                let value = &rest[1..];
                if let Some(end) = value.find(quote) {
                    return Some(decode_entities(&value[..end]));
                }
            }
        }
        search = index + 4;
    }
    None
}

fn xml_plain(raw: &str) -> String {
    let cdata_removed = raw.replace("<![CDATA[", "").replace("]]>", "");
    collapse_whitespace(&strip_markup(&cdata_removed))
}

fn cleaned_nonempty(raw: &Value, key: &str) -> Option<String> {
    let text = xml_plain(json_str(raw, key));
    (!text.is_empty()).then_some(text)
}

/// Parse a Europe PMC REST `search` JSON response body.
pub fn parse_europepmc(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(|err| {
        CoreError::internal(format!("europepmc response is not valid JSON: {err}"))
    })?;
    parse_europepmc_value(value)
}

fn parse_europepmc_value(value: Value) -> Result<Vec<SearchRecord>, CoreError> {
    let items = pointer_array(&value, "/resultList/result").to_vec();
    Ok(items
        .into_iter()
        .filter_map(|item| {
            let title = cleaned_nonempty(&item, "title")?;
            let id = json_str(&item, "id");
            let source_db = json_str(&item, "source");
            let pmcid = json_str(&item, "pmcid");
            let year = parse_year_str(json_str(&item, "pubYear"));
            let venue = collapse_whitespace(&strip_markup(json_str(&item, "journalTitle")));
            let doi = normalize_doi(json_str(&item, "doi"));
            let mut authors: Vec<String> = pointer_array(&item, "/authorList/author")
                .iter()
                .filter_map(|author| {
                    let name = collapse_whitespace(&strip_markup(json_str(author, "fullName")));
                    (!name.is_empty()).then_some(name)
                })
                .collect();
            if authors.is_empty() {
                let fallback = json_str(&item, "authorString");
                authors = fallback
                    .split(',')
                    .map(|name| collapse_whitespace(&strip_markup(name)))
                    .filter(|name| !name.is_empty())
                    .collect();
            }
            let url = if !pmcid.trim().is_empty() {
                let normalized = pmcid
                    .trim()
                    .trim_start_matches("PMC")
                    .trim_start_matches("pmc");
                format!("https://europepmc.org/article/PMC/{normalized}")
            } else if !id.trim().is_empty() {
                let database = if source_db.trim().is_empty() {
                    "MED"
                } else {
                    source_db.trim()
                };
                format!("https://europepmc.org/article/{database}/{id}")
            } else {
                String::new()
            };
            Some(SearchRecord {
                title,
                authors,
                year,
                venue,
                doi,
                abstract_text: clean_abstract(json_str(&item, "abstractText")),
                url: (!url.is_empty()).then_some(url),
                source: "europepmc".to_string(),
            })
        })
        .collect())
}

/// Parse an arXiv Atom API response body.
pub fn parse_arxiv(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    if !body.contains("<feed") && !body.contains("<entry") {
        return Err(CoreError::internal("arxiv response is not an Atom feed"));
    }
    Ok(collect_tag_blocks(body, "entry")
        .into_iter()
        .filter_map(|entry| {
            let title = find_tag_block(entry, "title").map(xml_plain)?;
            if title.is_empty() {
                return None;
            }
            let authors = collect_tag_blocks(entry, "author")
                .into_iter()
                .filter_map(|author| find_tag_block(author, "name").map(xml_plain))
                .filter(|name| !name.is_empty())
                .collect();
            let id = find_tag_block(entry, "id")
                .map(xml_plain)
                .unwrap_or_default();
            let published = find_tag_block(entry, "published")
                .map(xml_plain)
                .unwrap_or_default();
            let year = parse_year_str(&published);
            let journal_ref = find_tag_block(entry, "arxiv:journal_ref")
                .map(xml_plain)
                .unwrap_or_default();
            let venue = if journal_ref.is_empty() {
                "arXiv".to_string()
            } else {
                journal_ref
            };
            let doi = find_tag_block(entry, "arxiv:doi")
                .map(xml_plain)
                .and_then(|value| normalize_doi(&value));
            let abstract_text = find_tag_block(entry, "summary")
                .map(xml_plain)
                .unwrap_or_default();
            Some(SearchRecord {
                title,
                authors,
                year,
                venue,
                doi,
                abstract_text,
                url: (!id.is_empty()).then_some(id),
                source: "arxiv".to_string(),
            })
        })
        .collect())
}

/// IDs from an NCBI esearch JSON response.
pub fn parse_pubmed_esearch_ids(value: &Value) -> Vec<String> {
    pointer_array(value, "/esearchresult/idlist")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// PMID → abstract text extracted from an NCBI efetch XML response.
pub fn parse_pubmed_abstracts(xml: &str) -> HashMap<String, String> {
    let mut abstracts = HashMap::new();
    for article in collect_tag_blocks(xml, "PubmedArticle") {
        let Some(pmid) = find_tag_block(article, "PMID").map(xml_plain) else {
            continue;
        };
        let parts: Vec<String> = collect_tag_blocks(article, "AbstractText")
            .into_iter()
            .map(xml_plain)
            .filter(|part| !part.is_empty())
            .collect();
        if !parts.is_empty() {
            abstracts.insert(pmid, clean_abstract(&parts.join(" ")));
        }
    }
    abstracts
}

fn parse_pubmed_summary_value(
    value: &Value,
    abstracts: &HashMap<String, String>,
) -> Result<Vec<SearchRecord>, CoreError> {
    let result = value
        .get("result")
        .ok_or_else(|| CoreError::internal("pubmed summary response has no result object"))?;
    let ids: Vec<String> = result
        .get("uids")
        .and_then(Value::as_array)
        .map(|uids| {
            uids.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut records = Vec::new();
    for id in ids {
        let Some(item) = result.get(id.as_str()) else {
            continue;
        };
        let title = collapse_whitespace(&strip_markup(json_str(item, "title")));
        if title.is_empty() {
            continue;
        }
        let authors: Vec<String> = json_array(item, "authors")
            .iter()
            .filter_map(|author| {
                let name = collapse_whitespace(json_str(author, "name"));
                (!name.is_empty()).then_some(name)
            })
            .collect();
        let year = parse_year_str(json_str(item, "pubdate"));
        let venue = collapse_whitespace(&strip_markup(json_str(item, "source")));
        let article_ids = json_array(item, "articleids");
        let value_of = |kind: &str| -> Option<&str> {
            article_ids
                .iter()
                .find(|entry| json_str(entry, "idtype") == kind)
                .map(|entry| json_str(entry, "value"))
                .filter(|value| !value.trim().is_empty())
        };
        let doi = value_of("doi").and_then(normalize_doi);
        records.push(SearchRecord {
            title,
            authors,
            year,
            venue,
            doi,
            abstract_text: abstracts.get(&id).cloned().unwrap_or_default(),
            url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{id}/")),
            source: "pubmed".to_string(),
        });
    }
    Ok(records)
}

/// Parse a DOAJ article search response body.
pub fn parse_doaj(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|err| CoreError::internal(format!("doaj response is not valid JSON: {err}")))?;
    parse_doaj_value(value)
}

fn parse_doaj_value(value: Value) -> Result<Vec<SearchRecord>, CoreError> {
    let results = json_array(&value, "results").to_vec();
    Ok(results
        .into_iter()
        .filter_map(|item| {
            let bib = item.get("bibjson").unwrap_or(&Value::Null);
            let title = collapse_whitespace(&strip_markup(json_str(bib, "title")));
            if title.is_empty() {
                return None;
            }
            let authors: Vec<String> = json_array(bib, "author")
                .iter()
                .filter_map(|author| {
                    let name = collapse_whitespace(json_str(author, "name"));
                    (!name.is_empty()).then_some(name)
                })
                .collect();
            let year = parse_year_value(bib.get("year"));
            let venue = bib
                .get("journal")
                .map(|journal| collapse_whitespace(&strip_markup(json_str(journal, "title"))))
                .unwrap_or_default();
            let doi = json_array(bib, "identifier")
                .iter()
                .find(|identifier| json_str(identifier, "type").eq_ignore_ascii_case("doi"))
                .and_then(|identifier| normalize_doi(json_str(identifier, "id")));
            let links = json_array(bib, "link");
            let url = links
                .iter()
                .find(|link| json_str(link, "type").eq_ignore_ascii_case("fulltext"))
                .or_else(|| links.first())
                .map(|link| json_str(link, "url").trim())
                .filter(|url| !url.is_empty())
                .map(str::to_string);
            Some(SearchRecord {
                title,
                authors,
                year,
                venue,
                doi,
                abstract_text: clean_abstract(json_str(bib, "abstract")),
                url,
                source: "doaj".to_string(),
            })
        })
        .collect())
}

/// Parse a Semantic Scholar Graph API paper search response body.
pub fn parse_semantic_scholar(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(|err| {
        CoreError::internal(format!("semanticscholar response is not valid JSON: {err}"))
    })?;
    parse_semantic_scholar_value(value)
}

fn parse_semantic_scholar_value(value: Value) -> Result<Vec<SearchRecord>, CoreError> {
    let data = json_array(&value, "data").to_vec();
    Ok(data
        .into_iter()
        .filter_map(|item| {
            let title = collapse_whitespace(&strip_markup(json_str(&item, "title")));
            if title.is_empty() {
                return None;
            }
            let authors: Vec<String> = json_array(&item, "authors")
                .iter()
                .filter_map(|author| {
                    let name = collapse_whitespace(json_str(author, "name"));
                    (!name.is_empty()).then_some(name)
                })
                .collect();
            let year = parse_year_value(item.get("year"));
            let venue = collapse_whitespace(json_str(&item, "venue"));
            let doi = item
                .get("externalIds")
                .and_then(|ids| ids.get("DOI"))
                .and_then(Value::as_str)
                .and_then(normalize_doi);
            let url = {
                let direct = json_str(&item, "url").trim();
                if !direct.is_empty() {
                    Some(direct.to_string())
                } else {
                    let paper_id = json_str(&item, "paperId").trim();
                    (!paper_id.is_empty())
                        .then(|| format!("https://www.semanticscholar.org/paper/{paper_id}"))
                }
            };
            Some(SearchRecord {
                title,
                authors,
                year,
                venue,
                doi,
                abstract_text: clean_abstract(json_str(&item, "abstract")),
                url,
                source: "semanticscholar".to_string(),
            })
        })
        .collect())
}

/// True when Google Scholar returned an anti-bot / verification page.
pub fn google_scholar_challenge(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    [
        "unusual traffic",
        "gs_captcha",
        "solving the challenge",
        "/sorry/index",
        "verify you are human",
        "人机验证",
        "请输入验证码",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Parse a Google Scholar public result HTML page (best-effort DOM heuristic; never fabricates
/// records when the page has no result blocks).
pub fn parse_google_scholar(body: &str) -> Result<Vec<SearchRecord>, CoreError> {
    if body.trim().is_empty() {
        return Err(CoreError::internal("google-scholar response is empty"));
    }
    if google_scholar_challenge(body) {
        return Ok(Vec::new());
    }
    let lower = body.to_ascii_lowercase();
    let marker = "<div class=\"gs_ri";
    let mut positions = Vec::new();
    let mut search = 0usize;
    while let Some(relative) = lower[search..].find(marker) {
        let position = search + relative;
        positions.push(position);
        search = position + marker.len();
    }
    let mut records = Vec::new();
    for (index, start) in positions.iter().enumerate() {
        let end = positions.get(index + 1).copied().unwrap_or(body.len());
        let block = &body[*start..end];
        let Some(title_block) = find_html_tag_with_class(block, "h3", "gs_rt") else {
            continue;
        };
        let link = extract_href(title_block).unwrap_or_default();
        let title_html = remove_tag_blocks(title_block, "span");
        let title = collapse_whitespace(&strip_markup(&title_html));
        if title.is_empty() {
            continue;
        }
        let meta_text = find_html_tag_with_class(block, "div", "gs_a")
            .map(|fragment| collapse_whitespace(&strip_markup(fragment)))
            .unwrap_or_default();
        let snippet = find_html_tag_with_class(block, "div", "gs_rs")
            .map(|fragment| collapse_whitespace(&strip_markup(fragment)))
            .unwrap_or_default();
        let year = parse_year_str(&meta_text);
        let mut parts = meta_text.split(" - ");
        let author_part = parts.next().unwrap_or("");
        let venue_part = parts.next().unwrap_or("");
        let authors: Vec<String> = author_part
            .split(',')
            .map(|name| collapse_whitespace(name.trim().trim_matches('…').trim_matches('·').trim()))
            .filter(|name| !name.is_empty() && !name.chars().all(|ch| ch.is_ascii_digit()))
            .collect();
        let venue = venue_part
            .split(',')
            .next()
            .map(collapse_whitespace)
            .unwrap_or_default();
        let url = if link.starts_with('/') {
            format!("https://scholar.google.com{link}")
        } else if link.starts_with("http://") || link.starts_with("https://") {
            link
        } else {
            String::new()
        };
        records.push(SearchRecord {
            title,
            authors,
            year,
            venue,
            doi: None,
            abstract_text: clean_abstract(&snippet),
            url: (!url.is_empty()).then_some(url),
            source: "google-scholar".to_string(),
        });
    }
    Ok(records)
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
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(position) = rest.find('&') {
        output.push_str(&rest[..position]);
        let tail = &rest[position..];
        if let Some(semicolon) = tail.find(';') {
            let entity = &tail[1..semicolon];
            let replacement = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(character) = replacement {
                output.push(character);
                rest = &tail[semicolon + 1..];
                continue;
            }
        }
        output.push('&');
        rest = &tail[1..];
    }
    output.push_str(rest);
    output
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
///
/// Returns the surviving records, the number of records merged into existing entries,
/// and a per-source count of surviving unique records.
pub fn dedupe_detailed(
    records: Vec<SearchRecord>,
) -> (Vec<SearchRecord>, usize, BTreeMap<String, usize>) {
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
    let mut unique_by_source: BTreeMap<String, usize> = BTreeMap::new();
    for record in &merged {
        *unique_by_source.entry(record.source.clone()).or_insert(0) += 1;
    }
    (merged, duplicates, unique_by_source)
}

/// Thin wrapper over [`dedupe_detailed`] for callers that only need the records and count.
pub fn dedupe(records: Vec<SearchRecord>) -> (Vec<SearchRecord>, usize) {
    let (merged, duplicates, _) = dedupe_detailed(records);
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
        // Campus channels require the client browser session.
        assert!(parse_search_params(&json!({"query":"ab","sources":["campus-cnki"]})).is_err());
        let params = parse_search_params(&json!({"query":" graph neural networks "})).expect("ok");
        assert_eq!(params.query, "graph neural networks");
        assert_eq!(params.sources, DEFAULT_SOURCES.to_vec());
        assert_eq!(params.limit, DEFAULT_LIMIT);
    }

    #[test]
    fn source_catalogue_enables_all_free_providers() {
        let catalogue = sources();
        let enabled: Vec<_> = catalogue
            .sources
            .iter()
            .filter(|source| source.enabled)
            .map(|source| source.id.as_str())
            .collect();
        assert_eq!(enabled, IMPLEMENTED_SOURCES.to_vec());
        assert_eq!(enabled.len(), 9);
        let campus = catalogue
            .sources
            .iter()
            .find(|source| source.id == "campus-cnki")
            .expect("campus source");
        assert!(campus.campus && !campus.enabled);
        assert!(campus.reason.is_some());
    }

    #[test]
    fn query_cleaning_matches_provider_rules() {
        assert_eq!(
            query_for_source("arxiv", "graph neural networks"),
            "all:graph AND all:neural AND all:networks"
        );
        assert_eq!(
            query_for_source("doaj", "graph neural networks"),
            "graph AND neural AND networks"
        );
        assert_eq!(
            query_for_source("openalex", "SU=(graph neural networks) AND the"),
            "graph neural networks"
        );
        assert_eq!(query_for_source("google-scholar", "  "), "");
    }

    #[test]
    fn doaj_search_url_has_no_double_slash_and_encodes_query() {
        let url = doaj_search_url("microplastics sedimentation", 10).expect("doaj url");
        let path = url.path();
        assert!(path.starts_with("/api/v3/search/articles/microplastics%20AND%20sedimentation"));
        assert!(!path.contains("//"), "unexpected double slash: {path}");
        assert!(url.query().unwrap_or("").contains("pageSize=10"));
    }

    #[test]
    fn xml_tag_helpers_tolerate_unicode_after_left_angle() {
        let text = "<feed><title>Über <ö study</title><entry><title>Result</title></entry></feed>";
        let title = find_tag_block(text, "title").expect("title block");
        assert_eq!(title, "Über <ö study");
        let entries = collect_tag_blocks(text, "entry");
        assert_eq!(entries.len(), 1);
        assert!(find_tag_block(entries[0], "title").is_some());
    }

    #[test]
    fn arxiv_atom_entries_are_parsed() {
        let body = r#"<feed xmlns="http://www.w3.org/2005/Atom">
          <title>query feed</title>
          <entry>
            <title>Hydrothermal &amp; vent ecology</title>
            <id>http://arxiv.org/abs/2401.00001v1</id>
            <published>2024-01-02T00:00:00Z</published>
            <summary>Vents host life.</summary>
            <author><name>Ada Lovelace</name></author>
            <author><name>Alan Turing</name></author>
            <arxiv:doi>10.1000/ABC</arxiv:doi>
            <arxiv:journal_ref>Deep Sea Letters</arxiv:journal_ref>
          </entry>
        </feed>"#;
        let records = parse_arxiv(body).expect("valid atom");
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record.title, "Hydrothermal & vent ecology");
        assert_eq!(record.authors, vec!["Ada Lovelace", "Alan Turing"]);
        assert_eq!(record.year, Some(2024));
        assert_eq!(record.venue, "Deep Sea Letters");
        assert_eq!(record.doi.as_deref(), Some("10.1000/abc"));
        assert_eq!(record.abstract_text, "Vents host life.");
        assert_eq!(
            record.url.as_deref(),
            Some("http://arxiv.org/abs/2401.00001v1")
        );
        assert_eq!(record.source, "arxiv");
    }

    #[test]
    fn europepmc_doaj_and_semantic_scholar_json_are_parsed() {
        let europepmc = r#"{"resultList":{"result":[{
          "id":"123","source":"MED","pmcid":"PMC999","doi":"10.1000/abc",
          "title":"Hydrothermal vent ecology","pubYear":"2024",
          "authorList":{"author":[{"fullName":"Ada Lovelace"}]},
          "journalTitle":"Deep Sea Letters","abstractText":"Vents host life."
        }]}}"#;
        let records = parse_europepmc(europepmc).expect("europepmc");
        assert_eq!(records[0].title, "Hydrothermal vent ecology");
        assert_eq!(records[0].authors, vec!["Ada Lovelace"]);
        assert_eq!(records[0].year, Some(2024));
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/abc"));
        assert_eq!(
            records[0].url.as_deref(),
            Some("https://europepmc.org/article/PMC/999")
        );
        assert_eq!(records[0].source, "europepmc");

        let doaj = r#"{"results":[{"id":"d1","bibjson":{
          "title":"Open vent study","author":[{"name":"Ada Lovelace"}],
          "year":"2023","journal":{"title":"Open Letters"},
          "identifier":[{"type":"doi","id":"10.1000/OPEN"}],
          "abstract":"Open abstract.",
          "link":[{"type":"fulltext","url":"https://example.org/open"}]}}]}"#;
        let records = parse_doaj(doaj).expect("doaj");
        assert_eq!(records[0].title, "Open vent study");
        assert_eq!(records[0].venue, "Open Letters");
        assert_eq!(records[0].year, Some(2023));
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/open"));
        assert_eq!(records[0].url.as_deref(), Some("https://example.org/open"));
        assert_eq!(records[0].source, "doaj");

        let s2 = r#"{"data":[{
          "title":"Graph paper","abstract":"Abstract text.","year":2022,
          "venue":"NeurIPS","authors":[{"name":"Ada Lovelace"}],
          "externalIds":{"DOI":"10.1000/S2"},"url":"https://semanticscholar.org/paper/x",
          "paperId":"x"}]}"#;
        let records = parse_semantic_scholar(s2).expect("semantic scholar");
        assert_eq!(records[0].title, "Graph paper");
        assert_eq!(records[0].authors, vec!["Ada Lovelace"]);
        assert_eq!(records[0].year, Some(2022));
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/s2"));
        assert_eq!(records[0].source, "semanticscholar");
    }

    #[test]
    fn pubmed_esearch_summary_and_abstracts_are_parsed() {
        let esearch = json!({"esearchresult":{"idlist":["111","222"]}});
        assert_eq!(parse_pubmed_esearch_ids(&esearch), vec!["111", "222"]);
        let xml = r#"<PubmedArticleSet><PubmedArticle>
          <MedlineCitation><PMID>111</PMID></MedlineCitation>
          <Abstract><AbstractText>First part. </AbstractText><AbstractText>Second part.</AbstractText></Abstract>
        </PubmedArticle></PubmedArticleSet>"#;
        let abstracts = parse_pubmed_abstracts(xml);
        assert_eq!(abstracts["111"], "First part. Second part.");
        let summary = json!({"result":{"uids":["111"],"111":{
          "title":"Vent ecology","authors":[{"name":"Lovelace A"}],
          "pubdate":"2024 Mar","source":"J Test",
          "articleids":[{"idtype":"doi","value":"10.1000/PUB"}]
        }}});
        let records = parse_pubmed_summary_value(&summary, &abstracts).expect("summary");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].title, "Vent ecology");
        assert_eq!(records[0].year, Some(2024));
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/pub"));
        assert_eq!(records[0].abstract_text, "First part. Second part.");
        assert_eq!(records[0].source, "pubmed");
    }

    #[test]
    fn google_scholar_and_google_research_are_parsed() {
        let html = r#"<html><body>
          <div class="gs_ri">
            <h3 class="gs_rt"><span>[PDF]</span> <a href="https://example.org/paper.pdf">A great paper</a></h3>
            <div class="gs_a">A Lovelace, A Turing - Deep Sea Letters, 2024 - example.org</div>
            <div class="gs_rs">Vents host life and more.</div>
          </div>
        </body></html>"#;
        let records = parse_google_scholar(html).expect("scholar");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].title, "A great paper");
        assert_eq!(records[0].authors, vec!["A Lovelace", "A Turing"]);
        assert_eq!(records[0].venue, "Deep Sea Letters");
        assert_eq!(records[0].year, Some(2024));
        assert_eq!(
            records[0].url.as_deref(),
            Some("https://example.org/paper.pdf")
        );
        assert_eq!(records[0].source, "google-scholar");
        assert!(google_scholar_challenge(
            "<html>Our systems have detected unusual traffic</html>"
        ));

        let research = r#"{"results":[{
          "title":"Research paper","display_name":"Research paper","publication_year":2021,
          "authorships":[{"author":{"display_name":"Ada Lovelace"}}],
          "primary_location":{"landing_page_url":"https://example.org/r","source":{"display_name":"Nature"}},
          "doi":"https://doi.org/10.1000/GR","abstract_inverted_index":{"Hi":[0]}
        }]}"#;
        let records = parse_google_research(research).expect("google research");
        assert_eq!(records[0].source, "google-research");
        assert_eq!(records[0].title, "Research paper");
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/gr"));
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
    fn interleave_balances_providers_before_truncation() {
        let record = |title: &str, source: &str| SearchRecord {
            title: title.into(),
            source: source.into(),
            ..SearchRecord::default()
        };
        let groups = vec![
            vec![
                record("A1", "crossref"),
                record("A2", "crossref"),
                record("A3", "crossref"),
            ],
            vec![record("B1", "arxiv"), record("B2", "arxiv")],
            vec![record("C1", "openalex")],
        ];
        let titles: Vec<_> = interleave_results(&groups)
            .into_iter()
            .map(|record| record.title)
            .collect();
        assert_eq!(titles, vec!["A1", "B1", "C1", "A2", "B2", "A3"]);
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

    #[test]
    fn classify_provider_error_distinguishes_rate_limit_timeout_and_generic() {
        let (rate_limited, hint) = classify_provider_error("HTTP 429 Too Many Requests");
        assert!(rate_limited);
        assert_eq!(hint, "该来源触发限流，请稍后重试或减少同时查询的来源数量。");
        for message in [
            "rate limit exceeded",
            "Too Many Requests",
            "Semantic Scholar 暂限流（HTTP 429）",
            "请求被限流",
        ] {
            assert!(classify_provider_error(message).0, "{message}");
        }
        for message in [
            "request failed: operation timed out",
            "network error",
            "connection reset by peer",
            "error sending request: dns failure",
            "读取超时",
        ] {
            let (rate_limited, hint) = classify_provider_error(message);
            assert!(!rate_limited, "{message}");
            assert_eq!(hint, "检查网络连接或稍后重试；其他来源不受影响。");
        }
        for message in [
            "HTTP 500",
            "response was not valid JSON",
            "unexpected payload",
        ] {
            let (rate_limited, hint) = classify_provider_error(message);
            assert!(!rate_limited, "{message}");
            assert_eq!(hint, "该来源暂时不可用，可稍后重试或换用其他来源。");
        }
        let (_, timeout_hint) = classify_provider_error("timeout");
        assert_eq!(timeout_hint, "检查网络连接或稍后重试；其他来源不受影响。");
        let (_, generic_hint) = classify_provider_error("HTTP 503");
        assert_eq!(generic_hint, "该来源暂时不可用，可稍后重试或换用其他来源。");
    }

    #[test]
    fn provider_error_reports_include_rate_limit_and_suggestion() {
        let record = |title: &str, source: &str| SearchRecord {
            title: title.into(),
            source: source.into(),
            ..SearchRecord::default()
        };
        let before = vec![
            SearchRecord {
                title: "Shared paper".into(),
                doi: Some("10.1/shared".into()),
                source: "crossref".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "Shared paper".into(),
                doi: Some("10.1/shared".into()),
                source: "openalex".into(),
                ..SearchRecord::default()
            },
            record("Crossref unique", "crossref"),
        ];
        let (deduped, duplicates, unique_by_source) = dedupe_detailed(before);
        assert_eq!(duplicates, 1);
        assert_eq!(deduped.len(), 2);
        assert_eq!(unique_by_source.get("crossref"), Some(&2));
        assert_eq!(unique_by_source.get("openalex"), None);

        let ok_report = SourceReport {
            source: "crossref".into(),
            status: ReportStatus::Ok,
            count: 2,
            ms: 12,
            message: None,
            rate_limited: false,
            suggestion: None,
        };
        let value = serde_json::to_value(ok_report).expect("serialize report");
        assert_eq!(value["rateLimited"], false);
        assert!(value.get("suggestion").is_none());
        assert!(value.get("source").is_some());

        let empty_report = SourceReport {
            source: "arxiv".into(),
            status: ReportStatus::Empty,
            count: 0,
            ms: 5,
            message: None,
            rate_limited: false,
            suggestion: None,
        };
        let value = serde_json::to_value(empty_report).expect("serialize report");
        assert_eq!(value["status"], "empty");
        assert_eq!(value["rateLimited"], false);

        let error_report = SourceReport {
            source: "semanticscholar".into(),
            status: ReportStatus::Error,
            count: 0,
            ms: 9,
            message: Some("HTTP 429 Too Many Requests".into()),
            rate_limited: classify_provider_error("HTTP 429").0,
            suggestion: Some(classify_provider_error("HTTP 429").1),
        };
        let value = serde_json::to_value(error_report).expect("serialize report");
        assert_eq!(value["status"], "error");
        assert_eq!(value["rateLimited"], true);
        assert_eq!(
            value["suggestion"],
            "该来源触发限流，请稍后重试或减少同时查询的来源数量。"
        );
    }

    #[test]
    fn dedupe_detailed_counts_unique_per_source_and_keeps_dedupe_identical() {
        let records = vec![
            SearchRecord {
                title: "Alpha".into(),
                doi: Some("10.1/a".into()),
                source: "crossref".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "Alpha".into(),
                doi: Some("10.1/A".into()),
                source: "openalex".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "Beta".into(),
                authors: vec!["Ada Lovelace".into()],
                year: Some(2020),
                source: "arxiv".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "Beta".into(),
                authors: vec!["Lovelace, A.".into()],
                year: Some(2020),
                source: "pubmed".into(),
                ..SearchRecord::default()
            },
            SearchRecord {
                title: "Gamma".into(),
                doi: Some("10.1/g".into()),
                source: "crossref".into(),
                ..SearchRecord::default()
            },
        ];
        let cloned = records.clone();
        let (first, duplicates, unique) = dedupe_detailed(records);
        let (second, duplicates_again) = dedupe(cloned);
        assert_eq!(first, second);
        assert_eq!(duplicates, 2);
        assert_eq!(duplicates_again, 2);
        assert_eq!(first.len(), 3);
        assert_eq!(unique.len(), 2);
        assert_eq!(unique.get("crossref"), Some(&2));
        assert_eq!(unique.get("arxiv"), Some(&1));
        assert_eq!(unique.get("openalex"), None);
        assert_eq!(unique.get("pubmed"), None);
        assert_eq!(duplicates, 5usize.saturating_sub(first.len()));
    }

    #[test]
    fn search_result_serde_shape_keeps_existing_fields_and_adds_contributions() {
        let result = SearchResult {
            query: "graph".into(),
            results: vec![SearchRecord {
                title: "Graph paper".into(),
                source: "crossref".into(),
                ..SearchRecord::default()
            }],
            reports: vec![SourceReport {
                source: "crossref".into(),
                status: ReportStatus::Ok,
                count: 1,
                ms: 1,
                message: None,
                rate_limited: false,
                suggestion: None,
            }],
            total_before_dedupe: 1,
            duplicates_removed: 0,
            contributions: vec![SourceContribution {
                source: "crossref".into(),
                before_dedupe: 1,
                unique: 1,
                merged: 0,
            }],
            total_unique: 1,
        };
        let value = serde_json::to_value(result).expect("serialize search result");
        for key in [
            "query",
            "results",
            "reports",
            "totalBeforeDedupe",
            "duplicatesRemoved",
            "contributions",
            "totalUnique",
        ] {
            assert!(value.get(key).is_some(), "missing {key}: {value}");
        }
        let contribution = &value["contributions"][0];
        assert_eq!(contribution["source"], "crossref");
        assert_eq!(contribution["beforeDedupe"], 1);
        assert_eq!(contribution["unique"], 1);
        assert_eq!(contribution["merged"], 0);
        assert_eq!(value["totalUnique"], 1);
        assert_eq!(value["reports"][0]["rateLimited"], false);
    }
}

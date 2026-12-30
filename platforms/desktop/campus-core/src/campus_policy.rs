//! Pure Rust security policy for the isolated campus browser.
//!
//! Mirrors `platforms/windows/SciArk.NativeCore/CampusSession.cs` fail-closed semantics:
//! - Only `http` / `https` URLs are allowed (plus `about:blank` as initial blank page).
//! - Origins and school root domains come strictly from `literature.campusSources` and the
//!   selected school config; untrusted pages can never extend the allowlist.
//! - Login confirmation (`CampusLoginGate`) trusts ONLY the native WebView URL, never JS
//!   `probe.url`, and refuses login walls, CAPTCHAs, non-allowlisted origins, or missing probes.
//! - Session persistence stores strictly four fields (`state`, `origin`, `sourceId`,
//!   `lastCheckedAt`) — never cookies, tokens, passwords, or URL query strings.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use url::Url;

pub const SESSION_LIFETIME_HOURS: i64 = 12;
const MAX_SOURCE_ID_LEN: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CampusSessionState {
    SignedOut,
    SignedIn,
    Expired,
    Blocked,
}

impl CampusSessionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::SignedOut => "未登录",
            Self::SignedIn => "已登录（本机确认）",
            Self::Expired => "已过期，请重新确认",
            Self::Blocked => "被拦截（登录墙或验证页）",
        }
    }
}

/// Complete on-disk session record. Strictly four whitelisted fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CampusSessionRecord {
    pub state: CampusSessionState,
    #[serde(default)]
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked_at: Option<String>,
}

impl Default for CampusSessionRecord {
    fn default() -> Self {
        Self {
            state: CampusSessionState::SignedOut,
            origin: String::new(),
            source_id: None,
            last_checked_at: None,
        }
    }
}

impl CampusSessionRecord {
    /// Validate and normalize all four fields (fail-closed).
    pub fn normalize(self) -> Result<Self, String> {
        let source_id = self
            .source_id
            .map(|s| s.trim().chars().take(MAX_SOURCE_ID_LEN).collect::<String>())
            .filter(|s| !s.is_empty());

        if self.state == CampusSessionState::SignedOut {
            return Ok(Self {
                state: CampusSessionState::SignedOut,
                origin: String::new(),
                source_id,
                last_checked_at: None,
            });
        }

        let origin = if self.origin.trim().is_empty() {
            if self.state == CampusSessionState::Blocked {
                String::new()
            } else {
                return Err("登录来源必须是有效的 http/https 地址。".to_string());
            }
        } else {
            normalize_origin(&self.origin).ok_or_else(|| {
                "登录来源必须是有效的 http/https 地址（仅保留 origin）。".to_string()
            })?
        };

        let ts_raw = self
            .last_checked_at
            .as_deref()
            .ok_or_else(|| "确认时间不能为空。".to_string())?;
        let parsed = DateTime::parse_from_rfc3339(ts_raw)
            .map_err(|_| "确认时间必须是有效的 ISO-8601 时间戳。".to_string())?;

        Ok(Self {
            state: self.state,
            origin,
            source_id,
            last_checked_at: Some(parsed.with_timezone(&Utc).to_rfc3339()),
        })
    }

    pub fn evaluate(&self, now: DateTime<Utc>) -> CampusSessionState {
        match self.state {
            CampusSessionState::SignedOut => CampusSessionState::SignedOut,
            CampusSessionState::Blocked => CampusSessionState::Blocked,
            CampusSessionState::Expired => CampusSessionState::Expired,
            CampusSessionState::SignedIn => {
                if self.origin.is_empty() {
                    return CampusSessionState::SignedOut;
                }
                let Some(ts) = self.last_checked_at.as_deref() else {
                    return CampusSessionState::Expired;
                };
                let Ok(checked) = DateTime::parse_from_rfc3339(ts) else {
                    return CampusSessionState::Expired;
                };
                let age = now - checked.with_timezone(&Utc);
                if age > Duration::hours(SESSION_LIFETIME_HOURS) || age < Duration::minutes(-5) {
                    CampusSessionState::Expired
                } else {
                    CampusSessionState::SignedIn
                }
            }
        }
    }
}

/// Normalize a URL string to canonical origin `scheme://host[:port]` (default ports stripped).
pub fn normalize_origin(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    origin_of_url(&parsed)
}

pub fn origin_of_url(uri: &Url) -> Option<String> {
    let scheme = uri.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = uri.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let host_fmt = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    let port = uri.port();
    let default_port =
        (scheme == "https" && port == Some(443)) || (scheme == "http" && port == Some(80));
    match port {
        Some(p) if !default_port => Some(format!("{scheme}://{host_fmt}:{p}")),
        _ => Some(format!("{scheme}://{host_fmt}")),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchoolAllowlistInput {
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub templates: HashMap<String, String>,
    #[serde(default)]
    pub entries: HashMap<String, String>,
    #[serde(default)]
    pub vpn_host: String,
    #[serde(default)]
    pub vpn_login: String,
    #[serde(default)]
    pub carsi_idp: String,
}

pub const ACADEMIC_SSO_HTTPS_DOMAINS: &[&str] = &[
    "carsi.edu.cn",
    "cnki.net",
    "cnki.com.cn",
    "wanfangdata.com.cn",
    "wanfangdata.cn",
    "cqvip.com",
    "clarivate.com",
    "webofscience.com",
    "webofknowledge.com",
    "sciencedirect.com",
    "elsevier.com",
    "scopus.com",
    "wiley.com",
    "ieee.org",
    "acm.org",
    "aps.org",
    "aip.org",
    "iop.org",
    "acs.org",
    "rsc.org",
    "cas.org",
    "springer.com",
    "springernature.com",
    "nature.com",
    "tandfonline.com",
    "sagepub.com",
    "oup.com",
    "cambridge.org",
    "mdpi.com",
    "proquest.com",
    "ebscohost.com",
    "ebsco.com",
    "openathens.net",
    "seamlessaccess.org",
    "orcid.org",
    "semanticscholar.org",
    "scholar.google.com",
    "accounts.google.com",
    "sslibrary.com",
    "chaoxing.com",
    "duxiu.com",
    "zhizhen.com",
    "superlib.net",
    "nstl.gov.cn",
    "las.ac.cn",
    "sciencereading.cn",
    "chinaxiv.org",
    "open.weixin.qq.com",
    "res.wx.qq.com",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CampusOriginAllowlist {
    origins: Vec<String>,
    domains: Vec<String>,
    https_domains: Vec<String>,
}

impl CampusOriginAllowlist {
    pub fn build(source_urls: &[String], school: Option<&SchoolAllowlistInput>) -> Self {
        let mut list = Self::default();
        for url in source_urls {
            list.add_url(url);
        }
        if let Some(s) = school {
            list.add_url(&s.vpn_login);
            list.add_url(&s.carsi_idp);
            for v in s.templates.values() {
                list.add_url(v);
            }
            for v in s.entries.values() {
                list.add_url(v);
            }
            if !s.vpn_host.trim().is_empty() {
                let candidate = if s.vpn_host.contains("://") {
                    s.vpn_host.trim().to_string()
                } else {
                    format!("https://{}", s.vpn_host.trim())
                };
                list.add_url(&candidate);
            }
            for root in &s.roots {
                list.add_root_domain(root);
            }
        }
        list
    }

    /// Add an exact origin explicitly (used for local loopback PoC fixture testing).
    pub fn with_extra_origin(mut self, origin: &str) -> Self {
        self.add_url(origin);
        self
    }

    /// Permit well-known HTTPS-only academic publisher & CARSI federation SSO redirect domains
    /// so institutional login flows complete without false blocks.
    pub fn with_academic_sso_defaults(mut self) -> Self {
        for domain in ACADEMIC_SSO_HTTPS_DOMAINS {
            let lower = domain.trim().trim_end_matches('.').to_ascii_lowercase();
            if !lower.is_empty() && !self.https_domains.iter().any(|d| d == &lower) {
                self.https_domains.push(lower);
            }
        }
        self
    }

    /// Explicitly trust a single login/SSO origin for the current session (user-confirmed).
    /// Accepts `https://` everywhere and `http://` strictly for loopback hosts.
    pub fn add_session_origin(&mut self, raw: &str) -> Result<String, String> {
        let uri = Url::parse(raw.trim()).map_err(|_| "目标 URL 无效。".to_string())?;
        let scheme = uri.scheme().to_ascii_lowercase();
        let is_loopback = matches!(uri.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if scheme != "https" && !(scheme == "http" && is_loopback) {
            return Err(
                "仅允许在当前会话中信任 https:// 登录域（本地测试允许回环 http://）。".to_string(),
            );
        }
        if !uri.username().is_empty() || uri.password().is_some() {
            return Err("拒绝包含凭据的 URL。".to_string());
        }
        let origin = origin_of_url(&uri).ok_or_else(|| "无法解析登录来源。".to_string())?;
        if !self.origins.iter().any(|o| o.eq_ignore_ascii_case(&origin)) {
            self.origins.push(origin.clone());
        }
        Ok(origin)
    }

    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    pub fn domains(&self) -> &[String] {
        &self.domains
    }

    pub fn count(&self) -> usize {
        self.origins.len() + self.domains.len() + self.https_domains.len()
    }

    pub fn allows(&self, raw_url: &str) -> Result<(), String> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err("地址为空".to_string());
        }
        if trimmed.eq_ignore_ascii_case("about:blank") {
            return Ok(());
        }
        let uri = Url::parse(trimmed).map_err(|_| "不是有效的绝对地址".to_string())?;
        self.allows_url(&uri)
    }

    pub fn allows_url(&self, uri: &Url) -> Result<(), String> {
        if uri.as_str().eq_ignore_ascii_case("about:blank") {
            return Ok(());
        }
        let scheme = uri.scheme().to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(format!("只允许 http/https 地址（当前是 {scheme}）"));
        }
        if !uri.username().is_empty() || uri.password().is_some() {
            return Err("拒绝包含凭据的 URL".to_string());
        }
        let Some(host_raw) = uri.host_str() else {
            return Err("地址没有主机名".to_string());
        };
        let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
        if host.is_empty() {
            return Err("地址没有主机名".to_string());
        }
        let Some(origin) = origin_of_url(uri) else {
            return Err("无法解析地址来源".to_string());
        };

        if self.origins.iter().any(|o| o.eq_ignore_ascii_case(&origin)) {
            return Ok(());
        }

        for domain in &self.domains {
            if host == *domain || host.ends_with(&format!(".{domain}")) {
                return Ok(());
            }
        }

        if scheme == "https" {
            for domain in &self.https_domains {
                if host == *domain || host.ends_with(&format!(".{domain}")) {
                    return Ok(());
                }
            }
        }

        Err(format!("来源 {origin} 不在校园白名单内"))
    }

    pub fn describe(&self) -> String {
        if self.count() == 0 {
            return "白名单为空：没有校园来源或已选学校入口，无法确认登录。".to_string();
        }
        let preview: Vec<&str> = self
            .origins
            .iter()
            .chain(self.domains.iter())
            .take(6)
            .map(String::as_str)
            .collect();
        let suffix = if self.count() > preview.len() {
            " 等"
        } else {
            ""
        };
        format!(
            "{} 个来源 + {} 个学校域 + {} 个学术 SSO 域（{}{}）",
            self.origins.len(),
            self.domains.len(),
            self.https_domains.len(),
            preview.join("、"),
            suffix
        )
    }

    fn add_url(&mut self, raw: &str) {
        let candidate = raw.replace("{q}", "");
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(origin) = normalize_origin(trimmed) {
            if !self.origins.iter().any(|o| o.eq_ignore_ascii_case(&origin)) {
                self.origins.push(origin);
            }
        }
    }

    fn add_root_domain(&mut self, raw: &str) {
        let mut candidate = raw.trim().trim_end_matches('.').to_string();
        if candidate.is_empty() {
            return;
        }
        if candidate.contains("://") {
            if let Ok(uri) = Url::parse(&candidate) {
                if let Some(host) = uri.host_str() {
                    candidate = host.trim_end_matches('.').to_string();
                } else {
                    return;
                }
            } else {
                return;
            }
        }
        if candidate.contains('/') || candidate.contains(':') || candidate.contains(' ') {
            return;
        }
        let lower = candidate.to_ascii_lowercase();
        if lower.is_empty() || lower.starts_with('.') || !lower.contains('.') {
            return;
        }
        if !self.domains.iter().any(|d| d == &lower) {
            self.domains.push(lower);
        }
    }
}

/// Subset of `sciarkCampus.probe()` needed for login gate and auto-search checks.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusProbeSummary {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub login_wall: bool,
    #[serde(default)]
    pub captcha: bool,
    #[serde(default)]
    pub adapter: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CampusLoginGateKind {
    Allowed,
    NotLoaded,
    SchemeRejected,
    NotAllowlisted,
    ProbeUnavailable,
    LoginWall,
    Captcha,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampusLoginGateResult {
    pub kind: CampusLoginGateKind,
    pub message: String,
    pub origin: Option<String>,
    pub is_allowed: bool,
    pub is_blocked: bool,
}

pub struct CampusLoginGate;

impl CampusLoginGate {
    /// Evaluate explicit "我已登录" confirmation. `native_url` MUST come from the native
    /// WebView2 `url()` API, never from JS `probe.url`.
    pub fn evaluate(
        native_url: Option<&str>,
        allowlist: &CampusOriginAllowlist,
        probe: Option<&CampusProbeSummary>,
    ) -> CampusLoginGateResult {
        let Some(raw_url) = native_url.map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::result(
                CampusLoginGateKind::NotLoaded,
                "页面尚未加载完成，请等校园页面显示后再确认。",
                None,
            );
        };
        if raw_url.eq_ignore_ascii_case("about:blank") {
            return Self::result(
                CampusLoginGateKind::NotLoaded,
                "页面尚未加载完成，请等校园页面显示后再确认。",
                None,
            );
        }

        let Ok(uri) = Url::parse(raw_url) else {
            return Self::result(
                CampusLoginGateKind::SchemeRejected,
                "当前地址不是有效的绝对地址，无法确认登录。",
                None,
            );
        };

        let scheme = uri.scheme().to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Self::result(
                CampusLoginGateKind::SchemeRejected,
                &format!("当前地址使用 {scheme} 协议；校园登录只确认 http/https 页面。"),
                None,
            );
        }

        let origin = origin_of_url(&uri);
        if let Err(reason) = allowlist.allows_url(&uri) {
            return Self::result(
                CampusLoginGateKind::NotAllowlisted,
                &format!(
                    "当前页面来源 {} 不在校园白名单内（{reason}）。白名单只包含校园来源域名和所选学校的入口域名，请回到校园入口再确认登录。",
                    origin.as_deref().unwrap_or("")
                ),
                origin,
            );
        }

        let Some(p) = probe else {
            return Self::result(
                CampusLoginGateKind::ProbeUnavailable,
                "无法读取当前页面结构（可能被内容安全策略限制），因此无法确认它不是登录墙或验证码页。请等页面加载完成后重试。",
                origin,
            );
        };

        if p.captcha {
            return Self::result(
                CampusLoginGateKind::Captcha,
                "当前页包含验证码或人机验证，不能确认为已登录；请完成验证并进入检索结果页后再确认。",
                origin,
            );
        }

        if p.login_wall {
            return Self::result(
                CampusLoginGateKind::LoginWall,
                "当前页仍像学校登录页（登录墙），不能确认为已登录；请先完成学校登录并打开检索结果页。",
                origin,
            );
        }

        Self::result(
            CampusLoginGateKind::Allowed,
            "已记录本地登录状态（只保存在这台电脑，不含密码、Cookie 或令牌）。",
            origin,
        )
    }

    fn result(
        kind: CampusLoginGateKind,
        message: &str,
        origin: Option<String>,
    ) -> CampusLoginGateResult {
        let is_allowed = kind == CampusLoginGateKind::Allowed;
        let is_blocked = matches!(
            kind,
            CampusLoginGateKind::LoginWall
                | CampusLoginGateKind::Captcha
                | CampusLoginGateKind::NotAllowlisted
                | CampusLoginGateKind::SchemeRejected
        );
        CampusLoginGateResult {
            kind,
            message: message.to_string(),
            origin,
            is_allowed,
            is_blocked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_allowlist() -> CampusOriginAllowlist {
        let school = SchoolAllowlistInput {
            roots: vec!["qust.edu.cn.".to_string()],
            vpn_host: "webvpn.qust.edu.cn".to_string(),
            vpn_login: "https://auth.qust.edu.cn/login".to_string(),
            carsi_idp: "https://idp.qust.edu.cn/sso".to_string(),
            templates: HashMap::from([(
                "cnki".to_string(),
                "https://kns.cnki.net/kns8?q={q}".to_string(),
            )]),
            entries: HashMap::new(),
        };
        CampusOriginAllowlist::build(
            &["https://ieeexplore.ieee.org/search".to_string()],
            Some(&school),
        )
    }

    #[test]
    fn allowlist_permits_exact_origin_and_subdomains() {
        let list = sample_allowlist();
        assert!(list
            .allows("https://ieeexplore.ieee.org/document/123")
            .is_ok());
        assert!(list
            .allows("https://kns.cnki.net/defaultresult/index")
            .is_ok());
        assert!(list.allows("https://qust.edu.cn/").is_ok());
        assert!(list.allows("https://lib.qust.edu.cn./proxy").is_ok());
        assert!(list
            .allows("https://webvpn.qust.edu.cn/https/77726476")
            .is_ok());
        assert!(list.allows("about:blank").is_ok());
    }

    #[test]
    fn allowlist_blocks_spoofed_subdomains_and_non_http_schemes() {
        let list = sample_allowlist();
        assert!(list.allows("https://evil-qust.edu.cn/").is_err());
        assert!(list.allows("https://qust.edu.cn.evil.com/").is_err());
        assert!(list.allows("file:///C:/Windows/win.ini").is_err());
        assert!(list.allows("javascript:alert(1)").is_err());
        assert!(list.allows("tauri://localhost").is_err());
        assert!(list.allows("data:text/html,hi").is_err());
        assert!(list.allows("https://user:pass@kns.cnki.net/").is_err());
        assert!(list.allows("http://kns.cnki.net/").is_err());
    }

    #[test]
    fn login_gate_checks_native_url_and_probe() {
        let list = sample_allowlist();
        let clean_probe = CampusProbeSummary {
            url: "https://kns.cnki.net/ok".to_string(),
            login_wall: false,
            captcha: false,
            ..Default::default()
        };
        assert!(
            CampusLoginGate::evaluate(None, &list, Some(&clean_probe)).kind
                == CampusLoginGateKind::NotLoaded
        );
        assert!(
            CampusLoginGate::evaluate(Some("about:blank"), &list, Some(&clean_probe)).kind
                == CampusLoginGateKind::NotLoaded
        );
        // Even if JS probe lies about url, native_url is authoritative
        let spoofed =
            CampusLoginGate::evaluate(Some("https://evil.example/"), &list, Some(&clean_probe));
        assert_eq!(spoofed.kind, CampusLoginGateKind::NotAllowlisted);
        assert!(spoofed.is_blocked);

        assert_eq!(
            CampusLoginGate::evaluate(Some("https://kns.cnki.net/"), &list, None).kind,
            CampusLoginGateKind::ProbeUnavailable
        );

        let wall_probe = CampusProbeSummary {
            login_wall: true,
            ..clean_probe.clone()
        };
        assert_eq!(
            CampusLoginGate::evaluate(Some("https://kns.cnki.net/"), &list, Some(&wall_probe)).kind,
            CampusLoginGateKind::LoginWall
        );

        let captcha_probe = CampusProbeSummary {
            captcha: true,
            ..clean_probe.clone()
        };
        assert_eq!(
            CampusLoginGate::evaluate(Some("https://kns.cnki.net/"), &list, Some(&captcha_probe))
                .kind,
            CampusLoginGateKind::Captcha
        );

        let ok = CampusLoginGate::evaluate(
            Some("https://kns.cnki.net/result"),
            &list,
            Some(&clean_probe),
        );
        assert!(ok.is_allowed);
        assert_eq!(ok.origin.as_deref(), Some("https://kns.cnki.net"));
    }

    #[test]
    fn session_record_normalizes_four_fields_and_checks_expiry() {
        let now = Utc::now();
        let rec = CampusSessionRecord {
            state: CampusSessionState::SignedIn,
            origin: "https://kns.cnki.net:443/some/path?token=secret".to_string(),
            source_id: Some("  cnki  ".to_string()),
            last_checked_at: Some(now.to_rfc3339()),
        }
        .normalize()
        .expect("normalize ok");

        assert_eq!(rec.origin, "https://kns.cnki.net");
        assert_eq!(rec.source_id.as_deref(), Some("cnki"));
        assert_eq!(rec.evaluate(now), CampusSessionState::SignedIn);
        assert_eq!(
            rec.evaluate(now + Duration::hours(SESSION_LIFETIME_HOURS + 1)),
            CampusSessionState::Expired
        );
    }

    #[test]
    fn academic_sso_defaults_are_https_only_and_session_trust_works() {
        let mut list = sample_allowlist().with_academic_sso_defaults();
        assert!(list.allows("https://login.cnki.net/").is_ok());
        assert!(list.allows("https://fsso.cnki.net/sso").is_ok());
        assert!(list.allows("https://ds.carsi.edu.cn/").is_ok());
        assert!(list.allows("https://access.clarivate.com/login").is_ok());
        assert!(list
            .allows("https://id.elsevier.com/as/authorization.oauth2")
            .is_ok());
        assert!(list.allows("https://springernature.com/").is_ok());
        assert!(list.allows("http://springernature.com/").is_err());
        assert!(list.allows("http://kns.cnki.net/").is_err());
        assert!(list.allows("https://evil-cnki.net/").is_err());
        assert!(list.allows("file:///etc/passwd").is_err());

        assert!(list.allows("https://cas.myuniv.example/login").is_err());
        assert!(list
            .add_session_origin("http://cas.myuniv.example/login")
            .is_err());
        let added = list
            .add_session_origin("https://cas.myuniv.example/login?service=x")
            .expect("https session origin allowed");
        assert_eq!(added, "https://cas.myuniv.example");
        assert!(list.allows("https://cas.myuniv.example/auth").is_ok());
    }

    #[test]
    fn session_record_rejects_unknown_fields_and_bad_schemes() {
        let bad_json = r#"{"state":"signedIn","origin":"https://kns.cnki.net","cookie":"abc"}"#;
        assert!(serde_json::from_str::<CampusSessionRecord>(bad_json).is_err());

        let bad_origin = CampusSessionRecord {
            state: CampusSessionState::SignedIn,
            origin: "javascript:void(0)".to_string(),
            source_id: None,
            last_checked_at: Some(Utc::now().to_rfc3339()),
        };
        assert!(bad_origin.normalize().is_err());
    }
}

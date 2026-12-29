//! Shared endpoint security policy ported from `ModelEndpointPolicy` in `ModelGateway.cs`.
//!
//! Plain HTTP is permitted strictly for `localhost`, `127.0.0.1`, and `[::1]`. Origins are
//! canonicalized to `scheme://host:port` so changing a path under the same origin preserves the
//! DPAPI-bound key while changing scheme, host, or port cannot locate or decrypt it.

use url::Url;

pub const MAX_BASE_URL_CHARS: usize = 300;

/// Validate and normalize a model endpoint `baseUrl` into its canonical `scheme://host:port`.
pub fn normalize_origin(base_url: &str) -> Result<String, String> {
    let parsed = validate_base_url(base_url)?;
    Ok(build_origin(&parsed))
}

/// Join `baseUrl` and `suffix`, verifying the resulting endpoint stays on the exact same origin.
pub fn create_endpoint(base_url: &str, suffix: &str) -> Result<Url, String> {
    let parsed = validate_base_url(base_url)?;
    let trimmed_base = base_url.trim().trim_end_matches('/');
    let trimmed_suffix = suffix.trim_start_matches('/');
    let candidate = format!("{trimmed_base}/{trimmed_suffix}");
    let endpoint =
        Url::parse(&candidate).map_err(|_| "baseUrl 无法组成有效的请求地址。".to_string())?;
    if !is_same_origin(&parsed, &endpoint) {
        return Err("baseUrl 无法组成有效的请求地址。".to_string());
    }
    Ok(endpoint)
}

/// True when both URLs share identical canonical `scheme://host:port`.
pub fn is_same_origin(left: &Url, right: &Url) -> bool {
    build_origin(left) == build_origin(right)
}

/// True when a redirect `Location` header resolves to a different origin (or cannot be parsed).
pub fn is_cross_origin_redirect(request_url: &Url, location: Option<&str>) -> bool {
    let Some(loc) = location.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let resolved = match Url::parse(loc) {
        Ok(abs) => abs,
        Err(_) => match request_url.join(loc) {
            Ok(joined) => joined,
            Err(_) => return true,
        },
    };
    !is_same_origin(request_url, &resolved)
}

/// True when `url` is a loopback HTTP or HTTPS endpoint.
pub fn is_loopback_host(host: &str) -> bool {
    let normalized = normalize_host_str(host);
    matches!(normalized.as_str(), "localhost" | "127.0.0.1" | "::1")
}

fn validate_base_url(base_url: &str) -> Result<Url, String> {
    let text = base_url.trim();
    if text.is_empty() {
        return Err("baseUrl 不能为空。".to_string());
    }
    if text.chars().count() > MAX_BASE_URL_CHARS || text.chars().any(char::is_whitespace) {
        return Err("baseUrl 必须是不超过 300 个字符且不含空白的 http(s) 地址。".to_string());
    }
    if text.contains('?') || text.contains('#') || text.contains('@') {
        return Err("baseUrl 不能包含查询参数、片段或用户信息。".to_string());
    }
    let parsed = Url::parse(text).map_err(|_| "baseUrl 必须是 http(s) 地址。".to_string())?;
    let scheme = parsed.scheme();
    if scheme != "https" && scheme != "http" {
        return Err("baseUrl 必须是 http(s) 地址。".to_string());
    }
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err("baseUrl 不能包含查询参数、片段或用户信息。".to_string());
    }
    let Some(raw_host) = parsed.host_str() else {
        return Err("baseUrl 缺少主机名。".to_string());
    };
    let host = normalize_host_str(raw_host);
    if host.is_empty() {
        return Err("baseUrl 缺少主机名。".to_string());
    }
    if scheme == "http" && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") {
        return Err(
            "baseUrl 必须使用 https://；仅 localhost、127.0.0.1 和 [::1] 允许 http://。"
                .to_string(),
        );
    }
    let port = parsed.port_or_known_default().unwrap_or(0);
    if port == 0 {
        return Err("baseUrl 端口无效。".to_string());
    }
    Ok(parsed)
}

fn normalize_host_str(raw: &str) -> String {
    let trimmed = raw.trim();
    let unbracketed = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(trimmed);
    unbracketed.trim_end_matches('.').to_ascii_lowercase()
}

fn build_origin(url: &Url) -> String {
    let scheme = url.scheme().to_ascii_lowercase();
    let host = normalize_host_str(url.host_str().unwrap_or(""));
    let host_part = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    let port = url.port_or_known_default().unwrap_or(0);
    format!("{scheme}://{host_part}:{port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_origin_with_explicit_port() {
        assert_eq!(
            normalize_origin("https://api.openai.com/v1").unwrap(),
            "https://api.openai.com:443"
        );
        assert_eq!(
            normalize_origin("https://API.OPENAI.COM./custom/path").unwrap(),
            "https://api.openai.com:443"
        );
        assert_eq!(
            normalize_origin("http://localhost:11434/v1").unwrap(),
            "http://localhost:11434"
        );
        assert_eq!(
            normalize_origin("http://127.0.0.1:8080/v1").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert_eq!(
            normalize_origin("http://[::1]:8080/v1").unwrap(),
            "http://[::1]:8080"
        );
    }

    #[test]
    fn rejects_insecure_or_malformed_urls() {
        assert!(normalize_origin("http://example.com/v1").is_err());
        assert!(normalize_origin("ftp://example.com/v1").is_err());
        assert!(normalize_origin("https://user:pass@example.com/v1").is_err());
        assert!(normalize_origin("https://example.com/v1?k=v").is_err());
        assert!(normalize_origin("https://example.com/v1#frag").is_err());
        assert!(normalize_origin("https://example.com/v 1").is_err());
        assert!(normalize_origin("").is_err());
        assert!(normalize_origin(&format!("https://a.com/{}", "x".repeat(300))).is_err());
    }

    #[test]
    fn creates_same_origin_endpoints_and_detects_cross_origin_redirect() {
        let ep = create_endpoint("https://api.deepseek.com/v1/", "/chat/completions").unwrap();
        assert_eq!(ep.as_str(), "https://api.deepseek.com/v1/chat/completions");
        assert!(!is_cross_origin_redirect(&ep, Some("/v2/other")));
        assert!(is_cross_origin_redirect(
            &ep,
            Some("https://evil.example.com/steal")
        ));
        assert!(is_cross_origin_redirect(
            &ep,
            Some("https://api.deepseek.com:8443/v1")
        ));
    }
}

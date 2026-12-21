package com.sciark.android.data

import java.net.URI
import java.util.Locale

/**
 * Client-side model endpoint policy: HTTPS is required except for loopback hosts
 * (localhost / 127.0.0.1 / [::1]). The core applies the same rule when saving profiles;
 * the AI client checks again before any network call so edited or legacy settings can
 * never send a key or manuscript text over plaintext HTTP to a remote host.
 */
object EndpointPolicy {
    const val MAX_BASE_URL_LENGTH: Int = 300

    fun normalizeBaseUrl(raw: String): String = raw.trim().trimEnd('/')

    fun validateBaseUrl(raw: String, field: String = "baseUrl"): String? {
        val base = normalizeBaseUrl(raw)
        if (base.isEmpty()) return "$field 不能为空"
        if (base.length > MAX_BASE_URL_LENGTH) return "$field 不能超过 $MAX_BASE_URL_LENGTH 个字符"
        if (base.any { it.isWhitespace() }) return "$field 不是合法的 HTTP(S) 地址"
        val lower = base.lowercase(Locale.ROOT)
        if (!lower.startsWith("https://") && !lower.startsWith("http://")) {
            return "$field 必须以 http:// 或 https:// 开头"
        }
        val parsed = parse(base) ?: return "$field 不是合法的 HTTP(S) 地址"
        if (parsed.userInfo != null) return "$field 不能包含用户名或密码"
        if (parsed.rawQuery != null || parsed.rawFragment != null) return "$field 不能包含查询参数或片段"
        val host = parsed.host?.lowercase(Locale.ROOT)?.removeSurrounding("[", "]")
        if (host.isNullOrBlank()) return "$field 没有有效主机名"
        if (parsed.scheme.equals("http", ignoreCase = true) && !isLoopbackHost(host)) {
            return "$field 必须使用 https://（仅 localhost、127.0.0.1、[::1] 可用 http://）"
        }
        return null
    }

    /** Canonical origin used for key binding: scheme://host[:port], default ports removed. */
    fun originOf(raw: String): String? {
        val parsed = parse(normalizeBaseUrl(raw)) ?: return null
        val scheme = parsed.scheme?.lowercase(Locale.ROOT) ?: return null
        val host = parsed.host?.lowercase(Locale.ROOT)?.removeSurrounding("[", "]") ?: return null
        if (host.isBlank()) return null
        val port = parsed.port
        val defaultPort = (scheme == "https" && port == 443) || (scheme == "http" && port == 80)
        val hostPart = if (host.contains(':')) "[$host]" else host
        return if (port == -1 || defaultPort) "$scheme://$hostPart" else "$scheme://$hostPart:$port"
    }

    fun isLoopbackHost(host: String): Boolean {
        val normalized = host.trim().lowercase(Locale.ROOT).removeSurrounding("[", "]")
        return normalized == "localhost" || normalized == "127.0.0.1" || normalized == "::1"
    }

    /** True when the URL may be used for chat egress (policy valid + https or loopback). */
    fun isAllowed(raw: String): Boolean = validateBaseUrl(raw) == null

    private fun parse(base: String): URI? = try {
        val uri = URI(base)
        // A scheme-only URI such as "https://" has no authority and is rejected by host check.
        if (uri.host == null && !uri.rawAuthority.isNullOrBlank()) {
            // Fallback for authorities Java's URI parser declines (for example an IPv6 literal).
            URI("${uri.scheme}://${uri.rawAuthority}")
        } else {
            uri
        }
    } catch (e: Exception) {
        null
    }
}

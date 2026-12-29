package com.sciark.android.data

/**
 * Pure Kotlin client-side model endpoint policy (no `java.net.URI` / `java.util.Locale`):
 * HTTPS is required except for loopback hosts (localhost / 127.0.0.1 / [::1]).
 */
object EndpointPolicy {
    const val MAX_BASE_URL_LENGTH: Int = 300

    private data class ParsedUrl(
        val scheme: String,
        val userInfo: String?,
        val host: String,
        val port: Int,
        val rawQuery: String?,
        val rawFragment: String?,
    )

    fun normalizeBaseUrl(raw: String): String = raw.trim().trimEnd('/')

    fun validateBaseUrl(raw: String, field: String = "baseUrl"): String? {
        val base = normalizeBaseUrl(raw)
        if (base.isEmpty()) return "$field 不能为空"
        if (base.length > MAX_BASE_URL_LENGTH) return "$field 不能超过 $MAX_BASE_URL_LENGTH 个字符"
        if (base.any { it.isWhitespace() }) return "$field 不是合法的 HTTP(S) 地址"
        val lower = base.lowercase()
        if (!lower.startsWith("https://") && !lower.startsWith("http://")) {
            return "$field 必须以 http:// 或 https:// 开头"
        }
        val parsed = parse(base) ?: return "$field 不是合法的 HTTP(S) 地址"
        if (parsed.userInfo != null) return "$field 不能包含用户名或密码"
        if (parsed.rawQuery != null || parsed.rawFragment != null) return "$field 不能包含查询参数或片段"
        val host = parsed.host.lowercase().removeSurrounding("[", "]")
        if (host.isBlank()) return "$field 没有有效主机名"
        if (parsed.scheme == "http" && !isLoopbackHost(host)) {
            return "$field 必须使用 https://（仅 localhost、127.0.0.1、[::1] 可用 http://）"
        }
        return null
    }

    /** Canonical origin used for key binding: scheme://host[:port], default ports removed. */
    fun originOf(raw: String): String? {
        val parsed = parse(normalizeBaseUrl(raw)) ?: return null
        val host = parsed.host.lowercase().removeSurrounding("[", "]")
        if (host.isBlank()) return null
        val port = parsed.port
        val defaultPort = (parsed.scheme == "https" && port == 443) || (parsed.scheme == "http" && port == 80)
        val hostPart = if (host.contains(':')) "[$host]" else host
        return if (port == -1 || defaultPort) "${parsed.scheme}://$hostPart" else "${parsed.scheme}://$hostPart:$port"
    }

    fun isLoopbackHost(host: String): Boolean {
        val normalized = host.trim().lowercase().removeSurrounding("[", "]")
        return normalized == "localhost" || normalized == "127.0.0.1" || normalized == "::1"
    }

    /** True when the URL may be used for chat egress (policy valid + https or loopback). */
    fun isAllowed(raw: String): Boolean = validateBaseUrl(raw) == null

    private fun parse(base: String): ParsedUrl? {
        val schemeEnd = base.indexOf("://")
        if (schemeEnd <= 0) return null
        val scheme = base.substring(0, schemeEnd).lowercase()
        val afterScheme = base.substring(schemeEnd + 3)
        if (afterScheme.isEmpty()) return null

        val hashIdx = afterScheme.indexOf('#')
        val fragment = if (hashIdx >= 0) afterScheme.substring(hashIdx + 1) else null
        val withoutHash = if (hashIdx >= 0) afterScheme.substring(0, hashIdx) else afterScheme

        val queryIdx = withoutHash.indexOf('?')
        val query = if (queryIdx >= 0) withoutHash.substring(queryIdx + 1) else null
        val withoutQuery = if (queryIdx >= 0) withoutHash.substring(0, queryIdx) else withoutHash

        val slashIdx = withoutQuery.indexOf('/')
        val authority = if (slashIdx >= 0) withoutQuery.substring(0, slashIdx) else withoutQuery
        if (authority.isEmpty()) return null

        val atIdx = authority.lastIndexOf('@')
        val userInfo = if (atIdx >= 0) authority.substring(0, atIdx) else null
        val hostPort = if (atIdx >= 0) authority.substring(atIdx + 1) else authority
        if (hostPort.isEmpty()) return null

        val host: String
        val port: Int
        if (hostPort.startsWith("[")) {
            val closeBracket = hostPort.indexOf(']')
            if (closeBracket <= 1) return null
            host = hostPort.substring(0, closeBracket + 1)
            val rest = hostPort.substring(closeBracket + 1)
            if (rest.isEmpty()) {
                port = -1
            } else if (rest.startsWith(":")) {
                val p = rest.substring(1).toIntOrNull() ?: return null
                if (p !in 1..65535) return null
                port = p
            } else {
                return null
            }
        } else {
            val colonIdx = hostPort.indexOf(':')
            if (colonIdx >= 0) {
                if (hostPort.indexOf(':', colonIdx + 1) >= 0) return null
                host = hostPort.substring(0, colonIdx)
                val portStr = hostPort.substring(colonIdx + 1)
                if (portStr.isEmpty()) return null
                val p = portStr.toIntOrNull() ?: return null
                if (p !in 1..65535) return null
                port = p
            } else {
                host = hostPort
                port = -1
            }
        }

        if (host.isBlank() || host.contains('\\')) return null
        return ParsedUrl(scheme, userInfo, host, port, query, fragment)
    }
}

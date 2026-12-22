package com.sciark.android.data

import java.net.URI
import java.net.URISyntaxException
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/*
 * M2.3.0 应用内校园登录（客户端本地状态机，纯 Kotlin，可在 JVM 单测）。
 *
 * 安全边界（见 docs/native/M2.3-AUTH-BRIDGE.md）：
 * - 只接受 http/https；拒绝 userinfo（防 `https://信任域@evil` 钓鱼）。
 * - 白名单按“主机或子域”匹配，来源是校园源目录 + 学校派生入口 + 学校根域。
 * - 会话记录只允许 state / origin / sourceId / lastCheckedAt 四个字段；
 *   origin 是规范化后的 scheme://host[:port]，绝不包含路径、查询串或 Cookie。
 * - 「已登录」只能由用户在落地页显式确认；登录墙/验证码只能得到“被拦截”，
 *   已登录状态下遇到登录墙则降级为“已过期”。
 */

/** 会话状态：与界面上的 未登录 / 已登录 / 已过期 / 被拦截 一一对应。 */
object CampusSessionState {
    const val UNAUTHENTICATED: String = "unauthenticated"
    const val AUTHENTICATED: String = "authenticated"
    const val EXPIRED: String = "expired"
    const val BLOCKED: String = "blocked"

    val all: List<String> = listOf(UNAUTHENTICATED, AUTHENTICATED, EXPIRED, BLOCKED)

    /** 确认后多久仍可显示为「已登录」：与 Windows 端同一个 8 小时保守窗口。 */
    const val SESSION_LIFETIME_HOURS: Long = 8

    fun isKnown(state: String): Boolean = state in all

    fun label(state: String): String = when (state) {
        AUTHENTICATED -> "已登录"
        EXPIRED -> "已过期"
        BLOCKED -> "被拦截"
        else -> "未登录"
    }

    /** 状态说明：只描述本机记录与页面事实，不暗示已获得校园权限。 */
    fun description(state: String): String = when (state) {
        AUTHENTICATED ->
            "用户已在应用内窗口确认登录；本机只保存状态、来源与确认时间，不保存 Cookie、令牌或密码。"
        EXPIRED ->
            "上次记录的校园登录已失效（页面重新要求登录/验证码，或学校与校园源变更）；请重新登录，过期状态不会被当作已登录。"
        BLOCKED ->
            "当前页面是登录墙或验证码：应用不会据此记录登录，也不会把该页当成已登录的检索结果。"
        else ->
            "尚未在本机记录校园登录。登录请在本应用内的窗口完成，SciArk 不接收账号、密码或 Cookie。"
    }
}

/** 本机会话记录；[CampusSessionCodec] 保证序列化后只有这四个字段。 */
@Serializable
data class CampusSessionRecord(
    val state: String = CampusSessionState.UNAUTHENTICATED,
    /** 规范化来源（scheme://host[:port]）；未登录/被拦截时为空。 */
    val origin: String = "",
    val sourceId: String = "",
    val lastCheckedAt: String = "",
)

/**
 * 严格编解码：任何多余字段（例如有人手工塞入 cookie/token）都让整条记录作废，
 * 而不是“宽松忽略”。这样磁盘上不可能长期存在含密钥的会话 JSON。
 */
object CampusSessionCodec {
    const val MAX_ORIGIN: Int = 200
    const val MAX_SOURCE_ID: Int = 80
    const val MAX_TIMESTAMP: Int = 40

    private val KEYS = setOf("state", "origin", "sourceId", "lastCheckedAt")

    fun encode(record: CampusSessionRecord): String =
        CoreContract.json.encodeToString(CampusSessionRecord.serializer(), sanitize(record))

    /** 无法解析、字段不符或状态非法时返回 null；调用方按“未登录”处理。 */
    fun decode(raw: String?): CampusSessionRecord? {
        val text = raw?.trim().orEmpty()
        if (text.isEmpty()) return null
        val element = runCatching { CoreContract.json.parseToJsonElement(text) }.getOrNull() ?: return null
        val obj = element as? JsonObject ?: return null
        if (obj.keys != KEYS) return null
        val state = obj.string("state")?.trim().orEmpty()
        if (!CampusSessionState.isKnown(state)) return null
        val decoded = try {
            CoreContract.json.decodeFromJsonElement(CampusSessionRecord.serializer(), obj)
        } catch (e: SerializationException) {
            return null
        }
        val sanitized = sanitize(decoded.copy(state = state))
        if (state == CampusSessionState.AUTHENTICATED && sanitized.origin.isEmpty()) return null
        if (sanitized.state != state && state == CampusSessionState.AUTHENTICATED) return null
        return sanitized
    }

    fun sanitize(record: CampusSessionRecord): CampusSessionRecord {
        val state = record.state.trim().takeIf { CampusSessionState.isKnown(it) }
            ?: CampusSessionState.UNAUTHENTICATED
        val origin = CampusOrigins.originOf(record.origin)
        val sourceId = record.sourceId.trim().take(MAX_SOURCE_ID)
        val lastCheckedAt = record.lastCheckedAt.trim().take(MAX_TIMESTAMP)
        // 没有可核验来源就不可能是“已登录”：降级为未登录，绝不伪造。
        if (state == CampusSessionState.AUTHENTICATED && origin.isEmpty()) {
            return CampusSessionRecord()
        }
        return CampusSessionRecord(
            state = state,
            origin = origin,
            sourceId = sourceId,
            lastCheckedAt = lastCheckedAt,
        )
    }

    private fun JsonObject.string(key: String): String? =
        (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull
}

/** scheme://host[:port] 的解析与规范化；只支持 http/https。 */
object CampusOrigins {
    private const val DEFAULT_HTTP_PORT: Int = 80
    private const val DEFAULT_HTTPS_PORT: Int = 443

    /**
     * 无限大的地址上限没有意义，但 2048 不足以容纳真实校园登录回跳：
     * 青岛科技大学的 CAS 回跳地址带 `ticket=` JWT，实测约 1.1 K 字符且会随
     * `path=` 参数再次转义，超过 2 K 属于正常现象。8192 仍能挡住异常输入。
     */
    const val MAX_URL_LENGTH: Int = 8192

    data class Origin(val scheme: String, val host: String, val port: Int) {
        val label: String
            get() {
                val default = if (scheme == "https") DEFAULT_HTTPS_PORT else DEFAULT_HTTP_PORT
                return if (port == default) "$scheme://$host" else "$scheme://$host:$port"
            }
    }

    fun parse(url: String?): Origin? {
        val text = url?.trim().orEmpty()
        if (text.isEmpty() || text.length > MAX_URL_LENGTH) return null
        val uri = try {
            URI(text)
        } catch (e: URISyntaxException) {
            return null
        }
        if (uri.isOpaque) return null
        val scheme = uri.scheme?.lowercase() ?: return null
        if (scheme != "http" && scheme != "https") return null
        if (!uri.userInfo.isNullOrEmpty()) return null
        val host = normalizeHost(uri.host) ?: return null
        if (host.isEmpty()) return null
        val port = uri.port
        val safePort = when {
            port == -1 -> if (scheme == "https") DEFAULT_HTTPS_PORT else DEFAULT_HTTP_PORT
            port in 1..65535 -> port
            else -> return null
        }
        return Origin(scheme = scheme, host = host, port = safePort)
    }

    /** 规范化来源；无效地址返回空串（写入记录前必须经过这里）。 */
    fun originOf(url: String?): String = parse(url)?.label.orEmpty()

    fun hostOf(url: String?): String = parse(url)?.host.orEmpty()

    private fun normalizeHost(host: String?): String? {
        val trimmed = host?.trim()?.lowercase() ?: return null
        if (trimmed.isEmpty()) return null
        val withoutDot = trimmed.trimEnd('.')
        if (withoutDot.isEmpty()) return null
        return withoutDot
    }
}

/**
 * 校园登录白名单：主机精确匹配或其子域。
 *
 * 说明：校园站点常用自定义端口（`wvpn.xxx:8443`），因此端口不参与匹配；
 * 任何 `https://<白名单主机>.<其他域名>` 都不会匹配（按域名标签后缀判断）。
 */
class CampusOriginAllowlist private constructor(
    private val hosts: List<String>,
    val entries: List<String>,
) {
    val isEmpty: Boolean get() = hosts.isEmpty()

    /** 界面展示用：来源清单（已去重排序），最多 60 条。 */
    val displayEntries: List<String>
        get() = entries.take(60)

    fun allows(url: String?): Boolean = allowsOrigin(CampusOrigins.originOf(url))

    fun allowsOrigin(origin: String?): Boolean {
        val parsed = CampusOrigins.parse(origin) ?: return false
        return hosts.any { allowed -> hostMatches(parsed.host, allowed) }
    }

    /** 站外跳转的提示语：说明被拦截的主机、白名单规模与替代做法。 */
    fun blockMessage(url: String?): String {
        val host = CampusOrigins.hostOf(url).ifBlank {
            url?.trim().orEmpty().take(80).ifEmpty { "该地址" }
        }
        val subject = if (host.contains("://") || host.isBlank()) "该地址" else host
        return "已拦截站外跳转：$subject 不在校园登录白名单内。" +
            "应用内登录窗口只允许打开校园源、学校门户与 WebVPN 派生入口（共 ${hosts.size} 个来源）；" +
            "如确需访问，请复制该链接到系统浏览器。"
    }

    companion object {
        val EMPTY: CampusOriginAllowlist = CampusOriginAllowlist(emptyList(), emptyList())

        fun of(urls: Iterable<String?>): CampusOriginAllowlist {
            val byOrigin = linkedMapOf<String, CampusOrigins.Origin>()
            for (url in urls) {
                if (url.isNullOrBlank()) continue
                // 目录里的检索模板带 {q} 占位符（如 ?kw={q}），先剥离再取来源。
                val cleaned = CampusLinks.stripPlaceholder(url).trim()
                if (cleaned.isEmpty()) continue
                val origin = CampusOrigins.parse(cleaned) ?: continue
                byOrigin.putIfAbsent(origin.label, origin)
            }
            val hosts = byOrigin.values.map { it.host }.distinct().sorted()
            return CampusOriginAllowlist(hosts, byOrigin.keys.sorted())
        }

        /** 来源 = 学校 WebVPN 登录页 + 学校根域 + 派生模板/入口 + 校园源目录。 */
        fun fromCampus(
            sources: List<CampusSource>,
            school: CampusSchoolSelection?,
        ): CampusOriginAllowlist {
            val urls = mutableListOf<String>()
            school?.vpnLogin?.takeIf { it.isNotBlank() }?.let { urls += it }
            school?.carsiIdp?.takeIf { it.isNotBlank() }?.let { urls += it }
            school?.roots.orEmpty().forEach { root ->
                val trimmed = root.trim()
                if (trimmed.isEmpty()) return@forEach
                urls += if (trimmed.contains("://")) trimmed else "https://$trimmed"
            }
            school?.templates?.values?.let { urls += it }
            school?.entries?.values?.let { urls += it }
            sources.forEach { source -> urls += source.searchUrl }
            return of(urls)
        }

        private fun hostMatches(candidate: String, allowed: String): Boolean =
            candidate == allowed || candidate.endsWith(".$allowed")
    }
}

/** 处理 `sciarkCampus.probe()` 结果的纯逻辑状态机。 */
sealed interface CampusConfirmOutcome {
    val record: CampusSessionRecord
    val message: String

    data class Confirmed(
        override val record: CampusSessionRecord,
        override val message: String,
    ) : CampusConfirmOutcome

    data class Refused(
        override val record: CampusSessionRecord,
        /** 界面应显示的状态：被拦截 / 已过期 / 未登录 / 已登录（保持原状态）。 */
        val state: String,
        override val message: String,
    ) : CampusConfirmOutcome
}

object CampusSessionRules {

    const val SESSION_RECORDED_MESSAGE: String =
        "已记录「已登录」（用户确认）。本机只保存状态、来源与时间，不保存 Cookie、令牌或密码。"

    fun allowlist(sources: List<CampusSource>, school: CampusSchoolSelection?): CampusOriginAllowlist =
        CampusOriginAllowlist.fromCampus(sources, school)

    /**
     * 「我已登录」的唯一入口：
     * 必须 (1) 拿到当前页面的桥结果，(2) 地址与桥报告的真实地址都在白名单内，
     * (3) 页面不是登录墙/验证码。任何一条不满足都只给出诚实的拒绝。
     */
    fun confirm(
        probe: CampusPageProbe?,
        pageUrl: String,
        sourceId: String,
        allowlist: CampusOriginAllowlist,
        previous: CampusSessionRecord,
        nowIso: String = CampusPageBridge.nowIso(),
    ): CampusConfirmOutcome {
        val base = CampusSessionCodec.sanitize(previous)
        if (probe == null) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：页面脚本没有返回当前页面信息，请等页面加载完成后再试。",
            )
        }
        val currentOrigin = CampusOrigins.originOf(pageUrl)
        if (currentOrigin.isEmpty()) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：当前地址不是可核验的 http/https 页面（$pageUrl）。",
            )
        }
        if (!allowlist.allows(pageUrl)) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：当前地址 $currentOrigin 不在校园白名单内，请先回到校园入口页。",
            )
        }
        val probedUrl = probe.url.trim()
        if (probedUrl.isEmpty()) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：页面没有报告可核验的真实地址，不能仅凭跳转就认定已登录。",
            )
        }
        if (!allowlist.allows(probedUrl)) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：页面真实地址 ${CampusOrigins.originOf(probedUrl)} 不在白名单内。",
            )
        }
        if (probe.captcha) {
            return refuseBlocked(
                base = base,
                message = "无法确认登录：当前页面包含验证码，请先手动完成验证，再回到不需要验证的落地页确认。",
            )
        }
        if (probe.loginWall) {
            return refuseBlocked(
                base = base,
                message = "无法确认登录：当前页面看起来仍是登录页。请先在窗口内完成学校登录（含 SSO/MFA），" +
                    "回到登录后的落地页再点「我已登录」。",
            )
        }
        val origin = CampusOrigins.originOf(probedUrl)
        if (origin.isEmpty()) {
            return CampusConfirmOutcome.Refused(
                record = base,
                state = base.state,
                message = "无法确认登录：页面地址无法规范化为 http/https 来源。",
            )
        }
        val record = CampusSessionRecord(
            state = CampusSessionState.AUTHENTICATED,
            origin = origin,
            sourceId = sourceId.trim().take(CampusSessionCodec.MAX_SOURCE_ID),
            lastCheckedAt = nowIso.trim().take(CampusSessionCodec.MAX_TIMESTAMP),
        )
        return CampusConfirmOutcome.Confirmed(
            record = record,
            message = "已记录「已登录」（用户确认）：$origin · ${record.lastCheckedAt}。",
        )
    }

    /**
     * 页面是登录墙/验证码：未登录时显示「被拦截」；已有「已登录」记录时降级为「已过期」
     * 并写回本机，避免旧记录继续冒充有效会话。
     */
    private fun refuseBlocked(base: CampusSessionRecord, message: String): CampusConfirmOutcome.Refused {
        if (base.state == CampusSessionState.AUTHENTICATED) {
            val expired = base.copy(state = CampusSessionState.EXPIRED)
            return CampusConfirmOutcome.Refused(
                record = expired,
                state = CampusSessionState.EXPIRED,
                message = "$message 之前记录的「已登录」已标记为「已过期」。",
            )
        }
        return CampusConfirmOutcome.Refused(
            record = base,
            state = CampusSessionState.BLOCKED,
            message = message,
        )
    }

    /**
     * 学校/校园源变更后核对记录来源是否仍在白名单内。
     * 白名单为空（目录尚未加载）时不判断，避免把正常会话误判为过期。
     */
    fun reconcile(record: CampusSessionRecord, allowlist: CampusOriginAllowlist): CampusSessionRecord {
        val safe = CampusSessionCodec.sanitize(record)
        if (safe.state != CampusSessionState.AUTHENTICATED) return safe
        if (allowlist.isEmpty) return safe
        if (safe.origin.isEmpty() || !allowlist.allowsOrigin(safe.origin)) {
            return safe.copy(state = CampusSessionState.EXPIRED)
        }
        return safe
    }

    /**
     * 供界面使用的核对：白名单尚未就绪（学校/目录还没读完）时保持原记录。
     *
     * 冷启动时校园源目录可能先于学校选择返回，此时白名单里还没有学校派生的 WebVPN 主机；
     * 用不完整的白名单降级会把正常会话误判为「已过期」，所以只有全部输入就绪后才判断。
     * 结果只影响展示，调用方不应写盘。
     */
    fun reconcileForDisplay(
        record: CampusSessionRecord,
        allowlist: CampusOriginAllowlist,
        allowlistReady: Boolean,
    ): CampusSessionRecord {
        if (!allowlistReady) return CampusSessionCodec.sanitize(record)
        return reconcile(record, allowlist)
    }

    /**
     * 确认时间超过客户端 8 小时窗口后，记录只用于展示「已过期」，不能继续当作已登录。
     *
     * 与 Windows 端共用同一启发式：客户端无法知道学校门户真正何时失效，8 小时只是保守窗口；
     * 时间戳无法解析时同样按过期处理，避免一条坏记录长期显示「已登录」。
     */
    fun expireIfStale(
        record: CampusSessionRecord,
        nowIso: String,
        lifetimeHours: Long = CampusSessionState.SESSION_LIFETIME_HOURS,
    ): CampusSessionRecord {
        val safe = CampusSessionCodec.sanitize(record)
        if (safe.state != CampusSessionState.AUTHENTICATED) return safe
        if (!isStale(safe.lastCheckedAt, nowIso, lifetimeHours)) return safe
        return safe.copy(state = CampusSessionState.EXPIRED)
    }

    fun isStale(lastCheckedAt: String, nowIso: String, lifetimeHours: Long = CampusSessionState.SESSION_LIFETIME_HOURS): Boolean {
        val checked = parseInstant(lastCheckedAt) ?: return true
        val now = parseInstant(nowIso) ?: return false
        return now.isAfter(checked.plusSeconds(lifetimeHours * 3_600L))
    }

    /** 过期原因：说明时间窗口，避免把「时间到期」误读成「学校变更」。 */
    fun staleMessage(origin: String, lastCheckedAt: String): String {
        val label = lastCheckedAt.trim().take(19).replace('T', ' ').ifEmpty { "—" }
        return "上次确认是 ${label} UTC（${origin.ifBlank { "—" }}），已超过 ${CampusSessionState.SESSION_LIFETIME_HOURS} 小时窗口；" +
            "请重新登录确认。"
    }

    private fun parseInstant(value: String): java.time.Instant? =
        runCatching { java.time.Instant.parse(value.trim()) }.getOrNull()

    fun expiredMessage(origin: String): String =
        "记录的校园登录来源 ${origin.ifBlank { "—" }} 已不在当前白名单（学校或校园源已变更）：" +
            "状态已标记为「已过期」，请重新登录。"

    fun logout(): CampusSessionRecord = CampusSessionRecord()
}

/** 界面状态：会话记录 + 一次「我已登录」动作的瞬态反馈。 */
data class CampusSessionUiState(
    val record: CampusSessionRecord = CampusSessionRecord(),
    /** 登录墙/验证码导致的“被拦截”，只影响显示，不写盘。 */
    val blocked: Boolean = false,
    val blockedMessage: String? = null,
    val loaded: Boolean = false,
    val confirming: Boolean = false,
    val confirmError: String? = null,
    val message: String? = null,
) {
    val state: String
        get() = if (blocked) CampusSessionState.BLOCKED else record.state

    val stateLabel: String
        get() = CampusSessionState.label(state)

    val isAuthenticated: Boolean
        get() = state == CampusSessionState.AUTHENTICATED

    val origin: String
        get() = record.origin

    /** 一行诚实摘要：状态说明 + 来源 + 用户确认时间，不含查询串。 */
    val detail: String
        get() = buildString {
            append(CampusSessionState.description(state))
            if (record.origin.isNotBlank()) {
                append(" 来源 ").append(record.origin).append("。")
            }
            if (record.lastCheckedAt.isNotBlank()) {
                append(" 用户确认于 ").append(record.lastCheckedAt).append("。")
            }
        }
}

/** 「在应用内登录」的入口：从学校派生入口或校园源目录推导，优先 WebVPN 登录页。 */
data class CampusLoginTarget(
    val url: String,
    val sourceId: String,
    val label: String,
    val reason: String,
)

object CampusLoginEntry {
    /** 学校 WebVPN 登录页不是目录里的源，用固定 id 记录来源。 */
    const val LOGIN_SOURCE_ID: String = "campus-login"
    const val CARSI_SOURCE_ID: String = "carsi-idp"

    private val DERIVED_DATABASE = Regex("^campus-db-(\\d+)$")

    fun resolve(
        school: CampusSchoolSelection?,
        sources: List<CampusSource>,
    ): CampusLoginTarget? {
        val labels = sources.associate { it.id to it.label }
        fun candidate(
            rawUrl: String,
            sourceId: String,
            fallbackLabel: String,
            reason: String,
        ): CampusLoginTarget? {
            val url = CampusLinks.stripPlaceholder(rawUrl)
            if (url.isEmpty() || CampusOrigins.parse(url) == null) return null
            val label = labels[sourceId].orEmpty().ifBlank { fallbackLabel }
            return CampusLoginTarget(url = url, sourceId = sourceId, label = label, reason = reason)
        }

        school?.vpnLogin?.takeIf { it.isNotBlank() }?.let { login ->
            candidate(login, LOGIN_SOURCE_ID, "学校 WebVPN", "学校 WebVPN 登录页（mfa/SSO 在窗口内完成）")
                ?.let { return it }
        }
        school?.carsiIdp?.takeIf { it.isNotBlank() }?.let { idp ->
            candidate(idp, CARSI_SOURCE_ID, "学校 CARSI", "学校 CARSI 身份认证页（机构登录在窗口内完成）")
                ?.let { return it }
        }

        val templates = school?.templates.orEmpty().entries
            .sortedWith(compareBy<Map.Entry<String, String>> { derivedIndex(it.key) }.thenBy { it.key })
        for (entry in templates) {
            candidate(
                entry.value,
                entry.key,
                entry.key,
                "学校派生的数据库入口（${entry.key}）",
            )?.let { return it }
        }

        val entries = school?.entries.orEmpty().entries.sortedBy { it.key }
        for (entry in entries) {
            candidate(entry.value, entry.key, entry.key, "学校派生的数据库入口（${entry.key}）")
                ?.let { return it }
        }

        val catalogue = sources.sortedWith(
            compareBy<CampusSource> { if (it.manual) 1 else 0 }.thenBy { it.id },
        )
        for (source in catalogue) {
            candidate(source.searchUrl, source.id, source.label, "校园源目录里的通用检索页")
                ?.let { return it }
        }
        return null
    }

    private fun derivedIndex(key: String): Int =
        DERIVED_DATABASE.find(key)?.groupValues?.getOrNull(1)?.toIntOrNull() ?: Int.MAX_VALUE
}

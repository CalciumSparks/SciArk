package com.sciark.android.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * M2.3.0 纯逻辑测试：来源白名单、会话编解码、确认状态机、退出与入口推导。
 * 不依赖 Android 框架，因此可以直接在 JVM 上跑。
 */
class CampusSessionTest {

    private val json = Json { ignoreUnknownKeys = false }

    private fun school(
        vpnLogin: String = "",
        templates: Map<String, String> = emptyMap(),
        entries: Map<String, String> = emptyMap(),
        roots: List<String> = listOf("tsinghua.edu.cn"),
    ): CampusSchoolSelection = CampusSchoolSelection(
        name = "清华大学",
        roots = roots,
        vpnHost = "wvpn.tsinghua.edu.cn",
        vpnType = "webvpn",
        vpnLogin = vpnLogin,
        carsiIdp = "",
        templates = templates,
        entries = entries,
        derivedAt = "2026-11-22T10:00:00Z",
    )

    private fun probe(
        url: String,
        loginWall: Boolean = false,
        captcha: Boolean = false,
    ): CampusPageProbe = CampusPageProbe(
        url = url,
        title = "清华大学图书馆",
        source = "campus-db-2",
        platformId = "",
        loginWall = loginWall,
        captcha = captcha,
        capturedAt = "2026-11-22T10:00:00Z",
    )

    private fun authenticated(origin: String = "https://kns.cnki.net"): CampusSessionRecord =
        CampusSessionRecord(
            state = CampusSessionState.AUTHENTICATED,
            origin = origin,
            sourceId = "campus-cnki",
            lastCheckedAt = "2026-11-22T09:00:00Z",
        )

    // -------------------- 来源白名单 --------------------

    @Test
    fun allowlistAllowsExactHostAndSubdomains() {
        val allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/kns8s/defaultresult/index?kw={q}"))
        assertTrue(allowlist.allows("https://kns.cnki.net/"))
        assertTrue(allowlist.allows("http://kns.cnki.net/"))
        assertTrue(allowlist.allows("https://m.kns.cnki.net/portal"))
        assertFalse(allowlist.allows("https://www.cnki.net/"))
        assertFalse(allowlist.allows("https://kns.cnki.net.evil.example/"))
        assertFalse(allowlist.allows("https://evil-kns.cnki.net/"))
        assertFalse(allowlist.allows("https://kns.cnki.net@evil.example/"))
        assertFalse(allowlist.allows("javascript:alert(1)"))
        assertFalse(allowlist.allows(""))
    }

    @Test
    fun allowlistUsesNormalizedOriginAndKeepsDisplayEntries() {
        val allowlist = CampusOriginAllowlist.of(
            listOf(
                "https://KNS.CNKI.NET:443/path?token=secret#frag",
                "https://wvpn.tsinghua.edu.cn:8443/",
                "ftp://files.example/",
                "not a url",
            ),
        )
        assertEquals(listOf("https://kns.cnki.net", "https://wvpn.tsinghua.edu.cn:8443"), allowlist.entries)
        assertTrue(allowlist.allows("https://wvpn.tsinghua.edu.cn:9443/login"))
        assertFalse(CampusOriginAllowlist.EMPTY.allows("https://kns.cnki.net/"))
        assertTrue(CampusOriginAllowlist.EMPTY.isEmpty)
    }

    @Test
    fun allowlistFromCampusCoversVpnRootsTemplatesEntriesAndCatalogue() {
        val school = school(
            vpnLogin = "https://wvpn.tsinghua.edu.cn/login",
            templates = mapOf("campus-db-2" to "https://www.sciencedirect.com/search?qs={q}"),
            entries = mapOf("entry-lib" to "https://lib.tsinghua.edu.cn/"),
        )
        val sources = listOf(
            CampusSource(id = "campus-cnki", label = "CNKI", searchUrl = "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}"),
            CampusSource(id = "campus-db-1", label = "Web of Science", searchUrl = "https://www.webofscience.com/wos/woscc/basic-search", manual = true),
        )
        val allowlist = CampusOriginAllowlist.fromCampus(sources, school)
        assertTrue(allowlist.allows("https://wvpn.tsinghua.edu.cn/login"))
        assertTrue(allowlist.allows("https://tsinghua.edu.cn/"))
        assertTrue(allowlist.allows("https://www.sciencedirect.com/search?qs=oxide"))
        assertTrue(allowlist.allows("https://lib.tsinghua.edu.cn/"))
        assertTrue(allowlist.allows("https://kns.cnki.net/kns8s/defaultresult/index?kw=oxide"))
        assertTrue(allowlist.allows("https://www.webofscience.com/wos/woscc/basic-search"))
        assertTrue(allowlist.entries.size >= 6)
        assertTrue(allowlist.displayEntries.size >= 6)
    }

    @Test
    fun blockMessageIsChineseAndNamesBlockedHost() {
        val allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/", "https://wvpn.tsinghua.edu.cn/"))
        val message = allowlist.blockMessage("https://evil.example/phish?token=secret")
        assertTrue(message.startsWith("已拦截站外跳转"))
        assertTrue(message.contains("evil.example"))
        assertTrue(message.contains("2 个来源"))
        assertFalse(message.contains("token=secret"))
    }

    // -------------------- 会话编解码 --------------------

    @Test
    fun codecWritesExactlyFourContractKeys() {
        val encoded = CampusSessionCodec.encode(authenticated())
        val objectKeys = json.parseToJsonElement(encoded).jsonObject.keys
        assertEquals(setOf("state", "origin", "sourceId", "lastCheckedAt"), objectKeys)
        assertEquals("authenticated", json.parseToJsonElement(encoded).jsonObject["state"]?.jsonPrimitive?.content)
        assertEquals(authenticated(), CampusSessionCodec.decode(encoded))
    }

    @Test
    fun codecRejectsTamperedOrUnknownRecords() {
        assertNull(CampusSessionCodec.decode(null))
        assertNull(CampusSessionCodec.decode(""))
        assertNull(CampusSessionCodec.decode("not-json"))
        assertNull(
            CampusSessionCodec.decode(
                """{"state":"authenticated","origin":"https://kns.cnki.net","sourceId":"campus-cnki","lastCheckedAt":"2026-11-22T09:00:00Z","cookie":"secret"}""",
            ),
        )
        assertNull(
            CampusSessionCodec.decode(
                """{"state":"signed_in","origin":"https://kns.cnki.net","sourceId":"","lastCheckedAt":""}""",
            ),
        )
        assertNull(
            CampusSessionCodec.decode(
                """{"state":"authenticated","origin":"","sourceId":"","lastCheckedAt":""}""",
            ),
        )
        assertNull(
            CampusSessionCodec.decode(
                """{"state":"authenticated","origin":"https://user:pass@kns.cnki.net","sourceId":"","lastCheckedAt":""}""",
            ),
        )
    }

    @Test
    fun codecTruncatesOverlongFieldsInsteadOfPersistingThem() {
        val encoded = CampusSessionCodec.encode(
            CampusSessionRecord(
                state = CampusSessionState.AUTHENTICATED,
                origin = "https://kns.cnki.net/very/long/path",
                sourceId = "x".repeat(200),
                lastCheckedAt = "2026-11-22T09:00:00Z",
            ),
        )
        val decoded = CampusSessionCodec.decode(encoded)
        assertNotNull(decoded)
        assertEquals("https://kns.cnki.net", decoded?.origin)
        assertEquals(CampusSessionCodec.MAX_SOURCE_ID, decoded?.sourceId?.length ?: -1)
    }

    @Test
    fun originsNormalizeAwayPathQueryAndCredentials() {
        assertEquals("https://kns.cnki.net", CampusOrigins.originOf("https://KNS.cnki.net:443/path?token=secret#x"))
        assertEquals("https://wvpn.tsinghua.edu.cn:8443", CampusOrigins.originOf("https://wvpn.tsinghua.edu.cn:8443/login"))
        assertEquals("", CampusOrigins.originOf("https://user:pass@kns.cnki.net/"))
        assertEquals("", CampusOrigins.originOf("ftp://kns.cnki.net/"))
        assertEquals("", CampusOrigins.originOf(""))
        assertEquals("kns.cnki.net", CampusOrigins.hostOf("https://KNS.cnki.net/path"))
    }

    // -------------------- 「我已登录」状态机 --------------------

    @Test
    fun confirmRefusesWithoutProbeAndKeepsState() {
        val outcome = CampusSessionRules.confirm(
            probe = null,
            pageUrl = "https://kns.cnki.net/",
            sourceId = "campus-cnki",
            allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
            previous = CampusSessionRecord(),
            nowIso = "2026-11-22T10:00:00Z",
        )
        assertTrue(outcome is CampusConfirmOutcome.Refused)
        assertEquals(CampusSessionState.UNAUTHENTICATED, outcome.record.state)
        assertTrue(outcome.message.contains("无法确认登录"))
    }

    @Test
    fun confirmRefusesWhenPageOrProbeOriginIsOffAllowlist() {
        val allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/"))
        val offPage = CampusSessionRules.confirm(
            probe = probe("https://kns.cnki.net/"),
            pageUrl = "https://evil.example/",
            sourceId = "campus-cnki",
            allowlist = allowlist,
            previous = CampusSessionRecord(),
        )
        assertTrue(offPage is CampusConfirmOutcome.Refused)
        assertTrue(offPage.message.contains("不在校园白名单内"))

        val offProbe = CampusSessionRules.confirm(
            probe = probe("https://evil.example/landing"),
            pageUrl = "https://kns.cnki.net/",
            sourceId = "campus-cnki",
            allowlist = allowlist,
            previous = CampusSessionRecord(),
        )
        assertTrue(offProbe is CampusConfirmOutcome.Refused)
        assertTrue(offProbe.message.contains("真实地址"))
    }

    @Test
    fun confirmRefusesProbeWithoutRealUrl() {
        val outcome = CampusSessionRules.confirm(
            probe = probe(""),
            pageUrl = "https://kns.cnki.net/",
            sourceId = "campus-cnki",
            allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
            previous = CampusSessionRecord(),
        )
        assertTrue(outcome is CampusConfirmOutcome.Refused)
        assertTrue(outcome.message.contains("真实地址"))
    }

    @Test
    fun loginWallAndCaptchaProduceBlockedWithoutRecordingLogin() {
        val allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/"))
        val loginWall = CampusSessionRules.confirm(
            probe = probe("https://kns.cnki.net/login", loginWall = true),
            pageUrl = "https://kns.cnki.net/login",
            sourceId = "campus-cnki",
            allowlist = allowlist,
            previous = CampusSessionRecord(),
        )
        val wallRefused = loginWall as CampusConfirmOutcome.Refused
        assertEquals(CampusSessionState.BLOCKED, wallRefused.state)
        assertEquals(CampusSessionState.UNAUTHENTICATED, wallRefused.record.state)

        val captcha = CampusSessionRules.confirm(
            probe = probe("https://kns.cnki.net/verify", captcha = true),
            pageUrl = "https://kns.cnki.net/verify",
            sourceId = "campus-cnki",
            allowlist = allowlist,
            previous = CampusSessionRecord(),
        )
        val captchaRefused = captcha as CampusConfirmOutcome.Refused
        assertEquals(CampusSessionState.BLOCKED, captchaRefused.state)
        assertEquals(CampusSessionState.UNAUTHENTICATED, captchaRefused.record.state)
    }

    @Test
    fun existingSessionDowngradesToExpiredWhenPageIsBlocked() {
        val previous = authenticated()
        val outcome = CampusSessionRules.confirm(
            probe = probe("https://kns.cnki.net/login", loginWall = true),
            pageUrl = "https://kns.cnki.net/login",
            sourceId = "campus-cnki",
            allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
            previous = previous,
        )
        val refused = outcome as CampusConfirmOutcome.Refused
        assertEquals(CampusSessionState.EXPIRED, refused.state)
        assertEquals(CampusSessionState.EXPIRED, refused.record.state)
        assertTrue(refused.message.contains("已过期"))
    }

    @Test
    fun confirmRecordsAuthenticatedOnlyOnAllowedLandingPage() {
        val outcome = CampusSessionRules.confirm(
            probe = probe("https://kns.cnki.net/kns8s/defaultresult/index?kw=oxide"),
            pageUrl = "https://kns.cnki.net/kns8s/defaultresult/index?kw=oxide",
            sourceId = "campus-cnki",
            allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
            previous = CampusSessionRecord(state = CampusSessionState.EXPIRED, origin = "https://old.example"),
            nowIso = "2026-11-22T10:00:00Z",
        )
        assertTrue(outcome is CampusConfirmOutcome.Confirmed)
        val record = outcome.record
        assertEquals(CampusSessionState.AUTHENTICATED, record.state)
        assertEquals("https://kns.cnki.net", record.origin)
        assertEquals("campus-cnki", record.sourceId)
        assertEquals("2026-11-22T10:00:00Z", record.lastCheckedAt)
        assertFalse(record.origin.contains("oxide"))
    }

    // -------------------- 过期核对 / 退出 --------------------

    @Test
    fun reconcileExpiresWhenRecordedOriginLeavesAllowlist() {
        val expired = CampusSessionRules.reconcile(
            authenticated(),
            CampusOriginAllowlist.of(listOf("https://wvpn.tsinghua.edu.cn/")),
        )
        assertEquals(CampusSessionState.EXPIRED, expired.state)
        assertEquals("https://kns.cnki.net", expired.origin)

        val kept = CampusSessionRules.reconcile(
            authenticated(),
            CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
        )
        assertEquals(authenticated(), kept)
    }

    @Test
    fun reconcileTrustsDirectoryWhenAllowlistIsEmpty() {
        assertEquals(authenticated(), CampusSessionRules.reconcile(authenticated(), CampusOriginAllowlist.EMPTY))
        assertEquals(
            CampusSessionRecord(),
            CampusSessionRules.reconcile(CampusSessionRecord(), CampusOriginAllowlist.EMPTY),
        )
    }

    @Test
    fun reconcileForDisplayWaitsUntilTheAllowlistIsReady() {
        // 冷启动时校园源目录常先于学校读取完成；此时白名单里还没有学校派生的 WebVPN 主机，
        // 不能把记录降级，否则正常会话会在下一次启动时被误写成「已过期」。
        val partial = CampusOriginAllowlist.of(listOf("https://wvpn.qust.edu.cn/"))

        val waiting = CampusSessionRules.reconcileForDisplay(
            record = authenticated(),
            allowlist = partial,
            allowlistReady = false,
        )
        assertEquals(authenticated(), waiting)

        val ready = CampusSessionRules.reconcileForDisplay(
            record = authenticated(),
            allowlist = partial,
            allowlistReady = true,
        )
        assertEquals(CampusSessionState.EXPIRED, ready.state)
        assertEquals("https://kns.cnki.net", ready.origin)

        val allowed = CampusSessionRules.reconcileForDisplay(
            record = authenticated(),
            allowlist = CampusOriginAllowlist.of(listOf("https://kns.cnki.net/")),
            allowlistReady = true,
        )
        assertEquals(authenticated(), allowed)
    }

    @Test
    fun expireIfStaleUsesTheEightHourWindow() {
        val fresh = CampusSessionRecord(
            state = CampusSessionState.AUTHENTICATED,
            origin = "https://wvpn.qust.edu.cn",
            sourceId = "campus-login",
            lastCheckedAt = "2026-11-24T00:00:00Z",
        )

        // 7 小时内仍算已登录；超过 8 小时只降级展示，不动来源与时间。
        assertEquals(fresh, CampusSessionRules.expireIfStale(fresh, "2026-11-24T07:00:00Z"))
        val expired = CampusSessionRules.expireIfStale(fresh, "2026-11-24T09:00:00Z")
        assertEquals(CampusSessionState.EXPIRED, expired.state)
        assertEquals("https://wvpn.qust.edu.cn", expired.origin)
        assertEquals("2026-11-24T00:00:00Z", expired.lastCheckedAt)

        // 坏时间戳不能长期冒充「已登录」；非已登录状态保持原样。
        assertEquals(
            CampusSessionState.EXPIRED,
            CampusSessionRules.expireIfStale(fresh.copy(lastCheckedAt = "not-a-time"), "2026-11-24T07:00:00Z").state,
        )
        assertEquals(
            CampusSessionRecord(),
            CampusSessionRules.expireIfStale(CampusSessionRecord(), "2026-11-24T07:00:00Z"),
        )
    }

    @Test
    fun staleMessageExplainsTheWindowAndTime() {
        val message = CampusSessionRules.staleMessage("https://wvpn.qust.edu.cn", "2026-11-23T21:02:19.589737Z")
        assertTrue(message.contains("8 小时"))
        assertTrue(message.contains("2026-11-23 21:02:19"))
        assertTrue(message.contains("https://wvpn.qust.edu.cn"))
        assertTrue(message.contains("重新登录"))
    }

    @Test
    fun logoutClearsRecordAndExpiredMessageDoesNotLeakSecrets() {
        assertEquals(CampusSessionRecord(), CampusSessionRules.logout())
        val message = CampusSessionRules.expiredMessage("https://kns.cnki.net")
        assertTrue(message.contains("已过期"))
        assertTrue(message.contains("https://kns.cnki.net"))
    }

    // -------------------- 「在应用内登录」入口 --------------------

    @Test
    fun loginEntryPrefersSchoolWebVpnLogin() {
        val school = school(
            vpnLogin = "https://wvpn.tsinghua.edu.cn/login",
            templates = mapOf("campus-db-2" to "https://www.sciencedirect.com/search?qs={q}"),
        )
        val target = CampusLoginEntry.resolve(school, emptyList())
        assertNotNull(target)
        assertEquals("https://wvpn.tsinghua.edu.cn/login", target?.url)
        assertEquals(CampusLoginEntry.LOGIN_SOURCE_ID, target?.sourceId)
    }

    @Test
    fun loginEntryPicksDerivedDatabasesInNumericOrderThenCatalogue() {
        val school = school(
            templates = mapOf(
                "campus-db-10" to "https://www.webofscience.com/wos/woscc/basic-search",
                "campus-db-2" to "https://www.sciencedirect.com/search?qs={q}",
                "campus-cnki" to "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}",
            ),
        )
        val target = CampusLoginEntry.resolve(school, emptyList())
        // 模板里的 {q} 占位符在打开前会被剥离，入口推导同样按剥离后的地址校验。
        assertEquals("https://www.sciencedirect.com/search?qs=", target?.url)
        assertEquals("campus-db-2", target?.sourceId)

        val catalogue = listOf(
            CampusSource(id = "campus-db-3", label = "SciFinder", searchUrl = "", manual = true),
            CampusSource(id = "campus-cnki", label = "CNKI", searchUrl = "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}"),
        )
        val fallback = CampusLoginEntry.resolve(null, catalogue)
        assertEquals("campus-cnki", fallback?.sourceId)
        assertTrue(fallback?.reason.orEmpty().contains("校园源目录"))
    }

    @Test
    fun loginEntrySkipsPlaceholderOnlyTemplatesAndBlankCatalogue() {
        val school = school(
            templates = mapOf("campus-db-2" to "{q}"),
            entries = mapOf("entry-lib" to "https://lib.tsinghua.edu.cn/"),
        )
        val target = CampusLoginEntry.resolve(school, emptyList())
        assertEquals("https://lib.tsinghua.edu.cn/", target?.url)
        assertEquals("entry-lib", target?.sourceId)
        assertNull(CampusLoginEntry.resolve(null, emptyList()))
    }

    // -------------------- 界面状态 --------------------

    @Test
    fun sessionStateLabelsAreHonestChinese() {
        assertEquals("未登录", CampusSessionState.label(CampusSessionState.UNAUTHENTICATED))
        assertEquals("已登录", CampusSessionState.label(CampusSessionState.AUTHENTICATED))
        assertEquals("已过期", CampusSessionState.label(CampusSessionState.EXPIRED))
        assertEquals("被拦截", CampusSessionState.label(CampusSessionState.BLOCKED))
    }

    @Test
    fun uiStateLetsBlockedResultOverrideTheStoredRecord() {
        val blocked = CampusSessionUiState(
            record = authenticated(),
            blocked = true,
            blockedMessage = "当前页面是登录墙或验证码",
        )
        assertEquals(CampusSessionState.BLOCKED, blocked.state)
        assertEquals("被拦截", blocked.stateLabel)
        assertFalse(blocked.isAuthenticated)
        assertTrue(blocked.detail.contains("https://kns.cnki.net"))

        val signedIn = CampusSessionUiState(record = authenticated())
        assertTrue(signedIn.isAuthenticated)
        assertEquals("https://kns.cnki.net", signedIn.origin)
    }
}

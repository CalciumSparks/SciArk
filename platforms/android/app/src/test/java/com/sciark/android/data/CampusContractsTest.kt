package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * M2.4/M2.5 Android 端映射测试：页面桥原始值解析、WebVPN 模板选路、
 * `papers.import` 记录映射，以及 ProjectRepository 的方法路由。
 * 这些测试不依赖 JNI，可在 JVM 上直接运行。
 */
class CampusContractsTest {

    // ------------------------------------------------------------------
    // 页面桥解析
    // ------------------------------------------------------------------

    @Test
    fun decodeJsValueUnwrapsDoubleEncodedJson() {
        val doubleEncoded = "\"{\\\"url\\\":\\\"https://example.org/a\\\"}\""
        val element = CampusPageBridge.decodeJsValue(doubleEncoded)
        assertEquals("https://example.org/a", element?.jsonObject?.get("url")?.jsonPrimitive?.content)

        assertNull(CampusPageBridge.decodeJsValue(null))
        assertNull(CampusPageBridge.decodeJsValue(""))
        assertNull(CampusPageBridge.decodeJsValue("null"))
    }

    @Test
    fun probeIsSanitizedToContractLimits() {
        val text = "文献 ".repeat(4000)
        val forms = (1..12).joinToString(",") {
            """{"selector":"#f$it","action":"/s","method":"POST","inputs":[]}"""
        }
        val candidates = (1..10).joinToString(",") {
            """{"selector":".c$it","count":$it,"sampleTitles":["标题$it"]}"""
        }
        val raw = """{"url":" https://kns.cnki.net/x ","title":"检索","loginWall":true,"captcha":false,"forms":[$forms],"candidates":[$candidates],"text":"$text"}"""

        val probe = CampusPageBridge.parseProbe(raw, "campus-db-12", "cnki", "2026-11-22T00:00:00Z")

        assertEquals("https://kns.cnki.net/x", probe.url)
        assertEquals("campus-db-12", probe.source)
        assertEquals("cnki", probe.platformId)
        assertEquals("2026-11-22T00:00:00Z", probe.capturedAt)
        assertTrue(probe.loginWall)
        assertEquals(CampusPageBridge.MAX_FORMS, probe.forms.size)
        assertEquals(CampusPageBridge.MAX_CANDIDATES, probe.candidates.size)
        assertTrue(probe.text.length <= CampusPageBridge.MAX_PAGE_TEXT)
    }

    @Test
    fun probeWithoutPayloadRaisesBridgeError() {
        try {
            CampusPageBridge.parseProbe(null, "campus-db-1", "")
            fail("expected CoreException")
        } catch (e: CoreException) {
            assertEquals("bridge_error", e.code)
            assertTrue(e.message.orEmpty().contains("没有返回结果"))
        }
    }

    @Test
    fun extractMapsRecordsAndDropsDuplicates() {
        val raw = """
            {"url":"https://kns.cnki.net/result","title":"检索结果","extraction":"dom","records":[
              {"title":" 城市通风廊道研究 ","authors":[" 张三 ","","张三"],"year":2024,"venue":"城市规划","doi":"10.1000/a","abstract":" 摘要正文 ","url":"https://x/1"},
              {"title":"第二篇","authors":[],"year":0,"venue":"","doi":"","abstract":"","url":""},
              {"title":"第二篇","authors":[],"year":2019,"venue":"","doi":"","abstract":"","url":""},
              {"title":"   ","authors":[],"year":2020,"venue":"","doi":"","abstract":"","url":""}
            ],"warning":""}
        """.trimIndent()

        val result = CampusPageBridge.parseExtract(raw)
        assertEquals("dom", result.extraction)
        assertEquals(4, result.records.size)

        val records = CampusPageBridge.toPaperRecords(result)
        assertEquals(2, records.size)
        assertEquals("城市通风廊道研究", records[0].title)
        assertEquals(listOf("张三"), records[0].authors)
        assertEquals(2024L, records[0].year)
        assertEquals("10.1000/a", records[0].doi)
        assertEquals("摘要正文", records[0].abstractText)
        assertEquals("campus", records[0].source)
        // 年份 0 按未知处理，标题去重时保留首次出现的记录。
        assertNull(records[1].year)
        assertNull(records[1].doi)
        assertNull(records[1].url)
    }

    @Test
    fun extractSummaryPrefersWarningWhenEmpty() {
        val empty = CampusPageBridge.parseExtract(
            """{"url":"https://x","title":"登录","extraction":"none","records":[],"warning":"当前页面看起来是登录页"}""",
        )
        assertEquals("当前页面看起来是登录页", CampusPageBridge.extractSummary(empty))
        assertEquals(
            CampusPageBridge.EMPTY_EXTRACT_HINT,
            CampusPageBridge.extractSummary(empty.copy(warning = "")),
        )
    }

    // ------------------------------------------------------------------
    // 模板选路与地址规范化
    // ------------------------------------------------------------------

    @Test
    fun linksResolvePrefersDerivedTemplateAndStripsPlaceholder() {
        val templates = mapOf("campus-db-12" to "https://wvpn.qust.edu.cn/https/kns.cnki.net/kns8s?kw={q}")
        assertEquals(
            "https://wvpn.qust.edu.cn/https/kns.cnki.net/kns8s?kw=",
            CampusLinks.resolve("campus-db-12", templates, "https://kns.cnki.net"),
        )
        assertEquals(
            "https://kns.cnki.net",
            CampusLinks.resolve("campus-db-1", templates, "https://kns.cnki.net"),
        )
        assertTrue(CampusLinks.hasTemplate("campus-db-12", templates))
        assertEquals("https://example.org", CampusLinks.normalizeAddress("example.org"))
        assertEquals("http://example.org", CampusLinks.normalizeAddress("http://example.org"))
    }

    @Test
    fun schemaSanitizeTrimsSelectorsToContractLimit() {
        val long = "d".repeat(500)
        val schema = CampusPageSchema(itemSelector = "  $long  ", notes = " 备注 ")
        val sanitized = CampusPageBridge.sanitizeSchema(schema)
        assertEquals(CampusPageBridge.MAX_SELECTOR, sanitized.itemSelector.length)
        assertEquals("备注", sanitized.notes)
    }

    // ------------------------------------------------------------------
    // ProjectRepository 路由
    // ------------------------------------------------------------------

    @Test
    fun searchCampusSchoolsRoutesQueryAndLimit() {
        val core = FakeCore { method, params ->
            assertEquals("campus.searchSchools", method)
            assertEquals("青岛科技", params["query"]?.jsonPrimitive?.content)
            // 入参 limit=999 由参数构造器夹到内核上限 200。
            assertEquals(200, params["limit"]?.jsonPrimitive?.content?.toInt())
            """
            {"query":"青岛科技","total":1,"schools":[
              {"name":"青岛科技大学","roots":["qust.edu.cn"],"vpnHost":"wvpn.qust.edu.cn",
               "vpnProduct":"网瑞达 WebVPN (wengine)","carsiIdp":"https://idp.qust.edu.cn/idp/shibboleth",
               "entryCount":30,"access":"webvpn"}
            ]}
            """.trimIndent()
        }
        val result = ProjectRepository(core = core).searchCampusSchools("  青岛科技  ", limit = 999)

        assertEquals(1, result.total)
        assertEquals("青岛科技大学", result.schools.single().name)
        assertEquals("wvpn.qust.edu.cn", result.schools.single().vpnHost)
        assertEquals(30, result.schools.single().entryCount)
        assertEquals("webvpn", result.schools.single().access)
    }

    @Test
    fun applyCampusSchoolParsesSelectionTemplates() {
        val core = FakeCore { method, params ->
            assertEquals("campus.applySchool", method)
            assertEquals("青岛科技大学", params["name"]?.jsonPrimitive?.content)
            """
            {"school":{"name":"青岛科技大学","roots":["qust.edu.cn"],"vpnHost":"wvpn.qust.edu.cn",
              "vpnType":"rdvpn","vpnLogin":"https://wvpn.qust.edu.cn/login",
              "carsiIdp":"https://idp.qust.edu.cn/idp/shibboleth",
              "templates":{"campus-db-12":"https://wvpn.qust.edu.cn/https/kns.cnki.net?kw={q}"},
              "entries":{"campus-db-12":"https://kns.cnki.net"},"derivedAt":"2026-11-22T00:00:00Z"},
             "settings":{}}
            """.trimIndent()
        }
        val applied = ProjectRepository(core = core).applyCampusSchool("青岛科技大学")

        assertEquals("青岛科技大学", applied.school.name)
        assertEquals("rdvpn", applied.school.vpnType)
        assertEquals(
            "https://wvpn.qust.edu.cn/https/kns.cnki.net?kw={q}",
            applied.school.templates["campus-db-12"],
        )
    }

    @Test
    fun selectedCampusSchoolAllowsNull() {
        val core = FakeCore { method, _ ->
            assertEquals("campus.selectedSchool", method)
            """{"school":null}"""
        }
        val selected = ProjectRepository(core = core).selectedCampusSchool()
        assertNull(selected.school)
    }

    @Test
    fun clearUsesCampusClearSchoolMethod() {
        val core = FakeCore { method, _ ->
            assertEquals("campus.clearSchool", method)
            "{}"
        }
        val result = ProjectRepository(core = core).clearCampusSchool()
        assertEquals("{}", result.toString())
    }

    @Test
    fun proposePageSchemaSendsProbeAndParsesConfidence() {
        val core = FakeCore { method, params ->
            assertEquals("campus.proposePageSchema", method)
            val probe = params["probe"]!!.jsonObject
            assertEquals("https://kns.cnki.net/result", probe["url"]?.jsonPrimitive?.content)
            assertEquals("campus-db-12", probe["source"]?.jsonPrimitive?.content)
            """
            {"schema":{"id":"","school":"青岛科技大学","source":"campus-db-12","platformId":"cnki",
              "url":"https://kns.cnki.net/result","title":"检索结果",
              "queryInputSelector":"input#kw","submitSelector":"button.search",
              "itemSelector":".result-item","titleSelector":"a.title","linkSelector":"a.title",
              "authorsSelector":".author","yearSelector":".year","venueSelector":".venue",
              "abstractSelector":".abstract","nextPageSelector":"a.next",
              "generatedBy":"heuristic","confidence":0.62,"aiModel":"","capturedAt":"2026-11-22T00:00:00Z",
              "notes":"启发式规则"},
             "confidence":0.62,"notes":"共 2 个候选列表"}
            """.trimIndent()
        }
        val probe = CampusPageProbe(
            url = "https://kns.cnki.net/result",
            title = "检索结果",
            source = "campus-db-12",
            platformId = "cnki",
            capturedAt = "2026-11-22T00:00:00Z",
        )
        val proposed = ProjectRepository(core = core).proposeCampusPageSchema(probe)

        assertEquals(0.62, proposed.confidence, 0.0001)
        assertEquals("input#kw", proposed.schema.queryInputSelector)
        assertEquals("heuristic", proposed.schema.generatedBy)
        assertEquals("共 2 个候选列表", proposed.notes)
    }

    @Test
    fun pageSchemaCrudRoutesMethods() {
        val called = mutableListOf<String>()
        val core = FakeCore { method, _ ->
            called += method
            when (method) {
                "campus.pageSchemas" -> """{"schemas":[]}"""
                "campus.savePageSchema" -> """{"schema":{"id":"rule-1","source":"campus-db-12"},"schemas":[{"id":"rule-1"}]}"""
                "campus.deletePageSchema" -> """{"deleted":true,"schemas":[]}"""
                else -> error("unexpected method $method")
            }
        }
        val repository = ProjectRepository(core = core)

        assertTrue(repository.campusPageSchemas().schemas.isEmpty())
        val saved = repository.saveCampusPageSchema(CampusPageSchema(id = "rule-1", source = "campus-db-12"))
        assertEquals("rule-1", saved.schema.id)
        assertEquals(1, saved.schemas.size)
        assertTrue(repository.deleteCampusPageSchema(" rule-1 ").deleted)

        assertEquals(
            listOf("campus.pageSchemas", "campus.savePageSchema", "campus.deletePageSchema"),
            called,
        )
    }

    @Test
    fun searchParamsClampLimitAndTrimName() {
        assertEquals(200, CoreContract.campusSearchSchoolsParams("x", 999)["limit"]?.jsonPrimitive?.content?.toInt())
        assertEquals(1, CoreContract.campusSearchSchoolsParams("x", 0)["limit"]?.jsonPrimitive?.content?.toInt())
        assertEquals("某大学", CoreContract.campusApplySchoolParams("  某大学  ")["name"]?.jsonPrimitive?.content)
        assertEquals("rule-1", CoreContract.campusDeletePageSchemaParams(" rule-1 ")["id"]?.jsonPrimitive?.content)
    }

    /**
     * 真实案例：青岛科技大学 WebVPN 的 CAS 回跳地址带 `ticket=` JWT，
     * 加上 `path=` 再次转义后约 1.1 K 字符。旧的 2048 上限会让「我已登录」直接失败，
     * 这里把长地址锁进回归测试。
     */
    @Test
    fun campusOriginsKeepRealisticCasTicketUrls() {
        val ticket = "eyJhbGciOiJIUzI1NiJ9." + "A".repeat(2000) + ".c2ln"
        val longUrl =
            "https://wvpn.qust.edu.cn/https/77726476706e69737468656265737421e0f85388263c26416b1b9de29d51367b4195/" +
                "?path=https%3A%2F%2Fportal.qust.edu.cn%2Fmain.html%23%2F&redirect=true&ticket=" + ticket
        assertTrue(longUrl.length > 2048)
        assertEquals("https://wvpn.qust.edu.cn", CampusOrigins.originOf(longUrl))
        assertEquals("wvpn.qust.edu.cn", CampusOrigins.hostOf(longUrl))
        assertNull(CampusOrigins.parse("https://wvpn.qust.edu.cn/" + "a".repeat(CampusOrigins.MAX_URL_LENGTH)))
    }

    /** 只解析请求、按方法返回 `result` 的假内核；不经过 JNI。 */
    private class FakeCore(
        private val resultFor: (method: String, params: JsonObject) -> String,
    ) : SciArkCoreClient {
        override fun invoke(request: String): String {
            val envelope = CoreContract.json.parseToJsonElement(request).jsonObject
            val id = envelope["id"]?.jsonPrimitive?.content.orEmpty()
            val method = envelope["method"]?.jsonPrimitive?.content.orEmpty()
            val params = envelope["params"]?.jsonObject ?: JsonObject(emptyMap())
            return """{"id":"$id","ok":true,"result":${resultFor(method, params)}}"""
        }
    }
}

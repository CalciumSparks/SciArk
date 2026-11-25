package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class AiRefinementTest {

    private val probe = CampusPageProbe(
        url = "https://library.example.edu/search?q=graph",
        title = "馆藏检索 - 示例大学图书馆",
        source = "example",
        platformId = "example",
        forms = listOf(
            CampusPageForm(
                selector = "form#search",
                action = "/search",
                method = "get",
                inputs = listOf(
                    CampusPageFormInput("q", "text", "检索词", "input[name=q]"),
                    CampusPageFormInput("submit", "submit", "", "button[type=submit]"),
                ),
            ),
        ),
        candidates = listOf(
            CampusPageCandidate(
                selector = "ul.results > li",
                count = 10,
                sampleTitles = listOf("Graph Neural Networks", "Deep Learning", "Retrieval"),
            ),
        ),
        text = "这是页面正文，绝不能进入模型摘要：SECRET BODY TEXT",
        capturedAt = "2026-11-25T12:00:00Z",
    )

    private val heuristic = CampusPageSchema(
        id = "",
        school = "示例大学",
        source = "example",
        url = probe.url,
        title = probe.title,
        queryInputSelector = "input[name=q]",
        submitSelector = "button[type=submit]",
        itemSelector = "ul.results > li",
        titleSelector = "h3 a",
        generatedBy = "heuristic",
        confidence = 0.72,
        notes = "启发式：命中了 1 个检索表单。",
    )

    @Test
    fun `summary is strict json and never includes page text`() {
        val summary = AiRefinement.summaryJson(probe)
        assertFalse(summary.contains("SECRET BODY TEXT"))
        assertTrue(summary.contains("馆藏检索"))
        assertTrue(summary.contains("https://library.example.edu"))
        assertTrue(summary.contains("form#search"))
        assertTrue(summary.contains("ul.results > li"))
        assertTrue(summary.length <= AiRefinement.MAX_SUMMARY_CHARS)
        val parsed = CoreContract.json.parseToJsonElement(summary)
        assertNotNull(parsed)
    }

    @Test
    fun `summary caps forms candidates and sample titles`() {
        val huge = probe.copy(
            forms = (0 until 20).map { index ->
                CampusPageForm(selector = "form.f$index", inputs = emptyList())
            },
            candidates = (0 until 20).map { index ->
                CampusPageCandidate(
                    selector = "ul.c$index",
                    count = index,
                    sampleTitles = listOf("t1-$index", "t2-$index", "t3-$index", "t4-$index"),
                )
            },
        )
        val summary = AiRefinement.summaryJson(huge)
        val obj = CoreContract.json.parseToJsonElement(summary).let {
            it as kotlinx.serialization.json.JsonObject
        }
        val forms = obj["forms"] as kotlinx.serialization.json.JsonArray
        val candidates = obj["candidates"] as kotlinx.serialization.json.JsonArray
        assertTrue(forms.size <= AiRefinement.MAX_FORMS)
        assertTrue(candidates.size <= AiRefinement.MAX_CANDIDATES)
        candidates.forEach { candidate ->
            val titles = (candidate as kotlinx.serialization.json.JsonObject)["sampleTitles"]
                as kotlinx.serialization.json.JsonArray
            assertTrue(titles.size <= AiRefinement.MAX_SAMPLE_TITLES)
        }
        assertTrue(summary.length <= AiRefinement.MAX_SUMMARY_CHARS)
    }

    @Test
    fun `summary stays under limit for very large selectors`() {
        val huge = probe.copy(
            title = "T".repeat(300),
            url = "https://example.edu/" + "u".repeat(400),
            forms = (0 until 10).map { index ->
                CampusPageForm(
                    selector = "form." + "s$index".repeat(120),
                    action = "/a".repeat(200),
                    inputs = listOf(
                        CampusPageFormInput("q", "text", "", "input." + "x".repeat(300)),
                    ),
                )
            },
            candidates = (0 until 8).map { index ->
                CampusPageCandidate(
                    selector = "ul." + "c$index".repeat(120),
                    count = 99,
                    sampleTitles = listOf("A".repeat(300), "B".repeat(300), "C".repeat(300)),
                )
            },
        )
        val summary = AiRefinement.summaryJson(huge)
        assertTrue("summary length ${summary.length}", summary.length <= AiRefinement.MAX_SUMMARY_CHARS)
        assertNotNull(CoreContract.json.parseToJsonElement(summary))
    }

    @Test
    fun `apply keeps only selectors that appeared in the probe`() {
        val reply = """
            {"fields":{
              "queryInput":"input[name=q]",
              "submit":"button[type=submit]",
              "item":"ul.results > li",
              "title":"h3 a",
              "link":"#invented",
              "authors":"",
              "nextPage":"a.next"
            },"notes":"检索框与结果容器匹配。"}
        """.trimIndent()
        val result = AiRefinement.apply(reply, probe, heuristic, "stub-chat")
        assertEquals("input[name=q]", result.schema.queryInputSelector)
        assertEquals("ul.results > li", result.schema.itemSelector)
        assertEquals("h3 a", result.schema.titleSelector)
        // 编造的 #invented 被过滤，启发式值保留。
        assertEquals(heuristic.linkSelector, result.schema.linkSelector)
        // 未返回的字段同样保留启发式值。
        assertEquals(heuristic.authorsSelector, result.schema.authorsSelector)
        assertEquals("ai", result.schema.generatedBy)
        assertEquals("stub-chat", result.schema.aiModel)
        assertTrue(result.applied >= 3)
        assertTrue(result.rejected >= 1)
        assertTrue(result.missing >= 1)
        assertTrue(result.schema.notes.contains("AI："))
    }

    @Test
    fun `apply tolerates markdown fences and keeps heuristic on invalid selectors`() {
        val reply = "```json\n{\"fields\":{\"item\":\"div.not-in-probe\"},\"notes\":\"ok\"}\n```"
        val result = AiRefinement.apply(reply, probe, heuristic, "stub-chat")
        assertEquals(heuristic.itemSelector, result.schema.itemSelector)
        assertEquals(0, result.applied)
        assertEquals(1, result.rejected)
        assertEquals("ai", result.schema.generatedBy)
    }

    @Test
    fun `apply rejects replies without fields`() {
        try {
            AiRefinement.apply("pong from stub", probe, heuristic, "stub-chat")
            fail("expected AiRefinementException")
        } catch (e: AiRefinementException) {
            assertTrue(e.message!!.contains("JSON"))
        }
        try {
            AiRefinement.apply("{\"notes\":\"missing fields\"}", probe, heuristic, "stub-chat")
            fail("expected AiRefinementException")
        } catch (e: AiRefinementException) {
            assertTrue(e.message!!.contains("fields"))
        }
    }

    @Test
    fun `messages carry summary and system prompt`() {
        val messages = AiRefinement.messages(probe)
        assertEquals(2, messages.size)
        assertEquals("system", messages[0].role)
        assertTrue(messages[0].content.contains("fields"))
        assertEquals("user", messages[1].role)
        assertTrue(messages[1].content.contains("页面探针 JSON"))
        assertFalse(messages[1].content.contains("SECRET BODY TEXT"))
    }
}

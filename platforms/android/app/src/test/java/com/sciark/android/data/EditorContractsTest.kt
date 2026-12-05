package com.sciark.android.data

import com.sciark.android.ui.editorDiagnosticKindLabel
import com.sciark.android.ui.editorParagraphMeta
import com.sciark.android.ui.editorProvenanceCountsLabel
import com.sciark.android.ui.editorProvenanceLabel
import com.sciark.android.ui.editorSuggestionMeta
import com.sciark.android.ui.editorSuggestionSourceLabel
import com.sciark.android.ui.editorSuggestionStatusLabel
import com.sciark.android.ui.editorSuggestionsCountLabel
import com.sciark.android.ui.editorSeverityLabel
import com.sciark.android.ui.flaggedLabel
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EditorContractsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun `写作诊断解码段落与计数`() {
        val raw = """
            {
              "schema": "sciark-editor@1",
              "draftId": "draft-1",
              "sectionKey": "intro",
              "paragraphCount": 12,
              "flaggedCount": 2,
              "paragraphs": [
                {
                  "blockIndex": 3,
                  "chars": 186,
                  "sentenceCount": 5,
                  "excerpt": "本文旨在……",
                  "diagnostics": [
                    {
                      "kind": "long_sentence",
                      "severity": "warn",
                      "message": "句子超过 120 字",
                      "hint": "拆成两句"
                    }
                  ]
                }
              ]
            }
        """.trimIndent()
        val result = json.decodeFromString(EditorDiagnosticsResult.serializer(), raw)
        assertEquals("sciark-editor@1", result.schema)
        assertEquals("draft-1", result.draftId)
        assertEquals("intro", result.sectionKey)
        assertEquals(12, result.paragraphCount)
        assertEquals(2, result.flaggedCount)
        assertEquals(1, result.paragraphs.size)
        val paragraph = result.paragraphs.single()
        assertEquals(3, paragraph.blockIndex)
        assertEquals(186, paragraph.chars)
        assertEquals(5, paragraph.sentenceCount)
        assertEquals("本文旨在……", paragraph.excerpt)
        val diagnostic = paragraph.diagnostics.single()
        assertEquals("long_sentence", diagnostic.kind)
        assertEquals("warn", diagnostic.severity)
        assertEquals("句子超过 120 字", diagnostic.message)
        assertEquals("拆成两句", diagnostic.hint)
    }

    @Test
    fun `写作诊断缺字段与未知字段容错`() {
        val raw = """
            {
              "draftId": "draft-2",
              "paragraphs": [
                { "blockIndex": 2, "unknownField": true }
              ],
              "extra": "ignored"
            }
        """.trimIndent()
        val result = json.decodeFromString(EditorDiagnosticsResult.serializer(), raw)
        assertEquals("", result.schema)
        assertEquals("draft-2", result.draftId)
        assertEquals("", result.sectionKey)
        assertEquals(0, result.paragraphCount)
        assertEquals(0, result.flaggedCount)
        val paragraph = result.paragraphs.single()
        assertEquals(2, paragraph.blockIndex)
        assertEquals(0, paragraph.chars)
        assertEquals(0, paragraph.sentenceCount)
        assertEquals("", paragraph.excerpt)
        assertTrue(paragraph.diagnostics.isEmpty())

        val empty = json.decodeFromString(EditorDiagnosticsResult.serializer(), "{}")
        assertEquals(0, empty.paragraphCount)
        assertTrue(empty.paragraphs.isEmpty())
    }

    @Test
    fun `改写建议解码含已裁决时间与空值容错`() {
        val raw = """
            {
              "schema": "sciark-editor@1",
              "draftId": "draft-1",
              "total": 2,
              "suggestions": [
                {
                  "id": "sug-1",
                  "projectId": "proj-1",
                  "draftId": "draft-1",
                  "sectionKey": "intro",
                  "blockIndex": 4,
                  "baseHash": "abc12345deadbeef",
                  "originalText": "原文 A",
                  "proposedText": "改写 A",
                  "rationale": "更直接",
                  "source": "rule",
                  "status": "pending",
                  "createdAt": "2026-12-01T02:03:04Z",
                  "updatedAt": "2026-12-01T02:03:04Z"
                },
                {
                  "id": "sug-2",
                  "status": "accepted",
                  "decidedAt": "2026-12-02T05:06:07Z"
                }
              ]
            }
        """.trimIndent()
        val result = json.decodeFromString(EditorSuggestionsResult.serializer(), raw)
        assertEquals(2, result.total)
        assertEquals(2, result.suggestions.size)
        val first = result.suggestions[0]
        assertEquals("sug-1", first.id)
        assertEquals(4, first.blockIndex)
        assertEquals("abc12345deadbeef", first.baseHash)
        assertEquals("原文 A", first.originalText)
        assertEquals("改写 A", first.proposedText)
        assertEquals("rule", first.source)
        assertEquals("pending", first.status)
        assertNull(first.decidedAt)
        val second = result.suggestions[1]
        assertEquals("sug-2", second.id)
        assertEquals("", second.sectionKey)
        assertEquals(0, second.blockIndex)
        assertEquals("", second.originalText)
        assertNotNull(second.decidedAt)
        assertEquals("2026-12-02T05:06:07Z", second.decidedAt)

        val empty = json.decodeFromString(EditorSuggestionsResult.serializer(), "{}")
        assertEquals(0, empty.total)
        assertTrue(empty.suggestions.isEmpty())
    }

    @Test
    fun `溯源解码汇总与逐段记录`() {
        val raw = """
            {
              "schema": "sciark-editor@1",
              "draftId": "draft-1",
              "summary": {
                "paragraphs": 10,
                "aiDraft": 3,
                "humanEdited": 5,
                "mixed": 1,
                "acceptedSuggestion": 1,
                "untracked": 2
              },
              "paragraphs": [
                {
                  "sectionKey": "intro",
                  "blockIndex": 0,
                  "provenance": "ai_draft",
                  "updatedAt": "2026-12-01T10:00:00Z"
                }
              ]
            }
        """.trimIndent()
        val result = json.decodeFromString(ProvenanceResult.serializer(), raw)
        assertEquals("draft-1", result.draftId)
        assertEquals(10, result.summary.paragraphs)
        assertEquals(3, result.summary.aiDraft)
        assertEquals(5, result.summary.humanEdited)
        assertEquals(1, result.summary.mixed)
        assertEquals(1, result.summary.acceptedSuggestion)
        assertEquals(2, result.summary.untracked)
        val row = result.paragraphs.single()
        assertEquals("intro", row.sectionKey)
        assertEquals("ai_draft", row.provenance)

        val minimal = json.decodeFromString(ProvenanceResult.serializer(), """{"draftId":"d"}""")
        assertEquals(0, minimal.summary.aiDraft)
        assertEquals(0, minimal.summary.untracked)
        assertTrue(minimal.paragraphs.isEmpty())
    }

    @Test
    fun `诊断与建议中文标签映射`() {
        assertEquals("长句", editorDiagnosticKindLabel("long_sentence"))
        assertEquals("限定词堆叠", editorDiagnosticKindLabel("hedge_stack"))
        assertEquals("套语", editorDiagnosticKindLabel("stock_phrase"))
        assertEquals("三段式", editorDiagnosticKindLabel("list_of_three"))
        assertEquals("special_kind", editorDiagnosticKindLabel("special_kind"))

        assertEquals("提醒", editorSeverityLabel("warn"))
        assertEquals("提示", editorSeverityLabel("info"))

        assertEquals("待决定", editorSuggestionStatusLabel("pending"))
        assertEquals("已接受", editorSuggestionStatusLabel("accepted"))
        assertEquals("已拒绝", editorSuggestionStatusLabel("rejected"))
        assertEquals("已过期", editorSuggestionStatusLabel("stale"))
        assertEquals("规则", editorSuggestionSourceLabel("rule"))
        assertEquals("AI", editorSuggestionSourceLabel("ai"))
        assertEquals("人工", editorSuggestionSourceLabel("manual"))

        assertEquals("AI 初稿", editorProvenanceLabel("ai_draft"))
        assertEquals("人工修改", editorProvenanceLabel("human_edited"))
        assertEquals("人机混合", editorProvenanceLabel("mixed"))
        assertEquals("采纳建议", editorProvenanceLabel("accepted_suggestion"))
        assertEquals("未记录", editorProvenanceLabel(""))
    }

    @Test
    fun `诊断总览建议条数与段落元信息`() {
        assertEquals("共 12 段 · 标记 3 段", flaggedLabel(12, 3))
        assertEquals("共 12 段 · 未发现写法问题", flaggedLabel(12, 0))
        assertEquals("本章节没有正文段落", flaggedLabel(0, 0))
        assertEquals("共 4 段 · 标记 4 段", flaggedLabel(4, 9))

        assertEquals("共 4 条", editorSuggestionsCountLabel(4, 4))
        assertEquals("共 6 条 · 展示 4 条", editorSuggestionsCountLabel(6, 4))

        val paragraph = EditorParagraph(blockIndex = 2, chars = 186, sentenceCount = 5)
        assertEquals("第 3 段 · 186 字 · 5 句", editorParagraphMeta(paragraph))

        val suggestion = EditorSuggestion(
            sectionKey = "intro",
            blockIndex = 1,
            source = "ai",
            status = "pending",
        )
        assertEquals("intro · 第 2 段 · AI · 待决定", editorSuggestionMeta(suggestion))

        val summary = ProvenanceSummary(
            paragraphs = 10,
            aiDraft = 3,
            humanEdited = 5,
            mixed = 1,
            acceptedSuggestion = 1,
            untracked = 2,
        )
        assertEquals(
            "共 10 段 · AI 初稿 3 · 人工修改 5 · 人机混合 1 · 采纳建议 1 · 未记录 2",
            editorProvenanceCountsLabel(summary),
        )
    }

    @Test
    fun `M9 参数构造裁剪并省略空 status`() {
        val diagnostics = CoreContract.editorDiagnosticsParams(" proj ", " draft ", " intro ")
        assertEquals("proj", diagnostics["projectId"]?.jsonPrimitive?.content)
        assertEquals("draft", diagnostics["draftId"]?.jsonPrimitive?.content)
        assertEquals("intro", diagnostics["sectionKey"]?.jsonPrimitive?.content)

        val pending = CoreContract.editorListSuggestionsParams("proj", "draft", "pending")
        assertEquals("pending", pending["status"]?.jsonPrimitive?.content)
        assertEquals(50, pending["limit"]?.jsonPrimitive?.int)

        val unfiltered = CoreContract.editorListSuggestionsParams("proj", "draft", null)
        assertNull(unfiltered["status"])

        val blank = CoreContract.editorListSuggestionsParams("proj", "draft", "  ")
        assertNull(blank["status"])

        val clamped = CoreContract.editorListSuggestionsParams("proj", "draft", "pending", 1000)
        assertEquals(100, clamped["limit"]?.jsonPrimitive?.int)

        val provenance = CoreContract.editorProvenanceParams("proj", "draft")
        assertEquals("proj", provenance["projectId"]?.jsonPrimitive?.content)
        assertEquals("draft", provenance["draftId"]?.jsonPrimitive?.content)
    }
}

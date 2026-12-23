package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Focused coverage for the pure helpers behind the 0.25 reading archive UI. */
class ArchiveLabelsTest {

    @Test
    fun `formatFromFileName handles every supported extension case-insensitively`() {
        assertEquals(ArchiveLabels.FORMAT_PDF, ArchiveLabels.formatFromFileName("Paper.PDF"))
        assertEquals(ArchiveLabels.FORMAT_DOCX, ArchiveLabels.formatFromFileName("refs.docx"))
        assertEquals(ArchiveLabels.FORMAT_MD, ArchiveLabels.formatFromFileName("readme.md"))
        assertEquals(ArchiveLabels.FORMAT_MD, ArchiveLabels.formatFromFileName("guide.markdown"))
        assertEquals(ArchiveLabels.FORMAT_TXT, ArchiveLabels.formatFromFileName("notes.txt"))
        assertEquals(ArchiveLabels.FORMAT_BIBTEX, ArchiveLabels.formatFromFileName("library.bib"))
        assertEquals(ArchiveLabels.FORMAT_BIBTEX, ArchiveLabels.formatFromFileName("library.bibtex"))
        assertEquals(ArchiveLabels.FORMAT_RIS, ArchiveLabels.formatFromFileName("export.ris"))
        assertEquals(ArchiveLabels.FORMAT_TXT, ArchiveLabels.formatFromFileName("C:\\dir\\file.txt"))
        assertEquals(ArchiveLabels.FORMAT_PDF, ArchiveLabels.formatFromFileName("content://x/primary%3Adoc.pdf"))
    }

    @Test
    fun `formatFromFileName rejects unsupported or missing names`() {
        assertNull(ArchiveLabels.formatFromFileName("photo.png"))
        assertNull(ArchiveLabels.formatFromFileName("slides.pptx"))
        assertNull(ArchiveLabels.formatFromFileName(""))
        assertNull(ArchiveLabels.formatFromFileName("pdf"))
    }

    @Test
    fun `formatFromMime fallback covers contract mimes`() {
        assertEquals(ArchiveLabels.FORMAT_DOCX, ArchiveLabels.formatFromMime("application/vnd.openxmlformats-officedocument.wordprocessingml.document"))
        assertEquals(ArchiveLabels.FORMAT_BIBTEX, ArchiveLabels.formatFromMime("text/x-bibtex"))
        assertEquals(ArchiveLabels.FORMAT_RIS, ArchiveLabels.formatFromMime("application/x-research-info-systems"))
        assertNull(ArchiveLabels.formatFromMime("application/octet-stream"))
    }

    @Test
    fun `explain kinds validate against core accepted set`() {
        assertEquals(listOf("sentence", "term", "formula", "figure", "table"), AiTaskContracts.EXPLAIN_KINDS)
        AiTaskContracts.EXPLAIN_KINDS.forEach { kind ->
            assertEquals(true, AiTaskContracts.isExplainKind(kind))
            assertEquals(true, AiTaskContracts.isExplainKind(" ${kind.uppercase()} "))
        }
        assertEquals(false, AiTaskContracts.isExplainKind("diagram"))
        assertEquals(false, AiTaskContracts.isExplainKind(""))
        assertEquals("术语", ArchiveLabels.explainKindLabel("term"))
        assertEquals("unknowntype", ArchiveLabels.explainKindLabel("unknowntype"))
    }

    @Test
    fun `evidence diff reasons map to honest Chinese labels`() {
        val expected = mapOf(
            "exact_match" to "与原文一致",
            "quote_missing" to "摘录已不在原文段落中",
            "quote_changed" to "原文段落已变化，摘录不再精确匹配",
            "passage_missing" to "原段落已不存在（可能文献或索引已更新）",
            "passage_gone" to "原段落已不存在（可能文献或索引已更新）",
            "paper_missing" to "来源文献已不存在",
            "insufficient_context" to "原文上下文不足，无法定位",
            "empty_quote" to "摘录为空，无法比对",
            "" to "未提供原因",
            "future_reason" to "future_reason",
        )
        expected.forEach { (reason, label) ->
            assertEquals(label, ArchiveLabels.evidenceDiffReasonLabel(reason))
        }
    }

    @Test
    fun `parseTags also respects length and dedupe limits`() {
        val long = ArchiveLabels.parseTags("a".repeat(80) + ", " + "a".repeat(80))
        assertEquals(1, long.size)
        assertEquals(60, long.single().length)
        assertEquals(listOf("x", "y"), ArchiveLabels.parseTags("x，y；x"))
    }

    @Test
    fun `noteCitation handles unnamed blank notes`() {
        val text = ArchiveLabels.noteCitation(NoteDto(id = "", kind = "note"))
        assertEquals("【笔记】未命名资料", text)
    }
}

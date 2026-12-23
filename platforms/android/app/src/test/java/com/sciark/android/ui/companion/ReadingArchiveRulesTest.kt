package com.sciark.android.ui.companion

import com.sciark.android.data.CoreException
import com.sciark.android.data.ExplainEntryDto
import com.sciark.android.data.MaterialSnapshotMeta
import com.sciark.android.data.SearchHit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReadingArchiveRulesTest {

    private fun entry(sentence: String, passageId: String = "", paperId: String = "paper-1") = ExplainEntryDto(
        id = "x1",
        projectId = "p1",
        paperId = paperId,
        passageId = passageId,
        sentence = sentence,
        kind = "sentence",
        answer = "三档回答",
        verified = true,
    )

    private fun hit(passageId: String, text: String) = SearchHit(
        passageId = passageId,
        paperId = "paper-1",
        sourceType = "fulltext",
        sourceId = "src-1",
        ordinal = 1,
        text = text,
    )

    @Test
    fun `note draft validation checks title length and attachment requirements`() {
        assertNotNull(ReadingArchiveRules.validateNoteDraft(NoteEditorState(title = " ")))
        assertEquals(
            "标题不能超过 200 个字符",
            ReadingArchiveRules.validateNoteDraft(NoteEditorState(title = "a".repeat(201))),
        )
        assertNull(ReadingArchiveRules.validateNoteDraft(NoteEditorState(title = "标题", body = "正文")))
        // New screenshot/archive requires an attachment; plain note does not.
        assertNotNull(ReadingArchiveRules.validateNoteDraft(NoteEditorState(kind = "screenshot", title = "截图")))
        assertNotNull(ReadingArchiveRules.validateNoteDraft(NoteEditorState(kind = "archive", title = "归档")))
        assertNull(
            ReadingArchiveRules.validateNoteDraft(
                NoteEditorState(kind = "archive", title = "归档", sourcePath = "/cache/a.pdf"),
            ),
        )
        // Editing existing notes does not require re-picking the attachment.
        assertNull(
            ReadingArchiveRules.validateNoteDraft(
                NoteEditorState(id = "n1", kind = "archive", title = "已存在"),
            ),
        )
        assertEquals(
            "资料类型必须是笔记、截图或归档",
            ReadingArchiveRules.validateNoteDraft(NoteEditorState(kind = "other", title = "标题")),
        )
    }

    @Test
    fun `glossary draft validation requires term and definition`() {
        assertNotNull(ReadingArchiveRules.validateGlossaryDraft(GlossaryEditorState(term = "", definition = "释义")))
        assertNotNull(ReadingArchiveRules.validateGlossaryDraft(GlossaryEditorState(term = "术语", definition = " ")))
        assertNull(ReadingArchiveRules.validateGlossaryDraft(GlossaryEditorState(term = "注意力", definition = "加权求和")))
    }

    @Test
    fun `unsupported methods map to honest 025 hint while other errors pass through`() {
        assertTrue(ReadingArchiveRules.unsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.25.0"))
        assertTrue(ReadingArchiveRules.unsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("资料库"))
        assertTrue(ReadingArchiveRules.unsupportedMessage(CoreException("unsupported", "DemoCore"))!!.contains("内核"))
        assertNull(ReadingArchiveRules.unsupportedMessage(CoreException("invalid_params", "x")))
        assertNull(ReadingArchiveRules.unsupportedMessage(IllegalStateException("boom")))
    }

    @Test
    fun `default snapshot pair picks newest as to and previous as from`() {
        val snaps = listOf(
            MaterialSnapshotMeta(id = "s1", capturedAt = "2026-12-20T00:00:00Z"),
            MaterialSnapshotMeta(id = "s2", capturedAt = "2026-12-21T00:00:00Z"),
            MaterialSnapshotMeta(id = "s3", capturedAt = "2026-12-22T00:00:00Z"),
        )
        assertEquals("s2" to "s3", ReadingArchiveRules.defaultSnapshotPair(snaps))
        assertEquals(null to "s1", ReadingArchiveRules.defaultSnapshotPair(snaps.take(1)))
        assertEquals(null to null, ReadingArchiveRules.defaultSnapshotPair(emptyList()))
    }

    @Test
    fun `highlight prefers entry passageId when present in hits`() {
        val entry = entry("注意力按 sqrt(d_k) 缩放", passageId = "p2")
        val hits = listOf(hit("p1", "无关段落"), hit("p2", "注意力按 sqrt(d_k) 缩放并加权"))
        val (passageId, note) = ReadingArchiveRules.highlightForEntry(entry, hits)
        assertEquals("p2", passageId)
        assertNotNull(note)
        assertTrue(note!!.contains("已定位"))
    }

    @Test
    fun `highlight falls back to sentence match when passageId missing or not in hits`() {
        val hits = listOf(hit("p1", "无关段落"), hit("p3", "前文……注意力按 sqrt(d_k) 缩放并加权求和"))
        val fromMissing = ReadingArchiveRules.highlightForEntry(entry("注意力按 sqrt(d_k) 缩放", passageId = "p9"), hits)
        assertEquals("p3", fromMissing.first)
        assertTrue(fromMissing.second!!.contains("按原句文本"))
        val noPassage = ReadingArchiveRules.highlightForEntry(entry("注意力按 sqrt(d_k) 缩放"), hits)
        assertEquals("p3", noPassage.first)
    }

    @Test
    fun `highlight reports honest failure when sentence is not found`() {
        val hits = listOf(hit("p1", "完全不同的段落"))
        val (passageId, note) = ReadingArchiveRules.highlightForEntry(entry("注意力按 sqrt(d_k) 缩放", passageId = "p9"), hits)
        assertNull(passageId)
        assertTrue(note!!.contains("未在当前段落检索中命中"))
        val (id, emptyNote) = ReadingArchiveRules.highlightForEntry(entry("注意力按 sqrt(d_k) 缩放"), emptyList())
        assertNull(id)
        assertTrue(emptyNote!!.contains("可能来源已变化"))
    }

    @Test
    fun `normalizeNoteQuery trims and caps length`() {
        assertNull(ReadingArchiveRules.normalizeNoteQuery("   "))
        assertEquals("注意力", ReadingArchiveRules.normalizeNoteQuery(" 注意力 "))
        assertEquals(200, ReadingArchiveRules.normalizeNoteQuery("x".repeat(500))!!.length)
    }

    @Test
    fun `note editor edit flag reflects id presence`() {
        assertFalse(NoteEditorState().editing)
        assertTrue(NoteEditorState(id = "n1").editing)
        assertFalse(NoteEditorState(id = "  ").editing)
    }
}

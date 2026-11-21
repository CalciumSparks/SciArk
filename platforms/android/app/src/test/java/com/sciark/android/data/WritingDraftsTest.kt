package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingDraftsTest {

    @Test
    fun `word count is cjk aware`() {
        assertEquals(0, WritingText.wordCount(""))
        assertEquals(11, WritingText.wordCount("高密度城区需要通风廊道。"))
        assertEquals(3, WritingText.wordCount("Urban heat island"))
        assertEquals(2, WritingText.wordCount("don't stop"))
        assertEquals(1, WritingText.wordCount("native-core"))
        assertEquals(3, WritingText.wordCount("城市heat"))
        assertEquals(2, WritingText.wordCount("研究"))
    }

    @Test
    fun `blank draft starts one empty latex section`() {
        val editor = WritingDrafts.blankDraft()

        assertEquals(WritingDrafts.BLANK_TITLE, editor.title)
        assertEquals(1, editor.sections.size)
        assertEquals("section-1", editor.sections.single().key)
        assertEquals("第 1 节", editor.sections.single().title)
        assertEquals(DraftEditorMode.LATEX, editor.mode)
        assertFalse(editor.dirty)
        assertEquals(0, WritingDrafts.totalWordCount(editor))
    }

    @Test
    fun `editing marks dirty and section content drops stale word count`() {
        val blank = WritingDrafts.blankDraft()
        val titled = WritingDrafts.withTitle(blank, "研究问题")
        assertTrue(titled.dirty)

        val sourced = WritingDrafts.withLatexSource(blank, "\\section{A}")
        assertTrue(sourced.dirty)
        // 正文只统计章节内容，LaTeX 源码不计入（与内核 0.4 的字数口径一致）。
        assertEquals(0, WritingDrafts.totalWordCount(sourced))
        assertEquals(
            0,
            WritingDrafts.totalWordCount(blank.copy(sections = emptyList())),
        )
        assertEquals(
            0,
            WritingDrafts.documentWordCount(
                DraftDocument(
                    id = "draft-latex",
                    projectId = "p-1",
                    title = "纯源码",
                    sections = emptyList(),
                    latexSource = "\\section{A}",
                    createdAt = "2026-02-01T00:00:00Z",
                    updatedAt = "2026-02-01T00:00:00Z",
                ),
            ),
        )

        val sectioned = WritingDrafts.withSectionContent(blank, 0, "高密度城区")
        assertTrue(sectioned.dirty)
        assertEquals(null, sectioned.sections.single().wordCount)
        assertEquals(5, WritingDrafts.totalWordCount(sectioned))

        // 切换显示模式不是内容修改，不应把草稿标脏。
        assertFalse(WritingDrafts.withMode(blank, DraftEditorMode.SECTION).dirty)
    }

    @Test
    fun `add section picks unused key and selects it`() {
        val editor = DraftEditorState(
            title = "测试",
            sections = listOf(
                WritingDrafts.blankSection(1),
                WritingDrafts.blankSection(3),
            ),
        )

        val grown = WritingDrafts.addSection(editor)
        assertEquals(3, grown.sections.size)
        // section-1/3 已占用，下一节从 size+1 开始避让到 section-4。
        assertEquals("section-4", grown.sections.last().key)
        assertEquals(2, grown.selectedSection)
        assertEquals(DraftEditorMode.SECTION, grown.mode)
        assertTrue(grown.dirty)
    }

    @Test
    fun `selection stays inside section range`() {
        val editor = WritingDrafts.blankDraft()
        assertEquals(0, WritingDrafts.withSelectedSection(editor, 5).selectedSection)
        assertEquals(0, WritingDrafts.withSelectedSection(editor, -3).selectedSection)
        assertEquals(1, WritingDrafts.lastSectionIndex(WritingDrafts.addSection(editor)))
        assertEquals(
            "section-1",
            WritingDrafts.selectedSection(WritingDrafts.blankDraft())?.key,
        )
    }

    @Test
    fun `save request trims title and nulls section word counts`() {
        var editor = WritingDrafts.blankDraft()
        editor = WritingDrafts.withTitle(editor, "  第一章  ")
        editor = WritingDrafts.withLatexSource(editor, "\\section{第一章}\n正文")
        editor = WritingDrafts.withSectionContent(editor, 0, "  正文  ")

        val request = WritingDrafts.toSaveRequest(editor)
        assertEquals("第一章", request.title)
        assertEquals(null, request.id)
        assertEquals("\\section{第一章}\n正文", request.latexSource)
        assertEquals(null, request.sections.single().wordCount)
        assertEquals("  正文  ", request.sections.single().content)

        val untitled = WritingDrafts.toSaveRequest(WritingDrafts.withTitle(editor, "   "))
        assertEquals(WritingDrafts.BLANK_TITLE, untitled.title)
    }

    @Test
    fun `summary uses core word counts and moves saved draft first`() {
        val document = DraftDocument(
            id = "draft-2",
            projectId = "p-1",
            title = "第二章",
            sections = listOf(
                DraftSection("section-1", "第 1 节", "两个字", wordCount = 2),
                DraftSection("section-2", "第 2 节", "kernel did not count", wordCount = null),
            ),
            latexSource = "",
            createdAt = "2026-02-01T00:00:00Z",
            updatedAt = "2026-02-03T04:05:06Z",
        )
        val summary = WritingDrafts.summaryOf(document)
        assertEquals("draft-2", summary.id)
        assertEquals(2, summary.sectionCount)
        assertEquals(2 + 4, summary.wordCount)

        val existing = listOf(
            DraftSummary("draft-1", "第一章", "2026-02-01T00:00:00Z", null, 10, 1),
            DraftSummary("draft-2", "旧标题", "2026-02-02T00:00:00Z", null, 1, 1),
        )
        val merged = WritingDrafts.upsertSummary(existing, summary)
        assertEquals(2, merged.size)
        assertEquals("draft-2", merged.first().id)
        assertEquals("第二章", merged.first().title)
    }

    @Test
    fun `apply saved keeps mode and selection and clears dirty`() {
        var editor = WritingDrafts.blankDraft()
        editor = WritingDrafts.withMode(editor, DraftEditorMode.SECTION)
        editor = WritingDrafts.withTitle(editor, "方法")

        val saved = DraftDocument(
            id = "draft-9",
            projectId = "p-1",
            title = "方法",
            sections = listOf(DraftSection("section-1", "第 1 节", "正文", wordCount = 2)),
            latexSource = "",
            createdAt = "2026-02-01T00:00:00Z",
            updatedAt = "2026-02-03T04:05:06Z",
        )

        val applied = WritingDrafts.applySaved(editor, saved)
        assertEquals("draft-9", applied.id)
        assertEquals("2026-02-03T04:05:06Z", applied.updatedAt)
        assertEquals(DraftEditorMode.SECTION, applied.mode)
        assertFalse(applied.dirty)
        assertEquals(2, WritingDrafts.documentWordCount(saved))
    }

    @Test
    fun `editor word count prefers kernel counts and estimates edited sections`() {
        val editor = WritingDrafts.blankDraft().copy(
            sections = listOf(
                DraftSection("section-1", "第 1 节", "本地八字", wordCount = 2),
                DraftSection("section-2", "第 2 节", "本地四字", wordCount = null),
            ),
        )
        assertEquals(2 + 4, WritingDrafts.totalWordCount(editor))
    }
}

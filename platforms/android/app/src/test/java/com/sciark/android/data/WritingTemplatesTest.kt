package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingTemplatesTest {

    private val template = DraftTemplate(
        id = "ctexart-zh",
        name = "中文论文（ctexart）",
        description = "中文单栏论文骨架",
        language = "zh",
        latexSource = "\\documentclass{ctexart}\n\\begin{document}\n\\end{document}",
        sectionTitles = listOf(" 引言 ", "", "方法"),
    )

    @Test
    fun `template editor carries section titles latex and template id`() {
        val editor = WritingTemplates.editorFrom(template)
        assertEquals(WritingDrafts.BLANK_TITLE, editor.title)
        assertEquals("ctexart-zh", editor.templateId)
        assertEquals(template.latexSource, editor.latexSource)
        assertEquals(DraftEditorMode.LATEX, editor.mode)
        assertTrue(editor.dirty)
        assertEquals(listOf("引言", "方法"), editor.sections.map { it.title })
        assertEquals(listOf("section-1", "section-2"), editor.sections.map { it.key })
        assertTrue(editor.sections.all { it.content.isEmpty() })
    }

    @Test
    fun `template without section titles falls back to one blank section`() {
        val editor = WritingTemplates.editorFrom(template.copy(id = "", sectionTitles = emptyList()))
        assertNull(editor.templateId)
        assertEquals(1, editor.sections.size)
        assertEquals(WritingDrafts.blankSection(1).key, editor.sections.single().key)
    }

    @Test
    fun `language labels and template names are human readable`() {
        assertEquals("中文", WritingTemplates.languageLabel("zh"))
        assertEquals("英文", WritingTemplates.languageLabel("en"))
        assertEquals(
            "中文论文（ctexart）",
            WritingTemplates.templateName("ctexart-zh", listOf(template)),
        )
        assertEquals("空白草稿", WritingTemplates.templateName(null, listOf(template)))
        assertEquals("unknown", WritingTemplates.templateName("unknown", listOf(template)))
    }
}

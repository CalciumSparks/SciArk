package com.sciark.android.typeset

import com.sciark.android.data.CitationNode
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.DraftSection
import com.sciark.android.data.StoredPaper
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.3 原生 PDF 排版的纯 Kotlin 单测：解析、分页、换行、文件名与文档装配。 */
class TypesetTest {

    private fun joinedText(lines: List<TypesetLine>): String = lines.joinToString("") { it.text }

    @Test
    fun `parse 识别三级标题并按空行分段`() {
        val body = """
            引言第一段。
            仍然是引言第一段。

            # 方法
            方法正文。

            ## 小节
            小节正文。

            ### 细节
            细节正文。
        """.trimIndent()

        val blocks = TypesetMarkup.parse(body)

        assertEquals(
            listOf(
                TypesetBlockKind.PARAGRAPH,
                TypesetBlockKind.HEADING1,
                TypesetBlockKind.PARAGRAPH,
                TypesetBlockKind.HEADING2,
                TypesetBlockKind.PARAGRAPH,
                TypesetBlockKind.HEADING2,
                TypesetBlockKind.PARAGRAPH,
            ),
            blocks.map { it.kind },
        )
        assertEquals("方法", blocks[1].text)
        assertEquals("小节", blocks[3].text)
        assertEquals("细节", blocks[5].text)
        assertTrue(blocks[0].text.contains("\n"))
    }

    @Test
    fun `parse 保留正文中的 P 标记`() {
        val blocks = TypesetMarkup.parse("结论见 [P3]，另见 [P12]。")
        assertEquals(1, blocks.size)
        assertEquals("结论见 [P3]，另见 [P12]。", blocks.single().text)
    }

    @Test
    fun `blocks 在末尾追加参考文献标题与条目`() {
        val document = TypesetDocument(
            title = "论文标题",
            body = "正文。",
            references = listOf(
                TypesetReference("[P1]", "张三. 论文甲. 学报, 2024."),
                TypesetReference("[P2]", "李四. 论文乙. 会议, 2023."),
            ),
        )
        val blocks = TypesetMarkup.blocks(document)

        assertEquals(TypesetBlockKind.TITLE, blocks.first().kind)
        assertEquals("参考文献", blocks[blocks.size - 3].text)
        assertEquals(TypesetBlockKind.REFERENCE, blocks.last().kind)
        assertTrue(blocks.last().text.startsWith("[P2]"))
    }

    @Test
    fun `wrap 对中文按可用宽度断行`() {
        val lines = TypesetTextWrap.wrap(
            text = "一二三四五六七八九十",
            maxWidth = 55f,
            sizePt = 11f,
            bold = false,
            measure = CharAdvanceMeasure,
        )
        assertEquals(listOf("一二三四五", "六七八九十"), lines)
    }

    @Test
    fun `wrap 在西文空格处断行`() {
        val lines = TypesetTextWrap.wrap(
            text = "alpha beta gamma delta",
            maxWidth = 60f,
            sizePt = 10f,
            bold = false,
            measure = CharAdvanceMeasure,
        )
        assertTrue(lines.size >= 2)
        assertTrue(lines.all { it.isNotBlank() })
        assertEquals("alpha beta gamma delta", lines.joinToString(" "))
    }

    @Test
    fun `layout 使用 A4 与 56pt 页边距并写入页脚`() {
        val document = TypesetDocument(title = "标题", body = "正文内容。")
        val result = TypesetLayout.layout(document, TypesetMetrics(), CharAdvanceMeasure)

        assertEquals(1, result.pages.size)
        assertFalse(result.empty)
        assertEquals(595f, result.metrics.pageWidth, 0.01f)
        assertEquals(842f, result.metrics.pageHeight, 0.01f)
        assertEquals(56f, result.metrics.margin, 0.01f)
        assertEquals(56f, result.pages.first().lines.first().x, 0.01f)
        assertTrue(result.pages.first().footer.contains("原生 PDF（非 LaTeX）"))
        assertTrue(result.pages.first().footer.contains("第 1 页"))
        assertTrue(result.engine.startsWith("原生 PDF"))
    }

    @Test
    fun `layout 长正文自动分页且行不越出正文区`() {
        val paragraph = "第%d段：这是一段用于分页测试的中文正文。"
        val body = (1..140).joinToString("\n\n") { paragraph.format(it) }
        val result = TypesetLayout.layout(
            TypesetDocument(title = "长文", body = body),
            TypesetMetrics(),
            CharAdvanceMeasure,
        )

        assertTrue("期望至少 2 页，实际 ${result.pages.size}", result.pages.size >= 2)
        val metrics = result.metrics
        result.pages.forEach { page ->
            assertTrue(page.lines.isNotEmpty())
            page.lines.forEach { line ->
                assertTrue(line.baselineY <= metrics.contentBottom + 0.01f)
            }
            assertEquals("${NativeTypeset.FOOTER} · 第 ${page.index + 1} 页", page.footer)
        }
        val allText = result.pages.joinToString("") { joinedText(it.lines) }
        assertTrue(allText.contains("第140段"))
    }

    @Test
    fun `layout 参考文献排在正文之后`() {
        val document = TypesetDocument(
            title = "标题",
            body = "正文。",
            references = listOf(TypesetReference("[P1]", "张三. 论文甲. 学报, 2024.")),
        )
        val page = TypesetLayout.layout(document, TypesetMetrics(), CharAdvanceMeasure).pages.first()
        val texts = page.lines.map { it.text }
        val headingIndex = texts.indexOf("参考文献")
        assertTrue("缺少参考文献标题：$texts", headingIndex >= 0)
        assertTrue(headingIndex > texts.indexOf("正文。"))
        assertTrue(texts.last().startsWith("[P1]"))
    }

    @Test
    fun `layout 空文档返回一页且标记 empty`() {
        val result = TypesetLayout.layout(TypesetDocument("", ""), TypesetMetrics(), CharAdvanceMeasure)
        assertTrue(result.empty)
        assertEquals(1, result.pages.size)
        assertTrue(result.pages.first().lines.isEmpty())
    }

    @Test
    fun `builder 优先章节内容，章节为空时回退 LaTeX 正文`() {
        val editor = DraftEditorState(
            title = "我的论文",
            sections = listOf(
                DraftSection(key = "s1", title = "引言", content = "章节正文 [P1]。"),
                DraftSection(key = "s2", title = "", content = ""),
            ),
            latexSource = "\\documentclass{article}\n\\begin{document}\n源码正文\n\\end{document}",
        )

        val body = TypesetBuilder.bodyOf(editor)
        assertTrue(body.contains("# 引言"))
        assertTrue(body.contains("章节正文 [P1]"))
        assertFalse(body.contains("源码正文"))

        val fromLatex = TypesetBuilder.bodyOf(editor.copy(sections = emptyList()))
        assertTrue(fromLatex.contains("源码正文"))
        assertFalse(fromLatex.contains("documentclass"))
    }

    @Test
    fun `latexBody 去掉导言区与反斜杠命令行`() {
        val source = """
            \documentclass{article}
            \begin{document}
            \maketitle
            # 引言
            正文内容
            \end{document}
        """.trimIndent()
        assertEquals("# 引言\n正文内容", TypesetBuilder.latexBody(source))
    }

    @Test
    fun `build 按文献与引用节点生成参考文献表`() {
        val papers = listOf(
            StoredPaper(
                id = "p-a",
                title = "论文甲",
                authors = listOf("张三", "李四"),
                year = 2024,
                venue = "学报",
            ),
        )
        val editor = DraftEditorState(
            title = "标题",
            sections = listOf(DraftSection(key = "s1", title = "引言", content = "引用 [P1]。")),
        )
        val document = TypesetBuilder.build(
            editor = editor,
            citations = listOf(CitationNode(paperId = "p-a", marker = "", locator = "p.5")),
            papers = papers,
        )

        assertEquals("标题", document.title)
        assertEquals(1, document.references.size)
        assertEquals("[P1]", document.references.single().marker)
        assertTrue(document.references.single().text.contains("张三, 李四"))
        assertTrue(document.references.single().text.contains("论文甲"))
        assertTrue(document.references.single().text.contains("2024"))
    }

    @Test
    fun `referenceText 对缺失文献给出可读占位`() {
        val text = TypesetBuilder.referenceText(
            paper = null,
            node = CitationNode(paperId = "missing", locator = "p.9"),
        )
        assertTrue(text.contains("未在文献库中找到"))
        assertTrue(text.contains("p.9"))
    }

    @Test
    fun `sanitizeFileName 清理路径字符并限制长度`() {
        assertEquals("论文-一-二-v2", NativeTypeset.sanitizeFileName("论文 一/二：v2"))
        assertEquals("draft", NativeTypeset.sanitizeFileName("   "))
        assertTrue(NativeTypeset.fileName("我的 论文/草稿").endsWith("-typeset.pdf"))
        assertFalse(NativeTypeset.fileName("我的 论文/草稿").contains("/"))
        assertEquals(60, NativeTypeset.sanitizeFileName("字".repeat(100)).length)
        assertTrue(NativeTypeset.latexFileName("论文 甲").endsWith(".tex"))
    }

    @Test
    fun `原生 PDF 的状态文案明确非 LaTeX`() {
        assertEquals("待生成", NativeTypeset.badge(false, null, ""))
        assertEquals("正在生成…", NativeTypeset.badge(true, null, ""))
        assertEquals("生成失败", NativeTypeset.badge(false, "boom", ""))
        assertEquals("已生成", NativeTypeset.badge(false, null, "/tmp/a.pdf"))
        assertTrue(NativeTypeset.headline("", 0).contains("非 LaTeX"))
        assertTrue(NativeTypeset.headline("/tmp/a.pdf", 3).contains("3 页"))
        assertTrue(NativeTypeset.NOTE.contains("非 LaTeX"))
        assertTrue(NativeTypeset.NOTE.contains("桌面端"))
    }
}

package com.sciark.android.typeset

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * M3.4 分页质量单测：标题不孤行、避免孤行/寡行、两端对齐、页脚与目录页。
 *
 * 用固定字宽（每字符 100pt）代替 Paint 测宽，让换行在 JVM 上完全确定。
 */
class TypesetPaginationTest {

    /** 每字符 100pt：默认 usableWidth = 483 → 每行 4 个字符。 */
    private val fixedMeasure = TypesetMeasure { text, _, _ -> text.length * 100f }

    private fun document(body: String): TypesetDocument = TypesetDocument(
        title = "论文标题",
        body = body,
        references = emptyList(),
    )

    private fun filler(count: Int): String =
        (1..count).joinToString("\n\n") { "填充段落" }

    @Test
    fun `标题不会单独留在页末`() {
        for (count in 0..40) {
            val body = buildString {
                if (count > 0) append(filler(count)).append("\n\n")
                append("# 方法\n\n")
                append("方法正文内容较长需要换行测试")
            }
            val result = TypesetLayout.layout(
                document = document(body),
                measure = fixedMeasure,
            )

            result.pages.forEachIndexed { index, page ->
                val texts = page.lines.map { it.text }
                assertFalse(
                    "第 ${index + 1} 页以标题结尾（count=$count）：$texts",
                    texts.lastOrNull() == "方法",
                )
                val headingIndex = texts.indexOf("方法")
                if (headingIndex >= 0) {
                    assertTrue(
                        "第 ${index + 1} 页标题后没有正文（count=$count）：$texts",
                        headingIndex < texts.size - 1,
                    )
                }
            }
        }
    }

    @Test
    fun `分页不会留下单行页面`() {
        for (count in 0..30) {
            val body = buildString {
                if (count > 0) append(filler(count)).append("\n\n")
                append("# 方法\n\n")
                append("方法正文内容较长需要换行测试")
            }
            val result = TypesetLayout.layout(
                document = document(body),
                measure = fixedMeasure,
            )

            result.pages.dropLast(1).forEachIndexed { index, page ->
                assertTrue(
                    "第 ${index + 1} 页只剩一行（count=$count）",
                    page.lines.size > 1,
                )
            }
        }
    }

    @Test
    fun `正文行不会越出内容底边`() {
        val body = (1..60).joinToString("\n\n") { "填充段落内容 $it" }
        val result = TypesetLayout.layout(
            document = document(body),
            measure = fixedMeasure,
        )

        val metrics = result.metrics
        result.pages.forEach { page ->
            page.lines.forEach { line ->
                assertTrue(
                    "基线越界：${line.text} @ ${line.baselineY} > ${metrics.contentBottom}",
                    line.baselineY <= metrics.contentBottom + 0.01f,
                )
            }
        }
    }

    @Test
    fun `关闭页码时页脚只保留引擎标识`() {
        val result = TypesetLayout.layout(
            document = document("正文。"),
            pageNumbers = false,
            measure = fixedMeasure,
        )

        val footer = result.pages.single().footer
        assertEquals(NativeTypeset.FOOTER, footer)
        assertFalse(footer.contains("第"))
    }

    @Test
    fun `开启页码时页脚按物理页编号`() {
        val body = (1..80).joinToString("\n\n") { "填充段落内容 $it" }
        val result = TypesetLayout.layout(
            document = document(body),
            measure = fixedMeasure,
        )

        assertTrue(result.pages.size >= 2)
        result.pages.forEachIndexed { index, page ->
            assertEquals(
                "${NativeTypeset.FOOTER} · 第 ${index + 1} 页",
                page.footer,
            )
        }
    }

    @Test
    fun `目录页排在最前且页码跳过目录本身`() {
        val body = "# 方法\n\n" +
            (1..60).joinToString("\n\n") { "填充段落内容 $it" } +
            "\n\n## 小节\n\n小节正文。"

        val result = TypesetLayout.layout(
            document = document(body),
            includeToc = true,
            measure = fixedMeasure,
        )

        assertEquals("目录", result.pages.first().lines.first().text)
        assertTrue(result.toc.isNotEmpty())
        assertEquals("方法", result.toc.first().title)
        assertEquals(1, result.toc.first().level)
        assertEquals(2, result.toc.first().page)
        assertTrue(
            result.pages.first().lines.any { it.text.startsWith("方法") },
        )
        assertTrue(
            result.pages.first().lines.any { it.text.trimStart().startsWith("小节") },
        )
    }

    @Test
    fun `段落除末行外两端对齐`() {
        val paragraph = "这是一个需要换行并且两端对齐的段落文本" // 19 字符 → 5 行
        val result = TypesetLayout.layout(
            document = document(paragraph),
            measure = fixedMeasure,
        )

        val bodyLines = result.pages
            .flatMap { it.lines }
            .filter { it.size == result.metrics.bodySize }
            .filter { it.text != "论文标题" }

        assertTrue("应至少换行两次", bodyLines.size >= 3)
        bodyLines.dropLast(1).forEach { line ->
            assertTrue("非末行应两端对齐：${line.text}", line.justify)
        }
        assertFalse("段落末行不应拉伸", bodyLines.last().justify)
    }

    @Test
    fun `空文档只有一页且标记 empty`() {
        val result = TypesetLayout.layout(
            document = TypesetDocument(title = "", body = "", references = emptyList()),
            measure = fixedMeasure,
        )

        assertTrue(result.empty)
        assertEquals(1, result.pages.size)
        assertTrue(result.pages.single().lines.isEmpty())
    }

    @Test
    fun `边距变大后正文页数不减`() {
        val body = (1..40).joinToString("\n\n") { "填充段落内容 $it" }
        val narrow = TypesetLayout.layout(
            document = document(body),
            metrics = TypesetOptions(marginPt = TypesetOptions.MIN_MARGIN).metrics(),
            measure = fixedMeasure,
        )
        val wide = TypesetLayout.layout(
            document = document(body),
            metrics = TypesetOptions(marginPt = TypesetOptions.MAX_MARGIN).metrics(),
            measure = fixedMeasure,
        )

        assertTrue(wide.pages.size >= narrow.pages.size)
    }
}

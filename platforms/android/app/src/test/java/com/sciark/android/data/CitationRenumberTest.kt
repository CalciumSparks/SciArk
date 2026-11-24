package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.4 引用重新编号：连续性、幂等、受保护区间与孤立标记。 */
class CitationRenumberTest {

    @Test
    fun `按首次出现顺序把标记重排为连续编号`() {
        val result = CitationRenumber.renumber("见 [P5] 与 [P2]，再 [P5]，最后 [P9]。")

        assertEquals("见 [P1] 与 [P2]，再 [P1]，最后 [P3]。", result.text)
        assertTrue(result.changed)
        assertEquals(
            listOf(5 to 1, 2 to 2, 9 to 3),
            result.mapping.map { it.from to it.to },
        )
        assertEquals(listOf("P5", "P2", "P9"), result.mapping.map { it.id })
    }

    @Test
    fun `已经连续时 changed 为 false 且文本不变`() {
        val source = "第一条 [P1]，第二条 [P2]，再引 [P1]。"
        val result = CitationRenumber.renumber(source)

        assertFalse(result.changed)
        assertEquals(source, result.text)
        assertEquals(emptyList<RenumberMapping>(), result.mapping.filter { it.from != it.to })
    }

    @Test
    fun `重复调用幂等`() {
        val first = CitationRenumber.renumber("甲 [P7] 乙 [P3] 丙 [P7]")
        val second = CitationRenumber.renumber(first.text)

        assertEquals(first.text, second.text)
        assertFalse(second.changed)
        assertEquals(emptyList<RenumberMapping>(), second.mapping.filter { it.from != it.to })
    }

    @Test
    fun `围栏代码块内的标记原样保留`() {
        val source = "正文 [P4]。\n```\n示例 [P9]\n```\n结尾 [P2]。"
        val result = CitationRenumber.renumber(source)

        assertTrue(result.text.contains("示例 [P9]"))
        assertTrue(result.text.contains("正文 [P1]"))
        assertTrue(result.text.contains("结尾 [P2]"))
        assertEquals(listOf(4 to 1, 2 to 2), result.mapping.map { it.from to it.to })
    }

    @Test
    fun `cite 命令里的标记不参与编号`() {
        val source = "见 \\cite{[P8]} 与 [P3]。"
        val result = CitationRenumber.renumber(source)

        assertTrue(result.text.contains("\\cite{[P8]}"))
        assertTrue(result.text.contains("[P1]"))
        assertEquals(1, result.mapping.size)
        assertEquals(3, result.mapping.single().from)
    }

    @Test
    fun `Markdown 链接目标不当成引用标记`() {
        val source = "参见 [P2](#anchor) 与 [P6]。"
        val result = CitationRenumber.renumber(source)

        assertTrue(result.text.contains("[P2](#anchor)"))
        assertTrue(result.text.contains("[P1]"))
        assertEquals(listOf(6 to 1), result.mapping.map { it.from to it.to })
    }

    @Test
    fun `孤立标记只在给出账本时报告`() {
        val source = "见 [P1] 与 [P7]。"

        assertTrue(CitationRenumber.renumber(source).orphans.isEmpty())

        val withLedger = CitationRenumber.renumber(source, known = setOf(1))
        assertEquals(listOf("[P7]"), withLedger.orphans)
    }

    @Test
    fun `空正文返回空结果`() {
        val result = CitationRenumber.renumber("")

        assertEquals("", result.text)
        assertFalse(result.changed)
        assertTrue(result.mapping.isEmpty())
        assertTrue(result.orphans.isEmpty())
    }
}

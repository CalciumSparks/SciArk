package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.3 结构化引用节点（[P<n>]）的纯函数与 DTO 测试。 */
class CitationNodesTest {

    private fun paper(id: String, title: String): StoredPaper =
        StoredPaper(id = id, title = title, hasPdf = true)

    private val papers = listOf(
        paper("p-a", "第一篇"),
        paper("p-b", "第二篇"),
        paper("p-c", "第三篇"),
    )

    @Test
    fun `默认标记按 papers list 位置生成`() {
        assertEquals("[P1]", CitationNodes.defaultMarker(papers, "p-a"))
        assertEquals("[P3]", CitationNodes.defaultMarker(papers, "p-c"))
        assertEquals("", CitationNodes.defaultMarker(papers, "p-zzz"))
        assertEquals("", CitationNodes.defaultMarker(papers, ""))
    }

    @Test
    fun `标记编号解析只接受 P 加数字`() {
        assertEquals(12, CitationNodes.markerNumber("[P12]"))
        assertEquals(3, CitationNodes.markerNumber(" [P3] "))
        assertNull(CitationNodes.markerNumber("P3"))
        assertNull(CitationNodes.markerNumber("[p3]"))
        assertNull(CitationNodes.markerNumber(""))
    }

    @Test
    fun `normalize 补齐 marker 并把前缀后缀定位截断到 200 字符`() {
        val long = "字".repeat(260)
        val node = CitationNodes.normalize(
            CitationNode(
                id = " c1 ",
                paperId = " p-b ",
                marker = "",
                prefix = long,
                suffix = " 后置 ",
                locator = long,
            ),
            papers,
        )

        assertEquals("c1", node.id)
        assertEquals("p-b", node.paperId)
        assertEquals("[P2]", node.marker)
        assertEquals(CitationNodes.MAX_TEXT, node.prefix.length)
        assertEquals(200, node.prefix.length)
        assertEquals("后置", node.suffix)
        assertEquals(200, node.locator.length)
    }

    @Test
    fun `找不到文献时 normalize 保持空 marker，不伪造编号`() {
        val node = CitationNodes.normalize(
            CitationNode(paperId = "missing", marker = "  "),
            papers,
        )
        assertEquals("", node.marker)
    }

    @Test
    fun `insertMarker 在词尾补空格并把光标停在标记之后`() {
        val insertion = CitationNodes.insertMarker("研究结论", 4, "[P2]")
        assertEquals("研究结论 [P2]", insertion?.text)
        assertEquals(9, insertion?.cursor)

        val atStart = CitationNodes.insertMarker("研究结论", 0, "[P2]")
        assertEquals("[P2]研究结论", atStart?.text)
        assertEquals(4, atStart?.cursor)

        val atEnd = CitationNodes.insertMarker("已有引用 ", 5, "[P2]")
        assertEquals("已有引用 [P2]", atEnd?.text)
        assertNull(CitationNodes.insertMarker("正文", 2, " "))
    }

    @Test
    fun `sorted 按编号升序，无编号节点排在末尾`() {
        val sorted = CitationNodes.sorted(
            listOf(
                CitationNode(id = "c", marker = "[P3]"),
                CitationNode(id = "x", marker = ""),
                CitationNode(id = "a", marker = "[P1]"),
                CitationNode(id = "b", marker = "[P2]"),
            ),
        )
        assertEquals(listOf("a", "b", "c", "x"), sorted.map { it.id })
    }

    @Test
    fun `引用列表 DTO 解码 camelCase 并保留缺省字段`() {
        val raw = """
            {"citations":[
              {"id":"c1","paperId":"p-a","marker":"[P1]","locator":"p.3"},
              {"paperId":"p-b"}
            ]}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(DraftCitationsResult.serializer(), raw)

        assertEquals(2, result.citations.size)
        assertEquals("p.3", result.citations.first().locator)
        assertEquals("", result.citations.last().marker)
    }

    @Test
    fun `引用摘要与标签`() {
        val node = CitationNode(marker = "[P1]", locator = "p.3")
        assertEquals("[P1] · p.3", CitationNodes.label(node))
        assertEquals("[P?]", CitationNodes.label(CitationNode(marker = "", locator = "")))
        assertTrue(CitationNodes.summary(emptyList()).contains("尚未插入"))
        assertTrue(CitationNodes.summary(listOf(node, node)).contains("2 条"))
    }
}

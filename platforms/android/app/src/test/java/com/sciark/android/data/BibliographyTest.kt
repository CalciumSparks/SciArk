package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.4 参考文献（drafts.bibliography）的纯 Kotlin 单测：合并、转义、编号与参数序列化。 */
class BibliographyTest {

    private fun entry(
        marker: String,
        paperId: String = "",
        key: String = "",
        authors: String = "",
        title: String = "",
        text: String = "",
        aliases: List<String> = emptyList(),
    ) = BibliographyEntry(
        marker = marker,
        paperId = paperId,
        key = key,
        authors = authors,
        title = title,
        text = text,
        aliases = aliases,
    )

    @Test
    fun `merge 合并同一文献并累积 aliases`() {
        val merged = Bibliography.merge(
            listOf(
                entry("[P1]", paperId = "paper-a", title = "城市热岛"),
                entry("[P4]", paperId = "paper-b", title = "纸张酸化"),
                entry("[P3]", paperId = "paper-a", title = "城市热岛", aliases = listOf("[P9]")),
            ),
        )

        assertEquals(2, merged.size)
        assertEquals("[P1]", merged[0].marker)
        assertEquals(listOf("[P3]", "[P9]"), merged[0].aliases)
        assertEquals("paper-b", merged[1].paperId)
    }

    @Test
    fun `merge 在没有 paperId 时用 key 作为身份`() {
        val merged = Bibliography.merge(
            listOf(
                entry("[P1]", key = "zhang2020"),
                entry("[P2]", key = "zhang2020"),
            ),
        )

        assertEquals(1, merged.size)
        assertEquals("zhang2020", merged.single().key)
        assertEquals(listOf("[P2]"), merged.single().aliases)
        assertTrue(Bibliography.matchesMarker(merged.single(), "[P2]"))
    }

    @Test
    fun `latex 块使用 begin thebibliography 与 bibitem 并转义特殊字符`() {
        val block = Bibliography.latex(
            listOf(
                entry(
                    "[P1]",
                    paperId = "paper-a",
                    key = "zhang2020",
                    text = "张伟 & 李娜. 热岛_分析 100% #1",
                ),
            ),
        )

        assertTrue(block.startsWith(Bibliography.LATEX_BEGIN))
        assertTrue(block.endsWith(Bibliography.LATEX_END))
        assertTrue(block.contains("\\bibitem{zhang2020}"))
        assertTrue(block.contains("\\&"))
        assertTrue(block.contains("\\_"))
        assertTrue(block.contains("\\%"))
        assertTrue(block.contains("\\#"))
    }

    @Test
    fun `latex 块在缺 key 时回退 p paperId`() {
        val block = Bibliography.latex(listOf(entry("[P2]", paperId = "abc-1", text = "题名")))

        assertTrue(block.contains("\\bibitem{pabc-1}"))
    }

    @Test
    fun `plainText 从 1 开始编号且每条一行`() {
        val text = Bibliography.plainText(
            listOf(
                entry("[P5]", text = "第一条"),
                entry("[P2]", text = "第二条"),
            ),
        )

        assertEquals("[1] 第一条\n[2] 第二条", text)
    }

    @Test
    fun `作者超过六位时补 et al`() {
        val many = (1..7).joinToString("; ") { "作者$it" }
        val line = Bibliography.authorsLine(entry("[P1]", authors = many))

        assertTrue(line.endsWith(Bibliography.ET_AL))
        assertEquals(6, line.removeSuffix(Bibliography.ET_AL).split(';').size)
    }

    @Test
    fun `renderText 缺题名时退回 paperId`() {
        assertEquals("paper-a", Bibliography.renderText(entry("[P1]", paperId = "paper-a")))
        assertEquals(
            "张伟. 热岛. 地理学报, 2020.",
            Bibliography.renderText(
                entry("[P2]", authors = "张伟", title = "热岛")
                    .copy(venue = "地理学报", year = 2020L),
            ),
        )
    }

    @Test
    fun `insertBlock 在源码末尾追加并保留原文`() {
        val source = "\\section{引言}\n正文。"
        val merged = Bibliography.insertBlock(source, Bibliography.LATEX_BEGIN + "\n" + Bibliography.LATEX_END)

        assertTrue(merged.startsWith(source))
        assertTrue(merged.contains("\\begin{thebibliography}{99}"))
        assertTrue(merged.contains("\n\n"))
        assertEquals("${Bibliography.LATEX_BEGIN}\n", Bibliography.insertBlock("", Bibliography.LATEX_BEGIN))
    }

    @Test
    fun `缺失题名与孤立标记的提示文案`() {
        assertNull(Bibliography.missingNotice(emptyList()))
        assertNull(Bibliography.orphanNotice(emptyList()))

        val missing = Bibliography.missingNotice(listOf("paper-a", "paper-b"))
        assertTrue(missing!!.contains("paper-a"))
        assertTrue(missing.contains("paper-b"))

        val orphans = Bibliography.orphanNotice(listOf("[P7]", "[P9]", "[P7]"))
        assertTrue(orphans!!.contains("[P7]"))
        assertTrue(orphans.contains("[P9]"))
    }

    @Test
    fun `bibliography 与 renumber 参数只提交项目与草稿 id`() {
        val params: JsonObject = CoreContract.bibliographyParams(" proj ", " draft ")
        assertEquals("proj", params["projectId"]!!.jsonPrimitive.content)
        assertEquals("draft", params["draftId"]!!.jsonPrimitive.content)
        assertEquals(2, params.keys.size)

        val renumber = CoreContract.renumberCitationsParams("proj", "draft", "见 [P3]。")
        assertEquals("见 [P3]。", renumber["text"]!!.jsonPrimitive.content)
    }

    @Test
    fun `内核返回的参考文献结果可以解码`() {
        val result = CoreContract.json.decodeFromString(
            BibliographyResult.serializer(),
            """{"entries":[{"marker":"[P1]","paperId":"a","aliases":["[P3]","[P4]"],
                "year":2024,"doi":null,"url":null,
                "text":"张伟. 热岛. 地理学报, 2020."}],
               "latex":"\\begin{thebibliography}{99}\\end{thebibliography}",
               "plainText":"[1] 张伟. 热岛. 地理学报, 2020.",
               "missingPapers":["x"]}""",
        )

        assertEquals(2, result.entries.single().aliases.size)
        assertEquals("[P3]", result.entries.single().aliases.first())
        assertEquals(2024L, result.entries.single().year)
        assertEquals("张伟. 热岛. 地理学报, 2020.", result.entries.single().text)
        assertEquals(listOf("x"), result.missingPapers)
        assertTrue(result.plainText.startsWith("[1]"))
    }
}

package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CitationsTest {

    private fun paper(
        id: String,
        title: String,
        authors: List<String> = listOf("Ada Lovelace"),
        year: Long? = 2024,
        venue: String = "Journal of Tests",
    ) = StoredPaper(
        id = id,
        title = title,
        authors = authors,
        year = year,
        venue = venue,
    )

    @Test
    fun `keys are trimmed deduplicated and ordered`() {
        assertEquals(
            listOf("lovelace2024a", "hopper2023conference"),
            CitationText.sanitizeKeys(
                listOf(" lovelace2024a ", "", "hopper2023conference", "lovelace2024a"),
            ),
        )
        assertEquals("\\cite{lovelace2024a}", CitationText.citeCommand(listOf(" lovelace2024a ")))
        assertEquals("", CitationText.citeCommand(listOf(" ", "")))
    }

    @Test
    fun `citation is inserted at the cursor with a protective space`() {
        val insertion = CitationText.insertCitation("研究正文", 2, listOf("a", "b"))
        assertEquals("研究 \\cite{a,b}正文", insertion.text)
        assertEquals(13, insertion.cursor)
    }

    @Test
    fun `citation insertion clamps cursor and avoids leading space at start`() {
        assertEquals("\\cite{a}abc", CitationText.insertCitation("abc", 0, listOf("a")).text)
        val atEnd = CitationText.insertCitation("abc", 99, listOf("a"))
        assertEquals("abc \\cite{a}", atEnd.text)
        assertEquals(atEnd.text.length, atEnd.cursor)
        assertEquals("abc", CitationText.insertCitation("abc", 1, emptyList()).text)
    }

    @Test
    fun `bibitem keys are parsed including optional labels`() {
        val source = """
            \begin{thebibliography}{200}
            \bibitem{plain} A.
            \bibitem[Lovelace 2024]{lovelace2024a} B.
            \end{thebibliography}
        """.trimIndent()
        assertEquals(listOf("plain", "lovelace2024a"), CitationText.bibitemKeys(source))
    }

    @Test
    fun `bibliography is appended once when source has none`() {
        val block = """
            \begin{thebibliography}{200}
            \bibitem{a} Ada.
            \end{thebibliography}
        """.trimIndent()
        val merged = CitationText.mergeBibliography("正文", block)
        assertTrue(merged.startsWith("正文\n\n\\begin{thebibliography}{200}"))
        assertEquals(1, Regex("\\\\begin\\{thebibliography\\}").findAll(merged).count())
        assertEquals(listOf("a"), CitationText.bibitemKeys(merged))
    }

    @Test
    fun `bibliography merge keeps old items and appends new unique keys`() {
        val source = """
            正文

            \begin{thebibliography}{200}
            \bibitem{old} Old.
            \end{thebibliography}
        """.trimIndent()
        val block = """
            \begin{thebibliography}{200}
            \bibitem{new} New.
            \bibitem{old} Duplicate.
            \end{thebibliography}
        """.trimIndent()
        val merged = CitationText.mergeBibliography(source, block)
        assertEquals(1, Regex("\\\\begin\\{thebibliography\\}").findAll(merged).count())
        assertEquals(listOf("old", "new"), CitationText.bibitemKeys(merged))
        assertFalse(merged.contains("Duplicate."))
    }

    @Test
    fun `citation panel filters papers by title author venue and year`() {
        val papers = listOf(
            paper("p-1", "城市热岛与通风廊道", listOf("王明"), 2023, "城市规划"),
            paper("p-2", "A Study of Things", listOf("Ada Lovelace"), 2024, "Journal of Tests"),
        )
        assertEquals(listOf("p-1"), CitationText.filterPapers(papers, "热岛").map { it.id })
        assertEquals(listOf("p-2"), CitationText.filterPapers(papers, "lovelace").map { it.id })
        assertEquals(listOf("p-2"), CitationText.filterPapers(papers, "journal").map { it.id })
        assertEquals(listOf("p-1"), CitationText.filterPapers(papers, "2023").map { it.id })
        assertEquals(2, CitationText.filterPapers(papers, "  ").size)
        assertEquals("Ada Lovelace · 2024", CitationText.paperLabel(papers[1]))
    }
}

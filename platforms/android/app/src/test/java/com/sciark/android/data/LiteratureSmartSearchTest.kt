package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LiteratureSmartSearchTest {
    @Test
    fun parseExpandReadsFencedJsonAndBuildsDistinctQueries() {
        val reply = """
            ```json
            {"english":"microplastics AND sedimentation","chinese":"微塑料 沉积","concepts":["microplastics","sediment"]}
            ```
        """.trimIndent()
        val plan = LiteratureSmartSearch.parseExpand(reply)
        assertNotNull(plan)
        assertEquals("microplastics AND sedimentation", plan!!.english)
        assertEquals("微塑料 沉积", plan.chinese)
        assertEquals(listOf("microplastics", "sediment"), plan.concepts)
        assertEquals(listOf("原始问题", "microplastics AND sedimentation", "微塑料 沉积"), plan.queries("原始问题"))
        assertNull(LiteratureSmartSearch.parseExpand("not json"))
        assertNull(LiteratureSmartSearch.parseExpand("""{"english":"","chinese":""}"""))
        assertNull(LiteratureSmartSearch.parseExpand("""{"english":"x","concepts":["ok",1]}"""))
    }

    @Test
    fun parseRankEnforcesIndexScoreAndDuplicateRules() {
        val valid = LiteratureSmartSearch.parseRank(
            """{"summary":"总体分析","items":[{"index":0,"score":0.9,"reason":"主题高度相关"},{"index":1,"score":0.4,"reason":"方法相关"}]}""",
            candidateCount = 2,
        )
        assertNotNull(valid)
        assertEquals("总体分析", valid!!.summary)
        assertEquals(2, valid.items.size)
        assertEquals(0.9, valid.items[0].score, 0.0001)

        assertNull(LiteratureSmartSearch.parseRank("""{"summary":"x","items":[]}""", 2))
        assertNull(LiteratureSmartSearch.parseRank("""{"summary":"x","items":[{"index":2,"score":0.5,"reason":"r"}]}""", 2))
        assertNull(LiteratureSmartSearch.parseRank("""{"summary":"x","items":[{"index":0,"score":1.5,"reason":"r"}]}""", 2))
        assertNull(LiteratureSmartSearch.parseRank("""{"summary":"x","items":[{"index":0,"score":0.5,"reason":""}]}""", 2))
        assertNull(
            LiteratureSmartSearch.parseRank(
                """{"summary":"x","items":[{"index":0,"score":0.5,"reason":"a"},{"index":0,"score":0.4,"reason":"b"}]}""",
                2,
            ),
        )
    }

    @Test
    fun heuristicRankPrefersTitleMatchesAndHandlesCjkBigrams() {
        val records = listOf(
            PaperRecord(
                title = "Ocean acidification review",
                authors = listOf("Ada Lovelace"),
                year = 2024,
                venue = "Marine Letters",
                source = "crossref",
            ),
            PaperRecord(
                title = "微塑料沉积过程研究",
                authors = listOf("张三"),
                year = 2025,
                venue = "环境科学",
                abstractText = "讨论微塑料在河口沉积物中的迁移。",
                source = "campus-db-13",
            ),
        )
        val rankedEn = LiteratureSmartSearch.heuristicRank("microplastics sedimentation", records)
        assertEquals(2, rankedEn.size)
        assertTrue(rankedEn[0].score >= 0.0)
        val rankedCjk = LiteratureSmartSearch.heuristicRank("微塑料沉积", records)
        assertEquals("微塑料沉积过程研究", rankedCjk[0].record.title)
        assertTrue(rankedCjk[0].score > 0.5)
        assertTrue(rankedCjk[0].reason.contains("本地关键词匹配"))
    }

    @Test
    fun mergeAndDedupeMergesDoiAndTitleDuplicates() {
        val records = listOf(
            PaperRecord(
                title = "Hydrothermal vent ecology",
                authors = listOf("Ada Lovelace"),
                year = 2024,
                doi = "10.1000/ABC",
                abstractText = "short",
                source = "crossref",
            ),
            PaperRecord(
                title = "Hydrothermal vent ecology",
                authors = listOf("Ada Lovelace"),
                year = 2024,
                doi = "https://doi.org/10.1000/abc",
                abstractText = "a much longer abstract about vent ecosystems",
                venue = "Deep Sea Letters",
                source = "openalex",
            ),
            PaperRecord(
                title = "A different paper",
                authors = listOf("Grace Hopper"),
                year = 2023,
                source = "arxiv",
            ),
        )
        val merged = LiteratureSmartSearch.mergeAndDedupe(records)
        assertEquals(2, merged.size)
        assertEquals("a much longer abstract about vent ecosystems", merged[0].abstractText)
        assertEquals("Deep Sea Letters", merged[0].venue)
        assertEquals("10.1000/abc", merged[0].doi)
        assertEquals("A different paper", merged[1].title)
    }

    @Test
    fun rankCandidatesAreBoundedAndShapedForCoreTask() {
        val records = (0 until 40).map { index ->
            PaperRecord(title = "Paper $index", authors = listOf("Author $index"), year = 2020L + index, source = "arxiv")
        }
        val candidates = LiteratureSmartSearch.buildRankCandidates(records)
        assertEquals(LiteratureSmartSearch.MAX_RANK_CANDIDATES, candidates.size)
        val first = candidates.first()
        assertEquals(0, first["index"]?.let { (it as kotlinx.serialization.json.JsonPrimitive).content.toInt() })
        assertEquals("Paper 0", first["title"]?.let { (it as kotlinx.serialization.json.JsonPrimitive).content })
        assertTrue(first.containsKey("abstract"))
    }

    @Test
    fun campusQueryResolutionUsesTemplateKeysAndEncodesQuery() {
        val templates = mapOf(
            "cnki" to "https://wvpn.example.edu/https/token/kns?kw={q}&korder=SU",
            "campus-db-1" to "https://wvpn.example.edu/https/token/wos",
        )
        assertTrue(CampusLinks.hasTemplate("campus-cnki", templates))
        val direct = CampusLinks.resolveForQuery(
            "campus-cnki",
            templates,
            "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}&korder=SU",
            "microplastics sedimentation",
        )
        assertNotNull(direct)
        assertTrue(direct!!.embeddedQuery)
        assertEquals(
            "https://wvpn.example.edu/https/token/kns?kw=microplastics%20sedimentation&korder=SU",
            direct.url,
        )

        val entry = CampusLinks.resolveForQuery(
            "campus-db-1",
            templates,
            "https://www.webofscience.com/wos/woscc/basic-search",
            "urban heat",
        )
        assertNotNull(entry)
        assertFalse(entry!!.embeddedQuery)
        assertEquals("https://wvpn.example.edu/https/token/wos", entry.url)
        assertTrue(CampusPageBridge.autoSearchScript("urban \"heat\"").contains("autoSearch(\"urban \\\"heat\\\"\")"))
    }

    @Test
    fun autoSearchResultParsesSubmittedAndPausedReasons() {
        val submitted = CampusPageBridge.parseAutoSearch("""{"submitted":true,"reason":"clicked","selector":"#search"}""")
        assertTrue(submitted.submitted)
        assertEquals("clicked", submitted.reason)
        val paused = CampusPageBridge.parseAutoSearch("""{"submitted":false,"reason":"login-wall"}""")
        assertFalse(paused.submitted)
        assertEquals("login-wall", paused.reason)
        val escaped = CampusPageBridge.parseAutoSearch("\"{\\\"submitted\\\":false,\\\"reason\\\":\\\"captcha\\\"}\"")
        assertEquals("captcha", escaped.reason)
        val error = runCatching { CampusPageBridge.parseAutoSearch("""{"error":"bridge-missing"}""") }.exceptionOrNull()
        assertTrue(error is CoreException)
    }
}

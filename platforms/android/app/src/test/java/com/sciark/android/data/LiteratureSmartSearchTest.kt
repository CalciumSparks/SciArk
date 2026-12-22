package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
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

    @Test
    fun sourcePriorityMatchesCoreTieBreakOrder() {
        assertEquals(0, LiteratureSmartSearch.sourcePriority("crossref"))
        assertEquals(1, LiteratureSmartSearch.sourcePriority("openalex"))
        assertEquals(2, LiteratureSmartSearch.sourcePriority("europepmc"))
        assertEquals(3, LiteratureSmartSearch.sourcePriority("pubmed"))
        assertEquals(4, LiteratureSmartSearch.sourcePriority("arxiv"))
        assertEquals(5, LiteratureSmartSearch.sourcePriority("doaj"))
        assertEquals(6, LiteratureSmartSearch.sourcePriority("semanticscholar"))
        assertEquals(7, LiteratureSmartSearch.sourcePriority("google-scholar"))
        assertEquals(8, LiteratureSmartSearch.sourcePriority("google-research"))
        assertEquals(15, LiteratureSmartSearch.sourcePriority("manual"))
        assertEquals(16, LiteratureSmartSearch.sourcePriority(""))
        assertEquals(16, LiteratureSmartSearch.sourcePriority("   "))
        assertEquals(16, LiteratureSmartSearch.sourcePriority(null))
        assertEquals(20, LiteratureSmartSearch.sourcePriority("campus-db-13"))
        assertEquals(20, LiteratureSmartSearch.sourcePriority("campus-cnki"))
        assertEquals(0, LiteratureSmartSearch.sourcePriority("  Crossref "))
    }

    @Test
    fun supportsOpenAccessLinkRequiresHttpUrl() {
        assertTrue(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "a", url = "https://example.org/p.pdf")))
        assertTrue(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "b", url = "http://example.org/p")))
        assertFalse(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "c", url = "ftp://example.org/p")))
        assertFalse(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "d", url = "doi:10.1/x")))
        assertFalse(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "e", url = null)))
        assertFalse(LiteratureSmartSearch.supportsOpenAccessLink(PaperRecord(title = "f", url = "   ")))
    }

    @Test
    fun heuristicRankTieBreaksByPriorityYearAndOpenAccessLink() {
        // Equal title heuristics (same term match) → compare source priority first.
        val sameScore = listOf(
            PaperRecord(title = "urban heat", authors = listOf("A"), year = 2024, source = "unknown-db"),
            PaperRecord(title = "urban heat", authors = listOf("B"), year = 2024, source = "crossref"),
        )
        val bySource = LiteratureSmartSearch.heuristicRank("urban", sameScore)
        assertEquals("crossref", bySource[0].record.source)
        assertEquals("unknown-db", bySource[1].record.source)

        // Same source and score → newer year first; unknown year (null) last.
        val years = listOf(
            PaperRecord(title = "urban heat", authors = listOf("A"), year = null, source = "crossref"),
            PaperRecord(title = "urban heat", authors = listOf("B"), year = 2020, source = "crossref"),
            PaperRecord(title = "urban heat", authors = listOf("C"), year = 2024, source = "crossref"),
        )
        val byYear = LiteratureSmartSearch.heuristicRank("urban", years)
        assertEquals(listOf(2024L, 2020L, null), byYear.map { it.record.year })

        // Same source/year/score → open access link before no link; scores preserved.
        val oaLinks = listOf(
            PaperRecord(title = "urban heat", authors = listOf("A"), year = 2024, url = null, source = "crossref"),
            PaperRecord(title = "urban heat", authors = listOf("B"), year = 2024, url = "https://oa.example/p", source = "crossref"),
        )
        val byOa = LiteratureSmartSearch.heuristicRank("urban", oaLinks)
        assertEquals("B", byOa[0].record.authors.first())
        assertEquals(byOa[0].score, byOa[1].score, 0.0001)
    }

    @Test
    fun applyRankPlanTieBreaksEqualModelScores() {
        val records = listOf(
            PaperRecord(title = "one", authors = listOf("A"), year = 2024, url = null, source = "campus-db-1"),
            PaperRecord(title = "two", authors = listOf("B"), year = 2024, url = null, source = "crossref"),
            PaperRecord(title = "three", authors = listOf("C"), year = 2024, url = "https://oa.example", source = "crossref"),
            PaperRecord(title = "four", authors = listOf("D"), year = 2024, url = null, source = "openalex"),
        )
        val plan = LiteratureRankPlan(
            summary = "同分",
            items = listOf(
                LiteratureRankEntry(index = 0, score = 0.5, reason = "r0"),
                LiteratureRankEntry(index = 1, score = 0.5, reason = "r1"),
                LiteratureRankEntry(index = 2, score = 0.5, reason = "r2"),
                LiteratureRankEntry(index = 3, score = 0.7, reason = "r3"),
            ),
        )
        val ranked = LiteratureSmartSearch.applyRankPlan("q", records, plan)
        assertEquals(listOf("four", "three", "two", "one"), ranked.map { it.record.title })
        assertEquals(listOf(0.7, 0.5, 0.5, 0.5), ranked.map { it.score })
        assertEquals("r0", ranked.last().reason)
    }

    @Test
    fun buildSearchReportPayloadEncodesCamelCaseShapeAndNullables() {
        val payload = LiteratureSmartSearch.buildSearchReportPayload(
            query = "  urban heat  ",
            queries = listOf("urban heat", "urban heat island"),
            smart = true,
            modelExpandUsed = true,
            modelRankUsed = false,
            reports = listOf(
                SourceReport("crossref", "ok", 2, 120, null),
                SourceReport("openalex", "error", 0, 900, "timeout", rateLimited = true, suggestion = "稍后重试"),
            ),
            contributions = listOf(
                LiteratureSourceContribution("crossref", beforeDedupe = 2, unique = 2, merged = 0),
            ),
            totalBeforeDedupe = 3,
            duplicatesRemoved = 1,
            totalUnique = 2,
            returned = 2,
            notes = listOf("候选超过 30 篇，仅前 30 篇送入模型排序。"),
        )

        assertEquals("sciark-discovery-search-report@1", (payload["schema"] as JsonPrimitive).content)
        assertEquals("urban heat", (payload["query"] as JsonPrimitive).content)
        assertEquals(
            listOf("urban heat", "urban heat island"),
            (payload["queries"] as JsonArray).map { (it as JsonPrimitive).content },
        )
        assertEquals(true, (payload["smart"] as JsonPrimitive).content.toBoolean())
        assertEquals(true, (payload["modelExpandUsed"] as JsonPrimitive).content.toBoolean())
        assertEquals(false, (payload["modelRankUsed"] as JsonPrimitive).content.toBoolean())
        assertEquals(3, (payload["totalBeforeDedupe"] as JsonPrimitive).content.toInt())
        assertEquals(1, (payload["duplicatesRemoved"] as JsonPrimitive).content.toInt())
        assertEquals(2, (payload["totalUnique"] as JsonPrimitive).content.toInt())
        assertEquals(2, (payload["returned"] as JsonPrimitive).content.toInt())
        assertEquals(
            listOf("候选超过 30 篇，仅前 30 篇送入模型排序。"),
            (payload["notes"] as JsonArray).map { (it as JsonPrimitive).content },
        )
        val reports = payload["reports"] as JsonArray
        val first = reports[0] as JsonObject
        assertEquals("crossref", (first["source"] as JsonPrimitive).content)
        assertEquals(JsonNull, first["message"])
        assertEquals(JsonNull, first["suggestion"])
        assertEquals(false, (first["rateLimited"] as JsonPrimitive).content.toBoolean())
        val second = reports[1] as JsonObject
        assertEquals(true, (second["rateLimited"] as JsonPrimitive).content.toBoolean())
        assertEquals("稍后重试", (second["suggestion"] as JsonPrimitive).content)
        val contribution = (payload["contributions"] as JsonArray).single() as JsonObject
        assertEquals("crossref", (contribution["source"] as JsonPrimitive).content)
        assertEquals(2, (contribution["beforeDedupe"] as JsonPrimitive).content.toInt())
        assertEquals(2, (contribution["unique"] as JsonPrimitive).content.toInt())
        assertEquals(0, (contribution["merged"] as JsonPrimitive).content.toInt())
    }

    @Test
    fun formatReportJsonPrettyPrintsDiscoveryReport() {
        val report = DiscoveryReport(
            id = "rep-1",
            projectId = "p-1",
            kind = "search",
            query = "urban heat",
            payload = LiteratureSmartSearch.buildSearchReportPayload(
                query = "urban heat",
                queries = listOf("urban heat"),
                smart = false,
                modelExpandUsed = false,
                modelRankUsed = false,
                reports = emptyList(),
                contributions = emptyList(),
                totalBeforeDedupe = 0,
                duplicatesRemoved = 0,
                totalUnique = 0,
                returned = 0,
                notes = emptyList(),
            ),
            createdAt = "2026-03-01T08:00:00Z",
        )
        val json = LiteratureSmartSearch.formatReportJson(report)
        assertEquals(json, LiteratureSmartSearch.reportJson(report))
        assertTrue(json.contains("\n"))
        assertTrue(json.contains("\"id\": \"rep-1\""))
        assertTrue(json.contains("\"kind\": \"search\""))
        assertTrue(json.contains("\"schema\": \"sciark-discovery-search-report@1\""))
        // Round-trips through the contract serializer with payload preserved.
        val decoded = CoreContract.json.decodeFromString(DiscoveryReport.serializer(), json)
        assertEquals("rep-1", decoded.id)
        assertEquals("p-1", decoded.projectId)
        assertTrue(decoded.payload is JsonObject)
    }

    @Test
    fun buildContributionsFromRecordsApproximatesMergedCounts() {
        val records = listOf(
            PaperRecord(title = "a", source = "crossref"),
            PaperRecord(title = "b", source = "crossref"),
            PaperRecord(title = "c", source = "campus-cnki"),
        )
        val contributions = LiteratureSmartSearch.buildContributionsFromRecords(records, totalBeforeDedupe = 5)
        assertEquals(2, contributions.size)
        assertEquals("crossref", contributions[0].source)
        assertEquals(4, contributions[0].beforeDedupe)
        assertEquals(2, contributions[0].unique)
        assertEquals(2, contributions[0].merged)
        assertEquals("campus-cnki", contributions[1].source)
        assertEquals(1, contributions[1].beforeDedupe)
        assertEquals(1, contributions[1].unique)
        assertEquals(0, contributions[1].merged)
        assertTrue(LiteratureSmartSearch.buildContributionsFromRecords(emptyList()).isEmpty())
    }
}

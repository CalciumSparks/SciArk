package com.sciark.android.data

import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SynthesisContractsTest {

    private class RecordingCore(
        private val responder: (CoreRequest) -> String,
    ) : SciArkCoreClient {
        val requests = mutableListOf<CoreRequest>()
        override fun invoke(request: String): String {
            val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
            requests += parsed
            return responder(parsed)
        }
    }

    private fun ok(id: String, resultJson: String): String =
        """{"id":"$id","ok":true,"result":$resultJson}"""

    private val matrixJson = """
        {"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","draftTitle":"论文",
         "generatedAt":"2026-12-23T00:00:00Z","revision":4,
         "summary":{"claims":3,"accepted":1,"proposed":1,"rejected":0,"stale":1,"evidenceCards":2,
           "activeEvidence":1,"staleEvidence":1,"papers":2,"conflicts":1},
         "rows":[{"id":"c1","claimText":"准确率为 85%","claimHash":"ch","sectionKey":"section-1",
           "sectionTitle":"结果","blockIndex":2,"relation":"support","confidence":0.9,"status":"accepted",
           "anchorInRange":false,"evidenceCardId":"e1","passageId":"ps1","sourceStatus":"evidence_missing",
           "evidence":{"cardId":"e1","passageId":"ps1","passageText":"段落原文","passageHash":"ph",
             "quote":"准确率 85%","quoteHash":"qh","evidenceStatus":"active","sourceType":"fulltext",
             "sourceId":"src","locator":{"page":4},"paperId":"paper-1","paperTitle":"论文 A",
             "paperAuthors":["张三"],"paperYear":2024,"citationKey":"zhang2024","page":4,"linkedNoteIds":["n1"]}},
          {"id":"c2","claimText":"无证据断言","claimHash":"ch2","sectionKey":"section-2","blockIndex":0,
           "relation":"mention","confidence":0.0,"status":"proposed","passageId":"ps2"}],
         "conflicts":[{"id":"cf1","kind":"relation_conflict","claimText":"准确率为 85%","sectionKey":"section-1",
           "blockIndex":2,"summary":"支持与矛盾并存","alternative":"样本差异","question":"样本量是否足够？",
           "supports":[{"claimId":"c1","passageId":"ps1","evidenceCardId":"e1","relation":"support","status":"accepted",
             "paperId":"paper-1","paperTitle":"论文 A","quote":"支持摘录"}],
           "contradicts":[{"claimId":"c2","passageId":"ps2","relation":"contradict","status":"proposed",
             "paperId":"paper-2","paperTitle":"论文 B","quote":"矛盾摘录"}],
           "needsMaterial":["补充原文"]}],
         "evidence":[{"cardId":"e1","passageId":"ps1","paperTitle":"论文 A"}]}
    """.trimIndent()

    @Test
    fun `matrix decodes rows conflicts and nested evidence`() {
        val matrix = CoreContract.json.decodeFromString(SynthesisMatrixDto.serializer(), matrixJson)
        assertEquals("sciark-synthesis@1", matrix.schema)
        assertEquals(4, matrix.revision)
        assertEquals("论文", matrix.draftTitle)
        assertEquals(3, matrix.summary.claims)
        assertEquals(1, matrix.summary.conflicts)
        assertEquals(2, matrix.rows.size)
        val row = matrix.rows[0]
        assertEquals(2, row.blockIndex)
        assertEquals("结果", row.sectionTitle)
        assertFalse(row.anchorInRange)
        assertEquals("support", row.relation)
        assertEquals(0.9, row.confidence, 0.0001)
        assertEquals("evidence_missing", row.sourceStatus)
        val evidence = row.evidence!!
        assertEquals("e1", evidence.cardId)
        assertEquals("段落原文", evidence.passageText)
        assertEquals("论文 A", evidence.paperTitle)
        assertEquals(2024, evidence.paperYear)
        assertEquals(4, evidence.page)
        assertEquals(listOf("n1"), evidence.linkedNoteIds)
        assertEquals(listOf("张三"), evidence.paperAuthors)
        assertTrue(evidence.locator.toString().contains("page"))
        assertNull(matrix.rows[1].evidence)
        val conflict = matrix.conflicts.single()
        assertEquals("relation_conflict", conflict.kind)
        assertEquals("c1", conflict.supports.single().claimId)
        assertEquals("论文 B", conflict.contradicts.single().paperTitle)
        assertEquals(listOf("补充原文"), conflict.needsMaterial)
        assertEquals(1, matrix.evidence.size)
    }

    @Test
    fun `graph and conflicts decode fixtures with tolerant defaults`() {
        val graph = CoreContract.json.decodeFromString(
            SynthesisGraphDto.serializer(),
            """{"schema":"sciark-graph@1","projectId":"p1","draftId":"d1","generatedAt":"t",
                "nodes":[{"id":"n1","type":"claim","label":"断言 1","paperId":"paper-1","sectionKey":"section-1",
                  "blockIndex":1,"status":"accepted","meta":{"score":0.5}},
                 {"id":"n2","type":"paper","label":"论文 A"}],
                "edges":[{"id":"ed1","from":"n1","to":"n2","kind":"support","label":"支持"}],
                "summary":{"nodes":2,"edges":1,"claims":1,"evidence":0,"papers":1,"conflicts":0},"future":1}""",
        )
        assertEquals(2, graph.nodes.size)
        assertEquals("claim", graph.nodes[0].type)
        assertEquals(1, graph.nodes[0].blockIndex)
        assertNull(graph.nodes[1].blockIndex)
        assertTrue(graph.nodes[0].meta.toString().contains("0.5"))
        assertEquals("support", graph.edges.single().kind)
        assertEquals(1, graph.summary.edges)

        val conflicts = CoreContract.json.decodeFromString(
            SynthesisConflictsDto.serializer(),
            """{"schema":"sciark-conflicts@1","projectId":"p1","draftId":"","generatedAt":"t",
                "conflicts":[{"id":"cf1","kind":"relation_conflict","claimText":"断言","summary":"摘要"}],
                "summary":{"conflicts":1}}""",
        )
        assertEquals(1, conflicts.conflicts.size)
        assertEquals(1, conflicts.summary.conflicts)
        assertTrue(conflicts.conflicts.single().supports.isEmpty())
    }

    @Test
    fun `recompute decodes match mismatch and cannot_verify results`() {
        val result = CoreContract.json.decodeFromString(
            RecomputeResultDto.serializer(),
            """{"schema":"sciark-recompute@1","projectId":"p1","draftId":"d1","generatedAt":"t",
                "items":[
                  {"id":"r1","kind":"arithmetic","verdict":"match","claim":"1+2=3","detail":"吻合","inputs":["1","2","3"],
                    "source":{"passageId":"ps1","evidenceCardId":"e1","paperTitle":"论文 A"},
                    "anchor":{"sectionKey":"section-1","sectionTitle":"结果","paragraphIndex":1,"snippet":"1+2=3"}},
                  {"id":"r2","kind":"percentage","verdict":"mismatch","claim":"50%","detail":"不一致","inputs":["0.4"],
                    "source":{},"anchor":{"sectionKey":"section-1","paragraphIndex":2,"snippet":""}},
                  {"id":"r3","kind":"citation_p","verdict":"cannot_verify","claim":"[P9]","detail":"未知编号","inputs":[],
                    "anchor":{}}],
                "summary":{"total":3,"match":1,"mismatch":1,"cannotVerify":1},
                "filters":{"sectionKey":"section-1","blockIndex":0}}""",
        )
        assertEquals(3, result.items.size)
        assertEquals("arithmetic", result.items[0].kind)
        assertEquals("match", result.items[0].verdict)
        assertEquals(listOf("1", "2", "3"), result.items[0].inputs)
        assertEquals("论文 A", result.items[0].source.paperTitle)
        assertEquals(1, result.items[0].anchor.paragraphIndex)
        assertEquals("结果", result.items[0].anchor.sectionTitle)
        assertEquals("percentage", result.items[1].kind)
        assertEquals("mismatch", result.items[1].verdict)
        assertNull(result.items[1].source.paperTitle)
        assertEquals("citation_p", result.items[2].kind)
        assertEquals("cannot_verify", result.items[2].verdict)
        assertEquals(-1, result.items[2].anchor.paragraphIndex)
        assertEquals(1, result.summary.match)
        assertEquals(1, result.summary.mismatch)
        assertEquals(1, result.summary.cannotVerify)
        assertEquals("section-1", result.filters.sectionKey)
        assertEquals(0, result.filters.blockIndex)
    }

    @Test
    fun `research map generate save list get delete decode fixtures`() {
        val mapJson = """{"schema":"sciark-researchmap@1","projectId":"p1","label":"初稿地图","draftId":"d1",
            "revision":2,"generatedAt":"t",
            "topics":[{"topic":"热岛","paperCount":2,"analyzed":1,"missingAnalysis":1,
              "stances":{"supports":1,"mixed":1,"refutes":0,"unclear":0},
              "designs":["实证"],"methods":["回归"],"populations":["城区"],
              "evidenceCount":2,"activeEvidence":1,"claimCount":1,
              "papers":[{"paperId":"paper-1","title":"论文 A","year":2024,"stance":"supports","design":"实证"}]}],
            "methods":[{"name":"回归","count":2,"paperIds":["paper-1","paper-2"]}],
            "populations":[{"name":"城区","count":1,"paperIds":["paper-1"]}],
            "controversies":[{"id":"cf1","kind":"relation_conflict","claimText":"断言","summary":"摘要"}],
            "gaps":[{"topic":"热岛","kind":"missing_analysis","detail":"缺少分析"}],
            "evidenceGaps":[{"topic":"热岛","kind":"evidence_gap","detail":"缺少证据"}],
            "counts":{"papers":2,"analyzed":1,"missingAnalysis":1,"evidence":2,"activeEvidence":1,
              "staleEvidence":1,"claims":1,"acceptedClaims":1,"pendingClaims":0,"materials":3,
              "notes":4,"glossaryTerms":5},"future":true}"""
        val generated = CoreContract.json.decodeFromString(
            ResearchMapResult.serializer(),
            """{"map":$mapJson}""",
        )
        val map = generated.map
        assertEquals("初稿地图", map.label)
        assertEquals(2, map.revision)
        assertEquals(1, map.topics.size)
        assertEquals("热岛", map.topics[0].topic)
        assertEquals(1, map.topics[0].stances.supports)
        assertEquals(1, map.topics[0].stances.mixed)
        assertEquals("回归", map.methods.single().name)
        assertEquals(listOf("paper-1", "paper-2"), map.methods.single().paperIds)
        assertEquals("城区", map.populations.single().name)
        assertEquals("relation_conflict", map.controversies.single().kind)
        assertEquals("missing_analysis", map.gaps.single().kind)
        assertEquals("evidence_gap", map.evidenceGaps.single().kind)
        assertEquals(3, map.counts.materials)
        assertEquals(4, map.counts.notes)
        assertEquals(5, map.counts.glossaryTerms)
        assertEquals(1, map.counts.missingAnalysis)

        val metaJson = """{"id":"snap1","projectId":"p1","label":"初稿地图","draftId":"d1","revision":2,
            "contentHash":"abcdef0123456789","createdAt":"2026-12-23T00:00:00Z",
            "counts":{"papers":2,"analyzed":1,"missingAnalysis":1,"evidence":2,"activeEvidence":1,
              "staleEvidence":1,"claims":1,"acceptedClaims":1,"pendingClaims":0,"materials":3,"notes":4,"glossaryTerms":5}}"""
        val saved = CoreContract.json.decodeFromString(
            ResearchMapSaveResult.serializer(),
            """{"snapshot":$metaJson}""",
        )
        assertEquals("snap1", saved.snapshot.id)
        assertEquals("abcdef0123456789", saved.snapshot.contentHash)
        assertEquals(2, saved.snapshot.counts.papers)

        val list = CoreContract.json.decodeFromString(
            ResearchMapListResult.serializer(),
            """{"snapshots":[$metaJson]}""",
        )
        assertEquals(1, list.snapshots.size)

        val fetched = CoreContract.json.decodeFromString(
            ResearchMapGetResult.serializer(),
            """{"snapshot":{"id":"snap1","projectId":"p1","label":"初稿地图","draftId":"d1","revision":2,
                "contentHash":"abcdef0123456789","createdAt":"t","counts":{"papers":2},"payload":$mapJson}}""",
        )
        assertEquals("snap1", fetched.snapshot.id)
        assertEquals("热岛", fetched.snapshot.payload.topics.single().topic)
        assertEquals(2, fetched.snapshot.counts.papers)
    }

    @Test
    fun `research map diff decodes before after json values tolerating missing fields`() {
        val diff = CoreContract.json.decodeFromString(
            ResearchMapDiffDto.serializer(),
            """{"schema":"sciark-researchmap-diff@1",
                "from":{"id":"s1","label":"旧","revision":1,"contentHash":"h1","createdAt":"t1","counts":{"papers":1}},
                "to":{"id":"s2","label":"新","revision":2,"contentHash":"h2","createdAt":"t2","counts":{"papers":2}},
                "sameContent":false,
                "topicsAdded":["新主题"],"topicsRemoved":["旧主题"],
                "topicChanges":[{"topic":"热岛","change":"changed","fields":[
                    {"name":"paperCount","before":1,"after":2},
                    {"name":"designs","before":["实证"],"after":["实证","实验"]},
                    {"name":"note","before":"旧文","after":null},
                    {"name":"newField","after":true}]}],
                "methodsAdded":["回归"],"methodsRemoved":[],
                "gapsAdded":[{"topic":"热岛","kind":"missing_analysis","detail":"缺少分析"}],
                "gapsRemoved":[],
                "controversiesAdded":[{"id":"cf1","claimText":"断言","summary":"摘要"}],
                "controversiesRemoved":[],
                "counts":[{"name":"papers","before":1,"after":2},{"name":"notes","after":4}],
                "summary":"新增 1 个主题","extra":1}""",
        )
        assertFalse(diff.sameContent)
        assertEquals("s1", diff.from.id)
        assertEquals("s2", diff.to.id)
        assertEquals(listOf("新主题"), diff.topicsAdded)
        assertEquals(listOf("旧主题"), diff.topicsRemoved)
        val change = diff.topicChanges.single()
        assertEquals("热岛", change.topic)
        assertEquals("changed", change.change)
        assertEquals("paperCount", change.fields[0].name)
        assertEquals("1", change.fields[0].before.toString())
        assertEquals("2", change.fields[0].after.toString())
        assertTrue(change.fields[1].before.toString().contains("实证"))
        assertNull(change.fields[2].after)
        assertNull(change.fields[3].before)
        assertEquals("true", change.fields[3].after.toString())
        assertEquals(listOf("回归"), diff.methodsAdded)
        assertTrue(diff.methodsRemoved.isEmpty())
        assertEquals(1, diff.gapsAdded.size)
        assertEquals(1, diff.controversiesAdded.size)
        assertEquals("papers", diff.counts[0].name)
        assertNull(diff.counts[1].before)
        assertEquals("新增 1 个主题", diff.summary?.jsonPrimitive?.content)
    }

    @Test
    fun `params builders omit blank optional fields and clamp limit`() {
        assertEquals(
            mapOf("projectId" to "p1"),
            SynthesisParams.matrixParams(" p1 ", null).let { obj -> obj.keys.associateWith { obj[it]!!.jsonPrimitive.content } },
        )
        assertFalse(SynthesisParams.matrixParams("p1", "  ").containsKey("draftId"))
        assertEquals("d1", SynthesisParams.matrixParams("p1", " d1 ")["draftId"]!!.jsonPrimitive.content)
        assertFalse(SynthesisParams.graphParams("p1", null).containsKey("draftId"))
        assertFalse(SynthesisParams.conflictsParams("p1", "").containsKey("draftId"))

        val recomputeAll = SynthesisParams.recomputeParams("p1", null, "  ", null)
        assertEquals(setOf("projectId"), recomputeAll.keys)
        val recomputeFiltered = SynthesisParams.recomputeParams("p1", "d1", " section-1 ", 0)
        assertEquals("section-1", recomputeFiltered["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("0", recomputeFiltered["blockIndex"]!!.jsonPrimitive.content)

        assertFalse(SynthesisParams.researchMapGenerateParams("p1", " ", null).containsKey("label"))
        val generate = SynthesisParams.researchMapGenerateParams("p1", " 初稿 ", "d1")
        assertEquals("初稿", generate["label"]!!.jsonPrimitive.content)
        assertEquals("d1", generate["draftId"]!!.jsonPrimitive.content)
        assertFalse(SynthesisParams.researchMapSaveParams("p1", "", null).containsKey("label"))
        assertEquals(setOf("projectId"), SynthesisParams.researchMapListParams("p1", null).keys)
        assertEquals("200", SynthesisParams.researchMapListParams("p1", 999)["limit"]!!.jsonPrimitive.content)
        assertEquals("1", SynthesisParams.researchMapListParams("p1", 0)["limit"]!!.jsonPrimitive.content)

        val get = SynthesisParams.researchMapGetParams(" p1 ", " s1 ")
        assertEquals("p1", get["projectId"]!!.jsonPrimitive.content)
        assertEquals("s1", get["id"]!!.jsonPrimitive.content)
        val diff = SynthesisParams.researchMapDiffParams("p1", " s1 ", " s2 ")
        assertEquals("s1", diff["fromId"]!!.jsonPrimitive.content)
        assertEquals("s2", diff["toId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository dispatches all synthesis rpcs with exact method names and params`() {
        val mapJson = """{"map":{"schema":"sciark-researchmap@1","projectId":"p1","label":"地图","revision":1,
            "topics":[],"counts":{"papers":1}}}"""
        val metaJson = """{"id":"s1","projectId":"p1","label":"地图","revision":1,"contentHash":"h","createdAt":"t","counts":{"papers":1}}"""
        val core = RecordingCore { request ->
            when (request.method) {
                "synthesis.matrix" -> ok(request.id, """{"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","revision":1,"summary":{"claims":0},"rows":[],"conflicts":[],"evidence":[]}""")
                "synthesis.graph" -> ok(request.id, """{"projectId":"p1","nodes":[],"edges":[],"summary":{"nodes":0}}""")
                "synthesis.conflicts" -> ok(request.id, """{"projectId":"p1","conflicts":[],"summary":{"conflicts":0}}""")
                "synthesis.recompute" -> ok(request.id, """{"schema":"sciark-recompute@1","projectId":"p1","items":[],"summary":{"total":0},"filters":{}}""")
                "researchmap.generate" -> ok(request.id, mapJson)
                "researchmap.save" -> ok(request.id, """{"snapshot":$metaJson}""")
                "researchmap.list" -> ok(request.id, """{"snapshots":[$metaJson]}""")
                "researchmap.get" -> ok(request.id, """{"snapshot":{"id":"s1","projectId":"p1","revision":1,"payload":{"projectId":"p1","topics":[]}}}""")
                "researchmap.delete" -> ok(request.id, """{"deleted":true}""")
                "researchmap.diff" -> ok(request.id, """{"from":{"id":"s1"},"to":{"id":"s2"},"sameContent":true,"summary":"一致"}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req" })

        assertEquals(1, repo.synthesisMatrix("p1").revision)
        assertEquals(0, repo.synthesisGraph("p1").summary.nodes)
        assertEquals(0, repo.synthesisConflicts("p1").summary.conflicts)
        assertEquals(0, repo.recomputeSynthesis("p1", sectionKey = "section-1", blockIndex = 2).summary.total)
        assertEquals("地图", repo.generateResearchMap("p1", "地图").map.label)
        assertEquals("s1", repo.saveResearchMap("p1").snapshot.id)
        assertEquals(1, repo.listResearchMaps("p1").snapshots.size)
        assertEquals("s1", repo.getResearchMap("p1", "s1").snapshot.id)
        assertTrue(repo.deleteResearchMap("p1", "s1").deleted)
        assertTrue(repo.diffResearchMaps("p1", "s1", "s2").sameContent)

        assertEquals(
            listOf(
                "synthesis.matrix", "synthesis.graph", "synthesis.conflicts", "synthesis.recompute",
                "researchmap.generate", "researchmap.save", "researchmap.list", "researchmap.get",
                "researchmap.delete", "researchmap.diff",
            ),
            core.requests.map { it.method },
        )
        val recomputeParams = core.requests[3].params
        assertEquals("p1", recomputeParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("section-1", recomputeParams["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("2", recomputeParams["blockIndex"]!!.jsonPrimitive.content)
        assertFalse("blank draftId is omitted", recomputeParams.containsKey("draftId"))
        val diffParams = core.requests[9].params
        assertEquals("s1", diffParams["fromId"]!!.jsonPrimitive.content)
        assertEquals("s2", diffParams["toId"]!!.jsonPrimitive.content)
        assertEquals("s1", core.requests[7].params["id"]!!.jsonPrimitive.content)
    }

    @Test
    fun `unknown methods surface as unsupported core hint helper`() {
        val core = RecordingCore { request ->
            """{"id":"${request.id}","ok":false,"error":{"code":"unknown_method","message":"unknown"}}"""
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req" })
        try {
            repo.synthesisMatrix("p1")
            throw AssertionError("expected CoreException")
        } catch (e: CoreException) {
            assertEquals("unknown_method", e.code)
            val hint = SynthesisLabels.unsupportedMessage(e)
            assertTrue(hint!!.contains("0.26.0"))
        }
        // DemoCore also reports unsupported_method for unknown RPCs.
        assertTrue(SynthesisLabels.unsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("0.26.0"))
        assertTrue(SynthesisLabels.unsupportedMessage(CoreException("unsupported", "demo"))!!.contains("0.26.0"))
        assertNull(SynthesisLabels.unsupportedMessage(CoreException("invalid_params", "x")))
        assertNull(SynthesisLabels.unsupportedMessage(IllegalStateException("boom")))
    }
}

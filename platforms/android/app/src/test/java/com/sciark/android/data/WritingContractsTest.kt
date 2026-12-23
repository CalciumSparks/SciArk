package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingContractsTest {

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

    @Test
    fun `preview diff decodes hunks stats and guard violations`() {
        val raw = """
            {"schema":"sciark-editor@1","same":false,
             "hunks":[
               {"index":0,"kind":"equal","original":"第一句。","proposed":"第一句。"},
               {"index":1,"kind":"delete","original":"多余的话。","proposed":""},
               {"index":2,"kind":"insert","original":"","proposed":"补充引用 [P1]。"}],
             "stats":{"originalChars":12,"proposedChars":18,"equalChars":6,"insertedChars":10,"deletedChars":6},
             "guard":{"ok":false,"violations":[{"code":"unsupported_claim","detail":"新增未核实数值"}],
               "summary":"2 项检查未通过"},"future":1}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(EditorDiffPreviewResult.serializer(), raw)
        assertEquals("sciark-editor@1", result.schema)
        assertFalse(result.same)
        assertEquals(3, result.hunks.size)
        assertEquals(listOf("equal", "delete", "insert"), result.hunks.map { it.kind })
        assertEquals("第一句。", result.hunks[0].original)
        assertEquals("补充引用 [P1]。", result.hunks[2].proposed)
        assertEquals(12, result.stats.originalChars)
        assertEquals(18, result.stats.proposedChars)
        assertEquals(6, result.stats.equalChars)
        assertEquals(10, result.stats.insertedChars)
        assertEquals(6, result.stats.deletedChars)
        assertFalse(result.guard.ok)
        assertEquals("unsupported_claim", result.guard.violations.single().code)
        assertEquals("新增未核实数值", result.guard.violations.single().detail)
        assertEquals("2 项检查未通过", result.guard.summary)

        val minimal = CoreContract.json.decodeFromString(EditorDiffPreviewResult.serializer(), "{}")
        assertTrue(minimal.hunks.isEmpty())
        assertTrue(minimal.guard.ok)
        assertEquals(0, minimal.stats.insertedChars)
    }

    @Test
    fun `applyPartial decodes applied and stale responses reusing suggestion and draft`() {
        val appliedRaw = """
            {"suggestion":{"id":"s1","projectId":"p1","draftId":"d1","sectionKey":"section-1","blockIndex":0,
               "originalText":"旧句","proposedText":"新句。补充。","source":"ai","status":"accepted",
               "decidedAt":"2026-12-23T00:00:00Z"},
             "applied":true,
             "draft":{"id":"d1","projectId":"p1","title":"论文",
               "sections":[{"key":"section-1","title":"引言","content":"新句。旧句。","wordCount":7}],
               "latexSource":"","createdAt":"t0","updatedAt":"t1"},
             "appliedHunks":[1],"skippedHunks":[0,2],"mergedText":"新句。旧段。"}
        """.trimIndent()
        val applied = CoreContract.json.decodeFromString(EditorApplyPartialResult.serializer(), appliedRaw)
        assertTrue(applied.applied)
        assertEquals("accepted", applied.suggestion.status)
        assertEquals("s1", applied.suggestion.id)
        assertEquals(listOf(1), applied.appliedHunks)
        assertEquals(listOf(0, 2), applied.skippedHunks)
        assertEquals("新句。旧段。", applied.mergedText)
        val draft = applied.draft!!
        assertEquals("d1", draft.id)
        assertEquals("新句。旧句。", draft.sections.single().content)
        assertEquals(7, draft.sections.single().wordCount)

        val staleRaw = """
            {"suggestion":{"id":"s2","status":"stale"},"applied":false,"draft":null,
             "appliedHunks":[],"skippedHunks":[1],"mergedText":""}
        """.trimIndent()
        val stale = CoreContract.json.decodeFromString(EditorApplyPartialResult.serializer(), staleRaw)
        assertFalse(stale.applied)
        assertNull(stale.draft)
        assertEquals("stale", stale.suggestion.status)
        assertTrue(stale.appliedHunks.isEmpty())

        val minimal = CoreContract.json.decodeFromString(EditorApplyPartialResult.serializer(), "{}")
        assertFalse(minimal.applied)
        assertNull(minimal.draft)
    }

    @Test
    fun `revert decodes reverted and not reverted results`() {
        val raw = """
            {"suggestion":{"id":"s1","status":"reverted"},"reverted":true,
             "draft":{"id":"d1","projectId":"p1","title":"论文","sections":[],"latexSource":"","createdAt":"t","updatedAt":"t2"},
             "reason":"恢复原段落并追加恢复修订"}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(EditorRevertResult.serializer(), raw)
        assertTrue(result.reverted)
        assertEquals("reverted", result.suggestion.status)
        assertEquals("d1", result.draft!!.id)
        assertEquals("恢复原段落并追加恢复修订", result.reason)

        val failed = CoreContract.json.decodeFromString(
            EditorRevertResult.serializer(),
            """{"suggestion":{"id":"s1","status":"accepted"},"reverted":false,"draft":null,"reason":"paragraph changed"}""",
        )
        assertFalse(failed.reverted)
        assertNull(failed.draft)
        assertEquals("paragraph changed", failed.reason)
    }

    @Test
    fun `longform audit decodes chapters budgets actuals warnings and completeBlocked`() {
        val raw = """
            {"schema":"sciark-longform@1","projectId":"p1","built":true,
             "chapters":[{"chapterId":"ch1","title":"引言","order":1,"sectionKey":"section-1","status":"drafting",
               "words":1200,"actualWords":1300,"targetWords":4000,"percent":32,
               "contract":{"papers":12,"citations":30,"figures":2},
               "actual":{"papers":5,"citations":10,"figures":1},
               "warnings":[{"kind":"budget_deficit","message":"引用数低于预算"}]},
              {"chapterId":"ch2","title":"方法","order":2,"sectionKey":"section-2","status":"planned",
               "words":0,"actualWords":0,"targetWords":3000,"percent":0}],
             "warnings":["第 2 章尚未开始"],"completeBlocked":true,
             "summary":{"chapters":2,"done":0,"planned":1,"drafting":1,"words":1300,"targetWords":7000,"percent":0}}
        """.trimIndent()
        val audit = CoreContract.json.decodeFromString(LongformAuditResult.serializer(), raw)
        assertEquals("sciark-longform@1", audit.schema)
        assertTrue(audit.built)
        assertEquals(2, audit.chapters.size)
        val first = audit.chapters[0]
        assertEquals("ch1", first.chapterId)
        assertEquals("section-1", first.sectionKey)
        assertEquals("drafting", first.status)
        assertEquals(1200, first.words)
        assertEquals(1300, first.actualWords)
        assertEquals(4000, first.targetWords)
        assertEquals(32, first.percent)
        assertEquals(12, first.contract.papers)
        assertEquals(5, first.actual.papers)
        assertEquals(30, first.contract.citations)
        assertEquals("budget_deficit", first.warnings.single().kind)
        assertEquals("引用数低于预算", first.warnings.single().message)
        assertEquals(listOf("第 2 章尚未开始"), audit.warnings)
        assertTrue(audit.completeBlocked)
        assertEquals(2, audit.summary.chapters)
        assertEquals(1, audit.summary.planned)
        assertEquals(1, audit.summary.drafting)
        assertEquals(1300, audit.summary.words)
        assertEquals(0, audit.summary.done)

        val unbuilt = CoreContract.json.decodeFromString(LongformAuditResult.serializer(), """{"built":false}""")
        assertFalse(unbuilt.built)
        assertFalse(unbuilt.completeBlocked)
        assertTrue(unbuilt.chapters.isEmpty())
        assertEquals(0, unbuilt.summary.chapters)
    }

    @Test
    fun `bilingual pair list and compare decode issues with nullable source and target`() {
        val pairJson = """
            {"id":"bp1","projectId":"p1","draftId":"d1","sectionKey":"section-1","sectionTitle":"引言",
             "blockIndex":0,"lang":"en","text":"This study.","textHash":"th",
             "sourceText":"本研究。","sourceHash":"sh","currentSourceHash":"sh2","sourceChanged":true,
             "updatedAt":"2026-12-23T00:00:00Z"}
        """.trimIndent()
        val saved = CoreContract.json.decodeFromString(BilingualSaveResult.serializer(), """{"pair":$pairJson}""")
        val pair = saved.pair
        assertEquals("bp1", pair.id)
        assertEquals("en", pair.lang)
        assertEquals("This study.", pair.text)
        assertEquals(0, pair.blockIndex)
        assertTrue(pair.sourceChanged)
        assertEquals("sh2", pair.currentSourceHash)

        val listed = CoreContract.json.decodeFromString(
            BilingualListResult.serializer(),
            """{"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1","pairs":[$pairJson],"summary":{"pairs":1,"sourceChanged":1}}""",
        )
        assertEquals(1, listed.pairs.size)
        assertEquals(1, listed.summary.pairs)
        assertEquals(1, listed.summary.sourceChanged)

        val compareRaw = """
            {"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1",
             "pairs":[
               {"id":"","projectId":"p1","sectionKey":"section-1","sectionTitle":"引言","blockIndex":1,"lang":"en",
                "sourceLang":"zh","sourceText":"源段","translatedText":"","sourceHash":"h","currentSourceHash":"h",
                "sourceChanged":false,"status":"missing",
                "issues":[{"kind":"missing_translation","detail":"尚无译文","source":"源段","target":null}]},
               {"id":"bp2","sectionKey":"section-1","sectionTitle":"引言","blockIndex":2,"lang":"en",
                "sourceLang":"zh","sourceText":"样本量为 42。","translatedText":"The sample is 24.","status":"needs_review",
                "sourceChanged":true,
                "issues":[{"kind":"number","detail":"数字 42 与 24 不一致","source":"42","target":"24"}]},
               {"id":"bp3","sectionKey":"section-1","blockIndex":0,"lang":"en","sourceLang":"zh",
                "sourceText":"一致。","translatedText":"Aligned.","status":"aligned","issues":[]}],
             "summary":{"paragraphs":3,"translated":2,"missing":1,"aligned":1,"needsReview":1}}
        """.trimIndent()
        val compare = CoreContract.json.decodeFromString(BilingualCompareResult.serializer(), compareRaw)
        assertEquals("sciark-bilingual@1", compare.schema)
        assertEquals(3, compare.pairs.size)
        assertEquals(3, compare.summary.paragraphs)
        assertEquals(2, compare.summary.translated)
        assertEquals(1, compare.summary.missing)
        assertEquals(1, compare.summary.aligned)
        assertEquals(1, compare.summary.needsReview)
        val missing = compare.pairs[0]
        assertEquals("missing", missing.status)
        assertEquals("zh", missing.sourceLang)
        assertEquals("missing_translation", missing.issues.single().kind)
        assertEquals("源段", missing.issues.single().source)
        assertNull(missing.issues.single().target)
        val review = compare.pairs[1]
        assertEquals("needs_review", review.status)
        assertTrue(review.sourceChanged)
        assertEquals("number", review.issues.single().kind)
        assertEquals("42", review.issues.single().source)
        assertEquals("24", review.issues.single().target)
        assertEquals("aligned", compare.pairs[2].status)
        assertTrue(compare.pairs[2].issues.isEmpty())
    }

    @Test
    fun `reference check decodes candidates reports savedReportId and boundary`() {
        val raw = """
            {"schema":"sciark-reference-check@1","query":"10.1000/xyz","doi":"10.1000/xyz","title":null,
             "candidates":[
               {"index":0,"title":"Paper A","authors":["Zhang","Li","Wang","Zhao"],"year":2024,
                "venue":"Journal X","doi":"10.1000/xyz","url":"https://doi.org/10.1000/xyz","source":"crossref","match":"doi_match"},
               {"index":1,"title":"Paper B","authors":[],"year":null,"venue":"","doi":null,"url":null,
                "source":"arxiv","match":"unconfirmed"}],
             "reports":[
               {"source":"crossref","status":"ok","count":1,"ms":120,"rateLimited":false},
               {"source":"arxiv","status":"error","count":0,"ms":30,"message":"timeout","suggestion":"稍后重试"}],
             "savedReportId":"rep123456789","boundary":"仅作线索提示，未核实项已明确标注。"}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(ReferenceCheckResult.serializer(), raw)
        assertEquals("sciark-reference-check@1", result.schema)
        assertEquals("10.1000/xyz", result.query)
        assertEquals("10.1000/xyz", result.doi)
        assertNull(result.title)
        assertEquals(2, result.candidates.size)
        val first = result.candidates[0]
        assertEquals(0, first.index)
        assertEquals("Paper A", first.title)
        assertEquals(listOf("Zhang", "Li", "Wang", "Zhao"), first.authors)
        assertEquals(2024, first.year)
        assertEquals("Journal X", first.venue)
        assertEquals("doi_match", first.match)
        assertEquals("crossref", first.source)
        val second = result.candidates[1]
        assertNull(second.year)
        assertNull(second.doi)
        assertNull(second.url)
        assertEquals("unconfirmed", second.match)
        assertEquals(2, result.reports.size)
        assertEquals("ok", result.reports[0].status)
        assertEquals(120L, result.reports[0].ms)
        assertEquals("error", result.reports[1].status)
        assertEquals("timeout", result.reports[1].message)
        assertEquals("稍后重试", result.reports[1].suggestion)
        assertEquals("rep123456789", result.savedReportId)
        assertTrue(result.boundary.contains("仅作线索提示"))

        val minimal = CoreContract.json.decodeFromString(ReferenceCheckResult.serializer(), "{}")
        assertTrue(minimal.candidates.isEmpty())
        assertTrue(minimal.reports.isEmpty())
        assertNull(minimal.savedReportId)
    }

    @Test
    fun `params builders omit blank optionals and include selectedHunks and revert baseRevision`() {
        val preview = WritingParams.previewDiffParams(" p1 ", " s1 ", null, "  ")
        assertEquals(setOf("projectId", "suggestionId"), preview.keys)
        assertEquals("p1", preview["projectId"]!!.jsonPrimitive.content)
        assertEquals("s1", preview["suggestionId"]!!.jsonPrimitive.content)
        val inline = WritingParams.previewDiffParams("p1", null, " old ", " new ")
        assertFalse(inline.containsKey("suggestionId"))
        assertEquals("old", inline["originalText"]!!.jsonPrimitive.content)
        assertEquals("new", inline["proposedText"]!!.jsonPrimitive.content)

        val apply = WritingParams.applyPartialParams("p1", " s1 ", listOf(2, 0), draftId = " ", label = "Android 部分采纳")
        assertEquals("p1", apply["projectId"]!!.jsonPrimitive.content)
        assertEquals("s1", apply["suggestionId"]!!.jsonPrimitive.content)
        assertFalse(apply.containsKey("draftId"))
        assertEquals("Android 部分采纳", apply["label"]!!.jsonPrimitive.content)
        val hunks = apply["selectedHunks"] as JsonArray
        assertEquals(2, hunks.size)
        assertEquals(2, hunks[0].jsonPrimitive.int)
        assertEquals(0, hunks[1].jsonPrimitive.int)
        val applyNoLabel = WritingParams.applyPartialParams("p1", "s1", listOf(1), draftId = "d1", label = "  ")
        assertEquals("d1", applyNoLabel["draftId"]!!.jsonPrimitive.content)
        assertFalse(applyNoLabel.containsKey("label"))

        val revert = WritingParams.revertParams("p1", "s1", draftId = "d1", baseRevision = 3)
        assertEquals("d1", revert["draftId"]!!.jsonPrimitive.content)
        assertEquals("3", revert["baseRevision"]!!.jsonPrimitive.content)
        val revertNoBase = WritingParams.revertParams("p1", "s1", draftId = "", baseRevision = null)
        assertFalse(revertNoBase.containsKey("draftId"))
        assertFalse(revertNoBase.containsKey("baseRevision"))

        val save = WritingParams.bilingualSaveParams("p1", draftId = null, " section-1 ", 2, " en ", " text ")
        assertEquals(setOf("projectId", "sectionKey", "blockIndex", "lang", "text"), save.keys)
        assertEquals("section-1", save["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("2", save["blockIndex"]!!.jsonPrimitive.content)
        assertEquals("en", save["lang"]!!.jsonPrimitive.content)
        assertEquals("text", save["text"]!!.jsonPrimitive.content)

        val list = WritingParams.bilingualListParams("p1", draftId = "", lang = "  ")
        assertEquals(setOf("projectId"), list.keys)
        val listLang = WritingParams.bilingualListParams("p1", draftId = "d1", lang = " ja ")
        assertEquals("d1", listLang["draftId"]!!.jsonPrimitive.content)
        assertEquals("ja", listLang["lang"]!!.jsonPrimitive.content)
        val compare = WritingParams.bilingualCompareParams("p1", null, "en")
        assertEquals(setOf("projectId", "lang"), compare.keys)

        val reference = WritingParams.referenceCheckParams(projectId = "p1", doi = " ", title = null, query = " 检索词 ")
        assertEquals(setOf("projectId", "query"), reference.keys)
        assertEquals("检索词", reference["query"]!!.jsonPrimitive.content)
        val noProject = WritingParams.referenceCheckParams(null, doi = "10.1/x", null, null)
        assertEquals(setOf("doi"), noProject.keys)

        val audit = WritingParams.longformAuditParams(" p1 ")
        assertEquals(setOf("projectId"), audit.keys)
        val build = WritingParams.longformBuildParams("p1", draftId = "d1", title = " ")
        assertFalse(build.containsKey("title"))
        assertEquals("d1", build["draftId"]!!.jsonPrimitive.content)
        val chapter = WritingParams.longformChapterParams("p1", " ch1 ", status = "done")
        assertEquals("ch1", chapter["chapterId"]!!.jsonPrimitive.content)
        assertEquals("done", chapter["status"]!!.jsonPrimitive.content)
        val digest = WritingParams.longformDigestParams("p1", "ch1", "完成初稿", citations = 3, words = null, markDone = true)
        assertEquals("完成初稿", digest["summary"]!!.jsonPrimitive.content)
        assertEquals("3", digest["citations"]!!.jsonPrimitive.content)
        assertFalse(digest.containsKey("words"))
        assertEquals("true", digest["markDone"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository dispatches all writing rpcs with exact method names and params`() {
        val pairJson = """{"id":"bp1","projectId":"p1","draftId":"d1","sectionKey":"section-1","blockIndex":0,"lang":"en","text":"Hi"}"""
        val core = RecordingCore { request ->
            when (request.method) {
                "editor.previewDiff" -> ok(request.id, """{"schema":"sciark-editor@1","same":false,"hunks":[{"index":0,"kind":"insert","original":"","proposed":"x"}],"stats":{"insertedChars":1},"guard":{"ok":true}}""")
                "editor.applyPartial" -> ok(request.id, """{"suggestion":{"id":"s1","status":"accepted"},"applied":true,"draft":{"id":"d1","sections":[]},"appliedHunks":[0],"skippedHunks":[],"mergedText":"x"}""")
                "editor.revert" -> ok(request.id, """{"suggestion":{"id":"s1","status":"reverted"},"reverted":true,"draft":null,"reason":"ok"}""")
                "longform.audit" -> ok(request.id, """{"schema":"sciark-longform@1","projectId":"p1","built":true,"chapters":[],"warnings":[],"summary":{"chapters":0}}""")
                "longform.build" -> ok(request.id, """{"blueprint":{"schema":"sciark-longform@1","projectId":"p1","chapters":[]}}""")
                "longform.chapter" -> ok(request.id, """{"chapter":{"id":"ch1","status":"done"},"updatedAt":"t"}""")
                "longform.digest" -> ok(request.id, """{"digest":{"id":"dg1","chapterId":"ch1","summary":"完成"},"chapter":{"id":"ch1","status":"done"},"updatedAt":"t"}""")
                "bilingual.save" -> ok(request.id, """{"pair":$pairJson}""")
                "bilingual.list" -> ok(request.id, """{"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1","pairs":[$pairJson],"summary":{"pairs":1,"sourceChanged":0}}""")
                "bilingual.delete" -> ok(request.id, """{"deleted":true}""")
                "bilingual.compare" -> ok(request.id, """{"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1","pairs":[{"sectionKey":"section-1","blockIndex":0,"status":"aligned"}],"summary":{"paragraphs":1,"translated":1,"aligned":1}}""")
                "reference.check" -> ok(request.id, """{"schema":"sciark-reference-check@1","query":"q","candidates":[{"index":0,"title":"T","match":"title_match","source":"crossref"}],"reports":[{"source":"crossref","status":"ok","count":1}],"savedReportId":"rep1","boundary":"仅作线索提示"}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req" })

        val preview = repo.previewEditorDiff("p1", suggestionId = "s1")
        assertFalse(preview.same)
        assertEquals("insert", preview.hunks.single().kind)
        assertTrue(repo.applyEditorPartial("p1", "s1", listOf(0), draftId = "d1", label = "Android 部分采纳").applied)
        assertTrue(repo.revertEditorSuggestion("p1", "s1", draftId = "d1", baseRevision = 2).reverted)
        assertTrue(repo.longformAudit("p1").built)
        assertEquals(0, repo.longformBuild("p1", draftId = "d1").blueprint!!.chapters.size)
        assertEquals("ch1", repo.longformChapter("p1", "ch1", status = "done").chapter.id)
        assertEquals("dg1", repo.longformDigest("p1", "ch1", "完成", citations = 2, words = 100, markDone = true).digest.id)
        assertEquals("bp1", repo.saveBilingualPair("p1", "d1", "section-1", 0, "en", "Hi").pair.id)
        assertEquals(1, repo.listBilingualPairs("p1", "d1", "en").pairs.size)
        assertTrue(repo.deleteBilingualPair("p1", "bp1").deleted)
        assertEquals("aligned", repo.compareBilingual("p1", "d1", "en").pairs.single().status)
        assertEquals("rep1", repo.checkReference(projectId = "p1", query = "q").savedReportId)

        assertEquals(
            listOf(
                "editor.previewDiff", "editor.applyPartial", "editor.revert",
                "longform.audit", "longform.build", "longform.chapter", "longform.digest",
                "bilingual.save", "bilingual.list", "bilingual.delete", "bilingual.compare",
                "reference.check",
            ),
            core.requests.map { it.method },
        )
        val previewParams = core.requests[0].params
        assertEquals("p1", previewParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("s1", previewParams["suggestionId"]!!.jsonPrimitive.content)
        assertFalse(previewParams.containsKey("originalText"))
        val applyParams = core.requests[1].params
        assertEquals(1, (applyParams["selectedHunks"] as JsonArray).size)
        assertEquals("Android 部分采纳", applyParams["label"]!!.jsonPrimitive.content)
        assertEquals("d1", applyParams["draftId"]!!.jsonPrimitive.content)
        val revertParams = core.requests[2].params
        assertEquals("2", revertParams["baseRevision"]!!.jsonPrimitive.content)
        assertEquals("p1", core.requests[3].params["projectId"]!!.jsonPrimitive.content)
        assertEquals("d1", core.requests[4].params["draftId"]!!.jsonPrimitive.content)
        assertEquals("done", core.requests[5].params["status"]!!.jsonPrimitive.content)
        assertEquals("true", core.requests[6].params["markDone"]!!.jsonPrimitive.content)
        assertEquals("section-1", core.requests[7].params["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("en", core.requests[8].params["lang"]!!.jsonPrimitive.content)
        assertEquals("bp1", core.requests[9].params["id"]!!.jsonPrimitive.content)
        assertEquals("en", core.requests[10].params["lang"]!!.jsonPrimitive.content)
        assertEquals("q", core.requests[11].params["query"]!!.jsonPrimitive.content)
        assertEquals("p1", core.requests[11].params["projectId"]!!.jsonPrimitive.content)
        assertFalse(core.requests[11].params.containsKey("doi"))
    }

    @Test
    fun `unsupported hints mention 027 core only for missing rpc codes`() {
        assertTrue(WritingLabels.unsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.27.0"))
        assertTrue(WritingLabels.unsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("写作扩展"))
        assertTrue(WritingLabels.diagnosticsUnsupportedMessage(CoreException("unsupported", "demo"))!!.contains("写作诊断"))
        assertTrue(WritingLabels.diagnosticsUnsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.27.0"))
        assertNull(WritingLabels.unsupportedMessage(CoreException("not_found", "x")))
        assertNull(WritingLabels.diagnosticsUnsupportedMessage(CoreException("conflict", "x")))
        assertNull(WritingLabels.unsupportedMessage(IllegalStateException("boom")))
    }
}

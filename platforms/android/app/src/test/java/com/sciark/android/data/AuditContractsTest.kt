package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AuditContractsTest {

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

    // ── ReviewResultDto additive fields ─────────────────────────────────────────────

    @Test
    fun `review result additive ruleVersion inputHash and statistic finding titles decode`() {
        val wire = """
            {
              "schema": "sciark-review@1",
              "projectId": "p1",
              "draftId": "d1",
              "draftTitle": "复核样稿",
              "checkedAt": "2026-12-23T00:00:00Z",
              "ruleVersion": "sciark-review-rules@1",
              "inputHash": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
              "summary": { "total": 6, "high": 1, "clarify": 3, "note": 2, "reviewed": 0 },
              "findings": [
                {"id":"r1","fingerprint":"f1","severity":"clarify","category":"statistics",
                 "title":"表格或段内算式与重算结果不一致",
                 "anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":0,"snippet":"合计 42"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""},
                {"id":"r2","fingerprint":"f2","severity":"clarify","category":"statistics",
                 "title":"百分比重算与所写数值不一致","anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":1,"snippet":"41.8%"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""},
                {"id":"r3","fingerprint":"f3","severity":"note","category":"statistics",
                 "title":"百分比与样本量不相容（GRIM）","anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":1,"snippet":"均值 3.33"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""},
                {"id":"r4","fingerprint":"f4","severity":"note","category":"statistics",
                 "title":"均值/标准差与样本量不相容（GRIMMER 近似）","anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":1,"snippet":"SD 0.47"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""},
                {"id":"r5","fingerprint":"f5","severity":"high","category":"statistics",
                 "title":"p 值超出 0–1 范围或写法有歧义","anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":2,"snippet":"p = 1.2"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""},
                {"id":"r6","fingerprint":"f6","severity":"clarify","category":"statistics",
                 "title":"分组样本量之和与总样本量不一致","anchor":{"sectionKey":"s1","sectionTitle":"结果","paragraphIndex":3,"snippet":"n = 120"},
                 "observation":"…","alternative":"…","question":"…","disposition":"pending","note":""}
              ]
            }
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(ReviewResultDto.serializer(), wire)
        assertEquals("sciark-review-rules@1", result.ruleVersion)
        assertEquals("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", result.inputHash)
        assertEquals(6, result.findings.size)
        assertEquals(
            listOf(
                "表格或段内算式与重算结果不一致",
                "百分比重算与所写数值不一致",
                "百分比与样本量不相容（GRIM）",
                "均值/标准差与样本量不相容（GRIMMER 近似）",
                "p 值超出 0–1 范围或写法有歧义",
                "分组样本量之和与总样本量不一致",
            ),
            result.findings.map { it.title },
        )
        // Older core payloads without the 0.28 fields still decode with defaults.
        val old = CoreContract.json.decodeFromString(ReviewResultDto.serializer(), """{"schema":"sciark-review@1"}""")
        assertEquals("sciark-review-rules@1", old.ruleVersion)
        assertEquals("", old.inputHash)
    }

    // ── DTO fixtures ─────────────────────────────────────────────────────────────────

    @Test
    fun `review report meta create result list and snapshot decode fixtures`() {
        val metaJson = """
            {"id":"rep1","projectId":"p1","draftId":"d1","draftTitle":"复核样稿",
             "format":"html","label":"投稿前审计","contentHash":"abc123def456",
             "ruleVersion":"sciark-review-rules@1",
             "inputHash":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
             "createdAt":"2026-12-23T00:00:00Z","findings":3,"reviewed":1,"extra":true}
        """.trimIndent()
        val created = CoreContract.json.decodeFromString(
            ReviewReportCreateResult.serializer(),
            """{"report":$metaJson,"content":"<!doctype html><html></html>"}""",
        )
        val meta = created.report
        assertEquals("rep1", meta.id)
        assertEquals("p1", meta.projectId)
        assertEquals("d1", meta.draftId)
        assertEquals("复核样稿", meta.draftTitle)
        assertEquals("html", meta.format)
        assertEquals("投稿前审计", meta.label)
        assertEquals("abc123def456", meta.contentHash)
        assertEquals("sciark-review-rules@1", meta.ruleVersion)
        assertEquals("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", meta.inputHash)
        assertEquals(3, meta.findings)
        assertEquals(1, meta.reviewed)
        assertEquals("<!doctype html><html></html>", created.content)

        val list = CoreContract.json.decodeFromString(
            ReviewReportListResult.serializer(),
            """{"reports":[$metaJson]}""",
        )
        assertEquals(1, list.reports.size)
        assertEquals("rep1", list.reports.single().id)

        val get = CoreContract.json.decodeFromString(
            ReviewReportGetResult.serializer(),
            """{"report":{"id":"rep1","projectId":"p1","format":"json","label":"投稿前审计",
                 "contentHash":"abc123def456","createdAt":"2026-12-23T00:00:00Z",
                 "payload":{"schema":"sciark-review@1","findings":[{"title":"t"}],"summary":{"total":1}}}}""",
        )
        val snapshot = get.report
        assertEquals("rep1", snapshot.id)
        assertEquals("json", snapshot.format)
        assertNotNull(snapshot.payload)
        val payload = snapshot.payload as JsonObject
        assertEquals("sciark-review@1", payload["schema"]!!.jsonPrimitive.content)
        assertEquals(1, payload["findings"]!!.jsonArraySize())
        assertEquals("rep1", snapshot.toMeta().id)
        assertEquals("投稿前审计", snapshot.toMeta().label)

        // Unsave report (id empty) and missing payload tolerate absence.
        val unsaved = CoreContract.json.decodeFromString(
            ReviewReportCreateResult.serializer(),
            """{"report":{"projectId":"p1","draftId":"d1","format":"markdown","contentHash":"h","findings":0,"reviewed":0},"content":"# 报告"}""",
        )
        assertEquals("", unsaved.report.id)
        assertEquals("markdown", unsaved.report.format)
        assertNull(
            CoreContract.json.decodeFromString(ReviewReportGetResult.serializer(), "{}").report.payload,
        )
    }

    private fun kotlinx.serialization.json.JsonElement.jsonArraySize(): Int =
        (this as JsonArray).size

    @Test
    fun `statcheck run decodes compatible incompatible cannot_verify items and anchor`() {
        val wire = """
            {"schema":"sciark-statcheck@1","projectId":"p1","draftId":"d1",
             "generatedAt":"2026-12-23T00:00:00Z","ruleVersion":"sciark-statcheck@1",
             "items":[
               {"id":"st1","kind":"grim","status":"compatible","claim":"M = 3.33, N = 30",
                "detail":"与整数粒度相容","inputs":["mean=3.33","n=30"],
                "anchor":{"sectionKey":"results","sectionTitle":"结果","paragraphIndex":1,"snippet":"M = 3.33"}},
               {"id":"st2","kind":"percentage","status":"incompatible","claim":"41.8% of 120",
                "detail":"重算为 41.67%","inputs":["41.8%","120"],"anchor":null},
               {"id":"st3","kind":"p_value","status":"cannot_verify","claim":"p < .05",
                "detail":"写法有歧义","inputs":[],"anchor":{"sectionKey":"results","sectionTitle":"结果","paragraphIndex":-1,"snippet":""}}
             ],
             "summary":{"total":3,"compatible":1,"incompatible":1,"cannotVerify":1},"future":0}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(StatcheckRunResult.serializer(), wire)
        assertEquals("sciark-statcheck@1", result.schema)
        assertEquals("p1", result.projectId)
        assertEquals("d1", result.draftId)
        assertEquals("2026-12-23T00:00:00Z", result.generatedAt)
        assertEquals("sciark-statcheck@1", result.ruleVersion)
        assertEquals(3, result.items.size)
        assertEquals(listOf("grim", "percentage", "p_value"), result.items.map { it.kind })
        assertEquals(listOf("compatible", "incompatible", "cannot_verify"), result.items.map { it.status })
        val first = result.items[0]
        assertEquals("M = 3.33, N = 30", first.claim)
        assertEquals("与整数粒度相容", first.detail)
        assertEquals(listOf("mean=3.33", "n=30"), first.inputs)
        val anchor = first.anchor!!
        assertEquals("results", anchor.sectionKey)
        assertEquals("结果", anchor.sectionTitle)
        assertEquals(1, anchor.paragraphIndex)
        assertEquals("M = 3.33", anchor.snippet)
        assertNull(result.items[1].anchor)
        assertEquals(-1, result.items[2].anchor!!.paragraphIndex)
        assertEquals(3, result.summary.total)
        assertEquals(1, result.summary.compatible)
        assertEquals(1, result.summary.incompatible)
        assertEquals(1, result.summary.cannotVerify)

        val minimal = CoreContract.json.decodeFromString(StatcheckRunResult.serializer(), "{}")
        assertTrue(minimal.items.isEmpty())
        assertEquals(0, minimal.summary.total)
        assertEquals("sciark-statcheck@1", minimal.ruleVersion)
    }

    @Test
    fun `integrity report decodes warning and verified status with anchors and null anchors`() {
        val wire = """
            {"schema":"sciark-integrity@1","projectId":"p1","draftId":"d1",
             "generatedAt":"2026-12-23T00:00:00Z","ruleVersion":"sciark-integrity-rules@1",
             "status":"warning",
             "sections":[
               {"id":"stale_evidence","title":"过期证据","counts":{"warnings":1,"verifiedFindings":1},
                "items":[
                  {"kind":"stale_evidence","level":"warning","title":"证据卡已过期","detail":"原文段落已变更",
                   "referenceId":"ev-1234567890","anchor":{"sectionKey":"intro","sectionTitle":"引言","paragraphIndex":2,"snippet":"摘录"}},
                  {"kind":"active_evidence","level":"verified_finding","title":"证据卡仍匹配","detail":"原文一致",
                   "referenceId":"ev-2","anchor":null}
                ]},
               {"id":"claims","title":"未确认断言","counts":{"warnings":0,"verifiedFindings":0},"items":[]}
             ],
             "summary":{"warnings":1,"verifiedFindings":1,"high":0,"clarify":1,"note":0},"extra":1}
        """.trimIndent()
        val report = CoreContract.json.decodeFromString(IntegrityReportDto.serializer(), wire)
        assertEquals("sciark-integrity@1", report.schema)
        assertEquals("p1", report.projectId)
        assertEquals("d1", report.draftId)
        assertEquals("sciark-integrity-rules@1", report.ruleVersion)
        assertEquals("warning", report.status)
        assertEquals(2, report.sections.size)
        val stale = report.sections[0]
        assertEquals("过期证据", stale.title)
        assertEquals(1, stale.counts.warnings)
        assertEquals(1, stale.counts.verifiedFindings)
        assertEquals(2, stale.items.size)
        val warningItem = stale.items[0]
        assertEquals("warning", warningItem.level)
        assertEquals("ev-1234567890", warningItem.referenceId)
        assertEquals("引言", warningItem.anchor!!.sectionTitle)
        assertEquals(2, warningItem.anchor!!.paragraphIndex)
        val verifiedItem = stale.items[1]
        assertEquals("verified_finding", verifiedItem.level)
        assertNull(verifiedItem.anchor)
        val claims = report.sections[1]
        assertTrue(claims.items.isEmpty())
        assertEquals(0, claims.counts.warnings)
        assertEquals(1, report.summary.warnings)
        assertEquals(1, report.summary.verifiedFindings)
        assertEquals(1, report.summary.clarify)

        val verified = CoreContract.json.decodeFromString(
            IntegrityReportDto.serializer(),
            """{"schema":"sciark-integrity@1","status":"verified","sections":[],"summary":{"warnings":0,"verifiedFindings":3}}""",
        )
        assertEquals("verified", verified.status)
        assertEquals(3, verified.summary.verifiedFindings)
        val minimal = CoreContract.json.decodeFromString(IntegrityReportDto.serializer(), "{}")
        assertEquals("warning", minimal.status)
        assertTrue(minimal.sections.isEmpty())
    }

    @Test
    fun `color check decodes ratios pairwise and summary`() {
        val wire = """
            {"schema":"sciark-colors@1","background":"#ffffff",
             "colors":[
               {"color":"#1f6f5c","ratio":5.92,"level":"AA"},
               {"color":"#d97706","ratio":3.19,"level":"AA_large"},
               {"color":"#cccccc","ratio":1.61,"level":"fail"}
             ],
             "pairwise":[
               {"first":"#1f6f5c","second":"#d97706","ratio":1.42,"distinguishable":true,"note":"明度差异足够"},
               {"first":"#1f6f5c","second":"#cccccc","ratio":1.91,"distinguishable":false,"note":"色相接近"}
             ],
             "cvdBoundary":"色觉辅助仅作近似提示，不替代专业无障碍检查。",
             "summary":{"total":3,"aa":1,"aaLarge":1,"fail":1,"similarPairs":1}}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(ColorCheckResult.serializer(), wire)
        assertEquals("sciark-colors@1", result.schema)
        assertEquals("#ffffff", result.background)
        assertEquals(3, result.colors.size)
        assertEquals("#1f6f5c", result.colors[0].color)
        assertEquals(5.92, result.colors[0].ratio, 0.0001)
        assertEquals("AA", result.colors[0].level)
        assertEquals("AA_large", result.colors[1].level)
        assertEquals("fail", result.colors[2].level)
        assertEquals(2, result.pairwise.size)
        val pair = result.pairwise[0]
        assertEquals("#1f6f5c", pair.first)
        assertEquals("#d97706", pair.second)
        assertEquals(1.42, pair.ratio, 0.0001)
        assertTrue(pair.distinguishable)
        assertEquals("明度差异足够", pair.note)
        assertFalse(result.pairwise[1].distinguishable)
        assertEquals("色相接近", result.pairwise[1].note)
        assertTrue(result.cvdBoundary.contains("色觉辅助"))
        assertEquals(3, result.summary.total)
        assertEquals(1, result.summary.aa)
        assertEquals(1, result.summary.aaLarge)
        assertEquals(1, result.summary.fail)
        assertEquals(1, result.summary.similarPairs)

        val minimal = CoreContract.json.decodeFromString(ColorCheckResult.serializer(), "{}")
        assertEquals("sciark-colors@1", minimal.schema)
        assertTrue(minimal.colors.isEmpty())
        assertEquals(0, minimal.summary.total)
    }

    @Test
    fun `figure record decodes contrast parameters JsonElement and list wrapper`() {
        val figureJson = """
            {"id":"fig1","projectId":"p1","draftId":"d1","figureKey":"fig1",
             "title":"热岛与绿地关系","kind":"chart",
             "sourceData":"表 2 · 12 个街区样本","evidenceCardIds":["ev1","ev2"],
             "materialId":"mat1","parameters":{"binSize":50,"smooth":true,"labels":["a","b"]},
             "colors":["#1f6f5c","#d97706"],"notes":"草稿配色",
             "createdAt":"2026-12-23T00:00:00Z","updatedAt":"2026-12-23T01:00:00Z",
             "contrast":{"background":"#ffffff",
               "colors":[{"color":"#1f6f5c","ratio":5.92,"level":"AA"}],
               "pairwise":[],
               "cvdBoundary":"近似提示",
               "summary":{"total":1,"aa":1,"aaLarge":0,"fail":0,"similarPairs":0}},
             "futureField":42}
        """.trimIndent()
        val list = CoreContract.json.decodeFromString(
            FigureListResult.serializer(),
            """{"schema":"sciark-figures@1","projectId":"p1","draftId":"d1","figures":[$figureJson]}""",
        )
        assertEquals("sciark-figures@1", list.schema)
        assertEquals("p1", list.projectId)
        assertEquals("d1", list.draftId)
        val figure = list.figures.single()
        assertEquals("fig1", figure.id)
        assertEquals("热岛与绿地关系", figure.title)
        assertEquals("chart", figure.kind)
        assertEquals("表 2 · 12 个街区样本", figure.sourceData)
        assertEquals(listOf("ev1", "ev2"), figure.evidenceCardIds)
        assertEquals("mat1", figure.materialId)
        assertEquals(listOf("#1f6f5c", "#d97706"), figure.colors)
        assertEquals("草稿配色", figure.notes)
        assertEquals("2026-12-23T01:00:00Z", figure.updatedAt)
        val parameters = figure.parameters as JsonObject
        assertEquals(50, parameters["binSize"]!!.jsonPrimitive.int)
        assertTrue(parameters["smooth"]!!.jsonPrimitive.content.toBoolean())
        assertEquals(2, (parameters["labels"] as JsonArray).size)
        assertEquals("#ffffff", figure.contrast.background)
        assertEquals(5.92, figure.contrast.colors.single().ratio, 0.0001)
        assertEquals(1, figure.contrast.summary.aa)
        assertTrue(figure.contrast.cvdBoundary.contains("近似"))

        val saved = CoreContract.json.decodeFromString(
            FigureSaveResult.serializer(),
            """{"figure":$figureJson}""",
        )
        assertEquals("fig1", saved.figure.id)

        // Missing parameters / contrast default cleanly.
        val minimal = CoreContract.json.decodeFromString(
            FigureRecord.serializer(),
            """{"id":"fig2","figureKey":"table1","kind":"table"}""",
        )
        assertNull(minimal.parameters)
        assertTrue(minimal.contrast.colors.isEmpty())
        assertEquals(0, minimal.contrast.summary.total)
        assertEquals("table", minimal.kind)
    }

    @Test
    fun `pdf preflight decodes checks metadata status and boundary`() {
        val wire = """
            {"schema":"sciark-pdf-preflight@1","projectId":"p1","paperId":"paper1",
             "fileName":"paper.pdf","bytes":204800,"pages":12,
             "sha256":"abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
             "status":"warning",
             "checks":[
               {"id":"page_size","label":"页面尺寸","status":"pass","detail":"A4 · 595x842 pt"},
               {"id":"embedded_fonts","label":"嵌入字体","status":"warn","detail":"2 个字体未嵌入"},
               {"id":"links","label":"超链接","status":"fail","detail":"发现 1 个死链"},
               {"id":"metadata","label":"元数据","status":"pass","detail":"标题完整"}
             ],
             "metadata":{"title":"城市热岛","author":"张伟","subject":"环境研究","creator":"LaTeX","producer":"pdfTeX"},
             "boundary":"本地预检不替代出版方检查。","extra":1}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(PdfPreflightResult.serializer(), wire)
        assertEquals("sciark-pdf-preflight@1", result.schema)
        assertEquals("p1", result.projectId)
        assertEquals("paper1", result.paperId)
        assertEquals("paper.pdf", result.fileName)
        assertEquals(204800L, result.bytes)
        assertEquals(12L, result.pages)
        assertEquals("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789", result.sha256)
        assertEquals("warning", result.status)
        assertEquals(4, result.checks.size)
        assertEquals(listOf("pass", "warn", "fail", "pass"), result.checks.map { it.status })
        assertEquals("嵌入字体", result.checks[1].label)
        assertEquals("2 个字体未嵌入", result.checks[1].detail)
        assertEquals("城市热岛", result.metadata.title)
        assertEquals("张伟", result.metadata.author)
        assertEquals("环境研究", result.metadata.subject)
        assertEquals("LaTeX", result.metadata.creator)
        assertEquals("pdfTeX", result.metadata.producer)
        assertEquals("本地预检不替代出版方检查。", result.boundary)

        val minimal = CoreContract.json.decodeFromString(PdfPreflightResult.serializer(), """{"status":"failed"}""")
        assertEquals("failed", minimal.status)
        assertEquals(0L, minimal.bytes)
        assertTrue(minimal.checks.isEmpty())
        assertEquals("", minimal.metadata.title)
    }

    // ── Parameter builders ───────────────────────────────────────────────────────────

    @Test
    fun `audit params omit blank optionals and keep required fields trimmed`() {
        val report = AuditParams.reviewReportParams("  p1 ", draftId = " d1 ", format = " HTML ", label = " 投稿前 ", save = true)
        assertEquals("p1", report["projectId"]!!.jsonPrimitive.content)
        assertEquals("d1", report["draftId"]!!.jsonPrimitive.content)
        assertEquals("html", report["format"]!!.jsonPrimitive.content)
        assertEquals("投稿前", report["label"]!!.jsonPrimitive.content)
        assertTrue(report["save"]!!.jsonPrimitive.content.toBoolean())

        val bare = AuditParams.reviewReportParams("p1", draftId = "  ", format = "json", label = " ", save = false)
        assertFalse(bare.containsKey("draftId"))
        assertFalse(bare.containsKey("label"))
        assertFalse(bare.containsKey("save"))

        val reports = AuditParams.reviewReportsParams("p1", limit = 500)
        assertEquals("100", reports["limit"]!!.jsonPrimitive.content)
        val reportsBare = AuditParams.reviewReportsParams("p1", limit = null)
        assertFalse(reportsBare.containsKey("limit"))

        val idParams = AuditParams.reviewReportIdParams(" p1 ", " rep1 ")
        assertEquals("p1", idParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("rep1", idParams["id"]!!.jsonPrimitive.content)

        val stat = AuditParams.statcheckRunParams("p1", draftId = " ", sectionKey = "  ", blockIndex = -1)
        assertEquals(setOf("projectId"), stat.keys)
        val statFull = AuditParams.statcheckRunParams("p1", draftId = "d1", sectionKey = "results", blockIndex = 0)
        assertEquals("d1", statFull["draftId"]!!.jsonPrimitive.content)
        assertEquals("results", statFull["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("0", statFull["blockIndex"]!!.jsonPrimitive.content)

        val integrity = AuditParams.integrityReportParams("p1", draftId = "  ")
        assertEquals(setOf("projectId"), integrity.keys)
        assertEquals("d1", AuditParams.integrityReportParams("p1", "d1")["draftId"]!!.jsonPrimitive.content)

        val color = AuditParams.colorCheckParams(listOf(" #1f6f5c ", "", " #d97706 ", "#1f6f5c"), background = "  ")
        val colors = color["colors"] as JsonArray
        assertEquals(2, colors.size)
        assertEquals("#1f6f5c", colors[0].jsonPrimitive.content)
        assertEquals("#d97706", colors[1].jsonPrimitive.content)
        assertFalse(color.containsKey("background"))
        val colorBg = AuditParams.colorCheckParams(listOf("#1f6f5c"), background = " #ffffff ")
        assertEquals("#ffffff", colorBg["background"]!!.jsonPrimitive.content)

        val figure = AuditParams.figureSaveParams(
            FigureSaveParams(
                projectId = " p1 ",
                draftId = "  ",
                figureKey = " fig1 ",
                title = "  ",
                kind = "",
                sourceData = " 表格 2 ",
                evidenceCardIds = listOf(" ev1 ", "", "ev1", "ev2"),
                materialId = " ",
                parameters = null,
                colors = listOf(" #1f6f5c ", "  "),
                notes = " 备注 ",
            ),
        )
        assertEquals("p1", figure["projectId"]!!.jsonPrimitive.content)
        assertFalse(figure.containsKey("draftId"))
        assertEquals("fig1", figure["figureKey"]!!.jsonPrimitive.content)
        assertFalse(figure.containsKey("title"))
        assertFalse(figure.containsKey("kind"))
        assertEquals("表格 2", figure["sourceData"]!!.jsonPrimitive.content)
        assertEquals(listOf("ev1", "ev2"), (figure["evidenceCardIds"] as JsonArray).map { it.jsonPrimitive.content })
        assertFalse(figure.containsKey("materialId"))
        assertFalse(figure.containsKey("parameters"))
        assertEquals(listOf("#1f6f5c"), (figure["colors"] as JsonArray).map { it.jsonPrimitive.content })
        assertEquals("备注", figure["notes"]!!.jsonPrimitive.content)

        val figureParams = AuditParams.figureSaveParams(
            FigureSaveParams(
                projectId = "p1",
                figureKey = "fig2",
                parameters = CoreContract.json.parseToJsonElement("""{"dpi":300}"""),
                colors = listOf<String>(),
                evidenceCardIds = listOf(),
            ),
        )
        assertEquals(300, (figureParams["parameters"] as JsonObject)["dpi"]!!.jsonPrimitive.int)
        assertFalse(figureParams.containsKey("colors"))
        assertFalse(figureParams.containsKey("evidenceCardIds"))
        // JsonNull is treated like an absent parameter to keep the request minimal.
        val nullParams = AuditParams.figureSaveParams(
            FigureSaveParams(projectId = "p1", figureKey = "fig3", parameters = JsonNull),
        )
        assertFalse(nullParams.containsKey("parameters"))

        val list = AuditParams.figuresListParams("p1", draftId = "  ")
        assertEquals(setOf("projectId"), list.keys)
        val figId = AuditParams.figureIdParams(" p1 ", " fig1 ")
        assertEquals("fig1", figId["id"]!!.jsonPrimitive.content)
        val pre = AuditParams.preflightParams(" p1 ", " paper1 ")
        assertEquals("p1", pre["projectId"]!!.jsonPrimitive.content)
        assertEquals("paper1", pre["paperId"]!!.jsonPrimitive.content)
    }

    // ── Repository dispatch ──────────────────────────────────────────────────────────

    @Test
    fun `repository dispatches all twelve audit rpcs with expected params and decodes results`() {
        val responder = { request: CoreRequest ->
            val result = when (request.method) {
                "review.report" -> """{"report":{"id":"rep1","projectId":"p1","draftId":"d1","format":"json","label":"标签","contentHash":"h123456789012","findings":2,"reviewed":1},"content":"{\"ok\":true}"}"""
                "review.reports" -> """{"reports":[{"id":"rep1","projectId":"p1","format":"json","contentHash":"h123456789012"}]}"""
                "review.reportGet" -> """{"report":{"id":"rep1","projectId":"p1","format":"json","payload":{"a":1}}}"""
                "review.reportDelete" -> """{"deleted":true}"""
                "statcheck.run" -> """{"schema":"sciark-statcheck@1","projectId":"p1","draftId":"d1","items":[{"id":"st1","kind":"grim","status":"compatible","claim":"c"}],"summary":{"total":1,"compatible":1,"incompatible":0,"cannotVerify":0}}"""
                "integrity.report" -> """{"schema":"sciark-integrity@1","projectId":"p1","status":"verified","sections":[],"summary":{"warnings":0,"verifiedFindings":0}}"""
                "figure.colorCheck" -> """{"schema":"sciark-colors@1","background":"#ffffff","colors":[{"color":"#1f6f5c","ratio":5.92,"level":"AA"}],"pairwise":[],"cvdBoundary":"近似","summary":{"total":1,"aa":1,"aaLarge":0,"fail":0,"similarPairs":0}}"""
                "figure.save" -> """{"figure":{"id":"fig1","projectId":"p1","figureKey":"fig1","kind":"figure"}}"""
                "figure.list" -> """{"schema":"sciark-figures@1","projectId":"p1","figures":[{"id":"fig1","figureKey":"fig1"}]}"""
                "figure.get" -> """{"figure":{"id":"fig1","projectId":"p1","figureKey":"fig1"}}"""
                "figure.delete" -> """{"deleted":true}"""
                "papers.preflight" -> """{"schema":"sciark-pdf-preflight@1","projectId":"p1","paperId":"paper1","fileName":"p.pdf","bytes":10,"pages":2,"status":"ok","checks":[]}"""
                else -> throw AssertionError("unexpected method ${request.method}")
            }
            ok(request.id, result)
        }
        val core = RecordingCore(responder)
        val repo = ProjectRepository(core = core, newRequestId = { "req-fixed" })

        val created = repo.createReviewReport("p1", "d1", "json", label = "标签", save = true)
        assertEquals("rep1", created.report.id)
        assertEquals("{\"ok\":true}", created.content)
        assertEquals(1, repo.listReviewReports("p1", 20).reports.size)
        val got = repo.getReviewReport("p1", "rep1")
        assertEquals("rep1", got.report.id)
        assertEquals(1, (got.report.payload as JsonObject)["a"]!!.jsonPrimitive.int)
        assertTrue(repo.deleteReviewReport("p1", "rep1").deleted)

        val stat = repo.runStatcheck("p1", "d1", "results", 2)
        assertEquals("sciark-statcheck@1", stat.schema)
        assertEquals("compatible", stat.items.single().status)
        val integrity = repo.integrityReport("p1", "d1")
        assertEquals("verified", integrity.status)
        val colors = repo.checkFigureColors(listOf("#1f6f5c"), "#ffffff")
        assertEquals(5.92, colors.colors.single().ratio, 0.0001)
        assertEquals("AA", colors.colors.single().level)
        assertEquals(1, colors.summary.aa)

        val savedFigure = repo.saveFigure(
            FigureSaveParams(
                projectId = "p1",
                draftId = "d1",
                figureKey = "fig1",
                title = "标题",
                kind = "chart",
                sourceData = "表 2",
                evidenceCardIds = listOf("ev1"),
                materialId = "mat1",
                colors = listOf("#1f6f5c"),
                notes = "备注",
            ),
        )
        assertEquals("fig1", savedFigure.id)
        assertEquals(1, repo.listFigures("p1", "d1").figures.size)
        assertEquals("fig1", repo.getFigure("p1", "fig1").id)
        assertTrue(repo.deleteFigure("p1", "fig1").deleted)
        val preflight = repo.preflightPdf("p1", "paper1")
        assertEquals("ok", preflight.status)
        assertEquals("p.pdf", preflight.fileName)

        assertEquals(
            listOf(
                "review.report", "review.reports", "review.reportGet", "review.reportDelete",
                "statcheck.run", "integrity.report", "figure.colorCheck",
                "figure.save", "figure.list", "figure.get", "figure.delete",
                "papers.preflight",
            ),
            core.requests.map { it.method },
        )
        // review.report
        val reportParams = core.requests[0].params
        assertEquals("p1", reportParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("d1", reportParams["draftId"]!!.jsonPrimitive.content)
        assertEquals("json", reportParams["format"]!!.jsonPrimitive.content)
        assertEquals("标签", reportParams["label"]!!.jsonPrimitive.content)
        assertEquals("true", reportParams["save"]!!.jsonPrimitive.content)
        // review.reports
        val reportsParams = core.requests[1].params
        assertEquals("p1", reportsParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("20", reportsParams["limit"]!!.jsonPrimitive.content)
        // review.reportGet / Delete
        assertEquals("rep1", core.requests[2].params["id"]!!.jsonPrimitive.content)
        assertEquals("rep1", core.requests[3].params["id"]!!.jsonPrimitive.content)
        // statcheck.run
        val statParams = core.requests[4].params
        assertEquals("d1", statParams["draftId"]!!.jsonPrimitive.content)
        assertEquals("results", statParams["sectionKey"]!!.jsonPrimitive.content)
        assertEquals("2", statParams["blockIndex"]!!.jsonPrimitive.content)
        // integrity.report
        assertEquals("d1", core.requests[5].params["draftId"]!!.jsonPrimitive.content)
        // figure.colorCheck
        val colorParams = core.requests[6].params
        assertEquals(listOf("#1f6f5c"), (colorParams["colors"] as JsonArray).map { it.jsonPrimitive.content })
        assertEquals("#ffffff", colorParams["background"]!!.jsonPrimitive.content)
        // figure.save
        val saveParams = core.requests[7].params
        assertEquals("fig1", saveParams["figureKey"]!!.jsonPrimitive.content)
        assertEquals("标题", saveParams["title"]!!.jsonPrimitive.content)
        assertEquals("chart", saveParams["kind"]!!.jsonPrimitive.content)
        assertEquals("表 2", saveParams["sourceData"]!!.jsonPrimitive.content)
        assertEquals(listOf("ev1"), (saveParams["evidenceCardIds"] as JsonArray).map { it.jsonPrimitive.content })
        assertEquals("mat1", saveParams["materialId"]!!.jsonPrimitive.content)
        assertEquals(listOf("#1f6f5c"), (saveParams["colors"] as JsonArray).map { it.jsonPrimitive.content })
        assertEquals("备注", saveParams["notes"]!!.jsonPrimitive.content)
        assertFalse(saveParams.containsKey("parameters"))
        // figure.list
        assertEquals("d1", core.requests[8].params["draftId"]!!.jsonPrimitive.content)
        // figure.get / delete
        assertEquals("fig1", core.requests[9].params["id"]!!.jsonPrimitive.content)
        assertEquals("fig1", core.requests[10].params["id"]!!.jsonPrimitive.content)
        // papers.preflight
        assertEquals("paper1", core.requests[11].params["paperId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository omits optional statcheck figure and report fields when blank or null`() {
        val core = RecordingCore { request ->
            val result = when (request.method) {
                "statcheck.run" -> """{"schema":"sciark-statcheck@1","items":[],"summary":{}}"""
                "figure.save" -> """{"figure":{"id":"f1","figureKey":"k"}}"""
                "review.report" -> """{"report":{"projectId":"p1","format":"markdown"},"content":"# x"}"""
                else -> """{"deleted":true}"""
            }
            ok(request.id, result)
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req-fixed" })
        repo.runStatcheck("p1", draftId = " ", sectionKey = " ", blockIndex = null)
        repo.saveFigure(FigureSaveParams(projectId = "p1", figureKey = " k ", title = " ", kind = ""))
        repo.createReviewReport("p1", draftId = null, format = "markdown", label = " ", save = false)

        val statParams = core.requests[0].params
        assertEquals(setOf("projectId"), statParams.keys)
        val figureParams = core.requests[1].params
        assertEquals(setOf("projectId", "figureKey"), figureParams.keys)
        val reportParams = core.requests[2].params
        assertEquals(setOf("projectId", "format"), reportParams.keys)
        assertEquals("markdown", reportParams["format"]!!.jsonPrimitive.content)
    }

    @Test
    fun `demo core reports audit methods honestly as unsupported`() {
        val repository = ProjectRepository(core = DemoCore(seedDemoProjects = false), newRequestId = { "req-demo" })
        val calls: List<Pair<String, () -> Any?>> = listOf(
            "review.report" to { repository.createReviewReport("p1", "d1", "json") },
            "review.reports" to { repository.listReviewReports("p1") },
            "review.reportGet" to { repository.getReviewReport("p1", "rep1") },
            "review.reportDelete" to { repository.deleteReviewReport("p1", "rep1") },
            "statcheck.run" to { repository.runStatcheck("p1") },
            "integrity.report" to { repository.integrityReport("p1") },
            "figure.colorCheck" to { repository.checkFigureColors(listOf("#1f6f5c")) },
            "figure.save" to { repository.saveFigure(FigureSaveParams(projectId = "p1", figureKey = "k")) },
            "figure.list" to { repository.listFigures("p1") },
            "figure.get" to { repository.getFigure("p1", "f1") },
            "figure.delete" to { repository.deleteFigure("p1", "f1") },
            "papers.preflight" to { repository.preflightPdf("p1", "paper1") },
        )
        for ((method, invoke) in calls) {
            try {
                invoke()
                org.junit.Assert.fail("expected unsupported for $method")
            } catch (expected: CoreException) {
                val code = expected.code
                assertTrue(
                    "$method should map to unsupported/unsupported_method, got $code",
                    code == "unsupported" || code == "unsupported_method",
                )
            }
        }
    }
}

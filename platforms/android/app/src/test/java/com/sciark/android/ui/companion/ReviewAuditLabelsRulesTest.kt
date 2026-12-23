package com.sciark.android.ui.companion

import com.sciark.android.data.AuditLabels
import com.sciark.android.data.AuditParsing
import com.sciark.android.data.ColorCheckResult
import com.sciark.android.data.ColorContrastDto
import com.sciark.android.data.ColorContrastEntry
import com.sciark.android.data.ColorContrastSummary
import com.sciark.android.data.ColorPairwise
import com.sciark.android.data.CoreException
import com.sciark.android.data.FigureRecord
import com.sciark.android.data.IntegrityCountsDto
import com.sciark.android.data.IntegrityItemDto
import com.sciark.android.data.IntegrityReportDto
import com.sciark.android.data.IntegritySectionDto
import com.sciark.android.data.IntegritySummaryDto
import com.sciark.android.data.PdfPreflightCheck
import com.sciark.android.data.PdfPreflightMetadata
import com.sciark.android.data.PdfPreflightResult
import com.sciark.android.data.ReviewAnchorDto
import com.sciark.android.data.ReviewReportMeta
import com.sciark.android.data.StatcheckAnchorDto
import com.sciark.android.data.StatcheckItemDto
import com.sciark.android.data.StatcheckRunResult
import com.sciark.android.data.StatcheckSummaryDto
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReviewAuditLabelsRulesTest {

    // ── Parsing helpers ──────────────────────────────────────────────────────────────

    @Test
    fun `color and evidence token splitting handles commas chinese commas semicolons and blanks`() {
        assertEquals(
            listOf("#1f6f5c", "#d97706", "#cccccc"),
            AuditParsing.parseColorTokens(" #1f6f5c,#d97706， #cccccc ; "),
        )
        assertEquals(
            listOf("#1f6f5c", "#d97706"),
            AuditParsing.parseColorTokens("#1f6f5c；#d97706；#1f6f5c ;"),
        )
        assertEquals(emptyList<String>(), AuditParsing.parseColorTokens("   ,，;；  "))
        assertEquals(listOf("ev1", "ev2", "ev3"), AuditParsing.parseEvidenceIds(" ev1, ev2，ev3 ; ev2 "))
        assertEquals(emptyList<String>(), AuditParsing.parseEvidenceIds(""))

        assertNull(ReviewAuditRules.validateColorDraft("#1f6f5c, #d97706"))
        assertEquals(ReviewAuditRules.COLOR_EMPTY_ERROR, AuditParsing.EMPTY_COLOR_INPUT_MESSAGE)
        assertEquals(ReviewAuditRules.COLOR_EMPTY_ERROR, ReviewAuditRules.validateColorDraft(" ,，; "))
        assertNull(ReviewAuditRules.validateFigureKey("fig1"))
        assertEquals(ReviewAuditRules.FIGURE_KEY_EMPTY_ERROR, AuditParsing.EMPTY_FIGURE_KEY_MESSAGE)
        assertEquals(ReviewAuditRules.FIGURE_KEY_EMPTY_ERROR, ReviewAuditRules.validateFigureKey("   "))
    }

    @Test
    fun `block index parsing accepts blank non-negative integers and rejects negatives or garbage`() {
        assertEquals(null to null, AuditParsing.parseBlockIndex(""))
        assertEquals(null to null, AuditParsing.parseBlockIndex("   "))
        assertEquals(0 to null, AuditParsing.parseBlockIndex(" 0 "))
        assertEquals(12 to null, AuditParsing.parseBlockIndex("12"))
        assertEquals(null to AuditParsing.INVALID_BLOCK_INDEX_MESSAGE, AuditParsing.parseBlockIndex("-1"))
        assertEquals(null to ReviewAuditRules.INVALID_BLOCK_INDEX_MESSAGE, AuditParsing.parseBlockIndex("abc"))
        assertEquals("段落序号必须是非负整数", AuditParsing.INVALID_BLOCK_INDEX_MESSAGE)
        assertEquals("段落序号必须是非负整数", ReviewAuditRules.INVALID_BLOCK_INDEX_MESSAGE)
    }

    @Test
    fun `report format validation and draft id fallback follow contract`() {
        assertTrue(AuditParsing.isReportFormat("json"))
        assertTrue(AuditParsing.isReportFormat(" HTML "))
        assertTrue(AuditParsing.isReportFormat("Markdown"))
        assertFalse(AuditParsing.isReportFormat("pdf"))
        assertFalse(AuditParsing.isReportFormat(""))
        assertEquals("JSON", AuditLabels.reportFormatLabel("json"))
        assertEquals("HTML", AuditLabels.reportFormatLabel(" html "))
        assertEquals("Markdown", AuditLabels.reportFormatLabel("markdown"))
        assertEquals("pdf", AuditLabels.reportFormatLabel("pdf"))
        assertEquals("未知格式", AuditLabels.reportFormatLabel("  "))
        assertEquals("复核 HTML 报告", AuditLabels.reportDialogTitle("html"))
        assertEquals("复核 MARKDOWN 报告", AuditLabels.reportDialogTitle("markdown"))
        assertEquals("复制 JSON", AuditLabels.reportCopyLabel("json"))
        assertEquals("复制 HTML", AuditLabels.reportCopyLabel("html"))
        assertEquals("复制 Markdown", AuditLabels.reportCopyLabel("markdown"))

        assertEquals("d1", ReviewAuditRules.draftIdForAudit("d1", "d2"))
        assertEquals("d2", ReviewAuditRules.draftIdForAudit("  ", " d2 "))
        assertNull(ReviewAuditRules.draftIdForAudit(null, "  "))
        assertNull(ReviewAuditRules.draftIdForAudit(" ", ""))
    }

    @Test
    fun `report display truncation limits long content but keeps short content intact`() {
        val short = "<html>ok</html>"
        assertEquals(short, ReviewAuditRules.displayReportContent(short))
        assertFalse(ReviewAuditRules.isTruncatedReportContent(short))
        val long = "x".repeat(ReviewAuditRules.REPORT_DISPLAY_LIMIT + 5)
        assertTrue(ReviewAuditRules.isTruncatedReportContent(long))
        val shown = ReviewAuditRules.displayReportContent(long)
        assertTrue(shown.startsWith("x".repeat(ReviewAuditRules.REPORT_DISPLAY_LIMIT)))
        assertTrue(shown.contains("界面仅展示前"))
        assertTrue(shown.contains("${long.length}"))
    }

    @Test
    fun `figure kind normalization falls back to figure`() {
        assertEquals("figure", ReviewAuditRules.normalizeFigureKind("figure"))
        assertEquals("table", ReviewAuditRules.normalizeFigureKind(" TABLE "))
        assertEquals("chart", ReviewAuditRules.normalizeFigureKind("chart"))
        assertEquals("figure", ReviewAuditRules.normalizeFigureKind(""))
        assertEquals("figure", ReviewAuditRules.normalizeFigureKind("future"))
        assertEquals(listOf("figure", "table", "chart"), AuditLabels.figureKinds)
    }

    // ── Labels ───────────────────────────────────────────────────────────────────────

    @Test
    fun `statcheck labels summary anchor digest and unsupported hints`() {
        assertEquals("相容", AuditLabels.statStatusLabel("compatible"))
        assertEquals("不相容", AuditLabels.statStatusLabel("incompatible"))
        assertEquals("无法核验", AuditLabels.statStatusLabel("cannot_verify"))
        assertEquals("custom", AuditLabels.statStatusLabel("custom"))
        assertEquals("未知状态", AuditLabels.statStatusLabel(" "))

        assertEquals("GRIM 均值粒度", AuditLabels.statKindLabel("grim"))
        assertEquals("GRIMMER 标准差粒度", AuditLabels.statKindLabel("grimmer"))
        assertEquals("p 值写法", AuditLabels.statKindLabel("p_value"))
        assertEquals("表格/算式算术", AuditLabels.statKindLabel("arithmetic"))
        assertEquals("百分比重算", AuditLabels.statKindLabel("percentage"))
        assertEquals("分组样本量求和", AuditLabels.statKindLabel("group_sum"))
        assertEquals("样本量一致性", AuditLabels.statKindLabel("sample_size"))
        assertEquals("统计线索", AuditLabels.statKindLabel(""))
        assertEquals("x", AuditLabels.statKindLabel("x"))

        val result = StatcheckRunResult(
            generatedAt = "2026-12-23T00:00:00Z",
            ruleVersion = "sciark-statcheck@1",
            items = listOf(
                StatcheckItemDto(
                    id = "st1",
                    kind = "grim",
                    status = "compatible",
                    claim = "M = 3.33",
                    detail = "与整数粒度相容",
                    inputs = listOf("n=30"),
                    anchor = StatcheckAnchorDto("results", "结果", 1, "M = 3.33"),
                ),
                StatcheckItemDto(
                    id = "st2",
                    kind = "percentage",
                    status = "incompatible",
                    claim = "41.8% of 120",
                    detail = "重算 41.67%",
                    anchor = null,
                ),
                StatcheckItemDto(
                    id = "st3",
                    kind = "p_value",
                    status = "cannot_verify",
                    claim = "p < .05",
                    anchor = StatcheckAnchorDto("results", "", 0, ""),
                ),
            ),
            summary = StatcheckSummaryDto(total = 3, compatible = 1, incompatible = 1, cannotVerify = 1),
        )
        assertEquals("共 3 条线索 · 相容 1 · 不相容 1 · 无法核验 1", AuditLabels.statSummaryText(result))
        assertEquals("结果 · 第 2 段", AuditLabels.statAnchorLabel(result.items[0].anchor))
        assertEquals("文稿级", AuditLabels.statAnchorLabel(result.items[1].anchor))
        assertEquals("results · 第 1 段", AuditLabels.statAnchorLabel(result.items[2].anchor))
        assertEquals("文稿级", AuditLabels.statAnchorLabel(null))
        assertEquals("第 3 段", AuditLabels.statAnchorLabel(StatcheckAnchorDto(paragraphIndex = 2)))
        assertEquals(
            "· [相容] GRIM 均值粒度：M = 3.33（n=30） — 与整数粒度相容",
            AuditLabels.statItemLine(result.items[0]),
        )
        assertEquals("· [不相容] 百分比重算：41.8% of 120 — 重算 41.67%", AuditLabels.statItemLine(result.items[1]))

        val digest = AuditLabels.statcheckDigest(result)
        assertTrue(digest.startsWith("统计一致性重算摘要（sciark-statcheck@1）"))
        assertTrue(digest.contains("共 3 条线索"))
        assertTrue(digest.contains("M = 3.33"))
        assertTrue(digest.contains("[结果 · 第 2 段]"))
        assertTrue(digest.contains(AuditLabels.STATCHECK_BOUNDARY))
        assertTrue(AuditLabels.statcheckDigest(StatcheckRunResult()).contains("未发现可重算的统计线索"))
    }

    @Test
    fun `integrity labels banner counts item lines and digest`() {
        assertEquals("有警告", AuditLabels.integrityStatusLabel("warning"))
        assertEquals("已核验", AuditLabels.integrityStatusLabel("verified"))
        assertEquals("other", AuditLabels.integrityStatusLabel("other"))
        assertEquals("警告", AuditLabels.integrityLevelLabel("warning"))
        assertEquals("已核验发现", AuditLabels.integrityLevelLabel("verified_finding"))
        assertEquals("提示", AuditLabels.integrityLevelLabel(""))

        assertTrue(AuditLabels.integrityKindIsSevere("stale_evidence"))
        assertTrue(AuditLabels.integrityKindIsSevere("error"))
        assertTrue(AuditLabels.integrityKindIsSevere("source_gap"))
        assertFalse(AuditLabels.integrityKindIsSevere("active_evidence"))
        assertFalse(AuditLabels.integrityKindIsSevere("claim_pending"))

        val warningReport = IntegrityReportDto(
            projectId = "p1",
            draftId = "d1",
            ruleVersion = "sciark-integrity-rules@1",
            generatedAt = "2026-12-23T00:00:00Z",
            status = "warning",
            sections = listOf(
                IntegritySectionDto(
                    id = "stale",
                    title = "过期证据",
                    items = listOf(
                        IntegrityItemDto(
                            kind = "stale_evidence",
                            level = "warning",
                            title = "证据卡已过期",
                            detail = "原文段落已变更",
                            referenceId = "ev-1234567890",
                            anchor = ReviewAnchorDto("intro", "引言", 2, "snippet"),
                        ),
                        IntegrityItemDto(
                            kind = "active_evidence",
                            level = "verified_finding",
                            title = "证据卡仍匹配",
                            referenceId = "ev-2",
                            anchor = null,
                        ),
                    ),
                    counts = IntegrityCountsDto(warnings = 1, verifiedFindings = 1),
                ),
                IntegritySectionDto(id = "claims", title = "未确认断言", items = emptyList()),
            ),
            summary = IntegritySummaryDto(warnings = 1, verifiedFindings = 1, high = 0, clarify = 1, note = 0),
        )
        assertEquals("有 1 项警告 · 1 项已核验发现", AuditLabels.integrityBannerText(warningReport))
        assertEquals("警告 1 · 已核验发现 1", AuditLabels.integrityCountsLine(warningReport.sections[0].counts))
        assertEquals("警告 1 · 已核验发现 1 · 高优先 0 · 建议澄清 1 · 细节备忘 0", AuditLabels.integritySummaryText(warningReport))
        assertEquals("引言 · 第 3 段", AuditLabels.integrityAnchorLabel(warningReport.sections[0].items[0].anchor))
        assertEquals("", AuditLabels.integrityAnchorLabel(null))
        assertEquals("intro · 第 2 段", AuditLabels.integrityAnchorLabel(ReviewAnchorDto("intro", "", 1, "")))
        assertEquals(
            "· [警告] 证据卡已过期 [ev-12345] @ 引言 · 第 3 段 — 原文段落已变更",
            AuditLabels.integrityItemLine(warningReport.sections[0].items[0]),
        )
        assertEquals(
            "· [已核验发现] 证据卡仍匹配 [ev-2]",
            AuditLabels.integrityItemLine(warningReport.sections[0].items[1]),
        )
        assertEquals(
            "· [警告] stale — 需复核",
            AuditLabels.integrityItemLine(IntegrityItemDto(kind = "stale", level = "warning", title = " ", detail = "需复核")),
        )
        val digest = AuditLabels.integrityDigest(warningReport)
        assertTrue(digest.startsWith("完整性报告摘要（sciark-integrity@1）"))
        assertTrue(digest.contains("有 1 项警告 · 1 项已核验发现"))
        assertTrue(digest.contains("过期证据（警告 1 · 已核验发现 1）"))
        assertTrue(digest.contains("未确认断言"))
        assertTrue(digest.contains("无发现问题"))
        assertTrue(digest.contains(AuditLabels.INTEGRITY_BOUNDARY))

        val verifiedReport = IntegrityReportDto(status = "verified", summary = IntegritySummaryDto(warnings = 0, verifiedFindings = 2))
        assertEquals("已核验：没有待处理警告", AuditLabels.integrityBannerText(verifiedReport))
        assertTrue(AuditLabels.integrityDigest(verifiedReport).contains("没有可汇总的分节"))
    }

    @Test
    fun `color labels ratios summary and pairwise text`() {
        assertEquals("AA 通过", AuditLabels.contrastLevelLabel("AA"))
        assertEquals("AA 大字通过", AuditLabels.contrastLevelLabel("aa_large"))
        assertEquals("未达标", AuditLabels.contrastLevelLabel("fail"))
        assertEquals("未评级", AuditLabels.contrastLevelLabel(""))
        assertEquals("5.92:1", AuditLabels.colorRatioText(5.92))
        assertEquals("1.61:1", AuditLabels.colorRatioText(1.61))
        assertEquals(
            "共 3 色 · AA 1 · AA 大字 1 · 未达标 1 · 相近配色对 1",
            AuditLabels.colorSummaryText(ColorContrastSummary(3, 1, 1, 1, 1)),
        )
        assertEquals(
            "#1f6f5c → #d97706 · 1.42:1 · 可区分 · 明度差异足够",
            AuditLabels.pairwiseText(ColorPairwise("#1f6f5c", "#d97706", 1.42, true, "明度差异足够")),
        )
        assertEquals(
            "#1f6f5c → #cccccc · 1.91:1 · 相近",
            AuditLabels.pairwiseText(ColorPairwise("#1f6f5c", "#cccccc", 1.91, false, " ")),
        )
        assertEquals(
            "#1f6f5c · 5.92:1 · AA 通过",
            AuditLabels.colorEntryLine(ColorContrastEntry("#1f6f5c", 5.92, "AA")),
        )
        assertEquals("— · 0.00:1 · 未达标", AuditLabels.colorEntryLine(ColorContrastEntry()))

        val check = ColorCheckResult(
            background = "#ffffff",
            colors = listOf(ColorContrastEntry("#1f6f5c", 5.92, "AA")),
            summary = ColorContrastSummary(1, 1, 0, 0, 0),
        )
        assertEquals("共 1 色 · AA 1 · AA 大字 0 · 未达标 0 · 相近配色对 0", AuditLabels.colorSummaryText(check.summary))
        assertTrue(AuditLabels.COLOR_BOUNDARY.contains("近似提示"))
    }

    @Test
    fun `figure labels json formatting contrast line and kinds`() {
        assertEquals("图", AuditLabels.figureKindLabel("figure"))
        assertEquals("表", AuditLabels.figureKindLabel("table"))
        assertEquals("图表", AuditLabels.figureKindLabel("chart"))
        assertEquals("图", AuditLabels.figureKindLabel(""))
        assertEquals("x", AuditLabels.figureKindLabel("x"))

        val figure = FigureRecord(
            id = "fig1",
            projectId = "p1",
            figureKey = "fig1",
            title = "热岛与绿地关系",
            kind = "chart",
            sourceData = "表 2",
            evidenceCardIds = listOf("ev1"),
            materialId = "mat1",
            parameters = buildJsonObject { put("dpi", 300) },
            colors = listOf("#1f6f5c"),
            notes = "备注",
            contrast = ColorContrastDto(
                background = "#ffffff",
                colors = listOf(ColorContrastEntry("#1f6f5c", 5.92, "AA")),
                summary = ColorContrastSummary(1, 1, 0, 0, 0),
            ),
        )
        assertEquals("fig1 · 热岛与绿地关系", AuditLabels.figureSummaryText(figure))
        assertEquals("fig1", AuditLabels.figureSummaryText(figure.copy(title = " ", figureKey = "fig1")))
        assertEquals("未命名键", AuditLabels.figureSummaryText(figure.copy(title = "", figureKey = "")))
        assertEquals(
            "背景 #ffffff · AA 1 · AA 大字 0 · 未达标 0 · 相近配色对 0",
            AuditLabels.figureContrastSummaryText(figure.contrast),
        )
        assertEquals(
            "AA 0 · AA 大字 0 · 未达标 0 · 相近配色对 0",
            AuditLabels.figureContrastSummaryText(ColorContrastDto()),
        )
        val json = AuditLabels.figureRecordJson(figure)
        assertTrue(json.contains("\"figureKey\": \"fig1\""))
        assertTrue(json.contains("\"dpi\": 300"))
        assertTrue(json.contains("\"kind\": \"chart\""))
        assertEquals("{}", AuditLabels.figureRecordJson(FigureRecord()))
        // ensure the invalid-field record still serializes as a valid object
        assertTrue(AuditLabels.figureRecordJson(FigureRecord(id = "x", figureKey = "k")).contains("\"figureKey\": \"k\""))
    }

    @Test
    fun `preflight labels byte formatting summary metadata and boundary`() {
        assertEquals("通过", AuditLabels.preflightStatusLabel("ok"))
        assertEquals("需注意", AuditLabels.preflightStatusLabel("warning"))
        assertEquals("失败", AuditLabels.preflightStatusLabel("failed"))
        assertEquals("other", AuditLabels.preflightStatusLabel("other"))
        assertEquals("通过", AuditLabels.preflightCheckStatusLabel("pass"))
        assertEquals("注意", AuditLabels.preflightCheckStatusLabel("warn"))
        assertEquals("失败", AuditLabels.preflightCheckStatusLabel("fail"))
        assertEquals("未知", AuditLabels.preflightCheckStatusLabel(""))

        assertEquals("0 B", AuditLabels.formatBytes(0))
        assertEquals("512 B", AuditLabels.formatBytes(512))
        assertEquals("1.0 KB", AuditLabels.formatBytes(1024))
        assertEquals("200.0 KB", AuditLabels.formatBytes(204800))
        assertEquals("1.5 MB", AuditLabels.formatBytes(1024L * 1024L * 3 / 2))

        val result = PdfPreflightResult(
            fileName = "paper.pdf",
            bytes = 204800,
            pages = 12,
            sha256 = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
            status = "warning",
            checks = listOf(
                PdfPreflightCheck("page_size", "页面尺寸", "pass", "A4"),
                PdfPreflightCheck("embedded_fonts", "嵌入字体", "warn", "2 个未嵌入"),
                PdfPreflightCheck("links", "超链接", "fail", "1 个死链"),
            ),
            metadata = PdfPreflightMetadata("城市热岛", "张伟", "环境研究", "LaTeX", "pdfTeX"),
        )
        assertEquals("需注意 · 12 页 · 200.0 KB · 检查通过 1/3", AuditLabels.preflightSummaryText(result))
        assertEquals(
            listOf("标题：城市热岛", "作者：张伟", "主题：环境研究", "创建工具：LaTeX", "生成器：pdfTeX"),
            AuditLabels.preflightMetadataLines(result.metadata),
        )
        assertEquals(emptyList<String>(), AuditLabels.preflightMetadataLines(PdfPreflightMetadata()))
        assertTrue(AuditLabels.PREFLIGHT_BOUNDARY.contains("不替代"))
        assertEquals(
            "已保存复核报告 #rep1（HTML，哈希 h12345678901）",
            AuditLabels.reportSavedNotice(ReviewReportMeta(id = "rep1", format = "html", contentHash = "h123456789012")),
        )
        assertEquals(
            "已保存复核报告 #—（未知格式，哈希 —）",
            AuditLabels.reportSavedNotice(ReviewReportMeta()),
        )
        assertEquals(
            "已保存复核报告 #rep2（JSON，哈希 —）",
            AuditLabels.reportSavedNotice(ReviewReportMeta(id = "rep2", format = "json")),
        )
        assertEquals("h12345678901", AuditLabels.shortHash("h123456789012"))
        assertEquals("—", AuditLabels.shortHash("  "))
    }

    @Test
    fun `report meta line and unsupported mapping mention 028 only for missing rpcs`() {
        val meta = ReviewReportMeta(
            format = "html",
            findings = 3,
            reviewed = 1,
            contentHash = "abc123def456789",
            ruleVersion = "sciark-review-rules@1",
        )
        assertEquals(
            "HTML · 复核 1 / 3 条问题 · 哈希 abc123def456 · 规则 sciark-review-rules@1",
            AuditLabels.reportMetaLine(meta),
        )
        assertEquals("未知格式", AuditLabels.reportFormatLabel(" "))
        assertTrue(AuditLabels.reportUnsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.28.0"))
        assertTrue(AuditLabels.reportUnsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("复核报告导出"))
        assertTrue(AuditLabels.reportUnsupportedMessage(CoreException("unsupported", "demo"))!!.contains("0.28.0"))
        assertNull(AuditLabels.reportUnsupportedMessage(CoreException("not_found", "x")))
        assertNull(AuditLabels.reportUnsupportedMessage(IllegalStateException("boom")))
        assertTrue(AuditLabels.unsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.28.0"))
        assertTrue(AuditLabels.unsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("复核审计"))
        assertNull(AuditLabels.unsupportedMessage(CoreException("invalid_params", "x")))
        assertNull(AuditLabels.unsupportedMessage(IllegalStateException("boom")))
    }

    @Test
    fun `pretty json formats payload and tolerates null payload`() {
        val payload = buildJsonObject {
            put("schema", "sciark-review@1")
            put("total", 2)
            put("nested", buildJsonObject { put("ok", true) })
        }
        val pretty = AuditLabels.prettyJson(payload)
        assertTrue(pretty.contains("\n"))
        assertTrue(pretty.contains("\"schema\": \"sciark-review@1\""))
        assertTrue(pretty.contains("\"ok\": true"))
        assertEquals("", AuditLabels.prettyJson(null))
        assertEquals("", AuditLabels.prettyJson(JsonNull))
        assertEquals("\"plain\"", AuditLabels.prettyJson(JsonPrimitive("plain")))
        val simple: JsonObject = buildJsonObject { put("a", 1) }
        assertEquals("{\n    \"a\": 1\n}", AuditLabels.prettyJson(simple))
    }
}

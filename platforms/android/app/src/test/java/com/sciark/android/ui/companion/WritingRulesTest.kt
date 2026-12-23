package com.sciark.android.ui.companion

import com.sciark.android.data.BilingualCompareSummary
import com.sciark.android.data.BilingualComparison
import com.sciark.android.data.BilingualIssue
import com.sciark.android.data.DiffGuard
import com.sciark.android.data.DiffHunk
import com.sciark.android.data.DiffStats
import com.sciark.android.data.DiffViolation
import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorDiffPreviewResult
import com.sciark.android.data.EditorParagraph
import com.sciark.android.data.LongformAuditChapter
import com.sciark.android.data.LongformAuditResult
import com.sciark.android.data.LongformAuditSummary
import com.sciark.android.data.LongformEvidence
import com.sciark.android.data.ReferenceCandidate
import com.sciark.android.data.SourceReport
import com.sciark.android.data.WritingLabels
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingRulesTest {

    @Test
    fun `diagnostic kind labels cover old and new kinds with raw fallback`() {
        assertEquals("长句", WritingLabels.diagnosticKindLabel("long_sentence"))
        assertEquals("限定词堆叠", WritingLabels.diagnosticKindLabel("hedge_stack"))
        assertEquals("套语", WritingLabels.diagnosticKindLabel("stock_phrase"))
        assertEquals("三段式罗列", WritingLabels.diagnosticKindLabel("list_of_three"))
        assertEquals("模板化表达", WritingLabels.diagnosticKindLabel("template_tone"))
        assertEquals("重复句", WritingLabels.diagnosticKindLabel("repeated_sentence"))
        assertEquals("重复词组", WritingLabels.diagnosticKindLabel("repeated_phrase"))
        assertEquals("段落过长", WritingLabels.diagnosticKindLabel("long_paragraph"))
        assertEquals("future_kind", WritingLabels.diagnosticKindLabel("future_kind"))
        assertEquals("未知诊断", WritingLabels.diagnosticKindLabel(""))

        assertEquals("提醒", WritingLabels.severityLabel("warn"))
        assertEquals("提示", WritingLabels.severityLabel("info"))

        val result = EditorDiagnosticsResult(paragraphCount = 12, flaggedCount = 3)
        assertEquals("本节省 12 段，标记 3 段", WritingLabels.diagnosticsSummaryText(result))
        assertEquals("本节省 0 段，标记 0 段", WritingLabels.diagnosticsSummaryText(EditorDiagnosticsResult()))
        assertEquals(
            "第 3 段 · 本文旨在……",
            WritingLabels.diagnosticParagraphTitle(EditorParagraph(blockIndex = 2, excerpt = "本文旨在……")),
        )
        assertEquals(
            "第 1 段",
            WritingLabels.diagnosticParagraphTitle(EditorParagraph(blockIndex = 0, excerpt = "  ")),
        )
    }

    @Test
    fun `diff hunk labels selection defaults and summary formatting`() {
        val hunks = listOf(
            DiffHunk(index = 0, kind = "equal", original = "同", proposed = "同"),
            DiffHunk(index = 1, kind = "delete", original = "删", proposed = ""),
            DiffHunk(index = 2, kind = "insert", original = "", proposed = "增"),
            DiffHunk(index = 3, kind = "delete", original = "再删", proposed = ""),
        )
        assertEquals("相同", WritingLabels.hunkKindLabel("equal"))
        assertEquals("新增", WritingLabels.hunkKindLabel("insert"))
        assertEquals("删除", WritingLabels.hunkKindLabel("delete"))
        assertEquals("其他", WritingLabels.hunkKindLabel("其他"))
        assertFalse(WritingLabels.isChangedHunk(hunks[0]))
        assertTrue(WritingLabels.isChangedHunk(hunks[1]))
        assertEquals(listOf(1, 2, 3), WritingLabels.changedHunkIndices(hunks))
        assertEquals(setOf(1, 2, 3), WritingLabels.defaultSelectedHunks(hunks))
        assertEquals(setOf(2), WritingLabels.insertedHunkIndices(hunks))
        assertEquals("− 删", WritingLabels.hunkDisplayText(hunks[1]))
        assertEquals("+ 增", WritingLabels.hunkDisplayText(hunks[2]))
        assertEquals("同", WritingLabels.hunkDisplayText(hunks[0]))

        val selected = WritingRules.selectedChangedIndices(
            EditorDiffPreviewResult(hunks = hunks),
            setOf(3, 0, 2),
        )
        assertEquals(listOf(2, 3), selected)

        val stats = DiffStats(
            originalChars = 100, proposedChars = 120, equalChars = 80, insertedChars = 40, deletedChars = 20,
        )
        val statsText = WritingLabels.diffStatsText(stats)
        assertTrue(statsText.contains("原 100 字 → 改后 120 字"))
        assertTrue(statsText.contains("相同 80"))
        assertTrue(statsText.contains("新增 40"))
        assertTrue(statsText.contains("删除 20"))

        assertTrue(WritingLabels.guardTitle(DiffGuard(ok = true)).contains("通过"))
        assertTrue(WritingLabels.guardTitle(DiffGuard(ok = false)).contains("未通过"))
        assertEquals("保真校验通过", WritingLabels.guardSummaryLine(DiffGuard(ok = true)))
        assertEquals(
            "保真校验通过：ok",
            WritingLabels.guardSummaryLine(DiffGuard(ok = true, summary = "ok")),
        )
        assertEquals(
            "unsupported_claim：新增未核实数值",
            WritingLabels.violationLine(DiffViolation("unsupported_claim", "新增未核实数值")),
        )
        assertTrue(WritingLabels.diffGuardBlocksApply(DiffGuard(ok = false)))
        assertFalse(WritingLabels.diffGuardBlocksApply(DiffGuard(ok = true)))
        assertEquals("+10 −4 · 保真通过", WritingLabels.suggestionDiffSummaryText(10, 4, true))
        assertEquals("+0 −0 · 保真未通过", WritingLabels.suggestionDiffSummaryText(-1, 0, false))
        assertEquals("部分采纳所选（2 处）", WritingLabels.applyPartialButtonText(2))
        assertEquals("部分采纳所选（0 处）", WritingLabels.applyPartialButtonText(0))
    }

    @Test
    fun `apply gate and validation rules refuse empty selection guard failure and bad input`() {
        val hunks = listOf(
            DiffHunk(index = 0, kind = "equal", original = "同", proposed = "同"),
            DiffHunk(index = 1, kind = "insert", original = "", proposed = "增"),
        )
        val ok = EditorDiffPreviewResult(hunks = hunks, guard = DiffGuard(ok = true))
        val bad = EditorDiffPreviewResult(hunks = hunks, guard = DiffGuard(ok = false))

        assertEquals("请至少选择一处改动", WritingRules.applyGateError(null, emptyList()))
        assertEquals("请至少选择一处改动", WritingRules.applyGateError(ok, emptyList()))
        assertNull(WritingRules.applyGateError(ok, listOf(1)))
        assertTrue(WritingRules.applyGateError(bad, listOf(1))!!.contains("保真校验未通过"))
        assertEquals(listOf(1), WritingRules.selectedChangedIndices(ok, setOf(0, 1)))

        assertEquals("section section-1 / block 1", WritingRules.suggestionDiffTitle("section-1", 0))
        assertEquals("section section-1 / block 2", WritingRules.suggestionDiffTitle("section-1", 1))

        assertEquals("摘要不能为空", WritingRules.validateDigestSummary("   "))
        assertEquals("摘要不能超过 2000 字", WritingRules.validateDigestSummary("a".repeat(2001)))
        assertNull(WritingRules.validateDigestSummary("完成初稿"))

        assertEquals(null to null, WritingRules.parseOptionalCount(""))
        assertEquals(0 to null, WritingRules.parseOptionalCount("0"))
        assertEquals(12 to null, WritingRules.parseOptionalCount(" 12 "))
        assertEquals(null to "引用数与字数必须是非负整数", WritingRules.parseOptionalCount("-1"))
        assertEquals(null to "引用数与字数必须是非负整数", WritingRules.parseOptionalCount("abc"))

        assertEquals("译文不能为空", WritingRules.validateTranslation("  "))
        assertNull(WritingRules.validateTranslation("A translation"))

        assertNull(WritingRules.normalizeLang("  "))
        assertEquals("en", WritingRules.normalizeLang(" en "))
        assertNull(WritingRules.validateLang("en"))
        assertNull(WritingRules.validateLang(""))
        assertTrue(WritingRules.validateLang("a b") != null)
        assertTrue(WritingRules.validateLang("x".repeat(17)) != null)

        assertTrue(WritingRules.validateReferenceQuery("a") != null)
        assertNull(WritingRules.validateReferenceQuery("ab"))
        assertNull(WritingRules.validateReferenceQuery("10.1000/xyz"))
        assertTrue(WritingRules.validateReferenceQuery("x".repeat(501)) != null)
    }

    @Test
    fun `longform audit labels budgets and deficit detection`() {
        val unbuilt = LongformAuditResult(built = false)
        assertEquals("尚未生成蓝图（不会显示为完成）", WritingLabels.longformAuditSummaryText(unbuilt))

        val audit = LongformAuditResult(
            built = true,
            completeBlocked = true,
            summary = LongformAuditSummary(
                chapters = 4, done = 1, planned = 2, drafting = 1,
                words = 3200, targetWords = 30000, percent = 25,
            ),
        )
        val summary = WritingLabels.longformAuditSummaryText(audit)
        assertTrue(summary.contains("共 4 章"))
        assertTrue(summary.contains("计划中 2"))
        assertTrue(summary.contains("写作中 1"))
        assertTrue(summary.contains("已完成 1"))
        assertTrue(summary.contains("3200 / 目标 30000 字"))
        assertTrue(summary.contains("25%"))

        val chapter = LongformAuditChapter(
            chapterId = "ch1", title = "引言", actualWords = 1200, targetWords = 4000, percent = 30,
            contract = LongformEvidence(papers = 12, citations = 30, figures = 2),
            actual = LongformEvidence(papers = 5, citations = 30, figures = 0),
        )
        assertEquals("已写 1200 / 目标 4000 字 · 30%", WritingLabels.auditChapterWordsText(chapter))
        assertEquals("文献 5/12 · 引用 30/30 · 图表 0/2", WritingLabels.chapterBudgetText(chapter.contract, chapter.actual))
        assertTrue(WritingLabels.chapterBudgetHasDeficit(chapter.contract, chapter.actual))
        assertFalse(
            WritingLabels.chapterBudgetHasDeficit(
                LongformEvidence(papers = 0, citations = 0, figures = 0),
                LongformEvidence(papers = 0, citations = 0, figures = 0),
            ),
        )
        assertFalse(
            WritingLabels.chapterBudgetHasDeficit(
                LongformEvidence(papers = 2, citations = 3, figures = 1),
                LongformEvidence(papers = 2, citations = 3, figures = 1),
            ),
        )
        assertTrue(WritingLabels.chapterBudgetHasDeficit(
            LongformEvidence(papers = 2, citations = 3, figures = 1),
            LongformEvidence(papers = 2, citations = 3, figures = 0),
        ))
    }

    @Test
    fun `bilingual labels statuses issues summary headers and locate notice`() {
        assertEquals("缺失译文", WritingLabels.bilingualStatusLabel("missing"))
        assertEquals("一致", WritingLabels.bilingualStatusLabel("aligned"))
        assertEquals("待复核", WritingLabels.bilingualStatusLabel("needs_review"))
        assertEquals("raw", WritingLabels.bilingualStatusLabel("raw"))

        assertEquals("缺失译文", WritingLabels.bilingualIssueLabel("missing_translation"))
        assertEquals("源段落已修改", WritingLabels.bilingualIssueLabel("source_changed"))
        assertEquals("数字", WritingLabels.bilingualIssueLabel("number"))
        assertEquals("引用", WritingLabels.bilingualIssueLabel("citation"))
        assertEquals("链接", WritingLabels.bilingualIssueLabel("url"))
        assertEquals("术语", WritingLabels.bilingualIssueLabel("term"))
        assertEquals("否定语气", WritingLabels.bilingualIssueLabel("negation"))
        assertEquals("可能性语气", WritingLabels.bilingualIssueLabel("possibility"))
        assertEquals("报道/关联语气", WritingLabels.bilingualIssueLabel("reporting"))
        assertEquals("限定语气", WritingLabels.bilingualIssueLabel("limitation"))
        assertEquals("other", WritingLabels.bilingualIssueLabel("other"))
        assertEquals(
            "• 数字：42 与 24 不一致",
            WritingLabels.bilingualIssueLine(BilingualIssue(kind = "number", detail = "42 与 24 不一致")),
        )

        val comparison = BilingualComparison(
            sectionKey = "section-1", sectionTitle = "引言", blockIndex = 2,
            sourceLang = "zh", lang = "en",
        )
        assertEquals("引言 · 第 3 段 · zh → en", WritingLabels.comparisonHeaderText(comparison))
        assertEquals(
            "section-2 · 第 1 段 · 源语言 → 目标语言",
            WritingLabels.comparisonHeaderText(BilingualComparison(sectionKey = "section-2")),
        )

        val summary = BilingualCompareSummary(
            paragraphs = 5, translated = 3, missing = 2, aligned = 2, needsReview = 1,
        )
        assertEquals(
            "段落 5 · 已翻译 3 · 缺失 2 · 一致 2 · 待复核 1",
            WritingLabels.bilingualSummaryText(summary),
        )
        assertEquals("已定位第 3 段：引言", WritingLabels.locateBlockNotice("引言", "section-1", 2))
        assertEquals("已定位第 1 段：section-9", WritingLabels.locateBlockNotice("", "section-9", 0))
        assertEquals("已定位第 1 段：未命名节", WritingLabels.locateBlockNotice("", "", 0))

        assertEquals(
            comparison,
            WritingRules.locateComparison(listOf(comparison), " section-1 "),
        )
        assertNull(WritingRules.locateComparison(listOf(comparison), " "))
        assertNull(WritingRules.locateComparison(listOf(comparison), "section-9"))
    }

    @Test
    fun `reference labels urls and report lines stay honest`() {
        assertEquals("DOI 匹配", WritingLabels.referenceMatchLabel("doi_match"))
        assertEquals("标题匹配", WritingLabels.referenceMatchLabel("title_match"))
        assertEquals("未确认", WritingLabels.referenceMatchLabel("unconfirmed"))
        assertEquals("raw", WritingLabels.referenceMatchLabel("raw"))
        assertEquals("已核查线索：找到 2 条候选（仅作线索提示）", WritingLabels.referenceCandidatesSummary(2))

        assertEquals("正常", WritingLabels.sourceStatusLabel("ok"))
        assertEquals("无结果", WritingLabels.sourceStatusLabel("empty"))
        assertEquals("出错", WritingLabels.sourceStatusLabel("error"))
        assertEquals("crossref · 正常 · 2 条", WritingLabels.referenceReportLine(SourceReport(source = "crossref", status = "ok", count = 2)))
        val limited = WritingLabels.referenceReportLine(
            SourceReport(source = "arxiv", status = "error", count = 0, rateLimited = true, message = "timeout"),
        )
        assertTrue(limited.contains("限流"))
        assertTrue(limited.contains("timeout"))

        val candidate = ReferenceCandidate(
            index = 0, title = "Paper", authors = listOf("A", "B", "C", "D"),
            year = 2024, venue = "Journal", source = "crossref",
        )
        assertEquals("A、B、C 等 · 2024 · Journal · crossref", WritingLabels.referenceCandidateMeta(candidate))
        assertEquals("", WritingLabels.referenceCandidateMeta(ReferenceCandidate()))

        assertEquals("https://doi.org/10.1000/xyz", WritingLabels.referenceDoiUrl(" 10.1000/xyz "))
        assertNull(WritingLabels.referenceDoiUrl(null))
        assertNull(WritingLabels.referenceDoiUrl("  "))
        assertTrue(WritingLabels.isOpenableHttpUrl("https://example.org/x"))
        assertTrue(WritingLabels.isOpenableHttpUrl("http://example.org"))
        assertFalse(WritingLabels.isOpenableHttpUrl("javascript:alert(1)"))
        assertFalse(WritingLabels.isOpenableHttpUrl("ftp://example.org"))
        assertFalse(WritingLabels.isOpenableHttpUrl("https://"))
        assertFalse(WritingLabels.isOpenableHttpUrl(null))
        assertFalse(WritingLabels.isOpenableHttpUrl(""))

        assertEquals("已保存核查报告到本机（#rep12345）", WritingLabels.savedReportNote("rep123456789"))
        assertNull(WritingLabels.savedReportNote(null))
        assertNull(WritingLabels.savedReportNote("  "))
    }
}

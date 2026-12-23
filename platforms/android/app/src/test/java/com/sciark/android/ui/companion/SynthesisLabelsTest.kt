package com.sciark.android.ui.companion

import com.sciark.android.data.ConflictDto
import com.sciark.android.data.CoreException
import com.sciark.android.data.GraphSummaryDto
import com.sciark.android.data.MapCountsDto
import com.sciark.android.data.MapCountDto
import com.sciark.android.data.MapGapDto
import com.sciark.android.data.MatrixEvidenceDto
import com.sciark.android.data.RecomputeAnchorDto
import com.sciark.android.data.RecomputeItemDto
import com.sciark.android.data.RecomputeResultDto
import com.sciark.android.data.RecomputeSourceDto
import com.sciark.android.data.RecomputeSummaryDto
import com.sciark.android.data.ResearchMapDiffCountDto
import com.sciark.android.data.ResearchMapDiffDto
import com.sciark.android.data.ResearchMapDiffFieldDto
import com.sciark.android.data.ResearchMapMeta
import com.sciark.android.data.ResearchMapTopicChangeDto
import com.sciark.android.data.SynthesisLabels
import com.sciark.android.data.SynthesisSummaryDto
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SynthesisLabelsTest {

    @Test
    fun `relation status verdict kind and graph labels map to honest chinese`() {
        assertEquals("支持", SynthesisLabels.relationLabel("support"))
        assertEquals("矛盾", SynthesisLabels.relationLabel("contradict"))
        assertEquals("提及", SynthesisLabels.relationLabel("mention"))
        assertEquals("已接受", SynthesisLabels.claimStatusLabel("accepted"))
        assertEquals("已拒绝", SynthesisLabels.claimStatusLabel("rejected"))
        assertEquals("已过期", SynthesisLabels.claimStatusLabel("stale"))
        assertEquals("待确认", SynthesisLabels.claimStatusLabel("proposed"))
        assertEquals("正常", SynthesisLabels.sourceStatusLabel("ok"))
        assertEquals("证据缺失", SynthesisLabels.sourceStatusLabel("evidence_missing"))
        assertEquals("锚点超界", SynthesisLabels.sourceStatusLabel("anchor_out_of_range"))
        assertEquals("连接过期", SynthesisLabels.sourceStatusLabel("claim_stale"))
        assertEquals("吻合", SynthesisLabels.verdictLabel("match"))
        assertEquals("不一致", SynthesisLabels.verdictLabel("mismatch"))
        assertEquals("无法核验", SynthesisLabels.verdictLabel("cannot_verify"))
        assertEquals("算式算术", SynthesisLabels.recomputeKindLabel("arithmetic"))
        assertEquals("百分比", SynthesisLabels.recomputeKindLabel("percentage"))
        assertEquals("样本量", SynthesisLabels.recomputeKindLabel("sample_size"))
        assertEquals("数值", SynthesisLabels.recomputeKindLabel("number"))
        assertEquals("引用编号", SynthesisLabels.recomputeKindLabel("citation_p"))
        assertEquals("引用键", SynthesisLabels.recomputeKindLabel("citation_key"))
        assertEquals("证据方向冲突", SynthesisLabels.conflictKindLabel("relation_conflict"))
        assertEquals("断言", SynthesisLabels.graphNodeTypeLabel("claim"))
        assertEquals("证据卡", SynthesisLabels.graphNodeTypeLabel("evidence"))
        assertEquals("文献", SynthesisLabels.graphNodeTypeLabel("paper"))
        assertEquals("unknown", SynthesisLabels.graphNodeTypeLabel("unknown"))
    }

    @Test
    fun `primitiveText formats strings numbers booleans null missing and containers`() {
        assertEquals("旧文", SynthesisLabels.primitiveText(JsonPrimitive("旧文")))
        assertEquals("2", SynthesisLabels.primitiveText(JsonPrimitive(2)))
        assertEquals("true", SynthesisLabels.primitiveText(JsonPrimitive(true)))
        assertEquals("—", SynthesisLabels.primitiveText(null))
        assertEquals("—", SynthesisLabels.primitiveText(JsonNull))
        assertEquals("—", SynthesisLabels.primitiveText(JsonPrimitive("")))
        assertEquals("a、b", SynthesisLabels.primitiveText(kotlinx.serialization.json.JsonArray(listOf(JsonPrimitive("a"), JsonPrimitive("b")))))
        assertEquals("k=1", SynthesisLabels.primitiveText(JsonObject(mapOf("k" to JsonPrimitive(1)))))
        assertEquals("一句话摘要", SynthesisLabels.diffSummaryText(JsonPrimitive("一句话摘要")))
        assertEquals("", SynthesisLabels.diffSummaryText(null))
    }

    @Test
    fun `diff labels cover counts and topic fields`() {
        assertEquals("文献", SynthesisLabels.diffFieldLabel("paperCount"))
        assertEquals("文献", SynthesisLabels.diffFieldLabel("papers"))
        assertEquals("已分析", SynthesisLabels.diffFieldLabel("analyzed"))
        assertEquals("待分析", SynthesisLabels.diffFieldLabel("missingAnalysis"))
        assertEquals("证据卡", SynthesisLabels.diffFieldLabel("evidence"))
        assertEquals("有效证据", SynthesisLabels.diffFieldLabel("activeEvidence"))
        assertEquals("待复核证据", SynthesisLabels.diffFieldLabel("staleEvidence"))
        assertEquals("断言", SynthesisLabels.diffFieldLabel("claims"))
        assertEquals("已接受断言", SynthesisLabels.diffFieldLabel("acceptedClaims"))
        assertEquals("待确认断言", SynthesisLabels.diffFieldLabel("pendingClaims"))
        assertEquals("材料", SynthesisLabels.diffFieldLabel("materials"))
        assertEquals("笔记", SynthesisLabels.diffFieldLabel("notes"))
        assertEquals("术语", SynthesisLabels.diffFieldLabel("glossaryTerms"))
        assertEquals("customField", SynthesisLabels.diffFieldLabel("customField"))
        assertEquals("新增", SynthesisLabels.topicChangeLabel("added"))
        assertEquals("移除", SynthesisLabels.topicChangeLabel("removed"))
        assertEquals("变更", SynthesisLabels.topicChangeLabel("changed"))
    }

    @Test
    fun `summary and report builders include all counts`() {
        val summary = SynthesisSummaryDto(
            claims = 5, accepted = 2, proposed = 1, rejected = 1, stale = 1,
            evidenceCards = 4, activeEvidence = 3, staleEvidence = 1, papers = 2, conflicts = 1,
        )
        val text = SynthesisLabels.matrixSummaryText(summary)
        assertTrue(text.contains("断言 5 条"))
        assertTrue(text.contains("已接受 2"))
        assertTrue(text.contains("待确认 1"))
        assertTrue(text.contains("已拒绝 1"))
        assertTrue(text.contains("过期 1"))
        assertTrue(text.contains("有效证据 3 / 待复核 1"))
        assertTrue(text.contains("文献 2"))
        assertTrue(text.contains("冲突 1"))

        val graph = SynthesisLabels.graphSummaryText(GraphSummaryDto(nodes = 3, edges = 2, claims = 1, evidence = 1, papers = 1, conflicts = 0))
        assertEquals("节点 3 · 连线 2 · 断言 1 · 证据 1 · 文献 1 · 冲突 0", graph)

        val recompute = SynthesisLabels.recomputeSummaryText(
            RecomputeSummaryDto(total = 4, match = 2, mismatch = 1, cannotVerify = 1),
        )
        assertEquals("共 4 条 · 吻合 2 · 不一致 1 · 无法核验 1", recompute)

        val counts = MapCountsDto(
            papers = 3, analyzed = 2, missingAnalysis = 1, evidence = 4, activeEvidence = 3,
            staleEvidence = 1, claims = 5, acceptedClaims = 2, pendingClaims = 2,
            materials = 6, notes = 7, glossaryTerms = 8,
        )
        val lines = SynthesisLabels.mapCountsLines(counts)
        assertEquals(4, lines.size)
        assertTrue(lines[0].contains("文献 3 · 已分析 2 · 待分析 1"))
        assertTrue(lines[1].contains("证据 4 · 有效 3 · 待复核 1"))
        assertTrue(lines[2].contains("断言 5 · 已接受 2 · 待确认 2"))
        assertTrue(lines[3].contains("材料 6 · 笔记 7 · 术语 8"))
    }

    @Test
    fun `evidence line and recompute report render missing optional fields honestly`() {
        val full = MatrixEvidenceDto(
            passageId = "ps1", paperId = "paper-1", paperTitle = "论文 A", paperYear = 2024,
            citationKey = "zhang2024", page = 4, evidenceStatus = "active",
        )
        val line = SynthesisLabels.evidenceLine(full)
        assertEquals("论文 A · (2024) · zhang2024 · 第 4 页 · 有效", line)
        val bare = MatrixEvidenceDto(passageId = "ps2")
        assertEquals("", SynthesisLabels.evidenceLine(bare))

        val result = RecomputeResultDto(
            generatedAt = "2026-12-23T00:00:00Z",
            items = listOf(
                RecomputeItemDto(
                    id = "r1", kind = "arithmetic", verdict = "match", claim = "1+2=3",
                    detail = "吻合", inputs = listOf("1", "2"), source = RecomputeSourceDto(paperTitle = "论文 A"),
                    anchor = RecomputeAnchorDto(sectionKey = "section-1", paragraphIndex = 1, snippet = "1+2=3"),
                ),
                RecomputeItemDto(id = "r2", kind = "number", verdict = "mismatch", claim = "42", detail = "不一致"),
            ),
            summary = RecomputeSummaryDto(total = 2, match = 1, mismatch = 1),
        )
        val report = SynthesisLabels.recomputeReport(result)
        assertTrue(report.contains("共 2 条 · 吻合 1 · 不一致 1 · 无法核验 0"))
        assertTrue(report.contains("[吻合] 算式算术：1+2=3（section-1 第 2 段） — 吻合"))
        assertTrue(report.contains("[不一致] 数值：42 — 不一致"))
    }

    @Test
    fun `diff report includes changes gaps controversies and count moves`() {
        val diff = ResearchMapDiffDto(
            from = ResearchMapMeta(id = "s1", label = "旧", revision = 1),
            to = ResearchMapMeta(id = "s2", label = "", revision = 2),
            sameContent = false,
            topicsAdded = listOf("新主题"),
            topicsRemoved = listOf("旧主题"),
            topicChanges = listOf(
                ResearchMapTopicChangeDto(
                    topic = "热岛", change = "changed",
                    fields = listOf(ResearchMapDiffFieldDto(name = "paperCount", before = JsonPrimitive(1), after = JsonPrimitive(2))),
                ),
            ),
            methodsAdded = listOf("回归"),
            gapsAdded = listOf(MapGapDto(topic = "热岛", kind = "missing_analysis", detail = "缺少分析")),
            controversiesAdded = listOf(ConflictDto(id = "cf1", claimText = "断言", summary = "摘要")),
            counts = listOf(ResearchMapDiffCountDto(name = "papers", before = JsonPrimitive(1), after = JsonPrimitive(2))),
            summary = JsonPrimitive("新增 1 个主题"),
        )
        val report = SynthesisLabels.diffReport(diff)
        assertTrue(report.contains("旧 → 未命名快照"))
        assertTrue(report.contains("新增 1 个主题"))
        assertTrue(report.contains("新增主题：新主题"))
        assertTrue(report.contains("热岛（变更）：文献 1 → 2"))
        assertTrue(report.contains("新增方法：回归"))
        assertTrue(report.contains("新增缺口：热岛 缺少分析"))
        assertTrue(report.contains("新增争议：断言"))
        assertTrue(report.contains("文献：1 → 2"))

        val same = ResearchMapDiffDto(sameContent = true)
        assertTrue(SynthesisLabels.diffReport(same).contains("内容一致"))
        assertEquals("未命名快照", SynthesisLabels.snapshotTitle(ResearchMapMeta()))
        assertEquals("#1 初稿 · r2", SynthesisLabels.snapshotChipLabel(ResearchMapMeta(label = "初稿", revision = 2), 0))
    }

    @Test
    fun `research map json is pretty printed and parseable`() {
        val map = com.sciark.android.data.ResearchMapDto(
            projectId = "p1",
            label = "地图",
            topics = emptyList(),
            methods = listOf(MapCountDto(name = "回归", count = 1, paperIds = listOf("p1"))),
        )
        val json = SynthesisLabels.mapJson(map)
        assertTrue(json.contains("\n"))
        assertTrue(json.contains("\"回归\""))
    }

    @Test
    fun `recompute and diff selection rules validate drafts`() {
        assertEquals(null to null, SynthesisRules.parseBlockIndex(""))
        assertEquals(null to null, SynthesisRules.parseBlockIndex("   "))
        assertEquals(0 to null, SynthesisRules.parseBlockIndex("0"))
        assertEquals(12 to null, SynthesisRules.parseBlockIndex(" 12 "))
        assertEquals(null to "段落序号必须是非负整数", SynthesisRules.parseBlockIndex("-1"))
        assertEquals(null to "段落序号必须是非负整数", SynthesisRules.parseBlockIndex("abc"))
        assertEquals(null to "段落序号必须是非负整数", SynthesisRules.parseBlockIndex("1.5"))
        assertNull(SynthesisRules.normalizeSectionFilter("  "))
        assertEquals("section-1", SynthesisRules.normalizeSectionFilter(" section-1 "))
        assertEquals("请选择两个不同的快照进行比较", SynthesisRules.validateDiffSelection(null, "s2"))
        assertEquals("请选择两个不同的快照进行比较", SynthesisRules.validateDiffSelection("s1", null))
        assertEquals("请选择两个不同的快照进行比较", SynthesisRules.validateDiffSelection(" ", ""))
        assertNull(SynthesisRules.validateDiffSelection("s1", "s1"))
        assertNull(SynthesisRules.validateDiffSelection("s1", "s2"))
    }

    @Test
    fun `unsupported hints mention 026 core only for missing rpc codes`() {
        assertTrue(SynthesisLabels.unsupportedMessage(CoreException("unknown_method", "x"))!!.contains("0.26.0"))
        assertTrue(SynthesisLabels.unsupportedMessage(CoreException("unsupported_method", "x"))!!.contains("综合工作台"))
        assertNull(SynthesisLabels.unsupportedMessage(CoreException("not_found", "x")))
    }
}

package com.sciark.android.data

import com.sciark.android.ui.analysisAxisLabel
import com.sciark.android.ui.analysisDesignLabel
import com.sciark.android.ui.analysisEngineLabel
import com.sciark.android.ui.analysisEvidenceLabel
import com.sciark.android.ui.analysisGapKindLabel
import com.sciark.android.ui.analysisReplicabilityLabel
import com.sciark.android.ui.analysisSourceLabel
import com.sciark.android.ui.analysisStanceLabel
import com.sciark.android.ui.confidencePercent
import com.sciark.android.ui.coverageCountsLabel
import com.sciark.android.ui.coverageRowDesigns
import com.sciark.android.ui.coverageRowMeta
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * M8 结构化分析与主题覆盖契约的 JVM 测试。
 *
 * 不加载 JNI，只验证 serde camelCase 的线上形状能解码（含缺字段与 `analysis: null`），
 * 以及界面枚举映射、百分比与覆盖摘要的确定性输出。
 */
class AnalysisContractsTest {

    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun `list decode keeps records and fills defaults`() {
        val raw = """
            {
              "schema": "sciark-analysis@1",
              "total": 2,
              "records": [
                {
                  "projectId": "proj-1",
                  "paperId": "paper-1",
                  "paperTitle": "睡眠与记忆巩固",
                  "analysis": {
                    "question": "睡眠是否促进陈述性记忆巩固？",
                    "design": "cohort",
                    "sample": "n=120 大学生",
                    "stance": "supports",
                    "evidence": "moderate",
                    "replicability": "medium",
                    "methods": ["睡眠日记", "延迟回忆测试"],
                    "findings": ["慢波睡眠时长与回忆成绩正相关"],
                    "limitations": ["样本单一"],
                    "missing": ["效应量"],
                    "labels": [
                      {"axis": "design", "label": "cohort", "confidence": 0.92, "source": "rule"},
                      {"axis": "topic", "label": "睡眠", "confidence": 1, "source": "manual"}
                    ],
                    "confidence": 0.81,
                    "engine": "rule",
                    "model": ""
                  },
                  "updatedAt": "2026-02-01T10:00:00Z"
                },
                {
                  "projectId": "proj-1",
                  "paperId": "paper-2"
                }
              ]
            }
        """.trimIndent()

        val result = json.decodeFromString(AnalysisListResult.serializer(), raw)

        assertEquals("sciark-analysis@1", result.schema)
        assertEquals(2L, result.total)
        assertEquals(2, result.records.size)

        val first = result.records[0]
        assertEquals("睡眠与记忆巩固", first.paperTitle)
        assertEquals("cohort", first.analysis.design)
        assertEquals("supports", first.analysis.stance)
        assertEquals(2, first.analysis.methods.size)
        assertEquals(listOf("效应量"), first.analysis.missing)
        assertEquals(0.81, first.analysis.confidence, 0.0001)
        assertEquals("rule", first.analysis.engine)

        val minimal = result.records[1]
        assertEquals("", minimal.paperTitle)
        assertEquals("", minimal.analysis.question)
        assertEquals("unknown", minimal.analysis.design)
        assertEquals("unclear", minimal.analysis.stance)
        assertEquals("unknown", minimal.analysis.evidence)
        assertEquals("unknown", minimal.analysis.replicability)
        assertTrue(minimal.analysis.methods.isEmpty())
        assertTrue(minimal.analysis.labels.isEmpty())
        assertEquals(0.0, minimal.analysis.confidence, 0.0001)
        assertEquals("manual", minimal.analysis.engine)
    }

    @Test
    fun `labels decode keeps axis confidence and source`() {
        val raw = """
            {
              "projectId": "proj-1",
              "paperId": "paper-1",
              "analysis": {
                "labels": [
                  {"axis": "direction", "label": "正向", "confidence": 0.7, "source": "ai"},
                  {"axis": "population", "label": "大学生", "confidence": 1, "source": "manual"},
                  {"axis": "evidence"}
                ]
              }
            }
        """.trimIndent()

        val stored = json.decodeFromString(StoredAnalysis.serializer(), raw)
        val labels = stored.analysis.labels

        assertEquals(3, labels.size)
        assertEquals("direction", labels[0].axis)
        assertEquals(0.7, labels[0].confidence, 0.0001)
        assertEquals("ai", labels[0].source)
        assertEquals(1.0, labels[1].confidence, 0.0001)
        assertEquals("", labels[2].label)
        assertEquals(0.0, labels[2].confidence, 0.0001)
        assertEquals("", labels[2].source)
    }

    @Test
    fun `coverage decode keeps rows gaps and markdown`() {
        val raw = """
            {
              "schema": "sciark-analysis@1",
              "projectId": "proj-1",
              "totalPapers": 12,
              "analyzed": 5,
              "missingAnalysis": 7,
              "noAbstract": 2,
              "rows": [
                {
                  "topic": "睡眠与记忆",
                  "total": 8,
                  "supports": 3,
                  "mixed": 1,
                  "refutes": 2,
                  "unclear": 2,
                  "missingAnalysis": 2,
                  "designs": ["cohort", "rct"]
                }
              ],
              "gaps": [
                {"topic": "睡眠与记忆", "kind": "thin", "detail": "仅有 8 篇，证据偏薄"},
                {"topic": "睡眠与记忆", "kind": "missing_analysis", "detail": "2 篇未分析"}
              ],
              "markdown": "# 主题覆盖",
              "generatedAt": "2026-02-01T10:00:00Z"
            }
        """.trimIndent()

        val report = json.decodeFromString(CoverageReport.serializer(), raw)

        assertEquals("proj-1", report.projectId)
        assertEquals(12L, report.totalPapers)
        assertEquals(5L, report.analyzed)
        assertEquals(7L, report.missingAnalysis)
        assertEquals(2L, report.noAbstract)
        assertEquals(1, report.rows.size)
        val row = report.rows[0]
        assertEquals("睡眠与记忆", row.topic)
        assertEquals(8L, row.total)
        assertEquals(3L, row.supports)
        assertEquals(listOf("cohort", "rct"), row.designs)
        assertEquals(2, report.gaps.size)
        assertEquals("thin", report.gaps[0].kind)
        assertEquals("仅有 8 篇，证据偏薄", report.gaps[0].detail)
        assertEquals("# 主题覆盖", report.markdown)
        assertEquals("2026-02-01T10:00:00Z", report.generatedAt)
    }

    @Test
    fun `get result tolerates missing analysis`() {
        assertNull(json.decodeFromString(AnalysisResult.serializer(), """{"analysis":null}""").analysis)
        assertNull(json.decodeFromString(AnalysisResult.serializer(), "{}").analysis)
    }

    @Test
    fun `labels map enumerations and pass unknown values through`() {
        assertEquals("随机对照试验", analysisDesignLabel("rct"))
        assertEquals("元分析", analysisDesignLabel("meta_analysis"))
        assertEquals("横断面研究", analysisDesignLabel("cross_sectional"))
        assertEquals("未识别", analysisDesignLabel("unknown"))
        assertEquals("未识别", analysisDesignLabel(""))

        assertEquals("支持", analysisStanceLabel("supports"))
        assertEquals("否定", analysisStanceLabel("refutes"))
        assertEquals("不明确", analysisStanceLabel(""))
        assertEquals("weird", analysisStanceLabel("weird"))

        assertEquals("中", analysisEvidenceLabel("moderate"))
        assertEquals("未知", analysisEvidenceLabel("unknown"))
        assertEquals("中", analysisReplicabilityLabel("medium"))

        assertEquals("研究设计", analysisAxisLabel("design"))
        assertEquals("证据等级", analysisAxisLabel("evidence"))
        assertEquals("标签轴未知", analysisAxisLabel(""))

        assertEquals("规则引擎", analysisSourceLabel("rule"))
        assertEquals("手工录入", analysisSourceLabel("manual"))
        assertEquals("引擎未知", analysisEngineLabel(""))

        assertEquals("证据偏薄", analysisGapKindLabel("thin"))
        assertEquals("缺少支持", analysisGapKindLabel("no_support"))
        assertEquals("设计强度不足", analysisGapKindLabel("weak_design"))
        assertEquals("存在未分析文献", analysisGapKindLabel("missing_analysis"))
        assertEquals("缺少摘要", analysisGapKindLabel("no_abstract"))
        assertEquals("覆盖缺口", analysisGapKindLabel(""))
    }

    @Test
    fun `confidence percent and coverage summaries are deterministic`() {
        assertEquals("85%", confidencePercent(0.85))
        assertEquals("86%", confidencePercent(0.855))
        assertEquals("100%", confidencePercent(1.0))
        assertEquals("100%", confidencePercent(1.2))
        assertEquals("0%", confidencePercent(-0.2))
        assertEquals("0%", confidencePercent(Double.NaN))

        val report = CoverageReport(
            totalPapers = 12,
            analyzed = 5,
            missingAnalysis = 7,
            noAbstract = 2,
        )
        assertEquals("共 12 篇 · 已分析 5 · 未分析 7 · 无摘要 2", coverageCountsLabel(report))
        assertEquals(
            "共 0 篇 · 已分析 0 · 未分析 0 · 无摘要 0",
            coverageCountsLabel(CoverageReport(missingAnalysis = -3)),
        )

        val row = CoverageRow(
            topic = "睡眠",
            total = 8,
            supports = 3,
            mixed = 1,
            refutes = 2,
            unclear = 2,
            missingAnalysis = 2,
            designs = listOf("cohort", "rct"),
        )
        assertEquals(
            "共 8 篇 · 支持 3 · 混合 1 · 否定 2 · 不明确 2 · 未分析 2",
            coverageRowMeta(row),
        )
        assertEquals("队列研究、随机对照试验", coverageRowDesigns(row))
        assertEquals("未识别研究设计", coverageRowDesigns(CoverageRow()))
    }

    @Test
    fun `analysis params trim ids and clamp limit`() {
        val get = CoreContract.analysisGetParams("  proj-1  ", " paper-1 ")
        assertEquals("proj-1", get["projectId"]?.jsonPrimitive?.content)
        assertEquals("paper-1", get["paperId"]?.jsonPrimitive?.content)

        assertEquals(
            50,
            CoreContract.analysisListParams("proj-1")["limit"]?.jsonPrimitive?.int,
        )
        assertEquals(
            1,
            CoreContract.analysisListParams("proj-1", limit = 0)["limit"]?.jsonPrimitive?.int,
        )
        assertEquals(
            100,
            CoreContract.analysisListParams("proj-1", limit = 500)["limit"]?.jsonPrimitive?.int,
        )

        val coverage = CoreContract.analysisCoverageParams(" proj-1 ")
        assertEquals("proj-1", coverage["projectId"]?.jsonPrimitive?.content)
    }
}

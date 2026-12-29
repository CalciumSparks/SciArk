package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * M8 AN-1 结构化论文分析与主题覆盖（native-core-v1，契约版本仍为 1）。
 *
 * Android 是只读端：只调用 `analysis.get` / `analysis.list` / `analysis.coverage`，
 * 不运行规则引擎、不保存分析、不调用模型。字段与 protocol/native-core-v1.md 的
 * 「M8 additions」一一对应；所有字段都带默认值，内核将来新增字段或省略旧字段时
 * 解码不会失败。计数用 Long 承接，置信度用 Double 承接（JSON 整数 1 也能解码）。
 */
@Serializable
data class AnalysisLabel(
    /** design | topic | direction | population | evidence */
    @SerialName("axis")
    val axis: String = "",
    @SerialName("label")
    val label: String = "",
    /** 0..1；内核按 f64 序列化，缺失时为 0。 */
    @SerialName("confidence")
    val confidence: Double = 0.0,
    /** rule | ai | manual */
    @SerialName("source")
    val source: String = "",
)

/** 单篇文献的结构化分析；`missing` 记录“未报告”的字段，绝不伪造内容。 */
@Serializable
data class PaperAnalysis(
    @SerialName("question")
    val question: String = "",
    /** meta_analysis | systematic_review | rct | cohort | case_control | cross_sectional |
     *  experiment | qualitative | review | theoretical | unknown */
    @SerialName("design")
    val design: String = "unknown",
    @SerialName("sample")
    val sample: String = "",
    /** supports | mixed | refutes | unclear */
    @SerialName("stance")
    val stance: String = "unclear",
    /** high | moderate | low | unknown */
    @SerialName("evidence")
    val evidence: String = "unknown",
    /** high | medium | low | unknown */
    @SerialName("replicability")
    val replicability: String = "unknown",
    @SerialName("methods")
    val methods: List<String> = emptyList(),
    @SerialName("findings")
    val findings: List<String> = emptyList(),
    @SerialName("limitations")
    val limitations: List<String> = emptyList(),
    @SerialName("missing")
    val missing: List<String> = emptyList(),
    @SerialName("labels")
    val labels: List<AnalysisLabel> = emptyList(),
    @SerialName("confidence")
    val confidence: Double = 0.0,
    /** rule | ai | manual */
    @SerialName("engine")
    val engine: String = "manual",
    @SerialName("model")
    val model: String = "",
)

/** `analysis.get` / `analysis.list` 的记录：分析内容 + 题名与更新时间。 */
@Serializable
data class StoredAnalysis(
    @SerialName("projectId")
    val projectId: String = "",
    @SerialName("paperId")
    val paperId: String = "",
    @SerialName("paperTitle")
    val paperTitle: String = "",
    @SerialName("analysis")
    val analysis: PaperAnalysis = PaperAnalysis(),
    @SerialName("updatedAt")
    val updatedAt: String = "",
)

/** `analysis.get` 结果：文献尚未分析时 `analysis` 为 null（内核不伪造记录）。 */
@Serializable
data class AnalysisResult(
    @SerialName("analysis")
    val analysis: StoredAnalysis? = null,
)

/** `analysis.list` 结果：newest first，`total` 是本课题已分析总数。 */
@Serializable
data class AnalysisListResult(
    @SerialName("schema")
    val schema: String = "",
    @SerialName("total")
    val total: Long = 0,
    @SerialName("records")
    val records: List<StoredAnalysis> = emptyList(),
)

/** 主题覆盖表的一行：按首个人工标签分组后的方向与设计计数。 */
@Serializable
data class CoverageRow(
    @SerialName("topic")
    val topic: String = "",
    @SerialName("total")
    val total: Long = 0,
    @SerialName("supports")
    val supports: Long = 0,
    @SerialName("mixed")
    val mixed: Long = 0,
    @SerialName("refutes")
    val refutes: Long = 0,
    @SerialName("unclear")
    val unclear: Long = 0,
    @SerialName("missingAnalysis")
    val missingAnalysis: Long = 0,
    @SerialName("designs")
    val designs: List<String> = emptyList(),
)

/** 覆盖缺口：thin | no_support | weak_design | missing_analysis | no_abstract。 */
@Serializable
data class CoverageGap(
    @SerialName("topic")
    val topic: String = "",
    @SerialName("kind")
    val kind: String = "",
    @SerialName("detail")
    val detail: String = "",
)

/** `analysis.coverage` 结果：计数、按主题分组的行、缺口与内核生成的 Markdown。 */
@Serializable
data class CoverageReport(
    @SerialName("schema")
    val schema: String = "",
    @SerialName("projectId")
    val projectId: String = "",
    @SerialName("totalPapers")
    val totalPapers: Long = 0,
    @SerialName("analyzed")
    val analyzed: Long = 0,
    @SerialName("missingAnalysis")
    val missingAnalysis: Long = 0,
    @SerialName("noAbstract")
    val noAbstract: Long = 0,
    @SerialName("rows")
    val rows: List<CoverageRow> = emptyList(),
    @SerialName("gaps")
    val gaps: List<CoverageGap> = emptyList(),
    @SerialName("markdown")
    val markdown: String = "",
    @SerialName("generatedAt")
    val generatedAt: String = "",
)

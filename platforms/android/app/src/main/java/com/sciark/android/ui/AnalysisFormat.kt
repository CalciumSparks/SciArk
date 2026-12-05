package com.sciark.android.ui

import com.sciark.android.data.CoverageReport
import com.sciark.android.data.CoverageRow
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlin.math.roundToInt

/**
 * M8：结构化分析与主题覆盖的中文展示。
 *
 * 枚举值只在展示层翻译；未知值原样返回，不猜语义。计数先夹到非负，
 * 置信度夹到 0..1 再取百分比，避免内核异常数据把界面撑坏。
 */

private fun safeCount(value: Long): Long = value.coerceAtLeast(0)

/** M8：研究设计（11 种枚举）。 */
fun analysisDesignLabel(design: String): String = when (design.trim().lowercase()) {
    "meta_analysis" -> "元分析"
    "systematic_review" -> "系统综述"
    "rct" -> "随机对照试验"
    "cohort" -> "队列研究"
    "case_control" -> "病例对照研究"
    "cross_sectional" -> "横断面研究"
    "experiment" -> "实验研究"
    "qualitative" -> "质性研究"
    "review" -> "综述"
    "theoretical" -> "理论研究"
    "unknown", "" -> "未识别"
    else -> design.trim()
}

/** M8：论文自身方向（supports / mixed / refutes / unclear）。 */
fun analysisStanceLabel(stance: String): String = when (stance.trim().lowercase()) {
    "supports" -> "支持"
    "mixed" -> "混合"
    "refutes" -> "否定"
    "unclear", "" -> "不明确"
    else -> stance.trim()
}

/** M8：证据等级（high / moderate / low / unknown）。 */
fun analysisEvidenceLabel(evidence: String): String = when (evidence.trim().lowercase()) {
    "high" -> "高"
    "moderate" -> "中"
    "low" -> "低"
    "unknown", "" -> "未知"
    else -> evidence.trim()
}

/** M8：可复现性（high / medium / low / unknown）。 */
fun analysisReplicabilityLabel(replicability: String): String =
    when (replicability.trim().lowercase()) {
        "high" -> "高"
        "medium" -> "中"
        "low" -> "低"
        "unknown", "" -> "未知"
        else -> replicability.trim()
    }

/** M8：标签轴（design / topic / direction / population / evidence）。 */
fun analysisAxisLabel(axis: String): String = when (axis.trim().lowercase()) {
    "design" -> "研究设计"
    "topic" -> "主题"
    "direction" -> "方向"
    "population" -> "人群"
    "evidence" -> "证据等级"
    "" -> "标签轴未知"
    else -> axis.trim()
}

/** M8：标签来源（rule / ai / manual）。 */
fun analysisSourceLabel(source: String): String = when (source.trim().lowercase()) {
    "rule" -> "规则引擎"
    "ai" -> "模型精修"
    "manual" -> "手工录入"
    "" -> "来源未知"
    else -> source.trim()
}

/** M8：分析引擎（rule / ai / manual）。 */
fun analysisEngineLabel(engine: String): String = when (engine.trim().lowercase()) {
    "rule" -> "规则引擎"
    "ai" -> "模型精修"
    "manual" -> "手工录入"
    "" -> "引擎未知"
    else -> engine.trim()
}

/** M8：覆盖缺口类型（thin / no_support / weak_design / missing_analysis / no_abstract）。 */
fun analysisGapKindLabel(kind: String): String = when (kind.trim().lowercase()) {
    "thin" -> "证据偏薄"
    "no_support" -> "缺少支持"
    "weak_design" -> "设计强度不足"
    "missing_analysis" -> "存在未分析文献"
    "no_abstract" -> "缺少摘要"
    "" -> "覆盖缺口"
    else -> kind.trim()
}

/** M8：置信度百分比；非有限值按 0 处理，超出 0..1 的值先夹取。 */
fun confidencePercent(confidence: Double): String {
    val safe = if (confidence.isNaN() || confidence.isInfinite()) 0.0 else confidence.coerceIn(0.0, 1.0)
    return "${(safe * 100).roundToInt()}%"
}

/** M8：详情卡里的置信度：`置信度 85%`。 */
fun analysisConfidenceLabel(confidence: Double): String = "置信度 ${confidencePercent(confidence)}"

/** M8：覆盖总览：`共 12 篇 · 已分析 5 · 未分析 7 · 无摘要 2`。 */
fun coverageCountsLabel(report: CoverageReport): String {
    val total = safeCount(report.totalPapers)
    val analyzed = safeCount(report.analyzed)
    val missing = safeCount(report.missingAnalysis).coerceAtMost(total)
    val noAbstract = safeCount(report.noAbstract)
    return "共 $total 篇 · 已分析 $analyzed · 未分析 $missing · 无摘要 $noAbstract"
}

/** M8：覆盖表一行摘要：`共 8 篇 · 支持 3 · 混合 1 · 否定 2 · 不明确 2 · 未分析 2`。 */
fun coverageRowMeta(row: CoverageRow): String {
    val total = safeCount(row.total)
    val supports = safeCount(row.supports)
    val mixed = safeCount(row.mixed)
    val refutes = safeCount(row.refutes)
    val unclear = safeCount(row.unclear)
    val missing = safeCount(row.missingAnalysis)
    return "共 $total 篇 · 支持 $supports · 混合 $mixed · 否定 $refutes · " +
        "不明确 $unclear · 未分析 $missing"
}

/** M8：覆盖表一行的研究设计列表；没有可识别设计时给出明确说明。 */
fun coverageRowDesigns(row: CoverageRow): String {
    val designs = row.designs
        .map { it.trim() }
        .filter { it.isNotEmpty() }
        .distinct()
        .map(::analysisDesignLabel)
    return if (designs.isEmpty()) "未识别研究设计" else designs.joinToString("、")
}

private val analysisTimeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** M8：分析更新时间；解析失败时退回截断的 ISO 文本，不伪造时间。 */
fun analysisTime(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(analysisTimeFormatter)
        ?: iso.take(16).replace('T', ' ')
}

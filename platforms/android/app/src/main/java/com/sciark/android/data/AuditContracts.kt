package com.sciark.android.data

import java.util.Locale
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Core 0.28（Phase 5）复核、出版准备与审计契约：复核报告导出与历史、统计一致性重算、
 * 完整性报告、图表溯源与配色无障碍检查、PDF 本地预检。
 *
 * Wire 字段与 Rust serde camelCase 输出一致；所有结果 DTO 带默认值并按宽松解析忽略未知字段。
 * 参数构造由 [AuditParams] 统一完成：可选字段为 null 或空白时省略。
 */

// ── 复核报告（review.report / review.reports / review.reportGet / review.reportDelete） ──

/** 一份复核报告（或历史列表项）的元数据；未保存（save=false）时 id 为空串。 */
@Serializable
data class ReviewReportMeta(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val draftTitle: String = "",
    val format: String = "",
    val label: String = "",
    val contentHash: String = "",
    val ruleVersion: String = "",
    val inputHash: String = "",
    val createdAt: String = "",
    val findings: Int = 0,
    val reviewed: Int = 0,
)

/** `review.report` 的响应：元数据 + 渲染后的报告正文（json / html / markdown）。 */
@Serializable
data class ReviewReportCreateResult(
    val report: ReviewReportMeta = ReviewReportMeta(),
    val content: String = "",
)

/** `review.reports` 的响应（newest first）。 */
@Serializable
data class ReviewReportListResult(
    val reports: List<ReviewReportMeta> = emptyList(),
)

/** `review.reportGet` 返回的历史快照：元数据 + 原始 payload（JsonElement，容忍缺失）。 */
@Serializable
data class ReviewReportSnapshot(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val draftTitle: String = "",
    val format: String = "",
    val label: String = "",
    val contentHash: String = "",
    val ruleVersion: String = "",
    val inputHash: String = "",
    val createdAt: String = "",
    val findings: Int = 0,
    val reviewed: Int = 0,
    val payload: JsonElement? = null,
)

/** `review.reportGet` 的响应包装 `{ report }`。 */
@Serializable
data class ReviewReportGetResult(
    val report: ReviewReportSnapshot = ReviewReportSnapshot(),
)

/** Map a saved report snapshot back onto the shared metadata shape for list/detail UI. */
fun ReviewReportSnapshot.toMeta(): ReviewReportMeta = ReviewReportMeta(
    id = id,
    projectId = projectId,
    draftId = draftId,
    draftTitle = draftTitle,
    format = format,
    label = label,
    contentHash = contentHash,
    ruleVersion = ruleVersion,
    inputHash = inputHash,
    createdAt = createdAt,
    findings = findings,
    reviewed = reviewed,
)

// ── 统计一致性重算（statcheck.run） ───────────────────────────────────────────

/** 统计线索的定位锚点；与 [ReviewAnchorDto] 形状一致。 */
@Serializable
data class StatcheckAnchorDto(
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val paragraphIndex: Int = -1,
    val snippet: String = "",
)

/** 一条统计线索；kind 取 grim/grimmer/p_value/arithmetic/percentage/group_sum/sample_size。 */
@Serializable
data class StatcheckItemDto(
    val id: String = "",
    val kind: String = "",
    /** compatible | incompatible | cannot_verify */
    val status: String = "cannot_verify",
    val claim: String = "",
    val detail: String = "",
    val inputs: List<String> = emptyList(),
    val anchor: StatcheckAnchorDto? = null,
)

@Serializable
data class StatcheckSummaryDto(
    val total: Int = 0,
    val compatible: Int = 0,
    val incompatible: Int = 0,
    val cannotVerify: Int = 0,
)

/** `statcheck.run` 的响应。 */
@Serializable
data class StatcheckRunResult(
    val schema: String = "sciark-statcheck@1",
    val projectId: String = "",
    val draftId: String = "",
    val generatedAt: String = "",
    val ruleVersion: String = "sciark-statcheck@1",
    val items: List<StatcheckItemDto> = emptyList(),
    val summary: StatcheckSummaryDto = StatcheckSummaryDto(),
)

// ── 完整性报告（integrity.report） ────────────────────────────────────────────

/** 完整性报告中的一条发现；level 取 warning / verified_finding。 */
@Serializable
data class IntegrityItemDto(
    val kind: String = "",
    val level: String = "warning",
    val title: String = "",
    val detail: String = "",
    val referenceId: String = "",
    val anchor: ReviewAnchorDto? = null,
)

@Serializable
data class IntegrityCountsDto(
    val warnings: Int = 0,
    val verifiedFindings: Int = 0,
)

@Serializable
data class IntegritySectionDto(
    val id: String = "",
    val title: String = "",
    val items: List<IntegrityItemDto> = emptyList(),
    val counts: IntegrityCountsDto = IntegrityCountsDto(),
)

@Serializable
data class IntegritySummaryDto(
    val warnings: Int = 0,
    val verifiedFindings: Int = 0,
    val high: Int = 0,
    val clarify: Int = 0,
    val note: Int = 0,
)

/** `integrity.report` 的响应；status 取 warning / verified。 */
@Serializable
data class IntegrityReportDto(
    val schema: String = "sciark-integrity@1",
    val projectId: String = "",
    val draftId: String = "",
    val generatedAt: String = "",
    val ruleVersion: String = "",
    val status: String = "warning",
    val sections: List<IntegritySectionDto> = emptyList(),
    val summary: IntegritySummaryDto = IntegritySummaryDto(),
)

// ── 配色无障碍检查（figure.colorCheck） ────────────────────────────────────────

@Serializable
data class ColorContrastEntry(
    val color: String = "",
    val ratio: Double = 0.0,
    /** AA | AA_large | fail */
    val level: String = "fail",
)

@Serializable
data class ColorPairwise(
    val first: String = "",
    val second: String = "",
    val ratio: Double = 0.0,
    val distinguishable: Boolean = false,
    val note: String = "",
)

@Serializable
data class ColorContrastSummary(
    val total: Int = 0,
    val aa: Int = 0,
    val aaLarge: Int = 0,
    val fail: Int = 0,
    val similarPairs: Int = 0,
)

/** 配色检查结果，也嵌入在 [FigureRecord.contrast]。 */
@Serializable
data class ColorContrastDto(
    val background: String = "",
    val colors: List<ColorContrastEntry> = emptyList(),
    val pairwise: List<ColorPairwise> = emptyList(),
    val cvdBoundary: String = "",
    val summary: ColorContrastSummary = ColorContrastSummary(),
)

/** `figure.colorCheck` 的响应。 */
@Serializable
data class ColorCheckResult(
    val schema: String = "sciark-colors@1",
    val background: String = "",
    val colors: List<ColorContrastEntry> = emptyList(),
    val pairwise: List<ColorPairwise> = emptyList(),
    val cvdBoundary: String = "",
    val summary: ColorContrastSummary = ColorContrastSummary(),
)

// ── 图表溯源（figure.save / figure.list / figure.get / figure.delete） ─────────

/** 一条图表溯源记录；kind 取 figure / table / chart。 */
@Serializable
data class FigureRecord(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val figureKey: String = "",
    val title: String = "",
    val kind: String = "figure",
    val sourceData: String = "",
    val evidenceCardIds: List<String> = emptyList(),
    val materialId: String = "",
    /** 生成参数（任意 JSON 对象）；旧数据或未设置时为 null。 */
    val parameters: JsonElement? = null,
    val colors: List<String> = emptyList(),
    val notes: String = "",
    val createdAt: String = "",
    val updatedAt: String = "",
    val contrast: ColorContrastDto = ColorContrastDto(),
)

/** `figure.save` / `figure.get` 的响应包装 `{ figure }`。 */
@Serializable
data class FigureSaveResult(
    val figure: FigureRecord = FigureRecord(),
)

/** `figure.list` 的响应。 */
@Serializable
data class FigureListResult(
    val schema: String = "sciark-figures@1",
    val projectId: String = "",
    val draftId: String = "",
    val figures: List<FigureRecord> = emptyList(),
)

// ── PDF 本地预检（papers.preflight） ─────────────────────────────────────────

/** 预检清单中的一项；status 取 pass / warn / fail。 */
@Serializable
data class PdfPreflightCheck(
    val id: String = "",
    val label: String = "",
    val status: String = "pass",
    val detail: String = "",
)

@Serializable
data class PdfPreflightMetadata(
    val title: String = "",
    val author: String = "",
    val subject: String = "",
    val creator: String = "",
    val producer: String = "",
)

/** `papers.preflight` 的响应；status 取 ok / warning / failed。 */
@Serializable
data class PdfPreflightResult(
    val schema: String = "sciark-pdf-preflight@1",
    val projectId: String = "",
    val paperId: String = "",
    val fileName: String = "",
    val bytes: Long = 0L,
    val pages: Long = 0L,
    val sha256: String = "",
    val status: String = "ok",
    val checks: List<PdfPreflightCheck> = emptyList(),
    val metadata: PdfPreflightMetadata = PdfPreflightMetadata(),
    val boundary: String = "",
)

/** `figure.save` 参数；可选字段由 [AuditParams.figureSaveParams] 省略空值。 */
@Serializable
data class FigureSaveParams(
    val projectId: String,
    val draftId: String? = null,
    val figureKey: String,
    val title: String? = null,
    val kind: String? = null,
    val sourceData: String? = null,
    val evidenceCardIds: List<String>? = null,
    val materialId: String? = null,
    val parameters: JsonElement? = null,
    val colors: List<String>? = null,
    val notes: String? = null,
)

/**
 * 0.28 参数构造器：必需字段 trim；可选字符串为 null/空白时省略；
 * 列表去掉空项与重复；limit 夹取到 1..[REPORTS_MAX_LIMIT]。
 */
object AuditParams {
    const val DEFAULT_REPORTS_LIMIT: Int = 20
    const val MAX_REPORTS_LIMIT: Int = 100

    private fun JsonObjectBuilder.putIfPresent(key: String, value: String?) {
        val trimmed = value?.trim()
        if (!trimmed.isNullOrEmpty()) put(key, trimmed)
    }

    /** `review.report` 参数；format 小写归一；label 空时省略；save 仅在 true 时发送。 */
    fun reviewReportParams(
        projectId: String,
        draftId: String? = null,
        format: String,
        label: String? = null,
        save: Boolean = true,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        put("format", format.trim().lowercase())
        putIfPresent("label", label)
        if (save) put("save", true)
    }

    fun reviewReportsParams(
        projectId: String,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        limit?.let { put("limit", it.coerceIn(1, MAX_REPORTS_LIMIT)) }
    }

    fun reviewReportIdParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    /** `statcheck.run` 参数；sectionKey 为空白时省略，blockIndex 仅非 null 且非负时发送。 */
    fun statcheckRunParams(
        projectId: String,
        draftId: String? = null,
        sectionKey: String? = null,
        blockIndex: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        putIfPresent("sectionKey", sectionKey)
        blockIndex?.takeIf { it >= 0 }?.let { put("blockIndex", it) }
    }

    /** `integrity.report` 参数。 */
    fun integrityReportParams(projectId: String, draftId: String? = null): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
    }

    /** `figure.colorCheck` 参数：颜色去空白/空项；背景为空时省略。 */
    fun colorCheckParams(colors: List<String>, background: String? = null): JsonObject = buildJsonObject {
        put(
            "colors",
            JsonArray(
                colors.map { it.trim() }
                    .filter { it.isNotEmpty() }
                    .distinct()
                    .map { JsonPrimitive(it) },
            ),
        )
        putIfPresent("background", background)
    }

    /** `figure.save` 参数；可选字段为空/空白时省略，parameters 只在非 null 且非 JsonNull 时发送。 */
    fun figureSaveParams(params: FigureSaveParams): JsonObject = buildJsonObject {
        put("projectId", params.projectId.trim())
        putIfPresent("draftId", params.draftId)
        put("figureKey", params.figureKey.trim())
        putIfPresent("title", params.title)
        putIfPresent("kind", params.kind)
        putIfPresent("sourceData", params.sourceData)
        val evidence = params.evidenceCardIds
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?.distinct()
            ?.takeIf { it.isNotEmpty() }
        evidence?.let { put("evidenceCardIds", JsonArray(it.map { id -> JsonPrimitive(id) })) }
        putIfPresent("materialId", params.materialId)
        val parameters = params.parameters
        if (parameters != null && parameters !is JsonNull) put("parameters", parameters)
        val colors = params.colors
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?.distinct()
            ?.takeIf { it.isNotEmpty() }
        colors?.let { put("colors", JsonArray(it.map { color -> JsonPrimitive(color) })) }
        putIfPresent("notes", params.notes)
    }

    /** `figure.list` 参数。 */
    fun figuresListParams(projectId: String, draftId: String? = null): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
    }

    /** `figure.get` / `figure.delete` 参数。 */
    fun figureIdParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    /** `papers.preflight` 参数。 */
    fun preflightParams(projectId: String, paperId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("paperId", paperId.trim())
    }
}

/**
 * 纯文本解析辅助：颜色/证据列表切分与段落序号解析，供 ViewModel 与单元测试共用（无 Android 依赖）。
 */
object AuditParsing {
    const val INVALID_BLOCK_INDEX_MESSAGE: String = "段落序号必须是非负整数"
    const val EMPTY_COLOR_INPUT_MESSAGE: String = "请输入至少一个 #rrggbb 十六进制颜色"
    const val EMPTY_FIGURE_KEY_MESSAGE: String = "图表键不能为空"

    private val separators = Regex("[,，;；\\s]+")

    /** 把逗号/中文逗号/分号/空白分隔的文本切分为去空、去重的 token 列表（保留顺序）。 */
    fun splitTokens(raw: String): List<String> =
        raw.split(separators)
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .distinct()

    /** 配色输入解析：去空去重；是否合法十六进制交由内核校验并如实反馈。 */
    fun parseColorTokens(raw: String): List<String> = splitTokens(raw)

    /** 证据卡 id 列表解析：去空去重。 */
    fun parseEvidenceIds(raw: String): List<String> = splitTokens(raw)

    /** 可选段落序号：空白 → (null, null)；非负整数 → (value, null)；其他 → (null, error)。 */
    fun parseBlockIndex(raw: String): Pair<Int?, String?> {
        val text = raw.trim()
        if (text.isEmpty()) return null to null
        val value = text.toIntOrNull()
        if (value == null || value < 0) return null to INVALID_BLOCK_INDEX_MESSAGE
        return value to null
    }

    /** 允许的复核报告导出格式。 */
    val reportFormats: Set<String> = setOf("json", "html", "markdown")

    fun isReportFormat(format: String): Boolean = format.trim().lowercase() in reportFormats
}

/** Pure display/format helpers for the 0.28 review audit UI (no Android dependencies). */
object AuditLabels {
    const val UNSUPPORTED_CORE_MESSAGE: String = "当前内核版本不支持复核审计扩展（需要 0.28.0）"
    const val REPORT_UNSUPPORTED_MESSAGE: String = "当前内核版本不支持复核报告导出（需要 0.28.0）"
    const val REPORT_EXPORT_BOUNDARY: String =
        "报告包含复核时间、输入哈希、规则版本与人工处置；仅为本地线索，不是同行评审或学术不端判定。"
    const val STATCHECK_BOUNDARY: String =
        "统计重算基于文稿中可提取的数字与样本量，仅提示可复核的线索；无法核验不等于错误，也不能证明或否定任何结论。"
    const val INTEGRITY_BOUNDARY: String =
        "完整性报告是本机规则汇总，不替代同行评审、学术不端判定或出版方检查。"
    const val COLOR_BOUNDARY: String =
        "配色对比度按 WCAG 近似计算；色觉辅助边界仅为近似提示，不替代专业无障碍测试或出版方规范。"
    const val FIGURE_BOUNDARY: String =
        "图表溯源只记录本机来源数据、证据卡、材料与配色检查，不自动上传文稿或数据。"
    const val PREFLIGHT_BOUNDARY: String =
        "PDF 预检只在本机读取已保存的 PDF 副本，不替代期刊或出版方的排版、字体嵌入与最终检查。"

    // ── 复核报告 ────────────────────────────────────────────────────────────────

    fun reportFormatLabel(format: String): String = when (format.trim().lowercase()) {
        "json" -> "JSON"
        "html" -> "HTML"
        "markdown" -> "Markdown"
        else -> format.trim().ifEmpty { "未知格式" }
    }

    fun shortHash(hash: String, take: Int = 12): String {
        val text = hash.trim()
        if (text.isEmpty()) return "—"
        return text.take(take.coerceAtLeast(1))
    }

    fun reportMetaLine(meta: ReviewReportMeta): String {
        val parts = mutableListOf<String>()
        parts += reportFormatLabel(meta.format)
        parts += "复核 ${meta.reviewed} / ${meta.findings} 条问题"
        if (meta.contentHash.isNotBlank()) parts += "哈希 ${shortHash(meta.contentHash)}"
        if (meta.ruleVersion.isNotBlank()) parts += "规则 ${meta.ruleVersion}"
        return parts.joinToString(" · ")
    }

    fun reportSavedNotice(meta: ReviewReportMeta): String {
        val id = meta.id.trim().ifEmpty { "—" }
        return "已保存复核报告 #$id（${reportFormatLabel(meta.format)}，哈希 ${shortHash(meta.contentHash)}）"
    }

    fun reportDialogTitle(format: String): String =
        "复核 ${reportFormatLabel(format).uppercase(Locale.US)} 报告"

    fun reportCopyLabel(format: String): String = when (format.trim().lowercase()) {
        "html" -> "复制 HTML"
        "markdown" -> "复制 Markdown"
        else -> "复制 JSON"
    }

    /** Pretty-print a report payload JsonElement; null payload returns an empty string. */
    fun prettyJson(payload: JsonElement?): String {
        if (payload == null || payload is JsonNull) return ""
        return runCatching { prettyJsonEncoder.encodeToString(JsonElement.serializer(), payload) }
            .getOrDefault("")
    }

    // ── 统计一致性重算 ──────────────────────────────────────────────────────────

    fun statStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "compatible" -> "相容"
        "incompatible" -> "不相容"
        "cannot_verify" -> "无法核验"
        else -> status.trim().ifEmpty { "未知状态" }
    }

    fun statKindLabel(kind: String): String = when (kind.trim().lowercase()) {
        "grim" -> "GRIM 均值粒度"
        "grimmer" -> "GRIMMER 标准差粒度"
        "p_value" -> "p 值写法"
        "arithmetic" -> "表格/算式算术"
        "percentage" -> "百分比重算"
        "group_sum" -> "分组样本量求和"
        "sample_size" -> "样本量一致性"
        else -> kind.trim().ifEmpty { "统计线索" }
    }

    fun statSummaryText(result: StatcheckRunResult): String {
        val s = result.summary
        return "共 ${s.total.coerceAtLeast(0)} 条线索 · 相容 ${s.compatible.coerceAtLeast(0)}" +
            " · 不相容 ${s.incompatible.coerceAtLeast(0)} · 无法核验 ${s.cannotVerify.coerceAtLeast(0)}"
    }

    fun statAnchorLabel(anchor: StatcheckAnchorDto?): String {
        if (anchor == null) return "文稿级"
        val section = anchor.sectionTitle.trim().ifBlank { anchor.sectionKey.trim() }
        return if (anchor.paragraphIndex >= 0) {
            val where = "第 ${anchor.paragraphIndex + 1} 段"
            if (section.isEmpty()) where else "$section · $where"
        } else {
            section.ifEmpty { "文稿级" }
        }
    }

    fun statItemLine(item: StatcheckItemDto): String {
        val inputs = if (item.inputs.isEmpty()) "" else "（${item.inputs.joinToString("、")}）"
        return "· [${statStatusLabel(item.status)}] ${statKindLabel(item.kind)}：${item.claim.trim()}$inputs" +
            if (item.detail.isNotBlank()) " — ${item.detail.trim()}" else ""
    }

    /** 可复制的纯文本重算摘要。 */
    fun statcheckDigest(result: StatcheckRunResult): String = buildString {
        append("统计一致性重算摘要（${result.schema}）\n")
        append(statSummaryText(result))
        if (result.generatedAt.isNotBlank()) append("\n生成时间 ${result.generatedAt}")
        if (result.ruleVersion.isNotBlank()) append(" · 规则 ${result.ruleVersion}")
        if (result.items.isEmpty()) {
            append("\n\n未发现可重算的统计线索。")
        } else {
            result.items.forEach { item ->
                append("\n")
                append(statItemLine(item))
                append(" [${statAnchorLabel(item.anchor)}]")
            }
        }
        append("\n\n$STATCHECK_BOUNDARY")
    }

    // ── 完整性报告 ──────────────────────────────────────────────────────────────

    fun integrityStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "warning" -> "有警告"
        "verified" -> "已核验"
        else -> status.trim().ifEmpty { "未知状态" }
    }

    fun integrityLevelLabel(level: String): String = when (level.trim().lowercase()) {
        "warning" -> "警告"
        "verified_finding" -> "已核验发现"
        else -> level.trim().ifEmpty { "提示" }
    }

    /** True for kinds that should read as an error/stale warning (Rust tone) rather than a gold notice. */
    fun integrityKindIsSevere(kind: String): Boolean {
        val k = kind.trim().lowercase()
        return k.contains("stale") || k.contains("error") || k.contains("missing") || k.contains("gap")
    }

    fun integrityBannerText(report: IntegrityReportDto): String {
        val s = report.summary
        return if (report.status.trim().lowercase() == "verified") {
            "已核验：没有待处理警告"
        } else {
            "有 ${s.warnings.coerceAtLeast(0)} 项警告 · ${s.verifiedFindings.coerceAtLeast(0)} 项已核验发现"
        }
    }

    fun integrityCountsLine(counts: IntegrityCountsDto): String =
        "警告 ${counts.warnings.coerceAtLeast(0)} · 已核验发现 ${counts.verifiedFindings.coerceAtLeast(0)}"

    fun integritySummaryText(report: IntegrityReportDto): String {
        val s = report.summary
        return "警告 ${s.warnings.coerceAtLeast(0)} · 已核验发现 ${s.verifiedFindings.coerceAtLeast(0)}" +
            " · 高优先 ${s.high.coerceAtLeast(0)} · 建议澄清 ${s.clarify.coerceAtLeast(0)} · 细节备忘 ${s.note.coerceAtLeast(0)}"
    }

    fun integrityAnchorLabel(anchor: ReviewAnchorDto?): String {
        if (anchor == null) return ""
        val section = anchor.sectionTitle.trim().ifBlank { anchor.sectionKey.trim() }
        return if (anchor.paragraphIndex >= 0) {
            val where = "第 ${anchor.paragraphIndex + 1} 段"
            if (section.isEmpty()) where else "$section · $where"
        } else {
            section
        }
    }

    fun integrityItemLine(item: IntegrityItemDto): String {
        val ref = if (item.referenceId.isNotBlank()) " [${shortHash(item.referenceId, 8)}]" else ""
        val anchor = integrityAnchorLabel(item.anchor).let { if (it.isEmpty()) "" else " @ $it" }
        val detail = if (item.detail.isNotBlank()) " — ${item.detail.trim()}" else ""
        return "· [${integrityLevelLabel(item.level)}] ${item.title.trim().ifEmpty { item.kind.trim() }}$ref$anchor$detail"
    }

    /** 可复制的纯文本完整性摘要。 */
    fun integrityDigest(report: IntegrityReportDto): String = buildString {
        append("完整性报告摘要（${report.schema}）\n")
        append(integrityBannerText(report))
        append("\n")
        append(integritySummaryText(report))
        if (report.ruleVersion.isNotBlank()) append("\n规则 ${report.ruleVersion}")
        if (report.generatedAt.isNotBlank()) append(" · 生成时间 ${report.generatedAt}")
        if (report.sections.isEmpty()) {
            append("\n\n没有可汇总的分节。")
        } else {
            report.sections.forEach { section ->
                append("\n\n")
                append(section.title.trim().ifEmpty { section.id.ifEmpty { "未命名分节" } })
                append("（${integrityCountsLine(section.counts)}）")
                if (section.items.isEmpty()) {
                    append("\n无发现问题")
                } else {
                    section.items.forEach { item ->
                        append("\n")
                        append(integrityItemLine(item))
                    }
                }
            }
        }
        append("\n\n$INTEGRITY_BOUNDARY")
    }

    // ── 配色无障碍 ──────────────────────────────────────────────────────────────

    fun contrastLevelLabel(level: String): String = when (level.trim().lowercase()) {
        "aa" -> "AA 通过"
        "aa_large" -> "AA 大字通过"
        "fail" -> "未达标"
        else -> level.trim().ifEmpty { "未评级" }
    }

    fun colorRatioText(ratio: Double): String = String.format(Locale.US, "%.2f:1", ratio)

    fun colorSummaryText(summary: ColorContrastSummary): String =
        "共 ${summary.total.coerceAtLeast(0)} 色 · AA ${summary.aa.coerceAtLeast(0)}" +
            " · AA 大字 ${summary.aaLarge.coerceAtLeast(0)} · 未达标 ${summary.fail.coerceAtLeast(0)}" +
            " · 相近配色对 ${summary.similarPairs.coerceAtLeast(0)}"

    fun pairwiseText(pair: ColorPairwise): String {
        val note = pair.note.trim().let { if (it.isEmpty()) "" else " · $it" }
        val verdict = if (pair.distinguishable) "可区分" else "相近"
        return "${pair.first} → ${pair.second} · ${colorRatioText(pair.ratio)} · $verdict$note"
    }

    fun colorEntryLine(entry: ColorContrastEntry): String =
        "${entry.color.ifBlank { "—" }} · ${colorRatioText(entry.ratio)} · ${contrastLevelLabel(entry.level)}"

    // ── 图表溯源 ────────────────────────────────────────────────────────────────

    fun figureKindLabel(kind: String): String = when (kind.trim().lowercase()) {
        "figure" -> "图"
        "table" -> "表"
        "chart" -> "图表"
        else -> kind.trim().ifEmpty { "图" }
    }

    val figureKinds: List<String> = listOf("figure", "table", "chart")

    fun figureContrastSummaryText(contrast: ColorContrastDto): String {
        val s = contrast.summary
        val background = contrast.background.trim().let { if (it.isEmpty()) "" else "背景 $it · " }
        return "${background}AA ${s.aa.coerceAtLeast(0)} · AA 大字 ${s.aaLarge.coerceAtLeast(0)}" +
            " · 未达标 ${s.fail.coerceAtLeast(0)} · 相近配色对 ${s.similarPairs.coerceAtLeast(0)}"
    }

    fun figureRecordJson(figure: FigureRecord): String =
        runCatching { prettyJsonEncoder.encodeToString(FigureRecord.serializer(), figure) }
            .getOrDefault("{}")

    fun figureSummaryText(figure: FigureRecord): String {
        val title = figure.title.trim()
        val key = figure.figureKey.trim().ifEmpty { "未命名键" }
        return if (title.isEmpty()) key else "$key · $title"
    }

    // ── PDF 预检 ────────────────────────────────────────────────────────────────

    fun preflightStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "ok" -> "通过"
        "warning" -> "需注意"
        "failed" -> "失败"
        else -> status.trim().ifEmpty { "未知" }
    }

    fun preflightCheckStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "pass" -> "通过"
        "warn" -> "注意"
        "fail" -> "失败"
        else -> status.trim().ifEmpty { "未知" }
    }

    fun formatBytes(bytes: Long): String {
        val value = bytes.coerceAtLeast(0L)
        return when {
            value < 1024L -> "$value B"
            value < 1024L * 1024L -> String.format(Locale.US, "%.1f KB", value / 1024.0)
            else -> String.format(Locale.US, "%.1f MB", value / (1024.0 * 1024.0))
        }
    }

    fun preflightSummaryText(result: PdfPreflightResult): String {
        val meta = mutableListOf<String>()
        meta += preflightStatusLabel(result.status)
        meta += "${result.pages.coerceAtLeast(0)} 页"
        meta += formatBytes(result.bytes)
        val pass = result.checks.count { it.status.trim().lowercase() == "pass" }
        meta += "检查通过 $pass/${result.checks.size}"
        return meta.joinToString(" · ")
    }

    fun preflightMetadataLines(metadata: PdfPreflightMetadata): List<String> {
        val lines = mutableListOf<String>()
        if (metadata.title.isNotBlank()) lines += "标题：${metadata.title.trim()}"
        if (metadata.author.isNotBlank()) lines += "作者：${metadata.author.trim()}"
        if (metadata.subject.isNotBlank()) lines += "主题：${metadata.subject.trim()}"
        if (metadata.creator.isNotBlank()) lines += "创建工具：${metadata.creator.trim()}"
        if (metadata.producer.isNotBlank()) lines += "生成器：${metadata.producer.trim()}"
        return lines
    }

    // ── 内核不支持提示 ──────────────────────────────────────────────────────────

    /** Handle a missing RPC on an older core honestly; returns null for other failures. */
    fun unsupportedMessage(failure: Throwable): String? {
        val code = (failure as? CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" -> UNSUPPORTED_CORE_MESSAGE
            else -> null
        }
    }

    /** Specific hint for the report export/history section, mentioning 0.28.0. */
    fun reportUnsupportedMessage(failure: Throwable): String? {
        val code = (failure as? CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" -> REPORT_UNSUPPORTED_MESSAGE
            else -> null
        }
    }

    private val prettyJsonEncoder = Json { prettyPrint = true }
}

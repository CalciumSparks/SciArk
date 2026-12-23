package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Core 0.26（Phase 3）综合工作台契约：证据矩阵与冲突提示、证据图谱、确定性重算、
 * 研究工作台（研究地图生成/快照/列表/查看/删除/差异）。
 *
 * Wire 字段与 Rust serde camelCase 输出一致；所有结果 DTO 给默认值并按宽松解析
 * 忽略未知字段。差异条目与 diff 摘要中的不确定结构用 [JsonElement] 容忍，
 * 参数构造由 [SynthesisParams] 统一完成：可选字段为空或空白时省略。
 */

// ── 证据矩阵与冲突提示（synthesis.matrix） ─────────────────────────────────────

@Serializable
data class SynthesisSummaryDto(
    val claims: Int = 0,
    val accepted: Int = 0,
    val proposed: Int = 0,
    val rejected: Int = 0,
    val stale: Int = 0,
    val evidenceCards: Int = 0,
    val activeEvidence: Int = 0,
    val staleEvidence: Int = 0,
    val papers: Int = 0,
    val conflicts: Int = 0,
)

@Serializable
data class MatrixEvidenceDto(
    val cardId: String? = null,
    val passageId: String = "",
    val passageText: String = "",
    val passageHash: String? = null,
    val quote: String? = null,
    val quoteHash: String? = null,
    val evidenceStatus: String? = null,
    val sourceType: String? = null,
    val sourceId: String? = null,
    val locator: JsonElement? = null,
    val paperId: String = "",
    val paperTitle: String = "",
    val paperAuthors: List<String> = emptyList(),
    val paperYear: Int? = null,
    val citationKey: String = "",
    val page: Int? = null,
    val linkedNoteIds: List<String> = emptyList(),
)

@Serializable
data class ClaimRowDto(
    val id: String = "",
    val claimText: String = "",
    val claimHash: String = "",
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val blockIndex: Int = 0,
    val relation: String = "mention",
    val confidence: Double = 0.0,
    val status: String = "proposed",
    val anchorInRange: Boolean = true,
    val evidenceCardId: String? = null,
    val passageId: String = "",
    val evidence: MatrixEvidenceDto? = null,
    /** ok | evidence_missing | anchor_out_of_range | claim_stale */
    val sourceStatus: String = "",
)

@Serializable
data class ConflictSourceDto(
    val claimId: String = "",
    val passageId: String = "",
    val evidenceCardId: String? = null,
    val relation: String = "",
    val status: String = "",
    val paperId: String = "",
    val paperTitle: String = "",
    val quote: String = "",
)

@Serializable
data class ConflictDto(
    val id: String = "",
    val kind: String = "",
    val claimText: String = "",
    val sectionKey: String = "",
    val blockIndex: Int = 0,
    val summary: String = "",
    val alternative: String = "",
    val question: String = "",
    val supports: List<ConflictSourceDto> = emptyList(),
    val contradicts: List<ConflictSourceDto> = emptyList(),
    val needsMaterial: List<String> = emptyList(),
)

@Serializable
data class SynthesisMatrixDto(
    val schema: String = "sciark-synthesis@1",
    val projectId: String = "",
    val draftId: String = "",
    val draftTitle: String = "",
    val generatedAt: String = "",
    val revision: Int = 0,
    val summary: SynthesisSummaryDto = SynthesisSummaryDto(),
    val rows: List<ClaimRowDto> = emptyList(),
    val conflicts: List<ConflictDto> = emptyList(),
    val evidence: List<MatrixEvidenceDto> = emptyList(),
)

// ── 证据图谱（synthesis.graph）与冲突列表（synthesis.conflicts） ───────────────

@Serializable
data class GraphNodeDto(
    val id: String = "",
    val type: String = "",
    val label: String = "",
    val paperId: String = "",
    val sectionKey: String = "",
    val blockIndex: Int? = null,
    val status: String = "",
    val meta: JsonElement? = null,
)

@Serializable
data class GraphEdgeDto(
    val id: String = "",
    val from: String = "",
    val to: String = "",
    val kind: String = "",
    val label: String = "",
)

@Serializable
data class GraphSummaryDto(
    val nodes: Int = 0,
    val edges: Int = 0,
    val claims: Int = 0,
    val evidence: Int = 0,
    val papers: Int = 0,
    val conflicts: Int = 0,
)

@Serializable
data class SynthesisGraphDto(
    val schema: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val generatedAt: String = "",
    val nodes: List<GraphNodeDto> = emptyList(),
    val edges: List<GraphEdgeDto> = emptyList(),
    val summary: GraphSummaryDto = GraphSummaryDto(),
)

@Serializable
data class ConflictSummaryDto(
    val conflicts: Int = 0,
)

@Serializable
data class SynthesisConflictsDto(
    val schema: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val generatedAt: String = "",
    val conflicts: List<ConflictDto> = emptyList(),
    val summary: ConflictSummaryDto = ConflictSummaryDto(),
)

// ── 确定性重算（synthesis.recompute） ──────────────────────────────────────────

@Serializable
data class RecomputeSourceDto(
    val passageId: String? = null,
    val evidenceCardId: String? = null,
    val paperTitle: String? = null,
)

@Serializable
data class RecomputeAnchorDto(
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val paragraphIndex: Int = -1,
    val snippet: String = "",
)

@Serializable
data class RecomputeItemDto(
    val id: String = "",
    /** arithmetic | percentage | sample_size | number | citation_p | citation_key */
    val kind: String = "",
    /** match | mismatch | cannot_verify */
    val verdict: String = "cannot_verify",
    val claim: String = "",
    val detail: String = "",
    val inputs: List<String> = emptyList(),
    val source: RecomputeSourceDto = RecomputeSourceDto(),
    val anchor: RecomputeAnchorDto = RecomputeAnchorDto(),
)

@Serializable
data class RecomputeSummaryDto(
    val total: Int = 0,
    val match: Int = 0,
    val mismatch: Int = 0,
    val cannotVerify: Int = 0,
)

@Serializable
data class RecomputeFiltersDto(
    val sectionKey: String? = null,
    val blockIndex: Int? = null,
)

@Serializable
data class RecomputeResultDto(
    val schema: String = "sciark-recompute@1",
    val projectId: String = "",
    val draftId: String = "",
    val generatedAt: String = "",
    val items: List<RecomputeItemDto> = emptyList(),
    val summary: RecomputeSummaryDto = RecomputeSummaryDto(),
    val filters: RecomputeFiltersDto = RecomputeFiltersDto(),
)

// ── 研究工作台：研究地图（researchmap.*） ─────────────────────────────────────

@Serializable
data class MapStancesDto(
    val supports: Int = 0,
    val mixed: Int = 0,
    val refutes: Int = 0,
    val unclear: Int = 0,
)

@Serializable
data class MapTopicPaperDto(
    val paperId: String = "",
    val title: String = "",
    val year: Int? = null,
    val stance: String = "",
    val design: String = "",
)

@Serializable
data class MapTopicDto(
    val topic: String = "",
    val paperCount: Int = 0,
    val analyzed: Int = 0,
    val missingAnalysis: Int = 0,
    val stances: MapStancesDto = MapStancesDto(),
    val designs: List<String> = emptyList(),
    val methods: List<String> = emptyList(),
    val populations: List<String> = emptyList(),
    val evidenceCount: Int = 0,
    val activeEvidence: Int = 0,
    val claimCount: Int = 0,
    val papers: List<MapTopicPaperDto> = emptyList(),
)

@Serializable
data class MapCountDto(
    val name: String = "",
    val count: Int = 0,
    val paperIds: List<String> = emptyList(),
)

@Serializable
data class MapGapDto(
    val topic: String = "",
    val kind: String = "",
    val detail: String = "",
)

@Serializable
data class MapCountsDto(
    val papers: Int = 0,
    val analyzed: Int = 0,
    val missingAnalysis: Int = 0,
    val evidence: Int = 0,
    val activeEvidence: Int = 0,
    val staleEvidence: Int = 0,
    val claims: Int = 0,
    val acceptedClaims: Int = 0,
    val pendingClaims: Int = 0,
    val materials: Int = 0,
    val notes: Int = 0,
    val glossaryTerms: Int = 0,
)

@Serializable
data class ResearchMapDto(
    val schema: String = "sciark-researchmap@1",
    val projectId: String = "",
    val label: String = "",
    val draftId: String = "",
    val revision: Int = 0,
    val generatedAt: String = "",
    val topics: List<MapTopicDto> = emptyList(),
    val methods: List<MapCountDto> = emptyList(),
    val populations: List<MapCountDto> = emptyList(),
    val controversies: List<ConflictDto> = emptyList(),
    val gaps: List<MapGapDto> = emptyList(),
    val evidenceGaps: List<MapGapDto> = emptyList(),
    val counts: MapCountsDto = MapCountsDto(),
)

/** `researchmap.generate` 的响应包装 `{ map }`。 */
@Serializable
data class ResearchMapResult(
    val map: ResearchMapDto = ResearchMapDto(),
)

/** `researchmap.save` 的响应 `{ snapshot }`。 */
@Serializable
data class ResearchMapSaveResult(
    val snapshot: ResearchMapMeta = ResearchMapMeta(),
)

@Serializable
data class ResearchMapMeta(
    val id: String = "",
    val projectId: String = "",
    val label: String = "",
    val draftId: String = "",
    val revision: Int = 0,
    val contentHash: String = "",
    val createdAt: String = "",
    val counts: MapCountsDto = MapCountsDto(),
)

@Serializable
data class ResearchMapListResult(
    val snapshots: List<ResearchMapMeta> = emptyList(),
)

/** `researchmap.get` 返回的快照：元数据 + 完整研究地图 payload。 */
@Serializable
data class ResearchMapSnapshot(
    val id: String = "",
    val projectId: String = "",
    val label: String = "",
    val draftId: String = "",
    val revision: Int = 0,
    val contentHash: String = "",
    val createdAt: String = "",
    val counts: MapCountsDto = MapCountsDto(),
    val payload: ResearchMapDto = ResearchMapDto(),
)

@Serializable
data class ResearchMapGetResult(
    val snapshot: ResearchMapSnapshot = ResearchMapSnapshot(),
)

// ── 研究地图快照差异（researchmap.diff） ──────────────────────────────────────

@Serializable
data class ResearchMapDiffFieldDto(
    val name: String = "",
    val before: JsonElement? = null,
    val after: JsonElement? = null,
)

@Serializable
data class ResearchMapTopicChangeDto(
    val topic: String = "",
    /** added | removed | changed */
    val change: String = "",
    val fields: List<ResearchMapDiffFieldDto> = emptyList(),
)

@Serializable
data class ResearchMapDiffCountDto(
    val name: String = "",
    val before: JsonElement? = null,
    val after: JsonElement? = null,
)

@Serializable
data class ResearchMapDiffDto(
    val schema: String = "sciark-researchmap-diff@1",
    val from: ResearchMapMeta = ResearchMapMeta(),
    val to: ResearchMapMeta = ResearchMapMeta(),
    val sameContent: Boolean = false,
    val topicsAdded: List<String> = emptyList(),
    val topicsRemoved: List<String> = emptyList(),
    val topicChanges: List<ResearchMapTopicChangeDto> = emptyList(),
    val methodsAdded: List<String> = emptyList(),
    val methodsRemoved: List<String> = emptyList(),
    val gapsAdded: List<MapGapDto> = emptyList(),
    val gapsRemoved: List<MapGapDto> = emptyList(),
    val controversiesAdded: List<ConflictDto> = emptyList(),
    val controversiesRemoved: List<ConflictDto> = emptyList(),
    val counts: List<ResearchMapDiffCountDto> = emptyList(),
    /** 核心生成的一句话摘要或摘要对象；用 JsonElement 容忍两种形状。 */
    val summary: JsonElement? = null,
)

/**
 * 0.26 参数构造器：必需字段做 trim；可选字符串为 null 或空白时省略；
 * blockIndex 仅在非 null 时发送；limit 夹取到 1..[MAX_MAPS_LIMIT]。
 */
object SynthesisParams {
    const val DEFAULT_MAPS_LIMIT: Int = 50
    const val MAX_MAPS_LIMIT: Int = 200

    private fun JsonObjectBuilder.putIfPresent(key: String, value: String?) {
        val trimmed = value?.trim()
        if (!trimmed.isNullOrEmpty()) put(key, trimmed)
    }

    fun matrixParams(projectId: String, draftId: String? = null): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
    }

    fun graphParams(projectId: String, draftId: String? = null): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
    }

    fun conflictsParams(projectId: String, draftId: String? = null): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
    }

    fun recomputeParams(
        projectId: String,
        draftId: String? = null,
        sectionKey: String? = null,
        blockIndex: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        putIfPresent("sectionKey", sectionKey)
        blockIndex?.let { put("blockIndex", it) }
    }

    fun researchMapGenerateParams(
        projectId: String,
        label: String? = null,
        draftId: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("label", label)
        putIfPresent("draftId", draftId)
    }

    fun researchMapSaveParams(
        projectId: String,
        label: String? = null,
        draftId: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("label", label)
        putIfPresent("draftId", draftId)
    }

    fun researchMapListParams(projectId: String, limit: Int? = null): JsonObject =
        buildJsonObject {
            put("projectId", projectId.trim())
            limit?.let { put("limit", it.coerceIn(1, MAX_MAPS_LIMIT)) }
        }

    fun researchMapGetParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    fun researchMapDeleteParams(projectId: String, id: String): JsonObject =
        researchMapGetParams(projectId, id)

    fun researchMapDiffParams(projectId: String, fromId: String, toId: String): JsonObject =
        buildJsonObject {
            put("projectId", projectId.trim())
            put("fromId", fromId.trim())
            put("toId", toId.trim())
        }
}

/** Pure display/format helpers for the 0.26 synthesis workbench UI (no Android dependencies). */
object SynthesisLabels {
    const val UNSUPPORTED_CORE_MESSAGE: String = "当前内核版本不支持综合工作台（需要 0.26.0）"

    // ── 基础标签 ────────────────────────────────────────────────────────────────

    fun relationLabel(relation: String): String = when (relation) {
        "support", "supports" -> "支持"
        "contradict", "contradicts" -> "矛盾"
        "mixed" -> "混合"
        "refutes" -> "反驳"
        "mention", "mentions", "" -> "提及"
        else -> relation
    }

    fun claimStatusLabel(status: String): String = when (status) {
        "accepted" -> "已接受"
        "rejected" -> "已拒绝"
        "stale" -> "已过期"
        "proposed" -> "待确认"
        else -> status.ifBlank { "未知" }
    }

    fun sourceStatusLabel(status: String): String = when (status) {
        "ok" -> "正常"
        "evidence_missing" -> "证据缺失"
        "anchor_out_of_range" -> "锚点超界"
        "claim_stale" -> "连接过期"
        else -> status
    }

    fun evidenceStatusLabel(status: String): String = when (status) {
        "active" -> "有效"
        "stale" -> "待复核"
        else -> status
    }

    fun verdictLabel(verdict: String): String = when (verdict) {
        "match" -> "吻合"
        "mismatch" -> "不一致"
        "cannot_verify" -> "无法核验"
        else -> verdict.ifBlank { "无法核验" }
    }

    fun recomputeKindLabel(kind: String): String = when (kind) {
        "arithmetic" -> "算式算术"
        "percentage" -> "百分比"
        "sample_size" -> "样本量"
        "number" -> "数值"
        "citation_p" -> "引用编号"
        "citation_key" -> "引用键"
        else -> kind
    }

    fun conflictKindLabel(kind: String): String = when (kind) {
        "relation_conflict" -> "证据方向冲突"
        "" -> "证据方向冲突"
        else -> kind
    }

    fun graphNodeTypeLabel(type: String): String = when (type) {
        "claim", "claims" -> "断言"
        "evidence", "evidence_card" -> "证据卡"
        "card" -> "证据卡"
        "passage" -> "段落"
        "paper" -> "文献"
        "conflict" -> "冲突"
        "section" -> "章节"
        "draft" -> "文稿"
        "topic" -> "主题"
        else -> type.ifBlank { "节点" }
    }

    fun graphEdgeKindLabel(kind: String): String = when (kind) {
        "support", "supports" -> "支持"
        "contradict", "contradicts" -> "矛盾"
        "mention", "mentions" -> "提及"
        "cites", "cites_claim" -> "引用"
        "linked" -> "关联"
        "conflict" -> "冲突"
        "builds_on" -> "承接"
        "" -> "关联"
        else -> kind
    }

    fun stanceLabel(stance: String): String = when (stance) {
        "supports" -> "支持"
        "mixed" -> "混合"
        "refutes" -> "反驳"
        "unclear" -> "不明确"
        else -> stance.ifBlank { "未明确" }
    }

    fun gapKindLabel(kind: String): String = when (kind) {
        "missing_analysis" -> "缺少分析"
        "no_analysis" -> "缺少分析"
        "evidence_gap" -> "证据缺口"
        "no_evidence" -> "缺少证据"
        "no_claim" -> "缺少断言"
        "no_paper" -> "缺少文献"
        "gap" -> "缺口"
        else -> kind.ifBlank { "缺口" }
    }

    fun topicChangeLabel(change: String): String = when (change) {
        "added" -> "新增"
        "removed" -> "移除"
        "changed", "modified" -> "变更"
        else -> change.ifBlank { "变更" }
    }

    /** Chinese labels for counts and topic diff field names; unknown names pass through. */
    fun diffFieldLabel(name: String): String = when (name) {
        "papers" -> "文献"
        "analyzed" -> "已分析"
        "missingAnalysis" -> "待分析"
        "evidence" -> "证据卡"
        "activeEvidence" -> "有效证据"
        "staleEvidence" -> "待复核证据"
        "claims" -> "断言"
        "acceptedClaims" -> "已接受断言"
        "pendingClaims" -> "待确认断言"
        "materials" -> "材料"
        "notes" -> "笔记"
        "glossaryTerms" -> "术语"
        "paperCount" -> "文献"
        "stances" -> "立场分布"
        "designs" -> "研究设计"
        "methods" -> "方法"
        "populations" -> "人群/样本"
        "evidenceCount" -> "证据数"
        "claimCount" -> "断言数"
        "revision" -> "修订"
        "label" -> "名称"
        "topics" -> "主题"
        "controversies" -> "争议"
        "gaps" -> "缺口"
        "evidenceGaps" -> "证据缺口"
        else -> name
    }

    fun shortHash(hash: String, length: Int = 8): String =
        hash.trim().take(length).ifEmpty { "—" }

    fun snapshotTitle(meta: ResearchMapMeta): String =
        meta.label.ifBlank { "未命名快照" }

    fun snapshotChipLabel(meta: ResearchMapMeta, index: Int): String =
        "#${index + 1} ${meta.label.ifBlank { "未命名" }} · r${meta.revision}"

    private val prettyJson = kotlinx.serialization.json.Json { prettyPrint = true }

    /** Pretty-printed JSON of a research map payload for the "复制地图 JSON" action. */
    fun mapJson(map: ResearchMapDto): String =
        prettyJson.encodeToString(ResearchMapDto.serializer(), map)

    // ── JsonElement 差异值格式化 ────────────────────────────────────────────────

    /** Render a diff before/after value: strings/numbers as text, null/missing as "—". */
    fun primitiveText(value: JsonElement?): String {
        if (value == null || value is JsonNull) return "—"
        return when (value) {
            is JsonPrimitive -> value.content.ifBlank { "—" }
            is JsonArray -> value.joinToString("、") { primitiveText(it) }
            is JsonObject -> value.entries.joinToString("，") { (k, v) -> "$k=${primitiveText(v)}" }
            else -> value.toString()
        }
    }

    fun diffSummaryText(summary: JsonElement?): String = when {
        summary == null || summary is JsonNull -> ""
        summary is JsonPrimitive -> summary.content
        else -> primitiveText(summary)
    }

    // ── 摘要/报告文本 ───────────────────────────────────────────────────────────

    fun matrixSummaryText(summary: SynthesisSummaryDto): String =
        "断言 ${summary.claims} 条 · 已接受 ${summary.accepted} · 待确认 ${summary.proposed} · 已拒绝 ${summary.rejected} · 过期 ${summary.stale}" +
            "；有效证据 ${summary.activeEvidence} / 待复核 ${summary.staleEvidence}；文献 ${summary.papers}；冲突 ${summary.conflicts}"

    fun graphSummaryText(summary: GraphSummaryDto): String =
        "节点 ${summary.nodes} · 连线 ${summary.edges} · 断言 ${summary.claims} · 证据 ${summary.evidence} · 文献 ${summary.papers} · 冲突 ${summary.conflicts}"

    fun recomputeSummaryText(summary: RecomputeSummaryDto): String =
        "共 ${summary.total} 条 · 吻合 ${summary.match} · 不一致 ${summary.mismatch} · 无法核验 ${summary.cannotVerify}"

    /** Four compact lines describing all research-map counts. */
    fun mapCountsLines(counts: MapCountsDto): List<String> = listOf(
        "文献 ${counts.papers} · 已分析 ${counts.analyzed} · 待分析 ${counts.missingAnalysis}",
        "证据 ${counts.evidence} · 有效 ${counts.activeEvidence} · 待复核 ${counts.staleEvidence}",
        "断言 ${counts.claims} · 已接受 ${counts.acceptedClaims} · 待确认 ${counts.pendingClaims}",
        "材料 ${counts.materials} · 笔记 ${counts.notes} · 术语 ${counts.glossaryTerms}",
    )

    fun mapCountsLine(counts: MapCountsDto): String = mapCountsLines(counts).joinToString(" · ")

    fun evidenceLine(evidence: MatrixEvidenceDto): String = listOf(
        evidence.paperTitle.ifBlank { evidence.paperId }.takeIf { it.isNotBlank() },
        evidence.paperYear?.let { "($it)" },
        evidence.citationKey.takeIf { it.isNotBlank() },
        evidence.page?.let { "第 $it 页" },
        evidence.evidenceStatus?.takeIf { it.isNotBlank() }?.let { evidenceStatusLabel(it) },
    ).filterNotNull().joinToString(" · ")

    /** Plain-text report for the "复制重算报告" action. */
    fun recomputeReport(result: RecomputeResultDto): String = buildString {
        appendLine("确定性重算 · ${result.generatedAt}")
        appendLine(recomputeSummaryText(result.summary))
        result.filters.sectionKey?.takeIf { it.isNotBlank() }?.let { appendLine("筛选章节：$it") }
        result.filters.blockIndex?.let { appendLine("筛选段落：第 ${it + 1} 段") }
        result.items.forEach { item ->
            val anchor = item.anchor
            val anchorText = if (anchor.sectionKey.isNotBlank() || anchor.snippet.isNotBlank()) {
                "（${anchor.sectionKey.ifBlank { "未知章节" }} 第 ${anchor.paragraphIndex + 1} 段）"
            } else {
                ""
            }
            appendLine("· [${verdictLabel(item.verdict)}] ${recomputeKindLabel(item.kind)}：${item.claim}$anchorText — ${item.detail}")
        }
    }.trimEnd()

    /** Plain-text report for the "复制差异摘要" action. */
    fun diffReport(diff: ResearchMapDiffDto): String = buildString {
        appendLine("研究地图快照差异：${snapshotTitle(diff.from)} → ${snapshotTitle(diff.to)}")
        diffSummaryText(diff.summary).takeIf { it.isNotBlank() }?.let { appendLine(it) }
        if (diff.sameContent) appendLine("内容一致：两个快照的研究地图内容相同。")
        diff.topicsAdded.takeIf { it.isNotEmpty() }?.let { appendLine("新增主题：${it.joinToString("、")}") }
        diff.topicsRemoved.takeIf { it.isNotEmpty() }?.let { appendLine("移除主题：${it.joinToString("、")}") }
        diff.topicChanges.forEach { change ->
            val fields = change.fields.joinToString("；") { field ->
                "${diffFieldLabel(field.name)} ${primitiveText(field.before)} → ${primitiveText(field.after)}"
            }
            appendLine("· ${change.topic}（${topicChangeLabel(change.change)}）${if (fields.isNotBlank()) "：$fields" else ""}")
        }
        diff.methodsAdded.takeIf { it.isNotEmpty() }?.let { appendLine("新增方法：${it.joinToString("、")}") }
        diff.methodsRemoved.takeIf { it.isNotEmpty() }?.let { appendLine("移除方法：${it.joinToString("、")}") }
        diff.gapsAdded.takeIf { it.isNotEmpty() }?.let { gaps ->
            appendLine("新增缺口：" + gaps.joinToString("；") { "${it.topic} ${it.detail}" })
        }
        diff.gapsRemoved.takeIf { it.isNotEmpty() }?.let { gaps ->
            appendLine("移除缺口：" + gaps.joinToString("；") { "${it.topic} ${it.detail}" })
        }
        diff.controversiesAdded.takeIf { it.isNotEmpty() }?.let { list ->
            appendLine("新增争议：" + list.joinToString("；") { it.claimText.ifBlank { it.summary } })
        }
        diff.controversiesRemoved.takeIf { it.isNotEmpty() }?.let { list ->
            appendLine("移除争议：" + list.joinToString("；") { it.claimText.ifBlank { it.summary } })
        }
        diff.counts.forEach { count ->
            appendLine("· ${diffFieldLabel(count.name)}：${primitiveText(count.before)} → ${primitiveText(count.after)}")
        }
    }.trimEnd()

    /** Handle a missing RPC on an older core honestly; returns null for other failures. */
    fun unsupportedMessage(failure: Throwable): String? {
        val code = (failure as? CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" -> UNSUPPORTED_CORE_MESSAGE
            else -> null
        }
    }
}

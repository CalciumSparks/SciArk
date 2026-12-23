package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/**
 * Core 0.22 companion contracts: project metadata, structured documents with revisions,
 * evidence cards, passage search, claim links and non-secret model profiles.
 *
 * Wire fields follow the Rust serde camelCase output. Every request DTO only carries
 * fields accepted by the core (document.apply/patchSection use deny_unknown_fields).
 */
@Serializable
data class UpdateProjectParams(
    val id: String? = null,
    val projectId: String? = null,
    val title: String? = null,
    val field: String? = null,
    val question: String? = null,
    val summary: String? = null,
    val researchType: String? = null,
    val stage: String? = null,
    /** 0.24：新的项目文件夹绝对路径；空串恢复默认目录；null 不发送。 */
    val workspaceDir: String? = null,
)

@Serializable
data class DocumentEnvelope(
    val id: String = "",
    val projectId: String = "",
    val title: String = "",
    val sections: List<DraftSection> = emptyList(),
    val latexSource: String = "",
    val templateId: String? = null,
    val createdAt: String = "",
    val updatedAt: String = "",
    val revision: Int = 0,
    val headRevisionId: String? = null,
    val mode: String = "structured",
) {
    fun toDraftDocument(): DraftDocument = DraftDocument(
        id = id,
        projectId = projectId,
        title = title,
        sections = sections,
        latexSource = latexSource,
        templateId = templateId,
        createdAt = createdAt,
        updatedAt = updatedAt,
    )
}

@Serializable
data class DocumentApplyParams(
    val projectId: String,
    val draftId: String? = null,
    val title: String? = null,
    val sections: List<DraftSection>? = null,
    val latexSource: String? = null,
    val templateId: String? = null,
    val baseRevision: Int,
    val kind: String? = null,
    val label: String? = null,
)

@Serializable
data class DocumentPatchSectionParams(
    val projectId: String,
    val draftId: String,
    val sectionKey: String,
    val baseRevision: Int,
    val title: String? = null,
    val content: String,
    val kind: String? = null,
    val label: String? = null,
)

@Serializable
data class DocumentHistoryParams(
    val projectId: String,
    val draftId: String? = null,
    val limit: Int? = null,
)

@Serializable
data class DocumentRevisionSummary(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val revision: Int = 0,
    val parentId: String? = null,
    val kind: String = "",
    val label: String = "",
    val contentHash: String = "",
    val createdAt: String = "",
)

@Serializable
data class DocumentHistoryResult(
    val revisions: List<DocumentRevisionSummary> = emptyList(),
    val revision: Int = 0,
    val headRevisionId: String? = null,
)

@Serializable
data class DocumentRestoreParams(
    val projectId: String,
    val draftId: String? = null,
    val revisionId: String,
    val baseRevision: Int,
    val label: String? = null,
)

@Serializable
data class IndexSyncResult(
    val sources: Int = 0,
    val passages: Int = 0,
    val created: Int = 0,
    val updated: Int = 0,
    val deleted: Int = 0,
)

@Serializable
data class IndexModelStat(
    val modelId: String = "",
    val dim: Int = 0,
    val count: Int = 0,
)

@Serializable
data class IndexStatusResult(
    val passages: Int = 0,
    val vectors: Int = 0,
    val models: List<IndexModelStat> = emptyList(),
)

@Serializable
data class IndexPendingParams(
    val projectId: String,
    val modelId: String,
    val limit: Int? = null,
)

@Serializable
data class PendingPassage(
    val passageId: String = "",
    val text: String = "",
    val textHash: String = "",
    val paperId: String = "",
    val sourceType: String = "",
    val sourceId: String = "",
    val locator: JsonElement? = null,
)

@Serializable
data class IndexPendingResult(
    val modelId: String = "",
    val pending: List<PendingPassage> = emptyList(),
)

@Serializable
data class VectorItem(
    val passageId: String,
    val textHash: String,
    val vector: List<Float>,
)

@Serializable
data class PutVectorsParams(
    val projectId: String,
    val modelId: String,
    val items: List<VectorItem>,
)

@Serializable
data class PutVectorsResult(
    val modelId: String = "",
    val written: Int = 0,
)

@Serializable
data class SearchQueryParams(
    val projectId: String,
    val query: String,
    val limit: Int? = null,
    val modelId: String? = null,
    val queryVector: List<Float>? = null,
    val paperId: String? = null,
    val sourceType: String? = null,
)

@Serializable
data class SearchScores(
    val lexical: Double = 0.0,
    val vector: Double = 0.0,
    val fused: Double = 0.0,
)

@Serializable
data class SearchHit(
    val passageId: String = "",
    val paperId: String = "",
    val sourceType: String = "",
    val sourceId: String = "",
    val ordinal: Long = 0,
    val locator: JsonElement? = null,
    val text: String = "",
    val textHash: String = "",
    val matchedBy: List<String> = emptyList(),
    val scores: SearchScores = SearchScores(),
)

@Serializable
data class SearchResult(
    val hits: List<SearchHit> = emptyList(),
    val totalPassages: Int = 0,
    val lexicalCandidates: Int = 0,
    val vectorCandidates: Int = 0,
    val fusion: String = "rrf",
)

@Serializable
data class CreateEvidenceParams(
    val projectId: String,
    val passageId: String,
    val quote: String? = null,
    val note: String? = null,
    val tags: List<String>? = null,
)

@Serializable
data class ListEvidenceParams(
    val projectId: String,
    val paperId: String? = null,
    val status: String? = null,
    val limit: Int? = null,
)

@Serializable
data class EvidenceCardDto(
    val id: String = "",
    val projectId: String = "",
    val paperId: String = "",
    val passageId: String = "",
    val quote: String = "",
    val quoteHash: String = "",
    val note: String = "",
    val tags: List<String> = emptyList(),
    val status: String = "active",
    val sourceType: String? = null,
    val sourceId: String? = null,
    val locator: JsonElement? = null,
    val createdAt: String = "",
    val updatedAt: String = "",
    // 0.25 资料库（Phase 2）：证据卡附加题录、页码与已关联笔记；旧内核缺省为空。
    val paperTitle: String = "",
    val paperAuthors: List<String> = emptyList(),
    val paperYear: Int? = null,
    val citationKey: String = "",
    val page: Int? = null,
    val linkedNoteIds: List<String> = emptyList(),
)

@Serializable
data class EvidenceListResult(
    val cards: List<EvidenceCardDto> = emptyList(),
)

@Serializable
data class UpdateEvidenceParams(
    val projectId: String,
    val id: String,
    val note: String? = null,
    val tags: List<String>? = null,
)

@Serializable
data class EvidenceIdParams(
    val projectId: String,
    val id: String,
)

@Serializable
data class DeletedResult(
    val deleted: Boolean = false,
)

@Serializable
data class CreateClaimParams(
    val projectId: String,
    val draftId: String,
    val sectionKey: String,
    val blockIndex: Int,
    val claimText: String,
    val passageId: String,
    val evidenceCardId: String? = null,
    val relation: String? = null,
    val score: Double? = null,
    val modelId: String? = null,
)

@Serializable
data class ListClaimsParams(
    val projectId: String,
    val draftId: String? = null,
    val status: String? = null,
    val limit: Int? = null,
)

@Serializable
data class ClaimLinkDto(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val sectionKey: String = "",
    val blockIndex: Int = 0,
    val claimText: String = "",
    val claimHash: String = "",
    val passageId: String = "",
    val evidenceCardId: String? = null,
    val relation: String = "mention",
    val score: Double = 0.0,
    val modelId: String = "",
    val status: String = "proposed",
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class ClaimsListResult(
    val claims: List<ClaimLinkDto> = emptyList(),
)

@Serializable
data class DecideClaimParams(
    val projectId: String,
    val id: String,
    val decision: String,
)

@Serializable
data class EditorDecideParams(
    val projectId: String,
    val draftId: String? = null,
    val suggestionId: String,
    val decision: String,
)

@Serializable
data class EditorDecideResult(
    val suggestion: EditorSuggestion = EditorSuggestion(),
    val applied: Boolean = false,
    val draft: DraftDocument? = null,
)

@Serializable
data class ModelProfile(
    val id: String = "",
    val label: String = "",
    val kind: String = "chat",
    val transport: String = "openai",
    val baseUrl: String = "",
    val model: String = "",
    val enabled: Boolean = true,
    val dimensions: Int? = null,
)

@Serializable
data class ProfilesResult(
    val profiles: List<ModelProfile> = emptyList(),
)

@Serializable
data class SaveProfileParams(
    val id: String? = null,
    val label: String,
    val kind: String,
    val transport: String,
    val baseUrl: String? = null,
    val model: String? = null,
    val enabled: Boolean? = null,
    val dimensions: Int? = null,
)

@Serializable
data class SaveProfileResult(
    val profile: ModelProfile = ModelProfile(),
)

@Serializable
data class DeleteProfileParams(
    val id: String,
)

/** Allowed kinds/transports match core model_profiles.rs validation. */
object ModelProfileRules {
    val kinds: List<String> = listOf("chat", "embedding", "rerank", "layout")
    val transports: List<String> = listOf("openai", "local-onnx")
    const val KIND_CHAT = "chat"
    const val KIND_EMBEDDING = "embedding"
    const val KIND_RERANK = "rerank"
    const val KIND_LAYOUT = "layout"
    const val TRANSPORT_OPENAI = "openai"
    const val TRANSPORT_LOCAL = "local-onnx"

    fun kindLabel(kind: String): String = when (kind) {
        KIND_CHAT -> "问答 Chat"
        KIND_EMBEDDING -> "嵌入 Embedding"
        KIND_RERANK -> "重排 Rerank"
        KIND_LAYOUT -> "版式 Layout"
        else -> kind
    }

    fun transportLabel(transport: String): String = when (transport) {
        TRANSPORT_OPENAI -> "OpenAI 兼容"
        TRANSPORT_LOCAL -> "本地 ONNX"
        else -> transport
    }

    /** Mirrors core constraints; chat is OpenAI-only and layout is local-onnx only. */
    fun transportFor(kind: String, current: String): String = when (kind) {
        KIND_CHAT -> TRANSPORT_OPENAI
        KIND_LAYOUT -> TRANSPORT_LOCAL
        else -> current.takeIf { it in transports } ?: TRANSPORT_OPENAI
    }

    /** Client-side endpoint check for OpenAI-compatible profiles. Blank is only valid locally. */
    fun validateDraft(
        label: String,
        kind: String,
        transport: String,
        baseUrl: String,
        model: String,
        dimensions: String,
    ): String? {
        if (label.trim().isEmpty()) return "名称不能为空"
        if (label.trim().length > 80) return "名称不能超过 80 个字符"
        if (kind !in kinds) return "类型必须是 chat、embedding、rerank 或 layout"
        if (transport !in transports) return "传输必须是 openai 或 local-onnx"
        if (kind == KIND_CHAT && transport != TRANSPORT_OPENAI) return "问答模型必须使用 OpenAI 兼容传输"
        if (kind == KIND_LAYOUT && transport != TRANSPORT_LOCAL) return "版式模型必须使用本地 ONNX 传输"
        if (transport == TRANSPORT_OPENAI) {
            EndpointPolicy.validateBaseUrl(baseUrl)?.let { return it }
        } else if (baseUrl.isNotBlank()) {
            EndpointPolicy.validateBaseUrl(baseUrl)?.let { return it }
        }
        val trimmedModel = model.trim()
        if (trimmedModel.isEmpty()) return "模型名不能为空"
        if (trimmedModel.length > 160) return "模型名不能超过 160 个字符"
        if (dimensions.isNotBlank()) {
            val dim = dimensions.trim().toIntOrNull() ?: return "维度必须是整数"
            if (dim !in 1..4096) return "维度必须在 1 到 4096 之间"
        }
        return null
    }
}

/** Provider presets used by both new profile forms and the legacy AI settings picker. */
object ProviderDefaults {
    data class Preset(val provider: String, val label: String, val baseUrl: String, val model: String)

    val presets: List<Preset> = listOf(
        Preset("tokendance", "TokenDance", "https://tokendance.space/gateway/v1", "deepseek-flash-latest"),
        Preset("custom", "自定义（OpenAI 兼容）", "", ""),
        // Retained for loading older saved profiles/settings.
        Preset("deepseek", "DeepSeek（旧配置）", "https://api.deepseek.com/v1", "deepseek-chat"),
        Preset("openai", "OpenAI（旧配置）", "https://api.openai.com/v1", "gpt-4o-mini"),
    )

    fun forProvider(provider: String): Preset? =
        presets.firstOrNull { it.provider == provider.trim().lowercase() }?.takeIf { it.baseUrl.isNotBlank() }
}

// ── 0.23 review (复核): deterministic neutral pre-submission checks ──────────────────────────

@Serializable
data class ReviewRunParams(
    val projectId: String,
    val draftId: String? = null,
)

@Serializable
data class ReviewAnchorDto(
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val paragraphIndex: Int = -1,
    val snippet: String = "",
)

@Serializable
data class ReviewFindingDto(
    val id: String = "",
    val fingerprint: String = "",
    val severity: String = "note",
    val category: String = "structure",
    val title: String = "",
    val anchor: ReviewAnchorDto = ReviewAnchorDto(),
    val observation: String = "",
    val alternative: String = "",
    val question: String = "",
    val disposition: String = "pending",
    val note: String = "",
)

@Serializable
data class ReviewCategoryCountsDto(
    val citation: Int = 0,
    val statistics: Int = 0,
    val logic: Int = 0,
    val language: Int = 0,
    val structure: Int = 0,
)

@Serializable
data class ReviewDispositionCountsDto(
    val pending: Int = 0,
    val resolved: Int = 0,
    val needsMaterial: Int = 0,
    val falsePositive: Int = 0,
    val cannotVerify: Int = 0,
)

@Serializable
data class ReviewSummaryDto(
    val total: Int = 0,
    val high: Int = 0,
    val clarify: Int = 0,
    val note: Int = 0,
    val byCategory: ReviewCategoryCountsDto = ReviewCategoryCountsDto(),
    val byDisposition: ReviewDispositionCountsDto = ReviewDispositionCountsDto(),
    val reviewed: Int = 0,
    val truncated: Boolean = false,
    val sections: Int = 0,
    val paragraphs: Int = 0,
    val claims: Int = 0,
    val acceptedClaims: Int = 0,
    val pendingClaims: Int = 0,
    val evidence: Int = 0,
    val activeEvidence: Int = 0,
    val staleEvidence: Int = 0,
)

@Serializable
data class ReviewResultDto(
    val schema: String = "sciark-review@1",
    val projectId: String = "",
    val draftId: String = "",
    val draftTitle: String = "",
    val checkedAt: String = "",
    /** 0.28：确定性规则版本（旧内核缺省为空串，界面回退显示 schema）。 */
    val ruleVersion: String = "sciark-review-rules@1",
    /** 0.28：复核输入哈希（64 hex）；旧内核缺省为空串。 */
    val inputHash: String = "",
    val summary: ReviewSummaryDto = ReviewSummaryDto(),
    val findings: List<ReviewFindingDto> = emptyList(),
)

@Serializable
data class ReviewDecideParams(
    val projectId: String,
    val fingerprint: String,
    val disposition: String,
    val note: String? = null,
)

@Serializable
data class ReviewDecisionDto(
    val fingerprint: String = "",
    val disposition: String = "pending",
    val note: String = "",
    val updatedAt: String = "",
)

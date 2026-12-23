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
    /** Only for `local-cli`: `claude` or `codex`; null/empty for HTTP and ONNX profiles. */
    val cliAgent: String? = null,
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
    val cliAgent: String? = null,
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
    val transports: List<String> = listOf("openai", "byok", "local-cli", "local-onnx")
    val chatTransports: List<String> = listOf("openai", "byok", "local-cli")
    val embeddingTransports: List<String> = listOf("openai", "byok", "local-onnx")
    val cliAgents: List<String> = listOf("claude", "codex")
    const val KIND_CHAT = "chat"
    const val KIND_EMBEDDING = "embedding"
    const val KIND_RERANK = "rerank"
    const val KIND_LAYOUT = "layout"
    const val TRANSPORT_OPENAI = "openai"
    const val TRANSPORT_BYOK = "byok"
    const val TRANSPORT_LOCAL_CLI = "local-cli"
    const val TRANSPORT_LOCAL = "local-onnx"
    const val CLI_AGENT_CLAUDE = "claude"
    const val CLI_AGENT_CODEX = "codex"
    const val CLI_AGENT_DEFAULT = "claude"
    const val WINDOWS_ONLY_CLI_MESSAGE: String =
        "本地 CLI（Claude Code / Codex）仅在本机 Windows 运行；Android 请选择 TokenDance 或 BYOK 聊天配置。"
    const val WINDOWS_ONLY_CLI_NOTE: String = "本地 CLI 只在本机 Windows 运行；Android 仅同步非机密配置。"

    fun kindLabel(kind: String): String = when (kind) {
        KIND_CHAT -> "问答 Chat"
        KIND_EMBEDDING -> "嵌入 Embedding"
        KIND_RERANK -> "重排 Rerank"
        KIND_LAYOUT -> "版式 Layout"
        else -> kind
    }

    fun transportLabel(transport: String): String = when (transport) {
        TRANSPORT_OPENAI -> "TokenDance 网关"
        TRANSPORT_BYOK -> "BYOK（自填 API Key）"
        TRANSPORT_LOCAL_CLI -> "本地 CLI（仅 Windows）"
        TRANSPORT_LOCAL -> "本地 ONNX"
        else -> transport
    }

    /** Short chip/button labels for the profile editor's transport picker. */
    fun transportChipLabel(transport: String): String = when (transport) {
        TRANSPORT_OPENAI -> "TokenDance 网关"
        TRANSPORT_BYOK -> "BYOK"
        TRANSPORT_LOCAL_CLI -> "本地 CLI（Windows）"
        TRANSPORT_LOCAL -> "本地 ONNX"
        else -> transport
    }

    fun cliAgentLabel(agent: String?): String = when (agent?.trim()?.lowercase()) {
        CLI_AGENT_CLAUDE -> "Claude Code"
        CLI_AGENT_CODEX -> "Codex CLI"
        else -> "Agent 默认"
    }

    /** Mirrors core constraints; chat allows openai/byok/local-cli, layout is local-onnx only. */
    fun transportFor(kind: String, current: String): String = when (kind) {
        KIND_CHAT -> current.takeIf { it in chatTransports } ?: TRANSPORT_OPENAI
        KIND_LAYOUT -> TRANSPORT_LOCAL
        else -> current.takeIf { it in embeddingTransports } ?: TRANSPORT_OPENAI
    }

    /** Only TokenDance gateway and BYOK HTTP chat profiles can run Copilot on Android. */
    fun isByok(profile: ModelProfile): Boolean =
        profile.transport.trim().lowercase() == TRANSPORT_BYOK

    /** True when the profile is an Android-runnable HTTP chat profile (TokenDance or BYOK). */
    fun canRunOnAndroid(profile: ModelProfile): Boolean {
        val transport = profile.transport.trim().lowercase()
        return profile.kind == KIND_CHAT && (transport == TRANSPORT_OPENAI || transport == TRANSPORT_BYOK)
    }

    fun isLocalCli(profile: ModelProfile): Boolean =
        profile.transport.trim().lowercase() == TRANSPORT_LOCAL_CLI

    fun isLocalCli(transport: String): Boolean =
        transport.trim().lowercase() == TRANSPORT_LOCAL_CLI

    /** Normalized cliAgent for saving: only local-cli carries an agent, everything else null. */
    fun cliAgentForSave(transport: String, cliAgent: String?): String? =
        if (isLocalCli(transport)) {
            cliAgent?.trim()?.lowercase()?.ifBlank { CLI_AGENT_DEFAULT } ?: CLI_AGENT_DEFAULT
        } else {
            null
        }

    /**
     * Error message when [profile] cannot run Copilot on Android, or null when it can.
     * Local CLI profiles are Windows-only and must never be sent a Copilot request.
     */
    fun copilotUnavailableMessage(profile: ModelProfile?): String? = when {
        profile == null ->
            "尚未配置启用的问答模型。请到「模型与设置」添加 TokenDance 或 BYOK chat 配置并选择用于 Copilot。"
        canRunOnAndroid(profile) -> null
        isLocalCli(profile) -> WINDOWS_ONLY_CLI_MESSAGE
        else -> "当前问答配置「${profile.label}」不支持在 Android 上运行；Android 请选择 TokenDance 或 BYOK 聊天配置。"
    }

    /** Success notice shown after models.profiles.save, keyed by the saved profile's transport. */
    fun savedNotice(saved: ModelProfile): String = when {
        saved.kind != KIND_CHAT -> "已保存模型配置「${saved.label}」"
        isByok(saved) -> "已保存 BYOK 配置「${saved.label}」；请在下方填写 API Key 并测试连接。"
        isLocalCli(saved) -> "已保存本地 CLI 配置「${saved.label}」（仅 Windows 本机运行）。"
        else -> "已保存聊天配置「${saved.label}」，请在下方「第二步 · 连接 TokenDance 账户」点「连接 TokenDance 账户」。"
    }

    /** One-line result of an explicit connection test (elapsed, model, tokens and reply excerpt). */
    fun connectionTestNotice(elapsedMs: Long, model: String, totalTokens: Int, content: String): String =
        "连接成功 · $elapsedMs ms · 模型 $model · tokens $totalTokens；回复：${content.take(80)}"

    /** Client-side endpoint check for OpenAI-compatible/BYOK profiles and local-cli/ONNX drafts. */
    fun validateDraft(
        label: String,
        kind: String,
        transport: String,
        baseUrl: String,
        model: String,
        dimensions: String,
        cliAgent: String = "",
    ): String? {
        if (label.trim().isEmpty()) return "名称不能为空"
        if (label.trim().length > 80) return "名称不能超过 80 个字符"
        if (kind !in kinds) return "类型必须是 chat、embedding、rerank 或 layout"
        if (transport !in transports) return "传输必须是 openai、byok、local-cli 或 local-onnx"
        if (kind == KIND_LAYOUT && transport != TRANSPORT_LOCAL) return "版式模型必须使用本地 ONNX 传输"
        if (kind == KIND_CHAT && transport !in chatTransports) {
            return "问答模型必须使用 TokenDance、BYOK 或本地 CLI 传输"
        }
        if ((kind == KIND_EMBEDDING || kind == KIND_RERANK) && transport == TRANSPORT_LOCAL_CLI) {
            return "本地 CLI 只能用于问答模型"
        }
        val trimmedModel = model.trim()
        val trimmedDimensions = dimensions.trim()
        if (transport == TRANSPORT_OPENAI || transport == TRANSPORT_BYOK) {
            EndpointPolicy.validateBaseUrl(baseUrl)?.let { return it }
            if (cliAgent.isNotEmpty()) return "cliAgent 仅用于本地 CLI 配置"
            if (trimmedModel.isEmpty()) return "模型名不能为空"
            if (trimmedModel.length > 160) return "模型名不能超过 160 个字符"
            if (trimmedDimensions.isNotEmpty()) {
                val dim = trimmedDimensions.toIntOrNull() ?: return "维度必须是整数"
                if (dim !in 1..4096) return "维度必须在 1 到 4096 之间"
            }
            return null
        }
        if (transport == TRANSPORT_LOCAL_CLI) {
            if (baseUrl.isNotBlank()) return "本地 CLI 配置不使用服务地址"
            val agent = cliAgent.trim().lowercase()
            if (agent !in cliAgents) return "本地 CLI 需要选择 Claude Code 或 Codex"
            if (trimmedModel.length > 160) return "模型名不能超过 160 个字符"
            if (trimmedDimensions.isNotEmpty()) return "本地 CLI 配置不使用向量维度"
            return null
        }
        // local-onnx: preserve the original behavior (baseUrl blank or valid; model required).
        if (baseUrl.isNotBlank()) {
            EndpointPolicy.validateBaseUrl(baseUrl)?.let { return it }
        }
        if (cliAgent.isNotBlank()) return "cliAgent 仅用于本地 CLI 配置"
        if (trimmedModel.isEmpty()) return "模型名不能为空"
        if (trimmedModel.length > 160) return "模型名不能超过 160 个字符"
        if (trimmedDimensions.isNotEmpty()) {
            val dim = trimmedDimensions.toIntOrNull() ?: return "维度必须是整数"
            if (dim !in 1..4096) return "维度必须在 1 到 4096 之间"
        }
        return null
    }
}

/** Provider presets for the BYOK profile editor; values are hints the user may edit freely. */
object ByokPresets {
    data class Preset(val id: String, val label: String, val baseUrl: String, val model: String)

    const val CUSTOM_ID: String = "custom"

    val presets: List<Preset> = listOf(
        Preset("openai", "OpenAI", "https://api.openai.com/v1", "gpt-4o-mini"),
        Preset("deepseek", "DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat"),
        Preset(CUSTOM_ID, "自定义", "", ""),
    )

    fun forId(id: String): Preset? =
        presets.firstOrNull { it.id == id.trim().lowercase() } ?: presets.firstOrNull { it.id == CUSTOM_ID }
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

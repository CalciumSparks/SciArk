package com.sciark.android.ui.companion

import com.sciark.android.data.AiChatMessage
import com.sciark.android.data.AiEvidenceInput
import com.sciark.android.data.AiTaskEgress
import com.sciark.android.data.AiUsage
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.AiUsageSummary
import com.sciark.android.data.AiVerifyResult
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.CompanionDocumentState
import com.sciark.android.data.DocumentRevisionSummary
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.EvidenceCardDto
import com.sciark.android.data.IndexModelStat
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.ReviewResultDto
import com.sciark.android.data.SearchHit

/**
 * The research route: five daily destinations plus the pre-submission review gate. `MODELS`
 * is a utility (reached from the top bar and the desk) rather than a workflow step, so the
 * bottom navigation can carry the five workflow destinations.
 */
enum class CompanionSpace(val code: String, val label: String) {
    DESK("01", "案头"),
    DISCOVER("02", "发现"),
    READING("03", "研读"),
    SYNTHESIS("04", "综合"),
    DRAFT("05", "成稿"),
    REVIEW("06", "复核"),
    MODELS("工具", "模型");

    companion object {
        /** Five daily destinations shown in the Android bottom navigation bar. */
        val workflow: List<CompanionSpace> = listOf(DESK, DISCOVER, READING, SYNTHESIS, DRAFT)
    }
}

fun reviewDispositionLabel(disposition: String): String = when (disposition) {
    "resolved" -> "已处理"
    "needs_material" -> "需补材料"
    "false_positive" -> "误报"
    "cannot_verify" -> "无法核验"
    else -> "待处理"
}

data class DeskEditState(
    val title: String = "",
    val field: String = "",
    val question: String = "",
    val summary: String = "",
    val researchType: String = "empirical",
    val stage: String = "question",
    /** 0.24：项目文件夹（内核解析出的 workspaceDir；留空保存恢复默认目录）。 */
    val workspaceDir: String = "",
) {
    companion object {
        fun from(project: ProjectSummary): DeskEditState = DeskEditState(
            title = project.title,
            field = project.field,
            question = project.question,
            summary = project.summary,
            researchType = project.researchType,
            stage = project.stage,
            workspaceDir = project.workspaceDir.orEmpty(),
        )
    }
}

data class IndexUiState(
    val passages: Int = 0,
    val vectors: Int = 0,
    val models: List<IndexModelStat> = emptyList(),
    val loaded: Boolean = false,
    val loading: Boolean = false,
    val syncing: Boolean = false,
    val error: String? = null,
)

data class EvidenceComposerState(
    val passageId: String,
    val quote: String,
    val note: String = "",
    val tags: String = "",
    val editingId: String? = null,
)

/** Core-prepared copilot.answer contract plus the selected chat profile destination. */
data class CopilotPreview(
    val profileId: String,
    val profileLabel: String,
    val baseUrl: String,
    val origin: String,
    val model: String,
    val question: String,
    val evidence: List<AiEvidenceInput>,
    val taskId: String,
    val schema: String,
    val version: String,
    val messages: List<AiChatMessage>,
    val temperature: Double,
    val maxTokens: Int,
    val egress: AiTaskEgress,
    val destinationUrl: String,
)

data class CopilotState(
    val open: Boolean = false,
    /** "answer" = evidence Q&A (copilot.answer) · "explain" = sentence close reading (copilot.explain). */
    val mode: String = "answer",
    val question: String = "",
    val sentence: String = "",
    val context: String = "",
    val background: String = "",
    val searching: Boolean = false,
    val searchError: String? = null,
    val hits: List<SearchHit> = emptyList(),
    val totalPassages: Int = 0,
    val noEvidence: Boolean = false,
    val preview: CopilotPreview? = null,
    val confirmOpen: Boolean = false,
    val asking: Boolean = false,
    val generating: Boolean = false,
    val stopped: Boolean = false,
    val answer: String = "",
    val error: String? = null,
    val answeredPreview: CopilotPreview? = null,
    val modelUsed: String = "",
    val elapsedMs: Long = 0,
    val usage: AiUsage? = null,
    val verifying: Boolean = false,
    val verification: AiVerifyResult? = null,
    val verificationError: String? = null,
    val usageSummary: AiUsageSummary? = null,
    val accountingNote: String? = null,
    // 0.25：精讲类型与参考笔记，以及原句来源（用于精讲历史跳回原段）。
    val explainKind: String = "sentence",
    val explainReferenceNote: String = "",
    val explainPaperId: String? = null,
    val explainPassageId: String? = null,
    val explainSourceType: String? = null,
    val explainSourceId: String? = null,
    /** 精讲记录入历史后的提示；未记录/失败时如实说明。 */
    val explainRecordNote: String? = null,
)

data class ProfileEditorState(
    val id: String? = null,
    val label: String = "",
    val kind: String = "chat",
    val transport: String = "openai",
    val baseUrl: String = "",
    val model: String = "",
    val enabled: Boolean = true,
    val dimensions: String = "",
    /** Only used by `local-cli` profiles: `claude` or `codex`. */
    val cliAgent: String = "claude",
    val saving: Boolean = false,
    val error: String? = null,
)

data class CompanionUiState(
    val projectId: String = "",
    val space: CompanionSpace = CompanionSpace.DESK,
    val project: ProjectSummary? = null,
    // 案头
    val desk: DeskEditState? = null,
    val deskSaving: Boolean = false,
    val deskError: String? = null,
    val deskNotice: String? = null,
    // 研读
    val readingQuery: String = "",
    val readingSearching: Boolean = false,
    val readingHits: List<SearchHit> = emptyList(),
    val readingTotalPassages: Int = 0,
    val readingSearchError: String? = null,
    val readingSearched: Boolean = false,
    /** 0.25：精讲历史“回到原句”命中的段落 id 与定位提示。 */
    val highlightPassageId: String? = null,
    val readingStatusNote: String? = null,
    val index: IndexUiState = IndexUiState(),
    val evidence: List<EvidenceCardDto> = emptyList(),
    val evidenceLoading: Boolean = false,
    val evidenceError: String? = null,
    val evidenceBusyId: String? = null,
    val evidenceNotice: String? = null,
    val evidenceComposer: EvidenceComposerState? = null,
    val evidenceSaving: Boolean = false,
    val evidenceFormError: String? = null,
    // 0.25 资料库：材料/快照/笔记/术语表/精讲历史/证据汇总与差异
    val archive: ReadingArchiveState = ReadingArchiveState(),
    // 成稿
    val document: CompanionDocumentState = CompanionDocumentState(),
    val documentLoaded: Boolean = false,
    val documentLoading: Boolean = false,
    val documentError: String? = null,
    val suggestions: List<EditorSuggestion> = emptyList(),
    val suggestionsLoading: Boolean = false,
    val suggestionsError: String? = null,
    val suggestionBusyId: String? = null,
    val suggestionsNotice: String? = null,
    val claims: List<ClaimLinkDto> = emptyList(),
    val claimsLoading: Boolean = false,
    val claimsError: String? = null,
    val claimBusyId: String? = null,
    val claimsNotice: String? = null,
    val revisions: List<DocumentRevisionSummary> = emptyList(),
    val revisionsLoading: Boolean = false,
    val revisionsError: String? = null,
    val restoringRevisionId: String? = null,
    // 模型与设置
    val profiles: List<ModelProfile> = emptyList(),
    val profilesLoading: Boolean = false,
    val profilesError: String? = null,
    val profileEditor: ProfileEditorState? = null,
    val profileBusyId: String? = null,
    val profilesNotice: String? = null,
    val chatProfileId: String? = null,
    val keyProfileId: String? = null,
    val keyBound: Boolean = false,
    val keyDraft: String = "",
    val keyBusy: Boolean = false,
    val keyError: String? = null,
    val keyNotice: String? = null,
    val tokenDanceCodeDraft: String = "",
    val tokenDanceVerifier: String? = null,
    val tokenDanceBusy: Boolean = false,
    /** Optional explicit "测试连接" state for TokenDance/BYOK chat profiles. */
    val profileTestingId: String? = null,
    val profileTestError: String? = null,
    val profileTestNotice: String? = null,
    // Token 用量与每日预算
    val usageSummary: AiUsageSummary? = null,
    val usageSummaryLoading: Boolean = false,
    val usageSummaryError: String? = null,
    val budgetDraft: String = "",
    val budgetDraftEdited: Boolean = false,
    val budgetSaving: Boolean = false,
    val budgetError: String? = null,
    val budgetNotice: String? = null,
    // 复核（本地确定性规则，review.run / review.decide）
    val review: ReviewResultDto? = null,
    val reviewLoading: Boolean = false,
    val reviewError: String? = null,
    val reviewDeciding: String? = null,
    val reviewNotice: String? = null,
    // Copilot
    val copilot: CopilotState = CopilotState(),
    // 0.26 综合工作台：证据矩阵/冲突/图谱、确定性重算、研究地图与快照差异
    val synthesis: SynthesisUiState = SynthesisUiState(),
    // 0.27 写作扩展：诊断、差异预览/部分采纳/撤回、长文审计、双语对照、参考文献核查
    val writingExtras: WritingUiState = WritingUiState(),
    // 0.28 复核审计：报告导出与历史、统计重算、完整性报告、图表溯源与配色检查、PDF 预检
    val audit: ReviewAuditUiState = ReviewAuditUiState(),
) {
    /** Selected chat profile for display; may be a Windows-only local-cli profile. */
    fun activeChatProfile(): ModelProfile? =
        profiles.firstOrNull { it.id == chatProfileId && it.kind == "chat" && it.enabled }

    /** Selected chat profile only when it can actually run Copilot on Android (openai/byok). */
    fun activeRunnableChatProfile(): ModelProfile? =
        activeChatProfile()?.takeIf { ModelProfileRules.canRunOnAndroid(it) }
}

/** Selection helpers for the profile list shared by loadProfiles/deleteProfile and tests. */
object ProfileSelectionRules {
    /** Prefer previous active chat profile when runnable; else first enabled runnable; else first enabled; else first chat. */
    fun activeChatProfile(profiles: List<ModelProfile>, previousId: String?, runnable: (ModelProfile) -> Boolean): ModelProfile? =
        profiles.firstOrNull { it.id == previousId && it.kind == "chat" && it.enabled && runnable(it) }
            ?: profiles.firstOrNull { it.kind == "chat" && it.enabled && runnable(it) }
            ?: profiles.firstOrNull { it.kind == "chat" && it.enabled }
            ?: profiles.firstOrNull { it.kind == "chat" }

    /**
     * Key profile id aligned with the "第二步" card: prefer the runnable chat profile when one
     * is available, else keep the previous key profile id if it still exists.
     */
    fun keyProfileId(profiles: List<ModelProfile>, previousKeyId: String?, activeId: String?): String? =
        keyChatProfile(profiles, activeId)?.id
            ?: previousKeyId?.takeIf { id -> profiles.any { it.id == id } }

    /**
     * The chat profile whose key/connection card is shown in "第二步".
     * Order: active chat profile, enabled runnable chat, any runnable chat, any chat.
     */
    fun keyChatProfile(profiles: List<ModelProfile>, activeChatId: String?): ModelProfile? =
        profiles.firstOrNull { it.id == activeChatId && it.kind == "chat" }
            ?: profiles.firstOrNull { it.kind == "chat" && it.enabled && ModelProfileRules.canRunOnAndroid(it) }
            ?: profiles.firstOrNull { it.kind == "chat" && ModelProfileRules.canRunOnAndroid(it) }
            ?: profiles.firstOrNull { it.kind == "chat" }
}

fun CompanionUiState.selectedSection(): com.sciark.android.data.DraftSection? =
    document.selectedSection()

fun CompanionUiState.keyProfile(): ModelProfile? = profiles.firstOrNull { it.id == keyProfileId }

/** Pure transitions for the Copilot budget gate and accounting state. */
object CopilotUsageRules {
    fun blockedError(summary: AiUsageSummary): String? =
        if (!summary.budget.exceeded) {
            null
        } else {
            AiUsageRules.budgetExceededMessage(
                used = summary.budget.usedInWindow,
                limit = summary.budget.dailyTokenLimit,
            )
        }

    fun withSummary(state: CopilotState, summary: AiUsageSummary): CopilotState =
        state.copy(usageSummary = summary)

    fun blockForBudget(state: CopilotState, summary: AiUsageSummary): CopilotState = state.copy(
        usageSummary = summary,
        confirmOpen = false,
        preview = null,
        asking = false,
        generating = false,
        stopped = false,
        answeredPreview = null,
        modelUsed = "",
        elapsedMs = 0L,
        usage = null,
        verifying = false,
        verification = null,
        verificationError = null,
        accountingNote = null,
        error = AiUsageRules.budgetExceededMessage(
            used = summary.budget.usedInWindow,
            limit = summary.budget.dailyTokenLimit,
        ),
    )

    fun blockForSummaryFailure(state: CopilotState, message: String): CopilotState = state.copy(
        confirmOpen = false,
        preview = null,
        asking = false,
        generating = false,
        stopped = false,
        answeredPreview = null,
        modelUsed = "",
        elapsedMs = 0L,
        usage = null,
        verifying = false,
        verification = null,
        verificationError = null,
        accountingNote = null,
        error = message,
    )

    fun withAccountingNote(state: CopilotState, note: String): CopilotState =
        state.copy(accountingNote = note)
}

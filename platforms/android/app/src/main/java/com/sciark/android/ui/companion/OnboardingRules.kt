package com.sciark.android.ui.companion

/**
 * Phase 6 (0.29) onboarding checklist: a pure, local-only rule layer mirroring the Windows
 * first-run route. No facts leave the device and no step is inflated: heavy work that only
 * runs in the Windows desk says so explicitly with [WINDOWS_COMPLETION_PHRASE].
 */
data class OnboardingStep(
    val id: String,
    val title: String,
    val detail: String,
    val targetLabel: String,
)

/**
 * Completion facts gathered from the current project state. [papers] feeds both the discover
 * and import steps because the core ledger only records papers after they are in the library.
 */
data class OnboardingFacts(
    val profilesConfigured: Boolean = false,
    val papers: Int = 0,
    val evidence: Int = 0,
    val claimsOrSuggestions: Int = 0,
    val reviewOrDecisions: Boolean = false,
)

data class OnboardingProgress(
    val completed: Int,
    val total: Int,
    val nextStep: OnboardingStep?,
    val targetSpace: CompanionSpace?,
    val completedStepIds: Set<String> = emptySet(),
) {
    val allComplete: Boolean get() = completed >= total
}

object OnboardingRules {
    /** Exact phrase shown wherever an action's heavy path lives in the Windows desk. */
    const val WINDOWS_COMPLETION_PHRASE: String = "在 Windows 完成"

    val steps: List<OnboardingStep> = listOf(
        OnboardingStep(
            id = "models",
            title = "连接模型",
            detail = "连接模型：可选 TokenDance 账户、BYOK（自填 API Key，费用由服务商收取）或本地 CLI（Claude Code / Codex，仅 Windows，按 Agent 订阅/API 计费）——三者都无需强制 TokenDance 账号；密钥只存本机；本地 ONNX 嵌入与版式模型的推理在 Windows 完成，Android 只承担轻量 Copilot 请求。",
            targetLabel = "模型与隐私",
        ),
        OnboardingStep(
            id = "discover",
            title = "检索文献",
            detail = "检索文献：跨源聚合与校园检索，找到可用的论文与摘要。",
            targetLabel = "发现",
        ),
        OnboardingStep(
            id = "import",
            title = "收入课题文献库",
            detail = "收入课题文献库：把选中的检索结果或 RIS/PDF 收入当前课题。",
            targetLabel = "发现",
        ),
        OnboardingStep(
            id = "evidence",
            title = "摘录证据卡",
            detail = "摘录证据卡：把原文段落存为可回溯的证据卡。摘录与综合在 Windows 完整可用，Android 可查看与同步。",
            targetLabel = "研读",
        ),
        OnboardingStep(
            id = "synthesize",
            title = "生成/确认断言建议",
            detail = "生成/确认断言建议：AI 建议只进建议收件箱，采纳前做保真校验。在 Windows 完成重内容；Android 可查看研究地图与综合结果。",
            targetLabel = "综合",
        ),
        OnboardingStep(
            id = "review",
            title = "复核",
            detail = "复核：在 Windows 完成深度复核，Android 可查看复核结果并记录处置。",
            targetLabel = "复核",
        ),
    )

    private val targetSpaces: Map<String, CompanionSpace> = mapOf(
        "models" to CompanionSpace.MODELS,
        "discover" to CompanionSpace.DISCOVER,
        "import" to CompanionSpace.DISCOVER,
        "evidence" to CompanionSpace.READING,
        "synthesize" to CompanionSpace.SYNTHESIS,
        "review" to CompanionSpace.REVIEW,
    )

    fun stepById(id: String): OnboardingStep? = steps.firstOrNull { it.id == id }

    /**
     * Build facts from raw project counts. Negative counts are clamped to zero so a stale or
     * failed ledger read never marks a step complete by accident.
     */
    fun facts(
        profilesConfigured: Boolean = false,
        papers: Int = 0,
        evidence: Int = 0,
        claims: Int = 0,
        suggestions: Int = 0,
        reviewRun: Boolean = false,
        savedReports: Int = 0,
    ): OnboardingFacts = OnboardingFacts(
        profilesConfigured = profilesConfigured,
        papers = papers.coerceAtLeast(0),
        evidence = evidence.coerceAtLeast(0),
        claimsOrSuggestions = (claims.coerceAtLeast(0) + suggestions.coerceAtLeast(0)),
        reviewOrDecisions = reviewRun || savedReports > 0,
    )

    fun targetSpace(step: OnboardingStep): CompanionSpace =
        targetSpaces[step.id] ?: CompanionSpace.DESK

    fun completedStepIds(facts: OnboardingFacts): Set<String> {
        val done = linkedSetOf<String>()
        if (facts.profilesConfigured) done += "models"
        if (facts.papers > 0) {
            done += "discover"
            done += "import"
        }
        if (facts.evidence > 0) done += "evidence"
        if (facts.claimsOrSuggestions > 0) done += "synthesize"
        if (facts.reviewOrDecisions) done += "review"
        return done
    }

    fun isComplete(stepId: String, facts: OnboardingFacts): Boolean =
        stepId in completedStepIds(facts)

    fun progress(facts: OnboardingFacts): OnboardingProgress {
        val completedIds = completedStepIds(facts)
        val completed = steps.count { it.id in completedIds }
        val next = steps.firstOrNull { it.id !in completedIds }
        return OnboardingProgress(
            completed = completed,
            total = steps.size,
            nextStep = next,
            targetSpace = next?.let(::targetSpace),
            completedStepIds = completedIds,
        )
    }

    /** Plain-language next-step hint shown under the checklist. */
    fun nextStepHint(progress: OnboardingProgress): String {
        val next = progress.nextStep ?: return "6 步已全部完成；复核结果仍可在「复核」中查看与记录处置。"
        return "下一步：${next.title}（前往「${next.targetLabel}」）"
    }

    /** Whether a step's heavy path is explicitly marked as Windows-only (完成 or 完整可用). */
    fun requiresWindows(step: OnboardingStep): Boolean =
        step.detail.contains("在 Windows")
}

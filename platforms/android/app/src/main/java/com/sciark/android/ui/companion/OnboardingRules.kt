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
    val conceptTitle: String = "",
    val coachTip: String = "",
)

/** One page of the 4-slide interactive concept walkthrough ("概念速览"). */
data class OnboardingConceptSlide(
    val id: String,
    val number: String,
    val badge: String,
    val title: String,
    val summary: String,
    val highlights: List<String>,
    val actionLabel: String,
    val targetSpace: CompanionSpace? = null,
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
            conceptTitle = "先决定谁来辅助推理",
            coachTip = "打开「模型与隐私」选择 TokenDance 或 BYOK；不连接模型也能离线检索与摘录。",
        ),
        OnboardingStep(
            id = "discover",
            title = "检索文献",
            detail = "检索文献：跨源聚合与校园检索，找到可用的论文与摘要。",
            targetLabel = "发现",
            conceptTitle = "跨来源聚合与透明报告",
            coachTip = "在「发现」输入关键词并行检索 9 个免费来源，或使用校园网入口。",
        ),
        OnboardingStep(
            id = "import",
            title = "收入课题文献库",
            detail = "收入课题文献库：把选中的检索结果或 RIS/PDF 收入当前课题。",
            targetLabel = "发现",
            conceptTitle = "只收入可核验的文献",
            coachTip = "点击「收入课题」或导入 RIS/PDF，重复条目会自动跳过。",
        ),
        OnboardingStep(
            id = "evidence",
            title = "摘录证据卡",
            detail = "摘录证据卡：把原文段落存为可回溯的证据卡。摘录与综合在 Windows 完整可用，Android 可查看与同步。",
            targetLabel = "研读",
            conceptTitle = "字面一致的 [P#] 证据锚点",
            coachTip = "在「研读 · 检索与证据」搜索段落并保存为证据卡，也可一键「逐句精讲」。",
        ),
        OnboardingStep(
            id = "synthesize",
            title = "生成/确认断言建议",
            detail = "生成/确认断言建议：AI 建议只进建议收件箱，采纳前做保真校验。在 Windows 完成重内容；Android 可查看研究地图与综合结果。",
            targetLabel = "综合",
            conceptTitle = "论证需要显性确认",
            coachTip = "在「综合」对照来源段落确认或拒绝断言，或查看确定性重算与研究地图。",
        ),
        OnboardingStep(
            id = "review",
            title = "复核",
            detail = "复核：在 Windows 完成深度复核，Android 可查看复核结果并记录处置。",
            targetLabel = "复核",
            conceptTitle = "人机共写与提交前核查",
            coachTip = "在「复核」运行本地确定性规则检查，按「观察/合理解释/建议核查」逐条处置。",
        ),
    )

    val conceptSlides: List<OnboardingConceptSlide> = listOf(
        OnboardingConceptSlide(
            id = "route",
            number = "01",
            badge = "工作流",
            title = "六站研究航线：从问题到成稿",
            summary = "Android 伴侣与 Windows 桌面端共享同一条六站航线；研读、综合、成稿与复核均提供分段标签，聚焦当前任务。",
            highlights = listOf(
                "01 案头：定题、一句话本地任务路由与真实进度读数",
                "02 发现：跨来源检索、校园入口与 PDF/RIS 导入",
                "03 研读：段落检索、字面一致证据卡与资料笔记",
                "04 综合 → 05 成稿 → 06 复核：断言裁决、轻量编辑与本地核查",
            ),
            actionLabel = "前往案头",
            targetSpace = CompanionSpace.DESK,
        ),
        OnboardingConceptSlide(
            id = "evidence",
            number = "02",
            badge = "证据链",
            title = "[P#] 原文锚点与过期守卫",
            summary = "每条证据卡都绑定来源段落与字面校验；来源或段落变化会自动标为过期，避免误引。",
            highlights = listOf(
                "证据卡保留来源标题、作者年份与段落定位",
                "复核只陈述观察、可能的合理解释与核查问题",
                "无法核验的数字与来源如实标出，不伪造参考文献",
            ),
            actionLabel = "前往研读",
            targetSpace = CompanionSpace.READING,
        ),
        OnboardingConceptSlide(
            id = "privacy",
            number = "03",
            badge = "隐私与 AI",
            title = "本地优先，AI 只提建议不代笔",
            summary = "课题数据保存在本机，每次出站请求前均展示目标、模型、字符范围并做本地脱敏。",
            highlights = listOf(
                "可选 TokenDance 账户或 BYOK（自填 API Key，密钥存 Android Keystore）",
                "Copilot 顶栏显示估算上下文用量，不自动截断用户内容",
                "重计算（长文、本地 ONNX、批量、OCR）统一提示「在 Windows 完成」",
            ),
            actionLabel = "打开模型与隐私",
            targetSpace = CompanionSpace.MODELS,
        ),
        OnboardingConceptSlide(
            id = "coach",
            number = "04",
            badge = "高效上手",
            title = "跨站伴随引导与分段子标签",
            summary = "顶部引导条跟随你切换空间，随时查看本页操作提示与进度圆点。",
            highlights = listOf(
                "点击顶部圆点可在 6 个入门步骤间自由切换",
                "点击「前往执行」直达对应空间",
                "随时可收起引导条，也可从案头再次打开",
            ),
            actionLabel = "去连接模型",
            targetSpace = CompanionSpace.MODELS,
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

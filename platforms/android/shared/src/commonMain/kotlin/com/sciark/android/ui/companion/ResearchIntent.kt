package com.sciark.android.ui.companion

/**
 * Deterministic, local-only routing for the desk task entry ("今天想推进什么？").
 *
 * Mirrors ResearchTrace's home task entry idea while staying honest about what Android can do:
 * no model is consulted, only a small keyword table maps a phrase onto one of the existing
 * research-route spaces. Unrecognised input returns null and the desk explains the suggestions.
 */
object ResearchIntent {
    private val rules: List<Pair<CompanionSpace, List<String>>> = listOf(
        CompanionSpace.REVIEW to listOf(
            "复核", "核查", "审稿", "校对", "检查", "投稿前", "提交前",
            "预检", "完整性", "GRIM", "GRIMMER", "统计一致性",
        ),
        CompanionSpace.SYNTHESIS to listOf(
            "综合", "断言", "论证", "证据矩阵", "矩阵", "裁决", "确认连接",
            "重算", "研究地图", "地图", "冲突", "矛盾", "矩阵快照",
        ),
        CompanionSpace.READING to listOf("研读", "摘录", "摘为证据", "证据卡", "证据", "段落", "原文", "全文"),
        CompanionSpace.DRAFT to listOf(
            "成稿", "写作", "章节", "文稿", "继续写", "改稿", "润色",
            "诊断", "蓝图", "长文", "双语", "译文", "术语表",
        ),
        CompanionSpace.DISCOVER to listOf("发现", "检索", "搜索", "文献", "找论文", "查文献", "收入"),
        CompanionSpace.MODELS to listOf(
            "模型", "密钥", "预算", "token", "设置", "账户", "TokenDance",
            "BYOK", "本地 CLI", "Claude Code", "Codex", "自带密钥", "API Key",
        ),
    )

    /** Suggested entry chips shown under the desk task box. */
    val suggestions: List<Pair<String, CompanionSpace>> = listOf(
        "检索文献" to CompanionSpace.DISCOVER,
        "摘录段落证据" to CompanionSpace.READING,
        "裁决断言连接" to CompanionSpace.SYNTHESIS,
        "重算数字与引用" to CompanionSpace.SYNTHESIS,
        "生成研究地图" to CompanionSpace.SYNTHESIS,
        "继续成稿" to CompanionSpace.DRAFT,
        "写作诊断" to CompanionSpace.DRAFT,
        "双语对照" to CompanionSpace.DRAFT,
        "提交前复核" to CompanionSpace.REVIEW,
        "统计一致性核查" to CompanionSpace.REVIEW,
        "PDF 预检" to CompanionSpace.REVIEW,
        "连接模型" to CompanionSpace.MODELS,
    )

    fun route(input: String): CompanionSpace? {
        val text = input.trim()
        if (text.isEmpty()) return null
        for ((space, keywords) in rules) {
            if (keywords.any { text.contains(it, ignoreCase = true) }) return space
        }
        return null
    }

    /** A plain-language refusal used when the phrase does not match any local action. */
    const val UNRECOGNIZED_MESSAGE: String =
        "本地规则没有识别出对应的研究动作。可以试试：检索文献、摘录证据、裁决断言、重算数字与引用、生成研究地图、继续成稿、写作诊断、双语对照、提交前复核、统计一致性核查、PDF 预检或连接模型。"
}

/** Maps the project stage recorded in 案头 onto the research route for the stepper highlight. */
fun routeStepForStage(stage: String): CompanionSpace = when (stage) {
    "literature" -> CompanionSpace.DISCOVER
    "design", "data" -> CompanionSpace.READING
    "writing" -> CompanionSpace.DRAFT
    "done" -> CompanionSpace.REVIEW
    else -> CompanionSpace.DESK
}

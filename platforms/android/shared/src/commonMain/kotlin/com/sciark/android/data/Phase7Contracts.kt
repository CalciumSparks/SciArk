package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * Phase 7 (0.31.0) contracts mirroring Rust core: context usage estimate, three-layer auditable
 * memory, structured clarification questions, and local non-executable Markdown skills.
 */
@Serializable
data class ContextBreakdownDto(
    val system: Int = 0,
    val taskPrompt: Int = 0,
    val evidence: Int = 0,
    val history: Int = 0,
    val query: Int = 0,
    val outputBudget: Int = 0,
)

@Serializable
data class ContextEstimateDto(
    val schema: String = "sciark-context@1",
    val isEstimate: Boolean = true,
    val breakdown: ContextBreakdownDto = ContextBreakdownDto(),
    val estimatedTokens: Int = 0,
    val contextWindow: Int = 8192,
    val usagePercent: Double = 0.0,
    val status: String = "ok",
    val advice: List<String> = emptyList(),
)

@Serializable
data class MemoryEntryDto(
    val id: String = "",
    val projectId: String = "",
    val layer: String = "L1",
    val surface: String = "",
    val title: String = "",
    val content: String = "",
    val sourceRefs: List<String> = emptyList(),
    val fingerprint: String = "",
    val pinned: Boolean = false,
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class MemoryListDto(
    val projectId: String = "",
    val entries: List<MemoryEntryDto> = emptyList(),
    val count: Int = 0,
    val changed: Int = 0,
    val refreshed: Int = 0,
)

@Serializable
data class SkillRecordDto(
    val name: String = "",
    val description: String = "",
    val tags: List<String> = emptyList(),
    val allowedTools: List<String> = emptyList(),
    val body: String = "",
    val builtin: Boolean = false,
    val executable: Boolean = false,
)

@Serializable
data class SkillListDto(
    val schema: String = "sciark-skills@1",
    val skills: List<SkillRecordDto> = emptyList(),
    val count: Int = 0,
    val executable: Boolean = false,
)

@Serializable
data class ClarifyQuestionDto(
    val id: String = "",
    val question: String = "",
    val options: List<String> = emptyList(),
)

@Serializable
data class ClarifyResponseDto(
    val needClarification: Boolean = false,
    val questions: List<ClarifyQuestionDto> = emptyList(),
)

object Phase7Rules {
    private val SKILL_NAME_REGEX = Regex("^[a-z0-9][a-z0-9-]{0,63}$")

    fun isValidSkillName(name: String): Boolean = SKILL_NAME_REGEX.matches(name.trim())

    fun estimateContext(
        queryText: String,
        systemChars: Int = 500,
        evidenceChars: Int = 0,
        outputBudget: Int = 1024,
        contextWindow: Int = 8192,
    ): ContextEstimateDto {
        val window = if (contextWindow > 0) contextWindow else 8192
        val sysTok = kotlin.math.ceil(systemChars.coerceAtLeast(0) * 0.5).toInt()
        val evTok = kotlin.math.ceil(evidenceChars.coerceAtLeast(0) * 0.5).toInt()
        val qTok = if (queryText.isEmpty()) 0 else kotlin.math.ceil(
            queryText.sumOf { ch ->
                when {
                    ch in '\u4E00'..'\u9FFF' || ch in '\u3400'..'\u4DBF' -> 1.1
                    ch.isWhitespace() -> 0.15
                    else -> 0.25
                }
            }
        ).toInt().coerceAtLeast(1)
        val outTok = outputBudget.coerceAtLeast(0)
        val total = sysTok + evTok + qTok + outTok
        val pct = kotlin.math.round((total.toDouble() / window.toDouble()) * 1000.0) / 10.0
        val status = when {
            pct >= 100.0 -> "over_limit"
            pct >= 80.0 -> "near_limit"
            else -> "ok"
        }
        val advice = when (status) {
            "over_limit" -> listOf("估算总 tokens 已超出当前上下文窗口，请减少附加证据或拆分问题；系统不会自动截断。")
            "near_limit" -> listOf("估算用量接近上下文窗口（≥80%），建议精简选区。")
            else -> listOf("估算用量在安全范围内（估算值与服务商实际分词器可能存在偏差）。")
        }
        return ContextEstimateDto(
            breakdown = ContextBreakdownDto(system = sysTok, evidence = evTok, query = qTok, outputBudget = outTok),
            estimatedTokens = total,
            contextWindow = window,
            usagePercent = pct,
            status = status,
            advice = advice,
        )
    }
}

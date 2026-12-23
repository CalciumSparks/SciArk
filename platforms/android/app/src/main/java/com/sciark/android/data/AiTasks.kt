package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/**
 * Shared core 0.22 AI task contracts: ai.tasks.list / ai.tasks.prepare / ai.verify.
 * Core owns prompt assembly, evidence bounds, versioning and deterministic output guards.
 */
@Serializable
data class AiTaskInfo(
    val id: String = "",
    val version: String = "",
    val description: String = "",
    val temperature: Double = 0.0,
    val maxTokens: Int = 0,
    val output: String = "",
)

@Serializable
data class AiTasksListResult(
    val schema: String = "",
    val tasks: List<AiTaskInfo> = emptyList(),
    val guards: List<String> = emptyList(),
)

/** One evidence passage sent to an AI task; source is "abstract", "fulltext" or "evidence". */
@Serializable
data class AiEvidenceInput(
    val passageId: String,
    val paperId: String = "",
    val source: String = "",
    val text: String,
)

/** Inputs for the shared copilot.answer task (core bounds each excerpt and total evidence). */
@Serializable
data class CopilotAnswerInputs(
    val question: String,
    val researchQuestion: String = "",
    val evidence: List<AiEvidenceInput> = emptyList(),
)

/** Inputs for the shared copilot.explain task: sentence-level close reading, no whole-paper upload. */
@Serializable
data class CopilotExplainInputs(
    val sentence: String,
    val context: String = "",
    val background: String = "",
    val researchQuestion: String = "",
    val evidence: List<AiEvidenceInput> = emptyList(),
    /** 0.25：讲解类型 sentence（默认）| term | formula | figure | table。 */
    val kind: String = AiTaskContracts.EXPLAIN_KIND_SENTENCE,
    /** 0.25：可选的用户参考笔记（前置笔记），≤300 字；空串不发送。 */
    val referenceNote: String = "",
)

@Serializable
data class AiTaskPrepareParams(
    val taskId: String,
    val inputs: JsonObject,
)

@Serializable
data class AiTaskEgress(
    val totalChars: Int = 0,
    val evidenceCount: Int = 0,
    val evidenceChars: Int = 0,
    val hasFulltext: Boolean = false,
    val passageIds: List<String> = emptyList(),
    /** 0.25 copilot.explain：本次讲解类型（旧内核为空串，按原句处理）。 */
    val kind: String = "",
    /** 0.25 copilot.explain：本次出站参考笔记字数（未使用参考笔记时为 0）。 */
    val referenceNoteChars: Int = 0,
)

/** Result of ai.tasks.prepare: versioned prompt messages, generation limits and egress accounting. */
@Serializable
data class AiPreparedTask(
    val schema: String = "",
    val taskId: String = "",
    val version: String = "",
    val temperature: Double = 0.0,
    val maxTokens: Int = 0,
    val output: String = "",
    val messages: List<AiChatMessage> = emptyList(),
    val outputSchema: JsonElement? = null,
    val egress: AiTaskEgress = AiTaskEgress(),
)

@Serializable
data class CopilotAnswerVerifyPayload(
    val answer: String,
    val evidenceIds: List<String>,
)

@Serializable
data class AiVerifyParams(
    val taskId: String,
    val payload: JsonObject,
)

@Serializable
data class AiVerifyViolation(
    val code: String = "",
    val detail: String = "",
)

/** Result of ai.verify: deterministic citation / fidelity check. */
@Serializable
data class AiVerifyResult(
    val taskId: String = "",
    val ok: Boolean = false,
    val citations: List<Int> = emptyList(),
    val invalidCitations: List<String> = emptyList(),
    val violations: List<AiVerifyViolation> = emptyList(),
    /** 0.23：literature.expand / literature.rank 的中文修复建议；空列表表示旧内核未提供。 */
    val suggestions: List<String> = emptyList(),
)

object AiTaskContracts {
    const val TASK_COPILOT_ANSWER: String = "copilot.answer"
    const val TASK_COPILOT_EXPLAIN: String = "copilot.explain"
    const val TASK_LITERATURE_EXPAND: String = "literature.expand"
    const val TASK_LITERATURE_RANK: String = "literature.rank"
    const val SCHEMA_TASKS: String = "sciark-ai-tasks@1"
    const val MIN_EXPLAIN_SENTENCE_CHARS: Int = 4
    const val MAX_EXPLAIN_SENTENCE_CHARS: Int = 1200
    const val MAX_EXPLAIN_CONTEXT_CHARS: Int = 1600
    const val MAX_EXPLAIN_BACKGROUND_CHARS: Int = 300
    const val MAX_EXPLAIN_REFERENCE_NOTE_CHARS: Int = 300

    /** 0.25：copilot.explain 的讲解类型；首项为默认值。 */
    const val EXPLAIN_KIND_SENTENCE: String = "sentence"
    const val EXPLAIN_KIND_TERM: String = "term"
    const val EXPLAIN_KIND_FORMULA: String = "formula"
    const val EXPLAIN_KIND_FIGURE: String = "figure"
    const val EXPLAIN_KIND_TABLE: String = "table"
    val EXPLAIN_KINDS: List<String> = listOf(
        EXPLAIN_KIND_SENTENCE,
        EXPLAIN_KIND_TERM,
        EXPLAIN_KIND_FORMULA,
        EXPLAIN_KIND_FIGURE,
        EXPLAIN_KIND_TABLE,
    )

    fun isExplainKind(kind: String): Boolean = kind.trim().lowercase() in EXPLAIN_KINDS

    /** Map search hits to the evidence inputs expected by core; order defines [P1], [P2], ... */
    fun evidenceFromHits(hits: List<SearchHit>): List<AiEvidenceInput> = hits.map { hit ->
        AiEvidenceInput(
            passageId = hit.passageId.trim(),
            paperId = hit.paperId.trim(),
            source = hit.sourceType.trim(),
            text = hit.text,
        )
    }
}

/** Pure formatting helpers for the Copilot streaming / verification UI. */
object CopilotVerificationRules {
    const val STOPPED_MARKER: String = "（已停止生成，未完成引用校验）"

    /** Keep partial model text intact and mark it clearly as stopped before verification ran. */
    fun stoppedAnswer(partial: String): String {
        val base = partial.trimEnd()
        return if (base.isEmpty()) STOPPED_MARKER else base + "\n\n" + STOPPED_MARKER
    }

    /** Human-readable verification summary shown in CopilotDialog. */
    fun statusSummary(result: AiVerifyResult): String {
        val isExplain = result.taskId == AiTaskContracts.TASK_COPILOT_EXPLAIN
        if (result.ok) {
            if (result.citations.isEmpty()) {
                return if (isExplain) "精讲校验通过：已包含三档解释与三问结构。" else "引用校验通过。"
            }
            val refs = result.citations.joinToString(" ") { "[P$it]" }
            return (if (isExplain) "精讲校验通过：已验证" else "引用校验通过：已验证") +
                " ${result.citations.size} 条引用（$refs）。"
        }
        val parts = mutableListOf<String>()
        val missing = result.violations.any { it.code == "missing_citation" } ||
            (result.citations.isEmpty() && result.invalidCitations.isEmpty() &&
                result.violations.none { it.code == "missing_section" || it.code == "missing_part" })
        if (missing) parts += "缺少 [P#] 引用"
        if (result.invalidCitations.isNotEmpty()) {
            parts += "无效引用 ${result.invalidCitations.joinToString(" ")}"
        }
        result.violations.filter { it.code == "missing_section" }.forEach { parts += "缺少小节${it.detail}" }
        result.violations.filter { it.code == "missing_part" }.forEach { parts += "缺少部分「${it.detail}」" }
        if (parts.isEmpty()) {
            parts += if (result.violations.isNotEmpty()) {
                result.violations.joinToString("；") { "${it.code}: ${it.detail}" }
            } else {
                "未通过引用校验"
            }
        }
        return (if (isExplain) "精讲校验未通过：" else "引用校验未通过：") + "${parts.joinToString("；")}。"
    }
}

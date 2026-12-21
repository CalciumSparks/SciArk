package com.sciark.android.data

/** One bounded, numbered source passage included in a Copilot request. */
data class CopilotPassage(
    val marker: String,
    val hit: SearchHit,
    val text: String,
    val truncated: Boolean,
)

data class CopilotPrompt(
    val question: String,
    val passages: List<CopilotPassage>,
    val messages: List<AiChatMessage>,
    val totalChars: Int,
)

/**
 * Pure prompt assembly and citation parsing for the companion Copilot.
 * Only the user's question plus a bounded number/chars of project passages ever leave the device.
 */
object CopilotRules {
    const val MAX_PASSAGES: Int = 5
    const val MAX_CHARS_PER_PASSAGE: Int = 1200
    const val MAX_TOTAL_PASSAGE_CHARS: Int = 5000
    const val MAX_QUESTION_CHARS: Int = 1000
    const val MAX_DISPLAY_ANSWER_CHARS: Int = 12000

    const val SYSTEM_PROMPT: String =
        "你是 SciArk 的研究问答助手。只能依据用户消息中编号 [S1]、[S2]… 的原文段落回答问题，不得引用外部知识或编造证据。" +
            "请用中文简洁回答；每个依赖原文的论断后标注对应编号（如 [S1]）；如果段落不足以回答，请明确说明证据不足。" +
            "不要输出与问题无关的寒暄。"

    fun buildPrompt(
        question: String,
        hits: List<SearchHit>,
        maxPassages: Int = MAX_PASSAGES,
        maxCharsPerPassage: Int = MAX_CHARS_PER_PASSAGE,
        maxTotalChars: Int = MAX_TOTAL_PASSAGE_CHARS,
    ): CopilotPrompt? {
        val cleanQuestion = question.trim().take(MAX_QUESTION_CHARS)
        if (cleanQuestion.isEmpty()) return null
        val passages = mutableListOf<CopilotPassage>()
        var used = 0
        for (hit in hits) {
            if (passages.size >= maxPassages.coerceAtLeast(1)) break
            val remainingTotal = maxTotalChars - used
            if (remainingTotal <= 0) break
            val raw = hit.text.trim()
            if (raw.isEmpty()) continue
            val allowed = minOf(maxCharsPerPassage.coerceAtLeast(1), remainingTotal)
            val text = if (raw.length > allowed) raw.take(allowed) else raw
            val marker = "S" + (passages.size + 1)
            passages += CopilotPassage(
                marker = marker,
                hit = hit,
                text = text,
                truncated = text.length < raw.length,
            )
            used += text.length
        }
        if (passages.isEmpty()) return null
        val sourceLines = passages.joinToString("\n\n") { passage ->
            val hit = passage.hit
            val source = listOfNotNull(
                hit.sourceType.takeIf { it.isNotBlank() },
                hit.paperId.takeIf { it.isNotBlank() }?.let { "paper $it" },
                "段落 #${hit.ordinal}",
                hit.locator?.toString()?.takeIf { it.isNotBlank() && it != "null" }?.take(160),
            ).joinToString(" · ")
            "[S${passage.marker.drop(1)}] $source\n${passage.text}" +
                if (passage.truncated) "\n（段落已截断）" else ""
        }
        val user = "问题：\n$cleanQuestion\n\n项目原文段落（共 ${passages.size} 条）：\n$sourceLines\n\n" +
            "请基于以上段落回答，并用 [S编号] 标注引用；证据不足时直接说明。"
        return CopilotPrompt(
            question = cleanQuestion,
            passages = passages,
            messages = listOf(
                AiChatMessage(role = "system", content = SYSTEM_PROMPT),
                AiChatMessage(role = "user", content = user),
            ),
            totalChars = used,
        )
    }

    /** 1-based source indexes actually cited with a valid [S#] marker in the answer. */
    fun citedSourceNumbers(answer: String, sourceCount: Int): Set<Int> {
        if (sourceCount <= 0) return emptySet()
        val pattern = Regex("\\[S(\\d+)\\]")
        return pattern.findAll(answer)
            .mapNotNull { match -> match.groupValues.getOrNull(1)?.toIntOrNull() }
            .filter { it in 1..sourceCount }
            .toSet()
    }

    fun displayAnswer(answer: String): String {
        val trimmed = answer.trim()
        return if (trimmed.length > MAX_DISPLAY_ANSWER_CHARS) {
            trimmed.take(MAX_DISPLAY_ANSWER_CHARS) + "\n…（回答已截断显示）"
        } else {
            trimmed
        }
    }
}

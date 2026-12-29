package com.sciark.android.data

/** Counts of sensitive spans detected in one outbound AI request. */
data class RedactionSummary(
    val email: Int = 0,
    val phone: Int = 0,
    val idCard: Int = 0,
    val ip: Int = 0,
) {
    val total: Int get() = email + phone + idCard + ip
    val hasAny: Boolean get() = total > 0

    /** One-line description shown in the egress confirmation dialog. */
    fun describe(): String = if (total == 0) {
        "未检测到需要脱敏的邮箱、手机号、证件号或 IP。"
    } else {
        "发送前脱敏：将替换 $total 处（邮箱 $email / 手机号 $phone / 证件号 $idCard / IP $ip）。"
    }
}

data class RedactionOutcome(
    val messages: List<AiChatMessage>,
    val summary: RedactionSummary,
)

/**
 * Deterministic, local-only redaction applied to outbound AI messages (0.23, inspired by 研序).
 *
 * The replacement map lives only in memory for the duration of one send; nothing is written
 * to disk or sent anywhere. Auto-detection is deliberately conservative and users still need
 * to review the egress confirmation before sending (names, institutions and project names
 * are not guessed).
 */
object RedactionRules {
    private val emailRegex = Regex("[A-Za-z0-9._%+\\-]+@[A-Za-z0-9.\\-]+\\.[A-Za-z]{2,}")
    private val idCardRegex = Regex("(?<![0-9A-Za-z])\\d{17}[0-9Xx](?![0-9A-Za-z])")
    private val phoneRegex = Regex("(?<!\\d)1[3-9]\\d{9}(?!\\d)")
    private val ipRegex = Regex(
        "(?<!\\d)(?:(?:25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)\\.){3}(?:25[0-5]|2[0-4]\\d|1\\d\\d|[1-9]?\\d)(?!\\d)",
    )

    /** Redact one text block; numbering restarts for each call. */
    fun redactText(text: String): Pair<String, RedactionSummary> {
        val outcome = redactMessages(listOf(AiChatMessage(role = "user", content = text)))
        return outcome.messages.single().content to outcome.summary
    }

    /** Count what would be redacted without exposing the redacted text. */
    fun summaryFor(messages: List<AiChatMessage>): RedactionSummary = redactMessages(messages).summary

    /**
     * Redact every message while sharing one placeholder map, so the same email or phone
     * number receives the same numbered placeholder across system/user messages.
     */
    fun redactMessages(messages: List<AiChatMessage>): RedactionOutcome {
        val state = State()
        val redacted = messages.map { message ->
            var content = message.content
            content = apply(content, emailRegex, "email", "邮箱", state) { state.email++ }
            content = apply(content, idCardRegex, "idCard", "证件号", state) { state.idCard++ }
            content = apply(content, phoneRegex, "phone", "手机号", state) { state.phone++ }
            content = apply(content, ipRegex, "ip", "IP", state) { state.ip++ }
            message.copy(content = content)
        }
        return RedactionOutcome(
            messages = redacted,
            summary = RedactionSummary(
                email = state.email,
                phone = state.phone,
                idCard = state.idCard,
                ip = state.ip,
            ),
        )
    }

    private class State {
        val placeholders: MutableMap<String, String> = mutableMapOf()
        var email: Int = 0
        var phone: Int = 0
        var idCard: Int = 0
        var ip: Int = 0
        var emailSeq: Int = 0
        var phoneSeq: Int = 0
        var idCardSeq: Int = 0
        var ipSeq: Int = 0
    }

    private fun apply(
        text: String,
        regex: Regex,
        key: String,
        label: String,
        state: State,
        count: () -> Unit,
    ): String = regex.replace(text) { match ->
        count()
        state.placeholders.getOrPut("$key:${match.value}") {
            val seq = when (key) {
                "email" -> ++state.emailSeq
                "idCard" -> ++state.idCardSeq
                "phone" -> ++state.phoneSeq
                else -> ++state.ipSeq
            }
            "[$label$seq]"
        }
    }
}

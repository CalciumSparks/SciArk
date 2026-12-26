package com.sciark.android.data

import kotlinx.serialization.Serializable

/** Phase 13 (0.37.0) contracts: chat sessions, paper merge, redaction rules, print HTML. */
@Serializable
data class ChatSessionDto(
    val id: String = "",
    val projectId: String = "",
    val title: String = "",
    val mode: String = "answer",
)

object Phase13Rules {
    const val MAX_REDACTION_TERMS = 200

    fun isValidSessionMode(mode: String): Boolean =
        mode.trim().lowercase() in setOf("answer", "explain")
}

package com.sciark.android.data

import kotlinx.serialization.Serializable

/** Phase 10 (0.34.0) contracts: screening/PRISMA, deliverables export, and deterministic LaTeX lint. */
@Serializable
data class ScreeningDecisionDto(
    val id: String = "",
    val projectId: String = "",
    val paperKey: String = "",
    val title: String = "",
    val authors: String = "",
    val year: String = "",
    val doi: String = "",
    val source: String = "",
    val stage: String = "title_abstract",
    val decision: String = "maybe",
    val reason: String = "",
    val notes: String = "",
)

@Serializable
data class DeliverableTemplateDto(
    val kind: String = "",
    val title: String = "",
    val formats: List<String> = emptyList(),
)

@Serializable
data class LatexLintFindingDto(
    val rule: String = "",
    val severity: String = "warn",
    val line: Int = 1,
    val message: String = "",
)

object Phase10Rules {
    fun isValidStage(stage: String): Boolean =
        stage.trim().lowercase() in setOf("title_abstract", "fulltext")

    fun isValidDecision(decision: String): Boolean =
        decision.trim().lowercase() in setOf("include", "exclude", "maybe")

    fun isValidDeliverableKind(kind: String): Boolean =
        kind.trim().lowercase() in setOf(
            "research-report",
            "policy-brief",
            "systematic-review",
            "response-letter",
            "evidence-table",
            "submission-pack",
        )
}

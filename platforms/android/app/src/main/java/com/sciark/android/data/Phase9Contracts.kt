package com.sciark.android.data

import kotlinx.serialization.Serializable

/** Phase 9 (0.33.0) contracts: research plan items, trace replay, and figure pack revisions. */
@Serializable
data class PlanItemDto(
    val id: String = "",
    val projectId: String = "",
    val kind: String = "task",
    val title: String = "",
    val dueAt: String = "",
    val status: String = "open",
    val linkedTarget: String = "",
    val notes: String = "",
)

@Serializable
data class FigureRevisionDto(
    val id: String = "",
    val projectId: String = "",
    val figureId: String = "",
    val version: Int = 1,
    val item: String = "",
    val anchor: String = "",
    val status: String = "open",
)

object Phase9Rules {
    fun isValidPlanKind(kind: String): Boolean =
        kind.trim().lowercase() in setOf("task", "milestone", "reminder", "review_due")

    fun isValidRevisionStatus(status: String): Boolean =
        status.trim().lowercase() in setOf("open", "done", "dismissed")
}

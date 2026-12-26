package com.sciark.android.data

import kotlinx.serialization.Serializable

/** Phase 11 (0.35.0) contracts: SRS practice cards and block-level note edit suggestions. */
@Serializable
data class PracticeCardDto(
    val id: String = "",
    val projectId: String = "",
    val sourceType: String = "",
    val sourceId: String = "",
    val front: String = "",
    val back: String = "",
    val dueAt: String = "",
    val intervalDays: Int = 1,
    val ease: Double = 2.5,
    val lapses: Int = 0,
    val sourceStale: Boolean = false,
)

object Phase11Rules {
    fun isValidRating(rating: String): Boolean =
        rating.trim().lowercase() in setOf("again", "hard", "good", "easy", "1", "2", "3", "4")
}

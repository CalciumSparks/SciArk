package com.sciark.android.data

/** Phase 20 (0.44.0): E2EE sync conflict resolution choices. */
object Phase20Rules {
    fun isValidConflictChoice(choice: String): Boolean =
        choice.trim().lowercase() in setOf("keep_local", "accept_remote", "keep_both")
}

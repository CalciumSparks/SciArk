package com.sciark.android.data

/** Phase 15 (0.39.0) contracts: privacy scan/audit, db health/backup, and local shares. */
object Phase15Rules {
    fun isValidShareScope(scope: String): Boolean =
        scope.trim().lowercase() in setOf("draft", "evidence", "notes", "review")
}

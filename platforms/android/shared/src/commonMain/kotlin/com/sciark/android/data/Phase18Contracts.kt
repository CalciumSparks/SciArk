package com.sciark.android.data

/** Phase 18 (0.42.0): verifiable extraction table cell statuses. */
object Phase18Rules {
    fun isValidCellStatus(status: String): Boolean =
        status.trim().lowercase() in setOf("extracted", "not_reported", "ambiguous")
}

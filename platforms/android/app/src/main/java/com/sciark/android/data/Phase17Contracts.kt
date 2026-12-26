package com.sciark.android.data

/** Phase 17 (0.41.0): PDF parser adapter registry and normalized bbox anchor validation. */
object Phase17Rules {
    fun isValidParserId(id: String): Boolean =
        id.trim().lowercase() in setOf(
            "lopdf-builtin",
            "docling-local",
            "mineru-local",
            "paddleocr-local",
        )

    fun isValidNormalizedBbox(x0: Double, y0: Double, x1: Double, y1: Double): Boolean =
        x0 in 0.0..1.0 && y0 in 0.0..1.0 && x1 in 0.0..1.0 && y1 in 0.0..1.0 && x1 >= x0 && y1 >= y0
}

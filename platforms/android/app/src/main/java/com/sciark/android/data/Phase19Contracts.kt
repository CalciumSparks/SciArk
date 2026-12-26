package com.sciark.android.data

/** Phase 19 (0.43.0): CSL 1.0 style identifiers including GB/T 7714-2015. */
object Phase19Rules {
    fun isValidCslStyle(styleId: String): Boolean =
        styleId.trim().lowercase() in setOf(
            "gb-t-7714-2015-numeric",
            "gb-t-7714-2015-author-date",
            "apa-7th",
            "ieee",
            "nature",
            "mla-9th",
        )
}

package com.sciark.android.data

/** Phase 14 (0.38.0) contracts: multi-style references, export formats, and letter kinds. */
object Phase14Rules {
    fun isValidCitationStyle(style: String): Boolean =
        style.trim().lowercase() in setOf(
            "numeric-brackets",
            "author-date-apa",
            "gb-t-7714",
            "ieee",
            "mla-9",
        )

    fun isValidExportFormat(format: String): Boolean =
        format.trim().lowercase() in setOf("markdown", "html", "latex", "docx")

    fun isValidLetterKind(kind: String): Boolean =
        kind.trim().lowercase() in setOf("cover", "rebuttal")
}

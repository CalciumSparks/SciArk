package com.sciark.android.data

/** Word count helper matching core 0.4口径 (pure Kotlin multiplatform). */
object WritingText {
    fun wordCount(text: String): Int {
        var count = 0
        var inLatinWord = false
        for (ch in text) {
            when {
                isCjk(ch) -> {
                    count += 1
                    inLatinWord = false
                }

                ch.isLetterOrDigit() -> {
                    if (!inLatinWord) count += 1
                    inLatinWord = true
                }

                ch == '\'' || ch == '’' || ch == '-' -> Unit

                else -> inLatinWord = false
            }
        }
        return count
    }

    private fun isCjk(ch: Char): Boolean {
        val code = ch.code
        return code in 0x3400..0x4DBF ||
            code in 0x4E00..0x9FFF ||
            code in 0xF900..0xFAFF ||
            code in 0x3040..0x30FF
    }
}

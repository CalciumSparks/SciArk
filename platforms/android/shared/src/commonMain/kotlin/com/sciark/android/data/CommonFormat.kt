package com.sciark.android.data

import kotlin.math.roundToLong

/** Pure Kotlin fixed-decimal formatter (avoids `java.lang.String.format` and `java.util.Locale`). */
internal fun formatFixed(value: Double, decimals: Int): String {
    var scale = 1L
    repeat(decimals) { scale *= 10L }
    val scaled = (value * scale).roundToLong()
    val sign = if (scaled < 0L) "-" else ""
    val abs = if (scaled < 0L) -scaled else scaled
    val intPart = abs / scale
    val fracPart = (abs % scale).toString().padStart(decimals, '0')
    return "$sign$intPart.$fracPart"
}

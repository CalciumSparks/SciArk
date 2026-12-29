package com.sciark.android.ui

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val updatedAtFormatter = DateTimeFormatter.ofPattern("yyyy.MM.dd")

actual fun formatUpdatedAt(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    val instant = runCatching { Instant.parse(iso) }.getOrNull() ?: return iso.take(10)
    val zone = ZoneId.systemDefault()
    val date = instant.atZone(zone).toLocalDate()
    val today = LocalDate.now(zone)
    return when {
        date == today -> "今天"
        date == today.minusDays(1) -> "昨天"
        else -> date.format(updatedAtFormatter)
    }
}

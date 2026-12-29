package com.sciark.android.data

import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale

private val UTC_MILLIS: DateTimeFormatter =
    DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.ROOT).withZone(ZoneOffset.UTC)

actual fun currentUtcIso(): String = Instant.now().toString()

actual fun currentLocalDayStartUtcIso(): String {
    val zone = ZoneId.systemDefault()
    return UTC_MILLIS.format(Instant.now().atZone(zone).toLocalDate().atStartOfDay(zone).toInstant())
}

/** JVM/Android overload used by unit tests with an explicit clock and timezone. */
fun AiUsageRules.localDayStartUtcIso(now: Instant, zone: ZoneId = ZoneId.systemDefault()): String {
    val localStart = now.atZone(zone).toLocalDate().atStartOfDay(zone).toInstant()
    return UTC_MILLIS.format(localStart)
}

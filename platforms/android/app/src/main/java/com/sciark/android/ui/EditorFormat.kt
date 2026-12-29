package com.sciark.android.ui

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val editorTimeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** 诊断/建议时间；解析失败时退回截断的 ISO 文本，不伪造时间。 */
fun editorTime(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(editorTimeFormatter)
        ?: iso.take(16).replace('T', ' ')
}

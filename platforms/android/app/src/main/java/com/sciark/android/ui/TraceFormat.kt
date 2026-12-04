package com.sciark.android.ui

import com.sciark.android.data.ConnectorSpec
import com.sciark.android.data.TraceEntry
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

private val traceTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** 连接器调用模式的中文标签；未知模式原样返回，避免猜测语义。 */
fun connectorModeLabel(mode: String): String = when (mode) {
    "read_only" -> "只读"
    "external_open" -> "外部打开"
    "external_manual" -> "手动外部"
    "user_confirmed" -> "需确认"
    "user_confirmed_upload" -> "确认后上传"
    "local" -> "本机"
    else -> mode
}

/** 打开连接器前是否还需要用户操作：需要确认 / 需要账户。 */
fun connectorRequirement(connector: ConnectorSpec): String {
    val parts = buildList {
        if (connector.requiresConfirmation) add("需确认")
        if (connector.requiresAccount) add("需账户")
    }
    return if (parts.isEmpty()) "无需确认" else parts.joinToString(" · ")
}

/** 能力线标签，与内核 `lines` 字段一致（如 `ft`/`an`）。 */
fun connectorLineLabel(connector: ConnectorSpec): String =
    if (connector.lines.isEmpty()) "未标注" else connector.lines.joinToString(" · ")

/** 运行与连接器事件的状态标签。 */
fun traceStatusLabel(status: String): String = when (status) {
    "succeeded", "ok" -> "成功"
    "running" -> "进行中"
    "failed" -> "失败"
    "cancelled" -> "已取消"
    "skipped" -> "跳过"
    "queued" -> "排队中"
    else -> status
}

/** 时间线条目类型：run 为「运行」，其余按「连接器」展示。 */
fun traceTypeLabel(entryType: String): String = if (entryType == "run") "运行" else "连接器"

/** 时间线摘要：`运行 · 12-04 20:31 · 9f3c1a2e`。 */
fun traceEntryMeta(entry: TraceEntry): String {
    val at = runCatching { Instant.parse(entry.at) }.getOrNull()?.let { instant ->
        instant.atZone(ZoneId.systemDefault()).format(traceTimeFormatter)
    } ?: entry.at.take(16).replace('T', ' ')
    val ref = entry.refId.take(8)
    return listOf(traceTypeLabel(entry.entryType), at, ref)
        .filter { it.isNotBlank() }
        .joinToString(" · ")
}

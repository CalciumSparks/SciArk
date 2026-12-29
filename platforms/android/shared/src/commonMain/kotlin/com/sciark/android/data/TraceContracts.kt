package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M6：内核内置的外部工具连接器目录（`connector.registry`）。
 *
 * `lines` 是连接器服务的能力线标签（如 `ft`/`an`），不是“行数”；早期页面按整数
 * 解码会得到 `invalid type: sequence, expected u32`，这里保持字符串数组。
 */
@Serializable
data class ConnectorSpec(
    val id: String,
    val name: String,
    val kind: String = "",
    val mode: String = "",
    val requiresConfirmation: Boolean = false,
    val requiresAccount: Boolean = false,
    val lines: List<String> = emptyList(),
    val boundary: String = "",
)

@Serializable
data class ConnectorRegistryResult(
    val schema: String = "",
    val connectors: List<ConnectorSpec> = emptyList(),
)

/** `trace.timeline` 的一条记录：运行（run）或连接器事件（connector）。 */
@Serializable
data class TraceEntry(
    val entryType: String = "",
    val at: String = "",
    val refId: String = "",
    val title: String = "",
    val status: String = "",
)

@Serializable
data class TraceTimelineResult(
    val projectId: String = "",
    val entries: List<TraceEntry> = emptyList(),
)

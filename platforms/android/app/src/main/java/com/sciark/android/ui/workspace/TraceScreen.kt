package com.sciark.android.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ConnectorSpec
import com.sciark.android.data.TraceEntry
import com.sciark.android.ui.TraceUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.connectorLineLabel
import com.sciark.android.ui.connectorModeLabel
import com.sciark.android.ui.connectorRequirement
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.traceEntryMeta
import com.sciark.android.ui.traceStatusLabel

/**
 * M6 连接器与轨迹（只读）。
 *
 * 数据只来自 `connector.registry` 与 `trace.timeline`：前者是内核编译期注册的静态
 * 目录，后者是本课题已有的运行与连接器事件。页面不启动运行、不记录事件，也不会
 * 打开任何外部工具或上传文件。
 */
@Composable
fun TraceScreen(trace: TraceUiState, onRefresh: () -> Unit) {
    SectionHeader(
        index = "M6",
        title = "连接器与轨迹",
        description = "内核内置的外部工具连接器，以及本课题的运行与连接器事件时间线。只读，不发起外部调用。",
    )
    Spacer(Modifier.height(10.dp))

    if (trace.error != null && !trace.loading) {
        ErrorNotice(
            message = trace.error,
            onRetry = onRefresh,
            title = "读取连接器目录或时间线失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "目录与时间线",
                style = MaterialTheme.typography.titleMedium,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRefresh, enabled = !trace.loading) {
                Text(if (trace.loading) "读取中…" else "刷新", style = MaterialTheme.typography.labelLarge)
            }
        }
        Text(
            text = trace.countsLabel,
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (trace.loading && !trace.loaded) {
            Spacer(Modifier.height(6.dp))
            NoteLine("正在读取连接器目录与时间线…")
        }
    }

    Spacer(Modifier.height(12.dp))
    SectionCard {
        Text(
            text = "内置连接器",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "静态目录：只登记工具与边界，不代表已经联网调用。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (trace.connectors.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(if (trace.loaded) "内核没有返回连接器目录。" else "连接器目录尚未读取。")
        } else {
            Spacer(Modifier.height(8.dp))
            trace.connectors.forEachIndexed { index, connector ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                ConnectorRow(connector)
            }
        }
    }

    Spacer(Modifier.height(12.dp))
    SectionCard {
        Text(
            text = "课题时间线",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "运行与连接器事件合并，最新在前；只记录摘要与状态，不保存正文。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (trace.entries.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (trace.loaded) {
                    "这个课题还没有记录任何运行或连接器事件。"
                } else {
                    "时间线尚未读取。"
                },
            )
        } else {
            Spacer(Modifier.height(8.dp))
            trace.entries.forEachIndexed { index, entry ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 9.dp))
                }
                TimelineRow(entry)
            }
        }
    }

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：Android 不创建运行、不记录连接器事件，也不会打开外部工具或上传文件。需要确认的工具在桌面端显式授权后才可能被调用。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun ConnectorRow(connector: ConnectorSpec) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = connector.name,
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = connectorModeLabel(connector.mode),
                container = if (connector.requiresAccount || connector.requiresConfirmation) GoldSoft else PineSoft,
                contentColor = if (connector.requiresAccount || connector.requiresConfirmation) Rust else Pine,
            )
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = "${connector.id} · ${connectorLineLabel(connector)} · ${connectorRequirement(connector)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (connector.boundary.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = connector.boundary,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
    }
}

@Composable
private fun TimelineRow(entry: TraceEntry) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = entry.title.ifBlank { "未命名记录" },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
            )
            Spacer(Modifier.height(3.dp))
            Text(
                text = traceEntryMeta(entry),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.width(2.dp))
        Pill(
            text = traceStatusLabel(entry.status),
            container = statusContainer(entry.status),
            contentColor = statusContent(entry.status),
        )
    }
}

private fun statusContainer(status: String) = when (status) {
    "succeeded", "ok" -> PineSoft
    "failed" -> RustSoft
    else -> GoldSoft
}

private fun statusContent(status: String) = when (status) {
    "succeeded", "ok" -> Pine
    "failed" -> Rust
    else -> Muted
}

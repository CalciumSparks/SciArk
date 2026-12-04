package com.sciark.android.ui.workspace

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.sciark.android.data.FullTextAttempt
import com.sciark.android.data.FullTextRecord
import com.sciark.android.data.FullTextSourceCapability
import com.sciark.android.ui.FullTextUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.fullTextAccessLabel
import com.sciark.android.ui.fullTextAttemptLine
import com.sciark.android.ui.fullTextRecordMeta
import com.sciark.android.ui.fullTextSourceMeta
import com.sciark.android.ui.fullTextStateLabel
import com.sciark.android.ui.fullTextTime
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/**
 * M7 全文获取（只读）。
 *
 * 数据只来自 `fulltext.capabilities` / `fulltext.list` / `fulltext.get` /
 * `fulltext.attempts`：能力矩阵是内核编译期登记的静态目录，记录是桌面端抓取后向本机
 * 同步的结果。页面不触发下载、不写校验结果、不归档全文。
 */
@Composable
fun FullTextScreen(
    state: FullTextUiState,
    onRefresh: () -> Unit,
    onSelectPaper: (String) -> Unit,
) {
    SectionHeader(
        index = "M7",
        title = "全文获取",
        description = "只读：抓取、校验与归档在桌面端完成；这里查看能力矩阵与已有记录。",
    )
    Spacer(Modifier.height(10.dp))

    if (state.error != null && !state.loading) {
        ErrorNotice(
            message = state.error,
            onRetry = onRefresh,
            title = "读取全文能力或记录失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    val fullCount = state.sources.count { it.access.trim().lowercase() == "full" }
    val hybridCount = state.sources.count { it.access.trim().lowercase() == "hybrid" }
    val metadataCount = state.sources.count { it.access.trim().lowercase() == "metadata" }

    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "能力与记录",
                style = MaterialTheme.typography.titleMedium,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRefresh, enabled = !state.loading) {
                Text(if (state.loading) "读取中…" else "刷新", style = MaterialTheme.typography.labelLarge)
            }
        }
        Text(
            text = "开放全文 $fullCount · 混合 $hybridCount · 仅题录 $metadataCount · 至少 ${state.minChars} 字",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.schema.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = "schema：${state.schema}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (state.loading && !state.loaded) {
            Spacer(Modifier.height(6.dp))
            NoteLine("正在读取全文能力与记录…")
        }
    }

    Spacer(Modifier.height(12.dp))
    SectionCard {
        Text(
            text = "来源能力矩阵",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "静态目录：只登记访问级别与获取方式，不代表已经下载。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.sources.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(if (state.loaded) "内核没有返回全文来源。" else "来源矩阵尚未读取。")
        } else {
            Spacer(Modifier.height(8.dp))
            state.sources.forEachIndexed { index, source ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                SourceRow(source)
            }
        }
    }

    Spacer(Modifier.height(12.dp))
    SectionCard {
        Text(
            text = "本课题记录",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "由桌面端抓取并向本机同步；按更新时间倒序，点一行查看抓取尝试。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.records.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (state.loaded) {
                    "这个课题还没有任何全文记录。"
                } else {
                    "全文记录尚未读取。"
                },
            )
        } else {
            Spacer(Modifier.height(8.dp))
            state.records.forEachIndexed { index, record ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                val selected = record.paperId == state.selectedPaperId
                RecordRow(
                    record = record,
                    selected = selected,
                    attempts = if (selected) state.attempts else emptyList(),
                    selectionLoading = state.loading,
                    onSelect = { onSelectPaper(record.paperId) },
                )
            }
        }
    }

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：Android 不触发下载、不写校验结果、不归档全文；需要抓取或重试请在桌面端完成。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun SourceRow(source: FullTextSourceCapability) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = source.name.ifBlank { source.id.ifBlank { "未命名来源" } },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = fullTextAccessLabel(source.access),
                container = accessContainer(source.access),
                contentColor = accessContent(source.access),
            )
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = fullTextSourceMeta(source),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (source.note.isNotBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = source.note,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
    }
}

@Composable
private fun RecordRow(
    record: FullTextRecord,
    selected: Boolean,
    attempts: List<FullTextAttempt>,
    selectionLoading: Boolean,
    onSelect: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onSelect),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = record.paperId.take(8).ifBlank { "未知文献" },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = fullTextStateLabel(record.state),
                container = recordStateContainer(record.state),
                contentColor = recordStateContent(record.state),
            )
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = fullTextRecordMeta(record),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (record.errorCode.isNotBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = "错误码 ${record.errorCode}",
                style = MaterialTheme.typography.labelSmall,
                color = Rust,
            )
        }
        if (record.errorMessage.isNotBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = record.errorMessage,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
        if (selected) {
            Spacer(Modifier.height(8.dp))
            Text(
                text = "抓取尝试",
                style = MaterialTheme.typography.labelLarge,
                color = PineDeep,
            )
            if (attempts.isEmpty()) {
                Spacer(Modifier.height(4.dp))
                NoteLine(
                    if (selectionLoading) "正在读取尝试记录…" else "这篇文献还没有抓取尝试。",
                )
            } else {
                Spacer(Modifier.height(4.dp))
                attempts.forEachIndexed { index, attempt ->
                    if (index > 0) {
                        HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 7.dp))
                    }
                    Text(
                        text = "${fullTextAttemptLine(attempt)} · ${fullTextTime(attempt.createdAt)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                    )
                }
            }
        }
    }
}

private fun recordStateContainer(state: String) = when (state.trim().lowercase()) {
    "parsed" -> PineSoft
    "failed" -> RustSoft
    else -> GoldSoft
}

private fun recordStateContent(state: String) = when (state.trim().lowercase()) {
    "parsed" -> Pine
    "failed", "needs_manual" -> Rust
    else -> Muted
}

private fun accessContainer(access: String) = when (access.trim().lowercase()) {
    "full" -> PineSoft
    else -> GoldSoft
}

private fun accessContent(access: String) = when (access.trim().lowercase()) {
    "full" -> Pine
    "hybrid" -> Rust
    else -> Muted
}

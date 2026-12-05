package com.sciark.android.ui.workspace

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.VcsCommitEntry
import com.sciark.android.data.VcsEvent
import com.sciark.android.data.VcsStatus
import com.sciark.android.ui.VcsUiState
import com.sciark.android.ui.commitMeta
import com.sciark.android.ui.components.DetailRow
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.statusBranchHead
import com.sciark.android.ui.statusDetail
import com.sciark.android.ui.statusHeadCommit
import com.sciark.android.ui.statusHeadline
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.vcsEventKind
import com.sciark.android.ui.vcsTime

/**
 * M10 GV-1 版本历史（只读）。
 *
 * 数据只来自 `vcs.status` / `vcs.log` / `vcs.events`。Android 不初始化仓库、不提交、
 * 不查看差异、不恢复；仓库本身位于桌面内核的数据目录，客户端只展示内核保存的结果。
 */
@Composable
fun VcsScreen(state: VcsUiState, onRefresh: () -> Unit) {
    SectionHeader(
        index = "M10",
        title = "版本历史",
        description = "只读：课题本地 Git 版本库的状态、提交记录与 init/commit/restore 事件。",
    )
    Spacer(Modifier.height(10.dp))

    if (state.error != null && !state.loading) {
        ErrorNotice(
            message = state.error,
            onRetry = onRefresh,
            title = "读取版本历史失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    StatusCard(state = state, onRefresh = onRefresh)
    Spacer(Modifier.height(12.dp))
    CommitsCard(state = state)
    Spacer(Modifier.height(12.dp))
    EventsCard(state = state)

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：版本库位于本机内核数据目录（<dataDir>/vcs/<projectId>），只跟踪 " +
            ".sciark/state.json；初始化、提交、差异查看与恢复都在桌面端完成，Android 不写入版本库。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun StatusCard(state: VcsUiState, onRefresh: () -> Unit) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "仓库状态",
                style = MaterialTheme.typography.titleMedium,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRefresh, enabled = !state.loading) {
                Text(
                    text = if (state.loading) "读取中…" else "刷新",
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }

        val status = state.status
        if (status == null) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading -> "正在读取版本库状态…"
                    else -> "版本库状态尚未读取。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = statusHeadline(status),
                container = statusPillContainer(status),
                contentColor = statusPillContent(status),
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = statusDetail(status),
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
        }

        Spacer(Modifier.height(10.dp))
        DetailRow(label = "仓库路径", value = status.repoPath.ifBlank { "内核未返回路径" })
        DetailRow(label = "分支 / HEAD", value = statusBranchHead(status))
        DetailRow(label = "最新提交", value = statusHeadCommit(status))
        DetailRow(label = "提交数", value = "${status.commits.coerceAtLeast(0)}")

        if (!status.gitAvailable) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                text = "本机未检测到可用的 Git 可执行文件；版本历史依赖桌面内核与系统 git，Android 不代执行。",
                container = RustSoft,
                contentColor = Rust,
            )
        } else if (!status.initialized) {
            Spacer(Modifier.height(8.dp))
            NoteLine("仓库尚未初始化；桌面端完成首次提交后，这里会显示分支、HEAD 与提交记录。")
        }
    }
}

@Composable
private fun CommitsCard(state: VcsUiState) {
    SectionCard {
        Text(
            text = "提交记录",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "共 ${state.commits.size} 条提交，最新的在前。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )

        if (state.commits.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取提交记录…"
                    state.status == null -> "提交记录尚未读取。"
                    state.status.initialized -> "仓库已初始化，但还没有提交记录。"
                    else -> "仓库尚未初始化，暂无提交记录。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(8.dp))
        state.commits.forEachIndexed { index, entry ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.height(1.dp))
                Spacer(Modifier.height(9.dp))
            }
            CommitRow(entry)
            if (index < state.commits.lastIndex) Spacer(Modifier.height(9.dp))
        }
        if (state.loading) {
            Spacer(Modifier.height(6.dp))
            NoteLine("正在刷新版本历史…")
        }
    }
}

@Composable
private fun CommitRow(entry: VcsCommitEntry) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = entry.message.ifBlank { "（无提交说明）" },
            style = MaterialTheme.typography.titleSmall,
            color = PineDeep,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = commitMeta(entry),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

@Composable
private fun EventsCard(state: VcsUiState) {
    SectionCard {
        Text(
            text = "版本事件",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = "内核记录的初始化、提交与恢复事件，共 ${state.events.size} 条。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )

        if (state.events.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取版本事件…"
                    state.status == null -> "版本事件尚未读取。"
                    else -> "还没有版本事件；桌面端初始化、提交或恢复后这里会出现记录。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(8.dp))
        state.events.forEachIndexed { index, event ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.height(1.dp))
                Spacer(Modifier.height(9.dp))
            }
            EventRow(event)
            if (index < state.events.lastIndex) Spacer(Modifier.height(9.dp))
        }
    }
}

@Composable
private fun EventRow(event: VcsEvent) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = vcsEventKind(event.kind),
                container = GoldSoft,
                contentColor = InkSoft,
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = vcsTime(event.createdAt),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            val hash = event.hash?.trim().orEmpty()
            if (hash.isNotEmpty()) {
                Text(
                    text = hash.take(8),
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = event.message.ifBlank { "（无说明）" },
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private fun statusPillContainer(status: VcsStatus): Color = when {
    !status.gitAvailable -> RustSoft
    !status.initialized -> GoldSoft
    status.dirty -> GoldSoft
    else -> PineSoft
}

private fun statusPillContent(status: VcsStatus): Color = when {
    !status.gitAvailable -> Rust
    !status.initialized -> InkSoft
    status.dirty -> InkSoft
    else -> PineDeep
}

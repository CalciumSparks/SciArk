package com.sciark.android.ui.workspace

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.LongformChapter
import com.sciark.android.data.LongformDigest
import com.sciark.android.data.LongformProgress
import com.sciark.android.ui.LongformUiState
import com.sciark.android.ui.components.DetailRow
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.longformClock
import com.sciark.android.ui.longformContractSummary
import com.sciark.android.ui.longformDigestMeta
import com.sciark.android.ui.longformPercentFraction
import com.sciark.android.ui.longformPercentText
import com.sciark.android.ui.longformProgressSummary
import com.sciark.android.ui.longformStatusLabel
import com.sciark.android.ui.longformWordProgress
import com.sciark.android.ui.longformWords
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/** 最多渲染的章节行数；内核上限就是 200，多出来的只做计数提示。 */
private const val MAX_LONGFORM_RENDER_CHAPTERS: Int = 200

/** 最多渲染的摘要行数，避免长课题把页面拉得过长。 */
private const val MAX_LONGFORM_RENDER_DIGESTS: Int = 50

/**
 * M11 LG-1 长文规划（只读）。
 *
 * 数据只来自 `longform.get` / `longform.progress` / `longform.digests`。Android 不生成蓝图、
 * 不推进章节状态、不写摘要；这些写操作都在桌面端完成。
 */
@Composable
fun LongformScreen(state: LongformUiState, onRefresh: () -> Unit) {
    SectionHeader(
        index = "M11",
        title = "长文规划",
        description = "只读：LG-1 蓝图、章节引用合同、计划进度与章节摘要。",
    )
    Spacer(Modifier.height(10.dp))

    if (state.error != null && !state.loading) {
        ErrorNotice(
            message = state.error,
            onRetry = onRefresh,
            title = "读取长文规划失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    ProgressCard(state = state, onRefresh = onRefresh)
    Spacer(Modifier.height(12.dp))
    ChaptersCard(state = state)
    Spacer(Modifier.height(12.dp))
    DigestsCard(state = state)

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：蓝图生成、章节状态推进与摘要写入都在桌面端完成；" +
            "Android 只展示内核保存的计划与进度，不修改任何章节或摘要。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun ProgressCard(state: LongformUiState, onRefresh: () -> Unit) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "计划进度",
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

        val progress = state.progress
        if (progress == null) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading -> "正在读取长文规划…"
                    else -> "长文规划进度尚未读取。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = if (progress.built) "已建蓝图" else "尚未生成",
                container = if (progress.built) PineSoft else GoldSoft,
                contentColor = if (progress.built) PineDeep else InkSoft,
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = longformProgressSummary(progress),
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
        }

        Spacer(Modifier.height(10.dp))
        Text(
            text = longformWordProgress(progress),
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
        )
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(
            progress = { longformPercentFraction(progress.percent) },
            modifier = Modifier.fillMaxWidth(),
            color = Pine,
            trackColor = LineSoft,
        )
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = longformPercentText(progress.percent),
                style = MaterialTheme.typography.labelLarge,
                color = PineDeep,
            )
            Spacer(Modifier.weight(1f))
            Text(
                text = "更新于 ${longformClock(progress.updatedAt)}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }

        Spacer(Modifier.height(10.dp))
        DetailRow(
            label = "章节计数",
            value = "计划 ${progress.planned.coerceAtLeast(0)} · " +
                "撰写中 ${progress.drafting.coerceAtLeast(0)} · " +
                "已完成 ${progress.done.coerceAtLeast(0)}",
        )
        DetailRow(label = "引用预算", value = longformContractSummary(progress.evidence))
        DetailRow(
            label = "下一章",
            value = progress.nextChapter?.title?.ifBlank { "未命名章节" } ?: "计划已全部完成",
        )

        if (!progress.built) {
            Spacer(Modifier.height(8.dp))
            NoteLine("这个课题还没有长文蓝图；在桌面端生成后，这里会显示卷、章节与引用预算。")
        } else if (state.loading) {
            Spacer(Modifier.height(6.dp))
            NoteLine("正在刷新长文规划…")
        }
    }
}

@Composable
private fun ChaptersCard(state: LongformUiState) {
    SectionCard {
        Text(
            text = "章节计划",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )

        val blueprint = state.blueprint
        val chapters = blueprint?.chapters.orEmpty()
        Spacer(Modifier.height(3.dp))
        Text(
            text = when {
                blueprint == null -> "还没有长文蓝图。"
                chapters.isEmpty() -> "蓝图里还没有章节。"
                chapters.size > MAX_LONGFORM_RENDER_CHAPTERS ->
                    "共 ${chapters.size} 章，按规划顺序排列；下方只显示前 $MAX_LONGFORM_RENDER_CHAPTERS 章。"
                else -> "共 ${chapters.size} 章，按规划顺序排列。"
            },
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )

        if (chapters.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取章节计划…"
                    blueprint != null && !state.loaded -> "章节计划尚未读取。"
                    blueprint != null -> "蓝图已建立，但还没有章节；在桌面端补充章节后会显示在这里。"
                    else -> "还没有长文规划；本页只读取桌面端已生成的蓝图。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(8.dp))
        val rendered = chapters.take(MAX_LONGFORM_RENDER_CHAPTERS)
        rendered.forEachIndexed { index, chapter ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.height(1.dp))
                Spacer(Modifier.height(9.dp))
            }
            ChapterRow(chapter)
            if (index < rendered.lastIndex) Spacer(Modifier.height(9.dp))
        }
    }
}

@Composable
private fun ChapterRow(chapter: LongformChapter) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "${chapter.order.coerceAtLeast(0)}".padStart(2, '0'),
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
                modifier = Modifier.width(26.dp),
            )
            Text(
                text = chapter.title.ifBlank { "未命名章节" },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            Pill(
                text = longformStatusLabel(chapter.status),
                container = chapterPillContainer(chapter.status),
                contentColor = chapterPillContent(chapter.status),
            )
        }
        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "目标 ${longformWords(chapter.targetWords)} 字 · " +
                    "已写 ${longformWords(chapter.words)} 字",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            if (chapter.sectionKey.isNotBlank()) {
                Text(
                    text = chapter.sectionKey,
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = longformContractSummary(chapter.contract),
            style = MaterialTheme.typography.labelSmall,
            color = InkSoft,
        )
        if (chapter.purpose.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = chapter.purpose,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun DigestsCard(state: LongformUiState) {
    SectionCard {
        Text(
            text = "章节摘要",
            style = MaterialTheme.typography.titleMedium,
            color = PineDeep,
        )
        Spacer(Modifier.height(3.dp))
        Text(
            text = if (state.digests.size > MAX_LONGFORM_RENDER_DIGESTS) {
                "共 ${state.digests.size} 条，最新的在前；下方只显示前 $MAX_LONGFORM_RENDER_DIGESTS 条。"
            } else {
                "共 ${state.digests.size} 条，最新的在前。"
            },
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )

        if (state.digests.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取章节摘要…"
                    !state.loaded -> "章节摘要尚未读取。"
                    else -> "还没有章节摘要；桌面端写入摘要后会出现在这里。"
                },
            )
            return@SectionCard
        }

        Spacer(Modifier.height(8.dp))
        val rendered = state.digests.take(MAX_LONGFORM_RENDER_DIGESTS)
        rendered.forEachIndexed { index, digest ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.height(1.dp))
                Spacer(Modifier.height(9.dp))
            }
            DigestRow(digest)
            if (index < rendered.lastIndex) Spacer(Modifier.height(9.dp))
        }
    }
}

@Composable
private fun DigestRow(digest: LongformDigest) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = digest.summary.ifBlank { "（空摘要）" },
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
            maxLines = 4,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = longformDigestMeta(digest),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

private fun chapterPillContainer(status: String): Color = when (status.trim().lowercase()) {
    "done" -> PineSoft
    "drafting" -> GoldSoft
    "planned" -> LineSoft
    else -> RustSoft
}

private fun chapterPillContent(status: String): Color = when (status.trim().lowercase()) {
    "done" -> PineDeep
    "drafting" -> InkSoft
    "planned" -> InkFaint
    else -> Rust
}

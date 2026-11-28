package com.sciark.android.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sciark.android.data.ComputeJob
import com.sciark.android.data.JobDisplay
import com.sciark.android.data.ProjectSummary
import com.sciark.android.ui.JobsUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustDeep
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.Signal
import com.sciark.android.ui.theme.SkyDeep
import com.sciark.android.ui.theme.SkySoft
import java.util.Locale

/** 计算任务模块的交互回调；Android 只读，因此没有创建/运行/取消。 */
data class JobsCallbacks(
    val onRefresh: () -> Unit,
    val onToggleJob: (String) -> Unit,
    val onRetryJob: (String) -> Unit,
)

/**
 * M4.2 计算任务（只读）。
 *
 * 任务由桌面端创建并运行，记录写入同一份项目库；Android 只用 `jobs.list` / `jobs.get`
 * 读取。界面必须始终说明「计算任务在桌面端运行」，不提供任何发起入口。
 */
@Composable
fun ComputeJobsScreen(
    project: ProjectSummary,
    jobs: JobsUiState,
    callbacks: JobsCallbacks,
) {
    SectionHeader(
        index = "M4",
        title = "计算任务",
        description = "桌面端运行的分析脚本；Android 只读展示同步过来的记录",
    )
    Spacer(Modifier.height(10.dp))
    TintedNote(
        text = "计算任务在桌面端运行，这里只显示同步过来的记录。",
        container = PineSoft,
        contentColor = PineDeep,
    )
    Spacer(Modifier.height(14.dp))

    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = if (jobs.loaded) "共 ${jobs.items.size} 条记录" else "任务记录",
            style = MaterialTheme.typography.labelMedium,
            color = Muted,
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = callbacks.onRefresh, enabled = !jobs.loading) {
            Text(if (jobs.loading) "读取中…" else "刷新")
        }
    }
    Spacer(Modifier.height(4.dp))

    when {
        jobs.loading && jobs.items.isEmpty() -> SectionCard {
            Text(
                text = "正在读取计算任务…",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        }

        jobs.error != null && jobs.items.isEmpty() -> ErrorNotice(
            message = jobs.error,
            onRetry = callbacks.onRefresh,
            title = "计算任务读取失败",
        )

        jobs.items.isEmpty() -> EmptyJobsNote(project)

        else -> {
            // 刷新失败但仍有旧列表：保留记录，同时在顶部说明这次刷新没成功。
            jobs.error?.let { message ->
                ErrorNotice(
                    message = message,
                    onRetry = callbacks.onRefresh,
                    title = "刷新失败，显示上次结果",
                )
                Spacer(Modifier.height(10.dp))
            }
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                jobs.items.forEach { item ->
                    val record = jobs.record(item.id) ?: item
                    JobCard(
                        job = record,
                        expanded = jobs.expandedId == item.id,
                        state = jobs,
                        callbacks = callbacks,
                    )
                }
            }
        }
    }

    Spacer(Modifier.height(16.dp))
    NoteLine("只读：Android 不创建、不运行、不取消任务；记录由桌面端写入同一份项目库。")
}

@Composable
private fun EmptyJobsNote(project: ProjectSummary) {
    SectionCard {
        Text(
            text = JobDisplay.EMPTY_JOBS_TITLE,
            style = MaterialTheme.typography.titleLarge,
            color = Ink,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = "桌面端运行脚本后，这里能看到记录",
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = "当前项目：${project.title}",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = "任务状态、退出码与日志尾部都来自共享内核；没有记录时不展示示例数据。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
    }
}

@Composable
private fun JobCard(
    job: ComputeJob,
    expanded: Boolean,
    state: JobsUiState,
    callbacks: JobsCallbacks,
) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperWhite, shape)
            .border(1.dp, if (expanded) Pine else Line, shape)
            .clickable { callbacks.onToggleJob(job.id) }
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = JobDisplay.title(job),
                style = MaterialTheme.typography.titleMedium,
                color = Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            Pill(JobDisplay.kindLabel(job.kind), PaperRaised, InkSoft)
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            val tone = statusTone(job.status)
            Pill(JobDisplay.statusLabel(job.status), tone.first, tone.second)
            Spacer(Modifier.width(8.dp))
            Text(
                text = "退出码 ${JobDisplay.exitCodeLabel(job.exitCode)}",
                style = MaterialTheme.typography.labelMedium,
                color = if (job.exitCode == 0) Pine else Muted,
            )
            Spacer(Modifier.width(10.dp))
            Text(
                text = if (job.startedAt == null) {
                    "未开始"
                } else {
                    JobDisplay.formatDuration(job.startedAt, job.finishedAt)
                },
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = "创建 ${JobDisplay.formatJobTime(job.createdAt)} · " +
                "结束 ${JobDisplay.formatJobTime(job.finishedAt)}",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Text(
            text = "产物 ${JobDisplay.artifactStats(job)} · 日志 ${JobDisplay.formatBytes(job.logBytes)}",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        JobDisplay.failureReason(job)?.let { reason ->
            Spacer(Modifier.height(4.dp))
            Text(
                text = "说明：$reason",
                style = MaterialTheme.typography.bodySmall,
                color = Rust,
            )
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = if (expanded) "收起日志" else "展开日志",
            style = MaterialTheme.typography.labelMedium,
            color = if (expanded) PineDeep else Pine,
        )

        if (expanded) {
            Spacer(Modifier.height(10.dp))
            JobDetail(job = job, state = state, callbacks = callbacks)
        }
    }
}

/** 展开后的脚本信息 + 日志尾部。 */
@Composable
private fun JobDetail(job: ComputeJob, state: JobsUiState, callbacks: JobsCallbacks) {
    Text(
        text = "脚本 ${job.scriptPath.ifBlank { "—" }}",
        style = MaterialTheme.typography.labelSmall,
        color = InkSoft,
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
    )
    if (job.args.isNotEmpty()) {
        Text(
            text = "参数 ${job.args.joinToString(" ")}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
    Text(
        text = "超时 ${job.timeoutSeconds} 秒 · 产物目录 ${job.artifactsDir ?: "—"}",
        style = MaterialTheme.typography.labelSmall,
        color = InkFaint,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
    Spacer(Modifier.height(8.dp))
    LogTail(job = job, state = state, callbacks = callbacks)
}

/**
 * 日志尾部：等宽字体、固定最大高度、内部滚动；空日志显示「暂无日志」，
 * 底部固定提示内核只保留最后 200000 字符。
 */
@Composable
private fun LogTail(job: ComputeJob, state: JobsUiState, callbacks: JobsCallbacks) {
    val body = JobDisplay.logBody(job)
    val logStyle = MaterialTheme.typography.bodySmall.copy(
        fontFamily = FontFamily.Monospace,
        fontSize = 11.sp,
        lineHeight = 16.sp,
    )
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Ink, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "日志尾部",
                style = MaterialTheme.typography.labelMedium,
                color = Signal,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = JobDisplay.logStats(job),
                style = MaterialTheme.typography.labelSmall,
                color = PaperRaised,
            )
        }
        if (state.detailLoading) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = "正在读取最新记录…",
                style = MaterialTheme.typography.labelSmall,
                color = PaperRaised,
            )
        }
        Spacer(Modifier.height(8.dp))
        if (body == null) {
            Text(
                text = JobDisplay.EMPTY_LOG,
                style = logStyle,
                color = Muted,
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 220.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(text = body, style = logStyle, color = PaperWhite)
            }
        }
    }
    val detailError = state.detailError
    if (detailError != null) {
        Spacer(Modifier.height(6.dp))
        Text(
            text = detailError,
            style = MaterialTheme.typography.labelSmall,
            color = Rust,
        )
        TextButton(onClick = { callbacks.onRetryJob(job.id) }) {
            Text("重试")
        }
    }
    Spacer(Modifier.height(6.dp))
    Text(
        text = JobDisplay.LOG_TAIL_NOTICE,
        style = MaterialTheme.typography.labelSmall,
        color = Muted,
    )
}

/** 状态徽标配色：运行中偏冷、成功用松绿、失败/中断用锈红。 */
private fun statusTone(status: String): Pair<Color, Color> =
    when (status.trim().lowercase(Locale.ROOT)) {
        "queued" -> GoldSoft to InkSoft
        "running" -> SkySoft to SkyDeep
        "succeeded" -> PineSoft to PineDeep
        "failed" -> RustSoft to RustDeep
        "cancelled" -> PaperRaised to Muted
        "interrupted" -> RustSoft to Rust
        else -> PaperRaised to InkSoft
    }

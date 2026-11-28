package com.sciark.android.data

import java.time.Duration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * M4.2 计算任务的中文展示规则。
 *
 * 这里只放纯函数，不依赖 Compose，便于单元测试；界面只负责排版。
 * 文案与协议 `M4.2 additions (compute jobs, contract still 1)` 保持一致。
 */
object JobDisplay {

    /** 契约规定的日志尾部字符上限。 */
    const val LOG_TAIL_LIMIT: Int = 200000

    /** 日志块底部固定提示。 */
    const val LOG_TAIL_NOTICE: String = "仅保留最后 200000 字符"

    /** 内核截断日志时写入首行的标记。 */
    const val TRUNCATED_MARKER: String = "[日志已截断，仅保留最后 200000 字符]"

    /** 空日志占位。 */
    const val EMPTY_LOG: String = "暂无日志"

    /** 空列表标题。 */
    const val EMPTY_JOBS_TITLE: String = "暂无计算任务"

    /** 未取得时间的占位符。 */
    const val NO_VALUE: String = "—"

    private val timeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("yyyy.MM.dd HH:mm")

    private val terminalStatuses = setOf("succeeded", "failed", "cancelled", "interrupted")

    /** python | r | shell → 界面徽标文案。 */
    fun kindLabel(kind: String): String {
        val trimmed = kind.trim()
        return when (trimmed.lowercase(Locale.ROOT)) {
            "python" -> "Python"
            "r" -> "R"
            "shell" -> "Shell"
            "" -> "脚本"
            else -> trimmed
        }
    }

    /** 契约状态 → 中文徽标文案；未知状态原样展示，避免吞掉内核新增值。 */
    fun statusLabel(status: String): String {
        val trimmed = status.trim()
        return when (trimmed.lowercase(Locale.ROOT)) {
            "queued" -> "排队中"
            "running" -> "运行中"
            "succeeded" -> "已成功"
            "failed" -> "已失败"
            "cancelled" -> "已取消"
            "interrupted" -> "已中断"
            "" -> "状态未知"
            else -> trimmed
        }
    }

    /** 是否终态；终态任务不应再变化，也不该有「运行中」文案。 */
    fun isTerminal(status: String): Boolean =
        status.trim().lowercase(Locale.ROOT) in terminalStatuses

    /** 列表主标题；标题为空时退回脚本文件名。 */
    fun title(job: ComputeJob): String =
        job.title.trim().ifBlank { scriptName(job.scriptPath) }

    /** 脚本路径 → 文件名（兼容 / 与 \ 分隔符）。 */
    fun scriptName(path: String): String {
        val trimmed = path.trim()
        val name = trimmed.substringAfterLast('/').substringAfterLast('\\')
        return name.ifBlank { "未命名脚本" }
    }

    /** 退出码：未结束的任务显示占位符。 */
    fun exitCodeLabel(exitCode: Int?): String = exitCode?.toString() ?: NO_VALUE

    /**
     * ISO-8601 时间 → 本地时区「yyyy.MM.dd HH:mm」。
     * null/空白 → 占位符；无法解析时保留原始字符串前 19 个字符，不抛异常。
     */
    fun formatJobTime(iso: String?, zone: ZoneId = ZoneId.systemDefault()): String {
        if (iso.isNullOrBlank()) return NO_VALUE
        val instant = runCatching { Instant.parse(iso) }.getOrNull()
            ?: return iso.take(19)
        return instant.atZone(zone).format(timeFormatter)
    }

    /** 运行耗时：未开始 → 占位符；未结束 → 「进行中」。 */
    fun formatDuration(
        startedAt: String?,
        finishedAt: String?,
        zone: ZoneId = ZoneId.systemDefault(),
    ): String {
        if (startedAt.isNullOrBlank()) return NO_VALUE
        val start = runCatching { Instant.parse(startedAt) }.getOrNull() ?: return NO_VALUE
        if (finishedAt.isNullOrBlank()) return "进行中"
        val end = runCatching { Instant.parse(finishedAt) }.getOrNull() ?: return NO_VALUE
        val seconds = Duration.between(start, end).seconds.coerceAtLeast(0)
        return when {
            seconds < 60 -> "$seconds 秒"
            seconds < 3600 -> "${seconds / 60} 分 ${seconds % 60} 秒"
            else -> "${seconds / 3600} 小时 ${(seconds % 3600) / 60} 分"
        }
    }

    /** 字节数 → 便于阅读的 KB/MB 文案。 */
    fun formatBytes(bytes: Long): String {
        val safe = bytes.coerceAtLeast(0)
        if (safe < 1024) return "$safe B"
        val kb = safe / 1024.0
        if (kb < 1024) return String.format(Locale.ROOT, "%.1f KB", kb)
        val mb = kb / 1024.0
        if (mb < 1024) return String.format(Locale.ROOT, "%.1f MB", mb)
        return String.format(Locale.ROOT, "%.1f GB", mb / 1024.0)
    }

    /** 日志正文；空白日志返回 null，界面据此显示「暂无日志」。 */
    fun logBody(job: ComputeJob): String? = job.logTail.takeIf { it.isNotBlank() }

    /** 日志是否已被内核截断（首行为固定标记）。 */
    fun logIsTruncated(job: ComputeJob): Boolean = job.logTail.startsWith(TRUNCATED_MARKER)

    /** 日志统计：累计输出字节 + 当前尾部的字符数。 */
    fun logStats(job: ComputeJob): String =
        "累计 ${formatBytes(job.logBytes)} · 尾部 ${job.logTail.length} 字符"

    /** 产物统计：数量 + 总字节；无产物时明确说「无产物」。 */
    fun artifactStats(job: ComputeJob): String {
        if (job.artifacts.isEmpty()) return "无产物"
        val total = job.artifacts.sumOf { it.bytes }
        return "${job.artifacts.size} 个 · ${formatBytes(total)}"
    }

    /** 失败/取消/中断任务的说明；其它状态返回 null（不占版面）。 */
    fun failureReason(job: ComputeJob): String? {
        if (!isTerminal(job.status)) return null
        return job.message.trim().takeIf { it.isNotEmpty() }
    }
}

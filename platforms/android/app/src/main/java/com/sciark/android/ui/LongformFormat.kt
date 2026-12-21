package com.sciark.android.ui

import com.sciark.android.data.LongformDigest
import com.sciark.android.data.LongformEvidence
import com.sciark.android.data.LongformProgress
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * M11 LG-1：长文规划页的中文文案与数值格式化。
 *
 * 纯函数、无 Android 依赖，JVM 单元测试直接覆盖。未知取值一律回退为原始字符串，
 * 不猜测、不伪造；百分比再夹取一次到 0..100，避免旧内核越界把进度条画反。
 */

private val longformClockFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm")

/** 章节状态：planned / drafting / done；未知状态原样展示。 */
fun longformStatusLabel(status: String): String = when (status.trim().lowercase()) {
    "planned" -> "计划中"
    "drafting" -> "撰写中"
    "done" -> "已完成"
    else -> status.trim().ifEmpty { "未知" }
}

/** 引用预算摘要：`文献 2 · 引用 9 · 图表 1`；负值按 0 展示。 */
fun longformContractSummary(evidence: LongformEvidence): String {
    val papers = evidence.papers.coerceAtLeast(0)
    val citations = evidence.citations.coerceAtLeast(0)
    val figures = evidence.figures.coerceAtLeast(0)
    return "文献 $papers · 引用 $citations · 图表 $figures"
}

/** 字数：带千分位；负数按 0 展示，避免内核异常值进入界面。 */
fun longformWords(words: Int): String =
    String.format(Locale.ROOT, "%,d", words.coerceAtLeast(0))

/** 百分比夹取到 0..100。 */
fun longformPercent(percent: Int): Int = percent.coerceIn(0, 100)

/** 百分比文案：`42%`；越界值先夹取。 */
fun longformPercentText(percent: Int): String = "${longformPercent(percent)}%"

/** 进度条取值：0f..1f。 */
fun longformPercentFraction(percent: Int): Float = longformPercent(percent) / 100f

/** 进度卡的一句话摘要：`12 章 · 已完成 4`。 */
fun longformProgressSummary(progress: LongformProgress): String {
    val chapters = progress.chapters.coerceAtLeast(0)
    val done = progress.done.coerceAtLeast(0)
    return "$chapters 章 · 已完成 $done"
}

/** 字数进度：`已写 3,200 / 目标 30,000 字`；未设目标时只报已写。 */
fun longformWordProgress(progress: LongformProgress): String {
    val words = longformWords(progress.words)
    val target = progress.targetWords.coerceAtLeast(0)
    return if (target == 0) "已写 $words 字" else "已写 $words / 目标 ${longformWords(target)} 字"
}

/** 摘要时间：`HH:mm`；空值给「时间未知」，解析失败退回文本里的时间片段。 */
fun longformClock(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    val parsed = runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(longformClockFormatter)
    if (parsed != null) return parsed
    // 内核个别旧记录只带本地时间（无 Z/偏移），按本地时钟直接取 HH:mm。
    runCatching { LocalDateTime.parse(iso) }
        .getOrNull()
        ?.let { return it.format(longformClockFormatter) }
    val tail = iso.trim().takeLast(5)
    return if (tail.matches(Regex("""\d{2}:\d{2}"""))) tail else iso.trim().take(16)
}

/** 摘要元信息：`引用 3 · 1,200 字 · 14:05`。 */
fun longformDigestMeta(digest: LongformDigest): String {
    val citations = digest.citations.coerceAtLeast(0)
    return "引用 $citations · ${longformWords(digest.words)} 字 · ${longformClock(digest.createdAt)}"
}

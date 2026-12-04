package com.sciark.android.ui

import com.sciark.android.data.FullTextAttempt
import com.sciark.android.data.FullTextRecord
import com.sciark.android.data.FullTextSourceCapability
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** M7：全文状态的中文标签；未知值原样返回，不猜语义。 */
fun fullTextStateLabel(state: String): String = when (state.trim().lowercase()) {
    "queued" -> "排队中"
    "fetching" -> "抓取中"
    "parsed" -> "已入库"
    "needs_manual" -> "需人工"
    "failed" -> "失败"
    "cancelled" -> "已取消"
    "" -> "未抓取"
    else -> state.trim()
}

/** M7：来源的访问级别（full / hybrid / metadata）。 */
fun fullTextAccessLabel(access: String): String = when (access.trim().lowercase()) {
    "full" -> "开放全文"
    "hybrid" -> "混合"
    "metadata" -> "仅题录"
    "" -> "访问未知"
    else -> access.trim()
}

/** M7：获取方式（direct_pdf / oa_lookup / landing / manual）。 */
fun fullTextAcquisitionLabel(acquisition: String): String =
    when (acquisition.trim().lowercase()) {
        "direct_pdf" -> "直链"
        "oa_lookup" -> "开放检索"
        "landing" -> "落地页"
        "manual" -> "人工"
        "" -> "未登记"
        else -> acquisition.trim()
    }

/** M7：能力矩阵里的一行：`名称 · id · 访问级别 · 获取方式`，校园源额外标注。 */
fun fullTextSourceMeta(
    source: FullTextSourceCapability,
    access: String = source.access,
    acquisition: String = source.acquisition,
): String {
    val parts = mutableListOf<String>()
    parts += source.name.ifBlank { source.id.ifBlank { "未命名来源" } }
    if (source.id.isNotBlank() && source.name.isNotBlank()) parts += source.id
    parts += fullTextAccessLabel(access)
    parts += fullTextAcquisitionLabel(acquisition)
    if (source.campus) parts += "校园源"
    return parts.joinToString(" · ")
}

/** M7：一条记录的摘要：`3 页 · 12000 字符 · 2 次尝试`。 */
fun fullTextRecordMeta(record: FullTextRecord): String {
    val pages = if (record.pages > 0) "${record.pages} 页" else "页数未知"
    val chars = if (record.chars > 0) "${record.chars} 字符" else "字符未知"
    val attempts = "${record.attempts} 次尝试"
    return "$pages · $chars · $attempts"
}

/** M7：一次抓取尝试的摘要：`第 2 次 · 失败 · HTTP 404 · not_found`。 */
fun fullTextAttemptLine(attempt: FullTextAttempt): String {
    val outcome = fullTextOutcomeLabel(attempt.outcome)
    val http = attempt.httpStatus?.takeIf { it > 0 }?.let { "HTTP $it" } ?: "HTTP —"
    val errorCode = attempt.errorCode.trim().ifBlank { "无错误码" }
    return "第 ${attempt.attempt} 次 · $outcome · $http · $errorCode"
}

/** M7：尝试结果标签；未知值原样返回。 */
fun fullTextOutcomeLabel(outcome: String): String = when (outcome.trim().lowercase()) {
    "started" -> "已开始"
    "ok" -> "成功"
    "failed" -> "失败"
    "needs_manual" -> "需人工"
    "cancelled" -> "已取消"
    "" -> "未知"
    else -> outcome.trim()
}

private val fullTextTimeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** M7：尝试/记录时间；解析失败时退回 `yyyy-MM-dd HH:mm` 的截断形式。 */
fun fullTextTime(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(fullTextTimeFormatter)
        ?: iso.take(16).replace('T', ' ')
}

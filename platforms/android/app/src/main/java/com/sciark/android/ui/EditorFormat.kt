package com.sciark.android.ui

import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorParagraph
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.ProvenanceSummary
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * M9 ED-1：写作诊断页的中文文案。
 *
 * 纯函数、无 Android 依赖，单元测试直接覆盖。未知取值一律回退为原始字符串，
 * 不猜测、不伪造。
 */

/** 诊断类型：括号内是内核 kind 的字面值。 */
fun editorDiagnosticKindLabel(kind: String): String = when (kind.trim().lowercase()) {
    "long_sentence" -> "长句"
    "hedge_stack" -> "限定词堆叠"
    "stock_phrase" -> "套语"
    "list_of_three" -> "三段式"
    else -> kind.trim().ifEmpty { "未知诊断" }
}

/** 严重度：内核目前只发 warn / info。 */
fun editorSeverityLabel(severity: String): String = when (severity.trim().lowercase()) {
    "warn" -> "提醒"
    "info" -> "提示"
    "error" -> "问题"
    else -> severity.trim().ifEmpty { "提示" }
}

/** 建议状态：pending / accepted / rejected / stale。 */
fun editorSuggestionStatusLabel(status: String): String = when (status.trim().lowercase()) {
    "pending" -> "待决定"
    "accepted" -> "已接受"
    "rejected" -> "已拒绝"
    "stale" -> "已过期"
    else -> status.trim().ifEmpty { "未知状态" }
}

/** 建议来源：rule / ai / manual。 */
fun editorSuggestionSourceLabel(source: String): String = when (source.trim().lowercase()) {
    "rule" -> "规则"
    "ai" -> "AI"
    "manual" -> "人工"
    else -> source.trim().ifEmpty { "未知来源" }
}

/** 段落溯源：ai_draft / human_edited / mixed / accepted_suggestion。 */
fun editorProvenanceLabel(provenance: String): String = when (provenance.trim().lowercase()) {
    "ai_draft" -> "AI 初稿"
    "human_edited" -> "人工修改"
    "mixed" -> "人机混合"
    "accepted_suggestion" -> "采纳建议"
    "untracked" -> "未记录"
    else -> provenance.trim().ifEmpty { "未记录" }
}

/** 诊断总览：`共 12 段 · 标记 3 段`；没有标记时直接说明。 */
fun flaggedLabel(paragraphCount: Int, flaggedCount: Int): String {
    val total = paragraphCount.coerceAtLeast(0)
    val flagged = flaggedCount.coerceAtLeast(0).coerceAtMost(total)
    if (total == 0) return "本章节没有正文段落"
    if (flagged == 0) return "共 $total 段 · 未发现写法问题"
    return "共 $total 段 · 标记 $flagged 段"
}

/** [EditorDiagnosticsResult] 的重载，页面直接传结果。 */
fun flaggedLabel(result: EditorDiagnosticsResult): String =
    flaggedLabel(result.paragraphCount, result.flaggedCount)

/** 段落元信息：`第 3 段 · 186 字 · 5 句`。 */
fun editorParagraphMeta(paragraph: EditorParagraph): String {
    val index = paragraph.blockIndex.coerceAtLeast(0) + 1
    val chars = paragraph.chars.coerceAtLeast(0)
    val sentences = paragraph.sentenceCount.coerceAtLeast(0)
    return "第 $index 段 · $chars 字 · $sentences 句"
}

/** 一段内诊断条数：`2 条诊断`。 */
fun editorDiagnosticCountLabel(paragraph: EditorParagraph): String =
    "${paragraph.diagnostics.size} 条诊断"

/** 建议元信息：`草稿 · 第 2 段 · 规则 · 待决定`。 */
fun editorSuggestionMeta(suggestion: EditorSuggestion): String {
    val section = suggestion.sectionKey.trim().ifEmpty { "未知章节" }
    val index = suggestion.blockIndex.coerceAtLeast(0) + 1
    val source = editorSuggestionSourceLabel(suggestion.source)
    val status = editorSuggestionStatusLabel(suggestion.status)
    return "$section · 第 $index 段 · $source · $status"
}

/** 建议条数：`共 4 条 · 展示 4 条`。 */
fun editorSuggestionsCountLabel(total: Int, shown: Int): String {
    val totalSafe = total.coerceAtLeast(0)
    val shownSafe = shown.coerceAtLeast(0)
    return if (totalSafe == shownSafe) "共 $totalSafe 条" else "共 $totalSafe 条 · 展示 $shownSafe 条"
}

/** 溯源总览：`共 12 段 · AI 初稿 3 · 人工修改 6 · 人机混合 2 · 采纳建议 1`。 */
fun editorProvenanceCountsLabel(summary: ProvenanceSummary): String {
    val parts = mutableListOf<String>()
    val paragraphs = summary.paragraphs.coerceAtLeast(0)
    if (paragraphs > 0) parts += "共 $paragraphs 段"
    parts += "AI 初稿 ${summary.aiDraft.coerceAtLeast(0)}"
    parts += "人工修改 ${summary.humanEdited.coerceAtLeast(0)}"
    parts += "人机混合 ${summary.mixed.coerceAtLeast(0)}"
    parts += "采纳建议 ${summary.acceptedSuggestion.coerceAtLeast(0)}"
    val untracked = summary.untracked.coerceAtLeast(0)
    if (untracked > 0) parts += "未记录 $untracked"
    return parts.joinToString(" · ")
}

/** 溯源行的一个短标签：`草稿 · 第 2 段`。 */
fun editorProvenanceRowLabel(sectionKey: String, blockIndex: Int): String {
    val section = sectionKey.trim().ifEmpty { "未知章节" }
    val index = blockIndex.coerceAtLeast(0) + 1
    return "$section · 第 $index 段"
}

/** baseHash 只展示前 8 位，避免占满一行；完整值由内核保存。 */
fun editorShortHash(hash: String): String {
    val trimmed = hash.trim()
    return if (trimmed.length <= 8) trimmed.ifEmpty { "无" } else trimmed.take(8) + "…"
}

private val editorTimeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** 诊断/建议时间；解析失败时退回截断的 ISO 文本，不伪造时间。 */
fun editorTime(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(editorTimeFormatter)
        ?: iso.take(16).replace('T', ' ')
}

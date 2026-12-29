package com.sciark.android.ui

import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorParagraph
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.ProvenanceSummary

/** Pure multiplatform labels for editor diagnostics, suggestions, and provenance. */
fun editorDiagnosticKindLabel(kind: String): String = when (kind.trim().lowercase()) {
    "long_sentence" -> "长句"
    "hedge_stack" -> "限定词堆叠"
    "stock_phrase" -> "套语"
    "list_of_three" -> "三段式"
    else -> kind.trim().ifEmpty { "未知诊断" }
}

fun editorSeverityLabel(severity: String): String = when (severity.trim().lowercase()) {
    "warn" -> "提醒"
    "info" -> "提示"
    "error" -> "问题"
    else -> severity.trim().ifEmpty { "提示" }
}

fun editorSuggestionStatusLabel(status: String): String = when (status.trim().lowercase()) {
    "pending" -> "待决定"
    "accepted" -> "已接受"
    "rejected" -> "已拒绝"
    "stale" -> "已过期"
    else -> status.trim().ifEmpty { "未知状态" }
}

fun editorSuggestionSourceLabel(source: String): String = when (source.trim().lowercase()) {
    "rule" -> "规则"
    "ai" -> "AI"
    "manual" -> "人工"
    else -> source.trim().ifEmpty { "未知来源" }
}

fun editorProvenanceLabel(provenance: String): String = when (provenance.trim().lowercase()) {
    "ai_draft" -> "AI 初稿"
    "human_edited" -> "人工修改"
    "mixed" -> "人机混合"
    "accepted_suggestion" -> "采纳建议"
    "untracked" -> "未记录"
    else -> provenance.trim().ifEmpty { "未记录" }
}

fun flaggedLabel(paragraphCount: Int, flaggedCount: Int): String {
    val total = paragraphCount.coerceAtLeast(0)
    val flagged = flaggedCount.coerceAtLeast(0).coerceAtMost(total)
    if (total == 0) return "本章节没有正文段落"
    if (flagged == 0) return "共 $total 段 · 未发现写法问题"
    return "共 $total 段 · 标记 $flagged 段"
}

fun flaggedLabel(result: EditorDiagnosticsResult): String =
    flaggedLabel(result.paragraphCount, result.flaggedCount)

fun editorParagraphMeta(paragraph: EditorParagraph): String {
    val index = paragraph.blockIndex.coerceAtLeast(0) + 1
    val chars = paragraph.chars.coerceAtLeast(0)
    val sentences = paragraph.sentenceCount.coerceAtLeast(0)
    return "第 $index 段 · $chars 字 · $sentences 句"
}

fun editorDiagnosticCountLabel(paragraph: EditorParagraph): String =
    "${paragraph.diagnostics.size} 条诊断"

fun editorSuggestionMeta(suggestion: EditorSuggestion): String {
    val section = suggestion.sectionKey.trim().ifEmpty { "未知章节" }
    val index = suggestion.blockIndex.coerceAtLeast(0) + 1
    val source = editorSuggestionSourceLabel(suggestion.source)
    val status = editorSuggestionStatusLabel(suggestion.status)
    return "$section · 第 $index 段 · $source · $status"
}

fun editorSuggestionsCountLabel(total: Int, shown: Int): String {
    val totalSafe = total.coerceAtLeast(0)
    val shownSafe = shown.coerceAtLeast(0)
    return if (totalSafe == shownSafe) "共 $totalSafe 条" else "共 $totalSafe 条 · 展示 $shownSafe 条"
}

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

fun editorProvenanceRowLabel(sectionKey: String, blockIndex: Int): String {
    val section = sectionKey.trim().ifEmpty { "未知章节" }
    val index = blockIndex.coerceAtLeast(0) + 1
    return "$section · 第 $index 段"
}

fun editorShortHash(hash: String): String {
    val trimmed = hash.trim()
    return if (trimmed.length <= 8) trimmed.ifEmpty { "无" } else trimmed.take(8) + "…"
}

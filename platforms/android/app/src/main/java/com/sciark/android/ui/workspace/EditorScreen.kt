package com.sciark.android.ui.workspace

import androidx.compose.foundation.clickable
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.DraftSection
import com.sciark.android.data.DraftSummary
import com.sciark.android.data.EditorDiagnostic
import com.sciark.android.data.EditorParagraph
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.ProvenanceRow
import com.sciark.android.ui.EditorUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.editorDiagnosticCountLabel
import com.sciark.android.ui.editorDiagnosticKindLabel
import com.sciark.android.ui.editorParagraphMeta
import com.sciark.android.ui.editorProvenanceCountsLabel
import com.sciark.android.ui.editorProvenanceLabel
import com.sciark.android.ui.editorProvenanceRowLabel
import com.sciark.android.ui.editorSeverityLabel
import com.sciark.android.ui.editorShortHash
import com.sciark.android.ui.editorSuggestionMeta
import com.sciark.android.ui.editorSuggestionSourceLabel
import com.sciark.android.ui.editorSuggestionsCountLabel
import com.sciark.android.ui.editorTime
import com.sciark.android.ui.flaggedLabel
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/**
 * M9 ED-1 写作诊断与建议（只读）。
 *
 * 数据只来自 `editor.diagnostics` / `editor.listSuggestions`（pending）/
 * `editor.provenance` 与 `drafts.list` / `drafts.get`。Android 不生成建议、不接受或
 * 拒绝建议、不写回正文；所有裁决在桌面端完成。
 */
@Composable
fun EditorScreen(
    state: EditorUiState,
    onRefresh: () -> Unit,
    onSelectDraft: (String) -> Unit,
    onSelectSection: (String) -> Unit,
) {
    SectionHeader(
        index = "M9",
        title = "写作诊断",
        description = "只读：章节段落的长句、限定词堆叠、套语与三段式诊断，pending 改写建议与整份草稿的溯源计数。",
    )
    Spacer(Modifier.height(10.dp))

    if (state.error != null && !state.loading) {
        ErrorNotice(
            message = state.error,
            onRetry = onRefresh,
            title = "读取写作诊断失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    if (state.warnings.isNotEmpty()) {
        TintedNote(
            text = state.warnings.joinToString("；"),
            container = RustSoft,
            contentColor = Rust,
        )
        Spacer(Modifier.height(10.dp))
    }

    DraftsCard(state = state, onRefresh = onRefresh, onSelectDraft = onSelectDraft)
    Spacer(Modifier.height(12.dp))
    SectionsCard(state = state, onSelectSection = onSelectSection)
    Spacer(Modifier.height(12.dp))
    DiagnosticsCard(state = state)
    Spacer(Modifier.height(12.dp))
    SuggestionsCard(state = state)
    Spacer(Modifier.height(12.dp))
    ProvenanceCard(state = state)

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：诊断与建议由桌面端生成，接受/拒绝与正文写回也在桌面端完成；" +
            "这里展示的是内核保存结果，诊断只针对写法，不代表对研究内容的判定。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun DraftsCard(
    state: EditorUiState,
    onRefresh: () -> Unit,
    onSelectDraft: (String) -> Unit,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "草稿",
                style = MaterialTheme.typography.titleMedium,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRefresh, enabled = !state.loading) {
                Text(if (state.loading) "读取中…" else "刷新", style = MaterialTheme.typography.labelLarge)
            }
        }
        Text(
            text = "共 ${state.drafts.size} 份草稿；点一行切换，诊断与溯源随之重新读取。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.drafts.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取草稿列表…"
                    state.loaded -> "这个课题还没有草稿；先在桌面端创建并保存草稿。"
                    else -> "草稿列表尚未读取。"
                },
            )
            return@SectionCard
        }
        Spacer(Modifier.height(8.dp))
        state.drafts.forEachIndexed { index, draft ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 9.dp))
            }
            DraftRow(
                draft = draft,
                selected = draft.id == state.draftId,
                onSelect = { onSelectDraft(draft.id) },
            )
        }
        if (state.loading && state.loaded) {
            Spacer(Modifier.height(6.dp))
            NoteLine("正在刷新诊断…")
        }
    }
}

@Composable
private fun DraftRow(draft: DraftSummary, selected: Boolean, onSelect: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onSelect),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = draft.title.ifBlank { draft.id.take(8).ifBlank { "未命名草稿" } },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            if (selected) {
                Pill(text = "已选中", container = PineSoft, contentColor = PineDeep)
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = "${draft.wordCount.coerceAtLeast(0)} 字 · " +
                "${draft.sectionCount.coerceAtLeast(0)} 章节 · ${editorTime(draft.updatedAt)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

@Composable
private fun SectionsCard(state: EditorUiState, onSelectSection: (String) -> Unit) {
    SectionCard {
        Text("章节", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "诊断按章节读取；点一行切换选中章节。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        val sections = state.draft?.sections.orEmpty()
        if (sections.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取草稿章节…"
                    state.draft != null -> "这份草稿没有章节；诊断无从读取。"
                    else -> "尚未选中草稿。"
                },
            )
            return@SectionCard
        }
        Spacer(Modifier.height(8.dp))
        sections.forEachIndexed { index, section ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 9.dp))
            }
            SectionRow(
                section = section,
                selected = section.key == state.sectionKey,
                onSelect = { onSelectSection(section.key) },
            )
        }
    }
}

@Composable
private fun SectionRow(section: DraftSection, selected: Boolean, onSelect: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onSelect),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = section.title.ifBlank { section.key.ifBlank { "未命名章节" } },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            if (selected) {
                Pill(text = "当前", container = GoldSoft, contentColor = Muted)
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = buildString {
                if (section.key.isNotBlank()) append("${section.key} · ")
                val words = section.wordCount
                if (words != null) append("$words 字") else append("${section.content.length} 字符")
            },
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

@Composable
private fun DiagnosticsCard(state: EditorUiState) {
    SectionCard {
        Text("写法诊断", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "只列出被标记的段落；段落编号是草稿内绝对序号，不能重排。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        val diagnostics = state.diagnostics
        if (diagnostics == null) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.sectionLoading -> "正在读取本章节诊断…"
                    state.sectionError != null -> "本章节诊断读取失败。"
                    state.draft == null -> "尚未选中草稿。"
                    state.sectionKey.isBlank() -> "尚未选中章节。"
                    state.loaded -> "内核没有返回本章节诊断。"
                    else -> "诊断尚未读取。"
                },
            )
            if (state.sectionError != null) {
                Spacer(Modifier.height(6.dp))
                TintedNote(
                    text = state.sectionError,
                    container = RustSoft,
                    contentColor = Rust,
                )
            }
            return@SectionCard
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = flaggedLabel(diagnostics),
                container = if (diagnostics.flaggedCount > 0) GoldSoft else PineSoft,
                contentColor = if (diagnostics.flaggedCount > 0) Muted else PineDeep,
            )
            if (state.sectionLoading) {
                Spacer(Modifier.width(6.dp))
                Pill(text = "刷新中", container = PineSoft, contentColor = PineDeep)
            }
        }
        if (diagnostics.paragraphs.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (diagnostics.paragraphCount == 0) {
                    "本章节没有正文段落，无法诊断。"
                } else {
                    "本章节没有被标记的段落；诊断只覆盖规则能识别的写法。"
                },
            )
            return@SectionCard
        }
        Spacer(Modifier.height(6.dp))
        diagnostics.paragraphs.forEachIndexed { index, paragraph ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 12.dp))
            }
            ParagraphItem(paragraph)
        }
    }
}

@Composable
private fun ParagraphItem(paragraph: EditorParagraph) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = editorParagraphMeta(paragraph),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = editorDiagnosticCountLabel(paragraph),
                container = GoldSoft,
                contentColor = Muted,
            )
        }
        if (paragraph.excerpt.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = paragraph.excerpt,
                style = MaterialTheme.typography.bodyMedium,
                color = InkSoft,
            )
        }
        Spacer(Modifier.height(6.dp))
        paragraph.diagnostics.forEachIndexed { index, diagnostic ->
            if (index > 0) Spacer(Modifier.height(8.dp))
            DiagnosticItem(diagnostic)
        }
    }
}

@Composable
private fun DiagnosticItem(diagnostic: EditorDiagnostic) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = editorDiagnosticKindLabel(diagnostic.kind),
                container = PineSoft,
                contentColor = PineDeep,
            )
            Spacer(Modifier.width(6.dp))
            Pill(
                text = editorSeverityLabel(diagnostic.severity),
                container = severityContainer(diagnostic.severity),
                contentColor = severityContent(diagnostic.severity),
            )
        }
        if (diagnostic.message.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = diagnostic.message,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
        if (diagnostic.hint.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = "建议：${diagnostic.hint}",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
    }
}

@Composable
private fun SuggestionsCard(state: EditorUiState) {
    SectionCard {
        Text("待处理建议", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "仅展示 pending；接受、拒绝与写回正文由桌面端完成。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.suggestions.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取改写建议…"
                    state.draft == null -> "尚未选中草稿。"
                    state.loaded -> "这份草稿没有 pending 建议。"
                    else -> "建议尚未读取。"
                },
            )
            return@SectionCard
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = editorSuggestionsCountLabel(state.suggestionsTotal, state.suggestions.size),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        state.suggestions.forEachIndexed { index, suggestion ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 12.dp))
            }
            SuggestionItem(suggestion)
        }
    }
}

@Composable
private fun SuggestionItem(suggestion: EditorSuggestion) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = editorSuggestionMeta(suggestion),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = editorSuggestionSourceLabel(suggestion.source),
                container = GoldSoft,
                contentColor = Muted,
            )
        }
        Spacer(Modifier.height(6.dp))
        Text("BEFORE", style = MaterialTheme.typography.labelSmall, color = Rust)
        Spacer(Modifier.height(2.dp))
        Text(
            text = suggestion.originalText.ifBlank { "（原文为空）" },
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
            maxLines = 12,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(6.dp))
        Text("AFTER", style = MaterialTheme.typography.labelSmall, color = Pine)
        Spacer(Modifier.height(2.dp))
        Text(
            text = suggestion.proposedText.ifBlank { "（建议为空）" },
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
            maxLines = 12,
            overflow = TextOverflow.Ellipsis,
        )
        if (suggestion.rationale.isNotBlank()) {
            Spacer(Modifier.height(6.dp))
            Text(
                text = "理由：${suggestion.rationale}",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = "base ${editorShortHash(suggestion.baseHash)} · " +
                "创建 ${editorTime(suggestion.createdAt)}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
    }
}

@Composable
private fun ProvenanceCard(state: EditorUiState) {
    SectionCard {
        Text("人机共改溯源", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "按段落记录来源；计数来自内核，不在这里重新推断。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        val provenance = state.provenance
        if (provenance == null) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (state.loading && !state.loaded) {
                    "正在读取溯源…"
                } else if (state.draft == null) {
                    "尚未选中草稿。"
                } else {
                    "内核没有返回溯源报告。"
                },
            )
            return@SectionCard
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = editorProvenanceCountsLabel(provenance.summary),
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
        )
        if (provenance.paragraphs.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine("还没有逐段溯源记录。")
            return@SectionCard
        }
        Spacer(Modifier.height(6.dp))
        provenance.paragraphs.forEachIndexed { index, row ->
            if (index > 0) {
                HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 8.dp))
            }
            ProvenanceItem(row)
        }
    }
}

@Composable
private fun ProvenanceItem(row: ProvenanceRow) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = editorProvenanceRowLabel(row.sectionKey, row.blockIndex),
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = editorProvenanceLabel(row.provenance),
                container = provenanceContainer(row.provenance),
                contentColor = provenanceContent(row.provenance),
            )
        }
        Text(
            text = editorTime(row.updatedAt),
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
    }
}

private fun severityContainer(severity: String): Color = when (severity.trim().lowercase()) {
    "warn", "error" -> GoldSoft
    else -> PineSoft
}

private fun severityContent(severity: String): Color = when (severity.trim().lowercase()) {
    "warn", "error" -> Rust
    else -> PineDeep
}

private fun provenanceContainer(provenance: String): Color = when (provenance.trim().lowercase()) {
    "ai_draft" -> GoldSoft
    "human_edited" -> PineSoft
    "mixed" -> PineSoft
    "accepted_suggestion" -> PineSoft
    else -> GoldSoft
}

private fun provenanceContent(provenance: String): Color = when (provenance.trim().lowercase()) {
    "ai_draft" -> Rust
    "human_edited" -> PineDeep
    "mixed" -> PineDeep
    "accepted_suggestion" -> PineDeep
    else -> Muted
}

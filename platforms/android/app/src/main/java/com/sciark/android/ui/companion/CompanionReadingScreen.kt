package com.sciark.android.ui.companion

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.Alignment
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.text.font.FontWeight
import com.sciark.android.data.EvidenceCardDto
import com.sciark.android.data.SearchHit
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SegmentedSubTabBar
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.RustSoft

@Composable
fun ReadingScreen(
    state: CompanionUiState,
    onQueryChange: (String) -> Unit,
    onSearch: () -> Unit,
    onSyncIndex: () -> Unit,
    onReloadIndex: () -> Unit,
    onReloadEvidence: () -> Unit,
    onOpenComposer: (SearchHit) -> Unit,
    onExplainSentence: (SearchHit) -> Unit,
    onExplainFromCard: (EvidenceCardDto) -> Unit,
    onEditEvidence: (EvidenceCardDto) -> Unit,
    onComposerChange: (EvidenceComposerState) -> Unit,
    onSaveComposer: () -> Unit,
    onCloseComposer: () -> Unit,
    onDeleteEvidence: (String) -> Unit,
    onRevalidateEvidence: (String) -> Unit,
    archiveCallbacks: ReadingArchiveCallbacks,
    papers: List<StoredPaper> = emptyList(),
) {
    val archive = state.archive
    var activeSubTab by remember { mutableStateOf("search") }
    val showAll = activeSubTab == "all"
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SectionHeader(
            index = "03 · 研读",
            title = "段落检索、证据卡与资料库",
            description = "在本项目已索引的摘要、全文与导入材料中检索段落；命中后可保存为证据卡并精讲。资料库保存学习材料、快照、笔记、术语表与精讲历史。",
        )

        SegmentedSubTabBar(
            tabs = listOf(
                "search" to "检索与证据",
                "archive" to "资料与笔记",
                "glossary" to "术语与精讲",
                "all" to "全部",
            ),
            selectedId = activeSubTab,
            onSelect = { activeSubTab = it },
        )

        if (showAll || activeSubTab == "search") {
        SectionCard {
            Text("下一步", style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(4.dp))
            Text(
                "摘录并保存需要的证据后，去综合页确认它支持或矛盾的论点。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        }
        }

        if (showAll || activeSubTab == "archive") {
        MaterialImportSection(archive = archive, callbacks = archiveCallbacks)

        MaterialLibrarySection(archive = archive, callbacks = archiveCallbacks)
        }

        if (showAll || activeSubTab == "search") {
        SectionCard {
            Text("索引状态", style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(6.dp))
            when {
                state.index.loading -> Text("正在读取索引状态…", style = MaterialTheme.typography.bodySmall, color = Muted)
                state.index.error != null -> ErrorNotice(
                    message = state.index.error,
                    title = "索引状态不可用",
                    onRetry = onReloadIndex,
                )
                state.index.loaded -> {
                    Text(
                        "段落 ${state.index.passages} · 向量 ${state.index.vectors}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = InkSoft,
                    )
                    if (state.index.models.isNotEmpty()) {
                        Text(
                            state.index.models.joinToString(" · ") { "${it.modelId}(${it.dim}d)×${it.count}" },
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                }
                else -> Text("尚未读取索引状态。", style = MaterialTheme.typography.bodySmall, color = Muted)
            }
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedButton(onClick = onReloadIndex, enabled = !state.index.loading) { Text("刷新状态") }
                OutlinedButton(onClick = onSyncIndex, enabled = !state.index.syncing) {
                    Text(if (state.index.syncing) "同步中…" else "同步段落索引")
                }
            }
        }

        SectionHeader(index = "检索", title = "在项目原文中找段落")
        if (state.readingStatusNote != null) {
            TintedNote(state.readingStatusNote, PineSoft, PineDeep)
        }
        SectionCard {
            OutlinedTextField(
                value = state.readingQuery,
                onValueChange = onQueryChange,
                label = { Text("检索词或问题关键词") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (state.readingSearchError != null) {
                Spacer(Modifier.height(8.dp))
                ErrorNotice(message = state.readingSearchError, title = "段落检索未完成")
            }
            Spacer(Modifier.height(10.dp))
            PrimaryActionButton(
                text = if (state.readingSearching) "正在检索…" else "检索原文段落",
                onClick = onSearch,
                enabled = !state.readingSearching && state.readingQuery.isNotBlank(),
            )
            if (state.readingSearched && state.readingSearchError == null) {
                Spacer(Modifier.height(10.dp))
                if (state.readingHits.isEmpty()) {
                    TintedNote(
                        text = if (state.readingTotalPassages == 0) {
                            "项目里还没有可检索的原文段落（索引段落为 0）。请先在「发现」导入 PDF/RIS 或全文记录，再回到这里检索。"
                        } else {
                            "在 ${state.readingTotalPassages} 个段落中没有找到匹配内容。可以换一个更具体的词句再试。"
                        },
                        container = GoldSoft,
                        contentColor = InkSoft,
                    )
                } else {
                    Text(
                        "命中 ${state.readingHits.size} 条 / 项目共 ${state.readingTotalPassages} 段",
                        style = MaterialTheme.typography.bodySmall,
                        color = Muted,
                    )
                }
            }
        }

        if (state.readingHits.isNotEmpty()) {
            SectionHeader(index = "命中", title = "原文段落")
            state.readingHits.forEachIndexed { index, hit ->
                val highlighted = state.highlightPassageId == hit.passageId && hit.passageId.isNotBlank()
                SectionCard(
                    modifier = if (highlighted) {
                        Modifier.border(2.dp, HighlightBorder, MaterialTheme.shapes.large)
                    } else {
                        Modifier
                    },
                ) {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "${index + 1}. ${hitSourceLine(hit)}",
                            style = MaterialTheme.typography.labelMedium,
                            color = Muted,
                            modifier = Modifier.weight(1f),
                        )
                        if (highlighted) {
                            Pill("★ 精讲原句所在段落", PineSoft, PineDeep)
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(hit.text, style = MaterialTheme.typography.bodyMedium, color = InkSoft)
                    if (hit.matchedBy.isNotEmpty()) {
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "匹配方式：${hit.matchedBy.joinToString(" + ")} · fused ${"%.4f".format(hit.scores.fused)}",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { onOpenComposer(hit) }) { Text("存为证据卡") }
                        OutlinedButton(onClick = { onExplainSentence(hit) }) { Text("逐句精讲") }
                    }
                }
            }
        }

        SectionHeader(index = "证据", title = "证据卡")
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(onClick = onReloadEvidence, enabled = !state.evidenceLoading) {
                Text(if (state.evidenceLoading) "读取中…" else "刷新证据卡")
            }
        }
        if (archive.evidenceSummary != null) {
            Spacer(Modifier.height(8.dp))
            EvidenceSummaryBlock(
                archive = archive,
                onRevalidateAll = archiveCallbacks.onRevalidateAllEvidence,
                revalidating = archive.evidenceRevalidatingAll,
            )
        }
        if (state.evidenceError != null) ErrorNotice(message = state.evidenceError, title = "证据卡操作失败", onRetry = onReloadEvidence)
        if (state.evidenceNotice != null) TintedNote(state.evidenceNotice, PineSoft, PineDeep)
        if (state.evidence.isEmpty() && !state.evidenceLoading && state.evidenceError == null) {
            TintedNote(
                text = "还没有证据卡。检索原文段落并选择「存为证据卡」后，可在这里编辑备注、重新验证或删除。",
                container = GoldSoft,
                contentColor = InkSoft,
            )
        }
        state.evidence.forEach { card ->
            SectionCard {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = "证据卡 · ${cardPaperHeading(card)}",
                        style = MaterialTheme.typography.labelMedium,
                        color = Muted,
                        modifier = Modifier.weight(1f),
                    )
                    if (card.citationKey.isNotBlank()) {
                        Spacer(Modifier.width(6.dp))
                        Pill("[${card.citationKey}]", PineSoft, PineDeep)
                    }
                }
                val bibliographic = bibliographicLine(card)
                if (bibliographic.isNotBlank()) {
                    Spacer(Modifier.height(2.dp))
                    Text(bibliographic, style = MaterialTheme.typography.labelSmall, color = InkFaint)
                }
                Spacer(Modifier.height(6.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = when (card.status) {
                            "active" -> "active · 与原文匹配"
                            "stale" -> "stale · 需重新验证"
                            else -> card.status
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = if (card.status == "active") Pine else Rust,
                    )
                    if (card.page != null) {
                        Spacer(Modifier.width(8.dp))
                        Text("第 ${card.page} 页", style = MaterialTheme.typography.labelSmall, color = Muted)
                    }
                }
                Spacer(Modifier.height(6.dp))
                Text(card.quote, style = MaterialTheme.typography.bodyMedium, color = Ink)
                if (card.note.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text("备注：${card.note}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                }
                if (card.tags.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text("标签：${card.tags.joinToString(" · ")}", style = MaterialTheme.typography.labelSmall, color = InkFaint)
                }
                if (card.linkedNoteIds.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "已关联笔记 ${card.linkedNoteIds.size} 条：${card.linkedNoteIds.joinToString("、") { "#" + it.take(8) }}",
                        style = MaterialTheme.typography.labelSmall,
                        color = PineDeep,
                    )
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = { onRevalidateEvidence(card.id) },
                        enabled = state.evidenceBusyId == null,
                    ) { Text(if (state.evidenceBusyId == card.id) "验证中…" else "重新验证") }
                    OutlinedButton(
                        onClick = { archiveCallbacks.onShowEvidenceDiff(card.id) },
                        enabled = card.id.isNotBlank(),
                    ) { Text("差异说明") }
                    OutlinedButton(
                        onClick = { onEditEvidence(card) },
                        enabled = state.evidenceBusyId == null,
                    ) { Text("编辑备注") }
                    OutlinedButton(
                        onClick = { onExplainFromCard(card) },
                        enabled = card.quote.isNotBlank(),
                    ) { Text("精讲此摘录") }
                    OutlinedButton(
                        onClick = { onDeleteEvidence(card.id) },
                        enabled = state.evidenceBusyId == null,
                    ) { Text("删除") }
                }
            }
        }

        }

        if (showAll || activeSubTab == "archive") {
        NotesSection(
            archive = archive,
            evidence = state.evidence,
            papers = papers,
            callbacks = archiveCallbacks,
        )
        }

        if (showAll || activeSubTab == "glossary") {
        GlossarySection(archive = archive, callbacks = archiveCallbacks)

        ExplainHistorySection(archive = archive, callbacks = archiveCallbacks)
        }
    }

    state.evidenceComposer?.let { composer ->
        EvidenceComposerDialog(
            composer = composer,
            saving = state.evidenceSaving,
            error = state.evidenceFormError,
            onChange = onComposerChange,
            onSave = onSaveComposer,
            onDismiss = onCloseComposer,
        )
    }

    archive.materialPreview?.let { preview ->
        MaterialPreviewDialog(preview = preview, onClose = archiveCallbacks.onCloseMaterialPreview)
    }
    archive.materialDiffState?.let { diff ->
        MaterialDiffDialog(state = diff, callbacks = archiveCallbacks)
    }
    archive.evidenceDiff?.let { diff ->
        EvidenceDiffDialog(diff = diff, onClose = archiveCallbacks.onCloseEvidenceDiff)
    }
}

private fun cardPaperHeading(card: EvidenceCardDto): String {
    val title = card.paperTitle.trim()
    return when {
        title.isNotEmpty() -> title
        card.paperId.isNotBlank() -> card.paperId
        !card.sourceId.isNullOrBlank() -> card.sourceId
        else -> "项目段落"
    }
}

private fun bibliographicLine(card: EvidenceCardDto): String = listOfNotNull(
    card.paperAuthors.take(4).takeIf { it.isNotEmpty() }?.joinToString(", ") +
        (if (card.paperAuthors.size > 4) " 等" else "").takeIf { card.paperAuthors.size > 4 } ?: "",
    card.paperYear?.let { "$it" },
    card.paperId.takeIf { it.isNotBlank() && card.paperTitle.isNotBlank() }?.let { "paper $it" },
).map { it.trim() }.filter { it.isNotEmpty() }.joinToString(" · ")

private fun hitSourceLine(hit: SearchHit): String = listOfNotNull(
    hit.sourceType.takeIf { it.isNotBlank() },
    hit.paperId.takeIf { it.isNotBlank() }?.let { "paper $it" },
    "段落 #${hit.ordinal}",
    hit.locator?.toString()?.takeIf { it.isNotBlank() && it != "null" }?.take(120),
).joinToString(" · ")

@Composable
private fun EvidenceComposerDialog(
    composer: EvidenceComposerState,
    saving: Boolean,
    error: String?,
    onChange: (EvidenceComposerState) -> Unit,
    onSave: () -> Unit,
    onDismiss: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = { if (!saving) onDismiss() },
        title = { Text(if (composer.editingId == null) "保存为证据卡" else "编辑证据卡备注") },
        text = {
            Column(modifier = Modifier.heightIn(max = 480.dp).verticalScroll(rememberScrollState())) {
                OutlinedTextField(
                    value = composer.quote,
                    onValueChange = { if (composer.editingId == null) onChange(composer.copy(quote = it)) },
                    readOnly = composer.editingId != null,
                    label = { Text(if (composer.editingId == null) "摘录（必须来自原文段落）" else "摘录（创建后不可改）") },
                    minLines = 3,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = composer.note,
                    onValueChange = { onChange(composer.copy(note = it)) },
                    label = { Text("备注（≤4000 字）") },
                    minLines = 2,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = composer.tags,
                    onValueChange = { onChange(composer.copy(tags = it)) },
                    label = { Text("标签（逗号分隔，最多 20 个）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = error, title = "证据卡未保存")
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onSave, enabled = !saving) {
                Text(if (saving) "保存中…" else "保存证据卡", color = Pine)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, enabled = !saving) { Text("取消") }
        },
    )
}

package com.sciark.android.ui.companion

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.BilingualComparison
import com.sciark.android.data.DiffHunk
import com.sciark.android.data.EditorParagraph
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.LongformAuditChapter
import com.sciark.android.data.LongformDigest
import com.sciark.android.data.ReferenceCandidate
import com.sciark.android.data.SourceReport
import com.sciark.android.data.WritingLabels
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.OutlineRule
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.components.WindowsCompletionNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.longformStatusLabel
import com.sciark.android.ui.theme.Gold
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.MossSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.SurfaceAlt

/** Callbacks for the 0.27 writing extras sections, supplied by CompanionRoute. */
data class WritingCallbacks(
    // 写作诊断
    val onRefreshDiagnostics: () -> Unit,
    // 建议差异预览 / 部分采纳 / 撤回
    val onOpenSuggestionDiff: (EditorSuggestion) -> Unit,
    val onToggleSuggestionHunk: (Int) -> Unit,
    val onSelectAllHunks: () -> Unit,
    val onSelectInsertedHunks: () -> Unit,
    val onClearHunks: () -> Unit,
    val onCloseSuggestionDiff: () -> Unit,
    val onApplySuggestionPartial: () -> Unit,
    val onRevertSuggestion: (EditorSuggestion) -> Unit,
    // 长文蓝图与章节审计
    val onRefreshLongform: () -> Unit,
    val onBuildLongformBlueprint: () -> Unit,
    val onUpdateChapterStatus: (String, String) -> Unit,
    val onOpenDigestEditor: (String, String) -> Unit,
    val onUpdateDigestSummary: (String) -> Unit,
    val onUpdateDigestCitations: (String) -> Unit,
    val onUpdateDigestWords: (String) -> Unit,
    val onToggleDigestMarkDone: (Boolean) -> Unit,
    val onSaveDigestEditor: () -> Unit,
    val onCloseDigestEditor: () -> Unit,
    // 双语写作
    val onBilingualLangChange: (String) -> Unit,
    val onLoadBilingual: () -> Unit,
    val onOpenBilingualEditor: (BilingualComparison) -> Unit,
    val onUpdateBilingualDraft: (String) -> Unit,
    val onSaveBilingualEditor: () -> Unit,
    val onCloseBilingualEditor: () -> Unit,
    val onDeleteBilingualPair: (String) -> Unit,
    /** 双语卡片「回到原段」：切到文稿对应章节（selectDocumentSection）。 */
    val onSelectSection: (String) -> Unit,
    // 参考文献线索核查（联网）
    val onReferenceQueryChange: (String) -> Unit,
    val onRunReferenceCheck: () -> Unit,
)

private fun openExternalUrl(context: Context, url: String) {
    runCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    }
}

// ── 1) 写作诊断 ─────────────────────────────────────────────────────────────────

@Composable
fun WritingDiagnosticsSection(
    writing: WritingUiState,
    callbacks: WritingCallbacks,
) {
    SectionHeader(
        index = "诊断",
        title = "写作诊断",
        description = "按段落提示写法线索，帮助审视句子与段落节奏；旧内核不支持时如实说明。",
    )
    SectionCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("写作诊断", style = MaterialTheme.typography.titleSmall, color = Ink)
            if (writing.diagnosticsSectionKey.isNotBlank()) {
                Text(
                    "章节 ${writing.diagnosticsSectionKey}",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "诊断只提示写法线索，不会自动改写正文。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = callbacks.onRefreshDiagnostics,
            enabled = !writing.diagnosticsLoading,
        ) {
            Text(if (writing.diagnosticsLoading) "读取中…" else "刷新诊断", color = Pine)
        }
        if (writing.diagnosticsError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = writing.diagnosticsError.orEmpty(),
                title = "写作诊断不可用",
                onRetry = callbacks.onRefreshDiagnostics,
            )
        }
        if (writing.diagnosticsNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(writing.diagnosticsNotice.orEmpty(), PineSoft, PineDeep)
        }
        val diagnostics = writing.diagnostics
        if (diagnostics != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(WritingLabels.diagnosticsSummaryText(diagnostics), PineSoft, PineDeep)
            Spacer(Modifier.height(6.dp))
            if (diagnostics.paragraphs.isEmpty()) {
                TintedNote("本节省未发现需要提示的写法问题。", MossSoft, Moss)
            } else {
                diagnostics.paragraphs.forEach { paragraph ->
                    Spacer(Modifier.height(6.dp))
                    DiagnosticParagraphCard(paragraph)
                }
            }
        } else if (!writing.diagnosticsLoading && writing.diagnosticsError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote("尚未读取本节的写作诊断。保存文稿后点击「刷新诊断」。", GoldSoft, InkSoft)
        }
    }
}

@Composable
private fun DiagnosticParagraphCard(paragraph: EditorParagraph) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Text(
            WritingLabels.diagnosticParagraphTitle(paragraph),
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        paragraph.diagnostics.forEach { diagnostic ->
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Pill(
                    text = WritingLabels.diagnosticKindLabel(diagnostic.kind),
                    container = GoldSoft,
                    contentColor = Gold,
                )
                val isWarn = diagnostic.severity.trim().lowercase() == "warn"
                Pill(
                    text = WritingLabels.severityLabel(diagnostic.severity),
                    container = if (isWarn) GoldSoft else PaperDeep,
                    contentColor = if (isWarn) Gold else InkFaint,
                )
            }
            Spacer(Modifier.height(2.dp))
            Text(diagnostic.message, style = MaterialTheme.typography.bodySmall, color = Ink)
            if (diagnostic.hint.isNotBlank()) {
                Text(diagnostic.hint, style = MaterialTheme.typography.bodySmall, color = InkSoft)
            }
        }
    }
}

// ── 2) 差异预览与部分采纳对话框 ────────────────────────────────────────────────

@Composable
fun SuggestionDiffDialog(
    diff: SuggestionDiffUiState?,
    callbacks: WritingCallbacks,
) {
    if (diff == null) return
    val result = diff.result
    AlertDialog(
        onDismissRequest = { if (!diff.applying) callbacks.onCloseSuggestionDiff() },
        title = {
            Column {
                Text("差异预览 · 部分采纳")
                if (diff.suggestionTitle.isNotBlank()) {
                    Text(
                        diff.suggestionTitle,
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 520.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                if (diff.loading) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = Pine)
                        Spacer(Modifier.width(8.dp))
                        Text("正在计算差异…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    }
                }
                if (diff.error != null) {
                    ErrorNotice(
                        message = diff.error.orEmpty(),
                        title = "差异预览不可用",
                    )
                }
                if (result != null) {
                    TintedNote(WritingLabels.diffStatsText(result.stats), PineSoft, PineDeep)
                    Spacer(Modifier.height(6.dp))
                    val guardContainer = if (result.guard.ok) MossSoft else RustSoft
                    val guardColor = if (result.guard.ok) Moss else Rust
                    TintedNote(WritingLabels.guardSummaryLine(result.guard), guardContainer, guardColor)
                    result.guard.violations.forEach { violation ->
                        Text(
                            "· ${WritingLabels.violationLine(violation)}",
                            style = MaterialTheme.typography.labelSmall,
                            color = Rust,
                        )
                    }
                    if (!result.guard.ok) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "保真校验未通过，无法采纳；请修改建议或手工编辑。",
                            style = MaterialTheme.typography.bodySmall,
                            color = Rust,
                        )
                    }
                    if (result.same) {
                        Spacer(Modifier.height(6.dp))
                        TintedNote("原段落与建议文本一致，没有需要采纳的改动。", MossSoft, Moss)
                    } else if (result.hunks.none { WritingLabels.isChangedHunk(it) }) {
                        Spacer(Modifier.height(6.dp))
                        TintedNote("没有差异片段可采纳。", MossSoft, Moss)
                    }
                    Spacer(Modifier.height(6.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        TextButton(
                            onClick = callbacks.onSelectAllHunks,
                            enabled = !diff.applying && result.hunks.any { WritingLabels.isChangedHunk(it) },
                        ) { Text("全选改动") }
                        TextButton(
                            onClick = callbacks.onSelectInsertedHunks,
                            enabled = !diff.applying && result.hunks.any { it.kind.trim().lowercase() == "insert" },
                        ) { Text("仅选新增") }
                        TextButton(
                            onClick = callbacks.onClearHunks,
                            enabled = !diff.applying && diff.selectedHunks.isNotEmpty(),
                        ) { Text("清空") }
                    }
                    result.hunks.forEach { hunk ->
                        Spacer(Modifier.height(6.dp))
                        DiffHunkRow(
                            hunk = hunk,
                            selected = hunk.index in diff.selectedHunks,
                            enabled = !diff.applying,
                            onToggle = { callbacks.onToggleSuggestionHunk(hunk.index) },
                        )
                    }
                }
                if (diff.applyError != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(diff.applyError.orEmpty(), style = MaterialTheme.typography.bodySmall, color = Rust)
                }
                if (diff.applying) {
                    Spacer(Modifier.height(8.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = Pine)
                        Spacer(Modifier.width(8.dp))
                        Text("正在应用所选片段…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    }
                }
            }
        },
        confirmButton = {
            val selectedChanged = WritingRules.selectedChangedIndices(result, diff.selectedHunks)
            val gateError = WritingRules.applyGateError(result, selectedChanged)
            TextButton(
                onClick = callbacks.onApplySuggestionPartial,
                enabled = !diff.applying && gateError == null,
            ) {
                Text(
                    if (diff.applying) "应用中…" else WritingLabels.applyPartialButtonText(selectedChanged.size),
                    color = if (gateError == null) Pine else Muted,
                )
            }
        },
        dismissButton = {
            TextButton(
                onClick = callbacks.onCloseSuggestionDiff,
                enabled = !diff.applying,
            ) { Text("取消") }
        },
    )
}

@Composable
private fun DiffHunkRow(
    hunk: DiffHunk,
    selected: Boolean,
    enabled: Boolean,
    onToggle: () -> Unit,
) {
    val kind = hunk.kind.trim().lowercase()
    val changed = WritingLabels.isChangedHunk(hunk)
    val container = when (kind) {
        "delete" -> RustSoft
        "insert" -> MossSoft
        else -> SurfaceAlt
    }
    val labelColor = when (kind) {
        "delete" -> Rust
        "insert" -> Moss
        else -> Muted
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(container, RoundedCornerShape(8.dp))
            .clickable(enabled = enabled && changed, onClick = onToggle)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.Top,
    ) {
        if (changed) {
            Checkbox(
                checked = selected,
                onCheckedChange = { onToggle() },
                enabled = enabled,
            )
            Spacer(Modifier.width(4.dp))
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(
                WritingLabels.hunkKindLabel(hunk.kind),
                style = MaterialTheme.typography.labelSmall,
                color = labelColor,
            )
            Text(
                WritingLabels.hunkDisplayText(hunk),
                style = MaterialTheme.typography.bodySmall,
                color = Ink,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

// ── 3) 长文蓝图与章节审计 ──────────────────────────────────────────────────────

@Composable
fun LongformAuditSection(
    state: CompanionUiState,
    callbacks: WritingCallbacks,
) {
    val writing = state.writingExtras
    val hasDraft = state.document.id.isNotBlank()
    SectionHeader(
        index = "长文",
        title = "长文蓝图与章节审计",
        description = "对照蓝图检查各章字数目标、引用预算与实际用量，并记录摘要检查点。",
    )
    Spacer(Modifier.height(8.dp))
    WindowsCompletionNote(
        "长文全文生成、排版与导出在 Windows 完成；Android 可查看蓝图、摘要检查点与章节审计，并做轻量的蓝图重建与状态推进。",
    )
    Spacer(Modifier.height(8.dp))
    SectionCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("长文蓝图", style = MaterialTheme.typography.titleSmall, color = Ink)
            if (writing.longformLoading) {
                Text("读取中…", style = MaterialTheme.typography.labelSmall, color = Muted)
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "蓝图按文稿章节生成；未生成蓝图时不会显示为完成，章节状态需手动推进或由摘要标记完成。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        if (!hasDraft) {
            Spacer(Modifier.height(8.dp))
            TintedNote("请先保存文稿以生成长文蓝图。", GoldSoft, InkSoft)
        } else {
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(
                    onClick = callbacks.onBuildLongformBlueprint,
                    enabled = !writing.longformBuilding && !state.document.dirty && !state.document.saving,
                ) {
                    Text(if (writing.longformBuilding) "生成中…" else "生成/重建蓝图", color = Pine)
                }
                OutlinedButton(
                    onClick = callbacks.onRefreshLongform,
                    enabled = !writing.longformLoading && !writing.longformBuilding,
                ) {
                    Text(if (writing.longformLoading) "读取中…" else "刷新", color = Pine)
                }
            }
            if (state.document.dirty && !writing.longformBuilding) {
                Spacer(Modifier.height(4.dp))
                Text(
                    "当前有未保存修改；保存后才能按最新段落生成蓝图。",
                    style = MaterialTheme.typography.bodySmall,
                    color = Rust,
                )
            }
        }
        if (writing.longformError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = writing.longformError.orEmpty(),
                title = "长文蓝图不可用",
                onRetry = callbacks.onRefreshLongform,
            )
        }
        if (writing.longformNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(writing.longformNotice.orEmpty(), PineSoft, PineDeep)
        }
        val audit = writing.longform
        if (audit != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(WritingLabels.longformAuditSummaryText(audit), PineSoft, PineDeep)
            if (!audit.built) {
                Spacer(Modifier.height(6.dp))
                TintedNote("尚未生成蓝图（不会显示为完成）。点击「生成/重建蓝图」按当前文稿自动生成。", GoldSoft, InkSoft)
            }
            if (audit.completeBlocked) {
                Spacer(Modifier.height(6.dp))
                TintedNote("尚有章节未完成：不可视为完稿。", GoldSoft, InkSoft)
            }
            if (audit.warnings.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                Text("蓝图警告", style = MaterialTheme.typography.labelMedium, color = Rust)
                audit.warnings.forEach { warning ->
                    Text("· $warning", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                }
            }
            if (audit.chapters.isNotEmpty()) {
                Spacer(Modifier.height(10.dp))
                Text("章节 · ${audit.chapters.size}", style = MaterialTheme.typography.labelMedium, color = InkSoft)
                audit.chapters.forEach { chapter ->
                    Spacer(Modifier.height(6.dp))
                    AuditChapterCard(
                        chapter = chapter,
                        busy = writing.chapterBusyId == chapter.chapterId,
                        anyBusy = writing.chapterBusyId != null,
                        onSetStatus = { status -> callbacks.onUpdateChapterStatus(chapter.chapterId, status) },
                        onOpenDigest = { callbacks.onOpenDigestEditor(chapter.chapterId, chapter.title) },
                    )
                }
            }
        } else if (!writing.longformLoading && writing.longformError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote("尚未读取长文蓝图审计。", GoldSoft, InkSoft)
        }

        // 摘要检查点历史（最近 5 条）
        Spacer(Modifier.height(12.dp))
        OutlineRule()
        Spacer(Modifier.height(8.dp))
        DigestHistory(writing = writing)
    }
}

@Composable
private fun AuditChapterCard(
    chapter: LongformAuditChapter,
    busy: Boolean,
    anyBusy: Boolean,
    onSetStatus: (String) -> Unit,
    onOpenDigest: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                chapter.title.ifBlank { "未命名章节" },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(6.dp))
            val status = chapter.status.trim().lowercase()
            Pill(
                text = longformStatusLabel(chapter.status),
                container = when (status) {
                    "done" -> MossSoft
                    "drafting" -> PineSoft
                    else -> PaperDeep
                },
                contentColor = when (status) {
                    "done" -> Moss
                    "drafting" -> PineDeep
                    else -> InkFaint
                },
            )
        }
        Text(
            WritingLabels.auditChapterWordsText(chapter),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(4.dp))
        val deficit = WritingLabels.chapterBudgetHasDeficit(chapter.contract, chapter.actual)
        Text(
            "预算：${WritingLabels.chapterBudgetText(chapter.contract, chapter.actual)}" +
                if (deficit) " · 未达预算" else "",
            style = MaterialTheme.typography.bodySmall,
            color = if (deficit) Rust else InkSoft,
        )
        if (chapter.warnings.isNotEmpty()) {
            chapter.warnings.forEach { warning ->
                Text(
                    "· ${WritingLabels.chapterWarningText(warning)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = Rust,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("planned" to "计划中", "drafting" to "写作中", "done" to "已完成").forEach { (value, label) ->
                SelectChip(
                    selected = chapter.status.trim().lowercase() == value,
                    label = label,
                    onClick = {
                        if (!anyBusy && chapter.status.trim().lowercase() != value) onSetStatus(value)
                    },
                )
            }
        }
        if (busy) {
            Spacer(Modifier.height(4.dp))
            Text("正在更新章节状态…", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(6.dp))
        OutlinedButton(onClick = onOpenDigest, enabled = !anyBusy) {
            Text("记录摘要", color = Pine)
        }
    }
}

@Composable
private fun DigestHistory(writing: WritingUiState) {
    val digests = writing.longformDigests.take(5)
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("摘要检查点历史 · 最近 ${digests.size} 条", style = MaterialTheme.typography.labelMedium, color = InkSoft)
        if (writing.digestsLoading) {
            Text("读取中…", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
    }
    if (digests.isEmpty()) {
        Spacer(Modifier.height(4.dp))
        Text(
            if (writing.digestsLoading) "正在读取摘要检查点…" else "还没有摘要检查点。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
    } else {
        digests.forEach { digest ->
            Spacer(Modifier.height(4.dp))
            DigestHistoryRow(digest)
        }
    }
}

@Composable
private fun DigestHistoryRow(digest: LongformDigest) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(8.dp))
            .padding(horizontal = 10.dp, vertical = 8.dp),
    ) {
        Text(
            "${formatUpdatedAt(digest.createdAt)} · 引用 ${digest.citations} · ${digest.words} 字",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            digest.summary,
            style = MaterialTheme.typography.bodySmall,
            color = Ink,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun DigestEditorDialog(
    editor: DigestEditorState?,
    callbacks: WritingCallbacks,
) {
    if (editor == null) return
    AlertDialog(
        onDismissRequest = { if (!editor.saving) callbacks.onCloseDigestEditor() },
        title = {
            Column {
                Text("记录摘要检查点")
                if (editor.chapterTitle.isNotBlank()) {
                    Text(editor.chapterTitle, style = MaterialTheme.typography.labelSmall, color = Muted)
                }
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 500.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                OutlinedTextField(
                    value = editor.summary,
                    onValueChange = callbacks.onUpdateDigestSummary,
                    label = { Text("章节摘要（1–2000 字）") },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 110.dp),
                    enabled = !editor.saving,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = editor.citationsDraft,
                        onValueChange = callbacks.onUpdateDigestCitations,
                        label = { Text("引用数") },
                        singleLine = true,
                        enabled = !editor.saving,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = editor.wordsDraft,
                        onValueChange = callbacks.onUpdateDigestWords,
                        label = { Text("字数") },
                        singleLine = true,
                        enabled = !editor.saving,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                }
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable(enabled = !editor.saving) { callbacks.onToggleDigestMarkDone(!editor.markDone) },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(
                        checked = editor.markDone,
                        onCheckedChange = { callbacks.onToggleDigestMarkDone(it) },
                        enabled = !editor.saving,
                    )
                    Spacer(Modifier.width(4.dp))
                    Text("同时标记章节完成", style = MaterialTheme.typography.bodySmall, color = Ink)
                }
                if (editor.error != null) {
                    Spacer(Modifier.height(6.dp))
                    Text(editor.error.orEmpty(), style = MaterialTheme.typography.bodySmall, color = Rust)
                }
                if (editor.saving) {
                    Spacer(Modifier.height(6.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = Pine)
                        Spacer(Modifier.width(8.dp))
                        Text("保存中…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = callbacks.onSaveDigestEditor,
                enabled = !editor.saving,
            ) { Text("保存摘要", color = Pine) }
        },
        dismissButton = {
            TextButton(
                onClick = callbacks.onCloseDigestEditor,
                enabled = !editor.saving,
            ) { Text("取消") }
        },
    )
}

// ── 4) 双语写作与术语对照 ──────────────────────────────────────────────────────

@Composable
fun BilingualSection(
    state: CompanionUiState,
    callbacks: WritingCallbacks,
) {
    val writing = state.writingExtras
    val sectionKeys = state.document.sections.map { it.key }.toSet()
    var locateNotice by remember { mutableStateOf<String?>(null) }
    SectionHeader(
        index = "双语",
        title = "双语写作与术语对照",
        description = "对照原文与译文，标出缺失、数字/术语/语气差异等待人工复核的问题。",
    )
    SectionCard {
        Text("双语对照", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "差异只标出待人工复核的问题，不会静默合并主张。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(
                value = writing.bilingualLangDraft,
                onValueChange = callbacks.onBilingualLangChange,
                label = { Text("目标语言代码") },
                placeholder = { Text("en / zh / ja") },
                singleLine = true,
                enabled = !writing.bilingualLoading && !writing.bilingualBusy,
                modifier = Modifier.weight(1f),
            )
            OutlinedButton(
                onClick = {
                    locateNotice = null
                    callbacks.onLoadBilingual()
                },
                enabled = !writing.bilingualLoading && !writing.bilingualBusy,
            ) {
                Text(if (writing.bilingualLoading) "读取中…" else "刷新对照", color = Pine)
            }
        }
        if (writing.bilingualError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = writing.bilingualError.orEmpty(),
                title = "双语对照不可用",
                onRetry = callbacks.onLoadBilingual,
            )
        }
        if (writing.bilingualNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(writing.bilingualNotice.orEmpty(), PineSoft, PineDeep)
        }
        if (locateNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(locateNotice!!, PineSoft, PineDeep)
        }
        val bilingual = writing.bilingual
        if (bilingual != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(WritingLabels.bilingualSummaryText(bilingual.summary), PineSoft, PineDeep)
            if (bilingual.pairs.isEmpty()) {
                Spacer(Modifier.height(6.dp))
                TintedNote(
                    "当前文稿还没有可对照的段落译文。点击某段的「填写/更新译文」开始翻译。",
                    GoldSoft,
                    InkSoft,
                )
            } else {
                bilingual.pairs.forEach { comparison ->
                    Spacer(Modifier.height(8.dp))
                    BilingualComparisonCard(
                        comparison = comparison,
                        deleting = writing.bilingualDeletingId == comparison.id,
                        anyBusy = writing.bilingualBusy || writing.bilingualDeletingId != null,
                        onOpenEditor = { callbacks.onOpenBilingualEditor(comparison) },
                        onDelete = { callbacks.onDeleteBilingualPair(comparison.id) },
                        onLocate = {
                            val key = comparison.sectionKey.trim()
                            if (key in sectionKeys) {
                                callbacks.onSelectSection(key)
                                locateNotice = WritingLabels.locateBlockNotice(
                                    comparison.sectionTitle,
                                    comparison.sectionKey,
                                    comparison.blockIndex,
                                )
                            } else {
                                locateNotice = "当前文稿中没有章节 ${comparison.sectionKey.ifBlank { "（空）" }}"
                            }
                        },
                    )
                }
            }
        } else if (!writing.bilingualLoading && writing.bilingualError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                if (state.document.id.isBlank()) "请先保存文稿，再读取双语对照。" else "尚未读取双语对照。",
                GoldSoft,
                InkSoft,
            )
        }
    }
}

@Composable
private fun BilingualComparisonCard(
    comparison: BilingualComparison,
    deleting: Boolean,
    anyBusy: Boolean,
    onOpenEditor: () -> Unit,
    onDelete: () -> Unit,
    onLocate: () -> Unit,
) {
    val status = comparison.status.trim().lowercase()
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                WritingLabels.comparisonHeaderText(comparison),
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
        }
        Spacer(Modifier.height(4.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val (container, content) = when (status) {
                "missing" -> PaperDeep to InkFaint
                "aligned" -> MossSoft to Moss
                "needs_review" -> GoldSoft to Gold
                else -> PaperDeep to InkFaint
            }
            Pill(WritingLabels.bilingualStatusLabel(comparison.status), container, content)
            if (comparison.sourceChanged) {
                Pill("源段落已修改", RustSoft, Rust)
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("原文", style = MaterialTheme.typography.labelSmall, color = Muted)
        Text(
            comparison.sourceText.ifBlank { "（空段落）" },
            style = MaterialTheme.typography.bodySmall,
            color = Ink,
        )
        Spacer(Modifier.height(6.dp))
        Text("译文", style = MaterialTheme.typography.labelSmall, color = Muted)
        if (comparison.translatedText.isBlank()) {
            Text(
                "尚未翻译",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceAlt, RoundedCornerShape(6.dp))
                    .padding(6.dp),
            )
        } else {
            Text(
                comparison.translatedText,
                style = MaterialTheme.typography.bodySmall,
                color = Ink,
                modifier = Modifier
                    .fillMaxWidth()
                    .background(MossSoft.copy(alpha = 0.5f), RoundedCornerShape(6.dp))
                    .padding(6.dp),
            )
        }
        if (comparison.issues.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            comparison.issues.forEach { issue ->
                Text(
                    WritingLabels.bilingualIssueLine(issue),
                    style = MaterialTheme.typography.labelSmall,
                    color = Gold,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedButton(onClick = onOpenEditor, enabled = !anyBusy) {
                Text(if (comparison.id.isBlank()) "填写译文" else "更新译文", color = Pine)
            }
            if (comparison.id.isNotBlank()) {
                TextButton(onClick = onDelete, enabled = !anyBusy) {
                    Text(if (deleting) "删除中…" else "删除译文", color = Rust)
                }
            }
            TextButton(onClick = onLocate, enabled = !anyBusy) {
                Text("回到原段", color = Pine)
            }
        }
    }
}

@Composable
fun BilingualEditorDialog(
    editor: BilingualEditorState?,
    callbacks: WritingCallbacks,
) {
    if (editor == null) return
    AlertDialog(
        onDismissRequest = { if (!editor.saving) callbacks.onCloseBilingualEditor() },
        title = {
            Column {
                Text("填写译文")
                Text(
                    "${editor.sectionTitle.ifBlank { editor.sectionKey.ifBlank { "未命名节" } }} · " +
                        "第 ${editor.blockIndex.coerceAtLeast(0) + 1} 段 · ${editor.lang.ifBlank { "目标语言" }}",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 520.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text("原文", style = MaterialTheme.typography.labelSmall, color = Muted)
                Text(
                    editor.sourceText.ifBlank { "（空段落）" },
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(SurfaceAlt, RoundedCornerShape(8.dp))
                        .padding(8.dp),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.draftText,
                    onValueChange = callbacks.onUpdateBilingualDraft,
                    label = { Text("译文（最多 20000 字）") },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp),
                    enabled = !editor.saving,
                )
                if (editor.error != null) {
                    Spacer(Modifier.height(6.dp))
                    Text(editor.error.orEmpty(), style = MaterialTheme.typography.bodySmall, color = Rust)
                }
                if (editor.saving) {
                    Spacer(Modifier.height(6.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = Pine)
                        Spacer(Modifier.width(8.dp))
                        Text("保存中…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(
                onClick = callbacks.onSaveBilingualEditor,
                enabled = !editor.saving,
            ) { Text("保存译文", color = Pine) }
        },
        dismissButton = {
            TextButton(
                onClick = callbacks.onCloseBilingualEditor,
                enabled = !editor.saving,
            ) { Text("取消") }
        },
    )
}

// ── 5) 参考文献线索核查（联网） ────────────────────────────────────────────────

@Composable
fun ReferenceCheckSection(
    writing: WritingUiState,
    callbacks: WritingCallbacks,
) {
    val context = LocalContext.current
    var confirmOpen by remember { mutableStateOf(false) }
    SectionHeader(
        index = "核查",
        title = "参考文献线索核查（联网）",
        description = "把明确的检索词/DOI/标题发送到公开题录接口，只返回候选线索供人工核对。",
    )
    SectionCard {
        Text("参考文献线索核查（联网）", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "只做线索提示：联网查询 Crossref / arXiv 公开题录，未核实明确标注，不会自动写入或补造参考文献。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = writing.referenceQueryDraft,
            onValueChange = callbacks.onReferenceQueryChange,
            label = { Text("DOI、标题或检索词") },
            singleLine = true,
            enabled = !writing.referenceBusy,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = { confirmOpen = true },
            enabled = !writing.referenceBusy && writing.referenceQueryDraft.trim().isNotEmpty(),
        ) {
            Text(if (writing.referenceBusy) "核查中…" else "核查线索（联网）", color = Pine)
        }
        if (writing.referenceBusy) {
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = Pine)
                Spacer(Modifier.width(8.dp))
                Text("正在联网查询公开题录…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }
        }
        if (writing.referenceError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = writing.referenceError.orEmpty(), title = "核查线索未完成")
        }
        if (writing.referenceNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(writing.referenceNotice.orEmpty(), PineSoft, PineDeep)
        }
        val result = writing.reference
        if (result != null) {
            if (result.boundary.isNotBlank()) {
                Spacer(Modifier.height(8.dp))
                TintedNote(result.boundary, GoldSoft, InkSoft)
            }
            Spacer(Modifier.height(8.dp))
            Text(
                "查询：${result.query.ifBlank { "—" }}" +
                    (result.doi?.takeIf { it.isNotBlank() }?.let { " · DOI $it" } ?: ""),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            WritingLabels.savedReportNote(result.savedReportId)?.let { note ->
                Spacer(Modifier.height(4.dp))
                TintedNote(note, PineSoft, PineDeep)
            }
            if (result.reports.isNotEmpty()) {
                Spacer(Modifier.height(6.dp))
                Text("来源报告", style = MaterialTheme.typography.labelMedium, color = InkSoft)
                result.reports.forEach { report ->
                    ReferenceReportLine(report)
                }
            }
            Spacer(Modifier.height(8.dp))
            Text("候选线索 · ${result.candidates.size} 条", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            if (result.candidates.isEmpty()) {
                Spacer(Modifier.height(4.dp))
                TintedNote("未找到候选线索。未核实即明确标注，不会自动补造参考文献。", GoldSoft, InkSoft)
            } else {
                result.candidates.forEach { candidate ->
                    Spacer(Modifier.height(6.dp))
                    ReferenceCandidateCard(
                        candidate = candidate,
                        onOpenUrl = { url -> openExternalUrl(context, url) },
                    )
                }
            }
        }
    }

    if (confirmOpen) {
        AlertDialog(
            onDismissRequest = { confirmOpen = false },
            title = { Text("联网核查参考文献线索？") },
            text = {
                Text(
                    "将把该检索词/DOI/标题发送到 Crossref 与 arXiv 公开接口查询题录线索；不会上传正文、密钥或课题库。是否继续？",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmOpen = false
                        callbacks.onRunReferenceCheck()
                    },
                ) { Text("继续核查", color = Pine) }
            },
            dismissButton = {
                TextButton(onClick = { confirmOpen = false }) { Text("取消") }
            },
        )
    }
}

@Composable
private fun ReferenceReportLine(report: SourceReport) {
    Text(
        "· ${WritingLabels.referenceReportLine(report)}",
        style = MaterialTheme.typography.bodySmall,
        color = if (report.status.trim().lowercase() == "error") Rust else InkSoft,
    )
}

@Composable
private fun ReferenceCandidateCard(
    candidate: ReferenceCandidate,
    onOpenUrl: (String) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                "#${candidate.index} ${candidate.title.ifBlank { "（无标题）" }}",
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(6.dp))
            val (container, content) = when (candidate.match.trim().lowercase()) {
                "doi_match" -> MossSoft to Moss
                "title_match" -> GoldSoft to Gold
                else -> PaperDeep to InkFaint
            }
            Pill(WritingLabels.referenceMatchLabel(candidate.match), container, content)
        }
        val meta = WritingLabels.referenceCandidateMeta(candidate)
        if (meta.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(meta, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        candidate.doi?.takeIf { it.isNotBlank() }?.let { doi ->
            Text("DOI：$doi", style = MaterialTheme.typography.labelSmall, color = InkFaint)
        }
        val url = candidate.url?.trim().orEmpty()
        val doiUrl = WritingLabels.referenceDoiUrl(candidate.doi)
        if (WritingLabels.isOpenableHttpUrl(url) || doiUrl != null) {
            Spacer(Modifier.height(6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (WritingLabels.isOpenableHttpUrl(url)) {
                    OutlinedButton(onClick = { onOpenUrl(url) }) { Text("打开链接", color = Pine) }
                }
                if (doiUrl != null) {
                    OutlinedButton(onClick = { onOpenUrl(doiUrl) }) { Text("打开 DOI", color = Pine) }
                }
            }
        }
    }
}

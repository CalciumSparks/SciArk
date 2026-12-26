package com.sciark.android.ui.companion

import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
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
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.DocumentRevisionSummary
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.WritingLabels
import com.sciark.android.data.WritingText
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.editorSuggestionStatusLabel
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SegmentedSubTabBar
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.Gold
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.MossSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

@Composable
fun DraftScreen(
    state: CompanionUiState,
    onRetryLoad: () -> Unit,
    onReloadDiscard: () -> Unit,
    onTitleChange: (String) -> Unit,
    onSectionContentChange: (String) -> Unit,
    onSectionTitleChange: (String) -> Unit,
    onSelectSection: (String) -> Unit,
    onAddSection: () -> Unit,
    onSaveNow: () -> Unit,
    onLoadSuggestions: () -> Unit,
    onDecideSuggestion: (String, String) -> Unit,
    onLoadClaims: () -> Unit,
    onDecideClaim: (String, String) -> Unit,
    onLoadRevisions: () -> Unit,
    onRestoreRevision: (String) -> Unit,
    onOpenReview: () -> Unit,
    writingCallbacks: WritingCallbacks,
) {
    var pendingRestore by remember { mutableStateOf<DocumentRevisionSummary?>(null) }
    var pendingRevert by remember { mutableStateOf<EditorSuggestion?>(null) }
    var activeSubTab by remember { mutableStateOf("compose") }
    val showAll = activeSubTab == "all"
    val doc = state.document
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SectionHeader(
            index = "05 · 成稿",
            title = "结构化文稿",
            description = "逐节编辑，停止输入约 1 秒后自动保存；保存带修订号校验，冲突时保留本地输入并提示重新载入，不覆盖内核版本。",
        )

        SegmentedSubTabBar(
            tabs = listOf(
                "compose" to "章节与建议",
                "quality" to "诊断与蓝图",
                "bilingual" to "双语与引文",
                "history" to "断言与修订",
                "all" to "全部",
            ),
            selectedId = activeSubTab,
            onSelect = { activeSubTab = it },
        )

        if (showAll || activeSubTab == "compose") {
        SectionCard {
            Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("提交前复核", style = MaterialTheme.typography.titleSmall, color = Ink)
                    Spacer(Modifier.height(2.dp))
                    Text(
                        "用本地规则检查数字溯源、断言状态、绝对化表述与证据连接；不上传正文。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                }
                Spacer(Modifier.height(8.dp))
            }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = onOpenReview) {
                Icon(
                    imageVector = com.sciark.android.ui.theme.SciArkIcons.Review,
                    contentDescription = null,
                    tint = Pine,
                    modifier = Modifier.height(16.dp).width(16.dp),
                )
                Spacer(Modifier.width(6.dp))
                Text("开始复核", color = Pine)
            }
        }
        }

        when {
            state.documentLoading -> SectionCard { Text("正在读取结构化文稿…", color = InkSoft) }
            state.documentError != null -> ErrorNotice(
                message = state.documentError,
                title = "结构化文稿不可用",
                onRetry = onRetryLoad,
            )
            !state.documentLoaded -> TintedNote("尚未载入文稿。", GoldSoft, InkSoft)
            else -> {
                if (showAll || activeSubTab == "compose") {
                if (doc.id.isBlank()) {
                    TintedNote(
                        "此项目还没有结构化文稿。首次编辑并保存时会通过 document.apply 创建文稿与第一条修订。",
                        GoldSoft,
                        InkSoft,
                    )
                } else {
                    Text(
                        text = "文稿 ${doc.id.take(8)} · 已持久化修订 ${doc.revision} · ${doc.mode}" +
                            if (doc.headRevisionId != null) " · head ${doc.headRevisionId.take(8)}" else "",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }

                SectionCard {
                    OutlinedTextField(
                        value = doc.title,
                        onValueChange = onTitleChange,
                        label = { Text("文稿标题") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        doc.sections.forEach { section ->
                            SelectChip(
                                selected = section.key == doc.selectedSectionKey,
                                label = section.title.ifBlank { "未命名节" },
                                onClick = { onSelectSection(section.key) },
                            )
                        }
                        SelectChip(selected = false, label = "＋ 新章节", onClick = onAddSection)
                    }
                    val section = doc.selectedSection()
                    if (section == null) {
                        Spacer(Modifier.height(10.dp))
                        TintedNote("文稿没有章节。点击「＋ 新章节」添加一节后即可编辑。", GoldSoft, InkSoft)
                    } else {
                        Spacer(Modifier.height(10.dp))
                        OutlinedTextField(
                            value = section.title,
                            onValueChange = onSectionTitleChange,
                            label = { Text("章节标题") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(8.dp))
                        OutlinedTextField(
                            value = section.content,
                            onValueChange = onSectionContentChange,
                            label = { Text("章节正文（段落之间空一行；修改会自动保存）") },
                            modifier = Modifier.fillMaxWidth().heightIn(min = 220.dp),
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = "本节约 ${WritingText.wordCount(section.content)} 字 · 章节 key ${section.key}",
                            style = MaterialTheme.typography.labelSmall,
                            color = Muted,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = documentStatusLine(state),
                        style = MaterialTheme.typography.labelMedium,
                        color = when {
                            doc.saveError != null -> Rust
                            doc.saving -> Pine
                            doc.dirty -> Rust
                            else -> Pine
                        },
                    )
                    if (doc.saveError != null) {
                        Spacer(Modifier.height(8.dp))
                        ErrorNotice(message = doc.saveError, title = "保存未完成")
                        if (doc.conflictCurrentRevision != null) {
                            Spacer(Modifier.height(6.dp))
                            OutlinedButton(onClick = onReloadDiscard) { Text("重新载入最新版本（丢弃本地修改）") }
                        }
                    }
                    if (doc.saveNotice != null && doc.saveError == null) {
                        Spacer(Modifier.height(8.dp))
                        TintedNote(doc.saveNotice, PineSoft, PineDeep)
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        PrimaryActionButton(
                            text = if (doc.saving) "保存中…" else "立即保存",
                            onClick = onSaveNow,
                            enabled = doc.dirty && !doc.saving,
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedButton(onClick = onReloadDiscard, enabled = !doc.saving) { Text("重新载入") }
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "离开工作区或应用退到后台前会先把未保存修改写入内核；自动保存失败或版本冲突时不会丢弃本地文本。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                }

                // ── 改写建议 (editor.listSuggestions / editor.decide) ─────────────────
                SectionHeader(index = "建议", title = "改写建议")
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedButton(
                        onClick = onLoadSuggestions,
                        enabled = !state.suggestionsLoading && doc.id.isNotBlank(),
                    ) { Text(if (state.suggestionsLoading) "读取中…" else "刷新改写建议") }
                }
                if (doc.id.isBlank()) {
                    TintedNote("首次保存文稿后，这里会列出内核中的改写建议。", GoldSoft, InkSoft)
                } else {
                    if (state.suggestionsError != null) ErrorNotice(
                        message = state.suggestionsError,
                        title = "改写建议不可用",
                        onRetry = onLoadSuggestions,
                    )
                    if (state.suggestionsNotice != null) TintedNote(state.suggestionsNotice, PineSoft, PineDeep)
                    if (state.suggestions.isEmpty() && !state.suggestionsLoading && state.suggestionsError == null) {
                        TintedNote(
                            "暂无改写建议。建议由内核规则或桌面端生成；这里只负责审阅、接受或拒绝，不伪造建议。",
                            GoldSoft,
                            InkSoft,
                        )
                    }
                    state.suggestions.forEach { suggestion ->
                        SuggestionCard(
                            suggestion = suggestion,
                            busy = state.suggestionBusyId == suggestion.id,
                            anyBusy = state.suggestionBusyId != null || state.writingExtras.revertBusyId != null,
                            diffSummary = state.writingExtras.diffSummaries[suggestion.id],
                            onAccept = { onDecideSuggestion(suggestion.id, "accept") },
                            onReject = { onDecideSuggestion(suggestion.id, "reject") },
                            onPreviewDiff = { writingCallbacks.onOpenSuggestionDiff(suggestion) },
                            onRequestRevert = { pendingRevert = suggestion },
                        )
                    }
                }
                }

                // ── 断言关联 (claims.list / claims.decide) ────────────────────────────
                if (showAll || activeSubTab == "history") {
                SectionHeader(index = "断言", title = "断言与证据关联")
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedButton(onClick = onLoadClaims, enabled = !state.claimsLoading) {
                        Text(if (state.claimsLoading) "读取中…" else "刷新断言关联")
                    }
                }
                if (state.claimsError != null) ErrorNotice(
                    message = state.claimsError,
                    title = "断言关联不可用",
                    onRetry = onLoadClaims,
                )
                if (state.claimsNotice != null) TintedNote(state.claimsNotice, PineSoft, PineDeep)
                if (state.claims.isEmpty() && !state.claimsLoading && state.claimsError == null) {
                    TintedNote(
                        "当前项目没有断言关联。可在桌面端生成，或由内核 claims.create 写入后在这里接受/拒绝。",
                        GoldSoft,
                        InkSoft,
                    )
                }
                state.claims.forEach { claim ->
                    ClaimCard(
                        claim = claim,
                        busy = state.claimBusyId == claim.id,
                        anyBusy = state.claimBusyId != null,
                        onDecide = { decision -> onDecideClaim(claim.id, decision) },
                    )
                }

                // ── 修订历史 (document.history / document.restore) ───────────────────
                SectionHeader(index = "修订", title = "修订历史与恢复")
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedButton(onClick = onLoadRevisions, enabled = !state.revisionsLoading) {
                        Text(if (state.revisionsLoading) "读取中…" else "刷新修订历史")
                    }
                }
                if (state.revisionsError != null) ErrorNotice(
                    message = state.revisionsError,
                    title = "修订历史不可用",
                    onRetry = onLoadRevisions,
                )
                if (!state.revisionsLoading && state.revisionsError == null) {
                    if (state.revisions.isEmpty()) {
                        TintedNote(
                            if (doc.id.isBlank()) "首次保存后显示修订历史。" else "还没有修订记录。",
                            GoldSoft,
                            InkSoft,
                        )
                    } else {
                        Text(
                            "恢复前会先保存当前未保存修改为一条新修订；恢复只追加新修订，不销毁旧历史。",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                }
                state.revisions.forEach { revision ->
                    RevisionCard(
                        revision = revision,
                        isCurrent = revision.revision == doc.revision,
                        restoring = state.restoringRevisionId == revision.id,
                        anyRestoring = state.restoringRevisionId != null,
                        onRequestRestore = { pendingRestore = revision },
                    )
                }

                // ── 0.27 写作扩展：诊断、长文审计、双语对照、参考文献线索 ─────────────
                }
                if (showAll || activeSubTab == "quality") {
                WritingDiagnosticsSection(
                    writing = state.writingExtras,
                    callbacks = writingCallbacks,
                )
                LongformAuditSection(
                    state = state,
                    callbacks = writingCallbacks,
                )
                }
                if (showAll || activeSubTab == "bilingual") {
                BilingualSection(
                    state = state,
                    callbacks = writingCallbacks,
                )
                ReferenceCheckSection(
                    writing = state.writingExtras,
                    callbacks = writingCallbacks,
                )
                }
            }
        }
    }

    SuggestionDiffDialog(
        diff = state.writingExtras.diff,
        callbacks = writingCallbacks,
    )
    DigestEditorDialog(
        editor = state.writingExtras.digestEditor,
        callbacks = writingCallbacks,
    )
    BilingualEditorDialog(
        editor = state.writingExtras.bilingualEditor,
        callbacks = writingCallbacks,
    )

    pendingRevert?.let { target ->
        AlertDialog(
            onDismissRequest = { pendingRevert = null },
            title = { Text("撤回已采纳建议？") },
            text = {
                Text("将恢复原段落并追加恢复修订。")
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingRevert = null
                        writingCallbacks.onRevertSuggestion(target)
                    },
                ) { Text("撤回并恢复原段落", color = Rust) }
            },
            dismissButton = {
                TextButton(onClick = { pendingRevert = null }) { Text("取消") }
            },
        )
    }

    pendingRestore?.let { target ->
        AlertDialog(
            onDismissRequest = { pendingRestore = null },
            title = { Text("恢复修订 ${target.revision}？") },
            text = {
                Text(
                    "将把文稿恢复为该修订的内容并追加一条新修订。当前未保存修改会先自动保存成修订，旧历史不会被删除。",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingRestore = null
                        onRestoreRevision(target.id)
                    },
                ) { Text("保存当前修改并恢复", color = Pine) }
            },
            dismissButton = {
                TextButton(onClick = { pendingRestore = null }) { Text("取消") }
            },
        )
    }
}

private fun documentStatusLine(state: CompanionUiState): String {
    val doc = state.document
    return when {
        doc.saving -> "保存中…（修订 ${doc.revision}）"
        doc.autosavePending -> "待自动保存 · 未保存修改"
        doc.saveError != null -> if (doc.conflictCurrentRevision != null) "版本冲突 · 未保存" else "保存失败 · 未保存修改"
        doc.dirty -> "未保存修改 · 约 0.9 秒后自动保存"
        doc.isNew -> "尚未创建文稿 · 开始编辑后自动创建第一条修订"
        else -> "已保存 · 当前修订 ${doc.revision}"
    }
}

@Composable
private fun SuggestionCard(
    suggestion: EditorSuggestion,
    busy: Boolean,
    anyBusy: Boolean,
    diffSummary: SuggestionDiffSummary?,
    onAccept: () -> Unit,
    onReject: () -> Unit,
    onPreviewDiff: () -> Unit,
    onRequestRevert: () -> Unit,
) {
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                "改写建议 · source ${suggestion.source.ifBlank { "unknown" }} · section ${suggestion.sectionKey} / block ${suggestion.blockIndex}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(6.dp))
            val status = suggestion.status.trim().lowercase()
            Pill(
                text = editorSuggestionStatusLabel(suggestion.status),
                container = when (status) {
                    "pending" -> PineSoft
                    "accepted" -> MossSoft
                    "rejected", "stale" -> RustSoft
                    else -> PaperDeep
                },
                contentColor = when (status) {
                    "pending" -> Pine
                    "accepted" -> Moss
                    "rejected", "stale" -> Rust
                    else -> InkFaint
                },
            )
        }
        if (diffSummary != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                WritingLabels.suggestionDiffSummaryText(
                    diffSummary.insertedChars,
                    diffSummary.deletedChars,
                    diffSummary.guardOk,
                ),
                style = MaterialTheme.typography.labelSmall,
                color = if (diffSummary.guardOk) Moss else Gold,
            )
        }
        Spacer(Modifier.height(6.dp))
        Text("原段落：${suggestion.originalText}", style = MaterialTheme.typography.bodySmall, color = Muted)
        Spacer(Modifier.height(6.dp))
        Text("建议改为：${suggestion.proposedText}", style = MaterialTheme.typography.bodyMedium, color = Ink)
        if (suggestion.rationale.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text("理由：${suggestion.rationale}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (suggestion.status == "pending") {
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                PrimaryActionButton(
                    text = if (busy) "处理中…" else "接受改写",
                    onClick = onAccept,
                    enabled = !anyBusy,
                    modifier = Modifier.weight(1f),
                )
                OutlinedButton(onClick = onReject, enabled = !anyBusy) { Text("拒绝") }
            }
            Spacer(Modifier.height(6.dp))
            OutlinedButton(onClick = onPreviewDiff, enabled = !anyBusy) { Text("预览差异", color = Pine) }
        } else if (suggestion.status == "accepted") {
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedButton(onClick = onPreviewDiff, enabled = !anyBusy) { Text("查看差异", color = Pine) }
                OutlinedButton(onClick = onRequestRevert, enabled = !anyBusy) {
                    Text(if (busy) "撤回中…" else "撤回", color = Rust)
                }
            }
        }
    }
}

@Composable
private fun ClaimCard(
    claim: ClaimLinkDto,
    busy: Boolean,
    anyBusy: Boolean,
    onDecide: (String) -> Unit,
) {
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                "section ${claim.sectionKey} / block ${claim.blockIndex} · ${claim.relation}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            Text(
                text = claim.status,
                style = MaterialTheme.typography.labelMedium,
                color = when (claim.status) {
                    "proposed" -> Pine
                    "accepted" -> Pine
                    "rejected", "stale" -> Rust
                    else -> Muted
                },
            )
        }
        Spacer(Modifier.height(6.dp))
        Text(claim.claimText, style = MaterialTheme.typography.bodyMedium, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "依据段落 ${claim.passageId.take(12)}" +
                (claim.evidenceCardId?.let { " · 证据卡 ${it.take(12)}" } ?: "") +
                " · score ${"%.2f".format(claim.score)}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (claim.status == "proposed") {
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                PrimaryActionButton(
                    text = if (busy) "处理中…" else "接受关联",
                    onClick = { onDecide("accept") },
                    enabled = !anyBusy,
                    modifier = Modifier.weight(1f),
                )
                OutlinedButton(onClick = { onDecide("reject") }, enabled = !anyBusy) { Text("拒绝") }
            }
        }
    }
}

@Composable
private fun RevisionCard(
    revision: DocumentRevisionSummary,
    isCurrent: Boolean,
    restoring: Boolean,
    anyRestoring: Boolean,
    onRequestRestore: () -> Unit,
) {
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                text = "修订 ${revision.revision} · ${revision.kind}",
                style = MaterialTheme.typography.titleSmall,
                color = if (isCurrent) Pine else Ink,
            )
            if (isCurrent) {
                Text("current", style = MaterialTheme.typography.labelMedium, color = Pine)
            }
        }
        if (revision.label.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(revision.label, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "id ${revision.id.take(8)} · ${revision.createdAt}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (!isCurrent) {
            Spacer(Modifier.height(6.dp))
            OutlinedButton(onClick = onRequestRestore, enabled = !anyRestoring) {
                Text(if (restoring) "恢复中…" else "恢复此修订")
            }
        }
    }
}

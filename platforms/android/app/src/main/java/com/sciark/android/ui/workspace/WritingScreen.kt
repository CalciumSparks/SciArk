package com.sciark.android.ui.workspace

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.AutosaveUiState
import com.sciark.android.data.Bibliography
import com.sciark.android.data.BibliographyUiState
import com.sciark.android.data.CitationNode
import com.sciark.android.data.CitationNodes
import com.sciark.android.data.CitationText
import com.sciark.android.data.CitationUiState
import com.sciark.android.data.DraftEditorMode
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.DraftSummary
import com.sciark.android.data.DraftTemplate
import com.sciark.android.data.DraftVersionSummary
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.StoredPaper
import com.sciark.android.data.TemplatesUiState
import com.sciark.android.data.TypesetUiState
import com.sciark.android.data.Typesetting
import com.sciark.android.data.VersionsUiState
import com.sciark.android.data.WritingAutosave
import com.sciark.android.data.WritingDrafts
import com.sciark.android.data.WritingHistory
import com.sciark.android.data.WritingTemplates
import com.sciark.android.data.WritingText
import com.sciark.android.data.WritingUiState
import com.sciark.android.typeset.NativeTypeset
import com.sciark.android.typeset.NativeTypesetUiState
import com.sciark.android.typeset.TypesetOptions
import com.sciark.android.ui.components.DemoCoreNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.Signal
import com.sciark.android.ui.theme.SignalDark
import com.sciark.android.ui.theme.SignalSoft

/** 写作舱回调集合，避免 [WorkspaceScreen] 的参数列表继续膨胀。 */
data class WritingCallbacks(
    val onRetryList: () -> Unit,
    val onRetryDocument: () -> Unit,
    val onSelectDraft: (String) -> Unit,
    val onNewDraft: () -> Unit,
    val onTitleChange: (String) -> Unit,
    val onModeChange: (DraftEditorMode) -> Unit,
    val onSelectSection: (Int) -> Unit,
    val onLatexChange: (String) -> Unit,
    val onSectionContentChange: (String) -> Unit,
    val onAddSection: () -> Unit,
    val onSave: () -> Unit,
    val onRetryTypeset: () -> Unit,
    val onLatexSelectionChange: (Int, Int) -> Unit,
    val onOpenTemplates: () -> Unit,
    val onCloseTemplates: () -> Unit,
    val onRetryTemplates: () -> Unit,
    val onStartFromTemplate: (DraftTemplate) -> Unit,
    val onOpenVersions: () -> Unit,
    val onCloseVersions: () -> Unit,
    val onRetryVersions: () -> Unit,
    val onVersionLabelChange: (String) -> Unit,
    val onSnapshotVersion: () -> Unit,
    val onRestoreVersion: (String) -> Unit,
    val onOpenCitations: () -> Unit,
    val onCloseCitations: () -> Unit,
    val onRetryCitations: () -> Unit,
    val onCitationQueryChange: (String) -> Unit,
    val onToggleCitation: (String) -> Unit,
    val onInsertCitations: () -> Unit,
    // M3.3 结构化引用节点（drafts.citations/saveCitation/deleteCitation）。
    val onToggleStructured: () -> Unit = {},
    val onStructuredPaperSelect: (String) -> Unit = {},
    val onLocatorChange: (String) -> Unit = {},
    val onPrefixChange: (String) -> Unit = {},
    val onSuffixChange: (String) -> Unit = {},
    val onInsertStructured: () -> Unit = {},
    val onDeleteStructured: (String) -> Unit = {},
    val onRetryStructured: () -> Unit = {},
    // M3.3 原生 PDF（非 LaTeX）与 LaTeX 源码导出。
    val onExportNativeTypeset: (Context) -> Unit = {},
    val onExportLatex: (Context) -> Unit = {},
    // M3.4 排版设置（typeset.options，客户端 Sidecar，不经内核）。
    val onTypesetFontSize: (Float) -> Unit = {},
    val onTypesetLineSpacing: (Float) -> Unit = {},
    val onTypesetMargin: (Float) -> Unit = {},
    val onToggleToc: (Boolean) -> Unit = {},
    val onTogglePageNumbers: (Boolean) -> Unit = {},
    val onResetTypesetOptions: () -> Unit = {},
    // M3.4 参考文献：drafts.bibliography / drafts.renumberCitations。
    val onOpenBibliography: () -> Unit = {},
    val onCloseBibliography: () -> Unit = {},
    val onRetryBibliography: () -> Unit = {},
    val onInsertBibliographyLatex: () -> Unit = {},
    val onInsertBibliographyPlainText: () -> Unit = {},
    val onRequestRenumber: () -> Unit = {},
    val onConfirmRenumber: () -> Unit = {},
    val onCancelRenumber: () -> Unit = {},
)

/**
 * 模块 06 写作舱（M3 基础 / M3.1 排版状态 / M3.2 模板·自动保存·版本·引用）。
 *
 * LaTeX 源码是主编辑模式；章节正文编辑器与源码共用同一份草稿。
 * M3.1 读取 `latex.status` 并展示“桌面端排版”禁用状态：Android 端不编译、不渲染 PDF。
 * M3.2 增加模板新建、2 秒防抖自动保存、历史快照/恢复与文献引用插入。
 */
@Composable
fun WritingScreen(
    project: ProjectSummary,
    writing: WritingUiState,
    coreLabel: String,
    callbacks: WritingCallbacks,
) {
    SectionHeader(
        index = "06",
        title = "写作舱",
        description = "草稿标题、章节与 LaTeX 源码；数据由共享内核持久化",
    )
    Spacer(Modifier.height(10.dp))
    TintedNote(
        text = "LaTeX 源码模式，排版预览 M3.1",
        container = SignalSoft,
        contentColor = SignalDark,
    )
    if (coreLabel == "DemoCore") {
        Spacer(Modifier.height(10.dp))
        DemoCoreNotice(coreLabel)
    }

    Spacer(Modifier.height(20.dp))
    DraftLibraryCard(
        writing = writing,
        callbacks = callbacks,
    )

    Spacer(Modifier.height(18.dp))
    when {
        writing.listError != null -> {
            ErrorNotice(
                message = writing.listError,
                onRetry = callbacks.onRetryList,
                title = "草稿列表读取失败",
            )
            Spacer(Modifier.height(12.dp))
            NoteLine(
                "写作舱依赖内核 0.4 的 drafts.list/get/save。DemoCore 或旧版 " +
                    "libsciark_jni.so 会明确返回 unsupported，本页不会生成演示草稿。",
            )
        }

        writing.documentLoading -> LoadingLine("正在读取草稿…")

        writing.documentError != null -> {
            ErrorNotice(
                message = writing.documentError,
                onRetry = callbacks.onRetryDocument,
                title = "草稿读取失败",
            )
        }

        writing.editor != null -> DraftEditorCard(
            projectId = project.id,
            editor = writing.editor,
            saving = writing.saving,
            saveError = writing.saveError,
            lastSavedAt = writing.lastSavedAt,
            typeset = writing.typeset,
            nativeTypeset = writing.nativeTypeset,
            autosave = writing.autosave,
            templates = writing.templates,
            versions = writing.versions,
            citations = writing.citations,
            bibliography = writing.bibliography,
            restoring = writing.restoring,
            callbacks = callbacks,
        )

        else -> DraftEmptyCard(onNewDraft = callbacks.onNewDraft)
    }

    Spacer(Modifier.height(16.dp))
    NoteLine(
        "草稿保存在共享内核的 SQLite 中；Android 端不直接访问数据库，也不做编译或 PDF 预览。" +
            "自动保存在最后一次编辑 2 秒后触发；恢复历史版本前会先创建快照。",
    )

    if (writing.templates.open) {
        TemplatePickerDialog(
            templates = writing.templates,
            onDismiss = callbacks.onCloseTemplates,
            onRetry = callbacks.onRetryTemplates,
            onPick = callbacks.onStartFromTemplate,
        )
    }
    if (writing.versions.open) {
        VersionHistoryDialog(
            versions = writing.versions,
            onDismiss = callbacks.onCloseVersions,
            onRetry = callbacks.onRetryVersions,
            onLabelChange = callbacks.onVersionLabelChange,
            onSnapshot = callbacks.onSnapshotVersion,
            onRestore = callbacks.onRestoreVersion,
        )
    }
}

@Composable
private fun DraftLibraryCard(
    writing: WritingUiState,
    callbacks: WritingCallbacks,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("草稿")
            Spacer(Modifier.width(8.dp))
            Text(
                text = if (writing.drafts.isEmpty()) {
                    "尚未保存"
                } else {
                    "${writing.drafts.size} 份 · 新→旧"
                },
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            when {
                writing.listLoading -> Pill("读取中…", SignalSoft, SignalDark)
                writing.listError != null -> Pill("不可用", RustSoft, Rust)
                else -> Pill("drafts.list", PineSoft, PineDeep)
            }
        }
        Spacer(Modifier.height(10.dp))
        when {
            writing.listLoading -> LoadingLine("正在读取草稿列表…")
            writing.listError != null -> Text(
                text = "草稿列表暂不可用；错误详情见下方。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )

            else -> DraftRail(
                drafts = writing.drafts,
                selectedId = writing.editor?.id,
                onSelectDraft = callbacks.onSelectDraft,
                onNewDraft = callbacks.onNewDraft,
                onOpenTemplates = callbacks.onOpenTemplates,
            )
        }
    }
}

@Composable
private fun DraftRail(
    drafts: List<DraftSummary>,
    selectedId: String?,
    onSelectDraft: (String) -> Unit,
    onNewDraft: () -> Unit,
    onOpenTemplates: () -> Unit,
) {
    if (drafts.isEmpty()) {
        Text(
            text = "还没有已保存的草稿。已为你打开一份空白草稿，填写标题与正文后点击保存即可写入共享内核。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(10.dp))
    }
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        drafts.forEach { draft ->
            DraftCard(
                draft = draft,
                selected = draft.id == selectedId,
                onClick = { onSelectDraft(draft.id) },
            )
        }
        SelectChip(selected = false, label = "＋ 新建草稿", onClick = onNewDraft)
        SelectChip(selected = false, label = "模板…", onClick = onOpenTemplates)
    }
}

@Composable
private fun DraftCard(
    draft: DraftSummary,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(210.dp)
            .clickable(onClick = onClick)
            .background(if (selected) PineSoft else PaperWhite, MaterialTheme.shapes.medium)
            .border(1.dp, if (selected) Pine else LineSoft, MaterialTheme.shapes.medium)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = draft.title.ifBlank { WritingDrafts.BLANK_TITLE },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (selected) {
                Spacer(Modifier.width(6.dp))
                Pill("当前", Pine, PaperWhite)
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = "${draft.wordCount} 字 · ${draft.sectionCount} 节",
            style = MaterialTheme.typography.labelSmall,
            color = InkSoft,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = "更新 ${formatUpdatedAt(draft.updatedAt)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

@Composable
private fun DraftEditorCard(
    projectId: String,
    editor: DraftEditorState,
    saving: Boolean,
    saveError: String?,
    lastSavedAt: String,
    typeset: TypesetUiState,
    nativeTypeset: NativeTypesetUiState,
    autosave: AutosaveUiState,
    templates: TemplatesUiState,
    versions: VersionsUiState,
    citations: CitationUiState,
    bibliography: BibliographyUiState,
    restoring: Boolean,
    callbacks: WritingCallbacks,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel(if (editor.id == null) "新草稿" else "当前草稿")
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            val statusLabel = WritingAutosave.statusLabel(editor, saving, autosave, lastSavedAt)
            val (statusContainer, statusColor) = when {
                autosave.error != null -> RustSoft to Rust
                saving || autosave.pending -> SignalSoft to SignalDark
                editor.dirty -> RustSoft to Rust
                editor.id == null -> GoldSoft to InkSoft
                else -> PineSoft to PineDeep
            }
            Pill(statusLabel, statusContainer, statusColor)
        }
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = editor.title,
            onValueChange = callbacks.onTitleChange,
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            enabled = !restoring,
            label = { Text("草稿标题") },
            placeholder = { Text("例如：第一章 研究问题") },
            colors = writingFieldColors(),
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = buildString {
                append("${WritingDrafts.totalWordCount(editor)} 字")
                append(" · ${editor.sections.size} 节")
                append(" · ${WritingTemplates.templateName(editor.templateId, templates.templates)}")
                if (autosave.lastAutoSavedAt.isNotBlank()) {
                    append(" · 自动保存 ${formatUpdatedAt(autosave.lastAutoSavedAt)}")
                } else if (lastSavedAt.isNotBlank()) {
                    append(" · 上次保存 ${formatUpdatedAt(lastSavedAt)}")
                }
            },
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "项目 $projectId · 版本 ${versions.versions.size} 条 · 引用 ${citations.selectedIds.size} 篇",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (restoring) {
            Spacer(Modifier.height(10.dp))
            TintedNote(
                text = "正在恢复历史版本；自动保存已暂停，恢复完成前请勿离开。",
                container = SignalSoft,
                contentColor = SignalDark,
            )
        }
        if (autosave.error != null) {
            Spacer(Modifier.height(10.dp))
            ErrorNotice(
                message = autosave.error,
                onRetry = callbacks.onSave,
                title = "自动保存失败",
            )
        }
        if (saveError != null) {
            Spacer(Modifier.height(10.dp))
            ErrorNotice(
                message = saveError,
                onRetry = callbacks.onSave,
                title = "保存失败",
            )
        }
        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SelectChip(
                selected = versions.open,
                label = "历史版本",
                onClick = callbacks.onOpenVersions,
            )
            SelectChip(
                selected = citations.open,
                label = "插入引用",
                onClick = callbacks.onOpenCitations,
            )
            SelectChip(
                selected = citations.structuredOpen,
                label = "结构化引用 [P]",
                onClick = callbacks.onToggleStructured,
            )
            SelectChip(
                selected = templates.open,
                label = "从模板新建",
                onClick = callbacks.onOpenTemplates,
            )
        }
        Spacer(Modifier.height(10.dp))
        PrimaryActionButton(
            text = when {
                restoring -> "正在恢复…"
                saving -> "正在保存…"
                else -> "保存草稿"
            },
            onClick = callbacks.onSave,
            enabled = !saving && !restoring,
        )

        Spacer(Modifier.height(16.dp))
        TypesetCard(
            typeset = typeset,
            onRetry = callbacks.onRetryTypeset,
        )

        Spacer(Modifier.height(12.dp))
        NativeTypesetCard(
            native = nativeTypeset,
            title = editor.title,
            callbacks = callbacks,
        )

        if (citations.open) {
            Spacer(Modifier.height(16.dp))
            CitationPanel(
                citations = citations,
                onQueryChange = callbacks.onCitationQueryChange,
                onToggle = callbacks.onToggleCitation,
                onInsert = callbacks.onInsertCitations,
                onClose = callbacks.onCloseCitations,
                onRetry = callbacks.onRetryCitations,
            )
        }

        if (citations.structuredOpen) {
            Spacer(Modifier.height(16.dp))
            CitationNodePanel(
                citations = citations,
                bibliography = bibliography,
                hasDraftId = editor.id != null,
                callbacks = callbacks,
            )
        }

        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DraftEditorMode.entries.forEach { mode ->
                SelectChip(
                    selected = editor.mode == mode,
                    label = mode.label,
                    onClick = { callbacks.onModeChange(mode) },
                )
            }
        }
        Spacer(Modifier.height(12.dp))
        when (editor.mode) {
            DraftEditorMode.LATEX -> LatexEditor(
                editor = editor,
                enabled = !restoring,
                onLatexChange = callbacks.onLatexChange,
                onSelectionChange = callbacks.onLatexSelectionChange,
            )

            DraftEditorMode.SECTION -> SectionEditor(
                editor = editor,
                enabled = !restoring,
                callbacks = callbacks,
            )
        }
    }
}

@Composable
private fun TypesetCard(
    typeset: TypesetUiState,
    onRetry: () -> Unit,
) {
    val (badgeContainer, badgeColor) = when {
        typeset.loading -> SignalSoft to SignalDark
        typeset.error != null -> RustSoft to Rust
        typeset.available -> PineSoft to PineDeep
        else -> GoldSoft to InkSoft
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperRaised, MaterialTheme.shapes.medium)
            .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel(Typesetting.TITLE)
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            Pill(Typesetting.badge(typeset), badgeContainer, badgeColor)
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = Typesetting.headline(typeset),
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = Typesetting.detail(typeset),
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(10.dp))
        PrimaryActionButton(
            text = Typesetting.actionLabel(typeset),
            onClick = {},
            // M3.1 Android 没有 PDF 编译/预览实现：无论内核是否报告可用都保持禁用，不伪造预览。
            enabled = Typesetting.canCompile(typeset),
        )
        if (Typesetting.canRetry(typeset)) {
            Spacer(Modifier.height(6.dp))
            SelectChip(
                selected = false,
                label = if (typeset.loaded) "重新检查排版状态" else "检查排版状态",
                onClick = onRetry,
            )
        }
    }
}

@Composable
private fun LatexEditor(
    editor: DraftEditorState,
    enabled: Boolean,
    onLatexChange: (String) -> Unit,
    onSelectionChange: (Int, Int) -> Unit,
) {
    OutlinedTextField(
        value = TextFieldValue(
            text = editor.latexSource,
            selection = TextRange(editor.latexSelectionStart, editor.latexSelectionEnd),
        ),
        onValueChange = { value ->
            if (value.text != editor.latexSource) onLatexChange(value.text)
            onSelectionChange(value.selection.start, value.selection.end)
        },
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 300.dp),
        enabled = enabled,
        label = { Text("LaTeX 源码") },
        textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
        placeholder = { Text(LATEX_PLACEHOLDER) },
        minLines = 12,
        colors = writingFieldColors(),
    )
    Spacer(Modifier.height(6.dp))
    Text(
        text = "LaTeX 源码模式，排版预览 M3.1 · 源码 ${WritingText.wordCount(editor.latexSource)} 字",
        style = MaterialTheme.typography.labelSmall,
        color = InkFaint,
    )
}

@Composable
private fun SectionEditor(
    editor: DraftEditorState,
    enabled: Boolean,
    callbacks: WritingCallbacks,
) {
    val section = WritingDrafts.selectedSection(editor)
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        editor.sections.forEachIndexed { index, item ->
            SelectChip(
                selected = index == editor.selectedSection,
                label = item.title.ifBlank { "第 ${index + 1} 节" },
                onClick = { callbacks.onSelectSection(index) },
            )
        }
        SelectChip(selected = false, label = "＋ 新增一节", onClick = callbacks.onAddSection)
    }
    Spacer(Modifier.height(10.dp))
    if (section == null) {
        Text(
            text = "还没有章节；点击「新增一节」开始写作。",
            style = MaterialTheme.typography.bodyMedium,
            color = InkFaint,
        )
        return
    }
    Text(
        text = "${section.title.ifBlank { "第 ${editor.selectedSection + 1} 节" }} · " +
            "${WritingText.wordCount(section.content)} 字",
        style = MaterialTheme.typography.labelSmall,
        color = Muted,
    )
    Spacer(Modifier.height(6.dp))
    OutlinedTextField(
        value = section.content,
        onValueChange = callbacks.onSectionContentChange,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 260.dp),
        enabled = enabled,
        label = { Text("章节正文") },
        textStyle = MaterialTheme.typography.bodyMedium,
        placeholder = { Text("在此撰写本章节内容；段落之间保留空行。") },
        minLines = 10,
        colors = writingFieldColors(),
    )
    Spacer(Modifier.height(6.dp))
    NoteLine("章节正文与 LaTeX 源码属于同一份草稿，保存时一起写入内核。")
}

@Composable
private fun CitationPanel(
    citations: CitationUiState,
    onQueryChange: (String) -> Unit,
    onToggle: (String) -> Unit,
    onInsert: () -> Unit,
    onClose: () -> Unit,
    onRetry: () -> Unit,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("插入引用")
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            Pill("papers.list + papers.bibtex", PineSoft, PineDeep)
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = "在 LaTeX 源码光标处插入 \\cite{...}，并把内核生成的 thebibliography 合并进源码。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(10.dp))
        when {
            citations.error != null -> ErrorNotice(
                message = citations.error.orEmpty(),
                onRetry = onRetry,
                title = "课题文献读取失败",
            )

            citations.loading -> LoadingLine("正在读取课题文献…")

            else -> {
                if (citations.papers.isEmpty()) {
                    Text(
                        text = "课题文献库为空；请先在文献雷达导入文献，再插入引用。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                } else {
                    OutlinedTextField(
                        value = citations.query,
                        onValueChange = onQueryChange,
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        label = { Text("筛选文献（标题 / 作者 / 期刊 / 年份）") },
                        colors = writingFieldColors(),
                    )
                    Spacer(Modifier.height(8.dp))
                    val filtered = CitationText.filterPapers(citations.papers, citations.query)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 300.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        if (filtered.isEmpty()) {
                            Text(
                                text = "没有匹配的文献。",
                                style = MaterialTheme.typography.bodySmall,
                                color = InkFaint,
                                modifier = Modifier.padding(vertical = 8.dp),
                            )
                        }
                        filtered.forEach { paper ->
                            CitationRow(
                                paper = paper,
                                selected = paper.id in citations.selectedIds,
                                onClick = { onToggle(paper.id) },
                            )
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    text = if (citations.selectedIds.isEmpty()) {
                        "尚未选择文献。"
                    } else {
                        "已选 ${citations.selectedIds.size} 篇 · 引用键由 papers.bibtex 生成"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                if (citations.lastInsertedKeys.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = "上次插入：${citations.lastInsertedKeys.joinToString(", ")}",
                        style = MaterialTheme.typography.labelSmall,
                        color = PineDeep,
                    )
                }
                if (citations.insertError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(
                        message = citations.insertError.orEmpty(),
                        onRetry = onInsert,
                        title = "引用插入失败",
                    )
                }
                Spacer(Modifier.height(10.dp))
                PrimaryActionButton(
                    text = when {
                        citations.inserting -> "正在生成引用…"
                        citations.selectedIds.isEmpty() -> "选择文献后插入引用"
                        else -> "插入 ${citations.selectedIds.size} 条引用"
                    },
                    onClick = onInsert,
                    enabled = citations.selectedIds.isNotEmpty() && !citations.inserting,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        TextButton(onClick = onClose) {
            Text("收起引用面板", style = MaterialTheme.typography.labelMedium, color = Muted)
        }
    }
}

@Composable
private fun TypesetOptionsEditor(
    options: TypesetOptions,
    callbacks: WritingCallbacks,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperWhite, MaterialTheme.shapes.small)
            .border(1.dp, LineSoft, MaterialTheme.shapes.small)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("排版设置")
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            TextButton(onClick = callbacks.onResetTypesetOptions) {
                Text("重置", style = MaterialTheme.typography.labelMedium, color = Muted)
            }
        }
        Text(
            text = "字号、行距与页边距只影响本机原生 PDF 导出；目录与页码写入页眉页脚。",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(6.dp))
        TypesetSlider(
            label = "正文字号",
            valueLabel = "${options.fontSizeLabel()} pt",
            value = options.fontSizePt,
            range = TypesetOptions.MIN_FONT_SIZE..TypesetOptions.MAX_FONT_SIZE,
            steps = 5,
            onChange = callbacks.onTypesetFontSize,
        )
        TypesetSlider(
            label = "行距",
            valueLabel = options.lineSpacingLabel(),
            value = options.lineSpacing,
            range = TypesetOptions.MIN_LINE_SPACING..TypesetOptions.MAX_LINE_SPACING,
            steps = 9,
            onChange = callbacks.onTypesetLineSpacing,
        )
        TypesetSlider(
            label = "页边距",
            valueLabel = "${options.marginPt.toInt()} pt",
            value = options.marginPt,
            range = TypesetOptions.MIN_MARGIN..TypesetOptions.MAX_MARGIN,
            steps = 17,
            onChange = callbacks.onTypesetMargin,
        )
        TypesetSwitch(
            label = "生成目录页",
            checked = options.includeToc,
            onChange = callbacks.onToggleToc,
        )
        TypesetSwitch(
            label = "页脚页码（第 N 页）",
            checked = options.pageNumbers,
            onChange = callbacks.onTogglePageNumbers,
        )
    }
}

@Composable
private fun TypesetSlider(
    label: String,
    valueLabel: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    steps: Int,
    onChange: (Float) -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = MaterialTheme.typography.labelMedium, color = Ink)
            Spacer(Modifier.weight(1f))
            Text(valueLabel, style = MaterialTheme.typography.labelMedium, color = PineDeep)
        }
        Slider(
            value = value.coerceIn(range.start, range.endInclusive),
            onValueChange = onChange,
            valueRange = range,
            steps = steps,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun TypesetSwitch(
    label: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = Ink,
            modifier = Modifier.weight(1f),
        )
        Switch(checked = checked, onCheckedChange = onChange)
    }
}

@Composable
private fun NativeTypesetCard(
    native: NativeTypesetUiState,
    title: String,
    callbacks: WritingCallbacks,
) {
    val context = LocalContext.current
    var shareError by remember { mutableStateOf<String?>(null) }
    val (badgeContainer, badgeColor) = when {
        native.exporting -> SignalSoft to SignalDark
        native.error.isNotBlank() -> RustSoft to Rust
        native.path.isNotBlank() -> PineSoft to PineDeep
        else -> GoldSoft to InkSoft
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperRaised, MaterialTheme.shapes.medium)
            .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel(NativeTypeset.TITLE)
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            Pill(NativeTypeset.badge(native.exporting, native.error.ifBlank { null }, native.path), badgeContainer, badgeColor)
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = NativeTypeset.headline(native.path, native.pages),
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = NativeTypeset.NOTE,
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(10.dp))
        TypesetOptionsEditor(
            options = native.options,
            callbacks = callbacks,
        )
        Spacer(Modifier.height(10.dp))
        PrimaryActionButton(
            text = when {
                native.exporting -> "正在生成原生 PDF…"
                else -> "生成原生 PDF（非 LaTeX）"
            },
            onClick = {
                shareError = null
                callbacks.onExportNativeTypeset(context)
            },
            enabled = !native.exporting,
        )
        Spacer(Modifier.height(6.dp))
        Text(
            text = "当前设置：${native.options.summary()}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            SelectChip(
                selected = false,
                label = NativeTypeset.LATEX_ACTION,
                onClick = { callbacks.onExportLatex(context) },
            )
        }
        if (native.error.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = native.error,
                onRetry = { callbacks.onExportNativeTypeset(context) },
                title = "原生 PDF 生成失败",
            )
        }
        if (native.latexError.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = native.latexError,
                onRetry = { callbacks.onExportLatex(context) },
                title = "LaTeX 源码导出失败",
            )
        }
        if (native.path.isNotBlank()) {
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = NativeTypeset.summary(native.path, native.pages),
                        style = MaterialTheme.typography.bodySmall,
                        color = PineDeep,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "文件：${NativeTypeset.fileName(title)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
                TextButton(onClick = { shareError = PdfShare.share(context, native.path, title) }) {
                    Text("分享", style = MaterialTheme.typography.labelMedium, color = PineDeep)
                }
            }
        }
        if (native.latexPath.isNotBlank()) {
            Spacer(Modifier.height(6.dp))
            Text(
                text = "LaTeX 源码：${native.latexPath}",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = "源码可在桌面端用 xelatex/pdflatex 编译；Android 端不运行 TeX 引擎。",
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
        }
        shareError?.let { message ->
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = message, title = "分享失败")
        }
    }
}

@Composable
private fun CitationNodePanel(
    citations: CitationUiState,
    bibliography: BibliographyUiState,
    hasDraftId: Boolean,
    callbacks: WritingCallbacks,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("结构化引用")
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            Pill("drafts.citations", PineSoft, PineDeep)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = "选择文献并生成 [P<n>] 标记：节点与位置信息保存在内核，正文只保留标记。" +
                " Markdown/LaTeX 正文都按纯文本处理。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(10.dp))

        when {
            !hasDraftId -> TintedNote(
                "当前草稿尚未保存。请先保存草稿，再插入结构化引用。",
                GoldSoft,
                InkSoft,
            )

            citations.nodesError != null -> ErrorNotice(
                message = citations.nodesError.orEmpty(),
                onRetry = callbacks.onRetryStructured,
                title = "结构化引用读取失败",
            )

            citations.nodesLoading -> LoadingLine("正在读取结构化引用…")

            else -> {
                if (citations.papers.isEmpty()) {
                    Text(
                        text = "课题文献库为空；请先在文献雷达导入文献。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                } else {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .heightIn(max = 220.dp)
                            .verticalScroll(rememberScrollState()),
                    ) {
                        citations.papers.forEach { paper ->
                            CitationRow(
                                paper = paper,
                                selected = citations.nodePaperId == paper.id,
                                onClick = { callbacks.onStructuredPaperSelect(paper.id) },
                            )
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                val markerPreview = CitationNodes.defaultMarker(citations.papers, citations.nodePaperId)
                Text(
                    text = if (markerPreview.isBlank()) {
                        "标记由 papers.list 中的位置生成（如 [P3]）；请先选择文献。"
                    } else {
                        "将插入标记：$markerPreview（由 papers.list 位置生成，可手动改正文）"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = if (markerPreview.isBlank()) InkFaint else PineDeep,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = citations.nodeLocator,
                    onValueChange = callbacks.onLocatorChange,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("定位（可选，如 p.3 / §2.1）") },
                    colors = writingFieldColors(),
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = citations.nodePrefix,
                        onValueChange = callbacks.onPrefixChange,
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        label = { Text("前缀") },
                        colors = writingFieldColors(),
                    )
                    OutlinedTextField(
                        value = citations.nodeSuffix,
                        onValueChange = callbacks.onSuffixChange,
                        modifier = Modifier.weight(1f),
                        singleLine = true,
                        label = { Text("后缀") },
                        colors = writingFieldColors(),
                    )
                }
                Spacer(Modifier.height(10.dp))
                PrimaryActionButton(
                    text = when {
                        citations.nodeSaving -> "正在保存引用节点…"
                        else -> "插入结构化引用"
                    },
                    onClick = callbacks.onInsertStructured,
                    enabled = !citations.nodeSaving,
                )
                if (citations.nodeError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(
                        message = citations.nodeError.orEmpty(),
                        onRetry = callbacks.onInsertStructured,
                        title = "结构化引用失败",
                    )
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    text = if (citations.nodes.isEmpty()) {
                        "尚未插入结构化引用节点。"
                    } else {
                        "已插入 ${citations.nodes.size} 条 · ${CitationNodes.summary(citations.nodes)}"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                if (citations.lastInsertedMarker.isNotBlank()) {
                    Text(
                        text = "上次插入：${citations.lastInsertedMarker}",
                        style = MaterialTheme.typography.labelSmall,
                        color = PineDeep,
                    )
                }
                Spacer(Modifier.height(6.dp))
                citations.nodes.forEach { node ->
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = CitationNodes.label(node),
                            style = MaterialTheme.typography.bodySmall,
                            color = Ink,
                            modifier = Modifier.weight(1f),
                        )
                        val extras = listOf(node.prefix, node.suffix)
                            .filter { it.isNotBlank() }
                            .joinToString(" ")
                        if (extras.isNotBlank()) {
                            Text(
                                text = extras,
                                style = MaterialTheme.typography.labelSmall,
                                color = InkFaint,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                        }
                        TextButton(
                            onClick = { callbacks.onDeleteStructured(node.id) },
                            enabled = !citations.nodeSaving,
                        ) {
                            Text("删除", style = MaterialTheme.typography.labelMedium, color = Rust)
                        }
                    }
                }
            }
        }

        Spacer(Modifier.height(12.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SelectChip(
                selected = bibliography.open,
                label = "生成参考文献",
                onClick = callbacks.onOpenBibliography,
            )
            SelectChip(
                selected = bibliography.renumberOpen,
                label = "重新编号",
                onClick = callbacks.onRequestRenumber,
            )
            Spacer(Modifier.weight(1f))
            when {
                bibliography.renumberOrphans.isNotEmpty() ->
                    Pill("${bibliography.renumberOrphans.size} 个孤立标记", RustSoft, Rust)
                bibliography.loaded ->
                    Pill("${bibliography.total} 条 · [P]", PineSoft, PineDeep)
                else -> Pill("drafts.bibliography", PineSoft, PineDeep)
            }
        }
        if (bibliography.open) {
            Spacer(Modifier.height(10.dp))
            BibliographyPreviewCard(
                bibliography = bibliography,
                callbacks = callbacks,
            )
        }
        if (bibliography.renumberOpen) {
            Spacer(Modifier.height(10.dp))
            RenumberPreviewCard(
                bibliography = bibliography,
                callbacks = callbacks,
            )
        }

        Spacer(Modifier.height(8.dp))
        TextButton(onClick = callbacks.onToggleStructured) {
            Text("收起结构化引用", style = MaterialTheme.typography.labelMedium, color = Muted)
        }
    }
}

/** 参考文献预览：latex / plainText 两种形态，可插入源码或正文末尾。 */
@Composable
private fun BibliographyPreviewCard(
    bibliography: BibliographyUiState,
    callbacks: WritingCallbacks,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperWhite, MaterialTheme.shapes.small)
            .border(1.dp, LineSoft, MaterialTheme.shapes.small)
            .padding(12.dp),
    ) {
        var plainMode by remember { mutableStateOf(false) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("参考文献")
            Spacer(Modifier.width(8.dp))
            Text(
                text = if (bibliography.loaded) "${bibliography.total} 条" else "drafts.bibliography",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = callbacks.onCloseBibliography) {
                Text("收起", style = MaterialTheme.typography.labelMedium, color = Muted)
            }
        }
        when {
            bibliography.loading -> LoadingLine("正在汇总参考文献…")

            bibliography.error != null -> ErrorNotice(
                message = bibliography.error.orEmpty(),
                onRetry = callbacks.onRetryBibliography,
                title = "参考文献生成失败",
            )

            else -> {
                bibliography.missingNotice?.let { notice ->
                    Spacer(Modifier.height(6.dp))
                    TintedNote(notice, GoldSoft, InkSoft)
                }
                bibliography.orphanNotice?.let { notice ->
                    Spacer(Modifier.height(6.dp))
                    TintedNote(notice, RustSoft, Rust)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SelectChip(
                        selected = !plainMode,
                        label = "LaTeX thebibliography",
                        onClick = { plainMode = false },
                    )
                    SelectChip(
                        selected = plainMode,
                        label = "纯文本编号",
                        onClick = { plainMode = true },
                    )
                }
                Spacer(Modifier.height(8.dp))
                val preview = if (plainMode) bibliography.previewPlainText() else bibliography.previewLatex()
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 220.dp)
                        .background(PaperRaised, MaterialTheme.shapes.small)
                        .padding(10.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(
                        text = preview.ifBlank { "尚无引用节点可生成参考文献。" },
                        style = MaterialTheme.typography.bodySmall,
                        color = Ink,
                        fontFamily = FontFamily.Monospace,
                    )
                }
                if (bibliography.entries.isNotEmpty()) {
                    Spacer(Modifier.height(8.dp))
                    bibliography.entries.forEach { entry ->
                        Text(
                            text = Bibliography.entryLabel(entry) +
                                if (entry.aliases.isEmpty()) "" else " · 别名 ${entry.aliases.joinToString(" ")}",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SelectChip(
                        selected = false,
                        label = "插入 LaTeX 源码",
                        onClick = callbacks.onInsertBibliographyLatex,
                    )
                    SelectChip(
                        selected = false,
                        label = "插入正文末尾",
                        onClick = callbacks.onInsertBibliographyPlainText,
                    )
                }
                if (bibliography.lastInserted.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = bibliography.lastInserted,
                        style = MaterialTheme.typography.labelSmall,
                        color = PineDeep,
                    )
                }
                if (bibliography.insertError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(
                        message = bibliography.insertError.orEmpty(),
                        onRetry = callbacks.onInsertBibliographyLatex,
                        title = "插入参考文献失败",
                    )
                }
            }
        }
    }
}

/** 重新编号确认：先预览映射与孤立标记，确认后才写回正文。 */
@Composable
private fun RenumberPreviewCard(
    bibliography: BibliographyUiState,
    callbacks: WritingCallbacks,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(GoldSoft, MaterialTheme.shapes.small)
            .border(1.dp, LineSoft, MaterialTheme.shapes.small)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("引用重新编号")
            Spacer(Modifier.width(8.dp))
            Text(
                text = "drafts.renumberCitations",
                style = MaterialTheme.typography.labelSmall,
                color = InkSoft,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = callbacks.onCancelRenumber) {
                Text("取消", style = MaterialTheme.typography.labelMedium, color = Muted)
            }
        }
        when {
            bibliography.renumberLoading -> LoadingLine("正在计算新的编号…")

            bibliography.renumberError != null -> ErrorNotice(
                message = bibliography.renumberError.orEmpty(),
                onRetry = callbacks.onRequestRenumber,
                title = "重新编号失败",
            )

            bibliography.renumberReady -> {
                Text(
                    text = if (bibliography.renumberChanged) {
                        "将按首次出现顺序重排 ${bibliography.renumberMapping.size} 处引用标记。"
                    } else {
                        "引用编号已连续，无需调整。"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = Ink,
                )
                if (bibliography.renumberMapping.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = bibliography.renumberMapping.joinToString(" · ") {
                            "[P${it.from}] → [P${it.to}]"
                        },
                        style = MaterialTheme.typography.labelSmall,
                        color = InkSoft,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                bibliography.orphanNotice?.let { notice ->
                    Spacer(Modifier.height(6.dp))
                    TintedNote(notice, RustSoft, Rust)
                }
                Spacer(Modifier.height(8.dp))
                TintedNote(
                    text = "确认后写回正文并触发自动保存；写回前请确认正文已保存。",
                    container = SignalSoft,
                    contentColor = SignalDark,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SelectChip(
                        selected = true,
                        label = if (bibliography.renumberChanged) "确认写回" else "知道了",
                        onClick = callbacks.onConfirmRenumber,
                    )
                }
            }

            else -> LoadingLine("准备重新编号…")
        }
    }
}

@Composable
private fun CitationRow(
    paper: StoredPaper,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 3.dp)
            .clickable(onClick = onClick)
            .background(if (selected) PineSoft else PaperWhite, MaterialTheme.shapes.medium)
            .border(1.dp, if (selected) Pine else LineSoft, MaterialTheme.shapes.medium)
            .padding(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = paper.title.ifBlank { "未命名文献" },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (selected) {
                Spacer(Modifier.width(6.dp))
                Pill("✓ 已选", Pine, PaperWhite)
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = listOf(
                CitationText.paperLabel(paper),
                paper.venue,
                paper.id,
            ).filter { it.isNotBlank() }.joinToString(" · "),
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun TemplatePickerDialog(
    templates: TemplatesUiState,
    onDismiss: () -> Unit,
    onRetry: () -> Unit,
    onPick: (DraftTemplate) -> Unit,
) {
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = PaperWhite,
        title = {
            Text("从模板新建", style = MaterialTheme.typography.titleLarge, color = Ink)
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 480.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(
                    text = "模板由共享内核 `drafts.templates` 提供；选中后创建一份尚未落库的草稿，" +
                        "LaTeX 源码与章节标题来自模板。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(10.dp))
                when {
                    templates.loading -> LoadingLine("正在读取模板…")

                    templates.error != null -> {
                        ErrorNotice(
                            message = templates.error,
                            onRetry = onRetry,
                            title = "模板读取失败",
                        )
                    }

                    templates.templates.isEmpty() -> Text(
                        text = "内核未返回模板。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )

                    else -> templates.templates.forEach { template ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp)
                                .clickable { onPick(template) }
                                .background(PaperRaised, MaterialTheme.shapes.medium)
                                .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
                                .padding(12.dp),
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    text = template.name,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = Ink,
                                    modifier = Modifier.weight(1f),
                                )
                                Pill(
                                    text = WritingTemplates.languageLabel(template.language),
                                    container = PineSoft,
                                    contentColor = PineDeep,
                                )
                            }
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = template.description,
                                style = MaterialTheme.typography.bodySmall,
                                color = InkFaint,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = "${template.sectionTitles.size} 个初始章节 · ${WritingText.wordCount(template.latexSource)} 字源码",
                                style = MaterialTheme.typography.labelSmall,
                                color = Muted,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("取消", color = Muted)
            }
        },
    )
}

@Composable
private fun VersionHistoryDialog(
    versions: VersionsUiState,
    onDismiss: () -> Unit,
    onRetry: () -> Unit,
    onLabelChange: (String) -> Unit,
    onSnapshot: () -> Unit,
    onRestore: (String) -> Unit,
) {
    var confirmVersion by remember { mutableStateOf<DraftVersionSummary?>(null) }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = PaperWhite,
        title = {
            Text("历史版本", style = MaterialTheme.typography.titleLarge, color = Ink)
        },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 520.dp)
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(
                    text = "快照由内核 `drafts.versions/snapshot/restore` 保存；恢复前会先为当前草稿" +
                        "创建一份「${WritingHistory.PRE_RESTORE_LABEL}」。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(10.dp))
                OutlinedTextField(
                    value = versions.label,
                    onValueChange = onLabelChange,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    enabled = !versions.restoring && !versions.snapshotting,
                    label = { Text("快照标签（可留空）") },
                    placeholder = { Text("例如：方法一节重写前") },
                    colors = writingFieldColors(),
                )
                Spacer(Modifier.height(8.dp))
                TextButton(
                    onClick = onSnapshot,
                    enabled = !versions.snapshotting && !versions.restoring,
                ) {
                    Text(
                        text = if (versions.snapshotting) "正在创建快照…" else "＋ 创建快照",
                        color = if (versions.snapshotting) Muted else PineDeep,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
                if (versions.restoring) {
                    LoadingLine("正在恢复历史版本…")
                }
                if (versions.error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(
                        message = versions.error,
                        onRetry = onRetry,
                        title = "版本历史读取失败",
                    )
                }
                if (versions.restoreError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(
                        message = versions.restoreError,
                        onRetry = onDismiss,
                        title = "恢复未完成",
                    )
                }
                Spacer(Modifier.height(8.dp))
                when {
                    versions.loading -> LoadingLine("正在读取版本历史…")

                    versions.versions.isEmpty() && versions.error == null -> Text(
                        text = "还没有历史快照。手动保存或编辑后，可在此创建快照。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )

                    else -> versions.versions.forEach { version ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 3.dp)
                                .background(PaperRaised, MaterialTheme.shapes.medium)
                                .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
                                .padding(10.dp),
                        ) {
                            Text(
                                text = WritingHistory.labelOrFallback(version),
                                style = MaterialTheme.typography.titleSmall,
                                color = Ink,
                            )
                            Spacer(Modifier.height(3.dp))
                            Text(
                                text = "${version.title.ifBlank { WritingDrafts.BLANK_TITLE }} · " +
                                    "${version.wordCount} 字 · ${formatUpdatedAt(version.createdAt)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = InkFaint,
                            )
                            Spacer(Modifier.height(4.dp))
                            TextButton(
                                onClick = { confirmVersion = version },
                                enabled = !versions.restoring,
                            ) {
                                Text(
                                    text = if (versions.restoring) "恢复中…" else "恢复到该版本",
                                    color = if (versions.restoring) Muted else Rust,
                                    style = MaterialTheme.typography.labelMedium,
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("关闭", color = Muted)
            }
        },
    )
    confirmVersion?.let { version ->
        AlertDialog(
            onDismissRequest = { confirmVersion = null },
            containerColor = PaperWhite,
            title = {
                Text("确认恢复？", style = MaterialTheme.typography.titleLarge, color = Ink)
            },
            text = {
                Text(
                    text = "将先把当前草稿保存为「${WritingHistory.PRE_RESTORE_LABEL}」，再恢复到" +
                        "「${WritingHistory.labelOrFallback(version)}」。恢复会覆盖当前标题、章节与 LaTeX 源码。",
                    style = MaterialTheme.typography.bodyMedium,
                    color = InkSoft,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmVersion = null
                        onRestore(version.id)
                    },
                ) {
                    Text("确认恢复", color = Rust)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmVersion = null }) {
                    Text("取消", color = Muted)
                }
            },
        )
    }
}

@Composable
private fun DraftEmptyCard(onNewDraft: () -> Unit) {
    SectionCard {
        Text("尚无草稿", style = MaterialTheme.typography.titleLarge, color = Ink)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "草稿列表为空。可以新建一份空白草稿，首次保存后由共享内核写入。",
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
        )
        Spacer(Modifier.height(12.dp))
        PrimaryActionButton(text = "新建草稿", onClick = onNewDraft)
    }
}

@Composable
private fun LoadingLine(text: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircularProgressIndicator(
            modifier = Modifier.width(18.dp).height(18.dp),
            strokeWidth = 2.dp,
            color = Pine,
        )
        Spacer(Modifier.width(12.dp))
        Text(text, style = MaterialTheme.typography.bodyMedium, color = InkFaint)
    }
}

@Composable
private fun writingFieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = Ink,
    unfocusedTextColor = Ink,
    focusedContainerColor = PaperRaised,
    unfocusedContainerColor = PaperRaised,
    cursorColor = Pine,
    focusedBorderColor = Pine,
    unfocusedBorderColor = Line,
    focusedLabelColor = Pine,
    unfocusedLabelColor = Muted,
    focusedPlaceholderColor = Muted,
    unfocusedPlaceholderColor = Muted,
)

private const val LATEX_PLACEHOLDER =
    "\\documentclass{article}\n" +
        "\\begin{document}\n" +
        "\\section{研究问题}\n" +
        "% 在此撰写 LaTeX 源码\n" +
        "\\end{document}"

package com.sciark.android.ui.workspace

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
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.DraftEditorMode
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.DraftSummary
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.TypesetUiState
import com.sciark.android.data.Typesetting
import com.sciark.android.data.WritingDrafts
import com.sciark.android.data.WritingText
import com.sciark.android.data.WritingUiState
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
)

/**
 * 模块 06 写作舱（M3 基础 / M3.1）。
 *
 * LaTeX 源码是主编辑模式；章节正文编辑器与源码共用同一份草稿。
 * M3.1 读取 `latex.status` 并展示“桌面端排版”禁用状态：Android 端不编译、不渲染 PDF。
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
            callbacks = callbacks,
        )

        else -> DraftEmptyCard(onNewDraft = callbacks.onNewDraft)
    }

    Spacer(Modifier.height(16.dp))
    NoteLine(
        "草稿保存在共享内核的 SQLite 中；Android 端不直接访问数据库，也不做编译或 PDF 预览。",
    )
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
    callbacks: WritingCallbacks,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel(if (editor.id == null) "新草稿" else "当前草稿")
            Spacer(Modifier.width(8.dp))
            Spacer(Modifier.weight(1f))
            when {
                saving -> Pill("保存中…", SignalSoft, SignalDark)
                editor.dirty -> Pill("未保存修改", RustSoft, Rust)
                editor.id == null -> Pill("未写入内核", GoldSoft, InkSoft)
                else -> Pill("已保存", PineSoft, PineDeep)
            }
        }
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = editor.title,
            onValueChange = callbacks.onTitleChange,
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            label = { Text("草稿标题") },
            placeholder = { Text("例如：第一章 研究问题") },
            colors = writingFieldColors(),
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = buildString {
                append("${WritingDrafts.totalWordCount(editor)} 字")
                append(" · ${editor.sections.size} 节")
                when {
                    editor.id == null -> append(" · 尚未保存")
                    lastSavedAt.isNotBlank() ->
                        append(" · 上次保存 ${formatUpdatedAt(lastSavedAt)}")

                    else -> Unit
                }
            },
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "项目 $projectId · 模板 ${editor.templateId ?: "默认"}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (saveError != null) {
            Spacer(Modifier.height(10.dp))
            ErrorNotice(
                message = saveError,
                onRetry = callbacks.onSave,
                title = "保存失败",
            )
        }
        Spacer(Modifier.height(12.dp))
        PrimaryActionButton(
            text = if (saving) "正在保存…" else "保存草稿",
            onClick = callbacks.onSave,
            enabled = !saving,
        )

        Spacer(Modifier.height(16.dp))
        TypesetCard(
            typeset = typeset,
            onRetry = callbacks.onRetryTypeset,
        )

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
            DraftEditorMode.LATEX -> LatexEditor(editor, callbacks.onLatexChange)
            DraftEditorMode.SECTION -> SectionEditor(editor, callbacks)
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
private fun LatexEditor(editor: DraftEditorState, onLatexChange: (String) -> Unit) {
    OutlinedTextField(
        value = editor.latexSource,
        onValueChange = onLatexChange,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 300.dp),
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
private fun SectionEditor(editor: DraftEditorState, callbacks: WritingCallbacks) {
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

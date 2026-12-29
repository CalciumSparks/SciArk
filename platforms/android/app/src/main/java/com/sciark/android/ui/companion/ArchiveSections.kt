package com.sciark.android.ui.companion

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ArchiveKindRules
import com.sciark.android.data.ArchiveLabels
import com.sciark.android.data.EvidenceCardDto
import com.sciark.android.data.ExplainEntryDto
import com.sciark.android.data.GlossaryTermDto
import com.sciark.android.data.MaterialDto
import com.sciark.android.data.NoteDto
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.components.WindowsCompletionNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.Surface
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

/** Callbacks for the 0.25 reading archive sections, supplied by CompanionRoute. */
data class ReadingArchiveCallbacks(
    // materials
    val onImportMaterialPicked: (format: String, cacheFile: File, displayName: String) -> Unit,
    val onImportMaterialError: (String?) -> Unit,
    val onImportMaterialText: (format: String, title: String, text: String) -> Unit,
    val onReloadMaterials: () -> Unit,
    val onPreviewMaterial: (String) -> Unit,
    val onCloseMaterialPreview: () -> Unit,
    val onSnapshotMaterial: (String) -> Unit,
    val onOpenMaterialDiff: (String) -> Unit,
    val onSelectMaterialDiffSnapshot: (String?, String?) -> Unit,
    val onCloseMaterialDiff: () -> Unit,
    val onDeleteMaterial: (String) -> Unit,
    // notes
    val onReloadNotes: () -> Unit,
    val onNoteFilterKind: (String) -> Unit,
    val onNoteFilterFolder: (String?) -> Unit,
    val onNoteQueryChange: (String) -> Unit,
    val onSearchNotes: () -> Unit,
    val onStartNoteCreate: (String) -> Unit,
    val onStartNoteEdit: (NoteDto) -> Unit,
    val onUpdateNoteEditor: (NoteEditorState) -> Unit,
    val onSaveNoteEditor: () -> Unit,
    val onCancelNoteEditor: () -> Unit,
    val onStartNoteLink: (NoteDto) -> Unit,
    val onUpdateNoteLinkEditor: (NoteLinkEditorState) -> Unit,
    val onSaveNoteLink: () -> Unit,
    val onCancelNoteLink: () -> Unit,
    val onUnlinkNote: (noteId: String, targetType: String, targetId: String) -> Unit,
    val onDeleteNote: (String) -> Unit,
    // glossary
    val onReloadGlossary: () -> Unit,
    val onGlossaryQueryChange: (String) -> Unit,
    val onSearchGlossary: () -> Unit,
    val onStartGlossaryAdd: () -> Unit,
    val onUpdateGlossaryEditor: (GlossaryEditorState) -> Unit,
    val onSaveGlossaryEditor: () -> Unit,
    val onCancelGlossaryEditor: () -> Unit,
    val onDeleteGlossaryTerm: (String) -> Unit,
    // explain history
    val onReloadExplainHistory: () -> Unit,
    val onViewExplainEntry: (ExplainEntryDto) -> Unit,
    val onCloseExplainDetail: () -> Unit,
    val onJumpToExplainSentence: (ExplainEntryDto) -> Unit,
    // evidence extras
    val onRevalidateAllEvidence: () -> Unit,
    val onShowEvidenceDiff: (String) -> Unit,
    val onCloseEvidenceDiff: () -> Unit,
)

/** Card border tint for the highlight state in reading hits. */
internal val HighlightBorder = Pine

@Composable
fun MaterialImportSection(
    archive: ReadingArchiveState,
    callbacks: ReadingArchiveCallbacks,
) {
    val context = LocalContext.current
    var pasteOpen by remember { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            // SAF copy is blocking I/O; run on a worker and surface the result through the VM.
            runBlocking(Dispatchers.IO) { MaterialPicker.copyToCache(context, uri) }
        }.onSuccess { (file, displayName) ->
            val format = ArchiveLabels.formatFromFileName(displayName)
                ?: ArchiveLabels.formatFromMime(MaterialPicker.queryMime(context, uri))
            if (format == null) {
                file.delete()
                callbacks.onImportMaterialError(
                    "无法根据文件名判断格式（支持 PDF、DOCX、Markdown、TXT、RIS、BibTeX）：$displayName",
                )
                return@onSuccess
            }
            callbacks.onImportMaterialPicked(format, file, displayName)
        }.onFailure { failure ->
            callbacks.onImportMaterialError(failure.message ?: "读取所选文件失败")
        }
    }
    val caps = archive.materialsCapabilities

    SectionCard {
        Text("导入学习材料", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "支持 PDF、DOCX、Markdown、TXT、RIS 与 BibTeX；材料经内核解析为可检索的中文段落，并保存内容快照用于差异比对。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(4.dp))
        val ocrNote = when {
            caps == null -> "扫描版 PDF 的 OCR 能力以当前内核报告为准（尚未读取能力信息）。"
            caps.ocr.available -> "当前内核报告 OCR 可用。" + caps.ocr.note.takeIf { it.isNotBlank() }?.let { " $it" }.orEmpty()
            else -> "OCR 不可用：扫描版 PDF 无法自动识别文字" +
                caps.ocr.note.takeIf { it.isNotBlank() }?.let { "（${it.take(120)}）" }.orEmpty() +
                "；请改用文字版 PDF 或粘贴文本。"
        }
        TintedNote(ocrNote, if (caps?.ocr?.available == false || caps == null) GoldSoft else PineSoft, InkSoft)
        if (caps != null) {
            Spacer(Modifier.height(4.dp))
            val formats = caps.formats.joinToString(" · ") { "${it.label.ifBlank { it.id }}(${it.id})" }
            Text(
                "内核 $caps.parserVersion" +
                    (if (caps.limits.maxBytes > 0) " · 单文件 ≤ ${PdfFiles.formatSize(caps.limits.maxBytes)}" else "") +
                    (if (caps.limits.maxTextChars > 0) " · 文本 ≤ ${caps.limits.maxTextChars} 字" else "") +
                    (if (caps.passageChars > 0) " · 段落切分 ${caps.passageChars} 字" else "") +
                    (if (formats.isNotBlank()) "\n格式：$formats" else ""),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (archive.materialImportError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = archive.materialImportError.orEmpty(), title = "导入学习材料未完成")
        }
        if (archive.materialsNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(archive.materialsNotice.orEmpty(), PineSoft, PineDeep)
        }
        if (archive.importingMaterial) {
            Spacer(Modifier.height(8.dp))
            Text("正在导入并解析材料（复制到应用缓存 → 内核解析）…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(
                onClick = {
                    callbacks.onImportMaterialError(null)
                    picker.launch(ArchiveLabels.materialMimeTypes)
                },
                enabled = !archive.importingMaterial,
            ) { Text("选择文件导入") }
            OutlinedButton(
                onClick = { pasteOpen = true },
                enabled = !archive.importingMaterial,
            ) { Text("粘贴文本导入") }
        }
        Spacer(Modifier.height(6.dp))
        WindowsCompletionNote(
            "PDF 版面 OCR 在 Windows 完成；这里导入的材料可用于段落检索、快照差异与证据卡。",
        )
    }

    if (pasteOpen) {
        MaterialPasteDialog(
            onDismiss = { pasteOpen = false },
            onSubmit = { format, title, text ->
                pasteOpen = false
                callbacks.onImportMaterialText(format, title, text)
            },
        )
    }
}

@Composable
private fun MaterialPasteDialog(
    onDismiss: () -> Unit,
    onSubmit: (format: String, title: String, text: String) -> Unit,
) {
    var format by remember { mutableStateOf(ArchiveLabels.FORMAT_MD) }
    var title by remember { mutableStateOf("") }
    var text by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("粘贴文本导入") },
        text = {
            Column(modifier = Modifier.heightIn(max = 480.dp).verticalScroll(rememberScrollState())) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SelectChip(format == ArchiveLabels.FORMAT_MD, "Markdown", onClick = { format = ArchiveLabels.FORMAT_MD })
                    SelectChip(format == ArchiveLabels.FORMAT_TXT, "纯文本", onClick = { format = ArchiveLabels.FORMAT_TXT })
                }
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    label = { Text("标题（可选）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    label = { Text("正文（原样交给内核解析）") },
                    minLines = 6,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = { onSubmit(format, title.trim(), text) },
                enabled = text.trim().isNotEmpty(),
            ) { Text("导入", color = Pine) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("取消") } },
    )
}

@Composable
fun MaterialLibrarySection(
    archive: ReadingArchiveState,
    callbacks: ReadingArchiveCallbacks,
) {
    var pendingDelete by remember { mutableStateOf<MaterialDto?>(null) }
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("资料库 · 材料与快照", style = MaterialTheme.typography.titleSmall, color = Ink)
            Text("共 ${archive.materials.size} 份", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "已导入材料按解析状态列出；快照记录每次内容版本，差异视图展示段落级新增、修改与移除。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = callbacks.onReloadMaterials, enabled = !archive.materialsLoading) {
            Text(if (archive.materialsLoading) "读取中…" else "刷新材料")
        }
        if (archive.materialsError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = archive.materialsError.orEmpty(),
                title = "材料列表不可用",
                onRetry = callbacks.onReloadMaterials,
            )
        }
        if (!archive.materialsLoading && archive.materialsLoaded && archive.materials.isEmpty() && archive.materialsError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "还没有学习材料。可在上方「导入学习材料」选择 PDF/DOCX/Markdown/TXT/RIS/BibTeX 或粘贴文本导入。",
                GoldSoft,
                InkSoft,
            )
        }
        archive.materials.forEach { material ->
            Spacer(Modifier.height(10.dp))
            MaterialRow(
                material = material,
                snapshotBusy = archive.materialSnapshotingId == material.id,
                deleting = archive.deletingMaterialId == material.id,
                anyBusy = archive.deletingMaterialId != null || archive.materialSnapshotingId != null,
                onPreview = { callbacks.onPreviewMaterial(material.id) },
                onSnapshot = { callbacks.onSnapshotMaterial(material.id) },
                onDiff = { callbacks.onOpenMaterialDiff(material.id) },
                onDelete = { pendingDelete = material },
            )
        }
    }
    pendingDelete?.let { material ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除学习材料？") },
            text = { Text("将删除「${material.fileName.ifBlank { material.id }}」及其快照与索引段落，且不可恢复。") },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteMaterial(material.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text("取消") } },
        )
    }
}

@Composable
private fun MaterialRow(
    material: MaterialDto,
    snapshotBusy: Boolean,
    deleting: Boolean,
    anyBusy: Boolean,
    onPreview: () -> Unit,
    onSnapshot: () -> Unit,
    onDiff: () -> Unit,
    onDelete: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, RoundedCornerShape(12.dp))
            .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
            .padding(12.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                text = material.fileName.ifBlank { material.id.take(8) },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Spacer(Modifier.width(8.dp))
            Pill(
                text = ArchiveLabels.materialStatusLabel(material.status),
                container = when (material.status) {
                    "parsed" -> PineSoft
                    "needs_manual" -> GoldSoft
                    "failed" -> RustSoft
                    else -> LineSoft
                },
                contentColor = when (material.status) {
                    "parsed" -> PineDeep
                    "needs_manual" -> InkSoft
                    "failed" -> Rust
                    else -> Muted
                },
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${ArchiveLabels.formatLabel(material.kind)} · ${material.pageCount} 页 · ${material.charCount} 字 · ${PdfFiles.formatSize(material.bytes)} · sha ${ArchiveLabels.shortHash(material.sha256)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (material.parserVersion.isNotBlank() || material.ingestedAt.isNotBlank() || material.paperId.isNotBlank()) {
            Text(
                buildList {
                    if (material.parserVersion.isNotBlank()) add("解析器 ${material.parserVersion}")
                    if (material.source.isNotBlank()) add("来源 ${material.source}")
                    if (material.ingestedAt.isNotBlank()) add("导入 ${formatUpdatedAt(material.ingestedAt)}")
                    if (material.paperId.isNotBlank()) add("文献 ${material.paperId.take(8)}")
                }.joinToString(" · "),
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
        }
        if (material.status == "failed" || material.status == "needs_manual") {
            val message = listOf(material.errorCode, material.errorMessage)
                .filter { it.isNotBlank() }
                .joinToString("：")
            if (message.isNotBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(message, style = MaterialTheme.typography.bodySmall, color = Rust)
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedButton(onClick = onPreview, enabled = !deleting) { Text("预览") }
            OutlinedButton(onClick = onSnapshot, enabled = !snapshotBusy && !anyBusy) {
                Text(if (snapshotBusy) "快照中…" else "拍快照")
            }
            OutlinedButton(onClick = onDiff, enabled = !deleting) { Text("快照与差异") }
            OutlinedButton(onClick = onDelete, enabled = !deleting && !anyBusy) {
                Text(if (deleting) "删除中…" else "删除")
            }
        }
    }
}

/**
 * SAF helper for materials and note attachments: copies the chosen document into the app cache
 * on a worker thread so the Rust core can read a real file path (content:// is unusable there).
 */
internal object MaterialPicker {
    fun queryDisplayName(context: Context, uri: Uri, fallback: String): String {
        val raw = runCatching {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst() && !cursor.isNull(0)) cursor.getString(0) else null
            }
        }.getOrNull()
        return PdfFiles.displayName(raw ?: fallback)
    }

    fun queryMime(context: Context, uri: Uri): String? =
        runCatching { context.contentResolver.getType(uri) }.getOrNull()

    /** Copy to `cacheDir/<prefix>-<uuid>.<ext>`; throws IOException with a user-facing message. */
    fun copyToCache(
        context: Context,
        uri: Uri,
        prefix: String = "material",
        maxBytes: Long = MAX_SAFE_COPY_BYTES,
        defaultExtension: String = "bin",
    ): Pair<File, String> {
        val name = queryDisplayName(context, uri, PdfFiles.fallbackNameFromUri(uri.toString()))
        val ext = noteOrMaterialExtension(name) ?: defaultExtension
        return copyToCache(context, uri, name, prefix, ext, maxBytes)
    }

    fun copyToCache(
        context: Context,
        uri: Uri,
        displayName: String,
        prefix: String,
        extension: String,
        maxBytes: Long = MAX_SAFE_COPY_BYTES,
    ): Pair<File, String> {
        val dir = File(context.cacheDir, "$prefix-import")
        if (!dir.exists() && !dir.mkdirs()) throw IOException("无法创建缓存目录")
        val safeExt = extension.lowercase().replace(Regex("[^a-z0-9]"), "").ifEmpty { "bin" }
        val target = File(dir, "$prefix-${UUID.randomUUID()}.$safeExt")
        val input = context.contentResolver.openInputStream(uri)
            ?: throw IOException("无法读取所选文件")
        try {
            input.use { source ->
                target.outputStream().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    var total = 0L
                    while (true) {
                        val read = source.read(buffer)
                        if (read < 0) break
                        if (read == 0) continue
                        total += read
                        if (total > maxBytes) {
                            throw IOException("文件超过 ${maxBytes / (1024 * 1024)} MB 上限，未导入")
                        }
                        output.write(buffer, 0, read)
                    }
                    if (total <= 0L) throw IOException("所选文件为空")
                }
            }
        } catch (failure: Throwable) {
            target.delete()
            throw failure
        }
        return target to displayName
    }

    private fun noteOrMaterialExtension(name: String): String? =
        name.substringAfterLast('.', "").lowercase().takeIf { it.isNotEmpty() && it.length <= 8 }

    /** Shared ceiling for both material and note attachment cache copies (matches PDF import). */
    const val MAX_SAFE_COPY_BYTES: Long = 50L * 1024L * 1024L
}

@Composable
fun MaterialPreviewDialog(preview: MaterialPreviewState, onClose: () -> Unit) {
    val clipboard = LocalClipboardManager.current
    val context = LocalContext.current
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("材料预览") },
        text = {
            Column(modifier = Modifier.heightIn(max = 460.dp).verticalScroll(rememberScrollState())) {
                Text(preview.title, style = MaterialTheme.typography.titleSmall, color = Ink)
                Spacer(Modifier.height(6.dp))
                when {
                    preview.loading -> Text("正在读取材料文本…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    preview.error != null -> ErrorNotice(message = preview.error.orEmpty(), title = "无法读取材料文本")
                    preview.text.isBlank() -> TintedNote(
                        "内核没有返回可显示的文本（可能材料仍在处理、需人工整理或解析失败）。",
                        GoldSoft,
                        InkSoft,
                    )
                    else -> {
                        Text(
                            "${preview.text.length} 字符 · 仅显示解析文本，版式以原文件为准",
                            style = MaterialTheme.typography.labelSmall,
                            color = Muted,
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(preview.text, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                }
            }
        },
        confirmButton = {
            Row {
                if (!preview.loading && preview.error == null && preview.text.isNotBlank()) {
                    TextButton(onClick = {
                        clipboard.setText(AnnotatedString(preview.text))
                        Toast.makeText(context, "已复制材料文本", Toast.LENGTH_SHORT).show()
                    }) { Text("复制文本", color = Pine) }
                }
                TextButton(onClick = onClose) { Text("关闭", color = Pine) }
            }
        },
    )
}

@Composable
fun MaterialDiffDialog(state: MaterialDiffUiState, callbacks: ReadingArchiveCallbacks) {
    val from = state.snapshots.firstOrNull { it.id == state.fromId }
    val to = state.snapshots.firstOrNull { it.id == state.toId }
    AlertDialog(
        onDismissRequest = callbacks.onCloseMaterialDiff,
        title = { Text("快照与差异") },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                Text(state.materialTitle.ifBlank { state.materialId.take(8) }, style = MaterialTheme.typography.titleSmall, color = Ink)
                Spacer(Modifier.height(6.dp))
                if (state.loading) {
                    Text("正在计算材料差异…", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                if (state.error != null) {
                    ErrorNotice(message = state.error.orEmpty(), title = "材料差异不可用")
                }
                if (state.snapshots.isEmpty() && !state.loading && state.error == null) {
                    TintedNote(
                        "该材料还没有快照。请先点「拍快照」保存一个版本；再次导入更新后，可比较两份快照的段落差异。",
                        GoldSoft,
                        InkSoft,
                    )
                } else if (state.snapshots.isNotEmpty()) {
                    Text("基准快照（from）", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Spacer(Modifier.height(4.dp))
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        state.snapshots.forEachIndexed { index, snapshot ->
                            SelectChip(
                                selected = snapshot.id == state.fromId,
                                label = snapshotLabel(snapshot, index),
                                onClick = { callbacks.onSelectMaterialDiffSnapshot(snapshot.id, state.toId) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("对比快照（to）", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Spacer(Modifier.height(4.dp))
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        state.snapshots.forEachIndexed { index, snapshot ->
                            SelectChip(
                                selected = snapshot.id == state.toId,
                                label = snapshotLabel(snapshot, index),
                                onClick = {
                                    if (snapshot.id != state.fromId) {
                                        callbacks.onSelectMaterialDiffSnapshot(state.fromId, snapshot.id)
                                    }
                                },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "from ${from?.let { snapshotLabel(it, state.snapshots.indexOf(it)) } ?: "—（最早）"} → to ${to?.let { snapshotLabel(it, state.snapshots.indexOf(it)) } ?: "—"}",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
                state.diff?.let { diff ->
                    Spacer(Modifier.height(10.dp))
                    TintedNote(diff.summary.ifBlank { "差异已由内核计算" }, PineSoft, PineDeep)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "新增 ${diff.added.size} · 修改 ${diff.modified.size} · 移除 ${diff.removed.size} · 未变 ${diff.unchanged} 段",
                        style = MaterialTheme.typography.labelMedium,
                        color = InkSoft,
                    )
                    if (diff.from == null) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "没有基准快照：以下按首个快照的全部新增段落展示（from 为空）。",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                        )
                    }
                    if (diff.added.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Text("新增段落", style = MaterialTheme.typography.labelMedium, color = Pine)
                        diff.added.forEach { item ->
                            Text(
                                "+ #${item.ordinal} · ${ArchiveLabels.shortHash(item.textHash)} · ${item.snippet.take(200)}",
                                style = MaterialTheme.typography.bodySmall,
                                color = InkSoft,
                            )
                        }
                    }
                    if (diff.modified.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Text("修改段落", style = MaterialTheme.typography.labelMedium, color = Pine)
                        diff.modified.forEach { item ->
                            Text(
                                "~ #${item.ordinal} · ${ArchiveLabels.shortHash(item.beforeHash)} → ${ArchiveLabels.shortHash(item.afterHash)} · ${item.snippet.take(200)}",
                                style = MaterialTheme.typography.bodySmall,
                                color = InkSoft,
                            )
                        }
                    }
                    if (diff.removed.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Text("移除段落", style = MaterialTheme.typography.labelMedium, color = Rust)
                        diff.removed.forEach { item ->
                            Text(
                                "- #${item.ordinal} · ${ArchiveLabels.shortHash(item.textHash)} · ${item.snippet.take(200)}",
                                style = MaterialTheme.typography.bodySmall,
                                color = InkSoft,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            Row {
                OutlinedButton(
                    onClick = {
                        // Recompute the currently selected pair by re-opening the diff.
                        callbacks.onSelectMaterialDiffSnapshot(state.fromId, state.toId)
                    },
                    enabled = !state.loading && state.toId != null,
                ) { Text("重新计算") }
                Spacer(Modifier.width(6.dp))
                TextButton(onClick = callbacks.onCloseMaterialDiff) { Text("关闭", color = Pine) }
            }
        },
    )
}

private fun snapshotLabel(snapshot: com.sciark.android.data.MaterialSnapshotMeta, index: Int): String {
    val stamp = snapshot.capturedAt.takeIf { it.isNotBlank() }?.let { formatUpdatedAt(it) } ?: snapshot.id.take(8)
    return "#${index + 1} $stamp · ${snapshot.passageCount} 段"
}

@Composable
fun NotesSection(
    archive: ReadingArchiveState,
    evidence: List<EvidenceCardDto>,
    papers: List<StoredPaper>,
    callbacks: ReadingArchiveCallbacks,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    var pendingDelete by remember { mutableStateOf<NoteDto?>(null) }
    var pendingUnlink by remember { mutableStateOf<Triple<String, String, String>?>(null) }
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("资料库 · 笔记 / 截图 / 归档", style = MaterialTheme.typography.titleSmall, color = Ink)
            Text("共 ${archive.notes.size} 条", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "笔记与截图/归档附件保存在项目资料库；可检索、按文件夹或类型筛选，并关联到证据卡、材料或文献。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = callbacks.onReloadNotes, enabled = !archive.notesLoading) {
                Text(if (archive.notesLoading) "读取中…" else "刷新笔记")
            }
            OutlinedButton(onClick = { callbacks.onStartNoteCreate(ArchiveKindRules.NOTE) }) { Text("新建笔记") }
        }
        Spacer(Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.horizontalScroll(rememberScrollState())) {
            OutlinedButton(
                onClick = { callbacks.onStartNoteCreate(ArchiveKindRules.SCREENSHOT) },
            ) { Text("新建截图") }
            OutlinedButton(
                onClick = { callbacks.onStartNoteCreate(ArchiveKindRules.ARCHIVE) },
            ) { Text("新建归档") }
        }
        if (archive.noteFolders.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text(
                "文件夹 · 共 ${archive.noteFoldersTotal} 条",
                style = MaterialTheme.typography.labelMedium,
                color = Muted,
            )
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.horizontalScroll(rememberScrollState())) {
                SelectChip(archive.noteFilterFolder == null, "全部文件夹", onClick = { callbacks.onNoteFilterFolder(null) })
                archive.noteFolders.forEach { folder ->
                    val uncategorized = folder.folder.isBlank()
                    val folderName = if (uncategorized) "未分类" else folder.folder
                    SelectChip(
                        selected = if (uncategorized) archive.noteFilterFolder == "" else archive.noteFilterFolder == folder.folder,
                        label = "$folderName (${folder.count})",
                        onClick = { callbacks.onNoteFilterFolder(if (uncategorized) "" else folder.folder) },
                    )
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("类型", style = MaterialTheme.typography.labelMedium, color = Muted)
        Spacer(Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.horizontalScroll(rememberScrollState())) {
            SelectChip(archive.noteFilterKind.isEmpty(), "全部", onClick = { callbacks.onNoteFilterKind("") })
            ArchiveKindRules.noteKinds.forEach { kind ->
                SelectChip(
                    selected = archive.noteFilterKind == kind,
                    label = ArchiveLabels.noteKindLabel(kind),
                    onClick = { callbacks.onNoteFilterKind(kind) },
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = archive.noteQuery,
            onValueChange = callbacks.onNoteQueryChange,
            label = { Text("检索标题、正文、标签") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedButton(onClick = callbacks.onSearchNotes, enabled = !archive.notesLoading) {
            Text(if (archive.notesLoading) "检索中…" else "检索笔记")
        }
        if (archive.notesError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = archive.notesError.orEmpty(), title = "笔记不可用", onRetry = callbacks.onReloadNotes)
        }
        if (archive.notesNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(archive.notesNotice.orEmpty(), PineSoft, PineDeep)
        }
        if (!archive.notesLoading && archive.notesLoaded && archive.notes.isEmpty() && archive.notesError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "还没有符合条件的资料。点「新建笔记」记录想法，或用「新建归档」选择本地附件留存原始材料。",
                GoldSoft,
                InkSoft,
            )
        }
        archive.notes.forEach { note ->
            Spacer(Modifier.height(10.dp))
            val busy = archive.noteBusyId == note.id
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Surface, RoundedCornerShape(12.dp))
                    .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        note.title.ifBlank { "未命名资料" },
                        style = MaterialTheme.typography.titleSmall,
                        color = Ink,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    Pill(ArchiveLabels.noteKindLabel(note.kind), PineSoft, PineDeep)
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    buildList {
                        add(if (note.folder.isBlank()) "未分类" else note.folder)
                        if (note.updatedAt.isNotBlank()) add("${formatUpdatedAt(note.updatedAt)} 更新")
                        add("#${note.id.take(8)}")
                    }.joinToString(" · "),
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                if (note.tags.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text("标签：${note.tags.joinToString(" · ")}", style = MaterialTheme.typography.labelSmall, color = InkFaint)
                }
                if (note.body.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        note.body,
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                        maxLines = 4,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (note.fileName.isNotBlank() || note.sha256.isNotBlank()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "附件：" + listOfNotNull(
                            note.fileName.takeIf { it.isNotBlank() },
                            PdfFiles.formatSize(note.bytes).takeIf { note.bytes > 0L },
                            note.sha256.takeIf { it.isNotBlank() }?.let { "sha ${ArchiveLabels.shortHash(it)}" },
                        ).joinToString(" · "),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
                if (note.links.isNotEmpty()) {
                    Spacer(Modifier.height(6.dp))
                    Text("关联", style = MaterialTheme.typography.labelMedium, color = Muted)
                    note.links.forEach { link ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
                        ) {
                            Text(
                                "${ArchiveLabels.noteTargetTypeLabel(link.targetType)} · ${describeLinkTarget(link.targetType, link.targetId, evidence, archive.materials, papers)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = PineDeep,
                                modifier = Modifier.weight(1f),
                            )
                            TextButton(
                                onClick = { pendingUnlink = Triple(note.id, link.targetType, link.targetId) },
                                enabled = !busy,
                            ) { Text("取消关联", color = Rust) }
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(onClick = { callbacks.onStartNoteEdit(note) }, enabled = !busy) { Text("编辑") }
                    OutlinedButton(onClick = { callbacks.onStartNoteLink(note) }, enabled = !busy) { Text("关联") }
                    OutlinedButton(
                        onClick = {
                            clipboard.setText(AnnotatedString(ArchiveLabels.noteCitation(note)))
                            Toast.makeText(context, "已复制资料出处", Toast.LENGTH_SHORT).show()
                        },
                    ) { Text("复制出处") }
                    OutlinedButton(
                        onClick = { pendingDelete = note },
                        enabled = archive.noteDeletingId != note.id,
                    ) { Text(if (archive.noteDeletingId == note.id) "删除中…" else "删除") }
                }
            }
        }
    }

    archive.noteEditor?.let { editor ->
        NoteEditorDialog(
            editor = editor,
            onChange = callbacks.onUpdateNoteEditor,
            onSave = callbacks.onSaveNoteEditor,
            onCancel = callbacks.onCancelNoteEditor,
        )
    }
    archive.noteLinkEditor?.let { editor ->
        NoteLinkDialog(
            editor = editor,
            onChange = callbacks.onUpdateNoteLinkEditor,
            onSave = callbacks.onSaveNoteLink,
            onCancel = callbacks.onCancelNoteLink,
        )
    }
    pendingDelete?.let { note ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除资料？") },
            text = { Text("将删除「${note.title.ifBlank { note.id.take(8) }}」及其附件副本，且不可恢复。") },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteNote(note.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text("取消") } },
        )
    }
    pendingUnlink?.let { (noteId, targetType, targetId) ->
        AlertDialog(
            onDismissRequest = { pendingUnlink = null },
            title = { Text("取消关联？") },
            text = { Text("将移除到${ArchiveLabels.noteTargetTypeLabel(targetType)}（${targetId.take(8)}）的关联，资料本身保留。") },
            confirmButton = {
                TextButton(onClick = {
                    pendingUnlink = null
                    callbacks.onUnlinkNote(noteId, targetType, targetId)
                }) { Text("取消关联", color = Rust) }
            },
            dismissButton = { TextButton(onClick = { pendingUnlink = null }) { Text("保留") } },
        )
    }
}

private fun describeLinkTarget(
    targetType: String,
    targetId: String,
    evidence: List<EvidenceCardDto>,
    materials: List<MaterialDto>,
    papers: List<StoredPaper>,
): String {
    return when (targetType) {
        "evidence" -> evidence.firstOrNull { it.id == targetId }
            ?.let { "${it.id.take(8)} · ${it.quote.take(24)}" } ?: targetId.take(12)
        "material" -> materials.firstOrNull { it.id == targetId }
            ?.let { it.fileName.ifBlank { it.id.take(8) } } ?: targetId.take(12)
        "paper" -> papers.firstOrNull { it.id == targetId }
            ?.let { it.title.take(30) + (it.year?.let { y -> " ($y)" } ?: "") } ?: targetId.take(12)
        else -> targetId.take(12)
    }
}

@Composable
private fun NoteEditorDialog(
    editor: NoteEditorState,
    onChange: (NoteEditorState) -> Unit,
    onSave: () -> Unit,
    onCancel: () -> Unit,
) {
    val context = LocalContext.current
    var pickError by remember { mutableStateOf<String?>(null) }
    val attachmentPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val copied = runCatching {
            // Blocking SAF copy on a worker, then continue on the caller thread to update state.
            runBlocking(Dispatchers.IO) {
                val name = MaterialPicker.queryDisplayName(context, uri, "attachment")
                MaterialPicker.copyToCache(
                    context = context,
                    uri = uri,
                    displayName = name,
                    prefix = "note-pick",
                    extension = name.substringAfterLast('.', "bin").takeIf { it.isNotBlank() && it.length <= 8 } ?: "bin",
                )
            }
        }
        copied.onSuccess { (file, name) ->
            pickError = null
            onChange(
                editor.copy(
                    sourcePath = file.absolutePath,
                    fileName = name,
                    mime = MaterialPicker.queryMime(context, uri),
                    error = null,
                ),
            )
        }.onFailure { failure ->
            pickError = failure.message ?: "读取附件失败"
        }
    }
    AlertDialog(
        onDismissRequest = { if (!editor.saving) onCancel() },
        title = { Text(if (editor.editing) "编辑资料" else "新建资料") },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                if (!editor.editing) {
                    Text("类型", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Spacer(Modifier.height(4.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        ArchiveKindRules.noteKinds.forEach { kind ->
                            SelectChip(
                                selected = editor.kind == kind,
                                label = ArchiveLabels.noteKindLabel(kind),
                                onClick = { onChange(editor.copy(kind = kind, error = null)) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                }
                OutlinedTextField(
                    value = editor.title,
                    onValueChange = { onChange(editor.copy(title = it, error = null)) },
                    label = { Text("标题（≤${ReadingArchiveRules.MAX_NOTE_TITLE_CHARS} 字）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = editor.body,
                    onValueChange = { onChange(editor.copy(body = it, error = null)) },
                    label = { Text("正文（≤${ReadingArchiveRules.MAX_NOTE_BODY_CHARS} 字）") },
                    minLines = 4,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = editor.folder,
                    onValueChange = { onChange(editor.copy(folder = it, error = null)) },
                    label = { Text("文件夹（可选，≤${ReadingArchiveRules.MAX_FOLDER_CHARS} 字）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = editor.tagsDraft,
                    onValueChange = { onChange(editor.copy(tagsDraft = it, error = null)) },
                    label = { Text("标签（逗号分隔，最多 20 个）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (!editor.editing && editor.kind != ArchiveKindRules.NOTE) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        if (editor.kind == ArchiveKindRules.SCREENSHOT) "截图附件（必选图片或截图文件）" else "归档附件（必选本地文件）",
                        style = MaterialTheme.typography.labelMedium,
                        color = Muted,
                    )
                    Spacer(Modifier.height(4.dp))
                    if (editor.sourcePath != null) {
                        Text(
                            "已选择：${editor.fileName ?: editor.sourcePath.orEmpty().substringAfterLast('/')}",
                            style = MaterialTheme.typography.bodySmall,
                            color = PineDeep,
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    OutlinedButton(
                        onClick = {
                            val mimes = if (editor.kind == ArchiveKindRules.SCREENSHOT) {
                                arrayOf("image/*")
                            } else {
                                arrayOf("*/*")
                            }
                            attachmentPicker.launch(mimes)
                        },
                        enabled = !editor.saving,
                    ) { Text("选择附件") }
                    if (pickError != null) {
                        Spacer(Modifier.height(4.dp))
                        Text(pickError!!, style = MaterialTheme.typography.bodySmall, color = Rust)
                    }
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "附件会先复制到应用缓存并交给内核归档到项目资料库；SAF 的 content:// 地址不会直接交给内核。",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
                if (editor.error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = editor.error.orEmpty(), title = "资料未保存")
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onSave, enabled = !editor.saving) {
                Text(if (editor.saving) "保存中…" else if (editor.editing) "保存修改" else "创建资料", color = Pine)
            }
        },
        dismissButton = {
            TextButton(onClick = onCancel, enabled = !editor.saving) { Text("取消") }
        },
    )
}

@Composable
private fun NoteLinkDialog(
    editor: NoteLinkEditorState,
    onChange: (NoteLinkEditorState) -> Unit,
    onSave: () -> Unit,
    onCancel: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = { if (!editor.saving) onCancel() },
        title = { Text("关联资料到目标") },
        text = {
            Column(modifier = Modifier.heightIn(max = 460.dp).verticalScroll(rememberScrollState())) {
                Text("资料：${editor.noteTitle.ifBlank { editor.noteId.take(8) }}", style = MaterialTheme.typography.titleSmall, color = Ink)
                Spacer(Modifier.height(8.dp))
                Text("目标类型", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(4.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.horizontalScroll(rememberScrollState())) {
                    ArchiveLabels.noteTargetTypes.forEach { type ->
                        SelectChip(
                            selected = editor.targetType == type,
                            label = ArchiveLabels.noteTargetTypeLabel(type),
                            onClick = { onChange(editor.copy(targetType = type, selectedTargetId = "", error = null)) },
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
                Text("选择目标", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(4.dp))
                if (editor.candidates.isEmpty()) {
                    TintedNote(
                        "当前没有可选的${ArchiveLabels.noteTargetTypeLabel(editor.targetType)}对象；请先在对应模块创建证据卡、导入材料或文献。",
                        GoldSoft,
                        InkSoft,
                    )
                    Spacer(Modifier.height(6.dp))
                    OutlinedTextField(
                        value = editor.selectedTargetId,
                        onValueChange = { onChange(editor.copy(selectedTargetId = it, error = null)) },
                        label = { Text("目标编号（手动输入）") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    editor.candidates.forEach { candidate ->
                        SelectChip(
                            selected = editor.selectedTargetId == candidate.id,
                            label = candidate.label,
                            onClick = { onChange(editor.copy(selectedTargetId = candidate.id, error = null)) },
                        )
                        Spacer(Modifier.height(4.dp))
                    }
                }
                if (editor.error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = editor.error.orEmpty(), title = "关联未保存")
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onSave, enabled = !editor.saving) {
                Text(if (editor.saving) "关联中…" else "确认关联", color = Pine)
            }
        },
        dismissButton = {
            TextButton(onClick = onCancel, enabled = !editor.saving) { Text("取消") }
        },
    )
}

@Composable
fun GlossarySection(
    archive: ReadingArchiveState,
    callbacks: ReadingArchiveCallbacks,
) {
    var pendingDelete by remember { mutableStateOf<GlossaryTermDto?>(null) }
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("术语表", style = MaterialTheme.typography.titleSmall, color = Ink)
            Text("共 ${archive.terms.size} 条", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "记录论文中的术语、缩写与自己的释义，便于精讲与成稿时统一用语。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = archive.glossaryQuery,
            onValueChange = callbacks.onGlossaryQueryChange,
            label = { Text("检索术语、释义或别名") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = callbacks.onSearchGlossary, enabled = !archive.glossaryLoading) {
                Text(if (archive.glossaryLoading) "检索中…" else "检索术语")
            }
            OutlinedButton(onClick = callbacks.onStartGlossaryAdd) { Text("添加术语") }
            OutlinedButton(onClick = callbacks.onReloadGlossary, enabled = !archive.glossaryLoading) { Text("刷新") }
        }
        if (archive.glossaryError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = archive.glossaryError.orEmpty(), title = "术语表不可用", onRetry = callbacks.onReloadGlossary)
        }
        if (archive.glossaryNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(archive.glossaryNotice.orEmpty(), PineSoft, PineDeep)
        }
        if (!archive.glossaryLoading && archive.glossaryLoaded && archive.terms.isEmpty() && archive.glossaryError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                if (archive.glossaryQuery.isBlank()) "术语表还是空的。点「添加术语」记录第一个术语。" else "没有匹配「${archive.glossaryQuery}」的术语。",
                GoldSoft,
                InkSoft,
            )
        }
        archive.terms.forEach { term ->
            Spacer(Modifier.height(10.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Surface, RoundedCornerShape(12.dp))
                    .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Text(term.term, style = MaterialTheme.typography.titleSmall, color = Ink, fontWeight = FontWeight.SemiBold)
                if (term.aliases.isNotEmpty()) {
                    Text("别名：${term.aliases.joinToString("、")}", style = MaterialTheme.typography.labelSmall, color = Muted)
                }
                Spacer(Modifier.height(4.dp))
                Text(term.definition, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                val source = listOfNotNull(
                    term.sourcePaperId.takeIf { it.isNotBlank() }?.let { "文献 ${it.take(8)}" },
                    term.sourcePassageId.takeIf { it.isNotBlank() }?.let { "段落 ${it.take(8)}" },
                    term.createdAt.takeIf { it.isNotBlank() }?.let { "${formatUpdatedAt(it)} 添加" },
                )
                if (source.isNotEmpty()) {
                    Spacer(Modifier.height(4.dp))
                    Text(source.joinToString(" · "), style = MaterialTheme.typography.labelSmall, color = InkFaint)
                }
                Spacer(Modifier.height(6.dp))
                OutlinedButton(
                    onClick = { pendingDelete = term },
                    enabled = archive.glossaryDeletingId != term.id,
                ) { Text(if (archive.glossaryDeletingId == term.id) "删除中…" else "删除") }
            }
        }
    }
    archive.glossaryEditor?.let { editor ->
        GlossaryEditorDialog(
            editor = editor,
            onChange = callbacks.onUpdateGlossaryEditor,
            onSave = callbacks.onSaveGlossaryEditor,
            onCancel = callbacks.onCancelGlossaryEditor,
        )
    }
    pendingDelete?.let { term ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除术语？") },
            text = { Text("将删除术语「${term.term}」，且不可恢复。") },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteGlossaryTerm(term.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text("取消") } },
        )
    }
}

@Composable
private fun GlossaryEditorDialog(
    editor: GlossaryEditorState,
    onChange: (GlossaryEditorState) -> Unit,
    onSave: () -> Unit,
    onCancel: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = { if (!editor.saving) onCancel() },
        title = { Text("添加术语") },
        text = {
            Column(modifier = Modifier.heightIn(max = 460.dp).verticalScroll(rememberScrollState())) {
                OutlinedTextField(
                    value = editor.term,
                    onValueChange = { onChange(editor.copy(term = it, error = null)) },
                    label = { Text("术语（≤${ReadingArchiveRules.MAX_TERM_CHARS} 字）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = editor.aliasesDraft,
                    onValueChange = { onChange(editor.copy(aliasesDraft = it, error = null)) },
                    label = { Text("别名（逗号分隔，可选）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                OutlinedTextField(
                    value = editor.definition,
                    onValueChange = { onChange(editor.copy(definition = it, error = null)) },
                    label = { Text("释义（≤${ReadingArchiveRules.MAX_DEFINITION_CHARS} 字）") },
                    minLines = 4,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (editor.error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = editor.error.orEmpty(), title = "术语未保存")
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onSave, enabled = !editor.saving) {
                Text(if (editor.saving) "保存中…" else "保存术语", color = Pine)
            }
        },
        dismissButton = {
            TextButton(onClick = onCancel, enabled = !editor.saving) { Text("取消") }
        },
    )
}

@Composable
fun ExplainHistorySection(
    archive: ReadingArchiveState,
    callbacks: ReadingArchiveCallbacks,
) {
    SectionCard {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("精讲历史", style = MaterialTheme.typography.titleSmall, color = Ink)
            Text("共 ${archive.explainHistory.size} 条", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "每次完成的精讲都会记入本项目历史；可回看三档回答，或一键回到原句所在段落。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = callbacks.onReloadExplainHistory, enabled = !archive.explainHistoryLoading) {
            Text(if (archive.explainHistoryLoading) "读取中…" else "刷新历史")
        }
        if (archive.explainHistoryError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = archive.explainHistoryError.orEmpty(), title = "精讲历史不可用", onRetry = callbacks.onReloadExplainHistory)
        }
        if (!archive.explainHistoryLoading && archive.explainHistoryLoaded && archive.explainHistory.isEmpty() && archive.explainHistoryError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "还没有精讲记录。检索命中后点「逐句精讲」（或打开 Copilot 浮钮选择精讲类型）完成一次讲解后，会保存在这里。",
                GoldSoft,
                InkSoft,
            )
        }
        archive.explainHistory.forEach { entry ->
            Spacer(Modifier.height(10.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Surface, RoundedCornerShape(12.dp))
                    .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(
                        ArchiveLabels.explainKindLabel(entry.kind),
                        style = MaterialTheme.typography.labelMedium,
                        color = PineDeep,
                    )
                    Pill(
                        text = if (entry.verified) "已校验" else "未校验",
                        container = if (entry.verified) PineSoft else GoldSoft,
                        contentColor = if (entry.verified) PineDeep else InkSoft,
                    )
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    entry.sentence,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Ink,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    buildList {
                        if (entry.modelId.isNotBlank()) add("模型 ${entry.modelId}")
                        if (entry.createdAt.isNotBlank()) add("${formatUpdatedAt(entry.createdAt)}")
                        if (entry.passageId.isNotBlank()) add("段落 ${entry.passageId.take(8)}")
                        else if (entry.paperId.isNotBlank()) add("文献 ${entry.paperId.take(8)}")
                    }.joinToString(" · ").ifBlank { "已记录" },
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { callbacks.onViewExplainEntry(entry) }) { Text("查看") }
                    OutlinedButton(onClick = { callbacks.onJumpToExplainSentence(entry) }) { Text("回到原句") }
                }
            }
        }
    }
    archive.explainDetail?.let { entry ->
        val context = LocalContext.current
        val clipboard = LocalClipboardManager.current
        AlertDialog(
            onDismissRequest = callbacks.onCloseExplainDetail,
            title = { Text("精讲 · ${ArchiveLabels.explainKindLabel(entry.kind)}") },
            text = {
                Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                    Text("原句", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Text(entry.sentence, style = MaterialTheme.typography.bodyMedium, color = Ink)
                    if (entry.context.isNotBlank() || entry.background.isNotBlank()) {
                        Spacer(Modifier.height(6.dp))
                        Text(
                            buildList {
                                if (entry.context.isNotBlank()) add("前后文：${entry.context.take(200)}")
                                if (entry.background.isNotBlank()) add("背景：${entry.background.take(200)}")
                            }.joinToString("\n"),
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("回答", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Spacer(Modifier.height(4.dp))
                    Text(entry.answer, style = MaterialTheme.typography.bodyMedium, color = Ink)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "模型 ${entry.modelId.ifBlank { "unknown" }} · ${if (entry.verified) "已通过输出校验" else "未通过输出校验（模型输出不能替代原文）"}",
                        style = MaterialTheme.typography.labelSmall,
                        color = if (entry.verified) Pine else Rust,
                    )
                }
            },
            confirmButton = {
                Row {
                    TextButton(onClick = {
                        clipboard.setText(AnnotatedString(entry.answer))
                        Toast.makeText(context, "已复制精讲回答", Toast.LENGTH_SHORT).show()
                    }) { Text("复制回答", color = Pine) }
                    TextButton(onClick = { callbacks.onJumpToExplainSentence(entry) }) { Text("回到原句", color = Pine) }
                    TextButton(onClick = callbacks.onCloseExplainDetail) { Text("关闭") }
                }
            },
        )
    }
}

/** 0.25 evidence summary block (total/active/stale + breakdowns). */
@Composable
fun EvidenceSummaryBlock(
    archive: ReadingArchiveState,
    onRevalidateAll: () -> Unit,
    revalidating: Boolean,
) {
    val summary = archive.evidenceSummary
    if (summary == null) return
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, RoundedCornerShape(12.dp))
            .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
            .padding(12.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("证据汇总", style = MaterialTheme.typography.titleSmall, color = Ink)
            Text("共 ${summary.total} 条", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "有效 ${summary.active} · 待复核 ${summary.stale}" +
                (summary.byStatus.filter { it.status != "active" && it.status != "stale" }
                    .takeIf { it.isNotEmpty() }
                    ?.joinToString(" · ") { "${it.status} ${it.count}" }
                    ?.let { " · $it" } ?: ""),
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
        if (summary.byStatus.isNotEmpty()) {
            Spacer(Modifier.height(2.dp))
            Text(
                "按状态：" + summary.byStatus.joinToString(" · ") { "${evidenceStatusShort(it.status)} ${it.count}" },
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (summary.bySourceType.isNotEmpty()) {
            Text(
                "按来源：" + summary.bySourceType.joinToString(" · ") { "${it.sourceType.ifBlank { "未知" }} ${it.count}" },
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (summary.byPaper.isNotEmpty()) {
            Spacer(Modifier.height(2.dp))
            summary.byPaper.take(5).forEach { paper ->
                Text(
                    "文献 ${paper.paperTitle.ifBlank { paper.paperId.take(8) }}：共 ${paper.total} · 有效 ${paper.active} · 待复核 ${paper.stale}",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
            }
        }
        if (archive.evidenceSummaryError != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                "以下汇总由当前已加载的证据卡推算：${archive.evidenceSummaryError}",
                style = MaterialTheme.typography.labelSmall,
                color = Rust,
            )
        }
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = onRevalidateAll,
            enabled = !revalidating && summary.total > 0,
        ) {
            Text(if (revalidating) "正在重新验证全部…" else "全部重新验证")
        }
    }
}

private fun evidenceStatusShort(status: String): String = when (status) {
    "active" -> "有效"
    "stale" -> "待复核"
    else -> status.ifBlank { "未知" }
}

/** 0.25 evidence.diff explanation dialog. */
@Composable
fun EvidenceDiffDialog(
    diff: EvidenceDiffUiState,
    onClose: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("差异说明") },
        text = {
            Column(modifier = Modifier.heightIn(max = 460.dp).verticalScroll(rememberScrollState())) {
                if (diff.cardQuote.isNotBlank()) {
                    Text("证据摘录", style = MaterialTheme.typography.labelMedium, color = Muted)
                    Text(diff.cardQuote.take(600), style = MaterialTheme.typography.bodyMedium, color = Ink)
                    Spacer(Modifier.height(8.dp))
                }
                val diffError = diff.error
                val exp = diff.explanation
                when {
                    diff.loading -> Text("正在比对当前原文段落…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    diffError != null -> ErrorNotice(message = diffError, title = "差异说明不可用")
                    exp != null -> {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Pill(
                                text = ArchiveLabels.evidenceStatusLabel(exp.status),
                                container = if (exp.status == "active") PineSoft else RustSoft,
                                contentColor = if (exp.status == "active") PineDeep else Rust,
                            )
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "原因：${ArchiveLabels.evidenceDiffReasonLabel(exp.reason)}（${exp.reason.ifBlank { "—" }}）",
                            style = MaterialTheme.typography.bodyMedium,
                            color = Ink,
                        )
                        if (exp.message.isNotBlank()) {
                            Spacer(Modifier.height(4.dp))
                            Text(exp.message, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "原文段落存在：${if (exp.passageExists) "是" else "否"} · 摘录仍精确命中：${if (exp.quoteFound) "是" else "否"}",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkSoft,
                        )
                        Text(
                            "原摘录哈希：${ArchiveLabels.shortHash(exp.beforeQuoteHash, 16)}" +
                                (exp.currentPassageHash?.takeIf { it.isNotBlank() }?.let { "\n当前段落哈希：${ArchiveLabels.shortHash(it, 16)}" } ?: ""),
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                        )
                        val snippet = exp.currentSnippet
                        if (!snippet.isNullOrBlank()) {
                            Spacer(Modifier.height(6.dp))
                            Text("当前原文片段", style = MaterialTheme.typography.labelMedium, color = Muted)
                            Text(snippet, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                        }
                    }
                    else -> Text("内核未返回差异说明。", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onClose) { Text("关闭", color = Pine) }
        },
    )
}

/** Note attachment SAF size limit (mirrors PdfFiles). */
internal const val MAX_NOTE_ATTACHMENT_BYTES: Long = 50L * 1024L * 1024L

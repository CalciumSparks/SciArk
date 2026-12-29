package com.sciark.android.ui.workspace

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color as ComposeColor
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.sciark.android.data.AnnotationColors
import com.sciark.android.data.AnnotationExport
import com.sciark.android.data.AnnotationGeometry
import com.sciark.android.data.AnnotationKind
import com.sciark.android.data.AnnotationPoint
import com.sciark.android.data.AnnotationRect
import com.sciark.android.data.AnnotationTools
import com.sciark.android.data.PaperAnnotation
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Paper
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import kotlin.math.abs

/** 标注交互回调；默认空实现，便于 LiteratureRadarScreen 现有构造继续编译。 */
data class PdfAnnotationCallbacks(
    val onLoad: () -> Unit = {},
    val onToolChange: (String) -> Unit = {},
    val onColorChange: (String) -> Unit = {},
    val onSave: (PaperAnnotation) -> Unit = {},
    val onDelete: (String) -> Unit = {},
    val onClearPage: (List<String>) -> Unit = {},
    val onJumpToPage: (Int) -> Unit = {},
    val onExport: () -> Unit = {},
    val onShare: (String) -> Unit = {},
    val onDismissError: () -> Unit = {},
    /** M3.4：点选已有标注（null = 取消选中）。 */
    val onSelect: (String?) -> Unit = {},
    /** M3.4：拖动已有标注，位移为归一化页面坐标。 */
    val onMove: (String, Double, Double) -> Unit = { _, _, _ -> },
    /** M3.4：备注弹窗保存（id, note, quote），同一 id 写回。 */
    val onNoteEdit: (String, String, String) -> Unit = { _, _, _ -> },
    /** M3.4：橡皮擦命中即删除。 */
    val onErase: (String) -> Unit = {},
    val onUndo: () -> Unit = {},
    val onRedo: () -> Unit = {},
    val onExportMode: (String) -> Unit = {},
    val onExportRange: (String) -> Unit = {},
    val onExportIncludeNotes: (Boolean) -> Unit = {},
)

/**
 * M3.3 PDF 阅读 + 标注：页面仍由设备端 `PdfRenderer` 渲染，标注叠加在 Compose
 * Canvas 上；坐标归一化到页面框（0..1），保存/删除都走 `papers.*Annotation`。
 * 旧 JNI 缺少接口时只显示中文 unavailable，不伪装成功。
 */
@Composable
internal fun PdfPreviewDialog(
    state: PdfPreviewUiState,
    onClose: () -> Unit,
    onPageCount: (Int) -> Unit,
    onNextPage: () -> Unit,
    onPreviousPage: () -> Unit,
    onError: (String) -> Unit,
    annotationCallbacks: PdfAnnotationCallbacks = PdfAnnotationCallbacks(),
) {
    if (!state.open) return
    val annotations = state.annotations
    val currentPage = state.pageIndex + 1
    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(modifier = Modifier.fillMaxSize(), color = Paper) {
            var bitmap by remember { mutableStateOf<Bitmap?>(null) }
            var rendering by remember { mutableStateOf(false) }
            var renderError by remember { mutableStateOf<String?>(null) }
            var draftRect by remember { mutableStateOf<AnnotationRect?>(null) }
            var draftInk by remember { mutableStateOf<List<AnnotationPoint>>(emptyList()) }
            var noteClick by remember { mutableStateOf<AnnotationPoint?>(null) }
            var noteText by remember { mutableStateOf("") }
            var quoteText by remember { mutableStateOf("") }
            var editingNote by remember { mutableStateOf<PaperAnnotation?>(null) }
            var dragId by remember { mutableStateOf<String?>(null) }
            var dragDx by remember { mutableStateOf(0.0) }
            var dragDy by remember { mutableStateOf(0.0) }
            var confirmClear by remember { mutableStateOf(false) }

            DisposableEffect(Unit) {
                onDispose { bitmap?.recycle() }
            }

            LaunchedEffect(state.path) {
                if (state.hasFile) annotationCallbacks.onLoad()
            }

            LaunchedEffect(state.path, state.pageIndex) {
                draftRect = null
                draftInk = emptyList()
                dragId = null
                dragDx = 0.0
                dragDy = 0.0
                noteClick = null
                editingNote = null
                if (!state.hasFile || state.path.isBlank()) {
                    bitmap = null
                    renderError = null
                    rendering = false
                    return@LaunchedEffect
                }
                rendering = true
                runCatching {
                    withContext(Dispatchers.IO) {
                        val file = File(state.path)
                        if (!file.exists()) throw IOException("PDF 文件不存在：${state.path}")
                        ParcelFileDescriptor.open(
                            file,
                            ParcelFileDescriptor.MODE_READ_ONLY,
                        ).use { descriptor ->
                            PdfRenderer(descriptor).use { renderer ->
                                val count = renderer.pageCount
                                if (count <= 0) throw IOException("PDF 没有可渲染页面")
                                val index = state.pageIndex.coerceIn(0, count - 1)
                                renderer.openPage(index).use { page ->
                                    val width = 1440
                                    val height = (width.toFloat() * page.height / page.width)
                                        .toInt()
                                        .coerceAtLeast(1)
                                    val rendered = Bitmap.createBitmap(
                                        width,
                                        height,
                                        Bitmap.Config.ARGB_8888,
                                    )
                                    rendered.eraseColor(Color.WHITE)
                                    page.render(
                                        rendered,
                                        null,
                                        null,
                                        PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY,
                                    )
                                    Triple(rendered, count, index)
                                }
                            }
                        }
                    }
                }.onSuccess { (rendered, count, _) ->
                    bitmap?.recycle()
                    bitmap = rendered
                    renderError = null
                    rendering = false
                    onPageCount(count)
                }.onFailure { failure ->
                    bitmap = null
                    rendering = false
                    val message = "PDF 渲染失败：${failure.message ?: failure::class.java.simpleName}"
                    renderError = message
                    onError(message)
                }
            }

            Column(modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        EyebrowLabel("PDF 预览 · PdfRenderer + 标注")
                        Text(
                            text = state.title.ifBlank { "PDF 文献" },
                            style = MaterialTheme.typography.titleMedium,
                            color = Ink,
                            maxLines = 2,
                        )
                        Text(
                            text = buildString {
                                append(state.fileName.ifBlank { "document.pdf" })
                                if (state.size > 0) append(" · ${PdfFiles.formatSize(state.size)}")
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = Muted,
                        )
                    }
                    TextButton(onClick = onClose) { Text("关闭") }
                }

                Spacer(Modifier.height(6.dp))

                if (state.loading) {
                    LoadingRow("正在向共享内核读取 PDF 路径…")
                } else if (state.error != null) {
                    ErrorNotice(message = state.error, title = "PDF 无法预览")
                } else if (renderError != null) {
                    ErrorNotice(message = renderError!!, title = "PDF 渲染失败")
                } else {
                    AnnotationToolbar(
                        annotations = annotations,
                        onToolChange = annotationCallbacks.onToolChange,
                        onColorChange = annotationCallbacks.onColorChange,
                    )
                    if (annotations.error != null) {
                        ErrorNotice(
                            message = annotations.error.orEmpty(),
                            title = "PDF 标注不可用",
                            onRetry = annotationCallbacks.onLoad,
                        )
                    }
                    annotations.saveError?.let {
                        ErrorNotice(message = it, title = "标注保存失败")
                    }
                    if (annotations.saving) LoadingRow("正在保存标注…")

                    BoxWithConstraints(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f)
                            .background(PaperDeep, MaterialTheme.shapes.medium),
                        contentAlignment = Alignment.Center,
                    ) {
                        val page = bitmap
                        if (page != null) {
                            val ratio = (page.width.toFloat() / page.height.toFloat())
                                .coerceAtLeast(0.1f)
                            // 让页面框与可见 PDF 页面严格同尺寸，标注归一化坐标才能对齐。
                            val pageWidth = minOf(maxWidth, maxHeight * ratio)
                            val pageHeight = pageWidth / ratio
                            Box(
                                modifier = Modifier
                                    .size(pageWidth, pageHeight),
                            ) {
                                Image(
                                    bitmap = page.asImageBitmap(),
                                    contentDescription = "PDF 第 $currentPage 页",
                                    modifier = Modifier.fillMaxSize(),
                                    contentScale = ContentScale.Fit,
                                )
                                Canvas(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .pointerInput(annotations.tool, state.pageIndex, annotations.saving) {
                                            fun normalize(offset: Offset): AnnotationPoint {
                                                val w = size.width.coerceAtLeast(1).toFloat()
                                                val h = size.height.coerceAtLeast(1).toFloat()
                                                return AnnotationPoint(
                                                    (offset.x / w).toDouble().coerceIn(0.0, 1.0),
                                                    (offset.y / h).toDouble().coerceIn(0.0, 1.0),
                                                )
                                            }
                                            if (annotations.saving) return@pointerInput
                                            fun hitAt(point: AnnotationPoint): PaperAnnotation? =
                                                annotations.forPage(currentPage).lastOrNull { item ->
                                                    AnnotationGeometry.hit(item, point.x, point.y)
                                                }
                                            if (annotations.tool == AnnotationKind.INK) {
                                                detectDragGestures(
                                                    onDragStart = { offset ->
                                                        draftInk = listOf(normalize(offset))
                                                    },
                                                    onDrag = { change, _ ->
                                                        change.consume()
                                                        draftInk = draftInk + normalize(change.position)
                                                    },
                                                    onDragEnd = {
                                                        val points = draftInk
                                                        draftInk = emptyList()
                                                        if (points.size >= 2) {
                                                            annotationCallbacks.onSave(
                                                                PaperAnnotation(
                                                                    page = currentPage,
                                                                    kind = AnnotationKind.INK,
                                                                    color = annotations.color,
                                                                    points = points,
                                                                    strokeWidth = AnnotationGeometry.DEFAULT_STROKE,
                                                                ),
                                                            )
                                                        }
                                                    },
                                                    onDragCancel = { draftInk = emptyList() },
                                                )
                                                return@pointerInput
                                            }
                                            // M3.4：先命中已有标注 → 选中并拖动；橡皮擦命中即删除；
                                            // 未命中时按当前工具新建矩形/高亮/备注。
                                            awaitEachGesture {
                                                val down = awaitFirstDown(requireUnconsumed = false)
                                                val startPoint = normalize(down.position)
                                                val hit = hitAt(startPoint)
                                                if (annotations.erasing) {
                                                    if (hit != null) {
                                                        down.consume()
                                                        annotationCallbacks.onErase(hit.id)
                                                    }
                                                    waitForUpOrCancellation()
                                                    return@awaitEachGesture
                                                }
                                                if (hit != null) {
                                                    down.consume()
                                                    annotationCallbacks.onSelect(hit.id)
                                                    var moved = Offset.Zero
                                                    dragId = hit.id
                                                    val dragged = drag(down.id) { change ->
                                                        moved += change.positionChange()
                                                        change.consume()
                                                        dragDx = (moved.x / size.width).toDouble()
                                                        dragDy = (moved.y / size.height).toDouble()
                                                    }
                                                    dragId = null
                                                    dragDx = 0.0
                                                    dragDy = 0.0
                                                    if (dragged && (abs(moved.x) > 2f || abs(moved.y) > 2f)) {
                                                        annotationCallbacks.onMove(
                                                            hit.id,
                                                            (moved.x / size.width).toDouble(),
                                                            (moved.y / size.height).toDouble(),
                                                        )
                                                    } else if (hit.kind == AnnotationKind.NOTE) {
                                                        editingNote = hit
                                                        noteText = hit.note
                                                        quoteText = hit.quote
                                                    }
                                                    return@awaitEachGesture
                                                }
                                                if (annotations.tool == AnnotationKind.NOTE) {
                                                    val up = waitForUpOrCancellation()
                                                    if (up != null) {
                                                        noteClick = startPoint
                                                        noteText = ""
                                                        quoteText = ""
                                                    }
                                                    return@awaitEachGesture
                                                }
                                                draftRect = AnnotationRect(startPoint.x, startPoint.y, 0.0, 0.0)
                                                drag(down.id) { change ->
                                                    change.consume()
                                                    draftRect = AnnotationGeometry.normalizeRect(
                                                        startPoint.x,
                                                        startPoint.y,
                                                        normalize(change.position).x,
                                                        normalize(change.position).y,
                                                    )
                                                }
                                                val rect = draftRect
                                                draftRect = null
                                                if (rect != null && AnnotationGeometry.area(rect) >= 0.0004) {
                                                    annotationCallbacks.onSave(
                                                        PaperAnnotation(
                                                            page = currentPage,
                                                            kind = AnnotationKind.normalize(annotations.tool),
                                                            color = annotations.color,
                                                            rect = rect,
                                                            quads = listOf(rect),
                                                        ),
                                                    )
                                                }
                                            }
                                        },
                                ) {
                                    val w = size.width
                                    val h = size.height
                                    annotations.forPage(currentPage).forEach { annotation ->
                                        val shown = if (annotation.id == dragId) {
                                            AnnotationGeometry.translate(annotation, dragDx, dragDy)
                                        } else {
                                            annotation
                                        }
                                        drawAnnotation(shown, w, h)
                                        if (annotation.id == annotations.selectedId) {
                                            val box = AnnotationGeometry.boundsOf(shown)
                                            drawRect(
                                                color = ComposeColor(0xFF2F4A3E),
                                                topLeft = Offset((box.x * w).toFloat(), (box.y * h).toFloat()),
                                                size = Size((box.w * w).toFloat(), (box.h * h).toFloat()),
                                                style = Stroke(width = 1.5.dp.toPx()),
                                            )
                                        }
                                    }
                                    draftRect?.let { rect ->
                                        drawRect(
                                            color = ComposeColor(AnnotationColors.argb(annotations.color))
                                                .copy(alpha = 0.35f),
                                            topLeft = Offset((rect.x * w).toFloat(), (rect.y * h).toFloat()),
                                            size = Size((rect.w * w).toFloat(), (rect.h * h).toFloat()),
                                        )
                                    }
                                    if (draftInk.size >= 2) {
                                        val path = Path()
                                        draftInk.forEachIndexed { index, point ->
                                            val x = (point.x * w).toFloat()
                                            val y = (point.y * h).toFloat()
                                            if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
                                        }
                                        drawPath(
                                            path = path,
                                            color = ComposeColor(AnnotationColors.argb(annotations.color)),
                                            style = Stroke(width = 3.dp.toPx()),
                                        )
                                    }
                                }
                            }
                        } else {
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 32.dp),
                                horizontalArrangement = Arrangement.Center,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(18.dp),
                                    strokeWidth = 2.dp,
                                    color = Pine,
                                )
                                Spacer(Modifier.width(10.dp))
                                Text(
                                    text = if (rendering) "正在渲染 PDF 页面…" else "等待 PDF 页面…",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = Muted,
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        TextButton(
                            onClick = onPreviousPage,
                            enabled = state.canGoPrevious,
                        ) { Text("上一页") }
                        Spacer(Modifier.weight(1f))
                        Pill(
                            text = state.pageLabel,
                            container = PineSoft,
                            contentColor = PineDeep,
                        )
                        Spacer(Modifier.weight(1f))
                        TextButton(
                            onClick = onNextPage,
                            enabled = state.canGoNext,
                        ) { Text("下一页") }
                    }

                    AnnotationFooter(
                        state = state,
                        annotations = annotations,
                        callbacks = annotationCallbacks,
                        onClearPage = { confirmClear = true },
                    )
                }
            }

            val editingTarget = editingNote
            if (noteClick != null || editingTarget != null) {
                AlertDialog(
                    onDismissRequest = {
                        noteClick = null
                        editingNote = null
                    },
                    title = { Text(if (editingTarget != null) "编辑备注" else "添加文字备注") },
                    text = {
                        Column {
                            OutlinedTextField(
                                value = quoteText,
                                onValueChange = { quoteText = it.take(AnnotationGeometry.MAX_TEXT) },
                                label = { Text("引用原文（可选）") },
                                minLines = 2,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(8.dp))
                            OutlinedTextField(
                                value = noteText,
                                onValueChange = { noteText = it.take(AnnotationGeometry.MAX_TEXT) },
                                label = { Text("备注内容") },
                                minLines = 3,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    },
                    confirmButton = {
                        TextButton(
                            onClick = {
                                val target = editingTarget
                                if (target != null) {
                                    annotationCallbacks.onNoteEdit(
                                        target.id,
                                        noteText.trim(),
                                        quoteText.trim(),
                                    )
                                } else {
                                    val click = noteClick
                                    if (click != null) {
                                        val rect = AnnotationRect(
                                            (click.x - 0.008).coerceIn(0.0, 0.984),
                                            (click.y - 0.008).coerceIn(0.0, 0.984),
                                            0.016,
                                            0.016,
                                        )
                                        annotationCallbacks.onSave(
                                            PaperAnnotation(
                                                page = currentPage,
                                                kind = AnnotationKind.NOTE,
                                                color = annotations.color,
                                                rect = rect,
                                                quads = listOf(rect),
                                                note = noteText.trim(),
                                                quote = quoteText.trim(),
                                            ),
                                        )
                                    }
                                }
                                noteClick = null
                                editingNote = null
                            },
                            enabled = noteText.trim().isNotEmpty(),
                        ) { Text("保存") }
                    },
                    dismissButton = {
                        TextButton(
                            onClick = {
                                noteClick = null
                                editingNote = null
                            },
                        ) { Text("取消") }
                    },
                )
            }

            if (confirmClear) {
                AlertDialog(
                    onDismissRequest = { confirmClear = false },
                    title = { Text("清空本页标注") },
                    text = { Text("将删除第 $currentPage 页上的 ${annotations.countForPage(currentPage)} 条标注，其他页不受影响。") },
                    confirmButton = {
                        TextButton(
                            onClick = {
                                confirmClear = false
                                annotationCallbacks.onClearPage(
                                    annotations.forPage(currentPage).map { it.id }.filter { it.isNotBlank() },
                                )
                            },
                        ) { Text("清空") }
                    },
                    dismissButton = {
                        TextButton(onClick = { confirmClear = false }) { Text("取消") }
                    },
                )
            }
        }
    }
}

@Composable
private fun AnnotationToolbar(
    annotations: com.sciark.android.data.PdfAnnotationUiState,
    onToolChange: (String) -> Unit,
    onColorChange: (String) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        AnnotationKind.all.forEach { kind ->
            ToolChip(
                label = AnnotationKind.label(kind),
                selected = annotations.tool == kind,
                onClick = { onToolChange(kind) },
            )
        }
        ToolChip(
            label = AnnotationTools.label(AnnotationTools.ERASE),
            selected = annotations.erasing,
            onClick = { onToolChange(AnnotationTools.ERASE) },
        )
        Spacer(Modifier.weight(1f))
        AnnotationColors.all.forEach { swatch ->
            val selected = annotations.color == swatch.hex
            Box(
                modifier = Modifier
                    .size(if (selected) 26.dp else 20.dp)
                    .clip(CircleShape)
                    .background(ComposeColor(AnnotationColors.argb(swatch.hex)))
                    .clickable { onColorChange(swatch.hex) },
            )
        }
    }
}

@Composable
private fun AnnotationFooter(
    state: PdfPreviewUiState,
    annotations: com.sciark.android.data.PdfAnnotationUiState,
    callbacks: PdfAnnotationCallbacks,
    onClearPage: () -> Unit,
) {
    val currentPage = state.pageIndex + 1
    val pageItems = annotations.forPage(currentPage)
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        TextButton(
            onClick = callbacks.onUndo,
            enabled = annotations.canUndo,
        ) { Text("撤销") }
        TextButton(
            onClick = callbacks.onRedo,
            enabled = annotations.canRedo,
        ) { Text("重做") }
        TextButton(
            onClick = onClearPage,
            enabled = pageItems.any { it.id.isNotBlank() } && !annotations.saving,
        ) { Text("清空本页") }
        Spacer(Modifier.weight(1f))
        TextButton(
            onClick = callbacks.onExport,
            enabled = !annotations.exporting && !state.loading,
        ) { Text(if (annotations.exporting) "正在导出…" else "导出标注 PDF") }
    }
    AnnotationExportOptions(
        state = state,
        annotations = annotations,
        callbacks = callbacks,
    )
    annotations.exportError?.let {
        ErrorNotice(message = it, title = "标注 PDF 导出失败")
    }
    if (annotations.exportPath.isNotBlank()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "已导出 ${annotations.exportPages} 页副本",
                    style = MaterialTheme.typography.bodySmall,
                    color = PineDeep,
                )
                Text(
                    text = annotations.exportPath,
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            TextButton(onClick = { callbacks.onShare(annotations.exportPath) }) {
                Text("分享")
            }
        }
    }

    if (annotations.loaded) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(max = 150.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            Text(
                text = "全部标注 · ${annotations.total} 条",
                style = MaterialTheme.typography.labelMedium,
                color = InkSoft,
                modifier = Modifier.padding(top = 4.dp, bottom = 2.dp),
            )
            if (annotations.items.isEmpty()) {
                NoteLine("尚无标注。选择工具后直接在页面上拖动或点按；保存后由内核写入 papers.annotations。")
            } else {
                annotations.grouped().forEach { (page, items) ->
                    Text(
                        text = "第 $page 页 · ${items.size} 条",
                        style = MaterialTheme.typography.labelSmall,
                        color = PineDeep,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    items.forEach { annotation ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { callbacks.onJumpToPage(page) }
                                .padding(vertical = 3.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = buildString {
                                    append(AnnotationKind.label(annotation.kind))
                                    val detail = annotation.note.ifBlank { annotation.quote }
                                    if (detail.isNotBlank()) append(" · $detail")
                                    if (annotation.createdAt.isNotBlank()) append(" · ${annotation.createdAt}")
                                },
                                modifier = Modifier.weight(1f),
                                style = MaterialTheme.typography.bodySmall,
                                color = if (page == currentPage) Ink else Muted,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            TextButton(
                                onClick = { callbacks.onDelete(annotation.id) },
                                enabled = annotation.id.isNotBlank() && !annotations.saving,
                            ) { Text("删除", color = Rust) }
                        }
                    }
                }
            }
        }
    }

    Spacer(Modifier.height(2.dp))
    Text(
        text = "标注坐标归一化到页面框并保存到项目；导出副本由内核扁平化，" +
            "原 PDF 不修改。旧内核缺接口时会显示不可用，不会生成假标注。",
        style = MaterialTheme.typography.bodySmall,
        color = InkFaint,
    )
    Spacer(Modifier.height(10.dp))
}

@Composable
private fun AnnotationExportOptions(
    state: PdfPreviewUiState,
    annotations: com.sciark.android.data.PdfAnnotationUiState,
    callbacks: PdfAnnotationCallbacks,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(top = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text("导出页", style = MaterialTheme.typography.labelMedium, color = InkSoft)
        AnnotationExport.modes.forEach { mode ->
            ToolChip(
                label = AnnotationExport.label(mode),
                selected = annotations.exportPagesMode == mode,
                onClick = { callbacks.onExportMode(mode) },
            )
        }
    }
    if (annotations.exportPagesMode == AnnotationExport.MODE_CUSTOM) {
        OutlinedTextField(
            value = annotations.exportRangeText,
            onValueChange = callbacks.onExportRange,
            label = { Text("页码范围，例如 1-3,5") },
            isError = annotations.exportError != null,
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text("包含备注", style = MaterialTheme.typography.labelMedium, color = InkSoft)
        Spacer(Modifier.width(6.dp))
        Switch(
            checked = annotations.exportIncludeNotes,
            onCheckedChange = callbacks.onExportIncludeNotes,
        )
        Spacer(Modifier.weight(1f))
        Text(
            text = AnnotationExport.summary(
                mode = annotations.exportPagesMode,
                rangeText = annotations.exportRangeText,
                pageCount = state.pageCount,
                currentPage = state.pageIndex + 1,
                includeNotes = annotations.exportIncludeNotes,
            ),
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun LoadingRow(message: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 18.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircularProgressIndicator(
            modifier = Modifier.size(18.dp),
            strokeWidth = 2.dp,
            color = Pine,
        )
        Spacer(Modifier.width(10.dp))
        Text(text = message, style = MaterialTheme.typography.bodySmall, color = Muted)
    }
}

@Composable
private fun ToolChip(label: String, selected: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(MaterialTheme.shapes.small)
            .background(if (selected) PineSoft else PaperRaised)
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 5.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = if (selected) PineDeep else InkSoft,
        )
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawAnnotation(
    annotation: PaperAnnotation,
    w: Float,
    h: Float,
) {
    val color = ComposeColor(AnnotationColors.argb(annotation.color))
        .copy(alpha = annotation.opacity.toFloat().coerceIn(0.05f, 1f))
    when (annotation.kind) {
        AnnotationKind.INK -> {
            if (annotation.points.size < 2) return
            val path = Path()
            annotation.points.forEachIndexed { index, point ->
                val x = (point.x * w).toFloat()
                val y = (point.y * h).toFloat()
                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            drawPath(
                path = path,
                color = color,
                style = Stroke(width = (annotation.strokeWidth.toFloat() * h).coerceAtLeast(2f)),
            )
        }
        else -> {
            val rect = annotation.rect
            drawRect(
                color = color,
                topLeft = Offset((rect.x * w).toFloat(), (rect.y * h).toFloat()),
                size = Size((rect.w * w).toFloat(), (rect.h * h).toFloat()),
            )
            if (annotation.kind == AnnotationKind.NOTE) {
                drawCircle(
                    color = ComposeColor(AnnotationColors.argb(annotation.color)),
                    radius = 5.dp.toPx(),
                    center = Offset(
                        ((rect.x + rect.w / 2) * w).toFloat(),
                        ((rect.y + rect.h / 2) * h).toFloat(),
                    ),
                )
            }
        }
    }
}

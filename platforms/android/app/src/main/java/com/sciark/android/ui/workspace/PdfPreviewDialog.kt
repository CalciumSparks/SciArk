package com.sciark.android.ui.workspace

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Paper
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

/**
 * M2.2 基础 PDF 预览：只用 `android.graphics.pdf.PdfRenderer` 渲染真实文件。
 *
 * 页数、渲染位图与错误都来自打开的内核 attachments 文件；没有文件或渲染失败时
 * 显示错误，不绘制占位页面。默认显示第 1 页（pageIndex=0），可前后翻页。
 */
@Composable
internal fun PdfPreviewDialog(
    state: PdfPreviewUiState,
    onClose: () -> Unit,
    onPageCount: (Int) -> Unit,
    onNextPage: () -> Unit,
    onPreviousPage: () -> Unit,
    onError: (String) -> Unit,
) {
    if (!state.open) return
    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier.fillMaxSize(),
            color = Paper,
        ) {
            var bitmap by remember { mutableStateOf<Bitmap?>(null) }
            var rendering by remember { mutableStateOf(false) }
            var renderError by remember { mutableStateOf<String?>(null) }

            DisposableEffect(Unit) {
                onDispose { bitmap?.recycle() }
            }

            LaunchedEffect(state.path, state.pageIndex) {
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
                        EyebrowLabel("PDF 预览 · PdfRenderer")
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

                Spacer(Modifier.height(8.dp))

                if (state.loading) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(18.dp),
                            strokeWidth = 2.dp,
                            color = Pine,
                        )
                        Spacer(Modifier.width(10.dp))
                        Text(
                            text = "正在向共享内核读取 PDF 路径…",
                            style = MaterialTheme.typography.bodySmall,
                            color = Muted,
                        )
                    }
                } else if (state.error != null) {
                    ErrorNotice(message = state.error, title = "PDF 无法预览")
                } else if (renderError != null) {
                    ErrorNotice(message = renderError!!, title = "PDF 渲染失败")
                } else {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f)
                            .verticalScroll(rememberScrollState())
                            .background(PaperDeep, MaterialTheme.shapes.medium),
                        contentAlignment = Alignment.TopCenter,
                    ) {
                        val page = bitmap
                        if (page != null) {
                            Image(
                                bitmap = page.asImageBitmap(),
                                contentDescription = "PDF 第 ${state.pageIndex + 1} 页",
                                modifier = Modifier.fillMaxWidth(),
                                contentScale = ContentScale.FillWidth,
                            )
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
                        modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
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
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "页面由设备端 PdfRenderer 从内核 attachments 文件实时渲染；" +
                        "仅基础阅读，不修改文献或 PDF。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(12.dp))
            }
        }
    }
}

package com.sciark.android.data

import java.net.URLDecoder
import java.nio.charset.StandardCharsets
import java.util.Locale
import java.util.UUID

/**
 * M2.2 PDF 导入/预览的纯逻辑：不引用 Android 类，便于 JVM 单元测试。
 *
 * SAF 返回的 content URI 只用于读取；Android 端先把字节复制到缓存，
 * 再把绝对路径交给 `papers.importPdf`。这里只负责命名、大小与文件头校验，
 * 真正的 PDF 解析/渲染仍由 `PdfRenderer` 完成，绝不生成占位内容。
 */
object PdfFiles {
    /** 与内核 `papers.importPdf` 的上限保持一致。 */
    const val MAX_BYTES: Long = 50L * 1024L * 1024L

    const val MIME = "application/pdf"

    private const val FALLBACK_NAME = "document.pdf"

    /** 缓存里最多保留一个用户可见文件名，其余替换为下划线。 */
    fun displayName(raw: String?, fallback: String = FALLBACK_NAME): String {
        val cleaned = raw
            ?.substringAfterLast('/')
            ?.substringAfterLast('\\')
            ?.trim()
            ?.takeIf { it.isNotEmpty() && it != "." && it != ".." }
            ?: fallback
        val safe = cleaned.replace(Regex("[\\u0000-\\u001f\"<>|:*?]"), "_")
        return if (isPdfName(safe)) safe else "$safe.pdf"
    }

    /** SAF 的 URI 末段可能只是 document id；仅作为拿不到 DISPLAY_NAME 时的兜底。 */
    fun fallbackNameFromUri(uri: String?): String {
        val last = uri
            ?.substringBefore('?')
            ?.substringBefore('#')
            ?.substringAfterLast('/')
            ?.takeIf { it.isNotBlank() }
            ?: return FALLBACK_NAME
        val decoded = runCatching {
            URLDecoder.decode(last, StandardCharsets.UTF_8.name())
        }.getOrDefault(last)
        // SAF document ids look like "primary:系统综述.pdf"; keep only the
        // human-readable file name after the provider prefix.
        val name = decoded.substringAfterLast(':').ifBlank { decoded }
        return displayName(name)
    }

    fun titleFromFileName(name: String): String {
        val stem = displayName(name).removeSuffix(".pdf").trim()
        val spaced = stem.replace('_', ' ').replace('-', ' ').trim()
        return spaced.ifEmpty { "导入的 PDF" }
    }

    fun isPdfName(name: String): Boolean = name.trim().endsWith(".pdf", ignoreCase = true)

    /** 读取流的前 5 个字节即可判定；PDF 规范允许 `%PDF-` 前有少量空白，这里按常见实现处理。 */
    fun hasPdfHeader(bytes: ByteArray): Boolean {
        if (bytes.size < 5) return false
        return bytes[0] == '%'.code.toByte() &&
            bytes[1] == 'P'.code.toByte() &&
            bytes[2] == 'D'.code.toByte() &&
            bytes[3] == 'F'.code.toByte() &&
            bytes[4] == '-'.code.toByte()
    }

    /** 返回面向用户的错误；大小合法时返回 null。 */
    fun validateSize(bytes: Long): String? = when {
        bytes <= 0L -> "PDF 文件为空"
        bytes > MAX_BYTES -> "PDF 超过 50 MB 上限，未导入"
        else -> null
    }

    fun cacheFileName(
        rawName: String,
        uuid: String = UUID.randomUUID().toString(),
    ): String {
        val stem = displayName(rawName)
            .removeSuffix(".pdf")
            .replace(Regex("[^A-Za-z0-9._-]"), "_")
            .trim('_', '.', '-')
            .take(48)
            .ifEmpty { "import" }
        return "$stem-$uuid.pdf"
    }

    fun formatSize(bytes: Long): String = when {
        bytes <= 0L -> "大小未知"
        bytes < 1024L -> "$bytes B"
        bytes < 1024L * 1024L -> String.format(Locale.US, "%.1f KB", bytes / 1024.0)
        else -> String.format(Locale.US, "%.1f MB", bytes / (1024.0 * 1024.0))
    }
}

/** 文献库顶部“导入 PDF”的进度/错误；与列表读取状态分开，避免刷新时丢失提示。 */
data class PdfImportUiState(
    val importing: Boolean = false,
    val error: String? = null,
)

/**
 * 真实 PDF 预览的状态机。
 *
 * `pageCount` 由 `PdfRenderer` 打开文件后回填；在回填前只显示加载中，
 * 不显示任何伪造页。页索引始终被限制在 `0 until pageCount`。
 */
data class PdfPreviewUiState(
    val open: Boolean = false,
    val paperId: String = "",
    val title: String = "",
    val loading: Boolean = false,
    val error: String? = null,
    val path: String = "",
    val fileName: String = "",
    val size: Long = 0,
    val pageCount: Int = 0,
    val pageIndex: Int = 0,
    /** M3.3 标注状态与预览一起流转，关闭对话框时整体重置。 */
    val annotations: PdfAnnotationUiState = PdfAnnotationUiState(),
) {
    val hasFile: Boolean
        get() = path.isNotBlank() && !loading && error == null

    val pageLabel: String
        get() = if (pageCount > 0) "${pageIndex + 1} / $pageCount" else "— / —"

    val canGoPrevious: Boolean
        get() = hasFile && pageCount > 0 && pageIndex > 0

    val canGoNext: Boolean
        get() = hasFile && pageCount > 0 && pageIndex < pageCount - 1

    fun withPageCount(count: Int): PdfPreviewUiState {
        val safeCount = count.coerceAtLeast(0)
        return copy(
            pageCount = safeCount,
            pageIndex = pageIndex.coerceIn(0, (safeCount - 1).coerceAtLeast(0)),
        )
    }

    fun nextPage(): PdfPreviewUiState =
        if (canGoNext) copy(pageIndex = pageIndex + 1) else this

    fun previousPage(): PdfPreviewUiState =
        if (canGoPrevious) copy(pageIndex = pageIndex - 1) else this

    companion object {
        fun loading(paperId: String, title: String): PdfPreviewUiState = PdfPreviewUiState(
            open = true,
            paperId = paperId,
            title = title,
            loading = true,
        )

        fun failure(paperId: String, title: String, message: String): PdfPreviewUiState =
            PdfPreviewUiState(
                open = true,
                paperId = paperId,
                title = title,
                loading = false,
                error = message,
            )

        fun fromPdf(
            paperId: String,
            title: String,
            pdf: PaperPdfResult,
        ): PdfPreviewUiState = PdfPreviewUiState(
            open = true,
            paperId = paperId,
            title = title,
            loading = false,
            path = pdf.path,
            fileName = pdf.fileName.ifBlank {
                pdf.path.substringAfterLast('/').ifBlank { "document.pdf" }
            },
            size = pdf.size ?: 0L,
        )
    }
}

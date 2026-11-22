package com.sciark.android.ui.workspace

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import com.sciark.android.data.PdfFiles
import java.io.File
import java.io.IOException

/**
 * SAF 选择结果只保证进程内可读，不能把 content:// URI 交给 Rust 内核。
 * 因此先查询显示名，再把字节复制到应用缓存，随后由 [PdfFiles] 校验文件头与大小。
 * 复制完成后由 ViewModel 调用 `papers.importPdf`，并负责清理缓存文件。
 */
internal object PdfPicker {
    fun copyToCache(context: Context, uri: Uri): Pair<File, String> {
        val displayName = queryDisplayName(context, uri)
            ?.let { PdfFiles.displayName(it) }
            ?: PdfFiles.fallbackNameFromUri(uri.toString())

        val dir = File(context.cacheDir, "pdf-import")
        if (!dir.exists() && !dir.mkdirs()) {
            throw IOException("无法创建 PDF 缓存目录")
        }
        val target = File(dir, PdfFiles.cacheFileName(displayName))
        val resolver = context.contentResolver
        val input = resolver.openInputStream(uri)
            ?: throw IOException("无法读取所选文件")

        try {
            input.use { source ->
                target.outputStream().use { output ->
                    val header = ByteArray(5)
                    var headerRead = 0
                    while (headerRead < header.size) {
                        val read = source.read(header, headerRead, header.size - headerRead)
                        if (read <= 0) break
                        headerRead += read
                    }
                    val magic = header.copyOf(headerRead)
                    if (!PdfFiles.hasPdfHeader(magic)) {
                        throw IOException("所选文件不是 PDF（缺少 %PDF- 文件头）")
                    }
                    output.write(magic)
                    var total = headerRead.toLong()
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val read = source.read(buffer)
                        if (read < 0) break
                        if (read == 0) continue
                        total += read
                        if (total > PdfFiles.MAX_BYTES) {
                            throw IOException("PDF 超过 50 MB 上限，未导入")
                        }
                        output.write(buffer, 0, read)
                    }
                    PdfFiles.validateSize(total)?.let { throw IOException(it) }
                }
            }
        } catch (failure: Throwable) {
            target.delete()
            throw failure
        }

        val size = target.length()
        PdfFiles.validateSize(size)?.let {
            target.delete()
            throw IOException(it)
        }
        return target to displayName
    }

    private fun queryDisplayName(context: Context, uri: Uri): String? {
        val projection = arrayOf(OpenableColumns.DISPLAY_NAME)
        return runCatching {
            context.contentResolver.query(uri, projection, null, null, null)?.use { cursor ->
                val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (index >= 0 && cursor.moveToFirst()) {
                    cursor.getString(index)
                } else {
                    null
                }
            }
        }.getOrNull()?.takeIf { it.isNotBlank() }
    }
}

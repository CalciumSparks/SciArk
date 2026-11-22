package com.sciark.android.ui.workspace

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import com.sciark.android.data.RisFiles
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream

/**
 * M2.3a：SAF 选择 RIS 后把文本读进内存，原样交给内核 `papers.importRis`。
 *
 * 只读取一次、只保留文本；不落磁盘缓存（RIS 通常远小于 PDF，10 MB 上限内
 * 可直接驻留内存）。扩展名只用于提示，内容里的 `TY  -` / `ER  -` 才是判据。
 */
internal object RisPicker {

    /** 读取成功后的文件名与 RIS 文本。 */
    data class Picked(val displayName: String, val text: String)

    /**
     * 读取所选文档并做客户端预校验。
     *
     * @throws IOException 文件不可读、超过 10 MB、或缺少 RIS 记录标记时，
     *   消息为可直接展示的中文提示。
     */
    fun read(context: Context, uri: Uri): Picked {
        val name = queryDisplayName(context, uri)
        querySize(context, uri)
            ?.takeIf { it > RisFiles.MAX_BYTES }
            ?.let { throw IOException("RIS 超过 10 MB 上限，未导入") }
        val bytes = context.contentResolver.openInputStream(uri)?.use { stream ->
            readCapped(stream)
        } ?: throw IOException("无法读取所选 RIS 文件，请重新选择")
        val text = RisFiles.decode(bytes)
        RisFiles.validate(name, bytes.size.toLong(), text)?.let { throw IOException(it) }
        return Picked(name, text)
    }

    private fun readCapped(stream: InputStream): ByteArray {
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val read = stream.read(buffer)
            if (read < 0) break
            total += read
            if (total > RisFiles.MAX_BYTES) {
                throw IOException("RIS 超过 10 MB 上限，未导入")
            }
            output.write(buffer, 0, read)
        }
        return output.toByteArray()
    }

    private fun queryDisplayName(context: Context, uri: Uri): String {
        val raw = runCatching {
            context.contentResolver
                .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor ->
                    if (cursor.moveToFirst() && !cursor.isNull(0)) cursor.getString(0) else null
                }
        }.getOrNull()
        return RisFiles.displayName(raw ?: RisFiles.fallbackNameFromUri(uri.toString()))
    }

    private fun querySize(context: Context, uri: Uri): Long? = runCatching {
        context.contentResolver
            .query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst() && !cursor.isNull(0)) cursor.getLong(0) else null
            }
    }.getOrNull()
}

package com.sciark.android.ui.workspace

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import java.io.File

/**
 * 把内核/设备端导出的 PDF 通过系统分享面板交给其他应用。
 *
 * 只复制到本应用 cache 的 `exports/` 下再授权 URI，不把 `filesDir` 私有路径
 * 直接暴露给外部；失败时返回中文错误，由界面如实显示。
 */
object PdfShare {
    fun share(context: Context, path: String, title: String): String? {
        if (path.isBlank()) return "导出文件路径为空"
        return runCatching {
            val source = File(path)
            if (!source.isFile) throw IllegalStateException("文件不存在：$path")
            val dir = File(context.cacheDir, "exports").apply { mkdirs() }
            val target = File(dir, source.name)
            source.copyTo(target, overwrite = true)
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                target,
            )
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "application/pdf"
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(Intent.EXTRA_SUBJECT, title.ifBlank { source.name })
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
            val chooser = Intent.createChooser(send, "分享 PDF").apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(chooser)
            null
        }.getOrElse { failure ->
            "无法分享 PDF：${failure.message ?: failure::class.java.simpleName}"
        }
    }
}

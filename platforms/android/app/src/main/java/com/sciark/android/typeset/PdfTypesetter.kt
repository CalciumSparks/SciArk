package com.sciark.android.typeset

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.pdf.PdfDocument
import java.io.File
import kotlin.math.roundToInt

/**
 * M3.3 原生 PDF 渲染器：android.graphics.pdf.PdfDocument（API 19+）。
 *
 * - 纯 Java/Kotlin 绘制，不依赖任何 TeX 引擎；
 * - 版式参数与 [TypesetLayout] 共用 [TypesetMetrics]，分页在 JVM 里已算好；
 * - 导出到 `context.filesDir/exports/<name>-typeset.pdf`，原始草稿不动。
 */
object PdfTypesetter {

    data class TypesetResult(
        val path: String,
        val pages: Int,
        val bytes: Long,
    )

    fun export(
        context: Context,
        document: TypesetDocument,
        options: TypesetOptions = TypesetOptions(),
    ): TypesetResult {
        val sanitized = options.sanitize()
        val metrics = sanitized.metrics()
        val layout = TypesetLayout.layout(
            document = document,
            metrics = metrics,
            includeToc = sanitized.includeToc,
            pageNumbers = sanitized.pageNumbers,
            measure = PaintMeasure(),
        )
        require(!layout.empty) { NativeTypeset.EMPTY_NOTE }
        val width = metrics.pageWidth.roundToInt()
        val height = metrics.pageHeight.roundToInt()

        val directory = File(context.filesDir, "exports").apply { mkdirs() }
        val target = File(directory, NativeTypeset.fileName(document.title))

        val pdf = PdfDocument()
        try {
            layout.pages.forEach { page ->
                val pageInfo = PdfDocument.PageInfo.Builder(width, height, page.index + 1).create()
                val pdfPage = pdf.startPage(pageInfo)
                drawPage(pdfPage.canvas, page, metrics)
                pdf.finishPage(pdfPage)
            }
            FileOutputStreamCompat.write(pdf, target)
        } finally {
            pdf.close()
        }
        return TypesetResult(path = target.absolutePath, pages = layout.pages.size, bytes = target.length())
    }

    /**
     * 把 LaTeX 源码另存为 .tex，交给桌面端编译。没有源码时明确标注纯文本导出，
     * 不伪造导言区。
     */
    fun exportLatexSource(context: Context, document: TypesetDocument, latexSource: String): String {
        val directory = File(context.filesDir, "exports").apply { mkdirs() }
        val target = File(directory, NativeTypeset.latexFileName(document.title))
        val content = if (latexSource.isNotBlank()) {
            latexSource
        } else {
            "% SciArk Android M3.3 导出\n" +
                "% 本稿暂无 LaTeX 源码，以下为纯文本正文；请在桌面端补全导言区后编译。\n\n" +
                document.body
        }
        target.writeText(content)
        return target.absolutePath
    }

    private fun drawPage(canvas: Canvas, page: TypesetPage, metrics: TypesetMetrics) {
        canvas.drawColor(Color.WHITE)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.color = Color.BLACK
        page.lines.forEach { line ->
            paint.typeface = typeface(line.bold)
            paint.textSize = line.size
            paint.isFakeBoldText = false
            paint.textAlign = Paint.Align.LEFT
            val text = textSafe(line.text)
            if (line.justify && text.isNotEmpty()) {
                drawJustified(canvas, paint, text, line.x, line.baselineY, metrics.usableWidth)
            } else {
                canvas.drawText(text, line.x, line.baselineY, paint)
            }
        }
        if (page.footer.isNotBlank()) {
            paint.typeface = typeface(false)
            paint.textSize = metrics.footerSize
            paint.color = Color.rgb(120, 116, 108)
            paint.textAlign = Paint.Align.CENTER
            canvas.drawText(
                textSafe(page.footer),
                metrics.pageWidth / 2f,
                metrics.pageHeight - metrics.margin * 0.5f,
                paint,
            )
            paint.textAlign = Paint.Align.LEFT
        }
    }

    /**
     * 两端对齐：西文优先拉开词距，纯 CJK 等无空格文本按可用宽度横向拉伸。
     * 只在段落非末行使用，末行保持自然宽度。
     */
    private fun drawJustified(
        canvas: Canvas,
        paint: Paint,
        text: String,
        x: Float,
        baseline: Float,
        width: Float,
    ) {
        val words = text.split(' ')
        if (words.size <= 1) {
            val natural = paint.measureText(text)
            if (natural <= 0f || natural >= width) {
                canvas.drawText(text, x, baseline, paint)
                return
            }
            val scaleX = width / natural
            canvas.save()
            canvas.scale(scaleX, 1f, 0f, 0f)
            canvas.drawText(text, x / scaleX, baseline, paint)
            canvas.restore()
            return
        }
        val spaceWidth = paint.measureText(" ")
        var natural = 0f
        words.forEach { word -> natural += paint.measureText(word) }
        natural += spaceWidth * (words.size - 1)
        val extra = (width - natural).coerceAtLeast(0f)
        val gap = spaceWidth + extra / (words.size - 1)
        var cursor = x
        words.forEachIndexed { index, word ->
            canvas.drawText(word, cursor, baseline, paint)
            cursor += paint.measureText(word)
            if (index < words.size - 1) cursor += gap
        }
    }

    private fun typeface(bold: Boolean): Typeface =
        Typeface.create(Typeface.SERIF, if (bold) Typeface.BOLD else Typeface.NORMAL)

    /** 控制字符会让 drawText 绘制方框或抛异常，这里统一剔除保留换行以外的东西。 */
    private fun textSafe(text: String): String =
        text.filterNot { it.code < 0x20 && it != '\t' && it != '\n' }

    private class PaintMeasure : TypesetMeasure {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        private var bold = false

        override fun width(text: String, sizePt: Float, bold: Boolean): Float {
            if (this.bold != bold) {
                this.bold = bold
                paint.typeface = typeface(bold)
            }
            paint.textSize = sizePt
            return paint.measureText(text)
        }
    }

    /** 用最小依赖写字节，避免为一次导出引入额外 IO 抽象。 */
    private object FileOutputStreamCompat {
        fun write(pdf: PdfDocument, target: File) {
            java.io.FileOutputStream(target).use { stream -> pdf.writeTo(stream) }
        }
    }
}

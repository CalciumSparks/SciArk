package com.sciark.android.typeset

import com.sciark.android.data.CitationNode
import com.sciark.android.data.CitationNodes
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.StoredPaper

/**
 * M3.3 原生 PDF 排版的纯 Kotlin 模型与分页算法。
 *
 * 产品边界（契约里的 typeset story 由客户端拥有）：
 * - Android 只做「原生 PDF（非 LaTeX）」：系统 PdfDocument 直接分页，衬线正文、
 *   标题层级、参考文献表、正文中的 [P<n>] 标记原样保留；
 * - 不内置 TeX 引擎，不声称生成 LaTeX 排版结果；LaTeX 源码可另存为 .tex 交给桌面端。
 *
 * 本文件不引用任何 android.* 类型，分页与解析逻辑可在 JVM 单测中直接验证；
 * 真正的绘制在 [PdfTypesetter]。
 */

enum class TypesetBlockKind { TITLE, HEADING1, HEADING2, PARAGRAPH, REFERENCE }

data class TypesetBlock(
    val kind: TypesetBlockKind,
    val text: String,
)

data class TypesetReference(
    val marker: String,
    val text: String,
)

data class TypesetDocument(
    val title: String,
    val body: String,
    val references: List<TypesetReference> = emptyList(),
    val footer: String = NativeTypeset.FOOTER,
    val engine: String = NativeTypeset.ENGINE,
)

/** 原生 PDF 导出的界面状态（纯数据，Compose 层只读）。 */
data class NativeTypesetUiState(
    val exporting: Boolean = false,
    val path: String = "",
    val pages: Int = 0,
    val error: String = "",
    val latexPath: String = "",
    val latexError: String = "",
)

/** A4 595×842pt；版面参数集中在这里，渲染与测试共用同一套数值。 */
data class TypesetMetrics(
    val pageWidth: Float = 595f,
    val pageHeight: Float = 842f,
    val margin: Float = 56f,
    val bodySize: Float = 11f,
    val bodyLine: Float = 16.5f,
    val titleSize: Float = 20f,
    val titleLine: Float = 28f,
    val heading1Size: Float = 15f,
    val heading1Line: Float = 23f,
    val heading2Size: Float = 12.5f,
    val heading2Line: Float = 19f,
    val referenceSize: Float = 10f,
    val referenceLine: Float = 15f,
    val paragraphGap: Float = 7f,
    val headingGapBefore: Float = 12f,
    val headingGapAfter: Float = 5f,
    val footerSize: Float = 9f,
    val footerSpace: Float = 26f,
) {
    val usableWidth: Float get() = pageWidth - margin * 2
    val contentBottom: Float get() = pageHeight - margin - footerSpace
}

data class TypesetLine(
    val text: String,
    /** 绝对 x；标题也可以从这里改为居中，渲染器按 x 绘制。 */
    val x: Float,
    val baselineY: Float,
    val bold: Boolean,
    val size: Float,
)

data class TypesetPage(
    val index: Int,
    val lines: List<TypesetLine>,
    val footer: String,
)

data class TypesetLayoutResult(
    val pages: List<TypesetPage>,
    val metrics: TypesetMetrics,
    val engine: String,
    val empty: Boolean,
)

/** 文本测宽抽象：生产用 Paint.measureText，测试用固定字宽表。 */
fun interface TypesetMeasure {
    fun width(text: String, sizePt: Float, bold: Boolean): Float
}

/** 与设备字体无关的近似测宽，仅用于分页预览/单测，不用于最终绘制。 */
object CharAdvanceMeasure : TypesetMeasure {
    override fun width(text: String, sizePt: Float, bold: Boolean): Float {
        var total = 0f
        text.forEach { ch ->
            total += when {
                ch == ' ' -> 0.28f
                ch == '\t' -> 1.26f
                isWide(ch) -> 1f
                else -> 0.52f
            } * sizePt
        }
        return total
    }

    fun isWide(ch: Char): Boolean {
        val code = ch.code
        return code in 0x1100..0x115F ||
            code in 0x2E80..0xA4CF ||
            code in 0xAC00..0xD7A3 ||
            code in 0xF900..0xFAFF ||
            code in 0xFE30..0xFE4F ||
            code in 0xFF00..0xFF60
    }
}

/** 草稿正文 → 排版块：支持 `#`/`##`/`###` 标题与空行分段，[P<n>] 原样保留。 */
object TypesetMarkup {
    fun parse(body: String): List<TypesetBlock> {
        val blocks = mutableListOf<TypesetBlock>()
        val paragraph = StringBuilder()
        fun flush() {
            val text = paragraph.toString().trim()
            if (text.isNotEmpty()) blocks += TypesetBlock(TypesetBlockKind.PARAGRAPH, text)
            paragraph.clear()
        }

        body.lines().forEach { raw ->
            val line = raw.trimEnd()
            when {
                line.isBlank() -> flush()
                line.startsWith("#### ") -> {
                    flush()
                    blocks += TypesetBlock(TypesetBlockKind.HEADING2, line.removePrefix("#### ").trim())
                }
                line.startsWith("### ") -> {
                    flush()
                    blocks += TypesetBlock(TypesetBlockKind.HEADING2, line.removePrefix("### ").trim())
                }
                line.startsWith("## ") -> {
                    flush()
                    blocks += TypesetBlock(TypesetBlockKind.HEADING2, line.removePrefix("## ").trim())
                }
                line.startsWith("# ") -> {
                    flush()
                    blocks += TypesetBlock(TypesetBlockKind.HEADING1, line.removePrefix("# ").trim())
                }
                else -> {
                    if (paragraph.isNotEmpty()) paragraph.append('\n')
                    paragraph.append(line.trim())
                }
            }
        }
        flush()
        return blocks
    }

    fun blocks(document: TypesetDocument): List<TypesetBlock> {
        val blocks = mutableListOf<TypesetBlock>()
        if (document.title.isNotBlank()) {
            blocks += TypesetBlock(TypesetBlockKind.TITLE, document.title.trim())
        }
        blocks += parse(document.body)
        if (document.references.isNotEmpty()) {
            blocks += TypesetBlock(TypesetBlockKind.HEADING1, "参考文献")
            document.references.forEach { reference ->
                val text = reference.text.trim()
                val line = if (reference.marker.isBlank()) text else "${reference.marker} $text"
                blocks += TypesetBlock(TypesetBlockKind.REFERENCE, line)
            }
        }
        return blocks
    }
}

/** 贪心换行：CJK 可在任意字符后断行，西文优先在空格处断行。 */
object TypesetTextWrap {
    fun wrap(
        text: String,
        maxWidth: Float,
        sizePt: Float,
        bold: Boolean,
        measure: TypesetMeasure,
    ): List<String> {
        val normalized = text.replace('\n', ' ').trim()
        if (normalized.isEmpty()) return emptyList()
        val lines = mutableListOf<String>()
        val line = StringBuilder()
        var breakIndex = -1

        fun refreshBreak() {
            breakIndex = line.lastIndexOf(' ')
            if (breakIndex < 0 && line.isNotEmpty() && CharAdvanceMeasure.isWide(line.last())) {
                breakIndex = line.length
            }
        }

        var index = 0
        while (index < normalized.length) {
            line.append(normalized[index])
            if (normalized[index] == ' ' || CharAdvanceMeasure.isWide(normalized[index])) {
                breakIndex = line.length
            }
            if (measure.width(line.toString(), sizePt, bold) > maxWidth && line.length > 1) {
                val cut = breakIndex.takeIf { it in 1 until line.length } ?: line.length - 1
                val head = line.substring(0, cut).trimEnd()
                if (head.isNotEmpty()) lines += head
                val tail = StringBuilder(line.substring(cut).trimStart())
                line.clear()
                line.append(tail)
                refreshBreak()
            }
            index += 1
        }
        val last = line.toString().trimEnd()
        if (last.isNotEmpty()) lines += last
        return lines
    }
}

/** 分页：段落跨页继续，标题与后续内容尽量同页。 */
object TypesetLayout {
    private data class Style(
        val size: Float,
        val line: Float,
        val bold: Boolean,
        val gapBefore: Float,
        val gapAfter: Float,
    )

    fun layout(
        document: TypesetDocument,
        metrics: TypesetMetrics = TypesetMetrics(),
        measure: TypesetMeasure = CharAdvanceMeasure,
    ): TypesetLayoutResult {
        val blocks = TypesetMarkup.blocks(document)
        val pages = mutableListOf<MutableList<TypesetLine>>()
        var current = mutableListOf<TypesetLine>()
        var y = metrics.margin

        fun flush() {
            if (current.isNotEmpty()) {
                pages.add(current)
                current = mutableListOf()
            }
            y = metrics.margin
        }

        fun styleOf(kind: TypesetBlockKind): Style = when (kind) {
            TypesetBlockKind.TITLE -> Style(
                size = metrics.titleSize,
                line = metrics.titleLine,
                bold = true,
                gapBefore = 0f,
                gapAfter = metrics.paragraphGap + 4f,
            )
            TypesetBlockKind.HEADING1 -> Style(
                size = metrics.heading1Size,
                line = metrics.heading1Line,
                bold = true,
                gapBefore = if (current.isEmpty() && y == metrics.margin) 0f else metrics.headingGapBefore,
                gapAfter = metrics.headingGapAfter,
            )
            TypesetBlockKind.HEADING2 -> Style(
                size = metrics.heading2Size,
                line = metrics.heading2Line,
                bold = true,
                gapBefore = if (current.isEmpty() && y == metrics.margin) 0f else metrics.headingGapBefore * 0.75f,
                gapAfter = metrics.headingGapAfter,
            )
            TypesetBlockKind.REFERENCE -> Style(
                size = metrics.referenceSize,
                line = metrics.referenceLine,
                bold = false,
                gapBefore = 0f,
                gapAfter = 3f,
            )
            TypesetBlockKind.PARAGRAPH -> Style(
                size = metrics.bodySize,
                line = metrics.bodyLine,
                bold = false,
                gapBefore = 0f,
                gapAfter = metrics.paragraphGap,
            )
        }

        blocks.forEach { block ->
            val style = styleOf(block.kind)
            val lines = TypesetTextWrap.wrap(
                text = block.text,
                maxWidth = metrics.usableWidth,
                sizePt = style.size,
                bold = style.bold,
                measure = measure,
            )
            if (lines.isEmpty()) return@forEach

            val isHeading = block.kind == TypesetBlockKind.TITLE ||
                block.kind == TypesetBlockKind.HEADING1 ||
                block.kind == TypesetBlockKind.HEADING2
            if (isHeading && y > metrics.margin) {
                y += style.gapBefore
            }
            // 标题最多两行；如果剩余空间连「标题 + 一行正文」都放不下，直接换页。
            val keepWithNext = style.line * lines.size + style.gapAfter +
                (if (isHeading) metrics.bodyLine else 0f)
            if (isHeading && y + keepWithNext > metrics.contentBottom && current.isNotEmpty()) {
                flush()
            }

            lines.forEach { text ->
                if (y + style.line > metrics.contentBottom && current.isNotEmpty()) {
                    flush()
                }
                val baseline = y + style.size * 0.82f
                current.add(TypesetLine(
                    text = text,
                    x = metrics.margin,
                    baselineY = baseline,
                    bold = style.bold,
                    size = style.size,
                ))
                y += style.line
            }
            y += style.gapAfter
        }

        flush()
        if (pages.isEmpty()) {
            pages.add(mutableListOf())
        }
        val built = pages.mapIndexed { index, lines ->
            TypesetPage(
                index = index,
                lines = lines,
                footer = "${document.footer} · 第 ${index + 1} 页",
            )
        }
        return TypesetLayoutResult(
            pages = built,
            metrics = metrics,
            engine = document.engine,
            empty = blocks.isEmpty() || blocks.all { it.text.isBlank() },
        )
    }
}

/** 草稿 + 引用节点 → 排版文档。 */
object TypesetBuilder {
    fun build(
        editor: DraftEditorState,
        citations: List<CitationNode>,
        papers: List<StoredPaper>,
    ): TypesetDocument {
        val title = editor.title.trim().ifBlank { "未命名文稿" }
        val references = CitationNodes.sorted(citations).map { node ->
            val paper = papers.firstOrNull { it.id == node.paperId }
            val marker = node.marker.ifBlank { CitationNodes.defaultMarker(papers, node.paperId) }
            TypesetReference(marker = marker, text = referenceText(paper, node))
        }
        return TypesetDocument(
            title = title,
            body = bodyOf(editor),
            references = references,
        )
    }

    /** 章节正文优先；章节都为空时退回去掉导言区的 LaTeX 源码。 */
    fun bodyOf(editor: DraftEditorState): String {
        val sections = editor.sections.filter { it.title.isNotBlank() || it.content.isNotBlank() }
        if (sections.any { it.content.isNotBlank() }) {
            return sections.joinToString("\n\n") { section ->
                buildString {
                    if (section.title.isNotBlank()) append("# ${section.title.trim()}\n\n")
                    append(section.content.trim())
                }
            }.trim()
        }
        return latexBody(editor.latexSource)
    }

    fun latexBody(source: String): String {
        val begin = "\\begin{document}"
        val start = source.indexOf(begin)
        val body = if (start >= 0) source.substring(start + begin.length) else source
        val end = body.indexOf("\\end{document}")
        val core = if (end >= 0) body.substring(0, end) else body
        return core.lines()
            .filterNot { it.trimStart().startsWith("\\") }
            .joinToString("\n")
            .trim()
    }

    fun referenceText(paper: StoredPaper?, node: CitationNode): String {
        if (paper == null) {
            val paperId = node.paperId.ifBlank { "未知文献" }
            val locator = node.locator.takeIf { it.isNotBlank() }?.let { " · $it" } ?: ""
            return "文献 $paperId（未在文献库中找到）$locator"
        }
        val authors = paper.authors.map { it.trim() }.filter { it.isNotEmpty() }
            .joinToString(", ").ifBlank { "未知作者" }
        val title = paper.title.trim().ifBlank { "未命名文献" }
        val venue = paper.venue.trim()
        val year = paper.year?.toString().orEmpty()
        val tail = listOf(venue, year).filter { it.isNotBlank() }.joinToString(", ")
        val base = if (tail.isBlank()) "$authors. $title." else "$authors. $title. $tail."
        val locator = node.locator.trim()
        return if (locator.isBlank()) base else "$base $locator."
    }
}

/** 原生 PDF 导出相关的界面文案与文件名（纯函数，可单测）。 */
object NativeTypeset {
    const val ENGINE = "原生 PDF（非 LaTeX）"
    const val FOOTER = "SciArk · 原生 PDF（非 LaTeX）"
    const val TITLE = "原生 PDF 排版"
    const val LATEX_ACTION = "导出 LaTeX 源码（桌面端编译）"
    const val NOTE =
        "Android 端使用系统 PdfDocument 直接生成 A4 分页 PDF（非 LaTeX）：衬线正文、标题层级、" +
            "参考文献表与 [P<n>] 标记；APK 内没有 TeX 引擎，LaTeX 排版仍需桌面端。"
    const val EMPTY_NOTE = "草稿还没有可排版的内容；请先写入章节正文或 LaTeX 源码。"

    fun badge(exporting: Boolean, error: String?, path: String): String = when {
        exporting -> "正在生成…"
        error != null -> "生成失败"
        path.isNotBlank() -> "已生成"
        else -> "待生成"
    }

    fun headline(path: String, pages: Int): String =
        if (path.isNotBlank()) "已生成 $pages 页原生 PDF" else "生成 A4 原生 PDF（非 LaTeX）"

    fun summary(path: String, pages: Int): String =
        if (path.isBlank()) {
            "输出到应用私有 exports 目录；不调用 TeX，也不修改草稿。"
        } else {
            "$path · $pages 页"
        }

    fun sanitizeFileName(raw: String): String {
        val cleaned = raw.trim().map { ch ->
            when {
                ch.isLetterOrDigit() -> ch
                ch == '-' || ch == '_' || ch == '(' || ch == ')' -> ch
                ch == '（' || ch == '）' || ch == '·' -> ch
                else -> '-'
            }
        }.joinToString("").trim('-').take(60)
        return cleaned.ifBlank { "draft" }
    }

    fun fileName(title: String): String = "${sanitizeFileName(title)}-typeset.pdf"

    fun latexFileName(title: String): String = "${sanitizeFileName(title)}.tex"
}

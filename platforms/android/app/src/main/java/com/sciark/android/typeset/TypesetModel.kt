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
    /** M3.4 排版设置：客户端持有，随导出面板展示，导出时映射为 TypesetMetrics。 */
    val options: TypesetOptions = TypesetOptions(),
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
    /** 段落中除末行外两端对齐；渲染器按 usableWidth 拉伸或补词距。 */
    val justify: Boolean = false,
)

data class TypesetPage(
    val index: Int,
    val lines: List<TypesetLine>,
    val footer: String,
)

/** 目录条目：标题级别（1/2）与最终页码（1 起）。 */
data class TypesetTocEntry(
    val title: String,
    val level: Int,
    val page: Int,
)

data class TypesetLayoutResult(
    val pages: List<TypesetPage>,
    val metrics: TypesetMetrics,
    val engine: String,
    val empty: Boolean,
    /** 本次是否生成了目录；没开目录时为空。 */
    val toc: List<TypesetTocEntry> = emptyList(),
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

/**
 * 分页（M3.4）：
 * - 标题不与后文分离：标题后至少留两行正文，否则整块换页；
 * - 段落避免孤行/寡行：段首不落单（剩不足两行时先换页）、段尾不把一行留在下一页；
 * - 正文除段落末行外两端对齐（TypesetLine.justify 由渲染器拉伸）；
 * - 可选目录页：按最终物理页码生成「目录」，页码稳定（最多迭代三次）；
 * - 页脚保持「SciArk · 原生 PDF（非 LaTeX） · 第 N 页」，关闭页码时只留引擎标识。
 */
object TypesetLayout {
    private data class Style(
        val size: Float,
        val line: Float,
        val bold: Boolean,
        val gapBefore: Float,
        val gapAfter: Float,
    )

    private data class HeadingRecord(val text: String, val level: Int, val page: Int)

    private data class Flow(
        val pages: MutableList<MutableList<TypesetLine>>,
        val headings: List<HeadingRecord>,
    )

    private data class TocDraft(val title: String, val level: Int, val page: Int)

    fun layout(
        document: TypesetDocument,
        metrics: TypesetMetrics = TypesetMetrics(),
        measure: TypesetMeasure = CharAdvanceMeasure,
        includeToc: Boolean = false,
        pageNumbers: Boolean = true,
    ): TypesetLayoutResult {
        val blocks = TypesetMarkup.blocks(document)
        val empty = blocks.isEmpty() || blocks.all { it.text.isBlank() }
        if (empty) {
            return TypesetLayoutResult(
                pages = listOf(TypesetPage(0, emptyList(), footerOf(document, 0, pageNumbers))),
                metrics = metrics,
                engine = document.engine,
                empty = true,
            )
        }

        val flow = buildFlow(blocks, metrics, measure)
        val tocPages = if (includeToc) buildTocPages(flow, metrics, measure) else emptyList()
        val allPages = tocPages + flow.pages
        val pages = allPages.mapIndexed { index, lines ->
            TypesetPage(index = index, lines = lines, footer = footerOf(document, index, pageNumbers))
        }
        val toc = if (includeToc) {
            flow.headings.map { heading ->
                TypesetTocEntry(
                    title = heading.text,
                    level = heading.level,
                    page = heading.page + tocPages.size + 1,
                )
            }
        } else {
            emptyList()
        }
        return TypesetLayoutResult(
            pages = pages,
            metrics = metrics,
            engine = document.engine,
            empty = false,
            toc = toc,
        )
    }

    private fun footerOf(document: TypesetDocument, index: Int, pageNumbers: Boolean): String =
        if (pageNumbers) "${document.footer} · 第 ${index + 1} 页" else document.footer

    private fun buildFlow(
        blocks: List<TypesetBlock>,
        metrics: TypesetMetrics,
        measure: TypesetMeasure,
    ): Flow {
        val pages = mutableListOf<MutableList<TypesetLine>>()
        var current = mutableListOf<TypesetLine>()
        var y = metrics.margin
        val headings = mutableListOf<HeadingRecord>()

        fun flush() {
            if (current.isNotEmpty()) {
                pages.add(current)
                current = mutableListOf()
            }
            y = metrics.margin
        }

        fun atTop(): Boolean = current.isEmpty() && y <= metrics.margin + 0.01f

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
                gapBefore = if (atTop()) 0f else metrics.headingGapBefore,
                gapAfter = metrics.headingGapAfter,
            )
            TypesetBlockKind.HEADING2 -> Style(
                size = metrics.heading2Size,
                line = metrics.heading2Line,
                bold = true,
                gapBefore = if (atTop()) 0f else metrics.headingGapBefore * 0.75f,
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
            val isBody = block.kind == TypesetBlockKind.PARAGRAPH ||
                block.kind == TypesetBlockKind.REFERENCE

            if (isHeading && !atTop()) {
                y += style.gapBefore
            }
            if (isHeading) {
                // 标题不孤行：标题 + 至少两行正文都放得下才留在本页。
                val keep = style.line * lines.size + style.gapAfter + metrics.bodyLine * 2f
                if (current.isNotEmpty() && y + keep > metrics.contentBottom) {
                    flush()
                }
                if (block.kind == TypesetBlockKind.HEADING1 || block.kind == TypesetBlockKind.HEADING2) {
                    headings += HeadingRecord(
                        text = block.text.trim(),
                        level = if (block.kind == TypesetBlockKind.HEADING1) 1 else 2,
                        page = pages.size,
                    )
                }
            }

            if (isBody) {
                // 段首孤行：本页只剩一行可用空间时，整段挪到下一页。
                if (current.isNotEmpty() && lines.size >= 3) {
                    val room = ((metrics.contentBottom - y) / style.line).toInt()
                    if (room < 2) flush()
                }
                var index = 0
                while (index < lines.size) {
                    if (current.isNotEmpty() && y + style.line > metrics.contentBottom) flush()
                    val room = ((metrics.contentBottom - y) / style.line).toInt()
                    var take = minOf(lines.size - index, room)
                    if (take <= 0) {
                        if (current.isEmpty()) take = 1 else {
                            flush()
                            continue
                        }
                    }
                    val remaining = lines.size - index - take
                    // 寡行：只差一行到页末时把最后两行一起挪到下一页。
                    if (remaining == 1 && take >= 3) take -= 1
                    for (i in 0 until take) {
                        val lineIndex = index + i
                        val text = lines[lineIndex]
                        val lastOfParagraph = lineIndex == lines.size - 1
                        current += TypesetLine(
                            text = text,
                            x = metrics.margin,
                            baselineY = y + style.size * 0.82f,
                            bold = style.bold,
                            size = style.size,
                            justify = block.kind == TypesetBlockKind.PARAGRAPH && !lastOfParagraph && text.length > 1,
                        )
                        y += style.line
                    }
                    index += take
                    if (index < lines.size) flush()
                }
            } else {
                lines.forEach { text ->
                    if (current.isNotEmpty() && y + style.line > metrics.contentBottom) flush()
                    current.add(
                        TypesetLine(
                            text = text,
                            x = metrics.margin,
                            baselineY = y + style.size * 0.82f,
                            bold = style.bold,
                            size = style.size,
                        ),
                    )
                    y += style.line
                }
            }
            y += style.gapAfter
        }

        flush()
        if (pages.isEmpty()) pages.add(mutableListOf())
        return Flow(pages = pages, headings = headings)
    }

    /** 目录页；页码取自最终物理页，页数变化时最多再迭代三次。 */
    private fun buildTocPages(
        flow: Flow,
        metrics: TypesetMetrics,
        measure: TypesetMeasure,
    ): List<MutableList<TypesetLine>> {
        var offset = 1
        var pages = layoutToc(
            entries = flow.headings.map { TocDraft(it.text, it.level, it.page + offset) },
            metrics = metrics,
            measure = measure,
        )
        repeat(3) {
            val nextOffset = pages.size
            if (nextOffset == offset) return pages
            offset = nextOffset
            pages = layoutToc(
                entries = flow.headings.map { TocDraft(it.text, it.level, it.page + offset) },
                metrics = metrics,
                measure = measure,
            )
        }
        return pages
    }

    private fun layoutToc(
        entries: List<TocDraft>,
        metrics: TypesetMetrics,
        measure: TypesetMeasure,
    ): List<MutableList<TypesetLine>> {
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

        current += TypesetLine(
            text = "目录",
            x = metrics.margin,
            baselineY = y + metrics.heading1Size * 0.82f,
            bold = true,
            size = metrics.heading1Size,
        )
        y += metrics.heading1Line + metrics.headingGapAfter

        if (entries.isEmpty()) {
            current += TypesetLine(
                text = "（正文暂无章节标题）",
                x = metrics.margin,
                baselineY = y + metrics.bodySize * 0.82f,
                bold = false,
                size = metrics.bodySize,
            )
            y += metrics.bodyLine
        }

        entries.forEach { entry ->
            val indent = if (entry.level >= 2) "    " else ""
            val head = "$indent${entry.title.trim()}"
            val pageText = entry.page.toString()
            val headWidth = measure.width(head, metrics.bodySize, false)
            val pageWidth = measure.width(pageText, metrics.bodySize, false)
            val dotWidth = measure.width("·", metrics.bodySize, false).coerceAtLeast(0.5f)
            val room = metrics.usableWidth - headWidth - pageWidth - metrics.bodySize * 0.9f
            val dots = if (room <= dotWidth) "" else "·".repeat((room / dotWidth).toInt().coerceIn(2, 200))
            val text = if (dots.isEmpty()) "$head $pageText" else "$head $dots $pageText"
            if (current.isNotEmpty() && y + metrics.bodyLine > metrics.contentBottom) flush()
            current += TypesetLine(
                text = text,
                x = metrics.margin,
                baselineY = y + metrics.bodySize * 0.82f,
                bold = false,
                size = metrics.bodySize,
            )
            y += metrics.bodyLine
        }

        if (current.isNotEmpty()) pages.add(current)
        if (pages.isEmpty()) pages.add(mutableListOf())
        return pages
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

package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M3.3 PDF 标注（native-core-v1「M3.3 additions」）。
 *
 * 契约要点：
 * - 几何统一归一化到页面盒（0..1），与 PDF 实际渲染分辨率无关；
 * - highlight / rect / note 需要 rect；ink 需要 2..4000 个 points；
 * - opacity 收敛到 0.05..1.0，strokeWidth 收敛到 0.0005..0.02；
 * - note / quote 去空白后最多 2000 字符；
 * - 保存按 id upsert，空 id 由内核生成 UUID。
 *
 * 本文件同时提供纯 Kotlin 的几何收敛与界面状态，便于 JVM 单测覆盖。
 */

@Serializable
data class AnnotationRect(
    val x: Double = 0.0,
    val y: Double = 0.0,
    val w: Double = 0.0,
    val h: Double = 0.0,
)

@Serializable
data class AnnotationPoint(
    val x: Double = 0.0,
    val y: Double = 0.0,
)

@Serializable
data class PaperAnnotation(
    val id: String = "",
    val paperId: String = "",
    /** 1 基页码。 */
    val page: Int = 1,
    /** highlight / ink / note / rect。 */
    val kind: String = AnnotationKind.HIGHLIGHT,
    /** #rrggbb。 */
    val color: String = AnnotationColors.DEFAULT,
    val opacity: Double = AnnotationGeometry.DEFAULT_OPACITY,
    val rect: AnnotationRect = AnnotationRect(),
    val quads: List<AnnotationRect> = emptyList(),
    val points: List<AnnotationPoint> = emptyList(),
    val strokeWidth: Double = AnnotationGeometry.DEFAULT_STROKE,
    val note: String = "",
    val quote: String = "",
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class PaperAnnotationsParams(
    val projectId: String,
    val paperId: String,
)

@Serializable
data class PaperAnnotationsResult(
    val annotations: List<PaperAnnotation> = emptyList(),
)

@Serializable
data class SavePaperAnnotationParams(
    val projectId: String,
    val paperId: String,
    val annotation: PaperAnnotation,
)

@Serializable
data class SavePaperAnnotationResult(
    val annotation: PaperAnnotation = PaperAnnotation(),
    val annotations: List<PaperAnnotation> = emptyList(),
)

@Serializable
data class DeletePaperAnnotationParams(
    val projectId: String,
    val paperId: String,
    val id: String,
)

@Serializable
data class DeletePaperAnnotationResult(
    val deleted: Boolean = false,
    val annotations: List<PaperAnnotation> = emptyList(),
)

/**
 * M3.4 `papers.annotatedPdf` 参数。
 *
 * - `pages` 为 1 基页子集；缺省表示全部页。被排除页上的标注不参与导出，
 *   副本保留的页按升序排列；
 * - `includeNotes` 缺省 true；false 时只保留几何图形，不写入备注文字。
 */
@Serializable
data class AnnotatedPdfParams(
    val projectId: String,
    val paperId: String,
    val pages: List<Int>? = null,
    val includeNotes: Boolean = true,
)

@Serializable
data class AnnotatedPdfResult(
    /** 内核写出的标注副本绝对路径；原 PDF 不变。 */
    val path: String = "",
    val pages: Int = 0,
    val annotations: Int = 0,
    /** M3.4：副本实际保留的 1 基页码（升序）；旧内核缺省为空。 */
    val includedPages: List<Int> = emptyList(),
)

/** 标注类型常量与中文标签。 */
object AnnotationKind {
    const val HIGHLIGHT = "highlight"
    const val INK = "ink"
    const val NOTE = "note"
    const val RECT = "rect"

    val all: List<String> = listOf(HIGHLIGHT, INK, NOTE, RECT)

    fun label(kind: String): String = when (kind) {
        HIGHLIGHT -> "荧光笔"
        INK -> "墨迹"
        NOTE -> "备注"
        RECT -> "矩形"
        else -> "标注"
    }

    fun isKnown(kind: String): Boolean = kind in all

    fun normalize(kind: String): String = kind.trim().lowercase().takeIf(::isKnown) ?: HIGHLIGHT

    /** ink 只需要 points；其余类型必须提供 rect。 */
    fun requiresPoints(kind: String): Boolean = normalize(kind) == INK

    fun requiresRect(kind: String): Boolean = !requiresPoints(kind)
}

/** 标注调色板：只使用 #rrggbb，便于内核原样保存。 */
object AnnotationColors {
    data class Swatch(val hex: String, val label: String)

    val all: List<Swatch> = listOf(
        Swatch("#f2c14e", "藤黄"),
        Swatch("#e07a5f", "朱砂"),
        Swatch("#81b29a", "青瓷"),
        Swatch("#5b8def", "靛蓝"),
        Swatch("#8f6bb3", "紫藤"),
    )

    val DEFAULT: String = all.first().hex

    private val HEX = Regex("^#[0-9a-fA-F]{6}$")

    fun normalize(hex: String): String {
        val trimmed = hex.trim()
        return if (HEX.matches(trimmed)) trimmed.lowercase() else DEFAULT
    }

    fun label(hex: String): String =
        all.firstOrNull { it.hex.equals(hex, ignoreCase = true) }?.label ?: normalize(hex)

    fun cycle(current: String): String {
        val index = all.indexOfFirst { it.hex.equals(current, ignoreCase = true) }
        return all[(index + 1).mod(all.size)].hex
    }

    /** 纯 Kotlin 解析为 ARGB 整数；失败回退默认色。 */
    fun argb(hex: String): Long {
        val value = normalize(hex).removePrefix("#").toLong(16)
        return 0xFF000000L or value
    }
}

/** 归一化几何的收敛规则；全部为纯函数，可直接单测。 */
object AnnotationGeometry {
    const val MIN_OPACITY = 0.05
    const val MAX_OPACITY = 1.0
    const val MIN_STROKE = 0.0005
    const val MAX_STROKE = 0.02
    const val DEFAULT_OPACITY = 0.32
    const val DEFAULT_STROKE = 0.003
    const val MAX_TEXT = 2000
    const val MAX_POINTS = 4000

    fun clamp01(value: Double): Double =
        if (value.isNaN()) 0.0 else value.coerceIn(0.0, 1.0)

    fun normalizeRect(startX: Double, startY: Double, endX: Double, endY: Double): AnnotationRect {
        val left = clamp01(minOf(startX, endX))
        val top = clamp01(minOf(startY, endY))
        val right = clamp01(maxOf(startX, endX))
        val bottom = clamp01(maxOf(startY, endY))
        return clampRect(AnnotationRect(x = left, y = top, w = right - left, h = bottom - top))
    }

    fun clampRect(rect: AnnotationRect): AnnotationRect {
        val x = clamp01(rect.x)
        val y = clamp01(rect.y)
        val w = clamp01(rect.w).coerceAtMost(1.0 - x)
        val h = clamp01(rect.h).coerceAtMost(1.0 - y)
        return AnnotationRect(x = x, y = y, w = w, h = h)
    }

    fun clampPoints(points: List<AnnotationPoint>): List<AnnotationPoint> =
        points.asSequence()
            .filter { !it.x.isNaN() && !it.y.isNaN() }
            .map { AnnotationPoint(clamp01(it.x), clamp01(it.y)) }
            .take(MAX_POINTS)
            .toList()

    fun clampOpacity(value: Double): Double =
        if (value.isNaN()) DEFAULT_OPACITY else value.coerceIn(MIN_OPACITY, MAX_OPACITY)

    fun clampStroke(value: Double): Double =
        if (value.isNaN()) DEFAULT_STROKE else value.coerceIn(MIN_STROKE, MAX_STROKE)

    fun clampText(value: String): String = value.trim().take(MAX_TEXT)

    fun area(rect: AnnotationRect): Double = clampRect(rect).let { it.w * it.h }

    fun contains(rect: AnnotationRect, x: Double, y: Double): Boolean {
        val box = clampRect(rect)
        return x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h
    }

    /** 命中测试的默认容差（页面归一化坐标，约等于 1.2% 页宽）。 */
    const val HIT_TOLERANCE = 0.012

    /** 点到线段的距离；用于墨迹标注的命中测试。 */
    fun distanceToSegment(
        ax: Double,
        ay: Double,
        bx: Double,
        by: Double,
        x: Double,
        y: Double,
    ): Double {
        val dx = bx - ax
        val dy = by - ay
        val lengthSquared = dx * dx + dy * dy
        if (lengthSquared <= 1e-12) return Math.hypot(x - ax, y - ay)
        val t = (((x - ax) * dx + (y - ay) * dy) / lengthSquared).coerceIn(0.0, 1.0)
        val px = ax + t * dx
        val py = ay + t * dy
        return Math.hypot(x - px, y - py)
    }

    /** 点到折线（墨迹）的最小距离；少于 2 个点时按点距离处理。 */
    fun distanceToInk(points: List<AnnotationPoint>, x: Double, y: Double): Double {
        if (points.isEmpty()) return Double.MAX_VALUE
        if (points.size == 1) return Math.hypot(x - points[0].x, y - points[0].y)
        var best = Double.MAX_VALUE
        for (index in 1 until points.size) {
            val a = points[index - 1]
            val b = points[index]
            val distance = distanceToSegment(a.x, a.y, b.x, b.y, x, y)
            if (distance < best) best = distance
        }
        return best
    }

    /**
     * 点击是否命中已有标注：墨迹按折线距离，其余按矩形框（零点几的容差）。
     * 供画布「先选中、再拖动」使用，纯函数可直接单测。
     */
    fun hit(
        annotation: PaperAnnotation,
        x: Double,
        y: Double,
        tolerance: Double = HIT_TOLERANCE,
    ): Boolean {
        if (!x.isFinite() || !y.isFinite()) return false
        return if (AnnotationKind.requiresPoints(annotation.kind)) {
            distanceToInk(annotation.points, x, y) <= tolerance
        } else {
            val box = clampRect(annotation.rect)
            val pad = tolerance.coerceAtLeast(0.0)
            x >= box.x - pad && x <= box.x + box.w + pad &&
                y >= box.y - pad && y <= box.y + box.h + pad
        }
    }

    /**
     * 平移标注（拖动移动）：整体位移并夹回 0..1，几何形状与相对位置保持不变。
     * 墨迹按所有点的包围盒夹紧，其余按 rect（quads 一起平移）。
     */
    fun translate(annotation: PaperAnnotation, dx: Double, dy: Double): PaperAnnotation {
        val safeDx = if (dx.isFinite()) dx else 0.0
        val safeDy = if (dy.isFinite()) dy else 0.0
        if (AnnotationKind.requiresPoints(annotation.kind) && annotation.points.isNotEmpty()) {
            val minX = annotation.points.minOf { it.x }
            val maxX = annotation.points.maxOf { it.x }
            val minY = annotation.points.minOf { it.y }
            val maxY = annotation.points.maxOf { it.y }
            val shiftX = safeDx.coerceIn(-minX, 1.0 - maxX)
            val shiftY = safeDy.coerceIn(-minY, 1.0 - maxY)
            if (shiftX == 0.0 && shiftY == 0.0) return annotation
            return annotation.copy(
                points = annotation.points.map {
                    AnnotationPoint(clamp01(it.x + shiftX), clamp01(it.y + shiftY))
                },
            )
        }
        val rect = clampRect(annotation.rect)
        val shiftX = safeDx.coerceIn(-rect.x, 1.0 - rect.x - rect.w)
        val shiftY = safeDy.coerceIn(-rect.y, 1.0 - rect.y - rect.h)
        if (shiftX == 0.0 && shiftY == 0.0) return annotation
        val moved = rect.copy(
            x = clamp01(rect.x + shiftX),
            y = clamp01(rect.y + shiftY),
        )
        val quads = annotation.quads
            .ifEmpty { listOf(rect) }
            .map { clampRect(it.copy(x = it.x + shiftX, y = it.y + shiftY)) }
            .ifEmpty { listOf(moved) }
        return annotation.copy(rect = moved, quads = quads)
    }

    /**
     * 选中框：墨迹取所有点的包围盒，其余取 rect；供画布高亮与「移动到可见区域」使用。
     */
    fun boundsOf(annotation: PaperAnnotation): AnnotationRect {
        if (AnnotationKind.requiresPoints(annotation.kind) && annotation.points.isNotEmpty()) {
            val minX = annotation.points.minOf { it.x }
            val maxX = annotation.points.maxOf { it.x }
            val minY = annotation.points.minOf { it.y }
            val maxY = annotation.points.maxOf { it.y }
            return clampRect(AnnotationRect(minX, minY, maxX - minX, maxY - minY))
        }
        return clampRect(annotation.rect)
    }

    /** 本地构造/入参收敛；不改动内核返回的历史记录语义，只收紧契约字段。 */
    fun sanitize(annotation: PaperAnnotation, paperId: String = ""): PaperAnnotation {
        val kind = AnnotationKind.normalize(annotation.kind)
        val rect = clampRect(annotation.rect)
        val points = if (AnnotationKind.requiresPoints(kind)) {
            clampPoints(annotation.points)
        } else {
            emptyList()
        }
        val quads = annotation.quads
            .map(::clampRect)
            .ifEmpty { listOf(rect) }
            .take(MAX_POINTS)
        return annotation.copy(
            id = annotation.id.trim(),
            paperId = annotation.paperId.trim().ifEmpty { paperId.trim() },
            page = annotation.page.coerceAtLeast(1),
            kind = kind,
            color = AnnotationColors.normalize(annotation.color),
            opacity = clampOpacity(annotation.opacity),
            rect = rect,
            quads = quads,
            points = points,
            strokeWidth = clampStroke(annotation.strokeWidth),
            note = clampText(annotation.note),
            quote = clampText(annotation.quote),
            createdAt = annotation.createdAt.trim(),
            updatedAt = annotation.updatedAt.trim(),
        )
    }
}

/**
 * PDF 预览对话框内的标注状态。
 * 数据只来自 `papers.annotations`；保存/删除后以内核返回的完整列表为准。
 */
data class PdfAnnotationUiState(
    /** M3.4：除四种标注类型外还包含橡皮擦（erase）。 */
    val tool: String = AnnotationKind.HIGHLIGHT,
    val color: String = AnnotationColors.DEFAULT,
    val items: List<PaperAnnotation> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
    val saving: Boolean = false,
    val saveError: String? = null,
    /** 本次会话最后保存的标注 id，用于「撤销」。 */
    val lastSavedId: String = "",
    /** M3.4：画布上被点选、可拖动/编辑备注的标注 id。 */
    val selectedId: String? = null,
    /** M3.4：本地撤销/重做栈深度，由 ViewModel 的 AnnotationHistory 回填。 */
    val undoDepth: Int = 0,
    val redoDepth: Int = 0,
    val exporting: Boolean = false,
    val exportPath: String = "",
    val exportPages: Int = 0,
    val exportError: String? = null,
    /** M3.4：导出页范围模式（all / current / custom）。 */
    val exportPagesMode: String = AnnotationExport.MODE_ALL,
    /** M3.4：自定义范围输入，如 `1-3,5`。 */
    val exportRangeText: String = "",
    /** M3.4：是否把备注文字写入副本。 */
    val exportIncludeNotes: Boolean = true,
) {
    fun forPage(page: Int): List<PaperAnnotation> = items.filter { it.page == page }

    fun countForPage(page: Int): Int = items.count { it.page == page }

    /** 按页码升序分组，供标注列表展示。 */
    fun grouped(): List<Pair<Int, List<PaperAnnotation>>> =
        items.groupBy { it.page }
            .toSortedMap()
            .map { (page, list) -> page to list.sortedBy { it.rect.y } }

    val total: Int get() = items.size

    val canUndo: Boolean get() = undoDepth > 0 && !saving

    val canRedo: Boolean get() = redoDepth > 0 && !saving

    val erasing: Boolean get() = AnnotationTools.isErase(tool)

    /** 当前选中的标注；列表刷新后 id 消失时返回 null。 */
    fun selected(): PaperAnnotation? =
        selectedId?.let { id -> items.firstOrNull { it.id == id } }

    val exportName: String
        get() = exportPath.substringAfterLast('/').ifBlank { exportPath }

    companion object {
        fun loading(): PdfAnnotationUiState = PdfAnnotationUiState(loading = true)
    }
}

/** 画布工具：四种标注类型 + 橡皮擦（橡皮擦只作用于本地删除，不落库为新标注）。 */
object AnnotationTools {
    const val ERASE: String = "erase"

    val all: List<String> = AnnotationKind.all + ERASE

    fun label(tool: String): String =
        if (isErase(tool)) "橡皮擦" else AnnotationKind.label(tool)

    fun normalize(tool: String): String {
        val trimmed = tool.trim().lowercase()
        return if (trimmed == ERASE || AnnotationKind.isKnown(trimmed)) trimmed else AnnotationKind.HIGHLIGHT
    }

    fun isErase(tool: String): Boolean = tool.trim().lowercase() == ERASE
}

/**
 * M3.4 标注副本导出选项：全部页 / 当前页 / 自定义范围 + 是否包含备注。
 * 全部为纯函数，导出参数最终由 [AnnotatedPdfParams] 序列化。
 */
object AnnotationExport {
    const val MODE_ALL: String = "all"
    const val MODE_CURRENT: String = "current"
    const val MODE_CUSTOM: String = "custom"

    val modes: List<String> = listOf(MODE_ALL, MODE_CURRENT, MODE_CUSTOM)

    fun label(mode: String): String = when (normalizeMode(mode)) {
        MODE_CURRENT -> "当前页"
        MODE_CUSTOM -> "自定义范围"
        else -> "全部页"
    }

    fun normalizeMode(mode: String): String =
        mode.trim().lowercase().takeIf { it in modes } ?: MODE_ALL

    /**
     * 解析 `1-3,5,8-` 形式的页范围：升序去重，1 基；非法/越界返回 null。
     * 越界不静默截断，避免用户以为导出了未选中的页。
     */
    fun parseRange(text: String, pageCount: Int): List<Int>? {
        if (pageCount <= 0) return null
        val parts = text.split(',', '，', ';', '；')
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        if (parts.isEmpty()) return null
        val pages = sortedSetOf<Int>()
        for (part in parts) {
            val dash = part.indexOf('-')
            if (dash < 0) {
                val value = part.toIntOrNull() ?: return null
                if (value < 1 || value > pageCount) return null
                pages += value
            } else {
                val start = part.substring(0, dash).trim().toIntOrNull() ?: return null
                val tail = part.substring(dash + 1).trim()
                val end = if (tail.isEmpty()) pageCount else (tail.toIntOrNull() ?: return null)
                if (start < 1 || end > pageCount || start > end) return null
                for (page in start..end) pages += page
            }
        }
        return pages.toList().ifEmpty { null }
    }

    /** 按模式解析实际导出页；自定义范围非法时返回 null（界面据此禁用导出）。 */
    fun resolve(
        mode: String,
        rangeText: String,
        pageCount: Int,
        currentPage: Int,
    ): List<Int>? = when (normalizeMode(mode)) {
        MODE_CURRENT -> {
            if (pageCount <= 0) null else listOf(currentPage.coerceIn(1, pageCount))
        }
        MODE_CUSTOM -> parseRange(rangeText, pageCount)
        else -> if (pageCount <= 0) null else (1..pageCount).toList()
    }

    /** `[1,2,3,5]` → `1-3,5`，用于紧凑展示。 */
    fun compact(pages: List<Int>): String {
        val sorted = pages.filter { it > 0 }.distinct().sorted()
        if (sorted.isEmpty()) return ""
        val builder = StringBuilder()
        var start = sorted.first()
        var previous = start
        for (index in 1 until sorted.size) {
            val page = sorted[index]
            if (page == previous + 1) {
                previous = page
                continue
            }
            if (builder.isNotEmpty()) builder.append(',')
            builder.append(if (start == previous) "$start" else "$start-$previous")
            start = page
            previous = page
        }
        if (builder.isNotEmpty()) builder.append(',')
        builder.append(if (start == previous) "$start" else "$start-$previous")
        return builder.toString()
    }

    /** 导出面板的一行摘要：模式、实际页码与备注开关。 */
    fun summary(
        mode: String,
        rangeText: String,
        pageCount: Int,
        currentPage: Int,
        includeNotes: Boolean,
    ): String {
        val pages = resolve(mode, rangeText, pageCount, currentPage)
        val scope = when {
            pages == null -> "自定义范围无效"
            normalizeMode(mode) == MODE_ALL -> "全部 $pageCount 页"
            normalizeMode(mode) == MODE_CURRENT -> "第 $currentPage 页"
            else -> "第 ${compact(pages)} 页"
        }
        val count = pages?.size ?: 0
        val notes = if (includeNotes) "含备注" else "仅几何图形"
        return if (pages == null) "$scope · $notes" else "$scope · 共 $count 页 · $notes"
    }
}

/**
 * 标注编辑历史（本地撤销/重做）。
 *
 * 只记录已成功写入内核的操作，因此撤销/重做都是再次调用
 * `papers.saveAnnotation` / `papers.deleteAnnotation`：
 * - 新建 → 撤销 = 删除；
 * - 修改（同一 id）→ 撤销 = 写回旧版本（createdAt 保持）；
 * - 删除 → 撤销 = 重新保存。
 */
class AnnotationHistory {
    data class Edit(val kind: String, val annotation: PaperAnnotation) {
        val isSave: Boolean get() = kind == KIND_SAVE
    }

    private data class Step(val forward: Edit, val inverse: Edit)

    private val undoStack = ArrayDeque<Step>()
    private val redoStack = ArrayDeque<Step>()
    private val limit = MAX_DEPTH

    val canUndo: Boolean get() = undoStack.isNotEmpty()
    val canRedo: Boolean get() = redoStack.isNotEmpty()
    val undoDepth: Int get() = undoStack.size
    val redoDepth: Int get() = redoStack.size

    /**
     * 记录一次成功的保存。`before` 为同一 id 的旧版本（新建时为 null）；
     * `after` 必须是内核返回的完整标注（已带 id）。
     */
    fun recordSave(before: PaperAnnotation?, after: PaperAnnotation) {
        if (after.id.isBlank()) return
        val forward = Edit(KIND_SAVE, AnnotationGeometry.sanitize(after))
        val inverse = if (before == null || before.id.isBlank()) {
            Edit(KIND_DELETE, forward.annotation)
        } else {
            Edit(KIND_SAVE, AnnotationGeometry.sanitize(before))
        }
        push(Step(forward, inverse))
    }

    fun recordRemove(removed: PaperAnnotation) {
        if (removed.id.isBlank()) return
        val sanitized = AnnotationGeometry.sanitize(removed)
        push(Step(Edit(KIND_DELETE, sanitized), Edit(KIND_SAVE, sanitized)))
    }

    /** 返回需要写回内核的一步；没有可撤销内容时返回 null。 */
    fun undo(): Edit? {
        val step = undoStack.removeLastOrNull() ?: return null
        redoStack.addLast(step)
        return step.inverse
    }

    fun redo(): Edit? {
        val step = redoStack.removeLastOrNull() ?: return null
        undoStack.addLast(step)
        return step.forward
    }

    fun clear() {
        undoStack.clear()
        redoStack.clear()
    }

    private fun push(step: Step) {
        undoStack.addLast(step)
        while (undoStack.size > limit) undoStack.removeFirst()
        redoStack.clear()
    }

    companion object {
        const val KIND_SAVE: String = "save"
        const val KIND_DELETE: String = "delete"
        const val MAX_DEPTH: Int = 50
    }
}

/** 内核方法缺失（旧 JNI / DemoCore）时的统一中文提示。 */
object CoreAvailability {
    /** M3.4 起这些接口要求 core 0.11.0；旧 JNI 会返回 unknown_method。 */
    const val REQUIRED_VERSION: String = "0.11.0"

    private val MISSING = setOf(
        "unknown_method",
        "unsupported",
        "unsupported_method",
        "not_implemented",
    )

    fun isMissing(code: String): Boolean = code.trim().lowercase() in MISSING

    fun describe(subject: String, failure: Throwable): String {
        val exception = failure as? CoreException
        return if (exception != null && isMissing(exception.code)) {
            "${subject}暂不可用：当前内核版本较旧，需 ${REQUIRED_VERSION}（${exception.code}），" +
                "更新 libsciark_jni.so 后复跑。"
        } else {
            val message = exception?.message ?: failure.message ?: failure::class.java.simpleName
            val code = exception?.code?.takeIf { it.isNotBlank() }
            if (code != null) "${subject}失败：$message（$code）" else "${subject}失败：$message"
        }
    }
}

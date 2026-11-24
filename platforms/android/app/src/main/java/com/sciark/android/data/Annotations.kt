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

@Serializable
data class AnnotatedPdfParams(
    val projectId: String,
    val paperId: String,
)

@Serializable
data class AnnotatedPdfResult(
    /** 内核写出的标注副本绝对路径；原 PDF 不变。 */
    val path: String = "",
    val pages: Int = 0,
    val annotations: Int = 0,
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
    val exporting: Boolean = false,
    val exportPath: String = "",
    val exportPages: Int = 0,
    val exportError: String? = null,
) {
    fun forPage(page: Int): List<PaperAnnotation> = items.filter { it.page == page }

    fun countForPage(page: Int): Int = items.count { it.page == page }

    /** 按页码升序分组，供标注列表展示。 */
    fun grouped(): List<Pair<Int, List<PaperAnnotation>>> =
        items.groupBy { it.page }
            .toSortedMap()
            .map { (page, list) -> page to list.sortedBy { it.rect.y } }

    val total: Int get() = items.size

    val canUndo: Boolean get() = lastSavedId.isNotBlank() && !saving

    val exportName: String
        get() = exportPath.substringAfterLast('/').ifBlank { exportPath }

    companion object {
        fun loading(): PdfAnnotationUiState = PdfAnnotationUiState(loading = true)
    }
}

/** 内核方法缺失（旧 JNI / DemoCore）时的统一中文提示。 */
object CoreAvailability {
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
            "${subject}暂不可用：当前内核尚未实现该接口（${exception.code}），" +
                "待 core 0.10.0 的 JNI 更新后复跑。"
        } else {
            val message = exception?.message ?: failure.message ?: failure::class.java.simpleName
            val code = exception?.code?.takeIf { it.isNotBlank() }
            if (code != null) "${subject}失败：$message（$code）" else "${subject}失败：$message"
        }
    }
}

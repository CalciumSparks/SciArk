package com.sciark.android.typeset

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * M3.4 原生 PDF 排版选项（客户端拥有，不是内核方法）。
 *
 * 契约默认值：字号 11pt、行距 1.45、页边距 56pt、不含目录、显示页码。
 * 选项只在导出时生效，不写回草稿；序列化成 JSON 便于随导出面板/偏好保存。
 */
@Serializable
data class TypesetOptions(
    val fontSizePt: Float = DEFAULT_FONT_SIZE,
    val lineSpacing: Float = DEFAULT_LINE_SPACING,
    val marginPt: Float = DEFAULT_MARGIN,
    val includeToc: Boolean = false,
    val pageNumbers: Boolean = true,
) {
    /** 把越界/NaN 值收敛到 UI 允许的范围。 */
    fun sanitize(): TypesetOptions = TypesetOptions(
        fontSizePt = fontSizePt.takeIf { it.isFinite() }?.coerceIn(MIN_FONT_SIZE, MAX_FONT_SIZE) ?: DEFAULT_FONT_SIZE,
        lineSpacing = lineSpacing.takeIf { it.isFinite() }?.coerceIn(MIN_LINE_SPACING, MAX_LINE_SPACING) ?: DEFAULT_LINE_SPACING,
        marginPt = marginPt.takeIf { it.isFinite() }?.coerceIn(MIN_MARGIN, MAX_MARGIN) ?: DEFAULT_MARGIN,
        includeToc = includeToc,
        pageNumbers = pageNumbers,
    )

    /**
     * 由选项推导版面参数：正文字号/行距/页边距直接生效，标题与间距按比例缩放，
     * 页脚高度随页码开关调整（页码关掉后不多留空白）。
     */
    fun metrics(): TypesetMetrics {
        val options = sanitize()
        val body = options.fontSizePt
        val line = body * options.lineSpacing
        val title = body * 1.78f
        val heading1 = body * 1.34f
        val heading2 = body * 1.12f
        val reference = (body - 1f).coerceAtLeast(8.5f)
        return TypesetMetrics(
            margin = options.marginPt,
            bodySize = body,
            bodyLine = line,
            titleSize = title,
            titleLine = title * 1.4f,
            heading1Size = heading1,
            heading1Line = heading1 * 1.52f,
            heading2Size = heading2,
            heading2Line = heading2 * 1.5f,
            referenceSize = reference,
            referenceLine = reference * 1.5f,
            paragraphGap = body * 0.62f,
            headingGapBefore = body * 1.05f,
            headingGapAfter = body * 0.45f,
            footerSize = (body * 0.8f).coerceAtLeast(8f),
            footerSpace = if (options.pageNumbers) 26f else 12f,
        )
    }

    /** 面板上的一行摘要。 */
    fun summary(): String = buildString {
        append("字号 ").append(fontSizeLabel()).append(" pt")
        append(" · 行距 ").append(lineSpacingLabel())
        append(" · 边距 ").append(marginPt.toInt()).append(" pt")
        append(" · 目录 ").append(if (includeToc) "开" else "关")
        append(" · 页码 ").append(if (pageNumbers) "开" else "关")
    }

    fun fontSizeLabel(): String = formatDecimal(fontSizePt)

    fun lineSpacingLabel(): String = formatDecimal(lineSpacing)

    fun withFontSize(value: Float): TypesetOptions = copy(fontSizePt = value).sanitize()

    fun withLineSpacing(value: Float): TypesetOptions = copy(lineSpacing = value).sanitize()

    fun withMargin(value: Float): TypesetOptions = copy(marginPt = value).sanitize()

    fun withToc(enabled: Boolean): TypesetOptions = copy(includeToc = enabled)

    fun withPageNumbers(enabled: Boolean): TypesetOptions = copy(pageNumbers = enabled)

    companion object {
        const val MIN_FONT_SIZE: Float = 10f
        const val MAX_FONT_SIZE: Float = 13f
        const val DEFAULT_FONT_SIZE: Float = 11f

        const val MIN_LINE_SPACING: Float = 1.0f
        const val MAX_LINE_SPACING: Float = 2.0f
        const val DEFAULT_LINE_SPACING: Float = 1.45f

        const val MIN_MARGIN: Float = 36f
        const val MAX_MARGIN: Float = 90f
        const val DEFAULT_MARGIN: Float = 56f

        const val DEFAULT_INCLUDE_TOC: Boolean = false
        const val DEFAULT_PAGE_NUMBERS: Boolean = true

        val DEFAULT: TypesetOptions = TypesetOptions()

        /** 1.0 → "1.0"，1.45 → "1.45"，11 → "11"。 */
        fun formatDecimal(value: Float): String {
            if (!value.isFinite()) return "0"
            val rounded = Math.round(value * 100f) / 100f
            val text = rounded.toString()
            return if (text.endsWith(".0")) text.dropLast(2) else text
        }
    }
}

/** 选项的 JSON 编解码；解析失败一律回到默认值，不让坏数据卡住导出。 */
object TypesetOptionsCodec {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    fun encode(options: TypesetOptions): String =
        json.encodeToString(TypesetOptions.serializer(), options.sanitize())

    fun decode(raw: String?): TypesetOptions {
        if (raw.isNullOrBlank()) return TypesetOptions.DEFAULT
        return runCatching {
            json.decodeFromString(TypesetOptions.serializer(), raw).sanitize()
        }.getOrElse { TypesetOptions.DEFAULT }
    }
}

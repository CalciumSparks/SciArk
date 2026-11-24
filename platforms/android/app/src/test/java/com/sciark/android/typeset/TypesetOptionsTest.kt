package com.sciark.android.typeset

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.4 排版选项（typeset.options）的纯 Kotlin 单测：默认值、收敛、派生版面与序列化。 */
class TypesetOptionsTest {

    @Test
    fun `默认选项为 11 号字 1_45 行距 56pt 边距`() {
        val options = TypesetOptions()

        assertEquals(11f, options.fontSizePt, 0.001f)
        assertEquals(1.45f, options.lineSpacing, 0.001f)
        assertEquals(56f, options.marginPt, 0.001f)
        assertFalse(options.includeToc)
        assertTrue(options.pageNumbers)
        assertEquals(options, TypesetOptions.DEFAULT)
    }

    @Test
    fun `metrics 由选项派生且正文行高等于字号乘行距`() {
        val metrics = TypesetOptions(fontSizePt = 12f, lineSpacing = 1.5f, marginPt = 72f).metrics()

        assertEquals(12f, metrics.bodySize, 0.001f)
        assertEquals(18f, metrics.bodyLine, 0.001f)
        assertEquals(72f, metrics.margin, 0.001f)
        // 默认选项：11 × 1.45 = 15.95，与 M3.3 的 16.5 不同，但只影响导出。
        assertEquals(15.95f, TypesetOptions().metrics().bodyLine, 0.001f)
    }

    @Test
    fun `sanitize 把越界与 NaN 收敛到 UI 范围`() {
        val low = TypesetOptions(fontSizePt = 3f, lineSpacing = 0.2f, marginPt = 1f).sanitize()
        assertEquals(TypesetOptions.MIN_FONT_SIZE, low.fontSizePt, 0.001f)
        assertEquals(TypesetOptions.MIN_LINE_SPACING, low.lineSpacing, 0.001f)
        assertEquals(TypesetOptions.MIN_MARGIN, low.marginPt, 0.001f)

        val high = TypesetOptions(fontSizePt = 99f, lineSpacing = 9f, marginPt = 400f).sanitize()
        assertEquals(TypesetOptions.MAX_FONT_SIZE, high.fontSizePt, 0.001f)
        assertEquals(TypesetOptions.MAX_LINE_SPACING, high.lineSpacing, 0.001f)
        assertEquals(TypesetOptions.MAX_MARGIN, high.marginPt, 0.001f)

        val nan = TypesetOptions(fontSizePt = Float.NaN, lineSpacing = Float.NaN, marginPt = Float.NaN).sanitize()
        assertEquals(TypesetOptions.DEFAULT_FONT_SIZE, nan.fontSizePt, 0.001f)
        assertEquals(TypesetOptions.DEFAULT_LINE_SPACING, nan.lineSpacing, 0.001f)
        assertEquals(TypesetOptions.DEFAULT_MARGIN, nan.marginPt, 0.001f)
    }

    @Test
    fun `摘要包含字号行距边距与目录页码开关`() {
        assertEquals(
            "字号 11 pt · 行距 1.45 · 边距 56 pt · 目录 关 · 页码 开",
            TypesetOptions().summary(),
        )
        assertEquals(
            "字号 12.5 pt · 行距 1.8 · 边距 72 pt · 目录 开 · 页码 关",
            TypesetOptions(
                fontSizePt = 12.5f,
                lineSpacing = 1.8f,
                marginPt = 72f,
                includeToc = true,
                pageNumbers = false,
            ).summary(),
        )
    }

    @Test
    fun `关闭页码时页脚高度变小`() {
        val on = TypesetOptions(pageNumbers = true).metrics()
        val off = TypesetOptions(pageNumbers = false).metrics()

        assertTrue(on.footerSpace > off.footerSpace)
        assertTrue(off.contentBottom > on.contentBottom)
    }

    @Test
    fun `codec 往返保持全部字段`() {
        val options = TypesetOptions(
            fontSizePt = 10.5f,
            lineSpacing = 1.1f,
            marginPt = 90f,
            includeToc = true,
            pageNumbers = false,
        )

        assertEquals(options, TypesetOptionsCodec.decode(TypesetOptionsCodec.encode(options)))
    }

    @Test
    fun `codec 对空值与损坏数据回退默认`() {
        assertEquals(TypesetOptions.DEFAULT, TypesetOptionsCodec.decode(null))
        assertEquals(TypesetOptions.DEFAULT, TypesetOptionsCodec.decode(""))
        assertEquals(TypesetOptions.DEFAULT, TypesetOptionsCodec.decode("{not json"))
        // 缺字段按默认值补齐，不因旧版本 sidecar 崩掉。
        assertEquals(
            TypesetOptions(fontSizePt = 12f),
            TypesetOptionsCodec.decode("""{"fontSizePt":12}"""),
        )
    }

    @Test
    fun `标签去掉多余小数位`() {
        assertEquals("12", TypesetOptions(fontSizePt = 12f).fontSizeLabel())
        assertEquals("12.5", TypesetOptions(fontSizePt = 12.5f).fontSizeLabel())
        assertEquals("1.45", TypesetOptions().lineSpacingLabel())
    }

    @Test
    fun `with 系列函数同时收敛越界值`() {
        val options = TypesetOptions()
            .withFontSize(20f)
            .withLineSpacing(0.5f)
            .withMargin(10f)
            .withToc(true)
            .withPageNumbers(false)

        assertEquals(TypesetOptions.MAX_FONT_SIZE, options.fontSizePt, 0.001f)
        assertEquals(TypesetOptions.MIN_LINE_SPACING, options.lineSpacing, 0.001f)
        assertEquals(TypesetOptions.MIN_MARGIN, options.marginPt, 0.001f)
        assertTrue(options.includeToc)
        assertFalse(options.pageNumbers)
    }
}

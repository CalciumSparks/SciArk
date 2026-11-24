package com.sciark.android.data

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.3 标注 DTO 与归一化几何的 JVM 单测。 */
class AnnotationsTest {

    @Test
    fun `标注 DTO 按契约 camelCase 解码，quads 与 points 均可省略`() {
        val raw = """
            {
              "id": "a1",
              "paperId": "p3",
              "page": 2,
              "kind": "highlight",
              "color": "#F2C14E",
              "opacity": 0.4,
              "rect": {"x": 0.1, "y": 0.2, "w": 0.3, "h": 0.04},
              "note": "重点句",
              "quote": "the quotation",
              "createdAt": "2026-11-24T10:00:00Z",
              "updatedAt": "2026-11-24T10:00:00Z"
            }
        """.trimIndent()

        val annotation = CoreContract.json.decodeFromString(PaperAnnotation.serializer(), raw)

        assertEquals("a1", annotation.id)
        assertEquals(2, annotation.page)
        assertEquals("highlight", annotation.kind)
        assertEquals(0.4, annotation.opacity, 1e-9)
        assertEquals(0.1, annotation.rect.x, 1e-9)
        assertTrue(annotation.quads.isEmpty())
        assertTrue(annotation.points.isEmpty())
        assertEquals(AnnotationGeometry.DEFAULT_STROKE, annotation.strokeWidth, 1e-9)
    }

    @Test
    fun `保存标注参数以 annotation 包裹，页面几何使用归一化字段`() {
        val params = SavePaperAnnotationParams(
            projectId = "proj",
            paperId = "paper-1",
            annotation = PaperAnnotation(
                id = "",
                paperId = "paper-1",
                page = 3,
                kind = AnnotationKind.INK,
                points = listOf(AnnotationPoint(0.2, 0.8), AnnotationPoint(0.6, 0.9)),
            ),
        )
        val encoded = CoreContract.json.encodeToString(SavePaperAnnotationParams.serializer(), params)
        assertTrue(encoded.contains("\"projectId\":\"proj\""))
        assertTrue(encoded.contains("\"annotation\""))
        assertTrue(encoded.contains("\"points\":[{\"x\":0.2,\"y\":0.8}"))
    }

    @Test
    fun `normalizeRect 支持任意拖拽方向并收敛到页面盒`() {
        val rect = AnnotationGeometry.normalizeRect(0.7, 0.9, 0.2, 0.1)

        assertEquals(0.2, rect.x, 1e-9)
        assertEquals(0.1, rect.y, 1e-9)
        assertEquals(0.5, rect.w, 1e-9)
        assertEquals(0.8, rect.h, 1e-9)

        val beyond = AnnotationGeometry.normalizeRect(-0.5, -1.0, 1.4, 2.0)
        assertEquals(0.0, beyond.x, 1e-9)
        assertEquals(0.0, beyond.y, 1e-9)
        assertEquals(1.0, beyond.w, 1e-9)
        assertEquals(1.0, beyond.h, 1e-9)
    }

    @Test
    fun `clampRect 保证宽度不越过右边界与下边界`() {
        val rect = AnnotationGeometry.clampRect(AnnotationRect(x = 0.8, y = 0.9, w = 0.5, h = 0.5))

        assertEquals(0.8, rect.x, 1e-9)
        assertEquals(0.2, rect.w, 0.0000001)
        assertEquals(0.1, rect.h, 0.0000001)
        assertTrue(AnnotationGeometry.area(rect) <= 0.02 + 1e-9)
        assertTrue(AnnotationGeometry.contains(rect, 0.9, 0.95))
        assertFalse(AnnotationGeometry.contains(rect, 0.1, 0.1))
    }

    @Test
    fun `clampPoints 过滤 NaN 并限制 4000 个点`() {
        val points = List(AnnotationGeometry.MAX_POINTS + 20) { index ->
            AnnotationPoint(x = index / 10.0, y = if (index == 3) Double.NaN else -0.2)
        }
        val clamped = AnnotationGeometry.clampPoints(points)

        assertEquals(AnnotationGeometry.MAX_POINTS, clamped.size)
        assertTrue(clamped.all { it.x in 0.0..1.0 && it.y in 0.0..1.0 })
        assertTrue(clamped.none { it.x.isNaN() || it.y.isNaN() })
    }

    @Test
    fun `sanitize 对非 ink 清空 points，quads 为空时回退 rect`() {
        val annotation = PaperAnnotation(
            id = "  a9 ",
            paperId = "",
            page = -3,
            kind = "HIGHLIGHT ",
            color = "not-a-color",
            opacity = 9.0,
            rect = AnnotationRect(0.1, 0.1, 0.2, 0.03),
            points = listOf(AnnotationPoint(0.5, 0.5), AnnotationPoint(0.6, 0.6)),
            strokeWidth = 99.0,
            note = "  备注  ",
        )

        val sanitized = AnnotationGeometry.sanitize(annotation, paperId = "paper-7")

        assertEquals("a9", sanitized.id)
        assertEquals("paper-7", sanitized.paperId)
        assertEquals(1, sanitized.page)
        assertEquals(AnnotationKind.HIGHLIGHT, sanitized.kind)
        assertEquals(AnnotationColors.DEFAULT, sanitized.color)
        assertEquals(AnnotationGeometry.MAX_OPACITY, sanitized.opacity, 1e-9)
        assertEquals(AnnotationGeometry.MAX_STROKE, sanitized.strokeWidth, 1e-9)
        assertEquals("备注", sanitized.note)
        assertTrue(sanitized.points.isEmpty())
        assertEquals(listOf(sanitized.rect), sanitized.quads)
    }

    @Test
    fun `颜色规范化与 ARGB 解析`() {
        assertEquals("#5b8def", AnnotationColors.normalize("#5B8DEF"))
        assertEquals(AnnotationColors.DEFAULT, AnnotationColors.normalize("blue"))
        assertEquals("朱砂", AnnotationColors.label("#e07a5f"))
        assertEquals(0xFFE07A5FL, AnnotationColors.argb("#e07a5f"))
        assertEquals("#e07a5f", AnnotationColors.cycle("#f2c14e"))
        assertEquals("#f2c14e", AnnotationColors.cycle("#8f6bb3"))
    }

    @Test
    fun `标注界面状态按页码分组并统计`() {
        val state = PdfAnnotationUiState(
            items = listOf(
                PaperAnnotation(id = "b", page = 2, rect = AnnotationRect(y = 0.6)),
                PaperAnnotation(id = "c", page = 1, rect = AnnotationRect(y = 0.4)),
                PaperAnnotation(id = "a", page = 1, rect = AnnotationRect(y = 0.1)),
            ),
        )

        assertEquals(3, state.total)
        assertEquals(2, state.countForPage(1))
        assertEquals(listOf(1, 2), state.grouped().map { it.first })
        assertEquals(listOf("a", "c"), state.grouped().first().second.map { it.id })
        assertEquals("b", state.grouped()[1].second.single().id)
        assertFalse(state.canUndo)
        assertEquals("待生成", com.sciark.android.typeset.NativeTypeset.badge(false, null, ""))
    }

    @Test
    fun `内核缺少方法时给出中文 unavailable 并注明复跑`() {
        assertTrue(CoreAvailability.isMissing("unknown_method"))
        assertTrue(CoreAvailability.isMissing("UNSUPPORTED_METHOD"))
        assertFalse(CoreAvailability.isMissing("CORE_NOT_FOUND"))

        val message = CoreAvailability.describe(
            "PDF 标注",
            CoreException("unknown_method", "unknown method: papers.annotations"),
        )
        assertTrue(message.contains("暂不可用"))
        assertTrue(message.contains("core 0.10.0"))
        assertTrue(message.contains("复跑"))

        val failure = CoreAvailability.describe(
            "PDF 标注",
            CoreException("CORE_NOT_FOUND", "unknown paper"),
        )
        assertTrue(failure.contains("失败"))
        assertTrue(failure.contains("CORE_NOT_FOUND"))
    }

    @Test
    fun `删除标注结果默认 deleted false 并携带最新列表`() {
        val result = CoreContract.json.decodeFromString(
            DeletePaperAnnotationResult.serializer(),
            """{"annotations":[]}""",
        )
        assertFalse(result.deleted)
        assertTrue(result.annotations.isEmpty())

        val params = DeletePaperAnnotationParams("p", "paper", "a1")
        val encoded = CoreContract.json.encodeToString(DeletePaperAnnotationParams.serializer(), params)
        assertEquals("""{"projectId":"p","paperId":"paper","id":"a1"}""", encoded)
    }
}

package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.4 标注编辑单测：命中、拖动、撤销栈与标注 PDF 导出参数。 */
class AnnotationsEditingTest {

    private fun rect(x: Double, y: Double, w: Double, h: Double) = AnnotationRect(x, y, w, h)

    private fun annotation(
        id: String = "",
        kind: String = AnnotationKind.HIGHLIGHT,
        rect: AnnotationRect = rect(0.2, 0.2, 0.2, 0.1),
        points: List<AnnotationPoint> = emptyList(),
        createdAt: String = "2026-01-01T00:00:00Z",
    ) = PaperAnnotation(
        id = id,
        paperId = "paper",
        page = 2,
        kind = kind,
        color = AnnotationColors.DEFAULT,
        rect = rect,
        quads = listOf(rect),
        points = points,
        note = "备注",
        quote = "原文",
        createdAt = createdAt,
        updatedAt = createdAt,
    )

    @Test
    fun `hit 命中矩形内部并接受小容差`() {
        val target = annotation()

        assertTrue(AnnotationGeometry.hit(target, 0.3, 0.25))
        assertTrue(AnnotationGeometry.hit(target, 0.2 + 0.005, 0.25))
        assertFalse(AnnotationGeometry.hit(target, 0.8, 0.8))
    }

    @Test
    fun `hit 对墨迹按折线距离判断`() {
        val ink = annotation(
            kind = AnnotationKind.INK,
            points = listOf(AnnotationPoint(0.1, 0.1), AnnotationPoint(0.9, 0.1)),
        )

        assertTrue(AnnotationGeometry.hit(ink, 0.5, 0.104))
        assertFalse(AnnotationGeometry.hit(ink, 0.5, 0.5))
    }

    @Test
    fun `translate 移动矩形并夹回页面内`() {
        val moved = AnnotationGeometry.translate(annotation(), 0.1, 0.05)
        assertEquals(0.3, moved.rect.x, 0.0001)
        assertEquals(0.25, moved.rect.y, 0.0001)
        assertEquals(0.2, moved.rect.w, 0.0001)
        assertEquals(0.3, moved.quads.single().x, 0.0001)

        val clamped = AnnotationGeometry.translate(annotation(), 5.0, 5.0)
        assertTrue(clamped.rect.x + clamped.rect.w <= 1.0 + 0.0001)
        assertTrue(clamped.rect.y + clamped.rect.h <= 1.0 + 0.0001)
    }

    @Test
    fun `translate 移动墨迹整体平移`() {
        val ink = annotation(
            kind = AnnotationKind.INK,
            points = listOf(AnnotationPoint(0.1, 0.2), AnnotationPoint(0.3, 0.2)),
        )
        val moved = AnnotationGeometry.translate(ink, 0.2, 0.1)

        assertEquals(0.3, moved.points[0].x, 0.0001)
        assertEquals(0.3, moved.points[0].y, 0.0001)
        assertEquals(0.5, moved.points[1].x, 0.0001)
        assertEquals(0.2, AnnotationGeometry.boundsOf(moved).w, 0.0001)
        assertEquals(0.3, AnnotationGeometry.boundsOf(moved).x, 0.0001)
    }

    @Test
    fun `新建标注的撤销是删除、重做是保存`() {
        val history = AnnotationHistory()
        val saved = annotation(id = "a1")
        history.recordSave(before = null, after = saved)

        assertTrue(history.canUndo)
        assertFalse(history.canRedo)
        assertEquals(1, history.undoDepth)

        val undo = history.undo()!!
        assertEquals(AnnotationHistory.KIND_DELETE, undo.kind)
        assertEquals("a1", undo.annotation.id)
        assertFalse(history.canUndo)
        assertTrue(history.canRedo)

        val redo = history.redo()!!
        assertEquals(AnnotationHistory.KIND_SAVE, redo.kind)
        assertEquals("a1", redo.annotation.id)
        assertTrue(history.canUndo)
        assertFalse(history.canRedo)
    }

    @Test
    fun `修改同 id 的撤销写回旧几何且保留 createdAt`() {
        val history = AnnotationHistory()
        val before = annotation(id = "a1", rect = rect(0.2, 0.2, 0.2, 0.1), createdAt = "t0")
        val after = before.copy(rect = rect(0.5, 0.5, 0.1, 0.1), updatedAt = "t1")
        history.recordSave(before = before, after = after)

        val undo = history.undo()!!
        assertEquals(AnnotationHistory.KIND_SAVE, undo.kind)
        assertEquals(0.2, undo.annotation.rect.x, 0.0001)
        assertEquals("t0", undo.annotation.createdAt)
        assertEquals("a1", undo.annotation.id)
    }

    @Test
    fun `删除的撤销是重新保存`() {
        val history = AnnotationHistory()
        history.recordRemove(annotation(id = "a7"))

        val undo = history.undo()!!
        assertEquals(AnnotationHistory.KIND_SAVE, undo.kind)
        assertEquals("a7", undo.annotation.id)
    }

    @Test
    fun `新的编辑会清空重做栈`() {
        val history = AnnotationHistory()
        history.recordSave(before = null, after = annotation(id = "a1"))
        history.undo()
        assertTrue(history.canRedo)

        history.recordSave(before = null, after = annotation(id = "a2"))
        assertFalse(history.canRedo)
        assertTrue(history.canUndo)
    }

    @Test
    fun `annotatedPdf 参数对页码去重排序并保留备注开关`() {
        val params = CoreContract.annotatedPdfParams(
            projectId = " proj ",
            paperId = " paper ",
            pages = listOf(3, 1, 3, 2),
            includeNotes = false,
        )

        assertEquals("proj", params["projectId"]!!.jsonPrimitive.content)
        assertEquals("paper", params["paperId"]!!.jsonPrimitive.content)
        assertEquals(
            listOf(1, 2, 3),
            (params["pages"] as JsonArray).map { it.jsonPrimitive.content.toInt() },
        )
        assertFalse(params["includeNotes"]!!.jsonPrimitive.content.toBoolean())
    }

    @Test
    fun `annotatedPdf 全部页时省略 pages 并默认包含备注`() {
        val params = CoreContract.annotatedPdfParams("proj", "paper")

        assertNull(params["pages"])
        assertTrue(params["includeNotes"]!!.jsonPrimitive.content.toBoolean())
    }

    @Test
    fun `annotatedPdf 空页码列表按全部页处理`() {
        val params = CoreContract.annotatedPdfParams("proj", "paper", pages = emptyList())
        assertNull(params["pages"])
    }

    @Test
    fun `导出模式解析当前页与自定义范围`() {
        assertEquals(
            listOf(1, 2, 3, 4, 5),
            AnnotationExport.resolve(AnnotationExport.MODE_ALL, "", 5, 2),
        )
        assertEquals(
            listOf(2),
            AnnotationExport.resolve(AnnotationExport.MODE_CURRENT, "", 5, 2),
        )
        assertEquals(
            listOf(1, 2, 3),
            AnnotationExport.resolve(AnnotationExport.MODE_CUSTOM, "1-3", 5, 2),
        )
        assertNull(AnnotationExport.resolve(AnnotationExport.MODE_CUSTOM, "9", 5, 2))
        assertNull(AnnotationExport.resolve(AnnotationExport.MODE_ALL, "", 0, 1))
    }

    @Test
    fun `parseRange 支持中文逗号与开区间`() {
        assertEquals(listOf(1, 2, 3, 4), AnnotationExport.parseRange("1-3，4", 5))
        assertEquals(listOf(2, 3, 4, 5), AnnotationExport.parseRange("2-", 5))
        assertEquals(listOf(3), AnnotationExport.parseRange("3", 5))
        assertNull(AnnotationExport.parseRange("0", 5))
        assertNull(AnnotationExport.parseRange("5-2", 5))
        assertNull(AnnotationExport.parseRange("6", 5))
        assertNull(AnnotationExport.parseRange("", 5))
    }

    @Test
    fun `compact 合并连续页并给出摘要`() {
        assertEquals("1-3,5", AnnotationExport.compact(listOf(1, 2, 3, 5)))
        assertEquals("2", AnnotationExport.compact(listOf(2)))

        val summary = AnnotationExport.summary(
            mode = AnnotationExport.MODE_CUSTOM,
            rangeText = "1-3,5",
            pageCount = 8,
            currentPage = 1,
            includeNotes = true,
        )
        assertTrue(summary.contains("第 1-3,5 页"))
        assertTrue(summary.contains("共 4 页"))
        assertTrue(summary.contains("含备注"))

        val invalid = AnnotationExport.summary(
            mode = AnnotationExport.MODE_CUSTOM,
            rangeText = "99",
            pageCount = 8,
            currentPage = 1,
            includeNotes = false,
        )
        assertTrue(invalid.contains("无效"))
        assertTrue(invalid.contains("仅几何图形"))
    }

    @Test
    fun `工具栏包含橡皮擦并归一化未知工具`() {
        assertTrue(AnnotationTools.all.contains(AnnotationTools.ERASE))
        assertEquals("橡皮擦", AnnotationTools.label(AnnotationTools.ERASE))
        assertTrue(AnnotationTools.isErase(AnnotationTools.ERASE.uppercase()))
        assertEquals(AnnotationKind.HIGHLIGHT, AnnotationTools.normalize("nope"))
    }
}

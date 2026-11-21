package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingHistoryTest {

    private fun version(id: String, label: String = "初稿") = DraftVersionSummary(
        id = id,
        draftId = "draft-1",
        label = label,
        title = "第一章",
        wordCount = 10,
        createdAt = "2026-02-03T04:05:06Z",
    )

    @Test
    fun `upsert puts new snapshot first and keeps ids unique`() {
        val existing = listOf(version("v-1"), version("v-2"))
        val updated = WritingHistory.upsertVersion(existing, version("v-2"))
        assertEquals(listOf("v-2", "v-1"), updated.map { it.id })
        assertEquals(2, updated.size)
    }

    @Test
    fun `upsert ignores blank ids and keeps previous list`() {
        val existing = listOf(version("v-1"))
        assertEquals(existing, WritingHistory.upsertVersion(existing, version(" ")))
        assertEquals(listOf("v-9", "v-1"), WritingHistory.upsertVersion(existing, version("v-9")).map { it.id })
    }

    @Test
    fun `blank labels fall back to unlabeled snapshot`() {
        assertEquals("未命名快照", WritingHistory.labelOrFallback(version("v-1", label = "  ")))
        assertEquals("结构调整", WritingHistory.labelOrFallback(version("v-1", label = "结构调整")))
    }

    @Test
    fun `snapshot requires a persisted draft and idle dialog`() {
        val editor = DraftEditorState(id = "draft-1", title = "第一章")
        assertTrue(WritingHistory.canSnapshot(editor, snapshotting = false, restoring = false))
        assertFalse(WritingHistory.canSnapshot(editor, snapshotting = true, restoring = false))
        assertFalse(WritingHistory.canSnapshot(editor, snapshotting = false, restoring = true))
        assertFalse(WritingHistory.canSnapshot(editor.copy(id = null), snapshotting = false, restoring = false))
        assertFalse(WritingHistory.canSnapshot(null, snapshotting = false, restoring = false))
    }
}

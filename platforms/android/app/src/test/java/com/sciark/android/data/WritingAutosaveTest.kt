package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WritingAutosaveTest {

    private fun editor(
        id: String? = "draft-1",
        dirty: Boolean = true,
        title: String = "未命名文稿",
    ) = DraftEditorState(id = id, title = title, dirty = dirty)

    @Test
    fun `can schedule only for dirty valid drafts outside save and restore`() {
        assertTrue(WritingAutosave.canSchedule(editor(), saving = false, restoring = false))
        assertFalse(WritingAutosave.canSchedule(null, saving = false, restoring = false))
        assertFalse(WritingAutosave.canSchedule(editor(dirty = false), saving = false, restoring = false))
        assertFalse(WritingAutosave.canSchedule(editor(), saving = true, restoring = false))
        assertFalse(WritingAutosave.canSchedule(editor(), saving = false, restoring = true))
        assertFalse(WritingAutosave.canSchedule(editor(title = "   "), saving = false, restoring = false))
    }

    @Test
    fun `debounce window is two seconds`() {
        assertEquals(2_000L, WritingAutosave.DEBOUNCE_MS)
    }

    @Test
    fun `status label prioritises error then saving then pending`() {
        val autosave = AutosaveUiState(error = "网络中断")
        assertEquals(
            "自动保存失败",
            WritingAutosave.statusLabel(editor(), saving = false, autosave = autosave, lastSavedAt = ""),
        )
        assertEquals(
            "保存中…",
            WritingAutosave.statusLabel(
                editor(),
                saving = true,
                autosave = AutosaveUiState(pending = true),
                lastSavedAt = "",
            ),
        )
        assertEquals(
            "待自动保存",
            WritingAutosave.statusLabel(
                editor(),
                saving = false,
                autosave = AutosaveUiState(pending = true),
                lastSavedAt = "",
            ),
        )
    }

    @Test
    fun `status label reflects unsaved saved and unsaved to kernel`() {
        assertEquals(
            "未打开草稿",
            WritingAutosave.statusLabel(null, saving = false, autosave = AutosaveUiState(), lastSavedAt = ""),
        )
        assertEquals(
            "未保存修改",
            WritingAutosave.statusLabel(editor(), saving = false, autosave = AutosaveUiState(), lastSavedAt = ""),
        )
        assertEquals(
            "未写入内核",
            WritingAutosave.statusLabel(
                editor(id = null, dirty = false),
                saving = false,
                autosave = AutosaveUiState(),
                lastSavedAt = "",
            ),
        )
        assertEquals(
            "已保存",
            WritingAutosave.statusLabel(
                editor(dirty = false),
                saving = false,
                autosave = AutosaveUiState(lastAutoSavedAt = "2026-02-03T04:05:06Z"),
                lastSavedAt = "",
            ),
        )
        assertEquals(
            "已保存",
            WritingAutosave.statusLabel(
                editor(dirty = false),
                saving = false,
                autosave = AutosaveUiState(),
                lastSavedAt = "2026-02-03T04:05:06Z",
            ),
        )
    }
}

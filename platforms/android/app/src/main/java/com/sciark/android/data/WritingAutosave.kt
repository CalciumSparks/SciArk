package com.sciark.android.data

/**
 * M3.2 自动保存状态。
 *
 * 移动端采用 2 秒防抖：最后一次编辑后等待 [WritingAutosave.DEBOUNCE_MS] 才写入内核。
 * 恢复历史版本期间必须暂停自动保存，否则会把旧内容重新写回当前草稿。
 */
data class AutosaveUiState(
    /** 已有待触发的防抖任务（用户还在输入）。 */
    val pending: Boolean = false,
    /** 最近一次自动保存成功的内核时间戳。 */
    val lastAutoSavedAt: String = "",
    val error: String? = null,
)

object WritingAutosave {
    const val DEBOUNCE_MS: Long = 2_000L

    /** 只有真实修改、非保存/恢复中、且标题有效时才排队自动保存。 */
    fun canSchedule(
        editor: DraftEditorState?,
        saving: Boolean,
        restoring: Boolean,
    ): Boolean = editor != null &&
        editor.dirty &&
        !saving &&
        !restoring &&
        editor.title.trim().isNotEmpty()

    /** 写作舱标题行显示的统一状态文案；优先级：错误 > 保存中 > 待保存 > 未保存 > 已保存。 */
    fun statusLabel(
        editor: DraftEditorState?,
        saving: Boolean,
        autosave: AutosaveUiState,
        lastSavedAt: String,
    ): String = when {
        autosave.error != null -> "自动保存失败"
        saving -> "保存中…"
        autosave.pending -> "待自动保存"
        editor == null -> "未打开草稿"
        editor.dirty -> "未保存修改"
        editor.id == null -> "未写入内核"
        autosave.lastAutoSavedAt.isNotBlank() || lastSavedAt.isNotBlank() -> "已保存"
        else -> "未保存修改"
    }
}

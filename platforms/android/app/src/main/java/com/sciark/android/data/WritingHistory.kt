package com.sciark.android.data

/**
 * M3.2 版本历史对话框状态。
 *
 * 恢复流程由客户端显式两步组成：先 `drafts.snapshot`（恢复前自动快照），
 * 再 `drafts.restore`。内核不会隐式创建快照，因此这里必须把第一步失败视为恢复失败。
 */
data class VersionsUiState(
    val open: Boolean = false,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
    val versions: List<DraftVersionSummary> = emptyList(),
    val label: String = "",
    val snapshotting: Boolean = false,
    val restoring: Boolean = false,
    val restoreError: String? = null,
)

object WritingHistory {
    const val PRE_RESTORE_LABEL: String = "恢复前自动快照"

    /** 新快照排在最前；同一 id 只保留一份（重试/刷新不会重复）。 */
    fun upsertVersion(
        versions: List<DraftVersionSummary>,
        version: DraftVersionSummary,
    ): List<DraftVersionSummary> {
        if (version.id.isBlank()) return versions
        return listOf(version) + versions.filterNot { it.id == version.id }
    }

    fun labelOrFallback(version: DraftVersionSummary): String =
        version.label.ifBlank { "未命名快照" }

    fun canSnapshot(editor: DraftEditorState?, snapshotting: Boolean, restoring: Boolean): Boolean =
        editor?.id != null && !snapshotting && !restoring
}

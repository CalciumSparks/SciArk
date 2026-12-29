package com.sciark.android.ui.companion

import com.sciark.android.data.ArchiveKindRules
import com.sciark.android.data.EvidenceDiffExplanation
import com.sciark.android.data.EvidenceSummaryDto
import com.sciark.android.data.ExplainEntryDto
import com.sciark.android.data.GlossaryTermDto
import com.sciark.android.data.MaterialCapabilities
import com.sciark.android.data.MaterialDiffResult
import com.sciark.android.data.MaterialDto
import com.sciark.android.data.MaterialSnapshotMeta
import com.sciark.android.data.NoteDto
import com.sciark.android.data.NoteFolderSummary

/**
 * 0.25 reading archive UI state: materials + snapshots/diff, notes/folders/editor/link editor,
 * glossary, explain history and evidence summary/diff dialogs. All fields are value data
 * classes so pure helpers can be unit-tested without Android.
 */
data class ReadingArchiveState(
    // ── 材料与快照 ──────────────────────────────────────────────────────────────
    val materials: List<MaterialDto> = emptyList(),
    val materialsLoading: Boolean = false,
    val materialsLoaded: Boolean = false,
    val materialsError: String? = null,
    val materialsNotice: String? = null,
    val materialsCapabilities: MaterialCapabilities? = null,
    val importingMaterial: Boolean = false,
    val materialImportError: String? = null,
    val materialPreview: MaterialPreviewState? = null,
    val materialDiffState: MaterialDiffUiState? = null,
    val materialSnapshotingId: String? = null,
    val deletingMaterialId: String? = null,
    // ── 笔记 / 截图 / 归档 ──────────────────────────────────────────────────────
    val notes: List<NoteDto> = emptyList(),
    val notesLoading: Boolean = false,
    val notesLoaded: Boolean = false,
    val notesError: String? = null,
    val notesNotice: String? = null,
    val noteFolders: List<NoteFolderSummary> = emptyList(),
    val noteFoldersTotal: Int = 0,
    val noteFilterKind: String = "",
    val noteFilterFolder: String? = null,
    val noteQuery: String = "",
    val noteEditor: NoteEditorState? = null,
    val noteLinkEditor: NoteLinkEditorState? = null,
    val noteBusyId: String? = null,
    val noteDeletingId: String? = null,
    // ── 术语表 ──────────────────────────────────────────────────────────────────
    val terms: List<GlossaryTermDto> = emptyList(),
    val glossaryLoading: Boolean = false,
    val glossaryLoaded: Boolean = false,
    val glossaryError: String? = null,
    val glossaryNotice: String? = null,
    val glossaryQuery: String = "",
    val glossaryEditor: GlossaryEditorState? = null,
    val glossaryBusy: Boolean = false,
    val glossaryDeletingId: String? = null,
    // ── 精讲历史 ────────────────────────────────────────────────────────────────
    val explainHistory: List<ExplainEntryDto> = emptyList(),
    val explainHistoryLoading: Boolean = false,
    val explainHistoryLoaded: Boolean = false,
    val explainHistoryError: String? = null,
    val explainHistoryNotice: String? = null,
    val explainDetail: ExplainEntryDto? = null,
    // ── 证据卡扩展 ──────────────────────────────────────────────────────────────
    val evidenceSummary: EvidenceSummaryDto? = null,
    val evidenceSummaryError: String? = null,
    val evidenceRevalidatingAll: Boolean = false,
    val evidenceDiff: EvidenceDiffUiState? = null,
)

data class MaterialPreviewState(
    val materialId: String,
    val title: String,
    val text: String = "",
    val loading: Boolean = true,
    val error: String? = null,
)

data class MaterialDiffUiState(
    val materialId: String,
    val materialTitle: String = "",
    val snapshots: List<MaterialSnapshotMeta> = emptyList(),
    val fromId: String? = null,
    val toId: String? = null,
    val diff: MaterialDiffResult? = null,
    val loading: Boolean = false,
    val error: String? = null,
)

data class NoteEditorState(
    /** null 表示新建；非空为编辑既有笔记。 */
    val id: String? = null,
    /** note | screenshot | archive */
    val kind: String = "note",
    val title: String = "",
    val body: String = "",
    val folder: String = "",
    val tagsDraft: String = "",
    /** 附件缓存绝对路径（SAF 复制到应用缓存后填入）；编辑时不改附件。 */
    val sourcePath: String? = null,
    val fileName: String? = null,
    val mime: String? = null,
    /** 新建归档/截图时可关联的证据卡或文献。 */
    val evidenceCardId: String? = null,
    val paperId: String? = null,
    val saving: Boolean = false,
    val error: String? = null,
) {
    val editing: Boolean get() = !id.isNullOrBlank()
}

data class NoteLinkEditorState(
    val noteId: String,
    val noteTitle: String,
    val targetType: String = "evidence",
    /** UI 提供的候选目标（按 targetType 分组：证据卡、材料、文献）；VM 只提交选中的 targetId。 */
    val candidatesByType: Map<String, List<NoteLinkCandidate>> = emptyMap(),
    val selectedTargetId: String = "",
    val saving: Boolean = false,
    val error: String? = null,
) {
    val candidates: List<NoteLinkCandidate>
        get() = candidatesByType[targetType].orEmpty()
}

data class NoteLinkCandidate(
    val id: String,
    val label: String,
)

data class GlossaryEditorState(
    val term: String = "",
    val definition: String = "",
    val aliasesDraft: String = "",
    val saving: Boolean = false,
    val error: String? = null,
)

data class EvidenceDiffUiState(
    val cardId: String,
    val loading: Boolean = true,
    val error: String? = null,
    val cardQuote: String = "",
    val explanation: EvidenceDiffExplanation? = null,
)

/** Pure validation/derivation rules for the reading archive UI, testable on the JVM. */
object ReadingArchiveRules {
    const val MAX_NOTE_TITLE_CHARS: Int = 200
    const val MAX_NOTE_BODY_CHARS: Int = 8000
    const val MAX_FOLDER_CHARS: Int = 80
    const val MAX_TERM_CHARS: Int = 120
    const val MAX_DEFINITION_CHARS: Int = 4000
    const val MAX_NOTE_QUERY_CHARS: Int = 200

    /** Validate note editor draft before dispatching create/update. Returns null when valid. */
    fun validateNoteDraft(editor: NoteEditorState): String? {
        val title = editor.title.trim()
        if (title.isEmpty()) return "标题不能为空"
        if (title.length > MAX_NOTE_TITLE_CHARS) return "标题不能超过 $MAX_NOTE_TITLE_CHARS 个字符"
        if (editor.body.trim().length > MAX_NOTE_BODY_CHARS) return "正文不能超过 $MAX_NOTE_BODY_CHARS 个字符"
        if (editor.folder.trim().length > MAX_FOLDER_CHARS) return "文件夹名称不能超过 $MAX_FOLDER_CHARS 个字符"
        if (!editor.editing) {
            if (editor.kind !in ArchiveKindRules.noteKinds) return "资料类型必须是笔记、截图或归档"
            if (editor.kind != "note" && editor.sourcePath.isNullOrBlank()) {
                return if (editor.kind == "archive") "归档资料需要先选择附件" else "截图需要先选择图片附件"
            }
        }
        return null
    }

    fun validateGlossaryDraft(editor: GlossaryEditorState): String? {
        val term = editor.term.trim()
        if (term.isEmpty()) return "术语不能为空"
        if (term.length > MAX_TERM_CHARS) return "术语不能超过 $MAX_TERM_CHARS 个字符"
        val definition = editor.definition.trim()
        if (definition.isEmpty()) return "释义不能为空"
        if (definition.length > MAX_DEFINITION_CHARS) return "释义不能超过 $MAX_DEFINITION_CHARS 个字符"
        return null
    }

    /** Validate and narrow a note query; blank means no query filter. */
    fun normalizeNoteQuery(raw: String): String? =
        raw.trim().take(MAX_NOTE_QUERY_CHARS).ifEmpty { null }

    /** Handle a missing RPC on an older core honestly. */
    fun unsupportedMessage(failure: Throwable): String? {
        val code = (failure as? com.sciark.android.data.CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" ->
                "当前内核版本不支持资料库（需要 0.25.0 的原生内核）；请更新内核后重试。"
            else -> null
        }
    }

    /** Pick the default snapshot pair for materials.diff: newest as `to`, previous as `from`. */
    fun defaultSnapshotPair(snapshots: List<MaterialSnapshotMeta>): Pair<String?, String?> {
        val ordered = snapshots.sortedByDescending { it.capturedAt }
        val to = ordered.firstOrNull()?.id
        val from = ordered.getOrNull(1)?.id
        return from to to
    }

    /**
     * Locate the passage to highlight when jumping back from an explain entry.
     * Returns the highlight passageId and an honest note when it could not be confirmed.
     */
    fun highlightForEntry(entry: ExplainEntryDto, hits: List<com.sciark.android.data.SearchHit>): Pair<String?, String?> {
        val sentence = entry.sentence.trim()
        val target = entry.passageId.trim()
        if (target.isNotEmpty() && hits.any { it.passageId == target }) {
            return target to "已定位精讲原句所在段落；原句：${sentence.take(80)}"
        }
        val byText = if (sentence.isNotEmpty()) {
            hits.firstOrNull { it.text.contains(sentence) }
                ?: hits.firstOrNull { hit -> sentence.length >= 8 && hit.text.contains(sentence.take(40)) }
        } else {
            null
        }
        if (byText != null) {
            return byText.passageId to "已按原句文本定位到相近段落；原句：${sentence.take(80)}"
        }
        return null to "原句未在当前段落检索中命中（可能来源已变化）；原句：${sentence.take(80)}"
    }
}

package com.sciark.android.ui.companion

import com.sciark.android.data.BilingualCompareResult
import com.sciark.android.data.BilingualComparison
import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorDiffPreviewResult
import com.sciark.android.data.LongformAuditResult
import com.sciark.android.data.LongformDigest
import com.sciark.android.data.ReferenceCheckResult

/**
 * 0.27 writing extras UI state: writing diagnostics, diff preview / partial accept / revert,
 * longform audit + digest checkpoints, bilingual comparison and reference lookup.
 * Value data class so pure helpers can be unit-tested without Android.
 */
data class WritingUiState(
    // ── 写作诊断 ────────────────────────────────────────────────────────────────
    val diagnostics: EditorDiagnosticsResult? = null,
    val diagnosticsLoading: Boolean = false,
    val diagnosticsError: String? = null,
    val diagnosticsNotice: String? = null,
    val diagnosticsSectionKey: String = "",
    // ── 差异预览 / 部分采纳 ─────────────────────────────────────────────────────
    val diff: SuggestionDiffUiState? = null,
    /** 建议 id → 差异摘要（内联 +N −M 保真通过/未通过），best-effort 加载。 */
    val diffSummaries: Map<String, SuggestionDiffSummary> = emptyMap(),
    val revertBusyId: String? = null,
    // ── 长文蓝图与章节审计 ──────────────────────────────────────────────────────
    val longform: LongformAuditResult? = null,
    val longformLoading: Boolean = false,
    val longformError: String? = null,
    val longformNotice: String? = null,
    val longformDigests: List<LongformDigest> = emptyList(),
    val digestsLoading: Boolean = false,
    val digestEditor: DigestEditorState? = null,
    val chapterBusyId: String? = null,
    val longformBuilding: Boolean = false,
    // ── 双语写作 ────────────────────────────────────────────────────────────────
    val bilingual: BilingualCompareResult? = null,
    val bilingualLoading: Boolean = false,
    val bilingualError: String? = null,
    val bilingualNotice: String? = null,
    val bilingualLangDraft: String = "en",
    val bilingualEditor: BilingualEditorState? = null,
    val bilingualBusy: Boolean = false,
    val bilingualDeletingId: String? = null,
    // ── 参考文献线索核查（联网） ────────────────────────────────────────────────
    val reference: ReferenceCheckResult? = null,
    val referenceBusy: Boolean = false,
    val referenceError: String? = null,
    val referenceNotice: String? = null,
    val referenceQueryDraft: String = "",
)

/** 单条建议差异的内联摘要。 */
data class SuggestionDiffSummary(
    val insertedChars: Int = 0,
    val deletedChars: Int = 0,
    val guardOk: Boolean = true,
)

/** 当前打开的差异预览/部分采纳对话框状态。 */
data class SuggestionDiffUiState(
    val suggestionId: String = "",
    val suggestionTitle: String = "",
    val loading: Boolean = false,
    val error: String? = null,
    val result: EditorDiffPreviewResult? = null,
    val selectedHunks: Set<Int> = emptySet(),
    val applying: Boolean = false,
    val applyError: String? = null,
    val applyNotice: String? = null,
)

/** 章节摘要检查点编辑状态。 */
data class DigestEditorState(
    val chapterId: String = "",
    val chapterTitle: String = "",
    val summary: String = "",
    val citationsDraft: String = "",
    val wordsDraft: String = "",
    val markDone: Boolean = false,
    val saving: Boolean = false,
    val error: String? = null,
)

/** 双语译文编辑状态；[existingPairId] 非空表示该段已有已保存译文。 */
data class BilingualEditorState(
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val blockIndex: Int = 0,
    val lang: String = "",
    val sourceText: String = "",
    val draftText: String = "",
    val saving: Boolean = false,
    val error: String? = null,
    val existingPairId: String? = null,
)

/** Pure validation helpers for the 0.27 writing extras, testable on the JVM. */
object WritingRules {
    const val DIFF_EMPTY_SELECTION_ERROR: String = "请至少选择一处改动"
    const val CONFLICT_REVERT_MESSAGE: String =
        "无法撤回：段落在此之后已被修改，请手工核对或从修订历史恢复。"
    const val CONFLICT_APPLY_MESSAGE: String = "段落在此之后已被修改，请重新读取或从修订历史恢复。"
    const val TRANSLATION_EMPTY_ERROR: String = "译文不能为空"
    const val DIGEST_SUMMARY_EMPTY_ERROR: String = "摘要不能为空"
    const val DIGEST_SUMMARY_TOO_LONG_ERROR: String = "摘要不能超过 2000 字"
    const val DIGEST_INTEGER_ERROR: String = "引用数与字数必须是非负整数"
    const val REFERENCE_QUERY_LENGTH_ERROR: String = "检索词、DOI 或标题需为 2–500 个字符"
    const val BILINGUAL_LANG_ERROR: String = "目标语言代码不能超过 16 个字符"
    const val DIGEST_MAX_SUMMARY_CHARS: Int = 2000
    const val TRANSLATION_MAX_CHARS: Int = 20000
    const val REFERENCE_QUERY_MIN_CHARS: Int = 2
    const val REFERENCE_QUERY_MAX_CHARS: Int = 500

    /** Validate the longform digest summary; returns an error message or null. */
    fun validateDigestSummary(raw: String): String? {
        val text = raw.trim()
        if (text.isEmpty()) return DIGEST_SUMMARY_EMPTY_ERROR
        if (text.length > DIGEST_MAX_SUMMARY_CHARS) return DIGEST_SUMMARY_TOO_LONG_ERROR
        return null
    }

    /** Parse an optional non-negative integer text field; blank → null, invalid → error. */
    fun parseOptionalCount(raw: String): Pair<Int?, String?> {
        val text = raw.trim()
        if (text.isEmpty()) return null to null
        val value = text.toIntOrNull()
        if (value == null || value < 0) return null to DIGEST_INTEGER_ERROR
        return value to null
    }

    /** Validate the bilingual translation draft; returns an error message or null. */
    fun validateTranslation(raw: String): String? =
        if (raw.trim().isEmpty()) TRANSLATION_EMPTY_ERROR else null

    /** Normalize the optional target language filter; blank means no filter (null). */
    fun normalizeLang(raw: String): String? = raw.trim().ifEmpty { null }

    /** Validate a typed target language code; returns an error message or null. */
    fun validateLang(raw: String): String? {
        val lang = raw.trim()
        if (lang.length > 16) return BILINGUAL_LANG_ERROR
        if (lang.any { it.isWhitespace() }) return BILINGUAL_LANG_ERROR
        return null
    }

    /** Validate the reference lookup query; returns an error message or null. */
    fun validateReferenceQuery(raw: String): String? {
        val text = raw.trim()
        if (text.length < REFERENCE_QUERY_MIN_CHARS || text.length > REFERENCE_QUERY_MAX_CHARS) {
            return REFERENCE_QUERY_LENGTH_ERROR
        }
        return null
    }

    /** Sorted changed hunk indices selected by the user (only changed hunks are applicable). */
    fun selectedChangedIndices(
        result: EditorDiffPreviewResult?,
        selected: Set<Int>,
    ): List<Int> {
        val hunks = result?.hunks.orEmpty()
        return hunks.filter { com.sciark.android.data.WritingLabels.isChangedHunk(it) && it.index in selected }
            .map { it.index }
            .sorted()
    }

    /** Apply gating: returns an error message when the diff cannot be applied, else null. */
    fun applyGateError(result: EditorDiffPreviewResult?, selectedChanged: List<Int>): String? {
        if (result == null) return DIFF_EMPTY_SELECTION_ERROR
        if (selectedChanged.isEmpty()) return DIFF_EMPTY_SELECTION_ERROR
        if (com.sciark.android.data.WritingLabels.diffGuardBlocksApply(result.guard)) {
            return "保真校验未通过，无法采纳；请修改建议或手工编辑。"
        }
        return null
    }

    /** Title for the diff dialog: suggestion title or a stable fallback. */
    fun suggestionDiffTitle(sectionKey: String, blockIndex: Int): String {
        val section = sectionKey.trim().ifEmpty { "未知章节" }
        return "section $section / block ${blockIndex.coerceAtLeast(0) + 1}"
    }

    /** Find the comparison whose section/block matches a chapter's linked section key. */
    fun locateComparison(
        comparisons: List<BilingualComparison>,
        sectionKey: String,
    ): BilingualComparison? {
        val key = sectionKey.trim()
        if (key.isEmpty()) return null
        return comparisons.firstOrNull { it.sectionKey.trim() == key }
    }
}

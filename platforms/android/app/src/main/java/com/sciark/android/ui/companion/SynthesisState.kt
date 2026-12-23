package com.sciark.android.ui.companion

import com.sciark.android.data.RecomputeResultDto
import com.sciark.android.data.ResearchMapDiffDto
import com.sciark.android.data.ResearchMapDto
import com.sciark.android.data.ResearchMapMeta
import com.sciark.android.data.ResearchMapSnapshot
import com.sciark.android.data.SynthesisGraphDto
import com.sciark.android.data.SynthesisMatrixDto

/**
 * 0.26 synthesis workbench UI state: evidence matrix + conflicts, graph detail,
 * deterministic recompute and research-map preview / snapshots / diff.
 * Value data class so pure helpers can be unit-tested without Android.
 */
data class SynthesisUiState(
    // ── 证据矩阵与冲突提示 ──────────────────────────────────────────────────────
    val matrix: SynthesisMatrixDto? = null,
    val matrixLoading: Boolean = false,
    val matrixError: String? = null,
    val matrixNotice: String? = null,
    // ── 证据图谱 ────────────────────────────────────────────────────────────────
    val graph: SynthesisGraphDto? = null,
    val graphLoading: Boolean = false,
    val graphError: String? = null,
    val graphExpanded: Boolean = false,
    // ── 确定性重算 ──────────────────────────────────────────────────────────────
    val recompute: RecomputeResultDto? = null,
    val recomputeLoading: Boolean = false,
    val recomputeError: String? = null,
    val recomputeSectionDraft: String = "",
    val recomputeBlockDraft: String = "",
    val recomputeNotice: String? = null,
    // ── 研究工作台：研究地图预览 ────────────────────────────────────────────────
    val mapPreview: ResearchMapDto? = null,
    val mapLoading: Boolean = false,
    val mapError: String? = null,
    val mapNotice: String? = null,
    val mapLabelDraft: String = "",
    val mapSaving: Boolean = false,
    val mapSaveError: String? = null,
    // ── 研究地图快照列表 / 详情 / 差异 ──────────────────────────────────────────
    val maps: List<ResearchMapMeta> = emptyList(),
    val mapsLoading: Boolean = false,
    val mapsError: String? = null,
    val mapsLoaded: Boolean = false,
    /** 正在查看/加载的快照 id（对话框打开与删除失效判断用）。 */
    val mapDetailId: String? = null,
    val mapDetail: ResearchMapSnapshot? = null,
    val mapDetailLoading: Boolean = false,
    val mapDetailError: String? = null,
    val mapDiffFrom: String? = null,
    val mapDiffTo: String? = null,
    val mapDiff: ResearchMapDiffDto? = null,
    val mapDiffLoading: Boolean = false,
    val mapDiffError: String? = null,
    val mapDiffNotice: String? = null,
    val mapDeletingId: String? = null,
)

/** Pure validation helpers for the synthesis workbench, testable on the JVM. */
object SynthesisRules {
    const val RECOMPUTE_BLOCK_ERROR: String = "段落序号必须是非负整数"
    const val MAP_DIFF_SAME_SELECTION_ERROR: String = "请选择两个不同的快照进行比较"

    /** Parse the optional paragraph-index filter; null when blank, error message when invalid. */
    fun parseBlockIndex(raw: String): Pair<Int?, String?> {
        val text = raw.trim()
        if (text.isEmpty()) return null to null
        val value = text.toIntOrNull()
        if (value == null || value < 0) return null to RECOMPUTE_BLOCK_ERROR
        return value to null
    }

    /** Normalize the optional section-key filter; blank means no filter. */
    fun normalizeSectionFilter(raw: String): String? = raw.trim().ifEmpty { null }

    /** Diff selection must name two snapshots; the core decides whether their content matches. */
    fun validateDiffSelection(fromId: String?, toId: String?): String? {
        if (fromId.isNullOrBlank() || toId.isNullOrBlank()) return MAP_DIFF_SAME_SELECTION_ERROR
        return null
    }
}

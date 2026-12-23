package com.sciark.android.ui.companion

import com.sciark.android.data.ColorCheckResult
import com.sciark.android.data.FigureRecord
import com.sciark.android.data.IntegrityReportDto
import com.sciark.android.data.PdfPreflightResult
import com.sciark.android.data.ReviewReportMeta
import com.sciark.android.data.ReviewReportSnapshot
import com.sciark.android.data.StatcheckRunResult

/**
 * 0.28 review audit UI state: review report export + saved history, statcheck recompute,
 * integrity report, figure provenance + colour contrast and local PDF preflight.
 * Value data class so pure helpers can be unit-tested without Android.
 */
data class ReviewAuditUiState(
    // ── 复核报告导出与历史 ──────────────────────────────────────────────────────
    val reportExporting: Boolean = false,
    val reportExportError: String? = null,
    val reportExportNotice: String? = null,
    val reportExportDialog: ReviewReportDialogState? = null,
    val reviewReportLabelDraft: String = "",
    val savedReports: List<ReviewReportMeta> = emptyList(),
    val savedReportsLoading: Boolean = false,
    val savedReportsError: String? = null,
    val savedReportsLoaded: Boolean = false,
    val reportViewer: ReportViewerState? = null,
    val reportDeletingId: String? = null,
    // ── 统计一致性重算（本地） ──────────────────────────────────────────────────
    val statResult: StatcheckRunResult? = null,
    val statLoading: Boolean = false,
    val statError: String? = null,
    val statNotice: String? = null,
    val statSectionDraft: String = "",
    val statBlockDraft: String = "",
    // ── 完整性报告 ──────────────────────────────────────────────────────────────
    val integrity: IntegrityReportDto? = null,
    val integrityLoading: Boolean = false,
    val integrityError: String? = null,
    val integrityNotice: String? = null,
    // ── 配色无障碍检查 ──────────────────────────────────────────────────────────
    val colorCheck: ColorCheckResult? = null,
    val colorCheckLoading: Boolean = false,
    val colorCheckError: String? = null,
    val colorDraft: String = "",
    val colorBackgroundDraft: String = "",
    val colorNotice: String? = null,
    // ── 图表溯源 ────────────────────────────────────────────────────────────────
    val figures: List<FigureRecord> = emptyList(),
    val figuresLoading: Boolean = false,
    val figuresError: String? = null,
    val figuresNotice: String? = null,
    val figuresLoaded: Boolean = false,
    val figureDeletingId: String? = null,
    val figureKeyDraft: String = "",
    val figureTitleDraft: String = "",
    val figureKindDraft: String = "figure",
    val figureSourceDraft: String = "",
    val figureEvidenceDraft: String = "",
    val figureMaterialDraft: String = "",
    val figureColorsDraft: String = "",
    val figureNotesDraft: String = "",
    val figureSaving: Boolean = false,
    val figureSaveError: String? = null,
    // ── PDF 本地预检 ────────────────────────────────────────────────────────────
    val preflightPaperId: String? = null,
    val preflightLoading: Boolean = false,
    val preflightError: String? = null,
    val preflightResult: PdfPreflightResult? = null,
    val preflightNotice: String? = null,
)

/** 导出后展示的报告对话框：元数据（save=false 时 id 为空）+ 渲染正文。 */
data class ReviewReportDialogState(
    val title: String,
    val meta: ReviewReportMeta? = null,
    val content: String = "",
    val format: String = "json",
    val saved: Boolean = false,
    val copyLabel: String = "复制全文",
)

/** 历史快照查看器：元数据 + 美化的 payload JSON。 */
data class ReportViewerState(
    val id: String = "",
    val meta: ReviewReportMeta? = null,
    val payloadPretty: String = "",
    val loading: Boolean = false,
    val error: String? = null,
)

/** Pure validation helpers for the 0.28 review audit UI, testable on the JVM. */
object ReviewAuditRules {
    const val COLOR_EMPTY_ERROR: String = "请输入至少一个 #rrggbb 十六进制颜色"
    const val FIGURE_KEY_EMPTY_ERROR: String = "图表键不能为空"
    const val PREFLIGHT_NO_PDF_ERROR: String = "该文献没有可读取的本地 PDF 附件。"
    const val INVALID_BLOCK_INDEX_MESSAGE: String = "段落序号必须是非负整数"
    const val REPORT_DISPLAY_LIMIT: Int = 30_000
    const val COLOR_PLACEHOLDER: String = "#1f6f5c, #d97706, #cccccc"
    const val BACKGROUND_PLACEHOLDER: String = "#ffffff"

    /** 根据复核草稿 id 决定报告/重算/完整性请求使用的 draftId（空白返回 null）。 */
    fun draftIdForAudit(reviewDraftId: String?, documentId: String?): String? {
        val review = reviewDraftId?.trim().orEmpty()
        if (review.isNotEmpty()) return review
        return documentId?.trim()?.ifEmpty { null }
    }

    /** 截断超长报告正文用于界面展示；完整正文仍可复制。 */
    fun displayReportContent(content: String): String {
        if (content.length <= REPORT_DISPLAY_LIMIT) return content
        return content.take(REPORT_DISPLAY_LIMIT) +
            "\n\n…（正文共 ${content.length} 字符，界面仅展示前 $REPORT_DISPLAY_LIMIT 字符；复制可获取完整内容。）"
    }

    fun isTruncatedReportContent(content: String): Boolean = content.length > REPORT_DISPLAY_LIMIT

    /** 校验配色输入；返回错误文案或 null。 */
    fun validateColorDraft(raw: String): String? =
        if (com.sciark.android.data.AuditParsing.parseColorTokens(raw).isEmpty()) COLOR_EMPTY_ERROR else null

    /** 校验图表键；返回错误文案或 null。 */
    fun validateFigureKey(raw: String): String? =
        if (raw.trim().isEmpty()) FIGURE_KEY_EMPTY_ERROR else null

    /** 归一图表类型草稿，未知值回退到 figure。 */
    fun normalizeFigureKind(raw: String): String =
        raw.trim().lowercase().takeIf { it in com.sciark.android.data.AuditLabels.figureKinds } ?: "figure"
}

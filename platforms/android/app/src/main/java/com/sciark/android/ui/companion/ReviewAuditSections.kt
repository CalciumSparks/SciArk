package com.sciark.android.ui.companion

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.AuditLabels
import com.sciark.android.data.ColorCheckResult
import com.sciark.android.data.ColorContrastDto
import com.sciark.android.data.ColorContrastEntry
import com.sciark.android.data.ColorPairwise
import com.sciark.android.data.FigureRecord
import com.sciark.android.data.IntegrityItemDto
import com.sciark.android.data.IntegrityReportDto
import com.sciark.android.data.IntegritySectionDto
import com.sciark.android.data.PdfPreflightResult
import com.sciark.android.data.ReviewReportMeta
import com.sciark.android.data.StatcheckItemDto
import com.sciark.android.data.StatcheckRunResult
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.OutlineRule
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.Gold
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.MossSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.SurfaceAlt

/** Callbacks for the 0.28 review audit sections, supplied by CompanionRoute. */
data class AuditCallbacks(
    // 复核报告导出与历史
    val onReloadReports: () -> Unit,
    val onReportLabelChange: (String) -> Unit,
    val onExportReviewReport: (String) -> Unit,
    val onCloseReportDialog: () -> Unit,
    val onOpenSavedReport: (String) -> Unit,
    val onCloseReportViewer: () -> Unit,
    val onDeleteSavedReport: (String) -> Unit,
    // 统计一致性重算
    val onStatSectionChange: (String) -> Unit,
    val onStatBlockChange: (String) -> Unit,
    val onRunStatcheck: () -> Unit,
    // 完整性报告
    val onReloadIntegrity: () -> Unit,
    // 配色无障碍
    val onColorDraftChange: (String) -> Unit,
    val onColorBackgroundChange: (String) -> Unit,
    val onRunColorCheck: () -> Unit,
    // 图表溯源
    val onReloadFigures: () -> Unit,
    val onFigureKeyChange: (String) -> Unit,
    val onFigureTitleChange: (String) -> Unit,
    val onFigureKindChange: (String) -> Unit,
    val onFigureSourceChange: (String) -> Unit,
    val onFigureEvidenceChange: (String) -> Unit,
    val onFigureMaterialChange: (String) -> Unit,
    val onFigureColorsChange: (String) -> Unit,
    val onFigureNotesChange: (String) -> Unit,
    val onSaveFigure: () -> Unit,
    val onDeleteFigure: (String) -> Unit,
    // PDF 本地预检
    val onPreflightPaperChange: (String?) -> Unit,
    val onRunPreflight: (String) -> Unit,
    val onClearPreflight: () -> Unit,
)

private fun copyToClipboard(context: android.content.Context, clipboard: androidx.compose.ui.platform.ClipboardManager, text: String, toast: String) {
    clipboard.setText(AnnotatedString(text))
    Toast.makeText(context, toast, Toast.LENGTH_SHORT).show()
}

// ── 1) 复核报告与历史 ────────────────────────────────────────────────────────────

@Composable
fun ReviewReportSection(
    reviewDraftTitle: String?,
    canExport: Boolean,
    audit: ReviewAuditUiState,
    callbacks: AuditCallbacks,
) {
    var pendingDelete by remember { mutableStateOf<ReviewReportMeta?>(null) }
    SectionCard {
        Text("复核报告与历史", style = MaterialTheme.typography.titleMedium, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "把当前复核结果与人工处置导出为 JSON / HTML / Markdown，并保存在本机历史中；不调用模型、不上传正文。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        if (reviewDraftTitle != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                "当前文稿「${reviewDraftTitle.ifBlank { "未命名文稿" }}」",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = audit.reviewReportLabelDraft,
            onValueChange = callbacks.onReportLabelChange,
            label = { Text("报告标签（可选）") },
            singleLine = true,
            enabled = !audit.reportExporting,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        if (!canExport) {
            TintedNote("先运行复核后再导出报告。", GoldSoft, InkSoft)
        } else {
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = { callbacks.onExportReviewReport("json") },
                    enabled = !audit.reportExporting,
                ) { Text("导出 JSON 报告", color = Pine) }
                OutlinedButton(
                    onClick = { callbacks.onExportReviewReport("html") },
                    enabled = !audit.reportExporting,
                ) { Text("导出 HTML 审计报告", color = Pine) }
                OutlinedButton(
                    onClick = { callbacks.onExportReviewReport("markdown") },
                    enabled = !audit.reportExporting,
                ) { Text("导出 Markdown 报告", color = Pine) }
            }
            if (audit.reportExporting) {
                Spacer(Modifier.height(6.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(
                        modifier = Modifier.width(16.dp).height(16.dp),
                        strokeWidth = 2.dp,
                        color = Primary,
                    )
                    Spacer(Modifier.width(8.dp))
                    Text("正在生成复核报告…", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
            }
        }
        if (audit.reportExportError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.reportExportError.orEmpty(), title = "复核报告导出不可用")
        }
        if (audit.reportExportNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(audit.reportExportNotice.orEmpty(), MossSoft, Moss)
        }
        Spacer(Modifier.height(6.dp))
        Text(
            AuditLabels.REPORT_EXPORT_BOUNDARY,
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )

        Spacer(Modifier.height(12.dp))
        OutlineRule()
        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text("已保存报告", style = MaterialTheme.typography.titleSmall, color = Ink)
                Text(
                    if (audit.savedReportsLoaded) "共 ${audit.savedReports.size} 份（newest first）" else "尚未读取历史",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
            OutlinedButton(
                onClick = callbacks.onReloadReports,
                enabled = !audit.savedReportsLoading && !audit.reportExporting,
            ) { Text(if (audit.savedReportsLoading) "读取中…" else "刷新历史", color = Primary) }
        }
        if (audit.savedReportsLoading && audit.savedReports.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("正在读取已保存的复核报告…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        if (audit.savedReportsError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.savedReportsError.orEmpty(), title = "复核报告历史不可用")
        }
        if (audit.savedReportsLoaded && audit.savedReports.isEmpty() && audit.savedReportsError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "还没有保存过复核报告。导出任意格式的复核报告后，会在这里出现历史记录。",
                SurfaceAlt,
                InkFaint,
            )
        }
        audit.savedReports.forEach { meta ->
            Spacer(Modifier.height(8.dp))
            SavedReportCard(
                meta = meta,
                deleting = audit.reportDeletingId == meta.id,
                onOpen = { callbacks.onOpenSavedReport(meta.id) },
                onDelete = { pendingDelete = meta },
            )
        }
    }

    pendingDelete?.let { meta ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除这份已保存的复核报告？") },
            text = {
                Text(
                    "报告 #${meta.id.ifBlank { "—" }}（${AuditLabels.reportFormatLabel(meta.format)}）将被删除；不影响复核结果与文稿。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteSavedReport(meta.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) { Text("取消", color = InkFaint) }
            },
        )
    }
}

@Composable
private fun SavedReportCard(
    meta: ReviewReportMeta,
    deleting: Boolean,
    onOpen: () -> Unit,
    onDelete: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Pill(AuditLabels.reportFormatLabel(meta.format), PrimarySoft, PrimaryDeep)
            Text(
                meta.label.trim().ifEmpty { meta.draftTitle.trim().ifEmpty { "未命名报告" } },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${formatUpdatedAt(meta.createdAt)} · ${AuditLabels.reportMetaLine(meta)}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (meta.draftTitle.isNotBlank() && meta.label.isNotBlank()) {
            Text(
                "文稿「${meta.draftTitle}」 · 报告 #${meta.id.take(8)}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (meta.inputHash.isNotBlank()) {
            Text(
                "输入哈希 ${AuditLabels.shortHash(meta.inputHash)}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpen, enabled = !deleting) { Text("查看", color = Primary) }
            OutlinedButton(onClick = onDelete, enabled = !deleting) {
                Text(if (deleting) "删除中…" else "删除", color = Rust)
            }
        }
    }
}

/** 导出后的报告对话框：展示（截断的）正文，可复制完整内容。 */
@Composable
fun ReviewReportExportDialog(dialog: ReviewReportDialogState?, onClose: () -> Unit) {
    if (dialog == null) return
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val display = ReviewAuditRules.displayReportContent(dialog.content)
    val truncated = ReviewAuditRules.isTruncatedReportContent(dialog.content)
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(dialog.title) },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                val meta = dialog.meta
                if (meta != null) {
                    val savedLine = if (dialog.saved && meta.id.isNotBlank()) {
                        "已保存 #${meta.id} · 哈希 ${AuditLabels.shortHash(meta.contentHash)}"
                    } else {
                        "未保存到历史 · 哈希 ${AuditLabels.shortHash(meta.contentHash)}"
                    }
                    TintedNote(savedLine, MossSoft, Moss)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        AuditLabels.reportMetaLine(meta),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    Spacer(Modifier.height(6.dp))
                }
                if (dialog.format.trim().lowercase() == "html") {
                    Text(
                        "HTML 报告包含完整样式与正文，适合在浏览器中打开保存；下方为完整 HTML 源码预览。",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                    )
                    Spacer(Modifier.height(6.dp))
                }
                SelectionContainer {
                    Text(
                        display,
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                        color = Ink,
                    )
                }
                if (truncated) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "界面仅展示前 ${ReviewAuditRules.REPORT_DISPLAY_LIMIT} 字符；点击「${dialog.copyLabel}」复制完整内容。",
                        style = MaterialTheme.typography.labelSmall,
                        color = Gold,
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = {
                copyToClipboard(context, clipboard, dialog.content, "已复制完整复核报告")
            }) { Text(dialog.copyLabel.ifBlank { "复制全文" }, color = Pine) }
        },
        dismissButton = {
            TextButton(onClick = onClose) { Text("关闭", color = InkFaint) }
        },
    )
}

/** 历史快照查看器：元数据 + 美化后的 payload JSON。 */
@Composable
fun ReportViewerDialog(viewer: ReportViewerState?, onClose: () -> Unit) {
    if (viewer == null) return
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Column {
                Text("已保存复核报告")
                val label = viewer.meta?.label?.trim().orEmpty()
                if (label.isNotEmpty()) {
                    Text(label, style = MaterialTheme.typography.labelSmall, color = Muted)
                }
            }
        },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                if (viewer.loading) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        CircularProgressIndicator(
                            modifier = Modifier.width(16.dp).height(16.dp),
                            strokeWidth = 2.dp,
                            color = Primary,
                        )
                        Spacer(Modifier.width(8.dp))
                        Text("正在读取历史报告…", style = MaterialTheme.typography.bodySmall, color = Muted)
                    }
                }
                if (viewer.error != null) {
                    ErrorNotice(message = viewer.error.orEmpty(), title = "历史报告不可用")
                }
                val meta = viewer.meta
                if (meta != null && !viewer.loading) {
                    Text(
                        "${AuditLabels.reportFormatLabel(meta.format)} · ${formatUpdatedAt(meta.createdAt)} · ${AuditLabels.reportMetaLine(meta)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    if (meta.inputHash.isNotBlank()) {
                        Text(
                            "输入哈希 ${meta.inputHash}",
                            style = MaterialTheme.typography.labelSmall,
                            color = Muted,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                }
                if (!viewer.loading && viewer.error == null) {
                    if (viewer.payloadPretty.isBlank()) {
                        TintedNote("该历史快照没有可展示的 payload。", GoldSoft, InkSoft)
                    } else {
                        SelectionContainer {
                            Text(
                                viewer.payloadPretty,
                                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                                color = Ink,
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            if (!viewer.loading && viewer.error == null && viewer.payloadPretty.isNotBlank()) {
                TextButton(onClick = {
                    copyToClipboard(context, clipboard, viewer.payloadPretty, "已复制报告 JSON")
                }) { Text("复制 JSON", color = Pine) }
            } else {
                TextButton(onClick = onClose) { Text("关闭", color = Pine) }
            }
        },
        dismissButton = {
            if (!viewer.loading && viewer.error == null && viewer.payloadPretty.isNotBlank()) {
                TextButton(onClick = onClose) { Text("关闭", color = InkFaint) }
            }
        },
    )
}

// ── 2) 统计一致性重算（本地） ────────────────────────────────────────────────────

@Composable
fun StatcheckSection(audit: ReviewAuditUiState, callbacks: AuditCallbacks) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    SectionCard {
        Text("统计一致性重算（本地）", style = MaterialTheme.typography.titleMedium, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "从当前文稿提取可重算的均值、百分比、p 值、表格算术与分组样本量线索；GRIM/GRIMMER 等检查在前提不足时如实标为「无法核验」。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = audit.statSectionDraft,
                onValueChange = callbacks.onStatSectionChange,
                label = { Text("章节 key（可选）") },
                singleLine = true,
                enabled = !audit.statLoading,
                modifier = Modifier.weight(1f),
            )
            OutlinedTextField(
                value = audit.statBlockDraft,
                onValueChange = callbacks.onStatBlockChange,
                label = { Text("段落序号（可选）") },
                singleLine = true,
                enabled = !audit.statLoading,
                modifier = Modifier.weight(1f),
            )
        }
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PrimaryActionButton(
                text = if (audit.statLoading) "重算中…" else "运行统计重算",
                onClick = callbacks.onRunStatcheck,
                enabled = !audit.statLoading,
                modifier = Modifier.width(180.dp),
            )
            val statResult = audit.statResult
            if (statResult != null && statResult.items.isNotEmpty()) {
                TextButton(onClick = {
                    copyToClipboard(
                        context,
                        clipboard,
                        AuditLabels.statcheckDigest(statResult),
                        "已复制重算摘要",
                    )
                }) { Text("复制重算摘要", color = Primary) }
            }
        }
        if (audit.statError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.statError.orEmpty(), title = "统计重算不可用")
        }
        if (audit.statNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(audit.statNotice.orEmpty(), PineSoft, PineDeep)
        }
        val result = audit.statResult
        if (result != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(AuditLabels.statSummaryText(result), PrimarySoft, PrimaryDeep)
            val total = result.summary.total.coerceAtLeast(result.items.size)
            if (result.items.isEmpty()) {
                Spacer(Modifier.height(8.dp))
                TintedNote("当前文稿中没有提取到可重算的统计线索。", MossSoft, Moss)
            } else {
                Text(
                    "共 ${result.items.size} 条线索 · 规则 ${result.ruleVersion}",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                result.items.forEach { item ->
                    Spacer(Modifier.height(8.dp))
                    StatcheckItemCard(item)
                }
            }
            if (total > result.items.size) {
                Spacer(Modifier.height(6.dp))
                Text(
                    "仅列出 ${result.items.size} / $total 条线索。",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        } else if (!audit.statLoading && audit.statError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote("尚未运行统计重算。可选填写章节 key 与段落序号缩小范围，或留空重算全稿。", SurfaceAlt, InkFaint)
        }
        Spacer(Modifier.height(8.dp))
        Text(AuditLabels.STATCHECK_BOUNDARY, style = MaterialTheme.typography.bodySmall, color = InkFaint)
    }
}

@Composable
private fun StatcheckItemCard(item: StatcheckItemDto) {
    val (statusColor, statusContainer) = when (item.status.trim().lowercase()) {
        "compatible" -> Moss to MossSoft
        "incompatible" -> Rust to RustSoft
        else -> Gold to GoldSoft
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(AuditLabels.statStatusLabel(item.status), statusContainer, statusColor)
            Pill(AuditLabels.statKindLabel(item.kind), SurfaceAlt, InkFaint)
        }
        Spacer(Modifier.height(6.dp))
        SelectionContainer {
            Text(
                item.claim.trim().ifEmpty { "（无可显示的线索文本）" },
                style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                color = Ink,
            )
        }
        if (item.detail.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(item.detail, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (item.inputs.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "输入：${item.inputs.joinToString("、")}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            AuditLabels.statAnchorLabel(item.anchor),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        val snippet = item.anchor?.snippet?.trim().orEmpty()
        if (snippet.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "“$snippet”",
                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Serif),
                color = InkSoft,
            )
        }
    }
}

// ── 3) 完整性报告（Integrity Report） ────────────────────────────────────────────

@Composable
fun IntegritySection(audit: ReviewAuditUiState, callbacks: AuditCallbacks) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val report = audit.integrity
    SectionCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("完整性报告（Integrity Report）", style = MaterialTheme.typography.titleMedium, color = Ink)
            OutlinedButton(onClick = callbacks.onReloadIntegrity, enabled = !audit.integrityLoading) {
                Text(if (audit.integrityLoading) "读取中…" else "刷新", color = Primary)
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "按当前修订汇总过期证据、未确认断言、未审阅建议与来源缺口，并区分警告与已核验发现。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        if (audit.integrityError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = audit.integrityError.orEmpty(),
                title = "完整性报告不可用",
                onRetry = callbacks.onReloadIntegrity,
            )
        }
        if (audit.integrityLoading && report == null) {
            Spacer(Modifier.height(8.dp))
            Text("正在生成完整性报告…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        if (report != null) {
            val verified = report.status.trim().lowercase() == "verified"
            Spacer(Modifier.height(8.dp))
            if (verified) {
                TintedNote(AuditLabels.integrityBannerText(report), PineSoft, PineDeep)
            } else {
                TintedNote(AuditLabels.integrityBannerText(report), GoldSoft, Gold)
            }
            Spacer(Modifier.height(6.dp))
            Text(
                AuditLabels.integritySummaryText(report),
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
            if (report.ruleVersion.isNotBlank() || report.generatedAt.isNotBlank()) {
                Text(
                    buildString {
                        if (report.generatedAt.isNotBlank()) append("生成时间 ${report.generatedAt}")
                        if (report.ruleVersion.isNotBlank()) {
                            if (isNotEmpty()) append(" · ")
                            append("规则 ${report.ruleVersion}")
                        }
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
            if (report.sections.isNotEmpty()) {
                Spacer(Modifier.height(6.dp))
                TextButton(onClick = {
                    copyToClipboard(context, clipboard, AuditLabels.integrityDigest(report), "已复制完整性摘要")
                }) { Text("复制完整性摘要", color = Primary) }
            }
            if (report.sections.isEmpty()) {
                Spacer(Modifier.height(8.dp))
                TintedNote("报告没有可汇总的分节。", SurfaceAlt, InkFaint)
            }
            report.sections.forEach { section ->
                Spacer(Modifier.height(8.dp))
                IntegritySectionCard(section)
            }
        } else if (!audit.integrityLoading && audit.integrityError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote("尚未读取完整性报告。保存文稿后点击「刷新」。", GoldSoft, InkSoft)
        }
        Spacer(Modifier.height(8.dp))
        Text(AuditLabels.INTEGRITY_BOUNDARY, style = MaterialTheme.typography.bodySmall, color = InkFaint)
    }
}

@Composable
private fun IntegritySectionCard(section: IntegritySectionDto) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Text(
            section.title.trim().ifEmpty { section.id.ifEmpty { "未命名分节" } },
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
        )
        Text(
            AuditLabels.integrityCountsLine(section.counts),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (section.items.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("无", style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
        section.items.forEach { item ->
            Spacer(Modifier.height(6.dp))
            IntegrityItemRow(item)
        }
    }
}

@Composable
private fun IntegrityItemRow(item: IntegrityItemDto) {
    val level = item.level.trim().lowercase()
    val isSevere = AuditLabels.integrityKindIsSevere(item.kind)
    val (container, content) = when {
        level == "verified_finding" -> PineSoft to PineDeep
        isSevere -> RustSoft to Rust
        else -> GoldSoft to Gold
    }
    Column {
        Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(AuditLabels.integrityLevelLabel(item.level), container, content)
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    item.title.trim().ifEmpty { item.kind.trim().ifEmpty { "未命名发现" } },
                    style = MaterialTheme.typography.bodyMedium,
                    color = Ink,
                )
                if (item.detail.isNotBlank()) {
                    Text(item.detail, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                }
                val anchor = AuditLabels.integrityAnchorLabel(item.anchor)
                val ref = item.referenceId.trim()
                if (anchor.isNotEmpty() || ref.isNotEmpty()) {
                    Text(
                        listOfNotNull(
                            anchor.ifEmpty { null },
                            ref.ifEmpty { null }?.let { "引用 ${AuditLabels.shortHash(it, 8)}" },
                        ).joinToString(" · "),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
            }
        }
    }
}

// ── 4) 图表溯源与配色无障碍 ──────────────────────────────────────────────────────

@Composable
fun FigureAuditSection(audit: ReviewAuditUiState, callbacks: AuditCallbacks) {
    var pendingDelete by remember { mutableStateOf<FigureRecord?>(null) }
    SectionCard {
        Text("图表溯源与配色无障碍", style = MaterialTheme.typography.titleMedium, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "记录图表的来源数据、证据卡、材料与配色；配色对比度与色觉辅助仅为本地近似提示。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )

        Spacer(Modifier.height(12.dp))
        OutlineRule()
        Spacer(Modifier.height(10.dp))
        Text("配色检查（近似提示）", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.colorDraft,
            onValueChange = callbacks.onColorDraftChange,
            label = { Text("颜色列表（逗号/分号分隔）") },
            placeholder = { Text(ReviewAuditRules.COLOR_PLACEHOLDER) },
            enabled = !audit.colorCheckLoading,
            modifier = Modifier.fillMaxWidth(),
            minLines = 1,
            maxLines = 3,
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.colorBackgroundDraft,
            onValueChange = callbacks.onColorBackgroundChange,
            label = { Text("背景色（可选）") },
            placeholder = { Text(ReviewAuditRules.BACKGROUND_PLACEHOLDER) },
            singleLine = true,
            enabled = !audit.colorCheckLoading,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = callbacks.onRunColorCheck, enabled = !audit.colorCheckLoading) {
            Text(if (audit.colorCheckLoading) "检查中…" else "检查配色（近似提示）", color = Pine)
        }
        if (audit.colorCheckError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.colorCheckError.orEmpty(), title = "配色检查不可用")
        }
        if (audit.colorNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(audit.colorNotice.orEmpty(), PineSoft, PineDeep)
        }
        audit.colorCheck?.let { check ->
            Spacer(Modifier.height(8.dp))
            ColorCheckView(check)
        }
        if (audit.colorCheck == null && !audit.colorCheckLoading && audit.colorCheckError == null) {
            Spacer(Modifier.height(6.dp))
            Text(
                AuditLabels.COLOR_BOUNDARY,
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        }

        Spacer(Modifier.height(12.dp))
        OutlineRule()
        Spacer(Modifier.height(10.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text("图表溯源记录", style = MaterialTheme.typography.titleSmall, color = Ink)
                Text(
                    if (audit.figuresLoaded) "共 ${audit.figures.size} 条" else "尚未读取图表列表",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
            OutlinedButton(onClick = callbacks.onReloadFigures, enabled = !audit.figuresLoading && !audit.figureSaving) {
                Text(if (audit.figuresLoading) "读取中…" else "刷新", color = Primary)
            }
        }
        if (audit.figuresError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.figuresError.orEmpty(), title = "图表溯源不可用")
        }
        if (audit.figuresNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(audit.figuresNotice.orEmpty(), MossSoft, Moss)
        }

        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = audit.figureKeyDraft,
            onValueChange = callbacks.onFigureKeyChange,
            label = { Text("图表键（必填，如 fig1 / table2）") },
            singleLine = true,
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureTitleDraft,
            onValueChange = callbacks.onFigureTitleChange,
            label = { Text("标题（可选）") },
            singleLine = true,
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        Text("类型", style = MaterialTheme.typography.labelSmall, color = Muted)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            AuditLabels.figureKinds.forEach { kind ->
                SelectChip(
                    selected = ReviewAuditRules.normalizeFigureKind(audit.figureKindDraft) == kind,
                    label = AuditLabels.figureKindLabel(kind),
                    onClick = { callbacks.onFigureKindChange(kind) },
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureSourceDraft,
            onValueChange = callbacks.onFigureSourceChange,
            label = { Text("来源数据（可选，如数据集/表格范围）") },
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
            minLines = 1,
            maxLines = 3,
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureEvidenceDraft,
            onValueChange = callbacks.onFigureEvidenceChange,
            label = { Text("证据卡 id（逗号分隔，可选）") },
            singleLine = true,
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureMaterialDraft,
            onValueChange = callbacks.onFigureMaterialChange,
            label = { Text("材料 id（可选）") },
            singleLine = true,
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureColorsDraft,
            onValueChange = callbacks.onFigureColorsChange,
            label = { Text("配色（逗号分隔，可选）") },
            placeholder = { Text(ReviewAuditRules.COLOR_PLACEHOLDER) },
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = audit.figureNotesDraft,
            onValueChange = callbacks.onFigureNotesChange,
            label = { Text("备注（可选）") },
            enabled = !audit.figureSaving,
            modifier = Modifier.fillMaxWidth(),
            minLines = 1,
            maxLines = 3,
        )
        Spacer(Modifier.height(8.dp))
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            PrimaryActionButton(
                text = if (audit.figureSaving) "保存中…" else "保存图表溯源",
                onClick = callbacks.onSaveFigure,
                enabled = !audit.figureSaving,
                modifier = Modifier.width(180.dp),
            )
        }
        if (audit.figureSaveError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.figureSaveError.orEmpty(), title = "保存图表溯源失败")
        }
        if (audit.figuresLoading && audit.figures.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("正在读取图表溯源记录…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        if (audit.figuresLoaded && audit.figures.isEmpty() && audit.figuresError == null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "还没有保存过图表溯源记录。填写图表键与来源数据后保存，就会出现在这里。",
                SurfaceAlt,
                InkFaint,
            )
        }
        audit.figures.forEach { figure ->
            Spacer(Modifier.height(8.dp))
            FigureRecordCard(
                figure = figure,
                deleting = audit.figureDeletingId == figure.id,
                onDelete = { pendingDelete = figure },
            )
        }
        Spacer(Modifier.height(8.dp))
        Text(AuditLabels.FIGURE_BOUNDARY, style = MaterialTheme.typography.bodySmall, color = InkFaint)
    }

    pendingDelete?.let { figure ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除这条图表溯源记录？") },
            text = {
                Text(
                    "「${figure.figureKey.ifBlank { figure.id.take(8) }}」的来源数据、证据与配色记录将被删除；不影响文稿正文。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteFigure(figure.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) { Text("取消", color = InkFaint) }
            },
        )
    }
}

@Composable
private fun ColorCheckView(check: ColorCheckResult) {
    val background = check.background.trim()
    Text(
        if (background.isNotEmpty()) "背景 $background" else "背景默认（白）",
        style = MaterialTheme.typography.labelSmall,
        color = Muted,
    )
    check.colors.forEach { entry ->
        Spacer(Modifier.height(4.dp))
        ColorEntryRow(entry)
    }
    if (check.pairwise.isNotEmpty()) {
        Spacer(Modifier.height(8.dp))
        Text("颜色两两比较", style = MaterialTheme.typography.labelSmall, color = Muted)
        check.pairwise.forEach { pair ->
            Spacer(Modifier.height(4.dp))
            ColorPairRow(pair)
        }
    }
    val cvd = check.cvdBoundary.trim()
    if (cvd.isNotEmpty()) {
        Spacer(Modifier.height(8.dp))
        TintedNote(cvd, GoldSoft, InkSoft)
        Spacer(Modifier.height(4.dp))
    }
    Text(AuditLabels.COLOR_BOUNDARY, style = MaterialTheme.typography.bodySmall, color = InkFaint)
}

@Composable
private fun ColorEntryRow(entry: ColorContrastEntry) {
    val (container, content) = contrastPillColors(entry.level)
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ParsedColorDot(entry.color)
        Text(
            entry.color.ifBlank { "—" },
            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
            color = Ink,
            modifier = Modifier.weight(1f),
        )
        Text(
            AuditLabels.colorRatioText(entry.ratio),
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
        Pill(AuditLabels.contrastLevelLabel(entry.level), container, content)
    }
}

@Composable
private fun ColorPairRow(pair: ColorPairwise) {
    val (container, content) = if (pair.distinguishable) MossSoft to Moss else GoldSoft to Gold
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ParsedColorDot(pair.first)
        ParsedColorDot(pair.second)
        Column(modifier = Modifier.weight(1f)) {
            Text(
                "${pair.first} → ${pair.second} · ${AuditLabels.colorRatioText(pair.ratio)}",
                style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                color = Ink,
            )
            if (pair.note.isNotBlank()) {
                Text(pair.note, style = MaterialTheme.typography.labelSmall, color = Muted)
            }
        }
        Pill(if (pair.distinguishable) "可区分" else "相近", container, content)
    }
}

private fun contrastPillColors(level: String): Pair<Color, Color> = when (level.trim().lowercase()) {
    "aa" -> MossSoft to Moss
    "aa_large" -> GoldSoft to Gold
    else -> RustSoft to Rust
}

@Composable
private fun ParsedColorDot(hex: String) {
    val color = remember(hex) {
        runCatching { Color(android.graphics.Color.parseColor(hex.trim())) }.getOrNull()
    }
    Box(
        modifier = Modifier
            .size(16.dp)
            .background(color ?: SurfaceAlt, RoundedCornerShape(4.dp))
            .border(1.dp, LineSoft, RoundedCornerShape(4.dp)),
    )
}

@Composable
private fun FigureRecordCard(
    figure: FigureRecord,
    deleting: Boolean,
    onDelete: () -> Unit,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val kind = figure.kind.trim().lowercase()
    val (kindContainer, kindContent) = when (kind) {
        "table" -> PineSoft to PineDeep
        "chart" -> GoldSoft to Gold
        else -> PrimarySoft to Primary
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(AuditLabels.figureKindLabel(figure.kind), kindContainer, kindContent)
            Text(
                AuditLabels.figureSummaryText(figure),
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (figure.sourceData.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text("来源数据：${figure.sourceData}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (figure.evidenceCardIds.isNotEmpty()) {
            Spacer(Modifier.height(2.dp))
            Text(
                "证据卡：${figure.evidenceCardIds.joinToString("、") { it.take(8) }}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (figure.materialId.isNotBlank()) {
            Text(
                "材料：${figure.materialId}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        if (figure.colors.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                figure.colors.forEach { hex ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        ParsedColorDot(hex)
                        Text(
                            hex,
                            style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                            color = InkSoft,
                        )
                    }
                }
            }
        }
        if (figure.contrast.summary.total > 0 || figure.contrast.background.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "配色：${AuditLabels.figureContrastSummaryText(figure.contrast)}",
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
        }
        if (figure.notes.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text("备注：${figure.notes}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        Text(
            "更新于 ${formatUpdatedAt(figure.updatedAt)} · id ${figure.id.take(8)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = {
                copyToClipboard(context, clipboard, AuditLabels.figureRecordJson(figure), "已复制图表溯源 JSON")
            }) { Text("复制 JSON", color = Primary) }
            OutlinedButton(onClick = onDelete, enabled = !deleting) {
                Text(if (deleting) "删除中…" else "删除", color = Rust)
            }
        }
    }
}

// ── 5) PDF 预检（本地） ─────────────────────────────────────────────────────────

@Composable
fun PdfPreflightSection(
    audit: ReviewAuditUiState,
    papers: List<StoredPaper>,
    callbacks: AuditCallbacks,
) {
    val pdfPapers = remember(papers) { papers.filter { it.hasPdf } }
    var selectedId by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(pdfPapers) {
        if (selectedId == null || pdfPapers.none { it.id == selectedId }) {
            selectedId = pdfPapers.firstOrNull()?.id
        }
    }
    val effectiveId = selectedId ?: audit.preflightPaperId?.takeIf { id -> pdfPapers.any { it.id == id } }
        ?: pdfPapers.firstOrNull()?.id
    val result = audit.preflightResult
    SectionCard {
        Text("PDF 预检（本地）", style = MaterialTheme.typography.titleMedium, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "在本机读取已保存的文献 PDF 副本，检查页面、字体嵌入、链接与元数据；不上传文件。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        if (pdfPapers.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            TintedNote(
                "当前课题没有带本地 PDF 副本的文献；请先在发现/研读导入 PDF。",
                GoldSoft,
                InkSoft,
            )
        } else {
            Spacer(Modifier.height(8.dp))
            Text(
                "选择文献（${pdfPapers.size} 篇带本地 PDF）",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                pdfPapers.forEach { paper ->
                    val selected = paper.id == effectiveId
                    SelectChip(
                        selected = selected,
                        label = paper.title.trim().ifEmpty { paper.id.take(8) },
                        onClick = {
                            selectedId = paper.id
                            callbacks.onPreflightPaperChange(paper.id)
                        },
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedButton(
                    onClick = { effectiveId?.let(callbacks.onRunPreflight) },
                    enabled = !audit.preflightLoading && effectiveId != null,
                ) {
                    Text(if (audit.preflightLoading) "预检中…" else "运行 PDF 预检", color = Pine)
                }
                if (result != null) {
                    TextButton(onClick = callbacks.onClearPreflight) { Text("清除结果", color = InkFaint) }
                }
            }
        }
        if (audit.preflightLoading) {
            Spacer(Modifier.height(6.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    modifier = Modifier.width(16.dp).height(16.dp),
                    strokeWidth = 2.dp,
                    color = Primary,
                )
                Spacer(Modifier.width(8.dp))
                Text("正在本地读取 PDF 并检查…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }
        }
        if (audit.preflightError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = audit.preflightError.orEmpty(), title = "PDF 预检不可用")
        }
        if (audit.preflightNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(audit.preflightNotice.orEmpty(), PineSoft, PineDeep)
        }
        if (result != null) {
            Spacer(Modifier.height(8.dp))
            PreflightResultCard(result)
        }
        Spacer(Modifier.height(8.dp))
        Text(AuditLabels.PREFLIGHT_BOUNDARY, style = MaterialTheme.typography.bodySmall, color = InkFaint)
    }
}

@Composable
private fun PreflightResultCard(result: PdfPreflightResult) {
    val (statusContainer, statusContent) = when (result.status.trim().lowercase()) {
        "ok" -> PineSoft to Pine
        "failed" -> RustSoft to Rust
        else -> GoldSoft to Gold
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(AuditLabels.preflightStatusLabel(result.status), statusContainer, statusContent)
            Text(
                result.fileName.trim().ifEmpty { "未命名 PDF" },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            AuditLabels.preflightSummaryText(result),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (result.sha256.isNotBlank()) {
            Text(
                "SHA-256 ${AuditLabels.shortHash(result.sha256, 16)}",
                style = MaterialTheme.typography.labelSmall.copy(fontFamily = FontFamily.Monospace),
                color = Muted,
            )
        }
        val metadataLines = AuditLabels.preflightMetadataLines(result.metadata)
        if (metadataLines.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            metadataLines.forEach { line ->
                Text(line, style = MaterialTheme.typography.bodySmall, color = InkSoft)
            }
        }
        if (result.checks.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            result.checks.forEach { check ->
                val (cContainer, cContent) = when (check.status.trim().lowercase()) {
                    "pass" -> PineSoft to Pine
                    "fail" -> RustSoft to Rust
                    else -> GoldSoft to Gold
                }
                Spacer(Modifier.height(4.dp))
                Row(verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Pill(AuditLabels.preflightCheckStatusLabel(check.status), cContainer, cContent)
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            check.label.trim().ifEmpty { check.id.ifEmpty { "检查项" } },
                            style = MaterialTheme.typography.bodyMedium,
                            color = Ink,
                        )
                        if (check.detail.isNotBlank()) {
                            Text(check.detail, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                        }
                    }
                }
            }
        }
        if (result.boundary.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            Text(result.boundary, style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
    }
}

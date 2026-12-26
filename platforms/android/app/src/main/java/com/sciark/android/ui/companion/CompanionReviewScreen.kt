package com.sciark.android.ui.companion

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.sciark.android.data.AuditLabels
import com.sciark.android.data.ReviewAnchorDto
import com.sciark.android.data.ReviewFindingDto
import com.sciark.android.data.ReviewResultDto
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.MetricTile
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SegmentedSubTabBar
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.BeaconSoft
import com.sciark.android.ui.theme.Ember
import com.sciark.android.ui.theme.EmberSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.MossSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt
import com.sciark.android.ui.theme.SurfaceSunk

private data class ReviewDecisionPrompt(
    val fingerprint: String,
    val title: String,
    val disposition: String,
    val existingNote: String,
)

private val dispositionOptions = listOf(
    "pending" to "待处理",
    "resolved" to "已处理",
    "needs_material" to "需补材料",
    "false_positive" to "误报",
    "cannot_verify" to "无法核验",
)

/**
 * 06 复核：提交前核查。Runs the core's deterministic `review.run` and lets the reviewer record a
 * disposition per finding (`review.decide`): 待处理 / 已处理 / 需补材料 / 误报 / 无法核验.
 * Everything stays on device; the review never calls a model and never accuses an author.
 */
@Composable
fun ReviewScreen(
    state: CompanionUiState,
    onReload: () -> Unit,
    onDecide: (fingerprint: String, disposition: String, note: String) -> Unit,
    auditCallbacks: AuditCallbacks,
    papers: List<StoredPaper> = emptyList(),
) {
    var prompt by remember { mutableStateOf<ReviewDecisionPrompt?>(null) }
    var filter by remember { mutableStateOf("all") }
    var activeSubTab by remember { mutableStateOf("findings") }
    val showAll = activeSubTab == "all"
    val review = state.review

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SectionHeader(
            index = "06 · 复核",
            title = "提交前核查",
            description = "本地确定性规则复核当前文稿：不上传正文、不调用模型。每条问题给出可核验的观察、可能的合理解释与建议核查。",
        )

        SegmentedSubTabBar(
            tabs = listOf(
                "findings" to "复核发现",
                "integrity" to "统计与完整",
                "figures" to "图表与预检",
                "reports" to "历史报告",
                "all" to "全部",
            ),
            selectedId = activeSubTab,
            onSelect = { activeSubTab = it },
        )

        TintedNote(
            "本地规则 · 不上传正文 · 不指控作者。未检出问题也不能证明稿件没有问题；复核不能替代同行评审与作者判断。",
            PrimarySoft,
            PrimaryDeep,
        )

        if (state.reviewError != null) {
            ErrorNotice(
                message = state.reviewError,
                title = "复核未完成",
                onRetry = onReload,
            )
        }
        if (state.reviewNotice != null) {
            TintedNote(state.reviewNotice, MossSoft, Moss)
        }

        if (showAll || activeSubTab == "findings") {
        when {
            review == null && state.reviewLoading -> SectionCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(
                        modifier = Modifier.width(18.dp).height(18.dp),
                        strokeWidth = 2.dp,
                        color = Primary,
                    )
                    Spacer(Modifier.width(12.dp))
                    Text("正在运行本地复核规则…", style = MaterialTheme.typography.bodyMedium, color = InkFaint)
                }
            }
            review == null -> SectionCard {
                Text("还没有复核结果", style = MaterialTheme.typography.titleMedium, color = Ink)
                Spacer(Modifier.height(6.dp))
                Text(
                    "复核会读取当前课题最近保存的结构化文稿、证据卡与断言连接，不修改任何内容。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(12.dp))
                OutlinedButton(onClick = onReload, enabled = !state.reviewLoading) {
                    Text(if (state.reviewLoading) "复核中…" else "开始复核", color = Primary)
                }
            }
            else -> {
                ReviewSummaryCard(review = review, loading = state.reviewLoading, onReload = onReload)

                val findings = review.findings
                val pendingCount = findings.count { it.disposition == "pending" }
                val highCount = findings.count { it.severity == "high" }
                val reviewedCount = findings.count { it.disposition != "pending" }
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ReviewFilterChip("全部 ${findings.size}", filter == "all") { filter = "all" }
                    ReviewFilterChip("待处理 $pendingCount", filter == "pending") { filter = "pending" }
                    ReviewFilterChip("高优先 $highCount", filter == "high") { filter = "high" }
                    ReviewFilterChip("已复核 $reviewedCount", filter == "reviewed") { filter = "reviewed" }
                }

                val visible = when (filter) {
                    "pending" -> findings.filter { it.disposition == "pending" }
                    "high" -> findings.filter { it.severity == "high" }
                    "reviewed" -> findings.filter { it.disposition != "pending" }
                    else -> findings
                }
                if (visible.isEmpty()) {
                    SectionCard {
                        Text(
                            text = if (findings.isEmpty()) "未发现需要核对的问题" else "当前筛选下没有问题",
                            style = MaterialTheme.typography.titleMedium,
                            color = Ink,
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = if (findings.isEmpty()) {
                                "这只表示确定性规则没有在当前文稿中发现需要提示的模式，并不证明稿件没有问题。"
                            } else {
                                "切换上方筛选查看其他问题。"
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                } else {
                    visible.forEach { finding ->
                        ReviewFindingCard(
                            finding = finding,
                            deciding = state.reviewDeciding == finding.fingerprint,
                            onSelectDisposition = { disposition ->
                                if (disposition == "pending") {
                                    onDecide(finding.fingerprint, "pending", "")
                                } else {
                                    prompt = ReviewDecisionPrompt(
                                        fingerprint = finding.fingerprint,
                                        title = finding.title,
                                        disposition = disposition,
                                        existingNote = finding.note,
                                    )
                                }
                            },
                        )
                    }
                }

                Text(
                    "复核由共享内核的确定性文本规则生成，只读取当前文稿、证据卡与断言连接；它不会修改文稿，也不调用模型。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        }
        }

        // 0.28 复核审计：报告导出/历史、统计重算、完整性报告、图表溯源、配色检查与 PDF 预检。
        // 这些区块始终展示（即使尚未运行复核），旧内核不支持时各自如实说明。
        if (showAll || activeSubTab == "reports") {
        ReviewReportSection(
            reviewDraftTitle = review?.draftTitle,
            canExport = review != null,
            audit = state.audit,
            callbacks = auditCallbacks,
        )
        }
        if (showAll || activeSubTab == "integrity") {
        StatcheckSection(audit = state.audit, callbacks = auditCallbacks)
        IntegritySection(audit = state.audit, callbacks = auditCallbacks)
        }
        if (showAll || activeSubTab == "figures") {
        FigureAuditSection(audit = state.audit, callbacks = auditCallbacks)
        PdfPreflightSection(audit = state.audit, papers = papers, callbacks = auditCallbacks)
        }
    }

    ReportViewerDialog(viewer = state.audit.reportViewer, onClose = auditCallbacks.onCloseReportViewer)
    ReviewReportExportDialog(dialog = state.audit.reportExportDialog, onClose = auditCallbacks.onCloseReportDialog)

    prompt?.let { active ->
        ReviewNoteDialog(
            prompt = active,
            onDismiss = { prompt = null },
            onConfirm = { note ->
                onDecide(active.fingerprint, active.disposition, note)
                prompt = null
            },
        )
    }
}

@Composable
private fun ReviewSummaryCard(
    review: ReviewResultDto,
    loading: Boolean,
    onReload: () -> Unit,
) {
    val summary = review.summary
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text("复核进度", style = MaterialTheme.typography.titleSmall, color = Ink)
                Spacer(Modifier.height(2.dp))
                Text(
                    "${summary.reviewed} / ${summary.total} 已复核 · 文稿「${review.draftTitle.ifBlank { "未命名文稿" }}」",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
            OutlinedButton(onClick = onReload, enabled = !loading) {
                Icon(
                    imageVector = SciArkIcons.Refresh,
                    contentDescription = null,
                    tint = Primary,
                    modifier = Modifier.width(16.dp).height(16.dp),
                )
                Spacer(Modifier.width(6.dp))
                Text(if (loading) "复核中…" else "重新复核", color = Primary)
            }
        }
        Spacer(Modifier.height(12.dp))
        val progress = if (summary.total == 0) 1f else summary.reviewed.toFloat() / summary.total.toFloat()
        LinearProgressIndicator(
            progress = { progress.coerceIn(0f, 1f) },
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(RoundedCornerShape(3.dp)),
            color = Primary,
            trackColor = SurfaceSunk,
        )
        Spacer(Modifier.height(12.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MetricTile("高优先", summary.high.toString(), Modifier.weight(1f), accent = Ember)
            MetricTile("建议澄清", summary.clarify.toString(), Modifier.weight(1f), accent = BeaconDeep)
            MetricTile("细节备忘", summary.note.toString(), Modifier.weight(1f), accent = InkFaint)
            MetricTile("待处理", summary.byDisposition.pending.toString(), Modifier.weight(1f), accent = Primary)
        }
        Spacer(Modifier.height(10.dp))
        val coverage = buildString {
            append("已检查 ${summary.sections} 节 · ${summary.paragraphs} 段 · 断言 ${summary.claims} 条（待确认 ${summary.pendingClaims}）· 有效证据 ${summary.activeEvidence} 张")
            if (summary.staleEvidence > 0) append(" · 待复核证据 ${summary.staleEvidence} 张")
        }
        Text(coverage, style = MaterialTheme.typography.bodySmall, color = Muted)
        if (summary.reviewed > 0) {
            Spacer(Modifier.height(4.dp))
            Text(
                "已处理 ${summary.byDisposition.resolved} · 需补材料 ${summary.byDisposition.needsMaterial} · 误报 ${summary.byDisposition.falsePositive} · 无法核验 ${summary.byDisposition.cannotVerify}",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        }
        if (summary.truncated) {
            Spacer(Modifier.height(4.dp))
            Text(
                "问题超过 200 条，仅显示前 200 条；请先处理高优先问题后重新复核。",
                style = MaterialTheme.typography.bodySmall,
                color = BeaconDeep,
            )
        }
        Spacer(Modifier.height(6.dp))
        Text(
            buildString {
                append("复核时间 ${review.checkedAt} · 规则版本 ${review.schema}")
                val ruleVersion = review.ruleVersion.trim()
                if (ruleVersion.isNotBlank() && ruleVersion != review.schema) append(" · $ruleVersion")
                if (review.inputHash.isNotBlank()) append(" · 输入哈希 ${AuditLabels.shortHash(review.inputHash)}")
            },
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
}

@Composable
private fun ReviewFindingCard(
    finding: ReviewFindingDto,
    deciding: Boolean,
    onSelectDisposition: (String) -> Unit,
) {
    val severityLabel = when (finding.severity) {
        "high" -> "高优先待核查"
        "clarify" -> "建议澄清"
        else -> "细节备忘"
    }
    val severityColor = when (finding.severity) {
        "high" -> Ember
        "clarify" -> BeaconDeep
        else -> InkFaint
    }
    val severityContainer = when (finding.severity) {
        "high" -> EmberSoft
        "clarify" -> BeaconSoft
        else -> SurfaceAlt
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .padding(16.dp),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            PillText(severityLabel, severityColor, severityContainer)
            PillText(reviewCategoryLabel(finding.category), InkFaint, SurfaceAlt)
            Spacer(Modifier.weight(1f))
            if (finding.disposition != "pending") {
                PillText(reviewDispositionLabel(finding.disposition), Moss, MossSoft)
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(finding.title, style = MaterialTheme.typography.titleSmall, color = Ink)
        if (finding.anchor.snippet.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceAlt, RoundedCornerShape(8.dp))
                    .padding(horizontal = 10.dp, vertical = 8.dp),
            ) {
                Text(
                    text = reviewAnchorLabel(finding),
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "“${finding.anchor.snippet}”",
                    style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Serif),
                    color = Ink,
                )
            }
        } else {
            Spacer(Modifier.height(4.dp))
            Text(
                text = reviewAnchorLabel(finding),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(12.dp))
        ReviewField("观察", finding.observation)
        Spacer(Modifier.height(8.dp))
        ReviewField("可能的合理解释", finding.alternative)
        Spacer(Modifier.height(8.dp))
        ReviewField("建议核查", finding.question)
        if (finding.note.isNotBlank()) {
            Spacer(Modifier.height(8.dp))
            Text(
                "复核备注：${finding.note}",
                style = MaterialTheme.typography.bodySmall,
                color = PrimaryDeep,
            )
        }
        Spacer(Modifier.height(12.dp))
        Text(
            "记录复核结果",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            dispositionOptions.forEach { (value, label) ->
                val selected = finding.disposition == value
                DispositionChip(
                    label = label,
                    selected = selected,
                    enabled = !deciding,
                    onClick = { if (!selected) onSelectDisposition(value) },
                )
            }
        }
        if (deciding) {
            Spacer(Modifier.height(6.dp))
            Text("正在保存复核结果…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
    }
}

@Composable
private fun PillText(text: String, color: androidx.compose.ui.graphics.Color, container: androidx.compose.ui.graphics.Color) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = color,
        modifier = Modifier
            .background(container, RoundedCornerShape(percent = 50))
            .padding(horizontal = 9.dp, vertical = 4.dp),
    )
}

@Composable
private fun ReviewField(label: String, text: String) {
    Column {
        Text(label, style = MaterialTheme.typography.labelMedium, color = PrimaryDeep)
        Spacer(Modifier.height(2.dp))
        Text(text, style = MaterialTheme.typography.bodySmall, color = InkSoft)
    }
}

@Composable
private fun DispositionChip(
    label: String,
    selected: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(percent = 50)
    Text(
        text = label,
        style = MaterialTheme.typography.labelLarge,
        color = when {
            !enabled -> Muted
            selected -> Surface
            else -> InkSoft
        },
        modifier = Modifier
            .clickable(enabled = enabled, onClick = onClick)
            .background(if (selected) Primary else Surface, shape)
            .border(1.dp, if (selected) Primary else Line, shape)
            .padding(horizontal = 12.dp, vertical = 7.dp),
    )
}

@Composable
private fun ReviewFilterChip(label: String, selected: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(percent = 50)
    Text(
        text = label,
        style = MaterialTheme.typography.labelLarge,
        color = if (selected) Surface else InkSoft,
        modifier = Modifier
            .clickable(onClick = onClick)
            .background(if (selected) Primary else Surface, shape)
            .border(1.dp, if (selected) Primary else Line, shape)
            .padding(horizontal = 12.dp, vertical = 7.dp),
    )
}

@Composable
private fun ReviewNoteDialog(
    prompt: ReviewDecisionPrompt,
    onDismiss: () -> Unit,
    onConfirm: (String) -> Unit,
) {
    var note by remember(prompt) { mutableStateOf(prompt.existingNote) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("标记为「${reviewDispositionLabel(prompt.disposition)}」") },
        text = {
            Column {
                Text("问题：${prompt.title}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = note,
                    onValueChange = { if (it.length <= 1000) note = it },
                    label = { Text("复核备注（可选，≤1000 字）") },
                    minLines = 2,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    "备注只保存在本机课题库，用于说明这样处理的理由。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(note.trim()) }) {
                Text("保存", color = Primary)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("取消", color = InkFaint)
            }
        },
    )
}

private fun reviewCategoryLabel(category: String): String = when (category) {
    "citation" -> "证据连接"
    "statistics" -> "数字溯源"
    "logic" -> "论证逻辑"
    "language" -> "表述规范"
    else -> "文稿结构"
}

private fun reviewAnchorLabel(finding: ReviewFindingDto): String {
    val anchor: ReviewAnchorDto = finding.anchor
    if (anchor.paragraphIndex >= 0) {
        val section = anchor.sectionTitle.ifBlank { anchor.sectionKey }
        return "$section · 第 ${anchor.paragraphIndex + 1} 段"
    }
    return when (finding.category) {
        "citation" -> "证据卡摘录"
        else -> "文稿级"
    }
}

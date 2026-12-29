package com.sciark.android.ui.companion

import android.content.Context
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.ClipboardManager
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ClaimRowDto
import com.sciark.android.data.ConflictDto
import com.sciark.android.data.ConflictSourceDto
import com.sciark.android.data.GraphNodeDto
import com.sciark.android.data.MapCountDto
import com.sciark.android.data.MapGapDto
import com.sciark.android.data.RecomputeItemDto
import com.sciark.android.data.ResearchMapDiffDto
import com.sciark.android.data.ResearchMapDto
import com.sciark.android.data.ResearchMapMeta
import com.sciark.android.data.ResearchMapSnapshot
import com.sciark.android.data.SynthesisLabels
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.Pill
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
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt

/** Callbacks for the 0.26 synthesis workbench sections, supplied by CompanionRoute. */
data class SynthesisCallbacks(
    val onRefreshMatrix: () -> Unit,
    val onToggleGraph: () -> Unit,
    val onRecomputeSectionChange: (String) -> Unit,
    val onRecomputeBlockChange: (String) -> Unit,
    val onRunRecompute: () -> Unit,
    val onMapLabelChange: (String) -> Unit,
    val onGenerateMap: () -> Unit,
    val onSaveMap: () -> Unit,
    val onReloadMaps: () -> Unit,
    val onOpenMapDetail: (String) -> Unit,
    val onCloseMapDetail: () -> Unit,
    val onDeleteMap: (String) -> Unit,
    val onSelectDiffFrom: (String?) -> Unit,
    val onSelectDiffTo: (String?) -> Unit,
    val onRunMapDiff: () -> Unit,
)

private fun copyToClipboard(
    context: Context,
    clipboard: ClipboardManager,
    text: String,
    toast: String,
) {
    clipboard.setText(AnnotatedString(text))
    Toast.makeText(context, toast, Toast.LENGTH_SHORT).show()
}

// ── 1) 证据矩阵与冲突提示 ──────────────────────────────────────────────────────

@Composable
fun SynthesisMatrixSection(
    synthesis: SynthesisUiState,
    callbacks: SynthesisCallbacks,
) {
    val matrix = synthesis.matrix
    SectionCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("证据矩阵与冲突提示", style = MaterialTheme.typography.titleSmall, color = Ink)
            if (matrix != null) {
                Text("修订 r${matrix.revision}", style = MaterialTheme.typography.labelSmall, color = Muted)
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "按断言行列出原文支持、矛盾与待补材料；同一断言出现方向相反的证据时给出冲突提示与可核查问题。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = callbacks.onRefreshMatrix,
            enabled = !synthesis.matrixLoading && !synthesis.graphLoading,
        ) {
            Text(if (synthesis.matrixLoading || synthesis.graphLoading) "读取中…" else "刷新矩阵与图谱", color = Primary)
        }
        if (synthesis.matrixError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = synthesis.matrixError.orEmpty(),
                title = "证据矩阵不可用",
                onRetry = callbacks.onRefreshMatrix,
            )
        }
        if (synthesis.matrixNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(synthesis.matrixNotice.orEmpty(), PrimarySoft, PrimaryDeep)
        }
        if (matrix != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(SynthesisLabels.matrixSummaryText(matrix.summary), PrimarySoft, PrimaryDeep)
            Spacer(Modifier.height(6.dp))
            Text(
                text = "文稿「${matrix.draftTitle.ifBlank { "未命名文稿" }}」 · 生成于 ${matrix.generatedAt.ifBlank { "—" }} · 模式 ${matrix.schema}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            Spacer(Modifier.height(10.dp))
            Text("冲突提示 · ${matrix.conflicts.size} 条", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            if (matrix.conflicts.isEmpty()) {
                Spacer(Modifier.height(6.dp))
                TintedNote("未检测到同一断言的支持/矛盾冲突。", MossSoft, Moss)
            } else {
                matrix.conflicts.forEach { conflict ->
                    Spacer(Modifier.height(8.dp))
                    ConflictCard(conflict = conflict)
                }
            }
            Spacer(Modifier.height(12.dp))
            Text("断言证据矩阵 · ${matrix.rows.size} 条", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            if (matrix.rows.isEmpty()) {
                Spacer(Modifier.height(6.dp))
                TintedNote(
                    "当前文稿还没有可展示的断言行。请先在桌面端生成断言连接，或到成稿/综合页裁决断言。",
                    GoldSoft,
                    InkSoft,
                )
            } else {
                var expandedId by remember { mutableStateOf<String?>(null) }
                matrix.rows.take(100).forEach { row ->
                    Spacer(Modifier.height(8.dp))
                    MatrixRowCard(
                        row = row,
                        expanded = expandedId == row.id,
                        onToggle = { expandedId = if (expandedId == row.id) null else row.id },
                    )
                }
                if (matrix.rows.size > 100) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "仅展示前 100 条断言（共 ${matrix.rows.size} 条）。",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
            }
        } else if (!synthesis.matrixLoading && synthesis.matrixError == null) {
            Spacer(Modifier.height(8.dp))
            Text("尚未读取证据矩阵。", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        SynthesisGraphBlock(synthesis = synthesis, callbacks = callbacks)
    }
}

@Composable
private fun ConflictCard(conflict: ConflictDto) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(RustSoft.copy(alpha = 0.45f), RoundedCornerShape(10.dp))
            .border(1.dp, Rust.copy(alpha = 0.35f), RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(SynthesisLabels.conflictKindLabel(conflict.kind), RustSoft, Rust)
            if (conflict.sectionKey.isNotBlank()) {
                Text(
                    "${conflict.sectionKey} · 第 ${conflict.blockIndex + 1} 段",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Text("“${conflict.claimText}”", style = MaterialTheme.typography.titleSmall, color = Ink)
        if (conflict.summary.isNotBlank()) {
            Spacer(Modifier.height(6.dp))
            Text("摘要：${conflict.summary}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (conflict.question.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text("可核查问题：${conflict.question}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (conflict.alternative.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text("可能的合理解释：${conflict.alternative}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (conflict.supports.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("支持证据", style = MaterialTheme.typography.labelMedium, color = Moss)
            conflict.supports.forEach { source -> ConflictSourceLine(source) }
        }
        if (conflict.contradicts.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("矛盾证据", style = MaterialTheme.typography.labelMedium, color = Rust)
            conflict.contradicts.forEach { source -> ConflictSourceLine(source) }
        }
        if (conflict.needsMaterial.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("需补充材料", style = MaterialTheme.typography.labelMedium, color = Gold)
            conflict.needsMaterial.forEach { item ->
                Text("· $item", style = MaterialTheme.typography.bodySmall, color = InkSoft)
            }
        }
    }
}

@Composable
private fun ConflictSourceLine(source: ConflictSourceDto) {
    Column(modifier = Modifier.fillMaxWidth().padding(top = 4.dp)) {
        Text(
            text = "${source.paperTitle.ifBlank { source.paperId.ifBlank { "未知文献" } }} · ${SynthesisLabels.relationLabel(source.relation)} · ${SynthesisLabels.claimStatusLabel(source.status)}" +
                (if (source.passageId.isNotBlank()) " · 段落 ${source.passageId.take(8)}" else ""),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (source.quote.isNotBlank()) {
            Text(
                "“${source.quote}”",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun MatrixRowCard(
    row: ClaimRowDto,
    expanded: Boolean,
    onToggle: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.medium)
            .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(SynthesisLabels.relationLabel(row.relation), PrimarySoft, PrimaryDeep)
            Pill(
                SynthesisLabels.claimStatusLabel(row.status),
                if (row.status == "accepted") MossSoft else SurfaceAlt,
                if (row.status == "accepted") Moss else InkSoft,
            )
            if (row.sourceStatus.isNotBlank()) {
                val (container, content) = when (row.sourceStatus) {
                    "ok" -> MossSoft to Moss
                    "evidence_missing" -> GoldSoft to Gold
                    "anchor_out_of_range", "claim_stale" -> RustSoft to Rust
                    else -> SurfaceAlt to InkFaint
                }
                Pill(SynthesisLabels.sourceStatusLabel(row.sourceStatus), container, content)
            }
            Spacer(Modifier.weight(1f))
            if (row.confidence > 0.0) {
                Text(
                    "置信 ${(row.confidence.coerceIn(0.0, 1.0) * 100).toInt()}%",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Text("“${row.claimText}”", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            text = "章节 ${row.sectionKey.ifBlank { "—" }}" +
                row.sectionTitle.takeIf { it.isNotBlank() }?.let { "（$it）" }.orEmpty() +
                " · 第 ${row.blockIndex + 1} 段",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        if (!row.anchorInRange) {
            Spacer(Modifier.height(4.dp))
            TintedNote("锚点超出当前章节（原文段落可能已变化，需重新定位）", GoldSoft, InkSoft)
        }
        val evidence = row.evidence
        if (evidence != null) {
            Spacer(Modifier.height(6.dp))
            val line = SynthesisLabels.evidenceLine(evidence)
            if (line.isNotBlank()) {
                Text(line, style = MaterialTheme.typography.labelSmall, color = InkSoft)
            }
            Spacer(Modifier.height(6.dp))
            OutlinedButton(onClick = onToggle) {
                Text(if (expanded) "收起来源" else "查看来源", color = Primary)
            }
            if (expanded) {
                Spacer(Modifier.height(8.dp))
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(SurfaceAlt, RoundedCornerShape(8.dp))
                        .padding(10.dp),
                ) {
                    Text(
                        "段落 ${evidence.passageId.ifBlank { "—" }} · 来源 ${evidence.sourceType.orEmpty().ifBlank { "—" }}" +
                            evidence.cardId?.let { " · 证据卡 ${it.take(8)}" }.orEmpty(),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    if (evidence.passageText.isNotBlank()) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            evidence.passageText,
                            style = MaterialTheme.typography.bodySmall,
                            color = Ink,
                            maxLines = 8,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    evidence.quote?.takeIf { it.isNotBlank() }?.let { quote ->
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "摘录：“$quote”",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkSoft,
                            maxLines = 4,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    evidence.evidenceStatus?.takeIf { it.isNotBlank() }?.let { status ->
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "证据状态：${SynthesisLabels.evidenceStatusLabel(status)}",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkSoft,
                        )
                    }
                    if (evidence.linkedNoteIds.isNotEmpty()) {
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "关联笔记：${evidence.linkedNoteIds.joinToString("、") { it.take(8) }}",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkSoft,
                        )
                    }
                }
            }
        } else {
            Spacer(Modifier.height(6.dp))
            Text("未关联证据卡", style = MaterialTheme.typography.labelSmall, color = InkFaint)
        }
    }
}

@Composable
private fun SynthesisGraphBlock(synthesis: SynthesisUiState, callbacks: SynthesisCallbacks) {
    Spacer(Modifier.height(12.dp))
    Text("证据图谱", style = MaterialTheme.typography.labelMedium, color = InkSoft)
    if (synthesis.graphError != null) {
        Spacer(Modifier.height(6.dp))
        ErrorNotice(message = synthesis.graphError.orEmpty(), title = "证据图谱不可用", onRetry = callbacks.onRefreshMatrix)
    }
    val graph = synthesis.graph
    if (graph == null) {
        if (synthesis.graphLoading) {
            Spacer(Modifier.height(4.dp))
            Text("正在读取证据图谱…", style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        return
    }
    Spacer(Modifier.height(6.dp))
    TintedNote(SynthesisLabels.graphSummaryText(graph.summary), PrimarySoft, PrimaryDeep)
    Spacer(Modifier.height(6.dp))
    OutlinedButton(onClick = callbacks.onToggleGraph) {
        Text(if (synthesis.graphExpanded) "收起图详情" else "展开图详情", color = Primary)
    }
    if (synthesis.graphExpanded) {
        Spacer(Modifier.height(8.dp))
        graph.nodes.groupBy { it.type }.forEach { (type, nodes) ->
            Text(
                "${SynthesisLabels.graphNodeTypeLabel(type)} · ${nodes.size}",
                style = MaterialTheme.typography.labelMedium,
                color = InkSoft,
            )
            nodes.take(40).forEach { node: GraphNodeDto ->
                Text(
                    "· ${node.label.ifBlank { node.id.take(8) }}${if (node.status.isNotBlank()) "（${node.status}）" else ""}",
                    style = MaterialTheme.typography.bodySmall,
                    color = Ink,
                )
            }
            if (nodes.size > 40) {
                Text("  … 其余 ${nodes.size - 40} 个节点未展示", style = MaterialTheme.typography.labelSmall, color = Muted)
            }
            Spacer(Modifier.height(4.dp))
        }
        if (graph.edges.isNotEmpty()) {
            Text("连线 · ${graph.edges.size}", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            graph.edges.take(80).forEach { edge ->
                Text(
                    "· ${edge.from.take(8)} → ${edge.to.take(8)} · ${SynthesisLabels.graphEdgeKindLabel(edge.kind)}" +
                        edge.label.takeIf { it.isNotBlank() }?.let { "（$it）" }.orEmpty(),
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
            if (graph.edges.size > 80) {
                Text("  … 其余 ${graph.edges.size - 80} 条连线未展示", style = MaterialTheme.typography.labelSmall, color = Muted)
            }
        }
    }
}

// ── 2) 确定性重算 ──────────────────────────────────────────────────────────────

@Composable
fun SynthesisRecomputeSection(
    synthesis: SynthesisUiState,
    callbacks: SynthesisCallbacks,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    SectionCard {
        Text("确定性重算", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "本地确定性规则从段落中抽取数字、百分比、样本量与引用标记，与断言中的数值逐项比对；不上传正文，不调用模型。无法从原文核验的条目标记为「无法核验」。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = synthesis.recomputeSectionDraft,
            onValueChange = callbacks.onRecomputeSectionChange,
            label = { Text("章节键筛选（可选，留空=全部章节）") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = synthesis.recomputeBlockDraft,
            onValueChange = callbacks.onRecomputeBlockChange,
            label = { Text("段落序号筛选（可选，从 0 起）") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = callbacks.onRunRecompute, enabled = !synthesis.recomputeLoading) {
            Text(if (synthesis.recomputeLoading) "重算中…" else "运行确定性重算", color = Primary)
        }
        if (synthesis.recomputeError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(
                message = synthesis.recomputeError.orEmpty(),
                title = "确定性重算未完成",
                onRetry = callbacks.onRunRecompute,
            )
        }
        if (synthesis.recomputeNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(synthesis.recomputeNotice.orEmpty(), PrimarySoft, PrimaryDeep)
        }
        val result = synthesis.recompute
        if (result == null) {
            if (!synthesis.recomputeLoading) {
                Spacer(Modifier.height(8.dp))
                TintedNote("尚未运行重算。填写可选筛选后点击「运行确定性重算」。", GoldSoft, InkSoft)
            }
            return@SectionCard
        }
        Spacer(Modifier.height(8.dp))
        TintedNote(SynthesisLabels.recomputeSummaryText(result.summary), PrimarySoft, PrimaryDeep)
        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "生成于 ${result.generatedAt.ifBlank { "—" }}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = {
                copyToClipboard(context, clipboard, SynthesisLabels.recomputeReport(result), "已复制重算报告")
            }) { Text("复制重算报告", color = Primary) }
        }
        if (result.items.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            TintedNote("当前筛选下没有可重算的数值或引用条目。", GoldSoft, InkSoft)
        } else {
            result.items.forEach { item ->
                Spacer(Modifier.height(8.dp))
                RecomputeItemCard(item)
            }
        }
    }
}

private fun verdictColors(verdict: String): Pair<Color, Color> = when (verdict) {
    "match" -> MossSoft to Moss
    "mismatch" -> RustSoft to Rust
    else -> GoldSoft to Gold
}

@Composable
private fun RecomputeItemCard(item: RecomputeItemDto) {
    val (container, content) = verdictColors(item.verdict)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.medium)
            .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Pill(SynthesisLabels.verdictLabel(item.verdict), container, content)
            Pill(SynthesisLabels.recomputeKindLabel(item.kind), PrimarySoft, PrimaryDeep)
        }
        Spacer(Modifier.height(6.dp))
        Text(
            item.claim,
            style = MaterialTheme.typography.bodyMedium.copy(fontFamily = FontFamily.Monospace),
            color = Ink,
        )
        if (item.detail.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(item.detail, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        if (item.inputs.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("输入：${item.inputs.joinToString(" · ")}", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        val anchor = item.anchor
        if (anchor.sectionKey.isNotBlank() || anchor.paragraphIndex >= 0 || anchor.snippet.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "章节 ${anchor.sectionKey.ifBlank { "—" }} · 第 ${anchor.paragraphIndex + 1} 段" +
                    (if (anchor.snippet.isNotBlank()) " · “${anchor.snippet.take(120)}”" else ""),
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
        }
        item.source.paperTitle?.takeIf { it.isNotBlank() }?.let { title ->
            Spacer(Modifier.height(4.dp))
            Text(
                "来源：$title" +
                    (item.source.passageId?.takeIf { it.isNotBlank() }?.let { " · 来源段落 ${it.take(8)}" }.orEmpty()),
                style = MaterialTheme.typography.labelSmall,
                color = InkSoft,
            )
        }
    }
}

// ── 3) 研究工作台 · 研究地图快照 ──────────────────────────────────────────────

@Composable
fun SynthesisResearchMapSection(
    synthesis: SynthesisUiState,
    callbacks: SynthesisCallbacks,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    var pendingDelete by remember { mutableStateOf<ResearchMapMeta?>(null) }

    SectionCard {
        Text("研究工作台 · 研究地图快照", style = MaterialTheme.typography.titleSmall, color = Ink)
        Spacer(Modifier.height(4.dp))
        Text(
            "研究地图按主题聚合文献、立场、研究设计、方法、样本/人群、争议与研究缺口；可保存为快照并比较两份快照之间的结构差异。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = synthesis.mapLabelDraft,
            onValueChange = callbacks.onMapLabelChange,
            label = { Text("快照名称（可选，留空=未命名快照）") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(onClick = callbacks.onGenerateMap, enabled = !synthesis.mapLoading) {
                Text(if (synthesis.mapLoading) "生成中…" else "生成地图预览", color = Primary)
            }
            OutlinedButton(onClick = callbacks.onSaveMap, enabled = !synthesis.mapSaving) {
                Text(if (synthesis.mapSaving) "保存中…" else "保存快照", color = Primary)
            }
            OutlinedButton(onClick = callbacks.onReloadMaps, enabled = !synthesis.mapsLoading) {
                Text(if (synthesis.mapsLoading) "读取中…" else "刷新快照", color = Primary)
            }
        }
        if (synthesis.mapError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = synthesis.mapError.orEmpty(), title = "研究地图不可用", onRetry = callbacks.onGenerateMap)
        }
        if (synthesis.mapSaveError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = synthesis.mapSaveError.orEmpty(), title = "保存快照未完成", onRetry = callbacks.onSaveMap)
        }
        if (synthesis.mapNotice != null) {
            Spacer(Modifier.height(8.dp))
            TintedNote(synthesis.mapNotice.orEmpty(), MossSoft, Moss)
        }
        synthesis.mapPreview?.let { map ->
            Spacer(Modifier.height(10.dp))
            MapPreviewBlock(map = map) {
                copyToClipboard(context, clipboard, SynthesisLabels.mapJson(map), "已复制研究地图 JSON")
            }
        }

        Spacer(Modifier.height(16.dp))
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("研究地图快照", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            Text("共 ${synthesis.maps.size} 份", style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        if (synthesis.mapsError != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = synthesis.mapsError.orEmpty(), title = "研究地图快照不可用", onRetry = callbacks.onReloadMaps)
        }
        when {
            synthesis.mapsLoading && synthesis.maps.isEmpty() -> {
                Spacer(Modifier.height(6.dp))
                Text("正在读取研究地图快照…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }
            synthesis.maps.isEmpty() && synthesis.mapsLoaded -> {
                Spacer(Modifier.height(6.dp))
                TintedNote("还没有研究地图快照。点击「保存快照」把当前研究地图存入本机课题。", GoldSoft, InkSoft)
            }
            else -> {
                synthesis.maps.forEachIndexed { index, meta ->
                    Spacer(Modifier.height(8.dp))
                    SnapshotMetaCard(
                        meta = meta,
                        index = index,
                        deleting = synthesis.mapDeletingId == meta.id,
                        onOpen = { callbacks.onOpenMapDetail(meta.id) },
                        onDelete = { pendingDelete = meta },
                    )
                }
            }
        }

        if (synthesis.maps.size >= 1) {
            Spacer(Modifier.height(14.dp))
            Text("比较快照", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            Spacer(Modifier.height(4.dp))
            Text("起点快照", style = MaterialTheme.typography.labelSmall, color = Muted)
            SnapshotChipRow(
                maps = synthesis.maps,
                selected = synthesis.mapDiffFrom,
                onSelect = callbacks.onSelectDiffFrom,
            )
            Spacer(Modifier.height(4.dp))
            Text("终点快照", style = MaterialTheme.typography.labelSmall, color = Muted)
            SnapshotChipRow(
                maps = synthesis.maps,
                selected = synthesis.mapDiffTo,
                onSelect = callbacks.onSelectDiffTo,
            )
            Spacer(Modifier.height(6.dp))
            OutlinedButton(onClick = callbacks.onRunMapDiff, enabled = !synthesis.mapDiffLoading) {
                Text(if (synthesis.mapDiffLoading) "比较中…" else "比较所选快照", color = Primary)
            }
            if (synthesis.mapDiffError != null) {
                Spacer(Modifier.height(8.dp))
                ErrorNotice(message = synthesis.mapDiffError.orEmpty(), title = "快照比较未完成")
            }
            if (synthesis.mapDiffNotice != null) {
                Spacer(Modifier.height(8.dp))
                TintedNote(synthesis.mapDiffNotice.orEmpty(), PrimarySoft, PrimaryDeep)
            }
            synthesis.mapDiff?.let { diff ->
                Spacer(Modifier.height(8.dp))
                DiffBlock(diff = diff) {
                    copyToClipboard(context, clipboard, SynthesisLabels.diffReport(diff), "已复制差异摘要")
                }
            }
        }
    }

    synthesis.mapDetailId?.let { _ ->
        ResearchMapDetailDialog(
            snapshot = synthesis.mapDetail,
            loading = synthesis.mapDetailLoading,
            error = synthesis.mapDetailError,
            onClose = callbacks.onCloseMapDetail,
        )
    }
    pendingDelete?.let { meta ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除研究地图快照") },
            text = { Text("删除该研究地图快照？仅删除本机快照，不影响文献与证据。") },
            confirmButton = {
                TextButton(onClick = {
                    pendingDelete = null
                    callbacks.onDeleteMap(meta.id)
                }) { Text("删除", color = Rust) }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text("取消") } },
        )
    }
}

@Composable
private fun MapPreviewBlock(map: ResearchMapDto, onCopyJson: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        Text(
            "研究地图预览 · ${map.label.ifBlank { "未命名" }} · r${map.revision}",
            style = MaterialTheme.typography.labelMedium,
            color = Ink,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "生成于 ${map.generatedAt.ifBlank { "—" }} · ${map.schema}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        SynthesisLabels.mapCountsLines(map.counts).forEach { line ->
            Spacer(Modifier.height(2.dp))
            Text(line, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        Spacer(Modifier.height(6.dp))
        OutlinedButton(onClick = onCopyJson) { Text("复制地图 JSON", color = Primary) }

        if (map.topics.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("主题 · ${map.topics.size}", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            map.topics.forEach { topic ->
                Spacer(Modifier.height(6.dp))
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(Surface, RoundedCornerShape(8.dp))
                        .padding(10.dp),
                ) {
                    Text(topic.topic, style = MaterialTheme.typography.titleSmall, color = Ink)
                    Text(
                        "文献 ${topic.paperCount} · 已分析 ${topic.analyzed} · 待分析 ${topic.missingAnalysis}",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    Text(
                        "立场：支持 ${topic.stances.supports} · 混合 ${topic.stances.mixed} · 反驳 ${topic.stances.refutes} · 不明确 ${topic.stances.unclear}",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkSoft,
                    )
                    Text(
                        "证据 ${topic.evidenceCount} · 有效 ${topic.activeEvidence} · 断言 ${topic.claimCount}",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkSoft,
                    )
                    if (topic.designs.isNotEmpty()) {
                        Text("设计：${topic.designs.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                    if (topic.methods.isNotEmpty()) {
                        Text("方法：${topic.methods.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                    if (topic.populations.isNotEmpty()) {
                        Text("人群/样本：${topic.populations.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                    topic.papers.forEach { paper ->
                        Text(
                            "· ${paper.title.ifBlank { paper.paperId.take(8) }}${paper.year?.let { " ($it)" }.orEmpty()} · ${SynthesisLabels.stanceLabel(paper.stance)}" +
                                (if (paper.design.isNotBlank()) " · ${paper.design}" else ""),
                            style = MaterialTheme.typography.labelSmall,
                            color = InkSoft,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }
        if (map.methods.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("方法分布", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            map.methods.forEach { count -> MapCountLine(count) }
        }
        if (map.populations.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("人群/样本分布", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            map.populations.forEach { count -> MapCountLine(count) }
        }
        if (map.controversies.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("争议 · ${map.controversies.size} 条", style = MaterialTheme.typography.labelMedium, color = Rust)
            map.controversies.forEach { conflict ->
                Text(
                    "· “${conflict.claimText.ifBlank { conflict.summary }}” — " +
                        (conflict.summary.takeIf { it.isNotBlank() && it != conflict.claimText }
                            ?: SynthesisLabels.conflictKindLabel(conflict.kind)),
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (map.gaps.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("研究缺口 · ${map.gaps.size}", style = MaterialTheme.typography.labelMedium, color = Gold)
            map.gaps.forEach { gap -> GapLine(gap) }
        }
        if (map.evidenceGaps.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text("证据缺口 · ${map.evidenceGaps.size}", style = MaterialTheme.typography.labelMedium, color = Gold)
            map.evidenceGaps.forEach { gap -> GapLine(gap) }
        }
    }
}

@Composable
private fun MapCountLine(count: MapCountDto) {
    Text(
        "· ${count.name.ifBlank { "未标注" }} · ${count.count} 篇" +
            (if (count.paperIds.isNotEmpty()) {
                "（${count.paperIds.take(3).joinToString("、") { it.take(8) }}${if (count.paperIds.size > 3) " 等" else ""}）"
            } else {
                ""
            }),
        style = MaterialTheme.typography.bodySmall,
        color = InkSoft,
    )
}

@Composable
private fun GapLine(gap: MapGapDto) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Pill(SynthesisLabels.gapKindLabel(gap.kind), GoldSoft, Gold)
        Text(
            "${gap.topic.ifBlank { "—" }} · ${gap.detail}",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
    }
}

@Composable
private fun SnapshotChipRow(
    maps: List<ResearchMapMeta>,
    selected: String?,
    onSelect: (String?) -> Unit,
) {
    Row(
        modifier = Modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        maps.forEachIndexed { index, meta ->
            SelectChip(
                selected = meta.id == selected,
                label = SynthesisLabels.snapshotChipLabel(meta, index),
                onClick = { onSelect(if (meta.id == selected) null else meta.id) },
            )
        }
    }
}

@Composable
private fun SnapshotMetaCard(
    meta: ResearchMapMeta,
    index: Int,
    deleting: Boolean,
    onOpen: () -> Unit,
    onDelete: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.medium)
            .border(1.dp, LineSoft, MaterialTheme.shapes.medium)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "#${index + 1} ${SynthesisLabels.snapshotTitle(meta)}",
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Text(
                "r${meta.revision} · ${SynthesisLabels.shortHash(meta.contentHash)}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${formatUpdatedAt(meta.createdAt)} · 文献 ${meta.counts.papers} · 证据 ${meta.counts.evidence} · 断言 ${meta.counts.claims} · 材料 ${meta.counts.materials}",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpen, enabled = !deleting) { Text("查看", color = Primary) }
            OutlinedButton(onClick = onDelete, enabled = !deleting) {
                Text(if (deleting) "删除中…" else "删除", color = Rust)
            }
        }
    }
}

@Composable
private fun ResearchMapDetailDialog(
    snapshot: ResearchMapSnapshot?,
    loading: Boolean,
    error: String?,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("研究地图快照") },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                if (loading) {
                    Text("正在读取研究地图快照…", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                if (error != null) {
                    ErrorNotice(message = error, title = "研究地图快照不可用")
                }
                snapshot?.let { snap ->
                    Text(
                        "${snap.label.ifBlank { "未命名快照" }} · r${snap.revision}",
                        style = MaterialTheme.typography.titleSmall,
                        color = Ink,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "保存于 ${snap.createdAt.ifBlank { "—" }} · 哈希 ${SynthesisLabels.shortHash(snap.contentHash)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    Spacer(Modifier.height(6.dp))
                    val counts = snap.payload.counts.takeIf {
                        it.papers > 0 || it.claims > 0 || it.evidence > 0 || it.notes > 0
                    } ?: snap.counts
                    SynthesisLabels.mapCountsLines(counts).forEach { line ->
                        Text(line, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                    Spacer(Modifier.height(8.dp))
                    Text("主题 · ${snap.payload.topics.size}", style = MaterialTheme.typography.labelMedium, color = InkSoft)
                    snap.payload.topics.forEach { topic ->
                        Text(
                            "· ${topic.topic}（文献 ${topic.paperCount} · 立场 支持${topic.stances.supports}/混合${topic.stances.mixed}/反驳${topic.stances.refutes}/不明确${topic.stances.unclear}）",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkSoft,
                        )
                    }
                    if (snap.payload.gaps.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Text("研究缺口 · ${snap.payload.gaps.size}", style = MaterialTheme.typography.labelMedium, color = Gold)
                        snap.payload.gaps.forEach { gap -> GapLine(gap) }
                    }
                    if (snap.payload.evidenceGaps.isNotEmpty()) {
                        Spacer(Modifier.height(8.dp))
                        Text("证据缺口 · ${snap.payload.evidenceGaps.size}", style = MaterialTheme.typography.labelMedium, color = Gold)
                        snap.payload.evidenceGaps.forEach { gap -> GapLine(gap) }
                    }
                    Spacer(Modifier.height(8.dp))
                    OutlinedButton(onClick = {
                        copyToClipboard(context, clipboard, SynthesisLabels.mapJson(snap.payload), "已复制研究地图 JSON")
                    }) { Text("复制地图 JSON", color = Primary) }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("关闭", color = Pine) } },
    )
}

@Composable
private fun DiffBlock(diff: ResearchMapDiffDto, onCopy: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceAlt, RoundedCornerShape(10.dp))
            .padding(12.dp),
    ) {
        val summaryText = SynthesisLabels.diffSummaryText(diff.summary)
        if (summaryText.isNotBlank()) {
            TintedNote(summaryText, PrimarySoft, PrimaryDeep)
            Spacer(Modifier.height(6.dp))
        }
        if (diff.sameContent) {
            TintedNote("内容一致：两个快照的研究地图内容相同。", MossSoft, Moss)
            Spacer(Modifier.height(6.dp))
        }
        Text(
            "起点 ${SynthesisLabels.snapshotTitle(diff.from)} (r${diff.from.revision}) → 终点 ${SynthesisLabels.snapshotTitle(diff.to)} (r${diff.to.revision})",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (diff.topicsAdded.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("新增主题：${diff.topicsAdded.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = Moss)
        }
        if (diff.topicsRemoved.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("移除主题：${diff.topicsRemoved.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = Rust)
        }
        diff.topicChanges.forEach { change ->
            Spacer(Modifier.height(4.dp))
            Text(
                "· ${change.topic}（${SynthesisLabels.topicChangeLabel(change.change)}）",
                style = MaterialTheme.typography.bodySmall,
                color = Ink,
            )
            change.fields.forEach { field ->
                Text(
                    "    ${SynthesisLabels.diffFieldLabel(field.name)}：${SynthesisLabels.primitiveText(field.before)} → ${SynthesisLabels.primitiveText(field.after)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkSoft,
                )
            }
        }
        if (diff.methodsAdded.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("新增方法：${diff.methodsAdded.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = Moss)
        }
        if (diff.methodsRemoved.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("移除方法：${diff.methodsRemoved.joinToString("、")}", style = MaterialTheme.typography.bodySmall, color = Rust)
        }
        if (diff.gapsAdded.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text("新增缺口", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            diff.gapsAdded.forEach { gap ->
                Text(
                    "+ ${gap.topic} · ${gap.detail}（${SynthesisLabels.gapKindLabel(gap.kind)}）",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
        }
        if (diff.gapsRemoved.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text("移除缺口", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            diff.gapsRemoved.forEach { gap ->
                Text(
                    "- ${gap.topic} · ${gap.detail}（${SynthesisLabels.gapKindLabel(gap.kind)}）",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
        }
        if (diff.controversiesAdded.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text("新增争议", style = MaterialTheme.typography.labelMedium, color = Rust)
            diff.controversiesAdded.forEach { conflict ->
                Text(
                    "+ “${conflict.claimText.ifBlank { conflict.summary }}” — ${conflict.summary}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
        }
        if (diff.controversiesRemoved.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text("移除争议", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            diff.controversiesRemoved.forEach { conflict ->
                Text(
                    "- “${conflict.claimText.ifBlank { conflict.summary }}” — ${conflict.summary}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
        }
        if (diff.counts.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text("计数变化", style = MaterialTheme.typography.labelMedium, color = InkSoft)
            diff.counts.forEach { count ->
                Text(
                    "· ${SynthesisLabels.diffFieldLabel(count.name)}：${SynthesisLabels.primitiveText(count.before)} → ${SynthesisLabels.primitiveText(count.after)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        OutlinedButton(onClick = onCopy) { Text("复制差异摘要", color = Primary) }
    }
}

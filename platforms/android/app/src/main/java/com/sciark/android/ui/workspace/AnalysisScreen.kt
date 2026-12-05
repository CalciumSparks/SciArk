package com.sciark.android.ui.workspace

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.sciark.android.data.AnalysisLabel
import com.sciark.android.data.CoverageGap
import com.sciark.android.data.CoverageRow
import com.sciark.android.data.PaperAnalysis
import com.sciark.android.data.StoredAnalysis
import com.sciark.android.ui.AnalysisUiState
import com.sciark.android.ui.analysisAxisLabel
import com.sciark.android.ui.analysisConfidenceLabel
import com.sciark.android.ui.analysisDesignLabel
import com.sciark.android.ui.analysisEngineLabel
import com.sciark.android.ui.analysisEvidenceLabel
import com.sciark.android.ui.analysisGapKindLabel
import com.sciark.android.ui.analysisReplicabilityLabel
import com.sciark.android.ui.analysisSourceLabel
import com.sciark.android.ui.analysisStanceLabel
import com.sciark.android.ui.analysisTime
import com.sciark.android.ui.components.DetailRow
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.confidencePercent
import com.sciark.android.ui.coverageCountsLabel
import com.sciark.android.ui.coverageRowDesigns
import com.sciark.android.ui.coverageRowMeta
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/**
 * M8 AN-1 结构化论文分析与主题覆盖（只读）。
 *
 * 数据只来自 `analysis.list` / `analysis.coverage` / `analysis.get`：规则引擎在桌面端
 * 运行并保存，Android 只展示结果。覆盖报告是计数与缺口提示，不是系统综述、元分析，
 * 也不代表对全文结论的最终判定。
 */
@Composable
fun AnalysisScreen(
    state: AnalysisUiState,
    onRefresh: () -> Unit,
    onSelectPaper: (String) -> Unit,
) {
    SectionHeader(
        index = "M8",
        title = "结构化分析",
        description = "只读：规则运行、模型精修与保存由桌面端完成；这里查看已保存的分析与主题覆盖。",
    )
    Spacer(Modifier.height(10.dp))

    if (state.error != null && !state.loading) {
        ErrorNotice(
            message = state.error,
            onRetry = onRefresh,
            title = "读取结构化分析失败",
        )
        Spacer(Modifier.height(10.dp))
    }

    CoverageSummaryCard(state = state, onRefresh = onRefresh)

    if (state.coverageError != null) {
        Spacer(Modifier.height(10.dp))
        TintedNote(
            text = "覆盖报告暂不可用：${state.coverageError}",
            container = RustSoft,
            contentColor = Rust,
        )
    }

    Spacer(Modifier.height(12.dp))
    CoverageTableCard(state)
    Spacer(Modifier.height(12.dp))
    CoverageGapsCard(state)
    Spacer(Modifier.height(12.dp))
    AnalyzedPapersCard(state = state, onSelectPaper = onSelectPaper)
    Spacer(Modifier.height(12.dp))
    AnalysisDetailCard(state)

    Spacer(Modifier.height(12.dp))
    TintedNote(
        text = "只读页面：Android 不运行规则引擎、不保存分析、不调用模型；" +
            "覆盖计数来自题录/摘要的规则分类与已保存分析，引用与页码仍需回到原文核对。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun CoverageSummaryCard(state: AnalysisUiState, onRefresh: () -> Unit) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "主题覆盖",
                style = MaterialTheme.typography.titleMedium,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onRefresh, enabled = !state.loading) {
                Text(if (state.loading) "读取中…" else "刷新", style = MaterialTheme.typography.labelLarge)
            }
        }
        val report = state.coverage
        if (report != null) {
            Text(
                text = coverageCountsLabel(report),
                style = MaterialTheme.typography.bodyMedium,
                color = InkSoft,
            )
            Spacer(Modifier.height(3.dp))
            Text(
                text = "主题 ${report.rows.size} 个 · 缺口 ${report.gaps.size} 条 · " +
                    "生成于 ${analysisTime(report.generatedAt)}",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
            if (report.schema.isNotBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    text = "schema：${report.schema}",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        } else {
            NoteLine(
                when {
                    state.loading && !state.loaded -> "正在读取分析列表与覆盖报告…"
                    state.loaded -> "内核没有返回覆盖报告；文献库可能还没有题录。"
                    else -> "覆盖报告尚未读取。"
                },
            )
        }
        if (state.loading && state.loaded) {
            Spacer(Modifier.height(4.dp))
            NoteLine("正在刷新…")
        }
    }
}

@Composable
private fun CoverageTableCard(state: AnalysisUiState) {
    SectionCard {
        Text("主题覆盖表", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "按首个人工标签分组；未分析文献计入“不明确”与“未分析”。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        val rows = state.coverage?.rows.orEmpty()
        if (rows.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(if (state.loaded) "还没有可统计的主题。" else "覆盖表尚未读取。")
        } else {
            Spacer(Modifier.height(8.dp))
            rows.forEachIndexed { index, row ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                CoverageRowItem(row)
            }
        }
    }
}

@Composable
private fun CoverageRowItem(row: CoverageRow) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = row.topic.ifBlank { "未归类" },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = "${row.total.coerceAtLeast(0)} 篇",
                container = PineSoft,
                contentColor = PineDeep,
            )
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = coverageRowMeta(row),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = "设计：${coverageRowDesigns(row)}",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
    }
}

@Composable
private fun CoverageGapsCard(state: AnalysisUiState) {
    SectionCard {
        Text("覆盖缺口", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "由内核按主题汇总的提示，不是对研究质量的最终评价。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        val gaps = state.coverage?.gaps.orEmpty()
        if (gaps.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (state.coverage == null && state.loaded) {
                    "没有覆盖报告，无法列出缺口。"
                } else if (state.loaded) {
                    "当前报告没有标记覆盖缺口。"
                } else {
                    "缺口尚未读取。"
                },
            )
        } else {
            Spacer(Modifier.height(8.dp))
            gaps.forEachIndexed { index, gap ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 9.dp))
                }
                CoverageGapItem(gap)
            }
        }
    }
}

@Composable
private fun CoverageGapItem(gap: CoverageGap) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = gap.topic.ifBlank { "全部" },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            Pill(
                text = analysisGapKindLabel(gap.kind),
                container = gapContainer(gap.kind),
                contentColor = gapContent(gap.kind),
            )
        }
        if (gap.detail.isNotBlank()) {
            Spacer(Modifier.height(3.dp))
            Text(
                text = gap.detail,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
    }
}

@Composable
private fun AnalyzedPapersCard(state: AnalysisUiState, onSelectPaper: (String) -> Unit) {
    SectionCard {
        Text("已分析文献", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        Text(
            text = "按更新时间倒序，共 ${state.total.coerceAtLeast(0)} 篇有分析；点一行查看详情。",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (state.records.isEmpty()) {
            Spacer(Modifier.height(8.dp))
            NoteLine(
                if (state.loaded) {
                    "这个课题还没有已保存的结构化分析。"
                } else {
                    "分析列表尚未读取。"
                },
            )
        } else {
            Spacer(Modifier.height(8.dp))
            state.records.forEachIndexed { index, record ->
                if (index > 0) {
                    HorizontalDivider(color = Line, modifier = Modifier.padding(vertical = 10.dp))
                }
                AnalysisRecordRow(
                    record = record,
                    selected = record.paperId == state.selectedPaperId,
                    onSelect = { onSelectPaper(record.paperId) },
                )
            }
        }
    }
}

@Composable
private fun AnalysisRecordRow(
    record: StoredAnalysis,
    selected: Boolean,
    onSelect: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onSelect),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = record.paperTitle.ifBlank { record.paperId.take(8).ifBlank { "未知文献" } },
                style = MaterialTheme.typography.titleSmall,
                color = PineDeep,
                modifier = Modifier.weight(1f),
            )
            if (selected) {
                Pill(text = "已选中", container = PineSoft, contentColor = PineDeep)
            } else {
                Pill(
                    text = analysisStanceLabel(record.analysis.stance),
                    container = stanceContainer(record.analysis.stance),
                    contentColor = stanceContent(record.analysis.stance),
                )
            }
        }
        Spacer(Modifier.height(3.dp))
        Text(
            text = "${analysisDesignLabel(record.analysis.design)} · " +
                "${analysisConfidenceLabel(record.analysis.confidence)} · " +
                analysisTime(record.updatedAt),
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        if (record.paperId.isNotBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = "paperId：${record.paperId}",
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
        }
    }
}

@Composable
private fun AnalysisDetailCard(state: AnalysisUiState) {
    SectionCard {
        Text("分析详情", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Spacer(Modifier.height(3.dp))
        val selected = state.selected
        if (selected == null) {
            NoteLine(
                when {
                    state.loading -> "正在读取选中文献的分析…"
                    state.records.isEmpty() && state.loaded -> "选择一篇已分析文献后查看详情。"
                    state.loaded -> "还没有选中文献。"
                    else -> "分析详情尚未读取。"
                },
            )
            return@SectionCard
        }
        Text(
            text = selected.paperTitle.ifBlank { selected.paperId.ifBlank { "未知文献" } },
            style = MaterialTheme.typography.titleLarge,
            color = PineDeep,
        )
        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = analysisDesignLabel(selected.analysis.design),
                container = PineSoft,
                contentColor = PineDeep,
            )
            Spacer(Modifier.width(6.dp))
            Pill(
                text = analysisStanceLabel(selected.analysis.stance),
                container = stanceContainer(selected.analysis.stance),
                contentColor = stanceContent(selected.analysis.stance),
            )
            Spacer(Modifier.width(6.dp))
            Pill(
                text = analysisEngineLabel(selected.analysis.engine),
                container = GoldSoft,
                contentColor = Muted,
            )
        }
        Spacer(Modifier.height(10.dp))
        AnalysisFields(selected.analysis)
        Spacer(Modifier.height(4.dp))
        Text(
            text = "更新时间 ${analysisTime(selected.updatedAt)}",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
        Spacer(Modifier.height(12.dp))
        AnalysisLabelSection(selected.analysis.labels)
        BulletSection(
            title = "方法",
            items = selected.analysis.methods,
            empty = "分析没有记录方法。",
        )
        BulletSection(
            title = "发现",
            items = selected.analysis.findings,
            empty = "分析没有记录发现。",
        )
        BulletSection(
            title = "局限",
            items = selected.analysis.limitations,
            empty = "分析没有记录局限。",
        )
        Spacer(Modifier.height(12.dp))
        Text("缺失项（未报告）", style = MaterialTheme.typography.titleSmall, color = Rust)
        Spacer(Modifier.height(3.dp))
        if (selected.analysis.missing.isEmpty()) {
            NoteLine("分析未标记缺失项；这不代表字段已经完整核实。")
        } else {
            selected.analysis.missing.forEach { item ->
                Text(
                    text = "· $item",
                    style = MaterialTheme.typography.bodySmall,
                    color = Rust,
                    modifier = Modifier.padding(vertical = 2.dp),
                )
            }
        }
    }
}

@Composable
private fun AnalysisFields(analysis: PaperAnalysis) {
    DetailRow("研究问题", analysis.question.ifBlank { "未报告" })
    DetailRow("研究设计", analysisDesignLabel(analysis.design))
    DetailRow("方向", analysisStanceLabel(analysis.stance))
    DetailRow("样本", analysis.sample.ifBlank { "未报告" })
    DetailRow("证据等级", analysisEvidenceLabel(analysis.evidence))
    DetailRow("可复现性", analysisReplicabilityLabel(analysis.replicability))
    DetailRow("置信度", confidencePercent(analysis.confidence))
    DetailRow(
        "引擎",
        buildString {
            append(analysisEngineLabel(analysis.engine))
            if (analysis.model.isNotBlank()) append(" · ${analysis.model}")
        },
    )
}

@Composable
private fun AnalysisLabelSection(labels: List<AnalysisLabel>) {
    Spacer(Modifier.height(12.dp))
    Text("分类标签", style = MaterialTheme.typography.titleSmall, color = PineDeep)
    if (labels.isEmpty()) {
        Spacer(Modifier.height(3.dp))
        NoteLine("分析没有分类标签。")
        return
    }
    Spacer(Modifier.height(3.dp))
    labels.forEach { label ->
        Text(
            text = "${analysisAxisLabel(label.axis)} · " +
                "${label.label.ifBlank { "未标注" }} · " +
                "${confidencePercent(label.confidence)} · ${analysisSourceLabel(label.source)}",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
            modifier = Modifier.padding(vertical = 2.dp),
        )
    }
}

@Composable
private fun BulletSection(title: String, items: List<String>, empty: String) {
    Spacer(Modifier.height(12.dp))
    Text(title, style = MaterialTheme.typography.titleSmall, color = PineDeep)
    Spacer(Modifier.height(3.dp))
    if (items.isEmpty()) {
        NoteLine(empty)
    } else {
        items.forEach { item ->
            Text(
                text = "· $item",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
                modifier = Modifier.padding(vertical = 2.dp),
            )
        }
    }
}

private fun gapContainer(kind: String): Color = when (kind.trim().lowercase()) {
    "missing_analysis", "no_support" -> RustSoft
    else -> GoldSoft
}

private fun gapContent(kind: String): Color = when (kind.trim().lowercase()) {
    "missing_analysis", "no_support", "no_abstract" -> Rust
    else -> Muted
}

private fun stanceContainer(stance: String): Color = when (stance.trim().lowercase()) {
    "supports" -> PineSoft
    "refutes" -> RustSoft
    else -> GoldSoft
}

private fun stanceContent(stance: String): Color = when (stance.trim().lowercase()) {
    "supports" -> Pine
    "refutes" -> Rust
    else -> Muted
}

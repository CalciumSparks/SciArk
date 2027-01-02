package com.sciark.android.ui.companion

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectWorkspaceRules
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.MetricTile
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.QuickEntryCard
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.components.WindowsCompletionNote
import com.sciark.android.ui.theme.Beacon
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.BeaconSoft
import com.sciark.android.ui.theme.Ember
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Iris
import com.sciark.android.ui.theme.IrisSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt
import com.sciark.android.ui.theme.SurfaceRaised
import com.sciark.android.ui.theme.SurfaceSunk

/**
 * 01 案头：research-home. The research question and route come first, then a local task entry
 * (ResearchTrace-inspired: type what you want to do, a keyword table routes to a space), the
 * route stepper, real ledger metrics, quick entries and the project profile editor.
 */
@Composable
fun DeskScreen(
    state: CompanionUiState,
    libraryTotal: Int,
    onDeskChange: (DeskEditState) -> Unit,
    onSaveDesk: () -> Unit,
    onOpenSpace: (CompanionSpace) -> Unit,
    dataDir: String = "",
    onboardingFacts: OnboardingFacts = OnboardingFacts(),
    onboardingDismissed: Boolean = false,
    onDismissOnboarding: () -> Unit = {},
    onReopenOnboarding: () -> Unit = {},
) {
    val desk = state.desk
    var taskInput by remember { mutableStateOf("") }
    var taskError by remember { mutableStateOf<String?>(null) }
    val projectTitle = desk?.title?.takeIf { it.isNotBlank() }
        ?: state.project?.title
        ?: "未命名课题"
    val stage = desk?.stage ?: state.project?.stage ?: "question"
    val currentStep = routeStepForStage(stage)
    val activeEvidence = state.evidence.count { it.status == "active" }
    val pendingClaims = state.claims.count { it.status == "proposed" }

    fun runIntent(text: String) {
        val target = ResearchIntent.route(text)
        if (target == null) {
            taskError = ResearchIntent.UNRECOGNIZED_MESSAGE
        } else {
            taskError = null
            taskInput = ""
            onOpenSpace(target)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // ── 0.29 研究入门清单：真实读数驱动完成进度；重内容标注「在 Windows 完成」────────
        OnboardingChecklistCard(
            facts = onboardingFacts,
            dismissed = onboardingDismissed,
            onDismiss = onDismissOnboarding,
            onReopen = onReopenOnboarding,
            onOpenSpace = onOpenSpace,
        )

        // ── Welcome ────────────────────────────────────────────────────────────────
        Column {
            Text(
                "SCIARK · 案头 · 定题与进度",
                style = MaterialTheme.typography.labelMedium,
                color = BeaconDeep,
            )
            Spacer(Modifier.height(6.dp))
            Text(projectTitle, style = MaterialTheme.typography.headlineSmall, color = Ink)
            Spacer(Modifier.height(4.dp))
            Text(
                "从研究问题出发，沿着研究航线推进；每一步都能回到原文的一句证据。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
            Spacer(Modifier.height(6.dp))
            val projectFolder = state.project?.let { project ->
                ProjectWorkspaceRules.resolvedLabel(project, dataDir)
            } ?: if (dataDir.isNotBlank()) ProjectWorkspaceRules.defaultDirLabel(dataDir, state.projectId) else null
            if (projectFolder != null) {
                Text(
                    text = "项目文件夹：$projectFolder",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        // ── Local task entry (keyword routing, no model) ────────────────────────────
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(Surface, MaterialTheme.shapes.large)
                .border(1.dp, LineSoft, MaterialTheme.shapes.large)
                .padding(14.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    imageVector = SciArkIcons.Sparkle,
                    contentDescription = null,
                    tint = Iris,
                    modifier = Modifier.width(15.dp).height(15.dp),
                )
                Spacer(Modifier.width(6.dp))
                Text("今天想推进什么？", style = MaterialTheme.typography.titleSmall, color = Ink)
            }
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = taskInput,
                onValueChange = {
                    taskInput = it.take(120)
                    taskError = null
                },
                placeholder = { Text("例如：检索文献、摘录段落证据、提交前复核", style = MaterialTheme.typography.bodySmall) },
                singleLine = true,
                shape = MaterialTheme.shapes.medium,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = Primary,
                    unfocusedBorderColor = Line,
                    focusedContainerColor = SurfaceRaised,
                    unfocusedContainerColor = SurfaceRaised,
                    cursorColor = Primary,
                    focusedTextColor = Ink,
                    unfocusedTextColor = Ink,
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Button(
                    onClick = { runIntent(taskInput) },
                    enabled = taskInput.isNotBlank(),
                    shape = MaterialTheme.shapes.medium,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Primary,
                        contentColor = SurfaceRaised,
                        disabledContainerColor = SurfaceSunk,
                        disabledContentColor = Muted,
                    ),
                ) {
                    Text("执行", style = MaterialTheme.typography.labelLarge)
                }
                Spacer(Modifier.weight(1f))
                Text(
                    "本地规则识别 · 不调用模型",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
            if (taskError != null) {
                Spacer(Modifier.height(6.dp))
                Text(taskError!!, style = MaterialTheme.typography.bodySmall, color = Ember)
            }
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                ResearchIntent.suggestions.forEach { (label, space) ->
                    DeskSuggestionChip(label) {
                        taskInput = label
                        runIntent(label)
                    }
                }
            }
        }

        // ── Dynamic next-step cue (aligned with Desktop Meridian 4.0) ──────────────
        val nextCue: Triple<String, String, CompanionSpace> = when {
            libraryTotal == 0 -> Triple("建议下一步", "先去发现页检索文献、接入校园网或导入 PDF/RIS", CompanionSpace.DISCOVER)
            activeEvidence == 0 -> Triple("建议下一步", "已收录 $libraryTotal 篇文献，进入研读页摘录首张证据卡", CompanionSpace.READING)
            pendingClaims > 0 -> Triple("待裁决", "有 $pendingClaims 条断言—证据连接等待你的确认", CompanionSpace.SYNTHESIS)
            (state.review?.findings?.count { it.disposition == "pending" } ?: 0) > 0 -> {
                val open = state.review?.findings?.count { it.disposition == "pending" } ?: 0
                Triple("投稿前核查", "有 $open 条复核发现待处置，点击前往定位", CompanionSpace.REVIEW)
            }
            else -> Triple("继续推进", "证据链就绪，去成稿页审阅建议或修改段落", CompanionSpace.DRAFT)
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(PrimarySoft, MaterialTheme.shapes.large)
                .clickable { onOpenSpace(nextCue.third) }
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(nextCue.first, style = MaterialTheme.typography.labelSmall, color = PrimaryDeep)
                Text(nextCue.second, style = MaterialTheme.typography.bodySmall, color = Ink)
            }
            Icon(
                imageVector = SciArkIcons.ChevronRight,
                contentDescription = null,
                tint = PrimaryDeep,
                modifier = Modifier.width(18.dp).height(18.dp),
            )
        }

        // ── Research route stepper ────────────────────────────────────────────────
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(Surface, MaterialTheme.shapes.large)
                .border(1.dp, LineSoft, MaterialTheme.shapes.large)
                .padding(14.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("研究航线", style = MaterialTheme.typography.titleSmall, color = Ink)
                Spacer(Modifier.weight(1f))
                Text(
                    "当前阶段 · ${ProjectMetadata.stageLabel(stage)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = BeaconDeep,
                )
            }
            Spacer(Modifier.height(12.dp))
            Row(modifier = Modifier.fillMaxWidth()) {
                routeSpaces.forEach { space ->
                    val active = space == currentStep
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clickable { onOpenSpace(space) }
                            .padding(horizontal = 2.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(
                                    color = if (active) PrimarySoft else Color.Transparent,
                                    shape = RoundedCornerShape(10.dp),
                                )
                                .padding(vertical = 7.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = space.icon,
                                contentDescription = null,
                                tint = if (active) PrimaryDeep else InkFaint,
                                modifier = Modifier.width(19.dp).height(19.dp),
                            )
                        }
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = space.label,
                            style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.sp, letterSpacing = 0.sp),
                            color = if (active) PrimaryDeep else InkSoft,
                            textAlign = TextAlign.Center,
                            maxLines = 1,
                        )
                        Spacer(Modifier.height(3.dp))
                        Box(
                            modifier = Modifier
                                .width(if (active) 14.dp else 4.dp)
                                .height(3.dp)
                                .background(if (active) Beacon else LineSoft, RoundedCornerShape(2.dp)),
                        )
                    }
                }
            }
        }

        // ── Real ledger metrics ───────────────────────────────────────────────────
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MetricTile(
                label = "文献",
                value = libraryTotal.toString(),
                hint = "课题文献",
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "证据",
                value = state.evidence.size.toString(),
                hint = "有效 $activeEvidence",
                accent = Primary,
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "论证",
                value = state.claims.size.toString(),
                hint = "待确认 $pendingClaims",
                accent = BeaconDeep,
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "修订",
                value = state.revisions.size.toString(),
                hint = "已保存",
                modifier = Modifier.weight(1f),
            )
        }
        Text(
            text = "原文索引：" + if (state.index.loaded) {
                "${state.index.passages} 段 · ${state.index.vectors} 个向量"
            } else {
                "尚未读取"
            } + " · 复核问题在「提交前复核」中记录处理结果",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )

        // ── Next steps / common entries ──────────────────────────────────────────
        SectionHeader(index = "下一步", title = "常用入口")
        QuickEntryCard(
            icon = SciArkIcons.Search,
            title = "发现 · 检索与收入文献",
            description = "跨源检索、收入当前课题；PDF 预览标注、RIS 导入与校园浏览器也在这里。",
            onClick = { onOpenSpace(CompanionSpace.DISCOVER) },
        )
        QuickEntryCard(
            icon = SciArkIcons.Book,
            title = "研读 · 段落检索与证据卡",
            description = "在项目原文中找回段落，把可引用的摘录存成证据卡，并重新验证或清理。",
            onClick = { onOpenSpace(CompanionSpace.READING) },
        )
        QuickEntryCard(
            icon = SciArkIcons.Network,
            title = "综合 · 断言与论证",
            description = "对照原文，接受或拒绝断言—证据连接。",
            onClick = { onOpenSpace(CompanionSpace.SYNTHESIS) },
        )
        QuickEntryCard(
            icon = SciArkIcons.Pen,
            title = "成稿 · 结构化文稿与修订",
            description = "逐节编辑并自动保存，处理改写建议，查看或恢复修订历史。",
            onClick = { onOpenSpace(CompanionSpace.DRAFT) },
        )
        QuickEntryCard(
            icon = SciArkIcons.Review,
            title = "复核 · 提交前核查",
            description = "本地规则检查数字溯源、断言状态、绝对化表述与局限讨论，并记录处理结果。",
            onClick = { onOpenSpace(CompanionSpace.REVIEW) },
            accent = Moss,
        )
        QuickEntryCard(
            icon = SciArkIcons.Sliders,
            title = "模型与隐私 · TokenDance / BYOK / 本地 CLI 与预算",
            description = "选择 TokenDance 授权、BYOK 自填 API Key 或本地 CLI（仅 Windows）配置并管理每日 Token 预算；Android 只承担轻量 Copilot 请求。",
            onClick = { onOpenSpace(CompanionSpace.MODELS) },
            accent = Iris,
        )
        WindowsCompletionNote(
            "重负载仍留在 Windows：本地大模型（本地 ONNX 嵌入与版式推理）、长文生成、LaTeX 编译、计算任务与版式检测不在 Android 运行；Android 负责随身读、证据卡与轻量 Copilot。",
        )

        // ── Project profile ──────────────────────────────────────────────────────
        SectionHeader(index = "档案", title = "编辑项目元数据")
        if (desk == null) {
            TintedNote("正在读取项目档案…", BeaconSoft, InkSoft)
        } else {
            SectionCard {
                DeskField(
                    value = desk.title,
                    onChange = { onDeskChange(desk.copy(title = it)) },
                    label = "项目标题",
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
                DeskField(
                    value = desk.field,
                    onChange = { onDeskChange(desk.copy(field = it)) },
                    label = "研究领域",
                    singleLine = true,
                )
                Spacer(Modifier.height(8.dp))
                DeskField(
                    value = desk.question,
                    onChange = { onDeskChange(desk.copy(question = it)) },
                    label = "研究问题（≤2000 字）",
                    minLines = 3,
                )
                Spacer(Modifier.height(8.dp))
                DeskField(
                    value = desk.summary,
                    onChange = { onDeskChange(desk.copy(summary = it)) },
                    label = "一句话摘要 / 范围边界（≤4000 字）",
                    minLines = 3,
                )
                Spacer(Modifier.height(8.dp))
                DeskField(
                    value = desk.workspaceDir,
                    onChange = { onDeskChange(desk.copy(workspaceDir = it)) },
                    label = "项目文件夹（留空恢复默认目录）",
                    singleLine = true,
                )
                Spacer(Modifier.height(6.dp))
                TintedNote(
                    text = buildString {
                        append("项目文件夹用于导出文件、附件与任务产物；")
                        append(
                            if (dataDir.isNotBlank()) "数据库文件位于数据目录 $dataDir。"
                            else "数据库文件位于内核数据目录。",
                        )
                        append("留空保存会恢复默认目录（")
                        append(
                            if (dataDir.isNotBlank()) {
                                ProjectWorkspaceRules.defaultDirLabel(dataDir, state.projectId)
                            } else {
                                "<数据目录>/projects/${state.projectId}"
                            },
                        )
                        append("），旧文件不会自动搬移。")
                    },
                    container = BeaconSoft,
                    contentColor = InkSoft,
                )
                Spacer(Modifier.height(12.dp))
                Text("研究阶段", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ProjectMetadata.stages.forEach { option ->
                        SelectChip(
                            selected = desk.stage == option.value,
                            label = option.label,
                            onClick = { onDeskChange(desk.copy(stage = option.value)) },
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                Text("研究类型", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ProjectMetadata.researchTypes.forEach { option ->
                        SelectChip(
                            selected = desk.researchType == option.value,
                            label = option.label,
                            onClick = { onDeskChange(desk.copy(researchType = option.value)) },
                        )
                    }
                }
                if (state.deskError != null) {
                    Spacer(Modifier.height(10.dp))
                    ErrorNotice(message = state.deskError.orEmpty(), title = "项目档案未保存")
                }
                if (state.deskNotice != null) {
                    Spacer(Modifier.height(10.dp))
                    TintedNote(state.deskNotice.orEmpty(), com.sciark.android.ui.theme.MossSoft, Moss)
                }
                Spacer(Modifier.height(12.dp))
                PrimaryActionButton(
                    text = if (state.deskSaving) "保存中…" else "保存项目档案",
                    onClick = onSaveDesk,
                    enabled = !state.deskSaving,
                )
            }
        }
    }
}

private val routeSpaces: List<CompanionSpace> = listOf(
    CompanionSpace.DESK,
    CompanionSpace.DISCOVER,
    CompanionSpace.READING,
    CompanionSpace.SYNTHESIS,
    CompanionSpace.DRAFT,
    CompanionSpace.REVIEW,
)

@Composable
private fun DeskSuggestionChip(label: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(percent = 50)
    Row(
        modifier = Modifier
            .background(SurfaceAlt, shape)
            .border(1.dp, LineSoft, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.labelLarge.copy(fontSize = 12.sp), color = InkSoft)
    }
}

@Composable
private fun DeskField(
    value: String,
    onChange: (String) -> Unit,
    label: String,
    singleLine: Boolean = false,
    minLines: Int = 1,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        singleLine = singleLine,
        minLines = minLines,
        shape = MaterialTheme.shapes.medium,
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = Primary,
            unfocusedBorderColor = Line,
            focusedLabelColor = Primary,
            unfocusedLabelColor = InkFaint,
            cursorColor = Primary,
            focusedTextColor = Ink,
            unfocusedTextColor = Ink,
        ),
        modifier = Modifier.fillMaxWidth(),
    )
}

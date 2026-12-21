package com.sciark.android.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.BuildConfig
import com.sciark.android.data.PdfImportUiState
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.RisImportUiState
import com.sciark.android.data.Settings
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.CampusSessionUiState
import com.sciark.android.ui.AiUiState
import com.sciark.android.ui.CampusUiState
import com.sciark.android.ui.AnalysisUiState
import com.sciark.android.ui.EditorUiState
import com.sciark.android.ui.FullTextUiState
import com.sciark.android.ui.JobsUiState
import com.sciark.android.ui.LanUiState
import com.sciark.android.ui.TraceUiState
import com.sciark.android.ui.VcsUiState
import com.sciark.android.ui.LiteratureUiState
import com.sciark.android.ui.LongformUiState
import com.sciark.android.ui.PapersLibraryUiState
import com.sciark.android.ui.UpdateUiState
import com.sciark.android.ui.WorkspaceState
import com.sciark.android.data.WritingUiState
import com.sciark.android.ui.components.BackButton
import com.sciark.android.ui.components.DetailRow
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.OutlineRule
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Signal
import com.sciark.android.ui.theme.SignalDark

/**
 * 工作区壳：顶部项目上下文 + 阶段进度 + 模块导航 + 当前模块内容。
 * M1 只真正实现“概览”和“设置”，其他模块给出明确的能力边界，不提前实现桌面端逻辑。
 */
@Composable
fun WorkspaceScreen(
    workspace: WorkspaceState,
    coreLabel: String,
    settings: Settings,
    dataDir: String,
    literature: LiteratureUiState,
    library: PapersLibraryUiState,
    pdfImport: PdfImportUiState,
    risImport: RisImportUiState,
    pdfPreview: PdfPreviewUiState,
    pdfCallbacks: PdfCallbacks,
    risCallbacks: RisCallbacks,
    writing: WritingUiState,
    writingCallbacks: WritingCallbacks,
    jobs: JobsUiState,
    jobsCallbacks: JobsCallbacks,
    lan: LanUiState,
    lanCallbacks: LanCallbacks,
    trace: TraceUiState,
    onTraceRefresh: () -> Unit,
    fullText: FullTextUiState,
    onFullTextRefresh: () -> Unit,
    onFullTextSelect: (String) -> Unit,
    analysis: AnalysisUiState,
    onAnalysisRefresh: () -> Unit,
    onAnalysisSelect: (String) -> Unit,
    editor: EditorUiState,
    onEditorRefresh: () -> Unit,
    onEditorSelectDraft: (String) -> Unit,
    onEditorSelectSection: (String) -> Unit,
    vcs: VcsUiState,
    onVcsRefresh: () -> Unit,
    longform: LongformUiState,
    onLongformRefresh: () -> Unit,
    onSelectModule: (String) -> Unit,
    onBack: () -> Unit,
    onLiteratureQueryChange: (String) -> Unit,
    onToggleLiteratureSource: (String) -> Unit,
    onLiteratureLimitChange: (Int) -> Unit,
    onSearchLiterature: () -> Unit,
    onToggleLiteraturePaper: (Int) -> Unit,
    onToggleAllLiteraturePapers: () -> Unit,
    onImportSelectedPapers: () -> Unit,
    onRetryStoredPapers: () -> Unit,
    onRetryLiteratureSources: () -> Unit,
    onRetryCampusSources: () -> Unit,
    campus: CampusUiState,
    campusCallbacks: CampusCallbacks,
    campusSession: CampusSessionUiState,
    ai: AiUiState,
    onAiEditorChange: (AiSettingsEditor) -> Unit,
    onAiSave: () -> Unit,
    onAiReload: () -> Unit,
    onAiKeyDraftChange: (String) -> Unit,
    onAiSaveKey: () -> Unit,
    onAiClearKey: () -> Unit,
    onAiTest: () -> Unit,
    update: UpdateUiState,
    onUpdateDraftChange: (String) -> Unit,
    onUpdateSave: () -> Unit,
    onUpdateCheck: () -> Unit,
    onUpdateReload: () -> Unit,
) {
    val project = workspace.project
    val module = WorkModules.find(workspace.moduleId)

    Column(modifier = Modifier.fillMaxSize()) {
        SciArkTopBar(
            eyebrow = "WORKSPACE · ${project.field.ifBlank { "研究项目" }}",
            title = project.title,
            meta = "阶段 ${ProjectMetadata.stageLabel(project.stage)} · ${ProjectMetadata.researchTypeLabel(project.researchType)}",
            actions = { BackButton(label = "项目库", onClick = onBack) },
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = ScreenGutter)
                .padding(top = 20.dp, bottom = 28.dp),
        ) {
            StageProgress(project)
            Spacer(Modifier.height(16.dp))
            ModuleNav(selectedId = module.id, onSelect = onSelectModule)
            Spacer(Modifier.height(22.dp))
            ModuleBody(
                module = module,
                project = project,
                coreLabel = coreLabel,
                settings = settings,
                dataDir = dataDir,
                literature = literature,
                library = library,
                pdfImport = pdfImport,
                risImport = risImport,
                pdfPreview = pdfPreview,
                pdfCallbacks = pdfCallbacks,
                risCallbacks = risCallbacks,
                writing = writing,
                writingCallbacks = writingCallbacks,
                jobs = jobs,
                jobsCallbacks = jobsCallbacks,
                lan = lan,
                lanCallbacks = lanCallbacks,
                trace = trace,
                onTraceRefresh = onTraceRefresh,
                fullText = fullText,
                onFullTextRefresh = onFullTextRefresh,
                onFullTextSelect = onFullTextSelect,
                analysis = analysis,
                onAnalysisRefresh = onAnalysisRefresh,
                onAnalysisSelect = onAnalysisSelect,
                editor = editor,
                onEditorRefresh = onEditorRefresh,
                onEditorSelectDraft = onEditorSelectDraft,
                onEditorSelectSection = onEditorSelectSection,
                vcs = vcs,
                onVcsRefresh = onVcsRefresh,
                longform = longform,
                onLongformRefresh = onLongformRefresh,
                onLiteratureQueryChange = onLiteratureQueryChange,
                onToggleLiteratureSource = onToggleLiteratureSource,
                onLiteratureLimitChange = onLiteratureLimitChange,
                onSearchLiterature = onSearchLiterature,
                onToggleLiteraturePaper = onToggleLiteraturePaper,
                onToggleAllLiteraturePapers = onToggleAllLiteraturePapers,
                onImportSelectedPapers = onImportSelectedPapers,
                onRetryStoredPapers = onRetryStoredPapers,
                onRetryLiteratureSources = onRetryLiteratureSources,
                onRetryCampusSources = onRetryCampusSources,
                campus = campus,
                campusCallbacks = campusCallbacks,
                campusSession = campusSession,
                ai = ai,
                onAiEditorChange = onAiEditorChange,
                onAiSave = onAiSave,
                onAiReload = onAiReload,
                onAiKeyDraftChange = onAiKeyDraftChange,
                onAiSaveKey = onAiSaveKey,
                onAiClearKey = onAiClearKey,
                onAiTest = onAiTest,
                update = update,
                onUpdateDraftChange = onUpdateDraftChange,
                onUpdateSave = onUpdateSave,
                onUpdateCheck = onUpdateCheck,
                onUpdateReload = onUpdateReload,
            )
        }
    }
}

@Composable
private fun StageProgress(project: ProjectSummary) {
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "研究阶段",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = ProjectMetadata.stageLabel(project.stage),
                style = MaterialTheme.typography.labelLarge,
                color = Pine,
            )
        }
        Spacer(Modifier.height(8.dp))
        val index = ProjectMetadata.stageIndex(project.stage)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            ProjectMetadata.stages.forEachIndexed { i, _ ->
                val color = when {
                    project.stage == "done" -> Pine
                    index < 0 -> if (i == 0) Pine else Line
                    i < index -> Pine
                    i == index -> SignalDark
                    else -> Line
                }
                Box(
                    Modifier
                        .weight(1f)
                        .height(4.dp)
                        .background(color, RoundedCornerShape(percent = 50)),
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Row(Modifier.fillMaxWidth()) {
            ProjectMetadata.stages.forEach { stage ->
                Text(
                    text = stage.label,
                    style = MaterialTheme.typography.labelSmall,
                    color = if (stage.value == project.stage) Pine else Muted,
                    modifier = Modifier.weight(1f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@Composable
private fun ModuleNav(selectedId: String, onSelect: (String) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        WorkModules.all.forEach { module ->
            val selected = module.id == selectedId
            val shape = RoundedCornerShape(percent = 50)
            Row(
                modifier = Modifier
                    .clickable { onSelect(module.id) }
                    .background(if (selected) Pine else PaperRaised, shape)
                    .border(1.dp, if (selected) Pine else Line, shape)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = module.code,
                    style = MaterialTheme.typography.labelSmall,
                    color = if (selected) Signal else Muted,
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = module.shortTitle,
                    style = MaterialTheme.typography.labelLarge,
                    color = if (selected) PaperWhite else InkSoft,
                )
            }
        }
    }
}

@Composable
private fun ModuleBody(
    module: WorkModule,
    project: ProjectSummary,
    coreLabel: String,
    settings: Settings,
    dataDir: String,
    literature: LiteratureUiState,
    library: PapersLibraryUiState,
    pdfImport: PdfImportUiState,
    risImport: RisImportUiState,
    pdfPreview: PdfPreviewUiState,
    pdfCallbacks: PdfCallbacks,
    risCallbacks: RisCallbacks,
    writing: WritingUiState,
    writingCallbacks: WritingCallbacks,
    jobs: JobsUiState,
    jobsCallbacks: JobsCallbacks,
    lan: LanUiState,
    lanCallbacks: LanCallbacks,
    trace: TraceUiState,
    onTraceRefresh: () -> Unit,
    fullText: FullTextUiState,
    onFullTextRefresh: () -> Unit,
    onFullTextSelect: (String) -> Unit,
    analysis: AnalysisUiState,
    onAnalysisRefresh: () -> Unit,
    onAnalysisSelect: (String) -> Unit,
    editor: EditorUiState,
    onEditorRefresh: () -> Unit,
    onEditorSelectDraft: (String) -> Unit,
    onEditorSelectSection: (String) -> Unit,
    vcs: VcsUiState,
    onVcsRefresh: () -> Unit,
    longform: LongformUiState,
    onLongformRefresh: () -> Unit,
    onLiteratureQueryChange: (String) -> Unit,
    onToggleLiteratureSource: (String) -> Unit,
    onLiteratureLimitChange: (Int) -> Unit,
    onSearchLiterature: () -> Unit,
    onToggleLiteraturePaper: (Int) -> Unit,
    onToggleAllLiteraturePapers: () -> Unit,
    onImportSelectedPapers: () -> Unit,
    onRetryStoredPapers: () -> Unit,
    onRetryLiteratureSources: () -> Unit,
    onRetryCampusSources: () -> Unit,
    campus: CampusUiState,
    campusCallbacks: CampusCallbacks,
    campusSession: CampusSessionUiState,
    ai: AiUiState,
    onAiEditorChange: (AiSettingsEditor) -> Unit,
    onAiSave: () -> Unit,
    onAiReload: () -> Unit,
    onAiKeyDraftChange: (String) -> Unit,
    onAiSaveKey: () -> Unit,
    onAiClearKey: () -> Unit,
    onAiTest: () -> Unit,
    update: UpdateUiState,
    onUpdateDraftChange: (String) -> Unit,
    onUpdateSave: () -> Unit,
    onUpdateCheck: () -> Unit,
    onUpdateReload: () -> Unit,
) {
    when (module.id) {
        WorkModules.overview.id -> OverviewModule(project, coreLabel)
        WorkModules.settings.id -> SettingsModule(
            project = project,
            coreLabel = coreLabel,
            settings = settings,
            dataDir = dataDir,
            ai = ai,
            onAiEditorChange = onAiEditorChange,
            onAiSave = onAiSave,
            onAiReload = onAiReload,
            onAiKeyDraftChange = onAiKeyDraftChange,
            onAiSaveKey = onAiSaveKey,
            onAiClearKey = onAiClearKey,
            onAiTest = onAiTest,
            update = update,
            onUpdateDraftChange = onUpdateDraftChange,
            onUpdateSave = onUpdateSave,
            onUpdateCheck = onUpdateCheck,
            onUpdateReload = onUpdateReload,
        )
        WorkModules.literature.id -> LiteratureRadarScreen(
            project = project,
            literature = literature,
            library = library,
            pdfImport = pdfImport,
            risImport = risImport,
            pdfPreview = pdfPreview,
            coreLabel = coreLabel,
            pdfCallbacks = pdfCallbacks,
            risCallbacks = risCallbacks,
            onQueryChange = onLiteratureQueryChange,
            onToggleSource = onToggleLiteratureSource,
            onLimitChange = onLiteratureLimitChange,
            onSearch = onSearchLiterature,
            onTogglePaper = onToggleLiteraturePaper,
            onToggleAll = onToggleAllLiteraturePapers,
            onImport = onImportSelectedPapers,
            onRetryLibrary = onRetryStoredPapers,
            onRetrySources = onRetryLiteratureSources,
            onRetryCampusSources = onRetryCampusSources,
            campus = campus,
            campusCallbacks = campusCallbacks,
            session = campusSession,
        )

        WorkModules.writing.id -> WritingScreen(
            project = project,
            writing = writing,
            coreLabel = coreLabel,
            callbacks = writingCallbacks,
        )

        WorkModules.compute.id -> ComputeJobsScreen(
            project = project,
            jobs = jobs,
            callbacks = jobsCallbacks,
        )

        WorkModules.collaboration.id -> LanScreen(
            lan = lan,
            coreLabel = coreLabel,
            callbacks = lanCallbacks,
        )

        WorkModules.trace.id -> TraceScreen(
            trace = trace,
            onRefresh = onTraceRefresh,
        )

        WorkModules.fullText.id -> FullTextScreen(
            state = fullText,
            onRefresh = onFullTextRefresh,
            onSelectPaper = onFullTextSelect,
        )

        WorkModules.analysis.id -> AnalysisScreen(
            state = analysis,
            onRefresh = onAnalysisRefresh,
            onSelectPaper = onAnalysisSelect,
        )

        WorkModules.editor.id -> EditorScreen(
            state = editor,
            onRefresh = onEditorRefresh,
            onSelectDraft = onEditorSelectDraft,
            onSelectSection = onEditorSelectSection,
        )

        WorkModules.vcs.id -> VcsScreen(
            state = vcs,
            onRefresh = onVcsRefresh,
        )

        WorkModules.longform.id -> LongformScreen(
            state = longform,
            onRefresh = onLongformRefresh,
        )

        else -> PlannedModule(module)
    }
}

@Composable
private fun OverviewModule(project: ProjectSummary, coreLabel: String) {
    SectionHeader(
        index = "01",
        title = "研究问题",
        description = "项目档案的核心，用于校准后续所有模块",
    )
    Spacer(Modifier.height(10.dp))
    SectionCard {
        Text(
            text = project.question.ifBlank { "尚未填写研究问题" },
            style = MaterialTheme.typography.titleLarge,
            color = Ink,
        )
    }

    if (project.summary.isNotBlank()) {
        Spacer(Modifier.height(22.dp))
        SectionHeader(index = "02", title = "项目摘要")
        Spacer(Modifier.height(10.dp))
        SectionCard {
            Text(project.summary, style = MaterialTheme.typography.bodyMedium, color = InkSoft)
        }
    }

    Spacer(Modifier.height(22.dp))
    SectionHeader(index = "03", title = "档案信息")
    Spacer(Modifier.height(10.dp))
    SectionCard {
        DetailRow("研究领域", project.field.ifBlank { "未填写" })
        DetailRow("研究类型", ProjectMetadata.researchTypeLabel(project.researchType))
        DetailRow("当前阶段", ProjectMetadata.stageLabel(project.stage))
        DetailRow("最近更新", formatUpdatedAt(project.updatedAt))
        DetailRow("项目 ID", project.id)
        DetailRow("项目文件", project.filePath ?: "由共享内核管理（Android 端不直接读写）")
    }

    Spacer(Modifier.height(22.dp))
    SectionHeader(index = "04", title = "M2–M3 能力", description = "Android 原生客户端当前提供的范围")
    Spacer(Modifier.height(10.dp))
    SectionCard {
        Bullet("启动页最近项目、本地项目文件导入与新建项目")
        Bullet("文献雷达：数据源目录、跨源检索、逐源报告、收入当前课题")
        Bullet("本地文献库：收入后由 papers.list 读回总篇数与已存题录")
        Bullet("写作舱：草稿列表与读取、章节正文和 LaTeX 源码编辑、drafts.save 保存")
        Bullet("M3.2 写作：drafts.templates 模板新建、2 秒防抖自动保存、历史快照/恢复")
        Bullet("M3.2 引用：papers.list 选择文献，papers.bibtex 在光标处插入 \\cite 并合并参考文献")
        Bullet("M2.2 PDF：SAF 选择后复制进缓存，papers.importPdf 写入内核 attachments，列表显示真实 PDF 徽标")
        Bullet("M2.2 预览：papers.pdf 返回真实路径，Android PdfRenderer 渲染并翻页")
        Bullet("排版状态：读取 latex.status 并明确标注 Android 为桌面端专属，不伪造 PDF")
        Bullet("M4.2 计算任务：jobs.list / jobs.get 只读展示桌面端运行记录与日志尾部，不发起运行")
        Bullet("工作区模块导航；AI / 协作随后续内核接入")
        Spacer(Modifier.height(10.dp))
        Text(
            text = "当前内核来源：$coreLabel",
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }

    Spacer(Modifier.height(16.dp))
    NoteLine("项目数据由共享内核持有；Android 客户端不直接访问 SQLite。")
}

@Composable
private fun PlannedModule(module: WorkModule) {
    SectionHeader(
        index = module.code,
        title = module.title,
        description = module.description,
    )
    Spacer(Modifier.height(12.dp))
    SectionCard {
        Pill(module.status.label, GoldSoft, InkSoft)
        Spacer(Modifier.height(12.dp))
        Text("此模块尚未接入共享内核", style = MaterialTheme.typography.titleLarge, color = Ink)
        Spacer(Modifier.height(6.dp))
        Text(
            text = nextStep(module),
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
        )
        Spacer(Modifier.height(12.dp))
        OutlineRule()
        Spacer(Modifier.height(12.dp))
        Text(
            text = "能力发布以 native-core-v1 契约为准；Android 端不提前实现桌面端逻辑。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
    }

    Spacer(Modifier.height(16.dp))
    TintedNote(
        text = "如果你现在就需要该能力，请先在桌面端完成，或等待 M2–M4 里程碑的共享内核接口。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

private fun nextStep(module: WorkModule): String = when (module.id) {
    WorkModules.literature.id -> "M2 将提供文献检索、阅读笔记与证据矩阵；当前只保留导航入口。"
    WorkModules.writing.id -> "写作舱已接入 drafts.*、papers.bibtex 与 latex.status；Android M3.2 不编译、不渲染 PDF。"
    WorkModules.compute.id -> "M4.2 只读展示 jobs.list / jobs.get：任务在桌面端运行，Android 不创建、不运行、不取消。"
    WorkModules.assistant.id -> "研究助理尚未接入；模型密钥可在「设置 → AI」配置，只保存在本机 Android Keystore。"
    WorkModules.collaboration.id -> "协作与审阅将在后续里程碑提供；当前只保留导航入口。"
    WorkModules.trace.id -> "M6 只读展示 connector.registry 与 trace.timeline：不启动运行、不记录事件、不打开外部工具。"
    WorkModules.fullText.id -> "M7 只读展示 fulltext.capabilities / list / get / attempts：抓取、校验与归档在桌面端完成。"
    WorkModules.analysis.id -> "M8 只读展示 analysis.list / coverage / get：规则运行、模型精修与保存由桌面端完成。"
    WorkModules.editor.id -> "M9 只读展示 editor.diagnostics / listSuggestions / provenance：建议生成、接受/拒绝与正文写回由桌面端完成。"
    WorkModules.vcs.id -> "M10 只读展示 vcs.status / log / events：仓库初始化、提交、差异与恢复由桌面端完成。"
    WorkModules.longform.id -> "M11 只读展示 longform.get / progress / digests：蓝图生成、章节推进与摘要写入由桌面端完成。"
    else -> "该模块将在后续里程碑接入。"
}

@Composable
private fun SettingsModule(
    project: ProjectSummary,
    coreLabel: String,
    settings: Settings,
    dataDir: String,
    ai: AiUiState,
    onAiEditorChange: (AiSettingsEditor) -> Unit,
    onAiSave: () -> Unit,
    onAiReload: () -> Unit,
    onAiKeyDraftChange: (String) -> Unit,
    onAiSaveKey: () -> Unit,
    onAiClearKey: () -> Unit,
    onAiTest: () -> Unit,
    update: UpdateUiState,
    onUpdateDraftChange: (String) -> Unit,
    onUpdateSave: () -> Unit,
    onUpdateCheck: () -> Unit,
    onUpdateReload: () -> Unit,
) {
    SectionHeader(
        index = "M1",
        title = "设置",
        description = "内核级设置只读展示；M4.1 的 AI 设置可在下方编辑",
    )
    Spacer(Modifier.height(10.dp))
    SectionCard {
        DetailRow("内核来源", coreLabel)
        DetailRow("数据目录", dataDir.ifBlank { "由共享内核返回" })
        DetailRow("主题", "${settings.theme} · 浅色")
        DetailRow("语言", settings.locale)
        DetailRow("契约", "native-core-v1 · phase 1")
        DetailRow("写作舱", "LaTeX 源码 + 章节正文 · drafts.*")
        DetailRow("写作增强", "templates / versions / snapshot / restore · 2 秒自动保存")
        DetailRow("引用", "papers.list + papers.bibtex · 光标插入 \\cite")
        DetailRow("排版", "latex.status · Android 桌面端专属")
        DetailRow("PDF", "papers.importPdf / papers.pdf · SAF + PdfRenderer")
        DetailRow("计算任务", "jobs.list / jobs.get · 只读，任务在桌面端运行")
        DetailRow("项目文件", project.filePath ?: "未关联")
    }

    Spacer(Modifier.height(16.dp))
    AiSettingsSection(
        ai = ai,
        onEditorChange = onAiEditorChange,
        onSave = onAiSave,
        onReload = onAiReload,
        onBeginTokenDance = { null },
        onTest = onAiTest,
    )

    Spacer(Modifier.height(16.dp))
    UpdateSettingsSection(
        update = update,
        onDraftChange = onUpdateDraftChange,
        onSave = onUpdateSave,
        onCheck = onUpdateCheck,
        onReload = onUpdateReload,
    )

    Spacer(Modifier.height(16.dp))
    SectionCard {
        Text("关于本版本", style = MaterialTheme.typography.titleMedium, color = Ink)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "SciArk Android ${BuildConfig.VERSION_NAME} · M5.1 里程碑",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = "内核级设置仍为只读展示；M4.1 的 AI 设置可编辑，API Key 只保存在本机 Keystore。" +
                "M4.2 的计算任务只读：任务由桌面端运行。" +
                "M5.1 的更新检查只读发布清单，不下载、不安装。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
    }

    Spacer(Modifier.height(16.dp))
    TintedNote(
        text = "Android 客户端不直接读写项目数据库；文献检索由共享内核发起，AI 请求仅在用户触发时由客户端直连已配置的服务地址。",
        container = PineSoft,
        contentColor = PineDeep,
    )
}

@Composable
private fun Bullet(text: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text("·", style = MaterialTheme.typography.labelMedium, color = SignalDark)
        Spacer(Modifier.width(10.dp))
        Text(text, style = MaterialTheme.typography.bodyMedium, color = InkSoft)
    }
}

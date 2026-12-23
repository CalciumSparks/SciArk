package com.sciark.android.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import android.content.Context
import com.sciark.android.data.AiChatMessage
import com.sciark.android.data.AiClient
import com.sciark.android.data.AiClientException
import com.sciark.android.data.AiChatResult
import com.sciark.android.data.AiPreparedTask
import com.sciark.android.data.AiVerifyResult
import com.sciark.android.data.AiKeyBinding
import com.sciark.android.data.AiKeyException
import com.sciark.android.data.AiKeyStore
import com.sciark.android.data.TokenDanceOAuth
import com.sciark.android.data.AiRefinement
import com.sciark.android.data.AiRefinementException
import com.sciark.android.data.AiSettings
import com.sciark.android.data.AiTaskContracts
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.AiUsage
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.AnnotationColors
import com.sciark.android.data.AnnotationExport
import com.sciark.android.data.AnnotationGeometry
import com.sciark.android.data.AnnotationHistory
import com.sciark.android.data.AnnotationKind
import com.sciark.android.data.AnnotationTools
import com.sciark.android.data.Bibliography
import com.sciark.android.data.BibliographyEntry
import com.sciark.android.data.BibliographyUiState
import com.sciark.android.data.BootstrapResult
import com.sciark.android.data.AutosaveUiState
import com.sciark.android.data.CampusCalibrationResult
import com.sciark.android.data.CampusConfirmOutcome
import com.sciark.android.data.CampusExtractResult
import com.sciark.android.data.CampusLinks
import com.sciark.android.data.CampusLoginEntry
import com.sciark.android.data.CampusOriginAllowlist
import com.sciark.android.data.CampusPageBridge
import com.sciark.android.data.CampusPageProbe
import com.sciark.android.data.CampusPageSchema
import com.sciark.android.data.CampusProposePageSchemaResult
import com.sciark.android.data.CampusSchoolSelection
import com.sciark.android.data.CampusSchoolSummary
import com.sciark.android.data.CampusSessionRecord
import com.sciark.android.data.CampusSessionRules
import com.sciark.android.data.CampusSessionState
import com.sciark.android.data.CampusSessionStore
import com.sciark.android.data.CampusSessionUiState
import com.sciark.android.data.CampusSource
import com.sciark.android.data.CampusWebSession
import com.sciark.android.data.CitationNode
import com.sciark.android.data.CitationNodes
import com.sciark.android.data.CitationText
import com.sciark.android.data.ComputeJob
import com.sciark.android.data.CoreAvailability
import com.sciark.android.data.CoreContract
import com.sciark.android.data.CoreException
import com.sciark.android.data.DiscoveryReport
import com.sciark.android.data.DraftDocument
import com.sciark.android.data.DraftEditorMode
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.DraftSummary
import com.sciark.android.data.DraftTemplate
import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.LiteratureExpandPlan
import com.sciark.android.data.LiteratureRankPlan
import com.sciark.android.data.LiteratureSearchResult
import com.sciark.android.data.LiteratureSmartSearch
import com.sciark.android.data.LiteratureSourceContribution
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.PaperRecord
import com.sciark.android.data.RankedPaper
import com.sciark.android.data.RedactionRules
import com.sciark.android.data.SourceReport
import com.sciark.android.data.LiteratureSource
import com.sciark.android.data.LongformBlueprint
import com.sciark.android.data.LongformDigest
import com.sciark.android.data.LongformProgress
import com.sciark.android.data.NewProjectDraft
import com.sciark.android.data.PaperAnnotation
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.PdfImportUiState
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.data.ProvenanceResult
import com.sciark.android.data.VcsCommitEntry
import com.sciark.android.data.VcsEvent
import com.sciark.android.data.VcsStatus
import com.sciark.android.data.ProjectRepository
import com.sciark.android.data.ProjectFileImport
import com.sciark.android.data.ReleaseAsset
import com.sciark.android.data.UpdateDownloadException
import com.sciark.android.data.UpdateDownloadRules
import com.sciark.android.data.UpdateDownloader
import com.sciark.android.data.UpdateRules
import com.sciark.android.BuildConfig
import com.sciark.android.data.LanAndroidStores
import com.sciark.android.data.LanAuditEvent
import com.sciark.android.data.LanBeacon
import com.sciark.android.data.LanContract
import com.sciark.android.data.LanDiscoveryController
import com.sciark.android.data.LanGrant
import com.sciark.android.data.LanGrantView
import com.sciark.android.data.LanLocalIdentity
import com.sciark.android.data.LanPairAccount
import com.sciark.android.data.LanPairing
import com.sciark.android.data.LanPairingService
import com.sciark.android.data.LanPeer
import com.sciark.android.data.LanPeerClient
import com.sciark.android.data.LanPeerException
import com.sciark.android.data.LanPeerRegistry
import com.sciark.android.data.LanStorageException
import com.sciark.android.data.LanSummary
import com.sciark.android.data.LanSummaryService
import com.sciark.android.data.LanUdpTransport
import com.sciark.android.data.LanVaultException
import com.sciark.android.data.AndroidLanUdpTransport
import com.sciark.android.data.ConnectorSpec
import com.sciark.android.data.CoverageReport
import com.sciark.android.data.FullTextAttempt
import com.sciark.android.data.FullTextRecord
import com.sciark.android.data.FullTextSourceCapability
import com.sciark.android.data.StoredAnalysis
import com.sciark.android.data.TraceEntry
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.RisFiles
import com.sciark.android.data.RisImportOutcome
import com.sciark.android.data.RisImportUiState
import com.sciark.android.data.Settings
import com.sciark.android.data.StoredPaper
import com.sciark.android.data.Typesetting
import com.sciark.android.data.WritingAutosave
import com.sciark.android.data.WritingDrafts
import com.sciark.android.data.WritingHistory
import com.sciark.android.data.WritingTemplates
import com.sciark.android.data.WritingUiState
import com.sciark.android.typeset.NativeTypeset
import com.sciark.android.typeset.PdfTypesetter
import com.sciark.android.typeset.TypesetBuilder
import com.sciark.android.typeset.TypesetOptions
import com.sciark.android.ui.workspace.WorkModules
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import java.io.File

/** 学校检索防抖；与 legacy desktop 端保持一致，避免每次按键都打内核。 */
private const val CAMPUS_SEARCH_DEBOUNCE_MS: Long = 350L

/** M4.1 密钥库不可用时的中文提示：绝不退化为明文保存。 */
private const val AI_KEY_UNAVAILABLE =
    "系统密钥库（Android Keystore）不可用，无法安全保存 AI 密钥；为避免泄露，不会改用明文保存。"

/** Legacy AI settings use one logical profile id; keys stay bound to its saved origin as well. */
private const val LEGACY_AI_PROFILE_ID = "legacy-ai"

/** M4.3 账号标签邮箱：与 `lan.saveAccount` 的校验规则一致。 */
private val EMAIL_PATTERN = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")

/**
 * 启动 → 新建 → 工作区 三段式导航。
 * 状态全部在这里聚合并以单一 StateFlow 暴露，Compose 只做无状态渲染。
 */
class AppViewModel(
    private val repository: ProjectRepository = ProjectRepository(),
    /** M2.3.0 本机会话存储；为空时（单测/预览）会话只存在内存里。 */
    private val campusSessionStore: CampusSessionStore? = null,
    /** M4.1 AI 密钥：只写 Android Keystore；为空时（单测/预览）不提供密钥能力。 */
    private val aiKeyStore: AiKeyStore? = null,
    /** M4.1 OpenAI 兼容客户端；可注入以便测试。 */
    private val aiClient: AiClient = AiClient(),
    /** M4.3 局域网协作：本地身份缓存、配对元数据与 Keystore 保管；为空时（预览）只展示空状态。 */
    private val lanStores: LanAndroidStores? = null,
    private val lanClient: LanPeerClient = LanPeerClient(),
    private val lanTransport: LanUdpTransport = AndroidLanUdpTransport(),
    /** 0.24：更新包下载器；可注入以便测试。 */
    private val updateDownloader: UpdateDownloader = UpdateDownloader(),
    /** 0.24：应用私有缓存目录（applicationContext.cacheDir），用于暂存已校验的更新包；为空时（单测/预览）不提供下载。 */
    private val updateCacheDir: File? = null,
) : ViewModel() {

    /**
     * 冷启动时的会话展示：先按 8 小时窗口判过期，再交给界面。
     *
     * 记录本身不改写：打开应用只是「看到」过期，重新登录仍由用户显式触发。
     */
    private fun initialCampusSession(): CampusSessionUiState {
        val stored = campusSessionStore?.load() ?: CampusSessionRecord()
        val effective = CampusSessionRules.expireIfStale(stored, CampusPageBridge.nowIso())
        return CampusSessionUiState(
            record = effective,
            loaded = true,
            message = if (effective.state == CampusSessionState.EXPIRED && effective.lastCheckedAt.isNotBlank()) {
                CampusSessionRules.staleMessage(effective.origin, stored.lastCheckedAt)
            } else {
                null
            },
        )
    }
    /** Aggregated literature search: pending free/AI state while the campus browser runs. */
    private data class PendingLiteratureAggregation(
        val token: Int,
        val projectId: String,
        val query: String,
        val smart: Boolean,
        val limit: Int,
        val plan: LiteratureExpandPlan,
        val freeRecords: List<PaperRecord>,
        val freeReports: List<SourceReport>,
        /** 0.23：免费来源在每次 literature.search 中返回的来源贡献，按 source 合并累加。 */
        val contributions: List<LiteratureSourceContribution>,
        val totalBeforeDedupe: Int,
        val notes: List<String>,
        val modelExpandUsed: Boolean,
        val profile: ModelProfile?,
    )

    private data class CampusBatchState(
        val query: String,
        val plan: LiteratureExpandPlan,
        val sourceIds: List<String>,
        var index: Int = 0,
        val records: MutableList<PaperRecord> = mutableListOf(),
        val reports: MutableList<SourceReport> = mutableListOf(),
        var stepStartedAt: Long = System.currentTimeMillis(),
    )

    private var pendingLiteratureAggregation: PendingLiteratureAggregation? = null
    private var campusBatch: CampusBatchState? = null
    private var campusAutoRequestCounter: Int = 0

    private val _state = MutableStateFlow(
        AppUiState(
            coreLabel = repository.coreLabel,
            campusSession = initialCampusSession(),
        ),
    )
    val state: StateFlow<AppUiState> = _state.asStateFlow()

    /** 只接受最后一次 `papers.list` 请求的结果，避免切项目时旧响应覆盖新状态。 */
    private var libraryLoadToken: Int = 0

    /** 草稿列表与草稿读取共用令牌：切换项目/草稿后忽略过期响应。 */
    private var writingLoadToken: Int = 0

    /** `latex.status` 是全局能力探测；重试后忽略旧响应。 */
    private var typesetLoadToken: Int = 0

    /** `papers.pdf` 预览路径读取；关闭/切换后忽略过期响应。 */
    private var pdfLoadToken: Int = 0

    /** M3.3 PDF 标注：与预览文本同源的响应令牌，避免关闭/换页后旧响应回写。 */
    private var annotationLoadToken: Int = 0

    /** M3.4 标注撤销/重做栈：只保存 id 与写回内容，打开/关闭预览时清空。 */
    private val annotationHistory = AnnotationHistory()

    /** 2 秒防抖自动保存任务；每次编辑重置，恢复/手动保存/切换草稿时取消。 */
    private var autosaveJob: Job? = null

    /** 自动保存令牌：取消的旧任务即使已经越过 delay，也不再写入。 */
    private var autosaveToken: Int = 0

    private var templatesLoadToken: Int = 0

    private var versionsLoadToken: Int = 0

    private var citationsLoadToken: Int = 0
    // 结构化引用节点与 \cite 面板的文献列表各用独立令牌，避免互相取消加载。
    private var citationNodesLoadToken: Int = 0

    /** M3.4 参考文献/重新编号共用的响应令牌。 */
    private var bibliographyLoadToken: Int = 0

    /** M2.4 学校检索：输入防抖任务与响应令牌。 */
    private var campusSearchJob: Job? = null
    private var campusSearchToken: Int = 0
    private var campusSelectedToken: Int = 0

    /** M2.5 页面结构规则列表的响应令牌。 */
    private var campusSchemasToken: Int = 0

    /** M4.2：计算任务列表的加载令牌，避免换项目后旧响应覆盖新项目。 */
    private var jobsToken: Int = 0

    /** M4.3：协作页列表与摘要的响应令牌。 */
    private var lanLoadToken: Int = 0
    private var traceLoadToken: Int = 0

    /** M7：全文能力与记录的加载令牌，避免换项目后旧响应覆盖新项目。 */
    private var fullTextLoadToken: Int = 0

    /** M8：结构化分析与覆盖报告的加载令牌，避免换项目后旧响应覆盖新项目。 */
    private var analysisLoadToken: Int = 0

    /** M9：写作诊断整体加载（草稿 + 诊断 + 建议 + 溯源）的响应令牌。 */
    private var editorLoadToken: Int = 0

    /** M9：切章节时单次诊断请求的响应令牌，避免旧章节结果回写。 */
    private var editorSectionToken: Int = 0

    /** M10：版本历史（status + log + events）整体加载的响应令牌。 */
    private var vcsLoadToken: Int = 0

    /** M11：长文规划（get + progress + digests）整体加载的响应令牌。 */
    private var longformLoadToken: Int = 0
    private var lanSummaryToken: Int = 0

    /** 0.22: stale search / import / AI responses are dropped after a project switch. */
    private var literatureToken: Int = 0
    private var importToken: Int = 0
    private var campusAiToken: Int = 0
    /** Back requested while an autosave is still running: leave only after a clean save. */
    private var leaveAfterSave: Boolean = false

    /** M4.3：发现结果按 deviceId 去重并在 15 秒后过期；只在协作页前台时运行。 */
    private val lanPeerRegistry = LanPeerRegistry()
    private var lanDiscovery: LanDiscoveryController? = null

    /** 本机身份的本地缓存；广播需要同步读取，不能等内核返回。 */
    private var lanLocalIdentity: LanLocalIdentity = LanLocalIdentity()

    init {
        lanLocalIdentity = lanStores?.identity?.load() ?: LanLocalIdentity()
        refresh()
        loadAiSettings()
        loadUpdateSettings()
    }

    fun refresh() {
        _state.value = _state.value.copy(
            launch = _state.value.launch.copy(loading = true, error = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.bootstrap() }
            }.onSuccess(::applyBootstrap)
                .onFailure { failure ->
                    _state.value = _state.value.copy(
                        launch = _state.value.launch.copy(
                            loading = false,
                            error = describe(failure),
                        ),
                    )
                }
        }
    }

    private fun bumpProjectGenerations() {
        literatureToken += 1
        importToken += 1
        campusAiToken += 1
        libraryLoadToken += 1
        writingLoadToken += 1
        pdfLoadToken += 1
        annotationLoadToken += 1
        versionsLoadToken += 1
        citationsLoadToken += 1
        citationNodesLoadToken += 1
        bibliographyLoadToken += 1
        jobsToken += 1
        lanLoadToken += 1
        lanSummaryToken += 1
        traceLoadToken += 1
        fullTextLoadToken += 1
        analysisLoadToken += 1
        editorLoadToken += 1
        editorSectionToken += 1
        vcsLoadToken += 1
        longformLoadToken += 1
    }

    /** Single reset path for project switching/creation: every project-scoped slice is replaced. */
    private fun enterProjectState(
        current: AppUiState,
        project: ProjectSummary,
        notice: String? = current.notice,
    ): AppUiState {
        val typeset = current.writing.typeset
        val templates = current.writing.templates.copy(open = false, error = null)
        return current.copy(
            workspace = WorkspaceState(project = project, moduleId = WorkModules.overview.id),
            newProjectOpen = false,
            campusBrowser = null,
            literature = current.literature.copy(
                query = "",
                selectedSourceIds = current.literature.selectedSourceIds,
                searching = false,
                result = null,
                selectedIndexes = emptySet(),
                error = null,
                importing = false,
                importError = null,
                importNotice = null,
                reportExporting = false,
                reportExportNotice = null,
                reportExportJson = null,
            ),
            library = PapersLibraryUiState(projectId = project.id),
            pdfImport = PdfImportUiState(),
            risImport = RisImportUiState(),
            pdfPreview = PdfPreviewUiState(),
            writing = WritingUiState(projectId = project.id, typeset = typeset, templates = templates),
            jobs = JobsUiState(projectId = project.id),
            fullText = FullTextUiState(projectId = project.id),
            analysis = AnalysisUiState(projectId = project.id),
            editor = EditorUiState(projectId = project.id),
            vcs = VcsUiState(projectId = project.id),
            longform = LongformUiState(projectId = project.id),
            campus = current.campus.copy(
                schoolQuery = "",
                searching = false,
                searched = false,
                total = 0,
                schools = emptyList(),
                searchError = null,
                applyError = null,
                clearConfirmOpen = false,
                clearError = null,
            ),
            notice = notice,
        )
    }

    fun openProject(project: ProjectSummary) {
        cancelAutosave()
        leaveAfterSave = false
        bumpProjectGenerations()
        _state.value = enterProjectState(_state.value, project)
        loadStoredPapers(project.id)
        loadDrafts(project.id)
        loadTypesetStatus()
    }

    /** Called by the companion after projects.update so the workspace title/meta and launcher list stay in sync. */
    fun replaceProject(project: ProjectSummary) {
        val current = _state.value
        val workspace = current.workspace ?: return
        if (workspace.project.id != project.id) return
        val projects = current.launch.projects
            .map { if (it.id == project.id) project else it }
            .distinctBy { it.id }
            .sortedByDescending { it.updatedAt }
        _state.value = current.copy(
            workspace = workspace.copy(project = project),
            launch = current.launch.copy(projects = projects),
        )
    }

    fun openProjectById(id: String, fallback: ProjectSummary? = null) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.openProject(id) }
            }.onSuccess { project ->
                openProject(project)
            }.onFailure { failure ->
                if (fallback != null) {
                    openProject(fallback)
                } else {
                    _state.value = _state.value.copy(notice = describe(failure))
                }
            }
        }
    }

    /** 本项目文件是 SciArk 项目 JSON（ProjectSummary 形状）：限 512 KiB，在工作线程解析。 */
    fun openProjectFile(content: String) {
        viewModelScope.launch {
            val project = try {
                withContext(Dispatchers.IO) { ProjectFileImport.decode(content) }
            } catch (failure: Exception) {
                _state.value = _state.value.copy(
                    notice = failure.message ?: "无法读取项目文件：不是有效的 SciArk 项目 JSON",
                )
                return@launch
            }
            val opened = runCatching {
                withContext(Dispatchers.IO) { repository.openProject(project.id) }
            }
            if (opened.isFailure) {
                // 外部项目文件可能来自其他设备，DemoCore 里没有对应记录；以文件内容为准进入工作区。
                _state.value = _state.value.copy(
                    notice = "已打开项目文件「${project.title}」（内存预览，未写入项目库）",
                )
            } else {
                _state.value = _state.value.copy(notice = null)
            }
            openProject(project)
        }
    }

    fun createProject(draft: NewProjectDraft) {
        _state.value = _state.value.copy(creating = true, notice = null)
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.createProject(draft) }
            }.onSuccess { project ->
                val current = _state.value
                val projects = (current.launch.projects + project)
                    .distinctBy { it.id }
                    .sortedByDescending { it.updatedAt }
                cancelAutosave()
                leaveAfterSave = false
                bumpProjectGenerations()
                val base = current.copy(
                    creating = false,
                    newProjectOpen = false,
                    launch = current.launch.copy(projects = projects),
                )
                _state.value = enterProjectState(base, project, "项目「${project.title}」已创建")
                // 新课题理论上没有文献与草稿，仍向内核读取一次，保持“真实数据、不臆造”的约定。
                loadStoredPapers(project.id)
                loadDrafts(project.id)
                loadTypesetStatus()
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    creating = false,
                    notice = describe(failure),
                )
            }
        }
    }

    /**
     * Leaving a workspace never silently drops pending autosave: dirty/saving drafts are
     * flushed first and navigation completes only after a clean save. Failures keep the user here.
     */
    fun backToLaunch() {
        if (_state.value.workspace == null) {
            finishBackToLaunch()
            return
        }
        val writing = _state.value.writing
        val editor = writing.editor
        if (writing.restoring) {
            showNotice("正在恢复历史版本，请稍候")
            return
        }
        if (writing.saving) {
            leaveAfterSave = true
            return
        }
        if (editor != null && editor.dirty) {
            leaveAfterSave = true
            saveDraft()
            if (_state.value.writing.saving) return
            // Validation failed (for example blank title): stay and show the save error.
            leaveAfterSave = false
            return
        }
        finishBackToLaunch()
    }

    private fun finishBackToLaunch() {
        leaveAfterSave = false
        cancelAutosave()
        _state.value = _state.value.copy(
            workspace = null,
            newProjectOpen = false,
            campusBrowser = null,
        )
    }

    private fun maybeFinishLeaveAfterSave() {
        if (!leaveAfterSave) return
        val writing = _state.value.writing
        if (writing.saving || writing.restoring) return
        if (writing.editor?.dirty == true) return
        finishBackToLaunch()
    }

    fun openNewProject() {
        _state.value = _state.value.copy(newProjectOpen = true)
    }

    fun closeNewProject() {
        _state.value = _state.value.copy(newProjectOpen = false)
    }

    fun selectModule(moduleId: String) {
        val workspace = _state.value.workspace ?: return
        _state.value = _state.value.copy(workspace = workspace.copy(moduleId = moduleId))
        if (moduleId == WorkModules.literature.id) {
            val literature = _state.value.literature
            if (!literature.sourcesLoaded && !literature.sourcesLoading && literature.sourcesError == null) {
                loadLiteratureSources()
            }
            loadLiteratureMeta()
            if (!literature.campusSourcesLoaded && !literature.campusSourcesLoading &&
                literature.campusSourcesError == null
            ) {
                loadCampusSources()
            }
            val library = _state.value.library
            if (!library.loaded && !library.loading) {
                loadStoredPapers(workspace.project.id)
            }
            // 学校选择是内核级设置：进入文献模块时读取一次，用于校园源地址与当前学校卡片。
            loadSelectedCampusSchool()
        }
        if (moduleId == WorkModules.writing.id) {
            // 项目打开时已经预取；这里兜底处理“进入工作区后内核才就绪”的旧状态。
            val writing = _state.value.writing
            if (!writing.listLoaded && !writing.listLoading) {
                loadDrafts(workspace.project.id)
            }
            if (!writing.typeset.loaded && !writing.typeset.loading) {
                loadTypesetStatus()
            }
        }
        if (moduleId == WorkModules.compute.id) {
            // M4.2：进入计算任务模块时读取一次桌面端同步过来的记录（Android 不发起运行）。
            val jobs = _state.value.jobs
            if (!jobs.loading && (!jobs.loaded || jobs.projectId != workspace.project.id)) {
                loadJobs()
            }
        }
        if (moduleId == WorkModules.trace.id) {
            // M6：连接器目录与时间线只读；Android 既不记录事件，也不发起外部调用。
            loadTrace()
        }
        if (moduleId == WorkModules.fullText.id) {
            // M7：全文能力与记录只读；抓取、校验与归档由桌面端完成。
            loadFullText()
        }
        if (moduleId == WorkModules.analysis.id) {
            // M8：结构化分析与主题覆盖只读；规则运行与保存由桌面端完成。
            loadAnalysis()
        }
        if (moduleId == WorkModules.editor.id) {
            // M9：写作诊断只读；建议的生成与裁决在桌面端完成。
            loadEditor()
        }
        if (moduleId == WorkModules.vcs.id) {
            // M10：版本历史只读；初始化、提交、差异与恢复在桌面端完成。
            loadVcs()
        }
        if (moduleId == WorkModules.longform.id) {
            // M11：长文规划只读；蓝图生成、章节推进与摘要写入在桌面端完成。
            loadLongform()
        }
    }

    /** M6：读取连接器目录与本课题时间线；失败只展示原因，不伪造记录。 */
    fun loadTrace(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.trace
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        traceLoadToken += 1
        val token = traceLoadToken
        _state.value = _state.value.copy(
            trace = current.copy(projectId = projectId, loading = true, error = null),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) {
                    val registry = repository.connectorRegistry()
                    val timeline = repository.traceTimeline(projectId)
                    registry to timeline
                }
            }
            if (token != traceLoadToken) return@launch
            result.onSuccess { (registry, timeline) ->
                _state.value = _state.value.copy(
                    trace = TraceUiState(
                        projectId = projectId,
                        schema = registry.schema,
                        connectors = registry.connectors,
                        entries = timeline.entries,
                        loaded = true,
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    trace = TraceUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /**
     * M7：读取全文来源能力矩阵与本课题已有记录（只读）。
     *
     * capabilities 与 list 并发请求；随后为第一条有记录的文献（或上次选中的文献）取
     * `fulltext.get` 与 `fulltext.attempts`。没有任何记录时跳过详情请求。
     * Android 不调用 `fulltext.begin` / `fulltext.finish`，也不触发下载。
     */
    fun loadFullText(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.fullText
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        fullTextLoadToken += 1
        val token = fullTextLoadToken
        _state.value = _state.value.copy(
            fullText = current.copy(projectId = projectId, loading = true, error = null),
        )
        val preferredPaperId = current.selectedPaperId
            .takeIf { current.projectId == projectId }
            .orEmpty()
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { loadFullTextBundle(projectId, preferredPaperId) }
            }
            if (token != fullTextLoadToken) return@launch
            result.onSuccess { bundle ->
                _state.value = _state.value.copy(
                    fullText = FullTextUiState(
                        projectId = projectId,
                        schema = bundle.schema,
                        minChars = bundle.minChars,
                        sources = bundle.sources,
                        records = bundle.records,
                        selectedPaperId = bundle.selectedPaperId,
                        selectedRecord = bundle.selectedRecord,
                        attempts = bundle.attempts,
                        loaded = true,
                    ),
                )
            }.onFailure { failure ->
                // 失败时保留空状态并如实展示原因，绝不伪造记录。
                _state.value = _state.value.copy(
                    fullText = FullTextUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /** M7：展开某篇文献的全文记录与尝试；没有记录时 selectedRecord 为 null。 */
    fun selectFullTextPaper(paperId: String) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val id = paperId.trim()
        if (projectId.isBlank() || id.isBlank()) return
        fullTextLoadToken += 1
        val token = fullTextLoadToken
        val current = _state.value.fullText
        _state.value = _state.value.copy(
            fullText = current.copy(
                projectId = projectId,
                selectedPaperId = id,
                selectedRecord = current.records.firstOrNull { it.paperId == id },
                attempts = emptyList(),
                error = null,
            ),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) {
                    coroutineScope {
                        val record = async { repository.fulltextGet(projectId, id) }
                        val attempts = async { repository.fulltextAttempts(projectId, id) }
                        record.await() to attempts.await().attempts
                    }
                }
            }
            if (token != fullTextLoadToken) return@launch
            result.onSuccess { (record, attempts) ->
                val state = _state.value.fullText
                _state.value = _state.value.copy(
                    fullText = state.copy(
                        selectedRecord = record ?: state.selectedRecord,
                        attempts = attempts,
                        error = null,
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    fullText = _state.value.fullText.copy(error = describe(failure)),
                )
            }
        }
    }

    /** M7：并发取 capabilities + list，再取选中文献的 get + attempts。 */
    private suspend fun loadFullTextBundle(
        projectId: String,
        preferredPaperId: String,
    ): FullTextBundle = coroutineScope {
        val capabilities = async { repository.fulltextCapabilities() }
        val list = async { repository.fulltextList(projectId, limit = CoreContract.MAX_FULLTEXT_LIMIT) }
        val caps = capabilities.await()
        val records = list.await().records
        val selectedPaperId = preferredPaperId
            .takeIf { id -> records.any { it.paperId == id } }
            ?: records.firstOrNull()?.paperId
            .orEmpty()
        if (selectedPaperId.isEmpty()) {
            return@coroutineScope FullTextBundle(
                schema = caps.schema,
                minChars = caps.minChars,
                sources = caps.sources,
                records = records,
            )
        }
        val record = async { repository.fulltextGet(projectId, selectedPaperId) }
        val attempts = async { repository.fulltextAttempts(projectId, selectedPaperId) }
        FullTextBundle(
            schema = caps.schema,
            minChars = caps.minChars,
            sources = caps.sources,
            records = records,
            selectedPaperId = selectedPaperId,
            selectedRecord = record.await() ?: records.firstOrNull { it.paperId == selectedPaperId },
            attempts = attempts.await().attempts,
        )
    }

    /**
     * M8：读取本课题的结构化分析列表与主题覆盖报告（只读）。
     *
     * `analysis.list` 与 `analysis.coverage` 并发；随后为上次选中或第一条已分析文献取
     * `analysis.get`。覆盖报告在文献库为空时内核会返回 not_found，此时保留列表并如实
     * 标注覆盖读取失败的原因，不伪造计数。Android 不调用 `analysis.run` /
     * `analysis.save`，也不请求任何模型。
     */
    fun loadAnalysis(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.analysis
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        analysisLoadToken += 1
        val token = analysisLoadToken
        _state.value = _state.value.copy(
            analysis = current.copy(projectId = projectId, loading = true, error = null),
        )
        val preferredPaperId = current.selectedPaperId
            .takeIf { current.projectId == projectId }
            .orEmpty()
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { loadAnalysisBundle(projectId, preferredPaperId) }
            }
            if (token != analysisLoadToken) return@launch
            result.onSuccess { bundle ->
                _state.value = _state.value.copy(
                    analysis = AnalysisUiState(
                        projectId = projectId,
                        coverage = bundle.coverage,
                        records = bundle.records,
                        total = bundle.total,
                        selectedPaperId = bundle.selectedPaperId,
                        selected = bundle.selected,
                        coverageError = bundle.coverageError,
                        loaded = true,
                    ),
                )
            }.onFailure { failure ->
                // 失败时保留空状态并如实展示原因，绝不伪造分析或计数。
                _state.value = _state.value.copy(
                    analysis = AnalysisUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /** M8：展开某篇文献的结构化分析；没有记录时保留列表里已有的内容。 */
    fun selectAnalysisPaper(paperId: String) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val id = paperId.trim()
        if (projectId.isBlank() || id.isBlank()) return
        analysisLoadToken += 1
        val token = analysisLoadToken
        val current = _state.value.analysis
        _state.value = _state.value.copy(
            analysis = current.copy(
                projectId = projectId,
                selectedPaperId = id,
                selected = current.records.firstOrNull { it.paperId == id },
                error = null,
            ),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { repository.analysisGet(projectId, id) }
            }
            if (token != analysisLoadToken) return@launch
            result.onSuccess { record ->
                val state = _state.value.analysis
                _state.value = _state.value.copy(
                    analysis = state.copy(
                        selected = record ?: state.selected,
                        error = null,
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    analysis = _state.value.analysis.copy(error = describe(failure)),
                )
            }
        }
    }

    /** M8：并发取 list + coverage，再取选中文献的 get（get 失败时回落到列表记录）。 */
    private suspend fun loadAnalysisBundle(
        projectId: String,
        preferredPaperId: String,
    ): AnalysisBundle = coroutineScope {
        val list = async { repository.analysisList(projectId, limit = CoreContract.MAX_ANALYSIS_LIMIT) }
        val coverage = async { runCatching { repository.analysisCoverage(projectId) } }
        val listed = list.await()
        val coverageResult = coverage.await()
        val selectedPaperId = preferredPaperId
            .takeIf { id -> listed.records.any { it.paperId == id } }
            ?: listed.records.firstOrNull()?.paperId
            .orEmpty()
        val detail = if (selectedPaperId.isEmpty()) {
            null
        } else {
            runCatching { repository.analysisGet(projectId, selectedPaperId) }.getOrNull()
        }
        AnalysisBundle(
            coverage = coverageResult.getOrNull(),
            coverageError = coverageResult.exceptionOrNull()?.let { describe(it) },
            total = listed.total,
            records = listed.records,
            selectedPaperId = selectedPaperId,
            selected = detail ?: listed.records.firstOrNull { it.paperId == selectedPaperId },
        )
    }

    /**
     * M9 ED-1：读取写作诊断（只读）。
     *
     * 先 `drafts.list` 选草稿（优先上次选中的），再 `drafts.get` 取章节，然后对选中
     * 章节并发请求 `editor.diagnostics`、`editor.listSuggestions`（只看 pending）与
     * `editor.provenance`。诊断/建议/溯源任一失败只记 warning，草稿仍可浏览；
     * `drafts.list` / `drafts.get` 失败才算整页失败。Android 不调用
     * `editor.suggest` / `editor.decide`。
     */
    fun loadEditor(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.editor
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        editorLoadToken += 1
        val token = editorLoadToken
        _state.value = _state.value.copy(
            editor = current.copy(
                projectId = projectId,
                loading = true,
                error = null,
                sectionError = null,
            ),
        )
        val preferredDraftId = current.draftId
            .takeIf { current.projectId == projectId }
            .orEmpty()
        val preferredSectionKey = current.sectionKey
            .takeIf { current.projectId == projectId }
            .orEmpty()
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) {
                    loadEditorBundle(projectId, preferredDraftId, preferredSectionKey)
                }
            }
            if (token != editorLoadToken) return@launch
            result.onSuccess { bundle ->
                _state.value = _state.value.copy(
                    editor = EditorUiState(
                        projectId = projectId,
                        drafts = bundle.drafts,
                        draftId = bundle.draftId,
                        draft = bundle.draft,
                        sectionKey = bundle.sectionKey,
                        diagnostics = bundle.diagnostics,
                        suggestions = bundle.suggestions,
                        suggestionsTotal = bundle.suggestionsTotal,
                        provenance = bundle.provenance,
                        warnings = bundle.warnings,
                        loaded = true,
                    ),
                )
            }.onFailure { failure ->
                // 失败时保留空状态并如实展示原因，绝不伪造诊断或建议。
                _state.value = _state.value.copy(
                    editor = EditorUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /**
     * M10 GV-1：读取课题本地版本历史（只读）。
     *
     * `vcs.status`、`vcs.log` 与 `vcs.events` 并发；status 是整页的前提，失败即整页失败。
     * `vcs.log` 在仓库未初始化时内核会拒绝（`vcs.log` 需要 `.git`），因此只有仓库已初始化
     * 才把它的失败当作真实错误；events 来自项目库，失败时同样只记提示。两种情况都保留
     * status 卡，不伪造提交或事件。Android 不调用 `vcs.init` / `vcs.commit` /
     * `vcs.diff` / `vcs.restore`。
     */
    fun loadVcs(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.vcs
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        vcsLoadToken += 1
        val token = vcsLoadToken
        _state.value = _state.value.copy(
            vcs = current.copy(projectId = projectId, loading = true, error = null),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { loadVcsBundle(projectId) }
            }
            if (token != vcsLoadToken) return@launch
            result.onSuccess { bundle ->
                _state.value = _state.value.copy(
                    vcs = VcsUiState(
                        projectId = projectId,
                        status = bundle.status,
                        commits = bundle.commits,
                        events = bundle.events,
                        loaded = true,
                        error = bundle.warnings.joinToString("；").ifEmpty { null },
                    ),
                )
            }.onFailure { failure ->
                // 状态都读不到时保留空状态并如实展示原因，绝不伪造仓库状态。
                _state.value = _state.value.copy(
                    vcs = VcsUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /** M10：并发取 status + log + events；log/events 的失败按条件退化为提示。 */
    private suspend fun loadVcsBundle(projectId: String): VcsBundle = coroutineScope {
        val statusResult = async { repository.vcsStatus(projectId) }
        val logResult = async {
            runCatching { repository.vcsLog(projectId, CoreContract.DEFAULT_VCS_LOG_LIMIT) }
        }
        val eventsResult = async {
            runCatching { repository.vcsEvents(projectId, CoreContract.DEFAULT_VCS_LOG_LIMIT) }
        }
        val status = statusResult.await()
        val log = logResult.await()
        val events = eventsResult.await()
        val warnings = buildList {
            val logFailure = log.exceptionOrNull()
            if (logFailure != null && status.initialized) {
                add("提交记录读取失败：${describe(logFailure)}")
            }
            events.exceptionOrNull()?.let { add("版本事件读取失败：${describe(it)}") }
        }
        VcsBundle(
            status = status,
            commits = log.getOrNull()?.commits.orEmpty(),
            events = events.getOrNull()?.events.orEmpty(),
            warnings = warnings,
        )
    }

    /**
     * M11：读取长文蓝图、计划进度与章节摘要。
     *
     * `longform.get` 在课题还没有规划时返回 null 蓝图，这不是失败；progress 的 built=false
     * 同样如实展示。digests 的失败按条件退化为提示，不拖垮整页。
     */
    fun loadLongform(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.longform
        if (current.loading && !force) return
        if (!force && current.loaded && current.projectId == projectId) return
        longformLoadToken += 1
        val token = longformLoadToken
        _state.value = _state.value.copy(
            longform = current.copy(projectId = projectId, loading = true, error = null),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { loadLongformBundle(projectId) }
            }
            if (token != longformLoadToken) return@launch
            result.onSuccess { bundle ->
                _state.value = _state.value.copy(
                    longform = LongformUiState(
                        projectId = projectId,
                        blueprint = bundle.blueprint,
                        progress = bundle.progress,
                        digests = bundle.digests,
                        loaded = true,
                        error = bundle.warnings.joinToString("；").ifEmpty { null },
                    ),
                )
            }.onFailure { failure ->
                // 蓝图与进度都读不到时保留空状态并如实展示原因，绝不伪造计划。
                _state.value = _state.value.copy(
                    longform = LongformUiState(
                        projectId = projectId,
                        loaded = false,
                        error = describe(failure),
                    ),
                )
            }
        }
    }

    /** M11：并发取 blueprint + progress + digests；摘要失败退化为提示。 */
    private suspend fun loadLongformBundle(projectId: String): LongformBundle = coroutineScope {
        val blueprintResult = async { repository.longformGet(projectId) }
        val progressResult = async { repository.longformProgress(projectId) }
        val digestsResult = async {
            runCatching { repository.longformDigests(projectId, CoreContract.DEFAULT_LONGFORM_DIGEST_LIMIT) }
        }
        val blueprint = blueprintResult.await()
        val progress = progressResult.await()
        val digests = digestsResult.await()
        val warnings = buildList {
            val digestFailure = digests.exceptionOrNull()
            if (digestFailure != null) {
                add("章节摘要读取失败：${describe(digestFailure)}")
            }
        }
        LongformBundle(
            blueprint = blueprint.blueprint,
            progress = progress,
            digests = digests.getOrNull()?.digests.orEmpty(),
            warnings = warnings,
        )
    }

    /** M9：切换草稿；清空旧诊断后整页重读。 */
    fun selectEditorDraft(draftId: String) {
        val current = _state.value.editor
        val id = draftId.trim()
        if (id.isBlank() || id == current.draftId) return
        if (current.drafts.none { it.id == id }) return
        editorSectionToken += 1
        _state.value = _state.value.copy(
            editor = current.copy(
                draftId = id,
                draft = null,
                sectionKey = "",
                diagnostics = null,
                suggestions = emptyList(),
                suggestionsTotal = 0,
                provenance = null,
                warnings = emptyList(),
                error = null,
                sectionError = null,
            ),
        )
        loadEditor(force = true)
    }

    /** M9：切换章节；只重读该章节的 `editor.diagnostics`，建议与溯源保持整份草稿。 */
    fun selectEditorSection(sectionKey: String) {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val current = _state.value.editor
        val key = sectionKey.trim()
        val draftId = current.draftId
        if (projectId.isBlank() || draftId.isBlank() || key.isBlank()) return
        if (current.projectId != projectId) return
        if (current.draft?.sections.orEmpty().none { it.key == key }) return
        if (current.sectionKey == key && current.diagnostics != null && current.sectionError == null) return
        editorSectionToken += 1
        val token = editorSectionToken
        _state.value = _state.value.copy(
            editor = current.copy(
                sectionKey = key,
                diagnostics = null,
                sectionLoading = true,
                sectionError = null,
            ),
        )
        viewModelScope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) {
                    repository.editorDiagnostics(projectId, draftId, key)
                }
            }
            if (token != editorSectionToken) return@launch
            result.onSuccess { diagnostics ->
                _state.value = _state.value.copy(
                    editor = _state.value.editor.copy(
                        diagnostics = diagnostics,
                        sectionLoading = false,
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    editor = _state.value.editor.copy(
                        sectionLoading = false,
                        sectionError = describe(failure),
                    ),
                )
            }
        }
    }

    /** M9：草稿列表 → 选中草稿 → 章节诊断 + pending 建议 + 溯源；次要失败记 warning。 */
    private suspend fun loadEditorBundle(
        projectId: String,
        preferredDraftId: String,
        preferredSectionKey: String,
    ): EditorBundle = coroutineScope {
        val drafts = repository.draftsList(projectId).drafts
        val draftId = preferredDraftId
            .takeIf { id -> drafts.any { it.id == id } }
            ?: drafts.firstOrNull()?.id
            .orEmpty()
        if (draftId.isEmpty()) {
            return@coroutineScope EditorBundle(drafts = drafts)
        }
        val draft = repository.draftGet(projectId, draftId)
        val sectionKey = preferredSectionKey
            .takeIf { key -> draft.sections.any { it.key == key } }
            ?: draft.sections.firstOrNull()?.key
            .orEmpty()
        if (sectionKey.isEmpty()) {
            return@coroutineScope EditorBundle(
                drafts = drafts,
                draftId = draftId,
                draft = draft,
            )
        }
        val diagnostics = async {
            runCatching { repository.editorDiagnostics(projectId, draftId, sectionKey) }
        }
        val suggestions = async {
            runCatching {
                repository.editorListSuggestions(
                    projectId = projectId,
                    draftId = draftId,
                    status = "pending",
                    limit = CoreContract.MAX_EDITOR_SUGGESTION_LIMIT,
                )
            }
        }
        val provenance = async {
            runCatching { repository.editorProvenance(projectId, draftId) }
        }
        val diagnosticsResult = diagnostics.await()
        val suggestionsResult = suggestions.await()
        val provenanceResult = provenance.await()
        EditorBundle(
            drafts = drafts,
            draftId = draftId,
            draft = draft,
            sectionKey = sectionKey,
            diagnostics = diagnosticsResult.getOrNull(),
            suggestions = suggestionsResult.getOrNull()?.suggestions.orEmpty(),
            suggestionsTotal = suggestionsResult.getOrNull()?.total ?: 0,
            provenance = provenanceResult.getOrNull(),
            warnings = listOfNotNull(
                diagnosticsResult.exceptionOrNull()?.let { "诊断读取失败：${describe(it)}" },
                suggestionsResult.exceptionOrNull()?.let { "建议读取失败：${describe(it)}" },
                provenanceResult.exceptionOrNull()?.let { "溯源读取失败：${describe(it)}" },
            ),
        )
    }

    /**
     * 文献雷达：数据源目录来自 `literature.sources`，真实检索来自 `literature.search`，
     * 收入课题来自 `papers.import`。三者在 DemoCore 下都会返回明确的 unsupported 错误，
     * 界面据此展示真实内核状态，绝不生成演示文献。
     */
    /** 0.23：campus.calibration / fulltext.capabilities 是全局只读元数据，只成功加载一次。 */
    private var literatureMetaLoading: Boolean = false
    private var literatureMetaLoaded: Boolean = false

    /**
     * 0.23：尽力读取校园站点校准与全文能力矩阵。
     * 旧内核没有这些 RPC（unknown_method / unsupported_method）时静默保留 null/空；
     * 不影响数据源目录、校园源目录等工作区主流程。
     */
    private fun loadLiteratureMeta() {
        if (literatureMetaLoading || literatureMetaLoaded) return
        literatureMetaLoading = true
        viewModelScope.launch {
            val (calibration, capabilities) = coroutineScope {
                val calibrationJob = async {
                    runCatching {
                        withContext(Dispatchers.IO) { repository.campusCalibration() }
                    }.getOrNull()
                }
                val capabilitiesJob = async {
                    runCatching {
                        withContext(Dispatchers.IO) { repository.fulltextCapabilities() }
                    }.getOrNull()
                }
                calibrationJob.await() to capabilitiesJob.await()
            }
            literatureMetaLoading = false
            literatureMetaLoaded = calibration != null || capabilities != null
            if (calibration != null || capabilities != null) {
                updateLiterature {
                    it.copy(
                        calibration = calibration ?: it.calibration,
                        fullTextCapabilities = capabilities?.sources ?: it.fullTextCapabilities,
                    )
                }
            }
        }
    }

    fun loadLiteratureSources() {
        if (_state.value.literature.sourcesLoading) return
        updateLiterature { it.copy(sourcesLoading = true, sourcesError = null, reportExportNotice = null) }
        loadLiteratureMeta()
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.literatureSources() }
            }.onSuccess { result ->
                val enabled = result.sources.filter { it.enabled }.map { it.id }.toSet()
                val previous = _state.value.literature.selectedSourceIds
                val retained = previous.intersect(enabled)
                updateLiterature {
                    it.copy(
                        sources = result.sources,
                        sourcesLoading = false,
                        sourcesLoaded = true,
                        sourcesError = null,
                        selectedSourceIds = retained.ifEmpty { enabled },
                    )
                }
            }.onFailure { failure ->
                updateLiterature {
                    it.copy(
                        sourcesLoading = false,
                        sourcesError = "数据源目录读取失败：${describe(failure)}",
                    )
                }
            }
        }
    }

    fun loadCampusSources(force: Boolean = false) {
        val current = _state.value.literature
        if (current.campusSourcesLoading || (current.campusSourcesLoaded && !force)) return
        updateLiterature {
            it.copy(campusSourcesLoading = true, campusSourcesError = null)
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.campusSources() }
            }.onSuccess { result ->
                updateLiterature {
                    val validIds = result.sources.map { source -> source.id }.toSet()
                    it.copy(
                        campusSources = result.sources,
                        campusSourcesLoading = false,
                        campusSourcesLoaded = true,
                        campusSourcesError = null,
                        selectedCampusSourceIds = it.selectedCampusSourceIds.intersect(validIds),
                    )
                }
                // 目录刷新后重新核对本机会话：来源仍在校内则保留，否则如实降级。
                reconcileCampusSession(sources = result.sources)
            }.onFailure { failure ->
                updateLiterature {
                    it.copy(
                        campusSourcesLoading = false,
                        campusSourcesError = "校园源目录读取失败：${describe(failure)}",
                    )
                }
            }
        }
    }

    fun clearCampusSourcesError() {
        updateLiterature { it.copy(campusSourcesError = null) }
    }

    // ---------------------------------------------------------------------
    // M2.3.0 应用内校园登录：来源白名单 + 本机会话（无 Cookie/令牌落盘）
    // ---------------------------------------------------------------------

    private fun campusAllowlist(
        sources: List<CampusSource> = _state.value.literature.campusSources,
        school: CampusSchoolSelection? = _state.value.campus.selected,
    ): CampusOriginAllowlist = CampusSessionRules.allowlist(sources, school)

    /**
     * 目录/学校变化后核对本机记录：来源仍在校内则保留；学校或入口被移除时只在界面上降级为「已过期」。
     *
     * 白名单依赖「校园源目录 + 已保存的学校」两份输入：冷启动时目录常先返回，此时如果直接降级并写盘，
     * 就会把与学校无关的 VPN 主机误判为失效，且记录被不可逆地改成已过期。因此这里只在
     * `campus.selectedLoaded` 为真时判断，并且只更新界面、不写盘；重新登录由用户显式触发。
     */
    private fun reconcileCampusSession(
        sources: List<CampusSource> = _state.value.literature.campusSources,
        school: CampusSchoolSelection? = _state.value.campus.selected,
    ) {
        val session = _state.value.campusSession
        val reconciled = CampusSessionRules.reconcileForDisplay(
            record = session.record,
            allowlist = campusAllowlist(sources, school),
            allowlistReady = _state.value.campus.selectedLoaded,
        )
        if (reconciled == session.record) return
        _state.value = _state.value.copy(
            campusSession = session.copy(
                record = reconciled,
                loaded = true,
                blocked = false,
                blockedMessage = null,
                message = CampusSessionRules.expiredMessage(session.record.origin),
            ),
        )
    }

    /**
     * 「在应用内登录」：由用户显式点击才打开隔离窗口。入口优先学校 WebVPN 登录页，
     * 其次学校派生入口，最后才退回校园源目录地址；不在应用内索要密码。
     */
    fun openCampusLogin() {
        val workspace = _state.value.workspace ?: return
        val sources = _state.value.literature.campusSources
        val school = _state.value.campus.selected
        val target = CampusLoginEntry.resolve(school, sources)
        if (target == null) {
            showNotice("校园源目录里还没有可用的登录入口：请先刷新校园源，或在校园认证里选择学校")
            return
        }
        reconcileCampusSession(sources, school)
        val allowlist = campusAllowlist(sources, school)
        _state.value = _state.value.copy(
            campusBrowser = CampusBrowserUiState(
                url = target.url,
                sourceId = target.sourceId,
                sourceLabel = target.label.ifBlank { "应用内登录" },
                school = school?.name.orEmpty(),
                projectId = workspace.project.id,
                allowlistOrigins = allowlist.entries,
                pageUrl = target.url,
                loginMode = true,
            ),
        )
        loadCampusPageSchemas()
    }

    /** WebView 每次顶层导航后回传真实地址：界面必须显示它，确认登录也以它为准。 */
    fun handleCampusPageUrl(url: String) {
        val browser = _state.value.campusBrowser ?: return
        val trimmed = url.trim()
        if (trimmed.isEmpty() || trimmed == browser.pageUrl) return
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(pageUrl = trimmed),
        )
    }

    /** WebView 拒绝站外顶层跳转后回传：只报告与提示，绝不改变会话状态。 */
    fun handleCampusBlockedNavigation(url: String) {
        val browser = _state.value.campusBrowser ?: return
        val allowlist = CampusOriginAllowlist.of(browser.allowlistOrigins)
        val message = allowlist.blockMessage(url)
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(
                blockedNavigationUrl = url.trim().take(600),
                blockedNavigationMessage = message,
            ),
        )
        showNotice(message)
    }

    fun dismissCampusBlockedNavigation() {
        val browser = _state.value.campusBrowser ?: return
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(
                blockedNavigationUrl = null,
                blockedNavigationMessage = null,
            ),
        )
    }

    fun markCampusLoginConfirming() {
        val session = _state.value.campusSession
        _state.value = _state.value.copy(
            campusSession = session.copy(
                confirming = true,
                blocked = false,
                blockedMessage = null,
                confirmError = null,
                message = null,
            ),
        )
    }

    /**
     * 「我已登录」的唯一落点：页面桥结果 + 用户点击 + 白名单 + 登录墙/验证码检查，
     * 全部通过才写入 authenticated；任何异常都保持诚实状态。
     */
    fun handleCampusLoginConfirm(raw: String?, pageUrl: String) {
        val browser = _state.value.campusBrowser
        val session = _state.value.campusSession
        val sourceId = browser?.sourceId.orEmpty()
        val probe = raw?.let {
            runCatching { CampusPageBridge.parseProbe(it, sourceId, "") }.getOrNull()
        }
        val confirmUrl = pageUrl.trim()
            .ifBlank { browser?.pageUrl.orEmpty() }
            .ifBlank { browser?.url.orEmpty() }
        val allowlist = CampusOriginAllowlist.of(browser?.allowlistOrigins.orEmpty())
        val outcome = CampusSessionRules.confirm(
            probe = probe,
            pageUrl = confirmUrl,
            sourceId = sourceId,
            allowlist = allowlist,
            previous = session.record,
        )
        val refused = outcome as? CampusConfirmOutcome.Refused
        val persisted = when {
            outcome is CampusConfirmOutcome.Confirmed ->
                campusSessionStore?.save(outcome.record) ?: outcome.record
            refused != null && refused.record != session.record ->
                campusSessionStore?.save(refused.record) ?: refused.record
            else -> session.record
        }
        val blocked = refused?.state == CampusSessionState.BLOCKED
        _state.value = _state.value.copy(
            campusSession = session.copy(
                record = persisted,
                loaded = true,
                confirming = false,
                blocked = blocked,
                blockedMessage = if (blocked) refused?.message else null,
                confirmError = refused?.message,
                message = (outcome as? CampusConfirmOutcome.Confirmed)?.message,
            ),
        )
    }

    fun dismissCampusSessionFeedback() {
        val session = _state.value.campusSession
        _state.value = _state.value.copy(
            campusSession = session.copy(
                blocked = false,
                blockedMessage = null,
                confirmError = null,
                message = null,
            ),
        )
    }

    /** 「退出并清除」：删除本机记录 + 清空 WebView Cookie/WebStorage，窗口回到未登录页。 */
    fun logoutCampusSession() {
        campusSessionStore?.clear()
        CampusWebSession.clear()
        val browser = _state.value.campusBrowser
        _state.value = _state.value.copy(
            campusSession = CampusSessionUiState(
                loaded = true,
                message = "已退出并清除：本机记录、WebView Cookie 与 WebStorage 均已清空。",
            ),
            campusBrowser = browser?.copy(
                url = browser.pageUrl.ifBlank { browser.url },
                pageUrl = browser.pageUrl.ifBlank { browser.url },
                blockedNavigationUrl = null,
                blockedNavigationMessage = null,
                reloadCount = browser.reloadCount + 1,
            ),
            notice = "已退出并清除本机校园会话",
        )
    }

    // ---------------------------------------------------------------------
    // M2.4 学校检索 / 应用 / 清除
    // ---------------------------------------------------------------------

    /** 学校检索输入：2 个字符起、350ms 防抖；输入变化会取消上一轮请求。 */
    fun setCampusSchoolQuery(query: String) {
        campusSearchJob?.cancel()
        val trimmed = query.trim()
        val campus = _state.value.campus
        if (trimmed.length < 2) {
            campusSearchToken++
            _state.value = _state.value.copy(
                campus = campus.copy(
                    schoolQuery = query,
                    searching = false,
                    searched = false,
                    total = 0,
                    schools = emptyList(),
                    searchError = null,
                ),
            )
            return
        }
        _state.value = _state.value.copy(
            campus = campus.copy(schoolQuery = query, searchError = null),
        )
        campusSearchJob = viewModelScope.launch {
            delay(CAMPUS_SEARCH_DEBOUNCE_MS)
            performCampusSchoolSearch(trimmed)
        }
    }

    /** 立即检索（键盘“检索”键或按钮），不等待防抖。 */
    fun searchCampusSchools() {
        campusSearchJob?.cancel()
        val query = _state.value.campus.schoolQuery.trim()
        if (query.length < 2) {
            _state.value = _state.value.copy(
                campus = _state.value.campus.copy(
                    searchError = "输入至少 2 个字符开始检索",
                    searched = false,
                    schools = emptyList(),
                    total = 0,
                ),
            )
            return
        }
        viewModelScope.launch { performCampusSchoolSearch(query) }
    }

    private suspend fun performCampusSchoolSearch(query: String) {
        val token = ++campusSearchToken
        _state.value = _state.value.copy(
            campus = _state.value.campus.copy(searching = true, searchError = null),
        )
        runCatching {
            withContext(Dispatchers.IO) { repository.searchCampusSchools(query, limit = 30) }
        }.onSuccess { result ->
            if (token != campusSearchToken) return@onSuccess
            if (_state.value.campus.schoolQuery.trim() != query) return@onSuccess
            _state.value = _state.value.copy(
                campus = _state.value.campus.copy(
                    searching = false,
                    searched = true,
                    total = result.total,
                    schools = result.schools,
                    searchError = null,
                ),
            )
        }.onFailure { failure ->
            if (token != campusSearchToken) return@onFailure
            _state.value = _state.value.copy(
                campus = _state.value.campus.copy(
                    searching = false,
                    searched = true,
                    schools = emptyList(),
                    total = 0,
                    searchError = "学校检索失败：${describe(failure)}",
                ),
            )
        }
    }

    /** 读取内核里已保存的学校；清除后（本机隐藏）不再自动读取。 */
    fun loadSelectedCampusSchool(force: Boolean = false) {
        val campus = _state.value.campus
        if (campus.selectedLoading || (campus.selectedLoaded && !force)) return
        if (campus.clearedLocally && !force) return
        val token = ++campusSelectedToken
        _state.value = _state.value.copy(
            campus = campus.copy(selectedLoading = true, selectedError = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.selectedCampusSchool() }
            }.onSuccess { result ->
                if (token != campusSelectedToken) return@onSuccess
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        selected = result.school,
                        selectedLoading = false,
                        selectedLoaded = true,
                        selectedError = null,
                    ),
                )
                // 学校更换后，旧记录的登录来源可能已不在白名单内。
                reconcileCampusSession(school = result.school)
            }.onFailure { failure ->
                if (token != campusSelectedToken) return@onFailure
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        selectedLoading = false,
                        selectedLoaded = true,
                        selectedError = "学校选择读取失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    /** 使用该校：`campus.applySchool` 会把选择写入内核 settings，并返回学校模板。 */
    fun applyCampusSchool(name: String) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        if (_state.value.campus.applyingName != null) return
        _state.value = _state.value.copy(
            campus = _state.value.campus.copy(applyingName = trimmed, applyError = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.applyCampusSchool(trimmed) }
            }.onSuccess { applied ->
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        selected = applied.school,
                        selectedLoading = false,
                        selectedLoaded = true,
                        selectedError = null,
                        applyingName = null,
                        applyError = null,
                        clearedLocally = false,
                        clearConfirmOpen = false,
                        clearError = null,
                    ),
                    campusBrowser = null,
                    notice = "已切换到学校「${applied.school.name.ifBlank { trimmed }}」",
                )
                reconcileCampusSession(school = applied.school)
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        applyingName = null,
                        applyError = "切换学校失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun requestClearCampusSchool() {
        _state.value = _state.value.copy(
            campus = _state.value.campus.copy(clearConfirmOpen = true, clearError = null),
        )
    }

    fun dismissClearCampusSchool() {
        _state.value = _state.value.copy(
            campus = _state.value.campus.copy(clearConfirmOpen = false),
        )
    }

    /**
     * 清除学校选择。契约里没有 `campus.clearSchool`：先尝试该 RPC，内核返回
     * unknown_method 时退化为“本机隐藏”，并如实告知用户内核中仍留有选择。
     */
    fun confirmClearCampusSchool() {
        if (_state.value.campus.clearing) return
        _state.value = _state.value.copy(
            campus = _state.value.campus.copy(
                clearConfirmOpen = false,
                clearing = true,
                clearError = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.clearCampusSchool() }
            }.onSuccess {
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        selected = null,
                        clearing = false,
                        clearedLocally = false,
                        clearError = null,
                    ),
                    campusBrowser = null,
                    notice = "已清除学校选择",
                )
                // 学校被清除后，记录里依赖该校 WebVPN 来源的会话应降级为“已过期”。
                reconcileCampusSession(school = null)
            }.onFailure { failure ->
                val unknownMethod = failure is CoreException && failure.code == "unknown_method"
                _state.value = _state.value.copy(
                    campus = _state.value.campus.copy(
                        selected = if (unknownMethod) null else _state.value.campus.selected,
                        clearing = false,
                        clearedLocally = unknownMethod || _state.value.campus.clearedLocally,
                        clearError = if (unknownMethod) {
                            "内核尚未提供清除学校的方法（campus.clearSchool）：已在本机隐藏所选学校；" +
                                "内核中保存的选择会在重启应用并重新读取后再次出现。"
                        } else {
                            "清除学校失败：${describe(failure)}"
                        },
                    ),
                    campusBrowser = if (unknownMethod) null else _state.value.campusBrowser,
                )
                if (unknownMethod) {
                    reconcileCampusSession(school = null)
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // M2.5 校园浏览器 / 页面桥
    // ---------------------------------------------------------------------

    /** 打开应用内校园浏览器：优先使用学校 WebVPN 模板，否则退回目录地址。 */
    fun openCampusBrowser(sourceId: String) {
        val workspace = _state.value.workspace ?: return
        val source = _state.value.literature.campusSources.firstOrNull { it.id == sourceId }
        val school = _state.value.campus.selected
        val url = CampusLinks.resolve(
            sourceId = sourceId,
            templates = school?.templates.orEmpty(),
            fallback = source?.searchUrl.orEmpty(),
        )
        if (url.isBlank()) {
            showNotice("该校园源没有可用地址，请稍后重试或检查内核目录")
            return
        }
        reconcileCampusSession()
        val allowlist = campusAllowlist()
        campusAiToken += 1
        _state.value = _state.value.copy(
            campusBrowser = CampusBrowserUiState(
                url = url,
                sourceId = sourceId,
                sourceLabel = source?.label.orEmpty(),
                school = school?.name.orEmpty(),
                projectId = workspace.project.id,
                allowlistOrigins = allowlist.entries,
                pageUrl = url,
            ),
        )
        loadCampusPageSchemas()
    }

    fun closeCampusBrowser() {
        campusAiToken += 1
        _state.value = _state.value.copy(campusBrowser = null)
        val batch = campusBatch
        if (batch != null) {
            campusBatch = null
            pendingLiteratureAggregation?.let { pending ->
                val reports = batch.reports.toMutableList()
                if (batch.index < batch.sourceIds.size) {
                    reports += SourceReport(
                        source = batch.sourceIds[batch.index],
                        status = "error",
                        count = 0,
                        ms = 0,
                        message = "已关闭校园窗口，后续校园源未检索。",
                        suggestion = "可重新发起检索，或在「校园认证 → 查看校园源」中手动打开并提取。",
                    )
                }
                viewModelScope.launch {
                    finalizeLiteratureAggregation(pending, batch.records.toList(), reports)
                }
            }
        }
    }

    fun markCampusExtractStarted() {
        val browser = _state.value.campusBrowser ?: return
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(
                extracting = true,
                extract = null,
                extractError = null,
                importing = false,
                importError = null,
            ),
        )
    }

    fun markCampusProbeStarted() {
        val browser = _state.value.campusBrowser ?: return
        campusAiToken += 1
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(
                probing = true,
                probe = null,
                proposal = null,
                proposalError = null,
                savedSchema = null,
            ),
        )
    }

    /** 处理 `sciarkCampus.extract(50)` 的原始回传值；聚合检索时自动推进校园批次。 */
    fun handleCampusExtract(raw: String?) {
        val browser = _state.value.campusBrowser ?: return
        runCatching { CampusPageBridge.parseExtract(raw) }
            .onSuccess { result ->
                _state.value = _state.value.copy(
                    campusBrowser = browser.copy(
                        extracting = false,
                        extract = result,
                        extractError = null,
                    ),
                )
                if (browser.autoRunning && !browser.autoPaused && campusBatch != null) {
                    when {
                        result.records.isNotEmpty() -> completeCampusAutoStep(
                            CampusPageBridge.toPaperRecords(result, browser.sourceId),
                            null,
                        )
                        result.warning.contains("登录") -> pauseCampusBatch(
                            "该来源停在登录页：请在校园窗口完成学校登录，然后点「继续自动检索」。",
                        )
                        result.warning.contains("验证码") -> pauseCampusBatch(
                            "该来源出现验证码：请在校园窗口手动完成验证，然后点「继续自动检索」。",
                        )
                        !retryCampusAutoStep("extract") -> completeCampusAutoStep(
                            emptyList(),
                            result.warning.ifBlank { "结果页未识别到文献条目。" },
                        )
                    }
                }
            }
            .onFailure { failure ->
                _state.value = _state.value.copy(
                    campusBrowser = browser.copy(
                        extracting = false,
                        extract = null,
                        extractError = "文献提取失败：${describe(failure)}",
                    ),
                )
                if (browser.autoRunning && !browser.autoPaused && campusBatch != null) {
                    if (!retryCampusAutoStep("extract")) {
                        completeCampusAutoStep(
                            emptyList(),
                            "文献提取失败：${describe(failure)}",
                            "error",
                        )
                    }
                }
            }
    }

    /** 处理 `sciarkCampus.probe()` 的原始回传值，并交给内核生成页面结构规则。 */
    fun handleCampusProbe(raw: String?) {
        val browser = _state.value.campusBrowser ?: return
        val probe = runCatching { CampusPageBridge.parseProbe(raw, browser.sourceId, "") }
            .getOrElse { failure ->
                _state.value = _state.value.copy(
                    campusBrowser = browser.copy(
                        probing = false,
                        proposalError = "页面结构分析失败：${describe(failure)}",
                    ),
                )
                return
            }
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(probing = true, probe = probe, proposalError = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.proposeCampusPageSchema(probe) }
            }.onSuccess { proposal ->
                val current = _state.value.campusBrowser ?: return@onSuccess
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        probing = false,
                        proposal = proposal,
                        proposalError = null,
                    ),
                )
            }.onFailure { failure ->
                val current = _state.value.campusBrowser ?: return@onFailure
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        probing = false,
                        proposal = null,
                        proposalError = "页面结构分析失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun loadCampusPageSchemas(force: Boolean = false) {
        val browser = _state.value.campusBrowser ?: return
        if (browser.schemasLoading || (browser.schemasLoaded && !force)) return
        val token = ++campusSchemasToken
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(schemasLoading = true, schemasError = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.campusPageSchemas() }
            }.onSuccess { result ->
                if (token != campusSchemasToken) return@onSuccess
                val current = _state.value.campusBrowser ?: return@onSuccess
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        schemas = result.schemas,
                        schemasLoading = false,
                        schemasLoaded = true,
                        schemasError = null,
                    ),
                )
            }.onFailure { failure ->
                if (token != campusSchemasToken) return@onFailure
                val current = _state.value.campusBrowser ?: return@onFailure
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        schemasLoading = false,
                        schemasLoaded = true,
                        schemasError = "页面结构规则读取失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    /** 保存页面结构规则：补齐当前学校/来源/地址后再交给内核 upsert。 */
    fun saveCampusPageSchema(schema: CampusPageSchema) {
        val browser = _state.value.campusBrowser ?: return
        val school = _state.value.campus.selected
        val prepared = CampusPageBridge.sanitizeSchema(
            schema.copy(
                school = schema.school.ifBlank { school?.name.orEmpty() },
                source = schema.source.ifBlank { browser.sourceId },
                url = schema.url.ifBlank { browser.url },
                title = schema.title.ifBlank { browser.title },
                capturedAt = schema.capturedAt.ifBlank { CampusPageBridge.nowIso() },
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.saveCampusPageSchema(prepared) }
            }.onSuccess { saved ->
                val current = _state.value.campusBrowser ?: return@onSuccess
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        savedSchema = saved.schema,
                        schemas = saved.schemas,
                        schemasLoaded = true,
                        schemasError = null,
                    ),
                    notice = "已保存页面结构规则",
                )
            }.onFailure { failure ->
                val current = _state.value.campusBrowser ?: return@onFailure
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        proposalError = "保存页面结构规则失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun deleteCampusPageSchema(id: String) {
        if (id.isBlank()) return
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.deleteCampusPageSchema(id) }
            }.onSuccess { deleted ->
                val current = _state.value.campusBrowser ?: return@onSuccess
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        schemas = deleted.schemas,
                        savedSchema = current.savedSchema?.takeIf { it.id != id },
                    ),
                    notice = if (deleted.deleted) "已删除页面结构规则" else "页面结构规则不存在，已刷新列表",
                )
            }.onFailure { failure ->
                val current = _state.value.campusBrowser ?: return@onFailure
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        schemasError = "删除页面结构规则失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    // ---- M4.1 AI：非敏感设置走共享内核，API Key 只保存在本机 Keystore ----

    fun loadAiSettings() {
        _state.value = _state.value.copy(
            ai = _state.value.ai.copy(loading = true, loadError = null, saveError = null, saveNotice = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.aiSettings() }
            }.onSuccess { settings ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        loading = false,
                        settings = settings,
                        editor = AiSettingsEditor.from(settings),
                        loadError = null,
                        hasKey = aiKeyConfigured(settings.baseUrl),
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        loading = false,
                        loadError = "读取 AI 设置失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun editAiSettings(editor: AiSettingsEditor) {
        _state.value = _state.value.copy(
            ai = _state.value.ai.copy(
                editor = editor,
                saveError = null,
                saveNotice = null,
                testError = null,
            ),
        )
    }

    fun saveAiSettings() {
        val ai = _state.value.ai
        if (ai.saving) return
        val problem = ai.editor.error()
        if (problem != null) {
            _state.value = _state.value.copy(ai = ai.copy(saveError = problem, saveNotice = null))
            return
        }
        val settings = ai.editor.toSettings() ?: return
        _state.value = _state.value.copy(ai = ai.copy(saving = true, saveError = null, saveNotice = null))
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.saveAiSettings(settings) }
            }.onSuccess { saved ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        saving = false,
                        settings = saved,
                        editor = AiSettingsEditor.from(saved),
                        hasKey = aiKeyConfigured(saved.baseUrl),
                        saveNotice = "已保存 AI 设置；API Key 不会发给共享内核，且仅绑定保存密钥时的服务 origin，地址变更后需重新保存。",
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        saving = false,
                        saveError = "保存 AI 设置失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun updateAiKeyDraft(value: String) {
        _state.value = _state.value.copy(
            ai = _state.value.ai.copy(keyDraft = value, keyError = null, keyNotice = null),
        )
    }

    fun beginAiTokenDanceOAuth(): String? {
        val ai = _state.value.ai
        if (!ai.settings.baseUrl.trimEnd('/').equals(TokenDanceOAuth.BASE_URL, ignoreCase = true)) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = "先保存 TokenDance 网关设置，再连接账户。"))
            return null
        }
        return runCatching { TokenDanceOAuth.createAuthorization() }
            .onSuccess { auth ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        tokenDanceVerifier = auth.verifier,
                        tokenDanceCodeDraft = "",
                        keyError = null,
                        keyNotice = "已打开 TokenDance 授权页。授权完成后复制授权码并返回此处。",
                    ),
                )
            }
            .onFailure { failure ->
                _state.value = _state.value.copy(ai = ai.copy(keyError = "创建 TokenDance 授权请求失败：${describe(failure)}"))
            }
            .getOrNull()?.url
    }

    fun updateAiTokenDanceCodeDraft(value: String) {
        _state.value = _state.value.copy(
            ai = _state.value.ai.copy(tokenDanceCodeDraft = value, keyError = null, keyNotice = null),
        )
    }

    fun exchangeAiTokenDanceCode() {
        val ai = _state.value.ai
        if (ai.tokenDanceBusy) return
        val verifier = ai.tokenDanceVerifier
        if (verifier.isNullOrBlank()) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = "授权流程已失效，请重新连接 TokenDance。"))
            return
        }
        val code = ai.tokenDanceCodeDraft.trim()
        if (code.isEmpty()) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = "请粘贴 TokenDance 授权码。"))
            return
        }
        val store = aiKeyStore
        if (store == null) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = AI_KEY_UNAVAILABLE))
            return
        }
        if (!ai.settings.baseUrl.trimEnd('/').equals(TokenDanceOAuth.BASE_URL, ignoreCase = true)) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = "当前旧版 AI 设置不是 TokenDance 网关，请先保存 TokenDance 设置。"))
            return
        }
        _state.value = _state.value.copy(ai = ai.copy(tokenDanceBusy = true, keyError = null, keyNotice = null))
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val key = TokenDanceOAuth.exchangeCode(code, verifier)
                    store.saveBinding(LEGACY_AI_PROFILE_ID, ai.settings.baseUrl, key)
                }
            }.onSuccess {
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        tokenDanceBusy = false,
                        tokenDanceVerifier = null,
                        tokenDanceCodeDraft = "",
                        hasKey = true,
                        keyError = null,
                        keyNotice = "TokenDance 已连接，密钥已使用 Android Keystore 加密保存。",
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(tokenDanceBusy = false, keyError = "TokenDance 授权失败：${describe(failure)}"),
                )
            }
        }
    }

    fun saveAiKey() {
        val ai = _state.value.ai
        if (ai.keySaving) return
        val store = aiKeyStore
        if (store == null) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = AI_KEY_UNAVAILABLE))
            return
        }
        val key = ai.keyDraft.trim()
        if (key.isEmpty()) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = "API Key 不能为空。"))
            return
        }
        val baseUrl = ai.settings.baseUrl
        _state.value = _state.value.copy(ai = ai.copy(keySaving = true, keyError = null, keyNotice = null))
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { store.saveBinding(LEGACY_AI_PROFILE_ID, baseUrl, key) }
            }.onSuccess {
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        keySaving = false,
                        keyDraft = "",
                        hasKey = true,
                        keyNotice = "已使用 Android Keystore（AES/GCM）加密保存 API Key；仅绑定 " +
                            AiKeyBinding.describe(LEGACY_AI_PROFILE_ID, baseUrl) + "。",
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        keySaving = false,
                        keyError = "保存 API Key 失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun clearAiKey() {
        val ai = _state.value.ai
        if (ai.keySaving) return
        val store = aiKeyStore
        if (store == null) {
            _state.value = _state.value.copy(ai = ai.copy(keyError = AI_KEY_UNAVAILABLE))
            return
        }
        val baseUrl = ai.settings.baseUrl
        _state.value = _state.value.copy(ai = ai.copy(keySaving = true, keyError = null, keyNotice = null))
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    store.clearBinding(LEGACY_AI_PROFILE_ID, baseUrl)
                    store.clear()
                }
            }.onSuccess {
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        keySaving = false,
                        keyDraft = "",
                        hasKey = false,
                        keyNotice = "已清除本机保存的 API Key。",
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        keySaving = false,
                        hasKey = aiKeyConfigured(baseUrl),
                        keyError = "清除 API Key 失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun testAiConnection() {
        val ai = _state.value.ai
        if (ai.testing) return
        val store = aiKeyStore
        if (store == null) {
            _state.value = _state.value.copy(ai = ai.copy(testError = AI_KEY_UNAVAILABLE))
            return
        }
        _state.value = _state.value.copy(ai = ai.copy(testing = true, test = null, testError = null))
        viewModelScope.launch {
            runCatching {
                val key = withContext(Dispatchers.IO) {
                    store.loadBinding(LEGACY_AI_PROFILE_ID, ai.settings.baseUrl)
                } ?: throw AiClientException("当前服务地址尚未绑定 API Key，请先保存密钥。")
                val result = withContext(Dispatchers.IO) {
                    aiClient.chat(
                        ai.settings,
                        key,
                        listOf(
                            AiChatMessage("system", "你是连接测试助手，只回复一句话。"),
                            AiChatMessage("user", "请回复：连接成功。"),
                        ),
                    )
                }
                AiTestUiResult(
                    elapsedMs = result.elapsedMs,
                    model = result.model,
                    reply = result.content.take(160),
                    usage = result.usage,
                )
            }.onSuccess { result ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(testing = false, test = result, testError = null),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    ai = _state.value.ai.copy(
                        testing = false,
                        test = null,
                        testError = "连接测试失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    // ---- M5.1 / 0.24 更新：检查由内核完成；下载、SHA-256 校验与安装交给客户端 ----

    private var updateCheckToken: Int = 0
    private var updateDownloadToken: Int = 0

    fun loadUpdateSettings() {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                loading = true,
                loadError = null,
                missingCore = false,
                saveError = null,
                saveNotice = null,
                settingsError = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.updateSettings() }
            }.onSuccess { settings ->
                val repo = UpdateRules.normalizeGithubRepo(settings.githubRepo)
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        loading = false,
                        storedUrl = settings.manifestUrl,
                        draft = settings.manifestUrl,
                        githubRepo = repo,
                        githubRepoDraft = repo.ifEmpty { UpdateRules.DEFAULT_GITHUB_REPO },
                        autoCheck = settings.autoCheck,
                        autoUpdate = settings.autoUpdate,
                        settingsDirty = false,
                        loadError = null,
                        missingCore = false,
                        autoCheckNote = null,
                    ),
                )
                val current = _state.value.update
                if (settings.autoCheck && !current.autoChecked) {
                    val hasManifest = UpdateRules.normalizeManifestUrl(current.storedUrl).isNotEmpty()
                    val effectiveRepo = UpdateRules.normalizeGithubRepo(
                        current.githubRepo.ifEmpty { current.githubRepoDraft },
                    )
                    _state.value = _state.value.copy(
                        update = _state.value.update.copy(autoChecked = true),
                    )
                    if (hasManifest || effectiveRepo.isNotEmpty()) {
                        checkUpdateInternal(automatic = true)
                    }
                }
            }.onFailure { failure ->
                val missing = (failure as? CoreException)
                    ?.let { CoreAvailability.isMissing(it.code) }
                    ?: false
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        loading = false,
                        missingCore = missing,
                        loadError = if (missing) null else "读取更新设置失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun editUpdateUrl(value: String) {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                draft = value,
                settingsDirty = true,
                saveError = null,
                saveNotice = null,
                settingsError = null,
                checkError = null,
            ),
        )
    }

    fun editUpdateGithubRepo(value: String) {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                githubRepoDraft = value,
                settingsDirty = true,
                saveError = null,
                saveNotice = null,
                settingsError = null,
                checkError = null,
            ),
        )
    }

    fun setAutoCheck(value: Boolean) {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                autoCheck = value,
                settingsDirty = true,
                settingsError = null,
            ),
        )
    }

    fun setAutoUpdate(value: Boolean) {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                autoUpdate = value,
                settingsDirty = true,
                settingsError = null,
            ),
        )
    }

    fun saveUpdateSettings() {
        val update = _state.value.update
        if (update.saving || update.savingSettings) return
        val urlProblem = UpdateRules.validateManifestUrl(update.draft)
        if (urlProblem != null) {
            _state.value = _state.value.copy(
                update = update.copy(saveError = urlProblem, settingsError = urlProblem, saveNotice = null),
            )
            return
        }
        val repoProblem = UpdateRules.validateGithubRepo(update.githubRepoDraft)
        if (repoProblem != null) {
            _state.value = _state.value.copy(
                update = update.copy(saveError = repoProblem, settingsError = repoProblem, saveNotice = null),
            )
            return
        }
        val url = UpdateRules.normalizeManifestUrl(update.draft)
        val repo = UpdateRules.normalizeGithubRepo(update.githubRepoDraft)
        _state.value = _state.value.copy(
            update = update.copy(
                saving = true,
                savingSettings = true,
                saveError = null,
                settingsError = null,
                saveNotice = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveUpdateSettings(
                        manifestUrl = url,
                        githubRepo = repo,
                        autoCheck = update.autoCheck,
                        autoUpdate = update.autoUpdate,
                    )
                }
            }.onSuccess { saved ->
                val savedRepo = UpdateRules.normalizeGithubRepo(saved.githubRepo)
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        saving = false,
                        savingSettings = false,
                        storedUrl = saved.manifestUrl,
                        draft = saved.manifestUrl,
                        githubRepo = savedRepo,
                        githubRepoDraft = savedRepo,
                        autoCheck = saved.autoCheck,
                        autoUpdate = saved.autoUpdate,
                        settingsDirty = false,
                        settingsError = null,
                        saveError = null,
                        saveNotice = when {
                            saved.manifestUrl.isNotBlank() -> "已保存更新设置（使用发布清单地址）。"
                            savedRepo.isNotBlank() -> "已保存更新设置（使用 GitHub Release：${UpdateRules.githubRepoLabel(savedRepo)}）。"
                            else -> "已清除发布清单地址与 GitHub 仓库。"
                        },
                    ),
                )
            }.onFailure { failure ->
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        saving = false,
                        savingSettings = false,
                        saveError = UpdateRules.describeFailure("保存更新设置", failure),
                        settingsError = UpdateRules.describeFailure("保存更新设置", failure),
                    ),
                )
            }
        }
    }

    /**
     * 检查更新。地址优先用输入框里的（未保存也能检查），否则用已保存地址；
     * GitHub 仓库同理（输入框里的非空仓库覆盖已保存仓库）。两者都为空时只在本地提示。
     */
    fun checkUpdate() {
        checkUpdateInternal(automatic = false)
    }

    private fun checkUpdateInternal(automatic: Boolean) {
        val update = _state.value.update
        if (update.checking) return
        val typed = UpdateRules.normalizeManifestUrl(update.draft)
        val url = typed.ifEmpty { UpdateRules.normalizeManifestUrl(update.storedUrl) }
        val typedRepo = UpdateRules.normalizeGithubRepo(update.githubRepoDraft)
        val storedRepo = UpdateRules.normalizeGithubRepo(update.githubRepo)
        // 仓库优先用输入框里的（加载时若未保存仓库会预填内置默认仓库），否则用已保存仓库。
        val repoOverride = typedRepo.ifEmpty { storedRepo }
        if (url.isEmpty() && repoOverride.isNullOrBlank()) {
            val message = "先填写发布清单地址或 GitHub 仓库（owner/repo），或先保存一项设置。"
            _state.value = _state.value.copy(
                update = update.copy(
                    checking = false,
                    checkError = if (automatic) null else message,
                    autoCheckNote = if (automatic) "自动检查更新未完成：$message" else null,
                    lastCheckAutomatic = automatic,
                ),
            )
            return
        }
        val problem = if (url.isNotEmpty()) UpdateRules.validateManifestUrl(url) else null
        if (problem != null) {
            _state.value = _state.value.copy(
                update = update.copy(
                    checking = false,
                    checkError = if (automatic) null else problem,
                    autoCheckNote = if (automatic) "自动检查更新未完成：$problem" else null,
                    lastCheckAutomatic = automatic,
                ),
            )
            return
        }
        val repoProblem = repoOverride?.let { UpdateRules.validateGithubRepo(it) }
        if (repoProblem != null) {
            _state.value = _state.value.copy(
                update = update.copy(
                    checking = false,
                    checkError = if (automatic) null else repoProblem,
                    autoCheckNote = if (automatic) "自动检查更新未完成：$repoProblem" else null,
                    lastCheckAutomatic = automatic,
                ),
            )
            return
        }
        val token = ++updateCheckToken
        _state.value = _state.value.copy(
            update = update.copy(
                checking = true,
                checkError = null,
                autoCheckNote = if (automatic) null else update.autoCheckNote,
                lastCheckAutomatic = automatic,
                installNotice = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.checkUpdate(
                        manifestUrl = url,
                        platform = UpdateRules.PLATFORM_ANDROID,
                        source = "auto",
                        refresh = false,
                        githubRepo = repoOverride?.takeIf { it.isNotBlank() },
                    )
                }
            }.onSuccess { result ->
                if (token != updateCheckToken) return@onSuccess
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        checking = false,
                        result = result,
                        checkError = null,
                        autoCheckNote = if (automatic && !result.available) {
                            "已自动检查更新：当前已是最新（${result.current.ifBlank { "未知版本" }}）。"
                        } else {
                            null
                        },
                        lastCheckAutomatic = automatic,
                    ),
                )
                val latest = _state.value.update
                if (latest.result?.available == true &&
                    latest.result.asset != null &&
                    latest.autoUpdate &&
                    latest.result.source == "github" &&
                    !latest.result.downloadUrl.isNullOrBlank()
                ) {
                    downloadUpdate(installAfter = false)
                }
            }.onFailure { failure ->
                if (token != updateCheckToken) return@onFailure
                val message = UpdateRules.describeFailure("检查更新", failure)
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        checking = false,
                        checkError = if (automatic) null else message,
                        autoCheckNote = if (automatic) "自动检查更新未完成：$message" else null,
                        lastCheckAutomatic = automatic,
                    ),
                )
            }
        }
    }

    /** 已下载且校验通过的更新包是否与当前结果对应。 */
    private fun currentDownloadMatches(target: File, asset: ReleaseAsset, sha: String, version: String): Boolean {
        val update = _state.value.update
        if (!target.isFile || target.length() != asset.bytes) return false
        val digest = runCatching {
            val md = java.security.MessageDigest.getInstance("SHA-256")
            target.inputStream().use { input ->
                val buffer = ByteArray(64 * 1024)
                while (true) {
                    val read = input.read(buffer)
                    if (read < 0) break
                    md.update(buffer, 0, read)
                }
            }
            md.digest().joinToString("") { java.lang.String.format(java.util.Locale.ROOT, "%02x", it.toInt() and 0xff) }
        }.getOrNull()
        return digest == sha && version.isNotBlank()
    }

    /**
     * 下载更新包到应用缓存并校验大小与 SHA-256。
     *
     * @param installAfter 为 true 时只把状态标记为可安装并提示用户点「安装更新」；
     *   真正的安装 Intent 由界面调用 [UpdateApkInstaller] 发起，ViewModel 不启动 Activity。
     */
    fun downloadUpdate(installAfter: Boolean = false) {
        val update = _state.value.update
        if (update.downloading) return
        val result = update.result
        if (result == null || !result.available) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "当前没有可下载的新版本。"),
            )
            return
        }
        val asset = result.asset
        if (asset == null) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "发布清单没有提供 Android 更新包。"),
            )
            return
        }
        val url = result.downloadUrl?.trim().orEmpty()
        if (url.isEmpty()) {
            _state.value = _state.value.copy(
                update = update.copy(
                    downloadError = "该更新源没有提供直接下载地址（请启用 GitHub Release 更新，或打开发布页手动下载）。",
                ),
            )
            return
        }
        val cacheRoot = updateCacheDir
        if (cacheRoot == null) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "当前环境不支持下载更新。"),
            )
            return
        }
        val fileProblem = UpdateDownloadRules.validateAssetFileName(asset.file)
        if (fileProblem != null) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "更新包文件名不合法：$fileProblem"),
            )
            return
        }
        val sha = UpdateDownloadRules.normalizeSha256(asset.sha256)
        if (sha == null) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "发布清单的 SHA-256 格式无效，已拒绝下载。"),
            )
            return
        }
        if (asset.bytes !in 1L..UpdateDownloadRules.MAX_DOWNLOAD_BYTES) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "更新包大小超出允许范围（1 字节到 1 GB），已拒绝下载。"),
            )
            return
        }
        if (!UpdateDownloadRules.isAllowedDownloadUrl(url)) {
            _state.value = _state.value.copy(
                update = update.copy(downloadError = "更新包地址只允许 HTTPS（本地回环地址除外），已拒绝下载。"),
            )
            return
        }
        val dirName = UpdateDownloadRules.safeVersionDir(result.latest) ?: "unknown"
        val target = File(cacheRoot, "updates/$dirName/${asset.file}")
        val token = ++updateDownloadToken

        if (currentDownloadMatches(target, asset, sha, result.latest)) {
            _state.value = _state.value.copy(
                update = update.copy(
                    downloading = false,
                    downloadedBytes = asset.bytes,
                    downloadTotalBytes = asset.bytes,
                    downloadedVersion = result.latest,
                    downloadedPath = target.absolutePath,
                    downloadError = null,
                    installError = null,
                    installNotice = "更新包 v${result.latest} 已下载并通过大小与 SHA-256 校验。",
                ),
            )
            return
        }

        _state.value = _state.value.copy(
            update = update.copy(
                downloading = true,
                downloadedBytes = 0L,
                downloadTotalBytes = asset.bytes,
                downloadedVersion = "",
                downloadedPath = null,
                downloadError = null,
                installError = null,
                installNotice = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                updateDownloader.download(
                    url = url,
                    expectedBytes = asset.bytes,
                    expectedSha256 = sha,
                    target = target,
                ) { done, total ->
                    val current = _state.value
                    if (token != updateDownloadToken || !current.update.downloading) return@download
                    _state.value = current.copy(
                        update = current.update.copy(
                            downloadedBytes = done,
                            downloadTotalBytes = if (total > 0L) total else asset.bytes,
                        ),
                    )
                }
            }.onSuccess { file ->
                if (token != updateDownloadToken) return@onSuccess
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        downloading = false,
                        downloadedBytes = asset.bytes,
                        downloadTotalBytes = asset.bytes,
                        downloadedVersion = result.latest,
                        downloadedPath = file.absolutePath,
                        downloadError = null,
                        installNotice = if (installAfter) {
                            "更新包 v${result.latest} 已下载并通过大小与 SHA-256 校验，请点击「安装更新」。"
                        } else {
                            "更新包 v${result.latest} 已下载并通过大小与 SHA-256 校验。"
                        },
                    ),
                )
            }.onFailure { failure ->
                if (token != updateDownloadToken) return@onFailure
                val message = when (failure) {
                    is UpdateDownloadException -> failure.message ?: "更新包下载失败"
                    is CancellationException -> throw failure
                    else -> "更新包下载失败：${failure.message ?: failure::class.java.simpleName}"
                }
                _state.value = _state.value.copy(
                    update = _state.value.update.copy(
                        downloading = false,
                        downloadedBytes = 0L,
                        downloadedVersion = "",
                        downloadedPath = null,
                        downloadError = message,
                        installNotice = null,
                    ),
                )
            }
        }
    }

    /** 界面启动系统安装器后，把结果（成功已交给系统 / 被系统拒绝）写回状态。 */
    fun reportInstallOutcome(error: String? = null, notice: String? = null) {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(
                installError = error,
                installNotice = notice ?: _state.value.update.installNotice,
            ),
        )
    }

    fun dismissUpdateDownloadError() {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(downloadError = null),
        )
    }

    fun dismissUpdateInstallError() {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(installError = null),
        )
    }

    fun dismissUpdateAutoCheckNote() {
        _state.value = _state.value.copy(
            update = _state.value.update.copy(autoCheckNote = null),
        )
    }

    /**
     * M4.1 AI 细化：只把探针摘要（标题/地址/表单与候选容器选择器/样例标题）发给模型；
     * 失败时保留启发式规则，只提示中文原因。
     */
    fun aiRefineCampusProposal() {
        val ai = _state.value.ai
        val current = _state.value.campusBrowser ?: return
        val probe = current.probe ?: return
        val proposal = current.proposal ?: return
        if (current.aiRefining) return
        val token = ++campusAiToken
        val projectId = _state.value.workspace?.project?.id
        val expectedSourceId = current.sourceId
        val expectedPageUrl = current.pageUrl
        val expectedProjectId = current.projectId
        if (!ai.settings.enabled) {
            _state.value = _state.value.copy(
                campusBrowser = current.copy(aiRefineError = "AI 细化未启用：请先在设置中启用 AI 并保存。"),
            )
            return
        }
        val store = aiKeyStore
        if (store == null) {
            _state.value = _state.value.copy(campusBrowser = current.copy(aiRefineError = AI_KEY_UNAVAILABLE))
            return
        }
        _state.value = _state.value.copy(
            campusBrowser = current.copy(aiRefining = true, aiRefineError = null, aiRefineNotice = null),
        )
        viewModelScope.launch {
            runCatching {
                val key = withContext(Dispatchers.IO) {
                    store.loadBinding(LEGACY_AI_PROFILE_ID, ai.settings.baseUrl)
                } ?: throw AiRefinementException("当前服务地址尚未绑定 API Key：请先在设置中保存密钥。")
                val reply = withContext(Dispatchers.IO) {
                    aiClient.chat(ai.settings, key, AiRefinement.messages(probe))
                }
                AiRefinement.apply(reply.content, probe, proposal.schema, ai.settings.model) to reply.elapsedMs
            }.onSuccess { (result, elapsedMs) ->
                val latest = _state.value.campusBrowser ?: return@onSuccess
                if (!isCurrentCampusRefine(token, projectId, expectedProjectId, expectedSourceId, expectedPageUrl, latest)) {
                    return@onSuccess
                }
                _state.value = _state.value.copy(
                    campusBrowser = latest.copy(
                        aiRefining = false,
                        proposal = latest.proposal?.copy(schema = result.schema),
                        aiRefineNotice = "AI 已细化 ${result.applied} 个选择器；${result.missing} 项沿用启发式值；" +
                            "过滤 ${result.rejected} 个探针中不存在的选择器（${elapsedMs} ms）。",
                    ),
                )
            }.onFailure { failure ->
                val latest = _state.value.campusBrowser ?: return@onFailure
                if (!isCurrentCampusRefine(token, projectId, expectedProjectId, expectedSourceId, expectedPageUrl, latest)) {
                    return@onFailure
                }
                _state.value = _state.value.copy(
                    campusBrowser = latest.copy(
                        aiRefining = false,
                        aiRefineError = "AI 细化失败，已保留启发式规则：${describe(failure)}",
                    ),
                )
            }
        }
    }

    /** AI refine results are accepted only for the same project, browser window and page URL. */
    private fun isCurrentCampusRefine(
        token: Int,
        workspaceProjectId: String?,
        browserProjectId: String,
        sourceId: String,
        pageUrl: String,
        latest: CampusBrowserUiState,
    ): Boolean = token == campusAiToken &&
        _state.value.workspace?.project?.id == workspaceProjectId &&
        latest.projectId == browserProjectId &&
        latest.sourceId == sourceId &&
        latest.pageUrl == pageUrl

    private fun aiKeyConfigured(baseUrl: String = _state.value.ai.settings.baseUrl): Boolean =
        runCatching { aiKeyStore?.hasBinding(LEGACY_AI_PROFILE_ID, baseUrl) == true }.getOrDefault(false)

    /** 把浏览器里提取到的文献收入当前课题（复用 `papers.import`）。 */
    fun importCampusExtracted() {
        val workspace = _state.value.workspace ?: return
        val browser = _state.value.campusBrowser ?: return
        val result = browser.extract ?: return
        if (browser.importing) return
        val records = CampusPageBridge.toPaperRecords(result)
        if (records.isEmpty()) {
            _state.value = _state.value.copy(
                campusBrowser = browser.copy(importError = "当前页面没有可导入的文献记录"),
            )
            return
        }
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(importing = true, importError = null),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.importPapers(workspace.project.id, records)
                }
            }.onSuccess { imported ->
                val current = _state.value.campusBrowser
                if (_state.value.workspace?.project?.id == workspace.project.id) {
                    _state.value = _state.value.copy(
                        campusBrowser = current?.copy(importing = false, importError = null),
                        notice = CampusPageBridge.importSummary(imported.imported, imported.duplicates),
                    )
                    loadStoredPapers(workspace.project.id, force = true)
                }
            }.onFailure { failure ->
                val current = _state.value.campusBrowser ?: return@onFailure
                _state.value = _state.value.copy(
                    campusBrowser = current.copy(
                        importing = false,
                        importError = "导入失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun setLiteratureQuery(query: String) {
        updateLiterature { it.copy(query = query, error = null) }
    }

    fun toggleLiteratureSource(id: String) {
        updateLiterature {
            it.copy(
                selectedSourceIds = if (id in it.selectedSourceIds) {
                    it.selectedSourceIds - id
                } else {
                    it.selectedSourceIds + id
                },
            )
        }
    }

    fun setLiteratureLimit(limit: Int) {
        updateLiterature { it.copy(limit = limit, selectedIndexes = emptySet()) }
    }

    fun toggleCampusAutoSource(id: String) {
        updateLiterature {
            val selected = it.selectedCampusSourceIds
            it.copy(
                selectedCampusSourceIds = if (id in selected) selected - id else selected + id,
            )
        }
    }

    fun searchLiterature() {
        startLiteratureSearch(smart = false)
    }

    fun smartSearchLiterature() {
        startLiteratureSearch(smart = true)
    }

    private fun isLiteratureTokenCurrent(token: Int, projectId: String): Boolean =
        token == literatureToken && _state.value.workspace?.project?.id == projectId

    private suspend fun resolveLiteratureChatProfile(): ModelProfile? {
        val store = aiKeyStore ?: return null
        val profiles = try {
            withContext(Dispatchers.IO) { repository.modelsProfilesGet().profiles }
        } catch (c: CancellationException) {
            throw c
        } catch (_: Throwable) {
            emptyList()
        }
        val usable = profiles.firstOrNull { profile ->
            ModelProfileRules.canRunOnAndroid(profile) &&
                profile.enabled &&
                profile.baseUrl.isNotBlank() &&
                profile.model.isNotBlank() &&
                runCatching { store.hasBinding(profile.id, profile.baseUrl) }.getOrDefault(false)
        }
        if (usable != null) return usable

        val settings = try {
            withContext(Dispatchers.IO) { repository.aiSettings() }
        } catch (c: CancellationException) {
            throw c
        } catch (_: Throwable) {
            null
        }
        if (settings != null && settings.enabled && settings.baseUrl.isNotBlank() && settings.model.isNotBlank() &&
            runCatching { store.hasBinding(LEGACY_AI_PROFILE_ID, settings.baseUrl) }.getOrDefault(false)
        ) {
            return ModelProfile(
                id = LEGACY_AI_PROFILE_ID,
                label = "AI 设置",
                kind = "chat",
                transport = "openai",
                baseUrl = settings.baseUrl,
                model = settings.model,
                enabled = true,
            )
        }
        return null
    }

    private suspend fun literatureBudgetNotice(projectId: String): String? {
        val summary = try {
            withContext(Dispatchers.IO) {
                repository.aiUsageSummary(projectId, AiUsageRules.localDayStartUtcIso())
            }
        } catch (c: CancellationException) {
            throw c
        } catch (_: Throwable) {
            return null
        }
        return if (summary.budget.exceeded) {
            "今日 Token 预算已用完（已用 ${summary.budget.usedInWindow} / 上限 ${summary.budget.dailyTokenLimit}）"
        } else {
            null
        }
    }

    private suspend fun callLiteratureModel(
        profile: ModelProfile,
        prepared: AiPreparedTask,
    ): AiChatResult {
        val store = aiKeyStore ?: throw AiClientException(AI_KEY_UNAVAILABLE)
        val key = withContext(Dispatchers.IO) { store.loadBinding(profile.id, profile.baseUrl) }
            ?: throw AiClientException("当前模型配置尚未绑定 API Key：请先在「模型与隐私」保存密钥。")
        val outbound = RedactionRules.redactMessages(prepared.messages).messages
        val settings = AiSettings(
            provider = "custom",
            baseUrl = profile.baseUrl,
            model = profile.model,
            temperature = prepared.temperature,
            maxTokens = prepared.maxTokens,
            enabled = true,
        )
        return aiClient.chat(settings, key, outbound)
    }

    private suspend fun recordLiteratureUsage(
        projectId: String,
        taskId: String,
        prepared: AiPreparedTask,
        profile: ModelProfile,
        reply: AiChatResult?,
        elapsedMs: Long,
        outcome: String,
    ) {
        runCatching {
            withContext(Dispatchers.IO) {
                repository.aiUsageRecord(
                    projectId = projectId,
                    taskId = taskId,
                    version = prepared.version,
                    modelId = profile.id + ":" + profile.model,
                    promptTokens = (reply?.usage?.promptTokens ?: 0).toLong(),
                    completionTokens = (reply?.usage?.completionTokens ?: 0).toLong(),
                    totalTokens = (reply?.usage?.totalTokens ?: 0).toLong(),
                    elapsedMs = elapsedMs,
                    outcome = outcome,
                )
            }
        }
    }

    private fun describeAiViolations(result: AiVerifyResult): String {
        val violations = result.violations
            .take(6)
            .joinToString("；") { if (it.detail.isBlank()) it.code else "${it.code}(${it.detail})" }
            .ifEmpty { "输出不符合任务契约" }
        // 0.23：literature.expand / literature.rank 的 ai.verify 会返回中文修复建议。
        val suggestions = result.suggestions
            .map { it.trim() }
            .filter { it.isNotEmpty() }
            .distinct()
            .take(3)
            .joinToString("；")
            .take(300)
        return if (suggestions.isBlank()) violations else "$violations；修复建议：$suggestions"
    }

    private suspend fun expandLiteratureQuery(
        projectId: String,
        query: String,
        profile: ModelProfile,
        notes: MutableList<String>,
    ): LiteratureExpandPlan? {
        return try {
            val prepared = withContext(Dispatchers.IO) {
                repository.aiTasksPrepare(
                    AiTaskContracts.TASK_LITERATURE_EXPAND,
                    buildJsonObject { put("query", query) },
                )
            }
            literatureBudgetNotice(projectId)?.let { notice ->
                notes += "$notice，未调用模型改写检索式。"
                return null
            }
            val reply = callLiteratureModel(profile, prepared)
            recordLiteratureUsage(projectId, AiTaskContracts.TASK_LITERATURE_EXPAND, prepared, profile, reply, reply.elapsedMs, "ok")
            val verify = withContext(Dispatchers.IO) {
                repository.aiVerify(AiTaskContracts.TASK_LITERATURE_EXPAND, buildJsonObject { put("reply", reply.content) })
            }
            if (!verify.ok) {
                notes += "检索式改写未通过契约校验（${describeAiViolations(verify)}），使用原检索词。"
                return null
            }
            val plan = LiteratureSmartSearch.parseExpand(reply.content)
            if (plan == null) {
                notes += "模型返回的检索式无法解析，使用原检索词。"
                return null
            }
            plan
        } catch (c: CancellationException) {
            throw c
        } catch (failure: Throwable) {
            notes += "检索式改写失败：${describe(failure)}"
            null
        }
    }

    private suspend fun rankLiteratureWithModel(
        projectId: String,
        query: String,
        candidates: List<PaperRecord>,
        profile: ModelProfile,
        notes: MutableList<String>,
    ): LiteratureRankPlan? {
        return try {
            val candidateObjects = LiteratureSmartSearch.buildRankCandidates(candidates, candidates.size)
            val prepared = withContext(Dispatchers.IO) {
                repository.aiTasksPrepare(
                    AiTaskContracts.TASK_LITERATURE_RANK,
                    buildJsonObject {
                        put("question", query)
                        put("candidates", JsonArray(candidateObjects))
                    },
                )
            }
            literatureBudgetNotice(projectId)?.let { notice ->
                notes += "$notice，未调用模型排序。"
                return null
            }
            val reply = callLiteratureModel(profile, prepared)
            recordLiteratureUsage(projectId, AiTaskContracts.TASK_LITERATURE_RANK, prepared, profile, reply, reply.elapsedMs, "ok")
            val verify = withContext(Dispatchers.IO) {
                repository.aiVerify(
                    AiTaskContracts.TASK_LITERATURE_RANK,
                    buildJsonObject {
                        put("reply", reply.content)
                        put("candidateCount", candidates.size)
                    },
                )
            }
            if (!verify.ok) {
                notes += "模型排序未通过契约校验（${describeAiViolations(verify)}）。"
                return null
            }
            val plan = LiteratureSmartSearch.parseRank(reply.content, candidates.size)
            if (plan == null) {
                notes += "模型排序结果无法解析。"
                return null
            }
            plan
        } catch (c: CancellationException) {
            throw c
        } catch (failure: Throwable) {
            notes += "模型排序失败：${describe(failure)}"
            null
        }
    }

    private fun mergeLiteratureReport(map: MutableMap<String, SourceReport>, report: SourceReport) {
        val existing = map[report.source]
        if (existing == null) {
            map[report.source] = report.copy()
            return
        }
        fun rank(status: String): Int = when (status) {
            "ok" -> 3
            "empty" -> 2
            else -> 1
        }
        val status = if (rank(report.status) > rank(existing.status)) report.status else existing.status
        val parts = mutableListOf<String>()
        existing.message?.takeIf { it.isNotBlank() }?.let { parts += it }
        report.message?.takeIf { it.isNotBlank() && existing.message?.contains(it) != true }?.let { parts += it }
        // 0.23：限流状态取 OR，提示/建议去重合并并封顶 300 字符。
        val suggestionParts = mutableListOf<String>()
        existing.suggestion?.takeIf { it.isNotBlank() }?.let { suggestionParts += it }
        report.suggestion?.takeIf { it.isNotBlank() && existing.suggestion?.contains(it) != true }?.let {
            suggestionParts += it
        }
        map[report.source] = existing.copy(
            status = status,
            count = existing.count + report.count,
            ms = existing.ms + report.ms,
            message = parts.joinToString("；").take(300).ifBlank { null },
            rateLimited = existing.rateLimited || report.rateLimited,
            suggestion = suggestionParts.joinToString("；").take(300).ifBlank { null },
        )
    }

    /**
     * 0.23：按 source 合并来源贡献（多次检索式或并发免费来源时累加原始/唯一/合并条数）。
     */
    private fun mergeLiteratureContributions(
        map: MutableMap<String, LiteratureSourceContribution>,
        contributions: List<LiteratureSourceContribution>,
    ) {
        for (item in contributions) {
            val source = item.source.trim()
            if (source.isEmpty()) continue
            val existing = map[source]
            map[source] = if (existing == null) {
                item.copy(source = source)
            } else {
                existing.copy(
                    beforeDedupe = existing.beforeDedupe + item.beforeDedupe,
                    unique = existing.unique + item.unique,
                    merged = existing.merged + item.merged,
                )
            }
        }
    }

    /**
     * 0.23：把当前检索结果、来源报告、贡献与 AI 排序元数据组装成检索报告载荷，
     * 用于 `discover.report.save` 与剪贴板 JSON 导出。
     */
    private fun buildCurrentLiteratureReportPayload(
        literature: LiteratureUiState,
        result: LiteratureSearchResult,
        returned: Int = result.results.size,
    ): JsonObject {
        val contributions = if (result.contributions.isNotEmpty()) {
            result.contributions
        } else {
            LiteratureSmartSearch.buildContributionsFromRecords(result.results)
        }
        return LiteratureSmartSearch.buildSearchReportPayload(
            query = result.query.ifBlank { literature.query.trim() },
            queries = if (literature.smartQueries.isNotEmpty()) literature.smartQueries else listOf(result.query),
            smart = literature.smartQueries.isNotEmpty() || literature.smartSummary.isNotBlank() ||
                literature.smartModelUsed || literature.smartRankUsed || literature.smartDetails.isNotEmpty(),
            modelExpandUsed = literature.smartModelUsed,
            modelRankUsed = literature.smartRankUsed,
            reports = result.reports,
            contributions = contributions,
            totalBeforeDedupe = result.totalBeforeDedupe,
            duplicatesRemoved = result.duplicatesRemoved,
            totalUnique = result.totalUnique.takeIf { it > 0 } ?: result.results.size,
            returned = returned,
            notes = listOfNotNull(literature.smartSummary.takeIf { it.isNotBlank() }),
        )
    }

    private fun startLiteratureSearch(smart: Boolean) {
        val literature = _state.value.literature
        if (literature.searching || literature.smartRunning) return
        val projectId = _state.value.workspace?.project?.id ?: return
        val query = literature.query.trim()
        if (query.length < 2) {
            updateLiterature { it.copy(error = "检索词至少需要 2 个字符") }
            return
        }
        if (query.length > 500) {
            updateLiterature { it.copy(error = "检索词不能超过 500 个字符") }
            return
        }
        val freeIds = literature.sources
            .filter { it.enabled && it.id in literature.selectedSourceIds }
            .map { it.id }
        val campusSelected = literature.campusSources.filter { it.id in literature.selectedCampusSourceIds }
        if (freeIds.isEmpty() && campusSelected.isEmpty()) {
            updateLiterature { it.copy(error = "请至少选择一个免费来源或校园数据库") }
            return
        }
        val token = ++literatureToken
        updateLiterature {
            it.copy(
                searching = true,
                smartRunning = smart,
                progress = if (smart) "准备 AI 智能检索…" else "正在聚合检索免费来源…",
                error = null,
                result = null,
                selectedIndexes = emptySet(),
                importError = null,
                importNotice = null,
                smartQueries = emptyList(),
                smartSummary = "",
                smartDetails = emptyList(),
                smartModelUsed = false,
                smartRankUsed = false,
                campusBatchStatus = null,
                reportExporting = false,
                reportExportNotice = null,
                reportExportError = null,
                reportExportJson = null,
            )
        }
        val limit = literature.limit.coerceIn(1, 50)
        viewModelScope.launch {
            try {
                var plan = LiteratureExpandPlan()
                val notes = mutableListOf<String>()
                var modelExpandUsed = false
                var profile: ModelProfile? = null
                if (smart) {
                    updateLiterature { it.copy(progress = "正在读取聊天模型配置…") }
                    profile = resolveLiteratureChatProfile()
                    if (profile == null) {
                        notes += "未配置可用的聊天模型或密钥：已使用本地关键词回退完成聚合与排序；到「模型与隐私」选择 TokenDance 或 BYOK 聊天配置并保存 API Key 后可启用 AI 改写与筛选。"
                    } else {
                        updateLiterature { it.copy(progress = "正在让 ${profile.label} 改写检索式…") }
                        val expanded = expandLiteratureQuery(projectId, query, profile, notes)
                        if (expanded != null) {
                            plan = expanded
                            modelExpandUsed = true
                        }
                    }
                }
                if (!isLiteratureTokenCurrent(token, projectId)) return@launch
                val queries = if (smart) plan.queries(query).ifEmpty { listOf(query) } else listOf(query)
                if (smart) updateLiterature { it.copy(smartQueries = queries, smartModelUsed = modelExpandUsed) }

                val freeRecords = mutableListOf<PaperRecord>()
                val reportMap = linkedMapOf<String, SourceReport>()
                val contributionMap = linkedMapOf<String, LiteratureSourceContribution>()
                var totalBefore = 0
                if (freeIds.isNotEmpty()) {
                    for ((index, currentQuery) in queries.withIndex()) {
                        updateLiterature {
                            it.copy(progress = "正在聚合检索 ${freeIds.size} 个免费来源（${index + 1}/${queries.size}）：$currentQuery…")
                        }
                        val result = withContext(Dispatchers.IO) {
                            repository.searchLiterature(currentQuery, freeIds, limit)
                        }
                        if (!isLiteratureTokenCurrent(token, projectId)) return@launch
                        freeRecords += result.results
                        totalBefore += result.totalBeforeDedupe
                        for (report in result.reports) mergeLiteratureReport(reportMap, report)
                        mergeLiteratureContributions(contributionMap, result.contributions)
                    }
                }

                val pending = PendingLiteratureAggregation(
                    token = token,
                    projectId = projectId,
                    query = query,
                    smart = smart,
                    limit = limit,
                    plan = plan,
                    freeRecords = freeRecords,
                    freeReports = reportMap.values.toList(),
                    contributions = contributionMap.values.toList(),
                    totalBeforeDedupe = totalBefore,
                    notes = notes,
                    modelExpandUsed = modelExpandUsed,
                    profile = profile,
                )
                if (campusSelected.isNotEmpty()) {
                    pendingLiteratureAggregation = pending
                    campusBatch = CampusBatchState(
                        query = query,
                        plan = plan,
                        sourceIds = campusSelected.map { it.id },
                    )
                    openNextCampusBatchSource()
                } else {
                    finalizeLiteratureAggregation(pending, emptyList(), emptyList())
                }
            } catch (c: CancellationException) {
                throw c
            } catch (failure: Throwable) {
                if (token == literatureToken && _state.value.workspace?.project?.id == projectId) {
                    updateLiterature {
                        it.copy(
                            searching = false,
                            smartRunning = false,
                            progress = null,
                            error = "检索失败：${describe(failure)}",
                        )
                    }
                }
            }
        }
    }

    private fun campusSourceQuery(source: CampusSource, batch: CampusBatchState): String =
        if (source.group == "chinese" || source.group == "channel") {
            batch.plan.chinese.ifBlank { batch.query }
        } else {
            batch.plan.english.ifBlank { batch.query }
        }

    private fun openNextCampusBatchSource() {
        val batch = campusBatch ?: return
        val projectId = pendingLiteratureAggregation?.projectId
            ?: _state.value.workspace?.project?.id
            ?: return
        while (batch.index < batch.sourceIds.size) {
            val sourceId = batch.sourceIds[batch.index]
            val source = _state.value.literature.campusSources.firstOrNull { it.id == sourceId }
            if (source == null) {
                batch.reports += SourceReport(
                    source = sourceId,
                    status = "error",
                    count = 0,
                    ms = 0,
                    message = "校园源不存在或目录已更新。",
                    suggestion = "请刷新校园源目录后重试。",
                )
                batch.index += 1
                continue
            }
            val school = _state.value.campus.selected
            val campusQuery = campusSourceQuery(source, batch)
            val target = CampusLinks.resolveForQuery(
                sourceId = sourceId,
                templates = school?.templates.orEmpty(),
                fallback = source.searchUrl,
                query = campusQuery,
            )
            if (target == null) {
                batch.reports += SourceReport(
                    source = sourceId,
                    status = "error",
                    count = 0,
                    ms = 0,
                    message = "该校园源没有可用地址。",
                    suggestion = "请检查所选学校的 WebVPN 模板，或改用目录中的其他校园源。",
                )
                batch.index += 1
                continue
            }
            reconcileCampusSession()
            val allowlist = campusAllowlist()
            val label = "自动检索 ${source.label}（${batch.index + 1}/${batch.sourceIds.size}）"
            batch.stepStartedAt = System.currentTimeMillis()
            campusAutoRequestCounter += 1
            updateLiterature {
                it.copy(
                    campusBatchStatus = "正在校园窗口$label…",
                    progress = "正在校园窗口$label…",
                )
            }
            val current = _state.value
            _state.value = current.copy(
                campusBrowser = CampusBrowserUiState(
                    url = target.url,
                    sourceId = sourceId,
                    sourceLabel = source.label,
                    school = school?.name.orEmpty(),
                    projectId = projectId,
                    allowlistOrigins = allowlist.entries,
                    pageUrl = target.url,
                    autoQuery = campusQuery,
                    autoPhase = if (target.embeddedQuery) "extract" else "search",
                    autoRequest = campusAutoRequestCounter,
                    autoRunning = true,
                    autoPaused = false,
                    autoRetries = 0,
                    autoMessage = "$label：正在加载页面…",
                ),
            )
            loadCampusPageSchemas()
            return
        }
        completeCampusBatch()
    }

    private fun pauseCampusBatch(message: String) {
        val browser = _state.value.campusBrowser ?: return
        if (campusBatch == null) return
        val current = _state.value
        _state.value = current.copy(
            campusBrowser = browser.copy(
                autoRunning = false,
                autoPaused = true,
                autoMessage = message,
            ),
            literature = current.literature.copy(
                campusBatchStatus = message,
                progress = message,
            ),
        )
    }

    private fun retryCampusAutoStep(phase: String): Boolean {
        val browser = _state.value.campusBrowser ?: return false
        if (!browser.autoRunning || browser.autoPaused || browser.autoRetries >= 2) return false
        campusAutoRequestCounter += 1
        _state.value = _state.value.copy(
            campusBrowser = browser.copy(
                autoPhase = phase,
                autoRequest = campusAutoRequestCounter,
                autoRetries = browser.autoRetries + 1,
                autoMessage = if (phase == "search") {
                    "等待页面就绪，重试查找检索框…"
                } else {
                    "等待结果渲染，重试提取…"
                },
            ),
        )
        return true
    }

    /** Callback for `sciarkCampus.autoSearch(query)` while an aggregated campus step is active. */
    fun handleCampusAutoSearchRaw(raw: String?) {
        val browser = _state.value.campusBrowser ?: return
        if (!browser.autoRunning || browser.autoPaused) return
        val parsed = runCatching { CampusPageBridge.parseAutoSearch(raw) }.getOrNull()
        if (parsed == null) {
            if (retryCampusAutoStep("search")) return
            pauseCampusBatch("自动检索未能执行：页面脚本没有返回结果。请手动检索后点「继续自动检索」。")
            return
        }
        if (parsed.submitted) {
            campusAutoRequestCounter += 1
            _state.value = _state.value.copy(
                campusBrowser = browser.copy(
                    autoPhase = "extract",
                    autoRequest = campusAutoRequestCounter,
                    autoRetries = 0,
                    autoMessage = "已提交检索，正在等待结果页…",
                ),
            )
            return
        }
        when (parsed.reason) {
            "login-wall" -> pauseCampusBatch("该来源停在登录页：请在校园窗口完成学校登录，然后点「继续自动检索」。")
            "captcha" -> pauseCampusBatch("该来源出现验证码：请在校园窗口手动完成验证，然后点「继续自动检索」。")
            "no-search-input" -> {
                if (!retryCampusAutoStep("search")) {
                    pauseCampusBatch("没有在入口页找到可用的检索框；请手动检索，或点「继续自动检索」重试。")
                }
            }
            "empty-query" -> completeCampusAutoStep(emptyList(), "检索词为空。", "error")
            else -> pauseCampusBatch("自动检索未提交（${parsed.reason}）；请手动检索后点「继续自动检索」。")
        }
    }

    private fun completeCampusAutoStep(
        records: List<PaperRecord>,
        warning: String?,
        forcedStatus: String? = null,
    ) {
        val batch = campusBatch ?: return
        val browser = _state.value.campusBrowser ?: return
        val sourceId = browser.sourceId
        val elapsed = (System.currentTimeMillis() - batch.stepStartedAt).coerceAtLeast(0L)
        val mapped = records.map { it.copy(source = sourceId) }
        if (mapped.isNotEmpty()) {
            batch.records += mapped
            batch.reports += SourceReport(
                source = sourceId,
                status = "ok",
                count = mapped.size,
                ms = elapsed,
                message = null,
                rateLimited = false,
            )
        } else {
            val isError = forcedStatus == "error"
            batch.reports += SourceReport(
                source = sourceId,
                status = if (isError) "error" else "empty",
                count = 0,
                ms = elapsed,
                message = warning?.take(300),
                rateLimited = false,
                suggestion = if (isError) {
                    "可在校园窗口手动检索后点「继续自动检索」，或改用 RIS 导入。"
                } else {
                    null
                },
            )
        }
        batch.index += 1
        if (batch.index >= batch.sourceIds.size) {
            completeCampusBatch()
        } else {
            openNextCampusBatchSource()
        }
    }

    private fun completeCampusBatch() {
        val batch = campusBatch ?: return
        campusBatch = null
        val pending = pendingLiteratureAggregation ?: return
        val current = _state.value
        _state.value = current.copy(campusBrowser = null)
        viewModelScope.launch {
            finalizeLiteratureAggregation(pending, batch.records.toList(), batch.reports.toList())
        }
    }

    /** Resume a campus batch paused on a login wall or CAPTCHA after the user finishes it manually. */
    fun resumeCampusBatch() {
        val browser = _state.value.campusBrowser ?: return
        val batch = campusBatch ?: return
        if (!browser.autoPaused) return
        batch.stepStartedAt = System.currentTimeMillis()
        openNextCampusBatchSource()
    }

    private suspend fun finalizeLiteratureAggregation(
        pending: PendingLiteratureAggregation,
        campusRecords: List<PaperRecord>,
        campusReports: List<SourceReport>,
    ) {
        if (pendingLiteratureAggregation === pending) pendingLiteratureAggregation = null
        if (!isLiteratureTokenCurrent(pending.token, pending.projectId)) return
        try {
            val merged = LiteratureSmartSearch.mergeAndDedupe(pending.freeRecords + campusRecords)
            val rawCount = pending.freeRecords.size + campusRecords.size
            val removed = (rawCount - merged.size).coerceAtLeast(0)
            val notes = pending.notes.toMutableList()
            var ranked: List<RankedPaper>
            var summary = ""
            var modelRankUsed = false
            if (merged.isEmpty()) {
                ranked = emptyList()
            } else if (pending.smart && pending.profile != null) {
                val localCandidates = LiteratureSmartSearch.heuristicRank(pending.query, merged)
                    .take(LiteratureSmartSearch.MAX_RANK_CANDIDATES)
                    .map { it.record }
                if (localCandidates.size >= LiteratureSmartSearch.MAX_RANK_CANDIDATES &&
                    merged.size > LiteratureSmartSearch.MAX_RANK_CANDIDATES
                ) {
                    notes += "候选超过 ${LiteratureSmartSearch.MAX_RANK_CANDIDATES} 篇，仅前 " +
                        "${LiteratureSmartSearch.MAX_RANK_CANDIDATES} 篇送入模型排序。"
                }
                updateLiterature {
                    it.copy(progress = "正在让 ${pending.profile.label} 分析 ${localCandidates.size} 篇候选文献…")
                }
                val rankPlan = rankLiteratureWithModel(
                    projectId = pending.projectId,
                    query = pending.query,
                    candidates = localCandidates,
                    profile = pending.profile,
                    notes = notes,
                )
                if (rankPlan != null && isLiteratureTokenCurrent(pending.token, pending.projectId)) {
                    ranked = LiteratureSmartSearch.applyRankPlan(pending.query, localCandidates, rankPlan)
                    summary = rankPlan.summary
                    modelRankUsed = true
                } else {
                    ranked = LiteratureSmartSearch.heuristicRank(pending.query, localCandidates)
                    summary = "未调用模型完成筛选：已按本地关键词匹配排序。"
                }
            } else {
                ranked = LiteratureSmartSearch.heuristicRank(pending.query, merged)
                if (pending.smart) summary = "AI 自动分析未调用模型：已完成本地关键词聚合、去重与排序。"
            }
            if (!isLiteratureTokenCurrent(pending.token, pending.projectId)) return
            val shown = ranked.take(50)
            val reports = pending.freeReports + campusReports
            val contributions = buildLiteratureContributions(pending, merged, campusReports)
            val result = LiteratureSearchResult(
                query = pending.query,
                results = shown.map { it.record },
                reports = reports,
                totalBeforeDedupe = rawCount,
                duplicatesRemoved = removed,
                contributions = contributions,
                totalUnique = merged.size,
            )
            val statusParts = mutableListOf("校园数据库 ${campusReports.size} 个 · 合并去重 $removed 条")
            if (pending.smart) {
                statusParts += if (pending.modelExpandUsed) "AI 已改写检索式" else "检索式本地回退"
                statusParts += if (modelRankUsed) "AI 已分析排序" else "排序本地回退"
            }
            if (notes.isNotEmpty()) statusParts += notes.distinct().joinToString("；")
            val batchStatus = statusParts.joinToString(" · ")
            val noteText = notes.distinct().joinToString("；")
            val summaryForUi = when {
                !pending.smart -> ""
                modelRankUsed -> summary + (if (noteText.isNotEmpty()) "（$noteText）" else "")
                pending.modelExpandUsed -> "AI 已改写检索式；排序使用本地关键词回退" +
                    (if (noteText.isNotEmpty()) "（$noteText）" else "") + "。"
                else -> summary.ifBlank { "AI 自动分析未调用模型：已完成本地关键词聚合、去重与排序。" } +
                    (if (noteText.isNotEmpty()) " $noteText" else "")
            }
            updateLiterature {
                it.copy(
                    searching = false,
                    smartRunning = false,
                    progress = null,
                    result = result,
                    error = null,
                    selectedIndexes = emptySet(),
                    smartQueries = if (pending.smart) {
                        pending.plan.queries(pending.query).ifEmpty { listOf(pending.query) }
                    } else {
                        emptyList()
                    },
                    smartSummary = summaryForUi,
                    smartDetails = if (pending.smart) shown else emptyList(),
                    smartModelUsed = pending.modelExpandUsed,
                    smartRankUsed = modelRankUsed,
                    campusBatchStatus = if (campusReports.isNotEmpty()) batchStatus else null,
                    reportExporting = false,
                    reportExportNotice = null,
                    reportExportError = null,
                    reportExportJson = null,
                )
            }
        } catch (c: CancellationException) {
            throw c
        } catch (failure: Throwable) {
            if (isLiteratureTokenCurrent(pending.token, pending.projectId)) {
                updateLiterature {
                    it.copy(
                        searching = false,
                        smartRunning = false,
                        progress = null,
                        error = "检索失败：${describe(failure)}",
                    )
                }
            }
        }
    }

    /**
     * 0.23：汇总最终来源贡献。
     * 免费来源优先采用内核 `literature.search` 返回的 contributions（多次检索式按来源累加）；
     * 校园批次没有内核贡献，按报告的 count 与最终合并记录里该来源的保留条数近似补齐。
     * 旧内核两者皆无时退回到从结果来源构造近似贡献。
     */
    private fun buildLiteratureContributions(
        pending: PendingLiteratureAggregation,
        merged: List<PaperRecord>,
        campusReports: List<SourceReport>,
    ): List<LiteratureSourceContribution> {
        val map = linkedMapOf<String, LiteratureSourceContribution>()
        mergeLiteratureContributions(map, pending.contributions)
        for (report in campusReports) {
            val source = report.source.trim()
            if (source.isEmpty()) continue
            val unique = merged.count { it.source == source }
            val before = maxOf(report.count, unique)
            mergeLiteratureContributions(
                map,
                listOf(
                    LiteratureSourceContribution(
                        source = source,
                        beforeDedupe = before,
                        unique = unique,
                        merged = (before - unique).coerceAtLeast(0),
                    ),
                ),
            )
        }
        if (map.isNotEmpty()) return map.values.toList()
        if (pending.freeReports.isEmpty() && campusReports.isEmpty()) return emptyList()
        val rawCount = pending.freeRecords.size + campusReports.sumOf { it.count }
        return LiteratureSmartSearch.buildContributionsFromRecords(merged, rawCount)
    }

    /**
     * 0.23：把当前文献检索结果保存为发现报告（`discover.report.save`），并准备缩进 JSON 供复制。
     * 需要已打开课题且当前有检索结果；旧内核没有该方法时如实提示而不崩溃。
     */
    fun exportLiteratureReport() {
        val workspace = _state.value.workspace ?: return
        val projectId = workspace.project.id
        val literature = _state.value.literature
        if (literature.reportExporting) return
        val result = literature.result
        if (projectId.isBlank() || result == null) {
            updateLiterature {
                it.copy(reportExportError = "请先完成一次文献检索，再导出 JSON 报告。")
            }
            return
        }
        val payload = buildCurrentLiteratureReportPayload(literature, result)
        val query = result.query.ifBlank { literature.query.trim() }
        updateLiterature {
            it.copy(
                reportExporting = true,
                reportExportNotice = null,
                reportExportError = null,
                reportExportJson = null,
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveDiscoveryReport(projectId, "search", query, payload)
                }
            }
            if (_state.value.workspace?.project?.id != projectId) return@launch
            outcome.onSuccess { saved ->
                val report = saved.report.takeIf { it.id.isNotBlank() || it.payload != null }
                    ?: DiscoveryReport(
                        kind = "search",
                        query = query,
                        payload = payload,
                    )
                val json = LiteratureSmartSearch.formatReportJson(report)
                val notice = if (report.id.isNotBlank()) {
                    "来源报告已保存到本机（#${report.id}）"
                } else {
                    "来源报告已保存到本机"
                }
                updateLiterature {
                    it.copy(
                        reportExporting = false,
                        reportExportNotice = notice,
                        reportExportError = null,
                        reportExportJson = json,
                    )
                }
            }.onFailure { failure ->
                val code = (failure as? CoreException)?.code
                val message = if (code == "unknown_method" || code == "unsupported_method" || code == "unsupported") {
                    "当前内核暂不支持保存发现报告（${code ?: "unsupported"}）；升级内核后可用。"
                } else {
                    "报告保存失败：${describe(failure)}"
                }
                updateLiterature {
                    it.copy(
                        reportExporting = false,
                        reportExportNotice = null,
                        reportExportError = message,
                        reportExportJson = null,
                    )
                }
            }
        }
    }

    /** 0.23：界面把 reportExportJson 复制到剪贴板后调用，清空一次性 JSON 载荷。 */
    fun consumeLiteratureReportJson() {
        updateLiterature { if (it.reportExportJson == null) it else it.copy(reportExportJson = null) }
    }

    fun dismissLiteratureReportNotice() {
        updateLiterature { it.copy(reportExportNotice = null, reportExportError = null) }
    }

    fun toggleLiteraturePaper(index: Int) {
        val literature = _state.value.literature
        val total = literature.result?.results?.size ?: return
        if (index !in 0 until total) return
        updateLiterature {
            it.copy(
                selectedIndexes = if (index in it.selectedIndexes) {
                    it.selectedIndexes - index
                } else {
                    it.selectedIndexes + index
                },
            )
        }
    }

    fun toggleAllLiteraturePapers() {
        val literature = _state.value.literature
        val total = literature.result?.results?.size ?: 0
        updateLiterature {
            it.copy(
                selectedIndexes = if (it.selectedIndexes.size >= total) {
                    emptySet()
                } else {
                    (0 until total).toSet()
                },
            )
        }
    }

    fun importSelectedPapers() {
        val workspace = _state.value.workspace ?: return
        val literature = _state.value.literature
        val result = literature.result ?: return
        if (literature.importing) return
        val records = result.results.filterIndexed { index, _ -> index in literature.selectedIndexes }
        if (records.isEmpty()) {
            updateLiterature { it.copy(importError = "请先选择要收入课题的文献", importNotice = null) }
            return
        }
        val token = ++importToken
        val searchToken = literatureToken
        updateLiterature { it.copy(importing = true, importError = null, importNotice = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.importPapers(workspace.project.id, records)
                }
            }.onSuccess { imported ->
                if (token != importToken || searchToken != literatureToken ||
                    _state.value.workspace?.project?.id != workspace.project.id
                ) {
                    return@onSuccess
                }
                val importNotice = if (imported.duplicates > 0) {
                    "已收入 ${imported.imported} 篇文献（跳过 ${imported.duplicates} 篇重复）"
                } else {
                    "已收入 ${imported.imported} 篇文献"
                }
                updateLiterature {
                    it.copy(
                        importing = false,
                        selectedIndexes = emptySet(),
                        importError = null,
                        importNotice = importNotice,
                    )
                }
                _state.value = _state.value.copy(
                    notice = if (imported.duplicates > 0) {
                        "已收入 ${imported.imported} 篇文献，跳过 ${imported.duplicates} 篇重复记录"
                    } else {
                        "已收入 ${imported.imported} 篇文献"
                    },
                )
                // 收入成功后重新读取 `papers.list`，让雷达显示课题内真实总篇数与题录。
                loadStoredPapers(workspace.project.id, force = true)
            }.onFailure { failure ->
                if (token != importToken || searchToken != literatureToken ||
                    _state.value.workspace?.project?.id != workspace.project.id
                ) {
                    return@onFailure
                }
                updateLiterature {
                    it.copy(
                        importing = false,
                        importError = "导入失败：${describe(failure)}",
                        importNotice = null,
                    )
                }
            }
        }
    }

    /**
     * 读取 `papers.list`：课题内已存文献总篇数与当前页题录。
     * DemoCore 或旧 JNI 会返回 unsupported，界面如实显示错误，不在本地臆造文献。
     */
    fun loadStoredPapers(projectId: String, force: Boolean = false) {
        if (projectId.isBlank()) return
        val library = _state.value.library
        if (library.loading && !force) return
        if (!force && library.loaded) return
        val token = ++libraryLoadToken
        _state.value = _state.value.copy(
            library = library.copy(
                projectId = projectId,
                loading = true,
                error = null,
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.listPapers(
                        projectId = projectId,
                        limit = CoreContract.DEFAULT_PAPERS_LIMIT,
                    )
                }
            }.onSuccess { result ->
                if (token != libraryLoadToken) return@onSuccess
                if (_state.value.workspace?.project?.id != projectId) return@onSuccess
                _state.value = _state.value.copy(
                    library = PapersLibraryUiState(
                        projectId = projectId,
                        total = result.total,
                        papers = result.papers,
                        loaded = true,
                    ),
                )
            }.onFailure { failure ->
                if (token != libraryLoadToken) return@onFailure
                if (_state.value.workspace?.project?.id != projectId) return@onFailure
                _state.value = _state.value.copy(
                    library = _state.value.library.copy(
                        projectId = projectId,
                        loading = false,
                        loaded = true,
                        error = "文献库读取失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun retryStoredPapers() {
        val projectId = _state.value.workspace?.project?.id ?: return
        loadStoredPapers(projectId, force = true)
    }

    /**
     * M2.2：把 SAF 选中的 PDF（已复制到应用缓存）交给 `papers.importPdf`。
     * 成功后刷新 `papers.list`，让 PDF 徽标来自内核真实响应；失败如实显示，
     * 缓存文件无论成败都会清理。DemoCore/旧 JNI 返回 unsupported 时不会伪造导入。
     */
    fun importPdf(sourcePath: String, displayName: String) {
        val workspace = _state.value.workspace ?: return
        val importing = _state.value.pdfImport.importing
        if (sourcePath.isBlank() || importing) return
        val title = PdfFiles.titleFromFileName(displayName)
        _state.value = _state.value.copy(
            pdfImport = PdfImportUiState(importing = true),
        )
        viewModelScope.launch {
            try {
                runCatching {
                    withContext(Dispatchers.IO) {
                        repository.importPdf(
                            projectId = workspace.project.id,
                            sourcePath = sourcePath,
                            title = title,
                        )
                    }
                }.onSuccess { imported ->
                    if (_state.value.workspace?.project?.id != workspace.project.id) return@onSuccess
                    val shownTitle = imported.title.ifBlank { title }
                    _state.value = _state.value.copy(
                        pdfImport = PdfImportUiState(importing = false),
                        notice = if (imported.duplicate) {
                            "已把 PDF 附加到既有文献「$shownTitle」"
                        } else {
                            "已导入 PDF「$shownTitle」"
                        },
                    )
                    loadStoredPapers(workspace.project.id, force = true)
                }.onFailure { failure ->
                    if (_state.value.workspace?.project?.id != workspace.project.id) return@onFailure
                    _state.value = _state.value.copy(
                        pdfImport = PdfImportUiState(
                            importing = false,
                            error = "PDF 导入失败：${describe(failure)}",
                        ),
                    )
                }
            } finally {
                runCatching {
                    withContext(Dispatchers.IO) {
                        File(sourcePath).takeIf { it.exists() }?.delete()
                    }
                }
            }
        }
    }

    fun dismissPdfImportError() {
        val current = _state.value.pdfImport
        if (current.error != null) {
            _state.value = _state.value.copy(pdfImport = current.copy(error = null))
        }
    }

    /**
     * M2.3a：把 SAF 读到的 RIS 文本交给 `papers.importRis`。
     *
     * Android 端只做 10 MB / 记录标记预校验；条数、去重与落库全部以内核响应为准。
     * 新增/全重复/解析为空三种结果都按内核计数展示，绝不把 0 条新增显示成成功；
     * 成功后强制刷新 `papers.list`，让文献库、标签与计数立即反映内核状态。
     */
    fun importRis(ris: String, displayName: String) {
        val workspace = _state.value.workspace ?: return
        if (ris.isBlank() || _state.value.risImport.importing) return
        val submitted = RisFiles.countRecords(ris)
        _state.value = _state.value.copy(
            risImport = RisImportUiState(importing = true, fileName = displayName),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.importRis(
                        projectId = workspace.project.id,
                        ris = ris,
                    )
                }
            }.onSuccess { imported ->
                if (_state.value.workspace?.project?.id != workspace.project.id) return@onSuccess
                val outcome = RisImportOutcome(
                    imported = imported.imported,
                    duplicates = imported.duplicates,
                    submitted = submitted,
                )
                _state.value = _state.value.copy(
                    risImport = RisImportUiState(
                        importing = false,
                        fileName = displayName,
                        outcome = outcome,
                    ),
                    notice = outcome.message,
                )
                loadStoredPapers(workspace.project.id, force = true)
            }.onFailure { failure ->
                if (_state.value.workspace?.project?.id != workspace.project.id) return@onFailure
                _state.value = _state.value.copy(
                    risImport = RisImportUiState(
                        importing = false,
                        fileName = displayName,
                        error = risImportError(failure),
                    ),
                )
            }
        }
    }

    /** 关闭 RIS 导入的结果/错误提示；文献库已刷新，不重复提交。 */
    fun dismissRisImport() {
        val current = _state.value.risImport
        if (current.outcome != null || current.error != null) {
            _state.value = _state.value.copy(
                risImport = current.copy(outcome = null, error = null),
            )
        }
    }

    /**
     * 旧 JNI（core 0.6.0）没有 `papers.importRis`，会返回 unknown_method；
     * 这里把协议错误翻译成可执行的安装提示，避免用户误以为 RIS 文件有问题。
     * DemoCore 的 unsupported 走通用分支，保留它自己的原生构建提示。
     */
    private fun risImportError(failure: Throwable): String {
        val code = (failure as? CoreException)?.code
        return if (code == "unknown_method") {
            "当前内核尚未包含 papers.importRis（需要 core 0.7.0 的 libsciark_jni.so），" +
                "RIS 未导入；请更新内核后重试"
        } else {
            "RIS 导入失败：${describe(failure)}"
        }
    }

    /**
     * M2.2：通过 `papers.pdf` 取得内核 attachments 的真实文件路径。
     * 只有预览对话框拿到路径后才创建 `PdfRenderer`；读取失败显示错误，不渲染占位页。
     */
    fun openPdfPreview(paper: StoredPaper) {
        val workspace = _state.value.workspace ?: return
        if (!paper.hasPdf) return
        val paperId = paper.id
        if (paperId.isBlank()) return
        val title = paper.title.ifBlank { "PDF 文献" }
        val token = ++pdfLoadToken
        annotationHistory.clear()
        _state.value = _state.value.copy(
            pdfPreview = PdfPreviewUiState.loading(paperId, title),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.paperPdf(workspace.project.id, paperId)
                }
            }.onSuccess { pdf ->
                if (token != pdfLoadToken) return@onSuccess
                if (_state.value.workspace?.project?.id != workspace.project.id) return@onSuccess
                _state.value = _state.value.copy(
                    pdfPreview = PdfPreviewUiState.fromPdf(paperId, title, pdf),
                )
                loadPaperAnnotations(paperId)
            }.onFailure { failure ->
                if (token != pdfLoadToken) return@onFailure
                if (_state.value.workspace?.project?.id != workspace.project.id) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = PdfPreviewUiState.failure(
                        paperId = paperId,
                        title = title,
                        message = "PDF 读取失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    fun closePdfPreview() {
        pdfLoadToken++
        annotationLoadToken++
        annotationHistory.clear()
        val preview = _state.value.pdfPreview
        if (preview.open) {
            _state.value = _state.value.copy(pdfPreview = PdfPreviewUiState())
        }
    }

    /** `PdfRenderer` 打开文件后回填真实页数；页面索引在此被约束。 */
    fun setPdfPageCount(pageCount: Int) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.loading) return
        _state.value = _state.value.copy(pdfPreview = preview.withPageCount(pageCount))
    }

    fun nextPdfPage() {
        val preview = _state.value.pdfPreview
        _state.value = _state.value.copy(pdfPreview = preview.nextPage())
    }

    fun previousPdfPage() {
        val preview = _state.value.pdfPreview
        _state.value = _state.value.copy(pdfPreview = preview.previousPage())
    }

    /** 标注列表点页码时直接跳转（1-based），并夹在真实页数内。 */
    fun jumpToPdfPage(page: Int) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.pageCount <= 0) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                pageIndex = (page - 1).coerceIn(0, preview.pageCount - 1),
            ),
        )
    }

    /** 渲染失败时由预览层回报；保留路径仅用于错误说明，不显示假页。 */
    fun setPdfPreviewError(message: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open || message.isBlank()) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(error = message, loading = false),
        )
    }

    // ---------------------------------------------------------------------
    // M3.3 PDF 标注（papers.annotations / saveAnnotation / deleteAnnotation /
    // annotatedPdf）。旧 JNI 缺这些方法时显示中文 unavailable，不伪造标注。
    // ---------------------------------------------------------------------

    fun loadPaperAnnotations(
        paperId: String = _state.value.pdfPreview.paperId,
        force: Boolean = false,
    ) {
        val workspace = _state.value.workspace ?: return
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.loading || paperId.isBlank()) return
        if (preview.annotations.loading) return
        if (!force && preview.annotations.loaded) return
        val token = ++annotationLoadToken
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(loading = true, error = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.paperAnnotations(workspace.project.id, paperId)
                }
            }.onSuccess { result ->
                if (token != annotationLoadToken) return@onSuccess
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onSuccess
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            loading = false,
                            loaded = true,
                            error = null,
                            items = result.annotations,
                        ),
                    ),
                )
            }.onFailure { failure ->
                if (token != annotationLoadToken) return@onFailure
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            loading = false,
                            loaded = true,
                            error = CoreAvailability.describe("PDF 标注", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun retryPaperAnnotations() = loadPaperAnnotations(force = true)

    fun setAnnotationTool(tool: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        val normalized = AnnotationTools.normalize(tool)
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(
                    tool = normalized,
                    saveError = null,
                    // 切到橡皮擦时取消选中，避免误以为还能拖动。
                    selectedId = if (AnnotationTools.isErase(normalized)) null else preview.annotations.selectedId,
                ),
            ),
        )
    }

    fun setAnnotationColor(color: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(
                    color = AnnotationColors.normalize(color),
                    saveError = null,
                ),
            ),
        )
    }

    /** 点选画布上的已有标注；传空或命中失败即取消选中。 */
    fun selectAnnotation(id: String?) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        val target = id?.trim().orEmpty()
        val exists = target.isNotEmpty() && preview.annotations.items.any { it.id == target }
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(selectedId = if (exists) target else null),
            ),
        )
    }

    /**
     * 拖动已有标注：dx/dy 为归一化页面坐标下的位移，同一 id 写回，
     * createdAt 由内核保持（契约：不新增方法）。
     */
    fun movePdfAnnotation(id: String, dx: Double, dy: Double) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.annotations.saving) return
        val existing = preview.annotations.items.firstOrNull { it.id == id } ?: return
        if (dx == 0.0 && dy == 0.0) return
        persistAnnotation(AnnotationGeometry.translate(existing, dx, dy), recordHistory = true)
    }

    /** 备注弹窗保存：note 与 quote 一起写回，保持同一 id。 */
    fun updatePdfAnnotationNote(id: String, note: String, quote: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.annotations.saving) return
        val existing = preview.annotations.items.firstOrNull { it.id == id } ?: return
        persistAnnotation(
            existing.copy(
                note = AnnotationGeometry.clampText(note),
                quote = AnnotationGeometry.clampText(quote),
            ),
            recordHistory = true,
        )
    }

    /** 选中标注后换色：写回同一 id，而不是新建一条。 */
    fun restyleSelectedAnnotation(color: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.annotations.saving) return
        val normalized = AnnotationColors.normalize(color)
        val id = preview.annotations.selectedId
        if (id.isNullOrBlank()) {
            setAnnotationColor(normalized)
            return
        }
        val existing = preview.annotations.items.firstOrNull { it.id == id } ?: return
        persistAnnotation(existing.copy(color = normalized), recordHistory = true)
    }

    /** 橡皮擦模式：命中已有标注即删除，删除可撤销。 */
    fun erasePdfAnnotation(id: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open || !preview.annotations.erasing) return
        if (id.isBlank()) return
        persistDelete(id, recordHistory = true)
    }

    fun undoAnnotation() = replayAnnotationHistory(undo = true)

    fun redoAnnotation() = replayAnnotationHistory(undo = false)

    /** 新建/修改统一在 ViewModel 侧夹紧几何与精度，提交前再经 DTO sanitize。 */
    fun savePdfAnnotation(annotation: PaperAnnotation) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank()) return
        val page = (preview.pageIndex + 1).coerceAtLeast(1)
        persistAnnotation(annotation.copy(page = page), recordHistory = true)
    }

    fun deletePdfAnnotation(id: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank() || id.isBlank()) return
        persistDelete(id, recordHistory = true)
    }

    /** 清空本页：逐个删除后重读，保证与服务端 upsert/幂等语义一致。 */
    fun clearPageAnnotations(ids: List<String>) {
        val workspace = _state.value.workspace ?: return
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank()) return
        val targets = ids.filter { it.isNotBlank() }.distinct()
        if (targets.isEmpty() || preview.annotations.saving) return
        val removed = preview.annotations.items.filter { it.id in targets }
        val paperId = preview.paperId
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(saving = true, saveError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    targets.forEach { id ->
                        repository.deletePaperAnnotation(workspace.project.id, paperId, id)
                    }
                    repository.paperAnnotations(workspace.project.id, paperId)
                }
            }.onSuccess { result ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onSuccess
                removed.forEach { annotation -> annotationHistory.recordRemove(annotation) }
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = null,
                            items = result.annotations,
                            lastSavedId = "",
                            selectedId = null,
                            undoDepth = annotationHistory.undoDepth,
                            redoDepth = annotationHistory.redoDepth,
                        ),
                    ),
                )
            }.onFailure { failure ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = CoreAvailability.describe("清空本页标注", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun setAnnotationExportMode(mode: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(
                    exportPagesMode = AnnotationExport.normalizeMode(mode),
                    exportError = null,
                ),
            ),
        )
    }

    fun setAnnotationExportRange(text: String) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(
                    exportRangeText = text.take(80),
                    exportError = null,
                ),
            ),
        )
    }

    fun setAnnotationExportIncludeNotes(include: Boolean) {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(exportIncludeNotes = include),
            ),
        )
    }

    /**
     * 导出带标注副本：可选页范围与备注开关，内核写
     * `<project>/exports/<paperId>-annotated.pdf`，原文件不动。
     */
    fun exportAnnotatedPdf() {
        val workspace = _state.value.workspace ?: return
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank() || preview.annotations.exporting) return
        val options = preview.annotations
        val resolved = AnnotationExport.resolve(
            mode = options.exportPagesMode,
            rangeText = options.exportRangeText,
            pageCount = preview.pageCount,
            currentPage = preview.pageIndex + 1,
        )
        if (resolved == null || resolved.isEmpty()) {
            _state.value = _state.value.copy(
                pdfPreview = preview.copy(
                    annotations = options.copy(
                        exportError = "页范围无效：请输入 1-${preview.pageCount.coerceAtLeast(1)} 之间的页码，例如 1-3,5",
                    ),
                ),
            )
            return
        }
        // 全部页时省略 pages，交给内核按默认行为处理。
        val pages = if (options.exportPagesMode == AnnotationExport.MODE_ALL) null else resolved
        val includeNotes = options.exportIncludeNotes
        val paperId = preview.paperId
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = options.copy(exporting = true, exportError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.annotatedPdf(
                        projectId = workspace.project.id,
                        paperId = paperId,
                        pages = pages,
                        includeNotes = includeNotes,
                    )
                }
            }.onSuccess { result ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onSuccess
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            exporting = false,
                            exportError = null,
                            exportPath = result.path,
                            exportPages = result.pages,
                        ),
                    ),
                )
                showNotice("已生成 ${result.pages} 页标注 PDF 副本（原文件未修改）")
            }.onFailure { failure ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            exporting = false,
                            exportError = CoreAvailability.describe("标注 PDF 导出", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun dismissAnnotationError() {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(error = null, saveError = null, exportError = null),
            ),
        )
    }

    /** 保存/写回一条标注；recordHistory=false 用于撤销/重做本身。 */
    private fun persistAnnotation(
        annotation: PaperAnnotation,
        recordHistory: Boolean,
        onComplete: ((Boolean) -> Unit)? = null,
    ) {
        val workspace = _state.value.workspace ?: return
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank() || preview.annotations.saving) return
        val paperId = preview.paperId
        val before = preview.annotations.items.firstOrNull { it.id == annotation.id && it.id.isNotBlank() }
        val sanitized = AnnotationGeometry.sanitize(annotation, paperId)
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(saving = true, saveError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.savePaperAnnotation(workspace.project.id, paperId, sanitized)
                }
            }.onSuccess { result ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onSuccess
                if (recordHistory) annotationHistory.recordSave(before, result.annotation)
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = null,
                            items = result.annotations,
                            lastSavedId = result.annotation.id,
                            selectedId = result.annotation.id.takeIf { it.isNotBlank() },
                            undoDepth = annotationHistory.undoDepth,
                            redoDepth = annotationHistory.redoDepth,
                        ),
                    ),
                )
                onComplete?.invoke(true)
            }.onFailure { failure ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = CoreAvailability.describe("PDF 标注保存", failure),
                            undoDepth = annotationHistory.undoDepth,
                            redoDepth = annotationHistory.redoDepth,
                        ),
                    ),
                )
                onComplete?.invoke(false)
            }
        }
    }

    private fun persistDelete(
        id: String,
        recordHistory: Boolean,
        onComplete: ((Boolean) -> Unit)? = null,
    ) {
        val workspace = _state.value.workspace ?: return
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.paperId.isBlank() || id.isBlank() || preview.annotations.saving) return
        val paperId = preview.paperId
        val removed = preview.annotations.items.firstOrNull { it.id == id }
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(saving = true, saveError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.deletePaperAnnotation(workspace.project.id, paperId, id)
                }
            }.onSuccess { result ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onSuccess
                if (recordHistory && removed != null) annotationHistory.recordRemove(removed)
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = null,
                            items = result.annotations,
                            lastSavedId = current.annotations.lastSavedId.takeIf { it != id }.orEmpty(),
                            selectedId = current.annotations.selectedId?.takeIf { it != id },
                            undoDepth = annotationHistory.undoDepth,
                            redoDepth = annotationHistory.redoDepth,
                        ),
                    ),
                )
                onComplete?.invoke(true)
            }.onFailure { failure ->
                val current = _state.value.pdfPreview
                if (!current.open || current.paperId != paperId) return@onFailure
                _state.value = _state.value.copy(
                    pdfPreview = current.copy(
                        annotations = current.annotations.copy(
                            saving = false,
                            saveError = CoreAvailability.describe("PDF 标注删除", failure),
                            undoDepth = annotationHistory.undoDepth,
                            redoDepth = annotationHistory.redoDepth,
                        ),
                    ),
                )
                onComplete?.invoke(false)
            }
        }
    }

    /**
     * 撤销/重做：栈先出栈再写内核；写失败时把这一步压回原栈，避免历史与
     * 服务端状态错位。
     */
    private fun replayAnnotationHistory(undo: Boolean) {
        val preview = _state.value.pdfPreview
        if (!preview.open || preview.annotations.saving) return
        val edit = if (undo) annotationHistory.undo() else annotationHistory.redo()
        if (edit == null) {
            publishAnnotationHistory()
            return
        }
        val rollback: (Boolean) -> Unit = { ok ->
            if (!ok) {
                if (undo) annotationHistory.redo() else annotationHistory.undo()
                publishAnnotationHistory()
            }
        }
        if (edit.isSave) {
            persistAnnotation(edit.annotation, recordHistory = false, onComplete = rollback)
        } else {
            persistDelete(edit.annotation.id, recordHistory = false, onComplete = rollback)
        }
    }

    private fun publishAnnotationHistory() {
        val preview = _state.value.pdfPreview
        if (!preview.open) return
        _state.value = _state.value.copy(
            pdfPreview = preview.copy(
                annotations = preview.annotations.copy(
                    undoDepth = annotationHistory.undoDepth,
                    redoDepth = annotationHistory.redoDepth,
                ),
            ),
        )
    }

    /**
     * M3 写作舱：读取 `drafts.list`，随后打开最新草稿。
     * 列表为空时在本地创建一份空白草稿（首次保存才落库）；DemoCore/旧 JNI 会返回
     * unsupported，界面如实显示错误，不生成演示草稿。
     */
    fun loadDrafts(projectId: String, force: Boolean = false) {
        if (projectId.isBlank()) return
        val current = _state.value.writing
        if (current.listLoading && !force) return
        if (!force && current.projectId == projectId && current.listLoaded) return

        val token = ++writingLoadToken
        cancelAutosave()
        _state.value = _state.value.copy(
            writing = WritingUiState(
                projectId = projectId,
                listLoading = true,
                typeset = current.typeset,
                templates = current.templates.copy(open = false, error = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.listDrafts(projectId) }
            }.onSuccess { result ->
                if (!isCurrentWriting(projectId, token)) return@onSuccess
                if (result.drafts.isEmpty()) {
                    _state.value = _state.value.copy(
                        writing = _state.value.writing.copy(
                            drafts = emptyList(),
                            listLoading = false,
                            listLoaded = true,
                            editor = WritingDrafts.blankDraft(),
                        ),
                    )
                    return@onSuccess
                }
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        drafts = result.drafts,
                        listLoading = false,
                        listLoaded = true,
                        documentLoading = true,
                    ),
                )
                loadDocument(projectId, result.drafts.first().id, token)
            }.onFailure { failure ->
                if (!isCurrentWriting(projectId, token)) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        listLoading = false,
                        listLoaded = true,
                        listError = "草稿列表读取失败：${describe(failure)}",
                        editor = null,
                    ),
                )
            }
        }
    }

    fun retryDrafts() {
        val projectId = _state.value.workspace?.project?.id ?: return
        loadDrafts(projectId, force = true)
    }

    /**
     * M3.1：读取 `latex.status`，只展示内核真实能力。
     * 旧 JNI/核心没有该方法时进入“无法读取排版状态”，按钮保持禁用，不生成 PDF。
     */
    fun loadTypesetStatus(force: Boolean = false) {
        val current = _state.value.writing
        if (current.typeset.loading) return
        if (!force && current.typeset.loaded) return

        val token = ++typesetLoadToken
        _state.value = _state.value.copy(
            writing = current.copy(
                typeset = current.typeset.copy(loading = true, error = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.latexStatus() }
            }.onSuccess { status ->
                if (token != typesetLoadToken) return@onSuccess
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        typeset = Typesetting.fromStatus(status),
                    ),
                )
            }.onFailure { failure ->
                if (token != typesetLoadToken) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        typeset = Typesetting.failure(describe(failure)),
                    ),
                )
            }
        }
    }

    fun retryTypesetStatus() {
        loadTypesetStatus(force = true)
    }

    /** 重新读取当前草稿；空白草稿没有 id，只能新建。 */
    fun retryDraftDocument() {
        val projectId = _state.value.workspace?.project?.id ?: return
        val draftId = _state.value.writing.editor?.id
        if (draftId == null) {
            startNewDraft()
            return
        }
        openDraft(projectId, draftId)
    }

    fun selectDraft(draftId: String) {
        val projectId = _state.value.workspace?.project?.id ?: return
        val writing = _state.value.writing
        if (draftId.isBlank() || writing.documentLoading) return
        if (writing.restoring) {
            showNotice("正在恢复历史版本，请稍候")
            return
        }
        if (writing.editor?.id == draftId) return
        if (writing.editor?.dirty == true) {
            showNotice("当前草稿有未保存的修改，请先保存，再切换草稿")
            return
        }
        openDraft(projectId, draftId)
    }

    fun startNewDraft() {
        val writing = _state.value.writing
        if (writing.listError != null) {
            showNotice("当前内核不支持草稿读写，无法新建草稿")
            return
        }
        if (writing.saving || writing.documentLoading || writing.restoring) return
        if (writing.editor?.dirty == true) {
            showNotice("当前草稿有未保存的修改，请先保存，再新建草稿")
            return
        }
        if (writing.editor != null && writing.editor.id == null && !writing.editor.dirty) return
        // 使仍在途的列表/草稿响应失效，避免覆盖这份新的空白草稿。
        writingLoadToken += 1
        cancelAutosave()
        _state.value = _state.value.copy(
            writing = writing.copy(
                editor = WritingDrafts.blankDraft(),
                documentLoading = false,
                documentError = null,
                saveError = null,
                lastSavedAt = "",
                autosave = AutosaveUiState(),
                citations = writing.citations.copy(
                    open = false,
                    selectedIds = emptyList(),
                    insertError = null,
                    structuredOpen = false,
                    nodes = emptyList(),
                    nodesLoading = false,
                    nodesLoaded = false,
                    nodesError = null,
                    nodeSaving = false,
                    nodeError = null,
                    nodePaperId = "",
                    nodeLocator = "",
                    nodePrefix = "",
                    nodeSuffix = "",
                    lastInsertedMarker = "",
                ),
                versions = writing.versions.copy(
                    open = false,
                    loaded = false,
                    restoreError = null,
                ),
            ),
        )
    }

    /**
     * M3.2：选中内置模板后创建一份尚未落库的草稿。
     * LaTeX 源码与初始章节标题来自 `drafts.templates`，首次自动/手动保存才写入内核。
     */
    fun startNewDraftFromTemplate(template: DraftTemplate) {
        val writing = _state.value.writing
        if (writing.listError != null) {
            showNotice("当前内核不支持草稿读写，无法从模板新建草稿")
            return
        }
        if (writing.saving || writing.documentLoading || writing.restoring) return
        if (writing.editor?.dirty == true) {
            showNotice("当前草稿有未保存的修改，请先保存，再新建草稿")
            return
        }
        writingLoadToken += 1
        cancelAutosave()
        _state.value = _state.value.copy(
            writing = writing.copy(
                editor = WritingTemplates.editorFrom(template),
                templates = writing.templates.copy(open = false),
                documentLoading = false,
                documentError = null,
                saveError = null,
                lastSavedAt = "",
                autosave = AutosaveUiState(),
                citations = writing.citations.copy(
                    open = false,
                    selectedIds = emptyList(),
                    insertError = null,
                    structuredOpen = false,
                    nodes = emptyList(),
                    nodesLoading = false,
                    nodesLoaded = false,
                    nodesError = null,
                    nodeSaving = false,
                    nodeError = null,
                    nodePaperId = "",
                    nodeLocator = "",
                    nodePrefix = "",
                    nodeSuffix = "",
                    lastInsertedMarker = "",
                ),
                versions = writing.versions.copy(
                    open = false,
                    loaded = false,
                    restoreError = null,
                ),
            ),
        )
        // 模板草稿已 dirty；若用户继续编辑，防抖会重新计时，最终自动保存到内核。
        scheduleAutosave()
    }

    fun openTemplates() {
        val writing = _state.value.writing
        if (writing.listError != null) {
            showNotice("当前内核不支持草稿模板")
            return
        }
        _state.value = _state.value.copy(writing = writing.copy(templates = writing.templates.copy(open = true)))
        if (!writing.templates.loaded && !writing.templates.loading && writing.templates.error == null) {
            loadTemplates()
        }
    }

    fun closeTemplates() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(templates = writing.templates.copy(open = false)),
        )
    }

    fun loadTemplates(force: Boolean = false) {
        val writing = _state.value.writing
        if (writing.templates.loading) return
        if (!force && writing.templates.loaded) return
        val token = ++templatesLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                templates = writing.templates.copy(
                    open = true,
                    loading = true,
                    error = null,
                ),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.draftTemplates() }
            }.onSuccess { result ->
                if (token != templatesLoadToken) return@onSuccess
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        templates = _state.value.writing.templates.copy(
                            loading = false,
                            loaded = true,
                            error = null,
                            templates = result.templates,
                        ),
                    ),
                )
            }.onFailure { failure ->
                if (token != templatesLoadToken) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        templates = _state.value.writing.templates.copy(
                            loading = false,
                            loaded = true,
                            error = "模板读取失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    fun retryTemplates() {
        loadTemplates(force = true)
    }

    fun updateDraftTitle(title: String) {
        updateEditor { WritingDrafts.withTitle(it, title) }
    }

    fun updateDraftLatexSource(source: String) {
        updateEditor { WritingDrafts.withLatexSource(it, source) }
    }

    /** 同步 Compose TextField 的光标/选区；不修改 dirty，也不重置自动保存计时。 */
    fun updateDraftLatexSelection(start: Int, end: Int) {
        updateEditor(scheduleAutosave = false) {
            WritingDrafts.withLatexSelection(it, start, end)
        }
    }

    fun selectDraftMode(mode: DraftEditorMode) {
        updateEditor(scheduleAutosave = false) { WritingDrafts.withMode(it, mode) }
    }

    fun selectDraftSection(index: Int) {
        updateEditor(scheduleAutosave = false) { WritingDrafts.withSelectedSection(it, index) }
    }

    fun updateDraftSectionContent(content: String) {
        updateEditor { editor ->
            WritingDrafts.withSectionContent(editor, editor.selectedSection, content)
        }
    }

    fun updateDraftSectionTitle(title: String) {
        updateEditor { editor ->
            WritingDrafts.withSectionTitle(editor, editor.selectedSection, title)
        }
    }

    fun addDraftSection() {
        updateEditor { WritingDrafts.addSection(it) }
    }

    /**
     * M3：`drafts.save`。内核负责生成 id/时间戳并重算字数；成功后把返回文档合并回
     * 工作副本与列表。若保存期间用户继续输入，则保留新内容并把状态重新标为未保存。
     */
    fun saveDraft() {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        if (writing.saving || writing.restoring) return
        if (editor.title.trim().isEmpty()) {
            _state.value = _state.value.copy(
                writing = writing.copy(saveError = "草稿保存失败：请先填写标题"),
            )
            return
        }
        // 手动保存优先于仍在防抖中的自动保存；取消旧任务并让其令牌失效。
        cancelAutosave()
        _state.value = _state.value.copy(
            writing = writing.copy(
                saving = true,
                saveError = null,
                autosave = writing.autosave.copy(pending = false, error = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveDraft(
                        projectId = workspace.project.id,
                        draft = WritingDrafts.toSaveRequest(editor),
                    )
                }
            }.onSuccess { document ->
                if (!isCurrentWriting(workspace.project.id, writingLoadToken)) return@onSuccess
                val current = _state.value.writing
                val latest = current.editor
                val editedMeanwhile = latest != null && latest != editor
                val merged = if (editedMeanwhile) {
                    latest.copy(
                        id = document.id.ifBlank { latest.id },
                        createdAt = document.createdAt.ifBlank { latest.createdAt },
                        updatedAt = document.updatedAt,
                        templateId = document.templateId ?: latest.templateId,
                        dirty = true,
                    )
                } else {
                    WritingDrafts.applySaved(editor, document)
                }
                _state.value = _state.value.copy(
                    writing = current.copy(
                        drafts = WritingDrafts.upsertSummary(
                            current.drafts,
                            WritingDrafts.summaryOf(document),
                        ),
                        listLoaded = true,
                        listError = null,
                        editor = merged,
                        saving = false,
                        saveError = null,
                        documentError = null,
                        lastSavedAt = document.updatedAt,
                        autosave = current.autosave.copy(
                            pending = false,
                            lastAutoSavedAt = document.updatedAt,
                            error = null,
                        ),
                    ),
                    notice = if (editedMeanwhile) {
                        "草稿「${document.title}」已保存；保存期间的新修改尚未写入"
                    } else {
                        "草稿「${document.title}」已保存"
                    },
                )
                if (editedMeanwhile) scheduleAutosave()
                maybeFinishLeaveAfterSave()
            }.onFailure { failure ->
                leaveAfterSave = false
                if (!isCurrentWriting(workspace.project.id, writingLoadToken)) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        saving = false,
                        saveError = "草稿保存失败：${describe(failure)}",
                        autosave = _state.value.writing.autosave.copy(pending = false),
                    ),
                )
            }
        }
    }

    private fun cancelAutosave() {
        autosaveToken += 1
        autosaveJob?.cancel()
        autosaveJob = null
    }

    /** 编辑后 2 秒防抖；恢复历史版本、保存中或标题为空时绝不排队。 */
    private fun scheduleAutosave() {
        val writing = _state.value.writing
        val editor = writing.editor
        if (!WritingAutosave.canSchedule(editor, writing.saving, writing.restoring)) {
            if (writing.autosave.pending) {
                cancelAutosave()
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        autosave = _state.value.writing.autosave.copy(pending = false),
                    ),
                )
            }
            return
        }
        cancelAutosave()
        val token = autosaveToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                autosave = writing.autosave.copy(pending = true, error = null),
            ),
        )
        autosaveJob = viewModelScope.launch {
            delay(WritingAutosave.DEBOUNCE_MS)
            if (token != autosaveToken) return@launch
            val projectId = _state.value.workspace?.project?.id ?: return@launch
            val current = _state.value.writing
            val latest = current.editor ?: return@launch
            if (!WritingAutosave.canSchedule(latest, current.saving, current.restoring)) return@launch
            persistAutosave(projectId, latest, token)
        }
    }

    private suspend fun persistAutosave(
        projectId: String,
        editor: DraftEditorState,
        token: Int,
    ) {
        val writing = _state.value.writing
        if (token != autosaveToken) return
        _state.value = _state.value.copy(
            writing = writing.copy(
                saving = true,
                autosave = writing.autosave.copy(pending = false, error = null),
            ),
        )
        runCatching {
            withContext(Dispatchers.IO) {
                repository.saveDraft(
                    projectId = projectId,
                    draft = WritingDrafts.toSaveRequest(editor),
                )
            }
        }.onSuccess { document ->
            if (token != autosaveToken || !isCurrentWriting(projectId, writingLoadToken)) {
                return@onSuccess
            }
            val current = _state.value.writing
            val latest = current.editor
            val editedMeanwhile = latest != null && latest != editor
            val merged = if (editedMeanwhile) {
                latest.copy(
                    id = document.id.ifBlank { latest.id },
                    createdAt = document.createdAt.ifBlank { latest.createdAt },
                    updatedAt = document.updatedAt,
                    templateId = document.templateId ?: latest.templateId,
                    dirty = true,
                )
            } else {
                WritingDrafts.applySaved(editor, document)
            }
            _state.value = _state.value.copy(
                writing = current.copy(
                    drafts = WritingDrafts.upsertSummary(
                        current.drafts,
                        WritingDrafts.summaryOf(document),
                    ),
                    listLoaded = true,
                    listError = null,
                    editor = merged,
                    saving = false,
                    saveError = null,
                    documentError = null,
                    lastSavedAt = document.updatedAt,
                    autosave = current.autosave.copy(
                        pending = false,
                        lastAutoSavedAt = document.updatedAt,
                        error = null,
                    ),
                ),
            )
            // 自动保存期间若又有输入，重新排队下一轮。
            if (editedMeanwhile) scheduleAutosave()
            maybeFinishLeaveAfterSave()
        }.onFailure { failure ->
            leaveAfterSave = false
            if (token != autosaveToken || !isCurrentWriting(projectId, writingLoadToken)) {
                return@onFailure
            }
            _state.value = _state.value.copy(
                writing = _state.value.writing.copy(
                    saving = false,
                    autosave = _state.value.writing.autosave.copy(
                        pending = false,
                        error = "自动保存失败：${describe(failure)}",
                    ),
                ),
            )
        }
    }

    fun openVersions() {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        if (editor.id == null) {
            showNotice("草稿保存后才能查看历史版本")
            return
        }
        _state.value = _state.value.copy(
            writing = writing.copy(
                versions = writing.versions.copy(open = true, restoreError = null),
            ),
        )
        if (!writing.versions.loaded && !writing.versions.loading && writing.versions.error == null) {
            loadVersions()
        }
    }

    fun closeVersions() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(versions = writing.versions.copy(open = false)),
        )
    }

    fun loadVersions(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val draftId = writing.editor?.id ?: return
        if (writing.versions.loading) return
        if (!force && writing.versions.loaded) return
        val token = ++versionsLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                versions = writing.versions.copy(
                    open = true,
                    loading = true,
                    error = null,
                ),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.draftVersions(workspace.project.id, draftId)
                }
            }.onSuccess { result ->
                if (token != versionsLoadToken) return@onSuccess
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        versions = _state.value.writing.versions.copy(
                            loading = false,
                            loaded = true,
                            error = null,
                            versions = result.versions,
                        ),
                    ),
                )
            }.onFailure { failure ->
                if (token != versionsLoadToken) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        versions = _state.value.writing.versions.copy(
                            loading = false,
                            loaded = true,
                            error = "版本历史读取失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    fun retryVersions() {
        loadVersions(force = true)
    }

    fun updateVersionLabel(label: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(versions = writing.versions.copy(label = label)),
        )
    }

    fun snapshotVersion() {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        if (!WritingHistory.canSnapshot(editor, writing.versions.snapshotting, writing.restoring)) return
        val draftId = editor.id ?: return
        val label = writing.versions.label.trim().ifBlank { null }
        _state.value = _state.value.copy(
            writing = writing.copy(
                versions = writing.versions.copy(
                    snapshotting = true,
                    error = null,
                    restoreError = null,
                ),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.snapshotDraft(workspace.project.id, draftId, label)
                }
            }.onSuccess { result ->
                val current = _state.value.writing
                val version = result.version
                _state.value = _state.value.copy(
                    writing = current.copy(
                        versions = current.versions.copy(
                            snapshotting = false,
                            loaded = true,
                            versions = WritingHistory.upsertVersion(current.versions.versions, version),
                            label = "",
                        ),
                    ),
                    notice = "已创建快照「${WritingHistory.labelOrFallback(version)}」",
                )
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        versions = current.versions.copy(
                            snapshotting = false,
                            error = "快照创建失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    /**
     * M3.2 恢复历史版本：先 `drafts.snapshot` 保存当前内容（恢复前自动快照），
     * 成功后才调用 `drafts.restore`；期间禁用自动保存，避免把恢复结果再次覆盖。
     */
    fun restoreVersion(versionId: String) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val draftId = editor.id ?: return
        if (writing.restoring || writing.versions.restoring || versionId.isBlank()) return
        val projectId = workspace.project.id
        cancelAutosave()
        val token = ++writingLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                restoring = true,
                saving = false,
                autosave = writing.autosave.copy(pending = false, error = null),
                versions = writing.versions.copy(restoring = true, restoreError = null),
            ),
        )
        viewModelScope.launch {
            // Restoring must not lose unsaved editor text: persist it before the pre-restore snapshot,
            // otherwise the snapshot (and the later restore) would capture stale database content.
            if (editor.dirty) {
                val savedBeforeRestore = runCatching {
                    withContext(Dispatchers.IO) {
                        repository.saveDraft(projectId, WritingDrafts.toSaveRequest(editor))
                    }
                }
                if (!isCurrentWriting(projectId, token)) return@launch
                val savedDocument = savedBeforeRestore.getOrNull()
                if (savedDocument == null) {
                    val current = _state.value.writing
                    _state.value = _state.value.copy(
                        writing = current.copy(
                            restoring = false,
                            versions = current.versions.copy(
                                restoring = false,
                                restoreError = "恢复前保存未保存修改失败，已取消恢复：${
                                    describe(savedBeforeRestore.exceptionOrNull() ?: IllegalStateException("unknown"))
                                }",
                            ),
                        ),
                    )
                    if (current.editor?.dirty == true) scheduleAutosave()
                    return@launch
                }
                val current = _state.value.writing
                if (current.editor == editor) {
                    _state.value = _state.value.copy(
                        writing = current.copy(
                            editor = WritingDrafts.applySaved(editor, savedDocument),
                            lastSavedAt = savedDocument.updatedAt,
                        ),
                    )
                }
            }
            val snapshotResult = runCatching {
                withContext(Dispatchers.IO) {
                    repository.snapshotDraft(
                        projectId = projectId,
                        draftId = draftId,
                        label = WritingHistory.PRE_RESTORE_LABEL,
                    )
                }
            }
            if (!isCurrentWriting(projectId, token)) return@launch
            val snapshot = snapshotResult.getOrNull()
            if (snapshot == null) {
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        restoring = false,
                        versions = current.versions.copy(
                            restoring = false,
                            restoreError = "恢复前快照创建失败，已取消恢复：${
                                describe(snapshotResult.exceptionOrNull() ?: IllegalStateException("unknown"))
                            }",
                        ),
                    ),
                )
                if (current.editor?.dirty == true) scheduleAutosave()
                return@launch
            }
            // 快照已落库：即使随后恢复失败，也应立即出现在历史列表中。
            val afterSnapshot = _state.value.writing
            _state.value = _state.value.copy(
                writing = afterSnapshot.copy(
                    versions = afterSnapshot.versions.copy(
                        versions = WritingHistory.upsertVersion(
                            afterSnapshot.versions.versions,
                            snapshot.version,
                        ),
                    ),
                ),
            )
            val restoreResult = runCatching {
                withContext(Dispatchers.IO) {
                    repository.restoreDraft(projectId, draftId, versionId)
                }
            }
            if (!isCurrentWriting(projectId, token)) return@launch
            restoreResult.onSuccess { result ->
                cancelAutosave()
                val current = _state.value.writing
                val mode = current.editor?.mode ?: DraftEditorMode.LATEX
                val section = current.editor?.selectedSection ?: 0
                _state.value = _state.value.copy(
                    writing = current.copy(
                        editor = WritingDrafts.fromDocument(
                            document = result.draft,
                            mode = mode,
                            selectedSection = section,
                        ),
                        drafts = WritingDrafts.upsertSummary(
                            current.drafts,
                            WritingDrafts.summaryOf(result.draft),
                        ),
                        listLoaded = true,
                        listError = null,
                        documentError = null,
                        saveError = null,
                        lastSavedAt = result.draft.updatedAt,
                        restoring = false,
                        autosave = AutosaveUiState(),
                        versions = current.versions.copy(
                            restoring = false,
                            restoreError = null,
                            loaded = true,
                        ),
                    ),
                    notice = "已恢复历史版本；恢复前的草稿已自动创建快照",
                )
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        restoring = false,
                        versions = current.versions.copy(
                            restoring = false,
                            restoreError = "恢复失败：${describe(failure)}",
                        ),
                    ),
                )
                if (current.editor?.dirty == true) scheduleAutosave()
            }
        }
    }

    fun openCitations() {
        val writing = _state.value.writing
        if (writing.editor == null) return
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(open = true, insertError = null),
            ),
        )
        if (!writing.citations.loaded && !writing.citations.loading && writing.citations.error == null) {
            loadCitations()
        }
    }

    fun closeCitations() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(citations = writing.citations.copy(open = false)),
        )
    }

    fun loadCitations(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        if (writing.citations.loading) return
        if (!force && writing.citations.loaded) return
        val token = ++citationsLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(
                    open = true,
                    loading = true,
                    error = null,
                ),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.listPapers(
                        projectId = workspace.project.id,
                        limit = CoreContract.MAX_PAPERS_LIMIT,
                    )
                }
            }.onSuccess { result ->
                if (token != citationsLoadToken) return@onSuccess
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            loading = false,
                            loaded = true,
                            error = null,
                            papers = result.papers,
                        ),
                    ),
                )
            }.onFailure { failure ->
                if (token != citationsLoadToken) return@onFailure
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            loading = false,
                            loaded = true,
                            error = "文献读取失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    fun retryCitations() {
        loadCitations(force = true)
    }

    fun setCitationQuery(query: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(citations = writing.citations.copy(query = query)),
        )
    }

    fun toggleCitation(paperId: String) {
        if (paperId.isBlank()) return
        val writing = _state.value.writing
        val selected = writing.citations.selectedIds
        val updated = if (paperId in selected) selected - paperId else selected + paperId
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(
                    selectedIds = updated,
                    insertError = null,
                ),
            ),
        )
    }

    /** 在 LaTeX 光标处插入 `\cite{...}`，并把 thebibliography 合并/追加到源码末尾。 */
    fun insertSelectedCitations() {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val ids = writing.citations.selectedIds
        if (ids.isEmpty() || writing.citations.inserting || writing.restoring) return
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(inserting = true, insertError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.bibtex(workspace.project.id, ids)
                }
            }.onSuccess { result ->
                val current = _state.value.writing
                val latest = current.editor ?: return@onSuccess
                val keys = result.entries.map { it.key.trim() }.filter { it.isNotEmpty() }
                if (keys.isEmpty()) {
                    _state.value = _state.value.copy(
                        writing = current.copy(
                            citations = current.citations.copy(
                                inserting = false,
                                insertError = "内核未返回可用的引用键",
                            ),
                        ),
                    )
                    return@onSuccess
                }
                val insertion = CitationText.insertCitation(
                    source = latest.latexSource,
                    cursor = latest.latexSelectionStart,
                    keys = keys,
                )
                val mergedSource = CitationText.mergeBibliography(
                    insertion.text,
                    result.thebibliography,
                )
                val updatedEditor = latest.copy(
                    latexSource = mergedSource,
                    latexSelectionStart = insertion.cursor,
                    latexSelectionEnd = insertion.cursor,
                    mode = DraftEditorMode.LATEX,
                    dirty = true,
                )
                _state.value = _state.value.copy(
                    writing = current.copy(
                        editor = updatedEditor,
                        citations = current.citations.copy(
                            open = false,
                            inserting = false,
                            insertError = null,
                            lastInsertedKeys = keys,
                        ),
                    ),
                    notice = "已在光标处插入 ${keys.size} 条引用并合并参考文献",
                )
                scheduleAutosave()
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            inserting = false,
                            insertError = "引用插入失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    // ---------------------------------------------------------------------
    // M3.3 结构化引用（drafts.citations）与 Android 原生 PDF（非 LaTeX）。
    // 旧 JNI 返回 unknown_method 时统一走 CoreAvailability 的中文 unavailable。
    // ---------------------------------------------------------------------

    fun toggleStructuredCitations() {
        val writing = _state.value.writing
        val open = !writing.citations.structuredOpen
        _state.value = _state.value.copy(
            writing = writing.copy(citations = writing.citations.copy(structuredOpen = open)),
        )
        if (!open) return
        val citations = _state.value.writing.citations
        if (!citations.loaded && !citations.loading && citations.error == null) loadCitations()
        if (!citations.nodesLoaded && !citations.nodesLoading && citations.nodesError == null) {
            loadCitationNodes()
        }
    }

    fun loadCitationNodes(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val citations = writing.citations
        if (citations.nodesLoading) return
        if (!force && citations.nodesLoaded) return
        val draftId = editor.id?.trim().orEmpty()
        if (draftId.isEmpty()) {
            // 未落库草稿没有 draftId：不伪造节点，直接提示先保存。
            _state.value = _state.value.copy(
                writing = writing.copy(
                    citations = citations.copy(
                        nodesLoading = false,
                        nodesLoaded = true,
                        nodesError = null,
                        nodes = emptyList(),
                    ),
                ),
            )
            return
        }
        val token = ++citationNodesLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = citations.copy(nodesLoading = true, nodesError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.draftCitations(workspace.project.id, draftId)
                }
            }.onSuccess { result ->
                if (token != citationNodesLoadToken) return@onSuccess
                val current = _state.value.writing
                if (current.editor?.id?.trim().orEmpty() != draftId) return@onSuccess
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            nodes = CitationNodes.sorted(result.citations),
                            nodesLoading = false,
                            nodesLoaded = true,
                            nodesError = null,
                        ),
                    ),
                )
            }.onFailure { failure ->
                if (token != citationNodesLoadToken) return@onFailure
                val current = _state.value.writing
                if (current.editor?.id?.trim().orEmpty() != draftId) return@onFailure
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            nodesLoading = false,
                            nodesLoaded = true,
                            nodesError = CoreAvailability.describe("结构化引用", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun retryCitationNodes() = loadCitationNodes(force = true)

    fun setCitationNodePaper(paperId: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(nodePaperId = paperId, nodeError = null),
            ),
        )
    }

    fun setCitationLocator(locator: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(
                    nodeLocator = CitationNodes.clampText(locator),
                    nodeError = null,
                ),
            ),
        )
    }

    fun setCitationPrefix(prefix: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(
                    nodePrefix = CitationNodes.clampText(prefix),
                    nodeError = null,
                ),
            ),
        )
    }

    fun setCitationSuffix(suffix: String) {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = writing.citations.copy(
                    nodeSuffix = CitationNodes.clampText(suffix),
                    nodeError = null,
                ),
            ),
        )
    }

    /** 选文献 + 可选定位词 → `drafts.saveCitation` → 在 LaTeX 光标处插入 `[P<n>]`。 */
    fun insertCitationNode() {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val citations = writing.citations
        if (citations.nodeSaving || writing.restoring) return
        val draftId = editor.id?.trim().orEmpty()
        if (draftId.isEmpty()) {
            _state.value = _state.value.copy(
                writing = writing.copy(
                    citations = citations.copy(nodeError = "请先保存草稿，再插入结构化引用"),
                ),
            )
            return
        }
        val paperId = citations.nodePaperId.ifBlank {
            citations.selectedIds.lastOrNull().orEmpty()
        }
        if (paperId.isBlank()) {
            _state.value = _state.value.copy(
                writing = writing.copy(
                    citations = citations.copy(nodeError = "请先选择一篇文献"),
                ),
            )
            return
        }
        val marker = CitationNodes.defaultMarker(citations.papers, paperId)
        val node = CitationNode(
            paperId = paperId,
            prefix = CitationNodes.clampText(citations.nodePrefix),
            suffix = CitationNodes.clampText(citations.nodeSuffix),
            locator = CitationNodes.clampText(citations.nodeLocator),
        )
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = citations.copy(nodeSaving = true, nodeError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveCitation(workspace.project.id, draftId, node)
                }
            }.onSuccess { result ->
                val current = _state.value.writing
                val latest = current.editor ?: return@onSuccess
                val resolved = result.citation.marker.ifBlank { marker }
                val insertion = CitationNodes.insertMarker(
                    source = latest.latexSource,
                    cursor = latest.latexSelectionStart,
                    marker = resolved,
                )
                if (insertion == null) {
                    _state.value = _state.value.copy(
                        writing = current.copy(
                            citations = current.citations.copy(
                                nodes = CitationNodes.sorted(result.citations),
                                nodesLoaded = true,
                                nodeSaving = false,
                                nodeError = "内核未返回可用的引用标记",
                            ),
                        ),
                    )
                    return@onSuccess
                }
                _state.value = _state.value.copy(
                    writing = current.copy(
                        editor = latest.copy(
                            latexSource = insertion.text,
                            latexSelectionStart = insertion.cursor,
                            latexSelectionEnd = insertion.cursor,
                            mode = DraftEditorMode.LATEX,
                            dirty = true,
                        ),
                        citations = current.citations.copy(
                            nodes = CitationNodes.sorted(result.citations),
                            nodesLoaded = true,
                            nodeSaving = false,
                            nodeError = null,
                            lastInsertedMarker = resolved,
                            nodeLocator = "",
                            nodePrefix = "",
                            nodeSuffix = "",
                        ),
                    ),
                    notice = "已插入结构化引用 $resolved，并保存到 drafts.citations",
                )
                scheduleAutosave()
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            nodeSaving = false,
                            nodeError = CoreAvailability.describe("结构化引用", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun deleteCitationNode(id: String) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val citations = writing.citations
        if (id.isBlank() || citations.nodeSaving) return
        val draftId = editor.id?.trim().orEmpty()
        if (draftId.isEmpty()) return
        _state.value = _state.value.copy(
            writing = writing.copy(
                citations = citations.copy(nodeSaving = true, nodeError = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.deleteCitation(workspace.project.id, draftId, id)
                }
            }.onSuccess { result ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            nodes = CitationNodes.sorted(result.citations),
                            nodesLoaded = true,
                            nodeSaving = false,
                            nodeError = null,
                        ),
                    ),
                )
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        citations = current.citations.copy(
                            nodeSaving = false,
                            nodeError = CoreAvailability.describe("结构化引用删除", failure),
                        ),
                    ),
                )
            }
        }
    }

    /**
     * Android 原生 PDF（非 LaTeX）：`PdfDocument` 在设备端排版并写到
     * `context.filesDir/exports/`；不声称使用 TeX，LaTeX 源码另走桌面端。
     */
    fun exportNativeTypeset(context: Context) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        if (writing.nativeTypeset.exporting) return
        val appContext = context.applicationContext
        _state.value = _state.value.copy(
            writing = writing.copy(
                nativeTypeset = writing.nativeTypeset.copy(exporting = true, error = ""),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val draftId = editor.id?.trim().orEmpty()
                    val nodes = if (writing.citations.nodes.isEmpty() && draftId.isNotEmpty()) {
                        runCatching {
                            repository.draftCitations(workspace.project.id, draftId).citations
                        }.getOrDefault(emptyList())
                    } else {
                        writing.citations.nodes
                    }
                    val document = TypesetBuilder.build(editor, nodes, _state.value.library.papers)
                    val options = writing.nativeTypeset.options
                    PdfTypesetter.export(appContext, document, options) to nodes
                }
            }.onSuccess { pair ->
                val result = pair.first
                val nodes = pair.second
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        nativeTypeset = current.nativeTypeset.copy(
                            exporting = false,
                            path = result.path,
                            pages = result.pages,
                            error = "",
                        ),
                        citations = if (nodes.isEmpty()) {
                            current.citations
                        } else {
                            current.citations.copy(
                                nodes = CitationNodes.sorted(nodes),
                                nodesLoaded = true,
                            )
                        },
                    ),
                    notice = "已生成 ${result.pages} 页原生 PDF（非 LaTeX）",
                )
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        nativeTypeset = current.nativeTypeset.copy(
                            exporting = false,
                            error = "原生 PDF 生成失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    /** 导出 `.tex` 源码供桌面端编译；Android 侧不执行 TeX 引擎。 */
    fun exportLatexSource(context: Context) {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        if (writing.nativeTypeset.exporting) return
        val appContext = context.applicationContext
        _state.value = _state.value.copy(
            writing = writing.copy(
                nativeTypeset = writing.nativeTypeset.copy(exporting = true, latexError = ""),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    val document = TypesetBuilder.build(
                        editor,
                        writing.citations.nodes,
                        _state.value.library.papers,
                    )
                    PdfTypesetter.exportLatexSource(appContext, document, editor.latexSource)
                }
            }.onSuccess { path ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        nativeTypeset = current.nativeTypeset.copy(
                            exporting = false,
                            latexPath = path,
                            latexError = "",
                        ),
                    ),
                    notice = "已导出 LaTeX 源码，请在桌面端编译",
                )
            }.onFailure { failure ->
                val current = _state.value.writing
                _state.value = _state.value.copy(
                    writing = current.copy(
                        nativeTypeset = current.nativeTypeset.copy(
                            exporting = false,
                            latexError = "LaTeX 源码导出失败：${describe(failure)}",
                        ),
                    ),
                )
            }
        }
    }

    // —— M3.4 排版设置（客户端持有，非内核方法） ——

    fun setTypesetFontSize(sizePt: Float) = updateNativeTypeset { it.withFontSize(sizePt) }

    fun setTypesetLineSpacing(spacing: Float) = updateNativeTypeset { it.withLineSpacing(spacing) }

    fun setTypesetMargin(marginPt: Float) = updateNativeTypeset { it.withMargin(marginPt) }

    fun setTypesetIncludeToc(include: Boolean) = updateNativeTypeset { it.withToc(include) }

    fun setTypesetPageNumbers(include: Boolean) = updateNativeTypeset { it.withPageNumbers(include) }

    fun resetTypesetOptions() = updateNativeTypeset { TypesetOptions.DEFAULT }

    private fun updateNativeTypeset(transform: (TypesetOptions) -> TypesetOptions) {
        val writing = _state.value.writing
        val options = transform(writing.nativeTypeset.options).sanitize()
        _state.value = _state.value.copy(
            writing = writing.copy(
                nativeTypeset = writing.nativeTypeset.copy(
                    options = options,
                    error = "",
                    latexError = "",
                ),
            ),
        )
    }

    // —— M3.4 参考文献：drafts.bibliography / drafts.renumberCitations ——

    fun loadBibliography(force: Boolean = false) {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val current = writing.bibliography
        val draftId = editor.id?.trim().orEmpty()
        if (draftId.isEmpty()) {
            _state.value = _state.value.copy(
                writing = writing.copy(
                    bibliography = current.copy(
                        open = true,
                        loading = false,
                        error = "请先保存草稿，再生成参考文献",
                    ),
                ),
            )
            return
        }
        if (current.loading && !force) return
        val token = ++bibliographyLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                bibliography = current.copy(open = true, loading = true, error = null),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.bibliography(workspace.project.id, draftId)
                }
            }.onSuccess { result ->
                val latest = _state.value.writing
                if (token != bibliographyLoadToken || !latest.bibliography.open) return@onSuccess
                _state.value = _state.value.copy(
                    writing = latest.copy(
                        bibliography = latest.bibliography.copy(
                            loading = false,
                            loaded = true,
                            error = null,
                            entries = Bibliography.merge(result.entries),
                            latex = result.latex,
                            plainText = result.plainText,
                            missingPapers = result.missingPapers,
                        ),
                    ),
                )
            }.onFailure { failure ->
                val latest = _state.value.writing
                if (token != bibliographyLoadToken || !latest.bibliography.open) return@onFailure
                _state.value = _state.value.copy(
                    writing = latest.copy(
                        bibliography = latest.bibliography.copy(
                            loading = false,
                            loaded = false,
                            error = CoreAvailability.describe("参考文献生成", failure),
                        ),
                    ),
                )
            }
        }
    }

    fun closeBibliography() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                bibliography = writing.bibliography.copy(
                    open = false,
                    renumberOpen = false,
                    error = null,
                    renumberError = null,
                ),
            ),
        )
    }

    /** 把 `\\begin{thebibliography}` 块并入 LaTeX 源码，已有同名块时整体替换。 */
    fun insertBibliographyLatex() {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val bibliography = writing.bibliography
        if (!bibliography.loaded || bibliography.latex.isBlank()) return
        val merged = CitationText.mergeBibliography(editor.latexSource, bibliography.latex)
        updateEditor {
            it.copy(
                latexSource = merged,
                latexSelectionStart = merged.length,
                latexSelectionEnd = merged.length,
                mode = DraftEditorMode.LATEX,
                dirty = true,
            )
        }
        _state.value = _state.value.copy(
            writing = _state.value.writing.copy(
                bibliography = bibliography.copy(lastInserted = "已把 LaTeX 参考文献写入源码"),
            ),
            notice = "已把参考文献（LaTeX）写入源码",
        )
    }

    /** 纯文本参考文献：有分节时追加到最后一节，否则追加到 LaTeX 正文末尾。 */
    fun insertBibliographyPlainText() {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val bibliography = writing.bibliography
        if (!bibliography.loaded || bibliography.plainText.isBlank()) return
        val block = bibliography.plainText.trim()
        if (editor.sections.isEmpty()) {
            val base = editor.latexSource.trimEnd()
            val merged = if (base.isEmpty()) block else "$base\n\n$block\n"
            updateEditor {
                it.copy(latexSource = merged, latexSelectionStart = merged.length, latexSelectionEnd = merged.length, dirty = true)
            }
        } else {
            val last = editor.sections.lastIndex
            val sections = editor.sections.mapIndexed { index, section ->
                if (index != last) {
                    section
                } else {
                    val base = section.content.trimEnd()
                    section.copy(content = if (base.isEmpty()) block else "$base\n\n$block")
                }
            }
            updateEditor { it.copy(sections = sections, dirty = true) }
        }
        _state.value = _state.value.copy(
            writing = _state.value.writing.copy(
                bibliography = bibliography.copy(lastInserted = "已把纯文本参考文献写入正文末尾"),
            ),
            notice = "已把纯文本参考文献写入正文末尾",
        )
    }

    /** 重新编号先取预览，写回正文必须由用户确认。 */
    fun requestRenumberCitations() {
        val workspace = _state.value.workspace ?: return
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val draftId = editor.id?.trim().orEmpty()
        val source = editor.latexSource
        if (draftId.isEmpty() || source.isBlank()) {
            _state.value = _state.value.copy(
                writing = writing.copy(
                    bibliography = writing.bibliography.copy(
                        open = true,
                        renumberError = "当前草稿还没有可重新编号的正文",
                    ),
                ),
            )
            return
        }
        val token = ++bibliographyLoadToken
        _state.value = _state.value.copy(
            writing = writing.copy(
                bibliography = writing.bibliography.copy(
                    loading = true,
                    error = null,
                    renumberOpen = true,
                    renumberLoading = true,
                    renumberError = null,
                    renumberReady = false,
                ),
            ),
        )
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.renumberCitations(workspace.project.id, draftId, source)
                }
            }.onSuccess { result ->
                val latest = _state.value.writing
                if (token != bibliographyLoadToken || !latest.bibliography.renumberOpen) return@onSuccess
                _state.value = _state.value.copy(
                    writing = latest.copy(
                        bibliography = latest.bibliography.copy(
                            loading = false,
                            renumberLoading = false,
                            renumberError = null,
                            renumberChanged = result.changed,
                            renumberMapping = result.mapping,
                            renumberOrphans = result.orphans,
                            renumberSource = source,
                            renumberText = result.text,
                            renumberReady = true,
                        ),
                    ),
                )
            }.onFailure { failure ->
                val latest = _state.value.writing
                if (token != bibliographyLoadToken || !latest.bibliography.renumberOpen) return@onFailure
                _state.value = _state.value.copy(
                    writing = latest.copy(
                        bibliography = latest.bibliography.copy(
                            loading = false,
                            renumberLoading = false,
                            renumberReady = false,
                            renumberError = CoreAvailability.describe("引用重新编号", failure),
                        ),
                    ),
                )
            }
        }
    }

    /** 确认后才写回正文；正文在预览期间被改动则拒绝覆盖。 */
    fun confirmRenumberCitations() {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        val bibliography = writing.bibliography
        if (!bibliography.renumberReady) return
        if (bibliography.renumberSource != editor.latexSource) {
            _state.value = _state.value.copy(
                writing = writing.copy(
                    bibliography = bibliography.copy(renumberError = "正文已修改，请重新生成编号预览"),
                ),
            )
            return
        }
        if (bibliography.renumberChanged) {
            val text = bibliography.renumberText
            updateEditor {
                it.copy(
                    latexSource = text,
                    latexSelectionStart = text.length,
                    latexSelectionEnd = text.length,
                    dirty = true,
                )
            }
        }
        val count = bibliography.renumberMapping.size
        _state.value = _state.value.copy(
            writing = _state.value.writing.copy(
                bibliography = _state.value.writing.bibliography.copy(
                    renumberOpen = false,
                    renumberReady = false,
                    lastInserted = if (bibliography.renumberChanged) "已重新编号 $count 处引用" else "引用编号无需调整",
                ),
            ),
            notice = if (bibliography.renumberChanged) "已重新编号 $count 处引用" else "引用编号无需调整",
        )
    }

    fun cancelRenumberCitations() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                bibliography = writing.bibliography.copy(
                    renumberOpen = false,
                    renumberReady = false,
                    renumberError = null,
                ),
            ),
        )
    }

    fun dismissBibliographyError() {
        val writing = _state.value.writing
        _state.value = _state.value.copy(
            writing = writing.copy(
                bibliography = writing.bibliography.copy(error = null, renumberError = null),
            ),
        )
    }

    private fun openDraft(projectId: String, draftId: String) {
        val token = ++writingLoadToken
        cancelAutosave()
        _state.value = _state.value.copy(
            writing = _state.value.writing.copy(
                documentLoading = true,
                documentError = null,
                saveError = null,
                autosave = AutosaveUiState(),
                citations = _state.value.writing.citations.copy(
                    open = false,
                    selectedIds = emptyList(),
                    insertError = null,
                    structuredOpen = false,
                    nodes = emptyList(),
                    nodesLoading = false,
                    nodesLoaded = false,
                    nodesError = null,
                    nodeSaving = false,
                    nodeError = null,
                    nodePaperId = "",
                    nodeLocator = "",
                    nodePrefix = "",
                    nodeSuffix = "",
                    lastInsertedMarker = "",
                ),
                versions = _state.value.writing.versions.copy(
                    open = false,
                    loaded = false,
                    restoreError = null,
                ),
            ),
        )
        viewModelScope.launch { loadDocument(projectId, draftId, token) }
    }

    private suspend fun loadDocument(projectId: String, draftId: String?, token: Int) {
        runCatching {
            withContext(Dispatchers.IO) { repository.getDraft(projectId, draftId) }
        }.onSuccess { document ->
            if (!isCurrentWriting(projectId, token)) return@onSuccess
            cancelAutosave()
            val current = _state.value.writing
            _state.value = _state.value.copy(
                writing = current.copy(
                    editor = WritingDrafts.fromDocument(document),
                    documentLoading = false,
                    documentError = null,
                    saveError = null,
                    lastSavedAt = document.updatedAt,
                    autosave = AutosaveUiState(),
                    citations = current.citations.copy(
                        open = false,
                        selectedIds = emptyList(),
                        insertError = null,
                        structuredOpen = false,
                        nodes = emptyList(),
                        nodesLoading = false,
                        nodesLoaded = false,
                        nodesError = null,
                        nodeSaving = false,
                        nodeError = null,
                        nodePaperId = "",
                        nodeLocator = "",
                        nodePrefix = "",
                        nodeSuffix = "",
                        lastInsertedMarker = "",
                    ),
                    versions = current.versions.copy(
                        open = false,
                        loaded = false,
                        restoreError = null,
                    ),
                ),
            )
        }.onFailure { failure ->
            if (!isCurrentWriting(projectId, token)) return@onFailure
            _state.value = _state.value.copy(
                writing = _state.value.writing.copy(
                    documentLoading = false,
                    documentError = "草稿读取失败：${describe(failure)}",
                ),
            )
        }
    }

    private fun isCurrentWriting(projectId: String, token: Int): Boolean =
        token == writingLoadToken && _state.value.workspace?.project?.id == projectId

    private fun updateEditor(
        scheduleAutosave: Boolean = true,
        transform: (DraftEditorState) -> DraftEditorState,
    ) {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        _state.value = _state.value.copy(
            writing = writing.copy(editor = transform(editor), saveError = null),
        )
        if (scheduleAutosave) scheduleAutosave()
    }

    // ---------------------------------------------------------------------
    // M4.2 计算任务（只读）：记录由桌面端写入同一份项目库
    // ---------------------------------------------------------------------

    /**
     * 读取当前项目的计算任务（newest first）。
     *
     * Android 没有运行器：这里只调用 `jobs.list`，不创建、不运行、不取消任务。
     * [force] 用于「重试 / 刷新」，否则已加载过的同一项目直接复用。
     */
    fun loadJobs(force: Boolean = false) {
        val project = _state.value.workspace?.project ?: return
        val current = _state.value.jobs
        if (current.loading) return
        if (!force && current.loaded && current.projectId == project.id) return
        val token = ++jobsToken
        updateJobs {
            it.copy(
                projectId = project.id,
                loading = true,
                error = null,
                // 本项目刷新时保留展开位置；换项目则整体收起。
                expandedId = it.expandedId.takeIf { _ -> it.projectId == project.id && !force },
                detail = null,
                detailError = null,
                detailLoading = false,
            )
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.jobs(project.id) }
            }.onSuccess { result ->
                if (!isCurrentJobs(project.id, token)) return@onSuccess
                updateJobs { state ->
                    // 刷新后任务可能已消失：展开项不在新列表里时收起，避免空白日志块。
                    val expanded = state.expandedId?.takeIf { id -> result.jobs.any { it.id == id } }
                    state.copy(
                        items = result.jobs,
                        loading = false,
                        loaded = true,
                        error = null,
                        expandedId = expanded,
                        detail = null,
                        detailLoading = false,
                    )
                }
            }.onFailure { failure ->
                if (!isCurrentJobs(project.id, token)) return@onFailure
                updateJobs {
                    it.copy(
                        loading = false,
                        loaded = true,
                        error = "计算任务读取失败：${describe(failure)}",
                    )
                }
            }
        }
    }

    /** 错误态「重试」：强制重新读取列表。 */
    fun retryJobs() {
        loadJobs(force = true)
    }

    /**
     * 点击任务卡片：已展开则收起；否则展开，并用 `jobs.get` 拉取最新单条记录。
     * 列表项本身也带日志尾部，接口返回前先显示，避免空白。
     */
    fun toggleJob(jobId: String) {
        if (jobId.isBlank()) return
        val project = _state.value.workspace?.project ?: return
        val current = _state.value.jobs
        if (current.projectId != project.id) return
        if (current.expandedId == jobId) {
            updateJobs {
                it.copy(
                    expandedId = null,
                    detail = null,
                    detailLoading = false,
                    detailError = null,
                )
            }
            return
        }
        updateJobs {
            it.copy(
                expandedId = jobId,
                detail = null,
                detailLoading = true,
                detailError = null,
            )
        }
        loadJobDetail(project.id, jobId)
    }

    /** 展开的日志读取失败时「重试」：只重读当前任务，不收起卡片。 */
    fun retryJobDetail(jobId: String) {
        val project = _state.value.workspace?.project ?: return
        val current = _state.value.jobs
        if (current.projectId != project.id || current.expandedId != jobId) return
        updateJobs { it.copy(detailLoading = true, detailError = null) }
        loadJobDetail(project.id, jobId)
    }

    private fun loadJobDetail(projectId: String, jobId: String) {
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.job(projectId, jobId) }
            }.onSuccess { job ->
                val current = _state.value.jobs
                if (current.projectId != projectId || current.expandedId != jobId) return@onSuccess
                _state.value = _state.value.copy(
                    jobs = current.copy(
                        detail = job,
                        detailLoading = false,
                        detailError = null,
                        // 用最新记录替换列表项，退出码与状态不陈旧。
                        items = current.items.map { if (it.id == jobId) job else it },
                    ),
                )
            }.onFailure { failure ->
                val current = _state.value.jobs
                if (current.projectId != projectId || current.expandedId != jobId) return@onFailure
                _state.value = _state.value.copy(
                    jobs = current.copy(
                        detailLoading = false,
                        detailError = "任务记录读取失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    private fun updateJobs(transform: (JobsUiState) -> JobsUiState) {
        _state.value = _state.value.copy(jobs = transform(_state.value.jobs))
    }

    private fun isCurrentJobs(projectId: String, token: Int): Boolean =
        token == jobsToken && _state.value.workspace?.project?.id == projectId

    fun showNotice(message: String?) {
        _state.value = _state.value.copy(notice = message)
    }

    private fun updateLiterature(transform: (LiteratureUiState) -> LiteratureUiState) {
        _state.value = _state.value.copy(literature = transform(_state.value.literature))
    }

    private fun applyBootstrap(result: BootstrapResult) {
        _state.value = _state.value.copy(
            settings = result.settings,
            dataDir = result.dataDir,
            launch = LaunchUiState(
                projects = result.projects.sortedByDescending { it.updatedAt },
                loading = false,
                error = null,
            ),
        )
    }

    // ── M4.3 局域网协作（Android 只读：发现、加入、读摘要） ─────────────────────

    private fun updateLan(transform: (LanUiState) -> LanUiState) {
        _state.value = _state.value.copy(lan = transform(_state.value.lan))
    }

    /** 内核 0.13.0 还没有 `lan.*`：界面降级为本地缓存，不把它当成普通故障。 */
    private fun isMissingLanSupport(failure: Throwable): Boolean =
        failure is CoreException && (failure.code == "unknown_method" || failure.code == "unsupported")

    private fun lanFailure(failure: Throwable): String = when (failure) {
        is LanPeerException -> failure.message ?: "局域网操作失败"
        is LanVaultException -> failure.message ?: "配对密钥保存失败"
        is LanStorageException -> failure.message ?: "局域网本地数据写入失败"
        else -> describe(failure)
    }

    private fun lanGrantViews(grants: List<LanGrant>, pairs: List<LanPairing>): List<LanGrantView> {
        val vault = lanStores?.vault
        return grants.map { grant ->
            val pairing = pairs.firstOrNull { it.grantId == grant.grantId }
            val secret = runCatching { vault?.has(grant.grantId) == true }.getOrDefault(false)
            LanGrantView(grant = grant, pairing = pairing, secretAvailable = secret)
        }
    }

    private fun refreshLanIdentityCache(identity: LanLocalIdentity) {
        lanLocalIdentity = identity
        runCatching { lanStores?.identity?.save(identity) }
    }

    /**
     * 读取本机身份、授权列表与审计。
     *
     * `lan.identity` 失败但缓存可用时照常显示身份（0.13.0 内核降级路径）；
     * 加入/摘要仍然需要 0.14.0 的 `lan.importGrant`。
     */
    fun loadLan(force: Boolean = false) {
        val current = _state.value.lan
        if (current.loading) return
        if (!force && current.loaded) return
        val token = ++lanLoadToken
        updateLan { it.copy(loading = true, error = null) }
        viewModelScope.launch {
            val identityResult = runCatching {
                withContext(Dispatchers.IO) { repository.lanIdentity() }
            }
            val grantsResult = runCatching {
                withContext(Dispatchers.IO) { repository.lanGrants() }
            }
            val auditResult = runCatching {
                withContext(Dispatchers.IO) { repository.lanAudit(limit = 50) }
            }
            if (token != lanLoadToken) return@launch

            val identity = identityResult.getOrNull()?.let { result ->
                LanLocalIdentity(
                    deviceId = result.device.deviceId,
                    name = result.device.name,
                    accountEmail = result.account?.email.orEmpty(),
                    accountDisplayName = result.account?.displayName.orEmpty(),
                    updatedAt = result.device.updatedAt,
                )
            } ?: lanStores?.identity?.load() ?: lanLocalIdentity
            if (identity.deviceId.isNotBlank()) refreshLanIdentityCache(identity)

            val pairs = runCatching { lanStores?.pairs?.all() ?: emptyList() }.getOrDefault(emptyList())
            val grants = grantsResult.getOrDefault(emptyList())
            val coreSupportsLan = identityResult.isSuccess || grantsResult.isSuccess
            val identityError = identityResult.exceptionOrNull()?.let { failure ->
                if (isMissingLanSupport(failure)) null else "本机身份读取失败：${describe(failure)}"
            }
            val grantsError = grantsResult.exceptionOrNull()?.let { failure ->
                when {
                    isMissingLanSupport(failure) -> "共享内核还没有 lan.* 接口，暂不能读取授权列表；升级内核后自动恢复。"
                    else -> "授权列表读取失败：${describe(failure)}"
                }
            }
            val auditError = auditResult.exceptionOrNull()?.let { failure ->
                if (isMissingLanSupport(failure)) null else "审计记录读取失败：${describe(failure)}"
            }
            updateLan {
                it.copy(
                    loaded = true,
                    loading = false,
                    error = if (identityResult.isFailure && grantsResult.isFailure && !coreSupportsLan) {
                        "共享内核仍是 0.13.0：LAN 身份用本机缓存，加入与摘要需要 0.14.0。"
                    } else {
                        null
                    },
                    identity = identity,
                    identityError = identityError,
                    coreSupportsLan = coreSupportsLan,
                    grants = grants,
                    grantViews = lanGrantViews(grants, pairs),
                    grantsError = grantsError,
                    pairs = pairs,
                    audit = auditResult.getOrDefault(emptyList()),
                    auditError = auditError,
                )
            }
        }
    }

    fun saveLanIdentity(rawName: String) {
        val name = rawName.trim()
        if (name.isEmpty() || name.length > 60) {
            updateLan { it.copy(identityError = "设备名需为 1..60 个字符。") }
            return
        }
        updateLan { it.copy(identitySaving = true, identityError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.lanSaveIdentity(name) }
            }.onSuccess { device ->
                val identity = lanLocalIdentity.copy(
                    deviceId = device.deviceId.ifBlank { lanLocalIdentity.deviceId },
                    name = device.name.ifBlank { name },
                    updatedAt = device.updatedAt,
                )
                refreshLanIdentityCache(identity)
                updateLan { it.copy(identitySaving = false, identity = identity, identityError = null) }
                showNotice("设备名已保存。")
            }.onFailure { failure ->
                if (isMissingLanSupport(failure)) {
                    val identity = lanLocalIdentity.copy(name = name)
                    refreshLanIdentityCache(identity)
                    updateLan { it.copy(identitySaving = false, identity = identity, identityError = null) }
                    showNotice("已保存到本机；共享内核升级到 0.14.0 后会写入内核记录。")
                } else {
                    updateLan { it.copy(identitySaving = false, identityError = "设备名保存失败：${describe(failure)}") }
                }
            }
        }
    }

    fun saveLanAccount(rawEmail: String, rawDisplayName: String) {
        val email = rawEmail.trim()
        val displayName = rawDisplayName.trim()
        if (!EMAIL_PATTERN.matches(email)) {
            updateLan { it.copy(identityError = "邮箱格式不正确。") }
            return
        }
        if (displayName.length > 60) {
            updateLan { it.copy(identityError = "显示名最多 60 个字符。") }
            return
        }
        updateLan { it.copy(accountSaving = true, identityError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.lanSaveAccount(email, displayName) }
            }.onSuccess { account ->
                val identity = lanLocalIdentity.copy(
                    accountEmail = account?.email ?: email,
                    accountDisplayName = account?.displayName ?: displayName,
                )
                refreshLanIdentityCache(identity)
                updateLan { it.copy(accountSaving = false, identity = identity, identityError = null) }
                showNotice("账号标签已保存；发现广播会显示这个标签。")
            }.onFailure { failure ->
                if (isMissingLanSupport(failure)) {
                    val identity = lanLocalIdentity.copy(accountEmail = email, accountDisplayName = displayName)
                    refreshLanIdentityCache(identity)
                    updateLan { it.copy(accountSaving = false, identity = identity, identityError = null) }
                    showNotice("已保存到本机；共享内核升级到 0.14.0 后会写入内核记录。")
                } else {
                    updateLan { it.copy(accountSaving = false, identityError = "账号标签保存失败：${describe(failure)}") }
                }
            }
        }
    }

    fun clearLanAccount() {
        updateLan { it.copy(accountSaving = true, identityError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.lanClearAccount() }
            }.onSuccess {
                val identity = lanLocalIdentity.copy(accountEmail = "", accountDisplayName = "")
                refreshLanIdentityCache(identity)
                updateLan { it.copy(accountSaving = false, identity = identity, identityError = null) }
                showNotice("已清除账号标签。")
            }.onFailure { failure ->
                if (isMissingLanSupport(failure)) {
                    val identity = lanLocalIdentity.copy(accountEmail = "", accountDisplayName = "")
                    refreshLanIdentityCache(identity)
                    updateLan { it.copy(accountSaving = false, identity = identity, identityError = null) }
                    showNotice("已清除本机缓存；升级内核后再同步清空内核记录。")
                } else {
                    updateLan { it.copy(accountSaving = false, identityError = "清除失败：${describe(failure)}") }
                }
            }
        }
    }

    private fun buildLanDiscovery(): LanDiscoveryController = LanDiscoveryController(
        scope = viewModelScope,
        registry = lanPeerRegistry,
        beaconProvider = { currentLanBeacon() },
        onPeers = { peers -> updateLan { it.copy(peers = peers) } },
        onWarning = { warning -> updateLan { it.copy(discoveryWarning = warning) } },
        transport = lanTransport,
    )

    private fun currentLanBeacon(): LanBeacon? {
        val identity = lanLocalIdentity
        if (identity.deviceId.isBlank() || identity.name.isBlank()) return null
        return LanBeacon(
            proto = LanContract.PROTO,
            deviceId = identity.deviceId,
            name = identity.name,
            account = identity.accountEmail.takeIf { it.isNotBlank() },
            app = LanContract.APP_NAME,
            version = BuildConfig.VERSION_NAME,
            // Android 不托管任何项目；0 让桌面端明确忽略为可加入对象。
            pairPort = 0,
            projectCount = 0,
        )
    }

    /** 进入协作页时调用；重复调用幂等。 */
    fun startLanDiscovery() {
        if (lanStores == null) {
            updateLan { it.copy(discoveryWarning = "预览环境没有本机存储，发现与配对不可用。") }
            return
        }
        if (lanLocalIdentity.deviceId.isBlank()) {
            lanLocalIdentity = lanStores.identity.load()
        }
        lanPeerRegistry.setSelfDeviceId(lanLocalIdentity.deviceId)
        val controller = lanDiscovery ?: buildLanDiscovery().also { lanDiscovery = it }
        if (controller.isRunning) {
            updateLan { it.copy(discovering = true) }
            return
        }
        val started = controller.start()
        updateLan { state ->
            state.copy(
                discovering = started,
                discoveryWarning = if (started) {
                    null
                } else {
                    state.discoveryWarning ?: "无法在本机打开 UDP ${LanContract.DISCOVERY_PORT}，局域网发现不可用。"
                },
            )
        }
        if (started) controller.tick()
    }

    /** 离开协作页时调用：停发广播、停收报文。 */
    fun stopLanDiscovery() {
        lanDiscovery?.stop()
        updateLan { it.copy(discovering = false) }
    }

    /** 应用回到前台：只有协作页仍然可见时才恢复监听，避免后台常驻广播。 */
    fun onAppForeground() {
        if (_state.value.workspace?.moduleId == WorkModules.collaboration.id) {
            startLanDiscovery()
        }
    }

    /** 应用进入后台：立即停掉 UDP 广播与监听。 */
    fun onAppBackground() {
        stopLanDiscovery()
    }

    fun refreshLanDiscovery() {
        lanDiscovery?.refreshNow()
        updateLan { it.copy(peers = lanPeerRegistry.snapshot(System.currentTimeMillis())) }
    }

    fun openLanJoin(peer: LanPeer) {
        updateLan { it.copy(joinPeer = peer, joinCode = "", joinError = null) }
    }

    fun closeLanJoin() {
        updateLan { it.copy(joinPeer = null, joinCode = "", joinError = null) }
    }

    fun setLanJoinCode(value: String) {
        updateLan { it.copy(joinCode = value, joinError = null) }
    }

    fun confirmLanJoin() {
        val lan = _state.value.lan
        val peer = lan.joinPeer ?: return
        val service = lanStores?.let { stores ->
            LanPairingService(
                client = lanClient,
                vault = stores.vault,
                pairs = stores.pairs,
                importGrant = { params -> repository.lanImportGrant(params) },
            )
        }
        if (service == null) {
            updateLan { it.copy(joinError = "预览环境没有本机存储，无法保存配对密钥。") }
            return
        }
        if (lan.joining) return
        updateLan { it.copy(joining = true, joinError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    service.pair(peer = peer, rawCode = lan.joinCode, identity = lanLocalIdentity)
                }
            }.onSuccess { pairing ->
                updateLan { it.copy(joining = false, joinPeer = null, joinCode = "") }
                showNotice("已加入《${pairing.projectTitle}》；这是只读授权。")
                loadLan(force = true)
                openLanSummary(pairing.grantId)
            }.onFailure { failure ->
                updateLan { it.copy(joining = false, joinError = lanFailure(failure)) }
            }
        }
    }

    fun openLanSummary(grantId: String) {
        val service = lanStores?.let { stores ->
            LanSummaryService(client = lanClient, vault = stores.vault, pairs = stores.pairs)
        }
        val token = ++lanSummaryToken
        if (service == null) {
            updateLan { it.copy(summaryGrantId = grantId, summaryError = "预览环境没有本机存储，无法读取摘要。") }
            return
        }
        updateLan {
            it.copy(summaryGrantId = grantId, summary = null, summaryLoading = true, summaryError = null)
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { service.load(grantId) }
            }.onSuccess { summary ->
                if (token != lanSummaryToken) return@onSuccess
                val pairs = lanStores?.let { stores ->
                    runCatching { withContext(Dispatchers.IO) { stores.pairs.all() } }.getOrNull()
                }
                updateLan { current ->
                    val refreshed = pairs ?: current.pairs
                    current.copy(
                        summary = summary,
                        summaryLoading = false,
                        summaryError = null,
                        pairs = refreshed,
                        grantViews = lanGrantViews(current.grants, refreshed),
                    )
                }
            }.onFailure { failure ->
                if (token != lanSummaryToken) return@onFailure
                updateLan { it.copy(summaryLoading = false, summaryError = lanFailure(failure)) }
            }
        }
    }

    fun retryLanSummary() {
        _state.value.lan.summaryGrantId?.let(::openLanSummary)
    }

    fun closeLanSummary() {
        lanSummaryToken++
        updateLan { it.copy(summaryGrantId = null, summary = null, summaryLoading = false, summaryError = null) }
    }

    fun revokeLanGrant(grantId: String) {
        val grant = _state.value.lan.grants.firstOrNull { it.grantId == grantId } ?: return
        if (grant.revoked || _state.value.lan.revokingGrantId != null) return
        updateLan { it.copy(revokingGrantId = grantId, grantsError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) { repository.lanRevokeGrant(grant.projectId, grantId) }
            }.onSuccess {
                runCatching { lanStores?.vault?.delete(grantId) }
                runCatching { lanStores?.pairs?.delete(grantId) }
                updateLan { it.copy(revokingGrantId = null) }
                showNotice("已撤销《${grant.projectTitle}》的授权；本机密钥已删除。")
                loadLan(force = true)
            }.onFailure { failure ->
                updateLan {
                    it.copy(revokingGrantId = null, grantsError = "撤销失败：${lanFailure(failure)}")
                }
            }
        }
    }

    private fun describe(failure: Throwable): String = when (failure) {
        is CoreException -> {
            val base = if (failure.code.isBlank()) {
                failure.message ?: "内核调用失败"
            } else {
                "${failure.message}（${failure.code}）"
            }
            storageHint(failure)?.let { "$base · $it" } ?: base
        }

        is SerializationException -> "响应解析失败：${failure.message ?: "格式不符合契约"}"
        is AiClientException -> failure.message ?: "AI 服务调用失败"
        is AiKeyException -> failure.message ?: "系统密钥库不可用"
        is AiRefinementException -> failure.message ?: "AI 细化失败"
        else -> "操作失败：${failure.message ?: failure::class.java.simpleName}"
    }

    /** `storage_error` 的 error.data 带有可操作信息，直接展示关键字段。 */
    private fun storageHint(error: CoreException): String? {
        if (error.code != "storage_error") return null
        val data = error.data ?: return null
        val kind = (data["storage"] as? JsonObject)
            ?.get("kind")
            ?.let { (it as? JsonPrimitive)?.contentOrNull }
        val dir = (data["dataDir"] as? JsonPrimitive)?.contentOrNull
        return when {
            kind != null && dir != null -> "存储类型 $kind，数据目录 $dir"
            kind != null -> "存储类型 $kind"
            dir != null -> "数据目录 $dir"
            else -> null
        }
    }
}

data class AppUiState(
    val launch: LaunchUiState = LaunchUiState(loading = true),
    val workspace: WorkspaceState? = null,
    val newProjectOpen: Boolean = false,
    val creating: Boolean = false,
    val notice: String? = null,
    val settings: Settings = Settings(),
    val dataDir: String = "",
    val coreLabel: String = "",
    val literature: LiteratureUiState = LiteratureUiState(),
    val library: PapersLibraryUiState = PapersLibraryUiState(),
    val pdfImport: PdfImportUiState = PdfImportUiState(),
    val risImport: RisImportUiState = RisImportUiState(),
    val pdfPreview: PdfPreviewUiState = PdfPreviewUiState(),
    val writing: WritingUiState = WritingUiState(),
    val campus: CampusUiState = CampusUiState(),
    val campusBrowser: CampusBrowserUiState? = null,
    /** M2.3.0：应用内校园登录的本机会话与瞬态反馈。 */
    val campusSession: CampusSessionUiState = CampusSessionUiState(),
    /** M4.1：AI 设置与密钥状态；密钥本身不进入这里。 */
    val ai: AiUiState = AiUiState(),
    /** M5.1：发布清单地址与只读检查结果。 */
    val update: UpdateUiState = UpdateUiState(),
    /** M4.2：计算任务（只读）列表与展开的日志详情。 */
    val jobs: JobsUiState = JobsUiState(),
    /** M4.3：局域网协作页（发现、加入、只读摘要）；托管与转让仍是桌面端专属。 */
    val lan: LanUiState = LanUiState(),
    /** M6：连接器目录与课题时间线（只读）。 */
    val trace: TraceUiState = TraceUiState(),
    /** M7：全文来源能力矩阵与本课题记录（只读）。 */
    val fullText: FullTextUiState = FullTextUiState(),
    /** M8：结构化分析与主题覆盖（只读）。 */
    val analysis: AnalysisUiState = AnalysisUiState(),
    /** M9：写作诊断、pending 改写建议与溯源（只读）。 */
    val editor: EditorUiState = EditorUiState(),
    /** M10：课题本地版本库状态、提交记录与版本事件（只读）。 */
    val vcs: VcsUiState = VcsUiState(),
    /** M11：长文蓝图、计划进度与章节摘要（只读）。 */
    val longform: LongformUiState = LongformUiState(),
)

data class LaunchUiState(
    val projects: List<ProjectSummary> = emptyList(),
    val loading: Boolean = true,
    val error: String? = null,
)

data class WorkspaceState(
    val project: ProjectSummary,
    val moduleId: String,
)

/** M2 文献雷达的界面状态；检索结果只来自 `literature.search` 的真实响应。 */
data class LiteratureUiState(
    val sources: List<LiteratureSource> = emptyList(),
    val sourcesLoading: Boolean = false,
    val sourcesLoaded: Boolean = false,
    val sourcesError: String? = null,
    val campusSources: List<CampusSource> = emptyList(),
    val campusSourcesLoading: Boolean = false,
    val campusSourcesLoaded: Boolean = false,
    val campusSourcesError: String? = null,
    val query: String = "",
    val selectedSourceIds: Set<String> = emptySet(),
    val selectedCampusSourceIds: Set<String> = emptySet(),
    val limit: Int = 10,
    val searching: Boolean = false,
    val smartRunning: Boolean = false,
    val progress: String? = null,
    val result: LiteratureSearchResult? = null,
    val error: String? = null,
    val selectedIndexes: Set<Int> = emptySet(),
    val importing: Boolean = false,
    val importError: String? = null,
    /** 收入课题成功后的屏内可见提示（如「已收入 N 篇文献（跳过 M 篇重复）」）。 */
    val importNotice: String? = null,
    /** AI aggregated search analysis (queries, model summary and per-record reasons/scores). */
    val smartQueries: List<String> = emptyList(),
    val smartSummary: String = "",
    val smartDetails: List<RankedPaper> = emptyList(),
    val smartModelUsed: Boolean = false,
    val smartRankUsed: Boolean = false,
    val campusBatchStatus: String? = null,
    /** 0.23：`fulltext.capabilities` 的来源能力矩阵（旧内核为空列表）。 */
    val fullTextCapabilities: List<FullTextSourceCapability> = emptyList(),
    /** 0.23：`campus.calibration` 的站点适配器校准状态（旧内核或失败时为 null）。 */
    val calibration: CampusCalibrationResult? = null,
    /** 0.23：发现报告保存进行中。 */
    val reportExporting: Boolean = false,
    /** 0.23：发现报告保存成功提示（`#id`）。 */
    val reportExportNotice: String? = null,
    /** 0.23：发现报告保存失败提示（旧内核 unknown_method 等）。 */
    val reportExportError: String? = null,
    /** 0.23：一次性缩进 JSON，供界面复制到剪贴板后由 consumeLiteratureReportJson 清空。 */
    val reportExportJson: String? = null,
)

/** M2.1 `papers.list` 的界面状态；只保存共享内核真实返回的课题文献。 */
data class PapersLibraryUiState(
    val projectId: String = "",
    val total: Int = 0,
    val papers: List<StoredPaper> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/**
 * M4.2 计算任务（只读）的界面状态。
 *
 * 记录由桌面端通过 `jobs.create` / 运行器写入同一份项目库，Android 只调用
 * `jobs.list` / `jobs.get` 读取；[expandedId] 表示当前展开日志的任务。
 */
data class JobsUiState(
    val projectId: String = "",
    val items: List<ComputeJob> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
    /** 当前展开日志的任务 id；null 表示全部收起。 */
    val expandedId: String? = null,
    /** `jobs.get` 返回的最新单条记录；比列表项新，可能为 null。 */
    val detail: ComputeJob? = null,
    val detailLoading: Boolean = false,
    val detailError: String? = null,
) {
    /** 展开卡片展示的记录：优先取 `jobs.get` 的最新结果，否则退回列表项。 */
    fun record(id: String): ComputeJob? =
        detail?.takeIf { it.id == id } ?: items.firstOrNull { it.id == id }
}

/**
 * M4.3 局域网协作的界面状态。
 *
 * Android 只做三件事：发现同一网段的桌面端、凭 8 位加入码换取只读授权、用
 * HMAC 签名读取项目摘要。托管、邀请生成、所有权转让全部留在桌面端。
 * 配对密钥只写 Android Keystore，这里只有布尔值 [LanGrantView.secretAvailable]。
 */
data class LanUiState(
    val loaded: Boolean = false,
    val loading: Boolean = false,
    val error: String? = null,
    /** 本机身份：设备名与可选账号标签。 */
    val identity: LanLocalIdentity = LanLocalIdentity(),
    val identityError: String? = null,
    val identitySaving: Boolean = false,
    val accountSaving: Boolean = false,
    /** 共享内核是否带 `lan.*`；0.13.0 时为 false，只显示本机缓存并禁用加入。 */
    val coreSupportsLan: Boolean = true,
    val grants: List<LanGrant> = emptyList(),
    val grantViews: List<LanGrantView> = emptyList(),
    val grantsError: String? = null,
    val pairs: List<LanPairing> = emptyList(),
    val audit: List<LanAuditEvent> = emptyList(),
    val auditError: String? = null,
    val discovering: Boolean = false,
    val peers: List<LanPeer> = emptyList(),
    val discoveryWarning: String? = null,
    val joining: Boolean = false,
    val joinPeer: LanPeer? = null,
    val joinCode: String = "",
    val joinError: String? = null,
    val revokingGrantId: String? = null,
    val summaryGrantId: String? = null,
    val summary: LanSummary? = null,
    val summaryLoading: Boolean = false,
    val summaryError: String? = null,
) {
    /** 未撤销的只读授权数量。 */
    val activeGrantCount: Int get() = grants.count { !it.revoked }

    /** 已经配对的设备数量（含已撤销，用于展示历史）。 */
    val pairedCount: Int get() = grants.size
}

/**
 * M6 连接器与轨迹的界面状态。
 *
 * [connectors] 来自 `connector.registry`（静态目录，不代表已联网），[entries] 来自
 * `trace.timeline`（运行与连接器事件合并、最新在前）。Android 只读：不记录事件、
 * 不启动运行、不打开任何外部工具。
 */
data class TraceUiState(
    val projectId: String = "",
    val schema: String = "",
    val connectors: List<ConnectorSpec> = emptyList(),
    val entries: List<TraceEntry> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
) {
    /** 顶部计数行：`14 个连接器 · sciark-connectors@1 · 时间线 2 条`。 */
    val countsLabel: String
        get() {
            val schemaLabel = schema.ifBlank { "未知 schema" }
            return "${connectors.size} 个连接器 · $schemaLabel · 时间线 ${entries.size} 条"
        }
}

/**
 * M7 全文获取的界面状态。
 *
 * [sources] 来自 `fulltext.capabilities`（静态能力矩阵），[records] 来自 `fulltext.list`；
 * [selectedPaperId] / [selectedRecord] / [attempts] 来自 `fulltext.get` 与
 * `fulltext.attempts`。Android 只读：不抓取、不校验、不归档，也不写尝试记录。
 */
data class FullTextUiState(
    val projectId: String = "",
    val schema: String = "",
    val minChars: Int = 0,
    val sources: List<FullTextSourceCapability> = emptyList(),
    val records: List<FullTextRecord> = emptyList(),
    val selectedPaperId: String = "",
    val selectedRecord: FullTextRecord? = null,
    val attempts: List<FullTextAttempt> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/** M7：一次加载的结果包，只用于把 IO 结果送回主线程组装状态。 */
private data class FullTextBundle(
    val schema: String,
    val minChars: Int,
    val sources: List<FullTextSourceCapability>,
    val records: List<FullTextRecord>,
    val selectedPaperId: String = "",
    val selectedRecord: FullTextRecord? = null,
    val attempts: List<FullTextAttempt> = emptyList(),
)

/**
 * M8 结构化分析与主题覆盖的界面状态。
 *
 * [coverage] 来自 `analysis.coverage`，[records] 与 [total] 来自 `analysis.list`，
 * [selected] 来自 `analysis.get`（或列表里已带的分析）。[coverageError] 单独记录
 * 覆盖报告读取失败的原因：文献库为空时内核会返回 not_found，列表仍应可用。
 * Android 只读：不运行规则引擎、不保存、不调用模型。
 */
data class AnalysisUiState(
    val projectId: String = "",
    val coverage: CoverageReport? = null,
    val coverageError: String? = null,
    val records: List<StoredAnalysis> = emptyList(),
    val total: Long = 0,
    val selectedPaperId: String = "",
    val selected: StoredAnalysis? = null,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/** M8：一次加载的结果包，只用于把 IO 结果送回主线程组装状态。 */
private data class AnalysisBundle(
    val coverage: CoverageReport?,
    val coverageError: String?,
    val total: Long,
    val records: List<StoredAnalysis>,
    val selectedPaperId: String = "",
    val selected: StoredAnalysis? = null,
)

/**
 * M9 写作诊断的界面状态。
 *
 * [drafts] 来自 `drafts.list`，[draft] 来自 `drafts.get`，[diagnostics] 来自
 * `editor.diagnostics`（按 [sectionKey]），[suggestions] 来自
 * `editor.listSuggestions`（只请求 pending），[provenance] 来自 `editor.provenance`。
 * [warnings] 记录诊断/建议/溯源这类次要请求的失败原因，草稿本身仍可浏览。
 * Android 只读：不生成建议、不裁决建议、不写回正文。
 */
data class EditorUiState(
    val projectId: String = "",
    val drafts: List<DraftSummary> = emptyList(),
    val draftId: String = "",
    val draft: DraftDocument? = null,
    val sectionKey: String = "",
    val diagnostics: EditorDiagnosticsResult? = null,
    val suggestions: List<EditorSuggestion> = emptyList(),
    val suggestionsTotal: Int = 0,
    val provenance: ProvenanceResult? = null,
    val warnings: List<String> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val sectionLoading: Boolean = false,
    val error: String? = null,
    val sectionError: String? = null,
)

/** M9：一次加载的结果包，只用于把 IO 结果送回主线程组装状态。 */
private data class EditorBundle(
    val drafts: List<DraftSummary> = emptyList(),
    val draftId: String = "",
    val draft: DraftDocument? = null,
    val sectionKey: String = "",
    val diagnostics: EditorDiagnosticsResult? = null,
    val suggestions: List<EditorSuggestion> = emptyList(),
    val suggestionsTotal: Int = 0,
    val provenance: ProvenanceResult? = null,
    val warnings: List<String> = emptyList(),
)

/**
 * M10 GV-1 版本历史的界面状态。
 *
 * [status] 来自 `vcs.status`，[commits] 来自 `vcs.log`，[events] 来自 `vcs.events`；
 * [error] 同时承载整页失败与 log/events 的局部失败说明。Android 只读：不初始化仓库、
 * 不提交、不查看差异、不恢复。
 */
data class VcsUiState(
    val projectId: String = "",
    val status: VcsStatus? = null,
    val commits: List<VcsCommitEntry> = emptyList(),
    val events: List<VcsEvent> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/** M10：一次加载的结果包，只用于把 IO 结果送回主线程组装状态。 */
private data class VcsBundle(
    val status: VcsStatus,
    val commits: List<VcsCommitEntry> = emptyList(),
    val events: List<VcsEvent> = emptyList(),
    val warnings: List<String> = emptyList(),
)

/**
 * M11 LG-1 长文规划的界面状态。
 *
 * [blueprint] 来自 `longform.get`（课题未规划时为 null），[progress] 来自
 * `longform.progress`（未建蓝图时 built=false），[digests] 来自 `longform.digests`；
 * [error] 同时承载整页失败与摘要的局部失败说明。Android 只读：不生成蓝图、不推进章节、
 * 不写摘要。
 */
data class LongformUiState(
    val projectId: String = "",
    val blueprint: LongformBlueprint? = null,
    val progress: LongformProgress? = null,
    val digests: List<LongformDigest> = emptyList(),
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
)

/** M11：一次加载的结果包，只用于把 IO 结果送回主线程组装状态。 */
private data class LongformBundle(
    val blueprint: LongformBlueprint?,
    val progress: LongformProgress,
    val digests: List<LongformDigest> = emptyList(),
    val warnings: List<String> = emptyList(),
)

/**
 * M2.4 校园学校选择状态：检索结果、已应用的学校，以及“清除”的两步确认。
 * [clearedLocally] 表示内核没有 `campus.clearSchool`，用户清除后仅在本机隐藏。
 */
data class CampusUiState(
    val schoolQuery: String = "",
    val searching: Boolean = false,
    val searched: Boolean = false,
    val total: Int = 0,
    val schools: List<CampusSchoolSummary> = emptyList(),
    val searchError: String? = null,
    val selected: CampusSchoolSelection? = null,
    val selectedLoading: Boolean = false,
    val selectedLoaded: Boolean = false,
    val selectedError: String? = null,
    val applyingName: String? = null,
    val applyError: String? = null,
    val clearConfirmOpen: Boolean = false,
    val clearing: Boolean = false,
    val clearedLocally: Boolean = false,
    val clearError: String? = null,
)

/** M2.5 应用内校园浏览器的界面状态：页面桥提取结果与页面结构规则。 */
data class CampusBrowserUiState(
    val url: String = "",
    val sourceId: String = "",
    val sourceLabel: String = "",
    val school: String = "",
    val title: String = "",
    val projectId: String = "",
    val extracting: Boolean = false,
    val extract: CampusExtractResult? = null,
    val extractError: String? = null,
    val importing: Boolean = false,
    val importError: String? = null,
    val probing: Boolean = false,
    val probe: CampusPageProbe? = null,
    val proposal: CampusProposePageSchemaResult? = null,
    val proposalError: String? = null,
    /** M4.1：本轮「用 AI 细化」的进行中、失败提示与成功摘要。 */
    val aiRefining: Boolean = false,
    val aiRefineError: String? = null,
    val aiRefineNotice: String? = null,
    val savedSchema: CampusPageSchema? = null,
    val schemas: List<CampusPageSchema> = emptyList(),
    val schemasLoading: Boolean = false,
    val schemasLoaded: Boolean = false,
    val schemasError: String? = null,
    /** M2.3.0：本次窗口的来源白名单（规范化 origin 列表），用于拦截站外跳转。 */
    val allowlistOrigins: List<String> = emptyList(),
    /** M2.3.0：WebView 当前真实地址（界面必须显示，不能只显示入口地址）。 */
    val pageUrl: String = "",
    /** M2.3.0：被拦截的站外地址与中文提示。 */
    val blockedNavigationUrl: String? = null,
    val blockedNavigationMessage: String? = null,
    /** M2.3.0：由「在应用内登录」打开，界面显示登录说明与会话卡片。 */
    val loginMode: Boolean = false,
    /** 退出并清除后递增，触发 WebView 重新加载入口页。 */
    val reloadCount: Int = 0,
    /** Aggregated search: automated campus step (search entry page or extract results). */
    val autoQuery: String = "",
    val autoPhase: String = "",
    val autoRequest: Int = 0,
    val autoRunning: Boolean = false,
    val autoPaused: Boolean = false,
    val autoRetries: Int = 0,
    val autoMessage: String? = null,
)

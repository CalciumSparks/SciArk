package com.sciark.android.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.sciark.android.data.BootstrapResult
import com.sciark.android.data.CoreContract
import com.sciark.android.data.CoreException
import com.sciark.android.data.DraftDocument
import com.sciark.android.data.DraftEditorMode
import com.sciark.android.data.DraftEditorState
import com.sciark.android.data.LiteratureSearchResult
import com.sciark.android.data.LiteratureSource
import com.sciark.android.data.NewProjectDraft
import com.sciark.android.data.ProjectRepository
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.Settings
import com.sciark.android.data.StoredPaper
import com.sciark.android.data.Typesetting
import com.sciark.android.data.WritingDrafts
import com.sciark.android.data.WritingUiState
import com.sciark.android.ui.workspace.WorkModules
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/**
 * 启动 → 新建 → 工作区 三段式导航。
 * 状态全部在这里聚合并以单一 StateFlow 暴露，Compose 只做无状态渲染。
 */
class AppViewModel(
    private val repository: ProjectRepository = ProjectRepository(),
) : ViewModel() {

    private val _state = MutableStateFlow(AppUiState(coreLabel = repository.coreLabel))
    val state: StateFlow<AppUiState> = _state.asStateFlow()

    /** 只接受最后一次 `papers.list` 请求的结果，避免切项目时旧响应覆盖新状态。 */
    private var libraryLoadToken: Int = 0

    /** 草稿列表与草稿读取共用令牌：切换项目/草稿后忽略过期响应。 */
    private var writingLoadToken: Int = 0

    /** `latex.status` 是全局能力探测；重试后忽略旧响应。 */
    private var typesetLoadToken: Int = 0

    init {
        refresh()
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

    fun openProject(project: ProjectSummary) {
        // 排版能力是内核级状态，换项目时沿用已有结果，避免重复探测与状态闪烁。
        val typeset = _state.value.writing.typeset
        _state.value = _state.value.copy(
            workspace = WorkspaceState(
                project = project,
                moduleId = WorkModules.overview.id,
            ),
            // 换项目时清空上一次检索结果与文献库，避免把 A 项目的文献导入或展示到 B 项目。
            literature = _state.value.literature.copy(
                result = null,
                selectedIndexes = emptySet(),
                error = null,
                importError = null,
            ),
            library = PapersLibraryUiState(projectId = project.id),
            writing = WritingUiState(projectId = project.id, typeset = typeset),
        )
        loadStoredPapers(project.id)
        loadDrafts(project.id)
        loadTypesetStatus()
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

    /** 本项目文件是 SciArk 项目 JSON（ProjectSummary 形状），可直接导入工作区。 */
    fun openProjectFile(content: String) {
        viewModelScope.launch {
            val project = runCatching {
                CoreContract.json.decodeFromString(ProjectSummary.serializer(), content)
            }.getOrNull()
            if (project == null) {
                _state.value = _state.value.copy(notice = "无法读取项目文件：不是有效的 SciArk 项目 JSON")
                return@launch
            }
            runCatching {
                withContext(Dispatchers.IO) { repository.openProject(project.id) }
            }.onFailure {
                // 外部项目文件可能来自其他设备，DemoCore 里没有对应记录；以文件内容为准进入工作区。
                _state.value = _state.value.copy(
                    notice = "已打开项目文件「${project.title}」（内存预览，未写入项目库）",
                )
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
                val projects = (_state.value.launch.projects + project)
                    .distinctBy { it.id }
                    .sortedByDescending { it.updatedAt }
                val typeset = _state.value.writing.typeset
                _state.value = _state.value.copy(
                    creating = false,
                    launch = _state.value.launch.copy(projects = projects),
                    workspace = WorkspaceState(
                        project = project,
                        moduleId = WorkModules.overview.id,
                    ),
                    library = PapersLibraryUiState(projectId = project.id),
                    writing = WritingUiState(projectId = project.id, typeset = typeset),
                    notice = "项目「${project.title}」已创建",
                )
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

    fun backToLaunch() {
        _state.value = _state.value.copy(workspace = null, newProjectOpen = false)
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
            val library = _state.value.library
            if (!library.loaded && !library.loading) {
                loadStoredPapers(workspace.project.id)
            }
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
    }

    /**
     * 文献雷达：数据源目录来自 `literature.sources`，真实检索来自 `literature.search`，
     * 收入课题来自 `papers.import`。三者在 DemoCore 下都会返回明确的 unsupported 错误，
     * 界面据此展示真实内核状态，绝不生成演示文献。
     */
    fun loadLiteratureSources() {
        if (_state.value.literature.sourcesLoading) return
        updateLiterature { it.copy(sourcesLoading = true, sourcesError = null) }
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

    fun searchLiterature() {
        val literature = _state.value.literature
        if (literature.searching) return
        val query = literature.query.trim()
        if (query.length < 2) {
            updateLiterature { it.copy(error = "检索词至少需要 2 个字符") }
            return
        }
        updateLiterature {
            it.copy(searching = true, error = null, result = null, selectedIndexes = emptySet())
        }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.searchLiterature(
                        query = query,
                        sources = literature.selectedSourceIds.toList(),
                        limit = literature.limit,
                    )
                }
            }.onSuccess { result ->
                updateLiterature {
                    it.copy(searching = false, result = result, selectedIndexes = emptySet())
                }
            }.onFailure { failure ->
                updateLiterature {
                    it.copy(searching = false, error = "检索失败：${describe(failure)}")
                }
            }
        }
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
            updateLiterature { it.copy(importError = "请先选择要收入课题的文献") }
            return
        }
        updateLiterature { it.copy(importing = true, importError = null) }
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    repository.importPapers(workspace.project.id, records)
                }
            }.onSuccess { imported ->
                updateLiterature { it.copy(importing = false, selectedIndexes = emptySet()) }
                if (_state.value.workspace?.project?.id == workspace.project.id) {
                    _state.value = _state.value.copy(
                        notice = if (imported.duplicates > 0) {
                            "已收入 ${imported.imported} 篇文献，跳过 ${imported.duplicates} 篇重复记录"
                        } else {
                            "已收入 ${imported.imported} 篇文献"
                        },
                    )
                    // 收入成功后重新读取 `papers.list`，让雷达显示课题内真实总篇数与题录。
                    loadStoredPapers(workspace.project.id, force = true)
                }
            }.onFailure { failure ->
                updateLiterature {
                    it.copy(importing = false, importError = "导入失败：${describe(failure)}")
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
        _state.value = _state.value.copy(
            writing = WritingUiState(
                projectId = projectId,
                listLoading = true,
                typeset = current.typeset,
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
        if (writing.saving || writing.documentLoading) return
        if (writing.editor?.dirty == true) {
            showNotice("当前草稿有未保存的修改，请先保存，再新建草稿")
            return
        }
        if (writing.editor != null && writing.editor.id == null && !writing.editor.dirty) return
        // 使仍在途的列表/草稿响应失效，避免覆盖这份新的空白草稿。
        writingLoadToken += 1
        _state.value = _state.value.copy(
            writing = writing.copy(
                editor = WritingDrafts.blankDraft(),
                documentLoading = false,
                documentError = null,
                saveError = null,
                lastSavedAt = "",
            ),
        )
    }

    fun updateDraftTitle(title: String) {
        updateEditor { WritingDrafts.withTitle(it, title) }
    }

    fun updateDraftLatexSource(source: String) {
        updateEditor { WritingDrafts.withLatexSource(it, source) }
    }

    fun selectDraftMode(mode: DraftEditorMode) {
        updateEditor { WritingDrafts.withMode(it, mode) }
    }

    fun selectDraftSection(index: Int) {
        updateEditor { WritingDrafts.withSelectedSection(it, index) }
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
        if (writing.saving) return
        if (editor.title.trim().isEmpty()) {
            _state.value = _state.value.copy(
                writing = writing.copy(saveError = "草稿保存失败：请先填写标题"),
            )
            return
        }
        _state.value = _state.value.copy(
            writing = writing.copy(saving = true, saveError = null),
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
                    ),
                    notice = if (editedMeanwhile) {
                        "草稿「${document.title}」已保存；保存期间的新修改尚未写入"
                    } else {
                        "草稿「${document.title}」已保存"
                    },
                )
            }.onFailure { failure ->
                if (!isCurrentWriting(workspace.project.id, writingLoadToken)) return@onFailure
                _state.value = _state.value.copy(
                    writing = _state.value.writing.copy(
                        saving = false,
                        saveError = "草稿保存失败：${describe(failure)}",
                    ),
                )
            }
        }
    }

    private fun openDraft(projectId: String, draftId: String) {
        val token = ++writingLoadToken
        _state.value = _state.value.copy(
            writing = _state.value.writing.copy(
                documentLoading = true,
                documentError = null,
                saveError = null,
            ),
        )
        viewModelScope.launch { loadDocument(projectId, draftId, token) }
    }

    private suspend fun loadDocument(projectId: String, draftId: String?, token: Int) {
        runCatching {
            withContext(Dispatchers.IO) { repository.getDraft(projectId, draftId) }
        }.onSuccess { document ->
            if (!isCurrentWriting(projectId, token)) return@onSuccess
            _state.value = _state.value.copy(
                writing = _state.value.writing.copy(
                    editor = WritingDrafts.fromDocument(document),
                    documentLoading = false,
                    documentError = null,
                    saveError = null,
                    lastSavedAt = document.updatedAt,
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

    private fun updateEditor(transform: (DraftEditorState) -> DraftEditorState) {
        val writing = _state.value.writing
        val editor = writing.editor ?: return
        _state.value = _state.value.copy(
            writing = writing.copy(editor = transform(editor), saveError = null),
        )
    }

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
    val writing: WritingUiState = WritingUiState(),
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
    val query: String = "",
    val selectedSourceIds: Set<String> = emptySet(),
    val limit: Int = 10,
    val searching: Boolean = false,
    val result: LiteratureSearchResult? = null,
    val error: String? = null,
    val selectedIndexes: Set<Int> = emptySet(),
    val importing: Boolean = false,
    val importError: String? = null,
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

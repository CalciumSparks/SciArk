package com.sciark.android.ui.companion

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.sciark.android.data.AiChatMessage
import com.sciark.android.data.AiClient
import com.sciark.android.data.AiClientException
import com.sciark.android.data.AiKeyException
import com.sciark.android.data.AiKeyBinding
import com.sciark.android.data.AiKeyStore
import com.sciark.android.data.AiSettings
import com.sciark.android.data.AiTaskContracts
import com.sciark.android.data.AiUsage
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.AiUsageSummary
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.CompanionDocumentRules
import com.sciark.android.data.CompanionDocumentState
import com.sciark.android.data.CopilotRules
import com.sciark.android.data.CopilotVerificationRules
import com.sciark.android.data.CoreException
import com.sciark.android.data.CreateEvidenceParams
import com.sciark.android.data.DocumentApplyParams
import com.sciark.android.data.DocumentEnvelope
import com.sciark.android.data.DocumentPatchSectionParams
import com.sciark.android.data.DocumentRestoreParams
import com.sciark.android.data.DocumentSaveAction
import com.sciark.android.data.EndpointPolicy
import com.sciark.android.data.EvidenceCardDto
import com.sciark.android.data.ListClaimsParams
import com.sciark.android.data.ListEvidenceParams
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.ProviderDefaults
import com.sciark.android.data.TokenDanceOAuth
import com.sciark.android.data.RedactionRules
import com.sciark.android.data.ProjectRepository
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.ProjectWorkspaceRules
import com.sciark.android.data.SaveProfileParams
import com.sciark.android.data.UpdateEvidenceParams
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive

/**
 * Project-scoped controller for the five-space Android companion.
 * It owns no database: every mutation goes through ProjectRepository → native-core-v1.
 * Generation tokens drop late search/AI/document responses after project switches.
 */
class CompanionViewModel(
    private val repository: ProjectRepository = ProjectRepository(),
    private val aiKeyStore: AiKeyStore? = null,
    private val aiClient: AiClient = AiClient(),
) : ViewModel() {

    private val _state = MutableStateFlow(CompanionUiState())
    val state: StateFlow<CompanionUiState> = _state.asStateFlow()

    private var generation: Long = 0
    private var boundProjectId: String = ""
    private var documentToken: Int = 0
    private var indexToken: Int = 0
    private var evidenceToken: Int = 0
    private var revisionsToken: Int = 0
    private var suggestionsToken: Int = 0
    private var claimsToken: Int = 0
    private var reviewToken: Int = 0
    private var profilesToken: Int = 0
    private var usageToken: Int = 0
    private var autosaveJob: Job? = null
    private var savingLoopActive: Boolean = false
    @Volatile
    private var copilotToken: Int = 0
    private var copilotJob: Job? = null
    private var pendingExit: (() -> Unit)? = null
    private var pendingExitGeneration: Long = -1
    private var pendingRestoreRevisionId: String? = null
    private var pendingSuggestionAcceptId: String? = null

    private fun updateState(transform: (CompanionUiState) -> CompanionUiState) {
        _state.update(transform)
    }

    private fun cancelCopilotJob() {
        copilotJob?.cancel()
        copilotJob = null
    }

    private fun isCurrent(gen: Long, projectId: String): Boolean =
        gen == generation && boundProjectId == projectId && _state.value.projectId == projectId

    private fun describeFailure(failure: Throwable): String = when (failure) {
        is AiClientException -> failure.message ?: "AI 请求失败"
        is AiKeyException -> failure.message ?: "密钥不可用"
        is CoreException -> failure.message ?: "内核调用失败（${failure.code}）"
        else -> failure.message?.takeIf { it.isNotBlank() } ?: failure::class.java.simpleName
    }

    private fun conflictRevision(failure: Throwable): Int? {
        val core = failure as? CoreException ?: return null
        if (core.code != "conflict") return null
        return runCatching { core.data?.get("currentRevision")?.jsonPrimitive?.intOrNull }.getOrNull()
    }

    // ── Project binding / space navigation ──────────────────────────────────────────────

    fun bindProject(project: ProjectSummary) {
        val existing = _state.value
        if (boundProjectId == project.id && existing.projectId == project.id && existing.documentLoaded) {
            // Returning from the campus browser overlay keeps the in-memory editor/autosave state.
            if (existing.project != null && existing.project.id == project.id && !existing.deskSaving) {
                updateState { it.copy(project = project) }
            }
            return
        }
        generation += 1
        boundProjectId = project.id
        autosaveJob?.cancel()
        autosaveJob = null
        savingLoopActive = false
        documentToken += 1
        reviewToken += 1
        copilotToken += 1
        usageToken += 1
        cancelCopilotJob()
        pendingExit = null
        pendingExitGeneration = -1
        pendingRestoreRevisionId = null
        pendingSuggestionAcceptId = null
        _state.value = CompanionUiState(
            projectId = project.id,
            project = project,
            desk = DeskEditState.from(project),
        )
        loadDocument()
        loadEvidence()
        loadClaims()
        loadIndexStatus()
        loadProfiles()
        loadUsageSummary()
    }

    fun selectSpace(space: CompanionSpace) {
        updateState { it.copy(space = space) }
        when (space) {
            CompanionSpace.MODELS -> {
                if (_state.value.profiles.isEmpty() && !_state.value.profilesLoading) {
                    loadProfiles()
                }
                loadUsageSummary()
            }
            CompanionSpace.REVIEW -> {
                // 复核读取当前文稿与证据账本；每次进入都重新运行，确保看到最新状态。
                loadReview()
            }
            CompanionSpace.SYNTHESIS -> {
                if (_state.value.claims.isEmpty() && !_state.value.claimsLoading) {
                    loadClaims()
                }
            }
            else -> Unit
        }
    }

    // ── 案头: editable project metadata ──────────────────────────────────────────────────

    fun updateDesk(next: DeskEditState) {
        updateState { it.copy(desk = next, deskError = null, deskNotice = null) }
    }

    fun saveDesk() {
        val current = _state.value
        val desk = current.desk ?: return
        if (current.deskSaving) return
        val title = desk.title.trim()
        if (title.isEmpty()) {
            updateState { it.copy(deskError = "项目标题不能为空", deskNotice = null) }
            return
        }
        if (title.length > 200) {
            updateState { it.copy(deskError = "项目标题不能超过 200 个字符", deskNotice = null) }
            return
        }
        if (desk.question.trim().length > 2000 || desk.summary.trim().length > 4000 || desk.field.trim().length > 120) {
            updateState { it.copy(deskError = "研究问题 ≤2000 字、摘要 ≤4000 字、领域 ≤120 字", deskNotice = null) }
            return
        }
        val workspaceDir = desk.workspaceDir.trim()
        ProjectWorkspaceRules.validate(workspaceDir, ProjectWorkspaceRules.INVALID_DESK_MESSAGE)?.let { problem ->
            updateState { it.copy(deskError = problem, deskNotice = null) }
            return
        }
        val gen = generation
        val projectId = boundProjectId
        updateState { it.copy(deskSaving = true, deskError = null, deskNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.updateProject(
                        projectId = projectId,
                        title = title,
                        field = desk.field.trim(),
                        question = desk.question.trim(),
                        summary = desk.summary.trim(),
                        researchType = desk.researchType,
                        stage = desk.stage,
                        // 始终发送：空串通知内核清除已记录的文件夹并恢复默认目录。
                        workspaceDir = workspaceDir,
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { updated ->
                updateState {
                    it.copy(
                        project = updated,
                        desk = DeskEditState.from(updated),
                        deskSaving = false,
                        deskError = null,
                        deskNotice = "项目档案已更新",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        deskSaving = false,
                        deskNotice = null,
                        deskError = "保存项目档案失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    // ── 研读: passage search, index, evidence cards ──────────────────────────────────────

    fun setReadingQuery(query: String) {
        updateState { it.copy(readingQuery = query, readingSearchError = null) }
    }

    fun searchPassages() {
        val current = _state.value
        if (current.readingSearching) return
        val projectId = boundProjectId.ifBlank { return }
        val query = current.readingQuery.trim()
        if (query.isEmpty()) {
            updateState { it.copy(readingSearchError = "请输入要在项目原文中检索的词句") }
            return
        }
        if (query.length > 2000) {
            updateState { it.copy(readingSearchError = "检索词不能超过 2000 个字符") }
            return
        }
        val gen = generation
        updateState {
            it.copy(
                readingSearching = true,
                readingSearchError = null,
                readingSearched = false,
                readingHits = emptyList(),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.searchQuery(projectId, query, limit = 10) }
            }
            if (!isCurrent(gen, projectId) || _state.value.readingQuery.trim() != query) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        readingSearching = false,
                        readingSearched = true,
                        readingHits = result.hits,
                        readingTotalPassages = result.totalPassages,
                        readingSearchError = null,
                        index = it.index.copy(passages = result.totalPassages, loaded = true),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        readingSearching = false,
                        readingSearched = true,
                        readingHits = emptyList(),
                        readingSearchError = "段落检索失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun loadIndexStatus() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++indexToken
        updateState { it.copy(index = it.index.copy(loading = true, error = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.indexStatus(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != indexToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        index = it.index.copy(
                            passages = result.passages,
                            vectors = result.vectors,
                            models = result.models,
                            loaded = true,
                            loading = false,
                            error = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(index = it.index.copy(loading = false, error = "读取索引状态失败：${describeFailure(failure)}"))
                }
            }
        }
    }

    fun syncIndex() {
        val projectId = boundProjectId.ifBlank { return }
        if (_state.value.index.syncing) return
        val gen = generation
        updateState { it.copy(index = it.index.copy(syncing = true, error = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.indexSync(projectId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            if (outcome.isSuccess) {
                updateState { it.copy(index = it.index.copy(syncing = false)) }
                loadIndexStatus()
            } else {
                updateState {
                    it.copy(index = it.index.copy(syncing = false, error = "同步索引失败：${describeFailure(outcome.exceptionOrNull()!!)}"))
                }
            }
        }
    }

    fun loadEvidence() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++evidenceToken
        updateState { it.copy(evidenceLoading = true, evidenceError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.evidenceList(ListEvidenceParams(projectId = projectId, limit = 100))
                }
            }
            if (!isCurrent(gen, projectId) || token != evidenceToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(evidence = result.cards, evidenceLoading = false, evidenceError = null)
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(evidenceLoading = false, evidenceError = "读取证据卡失败：${describeFailure(failure)}")
                }
            }
        }
    }

    fun openEvidenceComposer(hit: com.sciark.android.data.SearchHit) {
        if (hit.passageId.isBlank()) return
        updateState {
            it.copy(
                evidenceComposer = EvidenceComposerState(
                    passageId = hit.passageId,
                    quote = hit.text.take(4000),
                ),
                evidenceFormError = null,
                evidenceNotice = null,
            )
        }
    }

    fun startEditEvidence(card: EvidenceCardDto) {
        updateState {
            it.copy(
                evidenceComposer = EvidenceComposerState(
                    passageId = card.passageId,
                    quote = card.quote,
                    note = card.note,
                    tags = card.tags.joinToString(", "),
                    editingId = card.id,
                ),
                evidenceFormError = null,
                evidenceNotice = null,
            )
        }
    }

    fun updateEvidenceComposer(composer: EvidenceComposerState) {
        updateState { it.copy(evidenceComposer = composer, evidenceFormError = null) }
    }

    fun closeEvidenceComposer() {
        if (_state.value.evidenceSaving) return
        updateState { it.copy(evidenceComposer = null, evidenceFormError = null) }
    }

    private fun parseTags(raw: String): List<String> =
        raw.split(',', '，', ';', '；', '\n')
            .map { it.trim().take(60) }
            .filter { it.isNotEmpty() }
            .distinct()
            .take(20)

    fun saveEvidenceComposer() {
        val state = _state.value
        val composer = state.evidenceComposer ?: return
        if (state.evidenceSaving) return
        val projectId = boundProjectId.ifBlank { return }
        if (composer.quote.trim().isEmpty()) {
            updateState { it.copy(evidenceFormError = "摘录不能为空") }
            return
        }
        val gen = generation
        updateState { it.copy(evidenceSaving = true, evidenceFormError = null, evidenceNotice = null) }
        viewModelScope.launch {
            val tags = parseTags(composer.tags)
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    if (composer.editingId != null) {
                        repository.evidenceUpdate(
                            UpdateEvidenceParams(
                                projectId = projectId,
                                id = composer.editingId,
                                note = composer.note.trim(),
                                tags = tags,
                            ),
                        )
                    } else {
                        repository.evidenceCreate(
                            CreateEvidenceParams(
                                projectId = projectId,
                                passageId = composer.passageId,
                                quote = composer.quote.trim().take(4000),
                                note = composer.note.trim().take(4000),
                                tags = tags,
                            ),
                        )
                    }
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                evidenceToken += 1
                updateState {
                    val existing = it.evidence.indexOfFirst { card -> card.id == saved.id }
                    val next = if (existing >= 0) {
                        it.evidence.map { card -> if (card.id == saved.id) saved else card }
                    } else {
                        listOf(saved) + it.evidence
                    }
                    it.copy(
                        evidence = next,
                        evidenceSaving = false,
                        evidenceComposer = null,
                        evidenceFormError = null,
                        evidenceNotice = "证据卡已保存 · 状态 ${saved.status}",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        evidenceSaving = false,
                        evidenceFormError = "保存证据卡失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun deleteEvidence(id: String) {
        val state = _state.value
        if (state.evidenceBusyId != null || id.isBlank()) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(evidenceBusyId = id, evidenceError = null, evidenceNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.evidenceDelete(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                evidenceToken += 1
                updateState {
                    it.copy(
                        evidence = it.evidence.filterNot { card -> card.id == id },
                        evidenceBusyId = null,
                        evidenceNotice = "已删除证据卡",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(evidenceBusyId = null, evidenceError = "删除证据卡失败：${describeFailure(failure)}")
                }
            }
        }
    }

    fun revalidateEvidence(id: String) {
        val state = _state.value
        if (state.evidenceBusyId != null || id.isBlank()) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(evidenceBusyId = id, evidenceError = null, evidenceNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.evidenceRevalidate(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { card ->
                evidenceToken += 1
                updateState {
                    it.copy(
                        evidence = it.evidence.map { old -> if (old.id == card.id) card else old },
                        evidenceBusyId = null,
                        evidenceNotice = if (card.status == "active") "证据卡已重新验证：仍与原文匹配" else "证据卡已标记为 stale：摘录不再与原文匹配",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(evidenceBusyId = null, evidenceError = "重新验证证据卡失败：${describeFailure(failure)}")
                }
            }
        }
    }

    // ── 成稿: structured document, CAS autosave, revisions, suggestions, claims ────────

    fun loadDocument() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++documentToken
        autosaveJob?.cancel()
        autosaveJob = null
        pendingRestoreRevisionId = null
        pendingSuggestionAcceptId = null
        updateState {
            it.copy(
                document = CompanionDocumentState(),
                documentLoading = true,
                documentLoaded = false,
                documentError = null,
                suggestions = emptyList(),
                suggestionsLoading = false,
                suggestionsError = null,
                suggestionsNotice = null,
                suggestionBusyId = null,
                revisions = emptyList(),
                revisionsLoading = false,
                revisionsError = null,
                restoringRevisionId = null,
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.documentGet(projectId, null) }
            }
            if (!isCurrent(gen, projectId) || token != documentToken) return@launch
            val envelope = outcome.getOrNull()
            if (envelope != null) {
                updateState {
                    it.copy(
                        document = CompanionDocumentRules.fromEnvelope(envelope),
                        documentLoaded = true,
                        documentLoading = false,
                        documentError = null,
                    )
                }
                loadRevisions()
                loadSuggestions()
                loadClaims()
            } else {
                val failure = outcome.exceptionOrNull()
                if (failure is CoreException && failure.code == "not_found") {
                    // An honest empty project: no draft exists yet. The first edit creates it via document.apply.
                    updateState {
                        it.copy(
                            document = CompanionDocumentRules.blank(),
                            documentLoaded = true,
                            documentLoading = false,
                            documentError = null,
                            revisions = emptyList(),
                            suggestions = emptyList(),
                            suggestionsError = null,
                        )
                    }
                } else {
                    updateState {
                        it.copy(
                            documentLoaded = false,
                            documentLoading = false,
                            documentError = "读取结构化文稿失败：${describeFailure(failure ?: IllegalStateException("unknown"))}",
                        )
                    }
                }
            }
        }
    }

    fun reloadDocumentDiscardLocal() {
        autosaveJob?.cancel()
        autosaveJob = null
        documentToken += 1
        savingLoopActive = false
        pendingExit = null
        pendingExitGeneration = -1
        pendingRestoreRevisionId = null
        pendingSuggestionAcceptId = null
        updateState {
            it.copy(
                document = it.document.copy(
                    saving = false,
                    autosavePending = false,
                    saveError = null,
                    conflictCurrentRevision = null,
                ),
            )
        }
        loadDocument()
    }

    fun updateDocumentTitle(title: String) {
        if (!_state.value.documentLoaded) return
        updateState { it.copy(document = CompanionDocumentRules.withTitle(it.document, title)) }
        scheduleAutosave()
    }

    fun updateSelectedSectionContent(content: String) {
        if (!_state.value.documentLoaded) return
        val key = _state.value.document.selectedSectionKey ?: return
        updateState { it.copy(document = CompanionDocumentRules.withSectionContent(it.document, key, content)) }
        scheduleAutosave()
    }

    fun updateSelectedSectionTitle(title: String) {
        if (!_state.value.documentLoaded) return
        val key = _state.value.document.selectedSectionKey ?: return
        updateState { it.copy(document = CompanionDocumentRules.withSectionTitle(it.document, key, title)) }
        scheduleAutosave()
    }

    fun selectDocumentSection(key: String) {
        updateState { it.copy(document = CompanionDocumentRules.selectSection(it.document, key)) }
    }

    fun addDocumentSection() {
        if (!_state.value.documentLoaded) return
        updateState { it.copy(document = CompanionDocumentRules.addSection(it.document)) }
        scheduleAutosave()
    }

    private fun scheduleAutosave() {
        val state = _state.value
        if (!state.documentLoaded) return
        val doc = state.document
        if (!doc.dirty) {
            if (doc.autosavePending) updateState { it.copy(document = it.document.copy(autosavePending = false)) }
            return
        }
        if (doc.saving || savingLoopActive) {
            updateState { it.copy(document = it.document.copy(autosavePending = true)) }
            return
        }
        autosaveJob?.cancel()
        val gen = generation
        val projectId = boundProjectId
        val token = documentToken
        updateState { it.copy(document = it.document.copy(autosavePending = true)) }
        autosaveJob = viewModelScope.launch {
            delay(CompanionDocumentRules.AUTOSAVE_DEBOUNCE_MS)
            if (!isCurrent(gen, projectId) || token != documentToken) return@launch
            autosaveJob = null
            val latest = _state.value.document
            if (latest.dirty && !latest.saving) {
                flushDocumentInternal()
            } else if (!latest.dirty) {
                updateState { it.copy(document = it.document.copy(autosavePending = false)) }
            }
        }
    }

    fun saveDocumentNow() {
        if (!_state.value.documentLoaded) return
        autosaveJob?.cancel()
        autosaveJob = null
        if (_state.value.document.saving || savingLoopActive) return
        if (!_state.value.document.dirty) return
        flushDocumentInternal()
    }

    /** Lifecycle ON_STOP hook: drains pending/unsaved edits without waiting for the debounce timer. */
    fun flushPending() {
        val state = _state.value
        if (!state.documentLoaded) return
        autosaveJob?.cancel()
        autosaveJob = null
        if (state.document.dirty && !state.document.saving) flushDocumentInternal()
    }

    /**
     * Back navigation awaits a clean save. With pending edits the callback runs only after the
     * debounce is flushed and every dirty section/title is persisted; failure keeps the user here.
     */
    fun requestLeave(onLeave: () -> Unit) {
        val state = _state.value
        if (!state.documentLoaded || (!state.document.dirty && !state.document.saving)) {
            onLeave()
            return
        }
        pendingExit = onLeave
        pendingExitGeneration = generation
        pendingRestoreRevisionId = null
        pendingSuggestionAcceptId = null
        if (!state.document.saving) {
            autosaveJob?.cancel()
            autosaveJob = null
            flushDocumentInternal()
        } else {
            updateState { it.copy(document = it.document.copy(autosavePending = true)) }
        }
    }

    private fun executeSave(
        projectId: String,
        sent: CompanionDocumentState,
        action: DocumentSaveAction,
    ): DocumentEnvelope = when (action) {
        is DocumentSaveAction.Apply -> repository.documentApply(
            DocumentApplyParams(
                projectId = projectId,
                draftId = sent.id.ifBlank { null },
                title = action.title,
                sections = action.sections,
                latexSource = action.latexSource,
                templateId = action.templateId,
                baseRevision = action.baseRevision,
                kind = "auto",
                label = "Android 成稿自动保存",
            ),
        )

        is DocumentSaveAction.Patch -> repository.documentPatchSection(
            DocumentPatchSectionParams(
                projectId = projectId,
                draftId = sent.id,
                sectionKey = action.sectionKey,
                baseRevision = action.baseRevision,
                title = action.title,
                content = action.content,
                kind = "auto",
                label = "Android 成稿自动保存",
            ),
        )
    }

    private fun handleSaveFailure(failure: Throwable) {
        val rev = conflictRevision(failure)
        pendingExit = null
        pendingExitGeneration = -1
        pendingRestoreRevisionId = null
        pendingSuggestionAcceptId = null
        val message = if (rev != null) {
            "版本冲突：文稿已在别处更新（内核当前修订 $rev）。本地修改尚未保存，请重新载入最新版本后再编辑。"
        } else {
            "保存失败：${describeFailure(failure)}"
        }
        updateState {
            it.copy(
                document = it.document.copy(
                    saving = false,
                    autosavePending = false,
                    saveError = message,
                    conflictCurrentRevision = rev,
                    saveNotice = null,
                ),
                suggestionBusyId = null,
                restoringRevisionId = null,
                suggestionsNotice = null,
            )
        }
    }

    private fun flushDocumentInternal() {
        val state = _state.value
        val gen = generation
        val projectId = boundProjectId
        if (!state.documentLoaded) {
            maybeFinishPendingExit()
            return
        }
        if (state.document.saving || savingLoopActive) return
        if (!state.document.dirty) {
            maybeContinueAfterFlush()
            return
        }
        val token = documentToken
        val wasNew = state.document.isNew
        autosaveJob?.cancel()
        autosaveJob = null
        savingLoopActive = true
        updateState {
            it.copy(
                document = it.document.copy(
                    saving = true,
                    autosavePending = false,
                    saveError = null,
                    saveNotice = null,
                    conflictCurrentRevision = null,
                ),
            )
        }
        viewModelScope.launch {
            try {
                while (true) {
                    if (!isCurrent(gen, projectId) || token != documentToken) return@launch
                    val current = _state.value.document
                    if (!current.dirty) break
                    val action = CompanionDocumentRules.nextSaveAction(current) ?: break
                    val sent = current
                    val outcome = runCatching {
                        withContext(Dispatchers.IO) { executeSave(projectId, sent, action) }
                    }
                    val envelope = outcome.getOrNull()
                    if (envelope == null) {
                        if (!isCurrent(gen, projectId) || token != documentToken) return@launch
                        handleSaveFailure(outcome.exceptionOrNull() ?: IllegalStateException("unknown"))
                        return@launch
                    }
                    if (!isCurrent(gen, projectId) || token != documentToken) return@launch
                    updateState { latest ->
                        latest.copy(
                            document = CompanionDocumentRules.applySaved(
                                state = latest.document,
                                sent = sent,
                                envelope = envelope,
                                keepSaving = true,
                                notice = null,
                            ),
                        )
                    }
                }
                if (!isCurrent(gen, projectId) || token != documentToken) return@launch
                updateState { latest ->
                    latest.copy(
                        document = latest.document.copy(
                            saving = false,
                            autosavePending = false,
                            saveError = null,
                            saveNotice = "已保存 · 修订 ${latest.document.revision}",
                        ),
                    )
                }
                loadRevisions()
                if (wasNew && _state.value.document.id.isNotBlank()) {
                    loadSuggestions()
                }
                if (_state.value.document.dirty) {
                    scheduleAutosave()
                } else {
                    maybeContinueAfterFlush()
                }
            } finally {
                // A reload may already have started a new loop with a newer token; never clear its flag.
                if (token == documentToken) savingLoopActive = false
            }
        }
    }

    private fun maybeContinueAfterFlush() {
        val state = _state.value
        if (state.document.saving || state.document.dirty) return
        val restoreId = pendingRestoreRevisionId
        if (restoreId != null) {
            pendingRestoreRevisionId = null
            performRestoreRevision(restoreId)
            return
        }
        val suggestionId = pendingSuggestionAcceptId
        if (suggestionId != null) {
            pendingSuggestionAcceptId = null
            performSuggestionDecision(suggestionId, "accept")
            return
        }
        maybeFinishPendingExit()
    }

    private fun maybeFinishPendingExit() {
        val callback = pendingExit ?: return
        if (pendingExitGeneration != generation) {
            pendingExit = null
            return
        }
        val doc = _state.value.document
        if (doc.saving || doc.dirty) return
        pendingExit = null
        pendingExitGeneration = -1
        callback()
    }

    // ── Revisions ─────────────────────────────────────────────────────────────────────

    fun loadRevisions() {
        val projectId = boundProjectId.ifBlank { return }
        val doc = _state.value.document
        if (doc.id.isBlank()) {
            revisionsToken += 1
            updateState { it.copy(revisions = emptyList(), revisionsLoading = false, revisionsError = null) }
            return
        }
        val gen = generation
        val draftId = doc.id
        val token = ++revisionsToken
        updateState { it.copy(revisionsLoading = true, revisionsError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.documentHistory(projectId, draftId, limit = 50) }
            }
            if (!isCurrent(gen, projectId) || _state.value.document.id != draftId || token != revisionsToken) return@launch
            outcome.onSuccess { result ->
                updateState { it.copy(revisions = result.revisions, revisionsLoading = false, revisionsError = null) }
            }.onFailure { failure ->
                updateState {
                    it.copy(revisionsLoading = false, revisionsError = "读取修订历史失败：${describeFailure(failure)}")
                }
            }
        }
    }

    /**
     * Restoring first flushes every unsaved edit into a new revision, so the current state stays
     * in history and the restore CAS uses the latest revision. The server restore is append-only.
     */
    fun restoreRevision(revisionId: String) {
        val state = _state.value
        val doc = state.document
        if (revisionId.isBlank() || doc.id.isBlank() || state.restoringRevisionId != null) return
        if (doc.dirty || doc.saving) {
            pendingRestoreRevisionId = revisionId
            pendingSuggestionAcceptId = null
            if (!doc.saving) {
                autosaveJob?.cancel()
                autosaveJob = null
                flushDocumentInternal()
            } else {
                updateState { it.copy(document = it.document.copy(autosavePending = true)) }
            }
            return
        }
        performRestoreRevision(revisionId)
    }

    private fun performRestoreRevision(revisionId: String) {
        val state = _state.value
        val doc = state.document
        val projectId = boundProjectId
        if (projectId.isBlank() || doc.id.isBlank() || doc.dirty || doc.saving || state.restoringRevisionId != null) return
        val gen = generation
        val draftId = doc.id
        val base = doc.revision
        updateState { it.copy(restoringRevisionId = revisionId, document = it.document.copy(saveError = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.documentRestore(
                        DocumentRestoreParams(
                            projectId = projectId,
                            draftId = draftId,
                            revisionId = revisionId,
                            baseRevision = base,
                            label = "Android 恢复修订",
                        ),
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { envelope ->
                if (_state.value.document.id != draftId) return@onSuccess
                val next = CompanionDocumentRules.fromEnvelope(envelope, _state.value.document.selectedSectionKey)
                updateState {
                    it.copy(
                        document = next.copy(saveNotice = "已恢复修订 ${revisionId.take(8)} · 当前修订 ${envelope.revision}"),
                        restoringRevisionId = null,
                    )
                }
                loadRevisions()
                loadSuggestions()
                loadClaims()
            }.onFailure { failure ->
                val rev = conflictRevision(failure)
                updateState {
                    it.copy(
                        restoringRevisionId = null,
                        document = it.document.copy(
                            saveError = if (rev != null) {
                                "版本冲突：文稿已在别处更新（内核当前修订 $rev）；请重新载入后再恢复。"
                            } else {
                                "恢复修订失败：${describeFailure(failure)}"
                            },
                            conflictCurrentRevision = rev,
                        ),
                    )
                }
            }
        }
    }

    // ── Editor suggestions ───────────────────────────────────────────────────────────

    fun loadSuggestions() {
        val state = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val draftId = state.document.id
        if (draftId.isBlank()) {
            suggestionsToken += 1
            updateState {
                it.copy(
                    suggestions = emptyList(),
                    suggestionsLoading = false,
                    suggestionsError = null,
                    suggestionsNotice = null,
                    suggestionBusyId = null,
                )
            }
            return
        }
        val gen = generation
        val token = ++suggestionsToken
        updateState { it.copy(suggestionsLoading = true, suggestionsError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.editorListSuggestions(projectId, draftId, status = null, limit = 50)
                }
            }
            if (!isCurrent(gen, projectId) || _state.value.document.id != draftId || token != suggestionsToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(suggestions = result.suggestions, suggestionsLoading = false, suggestionsError = null)
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(suggestionsLoading = false, suggestionsError = "读取改写建议失败：${describeFailure(failure)}")
                }
            }
        }
    }

    fun decideSuggestion(id: String, decision: String) {
        if (decision != "accept" && decision != "reject") return
        val state = _state.value
        val doc = state.document
        if (id.isBlank() || doc.id.isBlank() || state.suggestionBusyId != null) return
        if (!state.suggestions.any { it.id == id && it.status == "pending" }) return
        if (decision == "accept" && (doc.dirty || doc.saving)) {
            pendingSuggestionAcceptId = id
            pendingRestoreRevisionId = null
            updateState {
                it.copy(
                    suggestionBusyId = id,
                    suggestionsNotice = "先保存当前修改，随后应用改写建议…",
                    suggestionsError = null,
                )
            }
            if (!doc.saving) {
                autosaveJob?.cancel()
                autosaveJob = null
                flushDocumentInternal()
            } else {
                updateState { it.copy(document = it.document.copy(autosavePending = true)) }
            }
            return
        }
        performSuggestionDecision(id, decision)
    }

    private fun performSuggestionDecision(id: String, decision: String) {
        val state = _state.value
        val projectId = boundProjectId
        val draftId = state.document.id
        if (projectId.isBlank() || draftId.isBlank()) return
        val gen = generation
        updateState { it.copy(suggestionBusyId = id, suggestionsError = null, suggestionsNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.editorDecide(projectId, draftId, id, decision) }
            }
            if (!isCurrent(gen, projectId) || _state.value.document.id != draftId) return@launch
            val result = outcome.getOrNull()
            if (result == null) {
                updateState {
                    it.copy(
                        suggestionBusyId = null,
                        suggestionsError = "改写建议处理失败：${describeFailure(outcome.exceptionOrNull() ?: IllegalStateException("unknown"))}",
                    )
                }
                return@launch
            }
            if (decision == "reject" || !result.applied) {
                suggestionsToken += 1
                updateState {
                    it.copy(
                        suggestionBusyId = null,
                        suggestions = it.suggestions.map { old -> if (old.id == id) result.suggestion else old },
                        suggestionsNotice = when {
                            result.suggestion.status == "stale" -> "段落已变化，该建议已标记为 stale，未改动正文"
                            decision == "reject" -> "已拒绝改写建议"
                            else -> "该建议未应用（状态 ${result.suggestion.status}）"
                        },
                    )
                }
                return@launch
            }
            val updatedDraft = result.draft
            if (updatedDraft == null) {
                updateState {
                    it.copy(
                        suggestionBusyId = null,
                        suggestions = it.suggestions.map { old -> if (old.id == id) result.suggestion else old },
                        suggestionsNotice = "建议已接受",
                    )
                }
                loadRevisions()
                loadDocument()
                return@launch
            }
            val currentDoc = _state.value.document
            val applyOutcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.documentApply(
                        DocumentApplyParams(
                            projectId = projectId,
                            draftId = draftId,
                            title = updatedDraft.title,
                            sections = updatedDraft.sections.map { it.copy(wordCount = null) },
                            latexSource = updatedDraft.latexSource,
                            templateId = updatedDraft.templateId,
                            baseRevision = currentDoc.revision,
                            kind = "accept",
                            label = "接受改写建议",
                        ),
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            applyOutcome.onSuccess { envelope ->
                val merged = CompanionDocumentRules
                    .fromEnvelope(envelope, currentDoc.selectedSectionKey)
                    .copy(saveNotice = "已接受建议并记录修订 ${envelope.revision}")
                updateState {
                    it.copy(
                        document = merged,
                        suggestionBusyId = null,
                        suggestions = it.suggestions.map { old -> if (old.id == id) result.suggestion else old },
                        suggestionsNotice = "已接受改写建议并写入修订历史",
                    )
                }
                loadRevisions()
                loadSuggestions()
                loadClaims()
            }.onFailure { failure ->
                val rev = conflictRevision(failure)
                updateState {
                    it.copy(
                        suggestionBusyId = null,
                        suggestionsError = "建议已应用但记录修订失败：${describeFailure(failure)}",
                        document = it.document.copy(
                            saveError = if (rev != null) {
                                "版本冲突：建议已写入正文，但修订记录未写入（内核当前修订 $rev）。请重新载入。"
                            } else {
                                "记录改写修订失败：${describeFailure(failure)}"
                            },
                            conflictCurrentRevision = rev,
                        ),
                    )
                }
            }
        }
    }

    // ── Claim links ─────────────────────────────────────────────────────────────────

    fun loadClaims() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++claimsToken
        updateState { it.copy(claimsLoading = true, claimsError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.claimsList(ListClaimsParams(projectId = projectId, limit = 200))
                }
            }
            if (!isCurrent(gen, projectId) || token != claimsToken) return@launch
            outcome.onSuccess { result ->
                updateState { it.copy(claims = result.claims, claimsLoading = false, claimsError = null) }
            }.onFailure { failure ->
                updateState {
                    it.copy(claimsLoading = false, claimsError = "读取断言关联失败：${describeFailure(failure)}")
                }
            }
        }
    }

    fun decideClaim(id: String, decision: String) {
        if (decision != "accept" && decision != "reject") return
        val state = _state.value
        if (id.isBlank() || state.claimBusyId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(claimBusyId = id, claimsError = null, claimsNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.claimsDecide(projectId, id, decision) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { link ->
                claimsToken += 1
                updateState {
                    it.copy(
                        claims = it.claims.map { old -> if (old.id == link.id) link else old },
                        claimBusyId = null,
                        claimsNotice = "断言关联状态：${link.status}",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(claimBusyId = null, claimsError = "断言裁决失败：${describeFailure(failure)}")
                }
            }
        }
    }

    // ── 复核: deterministic neutral review (review.run / review.decide) ────────────────────

    fun loadReview() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++reviewToken
        val draftId = _state.value.document.id.takeIf { it.isNotBlank() }
        updateState { it.copy(reviewLoading = true, reviewError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.reviewRun(projectId, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != reviewToken) return@launch
            outcome.onSuccess { result ->
                updateState { it.copy(review = result, reviewLoading = false, reviewError = null) }
            }.onFailure { failure ->
                val message = if (failure is CoreException && failure.code == "not_found") {
                    "还没有可复核的结构化文稿。请先到成稿页写入并保存正文，再回来复核。"
                } else {
                    "复核未完成：${describeFailure(failure)}"
                }
                updateState { it.copy(reviewLoading = false, reviewError = message) }
            }
        }
    }

    fun decideReview(fingerprint: String, disposition: String, note: String = "") {
        val state = _state.value
        if (fingerprint.isBlank() || state.reviewDeciding != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(reviewDeciding = fingerprint, reviewError = null, reviewNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.reviewDecide(projectId, fingerprint, disposition, note.ifBlank { null })
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { decision ->
                updateState {
                    it.copy(
                        reviewDeciding = null,
                        reviewNotice = "已记录复核结果：${reviewDispositionLabel(decision.disposition)}",
                    )
                }
                loadReview()
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        reviewDeciding = null,
                        reviewError = "保存复核结果失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    // ── Model profiles + origin-bound keys ─────────────────────────────────────────────

    private fun computeKeyBound(profiles: List<ModelProfile>, profileId: String?): Boolean {
        val profile = profiles.firstOrNull { it.id == profileId } ?: return false
        val store = aiKeyStore ?: return false
        return runCatching { store.hasBinding(profile.id, profile.baseUrl) }.getOrDefault(false)
    }

    fun loadProfiles(showLoading: Boolean = true) {
        val gen = generation
        val projectId = boundProjectId
        val token = ++profilesToken
        if (showLoading) updateState { it.copy(profilesLoading = true, profilesError = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.modelsProfilesGet() }
            }
            if (!isCurrent(gen, projectId) || token != profilesToken) return@launch
            outcome.onSuccess { result ->
                val profiles = result.profiles
                val previous = _state.value
                val active = profiles.firstOrNull { it.id == previous.chatProfileId && it.kind == "chat" && it.enabled }
                    ?: profiles.firstOrNull { it.kind == "chat" && it.enabled }
                    ?: profiles.firstOrNull { it.kind == "chat" }
                val activeId = active?.id
                val keyId = previous.keyProfileId?.takeIf { id -> profiles.any { it.id == id } } ?: activeId
                updateState {
                    it.copy(
                        profiles = profiles,
                        profilesLoading = false,
                        profilesError = null,
                        chatProfileId = activeId,
                        keyProfileId = keyId,
                        keyBound = computeKeyBound(profiles, keyId),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(profilesLoading = false, profilesError = "读取模型配置失败：${describeFailure(failure)}")
                }
            }
        }
    }

    // ── Token usage ledger and daily budget ─────────────────────────────────────────

    /** Load today's usage summary for the bound project; the core also evaluates the budget window. */
    fun loadUsageSummary(showLoading: Boolean = true) {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++usageToken
        if (showLoading) {
            updateState { it.copy(usageSummaryLoading = true, usageSummaryError = null) }
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.aiUsageSummary(
                        projectId = projectId,
                        since = AiUsageRules.localDayStartUtcIso(),
                    )
                }
            }
            if (!isCurrent(gen, projectId) || token != usageToken) return@launch
            outcome.onSuccess { summary ->
                updateState { state ->
                    val draft = if (state.budgetDraftEdited) {
                        state.budgetDraft
                    } else {
                        summary.budget.dailyTokenLimit.toString()
                    }
                    state.copy(
                        usageSummary = summary,
                        usageSummaryLoading = false,
                        usageSummaryError = null,
                        budgetDraft = draft,
                        copilot = CopilotUsageRules.withSummary(state.copilot, summary),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        usageSummaryLoading = false,
                        usageSummaryError = "读取今日 Token 用量失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun updateBudgetDraft(value: String) {
        updateState {
            it.copy(
                budgetDraft = value,
                budgetDraftEdited = true,
                budgetError = null,
                budgetNotice = null,
            )
        }
    }

    /** Validate 0..1_000_000_000, persist via ai.budget.set, then reload today's usage summary. */
    fun saveDailyBudget() {
        val current = _state.value
        if (current.budgetSaving) return
        val problem = AiUsageRules.validateDailyTokenLimit(current.budgetDraft)
        if (problem != null) {
            updateState { it.copy(budgetError = problem, budgetNotice = null) }
            return
        }
        val limit = AiUsageRules.parseDailyTokenLimit(current.budgetDraft) ?: return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(budgetSaving = true, budgetError = null, budgetNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.aiBudgetSet(limit) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                updateState { state ->
                    val summary = state.usageSummary
                    val updatedSummary = summary?.let { existing ->
                        existing.copy(
                            budget = AiUsageRules.withDailyTokenLimit(
                                existing.budget,
                                saved.budget.dailyTokenLimit,
                            ),
                        )
                    }
                    state.copy(
                        usageSummary = updatedSummary,
                        copilot = if (updatedSummary != null) {
                            CopilotUsageRules.withSummary(state.copilot, updatedSummary)
                        } else {
                            state.copilot
                        },
                        budgetDraft = saved.budget.dailyTokenLimit.toString(),
                        budgetDraftEdited = false,
                        budgetSaving = false,
                        budgetError = null,
                        budgetNotice = "每日 Token 预算已保存",
                    )
                }
                loadUsageSummary(showLoading = false)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        budgetSaving = false,
                        budgetNotice = null,
                        budgetError = "保存每日预算失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun startNewProfile() {
        val preset = ProviderDefaults.forProvider("tokendance")
        updateState {
            it.copy(
                profileEditor = ProfileEditorState(
                    label = "TokenDance",
                    kind = ModelProfileRules.KIND_CHAT,
                    transport = ModelProfileRules.TRANSPORT_OPENAI,
                    baseUrl = preset?.baseUrl.orEmpty(),
                    model = preset?.model.orEmpty(),
                ),
            )
        }
    }

    fun editProfile(profile: ModelProfile) {
        updateState {
            it.copy(
                profileEditor = ProfileEditorState(
                    id = profile.id,
                    label = profile.label,
                    kind = profile.kind,
                    transport = profile.transport,
                    baseUrl = profile.baseUrl,
                    model = profile.model,
                    enabled = profile.enabled,
                    dimensions = profile.dimensions?.toString().orEmpty(),
                ),
                profilesNotice = null,
            )
        }
    }

    fun updateProfileEditor(editor: ProfileEditorState) {
        updateState { it.copy(profileEditor = editor.copy(error = null)) }
    }

    fun closeProfileEditor() {
        if (_state.value.profileEditor?.saving == true) return
        updateState { it.copy(profileEditor = null) }
    }

    fun setProfileKind(kind: String) {
        val editor = _state.value.profileEditor ?: return
        val transport = ModelProfileRules.transportFor(kind, editor.transport)
        var next = editor.copy(kind = kind, transport = transport, error = null)
        if (kind == ModelProfileRules.KIND_LAYOUT) next = next.copy(baseUrl = "")
        if (kind == ModelProfileRules.KIND_CHAT && next.baseUrl.isBlank()) {
            val preset = ProviderDefaults.forProvider("tokendance")
            if (preset != null) next = next.copy(baseUrl = preset.baseUrl, model = next.model.ifBlank { preset.model })
        }
        updateState { it.copy(profileEditor = next) }
    }

    /** Selecting a provider replaces endpoint/model with that provider's defaults (custom clears). */
    fun applyProfileProvider(provider: String) {
        val editor = _state.value.profileEditor ?: return
        val preset = ProviderDefaults.forProvider(provider)
        updateState {
            it.copy(
                profileEditor = editor.copy(
                    baseUrl = preset?.baseUrl.orEmpty(),
                    model = preset?.model.orEmpty(),
                    error = null,
                ),
            )
        }
    }

    fun saveProfileEditor() {
        val editor = _state.value.profileEditor ?: return
        if (editor.saving) return
        val problem = ModelProfileRules.validateDraft(
            label = editor.label,
            kind = editor.kind,
            transport = editor.transport,
            baseUrl = editor.baseUrl,
            model = editor.model,
            dimensions = editor.dimensions,
        )
        if (problem != null) {
            updateState { it.copy(profileEditor = editor.copy(error = problem)) }
            return
        }
        val projectId = boundProjectId
        val gen = generation
        updateState { it.copy(profileEditor = editor.copy(saving = true, error = null)) }
        viewModelScope.launch {
            val params = SaveProfileParams(
                id = editor.id?.trim()?.ifEmpty { null },
                label = editor.label.trim(),
                kind = editor.kind,
                transport = editor.transport,
                baseUrl = editor.baseUrl.trim().ifEmpty { null },
                model = editor.model.trim(),
                enabled = editor.enabled,
                dimensions = editor.dimensions.trim().ifEmpty { null }?.toIntOrNull(),
            )
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.modelsProfileSave(params) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                val previousActive = _state.value.chatProfileId
                val shouldActivate = saved.kind == "chat" && saved.enabled &&
                    (previousActive == null || previousActive == saved.id)
                updateState {
                    val profiles = if (it.profiles.any { p -> p.id == saved.id }) {
                        it.profiles.map { p -> if (p.id == saved.id) saved else p }
                    } else {
                        it.profiles + saved
                    }
                    it.copy(
                        profiles = profiles,
                        profileEditor = null,
                        profilesError = null,
                        profilesNotice = if (saved.kind == ModelProfileRules.KIND_CHAT) {
                            "已保存聊天配置「${saved.label}」，请在下方「第二步 · 连接 TokenDance 账户」点「连接 TokenDance 账户」。"
                        } else {
                            "已保存模型配置「${saved.label}」"
                        },
                        chatProfileId = if (shouldActivate) saved.id else it.chatProfileId,
                        keyProfileId = if (saved.kind == ModelProfileRules.KIND_CHAT && it.keyProfileId == saved.id) saved.id else it.keyProfileId,
                    )
                }
                loadProfiles(showLoading = false)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        profileEditor = editor.copy(
                            saving = false,
                            error = "保存模型配置失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun deleteProfile(id: String) {
        val state = _state.value
        if (state.profileBusyId != null || id.isBlank()) return
        val projectId = boundProjectId
        val gen = generation
        updateState { it.copy(profileBusyId = id, profilesError = null, profilesNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.modelsProfileDelete(id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                profilesToken += 1
                val remaining = _state.value.profiles.filterNot { p -> p.id == id }
                val active = remaining.firstOrNull { p -> p.id == _state.value.chatProfileId && p.kind == "chat" && p.enabled }
                    ?: remaining.firstOrNull { p -> p.kind == "chat" && p.enabled }
                    ?: remaining.firstOrNull { p -> p.kind == "chat" }
                val keyId = _state.value.keyProfileId?.takeIf { key -> remaining.any { it.id == key } } ?: active?.id
                updateState {
                    it.copy(
                        profiles = remaining,
                        profileBusyId = null,
                        profilesNotice = "已删除模型配置",
                        chatProfileId = active?.id,
                        keyProfileId = keyId,
                        keyBound = computeKeyBound(remaining, keyId),
                        profileEditor = it.profileEditor?.takeIf { ed -> ed.id != id },
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(profileBusyId = null, profilesError = "删除模型配置失败：${describeFailure(failure)}")
                }
            }
        }
    }

    fun selectChatProfile(id: String) {
        val profile = _state.value.profiles.firstOrNull { it.id == id } ?: return
        if (profile.kind != "chat" || !profile.enabled) return
        updateState { it.copy(chatProfileId = id) }
    }

    fun selectKeyProfile(id: String) {
        val profiles = _state.value.profiles
        val profile = profiles.firstOrNull { it.id == id } ?: return
        updateState {
            it.copy(
                keyProfileId = profile.id,
                keyBound = computeKeyBound(profiles, profile.id),
                keyDraft = "",
                keyError = null,
                keyNotice = null,
            )
        }
    }

    fun updateKeyDraft(value: String) {
        updateState { it.copy(keyDraft = value, keyError = null, keyNotice = null) }
    }

    fun beginTokenDanceOAuth(): String? {
        val profile = _state.value.keyProfile()
        if (profile == null || profile.transport != ModelProfileRules.TRANSPORT_OPENAI) {
            updateState { it.copy(keyError = "先选择一个聊天模型配置，再连接 TokenDance。") }
            return null
        }
        EndpointPolicy.validateBaseUrl(profile.baseUrl)?.let { problem ->
            updateState { it.copy(keyError = "模型配置的服务地址无效：$problem") }
            return null
        }
        return runCatching { TokenDanceOAuth.createAuthorization() }
            .onSuccess { authorization ->
                updateState {
                    it.copy(
                        tokenDanceVerifier = authorization.verifier,
                        tokenDanceCodeDraft = "",
                        keyError = null,
                        keyNotice = "已打开 TokenDance 授权页。完成授权后复制页面显示的授权码，返回此处粘贴。",
                    )
                }
            }
            .onFailure { failure -> updateState { it.copy(keyError = "创建 TokenDance 授权请求失败：${describeFailure(failure)}") } }
            .getOrNull()?.url
    }

    fun updateTokenDanceCodeDraft(value: String) {
        updateState { it.copy(tokenDanceCodeDraft = value, keyError = null) }
    }

    fun exchangeTokenDanceCode() {
        val state = _state.value
        if (state.tokenDanceBusy) return
        val profile = state.keyProfile() ?: return
        val verifier = state.tokenDanceVerifier
        if (verifier.isNullOrBlank()) {
            updateState { it.copy(keyError = "授权流程已失效，请重新连接 TokenDance。") }
            return
        }
        if (profile.transport != ModelProfileRules.TRANSPORT_OPENAI ||
            !TokenDanceOAuth.BASE_URL.equals(profile.baseUrl.trim().trimEnd('/'), ignoreCase = true)
        ) {
            updateState { it.copy(keyError = "TokenDance OAuth 只会绑定到 TokenDance 网关配置，请先选择该配置。") }
            return
        }
        val code = state.tokenDanceCodeDraft.trim()
        if (code.isEmpty()) {
            updateState { it.copy(keyError = "请粘贴 TokenDance 授权码。") }
            return
        }
        val store = aiKeyStore
        if (store == null) {
            updateState { it.copy(keyError = KEY_UNAVAILABLE) }
            return
        }
        val gen = generation
        val projectId = boundProjectId
        updateState { it.copy(tokenDanceBusy = true, keyError = null, keyNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    val key = TokenDanceOAuth.exchangeCode(code, verifier)
                    store.saveBinding(profile.id, profile.baseUrl, key)
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        tokenDanceBusy = false,
                        tokenDanceVerifier = null,
                        tokenDanceCodeDraft = "",
                        keyBound = computeKeyBound(it.profiles, it.keyProfileId),
                        keyError = null,
                        keyNotice = "TokenDance 已连接。密钥已加密保存到 Android Keystore，并绑定当前 profile 与服务地址。",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        tokenDanceBusy = false,
                        keyError = "TokenDance 授权失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun saveProfileKey() {
        val state = _state.value
        if (state.keyBusy) return
        val profile = state.profiles.firstOrNull { it.id == state.keyProfileId } ?: return
        val store = aiKeyStore
        if (store == null) {
            updateState { it.copy(keyError = KEY_UNAVAILABLE) }
            return
        }
        if (profile.transport != ModelProfileRules.TRANSPORT_OPENAI) {
            updateState { it.copy(keyError = "只有 OpenAI 兼容传输的模型配置需要 API Key。") }
            return
        }
        EndpointPolicy.validateBaseUrl(profile.baseUrl)?.let { problem ->
            updateState { it.copy(keyError = "无法绑定密钥：$problem") }
            return
        }
        val key = state.keyDraft.trim()
        if (key.isEmpty()) {
            updateState { it.copy(keyError = "API Key 不能为空。") }
            return
        }
        val gen = generation
        val projectId = boundProjectId
        val profileId = profile.id
        val baseUrl = profile.baseUrl
        updateState { it.copy(keyBusy = true, keyError = null, keyNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { store.saveBinding(profileId, baseUrl, key) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                val currentProfile = _state.value.profiles.firstOrNull { it.id == profileId }
                val sameOrigin = currentProfile != null &&
                    EndpointPolicy.normalizeBaseUrl(currentProfile.baseUrl) == EndpointPolicy.normalizeBaseUrl(baseUrl)
                updateState {
                    it.copy(
                        keyBusy = false,
                        keyDraft = if (sameOrigin) "" else it.keyDraft,
                        keyBound = computeKeyBound(it.profiles, it.keyProfileId),
                        keyNotice = "API Key 已使用 Android Keystore 加密保存，仅绑定 " +
                            AiKeyBinding.describe(profileId, baseUrl) + "。",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        keyBusy = false,
                        keyError = "保存 API Key 失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    fun clearProfileKey() {
        val state = _state.value
        if (state.keyBusy) return
        val profile = state.profiles.firstOrNull { it.id == state.keyProfileId } ?: return
        val store = aiKeyStore
        if (store == null) {
            updateState { it.copy(keyError = KEY_UNAVAILABLE) }
            return
        }
        val gen = generation
        val projectId = boundProjectId
        updateState { it.copy(keyBusy = true, keyError = null, keyNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { store.clearBinding(profile.id, profile.baseUrl) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        keyBusy = false,
                        keyDraft = "",
                        keyBound = computeKeyBound(it.profiles, it.keyProfileId),
                        keyNotice = "已清除 ${AiKeyBinding.describe(profile.id, profile.baseUrl)} 的密钥。",
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(keyBusy = false, keyError = "清除 API Key 失败：${describeFailure(failure)}")
                }
            }
        }
    }

    // ── Copilot: search.query → core ai.tasks.prepare → egress confirm → streaming → ai.verify ──

    fun openCopilot() {
        copilotToken += 1
        cancelCopilotJob()
        updateState {
            it.copy(copilot = CopilotState(open = true, usageSummary = it.usageSummary))
        }
    }

    fun closeCopilot() {
        copilotToken += 1
        cancelCopilotJob()
        updateState { it.copy(copilot = CopilotState(open = false)) }
    }

    /** Open the dialog directly in 逐句精讲 mode with the selected passage as the sentence. */
    fun openExplain(sentence: String) {
        val trimmed = sentence.trim()
        if (trimmed.isEmpty()) return
        copilotToken += 1
        cancelCopilotJob()
        updateState {
            it.copy(
                copilot = CopilotState(
                    open = true,
                    mode = "explain",
                    sentence = trimmed.take(AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS),
                    usageSummary = it.usageSummary,
                ),
            )
        }
    }

    /** Cancel the active streaming/verification job and keep the partial answer marked unverified. */
    fun stopCopilot() {
        val copilot = _state.value.copilot
        if (!copilot.asking && !copilot.generating) return
        copilotToken += 1
        cancelCopilotJob()
        updateState { state ->
            val current = state.copilot
            if (!current.asking && !current.generating) return@updateState state
            state.copy(
                copilot = current.copy(
                    asking = false,
                    generating = false,
                    stopped = true,
                    verifying = false,
                    verification = null,
                    verificationError = null,
                    answer = CopilotVerificationRules.stoppedAnswer(current.answer),
                ),
            )
        }
    }

    fun updateCopilotQuestion(question: String) {
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    question = question,
                    error = null,
                    searchError = null,
                    noEvidence = false,
                ),
            )
        }
    }

    /** Switch between evidence Q&A (copilot.answer) and sentence close reading (copilot.explain). */
    fun setCopilotMode(mode: String) {
        val normalized = if (mode == "explain") "explain" else "answer"
        val c = _state.value.copilot
        if (c.searching || c.asking || c.generating || c.verifying || c.mode == normalized) return
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    mode = normalized,
                    searching = false,
                    searchError = null,
                    error = null,
                    hits = emptyList(),
                    totalPassages = 0,
                    noEvidence = false,
                    preview = null,
                    confirmOpen = false,
                    asking = false,
                    generating = false,
                    stopped = false,
                    answer = "",
                    answeredPreview = null,
                    modelUsed = "",
                    elapsedMs = 0,
                    usage = null,
                    verifying = false,
                    verification = null,
                    verificationError = null,
                    accountingNote = null,
                ),
            )
        }
    }

    fun updateCopilotSentence(sentence: String) {
        updateState { it.copy(copilot = it.copilot.copy(sentence = sentence, error = null)) }
    }

    fun updateCopilotContext(context: String) {
        updateState { it.copy(copilot = it.copilot.copy(context = context, error = null)) }
    }

    fun updateCopilotBackground(background: String) {
        updateState { it.copy(copilot = it.copilot.copy(background = background, error = null)) }
    }

    fun askCopilot() {
        val current = _state.value
        val copilot = current.copilot
        if (copilot.searching || copilot.asking || copilot.generating || copilot.verifying) return
        val projectId = boundProjectId.ifBlank { return }
        val question = copilot.question.trim()
        if (question.isEmpty()) {
            updateState { it.copy(copilot = it.copilot.copy(error = "请输入问题")) }
            return
        }
        if (question.length > CopilotRules.MAX_QUESTION_CHARS) {
            updateState {
                it.copy(copilot = it.copilot.copy(error = "问题不能超过 ${CopilotRules.MAX_QUESTION_CHARS} 个字符"))
            }
            return
        }
        val token = ++copilotToken
        val gen = generation
        cancelCopilotJob()
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    searching = true,
                    searchError = null,
                    error = null,
                    hits = emptyList(),
                    totalPassages = 0,
                    noEvidence = false,
                    preview = null,
                    confirmOpen = false,
                    asking = false,
                    generating = false,
                    stopped = false,
                    answer = "",
                    answeredPreview = null,
                    modelUsed = "",
                    elapsedMs = 0,
                    usage = null,
                    verifying = false,
                    verification = null,
                    verificationError = null,
                    accountingNote = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.searchQuery(projectId, question, limit = 8) }
            }
            if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
            val result = outcome.getOrNull()
            if (result == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            searchError = "检索项目段落失败：${describeFailure(outcome.exceptionOrNull() ?: IllegalStateException("unknown"))}",
                        ),
                    )
                }
                return@launch
            }
            val evidence = AiTaskContracts.evidenceFromHits(
                result.hits.filter { it.passageId.isNotBlank() && it.text.isNotBlank() },
            )
            if (result.hits.isEmpty() || evidence.isEmpty()) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            noEvidence = true,
                            preview = null,
                            confirmOpen = false,
                        ),
                    )
                }
                return@launch
            }
            val researchQuestion = _state.value.project?.question.orEmpty()
            val prepareOutcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.aiTasksPrepareCopilot(question, researchQuestion, evidence)
                }
            }
            if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
            val prepared = prepareOutcome.getOrNull()
            if (prepared == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = "准备问答任务失败：${describeFailure(prepareOutcome.exceptionOrNull() ?: IllegalStateException("unknown"))}",
                            preview = null,
                            confirmOpen = false,
                        ),
                    )
                }
                return@launch
            }
            if (prepared.messages.isEmpty() || prepared.egress.evidenceCount <= 0 ||
                prepared.egress.passageIds.isEmpty() || prepared.maxTokens <= 0
            ) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = "内核返回的 copilot.answer 准备结果不完整，已取消发送。",
                            preview = null,
                            confirmOpen = false,
                        ),
                    )
                }
                return@launch
            }
            val profile = _state.value.activeChatProfile()
            if (profile == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = "尚未配置启用的 OpenAI 兼容问答模型。请到「模型与设置」添加 chat 配置并选择用于 Copilot。",
                        ),
                    )
                }
                return@launch
            }
            val base = EndpointPolicy.normalizeBaseUrl(profile.baseUrl)
            val policyProblem = EndpointPolicy.validateBaseUrl(base)
            val origin = EndpointPolicy.originOf(base)
            if (policyProblem != null || origin == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = "模型「${profile.label}」的地址不符合安全策略：${policyProblem ?: "无法解析 origin"}",
                        ),
                    )
                }
                return@launch
            }
            val store = aiKeyStore
            if (store == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = KEY_UNAVAILABLE,
                        ),
                    )
                }
                return@launch
            }
            val bound = runCatching { store.hasBinding(profile.id, profile.baseUrl) }.getOrDefault(false)
            if (!bound) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = "模型「${profile.label}」在 $origin 尚未绑定 API Key。请到「模型与设置」选中该配置，保存仅属于此 profile + origin 的密钥。",
                        ),
                    )
                }
                return@launch
            }
            val preview = CopilotPreview(
                profileId = profile.id,
                profileLabel = profile.label,
                baseUrl = base,
                origin = origin,
                model = profile.model,
                question = question,
                evidence = evidence,
                taskId = prepared.taskId.ifBlank { AiTaskContracts.TASK_COPILOT_ANSWER },
                schema = prepared.schema,
                version = prepared.version,
                messages = prepared.messages,
                temperature = prepared.temperature,
                maxTokens = prepared.maxTokens,
                egress = prepared.egress,
                destinationUrl = "$base/chat/completions",
            )
            updateState {
                it.copy(
                    copilot = it.copilot.copy(
                        searching = false,
                        hits = result.hits,
                        totalPassages = result.totalPassages,
                        preview = preview,
                        confirmOpen = true,
                        error = null,
                    ),
                )
            }
        }
    }

    /**
     * Prepare copilot.explain (逐句精讲, inspired by 知阶 Knowledge Ladder): only the selected
     * sentence, optional surrounding context and reader background leave the device; no whole
     * paper is uploaded and no retrieval is required.
     */
    fun askExplain() {
        val current = _state.value
        val copilot = current.copilot
        if (copilot.searching || copilot.asking || copilot.generating || copilot.verifying) return
        val projectId = boundProjectId.ifBlank { return }
        val sentence = copilot.sentence.trim()
        val context = copilot.context.trim()
        val background = copilot.background.trim()
        val validation = when {
            sentence.length < AiTaskContracts.MIN_EXPLAIN_SENTENCE_CHARS ->
                "请输入需要精讲的原句（至少 ${AiTaskContracts.MIN_EXPLAIN_SENTENCE_CHARS} 个字）"
            sentence.length > AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS ->
                "原句不能超过 ${AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS} 个字符"
            context.length > AiTaskContracts.MAX_EXPLAIN_CONTEXT_CHARS ->
                "前后文不能超过 ${AiTaskContracts.MAX_EXPLAIN_CONTEXT_CHARS} 个字符"
            background.length > AiTaskContracts.MAX_EXPLAIN_BACKGROUND_CHARS ->
                "读者背景不能超过 ${AiTaskContracts.MAX_EXPLAIN_BACKGROUND_CHARS} 个字符"
            else -> null
        }
        if (validation != null) {
            updateState { it.copy(copilot = it.copilot.copy(error = validation)) }
            return
        }
        val token = ++copilotToken
        val gen = generation
        cancelCopilotJob()
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    searching = false,
                    searchError = null,
                    error = null,
                    preview = null,
                    confirmOpen = false,
                    asking = false,
                    generating = false,
                    stopped = false,
                    answer = "",
                    answeredPreview = null,
                    modelUsed = "",
                    elapsedMs = 0,
                    usage = null,
                    verifying = false,
                    verification = null,
                    verificationError = null,
                    accountingNote = null,
                ),
            )
        }
        viewModelScope.launch {
            val researchQuestion = _state.value.project?.question.orEmpty()
            val prepareOutcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.aiTasksPrepareExplain(sentence, context, background, researchQuestion)
                }
            }
            if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
            val prepared = prepareOutcome.getOrNull()
            if (prepared == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = "准备逐句精讲任务失败：${describeFailure(prepareOutcome.exceptionOrNull() ?: IllegalStateException("unknown"))}",
                            preview = null,
                            confirmOpen = false,
                        ),
                    )
                }
                return@launch
            }
            if (prepared.messages.isEmpty() || prepared.maxTokens <= 0) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = "内核返回的 copilot.explain 准备结果不完整，已取消发送。",
                            preview = null,
                            confirmOpen = false,
                        ),
                    )
                }
                return@launch
            }
            val profile = _state.value.activeChatProfile()
            if (profile == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = "尚未配置启用的 OpenAI 兼容问答模型。请到「模型与设置」添加 chat 配置并选择用于 Copilot。",
                        ),
                    )
                }
                return@launch
            }
            val base = EndpointPolicy.normalizeBaseUrl(profile.baseUrl)
            val policyProblem = EndpointPolicy.validateBaseUrl(base)
            val origin = EndpointPolicy.originOf(base)
            if (policyProblem != null || origin == null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = "模型「${profile.label}」的地址不符合安全策略：${policyProblem ?: "无法解析 origin"}",
                        ),
                    )
                }
                return@launch
            }
            val store = aiKeyStore
            if (store == null) {
                updateState { it.copy(copilot = it.copilot.copy(error = KEY_UNAVAILABLE)) }
                return@launch
            }
            val bound = runCatching { store.hasBinding(profile.id, profile.baseUrl) }.getOrDefault(false)
            if (!bound) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = "模型「${profile.label}」在 $origin 尚未绑定 API Key。请到「模型与设置」选中该配置，保存仅属于此 profile + origin 的密钥。",
                        ),
                    )
                }
                return@launch
            }
            val preview = CopilotPreview(
                profileId = profile.id,
                profileLabel = profile.label,
                baseUrl = base,
                origin = origin,
                model = profile.model,
                question = sentence,
                evidence = emptyList(),
                taskId = prepared.taskId.ifBlank { AiTaskContracts.TASK_COPILOT_EXPLAIN },
                schema = prepared.schema,
                version = prepared.version,
                messages = prepared.messages,
                temperature = prepared.temperature,
                maxTokens = prepared.maxTokens,
                egress = prepared.egress,
                destinationUrl = "$base/chat/completions",
            )
            updateState {
                it.copy(
                    copilot = it.copilot.copy(
                        hits = emptyList(),
                        totalPassages = 0,
                        noEvidence = false,
                        preview = preview,
                        confirmOpen = true,
                        error = null,
                    ),
                )
            }
        }
    }

    fun cancelCopilotConfirm() {
        updateState { it.copy(copilot = it.copilot.copy(confirmOpen = false, preview = null)) }
    }

    /** Append one ai.usage.record row; failures only set a note and never hide answer/stop state. */
    private suspend fun recordCopilotUsage(
        gen: Long,
        projectId: String,
        preview: CopilotPreview,
        outcome: String,
        usage: AiUsage?,
        elapsedMs: Long,
    ) {
        val params = AiUsageRules.copilotRecordParams(
            projectId = projectId,
            version = preview.version,
            profileId = preview.profileId,
            model = preview.model,
            outcome = outcome,
            usage = usage,
            elapsedMs = elapsedMs,
            taskId = preview.taskId,
        )
        val result = runCatching {
            withContext(NonCancellable + Dispatchers.IO) {
                repository.aiUsageRecord(
                    projectId = params.projectId,
                    taskId = params.taskId,
                    version = params.version,
                    modelId = params.modelId,
                    promptTokens = params.promptTokens ?: 0L,
                    completionTokens = params.completionTokens ?: 0L,
                    totalTokens = params.totalTokens ?: 0L,
                    elapsedMs = params.elapsedMs ?: 0L,
                    outcome = params.outcome ?: "ok",
                )
            }
        }
        if (result.isSuccess) {
            if (isCurrent(gen, projectId)) loadUsageSummary(showLoading = false)
        } else {
            val failure = result.exceptionOrNull() ?: IllegalStateException("usage record failed")
            val note = "用量记录失败：${describeFailure(failure)}"
            if (isCurrent(gen, projectId)) {
                updateState { state ->
                    if (state.projectId != projectId) {
                        state
                    } else {
                        state.copy(copilot = CopilotUsageRules.withAccountingNote(state.copilot, note))
                    }
                }
            }
        }
    }

    fun confirmCopilotSend() {
        val current = _state.value
        val copilot = current.copilot
        val preview = copilot.preview
        if (preview == null || !copilot.confirmOpen || copilot.asking || copilot.generating || copilot.verifying) return
        val projectId = boundProjectId
        val token = copilotToken
        val gen = generation
        val liveProfile = current.profiles.firstOrNull { it.id == preview.profileId && it.kind == "chat" && it.enabled }
        if (liveProfile == null ||
            EndpointPolicy.normalizeBaseUrl(liveProfile.baseUrl) != preview.baseUrl ||
            EndpointPolicy.originOf(liveProfile.baseUrl) != preview.origin ||
            EndpointPolicy.validateBaseUrl(preview.baseUrl) != null
        ) {
            updateState {
                it.copy(
                    copilot = it.copilot.copy(
                        confirmOpen = false,
                        preview = null,
                        error = "模型配置已变更或停用，已取消发送。请关闭问答后重新发起。",
                    ),
                )
            }
            return
        }
        val store = aiKeyStore
        if (store == null) {
            updateState {
                it.copy(
                    copilot = it.copilot.copy(
                        confirmOpen = false,
                        preview = null,
                        error = KEY_UNAVAILABLE,
                    ),
                )
            }
            return
        }
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    confirmOpen = false,
                    asking = true,
                    generating = true,
                    stopped = false,
                    error = null,
                    answer = "",
                    answeredPreview = preview,
                    modelUsed = "",
                    elapsedMs = 0,
                    usage = null,
                    verifying = false,
                    verification = null,
                    verificationError = null,
                    accountingNote = null,
                ),
            )
        }
        cancelCopilotJob()
        copilotJob = viewModelScope.launch {
            var completed: com.sciark.android.data.AiChatResult? = null
            var accountable = false
            var recorded = false
            var outcome = "cancelled"
            var callStartedAt = 0L
            try {
                val summaryOutcome = runCatching {
                    withContext(Dispatchers.IO) {
                        repository.aiUsageSummary(
                            projectId = projectId,
                            since = AiUsageRules.localDayStartUtcIso(),
                        )
                    }
                }
                val summary = summaryOutcome.getOrNull()
                if (summary == null) {
                    val failure = summaryOutcome.exceptionOrNull() ?: IllegalStateException("unknown")
                    if (isCurrent(gen, projectId) && token == copilotToken) {
                        updateState { state ->
                            if (state.projectId != projectId || token != copilotToken) {
                                state
                            } else {
                                state.copy(
                                    copilot = CopilotUsageRules.blockForSummaryFailure(
                                        state.copilot,
                                        "读取今日 Token 用量失败，已取消发送：${describeFailure(failure)}",
                                    ),
                                )
                            }
                        }
                    }
                    return@launch
                }
                if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
                updateState { state ->
                    if (state.projectId != projectId || token != copilotToken) {
                        state
                    } else {
                        state.copy(
                            usageSummary = summary,
                            usageSummaryLoading = false,
                            usageSummaryError = null,
                            budgetDraft = if (state.budgetDraftEdited) {
                                state.budgetDraft
                            } else {
                                summary.budget.dailyTokenLimit.toString()
                            },
                            copilot = CopilotUsageRules.withSummary(state.copilot, summary),
                        )
                    }
                }
                if (CopilotUsageRules.blockedError(summary) != null) {
                    if (isCurrent(gen, projectId) && token == copilotToken) {
                        updateState { state ->
                            if (state.projectId != projectId || token != copilotToken) {
                                state
                            } else {
                                state.copy(copilot = CopilotUsageRules.blockForBudget(state.copilot, summary))
                            }
                        }
                    }
                    return@launch
                }
                accountable = true
                val key = withContext(Dispatchers.IO) { store.loadBinding(preview.profileId, preview.baseUrl) }
                    ?: throw AiClientException("该 profile + origin 的绑定密钥已不存在，已取消发送。请重新保存密钥。")
                callStartedAt = System.nanoTime()
                // Local-only redaction (研序): emails, phones, ID numbers and IPs never leave the
                // device; the replacement map lives only for this one outbound request.
                val outboundMessages = RedactionRules.redactMessages(preview.messages).messages
                val result = aiClient.chatStream(
                    settings = AiSettings(
                        provider = "custom",
                        baseUrl = preview.baseUrl,
                        model = preview.model,
                        temperature = preview.temperature,
                        maxTokens = preview.maxTokens,
                        enabled = true,
                    ),
                    apiKey = key,
                    messages = outboundMessages,
                    onDelta = { delta ->
                        updateState { state ->
                            val c = state.copilot
                            if (token != copilotToken || state.projectId != projectId || !c.asking || !c.generating) {
                                state
                            } else {
                                state.copy(copilot = c.copy(answer = c.answer + delta, error = null))
                            }
                        }
                    },
                )
                completed = result
                outcome = "ok"
                recorded = true
            } catch (e: CancellationException) {
                outcome = "cancelled"
                throw e
            } catch (failure: Throwable) {
                outcome = "failed"
                if (isCurrent(gen, projectId) && token == copilotToken) {
                    updateState { state ->
                        val c = state.copilot
                        if (!c.asking && !c.generating) {
                            state
                        } else {
                            state.copy(
                                copilot = c.copy(
                                    asking = false,
                                    generating = false,
                                    error = "AI 请求失败：${describeFailure(failure)}",
                                ),
                            )
                        }
                    }
                }
                return@launch
            } finally {
                if (accountable && !recorded) {
                    val fallbackUsage = completed?.usage
                    val elapsed = completed?.elapsedMs ?: if (callStartedAt > 0L) {
                        (System.nanoTime() - callStartedAt) / 1_000_000L
                    } else {
                        0L
                    }
                    val finalOutcome = if (completed != null) "ok" else outcome
                    recordCopilotUsage(gen, projectId, preview, finalOutcome, fallbackUsage, elapsed)
                }
            }
            val result = completed ?: return@launch
            val answer = result.content
            if (isCurrent(gen, projectId) && token == copilotToken) {
                updateState { state ->
                    val c = state.copilot
                    if (token != copilotToken || state.projectId != projectId) {
                        state
                    } else {
                        state.copy(
                            copilot = c.copy(
                                asking = false,
                                generating = false,
                                stopped = false,
                                error = null,
                                answer = answer,
                                answeredPreview = preview,
                                modelUsed = result.model.ifBlank { preview.model },
                                elapsedMs = result.elapsedMs,
                                usage = result.usage,
                                verifying = true,
                                verification = null,
                                verificationError = null,
                            ),
                        )
                    }
                }
            }
            recordCopilotUsage(gen, projectId, preview, "ok", result.usage, result.elapsedMs)
            if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
            val verifyOutcome = try {
                Result.success(
                    withContext(Dispatchers.IO) {
                        if (preview.taskId == AiTaskContracts.TASK_COPILOT_EXPLAIN) {
                            repository.aiVerifyExplain(answer, preview.egress.passageIds)
                        } else {
                            repository.aiVerifyCopilot(answer, preview.egress.passageIds)
                        }
                    },
                )
            } catch (e: CancellationException) {
                throw e
            } catch (failure: Throwable) {
                Result.failure(failure)
            }
            if (!isCurrent(gen, projectId) || token != copilotToken) return@launch
            verifyOutcome.onSuccess { verification ->
                updateState { state ->
                    val c = state.copilot
                    if (token != copilotToken || state.projectId != projectId) {
                        state
                    } else {
                        state.copy(
                            copilot = c.copy(
                                verifying = false,
                                verification = verification,
                                verificationError = null,
                            ),
                        )
                    }
                }
            }.onFailure { failure ->
                updateState { state ->
                    val c = state.copilot
                    if (token != copilotToken || state.projectId != projectId) {
                        state
                    } else {
                        state.copy(
                            copilot = c.copy(
                                verifying = false,
                                verification = null,
                                verificationError = (if (preview.taskId == AiTaskContracts.TASK_COPILOT_EXPLAIN) "精讲校验失败：" else "引用校验失败：") +
                                    describeFailure(failure),
                            ),
                        )
                    }
                }
            }
        }
    }

    companion object {
        private const val KEY_UNAVAILABLE =
            "系统密钥库（Android Keystore）不可用，无法安全保存或读取 AI 密钥；为避免泄露，不会改用明文保存。"
    }
}

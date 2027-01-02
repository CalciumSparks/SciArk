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
import com.sciark.android.data.ArchiveKindRules
import com.sciark.android.data.ArchiveLabels
import com.sciark.android.data.AuditLabels
import com.sciark.android.data.AuditParams
import com.sciark.android.data.AuditParsing
import com.sciark.android.data.ByokPresets
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.FigureSaveParams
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
import com.sciark.android.data.EvidenceDiffExplanation
import com.sciark.android.data.EvidencePaperSummary
import com.sciark.android.data.EvidenceSourceTypeCount
import com.sciark.android.data.EvidenceStatusCount
import com.sciark.android.data.EvidenceSummaryDto
import com.sciark.android.data.ExplainEntryDto
import com.sciark.android.data.GlossaryTermDto
import com.sciark.android.data.ListClaimsParams
import com.sciark.android.data.ListEvidenceParams
import com.sciark.android.data.ModelListRules
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.ProviderDefaults
import com.sciark.android.data.TokenDanceOAuth
import com.sciark.android.data.RedactionRules
import com.sciark.android.data.ProjectRepository
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.ProjectWorkspaceRules
import com.sciark.android.data.SaveProfileParams
import com.sciark.android.data.SynthesisLabels
import com.sciark.android.data.UpdateEvidenceParams
import com.sciark.android.data.MaterialDto
import com.sciark.android.data.NoteDto
import com.sciark.android.data.BilingualComparison
import com.sciark.android.data.DraftDocument
import com.sciark.android.data.EditorDiagnosticsResult
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.WritingLabels
import com.sciark.android.data.toMeta
import com.sciark.android.ui.longformStatusLabel
import java.io.File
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
    /** Discards late `GET /models` responses after editor close/kind/transport/endpoint changes. */
    private var profileModelsToken: Int = 0
    private var usageToken: Int = 0
    // 0.25 reading archive tokens
    private var materialsToken: Int = 0
    private var materialPreviewToken: Int = 0
    private var materialDiffToken: Int = 0
    private var notesToken: Int = 0
    private var glossaryToken: Int = 0
    private var explainHistoryToken: Int = 0
    private var evidenceSummaryToken: Int = 0
    private var evidenceDiffToken: Int = 0
    // 0.26 synthesis tokens
    private var synthesisToken: Int = 0
    private var recomputeToken: Int = 0
    private var mapToken: Int = 0
    private var mapsListToken: Int = 0
    private var mapDetailToken: Int = 0
    private var mapDiffToken: Int = 0
    // 0.27 writing extras tokens
    private var writingDiagnosticsToken: Int = 0
    private var diffPreviewToken: Int = 0
    private var diffSummaryToken: Int = 0
    private var longformToken: Int = 0
    private var bilingualToken: Int = 0
    private var writingExtrasDocId: String = ""
    // 0.28 review audit tokens
    private var reportExportToken: Int = 0
    private var savedReportsToken: Int = 0
    private var reportViewerToken: Int = 0
    private var statcheckToken: Int = 0
    private var integrityToken: Int = 0
    private var colorCheckToken: Int = 0
    private var figuresToken: Int = 0
    private var preflightToken: Int = 0
    private var pendingHighlightEntry: ExplainEntryDto? = null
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
            if (existing.project?.id == project.id && !existing.deskSaving) {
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
        profilesToken += 1
        profileModelsToken += 1
        copilotToken += 1
        usageToken += 1
        materialsToken += 1
        materialPreviewToken += 1
        materialDiffToken += 1
        notesToken += 1
        glossaryToken += 1
        explainHistoryToken += 1
        evidenceSummaryToken += 1
        evidenceDiffToken += 1
        synthesisToken += 1
        recomputeToken += 1
        mapToken += 1
        mapsListToken += 1
        mapDetailToken += 1
        mapDiffToken += 1
        writingDiagnosticsToken += 1
        diffPreviewToken += 1
        diffSummaryToken += 1
        longformToken += 1
        bilingualToken += 1
        writingExtrasDocId = ""
        reportExportToken += 1
        savedReportsToken += 1
        reportViewerToken += 1
        statcheckToken += 1
        integrityToken += 1
        colorCheckToken += 1
        figuresToken += 1
        preflightToken += 1
        pendingHighlightEntry = null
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
                // 0.28：进入复核时并行刷新完整性报告、已保存报告与图表列表（best-effort，旧内核如实提示）。
                loadReviewAudit()
            }
            CompanionSpace.SYNTHESIS -> {
                val current = _state.value
                if (current.claims.isEmpty() && !current.claimsLoading) {
                    loadClaims()
                }
                // 0.26：进入综合时读取证据矩阵/图谱与研究地图快照列表（若尚未加载）。
                val synthesis = current.synthesis
                if ((synthesis.matrix == null && !synthesis.matrixLoading) ||
                    (synthesis.graph == null && !synthesis.graphLoading)
                ) {
                    loadSynthesis()
                }
                if (!synthesis.mapsLoaded && !synthesis.mapsLoading) {
                    loadResearchMaps()
                }
            }
            CompanionSpace.READING -> {
                val archive = _state.value.archive
                if (!archive.materialsLoaded && !archive.materialsLoading) loadMaterials()
                if (!archive.notesLoaded && !archive.notesLoading) loadNotes()
                if (!archive.glossaryLoaded && !archive.glossaryLoading) loadGlossary()
                if (!archive.explainHistoryLoaded && !archive.explainHistoryLoading) loadExplainHistory()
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

    fun clearReadingHighlight() {
        pendingHighlightEntry = null
        updateState { it.copy(highlightPassageId = null, readingStatusNote = null) }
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
        val highlightEntry = pendingHighlightEntry
        updateState {
            it.copy(
                readingSearching = true,
                readingSearchError = null,
                readingSearched = false,
                readingHits = emptyList(),
                highlightPassageId = if (highlightEntry != null) it.highlightPassageId else null,
                readingStatusNote = if (highlightEntry != null) it.readingStatusNote else null,
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.searchQuery(projectId, query, limit = 10) }
            }
            if (!isCurrent(gen, projectId) || _state.value.readingQuery.trim() != query) return@launch
            outcome.onSuccess { result ->
                val highlight = highlightEntry?.let { ReadingArchiveRules.highlightForEntry(it, result.hits) }
                if (highlightEntry != null) pendingHighlightEntry = null
                updateState {
                    it.copy(
                        readingSearching = false,
                        readingSearched = true,
                        readingHits = result.hits,
                        readingTotalPassages = result.totalPassages,
                        readingSearchError = null,
                        highlightPassageId = highlight?.first ?: it.highlightPassageId.takeIf { highlightEntry == null },
                        readingStatusNote = highlight?.second ?: it.readingStatusNote.takeIf { highlightEntry == null },
                        index = it.index.copy(passages = result.totalPassages, loaded = true),
                    )
                }
            }.onFailure { failure ->
                val message = "段落检索失败：${describeFailure(failure)}"
                val wasHighlight = highlightEntry != null
                if (highlightEntry != null) {
                    pendingHighlightEntry = null
                    updateState {
                        it.copy(
                            readingSearching = false,
                            readingSearched = true,
                            readingHits = emptyList(),
                            readingSearchError = message,
                            highlightPassageId = null,
                            readingStatusNote = if (wasHighlight) "原句未能定位：$message" else it.readingStatusNote,
                        )
                    }
                } else {
                    updateState {
                        it.copy(
                            readingSearching = false,
                            readingSearched = true,
                            readingHits = emptyList(),
                            readingSearchError = message,
                        )
                    }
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
                loadEvidenceSummary(result.cards)
            }.onFailure { failure ->
                updateState {
                    it.copy(evidenceLoading = false, evidenceError = "读取证据卡失败：${describeFailure(failure)}")
                }
            }
        }
    }

    /** Fallback summary derived from the list when evidence.summary is unavailable (older core). */
    private fun fallbackEvidenceSummary(cards: List<EvidenceCardDto>): EvidenceSummaryDto {
        val active = cards.count { it.status == "active" }
        val stale = cards.count { it.status == "stale" }
        val byStatus = cards.groupingBy { it.status }.eachCount().map { (status, count) ->
            EvidenceStatusCount(status = status, count = count)
        }.sortedBy { it.status }
        val bySource = cards.groupingBy { it.sourceType ?: "" }.eachCount().map { (sourceType, count) ->
            EvidenceSourceTypeCount(sourceType = sourceType, count = count)
        }.sortedBy { it.sourceType }
        val byPaper = cards.groupBy { it.paperId }.map { (paperId, list) ->
            val first = list.first()
            EvidencePaperSummary(
                paperId = paperId,
                paperTitle = first.paperTitle,
                total = list.size,
                active = list.count { it.status == "active" },
                stale = list.count { it.status == "stale" },
            )
        }.sortedByDescending { it.total }
        return EvidenceSummaryDto(
            total = cards.size,
            active = active,
            stale = stale,
            byStatus = byStatus,
            bySourceType = bySource,
            byPaper = byPaper,
        )
    }

    /**
     * 0.25: load evidence.summary best-effort. When the core does not implement the RPC
     * (older kernel) the summary falls back to counts derived from the loaded cards and an
     * honest error note is stored.
     */
    fun loadEvidenceSummary(cards: List<EvidenceCardDto> = _state.value.evidence) {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++evidenceSummaryToken
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.evidenceSummary(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != evidenceSummaryToken) return@launch
            outcome.onSuccess { summary ->
                updateState {
                    it.copy(archive = it.archive.copy(evidenceSummary = summary, evidenceSummaryError = null))
                }
            }.onFailure { failure ->
                val fallback = fallbackEvidenceSummary(cards)
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            evidenceSummary = fallback,
                            evidenceSummaryError = unsupported ?: "证据汇总不可用：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 0.25: revalidate every evidence card, then reload the list and summary. */
    fun revalidateAllEvidence() {
        val state = _state.value
        if (state.archive.evidenceRevalidatingAll || state.evidenceBusyId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState {
            it.copy(
                evidenceError = null,
                evidenceNotice = null,
                archive = it.archive.copy(evidenceRevalidatingAll = true),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.evidenceRevalidateAll(projectId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(evidenceRevalidatingAll = false, evidenceSummaryError = null),
                        evidenceNotice = "已重新验证 ${result.revalidated} 条 · 有效 ${result.active} · 待复核 ${result.stale}",
                    )
                }
                loadEvidence()
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(evidenceRevalidatingAll = false),
                        evidenceError = unsupported ?: "全部重新验证失败：${describeFailure(failure)}",
                    )
                }
            }
        }
    }

    /** 0.25: open the diff dialog for one evidence card (evidence.diff). */
    fun showEvidenceDiff(cardId: String) {
        val state = _state.value
        if (cardId.isBlank()) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++evidenceDiffToken
        val quote = state.evidence.firstOrNull { it.id == cardId }?.quote.orEmpty()
        updateState {
            it.copy(
                archive = it.archive.copy(
                    evidenceDiff = EvidenceDiffUiState(cardId = cardId, loading = true, cardQuote = quote),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.evidenceDiff(projectId, cardId) }
            }
            if (!isCurrent(gen, projectId) || token != evidenceDiffToken) return@launch
            outcome.onSuccess { result ->
                updateState { stateNow ->
                    val existing = stateNow.archive.evidenceDiff
                    if (existing == null || existing.cardId != cardId) {
                        stateNow
                    } else {
                        stateNow.copy(
                            archive = stateNow.archive.copy(
                                evidenceDiff = existing.copy(
                                    loading = false,
                                    error = null,
                                    cardQuote = result.card.quote.ifBlank { existing.cardQuote },
                                    explanation = result.explanation,
                                ),
                            ),
                        )
                    }
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { stateNow ->
                    val existing = stateNow.archive.evidenceDiff ?: return@updateState stateNow
                    if (existing.cardId != cardId) {
                        stateNow
                    } else {
                        stateNow.copy(
                            archive = stateNow.archive.copy(
                                evidenceDiff = existing.copy(
                                    loading = false,
                                    error = unsupported ?: "读取差异说明失败：${describeFailure(failure)}",
                                ),
                            ),
                        )
                    }
                }
            }
        }
    }

    fun closeEvidenceDiff() {
        evidenceDiffToken += 1
        updateState { it.copy(archive = it.archive.copy(evidenceDiff = null)) }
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
                                id = composer.editingId.orEmpty(),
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

    // ── 0.25 资料库：学习材料与快照 ─────────────────────────────────────────────────────

    fun loadMaterials(force: Boolean = false) {
        val state = _state.value
        if (state.archive.materialsLoaded && !force && !state.archive.materialsLoading) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++materialsToken
        updateState {
            it.copy(
                archive = it.archive.copy(
                    materialsLoading = true,
                    materialsError = null,
                    materialImportError = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.listMaterials(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != materialsToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            materials = result.materials,
                            materialsLoading = false,
                            materialsLoaded = true,
                            materialsError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            materialsLoading = false,
                            materialsError = unsupported ?: "读取学习材料失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
            // Capabilities are best-effort metadata; failure never blocks the list.
            runCatching {
                withContext(Dispatchers.IO) { repository.materialsCapabilities() }
            }.onSuccess { caps ->
                if (!isCurrent(gen, projectId)) return@onSuccess
                updateState { it.copy(archive = it.archive.copy(materialsCapabilities = caps)) }
            }
        }
    }

    /** 0.25: surface a picker/SAF error from the screen in the materials section. */
    fun reportMaterialImportError(message: String?) {
        updateState { it.copy(archive = it.archive.copy(materialImportError = message)) }
    }

    /** 0.25: import from a cached file (SAF copy done on IO by the screen/VM). */
    fun importMaterialFromPicked(format: String, cacheFile: File, displayName: String) {
        val state = _state.value
        if (state.archive.importingMaterial) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState {
            it.copy(
                archive = it.archive.copy(
                    importingMaterial = true,
                    materialImportError = null,
                    materialsNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    try {
                        repository.importMaterial(
                            projectId = projectId,
                            format = format,
                            fileName = displayName.takeIf { it.isNotBlank() },
                            sourcePath = cacheFile.absolutePath,
                            source = "android-import",
                        )
                    } finally {
                        // Cache copy is only a bridge for the core to copy into attachments.
                        runCatching { cacheFile.delete() }
                    }
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            applyMaterialImportOutcome(projectId, outcome, displayName.ifBlank { "学习材料" })
        }
    }

    /** 0.25: import pasted plain text / Markdown without touching the filesystem. */
    fun importMaterialText(format: String, title: String, text: String) {
        val state = _state.value
        if (state.archive.importingMaterial) return
        val projectId = boundProjectId.ifBlank { return }
        if (text.trim().isEmpty()) {
            updateState { it.copy(archive = it.archive.copy(materialImportError = "粘贴的正文不能为空")) }
            return
        }
        if (format !in listOf(ArchiveLabels.FORMAT_MD, ArchiveLabels.FORMAT_TXT)) {
            updateState { it.copy(archive = it.archive.copy(materialImportError = "粘贴导入只支持 Markdown 或纯文本")) }
            return
        }
        val gen = generation
        val displayName = title.trim().ifBlank { "粘贴文本" }
        updateState {
            it.copy(
                archive = it.archive.copy(
                    importingMaterial = true,
                    materialImportError = null,
                    materialsNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.importMaterial(
                        projectId = projectId,
                        format = format,
                        text = text,
                        title = title.trim().takeIf { it.isNotBlank() },
                        source = "android-paste",
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            applyMaterialImportOutcome(projectId, outcome, displayName)
        }
    }

    private fun applyMaterialImportOutcome(
        projectId: String,
        outcome: Result<com.sciark.android.data.MaterialImportResult>,
        label: String,
    ) {
        outcome.onSuccess { imported ->
            val material = imported.material
            updateState { state ->
                val existing = state.archive.materials.filterNot { it.id == material.id }
                state.copy(
                    archive = state.archive.copy(
                        materials = if (material.id.isNotBlank()) listOf(material) + existing else existing,
                        materialsLoaded = true,
                        importingMaterial = false,
                        materialImportError = null,
                        materialsNotice = buildString {
                            append("已导入「${material.fileName.ifBlank { label }}」")
                            if (material.status == "parsed") {
                                append(" · ${material.pageCount} 页 · ${material.charCount} 字 · 段落 ${imported.passageCount}")
                            } else if (material.status == "needs_manual") {
                                append(" · 需人工整理")
                            } else if (material.status == "failed") {
                                append(" · 解析失败")
                            }
                            imported.createdPaper?.takeIf { it }?.let { append(" · 已建档文献") }
                        },
                    ),
                )
            }
            // Refresh snapshot/passage-derived views after a new material changes the index.
            loadIndexStatus()
        }.onFailure { failure ->
            val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
            updateState { state ->
                state.copy(
                    archive = state.archive.copy(
                        importingMaterial = false,
                        materialImportError = unsupported ?: "导入学习材料失败：${describeFailure(failure)}",
                    ),
                )
            }
        }
    }

    fun previewMaterial(id: String) {
        val state = _state.value
        if (id.isBlank()) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++materialPreviewToken
        val material = state.archive.materials.firstOrNull { it.id == id }
        val title = material?.let { ArchiveLabels.formatLabel(it.kind) + " · " + it.fileName } ?: id
        updateState {
            it.copy(
                archive = it.archive.copy(
                    materialPreview = MaterialPreviewState(materialId = id, title = title, loading = true),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.readMaterial(projectId, id) }
            }
            if (!isCurrent(gen, projectId) || token != materialPreviewToken) return@launch
            outcome.onSuccess { result ->
                updateState { stateNow ->
                    val preview = stateNow.archive.materialPreview ?: return@updateState stateNow
                    if (preview.materialId != id) {
                        stateNow
                    } else {
                        stateNow.copy(
                            archive = stateNow.archive.copy(
                                materialPreview = preview.copy(
                                    loading = false,
                                    error = null,
                                    title = ArchiveLabels.formatLabel(result.material.kind) + " · " +
                                        result.material.fileName.ifBlank { preview.title },
                                    text = result.text,
                                ),
                            ),
                        )
                    }
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { stateNow ->
                    val preview = stateNow.archive.materialPreview ?: return@updateState stateNow
                    if (preview.materialId != id) {
                        stateNow
                    } else {
                        stateNow.copy(
                            archive = stateNow.archive.copy(
                                materialPreview = preview.copy(
                                    loading = false,
                                    error = unsupported ?: "读取材料文本失败：${describeFailure(failure)}",
                                ),
                            ),
                        )
                    }
                }
            }
        }
    }

    fun closeMaterialPreview() {
        materialPreviewToken += 1
        updateState { it.copy(archive = it.archive.copy(materialPreview = null)) }
    }

    fun snapshotMaterial(id: String) {
        val state = _state.value
        if (id.isBlank() || state.archive.materialSnapshotingId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState {
            it.copy(
                archive = it.archive.copy(
                    materialSnapshotingId = id,
                    materialsNotice = null,
                    materialImportError = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.snapshotMaterial(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                val capturedAt = result.snapshot.capturedAt
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            materialSnapshotingId = null,
                            materialsNotice = "已为材料创建快照" + (if (capturedAt.isNotBlank()) " · $capturedAt" else ""),
                        ),
                    )
                }
                val diffState = _state.value.archive.materialDiffState
                if (diffState != null && diffState.materialId == id) reloadMaterialSnapshots(diffState)
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            materialSnapshotingId = null,
                            materialImportError = unsupported ?: "创建材料快照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    private fun reloadMaterialSnapshots(current: MaterialDiffUiState, newToId: String? = null) {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++materialDiffToken
        updateState { state ->
            state.copy(
                archive = state.archive.copy(
                    materialDiffState = current.copy(loading = true, error = null),
                ),
            )
        }
        viewModelScope.launch {
            val snapshotsOutcome = runCatching {
                withContext(Dispatchers.IO) { repository.listMaterialSnapshots(projectId, current.materialId) }
            }
            if (!isCurrent(gen, projectId) || token != materialDiffToken) return@launch
            val snapshots = snapshotsOutcome.getOrNull()?.snapshots.orEmpty()
            if (snapshotsOutcome.isFailure) {
                val failure = snapshotsOutcome.exceptionOrNull()!!
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { state ->
                    val diff = state.archive.materialDiffState ?: return@updateState state
                    if (diff.materialId != current.materialId) state else state.copy(
                        archive = state.archive.copy(
                            materialDiffState = diff.copy(
                                loading = false,
                                error = unsupported ?: "读取材料快照失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
                return@launch
            }
            val defaultPair = ReadingArchiveRules.defaultSnapshotPair(snapshots)
            val toId = newToId ?: current.toId?.takeIf { id -> snapshots.any { it.id == id } } ?: defaultPair.second
            val fromId = current.fromId?.takeIf { id -> snapshots.any { it.id == id } } ?: defaultPair.first
            val diffOutcome = if (toId == null) {
                Result.success(null)
            } else {
                runCatching {
                    withContext(Dispatchers.IO) {
                        repository.diffMaterial(projectId, current.materialId, fromId, toId)
                    }
                }
            }
            if (!isCurrent(gen, projectId) || token != materialDiffToken) return@launch
            val diff = diffOutcome.getOrNull()
            val diffFailure = diffOutcome.exceptionOrNull()
            val unsupported = diffFailure?.let { ReadingArchiveRules.unsupportedMessage(it) }
            updateState { state ->
                val existing = state.archive.materialDiffState ?: return@updateState state
                if (existing.materialId != current.materialId) {
                    state
                } else {
                    state.copy(
                        archive = state.archive.copy(
                            materialDiffState = existing.copy(
                                snapshots = snapshots,
                                fromId = fromId,
                                toId = toId,
                                diff = diff,
                                loading = false,
                                error = when {
                                    diffFailure == null -> null
                                    unsupported != null -> unsupported
                                    else -> "计算材料差异失败：${describeFailure(diffFailure)}"
                                },
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun openMaterialDiff(id: String) {
        val state = _state.value
        if (id.isBlank()) return
        val material = state.archive.materials.firstOrNull { it.id == id }
        val title = material?.let { "${ArchiveLabels.formatLabel(it.kind)} · ${it.fileName}" } ?: id
        val initial = MaterialDiffUiState(materialId = id, materialTitle = title, loading = true)
        updateState { it.copy(archive = it.archive.copy(materialDiffState = initial)) }
        reloadMaterialSnapshots(initial)
    }

    fun selectMaterialDiffSnapshot(fromId: String?, toId: String?) {
        val current = _state.value.archive.materialDiffState ?: return
        if (current.loading) return
        if (fromId != null && toId != null && fromId == toId) return
        reloadMaterialSnapshots(current.copy(fromId = fromId, toId = toId))
    }

    fun closeMaterialDiff() {
        materialDiffToken += 1
        updateState { it.copy(archive = it.archive.copy(materialDiffState = null)) }
    }

    fun deleteMaterial(id: String) {
        val state = _state.value
        if (id.isBlank() || state.archive.deletingMaterialId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val material = state.archive.materials.firstOrNull { it.id == id }
        val label = material?.fileName?.ifBlank { null } ?: "材料"
        updateState {
            it.copy(
                archive = it.archive.copy(
                    deletingMaterialId = id,
                    materialImportError = null,
                    materialsNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteMaterial(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                materialsToken += 1
                updateState { stateNow ->
                    val archive = stateNow.archive
                    stateNow.copy(
                        archive = archive.copy(
                            materials = archive.materials.filterNot { it.id == id },
                            deletingMaterialId = null,
                            materialsNotice = "已删除「$label」",
                            materialPreview = archive.materialPreview?.takeIf { it.materialId != id },
                            materialDiffState = archive.materialDiffState?.takeIf { it.materialId != id },
                        ),
                    )
                }
                loadIndexStatus()
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            deletingMaterialId = null,
                            materialImportError = unsupported ?: "删除材料失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 0.25 资料库：笔记 / 截图 / 归档 ─────────────────────────────────────────────────

    fun setNoteFilterKind(kind: String) {
        val normalized = kind.takeIf { it in ArchiveKindRules.noteKinds } ?: ""
        if (_state.value.archive.noteFilterKind == normalized) return
        updateState { it.copy(archive = it.archive.copy(noteFilterKind = normalized)) }
        loadNotes(force = true)
    }

    /**
     * Folder filter: null = all folders, "" = uncategorized (notes without a folder),
     * non-blank = that folder name.
     */
    fun setNoteFilterFolder(folder: String?) {
        val normalized = folder?.trim()
        if (_state.value.archive.noteFilterFolder == normalized) return
        updateState { it.copy(archive = it.archive.copy(noteFilterFolder = normalized)) }
        loadNotes(force = true)
    }

    fun setNoteQuery(query: String) {
        updateState {
            it.copy(archive = it.archive.copy(noteQuery = query.take(ReadingArchiveRules.MAX_NOTE_QUERY_CHARS), notesError = null))
        }
    }

    fun searchNotes() {
        val state = _state.value
        if (state.archive.noteQuery.length > ReadingArchiveRules.MAX_NOTE_QUERY_CHARS) {
            updateState {
                it.copy(archive = it.archive.copy(notesError = "检索词不能超过 ${ReadingArchiveRules.MAX_NOTE_QUERY_CHARS} 个字符"))
            }
            return
        }
        loadNotes(force = true)
    }

    fun loadNotes(force: Boolean = true) {
        val state = _state.value
        if (!force && state.archive.notesLoaded) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++notesToken
        val archive = state.archive
        updateState { it.copy(archive = it.archive.copy(notesLoading = true, notesError = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.listNotes(
                        projectId = projectId,
                        kind = archive.noteFilterKind.takeIf { it.isNotBlank() },
                        folder = archive.noteFilterFolder,
                        query = ReadingArchiveRules.normalizeNoteQuery(archive.noteQuery),
                    )
                }
            }
            if (!isCurrent(gen, projectId) || token != notesToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            notes = result.notes,
                            notesLoading = false,
                            notesLoaded = true,
                            notesError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            notesLoading = false,
                            notesError = unsupported ?: "读取笔记失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
            loadNoteFolders(gen, projectId)
        }
    }

    private fun loadNoteFolders(gen: Long, projectId: String) {
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.listNoteFolders(projectId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            noteFolders = result.folders,
                            noteFoldersTotal = result.total,
                        ),
                    )
                }
            }
        }
    }

    fun startNoteCreate(kind: String = ArchiveKindRules.NOTE, evidenceCardId: String? = null, paperId: String? = null) {
        val normalized = kind.takeIf { it in ArchiveKindRules.noteKinds } ?: ArchiveKindRules.NOTE
        updateState {
            it.copy(
                archive = it.archive.copy(
                    noteEditor = NoteEditorState(
                        kind = normalized,
                        evidenceCardId = evidenceCardId?.trim()?.ifEmpty { null },
                        paperId = paperId?.trim()?.ifEmpty { null },
                    ),
                    notesNotice = null,
                ),
            )
        }
    }

    fun startNoteEdit(note: NoteDto) {
        updateState {
            it.copy(
                archive = it.archive.copy(
                    noteEditor = NoteEditorState(
                        id = note.id,
                        kind = note.kind.ifBlank { ArchiveKindRules.NOTE },
                        title = note.title,
                        body = note.body,
                        folder = note.folder,
                        tagsDraft = note.tags.joinToString(", "),
                    ),
                    notesNotice = null,
                ),
            )
        }
    }

    fun updateNoteEditor(editor: NoteEditorState) {
        updateState {
            it.copy(archive = it.archive.copy(noteEditor = editor.copy(error = null)))
        }
    }

    fun cancelNoteEditor() {
        if (_state.value.archive.noteEditor?.saving == true) return
        updateState { it.copy(archive = it.archive.copy(noteEditor = null)) }
    }

    fun saveNoteEditor() {
        val state = _state.value
        val editor = state.archive.noteEditor ?: return
        if (editor.saving) return
        val problem = ReadingArchiveRules.validateNoteDraft(editor)
        if (problem != null) {
            updateState { it.copy(archive = it.archive.copy(noteEditor = editor.copy(error = problem))) }
            return
        }
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val tags = ArchiveLabels.parseTags(editor.tagsDraft)
        updateState { it.copy(archive = it.archive.copy(noteEditor = editor.copy(saving = true, error = null))) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    if (editor.editing) {
                        repository.updateNote(
                            projectId = projectId,
                            id = editor.id!!,
                            title = editor.title.trim(),
                            body = editor.body.trim(),
                            folder = editor.folder.trim(),
                            tags = tags,
                        )
                    } else {
                        repository.createNote(
                            projectId = projectId,
                            title = editor.title.trim(),
                            kind = editor.kind,
                            body = editor.body.trim().takeIf { it.isNotEmpty() },
                            folder = editor.folder.trim().takeIf { it.isNotEmpty() },
                            paperId = editor.paperId,
                            evidenceCardId = editor.evidenceCardId,
                            tags = tags.takeIf { it.isNotEmpty() },
                            sourcePath = editor.sourcePath,
                            fileName = editor.fileName,
                            mime = editor.mime,
                        )
                    }
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                // Best-effort cleanup of the cache copy created by the SAF picker (never user files).
                if (!editor.editing && !editor.sourcePath.isNullOrBlank()) {
                    val cached = File(editor.sourcePath)
                    if (cached.absolutePath.replace('\\', '/').contains("/note-pick-import/")) {
                        runCatching { cached.delete() }
                    }
                }
                val note = saved.note
                notesToken += 1
                updateState { stateNow ->
                    val archive = stateNow.archive
                    val existing = archive.notes.indexOfFirst { it.id == note.id }
                    val next = if (existing >= 0) {
                        archive.notes.map { if (it.id == note.id) note else it }
                    } else {
                        listOf(note) + archive.notes
                    }
                    stateNow.copy(
                        archive = archive.copy(
                            notes = next,
                            notesLoaded = true,
                            noteEditor = null,
                            notesNotice = if (editor.editing) "已更新「${note.title}」" else "已创建「${note.title}」",
                        ),
                    )
                }
                // Folder counts and attachment metadata are owned by the core; refresh honestly.
                runCatching { withContext(Dispatchers.IO) { repository.listNoteFolders(projectId) } }
                    .onSuccess { folders ->
                        if (!isCurrent(gen, projectId)) return@onSuccess
                        updateState {
                            it.copy(
                                archive = it.archive.copy(
                                    noteFolders = folders.folders,
                                    noteFoldersTotal = folders.total,
                                ),
                            )
                        }
                    }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { stateNow ->
                    val latest = stateNow.archive.noteEditor ?: return@updateState stateNow
                    stateNow.copy(
                        archive = stateNow.archive.copy(
                            noteEditor = latest.copy(
                                saving = false,
                                error = unsupported ?: "保存笔记失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun startNoteLink(
        note: NoteDto,
        candidatesByType: Map<String, List<NoteLinkCandidate>> = emptyMap(),
    ) {
        val firstType = ArchiveLabels.noteTargetTypes.first()
        updateState {
            it.copy(
                archive = it.archive.copy(
                    noteLinkEditor = NoteLinkEditorState(
                        noteId = note.id,
                        noteTitle = note.title,
                        targetType = firstType,
                        candidatesByType = candidatesByType,
                        selectedTargetId = candidatesByType[firstType].orEmpty().firstOrNull()?.id.orEmpty(),
                    ),
                    notesNotice = null,
                ),
            )
        }
    }

    fun updateNoteLinkEditor(editor: NoteLinkEditorState) {
        updateState {
            val previous = it.archive.noteLinkEditor
            // When target type changes, clear any selection that belonged to the previous type.
            val updated = if (previous != null && editor.targetType != previous.targetType) {
                editor.copy(selectedTargetId = "", error = null)
            } else {
                editor.copy(error = null)
            }
            it.copy(archive = it.archive.copy(noteLinkEditor = updated))
        }
    }

    fun cancelNoteLink() {
        if (_state.value.archive.noteLinkEditor?.saving == true) return
        updateState { it.copy(archive = it.archive.copy(noteLinkEditor = null)) }
    }

    fun saveNoteLink() {
        val state = _state.value
        val editor = state.archive.noteLinkEditor ?: return
        if (editor.saving) return
        if (editor.targetType !in ArchiveLabels.noteTargetTypes) {
            updateState {
                it.copy(archive = it.archive.copy(noteLinkEditor = editor.copy(error = "关联目标类型无效")))
            }
            return
        }
        val targetId = editor.selectedTargetId.trim()
        if (targetId.isEmpty()) {
            updateState {
                it.copy(archive = it.archive.copy(noteLinkEditor = editor.copy(error = "请选择要关联的目标")))
            }
            return
        }
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(archive = it.archive.copy(noteLinkEditor = editor.copy(saving = true, error = null))) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.linkNote(projectId, editor.noteId, editor.targetType, targetId)
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                val note = saved.note
                updateState { stateNow ->
                    val archive = stateNow.archive
                    stateNow.copy(
                        archive = archive.copy(
                            notes = archive.notes.map { if (it.id == note.id) note else it },
                            noteLinkEditor = null,
                            notesNotice = "已关联到${ArchiveLabels.noteTargetTypeLabel(editor.targetType)}",
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { stateNow ->
                    val latest = stateNow.archive.noteLinkEditor ?: return@updateState stateNow
                    stateNow.copy(
                        archive = stateNow.archive.copy(
                            noteLinkEditor = latest.copy(
                                saving = false,
                                error = unsupported ?: "关联笔记失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun unlinkNote(noteId: String, targetType: String, targetId: String) {
        val state = _state.value
        if (noteId.isBlank() || targetId.isBlank() || state.archive.noteBusyId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(archive = it.archive.copy(noteBusyId = noteId, notesError = null, notesNotice = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.unlinkNote(projectId, noteId, targetType, targetId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                val note = saved.note
                updateState { stateNow ->
                    val archive = stateNow.archive
                    stateNow.copy(
                        archive = archive.copy(
                            notes = archive.notes.map { if (it.id == note.id) note else it },
                            noteBusyId = null,
                            notesNotice = "已取消关联",
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            noteBusyId = null,
                            notesError = unsupported ?: "取消关联失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun deleteNote(id: String) {
        val state = _state.value
        if (id.isBlank() || state.archive.noteDeletingId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(archive = it.archive.copy(noteDeletingId = id, notesError = null, notesNotice = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteNote(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                notesToken += 1
                updateState { stateNow ->
                    val archive = stateNow.archive
                    stateNow.copy(
                        archive = archive.copy(
                            notes = archive.notes.filterNot { it.id == id },
                            noteDeletingId = null,
                            notesNotice = "已删除资料",
                            noteEditor = archive.noteEditor?.takeIf { it.id != id },
                            noteLinkEditor = archive.noteLinkEditor?.takeIf { it.noteId != id },
                        ),
                    )
                }
                loadNoteFolders(gen, projectId)
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            noteDeletingId = null,
                            notesError = unsupported ?: "删除资料失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 0.25 资料库：术语表 ─────────────────────────────────────────────────────────────

    fun loadGlossary() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++glossaryToken
        val query = _state.value.archive.glossaryQuery
        updateState { it.copy(archive = it.archive.copy(glossaryLoading = true, glossaryError = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.listGlossaryTerms(projectId, query = query.trim().takeIf { it.isNotEmpty() })
                }
            }
            if (!isCurrent(gen, projectId) || token != glossaryToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            terms = result.terms,
                            glossaryLoading = false,
                            glossaryLoaded = true,
                            glossaryError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            glossaryLoading = false,
                            glossaryError = unsupported ?: "读取术语表失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun setGlossaryQuery(query: String) {
        updateState { it.copy(archive = it.archive.copy(glossaryQuery = query.take(ReadingArchiveRules.MAX_NOTE_QUERY_CHARS), glossaryError = null)) }
    }

    fun searchGlossary() {
        if (_state.value.archive.glossaryLoading) return
        loadGlossary()
    }

    fun startGlossaryAdd() {
        updateState { it.copy(archive = it.archive.copy(glossaryEditor = GlossaryEditorState(), glossaryNotice = null)) }
    }

    fun updateGlossaryEditor(editor: GlossaryEditorState) {
        updateState { it.copy(archive = it.archive.copy(glossaryEditor = editor.copy(error = null))) }
    }

    fun cancelGlossaryEditor() {
        if (_state.value.archive.glossaryEditor?.saving == true) return
        updateState { it.copy(archive = it.archive.copy(glossaryEditor = null)) }
    }

    fun saveGlossaryEditor() {
        val state = _state.value
        val editor = state.archive.glossaryEditor ?: return
        if (editor.saving) return
        val problem = ReadingArchiveRules.validateGlossaryDraft(editor)
        if (problem != null) {
            updateState { it.copy(archive = it.archive.copy(glossaryEditor = editor.copy(error = problem))) }
            return
        }
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val aliases = ArchiveLabels.parseTags(editor.aliasesDraft)
        updateState { it.copy(archive = it.archive.copy(glossaryEditor = editor.copy(saving = true, error = null))) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.addGlossaryTerm(
                        projectId = projectId,
                        term = editor.term.trim(),
                        definition = editor.definition.trim(),
                        aliases = aliases.takeIf { it.isNotEmpty() },
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { saved ->
                val term = saved.term
                updateState { stateNow ->
                    val archive = stateNow.archive
                    val existing = archive.terms.indexOfFirst { it.id == term.id }
                    val next = if (existing >= 0) {
                        archive.terms.map { if (it.id == term.id) term else it }
                    } else {
                        listOf(term) + archive.terms
                    }
                    stateNow.copy(
                        archive = archive.copy(
                            terms = next,
                            glossaryLoaded = true,
                            glossaryEditor = null,
                            glossaryNotice = "已添加术语「${term.term}」",
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState { stateNow ->
                    val latest = stateNow.archive.glossaryEditor ?: return@updateState stateNow
                    stateNow.copy(
                        archive = stateNow.archive.copy(
                            glossaryEditor = latest.copy(
                                saving = false,
                                error = unsupported ?: "添加术语失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun deleteGlossaryTerm(id: String) {
        val state = _state.value
        if (id.isBlank() || state.archive.glossaryDeletingId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        updateState { it.copy(archive = it.archive.copy(glossaryDeletingId = id, glossaryError = null, glossaryNotice = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteGlossaryTerm(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                glossaryToken += 1
                updateState { stateNow ->
                    val archive = stateNow.archive
                    stateNow.copy(
                        archive = archive.copy(
                            terms = archive.terms.filterNot { it.id == id },
                            glossaryDeletingId = null,
                            glossaryNotice = "已删除术语",
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            glossaryDeletingId = null,
                            glossaryError = unsupported ?: "删除术语失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 0.25 资料库：精讲历史 ───────────────────────────────────────────────────────────

    fun loadExplainHistory() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++explainHistoryToken
        updateState {
            it.copy(archive = it.archive.copy(explainHistoryLoading = true, explainHistoryError = null))
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.listExplainHistory(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != explainHistoryToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            explainHistory = result.entries,
                            explainHistoryLoading = false,
                            explainHistoryLoaded = true,
                            explainHistoryError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
                updateState {
                    it.copy(
                        archive = it.archive.copy(
                            explainHistoryLoading = false,
                            explainHistoryError = unsupported ?: "读取精讲历史失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun viewExplainEntry(entry: ExplainEntryDto) {
        updateState { it.copy(archive = it.archive.copy(explainDetail = entry)) }
    }

    fun closeExplainDetail() {
        updateState { it.copy(archive = it.archive.copy(explainDetail = null)) }
    }

    /**
     * Jump back to the passage an explain entry came from: close the detail dialog, place the
     * original sentence into the reading query and search, then highlight the matching hit.
     */
    fun jumpToExplainSentence(entry: ExplainEntryDto) {
        val sentence = entry.sentence.trim()
        if (sentence.isEmpty()) return
        pendingHighlightEntry = entry
        updateState {
            it.copy(
                archive = it.archive.copy(explainDetail = null),
                readingQuery = sentence.take(2000),
                readingSearchError = null,
                readingStatusNote = "正在定位精讲原句所在段落…",
                highlightPassageId = null,
            )
        }
        searchPassages()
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
                loadWritingExtras()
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
        val changed = _state.value.document.selectedSectionKey != key
        updateState { it.copy(document = CompanionDocumentRules.selectSection(it.document, key)) }
        if (changed && _state.value.document.id.isNotBlank()) {
            loadWritingDiagnostics()
        }
    }

    /** Deep link from Review or Synthesis into a specific draft section. */
    fun openDraftSection(sectionKey: String) {
        selectSpace(CompanionSpace.DRAFT)
        if (sectionKey.isNotBlank() && _state.value.document.sections.any { it.key == sectionKey }) {
            selectDocumentSection(sectionKey)
        }
    }

    /** Deep link from any station into Reading search with a pre-filled quote query. */
    fun openReadingForQuote(query: String) {
        selectSpace(CompanionSpace.READING)
        if (query.isNotBlank()) {
            setReadingQuery(query.take(160))
        }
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
                    loadWritingExtras()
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
                loadWritingDiagnostics()
                loadBilingual()
                loadLongformAudit(force = true)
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
                loadSuggestionDiffSummaries()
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
                if (decision == "reject") {
                    updateState {
                        it.copy(
                            writingExtras = it.writingExtras.copy(
                                diffSummaries = it.writingExtras.diffSummaries - id,
                            ),
                        )
                    }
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
                loadWritingDiagnostics()
                loadBilingual()
                loadLongformAudit(force = true)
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

    // ── 0.26 综合工作台：证据矩阵/图谱、确定性重算、研究地图与快照差异 ────────────────

    private fun synthesisUnsupported(failure: Throwable): String? = SynthesisLabels.unsupportedMessage(failure)

    /** 读取证据矩阵（含冲突）与证据图谱；两者独立，任一失败不影响另一结果。 */
    fun loadSynthesis() {
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++synthesisToken
        val draftId = _state.value.document.id.takeIf { it.isNotBlank() }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    matrixLoading = true,
                    matrixError = null,
                    matrixNotice = null,
                    graphLoading = true,
                    graphError = null,
                ),
            )
        }
        viewModelScope.launch {
            val matrixOutcome = runCatching {
                withContext(Dispatchers.IO) { repository.synthesisMatrix(projectId, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != synthesisToken) return@launch
            (matrixOutcome.getOrNull() ?: matrixOutcome.exceptionOrNull())?.let { value ->
                when (value) {
                    is com.sciark.android.data.SynthesisMatrixDto -> updateState {
                        it.copy(
                            synthesis = it.synthesis.copy(
                                matrix = value,
                                matrixLoading = false,
                                matrixError = null,
                            ),
                        )
                    }
                    else -> {
                        val failure = matrixOutcome.exceptionOrNull()!!
                        updateState {
                            it.copy(
                                synthesis = it.synthesis.copy(
                                    matrixLoading = false,
                                    matrixError = synthesisUnsupported(failure)
                                        ?: "读取证据矩阵失败：${describeFailure(failure)}",
                                ),
                            )
                        }
                    }
                }
            }
            val graphOutcome = runCatching {
                withContext(Dispatchers.IO) { repository.synthesisGraph(projectId, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != synthesisToken) return@launch
            graphOutcome.onSuccess { graph ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            graph = graph,
                            graphLoading = false,
                            graphError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            graphLoading = false,
                            graphError = synthesisUnsupported(failure)
                                ?: "读取证据图谱失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 手动刷新证据矩阵、图谱与冲突提示。 */
    fun refreshSynthesis() {
        loadSynthesis()
    }

    /** 展开/收起图谱节点与连线详情。 */
    fun toggleSynthesisGraph() {
        updateState { it.copy(synthesis = it.synthesis.copy(graphExpanded = !it.synthesis.graphExpanded)) }
    }

    fun setRecomputeSection(raw: String) {
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    recomputeSectionDraft = raw.take(120),
                    recomputeError = null,
                    recomputeNotice = null,
                    recompute = null,
                ),
            )
        }
    }

    fun setRecomputeBlock(raw: String) {
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    recomputeBlockDraft = raw.take(9),
                    recomputeError = null,
                    recomputeNotice = null,
                    recompute = null,
                ),
            )
        }
    }

    /** 运行确定性重算：可选章节键与段落序号筛选；段落序号必须是非负整数。 */
    fun runRecompute() {
        val current = _state.value
        if (current.synthesis.recomputeLoading) return
        val projectId = boundProjectId.ifBlank { return }
        val (blockIndex, blockError) = SynthesisRules.parseBlockIndex(current.synthesis.recomputeBlockDraft)
        if (blockError != null) {
            updateState { it.copy(synthesis = it.synthesis.copy(recomputeError = blockError, recomputeNotice = null)) }
            return
        }
        val sectionKey = SynthesisRules.normalizeSectionFilter(current.synthesis.recomputeSectionDraft)
        if (sectionKey != null && sectionKey.length > 120) {
            updateState {
                it.copy(synthesis = it.synthesis.copy(recomputeError = "章节键不能超过 120 个字符", recomputeNotice = null))
            }
            return
        }
        val gen = generation
        val token = ++recomputeToken
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    recomputeLoading = true,
                    recomputeError = null,
                    recomputeNotice = null,
                    recompute = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.recomputeSynthesis(projectId, draftId, sectionKey, blockIndex)
                }
            }
            if (!isCurrent(gen, projectId) || token != recomputeToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            recompute = result,
                            recomputeLoading = false,
                            recomputeError = null,
                            recomputeNotice = "确定性重算完成：${SynthesisLabels.recomputeSummaryText(result.summary)}",
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            recomputeLoading = false,
                            recomputeError = synthesisUnsupported(failure)
                                ?: "确定性重算未完成：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun setMapLabel(raw: String) {
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapLabelDraft = raw.take(120),
                    mapError = null,
                    mapSaveError = null,
                ),
            )
        }
    }

    /** 生成研究地图预览（不落库）；label 为空时省略，由内核使用缺省名称。 */
    fun generateResearchMap() {
        val current = _state.value
        if (current.synthesis.mapLoading) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++mapToken
        val label = current.synthesis.mapLabelDraft.trim().ifEmpty { null }
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapLoading = true,
                    mapError = null,
                    mapNotice = null,
                    mapSaveError = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.generateResearchMap(projectId, label, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != mapToken) return@launch
            outcome.onSuccess { result ->
                val generated = result.map
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapPreview = generated,
                            mapLoading = false,
                            mapError = null,
                            mapNotice = "已生成研究地图预览：${generated.topics.size} 个主题 · ${generated.counts.papers} 篇文献",
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapLoading = false,
                            mapError = synthesisUnsupported(failure)
                                ?: "生成研究地图失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 保存一份研究地图快照到本机内核；成功后刷新快照列表。 */
    fun saveResearchMap() {
        val current = _state.value
        if (current.synthesis.mapSaving) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val label = current.synthesis.mapLabelDraft.trim().ifEmpty { null }
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapSaving = true,
                    mapSaveError = null,
                    mapNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.saveResearchMap(projectId, label, draftId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                val meta = result.snapshot
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapSaving = false,
                            mapSaveError = null,
                            mapNotice = "已保存快照 #${meta.id.take(8)}（修订 r${meta.revision}）",
                            mapsLoaded = false,
                        ),
                    )
                }
                loadResearchMaps(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapSaving = false,
                            mapSaveError = synthesisUnsupported(failure)
                                ?: "保存研究地图快照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 读取研究地图快照列表（newest first）；已加载时按 force 决定是否重读。 */
    fun loadResearchMaps(force: Boolean = false) {
        val state = _state.value
        if (state.synthesis.mapsLoaded && !force && !state.synthesis.mapsLoading) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++mapsListToken
        updateState { it.copy(synthesis = it.synthesis.copy(mapsLoading = true, mapsError = null)) }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.listResearchMaps(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != mapsListToken) return@launch
            outcome.onSuccess { result ->
                val ids = result.snapshots.map { it.id }.toSet()
                updateState {
                    val synthesis = it.synthesis
                    it.copy(
                        synthesis = synthesis.copy(
                            maps = result.snapshots,
                            mapsLoading = false,
                            mapsLoaded = true,
                            mapsError = null,
                            mapDiffFrom = synthesis.mapDiffFrom?.takeIf { id -> id in ids },
                            mapDiffTo = synthesis.mapDiffTo?.takeIf { id -> id in ids },
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapsLoading = false,
                            mapsError = synthesisUnsupported(failure)
                                ?: "读取研究地图快照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 打开快照详情对话框并读取完整 payload。 */
    fun openResearchMapDetail(id: String) {
        if (id.isBlank()) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val token = ++mapDetailToken
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDetailId = id,
                    mapDetail = null,
                    mapDetailLoading = true,
                    mapDetailError = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.getResearchMap(projectId, id) }
            }
            if (!isCurrent(gen, projectId) || token != mapDetailToken) return@launch
            outcome.onSuccess { result ->
                val snapshot = result.snapshot
                updateState {
                    if (it.synthesis.mapDetailId != id) {
                        it
                    } else {
                        it.copy(
                            synthesis = it.synthesis.copy(
                                mapDetail = snapshot,
                                mapDetailLoading = false,
                                mapDetailError = null,
                            ),
                        )
                    }
                }
            }.onFailure { failure ->
                updateState {
                    if (it.synthesis.mapDetailId != id) {
                        it
                    } else {
                        it.copy(
                            synthesis = it.synthesis.copy(
                                mapDetailLoading = false,
                                mapDetailError = synthesisUnsupported(failure)
                                    ?: "读取研究地图快照失败：${describeFailure(failure)}",
                            ),
                        )
                    }
                }
            }
        }
    }

    fun closeResearchMapDetail() {
        mapDetailToken += 1
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDetailId = null,
                    mapDetail = null,
                    mapDetailLoading = false,
                    mapDetailError = null,
                ),
            )
        }
    }

    /** 删除本机研究地图快照；若该快照正被查看/选作差异起点终点，一并清理。 */
    fun deleteResearchMap(id: String) {
        val state = _state.value
        if (id.isBlank() || state.synthesis.mapDeletingId != null) return
        val projectId = boundProjectId.ifBlank { return }
        val gen = generation
        val meta = state.synthesis.maps.firstOrNull { it.id == id }
        val label = meta?.label?.ifBlank { null } ?: "快照"
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDeletingId = id,
                    mapNotice = null,
                    mapsError = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteResearchMap(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                mapsListToken += 1
                closeDetailIf(id)
                updateState { stateNow ->
                    val synthesis = stateNow.synthesis
                    stateNow.copy(
                        synthesis = synthesis.copy(
                            maps = synthesis.maps.filterNot { it.id == id },
                            mapDeletingId = null,
                            mapsLoaded = false,
                            mapNotice = "已删除研究地图快照「$label」",
                            mapDiffFrom = synthesis.mapDiffFrom?.takeIf { it != id },
                            mapDiffTo = synthesis.mapDiffTo?.takeIf { it != id },
                            mapDiff = if (synthesis.mapDiffFrom == id || synthesis.mapDiffTo == id) null else synthesis.mapDiff,
                            mapDiffError = null,
                            mapDiffNotice = null,
                        ),
                    )
                }
                loadResearchMaps(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapDeletingId = null,
                            mapsError = synthesisUnsupported(failure)
                                ?: "删除研究地图快照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    private fun closeDetailIf(id: String) {
        if (_state.value.synthesis.mapDetailId != id) return
        mapDetailToken += 1
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDetailId = null,
                    mapDetail = null,
                    mapDetailLoading = false,
                    mapDetailError = null,
                ),
            )
        }
    }

    fun selectMapDiffFrom(id: String?) {
        val normalized = id?.trim()?.ifEmpty { null }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDiffFrom = normalized,
                    mapDiff = null,
                    mapDiffError = null,
                    mapDiffNotice = null,
                ),
            )
        }
    }

    fun selectMapDiffTo(id: String?) {
        val normalized = id?.trim()?.ifEmpty { null }
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDiffTo = normalized,
                    mapDiff = null,
                    mapDiffError = null,
                    mapDiffNotice = null,
                ),
            )
        }
    }

    /** 比较所选两份快照；缺少任一端时给出明确错误。 */
    fun runResearchMapDiff() {
        val current = _state.value
        if (current.synthesis.mapDiffLoading) return
        val projectId = boundProjectId.ifBlank { return }
        val fromId = current.synthesis.mapDiffFrom
        val toId = current.synthesis.mapDiffTo
        val problem = SynthesisRules.validateDiffSelection(fromId, toId)
        if (problem != null) {
            updateState {
                it.copy(synthesis = it.synthesis.copy(mapDiffError = problem, mapDiffNotice = null, mapDiff = null))
            }
            return
        }
        val gen = generation
        val token = ++mapDiffToken
        updateState {
            it.copy(
                synthesis = it.synthesis.copy(
                    mapDiffLoading = true,
                    mapDiffError = null,
                    mapDiffNotice = null,
                    mapDiff = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.diffResearchMaps(projectId, fromId!!, toId!!) }
            }
            if (!isCurrent(gen, projectId) || token != mapDiffToken) return@launch
            outcome.onSuccess { diff ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapDiff = diff,
                            mapDiffLoading = false,
                            mapDiffError = null,
                            mapDiffNotice = if (diff.sameContent) "两份快照的研究地图内容一致" else "已计算快照差异",
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        synthesis = it.synthesis.copy(
                            mapDiffLoading = false,
                            mapDiffError = synthesisUnsupported(failure)
                                ?: "比较研究地图快照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 0.27 writing extras: diagnostics, diff preview/partial apply/revert, longform audit,
    //    bilingual comparison, reference lookup ──────────────────────────────────────────

    private fun applyDraftToState(
        draft: DraftDocument,
        notice: String,
    ): CompanionDocumentState {
        val envelope = DocumentEnvelope(
            id = draft.id,
            projectId = draft.projectId,
            title = draft.title,
            sections = draft.sections,
            latexSource = draft.latexSource,
            templateId = draft.templateId,
            createdAt = draft.createdAt,
            updatedAt = draft.updatedAt,
            revision = _state.value.document.revision + 1,
            headRevisionId = _state.value.document.headRevisionId,
            mode = _state.value.document.mode,
        )
        return CompanionDocumentRules
            .fromEnvelope(envelope, _state.value.document.selectedSectionKey)
            .copy(saveNotice = notice)
    }

    /** 进入成稿时按需加载写作扩展；同一文稿已加载过则不重复请求（新文档 id 时重新加载）。 */
    fun ensureWritingExtras() {
        val docId = _state.value.document.id
        if (docId.isBlank() || writingExtrasDocId == docId) return
        loadWritingExtras()
    }

    /** 进入成稿时加载写作扩展：诊断、长文审计/摘要、双语对照与建议差异摘要。 */
    fun loadWritingExtras() {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (current.document.id.isBlank()) {
            writingExtrasDocId = ""
            writingDiagnosticsToken += 1
            longformToken += 1
            bilingualToken += 1
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        diagnostics = null,
                        diagnosticsLoading = false,
                        diagnosticsError = null,
                        diagnosticsSectionKey = "",
                        longform = null,
                        longformLoading = false,
                        longformError = null,
                        longformDigests = emptyList(),
                        digestsLoading = false,
                        bilingual = null,
                        bilingualLoading = false,
                        bilingualError = null,
                        diffSummaries = emptyMap(),
                    ),
                )
            }
            return
        }
        writingExtrasDocId = current.document.id
        loadWritingDiagnostics()
        loadLongformAudit(force = true)
        loadBilingual()
        loadSuggestionDiffSummaries()
    }

    /** 刷新当前章节的段落级写法诊断（editor.diagnostics）。 */
    fun loadWritingDiagnostics() {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val draftId = current.document.id
        val sectionKey = current.document.selectedSection()?.key.orEmpty()
        if (draftId.isBlank() || sectionKey.isBlank()) {
            writingDiagnosticsToken += 1
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        diagnostics = null,
                        diagnosticsLoading = false,
                        diagnosticsError = null,
                        diagnosticsSectionKey = "",
                    ),
                )
            }
            return
        }
        val gen = generation
        val token = ++writingDiagnosticsToken
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diagnosticsLoading = true,
                    diagnosticsError = null,
                    diagnosticsNotice = null,
                    diagnosticsSectionKey = sectionKey,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.editorDiagnostics(projectId, draftId, sectionKey)
                }
            }
            if (!isCurrent(gen, projectId) || _state.value.document.id != draftId ||
                token != writingDiagnosticsToken
            ) {
                return@launch
            }
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            diagnostics = result,
                            diagnosticsLoading = false,
                            diagnosticsError = null,
                            diagnosticsSectionKey = sectionKey,
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = WritingLabels.diagnosticsUnsupportedMessage(failure)
                    ?: "读取写作诊断失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            diagnostics = null,
                            diagnosticsLoading = false,
                            diagnosticsError = message,
                            diagnosticsSectionKey = sectionKey,
                        ),
                    )
                }
            }
        }
    }

    /** Best-effort 并行读取 pending / accepted 建议的差异摘要；失败静默忽略。 */
    private fun loadSuggestionDiffSummaries() {
        val state = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val draftId = state.document.id
        if (draftId.isBlank()) return
        val ids = state.suggestions
            .filter { it.status == "pending" || it.status == "accepted" }
            .map { it.id }
            .filter { it.isNotBlank() && it !in state.writingExtras.diffSummaries }
        if (ids.isEmpty()) return
        val gen = generation
        val token = ++diffSummaryToken
        viewModelScope.launch {
            ids.forEach { id ->
                if (!isCurrent(gen, projectId) || _state.value.document.id != draftId ||
                    token != diffSummaryToken
                ) {
                    return@launch
                }
                val outcome = runCatching {
                    withContext(Dispatchers.IO) {
                        repository.previewEditorDiff(projectId, suggestionId = id)
                    }
                }
                if (!isCurrent(gen, projectId) || _state.value.document.id != draftId ||
                    token != diffSummaryToken
                ) {
                    return@launch
                }
                outcome.onSuccess { preview ->
                    val summary = SuggestionDiffSummary(
                        insertedChars = preview.stats.insertedChars,
                        deletedChars = preview.stats.deletedChars,
                        guardOk = preview.guard.ok,
                    )
                    updateState {
                        it.copy(
                            writingExtras = it.writingExtras.copy(
                                diffSummaries = it.writingExtras.diffSummaries + (id to summary),
                            ),
                        )
                    }
                }
                // 失败静默忽略：摘要只是可选的提示，不伪造。
            }
        }
    }

    /** 打开建议的差异预览对话框并默认选中全部改动片段。 */
    fun openSuggestionDiff(suggestion: EditorSuggestion) {
        val projectId = boundProjectId.ifBlank { return }
        if (suggestion.id.isBlank()) return
        val gen = generation
        val token = ++diffPreviewToken
        val title = WritingRules.suggestionDiffTitle(suggestion.sectionKey, suggestion.blockIndex)
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = SuggestionDiffUiState(
                        suggestionId = suggestion.id,
                        suggestionTitle = title,
                        loading = true,
                    ),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.previewEditorDiff(projectId, suggestionId = suggestion.id)
                }
            }
            if (!isCurrent(gen, projectId) || token != diffPreviewToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            diff = SuggestionDiffUiState(
                                suggestionId = suggestion.id,
                                suggestionTitle = title,
                                loading = false,
                                error = null,
                                result = result,
                                selectedHunks = WritingLabels.defaultSelectedHunks(result.hunks),
                            ),
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            diff = SuggestionDiffUiState(
                                suggestionId = suggestion.id,
                                suggestionTitle = title,
                                loading = false,
                                error = WritingLabels.unsupportedMessage(failure)
                                    ?: "读取差异预览失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun toggleSuggestionHunk(index: Int) {
        val diff = _state.value.writingExtras.diff ?: return
        val result = diff.result ?: return
        val hunk = result.hunks.firstOrNull { it.index == index } ?: return
        if (!WritingLabels.isChangedHunk(hunk)) return
        val next = if (index in diff.selectedHunks) diff.selectedHunks - index else diff.selectedHunks + index
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = diff.copy(selectedHunks = next, applyError = null),
                ),
            )
        }
    }

    fun selectAllSuggestionHunks() {
        val diff = _state.value.writingExtras.diff ?: return
        val result = diff.result ?: return
        val all = WritingLabels.defaultSelectedHunks(result.hunks)
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = diff.copy(selectedHunks = all, applyError = null),
                ),
            )
        }
    }

    fun selectInsertedSuggestionHunks() {
        val diff = _state.value.writingExtras.diff ?: return
        val result = diff.result ?: return
        val inserted = WritingLabels.insertedHunkIndices(result.hunks)
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = diff.copy(selectedHunks = inserted, applyError = null),
                ),
            )
        }
    }

    fun clearSuggestionHunks() {
        val diff = _state.value.writingExtras.diff ?: return
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = diff.copy(selectedHunks = emptySet(), applyError = null),
                ),
            )
        }
    }

    fun closeSuggestionDiff() {
        diffPreviewToken += 1
        updateState { it.copy(writingExtras = it.writingExtras.copy(diff = null)) }
    }

    /** 部分采纳：仅应用用户选中的改动片段，保留其下的其余片段。 */
    fun applySuggestionPartial() {
        val current = _state.value
        val diff = current.writingExtras.diff ?: return
        if (diff.applying) return
        val projectId = boundProjectId
        val draftId = current.document.id.ifBlank { null }
        if (projectId.isBlank() || diff.suggestionId.isBlank()) return
        if (current.document.dirty || current.document.saving) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        diff = diff.copy(applyError = "请先保存当前修改，再部分采纳建议。"),
                    ),
                )
            }
            return
        }
        val selected = WritingRules.selectedChangedIndices(diff.result, diff.selectedHunks)
        val gateError = WritingRules.applyGateError(diff.result, selected)
        if (gateError != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        diff = diff.copy(applyError = gateError),
                    ),
                )
            }
            return
        }
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    diff = diff.copy(applying = true, applyError = null, applyNotice = null),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.applyEditorPartial(
                        projectId = projectId,
                        suggestionId = diff.suggestionId,
                        selectedHunks = selected,
                        draftId = draftId,
                        label = "Android 部分采纳",
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                val currentDiff = _state.value.writingExtras.diff
                if (!result.applied) {
                    val status = result.suggestion.status
                    updateState { state ->
                        state.copy(
                            writingExtras = state.writingExtras.copy(
                                diff = currentDiff?.copy(
                                    applying = false,
                                    applyError = if (status == "stale") {
                                        "段落在此之后已被修改，该建议已标记为 stale，未改动正文。"
                                    } else {
                                        "该建议未应用（状态 ${status.ifBlank { "未知" }}）"
                                    },
                                ),
                                diffSummaries = state.writingExtras.diffSummaries - diff.suggestionId,
                            ),
                            suggestions = state.suggestions.map { old ->
                                if (old.id == result.suggestion.id) result.suggestion else old
                            },
                            suggestionsNotice = if (status == "stale") {
                                "段落已变化，该建议已标记为 stale，未改动正文"
                            } else {
                                "该建议未应用（状态 ${status.ifBlank { "未知" }}）"
                            },
                            suggestionBusyId = null,
                        )
                    }
                    loadSuggestions()
                    return@launch
                }
                val updatedDraft = result.draft
                val notice = "已部分采纳：应用 ${result.appliedHunks.size} 处，跳过 ${result.skippedHunks.size} 处"
                updateState { state ->
                    val merged = if (updatedDraft != null) {
                        applyDraftToState(
                            updatedDraft,
                            "$notice · 已记录修订 ${state.document.revision + 1}",
                        )
                    } else {
                        state.document.copy(saveNotice = notice)
                    }
                    state.copy(
                        document = merged,
                        writingExtras = state.writingExtras.copy(
                            diff = null,
                            diffSummaries = state.writingExtras.diffSummaries - diff.suggestionId,
                        ),
                        suggestionsNotice = notice,
                        suggestionBusyId = null,
                    )
                }
                diffPreviewToken += 1
                if (updatedDraft == null) {
                    loadDocument()
                } else {
                    loadRevisions()
                    loadSuggestions()
                    loadWritingDiagnostics()
                    loadBilingual()
                }
            }.onFailure { failure ->
                val message = if ((failure as? CoreException)?.code == "conflict") {
                    WritingRules.CONFLICT_APPLY_MESSAGE
                } else {
                    WritingLabels.unsupportedMessage(failure)
                        ?: "部分采纳失败：${describeFailure(failure)}"
                }
                updateState { state ->
                    val currentDiff = state.writingExtras.diff ?: diff
                    state.copy(
                        writingExtras = state.writingExtras.copy(
                            diff = currentDiff.copy(applying = false, applyError = message),
                        ),
                    )
                }
            }
        }
    }

    /** 撤回已采纳建议：恢复原段落并追加恢复修订；版本冲突时如实提示。 */
    fun revertSuggestion(suggestion: EditorSuggestion) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val doc = current.document
        if (suggestion.id.isBlank() || doc.id.isBlank() || current.writingExtras.revertBusyId != null) return
        if (suggestion.status != "accepted") return
        if (doc.dirty || doc.saving) {
            updateState {
                it.copy(
                    suggestionsNotice = "请先保存当前修改，再撤回已采纳建议。",
                    suggestionsError = null,
                )
            }
            return
        }
        val gen = generation
        val draftId = suggestion.draftId.takeIf { it.isNotBlank() } ?: doc.id
        val baseRevision = doc.revision
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(revertBusyId = suggestion.id),
                suggestionsError = null,
                suggestionsNotice = null,
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.revertEditorSuggestion(
                        projectId = projectId,
                        suggestionId = suggestion.id,
                        draftId = draftId,
                        baseRevision = baseRevision,
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                if (!result.reverted) {
                    val reason = result.reason.trim().ifEmpty { "未撤回" }
                    updateState { state ->
                        state.copy(
                            writingExtras = state.writingExtras.copy(revertBusyId = null),
                            suggestions = state.suggestions.map { old ->
                                if (old.id == result.suggestion.id) result.suggestion else old
                            },
                            suggestionsError = "无法撤回：$reason。请手工核对或从修订历史恢复。",
                        )
                    }
                    loadSuggestions()
                    loadDocument()
                    return@launch
                }
                val updatedDraft = result.draft
                val notice = "已撤回已采纳建议，恢复原段落并追加恢复修订。"
                updateState { state ->
                    val merged = if (updatedDraft != null) {
                        applyDraftToState(
                            updatedDraft,
                            "已撤回建议 · 已记录修订 ${state.document.revision + 1}",
                        )
                    } else {
                        state.document.copy(saveNotice = notice)
                    }
                    state.copy(
                        document = merged,
                        writingExtras = state.writingExtras.copy(
                            revertBusyId = null,
                            diffSummaries = state.writingExtras.diffSummaries - suggestion.id,
                        ),
                        suggestions = state.suggestions.map { old ->
                            if (old.id == result.suggestion.id) result.suggestion else old
                        },
                        suggestionsNotice = notice,
                        suggestionsError = null,
                    )
                }
                if (updatedDraft == null) {
                    loadDocument()
                } else {
                    loadRevisions()
                    loadSuggestions()
                    loadWritingDiagnostics()
                    loadBilingual()
                }
            }.onFailure { failure ->
                val conflict = (failure as? CoreException)?.code == "conflict"
                updateState { state ->
                    state.copy(
                        writingExtras = state.writingExtras.copy(revertBusyId = null),
                        suggestionsError = if (conflict) {
                            WritingRules.CONFLICT_REVERT_MESSAGE
                        } else {
                            WritingLabels.unsupportedMessage(failure)
                                ?: "撤回建议失败：${describeFailure(failure)}"
                        },
                    )
                }
                if (conflict) {
                    loadSuggestions()
                    loadDocument()
                }
            }
        }
    }

    // ── 长文蓝图与章节审计 ──────────────────────────────────────────────────────

    /** 读取 longform.audit 与 longform.digests；force=false 时已有结果不重复请求。 */
    fun loadLongformAudit(force: Boolean = false) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (!force && (current.writingExtras.longformLoading || current.writingExtras.longform != null)) return
        val gen = generation
        val token = ++longformToken
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    longformLoading = true,
                    longformError = null,
                    digestsLoading = true,
                ),
            )
        }
        viewModelScope.launch {
            val auditOutcome = runCatching {
                withContext(Dispatchers.IO) { repository.longformAudit(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != longformToken) return@launch
            auditOutcome.onSuccess { audit ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            longform = audit,
                            longformLoading = false,
                            longformError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            longformLoading = false,
                            longformError = WritingLabels.unsupportedMessage(failure)
                                ?: "读取长文蓝图审计失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
            val digestsOutcome = runCatching {
                withContext(Dispatchers.IO) { repository.longformDigests(projectId) }
            }
            if (!isCurrent(gen, projectId) || token != longformToken) return@launch
            digestsOutcome.onSuccess { result ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            longformDigests = result.digests,
                            digestsLoading = false,
                        ),
                    )
                }
            }.onFailure {
                updateState {
                    it.copy(writingExtras = it.writingExtras.copy(digestsLoading = false))
                }
            }
        }
    }

    /** 按当前文稿生成/重建长文蓝图（longform.build）。 */
    fun buildLongformBlueprint() {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (current.writingExtras.longformBuilding) return
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        if (draftId == null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        longformError = "请先保存文稿以生成长文蓝图。",
                        longformNotice = null,
                    ),
                )
            }
            return
        }
        if (current.document.dirty || current.document.saving) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        longformError = "请先保存当前修改，再生成或重建长文蓝图。",
                        longformNotice = null,
                    ),
                )
            }
            return
        }
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    longformBuilding = true,
                    longformError = null,
                    longformNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.longformBuild(projectId, draftId = draftId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                val chapters = result.blueprint?.chapters?.size ?: 0
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            longformBuilding = false,
                            longformError = null,
                            longformNotice = "已按当前文稿生成/重建长文蓝图：$chapters 章",
                        ),
                    )
                }
                loadLongformAudit(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            longformBuilding = false,
                            longformError = WritingLabels.unsupportedMessage(failure)
                                ?: "生成/重建长文蓝图失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    /** 更新章节状态（planned / drafting / done），随后重新读取审计。 */
    fun updateChapterStatus(chapterId: String, status: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (chapterId.isBlank() || status !in listOf("planned", "drafting", "done")) return
        if (current.writingExtras.chapterBusyId != null) return
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    chapterBusyId = chapterId,
                    longformError = null,
                    longformNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.longformChapter(projectId, chapterId, status = status)
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            chapterBusyId = null,
                            longformNotice = "已更新章节状态为「${longformStatusLabel(status)}」",
                        ),
                    )
                }
                loadLongformAudit(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            chapterBusyId = null,
                            longformError = WritingLabels.unsupportedMessage(failure)
                                ?: "更新章节状态失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun openDigestEditor(chapterId: String, chapterTitle: String) {
        if (chapterId.isBlank()) return
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    digestEditor = DigestEditorState(
                        chapterId = chapterId,
                        chapterTitle = chapterTitle,
                    ),
                ),
            )
        }
    }

    fun updateDigestEditor(transform: (DigestEditorState) -> DigestEditorState) {
        updateState { state ->
            val editor = state.writingExtras.digestEditor ?: return@updateState state
            state.copy(
                writingExtras = state.writingExtras.copy(
                    digestEditor = transform(editor).copy(error = null),
                ),
            )
        }
    }

    fun closeDigestEditor() {
        updateState {
            it.copy(writingExtras = it.writingExtras.copy(digestEditor = null))
        }
    }

    /** 保存章节摘要检查点（longform.digest）；校验摘要非空且 ≤2000 字，计数须为非负整数。 */
    fun saveDigestEditor() {
        val current = _state.value
        val editor = current.writingExtras.digestEditor ?: return
        if (editor.saving) return
        val projectId = boundProjectId.ifBlank { return }
        val summary = editor.summary.trim()
        val summaryError = WritingRules.validateDigestSummary(editor.summary)
        if (summaryError != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        digestEditor = editor.copy(error = summaryError),
                    ),
                )
            }
            return
        }
        val (citations, citationsError) = WritingRules.parseOptionalCount(editor.citationsDraft)
        val (words, wordsError) = WritingRules.parseOptionalCount(editor.wordsDraft)
        val parseError = citationsError ?: wordsError
        if (parseError != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        digestEditor = editor.copy(error = parseError),
                    ),
                )
            }
            return
        }
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    digestEditor = editor.copy(saving = true, error = null),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.longformDigest(
                        projectId = projectId,
                        chapterId = editor.chapterId,
                        summary = summary,
                        citations = citations,
                        words = words,
                        markDone = editor.markDone,
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            digestEditor = null,
                            longformNotice = "已记录摘要检查点",
                            longformError = null,
                        ),
                    )
                }
                loadLongformAudit(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            digestEditor = editor.copy(
                                saving = false,
                                error = WritingLabels.unsupportedMessage(failure)
                                    ?: "记录摘要检查点失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    // ── 双语写作与术语对照 ──────────────────────────────────────────────────────

    fun setBilingualLang(value: String) {
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    bilingualLangDraft = value.take(24),
                    bilingualError = null,
                    bilingualNotice = null,
                ),
            )
        }
    }

    /** 读取双语对照（bilingual.compare）；lang 留空时由内核使用默认语言。 */
    fun loadBilingual() {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        if (draftId == null) {
            bilingualToken += 1
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        bilingual = null,
                        bilingualLoading = false,
                        bilingualError = null,
                        bilingualEditor = null,
                    ),
                )
            }
            return
        }
        val langError = WritingRules.validateLang(current.writingExtras.bilingualLangDraft)
        if (langError != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        bilingualError = langError,
                        bilingualNotice = null,
                    ),
                )
            }
            return
        }
        val lang = WritingRules.normalizeLang(current.writingExtras.bilingualLangDraft)
        val gen = generation
        val token = ++bilingualToken
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    bilingualLoading = true,
                    bilingualError = null,
                    bilingualNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.compareBilingual(projectId, draftId, lang) }
            }
            if (!isCurrent(gen, projectId) || _state.value.document.id != draftId ||
                token != bilingualToken
            ) {
                return@launch
            }
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingual = result,
                            bilingualLoading = false,
                            bilingualError = null,
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingualLoading = false,
                            bilingualError = WritingLabels.unsupportedMessage(failure)
                                ?: "读取双语对照失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    fun openBilingualEditor(comparison: BilingualComparison) {
        if (comparison.sectionKey.isBlank()) return
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    bilingualEditor = BilingualEditorState(
                        sectionKey = comparison.sectionKey,
                        sectionTitle = comparison.sectionTitle,
                        blockIndex = comparison.blockIndex,
                        lang = comparison.lang.ifBlank { it.writingExtras.bilingualLangDraft.trim() },
                        sourceText = comparison.sourceText,
                        draftText = comparison.translatedText,
                        existingPairId = comparison.id.takeIf { id -> id.isNotBlank() },
                    ),
                ),
            )
        }
    }

    fun updateBilingualDraft(text: String) {
        updateState { state ->
            val editor = state.writingExtras.bilingualEditor ?: return@updateState state
            state.copy(
                writingExtras = state.writingExtras.copy(
                    bilingualEditor = editor.copy(
                        draftText = text.take(WritingRules.TRANSLATION_MAX_CHARS),
                        error = null,
                    ),
                ),
            )
        }
    }

    fun closeBilingualEditor() {
        updateState {
            it.copy(writingExtras = it.writingExtras.copy(bilingualEditor = null))
        }
    }

    /** 保存当前编辑的译文（bilingual.save）；成功后关闭编辑器并刷新对照。 */
    fun saveBilingualEditor() {
        val current = _state.value
        val editor = current.writingExtras.bilingualEditor ?: return
        if (editor.saving) return
        val projectId = boundProjectId.ifBlank { return }
        val validation = WritingRules.validateTranslation(editor.draftText)
        if (validation != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        bilingualEditor = editor.copy(error = validation),
                    ),
                )
            }
            return
        }
        val lang = editor.lang.trim().ifEmpty { current.writingExtras.bilingualLangDraft.trim().ifEmpty { "en" } }
        val draftId = current.document.id.takeIf { it.isNotBlank() }
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    bilingualEditor = editor.copy(saving = true, error = null),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveBilingualPair(
                        projectId = projectId,
                        draftId = draftId,
                        sectionKey = editor.sectionKey,
                        blockIndex = editor.blockIndex,
                        lang = lang,
                        text = editor.draftText.trim(),
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingualEditor = null,
                            bilingualNotice = "已保存译文",
                            bilingualError = null,
                        ),
                    )
                }
                loadBilingual()
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingualEditor = editor.copy(
                                saving = false,
                                error = WritingLabels.unsupportedMessage(failure)
                                    ?: "保存译文失败：${describeFailure(failure)}",
                            ),
                        ),
                    )
                }
            }
        }
    }

    /** 删除一段已保存译文（bilingual.delete），随后刷新对照。 */
    fun deleteBilingualPair(id: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (id.isBlank() || current.writingExtras.bilingualDeletingId != null) return
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    bilingualDeletingId = id,
                    bilingualError = null,
                    bilingualNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteBilingualPair(projectId, id) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingualDeletingId = null,
                            bilingualNotice = "已删除译文",
                        ),
                    )
                }
                loadBilingual()
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            bilingualDeletingId = null,
                            bilingualError = WritingLabels.unsupportedMessage(failure)
                                ?: "删除译文失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 参考文献线索核查（联网；UI 侧先弹出确认对话框） ─────────────────────────

    fun setReferenceQueryDraft(value: String) {
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    referenceQueryDraft = value.take(WritingRules.REFERENCE_QUERY_MAX_CHARS),
                    referenceError = null,
                    referenceNotice = null,
                ),
            )
        }
    }

    /** 调用 reference.check 联网核查参考文献线索；仅在用户确认后由 UI 触发。 */
    fun runReferenceCheck() {
        val current = _state.value
        if (current.writingExtras.referenceBusy) return
        val projectId = boundProjectId.ifBlank { return }
        val query = current.writingExtras.referenceQueryDraft.trim()
        val validation = WritingRules.validateReferenceQuery(query)
        if (validation != null) {
            updateState {
                it.copy(
                    writingExtras = it.writingExtras.copy(
                        referenceError = validation,
                        referenceNotice = null,
                    ),
                )
            }
            return
        }
        val gen = generation
        updateState {
            it.copy(
                writingExtras = it.writingExtras.copy(
                    referenceBusy = true,
                    referenceError = null,
                    referenceNotice = null,
                    reference = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.checkReference(projectId = projectId, query = query)
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            reference = result,
                            referenceBusy = false,
                            referenceError = null,
                            referenceNotice = WritingLabels.referenceCandidatesSummary(result.candidates.size),
                        ),
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        writingExtras = it.writingExtras.copy(
                            referenceBusy = false,
                            referenceError = WritingLabels.unsupportedMessage(failure)
                                ?: "核查线索失败：${describeFailure(failure)}",
                        ),
                    )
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
                // 0.28：复核结果更新后，若尚未加载则懒加载报告历史与完整性报告（旧内核如实提示）。
                val audit = _state.value.audit
                if (!audit.savedReportsLoaded && !audit.savedReportsLoading) loadReviewReports()
                if (audit.integrity == null && !audit.integrityLoading) loadIntegrityReport()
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
                loadIntegrityReport()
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

    // ── 0.28 复核审计：报告导出与历史、统计重算、完整性、配色与图表溯源、PDF 预检 ────────

    /** 进入复核时的审计侧载入：完整性报告、已保存报告与图表列表（各自 best-effort）。 */
    fun loadReviewAudit() {
        if (boundProjectId.isBlank()) return
        loadIntegrityReport()
        loadReviewReports(force = true)
        loadFigures(force = true)
        // 统计重算按需点击；此处仅清空旧提示，避免进入页面就产生大量请求。
        updateState {
            it.copy(
                audit = it.audit.copy(
                    reportExportError = null,
                    reportExportNotice = null,
                    statError = null,
                    statNotice = null,
                    colorCheckError = null,
                    colorNotice = null,
                    preflightError = null,
                    preflightNotice = null,
                ),
            )
        }
    }

    private fun auditDraftId(): String? {
        val current = _state.value
        return ReviewAuditRules.draftIdForAudit(current.review?.draftId, current.document.id)
    }

    // ── 复核报告导出与历史 ───────────────────────────────────────────────────────

    fun setReviewReportLabel(value: String) {
        updateState {
            it.copy(audit = it.audit.copy(reviewReportLabelDraft = value.take(120)))
        }
    }

    /** 导出（并默认保存）一份复核报告；format 仅允许 json / html / markdown。 */
    fun exportReviewReport(format: String, save: Boolean = true) {
        val current = _state.value
        val audit = current.audit
        val normalized = format.trim().lowercase()
        val projectId = boundProjectId.ifBlank { return }
        if (audit.reportExporting) return
        if (!AuditParsing.isReportFormat(normalized)) {
            updateState {
                it.copy(
                    audit = it.audit.copy(
                        reportExportError = "不支持的导出格式：只能是 JSON、HTML 或 Markdown。",
                        reportExportNotice = null,
                    ),
                )
            }
            return
        }
        val review = current.review
        val draftId = auditDraftId()
        val gen = generation
        val token = ++reportExportToken
        val label = audit.reviewReportLabelDraft.trim().ifEmpty { null }
        updateState {
            it.copy(
                audit = it.audit.copy(
                    reportExporting = true,
                    reportExportError = null,
                    reportExportNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.createReviewReport(
                        projectId = projectId,
                        draftId = draftId,
                        format = normalized,
                        label = label,
                        save = save,
                    )
                }
            }
            if (!isCurrent(gen, projectId) || token != reportExportToken) return@launch
            outcome.onSuccess { result ->
                val meta = result.report
                val notice = if (save && meta.id.isNotBlank()) {
                    AuditLabels.reportSavedNotice(meta)
                } else {
                    "已生成 ${AuditLabels.reportFormatLabel(normalized)} 复核报告（未保存历史）"
                }
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            reportExporting = false,
                            reportExportError = null,
                            reportExportNotice = notice,
                            reportExportDialog = ReviewReportDialogState(
                                title = AuditLabels.reportDialogTitle(normalized),
                                meta = meta,
                                content = result.content,
                                format = normalized,
                                saved = save && meta.id.isNotBlank(),
                                copyLabel = AuditLabels.reportCopyLabel(normalized),
                            ),
                        ),
                    )
                }
                if (save) loadReviewReports(force = true)
            }.onFailure { failure ->
                val message = AuditLabels.reportUnsupportedMessage(failure)
                    ?: "导出复核报告失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            reportExporting = false,
                            reportExportNotice = null,
                            reportExportError = message,
                        ),
                    )
                }
            }
        }
    }

    fun closeReportDialog() {
        updateState { it.copy(audit = it.audit.copy(reportExportDialog = null)) }
    }

    /** 列出已保存的复核报告（newest first）；[force] 为 false 且已加载过时跳过。 */
    fun loadReviewReports(force: Boolean = false) {
        val projectId = boundProjectId.ifBlank { return }
        val current = _state.value.audit
        if (!force && current.savedReportsLoaded && !current.savedReportsLoading) return
        if (current.savedReportsLoading && !force) return
        val gen = generation
        val token = ++savedReportsToken
        updateState {
            it.copy(audit = it.audit.copy(savedReportsLoading = true, savedReportsError = null))
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.listReviewReports(projectId, AuditParams.DEFAULT_REPORTS_LIMIT)
                }
            }
            if (!isCurrent(gen, projectId) || token != savedReportsToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            savedReports = result.reports,
                            savedReportsLoading = false,
                            savedReportsError = null,
                            savedReportsLoaded = true,
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.reportUnsupportedMessage(failure)
                    ?: "读取复核报告历史失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            savedReportsLoading = false,
                            savedReportsError = message,
                            savedReportsLoaded = true,
                        ),
                    )
                }
            }
        }
    }

    /** 打开一份历史报告：读取快照并把 payload 美化展示。 */
    fun openSavedReviewReport(id: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val targetId = id.trim()
        if (targetId.isEmpty()) return
        val meta = current.audit.savedReports.firstOrNull { it.id == targetId }
        val gen = generation
        val token = ++reportViewerToken
        updateState {
            it.copy(
                audit = it.audit.copy(
                    reportViewer = ReportViewerState(id = targetId, meta = meta, loading = true),
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.getReviewReport(projectId, targetId)
                }
            }
            if (!isCurrent(gen, projectId) || token != reportViewerToken) return@launch
            outcome.onSuccess { result ->
                val snapshot = result.report
                val pretty = AuditLabels.prettyJson(snapshot.payload)
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            reportViewer = ReportViewerState(
                                id = snapshot.id.ifBlank { targetId },
                                meta = snapshot.toMeta(),
                                payloadPretty = pretty,
                                loading = false,
                                error = null,
                            ),
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.reportUnsupportedMessage(failure)
                    ?: "读取历史报告失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            reportViewer = ReportViewerState(
                                id = targetId,
                                meta = meta,
                                loading = false,
                                error = message,
                            ),
                        ),
                    )
                }
            }
        }
    }

    fun closeReportViewer() {
        reportViewerToken += 1
        updateState { it.copy(audit = it.audit.copy(reportViewer = null)) }
    }

    /** 删除一份已保存复核报告；确认对话框由界面负责。 */
    fun deleteReviewReport(id: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val targetId = id.trim()
        if (targetId.isEmpty() || current.audit.reportDeletingId != null) return
        val gen = generation
        updateState {
            it.copy(
                audit = it.audit.copy(
                    reportDeletingId = targetId,
                    reportExportError = null,
                    reportExportNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteReviewReport(projectId, targetId) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess {
                updateState { state ->
                    state.copy(
                        audit = state.audit.copy(
                            reportDeletingId = null,
                            reportExportNotice = "已删除复核报告 #$targetId",
                            savedReports = state.audit.savedReports.filterNot { it.id == targetId },
                            reportViewer = state.audit.reportViewer?.takeIf { it.id != targetId },
                        ),
                    )
                }
                loadReviewReports(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            reportDeletingId = null,
                            reportExportError = "删除复核报告失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── 统计一致性重算（statcheck.run） ──────────────────────────────────────────

    fun setStatcheckSection(value: String) {
        updateState {
            it.copy(audit = it.audit.copy(statSectionDraft = value.take(120), statError = null, statNotice = null))
        }
    }

    fun setStatcheckBlock(value: String) {
        updateState {
            it.copy(audit = it.audit.copy(statBlockDraft = value.take(12), statError = null, statNotice = null))
        }
    }

    /** 运行本地统计一致性重算；选项均为空表示全稿。 */
    fun runReviewStatcheck() {
        val current = _state.value
        val audit = current.audit
        val projectId = boundProjectId.ifBlank { return }
        if (audit.statLoading) return
        val (blockIndex, blockError) = AuditParsing.parseBlockIndex(audit.statBlockDraft)
        if (blockError != null) {
            updateState {
                it.copy(audit = it.audit.copy(statError = blockError, statNotice = null))
            }
            return
        }
        val sectionKey = audit.statSectionDraft.trim().ifEmpty { null }
        val draftId = auditDraftId()
        val gen = generation
        val token = ++statcheckToken
        updateState {
            it.copy(audit = it.audit.copy(statLoading = true, statError = null, statNotice = null))
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.runStatcheck(projectId, draftId, sectionKey, blockIndex)
                }
            }
            if (!isCurrent(gen, projectId) || token != statcheckToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            statResult = result,
                            statLoading = false,
                            statError = null,
                            statNotice = AuditLabels.statSummaryText(result),
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.unsupportedMessage(failure)
                    ?: "统计重算失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            statLoading = false,
                            statNotice = null,
                            statError = message,
                        ),
                    )
                }
            }
        }
    }

    // ── 完整性报告（integrity.report） ───────────────────────────────────────────

    /** 读取完整性报告；旧内核返回 unknown_method 时如实提示。 */
    fun loadIntegrityReport() {
        val projectId = boundProjectId.ifBlank { return }
        val draftId = auditDraftId()
        val gen = generation
        val token = ++integrityToken
        updateState {
            it.copy(audit = it.audit.copy(integrityLoading = true, integrityError = null, integrityNotice = null))
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.integrityReport(projectId, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != integrityToken) return@launch
            outcome.onSuccess { report ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            integrity = report,
                            integrityLoading = false,
                            integrityError = null,
                            integrityNotice = AuditLabels.integrityBannerText(report),
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.unsupportedMessage(failure)
                    ?: "读取完整性报告失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            integrity = null,
                            integrityLoading = false,
                            integrityError = message,
                            integrityNotice = null,
                        ),
                    )
                }
            }
        }
    }

    // ── 配色无障碍检查（figure.colorCheck） ──────────────────────────────────────

    fun setColorDraft(value: String) {
        updateState {
            it.copy(audit = it.audit.copy(colorDraft = value.take(600), colorCheckError = null, colorNotice = null))
        }
    }

    fun setColorBackgroundDraft(value: String) {
        updateState {
            it.copy(
                audit = it.audit.copy(
                    colorBackgroundDraft = value.take(32),
                    colorCheckError = null,
                    colorNotice = null,
                ),
            )
        }
    }

    /** 运行配色检查：逗号/中文逗号/分号分隔的颜色列表；背景可选。 */
    fun runColorCheck() {
        val current = _state.value
        val audit = current.audit
        val projectId = boundProjectId.ifBlank { return }
        if (audit.colorCheckLoading) return
        val colors = AuditParsing.parseColorTokens(audit.colorDraft)
        if (colors.isEmpty()) {
            updateState {
                it.copy(
                    audit = it.audit.copy(
                        colorCheckError = ReviewAuditRules.COLOR_EMPTY_ERROR,
                        colorCheck = null,
                        colorNotice = null,
                    ),
                )
            }
            return
        }
        val background = audit.colorBackgroundDraft.trim().ifEmpty { null }
        val gen = generation
        val token = ++colorCheckToken
        updateState {
            it.copy(
                audit = it.audit.copy(
                    colorCheckLoading = true,
                    colorCheckError = null,
                    colorNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.checkFigureColors(colors, background) }
            }
            if (!isCurrent(gen, projectId) || token != colorCheckToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            colorCheck = result,
                            colorCheckLoading = false,
                            colorCheckError = null,
                            colorNotice = AuditLabels.colorSummaryText(result.summary),
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.unsupportedMessage(failure)
                    ?: "配色检查失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            colorCheckLoading = false,
                            colorCheck = null,
                            colorNotice = null,
                            colorCheckError = message,
                        ),
                    )
                }
            }
        }
    }

    // ── 图表溯源（figure.list / save / delete） ──────────────────────────────────

    fun loadFigures(force: Boolean = false) {
        val projectId = boundProjectId.ifBlank { return }
        val current = _state.value.audit
        if (!force && current.figuresLoaded && !current.figuresLoading) return
        if (current.figuresLoading && !force) return
        val draftId = auditDraftId()
        val gen = generation
        val token = ++figuresToken
        updateState {
            it.copy(audit = it.audit.copy(figuresLoading = true, figuresError = null))
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.listFigures(projectId, draftId) }
            }
            if (!isCurrent(gen, projectId) || token != figuresToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            figures = result.figures,
                            figuresLoading = false,
                            figuresError = null,
                            figuresLoaded = true,
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = AuditLabels.unsupportedMessage(failure)
                    ?: "读取图表溯源失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            figuresLoading = false,
                            figuresError = message,
                            figuresLoaded = true,
                        ),
                    )
                }
            }
        }
    }

    fun setFigureKeyDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureKeyDraft = value.take(80), figureSaveError = null)) }
    }

    fun setFigureTitleDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureTitleDraft = value.take(200), figureSaveError = null)) }
    }

    fun setFigureKindDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureKindDraft = value.take(20), figureSaveError = null)) }
    }

    fun setFigureSourceDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureSourceDraft = value.take(2000), figureSaveError = null)) }
    }

    fun setFigureEvidenceDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureEvidenceDraft = value.take(600), figureSaveError = null)) }
    }

    fun setFigureMaterialDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureMaterialDraft = value.take(120), figureSaveError = null)) }
    }

    fun setFigureColorsDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureColorsDraft = value.take(600), figureSaveError = null)) }
    }

    fun setFigureNotesDraft(value: String) {
        updateState { it.copy(audit = it.audit.copy(figureNotesDraft = value.take(1000), figureSaveError = null)) }
    }

    /** 保存/更新图表溯源；图表键必填，证据与颜色按逗号切分（空则省略）。 */
    fun saveFigure() {
        val current = _state.value
        val audit = current.audit
        val projectId = boundProjectId.ifBlank { return }
        if (audit.figureSaving) return
        val key = audit.figureKeyDraft.trim()
        ReviewAuditRules.validateFigureKey(key)?.let { problem ->
            updateState {
                it.copy(
                    audit = it.audit.copy(
                        figureSaveError = problem,
                        figuresNotice = null,
                    ),
                )
            }
            return
        }
        val evidence = AuditParsing.parseEvidenceIds(audit.figureEvidenceDraft).ifEmpty { null }
        val colors = AuditParsing.parseColorTokens(audit.figureColorsDraft).ifEmpty { null }
        val draftId = auditDraftId()
        val gen = generation
        val token = ++figuresToken
        updateState {
            it.copy(
                audit = it.audit.copy(
                    figureSaving = true,
                    figureSaveError = null,
                    figuresNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.saveFigure(
                        FigureSaveParams(
                            projectId = projectId,
                            draftId = draftId,
                            figureKey = key,
                            title = audit.figureTitleDraft.trim().ifEmpty { null },
                            kind = ReviewAuditRules.normalizeFigureKind(audit.figureKindDraft),
                            sourceData = audit.figureSourceDraft.trim().ifEmpty { null },
                            evidenceCardIds = evidence,
                            materialId = audit.figureMaterialDraft.trim().ifEmpty { null },
                            colors = colors,
                            notes = audit.figureNotesDraft.trim().ifEmpty { null },
                        ),
                    )
                }
            }
            if (!isCurrent(gen, projectId) || token != figuresToken) return@launch
            outcome.onSuccess { figure ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            figureSaving = false,
                            figureSaveError = null,
                            figuresNotice = "已保存图表溯源「${figure.figureKey.ifBlank { key }}」",
                            figuresLoaded = false,
                        ),
                    )
                }
                loadFigures(force = true)
            }.onFailure { failure ->
                val message = AuditLabels.unsupportedMessage(failure)
                    ?: "保存图表溯源失败：${describeFailure(failure)}"
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            figureSaving = false,
                            figuresNotice = null,
                            figureSaveError = message,
                        ),
                    )
                }
            }
        }
    }

    /** 删除一条图表溯源；确认对话框由界面负责。 */
    fun deleteFigure(id: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        val targetId = id.trim()
        if (targetId.isEmpty() || current.audit.figureDeletingId != null) return
        val figureKey = current.audit.figures.firstOrNull { it.id == targetId }?.figureKey.orEmpty()
        val gen = generation
        val token = ++figuresToken
        updateState {
            it.copy(
                audit = it.audit.copy(
                    figureDeletingId = targetId,
                    figureSaveError = null,
                    figuresNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.deleteFigure(projectId, targetId) }
            }
            if (!isCurrent(gen, projectId) || token != figuresToken) return@launch
            outcome.onSuccess {
                updateState { state ->
                    state.copy(
                        audit = state.audit.copy(
                            figureDeletingId = null,
                            figures = state.audit.figures.filterNot { record -> record.id == targetId },
                            figuresNotice = "已删除图表溯源「${figureKey.ifBlank { targetId }}」",
                            figuresLoaded = false,
                        ),
                    )
                }
                loadFigures(force = true)
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            figureDeletingId = null,
                            figureSaveError = "删除图表溯源失败：${describeFailure(failure)}",
                        ),
                    )
                }
            }
        }
    }

    // ── PDF 本地预检（papers.preflight） ─────────────────────────────────────────

    fun setPreflightPaper(paperId: String?) {
        updateState {
            it.copy(
                audit = it.audit.copy(
                    preflightPaperId = paperId?.trim()?.ifEmpty { null },
                    preflightError = null,
                    preflightNotice = null,
                ),
            )
        }
    }

    /** 对本机已保存的文献 PDF 运行本地预检；没有附件时如实提示。 */
    fun runPdfPreflight(paperId: String) {
        val current = _state.value
        val projectId = boundProjectId.ifBlank { return }
        if (current.audit.preflightLoading) return
        val targetId = paperId.trim()
        if (targetId.isEmpty()) {
            updateState {
                it.copy(
                    audit = it.audit.copy(
                        preflightError = "请先选择一篇带本地 PDF 附件的文献。",
                        preflightNotice = null,
                    ),
                )
            }
            return
        }
        val gen = generation
        val token = ++preflightToken
        updateState {
            it.copy(
                audit = it.audit.copy(
                    preflightPaperId = targetId,
                    preflightLoading = true,
                    preflightError = null,
                    preflightNotice = null,
                ),
            )
        }
        viewModelScope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.preflightPdf(projectId, targetId) }
            }
            if (!isCurrent(gen, projectId) || token != preflightToken) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            preflightResult = result,
                            preflightLoading = false,
                            preflightError = null,
                            preflightNotice = AuditLabels.preflightSummaryText(result),
                        ),
                    )
                }
            }.onFailure { failure ->
                val message = when {
                    failure is CoreException && failure.code == "not_found" -> ReviewAuditRules.PREFLIGHT_NO_PDF_ERROR
                    else -> AuditLabels.unsupportedMessage(failure)
                        ?: "PDF 预检失败：${describeFailure(failure)}"
                }
                updateState {
                    it.copy(
                        audit = it.audit.copy(
                            preflightResult = null,
                            preflightLoading = false,
                            preflightNotice = null,
                            preflightError = message,
                        ),
                    )
                }
            }
        }
    }

    fun clearPdfPreflight() {
        preflightToken += 1
        updateState {
            it.copy(
                audit = it.audit.copy(
                    preflightLoading = false,
                    preflightError = null,
                    preflightResult = null,
                    preflightNotice = null,
                ),
            )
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
                val active = ProfileSelectionRules.activeChatProfile(
                    profiles = profiles,
                    previousId = previous.chatProfileId,
                    runnable = ModelProfileRules::canRunOnAndroid,
                )
                val activeId = active?.id
                val keyId = ProfileSelectionRules.keyProfileId(profiles, previous.keyProfileId, activeId)
                updateState {
                    it.copy(
                        profiles = profiles,
                        profilesLoading = false,
                        profilesError = null,
                        chatProfileId = activeId,
                        keyProfileId = keyId,
                        keyBound = computeKeyBound(profiles, keyId),
                        profileTestNotice = null,
                        profileTestError = null,
                        profileTestingId = null,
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
        profileModelsToken += 1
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
                profileTestNotice = null,
                profileTestError = null,
            )
        }
    }

    fun startNewByokProfile() {
        profileModelsToken += 1
        updateState {
            it.copy(
                profileEditor = ProfileEditorState(
                    label = "BYOK",
                    kind = ModelProfileRules.KIND_CHAT,
                    transport = ModelProfileRules.TRANSPORT_BYOK,
                    baseUrl = "",
                    model = "",
                    enabled = true,
                    cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT,
                ),
                profileTestNotice = null,
                profileTestError = null,
            )
        }
    }

    fun startNewLocalCliProfile() {
        profileModelsToken += 1
        updateState {
            it.copy(
                profileEditor = ProfileEditorState(
                    label = "本地 CLI",
                    kind = ModelProfileRules.KIND_CHAT,
                    transport = ModelProfileRules.TRANSPORT_LOCAL_CLI,
                    baseUrl = "",
                    model = "",
                    enabled = true,
                    cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT,
                ),
                profileTestNotice = null,
                profileTestError = null,
            )
        }
    }

    fun editProfile(profile: ModelProfile) {
        profileModelsToken += 1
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
                    cliAgent = profile.cliAgent?.trim()?.lowercase()?.ifBlank { ModelProfileRules.CLI_AGENT_DEFAULT }
                        ?: ModelProfileRules.CLI_AGENT_DEFAULT,
                ),
                profilesNotice = null,
                profileTestNotice = null,
                profileTestError = null,
            )
        }
    }

    fun updateProfileEditor(editor: ProfileEditorState) {
        val current = _state.value.profileEditor
        val baseChanged = current != null &&
            EndpointPolicy.normalizeBaseUrl(current.baseUrl) != EndpointPolicy.normalizeBaseUrl(editor.baseUrl)
        val kindChanged = current != null && current.kind != editor.kind
        val transportChanged = current != null && current.transport != editor.transport
        val resetList = current != null && (baseChanged || kindChanged || transportChanged)
        if (resetList) profileModelsToken += 1
        val next = if (resetList) {
            editor.withoutModelList().let { cleared ->
                if (cleared.transport.trim().lowercase() != ModelProfileRules.TRANSPORT_BYOK) {
                    cleared.copy(apiKeyDraft = "")
                } else {
                    cleared
                }
            }
        } else {
            editor
        }
        updateState {
            it.copy(profileEditor = next.copy(error = null))
        }
    }

    fun closeProfileEditor() {
        if (_state.value.profileEditor?.saving == true) return
        profileModelsToken += 1
        updateState { it.copy(profileEditor = null) }
    }

    fun setProfileKind(kind: String) {
        val editor = _state.value.profileEditor ?: return
        profileModelsToken += 1
        val transport = ModelProfileRules.transportFor(kind, editor.transport)
        var next = editor.copy(kind = kind, transport = transport, error = null).withoutModelList()
        if (transport != ModelProfileRules.TRANSPORT_BYOK) next = next.copy(apiKeyDraft = "")
        if (kind == ModelProfileRules.KIND_LAYOUT) next = next.copy(baseUrl = "", dimensions = "")
        if (transport == ModelProfileRules.TRANSPORT_OPENAI && kind != ModelProfileRules.KIND_LAYOUT && next.baseUrl.isBlank()) {
            val preset = ProviderDefaults.forProvider("tokendance")
            if (preset != null) {
                next = next.copy(
                    baseUrl = preset.baseUrl,
                    model = if (kind == ModelProfileRules.KIND_CHAT) next.model.ifBlank { preset.model } else next.model,
                )
            }
        }
        if (transport == ModelProfileRules.TRANSPORT_LOCAL_CLI || transport == ModelProfileRules.TRANSPORT_LOCAL) {
            next = next.copy(baseUrl = "")
        }
        if (!ModelProfileRules.isLocalCli(transport)) {
            next = next.copy(cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT)
        }
        updateState { it.copy(profileEditor = next) }
    }

    /** Selecting a provider replaces endpoint/model with that provider's defaults (custom clears). */
    fun applyProfileProvider(provider: String) {
        val editor = _state.value.profileEditor ?: return
        profileModelsToken += 1
        val preset = ProviderDefaults.forProvider(provider)
        updateState {
            it.copy(
                profileEditor = editor.withoutModelList().copy(
                    baseUrl = preset?.baseUrl.orEmpty(),
                    model = preset?.model.orEmpty(),
                    error = null,
                ),
            )
        }
    }

    /** Selecting a BYOK preset replaces endpoint/model hints; custom clears both. */
    fun applyByokPreset(presetId: String) {
        val editor = _state.value.profileEditor ?: return
        val preset = ByokPresets.forId(presetId) ?: return
        profileModelsToken += 1
        updateState {
            it.copy(
                profileEditor = editor.withoutModelList().copy(
                    baseUrl = preset.baseUrl,
                    model = preset.model,
                    error = null,
                ),
            )
        }
    }

    /** Updates the BYOK draft key (write-only); clearing a stale list error keeps feedback honest. */
    fun updateProfileApiKeyDraft(value: String) {
        val editor = _state.value.profileEditor ?: return
        if (editor.transport.trim().lowercase() != ModelProfileRules.TRANSPORT_BYOK) return
        updateState {
            it.copy(profileEditor = editor.copy(apiKeyDraft = value, modelsError = null))
        }
    }

    fun setProfileModelFilter(value: String) {
        val editor = _state.value.profileEditor ?: return
        updateState {
            it.copy(profileEditor = ProfileModelListRules.withFilter(editor, value))
        }
    }

    fun selectProfileModel(modelId: String) {
        val editor = _state.value.profileEditor ?: return
        val value = modelId.trim()
        if (value.isEmpty()) return
        updateState {
            it.copy(profileEditor = ProfileModelListRules.withSelectedModel(editor, value))
        }
    }

    /**
     * Fetches the OpenAI-compatible `GET {baseUrl}/models` list for the profile editor draft and
     * fills the editor's selectable model chips. TokenDance uses the bound gateway key, BYOK
     * uses the draft key or a key already bound to the profile being edited. Results are
     * discarded if the editor closes or its endpoint/kind/transport changes meanwhile.
     */
    fun fetchProfileModels() {
        val editor = _state.value.profileEditor ?: return
        if (editor.modelsLoading) return
        if (!ModelListRules.supports(editor.kind, editor.transport)) {
            updateState {
                it.copy(profileEditor = ProfileModelListRules.withModelsError(editor, ModelListRules.UNSUPPORTED_MESSAGE))
            }
            return
        }
        val baseUrl = EndpointPolicy.normalizeBaseUrl(editor.baseUrl)
        if (baseUrl.isEmpty()) {
            updateState {
                it.copy(profileEditor = ProfileModelListRules.withModelsError(editor, ModelListRules.BASE_URL_REQUIRED_MESSAGE))
            }
            return
        }
        EndpointPolicy.validateBaseUrl(baseUrl)?.let { problem ->
            updateState {
                it.copy(profileEditor = ProfileModelListRules.withModelsError(editor, "接口地址无效：$problem"))
            }
            return
        }
        val projectId = boundProjectId
        val gen = generation
        val token = ++profileModelsToken
        val editorId = editor.id
        val transport = editor.transport.trim().lowercase()
        val draftKey = if (transport == ModelProfileRules.TRANSPORT_BYOK) editor.apiKeyDraft.trim() else ""
        val profilesSnapshot = _state.value.profiles
        val activeKeyProfileId = _state.value.keyProfileId
        val model = editor.model.trim().ifBlank { "model-list" }
        val missingKeyMessage = if (transport == ModelProfileRules.TRANSPORT_OPENAI) {
            ModelListRules.TOKENDANCE_KEY_REQUIRED_MESSAGE
        } else {
            ModelListRules.BYOK_KEY_REQUIRED_MESSAGE
        }
        updateState {
            val live = it.profileEditor
            if (live == null || live.id != editorId || EndpointPolicy.normalizeBaseUrl(live.baseUrl) != baseUrl) {
                it
            } else {
                it.copy(profileEditor = ProfileModelListRules.withModelsLoading(live))
            }
        }
        viewModelScope.launch {
            var keyError: String? = null
            val key: String? = try {
                withContext(Dispatchers.IO) {
                    if (draftKey.isNotEmpty()) {
                        draftKey
                    } else {
                        val store = aiKeyStore ?: throw AiKeyException(KEY_UNAVAILABLE)
                        ProfileModelListRules.resolveApiKey(
                            editor = editor,
                            profiles = profilesSnapshot,
                            activeKeyProfileId = activeKeyProfileId,
                        ) { profileId, url -> store.loadBinding(profileId, url) }
                    }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                keyError = "拉取模型列表失败：${describeFailure(e)}"
                null
            }
            if (!isCurrent(gen, projectId) || token != profileModelsToken) return@launch
            if (keyError != null) {
                finishModelFetch(token, editorId, baseUrl, error = keyError)
                return@launch
            }
            if (key.isNullOrBlank()) {
                finishModelFetch(token, editorId, baseUrl, error = missingKeyMessage)
                return@launch
            }
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    aiClient.listModels(
                        settings = AiSettings(
                            provider = "custom",
                            baseUrl = baseUrl,
                            model = model,
                            temperature = 0.2,
                            maxTokens = 32,
                            enabled = true,
                        ),
                        apiKey = key,
                    )
                }
            }
            if (!isCurrent(gen, projectId) || token != profileModelsToken) return@launch
            val failure = outcome.exceptionOrNull()
            if (failure != null) {
                if (failure is CancellationException) return@launch
                finishModelFetch(token, editorId, baseUrl, error = "拉取模型列表失败：${describeFailure(failure)}")
                return@launch
            }
            finishModelFetch(token, editorId, baseUrl, models = outcome.getOrThrow())
        }
    }

    /** Applies a model-list result only if the same editor draft/endpoint/token is still active. */
    private fun finishModelFetch(
        token: Int,
        editorId: String?,
        baseUrl: String,
        models: List<String>? = null,
        error: String? = null,
    ) {
        if (token != profileModelsToken) return
        updateState { state ->
            val current = state.profileEditor
            if (current == null || current.id != editorId ||
                EndpointPolicy.normalizeBaseUrl(current.baseUrl) != baseUrl
            ) {
                state
            } else if (error != null) {
                state.copy(profileEditor = ProfileModelListRules.withModelsError(current, error))
            } else {
                state.copy(profileEditor = ProfileModelListRules.withModels(current, baseUrl, models.orEmpty()))
            }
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
            cliAgent = if (ModelProfileRules.isLocalCli(editor.transport)) editor.cliAgent else "",
        )
        if (problem != null) {
            updateState { it.copy(profileEditor = editor.copy(error = problem)) }
            return
        }
        val projectId = boundProjectId
        val gen = generation
        val draftKey = if (editor.transport.trim().lowercase() == ModelProfileRules.TRANSPORT_BYOK) {
            editor.apiKeyDraft.trim()
        } else {
            ""
        }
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
                cliAgent = ModelProfileRules.cliAgentForSave(editor.transport, editor.cliAgent),
            )
            val outcome = runCatching {
                withContext(Dispatchers.IO) { repository.modelsProfileSave(params) }
            }
            if (!isCurrent(gen, projectId)) return@launch
            val saved = outcome.getOrNull()
            if (saved == null) {
                val failure = outcome.exceptionOrNull()
                updateState {
                    it.copy(
                        profileEditor = editor.copy(
                            saving = false,
                            error = "保存模型配置失败：${describeFailure(failure ?: IllegalStateException("未知错误"))}",
                        ),
                    )
                }
                return@launch
            }
            var keySaved = false
            var keyFailure: Throwable? = null
            if (draftKey.isNotEmpty()) {
                val store = aiKeyStore
                if (store == null) {
                    keyFailure = AiKeyException(KEY_UNAVAILABLE)
                } else {
                    val keyOutcome = runCatching {
                        withContext(Dispatchers.IO) { store.saveBinding(saved.id, saved.baseUrl, draftKey) }
                    }
                    keySaved = keyOutcome.isSuccess
                    keyFailure = keyOutcome.exceptionOrNull()
                }
                if (!isCurrent(gen, projectId)) return@launch
            }
            profileModelsToken += 1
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
                    profilesNotice = when {
                        keySaved -> "已保存 BYOK 配置「${saved.label}」并加密保存 API Key。"
                        keyFailure != null ->
                            "已保存配置「${saved.label}」，但 API Key 保存失败：${describeFailure(keyFailure)}。请在下方重新保存 API Key。"
                        else -> ModelProfileRules.savedNotice(saved)
                    },
                    chatProfileId = if (shouldActivate) saved.id else it.chatProfileId,
                    keyProfileId = if (saved.kind == ModelProfileRules.KIND_CHAT && it.keyProfileId == saved.id) saved.id else it.keyProfileId,
                    profileTestNotice = null,
                    profileTestError = null,
                )
            }
            loadProfiles(showLoading = false)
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
                val previousActive = _state.value.chatProfileId?.takeIf { it != id }
                val active = ProfileSelectionRules.activeChatProfile(
                    profiles = remaining,
                    previousId = previousActive,
                    runnable = ModelProfileRules::canRunOnAndroid,
                )
                val keyId = ProfileSelectionRules.keyProfileId(
                    remaining,
                    _state.value.keyProfileId?.takeIf { it != id },
                    active?.id,
                )
                updateState {
                    it.copy(
                        profiles = remaining,
                        profileBusyId = null,
                        profilesNotice = "已删除模型配置",
                        chatProfileId = active?.id,
                        keyProfileId = keyId,
                        keyBound = computeKeyBound(remaining, keyId),
                        profileEditor = it.profileEditor?.takeIf { ed -> ed.id != id },
                        profileTestNotice = null,
                        profileTestError = null,
                        profileTestingId = null,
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
        val profiles = _state.value.profiles
        val profile = profiles.firstOrNull { it.id == id } ?: return
        if (profile.kind != "chat" || !profile.enabled) return
        updateState {
            it.copy(
                chatProfileId = id,
                keyProfileId = id,
                keyBound = computeKeyBound(profiles, id),
                keyDraft = "",
                keyError = null,
                keyNotice = null,
                profileTestNotice = null,
                profileTestError = null,
            )
        }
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
                profileTestNotice = null,
                profileTestError = null,
            )
        }
    }

    fun updateKeyDraft(value: String) {
        updateState { it.copy(keyDraft = value, keyError = null, keyNotice = null) }
    }

    fun beginTokenDanceOAuth(): String? {
        val profile = _state.value.keyProfile()
        if (profile == null ||
            profile.transport != ModelProfileRules.TRANSPORT_OPENAI ||
            !TokenDanceOAuth.isGateway(profile.baseUrl)
        ) {
            updateState { it.copy(keyError = "TokenDance OAuth 只会绑定到 TokenDance 网关配置，请先选择该配置。") }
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
        if (profile.transport != ModelProfileRules.TRANSPORT_OPENAI || !TokenDanceOAuth.isGateway(profile.baseUrl)) {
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
        val transport = profile.transport.trim().lowercase()
        if (transport != ModelProfileRules.TRANSPORT_OPENAI && transport != ModelProfileRules.TRANSPORT_BYOK) {
            updateState { it.copy(keyError = "只有 TokenDance 或 BYOK 传输的模型配置需要 API Key。") }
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
        val isByok = transport == ModelProfileRules.TRANSPORT_BYOK
        updateState { it.copy(keyBusy = true, keyError = null, keyNotice = null, profileTestNotice = null, profileTestError = null) }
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
                            AiKeyBinding.describe(profileId, baseUrl) +
                            if (isByok) "；费用由服务商收取，不消耗 TokenDance 额度。" else "。",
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
                        profileTestNotice = null,
                        profileTestError = null,
                    )
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(keyBusy = false, keyError = "清除 API Key 失败：${describeFailure(failure)}")
                }
            }
        }
    }

    /**
     * Explicit user-initiated connection test for a TokenDance gateway or BYOK chat profile.
     * Sends one minimal OpenAI-compatible chat request with the bound key; never touches
     * local-cli (Windows only) or local-onnx profiles. Results are local state only.
     */
    fun testProfileConnection(profileId: String) {
        val state = _state.value
        if (state.profileTestingId != null) return
        val profile = state.profiles.firstOrNull { it.id == profileId } ?: return
        val transport = profile.transport.trim().lowercase()
        val allowed = profile.kind == ModelProfileRules.KIND_CHAT &&
            (transport == ModelProfileRules.TRANSPORT_OPENAI || transport == ModelProfileRules.TRANSPORT_BYOK)
        if (!allowed) {
            updateState {
                it.copy(
                    profileTestNotice = null,
                    profileTestError = "测试连接仅适用于 TokenDance 或 BYOK 聊天配置。",
                )
            }
            return
        }
        if (profile.baseUrl.isBlank()) {
            updateState {
                it.copy(profileTestNotice = null, profileTestError = "请先保存配置文件地址，再测试连接。")
            }
            return
        }
        EndpointPolicy.validateBaseUrl(profile.baseUrl)?.let { problem ->
            updateState {
                it.copy(profileTestNotice = null, profileTestError = "无法测试连接：$problem")
            }
            return
        }
        val store = aiKeyStore
        if (store == null) {
            updateState { it.copy(profileTestNotice = null, profileTestError = KEY_UNAVAILABLE) }
            return
        }
        val projectId = boundProjectId
        val gen = generation
        updateState { it.copy(profileTestingId = profile.id, profileTestError = null, profileTestNotice = null) }
        viewModelScope.launch {
            val outcome = runCatching {
                val key = withContext(Dispatchers.IO) { store.loadBinding(profile.id, profile.baseUrl) }
                    ?: throw AiClientException("请先保存 API Key，再测试连接。")
                withContext(Dispatchers.IO) {
                    aiClient.chat(
                        settings = AiSettings(
                            provider = "custom",
                            baseUrl = profile.baseUrl,
                            model = profile.model,
                            temperature = 0.2,
                            maxTokens = 32,
                            enabled = true,
                        ),
                        apiKey = key,
                        messages = listOf(
                            AiChatMessage("system", "你是连接测试助手，只回复一句话。"),
                            AiChatMessage("user", "请回复：连接成功。"),
                        ),
                    )
                }
            }
            if (!isCurrent(gen, projectId)) return@launch
            outcome.onSuccess { result ->
                updateState {
                    it.copy(
                        profileTestingId = null,
                        profileTestError = null,
                        profileTestNotice = ModelProfileRules.connectionTestNotice(
                            elapsedMs = result.elapsedMs,
                            model = result.model,
                            totalTokens = result.usage.totalTokens,
                            content = result.content,
                        ),
                    )
                }
                // Best-effort accounting; the core sanitizes every field and ignores failures here.
                if (projectId.isNotBlank()) {
                    runCatching {
                        withContext(Dispatchers.IO) {
                            repository.aiUsageRecord(
                                projectId = projectId,
                                taskId = "connection.test",
                                version = "",
                                modelId = AiUsageRules.normalizeModelId(profile.id, profile.model.ifBlank { profile.label }),
                                promptTokens = result.usage.promptTokens.toLong(),
                                completionTokens = result.usage.completionTokens.toLong(),
                                totalTokens = result.usage.totalTokens.toLong(),
                                elapsedMs = result.elapsedMs,
                                outcome = "ok",
                            )
                        }
                    }
                }
            }.onFailure { failure ->
                updateState {
                    it.copy(
                        profileTestingId = null,
                        profileTestNotice = null,
                        profileTestError = "连接测试失败：${describeFailure(failure)}",
                    )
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

    /**
     * Open the dialog directly in 精讲 mode with the selected passage as the sentence.
     * 0.25: optional `kind` (sentence|term|formula|figure|table) and source locators kept on
     * the CopilotState so the recorded explain history can jump back to the original passage.
     */
    fun openExplain(
        sentence: String,
        kind: String = AiTaskContracts.EXPLAIN_KIND_SENTENCE,
        paperId: String? = null,
        passageId: String? = null,
        sourceType: String? = null,
        sourceId: String? = null,
    ) {
        val trimmed = sentence.trim()
        if (trimmed.isEmpty()) return
        val normalizedKind = kind.trim().lowercase()
            .takeIf { AiTaskContracts.isExplainKind(it) } ?: AiTaskContracts.EXPLAIN_KIND_SENTENCE
        copilotToken += 1
        cancelCopilotJob()
        updateState {
            it.copy(
                copilot = CopilotState(
                    open = true,
                    mode = "explain",
                    sentence = trimmed.take(AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS),
                    usageSummary = it.usageSummary,
                    explainKind = normalizedKind,
                    explainPaperId = paperId?.trim()?.takeIf { v -> v.isNotEmpty() },
                    explainPassageId = passageId?.trim()?.takeIf { v -> v.isNotEmpty() },
                    explainSourceType = sourceType?.trim()?.takeIf { v -> v.isNotEmpty() },
                    explainSourceId = sourceId?.trim()?.takeIf { v -> v.isNotEmpty() },
                ),
            )
        }
    }

    fun updateExplainKind(kind: String) {
        val normalized = kind.trim().lowercase()
            .takeIf { AiTaskContracts.isExplainKind(it) } ?: AiTaskContracts.EXPLAIN_KIND_SENTENCE
        updateState { it.copy(copilot = it.copilot.copy(explainKind = normalized, error = null)) }
    }

    fun updateExplainReferenceNote(note: String) {
        updateState {
            it.copy(
                copilot = it.copilot.copy(
                    explainReferenceNote = note.take(AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS + 80),
                    error = null,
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
        ModelProfileRules.copilotUnavailableMessage(current.activeChatProfile())?.let { message ->
            updateState { it.copy(copilot = it.copilot.copy(error = message)) }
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
            val unavailable = ModelProfileRules.copilotUnavailableMessage(profile)
            if (profile == null || unavailable != null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            searching = false,
                            hits = result.hits,
                            totalPassages = result.totalPassages,
                            error = unavailable ?: ModelProfileRules.copilotUnavailableMessage(null)!!,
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
        val kind = copilot.explainKind.trim().lowercase()
            .takeIf { AiTaskContracts.isExplainKind(it) } ?: AiTaskContracts.EXPLAIN_KIND_SENTENCE
        val referenceNote = copilot.explainReferenceNote.trim()
        val validation = when {
            sentence.length < AiTaskContracts.MIN_EXPLAIN_SENTENCE_CHARS ->
                "请输入需要精讲的原句（至少 ${AiTaskContracts.MIN_EXPLAIN_SENTENCE_CHARS} 个字）"
            sentence.length > AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS ->
                "原句不能超过 ${AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS} 个字符"
            context.length > AiTaskContracts.MAX_EXPLAIN_CONTEXT_CHARS ->
                "前后文不能超过 ${AiTaskContracts.MAX_EXPLAIN_CONTEXT_CHARS} 个字符"
            background.length > AiTaskContracts.MAX_EXPLAIN_BACKGROUND_CHARS ->
                "读者背景不能超过 ${AiTaskContracts.MAX_EXPLAIN_BACKGROUND_CHARS} 个字符"
            !AiTaskContracts.isExplainKind(kind) ->
                "精讲类型必须是原句、术语、公式、图表或表格"
            referenceNote.length > AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS ->
                "参考笔记不能超过 ${AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS} 个字符"
            else -> null
        }
        if (validation != null) {
            updateState { it.copy(copilot = it.copilot.copy(error = validation)) }
            return
        }
        ModelProfileRules.copilotUnavailableMessage(current.activeChatProfile())?.let { message ->
            updateState { it.copy(copilot = it.copilot.copy(error = message)) }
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
                    explainRecordNote = null,
                ),
            )
        }
        viewModelScope.launch {
            val researchQuestion = _state.value.project?.question.orEmpty()
            val prepareOutcome = runCatching {
                withContext(Dispatchers.IO) {
                    repository.aiTasksPrepareExplain(
                        sentence = sentence,
                        context = context,
                        background = background,
                        researchQuestion = researchQuestion,
                        kind = kind,
                        referenceNote = referenceNote,
                    )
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
            val unavailable = ModelProfileRules.copilotUnavailableMessage(profile)
            if (profile == null || unavailable != null) {
                updateState {
                    it.copy(
                        copilot = it.copilot.copy(
                            error = unavailable ?: ModelProfileRules.copilotUnavailableMessage(null)!!,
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
            !ModelProfileRules.canRunOnAndroid(liveProfile) ||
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
                    explainRecordNote = null,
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
            // 0.25: record completed explain answers into the project's explain history. Failure or
            // an older core without explain.record only adds an honest note; it never alters the answer.
            if (preview.taskId == AiTaskContracts.TASK_COPILOT_EXPLAIN && answer.isNotBlank() && !_state.value.copilot.stopped) {
                recordExplainHistory(gen, projectId, token, preview, answer)
            }
        }
    }

    /**
     * Best-effort explain.record after a completed, non-stopped explain answer. Runs on IO and
     * ignores late results after a project switch or a new copilot run. Only final completed
     * answers are recorded; stopped partial output is never persisted as a history entry.
     */
    private suspend fun recordExplainHistory(
        gen: Long,
        projectId: String,
        copilotTokenAtSend: Int,
        preview: CopilotPreview,
        answer: String,
    ) {
        val snapshot = _state.value
        val copilot = snapshot.copilot
        if (copilot.stopped || copilot.answer.isBlank()) return
        val verified = copilot.verification?.ok == true
        val kind = copilot.explainKind.trim().lowercase()
            .takeIf { AiTaskContracts.isExplainKind(it) } ?: AiTaskContracts.EXPLAIN_KIND_SENTENCE
        val outcome = runCatching {
            withContext(NonCancellable + Dispatchers.IO) {
                repository.recordExplain(
                    projectId = projectId,
                    sentence = preview.question,
                    answer = answer,
                    paperId = copilot.explainPaperId,
                    passageId = copilot.explainPassageId,
                    sourceType = copilot.explainSourceType,
                    sourceId = copilot.explainSourceId,
                    kind = kind,
                    context = copilot.context,
                    background = copilot.background,
                    modelId = copilot.modelUsed.ifBlank { preview.model },
                    verified = verified,
                )
            }
        }
        if (!isCurrent(gen, projectId) || copilotTokenAtSend != copilotToken) return
        outcome.onSuccess { result ->
            val entry = result.entry
            val note = if (entry.id.isNotBlank()) "精讲已记入历史（#${entry.id.take(8)}）" else "精讲已记入历史"
            updateState { state ->
                if (state.projectId != projectId || copilotTokenAtSend != copilotToken) {
                    state
                } else {
                    val history = state.archive.explainHistory
                    val next = if (entry.id.isNotBlank() && history.none { it.id == entry.id }) {
                        listOf(entry) + history
                    } else {
                        history
                    }
                    val existingNote = state.copilot.accountingNote.orEmpty()
                    state.copy(
                        archive = state.archive.copy(explainHistory = next, explainHistoryLoaded = state.archive.explainHistoryLoaded || next.isNotEmpty()),
                        copilot = state.copilot.copy(
                            explainRecordNote = note,
                            accountingNote = listOf(existingNote, note).filter { it.isNotBlank() }.joinToString("；"),
                        ),
                    )
                }
            }
        }.onFailure { failure ->
            val unsupported = ReadingArchiveRules.unsupportedMessage(failure)
            val note = unsupported ?: "精讲未能记入历史：${describeFailure(failure)}"
            updateState { state ->
                if (state.projectId != projectId || copilotTokenAtSend != copilotToken) {
                    state
                } else {
                    val existingNote = state.copilot.accountingNote.orEmpty()
                    state.copy(
                        copilot = state.copilot.copy(
                            explainRecordNote = note,
                            accountingNote = listOf(existingNote, note).filter { it.isNotBlank() }.joinToString("；"),
                        ),
                    )
                }
            }
        }
    }

    companion object {
        private const val KEY_UNAVAILABLE =
            "系统密钥库（Android Keystore）不可用，无法安全保存或读取 AI 密钥；为避免泄露，不会改用明文保存。"
    }
}

package com.sciark.android.ui.companion

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewmodel.compose.viewModel
import com.sciark.android.data.AiKeyStores
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectSummary
import com.sciark.android.ui.AppUiState
import com.sciark.android.ui.AppViewModel
import com.sciark.android.ui.PapersLibraryUiState
import com.sciark.android.ui.components.BackButton
import com.sciark.android.ui.components.SciArkIcon
import com.sciark.android.ui.components.SciArkIconButton
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceRaised
import com.sciark.android.ui.workspace.CampusCallbacks
import com.sciark.android.ui.workspace.LiteratureRadarScreen
import com.sciark.android.ui.workspace.PdfAnnotationCallbacks
import com.sciark.android.ui.workspace.PdfCallbacks
import com.sciark.android.ui.workspace.PdfShare
import com.sciark.android.ui.workspace.RisCallbacks
import com.sciark.android.ui.workspace.UpdateCallbacks
import com.sciark.android.ui.workspace.openReleasePage
import com.sciark.android.ui.workspace.showUpdateToast
import com.sciark.android.ui.workspace.startUpdateInstall

/** Meridian icon per workflow space; MODELS uses the sliders utility icon. */
/**
 * Root of the Android companion: one research route (案头 → 发现 → 研读 → 综合 → 成稿 → 复核)
 * shared with the Windows desk. Five daily destinations sit in the bottom bar; 复核 is the
 * pre-submission gate reached from 成稿 and 案头, and 模型与隐私 is a utility behind the top-bar
 * sliders icon.
 */
@Composable
fun CompanionRoute(appViewModel: AppViewModel) {
    val appState by appViewModel.state.collectAsState()
    val workspace = appState.workspace ?: return
    val context = LocalContext.current
    val factory = remember {
        object : ViewModelProvider.Factory {
            @Suppress("UNCHECKED_CAST")
            override fun <T : ViewModel> create(modelClass: Class<T>): T {
                return CompanionViewModel(aiKeyStore = AiKeyStores.from(context.applicationContext)) as T
            }
        }
    }
    val companion: CompanionViewModel = viewModel(key = "sciark-companion", factory = factory)
    val state by companion.state.collectAsState()

    LaunchedEffect(workspace.project.id) { companion.bindProject(workspace.project) }

    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) companion.flushPending()
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
            companion.flushPending()
        }
    }

    LaunchedEffect(state.project) {
        val updated = state.project
        if (updated != null && updated.id == workspace.project.id && updated != workspace.project) {
            appViewModel.replaceProject(updated)
        }
    }

    // 0.27：进入成稿且文稿已载入时加载写作扩展（诊断/长文审计/双语对照/建议差异摘要）。
    LaunchedEffect(state.space, state.document.id) {
        if (state.space == CompanionSpace.DRAFT && state.document.id.isNotBlank()) {
            companion.ensureWritingExtras()
        }
    }

    val updateCallbacks = UpdateCallbacks(
        onDraftChange = appViewModel::editUpdateUrl,
        onGithubRepoChange = appViewModel::editUpdateGithubRepo,
        onAutoCheckChange = appViewModel::setAutoCheck,
        onAutoUpdateChange = appViewModel::setAutoUpdate,
        onSave = appViewModel::saveUpdateSettings,
        onCheck = appViewModel::checkUpdate,
        onDownload = { appViewModel.downloadUpdate(installAfter = false) },
        onInstall = {
            startUpdateInstall(
                context = context,
                viewModel = appViewModel,
                onToast = { showUpdateToast(context, it) },
            )
        },
        onReload = appViewModel::loadUpdateSettings,
        onDismissDownloadError = appViewModel::dismissUpdateDownloadError,
        onDismissInstallError = appViewModel::dismissUpdateInstallError,
        onDismissAutoCheckNote = appViewModel::dismissUpdateAutoCheckNote,
        onOpenRelease = {
            val url = appViewModel.state.value.update.result?.releaseUrl.orEmpty()
            openReleasePage(context, url)?.let { showUpdateToast(context, it) }
        },
    )

    BackHandler {
        when {
            state.copilot.open -> companion.closeCopilot()
            state.space == CompanionSpace.REVIEW -> companion.selectSpace(CompanionSpace.DRAFT)
            state.space == CompanionSpace.MODELS -> companion.selectSpace(CompanionSpace.DESK)
            else -> companion.requestLeave { appViewModel.backToLaunch() }
        }
    }

    val synthesisCallbacks = remember(companion) {
        SynthesisCallbacks(
            onRefreshMatrix = companion::refreshSynthesis,
            onToggleGraph = companion::toggleSynthesisGraph,
            onRecomputeSectionChange = companion::setRecomputeSection,
            onRecomputeBlockChange = companion::setRecomputeBlock,
            onRunRecompute = companion::runRecompute,
            onMapLabelChange = companion::setMapLabel,
            onGenerateMap = companion::generateResearchMap,
            onSaveMap = companion::saveResearchMap,
            onReloadMaps = { companion.loadResearchMaps(force = true) },
            onOpenMapDetail = companion::openResearchMapDetail,
            onCloseMapDetail = companion::closeResearchMapDetail,
            onDeleteMap = companion::deleteResearchMap,
            onSelectDiffFrom = companion::selectMapDiffFrom,
            onSelectDiffTo = companion::selectMapDiffTo,
            onRunMapDiff = companion::runResearchMapDiff,
        )
    }

    val writingCallbacks = remember(companion) {
        WritingCallbacks(
            onRefreshDiagnostics = companion::loadWritingDiagnostics,
            onOpenSuggestionDiff = companion::openSuggestionDiff,
            onToggleSuggestionHunk = companion::toggleSuggestionHunk,
            onSelectAllHunks = companion::selectAllSuggestionHunks,
            onSelectInsertedHunks = companion::selectInsertedSuggestionHunks,
            onClearHunks = companion::clearSuggestionHunks,
            onCloseSuggestionDiff = companion::closeSuggestionDiff,
            onApplySuggestionPartial = companion::applySuggestionPartial,
            onRevertSuggestion = companion::revertSuggestion,
            onRefreshLongform = { companion.loadLongformAudit(force = true) },
            onBuildLongformBlueprint = companion::buildLongformBlueprint,
            onUpdateChapterStatus = companion::updateChapterStatus,
            onOpenDigestEditor = companion::openDigestEditor,
            onUpdateDigestSummary = { text ->
                companion.updateDigestEditor { it.copy(summary = text.take(2000)) }
            },
            onUpdateDigestCitations = { text ->
                companion.updateDigestEditor { it.copy(citationsDraft = text.filter { ch -> ch.isDigit() }.take(9)) }
            },
            onUpdateDigestWords = { text ->
                companion.updateDigestEditor { it.copy(wordsDraft = text.filter { ch -> ch.isDigit() }.take(9)) }
            },
            onToggleDigestMarkDone = { mark -> companion.updateDigestEditor { it.copy(markDone = mark) } },
            onSaveDigestEditor = companion::saveDigestEditor,
            onCloseDigestEditor = companion::closeDigestEditor,
            onBilingualLangChange = companion::setBilingualLang,
            onLoadBilingual = companion::loadBilingual,
            onOpenBilingualEditor = companion::openBilingualEditor,
            onUpdateBilingualDraft = companion::updateBilingualDraft,
            onSaveBilingualEditor = companion::saveBilingualEditor,
            onCloseBilingualEditor = companion::closeBilingualEditor,
            onDeleteBilingualPair = companion::deleteBilingualPair,
            onSelectSection = companion::selectDocumentSection,
            onReferenceQueryChange = companion::setReferenceQueryDraft,
            onRunReferenceCheck = companion::runReferenceCheck,
        )
    }

    val auditCallbacks = remember(companion) {
        AuditCallbacks(
            onReloadReports = { companion.loadReviewReports(force = true) },
            onReportLabelChange = companion::setReviewReportLabel,
            onExportReviewReport = { format -> companion.exportReviewReport(format, save = true) },
            onCloseReportDialog = companion::closeReportDialog,
            onOpenSavedReport = companion::openSavedReviewReport,
            onCloseReportViewer = companion::closeReportViewer,
            onDeleteSavedReport = companion::deleteReviewReport,
            onStatSectionChange = companion::setStatcheckSection,
            onStatBlockChange = companion::setStatcheckBlock,
            onRunStatcheck = companion::runReviewStatcheck,
            onReloadIntegrity = companion::loadIntegrityReport,
            onColorDraftChange = companion::setColorDraft,
            onColorBackgroundChange = companion::setColorBackgroundDraft,
            onRunColorCheck = companion::runColorCheck,
            onReloadFigures = { companion.loadFigures(force = true) },
            onFigureKeyChange = companion::setFigureKeyDraft,
            onFigureTitleChange = companion::setFigureTitleDraft,
            onFigureKindChange = companion::setFigureKindDraft,
            onFigureSourceChange = companion::setFigureSourceDraft,
            onFigureEvidenceChange = companion::setFigureEvidenceDraft,
            onFigureMaterialChange = companion::setFigureMaterialDraft,
            onFigureColorsChange = companion::setFigureColorsDraft,
            onFigureNotesChange = companion::setFigureNotesDraft,
            onSaveFigure = companion::saveFigure,
            onDeleteFigure = companion::deleteFigure,
            onPreflightPaperChange = companion::setPreflightPaper,
            onRunPreflight = companion::runPdfPreflight,
            onClearPreflight = companion::clearPdfPreflight,
        )
    }

    val readingArchiveCallbacks = remember(companion) {
        ReadingArchiveCallbacks(
            onImportMaterialPicked = companion::importMaterialFromPicked,
            onImportMaterialError = companion::reportMaterialImportError,
            onImportMaterialText = companion::importMaterialText,
            onReloadMaterials = { companion.loadMaterials(force = true) },
            onPreviewMaterial = companion::previewMaterial,
            onCloseMaterialPreview = companion::closeMaterialPreview,
            onSnapshotMaterial = companion::snapshotMaterial,
            onOpenMaterialDiff = companion::openMaterialDiff,
            onSelectMaterialDiffSnapshot = companion::selectMaterialDiffSnapshot,
            onCloseMaterialDiff = companion::closeMaterialDiff,
            onDeleteMaterial = companion::deleteMaterial,
            onReloadNotes = { companion.loadNotes(force = true) },
            onNoteFilterKind = companion::setNoteFilterKind,
            onNoteFilterFolder = companion::setNoteFilterFolder,
            onNoteQueryChange = companion::setNoteQuery,
            onSearchNotes = companion::searchNotes,
            onStartNoteCreate = { kind -> companion.startNoteCreate(kind) },
            onStartNoteEdit = companion::startNoteEdit,
            onUpdateNoteEditor = companion::updateNoteEditor,
            onSaveNoteEditor = companion::saveNoteEditor,
            onCancelNoteEditor = companion::cancelNoteEditor,
            onStartNoteLink = { note ->
                val current = companion.state.value
                companion.startNoteLink(
                    note = note,
                    candidatesByType = mapOf(
                        "evidence" to current.evidence.map { card ->
                            NoteLinkCandidate(
                                id = card.id,
                                label = "${card.id.take(8)} · ${card.quote.take(24)}",
                            )
                        },
                        "material" to current.archive.materials.map { material ->
                            NoteLinkCandidate(
                                id = material.id,
                                label = material.fileName.ifBlank { material.id.take(8) },
                            )
                        },
                        "paper" to appViewModel.state.value.library.papers.map { paper ->
                            NoteLinkCandidate(
                                id = paper.id,
                                label = paper.title.take(40) + (paper.year?.let { y -> " ($y)" } ?: ""),
                            )
                        },
                    ),
                )
            },
            onUpdateNoteLinkEditor = companion::updateNoteLinkEditor,
            onSaveNoteLink = companion::saveNoteLink,
            onCancelNoteLink = companion::cancelNoteLink,
            onUnlinkNote = companion::unlinkNote,
            onDeleteNote = companion::deleteNote,
            onReloadGlossary = companion::loadGlossary,
            onGlossaryQueryChange = companion::setGlossaryQuery,
            onSearchGlossary = companion::searchGlossary,
            onStartGlossaryAdd = companion::startGlossaryAdd,
            onUpdateGlossaryEditor = companion::updateGlossaryEditor,
            onSaveGlossaryEditor = companion::saveGlossaryEditor,
            onCancelGlossaryEditor = companion::cancelGlossaryEditor,
            onDeleteGlossaryTerm = companion::deleteGlossaryTerm,
            onReloadExplainHistory = companion::loadExplainHistory,
            onViewExplainEntry = companion::viewExplainEntry,
            onCloseExplainDetail = companion::closeExplainDetail,
            onJumpToExplainSentence = companion::jumpToExplainSentence,
            onRevalidateAllEvidence = companion::revalidateAllEvidence,
            onShowEvidenceDiff = companion::showEvidenceDiff,
            onCloseEvidenceDiff = companion::closeEvidenceDiff,
        )
    }

    Column(modifier = Modifier.fillMaxSize().background(Surface)) {
        SciArkTopBar(
            eyebrow = "SCIARK · ${state.space.code} ${state.space.label}",
            title = state.project?.title ?: workspace.project.title,
            meta = "阶段 ${ProjectMetadata.stageLabel(state.project?.stage ?: workspace.project.stage)} · ${appState.coreLabel}",
            actions = {
                SciArkIconButton(
                    icon = SciArkIcons.Sliders,
                    contentDescription = "模型与隐私",
                    onClick = { companion.selectSpace(CompanionSpace.MODELS) },
                    tint = if (state.space == CompanionSpace.MODELS) PrimaryDeep else Muted,
                    background = if (state.space == CompanionSpace.MODELS) PrimarySoft else Color.Transparent,
                )
                BackButton(label = "项目库") {
                    companion.requestLeave { appViewModel.backToLaunch() }
                }
            },
        )
        val onboardingDismissed = rememberOnboardingDismissedState()
        val onboardingFacts = onboardingFactsFor(appState, state, workspace.project)
        val onboardingProgress = remember(onboardingFacts) { OnboardingRules.progress(onboardingFacts) }
        var showConceptTour by remember { mutableStateOf(false) }

        if (!onboardingDismissed.dismissed && !onboardingProgress.allComplete) {
            CrossSpaceOnboardingCoachBar(
                facts = onboardingFacts,
                currentSpace = state.space,
                onOpenSpace = companion::selectSpace,
                onOpenTour = { showConceptTour = true },
                onDismiss = onboardingDismissed::dismiss,
            )
        }
        if (showConceptTour) {
            InteractiveConceptTourDialog(
                onDismiss = { showConceptTour = false },
                onJumpSpace = companion::selectSpace,
            )
        }

        Box(modifier = Modifier.fillMaxWidth().weight(1f)) {
            when (state.space) {
                CompanionSpace.DESK -> {
                    val onboardingDismissed = rememberOnboardingDismissedState()
                    DeskScreen(
                        state = state,
                        libraryTotal = appState.library.total,
                        onDeskChange = companion::updateDesk,
                        onSaveDesk = companion::saveDesk,
                        onOpenSpace = companion::selectSpace,
                        dataDir = appState.dataDir,
                        onboardingFacts = onboardingFactsFor(appState, state, workspace.project),
                        onboardingDismissed = onboardingDismissed.dismissed,
                        onDismissOnboarding = onboardingDismissed::dismiss,
                        onReopenOnboarding = onboardingDismissed::reopen,
                    )
                }

                CompanionSpace.DISCOVER -> DiscoverySpace(appViewModel, appState, workspace.project)

                CompanionSpace.READING -> ReadingScreen(
                    state = state,
                    onQueryChange = companion::setReadingQuery,
                    onSearch = companion::searchPassages,
                    onSyncIndex = companion::syncIndex,
                    onReloadIndex = companion::loadIndexStatus,
                    onReloadEvidence = companion::loadEvidence,
                    onOpenComposer = companion::openEvidenceComposer,
                    onExplainSentence = { hit ->
                        companion.openExplain(
                            sentence = hit.text,
                            kind = "sentence",
                            paperId = hit.paperId,
                            passageId = hit.passageId,
                            sourceType = hit.sourceType,
                            sourceId = hit.sourceId,
                        )
                    },
                    onExplainFromCard = { card ->
                        companion.openExplain(
                            sentence = card.quote.take(1200),
                            kind = "sentence",
                            paperId = card.paperId,
                            passageId = card.passageId,
                            sourceType = card.sourceType,
                            sourceId = card.sourceId,
                        )
                    },
                    onEditEvidence = companion::startEditEvidence,
                    onComposerChange = companion::updateEvidenceComposer,
                    onSaveComposer = companion::saveEvidenceComposer,
                    onCloseComposer = companion::closeEvidenceComposer,
                    onDeleteEvidence = companion::deleteEvidence,
                    onRevalidateEvidence = companion::revalidateEvidence,
                    onShowEvidenceDiff = readingArchiveCallbacks.onShowEvidenceDiff,
                    archiveTopSlot = {
                        MaterialImportSection(archive = state.archive, callbacks = readingArchiveCallbacks)
                        MaterialLibrarySection(archive = state.archive, callbacks = readingArchiveCallbacks)
                    },
                    evidenceSummarySlot = {
                        if (state.archive.evidenceSummary != null) {
                            Spacer(Modifier.height(8.dp))
                            EvidenceSummaryBlock(
                                archive = state.archive,
                                onRevalidateAll = readingArchiveCallbacks.onRevalidateAllEvidence,
                                revalidating = state.archive.evidenceRevalidatingAll,
                            )
                        }
                    },
                    archiveNotesSlot = {
                        NotesSection(
                            archive = state.archive,
                            evidence = state.evidence,
                            papers = appState.library.papers,
                            callbacks = readingArchiveCallbacks,
                        )
                    },
                    glossarySlot = {
                        GlossarySection(archive = state.archive, callbacks = readingArchiveCallbacks)
                        ExplainHistorySection(archive = state.archive, callbacks = readingArchiveCallbacks)
                    },
                    dialogsSlot = {
                        state.archive.materialPreview?.let { preview ->
                            MaterialPreviewDialog(preview = preview, onClose = readingArchiveCallbacks.onCloseMaterialPreview)
                        }
                        state.archive.materialDiffState?.let { diff ->
                            MaterialDiffDialog(state = diff, callbacks = readingArchiveCallbacks)
                        }
                        state.archive.evidenceDiff?.let { diff ->
                            EvidenceDiffDialog(diff = diff, onClose = readingArchiveCallbacks.onCloseEvidenceDiff)
                        }
                    },
                )

                CompanionSpace.SYNTHESIS -> SynthesisScreen(
                    state = state,
                    onReload = companion::loadClaims,
                    onDecide = companion::decideClaim,
                    onJumpToSection = companion::openDraftSection,
                    matrixSlot = { SynthesisMatrixSection(synthesis = state.synthesis, callbacks = synthesisCallbacks) },
                    recomputeSlot = { SynthesisRecomputeSection(synthesis = state.synthesis, callbacks = synthesisCallbacks) },
                    researchMapSlot = { SynthesisResearchMapSection(synthesis = state.synthesis, callbacks = synthesisCallbacks) },
                )

                CompanionSpace.DRAFT -> DraftScreen(
                    state = state,
                    onRetryLoad = companion::loadDocument,
                    onReloadDiscard = companion::reloadDocumentDiscardLocal,
                    onTitleChange = companion::updateDocumentTitle,
                    onSectionContentChange = companion::updateSelectedSectionContent,
                    onSectionTitleChange = companion::updateSelectedSectionTitle,
                    onSelectSection = companion::selectDocumentSection,
                    onAddSection = companion::addDocumentSection,
                    onSaveNow = companion::saveDocumentNow,
                    onLoadSuggestions = companion::loadSuggestions,
                    onDecideSuggestion = companion::decideSuggestion,
                    onLoadClaims = companion::loadClaims,
                    onDecideClaim = companion::decideClaim,
                    onLoadRevisions = companion::loadRevisions,
                    onRestoreRevision = companion::restoreRevision,
                    onOpenReview = { companion.selectSpace(CompanionSpace.REVIEW) },
                    onPreviewSuggestionDiff = writingCallbacks.onOpenSuggestionDiff,
                    onRevertSuggestion = writingCallbacks.onRevertSuggestion,
                    qualitySlot = {
                        WritingDiagnosticsSection(writing = state.writingExtras, callbacks = writingCallbacks)
                        LongformAuditSection(state = state, callbacks = writingCallbacks)
                    },
                    bilingualSlot = {
                        BilingualSection(state = state, callbacks = writingCallbacks)
                        ReferenceCheckSection(writing = state.writingExtras, callbacks = writingCallbacks)
                    },
                    dialogsSlot = {
                        SuggestionDiffDialog(diff = state.writingExtras.diff, callbacks = writingCallbacks)
                        DigestEditorDialog(editor = state.writingExtras.digestEditor, callbacks = writingCallbacks)
                        BilingualEditorDialog(editor = state.writingExtras.bilingualEditor, callbacks = writingCallbacks)
                    },
                )

                CompanionSpace.REVIEW -> ReviewScreen(
                    state = state,
                    onReload = companion::loadReview,
                    onDecide = companion::decideReview,
                    onJumpToSection = companion::openDraftSection,
                    reportsSlot = { draftTitle, canExport ->
                        ReviewReportSection(
                            reviewDraftTitle = draftTitle,
                            canExport = canExport,
                            audit = state.audit,
                            callbacks = auditCallbacks,
                        )
                    },
                    integritySlot = {
                        StatcheckSection(audit = state.audit, callbacks = auditCallbacks)
                        IntegritySection(audit = state.audit, callbacks = auditCallbacks)
                    },
                    figuresSlot = {
                        FigureAuditSection(audit = state.audit, callbacks = auditCallbacks)
                        PdfPreflightSection(audit = state.audit, papers = appState.library.papers, callbacks = auditCallbacks)
                    },
                    dialogsSlot = {
                        ReportViewerDialog(viewer = state.audit.reportViewer, onClose = auditCallbacks.onCloseReportViewer)
                        ReviewReportExportDialog(dialog = state.audit.reportExportDialog, onClose = auditCallbacks.onCloseReportDialog)
                    },
                )

                CompanionSpace.MODELS -> ModelsScreen(
                    state = state,
                    ai = appState.ai,
                    onReloadProfiles = { companion.loadProfiles() },
                    onNewProfile = companion::startNewProfile,
                    onNewByokProfile = companion::startNewByokProfile,
                    onNewLocalCliProfile = companion::startNewLocalCliProfile,
                    onEditProfile = companion::editProfile,
                    onEditorChange = companion::updateProfileEditor,
                    onCloseEditor = companion::closeProfileEditor,
                    onKindChange = companion::setProfileKind,
                    onProviderPreset = companion::applyProfileProvider,
                    onApplyByokPreset = companion::applyByokPreset,
                    onFetchModels = companion::fetchProfileModels,
                    onSelectModel = companion::selectProfileModel,
                    onApiKeyDraftChange = companion::updateProfileApiKeyDraft,
                    onModelFilterChange = companion::setProfileModelFilter,
                    onSaveProfile = companion::saveProfileEditor,
                    onDeleteProfile = companion::deleteProfile,
                    onSelectChat = companion::selectChatProfile,
                    onSelectKey = companion::selectKeyProfile,
                    onKeyDraftChange = companion::updateKeyDraft,
                    onSaveKey = companion::saveProfileKey,
                    onTestProfile = companion::testProfileConnection,
                    onClearKey = companion::clearProfileKey,
                    onBeginTokenDance = {
                        companion.beginTokenDanceOAuth()?.let { url ->
                            runCatching {
                                context.startActivity(android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(url)))
                            }.onFailure {
                                Toast.makeText(context, "无法打开 TokenDance 授权页面", Toast.LENGTH_LONG).show()
                            }
                        }
                    },
                    onTokenDanceCodeDraftChange = companion::updateTokenDanceCodeDraft,
                    onExchangeTokenDanceCode = companion::exchangeTokenDanceCode,
                    onBudgetDraftChange = companion::updateBudgetDraft,
                    onSaveBudget = companion::saveDailyBudget,
                    onReloadUsage = { companion.loadUsageSummary() },
                    onAiEditorChange = appViewModel::editAiSettings,
                    onAiSave = appViewModel::saveAiSettings,
                    onAiReload = appViewModel::loadAiSettings,
                    onAiKeyDraftChange = appViewModel::updateAiKeyDraft,
                    onAiSaveKey = appViewModel::saveAiKey,
                    onAiClearKey = appViewModel::clearAiKey,
                    onBeginLegacyTokenDance = appViewModel::beginAiTokenDanceOAuth,
                    onLegacyTokenDanceCodeDraftChange = appViewModel::updateAiTokenDanceCodeDraft,
                    onExchangeLegacyTokenDanceCode = appViewModel::exchangeAiTokenDanceCode,
                    onAiTest = appViewModel::testAiConnection,
                    coreLabel = appState.coreLabel,
                    dataDir = appState.dataDir,
                    update = appState.update,
                    updateCallbacks = updateCallbacks,
                )
            }
            if (state.space == CompanionSpace.DESK ||
                state.space == CompanionSpace.READING ||
                state.space == CompanionSpace.DRAFT
            ) {
                FloatingActionButton(
                    onClick = companion::openCopilot,
                    modifier = Modifier.align(Alignment.BottomEnd).padding(end = 18.dp, bottom = 18.dp),
                    shape = CircleShape,
                    containerColor = Primary,
                    contentColor = SurfaceRaised,
                ) {
                    Icon(
                        imageVector = SciArkIcons.Sparkle,
                        contentDescription = "证据 Copilot",
                        tint = SurfaceRaised,
                    )
                }
            }
        }
        CompanionBottomBar(selected = state.space, onSelect = companion::selectSpace)
    }

    if (state.copilot.open) {
        CopilotDialog(
            state = state.copilot,
            onQuestionChange = companion::updateCopilotQuestion,
            onAsk = companion::askCopilot,
            onModeChange = companion::setCopilotMode,
            onSentenceChange = companion::updateCopilotSentence,
            onContextChange = companion::updateCopilotContext,
            onBackgroundChange = companion::updateCopilotBackground,
            onExplain = companion::askExplain,
            onExplainKindChange = companion::updateExplainKind,
            onExplainReferenceNoteChange = companion::updateExplainReferenceNote,
            onConfirm = companion::confirmCopilotSend,
            onCancelConfirm = companion::cancelCopilotConfirm,
            onStop = companion::stopCopilot,
            onClose = companion::closeCopilot,
        )
    }
}

/**
 * Phase 6: completion facts for the onboarding checklist, built only from real project reads:
 * model profiles (chat/embedding, or the legacy AI key), papers in the library, evidence cards,
 * claims/suggestions, and whether a review has run or a report was saved.
 */
internal fun onboardingFactsFor(
    appState: AppUiState,
    companion: CompanionUiState,
    project: ProjectSummary,
): OnboardingFacts {
    val sameProject = companion.projectId == project.id
    val library = if (appState.library.projectId == "" || appState.library.projectId == project.id) {
        appState.library
    } else {
        PapersLibraryUiState()
    }
    val profilesConfigured = companion.profiles.any {
        it.enabled && (it.kind == "chat" || it.kind == "embedding" || it.kind == "rerank")
    } || (appState.ai.hasKey && appState.ai.settings.enabled)
    // 摘录证据卡一步按已存在的证据卡计（含暂时 stale 的卡，用户确实做过摘录）；
    // 断言建议一步按已读到的断言连接（含 proposed）或待审改写建议计。
    val evidence = if (sameProject) companion.evidence.size else 0
    val claims = if (sameProject) companion.claims.size else 0
    val suggestions = if (sameProject) companion.suggestions.size else 0
    val reviewRun = sameProject && (companion.review != null || companion.audit.savedReports.isNotEmpty())
    // 所有计数都来自内核真实响应（初始状态为 0/空），不把未读取状态伪造成已完成。
    return OnboardingRules.facts(
        profilesConfigured = profilesConfigured,
        papers = library.total,
        evidence = evidence,
        claims = claims,
        suggestions = suggestions,
        reviewRun = reviewRun,
        savedReports = if (sameProject) companion.audit.savedReports.size else 0,
    )
}

@Composable
private fun CompanionBottomBar(selected: CompanionSpace, onSelect: (CompanionSpace) -> Unit) {
    // 复核属于成稿的提交前流程：进入复核时底部仍高亮「成稿」，让用户知道自己还在同一条航线上。
    val activeTab = if (selected == CompanionSpace.REVIEW) CompanionSpace.DRAFT else selected
    Column(modifier = Modifier.fillMaxWidth().background(Surface)) {
        HorizontalDivider(color = LineSoft)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = 6.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CompanionSpace.workflow.forEach { space ->
                val active = space == activeTab
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clickable { onSelect(space) }
                        .padding(horizontal = 2.dp, vertical = 2.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 6.dp)
                            .background(
                                color = if (active) PrimarySoft else Color.Transparent,
                                shape = RoundedCornerShape(12.dp),
                            )
                            .padding(vertical = 4.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        SciArkIcon(
                            icon = space.icon,
                            contentDescription = null,
                            tint = if (active) PrimaryDeep else Muted,
                            size = 21.dp,
                        )
                    }
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = space.label,
                        style = MaterialTheme.typography.labelLarge.copy(fontSize = 11.sp, letterSpacing = 0.sp),
                        color = if (active) PrimaryDeep else InkFaint,
                        maxLines = 1,
                    )
                }
            }
        }
    }
}

@Composable
private fun DiscoverySpace(viewModel: AppViewModel, appState: AppUiState, project: ProjectSummary) {
    val context = LocalContext.current
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 104.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        LiteratureRadarScreen(
            project = project,
            literature = appState.literature,
            library = appState.library,
            pdfImport = appState.pdfImport,
            risImport = appState.risImport,
            pdfPreview = appState.pdfPreview,
            coreLabel = appState.coreLabel,
            pdfCallbacks = PdfCallbacks(
                onImport = viewModel::importPdf,
                onOpen = viewModel::openPdfPreview,
                onDismissImportError = viewModel::dismissPdfImportError,
                onClosePreview = viewModel::closePdfPreview,
                onPageCount = viewModel::setPdfPageCount,
                onNextPage = viewModel::nextPdfPage,
                onPreviousPage = viewModel::previousPdfPage,
                onPreviewError = viewModel::setPdfPreviewError,
                annotation = PdfAnnotationCallbacks(
                    onLoad = { viewModel.loadPaperAnnotations() },
                    onToolChange = viewModel::setAnnotationTool,
                    onColorChange = viewModel::setAnnotationColor,
                    onSave = viewModel::savePdfAnnotation,
                    onDelete = viewModel::deletePdfAnnotation,
                    onClearPage = viewModel::clearPageAnnotations,
                    onJumpToPage = viewModel::jumpToPdfPage,
                    onExport = viewModel::exportAnnotatedPdf,
                    onSelect = viewModel::selectAnnotation,
                    onMove = viewModel::movePdfAnnotation,
                    onNoteEdit = viewModel::updatePdfAnnotationNote,
                    onErase = viewModel::erasePdfAnnotation,
                    onUndo = viewModel::undoAnnotation,
                    onRedo = viewModel::redoAnnotation,
                    onExportMode = viewModel::setAnnotationExportMode,
                    onExportRange = viewModel::setAnnotationExportRange,
                    onExportIncludeNotes = viewModel::setAnnotationExportIncludeNotes,
                    onShare = { path ->
                        val error = PdfShare.share(context, path, "标注 PDF")
                        if (error != null) Toast.makeText(context, error, Toast.LENGTH_LONG).show()
                    },
                    onDismissError = viewModel::dismissAnnotationError,
                ),
            ),
            risCallbacks = RisCallbacks(
                onImport = viewModel::importRis,
                onDismiss = viewModel::dismissRisImport,
            ),
            onQueryChange = viewModel::setLiteratureQuery,
            onToggleSource = viewModel::toggleLiteratureSource,
            onLimitChange = viewModel::setLiteratureLimit,
            onSearch = viewModel::searchLiterature,
            onTogglePaper = viewModel::toggleLiteraturePaper,
            onToggleAll = viewModel::toggleAllLiteraturePapers,
            onImport = viewModel::importSelectedPapers,
            onRetryLibrary = viewModel::retryStoredPapers,
            onRetrySources = viewModel::loadLiteratureSources,
            onRetryCampusSources = { viewModel.loadCampusSources(force = true) },
            campus = appState.campus,
            campusCallbacks = CampusCallbacks(
                onQueryChange = viewModel::setCampusSchoolQuery,
                onSearch = viewModel::searchCampusSchools,
                onApplySchool = viewModel::applyCampusSchool,
                onRequestClear = viewModel::requestClearCampusSchool,
                onConfirmClear = viewModel::confirmClearCampusSchool,
                onDismissClear = viewModel::dismissClearCampusSchool,
                onOpenSource = viewModel::openCampusBrowser,
                onOpenLogin = viewModel::openCampusLogin,
                onLogout = viewModel::logoutCampusSession,
                onDismissSessionFeedback = viewModel::dismissCampusSessionFeedback,
                onToggleCampusSource = viewModel::toggleCampusAutoSource,
            ),
            session = appState.campusSession,
            onSmartSearch = viewModel::smartSearchLiterature,
            onExportReport = viewModel::exportLiteratureReport,
            onConsumeReportJson = viewModel::consumeLiteratureReportJson,
            onDismissReportNotice = viewModel::dismissLiteratureReportNotice,
        )
    }
}

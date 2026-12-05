package com.sciark.android.ui

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.compose.viewModel
import com.sciark.android.ui.components.PaperBackground
import com.sciark.android.ui.launch.LaunchScreen
import com.sciark.android.ui.launch.NewProjectScreen
import com.sciark.android.ui.workspace.CampusBrowserScreen
import com.sciark.android.ui.workspace.CampusCallbacks
import com.sciark.android.ui.workspace.JobsCallbacks
import com.sciark.android.ui.workspace.LanCallbacks
import com.sciark.android.ui.workspace.PdfAnnotationCallbacks
import com.sciark.android.ui.workspace.PdfCallbacks
import com.sciark.android.ui.workspace.PdfShare
import com.sciark.android.ui.workspace.RisCallbacks
import com.sciark.android.ui.workspace.WorkspaceScreen
import com.sciark.android.ui.workspace.WritingCallbacks

/**
 * 三段式根界面：启动页 / 新建项目 / 工作区。
 * 所有状态来自 [AppViewModel] 的单一 StateFlow。
 */
@Composable
fun SciArkApp(viewModel: AppViewModel = viewModel()) {
    val state by viewModel.state.collectAsState()
    val snackbarHostState = remember { SnackbarHostState() }
    val context = LocalContext.current

    LaunchedEffect(state.notice) {
        val notice = state.notice ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(notice)
        viewModel.showNotice(null)
    }

    val workspace = state.workspace
    val campusBrowser = state.campusBrowser
    BackHandler(enabled = state.newProjectOpen) { viewModel.closeNewProject() }
    BackHandler(enabled = !state.newProjectOpen && workspace != null) { viewModel.backToLaunch() }

    PaperBackground {
        when {
            state.newProjectOpen -> NewProjectScreen(
                coreLabel = state.coreLabel,
                busy = state.creating,
                onBack = viewModel::closeNewProject,
                onCreate = viewModel::createProject,
            )

            campusBrowser != null -> CampusBrowserScreen(
                state = campusBrowser,
                session = state.campusSession,
                onBack = viewModel::closeCampusBrowser,
                onExtractStart = viewModel::markCampusExtractStarted,
                onExtractRaw = viewModel::handleCampusExtract,
                onProbeStart = viewModel::markCampusProbeStarted,
                onProbeRaw = viewModel::handleCampusProbe,
                onImport = viewModel::importCampusExtracted,
                onSaveSchema = viewModel::saveCampusPageSchema,
                onDeleteSchema = viewModel::deleteCampusPageSchema,
                onRefreshSchemas = { viewModel.loadCampusPageSchemas(force = true) },
                onLoginConfirmStart = viewModel::markCampusLoginConfirming,
                onLoginConfirmRaw = viewModel::handleCampusLoginConfirm,
                onLogout = viewModel::logoutCampusSession,
                onPageUrl = viewModel::handleCampusPageUrl,
                onBlockedNavigation = viewModel::handleCampusBlockedNavigation,
                onDismissBlockedNavigation = viewModel::dismissCampusBlockedNavigation,
                onDismissSessionFeedback = viewModel::dismissCampusSessionFeedback,
                aiEnabled = state.ai.settings.enabled && state.ai.hasKey,
                aiModel = state.ai.settings.model,
                onAiRefine = viewModel::aiRefineCampusProposal,
            )

            workspace != null -> WorkspaceScreen(
                workspace = workspace,
                coreLabel = state.coreLabel,
                settings = state.settings,
                dataDir = state.dataDir,
                literature = state.literature,
                library = state.library,
                pdfImport = state.pdfImport,
                risImport = state.risImport,
                pdfPreview = state.pdfPreview,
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
                            if (error != null) {
                                Toast.makeText(context, error, Toast.LENGTH_LONG).show()
                            }
                        },
                        onDismissError = viewModel::dismissAnnotationError,
                    ),
                ),
                risCallbacks = RisCallbacks(
                    onImport = viewModel::importRis,
                    onDismiss = viewModel::dismissRisImport,
                ),
                writing = state.writing,
                writingCallbacks = WritingCallbacks(
                    onRetryList = viewModel::retryDrafts,
                    onRetryDocument = viewModel::retryDraftDocument,
                    onSelectDraft = viewModel::selectDraft,
                    onNewDraft = viewModel::startNewDraft,
                    onTitleChange = viewModel::updateDraftTitle,
                    onModeChange = viewModel::selectDraftMode,
                    onSelectSection = viewModel::selectDraftSection,
                    onLatexChange = viewModel::updateDraftLatexSource,
                    onSectionContentChange = viewModel::updateDraftSectionContent,
                    onAddSection = viewModel::addDraftSection,
                    onSave = viewModel::saveDraft,
                    onRetryTypeset = viewModel::retryTypesetStatus,
                    onLatexSelectionChange = viewModel::updateDraftLatexSelection,
                    onOpenTemplates = viewModel::openTemplates,
                    onCloseTemplates = viewModel::closeTemplates,
                    onRetryTemplates = viewModel::retryTemplates,
                    onStartFromTemplate = viewModel::startNewDraftFromTemplate,
                    onOpenVersions = viewModel::openVersions,
                    onCloseVersions = viewModel::closeVersions,
                    onRetryVersions = viewModel::retryVersions,
                    onVersionLabelChange = viewModel::updateVersionLabel,
                    onSnapshotVersion = viewModel::snapshotVersion,
                    onRestoreVersion = viewModel::restoreVersion,
                    onOpenCitations = viewModel::openCitations,
                    onCloseCitations = viewModel::closeCitations,
                    onRetryCitations = viewModel::retryCitations,
                    onCitationQueryChange = viewModel::setCitationQuery,
                    onToggleCitation = viewModel::toggleCitation,
                    onInsertCitations = viewModel::insertSelectedCitations,
                    onToggleStructured = viewModel::toggleStructuredCitations,
                    onStructuredPaperSelect = viewModel::setCitationNodePaper,
                    onLocatorChange = viewModel::setCitationLocator,
                    onPrefixChange = viewModel::setCitationPrefix,
                    onSuffixChange = viewModel::setCitationSuffix,
                    onInsertStructured = viewModel::insertCitationNode,
                    onDeleteStructured = viewModel::deleteCitationNode,
                    onRetryStructured = viewModel::retryCitationNodes,
                    onExportNativeTypeset = viewModel::exportNativeTypeset,
                    onExportLatex = viewModel::exportLatexSource,
                    onTypesetFontSize = viewModel::setTypesetFontSize,
                    onTypesetLineSpacing = viewModel::setTypesetLineSpacing,
                    onTypesetMargin = viewModel::setTypesetMargin,
                    onToggleToc = viewModel::setTypesetIncludeToc,
                    onTogglePageNumbers = viewModel::setTypesetPageNumbers,
                    onResetTypesetOptions = viewModel::resetTypesetOptions,
                    onOpenBibliography = { viewModel.loadBibliography() },
                    onCloseBibliography = viewModel::closeBibliography,
                    onRetryBibliography = { viewModel.loadBibliography(force = true) },
                    onInsertBibliographyLatex = viewModel::insertBibliographyLatex,
                    onInsertBibliographyPlainText = viewModel::insertBibliographyPlainText,
                    onRequestRenumber = viewModel::requestRenumberCitations,
                    onConfirmRenumber = viewModel::confirmRenumberCitations,
                    onCancelRenumber = viewModel::cancelRenumberCitations,
                ),
                jobs = state.jobs,
                jobsCallbacks = JobsCallbacks(
                    onRefresh = { viewModel.loadJobs(force = true) },
                    onToggleJob = viewModel::toggleJob,
                    onRetryJob = viewModel::retryJobDetail,
                ),
                lan = state.lan,
                lanCallbacks = LanCallbacks(
                    onLoad = { viewModel.loadLan() },
                    onSaveIdentity = viewModel::saveLanIdentity,
                    onSaveAccount = viewModel::saveLanAccount,
                    onClearAccount = viewModel::clearLanAccount,
                    onRefreshDiscovery = viewModel::refreshLanDiscovery,
                    onStartDiscovery = viewModel::startLanDiscovery,
                    onStopDiscovery = viewModel::stopLanDiscovery,
                    onJoin = viewModel::openLanJoin,
                    onCloseJoin = viewModel::closeLanJoin,
                    onJoinCodeChange = viewModel::setLanJoinCode,
                    onConfirmJoin = viewModel::confirmLanJoin,
                    onOpenSummary = viewModel::openLanSummary,
                    onCloseSummary = viewModel::closeLanSummary,
                    onRetrySummary = viewModel::retryLanSummary,
                    onRevoke = viewModel::revokeLanGrant,
                ),
                trace = state.trace,
                onTraceRefresh = { viewModel.loadTrace(force = true) },
                fullText = state.fullText,
                onFullTextRefresh = { viewModel.loadFullText(force = true) },
                onFullTextSelect = viewModel::selectFullTextPaper,
                analysis = state.analysis,
                onAnalysisRefresh = { viewModel.loadAnalysis(force = true) },
                onAnalysisSelect = viewModel::selectAnalysisPaper,
                editor = state.editor,
                onEditorRefresh = { viewModel.loadEditor(force = true) },
                onEditorSelectDraft = viewModel::selectEditorDraft,
                onEditorSelectSection = viewModel::selectEditorSection,
                vcs = state.vcs,
                onVcsRefresh = { viewModel.loadVcs(force = true) },
                onSelectModule = viewModel::selectModule,
                onBack = viewModel::backToLaunch,
                onLiteratureQueryChange = viewModel::setLiteratureQuery,
                onToggleLiteratureSource = viewModel::toggleLiteratureSource,
                onLiteratureLimitChange = viewModel::setLiteratureLimit,
                onSearchLiterature = viewModel::searchLiterature,
                onToggleLiteraturePaper = viewModel::toggleLiteraturePaper,
                onToggleAllLiteraturePapers = viewModel::toggleAllLiteraturePapers,
                onImportSelectedPapers = viewModel::importSelectedPapers,
                onRetryStoredPapers = viewModel::retryStoredPapers,
                onRetryLiteratureSources = viewModel::loadLiteratureSources,
                onRetryCampusSources = { viewModel.loadCampusSources(force = true) },
                campus = state.campus,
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
                ),
                campusSession = state.campusSession,
                ai = state.ai,
                onAiEditorChange = viewModel::editAiSettings,
                onAiSave = viewModel::saveAiSettings,
                onAiReload = viewModel::loadAiSettings,
                onAiKeyDraftChange = viewModel::updateAiKeyDraft,
                onAiSaveKey = viewModel::saveAiKey,
                onAiClearKey = viewModel::clearAiKey,
                onAiTest = viewModel::testAiConnection,
                update = state.update,
                onUpdateDraftChange = viewModel::editUpdateUrl,
                onUpdateSave = viewModel::saveUpdateSettings,
                onUpdateCheck = viewModel::checkUpdate,
                onUpdateReload = viewModel::loadUpdateSettings,
            )

            else -> LaunchScreen(
                launch = state.launch,
                coreLabel = state.coreLabel,
                settings = state.settings,
                onRefresh = viewModel::refresh,
                onOpen = viewModel::openProject,
                onOpenFile = viewModel::openProjectFile,
                onNew = viewModel::openNewProject,
            )
        }
        SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier.align(Alignment.BottomCenter),
        )
    }
}

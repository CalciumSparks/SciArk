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
import com.sciark.android.ui.workspace.showUpdateToast
import com.sciark.android.ui.workspace.startUpdateInstall
import com.sciark.android.ui.companion.CompanionRoute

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

    PaperBackground {
        when {
            state.newProjectOpen -> NewProjectScreen(
                coreLabel = state.coreLabel,
                busy = state.creating,
                onBack = viewModel::closeNewProject,
                onCreate = viewModel::createProject,
                dataDir = state.dataDir,
            )

            campusBrowser != null -> CampusBrowserScreen(
                state = campusBrowser,
                session = state.campusSession,
                onBack = viewModel::closeCampusBrowser,
                onExtractStart = viewModel::markCampusExtractStarted,
                onExtractRaw = viewModel::handleCampusExtract,
                onAutoSearchRaw = viewModel::handleCampusAutoSearchRaw,
                onResumeAutoSearch = viewModel::resumeCampusBatch,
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

            workspace != null -> CompanionRoute(viewModel)

            else -> LaunchScreen(
                launch = state.launch,
                coreLabel = state.coreLabel,
                settings = state.settings,
                dataDir = state.dataDir,
                onRefresh = viewModel::refresh,
                onOpen = viewModel::openProject,
                onOpenFile = viewModel::openProjectFile,
                onNew = viewModel::openNewProject,
                update = state.update,
                onUpdateCheck = viewModel::checkUpdate,
                onUpdateDownload = { viewModel.downloadUpdate(installAfter = false) },
                onUpdateInstall = {
                    startUpdateInstall(
                        context = context,
                        viewModel = viewModel,
                        onToast = { showUpdateToast(context, it) },
                    )
                },
            )
        }
        SnackbarHost(
            hostState = snackbarHostState,
            modifier = Modifier.align(Alignment.BottomCenter),
        )
    }
}

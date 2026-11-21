package com.sciark.android.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.sciark.android.data.BootstrapResult
import com.sciark.android.data.CoreContract
import com.sciark.android.data.CoreException
import com.sciark.android.data.NewProjectDraft
import com.sciark.android.data.ProjectRepository
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.Settings
import com.sciark.android.ui.workspace.WorkModules
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException

/**
 * 启动 → 新建 → 工作区 三段式导航。
 * 状态全部在这里聚合并以单一 StateFlow 暴露，Compose 只做无状态渲染。
 */
class AppViewModel(
    private val repository: ProjectRepository = ProjectRepository(),
) : ViewModel() {

    private val _state = MutableStateFlow(AppUiState(coreLabel = repository.coreLabel))
    val state: StateFlow<AppUiState> = _state.asStateFlow()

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
        _state.value = _state.value.copy(
            workspace = WorkspaceState(
                project = project,
                moduleId = WorkModules.overview.id,
            ),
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
                _state.value = _state.value.copy(
                    creating = false,
                    launch = _state.value.launch.copy(projects = projects),
                    workspace = WorkspaceState(
                        project = project,
                        moduleId = WorkModules.overview.id,
                    ),
                    notice = "项目「${project.title}」已创建",
                )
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
    }

    fun showNotice(message: String?) {
        _state.value = _state.value.copy(notice = message)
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
        is CoreException -> if (failure.code.isBlank()) {
            failure.message ?: "内核调用失败"
        } else {
            "${failure.message}（${failure.code}）"
        }

        is SerializationException -> "响应解析失败：${failure.message ?: "格式不符合契约"}"
        else -> "操作失败：${failure.message ?: failure::class.java.simpleName}"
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

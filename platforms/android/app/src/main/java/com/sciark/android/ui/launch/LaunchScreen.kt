package com.sciark.android.ui.launch

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ProjectFileImport
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.Settings
import com.sciark.android.data.UpdateDownloadRules
import com.sciark.android.data.UpdateRules
import com.sciark.android.ui.LaunchUiState
import com.sciark.android.ui.UpdateUiState
import com.sciark.android.ui.components.DemoCoreNotice
import com.sciark.android.ui.components.EmptyProjects
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.LoadingProjects
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.ProjectCard
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SciArkIconButton
import com.sciark.android.ui.components.SciArkMark
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.companion.LaunchOnboardingCard
import com.sciark.android.ui.companion.OnboardingStepsDialog
import com.sciark.android.ui.companion.rememberOnboardingDismissedState
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceRaised
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * 启动页：品牌区、新建/打开入口与最近项目。界面文案面向研究者，不出现内核与契约术语；
 * 「打开项目文件」读取本地项目 JSON，不依赖系统文件权限声明（SAF 只授予所选文件）。
 */
@Composable
fun LaunchScreen(
    launch: LaunchUiState,
    coreLabel: String,
    settings: Settings,
    dataDir: String = "",
    onRefresh: () -> Unit,
    onOpen: (ProjectSummary) -> Unit,
    onOpenFile: (String) -> Unit,
    onNew: () -> Unit,
    update: UpdateUiState = UpdateUiState(loading = false),
    onUpdateCheck: () -> Unit = {},
    onUpdateDownload: () -> Unit = {},
    onUpdateInstall: () -> Unit = {},
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var importError by remember { mutableStateOf<String?>(null) }
    var dismissedUpdateKey by remember { mutableStateOf<String?>(null) }
    val onboardingDismissed = rememberOnboardingDismissedState()
    var onboardingDialogOpen by remember { mutableStateOf(false) }

    val importLauncher = rememberLauncherForActivityResult<Array<String>, Uri?>(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        importError = null
        scope.launch {
            val outcome = runCatching {
                withContext(Dispatchers.IO) {
                    val input = context.contentResolver.openInputStream(uri)
                        ?: throw IllegalStateException("无法打开所选文件")
                    ProjectFileImport.readUtf8(input)
                }
            }
            outcome.onSuccess { content -> onOpenFile(content) }
                .onFailure { failure ->
                    importError = failure.message?.takeIf { it.isNotBlank() }
                        ?: "读取项目文件失败：无法打开所选文件"
                }
        }
    }

    Column(modifier = Modifier.fillMaxSize().background(Surface)) {
        SciArkTopBar(
            eyebrow = "SCIARK · 科研方舟",
            title = "研究项目",
            meta = "本地研究工作台 · Windows 与 Android 共享课题库",
            actions = {
                TextButton(
                    onClick = { onboardingDialogOpen = true },
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp),
                ) {
                    Text("研究入门", style = MaterialTheme.typography.labelLarge, color = Primary)
                }
                SciArkIconButton(
                    icon = SciArkIcons.Refresh,
                    contentDescription = "刷新项目库",
                    onClick = onRefresh,
                    enabled = !launch.loading,
                    tint = Primary,
                )
            },
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.navigationBars)
                .padding(horizontal = ScreenGutter)
                .padding(bottom = 28.dp),
        ) {
            Spacer(Modifier.height(18.dp))

            // ── Hero: brand mark + promise + primary actions ────────────────────────
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceRaised, MaterialTheme.shapes.extraLarge)
                    .border(1.dp, LineSoft, MaterialTheme.shapes.extraLarge)
                    .padding(20.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    SciArkMark(markSize = 52.dp)
                    Spacer(Modifier.width(14.dp))
                    Column {
                        Text(
                            "共享内核 · 本地优先",
                            style = MaterialTheme.typography.labelMedium,
                            color = BeaconDeep,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "把研究，安放在一处。",
                            style = MaterialTheme.typography.headlineMedium,
                            color = Ink,
                        )
                    }
                }
                Spacer(Modifier.height(12.dp))
                Text(
                    "从问题到成稿，让每一步都能回到原文的一句证据。在设备上管理研究问题、文献、证据与文稿；数据保存在本机。",
                    style = MaterialTheme.typography.bodyMedium,
                    color = InkFaint,
                )
                Spacer(Modifier.height(18.dp))
                PrimaryActionButton(text = "新建研究项目", onClick = onNew)
                Spacer(Modifier.height(10.dp))
                OutlinedButton(
                    onClick = {
                        importLauncher.launch(
                            arrayOf("application/json", "text/plain", "application/octet-stream"),
                        )
                    },
                    shape = MaterialTheme.shapes.medium,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(
                        imageVector = SciArkIcons.Library,
                        contentDescription = null,
                        tint = Primary,
                        modifier = Modifier.width(18.dp).height(18.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text("打开项目文件", style = MaterialTheme.typography.labelLarge, color = Primary)
                }
                DemoCoreNotice(coreLabel)
            }

            // ── 0.29 研究入门卡片：6 步路线概览；收起状态保存在本机，顶栏「研究入门」可重新打开 ──
            if (!onboardingDismissed.dismissed) {
                Spacer(Modifier.height(14.dp))
                LaunchOnboardingCard(
                    onOpenSteps = { onboardingDialogOpen = true },
                    onDismiss = onboardingDismissed::dismiss,
                )
            }

            // ── 更新横幅：发现新版本、下载进度或自动检查弱提示；忽略只作用于本次启动 ──
            val updateBannerKey = listOf(
                update.result?.latest,
                update.result?.available,
                update.checking,
                update.downloading,
                update.downloadedPath,
                update.downloadError,
                update.installError,
                update.autoCheckNote,
            ).joinToString("|")
            val showUpdateBanner = updateBannerKey != dismissedUpdateKey && (
                update.result?.available == true ||
                    update.downloadError != null ||
                    update.installError != null ||
                    update.checking ||
                    update.downloading ||
                    update.downloadedPath != null ||
                    !update.autoCheckNote.isNullOrBlank()
                )
            if (showUpdateBanner) {
                Spacer(Modifier.height(14.dp))
                LaunchUpdateNotice(
                    update = update,
                    onCheck = onUpdateCheck,
                    onDownload = onUpdateDownload,
                    onInstall = onUpdateInstall,
                    onDismiss = { dismissedUpdateKey = updateBannerKey },
                )
            }

            val error = importError
            if (error != null) {
                Spacer(Modifier.height(12.dp))
                ErrorNotice(error)
            }

            Spacer(Modifier.height(26.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "最近项目",
                    style = MaterialTheme.typography.titleMedium,
                    color = Ink,
                    modifier = Modifier.weight(1f),
                )
                if (launch.projects.isNotEmpty()) {
                    Text(
                        text = "${launch.projects.size} 个项目",
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
            }
            Spacer(Modifier.height(10.dp))

            val loadError = launch.error
            if (loadError != null) {
                ErrorNotice(loadError, onRetry = onRefresh)
                Spacer(Modifier.height(12.dp))
            }

            when {
                launch.loading && launch.projects.isEmpty() -> LoadingProjects()
                launch.projects.isEmpty() -> EmptyProjects(onNewProject = onNew)
                else -> Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    launch.projects.forEach { project ->
                        ProjectCard(project, dataDir = dataDir) { onOpen(project) }
                    }
                }
            }

            Spacer(Modifier.height(28.dp))
            Text(
                text = "课题库保存在本机，由共享内核读写；Android 客户端不直接打开数据库。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
            Spacer(Modifier.height(8.dp))
            if (dataDir.isNotBlank()) {
                Text(
                    text = "数据目录 $dataDir",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
                Spacer(Modifier.height(4.dp))
            }
            Text(
                text = "外观 ${settings.theme} · ${settings.locale} · 内核来源 $coreLabel",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            if (!showUpdateBanner) {
                Spacer(Modifier.height(6.dp))
                TextButton(
                    onClick = onUpdateCheck,
                    enabled = !update.checking,
                    contentPadding = PaddingValues(horizontal = 0.dp, vertical = 4.dp),
                ) {
                    Text(
                        text = if (update.checking) "检查中…" else "检查更新",
                        style = MaterialTheme.typography.labelLarge,
                        color = Primary,
                    )
                }
            }
        }
    }

    if (onboardingDialogOpen) {
        OnboardingStepsDialog(onDismiss = { onboardingDialogOpen = false })
    }
}

/** 启动页更新横幅：版本、下载进度、下载/安装按钮与弱提示。 */
@Composable
private fun LaunchUpdateNotice(
    update: UpdateUiState,
    onCheck: () -> Unit,
    onDownload: () -> Unit,
    onInstall: () -> Unit,
    onDismiss: () -> Unit,
) {
    val result = update.result
    val downloaded = update.downloadedPath != null &&
        result != null &&
        update.downloadedVersion == result.latest &&
        !update.downloading
    val downloadable = result?.available == true &&
        result.asset != null &&
        !result.downloadUrl.isNullOrBlank()
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceRaised, MaterialTheme.shapes.extraLarge)
            .border(1.dp, LineSoft, MaterialTheme.shapes.extraLarge)
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = when {
                    result?.available == true ->
                        "发现新版本 ${result.latest}（当前 ${result.current.ifBlank { "未知" }}）"

                    update.checking -> "正在检查更新…"
                    update.downloading -> "正在下载更新包…"
                    downloaded -> "更新包 v${update.downloadedVersion} 已下载并通过校验"
                    update.downloadError != null -> "更新包下载失败"
                    else -> "更新检查"
                },
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = onDismiss) {
                Text("忽略", style = MaterialTheme.typography.labelLarge, color = Muted)
            }
        }
        if (result?.available == true) {
            Text(
                text = UpdateRules.describeUpdateSource(result),
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
        if (update.downloading) {
            Spacer(Modifier.height(6.dp))
            val total = update.downloadTotalBytes
            LinearProgressIndicator(
                progress = {
                    if (total > 0L) {
                        (update.downloadedBytes.toFloat() / total.toFloat()).coerceIn(0f, 1f)
                    } else {
                        0f
                    }
                },
                modifier = Modifier.fillMaxWidth(),
                color = Primary,
                trackColor = LineSoft,
            )
            Spacer(Modifier.height(4.dp))
            val percent = UpdateDownloadRules.formatPercent(update.downloadedBytes, update.downloadTotalBytes)
            Text(
                text = "已下载 ${UpdateRules.formatBytes(update.downloadedBytes)} / " +
                    UpdateRules.formatBytes(update.downloadTotalBytes) +
                    (percent?.let { " · $it" } ?: ""),
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
        update.downloadError?.let {
            Spacer(Modifier.height(6.dp))
            Text(text = it, style = MaterialTheme.typography.bodySmall, color = Rust)
        }
        update.installError?.let {
            Spacer(Modifier.height(6.dp))
            Text(text = it, style = MaterialTheme.typography.bodySmall, color = Rust)
        }
        update.installNotice?.takeIf { downloaded }?.let {
            Spacer(Modifier.height(6.dp))
            Text(text = it, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        update.autoCheckNote?.let {
            Spacer(Modifier.height(6.dp))
            Text(text = it, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        }
        Spacer(Modifier.height(10.dp))
        if (downloaded) {
            PrimaryActionButton(
                text = "安装更新",
                onClick = onInstall,
                enabled = !update.downloading,
            )
        } else if (downloadable) {
            PrimaryActionButton(
                text = when {
                    update.downloading -> "下载中…"
                    update.downloadedVersion == result.latest -> "重新下载更新包"
                    else -> "下载更新包 ${result.latest}".trim()
                },
                onClick = onDownload,
                enabled = !update.downloading && !update.checking,
            )
        } else if (result?.available == true) {
            Text(
                text = "该更新源没有提供直接下载地址，请在「更新」设置中查看发布页或更换更新源。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
        Spacer(Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(
                onClick = onCheck,
                enabled = !update.checking && !update.downloading,
                contentPadding = PaddingValues(horizontal = 0.dp, vertical = 4.dp),
            ) {
                Text(
                    text = if (update.checking) "检查中…" else "检查更新",
                    style = MaterialTheme.typography.labelLarge,
                    color = Primary,
                )
            }
        }
    }
}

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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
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
import com.sciark.android.ui.LaunchUiState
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
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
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
    onRefresh: () -> Unit,
    onOpen: (ProjectSummary) -> Unit,
    onOpenFile: (String) -> Unit,
    onNew: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var importError by remember { mutableStateOf<String?>(null) }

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
                        ProjectCard(project) { onOpen(project) }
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
            Text(
                text = "外观 ${settings.theme} · ${settings.locale} · 内核来源 $coreLabel",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
    }
}

package com.sciark.android.ui.launch

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.Settings
import com.sciark.android.ui.LaunchUiState
import com.sciark.android.ui.components.BigActionCard
import com.sciark.android.ui.components.DemoCoreNotice
import com.sciark.android.ui.components.EmptyProjects
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.LoadingProjects
import com.sciark.android.ui.components.OutlineRule
import com.sciark.android.ui.components.ProjectCard
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.components.SignalRule
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.Sky

/**
 * 启动页：品牌区、打开/新建入口、最近项目。
 * “打开项目”读取本地项目 JSON，不依赖系统文件权限声明（SAF 只授予所选文件）。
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
    var importError by remember { mutableStateOf<String?>(null) }

    val importLauncher = rememberLauncherForActivityResult<Array<String>, Uri?>(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val content = runCatching {
            context.contentResolver.openInputStream(uri)?.use { input ->
                input.readBytes().toString(Charsets.UTF_8)
            }
        }.getOrNull()
        if (content == null) {
            importError = "读取项目文件失败：无法打开所选文件"
        } else {
            importError = null
            onOpenFile(content)
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        SciArkTopBar(
            eyebrow = "SCIARK · NATIVE",
            title = "研究项目",
            meta = "Android 原生客户端 · M1 里程碑",
            actions = {
                TextButton(onClick = onRefresh, enabled = !launch.loading) {
                    Text(
                        text = if (launch.loading) "同步中" else "刷新",
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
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
            Spacer(Modifier.height(28.dp))
            EyebrowLabel("共享内核 · 本地优先")
            Spacer(Modifier.height(10.dp))
            Text(
                text = "把研究，安放在一处。",
                style = MaterialTheme.typography.displaySmall,
                color = Ink,
            )
            Spacer(Modifier.height(10.dp))
            Text(
                text = "在设备上管理研究问题、阶段与档案；文献、写作与计算随共享内核逐步接入。",
                style = MaterialTheme.typography.bodyMedium,
                color = InkFaint,
            )
            Spacer(Modifier.height(18.dp))
            SignalRule()

            Spacer(Modifier.height(18.dp))
            DemoCoreNotice(coreLabel)

            Spacer(Modifier.height(20.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                BigActionCard(
                    index = "01",
                    title = "打开项目文件",
                    description = "选择本地 .json 项目档案，继续已开始的工作。",
                    accent = Sky,
                    modifier = Modifier.weight(1f),
                ) {
                    importLauncher.launch(
                        arrayOf("application/json", "text/plain", "application/octet-stream"),
                    )
                }
                BigActionCard(
                    index = "02",
                    title = "新建研究项目",
                    description = "填写研究问题、类型与阶段，建立新档案。",
                    accent = Rust,
                    modifier = Modifier.weight(1f),
                ) {
                    onNew()
                }
            }

            val error = importError
            if (error != null) {
                Spacer(Modifier.height(10.dp))
                ErrorNotice(error)
            }

            Spacer(Modifier.height(30.dp))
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
            OutlineRule()
            Spacer(Modifier.height(12.dp))
            Text(
                text = "外观 ${settings.theme} · ${settings.locale} · 内核来源 $coreLabel",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = "Android 客户端不直接读写数据库；项目数据由共享内核持有。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }
    }
}

package com.sciark.android.ui.workspace

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.sciark.android.data.UpdateApkInstaller
import com.sciark.android.data.UpdateCheckResult
import com.sciark.android.data.UpdateDownloadRules
import com.sciark.android.data.UpdateRules
import com.sciark.android.ui.UpdateUiState
import com.sciark.android.ui.components.DetailRow
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.Gold
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import java.io.File

/** 更新设置区块的回调集合，避免页面参数列表继续膨胀。 */
data class UpdateCallbacks(
    val onDraftChange: (String) -> Unit = {},
    val onGithubRepoChange: (String) -> Unit = {},
    val onAutoCheckChange: (Boolean) -> Unit = {},
    val onAutoUpdateChange: (Boolean) -> Unit = {},
    val onSave: () -> Unit = {},
    val onCheck: () -> Unit = {},
    val onDownload: () -> Unit = {},
    val onInstall: () -> Unit = {},
    val onReload: () -> Unit = {},
    val onDismissDownloadError: () -> Unit = {},
    val onDismissInstallError: () -> Unit = {},
    val onDismissAutoCheckNote: () -> Unit = {},
    val onOpenRelease: () -> Unit = {},
)

/**
 * 把已下载并校验通过的更新包交给系统安装器。
 *
 * - 没有可安装文件时返回中文错误；
 * - 用户尚未允许本应用安装未知来源应用时，先跳到系统授权页并返回提示；
 * - 系统没有安装器时返回错误而不是崩溃。
 *
 * 返回值只用于界面兜底展示；状态反馈由调用方通过 Toast/ViewModel 写回。
 */
fun launchUpdateInstall(context: Context, update: UpdateUiState): String? {
    val path = update.downloadedPath?.takeIf { it.isNotBlank() }
        ?: return "尚未下载更新包，请先点「下载更新包」。"
    val apk = File(path)
    if (!apk.isFile) return "更新包文件不存在，请重新下载更新包。"
    if (!UpdateApkInstaller.canInstallPackages(context)) {
        runCatching { context.startActivity(UpdateApkInstaller.unknownSourcesSettingsIntent(context)) }
            .onFailure { failure ->
                return "无法打开系统安装授权页面：${failure.message ?: failure::class.java.simpleName}"
            }
        return "请先在系统设置中允许 SciArk 安装未知应用，返回后再点「安装更新」。"
    }
    return runCatching {
        context.startActivity(UpdateApkInstaller.installIntent(context, apk))
        null
    }.getOrElse { failure ->
        when (failure) {
            is ActivityNotFoundException -> "系统未提供安装器"
            else -> "无法打开系统安装器：${failure.message ?: failure::class.java.simpleName}"
        }
    }
}

/**
 * 界面层安装入口：读取当前已校验的更新包并交给系统安装器，把结果写回 ViewModel。
 *
 * 授权页跳转或安装器缺失时通过 [onToast] 给出中文提示；不会静默安装。
 */
fun startUpdateInstall(
    context: Context,
    viewModel: com.sciark.android.ui.AppViewModel,
    onToast: (String) -> Unit,
) {
    val update = viewModel.state.value.update
    val failure = launchUpdateInstall(context, update)
    if (failure != null) {
        onToast(failure)
        viewModel.reportInstallOutcome(error = failure)
    } else {
        viewModel.reportInstallOutcome(
            error = null,
            notice = "已打开系统安装器，请按系统提示确认安装。",
        )
    }
}

/** 在系统浏览器/其他应用中打开发布页。 */
fun openReleasePage(context: Context, url: String): String? {
    val target = url.trim()
    if (target.isEmpty()) return "发布页地址为空"
    val scheme = runCatching { Uri.parse(target).scheme?.lowercase() }.getOrNull()
    if (scheme != "https" && scheme != "http") return "发布页地址不是有效的 http(s) 链接"
    return runCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(target)))
        null
    }.getOrElse { failure ->
        when (failure) {
            is ActivityNotFoundException -> "没有可打开发布页的应用"
            else -> "无法打开发布页：${failure.message ?: failure::class.java.simpleName}"
        }
    }
}

/** 安装失败/授权提示的 Toast 文案快捷方法，供各入口共用。 */
fun showUpdateToast(context: Context, message: String) {
    runCatching { Toast.makeText(context.applicationContext, message, Toast.LENGTH_LONG).show() }
}

/**
 * 0.24「更新」设置区块。
 *
 * 更新源设置（发布清单地址、GitHub 仓库、启动时自动检查、自动下载并校验）通过共享内核
 * `app.updateSettings` / `app.saveUpdateSettings` 持久化；`app.checkUpdate` 读取发布清单并
 * 比较版本，GitHub 源还会返回直接下载地址与发布页。更新包由客户端通过 HTTPS 下载并校验
 * 大小与 SHA-256，安装由系统安装器确认。
 */
@Composable
internal fun UpdateSettingsSection(
    update: UpdateUiState,
    callbacks: UpdateCallbacks,
) {
    UpdateSettingsSection(
        update = update,
        onDraftChange = callbacks.onDraftChange,
        onGithubRepoChange = callbacks.onGithubRepoChange,
        onAutoCheckChange = callbacks.onAutoCheckChange,
        onAutoUpdateChange = callbacks.onAutoUpdateChange,
        onSave = callbacks.onSave,
        onCheck = callbacks.onCheck,
        onDownload = callbacks.onDownload,
        onInstall = callbacks.onInstall,
        onReload = callbacks.onReload,
        onDismissDownloadError = callbacks.onDismissDownloadError,
        onDismissInstallError = callbacks.onDismissInstallError,
        onDismissAutoCheckNote = callbacks.onDismissAutoCheckNote,
        onOpenRelease = callbacks.onOpenRelease,
    )
}

/** 兼容旧调用点（工作区设置页）的参数列表重载。 */
@Composable
internal fun UpdateSettingsSection(
    update: UpdateUiState,
    onDraftChange: (String) -> Unit,
    onSave: () -> Unit,
    onCheck: () -> Unit,
    onReload: () -> Unit,
    onGithubRepoChange: (String) -> Unit = {},
    onAutoCheckChange: (Boolean) -> Unit = {},
    onAutoUpdateChange: (Boolean) -> Unit = {},
    onDownload: () -> Unit = {},
    onInstall: () -> Unit = {},
    onDismissDownloadError: () -> Unit = {},
    onDismissInstallError: () -> Unit = {},
    onDismissAutoCheckNote: () -> Unit = {},
    onOpenRelease: () -> Unit = {},
) {
    SectionHeader(
        index = "0.24",
        title = "更新",
        description = "通过 GitHub Release 或发布清单检查新版本；下载后校验大小与 SHA-256，再由系统安装器确认安装",
    )
    Spacer(Modifier.height(10.dp))
    SectionCard {
        when {
            update.loading -> {
                NoteLine("正在读取共享内核的更新设置…")
            }

            update.missingCore -> {
                TintedNote(UpdateRules.MISSING_CORE_MESSAGE, RustSoft, Rust)
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = onReload) { Text("重新读取") }
            }

            update.loadError != null -> {
                ErrorNotice(message = update.loadError, title = "更新设置不可用")
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = onReload) { Text("重新读取") }
            }

            else -> {
                UpdateSettingsEditor(
                    update = update,
                    onDraftChange = onDraftChange,
                    onGithubRepoChange = onGithubRepoChange,
                    onAutoCheckChange = onAutoCheckChange,
                    onAutoUpdateChange = onAutoUpdateChange,
                    onSave = onSave,
                    onCheck = onCheck,
                    onReload = onReload,
                )
                Spacer(Modifier.height(8.dp))
                HorizontalDivider(color = LineSoft, modifier = Modifier.padding(vertical = 4.dp))
                UpdateResultBlock(
                    update = update,
                    onCheck = onCheck,
                    onDownload = onDownload,
                    onInstall = onInstall,
                    onDismissDownloadError = onDismissDownloadError,
                    onDismissInstallError = onDismissInstallError,
                    onDismissAutoCheckNote = onDismissAutoCheckNote,
                    onOpenRelease = onOpenRelease,
                )
                Spacer(Modifier.height(8.dp))
                NoteLine(UpdateRules.DOWNLOAD_BOUNDARY_NOTE)
            }
        }
    }
}

@Composable
private fun UpdateSettingsEditor(
    update: UpdateUiState,
    onDraftChange: (String) -> Unit,
    onGithubRepoChange: (String) -> Unit,
    onAutoCheckChange: (Boolean) -> Unit,
    onAutoUpdateChange: (Boolean) -> Unit,
    onSave: () -> Unit,
    onCheck: () -> Unit,
    onReload: () -> Unit,
) {
    DetailRow("已保存仓库", UpdateRules.githubRepoLabel(update.githubRepo))
    DetailRow("已保存地址", update.storedUrl.ifBlank { "未配置" })
    Spacer(Modifier.height(8.dp))

    val repoError = UpdateRules.validateGithubRepo(update.githubRepoDraft)
    OutlinedTextField(
        value = update.githubRepoDraft,
        onValueChange = onGithubRepoChange,
        label = { Text("GitHub 仓库（owner/repo，默认 ${UpdateRules.DEFAULT_GITHUB_REPO}）") },
        placeholder = { Text("CalciumSparks/SciArk；留空表示不配置仓库") },
        singleLine = true,
        isError = repoError != null,
        enabled = !update.saving && !update.savingSettings,
        modifier = Modifier.fillMaxWidth(),
    )
    if (repoError != null) {
        Spacer(Modifier.height(4.dp))
        Text(text = repoError, color = Rust, style = MaterialTheme.typography.bodySmall)
    }
    Spacer(Modifier.height(8.dp))

    val validationError = UpdateRules.validateManifestUrl(update.draft)
    OutlinedTextField(
        value = update.draft,
        onValueChange = onDraftChange,
        label = { Text("发布清单地址（可选，优先于 GitHub 仓库）") },
        placeholder = { Text("https://…/sciark-release.json 或本机绝对路径") },
        singleLine = true,
        isError = validationError != null,
        enabled = !update.saving && !update.savingSettings,
        modifier = Modifier.fillMaxWidth(),
    )
    if (validationError != null) {
        Spacer(Modifier.height(4.dp))
        Text(text = validationError, color = Rust, style = MaterialTheme.typography.bodySmall)
    }
    Spacer(Modifier.height(8.dp))

    ToggleRow(
        title = "启动时自动检查更新",
        hint = "启动后按已配置的更新源检查一次新版本。",
        checked = update.autoCheck,
        enabled = !update.saving && !update.savingSettings,
        onCheckedChange = onAutoCheckChange,
    )
    ToggleRow(
        title = "检查到新版本后自动下载并校验",
        hint = "仅对提供直接下载地址的 GitHub Release 生效；下载后仍由你点「安装更新」并经过系统安装器确认。",
        checked = update.autoUpdate,
        enabled = !update.saving && !update.savingSettings,
        onCheckedChange = onAutoUpdateChange,
    )
    Spacer(Modifier.height(8.dp))

    Row(
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Box(Modifier.weight(1f)) {
            PrimaryActionButton(
                text = if (update.saving || update.savingSettings) "保存中…" else "保存更新设置",
                onClick = onSave,
                enabled = !update.saving && !update.savingSettings && !update.checking,
            )
        }
        OutlinedButton(
            onClick = onCheck,
            modifier = Modifier.weight(1f),
            enabled = !update.checking && !update.saving && !update.savingSettings,
        ) {
            Text(if (update.checking) "检查中…" else "检查更新")
        }
    }
    Row(
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        modifier = Modifier.fillMaxWidth(),
    ) {
        TextButton(onClick = onReload, enabled = !update.checking && !update.saving) {
            Text("重新读取设置")
        }
    }
    update.settingsError?.let {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = it, title = "保存失败")
    }
    update.saveError?.takeIf { it != update.settingsError }?.let {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = it, title = "保存失败")
    }
    update.saveNotice?.let {
        Spacer(Modifier.height(8.dp))
        TintedNote(it, PineSoft, PineDeep)
    }
}

@Composable
private fun ToggleRow(
    title: String,
    hint: String,
    checked: Boolean,
    enabled: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyMedium, color = Muted)
            Text(hint, style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        Spacer(Modifier.width(8.dp))
        Checkbox(
            checked = checked,
            onCheckedChange = onCheckedChange,
            enabled = enabled,
        )
    }
}

/** 检查结果区：来源、状态、版本、通道、Android 资产、下载/安装动作与说明。 */
@Composable
private fun UpdateResultBlock(
    update: UpdateUiState,
    onCheck: () -> Unit,
    onDownload: () -> Unit,
    onInstall: () -> Unit,
    onDismissDownloadError: () -> Unit,
    onDismissInstallError: () -> Unit,
    onDismissAutoCheckNote: () -> Unit,
    onOpenRelease: () -> Unit,
) {
    update.autoCheckNote?.let {
        TintedNote(it, GoldSoft, Gold)
        TextButton(
            onClick = onDismissAutoCheckNote,
            modifier = Modifier.padding(top = 2.dp),
        ) { Text("知道了") }
    }
    update.checkError?.let {
        ErrorNotice(message = it, title = "检查更新失败")
        Spacer(Modifier.height(8.dp))
    }
    val result = update.result
    if (result == null) {
        if (update.checking) {
            NoteLine("正在读取发布清单…")
        } else {
            NoteLine("尚未检查。配置仓库或发布清单地址后点「检查更新」。")
        }
        return
    }
    if (result.available) {
        TintedNote(UpdateRules.statusLabel(true), PineSoft, PineDeep)
    } else {
        TintedNote(UpdateRules.statusLabel(false), GoldSoft, Gold)
    }
    Spacer(Modifier.height(8.dp))
    DetailRow("更新来源", UpdateRules.describeSource(result.source))
    if (!result.sourceNote.isNullOrBlank()) {
        Spacer(Modifier.height(2.dp))
        Text(
            text = "来源说明：${result.sourceNote}",
            color = Muted,
            style = MaterialTheme.typography.bodySmall,
        )
    }
    DetailRow("当前版本", result.current.ifBlank { "—" })
    DetailRow("最新版本", result.latest.ifBlank { "—" })
    DetailRow("通道", result.channel.ifBlank { "—" })
    DetailRow("Android 资产", UpdateRules.assetSummary(result.asset))
    DetailRow("大小", result.asset?.let { UpdateRules.formatBytes(it.bytes) } ?: "—")
    DetailRow("SHA-256", result.asset?.sha256?.ifBlank { "—" } ?: "—")
    DetailRow(
        "检查时间",
        if (result.checkedAt.isBlank()) "—" else formatUpdatedAt(result.checkedAt),
    )
    Spacer(Modifier.height(6.dp))
    Text(
        text = if (result.notes.isBlank()) "发布说明：（无）" else "发布说明：${result.notes}",
        color = Muted,
        style = MaterialTheme.typography.bodySmall,
    )
    Spacer(Modifier.height(10.dp))
    UpdateActionBlock(
        update = update,
        result = result,
        onCheck = onCheck,
        onDownload = onDownload,
        onInstall = onInstall,
        onDismissDownloadError = onDismissDownloadError,
        onDismissInstallError = onDismissInstallError,
        onOpenRelease = onOpenRelease,
    )
}

@Composable
private fun UpdateActionBlock(
    update: UpdateUiState,
    result: UpdateCheckResult,
    onCheck: () -> Unit,
    onDownload: () -> Unit,
    onInstall: () -> Unit,
    onDismissDownloadError: () -> Unit,
    onDismissInstallError: () -> Unit,
    onOpenRelease: () -> Unit,
) {
    val hasDownload = result.available &&
        result.asset != null &&
        !result.downloadUrl.isNullOrBlank()
    val downloaded = update.downloadedPath != null &&
        update.downloadedVersion == result.latest &&
        !update.downloading
    if (update.downloading) {
        LinearProgressIndicator(
            progress = {
                if (update.downloadTotalBytes > 0L) {
                    (update.downloadedBytes.toFloat() / update.downloadTotalBytes.toFloat())
                        .coerceIn(0f, 1f)
                } else {
                    0f
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(6.dp))
        val percent = UpdateDownloadRules.formatPercent(update.downloadedBytes, update.downloadTotalBytes)
        NoteLine(
            "正在下载更新包… ${percent ?: ""} " +
                "(${UpdateRules.formatBytes(update.downloadedBytes)} / ${UpdateRules.formatBytes(update.downloadTotalBytes)})",
        )
        Spacer(Modifier.height(8.dp))
    }
    if (hasDownload && !downloaded) {
        PrimaryActionButton(
            text = when {
                update.downloading -> "下载中…"
                update.downloadedVersion.isEmpty() -> "下载更新包 ${result.latest}".trim()
                else -> "重新下载更新包"
            },
            onClick = onDownload,
            enabled = !update.downloading && !update.checking,
        )
        Spacer(Modifier.height(8.dp))
    }
    if (downloaded) {
        PrimaryActionButton(
            text = "安装更新（系统安装器）",
            onClick = onInstall,
            enabled = !update.downloading,
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(onClick = onDownload, enabled = !update.downloading) {
                Text(if (update.downloading) "下载中…" else "重新下载")
            }
            if (!result.releaseUrl.isNullOrBlank()) {
                OutlinedButton(onClick = onOpenRelease) { Text("打开发布页") }
            }
        }
        Spacer(Modifier.height(8.dp))
    }
    if (result.available && result.asset == null) {
        NoteLine("发布清单没有当前平台的资产条目，请到发布页查看。")
        Spacer(Modifier.height(8.dp))
    }
    if (result.available &&
        result.asset != null &&
        result.downloadUrl.isNullOrBlank() &&
        !result.releaseUrl.isNullOrBlank()
    ) {
        OutlinedButton(onClick = onOpenRelease) { Text("打开发布页") }
        Spacer(Modifier.height(8.dp))
    }
    if (!downloaded && !result.releaseUrl.isNullOrBlank() && !result.available) {
        OutlinedButton(onClick = onOpenRelease) { Text("打开发布页") }
        Spacer(Modifier.height(8.dp))
    }
    update.installNotice?.let {
        TintedNote(it, PineSoft, PineDeep)
        Spacer(Modifier.height(8.dp))
    }
    update.downloadError?.let {
        ErrorNotice(message = it, title = "下载更新包失败")
        TextButton(onClick = onDismissDownloadError) { Text("知道了") }
        Spacer(Modifier.height(6.dp))
    }
    update.installError?.let {
        ErrorNotice(message = it, title = "安装更新未完成")
        TextButton(onClick = onDismissInstallError) { Text("知道了") }
        Spacer(Modifier.height(6.dp))
    }
}

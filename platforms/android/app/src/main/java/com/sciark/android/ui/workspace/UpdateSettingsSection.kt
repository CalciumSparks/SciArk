package com.sciark.android.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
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

/**
 * M5.1「更新」设置区块。
 *
 * 地址通过共享内核 `app.updateSettings` / `app.saveUpdateSettings` 持久化，
 * `app.checkUpdate` 只读取发布清单并比较版本。Android 端不下载、不安装，
 * 结果卡片固定写明这一点。
 */
@Composable
internal fun UpdateSettingsSection(
    update: UpdateUiState,
    onDraftChange: (String) -> Unit,
    onSave: () -> Unit,
    onCheck: () -> Unit,
    onReload: () -> Unit,
) {
    SectionHeader(
        index = "M5.1",
        title = "更新",
        description = "只读发布清单：检查不会下载或安装",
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
                DetailRow("已保存地址", update.storedUrl.ifBlank { "未配置" })
                Spacer(Modifier.height(8.dp))
                val validationError = UpdateRules.validateManifestUrl(update.draft)
                OutlinedTextField(
                    value = update.draft,
                    onValueChange = onDraftChange,
                    label = { Text("发布清单地址") },
                    placeholder = { Text("https://…/sciark-release.json 或本机绝对路径") },
                    singleLine = true,
                    isError = validationError != null,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (validationError != null) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = validationError,
                        color = Rust,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Box(Modifier.weight(1f)) {
                        PrimaryActionButton(
                            text = if (update.saving) "保存中…" else "保存地址",
                            onClick = onSave,
                            enabled = !update.saving && !update.checking,
                        )
                    }
                    OutlinedButton(
                        onClick = onCheck,
                        modifier = Modifier.weight(1f),
                        enabled = !update.checking && !update.saving,
                    ) {
                        Text(if (update.checking) "检查中…" else "检查更新")
                    }
                }
                update.saveError?.let {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = it, title = "保存失败")
                }
                update.saveNotice?.let {
                    Spacer(Modifier.height(8.dp))
                    TintedNote(it, PineSoft, PineDeep)
                }
                HorizontalDivider(color = LineSoft, modifier = Modifier.padding(vertical = 10.dp))
                UpdateResultBlock(update)
                Spacer(Modifier.height(8.dp))
                NoteLine(UpdateRules.NO_AUTO_ACTION_NOTE)
            }
        }
    }
}

/** 检查结果区：状态、版本、通道、Android 资产与说明。 */
@Composable
private fun UpdateResultBlock(update: UpdateUiState) {
    update.checkError?.let {
        ErrorNotice(message = it, title = "检查更新失败")
        Spacer(Modifier.height(8.dp))
    }
    val result = update.result
    if (result == null) {
        if (update.checking) {
            NoteLine("正在读取发布清单…")
        } else {
            NoteLine("尚未检查。保存地址后点「检查更新」。")
        }
        return
    }
    if (result.available) {
        TintedNote(UpdateRules.statusLabel(true), PineSoft, PineDeep)
    } else {
        TintedNote(UpdateRules.statusLabel(false), GoldSoft, Gold)
    }
    Spacer(Modifier.height(8.dp))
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
}

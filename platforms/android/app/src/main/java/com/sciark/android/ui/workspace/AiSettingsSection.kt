package com.sciark.android.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.AiSettingsRules
import com.sciark.android.ui.AiUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/**
 * M4.1「AI」设置区块。
 *
 * 非敏感设置（provider/baseUrl/model/temperature/maxTokens/enabled）通过共享内核
 * `ai.settings` / `ai.saveSettings` 持久化；API Key 只写不显，加密保存在本机 Keystore。
 */
@Composable
internal fun AiSettingsSection(
    ai: AiUiState,
    onEditorChange: (AiSettingsEditor) -> Unit,
    onSave: () -> Unit,
    onReload: () -> Unit,
    onKeyDraftChange: (String) -> Unit,
    onSaveKey: () -> Unit,
    onClearKey: () -> Unit,
    onTest: () -> Unit,
) {
    SectionHeader(
        index = "M4.1",
        title = "AI",
        description = "OpenAI 兼容接口；密钥只保存在本机 Keystore",
    )
    Spacer(Modifier.height(10.dp))
    SectionCard {
        when {
            ai.loading -> {
                NoteLine("正在读取共享内核的 AI 设置…")
            }

            ai.loadError != null -> {
                ErrorNotice(message = ai.loadError, title = "AI 设置不可用")
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = onReload) { Text("重新读取") }
            }

            else -> {
                val editor = ai.editor
                ProviderPicker(editor = editor, onEditorChange = onEditorChange)
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.baseUrl,
                    onValueChange = { onEditorChange(editor.copy(baseUrl = it)) },
                    label = { Text("Base URL") },
                    placeholder = { Text("https://api.deepseek.com/v1") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.model,
                    onValueChange = { onEditorChange(editor.copy(model = it)) },
                    label = { Text("Model") },
                    placeholder = { Text("deepseek-chat") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = editor.temperature,
                        onValueChange = { onEditorChange(editor.copy(temperature = it)) },
                        label = { Text("Temperature") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = editor.maxTokens,
                        onValueChange = { onEditorChange(editor.copy(maxTokens = it)) },
                        label = { Text("Max tokens") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }
                editor.error()?.let { problem ->
                    Spacer(Modifier.height(4.dp))
                    Text(problem, style = MaterialTheme.typography.bodySmall, color = Rust)
                }
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("启用 AI", style = MaterialTheme.typography.bodyMedium, color = Ink)
                        Text(
                            "关闭后「用 AI 细化」不可用；连接测试仍可手动触发。",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                    Switch(
                        checked = editor.enabled,
                        onCheckedChange = { onEditorChange(editor.copy(enabled = it)) },
                    )
                }
                if (ai.saveError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = ai.saveError, title = "设置未保存")
                }
                if (ai.saveNotice != null) {
                    Spacer(Modifier.height(8.dp))
                    TintedNote(text = ai.saveNotice, container = PineSoft, contentColor = PineDeep)
                }
                Spacer(Modifier.height(10.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PrimaryActionButton(
                        text = if (ai.saving) "保存中…" else "保存 AI 设置",
                        onClick = onSave,
                        enabled = !ai.saving,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(onClick = onReload, enabled = !ai.saving) { Text("重新读取") }
                }

                Spacer(Modifier.height(12.dp))
                HorizontalDivider(color = LineSoft)
                Spacer(Modifier.height(10.dp))
                ApiKeyEditor(
                    ai = ai,
                    onKeyDraftChange = onKeyDraftChange,
                    onSaveKey = onSaveKey,
                    onClearKey = onClearKey,
                )

                Spacer(Modifier.height(12.dp))
                HorizontalDivider(color = LineSoft)
                Spacer(Modifier.height(10.dp))
                ConnectionTester(ai = ai, onTest = onTest)
            }
        }
    }
}

@Composable
private fun ProviderPicker(
    editor: AiSettingsEditor,
    onEditorChange: (AiSettingsEditor) -> Unit,
) {
    var expanded by remember { mutableStateOf(false) }
    Text("服务商", style = MaterialTheme.typography.labelMedium, color = Muted)
    Spacer(Modifier.height(4.dp))
    Box {
        OutlinedButton(
            onClick = { expanded = true },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(AiSettingsRules.providerLabel(editor.provider), color = Ink)
            Spacer(Modifier.weight(1f))
            Text("▾", color = Muted)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            AiSettingsRules.PROVIDERS.forEach { provider ->
                DropdownMenuItem(
                    text = { Text(AiSettingsRules.providerLabel(provider)) },
                    onClick = {
                        expanded = false
                        onEditorChange(editor.copy(provider = provider))
                    },
                )
            }
        }
    }
}

@Composable
private fun ApiKeyEditor(
    ai: AiUiState,
    onKeyDraftChange: (String) -> Unit,
    onSaveKey: () -> Unit,
    onClearKey: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text("API Key", style = MaterialTheme.typography.bodyMedium, color = Ink)
        Spacer(Modifier.weight(1f))
        Text(
            text = if (ai.hasKey) "已配置" else "未配置",
            style = MaterialTheme.typography.labelMedium,
            color = if (ai.hasKey) Pine else Rust,
        )
    }
    Spacer(Modifier.height(6.dp))
    OutlinedTextField(
        value = ai.keyDraft,
        onValueChange = onKeyDraftChange,
        label = { Text(if (ai.hasKey) "输入新密钥（可覆盖）" else "粘贴 API Key") },
        placeholder = { Text("只写不显，保存后仅显示「已配置」") },
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        modifier = Modifier.fillMaxWidth(),
    )
    Spacer(Modifier.height(6.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        OutlinedButton(
            onClick = onSaveKey,
            enabled = !ai.keySaving && ai.keyDraft.isNotBlank(),
        ) {
            Text(if (ai.keySaving) "保存中…" else "保存密钥")
        }
        OutlinedButton(
            onClick = onClearKey,
            enabled = !ai.keySaving && ai.hasKey,
        ) {
            Text("清除密钥")
        }
    }
    if (ai.keyError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = ai.keyError, title = "密钥操作失败")
    }
    if (ai.keyNotice != null) {
        Spacer(Modifier.height(8.dp))
        TintedNote(text = ai.keyNotice, container = PineSoft, contentColor = PineDeep)
    }
    Spacer(Modifier.height(6.dp))
    NoteLine(
        "密钥使用 Android Keystore（AES/GCM）加密后写入应用私有存储，" +
            "不会写入共享内核、设置文件或日志；系统密钥库不可用时拒绝保存。",
    )
}

@Composable
private fun ConnectionTester(
    ai: AiUiState,
    onTest: () -> Unit,
) {
    Text("连接测试", style = MaterialTheme.typography.bodyMedium, color = Ink)
    Spacer(Modifier.height(2.dp))
    Text(
        text = "使用已保存的设置与密钥向 {baseUrl}/chat/completions 发送一条测试消息。",
        style = MaterialTheme.typography.bodySmall,
        color = InkFaint,
    )
    Spacer(Modifier.height(8.dp))
    OutlinedButton(onClick = onTest, enabled = !ai.testing) {
        Text(if (ai.testing) "测试中…" else "测试连接")
    }
    ai.test?.let { result ->
        Spacer(Modifier.height(8.dp))
        TintedNote(
            text = "连接成功 · ${result.elapsedMs} ms · 模型 ${result.model} · " +
                "tokens ${result.usage.totalTokens}",
            container = PineSoft,
            contentColor = PineDeep,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "回复片段：${result.reply}",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
            modifier = Modifier.fillMaxWidth(),
        )
    }
    if (ai.testError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = ai.testError, title = "连接测试失败")
    }
    if (!ai.hasKey) {
        Spacer(Modifier.height(6.dp))
        TintedNote(
            text = "尚未配置 API Key；连接测试不会发送任何请求。",
            container = RustSoft,
            contentColor = Rust,
        )
    }
}

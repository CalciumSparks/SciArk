package com.sciark.android.ui.workspace

import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.platform.LocalContext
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
    onKeyDraftChange: (String) -> Unit = {},
    onSaveKey: () -> Unit = {},
    onClearKey: () -> Unit = {},
    onBeginTokenDance: () -> String? = { null },
    onTokenDanceCodeDraftChange: (String) -> Unit = {},
    onExchangeTokenDanceCode: () -> Unit = {},
    onTest: () -> Unit,
) {
    val context = LocalContext.current
    SectionHeader(
        index = "M4.1",
        title = "AI",
        description = "默认使用 TokenDance 的 OpenAI 兼容网关；密钥只保存在本机 Keystore",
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
                TintedNote(
                    "TokenDance 网关：${editor.baseUrl}",
                    PineSoft,
                    PineDeep,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.model,
                    onValueChange = { onEditorChange(editor.copy(model = it)) },
                    label = { Text("TokenDance 模型 ID") },
                    placeholder = { Text(AiSettingsRules.DEFAULT_MODEL) },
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
                TokenDanceConnection(
                    ai = ai,
                    onBeginTokenDance = onBeginTokenDance,
                    onTokenDanceCodeDraftChange = onTokenDanceCodeDraftChange,
                    onExchangeTokenDanceCode = onExchangeTokenDanceCode,
                    onClearKey = onClearKey,
                    onOpenTokenDance = { url ->
                        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                            .onFailure { Toast.makeText(context, "无法打开 TokenDance 授权页面", Toast.LENGTH_LONG).show() }
                    },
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
private fun TokenDanceConnection(
    ai: AiUiState,
    onBeginTokenDance: () -> String?,
    onTokenDanceCodeDraftChange: (String) -> Unit,
    onExchangeTokenDanceCode: () -> Unit,
    onClearKey: () -> Unit,
    onOpenTokenDance: (String) -> Unit,
) {
    Text("TokenDance 授权", style = MaterialTheme.typography.bodyMedium, color = Ink)
    Spacer(Modifier.height(6.dp))
    Text(
        if (ai.hasKey) "已连接 · 密钥加密保存在 Android Keystore。"
        else "连接你的 TokenDance 账户。模型调用费用由你的账户余额承担。",
        style = MaterialTheme.typography.bodySmall,
        color = if (ai.hasKey) Pine else InkFaint,
    )
    Spacer(Modifier.height(8.dp))
    OutlinedButton(onClick = { onBeginTokenDance()?.let(onOpenTokenDance) }, enabled = !ai.tokenDanceBusy) {
        Text(if (ai.tokenDanceBusy) "正在连接…" else if (ai.hasKey) "重新连接 TokenDance" else "连接 TokenDance 账户")
    }
    if (ai.tokenDanceVerifier != null) {
        OutlinedTextField(
            value = ai.tokenDanceCodeDraft,
            onValueChange = onTokenDanceCodeDraftChange,
            label = { Text("TokenDance 授权码") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedButton(
            onClick = onExchangeTokenDanceCode,
            enabled = !ai.tokenDanceBusy && ai.tokenDanceCodeDraft.isNotBlank(),
        ) { Text(if (ai.tokenDanceBusy) "正在安全连接…" else "完成授权") }
    }
    if (ai.hasKey) {
        OutlinedButton(onClick = onClearKey, enabled = !ai.keySaving && !ai.tokenDanceBusy) {
            Text("断开 TokenDance")
        }
    }
    if (ai.keyError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = ai.keyError, title = "TokenDance 连接失败")
    }
    if (ai.keyNotice != null) {
        Spacer(Modifier.height(8.dp))
        TintedNote(text = ai.keyNotice, container = PineSoft, contentColor = PineDeep)
    }
    Spacer(Modifier.height(6.dp))
    NoteLine("授权前会打开 TokenDance 浏览器页面；密钥不会写入共享内核、设置文件或日志。")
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
            TintedNote(
                text = "尚未连接 TokenDance；连接测试不会发送请求。",
                container = RustSoft,
                contentColor = Rust,
            )
        }
}

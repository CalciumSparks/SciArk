package com.sciark.android.ui.companion

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.sciark.android.BuildConfig
import com.sciark.android.data.AiKeyBinding
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.ProviderDefaults
import com.sciark.android.ui.AiUiState
import com.sciark.android.ui.UpdateUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.components.WindowsCompletionNote
import com.sciark.android.ui.components.WindowsOnlyBadge
import com.sciark.android.ui.theme.GoldSoft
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
import com.sciark.android.ui.workspace.UpdateCallbacks
import com.sciark.android.ui.workspace.UpdateSettingsSection
import com.sciark.android.ui.workspace.AiSettingsSection

@Composable
fun ModelsScreen(
    state: CompanionUiState,
    ai: AiUiState,
    coreLabel: String,
    dataDir: String,
    onReloadProfiles: () -> Unit,
    onNewProfile: () -> Unit,
    onEditProfile: (ModelProfile) -> Unit,
    onEditorChange: (ProfileEditorState) -> Unit,
    onCloseEditor: () -> Unit,
    onKindChange: (String) -> Unit,
    onProviderPreset: (String) -> Unit,
    onSaveProfile: () -> Unit,
    onDeleteProfile: (String) -> Unit,
    onSelectChat: (String) -> Unit,
    onSelectKey: (String) -> Unit,
    onClearKey: () -> Unit,
    onBeginTokenDance: () -> Unit,
    onTokenDanceCodeDraftChange: (String) -> Unit,
    onExchangeTokenDanceCode: () -> Unit,
    onBudgetDraftChange: (String) -> Unit,
    onSaveBudget: () -> Unit,
    onReloadUsage: () -> Unit,
    onAiEditorChange: (AiSettingsEditor) -> Unit,
    onAiSave: () -> Unit,
    onAiReload: () -> Unit,
    onAiKeyDraftChange: (String) -> Unit,
    onAiSaveKey: () -> Unit,
    onAiClearKey: () -> Unit,
    onBeginLegacyTokenDance: () -> String?,
    onLegacyTokenDanceCodeDraftChange: (String) -> Unit,
    onExchangeLegacyTokenDanceCode: () -> Unit,
    onAiTest: () -> Unit,
    update: UpdateUiState = UpdateUiState(loading = false),
    updateCallbacks: UpdateCallbacks = UpdateCallbacks(),
) {
    var pendingDelete by remember { mutableStateOf<ModelProfile?>(null) }
    var showLegacyAi by remember { mutableStateOf(false) }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 108.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SectionHeader(
            index = "工具 · 模型与隐私",
            title = "问答模型与密钥",
            description = "聊天模型使用 TokenDance 网关与账户授权，密钥加密保存在系统密钥库；本地 ONNX 嵌入配置不需要网络密钥。Android 仅承担轻量 Copilot 请求，本地模型推理在 Windows 完成。",
        )
        WindowsCompletionNote(
            text = "本地 ONNX 嵌入包与版式 CNN 推理；Android 仅保存和同步非机密配置，不下载或运行本地模型。",
        )
        SectionCard {
            Text("三步连接 TokenDance 账户", style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(4.dp))
            Text(
                "① 点下方「新建聊天配置」：默认名称 TokenDance、类型聊天模型、网关固定，无需改动。\n" +
                    "② 点「保存聊天配置」：保存后页面下方会出现「连接 TokenDance 账户」按钮。\n" +
                    "③ 点「连接 TokenDance 账户」：在浏览器确认授权，把页面显示的授权码粘贴回来并点「完成授权」。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }

        // ── Profiles ────────────────────────────────────────────────────────────────
        SectionHeader(
            index = "第一步",
            title = "新建并保存聊天配置",
            description = "首次使用保持默认设置即可：名称 TokenDance、类型聊天模型、OpenAI 兼容 TokenDance 网关。",
        )
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(onClick = onReloadProfiles, enabled = !state.profilesLoading) {
                Text(if (state.profilesLoading) "读取中…" else "刷新模型配置")
            }
            OutlinedButton(onClick = onNewProfile, enabled = state.profileEditor == null) { Text("新建聊天配置") }
        }
        if (state.profilesError != null) ErrorNotice(
            message = state.profilesError,
            title = "模型配置不可用",
            onRetry = onReloadProfiles,
        )
        if (state.profilesNotice != null) TintedNote(state.profilesNotice, PineSoft, PineDeep)
        if (state.profilesLoading && state.profiles.isEmpty()) {
            SectionCard { Text("正在读取模型配置…", color = InkSoft) }
        }
        if (!state.profilesLoading && state.profiles.isEmpty() && state.profilesError == null) {
            TintedNote(
                "还没有模型配置。点「新建聊天配置」并保存，再到下方「连接 TokenDance 账户」完成授权；密钥通过 OAuth 创建并安全保存在本机，不需要手动填写 API Key。",
                GoldSoft,
                InkSoft,
            )
        }
        state.profiles.forEach { profile ->
            SectionCard {
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(profile.label, style = MaterialTheme.typography.titleSmall, color = Ink)
                        Spacer(Modifier.height(3.dp))
                        Text(
                            "${ModelProfileRules.kindLabel(profile.kind)} · ${ModelProfileRules.transportLabel(profile.transport)}" +
                                if (profile.enabled) "" else " · 已停用",
                            style = MaterialTheme.typography.labelMedium,
                            color = if (profile.enabled) Pine else Rust,
                        )
                    }
                    if (profile.id == state.chatProfileId) {
                        Text("Copilot 使用中", style = MaterialTheme.typography.labelMedium, color = Pine)
                    }
                }
                Spacer(Modifier.height(6.dp))
                if (profile.baseUrl.isNotBlank()) {
                    Text("Base URL：${profile.baseUrl}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                }
                if (profile.kind == "layout") {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        WindowsOnlyBadge()
                        Spacer(Modifier.width(6.dp))
                        Text(
                            "版式 CNN 推理在 Windows 完成；Android 仅同步非机密配置。",
                            style = MaterialTheme.typography.bodySmall,
                            color = Rust,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                Text(
                    "模型：${profile.model}" + (profile.dimensions?.let { " · 维度 $it" } ?: ""),
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                Text(
                    "id ${profile.id.ifBlank { "（未保存）" }} · 密钥绑定 ${AiKeyBinding.describe(profile.id, profile.baseUrl)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (profile.kind == "chat" && profile.enabled) {
                        OutlinedButton(
                            onClick = { onSelectChat(profile.id) },
                            enabled = state.chatProfileId != profile.id,
                        ) { Text("用于 Copilot") }
                    }
                    OutlinedButton(onClick = { onEditProfile(profile) }, enabled = state.profileEditor == null) { Text("编辑") }
                    OutlinedButton(
                        onClick = { pendingDelete = profile },
                        enabled = state.profileBusyId == null && state.profileEditor == null,
                    ) { Text(if (state.profileBusyId == profile.id) "删除中…" else "删除") }
                }
            }
        }

        state.profileEditor?.let { editor ->
            ProfileEditorCard(
                editor = editor,
                onEditorChange = onEditorChange,
                onClose = onCloseEditor,
                onKindChange = onKindChange,
                onProviderPreset = onProviderPreset,
                onSave = onSaveProfile,
            )
        }

        // ── Daily token budget ───────────────────────────────────────────────────────
        SectionHeader(index = "Token 预算", title = "每日用量与上限")
        SectionCard {
            val summary = state.usageSummary
            if (summary != null) {
                Text(
                    "当前每日上限：${AiUsageRules.budgetLimitLabel(summary.budget.dailyTokenLimit)}",
                    style = MaterialTheme.typography.titleSmall,
                    color = Ink,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "今日已用 Token：${summary.budget.usedInWindow}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Ink,
                )
                summary.budget.remaining?.let { remaining ->
                    Spacer(Modifier.height(2.dp))
                    Text(
                        "今日剩余：$remaining",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                    )
                }
                if (summary.budget.windowStart.isNotBlank()) {
                    Text(
                        "统计窗口起点（UTC）：${summary.budget.windowStart}",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
                if (summary.budget.exceeded) {
                    Spacer(Modifier.height(6.dp))
                    TintedNote(
                        AiUsageRules.budgetExceededMessage(
                            summary.budget.usedInWindow,
                            summary.budget.dailyTokenLimit,
                        ),
                        RustSoft,
                        Rust,
                    )
                }
            } else {
                Text(
                    if (state.usageSummaryLoading) "正在读取今日 Token 用量…" else "尚未读取今日 Token 用量",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
            if (state.usageSummaryError != null) {
                Spacer(Modifier.height(8.dp))
                ErrorNotice(
                    message = state.usageSummaryError,
                    title = "用量读取失败",
                    onRetry = onReloadUsage,
                )
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = state.budgetDraft,
                onValueChange = onBudgetDraftChange,
                label = { Text("每日 Token 上限（0 = 不限制，最大 1000000000）") },
                singleLine = true,
                enabled = !state.budgetSaving,
                modifier = Modifier.fillMaxWidth(),
            )
            if (state.budgetError != null) {
                Spacer(Modifier.height(8.dp))
                ErrorNotice(message = state.budgetError, title = "预算未保存")
            }
            if (state.budgetNotice != null) {
                Spacer(Modifier.height(8.dp))
                TintedNote(state.budgetNotice, PineSoft, PineDeep)
            }
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                PrimaryActionButton(
                    text = if (state.budgetSaving) "保存中…" else "保存每日预算",
                    onClick = onSaveBudget,
                    enabled = !state.budgetSaving,
                    modifier = Modifier.weight(1f),
                )
                OutlinedButton(
                    onClick = onReloadUsage,
                    enabled = !state.usageSummaryLoading && !state.budgetSaving,
                ) {
                    Text(if (state.usageSummaryLoading) "刷新中…" else "刷新用量")
                }
            }
        }

        // ── Profile + TokenDance account ───────────────────────────────────────────────
        SectionHeader(index = "第二步", title = "连接 TokenDance 账户")
        val keyProfile = state.profiles.firstOrNull { it.id == state.chatProfileId && it.transport == ModelProfileRules.TRANSPORT_OPENAI }
            ?: state.profiles.firstOrNull { it.kind == ModelProfileRules.KIND_CHAT && it.transport == ModelProfileRules.TRANSPORT_OPENAI }
        if (keyProfile == null) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                TintedNote(
                    "还没有可连接的聊天配置。先点下面按钮新建并保存聊天配置，这里就会出现「连接 TokenDance 账户」按钮。",
                    GoldSoft,
                    InkSoft,
                )
                OutlinedButton(onClick = onNewProfile, enabled = state.profileEditor == null) {
                    Text("新建 TokenDance 聊天配置")
                }
            }
        } else {
            SectionCard {
                Text("当前聊天配置", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(4.dp))
                Text(keyProfile.label, style = MaterialTheme.typography.titleSmall, color = Ink)
                Text("${keyProfile.model} · ${keyProfile.baseUrl}", style = MaterialTheme.typography.bodySmall, color = InkFaint)
                Text(
                    "授权连接按当前聊天模型保存，切换配置后请确认连接状态。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
            SectionCard {
                Text("TokenDance 连接状态", style = MaterialTheme.typography.bodyMedium, color = Ink)
                Spacer(Modifier.height(4.dp))
                Text(
                    if (state.keyBound) "TokenDance 已连接 · 密钥由 Android Keystore 加密保存。"
                    else "尚未连接 TokenDance 账户。",
                    style = MaterialTheme.typography.bodySmall,
                    color = if (state.keyBound) Pine else Rust,
                )
                Spacer(Modifier.height(8.dp))
                TintedNote(
                    "连接后模型调用从你的 TokenDance 账户扣费。SciArk 只在请求时向 TokenDance 网关发送已确认的证据上下文。",
                    PineSoft,
                    PineDeep,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = onBeginTokenDance, enabled = !state.tokenDanceBusy) {
                    Text(if (state.tokenDanceBusy) "正在打开授权…" else if (state.keyBound) "重新连接 TokenDance" else "连接 TokenDance 账户")
                }
                if (state.keyBound) {
                    OutlinedButton(onClick = onClearKey, enabled = !state.keyBusy && !state.tokenDanceBusy) {
                        Text("断开此设备的 TokenDance")
                    }
                }
                if (state.tokenDanceVerifier != null) {
                    OutlinedTextField(
                        value = state.tokenDanceCodeDraft,
                        onValueChange = onTokenDanceCodeDraftChange,
                        label = { Text("授权码") },
                        placeholder = { Text("在浏览器确认后，粘贴 TokenDance 显示的授权码") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedButton(
                        onClick = onExchangeTokenDanceCode,
                        enabled = !state.tokenDanceBusy && state.tokenDanceCodeDraft.isNotBlank(),
                    ) { Text(if (state.tokenDanceBusy) "正在安全连接…" else "完成授权") }
                }
            }
        }

        // ── Legacy AI settings (secondary, kept for campus page refinement) ────────────
        Spacer(Modifier.height(4.dp))
        OutlinedButton(onClick = { showLegacyAi = !showLegacyAi }) {
            Text(if (showLegacyAi) "收起旧版 AI 设置" else "旧版 AI 设置（校园页面细化）")
        }
        if (showLegacyAi) {
            TintedNote(
                "校园页面细化也使用同一 TokenDance 账户授权。",
                GoldSoft,
                InkSoft,
            )
            AiSettingsSection(
                ai = ai,
                onEditorChange = onAiEditorChange,
                onSave = onAiSave,
                onReload = onAiReload,
                onBeginTokenDance = onBeginLegacyTokenDance,
                onTokenDanceCodeDraftChange = onLegacyTokenDanceCodeDraftChange,
                onExchangeTokenDanceCode = onExchangeLegacyTokenDanceCode,
                onTest = onAiTest,
            )
        }

        // ── About ─────────────────────────────────────────────────────────────────────
        SectionHeader(index = "关于", title = "本地客户端")
        SectionCard {
            Text("SciArk Android ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(6.dp))
            Text("内核来源：$coreLabel", style = MaterialTheme.typography.bodySmall, color = InkSoft)
            Text("数据目录：${dataDir.ifBlank { "由共享内核返回" }}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
            Spacer(Modifier.height(6.dp))
            Text(
                "端点策略：仅 HTTPS；localhost / 127.0.0.1 / [::1] 例外允许 http://。客户端在保存配置、发起问答前都会再次校验，AI 响应体上限 1 MiB。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        }

        // ── Update (0.24): GitHub Release / manifest check, verified download, system installer ──
        UpdateSettingsSection(update = update, callbacks = updateCallbacks)
    }

    pendingDelete?.let { profile ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("删除模型配置「${profile.label}」？") },
            text = { Text("将调用 models.profiles.delete 删除该非机密配置。已保存的加密密钥不会被发送到任何服务，也不会自动复用到其他配置。") },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingDelete = null
                        onDeleteProfile(profile.id)
                    },
                ) { Text("删除", color = Rust) }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) { Text("取消") }
            },
        )
    }
}

@Composable
private fun ProfileEditorCard(
    editor: ProfileEditorState,
    onEditorChange: (ProfileEditorState) -> Unit,
    onClose: () -> Unit,
    onKindChange: (String) -> Unit,
    onProviderPreset: (String) -> Unit,
    onSave: () -> Unit,
) {
    SectionCard {
        Text(
            if (editor.id == null) {
                if (editor.kind == ModelProfileRules.KIND_CHAT) "新建聊天配置" else "新建模型配置"
            } else {
                "编辑模型配置"
            },
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
        )
        if (editor.kind == ModelProfileRules.KIND_CHAT) {
            Spacer(Modifier.height(6.dp))
            TintedNote(
                "首次连接 TokenDance 保持默认名称、类型和网关即可，直接点「保存聊天配置」；保存后到页面下方「第二步 · 连接 TokenDance 账户」完成授权。",
                GoldSoft,
                InkSoft,
            )
        }
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = editor.label,
            onValueChange = { onEditorChange(editor.copy(label = it)) },
            label = { Text("显示名称（1..80 字）") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Text("类型", style = MaterialTheme.typography.labelMedium, color = Muted)
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            ModelProfileRules.kinds.forEach { kind ->
                SelectChip(selected = editor.kind == kind, label = ModelProfileRules.kindLabel(kind)) {
                    onKindChange(kind)
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        Text("传输", style = MaterialTheme.typography.labelMedium, color = Muted)
        Spacer(Modifier.height(4.dp))
        if (editor.kind == ModelProfileRules.KIND_CHAT || editor.kind == ModelProfileRules.KIND_LAYOUT) {
            Text(
                if (editor.kind == ModelProfileRules.KIND_CHAT) "OpenAI 兼容（chat 固定）" else "本地 ONNX（layout 固定；推理在 Windows 完成）",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ModelProfileRules.transports.forEach { transport ->
                    SelectChip(
                        selected = editor.transport == transport,
                        label = ModelProfileRules.transportLabel(transport),
                    ) {
                        onEditorChange(
                            editor.copy(
                                transport = transport,
                                baseUrl = if (transport == ModelProfileRules.TRANSPORT_LOCAL) "" else editor.baseUrl,
                            ),
                        )
                    }
                }
            }
        }

        if (editor.transport == ModelProfileRules.TRANSPORT_OPENAI) {
            Spacer(Modifier.height(10.dp))
            Text(
                "问答请求固定使用 TokenDance 网关；授权密钥在保存配置后通过浏览器连接。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
            OutlinedTextField(
                value = editor.baseUrl,
                onValueChange = { onEditorChange(editor.copy(baseUrl = it)) },
                label = { Text("TokenDance 网关") },
                readOnly = true,
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        } else if (editor.kind != ModelProfileRules.KIND_LAYOUT) {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = editor.baseUrl,
                onValueChange = { onEditorChange(editor.copy(baseUrl = it)) },
                label = { Text("Base URL（本地 ONNX 可留空）") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        } else {
            Spacer(Modifier.height(8.dp))
            WindowsCompletionNote("版式 CNN 只在 Windows 运行；Android 仅保存非机密配置，不下载或运行本地模型。")
        }
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = editor.model,
            onValueChange = { onEditorChange(editor.copy(model = it)) },
            label = { Text("模型名（1..160 字）") },
                placeholder = { Text("deepseek-flash-latest") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        if (editor.kind == ModelProfileRules.KIND_EMBEDDING || editor.kind == ModelProfileRules.KIND_RERANK) {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = editor.dimensions,
                onValueChange = { onEditorChange(editor.copy(dimensions = it)) },
                label = { Text("向量维度（可选，1..4096）") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text("启用此配置", style = MaterialTheme.typography.bodyMedium, color = Ink)
                Text(
                    "停用的配置不会出现在 Copilot 模型选择中。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
            Switch(
                checked = editor.enabled,
                onCheckedChange = { onEditorChange(editor.copy(enabled = it)) },
            )
        }
        if (editor.error != null) {
            Spacer(Modifier.height(8.dp))
            ErrorNotice(message = editor.error, title = "模型配置未保存")
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            PrimaryActionButton(
                text = when {
                    editor.saving -> "保存中…"
                    editor.kind == ModelProfileRules.KIND_CHAT -> "保存聊天配置"
                    else -> "保存模型配置"
                },
                onClick = onSave,
                enabled = !editor.saving,
                modifier = Modifier.weight(1f),
            )
            OutlinedButton(onClick = onClose, enabled = !editor.saving) { Text("取消") }
        }
    }
}

package com.sciark.android.ui.companion

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.sciark.android.BuildConfig
import com.sciark.android.data.AiKeyBinding
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.ByokPresets
import com.sciark.android.data.ModelListRules
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ModelProfileRules
import com.sciark.android.data.ProviderDefaults
import com.sciark.android.data.TokenDanceOAuth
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
    onKeyDraftChange: (String) -> Unit = {},
    onSaveKey: () -> Unit = {},
    onTestProfile: (String) -> Unit = {},
    onApplyByokPreset: (String) -> Unit = {},
    onNewByokProfile: () -> Unit = {},
    onNewLocalCliProfile: () -> Unit = {},
    onFetchModels: () -> Unit = {},
    onSelectModel: (String) -> Unit = {},
    onApiKeyDraftChange: (String) -> Unit = {},
    onModelFilterChange: (String) -> Unit = {},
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
            description = "聊天模型可选：TokenDance 账户授权、BYOK（自填 API Key 直连服务商，费用由服务商收取）、本地 CLI（Claude Code / Codex，仅 Windows 本机运行，按 Agent 订阅或 API 计费）。三者均无需强制 TokenDance 账号；密钥加密保存在本机 Keystore；本地 ONNX 推理在 Windows 完成。",
        )
        WindowsCompletionNote(
            text = "本地 ONNX 嵌入包与版式 CNN 推理；Android 仅保存和同步非机密配置，不下载或运行本地模型。",
        )
        SectionCard {
            Text("三种连接方式（可选）", style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(4.dp))
            Text(
                "• TokenDance 账户：浏览器授权，从 TokenDance 余额扣费；无需手动填写 API Key。\n" +
                    "• BYOK：无需 TokenDance 账号，填入 API Key、接口地址与模型并测试连接；费用由模型服务商收取，不消耗 TokenDance 额度。\n" +
                    "• 本地 CLI：无需 TokenDance 账号，需要本机已安装并登录 Claude Code / Codex，仅在 Windows 运行；费用按 Agent 订阅或 API 照常计费。",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        }

        // ── Profiles ────────────────────────────────────────────────────────────────
        SectionHeader(
            index = "第一步",
            title = "新建并保存聊天配置",
            description = "首次使用保持默认设置即可：名称 TokenDance、类型聊天模型、TokenDance 网关；也可以新建 BYOK（自填 API Key）或本地 CLI（仅 Windows）配置。",
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OutlinedButton(onClick = onReloadProfiles, enabled = !state.profilesLoading) {
                Text(if (state.profilesLoading) "读取中…" else "刷新模型配置")
            }
            OutlinedButton(onClick = onNewProfile, enabled = state.profileEditor == null) { Text("新建 TokenDance 配置") }
            OutlinedButton(onClick = onNewByokProfile, enabled = state.profileEditor == null) { Text("新建 BYOK 配置") }
            OutlinedButton(onClick = onNewLocalCliProfile, enabled = state.profileEditor == null) { Text("新建本地 CLI 配置") }
        }
        if (state.profilesError != null) ErrorNotice(
            message = state.profilesError.orEmpty(),
            title = "模型配置不可用",
            onRetry = onReloadProfiles,
        )
        if (state.profilesNotice != null) TintedNote(state.profilesNotice.orEmpty(), PineSoft, PineDeep)
        if (state.profilesLoading && state.profiles.isEmpty()) {
            SectionCard { Text("正在读取模型配置…", color = InkSoft) }
        }
        if (!state.profilesLoading && state.profiles.isEmpty() && state.profilesError == null) {
            TintedNote(
                "还没有模型配置。可点「新建 TokenDance 配置」保存后到下方「模型连接与密钥」完成授权；也可以点「新建 BYOK 配置」自填 API Key，或「新建本地 CLI 配置」（仅 Windows 运行）。",
                GoldSoft,
                InkSoft,
            )
        }
        state.profiles.forEach { profile ->
            SectionCard {
                val isCli = ModelProfileRules.isLocalCli(profile)
                val isByok = ModelProfileRules.isByok(profile)
                val isRunnableChat = profile.kind == ModelProfileRules.KIND_CHAT &&
                    ModelProfileRules.canRunOnAndroid(profile)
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
                        Text(
                            if (isCli) "Copilot 使用中（仅 Windows）" else "Copilot 使用中",
                            style = MaterialTheme.typography.labelMedium,
                            color = if (isCli) Rust else Pine,
                        )
                    }
                }
                Spacer(Modifier.height(6.dp))
                if (profile.baseUrl.isNotBlank()) {
                    Text("Base URL：${profile.baseUrl}", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                }
                if (isCli) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        WindowsOnlyBadge(text = "仅 Windows 运行")
                        Spacer(Modifier.width(6.dp))
                        Text(
                            ModelProfileRules.WINDOWS_ONLY_CLI_NOTE,
                            style = MaterialTheme.typography.bodySmall,
                            color = Rust,
                            modifier = Modifier.weight(1f),
                        )
                    }
                    Text(
                        "Agent：${ModelProfileRules.cliAgentLabel(profile.cliAgent)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                    )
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
                if (isByok) {
                    Text(
                        "BYOK · 无需 TokenDance 账号；费用由服务商收取，不消耗 TokenDance 额度。",
                        style = MaterialTheme.typography.bodySmall,
                        color = Pine,
                    )
                }
                Text(
                    "模型：" + profile.model.ifBlank { if (isCli) "Agent 默认" else "（未填写）" } +
                        (profile.dimensions?.let { " · 维度 $it" } ?: ""),
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                if (!isCli) {
                    Text(
                        "id ${profile.id.ifBlank { "（未保存）" }} · 密钥绑定 ${AiKeyBinding.describe(profile.id, profile.baseUrl)}" +
                            if (profile.id == state.keyProfileId) {
                                if (state.keyBound) " · 已保存 API Key" else " · 尚未保存 API Key"
                            } else {
                                ""
                            },
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                } else {
                    Text(
                        "id ${profile.id.ifBlank { "（未保存）" }} · 本地 CLI 不使用 API Key",
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (isRunnableChat && profile.enabled) {
                        OutlinedButton(
                            onClick = { onSelectChat(profile.id) },
                            enabled = state.chatProfileId != profile.id,
                        ) { Text("用于 Copilot") }
                    } else if (profile.kind == "chat" && profile.enabled && isCli) {
                        OutlinedButton(onClick = {}, enabled = false) { Text("仅 Windows 可用") }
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
                onApplyByokPreset = onApplyByokPreset,
                onSave = onSaveProfile,
                onFetchModels = onFetchModels,
                onSelectModel = onSelectModel,
                onApiKeyDraftChange = onApiKeyDraftChange,
                onModelFilterChange = onModelFilterChange,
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
                    message = state.usageSummaryError.orEmpty(),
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
                ErrorNotice(message = state.budgetError.orEmpty(), title = "预算未保存")
            }
            if (state.budgetNotice != null) {
                Spacer(Modifier.height(8.dp))
                TintedNote(state.budgetNotice.orEmpty(), PineSoft, PineDeep)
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

        // ── Profile connection + key: TokenDance OAuth / BYOK API Key / local CLI info ──
        SectionHeader(
            index = "第二步",
            title = "模型连接与密钥",
            description = "TokenDance 通过浏览器授权；BYOK 在下方填写 API Key 并测试连接；本地 CLI 只在本机 Windows 运行，Android 仅显示配置。",
        )
        val keyProfile = ProfileSelectionRules.keyChatProfile(state.profiles, state.chatProfileId)
        if (keyProfile == null) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                TintedNote(
                    "还没有聊天配置。先点下面按钮新建并保存聊天配置（TokenDance、BYOK 或本地 CLI），这里就会出现对应的连接与密钥设置。",
                    GoldSoft,
                    InkSoft,
                )
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(onClick = onNewProfile, enabled = state.profileEditor == null) {
                        Text("新建 TokenDance 聊天配置")
                    }
                    OutlinedButton(onClick = onNewByokProfile, enabled = state.profileEditor == null) {
                        Text("新建 BYOK 配置")
                    }
                    OutlinedButton(onClick = onNewLocalCliProfile, enabled = state.profileEditor == null) {
                        Text("新建本地 CLI 配置")
                    }
                }
            }
        } else {
            SectionCard {
                Text("当前聊天配置", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(4.dp))
                Text(keyProfile.label, style = MaterialTheme.typography.titleSmall, color = Ink)
                Text(
                    "${ModelProfileRules.kindLabel(keyProfile.kind)} · ${ModelProfileRules.transportLabel(keyProfile.transport)} · " +
                        if (keyProfile.kind == ModelProfileRules.KIND_CHAT) {
                            "模型 ${keyProfile.model.ifBlank { if (ModelProfileRules.isLocalCli(keyProfile)) "Agent 默认" else "（未填写）" }}"
                        } else {
                            "模型 ${keyProfile.model}"
                        },
                    style = MaterialTheme.typography.bodySmall, color = InkFaint,
                )
                if (ModelProfileRules.isLocalCli(keyProfile)) {
                    Text(
                        "Agent：${ModelProfileRules.cliAgentLabel(keyProfile.cliAgent)} · 仅 Windows 本机运行",
                        style = MaterialTheme.typography.bodySmall,
                        color = Rust,
                    )
                } else if (keyProfile.baseUrl.isNotBlank()) {
                    Text(keyProfile.baseUrl, style = MaterialTheme.typography.bodySmall, color = InkFaint)
                }
            }
            when {
                ModelProfileRules.isLocalCli(keyProfile) -> {
                    SectionCard {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            WindowsOnlyBadge(text = "仅 Windows 运行")
                            Spacer(Modifier.width(6.dp))
                            Text("本地 CLI（Claude Code / Codex）", style = MaterialTheme.typography.bodyMedium, color = Ink)
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "本地 CLI（Claude Code / Codex）仅在本机 Windows 运行；Android 仅保留配置显示，不调用 CLI。无需 TokenDance 账号；需要本机已安装并登录 Agent，费用按 Agent 订阅或 API 照常计费。",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkSoft,
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            "Agent：${ModelProfileRules.cliAgentLabel(keyProfile.cliAgent)} · 模型覆盖：" +
                                keyProfile.model.ifBlank { "Agent 默认" },
                            style = MaterialTheme.typography.bodySmall,
                            color = InkSoft,
                        )
                    }
                }
                ModelProfileRules.isByok(keyProfile) -> {
                    SectionCard {
                        Text("BYOK 连接与密钥", style = MaterialTheme.typography.bodyMedium, color = Ink)
                        Spacer(Modifier.height(4.dp))
                        Text(
                            if (state.keyBound) "已保存 API Key（Android Keystore，仅绑定此 profile + origin）。"
                            else "尚未保存 API Key。",
                            style = MaterialTheme.typography.bodySmall,
                            color = if (state.keyBound) Pine else Rust,
                        )
                        Spacer(Modifier.height(8.dp))
                        TintedNote(
                            "BYOK：无需 TokenDance 账号；费用由模型服务商收取，不消耗 TokenDance 额度。SciArk 只把已确认的证据上下文发送到你填写的接口地址。",
                            PineSoft,
                            PineDeep,
                        )
                        Spacer(Modifier.height(8.dp))
                        OutlinedTextField(
                            value = state.keyDraft,
                            onValueChange = onKeyDraftChange,
                            label = { Text("API Key（只写不显示）") },
                            singleLine = true,
                            enabled = !state.keyBusy,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(8.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedButton(
                                onClick = onSaveKey,
                                enabled = !state.keyBusy && !state.tokenDanceBusy && state.keyDraft.isNotBlank(),
                            ) { Text(if (state.keyBusy) "保存中…" else "保存 API Key") }
                            OutlinedButton(
                                onClick = { onTestProfile(keyProfile.id) },
                                enabled = state.keyBound && state.profileTestingId == null && !state.keyBusy,
                            ) { Text(if (state.profileTestingId == keyProfile.id) "测试中…" else "测试连接") }
                            if (state.keyBound) {
                                OutlinedButton(
                                    onClick = onClearKey,
                                    enabled = !state.keyBusy && state.profileTestingId == null,
                                ) { Text("清除 API Key") }
                            }
                        }
                        KeyFeedback(
                            keyError = state.keyError,
                            keyNotice = state.keyNotice,
                            testError = state.profileTestError,
                            testNotice = state.profileTestNotice,
                        )
                    }
                }
                else -> {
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
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedButton(onClick = onBeginTokenDance, enabled = !state.tokenDanceBusy) {
                                Text(if (state.tokenDanceBusy) "正在打开授权…" else if (state.keyBound) "重新连接 TokenDance" else "连接 TokenDance 账户")
                            }
                            OutlinedButton(
                                onClick = { onTestProfile(keyProfile.id) },
                                enabled = state.keyBound && state.profileTestingId == null && !state.tokenDanceBusy && !state.keyBusy,
                            ) { Text(if (state.profileTestingId == keyProfile.id) "测试中…" else "测试连接") }
                            if (state.keyBound) {
                                OutlinedButton(onClick = onClearKey, enabled = !state.keyBusy && !state.tokenDanceBusy) {
                                    Text("断开此设备的 TokenDance")
                                }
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
                        KeyFeedback(
                            keyError = state.keyError,
                            keyNotice = state.keyNotice,
                            testError = state.profileTestError,
                            testNotice = state.profileTestNotice,
                        )
                    }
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

/** Model-list fetch feedback plus the filterable chip list; tapping a chip fills the model ID. */
@Composable
private fun ModelListFeedback(
    editor: ProfileEditorState,
    onSelectModel: (String) -> Unit,
    onModelFilterChange: (String) -> Unit,
) {
    if (editor.modelsError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = editor.modelsError.orEmpty(), title = "模型列表")
    }
    if (editor.modelsNotice != null) {
        Spacer(Modifier.height(8.dp))
        TintedNote(editor.modelsNotice.orEmpty(), PineSoft, PineDeep)
    }
    if (editor.availableModels.isNotEmpty()) {
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = editor.modelFilter,
            onValueChange = onModelFilterChange,
            label = { Text("筛选模型 ID（不区分大小写）") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        val filtered = ModelListRules.filterModels(editor.availableModels, editor.modelFilter)
        val total = ModelListRules.filteredCount(editor.availableModels, editor.modelFilter)
        Spacer(Modifier.height(6.dp))
        if (filtered.isEmpty()) {
            Text(
                ModelListRules.EMPTY_FILTER_NOTE,
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        } else {
            if (total > filtered.size) {
                Text(
                    ModelListRules.truncatedNote(),
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
                Spacer(Modifier.height(4.dp))
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 240.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                filtered.forEach { id ->
                    SelectChip(
                        selected = editor.model.trim() == id,
                        label = id,
                    ) { onSelectModel(id) }
                }
            }
        }
    }
}

/** Shared feedback lines for the "第二步" key/connection card (key + explicit test result). */
@Composable
private fun KeyFeedback(
    keyError: String?,
    keyNotice: String?,
    testError: String?,
    testNotice: String?,
) {
    if (keyError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = keyError, title = "模型连接失败")
    }
    if (keyNotice != null) {
        Spacer(Modifier.height(8.dp))
        TintedNote(keyNotice, PineSoft, PineDeep)
    }
    if (testError != null) {
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = testError, title = "连接测试未通过")
    }
    if (testNotice != null) {
        Spacer(Modifier.height(8.dp))
        TintedNote(testNotice, PineSoft, PineDeep)
    }
}

/** Pure editor transition when the user taps a transport chip; keeps chat/BYOK/CLI/ONNX drafts valid. */
internal fun applyEditorTransport(editor: ProfileEditorState, transport: String): ProfileEditorState {
    val next = editor.copy(transport = transport, error = null).withoutModelList()
    val keepByokKey = editor.transport == ModelProfileRules.TRANSPORT_BYOK && transport == ModelProfileRules.TRANSPORT_BYOK
    val withKey = if (keepByokKey) next else next.copy(apiKeyDraft = "")
    val isChat = editor.kind == ModelProfileRules.KIND_CHAT
    return when (transport) {
        ModelProfileRules.TRANSPORT_OPENAI -> {
            val preset = ProviderDefaults.forProvider("tokendance")
            val fromOther = editor.transport == ModelProfileRules.TRANSPORT_BYOK ||
                editor.transport == ModelProfileRules.TRANSPORT_LOCAL_CLI
            withKey.copy(
                baseUrl = if (fromOther || next.baseUrl.isBlank()) preset?.baseUrl.orEmpty() else next.baseUrl,
                model = if (isChat) next.model.ifBlank { preset?.model.orEmpty() } else next.model,
                cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT,
            )
        }
        ModelProfileRules.TRANSPORT_BYOK -> withKey.copy(
            baseUrl = if (editor.transport == ModelProfileRules.TRANSPORT_OPENAI ||
                editor.transport == ModelProfileRules.TRANSPORT_LOCAL_CLI
            ) {
                ""
            } else {
                editor.baseUrl
            },
            model = if (editor.transport == ModelProfileRules.TRANSPORT_OPENAI ||
                editor.transport == ModelProfileRules.TRANSPORT_LOCAL_CLI
            ) {
                ""
            } else {
                editor.model
            },
            cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT,
        )
        ModelProfileRules.TRANSPORT_LOCAL_CLI -> withKey.copy(
            baseUrl = "",
            model = "",
            dimensions = "",
            cliAgent = editor.cliAgent.ifBlank { ModelProfileRules.CLI_AGENT_DEFAULT },
        )
        else -> withKey.copy(
            baseUrl = "",
            cliAgent = ModelProfileRules.CLI_AGENT_DEFAULT,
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
    onApplyByokPreset: (String) -> Unit,
    onSave: () -> Unit,
    onFetchModels: () -> Unit,
    onSelectModel: (String) -> Unit,
    onApiKeyDraftChange: (String) -> Unit,
    onModelFilterChange: (String) -> Unit,
) {
    val isChat = editor.kind == ModelProfileRules.KIND_CHAT
    val isLayout = editor.kind == ModelProfileRules.KIND_LAYOUT
    val isLocalCli = editor.transport == ModelProfileRules.TRANSPORT_LOCAL_CLI
    val isByok = editor.transport == ModelProfileRules.TRANSPORT_BYOK
    val isOnnxTransport = editor.transport == ModelProfileRules.TRANSPORT_LOCAL
    SectionCard {
        Text(
            if (editor.id == null) {
                if (isChat) "新建聊天配置" else "新建模型配置"
            } else {
                "编辑模型配置"
            },
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
        )
        if (isChat && !isByok && !isLocalCli) {
            Spacer(Modifier.height(6.dp))
            TintedNote(
                "首次连接 TokenDance 保持默认名称、类型和网关即可，直接点「保存聊天配置」；保存后到页面下方「第二步 · 模型连接与密钥」完成授权。也可以改选 BYOK（自填 API Key）或本地 CLI（仅 Windows 运行）。",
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
        if (isLayout) {
            Text(
                "本地 ONNX（layout 固定；推理在 Windows 完成）",
                style = MaterialTheme.typography.bodySmall,
                color = InkSoft,
            )
        } else {
            val available = if (isChat) ModelProfileRules.chatTransports else ModelProfileRules.embeddingTransports
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                available.forEach { transport ->
                    SelectChip(
                        selected = editor.transport == transport,
                        label = ModelProfileRules.transportChipLabel(transport),
                    ) {
                        if (editor.transport != transport) {
                            onEditorChange(applyEditorTransport(editor, transport))
                        }
                    }
                }
            }
        }

        when {
            editor.transport == ModelProfileRules.TRANSPORT_OPENAI -> {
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
            }
            isByok -> {
                Spacer(Modifier.height(10.dp))
                TintedNote(
                    "BYOK：无需 TokenDance 账号；密钥与配置保存在本机，费用由服务商收取，不消耗 TokenDance 额度。可先填写 API Key（只写不显示）直接拉取模型列表；保存配置时 API Key 会一并加密保存。SciArk 只向此接口地址发送已确认的证据上下文。",
                    PineSoft,
                    PineDeep,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.baseUrl,
                    onValueChange = { onEditorChange(editor.copy(baseUrl = it)) },
                    label = { Text("接口地址（OpenAI 兼容，如 https://api.openai.com/v1）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ByokPresets.presets.forEach { preset ->
                        SelectChip(
                            selected = editor.baseUrl.trim() == preset.baseUrl && preset.baseUrl.isNotBlank(),
                            label = preset.label,
                        ) {
                            onApplyByokPreset(preset.id)
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.apiKeyDraft,
                    onValueChange = onApiKeyDraftChange,
                    label = { Text("API Key（只写不显示，可填写后直接拉取模型列表）") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                    enabled = !editor.saving,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "API Key 仅在本机 Android Keystore 中加密保存，只绑定此配置与接口 origin；不写入内核，也不随配置同步。留空则在保存后到下方「第二步」填写。",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
            }
            isLocalCli -> {
                Spacer(Modifier.height(10.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    WindowsOnlyBadge(text = "仅 Windows 运行")
                    Spacer(Modifier.width(6.dp))
                    Text("本地 CLI（Claude Code / Codex）", style = MaterialTheme.typography.bodyMedium, color = Ink)
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    "本地 CLI 只在本机 Windows 运行；无需 TokenDance 账号；需要本机已安装并登录 Agent，费用按 Agent 订阅或 API 照常计费。Android 仅同步非机密配置，不调用 CLI。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                Spacer(Modifier.height(8.dp))
                Text("Agent", style = MaterialTheme.typography.labelMedium, color = Muted)
                Spacer(Modifier.height(4.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SelectChip(
                        selected = editor.cliAgent.trim().lowercase() == ModelProfileRules.CLI_AGENT_CLAUDE,
                        label = "Claude Code",
                    ) {
                        onEditorChange(editor.copy(cliAgent = ModelProfileRules.CLI_AGENT_CLAUDE, error = null))
                    }
                    SelectChip(
                        selected = editor.cliAgent.trim().lowercase() == ModelProfileRules.CLI_AGENT_CODEX,
                        label = "Codex CLI",
                    ) {
                        onEditorChange(editor.copy(cliAgent = ModelProfileRules.CLI_AGENT_CODEX, error = null))
                    }
                }
            }
            isOnnxTransport && !isLayout -> {
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = editor.baseUrl,
                    onValueChange = { onEditorChange(editor.copy(baseUrl = it)) },
                    label = { Text("Base URL（本地 ONNX 可留空）") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            isLayout -> {
                Spacer(Modifier.height(8.dp))
                WindowsCompletionNote("版式 CNN 只在 Windows 运行；Android 仅保存非机密配置，不下载或运行本地模型。")
            }
        }

        val supportsModelList = editor.canFetchModels
        if (!isLocalCli) {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = editor.model,
                onValueChange = { onEditorChange(editor.copy(model = it)) },
                label = {
                    Text(
                        when {
                            isByok -> "模型（如 gpt-4o-mini / deepseek-chat）"
                            isOnnxTransport -> "模型名（1..160 字）"
                            else -> "模型名（1..160 字）"
                        },
                    )
                },
                placeholder = {
                    Text(
                        when {
                            isByok -> "gpt-4o-mini / deepseek-chat"
                            isOnnxTransport -> "bge-m3"
                            else -> "deepseek-flash-latest"
                        },
                    )
                },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (supportsModelList) {
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = onFetchModels,
                        enabled = !editor.modelsLoading && !editor.saving,
                    ) {
                        Text(if (editor.modelsLoading) "拉取中…" else "拉取模型列表")
                    }
                    if (editor.availableModels.isNotEmpty() && editor.modelsSource.isNotBlank()) {
                        Text(
                            "来源：${editor.modelsSource}/models",
                            style = MaterialTheme.typography.labelSmall,
                            color = InkFaint,
                        )
                    }
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    if (isByok) {
                        "从 OpenAI 兼容接口的 GET {接口地址}/models 拉取模型列表：使用上方填写的 API Key，或已保存到当前配置（同一接口地址）的密钥；只读不发送任何项目内容。"
                    } else {
                        "从 TokenDance 网关的 GET {网关}/models 拉取模型列表：需要先在下方「第二步」连接 TokenDance 账户并保存密钥；只读不发送任何项目内容。"
                    },
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
                ModelListFeedback(
                    editor = editor,
                    onSelectModel = onSelectModel,
                    onModelFilterChange = onModelFilterChange,
                )
            }
        } else {
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = editor.model,
                onValueChange = { onEditorChange(editor.copy(model = it)) },
                label = { Text("模型覆盖（可选，留空使用 Agent 默认）") },
                placeholder = { Text("留空") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (!isLocalCli && (editor.kind == ModelProfileRules.KIND_EMBEDDING || editor.kind == ModelProfileRules.KIND_RERANK)) {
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
            ErrorNotice(message = editor.error.orEmpty(), title = "模型配置未保存")
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            PrimaryActionButton(
                text = when {
                    editor.saving -> "保存中…"
                    isLocalCli -> "保存本地 CLI 配置"
                    isByok -> "保存 BYOK 配置"
                    isChat -> "保存聊天配置"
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

package com.sciark.android.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.LanAuditEvent
import com.sciark.android.data.LanGrantView
import com.sciark.android.data.LanPeer
import com.sciark.android.ui.LanUiState
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.SignalSoft
import com.sciark.android.ui.theme.SkySoft

/** M4.3 协作页的全部动作；由 `App.kt` 一次性接好，屏幕本身无状态。 */
data class LanCallbacks(
    val onLoad: () -> Unit,
    val onSaveIdentity: (String) -> Unit,
    val onSaveAccount: (String, String) -> Unit,
    val onClearAccount: () -> Unit,
    val onRefreshDiscovery: () -> Unit,
    val onStartDiscovery: () -> Unit,
    val onStopDiscovery: () -> Unit,
    val onJoin: (LanPeer) -> Unit,
    val onCloseJoin: () -> Unit,
    val onJoinCodeChange: (String) -> Unit,
    val onConfirmJoin: () -> Unit,
    val onOpenSummary: (String) -> Unit,
    val onCloseSummary: () -> Unit,
    val onRetrySummary: () -> Unit,
    val onRevoke: (String) -> Unit,
)

/**
 * M4.3 局域网协作（Android 只读）。
 *
 * 发现同网段桌面端 → 输入桌面端显示的 8 位加入码换取只读授权 → 用 HMAC 签名
 * 读取项目摘要。托管、邀请生成与所有权转让在 UI 上明确标成桌面端专属。
 */
@Composable
fun LanScreen(lan: LanUiState, coreLabel: String, callbacks: LanCallbacks) {
    LaunchedEffect(Unit) { callbacks.onLoad() }
    DisposableEffect(Unit) {
        callbacks.onStartDiscovery()
        onDispose { callbacks.onStopDiscovery() }
    }

    SectionHeader(
        index = "M4.3",
        title = "局域网协作",
        description = "发现桌面端、凭加入码换取只读授权，并读取项目摘要",
    )
    Spacer(Modifier.height(10.dp))
    TintedNote(
        text = "只读协作：Android 只能发现、加入并读取摘要；托管项目、生成加入码与转让所有权只在桌面端。",
        container = SkySoft,
        contentColor = PineDeep,
    )
    if (!lan.coreSupportsLan) {
        Spacer(Modifier.height(8.dp))
        TintedNote(
            text = "共享内核（$coreLabel）还没有 lan.* 接口：本页先用本机缓存展示身份；加入与摘要需要 0.14.0 内核。",
            container = GoldSoft,
            contentColor = InkSoft,
        )
    }
    lan.error?.let { message ->
        Spacer(Modifier.height(8.dp))
        ErrorNotice(message = message, title = "LAN 不可用", onRetry = { callbacks.onLoad() })
    }

    Spacer(Modifier.height(16.dp))
    IdentitySection(lan = lan, callbacks = callbacks)

    Spacer(Modifier.height(16.dp))
    DiscoverySection(lan = lan, callbacks = callbacks)

    Spacer(Modifier.height(16.dp))
    GrantsSection(lan = lan, callbacks = callbacks)

    Spacer(Modifier.height(16.dp))
    AuditSection(lan = lan)

    Spacer(Modifier.height(10.dp))
    NoteLine(
        "发现只广播设备名、可选账号标签与项目数量，不发送文献标题或正文；" +
            "配对与摘要走明文局域网 HTTP，密钥只存本机 Keystore。",
    )

    if (lan.joinPeer != null) {
        JoinDialog(lan = lan, peer = lan.joinPeer, callbacks = callbacks)
    }
    if (lan.summaryGrantId != null) {
        SummaryDialog(lan = lan, callbacks = callbacks)
    }
}

@Composable
private fun IdentitySection(lan: LanUiState, callbacks: LanCallbacks) {
    SectionHeader(index = "01", title = "本机身份", description = "设备名会显示在桌面端的发现列表里")
    Spacer(Modifier.height(8.dp))
    SectionCard {
        var nameDraft by remember(lan.identity.deviceId, lan.identity.name) {
            mutableStateOf(lan.identity.name)
        }
        var emailDraft by remember(lan.identity.deviceId, lan.identity.accountEmail) {
            mutableStateOf(lan.identity.accountEmail)
        }
        var displayDraft by remember(lan.identity.deviceId, lan.identity.accountDisplayName) {
            mutableStateOf(lan.identity.accountDisplayName)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text("设备标识", style = MaterialTheme.typography.labelSmall, color = Muted)
                Text(
                    text = lan.identity.deviceId.ifBlank { "尚未生成" },
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Pill(
                text = if (lan.identity.deviceId.isBlank()) "未初始化" else "本机",
                container = if (lan.identity.deviceId.isBlank()) RustSoft else PineSoft,
                contentColor = if (lan.identity.deviceId.isBlank()) Rust else PineDeep,
            )
        }
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = nameDraft,
            onValueChange = { nameDraft = it.take(60) },
            label = { Text("设备名") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
            supportingText = { Text("1–60 个字符；桌面端会看到这个名字。") },
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = { callbacks.onSaveIdentity(nameDraft) },
            enabled = !lan.identitySaving,
        ) {
            Text(if (lan.identitySaving) "保存中…" else "保存设备名")
        }

        Spacer(Modifier.height(12.dp))
        HorizontalDivider(color = Line)
        Spacer(Modifier.height(10.dp))
        Text("账号标签（可选）", style = MaterialTheme.typography.labelLarge, color = Ink)
        Text(
            "只用于让桌面端认出你；不是登录凭据，也不参与摘要签名。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = emailDraft,
            onValueChange = { emailDraft = it.trim().take(200) },
            label = { Text("邮箱") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        OutlinedTextField(
            value = displayDraft,
            onValueChange = { displayDraft = it.take(60) },
            label = { Text("显示名") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                onClick = { callbacks.onSaveAccount(emailDraft, displayDraft) },
                enabled = !lan.accountSaving,
            ) {
                Text(if (lan.accountSaving) "保存中…" else "保存账号标签")
            }
            OutlinedButton(
                onClick = callbacks.onClearAccount,
                enabled = !lan.accountSaving &&
                    (lan.identity.accountEmail.isNotBlank() || lan.identity.accountDisplayName.isNotBlank()),
            ) {
                Text("清除")
            }
        }
        lan.identityError?.let { message ->
            Spacer(Modifier.height(8.dp))
            Text(message, style = MaterialTheme.typography.bodySmall, color = Rust)
        }
    }
}

@Composable
private fun DiscoverySection(lan: LanUiState, callbacks: LanCallbacks) {
    SectionHeader(
        index = "02",
        title = "发现的设备",
        description = "UDP 47899 广播，前台每 3 秒一次，15 秒未更新自动移除",
    )
    Spacer(Modifier.height(8.dp))
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = if (lan.discovering) {
                "正在监听 · ${lan.peers.size} 台在线"
            } else {
                "未监听 · ${lan.peers.size} 台可见"
            },
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
            modifier = Modifier.weight(1f),
        )
        TextButton(onClick = callbacks.onRefreshDiscovery, enabled = lan.discovering) {
            Text("重新扫描")
        }
    }
    lan.discoveryWarning?.let { warning ->
        Spacer(Modifier.height(6.dp))
        Text(warning, style = MaterialTheme.typography.bodySmall, color = Rust)
    }
    Spacer(Modifier.height(8.dp))
    when {
        lan.peers.isEmpty() -> {
            SectionCard {
                NoteLine("还没有发现桌面端。确认两端在同一 Wi-Fi，并在桌面端打开协作页。")
                Text(
                    "桌面端需要先在协作页托管项目并生成 8 位加入码；" +
                        "Android 的广播里 pairPort 为 0，不会被当作可托管主机。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        }

        else -> {
            lan.peers.forEach { peer ->
                PeerCard(peer = peer, callbacks = callbacks)
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}

@Composable
private fun PeerCard(peer: LanPeer, callbacks: LanCallbacks) {
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperWhite, shape)
            .border(1.dp, Line, shape)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(peer.name, style = MaterialTheme.typography.titleSmall, color = Ink)
                Text(
                    text = peer.hostLabel,
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                    fontFamily = FontFamily.Monospace,
                )
            }
            Pill(
                text = if (peer.canHost) "可加入" else "不托管",
                container = if (peer.canHost) PineSoft else RustSoft,
                contentColor = if (peer.canHost) PineDeep else Rust,
            )
        }
        peer.accountLabel?.let { label ->
            Spacer(Modifier.height(4.dp))
            Text("账号 $label", style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "版本 ${peer.version.ifBlank { "未知" }} · 项目 ${peer.projectCount} 个",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = { callbacks.onJoin(peer) }, enabled = peer.canHost) {
                Text("加入")
            }
        }
    }
}

@Composable
private fun GrantsSection(lan: LanUiState, callbacks: LanCallbacks) {
    SectionHeader(
        index = "03",
        title = "配对与授权",
        description = "角色由桌面端授予；Android 只能读取摘要或撤销本机授权",
    )
    Spacer(Modifier.height(8.dp))
    lan.grantsError?.let { message ->
        ErrorNotice(message = message, title = "授权列表不可用", onRetry = { callbacks.onLoad() })
        Spacer(Modifier.height(8.dp))
    }
    if (lan.grantViews.isEmpty()) {
        SectionCard {
            NoteLine("还没有配对记录。加入桌面端托管的项目后，授权会出现在这里。")
        }
        return
    }
    lan.grantViews.forEach { view ->
        GrantCard(view = view, revoking = lan.revokingGrantId == view.grant.grantId, callbacks = callbacks)
        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun GrantCard(view: LanGrantView, revoking: Boolean, callbacks: LanCallbacks) {
    val grant = view.grant
    val shape = RoundedCornerShape(14.dp)
    val accent = when {
        grant.revoked -> Line
        view.canReadSummary -> Pine
        else -> GoldSoft
    }
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(PaperWhite, shape)
            .border(1.dp, accent, shape)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(grant.projectTitle, style = MaterialTheme.typography.titleSmall, color = Ink)
                Text(
                    text = "主机 ${grant.deviceName.ifBlank { view.hostLabel }}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
            Pill(
                text = grant.roleLabel,
                container = if (grant.role == "owner") SignalSoft else SkySoft,
                contentColor = PineDeep,
            )
            Spacer(Modifier.width(6.dp))
            Pill(
                text = view.statusLabel,
                container = if (grant.revoked) RustSoft else PineSoft,
                contentColor = if (grant.revoked) Rust else PineDeep,
            )
        }
        grant.accountEmail?.takeIf { it.isNotBlank() }?.let { email ->
            Spacer(Modifier.height(4.dp))
            Text("账号 $email", style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = "授权于 ${formatUpdatedAt(grant.createdAt)} · 最近读取 ${
                (view.pairing?.lastReadAt ?: grant.lastSeenAt)?.let(::formatUpdatedAt) ?: "尚未读取"
            }",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
        )
        if (!view.canReadSummary && !grant.revoked) {
            Spacer(Modifier.height(4.dp))
            Text(
                "本机没有这条授权的配对密钥（可能重装过应用），需要重新加入。",
                style = MaterialTheme.typography.bodySmall,
                color = Rust,
            )
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(
                onClick = { callbacks.onOpenSummary(grant.grantId) },
                enabled = view.canReadSummary && !grant.revoked,
            ) {
                Text("查看摘要")
            }
            if (!grant.revoked && grant.role != "owner") {
                TextButton(
                    onClick = { callbacks.onRevoke(grant.grantId) },
                    enabled = !revoking,
                    contentPadding = PaddingValues(horizontal = 4.dp),
                ) {
                    Text(if (revoking) "撤销中…" else "撤销本机授权", color = Rust)
                }
            }
        }
    }
}

@Composable
private fun AuditSection(lan: LanUiState) {
    SectionHeader(index = "04", title = "审计", description = "邀请、加入、撤销与所有权变更都来自内核审计表")
    Spacer(Modifier.height(8.dp))
    SectionCard {
        when {
            lan.auditError != null -> NoteLine(lan.auditError)
            lan.audit.isEmpty() -> NoteLine("还没有协作事件。")
            else -> {
                Column(
                    modifier = Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState()),
                ) {
                    lan.audit.take(30).forEachIndexed { index, event ->
                        if (index > 0) HorizontalDivider(color = Line)
                        AuditRow(event)
                    }
                }
            }
        }
    }
}

@Composable
private fun AuditRow(event: LanAuditEvent) {
    Column(modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = event.eventLabel,
                style = MaterialTheme.typography.labelLarge,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = formatUpdatedAt(event.at),
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
            )
        }
        event.detailText?.takeIf { it.isNotBlank() }?.let { detail ->
            Spacer(Modifier.height(2.dp))
            Text(detail, style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
    }
}

@Composable
private fun JoinDialog(lan: LanUiState, peer: LanPeer, callbacks: LanCallbacks) {
    AlertDialog(
        onDismissRequest = callbacks.onCloseJoin,
        title = { Text("加入项目") },
        text = {
            Column {
                Text(
                    "桌面端：${peer.name}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Ink,
                )
                Text(
                    peer.hostLabel,
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                    fontFamily = FontFamily.Monospace,
                )
                Spacer(Modifier.height(10.dp))
                OutlinedTextField(
                    value = lan.joinCode,
                    onValueChange = callbacks.onJoinCodeChange,
                    label = { Text("8 位加入码") },
                    placeholder = { Text("例如 7KQ2M9XA") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                lan.joinError?.let { message ->
                    Spacer(Modifier.height(8.dp))
                    Text(message, style = MaterialTheme.typography.bodySmall, color = Rust)
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    "加入只换取只读授权：能看到标题、计数与最近草稿，不能改项目或传文件。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = callbacks.onConfirmJoin, enabled = !lan.joining) {
                Text(if (lan.joining) "加入中…" else "加入")
            }
        },
        dismissButton = {
            TextButton(onClick = callbacks.onCloseJoin, enabled = !lan.joining) { Text("取消") }
        },
    )
}

@Composable
private fun SummaryDialog(lan: LanUiState, callbacks: LanCallbacks) {
    AlertDialog(
        onDismissRequest = callbacks.onCloseSummary,
        title = {
            Text(lan.summary?.project?.title ?: "项目摘要")
        },
        text = {
            Column(
                modifier = Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState()),
            ) {
                when {
                    lan.summaryLoading -> NoteLine("正在请求桌面端…")
                    lan.summaryError != null -> {
                        Text(lan.summaryError, style = MaterialTheme.typography.bodySmall, color = Rust)
                        Spacer(Modifier.height(8.dp))
                        TextButton(onClick = callbacks.onRetrySummary) { Text("重试") }
                    }

                    lan.summary != null -> {
                        val summary = lan.summary
                        Text(
                            "更新于 ${formatUpdatedAt(summary.project.updatedAt)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                        Spacer(Modifier.height(10.dp))
                        CountGrid(summary.counts.papers, summary.counts.drafts, summary.counts.annotations, summary.counts.jobs)
                        Spacer(Modifier.height(12.dp))
                        Text("最近草稿", style = MaterialTheme.typography.labelLarge, color = Ink)
                        if (summary.recentDrafts.isEmpty()) {
                            NoteLine("还没有草稿。")
                        } else {
                            summary.recentDrafts.forEach { draft ->
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = draft.title.ifBlank { "未命名草稿" },
                                        style = MaterialTheme.typography.bodyMedium,
                                        color = InkSoft,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = formatUpdatedAt(draft.updatedAt),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = Muted,
                                    )
                                }
                                Spacer(Modifier.height(4.dp))
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        TintedNote(
                            text = "只读摘要：不含文献全文、批注内容或文件；写作与导入仍在桌面端。",
                            container = PineSoft,
                            contentColor = PineDeep,
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = callbacks.onCloseSummary) { Text("关闭") }
        },
    )
}

@Composable
private fun CountGrid(papers: Int, drafts: Int, annotations: Int, jobs: Int) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        CountCell("文献", papers, Modifier.weight(1f))
        CountCell("草稿", drafts, Modifier.weight(1f))
        CountCell("批注", annotations, Modifier.weight(1f))
        CountCell("任务", jobs, Modifier.weight(1f))
    }
}

@Composable
private fun CountCell(label: String, value: Int, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier
            .background(PineSoft, RoundedCornerShape(10.dp))
            .padding(horizontal = 8.dp, vertical = 10.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("$value", style = MaterialTheme.typography.titleMedium, color = PineDeep)
        Text(label, style = MaterialTheme.typography.labelSmall, color = InkFaint)
    }
}

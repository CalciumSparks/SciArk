package com.sciark.android.ui.companion

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.sciark.android.data.CopilotRules
import com.sciark.android.data.CopilotVerificationRules
import com.sciark.android.data.AiUsageRules
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft

/**
 * Copilot dialog: search.query → core ai.tasks.prepare → egress confirmation → streaming chat
 * → core ai.verify. No request leaves the device until the confirmation dialog with destination
 * and the core-computed egress counts is accepted.
 */
@Composable
fun CopilotDialog(
    state: CopilotState,
    onQuestionChange: (String) -> Unit,
    onAsk: () -> Unit,
    onConfirm: () -> Unit,
    onCancelConfirm: () -> Unit,
    onStop: () -> Unit,
    onClose: () -> Unit,
) {
    val preview = state.preview
    if (state.confirmOpen && preview != null) {
        EgressConfirmDialog(
            preview = preview,
            onConfirm = onConfirm,
            onCancel = onCancelConfirm,
        )
        return
    }

    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("问 Copilot · 基于项目原文") },
        text = {
            Column(modifier = Modifier.heightIn(max = 520.dp).verticalScroll(rememberScrollState())) {
                Text(
                    "先在当前课题的原文段落中检索相关证据，再由共享内核生成带版本的提示与出站统计；确认外发范围与目标地址后，本机以流式请求直连模型，完成后校验回答中的证据引用。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = state.question,
                    onValueChange = onQuestionChange,
                    label = { Text("你的研究问题（≤${CopilotRules.MAX_QUESTION_CHARS} 字）") },
                    placeholder = { Text("例如：这些研究对样本量或效应量有什么报告？") },
                    enabled = !state.searching && !state.asking && !state.generating,
                    minLines = 2,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (state.searchError != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = state.searchError, title = "段落检索失败")
                }
                if (state.error != null) {
                    Spacer(Modifier.height(8.dp))
                    ErrorNotice(message = state.error, title = "Copilot 尚未发送或请求失败")
                }
                if (state.usageSummary != null) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        AiUsageRules.copilotUsageLine(state.usageSummary),
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
                if (state.accountingNote != null) {
                    Spacer(Modifier.height(6.dp))
                    TintedNote(state.accountingNote, GoldSoft, InkSoft)
                }
                if (state.noEvidence) {
                    Spacer(Modifier.height(8.dp))
                    TintedNote(
                        "未在项目原文中发现与问题相关的段落；没有向任何外部服务发送内容。可先在「发现」导入 PDF/全文或调整问题表述。",
                        GoldSoft,
                        InkSoft,
                    )
                }
                if (state.searching) {
                    Spacer(Modifier.height(8.dp))
                    Text("正在检索项目原文段落…", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                if (state.searching) {
                    Spacer(Modifier.height(4.dp))
                    Text("随后由内核准备 copilot.answer 提示与出站范围。", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                if (state.asking && state.generating) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "正在流式生成回答…可点击「停止生成」保留已收到的部分内容；未完成前不会发送确认范围之外的任何内容。",
                        style = MaterialTheme.typography.bodySmall,
                        color = Muted,
                    )
                } else if (state.asking) {
                    Spacer(Modifier.height(8.dp))
                    Text("正在请求已确认的模型端点…未发送确认范围之外的任何内容。", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                if (state.verifying) {
                    Spacer(Modifier.height(8.dp))
                    Text("回答已生成，正在调用内核校验引用…", style = MaterialTheme.typography.bodySmall, color = Muted)
                }
                Spacer(Modifier.height(8.dp))
                PrimaryActionButton(
                    text = if (state.searching) "正在检索…" else "检索原文并准备问答",
                    onClick = onAsk,
                    enabled = !state.searching && !state.asking && !state.generating &&
                        !state.verifying && state.question.isNotBlank(),
                )

                if (state.hits.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    Text(
                        "已命中 ${state.hits.size} 条 / 项目共 ${state.totalPassages} 段（尚未发送）",
                        style = MaterialTheme.typography.labelMedium,
                        color = Pine,
                    )
                    state.hits.take(3).forEachIndexed { index, hit ->
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "候选 ${index + 1} · ${hit.sourceType.ifBlank { "source" }} / ${hit.paperId.take(16)} / 段落 #${hit.ordinal}：${hit.text.take(160)}…",
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                }

                if (state.answer.isNotBlank()) {
                    Spacer(Modifier.height(12.dp))
                    Text("回答", style = MaterialTheme.typography.titleSmall, color = Ink)
                    Spacer(Modifier.height(4.dp))
                    Text(state.answer, style = MaterialTheme.typography.bodyMedium, color = Ink)
                    Spacer(Modifier.height(6.dp))
                    if (state.stopped) {
                        TintedNote("已停止生成，未完成引用校验。以上为已接收的部分回答。", RustSoft, Rust)
                    } else if (state.verifying) {
                        TintedNote("回答已生成，正在校验引用…", GoldSoft, InkSoft)
                    } else if (state.verification != null) {
                        val verification = state.verification
                        TintedNote(
                            CopilotVerificationRules.statusSummary(verification),
                            if (verification.ok) PineSoft else RustSoft,
                            if (verification.ok) PineDeep else Rust,
                        )
                        if (verification.ok && verification.citations.isNotEmpty()) {
                            val answered = state.answeredPreview
                            verification.citations.forEach { number ->
                                val item = answered?.evidence?.getOrNull(number - 1)
                                if (item != null) {
                                    Spacer(Modifier.height(6.dp))
                                    Text(
                                        "[P$number] ${item.source.ifBlank { "source" }} · paper ${item.paperId.ifBlank { "-" }} · 段落 ${item.passageId}",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = Pine,
                                    )
                                    Text(item.text.take(600), style = MaterialTheme.typography.bodySmall, color = InkSoft)
                                }
                            }
                        }
                        if (!verification.ok && verification.violations.isNotEmpty()) {
                            verification.violations.forEach { violation ->
                                Text(
                                    "${violation.code}: ${violation.detail}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = Rust,
                                )
                            }
                        }
                    } else if (state.verificationError != null) {
                        TintedNote(state.verificationError, RustSoft, Rust)
                    } else if (!state.asking && !state.generating) {
                        TintedNote("尚未完成引用校验；模型输出不能替代证据。", RustSoft, Rust)
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(
                        "模型 ${state.modelUsed.ifBlank { "unknown" }} · ${state.elapsedMs} ms" +
                            (state.usage?.let { " · tokens ${it.totalTokens}" } ?: ""),
                        style = MaterialTheme.typography.labelSmall,
                        color = InkFaint,
                    )
                }
            }
        },
        confirmButton = {
            Row {
                if (state.generating || (state.asking && !state.verifying)) {
                    TextButton(onClick = onStop, enabled = state.generating || state.asking) {
                        Text("停止生成", color = Rust)
                    }
                }
                TextButton(onClick = onClose, enabled = !state.asking && !state.generating) {
                    Text("关闭", color = Pine)
                }
            }
        },
    )
}

@Composable
private fun EgressConfirmDialog(
    preview: CopilotPreview,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = onCancel,
        title = { Text("确认发送到外部模型？") },
        text = {
            Column(modifier = Modifier.heightIn(max = 500.dp).verticalScroll(rememberScrollState())) {
                Text("请核对内核核算的出站范围与目标地址。确认后由本机直接发起流式 HTTPS 请求（loopback 例外）。", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                Spacer(Modifier.height(8.dp))
                Text("目标端点", style = MaterialTheme.typography.labelMedium, color = Muted)
                Text(preview.destinationUrl, style = MaterialTheme.typography.bodyMedium, color = Ink)
                Text(
                    "模型配置：${preview.profileLabel}（${preview.profileId.take(8)}） · model ${preview.model} · origin ${preview.origin}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                Spacer(Modifier.height(8.dp))
                Text("出站文本范围（内核 ai.tasks.prepare 核算）", style = MaterialTheme.typography.labelMedium, color = Muted)
                Text(
                    "出站总计 ${preview.egress.totalChars} 字符：问题 ${preview.question.length} 字 + 证据 ${preview.egress.evidenceCount} 条（证据正文合计 ${preview.egress.evidenceChars} 字符；含全文=${if (preview.egress.hasFulltext) "是" else "否"}；passage IDs ${preview.egress.passageIds.size} 个）",
                    style = MaterialTheme.typography.bodyMedium,
                    color = Ink,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    "任务 ${preview.taskId} · schema ${preview.schema} · v${preview.version} · temperature ${preview.temperature} · maxTokens ${preview.maxTokens} · messages ${preview.messages.size} 条",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkSoft,
                )
                Spacer(Modifier.height(4.dp))
                Text(preview.question, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                preview.evidence.take(preview.egress.evidenceCount).forEachIndexed { index, item ->
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "[P${index + 1}] ${item.source.ifBlank { "source" }} / paper ${item.paperId.ifBlank { "-" }} / passage ${item.passageId} · 原文 ${item.text.length} 字符（内核按上限截断）",
                        style = MaterialTheme.typography.labelSmall,
                        color = Pine,
                    )
                }
                Spacer(Modifier.height(8.dp))
                TintedNote(
                    "不会发送：文稿草稿、未命中的段落、文献库、项目档案；API Key 仅作为 Authorization 请求头，不会进入提示内容。",
                    GoldSoft,
                    InkSoft,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = onConfirm) { Text("确认发送并提问", color = Pine) }
        },
        dismissButton = {
            TextButton(onClick = onCancel) { Text("取消，不发送") }
        },
    )
}

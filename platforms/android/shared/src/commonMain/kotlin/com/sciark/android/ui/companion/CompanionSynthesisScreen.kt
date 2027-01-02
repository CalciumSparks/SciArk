package com.sciark.android.ui.companion

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.SynthesisLabels
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.MetricTile
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SegmentedSubTabBar
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.BeaconSoft
import com.sciark.android.ui.theme.Ember
import com.sciark.android.ui.theme.EmberSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Moss
import com.sciark.android.ui.theme.MossSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt

/**
 * 04 综合：断言—证据连接的人工裁决台。
 *
 * Reads the same `claim_links` ledger as the Windows 证据矩阵; proposals created by the
 * desktop analysis or the AI suggestion inbox arrive here as `proposed`.
 */
@Composable
fun SynthesisScreen(
    state: CompanionUiState,
    onReload: () -> Unit,
    onDecide: (String, String) -> Unit,
    onJumpToSection: (String) -> Unit = {},
    matrixSlot: @Composable () -> Unit = {},
    recomputeSlot: @Composable () -> Unit = {},
    researchMapSlot: @Composable () -> Unit = {},
) {
    val claims = state.claims
    val pending = claims.count { it.status == "proposed" }
    val accepted = claims.count { it.status == "accepted" }
    val rejected = claims.count { it.status == "rejected" }
    val stale = claims.count { it.status == "stale" }
    val ordered = claims.sortedWith(
        compareBy<ClaimLinkDto>({ claimStatusRank(it.status) }, { it.sectionKey }, { it.blockIndex }),
    )
    var activeSubTab by remember { mutableStateOf("claims") }
    val showAll = activeSubTab == "all"

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = ScreenGutter)
            .padding(top = 16.dp, bottom = 112.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        SectionHeader(
            index = "04 · 综合",
            title = "断言与论证",
            description = "逐条对照来源段落，确认或拒绝断言—证据连接。待确认、已拒绝与已过期的连接会在复核中以问题的形式再次提醒。",
        )

        SegmentedSubTabBar(
            tabs = listOf(
                "claims" to "矩阵与断言",
                "recompute" to "确定性重算",
                "map" to "研究地图",
                "all" to "全部",
            ),
            selectedId = activeSubTab,
            onSelect = { activeSubTab = it },
        )

        if (showAll || activeSubTab == "claims") {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MetricTile(
                label = "待确认",
                value = pending.toString(),
                hint = "需要你裁决",
                accent = BeaconDeep,
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "已接受",
                value = accepted.toString(),
                hint = "原文支持",
                accent = Moss,
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "已拒绝",
                value = rejected.toString(),
                hint = "证据不足",
                accent = Ember,
                modifier = Modifier.weight(1f),
            )
            MetricTile(
                label = "已过期",
                value = stale.toString(),
                hint = "锚点失效",
                accent = InkFaint,
                modifier = Modifier.weight(1f),
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            OutlinedButton(onClick = onReload, enabled = !state.claimsLoading) {
                Icon(
                    imageVector = SciArkIcons.Refresh,
                    contentDescription = null,
                    tint = Primary,
                    modifier = Modifier.width(16.dp).height(16.dp),
                )
                Spacer(Modifier.width(6.dp))
                Text(if (state.claimsLoading) "读取中…" else "刷新断言", color = Primary)
            }
        }

        if (state.claimsError != null) {
            ErrorNotice(
                message = state.claimsError.orEmpty(),
                title = "断言列表不可用",
                onRetry = onReload,
            )
        }
        if (state.claimsNotice != null) {
            TintedNote(state.claimsNotice.orEmpty(), PrimarySoft, PrimaryDeep)
        }

        when {
            state.claimsLoading && claims.isEmpty() -> SectionCard {
                Text("正在读取断言连接…", style = MaterialTheme.typography.bodyMedium, color = Muted)
            }
            claims.isEmpty() -> SectionCard {
                Text("还没有断言连接", style = MaterialTheme.typography.titleMedium, color = Ink)
                Spacer(Modifier.height(6.dp))
                Text(
                    "断言是在成稿阶段从桌面端的证据矩阵或 AI 建议收件箱生成的：每条断言锚定正文中的一句原话，并指向一个来源段落。先在成稿页确认章节正文，再由桌面端提出连接。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
            else -> {
                ordered.forEach { claim ->
                    ClaimCard(
                        claim = claim,
                        busy = state.claimBusyId == claim.id,
                        onDecide = { decision -> onDecide(claim.id, decision) },
                        onJumpToSection = onJumpToSection,
                    )
                }
                Text(
                    "接受前请回到研读页核对原文；拒绝只表示现有证据不足以支撑该关系，正文表述仍可保留并结合其他来源讨论。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        }

        // 0.26 综合工作台：证据矩阵与冲突提示、确定性重算、研究地图快照
        matrixSlot()
        }
        if (showAll || activeSubTab == "recompute") {
            recomputeSlot()
        }
        if (showAll || activeSubTab == "map") {
            researchMapSlot()
        }
    }
}

private fun claimStatusRank(status: String): Int = when (status) {
    "proposed" -> 0
    "stale" -> 1
    "rejected" -> 2
    "accepted" -> 3
    else -> 4
}

@Composable
private fun ClaimCard(
    claim: ClaimLinkDto,
    busy: Boolean,
    onDecide: (String) -> Unit,
    onJumpToSection: (String) -> Unit = {},
) {
    val statusColor = when (claim.status) {
        "accepted" -> Moss
        "rejected" -> Ember
        "stale" -> InkFaint
        else -> BeaconDeep
    }
    val statusContainer = when (claim.status) {
        "accepted" -> MossSoft
        "rejected" -> EmberSoft
        "stale" -> SurfaceAlt
        else -> BeaconSoft
    }
    val relationLabel = SynthesisLabels.relationLabel(claim.relation)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large),
    ) {
        Box(
            modifier = Modifier
                .width(3.dp)
                .fillMaxHeight()
                .background(statusColor),
        )
        Column(modifier = Modifier.weight(1f).padding(horizontal = 14.dp, vertical = 13.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = SynthesisLabels.claimStatusLabel(claim.status),
                    style = MaterialTheme.typography.labelSmall,
                    color = statusColor,
                    modifier = Modifier
                        .background(statusContainer, RoundedCornerShape(percent = 50))
                        .padding(horizontal = 9.dp, vertical = 4.dp),
                )
                Text(
                    text = "关系：$relationLabel",
                    style = MaterialTheme.typography.labelSmall,
                    color = PrimaryDeep,
                    modifier = Modifier
                        .background(PrimarySoft, RoundedCornerShape(percent = 50))
                        .padding(horizontal = 9.dp, vertical = 4.dp),
                )
                Spacer(Modifier.weight(1f))
                Text(
                    text = formatScore(claim.score),
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
            Spacer(Modifier.height(10.dp))
            Text(
                text = "“${claim.claimText}”",
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = "章节 ${claim.sectionKey} · 第 ${claim.blockIndex + 1} 段 · 来源段落 ${claim.passageId.take(8)}",
                style = MaterialTheme.typography.labelSmall,
                color = InkFaint,
            )
            if (claim.status == "proposed") {
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    SynthesisActionButton(
                        text = if (busy) "保存中…" else "接受",
                        primary = true,
                        enabled = !busy,
                        onClick = { onDecide("accept") },
                    )
                    SynthesisActionButton(
                        text = "拒绝",
                        primary = false,
                        enabled = !busy,
                        onClick = { onDecide("reject") },
                    )
                }
            }
            if (claim.sectionKey.isNotBlank()) {
                Spacer(Modifier.height(6.dp))
                Text(
                    text = "定位正文段落 →",
                    style = MaterialTheme.typography.labelMedium,
                    color = PrimaryDeep,
                    modifier = Modifier.clickable { onJumpToSection(claim.sectionKey) },
                )
            }
        }
    }
}

@Composable
private fun SynthesisActionButton(
    text: String,
    primary: Boolean,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val container = if (primary) Primary else Color.Transparent
    val contentColor = if (primary) Surface else InkSoft
    Text(
        text = text,
        style = MaterialTheme.typography.labelLarge,
        color = if (enabled) contentColor else Muted,
        modifier = Modifier
            .background(container, RoundedCornerShape(9.dp))
            .border(1.dp, if (primary) Primary else LineSoft, RoundedCornerShape(9.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 9.dp),
    )
}

private fun formatScore(score: Double): String {
    if (score <= 0.0) return ""
    return "相关度 ${(score * 100).toInt()}%"
}

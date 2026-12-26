package com.sciark.android.ui.companion

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.shape.RoundedCornerShape
import com.sciark.android.ui.theme.BeaconDeep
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
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt
import com.sciark.android.ui.theme.SurfaceRaised

/**
 * Phase 6: onboarding checklist card for the companion desk. Shows real completion counts
 * from [OnboardingFacts], marks done steps with ✓ and pending ones with ○, and names where
 * the heavy path is completed in Windows. Dismissing hides the card; a small "研究入门"
 * action reopens it (persisted locally via [OnboardingPreferences]).
 */
@Composable
fun OnboardingChecklistCard(
    facts: OnboardingFacts,
    dismissed: Boolean,
    onDismiss: () -> Unit,
    onReopen: () -> Unit,
    onOpenSpace: (CompanionSpace) -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val progress = remember(facts) { OnboardingRules.progress(facts) }
    if (dismissed) {
        Row(
            modifier = modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(
                onClick = onReopen,
                contentPadding = PaddingValues(horizontal = 0.dp, vertical = 4.dp),
            ) {
                Text(
                    "研究入门 · 已完成 ${progress.completed}/${progress.total}",
                    style = MaterialTheme.typography.labelLarge,
                    color = Primary,
                )
            }
        }
        return
    }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(SurfaceRaised, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "研究入门",
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Text(
                "已完成 ${progress.completed}/${progress.total}",
                style = MaterialTheme.typography.labelSmall,
                color = if (progress.allComplete) Moss else BeaconDeep,
            )
        }
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(
            progress = {
                if (progress.total <= 0) 0f else progress.completed.toFloat() / progress.total.toFloat()
            },
            modifier = Modifier.fillMaxWidth(),
            color = if (progress.allComplete) Moss else Primary,
            trackColor = LineSoft,
        )
        Spacer(Modifier.height(10.dp))
        OnboardingRules.steps.forEachIndexed { index, step ->
            val done = step.id in progress.completedStepIds
            val isNext = progress.nextStep?.id == step.id
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = !done) { onOpenSpace(OnboardingRules.targetSpace(step)) }
                    .padding(vertical = 5.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Text(
                    if (done) "✓" else "○",
                    style = MaterialTheme.typography.titleSmall,
                    color = when {
                        done -> Moss
                        isNext -> BeaconDeep
                        else -> Muted
                    },
                    modifier = Modifier.width(22.dp),
                )
                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            "${index + 1}. ${step.title}",
                            style = MaterialTheme.typography.labelLarge,
                            color = if (done) InkSoft else Ink,
                        )
                        Text(
                            step.targetLabel,
                            style = MaterialTheme.typography.labelSmall,
                            color = Muted,
                        )
                    }
                    Spacer(Modifier.height(2.dp))
                    Text(
                        step.detail,
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            OnboardingRules.nextStepHint(progress),
            style = MaterialTheme.typography.labelMedium,
            color = if (progress.allComplete) Moss else BeaconDeep,
        )
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            TextButton(
                onClick = onDismiss,
                contentPadding = PaddingValues(horizontal = 0.dp, vertical = 4.dp),
            ) {
                Text("收起入门清单", style = MaterialTheme.typography.labelLarge, color = Muted)
            }
            val next = progress.nextStep
            if (next != null) {
                Spacer(Modifier.weight(1f))
                TextButton(
                    onClick = { onOpenSpace(OnboardingRules.targetSpace(next)) },
                    contentPadding = PaddingValues(horizontal = 4.dp, vertical = 4.dp),
                ) {
                    Text(
                        "前往「${next.targetLabel}」",
                        style = MaterialTheme.typography.labelLarge,
                        color = Primary,
                    )
                }
            }
        }
    }
}

/**
 * Launch-screen dialog showing all six onboarding steps. The launch screen has no project
 * facts yet, so it explains the route and where heavy work is completed in Windows.
 */
@Composable
fun OnboardingStepsDialog(onDismiss: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("研究入门 · 6 步路线") },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
            ) {
                Text(
                    "按顺序从连接模型走到复核；重内容已标注「${OnboardingRules.WINDOWS_COMPLETION_PHRASE}」，Android 负责随身阅读、证据卡与轻量 Copilot。",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
                OnboardingRules.steps.forEachIndexed { index, step ->
                    Spacer(Modifier.height(10.dp))
                    Text(
                        "${index + 1}. ${step.title}",
                        style = MaterialTheme.typography.titleSmall,
                        color = Ink,
                    )
                    Text(
                        "目标：${step.targetLabel}",
                        style = MaterialTheme.typography.labelSmall,
                        color = BeaconDeep,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        step.detail,
                        style = MaterialTheme.typography.bodySmall,
                        color = InkFaint,
                    )
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("知道了") }
        },
    )
}

/** Compact launch-screen onboarding card (route overview + dialog trigger + dismiss). */
@Composable
fun LaunchOnboardingCard(
    onOpenSteps: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .padding(14.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "研究入门",
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                modifier = Modifier.weight(1f),
            )
            Text(
                "6 步路线",
                style = MaterialTheme.typography.labelSmall,
                color = BeaconDeep,
            )
            TextButton(
                onClick = onDismiss,
                contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp),
            ) {
                Text("收起", style = MaterialTheme.typography.labelLarge, color = Muted)
            }
        }
        Text(
            "从连接模型到复核共 6 步：本地 ONNX、长文与深度复核等重内容在 Windows 完成；Android 负责随身阅读、证据卡与轻量 Copilot。",
            style = MaterialTheme.typography.bodySmall,
            color = InkFaint,
        )
        Spacer(Modifier.height(8.dp))
        OutlinedButton(
            onClick = onOpenSteps,
            shape = MaterialTheme.shapes.medium,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("查看入门步骤", style = MaterialTheme.typography.labelLarge, color = Primary)
        }
    }
}

/**
 * Meridian 2.0 cross-space onboarding coach bar displayed below the top bar so newcomers keep
 * actionable context as they move between spaces.
 */
@Composable
fun CrossSpaceOnboardingCoachBar(
    facts: OnboardingFacts,
    currentSpace: CompanionSpace,
    onOpenSpace: (CompanionSpace) -> Unit,
    onOpenTour: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val progress = remember(facts) { OnboardingRules.progress(facts) }
    val steps = OnboardingRules.steps
    val initialIndex = remember(progress.nextStep?.id) {
        val idx = steps.indexOfFirst { it.id == progress.nextStep?.id }
        if (idx >= 0) idx else 0
    }
    var stepIndex by remember(initialIndex) { mutableIntStateOf(initialIndex) }
    val step = steps[stepIndex.coerceIn(0, steps.lastIndex)]
    val targetSpace = OnboardingRules.targetSpace(step)
    val onTarget = currentSpace == targetSpace
    val done = step.id in progress.completedStepIds

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(PrimarySoft)
            .border(width = 1.dp, color = Primary.copy(alpha = 0.2f))
            .padding(horizontal = 14.dp, vertical = 9.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            steps.forEachIndexed { index, s ->
                val isCurrent = index == stepIndex
                val isDone = s.id in progress.completedStepIds
                Text(
                    text = if (isDone) "✓" else "${index + 1}",
                    style = MaterialTheme.typography.labelSmall,
                    color = when {
                        isCurrent -> SurfaceRaised
                        isDone -> Moss
                        else -> InkFaint
                    },
                    modifier = Modifier
                        .background(
                            color = when {
                                isCurrent -> Primary
                                isDone -> MossSoft
                                else -> SurfaceRaised
                            },
                            shape = RoundedCornerShape(999.dp),
                        )
                        .clickable { stepIndex = index }
                        .padding(horizontal = 7.dp, vertical = 2.dp),
                )
            }
            Spacer(Modifier.weight(1f))
            Text(
                text = "${progress.completed}/${progress.total}",
                style = MaterialTheme.typography.labelSmall,
                color = if (progress.allComplete) Moss else PrimaryDeep,
            )
            Text(
                text = "速览",
                style = MaterialTheme.typography.labelSmall,
                color = Primary,
                modifier = Modifier
                    .clickable(onClick = onOpenTour)
                    .padding(horizontal = 4.dp, vertical = 2.dp),
            )
            Text(
                text = "收起",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                modifier = Modifier
                    .clickable(onClick = onDismiss)
                    .padding(horizontal = 4.dp, vertical = 2.dp),
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "${stepIndex + 1}. ${step.title}" + if (done) "（已完成）" else "",
                    style = MaterialTheme.typography.labelLarge,
                    color = PrimaryDeep,
                )
                Text(
                    text = if (onTarget && step.coachTip.isNotBlank()) "本页提示：${step.coachTip}" else step.conceptTitle.ifBlank { step.detail },
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                )
            }
            if (!onTarget) {
                TextButton(
                    onClick = { onOpenSpace(targetSpace) },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                ) {
                    Text("去${step.targetLabel}", style = MaterialTheme.typography.labelLarge, color = Primary)
                }
            }
        }
    }
}

/** 4-page interactive concept tour dialog matching the Windows concept walkthrough. */
@Composable
fun InteractiveConceptTourDialog(
    onDismiss: () -> Unit,
    onJumpSpace: ((CompanionSpace) -> Unit)? = null,
) {
    val slides = OnboardingRules.conceptSlides
    var index by remember { mutableIntStateOf(0) }
    val slide = slides[index.coerceIn(0, slides.lastIndex)]

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("SciArk · 概念速览（${index + 1}/${slides.size}）") },
        text = {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    slides.forEachIndexed { i, item ->
                        val active = i == index
                        Text(
                            text = item.number,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (active) PrimaryDeep else Muted,
                            modifier = Modifier
                                .background(
                                    if (active) PrimarySoft else SurfaceAlt,
                                    RoundedCornerShape(999.dp),
                                )
                                .clickable { index = i }
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                        )
                    }
                }
                Text(
                    text = "${slide.number} · ${slide.badge}",
                    style = MaterialTheme.typography.labelSmall,
                    color = BeaconDeep,
                )
                Text(slide.title, style = MaterialTheme.typography.titleMedium, color = Ink)
                Text(slide.summary, style = MaterialTheme.typography.bodySmall, color = InkSoft)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(SurfaceAlt, MaterialTheme.shapes.medium)
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    slide.highlights.forEach { bullet ->
                        Text("• $bullet", style = MaterialTheme.typography.bodySmall, color = InkSoft)
                    }
                }
                if (onJumpSpace != null && slide.targetSpace != null) {
                    OutlinedButton(
                        onClick = {
                            onDismiss()
                            onJumpSpace(slide.targetSpace)
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(slide.actionLabel, color = Primary)
                    }
                }
            }
        },
        dismissButton = {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(
                    onClick = { if (index > 0) index-- },
                    enabled = index > 0,
                ) { Text("上一页") }
                TextButton(
                    onClick = { if (index < slides.lastIndex) index++ },
                    enabled = index < slides.lastIndex,
                ) { Text("下一页") }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("知道了") }
        },
    )
}

package com.sciark.android.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.ProjectWorkspaceRules
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.Beacon
import com.sciark.android.ui.theme.BeaconDeep
import com.sciark.android.ui.theme.BeaconSoft
import com.sciark.android.ui.theme.Ember
import com.sciark.android.ui.theme.EmberSoft
import com.sciark.android.ui.theme.Canvas
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Primary
import com.sciark.android.ui.theme.PrimaryDeep
import com.sciark.android.ui.theme.PrimarySoft
import com.sciark.android.ui.theme.SciArkIcons
import com.sciark.android.ui.theme.SciArkMarkVector
import com.sciark.android.ui.theme.Surface
import com.sciark.android.ui.theme.SurfaceAlt
import com.sciark.android.ui.theme.SurfaceRaised

@Composable
fun SciArkMark(modifier: Modifier = Modifier, markSize: androidx.compose.ui.unit.Dp = 34.dp) {
    Image(
        imageVector = SciArkMarkVector,
        contentDescription = "SciArk 科研方舟",
        modifier = modifier.size(markSize),
    )
}

/** 24dp 栅格线性图标（来自 SciArkIcons），统一尺寸与着色。 */
@Composable
fun SciArkIcon(
    icon: ImageVector,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    tint: Color = InkSoft,
    size: androidx.compose.ui.unit.Dp = 20.dp,
) {
    Icon(
        imageVector = icon,
        contentDescription = contentDescription,
        tint = tint,
        modifier = modifier.size(size),
    )
}

/** 圆形或方形的图标按钮，用于顶栏与卡片右侧的次级操作。 */
@Composable
fun SciArkIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = InkSoft,
    background: Color = Color.Transparent,
    enabled: Boolean = true,
) {
    Box(
        modifier = modifier
            .size(40.dp)
            .background(background, RoundedCornerShape(12.dp))
            .clickable(enabled = enabled, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = if (enabled) tint else Muted.copy(alpha = 0.6f),
            modifier = Modifier.size(20.dp),
        )
    }
}

/** 读数卡：等宽小标签 + 大号数字 + 一行说明；案头与复核页共用。 */
@Composable
fun MetricTile(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
    hint: String? = null,
    accent: Color = Ink,
) {
    Column(
        modifier = modifier
            .background(SurfaceRaised, RoundedCornerShape(12.dp))
            .border(1.dp, LineSoft, RoundedCornerShape(12.dp))
            .padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        Text(label, style = MaterialTheme.typography.labelSmall, color = Muted, maxLines = 1)
        Spacer(Modifier.height(4.dp))
        Text(value, style = MaterialTheme.typography.headlineSmall, color = accent, maxLines = 1)
        if (hint != null) {
            Spacer(Modifier.height(2.dp))
            Text(hint, style = MaterialTheme.typography.bodySmall, color = InkFaint, maxLines = 1)
        }
    }
}

/** 常用入口卡片：图标 + 标题 + 说明 + 进入箭头，用于案头的「下一步」。 */
@Composable
fun QuickEntryCard(
    icon: ImageVector,
    title: String,
    description: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    accent: Color = Primary,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(36.dp)
                .background(accent.copy(alpha = 0.10f), MaterialTheme.shapes.medium),
            contentAlignment = Alignment.Center,
        ) {
            Icon(imageVector = icon, contentDescription = null, tint = accent, modifier = Modifier.size(19.dp))
        }
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = Ink)
            Spacer(Modifier.height(2.dp))
            Text(description, style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
        Spacer(Modifier.width(8.dp))
        Icon(
            imageVector = SciArkIcons.ChevronRight,
            contentDescription = null,
            tint = Muted,
            modifier = Modifier.size(18.dp),
        )
    }
}

@Composable
fun PaperBackground(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    Box(
        modifier = modifier.fillMaxSize().background(Canvas),
        content = content,
    )
}

@Composable
fun SciArkTopBar(
    eyebrow: String,
    title: String,
    meta: String? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Canvas)
            .windowInsetsPadding(WindowInsets.statusBars),
    ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                SciArkMark(markSize = 30.dp)
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = eyebrow,
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleMedium,
                        color = Ink,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (meta != null) {
                        Text(
                            text = meta,
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                actions()
            }
        HorizontalDivider(color = LineSoft, thickness = 1.dp)
    }
}

@Composable
fun BackButton(label: String = "返回", onClick: () -> Unit) {
    TextButton(onClick = onClick, contentPadding = PaddingValues(horizontal = 6.dp, vertical = 4.dp)) {
        Icon(
            imageVector = SciArkIcons.Back,
            contentDescription = null,
            tint = Primary,
            modifier = Modifier.size(16.dp),
        )
        Spacer(Modifier.width(4.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            color = Primary,
        )
    }
}

@Composable
fun EyebrowLabel(text: String, color: Color = BeaconDeep) {
    Text(text = text, style = MaterialTheme.typography.labelMedium, color = color)
}

@Composable
fun SignalRule(modifier: Modifier = Modifier) {
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Box(
            Modifier
                .width(34.dp)
                .height(2.dp)
                .background(BeaconDeep),
        )
        Box(
            Modifier
                .weight(1f)
                .height(1.dp)
                .background(Line),
        )
    }
}

@Composable
fun Pill(text: String, container: Color, contentColor: Color, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = contentColor,
        modifier = modifier
            .background(container, RoundedCornerShape(percent = 50))
            .padding(horizontal = 9.dp, vertical = 4.dp),
    )
}

@Composable
fun DemoCoreNotice(coreLabel: String) {
    if (coreLabel == "NativeCore") return
    Text(
        text = "预览内核 $coreLabel · 项目仅存于内存，重启应用后不保留",
        style = MaterialTheme.typography.bodySmall,
        color = InkSoft,
        modifier = Modifier
            .fillMaxWidth()
            .background(BeaconSoft, MaterialTheme.shapes.medium)
            .border(1.dp, Beacon, MaterialTheme.shapes.medium)
            .padding(horizontal = 12.dp, vertical = 10.dp),
    )
}

@Composable
fun BigActionCard(
    index: String,
    title: String,
    description: String,
    accent: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Card(
        onClick = onClick,
        modifier = modifier,
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = Surface, contentColor = Ink),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
        border = BorderStroke(1.dp, LineSoft),
    ) {
        Column(Modifier.fillMaxWidth().padding(16.dp)) {
            Text(index, style = MaterialTheme.typography.labelMedium, color = accent)
            Spacer(Modifier.height(10.dp))
            Text(title, style = MaterialTheme.typography.titleLarge, color = Ink)
            Spacer(Modifier.height(6.dp))
            Text(description, style = MaterialTheme.typography.bodySmall, color = InkFaint)
        }
    }
}

@Composable
fun ProjectCard(project: ProjectSummary, dataDir: String = "", onOpen: () -> Unit) {
    Card(
        onClick = onOpen,
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = Surface, contentColor = Ink),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
        border = BorderStroke(1.dp, LineSoft),
    ) {
        Column(Modifier.fillMaxWidth().padding(18.dp)) {
            Row(verticalAlignment = Alignment.Top) {
                Text(
                    text = project.field.ifBlank { "未填写领域" },
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                    modifier = Modifier.weight(1f),
                )
                Pill(
                    text = ProjectMetadata.stageLabel(project.stage),
                    container = PrimarySoft,
                    contentColor = PrimaryDeep,
                )
            }
            Spacer(Modifier.height(8.dp))
            Text(
                text = project.title,
                style = MaterialTheme.typography.titleLarge,
                color = Ink,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (project.question.isNotBlank()) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = project.question,
                    style = MaterialTheme.typography.bodyMedium,
                    color = InkSoft,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(Modifier.height(8.dp))
            Text(
                text = "文件夹：${ProjectWorkspaceRules.resolvedLabel(project, dataDir)}",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(14.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = ProjectMetadata.researchTypeLabel(project.researchType),
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
                Spacer(Modifier.weight(1f))
                Text(
                    text = "${formatUpdatedAt(project.updatedAt)} 更新",
                    style = MaterialTheme.typography.labelSmall,
                    color = Muted,
                )
            }
        }
    }
}

@Composable
fun EmptyProjects(onNewProject: () -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, Line, MaterialTheme.shapes.large)
            .padding(20.dp),
    ) {
        EyebrowLabel("本地项目库")
        Spacer(Modifier.height(8.dp))
        Text("还没有项目", style = MaterialTheme.typography.titleLarge, color = Ink)
        Spacer(Modifier.height(6.dp))
        Text(
            "新建第一份研究档案，或在有项目文件时从本地导入。",
            style = MaterialTheme.typography.bodyMedium,
            color = InkFaint,
        )
        Spacer(Modifier.height(14.dp))
        PrimaryActionButton(text = "新建研究项目", onClick = onNewProject)
    }
}

@Composable
fun ErrorNotice(
    message: String,
    onRetry: (() -> Unit)? = null,
    title: String = "读取项目库失败",
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(EmberSoft, MaterialTheme.shapes.medium)
            .border(1.dp, Ember.copy(alpha = 0.45f), MaterialTheme.shapes.medium)
            .padding(14.dp),
    ) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = Ember)
        Spacer(Modifier.height(4.dp))
        Text(message, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        if (onRetry != null) {
            TextButton(onClick = onRetry, contentPadding = PaddingValues(0.dp)) {
                Text("重试", style = MaterialTheme.typography.labelLarge, color = Primary)
            }
        }
    }
}

@Composable
fun LoadingProjects() {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CircularProgressIndicator(
            modifier = Modifier.size(18.dp),
            strokeWidth = 2.dp,
            color = Primary,
        )
        Spacer(Modifier.width(12.dp))
        Text("正在读取项目库…", style = MaterialTheme.typography.bodyMedium, color = InkFaint)
    }
}

@Composable
fun SectionHeader(index: String, title: String, description: String? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(index, style = MaterialTheme.typography.labelMedium, color = BeaconDeep)
        Spacer(Modifier.width(10.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleMedium,
            color = Ink,
            modifier = Modifier.weight(1f),
        )
    }
    if (description != null) {
        Spacer(Modifier.height(4.dp))
        Text(description, style = MaterialTheme.typography.bodySmall, color = InkFaint)
    }
}

@Composable
fun SectionCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(Surface, MaterialTheme.shapes.large)
            .border(1.dp, LineSoft, MaterialTheme.shapes.large)
            .padding(18.dp),
        content = content,
    )
}

@Composable
fun DetailRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            modifier = Modifier.width(78.dp),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            color = InkSoft,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
fun SelectChip(selected: Boolean, label: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(percent = 50)
    Text(
        text = label,
        style = MaterialTheme.typography.labelLarge,
        color = if (selected) SurfaceRaised else InkSoft,
        modifier = Modifier
            .clickable(onClick = onClick)
            .background(if (selected) Primary else Surface, shape)
            .border(1.dp, if (selected) Primary else Line, shape)
            .padding(horizontal = 14.dp, vertical = 8.dp),
    )
}

@Composable
fun PrimaryActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    Button(
        onClick = onClick,
        modifier = modifier.fillMaxWidth(),
        enabled = enabled,
        shape = MaterialTheme.shapes.medium,
        colors = ButtonDefaults.buttonColors(
            containerColor = Primary,
            contentColor = SurfaceRaised,
            disabledContainerColor = Line,
            disabledContentColor = Muted,
        ),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 12.dp),
    ) {
        Text(text, style = MaterialTheme.typography.titleSmall)
    }
}

/** 工作区与其他页面共用的留白常量，保持与启动页对齐。 */
val ScreenGutter = 20.dp

/** 简单的空行占位，避免在多个页面重复写 Spacer(Modifier.height(...))。 */
@Composable
fun VerticalGap(height: Int) {
    Spacer(Modifier.height(height.dp))
}

/** 一行小字说明，用于各模块的“下一步”提示。 */
@Composable
fun NoteLine(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        color = InkFaint,
        modifier = modifier,
    )
}

@Composable
fun OutlineRule() {
    HorizontalDivider(color = LineSoft, thickness = 1.dp)
}

@Composable
fun SpacerRow(height: Int = 8) {
    Spacer(Modifier.height(height.dp))
}

@Composable
fun MetaPair(label: String, value: String) {
    Column {
        Text(label, style = MaterialTheme.typography.labelSmall, color = Muted)
        Text(value, style = MaterialTheme.typography.bodyMedium, color = Ink)
    }
}

@Composable
fun CardColumn(content: @Composable ColumnScope.() -> Unit) {
    SectionCard(content = content)
}

/**
 * Phase 6: small badge for work whose heavy path is completed in the Windows desk
 * (local ONNX inference, long-form generation, batch jobs). Android keeps reading/sync only.
 */
@Composable
fun WindowsOnlyBadge(
    modifier: Modifier = Modifier,
    text: String = "在 Windows 完成",
) {
    Pill(
        text = text,
        container = BeaconSoft,
        contentColor = BeaconDeep,
        modifier = modifier,
    )
}

/**
 * Phase 6: reusable note rendering "在 Windows 完成 · <text>" so every Android screen uses
 * the exact phrase when pointing users to the Windows desk for heavy work.
 */
@Composable
fun WindowsCompletionNote(
    text: String,
    modifier: Modifier = Modifier,
    container: Color = BeaconSoft,
    contentColor: Color = InkSoft,
) {
    val line = if (text.startsWith("在 Windows 完成")) text else "在 Windows 完成 · $text"
    Text(
        text = line,
        style = MaterialTheme.typography.bodySmall,
        color = contentColor,
        modifier = modifier
            .fillMaxWidth()
            .background(container, MaterialTheme.shapes.medium)
            .border(1.dp, Beacon.copy(alpha = 0.45f), MaterialTheme.shapes.medium)
            .padding(horizontal = 12.dp, vertical = 10.dp),
    )
}

@Composable
fun TintedNote(text: String, container: Color, contentColor: Color) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodySmall,
        color = contentColor,
        modifier = Modifier
            .fillMaxWidth()
            .background(container, MaterialTheme.shapes.medium)
            .padding(horizontal = 12.dp, vertical = 10.dp),
    )
}

@Composable
fun RowOfModules(content: @Composable RowScope.() -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        content = content,
    )
}

/**
 * Meridian 2.0 segmented pill bar used to break dense companion screens into focused sub-views
 * without long vertical scrolling.
 */
@Composable
fun SegmentedSubTabBar(
    tabs: List<Pair<String, String>>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        tabs.forEach { (id, label) ->
            val selected = id == selectedId
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = if (selected) PrimaryDeep else InkFaint,
                maxLines = 1,
                modifier = Modifier
                    .background(
                        color = if (selected) PrimarySoft else SurfaceAlt,
                        shape = RoundedCornerShape(999.dp),
                    )
                    .border(
                        width = 1.dp,
                        color = if (selected) Primary.copy(alpha = 0.28f) else LineSoft,
                        shape = RoundedCornerShape(999.dp),
                    )
                    .clickable { onSelect(id) }
                    .padding(horizontal = 14.dp, vertical = 7.dp),
            )
        }
    }
}

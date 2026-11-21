package com.sciark.android.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectSummary
import com.sciark.android.ui.formatUpdatedAt
import com.sciark.android.ui.theme.Gold
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Paper
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.SignalDark

@Composable
fun PaperBackground(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    Box(
        modifier = modifier.fillMaxSize().background(Paper),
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
            .background(Paper)
            .windowInsetsPadding(WindowInsets.statusBars),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = eyebrow,
                    style = MaterialTheme.typography.labelMedium,
                    color = Muted,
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
    TextButton(onClick = onClick, contentPadding = PaddingValues(horizontal = 4.dp, vertical = 4.dp)) {
        Text(
            text = "← $label",
            style = MaterialTheme.typography.labelLarge,
            color = Pine,
        )
    }
}

@Composable
fun EyebrowLabel(text: String, color: Color = SignalDark) {
    Text(text = text, style = MaterialTheme.typography.labelMedium, color = color)
}

@Composable
fun SignalRule(modifier: Modifier = Modifier) {
    Row(modifier = modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Box(
            Modifier
                .width(34.dp)
                .height(2.dp)
                .background(SignalDark),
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
fun Pill(text: String, container: Color, contentColor: Color) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelSmall,
        color = contentColor,
        modifier = Modifier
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
            .background(GoldSoft, MaterialTheme.shapes.medium)
            .border(1.dp, Gold, MaterialTheme.shapes.medium)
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
        colors = CardDefaults.cardColors(containerColor = PaperRaised, contentColor = Ink),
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
fun ProjectCard(project: ProjectSummary, onOpen: () -> Unit) {
    Card(
        onClick = onOpen,
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.large,
        colors = CardDefaults.cardColors(containerColor = PaperRaised, contentColor = Ink),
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
                    container = PineSoft,
                    contentColor = PineDeep,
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
            .background(PaperRaised, MaterialTheme.shapes.large)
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
            .background(RustSoft, MaterialTheme.shapes.medium)
            .border(1.dp, Rust.copy(alpha = 0.45f), MaterialTheme.shapes.medium)
            .padding(14.dp),
    ) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = Rust)
        Spacer(Modifier.height(4.dp))
        Text(message, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        if (onRetry != null) {
            TextButton(onClick = onRetry, contentPadding = PaddingValues(0.dp)) {
                Text("重试", style = MaterialTheme.typography.labelLarge, color = Pine)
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
            color = Pine,
        )
        Spacer(Modifier.width(12.dp))
        Text("正在读取项目库…", style = MaterialTheme.typography.bodyMedium, color = InkFaint)
    }
}

@Composable
fun SectionHeader(index: String, title: String, description: String? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(index, style = MaterialTheme.typography.labelMedium, color = SignalDark)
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
            .background(PaperRaised, MaterialTheme.shapes.large)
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
        color = if (selected) PaperWhite else InkSoft,
        modifier = Modifier
            .clickable(onClick = onClick)
            .background(if (selected) Pine else PaperRaised, shape)
            .border(1.dp, if (selected) Pine else Line, shape)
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
            containerColor = Pine,
            contentColor = PaperWhite,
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

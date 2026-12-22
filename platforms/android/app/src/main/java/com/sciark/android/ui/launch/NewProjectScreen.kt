package com.sciark.android.ui.launch

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.sciark.android.data.NewProjectDraft
import com.sciark.android.data.ProjectMetadata
import com.sciark.android.data.ProjectWorkspaceRules
import com.sciark.android.ui.components.BackButton
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.ScreenGutter
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.Rust

/** 新建项目表单：标题 / 领域 / 问题 / 摘要 / 项目文件夹（可选） / 类型 / 阶段。 */
@Composable
fun NewProjectScreen(
    coreLabel: String,
    busy: Boolean,
    onBack: () -> Unit,
    onCreate: (NewProjectDraft) -> Unit,
    dataDir: String = "",
) {
    var title by rememberSaveable { mutableStateOf("") }
    var field by rememberSaveable { mutableStateOf("") }
    var question by rememberSaveable { mutableStateOf("") }
    var summary by rememberSaveable { mutableStateOf("") }
    var workspaceDir by rememberSaveable { mutableStateOf("") }
    var researchType by rememberSaveable {
        mutableStateOf(ProjectMetadata.researchTypes.first().value)
    }
    var stage by rememberSaveable { mutableStateOf(ProjectMetadata.stages.first().value) }
    var error by rememberSaveable { mutableStateOf<String?>(null) }

    fun submit() {
        if (title.isBlank() || field.isBlank() || question.isBlank()) {
            error = "项目标题、研究领域与研究问题不能为空"
            return
        }
        if (workspaceDir.isNotBlank()) {
            val folderError = ProjectWorkspaceRules.validate(workspaceDir)
            if (folderError != null) {
                error = folderError
                return
            }
        }
        error = null
        onCreate(
            NewProjectDraft(
                title = title,
                field = field,
                question = question,
                summary = summary,
                researchType = researchType,
                stage = stage,
                workspaceDir = workspaceDir.trim(),
            ),
        )
    }

    Column(modifier = Modifier.fillMaxSize()) {
        SciArkTopBar(
            eyebrow = "INTAKE · 研究立项",
            title = "新建研究项目",
            meta = "内核来源 $coreLabel",
            actions = { BackButton(label = "返回", onClick = onBack) },
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.navigationBars)
                .imePadding()
                .padding(horizontal = ScreenGutter)
                .padding(top = 20.dp, bottom = 28.dp),
        ) {
            Text(
                text = "先写下研究问题，再决定路径。",
                style = MaterialTheme.typography.headlineSmall,
                color = Ink,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = "标题、研究领域与问题为必填；其余字段可以稍后补充。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
            Spacer(Modifier.height(22.dp))

            FormField(
                label = "项目标题",
                hint = "必填",
                value = title,
                placeholder = "例如：城市热岛与通风廊道",
                onValueChange = { title = it },
                singleLine = true,
            )
            FormField(
                label = "研究领域",
                hint = "必填",
                value = field,
                placeholder = "例如：建筑与城市规划 / 文物保护 / 语言学",
                onValueChange = { field = it },
                singleLine = true,
            )
            FormField(
                label = "研究问题",
                hint = "必填",
                value = question,
                placeholder = "用一两句话写下要回答的问题",
                onValueChange = { question = it },
                minLines = 3,
            )
            FormField(
                label = "项目摘要",
                hint = "可选",
                value = summary,
                placeholder = "研究背景、样本或方法的简要说明",
                onValueChange = { summary = it },
                minLines = 2,
            )

            FormField(
                label = "项目文件夹",
                hint = "可选",
                value = workspaceDir,
                placeholder = "留空则使用默认目录：<数据目录>/projects/<项目ID>",
                onValueChange = { workspaceDir = it },
                singleLine = true,
            )
            Text(
                text = "默认保存在应用私有数据目录；如填写绝对路径（如 /storage/emulated/0/Documents/SciArkProjects），" +
                    "内核会创建该文件夹并把导出文件放在那里。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
            if (dataDir.isNotBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "数据目录（数据库位置）：$dataDir",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkSoft,
                )
            }
            Spacer(Modifier.height(18.dp))

            Text("研究类型", style = MaterialTheme.typography.labelLarge, color = Ink)
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ProjectMetadata.researchTypes.forEach { option ->
                    SelectChip(
                        selected = researchType == option.value,
                        label = option.label,
                        onClick = { researchType = option.value },
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            Text(
                text = ProjectMetadata.researchTypes
                    .firstOrNull { it.value == researchType }?.hint.orEmpty(),
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
            Spacer(Modifier.height(18.dp))

            Text("当前阶段", style = MaterialTheme.typography.labelLarge, color = Ink)
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ProjectMetadata.stages.forEach { option ->
                    SelectChip(
                        selected = stage == option.value,
                        label = option.label,
                        onClick = { stage = option.value },
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            Text(
                text = ProjectMetadata.stages.firstOrNull { it.value == stage }?.hint.orEmpty(),
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
            Spacer(Modifier.height(22.dp))

            val errorMessage = error
            if (errorMessage != null) {
                Text(
                    text = errorMessage,
                    style = MaterialTheme.typography.bodySmall,
                    color = Rust,
                )
                Spacer(Modifier.height(10.dp))
            }

            PrimaryActionButton(
                text = if (busy) "正在创建…" else "创建项目",
                enabled = !busy,
                onClick = ::submit,
            )
            Spacer(Modifier.height(10.dp))
            EyebrowLabel("项目将写入共享内核 · Android 端不直接落盘", color = Muted)
        }
    }
}

@Composable
private fun FormField(
    label: String,
    hint: String,
    value: String,
    placeholder: String,
    onValueChange: (String) -> Unit,
    singleLine: Boolean = false,
    minLines: Int = 1,
) {
    Column(modifier = Modifier.fillMaxWidth().padding(bottom = 16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = MaterialTheme.typography.labelLarge, color = Ink)
            Spacer(Modifier.width(8.dp))
            Text(hint, style = MaterialTheme.typography.labelSmall, color = Muted)
        }
        Spacer(Modifier.height(6.dp))
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier.fillMaxWidth(),
            placeholder = {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Muted,
                )
            },
            textStyle = MaterialTheme.typography.bodyLarge,
            singleLine = singleLine,
            minLines = minLines,
            shape = MaterialTheme.shapes.medium,
            keyboardOptions = KeyboardOptions(imeAction = if (singleLine) ImeAction.Next else ImeAction.Default),
            colors = OutlinedTextFieldDefaults.colors(
                focusedTextColor = Ink,
                unfocusedTextColor = Ink,
                focusedContainerColor = PaperRaised,
                unfocusedContainerColor = PaperRaised,
                cursorColor = Pine,
                focusedBorderColor = Pine,
                unfocusedBorderColor = Line,
            ),
        )
    }
}

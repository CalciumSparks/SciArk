package com.sciark.android.ui.workspace

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.CampusSource
import com.sciark.android.data.LiteratureSearchResult
import com.sciark.android.data.LiteratureSource
import com.sciark.android.data.PaperRecord
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.PdfImportUiState
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.RisFiles
import com.sciark.android.data.RisImportUiState
import com.sciark.android.data.SourceReport
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.LiteratureUiState
import com.sciark.android.ui.PapersLibraryUiState
import com.sciark.android.ui.components.DemoCoreNotice
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.SectionHeader
import com.sciark.android.ui.components.SelectChip
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.LineStrong
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.PaperWhite
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.SkyDeep
import com.sciark.android.ui.theme.SkySoft
import com.sciark.android.ui.theme.Gold
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * M2.2 文献库回调：PDF 导入与预览都不绕过共享内核。
 * 导入前由 SAF 复制到缓存，预览路径只来自 `papers.pdf`。
 */
data class PdfCallbacks(
    val onImport: (String, String) -> Unit,
    val onOpen: (StoredPaper) -> Unit,
    val onDismissImportError: () -> Unit,
    val onClosePreview: () -> Unit,
    val onPageCount: (Int) -> Unit,
    val onNextPage: () -> Unit,
    val onPreviousPage: () -> Unit,
    val onPreviewError: (String) -> Unit,
)

/**
 * M2.3a 文献库回调：RIS 文本由 SAF 读入后原样交给 `papers.importRis`，
 * 解析、去重与落库都在共享内核完成；这里只负责提交与关闭提示。
 */
data class RisCallbacks(
    val onImport: (String, String) -> Unit,
    val onDismiss: () -> Unit,
)

/**
 * M2 文献雷达。所有结果都来自共享内核的 `literature.search` 响应；
 * `literature.sources` 决定可勾选的数据源，`papers.import` 把选中条目收入当前课题。
 * DemoCore 没有联网检索能力，会返回 unsupported 错误，界面如实展示而不是伪造结果。
 */
@Composable
fun LiteratureRadarScreen(
    project: ProjectSummary,
    literature: LiteratureUiState,
    library: PapersLibraryUiState,
    pdfImport: PdfImportUiState,
    risImport: RisImportUiState,
    pdfPreview: PdfPreviewUiState,
    coreLabel: String,
    pdfCallbacks: PdfCallbacks,
    risCallbacks: RisCallbacks,
    onQueryChange: (String) -> Unit,
    onToggleSource: (String) -> Unit,
    onLimitChange: (Int) -> Unit,
    onSearch: () -> Unit,
    onTogglePaper: (Int) -> Unit,
    onToggleAll: () -> Unit,
    onImport: () -> Unit,
    onRetryLibrary: () -> Unit,
    onRetrySources: () -> Unit,
    onRetryCampusSources: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        SectionHeader(
            index = "M2",
            title = "文献雷达",
            description = "跨源检索后逐条核验，再把可信条目收入「${project.title}」。",
        )
        DemoCoreNotice(coreLabel)

        SourceDirectory(
            sources = literature.sources,
            selectedIds = literature.selectedSourceIds,
            loading = literature.sourcesLoading,
            error = literature.sourcesError,
            onToggleSource = onToggleSource,
            onRetry = onRetrySources,
        )

        CampusSourcesSection(
            sources = literature.campusSources,
            loading = literature.campusSourcesLoading,
            error = literature.campusSourcesError,
            onRetry = onRetryCampusSources,
        )

        QueryPanel(
            query = literature.query,
            limit = literature.limit,
            searching = literature.searching,
            onQueryChange = onQueryChange,
            onLimitChange = onLimitChange,
            onSearch = onSearch,
        )

        literature.error?.let { message ->
            ErrorNotice(message = message, title = "检索失败")
        }

        val result = literature.result
        if (result != null) {
            SearchOutcome(
                result = result,
                sources = literature.sources,
                selectedIndexes = literature.selectedIndexes,
                importing = literature.importing,
                importError = literature.importError,
                onTogglePaper = onTogglePaper,
                onToggleAll = onToggleAll,
                onImport = onImport,
            )
        }

        StoredLibrarySection(
            library = library,
            pdfImport = pdfImport,
            risImport = risImport,
            onImportPdf = pdfCallbacks.onImport,
            onOpenPdf = pdfCallbacks.onOpen,
            onDismissImportError = pdfCallbacks.onDismissImportError,
            onImportRis = risCallbacks.onImport,
            onDismissRis = risCallbacks.onDismiss,
            onRetry = onRetryLibrary,
        )

        NoteLine(
            "检索请求由共享内核发起，需要设备网络；结果去重与来源报告均由内核返回。" +
                "收入课题后由 papers.list 读回真实题录，Android 端不直接写入数据库。" +
                "RIS 文本同样交给 papers.importRis 解析去重；PDF 预览使用设备端 " +
                "PdfRenderer 渲染内核 attachments 中的真实文件。",
        )
    }

    PdfPreviewDialog(
        state = pdfPreview,
        onClose = pdfCallbacks.onClosePreview,
        onPageCount = pdfCallbacks.onPageCount,
        onNextPage = pdfCallbacks.onNextPage,
        onPreviousPage = pdfCallbacks.onPreviousPage,
        onError = pdfCallbacks.onPreviewError,
    )
}

@Composable
private fun SourceDirectory(
    sources: List<LiteratureSource>,
    selectedIds: Set<String>,
    loading: Boolean,
    error: String?,
    onToggleSource: (String) -> Unit,
    onRetry: () -> Unit,
) {
    SectionCard {
        EyebrowLabel("数据源")
        when {
            loading -> Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text("正在读取数据源目录…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }

            sources.isNotEmpty() -> {
                sources.forEach { source ->
                    SourceRow(
                        source = source,
                        checked = source.id in selectedIds,
                        onToggle = { onToggleSource(source.id) },
                    )
                }
            }

            error != null -> ErrorNotice(
                message = error,
                onRetry = onRetry,
                title = "数据源不可用",
            )

            else -> Text(
                "尚未读取数据源目录。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
    }
}

@Composable
private fun SourceRow(source: LiteratureSource, checked: Boolean, onToggle: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = { onToggle() },
            enabled = source.enabled,
            colors = CheckboxDefaults.colors(
                checkedColor = Pine,
                uncheckedColor = LineStrong,
                checkmarkColor = PaperWhite,
                disabledCheckedColor = Pine.copy(alpha = 0.35f),
                disabledUncheckedColor = LineSoft,
            ),
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = source.name,
                style = MaterialTheme.typography.bodyMedium,
                color = if (source.enabled) Ink else Muted,
            )
            if (!source.enabled && !source.reason.isNullOrBlank()) {
                Text(
                    text = source.reason,
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )
            }
        }
        Pill(
            text = source.id,
            container = if (source.enabled) PineSoft else PaperDeep,
            contentColor = if (source.enabled) PineDeep else InkFaint,
        )
    }
}

@Composable
private fun CampusSourcesSection(
    sources: List<CampusSource>,
    loading: Boolean,
    error: String?,
    onRetry: () -> Unit,
) {
    var open by remember { mutableStateOf(false) }
    var launchError by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current

    SectionCard {
        EyebrowLabel("校园认证源")
        Text(
            "共 ${sources.size} 个已核验入口。登录、验证码和机构权限都在系统浏览器中完成；" +
                "SciArk 不接收也不保存账号、Cookie 或 WebVPN 会话。",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
        Spacer(Modifier.height(8.dp))
        when {
            loading -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text("正在读取校园源目录…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }

            error != null -> ErrorNotice(message = error, onRetry = onRetry, title = "校园源不可用")

            else -> Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    if (sources.isEmpty()) "内核未返回校园源目录。" else "在浏览器登录后导出 RIS，再回到下方「导入 RIS」。",
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { open = true }, enabled = sources.isNotEmpty()) {
                    Text("查看校园源")
                }
            }
        }
        launchError?.let { message ->
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = message, title = "无法打开浏览器")
        }
    }

    if (open) {
        AlertDialog(
            onDismissRequest = { open = false },
            title = { Text("校园认证源 · ${sources.size} 个") },
            text = {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 460.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(
                        "SciArk 只打开入口页；登录态留在浏览器。需要导出时，在数据库页面导出 RIS 后回到文献雷达导入。",
                        style = MaterialTheme.typography.bodySmall,
                        color = Muted,
                    )
                    Spacer(Modifier.height(8.dp))
                    sources.forEach { source ->
                        val entry = source.searchUrl.replace(Regex("\\{[^}]+\\}"), "").trim()
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(source.label, style = MaterialTheme.typography.bodyMedium, color = Ink)
                                Text(
                                    "${campusGroupLabel(source.group)} · ${source.id}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = Muted,
                                )
                            }
                            if (source.manual) {
                                Pill(text = "手动", container = PaperDeep, contentColor = InkFaint)
                            }
                            Spacer(Modifier.width(6.dp))
                            TextButton(
                                onClick = {
                                    if (entry.isBlank()) {
                                        launchError = "「${source.label}」没有可打开的入口地址。"
                                        return@TextButton
                                    }
                                    runCatching {
                                        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(entry)))
                                    }.onFailure {
                                        launchError = "没有可用浏览器，或入口地址无效。"
                                    }
                                },
                            ) { Text("打开") }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { open = false }) { Text("关闭") }
            },
        )
    }
}

private fun campusGroupLabel(group: String): String = when (group) {
    "channel" -> "主渠道"
    "foreign" -> "外文"
    "chinese" -> "中文"
    "trial" -> "试用"
    else -> group.ifBlank { "校园" }
}

@Composable
private fun QueryPanel(
    query: String,
    limit: Int,
    searching: Boolean,
    onQueryChange: (String) -> Unit,
    onLimitChange: (Int) -> Unit,
    onSearch: () -> Unit,
) {
    SectionCard {
        OutlinedTextField(
            value = query,
            onValueChange = onQueryChange,
            modifier = Modifier.fillMaxWidth(),
            label = { Text("检索词") },
            placeholder = { Text("例如 urban heat island ventilation") },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyMedium,
            colors = OutlinedTextFieldDefaults.colors(
                focusedTextColor = Ink,
                unfocusedTextColor = Ink,
                focusedContainerColor = PaperRaised,
                unfocusedContainerColor = PaperRaised,
                cursorColor = Pine,
                focusedBorderColor = Pine,
                unfocusedBorderColor = Line,
            ),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        )
        Text(
            "至少 2 个字符 · 返回条数",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            modifier = Modifier.padding(top = 10.dp, bottom = 6.dp),
        )
        Row(
            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(10, 20, 30, 50).forEach { option ->
                SelectChip(
                    selected = limit == option,
                    label = option.toString(),
                    onClick = { onLimitChange(option) },
                )
            }
        }
        PrimaryActionButton(
            text = if (searching) "正在检索…" else "检索文献",
            onClick = onSearch,
            enabled = !searching,
            modifier = Modifier.padding(top = 12.dp),
        )
    }
}

@Composable
private fun SearchOutcome(
    result: LiteratureSearchResult,
    sources: List<LiteratureSource>,
    selectedIndexes: Set<Int>,
    importing: Boolean,
    importError: String?,
    onTogglePaper: (Int) -> Unit,
    onToggleAll: () -> Unit,
    onImport: () -> Unit,
) {
    val sourceNames = sources.associate { it.id to it.name }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "检索结果",
            style = MaterialTheme.typography.titleMedium,
            color = Ink,
            modifier = Modifier.weight(1f),
        )
        Pill(
            text = "${result.results.size} 条 · 去重 ${result.duplicatesRemoved}",
            container = GoldSoft,
            contentColor = Gold,
        )
    }

    if (result.reports.isNotEmpty()) {
        SectionCard {
            EyebrowLabel("逐源报告")
            result.reports.forEach { report ->
                SourceReportRow(report = report, displayName = sourceNames[report.source] ?: report.source)
            }
        }
    }

    if (result.results.isEmpty()) {
        TintedNote(
            text = "没有检索到可展示的文献。可以更换检索词或调整数据源后重试。",
            container = PaperDeep,
            contentColor = InkFaint,
        )
    } else {
        result.results.forEachIndexed { index, paper ->
            PaperCard(
                paper = paper,
                selected = index in selectedIndexes,
                onToggle = { onTogglePaper(index) },
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TextButton(onClick = onToggleAll) {
                Text(
                    text = if (selectedIndexes.size >= result.results.size) "取消全选" else "全选",
                    color = Pine,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
            Text(
                text = "已选 ${selectedIndexes.size} / ${result.results.size}",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
        }

        importError?.let { message ->
            ErrorNotice(message = message, title = "导入失败")
        }

        PrimaryActionButton(
            text = if (importing) "正在收入…" else "收入当前课题",
            onClick = onImport,
            enabled = !importing && selectedIndexes.isNotEmpty(),
            modifier = Modifier.padding(top = 2.dp),
        )
    }
}

@Composable
private fun SourceReportRow(report: SourceReport, displayName: String) {
    val (container, content) = when (report.status) {
        "ok" -> PineSoft to PineDeep
        "empty" -> PaperDeep to InkFaint
        else -> RustSoft to Rust
    }
    val label = when (report.status) {
        "ok" -> "已返回"
        "empty" -> "无结果"
        else -> "失败"
    }
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "$displayName · ${report.count} 条 · ${report.ms} ms",
                style = MaterialTheme.typography.bodyMedium,
                color = InkSoft,
            )
            if (!report.message.isNullOrBlank()) {
                Text(
                    text = report.message,
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )
            }
        }
        Pill(text = label, container = container, contentColor = content)
    }
}

@Composable
private fun PaperCard(paper: PaperRecord, selected: Boolean, onToggle: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(if (selected) PineSoft else PaperRaised, MaterialTheme.shapes.large)
            .border(
                width = 1.dp,
                color = if (selected) Pine.copy(alpha = 0.55f) else LineSoft,
                shape = MaterialTheme.shapes.large,
            )
            .clickable(onClick = onToggle)
            .padding(14.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Checkbox(
            checked = selected,
            onCheckedChange = { onToggle() },
            colors = CheckboxDefaults.colors(
                checkedColor = Pine,
                uncheckedColor = LineStrong,
                checkmarkColor = PaperWhite,
            ),
        )
        Spacer(Modifier.width(8.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Pill(
                    text = paper.source.ifBlank { "web" },
                    container = SkySoft,
                    contentColor = SkyDeep,
                )
                paper.year?.let { year ->
                    Spacer(Modifier.width(8.dp))
                    Text(
                        text = year.toString(),
                        style = MaterialTheme.typography.labelLarge,
                        color = Muted,
                    )
                }
            }
            Text(
                text = paper.title,
                style = MaterialTheme.typography.titleSmall,
                color = Ink,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = 6.dp),
            )
            if (paper.authors.isNotEmpty()) {
                Text(
                    text = paper.authors.joinToString("、"),
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 3.dp),
                )
            }
            val meta = buildList {
                if (paper.venue.isNotBlank()) add(paper.venue)
                paper.doi?.takeIf { it.isNotBlank() }?.let { add("DOI $it") }
            }.joinToString(" · ")
            if (meta.isNotBlank()) {
                Text(
                    text = meta,
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 2.dp),
                )
            }
            if (paper.abstractText.isNotBlank()) {
                Text(
                    text = paper.abstractText,
                    style = MaterialTheme.typography.bodySmall,
                    color = InkSoft,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            paper.url?.takeIf { it.isNotBlank() }?.let { url ->
                Text(
                    text = url,
                    style = MaterialTheme.typography.bodySmall,
                    color = Pine,
                    fontFamily = FontFamily.Monospace,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
        }
    }
}

/**
 * M2.1 已收入文献：只渲染 `papers.list` 的真实响应。
 * M2.2 增加 SAF「导入 PDF」与 PDF 徽标/预览入口；导入失败、无内核能力都如实显示。
 * M2.3a 增加 SAF「导入 RIS」：文本交 `papers.importRis`，新增/全重复/空结果都按内核计数展示。
 */
@Composable
private fun StoredLibrarySection(
    library: PapersLibraryUiState,
    pdfImport: PdfImportUiState,
    risImport: RisImportUiState,
    onImportPdf: (String, String) -> Unit,
    onOpenPdf: (StoredPaper) -> Unit,
    onDismissImportError: () -> Unit,
    onImportRis: (String, String) -> Unit,
    onDismissRis: () -> Unit,
    onRetry: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var copying by remember { mutableStateOf(false) }
    var pickError by remember { mutableStateOf<String?>(null) }
    var readingRis by remember { mutableStateOf(false) }
    var risPickError by remember { mutableStateOf<String?>(null) }
    val pdfPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        pickError = null
        copying = true
        scope.launch {
            runCatching {
                withContext(Dispatchers.IO) { PdfPicker.copyToCache(context, uri) }
            }.onSuccess { (file, displayName) ->
                onImportPdf(file.absolutePath, displayName)
            }.onFailure { failure ->
                pickError = "PDF 选择失败：${failure.message ?: "无法读取所选文件"}"
            }
            copying = false
        }
    }
    val risPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        risPickError = null
        readingRis = true
        scope.launch {
            runCatching {
                withContext(Dispatchers.IO) { RisPicker.read(context, uri) }
            }.onSuccess { picked ->
                onImportRis(picked.text, picked.displayName)
            }.onFailure { failure ->
                risPickError = "RIS 选择失败：${failure.message ?: "无法读取所选文件"}"
            }
            readingRis = false
        }
    }
    val busy = copying || pdfImport.importing
    val risBusy = readingRis || risImport.importing

    SectionCard {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            EyebrowLabel("已收入文献")
            Spacer(Modifier.weight(1f))
            when {
                library.loading -> Text(
                    text = "读取中…",
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )

                library.error == null && library.loaded -> Pill(
                    text = "${library.total} 篇",
                    container = PineSoft,
                    contentColor = PineDeep,
                )
            }
        }
        Text(
            text = "来自共享内核 papers.list 的课题内文献库",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            modifier = Modifier.padding(top = 2.dp),
        )
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            SelectChip(
                selected = false,
                label = if (busy) "正在读取 PDF…" else "＋ 导入 PDF",
                onClick = {
                    if (!busy) {
                        pickError = null
                        pdfPicker.launch(arrayOf(PdfFiles.MIME))
                    }
                },
            )
            SelectChip(
                selected = false,
                label = when {
                    readingRis -> "正在读取 RIS…"
                    risImport.importing -> "正在解析 RIS…"
                    else -> "＋ 导入 RIS"
                },
                onClick = {
                    if (!risBusy) {
                        risPickError = null
                        risPicker.launch(RisFiles.MIME_TYPES)
                    }
                },
            )
        }
        Text(
            text = "PDF：SAF 复制后交内核 · ≤ 50 MB　　RIS：交内核解析去重 · ≤ 10 MB",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            modifier = Modifier.padding(top = 4.dp),
        )
        val importMessage = pickError ?: pdfImport.error
        if (importMessage != null) {
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = importMessage, title = "PDF 导入失败")
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                TextButton(onClick = {
                    pickError = null
                    onDismissImportError()
                }) { Text("清除提示") }
            }
        }
        val risMessage = risPickError ?: risImport.error
        if (risMessage != null) {
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = risMessage, title = "RIS 导入失败")
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                TextButton(onClick = {
                    risPickError = null
                    onDismissRis()
                }) { Text("清除提示") }
            }
        }
        risImport.outcome?.let { outcome ->
            Spacer(Modifier.height(6.dp))
            Text(
                text = buildString {
                    append(outcome.title)
                    if (risImport.fileName.isNotBlank()) append(" · ${risImport.fileName}")
                },
                style = MaterialTheme.typography.labelLarge,
                color = when {
                    outcome.hasImported -> PineDeep
                    outcome.duplicateOnly -> Gold
                    else -> Rust
                },
            )
            Spacer(Modifier.height(4.dp))
            TintedNote(
                text = outcome.message,
                container = when {
                    outcome.hasImported -> PineSoft
                    outcome.duplicateOnly -> GoldSoft
                    else -> RustSoft
                },
                contentColor = when {
                    outcome.hasImported -> PineDeep
                    outcome.duplicateOnly -> Gold
                    else -> Rust
                },
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                TextButton(onClick = onDismissRis) { Text("关闭提示") }
            }
        }
        Spacer(Modifier.height(6.dp))

        when {
            library.loading -> Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "正在读取本地文献库…",
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )
            }

            library.error != null -> ErrorNotice(
                message = library.error,
                onRetry = onRetry,
                title = "文献库读取失败",
            )

            library.loaded && library.papers.isEmpty() -> TintedNote(
                text = "当前课题还没有收入文献。检索并勾选条目收入，或用「导入 PDF」直接收下本地 PDF。",
                container = PaperDeep,
                contentColor = InkFaint,
            )

            library.papers.isNotEmpty() -> {
                library.papers.forEachIndexed { index, paper ->
                    if (index > 0) {
                        Spacer(Modifier.height(6.dp))
                    }
                    StoredPaperRow(paper = paper, onOpenPdf = onOpenPdf)
                }
                if (library.papers.size < library.total) {
                    Text(
                        text = "共 ${library.total} 篇，当前显示前 ${library.papers.size} 篇。",
                        style = MaterialTheme.typography.bodySmall,
                        color = Muted,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }
            }

            else -> Text(
                text = "尚未读取文献库。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
    }
}

/** 单条已存文献：来源、年份、题名、出版物（与作者），有 PDF 时显示真实徽标与预览入口。 */
@Composable
private fun StoredPaperRow(paper: StoredPaper, onOpenPdf: (StoredPaper) -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Pill(
                text = paper.source.ifBlank { "manual" },
                container = SkySoft,
                contentColor = SkyDeep,
            )
            if (paper.tags.isNotEmpty()) {
                Spacer(Modifier.width(8.dp))
                Pill(
                    text = paper.tags.joinToString("、"),
                    container = GoldSoft,
                    contentColor = Gold,
                )
            }
            Spacer(Modifier.width(8.dp))
            Text(
                text = paper.year?.toString() ?: "年份未填",
                style = MaterialTheme.typography.labelLarge,
                color = Muted,
            )
            if (paper.hasPdf) {
                Spacer(Modifier.width(8.dp))
                Pill(
                    text = paper.pdfSize?.takeIf { it > 0 }
                        ?.let { "PDF · ${PdfFiles.formatSize(it)}" }
                        ?: "PDF",
                    container = PineSoft,
                    contentColor = PineDeep,
                )
            }
        }
        Text(
            text = paper.title.ifBlank { "（无题名）" },
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 4.dp),
        )
        val meta = buildList {
            add(paper.venue.ifBlank { "出版物未填" })
            if (paper.authors.isNotEmpty()) add(paper.authors.joinToString("、"))
        }.joinToString(" · ")
        Text(
            text = meta,
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(top = 2.dp),
        )
        if (paper.hasPdf) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "内核 attachments 中的真实 PDF",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
                Spacer(Modifier.weight(1f))
                TextButton(onClick = { onOpenPdf(paper) }) { Text("预览 PDF") }
            }
        }
    }
}

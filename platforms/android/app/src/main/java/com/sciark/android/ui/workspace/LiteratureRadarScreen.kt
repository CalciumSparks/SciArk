package com.sciark.android.ui.workspace

import android.net.Uri
import android.widget.Toast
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
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.sciark.android.data.CampusCalibrationResult
import com.sciark.android.data.CampusLinks
import com.sciark.android.data.CampusPageBridge
import com.sciark.android.data.CampusSessionState
import com.sciark.android.data.CampusSessionUiState
import com.sciark.android.data.CampusSource
import com.sciark.android.data.FullTextSourceCapability
import com.sciark.android.data.LiteratureSearchResult
import com.sciark.android.data.LiteratureSource
import com.sciark.android.data.PaperRecord
import com.sciark.android.data.PdfFiles
import com.sciark.android.data.PdfImportUiState
import com.sciark.android.data.PdfPreviewUiState
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.RankedPaper
import com.sciark.android.data.RisFiles
import com.sciark.android.data.RisImportUiState
import com.sciark.android.data.SourceReport
import com.sciark.android.data.StoredPaper
import com.sciark.android.ui.CampusUiState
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
import com.sciark.android.ui.components.WindowsCompletionNote
import com.sciark.android.ui.fullTextAccessLabel
import com.sciark.android.ui.fullTextAcquisitionLabel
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
import com.sciark.android.ui.theme.Signal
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
    /** M3.3 PDF 标注；默认空实现，旧调用方无需改动。 */
    val annotation: PdfAnnotationCallbacks = PdfAnnotationCallbacks(),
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
 * M2.4 学校选择 + M2.5 校园源 + M2.3.0 应用内登录回调。
 * 学校检索、应用与清除都交给共享内核；校园源改在应用内浏览器打开，
 * 不再把入口页交给系统浏览器；登录会话只保存在本机（无 Cookie/令牌）。
 */
data class CampusCallbacks(
    val onQueryChange: (String) -> Unit,
    val onSearch: () -> Unit,
    val onApplySchool: (String) -> Unit,
    val onRequestClear: () -> Unit,
    val onConfirmClear: () -> Unit,
    val onDismissClear: () -> Unit,
    val onOpenSource: (String) -> Unit,
    /** M2.3.0：「在应用内登录」——只在用户点击后打开隔离窗口。 */
    val onOpenLogin: () -> Unit = {},
    /** M2.3.0：「退出并清除」——清本机记录 + WebView Cookie/WebStorage。 */
    val onLogout: () -> Unit = {},
    /** 清掉上一次确认/拦截的中文反馈。 */
    val onDismissSessionFeedback: () -> Unit = {},
    /** 勾选/取消随聚合检索自动打开的校园数据库。 */
    val onToggleCampusSource: (String) -> Unit = {},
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
    campus: CampusUiState,
    campusCallbacks: CampusCallbacks,
    session: CampusSessionUiState,
    onSmartSearch: () -> Unit = {},
    /** 0.23：保存当前检索报告并生成缩进 JSON（剪贴板复制由本屏完成）。 */
    onExportReport: () -> Unit = {},
    /** 0.23：剪贴板复制完成后清理一次性 reportExportJson。 */
    onConsumeReportJson: () -> Unit = {},
    onDismissReportNotice: () -> Unit = {},
) {
    val clipboard = LocalClipboardManager.current
    val context = LocalContext.current
    LaunchedEffect(literature.reportExportJson) {
        val json = literature.reportExportJson ?: return@LaunchedEffect
        clipboard.setText(AnnotatedString(json))
        Toast.makeText(context, "已复制 JSON 报告到剪贴板", Toast.LENGTH_SHORT).show()
        onConsumeReportJson()
    }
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
        NoteLine(
            "免费来源默认全部勾选并并行聚合；在「校园认证 → 查看校园源」勾选数据库后，聚合检索与 AI 智能检索会依次在隔离校园窗口自动打开并提取，" +
                "遇到登录页或验证码会暂停等你手动完成。",
        )

        SourceDirectory(
            sources = literature.sources,
            selectedIds = literature.selectedSourceIds,
            loading = literature.sourcesLoading,
            error = literature.sourcesError,
            onToggleSource = onToggleSource,
            onRetry = onRetrySources,
        )

        CampusSchoolSection(
            campus = campus,
            sources = literature.campusSources,
            selectedCampusSourceIds = literature.selectedCampusSourceIds,
            sourcesLoading = literature.campusSourcesLoading,
            sourcesError = literature.campusSourcesError,
            onRetrySources = onRetryCampusSources,
            callbacks = campusCallbacks,
            session = session,
            calibration = literature.calibration,
        )

        FullTextCapabilitiesSection(capabilities = literature.fullTextCapabilities)

        QueryPanel(
            query = literature.query,
            limit = literature.limit,
            searching = literature.searching,
            smartRunning = literature.smartRunning,
            progress = literature.progress,
            smartQueries = literature.smartQueries,
            onQueryChange = onQueryChange,
            onLimitChange = onLimitChange,
            onSearch = onSearch,
            onSmartSearch = onSmartSearch,
        )

        literature.error?.let { message ->
            ErrorNotice(message = message, title = "检索失败")
        }

        val hasSmartSummary = literature.smartSummary.isNotBlank()
        val smartAttempted = hasSmartSummary || literature.smartModelUsed || literature.smartRankUsed ||
            literature.smartQueries.isNotEmpty()
        if (smartAttempted) {
            SectionCard {
                EyebrowLabel("AI 自动分析")
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Pill(
                        text = "模型检索式：" + if (literature.smartModelUsed) "已用" else "本地回退",
                        container = if (literature.smartModelUsed) PineSoft else GoldSoft,
                        contentColor = if (literature.smartModelUsed) PineDeep else Gold,
                    )
                    Pill(
                        text = "模型排序：" + if (literature.smartRankUsed) "已用" else "本地回退",
                        container = if (literature.smartRankUsed) PineSoft else GoldSoft,
                        contentColor = if (literature.smartRankUsed) PineDeep else Gold,
                    )
                }
                if (literature.smartSummary.isNotBlank()) {
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = literature.smartSummary,
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                    )
                }
            }
        }

        literature.campusBatchStatus?.takeIf { it.isNotBlank() && !literature.searching }?.let { status ->
            TintedNote(text = status, container = PineSoft, contentColor = PineDeep)
        }

        val result = literature.result
        if (result != null) {
            SearchOutcome(
                result = result,
                sources = literature.sources,
                campusSources = literature.campusSources,
                smartDetails = literature.smartDetails,
                selectedIndexes = literature.selectedIndexes,
                importing = literature.importing,
                importError = literature.importError,
                importNotice = literature.importNotice,
                library = library,
                exportBusy = literature.reportExporting,
                exportNotice = literature.reportExportNotice,
                exportError = literature.reportExportError,
                onTogglePaper = onTogglePaper,
                onToggleAll = onToggleAll,
                onImport = onImport,
                onExportReport = onExportReport,
                onDismissReportNotice = onDismissReportNotice,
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
        Spacer(Modifier.height(8.dp))
        WindowsCompletionNote(
            "大批量下载全文、PDF 版面检测/OCR 与批量整理在 Windows 完成；Android 可做单篇/少量收入、RIS 与 PDF 导入。",
        )
    }

    PdfPreviewDialog(
        state = pdfPreview,
        onClose = pdfCallbacks.onClosePreview,
        onPageCount = pdfCallbacks.onPageCount,
        onNextPage = pdfCallbacks.onNextPage,
        onPreviousPage = pdfCallbacks.onPreviousPage,
        onError = pdfCallbacks.onPreviewError,
        annotationCallbacks = pdfCallbacks.annotation,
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
                    text = source.reason.orEmpty(),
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

/**
 * 0.23：全文来源能力矩阵（来自 `fulltext.capabilities`，只读）。
 * 旧内核没有该方法时显示诚实说明，不伪造来源。
 */
@Composable
private fun FullTextCapabilitiesSection(capabilities: List<FullTextSourceCapability>) {
    SectionCard {
        EyebrowLabel("全文来源能力")
        Spacer(Modifier.height(4.dp))
        if (capabilities.isEmpty()) {
            Text(
                text = "尚未读取全文来源能力矩阵（旧内核可能未提供 fulltext.capabilities）。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
            return@SectionCard
        }
        val fullCount = capabilities.count { it.access.trim().lowercase() == "full" }
        val hybridCount = capabilities.count { it.access.trim().lowercase() == "hybrid" }
        val metadataCount = capabilities.count { it.access.trim().lowercase() == "metadata" }
        Text(
            text = "${capabilities.size} 个来源 · 开放全文 $fullCount · 混合 $hybridCount · 仅题录 $metadataCount",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
        Spacer(Modifier.height(4.dp))
        capabilities.forEach { capability ->
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = capability.name.ifBlank { capability.id.ifBlank { "未命名来源" } } +
                            if (capability.id.isNotBlank() && capability.name.isNotBlank()) " · ${capability.id}" else "",
                        style = MaterialTheme.typography.bodyMedium,
                        color = Ink,
                    )
                    Text(
                        text = fullTextAccessLabel(capability.access) + " · " +
                            fullTextAcquisitionLabel(capability.acquisition),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                    if (capability.note.isNotBlank()) {
                        Text(
                            text = capability.note,
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                }
                if (capability.campus) {
                    Pill(text = "校园源", container = GoldSoft, contentColor = Gold)
                }
            }
        }
        Spacer(Modifier.height(2.dp))
        NoteLine("能力矩阵为内核编译期静态目录；Android 不抓取、不校验、不归档全文。")
    }
}

/** 0.23：校园站点校准摘要，只在 `campus.calibration` 返回数据时展示。 */
private fun campusCalibrationLine(calibration: CampusCalibrationResult?): String? {
    if (calibration == null) return null
    val adapters = calibration.adapterCount
    val fixtures = calibration.fixtureCount
    val pending = calibration.pendingCalibrationCount
    return "站点校准：$adapters 个适配器 · 夹具 $fixtures 个 · 真实站点待校准 $pending 个"
}

@Composable
private fun CampusSchoolSection(
    campus: CampusUiState,
    sources: List<CampusSource>,
    selectedCampusSourceIds: Set<String>,
    sourcesLoading: Boolean,
    sourcesError: String?,
    onRetrySources: () -> Unit,
    callbacks: CampusCallbacks,
    session: CampusSessionUiState,
    calibration: CampusCalibrationResult? = null,
) {
    var sourceDialogOpen by remember { mutableStateOf(false) }
    val selected = campus.selected
    val templates = selected?.templates.orEmpty()

    SectionCard {
        EyebrowLabel("校园认证 · M2.4")
        campusCalibrationLine(calibration)?.let { line ->
            Text(
                text = line,
                style = MaterialTheme.typography.labelSmall,
                color = InkSoft,
                modifier = Modifier.padding(bottom = 4.dp),
            )
        }
        Text(
            "先选择学校：内核会用该校的 WebVPN 主机与密钥推导数据库入口，再在应用内浏览器完成登录与提取。" +
                "SciArk 不接收账号、密码或 Cookie，浏览器只把页面上的公开题录交给内核。",
            style = MaterialTheme.typography.bodySmall,
            color = InkSoft,
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = campus.schoolQuery,
            onValueChange = callbacks.onQueryChange,
            modifier = Modifier.fillMaxWidth(),
            label = { Text("学校名称") },
            placeholder = { Text("例如 青岛科技大学") },
            singleLine = true,
            textStyle = MaterialTheme.typography.bodyMedium,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { callbacks.onSearch() }),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = Pine,
                unfocusedBorderColor = LineStrong,
                focusedTextColor = Ink,
                unfocusedTextColor = Ink,
            ),
        )
        Spacer(Modifier.height(6.dp))
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = if (campus.schoolQuery.trim().length < 2) {
                    "输入至少 2 个字符开始检索"
                } else {
                    "检索结果 ${campus.total} 所（按匹配度排序）"
                },
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = callbacks.onSearch, enabled = !campus.searching) {
                Text(if (campus.searching) "检索中…" else "检索")
            }
        }

        campus.searchError?.let { message ->
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = message, title = "学校检索失败")
        }

        if (campus.searching) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text("正在检索学校…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }
        }

        if (campus.searched && !campus.searching && campus.schools.isEmpty() && campus.searchError == null) {
            Text(
                "内核没有匹配的学校，可换用全称、简称或域名再试。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }

        campus.schools.forEach { school ->
            val using = selected?.name == school.name
            Row(
                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(school.name, style = MaterialTheme.typography.titleSmall, color = Ink)
                    Text(
                        text = schoolSummaryLine(school),
                        style = MaterialTheme.typography.labelSmall,
                        color = Muted,
                    )
                }
                if (using) {
                    Pill(text = "使用中", container = Signal, contentColor = Ink)
                } else {
                    TextButton(
                        onClick = { callbacks.onApplySchool(school.name) },
                        enabled = campus.applyingName == null,
                    ) {
                        Text(if (campus.applyingName == school.name) "应用中…" else "使用该校")
                    }
                }
            }
        }

        campus.applyError?.let { message ->
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = message, title = "切换学校失败")
        }
        campus.selectedError?.let { message ->
            Spacer(Modifier.height(6.dp))
            ErrorNotice(message = message, title = "学校选择读取失败")
        }

        Spacer(Modifier.height(8.dp))
        when {
            selected != null -> {
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(selected.name, style = MaterialTheme.typography.titleSmall, color = PineDeep)
                        Text(
                            listOfNotNull(
                                selected.vpnType.takeIf { it.isNotBlank() }?.let { "类型 $it" },
                                selected.vpnHost.takeIf { it.isNotBlank() }?.let { "VPN $it" },
                                CampusPageBridge.accessLabel(
                                    if (selected.templates.isNotEmpty()) "webvpn" else "portal",
                                ),
                            ).joinToString(" · "),
                            style = MaterialTheme.typography.labelSmall,
                            color = Muted,
                        )
                    }
                    TextButton(onClick = callbacks.onRequestClear) { Text("清除") }
                }
                Text(
                    "已派生 ${templates.size} 个数据库模板 · ${selected.entries.size} 个入口",
                    style = MaterialTheme.typography.labelSmall,
                    color = InkFaint,
                )
            }

            campus.selectedLoading -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text("正在读取内核里保存的学校…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }

            else -> Text(
                "尚未选择学校：校园源会退回目录地址，登录后仍可打开并提取。",
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
        if (campus.clearedLocally) {
            Spacer(Modifier.height(6.dp))
            TintedNote(
                text = "当前仅在本机隐藏了学校选择；内核还没有 campus.clearSchool 方法。",
                container = RustSoft,
                contentColor = Rust,
            )
        }
        campus.clearError?.let { message ->
            Spacer(Modifier.height(6.dp))
            TintedNote(text = message, container = RustSoft, contentColor = Rust)
        }

        CampusLoginSection(session = session, callbacks = callbacks)

        Spacer(Modifier.height(10.dp))
        when {
            sourcesLoading -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(
                    modifier = Modifier.size(16.dp),
                    strokeWidth = 2.dp,
                    color = Pine,
                )
                Spacer(Modifier.width(10.dp))
                Text("正在读取校园源目录…", style = MaterialTheme.typography.bodySmall, color = Muted)
            }

            sourcesError != null -> ErrorNotice(
                message = sourcesError,
                onRetry = onRetrySources,
                title = "校园源不可用",
            )

            else -> Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    if (sources.isEmpty()) {
                        "内核未返回校园源目录。"
                    } else {
                        "共 ${sources.size} 个已核验入口；已勾选 ${selectedCampusSourceIds.size} 个用于聚合自动检索。" +
                            "在应用内浏览器打开后可手动提取，也可在「查看校园源」中勾选后随聚合检索自动打开。"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { sourceDialogOpen = true }, enabled = sources.isNotEmpty()) {
                    Text("查看校园源")
                }
            }
        }
    }

    if (campus.clearConfirmOpen) {
        AlertDialog(
            onDismissRequest = callbacks.onDismissClear,
            title = { Text("清除学校选择？") },
            text = {
                Text("清除后校园源会退回目录地址；需要 WebVPN 派生入口时再重新选择学校。")
            },
            confirmButton = {
                TextButton(onClick = callbacks.onConfirmClear, enabled = !campus.clearing) {
                    Text(if (campus.clearing) "清除中…" else "确认清除")
                }
            },
            dismissButton = {
                TextButton(onClick = callbacks.onDismissClear) { Text("取消") }
            },
        )
    }

    if (sourceDialogOpen) {
        AlertDialog(
            onDismissRequest = { sourceDialogOpen = false },
            title = { Text("校园认证源 · ${sources.size} 个") },
            text = {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 460.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(
                        (if (selected == null) {
                            "未选择学校：将打开目录地址；在上方选择学校后会自动套用 WebVPN 模板。"
                        } else {
                            "已套用「${selected.name}」的 WebVPN 模板；登录在应用内窗口完成，" +
                                "本机只记录状态、来源与确认时间（不保存 Cookie/令牌）。"
                        }) + " 勾选条目的数据库会随「聚合检索 / AI 智能检索」自动打开并提取，遇到登录页或验证码会暂停等你手动完成。",
                        style = MaterialTheme.typography.bodySmall,
                        color = Muted,
                    )
                    Spacer(Modifier.height(8.dp))
                    sources.forEach { source ->
                        val resolved = CampusLinks.resolve(source.id, templates, source.searchUrl)
                        val derived = CampusLinks.hasTemplate(source.id, templates)
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(source.label, style = MaterialTheme.typography.bodyMedium, color = Ink)
                                Text(
                                    "${campusGroupLabel(source.group)} · ${source.id}" +
                                        if (derived) " · WebVPN" else "",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = Muted,
                                )
                                if (resolved.isBlank()) {
                                    Text("无可用地址", style = MaterialTheme.typography.labelSmall, color = Rust)
                                }
                            }
                            Checkbox(
                                checked = source.id in selectedCampusSourceIds,
                                onCheckedChange = { callbacks.onToggleCampusSource(source.id) },
                                colors = CheckboxDefaults.colors(
                                    checkedColor = Pine,
                                    uncheckedColor = LineStrong,
                                    checkmarkColor = PaperWhite,
                                ),
                            )
                            if (source.manual) {
                                Pill(text = "手动", container = PaperDeep, contentColor = InkFaint)
                            }
                            Spacer(Modifier.width(6.dp))
                            TextButton(
                                onClick = {
                                    sourceDialogOpen = false
                                    callbacks.onOpenSource(source.id)
                                },
                                enabled = resolved.isNotBlank(),
                            ) { Text("打开") }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { sourceDialogOpen = false }) { Text("关闭") }
            },
        )
    }
}

/**
 * M2.3.0「应用内登录」区块：状态、显式入口与清除。
 * 只有点击「在应用内登录」才会打开 WebView；「我已登录」在窗口内、且必须过白名单与页面桥检查。
 */
@Composable
private fun CampusLoginSection(
    session: CampusSessionUiState,
    callbacks: CampusCallbacks,
) {
    var logoutConfirmOpen by remember { mutableStateOf(false) }
    val (pillContainer, pillContent) = when (session.state) {
        CampusSessionState.AUTHENTICATED -> Signal to Ink
        CampusSessionState.EXPIRED, CampusSessionState.BLOCKED -> RustSoft to Rust
        else -> PaperDeep to InkFaint
    }
    Spacer(Modifier.height(10.dp))
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(
            "应用内登录",
            style = MaterialTheme.typography.titleSmall,
            color = Ink,
            modifier = Modifier.weight(1f),
        )
        Pill(text = session.stateLabel, container = pillContainer, contentColor = pillContent)
    }
    Spacer(Modifier.height(4.dp))
    Text(
        "由你在本应用内打开隔离窗口完成学校登录（含 SSO/MFA）；确认前必须已经停在校园落地页。" +
            "应用只记录状态、来源与时间，不保存 Cookie、令牌或密码。",
        style = MaterialTheme.typography.bodySmall,
        color = InkSoft,
    )
    if (session.record.state != CampusSessionState.UNAUTHENTICATED || session.record.origin.isNotBlank()) {
        Spacer(Modifier.height(4.dp))
        Text(
            session.detail,
            style = MaterialTheme.typography.labelSmall,
            color = Muted,
        )
    }
    Spacer(Modifier.height(6.dp))
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        PrimaryActionButton(
            text = if (session.confirming) "确认中…" else "在应用内登录",
            onClick = callbacks.onOpenLogin,
            modifier = Modifier.weight(1f),
            enabled = !session.confirming,
        )
        Spacer(Modifier.width(8.dp))
        TextButton(
            onClick = { logoutConfirmOpen = true },
            enabled = session.record.state != CampusSessionState.UNAUTHENTICATED || session.blocked,
        ) {
            Text("退出并清除")
        }
    }
    if (logoutConfirmOpen) {
        AlertDialog(
            onDismissRequest = { logoutConfirmOpen = false },
            title = { Text("退出并清除本地校园登录？") },
            text = {
                Text(
                    "会删除本机的登录记录，并清空校园窗口的 Cookie 与 WebStorage；" +
                        "不会影响学校账号，也不会改动已收入的文献。下次使用需要重新登录。",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        logoutConfirmOpen = false
                        callbacks.onLogout()
                    },
                ) { Text("退出并清除") }
            },
            dismissButton = {
                TextButton(onClick = { logoutConfirmOpen = false }) { Text("取消") }
            },
        )
    }
    session.message?.let { message ->
        Spacer(Modifier.height(4.dp))
        TintedNote(text = message, container = PineSoft, contentColor = PineDeep)
    }
    session.blockedMessage?.let { message ->
        Spacer(Modifier.height(4.dp))
        TintedNote(text = message, container = RustSoft, contentColor = Rust)
    }
    session.confirmError?.takeIf { it != session.blockedMessage }?.let { message ->
        Spacer(Modifier.height(4.dp))
        TintedNote(text = message, container = RustSoft, contentColor = Rust)
    }
    if (session.message != null || session.confirmError != null || session.blockedMessage != null) {
        TextButton(onClick = callbacks.onDismissSessionFeedback) { Text("知道了") }
    }
}

/** 学校行摘要：根域 / VPN 主机 / 访问方式 / 入口数，全部来自内核摘要字段。 */
private fun schoolSummaryLine(school: com.sciark.android.data.CampusSchoolSummary): String = buildString {
    school.roots.firstOrNull()?.takeIf { it.isNotBlank() }?.let { append("根域 $it") }
    school.vpnHost.takeIf { it.isNotBlank() }?.let {
        if (isNotEmpty()) append(" · ")
        append("VPN $it")
    }
    if (isNotEmpty()) append(" · ")
    append(CampusPageBridge.accessLabel(school.access))
    append(" · 入口 ${school.entryCount}")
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
    smartRunning: Boolean,
    progress: String?,
    smartQueries: List<String>,
    onQueryChange: (String) -> Unit,
    onLimitChange: (Int) -> Unit,
    onSearch: () -> Unit,
    onSmartSearch: () -> Unit,
) {
    var smartConfirmOpen by remember { mutableStateOf(false) }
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
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            PrimaryActionButton(
                text = if (searching && !smartRunning) "正在检索…" else "聚合检索",
                onClick = onSearch,
                enabled = !searching && !smartRunning,
                modifier = Modifier.weight(1f),
            )
            PrimaryActionButton(
                text = if (smartRunning) "AI 分析中…" else "AI 智能检索",
                onClick = { smartConfirmOpen = true },
                enabled = !searching && !smartRunning,
                modifier = Modifier.weight(1f),
            )
        }
        if (!progress.isNullOrBlank()) {
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (searching || smartRunning) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(14.dp),
                        strokeWidth = 2.dp,
                        color = Pine,
                    )
                    Spacer(Modifier.width(8.dp))
                }
                Text(
                    text = progress,
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )
            }
        }
        if (smartQueries.isNotEmpty()) {
            Spacer(Modifier.height(6.dp))
            Text(
                text = "检索式：" + smartQueries.joinToString(" ｜ "),
                style = MaterialTheme.typography.bodySmall,
                color = Muted,
            )
        }
    }
    if (smartConfirmOpen) {
        AlertDialog(
            onDismissRequest = { smartConfirmOpen = false },
            title = { Text("AI 智能检索与自动分析？") },
            text = {
                Text(
                    "会把研究问题、改写后的检索词，以及最多 30 篇候选文献的标题与摘要发送到你在「模型与隐私」中配置的聊天服务；" +
                        "不会发送 PDF 全文、校园登录状态或 Cookie。若模型未配置或调用失败，会如实回退到本地关键词排序。",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        smartConfirmOpen = false
                        onSmartSearch()
                    },
                ) { Text("确认并检索") }
            },
            dismissButton = {
                TextButton(onClick = { smartConfirmOpen = false }) { Text("取消") }
            },
        )
    }
}

@Composable
private fun SearchOutcome(
    result: LiteratureSearchResult,
    sources: List<LiteratureSource>,
    campusSources: List<CampusSource>,
    smartDetails: List<RankedPaper>,
    selectedIndexes: Set<Int>,
    importing: Boolean,
    importError: String?,
    onTogglePaper: (Int) -> Unit,
    onToggleAll: () -> Unit,
    onImport: () -> Unit,
    importNotice: String? = null,
    library: PapersLibraryUiState = PapersLibraryUiState(),
    exportBusy: Boolean = false,
    exportNotice: String? = null,
    exportError: String? = null,
    onExportReport: () -> Unit = {},
    onDismissReportNotice: () -> Unit = {},
) {
    val sourceNames = sources.associate { it.id to it.name } + campusSources.associate { it.id to it.label }
    val uniqueCount = result.totalUnique.takeIf { it > 0 } ?: result.results.size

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
            text = "返回 ${result.results.size} 条 · 去重 ${result.duplicatesRemoved} 条 · 原始 ${result.totalBeforeDedupe} · 唯一 $uniqueCount",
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

    if (result.contributions.isNotEmpty()) {
        SectionCard {
            EyebrowLabel("来源贡献")
            result.contributions.forEach { contribution ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = (sourceNames[contribution.source] ?: contribution.source) +
                            " · 原始 ${contribution.beforeDedupe} · 唯一 ${contribution.unique} · 合并 ${contribution.merged}",
                        style = MaterialTheme.typography.bodySmall,
                        color = InkSoft,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedButton(
            onClick = onExportReport,
            enabled = !exportBusy,
        ) {
            Text(if (exportBusy) "正在保存报告…" else "导出 JSON 报告")
        }
        Text(
            text = if (exportBusy) "正在保存到本机…" else "保存到本机并复制 JSON 到剪贴板",
            style = MaterialTheme.typography.bodySmall,
            color = Muted,
            modifier = Modifier.weight(1f),
        )
    }
    exportNotice?.takeIf { it.isNotBlank() }?.let { notice ->
        TintedNote(
            text = notice,
            container = PineSoft,
            contentColor = PineDeep,
        )
    }
    if (exportNotice != null || exportError != null) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.End,
        ) {
            TextButton(onClick = onDismissReportNotice) { Text("关闭提示") }
        }
    }
    exportError?.takeIf { it.isNotBlank() }?.let { message ->
        ErrorNotice(message = message, title = "报告导出失败")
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
                sourceLabel = sourceNames[paper.source] ?: paper.source.ifBlank { "web" },
                analysis = smartDetails.getOrNull(index),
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

        importNotice?.takeIf { it.isNotBlank() }?.let { notice ->
            TintedNote(
                text = if (library.loaded && library.error == null) {
                    "$notice · 当前课题文献库共 ${library.total} 篇"
                } else {
                    notice
                },
                container = PineSoft,
                contentColor = PineDeep,
            )
        }
        importError?.let { message ->
            ErrorNotice(message = message, title = "导入失败")
        }

        PrimaryActionButton(
            text = when {
                importing -> "正在收入…"
                importNotice != null && selectedIndexes.isEmpty() -> "已收入当前课题"
                else -> "收入当前课题"
            },
            onClick = onImport,
            enabled = !importing && selectedIndexes.isNotEmpty(),
            modifier = Modifier.padding(top = 2.dp),
        )
    }
}

@Composable
private fun SourceReportRow(report: SourceReport, displayName: String) {
    val (container, content) = when {
        report.rateLimited -> GoldSoft to Gold
        report.status == "ok" -> PineSoft to PineDeep
        report.status == "empty" -> PaperDeep to InkFaint
        else -> RustSoft to Rust
    }
    val label = when {
        report.rateLimited && report.status == "ok" -> "限流"
        report.rateLimited && report.status == "error" -> "限流"
        report.status == "ok" -> "已返回"
        report.status == "empty" -> "无结果"
        else -> "失败"
    }
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "$displayName · ${report.count} 条 · ${report.ms} ms" +
                    if (report.rateLimited) " · 限流" else "",
                style = MaterialTheme.typography.bodyMedium,
                color = InkSoft,
            )
            if (!report.message.isNullOrBlank()) {
                Text(
                    text = report.message.orEmpty(),
                    style = MaterialTheme.typography.bodySmall,
                    color = Muted,
                )
            }
            if (!report.suggestion.isNullOrBlank()) {
                Text(
                    text = "建议：${report.suggestion}",
                    style = MaterialTheme.typography.bodySmall,
                    color = InkFaint,
                )
            }
        }
        if (report.rateLimited) {
            Spacer(Modifier.width(6.dp))
        }
        Pill(text = label, container = container, contentColor = content)
    }
}

@Composable
private fun PaperCard(
    paper: PaperRecord,
    sourceLabel: String,
    analysis: RankedPaper?,
    selected: Boolean,
    onToggle: () -> Unit,
) {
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
                    text = sourceLabel,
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
            if (analysis != null && analysis.reason.isNotBlank()) {
                Text(
                    text = "匹配度 " + String.format(java.util.Locale.ROOT, "%.2f", analysis.score) +
                        " · " + analysis.reason,
                    style = MaterialTheme.typography.bodySmall,
                    color = PineDeep,
                    modifier = Modifier.padding(top = 4.dp),
                )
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

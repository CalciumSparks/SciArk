package com.sciark.android.ui.workspace

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import androidx.compose.ui.viewinterop.AndroidView
import com.sciark.android.data.CampusExtractResult
import com.sciark.android.data.CampusLinks
import com.sciark.android.data.CampusOriginAllowlist
import com.sciark.android.data.CampusPageBridge
import com.sciark.android.data.CampusPageProbe
import com.sciark.android.data.CampusPageSchema
import com.sciark.android.data.CampusProposePageSchemaResult
import com.sciark.android.data.CampusSessionState
import com.sciark.android.data.CampusSessionUiState
import com.sciark.android.ui.CampusBrowserUiState
import com.sciark.android.ui.components.BackButton
import com.sciark.android.ui.components.ErrorNotice
import com.sciark.android.ui.components.EyebrowLabel
import com.sciark.android.ui.components.NoteLine
import com.sciark.android.ui.components.Pill
import com.sciark.android.ui.components.PrimaryActionButton
import com.sciark.android.ui.components.SciArkTopBar
import com.sciark.android.ui.components.SectionCard
import com.sciark.android.ui.components.TintedNote
import com.sciark.android.ui.theme.GoldSoft
import com.sciark.android.ui.theme.Ink
import com.sciark.android.ui.theme.InkFaint
import com.sciark.android.ui.theme.InkSoft
import com.sciark.android.ui.theme.Line
import com.sciark.android.ui.theme.LineSoft
import com.sciark.android.ui.theme.Muted
import com.sciark.android.ui.theme.Paper
import com.sciark.android.ui.theme.PaperDeep
import com.sciark.android.ui.theme.PaperRaised
import com.sciark.android.ui.theme.Pine
import com.sciark.android.ui.theme.PineDeep
import com.sciark.android.ui.theme.PineSoft
import com.sciark.android.ui.theme.Rust
import com.sciark.android.ui.theme.RustSoft
import com.sciark.android.ui.theme.Signal
import com.sciark.android.ui.theme.SignalDark
import com.sciark.android.ui.theme.SkySoft

/**
 * M2.3.0 / M2.5 校园浏览器：在应用内打开学校 WebVPN / 数据库页面，负责 WebView 生命周期、
 * Cookie 持久化与页面桥脚本注入。登录状态只由用户点「我已登录」确认，地址栏始终可见真实地址，
 * 任何站外跳转都会被白名单拦截并给出中文提示。
 */
@Composable
fun CampusBrowserScreen(
    state: CampusBrowserUiState,
    session: CampusSessionUiState,
    onBack: () -> Unit,
    onExtractStart: () -> Unit,
    onExtractRaw: (String?) -> Unit,
    onAutoSearchRaw: (String?) -> Unit,
    onResumeAutoSearch: () -> Unit,
    onProbeStart: () -> Unit,
    onProbeRaw: (String?) -> Unit,
    onImport: () -> Unit,
    onSaveSchema: (CampusPageSchema) -> Unit,
    onDeleteSchema: (String) -> Unit,
    onRefreshSchemas: () -> Unit,
    onLoginConfirmStart: () -> Unit,
    onLoginConfirmRaw: (String?, String) -> Unit,
    onLogout: () -> Unit,
    onPageUrl: (String) -> Unit,
    onBlockedNavigation: (String) -> Unit,
    onDismissBlockedNavigation: () -> Unit,
    onDismissSessionFeedback: () -> Unit,
    aiEnabled: Boolean,
    aiModel: String,
    onAiRefine: () -> Unit,
) {
    val context = LocalContext.current
    val bridgeScript = remember {
        runCatching {
            context.assets.open(CampusPageBridge.ASSET_NAME).bufferedReader().use { it.readText() }
        }.getOrElse { "" }
    }
    val allowlist = remember(state.allowlistOrigins) { CampusOriginAllowlist.of(state.allowlistOrigins) }
    var address by rememberSaveable { mutableStateOf(state.url) }
    var pageTitle by remember { mutableStateOf(state.title) }
    var loading by remember { mutableStateOf(true) }
    var webView by remember { mutableStateOf<WebView?>(null) }
    var currentUrl by remember { mutableStateOf(state.pageUrl.ifBlank { state.url }) }

    fun navigateTo(input: String) {
        val normalized = CampusLinks.normalizeAddress(input)
        if (normalized.isEmpty()) return
        if (!allowlist.allows(normalized)) {
            onBlockedNavigation(normalized)
            return
        }
        address = normalized
        currentUrl = normalized
        webView?.loadUrl(normalized)
    }

    fun runExtract() {
        val view = webView ?: return
        onExtractStart()
        if (bridgeScript.isEmpty()) {
            onExtractRaw(null)
            return
        }
        view.evaluateJavascript(CampusPageBridge.injectScript(bridgeScript), null)
        view.evaluateJavascript(CampusPageBridge.extractScript()) { raw -> onExtractRaw(raw) }
    }

    fun runProbe() {
        val view = webView ?: return
        onProbeStart()
        if (bridgeScript.isEmpty()) {
            onProbeRaw(null)
            return
        }
        view.evaluateJavascript(CampusPageBridge.injectScript(bridgeScript), null)
        view.evaluateJavascript(CampusPageBridge.probeScript()) { raw -> onProbeRaw(raw) }
    }

    fun runConfirmLogin() {
        val view = webView ?: return
        onLoginConfirmStart()
        if (bridgeScript.isEmpty()) {
            onLoginConfirmRaw(null, currentUrl)
            return
        }
        view.evaluateJavascript(CampusPageBridge.injectScript(bridgeScript), null)
        view.evaluateJavascript(CampusPageBridge.probeScript()) { raw -> onLoginConfirmRaw(raw, currentUrl) }
    }

    // 聚合检索：页面加载完成后自动填写检索框或提取结果；每次请求只执行一次。
    var lastAutoKey by remember { mutableStateOf("") }
    LaunchedEffect(
        state.autoRequest,
        state.autoPhase,
        state.autoRunning,
        state.autoPaused,
        loading,
        webView,
    ) {
        val view = webView ?: return@LaunchedEffect
        if (!state.autoRunning || state.autoPaused || loading || state.autoRequest <= 0) {
            return@LaunchedEffect
        }
        val key = "${state.url}|${state.autoRequest}|${state.autoPhase}"
        if (lastAutoKey == key) return@LaunchedEffect
        if (bridgeScript.isEmpty()) {
            lastAutoKey = key
            onAutoSearchRaw(null)
            return@LaunchedEffect
        }
        when (state.autoPhase) {
            "search" -> {
                delay(800)
                if (lastAutoKey == key) return@LaunchedEffect
                lastAutoKey = key
                view.evaluateJavascript(CampusPageBridge.injectScript(bridgeScript), null)
                view.evaluateJavascript(CampusPageBridge.autoSearchScript(state.autoQuery)) { raw ->
                    onAutoSearchRaw(raw)
                }
            }
            "extract" -> {
                delay(1600)
                if (lastAutoKey == key) return@LaunchedEffect
                lastAutoKey = key
                onExtractStart()
                view.evaluateJavascript(CampusPageBridge.injectScript(bridgeScript), null)
                view.evaluateJavascript(CampusPageBridge.extractScript()) { raw ->
                    onExtractRaw(raw)
                }
            }
        }
    }

    // 退出并清除后 ViewModel 会抬高 reloadCount：回到入口页，不携带旧页面状态。
    LaunchedEffect(state.reloadCount) {
        if (state.reloadCount <= 0) return@LaunchedEffect
        address = state.url
        currentUrl = state.url
        webView?.loadUrl(state.url)
    }

    BackHandler {
        if (webView?.canGoBack() == true) webView?.goBack() else onBack()
    }

    DisposableEffect(Unit) {
        onDispose {
            runCatching { CookieManager.getInstance().flush() }
        }
    }

    Column(modifier = Modifier.fillMaxSize().background(Paper)) {
        val meta = listOf(state.school, pageTitle)
            .filter { it.isNotBlank() }
            .distinct()
            .joinToString(" · ")
        SciArkTopBar(
            eyebrow = if (state.loginMode) "M2.3.0 应用内登录" else "M2.5 校园浏览器",
            title = state.sourceLabel.ifEmpty { pageTitle.ifEmpty { "校园数据库" } },
            meta = meta.ifEmpty { null },
            actions = { BackButton(onClick = onBack) },
        )

        AddressBar(
            address = address,
            realUrl = state.pageUrl,
            allowlistCount = state.allowlistOrigins.size,
            onAddressChange = { address = it },
            onGo = { navigateTo(address) },
            onBack = {
                if (webView?.canGoBack() == true) webView?.goBack() else onBack()
            },
            onReload = { webView?.reload() },
            onHome = {
                address = state.url
                currentUrl = state.url
                webView?.loadUrl(state.url)
            },
        )

        state.blockedNavigationMessage?.let { message ->
            Column(
                modifier = Modifier.fillMaxWidth().background(RustSoft).padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text("已拦截站外跳转", style = MaterialTheme.typography.labelLarge, color = Rust)
                Spacer(Modifier.height(2.dp))
                Text(message, style = MaterialTheme.typography.bodySmall, color = Rust)
                TextButton(
                    onClick = onDismissBlockedNavigation,
                    contentPadding = PaddingValues(horizontal = 6.dp),
                ) {
                    Text("知道了", style = MaterialTheme.typography.labelMedium, color = Rust)
                }
            }
        }

        state.autoMessage?.let { message ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(if (state.autoPaused) GoldSoft else PineSoft)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = message,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (state.autoPaused) Rust else PineDeep,
                )
                if (state.autoPaused && !state.extracting) {
                    TextButton(
                        onClick = onResumeAutoSearch,
                        contentPadding = PaddingValues(horizontal = 4.dp),
                    ) {
                        Text("继续自动检索", style = MaterialTheme.typography.labelLarge, color = PineDeep)
                    }
                }
            }
        }

        if (state.loginMode || session.record.state != CampusSessionState.UNAUTHENTICATED || session.blocked) {
            CampusSessionBar(
                session = session,
                confirming = session.confirming,
                onConfirm = ::runConfirmLogin,
                onLogout = onLogout,
                onDismiss = onDismissSessionFeedback,
            )
        }

        if (loading) {
            LinearProgressIndicator(
                modifier = Modifier.fillMaxWidth(),
                color = Pine,
                trackColor = LineSoft,
            )
        }

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    WebView(ctx).apply {
                        setupCampusWebView(
                            allows = { url -> allowlist.allows(url) },
                            onBlocked = onBlockedNavigation,
                            onStarted = { url ->
                                loading = true
                                currentUrl = url
                                onPageUrl(url)
                            },
                            onFinished = { url, title ->
                                loading = false
                                address = url
                                currentUrl = url
                                pageTitle = title
                                onPageUrl(url)
                            },
                        )
                        webView = this
                        loadUrl(state.url)
                    }
                },
                onRelease = { view ->
                    runCatching { CookieManager.getInstance().flush() }
                    view.stopLoading()
                    view.destroy()
                    webView = null
                },
            )
        }

        CampusActionBar(
            extracting = state.extracting,
            probing = state.probing,
            autoRunning = state.autoRunning && !state.autoPaused,
            bridgeReady = bridgeScript.isNotEmpty(),
            onExtract = ::runExtract,
            onProbe = ::runProbe,
        )

        CampusBrowserResultPanel(
            state = state,
            onImport = onImport,
            onSaveSchema = onSaveSchema,
            onDeleteSchema = onDeleteSchema,
            onRefreshSchemas = onRefreshSchemas,
            aiEnabled = aiEnabled,
            aiModel = aiModel,
            onAiRefine = onAiRefine,
        )
    }
}

@SuppressLint("SetJavaScriptEnabled")
private fun WebView.setupCampusWebView(
    allows: (String) -> Boolean,
    onBlocked: (String) -> Unit,
    onStarted: (String) -> Unit,
    onFinished: (String, String) -> Unit,
) {
    val cookieManager = CookieManager.getInstance()
    cookieManager.setAcceptCookie(true)
    cookieManager.setAcceptThirdPartyCookies(this, true)

    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true
    settings.databaseEnabled = true
    settings.loadsImagesAutomatically = true
    settings.useWideViewPort = true
    settings.loadWithOverviewMode = true
    settings.mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE

    webViewClient = object : WebViewClient() {
        override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
            super.onPageStarted(view, url, favicon)
            val target = url.orEmpty()
            if (isInternalPage(target)) {
                onStarted(target)
                return
            }
            // 站外重定向同样要拦截：只放行白名单，避免被 30x 带到任意站点。
            if (!allows(target)) {
                view?.stopLoading()
                onBlocked(target)
                return
            }
            onStarted(target)
        }

        override fun onPageFinished(view: WebView?, url: String?) {
            super.onPageFinished(view, url)
            runCatching { CookieManager.getInstance().flush() }
            onFinished(url.orEmpty(), view?.title.orEmpty())
        }

        override fun shouldOverrideUrlLoading(
            view: WebView?,
            request: WebResourceRequest?,
        ): Boolean {
            val target = request?.url?.toString().orEmpty()
            if (isInternalPage(target)) return false
            if (!allows(target)) {
                onBlocked(target)
                return true
            }
            return false
        }
    }

    webChromeClient = object : WebChromeClient() {
        override fun onReceivedTitle(view: WebView?, title: String?) {
            super.onReceivedTitle(view, title)
            if (!title.isNullOrBlank()) onFinished(view?.url.orEmpty(), title)
        }
    }
}

/** WebView 自身的空白页/内部页不参与白名单判断。 */
private fun isInternalPage(url: String): Boolean =
    url.isEmpty() ||
        url.startsWith("about:") ||
        url.startsWith("data:") ||
        url.startsWith("javascript:") ||
        // WebView 内部渲染与下载使用 blob:/filesystem:，不是站外跳转，不能弹拦截横幅。
        url.startsWith("blob:") ||
        url.startsWith("filesystem:")

@Composable
private fun AddressBar(
    address: String,
    realUrl: String,
    allowlistCount: Int,
    onAddressChange: (String) -> Unit,
    onGo: () -> Unit,
    onBack: () -> Unit,
    onReload: () -> Unit,
    onHome: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().background(PaperRaised).padding(horizontal = 12.dp, vertical = 6.dp)) {
        OutlinedTextField(
            value = address,
            onValueChange = onAddressChange,
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            textStyle = MaterialTheme.typography.bodySmall,
            placeholder = { Text("https://wvpn.学校域名/https/…", style = MaterialTheme.typography.bodySmall, color = InkFaint) },
            keyboardOptions = KeyboardOptions(
                keyboardType = KeyboardType.Uri,
                imeAction = ImeAction.Go,
            ),
            keyboardActions = KeyboardActions(onGo = { onGo() }),
        )
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = onBack, contentPadding = PaddingValues(horizontal = 6.dp)) {
                Text("后退", style = MaterialTheme.typography.labelMedium, color = Pine)
            }
            TextButton(onClick = onReload, contentPadding = PaddingValues(horizontal = 6.dp)) {
                Text("重载", style = MaterialTheme.typography.labelMedium, color = Pine)
            }
            TextButton(onClick = onHome, contentPadding = PaddingValues(horizontal = 6.dp)) {
                Text("入口页", style = MaterialTheme.typography.labelMedium, color = Pine)
            }
            Spacer(Modifier.weight(1f))
            TextButton(onClick = onGo, contentPadding = PaddingValues(horizontal = 6.dp)) {
                Text("前往", style = MaterialTheme.typography.labelMedium, color = SignalDark)
            }
        }
        if (realUrl.isNotBlank()) {
            Text(
                text = "真实地址：$realUrl",
                style = MaterialTheme.typography.labelSmall,
                color = Muted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Text(
            text = "校园白名单 $allowlistCount 个来源 · 站外跳转会被拦截",
            style = MaterialTheme.typography.labelSmall,
            color = InkFaint,
        )
    }
}

/**
 * 应用内登录状态条：只展示诚实状态与用户确认结果，绝不因为跳转或页面自述就把状态改成已登录。
 */
@Composable
private fun CampusSessionBar(
    session: CampusSessionUiState,
    confirming: Boolean,
    onConfirm: () -> Unit,
    onLogout: () -> Unit,
    onDismiss: () -> Unit,
) {
    var logoutConfirmOpen by remember { mutableStateOf(false) }
    val pillContainer = when (session.state) {
        CampusSessionState.AUTHENTICATED -> PineSoft
        CampusSessionState.EXPIRED, CampusSessionState.BLOCKED -> RustSoft
        else -> PaperDeep
    }
    val pillContent = when (session.state) {
        CampusSessionState.AUTHENTICATED -> PineDeep
        CampusSessionState.EXPIRED, CampusSessionState.BLOCKED -> Rust
        else -> InkFaint
    }
    val summary = when (session.state) {
        CampusSessionState.AUTHENTICATED ->
            "已记录用户确认的登录：${session.origin}（${session.record.lastCheckedAt}）。本机只保存状态、来源与时间，不含 Cookie/令牌。"
        CampusSessionState.EXPIRED ->
            "记录的登录已失效：请重新完成学校登录，停在登录后的落地页再确认。"
        CampusSessionState.BLOCKED ->
            "当前页面是登录墙或验证码：不会被记录为已登录，也不会据此给出校园检索结果。"
        else ->
            "尚未记录登录：在本窗口完成学校登录（含 SSO/MFA），停在登录后的落地页再点「我已登录」。"
    }
    Column(
        modifier = Modifier.fillMaxWidth().background(PaperDeep).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "应用内登录 · M2.3.0",
                style = MaterialTheme.typography.labelMedium,
                color = SignalDark,
                modifier = Modifier.weight(1f),
            )
            Pill(session.stateLabel, pillContainer, pillContent)
        }
        Text(summary, style = MaterialTheme.typography.bodySmall, color = InkSoft)
        session.blockedMessage?.let { TintedNote(it, RustSoft, Rust) }
        session.confirmError?.takeIf { it != session.blockedMessage }?.let { TintedNote(it, RustSoft, Rust) }
        session.message?.let { TintedNote(it, PineSoft, PineDeep) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            PrimaryActionButton(
                text = if (confirming) "确认中…" else "我已登录",
                onClick = onConfirm,
                enabled = !confirming,
                modifier = Modifier.width(130.dp),
            )
            Spacer(Modifier.width(8.dp))
            TextButton(onClick = { logoutConfirmOpen = true }, enabled = !confirming) {
                Text("退出并清除", style = MaterialTheme.typography.labelLarge, color = Rust)
            }
            Spacer(Modifier.weight(1f))
            if (session.blockedMessage != null || session.confirmError != null || session.message != null) {
                TextButton(onClick = onDismiss) {
                    Text("知道了", style = MaterialTheme.typography.labelMedium, color = InkFaint)
                }
            }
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
                        onLogout()
                    },
                ) { Text("退出并清除") }
            },
            dismissButton = {
                TextButton(onClick = { logoutConfirmOpen = false }) { Text("取消") }
            },
        )
    }
}

@Composable
private fun CampusActionBar(
    extracting: Boolean,
    probing: Boolean,
    autoRunning: Boolean,
    bridgeReady: Boolean,
    onExtract: () -> Unit,
    onProbe: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().background(PaperDeep).padding(horizontal = 14.dp, vertical = 10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                PrimaryActionButton(
                    text = if (extracting) "正在提取…" else "提取文献",
                    onClick = onExtract,
                    enabled = !extracting && !probing && !autoRunning,
                    modifier = Modifier.width(150.dp),
                )
                TextButton(
                    onClick = onProbe,
                    enabled = !extracting && !probing && !autoRunning,
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp),
                ) {
                    if (probing) {
                        CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = Pine)
                        Spacer(Modifier.width(6.dp))
                    }
                    Text("分析页面结构", style = MaterialTheme.typography.labelLarge, color = Pine)
                }
            }
        }
        NoteLine(
            if (bridgeReady) {
                "提取与分析只读取当前页面的公开内容，不会读取 Cookie 或密码；登录在本窗口内完成，落地页点上方「我已登录」确认。"
            } else {
                "assets/campus-page.js 缺失：无法提取文献或分析页面结构。"
            },
        )
    }
}

@Composable
private fun CampusBrowserResultPanel(
    state: CampusBrowserUiState,
    onImport: () -> Unit,
    onSaveSchema: (CampusPageSchema) -> Unit,
    onDeleteSchema: (String) -> Unit,
    onRefreshSchemas: () -> Unit,
    aiEnabled: Boolean,
    aiModel: String,
    onAiRefine: () -> Unit,
) {
    val hasContent = state.extract != null || state.probe != null || state.extractError != null ||
        state.proposalError != null || state.aiRefineError != null || state.aiRefineNotice != null ||
        state.schemas.isNotEmpty() || state.schemasError != null
    if (!hasContent) return

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(max = 320.dp)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (state.extractError != null) {
            ErrorNotice(message = state.extractError, title = "文献提取失败")
        }
        state.extract?.let { ExtractPanel(result = it, importing = state.importing, importError = state.importError, onImport = onImport) }
        if (state.proposalError != null) {
            ErrorNotice(message = state.proposalError, title = "页面结构分析失败")
        }
        state.probe?.let { probe ->
            ProbePanel(
                probe = probe,
                proposal = state.proposal,
                savedSchema = state.savedSchema,
                onSaveSchema = onSaveSchema,
                aiEnabled = aiEnabled,
                aiModel = aiModel,
                aiRefining = state.aiRefining,
                aiRefineError = state.aiRefineError,
                aiRefineNotice = state.aiRefineNotice,
                onAiRefine = onAiRefine,
            )
        }
        SchemaListPanel(
            schemas = state.schemas,
            loading = state.schemasLoading,
            error = state.schemasError,
            onRefresh = onRefreshSchemas,
            onDelete = onDeleteSchema,
        )
    }
}

@Composable
private fun ExtractPanel(
    result: CampusExtractResult,
    importing: Boolean,
    importError: String?,
    onImport: () -> Unit,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("提取文献")
            Spacer(Modifier.weight(1f))
            Text("${result.records.size} 条", style = MaterialTheme.typography.labelLarge, color = Pine)
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = CampusPageBridge.extractSummary(result),
            style = MaterialTheme.typography.bodySmall,
            color = if (result.records.isEmpty()) InkFaint else InkSoft,
        )
        if (result.records.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            result.records.take(8).forEachIndexed { index, record ->
                Column(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                    Text(
                        text = "${index + 1}. ${record.title}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = Ink,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val meta = buildList {
                        if (record.authors.isNotEmpty()) add(record.authors.take(3).joinToString(", "))
                        if (record.year != null && record.year > 0) add("${record.year}")
                        if (record.venue.isNotBlank()) add(record.venue)
                    }.joinToString(" · ")
                    if (meta.isNotBlank()) {
                        Text(meta, style = MaterialTheme.typography.bodySmall, color = InkFaint, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
            }
            if (result.records.size > 8) {
                NoteLine("仅预览前 8 条；收入课题时会导入全部 ${result.records.size} 条。")
            }
            Spacer(Modifier.height(10.dp))
            if (importError != null) {
                ErrorNotice(message = importError, title = "收入失败")
                Spacer(Modifier.height(8.dp))
            }
            PrimaryActionButton(
                text = if (importing) "正在收入…" else "收入当前课题",
                onClick = onImport,
                enabled = !importing,
            )
        }
    }
}

@Composable
private fun ProbePanel(
    probe: CampusPageProbe,
    proposal: CampusProposePageSchemaResult?,
    savedSchema: CampusPageSchema?,
    onSaveSchema: (CampusPageSchema) -> Unit,
    aiEnabled: Boolean,
    aiModel: String,
    aiRefining: Boolean,
    aiRefineError: String?,
    aiRefineNotice: String?,
    onAiRefine: () -> Unit,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("页面结构")
            Spacer(Modifier.weight(1f))
            if (probe.loginWall) {
                Pill("需要登录", container = GoldSoft, contentColor = Muted)
            } else if (probe.captcha) {
                Pill("含验证码", container = GoldSoft, contentColor = Muted)
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(CampusPageBridge.probeSummary(probe), style = MaterialTheme.typography.bodySmall, color = InkSoft)
        CampusPageBridge.loginHint(probe)?.let { hint ->
            Spacer(Modifier.height(6.dp))
            Text(hint, style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        if (proposal != null) {
            Spacer(Modifier.height(10.dp))
            HorizontalDivider(color = LineSoft)
            Spacer(Modifier.height(8.dp))
            Text(
                text = "建议规则（置信度 ${"%.2f".format(proposal.confidence)}" +
                    (if (proposal.schema.generatedBy == "ai") " · AI 细化" else "") + "）",
                style = MaterialTheme.typography.labelLarge,
                color = Pine,
            )
            if (proposal.notes.isNotBlank()) {
                Text(proposal.notes, style = MaterialTheme.typography.bodySmall, color = InkFaint)
            }
            Spacer(Modifier.height(6.dp))
            SelectorRow("检索框", proposal.schema.queryInputSelector)
            SelectorRow("提交按钮", proposal.schema.submitSelector)
            SelectorRow("条目容器", proposal.schema.itemSelector)
            SelectorRow("标题", proposal.schema.titleSelector)
            SelectorRow("链接", proposal.schema.linkSelector)
            SelectorRow("作者", proposal.schema.authorsSelector)
            SelectorRow("年份", proposal.schema.yearSelector)
            SelectorRow("来源", proposal.schema.venueSelector)
            SelectorRow("摘要", proposal.schema.abstractSelector)
            SelectorRow("翻页", proposal.schema.nextPageSelector)

            Spacer(Modifier.height(10.dp))
            HorizontalDivider(color = LineSoft)
            Spacer(Modifier.height(8.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("AI 细化", style = MaterialTheme.typography.labelLarge, color = Pine)
                if (aiModel.isNotBlank()) {
                    Spacer(Modifier.width(8.dp))
                    Pill(aiModel, container = SkySoft, contentColor = InkSoft)
                }
            }
            Spacer(Modifier.height(4.dp))
            Text(
                text = "只发送标题、地址、表单与候选容器选择器及样例标题（≤2500 字符），不发送正文；" +
                    "模型返回的选择器必须出现在探针中才会采用。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
            Spacer(Modifier.height(8.dp))
            if (!aiEnabled) {
                TintedNoteLine("AI 细化未启用：请在「设置 → AI」中启用并保存 API Key。")
            } else {
                OutlinedButton(onClick = onAiRefine, enabled = !aiRefining) {
                    Text(if (aiRefining) "AI 细化中…" else "用 AI 细化建议规则")
                }
            }
            if (aiRefineError != null) {
                Spacer(Modifier.height(6.dp))
                ErrorNotice(message = aiRefineError, title = "AI 细化失败")
            }
            if (aiRefineNotice != null) {
                Spacer(Modifier.height(6.dp))
                TintedNoteLine(aiRefineNotice)
            }

            Spacer(Modifier.height(10.dp))
            if (savedSchema != null && savedSchema.id.isNotEmpty()) {
                TintedNoteLine("已保存规则：${savedSchema.displayName}")
            }
            PrimaryActionButton(text = "保存为页面结构规则", onClick = { onSaveSchema(proposal.schema) })
        }
    }
}

@Composable
private fun SelectorRow(label: String, selector: String) {
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
        Text(label, style = MaterialTheme.typography.bodySmall, color = Muted, modifier = Modifier.width(64.dp))
        Text(
            text = selector.ifBlank { "—" },
            style = MaterialTheme.typography.bodySmall,
            color = if (selector.isBlank()) InkFaint else InkSoft,
            modifier = Modifier.weight(1f),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun SchemaListPanel(
    schemas: List<CampusPageSchema>,
    loading: Boolean,
    error: String?,
    onRefresh: () -> Unit,
    onDelete: (String) -> Unit,
) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            EyebrowLabel("页面结构规则")
            Spacer(Modifier.weight(1f))
            if (loading) {
                CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = Pine)
                Spacer(Modifier.width(6.dp))
            }
            TextButton(onClick = onRefresh, contentPadding = PaddingValues(horizontal = 4.dp)) {
                Text("刷新", style = MaterialTheme.typography.labelMedium, color = Pine)
            }
        }
        if (error != null) {
            Spacer(Modifier.height(4.dp))
            Text(error, style = MaterialTheme.typography.bodySmall, color = Muted)
        }
        if (schemas.isEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text(
                "尚未保存页面结构规则。分析页面结构后可保存，供后续复用。",
                style = MaterialTheme.typography.bodySmall,
                color = InkFaint,
            )
        } else {
            Spacer(Modifier.height(4.dp))
            schemas.forEach { schema ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(schema.displayName, style = MaterialTheme.typography.bodyMedium, color = Ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            listOf(schema.school.ifBlank { "未关联学校" }, schema.generatedBy)
                                .joinToString(" · "),
                            style = MaterialTheme.typography.bodySmall,
                            color = InkFaint,
                        )
                    }
                    TextButton(onClick = { onDelete(schema.id) }, contentPadding = PaddingValues(horizontal = 6.dp)) {
                        Text("删除", style = MaterialTheme.typography.labelMedium, color = Muted)
                    }
                }
            }
        }
    }
}

@Composable
private fun TintedNoteLine(text: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(Signal, MaterialTheme.shapes.small)
            .padding(horizontal = 10.dp, vertical = 6.dp),
    ) {
        Text(text, style = MaterialTheme.typography.bodySmall, color = Ink)
    }
}

using System.Collections.ObjectModel;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.Json;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.Web.WebView2.Core;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.System;

namespace SciArk.WinUI.Views;

/// <summary>Raised when the campus browser imported papers, so the page can refresh the library.</summary>
public sealed class CampusPapersImportedEventArgs : EventArgs
{
    public CampusPapersImportedEventArgs(int imported, int duplicates, int extracted)
    {
        Imported = imported;
        Duplicates = duplicates;
        Extracted = extracted;
    }

    public int Imported { get; }

    public int Duplicates { get; }

    public int Extracted { get; }
}

/// <summary>
/// M2.5 in-app campus browser: a dedicated WebView2 profile under
/// <c>%LOCALAPPDATA%\SciArk\campus-webview</c>, an address bar with history controls, and the two
/// bridge actions. 提取文献 injects <c>platforms/shared/campus-page.js</c>, runs
/// <c>sciarkCampus.extract(50)</c> and imports the records through <c>papers.import</c>.
/// 分析页面结构 runs <c>sciarkCampus.probe()</c>, asks <c>campus.proposePageSchema</c> for the ten
/// selectors, and persists accepted rules through <c>campus.savePageSchema</c> /
/// <c>campus.pageSchemas</c> / <c>campus.deletePageSchema</c>. Login state never leaves this profile.
/// </summary>
public sealed partial class CampusBrowserView : UserControl
{
    private const string BridgeResourceName = "SciArk.WinUI.campus-page.js";
    private const string BridgeVersion = "sciark-campus-page@1";

    /// <summary>
    /// The profile folder the current window actually opened. Null until a WebView2 environment is
    /// created; when the primary <c>%LOCALAPPDATA%</c> folder is blocked, this switches to the data
    /// directory or temp fallback (see <see cref="CampusWebProfile.ProfileCandidates"/>).
    /// </summary>
    private static string? _activeUserDataFolder;

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
    };

    private static readonly (string Field, string Label)[] SelectorLabels =
    [
        ("queryInputSelector", "检索框"),
        ("submitSelector", "提交按钮"),
        ("itemSelector", "条目容器"),
        ("titleSelector", "标题"),
        ("linkSelector", "链接"),
        ("authorsSelector", "作者"),
        ("yearSelector", "年份"),
        ("venueSelector", "来源"),
        ("abstractSelector", "摘要"),
        ("nextPageSelector", "下一页"),
    ];

    private static CoreWebView2Environment? _environment;
    private static string? _bridgeScript;

    private readonly ObservableCollection<CampusSelectorItem> _selectors = new();
    private readonly ObservableCollection<CampusPageSchemaItem> _schemas = new();

    private CampusPageSchemaProposal? _proposal;
    private CampusPageProbe? _probe;
    private string? _projectId;
    private string? _sourceId;
    private bool _webViewReady;
    private bool _extractBusy;
    private bool _probeBusy;
    private bool _aiRefineBusy;
    private bool _schemaBusy;
    private bool _schemasLoaded;
    private WebView2? _webView;
    private CampusOriginAllowlist _allowlist = CampusOriginAllowlist.Empty;
    private bool _sessionBusy;
    private TaskCompletionSource<bool>? _pendingNavigation;

    private CoreWebView2? Core => _webView?.CoreWebView2;

    public CampusBrowserView()
    {
        InitializeComponent();
        SelectorList.ItemsSource = _selectors;
        SavedSchemaList.ItemsSource = _schemas;

        BrowserLoadingRing.IsActive = false;
        BrowserLoadingPanel.Visibility = Visibility.Collapsed;
        RefreshSessionPanel();
    }

    /// <summary>Raised when the user closes the campus browser.</summary>
    public event EventHandler? CloseRequested;

    /// <summary>Raised after 我已登录 or 退出并清除 changed the client-local session record.</summary>
    public event EventHandler? SessionChanged;

    /// <summary>Raised after <c>papers.import</c> accepted extracted records.</summary>
    public event EventHandler<CampusPapersImportedEventArgs>? PapersImported;

    /// <summary>
    /// Opens <paramref name="url"/> in the campus browser for <paramref name="projectId"/>. The
    /// caller makes this control visible first; initialization failures are shown in place.
    /// </summary>
    public async Task OpenAsync(
        string label,
        string url,
        string projectId,
        string sourceId,
        CampusOriginAllowlist? allowlist = null,
        string? school = null)
    {
        _projectId = projectId;
        _sourceId = sourceId;
        _allowlist = allowlist ?? CampusOriginAllowlist.Empty;
        _proposal = null;
        _selectors.Clear();
        SaveSchemaButton.IsEnabled = false;
        SchemaSaveStateText.Text = string.Empty;
        ProbeStateText.Text = "尚未分析。";
        ProbeNoteBorder.Visibility = Visibility.Collapsed;
        ExtractStateText.Text = "尚未提取。";
        ExtractNoteBorder.Visibility = Visibility.Collapsed;
        SessionNoteBorder.Visibility = Visibility.Collapsed;
        HideBlockedBanner();
        HideBrowserError();
        RefreshSessionPanel();

        BrowserTitleText.Text = string.IsNullOrWhiteSpace(label) ? "校园检索窗口" : label;
        BrowserSubtitleText.Text = string.IsNullOrWhiteSpace(school)
            ? "独立 WebView2 配置目录；顶层跳转只允许校园白名单内的 http/https 来源。"
            : $"独立 WebView2 配置目录 · {school}；顶层跳转只允许校园白名单内的 http/https 来源。";
        BrowserAddressBox.Text = url;
        BrowserStatusText.Text = "正在准备 WebView2…";
        BrowserLoadingText.Text = "正在准备校园窗口…";
        BrowserLoadingPanel.Visibility = Visibility.Visible;
        BrowserLoadingRing.IsActive = true;

        await EnsureWebViewAsync();
        if (!_webViewReady)
        {
            return;
        }

        NavigateTo(url);
        if (!_schemasLoaded)
        {
            await LoadSchemasAsync();
        }
    }

    /// <summary>
    /// Runs an automated campus search inside the isolated campus browser profile: open the
    /// resolved WebVPN/catalogue URL, fill and submit the page's own search control when the URL is
    /// entry-only, then extract visible bibliographic records through the shared bridge. Login
    /// walls and CAPTCHA pages stop immediately and leave the visible window for the user; nothing
    /// is bypassed and no record is fabricated.
    /// </summary>
    public async Task<CampusSourceSearchOutcome> SearchSourceAsync(
        CampusSourceInfo source,
        CampusSchoolSelection? school,
        string query,
        int limit = 10)
    {
        var outcome = new CampusSourceSearchOutcome
        {
            SourceId = source.Id,
            Label = source.Label,
        };
        var target = LiteratureSmartSearch.BuildCampusTarget(source, school, query);
        if (target is null)
        {
            outcome.Status = "error";
            outcome.Warning = "该校园源没有可用的校园网入口；请先选择学校或改用系统浏览器。";
            return outcome;
        }

        outcome.Url = target.Url;
        var safeLimit = Math.Clamp(limit, 1, 50);
        var allowlist = CampusOriginAllowlist.Build([source], school);
        _pendingNavigation = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var navigation = _pendingNavigation;

        await OpenAsync(
            target.Label,
            target.Url,
            _projectId ?? string.Empty,
            target.SourceId,
            allowlist,
            school?.Name);

        if (!_webViewReady || Core is null)
        {
            outcome.Status = "error";
            outcome.Warning = string.IsNullOrWhiteSpace(BrowserErrorText.Text)
                ? "校园窗口尚未就绪，无法自动检索。"
                : BrowserErrorText.Text;
            return outcome;
        }

        if (BlockedBanner.Visibility == Visibility.Visible)
        {
            outcome.Status = "error";
            outcome.Warning = "该校园源地址不在校园白名单内，已拦截。";
            return outcome;
        }

        if (BrowserErrorBorder.Visibility == Visibility.Visible)
        {
            outcome.Status = "error";
            outcome.Warning = string.IsNullOrWhiteSpace(BrowserErrorText.Text)
                ? "校园窗口加载失败。"
                : BrowserErrorText.Text;
            return outcome;
        }

        if (navigation is not null)
        {
            var completed = await Task.WhenAny(navigation.Task, Task.Delay(30_000));
            if (!ReferenceEquals(completed, navigation.Task))
            {
                outcome.Status = "error";
                outcome.Warning = "页面加载超时；校园窗口已保留，可稍后手动提取或重试。";
                return outcome;
            }

            if (!navigation.Task.Result)
            {
                outcome.Status = "error";
                outcome.Warning = "页面加载失败；请检查校园网登录状态或稍后重试。";
                return outcome;
            }
        }

        await Task.Delay(900);

        if (!target.EmbeddedQuery)
        {
            var submitted = false;
            for (var attempt = 0; attempt < 5; attempt++)
            {
                if (await ProbeNeedsUserActionAsync(outcome))
                {
                    return outcome;
                }

                var queryJson = JsonSerializer.Serialize(query.Trim());
                var autoRaw = await ExecuteBridgeAsync("sciarkCampus.autoSearch(" + queryJson + ")");
                if (autoRaw is not null)
                {
                    CampusAutoSearchResult? auto = null;
                    try
                    {
                        auto = JsonSerializer.Deserialize<CampusAutoSearchResult>(autoRaw, JsonOptions);
                    }
                    catch (JsonException)
                    {
                        // A navigation may have replaced the document mid-call; retry below.
                    }

                    if (auto?.Submitted == true)
                    {
                        submitted = true;
                        break;
                    }

                    switch (auto?.Reason)
                    {
                        case "login-wall":
                            outcome.Status = "action";
                            outcome.NeedsUserAction = true;
                            outcome.Warning = "该来源停在登录页：请先在校园窗口完成学校登录，再重新检索。";
                            return outcome;
                        case "captcha":
                            outcome.Status = "action";
                            outcome.NeedsUserAction = true;
                            outcome.Warning = "该来源出现验证码：请在校园窗口手动完成验证，再重新检索。";
                            return outcome;
                        case "empty-query":
                            outcome.Status = "error";
                            outcome.Warning = "检索词为空。";
                            return outcome;
                        case "no-search-input":
                            await Task.Delay(900);
                            continue;
                        case "fill-failed":
                        case "submit-failed":
                            outcome.Status = "empty";
                            outcome.Warning = "页面的检索框无法自动填写；校园窗口已保留，可手动检索后提取。";
                            return outcome;
                    }
                }

                await Task.Delay(800);
            }

            if (!submitted)
            {
                outcome.Status = "empty";
                outcome.Warning = "没有在入口页找到可用的检索框；校园窗口已保留，可手动检索或改用系统浏览器。";
                return outcome;
            }

            // Give the search page a moment to start its own navigation / AJAX results.
            await Task.Delay(1_600);
        }

        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(target.NeedsAutoSearch ? 12 : 8);
        while (DateTime.UtcNow < deadline)
        {
            await Task.Delay(700);
            var raw = await ExecuteBridgeAsync($"sciarkCampus.extract({safeLimit})");
            if (raw is null)
            {
                continue;
            }

            try
            {
                var result = JsonSerializer.Deserialize<CampusExtractResult>(raw, JsonOptions);
                if (result is null || result.Records.Count == 0)
                {
                    continue;
                }

                outcome.Records = result.Records
                    .Where(record => !string.IsNullOrWhiteSpace(record.Title))
                    .Select(record => new PaperRecord
                    {
                        Title = record.Title.Trim(),
                        Authors = record.Authors?
                            .Where(author => !string.IsNullOrWhiteSpace(author))
                            .Select(author => author.Trim())
                            .ToList() ?? [],
                        Year = record.Year is > 0 ? record.Year : null,
                        Venue = record.Venue?.Trim() ?? string.Empty,
                        Doi = string.IsNullOrWhiteSpace(record.Doi) ? null : record.Doi.Trim(),
                        Abstract = record.Abstract?.Trim() ?? string.Empty,
                        Url = string.IsNullOrWhiteSpace(record.Url) ? null : record.Url.Trim(),
                        Source = source.Id,
                    })
                    .Take(safeLimit)
                    .ToList();
                if (outcome.Records.Count > 0)
                {
                    outcome.Status = "ok";
                    return outcome;
                }
            }
            catch (JsonException)
            {
                // The document may be mid-navigation; the next poll re-injects the bridge.
            }
        }

        if (await ProbeNeedsUserActionAsync(outcome))
        {
            return outcome;
        }

        outcome.Status = "empty";
        outcome.Warning = "结果页没有识别到文献条目（页面可能仍在加载或结构未适配）；校园窗口已保留，可手动提取。";
        return outcome;
    }

    private async Task<bool> ProbeNeedsUserActionAsync(CampusSourceSearchOutcome outcome)
    {
        var probeRaw = await ExecuteBridgeAsync("sciarkCampus.probe()");
        if (probeRaw is null)
        {
            return false;
        }

        try
        {
            var probe = JsonSerializer.Deserialize<CampusPageProbe>(probeRaw, JsonOptions);
            if (probe?.LoginWall == true)
            {
                outcome.Status = "action";
                outcome.NeedsUserAction = true;
                outcome.Warning = "该来源停在登录页：请先在校园窗口完成学校登录，再重新检索。";
                return true;
            }

            if (probe?.Captcha == true)
            {
                outcome.Status = "action";
                outcome.NeedsUserAction = true;
                outcome.Warning = "该来源出现验证码：请在校园窗口手动完成验证，再重新检索。";
                return true;
            }
        }
        catch (JsonException)
        {
            return false;
        }

        return false;
    }

    private void OnCoreWebView2Initialized(WebView2 sender, CoreWebView2InitializedEventArgs args)
    {
        if (args.Exception is not null)
        {
            ShowBrowserError(
                "WebView2 初始化失败：" + args.Exception.Message
                + " 请确认已安装 Microsoft Edge WebView2 Runtime。");
        }
    }

    private async Task EnsureWebViewAsync()
    {
        if (_webViewReady && Core is not null)
        {
            return;
        }

        try
        {
            // A previous 退出并清除 is retried before a new profile is opened; otherwise the new
            // window could silently reuse cookies the user already asked to wipe.
            if (CampusWebProfile.HasPendingReset()
                && !CampusWebProfile.TryApplyPendingReset(out var cleanupError))
            {
                ShowSessionNote("上次「退出并清除」尚未完成：" + cleanupError
                    + " 本窗口可能仍保留旧的登录状态；请关闭所有校园窗口后重试。");
            }

            if (_environment is null || _activeUserDataFolder is null)
            {
                // Some managed Windows hosts deny writes under %LOCALAPPDATA%, and WebView2 then returns
                // no CoreWebView2 at all. Try the documented candidates in order and report every
                // failure instead of dying on the first one.
                var failures = new List<string>();
                foreach (var folder in CampusWebProfile.ProfileCandidates())
                {
                    WebView2? candidate = null;
                    try
                    {
                        Directory.CreateDirectory(folder);
                        var environment = await CoreWebView2Environment.CreateWithOptionsAsync(
                            browserExecutableFolder: null,
                            userDataFolder: folder,
                            options: new CoreWebView2EnvironmentOptions())!;
                        candidate = CreateWebView();
                        await candidate.EnsureCoreWebView2Async(environment);
                        if (candidate.CoreWebView2 is null)
                        {
                            throw new InvalidOperationException("WebView2 返回了空的 CoreWebView2 实例。");
                        }

                        _environment = environment;
                        _webView = candidate;
                        _activeUserDataFolder = folder;
                        break;
                    }
                    catch (Exception ex)
                    {
                        failures.Add(folder + "：" + ex.Message);
                        DiscardWebView(candidate);
                    }
                }

                if (_activeUserDataFolder is null || _webView is null)
                {
                    throw new InvalidOperationException(
                        "已尝试 " + failures.Count + " 个配置目录，均无法启动 WebView2（"
                        + string.Join("；", failures) + "）。");
                }
            }
            else
            {
                _webView ??= CreateWebView();
                await _webView.EnsureCoreWebView2Async(_environment);
            }

            if (Core is not { } core)
            {
                throw new InvalidOperationException("WebView2 返回了空的 CoreWebView2 实例。");
            }

            core.NavigationStarting += OnNavigationStarting;
            core.NavigationCompleted += OnNavigationCompleted;
            core.NewWindowRequested += OnNewWindowRequested;
            core.DocumentTitleChanged += OnDocumentTitleChanged;
            core.HistoryChanged += OnHistoryChanged;

            _webViewReady = true;
            BrowserStatusText.Text = "校园窗口已就绪（配置目录 " + _activeUserDataFolder
                + "）。顶层跳转只允许白名单内的 http/https 来源（"
                + _allowlist.Describe() + "）。";
            if (_activeUserDataFolder is { } active
                && !active.Equals(CampusWebProfile.ProfileDirectory, StringComparison.OrdinalIgnoreCase))
            {
                ShowSessionNote("默认配置目录不可写，本窗口改用了 " + active
                    + "；登录状态仍只保存在本机，退出时会一并清除。");
            }

            UpdateHistoryButtons();
        }
        catch (Exception ex)
        {
            _webViewReady = false;
            BrowserLoadingPanel.Visibility = Visibility.Collapsed;
            BrowserLoadingRing.IsActive = false;
            ShowBrowserError(
                "WebView2 初始化失败：" + ex.Message
                + " 请确认已安装 Microsoft Edge WebView2 Runtime，或改用「系统浏览器」。");
        }
    }

    private WebView2 CreateWebView()
    {
        // WebView2 由代码创建时默认按内容测量；显式 Stretch 并交给宿主 Grid 决定尺寸，
        // 覆盖层从 Collapsed 变为 Visible 后会重新布局，不会停在 0×0。
        var view = new WebView2
        {
            HorizontalAlignment = HorizontalAlignment.Stretch,
            VerticalAlignment = VerticalAlignment.Stretch,
        };
        view.CoreWebView2Initialized += OnCoreWebView2Initialized;
        CampusWebViewHost.Children.Add(view);
        return view;
    }

    /// <summary>
    /// Throws away a WebView2 control whose environment/profile could not be used, so the fallback
    /// loop can create a fresh control for the next folder. WebView2 binds a control to the first
    /// environment it is initialized with, so reusing it would silently keep the failed profile.
    /// The failed candidate must be passed explicitly: <see cref="_webView"/> still points at the
    /// previous (working) control until the loop commits a new one.
    /// </summary>
    private void DiscardWebView(WebView2? view)
    {
        if (view is not null)
        {
            view.CoreWebView2Initialized -= OnCoreWebView2Initialized;
            try
            {
                view.Close();
            }
            catch (Exception)
            {
                // A control that never initialized has nothing to close.
            }

            CampusWebViewHost.Children.Remove(view);
        }

        if (ReferenceEquals(_webView, view))
        {
            _webView = null;
        }

        _environment = null;
    }

    private void OnNavigationStarting(CoreWebView2 sender, CoreWebView2NavigationStartingEventArgs args)
    {
        if (string.IsNullOrWhiteSpace(args.Uri)
            || args.Uri.Equals("about:blank", StringComparison.OrdinalIgnoreCase))
        {
            return;
        }

        if (!_allowlist.Allows(args.Uri, out var reason))
        {
            args.Cancel = true;
            BrowserLoadingPanel.Visibility = Visibility.Collapsed;
            BrowserLoadingRing.IsActive = false;
            ShowBlockedBanner(args.Uri, reason);
            BrowserStatusText.Text = "已拦截这次跳转：目标不在校园白名单内。";
            return;
        }

        HideBlockedBanner();
        BrowserLoadingPanel.Visibility = Visibility.Visible;
        BrowserLoadingRing.IsActive = true;
        BrowserLoadingText.Text = "正在加载页面…";
        BrowserStatusText.Text = "正在加载 " + args.Uri;
        HideBrowserError();
    }

    private void OnNavigationCompleted(CoreWebView2 sender, CoreWebView2NavigationCompletedEventArgs args)
    {
        BrowserLoadingPanel.Visibility = Visibility.Collapsed;
        BrowserLoadingRing.IsActive = false;

        var core = Core;
        if (core is not null && !string.IsNullOrWhiteSpace(core.Source))
        {
            BrowserAddressBox.Text = core.Source;
        }

        UpdateHistoryButtons();
        var pendingNavigation = _pendingNavigation;
        _pendingNavigation = null;
        pendingNavigation?.TrySetResult(args.IsSuccess);
        if (!args.IsSuccess)
        {
            ShowBrowserError($"页面加载失败（{args.WebErrorStatus}）。可点「重新加载」，或改用「系统浏览器」。");
            BrowserStatusText.Text = "页面加载失败。";
        }
        else
        {
            HideBrowserError();
            HideBlockedBanner();
            BrowserStatusText.Text = "页面已加载。可登录学校门户并打开检索结果页后提取文献。";
        }
    }

    private void OnNewWindowRequested(CoreWebView2 sender, CoreWebView2NewWindowRequestedEventArgs args)
    {
        // Campus portals often open result links with target=_blank; keep the user inside the same
        // isolated profile rather than spawning an unmanaged popup window.
        args.Handled = true;
        if (!string.IsNullOrWhiteSpace(args.Uri) && Core is { } core)
        {
            core.Navigate(args.Uri);
        }
    }

    private void OnDocumentTitleChanged(CoreWebView2 sender, object args)
    {
        var title = Core?.DocumentTitle;
        if (!string.IsNullOrWhiteSpace(title))
        {
            BrowserSubtitleText.Text = title.Trim();
        }
    }

    private void OnHistoryChanged(CoreWebView2 sender, object args) => UpdateHistoryButtons();

    private void UpdateHistoryButtons()
    {
        var core = Core;
        BrowserBackButton.IsEnabled = core?.CanGoBack ?? false;
        BrowserForwardButton.IsEnabled = core?.CanGoForward ?? false;
        BrowserReloadButton.IsEnabled = core is not null;
    }

    private void NavigateTo(string address)
    {
        if (Core is not { } core)
        {
            ShowBrowserError("WebView2 尚未初始化，无法打开地址。");
            return;
        }

        var normalized = NormalizeAddress(address);
        if (normalized is null)
        {
            ShowBrowserError("地址无效：请输入 https:// 或 http:// 开头的网址。");
            return;
        }

        if (!_allowlist.Allows(normalized, out var reason))
        {
            ShowBlockedBanner(normalized, reason);
            BrowserStatusText.Text = "地址栏输入的地址不在校园白名单内，未打开。";
            return;
        }

        HideBlockedBanner();
        BrowserAddressBox.Text = normalized;
        core.Navigate(normalized);
    }

    private static string? NormalizeAddress(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        var text = raw.Trim();
        if (!text.Contains("://", StringComparison.Ordinal))
        {
            text = "https://" + text;
        }

        return Uri.TryCreate(text, UriKind.Absolute, out var uri)
               && (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp)
            ? uri.AbsoluteUri
            : null;
    }

    private async void OnCloseClick(object sender, RoutedEventArgs e)
    {
        CloseRequested?.Invoke(this, EventArgs.Empty);
        await Task.CompletedTask;
    }

    private void OnBackClick(object sender, RoutedEventArgs e)
    {
        if (Core is { CanGoBack: true } core)
        {
            core.GoBack();
        }
    }

    private void OnForwardClick(object sender, RoutedEventArgs e)
    {
        if (Core is { CanGoForward: true } core)
        {
            core.GoForward();
        }
    }

    private void OnReloadClick(object sender, RoutedEventArgs e)
    {
        Core?.Reload();
    }

    private void OnGoClick(object sender, RoutedEventArgs e) => NavigateTo(BrowserAddressBox.Text);

    private void OnAddressKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Enter)
        {
            return;
        }

        e.Handled = true;
        NavigateTo(BrowserAddressBox.Text);
    }

    private async void OnExternalClick(object sender, RoutedEventArgs e)
    {
        var address = Core?.Source;
        if (string.IsNullOrWhiteSpace(address))
        {
            address = NormalizeAddress(BrowserAddressBox.Text);
        }

        if (string.IsNullOrWhiteSpace(address)
            || !Uri.TryCreate(address, UriKind.Absolute, out var uri))
        {
            BrowserStatusText.Text = "没有可打开的地址。";
            return;
        }

        await Launcher.LaunchUriAsync(uri);
    }

    // ---------------------------------------------------------------------------------------
    // Bridge: inject the shared page script, then 提取文献 / 分析页面结构.
    // ---------------------------------------------------------------------------------------

    private static string LoadBridgeScript()
    {
        if (_bridgeScript is not null)
        {
            return _bridgeScript;
        }

        using var stream = typeof(CampusBrowserView).Assembly.GetManifestResourceStream(BridgeResourceName)
            ?? throw new InvalidOperationException(
                "缺少内嵌的 campus-page.js 资源；请检查 SciArk.WinUI.csproj 的 EmbeddedResource 项。");
        using var reader = new StreamReader(stream, Encoding.UTF8);
        _bridgeScript = reader.ReadToEnd();
        return _bridgeScript;
    }

    private async Task<bool> EnsureBridgeAsync()
    {
        if (Core is not { } core)
        {
            BrowserStatusText.Text = "WebView2 尚未初始化，无法执行页面脚本。";
            return false;
        }

        try
        {
            // The shared IIFE refuses to install twice, so re-injection after navigation is safe.
            await core.ExecuteScriptAsync(LoadBridgeScript());
            var versionJson = await core.ExecuteScriptAsync(
                "window.sciarkCampus && window.sciarkCampus.version ? window.sciarkCampus.version : ''");
            var version = JsonSerializer.Deserialize<string>(versionJson);
            if (!string.Equals(version, BridgeVersion, StringComparison.Ordinal))
            {
                BrowserStatusText.Text =
                    $"页面脚本未注入成功（版本：{(string.IsNullOrEmpty(version) ? "无" : version)}）。"
                    + "请等待页面加载完成后再试；若页面设置了严格的内容安全策略，请改用「系统浏览器」导出 RIS。";
                return false;
            }

            return true;
        }
        catch (Exception ex)
        {
            BrowserStatusText.Text = "执行页面脚本失败：" + ex.Message;
            return false;
        }
    }

    private async Task<string?> ExecuteBridgeAsync(string expression)
    {
        if (!await EnsureBridgeAsync())
        {
            return null;
        }

        try
        {
            var raw = await Core!.ExecuteScriptAsync(expression);
            return string.IsNullOrWhiteSpace(raw) || raw == "null" ? null : raw;
        }
        catch (Exception ex)
        {
            BrowserStatusText.Text = "页面脚本执行失败：" + ex.Message;
            return null;
        }
    }

    private async void OnExtractClick(object sender, RoutedEventArgs e)
    {
        if (_extractBusy)
        {
            return;
        }

        if (string.IsNullOrWhiteSpace(_projectId))
        {
            ExtractStateText.Text = "未关联项目，无法导入文献。";
            return;
        }

        _extractBusy = true;
        ExtractButton.IsEnabled = false;
        ExtractStateText.Text = "正在读取当前页面的文献条目…";
        ExtractNoteBorder.Visibility = Visibility.Collapsed;

        try
        {
            var raw = await ExecuteBridgeAsync("sciarkCampus.extract(50)");
            if (raw is null)
            {
                ExtractStateText.Text = "提取没有返回结果；请确认页面已加载完成、且已登录学校门户。";
                return;
            }

            var result = JsonSerializer.Deserialize<CampusExtractResult>(raw, JsonOptions);
            if (result is null)
            {
                ExtractStateText.Text = "页面返回的提取结果无法解析。";
                return;
            }

            if (result.Records.Count == 0)
            {
                ExtractStateText.Text = $"当前页识别到 0 条文献（{result.Extraction}）。";
                ShowExtractNote(string.IsNullOrWhiteSpace(result.Warning)
                    ? "未在当前页识别到文献条目：请确认已打开检索结果页，或改用 RIS 导入。"
                    : result.Warning!);
                return;
            }

            var records = result.Records
                .Where(record => !string.IsNullOrWhiteSpace(record.Title))
                .Select(record => new PaperRecord
                {
                    Title = record.Title.Trim(),
                    Authors = record.Authors?
                        .Where(author => !string.IsNullOrWhiteSpace(author))
                        .Select(author => author.Trim())
                        .ToList() ?? [],
                    Year = record.Year,
                    Venue = record.Venue?.Trim() ?? string.Empty,
                    Doi = string.IsNullOrWhiteSpace(record.Doi) ? null : record.Doi.Trim(),
                    Abstract = record.Abstract?.Trim() ?? string.Empty,
                    Url = string.IsNullOrWhiteSpace(record.Url) ? null : record.Url.Trim(),
                    Source = "campus",
                })
                .ToList();

            if (records.Count == 0)
            {
                ExtractStateText.Text = $"当前页识别到 {result.Records.Count} 条，但都没有可用的标题。";
                return;
            }

            var projectId = _projectId!;
            var imported = await Task.Run(() => App.Core.ImportPapers(projectId, records));
            ExtractStateText.Text =
                $"当前页识别 {result.Records.Count} 条，导入 {imported.Imported} 条，重复 {imported.Duplicates} 条。";

            if (!string.IsNullOrWhiteSpace(result.Warning))
            {
                ShowExtractNote(result.Warning!);
            }
            else
            {
                ShowExtractNote("页面提取结果是未经验证的公开文本：请核对标题、年份和 DOI 后再在论文库中使用。");
            }

            PapersImported?.Invoke(
                this,
                new CampusPapersImportedEventArgs(imported.Imported, imported.Duplicates, result.Records.Count));
        }
        catch (Exception ex)
        {
            ExtractStateText.Text = "提取或导入失败：" + DescribeCoreError(ex);
        }
        finally
        {
            _extractBusy = false;
            ExtractButton.IsEnabled = true;
        }
    }

    private async void OnProbeClick(object sender, RoutedEventArgs e)
    {
        if (_probeBusy)
        {
            return;
        }

        _probeBusy = true;
        ProbeButton.IsEnabled = false;
        AiRefineButton.IsEnabled = false;
        _probe = null;
        ProbeStateText.Text = "正在探测当前页面…";
        ProbeNoteBorder.Visibility = Visibility.Collapsed;
        AiRefineStateText.Visibility = Visibility.Collapsed;
        SaveSchemaButton.IsEnabled = false;
        _selectors.Clear();

        try
        {
            var raw = await ExecuteBridgeAsync("sciarkCampus.probe()");
            if (raw is null)
            {
                ProbeStateText.Text = "探测没有返回结果；请等待页面加载完成后再试。";
                return;
            }

            var probe = JsonSerializer.Deserialize<CampusPageProbe>(raw, JsonOptions);
            if (probe is null || string.IsNullOrWhiteSpace(probe.Url))
            {
                ProbeStateText.Text = "页面探测没有返回有效 URL，无法生成规则。";
                return;
            }

            var proposal = await Task.Run(() => App.Core.ProposeCampusPageSchema(probe));
            _proposal = proposal;
            _probe = probe;
            var schema = proposal.Schema;
            ApplyProbeSchema(schema);

            ProbeStateText.Text =
                $"置信度 {proposal.Confidence:0.00}（启发式）· {proposal.Notes}";
            SaveSchemaButton.IsEnabled = schema is not null;
            AiRefineButton.IsEnabled = schema is not null;
            AiRefineStateText.Text = "启发式结果已就绪；可在「AI 设置」启用后点「用 AI 细化」。";
            AiRefineStateText.Foreground = CampusLabels.ResolveBrush("MutedBrush");
            AiRefineStateText.Visibility = schema is null ? Visibility.Collapsed : Visibility.Visible;

            var warnings = new List<string>();
            if (probe.LoginWall)
            {
                warnings.Add("当前页看起来是登录页；请先完成学校登录，再在检索结果页重新分析。");
            }

            if (probe.Captcha)
            {
                warnings.Add("页面包含验证码或人机验证，自动提取可能无法完成。");
            }

            if (probe.Candidates.Count == 0)
            {
                warnings.Add("未识别到重复的结果条目容器，选择器可能为空；请打开检索结果页后重试。");
            }

            if (warnings.Count > 0)
            {
                ShowProbeNote(string.Join(" ", warnings));
            }
        }
        catch (Exception ex)
        {
            ProbeStateText.Text = "分析页面结构失败：" + DescribeCoreError(ex);
        }
        finally
        {
            _probeBusy = false;
            ProbeButton.IsEnabled = true;
        }
    }

    // ---------------------------------------------------------------------------------------
    // AI refinement (Gate M4): the summary is bounded, the reply only fills selectors that the
    // probe actually reported, and every failure keeps the heuristic schema.
    // ---------------------------------------------------------------------------------------

    private void ApplyProbeSchema(CampusPageSchema? schema)
    {
        _selectors.Clear();
        if (schema is null)
        {
            return;
        }

        foreach (var (field, label) in SelectorLabels)
        {
            _selectors.Add(new CampusSelectorItem(field, label, schema.GetSelector(field)));
        }
    }

    private void ShowAiRefineState(string message, bool error)
    {
        AiRefineStateText.Text = message;
        AiRefineStateText.Foreground = CampusLabels.ResolveBrush(error ? "RedBrush" : "InkSoftBrush");
        AiRefineStateText.Visibility = Visibility.Visible;
    }

    private async void OnAiRefineClick(object sender, RoutedEventArgs e)
    {
        if (_aiRefineBusy || _probe is not { } probe || _proposal?.Schema is not { } heuristic)
        {
            return;
        }

        _aiRefineBusy = true;
        AiRefineButton.IsEnabled = false;
        ShowAiRefineState("正在读取 AI 设置与本机密钥…", error: false);

        try
        {
            AiSettings settings;
            try
            {
                settings = await App.Core.AiSettingsAsync();
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                ShowAiRefineState("当前内核尚未实现 ai.settings（需要 0.12.0+），无法使用 AI 细化；启发式结果保留。", error: true);
                return;
            }

            if (!settings.Enabled)
            {
                ShowAiRefineState("AI 尚未启用：请在工作台「AI 设置」中打开开关并保存。启发式结果保留。", error: true);
                return;
            }

            if (!AiKeyStore.TryLoad(out var apiKey, out var keyError))
            {
                ShowAiRefineState("读取本机 API 密钥失败：" + keyError + " 启发式结果保留。", error: true);
                return;
            }

            if (string.IsNullOrWhiteSpace(apiKey))
            {
                ShowAiRefineState("尚未保存 API 密钥：请先在「AI 设置」中保存密钥。启发式结果保留。", error: true);
                return;
            }

            if (!settings.TryValidateForRequest(out var validationError))
            {
                ShowAiRefineState("AI 设置不可用：" + validationError + " 启发式结果保留。", error: true);
                return;
            }

            var prompt = AiRefinement.BuildPrompt(probe);
            ShowAiRefineState($"正在请求 {settings.Model} 细化选择器（提示词 {prompt.Length} 字符）…", error: false);

            using var client = new AiClient();
            var chat = await client.ChatAsync(settings, apiKey, [AiChatMessage.User(prompt)]);
            if (!chat.Success)
            {
                ShowAiRefineState($"AI 调用失败（{chat.ElapsedLabel}）：{chat.Error} 启发式结果保留。", error: true);
                return;
            }

            var refined = AiRefinement.Apply(probe, heuristic, chat.Content, chat.Model);
            if (!refined.Success)
            {
                ShowAiRefineState($"AI 细化未采用（{chat.ElapsedLabel}）：{refined.Error}", error: true);
                return;
            }

            _proposal = new CampusPageSchemaProposal
            {
                Schema = refined.Schema,
                Confidence = _proposal.Confidence,
                Notes = _proposal.Notes,
            };
            ApplyProbeSchema(refined.Schema);
            ProbeStateText.Text =
                $"置信度 {_proposal.Confidence:0.00}（AI 细化 {refined.AppliedCount}/10，模型 {chat.Model}）· {refined.Notes}";
            SaveSchemaButton.IsEnabled = true;
            ShowAiRefineState(
                $"已用 {chat.Model} 细化 {refined.AppliedCount} 个选择器（{chat.ElapsedLabel}），其余 {refined.KeptCount} 个保留启发式值。" +
                (refined.DroppedCount > 0 ? $" 已忽略 {refined.DroppedCount} 个未在探测结果中出现的选择器。" : string.Empty),
                error: false);
        }
        catch (Exception ex)
        {
            ShowAiRefineState("AI 细化失败：" + DescribeCoreError(ex) + " 启发式结果保留。", error: true);
        }
        finally
        {
            _aiRefineBusy = false;
            AiRefineButton.IsEnabled = _proposal?.Schema is not null;
        }
    }

    // ---------------------------------------------------------------------------------------
    // Page schema persistence.
    // ---------------------------------------------------------------------------------------

    private async Task LoadSchemasAsync()
    {
        if (_schemaBusy)
        {
            return;
        }

        _schemaBusy = true;
        SchemaStateText.Text = "正在读取已保存的页面规则…";
        try
        {
            var schemas = await Task.Run(() => App.Core.GetCampusPageSchemas());
            ApplySchemas(schemas);
            _schemasLoaded = true;
            SchemaStateText.Text = schemas.Count == 0
                ? "还没有保存的页面规则。"
                : $"已保存 {schemas.Count} 条页面规则（核心上限 100 条）。";
        }
        catch (Exception ex)
        {
            ApplySchemas([]);
            SchemaStateText.Text =
                "读取页面规则失败：" + DescribeCoreError(ex)
                + " 如果核心仍是 0.8.0，请等待 0.9.0 动态库部署后重试。";
        }
        finally
        {
            _schemaBusy = false;
        }
    }

    private void ApplySchemas(IEnumerable<CampusPageSchema> schemas)
    {
        _schemas.Clear();
        foreach (var schema in schemas)
        {
            _schemas.Add(new CampusPageSchemaItem(schema));
        }
    }

    private async void OnSaveSchemaClick(object sender, RoutedEventArgs e)
    {
        if (_proposal?.Schema is not { } schema || _schemaBusy)
        {
            return;
        }

        _schemaBusy = true;
        SaveSchemaButton.IsEnabled = false;
        SchemaSaveStateText.Text = "正在保存页面规则…";

        try
        {
            if (string.IsNullOrWhiteSpace(schema.School))
            {
                try
                {
                    var selection = await Task.Run(() => App.Core.GetSelectedCampusSchool());
                    if (selection is not null && !string.IsNullOrWhiteSpace(selection.Name))
                    {
                        schema.School = selection.Name;
                    }
                }
                catch (Exception)
                {
                    // The rule is still useful without a school label; leave the field empty
                    // instead of inventing a school name.
                }
            }

            if (string.IsNullOrWhiteSpace(schema.Source) && !string.IsNullOrWhiteSpace(_sourceId))
            {
                schema.Source = _sourceId!;
            }

            if (string.IsNullOrWhiteSpace(schema.PlatformId) && !string.IsNullOrWhiteSpace(_sourceId))
            {
                schema.PlatformId = _sourceId!;
            }

            var saved = await Task.Run(() => App.Core.SaveCampusPageSchema(schema));
            SchemaSaveStateText.Text = $"已保存「{saved.Schema?.Title ?? schema.Title}」。";
            if (saved.Schemas.Count > 0 || saved.Schema is not null)
            {
                ApplySchemas(saved.Schemas);
                _schemasLoaded = true;
                SchemaStateText.Text = saved.Schemas.Count == 0
                    ? "还没有保存的页面规则。"
                    : $"已保存 {saved.Schemas.Count} 条页面规则（核心上限 100 条）。";
            }
        }
        catch (Exception ex)
        {
            SchemaSaveStateText.Text = "保存页面规则失败：" + DescribeCoreError(ex);
        }
        finally
        {
            _schemaBusy = false;
            SaveSchemaButton.IsEnabled = _proposal?.Schema is not null;
        }
    }

    private async void OnDeleteSchemaClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button button
            || button.Tag is not string id
            || string.IsNullOrWhiteSpace(id)
            || _schemaBusy)
        {
            return;
        }

        _schemaBusy = true;
        SchemaStateText.Text = "正在删除页面规则…";
        try
        {
            var result = await Task.Run(() => App.Core.DeleteCampusPageSchema(id));
            ApplySchemas(result.Schemas);
            _schemasLoaded = true;
            SchemaStateText.Text = result.Deleted
                ? $"已删除页面规则；还剩 {result.Schemas.Count} 条。"
                : "核心没有找到该页面规则（可能已被删除）。";
        }
        catch (Exception ex)
        {
            SchemaStateText.Text = "删除页面规则失败：" + DescribeCoreError(ex);
        }
        finally
        {
            _schemaBusy = false;
        }
    }

    private async void OnRefreshSchemasClick(object sender, RoutedEventArgs e) => await LoadSchemasAsync();

    // ---------------------------------------------------------------------------------------
    // M2.3.0 client-local login state: 我已登录 / 退出并清除 / blocked navigation.
    // ---------------------------------------------------------------------------------------

    private void RefreshSessionPanel()
    {
        CampusSessionStore.TryLoad(out var record, out var error);
        var now = DateTimeOffset.Now;
        var state = CampusSessionPolicy.Evaluate(record, now);

        SessionStateText.Text = CampusSessionPolicy.Label(state);
        SessionStateText.Foreground = state switch
        {
            CampusSessionState.SignedIn => CampusLabels.ResolveBrush("PineBrush"),
            CampusSessionState.Expired => CampusLabels.ResolveBrush("GoldBrush"),
            CampusSessionState.Blocked => CampusLabels.ResolveBrush("RedBrush"),
            _ => CampusLabels.ResolveBrush("MutedBrush"),
        };
        SessionDetailText.Text = CampusSessionPolicy.Describe(record, now);

        if (!string.IsNullOrWhiteSpace(error))
        {
            ShowSessionNote(error);
        }
    }

    private async void OnMarkSignedInClick(object sender, RoutedEventArgs e)
    {
        if (_sessionBusy)
        {
            return;
        }

        _sessionBusy = true;
        MarkSignedInButton.IsEnabled = false;
        SessionNoteBorder.Visibility = Visibility.Collapsed;

        try
        {
            if (Core is not { } core)
            {
                ShowSessionNote("校园窗口尚未初始化，无法确认登录。");
                return;
            }

            var pageUrl = core.Source;
            CampusPageProbe? probe = null;
            if (!string.IsNullOrWhiteSpace(pageUrl)
                && !pageUrl.Equals("about:blank", StringComparison.OrdinalIgnoreCase))
            {
                var raw = await ExecuteBridgeAsync("sciarkCampus.probe()");
                if (!string.IsNullOrWhiteSpace(raw))
                {
                    try
                    {
                        probe = JsonSerializer.Deserialize<CampusPageProbe>(raw, JsonOptions);
                    }
                    catch (JsonException)
                    {
                        probe = null;
                    }
                }
            }

            var gate = CampusLoginGate.Evaluate(pageUrl, _allowlist, probe);
            if (gate.IsAllowed)
            {
                var record = new CampusSessionRecord
                {
                    State = CampusSessionStates.SignedIn,
                    Origin = gate.Origin ?? string.Empty,
                    SourceId = _sourceId,
                    LastCheckedAt = DateTimeOffset.UtcNow.ToString("O", CultureInfo.InvariantCulture),
                };
                if (!CampusSessionStore.TrySave(record, out var saveError))
                {
                    ShowSessionNote("无法保存本地登录状态：" + saveError);
                    return;
                }

                ShowSessionNote(gate.Message);
                SessionChanged?.Invoke(this, EventArgs.Empty);
            }
            else if (gate.IsBlocked)
            {
                var record = new CampusSessionRecord
                {
                    State = CampusSessionStates.Blocked,
                    Origin = gate.Origin ?? string.Empty,
                    SourceId = _sourceId,
                    LastCheckedAt = DateTimeOffset.UtcNow.ToString("O", CultureInfo.InvariantCulture),
                };
                if (!CampusSessionStore.TrySave(record, out var saveError))
                {
                    ShowSessionNote(gate.Message + "（本地记录写入失败：" + saveError + "）");
                    return;
                }

                ShowSessionNote(gate.Message);
                SessionChanged?.Invoke(this, EventArgs.Empty);
            }
            else
            {
                ShowSessionNote(gate.Message);
            }
        }
        catch (Exception ex)
        {
            ShowSessionNote("确认登录失败：" + ex.Message);
        }
        finally
        {
            _sessionBusy = false;
            MarkSignedInButton.IsEnabled = true;
            RefreshSessionPanel();
        }
    }

    private async void OnLogoutClick(object sender, RoutedEventArgs e)
    {
        if (_sessionBusy)
        {
            return;
        }

        _sessionBusy = true;
        LogoutButton.IsEnabled = false;
        try
        {
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "退出并清除本地校园登录？",
                Content = "这会删除本机的校园 WebView2 配置目录（默认在 %LOCALAPPDATA%\\SciArk\\campus-webview，"
                    + "不可写时改用数据目录或临时目录下的回退副本）"
                    + "并清除本机的校园登录记录。学校账号本身不会被退出或修改。",
                PrimaryButtonText = "退出并清除",
                CloseButtonText = "取消",
                DefaultButton = ContentDialogButton.Close,
            };
            if (await dialog.ShowAsync() != ContentDialogResult.Primary)
            {
                return;
            }

            await DisposeWebViewAsync();
            var cleared = CampusSessionStore.TryClear(out var sessionError);
            var deleted = CampusWebProfile.TryDeleteProfileDirectory(out var profileError);
            if (deleted)
            {
                CampusWebProfile.ClearResetMarker();
            }
            else
            {
                CampusWebProfile.RequestReset();
            }

            HideBlockedBanner();
            BrowserAddressBox.Text = string.Empty;
            BrowserStatusText.Text = "已退出并清除本机校园登录。";

            var message = (cleared, deleted) switch
            {
                (true, true) => "已退出并清除：本机登录记录与 WebView2 配置目录都已删除。请重新点击「在应用内登录」。",
                (true, false) => "本机登录记录已清除，但 WebView2 配置目录仍被占用（可能还有校园窗口没关）；"
                    + "已安排下次打开时重试。在清理完成前，请勿把本机登录视为已完全清除。",
                (false, true) => "WebView2 配置目录已删除，但本机登录记录清除失败：" + sessionError,
                (false, false) => "清除未完成：" + sessionError + " " + profileError,
            };
            SessionChanged?.Invoke(this, EventArgs.Empty);

            var done = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "退出并清除",
                Content = message,
                CloseButtonText = "知道了",
            };
            await done.ShowAsync();
            CloseRequested?.Invoke(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            ShowSessionNote("退出并清除失败：" + ex.Message);
        }
        finally
        {
            _sessionBusy = false;
            LogoutButton.IsEnabled = true;
            RefreshSessionPanel();
        }
    }

    /// <summary>
    /// Closes the WebView2 control and asks Chromium to delete the dedicated profile. The folder may
    /// still be locked while the browser process exits; the caller reports that honestly and leaves
    /// a retry marker instead of claiming a clean logout.
    /// </summary>
    private async Task DisposeWebViewAsync()
    {
        var core = Core;
        if (core is not null)
        {
            core.NavigationStarting -= OnNavigationStarting;
            core.NavigationCompleted -= OnNavigationCompleted;
            core.NewWindowRequested -= OnNewWindowRequested;
            core.DocumentTitleChanged -= OnDocumentTitleChanged;
            core.HistoryChanged -= OnHistoryChanged;

            try
            {
                core.Profile.Delete();
            }
            catch (Exception)
            {
                // The folder delete below is the authoritative result.
            }
        }

        if (_webView is not null)
        {
            try
            {
                _webView.Close();
            }
            catch (Exception)
            {
                // A control that never initialized has nothing to close.
            }

            CampusWebViewHost.Children.Remove(_webView);
            _webView = null;
        }

        _webViewReady = false;
        _environment = null;
        _activeUserDataFolder = null;
        await Task.CompletedTask;
    }

    private void ShowBlockedBanner(string? url, string? reason)
    {
        // 拦截提示与加载失败面板互斥，避免同时显示两条互相矛盾的原因。
        BrowserErrorBorder.Visibility = Visibility.Collapsed;
        BrowserErrorText.Text = string.Empty;
        BlockedUrlText.Text = string.IsNullOrWhiteSpace(url) ? "（未知地址）" : url;
        BlockedReasonText.Text = (string.IsNullOrWhiteSpace(reason)
                ? "该地址不在校园白名单内。"
                : "已拦截：" + reason + "。")
            + " 白名单只包含 literature.campusSources 的来源域名和所选学校的入口域名；"
            + "如学校登录需要其他域名，请改用「系统浏览器」。";
        BlockedBanner.Visibility = Visibility.Visible;
        // 拦截提示必须真正可见：WebView2 用独立合成层，会盖住同级面板。
        SetWebViewVisible(false);
    }

    private void HideBlockedBanner()
    {
        BlockedBanner.Visibility = Visibility.Collapsed;
        BlockedUrlText.Text = string.Empty;
        BlockedReasonText.Text = string.Empty;
        SetWebViewVisible(true);
    }

    private void ShowSessionNote(string message)
    {
        SessionNoteText.Text = message;
        SessionNoteBorder.Visibility = Visibility.Visible;
    }

    // ---------------------------------------------------------------------------------------
    // Small UI helpers.
    // ---------------------------------------------------------------------------------------

    private void ShowBrowserError(string message)
    {
        BlockedBanner.Visibility = Visibility.Collapsed;
        BlockedUrlText.Text = string.Empty;
        BlockedReasonText.Text = string.Empty;
        BrowserErrorText.Text = message;
        BrowserErrorBorder.Visibility = Visibility.Visible;
        BrowserStatusText.Text = message;
        // WebView2 的页面由独立合成层绘制，会盖住同级的错误面板；出错时先收起它。
        SetWebViewVisible(false);
    }

    private void SetWebViewVisible(bool visible)
    {
        if (_webView is { } view)
        {
            view.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    private void HideBrowserError()
    {
        BrowserErrorText.Text = string.Empty;
        BrowserErrorBorder.Visibility = Visibility.Collapsed;
        SetWebViewVisible(true);
    }

    private void ShowExtractNote(string message)
    {
        ExtractNoteText.Text = message;
        ExtractNoteBorder.Visibility = Visibility.Visible;
    }

    private void ShowProbeNote(string message)
    {
        ProbeNoteText.Text = message;
        ProbeNoteBorder.Visibility = Visibility.Visible;
    }

    private static string DescribeCoreError(Exception ex) => ex switch
    {
        NativeCoreUnavailableException unavailable => "核心动态库不可用：" + unavailable.Message,
        NativeCoreException core => core.Message,
        NativeCoreInvocationException invocation => "核心通信失败：" + invocation.Message,
        _ => ex.Message,
    };
}

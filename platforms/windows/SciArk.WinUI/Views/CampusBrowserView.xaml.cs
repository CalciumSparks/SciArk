using System.Collections.ObjectModel;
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

    private static readonly string UserDataFolder = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SciArk",
        "campus-webview");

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
    private string? _projectId;
    private string? _sourceId;
    private bool _webViewReady;
    private bool _extractBusy;
    private bool _probeBusy;
    private bool _schemaBusy;
    private bool _schemasLoaded;

    public CampusBrowserView()
    {
        InitializeComponent();
        SelectorList.ItemsSource = _selectors;
        SavedSchemaList.ItemsSource = _schemas;

        CampusWebView.CoreWebView2Initialized += OnCoreWebView2Initialized;
        BrowserLoadingRing.IsActive = false;
        BrowserLoadingPanel.Visibility = Visibility.Collapsed;
    }

    /// <summary>Raised when the user closes the campus browser.</summary>
    public event EventHandler? CloseRequested;

    /// <summary>Raised after <c>papers.import</c> accepted extracted records.</summary>
    public event EventHandler<CampusPapersImportedEventArgs>? PapersImported;

    /// <summary>
    /// Opens <paramref name="url"/> in the campus browser for <paramref name="projectId"/>. The
    /// caller makes this control visible first; initialization failures are shown in place.
    /// </summary>
    public async Task OpenAsync(string label, string url, string projectId, string sourceId)
    {
        _projectId = projectId;
        _sourceId = sourceId;
        _proposal = null;
        _selectors.Clear();
        SaveSchemaButton.IsEnabled = false;
        SchemaSaveStateText.Text = string.Empty;
        ProbeStateText.Text = "尚未分析。";
        ProbeNoteBorder.Visibility = Visibility.Collapsed;
        ExtractStateText.Text = "尚未提取。";
        ExtractNoteBorder.Visibility = Visibility.Collapsed;
        HideBrowserError();

        BrowserTitleText.Text = string.IsNullOrWhiteSpace(label) ? "校园检索窗口" : label;
        BrowserSubtitleText.Text = "在独立 WebView2 配置目录中打开校园入口；SciArk 不读取或保存登录凭据。";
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
        if (_webViewReady)
        {
            return;
        }

        if (CampusWebView.CoreWebView2 is not null)
        {
            _webViewReady = true;
            return;
        }

        try
        {
            Directory.CreateDirectory(UserDataFolder);
            _environment ??= await CoreWebView2Environment.CreateWithOptionsAsync(
                browserExecutableFolder: null,
                userDataFolder: UserDataFolder,
                options: new CoreWebView2EnvironmentOptions());
            await CampusWebView.EnsureCoreWebView2Async(_environment);

            var core = CampusWebView.CoreWebView2;
            if (core is null)
            {
                throw new InvalidOperationException("WebView2 返回了空的 CoreWebView2 实例。");
            }

            core.NavigationStarting += OnNavigationStarting;
            core.NavigationCompleted += OnNavigationCompleted;
            core.NewWindowRequested += OnNewWindowRequested;
            core.DocumentTitleChanged += OnDocumentTitleChanged;
            core.HistoryChanged += OnHistoryChanged;

            _webViewReady = true;
            BrowserStatusText.Text = "校园窗口已就绪。登录状态只保存在 "
                + "%LOCALAPPDATA%\\SciArk\\campus-webview。";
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

    private void OnNavigationStarting(CoreWebView2 sender, CoreWebView2NavigationStartingEventArgs args)
    {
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

        var core = CampusWebView.CoreWebView2;
        if (core is not null && !string.IsNullOrWhiteSpace(core.Source))
        {
            BrowserAddressBox.Text = core.Source;
        }

        UpdateHistoryButtons();
        if (!args.IsSuccess)
        {
            ShowBrowserError($"页面加载失败（{args.WebErrorStatus}）。可点「重新加载」，或改用「系统浏览器」。");
            BrowserStatusText.Text = "页面加载失败。";
        }
        else
        {
            HideBrowserError();
            BrowserStatusText.Text = "页面已加载。可登录学校门户并打开检索结果页后提取文献。";
        }
    }

    private void OnNewWindowRequested(CoreWebView2 sender, CoreWebView2NewWindowRequestedEventArgs args)
    {
        // Campus portals often open result links with target=_blank; keep the user inside the same
        // isolated profile rather than spawning an unmanaged popup window.
        args.Handled = true;
        if (!string.IsNullOrWhiteSpace(args.Uri) && CampusWebView.CoreWebView2 is { } core)
        {
            core.Navigate(args.Uri);
        }
    }

    private void OnDocumentTitleChanged(CoreWebView2 sender, object args)
    {
        var title = CampusWebView.CoreWebView2?.DocumentTitle;
        if (!string.IsNullOrWhiteSpace(title))
        {
            BrowserSubtitleText.Text = title.Trim();
        }
    }

    private void OnHistoryChanged(CoreWebView2 sender, object args) => UpdateHistoryButtons();

    private void UpdateHistoryButtons()
    {
        var core = CampusWebView.CoreWebView2;
        BrowserBackButton.IsEnabled = core?.CanGoBack ?? false;
        BrowserForwardButton.IsEnabled = core?.CanGoForward ?? false;
        BrowserReloadButton.IsEnabled = core is not null;
    }

    private void NavigateTo(string address)
    {
        if (CampusWebView.CoreWebView2 is not { } core)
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
        if (CampusWebView.CoreWebView2?.CanGoBack == true)
        {
            CampusWebView.CoreWebView2.GoBack();
        }
    }

    private void OnForwardClick(object sender, RoutedEventArgs e)
    {
        if (CampusWebView.CoreWebView2?.CanGoForward == true)
        {
            CampusWebView.CoreWebView2.GoForward();
        }
    }

    private void OnReloadClick(object sender, RoutedEventArgs e)
    {
        CampusWebView.CoreWebView2?.Reload();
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
        var address = CampusWebView.CoreWebView2?.Source;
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
        if (CampusWebView.CoreWebView2 is not { } core)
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
            var raw = await CampusWebView.CoreWebView2!.ExecuteScriptAsync(expression);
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
        ProbeStateText.Text = "正在探测当前页面…";
        ProbeNoteBorder.Visibility = Visibility.Collapsed;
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
            var schema = proposal.Schema;
            if (schema is not null)
            {
                foreach (var (field, label) in SelectorLabels)
                {
                    _selectors.Add(new CampusSelectorItem(field, label, schema.GetSelector(field)));
                }
            }

            ProbeStateText.Text =
                $"置信度 {proposal.Confidence:0.00}（启发式）· {proposal.Notes}";
            SaveSchemaButton.IsEnabled = schema is not null;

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
    // Small UI helpers.
    // ---------------------------------------------------------------------------------------

    private void ShowBrowserError(string message)
    {
        BrowserErrorText.Text = message;
        BrowserErrorBorder.Visibility = Visibility.Visible;
    }

    private void HideBrowserError()
    {
        BrowserErrorText.Text = string.Empty;
        BrowserErrorBorder.Visibility = Visibility.Collapsed;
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

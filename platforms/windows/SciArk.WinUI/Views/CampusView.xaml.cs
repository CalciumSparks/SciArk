using System.Collections.ObjectModel;
using System.Globalization;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.System;
using DispatcherQueueTimer = Microsoft.UI.Dispatching.DispatcherQueueTimer;

namespace SciArk.WinUI.Views;

/// <summary>
/// M2.4 campus entry point for the literature workspace: school search backed by
/// <c>campus.searchSchools</c>, the persisted current-school card (<c>campus.selectedSchool</c> /
/// <c>campus.applySchool</c>), and the 33 campus sources resolved against the selected school's
/// derived WebVPN <c>templates</c>. Opening a source raises <see cref="SourceOpenRequested"/>; the
/// page hosts the in-app WebView2 browser because that is the only place a campus login survives.
/// </summary>
public sealed partial class CampusView : UserControl
{
    private readonly DispatcherQueueTimer _searchDebounce;
    private readonly ObservableCollection<CampusSchoolRow> _schools = new();
    private readonly ObservableCollection<CampusSourceRow> _sources = new();
    private List<CampusSourceInfo> _catalogue = [];
    private CampusSchoolSelection? _selection;
    private CampusSchoolDetail? _detail;
    private bool _initialized;
    private bool _schoolBusy;
    private bool _sessionClearBusy;

    public CampusView()
    {
        InitializeComponent();
        SchoolResultsList.ItemsSource = _schools;
        CampusSourcesList.ItemsSource = _sources;

        _searchDebounce = DispatcherQueue.CreateTimer();
        _searchDebounce.Interval = TimeSpan.FromMilliseconds(350);
        _searchDebounce.IsRepeating = false;
        _searchDebounce.Tick += async (_, _) => await RunSchoolSearchAsync();

        Loaded += OnLoaded;
    }

    /// <summary>Raised when a campus source row with a usable URL is chosen.</summary>
    public event EventHandler<CampusSourceOpenEventArgs>? SourceOpenRequested;

    /// <summary>
    /// Loads the catalogue and the persisted school selection once. Safe to call repeatedly; the
    /// workspace calls this when module 02 is selected because the section may not have been
    /// loaded yet at page construction time.
    /// </summary>
    public async Task EnsureInitializedAsync()
    {
        if (_initialized)
        {
            return;
        }

        _initialized = true;
        await InitializeAsync();
    }

    private async void OnLoaded(object sender, RoutedEventArgs e) => await EnsureInitializedAsync();

    private async Task InitializeAsync()
    {
        SchoolStateText.Text = "正在读取全国高校入口库…";
        SourceStateText.Text = "正在读取校园来源…";

        try
        {
            var sources = await Task.Run(() => App.Core.GetCampusSources());
            _catalogue = sources.Sources;
        }
        catch (Exception ex)
        {
            _catalogue = [];
            SourceStateText.Text = "校园来源读取失败。";
            SourceNoteText.Text = DescribeCoreError(ex);
        }

        try
        {
            _selection = await Task.Run(() => App.Core.GetSelectedCampusSchool());
            if (_selection is not null)
            {
                await LoadDetailAsync(_selection.Name);
            }
        }
        catch (Exception ex)
        {
            // A missing/old core must not hide the catalogue; the source list still falls back to
            // the catalogue URLs and the error stays visible instead of being fabricated away.
            SchoolStateText.Text = "读取已选学校失败：" + DescribeCoreError(ex);
            RenderSelection();
            RebuildSources();
            UpdateLoginEntry();
            RefreshSession();
            return;
        }

        RenderSelection();
        RebuildSources();
        UpdateLoginEntry();
        RefreshSession();
        SchoolStateText.Text = _selection is null
            ? "输入关键词开始搜索。"
            : $"已选择「{_selection.Name}」。搜索其他学校可替换当前选择。";
    }

    private void RenderSelection()
    {
        if (_selection is null)
        {
            CurrentSchoolBorder.Visibility = Visibility.Collapsed;
            return;
        }

        CurrentSchoolBorder.Visibility = Visibility.Visible;
        CurrentSchoolNameText.Text = _selection.Name;
        CurrentSchoolAccessText.Text = CampusLabels.AccessLabel(
            _detail?.Access ?? (string.IsNullOrWhiteSpace(_selection.VpnHost) ? "portal" : "webvpn"));

        var meta = new List<string>();
        if (!string.IsNullOrWhiteSpace(_selection.VpnHost))
        {
            meta.Add($"WebVPN {_selection.VpnHost}");
        }

        if (!string.IsNullOrWhiteSpace(_detail?.Vpn?.Product))
        {
            meta.Add(_detail!.Vpn!.Product);
        }
        else if (!string.IsNullOrWhiteSpace(_selection.VpnType))
        {
            meta.Add(_selection.VpnType);
        }

        if (!string.IsNullOrWhiteSpace(_selection.VpnLogin))
        {
            meta.Add($"登录方式 {_selection.VpnLogin}");
        }

        CurrentSchoolMetaText.Text = meta.Count > 0
            ? string.Join(" · ", meta)
            : "入口库未收录该校 WebVPN 网关。";

        var entryCount = _detail?.EntryCount ?? _selection.Entries.Count;
        var templateCount = _detail?.Templates.Count ?? _selection.Templates.Count;
        var carsi = _detail?.Carsi?.Idp;
        if (string.IsNullOrWhiteSpace(carsi))
        {
            carsi = _selection.CarsiIdp;
        }

        CurrentSchoolStatsText.Text =
            $"{entryCount} 个已购入口 · {templateCount} 个派生模板 · CARSI {(string.IsNullOrWhiteSpace(carsi) ? "未收录" : carsi)}";

        var derived = FormatDerivedAt(_selection.DerivedAt);
        CurrentSchoolDerivedText.Text = derived;
        CurrentSchoolDerivedText.Visibility = derived.Length == 0 ? Visibility.Collapsed : Visibility.Visible;

        if (_detail?.Unsupported is { } unsupported
            && (!string.IsNullOrWhiteSpace(unsupported.Reason) || !string.IsNullOrWhiteSpace(unsupported.Workaround)))
        {
            var note = "入口库提示：" + unsupported.Reason;
            if (!string.IsNullOrWhiteSpace(unsupported.Workaround))
            {
                note += " 建议：" + unsupported.Workaround;
            }

            CurrentSchoolNoteText.Text = note.Trim();
            CurrentSchoolNoteText.Visibility = Visibility.Visible;
        }
        else
        {
            CurrentSchoolNoteText.Visibility = Visibility.Collapsed;
        }
    }

    private void RebuildSources()
    {
        _sources.Clear();
        if (_catalogue.Count == 0)
        {
            SourceStateText.Text = "没有读取到校园来源。";
            SourceNoteText.Text = "请确认核心已就绪后返回文献页重试。";
            return;
        }

        foreach (var source in _catalogue)
        {
            _sources.Add(new CampusSourceRow(source, _selection));
        }

        var openable = _sources.Count(row => row.CanOpen);
        var webVpn = _sources.Count(row => row.IsWebVpn);
        SourceStateText.Text = $"{_sources.Count} 个来源 · {openable} 个可打开";

        SourceNoteText.Text = _selection is null
            ? "未选择学校：优先使用校方门户地址；没有地址的条目已禁用。选择学校后可按 WebVPN 网关派生入口。"
            : $"已按「{_selection.Name}」派生 {webVpn} 个 WebVPN 入口（共 {_sources.Count} 个来源）。登录学校门户后即可访问已购资源；SciArk 不绕过任何访问控制。";
    }

    private void OnSchoolQueryChanged(object sender, TextChangedEventArgs e)
    {
        if (!_initialized)
        {
            return;
        }

        var query = SchoolQueryBox.Text.Trim();
        _searchDebounce.Stop();
        if (query.Length == 0)
        {
            _schools.Clear();
            SchoolResultsList.Visibility = Visibility.Collapsed;
            SchoolStateText.Text = "输入关键词开始搜索。";
            return;
        }

        SchoolStateText.Text = "准备搜索…";
        _searchDebounce.Start();
    }

    private async void OnSchoolQueryKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Enter)
        {
            return;
        }

        e.Handled = true;
        _searchDebounce.Stop();
        await RunSchoolSearchAsync();
    }

    private async void OnSchoolSearchClick(object sender, RoutedEventArgs e)
    {
        _searchDebounce.Stop();
        await RunSchoolSearchAsync();
    }

    private async Task RunSchoolSearchAsync()
    {
        if (_schoolBusy)
        {
            return;
        }

        var query = SchoolQueryBox.Text.Trim();
        if (query.Length == 0)
        {
            SchoolStateText.Text = "输入关键词开始搜索。";
            return;
        }

        _schoolBusy = true;
        SchoolSearchButton.IsEnabled = false;
        HideSchoolError();
        SchoolStateText.Text = $"正在搜索「{query}」…";

        try
        {
            var result = await Task.Run(() => App.Core.SearchCampusSchools(query, 30));
            _schools.Clear();
            foreach (var school in result.Schools)
            {
                _schools.Add(new CampusSchoolRow(school));
            }

            SchoolResultsList.Visibility = _schools.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
            SchoolStateText.Text = _schools.Count == 0
                ? $"没有匹配「{query}」的学校。可换关键词；该校若未被入口库收录，也可在浏览器中直接打开学校门户。"
                : $"共 {result.Total} 所匹配，显示前 {_schools.Count} 所。点击一行应用该校。";
        }
        catch (Exception ex)
        {
            _schools.Clear();
            SchoolResultsList.Visibility = Visibility.Collapsed;
            ShowSchoolError("搜索学校失败：" + DescribeCoreError(ex));
            SchoolStateText.Text = "搜索失败。";
        }
        finally
        {
            _schoolBusy = false;
            SchoolSearchButton.IsEnabled = true;
        }
    }

    private async void OnSchoolResultClick(object sender, ItemClickEventArgs e)
    {
        if (e.ClickedItem is not CampusSchoolRow row || _schoolBusy)
        {
            return;
        }

        await ApplySchoolAsync(row.Name);
    }

    private async Task ApplySchoolAsync(string name)
    {
        _schoolBusy = true;
        SchoolSearchButton.IsEnabled = false;
        HideSchoolError();
        ClearSchoolNoteText.Visibility = Visibility.Collapsed;
        SchoolStateText.Text = $"正在应用「{name}」…";

        try
        {
            var selection = await Task.Run(() => App.Core.ApplyCampusSchool(name));
            _selection = selection;
            await LoadDetailAsync(name);
            RenderSelection();
            RebuildSources();
            UpdateLoginEntry();
            SchoolResultsList.Visibility = Visibility.Collapsed;
            SchoolStateText.Text = $"已选择「{selection.Name}」。检索入口已按该校 WebVPN 网关派生。";

            // Applying a school proves the 0.9.0 campus write path works; the previous local-only
            // clear notice no longer applies to this session.
            ClearSchoolNoteText.Visibility = Visibility.Collapsed;
        }
        catch (Exception ex)
        {
            ShowSchoolError("应用学校失败：" + DescribeCoreError(ex));
            SchoolStateText.Text = "应用学校失败。";
        }
        finally
        {
            _schoolBusy = false;
            SchoolSearchButton.IsEnabled = true;
        }
    }

    private async Task LoadDetailAsync(string name)
    {
        try
        {
            _detail = await Task.Run(() => App.Core.GetCampusSchool(name));
        }
        catch (Exception)
        {
            // The selection card still renders from the persisted selection; the detail call only
            // adds product/entry/CARSI context. Swallowing here is deliberate, not a fake success:
            // the card never claims data it did not receive.
            _detail = null;
        }
    }

    private void OnClearSchoolClick(object sender, RoutedEventArgs e)
    {
        _selection = null;
        _detail = null;
        CurrentSchoolBorder.Visibility = Visibility.Collapsed;
        RebuildSources();
        UpdateLoginEntry();
        SchoolStateText.Text = "已清除本次窗口的学校显示。";
        ClearSchoolNoteText.Text =
            "说明：核心 0.9.0 协议目前没有提供清除已保存学校的写入方法（只有 campus.applySchool / campus.selectedSchool），"
            + "因此这里只清除本窗口的显示；重新打开应用仍会读取上次保存的学校。如需持久清除，请等待核心补充该方法。";
        ClearSchoolNoteText.Visibility = Visibility.Visible;
    }

    private void OnSourceOpenClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button button
            || button.DataContext is not CampusSourceRow row
            || string.IsNullOrWhiteSpace(row.Url))
        {
            return;
        }

        SourceOpenRequested?.Invoke(
            this,
            new CampusSourceOpenEventArgs(
                row.Id,
                row.Label,
                row.Url!,
                CampusOriginAllowlist.Build(_catalogue, _selection),
                _selection?.Name));
    }

    // ---------------------------------------------------------------------------------------
    // M2.3.0 in-app login entry and client-local session state.
    // ---------------------------------------------------------------------------------------

    private void OnCampusLoginClick(object sender, RoutedEventArgs e)
    {
        var target = ResolveLoginTarget();
        if (target is null)
        {
            ShowSessionNote("没有可用的校园入口：请先选择学校，或确认核心已返回校园来源。");
            return;
        }

        CampusSessionNoteText.Visibility = Visibility.Collapsed;
        SourceOpenRequested?.Invoke(
            this,
            new CampusSourceOpenEventArgs(
                target.SourceId,
                target.Label,
                target.Url,
                CampusOriginAllowlist.Build(_catalogue, _selection),
                _selection?.Name));
    }

    private void UpdateLoginEntry()
    {
        var target = ResolveLoginTarget();
        CampusLoginButton.IsEnabled = target is not null;
        CampusLoginTargetText.Text = target is null
            ? "没有可用的校园入口：请先选择学校，或确认核心已返回校园来源。"
            : target.Url;
    }

    /// <summary>
    /// Re-reads the client-local session record. Called when the section loads, after the campus
    /// window closes and after 退出并清除.
    /// </summary>
    public void RefreshSession()
    {
        var ok = CampusSessionStore.TryLoad(out var record, out var error);
        var now = DateTimeOffset.Now;
        var state = CampusSessionPolicy.Evaluate(record, now);

        CampusSessionStateText.Text = CampusSessionPolicy.Label(state);
        CampusSessionStateText.Foreground = state switch
        {
            CampusSessionState.SignedIn => CampusLabels.ResolveBrush("PineBrush"),
            CampusSessionState.Expired => CampusLabels.ResolveBrush("GoldBrush"),
            CampusSessionState.Blocked => CampusLabels.ResolveBrush("RedBrush"),
            _ => CampusLabels.ResolveBrush("MutedBrush"),
        };
        CampusSessionDetailText.Text = CampusSessionPolicy.Describe(record, now);

        if (!ok && !string.IsNullOrWhiteSpace(error))
        {
            ShowSessionNote(error);
        }
    }

    private async void OnCampusClearSessionClick(object sender, RoutedEventArgs e)
    {
        if (_sessionClearBusy)
        {
            return;
        }

        _sessionClearBusy = true;
        CampusSessionClearButton.IsEnabled = false;
        try
        {
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "退出并清除本地校园登录？",
                Content = "这会删除本机的校园 WebView2 配置目录（默认在 %LOCALAPPDATA%\\SciArk\\campus-webview，"
                    + "不可写时改用数据目录或临时目录下的回退副本），"
                    + "并清除本机的校园登录记录。学校账号本身不会被退出或修改。若校园检索窗口还开着，请先关闭它。",
                PrimaryButtonText = "退出并清除",
                CloseButtonText = "取消",
                DefaultButton = ContentDialogButton.Close,
            };

            if (await dialog.ShowAsync() != ContentDialogResult.Primary)
            {
                return;
            }

            var cleared = CampusSessionStore.TryClear(out var sessionError);
            var deleted = CampusWebProfile.TryDeleteProfileDirectory(out var profileError);
            var retryScheduled = false;
            if (deleted)
            {
                CampusWebProfile.ClearResetMarker();
            }
            else
            {
                retryScheduled = CampusWebProfile.RequestReset();
            }

            var retryNote = retryScheduled
                ? "已安排下次启动重试。"
                : "本机无法写入重试标记，请在关闭本窗口后手动删除残留目录。";

            CampusSessionNoteText.Text = (cleared, deleted) switch
            {
                (true, true) => "已退出并清除：本机登录记录与 WebView2 配置目录都已删除。",
                (true, false) => "本机登录记录已清除。" + (profileError ?? "WebView2 配置目录未能删除。") +
                    retryNote + "在清理完成前，请勿把本机登录视为已完全清除。",
                (false, true) => "WebView2 配置目录已删除，但本机登录记录清除失败：" + sessionError,
                (false, false) => "清除未完成：" + sessionError + " " + profileError + retryNote,
            };
            CampusSessionNoteText.Visibility = Visibility.Visible;
            RefreshSession();
        }
        catch (Exception ex)
        {
            ShowSessionNote("退出并清除失败：" + ex.Message);
        }
        finally
        {
            _sessionClearBusy = false;
            CampusSessionClearButton.IsEnabled = true;
        }
    }

    private void ShowSessionNote(string message)
    {
        CampusSessionNoteText.Text = message;
        CampusSessionNoteText.Visibility = Visibility.Visible;
    }

    /// <summary>
    /// The explicit 在应用内登录 target: the selected school's derived entry (cnki / wanfang /
    /// scholar first, then other templates, entries and finally the school root), or the first
    /// catalogue source with a URL when no school is selected.
    /// </summary>
    private LoginTarget? ResolveLoginTarget()
    {
        if (_selection is not null)
        {
            if (CampusLabels.ToOpenableUrl(_selection.VpnLogin) is { } loginUrl)
            {
                return new LoginTarget(loginUrl, "campus-login", $"在应用内登录 · {_selection.Name}");
            }
            if (CampusLabels.ToOpenableUrl(_selection.CarsiIdp) is { } carsiUrl)
            {
                return new LoginTarget(carsiUrl, "carsi-idp", $"在应用内登录 · {_selection.Name}（CARSI）");
            }

            foreach (var key in new[] { "cnki", "wanfang", "scholar" })
            {
                if (_selection.Templates.TryGetValue(key, out var template)
                    && CampusLabels.ToOpenableUrl(template) is { } templateUrl)
                {
                    return new LoginTarget(templateUrl, key, $"在应用内登录 · {_selection.Name}");
                }
            }

            foreach (var pair in _selection.Templates.OrderBy(pair => pair.Key, StringComparer.Ordinal))
            {
                if (CampusLabels.ToOpenableUrl(pair.Value) is { } templateUrl)
                {
                    return new LoginTarget(templateUrl, pair.Key, $"在应用内登录 · {_selection.Name}");
                }
            }

            foreach (var pair in _selection.Entries)
            {
                if (CampusLabels.ToOpenableUrl(pair.Value) is { } entryUrl)
                {
                    return new LoginTarget(entryUrl, "campus-entry", $"在应用内登录 · {_selection.Name}");
                }
            }

            foreach (var root in _selection.Roots)
            {
                var host = root.Trim();
                if (host.Length == 0)
                {
                    continue;
                }

                var candidate = host.Contains("://", StringComparison.Ordinal) ? host : "https://" + host;
                if (CampusLabels.ToOpenableUrl(candidate) is { } rootUrl)
                {
                    return new LoginTarget(rootUrl, "campus-root", $"在应用内登录 · {_selection.Name}");
                }
            }
        }

        foreach (var source in _catalogue)
        {
            if (CampusLabels.ToOpenableUrl(source.SearchUrl) is { } catalogueUrl)
            {
                return new LoginTarget(catalogueUrl, source.Id, $"在应用内登录 · {source.Label}");
            }
        }

        return null;
    }

    private sealed record LoginTarget(string Url, string SourceId, string Label);

    private void ShowSchoolError(string message)
    {
        SchoolErrorText.Text = message;
        SchoolErrorBorder.Visibility = Visibility.Visible;
    }

    private void HideSchoolError()
    {
        SchoolErrorText.Text = string.Empty;
        SchoolErrorBorder.Visibility = Visibility.Collapsed;
    }

    private static string FormatDerivedAt(string derivedAt)
    {
        if (string.IsNullOrWhiteSpace(derivedAt))
        {
            return string.Empty;
        }

        return DateTimeOffset.TryParse(
            derivedAt,
            CultureInfo.InvariantCulture,
            DateTimeStyles.RoundtripKind,
            out var parsed)
            ? $"派生时间 {parsed.ToLocalTime():yyyy-MM-dd HH:mm}"
            : $"派生时间 {derivedAt}";
    }

    private static string DescribeCoreError(Exception ex) => ex switch
    {
        NativeCoreUnavailableException unavailable => "核心动态库不可用：" + unavailable.Message,
        NativeCoreException core => core.Message,
        NativeCoreInvocationException invocation => "核心通信失败：" + invocation.Message,
        _ => ex.Message,
    };
}

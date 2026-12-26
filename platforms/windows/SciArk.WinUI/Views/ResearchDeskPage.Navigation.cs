using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.System;

namespace SciArk.WinUI.Views;

/// <summary>
/// Meridian 2.0 navigation enhancements: focused sub-tabs per station, live left-rail telemetry
/// badges, the Ctrl+K global command palette, and the Copilot context usage chip.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private readonly Dictionary<string, string> _activeSubTabs = new(StringComparer.Ordinal);
    private bool _subTabsInitialized;

    private List<CommandPaletteItem> _paletteItems = [];
    private int _paletteSelectedIndex;

    private void EnsureSubTabsInitialized()
    {
        if (_subTabsInitialized)
        {
            return;
        }
        _subTabsInitialized = true;
        foreach (var station in WorkspaceNavigationRules.Stations)
        {
            _activeSubTabs[station] = WorkspaceNavigationRules.DefaultSubTabFor(station);
            RenderSubTabBar(station);
            ApplySubTabVisibility(station);
        }
    }

    private StackPanel? SubTabPanelFor(string station) => station switch
    {
        "desk" => DeskSubTabsPanel,
        "discover" => DiscoverSubTabsPanel,
        "read" => ReadSubTabsPanel,
        "synthesize" => SynthesizeSubTabsPanel,
        "write" => WriteSubTabsPanel,
        "review" => ReviewSubTabsPanel,
        _ => null,
    };

    private void SelectSubTab(string station, string subTabId)
    {
        if (!WorkspaceNavigationRules.IsValidSubTab(station, subTabId))
        {
            subTabId = WorkspaceNavigationRules.DefaultSubTabFor(station);
        }
        _activeSubTabs[station] = subTabId;
        RenderSubTabBar(station);
        ApplySubTabVisibility(station);
        if (_activeTab == station)
        {
            ContentScroll.ChangeView(null, 0, null, true);
        }
    }

    private void RenderSubTabBar(string station)
    {
        var panel = SubTabPanelFor(station);
        if (panel is null)
        {
            return;
        }
        panel.Children.Clear();

        var active = _activeSubTabs.GetValueOrDefault(station, WorkspaceNavigationRules.DefaultSubTabFor(station));
        var tabs = WorkspaceNavigationRules.SubTabsFor(station);
        foreach (var tab in tabs)
        {
            var isSelected = string.Equals(active, tab.Id, StringComparison.Ordinal);
            var capturedStation = station;
            var capturedId = tab.Id;
            var btn = new Button
            {
                Content = tab.Label,
                Style = St(isSelected ? "SubTabActiveButtonStyle" : "SubTabButtonStyle"),
            };
            ToolTipService.SetToolTip(btn, tab.Description);
            btn.Click += (_, _) => SelectSubTab(capturedStation, capturedId);
            panel.Children.Add(btn);
        }

        // Keep an "全部" option so power users can expand every card in the station if desired.
        var allSelected = string.Equals(active, WorkspaceNavigationRules.AllSubTabId, StringComparison.Ordinal);
        var allStation = station;
        var allBtn = new Button
        {
            Content = "全部",
            Style = St(allSelected ? "SubTabActiveButtonStyle" : "SubTabButtonStyle"),
        };
        ToolTipService.SetToolTip(allBtn, "同时展开当前站点的全部卡片");
        allBtn.Click += (_, _) => SelectSubTab(allStation, WorkspaceNavigationRules.AllSubTabId);
        panel.Children.Add(allBtn);
    }

    private void ApplySubTabVisibility(string station)
    {
        var active = _activeSubTabs.GetValueOrDefault(station, WorkspaceNavigationRules.DefaultSubTabFor(station));
        var showAll = string.Equals(active, WorkspaceNavigationRules.AllSubTabId, StringComparison.Ordinal);

        void SetVis(FrameworkElement? el, bool visible)
        {
            if (el is not null)
            {
                el.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
            }
        }

        switch (station)
        {
            case "desk":
                SetVis(DeskTaskCard, showAll || active == "overview");
                SetVis(DeskRouteCard, showAll || active == "overview");
                SetVis(DeskMetricsGrid, showAll || active == "overview");
                SetVis(DeskNextActionsCard, showAll || active == "overview");
                SetVis(DeskEvidenceSummaryCard, showAll || active == "overview");
                SetVis(DeskProfileCard, showAll || active == "profile");
                SetVis(DeskWorkspaceCard, showAll || active == "profile");
                SetVis(DeskPlanHubCard, showAll || active == "plan");
                break;

            case "discover":
                SetVis(DiscoverSearchCard, showAll || active is "search" or "campus");
                SetVis(DiscoverSearchInputGrid, showAll || active == "search");
                SetVis(DiscoverCampusBlock, showAll || active == "campus");
                SetVis(DiscoverLibraryCard, showAll || active == "library");
                SetVis(DiscoverScreeningHubCard, showAll || active == "screening");
                break;

            case "read":
                SetVis(ReadSearchCard, showAll || active == "search");
                SetVis(ReadNextStepCard, showAll || active == "search" || active == "evidence");
                SetVis(ReadEvidenceCard, showAll || active == "evidence");
                SetVis(ReadMaterialImportCard, showAll || active == "archive");
                SetVis(ReadMaterialsListCard, showAll || active == "archive");
                SetVis(ReadNotesCard, showAll || active == "archive");
                SetVis(ReadGlossaryCard, showAll || active == "glossary");
                SetVis(ReadExplainHistoryCard, showAll || active == "glossary");
                break;

            case "synthesize":
                SetVis(SynthNextStepCard, showAll || active == "claims");
                SetVis(SynthMatrixCard, showAll || active == "claims");
                SetVis(SynthClaimsCard, showAll || active == "claims");
                SetVis(SynthConflictsCard, showAll || active == "conflicts");
                SetVis(SynthRecomputeCard, showAll || active == "recompute");
                SetVis(SynthMapCard, showAll || active == "map");
                SetVis(SynthMapListCard, showAll || active == "map");
                break;

            case "write":
                SetVis(WriteEditorCard, showAll || active == "compose");
                SetVis(WriteSuggestionsCard, showAll || active == "compose");
                SetVis(WriteDiagnosticsCard, showAll || active == "quality");
                SetVis(WriteLongformCard, showAll || active == "quality");
                SetVis(WriteBilingualCard, showAll || active == "bilingual");
                SetVis(WriteReferenceCard, showAll || active == "bilingual");
                SetVis(WriteClaimsCard, showAll || active == "history");
                SetVis(WriteHistoryCard, showAll || active == "history");
                SetVis(WritePublishHubCard, showAll || active == "publish");
                break;

            case "review":
                SetVis(ReviewActionCard, showAll || active == "findings" || active == "reports");
                SetVis(ReviewMetricsGrid, showAll || active == "findings");
                SetVis(ReviewFindingsCard, showAll || active == "findings");
                SetVis(ReviewStatcheckCard, showAll || active == "integrity");
                SetVis(ReviewIntegrityCard, showAll || active == "integrity");
                SetVis(ReviewFiguresCard, showAll || active == "figures");
                SetVis(ReviewPreflightCard, showAll || active == "figures");
                SetVis(ReviewReportsCard, showAll || active == "reports");
                SetVis(ReviewDeliverablesHubCard, showAll || active == "deliverables");
                break;
        }
    }

    // -------------------------------------------------------------------------------------
    // Left-rail telemetry badges
    // -------------------------------------------------------------------------------------

    private void UpdateRailBadges()
    {
        var narrow = RootGrid.ActualWidth > 0 && RootGrid.ActualWidth < 860;
        var papers = LibraryTotal;
        var evidence = _evidence.Count;
        var pendingClaims = _claims.Count(c => c.Status == "proposed");
        var pendingSuggestions = _suggestions.Count(s => s.Status == "pending");
        var pendingReview = _review?.Findings.Count(f => string.Equals(f.Disposition, "pending", StringComparison.Ordinal)) ?? 0;

        SetBadge(NavDeskBadge, NavDeskBadgeText, 0, accent: false, narrow);
        SetBadge(NavDiscoverBadge, NavDiscoverBadgeText, papers, accent: false, narrow);
        SetBadge(NavReadBadge, NavReadBadgeText, evidence, accent: false, narrow);
        SetBadge(NavSynthesizeBadge, NavSynthesizeBadgeText, pendingClaims, accent: pendingClaims > 0, narrow);
        SetBadge(NavWriteBadge, NavWriteBadgeText, pendingSuggestions, accent: pendingSuggestions > 0, narrow);
        SetBadge(NavReviewBadge, NavReviewBadgeText, pendingReview, accent: pendingReview > 0, narrow);
    }

    private void SetBadge(Border? border, TextBlock? text, int count, bool accent, bool narrow)
    {
        if (border is null || text is null)
        {
            return;
        }
        if (narrow || count <= 0)
        {
            border.Visibility = Visibility.Collapsed;
            return;
        }
        border.Visibility = Visibility.Visible;
        text.Text = count > 99 ? "99+" : count.ToString(System.Globalization.CultureInfo.InvariantCulture);
        border.Background = accent ? Br("BeaconSoftBrush") : Br("SurfaceAltBrush");
        text.Foreground = accent ? Br("BeaconDeepBrush") : Br("InkFaintBrush");
    }

    // -------------------------------------------------------------------------------------
    // Copilot context usage chip (Phase 7.1 deterministic offline mirror)
    // -------------------------------------------------------------------------------------

    private void OnCopilotInputChanged(object sender, TextChangedEventArgs e)
    {
        UpdateCopilotContextChip();
    }

    private void UpdateCopilotContextChip()
    {
        if (CopilotContextChipBorder is null || CopilotContextChipText is null)
        {
            return;
        }

        var query = CopilotInputBox?.Text ?? string.Empty;
        var activeEvidenceChars = _evidence
            .Where(card => card.Status == "active")
            .Take(8)
            .Sum(card => (card.Quote ?? string.Empty).Length);

        var estimate = ContextEstimateRules.Estimate(
            systemPromptChars: 650,
            taskPromptChars: 350,
            evidenceChars: activeEvidenceChars,
            queryText: query,
            outputBudget: ContextEstimateRules.DefaultOutputBudget,
            contextWindow: ContextEstimateRules.DefaultContextWindow);

        CopilotContextChipText.Text = "上下文 " + ContextEstimateRules.FormatChipLabel(estimate);
        switch (estimate.Status)
        {
            case "over_limit":
                CopilotContextChipBorder.Background = Br("EmberSoftBrush");
                CopilotContextChipText.Foreground = Br("EmberDeepBrush");
                break;
            case "near_limit":
                CopilotContextChipBorder.Background = Br("BeaconSoftBrush");
                CopilotContextChipText.Foreground = Br("BeaconDeepBrush");
                break;
            default:
                CopilotContextChipBorder.Background = Br("MossSoftBrush");
                CopilotContextChipText.Foreground = Br("MossDeepBrush");
                break;
        }
        ToolTipService.SetToolTip(
            CopilotContextChipBorder,
            $"离线估算（非精确分词器）\n系统 ≈ {estimate.Breakdown.System} · 任务 ≈ {estimate.Breakdown.TaskPrompt} · 证据 ≈ {estimate.Breakdown.Evidence} · 问题 ≈ {estimate.Breakdown.Query} · 预留输出 ≈ {estimate.Breakdown.OutputBudget}\n{string.Join(" ", estimate.Advice)}");
    }

    // -------------------------------------------------------------------------------------
    // Ctrl+K Global Command Palette
    // -------------------------------------------------------------------------------------

    private void OnCommandPaletteOpenClick(object sender, RoutedEventArgs e)
    {
        OpenCommandPalette();
    }

    private void OpenCommandPalette()
    {
        if (CommandPaletteOverlay is null || CommandPaletteSearchBox is null)
        {
            return;
        }
        CommandPaletteOverlay.Visibility = Visibility.Visible;
        CommandPaletteSearchBox.Text = string.Empty;
        _paletteSelectedIndex = 0;
        RenderCommandPaletteResults(string.Empty);
        DispatcherQueue.TryEnqueue(() =>
        {
            try { CommandPaletteSearchBox.Focus(FocusState.Programmatic); }
            catch { }
        });
    }

    private void CloseCommandPalette()
    {
        if (CommandPaletteOverlay is not null)
        {
            CommandPaletteOverlay.Visibility = Visibility.Collapsed;
        }
    }

    private void OnCommandPaletteCloseClick(object sender, RoutedEventArgs e)
    {
        CloseCommandPalette();
    }

    private void OnCommandPaletteBackdropTapped(object sender, TappedRoutedEventArgs e)
    {
        CloseCommandPalette();
    }

    private void OnCommandPaletteCardTapped(object sender, TappedRoutedEventArgs e)
    {
        e.Handled = true;
    }

    private void OnCommandPaletteSearchChanged(object sender, TextChangedEventArgs e)
    {
        _paletteSelectedIndex = 0;
        RenderCommandPaletteResults(CommandPaletteSearchBox?.Text ?? string.Empty);
    }

    private async void OnCommandPaletteSearchKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Escape)
        {
            e.Handled = true;
            CloseCommandPalette();
            return;
        }
        if (e.Key == VirtualKey.Down && _paletteItems.Count > 0)
        {
            e.Handled = true;
            _paletteSelectedIndex = (_paletteSelectedIndex + 1) % _paletteItems.Count;
            RenderCommandPaletteResults(CommandPaletteSearchBox?.Text ?? string.Empty);
            return;
        }
        if (e.Key == VirtualKey.Up && _paletteItems.Count > 0)
        {
            e.Handled = true;
            _paletteSelectedIndex = (_paletteSelectedIndex - 1 + _paletteItems.Count) % _paletteItems.Count;
            RenderCommandPaletteResults(CommandPaletteSearchBox?.Text ?? string.Empty);
            return;
        }
        if (e.Key == VirtualKey.Enter)
        {
            e.Handled = true;
            if (_paletteItems.Count > 0)
            {
                var idx = Math.Clamp(_paletteSelectedIndex, 0, _paletteItems.Count - 1);
                await ExecutePaletteItemAsync(_paletteItems[idx]);
            }
            else
            {
                var query = (CommandPaletteSearchBox?.Text ?? string.Empty).Trim();
                var intentTarget = ResearchIntent.Route(query);
                if (!string.IsNullOrWhiteSpace(intentTarget))
                {
                    CloseCommandPalette();
                    await SwitchToAsync(intentTarget);
                }
            }
        }
    }

    private void RenderCommandPaletteResults(string query)
    {
        if (CommandPaletteResultsPanel is null)
        {
            return;
        }
        CommandPaletteResultsPanel.Children.Clear();
        _paletteItems = CommandPaletteRules.Filter(query).ToList();

        if (_paletteItems.Count == 0)
        {
            var intentTarget = ResearchIntent.Route(query);
            var hint = string.IsNullOrWhiteSpace(intentTarget)
                ? "没有匹配的命令。试试搜索「发现 / 证据 / 复核 / 模型 / 引导 / 导出」。"
                : $"未找到直接命令；按回车可通过本地规则前往「{WorkspaceNavigationRules.StationLabel(intentTarget)}」。";
            CommandPaletteResultsPanel.Children.Add(new TextBlock
            {
                Text = hint,
                Style = St("CaptionTextStyle"),
                Margin = new Thickness(12, 16, 12, 16),
                TextWrapping = TextWrapping.Wrap,
            });
            return;
        }

        if (_paletteSelectedIndex >= _paletteItems.Count)
        {
            _paletteSelectedIndex = 0;
        }

        for (var i = 0; i < _paletteItems.Count; i++)
        {
            var item = _paletteItems[i];
            var selected = i == _paletteSelectedIndex;
            var grid = new Grid { ColumnSpacing = 10 };
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var left = new StackPanel { Spacing = 2 };
            var titleRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            titleRow.Children.Add(new TextBlock
            {
                Text = item.Title,
                FontSize = 13.5,
                FontWeight = selected ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal,
                Foreground = selected ? Br("PrimaryDeepBrush") : Br("InkBrush"),
            });
            titleRow.Children.Add(new Border
            {
                Style = St("NeutralPillBorderStyle"),
                Padding = new Thickness(6, 1, 6, 1),
                Child = new TextBlock
                {
                    Text = item.Category,
                    FontSize = 10,
                    Foreground = Br("MutedBrush"),
                },
            });
            left.Children.Add(titleRow);
            left.Children.Add(new TextBlock
            {
                Text = item.Subtitle,
                FontSize = 11.5,
                Foreground = Br("MutedBrush"),
                TextTrimming = TextTrimming.CharacterEllipsis,
            });
            grid.Children.Add(left);

            if (!string.IsNullOrWhiteSpace(item.Shortcut))
            {
                var chip = new Border
                {
                    Style = St("NeutralPillBorderStyle"),
                    Padding = new Thickness(7, 2, 7, 2),
                    CornerRadius = new CornerRadius(5),
                    VerticalAlignment = VerticalAlignment.Center,
                    Child = new TextBlock
                    {
                        Text = item.Shortcut,
                        FontSize = 10.5,
                        Foreground = Br("InkFaintBrush"),
                    },
                };
                Grid.SetColumn(chip, 1);
                grid.Children.Add(chip);
            }

            var captured = item;
            var button = new Button
            {
                Style = St("CommandPaletteItemButtonStyle"),
                Background = selected ? Br("PrimarySoftBrush") : Br("TransparentBrush"),
                Content = grid,
            };
            button.Click += async (_, _) => await ExecutePaletteItemAsync(captured);
            CommandPaletteResultsPanel.Children.Add(button);
        }
    }

    private async Task ExecutePaletteItemAsync(CommandPaletteItem item)
    {
        CloseCommandPalette();
        try
        {
            if (item.ActionKind == "navigate")
            {
                await SwitchToAsync(item.Target);
                if (!string.IsNullOrWhiteSpace(item.SubTab))
                {
                    SelectSubTab(item.Target, item.SubTab);
                }
                FocusPrimaryForTab(item.Target);
                return;
            }

            switch (item.Target)
            {
                case "models":
                    OnModelsClick(this, new RoutedEventArgs());
                    break;
                case "copilot":
                    OnCopilotToggleClick(this, new RoutedEventArgs());
                    break;
                case "onboarding":
                    await ToggleOnboardingAsync();
                    break;
                case "tour":
                    await ShowConceptWalkthroughDialogAsync();
                    break;
                case "refresh":
                    await RefreshCurrentTabAsync();
                    break;
                case "tools":
                    OnToolsClick(this, new RoutedEventArgs());
                    break;
                case "home":
                    OnBackClick(this, new RoutedEventArgs());
                    break;
            }
        }
        catch (Exception ex)
        {
            SetError("执行快捷命令失败：" + ErrorMessage(ex));
        }
    }
}

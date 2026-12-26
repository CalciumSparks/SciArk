using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;

namespace SciArk.WinUI.Views;

/// <summary>
/// Phase 6 (0.29.0): discoverable first-run guide embedded at the top of the desk tab.
/// Steps come from <see cref="OnboardingRules"/> and completion is derived only from data the
/// page actually loaded; unknown data leaves a step incomplete and says so. Dismissal is stored
/// in a local JSON file (never the core database) and the header button / F1 / Ctrl+Shift+H
/// always reopen it.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private bool _onboardingDismissed;
    private bool _onboardingForceShown;
    private bool _onboardingForceHidden;
    private string _onboardingSignature = string.Empty;
    private int _coachStepIndex = -1;

    private bool _onboardingProfilesKnown;
    private bool _onboardingPapersKnown;
    private bool _onboardingEvidenceKnown;
    private bool _onboardingClaimsKnown;
    private bool _onboardingSuggestionsKnown;
    private bool _onboardingReviewKnown;

    private string? OnboardingDataDirOverride =>
        string.IsNullOrWhiteSpace(_dataDir) ? null : _dataDir;

    private bool IsOnboardingVisible =>
        _onboardingForceShown || (!_onboardingDismissed && !_onboardingForceHidden);

    /// <summary>Loads the persisted dismissed flag once per page visit (after the data dir is known).</summary>
    private void LoadOnboardingState()
    {
        var state = OnboardingState.Load(OnboardingDataDirOverride);
        _onboardingDismissed = state.Dismissed;
        _onboardingForceShown = false;
        _onboardingForceHidden = false;
        _onboardingSignature = string.Empty;
    }

    private OnboardingFacts BuildOnboardingFacts()
    {
        var activeEvidence = _evidence.Count(card => card.Status == "active");
        return new OnboardingFacts
        {
            ProfilesKnown = _onboardingProfilesKnown,
            ProfilesCount = _profiles.Count,
            HasEnabledProfile = _profiles.Any(profile => profile.Enabled),
            PapersKnown = _onboardingPapersKnown,
            PapersTotal = LibraryTotal,
            DraftKnown = _onboardingSuggestionsKnown || _onboardingReviewKnown,
            HasDraft = _doc is not null,
            EvidenceKnown = _onboardingEvidenceKnown,
            EvidenceCount = _evidence.Count,
            ActiveEvidenceCount = activeEvidence,
            ClaimsKnown = _onboardingClaimsKnown,
            ClaimsCount = _claims.Count,
            SuggestionsKnown = _onboardingSuggestionsKnown,
            SuggestionsCount = _suggestions.Count,
            AcceptedSuggestionsCount = _suggestions.Count(suggestion => suggestion.Status == "accepted"),
            ReviewKnown = _onboardingReviewKnown,
            ReviewCompleted = _review is not null,
        };
    }

    /// <summary>Recomputes progress from loaded data and shows/hides the embedded guide card.</summary>
    private void UpdateOnboarding(bool force = false)
    {
        if (OnboardingPanel is null || OnboardingProgressText is null)
        {
            return;
        }

        var facts = BuildOnboardingFacts();
        var progress = OnboardingRules.ComputeProgress(facts);
        var visible = IsOnboardingVisible;
        OnboardingPanel.Visibility = visible ? Visibility.Visible : Visibility.Collapsed;
        UpdateCoachBar(facts, progress);
        if (!visible)
        {
            _onboardingSignature = string.Empty;
            return;
        }

        var signature = BuildOnboardingSignature(facts, progress, visible);
        if (!force && signature == _onboardingSignature)
        {
            return;
        }

        _onboardingSignature = signature;
        RenderOnboarding(facts, progress);
    }

    private static string BuildOnboardingSignature(OnboardingFacts facts, OnboardingProgress progress, bool visible) =>
        string.Join("|",
            visible,
            progress.Completed,
            progress.Total,
            facts.ProfilesKnown, facts.ProfilesCount, facts.HasEnabledProfile,
            facts.PapersKnown, facts.PapersTotal,
            facts.EvidenceKnown, facts.EvidenceCount, facts.ActiveEvidenceCount,
            facts.ClaimsKnown, facts.ClaimsCount,
            facts.SuggestionsKnown, facts.SuggestionsCount, facts.AcceptedSuggestionsCount,
            facts.ReviewKnown, facts.ReviewCompleted);

    private void RenderOnboarding(OnboardingFacts facts, OnboardingProgress progress)
    {
        OnboardingProgressText.Text = $"研究入门 · 已完成 {progress.Completed}/{progress.Total}";
        OnboardingPrivacyText.Text = OnboardingRules.PrivacyLine;
        OnboardingBannerText.Text = progress.AllComplete
            ? "六步已全部完成。你可以继续研究，或随时用「新手引导」回看这些步骤。"
            : progress.NextTarget is null
                ? "还有步骤未完成；点击「继续下一步」前往对应页面。"
                : $"下一步：{OnboardingRules.Steps[progress.NextStepIndex].Number} {progress.NextTitle}";
        OnboardingContinueButton.IsEnabled = progress.NextTarget is not null;
        OnboardingContinueButton.Content = progress.NextTarget is null ? "已完成" : "继续下一步";

        OnboardingStepsPanel.Children.Clear();
        for (var index = 0; index < OnboardingRules.Steps.Count; index++)
        {
            var step = OnboardingRules.Steps[index];
            var done = progress.StepCompletion[index];
            OnboardingStepsPanel.Children.Add(BuildOnboardingStepRow(step, index, done, facts));
        }
    }

    private Border BuildOnboardingStepRow(OnboardingStep step, int index, bool done, OnboardingFacts facts)
    {
        var body = new StackPanel { Spacing = 4 };

        var head = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
        head.Children.Add(new TextBlock
        {
            Text = done ? "✓" : "○",
            FontSize = 15,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            Foreground = done ? Br("MossBrush") : Br("InkFaintBrush"),
            VerticalAlignment = VerticalAlignment.Center,
            Width = 18,
        });
        head.Children.Add(Txt($"{step.Number} {step.Title}", "SectionTitleTextStyle", wrap: false));
        if (done)
        {
            var badge = new Border
            {
                Style = St("ChipBorderStyle"),
                Background = Br("MossSoftBrush"),
                VerticalAlignment = VerticalAlignment.Center,
                Child = new TextBlock
                {
                    Text = "已完成",
                    FontSize = 10.5,
                    FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                    Foreground = Br("MossDeepBrush"),
                },
            };
            head.Children.Add(badge);
        }
        body.Children.Add(head);
        body.Children.Add(Caption(step.Description));
        if (index == 2)
        {
            body.Children.Add(Txt($"收入课题文献库：{facts.PapersTotal} 篇", "FormLabelTextStyle"));
        }

        var note = new TextBlock
        {
            Text = OnboardingCompletionNote(index, done, facts),
            Style = St("CaptionTextStyle"),
            Foreground = done ? Br("MossDeepBrush") : Br("InkFaintBrush"),
            TextWrapping = TextWrapping.Wrap,
        };
        body.Children.Add(note);

        var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        if (!done)
        {
            var action = ActionButton(step.ActionLabel, "SecondaryButtonStyle", async (_, _) => await GoToOnboardingTargetAsync(step.Target));
            action.Tag = step.Target;
            action.IsEnabled = true;
            actions.Children.Add(action);
            if (index == 5)
            {
                var reviewButton = ActionButton("去复核", "GhostButtonStyle", async (_, _) => await GoToOnboardingTargetAsync("review"));
                reviewButton.Tag = "review";
                actions.Children.Add(reviewButton);
            }
        }
        else
        {
            var revisit = ActionButton(step.Target == "models" ? "模型与隐私" : step.ActionLabel, "GhostButtonStyle", async (_, _) => await GoToOnboardingTargetAsync(step.Target));
            revisit.Tag = step.Target;
            actions.Children.Add(revisit);
        }
        body.Children.Add(actions);

        return new Border
        {
            Style = St("SunkCardBorderStyle"),
            Padding = new Thickness(12, 10, 12, 10),
            Background = done ? Br("MossSoftBrush") : Br("SurfaceAltBrush"),
            Child = body,
        };
    }

    private static string OnboardingCompletionNote(int index, bool done, OnboardingFacts facts) => index switch
    {
        0 => done
            ? $"已完成：已保存 {facts.ProfilesCount} 个本机模型配置；密钥只保存在本机凭据存储。"
            : facts.ProfilesKnown
                ? "未完成：还没有模型配置；可登录 TokenDance、配置 BYOK（自填 API Key）或本地 CLI（Claude Code / Codex），或在模型与隐私中安装本地 ONNX 嵌入包。"
                : "尚未读取模型配置，完成状态未知。",
        1 => done
            ? $"已完成：课题文献库已有 {facts.PapersTotal} 篇文献。"
            : facts.PapersKnown
                ? (facts.PapersTotal == 0 ? "未完成：课题文献库为空，去发现页检索或导入参考文献。" : $"进行中：已收入 {facts.PapersTotal} 篇文献。")
                : "尚未读取文献库，完成状态未知。",
        2 => done
            ? $"已完成 · 收入课题文献库：{facts.PapersTotal} 篇"
            : $"未完成 · 收入课题文献库：{facts.PapersTotal} 篇",
        3 => done
            ? $"已完成：证据卡 {facts.EvidenceCount} 条（有效 {facts.ActiveEvidenceCount} 条）。"
            : facts.EvidenceKnown
                ? "未完成：还没有证据卡；在研读页检索原文并「摘为证据」。"
                : "尚未读取证据卡，完成状态未知。",
        4 => done
            ? $"已完成：断言连接 {facts.ClaimsCount} 条 · 建议 {facts.SuggestionsCount} 条。"
            : !facts.ClaimsKnown && !facts.SuggestionsKnown
                ? "尚未读取断言与建议，完成状态未知。"
                : "未完成：还没有断言连接或 AI 建议；在综合页确认断言或让 Copilot 生成建议。",
        5 => done
            ? (facts.ReviewCompleted
                ? "已完成：已在复核页运行本地确定性检查。"
                : $"已完成：已采纳建议 {facts.AcceptedSuggestionsCount} 条。")
            : !facts.ReviewKnown && !facts.SuggestionsKnown
                ? "尚未运行复核或读取建议，完成状态未知。"
                : $"未完成：采纳建议并运行复核（已采纳 {facts.AcceptedSuggestionsCount} 条）。可分别进入「成稿」或「复核」。",
        _ => string.Empty,
    };

    private async Task GoToOnboardingTargetAsync(string? target)
    {
        if (string.IsNullOrWhiteSpace(target))
        {
            return;
        }

        try
        {
            if (target == "models")
            {
                OnModelsClick(this, new RoutedEventArgs());
                return;
            }
            await SwitchToAsync(target);
        }
        catch (Exception ex)
        {
            SetError(ErrorMessage(ex));
        }
    }

    private async void OnOnboardingContinueClick(object sender, RoutedEventArgs e)
    {
        var progress = OnboardingRules.ComputeProgress(BuildOnboardingFacts());
        if (progress.NextTarget is not null)
        {
            await GoToOnboardingTargetAsync(progress.NextTarget);
        }
    }

    private async void OnOnboardingRefreshClick(object sender, RoutedEventArgs e)
    {
        await RefreshOnboardingStateAsync();
    }

    /// <summary>Reloads the loaded datasets that feed onboarding completion, then re-renders.</summary>
    private async Task RefreshOnboardingStateAsync()
    {
        OnboardingRefreshButton.IsEnabled = false;
        try
        {
            await LoadProfilesAsync();
            await LoadPapersAsync();
            await LoadEvidenceAsync();
            await LoadClaimsAsync();
            if (_doc is not null)
            {
                await LoadSuggestionsAsync();
            }
            _onboardingSignature = string.Empty;
            UpdateOnboarding(force: true);
        }
        catch (Exception ex)
        {
            SetError("刷新引导进度失败：" + ErrorMessage(ex));
        }
        finally
        {
            OnboardingRefreshButton.IsEnabled = true;
        }
    }

    private void OnOnboardingDismissClick(object sender, RoutedEventArgs e)
    {
        var saved = OnboardingState.TrySetDismissed(true, OnboardingDataDirOverride, out var state, out var error);
        _onboardingDismissed = true;
        _onboardingForceShown = false;
        _onboardingForceHidden = false;
        _onboardingSignature = string.Empty;
        UpdateOnboarding(force: true);
        if (!saved)
        {
            SetError("已跳过引导，但未能保存到本机：" + (error ?? "未知错误") + "；下次启动可能再次显示。");
            return;
        }
        DeskSaveStatusText.Text = "已跳过新手引导 · " + DateTime.Now.ToString("HH:mm:ss", CultureInfo.InvariantCulture);
    }

    private async void OnOnboardingToggleClick(object sender, RoutedEventArgs e)
    {
        await ToggleOnboardingAsync();
    }

    private async Task ToggleOnboardingAsync()
    {
        var visible = IsOnboardingVisible;
        if (visible)
        {
            // Header button always closes the guide for this session (dismissal persists only via 跳过引导).
            _onboardingForceShown = false;
            _onboardingForceHidden = true;
        }
        else
        {
            _onboardingForceShown = true;
            _onboardingForceHidden = false;
        }

        if (_activeTab != "desk")
        {
            await SwitchToAsync("desk");
        }
        _onboardingSignature = string.Empty;
        UpdateOnboarding(force: true);
        if (IsOnboardingVisible)
        {
            ContentScroll.ChangeView(null, 0, null, true);
        }
    }

    // -------------------------------------------------------------------------------------
    // Meridian 2.0: cross-station interactive coach bar & 4-slide concept walkthrough
    // -------------------------------------------------------------------------------------

    private void UpdateCoachBar(OnboardingFacts? facts = null, OnboardingProgress? progress = null)
    {
        if (OnboardingCoachBar is null || CoachDotsPanel is null || CoachTitleText is null || CoachTipText is null)
        {
            return;
        }

        facts ??= BuildOnboardingFacts();
        progress ??= OnboardingRules.ComputeProgress(facts);

        // Hide the coach bar when user dismissed the guide or when everything is already complete
        // (unless explicitly forced open by F1 / header button).
        var show = _onboardingForceShown || (!_onboardingDismissed && !_onboardingForceHidden && !progress.AllComplete);
        OnboardingCoachBar.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        if (!show)
        {
            return;
        }

        var steps = OnboardingRules.Steps;
        if (_coachStepIndex < 0 || _coachStepIndex >= steps.Count)
        {
            _coachStepIndex = Math.Clamp(progress.NextStepIndex, 0, steps.Count - 1);
        }

        var step = steps[_coachStepIndex];
        var done = progress.StepCompletion[_coachStepIndex];
        var onTarget = string.Equals(_activeTab, step.Target, StringComparison.Ordinal);

        CoachTitleText.Text = $"{step.Number} {step.Title} · {step.ConceptTitle}";
        CoachStatusChipText.Text = done ? "已完成" : $"{progress.Completed}/{progress.Total}";
        CoachStatusChip.Background = done ? Br("MossSoftBrush") : Br("SurfaceRaisedBrush");
        CoachStatusChipText.Foreground = done ? Br("MossDeepBrush") : Br("PrimaryDeepBrush");
        CoachTipText.Text = onTarget && !string.IsNullOrWhiteSpace(step.CoachTip)
            ? "本页提示：" + step.CoachTip
            : step.ConceptSummary;

        CoachPrevButton.IsEnabled = _coachStepIndex > 0;
        CoachNextButton.IsEnabled = _coachStepIndex < steps.Count - 1;
        CoachGoButton.Content = onTarget ? "本页已就绪" : step.ActionLabel;
        CoachGoButton.IsEnabled = !onTarget || step.Target == "models";

        CoachDotsPanel.Children.Clear();
        for (var i = 0; i < steps.Count; i++)
        {
            var captured = i;
            var isCurrent = i == _coachStepIndex;
            var isDone = progress.StepCompletion[i];
            var dot = new Button
            {
                Content = isDone ? "✓" : steps[i].Number,
                Padding = new Thickness(7, 2, 7, 2),
                MinHeight = 22,
                CornerRadius = new CornerRadius(999),
                FontSize = 10.5,
                FontWeight = isCurrent ? Microsoft.UI.Text.FontWeights.SemiBold : Microsoft.UI.Text.FontWeights.Normal,
                Background = isCurrent
                    ? Br("PrimaryBrush")
                    : isDone
                        ? Br("MossSoftBrush")
                        : Br("SurfaceRaisedBrush"),
                Foreground = isCurrent
                    ? Br("SurfaceRaisedBrush")
                    : isDone
                        ? Br("MossDeepBrush")
                        : Br("InkFaintBrush"),
                BorderBrush = isCurrent ? Br("PrimaryDeepBrush") : Br("LineSoftBrush"),
                BorderThickness = new Thickness(1),
            };
            ToolTipService.SetToolTip(dot, $"{steps[i].Number} {steps[i].Title}");
            dot.Click += (_, _) =>
            {
                _coachStepIndex = captured;
                UpdateCoachBar();
            };
            CoachDotsPanel.Children.Add(dot);
        }
    }

    private void OnCoachPrevClick(object sender, RoutedEventArgs e)
    {
        if (_coachStepIndex > 0)
        {
            _coachStepIndex--;
            UpdateCoachBar();
        }
    }

    private void OnCoachNextClick(object sender, RoutedEventArgs e)
    {
        if (_coachStepIndex < OnboardingRules.Steps.Count - 1)
        {
            _coachStepIndex++;
            UpdateCoachBar();
        }
    }

    private async void OnCoachGoClick(object sender, RoutedEventArgs e)
    {
        if (_coachStepIndex < 0 || _coachStepIndex >= OnboardingRules.Steps.Count)
        {
            return;
        }
        var step = OnboardingRules.Steps[_coachStepIndex];
        await GoToOnboardingTargetAsync(step.Target);
        if (step.Target != "models" && !string.IsNullOrWhiteSpace(step.SubTabHint))
        {
            SelectSubTab(step.Target, step.SubTabHint);
        }
        UpdateCoachBar();
    }

    private void OnCoachHideClick(object sender, RoutedEventArgs e)
    {
        _onboardingForceShown = false;
        _onboardingForceHidden = true;
        UpdateOnboarding(force: true);
    }

    private async void OnConceptTourClick(object sender, RoutedEventArgs e)
    {
        await ShowConceptWalkthroughDialogAsync();
    }

    private async Task ShowConceptWalkthroughDialogAsync()
    {
        var slides = OnboardingRules.ConceptSlides;
        if (slides.Count == 0)
        {
            return;
        }

        var index = 0;
        string? pendingTarget = null;
        string? pendingSubTab = null;

        var container = new StackPanel { Spacing = 12, MinWidth = 480 };
        var dotsPanel = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
        var eyebrow = new TextBlock { Style = St("EyebrowTextStyle") };
        var title = new TextBlock
        {
            FontSize = 18,
            FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
            Foreground = Br("InkBrush"),
            TextWrapping = TextWrapping.Wrap,
        };
        var summary = new TextBlock { Style = St("BodyTextStyle"), TextWrapping = TextWrapping.Wrap };
        var bullets = new StackPanel { Spacing = 7 };
        var navRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 4, 0, 0) };
        var prevBtn = new Button { Content = "← 上一页", Style = St("SecondaryButtonStyle") };
        var nextBtn = new Button { Content = "下一页 →", Style = St("PrimaryButtonStyle") };
        var jumpBtn = new Button { Content = "前往体验", Style = St("GhostButtonStyle") };
        var counter = new TextBlock { Style = St("CaptionTextStyle"), VerticalAlignment = VerticalAlignment.Center };

        navRow.Children.Add(prevBtn);
        navRow.Children.Add(nextBtn);
        navRow.Children.Add(jumpBtn);
        navRow.Children.Add(counter);

        container.Children.Add(dotsPanel);
        container.Children.Add(eyebrow);
        container.Children.Add(title);
        container.Children.Add(summary);
        container.Children.Add(new Border
        {
            Background = Br("SurfaceAltBrush"),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(14, 12, 14, 12),
            Child = bullets,
        });
        container.Children.Add(navRow);

        ContentDialog? dialog = null;

        void Render()
        {
            var slide = slides[index];
            eyebrow.Text = $"{slide.Number} · {slide.Badge}";
            title.Text = slide.Title;
            summary.Text = slide.Summary;
            counter.Text = $"{index + 1} / {slides.Count}";
            prevBtn.IsEnabled = index > 0;
            nextBtn.IsEnabled = index < slides.Count - 1;
            nextBtn.Content = index < slides.Count - 1 ? "下一页 →" : "已到最后";
            jumpBtn.Content = slide.ActionLabel;
            jumpBtn.Visibility = string.IsNullOrWhiteSpace(slide.Target) ? Visibility.Collapsed : Visibility.Visible;

            dotsPanel.Children.Clear();
            for (var i = 0; i < slides.Count; i++)
            {
                var captured = i;
                var active = i == index;
                var dot = new Button
                {
                    Content = $"{slides[i].Number} {slides[i].Badge}",
                    Padding = new Thickness(10, 4, 10, 4),
                    CornerRadius = new CornerRadius(999),
                    FontSize = 11,
                    Background = active ? Br("PrimarySoftBrush") : Br("SurfaceAltBrush"),
                    Foreground = active ? Br("PrimaryDeepBrush") : Br("MutedBrush"),
                    BorderBrush = active ? Br("PrimarySoftStrongBrush") : Br("LineSoftBrush"),
                    BorderThickness = new Thickness(1),
                };
                dot.Click += (_, _) => { index = captured; Render(); };
                dotsPanel.Children.Add(dot);
            }

            bullets.Children.Clear();
            foreach (var line in slide.Highlights)
            {
                var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                row.Children.Add(new TextBlock
                {
                    Text = "•",
                    Foreground = Br("PrimaryBrush"),
                    FontWeight = Microsoft.UI.Text.FontWeights.Bold,
                });
                row.Children.Add(new TextBlock
                {
                    Text = line,
                    Style = St("BodyTextStyle"),
                    TextWrapping = TextWrapping.Wrap,
                    MaxWidth = 440,
                });
                bullets.Children.Add(row);
            }
        }

        prevBtn.Click += (_, _) => { if (index > 0) { index--; Render(); } };
        nextBtn.Click += (_, _) => { if (index < slides.Count - 1) { index++; Render(); } };
        jumpBtn.Click += (_, _) =>
        {
            pendingTarget = slides[index].Target;
            pendingSubTab = slides[index].SubTab;
            dialog?.Hide();
        };
        Render();

        dialog = new ContentDialog
        {
            Title = "SciArk · 4 页概念速览",
            Content = container,
            CloseButtonText = "关闭",
            XamlRoot = XamlRoot,
        };
        await dialog.ShowAsync();

        if (!string.IsNullOrWhiteSpace(pendingTarget))
        {
            await GoToOnboardingTargetAsync(pendingTarget);
            if (pendingTarget != "models" && !string.IsNullOrWhiteSpace(pendingSubTab))
            {
                SelectSubTab(pendingTarget, pendingSubTab);
            }
        }
    }
}

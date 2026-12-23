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
}

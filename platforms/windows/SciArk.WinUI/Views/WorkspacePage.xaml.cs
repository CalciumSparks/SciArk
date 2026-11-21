using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Workspace shell: a 248px module sidebar (00–09, matching the Electron reference) and a content
/// area. Module 00 shows the project archive read from NativeCore; the rest are explicit
/// placeholders until their milestone lands.
/// </summary>
public sealed partial class WorkspacePage : Page
{
    private readonly Dictionary<string, NavEntry> _nav = new();
    private WorkspaceNavigationArgs? _args;
    private WorkspaceModule? _active;

    public WorkspacePage()
    {
        InitializeComponent();
    }

    protected override async void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);

        _args = e.Parameter as WorkspaceNavigationArgs;
        if (_args is null)
        {
            Frame.Navigate(typeof(LaunchPage));
            return;
        }

        BuildSidebar();
        ApplyProject(_args);
        SelectModule(WorkspaceModules.All[0]);
        await LoadCoreDetailsAsync();
    }

    // ---------------------------------------------------------------------------------------
    // Sidebar
    // ---------------------------------------------------------------------------------------

    private void BuildSidebar()
    {
        NavPanel.Children.Clear();
        _nav.Clear();

        AddSectionLabel("研究航程 / VOYAGE");
        foreach (var module in WorkspaceModules.All.Take(7))
        {
            AddNavButton(module);
        }

        AddSectionLabel("知识协作 / INTELLIGENCE");
        foreach (var module in WorkspaceModules.All.Skip(7))
        {
            AddNavButton(module);
        }
    }

    private void AddSectionLabel(string text)
    {
        NavPanel.Children.Add(new TextBlock
        {
            Text = text,
            Style = (Style)Application.Current.Resources["EyebrowTextStyle"],
            FontSize = 10,
            Margin = new Thickness(8, 14, 6, 5)
        });
    }

    private void AddNavButton(WorkspaceModule module)
    {
        var number = new TextBlock
        {
            Text = module.Number,
            FontFamily = (FontFamily)Application.Current.Resources["MonoFontFamily"],
            FontSize = 10.5,
            Foreground = ResourceBrush("MutedBrush"),
            VerticalAlignment = VerticalAlignment.Center
        };

        var name = new TextBlock
        {
            Text = module.Name,
            FontSize = 13,
            Foreground = ResourceBrush("InkSoftBrush"),
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis
        };

        var layout = new Grid();
        layout.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(26) });
        layout.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        Grid.SetColumn(name, 1);
        layout.Children.Add(number);
        layout.Children.Add(name);

        var button = new Button
        {
            Content = layout,
            Tag = module,
            Style = (Style)Application.Current.Resources["NavButtonStyle"],
            Margin = new Thickness(0, 1, 0, 1),
            HorizontalAlignment = HorizontalAlignment.Stretch
        };
        button.Click += OnNavClick;

        NavPanel.Children.Add(button);
        _nav[module.Number] = new NavEntry(module, button, name, number);
    }

    private void OnNavClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: WorkspaceModule module })
        {
            SelectModule(module);
        }
    }

    private void SelectModule(WorkspaceModule module)
    {
        _active = module;

        foreach (var entry in _nav.Values)
        {
            var selected = entry.Module.Number == module.Number;
            entry.Button.Background = ResourceBrush(selected ? "PineSoftBrush" : "TransparentBrush");
            entry.NameText.Foreground = ResourceBrush(selected ? "PineDeepBrush" : "InkSoftBrush");
            entry.NameText.FontWeight = selected ? FontWeights.SemiBold : FontWeights.Normal;
            entry.NumberText.Foreground = ResourceBrush(selected ? "PineBrush" : "MutedBrush");
        }

        var isWorkbench = module.Number == "00";
        WorkbenchPanel.Visibility = isWorkbench ? Visibility.Visible : Visibility.Collapsed;
        PlaceholderPanel.Visibility = isWorkbench ? Visibility.Collapsed : Visibility.Visible;

        HeaderModuleText.Text = isWorkbench ? "研究工作台" : module.Name;
        HeaderMetaText.Text = _args is null
            ? module.English
            : $"{module.English} · {_args.Project.Title}";

        if (!isWorkbench)
        {
            PlaceholderEyebrow.Text = $"MODULE {module.Number} / {module.English.ToUpperInvariant()}";
            PlaceholderNumberText.Text = module.Number;
            PlaceholderTitleText.Text = module.Name;
            PlaceholderDescriptionText.Text = module.Description;
            PlaceholderMilestoneText.Text = module.IsAvailable ? "已接通" : $"{module.Milestone} 计划";
            PlaceholderMilestoneChip.Visibility = module.IsAvailable ? Visibility.Collapsed : Visibility.Visible;
        }

        ContentScroll.ChangeView(null, 0, null, true);
    }

    // ---------------------------------------------------------------------------------------
    // Project data
    // ---------------------------------------------------------------------------------------

    private void ApplyProject(WorkspaceNavigationArgs args)
    {
        var project = args.Project;
        var title = string.IsNullOrWhiteSpace(project.Title) ? "未命名课题" : project.Title;

        SidebarProjectTitle.Text = title;
        SidebarFieldText.Text = string.IsNullOrWhiteSpace(project.Field) ? "未填写研究领域" : project.Field;
        SidebarStageText.Text = UiText.StageLabel(project.Stage);
        SidebarCoreText.Text = "core …";
        HeaderStageText.Text = UiText.StageLabel(project.Stage);
        HeaderCoreText.Text = "NativeCore 读取中";

        ArchiveQuestionText.Text = string.IsNullOrWhiteSpace(project.Question)
            ? "还没有写下研究问题。"
            : project.Question;
        ArchiveFieldText.Text = string.IsNullOrWhiteSpace(project.Field) ? "—" : project.Field;
        ArchiveTypeText.Text = UiText.ResearchTypeLabel(project.ResearchType);
        ArchiveStageText.Text = UiText.StageLabel(project.Stage);
        ArchiveTimeText.Text = DescribeUpdated(project.UpdatedAt);
        ArchiveUpdatedText.Text = $"更新于 {UiText.UpdatedLabel(project.UpdatedAt)}";

        var filePath = !string.IsNullOrWhiteSpace(args.DescriptorPath)
            ? args.DescriptorPath
            : project.FilePath;
        ArchiveFileText.Text = string.IsNullOrWhiteSpace(filePath) ? "未关联 .sciarkproj 文件" : filePath;
        ArchiveIdText.Text = project.Id;

        CoreVersionText.Text = "—";
        ContractVersionText.Text = "—";
        DataDirText.Text = "—";
        LibraryPathText.Text = "—";
    }

    private async Task LoadCoreDetailsAsync()
    {
        try
        {
            var snapshot = await Task.Run(() =>
            {
                var status = App.Core.Probe();
                BootstrapResult? bootstrap = null;
                if (status.IsReady)
                {
                    bootstrap = App.Core.Bootstrap();
                }

                return (Status: status, Bootstrap: bootstrap);
            });

            var status = snapshot.Status;
            if (status.IsReady)
            {
                var version = status.Version?.Version ?? "?";
                var contract = status.Version?.Contract.ToString() ?? "?";
                SidebarCoreText.Text = $"core {version}";
                HeaderCoreText.Text = $"NativeCore {version}";
                CoreVersionText.Text = $"{version}（sciark_core）";
                ContractVersionText.Text = $"v{contract}";
                LibraryPathText.Text = status.LibraryPath ?? "由系统解析";
                CoreStatusNoteText.Visibility = Visibility.Collapsed;
            }
            else
            {
                SidebarCoreText.Text = status.ShortLabel;
                HeaderCoreText.Text = status.ShortLabel;
                CoreVersionText.Text = "—";
                ContractVersionText.Text = "—";
                LibraryPathText.Text = status.LibraryPath ?? "未加载";
                CoreStatusNoteText.Text = $"NativeCore 当前不可用：{status.Message}";
                CoreStatusNoteText.Visibility = Visibility.Visible;
            }

            if (snapshot.Bootstrap is not null)
            {
                var dataDir = snapshot.Bootstrap.DataDir;
                DataDirText.Text = string.IsNullOrWhiteSpace(dataDir) ? "—" : dataDir;
                SidebarDataDirText.Text = dataDir;
            }
        }
        catch (Exception ex)
        {
            SidebarCoreText.Text = "core 异常";
            HeaderCoreText.Text = "NativeCore 异常";
            CoreStatusNoteText.Text = $"无法读取核心状态：{ex.Message}";
            CoreStatusNoteText.Visibility = Visibility.Visible;
        }
    }

    // ---------------------------------------------------------------------------------------
    // Helpers
    // ---------------------------------------------------------------------------------------

    private void OnBackClick(object sender, RoutedEventArgs e)
    {
        if (Frame.CanGoBack)
        {
            Frame.GoBack();
        }
        else
        {
            Frame.Navigate(typeof(LaunchPage));
        }
    }

    private static string DescribeUpdated(string updatedAt)
    {
        if (!DateTimeOffset.TryParse(updatedAt, out var parsed))
        {
            return string.IsNullOrWhiteSpace(updatedAt) ? "—" : updatedAt;
        }

        return $"{UiText.UpdatedLabel(updatedAt)} · {parsed.ToLocalTime():yyyy-MM-dd HH:mm}";
    }

    private static Brush ResourceBrush(string key) => (Brush)Application.Current.Resources[key];

    private sealed record NavEntry(
        WorkspaceModule Module,
        Button Button,
        TextBlock NameText,
        TextBlock NumberText);
}

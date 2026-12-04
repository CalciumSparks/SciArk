using System.Collections.ObjectModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 11 「连接器与轨迹 Trace」: a read-only window on the core's connector registry and the
/// project audit timeline. It never calls a third-party service and writes nothing.
/// </summary>
public sealed partial class TraceView : UserControl
{
    private readonly ObservableCollection<ConnectorItem> _connectors = [];
    private readonly ObservableCollection<TimelineRowItem> _timeline = [];

    private ProjectSummary? _project;
    private bool _busy;

    public TraceView()
    {
        InitializeComponent();
        ConnectorList.ItemsSource = _connectors;
        TimelineList.ItemsSource = _timeline;
    }

    /// <summary>Loads the registry and the project timeline.</summary>
    public async Task OpenProjectAsync(ProjectSummary project)
    {
        ArgumentNullException.ThrowIfNull(project);
        _project = project;
        await RefreshAsync();
    }

    /// <summary>Surfaces a load failure in the header (used by the workspace shell).</summary>
    public void ShowPanelError(string message) => TraceStatusText.Text = message;

    private async void OnRefreshClick(object sender, RoutedEventArgs e) => await RefreshAsync();

    private async Task RefreshAsync()
    {
        if (_project is null || _busy)
        {
            return;
        }

        _busy = true;
        RefreshButton.IsEnabled = false;
        TraceStatusText.Text = "正在读取连接器注册表与轨迹…";
        try
        {
            var projectId = _project.Id;
            var registry = await Task.Run(() => App.Core.ConnectorRegistry());
            var entries = await Task.Run(() => App.Core.TraceTimeline(projectId, 50));

            _connectors.Clear();
            foreach (var spec in registry.Connectors)
            {
                _connectors.Add(new ConnectorItem(spec));
            }

            _timeline.Clear();
            foreach (var entry in entries)
            {
                _timeline.Add(new TimelineRowItem(entry));
            }

            RegistryMetaText.Text = $"{registry.Schema} · {_connectors.Count} 个连接器";
            TimelineMetaText.Text = _timeline.Count == 0
                ? "还没有记录。"
                : $"最近 {_timeline.Count} 条，最新在上。";
            TimelineEmptyText.Visibility = _timeline.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            TraceStatusText.Text = $"已读取 {_connectors.Count} 个连接器；本课题 {_timeline.Count} 条记录。";
        }
        catch (Exception ex)
        {
            TraceStatusText.Text = $"读取失败：{ex.Message}";
        }
        finally
        {
            _busy = false;
            RefreshButton.IsEnabled = true;
        }
    }
}

using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;
using SciArk.WinUI.Models;

namespace SciArk.WinUI.Views;

/// <summary>
/// Module 10 「计算任务」: runtime status, the new-job form and the per-project job history with a
/// 2 s live log tail. Every process/core operation lives in <see cref="ComputeJobRunner"/>; this
/// control only renders state and forwards user intent.
/// </summary>
public sealed partial class ComputeJobsView : UserControl
{
    private const int JobsQueryLimit = 100;
    private const int MaxScriptItems = 200;
    private const string OlderCoreHint = "当前内核版本较旧，未实现 jobs.*（需要 0.13.0+）。";

    private static readonly string[] ScriptExtensions =
        [".py", ".pyw", ".r", ".ps1", ".bat", ".cmd", ".sh"];

    private readonly ObservableCollection<ComputeJobItem> _jobs = [];
    private readonly ObservableCollection<ComputeScriptItem> _scripts = [];
    private readonly Dictionary<string, ComputeJobItem> _jobIndex = new(StringComparer.Ordinal);
    private readonly DispatcherTimer _pollTimer = new() { Interval = TimeSpan.FromSeconds(2) };

    private ComputeJobRunner? _runner;
    private ProjectSummary? _project;
    private string? _dataDir;
    private string _projectDirectory = string.Empty;
    private JobRuntimesSettings _settings = new();
    private ComputeJobItem? _selectedItem;
    private bool _initialized;
    private bool _refreshing;
    private bool _busy;
    private bool _suppressSelection;

    public ComputeJobsView()
    {
        InitializeComponent();
        JobsList.ItemsSource = _jobs;
        ScriptList.ItemsSource = _scripts;
        _pollTimer.Tick += OnPollTick;
    }

    /// <summary>
    /// Opens (or refreshes) the compute panel for a project. Called when the module is selected and
    /// again once the workspace knows the real data directory, so the project folder resolves the
    /// same way the core does.
    /// </summary>
    public async Task OpenProjectAsync(ProjectSummary project, string? dataDir)
    {
        ArgumentNullException.ThrowIfNull(project);

        var resolvedDataDir = string.IsNullOrWhiteSpace(dataDir)
            ? DataDirectoryPreference.DescribeCurrentTarget().DataDir
            : dataDir;
        var sameProject = _project?.Id == project.Id
                          && string.Equals(_dataDir, resolvedDataDir, StringComparison.OrdinalIgnoreCase)
                          && _initialized;

        _project = project;
        _dataDir = resolvedDataDir;
        _projectDirectory = JobPaths.ResolveProjectDirectory(project, resolvedDataDir);

        if (sameProject)
        {
            await RefreshJobsAsync();
            return;
        }

        _initialized = true;
        _suppressSelection = true;
        _selectedItem = null;
        _jobIndex.Clear();
        _jobs.Clear();
        _scripts.Clear();
        JobsList.SelectedItem = null;
        _suppressSelection = false;
        ResetDetail();
        ShowFormStatus(string.Empty, false);
        ShowJobsEmptyState(true);

        EnsureRunner();
        await LoadRuntimesAsync();
        LoadScripts();
        await ReconcileAndRefreshAsync();
        _pollTimer.Start();
    }

    /// <summary>Surfaces a load failure at the top of the panel (used by the workspace shell).</summary>
    public void ShowPanelError(string message) => ShowFormStatus(message, true);

    // -------------------------------------------------------------------------------------
    // Runtime detection
    // -------------------------------------------------------------------------------------

    private void EnsureRunner()
    {
        if (_runner is not null)
        {
            return;
        }

        _runner = new ComputeJobRunner(App.Core);
        _runner.JobUpdated += OnRunnerJobUpdated;
    }

    private void OnRunnerJobUpdated(object? sender, ComputeJob job)
    {
        // The event fires on a worker thread; marshal back to the UI collection.
        DispatcherQueue.TryEnqueue(() => ApplyJobUpdate(job));
    }

    private async Task LoadRuntimesAsync()
    {
        _settings = JobRuntimeSettingsStore.Load();
        PythonPathBox.Text = _settings.PythonPath ?? string.Empty;
        RPathBox.Text = _settings.RPath ?? string.Empty;

        var pythonManual = _settings.PythonPath;
        var rManual = _settings.RPath;
        var (python, r) = await Task.Run(() => (
            JobRuntimeDetector.DetectPython(pythonManual),
            JobRuntimeDetector.DetectR(rManual)));

        PythonRuntimeText.Text = DescribeRuntime(python, "Python");
        PythonRuntimeText.Foreground = ComputeLabels.ResolveBrush(python.Available ? "PineDeepBrush" : "RedBrush");
        RRuntimeText.Text = DescribeRuntime(r, "R");
        RRuntimeText.Foreground = ComputeLabels.ResolveBrush(r.Available ? "PineDeepBrush" : "MutedBrush");
    }

    private static string DescribeRuntime(JobRuntimeInfo runtime, string label)
    {
        if (!runtime.Available)
        {
            return string.IsNullOrWhiteSpace(runtime.Hint)
                ? $"未检测到 {label}。"
                : runtime.Hint;
        }

        var name = string.IsNullOrWhiteSpace(runtime.DisplayName) ? label : runtime.DisplayName;
        var version = string.IsNullOrWhiteSpace(runtime.Version) ? "版本未知" : runtime.Version;
        return $"{name} 已就绪 · {version} · {runtime.ExecutablePath}";
    }

    private void ShowRuntimeHint(string message, bool error)
    {
        RuntimeHintText.Text = message;
        RuntimeHintText.Foreground = ComputeLabels.ResolveBrush(error ? "RedBrush" : "PineDeepBrush");
        RuntimeHintText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
    }

    private async void OnRefreshRuntimeClick(object sender, RoutedEventArgs e)
    {
        try
        {
            await LoadRuntimesAsync();
        }
        catch (Exception ex)
        {
            ShowRuntimeHint($"检测运行时失败：{ex.Message}", true);
        }
    }

    private async void OnSaveRuntimePathClick(object sender, RoutedEventArgs e)
    {
        _settings.PythonPath = NullIfBlank(PythonPathBox.Text);
        _settings.RPath = NullIfBlank(RPathBox.Text);
        if (!JobRuntimeSettingsStore.TrySave(_settings, out var error))
        {
            ShowRuntimeHint(error ?? "无法保存运行时路径。", true);
            return;
        }

        ShowRuntimeHint("已保存，正在重新检测…", false);
        try
        {
            await LoadRuntimesAsync();
        }
        catch (Exception ex)
        {
            ShowRuntimeHint($"检测运行时失败：{ex.Message}", true);
        }
    }

    // -------------------------------------------------------------------------------------
    // Script picker
    // -------------------------------------------------------------------------------------

    private void LoadScripts()
    {
        _scripts.Clear();
        foreach (var relative in EnumerateProjectScripts(_projectDirectory))
        {
            _scripts.Add(new ComputeScriptItem(relative));
            if (_scripts.Count >= MaxScriptItems)
            {
                break;
            }
        }

        var hasScripts = _scripts.Count > 0;
        ScriptList.Visibility = hasScripts ? Visibility.Visible : Visibility.Collapsed;
        NoScriptsText.Visibility = hasScripts ? Visibility.Collapsed : Visibility.Visible;
        if (!hasScripts)
        {
            NoScriptsText.Text = !Directory.Exists(_projectDirectory)
                ? "项目文件夹还没有创建。先保存一次课题，再把脚本放进项目文件夹。"
                : "项目文件夹里还没找到脚本。可以先把 .py / .R / .ps1 脚本放进项目文件夹，再点「刷新脚本」。";
        }

        if (hasScripts && string.IsNullOrWhiteSpace(ScriptPathBox.Text))
        {
            ScriptList.SelectedIndex = 0;
            ScriptPathBox.Text = _scripts[0].RelativePath;
        }

        UpdateKindLabel(ScriptPathBox.Text);
    }

    private static IEnumerable<string> EnumerateProjectScripts(string projectDirectory)
    {
        var found = new List<string>();
        if (string.IsNullOrWhiteSpace(projectDirectory) || !Directory.Exists(projectDirectory))
        {
            return found;
        }

        var jobsDirectory = Path.Combine(projectDirectory, JobPaths.JobsFolderName);
        try
        {
            foreach (var path in Directory.EnumerateFiles(projectDirectory, "*", SearchOption.AllDirectories))
            {
                if (JobPaths.IsInside(jobsDirectory, path))
                {
                    continue;
                }

                var extension = Path.GetExtension(path).ToLowerInvariant();
                if (!ScriptExtensions.Contains(extension))
                {
                    continue;
                }

                found.Add(JobPaths.ToProjectRelative(projectDirectory, path));
                if (found.Count >= MaxScriptItems)
                {
                    break;
                }
            }
        }
        catch (Exception)
        {
            // A hidden or protected subfolder can deny enumeration; show whatever was found.
        }

        found.Sort(StringComparer.OrdinalIgnoreCase);
        return found;
    }

    private void OnRefreshScriptsClick(object sender, RoutedEventArgs e) => LoadScripts();

    private void OnScriptSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (ScriptList.SelectedItem is ComputeScriptItem item)
        {
            ScriptPathBox.Text = item.RelativePath;
        }
    }

    private void OnScriptPathChanged(object sender, TextChangedEventArgs e) => UpdateKindLabel(ScriptPathBox.Text);

    private void UpdateKindLabel(string? scriptPath)
    {
        var kind = JobKinds.FromScriptPath(scriptPath);
        KindText.Text = JobKinds.Label(kind);
        StartJobButton.IsEnabled = !_busy;
    }

    // -------------------------------------------------------------------------------------
    // Start / cancel
    // -------------------------------------------------------------------------------------

    private async void OnStartJobClick(object sender, RoutedEventArgs e)
    {
        if (_project is null)
        {
            ShowFormStatus("还没有打开项目。", true);
            return;
        }

        if (_busy)
        {
            return;
        }

        var scriptPath = ScriptPathBox.Text.Trim();
        if (scriptPath.Length == 0)
        {
            ShowFormStatus("请选择项目脚本，或填写脚本的相对路径。", true);
            return;
        }

        if (!int.TryParse(TimeoutBox.Text.Trim(), out var timeoutSeconds))
        {
            ShowFormStatus("超时时间需要是整数秒（1–86400）。", true);
            return;
        }

        var args = SplitArguments(ArgsBox.Text);
        if (args.Count > JobLimits.MaxArgs)
        {
            ShowFormStatus($"参数最多 {JobLimits.MaxArgs} 个。", true);
            return;
        }

        var title = JobTitleBox.Text.Trim();
        if (title.Length == 0)
        {
            title = Path.GetFileNameWithoutExtension(scriptPath);
        }

        var request = new CreateJobRequest
        {
            Kind = JobKinds.FromScriptPath(scriptPath),
            Title = title,
            ScriptPath = scriptPath.Replace('\\', '/'),
            Args = args,
            TimeoutSeconds = timeoutSeconds,
        };

        if (!ComputeJobRunner.TryCreatePlan(_project, _dataDir ?? string.Empty, request, _settings, out var plan, out var error))
        {
            ShowFormStatus(error ?? "任务参数不合法。", true);
            return;
        }

        _busy = true;
        StartJobButton.IsEnabled = false;
        ShowFormStatus("任务已提交，正在执行…", false);
        try
        {
            var job = await _runner!.RunAsync(plan);
            ApplyJobUpdate(job);
            if (_jobIndex.TryGetValue(job.Id, out var started))
            {
                JobsList.SelectedItem = started;
            }

            ShowFormStatus(
                $"任务已结束：{JobStatuses.Label(job.Status)}。",
                job.Status is JobStatuses.Failed or JobStatuses.Interrupted);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowFormStatus(OlderCoreHint, true);
        }
        catch (NativeCoreException ex)
        {
            ShowFormStatus($"任务执行失败：{ex.Message}", true);
        }
        catch (Exception ex)
        {
            ShowFormStatus($"任务执行异常：{ex.Message}", true);
        }
        finally
        {
            _busy = false;
            StartJobButton.IsEnabled = true;
            await RefreshJobsAsync();
        }
    }

    private void OnCancelJobClick(object sender, RoutedEventArgs e)
    {
        if (_selectedItem is null)
        {
            return;
        }

        if (_runner is null || !_runner.Cancel(_selectedItem.Id))
        {
            ShowDetailHint("这个任务不在当前客户端进程中运行，无法取消。");
            return;
        }

        ShowDetailHint("已请求取消，任务和它的子进程正在停止…");
    }

    // -------------------------------------------------------------------------------------
    // Job list (2 s poll + runner pushes)
    // -------------------------------------------------------------------------------------

    private async Task ReconcileAndRefreshAsync()
    {
        if (_project is null || _runner is null)
        {
            return;
        }

        try
        {
            var projectId = _project.Id;
            var runner = _runner;
            var interrupted = await Task.Run(() => runner.ReconcileInterrupted(projectId));
            if (interrupted > 0)
            {
                ShowFormStatus($"上次会话还有 {interrupted} 个任务没有结束，已标记为 interrupted。", false);
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowFormStatus(OlderCoreHint, true);
        }
        catch (Exception ex)
        {
            ShowFormStatus($"无法确认上次遗留的任务：{ex.Message}", true);
        }

        await RefreshJobsAsync();
    }

    private async Task RefreshJobsAsync()
    {
        if (_project is null || _refreshing)
        {
            return;
        }

        _refreshing = true;
        try
        {
            var projectId = _project.Id;
            var jobs = await Task.Run(() => App.Core.ListJobs(projectId, JobsQueryLimit));
            ApplyJobList(jobs);
            ShowJobsEmptyState(_jobs.Count == 0);
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ShowFormStatus(OlderCoreHint, true);
        }
        catch (Exception ex)
        {
            ShowFormStatus($"读取任务记录失败：{ex.Message}", true);
        }
        finally
        {
            _refreshing = false;
        }
    }

    private void ApplyJobUpdate(ComputeJob job)
    {
        if (_project is null || !string.Equals(job.ProjectId, _project.Id, StringComparison.Ordinal))
        {
            return;
        }

        if (_jobIndex.TryGetValue(job.Id, out var item))
        {
            item.Update(job);
        }
        else
        {
            item = new ComputeJobItem(job);
            _jobIndex[job.Id] = item;
            _jobs.Insert(0, item);
            if (_selectedItem is null)
            {
                JobsList.SelectedItem = item;
            }
        }

        ShowJobsEmptyState(_jobs.Count == 0);
        if (_selectedItem is not null && _selectedItem.Id == job.Id)
        {
            ShowDetail(item);
        }
    }

    private void ApplyJobList(IReadOnlyList<ComputeJob> jobs)
    {
        var ordered = new List<ComputeJobItem>(jobs.Count);
        foreach (var job in jobs)
        {
            if (_jobIndex.TryGetValue(job.Id, out var item))
            {
                item.Update(job);
            }
            else
            {
                item = new ComputeJobItem(job);
                _jobIndex[job.Id] = item;
            }

            ordered.Add(item);
        }

        var current = _jobs.ToList();
        var sameOrder = current.Count == ordered.Count;
        if (sameOrder)
        {
            for (var index = 0; index < ordered.Count; index++)
            {
                if (!ReferenceEquals(current[index], ordered[index]))
                {
                    sameOrder = false;
                    break;
                }
            }
        }

        if (!sameOrder)
        {
            _suppressSelection = true;
            _jobs.Clear();
            foreach (var item in ordered)
            {
                _jobs.Add(item);
            }

            JobsList.SelectedItem = _selectedItem is not null && _jobs.Contains(_selectedItem)
                ? _selectedItem
                : null;
            _suppressSelection = false;
        }

        // The core may have dropped rows (jobs.clear): forget items it no longer reports.
        var ids = ordered.Select(static item => item.Id).ToHashSet(StringComparer.Ordinal);
        foreach (var stale in _jobs.Where(item => !ids.Contains(item.Id)).ToList())
        {
            _jobs.Remove(stale);
            _jobIndex.Remove(stale.Id);
        }

        if (_selectedItem is not null && _jobs.Contains(_selectedItem))
        {
            ShowDetail(_selectedItem);
        }
        else if (_selectedItem is not null)
        {
            _selectedItem = null;
            ResetDetail();
        }
    }

    private async void OnPollTick(object? sender, object e)
    {
        if (Visibility != Visibility.Visible || _project is null)
        {
            return;
        }

        await RefreshJobsAsync();
    }

    private void OnJobSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressSelection)
        {
            return;
        }

        _selectedItem = JobsList.SelectedItem as ComputeJobItem;
        if (_selectedItem is null)
        {
            ResetDetail();
            return;
        }

        ShowDetail(_selectedItem);
    }

    // -------------------------------------------------------------------------------------
    // Detail pane
    // -------------------------------------------------------------------------------------

    private void ShowDetail(ComputeJobItem item)
    {
        DetailTitleText.Text = item.Title;
        DetailStatusChip.Visibility = Visibility.Visible;
        DetailStatusChip.Background = item.StatusBackground;
        DetailStatusText.Text = item.StatusLabel;
        DetailStatusText.Foreground = item.StatusForeground;
        DetailDurationText.Text = item.DurationText;
        DetailMetaText.Text = item.MetaLine;
        DetailMessageText.Text = item.Message;
        DetailMessageText.Visibility = item.MessageVisibility;
        DetailMessageText.Foreground = item.Status is JobStatuses.Failed or JobStatuses.Interrupted
            ? ComputeLabels.ResolveBrush("RedBrush")
            : ComputeLabels.ResolveBrush("InkSoftBrush");
        DetailArtifactsText.Text = item.ArtifactLine;
        DetailLogText.Text = item.LogTail;

        var runningHere = _runner?.IsRunning(item.Id) == true;
        CancelJobButton.IsEnabled = item.CanCancel && runningHere;
        OpenArtifactsButton.IsEnabled = true;

        if (item.Status == JobStatuses.Running && !runningHere)
        {
            ShowDetailHint("这个任务不在当前客户端进程里运行，只能等内核更新它的状态。");
        }
        else
        {
            DetailHintText.Visibility = Visibility.Collapsed;
        }

        ScrollDetailLogToEnd();
    }

    private void ResetDetail()
    {
        DetailTitleText.Text = "未选择任务";
        DetailStatusChip.Visibility = Visibility.Collapsed;
        DetailDurationText.Text = string.Empty;
        DetailMetaText.Text = string.Empty;
        DetailMessageText.Text = string.Empty;
        DetailMessageText.Visibility = Visibility.Collapsed;
        DetailArtifactsText.Text = string.Empty;
        DetailLogText.Text = "（还没有日志）";
        CancelJobButton.IsEnabled = false;
        OpenArtifactsButton.IsEnabled = false;
        DetailHintText.Visibility = Visibility.Collapsed;
    }

    private void ShowDetailHint(string message)
    {
        DetailHintText.Text = message;
        DetailHintText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
    }

    private void ScrollDetailLogToEnd()
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            try
            {
                DetailLogScroll.ChangeView(null, DetailLogScroll.ScrollableHeight, null, true);
            }
            catch (Exception)
            {
                // The pane can be detached while a poll is in flight; scrolling is cosmetic.
            }
        });
    }

    private void ShowFormStatus(string message, bool error)
    {
        FormStatusText.Text = message;
        FormStatusText.Foreground = ComputeLabels.ResolveBrush(error ? "RedBrush" : "PineDeepBrush");
        FormStatusText.Visibility = string.IsNullOrWhiteSpace(message) ? Visibility.Collapsed : Visibility.Visible;
    }

    private void ShowJobsEmptyState(bool empty)
    {
        JobsEmptyText.Visibility = empty ? Visibility.Visible : Visibility.Collapsed;
        JobsCountText.Text = empty ? "每 2 秒刷新" : $"最近 {_jobs.Count} 条 · 每 2 秒刷新";
    }

    private void OnOpenArtifactsClick(object sender, RoutedEventArgs e)
    {
        if (_selectedItem is null)
        {
            return;
        }

        if (!JobPaths.TryResolveArtifactsDirectory(_projectDirectory, _selectedItem.Job.ArtifactsDir,
                _selectedItem.Id, out var directory, out var error))
        {
            ShowDetailHint(error ?? "无法定位产物文件夹。");
            return;
        }

        if (!Directory.Exists(directory))
        {
            ShowDetailHint("产物文件夹还没有创建（任务还没有运行）。");
            return;
        }

        try
        {
            Process.Start(new ProcessStartInfo("explorer.exe", $"\"{directory}\"") { UseShellExecute = true });
            DetailHintText.Visibility = Visibility.Collapsed;
        }
        catch (Exception ex)
        {
            ShowDetailHint($"无法打开产物文件夹：{ex.Message}");
        }
    }

    // -------------------------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------------------------

    private static string? NullIfBlank(string? value) =>
        string.IsNullOrWhiteSpace(value) ? null : value.Trim();

    /// <summary>Splits the argument box on whitespace, keeping quoted segments (double or single quotes).</summary>
    private static List<string> SplitArguments(string text)
    {
        var args = new List<string>();
        if (string.IsNullOrWhiteSpace(text))
        {
            return args;
        }

        var current = new StringBuilder();
        char? quote = null;
        foreach (var character in text)
        {
            if (quote is not null)
            {
                if (character == quote)
                {
                    quote = null;
                }
                else
                {
                    current.Append(character);
                }
            }
            else if (character is '"' or '\'')
            {
                quote = character;
            }
            else if (char.IsWhiteSpace(character))
            {
                if (current.Length > 0)
                {
                    args.Add(current.ToString());
                    current.Clear();
                }
            }
            else
            {
                current.Append(character);
            }
        }

        if (current.Length > 0)
        {
            args.Add(current.ToString());
        }

        return args;
    }
}

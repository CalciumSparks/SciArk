using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SciArk.NativeCore;

namespace SciArk.WinUI;

/// <summary>
/// Application host. Owns the single <see cref="NativeCoreClient"/> shared by the launcher and the
/// workspace shell, so the P/Invoke library is loaded once per process.
/// </summary>
public partial class App : Application
{
    private const string LogFolderName = "SciArk";
    private const string LogFileName = "winui.log";

    private bool _handlingFatalException;

    public App()
    {
        // Must happen before the first core call: the core reads SCIARK_DATA_DIR per invocation.
        DataDirectoryPreference.ApplySaved();
        InitializeComponent();
        UnhandledException += OnUnhandledException;
    }

    /// <summary>Shared NativeCore client (thread-safe, lock-serialized inside the wrapper).</summary>
    public static NativeCoreClient Core { get; } = new();

    /// <summary>Primary window, used to parent file pickers and factory dialogs.</summary>
    public static Window? MainWindow { get; private set; }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        MainWindow = new MainWindow();
        MainWindow.Activate();

        // M4.2: a session that crashed mid-job leaves queued/running rows behind; reconcile them so
        // the compute panel never claims a job is still running.
        StartJobReconciliation();
    }

    /// <summary>
    /// Marks jobs left queued/running by a previous session as interrupted. Best effort: an older
    /// core (pre-0.13.0) answers unknown_method and is simply skipped.
    /// </summary>
    private static void StartJobReconciliation()
    {
        _ = Task.Run(() =>
        {
            try
            {
                var bootstrap = Core.Bootstrap();
                foreach (var project in bootstrap.Projects)
                {
                    try
                    {
                        Core.ReconcileInterruptedJobs(project.Id);
                    }
                    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
                    {
                        return;
                    }
                    catch (NativeCoreException)
                    {
                        // One project's storage problem must not stop the other projects.
                    }
                }
            }
            catch (Exception)
            {
                // Startup housekeeping is best effort; the compute panel retries on first open.
            }
        });
    }

    /// <summary>
    /// Last-resort error surface: log to <c>%LOCALAPPDATA%\SciArk\winui.log</c> and show one dialog.
    /// Expected failures (missing native core, invalid project file) are handled in the page code
    /// and never reach this handler.
    /// </summary>
    private async void OnUnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        e.Handled = true;
        TryLog(e.Exception);

        if (_handlingFatalException)
        {
            return;
        }

        _handlingFatalException = true;
        try
        {
            var root = (MainWindow?.Content as FrameworkElement)?.XamlRoot;
            if (root is null)
            {
                return;
            }

            var dialog = new ContentDialog
            {
                Title = "SciArk 遇到意外错误",
                Content = new TextBlock
                {
                    Text = $"{e.Exception.GetType().Name}: {e.Exception.Message}\n\n详细信息已写入 %LOCALAPPDATA%\\SciArk\\winui.log。",
                    TextWrapping = TextWrapping.Wrap
                },
                CloseButtonText = "关闭",
                XamlRoot = root
            };

            await dialog.ShowAsync();
        }
        catch
        {
            // Never let the error handler crash the process.
        }
        finally
        {
            _handlingFatalException = false;
        }
    }

    private static void TryLog(Exception exception)
    {
        try
        {
            var folder = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                LogFolderName);
            Directory.CreateDirectory(folder);
            File.AppendAllText(
                Path.Combine(folder, LogFileName),
                $"[{DateTimeOffset.Now:O}] {exception}\n\n");
        }
        catch
        {
            // Logging is best effort only.
        }
    }
}

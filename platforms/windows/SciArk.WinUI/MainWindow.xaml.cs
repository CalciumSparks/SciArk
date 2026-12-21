using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using SciArk.WinUI.Views;
using Windows.Graphics;
using Windows.UI;

namespace SciArk.WinUI;

/// <summary>
/// Shell window: a 44px custom title bar on the Meridian canvas plus a navigation frame. The app
/// is unpackaged, so the AppWindow is obtained from the HWND and sized/centred explicitly. Window
/// bounds persist to %LOCALAPPDATA%\SciArk\window-state.json so a session reopens where it ended,
/// provided the saved rectangle still intersects a display work area.
/// </summary>
public sealed partial class MainWindow : Window
{
    // Logical sizes in DIPs; AppWindow works in physical pixels so these are scaled by the
    // window's DPI (for example 1360x860 DIPs becomes 2720x1720 pixels at 200% scaling).
    private const int PreferredWidth = 1360;
    private const int PreferredHeight = 860;
    private const int MinimumWidth = 1080;
    private const int MinimumHeight = 720;

    private static readonly JsonSerializerOptions StateJson = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true
    };

    private AppWindow? _appWindow;
    private Microsoft.UI.Dispatching.DispatcherQueueTimer? _saveTimer;
    private bool _restoring;

    public MainWindow()
    {
        InitializeComponent();
        Title = "SciArk 科研方舟";

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        ConfigureWindow();
        RootFrame.Navigate(typeof(LaunchPage));
    }

    private static string StateFilePath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SciArk",
        "window-state.json");

    private void ConfigureWindow()
    {
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(hwnd);
        var appWindow = AppWindow.GetFromWindowId(windowId);
        _appWindow = appWindow;

        TryApplyTitleBarColors(appWindow);

        var iconPath = Path.Combine(AppContext.BaseDirectory, "SciArk.ico");
        if (File.Exists(iconPath))
        {
            try
            {
                appWindow.SetIcon(iconPath);
            }
            catch (Exception)
            {
                // A missing/invalid icon is cosmetic only.
            }
        }

        var dpi = GetDpiForWindow(hwnd);
        var scale = dpi > 0 ? dpi / 96.0 : 1.0;

        _restoring = true;
        var restored = TryRestoreBounds(appWindow, windowId, scale);
        if (!restored)
        {
            ApplyDefaultBounds(appWindow, windowId, scale);
        }
        _restoring = false;

        _saveTimer = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread().CreateTimer();
        _saveTimer.Interval = TimeSpan.FromMilliseconds(650);
        _saveTimer.IsRepeating = false;
        _saveTimer.Tick += (_, _) => SaveWindowState();
        appWindow.Changed += (_, args) =>
        {
            if (!args.DidPositionChange && !args.DidSizeChange)
            {
                return;
            }
            if (_restoring || _saveTimer is null)
            {
                return;
            }
            _saveTimer.Stop();
            _saveTimer.Start();
        };
        Closed += (_, _) =>
        {
            _saveTimer?.Stop();
            SaveWindowState();
        };
    }

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);

    private static int ToPhysical(int dips, double scale) => (int)Math.Round(dips * scale);

    private static void ApplyDefaultBounds(AppWindow appWindow, WindowId windowId, double scale)
    {
        var display = DisplayArea.GetFromWindowId(windowId, DisplayAreaFallback.Primary);
        var work = display.WorkArea;
        var minWidth = ToPhysical(MinimumWidth, scale);
        var minHeight = ToPhysical(MinimumHeight, scale);
        var preferredWidth = ToPhysical(PreferredWidth, scale);
        var preferredHeight = ToPhysical(PreferredHeight, scale);
        var width = Math.Min(preferredWidth, Math.Max(minWidth, work.Width - 16));
        var height = Math.Min(preferredHeight, Math.Max(minHeight, work.Height - 16));
        var x = work.X + Math.Max(0, (work.Width - width) / 2);
        var y = work.Y + Math.Max(0, (work.Height - height) / 2);
        appWindow.MoveAndResize(new RectInt32(x, y, width, height));
    }

    private static bool TryRestoreBounds(AppWindow appWindow, WindowId windowId, double scale)
    {
        try
        {
            var path = StateFilePath;
            if (!File.Exists(path))
            {
                return false;
            }
            var state = JsonSerializer.Deserialize<WindowBounds>(File.ReadAllText(path), StateJson);
            var minWidth = ToPhysical(MinimumWidth, scale);
            var minHeight = ToPhysical(MinimumHeight, scale);
            if (state is null || state.Width < minWidth || state.Height < minHeight)
            {
                return false;
            }

            var anchor = new PointInt32(state.X + 64, state.Y + 32);
            var display = DisplayArea.GetFromPoint(anchor, DisplayAreaFallback.None);
            if (display is null)
            {
                display = DisplayArea.GetFromWindowId(windowId, DisplayAreaFallback.Primary);
            }
            var work = display.WorkArea;

            var width = Math.Min(state.Width, Math.Max(minWidth, work.Width));
            var height = Math.Min(state.Height, Math.Max(minHeight, work.Height));
            var x = Math.Clamp(state.X, work.X, Math.Max(work.X, work.X + work.Width - width));
            var y = Math.Clamp(state.Y, work.Y, Math.Max(work.Y, work.Y + work.Height - height));
            appWindow.MoveAndResize(new RectInt32(x, y, width, height));
            return true;
        }
        catch (Exception)
        {
            // Corrupt or unreadable state falls back to the default centred bounds.
            return false;
        }
    }

    private void SaveWindowState()
    {
        var appWindow = _appWindow;
        if (appWindow is null)
        {
            return;
        }
        if (appWindow.Presenter is OverlappedPresenter presenter &&
            presenter.State != OverlappedPresenterState.Restored)
        {
            // Keep the last restored rectangles instead of overwriting them with maximised ones.
            return;
        }
        try
        {
            var bounds = new WindowBounds
            {
                X = appWindow.Position.X,
                Y = appWindow.Position.Y,
                Width = appWindow.Size.Width,
                Height = appWindow.Size.Height
            };
            var path = StateFilePath;
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path, JsonSerializer.Serialize(bounds, StateJson));
        }
        catch (Exception)
        {
            // Window state is a convenience; never surface IO failures to the user.
        }
    }

    private static void TryApplyTitleBarColors(AppWindow appWindow)
    {
        if (!AppWindowTitleBar.IsCustomizationSupported())
        {
            return;
        }

        var titleBar = appWindow.TitleBar;
        titleBar.ButtonBackgroundColor = Colors.Transparent;
        titleBar.ButtonInactiveBackgroundColor = Colors.Transparent;
        titleBar.ButtonForegroundColor = Color.FromArgb(255, 0x46, 0x56, 0x5F);
        titleBar.ButtonInactiveForegroundColor = Color.FromArgb(255, 0x5A, 0x69, 0x71);
        titleBar.ButtonHoverBackgroundColor = Color.FromArgb(255, 0xED, 0xEB, 0xE3);
        titleBar.ButtonHoverForegroundColor = Color.FromArgb(255, 0x11, 0x1C, 0x24);
        titleBar.ButtonPressedBackgroundColor = Color.FromArgb(255, 0xD5, 0xD2, 0xC7);
        titleBar.ButtonPressedForegroundColor = Color.FromArgb(255, 0x11, 0x1C, 0x24);
    }

    private sealed class WindowBounds
    {
        [JsonPropertyName("x")] public int X { get; set; }
        [JsonPropertyName("y")] public int Y { get; set; }
        [JsonPropertyName("width")] public int Width { get; set; }
        [JsonPropertyName("height")] public int Height { get; set; }
    }
}

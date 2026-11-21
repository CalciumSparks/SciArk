using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using SciArk.WinUI.Views;
using Windows.Graphics;
using Windows.UI;

namespace SciArk.WinUI;

/// <summary>
/// Shell window: a 38px custom title bar on the paper palette plus a navigation frame. The app is
/// unpackaged, so the AppWindow is obtained from the HWND and sized/centred explicitly.
/// </summary>
public sealed partial class MainWindow : Window
{
    private const int PreferredWidth = 1240;
    private const int PreferredHeight = 820;
    private const int MinimumWidth = 960;
    private const int MinimumHeight = 640;

    public MainWindow()
    {
        InitializeComponent();
        Title = "SciArk 科研方舟";

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        ConfigureWindow();
        RootFrame.Navigate(typeof(LaunchPage));
    }

    private void ConfigureWindow()
    {
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(hwnd);
        var appWindow = AppWindow.GetFromWindowId(windowId);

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

        var display = DisplayArea.GetFromWindowId(windowId, DisplayAreaFallback.Primary);
        var work = display.WorkArea;
        var width = Math.Min(PreferredWidth, Math.Max(MinimumWidth, work.Width - 80));
        var height = Math.Min(PreferredHeight, Math.Max(MinimumHeight, work.Height - 80));
        var x = work.X + Math.Max(0, (work.Width - width) / 2);
        var y = work.Y + Math.Max(0, (work.Height - height) / 2);
        appWindow.MoveAndResize(new RectInt32(x, y, width, height));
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
        titleBar.ButtonForegroundColor = Color.FromArgb(255, 0x5F, 0x6E, 0x63);
        titleBar.ButtonInactiveForegroundColor = Color.FromArgb(255, 0x78, 0x84, 0x7C);
        titleBar.ButtonHoverBackgroundColor = Color.FromArgb(255, 0xE9, 0xE4, 0xD6);
        titleBar.ButtonHoverForegroundColor = Color.FromArgb(255, 0x17, 0x20, 0x1C);
        titleBar.ButtonPressedBackgroundColor = Color.FromArgb(255, 0xD6, 0xCF, 0xBF);
        titleBar.ButtonPressedForegroundColor = Color.FromArgb(255, 0x17, 0x20, 0x1C);
    }
}

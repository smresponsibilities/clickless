// Disposable WPF provider with developer-owned AutomationIds; never shipped.
using System;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Interop;

internal static class SemanticAliasApp
{
    [STAThread]
    private static void Main()
    {
        var app = new Application();
        var window = new Window {
            Title = "Clickless synthetic packaged alias fixture",
            Width = 460, Height = 280, ResizeMode = ResizeMode.NoResize,
            WindowStartupLocation = WindowStartupLocation.CenterScreen
        };
        AutomationProperties.SetAutomationId(window, "ClicklessAliasWindow");
        var panel = new Canvas();
        AutomationProperties.SetAutomationId(panel, "ClicklessAliasPanel");
        window.Content = panel;
        var primary = AddButton(window, panel, "Primary fixture", "ClicklessAliasTarget", 110, 40);
        var decoy = AddButton(window, panel, "Decoy fixture", "ClicklessAliasDecoy", 110, 130);
        window.SourceInitialized += delegate {
            HwndSource.FromHwnd(new WindowInteropHelper(window).Handle).AddHook(
                delegate(IntPtr hwnd, int message, IntPtr wParam, IntPtr lParam, ref bool handled) {
                    const int changeFixtureRoute = 0x8053;
                    if (message != changeFixtureRoute || lParam != IntPtr.Zero) return IntPtr.Zero;
                    long variant = wParam.ToInt64();
                    if (variant < 0 || variant > 2) return IntPtr.Zero;
                    // Change only the IDs of the existing controls. The HWND,
                    // focus, names, button instances, and geometry stay intact.
                    AutomationProperties.SetAutomationId(primary,
                        variant == 2 ? "ClicklessAliasRenamed" : "ClicklessAliasTarget");
                    AutomationProperties.SetAutomationId(decoy,
                        variant == 1 ? "ClicklessAliasTarget" : "ClicklessAliasDecoy");
                    handled = true;
                    return new IntPtr(0x43A);
                });
        };
        app.Run(window);
    }

    private static Button AddButton(Window window, Canvas panel, string title, string id, int x, int y)
    {
        var button = new Button { Content = title, Width = 205, Height = 66 };
        AutomationProperties.SetAutomationId(button, id);
        button.PreviewMouseDown += delegate { window.Title = "Synthetic fixture unexpectedly received pointer input"; };
        button.Click += delegate { window.Title = "Synthetic fixture unexpectedly received a click"; };
        Canvas.SetLeft(button, x);
        Canvas.SetTop(button, y);
        panel.Children.Add(button);
        return button;
    }
}

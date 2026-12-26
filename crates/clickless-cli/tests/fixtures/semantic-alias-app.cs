// Disposable WPF provider with developer-owned AutomationIds; never shipped.
using System;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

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
        AddButton(window, panel, "Primary fixture", "ClicklessAliasTarget", 110, 40);
        AddButton(window, panel, "Decoy fixture", "ClicklessAliasDecoy", 110, 130);
        app.Run(window);
    }

    private static void AddButton(Window window, Canvas panel, string title, string id, int x, int y)
    {
        var button = new Button { Content = title, Width = 205, Height = 66 };
        AutomationProperties.SetAutomationId(button, id);
        button.PreviewMouseDown += delegate { window.Title = "Synthetic fixture unexpectedly received pointer input"; };
        button.Click += delegate { window.Title = "Synthetic fixture unexpectedly received a click"; };
        Canvas.SetLeft(button, x);
        Canvas.SetTop(button, y);
        panel.Children.Add(button);
    }
}

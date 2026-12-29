param(
    [Parameter(Mandatory=$true)][ValidateSet('native','native-scroll','edge','edge-virtual','edge-interaction')][string]$Mode,
    [Parameter(Mandatory=$true)][string]$Directory,
    [switch]$ObserveScrollStarterAction
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class FixtureWindow {
    private delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumProc cb, IntPtr l);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetWindowText(IntPtr h, StringBuilder text, int size);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    public static IntPtr Find(string title) {
        IntPtr result = IntPtr.Zero;
        EnumWindows((h, l) => {
            var text = new StringBuilder(512);
            if (IsWindowVisible(h) && GetWindowText(h, text, text.Capacity) > 0 && text.ToString().Contains(title)) {
                result = h;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return result;
    }
}
'@
$token = 'ClicklessFixture-' + [guid]::NewGuid().ToString('N')
$ready = Join-Path $Directory 'ready'
$stop = Join-Path $Directory 'stop'
function Publish-Window([IntPtr]$Window) {
    if ([FixtureWindow]::GetForegroundWindow() -ne $Window) {
        [void][FixtureWindow]::SetForegroundWindow($Window)
    }
    if ([FixtureWindow]::IsWindowVisible($Window)) {
        # Publish atomically; the reader never sees a partial numeric value.
        $temporary = $ready + '.tmp'
        [IO.File]::WriteAllText($temporary, $Window.ToInt64().ToString())
        Move-Item -LiteralPath $temporary -Destination $ready -Force
        return $true
    }
    return $false
}
if ($Mode -eq 'native-scroll') {
    . (Join-Path $PSScriptRoot 'semantic-scroll-receipt.ps1')
    Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
    $window = New-Object Windows.Window
    $window.Title = $token
    $window.Width = 660
    $window.Height = 420
    $window.WindowStartupLocation = 'CenterScreen'
    $window.ResizeMode = 'NoResize'
    $layout = New-Object Windows.Controls.Canvas
    $window.Content = $layout
    function New-ScrollRegion([string]$name, [double]$width, [double]$height) {
        $region = New-Object Windows.Controls.ScrollViewer
        $region.Width = $width
        $region.Height = $height
        $region.VerticalScrollBarVisibility = 'Visible'
        $region.HorizontalScrollBarVisibility = 'Disabled'
        [Windows.Automation.AutomationProperties]::SetName($region, $name)
        return $region
    }
    $outer = New-ScrollRegion 'Outer fixture' 300 290
    $outerBody = New-Object Windows.Controls.StackPanel
    $inner = New-ScrollRegion 'Inner fixture' 240 150
    $inner.HorizontalAlignment = 'Left'
    # Leave a full badge-height gap from the outer region in the
    # independent pixel oracle even at the desktop's default DPI.
    $inner.Margin = New-Object Windows.Thickness(12,65,0,0)
    $innerContent = New-Object Windows.Controls.StackPanel
    foreach ($i in 1..24) {
        $text = New-Object Windows.Controls.TextBlock
        $text.Text = "Synthetic inner row $i"
        $text.Height = 28
        [void]$innerContent.Children.Add($text)
    }
    $inner.Content = $innerContent
    # The third confirmed inner action changes this same region's geometry
    # without changing the top-level HWND or the region's logical identity.
    $inner.Add_ScrollChanged({
        if ($inner.VerticalOffset -ge 120 -and $inner.Width -eq 240) {
            $inner.Width = 262
        }
    })
    [void]$outerBody.Children.Add($inner)
    $spacer = New-Object Windows.Controls.Border
    $spacer.Height = 700
    [void]$outerBody.Children.Add($spacer)
    $outer.Content = $outerBody
    $sibling = New-ScrollRegion 'Sibling fixture' 260 290
    $siblingContent = New-Object Windows.Controls.Border
    $siblingContent.Height = 900
    $sibling.Content = $siblingContent
    [Windows.Controls.Canvas]::SetLeft($outer, 20)
    [Windows.Controls.Canvas]::SetTop($outer, 30)
    [Windows.Controls.Canvas]::SetLeft($sibling, 350)
    [Windows.Controls.Canvas]::SetTop($sibling, 30)
    [void]$layout.Children.Add($outer)
    [void]$layout.Children.Add($sibling)
    # A non-scroll control allows the real runtime to enter its initial
    # Move hints before F6. It has no effect on the nested-scroll oracle.
    $starter = New-Object Windows.Controls.Button
    $starter.Content = 'Scroll fixture starter'
    $starter.Width = 160
    $starter.Height = 28
    $script:scrollStarterClicks = 0
    $starter.Add_Click({ $script:scrollStarterClicks++ })
    $script:scrollStarterDowns = 0
    $script:scrollStarterUps = 0
    $script:scrollStarterOtherButtons = 0
    if ($ObserveScrollStarterAction) {
        [Windows.Automation.AutomationProperties]::SetAutomationId($starter, 'ClicklessFixtureScrollStarter')
        $starter.AddHandler([Windows.Input.Mouse]::PreviewMouseDownEvent,
            [Windows.Input.MouseButtonEventHandler]{
                param($sender, $eventArgs)
                if ($eventArgs.ChangedButton -eq 'Left') { $script:scrollStarterDowns++ }
                else { $script:scrollStarterOtherButtons++ }
            }, $true)
        $starter.AddHandler([Windows.Input.Mouse]::PreviewMouseUpEvent,
            [Windows.Input.MouseButtonEventHandler]{
                param($sender, $eventArgs)
                if ($eventArgs.ChangedButton -eq 'Left') { $script:scrollStarterUps++ }
                else { $script:scrollStarterOtherButtons++ }
            }, $true)
    }
    [Windows.Controls.Canvas]::SetLeft($starter, 20)
    [Windows.Controls.Canvas]::SetTop($starter, 335)
    [void]$layout.Children.Add($starter)
    $timer = New-Object Windows.Threading.DispatcherTimer
    $timer.Interval = [TimeSpan]::FromMilliseconds(100)
    $end = [DateTime]::UtcNow.AddSeconds(45)
    $oraclePath = Join-Path $Directory 'scroll-oracle'
    $starterOracle = Join-Path $Directory 'scroll-starter-oracle'
    $starterActionOracle = Join-Path $Directory 'scroll-starter-action-oracle'
    $scrollPublisher = New-Object SemanticScrollPublisher($oraclePath)
    $starterPublisher = New-Object SemanticScrollPublisher($starterOracle)
    $starterActionPublisher = New-Object SemanticScrollPublisher($starterActionOracle)
    $timer.Add_Tick({
        if ((Test-Path -LiteralPath $stop) -or [DateTime]::UtcNow -ge $end) {
            $timer.Stop()
            $window.Close()
            return
        }
        if (-not $inner.IsLoaded -or $inner.ScrollableHeight -le 0 -or
            $outer.ScrollableHeight -le 0 -or $sibling.ScrollableHeight -le 0) { return }
        $hwnd = (New-Object Windows.Interop.WindowInteropHelper($window)).Handle
        if (-not (Test-Path -LiteralPath $ready)) {
            [void]$window.Activate()
            [void](Publish-Window $hwnd)
        }
        $a = $inner.PointToScreen([Windows.Point]::new(0,0))
        $z = $inner.PointToScreen([Windows.Point]::new($inner.ActualWidth,$inner.ActualHeight))
        $values = @([int]$a.X,[int]$a.Y,[int]$z.X,[int]$z.Y,
            [int]$inner.VerticalOffset,[int]$outer.VerticalOffset,[int]$sibling.VerticalOffset,
            [int]$inner.ViewportHeight)
        [void]$scrollPublisher.PublishChanged(($values -join ' '))
        $p = $starter.PointToScreen([Windows.Point]::new(0,0))
        [void]$starterPublisher.PublishChanged((@([int]$p.X, [int]$p.Y, $script:scrollStarterClicks) -join ' '))
        if ($ObserveScrollStarterAction) {
            [void]$starterActionPublisher.PublishChanged(
                (@($script:scrollStarterDowns,$script:scrollStarterUps,$script:scrollStarterClicks,
                   $script:scrollStarterOtherButtons) -join ' '))
        }
    })
    $timer.Start()
    try { [void]$window.ShowDialog() } finally { $timer.Stop() }
    if (-not (Test-Path -LiteralPath $ready)) { throw 'WPF scroll fixture not ready' }
    exit 0
}
if ($Mode -eq 'native') {
    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing
    $form = New-Object Windows.Forms.Form
    $form.Text = $token
    $form.StartPosition = 'CenterScreen'
    $form.ClientSize = New-Object Drawing.Size(600, 340)
    $button = New-Object Windows.Forms.Button
    $button.Text = 'Fixture action'
    $button.SetBounds(30, 30, 180, 40)
    $form.Controls.Add($button)
    $check = New-Object Windows.Forms.CheckBox
    $check.Text = 'Fixture checkbox'
    $check.SetBounds(30, 100, 180, 35)
    $form.Controls.Add($check)
    $password = New-Object Windows.Forms.TextBox
    $password.UseSystemPasswordChar = $true
    $password.Text = 'FakeSecret#99'
    $password.SetBounds(30, 180, 220, 30)
    $form.Controls.Add($password)
    $disabled = New-Object Windows.Forms.Button
    $disabled.Enabled = $false
    $disabled.Text = 'Disabled fixture'
    $disabled.SetBounds(280, 30, 180, 40)
    $form.Controls.Add($disabled)
    $timer = New-Object Windows.Forms.Timer
    $timer.Interval = 50
    $end = [DateTime]::UtcNow.AddSeconds(60)
    $timer.Add_Tick({
        if ((Test-Path -LiteralPath $stop) -or [DateTime]::UtcNow -ge $end) {
            $timer.Stop()
            $form.Close()
        } elseif (-not (Test-Path -LiteralPath $ready)) {
            $form.Activate()
            [void](Publish-Window $form.Handle)
        }
    })
    $timer.Start()
    try { [void]$form.ShowDialog() } finally { $timer.Dispose(); $form.Dispose() }
    if (-not (Test-Path -LiteralPath $ready)) { throw 'Native fixture did not publish visible window' }
    exit 0
}
$edge = @(
    (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'),
    (Join-Path $env:ProgramFiles 'Microsoft\Edge\Application\msedge.exe')
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $edge) { throw 'Expected Edge is missing on windows-latest' }
$html = Join-Path $Directory 'fixture.html'
$profile = Join-Path $Directory 'profile'
@"
<!doctype html>
<html><head><title>$token</title><meta charset="utf-8">
<style>body{font:20px Arial;margin:24px} button,input,a{display:inline-block;margin:16px;padding:12px} aside{height:160px;width:220px;overflow:auto;border:1px solid} main{height:180px;overflow:auto}</style>
</head><body><button>Fixture action</button><a href="#target" style="padding:0"><img alt="Nested fixture link" width="120" height="64" style="display:block;background:#a8b9ca" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7"></a>
<label>Protected fixture <input type="password" value="FakeSecret#99"></label>
<div role="tab" aria-label="Tab Label" tabindex="0" style="position:relative;width:160px;height:52px"><button style="position:absolute;inset:0;margin:0">Close</button></div>
<div style="position:relative;width:160px;height:52px"><button style="position:absolute;inset:0;margin:0">Sibling A</button><button style="position:absolute;inset:0;margin:0">Sibling B</button></div>
<div style="overflow-y:auto;height:120px"><div style="height:320px">Scrollable fixture pane</div></div>
<aside><p>Sidebar</p><div style="height:480px">Scroll fixture</div></aside>
<main id="target"><button onclick="this.style.marginLeft='50px'">Move fixture</button><div style="height:600px">Main scroll fixture</div></main>
</body></html>
"@ | Set-Content -LiteralPath $html -Encoding UTF8
if ($Mode -eq 'edge-interaction') {
    @"
<!doctype html><html><head><meta charset="utf-8"><title>$token-clicks-0</title>
<style>body{margin:0;background:white;font:18px Arial}button{position:absolute;left:100px;top:100px;width:240px;height:80px;background:#eee;color:#111}</style></head>
<body><button id="target" onclick="document.title='$token-clicks-'+(++window.clicks)">Synthetic semantic target</button>
<script>window.clicks=0;</script></body></html>
"@ | Set-Content -LiteralPath $html -Encoding UTF8
}
$url = ([uri]$html).AbsoluteUri
$arguments = @('--force-renderer-accessibility', '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-gpu',
    "--user-data-dir=`"$profile`"", '--window-size=1280,800', "`"$url`"")
$edgeArguments = $arguments
if ($Mode -eq 'edge-interaction') {
    $edgeArguments = @('--force-renderer-accessibility', '--no-first-run', '--no-default-browser-check',
        '--disable-extensions', '--disable-gpu', "--user-data-dir=`"$profile`"",
        '--window-position=40,40', '--window-size=720,520', "--app=`"$url`"")
}
$launcher = Start-Process -FilePath $edge -ArgumentList $edgeArguments -PassThru
$window = [IntPtr]::Zero
try {
    $end = [DateTime]::UtcNow.AddSeconds(30)
    while ([DateTime]::UtcNow -lt $end) {
        $window = [FixtureWindow]::Find($token)
        if ($window -ne [IntPtr]::Zero -and (Publish-Window $window)) { break }
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-Path -LiteralPath $ready)) {
        throw 'Edge fixture window missing'
    }
    if ($Mode -eq 'edge-interaction') {
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
        $ae = [System.Windows.Automation.AutomationElement]
        $root = $ae::FromHandle($window)
        $name = New-Object System.Windows.Automation.PropertyCondition($ae::NameProperty, 'Synthetic semantic target')
        $role = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        $condition = New-Object System.Windows.Automation.AndCondition($name, $role)
        $end = [DateTime]::UtcNow.AddSeconds(10)
        $target = $null
        while ([DateTime]::UtcNow -lt $end) {
            $target = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
            if ($target) { break }
            Start-Sleep -Milliseconds 200
        }
        if (-not $target) { throw 'Edge interaction oracle: synthetic button absent' }
        $point = New-Object System.Windows.Point
        if (-not $target.TryGetClickablePoint([ref]$point)) {
            throw 'Edge interaction oracle: no provider clickable point'
        }
        $rect = $target.Current.BoundingRectangle
        if (-not $rect.Contains($point)) { throw 'Edge oracle point outside button' }
        @{
            left = [int][Math]::Round($rect.Left)
            top = [int][Math]::Round($rect.Top)
            width = [int][Math]::Round($rect.Width)
            height = [int][Math]::Round($rect.Height)
            x = [int][Math]::Round($point.X, [MidpointRounding]::AwayFromZero)
            y = [int][Math]::Round($point.Y, [MidpointRounding]::AwayFromZero)
            title = "$token-clicks-0"
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Directory 'oracle.json.tmp')
        Move-Item -LiteralPath (Join-Path $Directory 'oracle.json.tmp') -Destination (Join-Path $Directory 'oracle.json') -Force
    }
    if ($Mode -eq 'edge-virtual') {
        # Independent read-only oracle over the isolated synthetic page only.
        # Never write accessible text or browser chrome data to evidence.
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
        $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
        $ae = [System.Windows.Automation.AutomationElement]
        $scope = [System.Windows.Automation.TreeScope]::Descendants
        $types = [System.Windows.Automation.ControlType]
        $documentCondition = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, $types::Document)
        $document = $null
        $nodes = @{}
        $end = [DateTime]::UtcNow.AddSeconds(8)
        function Find-FixtureNode($parent, [string[]]$names, $type) {
            foreach ($name in $names) {
                $nc = New-Object System.Windows.Automation.PropertyCondition($ae::NameProperty, $name)
                $tc = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, $type)
                $condition = New-Object System.Windows.Automation.AndCondition($nc, $tc)
                $node = $parent.FindFirst($scope, $condition)
                if ($node) { return $node }
            }
            return $null
        }
        while ([DateTime]::UtcNow -lt $end) {
            $document = $root.FindFirst($scope, $documentCondition)
            if ($document) {
                $nodes['link'] = Find-FixtureNode $document @('x Nested fixture link','Nested fixture link') $types::Hyperlink
                $nodes['close'] = Find-FixtureNode $document @('Close') $types::Button
                $nodes['tab'] = Find-FixtureNode $document @('Tab Label') $types::TabItem
                $nodes['a'] = Find-FixtureNode $document @('Sibling A') $types::Button
                $nodes['b'] = Find-FixtureNode $document @('Sibling B') $types::Button
                if (@($nodes.Values | Where-Object { $_ -ne $null }).Count -eq 5) { break }
            }
            Start-Sleep -Milliseconds 250
        }
        $records = @()
        foreach ($key in @('link','close','tab','a','b')) {
            $node = $nodes[$key]
            if (-not $node) { throw "Fixture oracle node missing: $key" }
            $rect = $node.Current.BoundingRectangle
            $point = New-Object System.Windows.Point
            if (-not $node.TryGetClickablePoint([ref]$point)) {
                $point = [System.Windows.Point]::new((($rect.Left + $rect.Right) / 2), (($rect.Top + $rect.Bottom) / 2))
            }
            $x = [long][Math]::Round($point.X, [MidpointRounding]::AwayFromZero)
            $y = [long][Math]::Round($point.Y, [MidpointRounding]::AwayFromZero)
            $records += "$key $x $y"
            if ($key -eq 'link') {
                # The independent raw walker must start at a passive child,
                # not at the link itself, before the worker's verify counts.
                $hit = $ae::FromPoint([System.Windows.Point]::new($x, $y))
                if (-not $hit -or $hit.Current.ControlType -notin @($types::Text, $types::Image)) {
                    throw 'Fixture link point did not hit a passive Text or Image leaf'
                }
                $leafId = $hit.GetRuntimeId()
                $parentId = $node.GetRuntimeId()
                if (-not $leafId -or -not $parentId -or
                    (($leafId -join ',') -eq ($parentId -join ','))) {
                    throw 'Fixture leaf runtime identity is not distinct from the link'
                }
                $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
                $hops = 0
                while ($hit -and -not $hit.Equals($node) -and $hops -lt 8) {
                    if ($hit.Current.ControlType -notin @($types::Text, $types::Image, $types::Group)) {
                        throw 'Fixture link hit encountered a non-passive element'
                    }
                    $hit = $walker.GetParent($hit)
                    $hops++
                }
                if (-not $hit -or -not $hit.Equals($node) -or $hops -eq 0) {
                    throw "Fixture link did not expose a passive raw-view descendant (hops=$hops)"
                }
                $records += "link_leaf $hops 0"
            }
        }
        $oracle = Join-Path $Directory 'oracle'
        [IO.File]::WriteAllLines($oracle + '.tmp', [string[]]$records)
        Move-Item -LiteralPath ($oracle + '.tmp') -Destination $oracle -Force
    }
    $end = [DateTime]::UtcNow.AddSeconds(45)
    while (-not (Test-Path -LiteralPath $stop) -and [DateTime]::UtcNow -lt $end) {
        Start-Sleep -Milliseconds 100
    }
} finally {
    # Close the independently identified fixture window, never all Edge processes.
    if ($window -ne [IntPtr]::Zero) {
        [void][FixtureWindow]::PostMessage($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
    }
    if (-not $launcher.HasExited) {
        [void]$launcher.WaitForExit(2000)
    }
}

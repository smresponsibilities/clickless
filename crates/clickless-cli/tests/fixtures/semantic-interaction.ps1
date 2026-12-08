param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Interaction fixture requires an isolated GitHub Actions desktop' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SemanticOracle {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    public static void Key(IntPtr hwnd, byte vk, uint nonce) {
        if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture is not foreground");
        keybd_event(vk, 0, 0, new UIntPtr(nonce));
        keybd_event(vk, 0, 2, new UIntPtr(nonce));
    }
    public static POINT Cursor() {
        POINT p;
        if (!GetCursorPos(out p)) throw new InvalidOperationException("GetCursorPos failed");
        return p;
    }
    public static bool VisibleOverlay(string title, uint expectedPid) {
        IntPtr hwnd = FindWindow(null, title);
        uint pid;
        return hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out pid) != 0 &&
            pid == expectedPid && IsWindowVisible(hwnd);
    }
    public static bool OwnsWindow(string title, uint expectedPid) {
        IntPtr hwnd = FindWindow(null, title);
        uint pid;
        return hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out pid) != 0 && pid == expectedPid;
    }
}
'@
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($oldDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical-pixel fixture DPI' }
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$fixtureDir = Join-Path $env:RUNNER_TEMP ('clickless-semantic-oracle-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixtureDir | Out-Null
$config = Join-Path $fixtureDir 'config.toml'
[IO.File]::WriteAllText($config, '')
$nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
$script:clicks = 0
$form = New-Object Windows.Forms.Form
$form.Text = 'Clickless synthetic interaction fixture'
$form.FormBorderStyle = [Windows.Forms.FormBorderStyle]::None
$form.StartPosition = [Windows.Forms.FormStartPosition]::CenterScreen
$form.ClientSize = New-Object Drawing.Size(440, 250)
$form.BackColor = [Drawing.Color]::White
$form.ShowInTaskbar = $false
$button = New-Object Windows.Forms.Button
$button.Text = 'Test target'
$button.SetBounds(120, 70, 200, 80)
$button.Add_Click({ $script:clicks++ })
$form.Controls.Add($button)
$daemon = $null
$before = [SemanticOracle]::Cursor()
$oldHotkey = $env:CLICKLESS_SEMANTIC_HOTKEY
$oldFixture = $env:CLICKLESS_SEMANTIC_TEST_INPUT
$oldUi = $env:CLICKLESS_SETTINGS_UI
$labelTitle = 'Clickless semantic overlay'
function Pump([int]$milliseconds) {
    [Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds $milliseconds
}
function Until([string]$description, [int]$milliseconds, [scriptblock]$predicate) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        Pump 20
        if (& $predicate) { return }
        if ($daemon -and $daemon.HasExited) { throw "Daemon exited while waiting for $description" }
    } while ($watch.ElapsedMilliseconds -lt $milliseconds)
    throw "Timed out: $description"
}
function Assert-Foreground {
    if ([SemanticOracle]::GetForegroundWindow() -ne $form.Handle) {
        throw 'Fixture lost foreground; no further synthetic input permitted'
    }
}
function Assert-Cursor([int]$x, [int]$y) {
    $point = [SemanticOracle]::Cursor()
    if ($point.X -ne $x -or $point.Y -ne $y) {
        throw "Unexpected cursor position: $($point.X),$($point.Y), expected $x,$y"
    }
    if ($script:clicks -ne 0) { throw 'Semantic selection clicked the fixture' }
}
function Capture-Fixture {
    Assert-Foreground
    $origin = $form.PointToScreen([Drawing.Point]::Empty)
    $bmp = New-Object Drawing.Bitmap($form.ClientSize.Width, $form.ClientSize.Height)
    $graphics = [Drawing.Graphics]::FromImage($bmp)
    try {
        $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bmp.Size)
    } finally {
        $graphics.Dispose()
    }
    return $bmp
}
function Has-Label {
    Assert-Foreground
    if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
    $bmp = Capture-Fixture
    try {
        # The single real button is independently located by WinForms.
        # Verify the pixels of the displayed "a", not just HWND visibility.
        $rows = @(0, 14, 1, 15, 17, 15, 0)
        for ($row = 0; $row -lt 7; $row++) {
            for ($col = 0; $col -lt 5; $col++) {
                $x = $button.Left + 26 + 3 * $col
                $y = $button.Top + 9 + 3 * $row
                $pixel = $bmp.GetPixel($x, $y)
                $lit = $pixel.R -gt 220 -and $pixel.G -gt 220 -and $pixel.B -gt 220
                $dark = $pixel.R -lt 65 -and $pixel.G -lt 65 -and $pixel.B -lt 65
                $expected = ($rows[$row] -band (1 -shl (4 - $col))) -ne 0
                if (($expected -and -not $lit) -or (-not $expected -and -not $dark)) {
                    return $false
                }
            }
        }
        return $true
    } finally {
        $bmp.Dispose()
    }
}
try {
    $form.Show()
    Pump 100
    $env:CLICKLESS_SEMANTIC_HOTKEY = 'F8'
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($form.Handle.ToInt64()):$nonce"
    $env:CLICKLESS_SETTINGS_UI = 'native'
    $daemon = Start-Process -FilePath $Executable -ArgumentList @('--no-tray', '--config', ('"' + $config + '"')) -PassThru
    Until 'daemon grid overlay creation' 10000 {
        [SemanticOracle]::OwnsWindow('Clickless grid overlay', [uint32]$daemon.Id)
    }
    $form.Activate()
    [void][SemanticOracle]::SetForegroundWindow($form.Handle)
    Until 'real fixture foreground' 3000 { [SemanticOracle]::GetForegroundWindow() -eq $form.Handle }
    Pump 700
    $start = $form.PointToScreen((New-Object Drawing.Point(30, 35)))
    $center = $button.PointToScreen((New-Object Drawing.Point(100, 40)))
    if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot set fixture start cursor' }
    Assert-Cursor $start.X $start.Y

    # Production-style unmarked injected events must not activate the mode.
    [SemanticOracle]::Key($form.Handle, 0x77, 0)
    Pump 800
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Unmarked injected activation was accepted'
    }
    Assert-Cursor $start.X $start.Y

    $activation = [Diagnostics.Stopwatch]::StartNew()
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible actual a badge' 2000 { Has-Label }
    $visibleMs = $activation.ElapsedMilliseconds
    Assert-Cursor $start.X $start.Y
    $image = Capture-Fixture
    try { $image.Save((Join-Path $Evidence 'native-semantic-label.png'), [Drawing.Imaging.ImageFormat]::Png) }
    finally { $image.Dispose() }

    [SemanticOracle]::Key($form.Handle, 0x1b, $nonce)
    Until 'Escape hides native overlay' 1000 {
        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    Assert-Cursor $start.X $start.Y
    Pump 800

    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible actual a badge after cancel' 2000 { Has-Label }
    Assert-Cursor $start.X $start.Y
    $selection = [Diagnostics.Stopwatch]::StartNew()
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'cursor reaches independently located button' 1500 {
        $point = [SemanticOracle]::Cursor()
        $point.X -eq $center.X -and $point.Y -eq $center.Y
    }
    $moveMs = $selection.ElapsedMilliseconds
    Assert-Foreground
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { throw 'Overlay remains visible after movement' }
    Pump 250
    Assert-Cursor $center.X $center.Y
    $image = Capture-Fixture
    try { $image.Save((Join-Path $Evidence 'native-after-move.png'), [Drawing.Imaging.ImageFormat]::Png) }
    finally { $image.Dispose() }
    @{
        activation_to_visible_ms = $visibleMs
        selection_to_move_ms = $moveMs
        sample_count = 1
        cursor_matches_independent_button_center = $true
        foreground_unchanged = $true
        click_count = $script:clicks
        escape_cancelled_without_move = $true
        unmarked_injected_activation_rejected = $true
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'native-result.json')
} finally {
    if ($daemon -and -not $daemon.HasExited) {
        Stop-Process -Id $daemon.Id -Force
        [void]$daemon.WaitForExit(3000)
    }
    $form.Close()
    $form.Dispose()
    [void][SemanticOracle]::SetCursorPos($before.X, $before.Y)
    $env:CLICKLESS_SEMANTIC_HOTKEY = $oldHotkey
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = $oldFixture
    $env:CLICKLESS_SETTINGS_UI = $oldUi
    [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi)
    Remove-Item -LiteralPath $fixtureDir -Recurse -Force
}

param(
    [Parameter(Mandatory=$true)][ValidateSet('native','edge')][string]$Mode,
    [Parameter(Mandatory=$true)][string]$Directory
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
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr h);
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
    if ([FixtureWindow]::GetForegroundWindow() -eq $Window) {
        # Publish atomically; the reader never sees a partial numeric value.
        $temporary = $ready + '.tmp'
        [IO.File]::WriteAllText($temporary, $Window.ToInt64().ToString())
        Move-Item -LiteralPath $temporary -Destination $ready -Force
        return $true
    }
    return $false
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
    if (-not (Test-Path -LiteralPath $ready)) { throw 'Native fixture did not obtain foreground' }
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
</head><body><button>Fixture action</button><a href="#target"><span><img alt="" width="16" height="16" src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7">Nested fixture link</span></a>
<label>Protected fixture <input type="password" value="FakeSecret#99"></label>
<aside><p>Sidebar</p><div style="height:480px">Scroll fixture</div></aside>
<main id="target"><button onclick="this.style.marginLeft='50px'">Move fixture</button><div style="height:600px">Main scroll fixture</div></main>
</body></html>
"@ | Set-Content -LiteralPath $html -Encoding UTF8
$url = ([uri]$html).AbsoluteUri
$arguments = @('--force-renderer-accessibility', '--no-first-run', '--no-default-browser-check',
    "--user-data-dir=`"$profile`"", '--window-size=1280,800', "`"$url`"")
$launcher = Start-Process -FilePath $edge -ArgumentList $arguments -PassThru
$window = [IntPtr]::Zero
try {
    $end = [DateTime]::UtcNow.AddSeconds(30)
    while ([DateTime]::UtcNow -lt $end) {
        $window = [FixtureWindow]::Find($token)
        if ($window -ne [IntPtr]::Zero -and (Publish-Window $window)) { break }
        Start-Sleep -Milliseconds 100
    }
    if (-not (Test-Path -LiteralPath $ready)) {
        throw 'Edge fixture window missing or foreground activation refused'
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

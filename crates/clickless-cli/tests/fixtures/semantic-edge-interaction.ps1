param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Edge interaction requires isolated GitHub Actions desktop' }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($oldDpi -eq [IntPtr]::Zero) { throw 'Physical DPI unavailable' }
$dir = Join-Path $env:RUNNER_TEMP ('clickless-edge-oracle-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dir, $Evidence -Force | Out-Null
$oldCursor = [SemanticOracle]::Cursor()
$oldHotkey = $env:CLICKLESS_SEMANTIC_HOTKEY
$oldInput = $env:CLICKLESS_SEMANTIC_TEST_INPUT
$oldLocal = $env:LOCALAPPDATA
$oldDialog = $env:CLICKLESS_NO_DIALOG
$local = Join-Path $dir 'local'
New-Item -ItemType Directory -Path $local -Force | Out-Null
$nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
$fixture = $null
$daemon = $null
$hwnd = [IntPtr]::Zero
$oracle = $null
$overlay = 'Clickless semantic overlay'
$glyphs = @{
    a = @(0,14,1,15,17,15,0)
    s = @(0,15,16,14,1,30,0)
    d = @(1,1,13,19,17,15,0)
    f = @(6,9,8,28,8,8,8)
    g = @(0,15,17,15,1,17,14)
    h = @(16,16,22,25,17,17,0)
    j = @(2,0,6,2,2,18,12)
    k = @(16,16,18,20,24,20,18)
    l = @(12,4,4,4,4,14,0)
}
function Until([string]$description, [int]$ms, [scriptblock]$predicate) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $predicate) { return }
        if ($fixture -and $fixture.HasExited) { throw "Edge fixture exited during $description" }
        if ($daemon -and $daemon.HasExited) { throw "Daemon exited during $description" }
        Start-Sleep -Milliseconds 20
    } while ($clock.ElapsedMilliseconds -lt $ms)
    throw "Timed out: $description"
}
function Assert-Scoped {
    if ([SemanticOracle]::GetForegroundWindow() -ne $hwnd) { throw 'Edge fixture lost foreground' }
    if (-not [SemanticOracle]::Title($hwnd).Contains($oracle.title)) { throw 'Edge fixture title/click counter changed' }
}
function Capture-Button {
    Assert-Scoped
    $bmp = New-Object Drawing.Bitmap($oracle.width, $oracle.height)
    $g = [Drawing.Graphics]::FromImage($bmp)
    try {
        $dc = $g.GetHdc()
        try { [SemanticOracle]::Capture($dc, $oracle.left, $oracle.top, $oracle.width, $oracle.height) }
        finally { $g.ReleaseHdc($dc) }
        Assert-Scoped
    } finally { $g.Dispose() }
    return $bmp
}
function Read-Code($bmp) {
    # The isolated button's top-left is the first collision-free anchor.
    # Do not accept a status-strip label, hidden overlay or inferred target.
    $p = $bmp.GetPixel(3, 3)
    if ($p.R -ne 24 -or $p.G -ne 28 -or $p.B -ne 38) { return $null }
    $matches = @()
    for ($n = 1; $n -le 3; $n++) {
        $code = ''
        $x0 = 32 - [int][Math]::Floor((6 * $n - 1) * 3 / 2)
        for ($i = 0; $i -lt $n; $i++) {
            $bits = @()
            for ($row = 0; $row -lt 7; $row++) {
                $value = 0
                for ($col = 0; $col -lt 5; $col++) {
                    $pixel = $bmp.GetPixel(($x0 + 18*$i + 3*$col), (9 + 3*$row))
                    $value = $value -shl 1
                    if ($pixel.R -gt 220 -and $pixel.G -gt 220 -and $pixel.B -gt 220) { $value++ }
                }
                $bits += $value
            }
            $keys = @($glyphs.Keys | Where-Object { ($glyphs[$_] -join ',') -eq ($bits -join ',') })
            if ($keys.Count -ne 1) { break }
            $code += $keys[0]
        }
        if ($code.Length -eq $n) { $matches += $code }
    }
    if ($matches.Count -eq 1) { return $matches[0] }
    return $null
}
function Read-VisibleCode {
    if (-not [SemanticOracle]::VisibleOverlay($overlay, [uint32]$daemon.Id)) { return $null }
    $bmp = Capture-Button
    try { return (Read-Code $bmp) } finally { $bmp.Dispose() }
}
function Save-Button([string]$name) {
    $bmp = Capture-Button
    try { $bmp.Save((Join-Path $Evidence $name), [Drawing.Imaging.ImageFormat]::Png) }
    finally { $bmp.Dispose() }
}
try {
    $script = Join-Path $PSScriptRoot 'semantic-desktop.ps1'
    $fixture = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList @(
        '-NoProfile', '-NonInteractive', '-Mta', '-File', ('"' + $script + '"'),
        '-Mode', 'edge-interaction', '-Directory', ('"' + $dir + '"')
    ) -WindowStyle Hidden -PassThru
    Until 'Edge independent oracle' 30000 { Test-Path -LiteralPath (Join-Path $dir 'oracle.json') }
    $hwnd = [IntPtr][long](Get-Content -LiteralPath (Join-Path $dir 'ready') -Raw)
    $oracle = Get-Content -LiteralPath (Join-Path $dir 'oracle.json') -Raw | ConvertFrom-Json
    if ($oracle.width -lt 64 -or $oracle.height -lt 36) { throw 'Edge fixture button too small' }
    $env:CLICKLESS_SEMANTIC_HOTKEY = 'F8'
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($hwnd.ToInt64()):$nonce"
    $env:LOCALAPPDATA = $local
    $env:CLICKLESS_NO_DIALOG = '1'
    $config = Join-Path $dir 'config.toml'
    [IO.File]::WriteAllText($config, '')
    $daemon = Start-Process -FilePath $Executable -ArgumentList @('--no-tray','--config',('"' + $config + '"')) -PassThru
    Until 'Edge daemon startup' 10000 { [SemanticOracle]::OwnsWindow('Clickless grid overlay', [uint32]$daemon.Id) }
    [void][SemanticOracle]::SetForegroundWindow($hwnd)
    Until 'Edge fixture foreground' 3000 { [SemanticOracle]::GetForegroundWindow() -eq $hwnd }
    Start-Sleep -Milliseconds 700
    Assert-Scoped
    $startX = $oracle.left + 2
    $startY = $oracle.top + $oracle.height - 2
    if (-not [SemanticOracle]::SetCursorPos($startX,$startY)) { throw 'Cannot set Edge start cursor' }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    [SemanticOracle]::Key($hwnd, 0x77, $nonce)
    $script:code = $null
    Until 'visible Edge button label' 2000 {
        $script:code = Read-VisibleCode
        -not [string]::IsNullOrEmpty($script:code)
    }
    $activationMs = $watch.ElapsedMilliseconds
    $p = [SemanticOracle]::Cursor()
    if ($p.X -ne $startX -or $p.Y -ne $startY) { throw 'Edge activation moved cursor' }
    Save-Button 'edge-visible-label.png'
    $watch.Restart()
    for ($i = 0; $i -lt $code.Length; $i++) {
        Assert-Scoped
        [SemanticOracle]::Key($hwnd, [byte][char]([string]$code[$i]).ToUpperInvariant(), $nonce)
        if ($i -lt $code.Length - 1) {
            Start-Sleep -Milliseconds 150
            if ((Read-VisibleCode) -ne $code) { throw 'Edge prefix lost target label' }
            $p = [SemanticOracle]::Cursor()
            if ($p.X -ne $startX -or $p.Y -ne $startY) { throw 'Edge prefix moved cursor' }
        }
    }
    Until 'Edge exact provider point' 1500 {
        $p = [SemanticOracle]::Cursor()
        $p.X -eq $oracle.x -and $p.Y -eq $oracle.y
    }
    $selectionMs = $watch.ElapsedMilliseconds
    Start-Sleep -Milliseconds 250
    Assert-Scoped
    if ([SemanticOracle]::VisibleOverlay($overlay, [uint32]$daemon.Id)) { throw 'Edge overlay remains visible' }
    Save-Button 'edge-after-move.png'
    @{
        actual_visible_label = $code
        exact_provider_point = $true
        click_count = 0
        foreground_unchanged = $true
        activation_to_visible_ms = $activationMs
        label_entry_to_move_ms = $selectionMs
        sample_count = 1
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'edge-result.json')
} catch {
    @{ error = $_.Exception.Message } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'edge-failure.json')
    if ($oracle -and [SemanticOracle]::GetForegroundWindow() -eq $hwnd) {
        try { Save-Button 'edge-failure.png' } catch { Write-Warning 'Edge failure screenshot unavailable' }
    }
    throw
} finally {
    if ($daemon -and -not $daemon.HasExited) {
        Stop-Process -Id $daemon.Id -Force
        [void]$daemon.WaitForExit(3000)
    }
    $env:CLICKLESS_SEMANTIC_HOTKEY = $oldHotkey
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = $oldInput
    $env:LOCALAPPDATA = $oldLocal
    $env:CLICKLESS_NO_DIALOG = $oldDialog
    $log = Join-Path $local 'clickless\clickless.log'
    if (Test-Path -LiteralPath $log) {
        Copy-Item -LiteralPath $log -Destination (Join-Path $Evidence 'edge-daemon.log')
        Get-Content -LiteralPath $log
    }
    if ($fixture -and -not $fixture.HasExited) {
        New-Item -ItemType File -Path (Join-Path $dir 'stop') -Force | Out-Null
        if (-not $fixture.WaitForExit(5000)) {
            Stop-Process -Id $fixture.Id -Force
            throw 'Edge fixture failed bounded teardown'
        }
    }
    [void][SemanticOracle]::SetCursorPos($oldCursor.X,$oldCursor.Y)
    [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi)
    Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}

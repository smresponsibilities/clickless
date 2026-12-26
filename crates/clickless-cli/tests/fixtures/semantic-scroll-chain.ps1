param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Scroll chain requires an isolated CI desktop' }
Add-Type -AssemblyName System.Drawing
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-scroll-receipt.ps1')
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($oldDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical-pixel fixture DPI' }
$directory = Join-Path $env:RUNNER_TEMP ('clickless-scroll-chain-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $directory, $Evidence -Force | Out-Null
$fixture = $null
$daemon = $null
$hwnd = [IntPtr]::Zero
$log = $null
$script:latestStage = 'start'
$script:starterOverlayObserved = $false
$savedCursor = [SemanticOracle]::Cursor()
$nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
$savedEnv = @{}
foreach ($name in @('CLICKLESS_SEMANTIC_HOTKEY','CLICKLESS_SEMANTIC_TEST_INPUT','LOCALAPPDATA','CLICKLESS_NO_DIALOG')) {
    $savedEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
}
function Wait-For([string]$description, [int]$milliseconds, [scriptblock]$test) {
    $script:latestStage = $description
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $test) { return }
        if ($fixture -and $fixture.HasExited) { throw "Fixture exited before $description" }
        if ($daemon -and $daemon.HasExited) { throw "Daemon exited before $description" }
        Start-Sleep -Milliseconds 25
    } while ($watch.ElapsedMilliseconds -lt $milliseconds)
    throw "Timed out: $description"
}
function Read-Numbers([string]$name, [int]$count) {
    $sample = [SemanticScrollReceipt]::Read((Join-Path $directory $name))
    if ($null -eq $sample) { return }
    $parts = $sample.Split(' ')
    if ($parts.Count -ne $count) { throw 'Invalid WPF snapshot shape' }
    $parts | ForEach-Object {
        if ($_ -cnotmatch '^-?[0-9]+$') { throw 'Invalid WPF snapshot value' }
        [int]$_
    }
}
function Assert-Foreground {
    if ([SemanticOracle]::GetForegroundWindow() -ne $hwnd) { throw 'Native scroll WPF window lost foreground' }
}
function Send-Key([byte]$vk) {
    Assert-Foreground
    [SemanticOracle]::Key($hwnd, $vk, $nonce)
}
function Overlay-Visible {
    [SemanticOracle]::VisibleOverlay('Clickless semantic overlay', [uint32]$daemon.Id)
}
function Badge-Painted([int]$x, [int]$y, [string]$screenshot = '', [switch]$Starter) {
    Assert-Foreground
    if (-not (Overlay-Visible)) { return $false }
    if ($Starter) { $script:starterOverlayObserved = $true }
    $bitmap = New-Object Drawing.Bitmap(64, 36)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc = $graphics.GetHdc()
        try { [SemanticOracle]::Capture($dc, $x, $y, 64, 36) }
        finally { $graphics.ReleaseHdc($dc) }
        Assert-Foreground
        $label = Read-SemanticPaintedBadge $bitmap 0 0
        if (-not $label) { return $false }
        if ($screenshot.Length -gt 0) {
            $bitmap.Save((Join-Path $Evidence $screenshot), [Drawing.Imaging.ImageFormat]::Png)
        }
        return $true
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}
function Inner-Focused([string]$screenshot = '') {
    Assert-Foreground
    if (-not (Overlay-Visible)) { return $false }
    $bitmap = New-Object Drawing.Bitmap(64, 36)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc = $graphics.GetHdc()
        try { [SemanticOracle]::Capture($dc, $before[0], $before[1], 64, 36) }
        finally { $graphics.ReleaseHdc($dc) }
        Assert-Foreground
        $pixel = $bitmap.GetPixel(2, 2)
        $active = ($pixel.R -ge 252 -and [Math]::Abs([int]$pixel.G - 196) -le 3 -and
                  [Math]::Abs([int]$pixel.B - 64) -le 3)
        if ($active -and $screenshot.Length -gt 0) {
            $bitmap.Save((Join-Path $Evidence $screenshot), [Drawing.Imaging.ImageFormat]::Png)
        }
        return $active
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}
function Paint-Count {
    @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: labels presented').Count
}
function Focus-InnerByTab {
    for ($step=0; $step -lt 6 -and -not (Inner-Focused); $step++) {
        $paint = Paint-Count
        Send-Key 0x09
        Wait-For 'fresh presentation after region Tab' 1500 { (Paint-Count) -gt $paint }
    }
    if (-not (Inner-Focused)) { throw 'Tab could not reach the independently positioned inner scroll badge' }
}
function Assert-Offsets([int]$inner) {
    $now = @(Read-Numbers 'scroll-oracle' 8)
    if ($now.Count -ne 8 -or $now[4] -ne $inner -or $now[5] -ne $before[5] -or $now[6] -ne $before[6]) {
        throw 'Offsets changed without a new explicit selection, or an unrelated region scrolled'
    }
    $start = @(Read-Numbers 'scroll-starter-oracle' 3)
    $point = [SemanticOracle]::Cursor()
    if ($start.Count -ne 3 -or $start[2] -ne 0 -or $point.X -ne $cursor.X -or $point.Y -ne $cursor.Y) {
        throw 'Semantic scroll unexpectedly moved the cursor or clicked'
    }
}
try {
    $fixtureScript = Join-Path $PSScriptRoot 'semantic-desktop.ps1'
    $fixture = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList @(
        '-NoProfile', '-Sta', '-File', ('"' + $fixtureScript + '"'), '-Mode', 'native-scroll',
        '-Directory', ('"' + $directory + '"')
    ) -WindowStyle Hidden -PassThru
    Wait-For 'independently observed WPF window and offsets' 15000 {
        (Test-Path -LiteralPath (Join-Path $directory 'ready')) -and
            @(Read-Numbers 'scroll-oracle' 8).Count -eq 8 -and
            @(Read-Numbers 'scroll-starter-oracle' 3).Count -eq 3
    }
    $hwnd = [IntPtr]([long](Get-Content -LiteralPath (Join-Path $directory 'ready') -Raw))
    Assert-Foreground
    $before = @(Read-Numbers 'scroll-oracle' 8)
    $starter = @(Read-Numbers 'scroll-starter-oracle' 3)
    if ($before[4] -ne 0 -or $before[5] -ne 0 -or $before[6] -ne 0 -or $before[7] -le 0 -or $starter[2] -ne 0) {
        throw 'WPF fixture offsets or click count did not start at baseline'
    }
    if (-not [SemanticOracle]::SetCursorPos(($starter[0]+90), ($starter[1]+12))) { throw 'Cannot establish test cursor' }
    $cursor = [SemanticOracle]::Cursor()
    $local = Join-Path $directory 'isolated-local'
    New-Item -ItemType Directory -Path $local -Force | Out-Null
    Remove-Item Env:CLICKLESS_SEMANTIC_HOTKEY -ErrorAction SilentlyContinue
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($hwnd.ToInt64()):$nonce"
    $env:CLICKLESS_NO_DIALOG = '1'
    $env:LOCALAPPDATA = $local
    $config = Join-Path $directory 'config.toml'
    [IO.File]::WriteAllText($config, 'semantic_hotkey = "F8"')
    $daemon = Start-Process -FilePath $Executable -ArgumentList @('--no-tray', '--config', ('"' + $config + '"')) -PassThru
    $log = Join-Path $local 'clickless\clickless.log'
    function Has-Marker([string]$marker) {
        (Test-Path -LiteralPath $log) -and (Select-String -LiteralPath $log -SimpleMatch $marker -Quiet)
    }
    Wait-For 'authenticated daemon worker prepared' 10000 { Has-Marker 'semantic fixture: worker prepared' }
    Send-Key 0x77
    Wait-For 'starter badge from real Move hints' 2000 {
        # WPF scrollbars expose their own buttons; the starter's visible
        # label need not be a. The starter is never selected.
        Badge-Painted $starter[0] $starter[1] -Starter
    }
    Send-Key 0x75
    Wait-For 'first directly visible inner scroll badge' 2000 {
        (Has-Marker 'semantic fixture: new scroll labels presented step=0') -and
            (Badge-Painted $before[0] $before[1])
    }
    Focus-InnerByTab
    Send-Key 0x0d
    Start-Sleep -Milliseconds 125
    Assert-Offsets 0
    if (-not (Inner-Focused)) { throw 'Enter without direction discarded the visible selection' }
    [SemanticOracle]::ShiftTab($hwnd, $nonce)
    Wait-For 'Shift+Tab left the inner region without invoking it' 1500 { -not (Inner-Focused) }
    Assert-Offsets 0
    Send-Key 0x09
    Wait-For 'forward Tab returns to the same visibly painted inner region' 1500 { Inner-Focused }
    # "Up" at native offset zero and "Left" for this vertical-only
    # ScrollViewer must prove no dispatch and paint a fresh board in the
    # same activation. The fixture never substitutes a simulated offset.
    foreach ($blocked in @(
        @{ Key = 0x26; Reason = 'region edge' }
        @{ Key = 0x25; Reason = 'axis unavailable' }
    )) {
        $paints = Paint-Count
        Send-Key ([byte]$blocked.Key)
        Wait-For 'new directional presentation before blocked attempt' 1500 { (Paint-Count) -gt $paints }
        if (-not (Inner-Focused)) { throw 'Direction changed the visible scroll target' }
        Assert-Offsets 0
        Send-Key 0x0d
        $reason = "semantic fixture: scroll blocked before dispatch: $($blocked.Reason)"
        Wait-For "no-dispatch receipt with fresh unarmed badges: $($blocked.Reason)" 2000 {
            (Has-Marker $reason) -and (Badge-Painted $before[0] $before[1]) -and -not (Inner-Focused)
        }
        Assert-Offsets 0
        Send-Key 0x0d
        Start-Sleep -Milliseconds 125
        Assert-Offsets 0
        Focus-InnerByTab
    }
    Send-Key 0x28
    Start-Sleep -Milliseconds 125
    Assert-Offsets 0
    if (-not (Inner-Focused)) { throw 'Recovery did not retain the newly selected inner badge' }
    Send-Key 0x0d
    Wait-For 'one real inner scroll and a fresh second-generation badge' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        $now.Count -eq 8 -and $now[4] -gt 0 -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=1') -and
            (Inner-Focused 'scroll-chain-step1.png')
    }
    $first = @(Read-Numbers 'scroll-oracle' 8)
    Start-Sleep -Milliseconds 250
    Assert-Offsets $first[4]
    # The bounded WPF fixture's same region is unaffected by the first
    # scroll. It must keep the fresh highlight, not reach it with Tab again.
    if (-not (Inner-Focused)) { throw 'Verified inner region did not retain keyboard focus after scrolling' }
    Send-Key 0x74
    Start-Sleep -Milliseconds 125
    Assert-Offsets $first[4]
    if (-not (Inner-Focused)) { throw 'Direction changed a freshly verified scroll highlight' }
    Send-Key 0x0d
    Wait-For 'explicit second effect and another fresh badge' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        $now.Count -eq 8 -and $now[4] -gt $first[4] -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=2') -and
            (Inner-Focused 'scroll-chain-step2.png')
    }
    $second = @(Read-Numbers 'scroll-oracle' 8)
    if ([Math]::Abs(2 * ($second[4] - $first[4]) - $before[7]) -gt 3) {
        throw 'Second explicit scroll did not move half the independent viewport'
    }
    Assert-Offsets $second[4]
    if (-not (Inner-Focused)) { throw 'Second verified refresh lost the unchanged inner region' }
    Send-Key 0x0d
    Wait-For 'third explicit effect, real geometry change and a newly painted board' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        $now.Count -eq 8 -and $now[4] -gt $second[4] -and $now[0] -eq $before[0] -and
            $now[1] -eq $before[1] -and $now[2] -gt $before[2] -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=3') -and
            ((Inner-Focused 'scroll-chain-step3-changed-region.png') -or
                (Badge-Painted $before[0] $before[1] 'scroll-chain-step3-changed-region.png'))
    }
    $changed = @(Read-Numbers 'scroll-oracle' 8)
    Assert-Offsets $changed[4]
    # If geometry changed before discovery the highlight must be dropped;
    # if it raced after paint, the independent live action guard must refuse.
    $changedUnhighlighted = -not (Inner-Focused)
    Send-Key 0x0d
    if (-not $changedUnhighlighted) {
        Wait-For 'late geometry change retired stale scroll highlight' 1500 {
            Has-Marker 'semantic session cancelled: Native scroll region geometry changed'
        }
    }
    Start-Sleep -Milliseconds 250
    Assert-Offsets $changed[4]
    if (-not $changedUnhighlighted) {
        Wait-For 'stale-safe rejection notice closes' 3000 { -not (Overlay-Visible) }
        # Reopen a separate Move board for the Escape test; the three
        # scrolling steps and stale refusal still used only one activation.
        Send-Key 0x77
        Wait-For 'fresh Move board before independent Escape check' 2000 {
            Badge-Painted $starter[0] $starter[1]
        }
    }
    Send-Key 0x1b
    Wait-For 'Escape hides the scroll chain' 1500 { -not (Overlay-Visible) }
    Send-Key 0x44
    Start-Sleep -Milliseconds 250
    Assert-Offsets $changed[4]
    @{
        single_activation = $true
        first_offset = $first[4]
        second_offset = $second[4]
        independent_viewport = $before[7]
        outer_offset = $second[5]
        sibling_offset = $second[6]
        keyboard_forward_and_reverse_focus_without_output = $true
        region_edge_and_unavailable_axis_confirmed_no_dispatch = $true
        fresh_direction_and_selection_recovered_without_reactivation = $true
        enter_before_direction_had_no_effect = $true
        fresh_inner_continuation_observed = $true
        both_unchanged_refreshes_kept_verified_inner_highlight = $true
        changed_region_unhighlighted_on_paint = $changedUnhighlighted
        changed_region_never_scrolled_by_stale_enter = $true
        changed_region_offset = $changed[4]
        two_separate_enters_verified_on_fresh_painted_inner_badges = $true
        escape_closed_chain = $true
        unchanged_cursor_and_zero_clicks = $true
        starter_opaque_badge_observed = $script:starterOverlayObserved
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'scroll-chain-result.json')
} catch {
    @{
        stop_stage = $script:latestStage
        starter_overlay_observed = $script:starterOverlayObserved
        foreground_matches_fixture = ($hwnd -ne [IntPtr]::Zero -and [SemanticOracle]::GetForegroundWindow() -eq $hwnd)
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'scroll-chain-failure.json')
    throw
} finally {
    if ($log -and (Test-Path -LiteralPath $log)) {
        Copy-Item -LiteralPath $log -Destination (Join-Path $Evidence 'scroll-chain-daemon.log') -ErrorAction SilentlyContinue
    }
    [IO.File]::WriteAllText((Join-Path $directory 'stop'), 'stop')
    foreach ($process in @($daemon, $fixture)) {
        if ($process) {
            if (-not $process.WaitForExit(1500)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
            $process.Dispose()
        }
    }
    foreach ($name in $savedEnv.Keys) {
        [Environment]::SetEnvironmentVariable($name, $savedEnv[$name], 'Process')
    }
    [void][SemanticOracle]::SetCursorPos($savedCursor.X, $savedCursor.Y)
    [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi)
}

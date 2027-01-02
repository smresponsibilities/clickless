param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence,
    [switch]$ParityOnly,
    [switch]$MixedDpiOnly,
    [switch]$DiscoverOnly,
    [switch]$ClickFollowOnly,
    [switch]$DirectSearchOnly,
    [switch]$ActivationBypassOnly,
    [switch]$SearchFirstOnly,
    [switch]$DoubleClickOnly,
    [switch]$ControlClickOnly,
    [switch]$ShiftClickOnly,
    [switch]$AltClickOnly,
    [string]$ExpectedSha,
    [string]$ExpectedPrHead
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Interaction fixture requires an isolated GitHub Actions desktop' }
$selectedLanes = @($ParityOnly, $MixedDpiOnly, $ClickFollowOnly, $DiscoverOnly, $DirectSearchOnly, $DoubleClickOnly, $ControlClickOnly, $ShiftClickOnly, $AltClickOnly, $ActivationBypassOnly, $SearchFirstOnly) |
    Where-Object { $_.IsPresent }
if (@($selectedLanes).Count -gt 1) {
    throw 'Choose one isolated interaction lane'
}
if ($MixedDpiOnly -or $DiscoverOnly -or $DirectSearchOnly -or $DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly -or $ActivationBypassOnly -or $SearchFirstOnly) {
    if ($ExpectedSha -cnotmatch '^[a-f0-9]{40}$') { throw 'Selected lane requires the exact checkout SHA' }
    $repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
    $actualSha = git -C $repo rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $actualSha -cne $ExpectedSha) { throw 'Selected lane checkout does not match expected SHA' }
    $dirty = git -C $repo status --porcelain=v1 --untracked-files=no
    if ($LASTEXITCODE -ne 0 -or $dirty) { throw 'Selected lane requires an unchanged tracked checkout' }
    if ($DiscoverOnly -or $ActivationBypassOnly -or $SearchFirstOnly) {
        $discoverTree = git --no-replace-objects -C $repo rev-parse 'HEAD^{tree}'
        if ($LASTEXITCODE -ne 0 -or $discoverTree -cnotmatch '^[a-f0-9]{40}$') {
            throw 'Cannot identify the native Discover checkout tree'
        }
        $discoverPrHead = $null
        if ($env:GITHUB_EVENT_NAME -ceq 'pull_request') {
            if ($ExpectedPrHead -cnotmatch '^[a-f0-9]{40}$') { throw 'Discover requires the event PR head' }
            # Read the raw commit header; shallow checkout can omit the ancestors.
            $commit = git --no-replace-objects -C $repo cat-file -p HEAD
            if ($LASTEXITCODE -ne 0) { throw 'Cannot read the Discover merge commit' }
            $parents = @()
            foreach ($line in $commit) {
                if ($line -eq '') { break }
                if ($line -cmatch '^parent ([a-f0-9]{40})$') { $parents += $Matches[1] }
            }
            if ($parents.Count -ne 2 -or $parents[1] -cne $ExpectedPrHead -or
                $actualSha -ceq $ExpectedPrHead) {
                throw 'Discover checkout is not a test merge of the event PR head'
            }
            $discoverPrHead = $parents[1]
        } elseif ($ExpectedPrHead) {
            throw 'Discover cannot attribute a non-PR checkout to a PR head'
        }
    }
}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-fixture-host.ps1')
. (Join-Path $PSScriptRoot 'semantic-discover-evidence.ps1')
if ($DiscoverOnly) { . (Join-Path $PSScriptRoot 'semantic-discover-benchmark.ps1') }
if ($DoubleClickOnly) { . (Join-Path $PSScriptRoot 'semantic-double-click.ps1') }
if ($ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly) { . (Join-Path $PSScriptRoot 'semantic-control-click.ps1') }
. (Join-Path $PSScriptRoot 'semantic-dpi-evidence.ps1')
. (Join-Path $PSScriptRoot 'semantic-window-evidence.ps1')
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($oldDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical-pixel fixture DPI' }
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$fixtureDir = Join-Path $env:RUNNER_TEMP ('clickless-semantic-oracle-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixtureDir | Out-Null
$config = Join-Path $fixtureDir 'config.toml'
# Exercise persisted activation rather than the developer override.
$activationChoice = if ($SearchFirstOnly) { 'F8-search' } elseif ($DirectSearchOnly -or $ActivationBypassOnly) {
    'F8-hints-F9-search'
} else { 'F8' }
$fixtureConfigText = 'semantic_hotkey = "' + $activationChoice + '"'
if ($ShiftClickOnly) { $fixtureConfigText += "`n[settings]`nshift_tap_grid = true`n" }
[IO.File]::WriteAllText($config, $fixtureConfigText)
$nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
$form = $null
$button = $null
$daemon = $null
$before = [SemanticOracle]::Cursor()
$oldHotkey = $env:CLICKLESS_SEMANTIC_HOTKEY
$oldFixture = $env:CLICKLESS_SEMANTIC_TEST_INPUT
$oldFault = $env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE
$faultFile = Join-Path $fixtureDir 'one-shot-fault.txt'
$oldUi = $env:CLICKLESS_SETTINGS_UI
$oldLocal = $env:LOCALAPPDATA
$oldDialog = $env:CLICKLESS_NO_DIALOG
$isolatedLocal = Join-Path $fixtureDir 'local'
New-Item -ItemType Directory -Path $isolatedLocal -Force | Out-Null
$script:overlayObserved = $false
$script:labelPolls = 0
$script:resourceStressActive = $false
$script:nativeFocus = $null
$labelTitle = 'Clickless semantic overlay'
function Pump([int]$milliseconds) {
    # Only the auxiliary focus-loss window lives on this thread.
    # The main WinForms provider has its own Application.Run STA loop.
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        [Windows.Forms.Application]::DoEvents()
        $remaining = $milliseconds - $watch.ElapsedMilliseconds
        if ($remaining -le 0) { break }
        [SemanticOracle]::WaitForMessages([uint32]$remaining)
    } while ($watch.ElapsedMilliseconds -lt $milliseconds)
    [Windows.Forms.Application]::DoEvents()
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
function Invoke-WithForeignForeground([scriptblock]$observe) {
    Assert-Foreground
    $interrupt = New-Object Windows.Forms.Form
    $interrupt.Text = 'Synthetic foreground interruption'
    $interrupt.ShowInTaskbar = $false
    try {
        $interrupt.Show()
        $interrupt.Activate()
        [void][SemanticOracle]::SetForegroundWindow($interrupt.Handle)
        Until 'independently observed different foreground HWND' 1500 {
            [SemanticOracle]::GetForegroundWindow() -eq $interrupt.Handle
        }
        & $observe $interrupt.Handle
    } finally { $interrupt.Close(); $interrupt.Dispose() }
    $form.Activate()
    [void][SemanticOracle]::SetForegroundWindow($form.Handle)
    Until 'known fixture foreground returned' 1500 { [SemanticOracle]::GetForegroundWindow() -eq $form.Handle }
}
function Foreground-CancellationCount {
    @(Select-String -LiteralPath $readyLog -Pattern '^semantic session cancelled: (Foreground scope changed|Foreground window unavailable|Daemon scope changed)$').Count
}
function Focus-DeliveryCount {
    @(Select-String -LiteralPath $readyLog -Pattern '^semantic fixture: (exact focus receipt accepted|terminal native-child focus delivery observed)$').Count
}
function Save-NativeFocusEvidence {
    if (-not $script:nativeFocus) { return }
    $script:nativeFocus.os_focus_at_receipt = [SemanticOracle]::FixtureKeyboardFocus($form.Handle, $field.Handle, [uint32]$PID)
    $script:nativeFocus.field_got_focus_delta = $field.GotFocusCount - $script:nativeFocus.field_got_focus_before
    $script:nativeFocus.field_mouse_down = $field.MouseDownCount
    if (Test-Path -LiteralPath $readyLog) {
        $pattern = '^worker request rejected: Native focus (before dispatch|after readback): (no foreground window|foreground window changed|foreground revision changed)$'
        $failure = Select-String -LiteralPath $readyLog -Pattern $pattern | Select-Object -Last 1
        if ($failure) {
            $script:nativeFocus.worker_focus_phase = $failure.Matches[0].Groups[1].Value
            $script:nativeFocus.worker_focus_reason = $failure.Matches[0].Groups[2].Value
        }
        $completion = Select-String -LiteralPath $readyLog -Pattern '^semantic focus completion: (unchanged|exact-window|exact-window-other-generator|invalid-interval|missing-entry|window-unavailable|different-window|different-window-native-hit|different-window-same-thread|different-window-same-process|different-window-foreign-process|invalid-window-event|owner-unavailable|owner-changed)$' | Select-Object -Last 1
        if ($completion) { $script:nativeFocus.worker_focus_notification = $completion.Matches[0].Groups[1].Value }
        $script:nativeFocus.worker_receipt_accepted = [bool](Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: exact focus receipt accepted' -Quiet)
        $script:nativeFocus.terminal_delivery_observed = [bool](Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: terminal native-child focus delivery observed' -Quiet)
        $script:nativeFocus.deliveries = Focus-DeliveryCount
    }
    $script:nativeFocus | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'native-focus-result.json')
}
function Assert-Foreground {
    if ([SemanticOracle]::GetForegroundWindow() -ne $form.Handle) {
        throw 'Fixture lost foreground; no further synthetic input permitted'
    }
}
function Assert-CursorPosition([int]$x, [int]$y) {
    $point = [SemanticOracle]::Cursor()
    if ($point.X -ne $x -or $point.Y -ne $y) {
        throw "Unexpected cursor position: $($point.X),$($point.Y), expected $x,$y"
    }
}
function Assert-Cursor([int]$x, [int]$y) {
    Assert-CursorPosition $x $y
    if ($form.ClickCount -ne 0) { throw 'Semantic selection clicked the fixture' }
}
function Capture-Fixture {
    Assert-Foreground
    $origin = $form.PointToScreen([Drawing.Point]::Empty)
    $bmp = New-Object Drawing.Bitmap($form.ClientSize.Width, $form.ClientSize.Height)
    $graphics = [Drawing.Graphics]::FromImage($bmp)
    try {
        $dc = $graphics.GetHdc()
        try {
            [SemanticOracle]::Capture($dc, $origin.X, $origin.Y, $bmp.Width, $bmp.Height)
        } finally {
            $graphics.ReleaseHdc($dc)
        }
        Assert-Foreground
    } finally {
        $graphics.Dispose()
    }
    return $bmp
}
function Has-Label {
    Assert-Foreground
    if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
    $script:overlayObserved = $true
    $script:labelPolls++
    $bmp = Capture-Fixture
    try {
        if (-not $script:resourceStressActive -and
            ($script:labelPolls -eq 1 -or $script:labelPolls % 5 -eq 0)) {
            $bmp.Save((Join-Path $Evidence ('native-observed-' + $script:labelPolls + '.png')), [Drawing.Imaging.ImageFormat]::Png)
        }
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
# Use independent WinForms geometry and actual composited pixels, never
# the worker's target ids, candidate list or renderer's internal frame.
function Test-BadgePanel($bitmap, $control) {
    $pixel = $bitmap.GetPixel($control.Left + 3, $control.Top + 3)
    return ([Math]::Abs([int]$pixel.R - 24) -le 3 -and
            [Math]::Abs([int]$pixel.G - 28) -le 3 -and
            [Math]::Abs([int]$pixel.B - 38) -le 3)
}
function Test-FocusedBadge($bitmap, $control) {
    # The opaque 4 px amber focus border is painted only around a real badge.
    $pixel = $bitmap.GetPixel($control.Left + 2, $control.Top + 2)
    return ([Math]::Abs([int]$pixel.R - 255) -le 3 -and
            [Math]::Abs([int]$pixel.G - 196) -le 3 -and
            [Math]::Abs([int]$pixel.B - 64) -le 3)
}
function Get-FocusedButton {
    $image = Capture-Fixture
    try {
        $targetFocused = Test-FocusedBadge $image $button
        $otherFocused = Test-FocusedBadge $image $other
        if ($targetFocused -and $otherFocused) { throw 'Search rendered two simultaneous focus borders' }
        if ($targetFocused) { return 'target' }
        if ($otherFocused) { return 'other' }
        return 'neither'
    } finally { $image.Dispose() }
}
function Get-RankedSearchPaint($controls) {
    $visible = [Collections.Generic.List[int]]::new()
    $focused = -1
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        $image = Capture-Fixture
        try {
            for ($entry = 0; $entry -lt $controls.Count; $entry++) {
                $left = $controls[$entry].Left
                $top = $controls[$entry].Top
                $paint = [SemanticOracle]::RankedBadgePaint(
                    $image.GetPixel($left + 3, $top + 3).ToArgb(),
                    $image.GetPixel($left + 57, $top + 3).ToArgb(),
                    $image.GetPixel($left + 3, $top + 30).ToArgb(),
                    $image.GetPixel($left + 7, $top + 7).ToArgb())
                if ($paint -eq 0) { continue }
                $visible.Add($entry)
                if ($paint -eq 2) {
                    if ($focused -ge 0) { throw 'Search painted more than one focus badge' }
                    $focused = $entry
                }
            }
        } finally { $image.Dispose() }
    }
    # Correlate both witnesses from the same frame, never a second repaint.
    return [pscustomobject]@{ visible = $visible.ToArray(); focused = $focused }
}
function Test-DoubleGlyph($bitmap, $control, [string]$code) {
    $glyphs = @{
        l = @(12, 4, 4, 4, 4, 14, 0)
        a = @(0, 14, 1, 15, 17, 15, 0)
        s = @(0, 15, 16, 14, 1, 30, 0)
    }
    for ($letter = 0; $letter -lt 2; $letter++) {
        $rows = $glyphs[[string]$code[$letter]]
        for ($row = 0; $row -lt 7; $row++) {
            for ($col = 0; $col -lt 5; $col++) {
                $pixel = $bitmap.GetPixel(
                    ($control.Left + 17 + 18 * $letter + 3 * $col),
                    ($control.Top + 9 + 3 * $row))
                $lit = $pixel.R -gt 220 -and $pixel.G -gt 220 -and $pixel.B -gt 220
                $dark = $pixel.R -lt 65 -and $pixel.G -lt 65 -and $pixel.B -lt 65
                $expected = ($rows[$row] -band (1 -shl (4 - $col))) -ne 0
                if (($expected -and -not $lit) -or (-not $expected -and -not $dark)) {
                    return $false
                }
            }
        }
    }
    return $true
}
function Has-DenseFrame([bool]$narrowed) {
    Assert-Foreground
    if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
    $bmp = Capture-Fixture
    try {
        for ($i = 0; $i -lt 10; $i++) {
            $expected = (-not $narrowed) -or $i -ge 8
            if ((Test-BadgePanel $bmp $denseControls[$i]) -ne $expected) { return $false }
        }
        return ((Test-DoubleGlyph $bmp $denseControls[8] 'la') -and
                (Test-DoubleGlyph $bmp $denseControls[9] 'ls'))
    } finally { $bmp.Dispose() }
}
# Do not initialize a UIA client on the fixture's UI thread. UIA
# documentation warns that same-process queries on the UI thread can
# stall message dispatch. Query the synthetic control in a separate
# process while continuously pumping the WinForms provider thread.
function Get-IndependentPoint($control, [switch]$IncludeIdentity, [switch]$RequireIntegral) {
    $queryFile = Join-Path $fixtureDir 'query-point.ps1'
    $resultFile = Join-Path $fixtureDir 'query-point.json'
    Remove-Item -LiteralPath $resultFile -Force -ErrorAction SilentlyContinue
    @'
param([long]$Hwnd, [long]$Root, [string]$Result, [switch]$IncludeIdentity)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$rootElement = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Root)
if ($null -eq $rootElement) { throw 'Independent UIA root missing' }
$element = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Hwnd)
$point = New-Object Windows.Point
if (-not $element.TryGetClickablePoint([ref]$point)) {
    throw 'Independent UIA point unavailable'
}
$witness = @{ x = $point.X; y = $point.Y }
if ($IncludeIdentity) {
    $witness.name = $element.Current.Name
    $witness.runtime_id = ($element.GetRuntimeId() -join ',')
}
$witness | ConvertTo-Json | Set-Content -LiteralPath $Result -Encoding UTF8
'@ | Set-Content -LiteralPath $queryFile -Encoding UTF8
    $arguments = @(
        '-NoProfile', '-NonInteractive', '-Mta', '-File', ('"' + $queryFile + '"'),
        '-Hwnd', $control.Handle.ToInt64(), '-Root', $form.Handle.ToInt64(),
        '-Result', ('"' + $resultFile + '"')
    )
    if ($IncludeIdentity) { $arguments += '-IncludeIdentity' }
    $client = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList $arguments -WindowStyle Hidden -PassThru
    try {
        Until 'independent out-of-process UIA point' 10000 { $client.HasExited }
        if ($client.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $resultFile)) {
            throw "Independent UIA client failed: $($client.ExitCode)"
        }
        Assert-Foreground
        $point = Get-Content -LiteralPath $resultFile -Raw | ConvertFrom-Json
        if ($RequireIntegral -and ($point.X -ne [Math]::Truncate($point.X) -or
            $point.Y -ne [Math]::Truncate($point.Y))) {
            throw 'Independent UIA returned a fractional point for an exact native witness'
        }
        if ($IncludeIdentity) { return $point }
        return (New-Object Drawing.Point(
            ([int][Math]::Round($point.x, [MidpointRounding]::AwayFromZero)),
            ([int][Math]::Round($point.y, [MidpointRounding]::AwayFromZero))))
    } finally {
        if (-not $client.HasExited) { Stop-Process -Id $client.Id -Force }
        $client.Dispose()
    }
}
function Get-QuietRankedPoints($controls) {
    Assert-Foreground
    if ($controls.Count -ne 14 -or [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Ranked reference points must be measured before the overlay paints'
    }
    $queryFile = Join-Path $fixtureDir 'ranked-quiet-uia.ps1'
    $requestFile = Join-Path $fixtureDir 'ranked-quiet-request.json'
    $resultFile = Join-Path $fixtureDir 'ranked-quiet-result.json'
    $controls | ForEach-Object { $_.Handle.ToInt64() } |
        ConvertTo-Json | Set-Content -LiteralPath $requestFile -Encoding UTF8
    @'
param([long]$Root, [int]$Owner, [string]$Request, [string]$Result)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$rootElement = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Root)
[long[]]$handles = Get-Content -LiteralPath $Request -Raw | ConvertFrom-Json
if ($null -eq $rootElement -or $rootElement.Current.ProcessId -ne $Owner -or $handles.Count -ne 14) {
    throw 'Quiet ranked fixture root or request did not match'
}
$points = foreach ($hwnd in $handles) {
    $element = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr][long]$hwnd)
    $point = New-Object Windows.Point
    if ($null -eq $element -or $element.Current.ProcessId -ne $Owner -or
        $element.Current.NativeWindowHandle -ne $hwnd -or -not $element.TryGetClickablePoint([ref]$point)) {
        throw 'Quiet ranked fixture point did not match its native button'
    }
    # Compare the native POINT against an actually integral managed
    # witness. Do not round a one-half-pixel provider choice in the oracle.
    if ($point.X -ne [Math]::Truncate($point.X) -or $point.Y -ne [Math]::Truncate($point.Y)) {
        throw 'Quiet ranked provider returned a fractional physical point'
    }
    [pscustomobject]@{ x = [int]$point.X; y = [int]$point.Y }
}
$points | ConvertTo-Json | Set-Content -LiteralPath $Result -Encoding UTF8
'@ | Set-Content -LiteralPath $queryFile -Encoding UTF8
    $arguments = @('-NoProfile', '-NonInteractive', '-Mta', '-File', ('"' + $queryFile + '"'),
        '-Root', $form.Handle.ToInt64(), '-Owner', $PID,
        '-Request', ('"' + $requestFile + '"'), '-Result', ('"' + $resultFile + '"'))
    $client = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList $arguments -WindowStyle Hidden -PassThru
    try {
        Until 'independent unobstructed ranked UIA points' 10000 { $client.HasExited }
        if ($client.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $resultFile)) {
            throw 'Independent ranked UIA point batch failed'
        }
        Assert-Foreground
        if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { throw 'Overlay entered the ranked point baseline' }
        $points = Get-Content -LiteralPath $resultFile -Raw | ConvertFrom-Json
        if ($points.Count -ne $controls.Count) { throw 'Independent ranked point count changed' }
        for ($i = 0; $i -lt $points.Count; $i++) {
            if (-not [SemanticOracle]::ExactFixtureChildHit($form.Handle,$controls[$i].Handle,[uint32]$PID,$points[$i].x,$points[$i].y)) {
                throw 'Quiet ranked UIA point is not the exact owned button'
            }
        }
        return $points
    } finally {
        if (-not $client.HasExited) { Stop-Process -Id $client.Id -Force }
        $client.Dispose()
    }
}
function Save-Fixture([string]$name) {
    $image = Capture-Fixture
    try { $image.Save((Join-Path $Evidence $name), [Drawing.Imaging.ImageFormat]::Png) }
    finally { $image.Dispose() }
}
# Only the explicit mixed-DPI lane invokes these helpers. A single-monitor
# host, two copies of one display, or equal measured DPI cannot pass.
function Set-MixedDpiFixtureAnchor($anchor) {
    Assert-Foreground
    $form.Location = New-Object Drawing.Point($anchor.x, $anchor.y)
    $form.ClientSize = New-Object Drawing.Size($anchor.width, $anchor.height)
    $button.SetBounds(120, 70, 200, 80)
    Until 'owned fixture moved fully onto the planned display' 3000 {
        Assert-Foreground
        $bounds = [SemanticOracle]::OwnedBounds($form.Handle, [uint32]$PID)
        $bounds.Left -ge $anchor.working_x -and $bounds.Top -ge $anchor.working_y -and
            $bounds.Right -le $anchor.working_right -and $bounds.Bottom -le $anchor.working_bottom
    }
    Assert-Foreground
    return [pscustomobject]@{
        anchor = $anchor
        monitor = [SemanticOracle]::OwnedWindowMonitor($form.Handle, [uint32]$PID)
        dpi = [SemanticOracle]::OwnedWindowDpi($form.Handle, [uint32]$PID)
    }
}
function Assert-MixedDpiWitness($target) {
    Assert-Foreground
    if ([SemanticOracle]::OwnedWindowDpi($form.Handle, [uint32]$PID) -ne $target.dpi -or
        [SemanticOracle]::OwnedWindowMonitor($form.Handle, [uint32]$PID) -ne $target.monitor) {
        throw 'Mixed-DPI layout no longer matches the measured fixture witness'
    }
}
function Get-MixedDpiTargetPoint {
    $point = Get-IndependentPoint $button
    $corner = $button.PointToScreen([Drawing.Point]::Empty)
    $extent = New-Object Drawing.Rectangle($corner.X, $corner.Y, $button.Width, $button.Height)
    if (-not $extent.Contains($point.X, $point.Y)) { throw 'UIA point is outside the owned fixture button' }
    return $point
}
function Assert-NoMixedDpiMouseOutput {
    if ($form.ClickCount -ne 0 -or $button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or
        $button.RightDownCount -ne 0 -or $button.RightUpCount -ne 0 -or
        $button.MiddleDownCount -ne 0 -or $button.MiddleUpCount -ne 0) {
        throw 'Mixed-DPI move fixture observed a mouse-button action'
    }
}
function Select-MixedDpiFreshBadge($witness, [string]$imageName) {
    Assert-MixedDpiWitness $witness
    $origin = $form.PointToScreen((New-Object Drawing.Point(30, 35)))
    $expected = Get-MixedDpiTargetPoint
    if ($origin.X -eq $expected.X -and $origin.Y -eq $expected.Y) {
        throw 'Positive cursor control must start away from the target'
    }
    if (-not [SemanticOracle]::SetCursorPos($origin.X, $origin.Y)) { throw 'Cannot position fixture pointer' }
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'fresh synthetic badge shows physical pixels' 2000 { Has-Label }
    Assert-Cursor $origin.X $origin.Y
    Save-Fixture $imageName
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'fresh native move reaches independent UIA point' 1500 {
        Assert-Foreground
        $actual = [SemanticOracle]::Cursor()
        $actual.X -eq $expected.X -and $actual.Y -eq $expected.Y -and
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    Assert-MixedDpiWitness $witness
    Assert-Cursor $expected.X $expected.Y
    Assert-NoMixedDpiMouseOutput
}
function Invoke-MixedDpiFixture {
    $result = [ordered]@{
        schema_version = 1
        commit = $ExpectedSha
        executable_sha256 = $executableHash
        outcome = 'not-run'
        stage = 'mixed-dpi-prerequisite'
        prerequisite_reason = $null
        measured_dpi = @()
        fresh_exact_move_count = 0
        same_window_after_dpi_change = $false
        stale_badge_no_output = $false
        focus_loss_no_output = $false
        zero_mouse_button_output = $false
    }
    $decoy = $null
    try {
        $areas = @([Windows.Forms.Screen]::AllScreens | ForEach-Object { $_.WorkingArea })
        $anchors = @(Get-SemanticDpiAnchors $areas)
        if ($anchors.Count -lt 2) {
            $result.prerequisite_reason = 'fewer-than-two-usable-monitors'
            return
        }
        $samples = @($anchors | ForEach-Object { Set-MixedDpiFixtureAnchor $_ })
        $pair = Get-SemanticMixedDpiPair $samples
        if ($null -eq $pair) {
            $result.prerequisite_reason = 'no-distinct-monitor-dpi-pair'
            return
        }
        $result.outcome = 'failed'
        $result.measured_dpi = @($pair.first.dpi, $pair.second.dpi)
        $sameHandle = $form.Handle
        $result.stage = 'positive-a'
        [void](Set-MixedDpiFixtureAnchor $pair.first.anchor)
        Select-MixedDpiFreshBadge $pair.first 'mixed-dpi-fresh-a.png'
        $result.fresh_exact_move_count++

        $result.stage = 'stale-badge-after-dpi-change'
        $oldPoint = Get-MixedDpiTargetPoint
        $origin = $form.PointToScreen((New-Object Drawing.Point(30, 35)))
        if (-not [SemanticOracle]::SetCursorPos($origin.X, $origin.Y)) { throw 'Cannot reset stale-case pointer' }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'old physical badge was genuinely shown' 2000 { Has-Label }
        Assert-Cursor $origin.X $origin.Y
        [void](Set-MixedDpiFixtureAnchor $pair.second.anchor)
        Assert-MixedDpiWitness $pair.second
        $result.same_window_after_dpi_change = ($form.Handle -eq $sameHandle)
        if (-not $result.same_window_after_dpi_change) { throw 'DPI move replaced the fixture HWND' }
        $newPoint = Get-MixedDpiTargetPoint
        if (($newPoint.X -eq $oldPoint.X -and $newPoint.Y -eq $oldPoint.Y) -or
            ($newPoint.X -eq $origin.X -and $newPoint.Y -eq $origin.Y)) {
            throw 'Stale move oracle must distinguish the two target points and original pointer'
        }
        # Only our same, foreground synthetic window can receive this key.
        # Passing is allowed if the obsolete board already closed safely.
        [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
        Until 'obsolete physical presentation closes' 2000 {
            Assert-Foreground
            Assert-Cursor $origin.X $origin.Y
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        # Allow a full action budget to expose any delayed stale output.
        Pump 550
        Assert-Foreground
        Assert-Cursor $origin.X $origin.Y
        Assert-NoMixedDpiMouseOutput
        $result.stale_badge_no_output = $true

        $result.stage = 'positive-b'
        Select-MixedDpiFreshBadge $pair.second 'mixed-dpi-fresh-b.png'
        $result.fresh_exact_move_count++

        $result.stage = 'foreground-loss'
        $decoy = New-Object SemanticFixtureHost
        $decoy.Show()
        $decoy.Location = New-Object Drawing.Point($pair.first.anchor.x, $pair.first.anchor.y)
        $form.Activate()
        [void][SemanticOracle]::SetForegroundWindow($form.Handle)
        Until 'owned target regains foreground before focus-loss probe' 3000 {
            [SemanticOracle]::GetForegroundWindow() -eq $form.Handle
        }
        $saved = [SemanticOracle]::Cursor()
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'badge shown before real synthetic focus switch' 2000 { Has-Label }
        $decoy.Activate()
        [void][SemanticOracle]::SetForegroundWindow($decoy.Handle)
        Until 'only owned decoy became foreground and old badges vanished' 2000 {
            [SemanticOracle]::GetForegroundWindow() -eq $decoy.Handle -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        # Deliberately send no synthetic key to the decoy or another window.
        Pump 550
        if ([SemanticOracle]::GetForegroundWindow() -ne $decoy.Handle) { throw 'Focus witness was interrupted' }
        Assert-Cursor $saved.X $saved.Y
        Assert-NoMixedDpiMouseOutput
        if ($decoy.ClickCount -ne 0) { throw 'Owned decoy received a click' }
        $result.focus_loss_no_output = $true
        $result.zero_mouse_button_output = $true
        $result.stage = 'done'
        $result.outcome = 'pass'
    } finally {
        try {
            $result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'mixed-dpi-result.json')
        } finally {
            if ($decoy) { $decoy.Dispose() }
        }
    }
}
try {
    $form = New-Object SemanticFixtureHost
    $form.Show()
    # U+00E9 must match a plain 'test' query. Main move-only fixture remains unchanged.
    $targetText = if ($ParityOnly -or $DirectSearchOnly) { 'T' + [char]0x00e9 + 'st target' } else { 'Test target' }
    $button = if ($DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly) { $form.AddDoubleButton($targetText) } else { $form.AddButton($targetText) }
    $button.SetBounds(120, 70, 200, 80)
    if ($ParityOnly -or $ClickFollowOnly -or $DirectSearchOnly -or $DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly) {
        # U+0435 is Cyrillic, not an accented form of Latin e.
        $other = $form.AddButton('T' + [char]0x0435 + 'st decoy')
        $other.SetBounds(120, 165, 200, $(if ($ClickFollowOnly -or $DirectSearchOnly) { 66 } else { 65 }))
    }
    if ($AltClickOnly) { $altField = $form.AddAltMenuProof($button) }
    Pump 100
    Remove-Item Env:CLICKLESS_SEMANTIC_HOTKEY -ErrorAction SilentlyContinue
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($form.Handle.ToInt64()):$nonce"
    $env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE = $faultFile
    $env:CLICKLESS_SETTINGS_UI = 'native'
    $env:LOCALAPPDATA = $isolatedLocal
    $env:CLICKLESS_NO_DIALOG = '1'
    if ($MixedDpiOnly -or $DiscoverOnly -or $DirectSearchOnly -or $DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly -or $ActivationBypassOnly -or $SearchFirstOnly) {
        $executableHash = (Get-SemanticEvidenceSha256 $Executable).ToLowerInvariant()
    }
    if (($DirectSearchOnly -or $DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly -or $ActivationBypassOnly -or $SearchFirstOnly) -and $executableHash -cne $env:CLICKLESS_FIXTURE_SHA256) {
        throw 'Selected fixture does not match the immutable build output'
    }
    if ($ActivationBypassOnly) {
        $ownImage = [SemanticOracle]::ProcessImage([Diagnostics.Process]::GetCurrentProcess().Handle)
        $ownBase = [IO.Path]::GetFileName($ownImage).ToUpperInvariant()
        if ($ownBase -cnotmatch '^[A-Z0-9][A-Z0-9 ._-]*[.]EXE$') { throw 'Unusable native fixture basename' }
        $profile = Join-Path $isolatedLocal 'clickless'
        New-Item -ItemType Directory -Path $profile -Force | Out-Null
        $ignoreFile = Join-Path $profile 'semantic-activation-ignore.toml'
        [IO.File]::WriteAllText($ignoreFile, ('version = 1' + "`nexclude = ['" + $ownBase + "']"))
    }
    function Start-Subject {
        $process = Start-Process -FilePath $Executable -ArgumentList @('--no-tray', '--config', ('"' + $config + '"')) -PassThru
        # Preserve an actual process handle for cleanup and running-image verification.
        try {
            $null = $process.Handle
            if ($MixedDpiOnly -or $DiscoverOnly -or $DirectSearchOnly -or $DoubleClickOnly -or $ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly -or $ActivationBypassOnly -or $SearchFirstOnly) {
                $imagePath = [SemanticOracle]::ProcessImage($process.Handle)
                if (-not [SemanticOracle]::SameFile((Resolve-Path -LiteralPath $Executable).Path, $imagePath) -or
                    (Get-SemanticEvidenceSha256 $imagePath).ToLowerInvariant() -cne $executableHash) {
                    throw 'Daemon image identity or byte hash changed before the acceptance test'
                }
            }
            Until 'daemon grid overlay creation' 10000 {
                if ($process.HasExited) { throw 'Subject exited before grid overlay creation' }
                [SemanticOracle]::OwnsWindow('Clickless grid overlay', [uint32]$process.Id)
            }
            $form.Activate()
            [void][SemanticOracle]::SetForegroundWindow($form.Handle)
            Until 'real fixture foreground' 3000 { [SemanticOracle]::GetForegroundWindow() -eq $form.Handle }
            return $process
        } catch {
            if (-not $process.HasExited) { $process.Kill(); [void]$process.WaitForExit(3000) }
            $process.Dispose()
            throw
        }
    }
    $daemon = Start-Subject
    if ($ActivationBypassOnly) {
        $button.FocusControl()
        Assert-Foreground
        $initial = [SemanticOracle]::Cursor()
        [SemanticOracle]::Key($form.Handle, [byte]0x77, $nonce)
        [SemanticOracle]::Key($form.Handle, [byte]0x78, $nonce)
        Until 'native ignored app receives both F8/F9 down-up pairs' 1500 {
            Assert-Foreground
            $form.F8DownCount -eq 1 -and $form.F8UpCount -eq 1 -and
                $form.F9DownCount -eq 1 -and $form.F9UpCount -eq 1
        }
        Pump 550 # One activation/discovery budget, including any erroneous pending paint.
        Assert-Foreground
        Assert-Cursor $initial.X $initial.Y
        $bypassedLog = Join-Path $isolatedLocal 'clickless\clickless.log'
        if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or
            ((Test-Path -LiteralPath $bypassedLog) -and
                (Select-String -LiteralPath $bypassedLog -Pattern 'semantic fixture: (activation accepted|labels presented)' -Quiet))) {
            throw 'Ignored app must not start discovery or display a semantic overlay'
        }
        $daemon.Kill()
        if (-not $daemon.WaitForExit(5000)) { throw 'First daemon did not terminate for restart' }
        $daemon.Dispose()
        $daemon = $null
        $baseWithoutExtension = [IO.Path]::GetFileNameWithoutExtension($ownBase)
        $differentNames = @("copy-$ownBase", "$baseWithoutExtension-helper.exe")
        if ($differentNames | Where-Object { $_.Length -gt 120 -or $_ -ieq $ownBase }) {
            throw 'Cannot construct legal nonmatching executable basenames'
        }
        $nearbyPolicy = 'version = 1' + "`nexclude = ['" + ($differentNames -join "', '") + "']"
        [IO.File]::WriteAllText($ignoreFile, $nearbyPolicy)
        if (Test-Path -LiteralPath $bypassedLog) {
            Move-Item -LiteralPath $bypassedLog -Destination (Join-Path $Evidence 'activation-bypass-initial.log')
        }
        # Repeat with the exact same running image and native fixture HWND,
        # changing only the startup policy.
        $daemon = Start-Subject
    }
    # Wait for the initial authenticated COM preparation, not a guessed delay.
    # The timed discovery itself retains the original 500 ms deadline.
    $readyLog = Join-Path $isolatedLocal 'clickless\clickless.log'
    Until 'initial semantic worker prepared' 5000 {
        (Test-Path -LiteralPath $readyLog) -and
            (Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: worker prepared' -Quiet)
    }
    $start = $form.PointToScreen((New-Object Drawing.Point(30, 35)))
    $center = $button.PointToScreen((New-Object Drawing.Point(100, 40)))
    # Independently query the fixture control before enabling the hook's
    # selection path. A provider point need not equal a geometric center.
    $reported = Get-IndependentPoint $button
    $expectedX = $reported.X
    $expectedY = $reported.Y
    $topLeft = $button.PointToScreen([Drawing.Point]::Empty)
    $buttonRect = New-Object Drawing.Rectangle($topLeft.X, $topLeft.Y, $button.Width, $button.Height)
    if (-not $buttonRect.Contains($expectedX, $expectedY)) {
        throw 'Independent UIA point outside actual native button'
    }
    Write-Host "Independent UIA point within WinForms control: $expectedX,$expectedY (center $($center.X),$($center.Y))"
    if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot set fixture start cursor' }
    Assert-Cursor $start.X $start.Y

    if ($SearchFirstOnly) {
        function SearchFirst-Count([string]$marker) {
            @(Select-String -LiteralPath $readyLog -SimpleMatch $marker).Count
        }
        $editor = 'semantic fixture: search editor opened'
        $returns = 'semantic fixture: returned to ordinary labels'
        $names = 'semantic search provider metrics:'
        $button.FocusControl()
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, [byte]0x78, $nonce)
        Until 'unconfigured F9 reaches the native app unchanged' 1500 {
            $form.F9DownCount -eq 1 -and $form.F9UpCount -eq 1
        }
        [SemanticOracle]::RepeatKey($form.Handle, [byte]0x77, $nonce)
        Until 'held F8 opens exactly one visible Search-first editor' 2000 {
            (SearchFirst-Count $editor) -eq 1 -and
                [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and -not (Has-Label)
        }
        if ((SearchFirst-Count $names) -ne 0 -or $form.F8DownCount -ne 0 -or $form.F8UpCount -ne 0) {
            throw 'Search-first leaked activation keys or queried names without Enter'
        }
        [SemanticOracle]::Key($form.Handle, [byte]0x54, $nonce)
        Pump 120
        [SemanticOracle]::RepeatKey($form.Handle, [byte]0x79, $nonce)
        Until 'held F10 discards the draft and paints ordinary labels once' 2000 {
            (SearchFirst-Count $returns) -eq 1 -and (Has-Label)
        }
        $bitmap = Capture-Fixture
        try {
            if (Test-FocusedBadge $bitmap $button) { throw 'F10 restored an old highlighted control' }
        } finally { $bitmap.Dispose() }
        Save-Fixture 'search-first-ordinary-labels.png'
        Assert-Cursor $start.X $start.Y
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, [byte]0x76, $nonce)
        Until 'F7 reopens a fresh editor' 1500 {
            (SearchFirst-Count $editor) -eq 2 -and -not (Has-Label)
        }
        Invoke-WithForeignForeground {
            param($foreign)
            Until 'foreground loss retires the name editor' 1500 {
                [SemanticOracle]::GetForegroundWindow() -eq $foreign -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
        }
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, [byte]0x79, $nonce)
        Pump 200
        Assert-Cursor $start.X $start.Y
        if ((SearchFirst-Count $returns) -ne 1 -or (SearchFirst-Count $names) -ne 0 -or
            $button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or
            [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
            throw 'Stale F10 restored a board or sent input after foreground loss'
        }
        $finalPoint = [SemanticOracle]::Cursor()
        [ordered]@{
            outcome = 'pass'
            checkout_sha = $actualSha
            checkout_tree = $discoverTree
            tested_pr_head = $discoverPrHead
            runner_attempt = $env:GITHUB_RUN_ATTEMPT
            fixture_image_sha256 = $executableHash
            input_driver = 'nonce_tagged_os_synthetic_keybd_event'
            config = $activationChoice
            passed_through_f9 = @($form.F9DownCount, $form.F9UpCount)
            one_editor_presentation_from_held_f8 = $true
            one_return_from_held_f10 = $true
            stale_f10_after_foreground_refused = $true
            provider_name_reads = (SearchFirst-Count $names)
            pointer_delta = @(($finalPoint.X - $start.X), ($finalPoint.Y - $start.Y))
            click_messages = @($button.MouseDownCount, $button.MouseUpCount, $button.ClickCount)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'search-first-result.json')
        return
    }

    if ($ActivationBypassOnly) {
        $button.FocusControl()
        Assert-Foreground
        $workerMarker = 'semantic fixture: worker prepared'
        $prepared = @(Select-String -LiteralPath $readyLog -SimpleMatch $workerMarker).Count
        [SemanticOracle]::Key($form.Handle, [byte]0x77, $nonce)
        Until 'native F8 restores ordinary hints with only similar names in the restarted policy' 2000 { Has-Label }
        if ($form.F8DownCount -ne 1 -or $form.F8UpCount -ne 1 -or
            $form.F9DownCount -ne 1 -or $form.F9UpCount -ne 1) {
            throw 'The allowed activation leaked native hotkey events to the fixture app'
        }
        [SemanticOracle]::Key($form.Handle, [byte]0x1b, $nonce)
        Until 'Escape hides the board and a new worker can accept F9' 3500 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                @(Select-String -LiteralPath $readyLog -SimpleMatch $workerMarker).Count -gt $prepared
        }
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, [byte]0x78, $nonce)
        Until 'native F9 restores the search editor without an implicit query' 2000 {
            (Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: search editor opened' -Quiet) -and
                [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        if ($form.F9DownCount -ne 1 -or $form.F9UpCount -ne 1 -or
            (Select-String -LiteralPath $readyLog -SimpleMatch 'semantic search provider metrics:' -Quiet)) {
            throw 'Search activation leaked a hotkey or requested names without a query'
        }
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, [byte]0x1b, $nonce)
        Until 'Escape closes the search editor' 1500 { -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) }
        Assert-Cursor $start.X $start.Y
        [ordered]@{
            schema = 1
            outcome = 'pass'
            checkout_sha = $actualSha
            checkout_tree = $discoverTree
            tested_pr_head = $discoverPrHead
            runner_attempt = $env:GITHUB_RUN_ATTEMPT
            fixture_image_sha256 = $executableHash
            input_driver = 'nonce_tagged_os_synthetic_keybd_event'
            bypass_key_messages = @($form.F8DownCount, $form.F8UpCount, $form.F9DownCount, $form.F9UpCount)
            bypass_semantic_activations = 0
            configured_basename_matches_ignoring_case = $true
            near_match_basename_does_not_block = $true
            allowed_f8_and_f9_after_restart = $true
            pointer_delta = 0
            clicks = 0
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'activation-bypass-result.json')
        return
    }

    if ($MixedDpiOnly) {
        Invoke-MixedDpiFixture
        return
    }

    if ($DiscoverOnly) {
        Invoke-SemanticDiscoverBenchmark
        return
    }

    if ($ControlClickOnly -or $ShiftClickOnly -or $AltClickOnly) {
        Invoke-SemanticControlClickFixture -Shift:$ShiftClickOnly -Alt:$AltClickOnly
        return
    }

    if ($DoubleClickOnly) {
        Invoke-SemanticDoubleClickFixture
        return
    }

    if ($ClickFollowOnly) {
        $button.FocusControl()
        Assert-Foreground
        function Follow-PaintCount {
            @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: labels presented').Count
        }
        $script:followKeystrokes = 0
        function Follow-Key([byte]$vk) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, $vk, $nonce)
            $script:followKeystrokes++
        }
        function Follow-Assert([int]$first, [int]$second) {
            if ($button.ClickCount -ne $first -or $other.ClickCount -ne $second -or
                $button.MouseDownCount -ne $first -or $button.MouseUpCount -ne $first -or
                $other.MouseDownCount -ne $second -or $other.MouseUpCount -ne $second -or
                $form.ClickCount -ne ($first + $second)) {
                throw 'Follow-through emitted a missing, duplicate, or wrong-target click'
            }
        }
        $followWorkflow = [Diagnostics.Stopwatch]::StartNew()
        Follow-Key 0x77
        Until 'first ordinary board before optional continuation' 2000 { Has-Label }
        $paint = Follow-PaintCount
        Follow-Key 0x7b
        Until 'explicit F12 switch paints without output' 1500 { (Follow-PaintCount) -gt $paint }
        Assert-Cursor $start.X $start.Y
        $oldSecond = Get-IndependentPoint $other -RequireIntegral
        # A 65px-high WinForms button can report a fractional managed UIA
        # center, whereas native UIA delivers an integer POINT. An even
        # height and an explicitly integral witness keep exact equality.
        $other.SetBounds(225, 178, 170, 66)
        $newSecond = Get-IndependentPoint $other -RequireIntegral
        if ($oldSecond.X -eq $newSecond.X -or $oldSecond.Y -eq $newSecond.Y) {
            throw 'Relocated native second target failed its independent point oracle'
        }
        $paint = Follow-PaintCount
        Follow-Key 0x0d
        Until 'explicit arm paints before first keyboard selection' 1500 { (Follow-PaintCount) -gt $paint }
        Follow-Key 0x09
        Until 'first control focused independently' 1500 { (Get-FocusedButton) -eq 'target' }
        Assert-Cursor $start.X $start.Y
        $paint = Follow-PaintCount
        $firstLatency = [Diagnostics.Stopwatch]::StartNew()
        Follow-Key 0x0d
        Until 'one click followed by labels at the relocated control' 2500 {
            if ($button.ClickCount -ne 1 -or (Follow-PaintCount) -le $paint -or
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
            $bitmap = Capture-Fixture
            try { Test-BadgePanel $bitmap $other } finally { $bitmap.Dispose() }
        }
        $firstLatency.Stop()
        if ((Get-FocusedButton) -ne 'neither') { throw 'The next board inherited a stale highlight' }
        $afterFirst = [SemanticOracle]::Cursor()
        if ($afterFirst.X -ne $expectedX -or $afterFirst.Y -ne $expectedY) {
            throw 'First click did not use the independently observed point'
        }
        Pump 200
        Follow-Assert 1 0
        Save-Fixture 'follow-through-fresh-board.png'
        $paint = Follow-PaintCount
        Follow-Key 0x7b
        Until 'explicit F12 off before second action' 1500 { (Follow-PaintCount) -gt $paint }
        $paint = Follow-PaintCount
        Follow-Key 0x0d
        Until 'fresh second click requires a new arm' 1500 { (Follow-PaintCount) -gt $paint }
        Follow-Assert 1 0
        [SemanticOracle]::ShiftTab($form.Handle, $nonce)
        $script:followKeystrokes++
        Until 'reverse Tab highlights only the relocated control' 1500 { (Get-FocusedButton) -eq 'other' }
        Follow-Assert 1 0
        $beforeSecondWorker = @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: worker prepared').Count
        $secondLatency = [Diagnostics.Stopwatch]::StartNew()
        try {
            Follow-Key 0x0d
            Until 'separate final Enter delivers the relocated button down/up and hides the board' 2500 {
                Assert-Foreground
                $other.MouseUpCount -eq 1 -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            $secondLatency.Stop()
            $followWorkflow.Stop()
            Follow-Assert 1 1
        } finally {
            $actual = [SemanticOracle]::Cursor()
            $secondPointExact = $actual.X -eq $newSecond.X -and $actual.Y -eq $newSecond.Y
            $secondChildExact = [SemanticOracle]::ExactFixtureChildHit(
                $form.Handle, $other.Handle, [uint32]$PID, $actual.X, $actual.Y)
            [ordered]@{
                exact_reference_point = $secondPointExact
                exact_child_hit = $secondChildExact
                pointer_delta_from_integral_reference = @(($actual.X - $newSecond.X), ($actual.Y - $newSecond.Y))
                first_button_events = @($button.MouseDownCount, $button.MouseUpCount, $button.ClickCount)
                second_button_events = @($other.MouseDownCount, $other.MouseUpCount, $other.ClickCount)
                overlay_closed = -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
                verified_first_confirm_to_fresh_painted_board_ms = [Math]::Round($firstLatency.Elapsed.TotalMilliseconds, 3)
            } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'click-follow-second-point.json')
        }
        if (-not $secondPointExact -or -not $secondChildExact) {
            throw 'Second Follow click did not reach the exact integral UIA point and Win32 child'
        }
        $positiveKeystrokes = $script:followKeystrokes
        Until 'worker available for independent foreign-scope negative' 3500 {
            @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: worker prepared').Count -gt $beforeSecondWorker
        }
        Follow-Key 0x77
        Until 'ordinary board before real foreign-focus transition' 2000 { Has-Label }
        $paint = Follow-PaintCount
        Follow-Key 0x7b
        Until 'follow enabled for foreign-focus negative' 1500 { (Follow-PaintCount) -gt $paint }
        Invoke-WithForeignForeground {
            param($foreign)
            Until 'follow board retired on real independent HWND' 1500 {
                [SemanticOracle]::GetForegroundWindow() -eq $foreign -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            Follow-Assert 1 1
        }
        Pump 125
        Follow-Assert 1 1
        $afterForeign = [SemanticOracle]::Cursor()
        if ($afterForeign.X -ne $newSecond.X -or $afterForeign.Y -ne $newSecond.Y -or
            [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
            throw 'A retired Follow board emitted output or returned after foreground loss'
        }
        @{
            first_click_at_independent_point = $true
            same_window_new_board_after_one_activation = $true
            fresh_relocated_control_painted = $true
            no_inherited_highlight_or_extra_click = $true
            second_click_requires_new_arm_navigation_and_confirm = $true
            click_follow_disabled_closes_board = $true
            follow_does_not_cross_or_reopen_after_foreground_loss = $true
            first_confirm_to_fresh_painted_board_ms = [Math]::Round($firstLatency.Elapsed.TotalMilliseconds, 3)
            second_confirm_to_exact_click_and_close_ms = [Math]::Round($secondLatency.Elapsed.TotalMilliseconds, 3)
            timing_scope = 'marked OS keyboard input through independent check; includes 20 ms poll cadence'
            positive_workflow_elapsed_ms = [Math]::Round($followWorkflow.Elapsed.TotalMilliseconds, 3)
            positive_workflow_keystrokes = $positiveKeystrokes
            keystroke_scope = 'one key or chord; includes both arming and confirmation gestures'
            first_button_pairs = $button.MouseUpCount
            second_button_pairs = $other.MouseUpCount
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'click-follow-result.json')
        return
    }

    if ($DirectSearchOnly) {
        function Log-Count([string]$Marker) {
            @(Select-String -LiteralPath $readyLog -SimpleMatch $Marker).Count
        }
        function Direct-Search-Key([byte]$Key) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, $Key, $nonce)
        }
        $nameMarker = 'semantic search provider metrics:'
        $editorMarker = 'semantic fixture: search editor opened'
        $paintedHints = 'semantic fixture: labels presented'
        $prepared = Log-Count 'semantic fixture: worker prepared'
        Direct-Search-Key 0x77
        Until 'combined setting F8 still opens ordinary hints' 2000 { Has-Label }
        Assert-Cursor $start.X $start.Y
        if ((Log-Count $editorMarker) -ne 0 -or (Log-Count $nameMarker) -ne 0) { throw 'F8 opened search or read names without a query' }
        Direct-Search-Key 0x09
        Until 'Tab highlights one real ordinary label for Tutor' 1500 {
            if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
            (Get-FocusedButton) -in @('target','other')
        }
        $tutorMarker = 'semantic fixture: read-only Tutor presented'
        $tutorReturnMarker = 'semantic fixture: Tutor returned to unarmed labels'
        [SemanticOracle]::RepeatKey($form.Handle, 0x72, $nonce)
        Until 'held F3 opens one distinct read-only Tutor panel without a badge' 1500 {
            if ((Log-Count $tutorMarker) -ne 1 -or -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                return $false
            }
            $area = [SemanticOracle]::VisibleOverlayBounds($labelTitle, [uint32]$daemon.Id)
            $area.Bottom - $area.Top -eq 108 -and -not (Has-Label) -and (Get-FocusedButton) -eq 'neither'
        }
        Save-Fixture 'label-tutor-panel.png'
        foreach ($vk in @(0x0d, 0x09, 0x70, 0x53, 0x76)) {
            Direct-Search-Key ([byte]$vk)
            Pump 40
        }
        Assert-Cursor $start.X $start.Y
        if ($form.ClickCount -ne 0 -or $button.MouseDownCount -ne 0 -or $other.MouseDownCount -ne 0 -or
            (Has-Label) -or (Log-Count $nameMarker) -ne 0 -or (Log-Count $editorMarker) -ne 0 -or
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
            throw 'Tutor allowed a click, focus selection, or name request'
        }
        Direct-Search-Key 0x72
        Until 'F3 dismisses Tutor into the ordinary board without inherited focus' 1500 {
            (Log-Count $tutorReturnMarker) -eq 1 -and (Has-Label) -and (Get-FocusedButton) -eq 'neither'
        }
        Assert-Cursor $start.X $start.Y
        if ($form.ClickCount -ne 0 -or (Log-Count $nameMarker) -ne 0) {
            throw 'Returning from Tutor emitted input or read names'
        }
        [ordered]@{
            outcome = 'pass'
            source_sha = $ExpectedSha
            fixture_sha256 = $executableHash
            one_tutor_presentation_from_held_f3 = $true
            original_badge_focus_was_verified = $true
            no_actions_or_name_requests_in_tutor = $true
            returned_to_unarmed_unfocused_labels = $true
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'label-tutor-result.json')
        Direct-Search-Key 0x1b
        Until 'F8 session retired with a fresh worker available' 3500 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                (Log-Count 'semantic fixture: worker prepared') -gt $prepared
        }
        $previousHintPaints = Log-Count $paintedHints
        $latency = [Diagnostics.Stopwatch]::StartNew()
        Direct-Search-Key 0x78
        Until 'F9 opened the ready editor without F7' 2000 {
            (Log-Count $editorMarker) -eq 1 -and [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        $latency.Stop()
        $bounds = [SemanticOracle]::VisibleOverlayBounds($labelTitle, [uint32]$daemon.Id)
        if ($bounds.Bottom - $bounds.Top -ne 108 -or (Has-Label) -or (Log-Count $nameMarker) -ne 0 -or
            (Log-Count $paintedHints) -ne $previousHintPaints) { throw 'F9 must open just the query editor, without a hint board or name reads' }
        foreach ($vk in @(0x54, 0x45, 0x53, 0x54)) {
            Direct-Search-Key ([byte]$vk)
            Pump 70
        }
        Assert-Cursor $start.X $start.Y
        if ($form.ClickCount -ne 0 -or (Log-Count $nameMarker) -ne 0) { throw 'F9 or typing dispatched an action or a premature query' }
        Direct-Search-Key 0x0d
        Until 'explicit query returns only the independently named accented target' 2000 {
            if ((Log-Count $nameMarker) -ne 1 -or -not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) } finally { $image.Dispose() }
        }
        Direct-Search-Key 0x0d
        Pump 100
        Direct-Search-Key 0x09
        Until 'separate Tab highlights the exact result' 1500 { (Get-FocusedButton) -eq 'target' }
        Assert-Cursor $start.X $start.Y
        if ($button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or
            $other.MouseDownCount -ne 0 -or $other.MouseUpCount -ne 0) { throw 'Search, arm or focus emitted unconfirmed button events' }
        Direct-Search-Key 0x0d
        Until 'separate Enter delivers exactly one verified click' 2000 {
            $button.ClickCount -eq 1 -and -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        # One click is now required, so test the position independently.
        Assert-CursorPosition $expectedX $expectedY
        if ($button.MouseDownCount -ne 1 -or $button.MouseUpCount -ne 1 -or $other.ClickCount -ne 0 -or
            $other.MouseDownCount -ne 0 -or $other.MouseUpCount -ne 0 -or $form.ClickCount -ne 1) { throw 'Exact target click or decoy isolation failed' }
        @{
            outcome = 'pass'
            source_sha = $ExpectedSha
            fixture_sha256 = $executableHash
            persisted_activation_choice = $activationChoice
            f8_hints_without_name_query = $true
            f9_direct_search_no_f7_no_hint_frame = $true
            no_query_or_input_before_explicit_confirmation = $true
            name_queries = (Log-Count $nameMarker)
            exact_independent_target = $true
            total_clicks = $form.ClickCount
            target_downs = $button.MouseDownCount
            target_ups = $button.MouseUpCount
            target_clicks = $button.ClickCount
            decoy_clicks = $other.ClickCount
            decoy_downs = $other.MouseDownCount
            decoy_ups = $other.MouseUpCount
            activation_to_editor_ms = [Math]::Round($latency.Elapsed.TotalMilliseconds, 3)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'direct-search-result.json')

        # A completed direct Search click and a search-to-Follow session are
        # separate receipts. Use relative event counts; the previous proof
        # must stay valid even if any part of this additional workflow fails.
        function Direct-FollowEvents {
            @($form.ClickCount, $button.MouseDownCount, $button.MouseUpCount, $button.ClickCount,
                $button.RightDownCount, $button.RightUpCount, $button.MiddleDownCount, $button.MiddleUpCount,
                $other.MouseDownCount, $other.MouseUpCount, $other.ClickCount,
                $other.RightDownCount, $other.RightUpCount, $other.MiddleDownCount, $other.MiddleUpCount)
        }
        function Direct-FollowArm {
            $beforeNames = Log-Count $nameMarker
            $beforeEditor = Log-Count $editorMarker
            Direct-Search-Key 0x78
            Until 'fresh F9 editor for search-to-Follow' 2200 {
                (Log-Count $editorMarker) -eq ($beforeEditor + 1) -and
                    [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            foreach ($vk in @(0x54,0x45,0x53,0x54)) {
                Direct-Search-Key ([byte]$vk)
                Pump 85
            }
            if ((Log-Count $nameMarker) -ne $beforeNames) { throw 'Follow search read names before Submit' }
            Direct-Search-Key 0x0d
            Until 'submitted query paints only the Latin target' 2200 {
                if ((Log-Count $nameMarker) -ne ($beforeNames + 1) -or
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
                $image = Capture-Fixture
                try {
                    # Search retains the label from the discovery board.
                    # The neutral field changes it from a to d on the
                    # archived failure; require real glyphs, not a fixed letter.
                    $targetGlyph = Read-SemanticPaintedBadge $image $button.Left $button.Top
                    return ($targetGlyph -cmatch '^[asdfghjkl]{1,3}$' -and -not (Test-BadgePanel $image $other))
                } finally { $image.Dispose() }
            }
            Direct-Search-Key 0x09
            Until 'Tab highlights one painted search result' 1500 { (Get-FocusedButton) -eq 'target' }
            $beforeFollow = Log-Count $paintedHints
            Direct-Search-Key 0x7b
            Until 'F12 Follow repaints the same highlighted search result' 1500 {
                (Log-Count $paintedHints) -eq ($beforeFollow + 1) -and (Get-FocusedButton) -eq 'target'
            }
            $armMarker = 'semantic fixture: primary mode repainted same focus'
            $beforeArm = Log-Count $armMarker
            Direct-Search-Key 0x70
            Until 'F1 explicitly arms the same highlighted search result' 1500 {
                (Log-Count $armMarker) -eq ($beforeArm + 1) -and (Get-FocusedButton) -eq 'target'
            }
        }

        # A named result is not action authority after returning to ordinary
        # labels. Exercise the real editor, fresh labels, and recovery.
        $beforeMode = @(Direct-FollowEvents)
        $modePointer = [SemanticOracle]::Cursor()
        $modeNames = Log-Count $nameMarker
        $modeActivations = Log-Count 'semantic fixture: activation accepted'
        $modeRestores = Log-Count 'semantic fixture: returned to ordinary labels'
        Direct-FollowArm
        Direct-Search-Key 0x76
        Until 'F7 edits the selected search query and hides actionable labels' 1500 {
            -not (Has-Label) -and [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Direct-Search-Key 0x79
        Until 'F10 returns to both ordinary labels without any inherited focus' 1500 {
            if ((Log-Count 'semantic fixture: returned to ordinary labels') -ne ($modeRestores + 1) -or
                (Get-FocusedButton) -ne 'neither') { return $false }
            $image = Capture-Fixture
            try { return ((Test-BadgePanel $image $button) -and (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-CursorPosition $modePointer.X $modePointer.Y
        if (((Direct-FollowEvents) -join ',') -cne ($beforeMode -join ',')) {
            throw 'Returning to labels emitted a mouse event from the previously armed search'
        }
        Save-Fixture 'search-return-to-labels-board.png'
        # Opening search again then submitting without typing must not
        # replay the earlier nonempty query or leave a ranked filter.
        $beforeEditor = Log-Count $editorMarker
        Direct-Search-Key 0x76
        Until 'F7 reopens an editor on the same activation' 1500 {
            (Log-Count $editorMarker) -eq ($beforeEditor + 1)
        }
        Direct-Search-Key 0x0d
        Until 'empty search returns to unfiltered labels without reading names' 1500 {
            if ((Log-Count $nameMarker) -ne ($modeNames + 1) -or (Get-FocusedButton) -ne 'neither') { return $false }
            $image = Capture-Fixture
            try { return ((Test-BadgePanel $image $button) -and (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-CursorPosition $modePointer.X $modePointer.Y
        $otherPoint = Get-IndependentPoint $other -RequireIntegral
        if ($modePointer.X -eq $otherPoint.X -and $modePointer.Y -eq $otherPoint.Y) {
            throw 'Move-only recovery needs distinct starting and destination points'
        }
        for ($step=0; $step -lt 5 -and (Get-FocusedButton) -cne 'other'; $step++) {
            $beforePaint = Log-Count $paintedHints
            Direct-Search-Key 0x09
            Until 'Tab paints a fresh ordinary highlight' 1500 { (Log-Count $paintedHints) -gt $beforePaint }
        }
        if ((Get-FocusedButton) -cne 'other') { throw 'After search, Tab could not highlight the formerly filtered control' }
        Assert-CursorPosition $modePointer.X $modePointer.Y
        Direct-Search-Key 0x0d
        Until 'fresh ordinary Enter moves only to the formerly filtered control' 2000 {
            $point = [SemanticOracle]::Cursor()
            $point.X -eq $otherPoint.X -and $point.Y -eq $otherPoint.Y -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        if (((Direct-FollowEvents) -join ',') -cne ($beforeMode -join ',') -or
            (Log-Count $nameMarker) -ne ($modeNames + 1) -or
            (Log-Count 'semantic fixture: activation accepted') -ne ($modeActivations + 1)) {
            throw 'Mode recovery replayed a query, reactivated, or sent a mouse button event'
        }
        [ordered]@{
            outcome = 'pass'
            source_sha = $ExpectedSha
            fixture_sha256 = $executableHash
            single_activation = $true
            restored_both_painted_hints_with_no_focus = $true
            discarded_old_query_without_provider_replay = $true
            no_click_or_pointer_movement_until_fresh_confirmation = $true
            fresh_move_only_reached_previously_filtered_control = $true
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'search-return-to-labels-result.json')

        if (-not [SemanticOracle]::SetCursorPos($modePointer.X, $modePointer.Y)) {
            throw 'Cannot restore the next independent native fixture cursor baseline'
        }
        $quietSecond = Get-IndependentPoint $other -RequireIntegral
        $beforeFollowEvents = @(Direct-FollowEvents)
        $beforeFollowNames = Log-Count $nameMarker
        Direct-FollowArm
        Assert-CursorPosition $expectedX $expectedY
        if (((Direct-FollowEvents) -join ',') -cne ($beforeFollowEvents -join ',')) {
            throw 'Query, F12 or F1 emitted pointer button events before confirmation'
        }
        $beforeFollowPaint = Log-Count $paintedHints
        $confirmToFresh = [Diagnostics.Stopwatch]::StartNew()
        Direct-Search-Key 0x0d
        Until 'one exact search click reveals fresh unfiltered ordinary labels' 2200 {
            if ($form.ClickCount -ne ($beforeFollowEvents[0] + 1) -or
                (Log-Count $paintedHints) -le $beforeFollowPaint -or
                (Get-FocusedButton) -ne 'neither') { return $false }
            $image = Capture-Fixture
            try { return ((Test-BadgePanel $image $button) -and (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        $confirmToFresh.Stop()
        Assert-CursorPosition $expectedX $expectedY
        if (-not [SemanticOracle]::ExactFixtureChildHit($form.Handle,$button.Handle,[uint32]$PID,$expectedX,$expectedY)) {
            throw 'Search Follow click did not reach the exact independent target child'
        }
        $expectedAfterClick = @($beforeFollowEvents)
        for ($i=0; $i -lt 4; $i++) { $expectedAfterClick[$i]++ }
        if (((Direct-FollowEvents) -join ',') -cne ($expectedAfterClick -join ',') -or
            (Log-Count $nameMarker) -ne ($beforeFollowNames + 1)) {
            throw 'Follow replayed a query or dispatched extra mouse button events'
        }
        Save-Fixture 'direct-search-follow-fresh-board.png'
        [SemanticOracle]::ShiftTab($form.Handle, $nonce)
        Until 'fresh ordinary board can browse to the previously excluded child' 1500 {
            (Get-FocusedButton) -eq 'other'
        }
        Assert-CursorPosition $expectedX $expectedY
        $beforeMoveWorker = Log-Count 'semantic fixture: worker prepared'
        Direct-Search-Key 0x0d
        Until 'fresh board defaults to verified Move, with no inherited click arm' 2500 {
            $cursor = [SemanticOracle]::Cursor()
            $cursor.X -eq $quietSecond.X -and $cursor.Y -eq $quietSecond.Y -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        if (-not [SemanticOracle]::ExactFixtureChildHit($form.Handle,$other.Handle,[uint32]$PID,$quietSecond.X,$quietSecond.Y) -or
            ((Direct-FollowEvents) -join ',') -cne ($expectedAfterClick -join ',')) {
            throw 'Follow ordinary board inherited an action or moved to the wrong native child'
        }
        Until 'fresh worker before stale ranked Follow case' 3500 {
            (Log-Count 'semantic fixture: worker prepared') -gt $beforeMoveWorker
        }
        # Neutral text focus makes the subsequent normal Enter observable
        # without invoking a native button's own WinForms keyboard action.
        $neutral = $form.AddField(15, 30, 70)
        $neutral.FocusControl()
        Until 'native text field independently owns keyboard focus' 1000 {
            [SemanticOracle]::FixtureKeyboardFocus($form.Handle,$neutral.Handle,[uint32]$PID) -ceq 'selected-field'
        }
        Direct-FollowArm
        $beforeForegroundWorker = Log-Count 'semantic fixture: worker prepared'
        Invoke-WithForeignForeground {
            param($foreign)
            Until 'armed ranked Follow closes on real independent foreground' 1600 {
                [SemanticOracle]::GetForegroundWindow() -eq $foreign -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
        }
        # Execute a native Enter only after the synthetic form has regained
        # foreground; it must remain an ordinary key, not a stale click.
        Until 'fixture text field regains native keyboard focus on return' 1100 {
            [SemanticOracle]::FixtureKeyboardFocus($form.Handle,$neutral.Handle,[uint32]$PID) -ceq 'selected-field'
        }
        Direct-Search-Key 0x0d
        Pump 180
        Assert-CursorPosition $quietSecond.X $quietSecond.Y
        if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or
            ((Direct-FollowEvents) -join ',') -cne ($expectedAfterClick -join ',')) {
            throw 'A stale ranked Follow target survived foreground loss and return'
        }
        Until 'fresh worker before independently moved ranked result' 3500 {
            (Log-Count 'semantic fixture: worker prepared') -gt $beforeForegroundWorker
        }
        Direct-FollowArm
        $button.SetBounds(230, 10, 160, 50)
        $changedTargetPoint = Get-IndependentPoint $button -RequireIntegral
        if ($changedTargetPoint.X -eq $expectedX -or $changedTargetPoint.Y -eq $expectedY) {
            throw 'Moved ranked fixture did not change both independent native coordinates'
        }
        Direct-Search-Key 0x0d
        Until 'stale ranked Follow retires after same-window geometry changes' 3400 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Pump 130
        Assert-CursorPosition $quietSecond.X $quietSecond.Y
        if (((Direct-FollowEvents) -join ',') -cne ($expectedAfterClick -join ',')) {
            throw 'A stale ranked Follow target moved or emitted buttons after geometry changed'
        }
        [ordered]@{
            outcome = 'pass'
            source_sha = $ExpectedSha
            fixture_sha256 = $executableHash
            follow_armed_with_no_pointer_or_button_output = $true
            exact_target_down_up_click_delta = @(1,1,1)
            decoy_button_event_deltas = @(0,0,0,0,0,0,0)
            fresh_unfiltered_board_no_query_replay = $true
            fresh_no_highlight_and_move_only = $true
            armed_ranked_stale_foreground_rejected_after_return = $true
            armed_ranked_stale_same_window_geometry_rejected = $true
            highlight_to_confirm_keystrokes = 3
            confirm_to_fresh_board_ms = [Math]::Round($confirmToFresh.Elapsed.TotalMilliseconds, 3)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'direct-search-follow-result.json')
        return
    }

    if ($ParityOnly) {
        $originalTarget = Get-IndependentPoint $button -IncludeIdentity
        if ($originalTarget.name -cne $targetText -or -not $originalTarget.runtime_id) {
            throw 'Independent UIA client did not identify the original synthetic control'
        }
        function Worker-PreparedCount {
            @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: worker prepared').Count
        }
        # Standard mapped layout: browse the actual painted labels without
        # entering search or knowing their letters. Traversal must not emit
        # pointer or click events; a separate Enter moves to the exact point.
        $beforeOrdinary = Worker-PreparedCount
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'ordinary mapped-layout labels before keyboard traversal' 2000 { Has-Label }
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'ordinary Tab highlights the first real button' 1500 { (Get-FocusedButton) -eq 'target' }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x28, $nonce)
        Until 'ordinary Down highlights the independently positioned second button' 1500 { (Get-FocusedButton) -eq 'other' }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::ShiftTab($form.Handle, $nonce)
        Until 'ordinary reverse Tab returns to the first target' 1500 { (Get-FocusedButton) -eq 'target' }
        Assert-Cursor $start.X $start.Y
        Save-Fixture 'parity-ordinary-tab-highlight.png'
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'separate Enter on ordinary badge moved to the exact provider point' 2000 {
            $ordinaryPoint = [SemanticOracle]::Cursor()
            $ordinaryPoint.X -eq $expectedX -and $ordinaryPoint.Y -eq $expectedY -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Assert-Cursor $expectedX $expectedY
        if ($button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or $other.ClickCount -ne 0) {
            throw 'Ordinary keyboard-only traversal emitted mouse-button input'
        }
        if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot restore baseline after ordinary browse' }
        Until 'worker ready after ordinary keyboard-only selection' 3500 { (Worker-PreparedCount) -gt $beforeOrdinary }

        # Real WinForms HWND and OS process image are independent of a
        # control's provider title/name. The config is this fixture's private
        # LOCALAPPDATA, never the operator's real profile.
        $privacyFile = Join-Path $isolatedLocal 'clickless\semantic-search-privacy.toml'
        $fixtureProcessName = [IO.Path]::GetFileName([Diagnostics.Process]::GetCurrentProcess().MainModule.FileName)
        if ($fixtureProcessName -notmatch '^[A-Za-z0-9][A-Za-z0-9_. -]*\.exe$') {
            throw 'Cannot attest native name-search fixture process basename'
        }
        $denyThisProcess = "version = 1" + [Environment]::NewLine + 'exclude = ["' + $fixtureProcessName.ToUpperInvariant() + '"]'
        $nameMetrics = 'semantic search provider metrics:'
        $blockedStatus = 'semantic session cancelled: Semantic name search excluded for this application'
        $readyBeforeDeniedSearch = Worker-PreparedCount
        $metricsBeforeDeniedSearch = @(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count
        [IO.File]::WriteAllText($privacyFile, $denyThisProcess)
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'ordinary name-free badges in an excluded app' 2000 { Has-Label }
        foreach ($vk in @(0x76, 0x54, 0x45, 0x53, 0x54, 0x0d)) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 70
        }
        Until 'native privacy exclusion before name-search provider collection' 2000 {
            @(Select-String -LiteralPath $readyLog -SimpleMatch $blockedStatus).Count -eq 1
        }
        if ((@(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count -ne $metricsBeforeDeniedSearch) -or (Has-Label)) {
            throw 'Excluded app exposed a search result or finished a name collection'
        }
        Assert-Cursor $start.X $start.Y
        Remove-Item -LiteralPath $privacyFile
        Until 'worker ready after excluded query' 3500 { (Worker-PreparedCount) -gt $readyBeforeDeniedSearch }

        # A previously fetched result must not allow re-reading its name or
        # positioning the pointer when this app is excluded after the query.
        $readyBeforePolicyEdit = Worker-PreparedCount
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'ordinary badge before the editable privacy control' 2000 { Has-Label }
        foreach ($vk in @(0x76, 0x54, 0x45, 0x53, 0x54, 0x0d)) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 70
        }
        Until 'fresh query matches after removing exclusion' 2000 { (Has-Label) -and (@(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count -eq ($metricsBeforeDeniedSearch + 1)) }
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Pump 100
        [IO.File]::WriteAllText($privacyFile, $denyThisProcess)
        [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
        Until 'policy edit refuses the previously fetched click before hover' 2000 {
            @(Select-String -LiteralPath $readyLog -SimpleMatch $blockedStatus).Count -eq 2
        }
        Assert-Cursor $start.X $start.Y
        if ($button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or $other.ClickCount -ne 0) {
            throw 'Stale name-search result emitted mouse-button input'
        }
        Remove-Item -LiteralPath $privacyFile
        Until 'worker ready after changed-policy selection rejection' 3500 { (Worker-PreparedCount) -gt $readyBeforePolicyEdit }

        # A fresh modal session provides the timing budget for both the
        # negative transition and the independent provider read.
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'initial badge before the rename control' 2000 { Has-Label }
        foreach ($vk in @(0x76, 0x54, 0x45, 0x53, 0x54, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 100
        }
        Until 'original name matched before rename' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Pump 120
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'stale probe explicitly armed and focused target' 1500 {
            (Get-FocusedButton) -eq 'target'
        }
        # Do not recreate the WinForms handle or change its bounds. This
        # stale result would pass only a runtime-ID/point equality check.
        $previousPrepared = Worker-PreparedCount
        $replacement = 'Archive target'
        $button.SetName($replacement)
        $changedTarget = Get-IndependentPoint $button -IncludeIdentity
        if ($changedTarget.name -cne $replacement -or
            $changedTarget.runtime_id -cne $originalTarget.runtime_id -or
            $changedTarget.x -ne $originalTarget.x -or $changedTarget.y -ne $originalTarget.y -or
            (Get-FocusedButton) -ne 'target') {
            throw 'Renamed-result control did not preserve the same live point, runtime ID, and painted result'
        }
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'same-control rename refuses the stale armed result' 2000 {
            Select-String -LiteralPath $readyLog -SimpleMatch 'semantic session cancelled: Semantic search result changed; search again' -Quiet
        }
        Pump 550
        Assert-Foreground
        Assert-Cursor $start.X $start.Y
        if ($form.ClickCount -ne 0 -or $button.MouseDownCount -ne 0 -or
            $button.MouseUpCount -ne 0 -or $other.MouseDownCount -ne 0 -or
            $other.MouseUpCount -ne 0 -or (Has-Label)) {
            throw 'Stale search moved the cursor, clicked, or kept an actionable badge'
        }
        # Restore and submit again; do not treat rejection alone as a pass.
        $button.SetName($targetText)
        Until 'fresh worker after renamed-result rejection' 3500 {
            (Worker-PreparedCount) -gt $previousPrepared
        }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'two native labels visible' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (Test-BadgePanel $image $other) }
            finally { $image.Dispose() }
        }
        Save-Fixture 'parity-two-labels.png'
        # A persisted route cannot grant app identity to this unpackaged WinForms
        # process. The real hook/worker must close instead of presenting the alias.
        $aliasPath = Join-Path $isolatedLocal 'clickless\semantic-aliases.toml'
        [IO.File]::WriteAllText($aliasPath, @'
version = 1
[[labels]]
scope = { app = "Fixture.Test_publisher!App", profile = "windows-user", build = "Fixture.Test_1.0.0.0_x64__publisher" }
route = ["FixtureWindow", "Control"]
role = "button"
label = "g"
'@)
        [SemanticOracle]::Key($form.Handle, 0x7a, $nonce)
        Until 'saved labels rejected for real unpackaged provider' 2000 {
            Select-String -LiteralPath $readyLog -SimpleMatch 'semantic session cancelled: Provider unavailable' -Quiet
        }
        Assert-Cursor $start.X $start.Y
        # A previously valid saved key cannot move or click after rejection.
        [SemanticOracle]::Key($form.Handle, 0x47, $nonce)
        Pump 120
        Assert-Cursor $start.X $start.Y
        if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
            throw 'Do not begin a read-only preview over a previous hint surface'
        }
        # Preview uses its own contained authenticated worker and emits
        # only a sanitized denial for our real but unpackaged app.
        $cli = Join-Path (Split-Path $Executable -Parent) 'clicklessctl.exe'
        if (-not (Test-Path -LiteralPath $cli -PathType Leaf)) { throw 'Packaged console fixture unavailable' }
        $probeInfo = New-Object Diagnostics.ProcessStartInfo
        $probeInfo.FileName = $cli
        $probeInfo.Arguments = '--preview-semantic-aliases'
        $probeInfo.CreateNoWindow = $true
        $probeInfo.UseShellExecute = $false
        $probeInfo.RedirectStandardOutput = $true
        $probeInfo.RedirectStandardError = $true
        $previewBefore = [IO.File]::ReadAllText($aliasPath)
        $probe = [Diagnostics.Process]::Start($probeInfo)
        try {
            if (-not $probe.WaitForExit(9500)) {
                $probe.Kill()
                throw 'Alias console preview exceeded its native fixture deadline'
            }
            $probeOut = $probe.StandardOutput.ReadToEnd()
            $probeErr = $probe.StandardError.ReadToEnd()
            if ($probe.ExitCode -ne 1 -or
                $probeOut -notmatch 'not an attested same-user packaged app.*No labels activated' -or
                ("$probeOut $probeErr") -match 'Fixture.Test|FixtureWindow|LocalAppData|runtime.?id') {
                throw 'Alias console preview did not supply a redacted unpackaged-app denial'
            }
        } finally {
            if (-not $probe.HasExited) { $probe.Kill() }
            $probe.Dispose()
        }
        Assert-Foreground
        Assert-Cursor $start.X $start.Y
        if ([IO.File]::ReadAllText($aliasPath) -cne $previewBefore) {
            throw 'Read-only alias console preview modified the saved rules'
        }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'regular discovery still available after saved-label rejection' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (Test-BadgePanel $image $other) }
            finally { $image.Dispose() }
        }
        Remove-Item -LiteralPath $aliasPath
        # Both names contain the literal 'st' regardless of the e variants.
        foreach ($vk in @(0x76, 0x53, 0x54, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 100
        }
        Until 'two search matches, no implicit focus' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return ((Test-BadgePanel $image $other) -and (Test-BadgePanel $image $button)) }
            finally { $image.Dispose() }
        }
        $script:searchProfile = $null
        Until 'private search profiling receipt' 2000 {
            $line = Select-String -LiteralPath $readyLog -SimpleMatch 'semantic search provider metrics:' |
                Select-Object -Last 1
            if ($null -eq $line) { return $false }
            $script:searchProfile = [regex]::Match($line.Line,
                'metadata_batches=(\d+) metadata_fallbacks=(\d+) protection_checks=(\d+) name_reads=(\d+) elapsed_us=(\d+)')
            return $script:searchProfile.Success
        }
        $searchCounts = @{
            metadata_batches = [int]$script:searchProfile.Groups[1].Value
            metadata_fallbacks = [int]$script:searchProfile.Groups[2].Value
            protection_checks = [int]$script:searchProfile.Groups[3].Value
            name_reads = [int]$script:searchProfile.Groups[4].Value
            elapsed_us = [int]$script:searchProfile.Groups[5].Value
        }
        if ($searchCounts.name_reads -lt 2 -or
            $searchCounts.name_reads -gt $searchCounts.protection_checks -or
            $searchCounts.protection_checks -gt $searchCounts.metadata_batches -or
            $searchCounts.metadata_fallbacks -gt $searchCounts.metadata_batches) {
            throw 'Search profile did not attest metadata and live protection before name reads'
        }
        $searchCounts | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'parity-search-profile.json')
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'Tab visibly focuses a match' 1500 { (Get-FocusedButton) -ne 'neither' }
        $firstFocus = Get-FocusedButton
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x28, $nonce)
        Until 'Down visibly focuses the next match' 1500 {
            $focused = Get-FocusedButton
            $focused -ne 'neither' -and $focused -ne $firstFocus
        }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x26, $nonce)
        Until 'Up returns to the original visibly focused match' 1500 {
            (Get-FocusedButton) -eq $firstFocus
        }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x28, $nonce)
        Until 'Down moves to the second match before Shift+Tab' 1500 {
            $focused = Get-FocusedButton
            $focused -ne 'neither' -and $focused -ne $firstFocus
        }
        [SemanticOracle]::ShiftTab($form.Handle, $nonce)
        Until 'Shift+Tab returns to the previous visible ranked target' 1500 {
            (Get-FocusedButton) -eq $firstFocus
        }
        Assert-Cursor $start.X $start.Y
        Save-Fixture 'parity-ranked-focus.png'
        # Edit the current query, then clear it before the existing typo test.
        [SemanticOracle]::Key($form.Handle, 0x76, $nonce)
        Pump 100
        [SemanticOracle]::Key($form.Handle, 0x76, $nonce)
        Pump 100
        Until 'query editor clears actionable badges and focus' 1000 {
            if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
            $image = Capture-Fixture
            try {
                return (-not (Test-BadgePanel $image $button) -and
                        -not (Test-BadgePanel $image $other) -and
                        -not (Test-FocusedBadge $image $button) -and
                        -not (Test-FocusedBadge $image $other))
            } finally { $image.Dispose() }
        }
        Assert-Cursor $start.X $start.Y
        # “tesx” does not match. Correct it in the same window and generation.
        foreach ($vk in @(0x54, 0x45, 0x53, 0x58)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 100
        }
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'no matches returns to editable search' 2000 {
            [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                (Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: search retry presented' -Quiet)
        }
        if (Has-Label) { throw 'No-match search left an actionable badge visible' }
        Assert-Cursor $start.X $start.Y
        if ($button.ClickCount -ne 0 -or $other.ClickCount -ne 0) {
            throw 'Search without matches unexpectedly clicked'
        }
        Save-Fixture 'parity-no-match.png'
        # Send the corrective edits back-to-back without waiting for an overlay
        # paint. Enter remains separate from those non-invoking edits.
        [SemanticOracle]::Key($form.Handle, 0x08, $nonce)
        [SemanticOracle]::Key($form.Handle, 0x54, $nonce)
        Pump 100
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or (Has-Label)) {
            throw 'Rapid typo correction closed search or exposed an actionable badge'
        }
        # Undo both repairs to restore "tesx". Only a later Enter may submit it.
        $retryBeforeUndo = @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: search retry presented').Count
        [SemanticOracle]::Key($form.Handle, 0x73, $nonce)
        [SemanticOracle]::Key($form.Handle, 0x73, $nonce)
        Pump 100
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or (Has-Label)) {
            throw 'Undo exposed a result before explicit submit'
        }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'undo restored the original non-matching draft' 2000 {
            [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                (@(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: search retry presented').Count -gt $retryBeforeUndo)
        }
        if (Has-Label) { throw 'Undo-restored no-match draft exposed a badge' }
        Save-Fixture 'parity-search-after-undo.png'
        # Redo survives a no-match submission, but cannot itself run a query.
        [SemanticOracle]::Key($form.Handle, 0x74, $nonce)
        [SemanticOracle]::Key($form.Handle, 0x74, $nonce)
        Pump 100
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or (Has-Label)) {
            throw 'Redo exposed a result before explicit submit'
        }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'only the matching native name remains' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-Cursor $start.X $start.Y
        Save-Fixture 'parity-filtered-label.png'

        # Deliberately swap letters. The offer is derived only from "tset"
        # and must never turn into a search or selection on its own.
        foreach ($vk in @(0x76, 0x76, 0x54, 0x53, 0x45, 0x54, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 90
        }
        Until 'one text-only adjacent-swap offer was painted' 2000 {
            [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                (Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: query swap offer presented' -Quiet)
        }
        if (Has-Label) { throw 'Typo offer exposed an actionable badge' }
        Assert-Cursor $start.X $start.Y
        Save-Fixture 'parity-swap-offer.png'
        $readsBeforeTab = @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic search provider metrics:').Count
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Pump 150
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or
            (Has-Label) -or
            @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic search provider metrics:').Count -ne $readsBeforeTab) {
            throw 'Tab lost the draft or started a search before explicit Enter'
        }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'explicit submit of the corrected draft finds only the native target' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-Cursor $start.X $start.Y

        # Reopen, clear, then mistype 'texst'. Home, Right, Right and
        # Delete fix the middle without replacing the suffix or activating a badge.
        foreach ($vk in @(0x76, 0x76, 0x54, 0x45, 0x58, 0x53, 0x54)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 65
        }
        foreach ($vk in @(0x24, 0x27, 0x27, 0x2e)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
        }
        Pump 150
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -or (Has-Label)) {
            throw 'Middle edit submitted the query or lost the visible search editor'
        }
        Assert-Cursor $start.X $start.Y
        Save-Fixture 'parity-middle-edit.png'
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'middle edit retained suffix and matched the exact target' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-Cursor $start.X $start.Y

        # Re-enter and clear the draft, then explicitly insert U+00E9.
        # This Enter must insert only: it must not submit, move, or click.
        foreach ($vk in @(0x76, 0x76, 0x54, 0x72, 0x30, 0x30, 0x45, 0x39, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 100
        }
        if (Has-Label) { throw 'Unicode insert incorrectly submitted the search' }
        Assert-Cursor $start.X $start.Y
        if ($button.ClickCount -ne 0 -or $other.ClickCount -ne 0) {
            throw 'Unicode insert emitted input'
        }
        Save-Fixture 'parity-unicode-draft.png'
        foreach ($vk in @(0x53, 0x54, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 100
        }
        Until 'explicit Unicode query reveals only its matching label' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (-not (Test-BadgePanel $image $other)) }
            finally { $image.Dispose() }
        }
        Assert-Cursor $start.X $start.Y

        # F7 on results edits; F7 again clears. Enter an ordered fragment
        # query, replace only the incorrect word using F2, then submit. A
        # second independent query uses consecutive initials. Neither
        # returning a single result nor editing it is permission to move.
        foreach ($probe in @(
            @{ Sequence = @(0x76, 0x76, 0x54, 0x45, 0x20, 0x5a, 0x71, 0x54, 0x41) }
            @{ Sequence = @(0x76, 0x76, 0x54, 0x54) }
        )) {
            foreach ($vk in $probe.Sequence) {
                [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
                Pump 65
            }
            if (Has-Label) { throw 'Editing an abbreviation exposed an actionable badge' }
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'abbreviation reveals only its matching native button' 2000 {
                if (-not (Has-Label)) { return $false }
                $image = Capture-Fixture
                try { return (-not (Test-BadgePanel $image $other)) }
                finally { $image.Dispose() }
            }
            Assert-Cursor $start.X $start.Y
            if ($button.ClickCount -ne 0 -or $other.ClickCount -ne 0) {
                throw 'Abbreviated search automatically invoked its result'
            }
        }

        [SemanticOracle]::Key($form.Handle, 0x53, $nonce)
        Pump 150
        Assert-Cursor $start.X $start.Y
        if (-not (Has-Label)) { throw 'Hidden label unexpectedly changed the session' }
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Pump 150
        if (-not (Has-Label)) { throw 'Explicit click mode lost the matching label' }
        Assert-Cursor $start.X $start.Y
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'only the matching button visibly focused before dispatch' 1500 {
            (Get-FocusedButton) -eq 'target'
        }
        Assert-Cursor $start.X $start.Y
        $previousPrepared = Worker-PreparedCount
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'one actual click on the matching button' 2000 {
            $point = [SemanticOracle]::Cursor()
            $point.X -eq $expectedX -and $point.Y -eq $expectedY -and $button.ClickCount -eq 1
        }
        Pump 500
        Assert-Foreground
        if ($form.ClickCount -ne 1 -or $button.ClickCount -ne 1 -or
            $button.MouseDownCount -ne 1 -or $button.MouseUpCount -ne 1 -or $other.ClickCount -ne 0) {
            throw 'Expected exactly one balanced click on the matching native button'
        }
        if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
            throw 'Overlay survived committed click'
        }
        Save-Fixture 'parity-after-click.png'

        function Assert-ButtonReceipts([int]$right, [int]$middle) {
            if ($form.ClickCount -ne 1 -or $button.ClickCount -ne 1 -or
                $button.MouseDownCount -ne 1 -or $button.MouseUpCount -ne 1 -or
                $button.RightDownCount -ne $right -or $button.RightUpCount -ne $right -or
                $button.MiddleDownCount -ne $middle -or $button.MiddleUpCount -ne $middle -or
                $other.ClickCount -ne 0 -or $other.MouseDownCount -ne 0 -or
                $other.MouseUpCount -ne 0 -or $other.RightDownCount -ne 0 -or
                $other.RightUpCount -ne 0 -or $other.MiddleDownCount -ne 0 -or
                $other.MiddleUpCount -ne 0) {
                throw 'Wrong button, duplicate event, or event on the unrelated control'
            }
        }
        $rightBefore = 0
        $middleBefore = 0
        Assert-ButtonReceipts $rightBefore $middleBefore
        foreach ($trial in @(
            @{ Name = 'right'; Key = 0x73; Right = 1; Middle = 0 }
            @{ Name = 'middle'; Key = 0x74; Right = 1; Middle = 1 }
        )) {
            Until "fresh worker before $($trial.Name) click" 3500 {
                (Worker-PreparedCount) -gt $previousPrepared
            }
            Assert-Foreground
            if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot reset alternate-click cursor' }
            [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
            Until "visible label before $($trial.Name) click" 2000 { Has-Label }
            [SemanticOracle]::Key($form.Handle, [byte]$trial.Key, $nonce)
            Pump 150
            if (-not (Has-Label)) { throw 'Arming the alternate click lost the real label' }
            $beforeSelection = [SemanticOracle]::Cursor()
            if ($beforeSelection.X -ne $start.X -or $beforeSelection.Y -ne $start.Y) {
                throw 'Arming an alternate click moved the cursor'
            }
            Assert-ButtonReceipts $rightBefore $middleBefore
            $previousPrepared = Worker-PreparedCount
            [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
            Until "one balanced independent $($trial.Name) pair" 2000 {
                $point = [SemanticOracle]::Cursor()
                $point.X -eq $expectedX -and $point.Y -eq $expectedY -and
                    $button.RightUpCount -eq $trial.Right -and $button.MiddleUpCount -eq $trial.Middle
            }
            Pump 150
            Assert-Foreground
            Assert-ButtonReceipts $trial.Right $trial.Middle
            if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                throw 'Overlay survived verified alternate click'
            }
            $rightBefore = $trial.Right
            $middleBefore = $trial.Middle
        }
        Until 'fresh worker before focus fixture' 3500 {
            (Worker-PreparedCount) -gt $previousPrepared
        }
        $form.ClientSize = New-Object Drawing.Size(440, 340)
        $field = $form.AddField(120, 265, 200)
        $other.FocusControl()
        if ($field.Focused -or $field.Text -ne '') { throw 'Focus fixture did not start on the decoy' }
        $script:nativeFocus = [ordered]@{
            stage = 'before-arming'
            os_focus_before = [SemanticOracle]::FixtureKeyboardFocus($form.Handle, $field.Handle, [uint32]$PID)
            os_focus_at_receipt = $null
            field_got_focus_before = $field.GotFocusCount
            field_got_focus_delta = $null
            field_mouse_down = $null
            worker_focus_phase = $null
            worker_focus_reason = $null
            worker_focus_notification = $null
            worker_receipt_accepted = $false
            terminal_delivery_observed = $false
            deliveries = 0
            foreign_scope_cancelled = $false
            foreign_overlay_remained_hidden = $false
            retired_label_no_output_on_return = $false
        }
        $startFocus = $form.PointToScreen((New-Object Drawing.Point(30, 35)))
        if (-not [SemanticOracle]::SetCursorPos($startFocus.X, $startFocus.Y)) { throw 'Cannot reset focus cursor' }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'visible original and text-field labels' 2000 {
            if (-not (Has-Label)) { return $false }
            $image = Capture-Fixture
            try { return (Test-BadgePanel $image $field) }
            finally { $image.Dispose() }
        }
        [SemanticOracle]::Key($form.Handle, 0x79, $nonce)
        Pump 150
        $armedCursor = [SemanticOracle]::Cursor()
        if ($field.Focused -or $field.Text -ne '' -or -not (Has-Label) -or
            $armedCursor.X -ne $startFocus.X -or $armedCursor.Y -ne $startFocus.Y) {
            throw 'Arming focus changed the field, moved the pointer, or lost the visible labels'
        }
        $image = Capture-Fixture
        try {
            # Decode the real composited field badge before synthesizing its
            # key sequence. The ergonomic allocator sorts a,d,s for three
            # targets, so an assumed third home-row letter was wrong.
            $fieldLabel = Read-SemanticPaintedBadge $image $field.Left $field.Top
            if (-not $fieldLabel) { throw 'No exact visible field badge on the armed Focus frame' }
        } finally { $image.Dispose() }
        $script:nativeFocus.stage = 'selecting-painted-label'
        $preparedBeforeFocus = Worker-PreparedCount
        foreach ($letter in $fieldLabel.ToUpperInvariant().ToCharArray()) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, [byte]$letter, $nonce)
        }
        $script:nativeFocus.stage = 'awaiting-exact-focus'
        Until 'one exact keyboard focus delivery and closed session' 2000 {
            $field.Focused -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                (Focus-DeliveryCount) -eq 1
        }
        # This is independently observed user-visible focus, not a
        # claim that a retired worker scope was accepted as current.
        if ($field.GotFocusCount -ne $script:nativeFocus.field_got_focus_before + 1 -or
            [SemanticOracle]::FixtureKeyboardFocus($form.Handle,$field.Handle,[uint32]$PID) -cne 'selected-field') {
            throw 'Focus was not independently witnessed on exactly the selected native field'
        }
        $script:nativeFocus.stage = 'exact-focus-confirmed'
        if ($field.Text -ne '') { throw 'The semantic label leaked into the field' }
        $afterFocus = [SemanticOracle]::Cursor()
        if ($afterFocus.X -ne $startFocus.X -or $afterFocus.Y -ne $startFocus.Y -or $field.MouseDownCount -ne 0) {
            throw 'Focus selection moved or clicked the physical pointer'
        }
        Assert-ButtonReceipts 1 1
        [SemanticOracle]::Key($form.Handle, 0x37, $nonce)
        Until 'ordinary OS key typed into the field after focus' 1500 { $field.Text -eq '7' }
        $script:nativeFocus.stage = 'typed-after-focus'
        Save-NativeFocusEvidence
        Save-Fixture 'parity-focus-and-type.png'

        # A real foreign HWND still invalidates an armed Focus generation
        # even if the owner reactivates before the old chosen label is typed.
        $other.FocusControl()
        $seenFocus = $field.GotFocusCount
        $acceptedFocus = (Focus-DeliveryCount)
        Until 'fresh worker before armed focus invalidation' 3500 { (Worker-PreparedCount) -gt $preparedBeforeFocus }
        $preparedBeforeInterruption = Worker-PreparedCount
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'fresh visible focus-negative labels' 2000 { Has-Label }
        [SemanticOracle]::Key($form.Handle, 0x79, $nonce)
        Pump 150
        $image = Capture-Fixture
        try { $oldFocusLabel = Read-SemanticPaintedBadge $image $field.Left $field.Top }
        finally { $image.Dispose() }
        if (-not $oldFocusLabel) { throw 'No exact painted field in focus-loss control' }
        $script:nativeFocus.stage = 'armed-foreground-loss'
        $initialScopeCancellations = Foreground-CancellationCount
        Invoke-WithForeignForeground {
            param($foreignWindow)
            Until 'armed focus cancelled while different window remained foreground' 900 {
                [SemanticOracle]::GetForegroundWindow() -eq $foreignWindow -and
                    (Foreground-CancellationCount) -gt $initialScopeCancellations
            }
            $script:nativeFocus.foreign_scope_cancelled = $true
            # Catch a notice incorrectly painted after a successful hide; a
            # status that merely expires after two seconds cannot pass.
            Pump 150
            if ([SemanticOracle]::GetForegroundWindow() -ne $foreignWindow -or
                [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                throw 'The retired mode or its notice remained visible outside its original foreground'
            }
            $script:nativeFocus.foreign_overlay_remained_hidden = $true
        }
        $oldFocusLabel.ToUpperInvariant().ToCharArray() | ForEach-Object {
            [SemanticOracle]::Key($form.Handle, [byte]$_, $nonce)
        }
        Pump 150
        $pointAfterReentry = [SemanticOracle]::Cursor()
        if ($field.Focused -or $field.GotFocusCount -ne $seenFocus -or $field.Text -cne '7' -or
            $acceptedFocus -ne (Focus-DeliveryCount) -or
            $pointAfterReentry.X -ne $startFocus.X -or $pointAfterReentry.Y -ne $startFocus.Y -or $field.MouseDownCount -ne 0) {
            throw 'Retired focus label regained authority after an actual foreground transition'
        }
        Assert-ButtonReceipts 1 1
        $script:nativeFocus.retired_label_no_output_on_return = $true
        $script:nativeFocus.stage = 'focus-retired-after-foreground-loss'
        Save-NativeFocusEvidence
        Until 'fresh worker after real focus loss' 3500 { (Worker-PreparedCount) -gt $preparedBeforeInterruption }
        $originalLayout = $form.KeyboardLayout
        $fixturePointer = [SemanticOracle]::Cursor()
        $fixtureClicks = $form.ClickCount
        try {
            Assert-Foreground
            $french = $form.LoadFixtureLayout('0000040C')
            if ($french -eq $originalLayout) { throw 'French controls must run against a different starting layout' }
            $form.SetFixtureLayout($french)
            $deadKey = [SemanticFixtureHost]::FixtureDeadKey($french)
            # Hold only the visual retirement briefly if the native layout
            # notification beats the key. Hook input and action guards stay real.
            [IO.File]::WriteAllText($faultFile, 'hold-layout-retirement')
            [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
            Until 'French layout admits visible hints with Latin key evidence' 2000 { Has-Label }
            [SemanticOracle]::Key($form.Handle, 0x76, $nonce)
            Pump 100
            [SemanticOracle]::Key($form.Handle, [byte]$deadKey, $nonce)
            Pump 100
            # On AZERTY this unmodified virtual digit key is é, not 2. The
            # matched target excludes the Cyrillic lookalike, and the dead
            # key must not close, submit, alter the app, or compose text.
            [SemanticOracle]::Key($form.Handle, 0x32, $nonce)
            Pump 100
            if ($field.Text -ne '7' -or $form.ClickCount -ne $fixtureClicks) {
                throw 'Locale query input reached the foreground app or clicked'
            }
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'French direct accent yields only the expected native target' 2000 {
                if (-not (Has-Label)) { return $false }
                $image = Capture-Fixture
                try { return ((Test-BadgePanel $image $button) -and -not (Test-BadgePanel $image $other)) }
                finally { $image.Dispose() }
            }
            Save-Fixture 'parity-french-direct-accent.png'
            [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
            Until 'localized result explicitly highlighted' 1500 { (Get-FocusedButton) -eq 'target' }
            # Keep the exact foreground window, but invalidate its layout
            # before the selected result can dispatch.
            $dialogEnterBefore = $form.DialogEnterCount
            $targetClicksBefore = $button.ClickCount
            $decoyClicksBefore = $other.ClickCount
            $mouseBefore = @($button.MouseDownCount, $button.MouseUpCount, $other.MouseDownCount, $other.MouseUpCount,
                $button.RightDownCount, $button.RightUpCount, $other.RightDownCount, $other.RightUpCount,
                $button.MiddleDownCount, $button.MiddleUpCount, $other.MiddleDownCount, $other.MiddleUpCount,
                $field.MouseDownCount) -join ','
            $marker = '^semantic fixture: stale layout confirmation discarded$'
            $discardedBefore = @(Select-String -LiteralPath $readyLog -Pattern $marker).Count
            if (Test-Path -LiteralPath $faultFile) { throw 'Layout race fixture barrier was not armed' }
            $form.SwitchFixtureLayoutAndConfirm($french, $originalLayout, $nonce)
            Pump 180
            Assert-Foreground
            $overlayClosed = -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            $observed = [SemanticOracle]::Cursor()
            $mouseAfter = @($button.MouseDownCount, $button.MouseUpCount, $other.MouseDownCount, $other.MouseUpCount,
                $button.RightDownCount, $button.RightUpCount, $other.RightDownCount, $other.RightUpCount,
                $button.MiddleDownCount, $button.MiddleUpCount, $other.MiddleDownCount, $other.MiddleUpCount,
                $field.MouseDownCount) -join ','
            $layoutReceipt = [ordered]@{
                restored_layout_observed = $form.KeyboardLayout -eq $originalLayout
                visual_retirement_barrier_armed = $true
                overlay_closed = $overlayClosed
                stale_confirm_discarded = (@(Select-String -LiteralPath $readyLog -Pattern $marker).Count -eq ($discardedBefore + 1))
                pointer_unchanged = ($observed.X -eq $fixturePointer.X -and $observed.Y -eq $fixturePointer.Y)
                mouse_receipts_unchanged = $mouseBefore -ceq $mouseAfter
                dialog_enter_delta = $form.DialogEnterCount - $dialogEnterBefore
                target_click_delta = $button.ClickCount - $targetClicksBefore
                decoy_click_delta = $other.ClickCount - $decoyClicksBefore
                total_click_delta = $form.ClickCount - $fixtureClicks
            }
            $layoutReceipt | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'stale-layout-confirmation-result.json')
            if (-not $layoutReceipt.restored_layout_observed -or -not $layoutReceipt.overlay_closed -or
                -not $layoutReceipt.stale_confirm_discarded -or -not $layoutReceipt.pointer_unchanged -or
                -not $layoutReceipt.mouse_receipts_unchanged -or $layoutReceipt.dialog_enter_delta -ne 0 -or
                $layoutReceipt.target_click_delta -ne 0 -or $layoutReceipt.decoy_click_delta -ne 0 -or
                $layoutReceipt.total_click_delta -ne 0) {
                throw 'Stale localized confirmation escaped its board (see stale-layout-confirmation-result.json)'
            }
        } finally {
            if ($form.KeyboardLayout -ne $originalLayout) {
                Assert-Foreground
                $form.SetFixtureLayout($originalLayout)
            }
        }
        Until 'previous layout session fully closed' 3500 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        $ordinaryDown = $form.F12DownCount
        $ordinaryUp = $form.F12UpCount
        $ordinaryClicks = $form.ClickCount
        [SemanticOracle]::Key($form.Handle, 0x7b, $nonce)
        Until 'normal keyboard pair reaches the app after layout retirement' 1200 {
            $form.F12DownCount -eq ($ordinaryDown + 1) -and
                $form.F12UpCount -eq ($ordinaryUp + 1)
        }
        if ($form.ClickCount -ne $ordinaryClicks) { throw 'A normal key after layout retirement clicked' }
        $layoutReceipt['ordinary_keyboard_restored_after_close'] = $true
        $layoutReceipt | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'stale-layout-confirmation-result.json')
        # Real layout without the unmodified Latin label map. Use the
        # fixture's own foreground thread on this disposable desktop only.
        $nonLatinStart = [SemanticOracle]::Cursor()
        $nonLatinClickCount = $form.ClickCount
        $nonLatinDown = $button.MouseDownCount
        $nonLatinUp = $button.MouseUpCount
        $cyrillicDecoy = 'T' + [char]0x0435 + 'st decoy'
        try {
            Assert-Foreground
            $russian = $form.LoadFixtureLayout('00000419')
            if ($russian -eq $originalLayout -or [SemanticFixtureHost]::HasDirectLabelKeys($russian)) {
                throw 'Fixture did not obtain a distinct Cyrillic layout lacking direct Latin labels'
            }
            $form.SetFixtureLayout($russian)
            $workerBeforeLetter = Worker-PreparedCount
            [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
            Until 'ordinary hints with no direct Latin keys' 2500 { Has-Label }
            [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
            Until 'Cyrillic Tab paints the first actual target focus' 1500 { (Get-FocusedButton) -eq 'target' }
            # The exact virtual key used for label a with a Latin layout
            # must not activate even when this spatial target is focused.
            [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
            Until 'a Latin-position key closes without activating a spatial target' 2000 {
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            $still = [SemanticOracle]::Cursor()
            if ($still.X -ne $nonLatinStart.X -or $still.Y -ne $nonLatinStart.Y -or
                $form.ClickCount -ne $nonLatinClickCount) {
                throw 'Unsupported letter activated the focused native target'
            }
            Until 'worker ready for fresh Cyrillic activation' 3500 { (Worker-PreparedCount) -gt $workerBeforeLetter }
            [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
            Until 'fresh Cyrillic hints after cancel' 2000 { Has-Label }
            [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
            Until 'fresh Cyrillic Tab highlights only the target' 1500 { (Get-FocusedButton) -eq 'target' }
            Save-Fixture 'parity-alt-layout-tab-highlight.png'
            $still = [SemanticOracle]::Cursor()
            if ($still.X -ne $nonLatinStart.X -or $still.Y -ne $nonLatinStart.Y -or
                $form.ClickCount -ne $nonLatinClickCount) {
                throw 'Cyrillic Tab emitted output before Enter'
            }
            $workerBeforeSearch = Worker-PreparedCount
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'separate Enter moves to the exact independently verified point' 2000 {
                $moved = [SemanticOracle]::Cursor()
                $moved.X -eq $expectedX -and $moved.Y -eq $expectedY -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            if ($form.ClickCount -ne $nonLatinClickCount -or $button.MouseDownCount -ne $nonLatinDown -or
                $button.MouseUpCount -ne $nonLatinUp) {
                throw 'Alternate-layout move recorded unexpected button input'
            }

            # With exactly the same real Cyrillic layout and synthetic
            # controls, F7 must accept direct unmodified letters privately.
            # Keep a Latin-only decoy to prove it did not guess physical keys.
            $cyrillicWord = -join @([char]0x0442, [char]0x0435, [char]0x0441, [char]0x0442)
            $button.SetName($cyrillicWord)
            $other.SetName('test')
            if ((Get-IndependentPoint $button -IncludeIdentity).name -cne $cyrillicWord -or
                (Get-IndependentPoint $other -IncludeIdentity).name -cne 'test') {
                throw 'Independent UIA did not see the synthetic Cyrillic and Latin names'
            }
            Assert-Foreground
            if (-not [SemanticOracle]::SetCursorPos($nonLatinStart.X, $nonLatinStart.Y)) {
                throw 'Cannot reset native cursor to the fixture witness'
            }
            Until 'worker ready for Cyrillic F7 query' 3500 { (Worker-PreparedCount) -gt $workerBeforeSearch }
            $beforeCyrillicMetrics = @(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count
            $beforeCyrillicField = $field.Text
            $localizedDraftPaint = 'semantic fixture: localized draft painted'
            $beforeCyrillicPaint = @(Select-String -LiteralPath $readyLog -SimpleMatch $localizedDraftPaint).Count
            $script:cyrillicKeystrokes = 0
            function Cyrillic-Key([byte]$vk) {
                Assert-Foreground
                [SemanticOracle]::Key($form.Handle, $vk, $nonce)
                $script:cyrillicKeystrokes++
            }
            $cyrillicTargetClicks = $button.ClickCount
            $cyrillicDecoyClicks = $other.ClickCount
            $cyrillicDecoyDown = $other.MouseDownCount
            $cyrillicDecoyUp = $other.MouseUpCount
            $cyrillicDialogEnter = $form.DialogEnterCount
            $cyrillicWorkflow = [Diagnostics.Stopwatch]::StartNew()
            Cyrillic-Key 0x77
            Until 'ordinary Cyrillic-layout hints before F7' 2000 { Has-Label }
            $editorMarker = 'semantic fixture: search editor opened'
            $editorBefore = @(Select-String -LiteralPath $readyLog -SimpleMatch $editorMarker).Count
            Cyrillic-Key 0x76
            Until 'native Cyrillic search editor presented before typing' 1500 {
                @(Select-String -LiteralPath $readyLog -SimpleMatch $editorMarker).Count -eq ($editorBefore + 1)
            }
            $cyrillicTypo = -join @($cyrillicWord[0], $cyrillicWord[2], $cyrillicWord[1], $cyrillicWord[3])
            $cyrillicEditOrdinal = 0
            $firstGlyph = [Diagnostics.Stopwatch]::StartNew()
            foreach ($letter in $cyrillicTypo.ToCharArray()) {
                $cyrillicEditOrdinal++
                Cyrillic-Key ([SemanticFixtureHost]::PlainFixtureLetter($letter, $russian))
                # This is a deliberate-key workflow proof, not the separate
                # burst-input test. A missing real key is never resent.
                Until "native Cyrillic glyph ${cyrillicEditOrdinal} painted once" 1500 {
                    @(Select-String -LiteralPath $readyLog -SimpleMatch $localizedDraftPaint).Count -eq
                        ($beforeCyrillicPaint + $cyrillicEditOrdinal)
                }
                if ($cyrillicEditOrdinal -eq 1) { $firstGlyph.Stop() }
            }
            # Read only the actual opaque query row of the isolated
            # daemon's foreground-owned overlay, not a private desktop.
            Assert-Foreground
            $bounds = [SemanticOracle]::VisibleOverlayBounds($labelTitle, [uint32]$daemon.Id)
            $queryWidth = $bounds.Right - $bounds.Left
            if ($bounds.Bottom - $bounds.Top -ne 108 -or $queryWidth -lt 320 -or $queryWidth -gt 768) {
                throw 'Native Unicode preview did not paint a bounded query-only frame'
            }
            $queryCrop = New-Object Drawing.Bitmap($queryWidth, 36)
            $queryGraphics = [Drawing.Graphics]::FromImage($queryCrop)
            try {
                $queryDc = $queryGraphics.GetHdc()
                try {
                    [SemanticOracle]::Capture($queryDc, $bounds.Left, ($bounds.Top + 36), $queryWidth, 36)
                } finally { $queryGraphics.ReleaseHdc($queryDc) }
                Assert-Foreground
                $afterCrop = [SemanticOracle]::VisibleOverlayBounds($labelTitle, [uint32]$daemon.Id)
                if ($afterCrop.Left -ne $bounds.Left -or $afterCrop.Top -ne $bounds.Top -or
                    $afterCrop.Right -ne $bounds.Right -or $afterCrop.Bottom -ne $bounds.Bottom) {
                    throw 'Query capture failed the native overlay bounds witness'
                }
                $leftInk = $queryWidth
                $rightInk = -1
                for ($x = 4; $x -lt $queryWidth - 4; $x++) {
                    for ($y = 4; $y -lt 32; $y++) {
                        $pixel = $queryCrop.GetPixel($x,$y)
                        if ($pixel.R -ge 185 -and $pixel.G -ge 185 -and $pixel.B -ge 185) {
                            $leftInk = [Math]::Min($leftInk, $x)
                            $rightInk = [Math]::Max($rightInk, $x)
                        }
                    }
                }
                # Four glyphs and a caret are much narrower than the
                # code-point fallback of four Unicode code points.
                $inkWidth = $rightInk - $leftInk + 1
                if ($inkWidth -lt 22 -or $inkWidth -gt 110 -or
                    [Math]::Abs(($leftInk + $rightInk) - $queryWidth) -gt 10) {
                    throw 'Composited draft row was blank, off-center or still showing code point text'
                }
                $queryCrop.Save((Join-Path $Evidence 'parity-cyrillic-native-draft.png'), [Drawing.Imaging.ImageFormat]::Png)
            } finally {
                $queryGraphics.Dispose()
                $queryCrop.Dispose()
            }
            $still = [SemanticOracle]::Cursor()
            if ($still.X -ne $nonLatinStart.X -or $still.Y -ne $nonLatinStart.Y -or
                $form.ClickCount -ne $nonLatinClickCount -or $field.Text -cne $beforeCyrillicField -or
                @(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count -ne $beforeCyrillicMetrics) {
                throw 'Cyrillic text escaped the explicitly opened search draft or submitted early'
            }
            $cyrillicSwapMarker = 'semantic fixture: query swap offer presented'
            $cyrillicSwapBefore = @(Select-String -LiteralPath $readyLog -SimpleMatch $cyrillicSwapMarker).Count
            $cyrillicLatency = [Diagnostics.Stopwatch]::StartNew()
            Cyrillic-Key 0x0d
            Until 'Cyrillic typo offers a same-alphabet text-only edit' 2000 {
                @(Select-String -LiteralPath $readyLog -SimpleMatch $cyrillicSwapMarker).Count -eq ($cyrillicSwapBefore + 1) -and
                    @(Select-String -LiteralPath $readyLog -SimpleMatch $localizedDraftPaint).Count -gt ($beforeCyrillicPaint + 4) -and
                    -not (Has-Label)
            }
            $cyrillicLatency.Stop()
            $cyrillicOfferPaint = @(Select-String -LiteralPath $readyLog -SimpleMatch $localizedDraftPaint).Count
            Cyrillic-Key 0x09
            Until 'Tab corrected the Cyrillic draft without a second provider query' 1500 {
                @(Select-String -LiteralPath $readyLog -SimpleMatch $localizedDraftPaint).Count -gt $cyrillicOfferPaint -and
                    @(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count -eq ($beforeCyrillicMetrics + 1) -and
                    -not (Has-Label)
            }
            $still = [SemanticOracle]::Cursor()
            if ($still.X -ne $nonLatinStart.X -or $still.Y -ne $nonLatinStart.Y -or
                $form.ClickCount -ne $nonLatinClickCount -or $field.Text -cne $beforeCyrillicField) {
                throw 'The corrected Cyrillic draft produced output before a second Enter'
            }
            Cyrillic-Key 0x0d
            Until 'unmodified Cyrillic finds its own name only after separate Enter' 2000 {
                if (@(Select-String -LiteralPath $readyLog -SimpleMatch $nameMetrics).Count -ne ($beforeCyrillicMetrics + 2)) { return $false }
                if (-not (Has-Label)) { return $false }
                $image = Capture-Fixture
                try { return ((Test-BadgePanel $image $button) -and -not (Test-BadgePanel $image $other)) }
                finally { $image.Dispose() }
            }
            if ((Get-FocusedButton) -ne 'neither') { throw 'Corrected query was implicitly selected' }
            $armPaintBefore = @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: labels presented').Count
            Cyrillic-Key 0x0d
            Until 'separate Enter arms primary click without selecting the Cyrillic result' 1500 {
                @(Select-String -LiteralPath $readyLog -SimpleMatch 'semantic fixture: labels presented').Count -eq ($armPaintBefore + 1) -and
                    (Get-FocusedButton) -eq 'neither'
            }
            Cyrillic-Key 0x09
            Until 'Cyrillic name result explicitly highlighted without clicks' 1500 { (Get-FocusedButton) -eq 'target' }
            $still = [SemanticOracle]::Cursor()
            if ($still.X -ne $nonLatinStart.X -or $still.Y -ne $nonLatinStart.Y -or
                $form.ClickCount -ne $nonLatinClickCount -or $field.Text -cne $beforeCyrillicField) {
                throw 'Cyrillic filtered badge acted before a separate selection'
            }
            Save-Fixture 'parity-alt-layout-cyrillic-search.png'
            if ($button.MouseDownCount -ne $nonLatinDown -or $button.MouseUpCount -ne $nonLatinUp -or
                $other.MouseDownCount -ne $cyrillicDecoyDown -or $other.MouseUpCount -ne $cyrillicDecoyUp -or
                $form.DialogEnterCount -ne $cyrillicDialogEnter) {
                throw 'Cyrillic arming or highlight delivered premature native input'
            }
            $workerBeforeCyrillicConfirm = Worker-PreparedCount
            $cyrillicConfirm = [Diagnostics.Stopwatch]::StartNew()
            Cyrillic-Key 0x0d
            Until 'fresh Cyrillic confirmation delivers one native button release' 2000 {
                Assert-Foreground
                $button.MouseUpCount -eq ($nonLatinUp + 1) -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            $cyrillicConfirm.Stop()
            $cyrillicWorkflow.Stop()
            $point = [SemanticOracle]::Cursor()
            if ($point.X -ne $expectedX -or $point.Y -ne $expectedY -or
                -not [SemanticOracle]::ExactFixtureChildHit($form.Handle, $button.Handle, [uint32]$PID, $point.X, $point.Y) -or
                $button.ClickCount -ne ($cyrillicTargetClicks + 1) -or $button.MouseDownCount -ne ($nonLatinDown + 1) -or
                $other.ClickCount -ne $cyrillicDecoyClicks -or $form.ClickCount -ne ($nonLatinClickCount + 1) -or
                $other.MouseDownCount -ne $cyrillicDecoyDown -or $other.MouseUpCount -ne $cyrillicDecoyUp -or
                $field.Text -cne $beforeCyrillicField -or $form.DialogEnterCount -ne $cyrillicDialogEnter) {
                throw 'Cyrillic typo confirmation failed the exact native point/button/input receipt'
            }
            [ordered]@{
                source = $env:GITHUB_SHA
                exact_child_primary_click = $true
                no_preconfirmation_pointer_or_button_output = $true
                no_latin_decoy_input = $true
                quiet_independent_point = $true
                workflow_keystrokes = $script:cyrillicKeystrokes
                first_key_to_native_glyph_ms = [Math]::Round($firstGlyph.Elapsed.TotalMilliseconds, 3)
                first_submit_to_swap_offer_ms = [Math]::Round($cyrillicLatency.Elapsed.TotalMilliseconds, 3)
                confirm_to_exact_click_and_close_ms = [Math]::Round($cyrillicConfirm.Elapsed.TotalMilliseconds, 3)
                workflow_elapsed_ms = [Math]::Round($cyrillicWorkflow.Elapsed.TotalMilliseconds, 3)
                timing_scope = 'fixture inputs and visual checkpoints; includes deliberate waits, screenshot and poll work'
            } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'parity-cyrillic-confirmed-click.json')
        } finally {
            $button.SetName($targetText)
            $other.SetName($cyrillicDecoy)
            if ($form.KeyboardLayout -ne $originalLayout) {
                Assert-Foreground
                $form.SetFixtureLayout($originalLayout)
            }
        }
        $pageStartPoint = [SemanticOracle]::Cursor()
        $pageStartClicks = $form.ClickCount
        $form.ClientSize = New-Object Drawing.Size(620, 430)
        $button.SetBounds(120, 290, 200, 55)
        $other.SetBounds(120, 350, 200, 55)
        $paging = @()
        for ($idx = 0; $idx -lt 14; $idx++) {
            $control = $form.AddButton(("Paging {0:00}" -f $idx))
            # A button of odd width gives the managed UIA oracle a
            # half-pixel center, but native UIA delivers an integer POINT.
            # Use an even-sized fixture so exact comparison needs no tolerance.
            $control.SetBounds((14 + 145 * ($idx % 4)), (14 + 54 * [Math]::Floor($idx / 4)), 126, 42)
            $paging += $control
        }
        Pump 100
        $quietRankedPoints = @(Get-QuietRankedPoints $paging)
        Until 'worker prepared before independent dense-search activation' 3500 {
            (Worker-PreparedCount) -gt $workerBeforeCyrillicConfirm
        }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'all 14 new WinForms controls have physical labels' 2500 {
            (Get-RankedSearchPaint $paging).visible.Count -eq 14
        }
        foreach ($vk in @(0x76, 0x50, 0x41, 0x47, 0x49, 0x4e, 0x47, 0x0d)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 85
        }
        Until 'first bounded page of 12 ranked labels' 2500 {
            (Get-RankedSearchPaint $paging).visible.Count -eq 12
        }
        $firstPage = (Get-RankedSearchPaint $paging).visible
        [SemanticOracle]::Key($form.Handle, 0x22, $nonce)
        Until 'last page has exactly the two omitted results' 1500 {
            $next = (Get-RankedSearchPaint $paging).visible
            $next.Count -eq 2 -and @($next | Where-Object { $firstPage -contains $_ }).Count -eq 0
        }
        $lastPage = (Get-RankedSearchPaint $paging).visible
        $script:initialEdge = $null
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'first result on the last page is independently highlighted' 1500 {
            $paint = Get-RankedSearchPaint $paging
            if (($paint.visible -join ',') -ne ($lastPage -join ',') -or
                $paint.focused -ne $lastPage[0]) { return $false }
            $script:initialEdge = $paint.focused
            return $true
        }
        [SemanticOracle]::ShiftTab($form.Handle, $nonce)
        Until 'reverse tab highlights the last visible result on the first page' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($firstPage -join ',')) -and $paint.focused -eq $firstPage[-1]
        }
        Save-Fixture 'parity-ranked-edge-backward.png'
        [SemanticOracle]::Key($form.Handle, 0x28, $nonce)
        Until 'Down crosses forward to the same first visible last-page result' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($lastPage -join ',')) -and $paint.focused -eq $script:initialEdge
        }
        Save-Fixture 'parity-ranked-edge-forward.png'
        $afterEdge = [SemanticOracle]::Cursor()
        if ($afterEdge.X -ne $pageStartPoint.X -or $afterEdge.Y -ne $pageStartPoint.Y -or
            $form.ClickCount -ne $pageStartClicks) {
            throw 'Cross-page keyboard navigation moved or clicked'
        }
        [SemanticOracle]::Key($form.Handle, 0x24, $nonce)
        Until 'Home restores precisely the first set without choosing' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($firstPage -join ',')) -and $paint.focused -eq -1
        }
        # Arm Click explicitly on page one; End must discard that mode and
        # focus. A later page-two Tab/Enter uses the new Move state only.
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Pump 100
        [SemanticOracle]::Key($form.Handle, 0x23, $nonce)
        Until 'End restores the last set with no stale focus' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($lastPage -join ',')) -and $paint.focused -eq -1
        }
        # Occupied result view: use a real key and actual composited pixels,
        # not the internal rank array, to attest one-result inspection.
        $densityTimer = [Diagnostics.Stopwatch]::StartNew()
        $keys = 0
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce); $keys++
        Until 'last page edge is physically highlighted before inspection' 1500 {
            $paint = Get-RankedSearchPaint $paging
            $paint.visible.Count -eq 2 -and $paint.focused -eq $lastPage[0]
        }
        [SemanticOracle]::Key($form.Handle, 0x72, $nonce); $keys++
        Until 'F3 paints only the same ranked result and clears its old highlight' 1500 {
            $paint = Get-RankedSearchPaint $paging
            $paint.visible.Count -eq 1 -and $paint.visible[0] -eq $lastPage[0] -and $paint.focused -eq -1
        }
        Save-Fixture 'parity-ranked-inspect-one.png'
        [SemanticOracle]::Key($form.Handle, 0x22, $nonce); $keys++
        Until 'PageDown paints the other result on its own without choosing it' 1500 {
            $paint = Get-RankedSearchPaint $paging
            $paint.visible.Count -eq 1 -and $paint.visible[0] -eq $lastPage[1] -and $paint.focused -eq -1
        }
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce); $keys++
        Until 'Tab highlights only the one freshly painted result' 1500 {
            $paint = Get-RankedSearchPaint $paging
            $paint.visible.Count -eq 1 -and $paint.visible[0] -eq $lastPage[1] -and $paint.focused -eq $lastPage[1]
        }
        [SemanticOracle]::ShiftTab($form.Handle, $nonce); $keys++
        Until 'reverse Tab traverses the previous one-result view after paint' 1500 {
            $paint = Get-RankedSearchPaint $paging
            $paint.visible.Count -eq 1 -and $paint.visible[0] -eq $lastPage[0] -and $paint.focused -eq $lastPage[0]
        }
        [SemanticOracle]::Key($form.Handle, 0x72, $nonce); $keys++
        Until 'F3 restores the original last page but not its old highlight' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($lastPage -join ',')) -and $paint.focused -eq -1
        }
        $densityTimer.Stop()
        $beforePagedAction = [SemanticOracle]::Cursor()
        if ($beforePagedAction.X -ne $pageStartPoint.X -or $beforePagedAction.Y -ne $pageStartPoint.Y -or
            $form.ClickCount -ne $pageStartClicks) {
            throw 'Paging or arming an action moved or clicked'
        }
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        $script:pagedFocus = $null
        Until 'Tab paints the newly chosen target on the last page' 1500 {
            $paint = Get-RankedSearchPaint $paging
            if (($paint.visible -join ',') -ne ($lastPage -join ',') -or
                $paint.focused -ne $lastPage[0]) { return $false }
            $script:pagedFocus = $paging[$paint.focused]
            return $true
        }
        $pageDestination = $quietRankedPoints[$lastPage[0]]
        # Do not ask UIA for a new expected point through the painted badge.
        # The small ranked button's center falls inside the 64x36 overlay cell.
        # The dispatch itself hides the overlay before verifying the point.
        $preparedBeforePageEnter = Worker-PreparedCount
        $mouseBeforePageEnter = @($script:pagedFocus.MouseDownCount, $script:pagedFocus.MouseUpCount,
            $script:pagedFocus.RightDownCount, $script:pagedFocus.RightUpCount,
            $script:pagedFocus.MiddleDownCount, $script:pagedFocus.MiddleUpCount) -join ','
        try {
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'new page result reached its unobstructed independent point' 1800 {
                Assert-Foreground
                $cursor = [SemanticOracle]::Cursor()
                $cursor.X -eq $pageDestination.X -and $cursor.Y -eq $pageDestination.Y -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id) -and
                    [SemanticOracle]::ExactFixtureChildHit($form.Handle,$script:pagedFocus.Handle,[uint32]$PID,$cursor.X,$cursor.Y)
            }
        } finally {
            $actualRankedPoint = [SemanticOracle]::Cursor()
            $mouseAfterPageEnter = @($script:pagedFocus.MouseDownCount, $script:pagedFocus.MouseUpCount,
                $script:pagedFocus.RightDownCount, $script:pagedFocus.RightUpCount,
                $script:pagedFocus.MiddleDownCount, $script:pagedFocus.MiddleUpCount) -join ','
            [ordered]@{
                quiet_reference_count = $quietRankedPoints.Count
                independent_points_integral = $true
                exact_reference_match = ($actualRankedPoint.X -eq $pageDestination.X -and $actualRankedPoint.Y -eq $pageDestination.Y)
                exact_child_hit = [SemanticOracle]::ExactFixtureChildHit($form.Handle,$script:pagedFocus.Handle,[uint32]$PID,$actualRankedPoint.X,$actualRankedPoint.Y)
                stayed_at_prior_point = ($actualRankedPoint.X -eq $pageStartPoint.X -and $actualRankedPoint.Y -eq $pageStartPoint.Y)
                offset_from_quiet_reference = @(([long]$actualRankedPoint.X - $pageDestination.X), ([long]$actualRankedPoint.Y - $pageDestination.Y))
                mouse_button_counts_unchanged = $mouseBeforePageEnter -ceq $mouseAfterPageEnter
                click_delta = $form.ClickCount - $pageStartClicks
            } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'ranked-point-dispatch-result.json')
        }
        if ($form.ClickCount -ne $pageStartClicks -or $mouseBeforePageEnter -cne $mouseAfterPageEnter) {
            throw 'A Click armed on the previous page escaped onto the new target'
        }
        [ordered]@{
            first_page_count = $firstPage.Count
            last_page_count = $lastPage.Count
            reverse_highlighted_exact_first_page_edge = $true
            forward_highlighted_exact_last_page_edge = $true
            page_jump_cleared_previous_focus = $true
            navigation_no_pointer_or_click = $true
            final_enter_verified_pointer_only = $true
            inspection_one_result_no_inherited_focus = $true
            inspection_reverse_browsing_then_restore_no_output = $true
            inspection_workflow_keystrokes = $keys
            inspection_workflow_elapsed_ms = [Math]::Round($densityTimer.Elapsed.TotalMilliseconds, 3)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'ranked-page-navigation-result.json')
        # Browse first, then arm the visible choice. On a fresh second
        # page, do not return to the page start to switch to click mode.
        $rankedArmCursor = [SemanticOracle]::Cursor()
        $rankedArmTotal = $form.ClickCount
        $watchedRankedControls = @($button, $other) + $paging
        function Read-RankedMouseEvents($control) {
            @($control.ClickCount, $control.MouseDownCount, $control.MouseUpCount,
                $control.RightDownCount, $control.RightUpCount, $control.MiddleDownCount, $control.MiddleUpCount)
        }
        $rankedMouseBefore = @{}
        foreach ($control in $watchedRankedControls) {
            $rankedMouseBefore[$control.Handle.ToInt64()] = @(Read-RankedMouseEvents $control)
        }
        function Assert-RankedArmQuiet {
            Assert-Foreground
            Assert-CursorPosition $rankedArmCursor.X $rankedArmCursor.Y
            if ($form.ClickCount -ne $rankedArmTotal) { throw 'Ranked click arming emitted an unexpected click' }
            foreach ($control in $watchedRankedControls) {
                $events = @(Read-RankedMouseEvents $control) -join ','
                if ($events -cne ($rankedMouseBefore[$control.Handle.ToInt64()] -join ',')) {
                    throw 'Ranked action mode or browse emitted native button events'
                }
            }
        }
        Until 'fresh worker after the existing ranked move-only proof' 3500 { (Worker-PreparedCount) -gt $preparedBeforePageEnter }
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'fresh ranked click workflow starts on ordinary hints' 2300 {
            (Get-RankedSearchPaint $paging).visible.Count -eq 14
        }
        foreach ($vk in @(0x76, 0x50, 0x41, 0x47, 0x49, 0x4e, 0x47, 0x0d)) {
            Assert-Foreground
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            Pump 85
        }
        Until 'fresh query paints first page with nothing highlighted' 2500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($firstPage -join ',')) -and $paint.focused -eq -1
        }
        [SemanticOracle]::Key($form.Handle, 0x23, $nonce)
        Until 'page jump paints only the last ranked pair' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($lastPage -join ',')) -and $paint.focused -eq -1
        }
        [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
        Until 'Tab highlights the first visible last-page result' 1500 { (Get-RankedSearchPaint $paging).focused -eq $lastPage[0] }
        [SemanticOracle]::Key($form.Handle, 0x28, $nonce)
        $pickedIndex = $lastPage[-1]
        $pickedControl = $paging[$pickedIndex]
        $pickedPoint = $quietRankedPoints[$pickedIndex]
        Until 'Down highlights the second intended last-page result' 1500 { (Get-RankedSearchPaint $paging).focused -eq $pickedIndex }
        if ($pickedPoint.X -eq $rankedArmCursor.X -and $pickedPoint.Y -eq $rankedArmCursor.Y) {
            throw 'Ranked selection is not distinguishable from the previous Move'
        }
        Assert-RankedArmQuiet
        $armMarker = 'semantic fixture: primary mode repainted same focus'
        $armBefore = @(Select-String -LiteralPath $readyLog -SimpleMatch $armMarker).Count
        $timer = [Diagnostics.Stopwatch]::StartNew()
        [SemanticOracle]::Key($form.Handle, 0x70, $nonce)
        Until 'F1 arms the exact highlighted last-page control without selecting' 1500 {
            $paint = Get-RankedSearchPaint $paging
            (($paint.visible -join ',') -eq ($lastPage -join ',')) -and $paint.focused -eq $pickedIndex -and
                @(Select-String -LiteralPath $readyLog -SimpleMatch $armMarker).Count -eq ($armBefore + 1)
        }
        $armMs = $timer.Elapsed.TotalMilliseconds
        Assert-RankedArmQuiet
        Save-Fixture 'ranked-primary-after-highlight.png'
        $timer.Restart()
        [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
        Until 'separate Enter dispatches exactly one click to the armed result' 2000 {
            ($form.ClickCount -eq ($rankedArmTotal + 1)) -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        $confirmMs = $timer.Elapsed.TotalMilliseconds
        Assert-Foreground
        Assert-CursorPosition $pickedPoint.X $pickedPoint.Y
        if (-not [SemanticOracle]::ExactFixtureChildHit($form.Handle,$pickedControl.Handle,[uint32]$PID,$pickedPoint.X,$pickedPoint.Y)) {
            throw 'Ranked F1 confirmation missed the independently verified native child'
        }
        foreach ($control in $watchedRankedControls) {
            $baseline = $rankedMouseBefore[$control.Handle.ToInt64()]
            $expected = for ($i=0; $i -lt $baseline.Count; $i++) {
                $baseline[$i] + [int]($control.Handle -eq $pickedControl.Handle -and $i -lt 3)
            }
            if (((Read-RankedMouseEvents $control) -join ',') -cne ($expected -join ',')) {
                throw 'Ranked confirmation emitted the wrong native button events or touched a decoy'
            }
        }
        [ordered]@{
            source = $env:GITHUB_SHA
            first_page_count = $firstPage.Count
            last_page_count = $lastPage.Count
            inspected_last_page_then_armed_existing_highlight = $true
            before_confirmation_cursor_and_all_buttons_unchanged = $true
            confirmed_exact_native_child = $true
            target_click_delta = 1
            all_decoy_button_event_deltas = 0
            highlight_to_confirm_keystrokes = 2
            arm_to_same_focus_paint_ms = [Math]::Round($armMs, 3)
            confirm_to_exact_click_ms = [Math]::Round($confirmMs, 3)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'ranked-primary-after-highlight-result.json')
        @{
            focus_armed_without_output = $true
            exact_focus_without_move_or_click = $true
            ordinary_key_typed_after_focus = $true
            armed_focus_did_not_survive_foreign_window_and_return = $true
            typo_corrected_without_reactivation = $true
            rapid_edits_remained_non_invoking_before_submit = $true
            undo_redo_changed_only_the_draft_until_explicit_submit = $true
            swapped_letter_offer_required_acceptance_and_separate_submit = $true
            no_match_had_no_actionable_badges_or_clicks = $true
            unicode_insert_left_no_actionable_badges_or_clicks = $true
            explicit_unicode_query_matched_accented_native_name = $true
            search_matched_accented_native_name = $true
            search_omitted_cross_script_lookalike = $true
            search_filtered_native_name = $true
            ordered_word_search_corrected_with_f2 = $true
            corrected_middle_with_caret_without_dispatch = $true
            read_only_alias_preview_denied_unattested_process = $true
            french_direct_accent_after_rejected_dead_key = $true
            layout_change_before_selection_caused_zero_output = $true
            standard_layout_tab_down_and_reverse_tab_were_noninvoking = $true
            standard_layout_separate_enter_moved_to_exact_provider_point_without_click = $true
            no_latin_layout_letter_did_not_dispatch = $true
            no_latin_layout_tab_and_separate_enter_moved_to_exact_point_without_click = $true
            direct_cyrillic_search_matched_only_real_name_after_explicit_submit = $true
            direct_cyrillic_input_and_result_highlight_never_dispatched = $true
            separate_cyrillic_confirm_clicked_exactly_once = $true
            cyrillic_typo_workflow_keystrokes = $script:cyrillicKeystrokes
            direct_cyrillic_draft_painted_bounded_native_glyphs = $true
            cyrillic_swap_was_text_only_until_separate_submit = $true
            cyrillic_first_submit_to_swap_offer_ms = [Math]::Round($cyrillicLatency.Elapsed.TotalMilliseconds, 3)
            ranked_search_pages_showed_disjoint_results = $true
            ranked_keyboard_edges_crossed_both_directions_without_output = $true
            page_change_cleared_previously_armed_click = $true
            initials_filtered_without_moving_or_clicking = $true
            ranked_focus_cycled_with_no_cursor_or_click = $true
            reverse_tab_cycled_without_output = $true
            query_editor_cleared_result_focus = $true
            excluded_app_refused_query_with_no_actionable_search_results = $true
            freshly_allowed_query_recovered_an_exact_badge = $true
            changed_privacy_policy_refused_previous_click_before_hover = $true
            same_runtime_id_and_point_rename_rejected_before_any_output = $true
            fresh_query_after_rename_recovered_exact_click = $true
            focused_enter_clicked_once_after_explicit_arming = $true
            hidden_label_no_action = $true
            target_clicks = $button.ClickCount
            target_down = $button.MouseDownCount
            target_up = $button.MouseUpCount
            target_right_down = $button.RightDownCount
            target_right_up = $button.RightUpCount
            target_middle_down = $button.MiddleDownCount
            target_middle_up = $button.MiddleUpCount
            other_clicks = $other.ClickCount
            total_clicks = $form.ClickCount
            independent_point = @($expectedX, $expectedY)
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'parity-search-click-result.json')
        return
    }

    # Production-style unmarked injected events must not activate the mode.
    [SemanticOracle]::Key($form.Handle, 0x77, 0)
    Pump 800
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Unmarked injected activation was accepted'
    }
    Assert-Cursor $start.X $start.Y

    $traceDir = Split-Path $readyLog -Parent
    $coldMarker = Join-Path $traceDir 'discover-benchmark.enabled'
    $activation = [Diagnostics.Stopwatch]::StartNew()
    try {
        [IO.File]::WriteAllText($coldMarker, '')
        $activation.Restart()
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'visible actual a badge' 2000 { Has-Label }
        $activation.Stop()
    } finally {
        Remove-Item -LiteralPath $coldMarker -Force -ErrorAction SilentlyContinue
        try {
            $coldDaemonPath = Join-Path $traceDir 'discover-daemon.v1'
            $coldProviderPath = Join-Path $traceDir 'discover-provider.v1'
            $coldTrace = Get-SemanticDiscoverTrace @(Read-SemanticDiscoverRows $coldDaemonPath) `
                @(Read-SemanticDiscoverRows $coldProviderPath) 0
            $coldTrace | ConvertTo-Json -Depth 7 |
                Set-Content -LiteralPath (Join-Path $Evidence 'first-cold-discover.json')
            Remove-Item -LiteralPath $coldDaemonPath, $coldProviderPath -Force -ErrorAction SilentlyContinue
        } catch { Write-Warning 'Cold Discover trace unavailable; primary oracle unchanged' }
    }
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
        $point.X -eq $expectedX -and $point.Y -eq $expectedY
    }
    $moveMs = $selection.ElapsedMilliseconds
    Assert-Foreground
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { throw 'Overlay remains visible after movement' }
    Pump 250
    Assert-Cursor $expectedX $expectedY
    $image = Capture-Fixture
    try { $image.Save((Join-Path $Evidence 'native-after-move.png'), [Drawing.Imaging.ImageFormat]::Png) }
    finally { $image.Dispose() }
    @{
        activation_to_visible_ms = $visibleMs
        selection_to_move_ms = $moveMs
        sample_count = 1
        cursor_matches_independent_uia_point_inside_native_button = $true
        foreground_unchanged = $true
        click_count = $form.ClickCount
        escape_cancelled_without_move = $true
        unmarked_injected_activation_rejected = $true
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'native-result.json')

    # Ten separate real native controls force two-character labels. Their
    # locations are spaced to avoid overlap, so missing pixels cannot be
    # explained by a collision. Keep the same foreground HWND and daemon.
    $denseControls = @($button)
    for ($i = 1; $i -lt 10; $i++) {
        $control = $form.AddButton("Target $i")
        $denseControls += $control
    }
    for ($i = 0; $i -lt 10; $i++) {
        $denseControls[$i].SetBounds((20 + 100 * ($i % 4)), (25 + 65 * [Math]::Floor($i / 4)), 78, 44)
    }
    Pump 800
    $denseTarget = $denseControls[9]
    $reported = Get-IndependentPoint $denseTarget
    $denseX = $reported.X
    $denseY = $reported.Y
    $topLeft = $denseTarget.PointToScreen([Drawing.Point]::Empty)
    $denseRect = New-Object Drawing.Rectangle($topLeft.X, $topLeft.Y, $denseTarget.Width, $denseTarget.Height)
    if (-not $denseRect.Contains($denseX, $denseY)) { throw 'Dense oracle point outside native control' }
    $start = $form.PointToScreen((New-Object Drawing.Point(5, 5)))
    if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot set dense start cursor' }
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'ten actual dense badges including la and ls' 2000 { Has-DenseFrame $false }
    Assert-Cursor $start.X $start.Y
    Save-Fixture 'dense-all-labels.png'
    [SemanticOracle]::Key($form.Handle, 0x4c, $nonce)
    Until 'prefix l hides eight unrelated badges' 1000 { Has-DenseFrame $true }
    Assert-Cursor $start.X $start.Y
    Save-Fixture 'dense-prefix-l.png'
    [SemanticOracle]::Key($form.Handle, 0x08, $nonce)
    Until 'backspace restores all ten stable badges' 1000 { Has-DenseFrame $false }
    Assert-Cursor $start.X $start.Y
    Save-Fixture 'dense-backspace.png'
    [SemanticOracle]::Key($form.Handle, 0x4c, $nonce)
    Until 'prefix l restored' 1000 { Has-DenseFrame $true }
    [SemanticOracle]::Key($form.Handle, 0x53, $nonce)
    Until 'ls moves cursor to independently located last button' 1500 {
        $point = [SemanticOracle]::Cursor()
        $point.X -eq $denseX -and $point.Y -eq $denseY
    }
    Assert-Foreground
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { throw 'Dense overlay remains visible after movement' }
    Pump 250
    Assert-Cursor $denseX $denseY
    Save-Fixture 'dense-after-move.png'
    @{
        native_controls = 10
        actual_glyphs = @('la', 'ls')
        prefix_narrowing = $true
        backspace_restored = $true
        exact_last_target_cursor = $true
        click_count = $form.ClickCount
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'dense-result.json')

    # Reuse the independently located single control. Every negative
    # scenario starts with a proven visible label, not just an HWND.
    foreach ($control in $denseControls[1..9]) { $form.RemoveButton($control) }
    $button.SetBounds(120, 70, 200, 80)
    $start = $form.PointToScreen((New-Object Drawing.Point(5, 5)))
    if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot set abort start cursor' }
    Pump 800
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'abort fixture visible label before target move' 2000 { Has-Label }
    Save-Fixture 'abort-before-target-move.png'
    # Change child geometry without changing the foreground root or its
    # outer bounds. Only selected-target revalidation can reject this.
    $button.SetBounds(135, 125, 200, 80)
    Pump 100
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Pump 800
    Assert-Cursor $start.X $start.Y
    Until 'stale target status expires' 3000 {
        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    Save-Fixture 'abort-stale-target.png'
    $button.SetBounds(120, 70, 200, 80)
    Pump 800
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible label after stale target rejection' 2000 { Has-Label }
    $other = New-Object Windows.Forms.Form
    $other.Text = 'Synthetic focus-loss fixture'
    $other.ClientSize = New-Object Drawing.Size(180, 100)
    $other.StartPosition = [Windows.Forms.FormStartPosition]::CenterScreen
    $other.ShowInTaskbar = $false
    try {
        $other.Show()
        $other.Activate()
        [void][SemanticOracle]::SetForegroundWindow($other.Handle)
        Until 'second synthetic window has foreground' 2000 {
            [SemanticOracle]::GetForegroundWindow() -eq $other.Handle
        }
        # Never send a selection key to the unrelated window.
        Until 'focus loss retires old semantic overlay' 3500 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Assert-Cursor $start.X $start.Y
    } finally { $other.Close(); $other.Dispose() }
    $form.Activate()
    [void][SemanticOracle]::SetForegroundWindow($form.Handle)
    Until 'original fixture regained foreground' 2000 {
        [SemanticOracle]::GetForegroundWindow() -eq $form.Handle
    }
    # A previously valid label must not authorize a selection on return.
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Pump 300
    Assert-Cursor $start.X $start.Y
    Save-Fixture 'abort-focus-loss.png'
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible label before idle expiry' 2000 { Has-Label }
    Until 'idle session expires without input' 14000 {
        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Pump 300
    Assert-Cursor $start.X $start.Y
    Save-Fixture 'abort-idle-expired.png'
    # Prove the same daemon can still complete a fresh transaction.
    Pump 800
    $reported = Get-IndependentPoint $button
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible label after all abort cases' 2000 { Has-Label }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'fresh selection recovers after aborts' 1500 {
        $point = [SemanticOracle]::Cursor()
        $point.X -eq $reported.X -and $point.Y -eq $reported.Y
    }
    Assert-Cursor $reported.X $reported.Y
    Assert-Foreground
    Save-Fixture 'abort-recovered.png'
    @{
        stale_child_geometry_rejected = $true
        focus_loss_cancelled = $true
        stale_key_after_focus_return_rejected = $true
        idle_expired = $true
        stale_key_after_idle_rejected = $true
        fresh_transaction_recovered = $true
        click_count = $form.ClickCount
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'abort-result.json')

    # Independent interruption cases outside the timed benchmark. Immediate
    # Escape is intentionally race-tolerant: the unit test proves cancellation
    # before presentation; this desktop test proves no eventual move/overlay.
    if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) {
        throw 'Cannot reset interruption fixture cursor'
    }
    Pump 800
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    [SemanticOracle]::Key($form.Handle, 0x1b, $nonce)
    Pump 800
    Assert-Cursor $start.X $start.Y
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Immediate Escape left a semantic overlay'
    }

    # Repeated activation downs must not cancel or begin a second session.
    Pump 800
    [SemanticOracle]::RepeatKey($form.Handle, 0x77, $nonce)
    Until 'one visible session after activation repeats' 2000 { Has-Label }
    Assert-Cursor $start.X $start.Y
    $unknownDown = $form.F2DownCount
    $unknownUp = $form.F2UpCount
    [SemanticOracle]::Key($form.Handle, 0x71, $nonce)
    Until 'unknown key delivered and semantic overlay hidden' 1000 {
        ($form.F2DownCount - $unknownDown) -eq 1 -and
        ($form.F2UpCount - $unknownUp) -eq 1 -and
        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Pump 800
    Assert-Cursor $start.X $start.Y
    if (($form.F2DownCount - $unknownDown) -ne 1 -or
        ($form.F2UpCount - $unknownUp) -ne 1) {
        throw 'Unknown cancellation key delivery was duplicated'
    }
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Unknown key cancellation resurrected a semantic overlay'
    }

    $unknownDeliveredDown = $form.F2DownCount - $unknownDown
    $unknownDeliveredUp = $form.F2UpCount - $unknownUp

    # Unmarked synthetic input must cancel an already visible session.
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible label before injected interruption' 2000 { Has-Label }
    $injectedDown = $form.F12DownCount
    $injectedUp = $form.F12UpCount
    [SemanticOracle]::Key($form.Handle, 0x7b, 0)
    Until 'injected key passed through and overlay hidden' 1000 {
        ($form.F12DownCount - $injectedDown) -eq 1 -and
        ($form.F12UpCount - $injectedUp) -eq 1 -and
        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Pump 800
    Assert-Cursor $start.X $start.Y
    if (($form.F12DownCount - $injectedDown) -ne 1 -or
        ($form.F12UpCount - $injectedUp) -ne 1) {
        throw 'Injected cancellation key delivery was duplicated'
    }
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Injected cancellation resurrected a semantic overlay'
    }

    # Fresh provider-correlated selection must still work on the same daemon.
    $reported = Get-IndependentPoint $button
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'visible label after interruption cases' 2000 { Has-Label }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'fresh exact move after interruptions' 1500 {
        $point = [SemanticOracle]::Cursor()
        $point.X -eq $reported.X -and $point.Y -eq $reported.Y
    }
    Pump 250
    Assert-Cursor $reported.X $reported.Y
    Assert-Foreground
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Recovery left a semantic overlay'
    }
    @{
        immediate_escape_no_move = $true
        activation_repeat_visible = $true
        unknown_key_down_delivered = $unknownDeliveredDown
        unknown_key_up_delivered = $unknownDeliveredUp
        injected_key_down_delivered = ($form.F12DownCount - $injectedDown)
        injected_key_up_delivered = ($form.F12UpCount - $injectedUp)
        stale_label_after_cancel_no_move = $true
        fresh_exact_move = $true
        click_count = $form.ClickCount
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'interruption-result.json')

    # Scoped fault-only trials, separate from measured transactions.
    # The daemon logs dispatch and the before-deadline cancellation boundary.
    # A timeout alone cannot satisfy either cancellation assertion.
    $faultLog = Join-Path $isolatedLocal 'clickless\clickless.log'
    function Fault-Logged([string]$marker) {
        (Test-Path -LiteralPath $faultLog) -and
            [bool](Select-String -LiteralPath $faultLog -SimpleMatch $marker)
    }
    function Reset-FaultCursor {
        Pump 800
        Assert-Foreground
        if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) {
            throw 'Cannot reset fault fixture cursor'
        }
        Assert-Cursor $start.X $start.Y
    }

    Reset-FaultCursor
    [IO.File]::WriteAllText($faultFile, 'hold-discovery')
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'actual discovery dispatch held at daemon' 1500 {
        Fault-Logged 'semantic fault: discovery dispatched; reply held'
    }
    [SemanticOracle]::Key($form.Handle, 0x1b, $nonce)
    Until 'pending discovery cancelled before deadline' 1000 {
        Fault-Logged 'semantic fault: pending discovery cancelled before deadline'
    }
    Pump 800
    Assert-Cursor $start.X $start.Y
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Discovery cancellation left an overlay'
    }

    Reset-FaultCursor
    [IO.File]::WriteAllText($faultFile, 'hold-verification')
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'label before held verification' 2000 { Has-Label }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'actual verification dispatch held at daemon' 1500 {
        Fault-Logged 'semantic fault: verification dispatched; reply held'
    }
    [SemanticOracle]::Key($form.Handle, 0x1b, $nonce)
    Until 'pending verification cancelled before deadline' 1000 {
        Fault-Logged 'semantic fault: pending verification cancelled before deadline'
    }
    Pump 800
    Assert-Cursor $start.X $start.Y
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Verification cancellation left an overlay'
    }

    Reset-FaultCursor
    [IO.File]::WriteAllText($faultFile, 'hide-failure')
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'label before simulated selection hide failure' 2000 { Has-Label }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'simulated hide error reached cancellation path' 1500 {
        Fault-Logged 'semantic session cancelled: semantic fault: simulated selection hide failure'
    }
    Until 'passive hide-failure notice is visible in its original foreground' 900 {
        Assert-Foreground
        [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
    }
    Invoke-WithForeignForeground {
        param($foreignWindow)
        Until 'already-visible passive notice dismissed on foreground loss' 650 {
            [SemanticOracle]::GetForegroundWindow() -eq $foreignWindow -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
    }
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'An expired foreground generation recovered its passive notice'
    }
    [ordered]@{
        same_foreground_fallback_visible = $true
        native_foreground_change_hid_passive_notice = $true
        original_foreground_did_not_revive_notice = $true
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'passive-status-scope-result.json')
    Assert-Cursor $start.X $start.Y
    if (Test-Path -LiteralPath $faultFile) { throw 'One-shot fixture fault was not consumed' }

    Reset-FaultCursor
    $reported = Get-IndependentPoint $button
    [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
    Until 'fresh visible label after fault cases' 2000 { Has-Label }
    [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
    Until 'fresh exact move after fault cases' 1500 {
        $point = [SemanticOracle]::Cursor()
        $point.X -eq $reported.X -and $point.Y -eq $reported.Y
    }
    Pump 250
    Assert-Cursor $reported.X $reported.Y
    Assert-Foreground
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Fault recovery left an overlay'
    }
    @{
        discovery_dispatch_cancelled_before_deadline = $true
        verification_dispatch_cancelled_before_deadline = $true
        simulated_hide_failure_no_move = $true
        fresh_exact_recovery = $true
        click_count = $form.ClickCount
        scope = 'real provider dispatch; daemon reply acceptance held; simulated hide error, not OS failure'
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'fault-result.json')

    # Complete the bounded 1,024-event own-hook sample set with benign
    # marked F12 key pairs in this WinForms window (not a browser).
    # Semantic activation/selection/abort samples are already included.
    # No key identities or individual durations are written to disk.
    $position = [SemanticOracle]::Cursor()
    $ordinaryDownBefore = $form.F12DownCount
    $ordinaryUpBefore = $form.F12UpCount
    for ($batch = 0; $batch -lt 60; $batch++) {
        for ($key = 0; $key -lt 10; $key++) {
            [SemanticOracle]::Key($form.Handle, 0x7b, $nonce)
        }
        Pump 20
    }
    Until 'all ordinary key events delivered to native fixture' 3000 {
        ($form.F12DownCount - $ordinaryDownBefore) -ge 600 -and
        ($form.F12UpCount - $ordinaryUpBefore) -ge 600
    }
    if (($form.F12DownCount - $ordinaryDownBefore) -ne 600 -or
        ($form.F12UpCount - $ordinaryUpBefore) -ne 600) {
        throw 'Ordinary key delivery duplicated or unbalanced'
    }
    $hookLog = Join-Path $isolatedLocal 'clickless\clickless.log'
    Until 'bounded hook metrics published outside callback' 3000 {
        (Test-Path -LiteralPath $hookLog) -and
        [bool](Select-String -LiteralPath $hookLog -Pattern 'semantic hook metrics: n=1024')
    }
    Assert-Foreground
    Assert-Cursor $position.X $position.Y
    if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
        throw 'Ordinary hook benchmark activated semantic overlay'
    }
    $line = (Select-String -LiteralPath $hookLog -Pattern 'semantic hook metrics: n=1024' | Select-Object -Last 1).Line
    if ($line -notmatch 'consumed=(\d+) passthrough=(\d+) p50_ns=(\d+) p95_ns=(\d+) p99_ns=(\d+) max_ns=(\d+)') {
        throw 'Malformed hook metrics'
    }
    $hookResult = @{
        n = 1024
        ordinary_pairs_expected = 600
        ordinary_down_delivered = ($form.F12DownCount - $ordinaryDownBefore)
        ordinary_up_delivered = ($form.F12UpCount - $ordinaryUpBefore)
        consumed = [int]$Matches[1]
        passthrough = [int]$Matches[2]
        p50_ns = [long]$Matches[3]
        p95_ns = [long]$Matches[4]
        p99_ns = [long]$Matches[5]
        max_ns = [long]$Matches[6]
        meets_1ms_p99_goal = ([long]$Matches[5] -lt 1000000)
        scope = 'Own callback processing for marked synthetic fixture events; excludes chained hooks'
    }
    if ($hookResult.consumed -lt 1 -or $hookResult.passthrough -lt 1 -or
        ($hookResult.consumed + $hookResult.passthrough) -ne $hookResult.n) {
        throw 'Hook sample accounting must include both event categories and exactly 1024 events'
    }
    if ($hookResult.p50_ns -gt $hookResult.p95_ns -or
        $hookResult.p95_ns -gt $hookResult.p99_ns -or
        $hookResult.p99_ns -gt $hookResult.max_ns) {
        throw 'Hook latency percentiles are inconsistent'
    }
    $hookResult | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'hook-metrics.json')
    Get-Content -LiteralPath (Join-Path $Evidence 'hook-metrics.json')
    Write-Host $line

    # Separate resource stress phase; never include WMI enumeration in
    # latency measurements. Exercise real activate/cancel and verify/move
    # paths with one native control. Dense timing runs in its own job.
    $button.SetBounds(120, 70, 200, 80)
    Pump 800
    $reported = Get-IndependentPoint $button
    $start = $form.PointToScreen((New-Object Drawing.Point(5, 5)))
    $script:resourceStressActive = $true
    $resourceSamples = @()
    $resourceCompleted = 0
    $daemonExitObserved = $false
    $workerExitObserved = $false
    $expectedCursor = $null
    $resourcePath = Join-Path $Evidence 'semantic-resource-stress.json'
    $workerName = [IO.Path]::GetFileName($Executable)
    function Get-ResourceSample([int]$iteration) {
        $daemon.Refresh()
        if ($daemon.HasExited) { throw 'Daemon exited during resource stress' }
        $workers = @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId = $($daemon.Id)" |
            Where-Object { $_.Name -ieq $workerName })
        if ($workers.Count -gt 1) { throw 'More than one same-image child exists' }
        foreach ($worker in $workers) {
            # Never log command lines: authentication arguments are private.
            if ($worker.CommandLine -notmatch '(?:^|\s)--a11y-worker(?:\s|$)') {
                throw 'Same-image child could not be identified as an accessibility worker'
            }
        }
        return [pscustomobject]@{
            iteration = $iteration
            daemon_handles = $daemon.HandleCount
            daemon_threads = $daemon.Threads.Count
            daemon_working_set_bytes = $daemon.WorkingSet64
            daemon_private_bytes = $daemon.PrivateMemorySize64
            daemon_cpu_ms = $daemon.TotalProcessorTime.TotalMilliseconds
            worker_count = $workers.Count
            worker_pid = $(if ($workers.Count -eq 1) { [int]$workers[0].ProcessId } else { $null })
        }
    }
    try {
        $resourceSamples += Get-ResourceSample 0
        for ($iteration = 1; $iteration -le 100; $iteration++) {
            Pump 800
            Assert-Foreground
            if ($null -ne $expectedCursor) {
                Assert-Cursor $expectedCursor.X $expectedCursor.Y
                if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                    throw 'Semantic overlay reappeared after a completed transaction'
                }
            }
            if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) {
                throw 'Cannot reset resource fixture cursor'
            }
            [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
            Until "resource iteration $iteration visible label" 2000 { Has-Label }
            Assert-Cursor $start.X $start.Y
            if ($iteration % 2 -eq 0) {
                [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
                Until "resource iteration $iteration exact selection" 1500 {
                    $point = [SemanticOracle]::Cursor()
                    $point.X -eq $reported.X -and $point.Y -eq $reported.Y
                }
                Assert-Cursor $reported.X $reported.Y
                $expectedCursor = $reported
            } else {
                [SemanticOracle]::Key($form.Handle, 0x1b, $nonce)
                Until "resource iteration $iteration cancelled" 1500 {
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
                }
                Assert-Cursor $start.X $start.Y
                $expectedCursor = $start
            }
            if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                throw 'Resource stress overlay survived completed transaction'
            }
            $resourceCompleted++
            if ($iteration % 10 -eq 0) {
                Pump 800
                Assert-Cursor $expectedCursor.X $expectedCursor.Y
                if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                    throw 'Semantic overlay survived resource sampling delay'
                }
                $resourceSamples += Get-ResourceSample $iteration
            }
        }
        # Compare two post-warm-up sample windows, not a cold process with
        # an initialized provider. Allow bounded OS/allocator variance.
        $early = @($resourceSamples | Where-Object { $_.iteration -ge 20 -and $_.iteration -le 50 })
        $late = @($resourceSamples | Where-Object { $_.iteration -ge 70 })
        $earlyHandles = ($early | Measure-Object -Property daemon_handles -Maximum).Maximum
        $lateHandles = ($late | Measure-Object -Property daemon_handles -Maximum).Maximum
        if ($lateHandles -gt ($earlyHandles + 8)) {
            throw "Resource stress daemon handle count grew: $earlyHandles to $lateHandles"
        }
        # Retain a live process handle before terminating the daemon.
        $lastSample = $resourceSamples[-1]
        if ($lastSample.worker_count -ne 1) {
            throw 'No identified warm worker available for containment check'
        }
        $workerProcess = [Diagnostics.Process]::GetProcessById($lastSample.worker_pid)
        try {
            $null = $workerProcess.Handle
            Stop-Process -Id $daemon.Id -Force
            $daemonExitObserved = $daemon.WaitForExit(3000)
            if (-not $daemonExitObserved) { throw 'Daemon did not exit after termination' }
            $workerExitObserved = $workerProcess.WaitForExit(3000)
            if (-not $workerExitObserved) { throw 'Observed worker survived daemon termination' }
            Assert-Cursor $expectedCursor.X $expectedCursor.Y
            if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                throw 'Semantic overlay survived daemon termination'
            }
        } finally {
            $workerProcess.Dispose()
        }
    } finally {
        @{
            planned = 100
            completed = $resourceCompleted
            click_count = $form.ClickCount
            handle_growth_budget = 8
            daemon_exit_observed = $daemonExitObserved
            worker_exit_observed = $workerExitObserved
            scope = 'sampled daemon metrics and identified direct worker count; final observed worker exit, not continuous leak proof'
            samples = $resourceSamples
        } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $resourcePath
        Get-Content -LiteralPath $resourcePath
    }
} catch {
    $failureLane = if ($SearchFirstOnly) { 'search-first' } elseif ($ActivationBypassOnly) { 'activation-bypass' } elseif ($DirectSearchOnly) { 'direct-search' } elseif ($ClickFollowOnly) { 'click-follow' } else { 'native' }
    if ($script:nativeFocus -and $script:nativeFocus.stage -ne 'typed-after-focus') {
        try { Save-NativeFocusEvidence }
        catch { Write-Warning 'Could not record independent fixture focus evidence' }
    }
    @{
        error = $_.Exception.Message
        overlay_observed = $script:overlayObserved
        visible_overlay_polls = $script:labelPolls
        click_count = $(if ($form) { $form.ClickCount } else { $null })
        foreground_matches_fixture = ($null -ne $form -and [SemanticOracle]::GetForegroundWindow() -eq $form.Handle)
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence "$failureLane-failure.json")
    if ($form -and [SemanticOracle]::GetForegroundWindow() -eq $form.Handle) {
        try {
            $image = Capture-Fixture
            try { $image.Save((Join-Path $Evidence "$failureLane-failure.png"), [Drawing.Imaging.ImageFormat]::Png) }
            finally { $image.Dispose() }
        } catch { Write-Warning 'Failed to capture synthetic fixture on failure' }
    }
    throw
} finally {
    if ($daemon -and -not $daemon.HasExited) {
        Stop-Process -Id $daemon.Id -Force
        [void]$daemon.WaitForExit(3000)
    }
    if ($form) { $form.Dispose() }
    [void][SemanticOracle]::SetCursorPos($before.X, $before.Y)
    $env:CLICKLESS_SEMANTIC_HOTKEY = $oldHotkey
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = $oldFixture
    $env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE = $oldFault
    $env:CLICKLESS_SETTINGS_UI = $oldUi
    $env:LOCALAPPDATA = $oldLocal
    $env:CLICKLESS_NO_DIALOG = $oldDialog
    $log = Join-Path $isolatedLocal 'clickless\clickless.log'
    $logLane = if ($SearchFirstOnly) { 'search-first' } elseif ($ActivationBypassOnly) { 'activation-bypass' } elseif ($DirectSearchOnly) { 'direct-search' } elseif ($ClickFollowOnly) { 'click-follow' } else { 'native' }
    if (Test-Path -LiteralPath $log) {
        Copy-Item -LiteralPath $log -Destination (Join-Path $Evidence "$logLane-daemon.log")
        Get-Content -LiteralPath $log
    }
    [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi)
    Remove-Item -LiteralPath $fixtureDir -Recurse -Force
}

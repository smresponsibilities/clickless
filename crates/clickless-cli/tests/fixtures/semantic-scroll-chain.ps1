param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence,
    [switch]$FromSearchFollow,
    [switch]$ShortcutsOnly,
    [string]$ExpectedSha
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Scroll chain requires an isolated CI desktop' }
if ($FromSearchFollow -and $ShortcutsOnly) { throw 'Choose one isolated scroll fixture mode' }
$evidencePrefix = if ($ShortcutsOnly) { 'homerow-scroll-shortcuts' } elseif ($FromSearchFollow) { 'search-follow-scroll' } else { 'scroll-chain' }
if ($FromSearchFollow -or $ShortcutsOnly) {
    if ($ExpectedSha -cnotmatch '^[0-9a-f]{40}$') { throw 'The combined workflow requires an exact checkout SHA' }
    $root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
    $here = git -C $root rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $here -cne $ExpectedSha) { throw 'Unexpected workflow checkout' }
    $dirty = git -C $root status --porcelain=v1 --untracked-files=no
    if ($LASTEXITCODE -ne 0 -or $dirty) { throw 'The workflow requires an unchanged tracked checkout' }
    $executableHash = (Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($executableHash -cne $env:CLICKLESS_FIXTURE_SHA256) { throw 'Workflow path is not the verified fixture binary' }
    if ($FromSearchFollow) { Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase }
}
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
$script:activationKeys = 0
$script:keystrokes = 0
$script:lastBlockedWitness = $null
$script:halfPageWitness = $null
$script:followClickWitness = $null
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
    $script:keystrokes++
    if ($vk -eq 0x77 -or $vk -eq 0x78) { $script:activationKeys++ }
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
function Badge-Focused([int]$x, [int]$y, [string]$screenshot = '') {
    Assert-Foreground
    if (-not (Overlay-Visible)) { return $false }
    $bitmap = New-Object Drawing.Bitmap(64, 36)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc = $graphics.GetHdc()
        try { [SemanticOracle]::Capture($dc, $x, $y, 64, 36) }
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
function Inner-Focused([string]$screenshot = '') { Badge-Focused $before[0] $before[1] $screenshot }
function Marker-Count([string]$marker) {
    @(Select-String -LiteralPath $log -SimpleMatch $marker).Count
}
function Read-BlockedBadgeWitness([string]$reason, [string]$evidenceName) {
    Assert-Foreground
    $script:lastBlockedWitness = [ordered]@{ reason = $reason; painted = $false; focused = $false; anchor_unchanged = $false }
    if (-not (Overlay-Visible)) { return $false }
    $live = @(Read-Numbers 'scroll-oracle' 8)
    if ($live.Count -ne 8 -or $live[0] -ne $before[0] -or $live[1] -ne $before[1] -or
        $live[2] -ne $before[2] -or $live[3] -ne $before[3]) { return $false }
    $script:lastBlockedWitness.anchor_unchanged = $true
    $bitmap = New-Object Drawing.Bitmap(64, 36)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc = $graphics.GetHdc()
        try { [SemanticOracle]::Capture($dc, $live[0], $live[1], 64, 36) }
        finally { $graphics.ReleaseHdc($dc) }
        Assert-Foreground
        $border = $bitmap.GetPixel(2, 2)
        $script:lastBlockedWitness.focused = ($border.R -ge 252 -and
            [Math]::Abs([int]$border.G - 196) -le 3 -and [Math]::Abs([int]$border.B - 64) -le 3)
        $script:lastBlockedWitness.painted = [bool](Read-SemanticPaintedBadge $bitmap 0 0)
        # A single composited frame must show an actual, unhighlighted
        # glyph at the real region. Keep this exact sample even on failure.
        $bitmap.Save((Join-Path $Evidence $evidenceName), [Drawing.Imaging.ImageFormat]::Png)
        return ($script:lastBlockedWitness.painted -and -not $script:lastBlockedWitness.focused)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}
function Read-StarterUIA {
    Assert-Foreground
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, 'ClicklessFixtureScrollStarter')
    $nodes = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)
    if ($nodes.Count -ne 1) { throw 'Expected exactly one independent WPF starter UIA element' }
    $node = $nodes.Item(0)
    if ($node.Current.ProcessId -ne $fixture.Id -or $node.Current.IsOffscreen -or -not $node.Current.IsEnabled -or
        $node.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button) {
        throw 'WPF starter UIA provider identity, role or bounds are inconclusive'
    }
    $point = New-Object Windows.Point
    if (-not $node.TryGetClickablePoint([ref]$point) -or $point.X -ne [Math]::Truncate($point.X) -or
        $point.Y -ne [Math]::Truncate($point.Y)) { throw 'No unambiguous WPF provider point' }
    $hit = [System.Windows.Automation.AutomationElement]::FromPoint($point)
    $targetId = $node.GetRuntimeId() -join ','
    $matched = $false
    # A WPF label may be a native descendant of its button. Accept only
    # the preidentified button on the returned hit's bounded same-process
    # UIA ancestry, never a different button or a geometric approximation.
    for ($hop=0; $targetId -and $hit -and $hop -le 8; $hop++) {
        if ($hit.Current.ProcessId -ne $fixture.Id) { break }
        if (($hit.GetRuntimeId() -join ',') -ceq $targetId) { $matched = $true; break }
        if ($hit.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -or
            $hit.Current.ControlType -eq [System.Windows.Automation.ControlType]::Window) { break }
        $hit = [System.Windows.Automation.TreeWalker]::RawViewWalker.GetParent($hit)
    }
    if (-not $matched) { throw 'Independent UIA hit does not match the exact WPF button' }
    Assert-Foreground
    return @{ X = [int]$point.X; Y = [int]$point.Y; RuntimeId = $targetId }
}
function Assert-StarterEvents([int]$expected) {
    if (-not $FromSearchFollow) { return }
    $a = @(Read-Numbers 'scroll-starter-action-oracle' 4)
    if ($a.Count -ne 4 -or $a[0] -ne $expected -or $a[1] -ne $expected -or
        $a[2] -ne $expected -or $a[3] -ne 0) {
        throw "The WPF starter expected $expected exact primary down/up/click pairs and no alternative buttons"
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
    if ($start.Count -ne 3 -or $start[2] -ne $expectedStarterClicks -or
        $point.X -ne $cursor.X -or $point.Y -ne $cursor.Y) {
        throw 'Semantic scroll unexpectedly moved the cursor or added a click'
    }
    Assert-StarterEvents $expectedStarterClicks
}
try {
    $fixtureScript = Join-Path $PSScriptRoot 'semantic-desktop.ps1'
    $fixtureArgs = @('-NoProfile', '-Sta', '-File', ('"' + $fixtureScript + '"'), '-Mode', 'native-scroll',
        '-Directory', ('"' + $directory + '"'))
    if ($FromSearchFollow) { $fixtureArgs += '-ObserveScrollStarterAction' }
    $fixture = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList $fixtureArgs -WindowStyle Hidden -PassThru
    $expectedStarterClicks = 0
    Wait-For 'independently observed WPF window and offsets' 15000 {
        (Test-Path -LiteralPath (Join-Path $directory 'ready')) -and
            @(Read-Numbers 'scroll-oracle' 8).Count -eq 8 -and
            @(Read-Numbers 'scroll-starter-oracle' 3).Count -eq 3 -and
            (-not $FromSearchFollow -or @(Read-Numbers 'scroll-starter-action-oracle' 4).Count -eq 4)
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
    $configuration = if ($FromSearchFollow) { 'semantic_hotkey = "F8-hints-F9-search"' } else { 'semantic_hotkey = "F8"' }
    [IO.File]::WriteAllText($config, $configuration)
    $daemon = Start-Process -FilePath $Executable -ArgumentList @('--no-tray', '--config', ('"' + $config + '"')) -PassThru
    if ($FromSearchFollow -or $ShortcutsOnly) {
        $imagePath = [SemanticOracle]::ProcessImage($daemon.Handle)
        if (-not [SemanticOracle]::SameFile((Resolve-Path -LiteralPath $Executable).Path, $imagePath) -or
            (Get-FileHash -LiteralPath $imagePath -Algorithm SHA256).Hash.ToLowerInvariant() -cne $executableHash) {
            throw 'Combined workflow daemon path or bytes do not match the built fixture'
        }
    }
    $log = Join-Path $local 'clickless\clickless.log'
    function Has-Marker([string]$marker) {
        (Test-Path -LiteralPath $log) -and (Select-String -LiteralPath $log -SimpleMatch $marker -Quiet)
    }
    Wait-For 'authenticated daemon worker prepared' 10000 { Has-Marker 'semantic fixture: worker prepared' }
    if ($FromSearchFollow) {
        $nativeStarter = Read-StarterUIA
        if ($cursor.X -eq $nativeStarter.X -and $cursor.Y -eq $nativeStarter.Y) {
            throw 'Before and after cursor witnesses must differ for the click'
        }
        $workflowTimer = [Diagnostics.Stopwatch]::StartNew()
        $nameReads = 'semantic search provider metrics:'
        Send-Key 0x78
        Wait-For 'F9 goes directly to the name editor before any hint paint' 2000 {
            (Has-Marker 'semantic fixture: search editor opened') -and (Overlay-Visible)
        }
        if ((Paint-Count) -ne 0 -or (Marker-Count $nameReads) -ne 0) {
            throw 'F9 started ordinary hints or queried names before Submit'
        }
        foreach ($vk in @(0x53,0x54,0x41,0x52,0x54,0x45,0x52)) {
            Send-Key ([byte]$vk)
            Start-Sleep -Milliseconds 85
        }
        Assert-Offsets 0
        if ((Marker-Count $nameReads) -ne 0) { throw 'Typing requested live names before Submit' }
        Send-Key 0x0d
        Wait-For 'submitted starter query paints a real WPF button badge' 2200 {
            (Marker-Count $nameReads) -eq 1 -and (Badge-Painted $starter[0] $starter[1] -Starter)
        }
        Send-Key 0x09
        Wait-For 'Tab highlights the independently positioned WPF button' 1500 { Badge-Focused $starter[0] $starter[1] }
        $beforeFollow = Paint-Count
        Send-Key 0x7b
        Wait-For 'F12 Follow repaints the same chosen WPF button' 1500 {
            (Paint-Count) -gt $beforeFollow -and (Badge-Focused $starter[0] $starter[1])
        }
        Send-Key 0x70
        Wait-For 'F1 arms that button without output' 1500 {
            (Has-Marker 'semantic fixture: primary mode repainted same focus') -and (Badge-Focused $starter[0] $starter[1])
        }
        Assert-Offsets 0
        $paintBeforeClick = Paint-Count
        $script:followClickWitness = [ordered]@{
            last_native_down_up_click_other = $null
            maximum_presentations_after_confirmation = 0
        }
        # Trace only the independent read-only post-click Discover. Existing
        # phase marks are bounded and stay in the throwaway fixture directory.
        $providerFolder = Split-Path -Parent $log
        [IO.File]::WriteAllText((Join-Path $providerFolder 'discover-benchmark.enabled'), '')
        $clickToFresh = [Diagnostics.Stopwatch]::StartNew()
        Send-Key 0x0d
        Wait-For 'one exact native click and a fresh unarmed ordinary board' 2300 {
            $a = @(Read-Numbers 'scroll-starter-action-oracle' 4)
            if ($a.Count -eq 4) { $script:followClickWitness.last_native_down_up_click_other = $a }
            $newPresentations = (Paint-Count) - $paintBeforeClick
            $script:followClickWitness.maximum_presentations_after_confirmation = [Math]::Max(
                $newPresentations, $script:followClickWitness.maximum_presentations_after_confirmation)
            $a.Count -eq 4 -and ($a -join ',') -ceq '1,1,1,0' -and $newPresentations -gt 0 -and
                (Badge-Painted $starter[0] $starter[1]) -and -not (Badge-Focused $starter[0] $starter[1])
        }
        $clickToFresh.Stop()
        $cursor = [SemanticOracle]::Cursor()
        if ($cursor.X -ne $nativeStarter.X -or $cursor.Y -ne $nativeStarter.Y -or (Marker-Count $nameReads) -ne 1) {
            throw 'WPF Follow moved to a different provider point or replayed the query'
        }
        $expectedStarterClicks = 1
        Assert-Offsets 0
    } else {
        Send-Key 0x77
        Wait-For 'starter badge from real Move hints' 2000 {
            # WPF scrollbars expose their own buttons; the starter's visible
            # label need not be a. The starter is never selected.
            Badge-Painted $starter[0] $starter[1] -Starter
        }
    }
    Send-Key 0x75
    Wait-For 'first directly visible inner scroll badge' 2000 {
        (Has-Marker 'semantic fixture: new scroll labels presented step=0') -and
            (Badge-Painted $before[0] $before[1])
    }
    if ($FromSearchFollow) { $toScrollBoardMs = $workflowTimer.Elapsed.TotalMilliseconds }
    Focus-InnerByTab
    if ($ShortcutsOnly) {
        $beforePaint = Paint-Count
        [SemanticOracle]::ShiftRepeat($hwnd, 0x4a, $nonce)
        Wait-For 'held Shift+J selects one dash direction with no dispatch' 1500 {
            (Paint-Count) -eq ($beforePaint + 1) -and (Inner-Focused)
        }
        Assert-Offsets 0

        $numberPanel = 'semantic fixture: scroll number panel toggled'
        $numberFocus = 'semantic fixture: scroll numbered focus repainted'
        $beforePanel = Marker-Count $numberPanel
        Send-Key 0x71
        Wait-For 'F2 displays numbered scroll regions' 1500 {
            (Marker-Count $numberPanel) -eq ($beforePanel + 1) -and (Inner-Focused)
        }
        $beforeJump = Marker-Count $numberFocus
        Send-Key 0x30
        Wait-For 'unused tenth-region digit clears existing focus' 1500 {
            (Marker-Count $numberFocus) -eq ($beforeJump + 1) -and -not (Inner-Focused)
        }
        Send-Key 0x0d
        Start-Sleep -Milliseconds 125
        Assert-Offsets 0
        if (-not (Overlay-Visible)) { throw 'Enter on a missing number closed the numbered panel' }

        # Locate which displayed spatial rank refers to the independently
        # witnessed WPF inner region, never select it via a cursor coordinate.
        $innerDigit = $null
        foreach ($key in @(0x31, 0x32, 0x33)) {
            $beforeJump = Marker-Count $numberFocus
            [SemanticOracle]::RepeatKey($hwnd, [byte]$key, $nonce)
            Wait-For 'a held number makes one visible focus decision' 1500 {
                (Marker-Count $numberFocus) -eq ($beforeJump + 1)
            }
            Assert-Offsets 0
            if (Inner-Focused 'numbered-inner-highlight.png') {
                $innerDigit = $key - 0x30
                break
            }
            $beforePanel = Marker-Count $numberPanel
            Send-Key 0x71
            Wait-For 'reopen the independently painted number panel' 1500 {
                (Marker-Count $numberPanel) -eq ($beforePanel + 1)
            }
        }
        if ($null -eq $innerDigit) { throw 'No expected numbered shortcut targeted the actual inner scroll region' }
        Send-Key 0x1b
        Wait-For 'Escape retires even a selected numbered scroll target before confirmation' 1500 {
            -not (Overlay-Visible)
        }
        Send-Key 0x0d
        Start-Sleep -Milliseconds 125
        Assert-Offsets 0

        $scrollStart = 'semantic fixture: new scroll labels presented step=0'
        $beforeStart = Marker-Count $scrollStart
        Send-Key 0x77
        Wait-For 'fresh activation after cancelling the previous numbered scroll' 2000 {
            Badge-Painted $starter[0] $starter[1] -Starter
        }
        Send-Key 0x75
        Wait-For 'fresh independent WPF scroll board' 2000 {
            (Marker-Count $scrollStart) -eq ($beforeStart + 1) -and (Badge-Painted $before[0] $before[1])
        }
        Focus-InnerByTab
        $beforePaint = Paint-Count
        [SemanticOracle]::ShiftRepeat($hwnd, 0x4a, $nonce)
        Wait-For 'fresh one-dash direction after Escape' 1500 {
            (Paint-Count) -eq ($beforePaint + 1) -and (Inner-Focused)
        }
        $beforePanel = Marker-Count $numberPanel
        Send-Key 0x71
        Wait-For 'fresh numbered scroll panel after Escape' 1500 {
            (Marker-Count $numberPanel) -eq ($beforePanel + 1) -and (Inner-Focused)
        }
        $beforeJump = Marker-Count $numberFocus
        Send-Key ([byte](0x30 + $innerDigit))
        Wait-For 'fresh number re-selects the same painted inner region' 1500 {
            (Marker-Count $numberFocus) -eq ($beforeJump + 1) -and (Inner-Focused)
        }
        Assert-Offsets 0
        if ($before[7] -lt 50) { throw 'Invalid WPF viewport witness' }
        Send-Key 0x0d
        Wait-For 'one explicit Enter scrolls by one native viewport' 2000 {
            $now = @(Read-Numbers 'scroll-oracle' 8)
            $now.Count -eq 8 -and [Math]::Abs($now[4] - $before[7]) -le 1 -and
                (Has-Marker 'semantic fixture: new scroll labels presented step=1')
        }
        $after = @(Read-Numbers 'scroll-oracle' 8)
        Assert-Offsets $after[4]
        Send-Key 0x1b
        Wait-For 'Escape retires the shortcuts board' 1500 { -not (Overlay-Visible) }
        Assert-Offsets $after[4]
        @{
            stage = 'done'
            source_sha = $ExpectedSha
            fixture_sha256 = $executableHash
            keyboard_source = 'nonce-tagged synthetic keybd_event, not a physical keyboard'
            shift_repeat_selected_one_dash_without_output = $true
            unused_number_and_bare_enter_did_not_scroll = $true
            inner_number = $innerDigit
            number_repeat_highlighted_only = $true
            explicit_enter_native_offset = $after[4]
            independent_viewport = $before[7]
            initial_offsets = @($before[4], $before[5], $before[6])
            final_offsets = @($after[4], $after[5], $after[6])
            escape_then_enter_did_not_scroll = $true
            escape_retired_scope = $true
            unchanged_cursor_and_zero_clicks = $true
        } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence "$evidencePrefix-result.json")
        return
    }
    Send-Key 0x0d
    Start-Sleep -Milliseconds 125
    Assert-Offsets 0
    if (-not (Inner-Focused)) { throw 'Enter without direction discarded the visible selection' }
    [SemanticOracle]::ShiftTab($hwnd, $nonce)
    $script:keystrokes++
    Wait-For 'Shift+Tab left the inner region without invoking it' 1500 { -not (Inner-Focused) }
    Assert-Offsets 0
    Send-Key 0x09
    Wait-For 'forward Tab returns to the same visibly painted inner region' 1500 { Inner-Focused }
    # "Up" at native offset zero and "Left" for this vertical-only
    # ScrollViewer must prove no dispatch and paint a fresh board in the
    # same activation. The fixture never substitutes a simulated offset.
    foreach ($blocked in @(
        @{ Key = 0x26; Reason = 'region edge'; EvidenceName = 'region-edge' }
        @{ Key = 0x25; Reason = 'axis unavailable'; EvidenceName = 'axis-unavailable' }
    )) {
        $paints = Paint-Count
        Send-Key ([byte]$blocked.Key)
        Wait-For 'new directional presentation before blocked attempt' 1500 { (Paint-Count) -gt $paints }
        if (-not (Inner-Focused)) { throw 'Direction changed the visible scroll target' }
        Assert-Offsets 0
        $reason = "semantic fixture: scroll blocked before dispatch: $($blocked.Reason)"
        $beforeReason = Marker-Count $reason
        $beforeRefresh = Marker-Count 'semantic fixture: new scroll labels presented step=0'
        $script:lastBlockedWitness = $null
        Send-Key 0x0d
        Wait-For "no-dispatch receipt with fresh unarmed badges: $($blocked.Reason)" 2000 {
            (Marker-Count $reason) -eq ($beforeReason + 1) -and
                (Marker-Count 'semantic fixture: new scroll labels presented step=0') -eq ($beforeRefresh + 1) -and
                (Read-BlockedBadgeWitness $blocked.Reason ("$evidencePrefix-" + $blocked.EvidenceName + '.png'))
        }
        Assert-Offsets 0
        Send-Key 0x0d
        Start-Sleep -Milliseconds 125
        Assert-Offsets 0
        Focus-InnerByTab
    }
    # After the refused horizontal scroll, the new generation is unarmed.
    # Choose Down using J; this alone must not scroll or move the pointer.
    $paints = Paint-Count
    Send-Key 0x4a
    Wait-For 'J selected direction without dispatch' 1500 { (Paint-Count) -gt $paints }
    Assert-Offsets 0
    if (-not (Inner-Focused)) { throw 'Recovery did not retain the newly selected inner badge' }
    Send-Key 0x0d
    Wait-For 'one real inner scroll and a fresh second-generation badge' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        $now.Count -eq 8 -and $now[4] -gt 0 -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=1') -and
            (Inner-Focused ($evidencePrefix + "-step1.png"))
    }
    $first = @(Read-Numbers 'scroll-oracle' 8)
    Start-Sleep -Milliseconds 250
    Assert-Offsets $first[4]
    # The bounded WPF fixture's same region is unaffected by the first
    # scroll. It must keep the fresh highlight, not reach it with Tab again.
    if (-not (Inner-Focused)) { throw 'Verified inner region did not retain keyboard focus after scrolling' }
    # Change direction without releasing the inner focus. F3 unarms the
    # previous direction, so Enter alone cannot replay the last scroll.
    $paints = Paint-Count
    Send-Key 0x72
    Wait-For 'F3 reopened direction choice' 1500 { (Paint-Count) -gt $paints }
    Send-Key 0x0d
    Start-Sleep -Milliseconds 125
    Assert-Offsets $first[4]
    $paints = Paint-Count
    Send-Key 0x44
    Wait-For 'D selected half-page down without dispatch' 1500 { (Paint-Count) -gt $paints }
    Assert-Offsets $first[4]
    if (-not (Inner-Focused)) { throw 'Direction changed a freshly verified scroll highlight' }
    $script:halfPageWitness = @{ baseline = $before; first = $first; at_paint = $null; after_paint = $null }
    Send-Key 0x0d
    Wait-For 'explicit second effect and another fresh badge' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        if ($now.Count -eq 8 -and $now[4] -gt $first[4] -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=2') -and
            (Inner-Focused ($evidencePrefix + "-step2.png"))) {
            $script:halfPageWitness.at_paint = $now
            return $true
        }
        return $false
    }
    $second = @(Read-Numbers 'scroll-oracle' 8)
    $script:halfPageWitness.after_paint = $second
    if ($first[7] -ne $before[7]) { throw 'Independent viewport changed before the second scroll' }
    Assert-SemanticHalfPage $first $script:halfPageWitness.at_paint 1
    Assert-SemanticHalfPage $first $second 1
    if (($second -join ',') -cne ($script:halfPageWitness.at_paint -join ',')) {
        throw 'Independent WPF snapshot changed after the second painted badge'
    }
    Assert-Offsets $second[4]
    if (-not (Inner-Focused)) { throw 'Second verified refresh lost the unchanged inner region' }
    if ($FromSearchFollow) {
        Send-Key 0x0d
    } else {
        # One held Enter, four repeat key-downs, and one real release.
        # Exactly one more half-page must land, even across repaint.
        Assert-Foreground
        [SemanticOracle]::RepeatKey($hwnd, 0x0d, $nonce)
    }
    Wait-For 'third explicit effect, real geometry change and a newly painted board' 2000 {
        $now = @(Read-Numbers 'scroll-oracle' 8)
        $now.Count -eq 8 -and $now[4] -gt $second[4] -and $now[0] -eq $before[0] -and
            $now[1] -eq $before[1] -and $now[2] -gt $before[2] -and
            (Has-Marker 'semantic fixture: new scroll labels presented step=3') -and
            ((Inner-Focused ($evidencePrefix + "-step3-changed-region.png")) -or
                (Badge-Painted $before[0] $before[1] ($evidencePrefix + "-step3-changed-region.png")))
    }
    $changed = @(Read-Numbers 'scroll-oracle' 8)
    $script:halfPageWitness.after_second_half_page = $changed
    Assert-SemanticHalfPage $second $changed 1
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
        # Keep the historical Escape proof a separate transaction. The
        # combined journey must finish without pressing a second hotkey.
        if (-not $FromSearchFollow) {
            Send-Key 0x77
            Wait-For 'fresh Move board before independent Escape check' 2000 {
                Badge-Painted $starter[0] $starter[1]
            }
        }
    }
    $escapeTested = (Overlay-Visible)
    if (-not $FromSearchFollow -and -not $escapeTested) {
        throw 'Standalone scroll gate must still prove Escape closes a real overlay'
    }
    if ($escapeTested) {
        Send-Key 0x1b
        Wait-For 'Escape hides the scroll chain' 1500 { -not (Overlay-Visible) }
    }
    Send-Key 0x44
    Start-Sleep -Milliseconds 250
    Assert-Offsets $changed[4]
    $receipt = @{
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
        escape_closed_chain = $escapeTested
        unchanged_cursor_and_zero_clicks = -not $FromSearchFollow
        starter_opaque_badge_observed = $script:starterOverlayObserved
    }
    if ($FromSearchFollow) {
        $workflowTimer.Stop()
        $receipt.source_sha = $ExpectedSha
        $receipt.fixture_sha256 = $executableHash
        if ($script:activationKeys -ne 1) { throw 'Combined workflow used more than one activation' }
        $receipt.direct_search_follow_to_scroll = $true
        $receipt.activation_keys = $script:activationKeys
        $receipt.keystrokes_including_stale_and_exit_checks = $script:keystrokes
        $receipt.native_starter_button_down_up_click = @(1,1,1)
        $receipt.native_starter_alternative_buttons = 0
        $receipt.unchanged_cursor_and_zero_new_clicks_during_scroll = $true
        $receipt.explicit_name_queries = Marker-Count $nameReads
        if ($receipt.explicit_name_queries -ne 1) { throw 'Scoped scroll replayed the name query' }
        $receipt.confirm_to_fresh_unarmed_board_ms = [Math]::Round($clickToFresh.Elapsed.TotalMilliseconds, 3)
        $receipt.activation_to_first_scroll_board_ms = [Math]::Round($toScrollBoardMs, 3)
        $receipt.total_elapsed_ms = [Math]::Round($workflowTimer.Elapsed.TotalMilliseconds, 3)
    }
    $receipt | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence "$evidencePrefix-result.json")
} catch {
    @{
        stop_stage = $script:latestStage
        last_blocked_badge_witness = $script:lastBlockedWitness
        half_page_witness = $script:halfPageWitness
        search_follow_click_witness = $script:followClickWitness
        starter_overlay_observed = $script:starterOverlayObserved
        foreground_matches_fixture = ($hwnd -ne [IntPtr]::Zero -and [SemanticOracle]::GetForegroundWindow() -eq $hwnd)
    } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence "$evidencePrefix-failure.json")
    throw
} finally {
    if ($log -and (Test-Path -LiteralPath $log)) {
        Copy-Item -LiteralPath $log -Destination (Join-Path $Evidence "$evidencePrefix-daemon.log") -ErrorAction SilentlyContinue
        if ($FromSearchFollow) {
            $traceFile = Join-Path (Split-Path -Parent $log) 'discover-provider.v1'
            if (Test-Path -LiteralPath $traceFile) {
                Copy-Item -LiteralPath $traceFile -Destination (Join-Path $Evidence "$evidencePrefix-discover-provider.v1") -ErrorAction SilentlyContinue
            }
        }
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

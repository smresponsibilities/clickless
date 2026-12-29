# Dedicated exact-binary Windows performance journey. Loaded only by the fixture.
# The original timing contract is warm. Exercise one complete cold native
# operation on the same isolated singleton before adding the 49 dense controls.
# A failed cold activation is a failure, not a discarded benchmark sample.
function Invoke-SemanticDiscoverColdReadiness {
    $dir = Split-Path $readyLog -Parent
    $marker = Join-Path $dir 'discover-benchmark.enabled'
    $daemonTrace = Join-Path $dir 'discover-daemon.v1'
    $providerTrace = Join-Path $dir 'discover-provider.v1'
    $proof = [ordered]@{
        schema_version = 2
        commit = $actualSha
        checkout_tree = $discoverTree
        pr_head = $discoverPrHead
        executable_sha256 = $executableHash
        fixture_controls = 1
        oracle_stage = 'verify-initial-foreground'
        activation_to_visible_ms = $null
        selection_to_move_ms = $null
        click_count = $null
        trace = @{ coverage = 'unavailable' }
    }
    try {
        Assert-Foreground
        Assert-Cursor $start.X $start.Y
        if ($start.X -eq $reported.X -and $start.Y -eq $reported.Y) { throw 'Cold move must change the cursor' }
        [IO.File]::WriteAllText($marker, '')
        $proof.oracle_stage = 'await-single-badge'
        $watch = [Diagnostics.Stopwatch]::StartNew()
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'single actual cold badge before the warm Discover benchmark' 2000 { Has-Label }
        $proof.activation_to_visible_ms = [Math]::Round($watch.Elapsed.TotalMilliseconds, 3)
        Assert-Cursor $start.X $start.Y
        $proof.oracle_stage = 'await-single-exact-move'
        $watch.Restart()
        [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
        Until 'cold badge moves to the independent native point and closes' 1500 {
            Assert-Foreground
            $position = [SemanticOracle]::Cursor()
            $position.X -eq $reported.X -and $position.Y -eq $reported.Y -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        $proof.selection_to_move_ms = [Math]::Round($watch.Elapsed.TotalMilliseconds, 3)
        $proof.oracle_stage = 'verify-cold-output'
        Assert-Foreground
        Assert-Cursor $reported.X $reported.Y
        Assert-NoFixtureMouseOutput
        $proof.oracle_stage = 'passed'
    } finally {
        $proof.click_count = $form.ClickCount
        Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
        try {
            $proof.trace = Get-SemanticDiscoverTrace @(Read-SemanticDiscoverRows $daemonTrace) `
                @(Read-SemanticDiscoverRows $providerTrace) 0
        } catch {
            Write-Warning 'Cold Discover trace unavailable; primary oracle unchanged'
        }
        $proof | ConvertTo-Json -Depth 9 | Set-Content -LiteralPath (Join-Path $Evidence 'discover-cold-readiness.json')
        # The independent warm aggregation must never see the cold dispatch.
        if ($proof.oracle_stage -eq 'passed') {
            foreach ($tracePath in @($daemonTrace, $providerTrace)) {
                if (Test-Path -LiteralPath $tracePath) { Remove-Item -LiteralPath $tracePath -Force }
            }
        }
    }
}

function Assert-NoFixtureMouseOutput {
    if ($form.ClickCount -ne 0 -or $button.MouseDownCount -ne 0 -or $button.MouseUpCount -ne 0 -or
        $button.RightDownCount -ne 0 -or $button.RightUpCount -ne 0 -or
        $button.MiddleDownCount -ne 0 -or $button.MiddleUpCount -ne 0) {
        throw 'Discover fixture recorded unexpected mouse-button output'
    }
}

function Invoke-SemanticDiscoverBenchmark {
    Invoke-SemanticDiscoverColdReadiness
    # Measure actual visible 50-control presentation and exact verified
    # pointer movement. Every sample is a separate activation, never a retry.
    $workArea = [Windows.Forms.Screen]::FromHandle($form.Handle).WorkingArea
    if ($workArea.Width -lt 800 -or $workArea.Height -lt 400) {
        throw 'Benchmark requires at least 800x400 physical work area'
    }
    $form.ClientSize = New-Object Drawing.Size(800, 400)
    $form.Location = New-Object Drawing.Point(
        ($workArea.Left + [int][Math]::Floor(($workArea.Width - 800) / 2)),
        ($workArea.Top + [int][Math]::Floor(($workArea.Height - 400) / 2)))
    $benchControls = @($button)
    for ($i = 1; $i -lt 50; $i++) {
        $control = $form.AddButton("Test $i")
        $benchControls += $control
    }
    for ($i = 0; $i -lt 50; $i++) {
        $benchControls[$i].SetBounds(
            (10 + 78 * ($i % 10)),
            (25 + 70 * [Math]::Floor($i / 10)), 70, 48)
    }
    Pump 800
    $reported = Get-IndependentPoint $button
    $start = $form.PointToScreen((New-Object Drawing.Point(5, 5)))
    function Has-BenchmarkFrame {
        Assert-Foreground
        if (-not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) { return $false }
        $bmp = Capture-Fixture
        try {
            foreach ($control in $benchControls) {
                if (-not (Test-BadgePanel $bmp $control)) { return $false }
            }
            # The first spatial target has the first short code a.
            $rows = @(0,14,1,15,17,15,0)
            for ($row = 0; $row -lt 7; $row++) {
                for ($col = 0; $col -lt 5; $col++) {
                    $pixel = $bmp.GetPixel(($button.Left + 26 + 3*$col), ($button.Top + 9 + 3*$row))
                    $lit = $pixel.R -gt 220 -and $pixel.G -gt 220 -and $pixel.B -gt 220
                    $dark = $pixel.R -lt 65 -and $pixel.G -lt 65 -and $pixel.B -lt 65
                    $expected = ($rows[$row] -band (1 -shl (4 - $col))) -ne 0
                    if (($expected -and -not $lit) -or (-not $expected -and -not $dark)) { return $false }
                }
            }
            return $true
        } finally { $bmp.Dispose() }
    }
    function Measure-Percentiles($values) {
        $sorted = @($values | Sort-Object)
        if ($sorted.Count -eq 0) { return $null }
        return @{
            n = $sorted.Count
            p50_ms = $sorted[[int][Math]::Ceiling(0.50 * $sorted.Count) - 1]
            p95_ms = $sorted[[int][Math]::Ceiling(0.95 * $sorted.Count) - 1]
            p99_ms = $sorted[[int][Math]::Ceiling(0.99 * $sorted.Count) - 1]
            max_ms = $sorted[-1]
        }
    }
    $samples = @()
    $attempts = @()
    $lastGeneration = [uint64]0
    $benchmarkPath = Join-Path $Evidence 'benchmark-50-controls.json'
    $diagnosticsPath = Join-Path $Evidence 'benchmark-50-discover-diagnostics.json'
    $traceFolder = Split-Path $readyLog -Parent
    $marker = Join-Path $traceFolder 'discover-benchmark.enabled'
    $daemonTrace = Join-Path $traceFolder 'discover-daemon.v1'
    $providerTrace = Join-Path $traceFolder 'discover-provider.v1'
    try {
        [IO.File]::WriteAllText($marker, '')
        for ($sample = 1; $sample -le 20; $sample++) {
            $stage = 'fixture-ready'
            $visible = $null
            $move = $null
            $overlayAfterMove = $null
            try {
                Pump 800
                Assert-Foreground
                if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot reset benchmark cursor' }
                $stage = 'dispatch-key'
                $watch = [Diagnostics.Stopwatch]::StartNew()
                [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
                $stage = 'await-all-50-pixels'
                Until "benchmark sample $sample all 50 badges" 2000 { Has-BenchmarkFrame }
                $visible = $watch.Elapsed.TotalMilliseconds
                $stage = 'verify-activation-no-output'
                Assert-Cursor $start.X $start.Y
                if ($sample -eq 1) { Save-Fixture 'benchmark-50-visible.png' }
                $stage = 'dispatch-label'
                $watch.Restart()
                [SemanticOracle]::Key($form.Handle, 0x41, $nonce)
                $stage = 'await-exact-move'
                Until "benchmark sample $sample exact move" 1500 {
                    $point = [SemanticOracle]::Cursor()
                    $point.X -eq $reported.X -and $point.Y -eq $reported.Y
                }
                $move = $watch.Elapsed.TotalMilliseconds
                $stage = 'verify-move-and-overlay'
                Assert-Foreground
                Assert-Cursor $reported.X $reported.Y
                Assert-NoFixtureMouseOutput
                if ([SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)) {
                    # A fail-closed status uses the same window as the hints.
                    # Preserve the strict no-overlay success gate for either frame.
                    $overlayAfterMove = 'unclassified'
                    try {
                        $overlayAfterMove = if (Has-BenchmarkFrame) { 'original-badges' } else { 'non-benchmark-overlay' }
                        Save-Fixture 'benchmark-50-failed-overlay.png'
                    } catch { Write-Warning 'Cannot classify the failed overlay; primary oracle unchanged' }
                    throw "Benchmark overlay did not hide ($overlayAfterMove)"
                }
                $overlayAfterMove = 'none'
                $samples += [pscustomobject]@{
                    sample = $sample
                    activation_to_visible_ms = [Math]::Round($visible, 3)
                    selection_to_move_ms = [Math]::Round($move, 3)
                }
                $stage = 'passed'
                Write-Host "Semantic benchmark sample $sample : visible=$visible ms move=$move ms"
            } finally {
                # This is after both timed sections, including on first failure.
                # File/parse failures must not replace the real oracle result.
                $trace = @{ coverage = 'unavailable'; generation = $lastGeneration }
                try {
                    $daemonRows = @(Read-SemanticDiscoverRows $daemonTrace)
                    $providerRows = @(Read-SemanticDiscoverRows $providerTrace)
                    $trace = Get-SemanticDiscoverTrace $daemonRows $providerRows $lastGeneration
                    $lastGeneration = [uint64]$trace.generation
                } catch { Write-Warning 'Semantic Discover trace unavailable; primary oracle unchanged' }
                $attempts += [pscustomobject]@{
                    sample = $sample
                    oracle_stage = $stage
                    activation_to_visible_ms = if ($null -ne $visible) { [Math]::Round($visible, 3) } else { $null }
                    selection_to_move_ms = if ($null -ne $move) { [Math]::Round($move, 3) } else { $null }
                    overlay_after_move = $overlayAfterMove
                    trace = $trace
                }
            }
        }
        Save-Fixture 'benchmark-50-after-move.png'
    } finally {
        Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
        $activationStats = Measure-Percentiles @($samples | ForEach-Object { $_.activation_to_visible_ms })
        $receipt = @{
            schema_version = 2
            runner = $env:RUNNER_OS
            architecture = $env:RUNNER_ARCH
            commit = $actualSha
            checkout_tree = $discoverTree
            pr_head = $discoverPrHead
            executable_sha256 = $executableHash
            fixture_controls = 50
            attempts_planned = 20
            completed = $samples.Count
            click_count = $form.ClickCount
            polling_interval_ms = 20
            activation_to_visible = $activationStats
            selection_to_move = (Measure-Percentiles @($samples | ForEach-Object { $_.selection_to_move_ms }))
            meets_500ms_p95_goal = ($samples.Count -eq 20 -and $activationStats.p95_ms -lt 500)
            samples = $samples
            discover_trace_version = 1
        }
        Write-SemanticDiscoverReceipt $receipt $attempts $benchmarkPath $diagnosticsPath
        # Full bounded details are in the uploaded artifact, not the console.
        $lastAttempt = if ($attempts.Count -gt 0) { $attempts[-1] } else { $null }
        Write-Host "Semantic benchmark completed $($samples.Count)/20; last stage=$($lastAttempt.oracle_stage); last trace=$($lastAttempt.trace.coverage)"
    }
}

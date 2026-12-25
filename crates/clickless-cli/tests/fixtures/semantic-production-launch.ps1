param(
    [Parameter(Mandatory=$true)][string]$BinaryDirectory,
    [Parameter(Mandatory=$true)][string]$Evidence,
    [switch]$ConfigOnly,
    [switch]$UseInstalled
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Production launch oracle requires isolated CI' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-fixture-host.ps1')
. (Join-Path $PSScriptRoot 'semantic-window-evidence.ps1')
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('clickless production launch ' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $root 'installed'
$local = Join-Path $root 'local'
New-Item -ItemType Directory -Path $stage,$local -Force | Out-Null
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
$before = [SemanticOracle]::Cursor()
$envNames = @('LOCALAPPDATA','CLICKLESS_SEMANTIC_HOTKEY','CLICKLESS_SEMANTIC_TEST_INPUT','CLICKLESS_SEMANTIC_TEST_FAULT_FILE','CLICKLESS_NO_DIALOG','CLICKLESS_SETTINGS_UI')
$oldEnv = @{}
foreach ($name in $envNames) { $oldEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$daemon = $null
$settingsProcess = $null
$form = $null
$results = @()
$removed = $false
$finalOffReadback = $false
$finalOffScreenshot = $null
$workerWitness = $null
function Wait-Condition([string]$description, [int]$timeout, [scriptblock]$predicate) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $predicate) { return }
        if ($daemon -and $daemon.HasExited) { throw "Daemon exited during $description (exit=$($daemon.ExitCode))" }
        if ($settingsProcess -and $settingsProcess.HasExited) { throw "Settings exited during $description" }
        Start-Sleep -Milliseconds 40
    } while ($timer.ElapsedMilliseconds -lt $timeout)
    throw "Timed out: $description"
}
function Start-DirectProcess([string]$File, [string]$Arguments, [string]$Directory) {
    $psi = [Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $File
    $psi.Arguments = $Arguments
    $psi.WorkingDirectory = $Directory
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $false
    $psi.RedirectStandardInput = $false
    $psi.RedirectStandardOutput = $false
    $psi.RedirectStandardError = $false
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $psi
    try {
        if (-not $process.Start()) { throw "Direct process launch failed: $File" }
        $null = $process.Handle
        return $process
    } catch {
        $process.Dispose()
        throw
    }
}
function Get-Workers {
    @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId = $($daemon.Id)" |
        Where-Object { $_.Name -ieq 'clickless.exe' })
}
function Assert-Unmoved {
    $cursor = [SemanticOracle]::Cursor()
    if ($cursor.X -ne $before.X -or $cursor.Y -ne $before.Y -or $form.ClickCount -ne 0) {
        throw 'Production launch or rejected synthetic activation moved/clicked the pointer'
    }
}
try {
    if ($oldDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical DPI context' }
    $launchDir = if ($UseInstalled) { (Resolve-Path -LiteralPath $BinaryDirectory).Path } else { $stage }
    foreach ($binary in @('clickless.exe','clicklessctl.exe','clickless-settings.exe')) {
        $source = Join-Path $BinaryDirectory $binary
        if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Missing binary $binary" }
        if (-not $UseInstalled) { Copy-Item -LiteralPath $source -Destination $stage }
    }
    $gui = Join-Path $launchDir 'clickless.exe'
    $ctl = Join-Path $launchDir 'clicklessctl.exe'
    $cfg = Join-Path $root 'config.toml'
    $env:LOCALAPPDATA = $local
    $env:CLICKLESS_NO_DIALOG = '1'
    Remove-Item Env:CLICKLESS_SEMANTIC_HOTKEY -ErrorAction SilentlyContinue
    Remove-Item Env:CLICKLESS_SEMANTIC_TEST_INPUT -ErrorAction SilentlyContinue
    Remove-Item Env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE -ErrorAction SilentlyContinue
    & $ctl --smoke-a11y-worker
    if ($LASTEXITCODE -ne 0) { throw 'Staged console worker authentication failed' }
    $form = New-Object SemanticFixtureHost
    $form.Show()
    $button = $form.AddButton('Production launch target')
    $button.SetBounds(120, 70, 200, 80)
    # A malicious/accidental fixture environment value must have no authority
    # in the non-fixture build, even with a matching foreground HWND.
    $nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($form.Handle.ToInt64()):$nonce"
    $faultPath = Join-Path $root 'must-not-consume.txt'
    [IO.File]::WriteAllText($faultPath, 'hide-failure')
    $env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE = $faultPath

    # Seed only the initial state. All subsequent changes must go through
    # the actual standalone Win32 settings host and persist to the same file.
    [IO.File]::WriteAllText($cfg, 'semantic_hotkey = "off"')
    $env:CLICKLESS_SETTINGS_UI = 'native'
    $settingsExe = Join-Path $launchDir 'clickless-settings.exe'
    $modes = @('off','F8','F9')
    $previousIndex = 0
    $launchIndex = 0
    foreach ($mode in @('off','F8','F9','off')) {
        # Persist the last entered mode outside stdout so a killed child leaves a diagnostic breadcrumb.
        "mode=$mode; index=$launchIndex; utc=$([DateTimeOffset]::UtcNow.ToString('o'))" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        $index = [array]::IndexOf($modes, $mode)
        $readbackBefore = $modes[$previousIndex]
        $settingsScreenshot = $null
        if ($ConfigOnly) {
            [IO.File]::WriteAllText($cfg, ('semantic_hotkey = "' + $mode + '"'))
        } else {
        $settingsProcess = Start-DirectProcess $settingsExe ('--config "' + $cfg + '"') $launchDir
        Wait-Condition 'standalone Win32 settings ready' 10000 {
            $window = [SemanticOracle]::OwnedWindow('Clickless Settings', [uint32]$settingsProcess.Id)
            if ($window -eq [IntPtr]::Zero) { return $false }
            $combo = [SemanticOracle]::OwnedControl($window, [uint32]$settingsProcess.Id, 157)
            $combo -ne [IntPtr]::Zero -and [SemanticOracle]::IsWindowEnabled($combo)
        }
        $window = [SemanticOracle]::OwnedWindow('Clickless Settings', [uint32]$settingsProcess.Id)
        $pidSettings = [uint32]$settingsProcess.Id
        if ([SemanticOracle]::ComboIndex($window, $pidSettings, 157) -ne $previousIndex) {
            throw 'Reopened standalone settings did not load persisted semantic state'
        }
        if ($index -ne $previousIndex) {
            [void][SemanticOracle]::SetForegroundWindow($window)
            [SemanticOracle]::ChooseSemantic($window, $pidSettings, $index)
            $applyControl = [SemanticOracle]::OwnedControl($window, $pidSettings, 121)
            if ([SemanticOracle]::IsWindowEnabled($applyControl)) {
                throw 'Standalone settings enabled live Apply'
            }
            [SemanticOracle]::ClickSettingsButton($window, $pidSettings, 122)
            $saveControl = [SemanticOracle]::OwnedControl($window, $pidSettings, 122)
            if ([SemanticOracle]::IsWindowEnabled($saveControl)) {
                throw 'Standalone settings Save did not commit draft'
            }
            $contents = [IO.File]::ReadAllText($cfg)
            if ($mode -eq 'off') {
                if ($contents -match '(?m)^semantic_hotkey\s*=\s*"(F8|F9)"') {
                    throw 'Settings failed to disable semantic activation'
                }
            } elseif ($contents -notmatch ('(?m)^semantic_hotkey\s*=\s*"' + $mode + '"')) {
                throw "Settings failed to persist $mode"
            }
        }
        $settingsScreenshot = Save-SemanticWindowEvidence $window $pidSettings (Join-Path $Evidence "win32-settings-$launchIndex-$mode.png")
        [SemanticOracle]::CloseSettings($window, $pidSettings)
        if (-not $settingsProcess.WaitForExit(3000) -or $settingsProcess.ExitCode -ne 0) {
            throw 'Standalone Settings failed to exit cleanly'
        }
        $settingsProcess.Dispose()
        $settingsProcess = $null
        }
        $previousIndex = $index
        $launchIndex++
        "stage=check-config; mode=$mode" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        & $ctl --check-config --config $cfg
        if ($LASTEXITCODE -ne 0) { throw "Staged config rejected $mode" }
        "stage=start-daemon; mode=$mode" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        # Bypass ShellExecuteEx: WinGet's installed portable binary may be marked as downloaded.
        # Never inherit the bounded WinGet wrapper's redirected pipes.
        $startInfo = [Diagnostics.ProcessStartInfo]::new()
        $startInfo.FileName = $gui
        $startInfo.WorkingDirectory = $launchDir
        $startInfo.Arguments = '--no-tray --config "' + $cfg + '"'
        $startInfo.UseShellExecute = $false
        $startInfo.CreateNoWindow = $false
        $startInfo.RedirectStandardInput = $false
        $startInfo.RedirectStandardOutput = $false
        $startInfo.RedirectStandardError = $false
        $daemon = [Diagnostics.Process]::new()
        $daemon.StartInfo = $startInfo
        if (-not $daemon.Start()) { throw 'Direct production daemon launch failed' }
        $null = $daemon.Handle
        "stage=daemon-started; pid=$($daemon.Id); has_exited=$($daemon.HasExited)" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        # Use the process handle's Win32 image path and file identity rather
        # than MainModule's path spelling (long/short names or aliases).
        Wait-Condition 'production daemon image identity' 3000 {
            if ($daemon.HasExited) { throw "Daemon exited before image verification (exit=$($daemon.ExitCode))" }
            try {
                $image = [SemanticOracle]::ProcessImage($daemon.Handle)
            } catch [System.ComponentModel.Win32Exception] { return $false }
            if (-not [SemanticOracle]::SameFile($gui,$image)) {
                throw "Unexpected production executable identity: expected '$gui'; actual '$image'"
            }
            return $true
        }
        $daemonImage = [SemanticOracle]::ProcessImage($daemon.Handle)
        "stage=wait-grid; mode=$mode" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        Wait-Condition 'production grid overlay creation' 10000 {
            [SemanticOracle]::OwnsWindow('Clickless grid overlay', [uint32]$daemon.Id)
        }
        # Verify the real standalone Save handler cannot overwrite a running
        # daemon's configuration. Keep the rejected draft until explicit Cancel.
        $concurrentSaveRejected = $false
        if (-not $ConfigOnly -and $launchIndex -eq 1) {
            $originalHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $cfg).Hash
            $settingsProcess = Start-DirectProcess $settingsExe ('--config "' + $cfg + '"') $launchDir
            Wait-Condition 'concurrent standalone settings ready' 10000 {
                $window = [SemanticOracle]::OwnedWindow('Clickless Settings', [uint32]$settingsProcess.Id)
                if ($window -eq [IntPtr]::Zero) { return $false }
                $control = [SemanticOracle]::OwnedControl($window, [uint32]$settingsProcess.Id, 157)
                $control -ne [IntPtr]::Zero -and [SemanticOracle]::IsWindowEnabled($control)
            }
            $window = [SemanticOracle]::OwnedWindow('Clickless Settings', [uint32]$settingsProcess.Id)
            $pidSettings = [uint32]$settingsProcess.Id
            [void][SemanticOracle]::SetForegroundWindow($window)
            [SemanticOracle]::ChooseSemantic($window, $pidSettings, 1)
            [SemanticOracle]::ClickSettingsButton($window, $pidSettings, 122)
            if ((Get-FileHash -Algorithm SHA256 -LiteralPath $cfg).Hash -ne $originalHash) {
                throw 'Standalone Save changed config while daemon owned the guard'
            }
            if ([SemanticOracle]::ComboIndex($window, $pidSettings, 157) -ne 1 -or
                -not [SemanticOracle]::IsWindowEnabled([SemanticOracle]::OwnedControl($window, $pidSettings, 122))) {
                throw 'Rejected concurrent Save discarded its unsaved draft'
            }
            if ($daemon.HasExited -or @(Get-Workers).Count -ne 0) {
                throw 'Rejected Save disturbed running disabled daemon'
            }
            [SemanticOracle]::ClickSettingsButton($window, $pidSettings, 123)
            if (-not $settingsProcess.WaitForExit(3000) -or $settingsProcess.ExitCode -ne 0) {
                throw 'Discard after blocked Save failed'
            }
            $settingsProcess.Dispose()
            $settingsProcess = $null
            if ((Get-FileHash -Algorithm SHA256 -LiteralPath $cfg).Hash -ne $originalHash) {
                throw 'Discard modified persisted config'
            }
            $concurrentSaveRejected = $true
        }
        "stage=foreground; mode=$mode" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        $form.Activate()
        [void][SemanticOracle]::SetForegroundWindow($form.Handle)
        Wait-Condition 'production fixture foreground' 3000 {
            [SemanticOracle]::GetForegroundWindow() -eq $form.Handle
        }
        if ($mode -eq 'off') {
            Start-Sleep -Milliseconds 1000
            if (@(Get-Workers).Count -ne 0) { throw 'Disabled semantic mode started worker' }
        } else {
            Wait-Condition 'identified production warm worker' 5000 {
                @(Get-Workers).Count -eq 1
            }
            $workers = @(Get-Workers)
            if ($workers.Count -ne 1 -or $workers[0].CommandLine -notmatch '(?:^|\s)--a11y-worker(?:\s|$)') {
                throw 'Unexpected same-image production child'
            }
            $workerWitness = [Diagnostics.Process]::GetProcessById([int]$workers[0].ProcessId)
            $null = $workerWitness.Handle
        }
        # Observe rejection immediately and throughout each key trial,
        # not just after both events and a long sleep. This is sampled
        # evidence, not a continuous hardware pointer trace.
        $rejectionSamples = 0
        foreach ($vk in @(0x77,0x78)) {
            [SemanticOracle]::Key($form.Handle, [byte]$vk, $nonce)
            $observation = [Diagnostics.Stopwatch]::StartNew()
            do {
                Assert-Unmoved
                if ($daemon.HasExited) { throw 'Daemon exited during rejection trial' }
                if ([SemanticOracle]::VisibleOverlay('Clickless semantic overlay', [uint32]$daemon.Id)) {
                    throw 'Production binary accepted fixture-marked input'
                }
                if ([SemanticOracle]::GetForegroundWindow() -ne $form.Handle) {
                    throw 'Fixture lost foreground during rejection trial'
                }
                $rejectionSamples++
                Start-Sleep -Milliseconds 15
            } while ($observation.ElapsedMilliseconds -lt 750)
        }
        if (-not (Test-Path -LiteralPath $faultPath)) { throw 'Production consumed fixture-only fault' }
        if ($mode -eq 'off' -and @(Get-Workers).Count -ne 0) { throw 'Disabled mode warmed after injection' }
        $workerObserved = $null -ne $workerWitness
        "stage=stop-daemon; mode=$mode" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        Stop-Process -Id $daemon.Id -Force
        if (-not $daemon.WaitForExit(3000)) { throw 'Production daemon did not exit' }
        if ($workerWitness) {
            if (-not $workerWitness.WaitForExit(3000)) { throw 'Production worker survived daemon' }
            $workerWitness.Dispose()
            $workerWitness = $null
        }
        Assert-Unmoved
        # Actual installed release settings launch, separate from UIA interaction
        # certification. Open the same persisted F8 file from the package path.
        if ($ConfigOnly -and $UseInstalled -and $mode -eq 'F8') {
            $daemon.Dispose()
            $daemon = $null
            "stage=settings-screenshot-start; mode=F8" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
            $settingsProcess = Start-DirectProcess $settingsExe ('--config "' + $cfg + '"') $launchDir
            "stage=settings-started; pid=$($settingsProcess.Id); has_exited=$($settingsProcess.HasExited)" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
            Wait-Condition 'installed default-feature settings visible' 10000 {
                [SemanticOracle]::OwnedWindow('Clickless Settings',[uint32]$settingsProcess.Id) -ne [IntPtr]::Zero
            }
            $window = [SemanticOracle]::OwnedWindow('Clickless Settings',[uint32]$settingsProcess.Id)
            $settingsImage = [SemanticOracle]::ProcessImage($settingsProcess.Handle)
            if (-not [SemanticOracle]::SameFile($settingsExe,$settingsImage)) {
                throw "Unexpected installed Settings image identity: expected '$settingsExe'; actual '$settingsImage'"
            }
            $settingsScreenshot = Save-SemanticWindowEvidence $window ([uint32]$settingsProcess.Id) (Join-Path $Evidence 'installed-settings-F8.png')
            "stage=settings-screenshot-done; mode=F8" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
            [SemanticOracle]::CloseSettings($window,[uint32]$settingsProcess.Id)
            if (-not $settingsProcess.WaitForExit(5000) -or $settingsProcess.ExitCode -ne 0) { throw 'Installed Settings failed clean close' }
            $settingsProcess.Dispose()
            $settingsProcess = $null
        }
        "completed=$mode; index=$launchIndex; utc=$([DateTimeOffset]::UtcNow.ToString('o'))" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
        $results += [pscustomobject]@{ mode=$mode; daemon_image=$daemonImage; image_identity_verified=$true; settings_screenshot=$settingsScreenshot; settings_readback_verified=(-not $ConfigOnly); settings_readback_before=$(if (-not $ConfigOnly) { $readbackBefore } else { $null }); settings_save_exercised=(-not $ConfigOnly -and $launchIndex -gt 1); concurrent_save_rejected=$concurrentSaveRejected; worker_observed=$workerObserved; injected_activation_rejected=$true; rejection_samples=$rejectionSamples; daemon_exited=$true; observed_worker_exited=$workerObserved; click_count=$form.ClickCount }
        if ($daemon) { $daemon.Dispose(); $daemon = $null }
    }
    # Off -> F8 -> F9 -> Off previously read the prior selection at each
    # reopen, but never reopened the final Off state. Close the loop without
    # rewriting the file or launching another daemon.
    if (-not $ConfigOnly) {
        $finalHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $cfg).Hash
        $settingsProcess = Start-DirectProcess $settingsExe ('--config "' + $cfg + '"') $launchDir
        Wait-Condition 'final disabled Win32 settings ready' 10000 {
            $window = [SemanticOracle]::OwnedWindow('Clickless Settings',[uint32]$settingsProcess.Id)
            if ($window -eq [IntPtr]::Zero) { return $false }
            $combo = [SemanticOracle]::OwnedControl($window,[uint32]$settingsProcess.Id,157)
            $combo -ne [IntPtr]::Zero -and [SemanticOracle]::IsWindowEnabled($combo)
        }
        $window = [SemanticOracle]::OwnedWindow('Clickless Settings',[uint32]$settingsProcess.Id)
        $pidSettings = [uint32]$settingsProcess.Id
        if ([SemanticOracle]::ComboIndex($window,$pidSettings,157) -ne 0) { throw 'Final disabled setting did not survive reopen' }
        if ([SemanticOracle]::IsWindowEnabled([SemanticOracle]::OwnedControl($window,$pidSettings,122))) {
            throw 'Unmodified final settings unexpectedly dirty'
        }
        $finalOffScreenshot = Save-SemanticWindowEvidence $window $pidSettings (Join-Path $Evidence 'win32-settings-final-off-readback.png')
        [SemanticOracle]::CloseSettings($window,$pidSettings)
        if (-not $settingsProcess.WaitForExit(5000) -or $settingsProcess.ExitCode -ne 0) { throw 'Final settings failed clean close' }
        $settingsProcess.Dispose()
        $settingsProcess = $null
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $cfg).Hash -ne $finalHash) { throw 'Read-only final Settings reopen changed config' }
        Assert-Unmoved
        $finalOffReadback = $true
    }
    Remove-Item -LiteralPath $stage -Recurse -Force
    $removed = -not (Test-Path -LiteralPath $stage)
    if (-not $removed) { throw 'Staged binaries could not be removed' }
} catch {
    # The parent WinGet oracle intentionally does not redirect GUI-child pipes.
    # Persist the terminating exception before finally performs cleanup.
    $failure = $_
    $failurePath = Join-Path $Evidence 'production-launch-error.txt'
    @(
        "utc=$([DateTimeOffset]::UtcNow.ToString('o'))"
        "message=$($failure.Exception.Message)"
        "exception=$($failure.Exception.GetType().FullName)"
        "position=$($failure.InvocationInfo.PositionMessage)"
        "stack=$($failure.ScriptStackTrace)"
        "settings_pid=$(if ($settingsProcess) { $settingsProcess.Id } else { 'none' })"
        "settings_exited=$(if ($settingsProcess) { $settingsProcess.HasExited } else { 'none' })"
        "settings_screenshot_exists=$(Test-Path -LiteralPath (Join-Path $Evidence 'installed-settings-F8.png'))"
    ) | Set-Content -LiteralPath $failurePath
    "stage=production-launch-exception; message=$($failure.Exception.Message)" | Add-Content -LiteralPath (Join-Path $Evidence 'installed-launch-progress.log')
    throw
} finally {
    if ($settingsProcess) {
        if (-not $settingsProcess.HasExited) {
            Stop-Process -Id $settingsProcess.Id -Force
            [void]$settingsProcess.WaitForExit(3000)
        }
        $settingsProcess.Dispose()
    }
    if ($daemon -and -not $daemon.HasExited) {
        Stop-Process -Id $daemon.Id -Force
        [void]$daemon.WaitForExit(3000)
    }
    if ($daemon) {
        @(Get-CimInstance Win32_Process -Filter "ParentProcessId = $($daemon.Id)" -ErrorAction SilentlyContinue | Where-Object { $_.Name -ieq 'clickless.exe' }) | ForEach-Object {
            Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
        }
    }
    if ($workerWitness) { $workerWitness.Dispose() }
    if ($daemon) { $daemon.Dispose() }
    if ($form) { $form.Dispose() }
    foreach ($name in $envNames) { [Environment]::SetEnvironmentVariable($name, $oldEnv[$name], 'Process') }
    [void][SemanticOracle]::SetCursorPos($before.X,$before.Y)
    if ($oldDpi -ne [IntPtr]::Zero) { [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi) }
    @{
        scope=$(if ($ConfigOnly) { 'non-fixture release binaries, direct configuration only; no GUI persistence or physical activation claim' } else { 'non-fixture debug build, staged binaries, native Win32 message-driven settings, no installer or physical activation claim' })
        launches=$results
        final_off_readback=$finalOffReadback
        final_off_screenshot=$finalOffScreenshot
        staged_binaries_removed=$removed
        direct_installed_path=$UseInstalled.IsPresent
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'production-launch-result.json')
    Remove-Item -LiteralPath $root -Recurse -Force
}

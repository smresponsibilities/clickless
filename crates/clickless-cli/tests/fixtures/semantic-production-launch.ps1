param(
    [Parameter(Mandatory=$true)][string]$BinaryDirectory,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Production launch oracle requires isolated CI' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-fixture-host.ps1')
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('clickless production launch ' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $root 'installed'
$local = Join-Path $root 'local'
New-Item -ItemType Directory -Path $stage,$local -Force | Out-Null
$before = [SemanticOracle]::Cursor()
$oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
$envNames = @('LOCALAPPDATA','CLICKLESS_SEMANTIC_HOTKEY','CLICKLESS_SEMANTIC_TEST_INPUT','CLICKLESS_SEMANTIC_TEST_FAULT_FILE','CLICKLESS_NO_DIALOG')
$oldEnv = @{}
foreach ($name in $envNames) { $oldEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$daemon = $null
$form = $null
$results = @()
$removed = $false
$workerWitness = $null
function Wait-Condition([string]$description, [int]$timeout, [scriptblock]$predicate) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $predicate) { return }
        if ($daemon -and $daemon.HasExited) { throw "Daemon exited during $description" }
        Start-Sleep -Milliseconds 40
    } while ($timer.ElapsedMilliseconds -lt $timeout)
    throw "Timed out: $description"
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
    foreach ($binary in @('clickless.exe','clicklessctl.exe','clickless-settings.exe')) {
        Copy-Item -LiteralPath (Join-Path $BinaryDirectory $binary) -Destination $stage
    }
    $gui = Join-Path $stage 'clickless.exe'
    $ctl = Join-Path $stage 'clicklessctl.exe'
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

    foreach ($mode in @('off','F8','F9','off')) {
        [IO.File]::WriteAllText($cfg, ('semantic_hotkey = "' + $mode + '"'))
        & $ctl --check-config --config $cfg
        if ($LASTEXITCODE -ne 0) { throw "Staged config rejected $mode" }
        $daemon = Start-Process -FilePath $gui -ArgumentList @('--no-tray','--config',('"' + $cfg + '"')) -PassThru
        Wait-Condition 'production grid overlay creation' 10000 {
            [SemanticOracle]::OwnsWindow('Clickless grid overlay', [uint32]$daemon.Id)
        }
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
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        [SemanticOracle]::Key($form.Handle, 0x78, $nonce)
        Start-Sleep -Milliseconds 750
        Assert-Unmoved
        if ([SemanticOracle]::VisibleOverlay('Clickless semantic overlay', [uint32]$daemon.Id)) {
            throw 'Production binary accepted fixture-marked input'
        }
        if (-not (Test-Path -LiteralPath $faultPath)) { throw 'Production consumed fixture-only fault' }
        if ($mode -eq 'off' -and @(Get-Workers).Count -ne 0) { throw 'Disabled mode warmed after injection' }
        $workerObserved = $null -ne $workerWitness
        Stop-Process -Id $daemon.Id -Force
        if (-not $daemon.WaitForExit(3000)) { throw 'Production daemon did not exit' }
        if ($workerWitness) {
            if (-not $workerWitness.WaitForExit(3000)) { throw 'Production worker survived daemon' }
            $workerWitness.Dispose()
            $workerWitness = $null
        }
        Assert-Unmoved
        $results += [pscustomobject]@{ mode=$mode; worker_observed=$workerObserved; injected_activation_rejected=$true; daemon_exited=$true; observed_worker_exited=$workerObserved; click_count=$form.ClickCount }
        $daemon.Dispose()
        $daemon = $null
    }
    Remove-Item -LiteralPath $stage -Recurse -Force
    $removed = -not (Test-Path -LiteralPath $stage)
    if (-not $removed) { throw 'Staged binaries could not be removed' }
} finally {
    if ($daemon -and -not $daemon.HasExited) {
        Stop-Process -Id $daemon.Id -Force
        [void]$daemon.WaitForExit(3000)
    }
    if ($workerWitness) { $workerWitness.Dispose() }
    if ($daemon) { $daemon.Dispose() }
    if ($form) { $form.Dispose() }
    foreach ($name in $envNames) { [Environment]::SetEnvironmentVariable($name, $oldEnv[$name], 'Process') }
    [void][SemanticOracle]::SetCursorPos($before.X,$before.Y)
    if ($oldDpi -ne [IntPtr]::Zero) { [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi) }
    @{
        scope='non-fixture debug build, staged binaries, no installer or physical activation claim'
        launches=$results
        staged_binaries_removed=$removed
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'production-launch-result.json')
    Remove-Item -LiteralPath $root -Recurse -Force
}

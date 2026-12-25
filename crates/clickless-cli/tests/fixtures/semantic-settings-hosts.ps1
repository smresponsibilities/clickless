param(
    [Parameter(Mandatory=$true)][string]$BinaryDirectory,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Settings oracle requires isolated CI' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-window-evidence.ps1')
. (Join-Path $PSScriptRoot 'semantic-settings-evidence.ps1')
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('semantic-hosts-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$names = @('LOCALAPPDATA','CLICKLESS_SETTINGS_UI','CLICKLESS_SEMANTIC_HOTKEY','CLICKLESS_NO_DIALOG')
$old = @{}
foreach ($name in $names) { $old[$name] = [Environment]::GetEnvironmentVariable($name,'Process') }
$settings = $null
$client = $null
$cases = @()
$failures = @()
$exe = (Resolve-Path -LiteralPath (Join-Path $BinaryDirectory 'clickless-settings.exe')).Path
$ctl = (Resolve-Path -LiteralPath (Join-Path $BinaryDirectory 'clicklessctl.exe')).Path
$clientScript = Join-Path $PSScriptRoot 'semantic-settings-uia-client.ps1'
try {
    $env:LOCALAPPDATA = Join-Path $root 'local'
    New-Item -ItemType Directory -Path $env:LOCALAPPDATA | Out-Null
    $env:CLICKLESS_NO_DIALOG = '1'
    Remove-Item Env:CLICKLESS_SEMANTIC_HOTKEY -ErrorAction SilentlyContinue
    foreach ($hostName in @('WinUI','GPUI')) {
        try {
        $cfg = Join-Path $root "$hostName.toml"
        [IO.File]::WriteAllText($cfg, 'semantic_hotkey = "off"')
        $previous = 'Off'
        $trial = 0
        foreach ($next in @('F8','F9','Off','Off')) {
            $trial++
            if ($hostName -eq 'WinUI') {
                $env:CLICKLESS_SETTINGS_UI = 'native'
            } else {
                Remove-Item Env:CLICKLESS_SETTINGS_UI -ErrorAction SilentlyContinue
            }
            $beforeHash = (Get-FileHash -LiteralPath $cfg -Algorithm SHA256).Hash
            $settings = Start-Process -FilePath $exe -ArgumentList @('--config',('"' + $cfg + '"')) -PassThru
            $title = if ($hostName -eq 'WinUI') { 'Clickless Settings' } else { 'Clickless' }
            $wait = [Diagnostics.Stopwatch]::StartNew()
            do {
                if ($settings.HasExited) { throw "$hostName exited before showing Settings" }
                $window = [SemanticOracle]::OwnedWindow($title,[uint32]$settings.Id)
                if ($window -ne [IntPtr]::Zero) { break }
                Start-Sleep -Milliseconds 50
            } while ($wait.ElapsedMilliseconds -lt 10000)
            if ($window -eq [IntPtr]::Zero) { throw "$hostName Settings window unavailable" }
            $beforeScreenshot = Save-SemanticWindowEvidence $window ([uint32]$settings.Id) (Join-Path $Evidence "$hostName-$trial-before.png")
            $result = Join-Path $Evidence "$hostName-$trial-uia.json"
            $out = Join-Path $Evidence "$hostName-$trial-stdout.txt"
            $err = Join-Path $Evidence "$hostName-$trial-stderr.txt"
            $client = Start-Process powershell.exe -ArgumentList @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',('"' + $clientScript + '"'),'-SettingsPid',$settings.Id,'-HostName',$hostName,'-Previous',$previous,'-Next',$next,'-Result',('"' + $result + '"')) -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
            # Retain the native handle before the short-lived UIA child exits.
            # PowerShell's Start-Process can otherwise return an empty ExitCode.
            [void]$client.Handle
            if (-not $client.WaitForExit(25000)) { throw "$hostName UI Automation client timed out" }
            $client.WaitForExit()
            $clientExit = $client.ExitCode
            if ($null -eq $clientExit -or $clientExit -ne 0 -or -not (Test-Path -LiteralPath $result)) {
                $stderrText = if (Test-Path -LiteralPath $err) { (Get-Content -LiteralPath $err -Tail 30) -join ' | ' } else { '(no stderr)' }
                $stdoutText = if (Test-Path -LiteralPath $out) { (Get-Content -LiteralPath $out -Tail 15) -join ' | ' } else { '(no stdout)' }
                throw "$hostName UI Automation interaction failed (exit=$clientExit); stderr=$stderrText; stdout=$stdoutText"
            }
            $client.Dispose()
            $client = $null
            $childReport = Get-Content -LiteralPath $result -Raw | ConvertFrom-Json
            Assert-SemanticSettingsEvidence $childReport $hostName $settings.Id $previous $next
            # Save may run on a background executor (GPUI); require disk
            # evidence before closing, without overwriting the config.
            $watch = [Diagnostics.Stopwatch]::StartNew()
            do {
                $raw = [IO.File]::ReadAllText($cfg)
                $matchesMode = Test-SemanticSerializedMode $raw $next
                if ($matchesMode) { break }
                if ($settings.HasExited) { throw "$hostName exited before persisted Save" }
                Start-Sleep -Milliseconds 50
            } while ($watch.ElapsedMilliseconds -lt 5000)
            if (-not $matchesMode) { throw "$hostName failed to persist $next" }
            & $ctl --check-config --config $cfg
            if ($LASTEXITCODE -ne 0) { throw "$hostName saved invalid configuration" }
            $afterHash = (Get-FileHash -LiteralPath $cfg -Algorithm SHA256).Hash
            if ($next -ceq $previous -and $beforeHash -ne $afterHash) { throw "$hostName changed config without Save" }
            if ($next -cne $previous -and $beforeHash -eq $afterHash) { throw "$hostName Save did not change persisted bytes" }
            $afterScreenshot = Save-SemanticWindowEvidence $window ([uint32]$settings.Id) (Join-Path $Evidence "$hostName-$trial-after.png")
            $settings.Refresh()
            if (-not $settings.CloseMainWindow() -or -not $settings.WaitForExit(5000) -or $settings.ExitCode -ne 0) {
                throw "$hostName Settings failed clean close"
            }
            $settings.Dispose()
            $settings = $null
            if ((Get-FileHash -LiteralPath $cfg -Algorithm SHA256).Hash -ne $afterHash) { throw "$hostName close changed persisted config" }
            $cases += [pscustomobject]@{ host=$hostName; previous=$previous; next=$next; readback=$true; persisted=$true; config_valid=$true; config_sha256=$afterHash; save_invoked=$childReport.save_invoked; clean_close=$true; before_screenshot=$beforeScreenshot; after_screenshot=$afterScreenshot }
            $previous = $next
        }
        } catch {
            $failures += [pscustomobject]@{ host=$hostName; trial=$trial; previous=$previous; next=$next; error=$_.Exception.Message }
            Write-Warning "$hostName acceptance failed: $($_.Exception.Message)"
        } finally {
            # Isolate hosts: a failing or hung provider must not prevent the
            # other host from producing its own independent result.
            if ($client) {
                if (-not $client.HasExited) { Stop-Process -Id $client.Id -Force; [void]$client.WaitForExit(3000) }
                $client.Dispose()
                $client = $null
            }
            if ($settings) {
                if (-not $settings.HasExited) { Stop-Process -Id $settings.Id -Force; [void]$settings.WaitForExit(3000) }
                $settings.Dispose()
                $settings = $null
            }
        }
    }
    if ($failures.Count -ne 0) { throw 'One or more default settings host acceptance gates failed' }
} finally {
    if ($client) {
        if (-not $client.HasExited) { Stop-Process -Id $client.Id -Force; [void]$client.WaitForExit(3000) }
        $client.Dispose()
    }
    if ($settings) {
        if (-not $settings.HasExited) { Stop-Process -Id $settings.Id -Force; [void]$settings.WaitForExit(3000) }
        $settings.Dispose()
    }
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable($name,$old[$name],'Process') }
    @{ scope='independent UIA patterns, not physical keyboard'; cases=$cases; failures=$failures } |
        ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'semantic-settings-hosts-result.json')
    Remove-Item -LiteralPath $root -Recurse -Force
}

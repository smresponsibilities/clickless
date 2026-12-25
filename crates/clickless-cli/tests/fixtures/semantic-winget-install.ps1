# Isolated hosted runner only; local manifest, distinct CI package ID and aliases.
param([Parameter(Mandatory=$true)][string]$Evidence)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'WinGet oracle requires isolated CI' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../../..')).Path
$archiveName = 'Clickless-windows-x64-semantic-candidate.zip'
$archive = Join-Path $Evidence $archiveName
$report = Get-Content -LiteralPath (Join-Path $Evidence 'windows-dependencies.json') -Raw | ConvertFrom-Json
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($hash -ne $report.sha256) { throw 'Archive changed after dependency audit' }
. (Join-Path $PSScriptRoot 'semantic-package-evidence.ps1')
$archiveResult = Read-SemanticPackageEvidence $Evidence $hash
$root = Join-Path $env:RUNNER_TEMP ('semantic-winget-' + [guid]::NewGuid().ToString('N'))
$served = Join-Path $root 'served'
$install = Join-Path $root 'installed'
New-Item -ItemType Directory -Path $served -Force | Out-Null
$packageId = 'smresponsibilities.ClicklessSemanticCI'
$aliases = @('clickless-semantic-ci','clicklessctl-semantic-ci','clickless-settings-semantic-ci')
$linkDir = Join-Path $env:LOCALAPPDATA 'Microsoft/WinGet/Links'
$packageRoot = Join-Path $env:LOCALAPPDATA 'Microsoft/WinGet/Packages'
$manifest = Join-Path $root 'clickless-semantic-ci.yaml'
$server = $null
$attempted = $false
$installed = $false
$launchPassed = $false
$removed = $false
$enabled = $false
$bin = $null
$stageTimes = @()
$failures = [Collections.Generic.List[object]]::new()
function Record-OracledFailure([string]$Stage, [System.Management.Automation.ErrorRecord]$Failure) {
    $failures.Add([pscustomobject]@{stage=$Stage; error_id=$Failure.FullyQualifiedErrorId; kind=$Failure.Exception.GetType().Name; message=$Failure.Exception.Message})
    Write-Warning ("WinGet {0}: {1}" -f $Stage,$Failure.Exception.Message)
}
function Invoke-BoundedStage([string]$Name, [string]$File, [string[]]$Arguments, [int]$Seconds) {
    $safe = $Name -replace '[^a-zA-Z0-9_-]', '-'
    $stdout = Join-Path $Evidence "winget-$safe-stdout.txt"
    $stderr = Join-Path $Evidence "winget-$safe-stderr.txt"
    $start = [DateTimeOffset]::UtcNow
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $proc = $null
    try {
        $psi = [Diagnostics.ProcessStartInfo]::new()
        $psi.FileName = $File
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        # Production launches a long-lived GUI; never hold its inherited pipe writers open.
        $capturePipes = $Name -ne 'production-launch'
        $psi.RedirectStandardOutput = $capturePipes
        $psi.RedirectStandardError = $capturePipes
        # Windows PowerShell 5.1 targets .NET Framework (no ArgumentList API).
        $psi.Arguments = (($Arguments | ForEach-Object { '"' + ($_ -replace '"', '\\"') + '"' }) -join ' ')
        $proc = [Diagnostics.Process]::new()
        $proc.StartInfo = $psi
        if (-not $proc.Start()) { throw "Unable to start $Name" }
        if ($capturePipes) {
            $outTask = $proc.StandardOutput.ReadToEndAsync()
            $errTask = $proc.StandardError.ReadToEndAsync()
        }
        if (-not $proc.WaitForExit($Seconds * 1000)) {
            $processes = @(Get-CimInstance Win32_Process | Where-Object {
                $_.ProcessId -eq $proc.Id -or $_.ParentProcessId -eq $proc.Id -or
                $_.Name -match 'winget|clickless|powershell|AppInstaller'
            } | Select-Object ProcessId,ParentProcessId,Name,CommandLine)
            $processes | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Evidence "winget-$safe-processes.json")
            $diag = Join-Path $env:LOCALAPPDATA 'Packages/Microsoft.DesktopAppInstaller_8wekyb3d8bbwe/LocalState/DiagOutputDir'
            if (Test-Path $diag) {
                $target = Join-Path $Evidence "winget-$safe-diag"
                New-Item -ItemType Directory -Path $target -Force | Out-Null
                Get-ChildItem $diag -Filter '*.log' -File | Copy-Item -Destination $target -ErrorAction SilentlyContinue
            }
            & taskkill.exe /PID $proc.Id /T /F 2>&1 | Out-File (Join-Path $Evidence "winget-$safe-kill.txt")
            $progress = Join-Path $Evidence 'winget-launch/installed-launch-progress.log'
            $lastStage = if (Test-Path -LiteralPath $progress) {
                (Get-Content -LiteralPath $progress -Tail 8) -join '; '
            } else { 'no installed launch progress emitted' }
            # Preserve the exact stage and last successful mode in the Actions log,
            # even when the timeout kills the child before its JSON report is written.
            throw "$Name timed out after $([math]::Round($watch.Elapsed.TotalSeconds,2)) seconds (cap=$Seconds); progress: $lastStage"
        }
        if ($capturePipes) {
            [IO.File]::WriteAllText($stdout, $outTask.GetAwaiter().GetResult())
            [IO.File]::WriteAllText($stderr, $errTask.GetAwaiter().GetResult())
        }
        if ($proc.ExitCode -ne 0) {
            # A failed WinGet command is diagnostic evidence too, not just a timeout.
            $diag = Join-Path $env:LOCALAPPDATA 'Packages/Microsoft.DesktopAppInstaller_8wekyb3d8bbwe/LocalState/DiagOutputDir'
            if (Test-Path -LiteralPath $diag) {
                $target = Join-Path $Evidence "winget-$safe-diag"
                New-Item -ItemType Directory -Path $target -Force | Out-Null
                Get-ChildItem -LiteralPath $diag -Filter '*.log' -File | Copy-Item -Destination $target -ErrorAction SilentlyContinue
            }
            throw "$Name failed (exit=$($proc.ExitCode), hex=0x$($proc.ExitCode.ToString('X8'))); stdout=$stdout stderr=$stderr"
        }
    } finally {
        $watch.Stop()
        $script:stageTimes += [pscustomobject]@{ stage=$Name; start_utc=$start.ToString('o'); elapsed_seconds=[math]::Round($watch.Elapsed.TotalSeconds,3); cap_seconds=$Seconds }
        $script:stageTimes | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Evidence 'semantic-winget-stage-timings.json')
        if ($proc) { $proc.Dispose() }
    }
}
function Assert-Command([string]$description) {
    if ($LASTEXITCODE -ne 0) { throw "$description failed: $LASTEXITCODE" }
}
try {
    $winget = (Get-Command winget.exe -ErrorAction Stop).Source
    & $winget --version
    Assert-Command 'WinGet version'
    # Do not silently install another package or modify a real user's source.
    foreach ($alias in $aliases) {
        if (Test-Path -LiteralPath (Join-Path $linkDir "$alias.exe")) { throw 'CI alias already exists' }
    }
    $existing = @(Get-ChildItem -LiteralPath $packageRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$packageId*" })
    if ($existing.Count -ne 0) { throw 'CI package already exists' }
    & $winget settings --enable LocalManifestFiles
    Assert-Command 'Enable local manifests on isolated runner'
    $enabled = $true
    Copy-Item -LiteralPath $archive -Destination $served
    $serveScript = Join-Path $repo 'scripts/serve_prepublication.py'
    $server = Start-Process -FilePath python -ArgumentList @(('"' + $serveScript + '"'),('"' + $served + '"')) -PassThru -RedirectStandardOutput (Join-Path $Evidence 'winget-http-out.txt') -RedirectStandardError (Join-Path $Evidence 'winget-http-err.txt')
    $url = 'http://127.0.0.1:8765/' + $archiveName
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        if ($server.HasExited) { throw 'Local archive server exited' }
        try { if ((Invoke-WebRequest $url -Method Head).StatusCode -eq 200) { $ready = $true; break } } catch { Start-Sleep -Milliseconds 250 }
    }
    if (-not $ready) { throw 'Local archive server not ready' }
    @"
PackageIdentifier: $packageId
PackageVersion: $($archiveResult.version)
PackageLocale: en-US
Publisher: Clickless CI
PackageName: Clickless Semantic CI
License: MIT OR Apache-2.0
ShortDescription: Isolated unpublished semantic candidate
Installers:
- Architecture: x64
  InstallerType: zip
  NestedInstallerType: portable
  NestedInstallerFiles:
  - RelativeFilePath: clickless.exe
    PortableCommandAlias: clickless-semantic-ci
  - RelativeFilePath: clicklessctl.exe
    PortableCommandAlias: clicklessctl-semantic-ci
  - RelativeFilePath: clickless-settings.exe
    PortableCommandAlias: clickless-settings-semantic-ci
  InstallerUrl: $url
  InstallerSha256: $($hash.ToUpperInvariant())
ManifestType: singleton
ManifestVersion: 1.6.0
"@ | Set-Content -Encoding UTF8 -LiteralPath $manifest
    Invoke-BoundedStage 'validate' $winget @('validate','--manifest',$manifest) 30
    $attempted = $true
    Invoke-BoundedStage 'install' $winget @('install','--manifest',$manifest,'--scope','user','--location',$install,'--silent','--disable-interactivity','--accept-package-agreements','--accept-source-agreements','--verbose-logs') 120
    $installed = $true
    $candidates = @()
    if (Test-Path -LiteralPath (Join-Path $install 'clickless.exe')) { $candidates += $install }
    $candidates += @(Get-ChildItem -LiteralPath $packageRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "$packageId*" -and (Test-Path -LiteralPath (Join-Path $_.FullName 'clickless.exe')) } |
        ForEach-Object { $_.FullName })
    $candidates = @($candidates | Sort-Object -Unique)
    if ($candidates.Count -ne 1) { throw 'Cannot independently identify installed WinGet directory' }
    $bin = $candidates[0]
    foreach ($member in $archiveResult.members) {
        $path = Join-Path $bin $member.name
        if ((Get-Item -LiteralPath $path).Length -ne $member.bytes) { throw "Installed member length mismatch: $($member.name)" }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $member.sha256) { throw "WinGet installed mismatched bytes: $($member.name)" }
    }
    $actual = (& (Join-Path $bin 'clicklessctl.exe') --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $actual -cne "clickless $($archiveResult.version)") { throw "Installed version mismatch: $actual" }
    foreach ($alias in $aliases) {
        if (-not (Test-Path -LiteralPath (Join-Path $linkDir "$alias.exe"))) { throw "Missing WinGet link $alias" }
    }
    Invoke-BoundedStage 'worker-smoke' (Join-Path $linkDir 'clicklessctl-semantic-ci.exe') @('--smoke-a11y-worker') 30
    # A previous test must not contaminate the installed-path acceptance run.
    $leftovers = @(Get-CimInstance Win32_Process | Where-Object { $_.Name -in @('clickless.exe','clickless-settings.exe','clicklessctl.exe') } | Select-Object ProcessId,ParentProcessId,Name,CommandLine)
    if ($leftovers.Count -ne 0) {
        $leftovers | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $Evidence 'winget-prelaunch-leftovers.json')
        throw 'Existing Clickless process before WinGet production launch'
    }
    Invoke-BoundedStage 'production-launch' 'powershell.exe' @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',(Join-Path $PSScriptRoot 'semantic-production-launch.ps1'),'-BinaryDirectory',$bin,'-Evidence',(Join-Path $Evidence 'winget-launch'),'-ConfigOnly','-UseInstalled') 240
    $launchPassed = $true
} catch {
    Record-OracledFailure 'install-or-launch' $_
} finally {
    try {
        if ($attempted) {
            Invoke-BoundedStage 'uninstall' $winget @('uninstall','--manifest',$manifest,'--scope','user','--purge','--silent','--disable-interactivity','--verbose-logs','--accept-source-agreements') 120
            if ($installed) {
                if ($bin -and (Test-Path -LiteralPath (Join-Path $bin 'clickless.exe'))) { throw 'WinGet executable remains' }
                foreach ($alias in $aliases) {
                    if (Test-Path -LiteralPath (Join-Path $linkDir "$alias.exe")) { throw "WinGet link remains: $alias" }
                }
                if (@(Get-ChildItem -LiteralPath $packageRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$packageId*" }).Count -ne 0) { throw 'WinGet package directory remains' }
                $removed = $true
            }
        }
    } catch {
        Record-OracledFailure 'uninstall-or-verify-cleanup' $_
    } finally {
        try {
            if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force }
        } catch { Record-OracledFailure 'stop-fixture-server' $_ }
        try {
            if ($enabled) {
                & $winget settings --disable LocalManifestFiles
                Assert-Command 'Restore local manifest setting on isolated runner'
            }
        } catch { Record-OracledFailure 'restore-local-manifest-setting' $_ }
        try {
            Remove-Item -LiteralPath $root -Recurse -Force
        } catch { Record-OracledFailure 'remove-fixture-directory' $_ }
        @{archive_sha256=$hash; installed=$installed; installed_path_launch_passed=$launchPassed; uninstalled_and_links_removed=$removed; failures=$failures.ToArray(); scope='local CI-only WinGet manifest; no published package or submission'} |
            ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'semantic-winget-result.json')
    }
}
if ($failures.Count -or -not ($installed -and $launchPassed -and $removed)) {
    $stages = ($failures | ForEach-Object { $_.stage }) -join ', '
    throw "WinGet acceptance failed; stages: $stages; see semantic-winget-result.json and per-stage receipts"
}

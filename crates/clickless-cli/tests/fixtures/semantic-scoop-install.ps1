# Only the locally built, PE-audited archive; no external bucket or release writes.
param([Parameter(Mandatory=$true)][string]$Evidence)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Scoop oracle requires isolated CI' }
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../../..')).Path
$archiveName = 'Clickless-windows-x64-semantic-candidate.zip'
$archive = Join-Path $Evidence $archiveName
$report = Get-Content -LiteralPath (Join-Path $Evidence 'windows-dependencies.json') -Raw | ConvertFrom-Json
$hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($hash -ne $report.sha256) { throw 'Archive changed after dependency audit' }
$archiveResult = Get-Content -LiteralPath (Join-Path $Evidence 'semantic-release-archive-result.json') -Raw | ConvertFrom-Json
if ($archiveResult.source_sha -cne $env:GITHUB_SHA -or $archiveResult.archive_sha256 -ine $hash -or
    -not $archiveResult.extracted_launch_passed -or -not $archiveResult.extracted_files_removed) {
    throw 'Archive evidence does not match successful acceptance of this workflow commit'
}
if ($archiveResult.version -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { throw 'Invalid candidate version evidence' }
$expected = @('clickless.exe','clicklessctl.exe','clickless-settings.exe','README.md','LICENSE-MIT','LICENSE-APACHE')
$members = @($archiveResult.members)
if ($members.Count -ne $expected.Count -or
    @($members.name | Sort-Object -Unique).Count -ne $expected.Count -or
    @(Compare-Object ($expected | Sort-Object) ($members.name | Sort-Object) -CaseSensitive).Count -ne 0) {
    throw 'Incomplete archive member evidence'
}
foreach ($member in $members) {
    if ($member.sha256 -notmatch '^[0-9a-fA-F]{64}$' -or $member.bytes -le 0) { throw 'Invalid archive member hash or byte count' }
}
$root = Join-Path $env:RUNNER_TEMP ('semantic-scoop-' + [guid]::NewGuid().ToString('N'))
$oldScoop = $env:SCOOP
$oldPath = $env:PATH
$env:SCOOP = Join-Path $root 'scoop'
$served = Join-Path $root 'served'
New-Item -ItemType Directory -Path $served -Force | Out-Null
$server = $null
$installed = $false
$launchPassed = $false
$removed = $false
$scoop = Join-Path $env:SCOOP 'apps/scoop/current/bin/scoop.ps1'
$package = 'clickless'
try {
    $installer = Join-Path $root 'scoop-install.ps1'
    Invoke-WebRequest 'https://raw.githubusercontent.com/ScoopInstaller/Install/e983215f03f87e63e341337fe106fb5fc9c35bd1/install.ps1' -OutFile $installer
    & $installer -ScoopDir $env:SCOOP -RunAsAdmin
    if (-not (Test-Path -LiteralPath $scoop)) { throw 'Scoop bootstrap did not install command' }
    Copy-Item -LiteralPath $archive -Destination $served
    $serveScript = Join-Path $repo 'scripts/serve_prepublication.py'
    $server = Start-Process -FilePath python -ArgumentList @(('"' + $serveScript + '"'),('"' + $served + '"')) -PassThru -RedirectStandardOutput (Join-Path $Evidence 'scoop-http-out.txt') -RedirectStandardError (Join-Path $Evidence 'scoop-http-err.txt')
    $url = 'http://127.0.0.1:8765/' + $archiveName
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        if ($server.HasExited) { throw 'Local archive server exited' }
        try { if ((Invoke-WebRequest $url -Method Head).StatusCode -eq 200) { $ready = $true; break } } catch { Start-Sleep -Milliseconds 250 }
    }
    if (-not $ready) { throw 'Local archive server not ready' }
    $version = $archiveResult.version
    $manifest = Join-Path $root 'clickless.json'
    @{
        version=$version
        description='Local unpublished Clickless semantic candidate'
        homepage='https://github.com/smresponsibilities/clickless'
        license='MIT OR Apache-2.0'
        url=$url
        hash=$hash
        bin=@('clickless.exe','clicklessctl.exe','clickless-settings.exe')
    } | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 -LiteralPath $manifest
    & $scoop install $manifest
    if ($LASTEXITCODE -ne 0) { throw 'Scoop candidate install failed' }
    $installed = $true
    $bin = Join-Path $env:SCOOP "apps/clickless/$version"
    foreach ($member in $archiveResult.members) {
        $path = Join-Path $bin $member.name
        if ((Get-Item -LiteralPath $path).Length -ne $member.bytes) { throw "Installed member length mismatch: $($member.name)" }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash -ne $member.sha256) {
            throw "Scoop installed mismatched file: $($member.name)"
        }
    }
    $actual = (& (Join-Path $bin 'clicklessctl.exe') --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $actual -cne "clickless $($archiveResult.version)") { throw "Installed version mismatch: $actual" }
    foreach ($name in @('clickless','clicklessctl','clickless-settings')) {
        if (-not (Test-Path -LiteralPath (Join-Path $env:SCOOP "shims/$name.exe"))) { throw "Missing Scoop shim $name" }
    }
    & (Join-Path $env:SCOOP 'shims/clicklessctl.exe') --smoke-a11y-worker
    if ($LASTEXITCODE -ne 0) { throw 'Installed shim worker smoke failed' }
    $launchEvidence = Join-Path $Evidence 'scoop-launch'
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'semantic-production-launch.ps1') -BinaryDirectory $bin -Evidence $launchEvidence -ConfigOnly -UseInstalled
    if ($LASTEXITCODE -ne 0) { throw 'Scoop installed native launch oracle failed' }
    $launchPassed = $true
} finally {
    try {
        if (Test-Path -LiteralPath (Join-Path $env:SCOOP 'apps/clickless/current')) {
            & $scoop uninstall $package
            if ($LASTEXITCODE -ne 0) { throw 'Scoop uninstall failed' }
        }
        if ($installed) {
            if (Test-Path -LiteralPath (Join-Path $env:SCOOP 'apps/clickless/current')) { throw 'Scoop current installation remains' }
            if (Test-Path -LiteralPath $bin) { throw 'Scoop installed version directory remains' }
            foreach ($name in @('clickless','clicklessctl','clickless-settings')) {
                if (Test-Path -LiteralPath (Join-Path $env:SCOOP "shims/$name.exe")) { throw "Scoop shim remains: $name" }
            }
            $removed = $true
        }
    } finally {
        if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force }
        $env:SCOOP = $oldScoop
        $env:PATH = $oldPath
        @{archive_sha256=$hash; installed=$installed; installed_bytes_launch_passed=$launchPassed; uninstalled_and_shims_removed=$removed; scope='local Scoop manifest; no published package or WinGet certification'} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'semantic-scoop-result.json')
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}

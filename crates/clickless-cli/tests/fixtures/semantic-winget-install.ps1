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
    & $winget validate --manifest $manifest
    Assert-Command 'Local manifest validation'
    $attempted = $true
    & $winget install --manifest $manifest --scope user --location $install --disable-interactivity --accept-package-agreements --accept-source-agreements
    Assert-Command 'Local WinGet install'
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
    & (Join-Path $linkDir 'clicklessctl-semantic-ci.exe') --smoke-a11y-worker
    Assert-Command 'Installed WinGet link worker authentication'
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'semantic-production-launch.ps1') -BinaryDirectory $bin -Evidence (Join-Path $Evidence 'winget-launch') -ConfigOnly -UseInstalled
    Assert-Command 'WinGet installed native launch oracle'
    $launchPassed = $true
} finally {
    try {
        if ($attempted) {
            & $winget uninstall --id $packageId --exact --scope user --purge --disable-interactivity --accept-source-agreements
            if ($installed) {
                Assert-Command 'WinGet uninstall'
                if ($bin -and (Test-Path -LiteralPath (Join-Path $bin 'clickless.exe'))) { throw 'WinGet executable remains' }
                foreach ($alias in $aliases) {
                    if (Test-Path -LiteralPath (Join-Path $linkDir "$alias.exe")) { throw "WinGet link remains: $alias" }
                }
                if (@(Get-ChildItem -LiteralPath $packageRoot -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$packageId*" }).Count -ne 0) { throw 'WinGet package directory remains' }
                $removed = $true
            }
        }
    } finally {
        if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force }
        if ($enabled) { & $winget settings --disable LocalManifestFiles }
        @{archive_sha256=$hash; installed=$installed; installed_path_launch_passed=$launchPassed; uninstalled_and_links_removed=$removed; scope='local CI-only WinGet manifest; no published package or submission'} |
            ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'semantic-winget-result.json')
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}

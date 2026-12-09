# Mirrors main's Windows portable archive layout, without publishing.
param(
    [Parameter(Mandatory=$true)][string]$BinaryDirectory,
    [Parameter(Mandatory=$true)][string]$Evidence
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Release archive oracle requires isolated CI' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$root = Join-Path $env:RUNNER_TEMP ('clickless release archive ' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $root 'stage'
$extract = Join-Path $root 'extracted portable'
New-Item -ItemType Directory -Path $stage -Force | Out-Null
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../../..')).Path
$archive = Join-Path $Evidence 'Clickless-windows-x64-semantic-candidate.zip'
$expected = @('clickless.exe','clicklessctl.exe','clickless-settings.exe','README.md','LICENSE-MIT','LICENSE-APACHE')
$files = @()
$version = $null
$sourceSha = $null
$archiveHash = $null
$launchPassed = $false
$extractedRemoved = $false
try {
    $sourceSha = (& git -C $repo rev-parse HEAD | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $sourceSha -cne $env:GITHUB_SHA) { throw 'Release source commit does not match workflow SHA' }
    $metadata = & cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify release workspace version' }
    $packages = @($metadata.packages | Where-Object { $_.name -eq 'clickless' })
    if ($packages.Count -ne 1) { throw 'Ambiguous Clickless package metadata' }
    $version = $packages[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') { throw 'Unexpected candidate version' }
    foreach ($name in $expected) {
        $source = if ($name.EndsWith('.exe')) { Join-Path $BinaryDirectory $name } else { Join-Path $repo $name }
        Copy-Item -LiteralPath $source -Destination $stage
    }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive
    $archiveHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant()
    "$archiveHash  Clickless-windows-x64-semantic-candidate.zip" | Set-Content -Encoding ASCII -LiteralPath "$archive.sha256"
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $names = @($zip.Entries | ForEach-Object { $_.FullName })
        if ($names.Count -ne $expected.Count -or
            @($names | Sort-Object -Unique).Count -ne $expected.Count -or
            @(Compare-Object ($expected | Sort-Object) ($names | Sort-Object) -CaseSensitive).Count -ne 0) {
            throw 'Unexpected portable archive member layout'
        }
    } finally { $zip.Dispose() }
    Expand-Archive -LiteralPath $archive -DestinationPath $extract
    foreach ($name in $expected) {
        $original = Join-Path $stage $name
        $installed = Join-Path $extract $name
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $installed).Hash
        if ($hash -ne (Get-FileHash -Algorithm SHA256 -LiteralPath $original).Hash) {
            throw "Extracted bytes differ: $name"
        }
        if ($name.EndsWith('.exe')) {
            $stream = [IO.File]::OpenRead($installed)
            $reader = New-Object IO.BinaryReader($stream)
            try {
                if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5a4d) { throw "Not a PE: $name" }
                $stream.Position = 60
                $offset = $reader.ReadUInt32()
                if ([long]$offset + 26 -gt $stream.Length) { throw "Invalid PE offset: $name" }
                $stream.Position = $offset
                if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
                    throw "Not AMD64 PE: $name"
                }
                $stream.Position = [long]$offset + 24
                if ($reader.ReadUInt16() -ne 0x20b) { throw "Not PE32+: $name" }
            } finally { $reader.Dispose(); $stream.Dispose() }
        }
        $files += [pscustomobject]@{ name=$name; bytes=(Get-Item -LiteralPath $installed).Length; sha256=$hash }
    }
    $ctl = Join-Path $extract 'clicklessctl.exe'
    $actual = (& $ctl --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or $actual -cne "clickless $version") { throw "Extracted version mismatch: $actual" }
    & $ctl --help
    if ($LASTEXITCODE -ne 0) { throw 'Extracted help failed' }
    # The release build includes the default settings hosts; the earlier
    # no-default build is the separately certified Win32 settings oracle.
    & (Join-Path $PSScriptRoot 'semantic-production-launch.ps1') -BinaryDirectory $extract -Evidence $Evidence -ConfigOnly -UseInstalled
    $launchPassed = $true
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash.ToLowerInvariant() -ne $archiveHash) {
        throw 'Archive changed during acceptance'
    }
    Remove-Item -LiteralPath $extract -Recurse -Force
    $extractedRemoved = -not (Test-Path -LiteralPath $extract)
    if (-not $extractedRemoved) { throw 'Extracted portable files remain' }
} finally {
    @{
        scope='semantic-enabled default-feature release portable ZIP, no publishing, no package-manager or physical input claim'
        archive_sha256=$archiveHash
        source_sha=$sourceSha
        version=$version
        members=$files
        extracted_launch_passed=$launchPassed
        extracted_files_removed=$extractedRemoved
    } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $Evidence 'semantic-release-archive-result.json')
    Remove-Item -LiteralPath $root -Recurse -Force
}

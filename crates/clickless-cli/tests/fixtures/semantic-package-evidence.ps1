# Shared fail-closed evidence contract for local package-manager certification.
function Assert-SemanticPackageEvidence($Report,[string]$ExpectedSha,[string]$ArchiveHash) {
    if ($ExpectedSha -cnotmatch '^[0-9a-f]{40}$' -or $ArchiveHash -notmatch '^[0-9a-fA-F]{64}$') {
        throw 'Invalid expected source or archive identity'
    }
    if ($Report.source_sha -cne $ExpectedSha -or $Report.archive_sha256 -ine $ArchiveHash -or
        $Report.extracted_launch_passed -isnot [bool] -or -not $Report.extracted_launch_passed -or
        $Report.extracted_files_removed -isnot [bool] -or -not $Report.extracted_files_removed) {
        throw 'Archive evidence does not match successful acceptance of this workflow commit'
    }
    if ($Report.version -isnot [string] -or $Report.version -notmatch '^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$') {
        throw 'Invalid candidate version evidence'
    }
    $expected = @('clickless.exe','clicklessctl.exe','clickless-settings.exe','README.md','LICENSE-MIT','LICENSE-APACHE')
    $members = @($Report.members)
    if ($members.Count -ne $expected.Count -or
        @($members.name | Sort-Object -Unique).Count -ne $expected.Count -or
        @(Compare-Object ($expected | Sort-Object) ($members.name | Sort-Object) -CaseSensitive).Count -ne 0) {
        throw 'Incomplete or unexpected archive member evidence'
    }
    foreach ($member in $members) {
        if ($member.sha256 -isnot [string] -or $member.sha256 -notmatch '^[0-9a-fA-F]{64}$' -or
            ($member.bytes -isnot [int] -and $member.bytes -isnot [long]) -or $member.bytes -le 0) {
            throw 'Invalid archive member hash or byte count'
        }
    }
}
function Read-SemanticPackageEvidence([string]$Evidence,[string]$ArchiveHash) {
    $report = Get-Content -LiteralPath (Join-Path $Evidence 'semantic-release-archive-result.json') -Raw | ConvertFrom-Json
    Assert-SemanticPackageEvidence $report $env:GITHUB_SHA $ArchiveHash
    return $report
}

# Inspect every independently attested member before launching any installed file.
# The caller must first validate the archive member list and its source identity.
function Read-SemanticInstalledMembers([string]$Directory, $Members, [scriptblock]$ReadZone) {
    foreach ($member in $Members) {
        $path = Join-Path $Directory $member.name
        $bytes = $null
        $sha = $null
        $zone = @{status='not-inspected'; zone_id=$null}
        $issues = @()
        try {
            $item = Get-Item -LiteralPath $path -ErrorAction Stop
            if ($item -isnot [IO.FileInfo]) {
                $issues += 'not-file'
            } else {
                $bytes = $item.Length
                if ($bytes -ne $member.bytes) { $issues += 'length-mismatch' }
                $sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $path -ErrorAction Stop).Hash.ToLowerInvariant()
                if ($sha -ine $member.sha256) { $issues += 'sha256-mismatch' }
                if ($ReadZone) { $zone = & $ReadZone $path }
            }
        } catch [System.Management.Automation.ItemNotFoundException] {
            $issues += 'missing'
        } catch {
            $issues += 'unreadable'
        }
        [pscustomobject]@{
            member=$member.name; expected_bytes=$member.bytes; installed_bytes=$bytes
            expected_sha256=$member.sha256; installed_sha256=$sha
            matched=($issues.Count -eq 0); issues=$issues; zone=$zone
        }
    }
}

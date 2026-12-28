# Fast independent preflight. No daemon, input injection or cursor movement.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Preflight requires an isolated CI runner' }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$paths = @(Get-ChildItem -LiteralPath $PSScriptRoot -Filter 'semantic-*.ps1' -File)
if ($paths.Count -lt 5) { throw 'Missing semantic fixture scripts' }
foreach ($path in $paths) {
    $tokens = $null
    $errors = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile($path.FullName, [ref]$tokens, [ref]$errors)
    if ($errors.Count -ne 0) {
        throw ("Invalid PowerShell fixture {0}: {1}" -f $path.Name, (($errors | ForEach-Object { $_.Message }) -join '; '))
    }
    # The native oracle also writes a child PowerShell script from a
    # literal here-string; parsing the parent alone cannot validate it.
    $embedded = @($ast.FindAll({
        param($node)
        $node -is [System.Management.Automation.Language.StringConstantExpressionAst] -and
        $node.Value.StartsWith('param([long]$Hwnd, [long]$Root, [string]$Result)')
    }, $true))
    foreach ($node in $embedded) {
        $childTokens = $null
        $childErrors = $null
        [void][System.Management.Automation.Language.Parser]::ParseInput(
            $node.Value, [ref]$childTokens, [ref]$childErrors)
        if ($childErrors.Count -ne 0) { throw 'Embedded independent UIA client does not parse' }
    }
    Write-Host "Parsed $($path.Name)"
}
. (Join-Path $PSScriptRoot 'semantic-discover-evidence.ps1')
Test-SemanticDiscoverEvidence
. (Join-Path $PSScriptRoot 'semantic-dpi-evidence.ps1')
Test-SemanticDpiPlan
. (Join-Path $PSScriptRoot 'semantic-window-evidence.ps1')
# Exercise the exact screenshot receipt hash under the missing-cmdlet
# condition, without needing a screenshot or GUI process.
$knownFile = Join-Path $env:RUNNER_TEMP ('semantic-evidence-' + [Guid]::NewGuid().ToString('N') + ' [].png')
try {
    [IO.File]::WriteAllBytes($knownFile, [byte[]](97, 98, 99))
    $digest = & {
        $PSModuleAutoLoadingPreference = 'None'
        Get-SemanticEvidenceSha256 $knownFile
    }
    if ($digest -cne 'BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD') {
        throw 'Screenshot evidence SHA-256 regression'
    }
    Write-Host 'Screenshot evidence hash works without PowerShell module autoload'
} finally { [IO.File]::Delete($knownFile) }
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
Test-SemanticPaintedBadgeDecoder
Test-SemanticRankedBadgePaint
. (Join-Path $PSScriptRoot 'semantic-scroll-receipt.ps1')
Test-SemanticScrollReceipt
. (Join-Path $PSScriptRoot 'semantic-alias-package.ps1')
Test-AliasPackageManifest
. (Join-Path $PSScriptRoot 'semantic-alias-transport-evidence.ps1')
Test-SemanticAliasOpenEvidence
Test-SemanticAliasBadgeAnchorDecision
. (Join-Path $PSScriptRoot 'semantic-fixture-host.ps1')
# Compile the actual C# P/Invokes and validate the responsive wait with a
# real WinForms timer, without showing a window or sending keyboard input.
$timer = New-Object Windows.Forms.Timer
$timer.Interval = 15
$script:preflightTicks = 0
$timer.Add_Tick({ $script:preflightTicks++ })
try {
    $timer.Start()
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        [Windows.Forms.Application]::DoEvents()
        [SemanticOracle]::WaitForMessages(20)
    } while ($watch.ElapsedMilliseconds -lt 250)
    [Windows.Forms.Application]::DoEvents()
    if ($script:preflightTicks -lt 2) { throw 'Message-aware wait failed to dispatch timer messages' }
    Write-Host "Native message-pump preflight passed: timer_ticks=$script:preflightTicks"
} finally {
    $timer.Stop()
    $timer.Dispose()
}

# Exercise the real independent STA host and cross-thread controller
# methods before building or starting the daemon.
$hostFixture = New-Object SemanticFixtureHost
try {
    $hostFixture.Show()
    $target = $hostFixture.AddButton('Preflight target')
    $target.SetBounds(120, 70, 200, 80)
    if ($target.Handle -eq [IntPtr]::Zero -or $hostFixture.Handle -eq [IntPtr]::Zero) {
        throw 'Independent fixture HWND missing'
    }
    $origin = $hostFixture.PointToScreen([Drawing.Point]::Empty)
    $targetOrigin = $target.PointToScreen([Drawing.Point]::Empty)
    if ($targetOrigin.X -ne ($origin.X + $target.Left) -or
        $targetOrigin.Y -ne ($origin.Y + $target.Top) -or
        $target.Width -ne 200 -or $target.Height -ne 80 -or
        $hostFixture.ClickCount -ne 0) {
        throw 'Independent fixture geometry or click counter mismatch'
    }
    $hostFixture.RemoveButton($target)
    Write-Host 'Independent STA WinForms fixture geometry and lifecycle preflight passed'
} finally {
    $hostFixture.Dispose()
}

# Validate identity oracle without launching Clickless or injecting input.
# A hardlink is the same file; a byte-identical copy is not.
$identityRoot = Join-Path $env:RUNNER_TEMP ('semantic-file-identity-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $identityRoot | Out-Null
try {
    $original = Join-Path $identityRoot 'original long name.txt'
    $alias = Join-Path $identityRoot 'alias.txt'
    $copy = Join-Path $identityRoot 'copy.txt'
    [IO.File]::WriteAllText($original,'identity witness')
    New-Item -ItemType HardLink -Path $alias -Target $original | Out-Null
    Copy-Item -LiteralPath $original -Destination $copy
    if (-not [SemanticOracle]::SameFile($original,$alias)) { throw 'Same-file alias rejected' }
    if ([SemanticOracle]::SameFile($original,$copy)) { throw 'Separate copy accepted as same file' }
    $current = [Diagnostics.Process]::GetCurrentProcess()
    try {
        $image = [SemanticOracle]::ProcessImage($current.Handle)
        if (-not [SemanticOracle]::SameFile($current.MainModule.FileName,$image)) { throw 'Process image identity disagrees' }
    } finally { $current.Dispose() }
    Write-Host 'Native process/file identity preflight passed'
} finally {
    Remove-Item -LiteralPath $identityRoot -Recurse -Force
}

# Check the same evidence validator used by both real package managers.
# This is a synthetic report contract test, not a package install.
. (Join-Path $PSScriptRoot 'semantic-package-evidence.ps1')
$testSha = 'a' * 40
$testHash = 'b' * 64
function New-TestPackageReport {
    $members = @('clickless.exe','clicklessctl.exe','clickless-settings.exe','README.md','LICENSE-MIT','LICENSE-APACHE') | ForEach-Object {
        [pscustomobject]@{name=$_; bytes=42; sha256=('c' * 64)}
    }
    [pscustomobject]@{
        source_sha=$testSha; archive_sha256=$testHash; version='0.1.3'
        extracted_launch_passed=$true; extracted_files_removed=$true; members=@($members)
    }
}
function Assert-RejectsReport($report,[string]$name) {
    $rejected = $false
    try { Assert-SemanticPackageEvidence $report $testSha $testHash } catch { $rejected = $true }
    if (-not $rejected) { throw "Invalid package report accepted: $name" }
}
Assert-SemanticPackageEvidence (New-TestPackageReport) $testSha $testHash
$report = New-TestPackageReport
$report.source_sha = 'd' * 40
Assert-RejectsReport $report 'stale commit'
$report = New-TestPackageReport
$report.archive_sha256 = 'd' * 64
Assert-RejectsReport $report 'wrong archive hash'
$report = New-TestPackageReport
$report.extracted_launch_passed = $false
Assert-RejectsReport $report 'failed launch'
$report = New-TestPackageReport
$report.extracted_files_removed = 'false'
Assert-RejectsReport $report 'string masquerading as Boolean'
$report = New-TestPackageReport
$report.members = @($report.members | Select-Object -First 5)
Assert-RejectsReport $report 'missing member'
$report = New-TestPackageReport
$report.members[5].name = $report.members[0].name
Assert-RejectsReport $report 'duplicate member'
$report = New-TestPackageReport
$report.members[0].name = '../clickless.exe'
Assert-RejectsReport $report 'unsafe member name'
$report = New-TestPackageReport
$report.members[0].sha256 = 'bad'
Assert-RejectsReport $report 'malformed member hash'
$report = New-TestPackageReport
$report.members[0].bytes = 0
Assert-RejectsReport $report 'empty file'
$report = New-TestPackageReport
$report.members[0].bytes = '42'
Assert-RejectsReport $report 'string byte count'
$report = New-TestPackageReport
$report.version = 'unknown'
Assert-RejectsReport $report 'invalid version'
Write-Host 'Package evidence validator preflight passed: 1 valid and 11 invalid reports'


# Real file reads, synthetic bytes. Require the report to keep all failures
# instead of quitting at the first one, including an unmodified control.
$installFixture = Join-Path $env:RUNNER_TEMP ('semantic-installed-members-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $installFixture | Out-Null
try {
    $members = (New-TestPackageReport).members
    foreach ($member in $members) {
        $file = Join-Path $installFixture $member.name
        [IO.File]::WriteAllBytes($file,[byte[]]@(42,43,44))
        $member.bytes = 3
        $member.sha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash
    }
    $control = @(Read-SemanticInstalledMembers $installFixture $members)
    if ($control.Count -ne 6 -or @($control | Where-Object { -not $_.matched }).Count -ne 0) {
        throw 'Exact installed member control rejected'
    }
    Remove-Item -LiteralPath (Join-Path $installFixture 'clickless.exe')
    [IO.File]::WriteAllBytes((Join-Path $installFixture 'clicklessctl.exe'),[byte[]]@(1))
    [IO.File]::WriteAllBytes((Join-Path $installFixture 'clickless-settings.exe'),[byte[]]@(1,2,3))
    $records = @(Read-SemanticInstalledMembers $installFixture $members)
    if ($records.Count -ne 6 -or @($records | Where-Object { -not $_.matched }).Count -ne 3 -or
        ($records[0].issues -join ',') -cne 'missing' -or
        ($records[1].issues -join ',') -cne 'length-mismatch,sha256-mismatch' -or
        ($records[2].issues -join ',') -cne 'sha256-mismatch') {
        throw 'Simultaneous installed member failures not reported independently'
    }
    Write-Host 'Installed evidence preflight passed: six exact members, then all three independent failures'
} finally {
    Remove-Item -LiteralPath $installFixture -Recurse -Force
}

# Synthetic contract checks only, not a substitute for UIA or TOML validation.
. (Join-Path $PSScriptRoot 'semantic-settings-evidence.ps1')
if (-not (Test-SemanticSerializedMode 'semantic_hotkey = "off"' 'Off')) { throw 'Explicit off not recognized' }
if (-not (Test-SemanticSerializedMode 'enabled = true' 'Off')) { throw 'Canonical omitted off not recognized' }
if (-not (Test-SemanticSerializedMode 'semantic_hotkey = "F8"' 'F8')) { throw 'F8 not recognized' }
if (-not (Test-SemanticSerializedMode 'semantic_hotkey = "F9"' 'F9')) { throw 'F9 not recognized' }
foreach ($invalid in @('semantic_hotkey = "bogus"','semantic_hotkey =','semantic_hotkey = "F9"','semantic_hotkey = "off" extra',"semantic_hotkey = `"off`"`nsemantic_hotkey = `"F8`"")) {
    if (Test-SemanticSerializedMode $invalid 'Off') { throw 'Invalid or active assignment accepted as Off' }
}
$validReport = [pscustomobject]@{host='WinUI';settings_pid=42;previous='Off';next='F8';readback=$true;save_invoked=$true}
Assert-SemanticSettingsEvidence $validReport 'WinUI' 42 'Off' 'F8'
$rejected = $false
try { Assert-SemanticSettingsEvidence $validReport 'WinUI' 43 'Off' 'F8' } catch { $rejected = $true }
if (-not $rejected) { throw 'Wrong UIA report PID accepted' }
$validReport.save_invoked = $false
$rejected = $false
try { Assert-SemanticSettingsEvidence $validReport 'WinUI' 42 'Off' 'F8' } catch { $rejected = $true }
if (-not $rejected) { throw 'Missing UIA save accepted' }
Write-Host 'Settings evidence contract preflight passed'

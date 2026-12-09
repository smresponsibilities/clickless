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
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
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

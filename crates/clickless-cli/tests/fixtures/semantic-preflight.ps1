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

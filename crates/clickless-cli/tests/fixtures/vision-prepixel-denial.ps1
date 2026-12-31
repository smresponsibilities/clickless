# Optional, non-capturing Windows experiment. Never invoke against user windows.
[CmdletBinding(DefaultParameterSetName='SelfTest')]
param(
    [Parameter(ParameterSetName='SelfTest')][switch]$SelfTest,
    [Parameter(ParameterSetName='Native', Mandatory)][switch]$NativeFixture
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-VisionPrepixelRefusal(
    [bool]$ExplicitOneShot,
    [bool]$InteractiveAndOwnerCurrent,
    [string]$ScopeKind,
    [string]$Privacy,
    [bool]$AffinityKnown,
    [uint32]$Affinity,
    [bool]$LocalRecognizerKnown
) {
    if (-not $ExplicitOneShot) { return 'NO_FRESH_OPT_IN' }
    if (-not $InteractiveAndOwnerCurrent -or $ScopeKind -cne 'ExactOwnedFixtureWindow') {
        return 'OWNER_OR_TARGET_UNVERIFIED'
    }
    if ($Privacy -cne 'KnownSynthetic' ) { return 'SENSITIVITY_NOT_CLEARED' }
    if (-not $AffinityKnown) { return 'AFFINITY_UNKNOWN' }
    if ($Affinity -ne 0) { return 'AFFINITY_NOT_CLEAR' }
    if (-not $LocalRecognizerKnown) { return 'LOCAL_RECOGNIZER_UNAVAILABLE' }
    # WDA_NONE is an absence of a flag, NOT evidence that protected content is
    # absent or that the OS picker selected this window rather than a display.
    # No approved native image producer exists in this experiment.
    return 'NO_VERIFIED_PIXEL_SOURCE'
}

if ($SelfTest) {
    $cases = @(
        @(0,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,0,1,'NO_FRESH_OPT_IN'),
        @(1,0,'ExactOwnedFixtureWindow','KnownSynthetic',1,0,1,'OWNER_OR_TARGET_UNVERIFIED'),
        @(1,1,'PickerDisplay','KnownSynthetic',1,0,1,'OWNER_OR_TARGET_UNVERIFIED'),
        @(1,1,'PickerUnknown','KnownSynthetic',1,0,1,'OWNER_OR_TARGET_UNVERIFIED'),
        @(1,1,'TitleAndSizeOnly','KnownSynthetic',1,0,1,'OWNER_OR_TARGET_UNVERIFIED'),
        @(1,1,'ExactOwnedFixtureWindow','Protected',1,0,1,'SENSITIVITY_NOT_CLEARED'),
        @(1,1,'ExactOwnedFixtureWindow','Excluded',1,0,1,'SENSITIVITY_NOT_CLEARED'),
        @(1,1,'ExactOwnedFixtureWindow','Unknown',1,0,1,'SENSITIVITY_NOT_CLEARED'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',0,0,1,'AFFINITY_UNKNOWN'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,1,1,'AFFINITY_NOT_CLEAR'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,17,1,'AFFINITY_NOT_CLEAR'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,4294967295,1,'AFFINITY_NOT_CLEAR'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,0,0,'LOCAL_RECOGNIZER_UNAVAILABLE'),
        @(1,1,'ExactOwnedFixtureWindow','KnownSynthetic',1,0,1,'NO_VERIFIED_PIXEL_SOURCE')
    )
    foreach ($c in $cases) {
        $status = Get-VisionPrepixelRefusal ([bool]$c[0]) ([bool]$c[1]) $c[2] $c[3] ([bool]$c[4]) ([uint32]$c[5]) ([bool]$c[6])
        if ($status -cne $c[7]) { throw "Wrong pre-pixel refusal: $status vs $($c[7])" }
    }
    Write-Output "Vision pre-pixel rejection: $($cases.Count) contract cases passed; no native calls, no pixels."
    return
}

if (-not $NativeFixture -or $env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_OS -cne 'Windows' -or
    -not [Environment]::UserInteractive) {
    throw 'Native affinity experiment needs the explicit switch and an isolated interactive Windows Actions runner'
}

Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class VisionAffinityFixture {
    [DllImport("user32.dll", ExactSpelling=true, SetLastError=true)]
    internal static extern bool GetWindowDisplayAffinity(IntPtr hwnd, out uint affinity);
    [DllImport("user32.dll", ExactSpelling=true, SetLastError=true)]
    internal static extern bool SetWindowDisplayAffinity(IntPtr hwnd, uint affinity);
    public static bool Read(IntPtr hwnd, out uint affinity) {
        return GetWindowDisplayAffinity(hwnd, out affinity);
    }
    public static bool MarkOwn(IntPtr hwnd, uint affinity) {
        return SetWindowDisplayAffinity(hwnd, affinity);
    }
}
'@

$form = New-Object Windows.Forms.Form
try {
    $form.Text = 'Clickless synthetic affinity probe'
    $form.Width = 280; $form.Height = 140
    $form.ShowInTaskbar = $false
    $form.Opacity = 0.95 # layered synthetic window; API can still refuse
    $form.Show()
    [Windows.Forms.Application]::DoEvents()
    $hwnd = $form.Handle
    if ($hwnd -eq [IntPtr]::Zero) { throw 'No owned fixture HWND' }
    if (-not [VisionAffinityFixture]::MarkOwn($hwnd, [uint32]17)) {
        throw 'Native protected-affinity marker unavailable; no test pass and no capture'
    }
    $mark = [uint32]0
    if (-not [VisionAffinityFixture]::Read($hwnd, [ref]$mark) -or $mark -ne 17) {
        throw 'Could not independently confirm the protected marker; no capture'
    }
    $protected = Get-VisionPrepixelRefusal $true $true 'ExactOwnedFixtureWindow' 'KnownSynthetic' $true $mark $true
    if ($protected -cne 'AFFINITY_NOT_CLEAR') { throw 'Marked protected fixture not refused' }
    if (-not [VisionAffinityFixture]::MarkOwn($hwnd, [uint32]0)) { throw 'Could not reset the fixture marker' }
    $clear = [uint32]1
    if (-not [VisionAffinityFixture]::Read($hwnd, [ref]$clear) -or $clear -ne 0) {
        throw 'Could not independently confirm the clear fixture marker'
    }
    $unproved = Get-VisionPrepixelRefusal $true $true 'ExactOwnedFixtureWindow' 'KnownSynthetic' $true $clear $true
    if ($unproved -cne 'NO_VERIFIED_PIXEL_SOURCE') { throw 'WDA_NONE was wrongly treated as capture authorization' }
    [ordered]@{
        scope = 'synthetic locally-owned window; no capture or OCR'
        protected_affinity = $mark
        protected_refusal = $protected
        clear_affinity = $clear
        clear_refusal = $unproved
    } | ConvertTo-Json -Compress
} finally {
    $form.Dispose()
}

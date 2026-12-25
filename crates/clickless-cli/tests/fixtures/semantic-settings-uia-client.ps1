# Child process: the caller imposes a wall-clock timeout on UIA RPC.
param(
    [Parameter(Mandatory=$true)][int]$SettingsPid,
    [Parameter(Mandatory=$true)][ValidateSet('WinUI','GPUI')][string]$HostName,
    [Parameter(Mandatory=$true)][ValidateSet('Off','F8','F9')][string]$Previous,
    [Parameter(Mandatory=$true)][ValidateSet('Off','F8','F9')][string]$Next,
    [Parameter(Mandatory=$true)][string]$Result
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Settings UIA oracle requires isolated CI' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$scope = [Windows.Automation.TreeScope]::Descendants
function Find-Named($root,[string]$name,$type) {
    $nameCondition = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,$name)
    $typeCondition = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty,$type)
    $condition = New-Object Windows.Automation.AndCondition($nameCondition,$typeCondition)
    $item = $root.FindFirst($scope,$condition)
    if ($item -and $item.Current.ProcessId -ne $SettingsPid) { throw 'UIA element process mismatch' }
    return $item
}
function Wait-For([string]$description,[scriptblock]$lookup) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        $value = & $lookup
        if ($value) { return $value }
        Start-Sleep -Milliseconds 100
    } while ($timer.ElapsedMilliseconds -lt 8000)
    throw "Missing UIA element: $description"
}
# UIAutomationClient on .NET Framework does not expose LegacyIAccessiblePattern.
# GPUI's custom accessibility buttons may expose neither Invoke nor SelectionItem.
# In that case use a real pointer click at the independently verified UIA target.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SemanticUiaPointer {
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT point);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extraInfo);
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
}
'@
function Invoke-AccessibleAction($element,[string]$description) {
    if (-not $element -or -not $element.Current.IsEnabled -or $element.Current.IsOffscreen) {
        throw "$description is not an enabled visible UIA target"
    }
    if ($element.Current.ProcessId -ne $SettingsPid) { throw "$description process mismatch" }
    $pattern = $null
    if ($element.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
        return
    }
    $pattern = $null
    if ($element.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
        $pattern.Select()
        return
    }
    # Custom GPUI controls need genuine interaction, not a synthetic config edit.
    $rect = $element.Current.BoundingRectangle
    if ($rect.IsEmpty -or $rect.Width -le 0 -or $rect.Height -le 0) {
        throw "$description has no usable UIA bounds"
    }
    $x = [int][Math]::Floor($rect.Left + $rect.Width / 2)
    $y = [int][Math]::Floor($rect.Top + $rect.Height / 2)
    # UIA bounds alone do not prove the target is unobscured. Foreground the
    # already-verified settings process, then require a same-process hit.
    $settingsWindow = [Diagnostics.Process]::GetProcessById($SettingsPid).MainWindowHandle
    if ($settingsWindow -eq [IntPtr]::Zero -or -not [SemanticUiaPointer]::SetForegroundWindow($settingsWindow)) {
        throw "$description settings window could not be foregrounded"
    }
    Start-Sleep -Milliseconds 100
    $hit = [Windows.Automation.AutomationElement]::FromPoint([System.Windows.Point]::new($x,$y))
    if (-not $hit -or $hit.Current.ProcessId -ne $SettingsPid) {
        throw "$description point does not hit the settings process"
    }
    $prior = [SemanticUiaPointer+POINT]::new()
    if (-not [SemanticUiaPointer]::GetCursorPos([ref]$prior)) { throw 'Cannot capture pointer before UIA interaction' }
    try {
        if (-not [SemanticUiaPointer]::SetCursorPos($x,$y)) { throw "Cannot position pointer over $description" }
        [SemanticUiaPointer]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero)
        [SemanticUiaPointer]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
    } finally {
        [void][SemanticUiaPointer]::SetCursorPos($prior.X,$prior.Y)
    }
}
$process = [Diagnostics.Process]::GetProcessById($SettingsPid)
$root = Wait-For 'owned settings root' {
    $process.Refresh()
    if ($process.HasExited) { throw 'Settings process exited' }
    if ($process.MainWindowHandle -eq [IntPtr]::Zero) { return $null }
    $element = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
    if ($element -and $element.Current.ProcessId -eq $SettingsPid) { return $element }
    return $null
}
$expectedTitle = if ($HostName -eq 'WinUI') { 'Clickless Settings' } else { 'Clickless' }
if ($root.Current.Name -ne $expectedTitle) { throw "Unexpected settings host root title: $($root.Current.Name)" }
if ($HostName -eq 'WinUI') {
    $apply = Wait-For 'standalone Apply' { Find-Named $root 'Apply' ([Windows.Automation.ControlType]::Button) }
    if ($apply.Current.IsEnabled) { throw 'Standalone host exposed enabled Apply' }
} else {
    # GPUI does not render an Apply control. If one is exposed, it must be disabled.
    $apply = Find-Named $root 'Apply' ([Windows.Automation.ControlType]::Button)
    if ($apply -and $apply.Current.IsEnabled) { throw 'Standalone host exposed enabled Apply' }
}
if ($HostName -eq 'WinUI') {
    $combo = Wait-For 'semantic navigation combo' { Find-Named $root 'Semantic navigation' ([Windows.Automation.ControlType]::ComboBox) }
    if (-not $combo.Current.IsEnabled) { throw 'Standalone combo disabled' }
    $selection = $combo.GetCurrentPattern([Windows.Automation.SelectionPattern]::Pattern)
    $selected = @($selection.Current.GetSelection())
    if ($selected.Count -ne 1 -or $selected[0].Current.Name -ne $Previous) { throw "WinUI readback mismatch for $Previous" }
    if ($Next -ne $Previous) {
        $expand = $combo.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
        $expand.Expand()
        $option = Wait-For "WinUI $Next" { Find-Named $combo $Next ([Windows.Automation.ControlType]::ListItem) }
        $choose = $option.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern)
        $choose.Select()
        $expand.Collapse()
        $selectedAfter = Wait-For "WinUI selection committed to $Next" {
            $current = @($selection.Current.GetSelection())
            if ($current.Count -eq 1 -and $current[0].Current.Name -ceq $Next) { return $current[0] }
            return $null
        }
    }
} else {
    $selectedName = "Semantic navigation: $Previous (selected)"
    $selected = Wait-For 'GPUI selected semantic choice' { Find-Named $root $selectedName ([Windows.Automation.ControlType]::Button) }
    if (-not $selected.Current.IsEnabled) { throw 'Standalone GPUI choice disabled' }
    if ($Next -ne $Previous) {
        $option = Wait-For "GPUI $Next" { Find-Named $root "Semantic navigation: $Next" ([Windows.Automation.ControlType]::Button) }
        Invoke-AccessibleAction $option "GPUI $Next"
    }
}
if ($Next -ne $Previous) {
    $save = Wait-For 'enabled Save' {
        $button = Find-Named $root 'Save' ([Windows.Automation.ControlType]::Button)
        if ($button -and $button.Current.IsEnabled) { return $button }
        return $null
    }
    Invoke-AccessibleAction $save 'Save'
}
@{ host=$HostName; previous=$Previous; next=$Next; settings_pid=$SettingsPid; readback=$true; save_invoked=($Next -ne $Previous) } |
    ConvertTo-Json | Set-Content -LiteralPath $Result

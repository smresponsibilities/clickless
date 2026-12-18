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
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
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
        # GPUI exposes a Button but not necessarily InvokePattern. Require a
        # supported accessibility action rather than synthesizing mouse input.
        $pattern = $null
        if ($option.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
            $pattern.Invoke()
        } elseif ($option.TryGetCurrentPattern([Windows.Automation.LegacyIAccessiblePattern]::Pattern, [ref]$pattern)) {
            $pattern.DoDefaultAction()
        } else {
            throw "GPUI $Next has no supported accessible activation pattern"
        }
    }
}
if ($Next -ne $Previous) {
    $save = Wait-For 'enabled Save' {
        $button = Find-Named $root 'Save' ([Windows.Automation.ControlType]::Button)
        if ($button -and $button.Current.IsEnabled) { return $button }
        return $null
    }
    $save.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
@{ host=$HostName; previous=$Previous; next=$Next; settings_pid=$SettingsPid; readback=$true; save_invoked=($Next -ne $Previous) } |
    ConvertTo-Json | Set-Content -LiteralPath $Result

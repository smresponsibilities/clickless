# Validate the UIA child's result against its exact requested interaction.
function Assert-SemanticSettingsEvidence($Report,[string]$HostName,[int]$SettingsPid,[string]$Previous,[string]$Next) {
    if ($Report.host -cne $HostName -or $Report.settings_pid -ne $SettingsPid -or
        $Report.previous -cne $Previous -or $Report.next -cne $Next -or
        $Report.readback -isnot [bool] -or -not $Report.readback -or
        $Report.save_invoked -isnot [bool] -or $Report.save_invoked -ne ($Next -cne $Previous)) {
        throw 'UIA evidence does not match the requested settings trial'
    }
}
# Match only the application's canonical serialized setting. This is NOT a
# TOML parser: successful acceptance also requires clicklessctl --check-config.
function Test-SemanticSerializedMode([string]$Raw,[string]$Mode) {
    $assignments = [regex]::Matches($Raw,'(?m)^[ \t]*semantic_hotkey[ \t]*=[^\r\n]*')
    if ($Mode -ceq 'Off' -and $assignments.Count -eq 0) { return $true }
    if ($assignments.Count -ne 1) { return $false }
    $token = if ($Mode -ceq 'Off') { 'off' } else { $Mode }
    return $assignments[0].Value -cmatch ('^[ \t]*semantic_hotkey[ \t]*=[ \t]*"' + [regex]::Escape($token) + '"[ \t]*$')
}

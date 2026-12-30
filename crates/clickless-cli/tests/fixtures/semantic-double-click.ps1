# Exact-checkout WinForms lane. Judge WM_LBUTTONDBLCLK, not two Click events.
function Invoke-SemanticDoubleClickFixture {
    $systemMs = [SemanticOracle]::GetDoubleClickTime()
    if ($systemMs -eq 0 -or $systemMs -gt 5000) { throw 'Invalid Windows double-click interval' }
    $proof = [ordered]@{
        source_sha = $ExpectedSha; fixture_sha256 = $executableHash
        system_double_click_ms = $systemMs; stage = 'initial'
        no_output_until_confirmation = $false; exact_native_double = $false
        geometry_changed_after_first = $false; stale_second_refused = $false
        no_decoy_input = $false; all_buttons_released = $false
    }
    function Double-LogCount([string]$marker) {
        @(Select-String -LiteralPath $readyLog -SimpleMatch $marker).Count
    }
    function Double-Key([byte]$vk) {
        Assert-Foreground
        [SemanticOracle]::Key($form.Handle, $vk, $nonce)
    }
    function Double-Buttons {
        @($button.NativeLeftDowns, $button.NativeDoubleDowns, $button.NativeLeftUps)
    }
    function Arm-Double([string]$stage) {
        $previous = (Double-Buttons) -join ','
        $proof.stage = $stage
        Double-Key 0x77
        Until 'real double-click hint painted' 2000 { Has-Label }
        for ($i = 0; $i -lt 2 -and (Get-FocusedButton) -ne 'target'; $i++) {
            $paint = Double-LogCount 'semantic fixture: labels presented'
            Double-Key 0x09
            Until 'fresh keyboard focus paint' 1000 { (Double-LogCount 'semantic fixture: labels presented') -gt $paint }
        }
        if ((Get-FocusedButton) -ne 'target') { throw 'Double click requires the intended painted focus' }
        $marker = 'semantic fixture: double mode repainted same focus'
        $arm = Double-LogCount $marker
        [SemanticOracle]::RepeatKey($form.Handle, 0x71, $nonce)
        Until 'double click armed once without output' 1000 {
            (Double-LogCount $marker) -eq ($arm + 1) -and (Get-FocusedButton) -eq 'target'
        }
        if (((Double-Buttons) -join ',') -cne $previous) {
            throw 'Focus and arm produced native mouse output'
        }
        Assert-Cursor $start.X $start.Y
    }
    try {
        Arm-Double 'normal arm'
        Save-Fixture 'double-click-armed.png'
        $proof.no_output_until_confirmation = $true
        $priorWorker = Double-LogCount 'semantic fixture: worker prepared'
        $proof.stage = 'normal confirmation'
        [SemanticOracle]::RepeatKey($form.Handle, 0x0d, $nonce)
        Until 'native down/up/double/up with no residual hints' 1600 {
            ((Double-Buttons) -join ',') -ceq '1,1,2' -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Assert-Cursor $expectedX $expectedY
        $proof.exact_native_double = $true
        $proof.normal_messages = (Double-Buttons)

        # Separate the two gestures by the actual Windows interval.
        Pump ($systemMs + 50)
        Until 'fresh authenticated worker for stale-target case' 3000 {
            (Double-LogCount 'semantic fixture: worker prepared') -gt $priorWorker
        }
        if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot reset isolated cursor' }
        Arm-Double 'stale second arm'
        $button.MoveAfterNextLeftUp(210)
        $proof.stage = 'stale second confirmation'
        $started = Double-LogCount 'semantic fixture: first double-click tap delivered'
        $finished = Double-LogCount 'semantic fixture: second double-click tap delivered'
        Double-Key 0x0d
        Until 'first native tap moves its target' 1600 {
            $button.MovedAfterLeftUp -and (Double-LogCount 'semantic fixture: first double-click tap delivered') -eq ($started + 1)
        }
        $proof.geometry_changed_after_first = $true
        Until 'stale second tap visibly refused' 2000 {
            (Double-LogCount 'semantic fixture: non-interactive status presented (SecondClickStopped)') -eq 1
        }
        Pump ($systemMs + 50)
        Assert-Foreground
        if (((Double-Buttons) -join ',') -cne '2,1,3' -or
            (Double-LogCount 'semantic fixture: second double-click tap delivered') -ne $finished) {
            throw 'Moved target received additional native output or an unexpected follow-up'
        }
        $proof.stale_second_refused = $true
        $proof.final_messages = (Double-Buttons)
        if ($other.MouseDownCount -ne 0 -or $other.MouseUpCount -ne 0 -or
            $other.ClickCount -ne 0 -or $other.RightDownCount -ne 0 -or $other.MiddleDownCount -ne 0 -or
            $button.RightDownCount -ne 0 -or $button.MiddleDownCount -ne 0) {
            throw 'Double-click hit a decoy or sent another button'
        }
        $proof.no_decoy_input = $true
        if ([SemanticOracle]::AnyMouseButtonHeld()) { throw 'Native mouse button remained held' }
        $proof.all_buttons_released = $true
        $proof.stage = 'done'
    } finally {
        $proof | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence 'double-click-result.json')
    }
}

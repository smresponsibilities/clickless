# Observe native MK_CONTROL or MK_SHIFT from a real Win32 mouse message. The keyboard driver here is
# the test-only nonce-tagged keybd_event injector, not a physical keyboard.
function Invoke-SemanticControlClickFixture {
    param([switch]$Shift, [switch]$Alt)
    $modifier = if ($Shift) { 'Shift' } else { 'Ctrl' }
    function Driver-Part([bool]$Down) {
        if ($Shift) { [SemanticOracle]::ShiftPart($form.Handle, $nonce, $Down) }
        elseif ($Alt) { [SemanticOracle]::AltPart($form.Handle, $nonce, $Down) }
        else { [SemanticOracle]::ControlPart($form.Handle, $nonce, $Down) }
    }
    function Driver-Held {
        if ($Shift) { return [SemanticOracle]::LeftShiftHeld() }
        if ($Alt) { return [SemanticOracle]::LeftAltHeld() }
        return [SemanticOracle]::LeftControlHeld()
    }
    $proof = [ordered]@{
        source_sha = $ExpectedSha; fixture_sha256 = $executableHash; stage = 'initial'
        keyboard_source = 'nonce-tagged keybd_event in the isolated fixture executable (not a physical keyboard)'
        armed_without_output = $false; driver_ctrl_still_held = $false
        control_down_and_up = $false; released_before_reply_refused = $false
        release_before_enter_disarmed = $false; stale_enter_not_forwarded = $false
        no_legacy_free_tap = $false; foreground_lease_rejected = $false
        no_plain_or_decoy_click = $false; no_stuck_inputs = $false
    }
    function Control-LogCount([string]$marker) {
        @(Select-String -LiteralPath $readyLog -SimpleMatch $marker).Count
    }
    function Control-Counts {
        $edges = if ($Shift) { @($button.NativeShiftDowns, $button.NativeShiftUps) }
            elseif ($Alt) { @($button.NativeAltDowns, $button.NativeAltUps) }
            else { @($button.NativeControlDowns, $button.NativeControlUps) }
        @($button.NativeLeftDowns, $button.NativeDoubleDowns, $button.NativeLeftUps) + $edges
    }
    function Arm-ControlClick {
        Assert-Foreground
        $expected = (Control-Counts) -join ','
        [SemanticOracle]::Key($form.Handle, 0x77, $nonce)
        Until 'control target hints painted' 2000 { Has-Label }
        for ($i = 0; $i -lt 2 -and (Get-FocusedButton) -ne 'target'; $i++) {
            $paint = Control-LogCount 'semantic fixture: labels presented'
            [SemanticOracle]::Key($form.Handle, 0x09, $nonce)
            Until 'control target focus painted' 1000 { (Control-LogCount 'semantic fixture: labels presented') -gt $paint }
        }
        if ((Get-FocusedButton) -ne 'target') { throw 'Exact control target is not painted' }
        $marker = 'semantic fixture: primary mode repainted same focus'
        $arm = Control-LogCount $marker
        [SemanticOracle]::Key($form.Handle, 0x70, $nonce)
        Until 'control with primary mode visibly armed' 1000 {
            (Control-LogCount $marker) -eq ($arm + 1) -and (Get-FocusedButton) -eq 'target'
        }
        if ($Shift) {
            $marker = 'semantic fixture: Shift-click mode changed'
            $count = Control-LogCount $marker
            [SemanticOracle]::Key($form.Handle, 0x20, $nonce)
            Until 'Space explicitly arms Shift without moving native focus or output' 1500 {
                (Control-LogCount $marker) -eq ($count + 1) -and (Get-FocusedButton) -eq 'target'
            }
        }
        if (((Control-Counts) -join ',') -cne $expected) { throw 'Primary mode emitted unconfirmed input' }
        Assert-Cursor $start.X $start.Y
    }
    try {
        $proof.stage = 'normal activation'
        Arm-ControlClick
        $proof.armed_without_output = $true
        $priorWorker = Control-LogCount 'semantic fixture: worker prepared'
        $keyDown = $form.ShiftKeyDownCount
        $keyUp = $form.ShiftKeyUpCount
        (Driver-Part $true)
        try {
            Until 'left Ctrl reaches normal Windows input state' 1000 { (Driver-Held) }
            [SemanticOracle]::RepeatKey($form.Handle, 0x0d, $nonce)
            Until 'one actual modified button pair' 1500 {
                ((Control-Counts) -join ',') -ceq '1,0,1,1,1' -and
                    -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
            }
            Assert-Cursor $expectedX $expectedY
            if (-not (Driver-Held)) { throw 'Clickless released the driver-owned modifier' }
            if ($Shift -and ($form.ShiftKeyDownCount -ne ($keyDown + 1) -or $form.ShiftKeyUpCount -ne $keyUp)) {
                throw 'Target did not receive exactly the driver-owned Shift down'
            }
            $proof.driver_ctrl_still_held = $true
            $proof.control_down_and_up = $true
            $proof.normal_messages = (Control-Counts)
        } finally {
            (Driver-Part $false)
        }

        Until 'worker ready after the driver Ctrl release' 3000 {
            (Control-LogCount 'semantic fixture: worker prepared') -gt $priorWorker -and
                -not (Driver-Held)
        }
        if ($Alt) {
            if ($button.ClickCount -ne 1) { throw 'Alt-click did not activate the target exactly once' }
            [SemanticOracle]::Key($form.Handle, 0x58, $nonce)
            Until 'post-Alt x reaches the focused textbox, not the menu' 1000 {
                $altField.Focused -and $altField.Text -ceq 'x'
            }
            $proof.post_alt_key_reached_textbox = $true
        }
        if ($Shift) {
            Until 'target receives only the driver Shift key-up' 1000 {
                $form.ShiftKeyDownCount -eq ($keyDown + 1) -and $form.ShiftKeyUpCount -eq ($keyUp + 1)
            }
            $proof.native_shift_key_edges = @(($form.ShiftKeyDownCount - $keyDown), ($form.ShiftKeyUpCount - $keyUp))
            if ([SemanticOracle]::VisibleOverlay('Clickless grid overlay', [uint32]$daemon.Id)) {
                throw 'Shift release leaked the legacy shift tap'
            }
        }
        if (-not [SemanticOracle]::SetCursorPos($start.X, $start.Y)) { throw 'Cannot reset fixture cursor' }
        [SemanticOracle]::Key($form.Handle, 0x27, $nonce)
        Pump 125
        Assert-Cursor $start.X $start.Y # A leaked legacy Ctrl tap would toggle free-move.
        $proof.no_legacy_free_tap = $true

        $proof.stage = 'release before Enter'
        Arm-ControlClick
        $worker = Control-LogCount 'semantic fixture: worker prepared'
        $dialog = $form.DialogEnterCount
        $disarmMarker = "semantic fixture: released $modifier before confirmation; primary disarmed"
        $disarm = Control-LogCount $disarmMarker
        (Driver-Part $true)
        try {
            Until 'driver Ctrl held before any Enter' 1000 { (Driver-Held) }
        } finally {
            (Driver-Part $false)
        }
        Until 'release is painted as disarmed without losing scoped key ownership' 1500 {
            -not (Driver-Held) -and
                (Control-LogCount $disarmMarker) -eq ($disarm + 1) -and
                (Get-FocusedButton) -eq 'target'
        }
        $proof.release_before_enter_disarmed = $true
        [SemanticOracle]::RepeatKey($form.Handle, 0x0d, $nonce)
        Until 'stale Enter closed the disarmed board' 1500 {
            -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Assert-Cursor $start.X $start.Y
        if (((Control-Counts) -join ',') -cne '1,0,1,1,1' -or $form.DialogEnterCount -ne $dialog) {
            throw 'Released Control gesture fell back to a plain click or app Enter'
        }
        $proof.stale_enter_not_forwarded = $true
        Until 'worker ready after refusing the stale Enter' 3000 {
            (Control-LogCount 'semantic fixture: worker prepared') -gt $worker
        }

        [IO.File]::WriteAllText($faultFile, 'hold-verification')
        $proof.stage = 'release with verification pending'
        Arm-ControlClick
        $worker = Control-LogCount 'semantic fixture: worker prepared'
        $pending = Control-LogCount 'semantic fault: verification dispatched; reply held'
        (Driver-Part $true)
        try {
            Until 'left Ctrl held for pending transaction' 1000 { (Driver-Held) }
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'candidate request genuinely dispatched' 400 {
                (Control-LogCount 'semantic fault: verification dispatched; reply held') -eq ($pending + 1)
            }
        } finally {
            (Driver-Part $false)
        }
        Until 'focus board closed after the driver Ctrl release' 1000 {
            -not (Driver-Held) -and
                -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
        }
        Pump 550 # Let the original 500-ms verification deadline pass; no delayed ordinary fallback.
        Assert-Cursor $start.X $start.Y
        if (((Control-Counts) -join ',') -cne '1,0,1,1,1') { throw 'Modifier release sent a stale or plain click' }
        $proof.released_before_reply_refused = $true
        Until 'worker ready for the independent foreground-loss case' 3000 {
            (Control-LogCount 'semantic fixture: worker prepared') -gt $worker
        }

        $proof.stage = 'foreground changes while verification is pending'
        [IO.File]::WriteAllText($faultFile, 'hold-verification')
        Arm-ControlClick
        $pending = Control-LogCount 'semantic fault: verification dispatched; reply held'
        (Driver-Part $true)
        try {
            Until 'left Ctrl held for foreground-loss transaction' 1000 { (Driver-Held) }
            [SemanticOracle]::Key($form.Handle, 0x0d, $nonce)
            Until 'candidate has a pending receipt before the real HWND change' 400 {
                (Control-LogCount 'semantic fault: verification dispatched; reply held') -eq ($pending + 1)
            }
            $cancelBefore = Foreground-CancellationCount
            Invoke-WithForeignForeground {
                param($foreign)
                Until 'daemon explicitly rejects the old foreground while driver Ctrl remains held' 1200 {
                    [SemanticOracle]::GetForegroundWindow() -eq $foreign -and
                        (Driver-Held) -and
                        (Foreground-CancellationCount) -gt $cancelBefore -and
                        -not [SemanticOracle]::VisibleOverlay($labelTitle, [uint32]$daemon.Id)
                }
            }
            if (-not (Driver-Held)) { throw 'Foreground loss released driver-owned Ctrl' }
        } finally {
            (Driver-Part $false)
        }
        Pump 550
        Assert-Cursor $start.X $start.Y
        if (((Control-Counts) -join ',') -cne '1,0,1,1,1') { throw 'Old scope emitted output after foreground loss' }
        $proof.foreground_lease_rejected = $true
        $proof.final_messages = (Control-Counts)
        if ($other.MouseDownCount -ne 0 -or $other.MouseUpCount -ne 0 -or $other.ClickCount -ne 0) {
            throw 'Control-click hit neighboring decoy'
        }
        $proof.no_plain_or_decoy_click = $true
        if ([SemanticOracle]::AnyMouseButtonHeld() -or (Driver-Held)) {
            throw 'A native input remained held after the fixture released its modifier'
        }
        $proof.no_stuck_inputs = $true
        $proof.stage = 'done'
    } finally {
        $fileName = if ($Shift) { 'shift-click-result.json' } elseif ($Alt) { 'alt-click-result.json' } else { 'control-click-result.json' }
        $proof | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Evidence $fileName)
    }
}

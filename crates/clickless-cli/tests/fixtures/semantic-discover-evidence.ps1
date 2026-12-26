# Independent aggregation of fixture-only trace files. Never emit raw lines,
# HWNDs, provider data or error messages; extra fields invalidate a row.
function Read-SemanticDiscoverRows([string]$path) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { return }
    # A timed-out worker can still own its append handle while the oracle
    # takes this snapshot. Omit an unfinished final row, not the good prefix.
    $share = [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
    $file = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, $share)
    try {
        $bytes = New-Object byte[] 65537
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $count = $file.Read($bytes, $offset, $bytes.Length - $offset)
            if ($count -eq 0) { break }
            $offset += $count
        }
        if ($offset -eq $bytes.Length) { throw 'Discover trace exceeds the fixture byte cap' }
        $rows = [Text.Encoding]::ASCII.GetString($bytes, 0, $offset).Split([char]10)
        for ($i = 0; $i -lt $rows.Length - 1; $i++) { $rows[$i] }
    } finally { $file.Dispose() }
}

function Convert-SemanticDiscoverRows($lines, [string]$phasePattern) {
    foreach ($line in $lines) {
        if ($line -cmatch ('\A([1-9][0-9]{0,18}) (' + $phasePattern + ') ([0-9]{1,12}) ([0-9]{1,4}) ([0-9]{1,2}) ([0-9]{1,12}) ([0-9]{1,4}) ([0-9]{1,12}) ([0-9]{1,12}) ([0-9]{1,12})\z')) {
            [pscustomobject]@{
                generation = [uint64]$Matches[1]; phase = $Matches[2]
                elapsed_us = [long]$Matches[3]; visited = [int]$Matches[4]
                point_calls = [int]$Matches[5]; point_rpc_us = [long]$Matches[6]
                child_calls = [int]$Matches[7]; child_rpc_us = [long]$Matches[8]
                root_rpc_us = [long]$Matches[9]; root_cache_us = [long]$Matches[10]
            }
        }
    }
}

function Get-SemanticDiscoverTrace($daemonLines, $providerLines, [uint64]$afterGeneration) {
    $daemon = @(Convert-SemanticDiscoverRows $daemonLines 'dispatch|reply|rejected|painted')
    $dispatches = @($daemon | Where-Object { $_.phase -ceq 'dispatch' -and $_.generation -gt $afterGeneration })
    if ($dispatches.Count -eq 0) {
        return @{ coverage = 'no-dispatch-observed'; generation = $afterGeneration }
    }
    if ($dispatches.Count -ne 1) {
        return @{ coverage = 'ambiguous-dispatch'; generation = ($dispatches | Sort-Object generation)[-1].generation }
    }
    $generation = $dispatches[0].generation
    $daemon = @($daemon | Where-Object { $_.generation -eq $generation })
    $provider = @(Convert-SemanticDiscoverRows $providerLines 'scope|root|walk|live-point|child-cache|validate|complete')
    $provider = @($provider | Where-Object { $_.generation -eq $generation })
    $lastDaemon = $daemon[-1]
    $lastProvider = if ($provider.Count -gt 0) { $provider[-1] } else { $null }
    $daemonOrder = ($daemon | ForEach-Object { $_.phase }) -join ','
    $providerOrder = ($provider | Where-Object { $_.phase -cnotin @('live-point', 'child-cache') } |
        ForEach-Object { $_.phase }) -join ','
    # Independently missing data can be useful as a checkpoint, but it
    # cannot certify a complete chain; impossible daemon order is invalid.
    $valid = $daemonOrder -cmatch '\Adispatch(?:,rejected|,reply(?:,painted)?)?\z'
    foreach ($events in @(@{ rows = $daemon }, @{ rows = $provider })) {
        $previous = $null
        foreach ($event in $events.rows) {
            if (($previous -and ($event.elapsed_us -lt $previous.elapsed_us -or
                 $event.visited -lt $previous.visited -or $event.point_calls -lt $previous.point_calls -or
                 $event.child_calls -lt $previous.child_calls -or $event.point_rpc_us -lt $previous.point_rpc_us -or
                 $event.child_rpc_us -lt $previous.child_rpc_us -or $event.root_rpc_us -lt $previous.root_rpc_us -or
                 $event.root_cache_us -lt $previous.root_cache_us)) -or
                $event.visited -gt 2048 -or $event.point_calls -gt 64 -or $event.child_calls -gt $event.visited -or
                ($event.point_rpc_us + $event.child_rpc_us + $event.root_rpc_us + $event.root_cache_us) -gt $event.elapsed_us) {
                $valid = $false
            }
            $previous = $event
        }
    }
    if (-not $valid) { return @{ coverage = 'invalid-timeline'; generation = $generation } }
    $coverage = 'dispatch-only'
    if ($lastProvider) {
        $coverage = 'provider-checkpoint'
        if ($providerOrder -ceq 'scope,root,walk,validate,complete') { $coverage = 'provider-complete' }
    }
    if ($lastDaemon.phase -ceq 'painted' -and $coverage -ceq 'provider-complete') {
        $coverage = 'complete'
    }
    # 'painted' is daemon-side successful presentation, not the independent
    # 50-badge pixel oracle. Missing checkpoints are not proof a stage hung.
    return @{
        coverage = $coverage
        generation = $generation
        daemon_events = $daemon
        provider_checkpoints = $provider
    }
}

function Test-SemanticDiscoverEvidence {
    $trace = Get-SemanticDiscoverTrace @(
        '41 dispatch 3 0 0 0 0 0 0 0', '41 reply 310000 0 0 0 0 0 0 0', '41 painted 331000 0 0 0 0 0 0 0'
    ) @(
        '40 complete 123 5 0 0 0 0 1 2', '41 scope 5 0 0 0 0 0 0 0',
        '41 root 100 0 0 0 0 0 0 0', '41 walk 10000 0 0 0 0 0 5000 0',
        '41 live-point 190000 39 33 160000 3 15000 5000 0',
        '41 validate 299000 51 50 242000 3 20000 5000 0',
        '41 complete 300000 51 50 242000 3 20000 5000 0'
    ) 40
    if ($trace.coverage -cne 'complete' -or $trace.generation -ne 41 -or
        $trace.provider_checkpoints.Count -ne 6 -or $trace.provider_checkpoints[-1].point_rpc_us -ne 242000) {
        throw 'Complete semantic trace not correctly correlated'
    }
    $terminated = Get-SemanticDiscoverTrace @('42 dispatch 3 0 0 0 0 0 0 0') @(
        '42 root 50 0 0 0 0 0 0 0', '42 live-point 260000 38 33 200000 3 16000 3000 0',
        '42 complete 999 51 50 123 3 20000 6000 0 private-control-name'
    ) 41
    if ($terminated.coverage -cne 'provider-checkpoint' -or $terminated.provider_checkpoints[-1].phase -cne 'live-point' -or
        $terminated.provider_checkpoints.Count -ne 2 -or
        (($terminated | ConvertTo-Json -Depth 5) -match 'private-control-name')) {
        throw 'Incomplete or contaminated semantic trace misclassified'
    }
    $preWorker = Get-SemanticDiscoverTrace @('43 dispatch 3 0 0 0 0 0 0 0', '43 rejected 501000 0 0 0 0 0 0 0') @(
        '42 complete 999 51 50 123 3 20000 6000 0'
    ) 42
    if ($preWorker.coverage -cne 'dispatch-only' -or $preWorker.provider_checkpoints.Count -ne 0 -or
        $preWorker.daemon_events[-1].phase -cne 'rejected') { throw 'Stale generation leaked into timeout trace' }
    $ambiguous = Get-SemanticDiscoverTrace @('44 dispatch 3 0 0 0 0 0 0 0', '45 dispatch 7 0 0 0 0 0 0 0') @() 43
    if ($ambiguous.coverage -cne 'ambiguous-dispatch' -or $ambiguous.generation -ne 45) {
        throw 'Ambiguous activation counted toward receipt'
    }
    $missing = Get-SemanticDiscoverTrace @('45 dispatch 7 0 0 0 0 0 0 0') @() 45
    if ($missing.coverage -cne 'no-dispatch-observed' -or $missing.generation -ne 45) {
        throw 'Old activation counted for current attempt'
    }
    $notPainted = Get-SemanticDiscoverTrace @('46 dispatch 3 0 0 0 0 0 0 0', '46 reply 490000 0 0 0 0 0 0 0') @(
        '46 scope 0 0 0 0 0 0 0 0', '46 root 100 0 0 0 0 0 0 0',
        '46 walk 4000 0 0 0 0 0 3000 0', '46 validate 479000 51 50 300000 3 15000 3000 0',
        '46 complete 480000 51 50 300000 3 15000 3000 0'
    ) 45
    if ($notPainted.coverage -cne 'provider-complete') { throw 'Provider return inferred compositor success' }
    $bad = Get-SemanticDiscoverTrace @('47 dispatch 7 0 0 0 0 0 0 0', '47 painted 6 0 0 0 0 0 0 0') @() 46
    if ($bad.coverage -cne 'invalid-timeline') { throw 'Impossible daemon order/time counted as valid receipt' }
    $overBudget = Get-SemanticDiscoverTrace @('48 dispatch 7 0 0 0 0 0 0 0') @(
        '48 live-point 30 66 65 3 1 2 3 0'
    ) 47
    if ($overBudget.coverage -cne 'invalid-timeline') { throw 'An over-budget diagnostic was silently accepted' }
    $partial = [IO.Path]::GetTempFileName()
    try {
        $share = [IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete
        $writer = [IO.File]::Open($partial, [IO.FileMode]::Append, [IO.FileAccess]::Write, $share)
        try {
            $bytes = [Text.Encoding]::ASCII.GetBytes("49 dispatch 3 0 0 0 0 0 0 0`n49 painted 6 0 0 0 0 0 0 0")
            $writer.Write($bytes, 0, $bytes.Length)
            $writer.Flush()
            $rows = @(Read-SemanticDiscoverRows $partial)
            if ($rows.Count -ne 1 -or $rows[0] -cne '49 dispatch 3 0 0 0 0 0 0 0') {
                throw 'Open append handle or unfinished last row lost the trace prefix'
            }
        } finally { $writer.Dispose() }
        [IO.File]::WriteAllBytes($partial, (New-Object byte[] 65537))
        $refused = $false
        try { [void](Read-SemanticDiscoverRows $partial) } catch {
            if ($_.Exception.Message -cne 'Discover trace exceeds the fixture byte cap') { throw }
            $refused = $true
        }
        if (-not $refused) { throw 'Overlong trace was not rejected' }
    } finally { [IO.File]::Delete($partial) }
    Write-Host 'Ten semantic Discover receipt regression scenarios passed'
}

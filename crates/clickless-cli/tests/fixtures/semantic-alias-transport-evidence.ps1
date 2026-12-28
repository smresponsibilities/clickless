# A rotation-bounded diagnostic file is not an append-only counter. Only
# inspect the latest fixture activation: its one F11 is the sole attempt.
function Get-SemanticAliasOpenEvidence([string]$text) {
    $lines = @($text -split '\r?\n')
    $anchor = [Array]::LastIndexOf($lines, 'semantic fixture: activation accepted')
    if ($anchor -lt 0 -or $anchor -ge $lines.Count - 1) { return $null }

    $replyCount = 0
    $successful = 0
    $denied = $false
    $recovered = $false
    for ($i = $anchor + 1; $i -lt $lines.Count; $i++) {
        $line = $lines[$i]
        if ($line -cmatch '^semantic worker stage: ipc_kind=13 ipc_us=[0-9]+ success=(true|false)$') {
            $replyCount++
            if ($Matches[1] -ceq 'true') { $successful++ }
        } elseif ($line -ceq 'semantic session cancelled: Provider unavailable' -and $replyCount -gt 0) {
            $denied = $true
        } elseif ($line -ceq 'semantic fixture: worker prepared' -and $denied) {
            $recovered = $true
        }
    }
    [pscustomobject]@{
        replies = $replyCount
        successful = $successful
        denied = $denied
        recovered = $recovered
        exact_refusal = ($replyCount -eq 1 -and $successful -eq 0 -and $denied -and $recovered)
    }
}

function Test-SemanticAliasOpenEvidence {
    $activate = 'semantic fixture: activation accepted'
    $success = 'semantic worker stage: ipc_kind=13 ipc_us=12 success=true'
    $failure = 'semantic worker stage: ipc_kind=13 ipc_us=14 success=false'
    $denied = 'semantic session cancelled: Provider unavailable'
    $fresh = 'semantic fixture: worker prepared'
    # Missing older prefix or a successful historical activation must not
    # change the conclusion for the complete newest transaction.
    foreach ($prefix in @('', "truncated`n$activate`n$success`n$fresh`n")) {
        $actual = Get-SemanticAliasOpenEvidence ($prefix + "$activate`n$failure`n$denied`n$fresh")
        if (-not $actual.exact_refusal -or $actual.replies -ne 1 -or $actual.successful -ne 0) {
            throw 'The current denied F11 was incorrectly affected by historical log lines'
        }
    }
    foreach ($bad in @(
        "$failure`n$denied`n$fresh",                         # no activation boundary
        "$activate`n$success`n$denied`n$fresh",              # delivery succeeded
        "$activate`n$failure`n$success`n$denied`n$fresh",    # two replies
        "$activate`n$failure`n$failure`n$denied`n$fresh",    # two refusals
        "$activate`n$denied`n$failure`n$fresh",              # unrelated earlier denial
        "$activate`n$failure`n$denied",                     # no worker recovery yet
        "$activate`n$failure`n$denied`n$fresh`n$activate",   # stale activation
        "$activate`n$failure`n$denied`nsemantic fixture: worker pre" # transient partial read
    )) {
        if ((Get-SemanticAliasOpenEvidence $bad).exact_refusal) { throw 'Incomplete, stale or ambiguous F11 evidence passed' }
    }
    Write-Host 'Saved-label F11 evidence: 2 scoped positive and 8 negative cases passed'
}

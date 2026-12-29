# Manually callable local/isolated-host fixture driver; not a CI workflow.
param(
    [switch]$SelfTest,
    [switch]$ScrollOnly,
    [string]$Executable,
    [string]$Evidence,
    [string]$ExpectedSha,
    [string]$ExpectedPrHead,
    [string]$ExpectedPrBase
)

$ErrorActionPreference = 'Stop'
$driver = 'nonce-tagged keybd_event in the isolated fixture executable (not a physical keyboard)'
$scrollDriver = 'nonce-tagged synthetic keybd_event, not a physical keyboard'
$required = [ordered]@{
    scroll = @('shift_repeat_selected_one_dash_without_output', 'unused_number_and_bare_enter_did_not_scroll',
        'number_repeat_highlighted_only', 'escape_then_enter_did_not_scroll', 'escape_retired_scope',
        'unchanged_cursor_and_zero_clicks')
    double = @('no_output_until_confirmation', 'exact_native_double',
        'geometry_changed_after_first', 'stale_second_refused', 'no_decoy_input', 'all_buttons_released')
    control = @('armed_without_output', 'driver_ctrl_still_held', 'control_down_and_up',
        'released_before_reply_refused', 'release_before_enter_disarmed', 'stale_enter_not_forwarded',
        'no_legacy_free_tap', 'foreground_lease_rejected', 'no_plain_or_decoy_click', 'no_stuck_inputs')
}

function Assert-ExactHomerowReceipt {
    param([psobject]$Receipt, [string]$Action, [string]$Source, [string]$Hash)
    if (-not $required.Contains($Action) -or -not $Receipt -or
        $Receipt.stage -cne 'done' -or $Receipt.source_sha -cne $Source -or
        $Receipt.fixture_sha256 -cne $Hash) {
        throw "Missing, stale, or incomplete native $Action receipt"
    }
    foreach ($field in $required[$Action]) {
        if ($Receipt.$field -isnot [bool] -or -not $Receipt.$field) {
            throw "Native $Action receipt failed: $field"
        }
    }
    if ($Action -ceq 'control' -and $Receipt.keyboard_source -cne $driver) {
        throw 'Control fixture receipt mislabels the keyboard driver'
    }
    if ($Action -ceq 'scroll') {
        if ($Receipt.keyboard_source -cne $scrollDriver) { throw 'Scroll fixture receipt mislabels the keyboard driver' }
        $before = @($Receipt.initial_offsets)
        $after = @($Receipt.final_offsets)
        $viewport = $Receipt.independent_viewport
        $offset = $Receipt.explicit_enter_native_offset
        $digit = $Receipt.inner_number
        foreach ($number in (@($viewport, $offset, $digit) + $before + $after)) {
            if ($number -isnot [int] -and $number -isnot [long]) { throw 'Non-integer native scroll measurement' }
        }
        if ($before.Count -ne 3 -or $after.Count -ne 3 -or ($before -join ',') -cne '0,0,0' -or
            $after[0] -ne $offset -or $after[1] -ne $before[1] -or $after[2] -ne $before[2] -or
            $viewport -lt 50 -or $offset -lt 1 -or [Math]::Abs($offset - $viewport) -gt 1 -or $digit -notin 1..3) {
            throw 'Native numbered dash did not move only the selected inner region by one measured viewport'
        }
        return
    }
    $normal = if ($Action -ceq 'double') { '1,1,2' } else { '1,0,1,1,1' }
    $final = if ($Action -ceq 'double') { '2,1,3' } else { '1,0,1,1,1' }
    if (($Receipt.normal_messages -join ',') -cne $normal -or
        ($Receipt.final_messages -join ',') -cne $final) {
        throw "Unattributed or additional native $Action messages"
    }
}

function Assert-ExactHomerowBinding {
    param([string]$Checkout, [string]$Expected, [string[]]$Parents, [string]$Head,
        [string]$Base, [string]$CheckoutTree, [string]$HeadTree)
    foreach ($sha in @($Checkout, $Expected, $Head, $Base, $CheckoutTree, $HeadTree)) {
        if ($sha -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid exact commit or tree identity' }
    }
    if ($Checkout -cne $Expected -or $Parents.Count -ne 2 -or
        $Parents[0] -cne $Base -or $Parents[1] -cne $Head -or $Checkout -ceq $Head) {
        throw 'Checkout is not the exact GitHub merge of the event base and head'
    }
    if ($CheckoutTree -cne $HeadTree) {
        throw 'PR base drift changed the tested tree; refresh the evidence branch explicitly'
    }
}

if ($SelfTest) {
    $source = 'a' * 40
    $hash = 'b' * 64
    function New-SyntheticReceipt([string]$action) {
        $fields = [ordered]@{ stage = 'done'; source_sha = $source; fixture_sha256 = $hash }
        foreach ($field in $required[$action]) { $fields[$field] = $true }
        if ($action -ceq 'scroll') {
            $fields.keyboard_source = $scrollDriver
            $fields.independent_viewport = 150
            $fields.explicit_enter_native_offset = 150
            $fields.inner_number = 2
            $fields.initial_offsets = @(0,0,0)
            $fields.final_offsets = @(150,0,0)
        } elseif ($action -ceq 'control') {
            $fields.keyboard_source = $driver
            $fields.normal_messages = @(1,0,1,1,1)
            $fields.final_messages = @(1,0,1,1,1)
        } else {
            $fields.normal_messages = @(1,1,2)
            $fields.final_messages = @(2,1,3)
        }
        [pscustomobject]$fields
    }
    Assert-ExactHomerowReceipt (New-SyntheticReceipt 'control') 'control' $source $hash
    Assert-ExactHomerowReceipt (New-SyntheticReceipt 'double') 'double' $source $hash
    Assert-ExactHomerowReceipt (New-SyntheticReceipt 'scroll') 'scroll' $source $hash
    $cases = @(
        @('scroll', 'fixture_sha256', ('f' * 64)),
        @('scroll', 'final_offsets', @(150,1,0)),
        @('scroll', 'final_offsets', @(150,0,1)),
        @('scroll', 'independent_viewport', 300),
        @('scroll', 'explicit_enter_native_offset', '150'),
        @('scroll', 'inner_number', 0),
        @('scroll', 'unused_number_and_bare_enter_did_not_scroll', $false),
        @('scroll', 'escape_then_enter_did_not_scroll', $false),
        @('scroll', 'keyboard_source', 'physical keyboard'),
        @('double', 'fixture_sha256', ('f' * 64)),
        @('double', 'source_sha', ('e' * 40)),
        @('double', 'stage', 'early'),
        @('double', 'exact_native_double', 'true'),
        @('double', 'geometry_changed_after_first', $false),
        @('control', 'keyboard_source', 'physical keyboard'),
        @('control', 'stale_enter_not_forwarded', $null),
        @('control', 'foreground_lease_rejected', $false),
        @('control', 'no_legacy_free_tap', $false),
        @('control', 'final_messages', @(2,0,2,1,1))
    )
    foreach ($test in $cases) {
        $action = $test[0]; $field = $test[1]
        $receipt = New-SyntheticReceipt $action
        $receipt.$field = $test[2]
        $rejected = $false
        try { Assert-ExactHomerowReceipt $receipt $action $source $hash }
        catch { $rejected = $true }
        if (-not $rejected) { throw "Contract mutation escaped: $action/$field" }
    }
    $base = 'c' * 40
    $head = 'd' * 40
    $tree = 'e' * 40
    Assert-ExactHomerowBinding $source $source @($base, $head) $head $base $tree $tree
    $bindings = @(
        @($source, $source, @($head, $base), $head, $base, $tree, $tree),
        @($head, $source, @($base, $head), $head, $base, $tree, $tree),
        @($source, $source, @($base, $head), $head, $base, $tree, ('f' * 40)),
        @($source, $source, @($base), $head, $base, $tree, $tree),
        @($source, $source, @($base, $head), '', $base, $tree, $tree)
    )
    foreach ($test in $bindings) {
        $rejected = $false
        try { Assert-ExactHomerowBinding $test[0] $test[1] $test[2] $test[3] $test[4] $test[5] $test[6] }
        catch { $rejected = $true }
        if (-not $rejected) { throw 'Source binding mutation escaped' }
    }
    Write-Output "Combined receipt checker: 3 positive and $($cases.Count) negative synthetic receipts; 1 positive and $($bindings.Count) negative PR bindings; no native fixture ran."
    return
}

if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_OS -cne 'Windows') {
    throw 'Native interaction requires an isolated GitHub Actions Windows desktop'
}
if (-not $Executable -or -not $Evidence) { throw 'Staged fixture and evidence directory are required' }
New-Item -ItemType Directory -Path $Evidence -Force | Out-Null
$run = Join-Path $Evidence ('homerow-actions-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $run | Out-Null
$result = [ordered]@{
    schema_version = 2
    run_id = $env:GITHUB_RUN_ID; run_attempt = $env:GITHUB_RUN_ATTEMPT
    checkout_sha = $null; checkout_tree = $null; fixture_sha256 = $null
    pr_head = $null; pr_base = $null
    keyboard_source = $driver; physical_keyboard = 'NOT RUN'
    drag_dispatch = 'NOT IMPLEMENTED'
    double = 'NOT RUN'; control = 'NOT RUN'; scroll = 'NOT RUN'
    failures = @()
}
$combined = Join-Path $run 'homerow-actions-result.json'
try {
    if ($env:GITHUB_EVENT_NAME -cne 'pull_request' -or $env:GITHUB_RUN_ID -cnotmatch '^[1-9][0-9]*$' -or
        $env:GITHUB_RUN_ATTEMPT -cnotmatch '^[1-9][0-9]*$') { throw 'Expected a uniquely identified hosted PR attempt' }
    $event = Get-Content -Raw -LiteralPath $env:GITHUB_EVENT_PATH | ConvertFrom-Json
    if ($event.pull_request.head.sha -cne $ExpectedPrHead -or $event.pull_request.base.sha -cne $ExpectedPrBase -or
        $event.pull_request.head.ref -cne 'proof/homerow-native' -or $event.pull_request.base.ref -cne 'feat/semantic-word-navigation' -or
        $event.pull_request.head.repo.full_name -cne $env:GITHUB_REPOSITORY -or -not $event.pull_request.draft) {
        throw 'Native evidence run does not belong to the authorized same-repository draft stack'
    }
    $repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
    $current = git --no-replace-objects -C $repo rev-parse HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify checkout' }
    $dirty = git --no-replace-objects -C $repo status --porcelain=v1 --untracked-files=no
    if ($LASTEXITCODE -ne 0 -or $dirty) { throw 'Native evidence requires clean tracked checkout' }
    $checkoutTree = git --no-replace-objects -C $repo rev-parse 'HEAD^{tree}'
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify checkout tree' }
    if ($ExpectedPrHead -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid expected PR head' }
    $headTree = git --no-replace-objects -C $repo rev-parse ($ExpectedPrHead + '^{tree}')
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify pushed head tree' }
    $parents = @()
    $commit = git --no-replace-objects -C $repo cat-file -p HEAD
    if ($LASTEXITCODE -ne 0) { throw 'Cannot identify checkout parents' }
    foreach ($line in $commit) {
        if ($line -eq '') { break }
        if ($line -cmatch '^parent ([0-9a-f]{40})$') { $parents += $Matches[1] }
    }
    Assert-ExactHomerowBinding $current $ExpectedSha $parents $ExpectedPrHead $ExpectedPrBase $checkoutTree $headTree
    if ($ExpectedSha -cne $env:GITHUB_SHA) { throw 'Checkout differs from event SHA' }
    $binary = (Resolve-Path -LiteralPath $Executable).Path
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $binary).Hash.ToLowerInvariant()
    if ($hash -cne $env:CLICKLESS_FIXTURE_SHA256) { throw 'Executable differs from the separately staged fixture hash' }
    $result.checkout_sha = $current
    $result.checkout_tree = $checkoutTree
    $result.pr_head = $ExpectedPrHead
    $result.pr_base = $ExpectedPrBase
    $result.fixture_sha256 = $hash
} catch {
    $result.failures += "preflight: $($_.Exception.Message)"
    $result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $combined
    throw
}
$entry = Join-Path $PSScriptRoot 'semantic-interaction.ps1'

$actions = if ($ScrollOnly) { @('scroll') } else { @('double', 'control') }
foreach ($action in $actions) {
    $folder = Join-Path $run $action
    try {
        if ($action -ceq 'scroll') {
            & (Join-Path $PSScriptRoot 'semantic-scroll-chain.ps1') -Executable $binary -Evidence $folder -ShortcutsOnly -ExpectedSha $ExpectedSha
            $path = Join-Path $folder 'homerow-scroll-shortcuts-result.json'
        } else {
            if ($action -ceq 'double') {
                & $entry -Executable $binary -Evidence $folder -DoubleClickOnly -ExpectedSha $ExpectedSha
            } else {
                & $entry -Executable $binary -Evidence $folder -ControlClickOnly -ExpectedSha $ExpectedSha
            }
            $path = Join-Path $folder ($action + '-click-result.json')
        }
        $receipt = Get-Content -Raw -LiteralPath $path | ConvertFrom-Json
        Assert-ExactHomerowReceipt $receipt $action $ExpectedSha $hash
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $binary).Hash.ToLowerInvariant() -cne $hash) {
            throw 'Fixture binary updated during the native test'
        }
        $result[$action] = 'PASS'
    } catch {
        $result[$action] = 'FAIL'
        $result.failures += "$($action): $($_.Exception.Message)"
    }
}
$result | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $combined
if ($result.failures.Count -ne 0) { throw ($result.failures -join '; ') }

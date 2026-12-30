# Do not run on a developer desktop or against any pre-existing user window.
[CmdletBinding(DefaultParameterSetName = 'Hosted')]
param(
    [Parameter(ParameterSetName = 'Hosted', Mandatory)][string]$Evidence,
    [Parameter(ParameterSetName = 'SelfTest', Mandatory)][switch]$SelfTest
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Assert-PortableOcrRefusal([string]$Output, [int]$ExitCode) {
    if ($ExitCode -ne 2 -or $Output -cne 'Unavailable: the process does not have Windows package identity') {
        throw 'Standalone build did not give the expected no-package refusal'
    }
    # Only this exact negative-control response is a success. Do not leak its
    # expected process exit to the Actions PowerShell wrapper's epilogue.
    $global:LASTEXITCODE = 0
}

if ($SelfTest) {
    $shell = (Get-Process -Id $PID).Path
    function Invoke-RefusalCanary([string]$Message, [int]$Code) {
        $command = "Write-Output '$Message'; exit $Code"
        $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
        $body = (& $shell -NoLogo -NoProfile -NonInteractive -EncodedCommand $encoded | Out-String).Trim()
        Assert-PortableOcrRefusal $body $LASTEXITCODE
    }
    $missing = 'Unavailable: the process does not have Windows package identity'
    Invoke-RefusalCanary $missing 2
    # The Actions built-in PowerShell epilogue exits with LASTEXITCODE.
    if ($LASTEXITCODE -ne 0) { throw "Expected refusal leaked process exit $LASTEXITCODE" }
    foreach ($case in @(@($missing, 0), @('Unavailable: unrelated error', 2), @($missing, 9))) {
        $rejected = $false
        try { Invoke-RefusalCanary $case[0] $case[1] }
        catch {
            if ($_.Exception.Message -cne 'Standalone build did not give the expected no-package refusal') { throw }
            $rejected = $true
        }
        if (-not $rejected -or $LASTEXITCODE -ne $case[1]) {
            throw 'Unexpected probe result was accepted or its status was cleared'
        }
    }
    Write-Output 'Probe exit boundary: exact refusal accepted; all three mismatches refused.'
    exit 0
}

if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_OS -cne 'Windows' -or
    $env:GITHUB_EVENT_NAME -cne 'pull_request' -or -not [Environment]::UserInteractive) {
    throw 'Native preview proof requires an isolated interactive Windows PR runner'
}

$event = Get-Content -Raw -LiteralPath $env:GITHUB_EVENT_PATH | ConvertFrom-Json
$pr = $event.pull_request
$ownerRepo = 'smresponsibilities/clickless'
if ($env:GITHUB_REPOSITORY -cne $ownerRepo -or
    $pr.number -le 47 -or $pr.draft -isnot [bool] -or -not $pr.draft -or
    $pr.head.repo.full_name -cne $ownerRepo -or
    $pr.head.ref -cne 'proof/homerow-preview-safety' -or
    $pr.base.ref -cne 'proof/homerow-shift-click' -or
    $pr.head.sha -cne $env:EXPECTED_PR_HEAD -or $pr.base.sha -cne $env:EXPECTED_PR_BASE) {
    throw 'Not the exact draft preview scope'
}

$evidenceDirectory = (New-Item -ItemType Directory -Path $Evidence -ErrorAction Stop).FullName
$resultFile = Join-Path $evidenceDirectory 'preview-safety-result.json'
$receipt = [ordered]@{
    schema = 1; stage = 'bind checkout'; outcome = 'FAIL'; error_kind = $null
    run = $env:GITHUB_RUN_ID; attempt = $env:GITHUB_RUN_ATTEMPT
    pr = [int]$pr.number; head = $env:EXPECTED_PR_HEAD; base = $env:EXPECTED_PR_BASE
    checkout = $env:GITHUB_SHA; tree = $null; probe_sha256 = $null; portable_probe_exit_code = $null
    monitor_model = 'NOT RUN'; native_affinity = 'NOT RUN'; portable_ocr = 'NOT RUN'
    packaged_ocr = 'NOT RUN'; native_mixed_dpi = 'NOT RUN'; renderer = 'NOT RUN'
    pixels = 'NOT REQUESTED'; input_dispatch = 'NOT IMPLEMENTED'; drag_dispatch = 'NOT IMPLEMENTED'
}

try {
    Set-Location -LiteralPath $env:GITHUB_WORKSPACE
    foreach ($identity in @($receipt.checkout, $receipt.head, $receipt.base)) {
        if ($identity -cnotmatch '^[0-9a-f]{40}$') { throw 'Malformed Git identity' }
    }
    $line = git rev-list --parents -n 1 HEAD
    if ($LASTEXITCODE -ne 0 -or -not $line) { throw 'Could not read the checkout parents' }
    $parts = $line -split ' '
    if ($parts.Count -ne 3 -or $parts[0] -cne $receipt.checkout -or
        $parts[1] -cne $receipt.base -or $parts[2] -cne $receipt.head) {
        throw 'Checkout is not the exact event-base merge of the intended draft'
    }
    $receipt.tree = git rev-parse 'HEAD^{tree}'
    if ($LASTEXITCODE -ne 0 -or $receipt.tree -cnotmatch '^[0-9a-f]{40}$') {
        throw 'Could not establish exact checkout tree'
    }
    $headTree = git rev-parse "$($receipt.head)^{tree}"
    if ($LASTEXITCODE -ne 0 -or $headTree -cne $receipt.tree) {
        throw 'Checkout changed the proposed tree'
    }
    $env:CARGO_TARGET_DIR = Join-Path $env:RUNNER_TEMP 'clickless-preview-safety-target'
    $receipt.stage = 'monitor and privacy model'
    & cargo test --locked -p clickless-core --test active_monitor_preview_contract --test vision_preview_boundary_contract
    if ($LASTEXITCODE -ne 0) { throw 'Locked monitor/privacy model failed on Windows' }
    & cargo test --locked -p clickless-core --doc active_monitor_preview
    if ($LASTEXITCODE -ne 0) { throw 'Paint/drag action boundary compile-fail proof failed' }
    & (Join-Path $PSScriptRoot 'vision-prepixel-denial.ps1') -SelfTest
    $receipt.monitor_model = 'PASS (model only)'

    $receipt.stage = 'portable OCR preflight'
    & cargo build --locked -p clickless-platform --no-default-features --example vision_ocr_prerequisites --features vision-ocr-probe
    if ($LASTEXITCODE -ne 0) { throw 'Native prerequisite probe build failed' }
    $probe = Join-Path $env:CARGO_TARGET_DIR 'debug\examples\vision_ocr_prerequisites.exe'
    $receipt.probe_sha256 = (Get-FileHash -LiteralPath $probe -Algorithm SHA256).Hash.ToLowerInvariant()
    $stdout = (& $probe --check-offline-prerequisites | Out-String).Trim()
    $receipt.portable_probe_exit_code = $LASTEXITCODE
    Assert-PortableOcrRefusal $stdout $receipt.portable_probe_exit_code
    $receipt.portable_ocr = 'PASS (expected no-package refusal)'

    $receipt.stage = 'native synthetic affinity boundary'
    $native = (& (Join-Path $PSScriptRoot 'vision-prepixel-denial.ps1') -NativeFixture | Out-String) | ConvertFrom-Json
    if ($native.protected_affinity -ne 17 -or $native.protected_refusal -cne 'AFFINITY_NOT_CLEAR' -or
        $native.clear_affinity -ne 0 -or $native.clear_refusal -cne 'NO_VERIFIED_PIXEL_SOURCE') {
        throw 'Missing independent native affinity witnesses'
    }
    $receipt.native_affinity = $native
    $receipt.stage = 'done'
    $receipt.outcome = 'PASS'
} catch {
    $receipt.error_kind = $_.Exception.Message
    throw
} finally {
    $receipt | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $resultFile -Encoding UTF8
}

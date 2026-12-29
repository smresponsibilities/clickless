param(
    [Parameter(Mandatory=$true)][string]$Executable,
    [Parameter(Mandatory=$true)][string]$Evidence,
    [Parameter(Mandatory=$true)][string]$ExpectedSha
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -cne 'true' -or $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or
    $env:RUNNER_OS -cne 'Windows' -or $env:GITHUB_REPOSITORY -cne 'smresponsibilities/clickless' -or
    [Diagnostics.Process]::GetCurrentProcess().SessionId -eq 0) {
    throw 'Packaged alias fixture requires the isolated GitHub-hosted interactive Windows lane'
}
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..\..\..')).Path
if ($ExpectedSha -cnotmatch '^[a-f0-9]{40}$' -or (git -C $repo rev-parse HEAD) -cne $ExpectedSha -or
    (git -C $repo status --porcelain=v1 --untracked-files=no)) { throw 'Packaged alias fixture needs the exact tracked candidate' }
Add-Type -AssemblyName System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase
. (Join-Path $PSScriptRoot 'semantic-oracle-win32.ps1')
. (Join-Path $PSScriptRoot 'semantic-alias-package.ps1')
. (Join-Path $PSScriptRoot 'semantic-alias-transport-evidence.ps1')
. (Join-Path $PSScriptRoot 'semantic-scroll-receipt.ps1')
$originalDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
if ($originalDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical-pixel fixture DPI' }
$directory = Join-Path $env:RUNNER_TEMP ('clickless-alias-' + [guid]::NewGuid().ToString('N'))
$layout = Join-Path $directory 'package'
$assets = Join-Path $layout 'Assets'
$local = Join-Path $directory 'local'
$aliasDir = Join-Path $local 'clickless'
$aliasFile = Join-Path $aliasDir 'semantic-aliases.toml'
$config = Join-Path $directory 'config.toml'
$packageFile = Join-Path $directory 'fixture.msix'
$receipt = [ordered]@{ commit = $ExpectedSha; stage = 'build'; outcome = 'fail'; native_package = $false; native_process_package_identity = $false; first_session = $false;
    relaunched_new_process = $false; second_session = $false; stale_edit_rejected = $false; fresh_edit_used = $false;
    duplicate_sibling_live_rejected = $false; duplicate_sibling_not_offered = $false;
    missing_route_live_rejected = $false; missing_route_not_offered = $false; fresh_route_recovered = $false;
    wrong_build_rejected = $false; zero_mouse_buttons = $false; cleanup = $false; route_mutations = @() }
$id = [guid]::NewGuid().ToString('N').Substring(0,12).ToUpperInvariant()
$name = "Clickless.AliasFixture.X$id"
$publisher = "CN=Clickless Alias Fixture $id"
$aliasWindowTitle = 'Clickless synthetic packaged alias fixture'
$overlayTitle = 'Clickless semantic overlay'
$package = $null
$certificate = $null
$trusted = $null
$daemon = $null
$target = $null
$nonce = 0
$window = [IntPtr]::Zero
$pointer = [SemanticOracle]::Cursor()
$oldEnv = @{}
foreach ($key in @('LOCALAPPDATA','CLICKLESS_SEMANTIC_HOTKEY','CLICKLESS_SEMANTIC_TEST_INPUT','CLICKLESS_SEMANTIC_TEST_FAULT_FILE','CLICKLESS_NO_DIALOG')) {
    $oldEnv[$key] = [Environment]::GetEnvironmentVariable($key,'Process')
}
New-Item -ItemType Directory -Path $assets,$aliasDir,$Evidence -Force | Out-Null

function Wait-ForAlias([string]$stage, [int]$timeout, [scriptblock]$predicate) {
    $receipt.stage = $stage
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        if (& $predicate) { return }
        if ($target -and $target.HasExited) { throw 'Packaged fixture exited early' }
        if ($daemon -and $daemon.HasExited) { throw 'Semantic daemon exited early' }
        Start-Sleep -Milliseconds 20
    } while ($watch.ElapsedMilliseconds -lt $timeout)
    throw "Timed out: $stage"
}
function Assert-AliasForeground {
    if ([SemanticOracle]::GetForegroundWindow() -ne $window -or
        [SemanticOracle]::OwnedWindow($aliasWindowTitle, [uint32]$target.Id) -ne $window) {
        throw 'Packaged fixture lost exact foreground or had pointer output'
    }
}
function Send-AliasKey([byte]$key) {
    Assert-AliasForeground
    [SemanticOracle]::Key($window, $key, $nonce)
}
function Fixture-ChildPath {
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
    $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
    if ($root.Current.AutomationId -cne 'ClicklessAliasWindow' -or $root.Current.ProcessId -ne $target.Id) {
        throw 'Real packaged HWND did not expose its developer-owned root ID'
    }
    $condition = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, 'ClicklessAliasTarget')
    $control = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
    if (-not $control -or $control.Current.ProcessId -ne $target.Id -or
        $control.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button) {
        throw 'Independent UIA target is not a button owned by the package process'
    }
    $path = @()
    $node = $control
    for ($i = 0; $i -lt 6 -and $node -and -not $node.Equals($root); $i++) {
        if ($node.Current.AutomationId -cnotmatch '^ClicklessAlias(?:Panel|Target)$' -or
            $node.Current.ProcessId -ne $target.Id) { throw 'Unexpected UIA route' }
        $path = @($node.Current.AutomationId) + $path
        $node = $walker.GetParent($node)
    }
    if (-not $node -or -not $node.Equals($root) -or $path.Count -eq 0) { throw 'UIA route did not arrive at the owned root' }
    $point = New-Object System.Windows.Point
    if (-not $control.TryGetClickablePoint([ref]$point)) { throw 'Independent provider point unavailable' }
    $rect = $control.Current.BoundingRectangle
    if (-not $rect.Contains($point)) { throw 'Independent point is outside the exact control' }
    [pscustomobject]@{ Path = @('ClicklessAliasWindow') + $path; X = [int]$point.X; Y = [int]$point.Y;
        Left = [int][Math]::Floor($rect.Left); Top = [int][Math]::Floor($rect.Top)
        Width = [int][Math]::Ceiling($rect.Right) - [int][Math]::Floor($rect.Left)
        Height = [int][Math]::Ceiling($rect.Bottom) - [int][Math]::Floor($rect.Top) }
}
function Write-AliasRule([string]$label, [string]$build) {
    if ($label -cnotmatch '^[asdgh]$' -or $build -cnotmatch '^[A-Za-z0-9._-]{1,127}$') { throw 'Invalid test-only rule' }
    $route = '[' + (($independent.Path | ForEach-Object { '"' + $_ + '"' }) -join ', ') + ']'
    $rule = @"
version = 1
[[labels]]
scope = { app = "$aumid", profile = "windows-user", build = "$build" }
route = $route
role = "button"
label = "$label"
"@
    [SemanticScrollReceipt]::Publish($aliasFile, $rule)
}
function Alias-OverlayVisible {
    [SemanticOracle]::VisibleOverlay($overlayTitle,[uint32]$daemon.Id)
}
function Capture-OwnedAliasControl {
    Assert-AliasForeground
    if ($independent.Width -lt 64 -or $independent.Width -gt 400 -or
        $independent.Height -lt 36 -or $independent.Height -gt 160) { throw 'Unexpected synthetic control extent' }
    $image = [Drawing.Bitmap]::new($independent.Width,$independent.Height)
    try {
        $graphics = [Drawing.Graphics]::FromImage($image)
        try {
            $dc = $graphics.GetHdc()
            try {
                [SemanticOracle]::Capture($dc,$independent.Left,$independent.Top,$independent.Width,$independent.Height)
            } finally { $graphics.ReleaseHdc($dc) }
        } finally { $graphics.Dispose() }
        Assert-AliasForeground
        return $image
    } catch { $image.Dispose(); throw }
}
function Test-PaintedAlias([string]$expected) {
    Assert-AliasForeground
    if (-not (Alias-OverlayVisible)) { return $false }
    $image = Capture-OwnedAliasControl
    try {
        # The ordinary board can move badges to another anchor. On the
        # actual saved board require one full matching glyph on the
        # independent control, allowing only two pixels of UIA rounding at
        # each of the four contained candidate anchors.
        return (Test-SemanticAliasBadgeAnchors $image $expected)
    } finally { $image.Dispose() }
}
function Presented-BadgeFrames {
    @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: labels presented').Count
}
function Saved-AliasReplies {
    @(Select-String -LiteralPath $log -Pattern '^semantic worker stage: ipc_kind=13 ipc_us=[0-9]+ success=true$').Count
}
function Start-FixtureSession {
    $receipt.stage = 'activate-packaged-app'
    $script:target = Get-Process -Id ([SemanticAliasPackage]::Activate($aumid))
    Wait-ForAlias 'owned packaged app window' 6000 {
        $script:window = [SemanticOracle]::OwnedWindow($aliasWindowTitle, [uint32]$target.Id)
        $window -ne [IntPtr]::Zero
    }
    if (-not [SemanticOracle]::SameFile((Join-Path $package.InstallLocation 'SemanticAliasApp.exe'), [SemanticOracle]::ProcessImage($target.Handle)) -or
        -not [SemanticAliasPackage]::OwnsPackageIdentity($target.Handle,$aumid,$package.PackageFullName)) {
        throw 'Activated process is not the exact installed fixture package'
    }
    $receipt.native_process_package_identity = $true
    [void][SemanticOracle]::SetForegroundWindow($window)
    Wait-ForAlias 'interactive fixture foreground' 3500 { [SemanticOracle]::GetForegroundWindow() -eq $window }
    $script:independent = Fixture-ChildPath
    $script:nonce = [uint32](Get-Random -Minimum 1000000 -Maximum 2000000000)
    $env:CLICKLESS_SEMANTIC_TEST_INPUT = "$($window.ToInt64()):$nonce"
    $script:daemon = Start-Process -FilePath $Executable -ArgumentList @('--no-tray','--config',('"' + $config + '"')) -PassThru
    Wait-ForAlias 'daemon grid overlay created' 10000 {
        [SemanticOracle]::OwnsWindow('Clickless grid overlay',[uint32]$daemon.Id)
    }
    [void][SemanticOracle]::SetForegroundWindow($window)
    Wait-ForAlias 'prepared semantic worker' 5000 {
        (Test-Path -LiteralPath $log) -and (Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared' -Quiet)
    }
}
function Close-FixtureSession {
    if ($daemon) {
        if (-not $daemon.HasExited) {
            Stop-Process -InputObject $daemon -Force
            if (-not $daemon.WaitForExit(4000)) { throw 'Fixture daemon did not stop' }
        }
        $daemon.Dispose()
        $script:daemon = $null
    }
    if ($target) {
        if (-not $target.HasExited) {
            [void]$target.CloseMainWindow()
            if (-not $target.WaitForExit(3000)) {
                Stop-Process -InputObject $target -Force
                if (-not $target.WaitForExit(4000)) { throw 'Packaged fixture process did not stop' }
            }
        }
        $target.Dispose()
        $script:target = $null
    }
    $script:window = [IntPtr]::Zero
}
function Open-Baseline {
    $rootBounds = [SemanticOracle]::OwnedBounds($window,[uint32]$target.Id)
    [void][SemanticOracle]::SetCursorPos($rootBounds.Left + 28,$rootBounds.Top + 55)
    $script:positionBeforeAction = [SemanticOracle]::Cursor()
    if ($positionBeforeAction.X -eq $independent.X -and $positionBeforeAction.Y -eq $independent.Y) {
        throw 'Initial cursor must be separate from the observed target'
    }
    $before = Presented-BadgeFrames
    Send-AliasKey 0x77
    Wait-ForAlias 'real regular semantic board' 3000 {
        Assert-AliasForeground
        (Alias-OverlayVisible) -and (Presented-BadgeFrames) -gt $before
    }
    Assert-NoMove
}
function Assert-NoMove {
    $actual = [SemanticOracle]::Cursor()
    if ($actual.X -ne $positionBeforeAction.X -or $actual.Y -ne $positionBeforeAction.Y) { throw 'Unexpected pointer movement' }
    Assert-AliasForeground
}
function Open-Saved([string]$label) {
    Open-Baseline
    $before = Presented-BadgeFrames
    $savedBefore = Saved-AliasReplies
    Send-AliasKey 0x7a
    Wait-ForAlias 'new saved-label reply and exactly one painted owned alias' 2400 {
        (Presented-BadgeFrames) -gt $before -and (Saved-AliasReplies) -gt $savedBefore -and (Test-PaintedAlias $label)
    }
    Assert-NoMove
}
# Learn the intended direct siblings only from the quiet, unmodified app
# by the same independently attested root/route as the original pointer
# oracle. After the test mutates the route, enumerate the parent's live
# control-view children and correlate the *same* two controls by RuntimeId.
# Accessible names can be missing or repeated on WPF peers and never select
# the controls. RuntimeIds stay in this fixture's memory, never in receipts.
function Read-AliasFixtureChildren($parent) {
    Assert-AliasForeground
    if (-not $parent -or $parent.Current.ProcessId -ne $target.Id) { throw 'Wrong native alias parent owner' }
    $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
    $child = $walker.GetFirstChild($parent)
    for ($count=0; $child; $count++) {
        if ($count -ge 32) { throw 'Unexpected number of synthetic control-view siblings' }
        $current = $child.Current
        [pscustomobject]@{ Id=$current.AutomationId; RuntimeId=($child.GetRuntimeId() -join ',');
            Rect=$current.BoundingRectangle; Parent=$walker.GetParent($child); Owner=$current.ProcessId;
            IsButton=($current.ControlType -eq [System.Windows.Automation.ControlType]::Button);
            Eligible=($current.IsEnabled -and -not $current.IsOffscreen -and -not $current.BoundingRectangle.IsEmpty) }
        $child = $walker.GetNextSibling($child)
    }
    Assert-AliasForeground
}
function Assert-AliasFixtureButton($row, $parent) {
    if (-not $row.RuntimeId -or $row.Owner -ne $target.Id -or
        -not $row.IsButton -or -not $row.Eligible -or
        -not $row.Parent -or -not $row.Parent.Equals($parent)) {
        throw 'Synthetic alias control is not an eligible owned direct child'
    }
}
function Capture-AliasFixtureTopology {
    Assert-AliasForeground
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
    if ($root.Current.ProcessId -ne $target.Id -or $root.Current.AutomationId -cne 'ClicklessAliasWindow') {
        throw 'Wrong root while independently observing alias siblings'
    }
    $targetId = 'ClicklessAliasTarget'
    $decoyId = 'ClicklessAliasDecoy'
    $condition = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $targetId)
    $primary = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
    if (-not $primary) { throw 'Quiet synthetic alias route is missing before mutation' }
    $parent = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($primary)
    $rows = @(Read-AliasFixtureChildren $parent)
    $primaryRows = @($rows | Where-Object Id -CEQ $targetId)
    $decoyRows = @($rows | Where-Object Id -CEQ $decoyId)
    if ($primaryRows.Count -ne 1 -or $decoyRows.Count -ne 1) {
        throw "Quiet fixture needs exactly one primary and decoy sibling (observed $($primaryRows.Count)/$($decoyRows.Count))"
    }
    $pair = @($primaryRows[0],$decoyRows[0])
    foreach ($row in $pair) { Assert-AliasFixtureButton $row $parent }
    $quietPoint = [System.Windows.Point]::new([double]$independent.X,[double]$independent.Y)
    if ($pair[0].RuntimeId -cne ($primary.GetRuntimeId() -join ',') -or
        $pair[0].RuntimeId -ceq $pair[1].RuntimeId -or
        $pair[0].Rect.IntersectsWith($pair[1].Rect) -or -not $pair[0].Rect.Contains($quietPoint)) {
        throw 'Quiet controls do not match the exact independent point and two distinct live identities'
    }
    [pscustomobject]@{ Parent=$parent; Pair=$pair }
}
function Test-AliasFixtureMutation($original, [string]$primaryId, [string]$decoyId) {
    $rows = @(Read-AliasFixtureChildren $original.Parent)
    $ids = @($primaryId, $decoyId)
    $observedIdTuple = $true
    for ($i=0; $i -lt 2; $i++) {
        $prior = $original.Pair[$i]
        $found = @($rows | Where-Object RuntimeId -CEQ $prior.RuntimeId)
        if ($found.Count -ne 1) { throw "Mutation replaced or duplicated the runtime witness for sibling $i" }
        $row = $found[0]
        Assert-AliasFixtureButton $row $original.Parent
        if (-not $row.Rect.Equals($prior.Rect)) { throw "Mutation moved the native rectangle for sibling $i" }
        if ($row.Id -cne $ids[$i]) { $observedIdTuple = $false }
    }
    # Corroborate the ambiguity/absence against the *whole* sibling set;
    # finding the original two rows alone must not hide another matching ID.
    $expectedMatches = @($ids | Where-Object { $_ -ceq 'ClicklessAliasTarget' }).Count
    $actualMatches = @($rows | Where-Object Id -CEQ 'ClicklessAliasTarget').Count
    $observedIdTuple -and $actualMatches -eq $expectedMatches
}
function Prepared-AliasWorkers {
    @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared').Count
}
function Assert-AliasMutationFailsClosed([uint32]$variant, [string]$kind, [string]$primaryId, [string]$decoyId) {
    $receipt.stage = "capture exact original native topology before $kind"
    $original = Capture-AliasFixtureTopology
    $ruleBefore = (Get-FileHash -LiteralPath $aliasFile -Algorithm SHA256).Hash
    Open-Saved 'h'
    [SemanticAliasPackage]::ChangeFixtureRoute($window, [uint32]$target.Id, $variant)
    Wait-ForAlias "native $kind on the same painted scope" 1200 {
        Test-AliasFixtureMutation $original $primaryId $decoyId
    }
    if (-not (Test-PaintedAlias 'h')) { throw 'Alias was not still painted after the controlled mutation' }
    Assert-NoMove
    $stale = 'semantic session cancelled: Stale native selection'
    $before = @(Select-String -LiteralPath $log -SimpleMatch $stale).Count
    $prepared = Prepared-AliasWorkers
    Send-AliasKey 0x48
    # Allow the passive two-second unavailable notice to expire without
    # changing the product's much shorter native action budget.
    Wait-ForAlias "pre-mutation label rejected on $kind" 3000 {
        Assert-NoMove
        -not (Alias-OverlayVisible) -and @(Select-String -LiteralPath $log -SimpleMatch $stale).Count -gt $before
    }
    Assert-NoMove
    Wait-ForAlias "worker recovered after $kind selection" 4500 { (Prepared-AliasWorkers) -gt $prepared }
    Open-Baseline
    $observed = [ordered]@{
        kind = $kind
        transport = $null
        saved_rule_sha256_before = $ruleBefore
        saved_rule_sha256_after = $null
        saved_rule_bytes_preserved = $false
    }
    $receipt.route_mutations += $observed
    Send-AliasKey 0x7a
    try {
        Wait-ForAlias "fresh snapshot cannot offer $kind route" 4500 {
            Assert-NoMove
            $state = Get-SemanticAliasOpenEvidence (Get-Content -LiteralPath $log -Raw)
            if (-not $state) { return $false }
            $observed.transport = $state
            if ($state.successful -gt 0) { throw 'Mutated route received a successful reply in the current activation' }
            -not (Alias-OverlayVisible) -and $state.exact_refusal
        }
    } finally {
        # A successful prior board, an unproved refusal, and a byte change
        # are independent observations, including on the failure receipt.
        $observed.saved_rule_sha256_after = (Get-FileHash -LiteralPath $aliasFile -Algorithm SHA256).Hash
        $observed.saved_rule_bytes_preserved = ($observed.saved_rule_sha256_after -ceq $ruleBefore)
    }
    if (-not $observed.saved_rule_bytes_preserved) { throw 'Mutated route changed the saved rule bytes' }
    Assert-NoMove
    [SemanticAliasPackage]::ChangeFixtureRoute($window, [uint32]$target.Id, 0)
    Wait-ForAlias "native original route restored after $kind" 1200 {
        Test-AliasFixtureMutation $original 'ClicklessAliasTarget' 'ClicklessAliasDecoy'
    }
    Assert-NoMove
}

function Use-Saved([string]$label) {
    $before = @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared').Count
    Send-AliasKey ([byte][char]($label.ToUpperInvariant()))
    Wait-ForAlias 'one exact pointer move' 2400 {
        $point = [SemanticOracle]::Cursor()
        -not (Alias-OverlayVisible) -and $point.X -eq $independent.X -and $point.Y -eq $independent.Y
    }
    Assert-AliasForeground
    Wait-ForAlias 'fresh worker after saved selection' 4500 {
        @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared').Count -gt $before
    }
}

try {
    $sdkRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $sdk = Get-ChildItem -LiteralPath $sdkRoot -Directory |
        Where-Object { $_.Name -match '^10\.\d+\.\d+\.\d+$' -and
            (Test-Path -LiteralPath (Join-Path $_.FullName 'x64\makeappx.exe')) -and
            (Test-Path -LiteralPath (Join-Path $_.FullName 'x64\signtool.exe')) } |
        Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
    if (-not $sdk) { throw 'No installed SDK with both MakeAppx and SignTool' }
    $framework = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
    $refs = @('WPF\PresentationCore.dll','WPF\PresentationFramework.dll','WPF\WindowsBase.dll','System.Xaml.dll')
    $compileArgs = @('/nologo','/target:winexe','/platform:x64','/langversion:5',('/out:' + (Join-Path $layout 'SemanticAliasApp.exe')))
    $compileArgs += $refs | ForEach-Object { '/reference:' + (Join-Path $framework $_) }
    $compileArgs += Join-Path $PSScriptRoot 'semantic-alias-app.cs'
    & (Join-Path $framework 'csc.exe') @compileArgs
    if ($LASTEXITCODE -ne 0) { throw 'Packaged WPF fixture compilation failed' }
    [IO.File]::WriteAllText((Join-Path $layout 'AppxManifest.xml'),(New-AliasPackageManifest $name $publisher))
    foreach ($icon in @(@('StoreLogo.png',50),@('Logo150.png',150),@('Logo44.png',44))) {
        $bitmap = [Drawing.Bitmap]::new([int]$icon[1],[int]$icon[1])
        $g = [Drawing.Graphics]::FromImage($bitmap)
        try { $g.Clear([Drawing.Color]::DarkSlateBlue); $bitmap.Save((Join-Path $assets $icon[0]),[Drawing.Imaging.ImageFormat]::Png) }
        finally { $g.Dispose(); $bitmap.Dispose() }
    }
    & (Join-Path $sdk.FullName 'x64\makeappx.exe') pack /d $layout /p $packageFile /o
    if ($LASTEXITCODE -ne 0) { throw 'Real MSIX fixture packaging failed' }
    $receipt.stage = 'sign-and-install-owned-fixture'
    $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject $publisher -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddHours(3)
    if ($certificate.Thumbprint -cnotmatch '^[0-9A-F]{40}$' -or $certificate.Subject -cne $publisher) { throw 'Unexpected fixture certificate' }
    $trusted = 'Cert:\LocalMachine\TrustedPeople\' + $certificate.Thumbprint
    if (Test-Path -LiteralPath $trusted) { $trusted = $null; throw 'Refuse to reuse existing machine trust' }
    $public = Join-Path $directory 'fixture.cer'
    [void](Export-Certificate -Cert $certificate -FilePath $public)
    [void](Import-Certificate -FilePath $public -CertStoreLocation Cert:\LocalMachine\TrustedPeople)
    & (Join-Path $sdk.FullName 'x64\signtool.exe') sign /fd SHA256 /s My /sha1 $certificate.Thumbprint $packageFile
    if ($LASTEXITCODE -ne 0) { throw 'MSIX fixture signing failed' }
    & (Join-Path $sdk.FullName 'x64\signtool.exe') verify /pa $packageFile
    if ($LASTEXITCODE -ne 0) { throw 'MSIX fixture signature did not verify' }
    Add-AppxPackage -Path $packageFile
    $package = Get-AppxPackage -Name $name
    if (-not $package -or $package.Name -cne $name -or $package.Publisher -cne $publisher -or
        $package.PackageFamilyName -cnotmatch '^[A-Za-z0-9._-]+$') { throw 'Installed fixture package identity does not match' }
    $aumid = $package.PackageFamilyName + '!Alias'
    $receipt.native_package = $true
    $env:LOCALAPPDATA = $local
    $env:CLICKLESS_SEMANTIC_HOTKEY = $null
    $env:CLICKLESS_SEMANTIC_TEST_FAULT_FILE = $null
    $env:CLICKLESS_NO_DIALOG = '1'
    [IO.File]::WriteAllText($config,'semantic_hotkey = "F8"')
    $log = Join-Path $aliasDir 'clickless.log'
    Start-FixtureSession
    $priorProcess = $target.Id
    $priorStart = $target.StartTime
    Write-AliasRule 'g' $package.PackageFullName
    Open-Saved 'g'
    Use-Saved 'g'
    $receipt.first_session = $true
    Close-FixtureSession

    Move-Item -LiteralPath $log -Destination (Join-Path $directory 'first-daemon.log')
    Start-FixtureSession
    if ($target.Id -eq $priorProcess -or $target.StartTime -le $priorStart) { throw 'Alias relaunch did not get a new owned process' }
    $receipt.relaunched_new_process = $true
    # Keep the first process's bytes unmodified to test real persistence.
    Open-Saved 'g'
    Use-Saved 'g'
    $receipt.second_session = $true

    Open-Saved 'g'
    Write-AliasRule 'h' $package.PackageFullName
    $staleBefore = @(Select-String -LiteralPath $log -SimpleMatch 'semantic session cancelled: Stale native selection').Count
    $preparedBefore = @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared').Count
    Send-AliasKey 0x47
    Wait-ForAlias 'observed stale edit rejection' 2500 {
        -not (Alias-OverlayVisible) -and
            @(Select-String -LiteralPath $log -SimpleMatch 'semantic session cancelled: Stale native selection').Count -gt $staleBefore
    }
    Assert-NoMove
    $receipt.stale_edit_rejected = $true
    Wait-ForAlias 'fresh worker after stale rule' 4500 {
        @(Select-String -LiteralPath $log -SimpleMatch 'semantic fixture: worker prepared').Count -gt $preparedBefore
    }
    Open-Saved 'h'
    Use-Saved 'h'
    $receipt.fresh_edit_used = $true

    Assert-AliasMutationFailsClosed 1 'duplicated sibling ID' 'ClicklessAliasTarget' 'ClicklessAliasTarget'
    $receipt.duplicate_sibling_live_rejected = $true
    $receipt.duplicate_sibling_not_offered = $true
    Assert-AliasMutationFailsClosed 2 'removed route ID' 'ClicklessAliasRenamed' 'ClicklessAliasDecoy'
    $receipt.missing_route_live_rejected = $true
    $receipt.missing_route_not_offered = $true
    Open-Saved 'h'
    Use-Saved 'h'
    $receipt.fresh_route_recovered = $true

    $wrongBuild = $package.PackageFullName.Replace('_1.0.0.0_', '_1.0.1.0_')
    if ($wrongBuild -ceq $package.PackageFullName) { throw 'Could not form wrong-build control' }
    Write-AliasRule 'g' $wrongBuild
    Open-Baseline
    $beforeDenial = @(Select-String -LiteralPath $log -SimpleMatch 'semantic session cancelled: Provider unavailable').Count
    Send-AliasKey 0x7a
    Wait-ForAlias 'wrong build never produces an actionable board' 2500 {
        -not (Alias-OverlayVisible) -and
            @(Select-String -LiteralPath $log -SimpleMatch 'semantic session cancelled: Provider unavailable').Count -gt $beforeDenial
    }
    Assert-NoMove
    $receipt.wrong_build_rejected = $true
    $receipt.zero_mouse_buttons = $true
    $receipt.stage = 'done'
} catch {
    # Capture only the owned synthetic button, never a desktop wide image
    # or raw application list, while the exact fixture remains foreground.
    if ($target -and $daemon -and -not $target.HasExited -and $independent -and
        [SemanticOracle]::GetForegroundWindow() -eq $window) {
        try {
            $image = Capture-OwnedAliasControl
            try { $image.Save((Join-Path $Evidence 'packaged-alias-owned-control.png'),[Drawing.Imaging.ImageFormat]::Png) }
            finally { $image.Dispose() }
        } catch { Write-Warning 'Owned alias evidence crop unavailable' }
    }
    if ($log -and (Test-Path -LiteralPath $log)) {
        $pattern = '^semantic (fixture: (worker prepared|activation accepted|labels presented|[0-9]+ layout candidates, [0-9]+ cached provider points, [0-9]+ deferred points)|worker stage: ipc_kind=[0-9]+ ipc_us=[0-9]+ success=(true|false)|session cancelled: (Provider unavailable|Stale native selection|No active discovery generation|Foreground window changed; discarded scan.))$'
        @(Select-String -LiteralPath $log -Pattern $pattern | Select-Object -Last 80 | ForEach-Object Line) |
            Set-Content -LiteralPath (Join-Path $Evidence 'packaged-alias-bounded.log')
    }
    throw
} finally {
    try {
        Close-FixtureSession
        if ($certificate -and $certificate.Thumbprint -cmatch '^[0-9A-F]{40}$') {
            # Query only the nonce-named synthetic package; do not remove
            # any app unless its registered name and publisher both match.
            $installed = Get-AppxPackage -Name $name
            if ($installed -and $installed.Name -ceq $name -and $installed.Publisher -ceq $publisher) {
                Remove-AppxPackage -Package $installed.PackageFullName
                if (Get-AppxPackage -Name $name) { throw 'Alias fixture package cleanup did not verify' }
            }
        }
    } finally {
        try {
            if ($trusted -and (Test-Path -LiteralPath $trusted)) {
                Remove-Item -LiteralPath $trusted -Force
                if (Test-Path -LiteralPath $trusted) { throw 'Alias fixture machine trust cleanup did not verify' }
            }
            if ($certificate -and $certificate.Thumbprint -cmatch '^[0-9A-F]{40}$') {
                $ownCert = 'Cert:\CurrentUser\My\' + $certificate.Thumbprint
                if (Test-Path -LiteralPath $ownCert) { Remove-Item -LiteralPath $ownCert -DeleteKey -Force }
                if (Test-Path -LiteralPath $ownCert) { throw 'Alias fixture signer cleanup did not verify' }
            }
            $receipt.cleanup = -not $daemon -and -not $target -and -not (Get-AppxPackage -Name $name)
            if (-not $receipt.cleanup) { throw 'Disposable fixture cleanup did not verify' }
            if ($receipt.stage -ceq 'done') { $receipt.outcome = 'pass' }
        } finally {
            foreach ($key in $oldEnv.Keys) { [Environment]::SetEnvironmentVariable($key,$oldEnv[$key],'Process') }
            [void][SemanticOracle]::SetCursorPos($pointer.X,$pointer.Y)
            [void][SemanticOracle]::SetThreadDpiAwarenessContext($originalDpi)
            $receipt | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $Evidence 'packaged-alias-result.json')
        }
    }
}

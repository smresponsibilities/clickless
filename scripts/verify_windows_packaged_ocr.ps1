param([Parameter(Mandatory)][string]$Executable)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This disposable certificate and package smoke is restricted to GitHub-hosted CI.'
}
$exe = (Resolve-Path -LiteralPath $Executable).Path
$identity = 'Clickless.OcrSmoke.' + [Guid]::NewGuid().ToString('N').Substring(0, 12)
$alias = "$identity.exe"
$subject = "CN=$identity"
$work = Join-Path $env:RUNNER_TEMP $identity
$layout = Join-Path $work 'layout'
$package = Join-Path $work 'fixture.msix'
$certificate = $null
$process = $null
$sdk = Get-ChildItem -Directory (Join-Path "${env:ProgramFiles(x86)}" 'Windows Kits\10\bin') |
    Where-Object {
        (Test-Path (Join-Path $_.FullName 'x64\makeappx.exe')) -and
        (Test-Path (Join-Path $_.FullName 'x64\signtool.exe'))
    } | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if (-not $sdk) { throw 'Windows SDK package and signing tools were not found' }
try {
    New-Item -ItemType Directory -Path $layout -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $layout 'Fixture.exe')
    # Gate on the same binary with no package. Exact output avoids a false pass
    # if process startup, package activation or a missing dependency failed.
    $negative = & $exe --check-offline-prerequisites 2>&1
    if ($LASTEXITCODE -ne 2 -or ($negative -join '') -ne 'Unavailable: the process does not have Windows package identity') {
        throw 'Standalone fixture did not refuse as expected'
    }
    Add-Type -AssemblyName System.Drawing
    foreach ($side in (44, 50, 150)) {
        $image = [Drawing.Bitmap]::new($side, $side)
        $brush = [Drawing.Graphics]::FromImage($image)
        try {
            $brush.Clear([Drawing.Color]::Navy)
            $image.Save((Join-Path $layout "Logo$side.png"), [Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $brush.Dispose()
            $image.Dispose()
        }
    }
    @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap5="http://schemas.microsoft.com/appx/manifest/uap/windows10/5"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap5 desktop4 rescap">
  <Identity Name="$identity" Publisher="$subject" Version="1.0.0.0" ProcessorArchitecture="x64" />
  <Properties><DisplayName>Clickless OCR CI Fixture</DisplayName><PublisherDisplayName>Clickless CI</PublisherDisplayName><Logo>Logo50.png</Logo></Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
  <Resources><Resource Language="en-us" /></Resources>
  <Applications>
    <Application Id="Fixture" Executable="Fixture.exe" EntryPoint="Windows.FullTrustApplication" desktop4:SupportsMultipleInstances="true">
      <uap:VisualElements DisplayName="Clickless OCR CI Fixture" Description="Synthetic OCR fixture only"
        BackgroundColor="transparent" Square150x150Logo="Logo150.png" Square44x44Logo="Logo44.png" />
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="Fixture.exe" EntryPoint="Windows.FullTrustApplication">
          <uap5:AppExecutionAlias desktop4:Subsystem="console"><uap5:ExecutionAlias Alias="$alias" /></uap5:AppExecutionAlias>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
"@ | Set-Content -LiteralPath (Join-Path $layout 'AppxManifest.xml') -Encoding utf8
    & (Join-Path $sdk.FullName 'x64\makeappx.exe') pack /d $layout /p $package
    if ($LASTEXITCODE -ne 0) { throw 'Test package creation failed' }
    $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject -CertStoreLocation Cert:\CurrentUser\My
    $cer = Join-Path $work 'fixture.cer'
    Export-Certificate -Cert $certificate -FilePath $cer | Out-Null
    Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
    & (Join-Path $sdk.FullName 'x64\signtool.exe') sign /fd SHA256 /sha1 $certificate.Thumbprint $package
    if ($LASTEXITCODE -ne 0) { throw 'Disposable test signing failed' }
    Add-AppxPackage -Path $package
    $entry = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\$alias"
    if (-not (Test-Path -LiteralPath $entry)) { throw 'Packaged execution alias was not registered' }
    $stdout = Join-Path $work 'stdout.log'
    $stderr = Join-Path $work 'stderr.log'
    $process = Start-Process -FilePath $entry -ArgumentList '--recognize-synthetic-fixture' -PassThru -NoNewWindow -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    if (-not $process.WaitForExit(30000)) { throw 'Packaged fixture timed out' }
    if ($process.ExitCode -ne 0 -or (Get-Content -LiteralPath $stdout -Raw).Trim() -ne 'Synthetic fixture recognized; no window capture was performed') {
        Get-Content -LiteralPath $stderr
        throw "Packaged fixture did not produce its positive receipt (exit $($process.ExitCode))"
    }
    Write-Output 'PASS: standalone refusal and actual MSIX-hosted synthetic recognition'
} finally {
    if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force }
    Get-AppxPackage -Name $identity | Remove-AppxPackage
    if ($certificate) {
        Remove-Item -LiteralPath "Cert:\LocalMachine\TrustedPeople\$($certificate.Thumbprint)" -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($certificate.Thumbprint)" -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
}

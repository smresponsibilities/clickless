$ErrorActionPreference = 'Stop'
if (-not [Environment]::Is64BitOperatingSystem -or $env:PROCESSOR_ARCHITEW6432 -eq 'ARM64' -or $env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {
    throw 'Clickless package supports Windows x64 only'
}
$tools = Split-Path -Parent $MyInvocation.MyCommand.Definition
$runtime = @(Get-AppxPackage -Name 'Microsoft.WindowsAppRuntime.2*' | Where-Object {
    $_.IsFramework -and $_.Architecture -eq 'X64'
})
if ($runtime.Count -eq 0) {
    $runtimeInstaller = Join-Path $env:TEMP ('clickless-runtime-' + [Guid]::NewGuid().ToString('N') + '.exe')
    try {
        Get-ChocolateyWebFile -PackageName 'clickless-runtime' -FileFullPath $runtimeInstaller -Url64bit 'https://aka.ms/windowsappsdk/2.7/2.7.0/windowsappruntimeinstall-x64.exe' -Checksum64 'ed1ac8aa9497473389a288017c7fc352c382ba8df6c08f36ddb5815bff283b2a' -ChecksumType64 'sha256'
        $signature = Get-AuthenticodeSignature -LiteralPath $runtimeInstaller
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'Microsoft Corporation') {
            throw 'Windows App Runtime installer signature is invalid'
        }
        Start-ChocolateyProcessAsAdmin -ExeToRun $runtimeInstaller -Statements '--quiet' -ValidExitCodes @(0)
    } finally {
        Remove-Item -LiteralPath $runtimeInstaller -Force -ErrorAction SilentlyContinue
    }
}
$runtime = @(Get-AppxPackage -Name 'Microsoft.WindowsAppRuntime.2*' | Where-Object {
    $_.IsFramework -and $_.Architecture -eq 'X64'
})
if ($runtime.Count -eq 0) { throw 'Windows App Runtime 2 x64 framework is not registered for the installing user' }
Install-ChocolateyZipPackage -PackageName 'clickless' -Url64bit 'https://github.com/smresponsibilities/clickless/releases/download/v0.1.3/Clickless-windows-x64.zip' -UnzipLocation $tools -Checksum64 '71cf24f6a8fb87317d49f4cdd2769e1f2169b71194679efe701663d39b9df1c1' -ChecksumType64 'sha256'
foreach ($name in @('clickless.exe','clicklessctl.exe','clickless-settings.exe')) {
    if (!(Test-Path -LiteralPath (Join-Path $tools $name) -PathType Leaf)) { throw "Missing $name" }
}
$actual = (& (Join-Path $tools 'clicklessctl.exe') --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $actual -ne 'clickless 0.1.3') { throw "Wrong installed version: $actual" }

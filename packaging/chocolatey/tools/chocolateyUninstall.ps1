$ErrorActionPreference = 'Stop'
$tools = Split-Path -Parent $MyInvocation.MyCommand.Definition
$prefix = (Resolve-Path -LiteralPath $tools).Path.TrimEnd('\') + '\'
$live = @(Get-Process -Name clickless,clickless-settings -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -and $_.Path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)
})
if ($live.Count -ne 0) { throw 'Quit Clickless and close its Settings before uninstalling or upgrading' }
# Shared Microsoft runtime and user configuration are intentionally retained.
Uninstall-ChocolateyZipPackage -PackageName 'clickless' -ZipFileName 'Clickless-windows-x64.zip'

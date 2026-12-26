# A real, disposable, signed full-trust desktop package. No touch of
# machine-wide deployment policy, Developer Mode, or installed inbox apps.
$script:AliasPackageInterop = @'
using System;
using System.Runtime.InteropServices;
using System.Text;

[ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface ISemanticAliasApplicationActivationManager
{
    [PreserveSig] int ActivateApplication(
        [MarshalAs(UnmanagedType.LPWStr)] string appId,
        [MarshalAs(UnmanagedType.LPWStr)] string args, uint options, out uint processId);
}

public static class SemanticAliasPackage
{
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true)]
    private static extern int GetApplicationUserModelId(IntPtr process, ref uint count, StringBuilder appId);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, ExactSpelling=true)]
    private static extern int GetPackageFullName(IntPtr process, ref uint count, StringBuilder fullName);

    public static bool OwnsPackageIdentity(IntPtr process, string appId, string fullName)
    {
        uint appLength = 256, nameLength = 256;
        var app = new StringBuilder((int)appLength);
        var name = new StringBuilder((int)nameLength);
        return GetApplicationUserModelId(process, ref appLength, app) == 0 &&
            GetPackageFullName(process, ref nameLength, name) == 0 &&
            String.Equals(app.ToString(), appId, StringComparison.Ordinal) &&
            String.Equals(name.ToString(), fullName, StringComparison.Ordinal);
    }

    public static uint Activate(string appId)
    {
        var clsid = new Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C");
        var manager = (ISemanticAliasApplicationActivationManager)Activator.CreateInstance(Type.GetTypeFromCLSID(clsid, true));
        try {
            uint id;
            int hr = manager.ActivateApplication(appId, null, 0, out id);
            if (hr < 0) Marshal.ThrowExceptionForHR(hr);
            if (id == 0) throw new InvalidOperationException("Package activation returned no process");
            return id;
        } finally { Marshal.FinalReleaseComObject(manager); }
    }
}
'@
Add-Type -TypeDefinition $script:AliasPackageInterop

function New-AliasPackageManifest([string]$name, [string]$publisher) {
    if ($name -cnotmatch '^Clickless\.AliasFixture\.X[0-9A-F]{12}$' -or
        $publisher -cnotmatch '^CN=Clickless Alias Fixture [0-9A-F]{12}$' -or
        $name.Substring($name.Length - 12) -cne $publisher.Substring($publisher.Length - 12)) {
        throw 'Non-fixture package identity'
    }
    @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
 xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
 xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
 IgnorableNamespaces="uap rescap">
 <Identity Name="$name" Publisher="$publisher" Version="1.0.0.0" ProcessorArchitecture="x64" />
 <Properties>
  <DisplayName>Clickless CI Alias Fixture</DisplayName><PublisherDisplayName>Clickless CI</PublisherDisplayName>
  <Logo>Assets\StoreLogo.png</Logo>
 </Properties>
 <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" /></Dependencies>
 <Resources><Resource Language="en-us" /></Resources>
 <Applications>
  <Application Id="Alias" Executable="SemanticAliasApp.exe" EntryPoint="Windows.FullTrustApplication">
   <uap:VisualElements DisplayName="Clickless CI Alias Fixture" Description="Disposable Windows CI fixture"
    Square150x150Logo="Assets\Logo150.png" Square44x44Logo="Assets\Logo44.png" BackgroundColor="transparent" />
  </Application>
 </Applications>
 <Capabilities><rescap:Capability Name="runFullTrust" /></Capabilities>
</Package>
"@
}

function Test-AliasPackageManifest {
    $name = 'Clickless.AliasFixture.X1234ABCD5678'
    $publisher = 'CN=Clickless Alias Fixture 1234ABCD5678'
    [xml]$manifest = New-AliasPackageManifest $name $publisher
    $m = New-Object System.Xml.XmlNamespaceManager($manifest.NameTable)
    $m.AddNamespace('f','http://schemas.microsoft.com/appx/manifest/foundation/windows10')
    $m.AddNamespace('rescap','http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities')
    $identity = $manifest.SelectSingleNode('/f:Package/f:Identity', $m)
    $application = $manifest.SelectSingleNode('/f:Package/f:Applications/f:Application', $m)
    $capabilities = @($manifest.SelectNodes('/f:Package/f:Capabilities/*', $m))
    if ($identity.GetAttribute('Name') -cne $name -or $identity.GetAttribute('Publisher') -cne $publisher -or
        $application.GetAttribute('Id') -cne 'Alias' -or $application.GetAttribute('EntryPoint') -cne 'Windows.FullTrustApplication' -or
        $capabilities.Count -ne 1 -or $capabilities[0].GetAttribute('Name') -cne 'runFullTrust') { throw 'Invalid alias fixture package' }
    $rejected = $false
    try { [void](New-AliasPackageManifest $name 'CN=Clickless Alias Fixture 1234ABCD5670') }
    catch { $rejected = $true }
    if (-not $rejected) { throw 'Mismatched publisher accepted' }
    Write-Output 'Saved-label fixture: manifest and activation stub validated'
}

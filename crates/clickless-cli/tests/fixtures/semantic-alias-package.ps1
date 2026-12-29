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

    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint owner);
    [DllImport("user32.dll", SetLastError=true)]
    private static extern IntPtr SendMessageTimeout(
        IntPtr hwnd, uint message, UIntPtr wParam, IntPtr lParam, uint flags, uint timeout, out UIntPtr result);

    public static void ChangeFixtureRoute(IntPtr hwnd, uint pid, uint variant)
    {
        uint owner;
        if (pid == 0 || variant > 2 || hwnd == IntPtr.Zero || GetForegroundWindow() != hwnd ||
            GetWindowThreadProcessId(hwnd, out owner) == 0 || owner != pid)
            throw new InvalidOperationException("Not the foreground synthetic packaged fixture");
        UIntPtr ack;
        if (SendMessageTimeout(hwnd, 0x8053, new UIntPtr(variant), IntPtr.Zero, 2, 1000, out ack) == IntPtr.Zero ||
            ack.ToUInt64() != 0x43A)
            throw new InvalidOperationException("Packaged provider did not acknowledge the fixture-only mutation");
    }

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

# Called only for captured pixels inside the exact owned fixture control.
# The four legitimate contained anchors mirror the rendering arrangement;
# duplicate candidate coordinates are deduplicated before decoding.
function Test-SemanticAliasBadgeAnchors($bitmap,[string]$expected) {
    if ($expected -cnotmatch '^[asdfghjkl]{1,3}$' -or $bitmap.Width -lt 64 -or $bitmap.Height -lt 36) { return $false }
    $hits = 0
    $tested = @{}
    foreach ($x0 in @(0,($bitmap.Width - 64))) {
        foreach ($y0 in @(0,($bitmap.Height - 36))) {
            foreach ($dx in -2..2) {
                foreach ($dy in -2..2) {
                    $x = $x0 + $dx
                    $y = $y0 + $dy
                    if ($x -lt 0 -or $y -lt 0 -or $x + 64 -gt $bitmap.Width -or $y + 36 -gt $bitmap.Height) { continue }
                    $key = "$x;$y"
                    if ($tested.ContainsKey($key)) { continue }
                    $tested[$key] = $true
                    if ((Read-SemanticPaintedBadge $bitmap $x $y) -ceq $expected) { $hits++ }
                }
            }
        }
    }
    return $hits -eq 1
}

function Test-SemanticAliasBadgeAnchorDecision {
    # Use the real enumeration without requiring GDI. The true pixel
    # decoder is independently tested by the existing native preflight.
    $bitmap = [pscustomobject]@{ Width = 200; Height = 65 }
    function Read-SemanticPaintedBadge($ignored, [int]$x, [int]$y) {
        if ($synthetic.Get_Item("$x;$y")) { return $synthetic.Get_Item("$x;$y") }
    }
    $synthetic = @{ '136;28' = 'g' }
    if (-not (Test-SemanticAliasBadgeAnchors $bitmap 'g')) { throw 'Alternate contained anchor rejected' }
    if (Test-SemanticAliasBadgeAnchors $bitmap 'h') { throw 'Unrelated glyph accepted' }
    $synthetic['1;2'] = 'g'
    if (Test-SemanticAliasBadgeAnchors $bitmap 'g') { throw 'Duplicate composed glyph accepted' }
    $synthetic = @{ '80;14' = 'g'; '-1;0' = 'g' }
    if (Test-SemanticAliasBadgeAnchors $bitmap 'g') { throw 'Off-anchor glyph accepted' }
    $synthetic = @{ '0;0' = 'g' }
    if (-not (Test-SemanticAliasBadgeAnchors ([pscustomobject]@{ Width=64; Height=36 }) 'g')) {
        throw 'Identical anchors should be counted once'
    }
    Write-Output 'Saved-label fixture: five bounded badge-anchor controls passed'
}

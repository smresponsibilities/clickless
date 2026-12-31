#Requires -Version 5.1
[CmdletBinding(DefaultParameterSetName='Capture')]
param(
    [Parameter(Mandatory=$true,ParameterSetName='Capture')][ValidateSet('diypets','clickless')][string]$App,
    [Parameter(Mandatory=$true,ParameterSetName='Capture')][string]$InstallDir,
    [Parameter(Mandatory=$true,ParameterSetName='Capture')][string]$OutputDir,
    [Parameter(Mandatory=$true,ParameterSetName='SelfTest')][switch]$SelfTest
)
$ErrorActionPreference = 'Stop'

function Test-InstalledProcess($Process, [int]$Session, [string]$Prefix) {
    if ($null -eq $Process -or $Process.SessionId -ne $Session) { return $false }
    # Get-Process resolves Path live. A just-exited process can lose its Path
    # between a truth test and StartsWith. Compare one observation only.
    $path = $Process.Path
    return $path -is [string] -and $path.StartsWith($Prefix,[StringComparison]::OrdinalIgnoreCase)
}

if ($SelfTest) {
    $fixtureSession = 12
    $fixtureRoot = 'C:\Fixture\Clickless\'
    $cases = @(
        @{ name='same root, case-insensitive'; session=12; path='c:\fixture\clickless\clickless-settings.exe'; accepted=$true },
        @{ name='different session'; session=13; path='C:\Fixture\Clickless\clickless-settings.exe'; accepted=$false },
        @{ name='unavailable path'; session=12; path=$null; accepted=$false },
        @{ name='empty path'; session=12; path=''; accepted=$false },
        @{ name='similarly prefixed sibling'; session=12; path='C:\Fixture\Clickless-dev\clickless-settings.exe'; accepted=$false },
        @{ name='different installation'; session=12; path='C:\Other\Clickless\clickless-settings.exe'; accepted=$false }
    )
    foreach ($case in $cases) {
        $candidate = [pscustomobject]@{SessionId=$case.session;Path=$case.path}
        if ((Test-InstalledProcess $candidate $fixtureSession $fixtureRoot) -ne $case.accepted) {
            throw "Process ownership regression: $($case.name)"
        }
    }
    if (Test-InstalledProcess $null $fixtureSession $fixtureRoot) { throw 'Missing process was accepted' }
    $disappears = [pscustomobject]@{SessionId=$fixtureSession;PathReads=0}
    $disappears | Add-Member -MemberType ScriptProperty -Name Path -Value {
        $this.PathReads++
        if ($this.PathReads -eq 1) { return 'C:\Fixture\Clickless\clickless-settings.exe' }
        return $null
    }
    if (-not (Test-InstalledProcess $disappears $fixtureSession $fixtureRoot) -or $disappears.PathReads -ne 1) {
        throw 'The ownership predicate must use one live path observation'
    }
    if ((Test-InstalledProcess $disappears $fixtureSession $fixtureRoot) -or $disappears.PathReads -ne 2) {
        throw 'A subsequent missing path must not match a cached process'
    }
    Write-Output 'Installed-process predicate: nine ownership and transient-path checks passed.'
    if ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT) {
        $self = Get-Process -Id $PID -ErrorAction Stop
        $expected = [System.Diagnostics.Process]::GetCurrentProcess()
        try {
            $realRoot = [IO.Path]::GetDirectoryName($expected.MainModule.FileName).TrimEnd('\') + '\'
            if (-not (Test-InstalledProcess $self $expected.SessionId $realRoot) -or
                (Test-InstalledProcess $self $expected.SessionId ($realRoot + 'fixture-nonmatch\'))) {
                throw 'Real Windows process did not obey exact installation-root ownership'
            }
        } finally {
            $expected.Dispose()
            $self.Dispose()
        }
        Write-Output 'Real Windows process: correct root accepted, unrelated root denied.'
    }
    return
}
$InstallDir = (Resolve-Path -LiteralPath $InstallDir).Path
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$OutputDir = (Resolve-Path -LiteralPath $OutputDir).Path
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Drawing;
public static class DesktopEvidence {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    public class Window { public long Handle; public uint Pid; public string Title; public string ClassName; public int X,Y,Width,Height; }
    private delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] private static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] private static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetWindowText(IntPtr h, StringBuilder b, int n);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetClassName(IntPtr h, StringBuilder b, int n);
    [DllImport("user32.dll")] private static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] private static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll")] private static extern bool CloseDesktop(IntPtr h);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("dwmapi.dll")] private static extern int DwmGetWindowAttribute(IntPtr h, int attr, out int val, int len);
    public static bool Interactive() {
        SetProcessDPIAware();
        IntPtr desktop=OpenInputDesktop(0,false,1);
        if(desktop==IntPtr.Zero) return false;
        CloseDesktop(desktop); return true;
    }
    public static void Focus(long h) { SetForegroundWindow(new IntPtr(h)); }
    public static Window[] Visible() {
        var result=new List<Window>();
        EnumWindows(delegate(IntPtr h,IntPtr l) {
            if(!IsWindowVisible(h)||IsIconic(h)) return true;
            int cloaked; if(DwmGetWindowAttribute(h,14,out cloaked,4)==0 && cloaked!=0) return true;
            RECT r; if(!GetWindowRect(h,out r)||r.Right-r.Left<16||r.Bottom-r.Top<16) return true;
            uint pid; GetWindowThreadProcessId(h,out pid);
            var title=new StringBuilder(512); var cls=new StringBuilder(256);
            GetWindowText(h,title,title.Capacity); GetClassName(h,cls,cls.Capacity);
            result.Add(new Window { Handle=h.ToInt64(), Pid=pid, Title=title.ToString(),
                ClassName=cls.ToString(), X=r.Left,Y=r.Top,Width=r.Right-r.Left,Height=r.Bottom-r.Top });
            return true;
        },IntPtr.Zero);
        return result.ToArray();
    }
    [DllImport("user32.dll", SetLastError=true)] private static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] private static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll", SetLastError=true)] private static extern bool BitBlt(IntPtr dest,int x,int y,int w,int h,IntPtr source,int sx,int sy,uint operation);
    public static Bitmap Capture(Rectangle screen) {
        // Use the native raster operation: CopyFromScreen rejects combined enum values.
        // CAPTUREBLT includes DIYPets' layered windows. 24bpp avoids undefined GDI alpha.
        var b=new Bitmap(screen.Width,screen.Height,System.Drawing.Imaging.PixelFormat.Format24bppRgb);
        try {
            IntPtr source=GetDC(IntPtr.Zero);
            if(source==IntPtr.Zero) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            try {
                using(var g=Graphics.FromImage(b)) {
                    IntPtr dest=g.GetHdc();
                    try {
                        if(!BitBlt(dest,0,0,screen.Width,screen.Height,source,screen.X,screen.Y,0x40CC0020u))
                            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
                    } finally { g.ReleaseHdc(dest); }
                }
            } finally { ReleaseDC(IntPtr.Zero,source); }
            return b;
        } catch { b.Dispose(); throw; }
    }
    public static int Changed(Bitmap before, Bitmap after, Rectangle region) {
        int changed=0;
        for(int y=region.Top;y<region.Bottom;y+=2)
        for(int x=region.Left;x<region.Right;x+=2) {
            Color a=before.GetPixel(x,y), b=after.GetPixel(x,y);
            if(Math.Abs(a.R-b.R)+Math.Abs(a.G-b.G)+Math.Abs(a.B-b.B)>36) changed++;
        }
        return changed;
    }
}
'@
$session = [System.Diagnostics.Process]::GetCurrentProcess().SessionId
if ($session -eq 0 -or -not [DesktopEvidence]::Interactive()) {
    throw "No interactive Windows desktop available (session $session). Screenshot acceptance cannot pass."
}
$screen = [System.Windows.Forms.SystemInformation]::VirtualScreen
if ($screen.Width -lt 640 -or $screen.Height -lt 480) { throw "Desktop is too small for visual acceptance: $screen" }
$prefix = $InstallDir.TrimEnd('\') + '\'
$names = if ($App -eq 'diypets') { @('diypets','diypets-settings','diypets-creator') } else { @('clickless','clickless-settings') }
function Get-InstalledProcesses {
    @(Get-Process -Name $names -ErrorAction SilentlyContinue | Where-Object {
        Test-InstalledProcess $_ $session $prefix
    })
}
$startedProcesses = New-Object 'System.Collections.Generic.List[System.Diagnostics.Process]'
function Get-ExitStatus([System.Diagnostics.Process]$Process) {
    try {
        $Process.WaitForExit()
        $code = $Process.ExitCode
        if ($null -ne $code) { return "$code" }
    } catch { Write-Warning "Could not recover process exit status: $_" }
    return 'unavailable (see captured stderr)'
}
function Start-Installed([string]$Name, [string[]]$Arguments = @()) {
    $exe = Join-Path $InstallDir "$Name.exe"
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing installed binary $exe" }
    $params = @{FilePath=$exe;WorkingDirectory=$env:RUNNER_TEMP;PassThru=$true;
        RedirectStandardOutput=(Join-Path $OutputDir "$Name-stdout.txt");
        RedirectStandardError=(Join-Path $OutputDir "$Name-stderr.txt")}
    if ($Arguments.Count -gt 0) { $params.ArgumentList=$Arguments }
    $p = Start-Process @params
    # Cache the process handle before a rapidly exiting GUI can lose its exit status.
    try { $null = $p.Handle } catch { Write-Warning "Process handle unavailable for $Name (PID $($p.Id)): $_" }
    $startedProcesses.Add($p)
    Write-Host "Launched installed $Name (PID $($p.Id))"
    return $p
}
$records = New-Object 'System.Collections.Generic.List[object]'
function Save-WindowEvidence([string]$Label,[string]$TitlePattern,[System.Drawing.Bitmap]$Baseline,[bool]$Focus=$true,[string]$OwnerName='') {
    $deadline = [DateTime]::UtcNow.AddSeconds(45)
    do {
        $owned = @(Get-InstalledProcesses | Where-Object { -not $OwnerName -or $_.ProcessName -eq $OwnerName })
        $ids = @($owned | ForEach-Object { $_.Id })
        $windows = @([DesktopEvidence]::Visible() | Where-Object {
            $_.Pid -in $ids -and $_.Title -match $TitlePattern -and $_.ClassName -ne '#32770'
        } | Sort-Object -Property @{Expression={$_.Width * $_.Height};Descending=$true})
        foreach ($w in $windows) {
            if ($Focus) { [DesktopEvidence]::Focus($w.Handle); Start-Sleep -Milliseconds 350 }
            $rect = New-Object System.Drawing.Rectangle($w.X,$w.Y,$w.Width,$w.Height)
            $visible = [System.Drawing.Rectangle]::Intersect($screen,$rect)
            if ($visible.Width -lt 16 -or $visible.Height -lt 16) { continue }
            $region = New-Object System.Drawing.Rectangle(($visible.X-$screen.X),($visible.Y-$screen.Y),$visible.Width,$visible.Height)
            $shot = [DesktopEvidence]::Capture($screen)
            try {
                $changed = [DesktopEvidence]::Changed($Baseline,$shot,$region)
                if ($changed -lt 12) { continue }
                $shot.Save((Join-Path $OutputDir "$Label-desktop.png"),[System.Drawing.Imaging.ImageFormat]::Png)
                $crop = $shot.Clone($region,[System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
                try { $crop.Save((Join-Path $OutputDir "$Label-window.png"),[System.Drawing.Imaging.ImageFormat]::Png) } finally { $crop.Dispose() }
                $records.Add([pscustomobject]@{ label=$Label; pid=$w.Pid; title=$w.Title; class=$w.ClassName; bounds=@($w.X,$w.Y,$w.Width,$w.Height); changedSamplePixels=$changed; session=$session; screenshot="$Label-desktop.png" })
                Write-Host "Captured $Label ($($w.Title), PID $($w.Pid), $changed changed samples)"
                return
            } finally { $shot.Dispose() }
        }
        Start-Sleep -Milliseconds 700
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "No visible rendered app-owned window for $Label within 45 seconds"
}
function Save-Baseline { [DesktopEvidence]::Capture($screen) }
function Close-Installed([string]$Name) {
    Get-InstalledProcesses | Where-Object ProcessName -eq $Name | ForEach-Object {
        $p = $_
        if ($p.CloseMainWindow()) { [void]$p.WaitForExit(4000) }
        if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    }
}
try {
    if (@(Get-InstalledProcesses).Count -ne 0) { throw 'Installed app is already running before acceptance' }
    $baseline = Save-Baseline
    try {
        if ($App -eq 'diypets') {
            $main = Start-Installed 'diypets'
            Save-WindowEvidence '01-pet' '^diypets - ' $baseline $false 'diypets'
            $main.Refresh()
            if ($main.HasExited) { throw 'Pet process exited after launch' }
            $settingsBaseline = Save-Baseline
            try {
                $settings = Start-Installed 'diypets-settings'
                Save-WindowEvidence '02-settings' '^DIYPets Settings' $settingsBaseline $true 'diypets-settings'
            } finally { $settingsBaseline.Dispose() }
            Close-Installed 'diypets-settings'
            $creatorBaseline = Save-Baseline
            try {
                $creator = Start-Installed 'diypets-creator'
                Save-WindowEvidence '03-creator' '^DIYPets Studio' $creatorBaseline $true 'diypets-creator'
            } finally { $creatorBaseline.Dispose() }
        } else {
            $main = Start-Installed 'clickless'
            Start-Sleep -Seconds 5
            $main.Refresh()
            if ($main.HasExited) { throw "Clickless runtime exited: $(Get-ExitStatus $main)" }
            $existing = @(Get-InstalledProcesses | Where-Object ProcessName -eq 'clickless-settings')
            if ($existing.Count -eq 0) {
                $settings = Start-Installed 'clickless-settings' @('--gpui')
            }
            Save-WindowEvidence '01-clickless' 'Clickless' $baseline $true 'clickless-settings'
            $main.Refresh()
            if ($main.HasExited) { throw 'Clickless runtime exited while UI was open' }
        }
    } finally { $baseline.Dispose() }
} catch {
    $originalError = $_
    $originalError | Out-String | Set-Content -LiteralPath (Join-Path $OutputDir 'failure.txt') -Encoding UTF8
    try {
        $failure = [DesktopEvidence]::Capture($screen)
        try { $failure.Save((Join-Path $OutputDir 'failure-desktop.png'),[System.Drawing.Imaging.ImageFormat]::Png) } finally { $failure.Dispose() }
    } catch { Write-Warning "Failure screenshot unavailable: $_" }
    try {
        [DesktopEvidence]::Visible() | Where-Object { $_.Pid -in @(Get-InstalledProcesses | ForEach-Object Id) } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $OutputDir 'failure-windows.json')
    } catch { Write-Warning "Window diagnostics unavailable: $_" }
    throw $originalError
} finally {
    [pscustomobject]@{ app=$App; commit=$env:GITHUB_SHA; run=$env:GITHUB_RUN_ID; session=$session; display=@($screen.X,$screen.Y,$screen.Width,$screen.Height); captures=@($records.ToArray()) } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDir 'desktop-evidence.json') -Encoding UTF8
    foreach ($name in $names) { Close-Installed $name }
    foreach ($process in $startedProcesses) { $process.Dispose() }
    foreach ($name in $names) {
        $errPath = Join-Path $OutputDir "$name-stderr.txt"
        if ((Test-Path -LiteralPath $errPath) -and (Get-Item -LiteralPath $errPath).Length -gt 0) {
            Write-Host "=== $name stderr (last 30 lines) ==="
            Get-Content -LiteralPath $errPath -Tail 30 | Write-Host
        }
    }
}

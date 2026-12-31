Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SemanticOracle {
    [StructLayout(LayoutKind.Sequential)]
    private struct FILE_INFORMATION {
        public uint Attributes;
        public System.Runtime.InteropServices.ComTypes.FILETIME Creation, Access, Write;
        public uint Volume, SizeHigh, SizeLow, Links, IndexHigh, IndexLow;
    }
    [DllImport("kernel32.dll", SetLastError=true)]
    private static extern bool GetFileInformationByHandle(Microsoft.Win32.SafeHandles.SafeFileHandle handle, out FILE_INFORMATION information);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern bool QueryFullProcessImageName(IntPtr process, uint flags, System.Text.StringBuilder name, ref uint size);
    public static string ProcessImage(IntPtr process) {
        var name = new System.Text.StringBuilder(32768);
        uint size = (uint)name.Capacity;
        if (!QueryFullProcessImageName(process, 0, name, ref size))
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        return name.ToString();
    }
    private static FILE_INFORMATION FileIdentity(System.IO.FileStream file) {
        FILE_INFORMATION info;
        if (!GetFileInformationByHandle(file.SafeFileHandle, out info))
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        if (info.IndexHigh == 0 && info.IndexLow == 0)
            throw new InvalidOperationException("File identity unavailable");
        return info;
    }
    public static bool SameFile(string expected, string actual) {
        // Resolve DOS short names, case, junctions and symlink aliases through
        // the opened file identity. Two copies with equal bytes are not equal.
        var share = System.IO.FileShare.ReadWrite | System.IO.FileShare.Delete;
        using (var a = System.IO.File.Open(expected, System.IO.FileMode.Open, System.IO.FileAccess.Read, share))
        using (var b = System.IO.File.Open(actual, System.IO.FileMode.Open, System.IO.FileAccess.Read, share)) {
            var x = FileIdentity(a);
            var y = FileIdentity(b);
            return x.Volume == y.Volume && x.IndexHigh == y.IndexHigh && x.IndexLow == y.IndexLow;
        }
    }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll", SetLastError=true)] private static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] private static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
    public static uint OwnedWindowDpi(IntPtr hwnd, uint expectedPid) {
        OwnedBounds(hwnd, expectedPid);
        uint dpi = GetDpiForWindow(hwnd);
        if (dpi == 0) throw new InvalidOperationException("Fixture window DPI unavailable");
        return dpi;
    }
    public static IntPtr OwnedWindowMonitor(IntPtr hwnd, uint expectedPid) {
        OwnedBounds(hwnd, expectedPid);
        IntPtr monitor = MonitorFromWindow(hwnd, 0); // NULL if no monitor intersects.
        if (monitor == IntPtr.Zero) throw new InvalidOperationException("Fixture monitor unavailable");
        return monitor;
    }
    public static RECT OwnedBounds(IntPtr hwnd, uint expectedPid) {
        uint pid;
        RECT rect;
        if (hwnd == IntPtr.Zero || GetWindowThreadProcessId(hwnd, out pid) == 0 ||
            pid != expectedPid || !IsWindowVisible(hwnd) || !GetWindowRect(hwnd, out rect))
            throw new InvalidOperationException("Owned visible window bounds unavailable");
        return rect;
    }
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [StructLayout(LayoutKind.Sequential)] private struct GUITHREADINFO {
        public uint Size, Flags;
        public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret;
        public RECT CaretBounds;
    }
    [DllImport("user32.dll")] private static extern bool GetGUIThreadInfo(uint thread, ref GUITHREADINFO info);
    [DllImport("user32.dll")] private static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] private static extern IntPtr WindowFromPoint(POINT point);
    public static bool ExactFixtureChildHit(IntPtr root, IntPtr child, uint ownerPid, int x, int y) {
        uint rootPid, childPid;
        uint thread = GetWindowThreadProcessId(root, out rootPid);
        if (thread == 0 || rootPid != ownerPid ||
            GetWindowThreadProcessId(child, out childPid) != thread || childPid != ownerPid ||
            child == root || !IsChild(root, child) || GetForegroundWindow() != root) return false;
        return WindowFromPoint(new POINT { X = x, Y = y }) == child && GetForegroundWindow() == root;
    }
    // Read only the synthetic fixture's GUI queue. Return classes, never
    // handles, titles, contents, or the foreground app's private state.
    public static string FixtureKeyboardFocus(IntPtr root, IntPtr field, uint ownerPid) {
        uint rootPid, fieldPid;
        uint thread = GetWindowThreadProcessId(root, out rootPid);
        if (thread == 0 || rootPid != ownerPid ||
            GetWindowThreadProcessId(field, out fieldPid) != thread || fieldPid != ownerPid ||
            !IsChild(root, field)) return "fixture-unavailable";
        if (GetForegroundWindow() != root) return "fixture-not-foreground";
        var info = new GUITHREADINFO { Size = (uint)Marshal.SizeOf(typeof(GUITHREADINFO)) };
        if (!GetGUIThreadInfo(thread, ref info)) return "focus-readback-unavailable";
        if (GetForegroundWindow() != root || info.Active != root) return "foreground-unstable";
        if (info.Focus == field) return "selected-field";
        if (info.Focus == IntPtr.Zero) return "none";
        if (info.Focus == root || IsChild(root, info.Focus)) return "other-fixture-control";
        return "outside-fixture";
    }
    [DllImport("user32.dll", SetLastError=true)] private static extern uint MsgWaitForMultipleObjectsEx(
        uint count, IntPtr handles, uint milliseconds, uint wakeMask, uint flags);
    // Wake for queued and sent window messages rather than sleeping on
    // the synthetic application's UI thread while UIA is making RPCs.
    public static void WaitForMessages(uint milliseconds) {
        const uint QS_ALLINPUT = 0x04ff;
        const uint MWMO_INPUTAVAILABLE = 0x0004;
        uint result = MsgWaitForMultipleObjectsEx(0, IntPtr.Zero, milliseconds, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        if (result == 0xffffffff) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
    }
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetWindowText(IntPtr hwnd, System.Text.StringBuilder text, int count);
    public static string Title(IntPtr hwnd) {
        var text = new System.Text.StringBuilder(512);
        GetWindowText(hwnd, text, text.Capacity);
        return text.ToString();
    }
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] private static extern uint MapVirtualKey(uint code, uint mapType);
    [DllImport("user32.dll")] private static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] private static extern bool BitBlt(IntPtr dest, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
    public static void Capture(IntPtr dest, int x, int y, int w, int h) {
        IntPtr screen = GetDC(IntPtr.Zero);
        if (screen == IntPtr.Zero) throw new InvalidOperationException("Screen DC unavailable");
        try {
            // SRCCOPY | CAPTUREBLT includes the actual layered overlay.
            if (!BitBlt(dest, 0, 0, w, h, screen, x, y, 0x40CC0020u))
                throw new InvalidOperationException("Layered screen capture failed");
        } finally { ReleaseDC(IntPtr.Zero, screen); }
    }
    public static void Key(IntPtr hwnd, byte vk, uint nonce) {
        if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture is not foreground");
        byte scan = (byte)MapVirtualKey(vk, 0);
        keybd_event(vk, scan, 0, new UIntPtr(nonce));
        keybd_event(vk, scan, 2, new UIntPtr(nonce));
    }
    public static void ShiftRepeat(IntPtr hwnd, byte vk, uint nonce) {
        if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture is not foreground");
        const byte shift = 0xa0;
        byte scan = (byte)MapVirtualKey(shift, 0);
        keybd_event(shift, scan, 0, new UIntPtr(nonce));
        try { RepeatKey(hwnd, vk, nonce); }
        finally { keybd_event(shift, scan, 2, new UIntPtr(nonce)); }
    }
    public static void ShiftTab(IntPtr hwnd, uint nonce) {
        if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture is not foreground");
        const byte shift = 0xa0;
        byte scan = (byte)MapVirtualKey(shift, 0);
        keybd_event(shift, scan, 0, new UIntPtr(nonce));
        try { Key(hwnd, 0x09, nonce); }
        finally { keybd_event(shift, scan, 2, new UIntPtr(nonce)); }
    }
    // One held key, repeated downs, one matching up. No sleep or focus
    // switch is allowed between events; release even if injection fails.
    [DllImport("user32.dll")] public static extern uint GetDoubleClickTime();
    [DllImport("user32.dll")] private static extern short GetAsyncKeyState(int vk);
    public static bool LeftControlHeld() { return GetAsyncKeyState(0xa2) < 0; }
    public static void ControlPart(IntPtr hwnd, uint nonce, bool down) {
        if (down && (GetForegroundWindow() != hwnd || LeftControlHeld()))
            throw new InvalidOperationException("Cannot acquire isolated fixture Ctrl");
        const byte control = 0xa2;
        byte scan = (byte)MapVirtualKey(control, 0);
        keybd_event(control, scan, down ? 0u : 2u, new UIntPtr(nonce));
    }
    public static bool LeftAltHeld() { return GetAsyncKeyState(0xa4) < 0; }
    public static void AltPart(IntPtr hwnd, uint nonce, bool down) {
        if (down && (GetForegroundWindow() != hwnd || LeftAltHeld()))
            throw new InvalidOperationException("Cannot acquire isolated fixture Alt");
        const byte alt = 0xa4;
        byte scan = (byte)MapVirtualKey(alt, 0);
        keybd_event(alt, scan, down ? 0u : 2u, new UIntPtr(nonce));
    }
    public static bool LeftShiftHeld() { return GetAsyncKeyState(0xa0) < 0; }
    public static void ShiftPart(IntPtr hwnd, uint nonce, bool down) {
        if (down && (GetForegroundWindow() != hwnd || LeftShiftHeld()))
            throw new InvalidOperationException("Cannot acquire isolated fixture Shift");
        const byte shift = 0xa0;
        byte scan = (byte)MapVirtualKey(shift, 0);
        keybd_event(shift, scan, down ? 0u : 2u, new UIntPtr(nonce));
    }
    public static bool AnyMouseButtonHeld() {
        foreach (int vk in new int[] { 1, 2, 4, 5, 6 }) {
            if (GetAsyncKeyState(vk) < 0) return true;
        }
        return false;
    }
    public static void RepeatKey(IntPtr hwnd, byte vk, uint nonce) {
        if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture is not foreground");
        byte scan = (byte)MapVirtualKey(vk, 0);
        keybd_event(vk, scan, 0, new UIntPtr(nonce));
        try {
            for (int i = 0; i < 4; i++) {
                if (GetForegroundWindow() != hwnd) throw new InvalidOperationException("Fixture lost foreground");
                keybd_event(vk, scan, 0, new UIntPtr(nonce));
            }
        } finally {
            keybd_event(vk, scan, 2, new UIntPtr(nonce));
        }
    }
    private delegate bool EnumChildProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr parent, EnumChildProc callback, IntPtr data);
    [DllImport("user32.dll")] private static extern int GetDlgCtrlID(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll", SetLastError=true)] private static extern IntPtr SendMessageTimeout(
        IntPtr hwnd, uint message, UIntPtr wparam, IntPtr lparam, uint flags, uint timeout, out UIntPtr result);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumChildProc callback, IntPtr data);
    // FindWindow returns only the first matching title, which need not be
    // the test process. Enumerate and require the requested PID instead.
    private static IntPtr FindOwnedWindow(string title, uint pid, bool visible) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hwnd, IntPtr ignored) {
            uint owner;
            if (GetWindowThreadProcessId(hwnd, out owner) != 0 && owner == pid &&
                (!visible || IsWindowVisible(hwnd)) && Title(hwnd) == title) {
                found = hwnd;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    public static IntPtr OwnedWindow(string title, uint pid) {
        return FindOwnedWindow(title, pid, true);
    }
    public static IntPtr OwnedControl(IntPtr root, uint pid, int id) {
        uint owner;
        if (root == IntPtr.Zero || GetWindowThreadProcessId(root, out owner) == 0 || owner != pid)
            throw new InvalidOperationException("Settings root ownership mismatch");
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(root, delegate(IntPtr child, IntPtr ignored) {
            uint childOwner;
            if (GetDlgCtrlID(child) == id && GetWindowThreadProcessId(child, out childOwner) != 0 && childOwner == pid) {
                found = child;
                return false;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    private static long ControlMessage(IntPtr hwnd, uint pid, uint message, uint wparam, IntPtr lparam) {
        uint owner;
        if (hwnd == IntPtr.Zero || GetWindowThreadProcessId(hwnd, out owner) == 0 || owner != pid)
            throw new InvalidOperationException("Settings control ownership mismatch");
        UIntPtr result;
        if (SendMessageTimeout(hwnd, message, new UIntPtr(wparam), lparam, 2, 3000, out result) == IntPtr.Zero)
            throw new InvalidOperationException("Settings control message timed out");
        return unchecked((long)result.ToUInt64());
    }
    public static long ComboIndex(IntPtr root, uint pid, int id) {
        return ControlMessage(OwnedControl(root, pid, id), pid, 0x147, 0, IntPtr.Zero);
    }
    public static void ChooseSemantic(IntPtr root, uint pid, int index) {
        const int id = 157;
        IntPtr combo = OwnedControl(root, pid, id);
        if (!IsWindowVisible(combo) || !IsWindowEnabled(combo))
            throw new InvalidOperationException("Semantic selector unavailable");
        if (ControlMessage(combo, pid, 0x14e, (uint)index, IntPtr.Zero) != index)
            throw new InvalidOperationException("Semantic selector rejected index");
        // CB_SETCURSEL does not notify its owner; deliver the native
        // CBN_SELCHANGE notification the real dropdown produces.
        ControlMessage(root, pid, 0x111, (1u << 16) | (uint)id, combo);
    }
    public static void ClickSettingsButton(IntPtr root, uint pid, int id) {
        IntPtr button = OwnedControl(root, pid, id);
        if (!IsWindowVisible(button) || !IsWindowEnabled(button))
            throw new InvalidOperationException("Settings button unavailable");
        ControlMessage(button, pid, 0xf5, 0, IntPtr.Zero);
    }
    public static void CloseSettings(IntPtr root, uint pid) {
        ControlMessage(root, pid, 0x10, 0, IntPtr.Zero);
    }
    public static POINT Cursor() {
        POINT p;
        if (!GetCursorPos(out p)) throw new InvalidOperationException("GetCursorPos failed");
        return p;
    }
    private static bool RgbNear(int rgb, int expected) {
        return Math.Abs(((rgb >> 16) & 255) - ((expected >> 16) & 255)) <= 3 &&
               Math.Abs(((rgb >> 8) & 255) - ((expected >> 8) & 255)) <= 3 &&
               Math.Abs((rgb & 255) - (expected & 255)) <= 3;
    }

    // Three separated interior-border samples plus a quiet interior pixel.
    // The active badge has a different whole-panel color on the white
    // WinForms fixture. Never count a single amber pixel as a result.
    public static int RankedBadgePaint(int topLeft, int topRight, int lowerLeft, int interior) {
        const int panel = 0x181c26, border = 0xffc440, activated = 0xffe5ac;
        if (RgbNear(topLeft, panel) && RgbNear(topRight, panel) &&
            RgbNear(lowerLeft, panel) && RgbNear(interior, panel)) return 1;
        if (RgbNear(topLeft, border) && RgbNear(topRight, border) &&
            RgbNear(lowerLeft, border) && RgbNear(interior, activated)) return 2;
        return 0;
    }

    // Independent binary pixel oracle for already painted 64 x 36 badges.
    // Letters and glyph rows are fixtures, not read from Clickless, IPC,
    // target IDs, clipboard or provider attributes.
    private const string BadgeAlphabet = "asdfghjkl";
    private static readonly int[,] BadgeGlyphs = new int[,] {
        {0,14,1,15,17,15,0}, {0,15,16,14,1,30,0}, {1,1,13,19,17,15,0},
        {6,9,8,28,8,8,0}, {0,15,17,15,1,17,14}, {16,16,22,25,17,17,0},
        {2,0,6,2,2,18,12}, {16,16,18,20,24,20,18}, {12,4,4,4,4,4,0}
    };
    public static string DecodeBadgeLabel(byte[] ink) {
        // Ink values: 0 dark, 1 bright, 2 ambiguous. Interior only;
        // border pixels never participate in glyph identification.
        if (ink == null || ink.Length != 60 * 24) return null;
        int totalWhite = 0;
        foreach (byte pixel in ink) {
            if (pixel > 2) return null;
            if (pixel == 1) totalWhite++;
        }
        // The inset color border may be neither bright nor dark. It
        // cannot satisfy any glyph pixel, but outside the glyph it is
        // decoration, not a second label.
        string decoded = null;
        for (int count = 1; count <= 3; count++) {
            int x0 = 32 - ((6 * count - 1) * 3) / 2 - 2;
            int white = 0;
            char[] chars = new char[count];
            bool valid = true;
            for (int i = 0; i < count && valid; i++) {
                int found = -1;
                for (int candidate = 0; candidate < BadgeAlphabet.Length; candidate++) {
                    bool match = true;
                    int candidateWhite = 0;
                    for (int row = 0; row < 7 && match; row++) {
                        for (int col = 0; col < 5 && match; col++) {
                            bool lit = ((BadgeGlyphs[candidate,row] >> (4-col)) & 1) != 0;
                            for (int dy = 0; dy < 3 && match; dy++) {
                                for (int dx = 0; dx < 3; dx++) {
                                    int x = x0 + 18 * i + 3 * col + dx;
                                    int y = 1 + 3 * row + dy; // Fixture area begins at physical y=7.
                                    if (ink[y * 60 + x] != (lit ? 1 : 0)) { match = false; break; }
                                    if (lit) candidateWhite++;
                                }
                            }
                        }
                    }
                    if (match) {
                        if (found != -1) return null;
                        found = candidate;
                        white += candidateWhite;
                    }
                }
                if (found < 0) valid = false;
                else chars[i] = BadgeAlphabet[found];
            }
            // A partial glyph, foreign bright pixel, different stride or
            // touching label is not credible even if a substring matches.
            if (valid && white == totalWhite) {
                if (decoded != null) return null;
                decoded = new string(chars);
            }
        }
        return decoded;
    }
    public static bool VisibleOverlay(string title, uint expectedPid) {
        return FindOwnedWindow(title, expectedPid, true) != IntPtr.Zero;
    }
    public static RECT VisibleOverlayBounds(string title, uint expectedPid) {
        return OwnedBounds(FindOwnedWindow(title, expectedPid, true), expectedPid);
    }

    public static bool OwnsWindow(string title, uint expectedPid) {
        return FindOwnedWindow(title, expectedPid, false) != IntPtr.Zero;
    }
}
'@

# Read only a known fixture control's badge rectangle, not an arbitrary
# matching letter somewhere else on the overlay.
function Read-SemanticPaintedBadge($bitmap, [int]$left, [int]$top) {
    if ($left -lt 0 -or $top -lt 0 -or $left + 64 -gt $bitmap.Width -or $top + 36 -gt $bitmap.Height) { return }
    $panel = $bitmap.GetPixel($left + 3, $top + 3)
    if ([Math]::Abs([int]$panel.R - 24) -gt 3 -or [Math]::Abs([int]$panel.G - 28) -gt 3 -or
        [Math]::Abs([int]$panel.B - 38) -gt 3) { return }
    $area = New-Object byte[] (60 * 24)
    for ($y = 0; $y -lt 24; $y++) {
        for ($x = 0; $x -lt 60; $x++) {
            $p = $bitmap.GetPixel($left + 2 + $x, $top + 7 + $y)
            $area[$y * 60 + $x] = if ($p.R -gt 220 -and $p.G -gt 220 -and $p.B -gt 220) { 1 }
                elseif ($p.R -lt 65 -and $p.G -lt 65 -and $p.B -lt 65) { 0 } else { 2 }
        }
    }
    return [SemanticOracle]::DecodeBadgeLabel($area)
}

# Synthetic preflight controls; does not call a Windows API. The live
# interaction still needs an owned foreground target and actual pixels.
function Test-SemanticPaintedBadgeDecoder {
    $singleRows = @(0,15,16,14,1,30,0) # s, observed in the failed focus fixture.
    $aRows = @(0,14,1,15,17,15,0)
    $dRows = @(1,1,13,19,17,15,0)
    function New-TestBadgeMask([string]$label) {
        $ink = New-Object byte[] (60 * 24)
        $xStart = 30 - [int][Math]::Floor(((6 * $label.Length - 1) * 3) / 2)
        for ($i = 0; $i -lt $label.Length; $i++) {
            $rows = switch ($label[$i]) { 'a' { $aRows }; 'd' { $dRows }; 's' { $singleRows }; default { throw 'Unexpected synthetic badge glyph' } }
            for ($y = 0; $y -lt 21; $y++) {
                for ($x = 0; $x -lt 15; $x++) {
                    $row = [int][Math]::Floor($y / 3)
                    $col = [int][Math]::Floor($x / 3)
                    $ink[($y + 1) * 60 + $xStart + 18*$i + $x] = [byte](($rows[$row] -shr (4 - $col)) -band 1)
                }
            }
        }
        return ,$ink
    }
    foreach ($inputCode in @('a','s','d','ds','ads')) {
        if ([SemanticOracle]::DecodeBadgeLabel((New-TestBadgeMask $inputCode)) -cne $inputCode) {
            throw "Exact painted badge replay failed: $inputCode"
        }
    }
    $withNoise = New-TestBadgeMask 's'
    $withNoise[60] = 1
    $ambiguous = New-TestBadgeMask 's'
    $ambiguous[60 + 23] = 2 # Inside the exact one-letter glyph, not on the decorative border.
    foreach ($invalid in @(
        @{ Pixels = (New-Object byte[] (60 * 24)); Reason = 'empty' },
        @{ Pixels = (New-Object byte[] 9); Reason = 'short' },
        @{ Pixels = $withNoise; Reason = 'foreign bright pixel' },
        @{ Pixels = $ambiguous; Reason = 'ambiguous color' }
    )) {
        if ([SemanticOracle]::DecodeBadgeLabel($invalid.Pixels)) {
            throw "A non-credible badge was decoded: $($invalid.Reason)"
        }
    }
    Write-Host 'Semantic badge pixel preflight passed (five real shapes, four negative controls)'
}

# This uses only color values, so it also runs before a desktop is opened.
function Test-SemanticRankedBadgePaint {
    if ([SemanticOracle]::RankedBadgePaint(0x181c26,0x181c26,0x181c26,0x181c26) -ne 1 -or
        [SemanticOracle]::RankedBadgePaint(0xffc440,0xffc440,0xffc440,0xffe5ac) -ne 2 -or
        [SemanticOracle]::RankedBadgePaint(0xffffff,0xffffff,0xffffff,0xffffff) -ne 0 -or
        [SemanticOracle]::RankedBadgePaint(0xffc440,0xffffff,0xffffff,0xffe5ac) -ne 0 -or
        [SemanticOracle]::RankedBadgePaint(0xffc440,0xffc440,0xffc440,0xffffff) -ne 0 -or
        [SemanticOracle]::RankedBadgePaint(0x181c26,0x181c26,0x181c26,0xffffff) -ne 0) {
        throw 'Ranked page pixel oracle did not distinguish ordinary, focused and absent badges'
    }
    Write-Host 'Ranked page oracle passed (two positive and four negative controls)'
}

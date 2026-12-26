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

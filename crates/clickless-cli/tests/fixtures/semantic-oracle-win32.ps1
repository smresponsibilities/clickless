Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SemanticOracle {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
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
    public static POINT Cursor() {
        POINT p;
        if (!GetCursorPos(out p)) throw new InvalidOperationException("GetCursorPos failed");
        return p;
    }
    public static bool VisibleOverlay(string title, uint expectedPid) {
        IntPtr hwnd = FindWindow(null, title);
        uint pid;
        return hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out pid) != 0 &&
            pid == expectedPid && IsWindowVisible(hwnd);
    }
    public static bool OwnsWindow(string title, uint expectedPid) {
        IntPtr hwnd = FindWindow(null, title);
        uint pid;
        return hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out pid) != 0 && pid == expectedPid;
    }
}
'@

# Dedicated STA WinForms provider. The test controller never pumps or
# blocks the provider UI thread while capturing pixels or querying UIA.
Add-Type -ReferencedAssemblies System.dll,System.Core.dll,System.Drawing.dll,System.Windows.Forms.dll -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public sealed class SemanticFixtureHost : IDisposable {
    [StructLayout(LayoutKind.Sequential)] private struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] private struct POINT { public int X, Y; }
    [DllImport("user32.dll")] private static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", SetLastError=true)] private static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll", SetLastError=true)] private static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);

    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    private static extern IntPtr LoadKeyboardLayout(string language, uint flags);
    [DllImport("user32.dll", SetLastError=true)]
    private static extern IntPtr ActivateKeyboardLayout(IntPtr layout, uint flags);
    [DllImport("user32.dll")] private static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    private static extern uint MapVirtualKeyEx(uint key, uint type, IntPtr layout);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    private static extern short VkKeyScanEx(char letter, IntPtr layout);

    private sealed class ObservedForm : Form {
        private readonly Action onDialogEnter;
        public ObservedForm(Action onDialogEnter) { this.onDialogEnter = onDialogEnter; }
        protected override bool ProcessDialogKey(Keys keyData) {
            if (keyData == Keys.Enter) onDialogEnter();
            return base.ProcessDialogKey(keyData);
        }
    }

    private readonly Thread thread;
    private readonly ManualResetEventSlim ready = new ManualResetEventSlim(false);
    private ObservedForm form;
    private IntPtr handle;
    private Exception startupError;
    private int clicks;
    // Keep atomic access on this non-MarshalByRefObject host; legacy
    // Windows PowerShell rejects ref access through a WinForms instance.
    private int dialogEnterCount;
    private int f8Down, f8Up, f9Down, f9Up, shiftKeyDown, shiftKeyUp;
    private int f12Down;
    private int f12Up;
    private bool disposed;

    public SemanticFixtureHost() {
        thread = new Thread(Run);
        thread.IsBackground = true;
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }

    private void Run() {
        IntPtr previous = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            if (previous == IntPtr.Zero) throw new InvalidOperationException("Fixture DPI context unavailable");
            using (ObservedForm window = new ObservedForm(delegate { Interlocked.Increment(ref dialogEnterCount); })) {
                form = window;
                window.Text = "Clickless synthetic interaction fixture";
                window.FormBorderStyle = FormBorderStyle.None;
                window.StartPosition = FormStartPosition.CenterScreen;
                window.ClientSize = new Size(440, 250);
                window.BackColor = Color.White;
                window.ShowInTaskbar = false;
                window.KeyPreview = true;
                window.KeyDown += delegate(object sender, KeyEventArgs args) {
                    if (args.KeyCode == Keys.F8) Interlocked.Increment(ref f8Down);
                    if (args.KeyCode == Keys.F9) Interlocked.Increment(ref f9Down);
                    if (args.KeyCode == Keys.ShiftKey || args.KeyCode == Keys.LShiftKey) Interlocked.Increment(ref shiftKeyDown);
                    if (args.KeyCode == Keys.F12) Interlocked.Increment(ref f12Down);
                    if (args.KeyCode == Keys.F2) Interlocked.Increment(ref f2Down);
                };
                window.KeyUp += delegate(object sender, KeyEventArgs args) {
                    if (args.KeyCode == Keys.F8) Interlocked.Increment(ref f8Up);
                    if (args.KeyCode == Keys.F9) Interlocked.Increment(ref f9Up);
                    if (args.KeyCode == Keys.ShiftKey || args.KeyCode == Keys.LShiftKey) Interlocked.Increment(ref shiftKeyUp);
                    if (args.KeyCode == Keys.F12) Interlocked.Increment(ref f12Up);
                    if (args.KeyCode == Keys.F2) Interlocked.Increment(ref f2Up);
                };
                window.Shown += delegate { handle = window.Handle; ready.Set(); };
                Application.Run(window);
            }
        } catch (Exception error) {
            startupError = error;
        } finally {
            ready.Set();
            if (previous != IntPtr.Zero) SetThreadDpiAwarenessContext(previous);
        }
    }

    public int ShiftKeyDownCount { get { return Volatile.Read(ref shiftKeyDown); } }
    public int ShiftKeyUpCount { get { return Volatile.Read(ref shiftKeyUp); } }

    public int F8DownCount { get { return Volatile.Read(ref f8Down); } }
    public int F8UpCount { get { return Volatile.Read(ref f8Up); } }
    public int F9DownCount { get { return Volatile.Read(ref f9Down); } }
    public int F9UpCount { get { return Volatile.Read(ref f9Up); } }

    public void Show() {
        if (!ready.Wait(5000)) throw new TimeoutException("Fixture UI thread startup timed out");
        if (startupError != null) throw new InvalidOperationException("Fixture UI thread failed", startupError);
        if (handle == IntPtr.Zero || !thread.IsAlive) throw new InvalidOperationException("Fixture window unavailable");
    }

    private void OnUi(Action action) {
        Show();
        form.Invoke(action);
    }

    public IntPtr Handle { get { return handle; } }
    public int ClickCount { get { return Volatile.Read(ref clicks); } }
    public int DialogEnterCount { get { return Volatile.Read(ref dialogEnterCount); } }
    private int f2Down, f2Up;
    public int F2DownCount { get { return Volatile.Read(ref f2Down); } }
    public int F2UpCount { get { return Volatile.Read(ref f2Up); } }
    public int F12DownCount { get { return Volatile.Read(ref f12Down); } }
    public int F12UpCount { get { return Volatile.Read(ref f12Up); } }
    public void Activate() { OnUi(delegate { form.Activate(); }); }
    public IntPtr KeyboardLayout {
        get {
            IntPtr current = IntPtr.Zero;
            OnUi(delegate { current = GetKeyboardLayout(0); });
            return current;
        }
    }

    // This fixture is gated to an isolated GitHub Actions desktop; never
    // load or activate a layout for any other window/process.
    public IntPtr LoadFixtureLayout(string language) {
        IntPtr layout = IntPtr.Zero;
        OnUi(delegate {
            if (GetForegroundWindow() != handle) throw new InvalidOperationException("Not fixture foreground");
            layout = LoadKeyboardLayout(language, 0);
            if (layout == IntPtr.Zero) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        });
        return layout;
    }
    public void SetFixtureLayout(IntPtr layout) {
        OnUi(delegate {
            if (GetForegroundWindow() != handle) throw new InvalidOperationException("Not fixture foreground");
            if (ActivateKeyboardLayout(layout, 0) == IntPtr.Zero || GetKeyboardLayout(0) != layout)
                throw new InvalidOperationException("Fixture layout did not activate");
        });
    }
    // One bounded STA transaction: verify the old layout and foreground,
    // change it, then deliver a real marked Enter without a controller
    // round trip in which the daemon might already dismiss the board.
    public void SwitchFixtureLayoutAndConfirm(IntPtr oldLayout, IntPtr newLayout, uint nonce) {
        OnUi(delegate {
            if (nonce == 0 || GetForegroundWindow() != handle ||
                oldLayout == newLayout || GetKeyboardLayout(0) != oldLayout)
                throw new InvalidOperationException("Stale-layout fixture lacks its original foreground/layout");
            if (ActivateKeyboardLayout(newLayout, 0) == IntPtr.Zero ||
                GetKeyboardLayout(0) != newLayout || GetForegroundWindow() != handle)
                throw new InvalidOperationException("Stale-layout fixture could not attest the new layout");
            keybd_event(0x0d, 0x1c, 0, new UIntPtr(nonce));
            keybd_event(0x0d, 0x1c, 2, new UIntPtr(nonce));
        });
    }
    public static byte PlainFixtureLetter(char letter, IntPtr layout) {
        short key = VkKeyScanEx(letter, layout);
        if (key < 0x41 || key > 0x5a)
            throw new InvalidOperationException("Fixture letter does not have an unmodified alphabetic virtual key");
        return (byte)key;
    }
    public static bool HasDirectLabelKeys(IntPtr layout) {
        foreach (char label in "asdfghjkl")
            if (VkKeyScanEx(label, layout) != (short)Char.ToUpperInvariant(label)) return false;
        return true;
    }
    public static int FixtureDeadKey(IntPtr layout) {
        foreach (uint vk in new uint[] {0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xdb, 0xdc, 0xdd, 0xde, 0xdf, 0xe2})
            if ((MapVirtualKeyEx(vk, 2, layout) & 0x80000000u) != 0) return (int)vk;
        throw new InvalidOperationException("Fixture layout has no expected OEM dead key");
    }

    public Size ClientSize {
        get {
            RECT rect;
            if (!GetClientRect(handle, out rect)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            return new Size(rect.Right - rect.Left, rect.Bottom - rect.Top);
        }
        set { OnUi(delegate { form.ClientSize = value; }); }
    }
    public Point Location {
        set { OnUi(delegate { form.Location = value; }); }
    }
    public Point PointToScreen(Point point) { return ToScreen(handle, point); }

    private static Point ToScreen(IntPtr hwnd, Point point) {
        POINT native = new POINT { X = point.X, Y = point.Y };
        if (!ClientToScreen(hwnd, ref native)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        return new Point(native.X, native.Y);
    }

    public Target AddButton(string title) {
        Target result = null;
        OnUi(delegate {
            Button button = new Button();
            button.Text = title;
            button.Click += delegate { Interlocked.Increment(ref clicks); };
            form.Controls.Add(button);
            result = new Target(this, button);
        });
        return result;
    }
    // This fixture opts into double-click messages without changing the
    // standard button used elsewhere. Count the native window messages,
    // not merely two unrelated Click callbacks.
    private sealed class DoubleButton : Button {
        private int leftDown, doubleDown, leftUp, moved, moveOnUp, controlDown, controlUp, shiftDown, shiftUp;
        private int altDown, altUp;
        public int AltDowns { get { return Volatile.Read(ref altDown); } }
        public int AltUps { get { return Volatile.Read(ref altUp); } }
        public int ShiftDowns { get { return Volatile.Read(ref shiftDown); } }
        public int ShiftUps { get { return Volatile.Read(ref shiftUp); } }
        public int ControlDowns { get { return Volatile.Read(ref controlDown); } }
        public int ControlUps { get { return Volatile.Read(ref controlUp); } }
        public int LeftDowns { get { return Volatile.Read(ref leftDown); } }
        public int DoubleDowns { get { return Volatile.Read(ref doubleDown); } }
        public int LeftUps { get { return Volatile.Read(ref leftUp); } }
        public bool Moved { get { return Volatile.Read(ref moved) != 0; } }
        public void MoveAfterNextLeftUp(int delta) { moveOnUp = delta; }
        protected override CreateParams CreateParams {
            get { CreateParams cp = base.CreateParams; cp.ClassStyle |= 8; return cp; }
        }
        protected override void WndProc(ref Message m) {
            int message = m.Msg;
            if (message == 0x0201) {
                if ((m.WParam.ToInt64() & 8) != 0) Interlocked.Increment(ref controlDown);
                if ((m.WParam.ToInt64() & 4) != 0) Interlocked.Increment(ref shiftDown);
                if ((Control.ModifierKeys & Keys.Alt) == Keys.Alt) Interlocked.Increment(ref altDown);
                Interlocked.Increment(ref leftDown);
            }
            if (message == 0x0203) Interlocked.Increment(ref doubleDown);
            base.WndProc(ref m);
            if (message == 0x0202) {
                if ((m.WParam.ToInt64() & 8) != 0) Interlocked.Increment(ref controlUp);
                if ((m.WParam.ToInt64() & 4) != 0) Interlocked.Increment(ref shiftUp);
                if (moveOnUp != 0) {
                    int delta = moveOnUp;
                    moveOnUp = 0;
                    Left += delta;
                    Volatile.Write(ref moved, 1);
                }
                if ((Control.ModifierKeys & Keys.Alt) == Keys.Alt) Interlocked.Increment(ref altUp);
                Interlocked.Increment(ref leftUp);
            }
        }
    }
    public Target AddDoubleButton(string title) {
        Target result = null;
        OnUi(delegate {
            Button button = new DoubleButton();
            button.Text = title;
            form.Controls.Add(button);
            result = new Target(this, button);
        });
        return result;
    }

    public Field AddAltMenuProof(Target target) {
        Field field = AddField(325, 76, 90);
        OnUi(delegate {
            MenuStrip menu = new MenuStrip();
            menu.Items.Add("&File");
            form.MainMenuStrip = menu;
            form.Controls.Add(menu);
            target.button.Click += delegate { field.FocusControl(); };
        });
        return field;
    }

    public Field AddField(int x, int y, int width) {
        Field result = null;
        OnUi(delegate {
            TextBox input = new TextBox();
            input.AccessibleName = "Synthetic fixture field";
            input.SetBounds(x, y, width, 24);
            form.Controls.Add(input);
            result = new Field(this, input);
        });
        return result;
    }

    public sealed class Field {
        private readonly SemanticFixtureHost owner;
        private readonly TextBox input;
        private readonly Rectangle bounds;
        private readonly IntPtr handle;
        private int mouseDown, gotFocus;
        internal Field(SemanticFixtureHost owner, TextBox input) {
            this.owner = owner;
            this.input = input;
            this.bounds = input.Bounds;
            handle = input.Handle;
            input.GotFocus += delegate { Interlocked.Increment(ref gotFocus); };
            input.MouseDown += delegate { Interlocked.Increment(ref mouseDown); };
        }
        public IntPtr Handle { get { return handle; } }
        public int GotFocusCount { get { return Volatile.Read(ref gotFocus); } }
        public void FocusControl() {
            owner.OnUi(delegate { if (!input.Focus()) throw new InvalidOperationException("Cannot focus the neutral fixture field"); });
        }
        public int Left { get { return bounds.Left; } }
        public int Top { get { return bounds.Top; } }
        public int MouseDownCount { get { return Volatile.Read(ref mouseDown); } }
        public bool Focused {
            get {
                bool focused = false;
                owner.OnUi(delegate { focused = input.Focused; });
                return focused;
            }
        }
        public string Text {
            get {
                string text = null;
                owner.OnUi(delegate { text = input.Text; });
                return text;
            }
        }
    }
    public void RemoveButton(Target target) {
        if (target.owner != this) throw new InvalidOperationException("Foreign fixture target");
        OnUi(delegate {
            form.Controls.Remove(target.button);
            target.button.Dispose();
        });
    }

    public sealed class Target {
        internal readonly SemanticFixtureHost owner;
        internal readonly Button button;
        private readonly IntPtr handle;
        private Rectangle bounds;
        private int targetClicks;
        private int mouseDown;
        private int mouseUp;
        private int rightDown, rightUp, middleDown, middleUp;
        public int RightDownCount { get { return Volatile.Read(ref rightDown); } }
        public int RightUpCount { get { return Volatile.Read(ref rightUp); } }
        public int MiddleDownCount { get { return Volatile.Read(ref middleDown); } }
        public int MiddleUpCount { get { return Volatile.Read(ref middleUp); } }
        public int ClickCount { get { return Volatile.Read(ref targetClicks); } }
        public int NativeLeftDowns { get { return RequireDouble().LeftDowns; } }
        public int NativeAltDowns { get { return RequireDouble().AltDowns; } }
        public int NativeAltUps { get { return RequireDouble().AltUps; } }
        public int NativeShiftDowns { get { return RequireDouble().ShiftDowns; } }
        public int NativeShiftUps { get { return RequireDouble().ShiftUps; } }
        public int NativeControlDowns { get { return RequireDouble().ControlDowns; } }
        public int NativeControlUps { get { return RequireDouble().ControlUps; } }
        public int NativeDoubleDowns { get { return RequireDouble().DoubleDowns; } }
        public int NativeLeftUps { get { return RequireDouble().LeftUps; } }
        public bool MovedAfterLeftUp { get { return RequireDouble().Moved; } }
        private DoubleButton RequireDouble() {
            DoubleButton result = button as DoubleButton;
            if (result == null) throw new InvalidOperationException("Not a double-click oracle");
            return result;
        }
        public void MoveAfterNextLeftUp(int delta) {
            owner.OnUi(delegate { RequireDouble().MoveAfterNextLeftUp(delta); });
        }
        public int MouseDownCount { get { return Volatile.Read(ref mouseDown); } }
        public int MouseUpCount { get { return Volatile.Read(ref mouseUp); } }
        internal Target(SemanticFixtureHost owner, Button button) {
            this.owner = owner;
            this.button = button;
            handle = button.Handle;
            bounds = button.Bounds;
            button.Click += delegate { Interlocked.Increment(ref targetClicks); };
            button.MouseDown += delegate(object sender, MouseEventArgs args) {
                if (args.Button == MouseButtons.Left) Interlocked.Increment(ref mouseDown);
                else if (args.Button == MouseButtons.Right) Interlocked.Increment(ref rightDown);
                else if (args.Button == MouseButtons.Middle) Interlocked.Increment(ref middleDown);
            };
            button.MouseUp += delegate(object sender, MouseEventArgs args) {
                if (args.Button == MouseButtons.Left) Interlocked.Increment(ref mouseUp);
                else if (args.Button == MouseButtons.Right) Interlocked.Increment(ref rightUp);
                else if (args.Button == MouseButtons.Middle) Interlocked.Increment(ref middleUp);
            };
        }
        public IntPtr Handle { get { return handle; } }
        public int Left { get { return bounds.Left; } }
        public int Top { get { return bounds.Top; } }
        public int Width { get { return bounds.Width; } }
        public int Height { get { return bounds.Height; } }
        public void FocusControl() {
            owner.OnUi(delegate { if (!button.Focus()) throw new InvalidOperationException("Cannot focus the fixture decoy"); });
        }
        public Point PointToScreen(Point point) { return ToScreen(handle, point); }
        public void SetName(string title) { owner.OnUi(delegate { button.Text = title; }); }
        public void SetBounds(int x, int y, int width, int height) {
            owner.OnUi(delegate {
                button.SetBounds(x, y, width, height);
                bounds = button.Bounds;
            });
        }
    }

    public void Dispose() {
        if (disposed) return;
        disposed = true;
        if (thread.IsAlive && ready.Wait(1000) && handle != IntPtr.Zero) {
            try { form.BeginInvoke(new Action(delegate { form.Close(); })); }
            catch (InvalidOperationException) { if (thread.IsAlive) throw; }
        }
        if (!thread.Join(5000)) throw new TimeoutException("Fixture UI thread failed bounded teardown");
        ready.Dispose();
    }
}
'@

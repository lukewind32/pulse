# Pulse's hands and eyes: reads and operates other apps' windows with Windows UI Automation.
# One JSON request per line on stdin, one JSON reply per line on stdout.
# Deciding what needs the user's approval happens in Pulse itself, using "describe" before acting.
param([int]$PulsePid = 0)
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [Text.Encoding]::UTF8
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms, WindowsBase
$refs = 'UIAutomationClient', 'UIAutomationTypes', 'System.Drawing', 'System.Windows.Forms', 'WindowsBase' |
    ForEach-Object { [Reflection.Assembly]::LoadWithPartialName($_).Location }
Add-Type -ReferencedAssemblies $refs -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Automation;

public static class Hands {
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int data, IntPtr e);
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, IntPtr e);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
    [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] i, int size);
    delegate bool EnumProc(IntPtr h, IntPtr l);
    struct RECT { public int L, T, R, B; }
    struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; public uint pad1, pad2; }
    [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public KEYBDINPUT key; }

    static int pulse;
    static readonly Dictionary<string, AutomationElement> elements = new Dictionary<string, AutomationElement>();
    static int nextElement;
    static IntPtr current;                       // the window last looked at
    static int shotX, shotY; static double shotScale = 1;

    public static void Init(int pulsePid) { pulse = pulsePid; SetProcessDpiAwarenessContext((IntPtr)(-4)); }

    static string Title(IntPtr h) { var s = new StringBuilder(300); GetWindowText(h, s, 300); return s.ToString(); }
    static string Class(IntPtr h) { var s = new StringBuilder(100); GetClassName(h, s, 100); return s.ToString(); }
    public static string ProcessOf(IntPtr h) {
        uint pid; GetWindowThreadProcessId(h, out pid);
        try {
            var name = Process.GetProcessById((int)pid).ProcessName;
            if (name == "ApplicationFrameHost") {            // store apps live inside a frame window
                var t = Title(h); return t == "" ? name : t;
            }
            return name;
        } catch { return "unknown"; }
    }
    // Pulse's own windows are never readable or clickable, so it can't approve its own requests.
    static bool Ours(IntPtr h) { uint pid; GetWindowThreadProcessId(h, out pid); return pid == pulse; }

    static List<IntPtr> Windows() {
        var list = new List<IntPtr>();
        EnumWindows((h, l) => {
            int cloaked;
            DwmGetWindowAttribute(h, 14, out cloaked, 4);
            if (IsWindowVisible(h) && cloaked == 0 && Title(h) != "" && (GetWindowLong(h, -20) & 0x80) == 0 && !Ours(h) && Class(h) != "Progman")
                list.Add(h);
            return true;
        }, IntPtr.Zero);
        return list;
    }

    public static string ListWindows() {
        var b = new StringBuilder();
        var front = GetForegroundWindow();
        foreach (var h in Windows())
            b.AppendLine("w" + h.ToInt64() + ": " + Title(h) + "  [" + ProcessOf(h) + "]" + (h == front ? " (in front)" : "") + (IsIconic(h) ? " (minimized)" : ""));
        return b.Length == 0 ? "No windows are open." : b.ToString();
    }

    static IntPtr Parse(string window) {
        if (string.IsNullOrEmpty(window)) {
            if (current != IntPtr.Zero && IsWindow(current)) return current;
            var all = Windows();
            if (all.Count == 0) throw new Exception("No window is open.");
            return all[0];
        }
        long n;
        if (!long.TryParse(window.TrimStart('w'), out n) || !IsWindow((IntPtr)n) || Ours((IntPtr)n))
            throw new Exception("No such window. Use list_windows.");
        return (IntPtr)n;
    }

    static void Front(IntPtr h) {
        if (IsIconic(h)) ShowWindow(h, 9);
        if (GetForegroundWindow() != h) {
            keybd_event(0x12, 0, 0, IntPtr.Zero);          // a tap of Alt lets a background program switch windows
            SetForegroundWindow(h);
            keybd_event(0x12, 0, 2, IntPtr.Zero);
            Thread.Sleep(250);
        }
    }

    public static string Focus(string window) { var h = Parse(window); current = h; Front(h); return "Showing " + Title(h); }
    public static string Minimize(string window) { var h = Parse(window); ShowWindow(h, 6); return "Minimized " + Title(h); }
    public static string Close(string window) {
        var h = Parse(window); var title = Title(h);
        PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);        // the same as clicking X: apps may offer to save
        Thread.Sleep(900);
        return IsWindow(h) && IsWindowVisible(h) ? "Asked " + title + " to close; it is still open, perhaps waiting for an answer." : "Closed " + title;
    }
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, uint flags);
    [DllImport("dwmapi.dll", EntryPoint = "DwmGetWindowAttribute")] static extern int DwmBounds(IntPtr h, int a, out RECT v, int n);
    public static string Arrange(string window, string place) {
        var h = Parse(window); current = h;
        var title = Title(h);
        if (place == "maximize") { ShowWindow(h, 3); Front(h); return "Maximized " + title; }
        if (IsIconic(h) || IsZoomed(h)) { ShowWindow(h, 9); Thread.Sleep(250); }
        if (place == "restore") { Front(h); return "Restored " + title; }
        var screen = System.Windows.Forms.Screen.FromHandle(h);
        if (place == "other_screen") {
            var all = System.Windows.Forms.Screen.AllScreens;
            if (all.Length < 2) throw new Exception("There is only one screen.");
            screen = all[(Array.FindIndex(all, s => s.DeviceName == screen.DeviceName) + 1) % all.Length];
        }
        var a = screen.WorkingArea;
        int x = a.X, y = a.Y, w = a.Width, hi = a.Height;
        switch (place) {
            case "left": w /= 2; break;
            case "right": w /= 2; x += a.Width - w; break;
            case "top": hi /= 2; break;
            case "bottom": hi /= 2; y += a.Height - hi; break;
            case "top_left": w /= 2; hi /= 2; break;
            case "top_right": w /= 2; hi /= 2; x += a.Width - w; break;
            case "bottom_left": w /= 2; hi /= 2; y += a.Height - hi; break;
            case "bottom_right": w /= 2; hi /= 2; x += a.Width - w; y += a.Height - hi; break;
            case "center": case "other_screen": w = w * 3 / 4; hi = hi * 4 / 5; x += (a.Width - w) / 2; y += (a.Height - hi) / 2; break;
            default: throw new Exception("Unknown place.");
        }
        // Windows have invisible resize borders; widen by them so the visible edges line up.
        RECT outer, seen;
        GetWindowRect(h, out outer);
        if (DwmBounds(h, 9, out seen, 16) == 0) {
            x -= seen.L - outer.L; y -= seen.T - outer.T;
            w += (seen.L - outer.L) + (outer.R - seen.R); hi += (seen.T - outer.T) + (outer.B - seen.B);
        }
        if (!SetWindowPos(h, IntPtr.Zero, x, y, w, hi, 0x0004)) throw new Exception("Windows would not move that window.");
        Front(h);
        return "Moved " + title;
    }
    [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
    // The large buttons on a Spotify page: the top result's "Play" first, then each row's "Play <name>".
    static List<AutomationElement> SpotifyButtons(out IntPtr window) {
        window = IntPtr.Zero;
        foreach (var p in Process.GetProcessesByName("Spotify")) if (p.MainWindowHandle != IntPtr.Zero) window = p.MainWindowHandle;
        var found = new List<AutomationElement>();
        if (window == IntPtr.Zero) return found;
        try {
            foreach (AutomationElement b in AutomationElement.FromHandle(window).FindAll(TreeScope.Descendants,
                     new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Button))) {
                var name = b.Current.Name ?? "";
                if ((name == "Play" || name == "Pause" || name.StartsWith("Play ")) && !b.Current.IsOffscreen
                    && b.Current.BoundingRectangle.Width >= 40) found.Add(b);          // the player bar's own is smaller
            }
        } catch (ElementNotAvailableException) { found.Clear(); }
        return found;
    }
    static string Names(List<AutomationElement> buttons) {
        var b = new StringBuilder();
        foreach (var e in buttons) { try { b.Append(e.Current.Name).Append('|'); } catch (ElementNotAvailableException) { } }
        return b.ToString();
    }

    // Opens a Spotify search and presses Play on the top result. Nothing on the page is passed on.
    public static string SpotifyPlay(string uri) {
        if (!uri.StartsWith("spotify:search:")) throw new Exception("Not a Spotify search.");
        IntPtr window;
        var before = Names(SpotifyButtons(out window));
        Process.Start(new ProcessStartInfo(uri) { UseShellExecute = true });
        var clock = Stopwatch.StartNew();
        string last = null;
        while (clock.Elapsed.TotalSeconds < 20) {
            Thread.Sleep(700);
            var buttons = SpotifyButtons(out window);
            if (window != IntPtr.Zero && IsIconic(window)) ShowWindow(window, 9);
            var now = Names(buttons);
            // wait for the new results: different from the page before, and no longer changing
            bool settled = now != "" && now == last && (now != before || clock.Elapsed.TotalSeconds > 5);
            last = now;
            if (!settled) continue;
            var top = buttons.Find(e => e.Current.Name == "Play") ?? buttons.Find(e => e.Current.Name.StartsWith("Play "));
            if (top == null) { if (buttons[0].Current.Name == "Pause") return "Playing."; continue; }
            object pattern;
            if (!top.TryGetCurrentPattern(InvokePattern.Pattern, out pattern)) break;
            ((InvokePattern)pattern).Invoke();
            Thread.Sleep(1200);
            return "Playing.";
        }
        throw new Exception("Spotify's search is open, but Pulse could not press Play. The user can press it.");
    }

    public static string About(string window) { var h = Parse(window); return Title(h) + "\n" + ProcessOf(h); }

    public static string Look(string window) {
        var h = Parse(window); current = h;
        if (IsIconic(h)) { ShowWindow(h, 9); Thread.Sleep(300); }
        elements.Clear();
        var b = new StringBuilder("Window w" + h.ToInt64() + ": " + Title(h) + " [" + ProcessOf(h) + "]\n");
        var cache = new CacheRequest();
        cache.Add(AutomationElement.NameProperty); cache.Add(AutomationElement.ControlTypeProperty);
        cache.Add(AutomationElement.IsOffscreenProperty); cache.Add(AutomationElement.IsPasswordProperty);
        AutomationElementCollection found;
        using (cache.Activate())
            found = AutomationElement.FromHandle(h).FindAll(TreeScope.Descendants,
                new PropertyCondition(AutomationElement.IsControlElementProperty, true));
        int shown = 0;
        foreach (AutomationElement e in found) {
            if (shown >= 220) { b.AppendLine("(more not shown; scroll to see them)"); break; }
            if (e.Cached.IsOffscreen) continue;
            var type = e.Cached.ControlType.ProgrammaticName.Replace("ControlType.", "");
            var name = (e.Cached.Name ?? "").Replace('\n', ' ').Trim();
            bool input = type == "Edit" || type == "ComboBox" || type == "Document" || type == "Slider" || type == "CheckBox";
            if (name == "" && !input) continue;
            if (name.Length > 120) name = name.Substring(0, 120);
            var id = "e" + (++nextElement);
            elements[id] = e;
            var extra = "";
            object p;
            if (!e.Cached.IsPassword && input && e.TryGetCurrentPattern(ValuePattern.Pattern, out p)) {
                var v = ((ValuePattern)p).Current.Value ?? "";
                if (v != "") extra = " = \"" + (v.Length > 120 ? v.Substring(0, 120) : v).Replace('\n', ' ') + "\"";
            }
            if (e.TryGetCurrentPattern(TogglePattern.Pattern, out p)) extra += " (" + ((TogglePattern)p).Current.ToggleState + ")";
            b.AppendLine(id + " " + type + " \"" + name + "\"" + extra);
            shown++;
        }
        if (shown == 0) b.AppendLine("This app does not describe its contents. Use screenshot, then click_at.");
        return b.ToString();
    }

    static AutomationElement Element(string id) {
        AutomationElement e;
        if (id == null || !elements.TryGetValue(id, out e)) throw new Exception("Unknown element. Use look_at_window again.");
        return e;
    }
    static IntPtr WindowOf(AutomationElement e) {
        var walker = TreeWalker.ControlViewWalker;
        for (var x = e; x != null; x = walker.GetParent(x))
            if (x.Current.NativeWindowHandle != 0) return GetAncestor((IntPtr)x.Current.NativeWindowHandle, 2);
        return current;
    }

    // name, control type, process, password
    static string Describe(AutomationElement e, IntPtr h) {
        var c = e.Current;
        return (c.Name ?? "").Replace('\n', ' ') + "\n" + c.ControlType.ProgrammaticName.Replace("ControlType.", "") + "\n" + ProcessOf(h) + "\n" + (c.IsPassword ? "password" : "");
    }
    public static string DescribeElement(string id) { var e = Element(id); return Describe(e, WindowOf(e)); }
    public static string DescribeFocus() {
        var h = GetForegroundWindow();
        if (Ours(h)) h = Parse(null);
        try {
            var e = AutomationElement.FocusedElement;
            if (e != null && e.Current.ProcessId != pulse && GetForegroundWindow() == h) return Describe(e, h);
        } catch (ElementNotAvailableException) { }
        return "\n\n" + ProcessOf(h) + "\n";
    }

    public static string Click(string id) {
        var e = Element(id); var h = WindowOf(e);
        if (Ours(h)) throw new Exception("Not allowed.");
        var name = e.Current.Name;
        object p;
        if (e.TryGetCurrentPattern(InvokePattern.Pattern, out p)) ((InvokePattern)p).Invoke();
        else if (e.TryGetCurrentPattern(TogglePattern.Pattern, out p)) ((TogglePattern)p).Toggle();
        else if (e.TryGetCurrentPattern(SelectionItemPattern.Pattern, out p)) ((SelectionItemPattern)p).Select();
        else if (e.TryGetCurrentPattern(ExpandCollapsePattern.Pattern, out p)) {
            var x = (ExpandCollapsePattern)p;
            if (x.Current.ExpandCollapseState == ExpandCollapseState.Collapsed) x.Expand(); else x.Collapse();
        } else {
            Front(h);
            var r = e.Current.BoundingRectangle;
            if (r.IsEmpty) throw new Exception("It is not on screen.");
            Press((int)(r.X + r.Width / 2), (int)(r.Y + r.Height / 2), false);
        }
        Thread.Sleep(500);
        return "Clicked " + name;
    }

    static void Press(int x, int y, bool twice) {
        var under = GetAncestor(WindowFromPoint(new POINT { X = x, Y = y }), 2);
        if (Ours(under)) throw new Exception("Pulse's own box is in the way there.");
        SetCursorPos(x, y);
        Thread.Sleep(60);
        for (int i = 0; i < (twice ? 2 : 1); i++) { mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero); Thread.Sleep(60); }
    }

    public static string Screenshot(string window) {
        Rectangle area;
        if (string.IsNullOrEmpty(window)) area = System.Windows.Forms.Screen.PrimaryScreen.Bounds;
        else {
            var h = Parse(window); current = h; Front(h);
            RECT r; GetWindowRect(h, out r);
            area = Rectangle.FromLTRB(r.L, r.T, r.R, r.B);
            area.Intersect(System.Windows.Forms.SystemInformation.VirtualScreen);
        }
        shotX = area.X; shotY = area.Y;
        shotScale = Math.Min(1.0, 1400.0 / Math.Max(area.Width, area.Height));
        using (var full = new Bitmap(area.Width, area.Height)) {
            using (var g = Graphics.FromImage(full)) g.CopyFromScreen(area.Location, Point.Empty, area.Size);
            using (var small = new Bitmap(full, (int)(area.Width * shotScale), (int)(area.Height * shotScale)))
            using (var m = new MemoryStream()) {
                var codec = Array.Find(ImageCodecInfo.GetImageEncoders(), c => c.MimeType == "image/jpeg");
                var quality = new EncoderParameters(1);
                quality.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, 80L);
                small.Save(m, codec, quality);
                return Convert.ToBase64String(m.ToArray());
            }
        }
    }
    static int X(int x) { return shotX + (int)(x / shotScale); }
    static int Y(int y) { return shotY + (int)(y / shotScale); }
    public static string DescribePoint(int x, int y) {
        var p = new POINT { X = X(x), Y = Y(y) };
        var h = GetAncestor(WindowFromPoint(p), 2);
        if (Ours(h)) throw new Exception("Pulse's own box is in the way there.");
        try { return Describe(AutomationElement.FromPoint(new System.Windows.Point(p.X, p.Y)), h); }
        catch { return "\n\n" + ProcessOf(h) + "\n"; }
    }
    public static string ClickAt(int x, int y, bool twice) { Press(X(x), Y(y), twice); Thread.Sleep(500); return "Clicked."; }

    // The window that will receive typing: never Pulse's own.
    static IntPtr Target() {
        var h = GetForegroundWindow();
        if (Ours(h) || Class(h) == "Progman") { h = Parse(null); Front(h); }
        if (Ours(GetForegroundWindow())) throw new Exception("Could not switch to the app.");
        return h;
    }

    public static string Type(string id, string text) {
        object p;
        if (!string.IsNullOrEmpty(id)) {
            var e = Element(id); var h = WindowOf(e);
            if (Ours(h) || e.Current.IsPassword) throw new Exception("Pulse does not type there.");
            if (e.TryGetCurrentPattern(ValuePattern.Pattern, out p) && !((ValuePattern)p).Current.IsReadOnly) {
                Front(h);
                try { e.SetFocus(); } catch { }
                ((ValuePattern)p).SetValue(text);
                return "Typed it.";
            }
            Front(h); e.SetFocus();
        } else Target();
        var focused = AutomationElement.FocusedElement;
        if (focused != null && (focused.Current.IsPassword || focused.Current.ProcessId == pulse)) throw new Exception("Pulse does not type there.");
        var inputs = new List<INPUT>();
        foreach (char c in text) {
            inputs.Add(new INPUT { type = 1, key = new KEYBDINPUT { scan = c, flags = 4 } });
            inputs.Add(new INPUT { type = 1, key = new KEYBDINPUT { scan = c, flags = 6 } });
        }
        SendInput((uint)inputs.Count, inputs.ToArray(), Marshal.SizeOf(typeof(INPUT)));
        return "Typed it.";
    }

    static readonly Dictionary<string, byte> keys = new Dictionary<string, byte> {
        {"ctrl",0x11},{"shift",0x10},{"alt",0x12},{"enter",0x0D},{"tab",0x09},{"escape",0x1B},{"esc",0x1B},{"space",0x20},
        {"backspace",0x08},{"delete",0x2E},{"up",0x26},{"down",0x28},{"left",0x25},{"right",0x27},{"home",0x24},{"end",0x23},
        {"pageup",0x21},{"pagedown",0x22},{"f1",0x70},{"f2",0x71},{"f4",0x73},{"f5",0x74},{"f6",0x75},{"f11",0x7A},
        {"playpause",0xB3},{"nexttrack",0xB0},{"previoustrack",0xB1},{"volumeup",0xAF},{"volumedown",0xAE},{"mute",0xAD} };

    public static string Keys(string combo) {
        var codes = new List<byte>();
        foreach (var part in combo.ToLowerInvariant().Split('+')) {
            var k = part.Trim(); byte code;
            if (keys.TryGetValue(k, out code)) codes.Add(code);
            else if (k.Length == 1 && char.IsLetterOrDigit(k[0])) codes.Add((byte)char.ToUpperInvariant(k[0]));
            else throw new Exception("Unsupported key: " + k);       // the Windows key is deliberately absent
        }
        if (codes.Count == 1 && codes[0] >= 0xAD && codes[0] <= 0xB3) { } else Target();
        foreach (var c in codes) keybd_event(c, 0, 0, IntPtr.Zero);
        for (int i = codes.Count - 1; i >= 0; i--) keybd_event(codes[i], 0, 2, IntPtr.Zero);
        Thread.Sleep(400);
        return "Pressed " + combo;
    }

    public static string Scroll(string id, bool down) {
        var e = Element(id); var h = WindowOf(e);
        if (Ours(h)) throw new Exception("Not allowed.");
        object p;
        var walker = TreeWalker.ControlViewWalker;
        for (var x = e; x != null; x = walker.GetParent(x))
            if (x.TryGetCurrentPattern(ScrollPattern.Pattern, out p) && ((ScrollPattern)p).Current.VerticallyScrollable) {
                ((ScrollPattern)p).ScrollVertical(down ? ScrollAmount.LargeIncrement : ScrollAmount.LargeDecrement);
                Thread.Sleep(300);
                return "Scrolled.";
            }
        Front(h);
        var r = e.Current.BoundingRectangle;
        SetCursorPos((int)(r.X + r.Width / 2), (int)(r.Y + r.Height / 2));
        mouse_event(0x800, 0, 0, down ? -480 : 480, IntPtr.Zero);
        Thread.Sleep(300);
        return "Scrolled.";
    }

    // Programs running from a folder, used to close a game. force ends them outright.
    public static string CloseFrom(string folder, bool force) {
        var root = folder.TrimEnd('\\') + "\\";
        var running = new List<Process>();
        foreach (var p in Process.GetProcesses()) {
            try { if (p.MainModule.FileName.StartsWith(root, StringComparison.OrdinalIgnoreCase)) running.Add(p); } catch { }
        }
        if (running.Count == 0) return "not running";
        foreach (var p in running) { try { if (force) p.Kill(); else p.CloseMainWindow(); } catch { } }
        Thread.Sleep(force ? 800 : 5000);
        foreach (var p in running) { try { p.Refresh(); if (!p.HasExited && (force || p.MainWindowHandle != IntPtr.Zero)) return "still running"; } catch { } }
        return "closed";
    }
}
'@
[Hands]::Init($PulsePid)
while ($null -ne ($line = [Console]::In.ReadLine())) {
    try {
        $q = $line | ConvertFrom-Json
        $result = switch ($q.cmd) {
            'windows'    { [Hands]::ListWindows() }
            'about'      { [Hands]::About($q.window) }
            'look'       { [Hands]::Look($q.window) }
            'describe'   { [Hands]::DescribeElement($q.element) }
            'focused'    { [Hands]::DescribeFocus() }
            'point'      { [Hands]::DescribePoint($q.x, $q.y) }
            'click'      { [Hands]::Click($q.element) }
            'clickat'    { [Hands]::ClickAt($q.x, $q.y, [bool]$q.double) }
            'type'       { [Hands]::Type($q.element, $q.text) }
            'keys'       { [Hands]::Keys($q.keys) }
            'scroll'     { [Hands]::Scroll($q.element, $q.direction -ne 'up') }
            'focus'      { [Hands]::Focus($q.window) }
            'arrange'    { [Hands]::Arrange($q.window, $q.place) }
            'spotifyplay' { [Hands]::SpotifyPlay($q.uri) }
            'minimize'   { [Hands]::Minimize($q.window) }
            'close'      { [Hands]::Close($q.window) }
            'screenshot' { [Hands]::Screenshot($q.window) }
            'closefrom'  { [Hands]::CloseFrom($q.folder, [bool]$q.force) }
            default      { throw 'Unknown request.' }
        }
        $reply = @{ ok = $true; result = [string]$result }
    } catch {
        $reply = @{ ok = $false; result = $_.Exception.GetBaseException().Message }
    }
    [Console]::Out.WriteLine(($reply | ConvertTo-Json -Compress))
}

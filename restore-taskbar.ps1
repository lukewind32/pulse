# Puts the Windows taskbar back if Pulse ever leaves it hidden. Run it by hand, or Pulse runs a copy
# that waits for Pulse to end (-After) and then tidies up.
param([int]$After = 0, [int]$State = -1)
if ($After) { Wait-Process -Id $After -ErrorAction SilentlyContinue; Start-Sleep -Seconds 2 }
if ($After -and (Get-Process Pulse -ErrorAction SilentlyContinue)) { exit }   # a new Pulse is in charge now
$saved = Join-Path $env:LOCALAPPDATA 'Pulse\taskbar-state'
if ($State -lt 0) { $State = if (Test-Path $saved) { [int](Get-Content $saved) } else { 0 } }
if ($After -and -not (Test-Path $saved)) { exit }                             # Pulse already restored it
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Bar {
    [StructLayout(LayoutKind.Sequential)] struct APPBARDATA { public int size; public IntPtr window; public uint message, edge; public int l, t, r, b; public IntPtr param; }
    [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint message, ref APPBARDATA data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int command);
    public static void Restore(int state) {
        var data = new APPBARDATA();
        data.size = Marshal.SizeOf(typeof(APPBARDATA));
        data.window = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
        data.param = (IntPtr)state;
        SHAppBarMessage(10, ref data);
        foreach (var cls in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
            var w = IntPtr.Zero;
            while ((w = FindWindowEx(IntPtr.Zero, w, cls, null)) != IntPtr.Zero) ShowWindow(w, 8);
        }
    }
}
'@
[Bar]::Restore($State)
Remove-Item $saved -ErrorAction SilentlyContinue

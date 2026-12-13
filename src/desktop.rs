//! Win32 plumbing: putting a window behind the desktop icons, and detecting covered monitors.

use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RDW_ALLCHILDREN,
    RDW_ERASE, RDW_INVALIDATE, RedrawWindow,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn child(parent: HWND, class: &str) -> HWND {
    unsafe { FindWindowExW(parent, null_mut(), wide(class).as_ptr(), null()) }
}

/// The classic layout keeps the icons in a top-level window; the wallpaper goes in the WorkerW after it.
unsafe extern "system" fn find_workerw(top: HWND, out: LPARAM) -> i32 {
    unsafe {
        if !child(top, "SHELLDLL_DefView").is_null() {
            let worker = FindWindowExW(null_mut(), top, wide("WorkerW").as_ptr(), null());
            if !worker.is_null() {
                *(out as *mut HWND) = worker;
                return 0;
            }
        }
        1
    }
}

/// Makes `hwnd` part of the desktop, covering the screen area at (x, y, w, h).
/// Returns the new parent window, or None if Explorer is not ready.
pub fn attach(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) -> Option<HWND> {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if progman.is_null() {
            return None;
        }
        // Asks Explorer to create the layer between the wallpaper and the icons.
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, null_mut());

        // Windows 11 24H2 and later: the icons live directly inside Progman.
        let icons = child(progman, "SHELLDLL_DefView");
        let parent = if !icons.is_null() {
            progman
        } else {
            let mut worker: HWND = null_mut();
            EnumWindows(Some(find_workerw), &mut worker as *mut HWND as LPARAM);
            if worker.is_null() {
                return None;
            }
            worker
        };

        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_CLIPCHILDREN) as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_NOACTIVATE) as isize);
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        SetParent(hwnd, parent);

        let mut origin: RECT = std::mem::zeroed();
        GetWindowRect(parent, &mut origin);
        let after = if icons.is_null() { HWND_TOP } else { icons };
        SetWindowPos(
            hwnd,
            after,
            x - origin.left,
            y - origin.top,
            w,
            h,
            SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        if !icons.is_null() {
            // Keep the static Windows wallpaper underneath ours.
            let worker = child(progman, "WorkerW");
            if !worker.is_null() {
                SetWindowPos(worker, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        Some(parent)
    }
}

unsafe fn class_of(hwnd: HWND) -> String {
    let mut class = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), 64) }.max(0) as usize;
    String::from_utf16_lossy(&class[..len])
}

/// Mouse position, and whether the bare desktop (not some app window) is under it.
pub fn cursor() -> Option<((i32, i32), bool)> {
    unsafe {
        let mut p: POINT = std::mem::zeroed();
        if GetCursorPos(&mut p) == 0 {
            return None;
        }
        let under = WindowFromPoint(p);
        let root = GetAncestor(under, GA_ROOT);
        let desktop = matches!(class_of(root).as_str(), "Progman" | "WorkerW");
        Some(((p.x, p.y), desktop))
    }
}

/// Whether the main mouse button is held, respecting left-handed settings.
pub fn button_down() -> bool {
    unsafe {
        let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(key as i32) < 0
    }
}

pub fn is_alive(hwnd: HWND) -> bool {
    unsafe { IsWindow(hwnd) != 0 }
}

/// Repaints the desktop so no stale frame is left behind after quitting.
pub fn refresh() {
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), null());
        if !progman.is_null() {
            RedrawWindow(progman, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
    }
}

struct Scan {
    pid: u32,
    covered: Vec<(i32, i32)>,
}

unsafe extern "system" fn scan_window(hwnd: HWND, data: LPARAM) -> i32 {
    unsafe {
        let scan = &mut *(data as *mut Scan);
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        // Skip ourselves and click-through overlays, which are full screen but see-through.
        if pid == scan.pid || ex & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) != 0 {
            return 1;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut cloaked as *mut u32 as *mut _, 4);
        if cloaked != 0 {
            return 1;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), 64).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        if class == "Progman" || class == "WorkerW" {
            return 1;
        }

        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
        let m = info.rcMonitor;
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let fullscreen = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
        if fullscreen || IsZoomed(hwnd) != 0 {
            scan.covered.push((m.left, m.top));
        }
        1
    }
}

/// Top-left corners of the monitors that a maximized or full-screen window is hiding.
pub fn covered_monitors() -> Vec<(i32, i32)> {
    let mut scan = Scan { pid: unsafe { GetCurrentProcessId() }, covered: Vec::new() };
    unsafe { EnumWindows(Some(scan_window), &mut scan as *mut Scan as LPARAM) };
    scan.covered
}

/// A game, video or presentation fills the screen: the window in front covers its whole monitor, taskbar
/// and all. (Windows' own "busy" signal is no use here, as it counts the wallpaper.)
pub fn full_screen() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, class.as_mut_ptr(), 64).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        if pid == GetCurrentProcessId() || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let caption = GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        if IsZoomed(window) != 0 && caption {
            return false; // an ordinary maximized window, on a screen without a taskbar
        }
        let mut rect: RECT = std::mem::zeroed();
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetWindowRect(window, &mut rect) == 0
            || GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0
        {
            return false;
        }
        let screen = monitor.rcMonitor;
        rect.left <= screen.left && rect.top <= screen.top && rect.right >= screen.right && rect.bottom >= screen.bottom
    }
}

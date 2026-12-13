//! Hides the desktop icons and brings them back while the pointer is at the tab or among them. Only the
//! window that draws them is hidden: no file, position or Windows setting changes.

use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const COUNT: u32 = 0x1004; // LVM_GETITEMCOUNT
const ITEM_RECT: u32 = 0x100E; // LVM_GETITEMRECT

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The list that draws the icons. It lives in Progman, or on some setups in a WorkerW window.
fn list() -> Option<HWND> {
    let (view_class, list_class, worker_class) = (wide("SHELLDLL_DefView"), wide("SysListView32"), wide("WorkerW"));
    unsafe {
        let progman = FindWindowW(wide("Progman").as_ptr(), std::ptr::null());
        let mut view = FindWindowExW(progman, std::ptr::null_mut(), view_class.as_ptr(), std::ptr::null());
        let mut worker = std::ptr::null_mut();
        while view.is_null() {
            worker = FindWindowExW(std::ptr::null_mut(), worker, worker_class.as_ptr(), std::ptr::null());
            if worker.is_null() {
                return None;
            }
            view = FindWindowExW(worker, std::ptr::null_mut(), view_class.as_ptr(), std::ptr::null());
        }
        let list = FindWindowExW(view, std::ptr::null_mut(), list_class.as_ptr(), std::ptr::null());
        (!list.is_null()).then_some(list)
    }
}

pub fn show(on: bool) {
    if let Some(list) = list() {
        unsafe {
            if (IsWindowVisible(list) != 0) != on {
                ShowWindow(list, if on { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }
}

/// Where each icon is on screen. The list belongs to Explorer, so the answers are read from its memory.
fn places() -> Vec<RECT> {
    let Some(list) = list() else { return Vec::new() };
    let mut out = Vec::new();
    unsafe {
        let ask = |message: u32, wparam: usize, lparam: isize| {
            let mut answer = 0usize;
            SendMessageTimeoutW(list, message, wparam, lparam, SMTO_ABORTIFHUNG, 200, &mut answer);
            answer
        };
        let mut pid = 0;
        GetWindowThreadProcessId(list, &mut pid);
        let explorer = OpenProcess(PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE, 0, pid);
        if explorer.is_null() {
            return out;
        }
        let size = std::mem::size_of::<RECT>();
        let shared = VirtualAllocEx(explorer, std::ptr::null(), size, MEM_COMMIT, PAGE_READWRITE);
        if !shared.is_null() {
            for index in 0..ask(COUNT, 0, 0).min(500) {
                let mut rect: RECT = std::mem::zeroed(); // left = 0 asks for the whole icon and label
                if WriteProcessMemory(explorer, shared, (&raw const rect).cast(), size, std::ptr::null_mut()) == 0
                    || ask(ITEM_RECT, index, shared as isize) == 0
                    || ReadProcessMemory(explorer, shared, (&raw mut rect).cast(), size, std::ptr::null_mut()) == 0
                {
                    continue;
                }
                let mut corner = POINT { x: rect.left, y: rect.top };
                ClientToScreen(list, &mut corner);
                let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
                out.push(RECT { left: corner.x, top: corner.y, right: corner.x + w, bottom: corner.y + h });
            }
            VirtualFreeEx(explorer, shared, 0, MEM_RELEASE);
        }
        CloseHandle(explorer);
    }
    out
}

/// A menu opened from an icon.
fn over_menu(x: i32, y: i32) -> bool {
    unsafe {
        let window = WindowFromPoint(POINT { x, y });
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, class.as_mut_ptr(), 64).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        class == "#32768" || class.contains("Popup") || class.contains("Xaml")
    }
}

#[derive(Default)]
pub struct Icons {
    hiding: bool, // Pulse is in charge of the icons
    shown: bool,  // and they are revealed just now
    places: Vec<RECT>,
    away: Option<Instant>,
    checked: Option<Instant>,
}

impl Icons {
    /// Called many times a second. `tab` is the corner that reveals; `bare` means the desktop itself
    /// is under the pointer. Returns the new state when the icons appear or disappear.
    pub fn update(&mut self, enabled: bool, at: (i32, i32), bare: bool, button: bool, tab: RECT) -> Option<bool> {
        if !enabled {
            let was = self.shown;
            self.restore();
            return was.then_some(false);
        }
        self.hiding = true;
        let (x, y) = at;
        let inside = |r: &RECT, edge: i32| x >= r.left - edge && x < r.right + edge && y >= r.top - edge && y < r.bottom + edge;
        let on_tab = bare && inside(&tab, 0);
        if !self.shown {
            // Checked now and then, in case something else showed them again.
            if self.checked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                self.checked = Some(Instant::now());
                show(false);
            }
            if !on_tab {
                return None;
            }
            self.places = places();
            self.shown = true;
            self.away = None;
            show(true);
            return Some(true);
        }
        let near = on_tab || button || self.places.iter().any(|r| inside(r, 60)) || over_menu(x, y);
        if near {
            self.away = None;
            return None;
        }
        if self.away.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(900) {
            return None;
        }
        self.shown = false;
        show(false);
        Some(false)
    }

    /// Puts the icons back, if Pulse hid them.
    pub fn restore(&mut self) {
        if self.hiding {
            self.hiding = false;
            self.shown = false;
            show(true);
        }
    }
}

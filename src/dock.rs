//! The glass dock that stands in for the Windows taskbar on the main screen. It slides up when the
//! pointer touches the bottom edge. The list of apps comes from apps.rs.
//!
//! The Windows taskbar is only hidden once the dock is working, and is put back when Pulse quits, or
//! by the guard (guard.rs) if Pulse is ended some other way. restore-taskbar.ps1 does it by hand.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use serde_json::Value;
use tao::dpi::{LogicalSize, PhysicalSize};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::keybd_event;
use windows_sys::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use wry::{WebContext, WebView};

use crate::{AppEvent, apps, desktop, low_memory, webview_builder};

// How long the page takes to slide away before its window is hidden.
const LEAVING: Duration = Duration::from_millis(220);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Pulse").join(name)
}

// ---------------------------------------------------------------- the Windows taskbar

/// The taskbar on the main screen and on any others.
fn taskbars() -> Vec<HWND> {
    let mut out = Vec::new();
    unsafe {
        for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
            let class = wide(class);
            let mut window = std::ptr::null_mut();
            loop {
                window = FindWindowExW(std::ptr::null_mut(), window, class.as_ptr(), std::ptr::null());
                if window.is_null() {
                    break;
                }
                out.push(window);
            }
        }
    }
    out
}

fn appbar(message: u32, state: u32) -> u32 {
    unsafe {
        let mut data: APPBARDATA = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        data.hWnd = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        data.lParam = state as isize;
        SHAppBarMessage(message, &mut data) as u32
    }
}

/// What the taskbar was set to before Pulse touched it. Kept in a file, so a restart does not mistake
/// Pulse's own change for the user's choice.
fn original_state() -> u32 {
    let file = data("taskbar-state");
    if let Some(saved) = std::fs::read_to_string(&file).ok().and_then(|s| s.trim().parse().ok()) {
        return saved;
    }
    let state = appbar(ABM_GETSTATE, 0);
    let _ = std::fs::write(file, state.to_string());
    state
}

fn set_taskbar(visible: bool) {
    for window in taskbars() {
        unsafe {
            if (IsWindowVisible(window) != 0) != visible {
                ShowWindow(window, if visible { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }
}

/// Puts the taskbar back as it was, if Pulse ever changed it.
pub fn put_back() {
    if data("taskbar-state").is_file() {
        appbar(ABM_SETSTATE, original_state());
        set_taskbar(true);
        let _ = std::fs::remove_file(data("taskbar-state"));
    }
}

fn press(keys: &[u8]) {
    unsafe {
        for &k in keys {
            keybd_event(k, 0, 0, 0);
        }
        for &k in keys.iter().rev() {
            keybd_event(k, 0, 2, 0);
        }
    }
}

// ---------------------------------------------------------------- the dock

pub struct Dock {
    webview: WebView,
    window: Window,
    helper: Option<Sender<String>>,
    items: String,        // the last list, for when the page loads
    size: (f64, f64),     // of the page's content
    screen: (i32, i32),   // main monitor
    hidden_bar: bool,     // the Windows taskbar is currently replaced
    shown: bool,
    leaving: Option<Instant>, // sliding away, window still up
    menu: bool,
    away: Option<Instant>,
    peek: Option<Instant>, // the real taskbar is being shown; since when the pointer left it
    checked: Instant,
}

impl Dock {
    pub fn create(
        target: &EventLoopWindowTarget<AppEvent>,
        context: &mut WebContext,
        proxy: &EventLoopProxy<AppEvent>,
        screen: (i32, i32),
    ) -> Option<Dock> {
        let window = WindowBuilder::new()
            .with_title("Pulse Dock")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_no_redirection_bitmap(true) // nothing behind the page, so it is truly see-through
            .with_undecorated_shadow(false)
            .with_resizable(false)
            .with_focused(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(600.0, 68.0))
            .build(target)
            .ok()?;
        let handle = window.hwnd() as HWND;
        // Clicking the dock must not take focus from the app in use, so a second click can minimize it.
        unsafe {
            let style = GetWindowLongW(handle, GWL_EXSTYLE);
            SetWindowLongW(handle, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as i32);
        }
        let ipc = proxy.clone();
        let room = f64::from(screen.0) / window.scale_factor() - 32.0;
        let webview = webview_builder(context, "dock.html", format!("window.__ROOM__ = {room}; window.__ORDER__ = {};",
                                                       std::fs::read_to_string(data("dock-order.json")).ok()
                                                           .filter(|s| serde_json::from_str::<Vec<String>>(s).is_ok())
                                                           .unwrap_or_else(|| "[]".into())))
            .with_transparent(true)
            .with_focused(false)
            .with_ipc_handler(move |request| {
                let _ = ipc.send_event(AppEvent::Dock(request.into_body()));
            })
            .build(&window)
            .ok()?;
        low_memory(&webview, true);
        Some(Dock {
            webview,
            window,
            helper: None,
            items: String::new(),
            size: (0.0, 0.0),
            screen,
            hidden_bar: false,
            shown: false,
            leaving: None,
            menu: false,
            away: None,
            peek: None,
            checked: Instant::now(),
        })
    }

    fn run(&self, call: &str) {
        let _ = self.webview.evaluate_script(&format!("window.dock?.{call}"));
    }

    fn start_helper(&mut self, proxy: &EventLoopProxy<AppEvent>) {
        let events = proxy.clone();
        self.helper = Some(apps::start(move |line| {
            let _ = events.send_event(AppEvent::DockItems(line));
        }));
    }

    pub fn set_items(&mut self, line: String) {
        if line.starts_with("{\"previews\"") {
            self.run(&format!("previews({line})"));
            return;
        }
        self.items = line;
        self.run(&format!("items({})", self.items));
    }

    fn command(&mut self, line: &str) {
        if let Some(helper) = &self.helper {
            let _ = helper.send(line.to_string());
        }
    }

    /// A message from the dock's page. Returns "pulse" or "settings" for the app to handle.
    pub fn message(&mut self, body: &str) -> Option<&'static str> {
        let m: Value = serde_json::from_str(body).ok()?;
        match m["type"].as_str()? {
            "ready" => {
                if !self.items.is_empty() {
                    self.run(&format!("items({})", self.items));
                }
            }
            "size" => {
                let size = (m["width"].as_f64()?.clamp(200.0, 8000.0), m["height"].as_f64()?.clamp(40.0, 700.0));
                if size != self.size {
                    self.size = size;
                    if self.shown {
                        self.place(true);
                    }
                }
            }
            "menu" => self.menu = m["open"] == true,
            "order" => {
                let keys: Vec<String> = serde_json::from_value(m["keys"].clone()).ok()?;
                let _ = std::fs::write(data("dock-order.json"), serde_json::to_string(&keys).ok()?);
            }
            "volume" => press(&[if m["up"] == true { 0xAF } else { 0xAE }]),
            "command" => self.command(m["line"].as_str()?),
            "pulse" => {
                self.hide();
                return Some("pulse");
            }
            "settings" => {
                self.hide();
                return Some("settings");
            }
            key @ ("start" | "search" | "quick" | "notify") => {
                self.hide();
                const WIN: u8 = 0x5B;
                match key {
                    "start" => press(&[WIN]),
                    "search" => press(&[WIN, b'S']),
                    "quick" => press(&[WIN, b'A']),
                    _ => press(&[WIN, b'N']),
                }
            }
            "tray" => {
                // Bring the real taskbar back until the pointer leaves it.
                self.hide();
                appbar(ABM_SETSTATE, original_state() & !ABS_AUTOHIDE);
                set_taskbar(true);
                self.peek = Some(Instant::now() + Duration::from_secs(2));
            }
            _ => {}
        }
        None
    }

    fn place(&self, visible: bool) {
        let scale = self.window.scale_factor();
        let (width, height) = ((self.size.0 * scale) as i32, (self.size.1 * scale) as i32);
        let width = width.min(self.screen.0);
        self.window.set_inner_size(PhysicalSize::new(width, height));
        let flags = SWP_NOACTIVATE | if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
        unsafe {
            SetWindowPos(self.window.hwnd() as _, HWND_TOPMOST, (self.screen.0 - width) / 2,
                         self.screen.1 - height - (8.0 * scale) as i32, width, height, flags);
        }
    }

    fn hide(&mut self) {
        if self.shown {
            self.shown = false;
            self.menu = false;
            self.run("hidden()");
            self.leaving = Some(Instant::now()); // the window goes once the page has slid away
        }
    }

    fn gone(&mut self) {
        self.leaving = None;
        self.place(false);
        low_memory(&self.webview, true);
    }

    /// Called many times a second.
    pub fn update(&mut self, enabled: bool, at: (i32, i32), button: bool, proxy: &EventLoopProxy<AppEvent>) {
        if !enabled {
            self.restore();
            return;
        }
        if self.helper.is_none() {
            self.start_helper(proxy);
        }
        if self.leaving.is_some_and(|since| since.elapsed() >= LEAVING) {
            self.gone();
        }
        if self.items.is_empty() || self.size.0 == 0.0 {
            return; // keep the Windows taskbar until there is something to replace it with
        }
        let (x, y) = at;
        if let Some(since) = self.peek {
            let mut rect: RECT = unsafe { std::mem::zeroed() };
            let near = taskbars().iter().any(|&w| unsafe {
                GetWindowRect(w, &mut rect) != 0 && x >= rect.left && x < rect.right && y >= rect.top - 60 && y < rect.bottom
            });
            if near || button {
                self.peek = Some(Instant::now());
            } else if Instant::now().saturating_duration_since(since) > Duration::from_millis(1500) {
                self.peek = None;
                self.hidden_bar = false;
            }
            return;
        }

        if !self.hidden_bar || self.checked.elapsed() > Duration::from_millis(400) {
            self.checked = Instant::now();
            original_state(); // remembered before anything changes
            if !self.hidden_bar {
                appbar(ABM_SETSTATE, ABS_AUTOHIDE); // lets maximized windows use the space
                self.hidden_bar = true;
            }
            set_taskbar(false);
        }

        let (width, height) = self.screen;
        if !self.shown {
            if y >= height - 2 && x >= 0 && x < width && !button && !desktop::full_screen() {
                self.shown = true;
                self.away = None;
                self.leaving = None;
                low_memory(&self.webview, false);
                self.place(true);
                self.run("shown()");
            }
            return;
        }
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(self.window.hwnd() as _, &mut rect) };
        let near = x >= rect.left - 16 && x < rect.right + 16 && y >= rect.top - 16 && y < height;
        if near || button {
            self.away = None;
        } else if self.away.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(if self.menu { 1200 } else { 450 }) {
            self.hide();
        }
    }

    /// Puts the Windows taskbar back the way it was.
    pub fn restore(&mut self) {
        self.hide();
        if self.leaving.is_some() {
            self.gone(); // no time for the animation
        }
        self.peek = None;
        self.helper = None; // its thread ends by itself
        self.items.clear();
        if self.hidden_bar || data("taskbar-state").is_file() {
            self.hidden_bar = false;
            appbar(ABM_SETSTATE, original_state());
            set_taskbar(true);
            let _ = std::fs::remove_file(data("taskbar-state"));
        }
    }
}

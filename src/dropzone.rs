//! The wallpaper cannot receive a dragged file (the desktop sits above it), so while something is being
//! dragged over the orb, a small see-through window appears there to catch it.


use std::time::{Duration, Instant};

use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use wry::{DragDropEvent, WebContext, WebView};

use crate::{AppEvent, low_memory, webview_builder};

pub struct DropZone {
    webview: WebView,
    window: Window,
    over: Option<(i32, i32, i32)>, // the orb it is covering
    from: (i32, i32),              // where the button went down
    dragging: bool,
    released: Option<Instant>,
}

impl DropZone {
    pub fn create(target: &EventLoopWindowTarget<AppEvent>, context: &mut WebContext, proxy: &EventLoopProxy<AppEvent>) -> Option<DropZone> {
        let window = WindowBuilder::new()
            .with_title("Pulse")
            .with_decorations(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_undecorated_shadow(false)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_focused(false)
            .with_visible(false)
            .build(target)
            .ok()?;
        let handle = window.hwnd() as _;
        unsafe {
            let style = GetWindowLongW(handle, GWL_EXSTYLE);
            SetWindowLongW(handle, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as i32);
        }
        let events = proxy.clone();
        let webview = webview_builder(context, "drop.html", String::new())
            .with_transparent(true)
            .with_focused(false)
            .with_drag_drop_handler(move |event| {
                if let DragDropEvent::Drop { paths, .. } = event {
                    let _ = events.send_event(AppEvent::Dropped(paths));
                }
                true
            })
            .build(&window)
            .ok()?;
        low_memory(&webview, true);
        Some(DropZone { webview, window, over: None, from: (0, 0), dragging: false, released: None })
    }

    pub fn hide(&mut self) {
        if self.over.take().is_some() {
            self.released = None;
            unsafe { ShowWindow(self.window.hwnd() as _, SW_HIDE) };
            low_memory(&self.webview, true);
        }
    }

    /// Called many times a second with the orbs on screen.
    pub fn update(&mut self, at: (i32, i32), down: bool, was_down: bool, orbs: impl Iterator<Item = (i32, i32, i32)> + Clone) {
        let within = |(x, y, r): (i32, i32, i32), reach: i32| (at.0 - x).pow(2) + (at.1 - y).pow(2) <= (r * reach / 10).pow(2);
        if down && !was_down {
            self.from = at;
            // a press on the orb itself is a click, not a drag
            self.dragging = !orbs.clone().any(|o| within(o, 16));
        }
        if !down {
            if was_down && self.over.is_some() {
                self.released = Some(Instant::now()); // give the drop a moment to arrive
            }
            if self.released.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
                self.hide();
            }
            return;
        }
        match self.over {
            Some(orb) => {
                if !within(orb, 30) {
                    self.hide();
                }
            }
            None => {
                let moved = (at.0 - self.from.0).abs() + (at.1 - self.from.1).abs() > 12;
                let Some(orb) = orbs.clone().find(|&o| within(o, 18)).filter(|_| self.dragging && moved) else { return };
                self.over = Some(orb);
                low_memory(&self.webview, false);
                let size = orb.2 * 5;
                self.window.set_inner_size(PhysicalSize::new(size, size));
                self.window.set_outer_position(PhysicalPosition::new(orb.0 - size / 2, orb.1 - size / 2));
                unsafe {
                    SetWindowPos(self.window.hwnd() as _, HWND_TOPMOST, orb.0 - size / 2, orb.1 - size / 2, size, size, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
        }
    }
}




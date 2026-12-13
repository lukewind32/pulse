//! The dock's view of the taskbar: what is pinned and what is open, with icons, and acting on clicks.
//! Runs on its own thread and reports a line of JSON whenever something changes.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};
use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::core::{GUID, HSTRING, Interface, PWSTR};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::keybd_event;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
const LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Copies a string Windows allocated for us, and frees it.
unsafe fn take(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

struct Pin {
    name: String,
    launch: String,
    app_id: String,
    target: String,
}

struct Win {
    handle: HWND,
    title: String,
    app_id: String,
    exe: String,
    front: bool,
}

struct Item {
    key: String,
    name: String,
    launch: String,
    pinned: bool,
    windows: Vec<Win>,
}

// ------------------------------------------------------------ pins, in the taskbar's own order

fn favorites() -> Vec<u8> {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband");
    let value = wide("Favorites");
    let get = |data: *mut c_void, size: &mut u32| unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), data, size) == 0
    };
    let mut size = 0;
    if !get(std::ptr::null_mut(), &mut size) {
        return Vec::new();
    }
    let mut data = vec![0u8; size as usize];
    if !get(data.as_mut_ptr().cast(), &mut size) {
        return Vec::new();
    }
    data.truncate(size as usize);
    data
}

fn pin(list: &[u8]) -> Option<Pin> {
    unsafe {
        // copied, because the list inside the registry value is not aligned
        let memory = CoTaskMemAlloc(list.len());
        if memory.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(list.as_ptr(), memory.cast(), list.len());
        let item: windows::core::Result<IShellItem> = SHCreateItemFromIDList(memory as *const ITEMIDLIST);
        CoTaskMemFree(Some(memory));
        let item = item.ok()?;
        let mut name = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(|p| take(p)).unwrap_or_default();
        let path = item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).map(|p| take(p)).unwrap_or_default();
        let more: IShellItem2 = item.cast().ok()?;
        let mut app_id = more.GetString(&APP_ID).map(|p| take(p)).unwrap_or_default();
        let target = more.GetString(&LINK_TARGET).map(|p| take(p)).unwrap_or_default();
        let mut launch = path.clone();
        if path.starts_with("::") || path.contains('!') && !path.contains(':') {
            // a Store app: only its id is recorded
            app_id = path.rsplit('\\').next().unwrap_or_default().to_string();
            launch = format!(r"shell:AppsFolder\{app_id}");
        }
        if name.to_lowercase().ends_with(".lnk") {
            name.truncate(name.len() - 4);
        }
        Some(Pin { name, launch, app_id, target })
    }
}

fn pins() -> Vec<Pin> {
    let blob = favorites();
    let mut pins = Vec::new();
    let mut at = 0;
    while at + 5 < blob.len() && blob[at] != 0xFF {
        let length = i32::from_le_bytes([blob[at + 1], blob[at + 2], blob[at + 3], blob[at + 4]]);
        at += 5;
        if length <= 0 || at + length as usize > blob.len() {
            break;
        }
        pins.extend(pin(&blob[at..at + length as usize]));
        at += length as usize;
    }
    pins
}

// ------------------------------------------------------------ open windows

fn window_app_id(h: HWND) -> String {
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(windows::Win32::Foundation::HWND(h)) else { return String::new() };
        let Ok(value): windows::core::Result<PROPVARIANT> = store.GetValue(&APP_ID) else { return String::new() };
        let inner = &value.Anonymous.Anonymous;
        if inner.vt == VT_LPWSTR { inner.Anonymous.pwszVal.to_string().unwrap_or_default() } else { String::new() }
    }
}

fn program(h: HWND) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut name = [0u16; 600];
        let mut length = name.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        if ok { text(&name[..length as usize]) } else { String::new() }
    }
}

unsafe extern "system" fn collect(h: HWND, list: LPARAM) -> i32 {
    unsafe {
        let list = &mut *(list as *mut Vec<Win>);
        if IsWindowVisible(h) == 0 {
            return 1;
        }
        let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(h, 14, (&raw mut cloaked).cast(), 4);
        let app = style & WS_EX_APPWINDOW != 0;
        if cloaked != 0 || !app && (style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 || !GetWindow(h, GW_OWNER).is_null()) {
            return 1;
        }
        let mut title = [0u16; 300];
        GetWindowTextW(h, title.as_mut_ptr(), 300);
        let title = text(&title);
        let mut class = [0u16; 100];
        GetClassNameW(h, class.as_mut_ptr(), 100);
        if title.is_empty() || text(&class) == "Progman" {
            return 1;
        }
        let exe = program(h);
        if exe.to_lowercase().ends_with(r"\pulse.exe") && (title == "Pulse" || title == "Pulse Dock") {
            return 1;
        }
        let mut app_id = window_app_id(h);
        if app_id.is_empty() && exe.to_lowercase().ends_with(r"\explorer.exe") {
            app_id = "Microsoft.Windows.Explorer".into();
        }
        // a minimized window can still hold focus
        let front = h == GetForegroundWindow() && IsIconic(h) == 0;
        list.push(Win { handle: h, title, app_id, exe, front });
        1
    }
}

fn open_windows() -> Vec<Win> {
    let mut list = Vec::new();
    unsafe { EnumWindows(Some(collect), &mut list as *mut Vec<Win> as LPARAM) };
    list
}

/// What a program calls itself, from its version information.
fn description(exe: &str) -> Option<String> {
    let file = wide(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(file.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(file.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let query = |path: &str| {
            let (mut at, mut length) = (std::ptr::null_mut::<c_void>(), 0u32);
            let ok = VerQueryValueW(data.as_ptr().cast(), wide(path).as_ptr(), &mut at, &mut length) != 0;
            (ok && length > 0).then_some((at as *const u16, length as usize))
        };
        let (language, _) = query(r"\VarFileInfo\Translation")?;
        let block = format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", *language, *language.add(1));
        let (at, length) = query(&block)?;
        let name = text(std::slice::from_raw_parts(at, length));
        (!name.trim().is_empty()).then_some(name)
    }
}

fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && a.to_lowercase() == b.to_lowercase()
}

/// Pins first, then other open apps, which keep their place in `order`.
fn items(order: &mut Vec<String>) -> Vec<Item> {
    let pins = pins();
    let mut items: Vec<Item> = pins
        .iter()
        .map(|p| Item { key: format!("pin:{}", p.name), name: p.name.clone(), launch: p.launch.clone(), pinned: true, windows: Vec::new() })
        .collect();
    let mut others: Vec<(String, Item)> = Vec::new(); // by id, in the order first seen
    for w in open_windows() {
        let stem = Path::new(&w.exe).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let found = pins
            .iter()
            .position(|p| same(&p.app_id, &w.app_id))
            .or_else(|| pins.iter().position(|p| same(&p.target, &w.exe) && (p.app_id.is_empty() || w.app_id.is_empty())))
            // a pin can point at an older install of the same program, so fall back to its name
            .or_else(|| pins.iter().position(|p| same(&p.name, stem)));
        if let Some(i) = found {
            items[i].windows.push(w);
            continue;
        }
        let id = [&w.app_id, &w.exe, &w.title].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
        let at = match others.iter().position(|(other, _)| same(other, &id)) {
            Some(at) => at,
            None => {
                let store = w.app_id.contains('!').then(|| format!(r"shell:AppsFolder\{}", w.app_id));
                let name = match &store {
                    Some(_) => w.title.clone(),
                    None => description(&w.exe).unwrap_or_else(|| w.title.clone()),
                };
                let launch = store.unwrap_or_else(|| w.exe.clone());
                others.push((id.clone(), Item { key: format!("app:{id}"), name, launch, pinned: false, windows: Vec::new() }));
                others.len() - 1
            }
        };
        others[at].1.windows.push(w);
    }
    for (_, item) in &others {
        if !order.contains(&item.key) {
            order.push(item.key.clone());
        }
    }
    order.retain(|key| others.iter().any(|(_, item)| item.key == *key));
    let mut others: Vec<Item> = others.into_iter().map(|(_, item)| item).collect();
    others.sort_by_key(|item| order.iter().position(|key| *key == item.key));
    items.extend(others);
    for item in &mut items {
        item.windows.sort_by_key(|w| w.handle as isize);
    }
    items
}

// ------------------------------------------------------------ pictures

/// Encodes 32-bit pixels (blue, green, red, alpha) as a PNG, or without the alpha as a JPEG.
unsafe fn encode(factory: &IWICImagingFactory, pixels: &[u8], width: u32, height: u32, png: bool) -> windows::core::Result<String> {
    unsafe {
        let (container, format, data, stride) = if png {
            (GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA, pixels.to_vec(), width * 4)
        } else {
            let rgb = pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            (GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR, rgb, width * 3)
        };
        let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
        let encoder = factory.CreateEncoder(&container, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(windows::core::Error::from_thread)?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut used = format;
        frame.SetPixelFormat(&mut used)?;
        frame.WritePixels(height, stride, &data)?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out = vec![0u8; stat.cbSize as usize];
        let mut read = 0;
        stream.Read(out.as_mut_ptr().cast(), out.len() as u32, Some(&mut read)).ok()?;
        out.truncate(read as usize);
        let kind = if png { "png" } else { "jpeg" };
        Ok(format!("data:image/{kind};base64,{}", crate::tts::base64(&out)))
    }
}

fn header(width: i32, height: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height, // top row first
        biPlanes: 1,
        biBitCount: 32,
        ..info.bmiHeader
    };
    info
}

fn icon(factory: &IWICImagingFactory, source: &str) -> Option<String> {
    unsafe {
        let shell: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(source), None).ok()?;
        let bitmap = shell.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let handle = bitmap.0 as HBITMAP;
        let mut shape: BITMAP = std::mem::zeroed();
        GetObjectW(handle, std::mem::size_of::<BITMAP>() as i32, (&raw mut shape).cast());
        let (w, h) = (shape.bmWidth, shape.bmHeight);
        let mut bits = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
        let mut info = header(w, h);
        let dc = GetDC(std::ptr::null_mut());
        let rows = GetDIBits(dc, handle, 0, h as u32, bits.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), dc);
        DeleteObject(handle);
        if rows == 0 || bits.is_empty() {
            return None;
        }
        if bits.chunks_exact(4).all(|p| p[3] == 0) {
            bits.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        // the shell's colours are already multiplied by alpha; a PNG's are not
        for p in bits.chunks_exact_mut(4) {
            let a = u32::from(p[3]);
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = (u32::from(*c) * 255 / a).min(255) as u8;
                }
            }
        }
        encode(factory, &bits, w as u32, h as u32, true).ok()
    }
}

/// A small picture of a window as it is now. Minimized and frozen windows have none.
fn picture(factory: &IWICImagingFactory, h: HWND) -> Option<String> {
    unsafe {
        if IsIconic(h) != 0 || IsHungAppWindow(h) != 0 {
            return None;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut r) == 0 || r.right - r.left < 40 || r.bottom - r.top < 40 {
            return None;
        }
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        let mut data = std::ptr::null_mut();
        let info = header(width, height);
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, std::ptr::null_mut(), 0);
        let mut full = Vec::new();
        if !bitmap.is_null() && !data.is_null() {
            let before = SelectObject(dc, bitmap);
            if PrintWindow(h, dc, 2) != 0 {
                GdiFlush();
                full = std::slice::from_raw_parts(data as *const u8, (width * height * 4) as usize).to_vec();
            }
            SelectObject(dc, before);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        if full.is_empty() {
            return None;
        }
        // without the invisible borders
        let (mut left, mut top, mut right, mut bottom) = (0, 0, width, height);
        let mut seen: RECT = std::mem::zeroed();
        if DwmGetWindowAttribute(h, 9, (&raw mut seen).cast(), 16) == 0 {
            (left, top) = ((seen.left - r.left).max(0), (seen.top - r.top).max(0));
            (right, bottom) = ((seen.right - r.left).min(width), (seen.bottom - r.top).min(height));
        }
        let (w, h) = (right - left, bottom - top);
        if w < 10 || h < 10 {
            return None;
        }
        let crop: Vec<u8> = (top..bottom)
            .flat_map(|y| {
                let start = ((y * width + left) * 4) as usize;
                full[start..start + (w * 4) as usize].iter().copied()
            })
            .collect();
        let scale = f64::min(400.0 / f64::from(w), 240.0 / f64::from(h));
        let (sw, sh) = (((f64::from(w) * scale) as u32).max(1), ((f64::from(h) * scale) as u32).max(1));
        let whole = factory.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppBGR, w as u32 * 4, &crop).ok()?;
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&whole, sw, sh, WICBitmapInterpolationModeFant).ok()?;
        let mut small = vec![0u8; (sw * sh * 4) as usize];
        scaler.CopyPixels(std::ptr::null(), sw * 4, &mut small).ok()?;
        encode(factory, &small, sw, sh, false).ok()
    }
}

// ------------------------------------------------------------ output and commands

fn describe(items: &[Item], mut icons: Option<&mut dyn FnMut(&str) -> String>) -> Value {
    let list: Vec<Value> = items
        .iter()
        .map(|item| {
            let windows: Vec<Value> = item.windows.iter().map(|w| json!({ "id": w.handle as isize, "title": w.title, "front": w.front })).collect();
            let mut out = json!({ "key": item.key, "name": item.name, "pinned": item.pinned, "windows": windows });
            if let Some(icon) = icons.as_mut() {
                out["icon"] = json!(icon(&item.launch));
            }
            out
        })
        .collect();
    json!({ "items": list })
}

fn activate(h: HWND) {
    unsafe {
        if IsWindow(h) == 0 {
            return;
        }
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        keybd_event(0x12, 0, 0, 0); // a tap of Alt lets a background program switch windows
        SetForegroundWindow(h);
        keybd_event(0x12, 0, 2, 0);
    }
}

fn launch(item: &Item) {
    let _ = crate::actions::shell_open(&item.launch);
}

/// click <key> | new <key> | activate <window> | close <window> | preview <key>
fn command(line: &str, order: &mut Vec<String>, factory: &IWICImagingFactory, send: &impl Fn(String)) {
    let Some((what, argument)) = line.split_once(' ') else { return };
    if what == "activate" || what == "close" {
        let Ok(id) = argument.parse::<isize>() else { return };
        if what == "activate" {
            activate(id as HWND);
        } else {
            unsafe { PostMessageW(id as HWND, WM_CLOSE, 0, 0) };
        }
        return;
    }
    let all = items(order);
    let Some(item) = all.iter().find(|i| i.key == argument) else { return };
    match what {
        "preview" => {
            let pictures: serde_json::Map<String, Value> = item
                .windows
                .iter()
                .take(12)
                .map(|w| ((w.handle as isize).to_string(), json!(picture(factory, w.handle).unwrap_or_default())))
                .collect();
            send(json!({ "previews": pictures }).to_string());
        }
        "new" => launch(item),
        "click" => match item.windows.first() {
            None => launch(item),
            Some(w) if w.front => unsafe {
                ShowWindow(w.handle, SW_MINIMIZE);
            },
            Some(w) => activate(w.handle),
        },
        _ => {}
    }
}

/// Starts the watching thread. It ends when the returned sender is dropped.
pub fn start(send: impl Fn(String) + Send + 'static) -> Sender<String> {
    let (commands, queue) = channel::<String>();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Ok(factory) = CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_ALL) {
            let mut order = Vec::new();
            let mut icons: HashMap<String, String> = HashMap::new();
            let mut last = Value::Null;
            let mut waiting: Option<String> = None;
            loop {
                while let Some(line) = waiting.take().or_else(|| queue.try_recv().ok()) {
                    command(&line, &mut order, &factory, &send);
                    if !line.starts_with("preview ") {
                        std::thread::sleep(Duration::from_millis(150));
                    }
                }
                let all = items(&mut order);
                let brief = describe(&all, None);
                if brief != last {
                    last = brief;
                    let mut find = |source: &str| {
                        icons.entry(source.to_string()).or_insert_with(|| icon(&factory, source).unwrap_or_default()).clone()
                    };
                    send(describe(&all, Some(&mut find)).to_string());
                }
                match queue.recv_timeout(Duration::from_millis(600)) {
                    Ok(line) => waiting = Some(line),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        }
        CoUninitialize();
    });
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what the dock would show on this PC, and checks the icons and pictures encode:
    /// cargo test --release lists_this_pc -- --ignored --nocapture
    #[test]
    #[ignore]
    fn lists_this_pc() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_ALL).unwrap();
            let all = items(&mut Vec::new());
            println!("{}", describe(&all, None));
            let icons = all.iter().filter(|i| icon(&factory, &i.launch).is_some()).count();
            let windows = all.iter().flat_map(|i| &i.windows);
            let pictures = windows.clone().filter(|w| picture(&factory, w.handle).is_some()).count();
            println!("icons {icons}/{}, pictures {pictures}/{}", all.len(), windows.count());
        }
    }
}

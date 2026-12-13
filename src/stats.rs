//! How busy the computer is: processor, memory and graphics, every two seconds while wanted.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

pub static WANTED: AtomicBool = AtomicBool::new(false);

/// (idle, total) processor time so far.
fn times() -> (u64, u64) {
    let mut t: [FILETIME; 3] = unsafe { std::mem::zeroed() };
    let [idle, kernel, user] = &mut t;
    unsafe { GetSystemTimes(idle, kernel, user) };
    let n = |f: &FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    (n(idle), n(kernel) + n(user)) // kernel time includes idle time
}

fn memory() -> u32 {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    m.dwMemoryLoad
}

struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Gpu {
    fn open() -> Option<Gpu> {
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
        unsafe {
            let (mut query, mut counter) = (std::mem::zeroed(), std::mem::zeroed());
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 || PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                return None;
            }
            PdhCollectQueryData(query);
            Some(Gpu { query, counter })
        }
    }

    /// Each program is counted per engine; the busiest engine is what Task Manager shows.
    fn load(&self) -> Option<u32> {
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut size, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let mut buffer = vec![0u64; size as usize / 8 + 1];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != 0 {
                return None;
            }
            let mut engines = std::collections::HashMap::<String, f64>::new();
            for item in std::slice::from_raw_parts(items, count as usize) {
                let mut length = 0;
                while *item.szName.add(length) != 0 {
                    length += 1;
                }
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, length));
                let engine = name.find("luid").map_or(name.as_str(), |at| &name[at..]).to_string();
                *engines.entry(engine).or_default() += item.FmtValue.Anonymous.doubleValue;
            }
            Some(engines.values().fold(0.0f64, |a, &b| a.max(b)).min(100.0).round() as u32)
        }
    }
}

pub fn watch(got: impl Fn(Value) + Send + 'static) {
    std::thread::spawn(move || {
        let gpu = Gpu::open();
        let mut before = times();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if !WANTED.load(Ordering::Relaxed) {
                continue;
            }
            let now = times();
            let (idle, total) = (now.0.saturating_sub(before.0), now.1.saturating_sub(before.1));
            before = now;
            let cpu = if total == 0 { 0 } else { (100 * (total - idle.min(total)) / total) as u32 };
            got(json!({ "cpu": cpu, "memory": memory(), "gpu": gpu.as_ref().and_then(Gpu::load) }));
        }
    });
}

//! Is some other program making sound? Pulse's ambient sounds step aside while one is.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::core::Interface;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};

pub static WANTED: AtomicBool = AtomicBool::new(false);

/// Pulse and everything it started, including the web views that play its own sounds.
fn ours() -> Vec<u32> {
    let mut parents = HashMap::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    let me = std::process::id();
    parents
        .keys()
        .copied()
        .filter(|&pid| {
            let mut at = pid;
            for _ in 0..8 {
                if at == me {
                    return true;
                }
                at = match parents.get(&at) {
                    Some(&up) if up != at && up != 0 => up,
                    _ => return false,
                };
            }
            false
        })
        .collect()
}

fn others_playing() -> windows::core::Result<bool> {
    let ours = ours();
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let manager: IAudioSessionManager2 = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let session = sessions.GetSession(i)?;
            let pid = session.cast::<IAudioSessionControl2>()?.GetProcessId().unwrap_or(0);
            if pid == 0 || ours.contains(&pid) {
                continue;
            }
            if session.cast::<IAudioMeterInformation>()?.GetPeakValue()? > 0.004 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Calls `changed` when other sound starts, and a few seconds after it has stopped.
pub fn watch(changed: impl Fn(bool) + Send + 'static) {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let (mut playing, mut heard) = (false, None::<Instant>);
        loop {
            std::thread::sleep(Duration::from_millis(700));
            if !WANTED.load(Ordering::Relaxed) {
                continue;
            }
            if others_playing().unwrap_or(false) {
                heard = Some(Instant::now());
            }
            let now = heard.is_some_and(|at| at.elapsed() < Duration::from_secs(4));
            if now != playing {
                playing = now;
                changed(playing);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    /// Needs a sound device: `cargo test --release -- --ignored live_readings --nocapture`
    #[test]
    #[ignore]
    fn live_readings() {
        unsafe {
            let _ = super::CoInitializeEx(None, super::COINIT_MULTITHREADED);
        }
        println!("other sound playing: {:?}", super::others_playing());
        let (send, got) = std::sync::mpsc::channel();
        crate::stats::WANTED.store(true, std::sync::atomic::Ordering::Relaxed);
        crate::stats::watch(move |v| {
            let _ = send.send(v);
        });
        for _ in 0..2 {
            println!("stats: {}", got.recv_timeout(std::time::Duration::from_secs(10)).unwrap());
        }
    }
}

//! If Pulse is ended without tidying up, a second small copy of it waits for that and puts the Windows
//! taskbar and the desktop icons back. It runs under its own file name, so whatever stops "Pulse" (the
//! installer does) leaves it alive to finish the job.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

const NO_WINDOW: u32 = 0x0800_0000;

pub fn start() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
    let copy = PathBuf::from(local).join(r"Pulse\PulseGuard.exe");
    // fails while an earlier guard is still running, which is then used as it is
    let _ = std::fs::copy(exe, &copy);
    let _ = Command::new(copy)
        .args(["--guard", &std::process::id().to_string()])
        .creation_flags(NO_WINDOW)
        .spawn();
}

/// The guard itself: waits for the process `pid`, then tidies up unless a new Pulse has taken over.
pub fn run(pid: u32) {
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !process.is_null() {
            WaitForSingleObject(process, INFINITE);
            CloseHandle(process);
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    if crate::running() {
        return;
    }
    crate::icons::show(true);
    crate::dock::put_back();
}

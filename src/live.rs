//! Things that happen around the wallpaper: the keyboard shortcut, what is playing and the calendar.

use std::io::Write;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, VK_SPACE, keybd_event,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

const NO_WINDOW: u32 = 0x0800_0000;

/// Calls `pressed` whenever Ctrl+Shift+Space is pressed, anywhere in Windows.
pub fn hotkey(pressed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(std::ptr::null_mut(), 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, u32::from(VK_SPACE)) == 0 {
            return; // another program already has it
        }
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            if message.message == WM_HOTKEY {
                pressed();
            }
        }
    });
}

/// The cover picture as a data: address, if the player gives one of a sensible size.
fn cover(picture: IRandomAccessStreamReference) -> windows::core::Result<String> {
    let stream = picture.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > 1_500_000 {
        return Ok(String::new());
    }
    let kind = stream.ContentType()?.to_string();
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size as u32)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    // Hand the picture back at once: it lives in the player's process.
    let _ = reader.Close();
    let _ = stream.Close();
    let kind = if kind.starts_with("image/") { kind } else { "image/png".into() };
    Ok(format!("data:{kind};base64,{}", crate::tts::base64(&bytes)))
}

/// What is playing. The cover is only fetched when the track changes, or a few more times if the player
/// had none ready: fetching it every time piles up requests (and threads) faster than they are answered.
#[derive(Default)]
struct Art {
    track: (String, String),
    picture: String,
    tries: u8,
}

fn playing(art: &mut Art) -> windows::core::Result<Value> {
    let session = Sessions::RequestAsync()?.join()?.GetCurrentSession()?;
    let about = session.TryGetMediaPropertiesAsync()?.join()?;
    let status = session.GetPlaybackInfo()?.PlaybackStatus()?;
    let (title, artist) = (about.Title()?.to_string(), about.Artist()?.to_string());
    if art.track != (title.clone(), artist.clone()) {
        *art = Art { track: (title.clone(), artist.clone()), ..Art::default() };
    }
    if art.picture.is_empty() && art.tries < 3 {
        art.tries += 1;
        art.picture = about.Thumbnail().and_then(cover).unwrap_or_default();
    }
    Ok(json!({ "title": title, "artist": artist, "playing": status == Status::Playing, "art": art.picture }))
}

fn current(art: &mut Art) -> Value {
    playing(art).ok().filter(|m| m["title"].as_str().is_some_and(|t| !t.is_empty())).unwrap_or(Value::Null)
}

/// What Windows says is playing (Spotify, a browser tab…), or null.
pub fn now_playing() -> Value {
    current(&mut Art { tries: 3, ..Art::default() }) // the words only
}

pub fn watch_media(changed: impl Fn(Value) + Send + 'static) {
    std::thread::spawn(move || {
        let mut art = Art::default();
        let mut last = Value::Null;
        loop {
            let current = current(&mut art);
            if current != last {
                last = current.clone();
                changed(current);
            }
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
}

/// Tells the player shown on the wallpaper directly. A media key sent just after a click on the desktop
/// is swallowed there and never reaches the player.
fn tell_player(action: &str) -> windows::core::Result<bool> {
    let session = Sessions::RequestAsync()?.join()?.GetCurrentSession()?;
    match action {
        "play_pause" => session.TryTogglePlayPauseAsync()?.join(),
        "next" => session.TrySkipNextAsync()?.join(),
        "previous" => session.TrySkipPreviousAsync()?.join(),
        _ => Ok(false),
    }
}

/// Play, pause and skip go to the current player; volume uses the keyboard's keys.
pub fn media_key(action: &str) -> Result<String, String> {
    if matches!(action, "play_pause" | "next" | "previous") {
        let wanted = action.to_string();
        // on its own thread: the caller may be the window thread, which must not wait on Windows Runtime
        if std::thread::spawn(move || tell_player(&wanted).unwrap_or(false)).join().unwrap_or(false) {
            return Ok("Done.".into());
        }
    }
    let (key, times) = match action {
        "play_pause" => (0xB3, 1),
        "next" => (0xB0, 1),
        "previous" => (0xB1, 1),
        "volume_up" => (0xAF, 5),
        "volume_down" => (0xAE, 5),
        "mute" => (0xAD, 1),
        _ => return Err("Use play_pause, next, previous, volume_up, volume_down or mute.".into()),
    };
    for _ in 0..times {
        unsafe {
            keybd_event(key, 0, 0, 0);
            keybd_event(key, 0, 2, 0);
        }
    }
    Ok("Done.".into())
}

/// Calendar links are secrets, so they go to curl on its input rather than its command line.
fn download(link: &str) -> Option<String> {
    let link = link.trim().replacen("webcal://", "https://", 1);
    if !link.starts_with("https://") || link.contains(['"', '\\']) || link.chars().any(char::is_whitespace) {
        return None;
    }
    let mut child = Command::new("curl.exe")
        .args(["--silent", "--fail", "--location", "--proto", "=https", "--max-time", "30", "--max-filesize", "8000000", "-K", "-"])
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(format!("url = \"{link}\"\n").as_bytes()).ok()?;
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.success() && text.contains("BEGIN:VCALENDAR")).then_some(text)
}

/// Send the calendar link (or "") to the returned channel. `got` receives the calendar, refreshed
/// every ten minutes, or None if the link does not work.
pub fn calendar(got: impl Fn(Option<String>) + Send + 'static) -> Sender<String> {
    let (links, inbox) = channel::<String>();
    std::thread::spawn(move || {
        let mut link = String::new();
        loop {
            match inbox.recv_timeout(Duration::from_secs(600)) {
                Ok(new) => link = new,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
            if link.trim().is_empty() {
                got(Some(String::new()));
            } else {
                got(download(&link));
            }
        }
    });
    links
}

#[cfg(test)]
mod tests {
    /// Needs the internet: `cargo test --release -- --ignored downloads`
    #[test]
    #[ignore]
    fn downloads_a_public_calendar() {
        let link = "https://calendar.google.com/calendar/ical/en.japanese%23holiday%40group.v.calendar.google.com/public/basic.ics";
        assert!(super::download(link).is_some_and(|text| text.contains("BEGIN:VEVENT")));
        assert!(super::download("http://example.com/a.ics").is_none(), "only https");
    }
}

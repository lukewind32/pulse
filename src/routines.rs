//! Routines: one phrase, several things. The user writes them in settings; Claude can only run them.
//! A step is an app's name, a web address, "play music", "pause music", "focus 25" or "lock".

use std::time::Duration;

use serde_json::{Value, json};

pub fn defaults() -> Value {
    json!([
        { "name": "game time", "steps": "Steam, Discord, Spotify, play music" },
        { "name": "work mode", "steps": "Microsoft Teams, Google Chrome, focus 50" },
        { "name": "goodnight", "steps": "pause music" },
    ])
}

fn all() -> Vec<(String, Vec<String>)> {
    let read = || {
        let path = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"Pulse\settings.json");
        serde_json::from_str::<Value>(&std::fs::read_to_string(path).ok()?).ok()?.get("routines").cloned()
    };
    let list = read().unwrap_or_else(defaults);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let name = r["name"].as_str()?.trim().to_string();
            let steps: Vec<String> = r["steps"].as_str()?.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            (!name.is_empty() && !steps.is_empty()).then_some((name, steps))
        })
        .collect()
}

pub fn names() -> Vec<String> {
    all().into_iter().map(|r| r.0).collect()
}

/// "Pulse, run game time!" -> "game time"
fn plain(said: &str) -> String {
    let lower = said.to_lowercase();
    let mut words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    while words.first().is_some_and(|w| ["hey", "pulse", "run", "start", "please", "okay", "ok", "its", "it", "s"].contains(w)) {
        words.remove(0);
    }
    while words.last().is_some_and(|w| ["please", "pulse"].contains(w)) {
        words.pop();
    }
    words.join(" ")
}

/// The routine a whole sentence names, if it is nothing but that.
pub fn named(said: &str) -> Option<String> {
    names().into_iter().find(|n| plain(n) == plain(said) || n.eq_ignore_ascii_case(said.trim()))
}

fn playing() -> bool {
    crate::live::now_playing()["playing"] == true
}

fn step(step: &str) -> Result<(), String> {
    let lower = step.to_lowercase();
    match lower.as_str() {
        "play music" => {
            std::thread::sleep(Duration::from_secs(5)); // a player that was just started needs a moment
            if !playing() {
                crate::live::media_key("play_pause")?;
            }
        }
        "pause music" => {
            if playing() {
                crate::live::media_key("play_pause")?;
            }
        }
        "lock" => {
            unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() };
        }
        _ if lower.starts_with("https://") => crate::actions::shell_open(step)?,
        _ => match lower.strip_prefix("focus").map(str::trim) {
            Some(minutes) if minutes.is_empty() || minutes.parse::<u32>().is_ok() => {
                crate::reminders::start_focus(&json!({ "minutes": minutes.parse::<u32>().unwrap_or(25) }))?;
            }
            // open_app asks before uninstallers; a routine may never start one
            _ => {
                crate::actions::open_app(step, &|_| false)?;
            }
        },
    }
    Ok(())
}

/// Starts the routine in the background and says what it is doing.
pub fn run(name: &str) -> Result<String, String> {
    let (name, steps) = all().into_iter().find(|r| r.0.eq_ignore_ascii_case(name.trim())).ok_or("There is no routine with that name.")?;
    let said = format!("Running {name}: {}.", steps.join(", "));
    std::thread::spawn(move || {
        // "lock" goes last, and "play music" after the apps it may need
        let rank = |s: &String| match s.to_lowercase().as_str() { "lock" => 2, "play music" => 1, _ => 0 };
        let mut steps = steps;
        steps.sort_by_key(rank);
        for s in steps {
            let _ = step(&s);
        }
    });
    Ok(said)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_routine_is_the_whole_sentence() {
        assert_eq!(super::plain("Pulse, run game time!"), "game time");
        assert_eq!(super::plain("It's game time."), "game time");
        assert_ne!(super::plain("what time is the game"), "game time");
    }
}

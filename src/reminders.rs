//! Timers, alarms and reminders. Kept in a file, so they survive a restart; they ring while Pulse runs.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTime};

const DAY: u64 = 86_400;
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq)]
pub struct Reminder {
    pub id: u64,
    pub text: String,
    pub at: u64,    // seconds since 1970
    pub set: u64,   // when the current countdown began, for the ring around the orb
    pub every: u64, // 0, or the seconds between repeats
    pub focus: bool, // a focus session: other reminders wait until it ends
}

impl Reminder {
    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "text": self.text, "at": self.at, "set": self.set, "every": self.every, "focus": self.focus })
    }
    fn from_json(v: &Value) -> Option<Reminder> {
        Some(Reminder {
            id: v["id"].as_u64()?,
            text: v["text"].as_str()?.to_string(),
            at: v["at"].as_u64()?,
            set: v["set"].as_u64()?,
            every: v["every"].as_u64().unwrap_or(0),
            focus: v["focus"] == true,
        })
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Pulse\reminders.json"))
}

fn load() -> Vec<Reminder> {
    let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(file()?).ok()?).ok();
    read().and_then(|v| Some(v.as_array()?.iter().filter_map(Reminder::from_json).collect())).unwrap_or_default()
}

fn save(list: &[Reminder]) -> Result<(), String> {
    let path = file().ok_or("No place to save reminders.")?;
    let all = Value::Array(list.iter().map(Reminder::to_json).collect());
    std::fs::write(path, all.to_string()).map_err(|e| format!("Could not save: {e}"))
}

/// All pending reminders, soonest first.
pub fn all() -> Vec<Reminder> {
    let _guard = LOCK.lock();
    let mut list = load();
    list.sort_by_key(|r| r.at);
    list
}

/// Takes what is due now. Repeating ones are moved on to their next time.
pub fn take_due() -> Vec<Reminder> {
    let _guard = LOCK.lock();
    let mut list = load();
    let due = advance(&mut list, now());
    if !due.is_empty() {
        let _ = save(&list);
    }
    due
}

fn advance(list: &mut Vec<Reminder>, time: u64) -> Vec<Reminder> {
    if list.iter().any(|r| r.focus && r.at > time) {
        return Vec::new(); // held until the break
    }
    let due: Vec<Reminder> = list.iter().filter(|r| r.at <= time).cloned().collect();
    list.retain(|r| r.at > time || r.every > 0);
    for r in list.iter_mut().filter(|r| r.at <= time) {
        let missed = (time - r.at) / r.every + 1; // ring once for any number of missed repeats
        r.at += missed * r.every;
        r.set = r.at - r.every;
    }
    due
}

/// The name is on screen during the countdown, so "Your 5 minute timer is up" becomes "5 minute timer".
fn name_only(text: &str) -> String {
    let mut name = text.trim().trim_end_matches(['.', '!']);
    let lower = name.to_ascii_lowercase();
    for ending in [" is up", " is done", " is finished", " has ended", " has finished"] {
        if lower.ends_with(ending) {
            name = &name[..name.len() - ending.len()];
            if lower.starts_with("your ") {
                name = &name[5..];
            }
            break;
        }
    }
    name.chars().take(200).collect()
}

/// "YYYY-MM-DD HH:MM" on this PC's clock, as seconds since 1970.
fn local_time(text: &str) -> Option<u64> {
    let n: Vec<u16> = text.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map_while(|p| p.parse().ok()).collect();
    let [year, month, day, hour, minute, ..] = n[..] else { return None };
    let local = SYSTEMTIME { wYear: year, wMonth: month, wDayOfWeek: 0, wDay: day, wHour: hour, wMinute: minute, wSecond: 0, wMilliseconds: 0 };
    let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let mut file: FILETIME = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        TzSpecificLocalTimeToSystemTime(std::ptr::null(), &local, &mut utc) != 0 && SystemTimeToFileTime(&utc, &mut file) != 0
    };
    let ticks = (u64::from(file.dwHighDateTime) << 32) | u64::from(file.dwLowDateTime);
    // Windows counts tenths of microseconds from 1601.
    ok.then(|| (ticks / 10_000_000).checked_sub(11_644_473_600))?
}

pub fn set(args: &Value) -> Result<String, String> {
    let text = args["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or("Missing 'text'.")?;
    let time = now();
    let at = match (args["in_minutes"].as_f64(), args["at"].as_str()) {
        (Some(m), _) if m > 0.0 && m < 525_600.0 => time + (m * 60.0).round() as u64,
        (_, Some(at)) => local_time(at).ok_or("Give 'at' as YYYY-MM-DD HH:MM.")?,
        _ => return Err("Give either 'in_minutes' or 'at'.".into()),
    };
    let every = match args["repeat"].as_str() {
        Some("daily") => DAY,
        Some("weekly") => 7 * DAY,
        _ => 0,
    };
    if at <= time && every == 0 {
        return Err("That time has already passed.".into());
    }
    let _guard = LOCK.lock();
    let mut list = load();
    if list.len() >= 50 {
        return Err("There are already 50 reminders.".into());
    }
    let id = list.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let mut new = Reminder { id, text: name_only(text), at, set: time, every, focus: false };
    while new.every > 0 && new.at <= time {
        new.at += new.every;
    }
    let minutes = (new.at - time).div_ceil(60);
    list.push(new);
    save(&list)?;
    Ok(format!("Set reminder {id}, ringing in {minutes} minutes."))
}

pub fn describe() -> String {
    let time = now();
    let list = all();
    if list.is_empty() {
        return "No reminders or timers are set.".into();
    }
    list.iter()
        .map(|r| {
            let repeat = match r.every {
                0 => "",
                DAY => ", repeats daily",
                _ => ", repeats weekly",
            };
            format!("{}: {} (in {} minutes{repeat})", r.id, r.text, r.at.saturating_sub(time).div_ceil(60))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Starts a focus session, replacing any running one.
pub fn start_focus(args: &Value) -> Result<String, String> {
    let minutes = args["minutes"].as_f64().unwrap_or(25.0);
    if !(1.0..=240.0).contains(&minutes) {
        return Err("A focus session is 1 to 240 minutes.".into());
    }
    let _guard = LOCK.lock();
    let mut list = load();
    list.retain(|r| !r.focus);
    let id = list.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    let time = now();
    let at = time + (minutes * 60.0).round() as u64;
    list.push(Reminder { id, text: "Focus session".into(), at, set: time, every: 0, focus: true });
    save(&list)?;
    Ok(format!("Focusing for {} minutes. Other reminders wait until then.", minutes.round()))
}

pub fn stop_focus() -> Result<String, String> {
    let _guard = LOCK.lock();
    let mut list = load();
    let before = list.len();
    list.retain(|r| !r.focus);
    if list.len() == before {
        return Ok("No focus session is running.".into());
    }
    save(&list)?;
    Ok("Focus session ended.".into())
}

pub fn cancel(args: &Value) -> Result<String, String> {
    let id = args["id"].as_u64().or_else(|| args["id"].as_str()?.parse().ok()).ok_or("Missing 'id'.")?;
    let _guard = LOCK.lock();
    let mut list = load();
    let before = list.len();
    list.retain(|r| r.id != id);
    if list.len() == before {
        return Err("No reminder has that id.".into());
    }
    save(&list)?;
    Ok("Cancelled.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_once_and_repeats_move_on() {
        let one = |id, at, every| Reminder { id, text: "x".into(), at, set: 0, every, focus: false };
        let mut list = vec![one(1, 100, 0), one(2, 100, DAY), one(3, 500, 0)];
        let due = advance(&mut list, 100 + 2 * DAY + 5); // Pulse was off for two days
        assert_eq!(due.len(), 3);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].id, list[0].at), (2, 100 + 3 * DAY));
        assert!(advance(&mut list, 100 + 3 * DAY - 1).is_empty());
    }

    #[test]
    fn countdown_shows_a_name() {
        assert_eq!(name_only("Your 5 minute timer is up!"), "5 minute timer");
        assert_eq!(name_only("Call home"), "Call home");
        assert_eq!(name_only("Check the laundry is done"), "Check the laundry");
    }

    #[test]
    fn focus_holds_other_reminders() {
        let one = |id, at, focus| Reminder { id, text: "x".into(), at, set: 0, every: 0, focus };
        let mut list = vec![one(1, 100, false), one(2, 500, true)];
        assert!(advance(&mut list, 200).is_empty());
        assert_eq!(advance(&mut list, 500).len(), 2);
    }

    #[test]
    fn reads_local_times() {
        let a = local_time("2030-05-01 09:00").unwrap();
        let b = local_time("2030-05-01T10:30").unwrap();
        assert_eq!(b - a, 5400);
        assert!(local_time("tomorrow").is_none());
    }
}

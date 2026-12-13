//! Days counted down on the wallpaper, kept in a file. Christmas is there to start with.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Pulse\countdowns.json"))
}

fn load() -> Vec<Value> {
    let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(file()?).ok()?).ok();
    read()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_else(|| vec![json!({ "id": 1, "name": "Christmas", "date": "2026-12-25", "yearly": true })])
}

fn save(list: &[Value]) -> Result<(), String> {
    let path = file().ok_or("No place to save it.")?;
    std::fs::write(path, Value::from(list.to_vec()).to_string()).map_err(|e| format!("Could not save: {e}"))
}

/// YYYY-MM-DD, with a month and day that exist.
fn valid(date: &str) -> bool {
    let mut parts = date.split('-').map(|p| p.parse::<u32>().ok());
    let (Some(Some(y)), Some(Some(m)), Some(Some(d)), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => 0,
    };
    date.len() == 10 && (2000..=2200).contains(&y) && (1..=last).contains(&d)
}

fn entry(id: u64, args: &Value) -> Option<Value> {
    let name = args["name"].as_str().map(str::trim).filter(|n| !n.is_empty())?;
    let date = args["date"].as_str().filter(|d| valid(d))?;
    Some(json!({ "id": id, "name": name.chars().take(60).collect::<String>(), "date": date, "yearly": args["yearly"] == true }))
}

pub fn as_json() -> String {
    let _guard = LOCK.lock();
    Value::from(load()).to_string()
}

pub fn add(args: &Value) -> Result<String, String> {
    let _guard = LOCK.lock();
    let mut list = load();
    if list.len() >= 30 {
        return Err("That is enough countdowns; remove one first.".into());
    }
    let id = list.iter().filter_map(|c| c["id"].as_u64()).max().unwrap_or(0) + 1;
    list.push(entry(id, args).ok_or("Give a name and a date as YYYY-MM-DD.")?);
    save(&list)?;
    Ok(format!("Counting down, as item {id}."))
}

pub fn remove(id: u64) -> Result<String, String> {
    let _guard = LOCK.lock();
    let mut list = load();
    let before = list.len();
    list.retain(|c| c["id"].as_u64() != Some(id));
    if list.len() == before {
        return Err("No countdown has that id.".into());
    }
    save(&list)?;
    Ok("Removed.".into())
}

/// The whole list as edited in settings.
pub fn replace(list: &Value) {
    let _guard = LOCK.lock();
    let clean: Vec<Value> = list.as_array().into_iter().flatten().take(30).enumerate().filter_map(|(i, c)| entry(i as u64 + 1, c)).collect();
    let _ = save(&clean);
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_real_dates() {
        assert!(super::valid("2028-02-29") && super::valid("2026-12-25"));
        for bad in ["2027-02-29", "2026-13-01", "2026-04-31", "12-25", "tomorrow", "2026-1-5"] {
            assert!(!super::valid(bad), "{bad}");
        }
    }
}

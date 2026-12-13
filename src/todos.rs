//! The to-do list, kept in a file.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Pulse\todos.json"))
}

fn load() -> Vec<Value> {
    let read = || serde_json::from_str::<Value>(&std::fs::read_to_string(file()?).ok()?).ok();
    read().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

fn save(list: &[Value]) -> Result<(), String> {
    let path = file().ok_or("No place to save the list.")?;
    std::fs::write(path, Value::from(list.to_vec()).to_string()).map_err(|e| format!("Could not save: {e}"))
}

/// The list as the wallpaper wants it.
pub fn as_json() -> String {
    let _guard = LOCK.lock();
    Value::from(load()).to_string()
}

pub fn add(args: &Value) -> Result<String, String> {
    let text = args["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or("Missing 'text'.")?;
    let _guard = LOCK.lock();
    let mut list = load();
    if list.len() >= 100 {
        return Err("The list is full.".into());
    }
    let id = list.iter().filter_map(|t| t["id"].as_u64()).max().unwrap_or(0) + 1;
    list.push(json!({ "id": id, "text": text.chars().take(200).collect::<String>() }));
    save(&list)?;
    Ok(format!("Added as item {id}."))
}

pub fn describe() -> String {
    let _guard = LOCK.lock();
    let list = load();
    if list.is_empty() {
        return "The to-do list is empty.".into();
    }
    list.iter()
        .map(|t| format!("{}: {}", t["id"], t["text"].as_str().unwrap_or_default()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Ticking something off removes it.
pub fn complete(id: u64) -> Result<String, String> {
    let _guard = LOCK.lock();
    let mut list = load();
    let at = list.iter().position(|t| t["id"].as_u64() == Some(id)).ok_or("No item has that id.")?;
    let done = list.remove(at);
    save(&list)?;
    Ok(format!("Ticked off: {}", done["text"].as_str().unwrap_or_default()))
}

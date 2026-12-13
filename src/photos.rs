//! The user's own pictures as a background. Pages ask for them by number, never by path.

use std::path::PathBuf;
use std::sync::Mutex;

static LIST: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The chosen folder, or "Pulse Wallpapers" in Pictures.
pub fn folder(chosen: &str) -> PathBuf {
    if !chosen.trim().is_empty() {
        return PathBuf::from(chosen.trim());
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let synced = home.join(r"OneDrive\Pictures");
    let pictures = if synced.is_dir() { synced } else { home.join("Pictures") };
    pictures.join("Pulse Wallpapers")
}

/// Looks in the folder again. Returns how many pictures there are and whether the list changed.
pub fn scan(chosen: &str) -> (usize, bool) {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder(chosen))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "webp", "bmp"].iter().any(|k| e.eq_ignore_ascii_case(k))))
        .collect();
    found.sort();
    found.truncate(300);
    let Ok(mut list) = LIST.lock() else { return (0, false) };
    let changed = *list != found;
    *list = found;
    (list.len(), changed)
}

pub fn read(number: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = LIST.lock().ok()?.get(number.parse::<usize>().ok()?)?.clone();
    let kind = match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/jpeg",
    };
    Some((kind, std::fs::read(path).ok()?))
}

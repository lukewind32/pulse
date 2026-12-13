//! The only things Pulse can do on this PC. Claude can call these and nothing else: there is no
//! "run a command" action. Files are limited to the user's own folders, deleting goes to the Recycle
//! Bin, and anything that deletes or runs code needs the user's click first.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
    SHFileOperationW, ShellExecuteW,
};

const NO_WINDOW: u32 = 0x0800_0000;

/// File types that only display content. Anything else may run code, so opening it needs approval.
const HARMLESS: &[&str] = &[
    "txt", "md", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "csv", "rtf", "odt", "ods", "odp",
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "heic", "mp3", "wav", "flac", "m4a", "ogg", "mp4", "mkv",
    "mov", "avi", "webm", "zip",
];

/// Asks the user to click Allow. Returns false if they refuse or do not answer.
pub type Approve<'a> = dyn Fn(&str) -> bool + 'a;

/// What is always available: timers, reminders and music keys cannot harm anything.
fn everyday() -> Value {
    let text = |d: &str| json!({ "type": "string", "description": d });
    let number = |d: &str| json!({ "type": "number", "description": d });
    let tool = |name: &str, about: &str, properties: Value, required: &[&str]| {
        json!({ "name": name, "description": about,
                "inputSchema": { "type": "object", "properties": properties, "required": required } })
    };
    json!([
        tool("set_reminder", "Set a timer, alarm or reminder. Give in_minutes or at.",
             json!({ "text": text("A short name shown while it counts down, e.g. '5 minute timer' or 'Call home'. Not what to say when it rings."), "in_minutes": number("Minutes from now"),
                     "at": text("Local date and time, YYYY-MM-DD HH:MM"), "repeat": text("daily or weekly, if it repeats") }), &["text"]),
        tool("list_reminders", "List pending timers and reminders.", json!({}), &[]),
        tool("cancel_reminder", "Cancel one.", json!({ "id": number("Id from list_reminders") }), &["id"]),
        tool("now_playing", "What music or video is playing.", json!({}), &[]),
        tool("add_todo", "Add something to the to-do list on the wallpaper.", json!({ "text": text("The task") }), &["text"]),
        tool("list_todos", "Read the to-do list.", json!({}), &[]),
        tool("complete_todo", "Tick off a to-do item.", json!({ "id": number("Id from list_todos") }), &["id"]),
        tool("start_focus", "Start a focus session: the wallpaper calms down and reminders wait.", json!({ "minutes": number("Length, 25 if not said") }), &[]),
        tool("stop_focus", "End the focus session.", json!({}), &[]),
        tool("spotify_play", "Play music on Spotify right away: searches and starts the top result. For a genre, mood or era, add 'mix' or 'playlist' to the query so that a list plays.",
             json!({ "query": text("Artist, song, album, playlist or genre") }), &["query"]),
        tool("add_countdown", "Count down the days to a date on the wallpaper.",
             json!({ "name": text("What is coming, e.g. 'Holiday'"), "date": text("YYYY-MM-DD"), "yearly": { "type": "boolean" } }), &["name", "date"]),
        tool("list_countdowns", "The countdowns on the wallpaper.", json!({}), &[]),
        tool("remove_countdown", "Remove one.", json!({ "id": number("Id from list_countdowns") }), &["id"]),
        tool("media_control", "Control playback or volume.", json!({ "action": text("play_pause, next, previous, volume_up, volume_down or mute") }), &["action"]),
    ])
}

fn join(list: &mut Value, more: Value) {
    if let (Some(all), Value::Array(more)) = (list.as_array_mut(), more) {
        all.extend(more);
    }
}

pub fn tools(files: bool, screen: bool) -> Value {
    let mut list = everyday();
    if files {
        join(&mut list, computer(screen));
    }
    list
}

fn computer(screen: bool) -> Value {
    let text = |d: &str| json!({ "type": "string", "description": d });
    let tool = |name: &str, about: &str, properties: Value, required: &[&str]| {
        json!({ "name": name, "description": about,
                "inputSchema": { "type": "object", "properties": properties, "required": required } })
    };
    let mut list = json!([
        tool("find_files", "Search the user's folders for files and folders whose name contains every word of the query.",
             json!({ "query": text("Words from the name, e.g. 'budget 2026'") }), &["query"]),
        tool("list_folder", "List what is in a folder.",
             json!({ "path": text("Full path, or Desktop, Documents, Downloads, Pictures, Music or Videos") }), &["path"]),
        tool("open_path", "Open a file or folder with its default program.", json!({ "path": text("Full path") }), &["path"]),
        tool("rename_or_move", "Rename or move a file or folder. Never overwrites.",
             json!({ "from": text("Full path now"), "to": text("Full new path, or just a new name to rename in place") }), &["from", "to"]),
        tool("delete_to_recycle_bin", "Send a file or folder to the Recycle Bin. The user is asked to approve.",
             json!({ "path": text("Full path") }), &["path"]),
        tool("list_apps", "List installed apps whose name contains the query.", json!({ "query": text("Part of the name") }), &["query"]),
        tool("open_app", "Start an installed app.", json!({ "name": text("App name as returned by list_apps") }), &["name"]),
        tool("list_steam_games", "List the Steam games installed on this PC.", json!({}), &[]),
        tool("launch_steam_game", "Start an installed Steam game.", json!({ "appid": text("Id from list_steam_games") }), &["appid"]),
        tool("close_steam_game", "Close a running Steam game. The user is asked to approve.", json!({ "appid": text("Id from list_steam_games") }), &["appid"]),
        tool("run_routine", &format!("Run one of the user's routines. They are: {}.", crate::routines::names().join(", ")),
             json!({ "name": text("The routine's name") }), &["name"]),
        tool("open_settings", "Open a Windows Settings page.", json!({ "page": text("An ms-settings: address, e.g. ms-settings:bluetooth, ms-settings:display, ms-settings:sound") }), &["page"]),
    ]);
    if !screen {
        return list;
    }
    let window = text("Window id from list_windows, e.g. w1234");
    let element = text("Element id from look_at_window, e.g. e12");
    let number = json!({ "type": "integer" });
    let control = json!([
        tool("list_windows", "List the open windows.", json!({}), &[]),
        tool("look_at_window", "Read a window's controls and text, with element ids. Prefer this to screenshot.", json!({ "window": window }), &[]),
        tool("screenshot", "See the main screen, or one window, as a picture. Use only when the request is about what is on screen or look_at_window is not enough.", json!({ "window": window }), &[]),
        tool("click", "Click a control.", json!({ "element": element }), &["element"]),
        tool("click_at", "Click a point in the last screenshot, in its pixel coordinates.", json!({ "x": number, "y": number, "double": { "type": "boolean" } }), &["x", "y"]),
        tool("type_text", "Type into a control, or into whatever has the cursor.", json!({ "element": element, "text": text("What to type") }), &["text"]),
        tool("press_keys", "Press a key or shortcut such as enter, ctrl+f, down, playpause, volumeup.", json!({ "keys": text("Keys joined with +") }), &["keys"]),
        tool("scroll", "Scroll the area containing a control.", json!({ "element": element, "direction": text("up or down") }), &["element", "direction"]),
        tool("focus_window", "Bring a window to the front.", json!({ "window": window }), &["window"]),
        tool("minimize_window", "Minimize a window.", json!({ "window": window }), &["window"]),
        tool("arrange_window", "Move or resize a window on screen, e.g. to put two apps side by side.",
             json!({ "window": window, "place": text("left, right, top, bottom, top_left, top_right, bottom_left, bottom_right, center, maximize, restore or other_screen") }), &["window", "place"]),
        tool("close_window", "Close a window, as if clicking X.", json!({ "window": window }), &["window"]),
    ]);
    join(&mut list, control);
    list
}

/// Runs one action and returns what to tell Claude; Err means it did not happen.
pub fn run(name: &str, args: &Value, approve: &Approve) -> Result<String, String> {
    let arg = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or(format!("Missing '{key}'."));
    match name {
        "set_reminder" => crate::reminders::set(args),
        "list_reminders" => Ok(crate::reminders::describe()),
        "cancel_reminder" => crate::reminders::cancel(args),
        "now_playing" => Ok(match crate::live::now_playing() {
            Value::Null => "Nothing is playing.".into(),
            mut media => {
                media.as_object_mut().map(|m| m.remove("art"));
                media.to_string()
            }
        }),
        "media_control" => crate::live::media_key(arg("action")?),
        "add_countdown" => crate::countdowns::add(args),
        "list_countdowns" => Ok(crate::countdowns::as_json()),
        "remove_countdown" => crate::countdowns::remove(args["id"].as_u64().ok_or("Missing 'id'.")?),
        "run_routine" => crate::routines::run(arg("name")?),
        "add_todo" => crate::todos::add(args),
        "list_todos" => Ok(crate::todos::describe()),
        "complete_todo" => crate::todos::complete(args["id"].as_u64().ok_or("Missing 'id'.")?),
        "start_focus" => crate::reminders::start_focus(args),
        "stop_focus" => crate::reminders::stop_focus(),
        "spotify_play" => {
            let query: String = arg("query")?.chars().take(120).collect();
            let encoded: String = query.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            let uri = format!("spotify:search:{encoded}");
            if !crate::mcp::screen_allowed() {
                shell_open(&uri)?;
                return Ok("Spotify's search is open. Controlling apps is switched off, so the user presses play.".into());
            }
            crate::hands::call(json!({ "cmd": "spotifyplay", "uri": uri }))
        }
        "find_files" => find_files(arg("query")?),
        "list_folder" => list_folder(&existing(arg("path")?)?),
        "open_path" => {
            let path = existing(arg("path")?)?;
            if path.is_file() && !harmless(&path) && !approve(&format!("Run or open this program file?\n{}", path.display())) {
                return Err("The user did not allow that.".into());
            }
            shell_open(&path.to_string_lossy())?;
            Ok(format!("Opened {}", path.display()))
        }
        "rename_or_move" => rename(arg("from")?, arg("to")?, approve),
        "delete_to_recycle_bin" => {
            let path = changeable(arg("path")?)?;
            let kind = if path.is_dir() { "folder and everything in it" } else { "file" };
            if !approve(&format!("Move this {kind} to the Recycle Bin?\n{}", path.display())) {
                return Err("The user did not allow that.".into());
            }
            recycle(&path)?;
            Ok(format!("Moved to the Recycle Bin: {}", path.display()))
        }
        "list_apps" => {
            let query = arg("query")?.to_lowercase();
            let names: Vec<_> = apps()?.into_iter().map(|a| a.0).filter(|n| n.to_lowercase().contains(&query)).take(30).collect();
            Ok(if names.is_empty() { "No installed app matches.".into() } else { names.join("\n") })
        }
        "open_app" => open_app(arg("name")?, approve),
        "list_steam_games" => {
            let games = steam_games()?;
            Ok(games.iter().map(|(id, name)| format!("{id}: {name}")).collect::<Vec<_>>().join("\n"))
        }
        "launch_steam_game" => {
            let id = arg("appid")?;
            let games = steam_games()?;
            let (id, name) = games.iter().find(|g| g.0 == id).ok_or("No installed Steam game has that id.")?;
            shell_open(&format!("steam://rungameid/{id}"))?;
            Ok(format!("Asked Steam to start {name}."))
        }
        "close_steam_game" => close_game(arg("appid")?, approve),
        "open_settings" => {
            let page = arg("page")?.to_lowercase();
            let plain = page.strip_prefix("ms-settings:").is_some_and(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
            if !plain {
                return Err("Give an ms-settings: address.".into());
            }
            shell_open(&page)?;
            std::thread::sleep(Duration::from_millis(1500));
            Ok("Opened Settings.".into())
        }
        _ => crate::hands::run(name, args, approve),
    }
}

fn close_game(id: &str, approve: &Approve) -> Result<String, String> {
    let game = steam_games()?.into_iter().find(|g| g.0 == id).ok_or("No installed Steam game has that id.")?;
    let folder = game_folder(id).ok_or("Could not find where that game is installed.")?;
    if !approve(&format!("Close {}? Unsaved progress may be lost.", game.1)) {
        return Err("The user did not allow that.".into());
    }
    let close = |force: bool| crate::hands::call(json!({ "cmd": "closefrom", "folder": folder.to_string_lossy(), "force": force }));
    match close(false)?.as_str() {
        "not running" => Ok(format!("{} is not running.", game.1)),
        "closed" => Ok(format!("Closed {}.", game.1)),
        _ => {
            if !approve(&format!("{} did not close. Force it to quit?", game.1)) {
                return Err("It is still running; the user did not want it forced.".into());
            }
            match close(true)?.as_str() {
                "still running" => Err("Windows would not let Pulse end it.".into()),
                _ => Ok(format!("Forced {} to quit.", game.1)),
            }
        }
    }
}

// ---------------------------------------------------------------- files

fn home() -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE").ok_or("No user folder.")?;
    Ok(plain(std::fs::canonicalize(home).map_err(|e| e.to_string())?))
}

/// canonicalize() adds a \\?\ prefix that the shell does not accept.
fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) => PathBuf::from(rest),
        None => path,
    }
}

fn private(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("AppData")
}

/// Resolves a path (following links and "..") and requires it to be inside the user's own folders.
fn existing(path: &str) -> Result<PathBuf, String> {
    let home = home()?;
    let short = ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"];
    let mut given = PathBuf::from(path);
    if let Some(known) = short.iter().find(|k| k.eq_ignore_ascii_case(path)) {
        given = home.join(known);
        let synced = home.join("OneDrive").join(known); // OneDrive often takes these folders over
        if synced.is_dir() {
            given = synced;
        }
    } else if given.is_relative() {
        given = home.join(given);
    }
    let real = plain(std::fs::canonicalize(&given).map_err(|_| format!("Not found: {}", given.display()))?);
    let inside = real.strip_prefix(&home).map_err(|_| "Pulse can only work inside your own user folder.".to_string())?;
    if inside.components().any(|c| private(&c.as_os_str().to_string_lossy())) {
        return Err("That is a settings or system folder, which Pulse leaves alone.".into());
    }
    Ok(real)
}

/// Like existing(), but refuses the main folders themselves, so they cannot be moved or deleted.
fn changeable(path: &str) -> Result<PathBuf, String> {
    let real = existing(path)?;
    let depth = real.strip_prefix(home()?).map_or(0, |p| p.components().count());
    let under_onedrive = real.parent().and_then(Path::file_name).is_some_and(|n| n.to_string_lossy().starts_with("OneDrive"));
    if depth < 2 || (under_onedrive && real.is_dir()) {
        return Err("Pulse will not move or delete one of your main folders.".into());
    }
    Ok(real)
}

fn harmless(path: &Path) -> bool {
    path.extension().is_some_and(|e| HARMLESS.iter().any(|h| e.eq_ignore_ascii_case(h)))
}

fn rename(from: &str, to: &str, approve: &Approve) -> Result<String, String> {
    let from = changeable(from)?;
    let to = PathBuf::from(to);
    let name = to.file_name().ok_or("Missing new name.")?.to_string_lossy().into_owned();
    if name.contains([':', '*', '?', '"', '<', '>', '|']) || name.ends_with(['.', ' ']) || private(&name) {
        return Err(format!("'{name}' is not a usable name."));
    }
    let folder = match to.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(p) => existing(&p.to_string_lossy())?,
        None => from.parent().ok_or("No folder.")?.to_path_buf(),
    };
    let target = folder.join(&name);
    let same_file = target.to_string_lossy().eq_ignore_ascii_case(&from.to_string_lossy());
    if target.exists() && !same_file {
        return Err(format!("Something called {} already exists.", target.display()));
    }
    // Turning a document into a program type is a way to sneak code in, so ask.
    let disguises = from.is_file() && from.extension() != target.extension() && !harmless(&target);
    if disguises && !approve(&format!("Change the file type?\n{}\nto\n{}", from.display(), target.display())) {
        return Err("The user did not allow that.".into());
    }
    std::fs::rename(&from, &target).map_err(|e| format!("Could not rename: {e}"))?;
    Ok(format!("Now at {}", target.display()))
}

fn find_files(query: &str) -> Result<String, String> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let started = Instant::now();
    let mut found = Vec::new();
    let mut queue = std::collections::VecDeque::from([(home()?, 0)]);
    while let Some((folder, depth)) = queue.pop_front() {
        if found.len() >= 40 || started.elapsed() > Duration::from_secs(8) {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if private(&name) || matches!(name.as_str(), "node_modules" | "target") {
                continue;
            }
            let lower = name.to_lowercase();
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir()); // links are not followed
            if words.iter().all(|w| lower.contains(w)) {
                found.push(format!("{}{}", entry.path().display(), if is_dir { r"\" } else { "" }));
            }
            if is_dir && depth < 6 {
                queue.push_back((entry.path(), depth + 1));
            }
        }
    }
    found.truncate(40);
    Ok(if found.is_empty() { "Nothing with that name was found.".into() } else { found.join("\n") })
}

fn list_folder(folder: &Path) -> Result<String, String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let slash = if e.file_type().is_ok_and(|t| t.is_dir()) { r"\" } else { "" };
            (!private(&name) && name != "desktop.ini").then(|| format!("{name}{slash}"))
        })
        .collect();
    names.sort();
    let total = names.len();
    names.truncate(200);
    Ok(format!("{} ({total} items)\n{}", folder.display(), names.join("\n")))
}

// ---------------------------------------------------------------- Windows

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn shell_open(target: &str) -> Result<(), String> {
    let result = unsafe {
        ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), std::ptr::null(), std::ptr::null(), 1)
    };
    if result as isize > 32 { Ok(()) } else { Err(format!("Windows could not open {target}.")) }
}

fn recycle(path: &Path) -> Result<(), String> {
    let mut from = wide(&path.to_string_lossy());
    from.push(0); // the list ends with a second zero
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_WANTNUKEWARNING) as u16;
    let failed = unsafe { SHFileOperationW(&mut op) };
    if failed == 0 && op.fAnyOperationsAborted == 0 { Ok(()) } else { Err("Windows could not recycle it.".into()) }
}

/// Start menu apps as (name, id).
fn apps() -> Result<Vec<(String, String)>, String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command",
               "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-StartApps | ConvertTo-Json -Compress"])
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let list: Value = serde_json::from_slice(&output.stdout).map_err(|_| "Could not list the apps.")?;
    Ok(list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a["Name"].as_str()?.to_string(), a["AppID"].as_str()?.to_string())))
        .collect())
}

pub fn open_app(wanted: &str, approve: &Approve) -> Result<String, String> {
    let all = apps()?;
    let lower = wanted.to_lowercase();
    let exact = all.iter().find(|a| a.0.to_lowercase() == lower);
    let close: Vec<_> = all.iter().filter(|a| a.0.to_lowercase().contains(&lower)).collect();
    let (name, id) = match (exact, close.as_slice()) {
        (Some(app), _) => app,
        (None, [app]) => *app,
        (None, []) => return Err(format!("No installed app is called '{wanted}'.")),
        _ => return Err(format!("Several apps match: {}", close.iter().map(|a| a.0.as_str()).collect::<Vec<_>>().join(", "))),
    };
    if name.to_lowercase().contains("uninstall") && !approve(&format!("Start this uninstaller?\n{name}")) {
        return Err("The user did not allow that.".into());
    }
    shell_open(&format!(r"shell:AppsFolder\{id}"))?;
    Ok(format!("Started {name}."))
}

/// The value of `"key"  "value"` in Steam's text files.
fn steam_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = line.split('"');
        let (_, k, _, v) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        k.eq_ignore_ascii_case(key).then(|| v.replace(r"\\", r"\"))
    })
}

fn steam_libraries() -> Result<Vec<PathBuf>, String> {
    let query = Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&query.stdout);
    let root = text.split_once("REG_SZ").map(|(_, v)| PathBuf::from(v.trim())).ok_or("Steam is not installed.")?;
    let libraries = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut folders: Vec<PathBuf> = steam_values(&libraries, "path").map(PathBuf::from).collect();
    if folders.is_empty() {
        folders.push(root);
    }
    Ok(folders)
}

fn game_folder(id: &str) -> Option<PathBuf> {
    steam_libraries().ok()?.into_iter().find_map(|library| {
        let manifest = std::fs::read_to_string(library.join(format!(r"steamapps\appmanifest_{id}.acf"))).ok()?;
        let dir = steam_values(&manifest, "installdir").next().filter(|d| !d.is_empty() && !d.contains(".."))?;
        Some(library.join(r"steamapps\common").join(dir))
    })
}

fn steam_games() -> Result<Vec<(String, String)>, String> {
    let folders = steam_libraries()?;
    let mut games = Vec::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder.join("steamapps")) else { continue };
        for entry in entries.flatten() {
            if !entry.file_name().to_string_lossy().starts_with("appmanifest_") {
                continue;
            }
            let manifest = std::fs::read_to_string(entry.path()).unwrap_or_default();
            let (id, name) = (steam_values(&manifest, "appid").next(), steam_values(&manifest, "name").next());
            if let (Some(id), Some(name)) = (id, name) {
                if !name.starts_with("Steamworks") && id.chars().all(|c| c.is_ascii_digit()) {
                    games.push((id, name));
                }
            }
        }
    }
    games.sort_by(|a, b| a.1.cmp(&b.1));
    games.dedup();
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_inside_the_user_folder() {
        for path in [r"C:\Windows", r"C:\Windows\System32\cmd.exe", r"..\..\Windows", "AppData", r"AppData\Roaming"] {
            assert!(existing(path).is_err(), "{path} should be refused");
        }
        assert!(changeable("Documents").is_err());
        assert!(changeable(&std::env::var("USERPROFILE").unwrap()).is_err());
    }

    #[test]
    fn only_display_files_open_without_asking() {
        assert!(harmless(Path::new("a.PDF")) && harmless(Path::new("b.jpg")));
        for name in ["a.exe", "a.bat", "a.ps1", "a.lnk", "a.docm", "noextension"] {
            assert!(!harmless(Path::new(name)), "{name}");
        }
    }
}

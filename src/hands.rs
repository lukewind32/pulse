//! Operating other apps, through the helper in hands/hands.ps1, with the rules for what needs approval.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::actions::Approve;

const NO_WINDOW: u32 = 0x0800_0000;
const SCRIPT: &str = include_str!("../hands/hands.ps1");

struct Helper {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static HELPER: Mutex<Option<Helper>> = Mutex::new(None);

fn start() -> Option<Helper> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Pulse");
    let script = dir.join("hands.ps1");
    std::fs::write(&script, SCRIPT).ok()?;
    let mut child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Sta", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .args(["-PulsePid", &std::process::id().to_string()])
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    let stdout = BufReader::new(child.stdout.take()?);
    Some(Helper { _child: child, stdin, stdout })
}

pub fn call(request: Value) -> Result<String, String> {
    let mut slot = HELPER.lock().map_err(|_| "The helper stopped.")?;
    if slot.is_none() {
        *slot = start();
    }
    let helper = slot.as_mut().ok_or("Could not start the desktop helper.")?;
    let mut line = String::new();
    let sent = writeln!(helper.stdin, "{request}").is_ok() && helper.stdout.read_line(&mut line).is_ok_and(|n| n > 0);
    let reply: Value = match serde_json::from_str(&line) {
        Ok(reply) if sent => reply,
        _ => {
            *slot = None; // start afresh next time
            return Err("The desktop helper stopped. Try again.".into());
        }
    };
    let result = reply["result"].as_str().unwrap_or_default().to_string();
    if reply["ok"] == true { Ok(result) } else { Err(result) }
}

/// What is about to be clicked or typed into.
pub struct Target {
    name: String,
    kind: String,
    process: String,
}

impl Target {
    fn parse(text: &str) -> Target {
        let mut lines = text.split('\n').map(|l| l.trim_end_matches('\r').to_string());
        let mut next = || lines.next().unwrap_or_default();
        Target { name: next(), kind: next(), process: next() }
    }
}

/// Words on a button that delete, send, spend, reset or otherwise cannot easily be undone.
const RISKY: &[&str] = &[
    "delete", "remove", "uninstall", "erase", "format", "reset", "send", "submit", "post", "publish", "buy",
    "purchase", "pay", "order", "checkout", "subscribe", "transfer", "install", "sign out", "log out", "shut down",
    "restart", "discard", "don't save", "don’t save", "empty", "yes", "allow", "confirm", "turn off", "disable",
    "unfriend", "block", "leave", "clear", "wipe", "forget",
];
/// Typing into these can run any command.
const COMMAND_APPS: &[&str] = &["cmd", "powershell", "pwsh", "windowsterminal", "conhost", "openconsole", "wsl", "bash", "mintty", "regedit", "mmc", "taskmgr"];
/// Where pressing Enter usually sends something.
const SENDING_APPS: &[&str] = &[
    "discord", "slack", "outlook", "olk", "whatsapp", "telegram", "messenger", "teams", "ms-teams", "signal",
    "thunderbird", "chrome", "msedge", "firefox", "brave", "duckduckgo",
];

fn has_word(text: &str, word: &str) -> bool {
    let text = text.to_lowercase();
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

fn listed(list: &[&str], process: &str) -> bool {
    list.iter().any(|p| process.eq_ignore_ascii_case(p))
}

/// Anywhere that typed text can be run: a terminal (also one inside an editor), the Run box, Explorer's address bar.
fn command_place(target: &Target) -> bool {
    let name = target.name.to_lowercase();
    listed(COMMAND_APPS, &target.process)
        || has_word(&name, "terminal")
        || (target.process.eq_ignore_ascii_case("explorer") && (name == "open:" || name.contains("address")))
}

pub fn risky_click(target: &Target) -> bool {
    // Long names are content (a message, a page heading), not a button's label.
    // A bare "Clear" or "C" only empties a box; "Clear browsing data" and the like still ask.
    let button = !target.name.eq_ignore_ascii_case("clear") && target.name.chars().count() <= 40 && RISKY.iter().any(|w| has_word(&target.name, w));
    button || listed(COMMAND_APPS, &target.process) || target.process.eq_ignore_ascii_case("SecHealthUI")
}

fn search_box(target: &Target) -> bool {
    ["search", "address", "find"].iter().any(|w| target.name.to_lowercase().contains(w))
}

pub fn risky_keys(keys: &str, focus: &Target) -> bool {
    let keys = keys.to_lowercase().replace(' ', "");
    let parts: Vec<&str> = keys.split('+').collect();
    let enter = parts.contains(&"enter");
    let typing_in_box = matches!(focus.kind.as_str(), "Edit" | "Document" | "ComboBox");
    command_place(focus)
        || (enter && listed(SENDING_APPS, &focus.process) && !search_box(focus))
        || (parts.contains(&"delete") && (!typing_in_box || parts.contains(&"shift")))
        || keys == "alt+f4"
        || ((enter || (parts.contains(&"space") && !typing_in_box)) && RISKY.iter().any(|w| has_word(&focus.name, w)))
}

fn confirm(approve: &Approve, needed: bool, question: String) -> Result<(), String> {
    if needed && !approve(&question) { Err("The user did not allow that.".into()) } else { Ok(()) }
}

fn label(target: &Target) -> String {
    let name = if target.name.is_empty() { "an unnamed control".into() } else { format!("“{}”", target.name) };
    format!("{name} in {}", target.process)
}

/// The desktop actions Claude can call.
pub fn run(name: &str, args: &Value, approve: &Approve) -> Result<String, String> {
    let s = |key: &str| args[key].as_str().unwrap_or_default();
    let n = |key: &str| args[key].as_f64().unwrap_or(0.0) as i64;
    match name {
        "list_windows" => call(json!({ "cmd": "windows" })),
        "look_at_window" => call(json!({ "cmd": "look", "window": s("window") })),
        "focus_window" => call(json!({ "cmd": "focus", "window": s("window") })),
        "minimize_window" => call(json!({ "cmd": "minimize", "window": s("window") })),
        "close_window" => {
            let about = call(json!({ "cmd": "about", "window": s("window") }))?;
            let (title, process) = about.split_once('\n').unwrap_or((about.as_str(), ""));
            confirm(approve, listed(COMMAND_APPS, process.trim()), format!("Close {title}? A running command would stop."))?;
            call(json!({ "cmd": "close", "window": s("window") }))
        }
        "click" => {
            let target = Target::parse(&call(json!({ "cmd": "describe", "element": s("element") }))?);
            confirm(approve, risky_click(&target), format!("Click {}?", label(&target)))?;
            call(json!({ "cmd": "click", "element": s("element") }))
        }
        "click_at" => {
            let at = json!({ "cmd": "point", "x": n("x"), "y": n("y") });
            let target = Target::parse(&call(at)?);
            confirm(approve, risky_click(&target), format!("Click {}?", label(&target)))?;
            call(json!({ "cmd": "clickat", "x": n("x"), "y": n("y"), "double": args["double"] == true }))
        }
        "type_text" => {
            let element = s("element");
            let describe = if element.is_empty() { json!({ "cmd": "focused" }) } else { json!({ "cmd": "describe", "element": element }) };
            let target = Target::parse(&call(describe)?);
            let text = s("text");
            let sends = text.contains('\n') && listed(SENDING_APPS, &target.process);
            confirm(approve, command_place(&target) || sends, format!("Type this into {}?\n{text}", label(&target)))?;
            call(json!({ "cmd": "type", "element": element, "text": text }))
        }
        "press_keys" => {
            let focus = Target::parse(&call(json!({ "cmd": "focused" }))?);
            confirm(approve, risky_keys(s("keys"), &focus), format!("Press {} while on {}?", s("keys"), label(&focus)))?;
            call(json!({ "cmd": "keys", "keys": s("keys") }))
        }
        "arrange_window" => call(json!({ "cmd": "arrange", "window": s("window"), "place": s("place") })),
        "scroll" => call(json!({ "cmd": "scroll", "element": s("element"), "direction": s("direction") })),
        _ => Err("Unknown action.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &str, kind: &str, process: &str) -> Target {
        Target { name: name.into(), kind: kind.into(), process: process.into() }
    }

    #[test]
    fn risky_things_need_approval() {
        for name in ["Delete", "Send", "Uninstall", "Yes", "Don't save", "Reset this PC"] {
            assert!(risky_click(&target(name, "Button", "SystemSettings")), "{name}");
        }
        for name in ["Clear", "Bluetooth & devices", "Display", "Sender details", "Postcards", "Next"] {
            assert!(!risky_click(&target(name, "Button", "SystemSettings")), "{name}");
        }
        assert!(risky_keys("enter", &target("Message #general", "Edit", "Discord")));
        assert!(!risky_keys("enter", &target("Address and search bar", "Edit", "chrome")));
        assert!(risky_keys("enter", &target("", "Edit", "WindowsTerminal")));
        assert!(risky_keys("delete", &target("photo.jpg", "ListItem", "explorer")));
        assert!(!risky_keys("ctrl+f", &target("", "Document", "notepad")));
        assert!(command_place(&target("Open:", "Edit", "explorer")));
        assert!(command_place(&target("Address Bar", "Edit", "explorer")));
        assert!(command_place(&target("Terminal 1, pwsh", "Edit", "Code")));
        assert!(!command_place(&target("Search Box", "Edit", "explorer")));
    }
}

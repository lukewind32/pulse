//! A tiny tool server (MCP over HTTP) through which Claude calls Pulse's actions. It listens only on
//! this PC, and accepts only the one-time key belonging to the question being answered right now.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use crate::{actions, hands};

/// Whether the current question may see and operate other apps.
static SCREEN: AtomicBool = AtomicBool::new(false);
/// Whether it may use files, apps and games.
static FILES: AtomicBool = AtomicBool::new(false);

pub fn allow(files: bool, screen: bool) {
    FILES.store(files, Ordering::Relaxed);
    SCREEN.store(screen, Ordering::Relaxed);
}

pub fn screen_allowed() -> bool {
    SCREEN.load(Ordering::Relaxed)
}

fn tools() -> Value {
    actions::tools(FILES.load(Ordering::Relaxed), SCREEN.load(Ordering::Relaxed))
}

/// Asks the user about an action; the first argument is the key of the question that wants it.
pub type Ask = dyn Fn(&str, &str) -> bool + Send + Sync;

pub struct Server {
    pub url: String,
    key: Arc<Mutex<Option<String>>>,
}

impl Server {
    pub fn start(ask: Arc<Ask>) -> Option<Server> {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let url = format!("http://{}/mcp", listener.local_addr().ok()?);
        let key = Arc::new(Mutex::new(None));
        let current = key.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (current, ask) = (current.clone(), ask.clone());
                std::thread::spawn(move || serve(stream, &current, &*ask));
            }
        });
        Some(Server { url, key })
    }

    /// A fresh key for a new question. Earlier keys stop working.
    pub fn open(&self) -> Option<String> {
        let mut bytes = [0u8; 24];
        let status = unsafe {
            BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), bytes.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
        };
        if status != 0 {
            return None;
        }
        let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        *self.key.lock().ok()? = Some(key.clone());
        Some(key)
    }

    pub fn close(&self) {
        if let Ok(mut key) = self.key.lock() {
            *key = None;
        }
    }
}

fn serve(stream: TcpStream, current: &Mutex<Option<String>>, ask: &Ask) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut input = BufReader::new(stream);
    loop {
        let mut request = String::new();
        if input.read_line(&mut request).unwrap_or(0) == 0 {
            return;
        }
        let (mut length, mut key) = (0usize, String::new());
        loop {
            let mut line = String::new();
            if input.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let Some((name, value)) = line.trim().split_once(':') else { break };
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("authorization") {
                key = value.trim().trim_start_matches("Bearer ").to_string();
            }
        }
        if length > 1_000_000 {
            return;
        }
        let mut body = vec![0; length];
        if input.read_exact(&mut body).is_err() {
            return;
        }

        let allowed = || current.lock().is_ok_and(|c| c.as_deref() == Some(key.as_str()));
        let (status, reply) = if !allowed() {
            ("401 Unauthorized", None)
        } else if !request.starts_with("POST ") {
            ("405 Method Not Allowed", None)
        } else {
            match serde_json::from_slice::<Value>(&body) {
                Ok(message) if !message["id"].is_null() => {
                    let approve = |text: &str| ask(&key, text) && allowed();
                    ("200 OK", Some(answer(&message, &approve)))
                }
                Ok(_) => ("202 Accepted", None), // a notification
                Err(_) => ("400 Bad Request", None),
            }
        };
        let body = reply.map(|r| r.to_string()).unwrap_or_default();
        let head = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len());
        if out.write_all(head.as_bytes()).and_then(|_| out.write_all(body.as_bytes())).is_err() {
            return;
        }
    }
}

fn answer(message: &Value, approve: &actions::Approve) -> Value {
    let params = &message["params"];
    let result = match message["method"].as_str() {
        Some("initialize") => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "pulse", "version": "1" },
        }),
        Some("ping") => json!({}),
        Some("tools/list") => json!({ "tools": tools() }),
        Some("tools/call") => {
            let name = params["name"].as_str().unwrap_or_default();
            let arguments = &params["arguments"];
            let listed = tools().as_array().is_some_and(|all| all.iter().any(|t| t["name"] == name));
            if name == "screenshot" && listed {
                let outcome = hands::call(json!({ "cmd": "screenshot", "window": arguments["window"].as_str().unwrap_or_default() }));
                log(name, arguments, &outcome.as_ref().map(|_| String::new()).map_err(Clone::clone));
                let content = match outcome {
                    Ok(data) => json!({ "content": [{ "type": "image", "data": data, "mimeType": "image/jpeg" }] }),
                    Err(why) => json!({ "content": [{ "type": "text", "text": why }], "isError": true }),
                };
                return json!({ "jsonrpc": "2.0", "id": message["id"], "result": content });
            }
            let outcome = if listed { actions::run(name, arguments, approve) } else { Err("That action is switched off.".into()) };
            log(name, &params["arguments"], &outcome);
            let failed = outcome.is_err();
            let text = outcome.unwrap_or_else(|e| e);
            json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
        }
        _ => return json!({ "jsonrpc": "2.0", "id": message["id"], "error": { "code": -32601, "message": "Not supported" } }),
    };
    json!({ "jsonrpc": "2.0", "id": message["id"], "result": result })
}

/// Keeps a plain record of what Pulse did, for the user to check.
fn log(name: &str, arguments: &Value, outcome: &Result<String, String>) {
    let Some(dir) = std::env::var_os("LOCALAPPDATA") else { return };
    let path = std::path::Path::new(&dir).join(r"Pulse\actions.log");
    if path.metadata().is_ok_and(|m| m.len() > 500_000) {
        let _ = std::fs::remove_file(&path);
    }
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let result = match outcome {
        Ok(_) => "done".to_string(),
        Err(why) => format!("not done: {why}"),
    };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{seconds}\t{name}\t{arguments}\t{result}");
    }
}

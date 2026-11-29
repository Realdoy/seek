// Site permissions (camera, microphone, location, notifications, clipboard...).
// A site that asks gets Seek's own small card in the column: Allow or Block,
// remembered per site in sites.json (Settings › Sites). webview2.rs holds the
// waiting WebView2 request until you answer.

use std::collections::HashMap;
use std::sync::Mutex;

pub struct Pending {
    pub host: String,
    pub kind: String,
    pub tab: u64,
}

static PENDING: Mutex<Option<HashMap<u64, Pending>>> = Mutex::new(None);
static NEXT: Mutex<u64> = Mutex::new(0);

pub fn wait(host: String, kind: String, tab: u64) -> u64 {
    let mut n = NEXT.lock().unwrap();
    *n += 1;
    PENDING.lock().unwrap().get_or_insert_with(HashMap::new).insert(*n, Pending { host, kind, tab });
    *n
}

pub fn take(id: u64) -> Option<Pending> {
    PENDING.lock().unwrap().as_mut().and_then(|m| m.remove(&id))
}

pub fn remember(host: &str, kind: &str, allow: bool) {
    crate::sites::edit(host, |s| {
        s.permissions.insert(kind.to_string(), if allow { "allow" } else { "block" }.to_string());
    });
}

/// Settings › Sites: "ask", "allow" or "block" for one kind on one site.
pub fn set(host: &str, kind: &str, value: &str) {
    crate::sites::edit(host, |s| {
        if value == "allow" || value == "block" {
            s.permissions.insert(kind.to_string(), value.to_string());
        } else {
            s.permissions.remove(kind);
        }
    });
}

/// Words for the card: "use your camera".
pub fn wording(kind: &str) -> &'static str {
    match kind {
        "camera" => "use your camera",
        "microphone" => "use your microphone",
        "location" => "know your location",
        "notifications" => "show notifications",
        "clipboard" => "read your clipboard",
        "sensors" => "use motion sensors",
        "downloads" => "download several files",
        "files" => "read and change files",
        "midi" => "use MIDI devices",
        "fonts" => "use your fonts",
        "windows" => "manage windows",
        "autoplay" => "play sound by itself",
        _ => "use a device",
    }
}

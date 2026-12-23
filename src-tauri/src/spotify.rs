// Connect Spotify (optional, Settings › Music): a ♥ for the song playing and
// "Up next" in the Now playing card.
//
// Spotify gives a hobby app's key to at most five people with Premium, and a
// key for everyone only to big companies. So Seek ships no key: each person
// makes their own free app on developer.spotify.com and pastes its Client ID.
// Sign-in is the PKCE kind (no secret), answered on 127.0.0.1. The tokens are
// sealed with Windows' DPAPI, like saved passwords. Nothing runs unless you
// connect, and then only one call per new song and one when you open Up next.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Runtime};

pub const REDIRECT: &str = "http://127.0.0.1:43821/callback";
const SCOPES: &str = "user-read-currently-playing user-read-playback-state user-library-read user-library-modify";
const FILE: &str = "spotify.bin";
const API: &str = "https://api.spotify.com/v1";

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct Tokens {
    client_id: String,
    access: String,
    refresh: String,
    /// When `access` stops working (Unix seconds).
    expires: u64,
}

static TOKENS: Mutex<Option<Tokens>> = Mutex::new(None);
static LOADED: std::sync::Once = std::sync::Once::new();
/// The song Spotify says is playing (its URI), for the ♥.
static CURRENT: Mutex<String> = Mutex::new(String::new());

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn tokens() -> Option<Tokens> {
    LOADED.call_once(|| {
        let t = std::fs::read(crate::store::path(FILE))
            .ok()
            .and_then(|b| crate::vault::unprotect(&b))
            .and_then(|b| serde_json::from_slice::<Tokens>(&b).ok());
        *TOKENS.lock().unwrap() = t;
    });
    TOKENS.lock().unwrap().clone()
}

fn store(t: Option<Tokens>) {
    let path = crate::store::path(FILE);
    match &t {
        Some(t) => {
            if let Some(sealed) = serde_json::to_vec(t).ok().and_then(|j| crate::vault::protect(&j)) {
                crate::store::write(&path, &sealed);
            }
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
    *TOKENS.lock().unwrap() = t;
}

pub fn connected() -> bool {
    tokens().is_some()
}

/// For Settings › Music.
pub fn status() -> serde_json::Value {
    serde_json::json!({ "connected": connected(), "redirect": REDIRECT })
}

pub fn disconnect<R: Runtime>(app: &AppHandle<R>) {
    store(None);
    CURRENT.lock().unwrap().clear();
    crate::browser::emit_all(app, "spotify", status());
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn random(n: usize) -> String {
    use aes_gcm::aead::rand_core::RngCore;
    let mut b = vec![0u8; n];
    aes_gcm::aead::OsRng.fill_bytes(&mut b);
    crate::music::base64(&b, true)
}

/// Spotify's token answer → saved tokens.
fn take_tokens(client_id: &str, body: &str, old_refresh: &str) -> Result<Tokens, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|_| "Spotify gave an odd answer.".to_string())?;
    let access = v["access_token"].as_str().ok_or("Spotify didn't sign you in.")?.to_string();
    let t = Tokens {
        client_id: client_id.to_string(),
        access,
        refresh: v["refresh_token"].as_str().unwrap_or(old_refresh).to_string(),
        expires: now() + v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(60),
    };
    store(Some(t.clone()));
    Ok(t)
}

/// Starts signing in: opens Spotify's page in a tab and waits (up to five
/// minutes) on 127.0.0.1 for it to send you back.
pub fn connect<R: Runtime>(app: &AppHandle<R>, client_id: String) -> Result<(), String> {
    let client_id: String = client_id.trim().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if client_id.len() < 16 {
        return Err("That doesn't look like a Client ID (32 letters and numbers, from your app's page on developer.spotify.com).".into());
    }
    let listener = TcpListener::bind("127.0.0.1:43821").map_err(|_| "Another sign-in is already waiting. Finish or close it, then try again.".to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let verifier = random(48);
    let challenge = {
        use sha2::{Digest, Sha256};
        crate::music::base64(&Sha256::digest(verifier.as_bytes()), true)
    };
    let state = random(12);
    let url = format!(
        "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}",
        enc(&client_id),
        enc(SCOPES),
        enc(REDIRECT),
        challenge,
        state
    );
    let tab = crate::browser::open(app, url, false, false);
    let app = app.clone();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            let Ok((mut sock, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(250));
                continue;
            };
            let _ = sock.set_nonblocking(false);
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = [0u8; 4096];
            let n = sock.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let line = req.lines().next().unwrap_or("");
            let target = line.split(' ').nth(1).unwrap_or("");
            if !target.starts_with("/callback") {
                let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|p| p.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
            // Not the answer to this sign-in (any page can call this address): the real one can still come.
            if param("state") != state {
                let _ = sock.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            let result = if !param("error").is_empty() {
                Err("Spotify said no (you may have pressed Cancel).".to_string())
            } else {
                let code = param("code");
                agent()
                    .post("https://accounts.spotify.com/api/token")
                    .send_form([
                        ("grant_type", "authorization_code"),
                        ("code", code.as_str()),
                        ("redirect_uri", REDIRECT),
                        ("client_id", client_id.as_str()),
                        ("code_verifier", verifier.as_str()),
                    ])
                    .map_err(|e| format!("Spotify didn't sign you in ({e}). Check that the app's Redirect URI is {REDIRECT} and that you're one of its users."))
                    .and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()))
                    .and_then(|body| take_tokens(&client_id, &body, ""))
                    .map(|_| ())
            };
            let (head, text) = match &result {
                Ok(()) => ("Spotify is connected", "You can close this tab. Seek's Now playing card now has a ♥ and Up next."),
                Err(e) => ("Spotify isn't connected", e.as_str()),
            };
            let html = format!(
                "<!doctype html><meta charset=utf-8><title>{head}</title><body style=\"font:15px system-ui;display:grid;place-items:center;height:90vh;color:#222\"><div style=\"text-align:center\"><h2>{head}</h2><p>{}</p></div>",
                text.replace('<', "&lt;")
            );
            let _ = sock.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len()).as_bytes());
            let _ = sock.flush();
            crate::browser::emit_all(&app, "spotify", match &result {
                Ok(()) => status(),
                Err(e) => serde_json::json!({ "connected": false, "redirect": REDIRECT, "error": e }),
            });
            if result.is_ok() {
                // Done: close the sign-in tab after a moment.
                std::thread::sleep(Duration::from_millis(1500));
                if let Some(id) = tab {
                    crate::browser::close(&app, id);
                }
            }
            return;
        }
    });
    Ok(())
}

/// A working access token, refreshed when it ran out.
fn access() -> Option<String> {
    let t = tokens()?;
    if now() < t.expires {
        return Some(t.access);
    }
    let body = agent()
        .post("https://accounts.spotify.com/api/token")
        .send_form([("grant_type", "refresh_token"), ("refresh_token", t.refresh.as_str()), ("client_id", t.client_id.as_str())])
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    take_tokens(&t.client_id, &body, &t.refresh).ok().map(|t| t.access)
}

fn call(method: &str, path: &str) -> Result<String, String> {
    let token = access().ok_or("Spotify isn't connected.")?;
    let url = format!("{API}{path}");
    let auth = format!("Bearer {token}");
    let a = agent();
    let res = match method {
        "PUT" => a.put(&url).header("Authorization", &auth).send_empty(),
        "DELETE" => a.delete(&url).header("Authorization", &auth).call(),
        _ => a.get(&url).header("Authorization", &auth).call(),
    };
    match res {
        Ok(mut r) => r.body_mut().read_to_string().map_err(|e| e.to_string()),
        Err(ureq::Error::StatusCode(401)) => Err("Spotify signed Seek out. Connect again in Settings › Music.".into()),
        Err(ureq::Error::StatusCode(403)) => Err("Spotify said no: this needs Premium, and you must be a user of your Spotify app.".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn liked(uri: &str) -> Option<bool> {
    let body = call("GET", &format!("/me/library/contains?uris={}", enc(uri))).ok()?;
    serde_json::from_str::<Vec<bool>>(&body).ok()?.first().copied()
}

/// A new song started in Spotify (the app or its web player): find out
/// which one it is and whether it's liked, for the card's ♥.
pub fn song_changed<R: Runtime>(app: &AppHandle<R>, player: &str, title: &str) {
    if player != "Spotify" || !connected() {
        return;
    }
    let app = app.clone();
    let title = title.to_string();
    std::thread::spawn(move || {
        // Spotify's servers hear about the new song a moment after the app.
        for wait in [400, 1500] {
            std::thread::sleep(Duration::from_millis(wait));
            let Ok(body) = call("GET", "/me/player/currently-playing") else { continue };
            let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            let uri = v["item"]["uri"].as_str().unwrap_or("").to_string();
            let name = v["item"]["name"].as_str().unwrap_or("");
            if uri.is_empty() || (name != title && wait == 400) {
                continue;
            }
            let like = liked(&uri);
            *CURRENT.lock().unwrap() = uri.clone();
            crate::browser::emit_all(&app, "spotifytrack", serde_json::json!({ "uri": uri, "title": name, "liked": like }));
            return;
        }
    });
}

/// The ♥: saves the song playing to (or takes it out of) your Liked Songs.
pub fn like(on: bool) -> Result<bool, String> {
    let uri = CURRENT.lock().unwrap().clone();
    if uri.is_empty() {
        return Err("Spotify hasn't said which song this is yet.".into());
    }
    call(if on { "PUT" } else { "DELETE" }, &format!("/me/library?uris={}", enc(&uri)))?;
    Ok(on)
}

/// Up next: the first songs in your Spotify queue.
pub fn queue() -> Result<Vec<serde_json::Value>, String> {
    let body = call("GET", "/me/player/queue")?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| "Spotify gave an odd answer.".to_string())?;
    let items = v["queue"].as_array().cloned().unwrap_or_default();
    Ok(items
        .iter()
        .take(6)
        .map(|it| {
            let artist = it["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_else(|| it["show"]["name"].as_str().unwrap_or("").to_string());
            let images = it["album"]["images"].as_array().or_else(|| it["images"].as_array()).cloned().unwrap_or_default();
            // The smallest cover: the card shows it at 28 px.
            let art = images.iter().min_by_key(|i| i["width"].as_u64().unwrap_or(9999)).and_then(|i| i["url"].as_str()).unwrap_or("");
            serde_json::json!({ "title": it["name"], "artist": artist, "art": art })
        })
        .collect())
}

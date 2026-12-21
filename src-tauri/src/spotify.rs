//! Optional personal Spotify connection. Public client, PKCE, loopback only.
//! The UI never receives a token. Windows DPAPI protects saved credentials.
use aes_gcm::aead::{rand_core::RngCore, OsRng};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Url};

const FILE: &str = "spotify-session.bin";
const CALLBACK: &str = "http://127.0.0.1:43821/callback";
const QUEUE: &str = "https://api.spotify.com/v1/me/player/queue";
static LOCK: Mutex<()> = Mutex::new(());
type Res<T> = Result<T, String>;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn nonce() -> String {
    let mut data = [0; 32];
    OsRng.fill_bytes(&mut data);
    B64.encode(data)
}
fn http() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}
fn error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(429) => "Spotify rate limit reached. Try again later.",
        ureq::Error::StatusCode(401 | 400) => {
            "Reconnect Spotify and check the client ID and redirect URI."
        }
        ureq::Error::StatusCode(403) => {
            "Spotify denied access. Check app permissions and account eligibility."
        }
        _ => "Spotify did not respond. Check your connection.",
    }
    .into()
}
fn load() -> Option<Value> {
    let bytes = std::fs::read(crate::store::path(FILE)).ok()?;
    serde_json::from_slice(&crate::passwords::unprotect(&bytes)?).ok()
}
fn exchange(client: &str, fields: &[(&str, &str)], old: &str) -> Res<Value> {
    let mut form = Url::parse("https://accounts.spotify.com/").unwrap();
    form.query_pairs_mut()
        .append_pair("client_id", client)
        .extend_pairs(fields.iter().copied());
    let mut res = http()
        .post("https://accounts.spotify.com/api/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.query().unwrap_or_default())
        .map_err(error)?;
    let v: Value = serde_json::from_str(&res.body_mut().read_to_string().map_err(error)?)
        .map_err(|_| "Invalid Spotify reply")?;
    let token = v["access_token"]
        .as_str()
        .ok_or("Spotify did not return a token")?;
    let refresh = v["refresh_token"].as_str().unwrap_or(old);
    if refresh.is_empty() {
        return Err("Spotify did not grant offline access.".into());
    }
    let saved = json!({"client":client,"token":token,"refresh":refresh,"until":now()+v["expires_in"].as_u64().unwrap_or(3600)});
    let encrypted = crate::passwords::protect(saved.to_string().as_bytes())
        .ok_or("Windows could not protect Spotify credentials")?;
    let path = crate::store::path(FILE);
    crate::store::write(&path, &encrypted);
    if load().as_ref() != Some(&saved) {
        return Err("Could not save your Spotify connection.".into());
    }
    Ok(saved)
}
fn callback(line: &str, state: &str) -> Option<Res<String>> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "GET" {
        return None;
    }
    let target = fields.next()?;
    if !target.starts_with("/callback?") {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1:43821{target}")).ok()?;
    let param = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    if param("state")? != state {
        return None;
    }
    Some(
        param("code")
            .filter(|c| !c.is_empty())
            .ok_or("Spotify sign-in cancelled.".into()),
    )
}
fn connect(app: &AppHandle, client: &str) -> Res<()> {
    if client.len() != 32 || !client.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Enter the 32-character Spotify client ID.".into());
    }
    let socket = TcpListener::bind("127.0.0.1:43821")
        .map_err(|_| "Spotify sign-in is already open or port 43821 is busy.")?;
    socket
        .set_nonblocking(true)
        .map_err(|_| "Cannot start sign-in")?;
    let verifier = nonce();
    let state = nonce();
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse("https://accounts.spotify.com/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", client),
        ("redirect_uri", CALLBACK),
        ("response_type", "code"),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("state", &state),
        (
            "scope",
            "user-read-playback-state user-read-currently-playing user-library-modify",
        ),
    ]);
    crate::browser::open(app, url.to_string(), false, false);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(150) {
        let Ok((mut stream, _)) = socket.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .is_err()
        {
            continue;
        }
        let mut bytes = [0; 8192];
        let mut len = 0;
        while len < bytes.len()
            && !bytes[..len].contains(&b'\n')
            && start.elapsed() < Duration::from_secs(150)
        {
            match stream.read(&mut bytes[len..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => len += n,
            }
        }
        let line = String::from_utf8_lossy(&bytes[..len]);
        let Some(code) = callback(&line, &state) else {
            continue;
        };
        let result = code.and_then(|c| {
            exchange(
                client,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &c),
                    ("redirect_uri", CALLBACK),
                    ("code_verifier", &verifier),
                ],
                "",
            )
        });
        let msg = if result.is_ok() {
            "Connected to Spotify. You can close this tab."
        } else {
            "Connection failed. Return to Seek Music settings."
        };
        let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{msg}");
        return result.map(|_| ());
    }
    Err("Spotify sign-in timed out.".into())
}
fn track(v: &Value) -> Option<Value> {
    let id = v["uri"].as_str()?.strip_prefix("spotify:track:")?;
    if id.len() != 22 || !id.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(
        json!({"uri":v["uri"],"name":v["name"].as_str()?,"artist":v["artists"][0]["name"].as_str().unwrap_or(""),"id":id}),
    )
}
fn run(app: AppHandle, action: String, input: String) -> Res<Value> {
    if action == "status" {
        return Ok(json!(load().is_some()));
    }
    let _guard = LOCK
        .try_lock()
        .map_err(|_| "Another Spotify action is in progress.")?;
    if action == "connect" {
        connect(&app, input.trim())?;
        return Ok(json!(true));
    }
    if action == "disconnect" {
        if let Err(e) = std::fs::remove_file(crate::store::path(FILE)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err("Could not remove credentials".into());
            }
        }
        return Ok(json!(false));
    }
    let mut v = load().ok_or("Connect Spotify in Settings → Music first.")?;
    if v["until"].as_u64().unwrap_or(0) <= now() + 90 {
        let r = v["refresh"].as_str().ok_or("Reconnect Spotify")?;
        v = exchange(
            v["client"].as_str().ok_or("Reconnect Spotify")?,
            &[("grant_type", "refresh_token"), ("refresh_token", r)],
            r,
        )?;
    }
    let auth = format!("Bearer {}", v["token"].as_str().ok_or("Reconnect Spotify")?);
    match action.as_str() {
        "queue" => {
            let mut response = http()
                .get(QUEUE)
                .header("Authorization", &auth)
                .call()
                .map_err(error)?;
            let raw = response
                .body_mut()
                .with_config()
                .limit(2_000_000)
                .read_to_string()
                .map_err(error)?;
            let queue: Value =
                serde_json::from_str(&raw).map_err(|_| "Start playing music in Spotify first.")?;
            Ok(
                json!({"current":track(&queue["currently_playing"]),"next":queue["queue"].as_array().into_iter().flatten().filter_map(track).take(6).collect::<Vec<_>>()}),
            )
        }
        "like" => {
            if track(&json!({"uri":input,"name":""})).is_none() {
                return Err("Select a Spotify song.".into());
            }
            let mut url = Url::parse("https://api.spotify.com/v1/me/library").unwrap();
            url.query_pairs_mut().append_pair("uris", &input);
            http()
                .put(url.as_str())
                .header("Authorization", &auth)
                .send_empty()
                .map_err(error)?;
            Ok(json!(true))
        }
        _ => Err("Unknown Spotify action".into()),
    }
}
#[tauri::command]
pub async fn spotify_action(app: AppHandle, action: String, input: Option<String>) -> Res<Value> {
    tauri::async_runtime::spawn_blocking(move || run(app, action, input.unwrap_or_default()))
        .await
        .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_callback() {
        assert!(callback("GET /callback?code=x&state=no HTTP/1.1", "ok").is_none());
        assert_eq!(
            callback("GET /callback?code=x&state=ok HTTP/1.1", "ok")
                .unwrap()
                .unwrap(),
            "x"
        );
        assert!(
            callback("GET /callback?error=denied&state=ok HTTP/1.1", "ok")
                .unwrap()
                .is_err()
        );
    }
    #[test]
    fn validates_tracks() {
        assert!(track(&json!({"uri":"spotify:track:abc&other","name":"X"})).is_none());
        assert!(track(&json!({"uri":"spotify:track:7a3LWj5xSFhFRYmztS8wgK","name":"X"})).is_some());
    }
}

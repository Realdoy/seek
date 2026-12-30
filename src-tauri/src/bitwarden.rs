// Your own Bitwarden server (Vaultwarden): Settings › Passwords › Connect.
// Its logins are offered next to the ones saved in Seek, and a new one can be
// saved there.
//
// - The master password never leaves this file and is never kept: a key is made
//   from it (as Bitwarden's own apps do), and the server only gets a hash.
// - Kept in bitwarden.bin, sealed like Seek's own passwords (vault.rs): the
//   vault's key, the sign-in and a copy of the logins, so they fill in without
//   internet. With "stay unlocked" off only the address and email are kept.
// - No timer: the vault is read again when a sign-in page asks and the copy is
//   older than a quarter of an hour.
// - Never in Seek's sync, and no page or AI app can reach any of this.

use crate::passwords::{relation, Match};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const FILE: &str = "bitwarden.bin";
/// A copy older than this is read again when a sign-in page asks.
const FRESH: u64 = 15 * 60;
const LOCKED: &str = "Your vault is locked. Unlock it in Settings › Passwords.";
/// The biggest vault Seek reads.
const MOST: u64 = 64 * 1024 * 1024;

// ---- Bitwarden's locks

/// 32 bytes to encrypt with, 32 to check with.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Key(Vec<u8>);

mod lock {
    use super::Key;
    use aes_gcm::aead::rand_core::RngCore;
    use cbc::cipher::{block_padding::Pkcs7, BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
    use hmac::{Hmac, Mac};
    use sha2::{Digest, Sha256};

    /// How the server says the key is made from the master password. It could
    /// name a weak way to learn more from the hash, so there are lower limits
    /// (Bitwarden's own), and upper ones so it can't hang Seek.
    pub enum Kdf {
        Pbkdf2 { rounds: u32 },
        Argon2 { rounds: u32, mib: u32, lanes: u32 },
    }

    impl Kdf {
        pub fn of(v: &serde_json::Value) -> Result<Kdf, String> {
            let n = |k: &str| v[k].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
            let (rounds, mib, lanes) = (n("kdfIterations"), n("kdfMemory"), n("kdfParallelism"));
            match v["kdf"].as_u64() {
                Some(0) if (5_000..=10_000_000).contains(&rounds) => Ok(Kdf::Pbkdf2 { rounds }),
                Some(1) if (2..=20).contains(&rounds) && (15..=1024).contains(&mib) && (1..=16).contains(&lanes) => Ok(Kdf::Argon2 { rounds, mib, lanes }),
                Some(0 | 1) => Err("The server asks for a way to protect your master password that isn't safe, so nothing was sent.".into()),
                _ => Err("That address answered, but not like a Vaultwarden server.".into()),
            }
        }

        fn master(&self, password: &str, email: &str) -> Result<[u8; 32], String> {
            match *self {
                Kdf::Pbkdf2 { rounds } => Ok(pbkdf2::pbkdf2_hmac_array::<Sha256, 32>(password.as_bytes(), email.as_bytes(), rounds)),
                Kdf::Argon2 { rounds, mib, lanes } => {
                    let mut out = [0u8; 32];
                    let how = argon2::Params::new(mib * 1024, rounds, lanes, Some(32)).map_err(|e| e.to_string())?;
                    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, how)
                        .hash_password_into(password.as_bytes(), &Sha256::digest(email.as_bytes()), &mut out)
                        .map_err(|e| e.to_string())?;
                    Ok(out)
                }
            }
        }

        /// The key that opens the vault's key, and the hash the server gets.
        pub fn unlock(&self, password: &str, email: &str) -> Result<(Key, String), String> {
            let master = self.master(password, email)?;
            let hash = pbkdf2::pbkdf2_hmac_array::<Sha256, 32>(&master, password.as_bytes(), 1);
            // HKDF-Expand, one block each.
            let part = |name: &[u8]| mac(&master, &[name, &[1]]).finalize().into_bytes();
            Ok((Key([part(b"enc"), part(b"mac")].concat()), crate::music::base64(&hash, false)))
        }
    }

    fn mac(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any length works");
        parts.iter().for_each(|p| m.update(p));
        m
    }

    /// Opens "2.iv|text|mac". Older kinds without a check are refused.
    pub fn open(key: &Key, text: &str) -> Option<Vec<u8>> {
        let mut parts = text.strip_prefix("2.")?.split('|').map(crate::import::base64);
        let (iv, data, check) = (parts.next()??, parts.next()??, parts.next()??);
        if key.0.len() != 64 {
            return None;
        }
        mac(&key.0[32..], &[&iv, &data]).verify_slice(&check).ok()?;
        cbc::Decryptor::<aes::Aes256>::new_from_slices(&key.0[..32], &iv).ok()?.decrypt_padded_vec::<Pkcs7>(&data).ok()
    }

    pub fn seal(key: &Key, data: &[u8]) -> Option<String> {
        let mut iv = [0u8; 16];
        aes_gcm::aead::OsRng.fill_bytes(&mut iv);
        let data = cbc::Encryptor::<aes::Aes256>::new_from_slices(key.0.get(..32)?, &iv).ok()?.encrypt_padded_vec::<Pkcs7>(data);
        let check = mac(key.0.get(32..64)?, &[&iv, &data]).finalize().into_bytes();
        let b = |x: &[u8]| crate::music::base64(x, false);
        Some(format!("2.{}|{}|{}", b(&iv), b(&data), b(&check)))
    }

    /// A key inside another one.
    pub fn open_key(key: &Key, text: &str) -> Option<Key> {
        open(key, text).filter(|k| k.len() == 64).map(Key)
    }

    /// An organisation's key, sent to you with your public key ("4.data").
    pub fn open_shared(private: &rsa::RsaPrivateKey, text: &str) -> Option<Key> {
        let data = crate::import::base64(text.strip_prefix("4.")?)?;
        private.decrypt(rsa::Oaep::new::<sha1::Sha1>(), &data).ok().filter(|k| k.len() == 64).map(Key)
    }

    pub fn private_key(der: &[u8]) -> Option<rsa::RsaPrivateKey> {
        rsa::pkcs8::DecodePrivateKey::from_pkcs8_der(der).ok()
    }
}

// ---- what is kept

/// One website of one login in the vault.
#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    pub id: String,
    pub host: String,
    pub user: String,
    pub pass: String,
    /// "Match detection" narrower than the whole site: only on this very host.
    only: bool,
    /// Never by itself: it's for one address, not all of the host.
    pick: bool,
    /// "Master password re-prompt" is on: asks if it's you first.
    pub ask: bool,
    /// Shared with you with its password hidden: fills in, but isn't shown.
    hidden: bool,
}

impl Login {
    fn on(&self, page: &str) -> Option<Match> {
        relation(&self.host, page).filter(|m| !self.only || *m == Match::Exact)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Account {
    server: String,
    email: String,
    /// What the server knows this Seek by.
    device: String,
    /// Lets this Seek skip the second step next time.
    remember: String,
    /// Stay unlocked after Seek closes.
    keep: bool,
    /// New logins go into the vault instead of Seek's own list.
    save: bool,
    refresh: String,
    key: Option<Key>,
    logins: Vec<Login>,
    synced: u64,
}

#[derive(Default)]
struct State {
    account: Option<Account>,
    /// Counts connecting and disconnecting, so work that was under way for the
    /// old one is thrown away.
    turn: u64,
    access: String,
    expires: Option<Instant>,
    tried: Option<Instant>,
    problem: String,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE
        .get_or_init(|| {
            let account = crate::store::read(FILE).ok().and_then(|b| crate::vault::unprotect(&b)).and_then(|b| serde_json::from_slice(&b).ok());
            Mutex::new(State { account, ..Default::default() })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// One conversation with the server at a time.
static TALKING: Mutex<()> = Mutex::new(());

fn talking() -> MutexGuard<'static, ()> {
    TALKING.lock().unwrap_or_else(|e| e.into_inner())
}

fn store(a: &Account) -> Result<(), String> {
    let mut a = a.clone();
    if !a.keep {
        (a.refresh, a.key, a.logins, a.synced) = Default::default();
    }
    let sealed = serde_json::to_vec(&a).ok().and_then(|j| crate::vault::protect(&j)).ok_or(crate::vault::NOT_READY)?;
    crate::store::try_write(&crate::store::path(FILE), &sealed).map_err(|e| format!("It couldn't be saved: {e}"))
}

type Changed = Box<dyn Fn() + Send + Sync>;
static CHANGED: OnceLock<Changed> = OnceLock::new();

/// `changed` is called when the vault's logins or the connection changed.
pub fn start(changed: impl Fn() + Send + Sync + 'static) {
    let _ = CHANGED.set(Box::new(changed));
}

fn changed() {
    if let Some(f) = CHANGED.get() {
        f();
    }
}

// ---- talking to the server

enum Fail {
    /// The server says this Seek isn't signed in any more.
    SignedOut,
    /// The second step of signing in: which kinds the account has.
    Code(Vec<u64>),
    Other(String),
}

impl From<String> for Fail {
    fn from(s: String) -> Self {
        Fail::Other(s)
    }
}

impl From<&str> for Fail {
    fn from(s: &str) -> Self {
        Fail::Other(s.into())
    }
}

impl Fail {
    fn text(self) -> String {
        match self {
            Fail::SignedOut => "Your server signed Seek out. Enter your master password again in Settings › Passwords.".into(),
            Fail::Code(_) => "Your server asks for a code.".into(),
            Fail::Other(s) => s,
        }
    }
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .timeout_global(Some(Duration::from_secs(30)))
            .timeout_connect(Some(Duration::from_secs(10)))
            // What is sent is only ever for the address you typed.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .max_idle_connections(0)
            .build()
            .into()
    })
}

enum Body<'a> {
    None,
    Form(&'a [(&'a str, &'a str)]),
    Json(Value),
}

/// Sends a request; returns the status and what came back, names in camelCase
/// (older servers write them with a capital).
fn send(method: &str, url: &str, access: &str, body: Body) -> Result<(u16, Value), String> {
    let mut r = ureq::http::Request::builder()
        .method(method)
        .uri(url)
        .header("Accept", "application/json")
        .header("Bitwarden-Client-Name", "desktop")
        .header("Bitwarden-Client-Version", "2026.11.0")
        .header("Device-Type", DEVICE);
    if !access.is_empty() {
        r = r.header("Authorization", format!("Bearer {access}"));
    }
    let (kind, bytes) = match body {
        Body::None => ("", vec![]),
        Body::Form(list) => {
            let e = crate::omnibox::encode;
            ("application/x-www-form-urlencoded", list.iter().map(|(k, v)| format!("{}={}", e(k), e(v))).collect::<Vec<_>>().join("&").into_bytes())
        }
        Body::Json(v) => ("application/json", v.to_string().into_bytes()),
    };
    if !kind.is_empty() {
        r = r.header("Content-Type", kind);
    }
    let r = r.body(bytes).map_err(|_| "That isn't a server address.".to_string())?;
    let mut answer = agent().run(r).map_err(|e| match e {
        ureq::Error::Timeout(_) => "Your server doesn't answer. Is it running, and can this computer reach it?".to_string(),
        ureq::Error::HostNotFound => not_found(url),
        ureq::Error::Io(e) if is_not_found(&e) => not_found(url),
        e => {
            let text = e.to_string();
            let low = text.to_lowercase();
            // Windows, OpenSSL and the Mac each say it their own way.
            if ["certificate", "cert_", "chain", "trust", "0x800b"].iter().any(|w| low.contains(w)) {
                "This computer doesn't trust the server's certificate, so nothing was sent. Give the server a real one (Let's Encrypt is free), or add your own to the computer's trusted certificates.".into()
            } else {
                format!("Seek can't reach your server. Is it running? ({text})")
            }
        }
    })?;
    let status = answer.status().as_u16();
    if (300..400).contains(&status) {
        let to = answer.headers().get("location").and_then(|l| l.to_str().ok()).unwrap_or("another address");
        return Err(format!("That address sends you on to {}. Use that one if it is your server.", to.chars().take(120).collect::<String>()));
    }
    let text = answer.body_mut().with_config().limit(MOST).read_to_string().map_err(|e| format!("Your server's answer broke off: {e}"))?;
    Ok((status, serde_json::from_str(&text).map(camel).unwrap_or(Value::Null)))
}

/// Was it the name that has no address? ureq hands on what the system said, in
/// the system's language: Windows has numbers for it (11001 to 11004), for the
/// others Rust puts the same words in front.
fn is_not_found(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(11001..=11004)) || e.to_string().starts_with("failed to lookup address")
}

fn not_found(url: &str) -> String {
    let host = tauri::Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
    // Tailscale's names only exist while it is connected.
    if host.ends_with(".ts.net") {
        return format!("This computer can't find your server ({host}). Is Tailscale on and connected here?");
    }
    format!("This computer can't find your server ({host}). Is the address right, and if it only works at home or over a VPN, are you connected?")
}

fn camel(v: Value) -> Value {
    match v {
        Value::Array(a) => a.into_iter().map(camel).collect(),
        Value::Object(o) => o
            .into_iter()
            .map(|(k, v)| {
                let mut c = k.chars();
                (c.next().map_or(String::new(), |f| f.to_ascii_lowercase().to_string() + c.as_str()), camel(v))
            })
            .collect(),
        v => v,
    }
}

/// What the server says went wrong.
fn problem(status: u16, v: &Value) -> String {
    let said = [&v["errorModel"]["message"], &v["message"], &v["error_description"]].into_iter().find_map(|x| x.as_str().filter(|s| !s.is_empty()));
    match said {
        Some(s) => s.chars().take(300).collect(),
        None if status == 429 => "Too many tries. Wait a minute and try again.".into(),
        None if v.is_null() => format!("That address answered, but not like a Vaultwarden server (error {status})."),
        None => format!("Your server said no (error {status})."),
    }
}

#[cfg(windows)]
const DEVICE: &str = "6";
#[cfg(target_os = "macos")]
const DEVICE: &str = "7";
#[cfg(target_os = "linux")]
const DEVICE: &str = "8";

/// The address as you typed or pasted it, checked.
fn address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let full = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let bad = || "Enter your server's address, like https://vault.example.com.".to_string();
    let url = tauri::Url::parse(&full).map_err(|_| bad())?;
    let host = url.host_str().filter(|h| !h.is_empty()).ok_or_else(bad)?;
    if ["bitwarden.com", "bitwarden.eu"].contains(&crate::passwords::site_of(host).as_str()) {
        return Err("Seek connects to your own Vaultwarden server. For an account at bitwarden.com, use the Bitwarden extension.".into());
    }
    match url.scheme() {
        "https" => {}
        "http" if at_home(host) => {}
        "http" => return Err("Seek only connects over https to a server on the internet: without it, others could read along.".into()),
        _ => return Err(bad()),
    }
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    Ok(format!("{}://{host}{port}{}", url.scheme(), url.path().trim_end_matches('/')))
}

/// This computer or one in your own network.
fn at_home(host: &str) -> bool {
    use std::net::IpAddr;
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        // 100.64.0.0/10: Tailscale and the like.
        Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
        // .ts.net: Tailscale's names, which encrypts by itself.
        Err(_) => !host.contains('.') || [".ts.net", ".local", ".localhost", ".internal", ".lan", ".home.arpa"].iter().any(|end| host.ends_with(end)),
    }
}

/// The second step: which kind, and the code. Kind 5 is "remembered".
#[derive(Debug, Clone, Deserialize)]
pub struct Code {
    pub kind: u64,
    pub code: String,
}

struct Session {
    access: String,
    expires: Instant,
    refresh: String,
}

fn session(v: &Value, old_refresh: &str) -> Option<Session> {
    let life = v["expires_in"].as_u64().unwrap_or(3600).clamp(60, 7 * 24 * 3600);
    Some(Session {
        access: v["access_token"].as_str()?.to_string(),
        expires: Instant::now() + Duration::from_secs(life - 30),
        refresh: v["refresh_token"].as_str().unwrap_or(old_refresh).to_string(),
    })
}

/// Connects, or unlocks again. Ok({"code": [kinds]}): it needs a second step.
pub fn connect(server: &str, email: &str, password: &str, code: Option<Code>, keep: bool) -> Result<Value, String> {
    let server = address(server)?;
    let email = email.trim().to_lowercase();
    if email.is_empty() || password.is_empty() {
        return Err("Enter your email and master password.".into());
    }
    if !crate::vault::ready() {
        return Err(crate::vault::NOT_READY.into());
    }
    let _one = talking();
    let (turn, old) = {
        let s = state();
        (s.turn, s.account.clone().filter(|a| a.server == server && a.email == email))
    };
    let mut a = Account { keep, ..old.unwrap_or_else(|| Account { save: true, device: device(), ..Default::default() }) };
    (a.server, a.email) = (server, email);
    let s = match sign_in(&mut a, password, code) {
        Ok(s) => s,
        Err(Fail::Code(kinds)) => return Ok(json!({ "code": kinds })),
        Err(e) => return Err(e.text()),
    };
    a.refresh = s.refresh;
    a.logins = read_vault(&a, &s.access).map_err(Fail::text)?;
    a.synced = crate::history::now();
    {
        let mut st = state();
        if st.turn != turn {
            return Err("Stopped.".into());
        }
        store(&a)?;
        *st = State { account: Some(a), turn: turn + 1, access: s.access, expires: Some(s.expires), tried: Some(Instant::now()), problem: String::new() };
    }
    changed();
    Ok(status())
}

fn sign_in(a: &mut Account, password: &str, code: Option<Code>) -> Result<Session, Fail> {
    let identity = format!("{}/identity", a.server);
    let (status, v) = send("POST", &format!("{identity}/accounts/prelogin"), "", Body::Json(json!({ "email": a.email })))?;
    if status != 200 {
        return Err(problem(status, &v).into());
    }
    let (key, hash) = lock::Kdf::of(&v)?.unlock(password, &a.email)?;
    // The email kind without a code: "send me one".
    let wants_email = code.as_ref().is_some_and(|c| c.kind == 1 && c.code.trim().is_empty());
    let code = code.filter(|_| !wants_email).or_else(|| (!a.remember.is_empty()).then(|| Code { kind: 5, code: a.remember.clone() }));
    let mut form = vec![
        ("grant_type", "password"),
        ("username", &a.email),
        ("password", &hash),
        ("scope", "api offline_access"),
        ("client_id", "desktop"),
        ("deviceType", DEVICE),
        ("deviceIdentifier", &a.device),
        ("deviceName", "Seek"),
    ];
    let kind = code.as_ref().map(|c| c.kind.to_string()).unwrap_or_default();
    if let Some(c) = &code {
        form.extend([("twoFactorToken", c.code.trim()), ("twoFactorProvider", &kind), ("twoFactorRemember", "1")]);
    }
    let (status, v) = send("POST", &format!("{identity}/connect/token"), "", Body::Form(&form))?;
    if status != 200 {
        let kinds: Vec<u64> = v["twoFactorProviders2"].as_object().map(|o| o.keys().filter_map(|k| k.parse().ok()).collect()).unwrap_or_default();
        if kinds.is_empty() {
            return Err(problem(status, &v).into());
        }
        a.remember.clear();
        let several = kinds.len() > 1;
        // An app's code, one by email, a YubiKey's: those are typed.
        let mut typed: Vec<u64> = kinds.into_iter().filter(|k| [0, 1, 3].contains(k)).collect();
        typed.sort();
        if typed.is_empty() {
            return Err("Your account's second step is a passkey or Duo, which Seek can't do here. Add an authenticator app to your account as well, then try again.".into());
        }
        // The server sends the email by itself only if that's the one kind there is.
        if wants_email || (typed == [1] && several && code.is_none()) {
            email_code(a, &hash);
        }
        return Err(Fail::Code(typed));
    }
    let s = session(&v, "").ok_or("Your server gave an odd answer.")?;
    a.key = Some(v["key"].as_str().and_then(|k| lock::open_key(&key, k)).ok_or("Your vault's key can't be opened: it is locked in a way Seek doesn't know. Signing in once at your server's own page usually updates it.")?);
    if let Some(t) = v["twoFactorToken"].as_str() {
        a.remember = t.into();
    }
    Ok(s)
}

/// Asks for the code by email. If that fails you just don't get one, and the
/// server says why when you try.
fn email_code(a: &Account, hash: &str) {
    let body = json!({ "email": a.email, "masterPasswordHash": hash, "deviceIdentifier": a.device });
    let _ = send("POST", &format!("{}/api/two-factor/send-email-login", a.server), "", Body::Json(body));
}

/// A name of its own for this Seek (a random UUID).
fn device() -> String {
    use aes_gcm::aead::rand_core::RngCore;
    let mut b = [0u8; 16];
    aes_gcm::aead::OsRng.fill_bytes(&mut b);
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// A sign-in that works, renewed if it ran out. Only while `talking`.
fn access(turn: u64) -> Result<(Account, String), Fail> {
    let (a, access, good) = {
        let s = state();
        let a = s.account.clone().filter(|a| s.turn == turn && a.key.is_some()).ok_or(LOCKED)?;
        (a, s.access.clone(), s.expires.is_some_and(|e| e > Instant::now()))
    };
    if good {
        return Ok((a, access));
    }
    renew(turn, a)
}

fn renew(turn: u64, mut a: Account) -> Result<(Account, String), Fail> {
    let form = [("grant_type", "refresh_token"), ("client_id", "desktop"), ("refresh_token", a.refresh.as_str())];
    let (status, v) = send("POST", &format!("{}/identity/connect/token", a.server), "", Body::Form(&form))?;
    match status {
        200 => {}
        // Only the server's own no counts, not a page some proxy put before it.
        400 | 401 if v.is_object() => return Err(Fail::SignedOut),
        _ => return Err(problem(status, &v).into()),
    }
    let s = session(&v, &a.refresh).ok_or("Your server gave an odd answer.")?;
    let mut st = state();
    if st.turn != turn {
        return Err("Stopped.".into());
    }
    let new = a.refresh != s.refresh;
    a.refresh = s.refresh;
    (st.access, st.expires) = (s.access.clone(), Some(s.expires));
    if let Some(mine) = st.account.as_mut() {
        mine.refresh = a.refresh.clone();
        if new {
            store(mine)?;
        }
    }
    Ok((a, s.access))
}

/// A request to the vault itself; signs in again once if the server asks.
fn call(turn: u64, method: &str, path: &str, body: Option<Value>) -> Result<Value, Fail> {
    let (a, mut token) = access(turn)?;
    let url = format!("{}/api{path}", a.server);
    let once = |token: &str| send(method, &url, token, body.clone().map_or(Body::None, Body::Json));
    let (mut status, mut v) = once(&token)?;
    if status == 401 {
        token = renew(turn, a.clone())?.1;
        (status, v) = once(&token)?;
    }
    if !(200..300).contains(&status) {
        return Err(problem(status, &v).into());
    }
    Ok(v)
}

/// What to say. Signed out by the server: the copy here goes too. `tell`:
/// Settings shows it until the next time it works.
fn failed(turn: u64, e: Fail, tell: bool) -> String {
    let out = matches!(e, Fail::SignedOut);
    let text = e.text();
    let mut s = state();
    if s.turn == turn {
        if tell {
            s.problem = text.clone();
        }
        if out {
            let account = s.account.take().map(|a| Account { refresh: String::new(), key: None, logins: vec![], synced: 0, ..a });
            if let Some(a) = &account {
                if store(a).is_err() {
                    let _ = std::fs::remove_file(crate::store::path(FILE));
                }
            }
            *s = State { account, turn: turn + 1, problem: text.clone(), ..Default::default() };
        }
    }
    text
}

// ---- reading the vault

/// Every key a vault's entries can be locked with.
struct Keys {
    own: Key,
    shared: Vec<(String, Key)>,
}

impl Keys {
    fn of(own: &Key, profile: &Value) -> Keys {
        let orgs = profile["organizations"].as_array().filter(|o| !o.is_empty());
        let private = orgs.and_then(|_| lock::open(own, profile["privateKey"].as_str()?)).and_then(|der| lock::private_key(&der));
        let shared = private
            .iter()
            .flat_map(|p| orgs.into_iter().flatten().filter_map(move |o| Some((o["id"].as_str()?.to_string(), lock::open_shared(p, o["key"].as_str()?)?))))
            .collect();
        Keys { own: own.clone(), shared }
    }

    /// The one for this entry: it may have its own, locked with yours or the organisation's.
    fn entry(&self, c: &Value) -> Option<Key> {
        let base = match c["organizationId"].as_str() {
            Some(org) => &self.shared.iter().find(|(id, _)| id == org)?.1,
            None => &self.own,
        };
        match c["key"].as_str() {
            Some(k) => lock::open_key(base, k),
            None => Some(base.clone()),
        }
    }
}

fn read_vault(a: &Account, token: &str) -> Result<Vec<Login>, Fail> {
    let (status, v) = send("GET", &format!("{}/api/sync?excludeDomains=true", a.server), token, Body::None)?;
    if status == 401 {
        return Err(Fail::SignedOut);
    }
    if status != 200 || !v["ciphers"].is_array() {
        return Err(problem(status, &v).into());
    }
    let keys = Keys::of(a.key.as_ref().ok_or(LOCKED)?, &v["profile"]);
    Ok(v["ciphers"].as_array().into_iter().flatten().flat_map(|c| logins_of(&keys, c)).collect())
}

/// The websites of one vault entry; none if it isn't a login, is in the bin or
/// can't be opened.
fn logins_of(keys: &Keys, c: &Value) -> Vec<Login> {
    if c["type"] != 1 || !c["deletedDate"].is_null() || !c["archivedDate"].is_null() {
        return vec![];
    }
    let Some(key) = keys.entry(c) else { return vec![] };
    let text = |v: &Value| v.as_str().and_then(|t| lock::open(&key, t)).and_then(|b| String::from_utf8(b).ok());
    let l = &c["login"];
    let (Some(id), Some(pass)) = (c["id"].as_str(), text(&l["password"]).filter(|p| !p.is_empty())) else { return vec![] };
    let user = text(&l["username"]).unwrap_or_default();
    let mut out: Vec<Login> = vec![];
    for u in l["uris"].as_array().into_iter().flatten() {
        let Some(uri) = text(&u["uri"]) else { continue };
        // Phone apps ("androidapp://") have no page here. 4: a pattern, 5: never.
        let web = !uri.contains("://") || uri.starts_with("https://") || uri.starts_with("http://");
        let how = u["match"].as_u64().unwrap_or(0);
        let host = crate::sites::host_of(uri.trim());
        if !web || host.is_empty() || how > 3 {
            continue;
        }
        let one = Login {
            id: id.into(),
            host,
            user: user.clone(),
            pass: pass.clone(),
            only: how != 0,
            pick: how > 1,
            ask: c["reprompt"].as_u64().unwrap_or(0) != 0,
            hidden: c["viewPassword"] == false,
        };
        match out.iter_mut().find(|x| x.host == one.host) {
            // The same host twice: the freer rule counts.
            Some(x) => (x.only, x.pick) = (x.only && one.only, x.pick && one.pick),
            None => out.push(one),
        }
    }
    out
}

/// Reads the vault again now.
pub fn sync() -> Result<(), String> {
    let _one = talking();
    let turn = {
        let mut s = state();
        s.tried = Some(Instant::now());
        s.turn
    };
    let done = (|| {
        let (mut a, mut token) = access(turn)?;
        let list = match read_vault(&a, &token) {
            Err(Fail::SignedOut) => {
                (a, token) = renew(turn, a)?;
                read_vault(&a, &token)
            }
            r => r,
        }?;
        let mut s = state();
        if s.turn != turn {
            return Ok(());
        }
        s.problem.clear();
        if let Some(mine) = s.account.as_mut() {
            mine.logins = list;
            mine.synced = crate::history::now();
            store(mine)?;
        }
        Ok(())
    })();
    let out = done.map_err(|e| failed(turn, e, true));
    changed();
    out
}

/// A sign-in page is open: reads the vault again in the background if the copy
/// is old. This page gets what is there now.
fn freshen() {
    {
        let mut s = state();
        let now = crate::history::now();
        let old = s.account.as_ref().is_some_and(|a| a.key.is_some() && now.abs_diff(a.synced) > FRESH);
        if !old || s.tried.is_some_and(|t| t.elapsed().as_secs() < 60) {
            return;
        }
        s.tried = Some(Instant::now());
    }
    std::thread::spawn(|| drop(sync()));
}

// ---- for passwords.rs

/// The vault's logins for a page's host, best match first.
pub fn for_host(host: &str) -> Vec<(Login, Match)> {
    let s = state();
    let mut out: Vec<_> = s.account.iter().flat_map(|a| &a.logins).filter_map(|l| l.on(host).map(|m| (l.clone(), m))).collect();
    out.sort_by_key(|(_, m)| *m);
    out
}

/// Those a page itself may be given.
pub fn for_page(host: &str) -> Vec<Login> {
    freshen();
    for_host(host).into_iter().filter(|(l, m)| *m == Match::Exact && !l.pick && !l.ask).map(|(l, _)| l).collect()
}

pub fn all() -> Vec<Login> {
    state().account.as_ref().map(|a| a.logins.clone()).unwrap_or_default()
}

/// One you picked in Seek's own menu, if it belongs on this page.
pub fn selected(page: &str, id: &str, host: &str) -> Option<Login> {
    let page = page.trim_start_matches("www.").to_ascii_lowercase();
    find(id, host).filter(|l| l.on(&page).is_some())
}

fn find(id: &str, host: &str) -> Option<Login> {
    state().account.as_ref()?.logins.iter().find(|l| l.id == id && l.host == host).cloned()
}

pub fn reveal(id: &str, host: &str) -> Result<Option<String>, String> {
    match find(id, host) {
        Some(l) if l.hidden => Err("Whoever shared this login with you hid its password. Seek can still fill it in.".into()),
        l => Ok(l.map(|l| l.pass)),
    }
}

/// Does the vault want your yes each time ("master password re-prompt")?
pub fn asks(id: &str, host: &str) -> bool {
    find(id, host).is_some_and(|l| l.ask)
}

/// Do new logins go into the vault?
pub fn saves() -> bool {
    state().account.as_ref().is_some_and(|a| a.save && a.key.is_some())
}

/// Saves a login into the vault: a new password for the one that has this host
/// and name, or a new entry.
pub fn save(host: &str, user: &str, pass: &str) -> Result<(), String> {
    let _one = talking();
    let (turn, old) = {
        let s = state();
        (s.turn, s.account.iter().flat_map(|a| &a.logins).find(|l| l.host == host && l.user == user).cloned())
    };
    let done = match old {
        Some(l) => change(turn, &l.id, pass),
        None => add(turn, host, user, pass),
    };
    done.map_err(|e| failed(turn, e, false))?;
    changed();
    Ok(())
}

fn own_key(turn: u64) -> Result<Key, Fail> {
    let s = state();
    s.account.as_ref().filter(|_| s.turn == turn).and_then(|a| a.key.clone()).ok_or_else(|| LOCKED.into())
}

fn sealed(key: &Key, text: &str) -> Result<String, Fail> {
    lock::seal(key, text.as_bytes()).ok_or_else(|| "It couldn't be encrypted, so nothing was saved.".into())
}

fn add(turn: u64, host: &str, user: &str, pass: &str) -> Result<(), Fail> {
    let key = own_key(turn)?;
    let body = json!({
        "type": 1, "name": sealed(&key, host)?, "notes": null, "fields": null, "favorite": false, "reprompt": 0,
        "folderId": null, "organizationId": null,
        "login": {
            "username": sealed(&key, user)?, "password": sealed(&key, pass)?, "totp": null,
            "uris": [{ "uri": sealed(&key, &format!("https://{host}"))?, "match": null }],
        },
    });
    let made = call(turn, "POST", "/ciphers", Some(body))?;
    keep_logins(turn, |list| list.extend(logins_of(&Keys { own: key.clone(), shared: vec![] }, &made)))
}

/// A new password for an entry. The server replaces the whole entry with what
/// it gets, so it is read first and everything else in it goes back untouched.
fn change(turn: u64, id: &str, pass: &str) -> Result<(), Fail> {
    let vault = call(turn, "GET", "/sync?excludeDomains=true", None)?;
    let keys = Keys::of(&own_key(turn)?, &vault["profile"]);
    let mut c = vault["ciphers"].as_array().and_then(|l| l.iter().find(|c| c["id"] == id)).cloned().ok_or("That login isn't in your vault any more. Press Update now in Settings › Passwords.")?;
    let key = keys.entry(&c).ok_or("That login can't be opened, so it wasn't changed.")?;
    let now = iso(crate::history::now());
    let mut history = c["passwordHistory"].as_array().cloned().unwrap_or_default();
    if c["login"]["password"].is_string() {
        history.insert(0, json!({ "password": c["login"]["password"], "lastUsedDate": now }));
        history.truncate(5);
    }
    c["login"]["password"] = json!(sealed(&key, pass)?);
    c["login"]["passwordRevisionDate"] = json!(now);
    let mut body = json!({ "passwordHistory": history, "lastKnownRevisionDate": c["revisionDate"] });
    for k in ["type", "name", "notes", "fields", "favorite", "reprompt", "folderId", "organizationId", "key", "login"] {
        body[k] = c[k].take();
    }
    let made = call(turn, "PUT", &format!("/ciphers/{id}"), Some(body))?;
    let new = logins_of(&keys, &made);
    keep_logins(turn, |list| {
        list.retain(|l| l.id != id);
        list.extend(new);
    })
}

/// Changes the copy here after the server took a change.
fn keep_logins(turn: u64, f: impl FnOnce(&mut Vec<Login>)) -> Result<(), Fail> {
    let mut s = state();
    if s.turn != turn {
        return Ok(());
    }
    if let Some(a) = s.account.as_mut() {
        f(&mut a.logins);
        // It is in the vault: a copy that couldn't be written comes with the next reading.
        let _ = store(a);
    }
    Ok(())
}

/// Seconds since 1970 as "2026-12-28T16:05:00.000Z".
fn iso(at: u64) -> String {
    let (days, t) = ((at / 86400) as i64, at % 86400);
    // Howard Hinnant's civil_from_days, for dates after 1970.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", t / 3600, t / 60 % 60, t % 60)
}

// ---- for Settings

pub fn status() -> Value {
    let s = state();
    match &s.account {
        None => json!({ "connected": false }),
        Some(a) => {
            let mut ids: Vec<&str> = a.logins.iter().map(|l| l.id.as_str()).collect();
            ids.sort();
            ids.dedup();
            json!({ "connected": true, "locked": a.key.is_none(), "server": a.server, "email": a.email, "count": ids.len(), "synced": a.synced, "keep": a.keep, "save": a.save, "problem": s.problem })
        }
    }
}

pub fn set(keep: Option<bool>, save: Option<bool>) -> Result<Value, String> {
    {
        let mut s = state();
        let a = s.account.as_mut().ok_or("Not connected.")?;
        let new = Account { keep: keep.unwrap_or(a.keep), save: save.unwrap_or(a.save), ..a.clone() };
        store(&new)?;
        *a = new;
    }
    changed();
    Ok(status())
}

/// Forgets the server and everything from it. The vault itself stays as it is.
pub fn disconnect() -> Result<(), String> {
    {
        let mut s = state();
        match std::fs::remove_file(crate::store::path(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("It couldn't be removed: {e}")),
            _ => {}
        }
        *s = State { turn: s.turn + 1, ..Default::default() };
    }
    changed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        assert_eq!(address(" vault.example.com ").unwrap(), "https://vault.example.com");
        assert_eq!(address("https://me.example.com:8443/vault/#/login").unwrap(), "https://me.example.com:8443/vault");
        assert_eq!(address("http://192.168.1.20:8080/").unwrap(), "http://192.168.1.20:8080");
        assert_eq!(address("http://nas.local").unwrap(), "http://nas.local");
        for no in ["", "http://vault.example.com", "ftp://nas.local", "https://vault.bitwarden.com", "bitwarden.eu", "http://100.200.1.1"] {
            assert!(address(no).is_err(), "{no}");
        }
    }

    #[test]
    fn a_name_without_an_address() {
        // A real lookup: ".invalid" never has one. (Not through `send`: a proxy would answer.)
        let e = std::net::ToSocketAddrs::to_socket_addrs(&("vault.seek.invalid", 443)).map(|_| ()).unwrap_err();
        assert!(is_not_found(&e), "{e}");
        assert!(not_found("https://vault.seek.invalid/api").starts_with("This computer can't find your server (vault.seek.invalid)."));
        // Windows says it in its own language, with these numbers.
        assert!((11001..=11004).all(|n| is_not_found(&std::io::Error::from_raw_os_error(n))));
        assert!(!is_not_found(&std::io::Error::from(std::io::ErrorKind::ConnectionRefused)));
        assert!(not_found("https://nas.tail1234.ts.net:8443/api").contains("Tailscale"));
    }

    #[test]
    fn locks_and_opens() {
        let key = Key((0..64).collect());
        let text = lock::seal(&key, "s3cret pä|ss".as_bytes()).unwrap();
        assert_eq!(lock::open(&key, &text).unwrap(), "s3cret pä|ss".as_bytes());
        // Changed on the way, another key, a kind without a check: nothing.
        let mut parts: Vec<String> = text[2..].split('|').map(String::from).collect();
        parts[0] = crate::music::base64(&[7; 16], false);
        assert!(lock::open(&key, &format!("2.{}", parts.join("|"))).is_none());
        assert!(lock::open(&Key((1..65).collect()), &text).is_none());
        assert!(lock::open(&key, &format!("0.{}", &text[2..])).is_none());
        for bad in ["", "2.", "2.||", "2.a|b|c", "4.abc"] {
            assert!(lock::open(&key, bad).is_none());
        }
    }

    #[test]
    fn weak_ways_are_refused() {
        let ok = |v| lock::Kdf::of(&v).is_ok();
        assert!(ok(json!({ "kdf": 0, "kdfIterations": 600000 })));
        assert!(ok(json!({ "kdf": 1, "kdfIterations": 3, "kdfMemory": 64, "kdfParallelism": 4 })));
        assert!(!ok(json!({ "kdf": 0, "kdfIterations": 1 })));
        assert!(!ok(json!({ "kdf": 1, "kdfIterations": 3, "kdfMemory": 1, "kdfParallelism": 4 })));
        assert!(!ok(json!({ "kdf": 1, "kdfIterations": 3, "kdfMemory": 4_000_000, "kdfParallelism": 4 })));
        assert!(!ok(Value::Null));
    }

    #[test]
    fn dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_798_473_905), "2026-12-28T16:05:05.000Z");
        assert_eq!(iso(1_709_164_800), "2024-02-29T00:00:00.000Z");
    }

    #[test]
    fn older_servers_write_names_with_a_capital() {
        assert_eq!(camel(json!({ "Profile": { "Key": 1 }, "Ciphers": [{ "Id": "x" }] })), json!({ "profile": { "key": 1 }, "ciphers": [{ "id": "x" }] }));
    }

    #[test]
    fn the_vaults_own_rules() {
        let key = Key((0..64).collect());
        let s = |t: &str| json!(lock::seal(&key, t.as_bytes()).unwrap());
        let keys = Keys { own: key.clone(), shared: vec![] };
        let entry = |uris: Value| json!({ "id": "1", "type": 1, "login": { "username": s("me"), "password": s("pw"), "uris": uris } });
        let of = |v: Value| logins_of(&keys, &v);
        let l = of(entry(json!([{ "uri": s("https://www.example.com/login"), "match": null }, { "uri": s("androidapp://x.y"), "match": null }, { "uri": s("https://never.example"), "match": 5 }])));
        assert_eq!(l.iter().map(|l| l.host.as_str()).collect::<Vec<_>>(), ["example.com"]);
        assert_eq!(l[0].on("login.example.com"), Some(Match::Close));
        assert_eq!(l[0].on("example.org"), None);
        // "Host": nowhere else. "Exact": picked by hand.
        assert_eq!(of(entry(json!([{ "uri": s("https://a.example"), "match": 1 }])))[0].on("b.a.example"), None);
        assert!(of(entry(json!([{ "uri": s("https://a.example/x"), "match": 3 }])))[0].pick);
        // In the bin.
        let mut gone = entry(json!([{ "uri": s("https://a.example"), "match": null }]));
        gone["deletedDate"] = json!("2026-01-01T00:00:00Z");
        assert!(of(gone).is_empty());
        // Someone else's: no key, so nothing.
        let mut theirs = entry(json!([{ "uri": s("https://a.example"), "match": null }]));
        theirs["organizationId"] = json!("org");
        assert!(of(theirs).is_empty());
    }

    /// Against a real Vaultwarden with made-up accounts (docs/handoff/vaultwarden.md):
    /// SEEK_TEST_VAULT=https://localhost:8222 cargo test vaultwarden -- --ignored
    #[test]
    #[ignore]
    fn a_real_vaultwarden() {
        let server = std::env::var("SEEK_TEST_VAULT").unwrap();
        crate::store::init(std::env::temp_dir().join(format!("seek-vault-{}", std::process::id())));
        // Wrong password; then Argon2 and PBKDF2 accounts.
        let e = connect(&server, "me@test.example", "wrong", None, true).unwrap_err();
        assert!(e.contains("incorrect"), "{e}");
        assert_eq!(status()["connected"], false);
        let argon = |code: Option<&str>| connect(&server, "argon@test.example", "Pässwörd staple", code.map(|c| Code { kind: 0, code: c.into() }), true);
        // With an authenticator app on that account: its code right now.
        if let Ok(code) = std::env::var("SEEK_TEST_CODE") {
            assert_eq!(argon(None).unwrap(), json!({ "code": [0] }));
            assert!(argon(Some("000000")).unwrap_err().to_lowercase().contains("totp"));
            argon(Some(&code)).unwrap();
            // Connected again: remembered, no code.
        }
        assert_eq!(argon(None).unwrap()["connected"], true);
        assert!(for_page("localhost").iter().any(|l| l.user == "ärgon"));
        disconnect().unwrap();
        assert!(all().is_empty() && !crate::store::path(FILE).exists());

        let v = connect(&server, " Me@test.example ", "correct horse battery", None, true).unwrap();
        eprintln!("{v}");
        assert!(for_page("localhost").iter().any(|l| l.user == "numa@test"));
        assert!(for_page("google.com").iter().any(|l| l.pass == "g-pass"));
        assert!(for_page("exact.example").is_empty() && !for_host("exact.example").is_empty());
        assert!(for_page("bank.example").is_empty() && for_host("bank.example")[0].0.ask);
        assert!(for_host("bin.example").is_empty() && for_host("never.example").is_empty());
        assert!(for_page("family.example").iter().any(|l| l.pass.starts_with("shared-")), "an organisation's");

        // Saving: a new one, a change to it, a change to a full entry and to a shared one.
        for (host, user, pass) in [("new.example", "n", "first"), ("new.example", "n", "second ü"), ("localhost", "numa@test", "changed"), ("family.example", "all", "shared-new")] {
            save(host, user, pass).unwrap();
            assert_eq!(for_page(host).iter().filter(|l| l.user == user).map(|l| l.pass.as_str()).collect::<Vec<_>>(), [pass]);
        }
        // Through the "Save password?" card's own way.
        assert_eq!(crate::passwords::offer(9, "new.example", "n", "second ü"), None);
        assert_eq!(crate::passwords::offer(9, "new.example", "n", "third"), Some(true));
        assert_eq!(crate::passwords::answer(9, "save"), Ok(true));
        sync().unwrap();
        assert_eq!(for_page("new.example")[0].pass, "third");

        // The sign-in ran out: renewed. Not valid any more: everything from the vault goes.
        state().expires = None;
        sync().unwrap();
        (state().access, state().account.as_mut().unwrap().save) = ("nonsense".into(), false);
        sync().unwrap();
        assert!(!crate::vault::unprotect(&std::fs::read(crate::store::path(FILE)).unwrap()).unwrap().is_empty());
        {
            let mut s = state();
            s.expires = None;
            s.account.as_mut().unwrap().refresh = "nonsense".into();
        }
        let e = sync().unwrap_err();
        assert!(e.contains("signed Seek out"), "{e}");
        assert!(all().is_empty() && status()["locked"] == true);

        // Not staying unlocked: the file holds no key and no logins.
        connect(&server, "me@test.example", "correct horse battery", None, false).unwrap();
        let on_disk: Account = serde_json::from_slice(&crate::vault::unprotect(&std::fs::read(crate::store::path(FILE)).unwrap()).unwrap()).unwrap();
        assert!(on_disk.key.is_none() && on_disk.logins.is_empty() && on_disk.refresh.is_empty() && !all().is_empty());
        disconnect().unwrap();
    }
}

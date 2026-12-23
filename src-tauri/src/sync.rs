// Sync between your PCs through a folder you pick (OneDrive, Dropbox, a USB
// stick...). Seek keeps one file there, seek-sync.json, and merges it with
// what's on this PC about once a minute and when you press Sync now:
//   bookmarks, reading list, new-tab shortcuts, your look and browsing
//   settings, and (if you want) history.
// Passwords and cards only go there if you set a sync passphrase: they are
// encrypted with a key made from it (PBKDF2-SHA256, 210 000 rounds, then
// AES-256-GCM). Windows' own protection (DPAPI) only works on this PC, so
// it can't carry them. The passphrase itself is kept on each PC with DPAPI.
//
// Deletions travel too: Seek remembers what both sides had at the last sync,
// so a bookmark removed here is removed there, not brought back.

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

const FILE: &str = "seek-sync.json";
const STATE: &str = "sync-state.json";
const KEY_FILE: &str = "sync-key.bin";
const ROUNDS: u32 = 210_000;

/// Settings that follow you (looks and browsing), not this PC's own ones.
const SETTINGS: &[&str] = &[
    "theme", "accent", "glass", "glassStyle", "liquidGlass", "liquidStyle", "liquidBend", "density", "corners", "font", "newTabLook", "showCloseButtons",
    "showControls", "layout", "columnWidth", "columnRight", "searchEngine", "customSearch", "httpsFirst", "adblock",
    "darkPages", "sleepPace", "newTabPosition", "showShortcuts", "doubleClickTabs", "tabPreviews", "batterySaver",
    "pageZoom", "showClaudeButton", "claudeBeside", "aiOpen", "aiToggle", "aiOnTop", "aiResume", "aiDockWidth",
    "darkFrom", "lightFrom", "accentMode", "bgLight", "bgDark", "fgLight", "fgDark", "iconColor", "gradient", "gradientFrom",
    "gradientTo", "gradientAngle", "tint", "seeThrough", "blur", "cornerRadius", "fontName", "fontSize", "glow", "framePattern", "ntFrom", "ntTo", "pageInset",
    "minimalist", "barAutohide", "barHeight", "centerAddress", "islandTop", "toolbarTop", "toolbarBottom", "hiddenParts", "arrange",
    "tabWidth", "tabHeight", "tabShape", "tabAnimations", "previewDelay", "previewPicture", "closeButton", "pinStyle",
    "activeStyle", "iconTabs", "newTabButton", "groupStyle",
];

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Shared {
    version: u32,
    device: String,
    updated: u64,
    bookmarks: Vec<crate::bookmarks::Bookmark>,
    readlist: Vec<crate::readlist::Item>,
    shortcuts: Option<Vec<crate::shortcuts::Shortcut>>,
    shortcuts_updated: u64,
    settings: Value,
    settings_updated: u64,
    history: Vec<crate::history::Visit>,
    /// Passwords and cards, encrypted (hex): salt, nonce, data.
    secrets: Option<Secret>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Secret {
    salt: String,
    nonce: String,
    data: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Secrets {
    logins: Vec<crate::passwords::Login>,
    cards: Vec<crate::cards::Card>,
}

/// What both sides had after the last sync, to tell deletions from additions.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    bookmarks: Vec<String>,
    readlist: Vec<String>,
    settings_hash: String,
    settings_updated: u64,
    shortcuts_hash: String,
    shortcuts_updated: u64,
    last: u64,
    last_error: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub folder: String,
    pub last: u64,
    pub error: String,
    pub has_passphrase: bool,
    pub history: bool,
}

static BUSY: Mutex<()> = Mutex::new(());

fn folder() -> Option<PathBuf> {
    let f = crate::settings::get().sync_folder;
    (!f.trim().is_empty()).then(|| PathBuf::from(f.trim()))
}

pub fn status() -> Status {
    let st: State = crate::store::load(STATE);
    let s = crate::settings::get();
    Status { folder: s.sync_folder, last: st.last, error: st.last_error, has_passphrase: passphrase().is_some(), history: s.sync_history }
}

/// OneDrive's folder on this PC, if there is one (a good place to sync to).
pub fn onedrive() -> Option<String> {
    ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .filter(|p| std::path::Path::new(p).is_dir())
        .map(|p| std::path::Path::new(&p).join("Seek").to_string_lossy().into_owned())
}

// ---------------------------------------------------------------- passphrase

fn passphrase() -> Option<String> {
    std::fs::read(crate::store::path(KEY_FILE))
        .ok()
        .and_then(|b| crate::vault::unprotect(&b))
        .and_then(|b| String::from_utf8(b).ok())
        .filter(|p| !p.is_empty())
}

/// Sets (or with "" removes) the passphrase that encrypts passwords and cards.
pub fn set_passphrase(p: &str) -> Result<(), String> {
    let path = crate::store::path(KEY_FILE);
    if p.is_empty() {
        let _ = std::fs::remove_file(path);
        return Ok(());
    }
    if p.chars().count() < 8 {
        return Err("Use at least 8 characters.".into());
    }
    let sealed = crate::vault::protect(p.as_bytes()).ok_or("Your system's password store couldn't protect it.")?;
    crate::store::write(&path, &sealed);
    Ok(())
}

fn key(pass: &str, salt: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(pass.as_bytes(), salt, ROUNDS, &mut k);
    k
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

fn seal(pass: &str, plain: &[u8]) -> Option<Secret> {
    let salt: [u8; 16] = rand_bytes();
    let k = key(pass, &salt);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&k));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let data = cipher.encrypt(&nonce, plain).ok()?;
    Some(Secret { salt: hex(&salt), nonce: hex(&nonce), data: hex(&data) })
}

fn open(pass: &str, s: &Secret) -> Result<Vec<u8>, String> {
    let (salt, nonce, data) = (unhex(&s.salt), unhex(&s.nonce), unhex(&s.data));
    let (Some(salt), Some(nonce), Some(data)) = (salt, nonce, data) else { return Err("The sync file is damaged.".into()) };
    if nonce.len() != 12 {
        return Err("The sync file is damaged.".into());
    }
    let k = key(pass, &salt);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&k));
    cipher
        .decrypt(Nonce::from_slice(&nonce), data.as_ref())
        .map_err(|_| "Passwords and cards weren't synced: the passphrase is different on the other PC.".into())
}

fn rand_bytes<const N: usize>() -> [u8; N] {
    use aes_gcm::aead::rand_core::RngCore;
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

// ---------------------------------------------------------------- merging

fn hash(v: &impl Serialize) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(v).unwrap_or_default().hash(&mut h);
    format!("{:x}", h.finish())
}

fn my_settings() -> Value {
    let all = serde_json::to_value(crate::settings::get()).unwrap_or(Value::Null);
    let mut out = serde_json::Map::new();
    for k in SETTINGS {
        if let Some(v) = all.get(*k) {
            out.insert((*k).to_string(), v.clone());
        }
    }
    Value::Object(out)
}

/// Three-way merge of a list keyed by URL: kept if on either side and not
/// deleted on the other since the last sync.
fn merge_urls<T: Clone>(mine: &[T], theirs: &[T], last: &HashSet<String>, url: impl Fn(&T) -> &str) -> Vec<T> {
    let mine_urls: HashSet<&str> = mine.iter().map(|x| url(x)).collect();
    let their_urls: HashSet<&str> = theirs.iter().map(|x| url(x)).collect();
    let mut out: Vec<T> = mine
        .iter()
        .filter(|x| their_urls.contains(url(x)) || !last.contains(url(x)))
        .cloned()
        .collect();
    out.extend(theirs.iter().filter(|x| !mine_urls.contains(url(x)) && !last.contains(url(x))).cloned());
    out
}

/// Syncs now. Returns a short line for the interface ("Synced", or the problem).
pub fn sync_now() -> Result<String, String> {
    let Some(dir) = folder() else { return Err("Pick a sync folder first.".into()) };
    let _busy = BUSY.lock().unwrap();
    let result = run(&dir);
    let mut st: State = crate::store::load(STATE);
    match &result {
        Ok(_) => {
            st.last_error.clear();
        }
        Err(e) => st.last_error = e.clone(),
    }
    // run() saved its own state on success; only the error line is ours.
    if result.is_err() {
        crate::store::save(STATE, &st);
    } else {
        let mut fresh: State = crate::store::load(STATE);
        fresh.last_error.clear();
        crate::store::save(STATE, &fresh);
    }
    result
}

fn run(dir: &std::path::Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Can't use that folder: {e}"))?;
    let file = dir.join(FILE);
    let theirs: Shared = match std::fs::read(&file) {
        // (A file saved by a text editor may start with a byte-order mark.)
        Ok(b) => serde_json::from_slice(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).map_err(|_| "The sync file there is damaged.".to_string())?,
        Err(_) => Shared::default(),
    };
    let mut st: State = crate::store::load(STATE);
    let now = crate::history::now();
    let s = crate::settings::get();
    let mut notes = Vec::new();

    // Bookmarks and reading list: three-way merge.
    let last_b: HashSet<String> = st.bookmarks.iter().cloned().collect();
    let marks = merge_urls(&crate::bookmarks::all(), &theirs.bookmarks, &last_b, |b| b.url.as_str());
    crate::bookmarks::replace(marks.clone());
    let last_r: HashSet<String> = st.readlist.iter().cloned().collect();
    let mut reading = merge_urls(&crate::readlist::all(), &theirs.readlist, &last_r, |i| i.url.as_str());
    for i in reading.iter_mut() {
        if theirs.readlist.iter().any(|t| t.url == i.url && t.read) {
            i.read = true;
        }
    }
    reading.sort_by(|a, b| b.added.cmp(&a.added));
    crate::readlist::replace(reading.clone());

    // Settings and shortcuts: the side changed last wins.
    let mine_settings = my_settings();
    // A PC joining (never synced) takes the shared settings and shortcuts.
    let joining = st.last == 0 && theirs.updated > 0;
    let sh = hash(&mine_settings);
    if sh != st.settings_hash && !joining {
        st.settings_updated = now;
    }
    let mut settings_out = mine_settings;
    if theirs.settings_updated > st.settings_updated && theirs.settings.is_object() {
        let patch: serde_json::Map<String, Value> = theirs
            .settings
            .as_object()
            .map(|m| m.iter().filter(|(k, _)| SETTINGS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        crate::settings::update(Value::Object(patch));
        settings_out = my_settings();
        st.settings_updated = theirs.settings_updated;
        notes.push("settings");
    }
    st.settings_hash = hash(&settings_out);

    let mine_tiles = crate::shortcuts::get();
    let mine_list = mine_tiles.custom.then(|| mine_tiles.list.clone());
    let th = hash(&mine_list);
    if th != st.shortcuts_hash && !joining {
        st.shortcuts_updated = now;
    }
    let mut tiles_out = mine_list;
    if theirs.shortcuts_updated > st.shortcuts_updated {
        crate::shortcuts::set(theirs.shortcuts.clone());
        tiles_out = theirs.shortcuts.clone();
        st.shortcuts_updated = theirs.shortcuts_updated;
    }
    st.shortcuts_hash = hash(&tiles_out);

    // History (if asked): visits are only ever added.
    let history = if s.sync_history {
        crate::history::import(theirs.history.clone());
        let mut h = crate::history::all();
        h.sort_by(|a, b| b.last.cmp(&a.last));
        h.truncate(5000);
        h
    } else {
        vec![]
    };

    // Passwords and cards, with the passphrase.
    let mut secrets = None;
    if let Some(pass) = passphrase() {
        if let Some(sec) = &theirs.secrets {
            let plain = open(&pass, sec)?;
            let got: Secrets = serde_json::from_slice(&plain).map_err(|_| "The sync file is damaged.".to_string())?;
            let n = crate::passwords::merge(got.logins) + crate::cards::merge(got.cards);
            if n > 0 {
                notes.push("passwords");
            }
        }
        let mine = Secrets { logins: crate::passwords::all_logins(), cards: crate::cards::all_cards() };
        secrets = seal(&pass, &serde_json::to_vec(&mine).unwrap_or_default());
    } else if theirs.secrets.is_some() {
        // Keep the other PC's encrypted passwords in the file untouched.
        secrets = theirs.secrets.clone();
    }

    let out = Shared {
        version: 1,
        device: std::env::var("COMPUTERNAME").unwrap_or_default(),
        updated: now,
        bookmarks: marks.clone(),
        readlist: reading.clone(),
        shortcuts: tiles_out,
        shortcuts_updated: st.shortcuts_updated,
        settings: settings_out,
        settings_updated: st.settings_updated,
        history,
        secrets,
    };
    // Write next to it, then swap, so the other PC never reads half a file.
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, serde_json::to_vec_pretty(&out).unwrap_or_default()).map_err(|e| format!("Can't write there: {e}"))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("Can't write there: {e}"))?;

    st.bookmarks = marks.iter().map(|b| b.url.clone()).collect();
    st.readlist = reading.iter().map(|i| i.url.clone()).collect();
    st.last = now;
    crate::store::save(STATE, &st);
    Ok(if notes.is_empty() { "Synced".into() } else { format!("Synced (new {} from your other PC)", notes.join(" and ")) })
}

/// Every minute while a folder is set (and once soon after start).
pub fn start<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        loop {
            if folder().is_some() {
                let before = (crate::bookmarks::all().len(), crate::readlist::all().len());
                let ok = sync_now().is_ok();
                if ok && before != (crate::bookmarks::all().len(), crate::readlist::all().len()) {
                    crate::browser::changed(&app);
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn seal_and_open() {
        let s = super::seal("correct horse battery", b"hello").unwrap();
        assert_eq!(super::open("correct horse battery", &s).unwrap(), b"hello");
        assert!(super::open("wrong", &s).is_err());
    }

    #[test]
    fn three_way() {
        let last: std::collections::HashSet<String> = ["a", "b"].iter().map(|s| s.to_string()).collect();
        // mine deleted "b", theirs added "c": a, c
        let out = super::merge_urls(&["a".to_string()], &["a".to_string(), "b".to_string(), "c".to_string()], &last, |s| s.as_str());
        assert_eq!(out, vec!["a".to_string(), "c".to_string()]);
    }
}

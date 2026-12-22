// Bringing bookmarks, history and passwords over from another browser on this
// PC: Chrome, Edge, Brave, Vivaldi, Opera (and Opera GX / Air) and Firefox.
// Their files are copied first, so it works while that browser is open, and
// nothing leaves the PC.
//
// Passwords: Chromium browsers seal them with a key that Windows itself
// protects for you (DPAPI), so Seek can open them the same way. New Chrome
// (and Edge) add "app-bound" encryption that only they can open; those are
// counted as locked and the CSV export in Settings › Passwords is the way.
// Opera, Brave and Vivaldi open fine. Firefox passwords need its export file.

use crate::bookmarks::Bookmark;
use crate::history::Visit;
use crate::passwords::Login;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub id: String,
    pub browser: String,
    pub profile: String,
    #[serde(skip)]
    pub dir: PathBuf,
    /// The folder with "Local State" (profile names, the passwords key).
    #[serde(skip)]
    pub root: PathBuf,
    #[serde(skip)]
    pub firefox: bool,
    /// Safari: only the file it exports itself can be read (safari.rs).
    pub file: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub bookmarks: usize,
    pub history: usize,
    pub passwords: usize,
    pub cards: usize,
    /// Passwords the other browser locks to itself (new Chrome / Edge).
    pub locked: usize,
    pub errors: Vec<String>,
}

/// The folder a Chromium browser keeps its profiles in, on this system.
/// The names are its folder on Windows, on the Mac and on Linux.
fn chromium_folder(win: &str, mac: &str, linux: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(win).join("User Data"))
    } else if cfg!(target_os = "macos") {
        crate::os::config().map(|d| d.join(mac))
    } else {
        crate::os::config().map(|d| d.join(linux))
    }
}

pub fn chrome_folder() -> Option<PathBuf> {
    chromium_folder("Google/Chrome", "Google/Chrome", "google-chrome")
}

/// Where Firefox keeps its profiles (on Linux also the Snap and Flatpak ones).
fn firefox_folders() -> Vec<PathBuf> {
    if cfg!(windows) {
        crate::os::config().map(|d| d.join("Mozilla/Firefox/Profiles")).into_iter().collect()
    } else if cfg!(target_os = "macos") {
        crate::os::config().map(|d| d.join("Firefox/Profiles")).into_iter().collect()
    } else {
        let places = [".mozilla/firefox", "snap/firefox/common/.mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox"];
        crate::os::home().map(|h| places.iter().map(|p| h.join(p)).collect()).unwrap_or_default()
    }
}

fn is_profile(dir: &Path) -> bool {
    ["Bookmarks", "History", "Login Data"].iter().any(|f| dir.join(f).exists())
}

/// Every browser profile found on this PC.
pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    let chromium: [(&str, Option<PathBuf>); 5] = [
        ("Chrome", chrome_folder()),
        ("Edge", chromium_folder("Microsoft/Edge", "Microsoft Edge", "microsoft-edge")),
        ("Brave", chromium_folder("BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser")),
        ("Vivaldi", chromium_folder("Vivaldi", "Vivaldi", "vivaldi")),
        ("Chromium", chromium_folder("Chromium", "Chromium", "chromium")),
    ];
    for (browser, root) in chromium {
        if let Some(root) = root {
            profiles_in(browser, &root, &mut out);
        }
    }
    // Opera keeps one folder per edition: "Opera Stable", "Opera GX Stable",
    // "Opera Air Stable"... The main profile is that folder itself; extra
    // profiles sit inside it (in "_side_profiles", or "Default"/"Profile 1").
    // (Elsewhere it is one ordinary folder of profiles.)
    if !cfg!(windows) {
        if let Some(root) = chromium_folder("", "com.operasoftware.Opera", "opera") {
            profiles_in("Opera", &root, &mut out);
        }
    }
    let bases = if cfg!(windows) { [crate::os::data(), crate::os::local()] } else { [None, None] };
    for base in bases.into_iter().flatten() {
        let Ok(entries) = std::fs::read_dir(base.join("Opera Software")) else { continue };
        let mut editions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        editions.sort();
        for root in editions {
            let folder = root.file_name().unwrap_or_default().to_string_lossy().to_string();
            let browser = opera_name(&folder);
            if out.iter().any(|s| s.root == root) {
                continue;
            }
            if is_profile(&root) {
                out.push(Source {
                    id: format!("{browser}:{}", root.display()),
                    browser: browser.clone(),
                    profile: "Main profile".into(),
                    dir: root.clone(),
                    root: root.clone(),
                    firefox: false,
                    file: false,
                });
            }
            profiles_in(&browser, &root, &mut out);
            profiles_in(&browser, &root.join("_side_profiles"), &mut out);
            // Side profiles take their names from the edition's Local State.
            for s in out.iter_mut().filter(|s| s.dir.starts_with(root.join("_side_profiles"))) {
                s.root = root.clone();
                let key = format!("_side_profiles/{}", s.dir.file_name().unwrap_or_default().to_string_lossy());
                if let Some(n) = profile_name(&root, &key) {
                    s.profile = n;
                }
            }
        }
    }
    for root in firefox_folders() {
        if let Ok(entries) = std::fs::read_dir(&root) {
            for e in entries.flatten() {
                let dir = e.path();
                if dir.join("places.sqlite").exists() {
                    let folder = e.file_name().to_string_lossy().to_string();
                    let profile = folder.split_once('.').map(|(_, n)| n.to_string()).unwrap_or(folder.clone());
                    out.push(Source { id: format!("Firefox:{folder}"), browser: "Firefox".into(), profile, dir, root: root.clone(), firefox: true, file: false });
                }
            }
        }
    }
    if crate::safari::here() {
        out.push(Source { id: "Safari".into(), browser: "Safari".into(), profile: String::new(), dir: PathBuf::new(), root: PathBuf::new(), firefox: false, file: true });
    }
    out
}

/// "Opera GX Stable" -> "Opera GX", "Opera Stable" -> "Opera".
fn opera_name(folder: &str) -> String {
    let name = folder.strip_suffix(" Stable").unwrap_or(folder).trim();
    if name.is_empty() { "Opera".into() } else { name.to_string() }
}

/// The profile folders directly inside a Chromium "User Data" folder.
fn profiles_in(browser: &str, root: &Path, out: &mut Vec<Source>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| is_profile(p)).collect();
    dirs.sort();
    for dir in dirs {
        let folder = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
        let profile = profile_name(root, &folder).unwrap_or_else(|| folder.clone());
        out.push(Source {
            id: format!("{browser}:{}", dir.display()),
            browser: browser.into(),
            profile,
            dir,
            root: root.to_path_buf(),
            firefox: false,
            file: false,
        });
    }
}

/// The name a Chromium browser shows for a profile folder ("Default" -> "Person 1").
fn profile_name(root: &Path, folder: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join("Local State")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v["profile"]["info_cache"][folder]["name"].as_str().filter(|n| !n.is_empty()).map(String::from)
}

pub fn import(ids: &[String]) -> Report {
    let mut report = Report::default();
    for src in sources().into_iter().filter(|s| !s.file && ids.contains(&s.id)) {
        let label = format!("{} ({})", src.browser, src.profile);
        let result = if src.firefox { firefox(&src, &label) } else { chromium(&src, &label) };
        match result {
            Ok((b, h, p)) => {
                report.bookmarks += crate::bookmarks::import(b);
                report.history += crate::history::import(h);
                if !p.logins.is_empty() {
                    match crate::passwords::add(p.logins) {
                        Ok(n) => report.passwords += n,
                        Err(e) => report.errors.push(format!("{label}: {e}")),
                    }
                }
                report.locked += p.locked;
            }
            Err(e) => report.errors.push(format!("{label}: {e}")),
        }
    }
    report
}

#[derive(Default)]
struct Passwords {
    logins: Vec<Login>,
    locked: usize,
}

type Found = (Vec<Bookmark>, Vec<Visit>, Passwords);

fn chromium(src: &Source, label: &str) -> Result<Found, String> {
    let mut marks = Vec::new();
    if let Ok(text) = std::fs::read_to_string(src.dir.join("Bookmarks")) {
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if let Some(roots) = v["roots"].as_object() {
            for (key, node) in roots {
                let name = match key.as_str() {
                    "bookmark_bar" => "Bookmarks bar",
                    "other" => "Other bookmarks",
                    "synced" => "Mobile bookmarks",
                    // Opera: Speed Dial, unsorted bookmarks and its own folders.
                    "custom_root" => {
                        for (sub, name) in [("speedDial", "Speed Dial"), ("unsorted", "Unsorted bookmarks"), ("userRoot", "My folders")] {
                            walk(&node[sub], &format!("{label} / {name}"), &mut marks);
                        }
                        continue;
                    }
                    _ => continue,
                };
                walk(node, &format!("{label} / {name}"), &mut marks);
            }
        }
    }
    #[allow(unused_mut)]
    let mut visits = Vec::new();
    let history = src.dir.join("History");
    #[cfg(feature = "import-history")]
    if history.exists() {
        let copy = copy_db(&history)?;
        let conn = rusqlite::Connection::open(&copy.0).map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT 20000")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let t: i64 = r.get(3)?;
                Ok(Visit {
                    url: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    count: r.get::<_, i64>(2)?.max(1) as u32,
                    // Microseconds since 1601 -> seconds since 1970.
                    last: (t / 1_000_000 - 11_644_473_600).max(0) as u64, retitled: 0,
                })
            })
            .map_err(|e| e.to_string())?;
        visits.extend(rows.flatten());
        drop(stmt);
        drop(conn);
    }
    #[cfg(not(feature = "import-history"))]
    let _ = (history, label);
    // Passwords are a bonus: if they can't be read, bookmarks and history still come.
    let passwords = chromium_passwords(src).unwrap_or_default();
    // The other browser's own pages (opera://startpage) mean nothing in Seek.
    marks.retain(|b| !["opera:", "chrome:", "edge:", "brave:", "vivaldi:", "about:"].iter().any(|p| b.url.starts_with(p)));
    Ok((marks, visits, passwords))
}

#[cfg(not(feature = "import-history"))]
fn chromium_passwords(_src: &Source) -> Option<Passwords> {
    None
}

/// Saved logins from a Chromium profile's "Login Data".
#[cfg(feature = "import-history")]
fn chromium_passwords(src: &Source) -> Option<Passwords> {
    let db = src.dir.join("Login Data");
    if !db.exists() {
        return None;
    }
    let keys = locks::Keys::of(src);
    let copy = copy_db(&db).ok()?;
    let mut out = Passwords::default();
    if let Ok(conn) = rusqlite::Connection::open(&copy.0) {
        if let Ok(mut stmt) = conn.prepare("SELECT origin_url, username_value, password_value FROM logins WHERE blacklisted_by_user = 0") {
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?)));
            for (url, user, blob) in rows.into_iter().flatten().flatten() {
                if blob.is_empty() || !url.starts_with("http") {
                    continue;
                }
                match keys.open(&blob) {
                    Some(pass) => out.logins.push(Login { host: crate::sites::host_of(&url), user, pass, modified: 0 }),
                    None => out.locked += 1,
                }
            }
        }
    }
    Some(out)
}

/// How a Chromium browser on Windows locks its passwords: a key in "Local
/// State", itself sealed by Windows for this user.
#[cfg(all(windows, feature = "import-history"))]
mod locks {
    use aes_gcm::aead::{Aead, KeyInit};

    pub struct Keys(Option<aes_gcm::Aes256Gcm>);

    impl Keys {
        pub fn of(src: &super::Source) -> Keys {
            Keys((|| {
                let text = std::fs::read_to_string(src.root.join("Local State")).ok()?;
                let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                let sealed = super::base64(v["os_crypt"]["encrypted_key"].as_str()?)?;
                let key = crate::vault::unprotect(sealed.strip_prefix(b"DPAPI")?)?;
                aes_gcm::Aes256Gcm::new_from_slice(&key).ok()
            })())
        }

        pub fn open(&self, blob: &[u8]) -> Option<String> {
            let plain = match blob.get(..3) {
                // v10/v11: AES-256-GCM, 12-byte nonce, then text and tag.
                Some(b"v10") | Some(b"v11") if blob.len() > 15 => {
                    self.0.as_ref().and_then(|k| k.decrypt(aes_gcm::Nonce::from_slice(&blob[3..15]), &blob[15..]).ok())
                }
                // v20: app-bound, only that browser can open it.
                Some(b"v20") => None,
                // Very old Chromium: sealed with DPAPI directly.
                _ => crate::vault::unprotect(blob),
            };
            String::from_utf8(plain?).ok()
        }
    }
}

/// On Linux and the Mac: AES-128-CBC, with a key made from a password that the
/// browser keeps in the system's keyring ("Chrome Safe Storage"). Your system
/// may ask whether Seek may read it.
#[cfg(all(not(windows), feature = "import-history"))]
mod locks {
    use cbc::cipher::{block_padding::Pkcs7, BlockModeDecrypt, KeyIvInit};

    const ROUNDS: u32 = if cfg!(target_os = "macos") { 1003 } else { 1 };

    pub struct Keys {
        /// Without a keyring, on Linux: a password that is the same everywhere.
        fixed: [u8; 16],
        own: Vec<[u8; 16]>,
    }

    pub(super) fn key(password: &[u8]) -> [u8; 16] {
        pbkdf2::pbkdf2_hmac_array::<sha1::Sha1, 16>(password, b"saltysalt", ROUNDS)
    }

    pub(super) fn decrypt(key: &[u8; 16], text: &[u8]) -> Option<String> {
        let c = cbc::Decryptor::<aes::Aes128>::new_from_slices(key, &[b' '; 16]).ok()?;
        String::from_utf8(c.decrypt_padded_vec::<Pkcs7>(text).ok()?).ok()
    }

    impl Keys {
        pub fn of(src: &super::Source) -> Keys {
            Keys { fixed: key(b"peanuts"), own: passwords(&src.browser).iter().map(|p| key(p)).collect() }
        }

        pub fn open(&self, blob: &[u8]) -> Option<String> {
            let own = || self.own.iter().find_map(|k| decrypt(k, &blob[3..]));
            match blob.get(..3)? {
                b"v10" if cfg!(target_os = "macos") => own(),
                b"v10" => decrypt(&self.fixed, &blob[3..]),
                b"v11" => own(),
                // Before there was any lock.
                _ => String::from_utf8(blob.to_vec()).ok(),
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn passwords(browser: &str) -> Vec<Vec<u8>> {
        let name = match browser {
            "Edge" => "Microsoft Edge",
            b if b.starts_with("Opera") => "Opera",
            b => b,
        };
        security_framework::passwords::get_generic_password(&format!("{name} Safe Storage"), name).into_iter().collect()
    }

    /// Each browser's own first; some use another's name.
    #[cfg(not(target_os = "macos"))]
    fn passwords(browser: &str) -> Vec<Vec<u8>> {
        let me = match browser {
            "Edge" => "msedge".to_string(),
            b => b.to_lowercase(),
        };
        std::thread::spawn(move || -> Result<Vec<Vec<u8>>, secret_service::Error> {
            use secret_service::{blocking::SecretService, EncryptionType};
            let ss = SecretService::connect(EncryptionType::Dh)?;
            let mut all = vec![];
            for schema in ["chrome_libsecret_os_crypt_password_v2", "chrome_libsecret_os_crypt_password_v1"] {
                let found = ss.search_items(std::collections::HashMap::from([("xdg:schema", schema)]))?;
                for item in found.unlocked.iter().chain(&found.locked) {
                    if item.unlock().is_ok() {
                        let theirs = item.get_attributes()?.get("application").is_some_and(|a| *a == me);
                        all.push((!theirs, item.get_secret()?));
                    }
                }
            }
            all.sort_by_key(|(other, _)| *other);
            Ok(all.into_iter().map(|(_, p)| p).collect())
        })
        .join()
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
    }

    #[cfg(all(test, target_os = "linux"))]
    mod tests {
        #[test]
        fn opens_chromiums_passwords() {
            // Made with: printf hunter22 | openssl enc -aes-128-cbc -K fd621fe5a2b402539dfa147ca9272778 -iv 2020...
            assert_eq!(super::key(b"peanuts"), [0xfd, 0x62, 0x1f, 0xe5, 0xa2, 0xb4, 0x02, 0x53, 0x9d, 0xfa, 0x14, 0x7c, 0xa9, 0x27, 0x27, 0x78]);
            let k = super::Keys { fixed: super::key(b"peanuts"), own: vec![super::key(b"other"), super::key(b"mine")] };
            let made = |v: &[u8], hex: &str| [v, &(0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>()].concat();
            assert_eq!(k.open(&made(b"v10", "af687a240965f821eb4c8eec4bd1017f")).as_deref(), Some("hunter22"));
            assert_eq!(k.open(&made(b"v11", "f4048b2231e43f4572d6a843ce2cb9fa")).as_deref(), Some("hunter22"));
            assert_eq!(k.open(&made(b"v10", "00")), None);
        }
    }
}

/// Standard base64 (what Local State uses for the key).
pub fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

fn walk(node: &serde_json::Value, folder: &str, out: &mut Vec<Bookmark>) {
    match node["type"].as_str() {
        Some("url") => out.push(Bookmark {
            url: node["url"].as_str().unwrap_or_default().into(),
            title: node["name"].as_str().unwrap_or_default().into(),
            folder: folder.into(),
        }),
        _ => {
            if let Some(children) = node["children"].as_array() {
                let here = match node["name"].as_str() {
                    Some(n) if !n.is_empty() && node.get("type").is_some() && !folder.ends_with(n) => format!("{folder} / {n}"),
                    _ => folder.to_string(),
                };
                for c in children {
                    walk(c, &here, out);
                }
            }
        }
    }
}

#[cfg(not(feature = "import-history"))]
fn firefox(_src: &Source, _label: &str) -> Result<Found, String> {
    Err("this build can't read Firefox's database".into())
}

#[cfg(feature = "import-history")]
fn firefox(src: &Source, label: &str) -> Result<Found, String> {
    let copy = copy_db(&src.dir.join("places.sqlite"))?;
    let conn = rusqlite::Connection::open(&copy.0).map_err(|e| e.to_string())?;
    let visits: Vec<Visit> = {
        let mut stmt = conn
            .prepare("SELECT url, title, visit_count, last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 ORDER BY last_visit_date DESC LIMIT 20000")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Visit {
                    url: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    count: r.get::<_, i64>(2)?.max(1) as u32,
                    last: (r.get::<_, i64>(3)? / 1_000_000).max(0) as u64, retitled: 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.flatten().collect()
    };
    let marks: Vec<Bookmark> = {
        let mut stmt = conn
            .prepare("SELECT p.url, b.title, f.title FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id LEFT JOIN moz_bookmarks f ON b.parent = f.id WHERE b.type = 1 AND p.url LIKE 'http%'")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let folder: Option<String> = r.get(2)?;
                Ok(Bookmark {
                    url: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    folder: match folder {
                        Some(f) if !f.is_empty() => format!("{label} / {f}"),
                        _ => label.to_string(),
                    },
                })
            })
            .map_err(|e| e.to_string())?;
        rows.flatten().collect()
    };
    drop(conn);
    Ok((marks, visits, Passwords::default()))
}

/// A private copy of a database another browser may have open.
#[cfg(feature = "import-history")]
struct Copy(PathBuf);

#[cfg(feature = "import-history")]
impl Drop for Copy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Made in Seek's own folder, gone when it's let go of.
#[cfg(feature = "import-history")]
fn copy_db(path: &Path) -> Result<Copy, String> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let copy = Copy(crate::store::path(&format!("seek-import-{}-{}.sqlite", crate::history::now(), N.fetch_add(1, Ordering::Relaxed))));
    std::fs::copy(path, &copy.0).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opera_editions() {
        assert_eq!(opera_name("Opera Stable"), "Opera");
        assert_eq!(opera_name("Opera GX Stable"), "Opera GX");
        assert_eq!(opera_name("Opera Air Stable"), "Opera Air");
    }

    #[test]
    fn decodes_base64() {
        assert_eq!(base64("RFBBUEk=").unwrap(), b"DPAPI");
        assert_eq!(base64("aGVsbG8gd29ybGQ").unwrap(), b"hello world");
        assert!(base64("no!").is_none());
    }

    #[test]
    fn reads_opera_bookmarks() {
        let dir = std::env::temp_dir().join(format!("seek-opera-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Bookmarks"), r#"{"roots":{
            "bookmark_bar":{"type":"folder","name":"Bookmarks bar","children":[{"type":"url","name":"A","url":"https://a.example/"}]},
            "other":{"type":"folder","name":"Other","children":[]},
            "custom_root":{
                "speedDial":{"type":"folder","name":"Speed Dial","children":[{"type":"url","name":"YT","url":"https://youtube.com/"},{"type":"url","name":"x","url":"opera://startpage"}]},
                "unsorted":{"type":"folder","name":"Unsorted","children":[{"type":"url","name":"U","url":"https://u.example/"}]},
                "trash":{"type":"folder","name":"Trash","children":[{"type":"url","name":"T","url":"https://trash.example/"}]}
            }}}"#).unwrap();
        let src = Source { id: "x".into(), browser: "Opera".into(), profile: "Main profile".into(), dir: dir.clone(), root: dir.clone(), firefox: false, file: false };
        let (marks, _, _) = chromium(&src, "Opera").unwrap();
        let urls: Vec<&str> = marks.iter().map(|b| b.url.as_str()).collect();
        for u in ["https://a.example/", "https://youtube.com/", "https://u.example/"] {
            assert!(urls.contains(&u), "{u} missing");
        }
        assert_eq!(marks.len(), 3);
        assert!(!urls.contains(&"https://trash.example/"));
        assert!(marks.iter().any(|b| b.folder == "Opera / Speed Dial"));
        let _ = std::fs::remove_dir_all(dir);
    }
}

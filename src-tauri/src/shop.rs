// Seek's own extension store: the extensions/ folder of Seek's GitHub repository
// (Settings › Extensions › Store). Seek only reads it, and only when you open it.
//
// Two sorts stand in it. Most are only named there: their files come from the
// Chrome Web Store, signed by Google, exactly as if you had pasted a link
// (extensions.rs). The ones made for Seek have their files in that folder; each
// file is taken only if it has the fingerprint the list says.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const FOLDER: &str = "https://raw.githubusercontent.com/Realdoy/seek/main/extensions/";
/// Starts the ID of every extension made for Seek. (Chrome's IDs are random:
/// one of four billion starts like this.)
const OURS: &str = "aaaaaaaa";
const MAX_FILES: usize = 40;
const MAX_BYTES: u64 = 1_000_000;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct List {
    format: u32,
    /// Key and name, in order.
    kinds: Vec<(String, String)>,
    extensions: Vec<Item>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Item {
    /// Its folder.
    id: String,
    /// The ID Seek's list of extensions knows it by.
    ext: String,
    from: String,
    name: String,
    by: String,
    about: String,
    kind: String,
    tried: bool,
    version: String,
    icon: String,
    /// Path, size, fingerprint. Only for those made for Seek.
    files: Vec<(String, u64, String)>,
}

/// One of them as the interface gets it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub store_id: String,
    pub name: String,
    pub by: String,
    pub about: String,
    pub kind: String,
    pub ours: bool,
    /// Tried in Seek itself.
    pub tried: bool,
    pub icon: String,
    /// Where to read more: its page in Chrome's store, or its code.
    pub page: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Shelf {
    pub kinds: Vec<(String, String)>,
    pub list: Vec<Shown>,
}

/// Made for Seek, so its files are in Seek's own store?
pub fn is_ours(id: &str) -> bool {
    id.starts_with(OURS)
}

/// The ID that goes with a folder's name (tools/extensions/shop.py makes the same).
fn own_id(name: &str) -> String {
    let digest = Sha256::digest(format!("seek-store:{name}"));
    let letters = digest[..12].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char);
    OURS.chars().chain(letters).collect()
}

/// A file inside the extension's own folder, with a name that is one everywhere.
fn good_path(p: &str) -> bool {
    let plain = p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b));
    plain && !p.is_empty() && !p.starts_with('/') && !p.split('/').any(|x| x.is_empty() || x.starts_with('.') || x.ends_with('.')) && Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

fn good(x: &Item) -> bool {
    let id = x.ext.len() == 32 && x.ext.bytes().all(|b| (b'a'..=b'p').contains(&b));
    let sort = match x.from.as_str() {
        "seek" => {
            x.ext == own_id(&x.id)
                && x.files.len() <= MAX_FILES
                && x.files.iter().map(|f| f.1).fold(0, u64::saturating_add) <= MAX_BYTES
                && x.files.iter().all(|f| good_path(&f.0) && f.2.len() == 64)
                && x.files.iter().any(|f| f.0 == "manifest.json")
        }
        "chrome" => !is_ours(&x.ext) && x.files.is_empty(),
        _ => false,
    };
    id && sort && crate::skins::good_id(&x.id) && !x.name.is_empty() && good_path(&x.icon)
}

fn read(bytes: &[u8]) -> Option<List> {
    let mut l: List = serde_json::from_slice(bytes).ok()?;
    l.extensions.retain(good);
    (l.format == 1).then_some(l)
}

/// Where the store is. Only a test copy may look elsewhere.
fn folder() -> String {
    match std::env::var("SEEK_STORE") {
        Ok(url) if std::env::var_os("SEEK_DATA_DIR").is_some() => url,
        _ => FOLDER.into(),
    }
}

fn fetch(what: &str, max: u64) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut res = agent.get(format!("{}{what}", folder())).call().map_err(|_| "Seek's store can't be reached right now. Check your internet connection.")?;
    res.body_mut().with_config().limit(max).read_to_vec().map_err(|_| "Seek's store didn't answer properly. Try again in a moment.".into())
}

static SHELF: Mutex<Option<(Instant, List)>> = Mutex::new(None);

/// Asked for again after ten minutes, or when you say so.
fn all(again: bool) -> Result<List, String> {
    if let Some((at, list)) = &*SHELF.lock().unwrap() {
        if !again && at.elapsed() < Duration::from_secs(600) {
            return Ok(list.clone());
        }
    }
    let list = read(&fetch("index.json", 2_000_000)?).ok_or("Seek's store didn't answer properly. Try again in a moment.")?;
    *SHELF.lock().unwrap() = Some((Instant::now(), list.clone()));
    Ok(list)
}

pub fn shelf(again: bool) -> Result<Shelf, String> {
    let l = all(again)?;
    let show = |x: Item| {
        let ours = x.from == "seek";
        Shown {
            page: if ours { format!("https://github.com/Realdoy/seek/tree/main/extensions/{}/files", x.id) } else { format!("https://chromewebstore.google.com/detail/{}", x.ext) },
            icon: format!("{}{}", folder(), x.icon),
            store_id: x.ext,
            name: x.name,
            by: x.by,
            about: x.about,
            kind: x.kind,
            ours,
            tried: x.tried,
        }
    };
    Ok(Shelf {
        kinds: l.kinds,
        list: l.extensions.into_iter().map(show).collect(),
    })
}

fn find(id: &str) -> Result<Item, String> {
    all(false)?.extensions.into_iter().find(|x| x.ext == id && x.from == "seek").ok_or_else(|| "That extension isn't in Seek's store any more.".into())
}

/// The version in the store, if it's newer than `version`. One that was taken
/// out of the store has none.
pub fn newest(id: &str, version: &str) -> Result<Option<String>, String> {
    let l = all(false)?;
    Ok(l.extensions.into_iter().find(|x| x.ext == id).map(|x| x.version).filter(|v| crate::crx::newer(v, version)))
}

/// Puts the files of one made for Seek into `dir`, an empty folder.
pub fn download(id: &str, dir: &Path) -> Result<(), String> {
    let x = find(id)?;
    let got = x.files.iter().try_for_each(|(name, size, print)| {
        let bytes = fetch(&format!("{}/files/{name}", x.id), size + 1)?;
        put(dir, name, print, &bytes)
    });
    if got.is_err() {
        // Maybe the list is older than the files: a fresh one next time.
        *SHELF.lock().unwrap() = None;
    }
    got
}

fn put(dir: &Path, name: &str, print: &str, bytes: &[u8]) -> Result<(), String> {
    let is: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    if is != print || !good_path(name) {
        return Err("A file of this extension isn't the one Seek's store promised, so nothing was added. If it was updated just now, try again in a few minutes.".into());
    }
    let file = dir.join(name);
    std::fs::create_dir_all(file.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&file, bytes)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> List {
        read(include_bytes!("../../extensions/index.json")).unwrap()
    }

    #[test]
    fn the_store_as_it_is() {
        let raw: serde_json::Value = serde_json::from_slice(include_bytes!("../../extensions/index.json")).unwrap();
        let l = real();
        assert_eq!(l.extensions.len(), raw["extensions"].as_array().unwrap().len(), "Seek takes everything the list has");
        let names: Vec<_> = l.kinds.iter().map(|k| k.0.clone()).collect();
        assert!(l.extensions.iter().all(|x| names.contains(&x.kind)));
        // The files that are there are the ones the list promises, and Seek can say what they want.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../extensions");
        let to = std::env::temp_dir().join(format!("seek-shop-{}", std::process::id()));
        for x in l.extensions.iter().filter(|x| x.from == "seek") {
            let dir = to.join(&x.id);
            for (name, size, print) in &x.files {
                let bytes = std::fs::read(root.join(&x.id).join("files").join(name)).unwrap();
                assert_eq!(bytes.len() as u64, *size);
                put(&dir, name, print, &bytes).unwrap();
            }
            let m: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
            assert_eq!(m["version"], x.version.as_str());
            assert!(crate::extensions::access(&m).iter().all(|a| !a.starts_with("Other")));
        }
        let _ = std::fs::remove_dir_all(to);
    }

    #[test]
    fn nothing_else_gets_in() {
        let ours = real().extensions.into_iter().find(|x| x.from == "seek").unwrap();
        assert!(good(&ours));
        let with = |f: &dyn Fn(&mut Item)| {
            let mut x = ours.clone();
            f(&mut x);
            good(&x)
        };
        for p in ["../x.js", "/x.js", "a/../../x.js", "C:/x.js", "a\\b.js", ".x", "a//b.js", "a./b.js", "", "a b.js", "x.js?y"] {
            assert!(!with(&|x| x.files[0].0 = p.into()), "{p}");
            assert!(!with(&|x| x.icon = p.into()), "{p}");
        }
        assert!(!with(&|x| x.ext = "ddkjiahejlhfcafbddmgiahcphecmpfh".into()), "files of its own under a Chrome ID");
        assert!(!with(&|x| x.ext = own_id("another")), "another's ID");
        assert!(!with(&|x| x.from = "chrome".into()));
        assert!(!with(&|x| x.files[0].1 = u64::MAX));
        assert!(!with(&|x| x.files.retain(|f| f.0 != "manifest.json")));
        let dir = std::env::temp_dir().join(format!("seek-shop-bad-{}", std::process::id()));
        assert!(put(&dir, "manifest.json", &ours.files.iter().find(|f| f.0 == "manifest.json").unwrap().2, b"{}").is_err());
        assert!(!dir.exists(), "a file that isn't the promised one is never written");
    }
}

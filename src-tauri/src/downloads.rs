// Downloads: what WebView2 is saving, shown in Seek's own Downloads page and
// as a small indicator in the column (webview2.rs hides WebView2's bubble).
// Finished ones are kept in downloads.json until you clear them.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Runtime};

const FILE: &str = "downloads.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Download {
    pub id: u64,
    pub url: String,
    pub file: String,
    pub name: String,
    pub total: u64,
    pub received: u64,
    /// in_progress | done | cancelled | failed
    pub state: String,
    pub started: u64,
    /// A program waiting for "Keep this file?" in Seek's list.
    pub check: bool,
    /// The tab it came from, which must stay loaded until it's done (0: unknown).
    #[serde(skip)]
    pub tab: u64,
    /// From a private tab: in the list until Seek closes, never written down.
    #[serde(skip)]
    pub private: bool,
}

static LIST: OnceLock<Mutex<Vec<Download>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Download>> {
    LIST.get_or_init(|| {
        let mut v: Vec<Download> = crate::store::load(FILE);
        // Anything still "in progress" from last time was cut off.
        for d in v.iter_mut().filter(|d| d.state == "in_progress") {
            d.state = "failed".into();
        }
        Mutex::new(v)
    })
}

fn name_of(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

/// A file name a site suggests, made safe: no folders, no hidden files.
#[cfg(not(windows))]
pub fn safe_name(suggested: &str) -> String {
    let name: String = suggested.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|c| !c.is_control()).collect();
    let mut name = name.trim().trim_start_matches('.').to_string();
    // Linux and the Mac allow 255 bytes; the ending matters more than the middle.
    if name.len() > 200 {
        let ext = name.rfind('.').map(|i| name[i..].to_string()).filter(|e| e.len() <= 20).unwrap_or_default();
        let mut cut = 200 - ext.len();
        while !name.is_char_boundary(cut) {
            cut -= 1;
        }
        name = format!("{}{ext}", &name[..cut]);
    }
    if name.is_empty() { "download".into() } else { name }
}

/// "file.zip", or "file (1).zip" when there is one already.
#[cfg(not(windows))]
pub fn free_name(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let (stem, ext) = match name.rfind('.') {
        // "x.tar.gz" stays together.
        Some(i) if i > 0 => name.split_at(name[..i].strip_suffix(".tar").map_or(i, str::len)),
        _ => (name, ""),
    };
    let running: Vec<String> = list().into_iter().filter(|d| d.state == "in_progress").map(|d| d.file).collect();
    let taken = |p: &std::path::Path| p.exists() || running.iter().any(|r| std::path::Path::new(r) == p);
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    (1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !taken(p)).unwrap_or(first)
}

#[cfg(all(test, not(windows)))]
mod tests {
    #[test]
    fn names() {
        use super::*;
        assert_eq!(safe_name("../../.bashrc"), "bashrc");
        assert_eq!(safe_name("C:\\x\\a.exe"), "a.exe");
        assert_eq!(safe_name("/"), "download");
        let long = safe_name(&format!("{}.pdf", "\u{e9}".repeat(300)));
        assert!(long.len() <= 200 && long.ends_with(".pdf"));
        let dir = std::env::temp_dir().join(format!("seek-names-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_name(&dir, "a.tar.gz"), dir.join("a.tar.gz"));
        std::fs::write(dir.join("a.tar.gz"), "").unwrap();
        assert_eq!(free_name(&dir, "a.tar.gz"), dir.join("a (1).tar.gz"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keep_counts_for_one_program_only() {
        let one = |asked: &str, running: &[&str]| super::renamed(asked, running.iter().copied());
        assert_eq!(one("setup.exe", &["Other.exe", "Setup (1).exe"]), Some(1));
        assert_eq!(one("setup.exe", &["other.exe"]), None);
        assert_eq!(one("setup.exe", &["setup (1).msi", "setup-evil.exe"]), None);
        assert_eq!(one("setup.exe", &["setup (1).exe", "setup (2).exe"]), None);
    }
}

fn save(v: &[Download]) {
    let done: Vec<&Download> = v.iter().filter(|d| d.state != "in_progress" && !d.private).collect();
    crate::store::save(FILE, &done);
}

pub fn add(url: String, file: String, total: u64, private: bool) -> u64 {
    let mut v = cell().lock().unwrap();
    let id = v.iter().map(|d| d.id).max().unwrap_or(0) + 1;
    v.insert(0, Download { id, name: name_of(&file), url, file, total, received: 0, state: "in_progress".into(), started: crate::history::now(), check: false, tab: 0, private });
    v.truncate(300);
    id
}

pub fn update(id: u64, f: impl FnOnce(&mut Download)) {
    let mut v = cell().lock().unwrap();
    if let Some(d) = v.iter_mut().find(|d| d.id == id) {
        let was = d.state.clone();
        f(d);
        d.name = name_of(&d.file);
        if d.state != was {
            save(&v);
        }
    }
}

pub fn list() -> Vec<Download> {
    cell().lock().unwrap().clone()
}

pub fn get(id: u64) -> Option<Download> {
    cell().lock().unwrap().iter().find(|d| d.id == id).cloned()
}

/// Which of these running downloads the file `asked` (lower-case) must be when
/// it isn't listed under that name: the same name with something after it
/// ("setup (1).exe"), and only if there is just one.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn renamed<'a>(asked: &str, running: impl Iterator<Item = &'a str>) -> Option<usize> {
    let parts = |f: &str| name_of(f).to_lowercase().rsplit_once('.').map(|(s, e)| (s.to_string(), e.to_string()));
    let (stem, ext) = parts(asked)?;
    let mut fits = running.enumerate().filter(|(_, f)| parts(f).is_some_and(|(s, e)| e == ext && s.strip_prefix(&stem).is_some_and(|r| r.is_empty() || r.starts_with(" ("))));
    let first = fits.next()?.0;
    fits.next().is_none().then_some(first)
}

/// Forgets finished downloads (the files stay).
pub fn clear() {
    let mut v = cell().lock().unwrap();
    v.retain(|d| d.state == "in_progress");
    save(&v);
}

pub fn remove(id: u64) {
    let mut v = cell().lock().unwrap();
    v.retain(|d| d.id != id || d.state == "in_progress");
    save(&v);
}

/// Tells the interface (column indicator and the Downloads page).
pub fn changed<R: Runtime>(app: &AppHandle<R>) {
    let v = list();
    crate::browser::emit_all(app, "downloads", &v);
}

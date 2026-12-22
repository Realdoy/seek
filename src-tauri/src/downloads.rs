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

fn save(v: &[Download]) {
    let done: Vec<&Download> = v.iter().filter(|d| d.state != "in_progress" && !d.private).collect();
    crate::store::save(FILE, &done);
}

pub fn add(url: String, file: String, total: u64, private: bool) -> u64 {
    let mut v = cell().lock().unwrap();
    let id = v.iter().map(|d| d.id).max().unwrap_or(0) + 1;
    v.insert(0, Download { id, name: name_of(&file), url, file, total, received: 0, state: "in_progress".into(), started: crate::history::now(), check: false, private });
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

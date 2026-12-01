// Reading list ("Save for later", Ctrl+Shift+L): pages to read later, kept
// in readlist.json, newest first. Read ones stay until removed, marked read.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

const FILE: &str = "readlist.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub url: String,
    pub title: String,
    /// Seconds since 1970.
    pub added: u64,
    #[serde(default)]
    pub read: bool,
}

static LIST: OnceLock<Mutex<Vec<Item>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Item>> {
    LIST.get_or_init(|| Mutex::new(crate::store::load(FILE)))
}

pub fn all() -> Vec<Item> {
    cell().lock().unwrap().clone()
}

/// Saves a page for later (or moves it back to the top, unread). Returns false
/// for addresses that can't be read later (Seek's own pages, blank).
pub fn add(url: &str, title: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://")) {
        return false;
    }
    let mut l = cell().lock().unwrap();
    l.retain(|i| i.url != url);
    l.insert(0, Item { url: url.into(), title: if title.is_empty() { url.into() } else { title.into() }, added: crate::history::now(), read: false });
    crate::store::save(FILE, &*l);
    true
}

pub fn mark(url: &str, read: bool) {
    let mut l = cell().lock().unwrap();
    if let Some(i) = l.iter_mut().find(|i| i.url == url) {
        i.read = read;
    }
    crate::store::save(FILE, &*l);
}

pub fn remove(url: &str) {
    let mut l = cell().lock().unwrap();
    l.retain(|i| i.url != url);
    crate::store::save(FILE, &*l);
}

/// Replaces the whole list (sync from another PC).
pub fn replace(items: Vec<Item>) {
    let mut l = cell().lock().unwrap();
    *l = items;
    crate::store::save(FILE, &*l);
}

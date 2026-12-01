// Bookmarks: a flat list with a folder name each, in bookmarks.json.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

const FILE: &str = "bookmarks.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub folder: String,
}

static MARKS: OnceLock<Mutex<Vec<Bookmark>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Bookmark>> {
    MARKS.get_or_init(|| Mutex::new(crate::store::load(FILE)))
}

pub fn all() -> Vec<Bookmark> {
    cell().lock().unwrap().clone()
}

pub fn has(url: &str) -> bool {
    cell().lock().unwrap().iter().any(|b| b.url == url)
}

/// Adds the page, or removes it if it was already there. Returns whether it is bookmarked now.
pub fn toggle(url: &str, title: &str) -> bool {
    let mut m = cell().lock().unwrap();
    let now = if let Some(i) = m.iter().position(|b| b.url == url) {
        m.remove(i);
        false
    } else {
        m.push(Bookmark { url: url.into(), title: title.into(), folder: String::new() });
        true
    };
    crate::store::save(FILE, &*m);
    now
}

pub fn remove(url: &str) {
    let mut m = cell().lock().unwrap();
    m.retain(|b| b.url != url);
    crate::store::save(FILE, &*m);
}

/// Replaces the whole list (sync).
pub fn replace(items: Vec<Bookmark>) {
    let mut m = cell().lock().unwrap();
    *m = items;
    crate::store::save(FILE, &*m);
}

pub fn import(items: Vec<Bookmark>) -> usize {
    let mut m = cell().lock().unwrap();
    let mut n = 0;
    for b in items {
        if !m.iter().any(|x| x.url == b.url) {
            m.push(b);
            n += 1;
        }
    }
    crate::store::save(FILE, &*m);
    n
}

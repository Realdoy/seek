// Everywhere you have been, kept on this PC only. An append-only log of
// small JSON lines (one per visit or title change), folded into one entry per
// address when read, and rewritten compactly when the log grows too long.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

const FILE: &str = "history.jsonl";
const KEEP: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub count: u32,
    /// Seconds since 1970.
    pub last: u64,
    /// Titles written to disk since the last visit (a page can blink its title
    /// for hours).
    #[serde(skip)]
    pub retitled: u8,
}

#[derive(Default)]
struct History {
    by_url: HashMap<String, Visit>,
    lines: usize,
}

static HISTORY: OnceLock<Mutex<History>> = OnceLock::new();

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cell() -> &'static Mutex<History> {
    HISTORY.get_or_init(|| {
        let mut h = History::default();
        if let Ok(text) = std::fs::read_to_string(crate::store::path(FILE)) {
            for line in text.lines() {
                if let Ok(v) = serde_json::from_str::<Visit>(line) {
                    h.lines += 1;
                    h.by_url.insert(v.url.clone(), v);
                }
            }
        }
        if h.lines > h.by_url.len() * 2 + 2000 {
            compact(&mut h);
        }
        Mutex::new(h)
    })
}

fn compact(h: &mut History) {
    let mut all: Vec<&Visit> = h.by_url.values().collect();
    all.sort_by(|a, b| b.last.cmp(&a.last));
    all.truncate(KEEP);
    let text: String = all
        .iter()
        .filter_map(|v| serde_json::to_string(v).ok())
        .map(|l| l + "\n")
        .collect();
    crate::store::write(&crate::store::path(FILE), text.as_bytes());
    let kept: HashMap<String, Visit> = all.into_iter().map(|v| (v.url.clone(), v.clone())).collect();
    h.lines = kept.len();
    h.by_url = kept;
}

fn append(h: &mut History, v: &Visit) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(crate::store::path(FILE)) {
        if let Ok(line) = serde_json::to_string(v) {
            let _ = writeln!(f, "{line}");
            h.lines += 1;
        }
    }
}

fn worth_keeping(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://")) && url.len() <= 8192
}

/// A page finished loading.
pub fn visit(url: &str, title: &str) {
    if !worth_keeping(url) {
        return;
    }
    let mut h = cell().lock().unwrap();
    let v = {
        let e = h.by_url.entry(url.to_string()).or_insert(Visit {
            url: url.to_string(),
            title: String::new(),
            count: 0,
            last: 0,
            retitled: 0,
        });
        e.count += 1;
        e.last = now();
        e.retitled = 0;
        if !title.is_empty() && title != url {
            e.title = title.to_string();
        }
        e.clone()
    };
    append(&mut h, &v);
}

/// The page's title arrived after it loaded.
pub fn retitle(url: &str, title: &str) {
    if !worth_keeping(url) || title.is_empty() {
        return;
    }
    let mut h = cell().lock().unwrap();
    let Some(e) = h.by_url.get_mut(url) else { return };
    if e.title == title {
        return;
    }
    e.title = title.to_string();
    if e.retitled >= 10 {
        return;
    }
    e.retitled += 1;
    let v = e.clone();
    append(&mut h, &v);
}

pub fn all() -> Vec<Visit> {
    let h = cell().lock().unwrap();
    let mut v: Vec<Visit> = h.by_url.values().cloned().collect();
    v.sort_by(|a, b| b.last.cmp(&a.last));
    v
}

/// The newest `limit` visits that `keep` accepts, newest first. Sorts
/// references only and copies just what is returned (the whole history can be
/// 20,000 entries, and this runs on every key typed).
pub fn recent(limit: usize, keep: impl FnMut(&Visit) -> bool) -> Vec<Visit> {
    top(limit, |a, b| b.last.cmp(&a.last), keep)
}

/// The first `limit` visits in `order` that `keep` accepts (`keep` sees them
/// in that order). Copies only what is returned.
pub fn top(limit: usize, order: impl Fn(&Visit, &Visit) -> std::cmp::Ordering, mut keep: impl FnMut(&Visit) -> bool) -> Vec<Visit> {
    let h = cell().lock().unwrap();
    let mut v: Vec<&Visit> = h.by_url.values().collect();
    v.sort_unstable_by(|a, b| order(a, b));
    v.into_iter().filter(|x| keep(x)).take(limit).cloned().collect()
}

/// Looks at every visit in place, without copying the history.
pub fn for_each(mut f: impl FnMut(&Visit)) {
    let h = cell().lock().unwrap();
    for v in h.by_url.values() {
        f(v);
    }
}

pub fn remove(url: &str) {
    let mut h = cell().lock().unwrap();
    h.by_url.remove(url);
    compact(&mut h);
}

pub fn clear() {
    let mut h = cell().lock().unwrap();
    h.by_url.clear();
    compact(&mut h);
}

/// Visits brought in from another browser. Counts and dates merge with ours.
pub fn import(visits: Vec<Visit>) -> usize {
    let mut h = cell().lock().unwrap();
    let mut n = 0;
    let mut changed = false;
    for v in visits.into_iter().filter(|v| worth_keeping(&v.url)) {
        n += 1;
        match h.by_url.get_mut(&v.url) {
            Some(e) => {
                changed |= v.count > e.count || v.last > e.last || (e.title.is_empty() && !v.title.is_empty());
                e.count = e.count.max(v.count);
                e.last = e.last.max(v.last);
                if e.title.is_empty() {
                    e.title = v.title;
                }
            }
            None => {
                changed = true;
                h.by_url.insert(v.url.clone(), v);
            }
        }
    }
    // Sync calls this every minute, mostly with nothing new: no need to write.
    if changed {
        compact(&mut h);
    }
    n
}

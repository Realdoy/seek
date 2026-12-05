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
    url.starts_with("http://") || url.starts_with("https://")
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
        });
        e.count += 1;
        e.last = now();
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
    let v = e.clone();
    append(&mut h, &v);
}

pub fn all() -> Vec<Visit> {
    let h = cell().lock().unwrap();
    let mut v: Vec<Visit> = h.by_url.values().cloned().collect();
    v.sort_by(|a, b| b.last.cmp(&a.last));
    v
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
    for v in visits.into_iter().filter(|v| worth_keeping(&v.url)) {
        n += 1;
        match h.by_url.get_mut(&v.url) {
            Some(e) => {
                e.count = e.count.max(v.count);
                e.last = e.last.max(v.last);
                if e.title.is_empty() {
                    e.title = v.title;
                }
            }
            None => {
                h.by_url.insert(v.url.clone(), v);
            }
        }
    }
    compact(&mut h);
    n
}

/// Places whose title or address `score` likes, with its score (best first),
/// without copying the whole history (it can hold 20,000 places).
pub fn matching(score: impl Fn(&Visit) -> Option<f64>) -> Vec<(f64, Visit)> {
    let h = cell().lock().unwrap();
    let mut out: Vec<(f64, Visit)> = h.by_url.values().filter_map(|v| score(v).map(|s| (s, v.clone()))).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out
}

/// "https://www.youtube.com/watch" -> "youtube.com/watch".
fn bare(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// How much a place counts for completing the address: often and lately.
fn weight(count: u32, last: u64, now: u64) -> f64 {
    let days = now.saturating_sub(last) as f64 / 86_400.0;
    (count.min(500) as f64) / (1.0 + days / 14.0) + if days < 1.0 { 2.0 } else { 0.0 }
}

/// What to add after the typed text so the field shows the site you most
/// likely mean: "y" -> "outube.com", "che" -> "ss.com". Without a slash
/// whole sites are offered (visits to all their pages count together);
/// with one, addresses you've been to. Bookmarks count as a few visits.
/// None when nothing you've been to starts that way.
pub fn complete(typed: &str, bookmarks: &[String]) -> Option<String> {
    if typed.is_empty() || typed.contains(char::is_whitespace) {
        return None;
    }
    let lower = typed.to_lowercase();
    let t = bare(&lower);
    // A scheme half typed ("htt", "https:/") isn't a site yet.
    if t.is_empty() || (lower.len() >= 3 && "https://".starts_with(&lower)) {
        return None;
    }
    let paths = t.contains('/');
    let key_of = |url: &str| -> String {
        let b = bare(url);
        if paths {
            let b = b.split('#').next().unwrap_or(b);
            b.strip_suffix('/').unwrap_or(b).to_string()
        } else {
            let host = b.split(['/', '?', '#']).next().unwrap_or(b);
            host.rsplit('@').next().unwrap_or(host).to_ascii_lowercase()
        }
    };
    let fits = |key: &str| key.len() > t.len() && key.is_char_boundary(t.len()) && key.to_lowercase().starts_with(t);
    let now = now();
    let mut scores: HashMap<String, f64> = HashMap::new();
    {
        let h = cell().lock().unwrap();
        for v in h.by_url.values() {
            let key = key_of(&v.url);
            if fits(&key) {
                *scores.entry(key).or_default() += weight(v.count, v.last, now);
            }
        }
    }
    for url in bookmarks.iter().filter(|u| worth_keeping(u)) {
        let key = key_of(url);
        if fits(&key) {
            *scores.entry(key).or_default() += 3.0;
        }
    }
    let best = scores
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.len().cmp(&a.0.len())))?
        .0;
    Some(best[t.len()..].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(visits: &[(&str, u32, u64)]) {
        let mut h = cell().lock().unwrap();
        h.by_url.clear();
        for (url, count, days_ago) in visits {
            let v = Visit { url: url.to_string(), title: String::new(), count: *count, last: now() - days_ago * 86_400 };
            h.by_url.insert(v.url.clone(), v);
        }
    }

    #[test]
    fn completes_sites_and_addresses() {
        crate::store::init(std::env::temp_dir().join("seek-history-test"));
        fill(&[
            ("https://www.youtube.com/watch?v=1", 5, 0),
            ("https://www.youtube.com/", 3, 1),
            ("https://yahoo.com/", 20, 200),
            ("https://www.chess.com/play", 4, 2),
            ("https://chatgpt.com/", 1, 30),
            ("https://github.com/tauri-apps/tauri", 2, 3),
        ]);
        let none: Vec<String> = vec![];
        assert_eq!(complete("y", &none).as_deref(), Some("outube.com"));
        assert_eq!(complete("Y", &none).as_deref(), Some("outube.com"));
        assert_eq!(complete("che", &none).as_deref(), Some("ss.com"));
        assert_eq!(complete("www.che", &none).as_deref(), Some("ss.com"));
        assert_eq!(complete("https://you", &none).as_deref(), Some("tube.com"));
        assert_eq!(complete("github.com/t", &none).as_deref(), Some("auri-apps/tauri"));
        assert_eq!(complete("youtube.com", &none), None);
        assert_eq!(complete("zz", &none), None);
        assert_eq!(complete("htt", &none), None);
        assert_eq!(complete("y t", &none), None);
        // A bookmark counts too.
        assert_eq!(complete("rus", &["https://www.rust-lang.org/".to_string()]).as_deref(), Some("t-lang.org"));
    }
}

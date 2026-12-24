// "What's new": after an update Seek says what changed, on every system.
// The texts are docs/release-notes-<version>.md, built in (build.rs). A version
// without one fails the test below, and release.ps1 refuses to publish it.
// The last version whose news you closed is in news-seen.txt, one for all
// profiles, so you read it once. Not in the settings: those are synced, and
// another computer may still have an older Seek.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Runtime};

const ALL: &str = include_str!(concat!(env!("OUT_DIR"), "/news.json"));

type Version = [u32; 3];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct News {
    version: String,
    text: String,
}

/// The news not closed yet, newest first.
static FRESH: Mutex<Vec<News>> = Mutex::new(Vec::new());

fn version(s: &str) -> Option<Version> {
    let mut n = s.trim().split('.').map(|p| p.parse().ok());
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}

/// What came after `seen`, up to `now`, newest first. Nothing remembered (an
/// update from a Seek that didn't know this): only what `now` brought.
fn since(seen: Option<Version>, now: Version) -> Vec<News> {
    let all: BTreeMap<String, String> = serde_json::from_str(ALL).unwrap_or_default();
    let mut list: Vec<(Version, News)> = all
        .into_iter()
        .filter_map(|(v, text)| Some((version(&v)?, News { version: v, text })))
        .filter(|(v, _)| *v <= now && seen.map_or(*v == now, |s| *v > s))
        .collect();
    list.sort_by_key(|(v, _)| std::cmp::Reverse(*v));
    list.into_iter().map(|(_, n)| n).collect()
}

fn file() -> PathBuf {
    crate::profiles::root().unwrap_or_else(|| crate::store::path("")).join("news-seen.txt")
}

fn remember(file: &Path, now: &str) {
    crate::store::write(file, now.as_bytes());
}

/// At start, before the welcome tour can be finished: is there news to show?
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let now = app.package_info().version.to_string();
    let Some(v) = version(&now) else { return };
    let file = file();
    let seen = std::fs::read_to_string(&file).ok().and_then(|s| version(&s));
    // A new Seek has no "new": everything is. Test copies stay quiet, too.
    let first = matches!(crate::settings::get().onboarding_done.as_str(), "" | "0") || crate::bench::data_dir().is_some();
    if seen.is_none() && first {
        return remember(&file, &now);
    }
    *FRESH.lock().unwrap() = since(seen, v);
}

pub fn fresh() -> Vec<News> {
    FRESH.lock().unwrap().clone()
}

/// What this version brought, for Settings › About.
pub fn current<R: Runtime>(app: &AppHandle<R>) -> Option<News> {
    since(None, version(&app.package_info().version.to_string())?).pop()
}

/// The card was closed: not again, here or in the other windows.
pub fn seen<R: Runtime>(app: &AppHandle<R>) {
    FRESH.lock().unwrap().clear();
    remember(&file(), &app.package_info().version.to_string());
    crate::browser::emit_all(app, "news-seen", ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_version_says_whats_new() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        for now in [conf["version"].as_str().unwrap(), env!("CARGO_PKG_VERSION")] {
            let n = since(None, version(now).unwrap());
            assert!(n.len() == 1 && n[0].text.contains("\n- "), "write docs/release-notes-{now}.md, with a line \"- ...\" for each thing that is new");
        }
    }

    #[test]
    fn skipped_versions_are_told_too() {
        let v = |n: Vec<News>| n.into_iter().map(|n| n.version).collect::<Vec<_>>();
        assert_eq!(v(since(Some([2, 2, 1]), [2, 2, 3])), ["2.2.3", "2.2.2"]);
        assert_eq!(v(since(None, [2, 2, 3])), ["2.2.3"]);
        assert!(since(Some([2, 2, 3]), [2, 2, 3]).is_empty());
        assert!(since(Some([2, 2, 4]), [2, 2, 3]).is_empty(), "an older Seek again: nothing is new");
        assert_eq!(version("2.10.0\n"), Some([2, 10, 0]));
        assert_eq!(version("2.2"), None);
        assert_eq!(version("2.2.3.4"), None);
    }
}

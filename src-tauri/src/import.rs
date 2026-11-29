// Bringing bookmarks and history over from another browser on this PC:
// Chrome, Edge, Brave, Vivaldi, Opera and Firefox. Their files are copied
// first, so it works while that browser is open, and nothing leaves the PC.
//
// Passwords can't come this way: Chrome and Edge lock them to themselves.
// Seek's own password saving (WebView2's) fills in as you sign in again.

use crate::bookmarks::Bookmark;
use crate::history::Visit;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub id: String,
    pub browser: String,
    pub profile: String,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub firefox: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub bookmarks: usize,
    pub history: usize,
    pub errors: Vec<String>,
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// Every browser profile found on this PC.
pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    let local = env_dir("LOCALAPPDATA");
    let roaming = env_dir("APPDATA");
    let chromium: [(&str, Option<PathBuf>); 5] = [
        ("Chrome", local.as_ref().map(|d| d.join("Google/Chrome/User Data"))),
        ("Edge", local.as_ref().map(|d| d.join("Microsoft/Edge/User Data"))),
        ("Brave", local.as_ref().map(|d| d.join("BraveSoftware/Brave-Browser/User Data"))),
        ("Vivaldi", local.as_ref().map(|d| d.join("Vivaldi/User Data"))),
        ("Opera", roaming.as_ref().map(|d| d.join("Opera Software"))),
    ];
    for (browser, root) in chromium {
        let Some(root) = root else { continue };
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        for e in entries.flatten() {
            let dir = e.path();
            if !(dir.join("Bookmarks").exists() || dir.join("History").exists()) {
                continue;
            }
            let folder = e.file_name().to_string_lossy().to_string();
            let profile = profile_name(&root, &folder).unwrap_or_else(|| folder.clone());
            out.push(Source {
                id: format!("{browser}:{folder}"),
                browser: browser.into(),
                profile,
                dir,
                firefox: false,
            });
        }
    }
    if let Some(root) = roaming.map(|d| d.join("Mozilla/Firefox/Profiles")) {
        if let Ok(entries) = std::fs::read_dir(&root) {
            for e in entries.flatten() {
                let dir = e.path();
                if dir.join("places.sqlite").exists() {
                    let folder = e.file_name().to_string_lossy().to_string();
                    let profile = folder.split_once('.').map(|(_, n)| n.to_string()).unwrap_or(folder.clone());
                    out.push(Source { id: format!("Firefox:{folder}"), browser: "Firefox".into(), profile, dir, firefox: true });
                }
            }
        }
    }
    out
}

/// The name a Chromium browser shows for a profile folder ("Default" -> "Person 1").
fn profile_name(root: &Path, folder: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join("Local State")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v["profile"]["info_cache"][folder]["name"].as_str().map(String::from)
}

pub fn import(ids: &[String]) -> Report {
    let mut report = Report::default();
    for src in sources().into_iter().filter(|s| ids.contains(&s.id)) {
        let label = format!("{} ({})", src.browser, src.profile);
        let result = if src.firefox { firefox(&src, &label) } else { chromium(&src, &label) };
        match result {
            Ok((b, h)) => {
                report.bookmarks += crate::bookmarks::import(b);
                report.history += crate::history::import(h);
            }
            Err(e) => report.errors.push(format!("{label}: {e}")),
        }
    }
    report
}

type Found = (Vec<Bookmark>, Vec<Visit>);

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
        let conn = rusqlite::Connection::open(&copy).map_err(|e| e.to_string())?;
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
                    last: (t / 1_000_000 - 11_644_473_600).max(0) as u64,
                })
            })
            .map_err(|e| e.to_string())?;
        visits.extend(rows.flatten());
        drop(stmt);
        drop(conn);
        let _ = std::fs::remove_file(copy);
    }
    #[cfg(not(feature = "import-history"))]
    let _ = (history, label);
    Ok((marks, visits))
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
    let conn = rusqlite::Connection::open(&copy).map_err(|e| e.to_string())?;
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
                    last: (r.get::<_, i64>(3)? / 1_000_000).max(0) as u64,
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
    let _ = std::fs::remove_file(copy);
    Ok((marks, visits))
}

/// A private copy of a database another browser may have open.
#[cfg(feature = "import-history")]
fn copy_db(path: &Path) -> Result<PathBuf, String> {
    let copy = std::env::temp_dir().join(format!("seek-import-{}.sqlite", crate::history::now()));
    std::fs::copy(path, &copy).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Ok(copy)
}

// Shortcut tiles on the new-tab screen, like Chrome's. Your own list once you
// add, edit or import one; until then, the sites you visit most.

use serde::{Deserialize, Serialize};

const FILE: &str = "shortcuts.json";
pub const MAX: usize = 20;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Shortcut {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    /// None: show most visited.
    custom: Option<Vec<Shortcut>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tiles {
    pub custom: bool,
    pub list: Vec<Shortcut>,
}

pub fn get() -> Tiles {
    let saved: Saved = crate::store::load(FILE);
    match saved.custom {
        Some(list) => Tiles { custom: true, list },
        None => Tiles { custom: false, list: most_visited(8) },
    }
}

/// Replaces the list (None goes back to most visited).
pub fn set(list: Option<Vec<Shortcut>>) -> Tiles {
    let custom = list.map(|l| {
        l.into_iter()
            .filter(|s| !s.url.trim().is_empty())
            .map(|s| {
                let url = crate::omnibox::resolve_now(&s.url);
                let title = if s.title.trim().is_empty() { crate::sites::host_of(&url) } else { s.title.trim().to_string() };
                Shortcut { title, url }
            })
            .take(MAX)
            .collect()
    });
    crate::store::save(FILE, &Saved { custom });
    get()
}

fn most_visited(n: usize) -> Vec<Shortcut> {
    let mut visits = crate::history::all();
    visits.sort_by(|a, b| b.count.cmp(&a.count).then(b.last.cmp(&a.last)));
    let mut seen = std::collections::HashSet::new();
    visits
        .into_iter()
        .filter(|v| v.url.starts_with("http"))
        .filter(|v| seen.insert(crate::sites::host_of(&v.url)))
        .take(n)
        .map(|v| {
            let host = crate::sites::host_of(&v.url);
            let url = v.url.split(['?', '#']).next().unwrap_or(&v.url).to_string();
            let title = if v.title.is_empty() { host } else { v.title };
            Shortcut { title, url }
        })
        .collect()
}

/// Chrome's own shortcuts ("custom_links" in its Preferences file), added
/// after yours. Returns how many were new.
pub fn import_chrome() -> Result<usize, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("No local app data folder.")?;
    let root = std::path::PathBuf::from(local).join("Google/Chrome/User Data");
    let mut found = vec![];
    let mut profiles = vec![root.join("Default")];
    if let Ok(dir) = std::fs::read_dir(&root) {
        profiles.extend(dir.flatten().map(|e| e.path()).filter(|p| p.file_name().map_or(false, |n| n.to_string_lossy().starts_with("Profile "))));
    }
    for p in profiles {
        let Ok(bytes) = std::fs::read(p.join("Preferences")) else { continue };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue };
        if let Some(list) = v["custom_links"]["list"].as_array() {
            for item in list {
                let (Some(url), title) = (item["url"].as_str(), item["title"].as_str().unwrap_or("")) else { continue };
                found.push(Shortcut { title: title.to_string(), url: url.to_string() });
            }
            if !found.is_empty() {
                break;
            }
        }
    }
    if found.is_empty() {
        return Err("Chrome has no shortcuts of its own saved.".into());
    }
    let mut list = get().custom.then(|| get().list).unwrap_or_default();
    let before = list.len();
    for s in found {
        if !list.iter().any(|x| x.url == s.url) {
            list.push(s);
        }
    }
    let added = list.len() - before;
    set(Some(list));
    Ok(added)
}

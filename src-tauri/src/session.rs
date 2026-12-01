// What was open last time: spaces, and per tab its address, title, icon,
// pin and space. Private tabs are never written. Saved a moment after each
// change, so a burst of changes is one write.

use crate::tab::{Group, Space, Tab};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

const FILE: &str = "session.json";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub spaces: Vec<Space>,
    pub active_space: u64,
    pub tabs: Vec<SavedTab>,
    /// Seek windows besides the main one (a tab's `window` is 1 for the first).
    pub windows: Vec<SavedWindow>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedWindow {
    pub active_space: u64,
    pub active: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedTab {
    pub id: u64,
    pub space: u64,
    pub url: String,
    pub title: String,
    pub favicon: String,
    pub pinned: bool,
    pub last_seen: u64,
    /// 0: the main window; n: the nth of `Session::windows`.
    pub window: usize,
    pub group: Option<u64>,
}

impl Default for SavedTab {
    fn default() -> Self {
        SavedTab { id: 0, space: 0, url: String::new(), title: String::new(), favicon: String::new(), pinned: false, last_seen: 0, window: 0, group: None }
    }
}

pub fn load() -> Session {
    crate::store::load(FILE)
}

static PENDING: AtomicBool = AtomicBool::new(false);

/// Asks for a save; several asks within half a second become one write.
pub fn save_soon(snapshot: impl FnOnce() -> Session + Send + 'static) {
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        PENDING.store(false, Ordering::SeqCst);
        crate::store::save(FILE, &snapshot());
    });
}

/// `windows`: the other windows' labels with their space and tab in front.
pub fn build(spaces: &[Space], active_space: u64, tabs: &[Tab], windows: &[(String, u64, Option<u64>)], groups: &[Group]) -> Session {
    let index = |t: &Tab| t.window.as_ref().and_then(|w| windows.iter().position(|(l, _, _)| l == w)).map_or(0, |i| i + 1);
    Session {
        spaces: spaces.to_vec(),
        active_space,
        windows: windows.iter().map(|(_, s, a)| SavedWindow { active_space: *s, active: *a }).collect(),
        groups: groups.to_vec(),
        tabs: tabs
            .iter()
            .filter(|t| !t.private)
            .map(|t| SavedTab {
                id: t.id,
                space: t.space,
                url: t.url.clone(),
                title: t.title.clone(),
                favicon: t.favicon.clone(),
                pinned: t.pinned,
                last_seen: t.last_seen,
                window: index(t),
                group: t.group,
            })
            .collect(),
    }
}

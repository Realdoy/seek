// What was open last time: spaces, and per tab its address, title, icon,
// pin and space. Private tabs are never written. Saved a moment after each
// change, so a burst of changes is one write.

use crate::tab::{Group, Space, Tab};
use crate::winplace::{self, WinPlace};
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
    /// Where the main window was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<WinPlace>,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedWindow {
    pub active_space: u64,
    pub active: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<WinPlace>,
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
    /// The page a pin goes back to when it's closed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub home: String,
    pub last_seen: u64,
    /// 0: the main window; n: the nth of `Session::windows`.
    pub window: usize,
    pub group: Option<u64>,
    /// Where you were in its video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video: Option<crate::tab::Place>,
    /// Its own volume, if you turned it down.
    #[serde(skip_serializing_if = "full")]
    pub volume: f64,
}

fn full(volume: &f64) -> bool {
    *volume == 1.0
}

impl Default for SavedTab {
    fn default() -> Self {
        SavedTab { id: 0, space: 0, url: String::new(), title: String::new(), favicon: String::new(), pinned: false, home: String::new(), last_seen: 0, window: 0, group: None, video: None, volume: 1.0 }
    }
}

pub fn load() -> Session {
    let mut session = crate::store::load(FILE);
    consolidate_agents(&mut session);
    session
}

// Repair repeated agent spaces before window and tab IDs are restored.
// A personal space may have exactly the same title. Never use titles as IDs.
fn consolidate_agents(session: &mut Session) {
    use std::collections::HashMap;
    let mut first = HashMap::new();
    let mut moved = HashMap::new();
    session.spaces.retain_mut(|s| {
        if s.separate || s.agent.trim().is_empty() {
            return true;
        }
        let key = s.agent.trim().to_ascii_lowercase();
        let canonical = match key.as_str() {
            "claude" | "claude desktop" | "claude-desktop" => "Claude",
            "claude code" | "claude-code" => "Claude Code",
            "codex" => "Codex",
            _ => s.agent.trim(),
        };
        s.agent = canonical.to_owned();
        let id = *first.entry(s.agent.to_ascii_lowercase()).or_insert(s.id);
        if id == s.id {
            return true;
        }
        moved.insert(s.id, (id, s.active, s.split));
        false
    });
    let redirect = |id: &mut u64| {
        if let Some(&(keep, _, _)) = moved.get(id) {
            *id = keep;
        }
    };
    if let Some(&(keep, active, split)) = moved.get(&session.active_space) {
        if let Some(space) = session.spaces.iter_mut().find(|s| s.id == keep) {
            space.active = active.or(space.active);
            space.split = split.or(space.split);
        }
    }
    redirect(&mut session.active_space);
    for w in &mut session.windows { redirect(&mut w.active_space); }
    for t in &mut session.tabs { redirect(&mut t.space); }
    for g in &mut session.groups { redirect(&mut g.space); }
}

#[cfg(test)]
#[test]
fn restores_one_space_per_agent_without_mixing_profiles() {
    let mut session = Session::default();
    for (id, agent) in [(1, "Claude"), (2, " claude "), (3, ""), (4, "Claude"), (5, "Claude Code")] {
        session.spaces.push(Space {
            id, agent: agent.into(), name: "Claude".into(), separate: id == 4,
            icon: String::new(), color: String::new(), active: Some(id), split: None,
        });
        session.tabs.push(SavedTab { id, space: id, ..Default::default() });
    }
    session.active_space = 2;
    session.windows.push(SavedWindow { active_space: 2, active: Some(2), place: None });
    session.groups.push(Group { id: 8, space: 2, name: String::new(), color: String::new(), collapsed: false, auto: false, from_pin: false });
    consolidate_agents(&mut session);
    consolidate_agents(&mut session);
    assert_eq!(session.spaces.len(), 4);
    assert_eq!(session.active_space, 1);
    assert_eq!(session.spaces[0].active, Some(2));
    assert_eq!(session.windows[0].active_space, 1);
    assert_eq!(session.groups[0].space, 1);
    assert_eq!(session.tabs.iter().map(|t| t.space).collect::<Vec<_>>(), [1,1,3,4,5]);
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
        place: winplace::of(crate::browser::MAIN),
        windows: windows.iter().map(|(l, s, a)| SavedWindow { active_space: *s, active: *a, place: winplace::of(l) }).collect(),
        // A group of private tabs only isn't written down: its name can be a site's.
        groups: groups.iter().filter(|g| tabs.iter().any(|t| t.group == Some(g.id) && !t.private)).cloned().collect(),
        tabs: tabs
            .iter()
            .filter(|t| !t.private && !t.is_start())
            .map(|t| SavedTab {
                id: t.id,
                space: t.space,
                url: t.url.clone(),
                title: t.title.clone(),
                favicon: t.favicon.clone(),
                pinned: t.pinned,
                home: t.home.clone(),
                last_seen: t.last_seen,
                window: index(t),
                group: t.group,
                video: t.video.clone(),
                volume: t.volume,
            })
            .collect(),
    }
}

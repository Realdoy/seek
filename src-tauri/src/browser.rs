// The browser: spaces, their tabs, which one is in front, and where pages go.
//
// Rule for this file: never hold the lock while touching a webview. Webview
// calls run on the main thread and may wait for it, and the main thread's
// own handlers (titles, keys, icons) take the lock too.

use crate::session::{self, Session};
use crate::tab::{self, Group, Space, State, Tab, TabView};
use crate::webview2;
use serde::Serialize;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{
    webview::PageLoadEvent,
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Webview, WebviewBuilder,
    WebviewUrl,
};

/// The strip left showing when the column (or the top bar) is tucked away;
/// hover it to peek.
pub const FOLD_STRIP: f64 = 6.0;

pub const SPACE_COLORS: &[&str] =
    &["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365"];

/// Seek's first window. Others are "win-2", "win-3" ... (Ctrl+N, or a tab
/// dragged out), each with its own column, tabs and tab in front.
pub const MAIN: &str = "main";

/// The interface webview of a Seek window.
pub fn ui_of(win: &str) -> String {
    if win == MAIN { "ui".into() } else { format!("ui-{win}") }
}

/// What each Seek window has of its own. The window you're using is "current":
/// its values live in `Browser` itself (active, active_space, covered, peek),
/// so everything that acts on "the tab in front" acts on that window. The
/// other windows' values wait here until one of them becomes current.
#[derive(Clone)]
struct WinState {
    label: String,
    active_space: u64,
    active: Option<u64>,
    pub covered: bool,
    peek: bool,
}

#[derive(Default)]
pub struct Browser {
    pub tabs: Vec<Tab>,
    pub spaces: Vec<Space>,
    pub active_space: u64,
    pub active: Option<u64>,
    next_id: u64,
    closed: Vec<(String, String, u64, Option<tab::Place>)>,
    /// The interface is showing over the page (command bar, settings).
    pub covered: bool,
    /// The folded column is out because the pointer is on it.
    peek: bool,
    /// The current window's label ("" = main).
    cur: String,
    /// The other Seek windows.
    others: Vec<WinState>,
    next_win: u64,
    /// Tab groups (each in one space).
    pub groups: Vec<Group>,
    /// The tab whose page is full screen (a video), if any.
    pub fullscreen: Option<u64>,
}

#[derive(Default)]
pub struct Shared(pub Mutex<Browser>);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub tabs: Vec<TabView>,
    pub spaces: Vec<Space>,
    pub active_space: u64,
    pub active: Option<u64>,
    pub blocked: u64,
    /// This window's label, and all Seek windows (main first).
    pub window: String,
    pub windows: Vec<String>,
    pub groups: Vec<Group>,
}

impl Browser {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// The current window's label.
    pub fn cur(&self) -> &str {
        if self.cur.is_empty() { MAIN } else { &self.cur }
    }

    /// Whether a tab is in the current window.
    fn here(&self, t: &Tab) -> bool {
        t.win() == self.cur()
    }

    /// All Seek windows, main first.
    pub fn windows(&self) -> Vec<String> {
        let mut v: Vec<String> = std::iter::once(self.cur().to_string()).chain(self.others.iter().map(|w| w.label.clone())).collect();
        let n = |l: &str| if l == MAIN { 0 } else { l.trim_start_matches("win-").parse::<u64>().unwrap_or(u64::MAX) };
        v.sort_by_key(|l| n(l));
        v
    }

    fn state_of(&self, win: &str) -> Option<WinState> {
        if win == self.cur() {
            return Some(WinState { label: win.into(), active_space: self.active_space, active: self.active, covered: self.covered, peek: self.peek });
        }
        self.others.iter().find(|w| w.label == win).cloned()
    }

    /// Makes `win` the current window. False if it isn't a Seek window or
    /// already is current.
    fn focus(&mut self, win: &str) -> bool {
        if win == self.cur() {
            return false;
        }
        let Some(i) = self.others.iter().position(|w| w.label == win) else { return false };
        let next = self.others.remove(i);
        let cur = WinState { label: self.cur().to_string(), active_space: self.active_space, active: self.active, covered: self.covered, peek: self.peek };
        self.others.push(cur);
        self.cur = if next.label == MAIN { String::new() } else { next.label.clone() };
        self.active_space = next.active_space;
        self.active = next.active;
        self.covered = next.covered;
        self.peek = next.peek;
        true
    }

    /// Sets the tab in front of any window.
    fn set_active_of(&mut self, win: &str, id: Option<u64>) {
        if win == self.cur() {
            self.active = id;
        } else if let Some(w) = self.others.iter_mut().find(|w| w.label == win) {
            w.active = id;
        }
    }

    /// Whether a window's interface is showing over its page (command bar...).
    pub fn state_of_overlay(&self, win: &str) -> bool {
        self.state_of(win).map_or(false, |w| w.covered)
    }

    /// Whether a tab is in front in some window (or beside the one in front).
    pub fn on_screen(&self, id: u64) -> bool {
        let fronts = std::iter::once(self.active).chain(self.others.iter().map(|w| w.active));
        fronts.flatten().any(|a| a == id || self.partner(a).map_or(false, |(x, y, _)| x == id || y == id))
    }

    /// What is saved for next time.
    pub fn session(&self) -> Session {
        let main = self.state_of(MAIN);
        let (space, others): (u64, Vec<(String, u64, Option<u64>)>) = (
            main.as_ref().map_or(self.active_space, |m| m.active_space),
            self.windows().iter().skip(1).filter_map(|l| self.state_of(l)).map(|w| (w.label, w.active_space, w.active)).collect(),
        );
        let mut spaces = self.spaces.clone();
        // The main window's tab in front, for its space.
        if let (Some(m), Some(a)) = (main.as_ref(), main.as_ref().and_then(|m| m.active)) {
            if let Some(s) = spaces.iter_mut().find(|s| s.id == m.active_space) {
                s.active = Some(a);
            }
        }
        // Seek opens in one of your own spaces, not an agent's you were watching.
        let space = if spaces.iter().any(|s| s.id == space && !s.agent.is_empty()) {
            spaces.iter().find(|s| s.agent.is_empty()).map_or(space, |s| s.id)
        } else {
            space
        };
        session::build(&spaces, space, &self.tabs, &others, &self.groups)
    }

    /// Groups with no tab left go away, and so does one Seek made itself
    /// once a single tab is left in it (that tab stays, on its own). One for
    /// a pin's links keeps its last tab: the pin was never in it.
    fn prune_groups(&mut self) {
        let tabs = &mut self.tabs;
        self.groups.retain(|g| {
            let left = tabs.iter().filter(|t| t.group == Some(g.id)).count();
            if g.auto && !g.from_pin && left == 1 {
                tabs.iter_mut().filter(|t| t.group == Some(g.id)).for_each(|t| t.group = None);
                return false;
            }
            left > 0
        });
    }

    /// Adds a group to a space, in the next colour. No name: "Group 2".
    fn make_group(&mut self, space: u64, name: String, auto: bool) -> u64 {
        let id = self.new_id();
        let n = self.groups.iter().filter(|g| g.space == space).count();
        let color = SPACE_COLORS[(n + 1) % SPACE_COLORS.len()].to_string();
        let name = if name.trim().is_empty() { format!("Group {}", n + 1) } else { name };
        self.groups.push(Group { id, space, name, color, collapsed: false, auto, from_pin: false });
        id
    }

    /// A tab for a link opened from `opener`: next to it, after the ones it
    /// opened before, in its group. `group`: with no group yet, the two get
    /// one, named after the site. A pin stays where it is: its links share a
    /// group of their own.
    fn add_link_tab(&mut self, opener: u64, url: String, private: bool, group: bool) -> u64 {
        let Some(src) = self.get(opener).cloned() else { return self.add(url.clone(), url, private) };
        let mut shared = src.group;
        if group && shared.is_none() && src.pinned {
            shared = Some(self.pin_group(&src));
        } else if group && shared.is_none() {
            let g = self.make_group(src.space, crate::sites::host_of(&src.url), true);
            if let Some(t) = self.get_mut(opener) {
                t.group = Some(g);
            }
            shared = Some(g);
        }
        let id = self.new_id();
        let mut tab = Tab::new(id, src.space, url.clone(), url);
        tab.private = private || src.private;
        tab.window = src.window;
        tab.group = shared;
        tab.opener = Some(opener);
        tab.back = Some(opener);
        let mut at = self.tabs.iter().position(|t| t.id == opener).map_or(self.tabs.len(), |i| i + 1);
        if src.pinned {
            // Below its group's tabs, or a new group: below all pins.
            let last = self.tabs.iter().rposition(|t| t.group.is_some() && t.group == shared);
            let pins = self.tabs.iter().rposition(|t| t.pinned && t.space == src.space);
            at = last.or(pins).map_or(at, |i| i + 1);
        }
        // Only past tabs of the same group: a group's tabs stay together.
        while at < self.tabs.len() && self.tabs[at].opener == Some(opener) && self.tabs[at].group == shared {
            at += 1;
        }
        self.tabs.insert(at, tab);
        id
    }

    /// The group for links opened from a pinned tab: the one its earlier links
    /// are in, else (after a restart) the one with its site's name, else a new one.
    fn pin_group(&mut self, pin: &Tab) -> u64 {
        let name = crate::sites::host_of(&pin.url);
        let ours = |g: &&Group| g.from_pin && g.space == pin.space;
        // Not one whose tabs were moved to another window.
        let here = |g: &&Group| self.tabs.iter().any(|t| t.group == Some(g.id) && t.window == pin.window);
        let its = |g: &&Group| self.tabs.iter().any(|t| t.group == Some(g.id) && t.opener == Some(pin.id));
        let found = self.groups.iter().filter(ours).filter(here).find(its).or_else(|| self.groups.iter().filter(ours).filter(here).find(|g| g.name == name));
        if let Some(g) = found {
            return g.id;
        }
        let id = self.make_group(pin.space, name, true);
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.from_pin = true;
        }
        id
    }

    /// Puts a tab into a group (or out of it), keeping each group's tabs
    /// together: it moves next to the group's last tab.
    fn set_group(&mut self, id: u64, group: Option<u64>) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = self.tabs.remove(i);
        let old = t.group;
        t.group = group.filter(|g| self.groups.iter().any(|x| x.id == *g && x.space == t.space));
        t.pin(t.pinned && t.group.is_none());
        // Into a group: after its last tab. Out of one: just after it.
        let after = |g: u64| self.tabs.iter().rposition(|x| x.group == Some(g)).map(|p| p + 1);
        let at = t.group.or(old).and_then(after).unwrap_or(i.min(self.tabs.len()));
        self.tabs.insert(at, t);
        self.prune_groups();
    }

    /// One tab dropped on another: it joins that tab's group, right after it.
    /// With no group yet the two get one, which goes again (like Seek's own)
    /// once a single tab is left. Not onto a pin: those are in no group.
    fn group_onto(&mut self, id: u64, onto: u64) -> bool {
        let (Some(t), Some(o)) = (self.get(id), self.get(onto).cloned()) else { return false };
        if id == onto || o.pinned || t.space != o.space || t.window != o.window {
            return false;
        }
        let g = o.group.unwrap_or_else(|| self.make_group(o.space, String::new(), true));
        if let Some(o) = self.get_mut(onto) {
            o.group = Some(g);
        }
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return false };
        let mut t = self.tabs.remove(i);
        t.pin(false);
        t.group = Some(g);
        let at = self.tabs.iter().position(|t| t.id == onto).map_or(self.tabs.len(), |i| i + 1);
        self.tabs.insert(at, t);
        self.prune_groups();
        true
    }

    fn add(&mut self, url: String, title: String, private: bool) -> u64 {
        let id = self.new_id();
        let mut tab = Tab::new(id, self.active_space, url, title);
        tab.private = private;
        tab.back = self.active;
        tab.window = (self.cur() != MAIN).then(|| self.cur().to_string());
        let at_end = crate::settings::get().new_tab_position == "end";
        let at = if at_end {
            self.tabs.len()
        } else {
            self.active
                .and_then(|a| self.tabs.iter().position(|t| t.id == a))
                .map(|i| (i + 1).max(self.tabs.iter().take_while(|t| t.pinned).count()))
                .unwrap_or(self.tabs.len())
        };
        // Opened right after a tab in a group: it joins that group. Not one
        // Seek made for a page and its links: then it goes below that group.
        let mut at = at;
        if !at_end {
            if let Some(g) = self.active.and_then(|a| self.get(a)).filter(|a| a.space == tab.space).and_then(|a| a.group) {
                if self.groups.iter().any(|x| x.id == g && x.auto) {
                    at = self.tabs.iter().rposition(|t| t.group == Some(g)).map_or(at, |i| i + 1);
                } else {
                    tab.group = Some(g);
                }
            }
        }
        self.tabs.insert(at, tab);
        id
    }

    pub fn get(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn space_mut(&mut self, id: u64) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|s| s.id == id)
    }

    /// A space's tabs in the current window.
    fn space_tabs(&self, space: u64) -> Vec<u64> {
        self.tabs.iter().filter(|t| t.space == space && self.here(t)).map(|t| t.id).collect()
    }

    /// Closes a tab: it goes, but a pin keeps its icon and only its page goes
    /// (not a private one: nothing of that stays). Returns the tab to show next.
    fn take_away(&mut self, id: u64) -> Option<u64> {
        let i = self.tabs.iter().position(|t| t.id == id)?;
        let half = self.other_half(id);
        let stays = self.tabs[i].pinned && !self.tabs[i].private;
        let t = self.tabs[i].clone();
        if stays {
            self.tabs[i].rest();
        } else {
            self.tabs.remove(i);
            self.prune_groups();
        }
        // Tabs opened from this one go back to where it came from instead (a
        // closed pin must not open again by itself).
        for x in self.tabs.iter_mut().filter(|x| x.back == Some(id)) {
            x.back = t.back.filter(|b| *b != x.id);
        }
        // A pin that was on its own page: its icon already brings that back.
        if !t.private && !t.is_start() && !(stays && self.tabs[i].url == t.url) {
            self.closed.push((t.url, t.title, t.space, t.video));
            if self.closed.len() > 50 {
                self.closed.remove(0);
            }
        }
        for s in self.spaces.iter_mut() {
            if s.split.map_or(false, |(x, y, _)| x == id || y == id) {
                s.split = None;
            }
            if s.active == Some(id) {
                s.active = None;
            }
        }
        if self.active != Some(id) {
            return half;
        }
        self.active = None;
        if half.is_some() {
            return half;
        }
        // Back to the tab it was opened from, if that is still in this column.
        if let Some(from) = t.back.and_then(|b| self.get(b)).filter(|f| f.id != id && f.space == t.space && self.here(f)) {
            return Some(from.id);
        }
        // Else the neighbour below in the same space takes its place, or the one
        // above. Never a closed pin: that would open it again.
        let same: Vec<usize> = (0..self.tabs.len()).filter(|&j| self.tabs[j].space == t.space && self.here(&self.tabs[j]) && !self.tabs[j].only_icon()).collect();
        same.iter().find(|&&j| j >= i).or_else(|| same.last()).map(|&j| self.tabs[j].id)
    }

    /// The other half, when `id` is on screen in a split: closing or moving
    /// `id` away leaves that one with the whole space.
    fn other_half(&self, id: u64) -> Option<u64> {
        let (x, y, _) = self.partner(id).filter(|_| self.on_screen(id))?;
        Some(if x == id { y } else { x })
    }

    /// The tab shown beside `id` in a split, if any (both in one window).
    fn partner(&self, id: u64) -> Option<(u64, u64, f64)> {
        let t = self.get(id)?;
        let s = self.spaces.iter().find(|s| s.id == t.space)?;
        s.split.filter(|(a, b, _)| {
            (*a == id || *b == id) && self.get(*a).zip(self.get(*b)).map_or(false, |(x, y)| x.win() == y.win())
        })
    }

    fn snapshot(&self) -> Snapshot {
        self.snapshot_for(&self.cur().to_string())
    }

    /// What one window's column shows: its own tabs only.
    fn snapshot_for(&self, win: &str) -> Snapshot {
        let st = self.state_of(win);
        Snapshot {
            tabs: self.tabs.iter().filter(|t| t.win() == win).map(TabView::from).collect(),
            spaces: self.spaces.clone(),
            active_space: st.as_ref().map_or(self.active_space, |s| s.active_space),
            active: st.and_then(|s| s.active),
            blocked: crate::shield::blocked_count(),
            window: win.to_string(),
            windows: self.windows(),
            groups: self.groups.clone(),
        }
    }
}

fn shared<R: Runtime>(app: &AppHandle<R>) -> &Shared {
    app.state::<Shared>().inner()
}

pub fn with<R: Runtime, T>(app: &AppHandle<R>, f: impl FnOnce(&mut Browser) -> T) -> T {
    f(&mut shared(app).0.lock().unwrap())
}

pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Snapshot {
    with(app, |b| b.snapshot())
}

/// One window's snapshot (the interface asks for its own).
pub fn snapshot_for<R: Runtime>(app: &AppHandle<R>, win: &str) -> Snapshot {
    with(app, |b| b.snapshot_for(win))
}

/// Tells the interfaces what changed and saves the session soon.
pub fn changed<R: Runtime>(app: &AppHandle<R>) {
    // What was allowed "once", or in private tabs, goes with its tabs.
    let gone = crate::permissions::keep_tabs(|| {
        let mut open: Vec<_> = with(app, |b| b.tabs.iter().map(|t| (t.id, t.private)).collect());
        if crate::assistant::is_open(app) {
            open.push((crate::assistant::ID, false));
        }
        open
    });
    webview2::drop_permissions(app, gone);
    #[cfg(windows)]
    crate::boxes::keep(app);
    // One at a time, so an older state never lands after a newer one. If another
    // thread is at it, it goes round once more and sends this change too (never
    // wait here: that could be this same thread, further up).
    use std::sync::atomic::{AtomicBool, Ordering};
    static NEWS: AtomicBool = AtomicBool::new(false);
    static SENT: Mutex<Sent> = Mutex::new(Sent { states: Vec::new(), titles: Vec::new() });
    NEWS.store(true, Ordering::SeqCst);
    while NEWS.load(Ordering::SeqCst) {
        let Ok(mut sent) = SENT.try_lock() else { break };
        while NEWS.swap(false, Ordering::SeqCst) {
            send_state(app, &mut sent);
        }
    }
    #[cfg(target_os = "macos")]
    crate::macext::tabs_changed();
    let app = app.clone();
    session::save_soon(move || with(&app, |b| b.session()));
}

/// What the interfaces and window titles show now.
struct Sent {
    /// webview -> its last state, as a hash.
    states: Vec<(String, u64)>,
    titles: Vec<(String, String)>,
}

impl Sent {
    /// True if `label` doesn't show this state yet (and from now on it does).
    fn news(&mut self, label: &str, json: &str) -> bool {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        json.hash(&mut h);
        let now = (label.to_string(), h.finish());
        if self.states.contains(&now) {
            return false;
        }
        self.states.retain(|(l, _)| l != label);
        self.states.push(now);
        true
    }
}

/// Sends the interfaces their state, but only to those that are there and don't
/// have exactly this one already: many changes (a page's icon found again, a
/// tab going to sleep in another window) are none to them.
fn send_state<R: Runtime>(app: &AppHandle<R>, sent: &mut Sent) {
    let (cur, all): (Snapshot, Vec<Snapshot>) = with(app, |b| (b.snapshot(), b.windows().iter().map(|w| b.snapshot_for(w)).collect()));
    let mut send = |snap: &Snapshot, labels: &[String]| {
        let there: Vec<&String> = labels.iter().filter(|l| app.get_webview(l).is_some()).collect();
        // One that closed starts over: a new one by its name knows nothing.
        sent.states.retain(|(l, _)| !labels.contains(l) || there.contains(&l));
        if there.is_empty() {
            return;
        }
        let Ok(json) = serde_json::value::to_raw_value(snap) else { return };
        for l in there {
            if sent.news(l, json.get()) {
                let _ = app.emit_to(l.as_str(), "tabs", json.clone());
            }
        }
    };
    send(&cur, &["settings".into()]);
    for snap in &all {
        send(snap, &[crate::island::dock_label(&snap.window), ui_of(&snap.window)]);
    }
    // Each window's title (taskbar, Alt+Tab) is its tab in front.
    for snap in &all {
        let front = snap.active.and_then(|a| snap.tabs.iter().find(|t| t.id == a)).map(|t| t.title.clone()).unwrap_or_default();
        let title = if front.is_empty() { "Seek".to_string() } else { format!("{front} - Seek") };
        if sent.titles.iter().any(|(w, t)| *w == snap.window && *t == title) {
            continue;
        }
        sent.titles.retain(|(w, _)| *w != snap.window);
        sent.titles.push((snap.window.clone(), title.clone()));
        if let Some(w) = app.get_window(&snap.window) {
            let _ = w.set_title(&title);
        }
    }
}

/// Sends an event to every window's interface and the Settings window.
pub fn emit_all<R: Runtime, S: Serialize + Clone>(app: &AppHandle<R>, event: &str, payload: S) {
    for w in with(app, |b| b.windows()) {
        let _ = app.emit_to(ui_of(&w).as_str(), event, payload.clone());
        let _ = app.emit_to(crate::island::dock_label(&w).as_str(), event, payload.clone());
    }
    let _ = app.emit_to("settings", event, payload);
}

/// Sends an event to the current window's interface.
pub fn emit_here<R: Runtime, S: Serialize + Clone>(app: &AppHandle<R>, event: &str, payload: S) {
    let ui = ui_of(&with(app, |b| b.cur().to_string()));
    let _ = app.emit_to(ui.as_str(), event, payload);
}

/// Sends an event to the interface of the window a tab is in.
/// Whose logins a tab uses: "" for the shared ones, or its space's id when the
/// space has separate logins; and whether it's private.
pub fn logins_of<R: Runtime>(app: &AppHandle<R>, id: u64) -> (String, bool) {
    if id == crate::assistant::ID {
        return (crate::assistant::space(app), false);
    }
    with(app, |b| {
        let Some(t) = b.get(id) else { return (String::new(), false) };
        let own = b.spaces.iter().find(|s| s.id == t.space).filter(|s| s.separate && !t.private);
        (own.map(|s| s.id.to_string()).unwrap_or_default(), t.private)
    })
}

pub fn emit_tab<R: Runtime, S: Serialize + Clone>(app: &AppHandle<R>, id: u64, event: &str, payload: S) {
    let ui = ui_of(&with(app, |b| b.get(id).map_or(MAIN.to_string(), |t| t.win().to_string())));
    let _ = app.emit_to(ui.as_str(), event, payload);
}

/// The window you're now using becomes current (focus, a click in its
/// column, a key in its page).
pub fn focus_window<R: Runtime>(app: &AppHandle<R>, win: &str) {
    with(app, |b| b.focus(win));
}

/// The window a tab lives in becomes current.
pub fn focus_tab_window<R: Runtime>(app: &AppHandle<R>, id: u64) {
    with(app, |b| {
        if let Some(w) = b.get(id).map(|t| t.win().to_string()) {
            b.focus(&w);
        }
    });
}

// ---------------------------------------------------------------- layout

fn window_size<R: Runtime>(app: &AppHandle<R>, win: &str) -> LogicalSize<f64> {
    app.get_window(win)
        .and_then(|w| {
            let scale = w.scale_factor().ok()?;
            Some(w.inner_size().ok()?.to_logical::<f64>(scale))
        })
        .unwrap_or(LogicalSize::new(1280.0, 800.0))
}

/// A window has a full-screen page (a video).
fn has_fullscreen<R: Runtime>(app: &AppHandle<R>, win: &str) -> bool {
    with(app, |b| b.fullscreen.map_or(false, |id| b.get(id).map_or(false, |t| t.win() == win)))
}

/// What the interface and its pages get: the window, minus the AI chat's side
/// panel at the right if it is there (assistant.rs).
pub fn interface_size<R: Runtime>(app: &AppHandle<R>, win: &str) -> LogicalSize<f64> {
    let size = window_size(app, win);
    let dock = if has_fullscreen(app, win) { 0.0 } else { crate::assistant::dock_width(win, size.width) };
    LogicalSize::new(size.width - dock, size.height)
}

/// Windows where a question (a permission, a password to save...) shows on a
/// line beside the page, because Seek's own column is out of sight.
static ASKING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
const ASK_BAR: f64 = 46.0; // ui/custom.css: #ask-bar

pub fn set_asking<R: Runtime>(app: &AppHandle<R>, win: &str, on: bool) {
    {
        let mut a = ASKING.lock().unwrap();
        a.retain(|w| w != win);
        if on {
            a.push(win.to_string());
        }
    }
    layout_window(app, win);
}

/// The area pages get in one window.
pub fn page_area_of<R: Runtime>(app: &AppHandle<R>, win: &str) -> (f64, f64, f64, f64) {
    let (x, y, w, h) = whole_page_area(app, win);
    if has_fullscreen(app, win) || !ASKING.lock().unwrap().iter().any(|a| a == win) {
        return (x, y, w, h);
    }
    // Above the page; below it when the Island's dock floats at the top.
    let s = crate::settings::get();
    let y = if s.layout == "island" && s.island_top { y } else { y + ASK_BAR };
    (x, y, w, (h - ASK_BAR).max(1.0))
}

fn whole_page_area<R: Runtime>(app: &AppHandle<R>, win: &str) -> (f64, f64, f64, f64) {
    let s = crate::settings::get();
    let size = interface_size(app, win);
    let peek = with(app, |b| b.state_of(win).map_or(false, |w| w.peek));
    // A video (or page) gone full screen gets the whole window.
    if has_fullscreen(app, win) {
        return (0.0, 0.0, size.width.max(1.0), size.height.max(1.0));
    }
    // F11: the page gets everything, but for a line at the edge to point at.
    let full = is_full(win);
    let inset = if s.page_inset && !full { 8.0 } else { 0.0 };
    let strip = if full { 1.0 } else { FOLD_STRIP.max(inset) };
    // Island: the page fills the window; the dock floats over it (island.rs).
    if s.layout == "island" {
        return (inset, inset, (size.width - 2.0 * inset).max(1.0), (size.height - 2.0 * inset).max(1.0));
    }
    // A top bar that hides itself leaves only a strip to point at.
    let tucked = (s.bar_autohide || full) && !peek;
    if s.layout == "top" {
        let (x, y) = (inset, if tucked { strip } else { s.top_bar() });
        return (x, y, (size.width - 2.0 * inset).max(1.0), (size.height - y - inset).max(1.0));
    }
    let column = if (s.folded || full) && !peek { strip } else { s.column() };
    // Tabs down the side, with a bar: across the whole top (sidetop), above the
    // page only (pagebar), or a slim strip on the page card (arc).
    let y = match s.layout.as_str() {
        "sidetop" | "pagebar" | "arc" if tucked => strip,
        "sidetop" | "pagebar" => s.top_bar(),
        "arc" => inset + s.slim_bar(),
        _ => inset,
    };
    let w = (size.width - column - inset).max(1.0);
    let h = (size.height - y - inset).max(1.0);
    let x = if s.column_right { inset } else { column };
    (x, y, w, h)
}

fn place<R: Runtime>(wv: &Webview<R>, area: (f64, f64, f64, f64)) {
    #[cfg(target_os = "macos")]
    {
        let app = wv.app_handle().clone();
        if webview2::away(wv, move || layout(&app)) {
            return;
        }
    }
    let _ = wv.set_position(LogicalPosition::new(area.0, area.1));
    let _ = wv.set_size(LogicalSize::new(area.2, area.3));
}

/// Where each visible page goes: one, or two side by side.
// ---- phone preview: a tab shown at a phone's or tablet's size, centred in the
// page area. The page really gets that size (so its phone layout kicks in);
// commands::phone_preview also tells it it's a phone (user agent, touch).
struct Phone { size: (f64, f64), user_agent: Option<String> }
fn phones() -> &'static Mutex<std::collections::HashMap<u64, Phone>> {
    static P: std::sync::OnceLock<Mutex<std::collections::HashMap<u64, Phone>>> = std::sync::OnceLock::new();
    P.get_or_init(Default::default)
}
pub fn phone_on(id: u64, width: f64, height: f64, user_agent: Option<String>) {
    let mut p = phones().lock().unwrap();
    // Rotating keeps the user agent saved when the preview first started.
    let keep = p.remove(&id).and_then(|x| x.user_agent);
    p.insert(id, Phone { size: (width, height), user_agent: keep.or(user_agent) });
}
pub fn is_phone(id: u64) -> bool {
    phones().lock().unwrap().contains_key(&id)
}
/// Ends the preview; gives back the page's own user agent.
pub fn phone_off(id: u64) -> Option<String> {
    phones().lock().unwrap().remove(&id).and_then(|x| x.user_agent)
}
fn phone_slot(id: u64, area: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let Some((pw, ph)) = phones().lock().unwrap().get(&id).map(|p| p.size) else { return area };
    let (w, h) = (pw.min(area.2), ph.min(area.3 - 24.0).max(200.0).min(area.3));
    (area.0 + ((area.2 - w) / 2.0).round(), area.1 + ((area.3 - h) / 2.0).round(), w, h)
}

fn page_slots<R: Runtime>(app: &AppHandle<R>, active: u64) -> Vec<(u64, (f64, f64, f64, f64))> {
    let win = with(app, |b| b.get(active).map_or(MAIN.to_string(), |t| t.win().to_string()));
    let area = page_area_of(app, &win);
    if let Some(full)=with(app, |b| b.fullscreen.filter(|id| b.get(*id).is_some_and(|t|t.win()==win))) {
        return vec![(full,area)];
    }
    match with(app, |b| b.partner(active)) {
        Some((a, b, share)) => {
            let gap = 6.0;
            let left = ((area.2 - gap) * share.clamp(0.2, 0.8)).round();
            vec![
                (a, (area.0, area.1, left, area.3)),
                (b, (area.0 + left + gap, area.1, area.2 - left - gap, area.3)),
            ]
        }
        None => vec![(active, phone_slot(active, area))],
    }
}

/// Puts the interface and the pages in front back where they belong.
pub fn layout<R: Runtime>(app: &AppHandle<R>) {
    for win in with(app, |b| b.windows()) {
        layout_window(app, &win);
    }
}

/// Lays out one Seek window: its interface, and its page(s) in front.
pub fn layout_window<R: Runtime>(app: &AppHandle<R>, win: &str) {
    let ui_label = ui_of(win);
    let (size, room) = (window_size(app, win), interface_size(app, win));
    if let (Some(_), Some(ui)) = (app.get_window(win), app.get_webview(&ui_label)) {
        let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = ui.set_size(room);
    }
    let st = with(app, |b| b.state_of(win));
    // Minimized, or another profile has its place: its pages and interface stop drawing (no graphics work for
    // a window nobody sees); they come back with the window.
    let minimized = crate::swap::is_hidden(win) || app.get_window(win).and_then(|w| w.is_minimized().ok()).unwrap_or(false);
    if let Some(ui) = app.get_webview(&ui_label) {
        let _ = if minimized { ui.hide() } else { ui.show() };
    }
    crate::assistant::place_dock(app, win, size, if minimized { 0.0 } else { size.width - room.width });
    if let Some(WinState { active: Some(id), covered: false, .. }) = st {
        for (tid, area) in page_slots(app, id) {
            if let Some(wv) = app.get_webview(&tab::label(tid)) {
                if minimized {
                    let _ = wv.hide();
                } else {
                    place(&wv, area);
                    reveal(app, &wv, tid);
                }
            }
        }
    }
    let _ = app.emit_to(ui_label.as_str(), "layout", page_area_of(app, win));
    check_full(app, win);
    crate::island::sync(app, win);
}

// ---------------------------------------------------------------- spaces

pub fn restore<R: Runtime>(app: &AppHandle<R>, saved: Session) {
    let restore_tabs = crate::settings::get().restore_session;
    // The other windows come back too (with their tabs), if tabs come back.
    let extra: Vec<(String, session::SavedWindow)> = if restore_tabs {
        saved
            .windows
            .iter()
            .enumerate()
            .filter(|(i, _)| saved.tabs.iter().any(|t| t.window == i + 1))
            .filter_map(|(_, w)| new_window(app, None, Some(w.active_space)).ok().map(|l| (l, w.clone())))
            .inspect(|(l, w)| {
                if let (Some(win), Some(p)) = (app.get_window(l), w.place) {
                    crate::winplace::put(&win, p);
                }
            })
            .collect()
    } else {
        vec![]
    };
    let label_for = |i: usize| -> Option<String> {
        if i == 0 { return None; }
        let n = saved.windows.iter().enumerate().filter(|(j, _)| saved.tabs.iter().any(|t| t.window == j + 1)).position(|(j, _)| j + 1 == i)?;
        extra.get(n).map(|(l, _)| l.clone())
    };
    let mut remap = std::collections::HashMap::new();
    let active = with(app, |b| {
        b.spaces = saved.spaces;
        if b.spaces.is_empty() {
            // A new profile's first space wears the profile's name and colour.
            let (name, color) = crate::profiles::extra().map_or(("Personal".into(), SPACE_COLORS[0].into()), |p| (p.name, p.color));
            b.spaces.push(Space {
                id: 1,
                name,
                color,
                icon: String::new(),
                active: None,
                split: None,
                separate: false,
                agent: String::new(),
            });
        }
        b.next_id = b.spaces.iter().map(|s| s.id).max().unwrap_or(1);
        b.active_space = if b.spaces.iter().any(|s| s.id == saved.active_space) {
            saved.active_space
        } else {
            b.spaces[0].id
        };
        for t in saved.tabs.iter().cloned() {
            if !restore_tabs && !t.pinned {
                continue;
            }
            let space = if b.spaces.iter().any(|s| s.id == t.space) { t.space } else { b.active_space };
            let id = b.new_id();
            remap.insert(t.id, id);
            let mut tab = Tab::new(id, space, t.url, t.title);
            tab.window = label_for(t.window);
            tab.group = t.group;
            tab.video = t.video;
            // Never back as silent because of a broken file.
            tab.volume = if t.volume >= 0.01 { t.volume.min(1.0) } else { 1.0 };
            tab.favicon = t.favicon;
            tab.home = t.home;
            tab.pin(t.pinned);
            if t.last_seen > 0 {
                tab.last_seen = t.last_seen;
            }
            b.tabs.push(tab);
        }
        // Groups get fresh ids too (they share the id counter with tabs).
        let mut gmap = std::collections::HashMap::new();
        for g in saved.groups.iter().cloned() {
            if !b.spaces.iter().any(|s| s.id == g.space) {
                continue;
            }
            let id = b.new_id();
            gmap.insert(g.id, id);
            b.groups.push(Group { id, ..g });
        }
        for t in b.tabs.iter_mut() {
            t.group = t.group.and_then(|g| gmap.get(&g).copied());
        }
        b.prune_groups();
        for s in b.spaces.iter_mut() {
            s.active = s.active.and_then(|a| remap.get(&a).copied());
            s.split = s.split.and_then(|(x, y, r)| Some((*remap.get(&x)?, *remap.get(&y)?, r)));
        }
        let space = b.active_space;
        b.spaces.iter().find(|s| s.id == space).and_then(|s| s.active).map(|a| match b.get(a) {
            Some(t) if t.window.is_none() => Some(a),
            _ => b.tabs.iter().find(|t| t.window.is_none() && t.space == space).map(|t| t.id),
        }).flatten()
    });
    match active {
        Some(id) => select(app, id),
        None => changed(app),
    }
    // Each other window: its tab in front.
    for (label, w) in &extra {
        let front = w.active.and_then(|a| remap.get(&a).copied()).or_else(|| {
            with(app, |b| b.tabs.iter().find(|t| t.win() == label && t.space == w.active_space).map(|t| t.id))
        });
        focus_window(app, label);
        match front {
            Some(id) => select(app, id),
            None => changed(app),
        }
    }
    if !extra.is_empty() {
        focus_window(app, MAIN);
        if let Some(w) = app.get_window(MAIN) {
            let _ = w.set_focus();
        }
    }
}

pub fn switch_space<R: Runtime>(app: &AppHandle<R>, space: u64) {
    let target = with(app, |b| {
        if !b.spaces.iter().any(|s| s.id == space) {
            return None;
        }
        let current = b.active_space;
        let active = b.active;
        if let Some(s) = b.space_mut(current) {
            s.active = active;
        }
        b.active_space = space;
        // The space's last tab in front if it's in this window, else its first one here.
        let last = b.spaces.iter().find(|s| s.id == space).and_then(|s| s.active).filter(|a| b.get(*a).map_or(false, |t| b.here(t)));
        // A closed pin stays closed.
        Some(last.or_else(|| b.space_tabs(space).into_iter().find(|t| b.get(*t).is_some_and(|t| !t.only_icon()))))
    });
    match target {
        None => {}
        Some(Some(id)) => select(app, id),
        Some(None) => {
            hide_front(app);
            with(app, |b| b.active = None);
            changed(app);
        }
    }
}

/// Next or previous space (Ctrl+Alt+Down/Up, or a swipe on the column).
pub fn step_space<R: Runtime>(app: &AppHandle<R>, forward: bool) {
    let target = with(app, |b| {
        let n = b.spaces.len().max(1);
        let i = b.spaces.iter().position(|s| s.id == b.active_space).unwrap_or(0);
        b.spaces[if forward { (i + 1) % n } else { (i + n - 1) % n }].id
    });
    switch_space(app, target);
}

pub fn space_at<R: Runtime>(app: &AppHandle<R>, index: usize) {
    if let Some(id) = with(app, |b| b.spaces.get(index).map(|s| s.id)) {
        switch_space(app, id);
    }
}

pub fn add_space<R: Runtime>(app: &AppHandle<R>, name: String, color: String) {
    let id = with(app, |b| {
        let id = b.new_id();
        let color = if color.is_empty() { SPACE_COLORS[b.spaces.len() % SPACE_COLORS.len()].to_string() } else { color };
        let name = if name.trim().is_empty() { format!("Space {}", b.spaces.len() + 1) } else { name };
        b.spaces.push(Space { id, name, color, icon: String::new(), active: None, split: None, separate: false, agent: String::new() });
        id
    });
    switch_space(app, id);
}

pub fn edit_space<R: Runtime>(app: &AppHandle<R>, id: u64, name: Option<String>, color: Option<String>, icon: Option<String>, separate: Option<bool>) {
    // Separate logins on or off: the space's open pages restart in the other
    // profile (they reload when you open them).
    let restart: Vec<u64> = with(app, |b| {
        let Some(sep) = separate else { return vec![] };
        let changed = b.space_mut(id).map_or(false, |s| std::mem::replace(&mut s.separate, sep) != sep);
        if !changed {
            return vec![];
        }
        b.tabs.iter().filter(|t| t.space == id && t.state.has_webview()).map(|t| t.id).collect()
    });
    for t in &restart {
        if let Some(wv) = app.get_webview(&tab::label(*t)) {
            let _ = wv.close();
        }
        with(app, |b| {
            if let Some(x) = b.get_mut(*t) {
                x.state = State::Asleep;
                x.hidden_since = None;
            }
        });
    }
    if let Some(front) = with(app, |b| b.active.filter(|a| restart.contains(a))) {
        select(app, front);
    }
    with(app, |b| {
        if let Some(s) = b.space_mut(id) {
            if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
                s.name = n;
            }
            if let Some(c) = color {
                s.color = c;
            }
            if let Some(i) = icon {
                s.icon = i;
            }
        }
    });
    changed(app);
}

/// A profile's new accent: spaces still wearing the old one take it, the ones
/// coloured by hand keep theirs.
pub fn recolor_spaces<R: Runtime>(app: &AppHandle<R>, old: &str, new: &str) {
    let ids: Vec<u64> = with(app, |b| b.spaces.iter().filter(|s| s.color.eq_ignore_ascii_case(old)).map(|s| s.id).collect());
    for id in ids {
        edit_space(app, id, None, Some(new.to_string()), None, None);
    }
}

pub fn delete_space<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let (closing, fallback) = with(app, |b| {
        if b.spaces.len() < 2 {
            return (vec![], None);
        }
        b.spaces.retain(|s| s.id != id);
        // Its tabs in every window.
        let closing: Vec<u64> = b.tabs.iter().filter(|t| t.space == id).map(|t| t.id).collect();
        (closing, Some(b.spaces[0].id))
    });
    let Some(fallback) = fallback else { return };
    crate::permissions::forget_space(&id.to_string());
    for t in &closing {
        if let Some(wv) = app.get_webview(&tab::label(*t)) {
            let _ = wv.close();
        }
    }
    with(app, |b| {
        b.tabs.retain(|t| !closing.contains(&t.id));
        if b.active_space == id {
            b.active = None;
        }
        for w in b.others.iter_mut() {
            if w.active_space == id {
                w.active_space = fallback;
                w.active = None;
            }
        }
    });
    // Other windows that showed that space show the fallback's first tab.
    for w in with(app, |b| b.windows()) {
        if with(app, |b| b.cur() != w && b.state_of(&w).map_or(false, |s| s.active.is_none())) {
            let first = with(app, |b| b.tabs.iter().find(|t| t.win() == w && t.space == fallback).map(|t| t.id));
            if let Some(first) = first {
                let back = with(app, |b| b.cur().to_string());
                focus_window(app, &w);
                select(app, first);
                focus_window(app, &back);
            }
        }
    }
    switch_space(app, fallback);
}

pub fn move_to_space<R: Runtime>(app: &AppHandle<R>, id: u64, space: u64) {
    // Into a space with other logins: the page restarts in that profile.
    let restart = with(app, |b| {
        let prof = |s: u64| b.spaces.iter().find(|x| x.id == s).and_then(|x| x.profile());
        let t = b.get(id)?;
        (t.state.has_webview() && prof(t.space) != prof(space)).then_some(())
    });
    if restart.is_some() {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let _ = wv.close();
        }
        with(app, |b| {
            if let Some(t) = b.get_mut(id) {
                t.state = State::Asleep;
                t.hidden_since = None;
            }
        });
    }
    let was_front = with(app, |b| {
        if !b.spaces.iter().any(|s| s.id == space) {
            return false;
        }
        let front = b.active == Some(id);
        if let Some(t) = b.get_mut(id) {
            t.space = space;
            t.pin(false);
            t.group = None;
        }
        b.prune_groups();
        if let Some(s) = b.space_mut(space) {
            s.active = Some(id);
        }
        front
    });
    if was_front {
        switch_space(app, space);
    } else {
        changed(app);
    }
}

// ---------------------------------------------------------------- tabs

/// "mailto:" and "tel:" go to your mail or phone program. True if it was one.
fn to_other_app(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if !crate::omnibox::MAIL_OR_PHONE.iter().any(|m| lower.starts_with(m)) {
        return false;
    }
    #[cfg(windows)]
    shell_open(url);
    #[cfg(not(windows))]
    crate::os::open(url.as_ref());
    true
}

/// "chrome://extensions" from an extension, or typed: Seek's own page for it
/// comes up, no tab. True if it was one.
pub fn own_page<R: Runtime>(app: &AppHandle<R>, url: &str) -> bool {
    let Some((name, id)) = crate::omnibox::own_page(url) else { return false };
    let app = app.clone();
    // It may be asked from inside one of the engine's own events.
    tauri::async_runtime::spawn(async move { ui_open(&app, "own-page", serde_json::json!({ "name": name, "id": id })) });
    true
}

/// Hands an address to the app Windows opens it with.
#[cfg(windows)]
pub fn shell_open(url: &str) {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ShellExecuteW(None, windows::core::w!("open"), &windows::core::HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

/// Opens a new tab. In front unless `background`.
pub fn open<R: Runtime>(app: &AppHandle<R>, url: String, background: bool, private: bool) -> Option<u64> {
    if url.is_empty() || to_other_app(&url) {
        return None;
    }
    // On a new tab, the page opens in that tab instead of beside it.
    let id = with(app, |b| {
        if !background {
            let start = b.active.filter(|a| b.get(*a).map_or(false, |t| t.is_start() && b.here(t)));
            if let Some(id) = start {
                let t = b.get_mut(id)?;
                t.url = url.clone();
                t.title = url.clone();
                t.private = private;
                return Some(id);
            }
        }
        Some(b.add(url.clone(), url, private))
    })?;
    if background {
        changed(app);
        load_behind(app, id);
    } else {
        select(app, id);
    }
    Some(id)
}

/// New tab (Ctrl+T and the + buttons): a tab showing the Start page. If this
/// space already has an empty one, go back to it rather than piling them up.
pub fn open_start<R: Runtime>(app: &AppHandle<R>) {
    // The interface closes anything open over the page first.
    emit_here(app, "start", ());
    let id = with(app, |b| {
        let empty = b.tabs.iter().find(|t| t.is_start() && t.space == b.active_space && b.here(t)).map(|t| t.id);
        let Some(id) = empty else { return b.add(tab::START_URL.into(), "New Tab".into(), false) };
        // Used again: closing it goes back to where you are now.
        if let Some(from) = b.active.filter(|a| *a != id) {
            if let Some(t) = b.get_mut(id) {
                t.back = Some(from);
            }
        }
        id
    });
    select(app, id);
}

/// A link opened in a new tab (middle-click, Ctrl+click, "Open in new tab",
/// target=_blank): it opens next to the tab it came from, after the ones that
/// page opened before (so they stay in order), in the same group (a new one
/// if there is none, unless that's off in Settings), and stays in the
/// background unless Settings › Tabs says to switch to it.
/// (On Windows: window_asked.)
#[cfg(not(windows))]
pub fn open_from_link<R: Runtime>(app: &AppHandle<R>, opener: u64, url: String, private: bool) -> Option<u64> {
    let s = crate::settings::get();
    open_link_tab(app, opener, url, private, s.switch_to_link_tabs, s.group_link_tabs)
}

/// The same for a tab Seek itself opens about a page: never a new group, and
/// a say in whether to switch to it.
pub fn open_beside<R: Runtime>(app: &AppHandle<R>, opener: u64, url: String, private: bool, switch: bool) -> Option<u64> {
    open_link_tab(app, opener, url, private, switch, false)
}

fn open_link_tab<R: Runtime>(app: &AppHandle<R>, opener: u64, url: String, private: bool, switch: bool, group: bool) -> Option<u64> {
    if url.is_empty() {
        return None;
    }
    let id = with(app, |b| b.add_link_tab(opener, url, private, group));
    if switch {
        select(app, id);
    } else {
        changed(app);
        load_behind(app, id);
    }
    Some(id)
}

/// A page opened a new window (webview2::new_windows keeps the request under
/// `key`): a small popup window, or a tab beside it. Either one is the very
/// window the page asked for, so window.opener, a form's data and an address
/// that comes later all work. Not on the main thread: making a page waits on it.
#[cfg(windows)]
pub fn window_asked<R: Runtime>(app: &AppHandle<R>, opener: u64, key: u64, url: tauri::Url, size: Option<(f64, f64)>, at: Option<(f64, f64)>) {
    let (profile, private) = profile_of(app, opener);
    // An extension's own small window: over what you're doing, not a tab in its place.
    let size = size.or_else(|| is_extension_window(&url).then_some((400.0, 630.0)));
    if size.is_some() || is_sign_in(&url) {
        match popup_window(app, opener, url.clone(), Asked::Kept { key, at }, size, private, profile) {
            Ok(_) => return,
            Err(e) => eprintln!("popup: {e}"),
        }
    }
    let group = crate::settings::get().group_link_tabs;
    // A window without an address is a script's: it is working in it right now.
    let front = crate::settings::get().switch_to_link_tabs || url.as_str() == "about:blank";
    let id = with(app, |b| b.add_link_tab(opener, url.to_string(), private, group));
    let win = with(app, |b| {
        let t = b.get_mut(id)?;
        // Its page is being made here: nobody else should.
        t.state = State::Hidden;
        t.hidden_since = Some(Instant::now());
        t.loading = true;
        t.quiet = !front;
        Some(t.win().to_string())
    })
    .unwrap_or_else(|| MAIN.into());
    changed(app);
    let area = page_area_of(app, &win);
    let off = (window_size(app, &win).width + 40.0, area.1, area.2, area.3);
    let made = make_webview(app, id, url.as_str(), off, private, Some(key));
    match made {
        Ok(_) if with(app, |b| b.get(id).is_none()) => {
            // Closed again meanwhile.
            if let Some(wv) = app.get_webview(&tab::label(id)) {
                let _ = wv.close();
            }
        }
        Ok(wv) if front || with(app, |b| b.on_screen(id)) => {
            select(app, id);
            // Picked while it was being made: it may still wait.
            webview2::let_play(&wv, with(app, |b| b.get(id).is_some_and(|t| t.muted)));
        }
        Ok(wv) => rest_when_loaded(app, id, &wv),
        Err(e) => {
            // The plain way: its address, in that same tab.
            eprintln!("new window: {e}");
            webview2::drop_window(app, key);
            with(app, |b| {
                if let Some(t) = b.get_mut(id) {
                    t.state = State::Unloaded;
                    t.loading = false;
                }
            });
            if front { select(app, id) } else { load_behind(app, id) }
        }
    }
}

/// The logins a tab's page runs with: its space's own, if it has them, and
/// whether it is private (then they don't count).
#[cfg(windows)]
fn profile_of<R: Runtime>(app: &AppHandle<R>, id: u64) -> (Option<[u8; 16]>, bool) {
    with(app, |b| {
        let Some(t) = b.get(id) else { return (None, false) };
        let own = b.spaces.iter().find(|s| s.id == t.space).and_then(|s| s.profile());
        (own.filter(|_| !t.private), t.private)
    })
}

/// A link opened a tab that turned out to be a file: it never shows a page.
/// You are back where you were at once; the empty tab goes when the download
/// has ended (closing it sooner would stop the download on Windows).
pub fn only_a_download<R: Runtime>(app: &AppHandle<R>, id: u64, ended: bool) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if !with(&app, |b| b.get(id).is_some_and(|t| t.opener.is_some() && !t.pinned)) {
            return;
        }
        if ended { page_closed(&app, id) } else { back_to_opener(&app, id) }
    });
}

/// The engine is done with a tab that never had a page: it was opened for a
/// download, or for nothing. It goes once no download needs it any more.
#[cfg(windows)]
pub fn download_window<R: Runtime>(app: &AppHandle<R>, id: u64) {
    back_to_opener(app, id);
    // The download can be announced a moment after this.
    std::thread::sleep(std::time::Duration::from_secs(3));
    while crate::downloads::list().iter().any(|d| d.tab == id && d.state == "in_progress") {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    close(app, id);
}

/// A page closed its own window (window.close()): the tab goes, and you are
/// back on the page that opened it.
pub fn page_closed<R: Runtime>(app: &AppHandle<R>, id: u64) {
    back_to_opener(app, id);
    close(app, id);
}

fn back_to_opener<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let back = with(app, |b| {
        let t = b.get(id)?;
        let from = b.get(t.opener?)?;
        (b.active == Some(id) && b.partner(id).is_none() && from.space == t.space && from.win() == t.win()).then_some(from.id)
    });
    if let Some(from) = back {
        select(app, from);
    }
}

// ---- windows nobody asked for

/// When an agent last pressed something in a tab: its clicks come from a
/// script, and WebView2 doesn't count those as yours.
static PRESSED: Mutex<Vec<(u64, Instant)>> = Mutex::new(Vec::new());

pub fn agent_pressed(id: u64) {
    let mut p = PRESSED.lock().unwrap();
    p.retain(|(t, at)| *t != id && at.elapsed().as_secs() < 5);
    p.push((id, Instant::now()));
}

/// May this tab's page open a window although nobody clicked?
#[cfg(windows)]
pub fn may_pop_up<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    if PRESSED.lock().unwrap().iter().any(|(t, at)| *t == id && at.elapsed().as_secs() < 5) {
        return true;
    }
    let (space, private) = logins_of(app, id);
    let url = with(app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
    let origin = crate::permissions::origin_of(&url).unwrap_or_default();
    crate::permissions::check(&crate::permissions::Pending { origin, kind: "popups".into(), space, private, tab: id }) == Some(true)
}

/// Says that one was blocked, unless the site is set to "Block" for good.
#[cfg(windows)]
pub fn popup_blocked<R: Runtime>(app: &AppHandle<R>, id: u64, url: String) {
    let (space, private) = logins_of(app, id);
    let page = with(app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
    let origin = crate::permissions::origin_of(&page).unwrap_or_default();
    if crate::permissions::check(&crate::permissions::Pending { origin: origin.clone(), kind: "popups".into(), space: space.clone(), private, tab: id }) == Some(false) {
        return;
    }
    let url = if url.starts_with("http") { url } else { String::new() };
    emit_tab(app, id, "popup-blocked", serde_json::json!({ "tabId": id, "host": crate::sites::host_of(&page), "origin": origin, "space": space, "private": private, "url": url }));
}

/// A tab opened in the background starts loading at once (off screen, like an
/// agent's tab), so it's ready when you switch to it. Its videos and sounds wait
/// for that (Tab.quiet). It sleeps later like any other tab you don't look at.
fn load_behind<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let app = app.clone();
    with(&app, |b| {
        if let Some(t) = b.get_mut(id).filter(|t| !t.state.has_webview()) {
            t.quiet = true;
        }
    });
    // Off the caller's thread: this can be inside WebView2's new-window handler.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        if !with(&app, |b| b.get(id).map_or(false, |t| !t.state.has_webview())) {
            return;
        }
        let Ok(wv) = run_behind(&app, id) else { return };
        rest_when_loaded(&app, id, &wv);
    });
}

/// Waits until a page in the background is loaded, then hides it like any tab
/// there (so it can freeze and sleep later), unless you've switched to it
/// meanwhile. Not on the main thread.
fn rest_when_loaded<R: Runtime>(app: &AppHandle<R>, id: u64, wv: &Webview<R>) {
    let until = Instant::now() + std::time::Duration::from_secs(30);
    while Instant::now() < until && with(app, |b| b.get(id).map_or(false, |t| t.loading)) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    if with(app, |b| b.get(id).is_some() && !b.on_screen(id)) {
        let _ = wv.hide();
        webview2::lower(wv);
    } else if let Some(muted) = with(app, |b| b.get(id).filter(|t| !t.quiet).map(|t| t.muted)) {
        // Picked while it was being made: it may still wait.
        webview2::let_play(wv, muted);
    }
}

// ---------------------------------------------------------------- agents' spaces

/// An agent's space colour: its maker's own colour where it has one.
pub fn agent_color(agent: &str) -> &'static str {
    match agent {
        "Claude" | "Claude Code" => "#d97757",
        "Codex" => "#10a37f",
        "Cursor" => "#6e6e73",
        "Gemini" => "#4285f4",
        "Copilot" => "#8e4ec6",
        _ => "#12a594",
    }
}

/// An AI agent's own space ("Claude", "Codex"...), made the first time that
/// agent opens a tab. It shares your logins (like any space without separate
/// logins), so the agent is signed in where you are, but its tabs never push
/// yours out of the way.
pub fn agent_space<R: Runtime>(app: &AppHandle<R>, agent: &str) -> u64 {
    let (id, made) = with(app, |b| {
        if let Some(s) = b.spaces.iter().find(|s| s.agent == agent) {
            return (s.id, false);
        }
        let id = b.new_id();
        b.spaces.push(Space { id, name: agent.into(), color: agent_color(agent).into(), icon: String::new(), active: None, split: None, separate: false, agent: agent.into() });
        (id, true)
    });
    if made {
        changed(app);
    }
    id
}

/// Whether a tab is in an agent's space.
pub fn in_agent_space<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    with(app, |b| b.get(id).map_or(false, |t| b.spaces.iter().any(|s| s.id == t.space && !s.agent.is_empty())))
}

/// Adds a tab to a space (in the main window) without showing it.
pub fn open_in_space<R: Runtime>(app: &AppHandle<R>, url: String, space: u64) -> u64 {
    let id = with(app, |b| {
        let id = b.new_id();
        let tab = Tab::new(id, space, url.clone(), url);
        b.tabs.push(tab);
        if let Some(s) = b.space_mut(space) {
            s.active = Some(id);
        }
        id
    });
    changed(app);
    id
}

/// Gets a tab's page running without putting it on screen (for an agent). Its
/// webview is made or woken and placed just past the window's right edge:
/// Windows clips it away, so you never see it, but the page still draws, so
/// screenshots work. The tab stays "in the back", so it freezes and sleeps
/// later like any other tab you aren't looking at. A tab already on screen is
/// left where it is.
pub fn run_behind<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<Webview<R>, String> {
    let (on_screen, has, url, private, win) = with(app, |b| {
        let on = b.on_screen(id);
        let t = b.get_mut(id)?;
        if !on {
            t.state = if t.state.has_webview() { State::Hidden } else { t.state };
            t.hidden_since = Some(Instant::now());
            t.crashed = false;
            t.holds = false;
        }
        Some((on, t.state.has_webview(), t.url.clone(), t.private, t.win().to_string()))
    })
    .ok_or("There's no such tab.")?;
    if url == tab::START_URL {
        return Err("That's an empty new tab: open an address first.".into());
    }
    if on_screen {
        return app.get_webview(&tab::label(id)).ok_or_else(|| "The tab isn't ready.".into());
    }
    let area = page_area_of(app, &win);
    let size = window_size(app, &win);
    let off = (size.width + 40.0, area.1, area.2, area.3);
    if has {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            place(&wv, off);
            let _ = wv.show();
            webview2::wake(&wv);
            return Ok(wv);
        }
    }
    let wv = make_webview(app, id, &url, off, private, None)?;
    with(app, |b| {
        if let Some(t) = b.get_mut(id) {
            t.state = State::Hidden;
            t.hidden_since = Some(Instant::now());
        }
    });
    changed(app);
    Ok(wv)
}

fn hide_front<R: Runtime>(app: &AppHandle<R>) {
    let ids: Vec<u64> = with(app, |b| {
        let Some(a) = b.active else { return vec![] };
        match b.partner(a) {
            Some((x, y, _)) => vec![x, y],
            None => vec![a],
        }
    });
    for id in ids {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let _ = wv.hide();
            webview2::lower(&wv);
        }
        with(app, |b| {
            if let Some(t) = b.get_mut(id) {
                // "Close old tabs" counts from when you left it.
                t.last_seen = crate::history::now();
                if t.state == State::Awake {
                    t.state = State::Hidden;
                    t.hidden_since = Some(Instant::now());
                }
            }
        });
    }
}

/// Brings a tab to the front (and its split partner), making webviews as needed.
pub fn select<R: Runtime>(app: &AppHandle<R>, id: u64) {
    // On the Mac a full-screen page has a screen of its own, which would stay
    // there, black: it comes back first.
    #[cfg(target_os = "macos")]
    {
        let old: Vec<u64> = with(app, |b| {
            let Some(a) = b.active else { return vec![] };
            if b.get(a).map(|t| t.win()) != b.get(id).map(|t| t.win()) {
                return vec![];
            }
            let shown = b.partner(a).map_or(vec![a], |(x, y, _)| vec![x, y]);
            shown.into_iter().filter(|o| *o != id).collect()
        });
        for wv in old.into_iter().filter_map(|o| app.get_webview(&tab::label(o))) {
            let a = app.clone();
            if webview2::leave_fullscreen(&wv, move || select_now(&a, id)) {
                return;
            }
        }
    }
    select_now(app, id)
}

fn select_now<R: Runtime>(app: &AppHandle<R>, id: u64) {
    // A tab in another Seek window: that window comes forward and shows it.
    let elsewhere = with(app, |b| {
        let w = b.get(id)?.win().to_string();
        b.focus(&w).then_some(w)
    });
    if let Some(label) = elsewhere {
        if let Some(w) = app.get_window(&label) {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
    let Some((space, already)) = with(app, |b| b.get(id).map(|t| (t.space, b.active == Some(id)))) else { return };
    let same_pair = with(app, |b| {
        b.active.map_or(false, |a| b.partner(a).map_or(false, |(x, y, _)| x == id || y == id))
    });
    end_fullscreen(app, id);
    if !already && !same_pair {
        hide_front(app);
    }
    // Picking a tab also ends a cover (Ctrl+K, a menu): its picture goes, and
    // a late `uncover` must not bring the old page back over this one.
    let (was_covered, win_now) = with(app, |b| (b.covered, b.cur().to_string()));
    if was_covered {
        COVER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let _ = app.emit_to(ui_of(&win_now).as_str(), "cover-picture", serde_json::Value::Null);
    }
    let mut waited: Vec<(u64, bool)> = vec![];
    let showing: Vec<(u64, Option<String>, bool)> = with(app, |b| {
        if b.active_space != space {
            let cur = b.active_space;
            let act = b.active;
            if let Some(s) = b.space_mut(cur) {
                s.active = act;
            }
            b.active_space = space;
        }
        b.active = Some(id);
        b.covered = false;
        if let Some(s) = b.space_mut(space) {
            s.active = Some(id);
        }
        let ids = match b.partner(id) {
            Some((x, y, _)) => vec![x, y],
            None => vec![id],
        };
        ids.into_iter()
            .filter_map(|tid| {
                let t = b.get_mut(tid)?;
                if t.is_start() {
                    t.last_seen = crate::history::now();
                    return None; // no page to make: the interface draws it
                }
                let wake = if t.state.has_webview() { None } else { Some(t.url.clone()) };
                t.crashed = false;
                if wake.is_some() {
                    t.failed = None;
                }
                t.state = State::Awake;
                t.hidden_since = None;
                t.holds = false;
                if std::mem::take(&mut t.quiet) {
                    waited.push((tid, t.muted));
                }
                t.last_seen = crate::history::now();
                Some((tid, wake, t.private))
            })
            .collect()
    });

    for (tid, area) in page_slots(app, id) {
        let Some((_, wake, private)) = showing.iter().find(|(t, _, _)| *t == tid) else { continue };
        match wake {
            Some(url) => {
                if let Err(e) = make_webview(app, tid, url, area, *private, None) {
                    eprintln!("could not open tab {tid}: {e}");
                }
            }
            None => {
                if let Some(wv) = app.get_webview(&tab::label(tid)) {
                    place(&wv, area);
                    // Waking makes it visible, so a page that stays hidden under
                    // the "can't reach" card is hidden after that: else showing
                    // it later changes nothing for WebView2 and it stays white.
                    if failed_card(app, tid) {
                        webview2::wake(&wv);
                        reveal(app, &wv, tid);
                    } else {
                        reveal(app, &wv, tid);
                        webview2::wake(&wv);
                    }
                    // Turned down or up while it was frozen, which may not have reached it.
                    let volume = with(app, |b| b.get(tid).map_or(1.0, |t| t.volume));
                    let _ = wv.eval(format!("window.__seekVolume&&__seekVolume({volume})"));
                    // Seen for the first time: now its video may start.
                    if let Some((_, muted)) = waited.iter().find(|(t, _)| *t == tid) {
                        webview2::let_play(&wv, *muted);
                    }
                }
            }
        }
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.set_focus();
    } else if with(app, |b| b.get(id).map_or(false, |t| t.is_start())) {
        // Typing on the Start page goes to the interface.
        if let Some(ui) = app.get_webview(&ui_of(&with(app, |b| b.cur().to_string()))) {
            let _ = ui.set_focus();
        }
    }
    changed(app);
    // The floating dock stays above the page just shown.
    if let Some(win) = with(app, |b| b.get(id).map(|t| t.win().to_string())) {
        crate::island::sync(app, &win);
    }
    picture_soon(app, id, 1500);
}

/// The hover preview's picture of a tab, taken a moment from now if the tab
/// is still on screen then (a hidden page draws nothing to take).
pub fn picture_soon<R: Runtime>(app: &AppHandle<R>, id: u64, ms: u64) {
    if !crate::settings::get().tab_previews {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let visible = with(&app, |b| b.on_screen(id) && !b.state_of(b.get(id).map_or(MAIN, |t| t.win())).map_or(true, |w| w.covered));
        if !visible {
            return;
        }
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            if let Ok(size) = wv.size() {
                let scale = wv.window().scale_factor().unwrap_or(1.0);
                let s = size.to_logical::<f64>(scale);
                webview2::thumbnail(&wv, id, s.width, s.height);
            }
        }
    });
}

/// The small window an extension opens (Bitwarden's "unlock", a wallet's "allow
/// this?"). WebView2 doesn't say whether it asked for a window or a tab: its address does.
pub fn is_extension_window(url: &tauri::Url) -> bool {
    let rest = url.as_str().to_ascii_lowercase();
    url.scheme() == "chrome-extension" && ["popout", "popup=", "popup.html", "notification", "prompt"].iter().any(|w| rest.contains(w))
}

/// Sign-in pages that are opened as popups and talk back to their opener.
pub fn is_sign_in(url: &tauri::Url) -> bool {
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    [
        "accounts.google.com",
        "login.microsoftonline.com",
        "login.live.com",
        "appleid.apple.com",
        "www.facebook.com",
        "github.com",
        "discord.com",
        "api.twitter.com",
        "x.com",
        "auth0.com",
    ]
    .iter()
    .any(|h| host == *h || host.ends_with(&format!(".{h}")))
        && (url.path().contains("auth") || url.path().contains("login") || url.path().contains("signin") || url.path().contains("oauth") || host.starts_with("accounts.") || host.starts_with("login."))
}

/// Most popup windows open at once, and most windows and tabs one page may open
/// in ten seconds: a page can't bury the screen.
const MOST_POPUPS: usize = 8;
const MOST_OPENS: usize = 20;

/// May this page open one more window or tab now?
pub fn may_open(opener: u64) -> bool {
    static SEEN: Mutex<Vec<(u64, std::time::Instant)>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap();
    seen.retain(|(_, at)| at.elapsed().as_secs() < 10);
    if seen.iter().filter(|(id, _)| *id == opener).count() >= MOST_OPENS {
        return false;
    }
    seen.push((opener, std::time::Instant::now()));
    true
}

/// A popup's size and place as its page asked for them, kept usable: not tiny,
/// not bigger than a screen, and wholly on one (None: centred). Screens are
/// (x, y, width, height); all in the same units.
fn popup_place(size: (f64, f64), at: Option<(f64, f64)>, screens: &[(f64, f64, f64, f64)]) -> ((f64, f64), Option<(f64, f64)>) {
    let on = at.and_then(|(x, y)| screens.iter().find(|s| x >= s.0 && x < s.0 + s.2 && y >= s.1 && y < s.1 + s.3));
    let (sw, sh) = on.or(screens.first()).map_or((1280.0, 720.0), |s| (s.2, s.3));
    // Room for the title bar and the taskbar.
    let w = size.0.min(sw - 20.0).max(260.0);
    let h = size.1.min(sh - 90.0).max(180.0);
    let place = on.zip(at).map(|(s, (x, y))| (x.min(s.0 + s.2 - w).max(s.0), y.min(s.1 + s.3 - h - 80.0).max(s.1)));
    ((w, h), place)
}

/// The title a page gives itself, kept to a sane length.
fn page_title(title: &str) -> String {
    title.chars().take(300).collect()
}

/// A popup's title: its site first, which the page can't change, so it can't
/// pass for another site or for a window of Windows.
fn popup_title(url: &str, title: &str) -> String {
    let url = tauri::Url::parse(url).ok();
    // An extension you added: its address would only be 32 odd letters.
    if url.as_ref().is_some_and(|u| u.scheme() == "chrome-extension") {
        return if title.trim().is_empty() { "Extension".into() } else { page_title(title) };
    }
    let host = url.as_ref().and_then(|u| u.host_str()).unwrap_or("about:blank");
    if title.trim().is_empty() { host.to_string() } else { format!("{host} - {}", page_title(title)) }
}

/// The size a page gave the window it opens: then it's a popup, not a tab.
pub fn popup_size(_opener: u64, features: &tauri::webview::NewWindowFeatures) -> Option<(f64, f64)> {
    #[cfg(target_os = "linux")]
    if let Some(size) = webview2::popup_size(_opener) {
        return Some(size);
    }
    features.size().map(|s| (s.width, s.height))
}

/// Ctrl+wheel, Ctrl+plus/minus/0 and pinching zoom a page. Only WebView2 does it
/// itself: on Linux and the Mac Seek handles the keys (webview2::engine_key).
pub const PAGE_ZOOM: bool = cfg!(windows);

/// How a page's request for a new window came.
pub enum Asked {
    /// Through Tauri, which links the new window to its page by itself.
    Tauri(tauri::webview::NewWindowFeatures),
    /// Kept by webview2::new_windows; `at`: the place the page wants.
    #[cfg(windows)]
    Kept { key: u64, at: Option<(f64, f64)> },
}

/// A popup window for window.open() that keeps its link to the page that
/// opened it, closes when the page calls window.close(), and fills passwords.
pub fn popup_window<R: Runtime>(app: &AppHandle<R>, opener: u64, url: tauri::Url, asked: Asked, size: Option<(f64, f64)>, private: bool, profile: Option<[u8; 16]>) -> Result<tauri::WebviewWindow<R>, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    if app.webview_windows().keys().filter(|l| l.starts_with("popup-")).count() >= MOST_POPUPS {
        return Err("too many popups open".into());
    }
    let label = format!("popup-{}", N.fetch_add(1, Ordering::Relaxed));
    let place = match &asked {
        Asked::Tauri(f) => f.position().map(|p| (p.x, p.y)),
        #[cfg(windows)]
        Asked::Kept { at, .. } => *at,
    };
    let sized = size.map(|(w, h)| {
        // A side the page left out (Linux says 0 for it).
        let size = (if w < 100.0 { 520.0 } else { w }, if h < 100.0 { 680.0 } else { h });
        let screens: Vec<_> = app
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(|m| {
                let k = m.scale_factor();
                (m.position().x as f64 / k, m.position().y as f64 / k, m.size().width as f64 / k, m.size().height as f64 / k)
            })
            .collect();
        popup_place(size, place, &screens)
    });
    // Where it really is, for its title.
    let page = std::sync::Arc::new(Mutex::new(url.to_string()));
    let page_now = page.clone();
    let mut b = tauri::WebviewWindowBuilder::new(app, label, WebviewUrl::External("about:blank".parse().map_err(|e| format!("{e}"))?))
        .title(popup_title(url.as_str(), ""))
        .on_navigation({
            let app = app.clone();
            move |url| !crate::omnibox::is_internal(url) && !own_page(&app, url.as_str())
        })
        .incognito(private)
        // Tauri's file-drop catcher would take the page's own drag and drop away (Windows).
        .disable_drag_drop_handler()
        .zoom_hotkeys_enabled(PAGE_ZOOM)
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars())
        .initialization_script(webview2::FILL_JS)
        .on_page_load(move |w, load| {
            if load.event() == PageLoadEvent::Started {
                let url = load.url().to_string();
                let _ = w.set_title(&popup_title(&url, ""));
                *page_now.lock().unwrap() = url;
            }
        })
        .on_document_title_changed(move |w, title| {
            let url = page.lock().unwrap().clone();
            let _ = w.set_title(&popup_title(&url, &title));
        });
    #[cfg(windows)]
    let mut kept = None;
    b = match asked {
        Asked::Tauri(f) => b.window_features(f),
        #[cfg(windows)]
        Asked::Kept { key, .. } => {
            kept = Some(key);
            b.with_environment(webview2::window_env(app, key)?.0)
        }
    };
    #[cfg(target_os = "macos")]
    {
        b = b.user_agent(webview2::agent());
    }
    // Links into new windows, in the popup itself ("Forgot your password?").
    #[cfg(not(windows))]
    {
        let app = app.clone();
        b = b.on_new_window(move |url, features| new_window_here(&app, opener, url, features, private, profile));
    }
    b = match sized {
        Some(((w, h), Some((x, y)))) => b.inner_size(w, h).position(x, y),
        Some(((w, h), None)) => b.inner_size(w, h).center(),
        None => b.inner_size(520.0, 680.0).center(),
    };
    // Same logins as the page that opened it (a space with separate logins).
    if let Some(p) = profile {
        b = b.profile_identifier(p);
    }
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    let w = b.build().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    if let Some(key) = kept {
        if let Err(e) = webview2::become_window(w.as_ref(), key) {
            let _ = w.close();
            return Err(e);
        }
    }
    webview2::close_with_page(&w);
    webview2::popup_passwords(&w, opener);
    webview2::full_screen_key(&w);
    #[cfg(windows)]
    {
        crate::pagelook::window(&w);
        webview2::new_windows(w.as_ref(), app.clone(), opener);
        if is_extension_window(&url) {
            webview2::stay_in_place(&w);
        }
        if let Some(key) = kept {
            webview2::open_window(app, key);
        }
    }
    Ok(w)
}

/// Links that ask for a new window open as a new tab beside this one.
/// Real popups (window.open with a size) and sign-in pages (Google,
/// Microsoft, Apple...) get a popup window instead: they need to stay
/// tied to the page that opened them (window.opener), or "Sign in with
/// Google" ends on a blank white page. (On Windows tabs stay tied to it too:
/// window_asked.)
#[cfg(not(windows))]
use tauri::webview::NewWindowResponse;
#[cfg(not(windows))]
fn new_window_here<R: Runtime>(app: &AppHandle<R>, id: u64, url: tauri::Url, features: tauri::webview::NewWindowFeatures, private: bool, profile: Option<[u8; 16]>) -> NewWindowResponse<R> {
    let app = app.clone();
    let size = popup_size(id, &features);
    if !may_open(id) {
        return NewWindowResponse::Deny;
    }
    #[cfg(target_os = "macos")]
    if webview2::window_for_other_app(&app, url.as_str()) {
        return NewWindowResponse::Deny;
    }
    if size.is_some() || is_sign_in(&url) {
        match popup_window(&app, id, url.clone(), Asked::Tauri(features), size, private, profile) {
            Ok(window) => return NewWindowResponse::Create { window },
            Err(e) => eprintln!("popup: {e}"),
        }
    }
    tauri::async_runtime::spawn(async move {
        open_from_link(&app, id, url.to_string(), private);
    });
    NewWindowResponse::Deny
}

/// The only place a page's webview is made. All share the app's one WebView2
/// user-data folder, so they share one browser process. `asked`: it becomes the
/// window another page is opening (window_asked), which brings its own address.
fn make_webview<R: Runtime>(
    app: &AppHandle<R>,
    id: u64,
    url: &str,
    area: (f64, f64, f64, f64),
    private: bool,
    asked: Option<u64>,
) -> Result<Webview<R>, String> {
    let (win, profile, muted, volume, place) = with(app, |b| {
        // A new page is silent, whatever the one before it was doing.
        if let Some(t) = b.get_mut(id) {
            t.audible = false;
            t.media = Default::default();
        }
        let t = b.get(id);
        let profile = t.and_then(|t| b.spaces.iter().find(|s| s.id == t.space)).and_then(|s| s.profile());
        (t.map_or(MAIN.to_string(), |t| t.win().to_string()), profile, t.is_some_and(|t| t.muted || t.quiet), t.map_or(1.0, |t| t.volume), t.and_then(|t| t.video.as_ref()?.script(url)))
    });
    let window = app.get_window(&win).ok_or("no window")?;
    if let Some(old) = app.get_webview(&tab::label(id)) {
        let _ = old.close();
    }
    let parsed = if asked.is_some() { "about:blank" } else { url }.parse().map_err(|e| format!("{e}"))?;

    let on_title = app.clone();
    let on_load = app.clone();
    let builder = WebviewBuilder::new(tab::label(id), WebviewUrl::External(parsed))
        .incognito(private)
        // Tauri's file-drop catcher would take the page's own drag and drop away (Windows).
        .disable_drag_drop_handler()
        .zoom_hotkeys_enabled(PAGE_ZOOM)
        // Seek's own interface never opens in a tab.
        .on_navigation({
            let app = app.clone();
            move |url| !crate::omnibox::is_internal(url) && !own_page(&app, url.as_str())
        })
        // Set before the first page starts loading (prepare() below comes too
        // late for it), so passwords and cards work on a tab's first page too.
        .initialization_script(webview2::FILL_JS)
        // Before media.js, which takes it: where you were in the page's video.
        .initialization_script(place.unwrap_or_default())
        .initialization_script(webview2::MEDIA_JS)
        .initialization_script(webview2::FINDKEY_JS)
        .initialization_script(webview2::TYPED_JS)
        // Site CSS, hidden elements, dark pages: also on the tab's first page
        // (prepare() re-registers it with fresh styles when they change).
        .initialization_script(&webview2::tab_script(false, volume))
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars())
        .on_document_title_changed(move |_wv, title| {
            let title = page_title(&title);
            let url = with(&on_title, |b| {
                // Not the last words of a page that was just closed.
                b.get_mut(id).filter(|t| t.state != State::Asleep).map(|t| {
                    t.title = title.clone();
                    (t.url.clone(), t.private)
                })
            });
            if let Some((url, false)) = url {
                crate::history::retitle(&url, &title);
            }
            changed(&on_title);
        })
        .on_page_load(move |wv, payload| {
            let url = payload.url().to_string();
            let started = payload.event() == PageLoadEvent::Started;
            let info = with(&on_load, |b| {
                b.get_mut(id).filter(|t| t.state != State::Asleep).map(|t| {
                    t.loading = started;
                    t.url = url.clone();
                    if started {
                        t.reader = false;
                        t.media = Default::default();
                        t.holds = false;
                        t.live = false;
                    }
                    (t.title.clone(), t.private)
                })
            });
            if !started {
                if let Some((title, false)) = &info {
                    crate::history::visit(&url, title);
                }
            }
            webview2::page_css(&wv, &url);
            // A tab's first page can come before the script that runs ahead of
            // pages is in place: there it goes in now, or once it's loaded.
            if with(&on_load, |b| b.get(id).is_some_and(|t| t.quiet)) {
                let _ = wv.eval(webview2::HOLD_JS);
            }
            if started {
                webview2::end_picker(id);
                webview2::drop_permissions(&on_load, crate::permissions::left(id));
                #[cfg(windows)]
                crate::boxes::left(&on_load, id);
                webview2::apply_zoom(&wv, &url);
            }
            changed(&on_load);
            if !started {
                picture_soon(&on_load, id, 1200);
                page_language(&on_load, id);
                crate::control::page_loaded(&on_load, id);
            }
        });
    #[cfg(target_os = "macos")]
    let builder = builder.user_agent(webview2::agent());
    #[cfg(not(windows))]
    let builder = {
        let on_new = app.clone();
        builder.on_new_window(move |url, features| new_window_here(&on_new, id, url, features, private, profile))
    };
    // The window another page asked for lives in that page's environment.
    #[cfg(windows)]
    let builder = match asked {
        Some(key) => builder.with_environment(webview2::window_env(app, key)?.0),
        None => builder,
    };

    let builder = own_storage(builder);
    // A space with separate logins: its own WebView2 profile (same browser
    // process, its own cookies and storage). Private tabs stay incognito.
    let builder = match profile.filter(|_| !private) {
        Some(p) => separate_logins(app, builder, p),
        None => builder,
    };
    #[cfg(target_os = "macos")]
    let builder = if private { builder } else { crate::macext::equip(app, builder, url, profile) };
    let wv = add_page(app, &window, builder, area, id, asked)?;
    #[cfg(windows)]
    webview2::new_windows(&wv, app.clone(), id);
    if let Some(key) = asked {
        webview2::open_window(app, key);
    }
    if muted {
        webview2::set_muted(&wv, true);
    }
    Ok(wv)
}

/// A page's cookies and storage: a profile (or a test copy) has its own folder.
/// The Mac keeps them by a name instead, so the folder's address becomes one.
pub fn own_storage<R: Runtime>(builder: WebviewBuilder<R>) -> WebviewBuilder<R> {
    let Some(dir) = crate::bench::webview_dir() else { return builder };
    #[cfg(target_os = "macos")]
    let builder = match storage_id() {
        Some(id) => builder.profile_identifier(id),
        None => builder,
    };
    builder.data_directory(dir)
}

/// That name, on the Mac. None: the usual one.
#[cfg(target_os = "macos")]
pub fn storage_id() -> Option<[u8; 16]> {
    use sha2::Digest;
    let hash = sha2::Sha256::digest(crate::bench::webview_dir()?.to_string_lossy().as_bytes());
    Some(hash[..16].try_into().unwrap_or_default())
}

/// How Seek's own windows look: no title bar of the system's; the interface
/// draws its buttons. On the Mac the system's three buttons stay, over the
/// interface (os.js makes room), so its window is round and goes full screen
/// like any other.
pub fn frame<'a, R: Runtime, M: Manager<R>>(wb: tauri::window::WindowBuilder<'a, R, M>) -> tauri::window::WindowBuilder<'a, R, M> {
    #[cfg(target_os = "macos")]
    let wb = wb.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    #[cfg(not(target_os = "macos"))]
    let wb = wb.decorations(false);
    wb.transparent(true).shadow(true)
}

/// What Seek's interface needs from the engine, once per webview.
pub fn interface_made<R: Runtime>(_wv: &Webview<R>) {
    #[cfg(target_os = "macos")]
    webview2::prepare_interface(_wv);
    #[cfg(windows)]
    {
        webview2::apply_theme(_wv);
        crate::pagelook::interface(_wv);
    }
}

#[cfg(windows)]
/// A page on your everyday logins that is awake, where extensions run (a
/// private tab and a space with its own logins have none).
pub fn plain_page<R: Runtime>(app: &AppHandle<R>) -> Option<Webview<R>> {
    let ids = with(app, |b| {
        let apart = |t: &tab::Tab| t.private || b.spaces.iter().any(|s| s.id == t.space && s.profile().is_some());
        b.tabs.iter().filter(|t| !apart(t)).map(|t| t.id).collect::<Vec<_>>()
    });
    ids.into_iter().find_map(|id| app.get_webview(&tab::label(id)))
}

/// Puts a page's webview on its own cookies and storage.
pub fn separate_logins<R: Runtime>(app: &AppHandle<R>, builder: WebviewBuilder<R>, id: [u8; 16]) -> WebviewBuilder<R> {
    // WebKitGTK has no profiles inside one folder: another folder is the same thing.
    if cfg!(target_os = "linux") {
        let base = crate::bench::webview_dir().or_else(|| app.path().app_local_data_dir().ok());
        if let Some(base) = base {
            let name: String = id.iter().map(|b| format!("{b:02x}")).collect();
            return builder.data_directory(base.join("logins").join(name));
        }
    }
    builder.profile_identifier(id)
}

/// Adds a page's webview to a window and gives it all of Seek's own parts.
pub fn add_page<R: Runtime>(app: &AppHandle<R>, window: &tauri::Window<R>, builder: WebviewBuilder<R>, area: (f64, f64, f64, f64), id: u64, asked: Option<u64>) -> Result<Webview<R>, String> {
    let (at, size) = (LogicalPosition::new(area.0, area.1), LogicalSize::new(area.2, area.3));
    #[cfg(windows)]
    {
        // In one go on the main thread: the engine only lets Seek ask a page's
        // questions (boxes.rs) from the next page on, so it's told before the
        // first one starts, and that can't happen while this runs.
        let (tx, rx) = std::sync::mpsc::channel();
        let (handle, window, plain) = (app.clone(), window.clone(), asked.is_none());
        app.run_on_main_thread(move || {
            let made = window.add_child(builder, at, size).map_err(|e| e.to_string());
            if let (Ok(wv), true) = (&made, plain) {
                boxes_for(wv, &handle, id);
            }
            let _ = tx.send(made);
        })
        .map_err(|e| e.to_string())?;
        let wv = rx.recv().map_err(|e| e.to_string())??;
        // Before prepare(): becoming a page's new window swaps the engine's page inside.
        if let Some(key) = asked {
            webview2::apply_settings(&wv);
            if let Err(e) = webview2::become_window(&wv, key) {
                let _ = wv.close();
                return Err(e);
            }
            boxes_for(&wv, app, id);
        }
        webview2::prepare(&wv, app.clone(), id);
        Ok(wv)
    }
    // In one go on the main thread: WebKit starts loading right away, and the
    // ad blocker and Seek's scripts must be there before the first answer is.
    #[cfg(not(windows))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let (handle, window) = (app.clone(), window.clone());
        app.run_on_main_thread(move || {
            let made = window.add_child(builder, at, size).map_err(|e| e.to_string());
            if let Ok(wv) = &made {
                webview2::prepare(wv, handle, id);
            }
            let _ = tx.send(made);
        })
        .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    }
}

/// Not for the AI chat's own window: it has no interface to ask in.
#[cfg(windows)]
fn boxes_for<R: Runtime>(wv: &Webview<R>, app: &AppHandle<R>, id: u64) {
    if id != crate::assistant::ID {
        crate::boxes::prepare(wv, app.clone(), id);
    }
}

pub fn navigate<R: Runtime>(app: &AppHandle<R>, input: &str) {
    let url = crate::omnibox::resolve_now(input);
    if url.is_empty() || to_other_app(&url) {
        return;
    }
    let active = with(app, |b| b.active);
    let Some(id) = active else {
        open(app, url, false, false);
        return;
    };
    match app.get_webview(&tab::label(id)) {
        Some(wv) => {
            if let Ok(parsed) = url.parse() {
                let _ = wv.navigate(parsed);
            }
            uncover(app, true);
            let _ = wv.set_focus();
        }
        None => {
            with(app, |b| {
                if let Some(t) = b.get_mut(id) {
                    t.url = url;
                    t.state = State::Unloaded;
                }
            });
            select(app, id);
        }
    }
}

// ---------------------------------------------------------------- windows

/// Opens a new Seek window, with its own column and no tabs yet (it shows the
/// new-tab screen). `at`: a screen point (physical pixels) to put it near,
/// e.g. where a tab was dropped. Off the main thread only: it waits on it.
pub fn new_window<R: Runtime>(app: &AppHandle<R>, at: Option<(f64, f64)>, space: Option<u64>) -> Result<String, String> {
    let label = with(app, |b| {
        b.next_win = b.next_win.max(1) + 1;
        format!("win-{}", b.next_win)
    });
    let main = app.get_window(MAIN);
    let scale = main.as_ref().and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
    let size = main
        .as_ref()
        .and_then(|w| w.inner_size().ok())
        .map(|s| s.to_logical::<f64>(scale))
        .unwrap_or(LogicalSize::new(1180.0, 780.0));
    let mut wb = frame(tauri::window::WindowBuilder::new(app, &label))
        .title("Seek")
        .inner_size(size.width.max(800.0), size.height.max(560.0))
        .min_inner_size(640.0, 420.0);
    wb = match (at, main.as_ref().and_then(|w| w.outer_position().ok())) {
        // Under the pointer, the way the tab was held.
        (Some((x, y)), _) => {
            // Kept on the screen it was dropped on.
            let (mut lx, mut ly) = ((x / scale - 120.0).max(0.0), (y / scale - 24.0).max(0.0));
            if let Ok(Some(m)) = app.monitor_from_point(x, y) {
                let (mp, ms, ms_scale) = (m.position(), m.size(), m.scale_factor());
                let (mx, my) = (mp.x as f64 / ms_scale, mp.y as f64 / ms_scale);
                let (mw, mh) = (ms.width as f64 / ms_scale, ms.height as f64 / ms_scale);
                lx = lx.min(mx + mw - size.width.max(800.0)).max(mx);
                ly = ly.min(my + mh - size.height.max(560.0) - 40.0).max(my);
            }
            wb.position(lx, ly)
        }
        // A little down and right of the main window.
        (None, Some(p)) => {
            let p = p.to_logical::<f64>(scale);
            let n = with(app, |b| b.others.len()) as f64;
            wb.position(p.x + 32.0 * (n + 1.0), p.y + 32.0 * (n + 1.0))
        }
        _ => wb.center(),
    };
    let window = wb.build().map_err(|e| e.to_string())?;
    with(app, |b| {
        let active_space = space.filter(|s| b.spaces.iter().any(|x| x.id == *s)).unwrap_or(b.active_space);
        b.others.push(WinState { label: label.clone(), active_space, active: None, covered: false, peek: false });
    });
    crate::glass(app, crate::settings::get().glass);
    let inner = window.inner_size().map(|s| s.to_logical::<f64>(window.scale_factor().unwrap_or(1.0))).unwrap_or(size);
    let mut ui = WebviewBuilder::new(ui_of(&label), WebviewUrl::App("index.html".into()))
        .transparent(true)
        .on_navigation(|url| crate::omnibox::is_interface(url))
        // Tabs are dragged with the page's own drag and drop (see main.rs).
        .disable_drag_drop_handler()
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
    if let Some(dir) = crate::bench::webview_dir() {
        ui = ui.data_directory(dir);
    }
    if let Some(p) = crate::interface::profile() {
        ui = ui.profile_identifier(p);
    }
    let ui = window
        .add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(inner.width, inner.height))
        .map_err(|e| e.to_string())?;
    interface_made(&ui);
    let app2 = app.clone();
    let l2 = label.clone();
    window.on_window_event(move |e| match e {
        tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } => {
            crate::winplace::moved(&app2);
            layout_window(&app2, &l2);
        }
        tauri::WindowEvent::Moved(_) => crate::winplace::moved(&app2),
        tauri::WindowEvent::Focused(true) => {
            crate::profiles::used();
            focus_window(&app2, &l2);
            let app = app2.clone();
            tauri::async_runtime::spawn(async move { crate::commands::profile_catch_up(&app) });
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            // Its tabs close first (Ctrl+Shift+T brings them back), then the window.
            api.prevent_close();
            let app = app2.clone();
            let l = l2.clone();
            tauri::async_runtime::spawn(async move { close_window(&app, &l) });
        }
        _ => {}
    });
    let _ = window.set_focus();
    changed(app);
    Ok(label)
}

/// Closes a Seek window other than the main one, with its tabs.
pub fn close_window<R: Runtime>(app: &AppHandle<R>, win: &str) {
    if win == MAIN {
        return;
    }
    crate::assistant::window_closing(app, win);
    let ids: Vec<u64> = with(app, |b| b.tabs.iter().filter(|t| t.win() == win).map(|t| t.id).collect());
    with(app, |b| {
        if b.cur() == win {
            b.focus(MAIN);
        }
        b.others.retain(|w| w.label != win);
        for id in &ids {
            if let Some(i) = b.tabs.iter().position(|t| t.id == *id) {
                let t = b.tabs.remove(i);
                if !t.private && !t.is_start() {
                    b.closed.push((t.url, t.title, t.space, t.video));
                }
            }
        }
        let n = b.closed.len();
        if n > 50 {
            b.closed.drain(..n - 50);
        }
    });
    for id in ids {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let _ = wv.close();
        }
    }
    if let Some(w) = app.get_window(win) {
        let _ = w.destroy();
    }
    changed(app);
}

/// The Seek window under a screen point (physical pixels), if any.
fn window_at<R: Runtime>(app: &AppHandle<R>, x: f64, y: f64) -> Option<String> {
    // The window really on top at that point (windows overlap).
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, WindowFromPoint, GA_ROOT};
        let top = unsafe { GetAncestor(WindowFromPoint(POINT { x: x as i32, y: y as i32 }), GA_ROOT) };
        let hit = with(app, |b| b.windows()).into_iter().find(|l| {
            app.get_window(l).and_then(|w| w.hwnd().ok()).map_or(false, |h| h.0 as usize == top.0 as usize)
        });
        if hit.is_some() {
            return hit;
        }
    }
    with(app, |b| b.windows()).into_iter().find(|l| {
        let Some(w) = app.get_window(l) else { return false };
        if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(true) {
            return false;
        }
        match (w.outer_position(), w.outer_size()) {
            (Ok(p), Ok(s)) => x >= p.x as f64 && x < p.x as f64 + s.width as f64 && y >= p.y as f64 && y < p.y as f64 + s.height as f64,
            _ => false,
        }
    })
}

/// Moves a webview to another window, on the main thread. Tauri's own call
/// holds a lock of that webview while it waits for the main thread; from any
/// other thread, a window event that places the same webview at that moment
/// (Resized) waits for the lock, and all of Seek stands still for good.
pub fn reparent<R: Runtime>(app: &AppHandle<R>, wv: &Webview<R>, to: &tauri::Window<R>) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (wv, to) = (wv.clone(), to.clone());
    app.run_on_main_thread(move || {
        let _ = tx.send(wv.reparent(&to).map_err(|e| e.to_string()));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// Moves a tab, page and all (no reload), into another Seek window, where it
/// comes to the front. The window it left shows its next tab.
pub fn move_to_window<R: Runtime>(app: &AppHandle<R>, id: u64, target: &str) -> Result<(), String> {
    let Some(src) = with(app, |b| b.get(id).map(|t| t.win().to_string())) else { return Err("No such tab.".into()) };
    if src == target {
        select(app, id);
        return Ok(());
    }
    let win = app.get_window(target).ok_or("That window is gone.")?;
    let next = with(app, |b| {
        let space = b.get(id)?.space;
        let half = b.other_half(id);
        for s in b.spaces.iter_mut() {
            if s.split.map_or(false, |(x, y, _)| x == id || y == id) {
                s.split = None;
            }
        }
        let was_front = b.state_of(&src).map_or(false, |w| w.active == Some(id));
        let t = b.get_mut(id)?;
        t.window = (target != MAIN).then(|| target.to_string());
        t.pin(false);
        t.group = None;
        b.prune_groups();
        if !was_front {
            return half.map(Some);
        }
        b.set_active_of(&src, None);
        if half.is_some() {
            return Some(half);
        }
        Some(b.tabs.iter().find(|t| t.space == space && t.win() == src && !t.only_icon()).map(|t| t.id))
    });
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.hide();
        let _ = reparent(app, &wv, &win);
    }
    // The window it left.
    if let Some(next) = next {
        let back = with(app, |b| b.cur().to_string());
        focus_window(app, &src);
        match next {
            Some(n) => select(app, n),
            None => changed(app),
        }
        focus_window(app, &back);
    }
    // The window it went to.
    focus_window(app, target);
    with(app, |b| {
        let space = b.get(id).map(|t| t.space);
        if let Some(space) = space {
            b.active_space = space;
        }
    });
    select(app, id);
    let _ = win.unminimize();
    let _ = win.set_focus();
    layout(app);
    // Its last tab went: an extra window doesn't stay behind empty.
    if src != MAIN && with(app, |b| !b.tabs.iter().any(|t| t.win() == src)) {
        close_window(app, &src);
    }
    Ok(())
}

/// A tab dragged out of a column and dropped at a screen point (physical
/// pixels), or "Move to new window" (no point). Over another Seek window it
/// joins that window; anywhere else it gets a new window of its own, like
/// Chrome. The only tab of a window just moves the window there.
pub fn detach<R: Runtime>(app: &AppHandle<R>, id: u64, at: Option<(f64, f64)>) -> Result<(), String> {
    let Some(src) = with(app, |b| b.get(id).map(|t| t.win().to_string())) else { return Err("No such tab.".into()) };
    if let Some((x, y)) = at {
        match window_at(app, x, y) {
            Some(target) if target != src => return move_to_window(app, id, &target),
            Some(_) => return Ok(()), // dropped back on its own window
            None => {}
        }
        let alone = with(app, |b| b.tabs.iter().filter(|t| t.win() == src).count() == 1);
        if alone {
            if let Some(w) = app.get_window(&src) {
                let _ = w.set_position(tauri::PhysicalPosition::new((x - 160.0).max(0.0) as i32, (y - 30.0).max(0.0) as i32));
                let _ = w.set_focus();
            }
            return Ok(());
        }
    }
    let space = with(app, |b| b.get(id).map(|t| t.space));
    let label = new_window(app, at, space)?;
    move_to_window(app, id, &label)
}

/// "Move to main window" from a tab's menu.
pub fn attach<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let _ = move_to_window(app, id, MAIN);
}

pub fn close<R: Runtime>(app: &AppHandle<R>, id: u64) {
    // The Mac's WebKit crashes when a page goes while it is full screen.
    #[cfg(target_os = "macos")]
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let a = app.clone();
        if webview2::leave_fullscreen(&wv, move || close_now(&a, id)) {
            return;
        }
    }
    close_now(app, id)
}

fn close_now<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if with(app, |b| b.fullscreen == Some(id)) {
        page_fullscreen(app, id, false);
    }
    // A tab of another window: that window shows its next tab.
    focus_tab_window(app, id);
    let next = with(app, |b| b.take_away(id));
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.close();
    }
    crate::preview::forget(id);
    page_hung(app, id, false);
    crate::trouble::forget(id);
    match next {
        Some(n) => select(app, n),
        None => changed(app),
    }
}

/// The page's own language (<html lang="...">), read once it has loaded, so
/// the field can offer Translate when it isn't yours.
fn page_language<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(wv) = app.get_webview(&tab::label(id)) else { return };
        let params = serde_json::json!({ "expression": "document.documentElement.lang || \"\"", "returnByValue": true }).to_string();
        let Ok(json) = webview2::cdp(&wv, "Runtime.evaluate", params, std::time::Duration::from_secs(3)) else { return };
        let lang = serde_json::from_str::<serde_json::Value>(&json)
            .ok()
            .and_then(|v| v["result"]["value"].as_str().map(|s| s.chars().take(20).collect::<String>()))
            .unwrap_or_default();
        if with(&app, |b| b.get(id).map_or(false, |t| t.lang != lang)) {
            update_tab(&app, id, |t| t.lang = lang);
        }
    });
}

/// A page went full screen (a video's full-screen button) or left it: its
/// window goes full screen too and the page gets all of it.
pub fn page_fullscreen<R: Runtime>(app: &AppHandle<R>, id: u64, on: bool) {
    if id == crate::assistant::ID {
        return crate::assistant::fullscreen(app, on);
    }
    let win = with(app, |b| {
        let w = b.get(id)?.win().to_string();
        if on {
            b.fullscreen = Some(id);
        } else if b.fullscreen == Some(id) {
            b.fullscreen = None;
        }
        Some(w)
    });
    let Some(win) = win else { return };
    if on {
        if let Some((a,b,_))=with(app,|state|state.partner(id)) {
            let other=if a==id{b}else{a};
            if let Some(view)=app.get_webview(&tab::label(other)){let _=view.hide();}
        }
    }
    let inside = stays_inside(app, id);
    if let Some(w) = app.get_window(&win) {
        if is_full(&win) {
            // After F11 the window stays full screen when the video ends. Said
            // again: on Windows Tauri itself just ended it with the video.
            let _ = w.set_fullscreen(true);
        } else if !inside || (!on && w.is_fullscreen().unwrap_or(false)) {
            let _ = w.set_fullscreen(on);
        }
    }
    layout_window(app, &win);
    crate::island::sync(app, &win);
    let _ = app.emit_to(ui_of(&win).as_str(), "fullscreen", on);
}

/// "Windowed YouTube fullscreen": its videos fill Seek's window, not the monitor.
fn stays_inside<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    crate::settings::get().youtube_windowed && with(app, |b| {
        let host = b.get(id).map(|t| crate::sites::host_of(&t.url)).unwrap_or_default();
        ["youtube.com", "youtube-nocookie.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
    })
}

/// Windows made full screen with F11 (any of Seek's, by label). Apart from
/// `Browser::fullscreen`, which is a page's own full screen (a video).
static FULL: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn is_full(win: &str) -> bool {
    FULL.lock().unwrap().iter().any(|w| w == win)
}

fn set_full(win: &str, on: bool) {
    let mut f = FULL.lock().unwrap();
    f.retain(|w| w != win);
    if on {
        f.push(win.to_string());
    }
}

/// F11: the window you're in goes full screen, or comes back. In a Seek window
/// the column and the bar tuck away; pointing at their edge brings them out.
pub fn toggle_full<R: Runtime>(app: &AppHandle<R>, win: &str) {
    let (app, win) = (app.clone(), win.to_string());
    // Asks the window things: not from inside a key event on the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let Some(w) = app.get_window(&win) else { return };
        #[cfg(target_os = "macos")]
        for wv in w.webviews() {
            // A video has a screen of its own there: only that ends.
            if webview2::leave_fullscreen(&wv, || {}) {
                return;
            }
        }
        let on = !w.is_fullscreen().unwrap_or(false);
        // Before the window changes size, which lays it out again.
        set_full(&win, on);
        let _ = w.set_fullscreen(on);
        if !on {
            // A video that has the window ends with it, unless it only ever had Seek's window.
            let video = with(&app, |b| b.fullscreen.filter(|id| b.get(*id).is_some_and(|t| t.win() == win)));
            match video.filter(|id| !stays_inside(&app, *id)) {
                Some(id) => end_page_fullscreen(&app, id),
                None => crate::assistant::left_full(&app, &win),
            }
        }
        full_changed(&app, &win, on);
    });
}

/// Back from F11, done when this returns. Off the main thread only.
pub fn leave_full<R: Runtime>(app: &AppHandle<R>, win: &str) {
    set_full(win, false);
    if let Some(w) = app.get_window(win) {
        let _ = w.set_fullscreen(false);
    }
    full_changed(app, win, false);
}

fn full_changed<R: Runtime>(app: &AppHandle<R>, win: &str, on: bool) {
    if win != MAIN && !win.starts_with("win-") {
        return;
    }
    crate::island::full(app, win, on);
    set_peek(app, win, false);
    let _ = app.emit_to(ui_of(win).as_str(), "full-screen", on);
    layout_window(app, win);
}

/// The system can end full screen too (the Mac's green button, a Linux
/// desktop's own key): then the column and the bar come back as well.
fn check_full<R: Runtime>(app: &AppHandle<R>, win: &str) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !is_full(win) || BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let (app, win) = (app.clone(), win.to_string());
    std::thread::spawn(move || {
        // The window says so only once it's done moving.
        std::thread::sleep(std::time::Duration::from_millis(1500));
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
        if is_full(&win) && app.get_window(&win).is_some_and(|w| !w.is_fullscreen().unwrap_or(true)) {
            set_full(&win, false);
            full_changed(&app, &win, false);
        }
    });
}

/// Another tab comes to the front of a window whose page is full screen (a
/// video, then Ctrl+Tab): that ends, or the new page would get no place.
fn end_fullscreen<R: Runtime>(app: &AppHandle<R>, next: u64) {
    let old = with(app, |b| b.fullscreen.filter(|f| *f != next && b.get(*f).map(|t| t.win()) == b.get(next).map(|t| t.win())));
    if let Some(old) = old {
        end_page_fullscreen(app, old);
    }
}

fn end_page_fullscreen<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.eval("document.fullscreenElement && document.exitFullscreen()");
    }
    page_fullscreen(app, id, false);
}

/// A page's webview on screen again, unless its page couldn't be reached: then
/// the interface's card shows in its place. In a split view the card would lie
/// under the other page, so there the engine's own page stays.
fn reveal<R: Runtime>(app: &AppHandle<R>, wv: &Webview<R>, id: u64) {
    if failed_card(app, id) {
        let _ = wv.hide();
    } else {
        let _ = wv.show();
    }
}

fn failed_card<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    with(app, |b| b.get(id).map_or(false, |t| t.failed.is_some()) && b.partner(id).is_none())
}

/// A page finished loading: `why` it couldn't be reached, or None if it's there.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn page_failed<R: Runtime>(app: &AppHandle<R>, id: u64, why: Option<&'static str>) {
    // (new, on screen and not under a menu, its window)
    let now = with(app, |b| {
        let shown = b.on_screen(id);
        let t = b.get_mut(id)?;
        let new = std::mem::replace(&mut t.failed, why) != why;
        let win = t.win().to_string();
        Some((new, shown && !b.state_of(&win).map_or(true, |w| w.covered), win))
    });
    let Some((true, shown, win)) = now else { return };
    if let Some(wv) = app.get_webview(&tab::label(id)).filter(|_| shown) {
        reveal(app, &wv, id);
        // Keys go to whichever of the two you see.
        if failed_card(app, id) {
            if let Some(ui) = app.get_webview(&ui_of(&win)) {
                let _ = ui.set_focus();
            }
        } else {
            let _ = wv.set_focus();
            crate::island::sync(app, &win);
        }
    }
    changed(app);
}

/// Away from a page that isn't safe: back, or if there is nothing before it, the tab goes.
pub fn leave_unsafe<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let Some(wv) = app.get_webview(&tab::label(id)) else { return };
    #[cfg(windows)]
    if !webview2::can_go_back(&wv) {
        return close(app, id);
    }
    webview2::go(&wv, webview2::Nav::Back);
}

/// A tab's page crashed: its webview goes, the tab
/// keeps its place and shows "This page crashed" until reloaded.
pub fn page_crashed<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if id == crate::assistant::ID {
        return crate::assistant::crashed(app);
    }
    let known = with(app, |b| {
        let t = b.get_mut(id)?;
        t.crashed = true;
        t.state = State::Asleep;
        t.loading = false;
        t.hidden_since = None;
        Some(())
    });
    page_hung(app, id, false);
    if known.is_none() {
        return;
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.close();
    }
    if with(app, |b| b.fullscreen == Some(id)) {
        page_fullscreen(app, id, false);
    }
    crate::preview::forget(id);
    changed(app);
}

/// Tabs whose page doesn't answer at the moment.
static HUNG: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// A page stopped answering (`on`), or answers again. It stays: many pages only
/// need a moment. A card asks "Wait" or "Reload". True if that is news.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn page_hung<R: Runtime>(app: &AppHandle<R>, id: u64, on: bool) -> bool {
    let news = {
        let mut h = HUNG.lock().unwrap();
        let was = h.contains(&id);
        h.retain(|t| *t != id);
        if on {
            h.push(id);
        }
        was != on
    };
    if on || news {
        emit_tab(app, id, "hung", serde_json::json!({ "tabId": id, "on": on }));
    }
    news
}

/// "Reload" on that card. The page can't hear a reload: it gets a new webview.
pub fn restart_page<R: Runtime>(app: &AppHandle<R>, id: u64) {
    page_crashed(app, id);
    select(app, id);
}

/// Puts every tab that isn't on screen (in any window) to sleep. Returns how many.
pub fn sleep_others<R: Runtime>(app: &AppHandle<R>) -> usize {
    let ids: Vec<u64> = with(app, |b| b.tabs.iter().filter(|t| t.state.has_webview() && !b.on_screen(t.id) && !t.plays_music() && !t.keep_awake && !t.holds && !t.live).map(|t| t.id).collect());
    for id in &ids {
        crate::lifecycle::sleep_now(app, *id);
    }
    ids.len()
}

pub fn reopen_closed<R: Runtime>(app: &AppHandle<R>) {
    let id = with(app, |b| {
        let (url, title, space, video) = b.closed.pop()?;
        let space = if b.spaces.iter().any(|s| s.id == space) { space } else { b.active_space };
        let saved_space = b.active_space;
        b.active_space = space;
        let id = b.add(url, title, false);
        b.active_space = saved_space;
        if let Some(t) = b.get_mut(id) {
            t.video = video;
        }
        Some(id)
    });
    if let Some(id) = id {
        select(app, id);
    }
}

pub fn duplicate<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some((url, private)) = with(app, |b| b.get(id).filter(|t| !t.is_start()).map(|t| (t.url.clone(), t.private))) {
        open(app, url, false, private);
    }
}

pub fn toggle_pin<R: Runtime>(app: &AppHandle<R>, id: u64) {
    with(app, |b| {
        let Some(i) = b.tabs.iter().position(|t| t.id == id && !t.is_start()) else { return };
        let mut t = b.tabs.remove(i);
        t.pin(!t.pinned);
        let at = b.tabs.iter().take_while(|t| t.pinned).count();
        b.tabs.insert(at, t);
    });
    changed(app);
}

/// Drag and drop in the column: `id` goes before `before` (or to the end).
/// `group`: the group of the row it was dropped on (dragging into or out of
/// a group), or None to leave it as it is.
pub fn move_tab<R: Runtime>(app: &AppHandle<R>, id: u64, before: Option<u64>, pinned: bool, group: Option<Option<u64>>) {
    with(app, |b| {
        let pinned = pinned && b.get(id).map_or(false, |t| !t.is_start());
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = b.tabs.remove(i);
        t.pin(pinned);
        if let Some(g) = group {
            t.group = if pinned { None } else { g };
        }
        let at = before.and_then(|x| b.tabs.iter().position(|t| t.id == x)).unwrap_or(b.tabs.len());
        b.tabs.insert(at, t);
        b.prune_groups();
    });
    changed(app);
}

// ---------------------------------------------------------------- tab groups

/// A new group in the tab's space, with that tab in it. Returns its id.
pub fn group_new<R: Runtime>(app: &AppHandle<R>, tab: u64, name: String) -> Option<u64> {
    let id = with(app, |b| {
        let space = b.get(tab)?.space;
        let id = b.make_group(space, name, false);
        b.set_group(tab, Some(id));
        Some(id)
    });
    changed(app);
    id
}

/// Puts a tab into a group, or out of its group (None).
pub fn group_set<R: Runtime>(app: &AppHandle<R>, tab: u64, group: Option<u64>) {
    with(app, |b| b.set_group(tab, group));
    changed(app);
}

/// Drag and drop: `tab` was let go on top of `onto`.
pub fn group_onto<R: Runtime>(app: &AppHandle<R>, tab: u64, onto: u64) {
    if with(app, |b| b.group_onto(tab, onto)) {
        changed(app);
    }
}

pub fn group_edit<R: Runtime>(app: &AppHandle<R>, id: u64, name: Option<String>, color: Option<String>, collapsed: Option<bool>) {
    with(app, |b| {
        if let Some(g) = b.groups.iter_mut().find(|g| g.id == id) {
            if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
                g.name = n;
                g.auto = false;
            }
            if let Some(c) = color {
                g.color = c;
                g.auto = false;
            }
            if let Some(c) = collapsed {
                g.collapsed = c;
            }
        }
    });
    changed(app);
}

/// Ungroups (keeps the tabs) or closes the group's tabs.
pub fn group_delete<R: Runtime>(app: &AppHandle<R>, id: u64, close_tabs: bool) {
    let ids: Vec<u64> = with(app, |b| b.tabs.iter().filter(|t| t.group == Some(id)).map(|t| t.id).collect());
    if close_tabs {
        for t in ids {
            close(app, t);
        }
    } else {
        with(app, |b| {
            for t in b.tabs.iter_mut().filter(|t| t.group == Some(id)) {
                t.group = None;
            }
            b.prune_groups();
        });
        changed(app);
    }
}

pub fn close_others<R: Runtime>(app: &AppHandle<R>, keep: u64, below_only: bool) {
    let ids: Vec<u64> = with(app, |b| {
        let space = b.get(keep).map(|t| t.space).unwrap_or(b.active_space);
        let pos = b.tabs.iter().position(|t| t.id == keep).unwrap_or(0);
        b.tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| t.space == space && b.here(t) && t.id != keep && !t.pinned && (!below_only || *i > pos))
            .map(|(_, t)| t.id)
            .collect()
    });
    for id in ids {
        close(app, id);
    }
}

/// Next or previous tab in this space (Ctrl+Tab, Ctrl+Shift+Tab).
pub fn step<R: Runtime>(app: &AppHandle<R>, forward: bool) {
    let target = with(app, |b| {
        let ids = b.space_tabs(b.active_space);
        if ids.is_empty() {
            return None;
        }
        let i = b.active.and_then(|a| ids.iter().position(|t| *t == a)).unwrap_or(0);
        let n = ids.len();
        Some(ids[if forward { (i + 1) % n } else { (i + n - 1) % n }])
    });
    if let Some(t) = target {
        select(app, t);
    }
}

/// Ctrl+1..8 the nth tab of this space, Ctrl+9 the last.
pub fn tab_at<R: Runtime>(app: &AppHandle<R>, n: usize) {
    let target = with(app, |b| {
        let ids = b.space_tabs(b.active_space);
        if n >= 9 { ids.last().copied() } else { ids.get(n.saturating_sub(1)).copied() }
    });
    if let Some(t) = target {
        select(app, t);
    }
}

pub fn split<R: Runtime>(app: &AppHandle<R>, with_id: Option<u64>) {
    let front = with(app, |b| {
        let a = b.active?;
        let space = b.active_space;
        let page = |b: &Browser, id: u64| b.get(id).map_or(false, |t| !t.is_start());
        if !page(b, a) {
            return None;
        }
        let other = with_id.filter(|o| *o != a && page(b, *o)).or_else(|| {
            let ids: Vec<u64> = b.space_tabs(space).into_iter().filter(|i| page(b, *i)).collect();
            let i = ids.iter().position(|t| *t == a)?;
            ids.get(i + 1).or_else(|| i.checked_sub(1).and_then(|j| ids.get(j))).copied()
        })?;
        // The page this one was split with makes room for the new one.
        let old = b.partner(a).map(|(x, y, _)| if x == a { y } else { x }).filter(|o| *o != other);
        if let Some(s) = b.space_mut(space) {
            s.split = Some((a, other, 0.5));
        }
        Some((a, old))
    });
    if let Some((a, old)) = front {
        if let Some(old) = old {
            put_away(app, old);
        }
        select(app, a);
    }
}

pub fn unsplit<R: Runtime>(app: &AppHandle<R>) {
    let hide = with(app, |b| {
        let a = b.active?;
        let space = b.active_space;
        let (x, y, _) = b.partner(a)?;
        if let Some(s) = b.space_mut(space) {
            s.split = None;
        }
        Some(if x == a { y } else { x })
    });
    if let Some(other) = hide {
        put_away(app, other);
        layout(app);
        changed(app);
    }
}

/// A page leaves its half of a split: out of sight, like any tab behind.
fn put_away<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.hide();
        webview2::lower(&wv);
    }
    with(app, |b| {
        if let Some(t) = b.get_mut(id) {
            t.last_seen = crate::history::now();
            // One that crashed or sleeps has no page to hide.
            if t.state == State::Awake {
                t.state = State::Hidden;
                t.hidden_since = Some(Instant::now());
            }
        }
    });
}

pub fn set_split_share<R: Runtime>(app: &AppHandle<R>, share: f64) {
    with(app, |b| {
        let space = b.active_space;
        if let Some(s) = b.space_mut(space) {
            if let Some((x, y, _)) = s.split {
                s.split = Some((x, y, share.clamp(0.2, 0.8)));
            }
        }
    });
    layout(app);
}

// ---------------------------------------------------------------- the interface over the page

/// Hides the pages so the interface behind them can be used (command bar,
/// settings, menus). `uncover` puts them back.
/// Counts covers and uncovers, so a late picture or "ready" from an earlier
/// cover does nothing.
static COVER_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The interface goes over the page (a menu, the command bar, settings). A
/// native page can't be drawn under the interface, so it has to hide; on its
/// own that leaves an empty gray box. So a single page first sends a still
/// picture of itself to the interface, which draws it where the page was and
/// then says `cover_ready`: only then does the page hide, and nothing looks
/// changed except the menu on top.
pub fn cover<R: Runtime>(app: &AppHandle<R>) {
    let (ids, win, again) = with(app, |b| {
        let again = std::mem::replace(&mut b.covered, true);
        let win = b.cur().to_string();
        let Some(a) = b.active else { return (vec![], win, again) };
        match b.partner(a) {
            Some((x, y, _)) => (vec![x, y], win, again),
            None => (vec![a], win, again),
        }
    });
    // Already covered (one panel taking over from another): keep the picture
    // there is; photographing a hidden page could replace it with a blank one.
    if again {
        return hide_pages(app, &ids);
    }
    let gen = COVER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    if let [id] = ids[..] {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let app2 = app.clone();
            // A page waiting for its message can't be photographed: Windows can.
            #[cfg(windows)]
            if crate::boxes::stands_still(id) {
                let _ = app.run_on_main_thread(move || match crate::boxes::picture(&wv) {
                    Some(src) => {
                        let _ = app2.emit_to(ui_of(&win).as_str(), "cover-picture", serde_json::json!({ "gen": gen, "tab": id, "src": src }));
                        let app3 = app2.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(700));
                            cover_ready(&app3, gen);
                        });
                    }
                    None => cover_ready(&app2, gen),
                });
                return;
            }
            webview2::capture(&wv, move |data| {
                if COVER_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen || !with(&app2, |b| b.covered) {
                    return;
                }
                match data {
                    Some(jpeg) => {
                        let src = format!("data:image/jpeg;base64,{jpeg}");
                        let _ = app2.emit_to(ui_of(&win).as_str(), "cover-picture", serde_json::json!({ "gen": gen, "tab": id, "src": src }));
                    }
                    None => cover_ready(&app2, gen),
                }
            });
            // No picture in time (a busy page): hide it anyway.
            let app3 = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(700));
                cover_ready(&app3, gen);
            });
            return;
        }
    }
    hide_pages(app, &ids);
}

/// The interface has drawn the page's picture: the page itself can hide now.
pub fn cover_ready<R: Runtime>(app: &AppHandle<R>, gen: u64) {
    if COVER_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
        return;
    }
    let ids = with(app, |b| {
        let Some(a) = b.active.filter(|_| b.covered) else { return vec![] };
        match b.partner(a) {
            Some((x, y, _)) => vec![x, y],
            None => vec![a],
        }
    });
    hide_pages(app, &ids);
}

fn hide_pages<R: Runtime>(app: &AppHandle<R>, ids: &[u64]) {
    for id in ids {
        if let Some(wv) = app.get_webview(&tab::label(*id)) {
            let _ = wv.hide();
        }
    }
}

/// The page comes back. `focus`: it takes the keyboard too (not when the
/// interface is putting it back on one of its own buttons).
pub fn uncover<R: Runtime>(app: &AppHandle<R>, focus: bool) {
    COVER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let (active, win) = with(app, |b| {
        let was = b.covered;
        b.covered = false;
        (b.active.filter(|_| was), b.cur().to_string())
    });
    let Some(id) = active else { return };
    let slots = page_slots(app, id);
    for (tid, area) in &slots {
        if let Some(wv) = app.get_webview(&tab::label(*tid)) {
            place(&wv, *area);
            reveal(app, &wv, *tid);
        }
    }
    // Another tab was picked while this ran (Ctrl+K picks a tab and closes the
    // bar at the same moment): the page just shown is no longer in front, so it
    // hides again instead of staying over the new tab.
    let still = with(app, |b| b.active == Some(id) && !b.covered);
    if !still {
        let fronts: Vec<u64> = with(app, |b| b.active.map_or(vec![], |a| match b.partner(a) {
            Some((x, y, _)) => vec![x, y],
            None => vec![a],
        }));
        let stale: Vec<u64> = slots.iter().map(|(t, _)| *t).filter(|t| !fronts.contains(t)).collect();
        hide_pages(app, &stale);
        return;
    }
    // The page is back on top: its picture can go.
    let _ = app.emit_to(ui_of(&win).as_str(), "cover-picture", serde_json::Value::Null);
    if let Some(wv) = app.get_webview(&tab::label(id)).filter(|_| focus) {
        let _ = wv.set_focus();
    }
}

/// The folded column of one window slides out (or back) under the pointer.
pub fn set_peek<R: Runtime>(app: &AppHandle<R>, win: &str, on: bool) {
    let changed_now = with(app, |b| {
        if win == b.cur() {
            return std::mem::replace(&mut b.peek, on) != on;
        }
        b.others.iter_mut().find(|w| w.label == win).map_or(false, |w| std::mem::replace(&mut w.peek, on) != on)
    });
    if changed_now {
        layout_window(app, win);
    }
}

pub fn focus_page<R: Runtime>(app: &AppHandle<R>) {
    uncover(app, true);
    if let Some(wv) = with(app, |b| b.active).and_then(|id| app.get_webview(&tab::label(id))) {
        let _ = wv.set_focus();
    }
}

/// A tab's page asked for something that changes its row (icon, sound...).
/// The page's address changed (webview2's SourceChanged). `same_page`: an
/// in-page move (history.pushState, #anchors), which gets no page-load event,
/// so it is also recorded in history here.
pub fn page_moved<R: Runtime>(app: &AppHandle<R>, id: u64, url: String, same_page: bool) {
    if id == crate::assistant::ID {
        return crate::assistant::moved(url);
    }
    let info = with(app, |b| {
        b.get_mut(id).and_then(|t| {
            if t.url == url {
                return None;
            }
            t.url = url.clone();
            Some((t.title.clone(), t.private))
        })
    });
    let Some((title, private)) = info else { return };
    if same_page && !private {
        crate::history::visit(&url, &title);
    }
    changed(app);
}

pub fn update_tab<R: Runtime>(app: &AppHandle<R>, id: u64, f: impl FnOnce(&mut Tab)) {
    with(app, |b| {
        if let Some(t) = b.get_mut(id) {
            f(t);
        }
    });
    changed(app);
}

pub fn active_webview<R: Runtime>(app: &AppHandle<R>) -> Option<(u64, Webview<R>)> {
    let id = with(app, |b| b.active)?;
    app.get_webview(&tab::label(id)).map(|w| (id, w))
}

// ---------------------------------------------------------------- shortcuts

/// A shortcut pressed while a page had the keyboard (see webview2.rs). The
/// interface handles the same keys itself when it has the keyboard.
#[derive(Debug, Clone, Copy)]
pub enum Shortcut {
    NewTab,
    NewPrivateTab,
    CloseTab,
    ReopenClosed,
    Field,
    Switcher,
    AskSelection,
    Profiles,
    NextTab,
    PreviousTab,
    TabAt(usize),
    SpaceAt(usize),
    NextSpace,
    PreviousSpace,
    Fold,
    Layout,
    Bookmark,
    Duplicate,
    Reader,
    Hide,
    Float,
    CopyAddress,
    Mute,
    Split,
    FullScreen,
    History,
    Settings,
    Claude,
    Downloads,
    NewWindow,
    SaveForLater,
}

/// Whether a tab's selected text may go to your AI: not from private tabs, nor from the AI's own chat.
pub fn can_ask_selection<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    with(app, |b| b.get(id).is_some_and(|t| !t.private))
}

/// "Ask AI about selected text" from a page's right-click menu: the same card
/// as the shortcut. Without `text` the interface asks the page for it.
pub fn ask_selection<R: Runtime>(app: &AppHandle<R>, id: u64, text: Option<String>) {
    let text = text.map(|t| t.trim().chars().take(4000).collect::<String>()).filter(|t| !t.is_empty());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        focus_tab_window(&app, id);
        ui_open(&app, "ask-selection", serde_json::json!(text));
    });
}

/// The tab in front's address and title, for "Save for later".
pub fn save_for_later_info<R: Runtime>(app: &AppHandle<R>) -> Option<(String, String)> {
    with(app, |b| b.active.and_then(|id| b.get(id)).filter(|t| !t.private && !t.is_start()).map(|t| (t.url.clone(), t.title.clone())))
}

pub fn shortcut<R: Runtime>(app: &AppHandle<R>, key: Shortcut) {
    use Shortcut::*;
    let active = with(app, |b| b.active);
    match key {
        Claude => crate::assistant::press(app),
        SaveForLater => {
            let msg = match save_for_later_info(app) {
                Some((url, title)) if crate::readlist::add(&url, &title) => "Saved to your reading list",
                _ => "This page can't be saved for later",
            };
            emit_here(app, "toast", msg);
        }
        NewWindow => {
            let app = app.clone();
            // Making a window waits on the main thread; shortcuts may come from it.
            tauri::async_runtime::spawn(async move {
                if let Err(e) = new_window(&app, None, None) {
                    eprintln!("new window: {e}");
                }
            });
        }
        Downloads => ui_open(app, "panel", serde_json::json!({ "panel": "downloads" })),
        NewTab => open_start(app),
        NewPrivateTab => ui_open(app, "palette", serde_json::json!({ "mode": "private" })),
        Field => ui_open(app, "palette", serde_json::json!({ "mode": "edit" })),
        AskSelection => ui_open(app, "ask-selection", serde_json::Value::Null),
        Profiles => ui_open(app, "profile-menu", serde_json::json!({})),
        Switcher => ui_open(app, "palette", serde_json::json!({ "mode": "tabs" })),
        History => ui_open(app, "panel", serde_json::json!({ "panel": "history" })),
        Settings => ui_open(app, "panel", serde_json::json!({ "panel": "settings" })),
        CloseTab => {
            if let Some(id) = active {
                close(app, id)
            }
        }
        ReopenClosed => reopen_closed(app),
        NextTab => step(app, true),
        PreviousTab => step(app, false),
        TabAt(n) => tab_at(app, n),
        SpaceAt(n) => space_at(app, n),
        NextSpace => step_space(app, true),
        PreviousSpace => step_space(app, false),
        Fold => {
            let folded = crate::settings::get().folded;
            crate::commands::apply_settings(app, serde_json::json!({ "folded": !folded }));
        }
        Layout => {
            let top = crate::settings::get().layout == "top";
            crate::commands::apply_settings(app, serde_json::json!({ "layout": if top { "side" } else { "top" } }));
        }
        Bookmark => {
            if let Some((url, title)) = active.and_then(|id| with(app, |b| b.get(id).filter(|t| !t.is_start()).map(|t| (t.url.clone(), t.title.clone())))) {
                crate::bookmarks::toggle(&url, &title);
                changed(app);
            }
        }
        Duplicate => {
            if let Some(id) = active {
                duplicate(app, id)
            }
        }
        Reader => webview2::toggle_reader(app),
        Hide => webview2::start_picker(app),
        Float => {
            if let Some((_, wv)) = active_webview(app) {
                webview2::picture_in_picture(&wv);
            }
        }
        CopyAddress => {
            if let Some(url) = active.and_then(|id| with(app, |b| b.get(id).filter(|t| !t.is_start()).map(|t| t.url.clone()))) {
                emit_here(app, "copy", url);
            }
        }
        Mute => {
            if let Some(id) = active {
                toggle_mute(app, id)
            }
        }
        Split => {
            let split = active.map_or(false, |a| with(app, |b| b.partner(a).is_some()));
            if split { unsplit(app) } else { split_tabs(app) }
        }
        FullScreen => toggle_full(app, &with(app, |b| b.cur().to_string())),
    }
}

fn split_tabs<R: Runtime>(app: &AppHandle<R>) {
    split(app, None);
}

pub fn toggle_mute<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let muted = with(app, |b| {
        b.get_mut(id).map(|t| {
            t.muted = !t.muted;
            t.muted || t.quiet
        })
    });
    if let (Some(m), Some(wv)) = (muted, app.get_webview(&tab::label(id))) {
        webview2::set_muted(&wv, m);
    }
    changed(app);
}

/// How loud a tab may be, 0 to 1. 0 is the same as muted.
pub fn set_volume<R: Runtime>(app: &AppHandle<R>, id: u64, to: f64) {
    let Some((silent, volume)) = with(app, |b| {
        b.get_mut(id).map(|t| {
            t.set_volume(to);
            (t.muted || t.quiet, t.volume)
        })
    }) else { return };
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        webview2::set_volume(&wv, volume);
        webview2::set_muted(&wv, silent);
        // Its next pages too, once the slider rests; and frames that came meanwhile.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            if with(&app, |b| b.get(id).is_some_and(|t| t.volume == volume)) {
                webview2::renew_doc_script(&wv, &app, id);
                webview2::set_volume(&wv, volume);
            }
        });
    }
    changed(app);
}

/// Shows something of the interface's over the page and gives it the keyboard.
pub fn ui_open<R: Runtime>(app: &AppHandle<R>, what: &str, payload: serde_json::Value) {
    if let Some(ui) = app.get_webview(&ui_of(&with(app, |b| b.cur().to_string()))) {
        let _ = ui.set_focus();
    }
    emit_here(app, what, payload);
}

/// Writes the session at once (when the window closes).
pub fn save_now<R: Runtime>(app: &AppHandle<R>) {
    crate::winplace::read(app);
    let s = with(app, |b| b.session());
    crate::store::save("session.json", &s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popups_stay_on_screen_and_say_whose_they_are() {
        let two = [(0.0, 0.0, 1920.0, 1080.0), (1920.0, 0.0, 1280.0, 720.0)];
        // Asked for normally: left alone.
        assert_eq!(popup_place((500.0, 600.0), Some((100.0, 100.0)), &two), ((500.0, 600.0), Some((100.0, 100.0))));
        // Bigger than the screen, or a dot, or off to nowhere.
        let ((w, h), at) = popup_place((9000.0, 9000.0), Some((2000.0, 50.0)), &two);
        assert!(w <= 1280.0 && h <= 720.0 && at.unwrap().0 >= 1920.0);
        assert_eq!(popup_place((1.0, 1.0), None, &two).0, (260.0, 180.0));
        assert_eq!(popup_place((400.0, 400.0), Some((-9999.0, 5.0)), &two).1, None);
        assert_eq!(popup_place((400.0, 400.0), Some((f64::NAN, 5.0)), &[]).1, None);

        assert_eq!(popup_title("https://evil.example/x", "Sign in - Google"), "evil.example - Sign in - Google");
        assert_eq!(popup_title("about:blank", ""), "about:blank");
        assert_eq!(page_title(&"é".repeat(5000)).chars().count(), 300);
    }

    #[test]
    fn a_page_and_its_link_tabs_form_a_group() {
        let mut b = Browser::default();
        b.active_space = 1;
        b.next_id = 100;
        for (id, url) in [(1, "https://www.one.com/a"), (2, "https://two.com/")] {
            b.tabs.push(Tab::new(id, 1, url.into(), String::new()));
        }
        let ids = |b: &Browser| b.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        // Off: no group, as before.
        let x = b.add_link_tab(2, "https://x.com/".into(), false, false);
        assert!(b.groups.is_empty() && ids(&b) == [1, 2, x]);
        // The first link makes the group, the next one joins it, in order.
        let a = b.add_link_tab(1, "https://a.com/".into(), false, true);
        let c = b.add_link_tab(1, "https://c.com/".into(), false, true);
        assert_eq!(ids(&b), [1, a, c, 2, x]);
        assert_eq!(b.groups.len(), 1);
        let g = b.groups[0].id;
        assert_eq!(b.groups[0].name, "one.com");
        assert!([1, a, c].iter().all(|t| b.get(*t).unwrap().group == Some(g)));
        // A new tab of your own isn't one of the page's links: below the group.
        b.active = Some(1);
        let own = b.add("https://own.com/".into(), String::new(), false);
        assert_eq!(ids(&b), [1, a, c, own, 2, x]);
        assert_eq!(b.get(own).unwrap().group, None);
        b.tabs.retain(|t| t.id != own);
        // A tab taken out of the group doesn't end up in the middle of it.
        b.set_group(a, None);
        let d = b.add_link_tab(1, "https://d.com/".into(), false, true);
        assert_eq!(ids(&b), [1, c, d, a, 2, x]);
        // A page with an earlier link tab outside any group: next to the page.
        let e = b.add_link_tab(2, "https://e.com/".into(), false, true);
        assert_eq!(ids(&b), [1, c, d, a, 2, e, x]);
        // One tab left: Seek's own group goes, the tab stays.
        b.tabs.retain(|t| t.id != e);
        b.prune_groups();
        assert_eq!(b.groups.len(), 1);
        assert_eq!(b.get(2).unwrap().group, None);
        // One you made stays with a single tab.
        let mine = b.make_group(1, String::new(), false);
        b.set_group(2, Some(mine));
        assert!(b.groups.iter().any(|g| g.id == mine));
        // Private: the group's name (a site) isn't written to disk.
        b.get_mut(a).unwrap().private = true;
        let q = b.add_link_tab(a, "https://q.com/".into(), true, true);
        assert!(b.get(q).unwrap().private && b.get(q).unwrap().group.is_some());
        assert!(!serde_json::to_string(&b.session()).unwrap().contains("a.com"));
    }

    #[test]
    fn a_tab_dropped_on_another_makes_a_group() {
        let mut b = Browser::default();
        b.active_space = 1;
        b.next_id = 100;
        for id in 1..=6 {
            b.tabs.push(Tab::new(id, if id == 6 { 2 } else { 1 }, format!("https://s{id}.com/"), String::new()));
        }
        b.get_mut(1).unwrap().pin(true);
        let ids = |b: &Browser| b.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        // Not onto itself, a pin, or a tab of another space.
        assert!(!b.group_onto(2, 2) && !b.group_onto(2, 1) && !b.group_onto(2, 6) && !b.group_onto(2, 99));
        assert!(b.groups.is_empty() && ids(&b) == [1, 2, 3, 4, 5, 6]);
        // Two loose tabs: a new group where the lower one was.
        assert!(b.group_onto(2, 4));
        assert_eq!(ids(&b), [1, 3, 4, 2, 5, 6]);
        assert_eq!(b.groups.len(), 1);
        let g = b.groups[0].id;
        assert!([4, 2].iter().all(|t| b.get(*t).unwrap().group == Some(g)));
        // Onto a tab in a group: joins it, right after that tab. A pin comes loose.
        assert!(b.group_onto(5, 4) && b.group_onto(1, 2));
        assert_eq!(ids(&b), [3, 4, 5, 2, 1, 6]);
        assert!(b.groups.len() == 1 && b.get(1).unwrap().group == Some(g) && !b.get(1).unwrap().pinned);
        // Dragged out until one is left: the group goes, the tab stays.
        for t in [5, 2, 1] {
            b.set_group(t, None);
        }
        assert!(b.groups.is_empty() && b.get(4).unwrap().group.is_none());
        // From one group onto a loose tab: the old pair is no group any more.
        assert!(b.group_onto(3, 4) && b.group_onto(3, 5));
        assert!(b.groups.len() == 1 && b.get(4).unwrap().group.is_none());
    }

    #[test]
    fn links_from_a_pin_share_a_group_without_it() {
        let mut b = Browser::default();
        b.active_space = 1;
        b.next_id = 100;
        for (id, url) in [(1, "https://www.youtube.com/"), (2, "https://mail.com/"), (3, "https://a.com/")] {
            let mut t = Tab::new(id, 1, url.into(), String::new());
            t.pin(id < 3);
            b.tabs.push(t);
        }
        let ids = |b: &Browser| b.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        // Off: below the pins, no group.
        let x = b.add_link_tab(1, "https://www.youtube.com/watch?v=0".into(), false, false);
        assert!(b.groups.is_empty());
        assert_eq!(ids(&b), [1, 2, x, 3]);
        b.tabs.retain(|t| t.id != x);
        // The first link has a group at once, the next ones join it, in order.
        let v = b.add_link_tab(1, "https://www.youtube.com/watch?v=1".into(), false, true);
        b.prune_groups();
        let w = b.add_link_tab(1, "https://www.youtube.com/watch?v=2".into(), false, true);
        assert_eq!(ids(&b), [1, 2, v, w, 3]);
        assert_eq!(b.groups.len(), 1);
        let g = b.groups[0].id;
        assert_eq!(b.groups[0].name, "youtube.com");
        assert!(b.get(1).unwrap().pinned && b.get(1).unwrap().group.is_none());
        assert!([v, w].iter().all(|t| b.get(*t).unwrap().group == Some(g)));
        // Another pin has its own.
        let m = b.add_link_tab(2, "https://b.com/".into(), false, true);
        assert_ne!(b.get(m).unwrap().group, Some(g));
        assert_eq!(b.groups.len(), 2);
        // After a restart nobody knows who opened what: found by its name.
        b.tabs.iter_mut().for_each(|t| t.opener = None);
        let z = b.add_link_tab(1, "https://www.youtube.com/watch?v=3".into(), false, true);
        assert_eq!(b.get(z).unwrap().group, Some(g));
        let at = |id| ids(&b).iter().position(|t| *t == id).unwrap();
        assert_eq!((at(w), at(z)), (at(v) + 1, at(v) + 2));
        // It keeps its last tab, and goes with it.
        b.tabs.retain(|t| t.id != v && t.id != w);
        b.prune_groups();
        assert_eq!(b.get(z).unwrap().group, Some(g));
        b.tabs.retain(|t| t.id != z);
        b.prune_groups();
        assert!(b.groups.iter().all(|x| x.id != g));
    }

    #[test]
    fn closing_a_link_goes_back_to_its_page() {
        let mut b = Browser::default();
        b.active_space = 1;
        b.next_id = 100;
        for (id, url) in [(1, "https://www.youtube.com/"), (2, "https://a.com/"), (3, "https://b.com/")] {
            let mut t = Tab::new(id, 1, url.into(), String::new());
            t.pin(id == 1);
            b.tabs.push(t);
        }
        // Another tab is below it, and the page is a pin that fell asleep meanwhile.
        let v = b.add_link_tab(1, "https://www.youtube.com/watch?v=1".into(), false, true);
        b.active = Some(v);
        assert_eq!(b.take_away(v), Some(1));
        // A link from a link, the one between closed first: back to the first page.
        let x = b.add_link_tab(3, "https://x.com/".into(), false, true);
        let y = b.add_link_tab(x, "https://y.com/".into(), false, true);
        b.active = Some(y);
        assert_eq!(b.take_away(x), None);
        assert_eq!(b.take_away(y), Some(3));
        // Your own new tab: back to where you were.
        b.active = Some(2);
        let own = b.add("https://own.com/".into(), String::new(), false);
        b.active = Some(own);
        assert_eq!(b.take_away(own), Some(2));
        // The pin was closed: a link of it doesn't open it again.
        let w = b.add_link_tab(1, "https://www.youtube.com/watch?v=2".into(), false, true);
        b.active = Some(1);
        b.take_away(1);
        b.active = Some(w);
        assert!(matches!(b.take_away(w), Some(2 | 3)));
        // Its page is in another space by now: the neighbour, as before.
        let z = b.add_link_tab(3, "https://z.com/".into(), false, false);
        b.get_mut(3).unwrap().space = 2;
        b.active = Some(z);
        assert_eq!(b.take_away(z), Some(2));
    }

    #[test]
    fn closing_a_pin_keeps_its_icon() {
        let mut b = Browser::default();
        b.active_space = 1;
        for (id, url) in [(1, "https://mail.com/"), (2, "https://www.youtube.com/"), (3, "https://a.com/")] {
            let mut t = Tab::new(id, 1, url.into(), "Title".into());
            t.pin(id < 3);
            b.tabs.push(t);
        }
        // A video in the pin, then closed: the icon stays, back on YouTube.
        let t = b.get_mut(2).unwrap();
        t.url = "https://www.youtube.com/watch?v=x".into();
        (t.state, t.audible) = (State::Awake, true);
        b.active = Some(2);
        assert_eq!(b.take_away(2), Some(3));
        let t = b.get(2).unwrap();
        assert!(t.only_icon() && !t.audible);
        assert_eq!(t.url, "https://www.youtube.com/");
        // The video itself comes back with Ctrl+Shift+T.
        assert_eq!(b.closed.last().unwrap().0, "https://www.youtube.com/watch?v=x");
        // The last tab closed: no closed pin opens by itself.
        b.active = Some(3);
        assert_eq!(b.take_away(3), None);
        assert_eq!(b.tabs.iter().map(|t| t.id).collect::<Vec<_>>(), [1, 2]);
        // On its own page: nothing more to bring back.
        let n = b.closed.len();
        b.get_mut(2).unwrap().state = State::Awake;
        b.take_away(2);
        assert_eq!(b.closed.len(), n);
        // Unpinned it closes like any tab, and so does a private pin.
        b.get_mut(2).unwrap().pin(false);
        b.get_mut(1).unwrap().private = true;
        b.take_away(2);
        b.take_away(1);
        assert!(b.tabs.is_empty());
    }

    #[test]
    fn an_interface_hears_each_state_once() {
        let mut s = Sent { states: vec![], titles: vec![] };
        assert!(s.news("ui", "a"));
        assert!(!s.news("ui", "a"));
        assert!(s.news("ui-dock-main", "a"), "each one on its own");
        assert!(s.news("ui", "b") && s.news("ui", "a"), "back to an earlier state is news too");
        assert_eq!(s.states.len(), 2);
    }

    #[test]
    fn one_page_cannot_open_windows_without_end() {
        assert_eq!((0..100).filter(|_| may_open(987_654)).count(), MOST_OPENS);
        assert!(may_open(987_655));
    }
}

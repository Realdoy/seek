// The browser: spaces, their tabs, which one is in front, and where pages go.
//
// Rule for this file: never hold the lock while touching a webview. Webview
// calls run on the main thread and may wait for it, and the main thread's
// own handlers (titles, keys, icons) take the lock too.

use crate::session::{self, Session};
use crate::tab::{self, Space, State, Tab, TabView};
use crate::webview2;
use serde::Serialize;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Webview, WebviewBuilder,
    WebviewUrl,
};

/// Height of the bar when tabs are across the top.
pub const TOP_BAR: f64 = 46.0;
/// The strip left showing when the column is folded away; hover it to peek.
pub const FOLD_STRIP: f64 = 6.0;

pub const SPACE_COLORS: &[&str] =
    &["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365"];

#[derive(Default)]
pub struct Browser {
    pub tabs: Vec<Tab>,
    pub spaces: Vec<Space>,
    pub active_space: u64,
    pub active: Option<u64>,
    next_id: u64,
    closed: Vec<(String, String, u64)>,
    /// The interface is showing over the page (command bar, settings).
    covered: bool,
    /// The folded column is out because the pointer is on it.
    peek: bool,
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
}

impl Browser {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn add(&mut self, url: String, title: String, private: bool) -> u64 {
        let id = self.new_id();
        let mut tab = Tab::new(id, self.active_space, url, title);
        tab.private = private;
        let at_end = crate::settings::get().new_tab_position == "end";
        let at = if at_end {
            self.tabs.len()
        } else {
            self.active
                .and_then(|a| self.tabs.iter().position(|t| t.id == a))
                .map(|i| (i + 1).max(self.tabs.iter().take_while(|t| t.pinned).count()))
                .unwrap_or(self.tabs.len())
        };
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

    fn space_tabs(&self, space: u64) -> Vec<u64> {
        self.tabs.iter().filter(|t| t.space == space).map(|t| t.id).collect()
    }

    /// The tab shown beside `id` in a split, if any.
    fn partner(&self, id: u64) -> Option<(u64, u64, f64)> {
        let t = self.get(id)?;
        let s = self.spaces.iter().find(|s| s.id == t.space)?;
        s.split.filter(|(a, b, _)| *a == id || *b == id)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            tabs: self.tabs.iter().map(TabView::from).collect(),
            spaces: self.spaces.clone(),
            active_space: self.active_space,
            active: self.active,
            blocked: crate::shield::blocked_count(),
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

/// Tells the interface what changed and saves the session soon.
pub fn changed<R: Runtime>(app: &AppHandle<R>) {
    let snap = snapshot(app);
    let _ = app.emit_to("settings", "tabs", snap.clone());
    let _ = app.emit_to("ui", "tabs", snap);
    let app = app.clone();
    session::save_soon(move || with(&app, |b| session::build(&b.spaces, b.active_space, &b.tabs)));
}

// ---------------------------------------------------------------- layout

fn window_size<R: Runtime>(app: &AppHandle<R>) -> LogicalSize<f64> {
    app.get_window("main")
        .and_then(|w| {
            let scale = w.scale_factor().ok()?;
            Some(w.inner_size().ok()?.to_logical::<f64>(scale))
        })
        .unwrap_or(LogicalSize::new(1280.0, 800.0))
}

/// The area pages get, from the layout settings.
pub fn page_area<R: Runtime>(app: &AppHandle<R>) -> (f64, f64, f64, f64) {
    let s = crate::settings::get();
    let size = window_size(app);
    let peek = with(app, |b| b.peek);
    let inset = if s.page_inset { 8.0 } else { 0.0 };
    if s.layout == "top" {
        let (x, y) = (inset, TOP_BAR);
        return (x, y, (size.width - 2.0 * inset).max(1.0), (size.height - y - inset).max(1.0));
    }
    let column = if s.folded && !peek { FOLD_STRIP.max(inset) } else { s.column_width };
    let w = (size.width - column - inset).max(1.0);
    let h = (size.height - 2.0 * inset).max(1.0);
    let x = if s.column_right { inset } else { column };
    (x, inset, w, h)
}

fn place<R: Runtime>(wv: &Webview<R>, area: (f64, f64, f64, f64)) {
    let _ = wv.set_position(LogicalPosition::new(area.0, area.1));
    let _ = wv.set_size(LogicalSize::new(area.2, area.3));
}

/// Where each visible page goes: one, or two side by side.
fn page_slots<R: Runtime>(app: &AppHandle<R>, active: u64) -> Vec<(u64, (f64, f64, f64, f64))> {
    let area = page_area(app);
    match with(app, |b| b.partner(active)) {
        Some((a, b, share)) => {
            let gap = 6.0;
            let left = ((area.2 - gap) * share.clamp(0.2, 0.8)).round();
            vec![
                (a, (area.0, area.1, left, area.3)),
                (b, (area.0 + left + gap, area.1, area.2 - left - gap, area.3)),
            ]
        }
        None => vec![(active, area)],
    }
}

/// Puts the interface and the pages in front back where they belong.
pub fn layout<R: Runtime>(app: &AppHandle<R>) {
    if let (Some(window), Some(ui)) = (app.get_window("main"), app.get_webview("ui")) {
        if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
            let _ = ui.set_size(size.to_logical::<f64>(scale));
        }
    }
    let (active, covered) = with(app, |b| (b.active, b.covered));
    if let (Some(id), false) = (active, covered) {
        for (tid, area) in page_slots(app, id) {
            if let Some(wv) = app.get_webview(&tab::label(tid)) {
                place(&wv, area);
            }
        }
    }
    let _ = app.emit_to("ui", "layout", page_area(app));
}

// ---------------------------------------------------------------- spaces

pub fn restore<R: Runtime>(app: &AppHandle<R>, saved: Session) {
    let restore_tabs = crate::settings::get().restore_session;
    let active = with(app, |b| {
        b.spaces = saved.spaces;
        if b.spaces.is_empty() {
            b.spaces.push(Space {
                id: 1,
                name: "Personal".into(),
                color: SPACE_COLORS[0].into(),
                icon: String::new(),
                active: None,
                split: None,
            });
        }
        b.next_id = b.spaces.iter().map(|s| s.id).max().unwrap_or(1);
        b.active_space = if b.spaces.iter().any(|s| s.id == saved.active_space) {
            saved.active_space
        } else {
            b.spaces[0].id
        };
        let mut remap = std::collections::HashMap::new();
        for t in saved.tabs {
            if !restore_tabs && !t.pinned {
                continue;
            }
            let space = if b.spaces.iter().any(|s| s.id == t.space) { t.space } else { b.active_space };
            let id = b.new_id();
            remap.insert(t.id, id);
            let mut tab = Tab::new(id, space, t.url, t.title);
            tab.favicon = t.favicon;
            tab.pinned = t.pinned;
            if t.last_seen > 0 {
                tab.last_seen = t.last_seen;
            }
            b.tabs.push(tab);
        }
        for s in b.spaces.iter_mut() {
            s.active = s.active.and_then(|a| remap.get(&a).copied());
            s.split = s.split.and_then(|(x, y, r)| Some((*remap.get(&x)?, *remap.get(&y)?, r)));
        }
        let space = b.active_space;
        b.spaces.iter().find(|s| s.id == space).and_then(|s| s.active)
    });
    match active {
        Some(id) => select(app, id),
        None => changed(app),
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
        Some(b.spaces.iter().find(|s| s.id == space).and_then(|s| s.active))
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
        let n = b.spaces.len();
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
        b.spaces.push(Space { id, name, color, icon: String::new(), active: None, split: None });
        id
    });
    switch_space(app, id);
}

pub fn edit_space<R: Runtime>(app: &AppHandle<R>, id: u64, name: Option<String>, color: Option<String>, icon: Option<String>) {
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

pub fn delete_space<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let (closing, fallback) = with(app, |b| {
        if b.spaces.len() < 2 {
            return (vec![], None);
        }
        b.spaces.retain(|s| s.id != id);
        let closing: Vec<u64> = b.space_tabs(id);
        (closing, Some(b.spaces[0].id))
    });
    let Some(fallback) = fallback else { return };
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
    });
    switch_space(app, fallback);
}

pub fn move_to_space<R: Runtime>(app: &AppHandle<R>, id: u64, space: u64) {
    let was_front = with(app, |b| {
        if !b.spaces.iter().any(|s| s.id == space) {
            return false;
        }
        let front = b.active == Some(id);
        if let Some(t) = b.get_mut(id) {
            t.space = space;
            t.pinned = false;
        }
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

/// Opens a new tab. In front unless `background`.
pub fn open<R: Runtime>(app: &AppHandle<R>, url: String, background: bool, private: bool) -> Option<u64> {
    if url.is_empty() {
        return None;
    }
    let id = with(app, |b| b.add(url.clone(), url, private));
    if background {
        changed(app);
    } else {
        select(app, id);
    }
    Some(id)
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
    // A tab in its own window: bring that window forward instead.
    if let Some(label) = with(app, |b| b.get(id).and_then(|t| t.window.clone())) {
        if let Some(w) = app.get_window(&label) {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        return;
    }
    let Some((space, already)) = with(app, |b| b.get(id).map(|t| (t.space, b.active == Some(id)))) else { return };
    let same_pair = with(app, |b| {
        b.active.map_or(false, |a| b.partner(a).map_or(false, |(x, y, _)| x == id || y == id))
    });
    if !already && !same_pair {
        hide_front(app);
    }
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
                let wake = if t.state.has_webview() { None } else { Some(t.url.clone()) };
                t.state = State::Awake;
                t.hidden_since = None;
                t.last_seen = crate::history::now();
                Some((tid, wake, t.private))
            })
            .collect()
    });

    for (tid, area) in page_slots(app, id) {
        let Some((_, wake, private)) = showing.iter().find(|(t, _, _)| *t == tid) else { continue };
        match wake {
            Some(url) => {
                if let Err(e) = make_webview(app, tid, url, area, *private) {
                    eprintln!("could not open tab {tid}: {e}");
                }
            }
            None => {
                if let Some(wv) = app.get_webview(&tab::label(tid)) {
                    place(&wv, area);
                    let _ = wv.show();
                    webview2::wake(&wv);
                }
            }
        }
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.set_focus();
    }
    changed(app);
}

/// Sign-in pages that are opened as popups and talk back to their opener.
fn is_sign_in(url: &tauri::Url) -> bool {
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

/// A popup window for window.open() that keeps its link to the page that
/// opened it, closes when the page calls window.close(), and fills passwords.
fn popup_window<R: Runtime>(app: &AppHandle<R>, url: tauri::Url, features: tauri::webview::NewWindowFeatures, private: bool) -> Result<tauri::WebviewWindow<R>, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let label = format!("popup-{}", N.fetch_add(1, Ordering::Relaxed));
    let sized = features.size().is_some();
    let mut b = tauri::WebviewWindowBuilder::new(app, label, WebviewUrl::External("about:blank".parse().map_err(|e| format!("{e}"))?))
        .window_features(features)
        .title(url.host_str().unwrap_or("Sign in"))
        .incognito(private)
        .browser_extensions_enabled(crate::extensions::enabled())
        .initialization_script(webview2::FILL_JS)
        .on_document_title_changed(|w, title| {
            let _ = w.set_title(&title);
        });
    if !sized {
        b = b.inner_size(520.0, 680.0).center();
    }
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    let w = b.build().map_err(|e| e.to_string())?;
    webview2::close_with_page(&w);
    Ok(w)
}

/// The only place a page's webview is made. All share the app's one WebView2
/// user-data folder, so they share one browser process.
fn make_webview<R: Runtime>(
    app: &AppHandle<R>,
    id: u64,
    url: &str,
    area: (f64, f64, f64, f64),
    private: bool,
) -> Result<Webview<R>, String> {
    let window = app.get_window("main").ok_or("no window")?;
    if let Some(old) = app.get_webview(&tab::label(id)) {
        let _ = old.close();
    }
    let parsed = url.parse().map_err(|e| format!("{e}"))?;

    let on_title = app.clone();
    let on_load = app.clone();
    let on_new = app.clone();
    let builder = WebviewBuilder::new(tab::label(id), WebviewUrl::External(parsed))
        .incognito(private)
        // Set before the first page starts loading (prepare() below comes too
        // late for it), so passwords and cards work on a tab's first page too.
        .initialization_script(webview2::FILL_JS)
        .initialization_script(webview2::MEDIA_JS)
        .browser_extensions_enabled(crate::extensions::enabled())
        .on_document_title_changed(move |_wv, title| {
            let url = with(&on_title, |b| {
                b.get_mut(id).map(|t| {
                    t.title = title.clone();
                    (t.url.clone(), t.private)
                })
            });
            if let Some((url, false)) = url {
                crate::history::retitle(&url, &title);
            }
            // A tab in its own window: that window's title follows the page.
            if let Some(label) = with(&on_title, |b| b.get(id).and_then(|t| t.window.clone())) {
                if let Some(w) = on_title.get_window(&label) {
                    let _ = w.set_title(&format!("{title} - Seek"));
                }
            }
            changed(&on_title);
        })
        .on_page_load(move |wv, payload| {
            let url = payload.url().to_string();
            let started = payload.event() == PageLoadEvent::Started;
            let info = with(&on_load, |b| {
                b.get_mut(id).map(|t| {
                    t.loading = started;
                    t.url = url.clone();
                    if started {
                        t.reader = false;
                        t.media = Default::default();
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
            changed(&on_load);
        })
        // Links that ask for a new window open as a new tab beside this one.
        // Real popups (window.open with a size) and sign-in pages (Google,
        // Microsoft, Apple...) get a popup window instead: they need to stay
        // tied to the page that opened them (window.opener), or "Sign in with
        // Google" ends on a blank white page.
        .on_new_window(move |url, features| {
            let app = on_new.clone();
            if features.size().is_some() || is_sign_in(&url) {
                match popup_window(&app, url.clone(), features, private) {
                    Ok(window) => return NewWindowResponse::Create { window },
                    Err(e) => eprintln!("popup: {e}"),
                }
            }
            tauri::async_runtime::spawn(async move {
                open(&app, url.to_string(), false, private);
            });
            NewWindowResponse::Deny
        });

    let builder = match crate::bench::webview_dir() {
        Some(dir) => builder.data_directory(dir),
        None => builder,
    };
    let (x, y, w, h) = area;
    let wv = window
        .add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h))
        .map_err(|e| e.to_string())?;
    webview2::prepare(&wv, app.clone(), id);
    Ok(wv)
}

pub fn navigate<R: Runtime>(app: &AppHandle<R>, input: &str) {
    let url = crate::omnibox::resolve_now(input);
    if url.is_empty() {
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
            uncover(app);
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

/// "Move to new window" / dragging a tab out: the tab's page moves, as it is
/// (no reload), into a window of its own. Closing that window brings the
/// tab back into Seek's column.
pub fn detach<R: Runtime>(app: &AppHandle<R>, id: u64, at: Option<(f64, f64)>) -> Result<(), String> {
    let Some((title, has_view, private)) = with(app, |b| b.get(id).map(|t| (t.title.clone(), t.state.has_webview(), t.private))) else {
        return Err("No such tab.".into());
    };
    if with(app, |b| b.get(id).map_or(false, |t| t.window.is_some())) {
        return Ok(());
    }
    if !has_view {
        select(app, id); // makes its page first
    }
    let wv = app.get_webview(&tab::label(id)).ok_or("The tab has no page yet.")?;
    let label = format!("tabwin-{id}");
    let main = app.get_window("main").ok_or("no window")?;
    let scale = main.scale_factor().unwrap_or(1.0);
    let size = main.inner_size().map(|s| s.to_logical::<f64>(scale)).unwrap_or(LogicalSize::new(1100.0, 760.0));
    let mut b = tauri::window::WindowBuilder::new(app, &label)
        .title(format!("{} - Seek", if title.is_empty() { "Seek" } else { &title }))
        .inner_size((size.width - 120.0).max(700.0), (size.height - 60.0).max(500.0));
    b = match at {
        Some((x, y)) => b.position((x / scale - 80.0).max(0.0), (y / scale - 20.0).max(0.0)),
        None => b.center(),
    };
    let win = b.build().map_err(|e| e.to_string())?;
    // The main window shows another tab in its place.
    let next = with(app, |b| {
        let t = b.get_mut(id)?;
        t.window = Some(label.clone());
        t.state = State::Awake;
        t.hidden_since = None;
        let space = t.space;
        for s in b.spaces.iter_mut() {
            if s.split.map_or(false, |(x, y, _)| x == id || y == id) {
                s.split = None;
            }
        }
        if b.active != Some(id) {
            return None;
        }
        b.active = None;
        b.tabs.iter().find(|t| t.space == space && t.id != id && t.window.is_none()).map(|t| t.id)
    });
    wv.reparent(&win).map_err(|e| e.to_string())?;
    let inner = win.inner_size().map(|s| s.to_logical::<f64>(win.scale_factor().unwrap_or(1.0))).unwrap_or(LogicalSize::new(1000.0, 700.0));
    let _ = wv.set_position(LogicalPosition::new(0.0, 0.0));
    let _ = wv.set_size(LogicalSize::new(inner.width, inner.height));
    let _ = wv.set_auto_resize(true);
    let _ = wv.show();
    webview2::wake(&wv);
    let _ = win.set_focus();
    let _ = private;
    let app_close = app.clone();
    win.on_window_event(move |e| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = e {
            // Keep the window until the page is safely back in Seek's column.
            api.prevent_close();
            let app = app_close.clone();
            tauri::async_runtime::spawn(async move { attach(&app, id) });
        }
    });
    match next {
        Some(n) => select(app, n),
        None => {
            layout(app);
            changed(app);
        }
    }
    Ok(())
}

/// Brings a tab from its own window back into Seek's column, in front.
pub fn attach<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let Some(label) = with(app, |b| b.get_mut(id).and_then(|t| t.window.take())) else { return };
    if let (Some(wv), Some(main)) = (app.get_webview(&tab::label(id)), app.get_window("main")) {
        let _ = wv.set_auto_resize(false);
        let _ = wv.reparent(&main);
        let _ = wv.hide();
        with(app, |b| {
            if let Some(t) = b.get_mut(id) {
                t.state = State::Hidden;
                t.hidden_since = Some(Instant::now());
            }
        });
    }
    if let Some(w) = app.get_window(&label) {
        let _ = w.destroy();
    }
    select(app, id);
}

pub fn close<R: Runtime>(app: &AppHandle<R>, id: u64) {
    // A tab in its own window: that window goes too (after the tab is gone,
    // so closing it doesn't bring the tab back).
    let own_window = with(app, |b| b.get(id).and_then(|t| t.window.clone()));
    let next = with(app, |b| {
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return None };
        let t = b.tabs.remove(i);
        if !t.private {
            b.closed.push((t.url, t.title, t.space));
            if b.closed.len() > 50 {
                b.closed.remove(0);
            }
        }
        for s in b.spaces.iter_mut() {
            if s.split.map_or(false, |(x, y, _)| x == id || y == id) {
                s.split = None;
            }
            if s.active == Some(id) {
                s.active = None;
            }
        }
        if b.active != Some(id) {
            return None;
        }
        b.active = None;
        // The neighbour below in the same space takes its place, or the one above.
        let same: Vec<usize> = (0..b.tabs.len()).filter(|&j| b.tabs[j].space == t.space).collect();
        same.iter().find(|&&j| j >= i).or_else(|| same.last()).map(|&j| b.tabs[j].id)
    });
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.close();
    }
    if let Some(w) = own_window.and_then(|l| app.get_window(&l)) {
        let _ = w.destroy();
    }
    match next {
        Some(n) => select(app, n),
        None => changed(app),
    }
}

pub fn reopen_closed<R: Runtime>(app: &AppHandle<R>) {
    let id = with(app, |b| {
        let (url, title, space) = b.closed.pop()?;
        let space = if b.spaces.iter().any(|s| s.id == space) { space } else { b.active_space };
        let saved_space = b.active_space;
        b.active_space = space;
        let id = b.add(url, title, false);
        b.active_space = saved_space;
        Some(id)
    });
    if let Some(id) = id {
        select(app, id);
    }
}

pub fn duplicate<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some((url, private)) = with(app, |b| b.get(id).map(|t| (t.url.clone(), t.private))) {
        open(app, url, false, private);
    }
}

pub fn toggle_pin<R: Runtime>(app: &AppHandle<R>, id: u64) {
    with(app, |b| {
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = b.tabs.remove(i);
        t.pinned = !t.pinned;
        let at = b.tabs.iter().take_while(|t| t.pinned).count();
        b.tabs.insert(at, t);
    });
    changed(app);
}

/// Drag and drop in the column: `id` goes before `before` (or to the end).
pub fn move_tab<R: Runtime>(app: &AppHandle<R>, id: u64, before: Option<u64>, pinned: bool) {
    with(app, |b| {
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = b.tabs.remove(i);
        t.pinned = pinned;
        let at = before.and_then(|x| b.tabs.iter().position(|t| t.id == x)).unwrap_or(b.tabs.len());
        b.tabs.insert(at, t);
    });
    changed(app);
}

pub fn close_others<R: Runtime>(app: &AppHandle<R>, keep: u64, below_only: bool) {
    let ids: Vec<u64> = with(app, |b| {
        let space = b.get(keep).map(|t| t.space).unwrap_or(b.active_space);
        let pos = b.tabs.iter().position(|t| t.id == keep).unwrap_or(0);
        b.tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| t.space == space && t.id != keep && !t.pinned && (!below_only || *i > pos))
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
        let other = with_id.filter(|o| *o != a).or_else(|| {
            let ids = b.space_tabs(space);
            let i = ids.iter().position(|t| *t == a)?;
            ids.get(i + 1).or_else(|| i.checked_sub(1).and_then(|j| ids.get(j))).copied()
        })?;
        if let Some(s) = b.space_mut(space) {
            s.split = Some((a, other, 0.5));
        }
        Some(a)
    });
    if let Some(a) = front {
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
        if let Some(wv) = app.get_webview(&tab::label(other)) {
            let _ = wv.hide();
        }
        with(app, |b| {
            if let Some(t) = b.get_mut(other) {
                t.state = State::Hidden;
                t.hidden_since = Some(Instant::now());
            }
        });
        layout(app);
        changed(app);
    }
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
pub fn cover<R: Runtime>(app: &AppHandle<R>) {
    let ids = with(app, |b| {
        b.covered = true;
        let Some(a) = b.active else { return vec![] };
        match b.partner(a) {
            Some((x, y, _)) => vec![x, y],
            None => vec![a],
        }
    });
    for id in ids {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let _ = wv.hide();
        }
    }
}

pub fn uncover<R: Runtime>(app: &AppHandle<R>) {
    let active = with(app, |b| {
        let was = b.covered;
        b.covered = false;
        b.active.filter(|_| was)
    });
    let Some(id) = active else { return };
    for (tid, area) in page_slots(app, id) {
        if let Some(wv) = app.get_webview(&tab::label(tid)) {
            place(&wv, area);
            let _ = wv.show();
        }
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.set_focus();
    }
}

pub fn set_peek<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let changed_now = with(app, |b| std::mem::replace(&mut b.peek, on) != on);
    if changed_now {
        layout(app);
    }
}

pub fn focus_page<R: Runtime>(app: &AppHandle<R>) {
    uncover(app);
    if let Some(wv) = with(app, |b| b.active).and_then(|id| app.get_webview(&tab::label(id))) {
        let _ = wv.set_focus();
    }
}

/// A tab's page asked for something that changes its row (icon, sound...).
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
    History,
    Settings,
    Claude,
    Downloads,
}

/// Claude beside the page you're on (Ctrl+J, or the Claude button). Pressed
/// again, it closes the split. With nothing open, Claude gets the whole window.
pub fn claude<R: Runtime>(app: &AppHandle<R>) {
    let s = crate::settings::get();
    let url = if s.claude_url.trim().is_empty() { "https://claude.ai/new".to_string() } else { s.claude_url.clone() };
    let is_claude = |u: &str| crate::sites::host_of(u).ends_with("claude.ai");
    let (active, existing, split_with_claude) = with(app, |b| {
        let active = b.active;
        let existing = b.tabs.iter().find(|t| t.space == b.active_space && is_claude(&t.url)).map(|t| t.id);
        let split = active.and_then(|a| b.partner(a)).map_or(false, |(x, y, _)| {
            [x, y].iter().any(|id| b.get(*id).map_or(false, |t| is_claude(&t.url)))
        });
        (active, existing, split)
    });
    if split_with_claude {
        return unsplit(app);
    }
    let on_claude = active.map_or(false, |a| Some(a) == existing);
    match (active, s.claude_beside && !on_claude) {
        (Some(_), true) => {
            let id = existing.or_else(|| open(app, url, true, false));
            if let Some(id) = id {
                split(app, Some(id));
            }
        }
        _ => match existing {
            Some(id) => select(app, id),
            None => {
                open(app, url, false, false);
            }
        },
    }
}

pub fn shortcut<R: Runtime>(app: &AppHandle<R>, key: Shortcut) {
    use Shortcut::*;
    let active = with(app, |b| b.active);
    match key {
        Claude => claude(app),
        Downloads => ui_open(app, "panel", serde_json::json!({ "panel": "downloads" })),
        NewTab => ui_open(app, "palette", serde_json::json!({ "mode": "new" })),
        NewPrivateTab => ui_open(app, "palette", serde_json::json!({ "mode": "private" })),
        Field => ui_open(app, "palette", serde_json::json!({ "mode": "edit" })),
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
            if let Some((url, title)) = active.and_then(|id| with(app, |b| b.get(id).map(|t| (t.url.clone(), t.title.clone())))) {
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
            if let Some(url) = active.and_then(|id| with(app, |b| b.get(id).map(|t| t.url.clone()))) {
                let _ = app.emit_to("ui", "copy", url);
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
    }
}

fn split_tabs<R: Runtime>(app: &AppHandle<R>) {
    split(app, None);
}

pub fn toggle_mute<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let muted = with(app, |b| {
        b.get_mut(id).map(|t| {
            t.muted = !t.muted;
            t.muted
        })
    });
    if let (Some(m), Some(wv)) = (muted, app.get_webview(&tab::label(id))) {
        webview2::set_muted(&wv, m);
    }
    changed(app);
}

/// Shows something of the interface's over the page and gives it the keyboard.
pub fn ui_open<R: Runtime>(app: &AppHandle<R>, what: &str, payload: serde_json::Value) {
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.set_focus();
    }
    let _ = app.emit_to("ui", what, payload);
}

/// Writes the session at once (when the window closes).
pub fn save_now<R: Runtime>(app: &AppHandle<R>) {
    let s = with(app, |b| session::build(&b.spaces, b.active_space, &b.tabs));
    crate::store::save("session.json", &s);
}

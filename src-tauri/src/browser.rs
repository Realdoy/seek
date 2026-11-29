// The browser: the row of tabs, which one is in front, and where pages go.
//
// Rule for this file: never hold the lock while touching a webview. Webview
// calls run on the main thread and may wait for it, and the main thread's
// own handlers (title changes, keys) take the lock too.

use crate::session::{self, Session};
use crate::tab::{self, State, Tab, TabView};
use crate::webview2;
use serde::Serialize;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Webview, WebviewBuilder,
    WebviewUrl,
};

/// Width of the column on the left, in logical pixels.
pub const COLUMN: f64 = 260.0;

#[derive(Default)]
pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: Option<u64>,
    next_id: u64,
    closed: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Shared(pub Mutex<Browser>);

#[derive(Serialize, Clone)]
pub struct Snapshot {
    pub tabs: Vec<TabView>,
    pub active: Option<u64>,
}

impl Browser {
    fn add(&mut self, url: String, title: String, pinned: bool) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let tab = Tab::new(id, url, title, pinned);
        // New tabs go right after the one in front, as in most browsers.
        let at = self
            .active
            .and_then(|a| self.tabs.iter().position(|t| t.id == a))
            .map(|i| i + 1)
            .unwrap_or(self.tabs.len());
        self.tabs.insert(at, tab);
        id
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { tabs: self.tabs.iter().map(TabView::from).collect(), active: self.active }
    }
}

fn shared<R: Runtime>(app: &AppHandle<R>) -> &Shared {
    app.state::<Shared>().inner()
}

pub fn snapshot<R: Runtime>(app: &AppHandle<R>) -> Snapshot {
    shared(app).0.lock().unwrap().snapshot()
}

/// Tells the interface what changed and writes the session.
pub fn changed<R: Runtime>(app: &AppHandle<R>) {
    let (snap, tabs, active) = {
        let b = shared(app).0.lock().unwrap();
        (b.snapshot(), b.tabs.clone(), b.active)
    };
    let _ = app.emit_to("ui", "tabs", snap);
    session::save(app, &tabs, active);
}

/// Where the page goes: everything right of the column.
fn page_rect<R: Runtime>(app: &AppHandle<R>) -> (LogicalPosition<f64>, LogicalSize<f64>) {
    let size = app
        .get_window("main")
        .and_then(|w| {
            let scale = w.scale_factor().ok()?;
            Some(w.inner_size().ok()?.to_logical::<f64>(scale))
        })
        .unwrap_or(LogicalSize::new(1280.0, 800.0));
    (
        LogicalPosition::new(COLUMN, 0.0),
        LogicalSize::new((size.width - COLUMN).max(1.0), size.height.max(1.0)),
    )
}

/// Puts the interface and the page in front back where they belong.
pub fn layout<R: Runtime>(app: &AppHandle<R>) {
    if let (Some(window), Some(ui)) = (app.get_window("main"), app.get_webview("ui")) {
        if let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            let size = size.to_logical::<f64>(scale);
            let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
            let _ = ui.set_size(size);
        }
    }
    let active = shared(app).0.lock().unwrap().active;
    if let Some(wv) = active.and_then(|id| app.get_webview(&tab::label(id))) {
        let (pos, size) = page_rect(app);
        let _ = wv.set_position(pos);
        let _ = wv.set_size(size);
    }
}

pub fn restore<R: Runtime>(app: &AppHandle<R>, saved: Session) {
    let active = {
        let mut b = shared(app).0.lock().unwrap();
        let ids: Vec<u64> = saved
            .tabs
            .into_iter()
            .map(|t| {
                b.next_id += 1;
                let id = b.next_id;
                b.tabs.push(Tab::new(id, t.url, t.title, t.pinned));
                id
            })
            .collect();
        saved.active.and_then(|i| ids.get(i).copied())
    };
    match active {
        Some(id) => select(app, id),
        None => changed(app),
    }
}

/// Opens a new tab. In front unless `background`.
pub fn open<R: Runtime>(app: &AppHandle<R>, url: String, background: bool) {
    if url.is_empty() {
        return;
    }
    let id = shared(app).0.lock().unwrap().add(url.clone(), url, false);
    if background {
        changed(app);
    } else {
        select(app, id);
    }
}

/// Brings a tab to the front, making its webview if it has none.
pub fn select<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let (previous, wake) = {
        let mut b = shared(app).0.lock().unwrap();
        let Some(t) = b.get_mut(id) else { return };
        let wake = if t.state.has_webview() { None } else { Some(t.url.clone()) };
        t.state = State::Awake;
        t.hidden_since = None;
        let previous = b.active.replace(id).filter(|p| *p != id);
        if let Some(p) = previous.and_then(|p| b.get_mut(p)) {
            if p.state == State::Awake {
                p.state = State::Hidden;
                p.hidden_since = Some(Instant::now());
            }
        }
        (previous, wake)
    };

    let (pos, size) = page_rect(app);
    match wake {
        Some(url) => {
            if let Err(e) = make_webview(app, id, &url, pos, size) {
                eprintln!("could not open tab {id}: {e}");
            }
        }
        None => {
            if let Some(wv) = app.get_webview(&tab::label(id)) {
                let _ = wv.set_position(pos);
                let _ = wv.set_size(size);
                let _ = wv.show();
                webview2::wake(&wv);
            }
        }
    }
    if let Some(wv) = previous.and_then(|p| app.get_webview(&tab::label(p))) {
        let _ = wv.hide();
        webview2::lower(&wv);
    }
    changed(app);
}

/// The only place a page's webview is made. All of them share the app's one
/// WebView2 user-data folder, so they share one browser process.
fn make_webview<R: Runtime>(
    app: &AppHandle<R>,
    id: u64,
    url: &str,
    pos: LogicalPosition<f64>,
    size: LogicalSize<f64>,
) -> Result<Webview<R>, String> {
    let window = app.get_window("main").ok_or("no window")?;
    // A tab put to sleep a moment ago may still be closing its old webview.
    if let Some(old) = app.get_webview(&tab::label(id)) {
        let _ = old.close();
    }
    let parsed = url.parse().map_err(|e| format!("{e}"))?;

    let on_title = app.clone();
    let on_load = app.clone();
    let on_new = app.clone();
    let builder = WebviewBuilder::new(tab::label(id), WebviewUrl::External(parsed))
        .on_document_title_changed(move |_wv, title| {
            if let Some(t) = shared(&on_title).0.lock().unwrap().get_mut(id) {
                t.title = title;
            }
            changed(&on_title);
        })
        .on_page_load(move |wv, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let url = wv.url().map(|u| u.to_string()).unwrap_or_default();
                if let Some(t) = shared(&on_load).0.lock().unwrap().get_mut(id) {
                    t.url = url;
                }
                changed(&on_load);
            }
        })
        // Links that ask for a new window open as a new tab beside this one.
        .on_new_window(move |url, _features| {
            let app = on_new.clone();
            tauri::async_runtime::spawn(async move { open(&app, url.to_string(), false) });
            NewWindowResponse::Deny
        });

    let wv = window.add_child(builder, pos, size).map_err(|e| e.to_string())?;
    webview2::watch_keys(&wv, app.clone());
    Ok(wv)
}

pub fn navigate<R: Runtime>(app: &AppHandle<R>, input: &str) {
    let url = crate::omnibox::resolve(input);
    if url.is_empty() {
        return;
    }
    let active = shared(app).0.lock().unwrap().active;
    match active {
        None => open(app, url, false),
        Some(id) => match app.get_webview(&tab::label(id)) {
            Some(wv) => {
                if let Ok(parsed) = url.parse() {
                    let _ = wv.navigate(parsed);
                }
                focus_page(app);
            }
            None => {
                if let Some(t) = shared(app).0.lock().unwrap().get_mut(id) {
                    t.url = url;
                    t.state = State::Unloaded;
                }
                select(app, id);
            }
        },
    }
}

pub fn close<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let next = {
        let mut b = shared(app).0.lock().unwrap();
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return };
        let t = b.tabs.remove(i);
        b.closed.push((t.url, t.title));
        if b.closed.len() > 50 {
            b.closed.remove(0);
        }
        if b.active == Some(id) {
            b.active = None;
            // The neighbour below takes its place, or the one above.
            b.tabs.get(i).or_else(|| i.checked_sub(1).and_then(|j| b.tabs.get(j))).map(|t| t.id)
        } else {
            None
        }
    };
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.close();
    }
    match next {
        Some(n) => select(app, n),
        None => changed(app),
    }
}

pub fn reopen_closed<R: Runtime>(app: &AppHandle<R>) {
    let last = shared(app).0.lock().unwrap().closed.pop();
    if let Some((url, title)) = last {
        let id = shared(app).0.lock().unwrap().add(url, title, false);
        select(app, id);
    }
}

pub fn toggle_pin<R: Runtime>(app: &AppHandle<R>, id: u64) {
    {
        let mut b = shared(app).0.lock().unwrap();
        let Some(i) = b.tabs.iter().position(|t| t.id == id) else { return };
        let mut t = b.tabs.remove(i);
        t.pinned = !t.pinned;
        // Pins sit together at the top, in the order they were pinned.
        let at = b.tabs.iter().take_while(|t| t.pinned).count();
        b.tabs.insert(at, t);
    }
    changed(app);
}

/// Next or previous tab (Ctrl+Tab, Ctrl+Shift+Tab).
pub fn step<R: Runtime>(app: &AppHandle<R>, forward: bool) {
    let target = {
        let b = shared(app).0.lock().unwrap();
        let n = b.tabs.len();
        if n == 0 {
            return;
        }
        let i = b.active.and_then(|a| b.tabs.iter().position(|t| t.id == a)).unwrap_or(0);
        let j = if forward { (i + 1) % n } else { (i + n - 1) % n };
        b.tabs[j].id
    };
    select(app, target);
}

/// Gives the keyboard back to the page in front (Enter or Esc in the field).
pub fn focus_page<R: Runtime>(app: &AppHandle<R>) {
    let active = shared(app).0.lock().unwrap().active;
    if let Some(wv) = active.and_then(|id| app.get_webview(&tab::label(id))) {
        let _ = wv.set_focus();
    }
}

/// A shortcut pressed while a page had the keyboard.
#[derive(Debug, Clone, Copy)]
pub enum Shortcut {
    NewTab,
    CloseTab,
    ReopenClosed,
    Field,
    NextTab,
    PreviousTab,
}

pub fn shortcut<R: Runtime>(app: &AppHandle<R>, key: Shortcut) {
    let active = shared(app).0.lock().unwrap().active;
    match key {
        Shortcut::NewTab => focus_field(app, true),
        Shortcut::Field => focus_field(app, false),
        Shortcut::CloseTab => {
            if let Some(id) = active {
                close(app, id)
            }
        }
        Shortcut::ReopenClosed => reopen_closed(app),
        Shortcut::NextTab => step(app, true),
        Shortcut::PreviousTab => step(app, false),
    }
}

fn focus_field<R: Runtime>(app: &AppHandle<R>, new_tab: bool) {
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.set_focus();
    }
    let _ = app.emit_to("ui", "focus-field", new_tab);
}

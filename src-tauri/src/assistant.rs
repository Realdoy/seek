// The AI chat's own window (Ctrl+J): a normal Windows window with nothing in
// it but the chat site (Claude unless you chose another). Not a Seek window:
// it has no tabs, no interface webview and no entry in browser.rs. The same
// chat can also sit in a small window, or in a panel at the right of a Seek
// window; moving between them moves the one webview, so nothing reloads.
//
// Rules here: everything that makes, moves or closes a window runs off the
// main thread, one at a time (OP), which is also what prevents a second
// window. Window events (main thread) never wait for OP, and STATE is never
// held while touching a window.

use crate::browser::{self, Shortcut};
use crate::{tab, webview2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent}, window::Color, AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Runtime, Url, Webview,
    WebviewBuilder, WebviewUrl, Window, WindowEvent,
};

/// The chat's page answers to a tab number no tab ever gets (they start at 1),
/// so passwords, zoom, ad blocking and downloads work in it as in any tab.
pub const ID: u64 = 0;
/// The chat's own window.
pub const WINDOW: &str = "assistant";
const FILE: &str = "assistant-window.json";
const HOME: &str = "https://claude.ai/new";

type Login = Option<[u8; 16]>;

static OP: Mutex<()> = Mutex::new(());
/// Counts each time the chat is hidden, so an old timer doesn't close it.
static HIDDEN: AtomicU64 = AtomicU64::new(0);
static STATE: Mutex<State> = Mutex::new(State { docked: None, tucked: false, compact: false, login: None, site: String::new(), page: String::new() });

struct State {
    /// The Seek window whose side panel shows the chat, if it is docked.
    docked: Option<String>,
    /// The panel is put away for now (Ctrl+J again), its page kept.
    tucked: bool,
    /// The window has its small size.
    compact: bool,
    /// Whose sign-ins the page uses (a space with separate logins has its own).
    login: Login,
    /// The chat site it was opened for (Your AI can be changed in Settings).
    site: String,
    /// The address showing, to tell a link in a chat from a step of signing in.
    page: String,
}

/// Where a window was: position in real pixels (they mean the same on every
/// monitor), size in scaled ones (so it keeps its size on another monitor).
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Place {
    x: i32,
    y: i32,
    w: f64,
    h: f64,
    max: bool,
}

#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
struct Saved {
    window: Place,
    compact: Place,
    /// The last chat, per login.
    pages: BTreeMap<String, String>,
}

fn login_key(login: Login) -> String {
    login.map_or("main".into(), |p| p.iter().map(|b| format!("{b:02x}")).collect())
}

fn view<R: Runtime>(app: &AppHandle<R>) -> Option<Webview<R>> {
    app.get_webview(&tab::label(ID))
}

/// The space whose sign-ins the chat uses, as permissions.rs names it ("" = shared).
pub fn space<R: Runtime>(app: &AppHandle<R>) -> String {
    let login = STATE.lock().unwrap().login;
    let own = login.and_then(|_| browser::with(app, |b| b.spaces.iter().find(|s| s.profile() == login).map(|s| s.id)));
    own.map(|id| id.to_string()).unwrap_or_default()
}

/// Is the chat's page there (shown or not)?
pub fn is_open<R: Runtime>(app: &AppHandle<R>) -> bool {
    view(app).is_some()
}

/// The chat's window asks for the microphone, camera...: there is no column for
/// Seek's card, so Windows shows the same choices over the chat. The answer
/// goes where the card's goes, so Settings › Permissions has it too.
pub fn ask_permission<R: Runtime>(app: &AppHandle<R>, id: u64, p: crate::permissions::Pending) {
    static ONE: Mutex<()> = Mutex::new(());
    let app = app.clone();
    std::thread::spawn(move || {
        let _one = ONE.lock().unwrap();
        // The dialog before this one may have settled it.
        if crate::permissions::check(&p).is_some() {
            return;
        }
        let who = p.origin.strip_prefix("https://").unwrap_or(&p.origin);
        let question = format!("{who} wants to {}", crate::permissions::wording(&p.kind));
        let choices: Vec<_> = crate::permissions::choices(&p).into_iter().filter(|c| *c != "dismiss").map(|c| (c, choice_text(c))).collect();
        let choice = app.get_window(WINDOW).and_then(|w| choose(&w, &title(), &question, &choices)).unwrap_or("dismiss");
        crate::commands::settle_permission(&app, id, choice);
    });
}

fn choice_text(choice: &str) -> &'static str {
    match choice {
        "once" => "Allow once",
        "session" => "Allow until Seek closes",
        "always" => "Always allow",
        "block" => "Block until Seek closes",
        _ => "Always block",
    }
}

/// The chat has its own window (not the side panel).
pub fn standalone() -> bool {
    STATE.lock().unwrap().docked.is_none()
}

// ---------------------------------------------------------------- which links stay

fn home() -> String {
    let url = crate::settings::get().claude_url;
    if url.trim().is_empty() { HOME.into() } else { url.trim().into() }
}

fn name() -> &'static str {
    let host = crate::sites::host_of(&home());
    [("claude.ai", "Claude"), ("chatgpt.com", "ChatGPT"), ("gemini.google.com", "Gemini"), ("perplexity.ai", "Perplexity")]
        .iter()
        .find(|(h, _)| same_site(&host, h))
        .map_or("AI chat", |(_, n)| n)
}

fn same_site(host: &str, home: &str) -> bool {
    let (host, home) = (host.trim_start_matches("www."), home.trim_start_matches("www."));
    !home.is_empty() && (host == home || host.ends_with(&format!(".{home}")))
}

/// A page that is part of signing in or out.
fn signing_in(url: &Url) -> bool {
    const STEPS: &[&str] = &["login", "signin", "sign-in", "signup", "logout", "sso", "oauth", "auth", "magic-link", "verify"];
    let host = url.host_str().unwrap_or("");
    ["accounts.", "login.", "auth.", "appleid."].iter().any(|p| host.starts_with(p))
        || url.path_segments().into_iter().flatten().take(2).any(|s| STEPS.contains(&s))
}

/// May the chat window itself go from `from` to `to`? The chat site always; any
/// site while signing in (a company's own sign-in page can be anywhere). A
/// link followed out of a chat belongs in Seek.
fn stays(from: &str, to: &Url, home: &str) -> bool {
    if !matches!(to.scheme(), "http" | "https") {
        return true; // about:blank, blob: (mailto: and the like go to Windows)
    }
    let home = Url::parse(home).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    if same_site(to.host_str().unwrap_or(""), &home) {
        return true;
    }
    match Url::parse(from) {
        Ok(f) if same_site(f.host_str().unwrap_or(""), &home) => signing_in(&f) || sign_in_host(to),
        _ => true, // the first page, or in the middle of signing in elsewhere
    }
}

/// The big sign-in pages. github.com is only one under /login: a link to
/// github.com/someone/oauth-thing in a chat is just a link.
fn sign_in_host(url: &Url) -> bool {
    browser::is_sign_in(url) && (url.host_str() != Some("github.com") || url.path().starts_with("/login"))
}

/// Opens a link from the chat as a tab, in the Seek window you last used and in
/// a space with the same sign-ins as the chat.
pub fn to_seek<R: Runtime>(app: &AppHandle<R>, url: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (login, docked) = {
            let s = STATE.lock().unwrap();
            (s.login, s.docked.clone())
        };
        if let Some(win) = docked {
            browser::focus_window(&app, &win);
        }
        let other = browser::with(&app, |b| {
            let fits = |id: u64| b.spaces.iter().any(|s| s.id == id && s.profile() == login);
            if fits(b.active_space) { None } else { b.spaces.iter().find(|s| s.agent.is_empty() && s.profile() == login).map(|s| s.id) }
        });
        if let Some(space) = other {
            browser::switch_space(&app, space);
        }
        browser::open(&app, url, false, false);
        seek_forward(&app);
    });
}

fn seek_forward<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_window(&browser::with(app, |b| b.cur().to_string())) {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ---------------------------------------------------------------- opening and closing

/// Ctrl+J and the AI button.
pub fn press<R: Runtime>(app: &AppHandle<R>) {
    run(app, |app| {
        let (docked, tucked) = {
            let s = STATE.lock().unwrap();
            (s.docked.clone(), s.tucked)
        };
        if let Some(win) = docked {
            // The panel has no close button of its own: the same key puts it
            // away, or brings it over from another Seek window.
            if view(app).is_some() && !tucked && win == browser::with(app, |b| b.cur().to_string()) {
                return tuck(app, &win);
            }
        } else if let Some(w) = app.get_window(WINDOW) {
            if crate::settings::get().ai_toggle && in_front(&w) {
                return hide(app, &w);
            }
        }
        show(app);
    });
}

/// "Open in own window / small window / side panel": there, and in front.
pub fn open<R: Runtime>(app: &AppHandle<R>) {
    run(app, show);
}

/// Another chat site was chosen while this one was open: go to that one.
fn right_site<R: Runtime>(app: &AppHandle<R>) {
    let host = crate::sites::host_of(&home());
    let before = std::mem::replace(&mut STATE.lock().unwrap().site, host.clone());
    if before != host {
        new_chat(app); // nothing to do if it isn't open yet
    }
}

/// "New chat" from the title bar's menu.
fn new_chat<R: Runtime>(app: &AppHandle<R>) {
    if let (Some(wv), Ok(url)) = (view(app), home().parse()) {
        let _ = wv.navigate(url);
    }
}

pub fn close<R: Runtime>(app: &AppHandle<R>) {
    run(app, close_now);
}

/// Settings changed: the chat moves to its new place, if it is open.
pub fn settings_changed<R: Runtime>(app: &AppHandle<R>) {
    if view(app).is_none() {
        return;
    }
    run(app, |app| {
        right_site(app);
        let s = crate::settings::get();
        let (docked, compact) = {
            let st = STATE.lock().unwrap();
            (st.docked.is_some(), st.compact)
        };
        let now = if docked { "docked" } else if compact { "compact" } else { "window" };
        if s.ai_open != now {
            show(app);
        } else if let Some(w) = app.get_window(WINDOW) {
            let _ = w.set_always_on_top(s.ai_on_top);
            let _ = w.set_title(&title());
        }
    });
}

/// One thing at a time, off the main thread.
fn run<R: Runtime>(app: &AppHandle<R>, f: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = OP.lock().unwrap();
        f(&app);
    });
}

fn title() -> String {
    format!("{} \u{2014} Seek", name())
}

fn show<R: Runtime>(app: &AppHandle<R>) {
    let s = crate::settings::get();
    let login = browser::with(app, |b| b.spaces.iter().find(|x| x.id == b.active_space).and_then(|x| x.profile()));
    // This space signs in separately: its own chat, never the other login's.
    if view(app).is_some() && STATE.lock().unwrap().login != login {
        remember(app);
        end_page(app);
    }
    {
        let mut st = STATE.lock().unwrap();
        st.login = login;
        if view(app).is_none() {
            st.page.clear();
        }
    }
    right_site(app);
    let done = if s.ai_open == "docked" { show_docked(app) } else { show_window(app, s.ai_open == "compact", s.ai_on_top) };
    if let Err(e) = done {
        browser::emit_here(app, "toast", format!("{} couldn't open: {e}", name()));
    } else if name() == "Claude" {
        // The column's quiet "Get the Seek plugin for Claude?" card.
        browser::emit_here(app, "claude-open", ());
    }
}

fn show_window<R: Runtime>(app: &AppHandle<R>, compact: bool, on_top: bool) -> Result<(), String> {
    let before = STATE.lock().unwrap().docked.clone();
    let existing = app.get_window(WINDOW);
    let fresh = existing.is_none();
    let w = match existing {
        Some(w) => w,
        None => build_window(app)?,
    };
    let resize = fresh || STATE.lock().unwrap().compact != compact;
    if resize {
        if !fresh {
            remember(app);
        }
        STATE.lock().unwrap().compact = compact;
        put(app, &w, compact);
    }
    let _ = w.set_always_on_top(on_top);
    let _ = w.set_title(&title());
    let wv = match view(app) {
        Some(wv) => {
            if before.is_some() {
                browser::reparent(app, &wv, &w)?;
            }
            wv
        }
        None => match make_page(app, &w, (0.0, 0.0, 480.0, 640.0)) {
            Ok(wv) => wv,
            Err(e) => {
                // Never an empty window left behind.
                let _ = w.destroy();
                return Err(e);
            }
        },
    };
    {
        let mut st = STATE.lock().unwrap();
        (st.docked, st.tucked) = (None, false);
    }
    if let Some(win) = before {
        browser::layout_window(app, &win);
    }
    fill(&w);
    webview2::wake(&wv);
    let _ = wv.show();
    // Windows animates these itself (and doesn't when animations are off).
    let _ = w.show();
    if w.is_minimized().unwrap_or(false) {
        let _ = w.unminimize();
    }
    let _ = w.set_focus();
    let _ = wv.set_focus();
    Ok(())
}

fn show_docked<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let win = browser::with(app, |b| b.cur().to_string());
    let host = app.get_window(&win).ok_or("that window is gone")?;
    let old = app.get_window(WINDOW);
    if old.is_some() {
        remember(app);
    }
    let before = {
        let mut st = STATE.lock().unwrap();
        st.tucked = false;
        st.docked.replace(win.clone())
    };
    let wv = match view(app) {
        Some(wv) => {
            if before.as_deref() != Some(win.as_str()) {
                browser::reparent(app, &wv, &host)?;
            }
            wv
        }
        None => match make_page(app, &host, (0.0, 0.0, 420.0, 640.0)) {
            Ok(wv) => wv,
            Err(e) => {
                STATE.lock().unwrap().docked = None;
                browser::layout(app);
                return Err(e);
            }
        },
    };
    if let Some(w) = old {
        let _ = w.destroy();
    }
    if let Some(b) = before.filter(|b| *b != win) {
        browser::layout_window(app, &b);
    }
    webview2::wake(&wv);
    browser::layout_window(app, &win);
    let _ = host.unminimize();
    let _ = host.set_focus();
    let _ = wv.set_focus();
    Ok(())
}

/// Out of sight but still running (an answer goes on being written).
fn hide<R: Runtime>(app: &AppHandle<R>, w: &Window<R>) {
    remember(app);
    let _ = w.hide();
    if let Some(wv) = view(app) {
        let _ = wv.hide();
        webview2::lower(&wv);
    }
    close_later(app);
}

/// Another profile takes this one's place: its own window goes too (Ctrl+J
/// brings it back). The side panel is part of the window it's in.
pub fn out_of_sight<R: Runtime>(app: &AppHandle<R>) {
    run(app, |app| {
        if let Some(w) = app.get_window(WINDOW).filter(|w| w.is_visible().unwrap_or(false)) {
            hide(app, &w);
        }
    });
}

/// The same for the side panel.
fn tuck<R: Runtime>(app: &AppHandle<R>, win: &str) {
    remember(app);
    STATE.lock().unwrap().tucked = true;
    if let Some(wv) = view(app) {
        let _ = wv.hide();
        webview2::lower(&wv);
    }
    browser::layout_window(app, win);
    browser::focus_page(app);
    close_later(app);
}

fn on_show<R: Runtime>(app: &AppHandle<R>) -> bool {
    if STATE.lock().unwrap().docked.is_some() {
        return !STATE.lock().unwrap().tucked;
    }
    app.get_window(WINDOW).map_or(false, |w| w.is_visible().unwrap_or(false))
}

/// Hidden as long as it takes a tab to fall asleep, the chat gives its memory
/// back too. It opens on the same chat again.
fn close_later<R: Runtime>(app: &AppHandle<R>) {
    let Some((_, secs)) = crate::settings::get().pace() else { return };
    let turn = HIDDEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(secs));
        let _one = OP.lock().unwrap();
        if HIDDEN.load(Ordering::SeqCst) == turn && !on_show(&app) {
            close_now(&app);
        }
    });
}

/// Closes the page, and what it was still asking for.
fn end_page<R: Runtime>(app: &AppHandle<R>) {
    if let Some(wv) = view(app) {
        let _ = wv.close();
    }
    webview2::drop_permissions(app, crate::permissions::left(ID));
}

/// Really closed: its page's memory comes back. The chat itself is kept by the
/// site, and the address is remembered for next time.
fn close_now<R: Runtime>(app: &AppHandle<R>) {
    remember(app);
    end_page(app);
    if let Some(w) = app.get_window(WINDOW) {
        let _ = w.destroy();
    }
    let docked = STATE.lock().unwrap().docked.take();
    if let Some(win) = docked {
        browser::layout_window(app, &win);
        browser::focus_page(app);
    }
}

/// Seek is closing. On the main thread, so it must not wait for OP.
pub fn shutdown<R: Runtime>(app: &AppHandle<R>) {
    remember(app);
    if let Some(w) = app.get_window(WINDOW) {
        let _ = w.destroy();
    }
}

/// A Seek window is about to close: its side panel goes with it.
pub fn window_closing<R: Runtime>(app: &AppHandle<R>, win: &str) {
    if STATE.lock().unwrap().docked.as_deref() != Some(win) {
        return;
    }
    remember(app);
    STATE.lock().unwrap().docked = None;
    end_page(app);
}

/// The page's process died: start it again on the same chat.
pub fn crashed<R: Runtime>(app: &AppHandle<R>) {
    run(app, |app| {
        remember(app);
        end_page(app);
        // Hidden: it starts again when it is next asked for.
        if on_show(app) {
            show(app);
        }
    });
}

// ---------------------------------------------------------------- the page

fn make_page<R: Runtime>(app: &AppHandle<R>, window: &Window<R>, area: (f64, f64, f64, f64)) -> Result<Webview<R>, String> {
    let login = STATE.lock().unwrap().login;
    let start = start_page(&crate::store::load::<Saved>(FILE), login, &home(), crate::settings::get().ai_resume);
    let (on_nav, on_new, on_load) = (app.clone(), app.clone(), app.clone());
    let mut b = WebviewBuilder::new(tab::label(ID), WebviewUrl::External(start.parse().map_err(|e| format!("{e}"))?))
        .background_color(paper(app))
        .disable_drag_drop_handler() // a file dropped on the chat is the chat's
        .zoom_hotkeys_enabled(browser::PAGE_ZOOM)
        .initialization_script(webview2::FILL_JS)
        // No room for Seek's print window there: the engine's.
        .initialization_script("window.__seekNoPrint = true;")
        .initialization_script(webview2::FINDKEY_JS)
        .browser_extensions_enabled(crate::extensions::enabled())
        .additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars())
        .on_navigation(move |url| {
            if crate::omnibox::is_internal(url) {
                return false;
            }
            let from = STATE.lock().unwrap().page.clone();
            let ok = stays(&from, url, &home());
            if !ok {
                to_seek(&on_nav, url.to_string());
            }
            ok
        })
        .on_page_load(move |_, load| {
            if load.event() == PageLoadEvent::Started {
                // "Allow once" was for the page before.
                webview2::drop_permissions(&on_load, crate::permissions::left(ID));
            }
        })
        .on_new_window(move |url, features| {
            if !browser::may_open(ID) {
                return NewWindowResponse::Deny;
            }
            // Sign-ins and real popups stay tied to the page that opened them.
            let size = browser::popup_size(ID, &features);
            if size.is_some() || !matches!(url.scheme(), "http" | "https") || sign_in_host(&url) {
                match browser::popup_window(&on_new, ID, url.clone(), browser::Asked::Tauri(features), size, false, login) {
                    Ok(window) => {
                        // Or it would open underneath.
                        let _ = window.set_always_on_top(standalone() && crate::settings::get().ai_on_top);
                        return NewWindowResponse::Create { window };
                    }
                    Err(e) => eprintln!("popup: {e}"),
                }
            }
            if matches!(url.scheme(), "http" | "https") {
                to_seek(&on_new, url.to_string());
            }
            NewWindowResponse::Deny
        });
    b = browser::own_storage(b);
    if let Some(p) = login {
        b = browser::separate_logins(app, b, p);
    }
    browser::add_page(app, window, b, area, ID, None)
}

/// The last chat with this login, if it is still the same chat site.
fn start_page(saved: &Saved, login: Login, home: &str, resume: bool) -> String {
    let host = crate::sites::host_of(home);
    saved
        .pages
        .get(&login_key(login))
        .filter(|u| resume && u.starts_with("https://") && same_site(&crate::sites::host_of(u), &host))
        .cloned()
        .unwrap_or_else(|| home.to_string())
}

/// The page's address changed (also inside the page, chat to chat).
pub fn moved(url: String) {
    STATE.lock().unwrap().page = url;
}

/// What shows before the page has drawn: no white flash in the dark.
fn paper<R: Runtime>(app: &AppHandle<R>) -> Color {
    let dark = match crate::settings::get().effective_theme() {
        "dark" => true,
        "light" => false,
        _ => app.get_window(browser::MAIN).and_then(|w| w.theme().ok()) == Some(tauri::Theme::Dark),
    };
    if dark { Color(38, 38, 36, 255) } else { Color(250, 249, 245, 255) }
}

/// A key pressed in the chat. In its own window only a few are Seek's; the
/// rest belong to the chat (Ctrl+K searches Claude's chats). In the side panel
/// they all work as they do beside it. Returns whether Seek took it.
pub fn key<R: Runtime>(app: &AppHandle<R>, key: Shortcut) -> bool {
    use Shortcut::*;
    let docked = STATE.lock().unwrap().docked.clone();
    let app = app.clone();
    match (key, docked) {
        (Claude, _) => press(&app),
        (CloseTab, _) => close(&app),
        (_, Some(win)) => {
            tauri::async_runtime::spawn(async move {
                browser::focus_window(&app, &win);
                browser::shortcut(&app, key)
            });
        }
        (FullScreen, None) => browser::toggle_full(&app, WINDOW),
        (Downloads, None) => panel(&app, "downloads", None),
        (Settings, None) => panel(&app, "settings", Some("claude")),
        (NewTab | NewWindow, None) => {
            tauri::async_runtime::spawn(async move {
                if matches!(key, NewTab) {
                    seek_forward(&app);
                }
                browser::shortcut(&app, key)
            });
        }
        _ => return false,
    }
    true
}

/// Downloads and Settings have a window of their own: no Seek window needed.
fn panel<R: Runtime>(app: &AppHandle<R>, panel: &'static str, section: Option<&'static str>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = crate::commands::settings_window(app, Some(panel.into()), section.map(Into::into), None);
    });
}

/// Something in the chat went full screen, or left it.
pub fn fullscreen<R: Runtime>(app: &AppHandle<R>, on: bool) {
    // After F11 the window stays full screen when the video ends.
    if let (true, Some(w)) = (standalone(), app.get_window(WINDOW)) {
        let _ = w.set_fullscreen(on || browser::is_full(WINDOW));
    }
}

/// F11 ended full screen: a video in the chat's own window ends with it.
pub fn left_full<R: Runtime>(app: &AppHandle<R>, win: &str) {
    if let Some(wv) = view(app).filter(|_| win == WINDOW) {
        let _ = wv.eval("document.fullscreenElement && document.exitFullscreen()");
    }
}

// ---------------------------------------------------------------- the side panel

/// How much of a Seek window's right side the chat takes (0: none).
pub fn dock_width(win: &str, window_width: f64) -> f64 {
    {
        let s = STATE.lock().unwrap();
        if s.tucked || s.docked.as_deref() != Some(win) {
            return 0.0;
        }
    }
    panel_width(crate::settings::get().ai_dock_width, window_width)
}

fn panel_width(wanted: f64, window: f64) -> f64 {
    wanted.clamp(320.0, 720.0).min(window / 2.0).round()
}

/// Puts the panel beside a Seek window's interface. `width` 0: out of the way
/// (the window is minimized, or a video has the whole of it).
pub fn place_dock<R: Runtime>(app: &AppHandle<R>, win: &str, size: LogicalSize<f64>, width: f64) {
    if STATE.lock().unwrap().docked.as_deref() != Some(win) {
        return;
    }
    let Some(wv) = view(app) else { return };
    if width <= 0.0 {
        let _ = wv.hide();
        return;
    }
    let _ = wv.set_position(LogicalPosition::new(size.width - width, 0.0));
    let _ = wv.set_size(LogicalSize::new(width, size.height));
    let _ = wv.show();
}

// ---------------------------------------------------------------- the window

fn build_window<R: Runtime>(app: &AppHandle<R>) -> Result<Window<R>, String> {
    let w = tauri::window::WindowBuilder::new(app, WINDOW)
        .title(title())
        .background_color(paper(app))
        .inner_size(1000.0, 760.0)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
    crate::glass(app, crate::settings::get().glass); // its title bar follows Seek's theme
    let (app2, win) = (app.clone(), w.clone());
    w.on_window_event(move |e| match e {
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
            fill(&win);
            remember_soon(&app2);
        }
        WindowEvent::Moved(_) => remember_soon(&app2),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            close(&app2);
        }
        _ => {}
    });
    let app = app.clone();
    title_menu(&w, move |item| menu_pick(&app, item));
    Ok(w)
}

/// The page fills its window.
fn fill<R: Runtime>(w: &Window<R>) {
    let Some(wv) = view(w.app_handle()).filter(|v| v.window().label() == WINDOW) else { return };
    if w.is_minimized().unwrap_or(false) {
        return;
    }
    if let (Ok(size), Ok(scale)) = (w.inner_size(), w.scale_factor()) {
        let _ = wv.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = wv.set_size(size.to_logical::<f64>(scale));
    }
}

/// Is enough of the title bar on some screen to take hold of it? (A monitor
/// may be gone since last time.) Screens as x, y, width, height.
fn reachable(p: &Place, scale: f64, screens: &[(i32, i32, i32, i32)]) -> bool {
    let (left, right) = (p.x, p.x + (p.w * scale) as i32);
    screens.iter().any(|&(x, y, w, h)| right.min(x + w) - left.max(x) >= 120 && p.y >= y - 10 && p.y < y + h - 40)
}

/// Its last size and place, or a sensible first one: in the middle of the
/// screen Seek is on, and the small window in that screen's corner.
fn put<R: Runtime>(app: &AppHandle<R>, w: &Window<R>, compact: bool) {
    let saved: Saved = crate::store::load(FILE);
    let p = if compact { saved.compact } else { saved.window };
    if w.is_fullscreen().unwrap_or(false) {
        let _ = w.set_fullscreen(false);
    }
    let _ = w.unmaximize();
    let _ = w.set_min_size(Some(if compact { LogicalSize::new(320.0, 380.0) } else { LogicalSize::new(480.0, 420.0) }));
    let screens = w.available_monitors().unwrap_or_default();
    let rects: Vec<_> = screens.iter().map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
    let on = |x: i32, y: i32| rects.iter().position(|r| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3).map(|i| &screens[i]);
    let scale = on(p.x + 60, p.y + 10).map_or(1.0, |m| m.scale_factor());
    if p.w >= 300.0 && p.h >= 300.0 && reachable(&p, scale, &rects) {
        // Place first: Windows then sizes it for that screen's scaling.
        let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
        let _ = w.set_size(LogicalSize::new(p.w, p.h));
        if p.max {
            let _ = w.maximize();
        }
        return;
    }
    let seek = app.get_window(&browser::with(app, |b| b.cur().to_string()));
    let Some(m) = seek.and_then(|s| s.current_monitor().ok().flatten()).or_else(|| w.primary_monitor().ok().flatten()) else { return };
    let (area, scale) = (m.work_area(), m.scale_factor());
    let (aw, ah) = (area.size.width as f64, area.size.height as f64);
    let (want_w, want_h) = if compact { (420.0, 640.0) } else { (1000.0, 760.0) };
    // The title bar and a margin fit too.
    let (cw, ch) = ((want_w * scale).min(aw - 40.0 * scale), (want_h * scale).min(ah - 72.0 * scale));
    let (x, y) = if compact {
        (aw - cw - 24.0 * scale, ah - ch - 52.0 * scale)
    } else {
        ((aw - cw) / 2.0, (ah - ch - 32.0 * scale) / 2.0)
    };
    let _ = w.set_position(PhysicalPosition::new(area.position.x + x as i32, area.position.y + y as i32));
    let _ = w.set_size(LogicalSize::new(cw / scale, ch / scale));
}

/// Writes down where the window is and which chat is open, if that changed.
fn remember<R: Runtime>(app: &AppHandle<R>) {
    let mut saved: Saved = crate::store::load(FILE);
    let before = saved.clone();
    let (compact, login) = {
        let s = STATE.lock().unwrap();
        (s.compact, s.login)
    };
    if let Some(w) = app.get_window(WINDOW) {
        let p = if compact { &mut saved.compact } else { &mut saved.window };
        let full = w.is_fullscreen().unwrap_or(false);
        if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true) && !full {
            p.max = w.is_maximized().unwrap_or(false);
            // Maximized keeps the size it goes back to.
            if !p.max {
                if let (Ok(at), Ok(size), Ok(scale)) = (w.outer_position(), w.inner_size(), w.scale_factor()) {
                    let size = size.to_logical::<f64>(scale);
                    (p.x, p.y, p.w, p.h) = (at.x, at.y, size.width.round(), size.height.round());
                }
            }
        }
    }
    let page = STATE.lock().unwrap().page.clone();
    if let Ok(url) = Url::parse(&page) {
        let host = crate::sites::host_of(&home());
        if url.scheme() == "https" && same_site(url.host_str().unwrap_or(""), &host) && !signing_in(&url) {
            saved.pages.insert(login_key(login), page);
        }
    }
    if saved != before {
        crate::store::save(FILE, &saved);
    }
}

/// Once the window has stopped moving for a moment.
fn remember_soon<R: Runtime>(app: &AppHandle<R>) {
    static WAITING: AtomicBool = AtomicBool::new(false);
    if WAITING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        WAITING.store(false, Ordering::SeqCst);
        // Not halfway through a change of size or place.
        let _one = OP.lock().unwrap();
        remember(&app);
    });
}

// ---------------------------------------------------------------- the title bar's menu

/// Items added to the menu Windows itself gives the window (right-click the
/// title bar, or Alt+Space): Seek's choices without any extra buttons.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    NewChat,
    OnTop,
    Window,
    Compact,
    Docked,
    Downloads,
    Settings,
}

const ITEMS: &[(Item, &str)] = &[
    (Item::NewChat, "New chat"),
    (Item::OnTop, "Always on top"),
    (Item::Window, "Normal window"),
    (Item::Compact, "Small window"),
    (Item::Docked, "Side panel in Seek"),
    (Item::Downloads, "Downloads"),
    (Item::Settings, "Settings\u{2026}"),
];

fn checked(item: Item) -> bool {
    let s = crate::settings::get();
    match item {
        Item::OnTop => s.ai_on_top,
        Item::Window => s.ai_open == "window",
        Item::Compact => s.ai_open == "compact",
        _ => false,
    }
}

fn menu_pick<R: Runtime>(app: &AppHandle<R>, item: Item) {
    let set = |patch: serde_json::Value| {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            crate::commands::apply_settings(&app, patch);
        });
    };
    match item {
        Item::NewChat => new_chat(app),
        Item::OnTop => set(serde_json::json!({ "aiOnTop": !crate::settings::get().ai_on_top })),
        Item::Window => set(serde_json::json!({ "aiOpen": "window" })),
        Item::Compact => set(serde_json::json!({ "aiOpen": "compact" })),
        Item::Docked => set(serde_json::json!({ "aiOpen": "docked" })),
        Item::Downloads => panel(app, "downloads", None),
        Item::Settings => panel(app, "settings", Some("claude")),
    }
}

#[cfg(windows)]
use win::{choose, in_front, title_menu};

#[cfg(windows)]
mod win {
    use super::*;
    use std::sync::OnceLock;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;

    static PICK: OnceLock<Box<dyn Fn(Item) + Send + Sync>> = OnceLock::new();
    /// Menu numbers: below Windows' own (0xF000), in steps of 16 because
    /// Windows uses the lowest four bits itself.
    const FIRST: usize = 0x1000;

    fn hwnd<R: Runtime>(w: &Window<R>) -> Option<HWND> {
        w.hwnd().ok().map(|h| HWND(h.0 as *mut _))
    }

    pub fn in_front<R: Runtime>(w: &Window<R>) -> bool {
        hwnd(w).map_or(false, |h| unsafe { GetForegroundWindow() } == h)
    }

    /// One question, a button for each choice, over the chat's window. None:
    /// closed without choosing. Waits for the answer: not on the main thread.
    pub fn choose<R: Runtime>(w: &Window<R>, title: &str, question: &str, choices: &[(&'static str, &str)]) -> Option<&'static str> {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Controls::*;
        let owner = hwnd(w)?;
        let (title, question) = (HSTRING::from(title), HSTRING::from(question));
        let texts: Vec<HSTRING> = choices.iter().map(|(_, t)| HSTRING::from(*t)).collect();
        let buttons: Vec<TASKDIALOG_BUTTON> =
            texts.iter().enumerate().map(|(i, t)| TASKDIALOG_BUTTON { nButtonID: 100 + i as i32, pszButtonText: PCWSTR(t.as_ptr()) }).collect();
        let config = TASKDIALOGCONFIG {
            cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
            hwndParent: owner,
            dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
            dwCommonButtons: TDCBF_CANCEL_BUTTON,
            pszWindowTitle: PCWSTR(title.as_ptr()),
            pszMainInstruction: PCWSTR(question.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            // Enter alone never allows anything.
            nDefaultButton: IDCANCEL.0,
            ..Default::default()
        };
        let mut picked = 0i32;
        unsafe { TaskDialogIndirect(&config, Some(&mut picked), None, None) }.ok()?;
        usize::try_from(picked - 100).ok().and_then(|i| choices.get(i)).map(|c| c.0)
    }

    pub fn title_menu<R: Runtime>(w: &Window<R>, pick: impl Fn(Item) + Send + Sync + 'static) {
        let _ = PICK.set(Box::new(pick));
        let w2 = w.clone();
        // A window's menu and messages belong to the thread that made it.
        let _ = w.app_handle().run_on_main_thread(move || unsafe {
            let Some(h) = hwnd(&w2) else { return };
            let menu = GetSystemMenu(h, false);
            if menu.is_invalid() {
                return;
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            for (i, (item, text)) in ITEMS.iter().enumerate() {
                if matches!(item, Item::Window | Item::Downloads) {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                }
                let _ = AppendMenuW(menu, MF_STRING, FIRST + i * 16, &HSTRING::from(*text));
            }
            let _ = SetWindowSubclass(h, Some(on_message), 1, 0);
        });
    }

    unsafe extern "system" fn on_message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
        if msg == WM_INITMENU {
            let menu = GetSystemMenu(h, false);
            for (i, (item, _)) in ITEMS.iter().enumerate() {
                let mark = if checked(*item) { MF_CHECKED } else { MF_UNCHECKED };
                CheckMenuItem(menu, (FIRST + i * 16) as u32, (MF_BYCOMMAND | mark).0);
            }
        }
        if msg == WM_SYSCOMMAND {
            let n = wp.0 & 0xFFF0;
            if let Some((item, _)) = n.checked_sub(FIRST).and_then(|n| ITEMS.get(n / 16)) {
                if let Some(pick) = PICK.get() {
                    pick(*item);
                }
                return LRESULT(0);
            }
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

#[cfg(not(windows))]
fn in_front<R: Runtime>(w: &Window<R>) -> bool {
    w.is_focused().unwrap_or(false)
}
#[cfg(not(windows))]
fn choose<R: Runtime>(_: &Window<R>, _: &str, _: &str, _: &[(&'static str, &str)]) -> Option<&'static str> {
    None
}
#[cfg(not(windows))]
fn title_menu<R: Runtime>(_: &Window<R>, _: impl Fn(Item) + Send + Sync + 'static) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn goes(from: &str, to: &str) -> bool {
        stays(from, &to.parse().unwrap(), HOME)
    }

    #[test]
    fn links_from_a_chat_go_to_seek() {
        let chat = "https://claude.ai/chat/123";
        assert!(goes(chat, "https://claude.ai/new"));
        assert!(goes(chat, "about:blank"));
        assert!(!goes(chat, "https://example.com/"));
        assert!(!goes(chat, "https://notclaude.ai/"));
        assert!(!goes(chat, "https://claude.ai.example.com/"));
        assert!(!goes(chat, "https://github.com/someone/oauth-thing"));
    }

    #[test]
    fn signing_in_stays() {
        assert!(goes("", "https://claude.ai/new"));
        assert!(goes("https://claude.ai/chat/1", "https://accounts.google.com/o/oauth2/auth"));
        // A company's own sign-in page, and the way back.
        assert!(goes("https://claude.ai/login", "https://sso.company.example/start"));
        assert!(goes("https://sso.company.example/start", "https://id.company.example/ok"));
        assert!(goes("https://id.company.example/ok", "https://claude.ai/new"));
    }

    #[test]
    fn last_chat_is_per_login_and_site() {
        let mut s = Saved::default();
        s.pages.insert("main".into(), "https://claude.ai/chat/9".into());
        assert_eq!(start_page(&s, None, HOME, true), "https://claude.ai/chat/9");
        assert_eq!(start_page(&s, None, HOME, false), HOME);
        assert_eq!(start_page(&s, Some([1; 16]), HOME, true), HOME);
        assert_eq!(start_page(&s, None, "https://chatgpt.com/", true), "https://chatgpt.com/");
    }

    #[test]
    fn a_window_on_a_missing_monitor_comes_back() {
        let one = [(0, 0, 1920, 1040)];
        let two = [(0, 0, 1920, 1040), (-1280, 0, 1280, 1024)];
        let p = Place { x: -1100, y: 50, w: 900.0, h: 700.0, max: false };
        assert!(reachable(&p, 1.0, &two));
        assert!(!reachable(&p, 1.0, &one));
        // Maximized windows start a few pixels above the screen.
        assert!(reachable(&Place { x: -8, y: -8, ..p.clone() }, 1.0, &one));
    }

    #[test]
    fn the_panel_leaves_room_for_the_page() {
        assert_eq!(panel_width(420.0, 1600.0), 420.0);
        assert_eq!(panel_width(420.0, 640.0), 320.0);
        assert_eq!(panel_width(9000.0, 3000.0), 720.0);
    }
}

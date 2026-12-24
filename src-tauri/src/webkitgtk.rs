// webview2.rs for Linux: the same jobs, done on WebKitGTK.
//
// Differences that matter:
// - Seek's password script runs in its own "world": it sees the page's
//   elements, but the page's scripts can't see it or what Seek sends it.
// - Ads are stopped by WebKit itself with a compiled list (shield.rs), not by
//   asking Seek about every request.
// - WebKit can't freeze a page; a tab in the back only slows down, and goes to
//   sleep (closed, coming back by reloading) as on Windows.
// - There are no Chrome extensions, and no reading of what is in an iframe.

use super::*;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;
use javascriptcore::ValueExt;
use webkit2gtk::{
    DownloadExt, FaviconDatabaseExt, PolicyDecisionExt, PrintOperationExt, ResponsePolicyDecisionExt,
    SettingsExt, URIRequestExt, URIResponseExt, UserContentManagerExt, WebContextExt, WebInspectorExt, WebViewExt,
};
use webkit2gtk::{gio, glib, ContextMenuExt, ContextMenuItemExt, HitTestResultExt};
use webkit2gtk::{UserContentInjectedFrames, UserScript, UserScriptInjectionTime, WebView};

/// Seek's own script world in each page.
const WORLD: &str = "seek";
/// Full screen's messages (own_full_screen), from among the page's scripts.
const FULL_BRIDGE: &str = "seekFull";
const NOBODY: Option<&gio::Cancellable> = None;

thread_local! {
    /// Each tab's before-draw script, to replace it when site styles change.
    static DOC: RefCell<HashMap<String, UserScript>> = Default::default();
    /// Downloads in progress.
    static OPS: RefCell<HashMap<u64, webkit2gtk::Download>> = Default::default();
    /// The pages, to know which tab a download came from.
    static PAGES: RefCell<Vec<(glib::WeakRef<WebView>, u64)>> = Default::default();
    /// Web contexts (one per set of logins) whose downloads Seek already follows.
    static CONTEXTS: RefCell<Vec<glib::WeakRef<webkit2gtk::WebContext>>> = Default::default();
    /// The compiled ad-block list.
    static FILTER: RefCell<Option<Filter>> = Default::default();
    /// Pages that just called window.open with a size: the tab, the size, when.
    static POPUPS: RefCell<HashMap<u64, ((f64, f64), std::time::Instant)>> = Default::default();
    /// When a tab last got a key press or a click (own_full_screen).
    static TOUCHED: RefCell<HashMap<u64, std::time::Instant>> = Default::default();
    /// A key press an AI agent made: never one of Seek's shortcuts.
    static AGENT_KEY: Cell<bool> = const { Cell::new(false) };
}

// ---------------------------------------------------------------- scripts and messages

/// Runs one of Seek's own scripts in a page, where the page can't see it.
pub fn run_script<R: Runtime>(wv: &Webview<R>, script: String) {
    let _ = wv.with_webview(move |pw| in_world(&pw.inner(), &bridged(&script)));
}

fn in_world(view: &WebView, script: &str) {
    view.evaluate_javascript(script, Some(WORLD), None, NOBODY, |_| {});
}

type Reply = Box<dyn FnOnce(Option<String>)>;

/// Listens to messages from Seek's scripts. `world` None: the page's own.
fn on_message(view: &WebView, world: Option<&str>, name: &str, f: impl Fn(serde_json::Value, Reply) + 'static) {
    use glib::translate::{from_glib_none, IntoGlib, ToGlibPtr};
    use webkit2gtk::ffi;
    type Handler = Box<dyn Fn(serde_json::Value, Reply)>;
    // The library has no safe wrapper for this signal: the page's message comes
    // with a "reply" that goes back to exactly the frame that asked.
    unsafe extern "C" fn received(
        _m: *mut ffi::WebKitUserContentManager,
        value: *mut javascriptcore_rs_sys::JSCValue,
        reply: *mut ffi::WebKitScriptMessageReply,
        f: glib::ffi::gpointer,
    ) -> glib::ffi::gboolean {
        let f = &*(f as *const Handler);
        let value: javascriptcore::Value = from_glib_none(value);
        let reply = ffi::webkit_script_message_reply_ref(reply);
        let context = value.context();
        let answer: Reply = Box::new(move |text| {
            // SAFETY: `reply` was kept with _ref above and is used and let go once.
            unsafe {
                if let Some(c) = &context {
                    let v = javascriptcore::Value::new_string(c, Some(text.as_deref().unwrap_or("")));
                    ffi::webkit_script_message_reply_return_value(reply, v.to_glib_none().0);
                }
                ffi::webkit_script_message_reply_unref(reply);
            }
        });
        f(serde_json::from_str(&value.to_str()).unwrap_or_default(), answer);
        true.into_glib()
    }
    unsafe extern "C" fn drop_handler(f: glib::ffi::gpointer, _: *mut glib::gobject_ffi::GClosure) {
        drop(Box::from_raw(f as *mut Handler));
    }
    let Some(manager) = view.user_content_manager() else { return };
    let signal = std::ffi::CString::new(format!("script-message-with-reply-received::{name}")).unwrap_or_default();
    let cname = std::ffi::CString::new(name).unwrap_or_default();
    let cworld = world.and_then(|w| std::ffi::CString::new(w).ok());
    let f: Box<Handler> = Box::new(Box::new(f));
    // SAFETY: the handler has the signal's own signature, and its data is freed
    // by drop_handler when the manager goes.
    unsafe {
        let m: *mut ffi::WebKitUserContentManager = manager.to_glib_none().0;
        glib::gobject_ffi::g_signal_connect_data(
            m as *mut _,
            signal.as_ptr(),
            Some(std::mem::transmute::<*const (), unsafe extern "C" fn()>(received as *const ())),
            Box::into_raw(f) as *mut _,
            Some(drop_handler),
            0,
        );
        ffi::webkit_user_content_manager_register_script_message_handler_with_reply(
            m,
            cname.as_ptr(),
            cworld.as_ref().map_or(std::ptr::null(), |w| w.as_ptr()),
        );
    }
}

/// Seek's scripts for passwords, cards, "hide anything" and find, in a page.
/// A popup counts as its tab for passwords and links only: its card fields
/// aren't the tab's.
fn seek_scripts<R: Runtime>(view: &WebView, app: AppHandle<R>, id: u64, popup: bool) {
    let frames = (!popup).then(|| Frames::new(id));
    on_message(view, Some(WORLD), BRIDGE, move |outer, reply| {
        let Some(m) = Message::read(&outer) else { return reply(None) };
        if let (Some(f), true) = (&frames, m.v["seek"] == "frame") {
            return f.heard(&m, reply);
        }
        if !matches!(m.v["seek"].as_str(), Some("pw" | "pwuser" | "pwsave")) {
            if m.v["seek"] == "newtab" {
                link_tab(&app, id, &m);
            } else if m.top && !popup {
                page_message(&app, id, &m.v, &m.page);
            }
            return reply(None);
        }
        // Reading the passwords may wait for you to unlock the keyring, so not here.
        let app = app.clone();
        glib::spawn_future_local(async move {
            let answer = gio::spawn_blocking(move || password_message(&app, id, &m.v, &m.page, &m.site).flatten()).await;
            reply(answer.unwrap_or(None));
        });
    });
    if let Some(m) = view.user_content_manager() {
        m.add_script(&UserScript::for_world(
            &(bridged(FILL_JS) + &bridged(LINKS_JS) + &bridged(FRAME_JS)),
            UserContentInjectedFrames::AllFrames,
            UserScriptInjectionTime::Start,
            WORLD,
            &[],
            &[],
        ));
    }
}

/// WebKitGTK doesn't say that a new window was asked for with a size (a real
/// popup, not a tab), so the page's window.open says it just before.
const POPUP_JS: &str = r#"(() => {
  if (window.__seekPopup || !window.chrome || !chrome.webview) return;
  Object.defineProperty(window, "__seekPopup", { value: true });
  const say = chrome.webview.postMessage.bind(chrome.webview);
  window.open = new Proxy(window.open, { apply(open, self, args) {
    const f = String(args[2] || ""), n = (k) => +(f.match(new RegExp("(?:^|[,\\s])(?:inner)?" + k + "\\s*=\\s*(\\d+)", "i")) || [])[1] || 0;
    const w = n("width"), h = n("height");
    if (w || h || /(?:^|[,\s])popup(?!\s*=\s*(?:0|no|false))/i.test(f)) say(JSON.stringify({ seek: "popup", w, h }));
    return Reflect.apply(open, self, args);
  } });
})();"#;

/// The size the page asked for, if the window now being opened is a popup.
/// A side the page left out is 0.
pub fn popup_size(id: u64) -> Option<(f64, f64)> {
    let (size, at) = POPUPS.with(|p| p.borrow_mut().remove(&id))?;
    (at.elapsed() < Duration::from_secs(2)).then_some(size)
}

/// "Now playing" has to change the page's own mediaSession, so it runs beside the page's scripts.
fn media_scripts<R: Runtime>(view: &WebView, app: AppHandle<R>, id: u64) {
    let weak = view.downgrade();
    on_message(view, None, PAGE_BRIDGE, move |outer, reply| {
        // A page could send these itself: nothing but what it plays is believed.
        if let Some(m) = Message::read(&outer).filter(|m| m.v["seek"] == "media" || m.v["seek"] == "video") {
            // Here the page could also lie about its address: the view's own then.
            let page = weak.upgrade().and_then(|v| v.uri()).map(|u| u.to_string()).unwrap_or_default();
            page_message(&app, id, &m.v, &page);
        } else if let Some(m) = Message::read(&outer).filter(|m| m.v["seek"] == "popup") {
            let side = |k: &str| m.v[k].as_f64().unwrap_or(0.0).clamp(0.0, 2000.0);
            POPUPS.with(|p| p.borrow_mut().insert(id, ((side("w"), side("h")), std::time::Instant::now())));
        }
        reply(None);
    });
    if let Some(m) = view.user_content_manager() {
        m.add_script(&UserScript::new(&bridged(POPUP_JS), UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start, &[], &[]));
        m.add_script(&UserScript::new(&bridged(MEDIA_JS), UserContentInjectedFrames::TopFrame, UserScriptInjectionTime::Start, &[], &[]));
    }
}

const FULL_JS: &str = include_str!("../scripts/fullscreen.js");

/// WebKit's own full screen ends the whole of Seek where WebKit was built with
/// GCC 11 or 12 (Ubuntu 22.04, Debian 12; any program that uses it): those lose
/// count of who uses an object in WebFullScreenManagerProxy::enterFullScreen
/// (a lambda in a co_await is taken apart twice), and WebKit then stops itself.
/// GCC 13 came to systems together with glibc 2.38.
fn full_screen_breaks() -> bool {
    // SAFETY: a fixed text of the C library's.
    let v = unsafe { std::ffi::CStr::from_ptr(libc::gnu_get_libc_version()) }.to_string_lossy().to_string();
    older_libc(&v) || std::env::var_os("SEEK_DATA_DIR").is_some() && std::env::var_os("SEEK_OWN_FULLSCREEN").is_some()
}

fn older_libc(version: &str) -> bool {
    let mut n = version.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    (n.next().unwrap_or(0), n.next().unwrap_or(0)) < (2, 38)
}

/// There, WebKit's is off and Seek does it (fullscreen.js); `change` makes the
/// window follow. Only just after a key press or a click: a page can say it too.
fn own_full_screen(view: &WebView, id: u64, change: impl Fn(&WebView, bool) + 'static) {
    if !full_screen_breaks() {
        return;
    }
    if let Some(s) = WebViewExt::settings(view) {
        s.set_enable_fullscreen(false);
    }
    let touched = move || TOUCHED.with(|t| t.borrow_mut().insert(id, std::time::Instant::now()));
    view.connect_key_press_event(move |_, _| { touched(); glib::Propagation::Proceed });
    view.connect_button_press_event(move |_, _| { touched(); glib::Propagation::Proceed });
    view.connect_button_release_event(move |_, _| { touched(); glib::Propagation::Proceed });
    view.connect_touch_event(move |_, _| { touched(); glib::Propagation::Proceed });
    let full = Rc::new(Cell::new(false));
    let set = Rc::new(move |v: &WebView, on: bool| if full.replace(on) != on { change(v, on) });
    // The page that was full screen is gone.
    let gone = set.clone();
    view.connect_load_changed(move |v, e| if e == webkit2gtk::LoadEvent::Committed { gone(v, false) });
    let gone = set.clone();
    view.connect_web_process_terminated(move |v, _| gone(v, false));
    let weak = view.downgrade();
    on_message(view, None, FULL_BRIDGE, move |outer, reply| {
        reply(None);
        let (Some(v), Some(m)) = (weak.upgrade(), Message::read(&outer).filter(|m| m.top && m.v["seek"] == "full")) else { return };
        let on = m.v["on"] == true;
        if !on || TOUCHED.with(|t| t.borrow().get(&id).is_some_and(|t| t.elapsed() < Duration::from_secs(6))) {
            set(&v, on);
        }
    });
    if let Some(m) = view.user_content_manager() {
        // Its own name for messages: a page that isn't the tab's (a popup) has it too.
        let js = bridged(FULL_JS).replace("(to.seek || to.seekPage)", "to.seekFull").replace("__seekBridge", "__seekFullBridge").replace("\"__seekGet\"", "\"__seekFullGet\"");
        m.add_script(&UserScript::new(&js, UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start, &[], &[]));
    }
}

/// Hands a message to Seek's own scripts in a page (fill.js, media.js).
pub fn post_json<R: Runtime>(wv: &Webview<R>, json: String) {
    let _ = wv.with_webview(move |pw| {
        let js = format!("window.__seekGet&&__seekGet({json})");
        // Passwords and cards only ever go to Seek's own world.
        let world = if json.contains("\"seekMedia\"") { None } else { Some(WORLD) };
        pw.inner().evaluate_javascript(&js, world, None, NOBODY, |_| {});
    });
}

/// A password or a card you picked: only if the page there now is `host`'s.
pub fn post_secret<R: Runtime>(wv: &Webview<R>, json: String, host: String) {
    let _ = wv.with_webview(move |pw| {
        pw.inner().evaluate_javascript(&secret_script(&json, &host), Some(WORLD), None, NOBODY, |_| {});
    });
}

pub fn set_doc_script<R: Runtime>(wv: &Webview<R>, label: String, script: String) {
    let _ = wv.with_webview(move |pw| {
        let Some(m) = pw.inner().user_content_manager() else { return };
        let new = UserScript::new(&script, UserContentInjectedFrames::AllFrames, UserScriptInjectionTime::Start, &[], &[]);
        m.add_script(&new);
        if let Some(old) = DOC.with(|d| d.borrow_mut().insert(label, new)) {
            m.remove_script(&old);
        }
    });
}

pub fn picture_in_picture<R: Runtime>(wv: &Webview<R>) {
    let _ = wv.eval(PIP_JS);
}

// ---------------------------------------------------------------- keys

fn keymap() -> Option<gdk::Keymap> {
    gdk::Display::default().and_then(|d| gdk::Keymap::for_display(&d))
}

/// The key code Seek's shortcuts use (Windows' own, see keys.rs) for a key press.
/// It is read without Shift, so Ctrl+Shift+1 is "1" and not "!".
fn key_code(e: &gdk::EventKey) -> Option<u32> {
    let plain = keymap()
        .and_then(|k| k.translate_keyboard_state(e.hardware_keycode() as u32, gdk::ModifierType::empty(), e.group() as i32))
        .map(|(key, ..)| gdk::keys::Key::from(key))
        .unwrap_or(e.keyval());
    // On a keyboard without Latin letters, the letter that key has on a US one.
    vk_of(plain).or_else(|| match e.hardware_keycode().checked_sub(24)? as usize {
        n @ 0..=9 => Some(b"QWERTYUIOP"[n] as u32),
        n @ 14..=22 => Some(b"ASDFGHJKL"[n - 14] as u32),
        n @ 28..=34 => Some(b"ZXCVBNM"[n - 28] as u32),
        _ => None,
    })
}

fn vk_of(key: gdk::keys::Key) -> Option<u32> {
    use gdk::keys::constants as k;
    // The numpad's digits are keys of their own.
    if (*k::KP_0..=*k::KP_9).contains(&*key) {
        return Some(0x60 + *key - *k::KP_0);
    }
    if let Some(c) = key.to_unicode() {
        return Some(match c {
            'a'..='z' => c as u32 - 32,
            'A'..='Z' | '0'..='9' => c as u32,
            ';' => 0xBA,
            '=' | '+' if key != k::KP_Add => 0xBB,
            ',' => 0xBC,
            '-' if key != k::KP_Subtract => 0xBD,
            '.' => 0xBE,
            '/' if key != k::KP_Divide => 0xBF,
            '`' => 0xC0,
            '[' => 0xDB,
            '\\' => 0xDC,
            ']' => 0xDD,
            '\'' => 0xDE,
            '*' => 0x6A,
            '+' => 0x6B,
            '-' => 0x6D,
            '/' => 0x6F,
            ' ' => 0x20,
            '\t' => 0x09,
            '\r' => 0x0D,
            '\u{8}' => 0x08,
            '\u{7f}' => 0x2E,
            _ => return None,
        });
    }
    let n = *key;
    let f1 = *k::F1;
    Some(match key {
        _ if (f1..f1 + 24).contains(&n) => 0x70 + n - f1,
        k::ISO_Left_Tab => 0x09,
        k::Insert => 0x2D,
        k::Home => 0x24,
        k::End => 0x23,
        k::Page_Up => 0x21,
        k::Page_Down => 0x22,
        k::Left => 0x25,
        k::Up => 0x26,
        k::Right => 0x27,
        k::Down => 0x28,
        _ => return None,
    })
}

/// A key press that could be a shortcut, as keys.rs has them.
fn chord(e: &gdk::EventKey) -> Option<(u32, u32)> {
    let held = |m: gdk::ModifierType| e.state().contains(m) as u32;
    let mods = held(gdk::ModifierType::CONTROL_MASK) * crate::keys::CTRL
        | held(gdk::ModifierType::SHIFT_MASK) * crate::keys::SHIFT
        | held(gdk::ModifierType::MOD1_MASK) * crate::keys::ALT;
    key_code(e).filter(|vk| crate::keys::could_be(*vk, mods)).map(|vk| (vk, mods))
}

/// Seek's shortcuts, and the ones Windows' engine has built in (find, reload,
/// zoom, back and forward, print, developer tools). true: the page doesn't get it.
fn key_pressed<R: Runtime>(view: &WebView, app: &AppHandle<R>, id: u64, e: &gdk::EventKey) -> bool {
    if AGENT_KEY.with(Cell::get) {
        return false;
    }
    let Some((vk, mods)) = chord(e) else { return false };
    if let Some(key) = crate::keys::lookup(vk, mods) {
        if id == crate::assistant::ID {
            return crate::assistant::key(app, key);
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            browser::focus_tab_window(&app, id);
            browser::shortcut(&app, key)
        });
        return true;
    }
    match engine_key(vk, mods) {
        Some(EngineKey::Reload) => view.reload(),
        Some(EngineKey::ReloadAll) => view.reload_bypass_cache(),
        Some(EngineKey::Back) => view.go_back(),
        Some(EngineKey::Forward) => view.go_forward(),
        Some(EngineKey::Print) => {
            let win = view.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok());
            webkit2gtk::PrintOperation::new(view).run_dialog(win.as_ref());
        }
        Some(EngineKey::Tools) => {
            if let Some(i) = view.inspector() {
                i.show();
            }
        }
        Some(EngineKey::Find) => in_world(view, &bridged(&find_script(""))),
        Some(EngineKey::FindNext) => in_world(view, &bridged(&find_script("next"))),
        Some(EngineKey::FindBack) => in_world(view, &bridged(&find_script("back"))),
        Some(EngineKey::Zoom(by)) => set_zoom(view, app, id, by),
        None => return false,
    }
    true
}

fn set_zoom<R: Runtime>(view: &WebView, app: &AppHandle<R>, id: u64, by: i32) {
    let z = next_zoom(view.zoom_level(), by);
    view.set_zoom_level(z);
    let page = view.uri().map(|u| u.to_string()).unwrap_or_default();
    let app = app.clone();
    tauri::async_runtime::spawn(async move { zoom_changed(&app, id, &page, z) });
}

/// Types one key for an AI agent, as a real key press ("Input.dispatchKeyEvent").
fn type_key(view: &WebView, p: &serde_json::Value) -> Result<(), String> {
    use gdk::keys::constants as k;
    use glib::translate::{ToGlibPtr, IntoGlib};
    let name = p["key"].as_str().unwrap_or("");
    let one = { let mut c = name.chars(); c.next().filter(|_| c.next().is_none()) };
    let key = match (one, name) {
        (Some(c), _) => gdk::keys::Key::from_unicode(c),
        (_, "Enter") => k::Return,
        (_, "Backspace") => k::BackSpace,
        (_, "ArrowLeft") => k::Left,
        (_, "ArrowRight") => k::Right,
        (_, "ArrowUp") => k::Up,
        (_, "ArrowDown") => k::Down,
        (_, "PageUp") => k::Page_Up,
        (_, "PageDown") => k::Page_Down,
        (_, other) => gdk::keys::Key::from_name(other),
    };
    let window = view.window().ok_or("This tab isn't ready for keys.")?;
    let bits = p["modifiers"].as_u64().unwrap_or(0);
    let mut state = gdk::ModifierType::empty();
    for (bit, m) in [(1, gdk::ModifierType::MOD1_MASK), (2, gdk::ModifierType::CONTROL_MASK), (4, gdk::ModifierType::SUPER_MASK), (8, gdk::ModifierType::SHIFT_MASK)] {
        if bits & bit != 0 {
            state |= m;
        }
    }
    let down = p["type"] != "keyUp";
    let mut e = gdk::Event::new(if down { gdk::EventType::KeyPress } else { gdk::EventType::KeyRelease });
    let hardware = keymap().and_then(|m| m.entries_for_keyval(*key).into_iter().next()).map_or(0, |k| k.keycode());
    // SAFETY: `e` is a key event (made as one just above), so these are its fields;
    // GDK frees the event, and the window reference with it.
    unsafe {
        let raw = ToGlibPtr::<*const gdk::ffi::GdkEvent>::to_glib_none(&e).0 as *mut gdk::ffi::GdkEvent;
        (*raw).key.window = ToGlibPtr::<*mut gdk::ffi::GdkWindow>::to_glib_full(&window);
        (*raw).key.send_event = 1;
        (*raw).key.time = gdk::ffi::GDK_CURRENT_TIME as u32;
        (*raw).key.state = state.into_glib();
        (*raw).key.keyval = *key;
        (*raw).key.hardware_keycode = hardware as u16;
    }
    if let Some(seat) = view.display().default_seat() {
        e.set_device(seat.keyboard().as_ref());
    }
    AGENT_KEY.with(|a| a.set(true));
    view.event(&e);
    AGENT_KEY.with(|a| a.set(false));
    Ok(())
}

// ---------------------------------------------------------------- ad blocker

/// WebKit's own compiled list. (Its Rust library leaves this type out.)
struct Filter(*mut webkit2gtk::ffi::WebKitUserContentFilter);

impl Drop for Filter {
    fn drop(&mut self) {
        // SAFETY: owned; it came from WebKit with a reference for us.
        unsafe { webkit2gtk::ffi::webkit_user_content_filter_unref(self.0) }
    }
}

/// The ad blocker on or off for the site a tab is going to.
fn guard(view: &WebView, url: &str) {
    use glib::translate::ToGlibPtr;
    let Some(m) = view.user_content_manager() else { return };
    m.remove_all_filters();
    if !crate::shield::on_for(url) {
        return;
    }
    FILTER.with(|f| {
        if let Some(f) = f.borrow().as_ref() {
            // SAFETY: both are alive here; the manager keeps its own reference.
            unsafe { webkit2gtk::ffi::webkit_user_content_manager_add_filter(m.to_glib_none().0, f.0) }
        }
    });
}

/// Puts the ad-block list on every open tab (shield.rs calls it when the list
/// is there). `json`: a new list to compile first; None: the one from before.
/// `done` hears whether there is a list now.
pub fn load_filter<R: Runtime>(app: &AppHandle<R>, json: Option<Vec<u8>>, done: impl FnOnce(bool) + Send + 'static) {
    use glib::translate::ToGlibPtr;
    use webkit2gtk::ffi;
    struct Job<R: Runtime> {
        app: AppHandle<R>,
        new: bool,
        done: Box<dyn FnOnce(bool)>,
    }
    unsafe extern "C" fn finished<R: Runtime>(store: *mut glib::gobject_ffi::GObject, res: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
        let job = Box::from_raw(data as *mut Job<R>);
        let store = store as *mut ffi::WebKitUserContentFilterStore;
        let mut err = std::ptr::null_mut();
        let f = if job.new {
            ffi::webkit_user_content_filter_store_save_finish(store, res, &mut err)
        } else {
            ffi::webkit_user_content_filter_store_load_finish(store, res, &mut err)
        };
        if !err.is_null() {
            let e: glib::Error = glib::translate::from_glib_full(err);
            if job.new {
                eprintln!("shield: WebKit couldn't use the list: {e}");
            }
        }
        if f.is_null() {
            return (job.done)(false);
        }
        FILTER.with(|c| *c.borrow_mut() = Some(Filter(f)));
        refresh_guards(&job.app);
        (job.done)(true);
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let dir = crate::store::path("shield-webkit");
        let Ok(dir) = std::ffi::CString::new(dir.to_string_lossy().as_bytes()) else { return };
        let job = Box::into_raw(Box::new(Job { app: handle, new: json.is_some(), done: Box::new(done) }));
        // SAFETY: the store is kept alive by its own running call; `finished` takes `job` back once.
        unsafe {
            let store = ffi::webkit_user_content_filter_store_new(dir.as_ptr());
            match json {
                Some(j) => {
                    let bytes = glib::Bytes::from_owned(j);
                    let raw: *mut glib::ffi::GBytes = bytes.to_glib_none().0;
                    ffi::webkit_user_content_filter_store_save(store, c"seek".as_ptr(), raw, std::ptr::null_mut(), Some(finished::<R>), job as *mut _);
                }
                None => ffi::webkit_user_content_filter_store_load(store, c"seek".as_ptr(), std::ptr::null_mut(), Some(finished::<R>), job as *mut _),
            }
            glib::gobject_ffi::g_object_unref(store as *mut _);
        }
    });
}

/// The blocker was switched on or off (for a site or everywhere): open tabs follow.
pub fn refresh_guards<R: Runtime>(app: &AppHandle<R>) {
    for (label, wv) in app.webviews() {
        if id_of(&label).is_some() {
            let _ = wv.with_webview(|pw| {
                let view = pw.inner();
                let url = view.uri().map(|u| u.to_string()).unwrap_or_default();
                guard(&view, &url);
            });
        }
    }
}

// ---------------------------------------------------------------- downloads

fn downloads_dir() -> std::path::PathBuf {
    glib::user_special_dir(glib::UserDirectory::Downloads)
        .or_else(|| crate::os::home().map(|h| h.join("Downloads")))
        .unwrap_or_else(std::env::temp_dir)
}

/// "Save as". None if you cancel.
fn save_dialog(parent: Option<gtk::Window>, dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let d = gtk::FileChooserNative::new(Some("Save as"), parent.as_ref(), gtk::FileChooserAction::Save, Some("Save"), Some("Cancel"));
    d.set_do_overwrite_confirmation(true);
    d.set_current_folder(dir);
    d.set_current_name(name);
    let ok = d.run() == gtk::ResponseType::Accept;
    let file = d.filename();
    d.destroy();
    file.filter(|_| ok)
}

/// Tauri always answers "where to?" itself, before Seek is asked: the folder
/// Seek was started from. Takes that answer off this download.
fn take_over(d: &webkit2gtk::Download) {
    unhook(d.upcast_ref(), c"decide-destination");
}

/// Takes away what Tauri does on one of an object's signals.
fn unhook(d: &glib::Object, signal: &std::ffi::CStr) {
    use glib::gobject_ffi as g;
    unsafe {
        let signal = g::g_signal_lookup(signal.as_ptr(), glib::translate::IntoGlib::into_glib(d.type_()));
        // One at a time: GLib before 2.78 (Ubuntu 22.04) takes nothing off when asked for all of a signal's.
        loop {
            let id = g::g_signal_handler_find(d.as_ptr(), g::G_SIGNAL_MATCH_ID, signal, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
            if id == 0 {
                break;
            }
            g::g_signal_handler_disconnect(d.as_ptr(), id);
        }
    }
}

/// The tab this download came from, if no page has come up in it.
fn empty_tab(d: &webkit2gtk::Download) -> Option<u64> {
    let view = d.web_view().filter(|v| v.back_forward_list().and_then(|l| webkit2gtk::BackForwardListExt::current_item(&l)).is_none())?;
    PAGES.with(|p| p.borrow().iter().find(|(v, _)| v.upgrade().as_ref() == Some(&view)).map(|(_, id)| *id))
}

/// Every download of a set of logins goes into Seek's own list.
fn follow_downloads<R: Runtime>(view: &WebView, app: &AppHandle<R>) {
    // Private tabs have logins (a context) of their own that nothing else shares.
    let private = view.is_ephemeral();
    let Some(ctx) = view.context() else { return };
    let known = CONTEXTS.with(|c| {
        let mut c = c.borrow_mut();
        c.retain(|w| w.upgrade().is_some());
        let known = c.iter().any(|w| w.upgrade().as_ref() == Some(&ctx));
        if !known {
            c.push(ctx.downgrade());
        }
        known
    });
    if known {
        return;
    }
    let app = app.clone();
    ctx.connect_download_started(move |_, d| {
        take_over(d);
        let did = Rc::new(Cell::new(0u64));
        let (a, id) = (app.clone(), did.clone());
        d.connect_decide_destination(move |d, suggested| {
            let dir = downloads_dir();
            let _ = std::fs::create_dir_all(&dir);
            let name = crate::downloads::safe_name(suggested);
            let path = if crate::settings::get().ask_where_to_save {
                let win = d.web_view().and_then(|v| v.toplevel()).and_then(|t| t.downcast::<gtk::Window>().ok());
                match save_dialog(win, &dir, &name) {
                    Some(p) => {
                        d.set_allow_overwrite(true); // the dialog asked
                        p
                    }
                    None => {
                        d.cancel();
                        if let Some(tab) = empty_tab(d) {
                            browser::only_a_download(&a, tab, true);
                        }
                        return true;
                    }
                }
            } else {
                crate::downloads::free_name(&dir, &name)
            };
            d.set_destination(&path.to_string_lossy()); // a path, not a file:// address
            let url = d.request().and_then(|r| r.uri()).map(|u| u.to_string()).unwrap_or_default();
            let total = d.response().map_or(0, |r| r.content_length());
            id.set(crate::downloads::add(url, path.to_string_lossy().into_owned(), total, private));
            OPS.with(|m| m.borrow_mut().insert(id.get(), d.clone()));
            if let Some(tab) = empty_tab(d) {
                browser::only_a_download(&a, tab, false);
            }
            crate::downloads::changed(&a);
            true
        });
        let (a, id) = (app.clone(), did.clone());
        let last = Cell::new(std::time::Instant::now());
        d.connect_received_data(move |d, _| {
            if id.get() == 0 {
                return;
            }
            crate::downloads::update(id.get(), |x| x.received = d.received_data_length());
            if last.get().elapsed() > Duration::from_millis(400) {
                last.set(std::time::Instant::now());
                crate::downloads::changed(&a);
            }
        });
        // "failed" comes first when it fails or is stopped, then always "finished".
        let end = Rc::new(Cell::new("done"));
        let e = end.clone();
        d.connect_failed(move |_, err| {
            e.set(if err.matches(webkit2gtk::DownloadError::CancelledByUser) { "cancelled" } else { "failed" });
        });
        let a = app.clone();
        d.connect_finished(move |d| {
            let id = did.get();
            if id == 0 {
                return;
            }
            OPS.with(|m| m.borrow_mut().remove(&id));
            crate::downloads::update(id, |x| {
                x.received = d.received_data_length();
                if end.get() == "done" {
                    x.total = x.received;
                }
                x.state = end.get().into();
            });
            if let Some(tab) = empty_tab(d) {
                browser::only_a_download(&a, tab, true);
            }
            crate::downloads::changed(&a);
        });
    });
}

/// Stops a download (call on the main thread).
pub fn cancel_download(id: u64) {
    let op = OPS.with(|m| m.borrow().get(&id).cloned());
    if let Some(d) = op {
        d.cancel();
    }
}

/// Only Windows asks "Keep this file?": here a downloaded file can't run by itself.
pub fn confirm_download<R: Runtime>(_: &AppHandle<R>, _: u64, _: bool) {}

// ---------------------------------------------------------------- permissions

/// A page's requests for the camera and so on. WebKitGTK doesn't say who asks,
/// and the view's address can be the next site's already: the page is asked,
/// and a request it left behind by moving on gets a no.
fn follow_permissions<R: Runtime>(view: &WebView, app: AppHandle<R>, tab: u64) {
    let pages = Rc::new(Cell::new(0u32));
    let p = pages.clone();
    view.connect_load_changed(move |_, e| {
        if e == webkit2gtk::LoadEvent::Committed {
            p.set(p.get() + 1);
        }
    });
    view.connect_permission_request(move |v, r| asked(&app, v, tab, r, &pages));
}

fn asked<R: Runtime>(app: &AppHandle<R>, view: &WebView, tab: u64, request: &webkit2gtk::PermissionRequest, pages: &Rc<Cell<u32>>) -> bool {
    use webkit2gtk::*;
    let left = if let Some(m) = request.downcast_ref::<UserMediaPermissionRequest>() {
        let mut l = vec![];
        if m.is_for_audio_device() {
            l.push("microphone");
        }
        if m.is_for_video_device() {
            l.push("camera");
        }
        // Neither: sharing the screen, where the desktop itself asks which window.
        l
    } else if request.is::<GeolocationPermissionRequest>() {
        vec!["location"]
    } else if request.is::<NotificationPermissionRequest>() {
        vec!["notifications"]
    } else if request.is::<PointerLockPermissionRequest>() || request.is::<MediaKeySystemPermissionRequest>() {
        vec![] // games and films: harmless, and Windows doesn't ask either
    } else {
        // Reading device names, another site's cookies...: WebKit's own answer (no).
        return false;
    };
    let (r, app, pages, page) = (request.clone(), app.clone(), pages.clone(), pages.get());
    view.evaluate_javascript("location.href", Some(WORLD), None, NOBODY, move |url| {
        let url = url.map(|u| u.to_str().to_string()).unwrap_or_default();
        if url.is_empty() || pages.get() != page {
            return r.deny();
        }
        settle(&app, Asking { answer: Box::new(move |yes| if yes { r.allow() } else { r.deny() }), left, url, tab });
    });
    true
}

/// Only WebView2 keeps a list of its own.
pub fn mirror_permissions<R: Runtime>(_: &AppHandle<R>, _: &str) {}

// ---------------------------------------------------------------- pictures

fn jpeg(surface: cairo::Surface, quality: u32) -> Option<Vec<u8>> {
    let image = cairo::ImageSurface::try_from(surface).ok()?;
    let (w, h) = (image.width(), image.height());
    if w < 2 || h < 2 {
        return None;
    }
    // Without the see-through part, which JPEG doesn't have: newer systems
    // (Fedora 43) refuse a picture with it.
    let plain = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h).ok()?;
    {
        let c = cairo::Context::new(&plain).ok()?;
        c.set_source_rgb(1.0, 1.0, 1.0);
        c.paint().ok()?;
        c.set_source_surface(&image, 0.0, 0.0).ok()?;
        c.paint().ok()?;
    }
    let pix = gdk::pixbuf_get_from_surface(&plain, 0, 0, w, h)?;
    pix.save_to_bufferv("jpeg", &[("quality", &quality.to_string())]).ok()
}

fn picture(view: &WebView, quality: u32, done: impl FnOnce(Option<String>) + 'static) {
    view.snapshot(webkit2gtk::SnapshotRegion::Visible, webkit2gtk::SnapshotOptions::NONE, NOBODY, move |r| {
        done(r.ok().and_then(|s| jpeg(s, quality)).map(|b| glib::base64_encode(&b).to_string()));
    });
}

pub fn capture<R: Runtime>(wv: &Webview<R>, done: impl FnOnce(Option<String>) + Send + 'static) {
    let _ = wv.with_webview(move |pw| picture(&pw.inner(), 82, done));
}

pub fn thumbnail<R: Runtime>(wv: &Webview<R>, id: u64, w: f64, h: f64) {
    if w < 50.0 || h < 50.0 {
        return;
    }
    let _ = wv.with_webview(move |pw| {
        picture(&pw.inner(), 45, move |data| {
            if let Some(d) = data {
                crate::preview::keep(id, d);
            }
        })
    });
}

// ---------------------------------------------------------------- the DevTools calls Seek uses

/// Seek's AI tools speak Chromium's DevTools language; the few words of it
/// they use are answered here with what WebKit has. Never call on the main thread.
pub fn cdp<R: Runtime>(wv: &Webview<R>, method: &str, params: String, timeout: Duration) -> Result<String, String> {
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let method = method.to_string();
    let p: serde_json::Value = serde_json::from_str(&params).map_err(|e| e.to_string())?;
    wv.with_webview(move |pw| {
        let view = pw.inner();
        let ok = || Ok("{}".to_string());
        let now = match method.as_str() {
            "Runtime.evaluate" => {
                let body = evaluate_body(p["expression"].as_str().unwrap_or(""));
                view.call_async_javascript_function(&body, None, None, None, NOBODY, move |r| {
                    let _ = tx.send(Ok(match r {
                        Ok(v) => evaluated(v.to_json(0).as_deref()),
                        Err(e) => failed_script(e.message()),
                    }));
                });
                return;
            }
            "Page.captureScreenshot" => {
                let q = p["quality"].as_u64().unwrap_or(80) as u32;
                picture(&view, q, move |d| {
                    let _ = tx.send(d.map(|d| serde_json::json!({ "data": d }).to_string()).ok_or("The page couldn't be photographed.".into()));
                });
                return;
            }
            "Input.dispatchKeyEvent" => type_key(&view, &p).and_then(|_| ok()),
            "Page.reload" => {
                view.reload();
                ok()
            }
            "Emulation.setUserAgentOverride" => {
                if let Some(s) = WebViewExt::settings(&view) {
                    s.set_user_agent(p["userAgent"].as_str());
                }
                ok()
            }
            // The rest of phone preview is Chromium's; the size and the user agent do most of it.
            m if m.starts_with("Emulation.") => ok(),
            _ => Err("Seek can't do that on Linux yet.".into()),
        };
        let _ = tx.send(now);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(timeout).map_err(|_| "The page didn't answer in time.".to_string())?
}

// ---------------------------------------------------------------- the rest

pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
    let _ = wv.with_webview(move |pw| match nav {
        Nav::Back => pw.inner().go_back(),
        Nav::Forward => pw.inner().go_forward(),
        Nav::Reload => pw.inner().reload(),
    });
}

pub fn playing_audio<R: Runtime>(wv: &Webview<R>) -> bool {
    let (tx, rx) = mpsc::channel();
    let _ = wv.with_webview(move |pw| {
        let _ = tx.send(pw.inner().is_playing_audio());
    });
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

pub fn set_muted<R: Runtime>(wv: &Webview<R>, muted: bool) {
    let _ = wv.with_webview(move |pw| pw.inner().set_is_muted(muted));
}

pub fn apply_zoom<R: Runtime>(wv: &Webview<R>, url: &str) {
    let z = zoom_for(url);
    note_zoom(wv, z);
    let _ = wv.with_webview(move |pw| {
        if (pw.inner().zoom_level() - z).abs() > 0.001 {
            pw.inner().set_zoom_level(z);
        }
    });
}

pub fn apply_settings<R: Runtime>(wv: &Webview<R>) {
    let url = wv.url().map(|u| u.to_string()).unwrap_or_default();
    apply_zoom(wv, &url);
    // Pages follow the desktop's light or dark; a Seek that is set to one of them wins.
    let theme = crate::settings::get().effective_theme().to_string();
    let _ = wv.with_webview(move |_| {
        if let (Some(s), "dark" | "light") = (gtk::Settings::default(), theme.as_str()) {
            s.set_gtk_application_prefer_dark_theme(theme == "dark");
        }
    });
}

/// A popup window closes when its page calls window.close().
pub fn close_with_page<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    let win = w.clone();
    let _ = w.with_webview(move |pw| {
        // Tauri throws the page away first, and an empty window stayed.
        unhook(pw.inner().upcast_ref(), c"close");
        pw.inner().connect_close(move |_| {
            let _ = win.close();
        });
    });
}

/// The full screen key in a window that isn't Seek's own: a popup, an extension's.
pub fn full_screen_key<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    let (app, label) = (w.app_handle().clone(), w.label().to_string());
    let _ = w.with_webview(move |pw| {
        pw.inner().connect_key_press_event(move |_, e| {
            let full = matches!(chord(e).and_then(|(vk, mods)| crate::keys::lookup(vk, mods)), Some(browser::Shortcut::FullScreen));
            if full {
                browser::toggle_full(&app, &label);
            }
            if full { glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
    });
}

/// Saved passwords and permissions in a sign-in popup: it counts as the tab that opened it.
pub fn popup_passwords<R: Runtime>(w: &tauri::WebviewWindow<R>, opener: u64) {
    let app = w.app_handle().clone();
    let _ = w.with_webview(move |pw| {
        let view = pw.inner();
        own_full_screen(&view, u64::MAX, |v, on| {
            if let Some(w) = v.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
                if on { w.fullscreen() } else { w.unfullscreen() }
            }
        });
        seek_scripts(&view, app.clone(), opener, true);
        follow_permissions(&view, app, opener);
    });
}

/// Everything a page's webview needs once, right after it is made (and before
/// its first page has come in: browser.rs makes both in one go).
/// Seek's own items in a page's right-click menu, among WebKit's.
fn page_menu<R: Runtime>(app: &AppHandle<R>, id: u64, menu: &webkit2gtk::ContextMenu, hit: &webkit2gtk::HitTestResult) {
    let copy = built_in(menu, webkit2gtk::ContextMenuAction::Copy);
    // Copy is grey in a password field: nothing to ask about there either.
    if hit.context_is_selection() && copy.is_none_or(|c| c.1) && browser::can_ask_selection(app, id) {
        let app = app.clone();
        // WebKit doesn't say what is selected here: the interface asks the page.
        add_item(menu, copy.map_or(0, |c| c.0 + 1), "seek-ask", ASK_SELECTION, move || browser::ask_selection(&app, id, None));
    }
    let link = hit.link_uri().map(|l| l.to_string()).unwrap_or_default();
    if crate::virustotal::can_check(&link) {
        let at = built_in(menu, webkit2gtk::ContextMenuAction::CopyLinkToClipboard).map_or(0, |c| c.0 + 1);
        let app = app.clone();
        add_item(menu, at, "seek-virustotal", crate::virustotal::CHECK_LINK, move || crate::virustotal::picked(&app, id, &link));
    }
}

/// WebKit's own item for something: its place, and whether it can be picked.
fn built_in(menu: &webkit2gtk::ContextMenu, what: webkit2gtk::ContextMenuAction) -> Option<(i32, bool)> {
    let items = menu.items();
    let at = items.iter().position(|i| i.stock_action() == what)?;
    Some((at as i32, items[at].gaction().is_none_or(|a| a.is_enabled())))
}

/// Adds an item to the right-click menu that is about to open.
fn add_item(menu: &webkit2gtk::ContextMenu, at: i32, name: &str, label: &str, run: impl Fn() + 'static) {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| run());
    menu.insert(&webkit2gtk::ContextMenuItem::from_gaction(&action, label, None), at);
}

pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
    apply_settings(wv);
    set_doc_script(wv, wv.label().to_string(), tab_script(browser::with(&app, |b| b.get(id).is_some_and(|t| t.quiet))));
    let first = wv.url().map(|u| u.to_string()).unwrap_or_default();
    let _ = wv.with_webview(move |pw| {
        let view = pw.inner();
        if let Some(s) = WebViewExt::settings(&view) {
            s.set_enable_media_stream(true);
            s.set_enable_webrtc(true);
            s.set_enable_mediasource(true);
            s.set_enable_encrypted_media(true);
            s.set_enable_smooth_scrolling(true);
            s.set_enable_developer_extras(true); // F12, as on Windows
        }
        seek_scripts(&view, app.clone(), id, false);
        media_scripts(&view, app.clone(), id);
        PAGES.with(|p| {
            let mut p = p.borrow_mut();
            p.retain(|(v, other)| *other != id && v.upgrade().is_some());
            p.push((view.downgrade(), id));
        });
        // window.close() in a tab a page opened.
        unhook(view.upcast_ref(), c"close");
        if id != crate::assistant::ID {
            let app = app.clone();
            view.connect_close(move |_| {
                let app = app.clone();
                std::thread::spawn(move || browser::page_closed(&app, id));
            });
        }
        follow_downloads(&view, &app);
        guard(&view, &first);

        // The blocker follows the site before anything of its page is fetched.
        let a = app.clone();
        view.connect_load_changed(move |v, e| {
            let url = v.uri().map(|u| u.to_string()).unwrap_or_default();
            match e {
                webkit2gtk::LoadEvent::Started | webkit2gtk::LoadEvent::Redirected => guard(v, &url),
                webkit2gtk::LoadEvent::Committed => {
                    frames_left(id);
                    let a = a.clone();
                    tauri::async_runtime::spawn(async move { browser::page_moved(&a, id, url, false) });
                }
                _ => {}
            }
        });

        // Files WebKit can't show, or that the site says to save.
        view.connect_decide_policy(|_, d, kind| {
            let Some(r) = d.downcast_ref::<webkit2gtk::ResponsePolicyDecision>().filter(|_| kind == webkit2gtk::PolicyDecisionType::Response) else { return false };
            let attached = r.response().and_then(|r| r.http_headers()).and_then(|h| h.one("Content-Disposition")).is_some_and(|c| c.trim_start().to_ascii_lowercase().starts_with("attachment"));
            if attached || !r.is_mime_type_supported() {
                d.download();
                return true;
            }
            false
        });

        // The site's icon, for the tab.
        if let Some(ctx) = view.context() {
            if ctx.favicon_database_directory().is_none() {
                let dir = crate::store::path("icons");
                ctx.set_favicon_database_directory(dir.to_str());
            }
        }
        let a = app.clone();
        view.connect_favicon_notify(move |v| {
            let page = v.uri().unwrap_or_default();
            let icon = v.context().and_then(|c| c.favicon_database()).and_then(|d| d.favicon_uri(&page)).map(|u| u.to_string());
            let Some(icon) = icon.filter(|i| !i.is_empty()) else { return };
            let a = a.clone();
            tauri::async_runtime::spawn(async move { browser::update_tab(&a, id, |t| t.favicon = sane_icon(icon)) });
        });

        // The address changed without a new page (history.pushState).
        let a = app.clone();
        view.connect_uri_notify(move |v| {
            let url = v.uri().map(|u| u.to_string()).unwrap_or_default();
            // While a page loads, on_page_load tells the tab instead: until it
            // comes in, the old page is still the one on screen.
            if url.is_empty() || url.starts_with("about:") || v.is_loading() {
                return;
            }
            let a = a.clone();
            tauri::async_runtime::spawn(async move { browser::page_moved(&a, id, url, true) });
        });

        let a = app.clone();
        follow_permissions(&view, a, id);

        let a = app.clone();
        view.connect_is_playing_audio_notify(move |v| {
            let on = v.is_playing_audio();
            let a = a.clone();
            tauri::async_runtime::spawn(async move {
                browser::update_tab(&a, id, |t| t.set_audible(on));
                crate::music::audio_changed(&a, id, on);
            });
        });

        // Full screen (a video's button): WebKit does the page, Seek the window.
        for on in [true, false] {
            let a = app.clone();
            let f = move |_: &WebView| {
                let a = a.clone();
                tauri::async_runtime::spawn(async move { browser::page_fullscreen(&a, id, on) });
                false
            };
            if on { view.connect_enter_fullscreen(f) } else { view.connect_leave_fullscreen(f) };
        }
        let a = app.clone();
        own_full_screen(&view, id, move |_, on| {
            let a = a.clone();
            tauri::async_runtime::spawn(async move { browser::page_fullscreen(&a, id, on) });
        });

        let a = app.clone();
        view.connect_web_process_terminated(move |_, why| {
            if why != webkit2gtk::WebProcessTerminationReason::TerminatedByApi {
                let a = a.clone();
                tauri::async_runtime::spawn(async move { browser::page_crashed(&a, id) });
            }
        });

        let a = app.clone();
        view.connect_context_menu(move |_, menu, _, hit| {
            page_menu(&a, id, menu, hit);
            false
        });

        let a = app.clone();
        view.connect_key_press_event(move |v, e| if key_pressed(v, &a, id, e) { glib::Propagation::Stop } else { glib::Propagation::Proceed });

        // Ctrl and the wheel: zoom.
        view.connect_scroll_event(move |v, e| {
            if !e.state().contains(gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            let by = match e.direction() {
                gdk::ScrollDirection::Up => 1,
                gdk::ScrollDirection::Down => -1,
                gdk::ScrollDirection::Smooth if e.delta().1.abs() > 0.4 => if e.delta().1 < 0.0 { 1 } else { -1 },
                _ => 0,
            };
            if by != 0 {
                set_zoom(v, &app, id, by);
            }
            glib::Propagation::Stop
        });
    });
}

/// Hidden pages already run slower in WebKit; there is nothing more to ask for.
pub fn lower<R: Runtime>(_: &Webview<R>) {}
pub fn wake<R: Runtime>(_: &Webview<R>) {}
/// false: WebKit can't promise that a page stands still with nothing to lose,
/// so tabs here only sleep after the full wait (lifecycle.rs).
pub fn suspend<R: Runtime>(_: &Webview<R>) -> bool {
    false
}
pub fn has_draft<R: Runtime>(_: &Webview<R>, _: u64) -> bool {
    true
}

pub fn in_call<R: Runtime>(_: &Webview<R>) -> bool {
    false
}

pub fn wants_to_stay<R: Runtime>(_wv: &Webview<R>, _id: u64) -> bool {
    false
}

/// The last webview shown is on top; this puts the dock there again.
pub fn float_on_top<R: Runtime>(wv: &Webview<R>, _: (i32, i32), _: i32) {
    let _ = wv.with_webview(|pw| {
        if let Some(w) = pw.inner().window() {
            w.raise();
        }
    });
}

/// WebKit doesn't say which process draws a page.
pub fn page_processes<R: Runtime>(_: &AppHandle<R>) -> HashMap<u64, u32> {
    HashMap::new()
}
pub fn process_memory(_: u32) -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use gdk::keys::constants as k;

    #[test]
    fn knows_a_libc_from_before_gcc_13() {
        for (v, old) in [("2.35", true), ("2.36", true), ("2.38", false), ("2.39", false), ("2.41.9000", false), ("3.0", false)] {
            assert_eq!(older_libc(v), old, "{v}");
        }
    }

    #[test]
    fn keys_are_windows_codes() {
        for (key, vk) in [(k::a, 0x41), (k::Z, 0x5A), (k::_1, 0x31), (k::F5, 0x74), (k::comma, 0xBC), (k::Tab, 0x09), (k::ISO_Left_Tab, 0x09), (k::KP_Add, 0x6B), (k::KP_3, 0x63), (k::equal, 0xBB), (k::Down, 0x28), (k::Return, 0x0D)] {
            assert_eq!(vk_of(key), Some(vk), "{key:?}");
        }
        assert_eq!(vk_of(k::Control_L), None);
    }
}

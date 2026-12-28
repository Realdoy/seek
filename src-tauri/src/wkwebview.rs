// The Mac: WKWebView, Safari's engine, where Windows has WebView2.
// webkitgtk.rs is the same file for Linux; what both need is in webview2.rs
// (`mod webkit`).
//
// Tauri (wry) puts its own delegates on each page. Seek's stand in front of
// them and pass on whatever they don't handle.

use super::*;
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use block2::{DynBlock, RcBlock};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool, NSObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly, Message as _};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSSecureTextField, NSView, NSWorkspace, NSBitmapImageFileType, NSBitmapImageRep, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSImage, NSMenu, NSMenuItem, NSModalResponseOK, NSPrintInfo, NSSavePanel, NSTextField, NSUserInterfaceItemIdentification, NSWindowOrderingMode};
use objc2_foundation::{NSURLAuthenticationChallenge, NSURLCredential, NSURLCredentialPersistence, NSURLRequest, NSURLSessionAuthChallengeDisposition, NSBundle, NSData, NSDataBase64EncodingOptions, NSDictionary, NSError, NSHTTPURLResponse, NSNumber, NSObjectProtocol, NSPoint, NSProgressReporting, NSRect, NSSize, NSString, NSURL, NSURLResponse};
use objc2_web_kit::*;

/// Seek's own script world in each page.
const WORLD: &str = "seek";

thread_local! {
    /// Each tab's before-draw script, to replace it when site styles change.
    static DOC: RefCell<HashMap<String, Retained<WKUserScript>>> = Default::default();
    /// Downloads in progress, and each one's number.
    static OPS: RefCell<HashMap<u64, Retained<WKDownload>>> = Default::default();
    /// Follows all downloads.
    static KEEPER: RefCell<[Option<Retained<Keeper>>; 2]> = Default::default(); // [1]: private tabs'
    /// Downloads that replace a file you picked, under another name until they're done.
    static OVER: RefCell<HashMap<u64, std::path::PathBuf>> = Default::default();
    /// The compiled ad-block list.
    static FILTER: RefCell<Option<Retained<WKContentRuleList>>> = Default::default();
    /// The pages, to know which one a key press is for.
    static PAGES: RefCell<Vec<(Weak<WKWebView>, u64)>> = Default::default();
    static CLICKED: RefCell<Option<Clicked>> = const { RefCell::new(None) };
    /// Puts Seek's items in a menu (watch_menus).
    static MENU: RefCell<Option<Box<dyn Fn(&NSMenu, Clicked)>>> = const { RefCell::new(None) };
}

/// A tab's page, if it has one now. On the main thread.
pub fn view_of(id: u64) -> Option<Retained<WKWebView>> {
    PAGES.with(|p| p.borrow().iter().find(|(_, i)| *i == id).and_then(|(v, _)| v.load()))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// What pages are told this browser is: this Mac's Safari, whose engine it is.
/// Without a name some sites say "unsupported browser" (Apple's web view names
/// only the engine).
pub fn agent() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let version = ["/Applications/Safari.app", "/System/Cryptexes/App/System/Applications/Safari.app"].iter().find_map(|p| {
            let v = NSBundle::bundleWithPath(&ns(p))?.objectForInfoDictionaryKey(&ns("CFBundleShortVersionString"))?;
            let v = v.downcast_ref::<NSString>()?.to_string();
            (!v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.')).then_some(v)
        });
        format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{} Safari/605.1.15", version.as_deref().unwrap_or("18.0"))
    })
}

/// Everything here runs on the main thread: with_webview sees to it.
fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("page work off the main thread")
}

fn page(pw: &tauri::webview::PlatformWebview) -> Retained<WKWebView> {
    // SAFETY: on the Mac this is the tab's WKWebView, alive during the call.
    unsafe { Retained::retain(pw.inner() as *mut WKWebView) }.expect("a tab without a page")
}

fn address(view: &WKWebView) -> String {
    unsafe { view.URL() }.and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default()
}

fn controller(view: &WKWebView) -> Retained<WKUserContentController> {
    unsafe { view.configuration().userContentController() }
}

/// Things WebKit can do but doesn't document: only where this macOS has them.
fn knows(o: &AnyObject, what: Sel) -> bool {
    unsafe { msg_send![o, respondsToSelector: what] }
}

/// Keeps `value` for as long as `owner` lives.
fn tie(owner: &AnyObject, key: &'static u8, value: &AnyObject) {
    unsafe {
        objc2::ffi::objc_setAssociatedObject(
            owner as *const AnyObject as *mut AnyObject,
            key as *const u8 as *const _,
            value as *const AnyObject as *mut AnyObject,
            objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        )
    }
}
static NAV_KEY: u8 = 0;
static UI_KEY: u8 = 1;

// ---------------------------------------------------------------- scripts and messages

/// Runs one of Seek's own scripts in a page, where the page can't see it.
pub fn run_script<R: Runtime>(wv: &Webview<R>, script: String) {
    let _ = wv.with_webview(move |pw| in_world(&page(&pw), &bridged(&script), true));
}

fn world(own: bool) -> Retained<WKContentWorld> {
    let m = main_thread();
    unsafe { if own { WKContentWorld::worldWithName(&ns(WORLD), m) } else { WKContentWorld::pageWorld(m) } }
}

fn in_world(view: &WKWebView, script: &str, own: bool) {
    unsafe { view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&ns(script), None, &world(own), None) }
}

type Reply = Box<dyn FnOnce(Option<String>)>;

struct Hears {
    f: Box<dyn Fn(&WKWebView, serde_json::Value, Reply)>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekListener"]
    #[ivars = Hears]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl WKScriptMessageHandlerWithReply for Listener {
        #[unsafe(method(userContentController:didReceiveScriptMessage:replyHandler:))]
        fn received(&self, _c: &WKUserContentController, m: &WKScriptMessage, answer: &DynBlock<dyn Fn(*mut AnyObject, *mut NSString)>) {
            let answer = answer.copy();
            let reply: Reply = Box::new(move |text| {
                let text = ns(text.as_deref().unwrap_or(""));
                answer.call((Retained::as_ptr(&text) as *mut AnyObject, null_mut()));
            });
            let body = unsafe { m.body() }.downcast::<NSString>().map(|s| s.to_string()).unwrap_or_default();
            let mut outer: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            // WebKit knows for sure whether it's the main page.
            if outer.is_object() {
                outer["top"] = unsafe { m.frameInfo().isMainFrame() }.into();
            }
            match unsafe { m.webView() } {
                Some(view) => (self.ivars().f)(&view, outer, reply),
                None => reply(None),
            }
        }
    }
);

/// Listens to messages from Seek's scripts, in Seek's own world or the page's.
fn on_message(view: &WKWebView, own: bool, name: &str, f: impl Fn(&WKWebView, serde_json::Value, Reply) + 'static) {
    let l = main_thread().alloc::<Listener>().set_ivars(Hears { f: Box::new(f) });
    let l: Retained<Listener> = unsafe { msg_send![super(l), init] };
    unsafe { controller(view).addScriptMessageHandlerWithReply_contentWorld_name(ProtocolObject::from_ref(&*l), &world(own), &ns(name)) }
}

fn script(js: &str, top_only: bool, own: bool) -> Retained<WKUserScript> {
    unsafe {
        WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
            main_thread().alloc(),
            &ns(js),
            WKUserScriptInjectionTime::AtDocumentStart,
            top_only,
            &world(own),
        )
    }
}

/// WebKit doesn't tell apps a site's icon here, so the page is asked for it.
const ICON_JS: &str = r##"(() => {
  if (window.top !== window || window.__seekIcon || !/^https?:$/.test(location.protocol)) return;
  Object.defineProperty(window, "__seekIcon", { value: true });
  let last = "";
  const say = () => {
    const all = [...document.querySelectorAll("link[rel~='icon' i]")].filter((l) => l.href);
    const size = (l) => parseInt(l.sizes && l.sizes[0]) || (/svg/.test(l.type || l.href) ? 64 : 16);
    // 32 pixels is what a tab needs on a sharp screen; bigger ones only cost.
    all.sort((a, b) => Math.abs(size(a) - 32) - Math.abs(size(b) - 32));
    const url = all.length ? all[0].href : new URL("/favicon.ico", location.href).href;
    if (url !== last) chrome.webview.postMessage(JSON.stringify({ seek: "icon", url: (last = url) }));
  };
  const start = () => { say(); if (document.head) new MutationObserver(say).observe(document.head, { childList: true }); };
  document.readyState === "loading" ? addEventListener("DOMContentLoaded", start) : start();
})();"##;

/// Nor what a right click was on: the page says it just before the menu opens.
const MENU_JS: &str = r##"(() => {
  if (window.__seekMenuSay) return;
  Object.defineProperty(window, "__seekMenuSay", { value: true });
  addEventListener("contextmenu", (e) => {
    if (!e.isTrusted) return;
    const path = e.composedPath(), a = path.find((n) => n.nodeType === 1 && /^(a|area)$/i.test(n.localName) && n.href);
    const box = path[0] && /^(input|textarea)$/.test(path[0].localName) ? path[0] : null;
    let text = "";
    try { text = !box ? String(getSelection()) : box.type === "password" ? "" : box.value.slice(box.selectionStart, box.selectionEnd); } catch (err) {}
    const link = a ? new URL(typeof a.href === "string" ? a.href : a.href.baseVal, document.baseURI).href : "";
    chrome.webview.postMessage(JSON.stringify({ seek: "menu", link, text: text.slice(0, 5000) }));
  }, true);
})();"##;

/// What the last right click was on: the tab, a link, the selected text, when.
struct Clicked {
    id: u64,
    link: String,
    text: String,
    at: std::time::Instant,
}

struct Runs {
    f: Box<dyn Fn()>,
}

define_class!(
    /// What one of Seek's own menu items does.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekMenuItem"]
    #[ivars = Runs]
    struct Picked;

    unsafe impl NSObjectProtocol for Picked {}

    impl Picked {
        #[unsafe(method(run:))]
        fn run(&self, _from: Option<&AnyObject>) {
            (self.ivars().f)()
        }
    }
);

/// Adds an item to a right-click menu under WebKit's item `after` (or on top).
fn add_item(menu: &NSMenu, after: &str, label: &str, run: impl Fn() + 'static) {
    let t = main_thread().alloc::<Picked>().set_ivars(Runs { f: Box::new(run) });
    let t: Retained<Picked> = unsafe { msg_send![super(t), init] };
    let item = NSMenuItem::new(main_thread());
    item.setTitle(&ns(label));
    unsafe {
        item.setTarget(Some(&t));
        item.setAction(Some(sel!(run:)));
        // An item doesn't hold on to its target, but it does to this.
        item.setRepresentedObject(Some(&t));
    }
    let at = menu.itemArray().iter().position(|i| i.identifier().is_some_and(|n| n.to_string() == after));
    menu.insertItem_atIndex(&item, at.map_or(0, |i| i as isize + 1));
}

/// The right-click menu of a page is about to open.
extern "C-unwind" fn menu_opens(view: &WKWebView, _: Sel, menu: &NSMenu, event: &NSEvent) {
    // SAFETY: WKWebView has this from NSView; wry's class, which it is put on, adds nothing to it.
    let _: () = unsafe { msg_send![super(view, objc2::class!(WKWebView)), willOpenMenu: menu, withEvent: event] };
    // The first menu can take macOS a long while (it looks for its Services first).
    let Some(c) = CLICKED.with(|c| c.borrow_mut().take()).filter(|c| c.at.elapsed() < Duration::from_secs(60)) else { return };
    // A popup's menu is not the tab's.
    if !PAGES.with(|p| p.borrow().iter().any(|(v, id)| *id == c.id && same(v, view))) {
        return;
    }
    MENU.with(|m| if let Some(f) = &*m.borrow() { f(menu, c) });
}

/// Seek's own items in the right-click menu, on wry's page class: once.
fn watch_menus<R: Runtime>(view: &WKWebView, app: &AppHandle<R>) {
    let new = MENU.with(|m| m.borrow().is_none());
    if !new {
        return;
    }
    let app = app.clone();
    MENU.with(|m| *m.borrow_mut() = Some(Box::new(move |menu, c| {
        let Clicked { id, link, text, .. } = c;
        if crate::virustotal::can_check(&link) {
            let app = app.clone();
            add_item(menu, "WKMenuItemIdentifierCopyLink", crate::virustotal::CHECK_LINK, move || crate::virustotal::picked(&app, id, &link));
        }
        if !text.trim().is_empty() && browser::can_ask_selection(&app, id) {
            let app = app.clone();
            add_item(menu, "WKMenuItemIdentifierCopy", ASK_SELECTION, move || browser::ask_selection(&app, id, Some(text.clone())));
        }
    })));
    type Opens = extern "C-unwind" fn(&WKWebView, Sel, &NSMenu, &NSEvent);
    // SAFETY: the method has exactly NSView's signature for it: void, two objects.
    unsafe {
        let imp: objc2::runtime::Imp = std::mem::transmute::<Opens, objc2::runtime::Imp>(menu_opens);
        let class = view.class() as *const objc2::runtime::AnyClass as *mut objc2::runtime::AnyClass;
        objc2::ffi::class_addMethod(class, sel!(willOpenMenu:withEvent:), imp, c"v@:@@".as_ptr());
    }
}

/// Seek's scripts for passwords, cards, "hide anything" and find.
fn seek_scripts<R: Runtime>(view: &WKWebView, app: AppHandle<R>, id: u64) {
    let tab = Weak::from(view);
    let frames = Frames::new(id);
    on_message(view, true, BRIDGE, move |view, outer, reply| {
        let Some(m) = Message::read(&outer) else { return reply(None) };
        // A popup has its tab's scripts too. It counts as the tab for passwords
        // and links only: its icon and card fields aren't the tab's.
        let popup = !same(&tab, view);
        match m.v["seek"].as_str() {
            Some("pw" | "pwuser" | "pwsave") => {}
            Some("newtab") => {
                link_tab(&app, id, &m);
                return reply(None);
            }
            _ if popup => return reply(None),
            Some("menu") => {
                let text = |k: &str| m.v[k].as_str().unwrap_or("").to_string();
                CLICKED.with(|c| *c.borrow_mut() = Some(Clicked { id, link: text("link"), text: text("text"), at: std::time::Instant::now() }));
                return reply(None);
            }
            Some("frame") => return frames.heard(&m, reply),
            Some("icon") => {
                if let Some(icon) = m.v["url"].as_str().filter(|u| u.starts_with("http") || u.starts_with("data:image/")).map(String::from) {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { browser::update_tab(&app, id, |t| t.favicon = sane_icon(icon)) });
                }
                return reply(None);
            }
            _ => {
                if m.top {
                    page_message(&app, id, &m.v, &m.page);
                }
                return reply(None);
            }
        }
        // Reading the passwords may wait for you to unlock the Keychain, so not
        // here. The answer has to be given on the main thread again.
        let slot = std::sync::Arc::new(OnMain(Cell::new(Some(reply))));
        let app = app.clone();
        std::thread::spawn(move || {
            let answer = password_message(&app, id, &m.v, &m.page, &m.site).flatten();
            let _ = app.run_on_main_thread(move || {
                if let Some(reply) = slot.take() {
                    reply(answer);
                }
            });
        });
    });
    let c = controller(view);
    unsafe { c.addUserScript(&script(&(bridged(FILL_JS) + &bridged(LINKS_JS) + &bridged(ICON_JS) + &bridged(MENU_JS) + &bridged(FRAME_JS)), false, true)) }
}

fn same(tab: &Weak<WKWebView>, view: &WKWebView) -> bool {
    tab.load().is_some_and(|t| std::ptr::eq(&*t, view))
}

/// Something of the main thread's that another thread only carries back to it.
struct OnMain<T>(Cell<Option<T>>);
// SAFETY: made on the main thread, and only `take` looks inside, which refuses elsewhere.
unsafe impl<T> Send for OnMain<T> {}
unsafe impl<T> Sync for OnMain<T> {}
impl<T> OnMain<T> {
    fn take(&self) -> Option<T> {
        MainThreadMarker::new().and_then(|_| self.0.take())
    }
}

/// "Now playing" has to change the page's own mediaSession, so it runs beside the page's scripts.
fn media_scripts<R: Runtime>(view: &WKWebView, app: AppHandle<R>, id: u64) {
    let tab = Weak::from(view);
    on_message(view, false, PAGE_BRIDGE, move |view, outer, reply| {
        if !same(&tab, view) {
            return reply(None); // a popup's
        }
        // A page could send these itself: nothing but what it plays is believed.
        if let Some(m) = Message::read(&outer).filter(|m| m.v["seek"] == "media" || m.v["seek"] == "video") {
            // Here the page could also lie about its address: the view's own then.
            page_message(&app, id, &m.v, &address(view));
            // Whether there is sound WebKit knows, a moment later.
            for wait in [400, 2500].into_iter().filter(|_| m.v["seek"] == "media") {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    std::thread::sleep(Duration::from_millis(wait));
                    sound_check(&app, id);
                });
            }
        }
        reply(None);
    });
    unsafe { controller(view).addUserScript(&script(&bridged(MEDIA_JS), true, false)) }
}

fn sound_check<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let Some(wv) = app.get_webview(&crate::tab::label(id)) else { return };
    let on = playing_audio(&wv);
    if browser::with(app, |b| b.get(id).is_some_and(|t| t.audible != on)) {
        browser::update_tab(app, id, |t| t.set_audible(on));
        crate::music::audio_changed(app, id, on);
    }
}

/// Hands a message to Seek's own scripts in a page (fill.js, media.js).
pub fn post_json<R: Runtime>(wv: &Webview<R>, json: String) {
    let _ = wv.with_webview(move |pw| {
        // Passwords and cards only ever go to Seek's own world.
        let own = !json.contains("\"seekMedia\"");
        in_world(&page(&pw), &format!("window.__seekGet&&__seekGet({json})"), own);
    });
}

/// A password or a card you picked: only if the page there now is `host`'s.
pub fn post_secret<R: Runtime>(wv: &Webview<R>, json: String, host: String) {
    let _ = wv.with_webview(move |pw| in_world(&page(&pw), &secret_script(&json, &host), true));
}

pub fn set_doc_script<R: Runtime>(wv: &Webview<R>, label: String, js: String) {
    let _ = wv.with_webview(move |pw| {
        let c = controller(&page(&pw));
        let new = script(&js, false, false);
        let old = DOC.with(|d| d.borrow_mut().insert(label, new.clone()));
        unsafe {
            if let Some(old) = old {
                // One script can't be taken out: all go, and the others come back.
                let others: Vec<_> = c.userScripts().iter().filter(|s| !std::ptr::eq(&**s, &*old)).collect();
                c.removeAllUserScripts();
                others.iter().for_each(|s| c.addUserScript(s));
            }
            c.addUserScript(&new);
        }
    });
}

pub fn picture_in_picture<R: Runtime>(wv: &Webview<R>) {
    let _ = wv.eval(PIP_JS);
}

// ---------------------------------------------------------------- keys

/// The key code Seek's shortcuts use (Windows' own, see keys.rs).
fn vk_of(c: char, numpad: bool) -> Option<u32> {
    let n = c as u32;
    Some(match c {
        '0'..='9' if numpad => n + 0x30,
        'a'..='z' => n - 32,
        'A'..='Z' | '0'..='9' => n,
        '+' if numpad => 0x6B,
        '-' if numpad => 0x6D,
        '*' => 0x6A,
        '/' if numpad => 0x6F,
        ';' => 0xBA,
        '=' | '+' => 0xBB,
        ',' => 0xBC,
        '-' => 0xBD,
        '.' => 0xBE,
        '/' => 0xBF,
        '`' => 0xC0,
        '[' => 0xDB,
        '\\' => 0xDC,
        ']' => 0xDD,
        '\'' => 0xDE,
        ' ' => 0x20,
        '\t' | '\u{19}' => 0x09,
        '\r' | '\u{3}' => 0x0D,
        '\u{1b}' => 0x1B,
        '\u{7f}' => 0x08,
        // AppKit's own letters for keys that don't have one.
        '\u{F700}' => 0x26,
        '\u{F701}' => 0x28,
        '\u{F702}' => 0x25,
        '\u{F703}' => 0x27,
        '\u{F704}'..='\u{F71B}' => 0x70 + n - 0xF704,
        '\u{F728}' => 0x2E,
        '\u{F729}' => 0x24,
        '\u{F72B}' => 0x23,
        '\u{F72C}' => 0x21,
        '\u{F72D}' => 0x22,
        _ => return None,
    })
}

/// Command is what Ctrl is elsewhere. The Mac's own Control key only counts
/// with Tab: with letters it moves the cursor in text.
fn chord(vk: u32, flags: NSEventModifierFlags) -> u32 {
    let held = |f: NSEventModifierFlags| flags.contains(f);
    let ctrl = held(NSEventModifierFlags::Command) || (held(NSEventModifierFlags::Control) && vk == 0x09);
    ctrl as u32 * crate::keys::CTRL
        | held(NSEventModifierFlags::Shift) as u32 * crate::keys::SHIFT
        | held(NSEventModifierFlags::Option) as u32 * crate::keys::ALT
}

/// The keys the engine has built in on Windows. The Mac goes back and forward
/// with Command and [ or ]; Option with an arrow jumps over a word.
fn mac_engine_key(vk: u32, mods: u32) -> Option<EngineKey> {
    match (mods, vk) {
        (crate::keys::CTRL, 0xDB) => Some(EngineKey::Back),
        (crate::keys::CTRL, 0xDD) => Some(EngineKey::Forward),
        _ => engine_key(vk, mods).filter(|k| !matches!(k, EngineKey::Back | EngineKey::Forward)),
    }
}

/// The row of numbers, by place: on a French keyboard Command+1 says "&".
fn number_key(code: u16) -> Option<u32> {
    const ROW: [u16; 10] = [29, 18, 19, 20, 21, 23, 22, 26, 28, 25];
    ROW.iter().position(|k| *k == code).map(|n| 0x30 + n as u32)
}

/// Seek's shortcuts while a page has the keyboard. true: the page doesn't get the key.
fn key_pressed<R: Runtime>(app: &AppHandle<R>, e: &NSEvent) -> bool {
    let flags = e.modifierFlags();
    let Some(c) = e.charactersByApplyingModifiers(NSEventModifierFlags::empty()).and_then(|s| s.to_string().chars().next()) else { return false };
    let number = number_key(e.keyCode()).filter(|_| flags.contains(NSEventModifierFlags::Command));
    let Some(vk) = number.or_else(|| vk_of(c, flags.contains(NSEventModifierFlags::NumericPad))) else { return false };
    let mods = chord(vk, flags);
    let own = crate::keys::could_be(vk, mods).then(|| crate::keys::lookup(vk, mods)).flatten();
    if matches!(own, Some(browser::Shortcut::FullScreen)) {
        // Popups and extensions' windows aren't in PAGES.
        let other = app.windows().into_iter().find(|(l, w)| (l.starts_with("popup-") || l.starts_with("ext-")) && w.is_focused().unwrap_or(false));
        if e.isARepeat() {
            return true;
        }
        if let Some((label, _)) = other {
            browser::toggle_full(app, &label);
            return true;
        }
    }
    let engine = mac_engine_key(vk, mods);
    if own.is_none() && engine.is_none() {
        return false;
    }
    let Some(first) = e.window(main_thread()).and_then(|w| w.firstResponder()) else { return false };
    let at = Retained::as_ptr(&first) as *const AnyObject;
    let found = PAGES.with(|p| p.borrow().iter().find_map(|(v, id)| v.load().filter(|v| Retained::as_ptr(v) as *const AnyObject == at).map(|v| (v, *id))));
    let Some((view, id)) = found else { return false };
    if let Some(key) = own {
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
    unsafe {
        match engine {
            Some(EngineKey::Reload) => drop(view.reload()),
            Some(EngineKey::ReloadAll) => drop(view.reloadFromOrigin()),
            Some(EngineKey::Back) => drop(view.goBack()),
            Some(EngineKey::Forward) => drop(view.goForward()),
            Some(EngineKey::Print) => print(&view),
            Some(EngineKey::Tools) => tools(&view),
            Some(EngineKey::Find) => in_world(&view, &bridged(&find_script("")), true),
            Some(EngineKey::FindNext) => in_world(&view, &bridged(&find_script("next")), true),
            Some(EngineKey::FindBack) => in_world(&view, &bridged(&find_script("back")), true),
            Some(EngineKey::Zoom(by)) => set_zoom(&view, app, id, by),
            None => return false,
        }
    }
    true
}

/// Watches the keys of the whole app, once.
fn watch_keys<R: Runtime>(app: &AppHandle<R>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let app = app.clone();
    ONCE.call_once(move || {
        let block = RcBlock::new(move |e: std::ptr::NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands over a live event.
            if key_pressed(&app, unsafe { e.as_ref() }) { null_mut() } else { e.as_ptr() }
        });
        let watch = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::KeyDown, &block) };
        std::mem::forget(watch); // for as long as Seek runs
    });
}

fn print(view: &WKWebView) {
    let Some(window) = view.window() else { return };
    unsafe {
        let op = view.printOperationWithPrintInfo(&NSPrintInfo::sharedPrintInfo());
        // Without a size of its own the preview stays empty.
        if let Some(v) = op.view() {
            v.setFrame(view.bounds());
        }
        op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&window, None, None, null_mut());
    }
}

/// Safari's Web Inspector.
fn tools(view: &WKWebView) {
    unsafe {
        if knows(view, sel!(_inspector)) {
            let i: Option<Retained<AnyObject>> = msg_send![view, _inspector];
            if let Some(i) = i.filter(|i| knows(i, sel!(show))) {
                let _: () = msg_send![&*i, show];
            }
        }
    }
}

fn set_zoom<R: Runtime>(view: &WKWebView, app: &AppHandle<R>, id: u64, by: i32) {
    let z = next_zoom(unsafe { view.pageZoom() }, by);
    unsafe { view.setPageZoom(z) };
    let (page, app) = (address(view), app.clone());
    tauri::async_runtime::spawn(async move { zoom_changed(&app, id, &page, z) });
}

/// Types one key for an AI agent ("Input.dispatchKeyEvent").
fn type_key(view: &WKWebView, p: &serde_json::Value) -> Result<(), String> {
    let name = p["key"].as_str().unwrap_or("");
    let one = { let mut c = name.chars(); c.next().filter(|_| c.next().is_none()) };
    let (text, code) = match (one, name) {
        (Some(c), _) => (c, 0),
        (_, "Enter") => ('\r', 36),
        (_, "Tab") => ('\t', 48),
        (_, "Backspace") => ('\u{7f}', 51),
        (_, "Escape") => ('\u{1b}', 53),
        (_, "Delete") => ('\u{F728}', 117),
        (_, "ArrowLeft") => ('\u{F702}', 123),
        (_, "ArrowRight") => ('\u{F703}', 124),
        (_, "ArrowDown") => ('\u{F701}', 125),
        (_, "ArrowUp") => ('\u{F700}', 126),
        (_, "Home") => ('\u{F729}', 115),
        (_, "End") => ('\u{F72B}', 119),
        (_, "PageUp") => ('\u{F72C}', 116),
        (_, "PageDown") => ('\u{F72D}', 121),
        _ => return Err("Seek can't press that key on the Mac.".into()),
    };
    let window = view.window().ok_or("This tab isn't ready for keys.")?;
    let bits = p["modifiers"].as_u64().unwrap_or(0);
    let mut flags = NSEventModifierFlags::empty();
    // Ctrl too: an agent that selects everything with Ctrl+A means Command here.
    for (bit, f) in [(1, NSEventModifierFlags::Option), (2, NSEventModifierFlags::Command), (4, NSEventModifierFlags::Command), (8, NSEventModifierFlags::Shift)] {
        if bits & bit != 0 {
            flags |= f;
        }
    }
    let down = p["type"] != "keyUp";
    let text = ns(&text.to_string());
    let e = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        if down { NSEventType::KeyDown } else { NSEventType::KeyUp },
        NSPoint::new(0.0, 0.0),
        flags,
        0.0,
        window.windowNumber(),
        None,
        &text,
        &text,
        false,
        code,
    )
    .ok_or("Seek can't press that key on the Mac.")?;
    if down { view.keyDown(&e) } else { view.keyUp(&e) }
    Ok(())
}

// ---------------------------------------------------------------- ad blocker

/// The ad blocker on or off for the site a tab is going to.
fn guard(view: &WKWebView, url: &str) {
    let c = controller(view);
    unsafe {
        // Only Seek's own (WebKit goes by its name): extensions have theirs here too.
        FILTER.with(|f| {
            for f in f.borrow().iter() {
                c.removeContentRuleList(f);
                if crate::shield::on_for(url) {
                    c.addContentRuleList(f);
                }
            }
        });
    }
}

/// Puts the ad-block list on every open tab (shield.rs calls it when the list
/// is there). `json`: a new list to compile first; None: the one from before.
/// `done` hears whether there is a list now.
pub fn load_filter<R: Runtime>(app: &AppHandle<R>, json: Option<Vec<u8>>, done: impl FnOnce(bool) + Send + 'static) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let dir = crate::store::path("shield-webkit");
        let _ = std::fs::create_dir_all(&dir);
        let dir = NSURL::fileURLWithPath(&ns(&dir.to_string_lossy()));
        let Some(store) = (unsafe { WKContentRuleListStore::storeWithURL(Some(&dir), main_thread()) }) else { return done(false) };
        let (new, done) = (json.is_some(), Cell::new(Some(done)));
        let finished = RcBlock::new(move |list: *mut WKContentRuleList, err: *mut NSError| {
            // SAFETY: either is null or alive during this call.
            let (list, err) = unsafe { (Retained::retain(list), err.as_ref()) };
            if let (true, Some(e)) = (new, err) {
                eprintln!("shield: WebKit couldn't use the list: {}", e.localizedDescription());
            }
            let there = list.is_some();
            if there {
                FILTER.with(|f| *f.borrow_mut() = list);
                refresh_guards(&handle);
            }
            if let Some(done) = done.take() {
                done(there);
            }
        });
        unsafe {
            match json {
                Some(j) => store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&ns("seek")), Some(&ns(&String::from_utf8_lossy(&j))), Some(&finished)),
                None => store.lookUpContentRuleListForIdentifier_completionHandler(Some(&ns("seek")), Some(&finished)),
            }
        }
    });
}

/// The blocker's switch or a site's own setting changed.
pub fn refresh_guards<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.run_on_main_thread(|| {
        let all: Vec<_> = PAGES.with(|p| p.borrow().iter().filter_map(|(v, _)| v.load()).collect());
        for view in all {
            guard(&view, &address(&view));
        }
    });
}

// ---------------------------------------------------------------- downloads

struct Follows {
    changed: Box<dyn Fn()>,
    /// This tab was only opened for a download (ended, or just begun).
    only: Box<dyn Fn(u64, bool)>,
    /// Known when it starts: its tab can be gone before it has a name.
    private: bool,
}

define_class!(
    /// Puts every download into Seek's own list.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekDownloads"]
    #[ivars = Follows]
    struct Keeper;

    unsafe impl NSObjectProtocol for Keeper {}

    unsafe impl WKDownloadDelegate for Keeper {
        #[unsafe(method(download:decideDestinationUsingResponse:suggestedFilename:completionHandler:))]
        fn place(&self, d: &WKDownload, response: &NSURLResponse, suggested: &NSString, answer: &DynBlock<dyn Fn(*mut NSURL)>) {
            let dir = downloads_dir();
            let _ = std::fs::create_dir_all(&dir);
            let name = crate::downloads::safe_name(&suggested.to_string());
            let path = if crate::settings::get().ask_where_to_save {
                let Some(p) = save_dialog(&dir, &name) else {
                    self.only(d, true);
                    return answer.call((null_mut(),));
                };
                p
            } else {
                crate::downloads::free_name(&dir, &name)
            };
            let url = unsafe { d.originalRequest() }.and_then(|r| r.URL()).and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default();
            let total = response.expectedContentLength().max(0) as u64;
            let id = crate::downloads::add(url, path.to_string_lossy().into_owned(), total, self.ivars().private);
            // WebKit doesn't write over a file, and the old one stays until the new one is whole.
            let to = if path.exists() {
                let part = crate::downloads::free_name(path.parent().unwrap_or(&dir), &format!("{}.part", path.file_name().unwrap_or_default().to_string_lossy()));
                OVER.with(|m| m.borrow_mut().insert(id, part.clone()));
                part
            } else {
                path
            };
            OPS.with(|m| m.borrow_mut().insert(id, d.retain()));
            self.only(d, false);
            (self.ivars().changed)();
            let to = NSURL::fileURLWithPath(&ns(&to.to_string_lossy()));
            answer.call((Retained::as_ptr(&to) as *mut NSURL,));
        }

        #[unsafe(method(downloadDidFinish:))]
        fn finished(&self, d: &WKDownload) {
            self.end(d, "done");
        }

        #[unsafe(method(download:didFailWithError:resumeData:))]
        fn failed(&self, d: &WKDownload, _e: &NSError, _resume: Option<&NSData>) {
            self.end(d, "failed");
        }
    }
);

/// The tab this download came from, if no page has come up in it.
fn empty_tab(d: &WKDownload) -> Option<u64> {
    let view = unsafe { d.webView() }.filter(|v| unsafe { v.backForwardList().currentItem() }.is_none())?;
    PAGES.with(|p| p.borrow().iter().find(|(v, _)| v.load().is_some_and(|v| std::ptr::eq(&*v, &*view))).map(|(_, id)| *id))
}

impl Keeper {
    fn only(&self, d: &WKDownload, ended: bool) {
        if let Some(tab) = empty_tab(d) {
            (self.ivars().only)(tab, ended);
        }
    }

    fn end(&self, d: &WKDownload, how: &str) {
        let id = OPS.with(|m| m.borrow().iter().find(|(_, x)| std::ptr::eq(&***x, d)).map(|(id, _)| *id));
        // One that was cancelled is gone from the list of running ones already.
        let Some(id) = id else { return };
        OPS.with(|m| m.borrow_mut().remove(&id));
        let part = OVER.with(|m| m.borrow_mut().remove(&id));
        crate::downloads::update(id, |x| {
            let mut how = how;
            if let Some(part) = &part {
                if how != "done" || std::fs::rename(part, &x.file).is_err() {
                    how = "failed";
                    let _ = std::fs::remove_file(part);
                }
            }
            if let Some(size) = std::fs::metadata(&x.file).ok().filter(|_| how == "done").map(|m| m.len()) {
                (x.received, x.total) = (size, size);
            }
            x.state = how.into();
        });
        self.only(d, true);
        (self.ivars().changed)();
    }
}

fn downloads_dir() -> std::path::PathBuf {
    crate::os::home().map(|h| h.join("Downloads")).unwrap_or_else(std::env::temp_dir)
}

/// "Save as". None if you cancel.
fn save_dialog(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    let p = NSSavePanel::savePanel(main_thread());
    p.setDirectoryURL(Some(&NSURL::fileURLWithPath(&ns(&dir.to_string_lossy()))));
    p.setNameFieldStringValue(&ns(name));
    if p.runModal() != NSModalResponseOK {
        return None;
    }
    p.URL().and_then(|u| u.path()).map(|s| s.to_string().into())
}

fn follow<R: Runtime>(view: &WKWebView, d: &WKDownload, app: &AppHandle<R>) {
    // A private tab's cookies and storage are never written down.
    let private = unsafe { !view.configuration().websiteDataStore().isPersistent() };
    let keeper = KEEPER.with(|k| {
        k.borrow_mut()[private as usize]
            .get_or_insert_with(|| {
                let (app, app2) = (app.clone(), app.clone());
                let k = main_thread().alloc::<Keeper>().set_ivars(Follows {
                    changed: Box::new(move || crate::downloads::changed(&app)),
                    only: Box::new(move |tab, ended| browser::only_a_download(&app2, tab, ended)),
                    private,
                });
                unsafe { msg_send![super(k), init] }
            })
            .clone()
    });
    unsafe { d.setDelegate(Some(ProtocolObject::from_ref(&*keeper))) };
    // How far they are: looked up twice a second while there are any.
    static LOOKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    if LOOKING.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        let (tx, rx) = mpsc::channel();
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let now: Vec<(u64, u64)> = OPS.with(|m| m.borrow().iter().map(|(id, d)| (*id, d.progress().completedUnitCount().max(0) as u64)).collect());
            for (id, n) in &now {
                crate::downloads::update(*id, |x| x.received = *n);
            }
            if now.is_empty() {
                LOOKING.store(false, SeqCst);
            } else {
                crate::downloads::changed(&a);
            }
            let _ = tx.send(now.is_empty());
        });
        if rx.recv().unwrap_or(true) {
            return;
        }
    });
}

/// Stops a download (call on the main thread).
pub fn cancel_download(id: u64) {
    if let Some(d) = OPS.with(|m| m.borrow_mut().remove(&id)) {
        KEEPER.with(|k| if let Some(k) = k.borrow().iter().flatten().next() { k.only(&d, true) });
        unsafe { d.cancel(None) };
        if let Some(part) = OVER.with(|m| m.borrow_mut().remove(&id)) {
            let _ = std::fs::remove_file(part);
        }
        crate::downloads::update(id, |x| x.state = "cancelled".into());
        KEEPER.with(|k| k.borrow().iter().flatten().for_each(|k| (k.ivars().changed)()));
    }
}

/// Only Windows asks "Keep this file?": macOS checks a downloaded program when it's opened.
pub fn confirm_download<R: Runtime>(_: &AppHandle<R>, _: u64, _: bool) {}

// ---------------------------------------------------------------- what pages do and ask

enum Did<'a> {
    Start,
    Come,
    /// A new address without a new page (history.pushState).
    Move,
    Crash,
    Download(&'a WKDownload),
    /// It didn't come, or stopped halfway.
    Fail(&'a NSError),
}

/// Why a page didn't come, for the card in its place (ui/app.js). None: nothing
/// is wrong, like a link that became a download, or one you left again.
fn reason(domain: &str, code: isize, near: bool) -> Option<&'static str> {
    if domain != "NSURLErrorDomain" {
        return None;
    }
    Some(match code {
        -999 | -1000 | -1002 => return None, // stopped; not an address; not for a web page
        -1003 | -1006 => "name",
        // What macOS also says when it keeps an app away from your own network.
        -1009 if near => "network",
        -1009 => "offline",
        -1001 => "slow",
        -1206..=-1200 => "unsafe",
        _ => "refused",
    })
}

fn failed_address(e: &NSError) -> Option<String> {
    let info = e.userInfo();
    let url = info.objectForKey(&ns("NSErrorFailingURLStringKey")).and_then(|u| u.downcast::<NSString>().ok()).map(|u| u.to_string());
    url.or_else(|| info.objectForKey(&ns("NSErrorFailingURLKey"))?.downcast::<NSURL>().ok()?.absoluteString().map(|u| u.to_string()))
}

/// A page that didn't come. An empty one with its address takes its place, so
/// the tab, going back and "Try again" all mean the page you wanted. (WebKit
/// leaves the page from before there, or nothing at all.) Says why, if so.
fn lost_page(view: &WKWebView, e: &NSError) -> Option<(String, &'static str)> {
    let url = failed_address(e).filter(|u| u.starts_with("http"))?;
    let why = reason(&e.domain().to_string(), e.code(), crate::omnibox::is_near(&url))?;
    let request = |u: &str| NSURL::URLWithString(&ns(u)).map(|u| NSURLRequest::requestWithURL(&u));
    // Typed without https:// and nobody answers there: once with http.
    if matches!(why, "refused" | "slow") {
        if let Some(r) = crate::omnibox::plain_http(&url).and_then(|u| request(&u)) {
            unsafe { view.loadRequest(&r) };
            return None;
        }
    }
    unsafe { view.loadSimulatedRequest_responseHTMLString(&*request(&url)?, &ns("<!doctype html><meta name=color-scheme content='light dark'>")) };
    Some((url, why))
}

/// Addresses WebKit opens itself. Everything else (mail, a phone number, Zoom)
/// is for another app, and WebKit does nothing at all with it.
fn for_the_web(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
    ["http", "https", "file", "about", "data", "blob", "javascript", "tauri", "applewebdata"].contains(&scheme.as_str()) || scheme.ends_with("-extension")
}

/// Opens a link that is for another app. Mail and phone links you clicked just
/// open; anything else asks first, as a page can do this by itself. False: you
/// said no.
fn other_app(url: &str, clicked: bool) -> bool {
    let Some(link) = NSURL::URLWithString(&ns(url)) else { return true };
    let space = NSWorkspace::sharedWorkspace();
    let Some(app) = space.URLForApplicationToOpenURL(&link) else {
        eprintln!("no app for a {}: link", url.split(':').next().unwrap_or(""));
        return true;
    };
    let mail = crate::omnibox::MAIL_OR_PHONE.iter().any(|m| url.to_ascii_lowercase().starts_with(m));
    if !(mail && clicked) {
        let name = app.lastPathComponent().map(|n| n.to_string()).unwrap_or_default();
        let name = name.strip_suffix(".app").unwrap_or(&name).to_string();
        let a = NSAlert::new(main_thread());
        a.setMessageText(&ns(&format!("Open this in {name}?")));
        a.setInformativeText(&ns("The website wants to open another app."));
        a.addButtonWithTitle(&ns("Open"));
        a.addButtonWithTitle(&ns("Cancel"));
        if a.runModal() != NSAlertFirstButtonReturn {
            return false;
        }
    }
    space.openURL(&link);
    true
}

/// A new window a page asks for with such a link. True: it was one.
pub fn window_for_other_app<R: Runtime>(app: &AppHandle<R>, url: &str) -> bool {
    if for_the_web(url) {
        return false;
    }
    let (app, url) = (app.clone(), url.to_string());
    // Not while the page waits for its answer about the window.
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(move || {
            other_app(&url, false);
        });
    });
    true
}

/// A site (or a router, or a proxy) that asks for a name and password before it
/// shows anything. None: you'd rather not.
fn sign_in(host: &str, again: bool, open: bool) -> Option<(String, String)> {
    let m = main_thread();
    let a = NSAlert::new(m);
    a.setMessageText(&ns(&format!("Sign in to {host}")));
    let mut text = if again { "That name or password wasn't right." } else { "It asks for a name and a password." }.to_string();
    if open {
        text += " The connection isn't encrypted: others on the network could read them.";
    }
    a.setInformativeText(&ns(&text));
    a.addButtonWithTitle(&ns("Sign in"));
    a.addButtonWithTitle(&ns("Cancel"));
    let at = |y: f64| NSRect::new(NSPoint::new(0.0, y), NSSize::new(280.0, 24.0));
    let name = NSTextField::initWithFrame(m.alloc(), at(32.0));
    name.setPlaceholderString(Some(&ns("Name")));
    let pass = NSSecureTextField::initWithFrame(m.alloc(), at(0.0));
    pass.setPlaceholderString(Some(&ns("Password")));
    let both = NSView::initWithFrame(m.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(280.0, 56.0)));
    both.addSubview(&name);
    both.addSubview(&pass);
    unsafe { name.setNextKeyView(Some(&pass)) };
    a.setAccessoryView(Some(&both));
    a.window().setInitialFirstResponder(Some(&name));
    (a.runModal() == NSAlertFirstButtonReturn).then(|| (name.stringValue().to_string(), pass.stringValue().to_string()))
}

struct Navigates {
    tauris: Weak<AnyObject>,
    did: Box<dyn Fn(&WKWebView, Did)>,
    /// When you said no to another app: this page can't keep asking, only a
    /// later click can.
    refused: Cell<Option<Instant>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekNavigation"]
    #[ivars = Navigates]
    struct Navigation;

    unsafe impl NSObjectProtocol for Navigation {}

    impl Navigation {
        #[unsafe(method(respondsToSelector:))]
        fn responds(&self, s: Sel) -> bool {
            let mine: bool = unsafe { msg_send![super(self), respondsToSelector: s] };
            mine || self.ivars().tauris.load().is_some_and(|t| knows(&t, s))
        }

        #[unsafe(method(forwardingTargetForSelector:))]
        fn others(&self, _s: Sel) -> *mut AnyObject {
            self.ivars().tauris.load().map_or(null_mut(), Retained::autorelease_ptr)
        }

        // Not in Apple's documents, but there since 2014.
        #[unsafe(method(_webView:navigation:didSameDocumentNavigation:))]
        fn moved(&self, view: &WKWebView, _n: Option<&WKNavigation>, _kind: isize) {
            (self.ivars().did)(view, Did::Move);
        }
    }

    unsafe impl WKNavigationDelegate for Navigation {
        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn started(&self, view: &WKWebView, _n: Option<&WKNavigation>) {
            (self.ivars().did)(view, Did::Start);
        }

        #[unsafe(method(webView:didReceiveServerRedirectForProvisionalNavigation:))]
        fn redirected(&self, view: &WKWebView, _n: Option<&WKNavigation>) {
            (self.ivars().did)(view, Did::Start);
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn came(&self, view: &WKWebView, n: Option<&WKNavigation>) {
            self.ivars().refused.set(None);
            if let Some(t) = self.ivars().tauris.load() {
                let _: () = unsafe { msg_send![&*t, webView: view, didCommitNavigation: n] };
            }
            (self.ivars().did)(view, Did::Come);
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn never_came(&self, view: &WKWebView, _n: Option<&WKNavigation>, e: &NSError) {
            (self.ivars().did)(view, Did::Fail(e));
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn broke_off(&self, view: &WKWebView, _n: Option<&WKNavigation>, _e: &NSError) {
            // Part of it is there, and stays.
            let stopped = NSError::new(-999, &ns("NSURLErrorDomain"));
            (self.ivars().did)(view, Did::Fail(&stopped));
        }

        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn may_go(&self, view: &WKWebView, action: &WKNavigationAction, decide: &DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let url = unsafe { action.request() }.URL().and_then(|u| u.absoluteString()).map(|u| u.to_string()).unwrap_or_default();
            if !url.is_empty() && !for_the_web(&url) {
                decide.call((WKNavigationActionPolicy::Cancel,));
                let clicked = unsafe { action.navigationType() } == WKNavigationType::LinkActivated;
                let ask = self.ivars().refused.get().is_none_or(|at| clicked && at.elapsed() > Duration::from_secs(3));
                if ask && !other_app(&url, clicked) {
                    self.ivars().refused.set(Some(Instant::now()));
                }
                return;
            }
            match self.ivars().tauris.load() {
                Some(t) => unsafe { msg_send![&*t, webView: view, decidePolicyForNavigationAction: action, decisionHandler: decide] },
                None => decide.call((WKNavigationActionPolicy::Allow,)),
            }
        }

        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn asks_who(&self, _view: &WKWebView, c: &NSURLAuthenticationChallenge, answer: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>) {
            let space = c.protectionSpace();
            let how = space.authenticationMethod().to_string();
            let password = ["NSURLAuthenticationMethodDefault", "NSURLAuthenticationMethodHTTPBasic", "NSURLAuthenticationMethodHTTPDigest", "NSURLAuthenticationMethodNTLM"].contains(&how.as_str());
            let tries = c.previousFailureCount();
            // Certificates are macOS's own business. Known already: no question.
            if !password || tries > 4 || (tries == 0 && c.proposedCredential().is_some_and(|k| k.hasPassword())) {
                return answer.call((NSURLSessionAuthChallengeDisposition::PerformDefaultHandling, null_mut()));
            }
            match sign_in(&space.host().to_string(), tries > 0, !space.receivesCredentialSecurely()) {
                Some((name, pass)) => {
                    let k = NSURLCredential::credentialWithUser_password_persistence(&ns(&name), &ns(&pass), NSURLCredentialPersistence::ForSession);
                    answer.call((NSURLSessionAuthChallengeDisposition::UseCredential, Retained::as_ptr(&k) as *mut NSURLCredential));
                }
                None => answer.call((NSURLSessionAuthChallengeDisposition::PerformDefaultHandling, null_mut())),
            }
        }

        // Files WebKit can't show, or that the site says to save.
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn answer(&self, _view: &WKWebView, r: &WKNavigationResponse, decide: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>) {
            let response = unsafe { r.response() };
            let attached = response
                .downcast_ref::<NSHTTPURLResponse>()
                .and_then(|h| h.valueForHTTPHeaderField(&ns("Content-Disposition")))
                .is_some_and(|c| c.to_string().trim_start().to_ascii_lowercase().starts_with("attachment"));
            let save = attached || !unsafe { r.canShowMIMEType() };
            decide.call((if save { WKNavigationResponsePolicy::Download } else { WKNavigationResponsePolicy::Allow },));
        }

        #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
        fn action_saved(&self, view: &WKWebView, _a: &WKNavigationAction, d: &WKDownload) {
            (self.ivars().did)(view, Did::Download(d));
        }

        #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
        fn response_saved(&self, view: &WKWebView, _r: &WKNavigationResponse, d: &WKDownload) {
            (self.ivars().did)(view, Did::Download(d));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn crashed(&self, view: &WKWebView) {
            (self.ivars().did)(view, Did::Crash);
        }
    }
);

/// The page, what it wants, the main page's host (None: a frame asks) and the answer.
type Ask = Box<dyn Fn(&WKWebView, Vec<&'static str>, Option<String>, Box<dyn FnOnce(bool)>)>;

struct Asks {
    tauris: Weak<AnyObject>,
    /// What for, and what to do with the answer.
    ask: Ask,
    closed: Box<dyn Fn()>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekQuestions"]
    #[ivars = Asks]
    struct Questions;

    unsafe impl NSObjectProtocol for Questions {}

    impl Questions {
        #[unsafe(method(respondsToSelector:))]
        fn responds(&self, s: Sel) -> bool {
            let mine: bool = unsafe { msg_send![super(self), respondsToSelector: s] };
            mine || self.ivars().tauris.load().is_some_and(|t| knows(&t, s))
        }

        #[unsafe(method(forwardingTargetForSelector:))]
        fn others(&self, _s: Sel) -> *mut AnyObject {
            self.ivars().tauris.load().map_or(null_mut(), Retained::autorelease_ptr)
        }

        // Without this (Apple keeps it to itself) every site is refused.
        #[unsafe(method(_webView:requestGeolocationPermissionForOrigin:initiatedByFrame:decisionHandler:))]
        fn location(&self, view: &WKWebView, _o: &WKSecurityOrigin, f: &WKFrameInfo, decide: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            self.ask(view, f, vec!["location"], decide);
        }
    }

    unsafe impl WKUIDelegate for Questions {
        #[unsafe(method(webView:requestMediaCapturePermissionForOrigin:initiatedByFrame:type:decisionHandler:))]
        fn capture(&self, view: &WKWebView, _o: &WKSecurityOrigin, f: &WKFrameInfo, kind: WKMediaCaptureType, decide: &DynBlock<dyn Fn(WKPermissionDecision)>) {
            let what = match kind {
                WKMediaCaptureType::Camera => vec!["camera"],
                WKMediaCaptureType::Microphone => vec!["microphone"],
                _ => vec!["microphone", "camera"],
            };
            self.ask(view, f, what, decide);
        }

        #[unsafe(method(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn alert(&self, _v: &WKWebView, text: &NSString, frame: &WKFrameInfo, done: &DynBlock<dyn Fn()>) {
            say(text, frame, false, None);
            done.call(());
        }

        #[unsafe(method(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:))]
        fn confirm(&self, _v: &WKWebView, text: &NSString, frame: &WKFrameInfo, done: &DynBlock<dyn Fn(Bool)>) {
            done.call((Bool::new(say(text, frame, true, None)),));
        }

        #[unsafe(method(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))]
        fn prompt(&self, _v: &WKWebView, text: &NSString, first: Option<&NSString>, frame: &WKFrameInfo, done: &DynBlock<dyn Fn(*mut NSString)>) {
            let field = NSTextField::initWithFrame(main_thread().alloc(), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(280.0, 24.0)));
            if let Some(t) = first {
                field.setStringValue(t);
            }
            let typed = say(text, frame, true, Some(&field)).then(|| field.stringValue());
            done.call((typed.as_ref().map_or(null_mut(), |t| Retained::as_ptr(t) as *mut NSString),));
        }

        #[unsafe(method(webViewDidClose:))]
        fn closed(&self, _v: &WKWebView) {
            (self.ivars().closed)();
        }
    }
);

impl Questions {
    fn ask(&self, view: &WKWebView, frame: &WKFrameInfo, what: Vec<&'static str>, decide: &DynBlock<dyn Fn(WKPermissionDecision)>) {
        let decide = decide.copy();
        let host = unsafe { frame.isMainFrame().then(|| frame.securityOrigin().host().to_string()) };
        (self.ivars().ask)(view, what, host, Box::new(move |yes| decide.call((if yes { WKPermissionDecision::Grant } else { WKPermissionDecision::Deny },))));
    }
}

/// A page's alert(), confirm() or prompt(). WebKit shows none by itself.
fn say(text: &NSString, frame: &WKFrameInfo, choice: bool, field: Option<&NSTextField>) -> bool {
    let a = NSAlert::new(main_thread());
    let host = unsafe { frame.securityOrigin().host() }.to_string();
    if host == "localhost" && unsafe { frame.securityOrigin().protocol() }.to_string() == "tauri" {
        a.setMessageText(text); // Seek's own question
    } else {
        // A page without an address of its own mustn't look like Seek asking.
        a.setMessageText(&ns(&if host.is_empty() { "This page says".to_string() } else { format!("{host} says") }));
        a.setInformativeText(text);
    }
    a.addButtonWithTitle(&ns("OK"));
    if choice {
        a.addButtonWithTitle(&ns("Cancel"));
    }
    if let Some(f) = field {
        a.setAccessoryView(Some(f));
        a.window().setInitialFirstResponder(Some(f));
    }
    a.runModal() == NSAlertFirstButtonReturn
}

fn questions(view: &WKWebView, ask: Ask, closed: Box<dyn Fn()>) {
    let tauris: Option<Retained<AnyObject>> = unsafe { msg_send![view, UIDelegate] };
    let q = main_thread().alloc::<Questions>().set_ivars(Asks { tauris: tauris.as_ref().map(Weak::from_retained).unwrap_or_default(), ask, closed });
    let q: Retained<Questions> = unsafe { msg_send![super(q), init] };
    unsafe { view.setUIDelegate(Some(ProtocolObject::from_ref(&*q))) };
    tie(view, &UI_KEY, &q);
}

/// The view's address can be the next site's already while the page before it
/// still runs, so the page itself is asked where it is.
fn asker<R: Runtime>(app: AppHandle<R>, tab: u64) -> Ask {
    Box::new(move |view, left, host, answer| {
        let (app, rest) = (app.clone(), Cell::new(Some((left, host, answer))));
        let block = RcBlock::new(move |v: *mut AnyObject, _e: *mut NSError| {
            let Some((left, host, answer)) = rest.take() else { return };
            // SAFETY: null or alive during this call.
            let url = unsafe { v.as_ref() }.and_then(|v| v.downcast_ref::<NSString>()).map(|s| s.to_string()).unwrap_or_default();
            // Another page by now than the one that asked: no.
            let plain = |h: &str| h.trim_matches(['[', ']']).trim_start_matches("www.").to_ascii_lowercase();
            if url.is_empty() || host.is_some_and(|h| plain(&h) != plain(&crate::sites::host_of(&url))) {
                return answer(false);
            }
            settle(&app, Asking { answer, left, url, tab });
        });
        unsafe { view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&ns("location.href"), None, &world(true), Some(&block)) }
    })
}

/// Seek's own interface: its questions ("Remove every password?") need this too.
pub fn prepare_interface<R: Runtime>(wv: &Webview<R>) {
    let _ = wv.with_webview(|pw| questions(&page(&pw), Box::new(|_, _, _, answer| answer(false)), Box::new(|| ())));
}

/// Only WebView2 keeps a list of its own.
pub fn mirror_permissions<R: Runtime>(_: &AppHandle<R>, _: &str) {}

// ---------------------------------------------------------------- pictures

fn jpeg(image: &NSImage, quality: u32) -> Option<String> {
    let rep = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
    let q = NSNumber::new_f64(quality as f64 / 100.0);
    unsafe {
        let props = NSDictionary::from_slices(&[objc2_app_kit::NSImageCompressionFactor], &[&**q as &AnyObject]);
        let data = rep.representationUsingType_properties(NSBitmapImageFileType::JPEG, &props)?;
        Some(data.base64EncodedStringWithOptions(NSDataBase64EncodingOptions::empty()).to_string())
    }
}

/// `width`: how wide the picture gets, in points (None: as it is on screen).
fn picture(view: &WKWebView, width: Option<f64>, quality: u32, done: impl FnOnce(Option<String>) + 'static) {
    let done = Cell::new(Some(done));
    let block = RcBlock::new(move |image: *mut NSImage, _e: *mut NSError| {
        // SAFETY: null or alive during this call.
        let data = unsafe { image.as_ref() }.and_then(|i| jpeg(i, quality));
        if let Some(done) = done.take() {
            done(data);
        }
    });
    unsafe {
        let how = WKSnapshotConfiguration::new(main_thread());
        how.setAfterScreenUpdates(false);
        if let Some(w) = width {
            how.setSnapshotWidth(Some(&NSNumber::new_f64(w)));
        }
        view.takeSnapshotWithConfiguration_completionHandler(Some(&how), &block);
    }
}

pub fn capture<R: Runtime>(wv: &Webview<R>, done: impl FnOnce(Option<String>) + Send + 'static) {
    let _ = wv.with_webview(move |pw| picture(&page(&pw), None, 82, done));
}

pub fn thumbnail<R: Runtime>(wv: &Webview<R>, id: u64, w: f64, h: f64) {
    if w < 50.0 || h < 50.0 {
        return;
    }
    let _ = wv.with_webview(move |pw| {
        picture(&page(&pw), Some(w.min(640.0)), 45, move |data| {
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
        let view = page(&pw);
        let ok = || Ok("{}".to_string());
        let now = match method.as_str() {
            "Runtime.evaluate" => {
                // As text, or WebKit makes Mac objects of it that JSON doesn't know.
                let body = format!("return JSON.stringify(await (async () => {{ {}\n}})());", evaluate_body(p["expression"].as_str().unwrap_or("")));
                let block = RcBlock::new(move |v: *mut AnyObject, e: *mut NSError| {
                    // SAFETY: null or alive during this call.
                    let _ = tx.send(Ok(match unsafe { (e.as_ref(), v.as_ref()) } {
                        (Some(e), _) => failed_script(&script_error(e)),
                        (_, v) => evaluated(v.and_then(|v| v.downcast_ref::<NSString>()).map(|s| s.to_string()).as_deref()),
                    }));
                });
                unsafe { view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(&ns(&body), None, None, &world(false), Some(&block)) };
                return;
            }
            "Page.captureScreenshot" => {
                let q = p["quality"].as_u64().unwrap_or(80) as u32;
                picture(&view, None, q, move |d| {
                    let _ = tx.send(d.map(|d| serde_json::json!({ "data": d }).to_string()).ok_or("The page couldn't be photographed.".into()));
                });
                return;
            }
            "Input.dispatchKeyEvent" => type_key(&view, &p).and_then(|_| ok()),
            "Page.reload" => {
                unsafe { view.reload() };
                ok()
            }
            "Emulation.setUserAgentOverride" => {
                let ua = p["userAgent"].as_str().filter(|u| !u.is_empty()).unwrap_or(agent());
                unsafe { view.setCustomUserAgent(Some(&ns(ua))) };
                ok()
            }
            // The rest of phone preview is Chromium's; the size and the user agent do most of it.
            m if m.starts_with("Emulation.") => ok(),
            _ => Err("Seek can't do that on the Mac yet.".into()),
        };
        let _ = tx.send(now);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(timeout).map_err(|_| "The page didn't answer in time.".to_string())?
}

fn script_error(e: &NSError) -> String {
    let said = e.userInfo().objectForKey(&ns("WKJavaScriptExceptionMessage"));
    said.and_then(|s| s.downcast::<NSString>().ok()).unwrap_or_else(|| e.localizedDescription()).to_string()
}

// ---------------------------------------------------------------- the rest

pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
    let _ = wv.with_webview(move |pw| unsafe {
        let view = page(&pw);
        match nav {
            Nav::Back => view.goBack(),
            Nav::Forward => view.goForward(),
            Nav::Reload => view.reload(),
        };
    });
}

pub fn playing_audio<R: Runtime>(wv: &Webview<R>) -> bool {
    let (tx, rx) = mpsc::channel();
    let _ = wv.with_webview(move |pw| {
        let view = page(&pw);
        let on: bool = knows(&view, sel!(_isPlayingAudio)) && unsafe { msg_send![&*view, _isPlayingAudio] };
        let _ = tx.send(on);
    });
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

fn is_fullscreen<R: Runtime>(wv: &Webview<R>) -> bool {
    let (tx, rx) = mpsc::channel();
    let _ = wv.with_webview(move |pw| {
        let view = page(&pw);
        // WebKit moves the page to a window of its own a moment before it says so.
        let away = view.window().map_or(true, |w| w.class().name().to_string_lossy().contains("FullScreen"));
        let _ = tx.send(away || unsafe { view.fullscreenState() } != WKFullscreenState::NotInFullscreen);
    });
    // No answer in time: macOS is busy, often with just that. A page that's gone isn't.
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or_else(|e| e == mpsc::RecvTimeoutError::Timeout)
}

/// A full-screen page is in WebKit's own window: giving it its place in Seek's
/// would shrink it there. True: it is, and `then` runs when it has come back.
pub fn away<R: Runtime>(wv: &Webview<R>, then: impl FnOnce() + Send + 'static) -> bool {
    static WAITING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    if !is_fullscreen(wv) {
        return false;
    }
    let mut waiting = WAITING.lock().unwrap();
    if !waiting.iter().any(|l| l == wv.label()) {
        waiting.push(wv.label().to_string());
        let wv = wv.clone();
        std::thread::spawn(move || {
            while is_fullscreen(&wv) {
                std::thread::sleep(Duration::from_secs(1));
            }
            WAITING.lock().unwrap().retain(|l| l != wv.label());
            then();
        });
    }
    true
}

/// If the page is full screen: ends that, runs `then` once it is back in its
/// window (or after 20 seconds: a slow Mac can take more than
/// 3, and closing the page before that crashes WebKit), and answers true.
pub fn leave_fullscreen<R: Runtime>(wv: &Webview<R>, then: impl FnOnce() + Send + 'static) -> bool {
    if !is_fullscreen(wv) {
        return false;
    }
    let wv = wv.clone();
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            // Again each time: one that comes while it is still opening does nothing.
            let _ = wv.eval("document.fullscreenElement && document.exitFullscreen()");
            std::thread::sleep(Duration::from_millis(100));
            if !is_fullscreen(&wv) {
                break;
            }
        }
        then();
    });
    true
}

pub fn set_muted<R: Runtime>(wv: &Webview<R>, muted: bool) {
    let _ = wv.with_webview(move |pw| {
        let view = page(&pw);
        if knows(&view, sel!(_setPageMuted:)) {
            let _: () = unsafe { msg_send![&*view, _setPageMuted: muted as usize] }; // 1: its sound
        }
    });
}

pub fn apply_zoom<R: Runtime>(wv: &Webview<R>, url: &str) {
    let z = zoom_for(url);
    note_zoom(wv, z);
    let _ = wv.with_webview(move |pw| unsafe {
        let view = page(&pw);
        if (view.pageZoom() - z).abs() > 0.001 {
            view.setPageZoom(z);
        }
    });
}

/// Light or dark comes from the window, which follows Seek's theme (main.rs, glass).
pub fn apply_settings<R: Runtime>(wv: &Webview<R>) {
    let url = wv.url().map(|u| u.to_string()).unwrap_or_default();
    apply_zoom(wv, &url);
}

/// A popup window closes when its page calls window.close(): see popup_passwords.
pub fn close_with_page<R: Runtime>(_: &tauri::WebviewWindow<R>) {}

/// The full screen key in a popup: key_pressed asks which window has the keyboard.
pub fn full_screen_key<R: Runtime>(_: &tauri::WebviewWindow<R>) {}

/// Permissions in a sign-in popup: it counts as the tab that opened it. Its
/// passwords come by themselves: WebKit gives it that tab's scripts too.
pub fn popup_passwords<R: Runtime>(w: &tauri::WebviewWindow<R>, opener: u64) {
    let (app, win) = (w.app_handle().clone(), w.clone());
    let _ = w.with_webview(move |pw| {
        questions(&page(&pw), asker(app, opener), Box::new(move || {
            let _ = win.close();
        }));
    });
}

/// Everything a page's webview needs once, right after it is made (and before
/// its first page has come in: browser.rs makes both in one go).
pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
    apply_settings(wv);
    set_doc_script(wv, wv.label().to_string(), tab_script(browser::with(&app, |b| b.get(id).is_some_and(|t| t.quiet))));
    watch_keys(&app);
    let first = wv.url().map(|u| u.to_string()).unwrap_or_default();
    let _ = wv.with_webview(move |pw| {
        let view = page(&pw);
        PAGES.with(|p| {
            let mut p = p.borrow_mut();
            p.retain(|(v, other)| *other != id && v.load().is_some());
            p.push((Weak::from_retained(&view), id));
        });
        unsafe {
            view.configuration().preferences().setElementFullscreenEnabled(true);
            view.setAllowsMagnification(true); // pinch
            view.setAllowsBackForwardNavigationGestures(true); // two fingers sideways
            if knows(&view, sel!(setInspectable:)) {
                view.setInspectable(true);
            }
        }
        watch_menus(&view, &app);
        seek_scripts(&view, app.clone(), id);
        media_scripts(&view, app.clone(), id);
        guard(&view, &first);
        crate::macext::give_rules(&view);
        let a = app.clone();
        questions(&view, asker(app.clone(), id), Box::new(move || {
            // window.close() in a tab a page opened.
            if id != crate::assistant::ID {
                let a = a.clone();
                std::thread::spawn(move || browser::page_closed(&a, id));
            }
        }));

        // The address whose place an empty page is about to take, and why.
        let lost: Cell<Option<(String, &'static str)>> = Cell::new(None);
        let did = move |view: &WKWebView, what: Did| {
            let (a, url) = (app.clone(), address(view));
            match what {
                // The blocker follows the site before anything of its page is fetched.
                Did::Start => guard(view, &url),
                Did::Come => {
                    frames_left(id);
                    let why = lost.take().filter(|(u, _)| *u == url).map(|(_, why)| why);
                    let b = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if why.is_some() {
                            // The empty page has nothing to wait for: "Try again" can be clicked.
                            browser::update_tab(&b, id, |t| t.loading = false);
                        }
                        browser::page_failed(&b, id, why)
                    });
                    drop(tauri::async_runtime::spawn(async move { browser::page_moved(&a, id, url, false) }))
                }
                Did::Move if url.is_empty() || url.starts_with("about:") => {}
                Did::Move => drop(tauri::async_runtime::spawn(async move { browser::page_moved(&a, id, url, true) })),
                Did::Crash => drop(tauri::async_runtime::spawn(async move { browser::page_crashed(&a, id) })),
                Did::Download(d) => follow(view, d, &a),
                Did::Fail(e) => {
                    if let Some(l) = lost_page(view, e) {
                        eprintln!("tab {id}: no page ({}, {})", l.1, e.code());
                        lost.set(Some(l));
                    } else if !unsafe { view.isLoading() } {
                        tauri::async_runtime::spawn(async move { browser::update_tab(&a, id, |t| t.loading = false) });
                    }
                }
            }
        };
        unsafe {
            let tauris: Option<Retained<AnyObject>> = msg_send![&*view, navigationDelegate];
            let n = main_thread().alloc::<Navigation>().set_ivars(Navigates { tauris: tauris.as_ref().map(Weak::from_retained).unwrap_or_default(), did: Box::new(did), refused: Cell::new(None) });
            let n: Retained<Navigation> = msg_send![super(n), init];
            view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*n)));
            tie(&view, &NAV_KEY, &n);
        }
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
        let view = page(&pw);
        if let Some(over) = unsafe { view.superview() } {
            over.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, None);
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

    #[test]
    fn keys_are_windows_codes() {
        for (c, pad, vk) in [('a', false, 0x41), ('1', false, 0x31), ('3', true, 0x63), ('+', true, 0x6B), ('=', false, 0xBB), (',', false, 0xBC), ('\u{F708}', false, 0x74), ('\u{F701}', true, 0x28), ('\u{19}', false, 0x09)] {
            assert_eq!(vk_of(c, pad), Some(vk), "{c:?}");
        }
        assert_eq!(vk_of('é', false), None);
        use crate::keys::{ALT, CTRL};
        assert_eq!(chord(0x54, NSEventModifierFlags::Command), CTRL);
        assert_eq!(chord(0x41, NSEventModifierFlags::Control), 0);
        assert_eq!(chord(0x09, NSEventModifierFlags::Control), CTRL);
        assert_eq!(mac_engine_key(0x25, ALT), None);
        assert_eq!(mac_engine_key(0xDB, CTRL), Some(EngineKey::Back));
        assert_eq!([18, 25, 29, 24].map(number_key), [Some(0x31), Some(0x39), Some(0x30), None]);
    }

    #[test]
    fn why_a_page_is_lost() {
        let web = |code| reason("NSURLErrorDomain", code, false);
        assert_eq!([-1003, -1009, -1001, -1004, -1202].map(web), [Some("name"), Some("offline"), Some("slow"), Some("refused"), Some("unsafe")]);
        assert_eq!(web(-999), None);
        assert_eq!(reason("NSURLErrorDomain", -1009, true), Some("network"));
        assert_eq!(reason("WebKitErrorDomain", 102, false), None, "a download");
    }

    #[test]
    fn links_for_other_apps() {
        for u in ["https://a.lu/", "HTTP://a.lu", "about:blank", "blob:https://a.lu/1", "data:text/html,x", "chrome-extension://abc/x.html"] {
            assert!(for_the_web(u), "{u}");
        }
        for u in ["mailto:a@b.lu", "tel:123", "zoommtg://zoom.us/join", "spotify:track:1"] {
            assert!(!for_the_web(u), "{u}");
        }
    }
}

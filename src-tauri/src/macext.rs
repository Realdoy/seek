// Chrome extensions on the Mac, through WebKit's own support for them (the one
// Safari uses, open to other apps since macOS 15.4). extensions.rs downloads and
// lists them, as on Windows; here they are given to WebKit, and WebKit is told
// about Seek's tabs. Not every Chrome feature exists in WebKit (side panels and
// native apps don't), so some extensions work only partly.
//
// Nothing here runs until there is an extension: pages without one stay as they
// were. A page can only use extensions if they were on when it was made.
// Private tabs never have them.
//
// STATE is never borrowed while WebKit is called: it calls back into here.

use crate::browser;
use crate::webview2::ExtensionInfo;
use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication};
use objc2_foundation::{NSArray, NSBundle, NSDate, NSError, NSNotFound, NSObjectProtocol, NSOperatingSystemVersion, NSProcessInfo, NSRect, NSRectEdge, NSSet, NSSize, NSString, NSUInteger, NSURL, NSUUID};
use objc2_web_kit::*;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::{null_mut, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, OnceLock};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Runtime, Webview, WebviewBuilder};

const FILE: &str = "extensions-mac.json";
/// The address extensions' own pages have, as in Chrome: some check for it.
const SCHEME: &str = "chrome-extension";

/// What WebView2 remembers by itself on Windows.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    dir: String,
    on: bool,
}

#[derive(Clone, PartialEq)]
struct Seen {
    id: u64,
    url: String,
    title: String,
    loading: bool,
    pinned: bool,
    muted: bool,
    audible: bool,
}

struct State {
    ctl: Retained<WKWebExtensionController>,
    window: Retained<SeekWindow>,
    _follows: Retained<Follows>,
    contexts: HashMap<String, Retained<WKWebExtensionContext>>,
    tabs: HashMap<u64, Retained<SeekTab>>,
    seen: Vec<Seen>,
    active: Option<u64>,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
/// There is a controller: pages made now can use extensions.
static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("extension work off the main thread")
}

/// Something of WebKit's on its way back to the main thread, the only place it is used.
struct Main<T>(T);
// SAFETY: made on the main thread and only opened there again.
unsafe impl<T> Send for Main<T> {}

fn on_main(f: impl FnOnce() + Send + 'static) {
    if let Some(app) = APP.get() {
        let _ = app.run_on_main_thread(f);
    }
}

fn off_main(f: impl FnOnce(&AppHandle) + Send + 'static) {
    if let Some(app) = APP.get().cloned() {
        tauri::async_runtime::spawn_blocking(move || f(&app));
    }
}

fn available() -> bool {
    NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(NSOperatingSystemVersion { majorVersion: 15, minorVersion: 4, patchVersion: 0 })
}

fn saved() -> HashMap<String, Saved> {
    crate::store::load(FILE)
}

// ---------------------------------------------------------------- start

/// At start, before any page is made. The receiver ends when the extensions are in.
pub fn start(app: &AppHandle) -> Option<mpsc::Receiver<()>> {
    let _ = APP.set(app.clone());
    let all = saved();
    if all.is_empty() || !available() {
        return None;
    }
    make();
    let (tx, rx) = mpsc::channel();
    for (id, s) in all.into_iter().filter(|(_, s)| s.on) {
        let tx = tx.clone();
        let name = id.clone();
        load(id, s.dir, Box::new(move |r| {
            if let Err(e) = r {
                eprintln!("extension {name}: {e}");
            }
            drop(tx);
        }));
    }
    Some(rx)
}

/// Last session's page waits for the extensions (an ad blocker, say), but not for long.
pub fn wait(rx: Option<mpsc::Receiver<()>>) {
    let Some(rx) = rx else { return };
    let _ = rx.recv_timeout(Duration::from_secs(4));
}

fn make() {
    if ON.load(Ordering::SeqCst) {
        return;
    }
    let m = main_thread();
    let window: Retained<SeekWindow> = unsafe { msg_send![super(m.alloc::<SeekWindow>().set_ivars(())), init] };
    let follows: Retained<Follows> = unsafe { msg_send![super(m.alloc::<Follows>().set_ivars(())), init] };
    let ctl = unsafe {
        WKWebExtensionMatchPattern::registerCustomURLScheme(&ns(SCHEME), m);
        // Their settings stay with this profile (or test copy).
        let how = match browser::storage_id() {
            Some(id) => WKWebExtensionControllerConfiguration::configurationWithIdentifier(&NSUUID::from_bytes(id), m),
            None => WKWebExtensionControllerConfiguration::defaultConfiguration(m),
        };
        how.setDefaultWebsiteDataStore(Some(&store(None)));
        // Their own pages say they're in Chrome: these were made for it, and some
        // stop when they can't tell which browser it is.
        let pages = how.webViewConfiguration();
        pages.setApplicationNameForUserAgent(Some(&ns("Chrome/146.0.0.0 Safari/537.36")));
        how.setWebViewConfiguration(Some(&pages));
        let ctl = WKWebExtensionController::initWithConfiguration(m.alloc(), &how);
        ctl.setDelegate(Some(ProtocolObject::from_ref(&*follows)));
        ctl
    };
    STATE.with(|s| *s.borrow_mut() = Some(State { ctl: ctl.clone(), window: window.clone(), _follows: follows, contexts: HashMap::new(), tabs: HashMap::new(), seen: vec![], active: None }));
    ON.store(true, Ordering::SeqCst);
    unsafe {
        ctl.didOpenWindow(ProtocolObject::from_ref(&*window));
        ctl.didFocusWindow(Some(ProtocolObject::from_ref(&*window)));
    }
    tabs_changed();
}

fn store(login: Option<[u8; 16]>) -> Retained<WKWebsiteDataStore> {
    let m = main_thread();
    match login.or_else(browser::storage_id) {
        Some(id) => unsafe { WKWebsiteDataStore::dataStoreForIdentifier(&NSUUID::from_bytes(id), m) },
        None => unsafe { WKWebsiteDataStore::defaultDataStore(m) },
    }
}

// ---------------------------------------------------------------- extensions in and out

type Done = Box<dyn FnOnce(Result<String, String>)>;

fn text(e: *mut NSError) -> String {
    // SAFETY: null or alive during the call it came with.
    unsafe { e.as_ref() }.map_or("WebKit didn't take it.".into(), |e| e.localizedDescription().to_string())
}

/// Reads an unpacked extension and starts it. Gives its name.
fn load(id: String, dir: String, done: Done) {
    let url = NSURL::fileURLWithPath_isDirectory(&ns(&dir), true);
    let rest = Cell::new(Some((id, done)));
    let block = RcBlock::new(move |ext: *mut WKWebExtension, e: *mut NSError| {
        let Some((id, done)) = rest.take() else { return };
        // SAFETY: null or alive during this call.
        done(match unsafe { ext.as_ref() } {
            Some(ext) => put_in(&id, ext),
            None => Err(text(e)),
        })
    });
    unsafe { WKWebExtension::extensionWithResourceBaseURL_completionHandler(&url, &block, main_thread()) };
}

fn put_in(id: &str, ext: &WKWebExtension) -> Result<String, String> {
    take_out(id);
    let ctl = state(|s| s.ctl.clone()).ok_or("Extensions aren't on.")?;
    unsafe {
        let c = WKWebExtensionContext::contextForExtension(ext);
        c.setUniqueIdentifier(&ns(id));
        if let Some(base) = NSURL::URLWithString(&ns(&format!("{SCHEME}://{id}"))) {
            c.setBaseURL(&base);
        }
        // You agreed to these when you added it (extensions.rs shows them first).
        for p in ext.requestedPermissions().iter() {
            c.setPermissionStatus_forPermission(WKWebExtensionContextPermissionStatus::GrantedExplicitly, &p);
        }
        for p in ext.allRequestedMatchPatterns().iter() {
            c.setPermissionStatus_forMatchPattern(WKWebExtensionContextPermissionStatus::GrantedExplicitly, &p);
        }
        ctl.loadExtensionContext_error(&c).map_err(|e| e.localizedDescription().to_string())?;
        for e in ext.errors().iter().chain(c.errors().iter()) {
            eprintln!("extension {id}: {}", e.localizedDescription());
        }
        let name = ext.displayName().map(|n| n.to_string()).unwrap_or_default();
        state(|s| s.contexts.insert(id.to_string(), c));
        Ok(name)
    }
}

fn take_out(id: &str) -> Option<Retained<WKWebExtensionContext>> {
    let (ctl, c) = state(|s| (s.ctl.clone(), s.contexts.remove(id)))?;
    let c = c?;
    let _ = unsafe { ctl.unloadExtensionContext_error(&c) };
    // WebKit takes its rules from every tab, by name.
    RULES.with(|r| r.borrow_mut().remove(id));
    let _ = std::fs::remove_file(own_rules().join(format!("ContentRuleList-{id}")));
    Some(c)
}

/// Runs on the main thread and waits for the answer. Off the main thread only.
fn ask_main<T: Send + 'static>(f: impl FnOnce(mpsc::Sender<T>) + Send + 'static) -> Result<T, String> {
    let (tx, rx) = mpsc::channel();
    on_main(move || f(tx));
    rx.recv_timeout(Duration::from_secs(30)).map_err(|_| "WebKit didn't answer.".to_string())
}

pub fn add_extension<R: Runtime>(_: &Webview<R>, dir: String) -> Result<ExtensionInfo, String> {
    if !available() {
        return Err("Extensions need macOS 15.4 or newer.".into());
    }
    let id = std::path::Path::new(&dir).file_name().unwrap_or_default().to_string_lossy().to_string();
    let (of, from) = (id.clone(), dir.clone());
    let name = ask_main(move |tx| {
        make();
        load(of, from, Box::new(move |r| drop(tx.send(r))));
    })??;
    let mut all = saved();
    all.insert(id.clone(), Saved { dir, on: true });
    crate::store::save(FILE, &all);
    Ok(ExtensionInfo { id, name, enabled: true })
}

pub fn list_extensions<R: Runtime>(_: &Webview<R>) -> Result<Vec<ExtensionInfo>, String> {
    // The name comes from extensions.rs' own notes.
    Ok(saved().into_iter().map(|(id, s)| ExtensionInfo { name: id.clone(), id, enabled: s.on }).collect())
}

pub fn remove_extension<R: Runtime>(_: &Webview<R>, id: String) -> Result<(), String> {
    let mut all = saved();
    all.remove(&id);
    crate::store::save(FILE, &all);
    ask_main(move |tx| {
        forget(&id);
        let _ = tx.send(());
    })
}

/// Also what it had stored.
fn forget(id: &str) {
    let (Some(ctl), Some(c)) = (state(|s| s.ctl.clone()), state(|s| s.contexts.get(id).cloned()).flatten()) else { return };
    let (of, ctl2) = (id.to_string(), ctl.clone());
    let block = RcBlock::new(move |r: *mut WKWebExtensionDataRecord| unsafe {
        let kinds = WKWebExtensionController::allExtensionDataTypes(main_thread());
        if let Some(r) = r.as_ref() {
            ctl2.removeDataOfTypes_fromDataRecords_completionHandler(&kinds, &NSArray::from_slice(&[r]), &RcBlock::new(|| ()));
        }
        take_out(&of);
    });
    unsafe { ctl.fetchDataRecordOfTypes_forExtensionContext_completionHandler(&WKWebExtensionController::allExtensionDataTypes(main_thread()), &c, &block) };
}

pub fn enable_extension<R: Runtime>(_: &Webview<R>, id: String, on: bool) -> Result<(), String> {
    let mut all = saved();
    let Some(s) = all.get_mut(&id) else { return Err("Seek doesn't know that extension.".into()) };
    if on {
        let (of, dir) = (id.clone(), s.dir.clone());
        ask_main(move |tx| {
            make();
            load(of, dir, Box::new(move |r| drop(tx.send(r))));
        })??;
    } else {
        ask_main(move |tx| {
            take_out(&id);
            let _ = tx.send(());
        })?;
    }
    s.on = on;
    crate::store::save(FILE, &all);
    Ok(())
}

/// Its button was pressed (WebKit then asks for the popup, below), or its options are wanted.
pub fn open(id: &str, which: &str) -> Result<(), String> {
    let (id, options) = (id.to_string(), which == "options");
    let page = ask_main(move |tx| {
        let Some(c) = state(|s| s.contexts.get(&id).cloned()).flatten() else {
            let _ = tx.send(Err("That extension is off.".to_string()));
            return;
        };
        if options {
            let _ = tx.send(options_page(&c).map(Some).ok_or("This extension has no such page.".into()));
        } else {
            let tab = state(|s| s.active).flatten().and_then(tab_of);
            let _ = tx.send(Ok(None));
            unsafe { c.performActionForTab(tab.as_ref().map(|t| ProtocolObject::from_ref(&**t))) };
        }
    })??;
    if let (Some(url), Some(app)) = (page, APP.get()) {
        browser::open(app, url, false, false);
    }
    Ok(())
}

fn options_page(c: &WKWebExtensionContext) -> Option<String> {
    unsafe { c.optionsPageURL() }?.absoluteString().map(|s| s.to_string())
}

// ---------------------------------------------------------------- pages

/// A page about to be made can use the extensions; one of theirs gets what it needs.
pub fn equip<R: Runtime>(app: &AppHandle<R>, builder: WebviewBuilder<R>, url: &str, login: Option<[u8; 16]>) -> WebviewBuilder<R> {
    if !ON.load(Ordering::SeqCst) {
        return builder;
    }
    let (tx, rx) = mpsc::channel();
    let url = url.to_string();
    let asked = app.run_on_main_thread(move || {
        let _ = tx.send(configuration(&url, login).map(Main));
    });
    match (asked, rx.recv()) {
        (Ok(()), Ok(Some(c))) => builder.with_webview_configuration(c.0),
        _ => builder,
    }
}

fn configuration(url: &str, login: Option<[u8; 16]>) -> Option<Retained<WKWebViewConfiguration>> {
    let m = main_thread();
    unsafe {
        if let Some(rest) = url.strip_prefix(SCHEME).and_then(|r| r.strip_prefix("://")) {
            let id = rest.split(['/', '?', '#']).next().unwrap_or_default();
            let c = state(|s| s.contexts.get(id).cloned()).flatten()?.webViewConfiguration()?;
            // Seek's own scripts are added per page, so not to a list pages share.
            c.setUserContentController(&WKUserContentController::new(m));
            return Some(c);
        }
        let ctl = state(|s| s.ctl.clone())?;
        let c = WKWebViewConfiguration::new(m);
        c.setWebsiteDataStore(&store(login));
        c.setWebExtensionController(Some(&ctl));
        Some(c)
    }
}

// ---------------------------------------------------------------- their blocking rules
//
// An ad blocker's rules are a list WebKit makes from them. Up to macOS 26.7
// WebKit gives it only to the tabs there are at that moment, never to one opened
// later (addUserContentController in its WebExtensionController didn't). So Seek
// gives new tabs the same list, from the file WebKit keeps it in. It has the same
// name, so WebKit's own next version of it takes its place.
// On macOS 26 reading a list waits until WebKit has made the ones it is making: right
// after adding a big ad blocker, new tabs get rules up to a minute later. Until a
// changed list is read, new tabs get the one from before.

struct Rules {
    made: SystemTime,
    /// The newest one read; an older one while `reading`.
    list: Option<Retained<WKContentRuleList>>,
    reading: bool,
    /// Tabs made while the list was being read.
    waiting: Vec<Retained<WKUserContentController>>,
}

thread_local! {
    static RULES: RefCell<HashMap<String, Rules>> = RefCell::default();
}

/// Where WebKit keeps an extension's list.
fn rules_file(id: &str) -> Option<PathBuf> {
    let app = NSBundle::mainBundle().bundleIdentifier().unwrap_or_else(|| NSProcessInfo::processInfo().processName()).to_string();
    let of = browser::storage_id().map_or("Default".into(), |i| NSUUID::from_bytes(i).UUIDString().to_string());
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/WebKit").join(app).join("WebExtensions").join(of).join(id).join("DeclarativeNetRequestContentRuleList.data"))
}

/// A tab was just made. Main thread.
pub fn give_rules(view: &WKWebView) {
    // Private tabs have no extensions, so no rules of theirs.
    if ON.load(Ordering::SeqCst) && unsafe { view.configuration().webExtensionController() }.is_some() {
        read_rules(Some(unsafe { view.configuration().userContentController() }));
    }
}

/// Reads the lists that are new since last time, and gives them to `tab`.
fn read_rules(tab: Option<Retained<WKUserContentController>>) {
    for id in state(|s| s.contexts.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() {
        let Some(file) = rules_file(&id) else { return };
        let Ok(made) = std::fs::metadata(&file).and_then(|m| m.modified()) else { continue };
        let (list, new) = RULES.with(|r| {
            let mut r = r.borrow_mut();
            let k = r.entry(id.clone()).or_insert(Rules { made: SystemTime::UNIX_EPOCH, list: None, reading: false, waiting: vec![] });
            let new = k.made != made;
            if new {
                (k.made, k.reading) = (made, true);
            }
            if k.reading {
                k.waiting.extend(tab.clone());
            }
            (k.list.clone(), new)
        });
        if let (Some(list), Some(tab)) = (list, &tab) {
            unsafe { tab.addContentRuleList(&list) };
        }
        if new {
            read_list(id, &file, made);
        }
    }
}

fn own_rules() -> PathBuf {
    crate::store::path("extension-rules")
}

fn read_list(id: String, file: &std::path::Path, made: SystemTime) {
    // The name WebKit's store looks for. A link: the same file, no second copy.
    let (dir, ours) = (own_rules(), own_rules().join(format!("ContentRuleList-{id}")));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::remove_file(&ours);
    if let Err(e) = std::fs::hard_link(file, &ours).or_else(|_| std::fs::copy(file, &ours).map(|_| ())) {
        eprintln!("extension {id}: its rules: {e}");
        return;
    }
    let name = ns(&id);
    let done = RcBlock::new(move |list: *mut WKContentRuleList, e: *mut NSError| {
        // SAFETY: null or alive during this call.
        let Some(list) = (unsafe { Retained::retain(list) }) else { return eprintln!("extension {id}: its rules: {}", text(e)) };
        let waiting = RULES.with(|r| {
            let mut r = r.borrow_mut();
            // Turned off or changed meanwhile: not these.
            let k = r.get_mut(&id).filter(|k| k.made == made)?;
            (k.list, k.reading) = (Some(list.clone()), false);
            Some(std::mem::take(&mut k.waiting))
        });
        for tab in waiting.unwrap_or_default() {
            unsafe { tab.addContentRuleList(&list) };
        }
    });
    let dir = NSURL::fileURLWithPath(&ns(&dir.to_string_lossy()));
    if let Some(store) = unsafe { WKContentRuleListStore::storeWithURL(Some(&dir), main_thread()) } {
        unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&name), Some(&done)) };
    }
}

// ---------------------------------------------------------------- Seek's tabs, for extensions

/// Something about the tabs changed (browser::changed): extensions hear what.
pub fn tabs_changed() {
    static SOON: AtomicBool = AtomicBool::new(false);
    if ON.load(Ordering::SeqCst) && !SOON.swap(true, Ordering::SeqCst) {
        off_main(|_| {
            on_main(|| {
                SOON.store(false, Ordering::SeqCst);
                tell();
            })
        });
    }
}

fn tell() {
    let Some(app) = APP.get() else { return };
    read_rules(None); // so they're at hand for the next tab
    let (now, active) = browser::with(app, |b| {
        let now: Vec<Seen> = b
            .tabs
            .iter()
            .filter(|t| !t.private)
            .map(|t| Seen { id: t.id, url: if t.is_start() { String::new() } else { t.url.clone() }, title: t.title.clone(), loading: t.loading, pinned: t.pinned, muted: t.muted, audible: t.audible })
            .collect();
        let active = b.active.filter(|a| now.iter().any(|t| t.id == *a));
        (now, active)
    });
    let Some((ctl, old, before)) = state(|s| (s.ctl.clone(), std::mem::replace(&mut s.seen, now.clone()), std::mem::replace(&mut s.active, active))) else { return };
    let was: HashMap<u64, &Seen> = old.iter().map(|t| (t.id, t)).collect();
    for t in &now {
        let Some(tab) = tab_of(t.id) else { continue };
        let tab = ProtocolObject::from_ref(&*tab);
        let Some(o) = was.get(&t.id) else {
            unsafe { ctl.didOpenTab(tab) };
            continue;
        };
        type P = WKWebExtensionTabChangedProperties;
        let mut p = P::None;
        for (changed, what) in [(o.url != t.url, P::URL), (o.title != t.title, P::Title), (o.loading != t.loading, P::Loading), (o.pinned != t.pinned, P::Pinned), (o.muted != t.muted, P::Muted), (o.audible != t.audible, P::PlayingAudio)] {
            if changed {
                p |= what;
            }
        }
        if p != P::None {
            unsafe { ctl.didChangeTabProperties_forTab(p, tab) };
        }
    }
    if let Some(tab) = active.filter(|_| active != before).and_then(tab_of) {
        let last = before.and_then(|b| state(|s| s.tabs.get(&b).cloned()).flatten());
        unsafe { ctl.didActivateTab_previousActiveTab(ProtocolObject::from_ref(&*tab), last.as_ref().map(|t| ProtocolObject::from_ref(&**t))) };
    }
    for t in old.iter().filter(|o| !now.iter().any(|t| t.id == o.id)) {
        if let Some(tab) = state(|s| s.tabs.remove(&t.id)).flatten() {
            unsafe { ctl.didCloseTab_windowIsClosing(ProtocolObject::from_ref(&*tab), false) };
        }
    }
}

/// WebKit knows a tab by its object, so each tab keeps the same one.
fn tab_of(id: u64) -> Option<Retained<SeekTab>> {
    state(|s| {
        s.seen.iter().any(|t| t.id == id).then(|| {
            s.tabs
                .entry(id)
                .or_insert_with(|| {
                    let t = main_thread().alloc::<SeekTab>().set_ivars(id);
                    unsafe { msg_send![super(t), init] }
                })
                .clone()
        })
    })
    .flatten()
}

type Said = DynBlock<dyn Fn(*mut NSError)>;
type TabObject = ProtocolObject<dyn WKWebExtensionTab>;
type WindowObject = ProtocolObject<dyn WKWebExtensionWindow>;

/// A new tab for an extension; `done` gets it, on the main thread.
fn open_tab(url: Option<String>, front: bool, done: impl FnOnce(Option<Retained<SeekTab>>) + 'static) {
    let done = Main(done);
    off_main(move |app| {
        let id = match url {
            Some(u) => browser::open(app, u, !front, false),
            None => {
                browser::open_start(app);
                browser::with(app, |b| b.active)
            }
        };
        on_main(move || {
            let done = done;
            tell(); // so it's there to be given
            (done.0)(id.and_then(tab_of));
        });
    });
}

fn address(url: Option<Retained<NSURL>>) -> Option<String> {
    url.and_then(|u| u.absoluteString()).map(|s| s.to_string())
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekExtensionTab"]
    #[ivars = u64]
    struct SeekTab;

    unsafe impl NSObjectProtocol for SeekTab {}

    #[allow(non_snake_case)]
    unsafe impl WKWebExtensionTab for SeekTab {
        #[unsafe(method_id(windowForWebExtensionContext:))]
        fn window(&self, _c: &WKWebExtensionContext) -> Option<Retained<WindowObject>> {
            state(|s| ProtocolObject::from_retained(s.window.clone()))
        }
        #[unsafe(method(indexInWindowForWebExtensionContext:))]
        fn index(&self, _c: &WKWebExtensionContext) -> NSUInteger {
            state(|s| s.seen.iter().position(|t| t.id == *self.ivars())).flatten().unwrap_or(NSNotFound as NSUInteger)
        }
        #[unsafe(method_id(webViewForWebExtensionContext:))]
        fn web_view(&self, _c: &WKWebExtensionContext) -> Option<Retained<WKWebView>> {
            // Pages from before the first extension have no part in this.
            crate::webview2::view_of(*self.ivars()).filter(|v| unsafe { v.configuration().webExtensionController() }.is_some())
        }
        #[unsafe(method_id(titleForWebExtensionContext:))]
        fn title(&self, _c: &WKWebExtensionContext) -> Option<Retained<NSString>> {
            self.seen(|t| ns(&t.title))
        }
        #[unsafe(method_id(urlForWebExtensionContext:))]
        fn url(&self, _c: &WKWebExtensionContext) -> Option<Retained<NSURL>> {
            self.seen(|t| NSURL::URLWithString(&ns(&t.url))).flatten()
        }
        #[unsafe(method(isPinnedForWebExtensionContext:))]
        fn pinned(&self, _c: &WKWebExtensionContext) -> bool {
            self.seen(|t| t.pinned).unwrap_or_default()
        }
        #[unsafe(method(isMutedForWebExtensionContext:))]
        fn muted(&self, _c: &WKWebExtensionContext) -> bool {
            self.seen(|t| t.muted).unwrap_or_default()
        }
        #[unsafe(method(isPlayingAudioForWebExtensionContext:))]
        fn audible(&self, _c: &WKWebExtensionContext) -> bool {
            self.seen(|t| t.audible).unwrap_or_default()
        }
        #[unsafe(method(isLoadingCompleteForWebExtensionContext:))]
        fn loaded(&self, _c: &WKWebExtensionContext) -> bool {
            self.seen(|t| !t.loading).unwrap_or(true)
        }
        #[unsafe(method(isSelectedForWebExtensionContext:))]
        fn selected(&self, _c: &WKWebExtensionContext) -> bool {
            state(|s| s.active) == Some(Some(*self.ivars()))
        }
        #[unsafe(method(setPinned:forWebExtensionContext:completionHandler:))]
        fn set_pinned(&self, on: bool, _c: &WKWebExtensionContext, done: &Said) {
            if self.seen(|t| t.pinned) == Some(!on) {
                self.act(|app, id| browser::toggle_pin(app, id));
            }
            done.call((null_mut(),));
        }
        #[unsafe(method(setMuted:forWebExtensionContext:completionHandler:))]
        fn set_muted(&self, on: bool, _c: &WKWebExtensionContext, done: &Said) {
            if self.seen(|t| t.muted) == Some(!on) {
                self.act(|app, id| browser::toggle_mute(app, id));
            }
            done.call((null_mut(),));
        }
        #[unsafe(method(loadURL:forWebExtensionContext:completionHandler:))]
        fn load_url(&self, url: &NSURL, _c: &WKWebExtensionContext, done: &Said) {
            let to = address(Some(url.retain())).unwrap_or_default();
            // Its own pages need a page made for them: a new tab.
            if to.starts_with(SCHEME) || crate::webview2::view_of(*self.ivars()).is_none() {
                open_tab(Some(to), true, |_| ());
            } else if !crate::omnibox::is_internal_str(&to) {
                if let Some(v) = crate::webview2::view_of(*self.ivars()) {
                    unsafe { v.loadRequest(&objc2_foundation::NSURLRequest::requestWithURL(url)) };
                }
            }
            done.call((null_mut(),));
        }
        #[unsafe(method(activateForWebExtensionContext:completionHandler:))]
        fn activate(&self, _c: &WKWebExtensionContext, done: &Said) {
            self.act(|app, id| browser::select(app, id));
            done.call((null_mut(),));
        }
        #[unsafe(method(closeForWebExtensionContext:completionHandler:))]
        fn close(&self, _c: &WKWebExtensionContext, done: &Said) {
            self.act(|app, id| browser::close(app, id));
            done.call((null_mut(),));
        }
    }
);

impl SeekTab {
    fn seen<T>(&self, f: impl FnOnce(&Seen) -> T) -> Option<T> {
        state(|s| s.seen.iter().find(|t| t.id == *self.ivars()).map(f)).flatten()
    }
    fn act(&self, f: impl FnOnce(&AppHandle, u64) + Send + 'static) {
        let id = *self.ivars();
        off_main(move |app| f(app, id));
    }
}

// Extensions see one window with all tabs in it, whatever Seek window they're in.
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekExtensionWindow"]
    #[ivars = ()]
    struct SeekWindow;

    unsafe impl NSObjectProtocol for SeekWindow {}

    unsafe impl WKWebExtensionWindow for SeekWindow {
        #[unsafe(method_id(tabsForWebExtensionContext:))]
        fn tabs(&self, _c: &WKWebExtensionContext) -> Retained<NSArray<TabObject>> {
            let ids: Vec<u64> = state(|s| s.seen.iter().map(|t| t.id).collect()).unwrap_or_default();
            let tabs: Vec<Retained<TabObject>> = ids.into_iter().filter_map(tab_of).map(ProtocolObject::from_retained).collect();
            NSArray::from_retained_slice(&tabs)
        }
        #[unsafe(method_id(activeTabForWebExtensionContext:))]
        fn active(&self, _c: &WKWebExtensionContext) -> Option<Retained<TabObject>> {
            state(|s| s.active).flatten().and_then(tab_of).map(ProtocolObject::from_retained)
        }
        #[unsafe(method(windowTypeForWebExtensionContext:))]
        fn kind(&self, _c: &WKWebExtensionContext) -> WKWebExtensionWindowType {
            WKWebExtensionWindowType::Normal
        }
        #[unsafe(method(windowStateForWebExtensionContext:))]
        fn how(&self, _c: &WKWebExtensionContext) -> WKWebExtensionWindowState {
            WKWebExtensionWindowState::Normal
        }
        #[unsafe(method(isPrivateForWebExtensionContext:))]
        fn private(&self, _c: &WKWebExtensionContext) -> bool {
            false
        }
    }
);

// ---------------------------------------------------------------- what extensions ask of Seek

/// It wants more than you agreed to when you added it.
fn allow(c: &WKWebExtensionContext, what: Vec<String>) -> bool {
    let name = unsafe { c.webExtension().displayName() }.map(|n| n.to_string()).unwrap_or("An extension".into());
    let a = NSAlert::new(main_thread());
    a.setMessageText(&ns(&format!("{name} wants to use more")));
    a.setInformativeText(&ns(&what.join("\n")));
    a.addButtonWithTitle(&ns("Allow"));
    a.addButtonWithTitle(&ns("Don't allow"));
    a.runModal() == NSAlertFirstButtonReturn
}

/// Answers a request for more with all of it, or with nothing.
fn decide<T: Message>(c: &WKWebExtensionContext, asked: &NSSet<T>, say: impl Fn(&T) -> String, done: &DynBlock<dyn Fn(NonNull<NSSet<T>>, *mut NSDate)>) {
    let mut what: Vec<String> = asked.iter().map(|x| say(&x)).collect();
    what.sort();
    let given = if what.is_empty() || allow(c, what) { asked.retain() } else { NSSet::new() };
    done.call((NonNull::from(&*given), null_mut()));
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "SeekExtensionFollower"]
    #[ivars = ()]
    struct Follows;

    unsafe impl NSObjectProtocol for Follows {}

    unsafe impl WKWebExtensionControllerDelegate for Follows {
        #[unsafe(method_id(webExtensionController:openWindowsForExtensionContext:))]
        fn windows(&self, _k: &WKWebExtensionController, _c: &WKWebExtensionContext) -> Retained<NSArray<WindowObject>> {
            NSArray::from_retained_slice(&state(|s| ProtocolObject::from_retained(s.window.clone())).into_iter().collect::<Vec<_>>())
        }
        #[unsafe(method_id(webExtensionController:focusedWindowForExtensionContext:))]
        fn front(&self, _k: &WKWebExtensionController, _c: &WKWebExtensionContext) -> Option<Retained<WindowObject>> {
            state(|s| ProtocolObject::from_retained(s.window.clone()))
        }
        #[unsafe(method(webExtensionController:openNewTabUsingConfiguration:forExtensionContext:completionHandler:))]
        fn new_tab(&self, _k: &WKWebExtensionController, how: &WKWebExtensionTabConfiguration, _c: &WKWebExtensionContext, done: &DynBlock<dyn Fn(*mut TabObject, *mut NSError)>) {
            let done = done.copy();
            open_tab(address(unsafe { how.url() }), unsafe { how.shouldBeActive() }, move |t| {
                let t = t.map(ProtocolObject::<dyn WKWebExtensionTab>::from_retained);
                done.call((t.as_ref().map_or(null_mut(), |t| Retained::as_ptr(t) as *mut _), null_mut()));
            });
        }
        // Their windows (a login, say) become a tab.
        #[unsafe(method(webExtensionController:openNewWindowUsingConfiguration:forExtensionContext:completionHandler:))]
        fn new_window(&self, _k: &WKWebExtensionController, how: &WKWebExtensionWindowConfiguration, _c: &WKWebExtensionContext, done: &DynBlock<dyn Fn(*mut WindowObject, *mut NSError)>) {
            let done = done.copy();
            let first = unsafe { how.tabURLs() }.iter().next();
            open_tab(address(first), true, move |_| {
                let w = state(|s| ProtocolObject::<dyn WKWebExtensionWindow>::from_retained(s.window.clone()));
                done.call((w.as_ref().map_or(null_mut(), |w| Retained::as_ptr(w) as *mut _), null_mut()));
            });
        }
        #[unsafe(method(webExtensionController:openOptionsPageForExtensionContext:completionHandler:))]
        fn options(&self, _k: &WKWebExtensionController, c: &WKWebExtensionContext, done: &Said) {
            if let Some(url) = options_page(c) {
                open_tab(Some(url), true, |_| ());
            }
            done.call((null_mut(),));
        }
        #[unsafe(method(webExtensionController:promptForPermissions:inTab:forExtensionContext:completionHandler:))]
        fn more(&self, _k: &WKWebExtensionController, asked: &NSSet<WKWebExtensionPermission>, _t: Option<&TabObject>, c: &WKWebExtensionContext, done: &DynBlock<dyn Fn(NonNull<NSSet<WKWebExtensionPermission>>, *mut NSDate)>) {
            decide(c, asked, |p| crate::extensions::access(&serde_json::json!({ "permissions": [p.to_string()] })).pop().unwrap_or(p.to_string()), done);
        }
        // Not a question from the extension (that is the one below): WebKit asks this when it
        // only lists its tabs and one is on a site it has no access to. As in Chrome: no
        // access, no question. The tab is in its list, without address and title.
        #[unsafe(method(webExtensionController:promptForPermissionToAccessURLs:inTab:forExtensionContext:completionHandler:))]
        fn more_pages(&self, _k: &WKWebExtensionController, _asked: &NSSet<NSURL>, _t: Option<&TabObject>, _c: &WKWebExtensionContext, done: &DynBlock<dyn Fn(NonNull<NSSet<NSURL>>, *mut NSDate)>) {
            done.call((NonNull::from(&*NSSet::new()), null_mut()));
        }
        #[unsafe(method(webExtensionController:promptForPermissionMatchPatterns:inTab:forExtensionContext:completionHandler:))]
        fn more_sites(&self, _k: &WKWebExtensionController, asked: &NSSet<WKWebExtensionMatchPattern>, _t: Option<&TabObject>, c: &WKWebExtensionContext, done: &DynBlock<dyn Fn(NonNull<NSSet<WKWebExtensionMatchPattern>>, *mut NSDate)>) {
            decide(c, asked, |p| format!("Read and change pages on {}", unsafe { p.string() }), done);
        }
        // Its popup, where the pointer is: at the button you just clicked.
        #[unsafe(method(webExtensionController:presentPopupForAction:forExtensionContext:completionHandler:))]
        fn popup(&self, _k: &WKWebExtensionController, action: &WKWebExtensionAction, _c: &WKWebExtensionContext, done: &Said) {
            let app = NSApplication::sharedApplication(main_thread());
            let window = app.keyWindow().or_else(|| app.mainWindow());
            if let (Some(pop), Some(window)) = (unsafe { action.popupPopover() }, window) {
                if let Some(over) = window.contentView() {
                    let mut at = over.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
                    let size = over.bounds().size;
                    (at.x, at.y) = (at.x.clamp(1.0, size.width - 2.0), at.y.clamp(1.0, size.height - 2.0));
                    pop.showRelativeToRect_ofView_preferredEdge(NSRect::new(at, NSSize::new(1.0, 1.0)), &over, NSRectEdge::MaxX);
                }
            }
            done.call((null_mut(),));
        }
    }
);

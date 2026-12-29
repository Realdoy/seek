// What a website puts in your way, asked by Seek instead of the engine in
// Edge's look (Windows; ui/boxes.js draws it):
// - its messages and questions: alert, confirm, prompt, "leave this page?"
// - the name and password a server wants (a router, a test site)
// - opening another app ("zoommtg:")
// Each is held here until you answer, or its page goes. Popup windows have no
// interface to ask in and keep the engine's own.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime, Webview};
use webview2_com::{take_pwstr, BasicAuthenticationRequestedEventHandler, LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*, ScriptDialogOpeningEventHandler};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

use crate::browser;

enum Held {
    /// The page stands still until this is let go.
    Dialog(ICoreWebView2ScriptDialogOpeningEventArgs, ICoreWebView2Deferral),
    Login(ICoreWebView2BasicAuthenticationRequestedEventArgs, ICoreWebView2Deferral),
    /// Already turned down for the engine; Seek opens it itself.
    App { url: String, scheme: String, origin: String },
}

struct Waiting {
    id: u64,
    tab: u64,
    held: Held,
}

/// What a page has shown since it was opened.
#[derive(Default)]
struct Shown {
    messages: u32,
    /// "No more messages from this page"
    quiet: bool,
}

thread_local! {
    static WAITING: RefCell<Vec<Waiting>> = const { RefCell::new(Vec::new()) };
    static SHOWN: RefCell<HashMap<u64, Shown>> = RefCell::default();
    /// The server each tab last gave a name and password to, and when. If it asks
    /// again right away they were wrong. (Not part of Shown: the engine puts an
    /// empty page there with every question.)
    static LOGINS: RefCell<HashMap<u64, (String, Instant)>> = RefCell::default();
}
static ANY: AtomicBool = AtomicBool::new(false);
/// Tabs whose page stands still.
static STILL: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

/// Does this tab's page wait for an answer to its message? Then it can't draw,
/// run a script or be photographed the usual way.
pub fn stands_still(tab: u64) -> bool {
    STILL.lock().unwrap().as_ref().is_some_and(|s| s.contains(&tab))
}

fn note() {
    let still = WAITING.with(|w| {
        let w = w.borrow();
        ANY.store(!w.is_empty(), Ordering::SeqCst);
        w.iter().filter(|x| matches!(x.held, Held::Dialog(..))).map(|x| x.tab).collect()
    });
    *STILL.lock().unwrap() = Some(still);
}

fn read(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() && !p.is_null() { take_pwstr(p) } else { String::new() }
}

fn short(s: String, most: usize) -> String {
    if s.chars().count() > most { s.chars().take(most).chain(['\u{2026}']).collect() } else { s }
}

/// "example.com", with the port when it isn't the usual one; "" for a page
/// without an address of its own.
fn site(url: &str) -> String {
    let origin = crate::permissions::origin_of(url).unwrap_or_default();
    ["https://", "http://"].iter().find_map(|p| origin.strip_prefix(p)).unwrap_or("").to_string()
}

fn ask<R: Runtime>(app: &AppHandle<R>, tab: u64, held: Held, mut what: serde_json::Value) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::SeqCst);
    what["id"] = id.into();
    what["tab"] = tab.into();
    WAITING.with(|w| w.borrow_mut().push(Waiting { id, tab, held }));
    note();
    browser::emit_tab(app, tab, "box", what);
}

// ---------------------------------------------------------------- opening another app

/// Never handed to Windows, whoever asks: they open files or run things.
const NEVER: &[&str] = &[
    "file", "javascript", "data", "vbscript", "about", "blob", "view-source", "shell", "res", "ms-help", "hcp", "disk", "disks", "afp", "nntp", "ie.http", "mk", "search", "search-ms",
    "ms-msdt", "ms-officecmd", "ms-appinstaller", "ms-cxh", "ms-cxh-full", "vnd.ms.radio", "chrome", "edge", "tauri", "ipc", "asset", "chrome-extension", "ws", "wss",
];

/// The part before the ":", in small letters; None if it isn't one, or never opens.
fn scheme_of(url: &str) -> Option<String> {
    let s = url.split_once(':')?.0.to_ascii_lowercase();
    let good = s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    (good && s.len() <= 64 && !NEVER.contains(&s.as_str())).then_some(s)
}

/// Nothing in it can end the address and begin another word of a command line.
fn safe(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for b in url.bytes() {
        match b {
            b'"' | b'\'' | b'`' | b'<' | b'>' | b'\\' | b'^' | b'{' | b'}' | b'|' => out.push_str(&format!("%{b:02X}")),
            0x21..=0x7E => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The name of the app Windows opens these with.
fn app_for(scheme: &str) -> Option<String> {
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_IS_PROTOCOL, ASSOCF_NOTRUNCATE, ASSOCSTR_FRIENDLYAPPNAME};
    let mut buf = [0u16; 260];
    let mut n = buf.len() as u32;
    let got = unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL | ASSOCF_NOTRUNCATE, ASSOCSTR_FRIENDLYAPPNAME, &HSTRING::from(scheme), None, Some(PWSTR(buf.as_mut_ptr())), &mut n) };
    let name = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]);
    (got.is_ok() && !name.trim().is_empty()).then(|| short(name.trim().to_string(), 60))
}

fn launch(url: &str) {
    let url = safe(url);
    // Not here: Windows may take its time, or ask something itself.
    std::thread::spawn(move || browser::shell_open(&url));
}

fn wants_app<R: Runtime>(app: &AppHandle<R>, tab: u64, c: &ICoreWebView2, args: &ICoreWebView2LaunchingExternalUriSchemeEventArgs) -> windows::core::Result<()> {
    let url = read(|p| unsafe { args.Uri(p) });
    let mut yours = BOOL(0);
    unsafe {
        args.IsUserInitiated(&mut yours)?;
        args.SetCancel(true)?;
    }
    eprintln!("BOXES app {url} yours {}", yours.as_bool());
    let Some(scheme) = scheme_of(&url).filter(|_| url.len() <= 8000) else { return Ok(()) };
    // From the address bar there is no page that asks.
    let mut origin = read(|p| unsafe { args.InitiatingOrigin(p) });
    if !origin.contains("://") {
        origin = String::new();
    }
    let name = app_for(&scheme);
    let (space, private) = browser::logins_of(app, tab);
    let kind = format!("open:{scheme}");
    let p = crate::permissions::Pending { origin: origin.clone(), kind, space, private, tab };
    let known = crate::permissions::check(&p);
    if yours.as_bool() && name.is_some() && (known == Some(true) || scheme == "mailto") {
        launch(&url);
        leave_empty(app, tab, c);
        return Ok(());
    }
    // One at a time, or a page could stack them up; and nothing you didn't ask
    // for about an app that isn't there.
    let busy = WAITING.with(|w| w.borrow().iter().any(|x| x.tab == tab && matches!(x.held, Held::App { .. })));
    if known == Some(false) || busy || (name.is_none() && !yours.as_bool()) {
        return Ok(());
    }
    let keep = !private && origin.starts_with("https://");
    let what = serde_json::json!({ "kind": "app", "host": site(&origin), "scheme": scheme, "app": name, "keep": keep });
    ask(app, tab, Held::App { url, scheme, origin }, what);
    Ok(())
}

/// A tab that was opened only for the other app: nothing to stay for.
fn leave_empty<R: Runtime>(app: &AppHandle<R>, tab: u64, c: &ICoreWebView2) {
    let mut back = BOOL(0);
    let _ = unsafe { c.CanGoBack(&mut back) };
    if !back.as_bool() && matches!(read(|p| unsafe { c.Source(p) }).as_str(), "" | "about:blank") {
        let app = app.clone();
        std::thread::spawn(move || browser::page_closed(&app, tab));
    }
}

// ---------------------------------------------------------------- listening

/// Once per tab (webview2::prepare).
pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, tab: u64) {
    let _ = wv.with_webview(move |pw| {
        let Ok(c) = (unsafe { pw.controller().CoreWebView2() }) else { return };
        let mut token = 0i64;
        let app1 = app.clone();
        let says = ScriptDialogOpeningEventHandler::create(Box::new(move |_, args| args.map_or(Ok(()), |a| page_says(&app1, tab, &a))));
        unsafe {
            if c.add_ScriptDialogOpening(&says, &mut token).is_ok() {
                let _ = c.Settings().and_then(|s| s.SetAreDefaultScriptDialogsEnabled(false));
            }
            if let Ok(c10) = c.cast::<ICoreWebView2_10>() {
                let app = app.clone();
                let login = BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, args| args.map_or(Ok(()), |a| wants_login(&app, tab, &a))));
                let _ = c10.add_BasicAuthenticationRequested(&login, &mut token);
            }
            if let Ok(c18) = c.cast::<ICoreWebView2_18>() {
                let other = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |c, args| match (c, args) {
                    (Some(c), Some(a)) => wants_app(&app, tab, &c, &a),
                    _ => Ok(()),
                }));
                let _ = c18.add_LaunchingExternalUriScheme(&other, &mut token);
            }
        }
    });
}

fn page_says<R: Runtime>(app: &AppHandle<R>, tab: u64, args: &ICoreWebView2ScriptDialogOpeningEventArgs) -> windows::core::Result<()> {
    let mut kind = COREWEBVIEW2_SCRIPT_DIALOG_KIND::default();
    unsafe { args.Kind(&mut kind)? };
    let name = match kind {
        COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => "confirm",
        COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => "prompt",
        COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => "leave",
        _ => "alert",
    };
    let mut more = false;
    if name != "leave" {
        let quiet = SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            let s = s.entry(tab).or_default();
            s.messages += 1;
            more = s.messages > 1;
            s.quiet
        });
        if quiet {
            return Ok(()); // as if you had pressed Cancel
        }
    }
    let host = site(&read(|p| unsafe { args.Uri(p) }));
    let text = short(read(|p| unsafe { args.Message(p) }), 4000);
    let value = read(|p| unsafe { args.DefaultText(p) });
    let deferral = unsafe { args.GetDeferral()? };
    ask(app, tab, Held::Dialog(args.clone(), deferral), serde_json::json!({ "kind": name, "host": host, "text": text, "value": value, "more": more }));
    Ok(())
}

fn wants_login<R: Runtime>(app: &AppHandle<R>, tab: u64, args: &ICoreWebView2BasicAuthenticationRequestedEventArgs) -> windows::core::Result<()> {
    let url = read(|p| unsafe { args.Uri(p) });
    let host = site(&url);
    let again = LOGINS.with(|l| l.borrow().get(&tab).is_some_and(|(h, at)| *h == host && at.elapsed() < Duration::from_secs(30)));
    let deferral = unsafe { args.GetDeferral()? };
    let what = serde_json::json!({ "kind": "login", "host": host, "secure": url.starts_with("https://"), "again": again });
    ask(app, tab, Held::Login(args.clone(), deferral), what);
    Ok(())
}

// ---------------------------------------------------------------- answers

/// The keyboard goes to the interface, where the question is.
pub fn opened<R: Runtime>(app: &AppHandle<R>, tab: u64) {
    let win = browser::with(app, |b| b.get(tab).map(|t| t.win().to_string()));
    if let Some(ui) = win.and_then(|w| app.get_webview(&browser::ui_of(&w))) {
        let _ = ui.set_focus();
    }
}

pub fn answer<R: Runtime>(app: &AppHandle<R>, id: u64, yes: bool, values: Vec<String>, tick: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = WAITING.with(|w| {
            let mut w = w.borrow_mut();
            w.iter().position(|x| x.id == id).map(|i| w.remove(i))
        }) else { return };
        note();
        let tab = w.tab;
        let value = |n: usize| HSTRING::from(values.get(n).map_or("", |s| s.as_str()));
        match w.held {
            Held::Dialog(args, deferral) => unsafe {
                if tick {
                    SHOWN.with(|s| s.borrow_mut().entry(tab).or_default().quiet = true);
                }
                if yes {
                    let _ = args.SetResultText(&value(0));
                    let _ = args.Accept();
                }
                let _ = deferral.Complete();
            },
            Held::Login(args, deferral) => unsafe {
                if yes {
                    let host = site(&read(|p| args.Uri(p)));
                    LOGINS.with(|l| l.borrow_mut().insert(tab, (host, Instant::now())));
                    if let Ok(r) = args.Response() {
                        let _ = r.SetUserName(&value(0));
                        let _ = r.SetPassword(&value(1));
                    }
                } else {
                    let _ = args.SetCancel(true);
                }
                let _ = deferral.Complete();
            },
            Held::App { url, scheme, origin } => {
                if yes && app_for(&scheme).is_some() {
                    let (space, private) = browser::logins_of(&handle, tab);
                    if tick && !private && origin.starts_with("https://") {
                        crate::permissions::set_site(&space, &origin, &format!("open:{scheme}"), "allow");
                    }
                    launch(&url);
                }
                let app = handle.clone();
                if let Some(wv) = handle.get_webview(&crate::tab::label(tab)) {
                    let _ = wv.with_webview(move |pw| {
                        if let Ok(c) = unsafe { pw.controller().CoreWebView2() } {
                            leave_empty(&app, tab, &c);
                        }
                    });
                }
            }
        }
    });
}

/// Takes away what waits for pages that are gone, unanswered.
fn drop_where(w: impl Fn(&Waiting) -> bool) -> Vec<u64> {
    let gone: Vec<Waiting> = WAITING.with(|l| {
        let mut l = l.borrow_mut();
        let (gone, stay) = std::mem::take(&mut *l).into_iter().partition(|x| w(x));
        *l = stay;
        gone
    });
    note();
    gone.into_iter()
        .map(|x| {
            unsafe {
                match x.held {
                    Held::Dialog(_, d) => drop(d.Complete()),
                    Held::Login(a, d) => {
                        let _ = a.SetCancel(true);
                        drop(d.Complete());
                    }
                    Held::App { .. } => {}
                }
            }
            x.id
        })
        .collect()
}

fn tell<R: Runtime>(app: &AppHandle<R>, ids: Vec<u64>) {
    if !ids.is_empty() {
        browser::emit_all(app, "boxes-gone", serde_json::json!({ "ids": ids }));
    }
}

/// A tab shows another page.
pub fn left<R: Runtime>(app: &AppHandle<R>, tab: u64) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        SHOWN.with(|s| s.borrow_mut().remove(&tab));
        if ANY.load(Ordering::SeqCst) {
            tell(&handle, drop_where(|w| w.tab == tab));
        }
    });
}

/// Tabs changed: what belonged to closed or sleeping ones goes.
pub fn keep<R: Runtime>(app: &AppHandle<R>) {
    if !ANY.load(Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let gone = drop_where(|w| handle.get_webview(&crate::tab::label(w.tab)).is_none());
        tell(&handle, gone);
    });
}

// ---------------------------------------------------------------- the page behind the question

/// A page that waits for its message can't be photographed the usual way
/// (browser::cover): this is what Windows has of it on the screen, as an address
/// for an <img>. Call on the main thread.
pub fn picture<R: Runtime>(wv: &Webview<R>) -> Option<String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let (at, size) = (wv.position().ok()?, wv.size().ok()?);
    let hwnd = HWND(wv.window().hwnd().ok()?.0 as _);
    let mut r = RECT::default();
    unsafe { GetClientRect(hwnd, &mut r).ok()? };
    let (x, y) = (at.x.max(0), at.y.max(0));
    let (w, h) = ((size.width as i32).min(r.right - x), (size.height as i32).min(r.bottom - y));
    if w < 50 || h < 50 {
        return None;
    }
    // Under the shade of a question half the size is enough for a big window.
    let by = if w > 1600 { 2 } else { 1 };
    let (sw, sh) = (w / by, h / by);
    let row = ((sw * 3 + 3) / 4 * 4) as usize;
    let head = BITMAPINFOHEADER { biSize: 40, biWidth: sw, biHeight: sh, biPlanes: 1, biBitCount: 24, biSizeImage: (row * sh as usize) as u32, ..Default::default() };
    let mut file = Vec::with_capacity(54 + row * sh as usize);
    unsafe {
        let screen = GetDC(None);
        let (all, small) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let (all_bmp, small_bmp) = (CreateCompatibleBitmap(screen, r.right, r.bottom), CreateCompatibleBitmap(screen, sw, sh));
        let (old1, old2) = (SelectObject(all, all_bmp.into()), SelectObject(small, small_bmp.into()));
        // 1: without the frame, 2: also what the graphics card draws.
        let ok = PrintWindow(hwnd, all, PRINT_WINDOW_FLAGS(3)).as_bool() && {
            SetStretchBltMode(small, HALFTONE);
            StretchBlt(small, 0, 0, sw, sh, Some(all), x, y, sw * by, sh * by, SRCCOPY).as_bool()
        };
        SelectObject(all, old1);
        SelectObject(small, old2);
        if ok {
            let mut bits = vec![0u8; row * sh as usize];
            let mut info = BITMAPINFO { bmiHeader: head, ..Default::default() };
            if GetDIBits(screen, small_bmp, 0, sh as u32, Some(bits.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) == sh {
                file.extend_from_slice(b"BM");
                file.extend_from_slice(&(54 + bits.len() as u32).to_le_bytes());
                file.extend_from_slice(&[0; 4]);
                file.extend_from_slice(&54u32.to_le_bytes());
                file.extend_from_slice(std::slice::from_raw_parts((&head as *const BITMAPINFOHEADER).cast::<u8>(), 40));
                file.extend_from_slice(&bits);
            }
        }
        let _ = (DeleteObject(all_bmp.into()), DeleteObject(small_bmp.into()), DeleteDC(all), DeleteDC(small));
        ReleaseDC(None, screen);
    }
    // One colour all over: Windows had nothing to give.
    let blank = file.len() < 60 || file[54..].chunks_exact(3).step_by(97).all(|p| p == &file[54..57]);
    (!blank).then(|| format!("data:image/bmp;base64,{}", crate::music::base64(&file, false)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn apps() {
        assert_eq!(super::scheme_of("zoommtg://zoom.us/join?x=1").as_deref(), Some("zoommtg"));
        assert_eq!(super::scheme_of("MailTo:a@b.lu").as_deref(), Some("mailto"));
        for u in ["file:///C:/x.exe", "search-ms:query=x", "ms-msdt:/id", "JavaScript:1", "no scheme", ":x", "a b:c", "1x:y"] {
            assert_eq!(super::scheme_of(u), None, "{u}");
        }
        assert_eq!(super::safe("app://x/a b\" --run \u{e9}'\\%20"), "app://x/a%20b%22%20--run%20%C3%A9%27%5C%20");
    }

    #[test]
    fn sites() {
        assert_eq!(super::site("https://example.com/a?b"), "example.com");
        assert_eq!(super::site("http://192.168.1.1:8080/"), "192.168.1.1:8080");
        assert_eq!(super::site("about:blank"), "");
        assert_eq!(super::site("data:text/html,x"), "");
    }
}

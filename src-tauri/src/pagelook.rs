// The parts of a page that WebView2 draws itself and that look like Edge, in
// Seek's look instead (Windows only; WebKit has none of these):
// - the right-click menu: scripts/pagemenu.js draws the engine's own list
// - where a link goes: scripts/linkpill.js instead of the grey status box
// - "can't reach this page": the interface's card over the engine's page
// - Ctrl+F: scripts/findkey.js opens scripts/find.js
// Whenever one of them can't work (a PDF, a page without scripts), the
// engine's own shows as before.

use std::{cell::Cell, rc::Rc};
use tauri::{AppHandle, Manager, Runtime, Webview};
use crate::browser;
use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler, ContextMenuRequestedEventHandler, ExecuteScriptCompletedHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, StatusBarTextChangedEventHandler};
use windows::core::{Interface, BOOL, HSTRING, PWSTR};

const MENU_JS: &str = include_str!("../scripts/pagemenu.js");
const PILL_JS: &str = include_str!("../scripts/linkpill.js");

/// Entries that are Edge's services, not the page's.
const EDGE_ONLY: &[&str] = &["share", "webCapture", "webSelect", "createQrCode"];

fn read(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() && !p.is_null() { take_pwstr(p) } else { String::new() }
}

// ---------------------------------------------------------------- the right-click menu

/// "Copy &link" -> "Copy link": the underlined letters of Windows menus.
fn plain(label: &str) -> String {
    let mut out = String::new();
    let mut it = label.chars();
    while let Some(c) = it.next() {
        match c {
            '&' => out.extend(it.next()),
            c => out.push(c),
        }
    }
    out
}

/// "Open link in new window" is a tab in Seek (browser::open_from_link). The
/// engine's words are in Windows' language; one not known here stays as it is.
fn in_tab(label: &str) -> String {
    label.replace("new window", "new tab").replace("neuem Fenster", "neuem Tab").replace("une nouvelle fenêtre", "un nouvel onglet")
}

fn items(list: &ICoreWebView2ContextMenuItemCollection) -> windows::core::Result<Vec<serde_json::Value>> {
    let mut out = vec![];
    let mut n = 0u32;
    unsafe { list.Count(&mut n)? };
    for i in 0..n {
        let it = unsafe { list.GetValueAtIndex(i)? };
        let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
        unsafe { it.Kind(&mut kind)? };
        if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR {
            out.push(serde_json::json!({ "line": true }));
            continue;
        }
        let name = read(|p| unsafe { it.Name(p) });
        if EDGE_ONLY.contains(&name.as_str()) {
            continue;
        }
        let (mut id, mut on, mut checked) = (0i32, BOOL(0), BOOL(0));
        unsafe {
            it.CommandId(&mut id)?;
            it.IsEnabled(&mut on)?;
            it.IsChecked(&mut checked)?;
        }
        let mut label = plain(&read(|p| unsafe { it.Label(p) }));
        // Edge's password import has no name to go by (Seek keeps passwords itself).
        if ["Import passwords", "Kennwörter importieren"].iter().any(|l| label.starts_with(l)) {
            continue;
        }
        if name == "openLinkInNewWindow" {
            label = in_tab(&label);
        }
        let mut v = serde_json::json!({
            "id": id, "name": name, "label": label, "on": on.as_bool(), "checked": checked.as_bool(),
            "key": read(|p| unsafe { it.ShortcutKeyDescription(p) }),
        });
        // Seek's own entries (webview2::page_menu) have no name to go by.
        if label.starts_with("Ask AI") {
            v["icon"] = "sparkle".into();
        } else if label.contains("VirusTotal") {
            v["icon"] = "shield".into();
        }
        if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU {
            let kids = items(&unsafe { it.Children()? })?;
            // "More tools" on a link holds only Edge's entries: nothing left to open.
            if kids.iter().all(|k| k["line"] == true) {
                continue;
            }
            v["items"] = kids.into();
        }
        out.push(v);
    }
    Ok(out)
}

type Then = Box<dyn FnOnce(Option<serde_json::Value>)>;

/// One DevTools call; `then` gets its answer on the main thread (None: it failed).
fn call(c: &ICoreWebView2, method: &str, params: serde_json::Value, then: Then) {
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, json| {
        then(res.ok().and_then(|_| serde_json::from_str(&json).ok()));
        Ok(())
    }));
    // On an error the handler is dropped, and with it what `then` holds.
    let _ = unsafe { c.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params.to_string()), &handler) };
}

/// The menu's answer to give back: completing the deferral is what ends the
/// right click, so it happens on every way out, also when this is dropped.
struct Open {
    args: ICoreWebView2ContextMenuRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { self.deferral.Complete() };
    }
}

/// Draws a page's right-click menu in Seek's look. Call it last in the
/// ContextMenuRequested handler: it shows whatever `args.MenuItems` holds by
/// then, Seek's own entries too, and picks through `SetSelectedCommandId`, so
/// their CustomItemSelected handlers run as usual.
pub fn menu<R: Runtime>(app: &AppHandle<R>, id: u64, c: &ICoreWebView2, zoom: f64, args: &ICoreWebView2ContextMenuRequestedEventArgs) -> windows::core::Result<()> {
    let list = items(&unsafe { args.MenuItems()? })?;
    show_menu(app, id, c, zoom, args, list)
}

fn show_menu<R: Runtime>(app: &AppHandle<R>, id: u64, c: &ICoreWebView2, zoom: f64, args: &ICoreWebView2ContextMenuRequestedEventArgs, list: Vec<serde_json::Value>) -> windows::core::Result<()> {
    // "Print" opens Seek's own print window, in a tab.
    let print = list.iter().find(|i| i["name"] == "print").and_then(|i| i["id"].as_i64()).filter(|_| browser::with(app, |b| b.active == Some(id)));
    let app2 = app.clone();
    let mut at = windows::Win32::Foundation::POINT::default();
    unsafe { args.Location(&mut at)? };
    let s = crate::settings::get();
    let own = crate::browser::with(app, |b| b.get(id).map(|t| t.space).and_then(|sp| b.spaces.iter().find(|x| x.id == sp)).map(|x| x.color.clone()));
    let accent = own.filter(|c| s.accent_mode != "one" && !c.is_empty()).unwrap_or(s.accent);
    let data = serde_json::json!({ "items": list, "x": at.x, "y": at.y, "zoom": zoom, "accent": accent, "square": s.corners == "square" });
    let open = Open { args: args.clone(), deferral: unsafe { args.GetDeferral()? } };
    let c = c.clone();
    let c1 = c.clone();
    call(&c1, "Page.getFrameTree", serde_json::json!({}), Box::new(move |v| {
        let Some(frame) = v.and_then(|v| v["frameTree"]["frame"]["id"].as_str().map(String::from)) else { return };
        let c2 = c.clone();
        call(&c2, "Page.createIsolatedWorld", serde_json::json!({ "frameId": frame, "worldName": "seek-menu" }), Box::new(move |v| {
            let Some(world) = v.and_then(|v| v["executionContextId"].as_i64()) else { return };
            let show = serde_json::json!({ "contextId": world, "returnByValue": true, "expression": format!("({})({data})", MENU_JS.trim_end()) });
            let c3 = c.clone();
            call(&c3, "Runtime.evaluate", show, Box::new(move |v| {
                if v.map_or(true, |v| v["result"]["value"] != "ok") {
                    return; // not here: the engine shows its own menu
                }
                let _ = unsafe { open.args.SetHandled(true) };
                let wait = serde_json::json!({ "contextId": world, "returnByValue": true, "awaitPromise": true, "expression": "globalThis.__seekMenu" });
                call(&c, "Runtime.evaluate", wait, Box::new(move |v| {
                    if let Some(cmd) = v.and_then(|v| v["result"]["value"].as_i64()).filter(|n| *n >= 0) {
                        if Some(cmd) == print {
                            browser::emit_tab(&app2, id, "print", ());
                            return;
                        }
                        let _ = unsafe { open.args.SetSelectedCommandId(cmd as i32) };
                    }
                }));
            }));
        }));
    }));
    Ok(())
}

// ---------------------------------------------------------------- links and pages that don't open

/// Why a page didn't open, for the card; None: the engine's own page stays
/// ("cert" has the warning on the card too, and the engine's page with the way on
/// is one press away: commands::show_engine_page).
/// UNKNOWN and UNEXPECTED_ERROR stay the engine's: SmartScreen's red page may be one.
fn reason(e: COREWEBVIEW2_WEB_ERROR_STATUS) -> Option<&'static str> {
    Some(match e {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "name",
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "offline",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "slow",
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "refused",
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => "cert",
        COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => "loop",
        COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE => "odd",
        _ => return None,
    })
}

/// A server that answers "404" with an empty page: the engine draws one.
fn empty_answer(status: i32) -> Option<&'static str> {
    Some(match status {
        404 | 410 => "missing",
        401 | 403 => "denied",
        400..=499 => "odd",
        500..=599 => "broken",
        _ => return None,
    })
}

/// Whether a page is lost. A link that turns out to be a download "fails" with
/// the same error as a site that refuses, but its page is still there: so a
/// failure counts only with an error page, whichever of the two comes first.
#[derive(Default)]
struct Lost {
    error_page: Cell<bool>,
    why: Cell<Option<&'static str>>,
}

impl Lost {
    /// The engine shows another page. Some: tell the browser this.
    fn page(&self, error: bool) -> Option<Option<&'static str>> {
        self.error_page.set(error);
        let why = self.why.take();
        if error { why.map(Some) } else { Some(None) }
    }

    /// Going to a page ended, with `why` it failed.
    fn ended(&self, why: Option<&'static str>) -> Option<Option<&'static str>> {
        if why.is_none() || self.error_page.get() {
            self.why.set(None);
            return Some(why);
        }
        self.why.set(why);
        None
    }
}

/// Where a link goes, in Seek's look.
unsafe fn link_address(c: &ICoreWebView2) {
    let Ok(c12) = c.cast::<ICoreWebView2_12>() else { return };
    let mut token = 0i64;
    let handler = StatusBarTextChangedEventHandler::create(Box::new(move |sender, _| {
        let Some(c) = sender else { return Ok(()) };
        let text: String = read(|p| c.cast::<ICoreWebView2_12>()?.StatusBarText(p)).chars().take(400).collect();
        let none = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
        c.ExecuteScript(&HSTRING::from(format!("({})({});", PILL_JS.trim_end(), serde_json::Value::from(text))), &none)
    }));
    if c12.add_StatusBarTextChanged(&handler, &mut token).is_ok() {
        let _ = c.Settings().and_then(|s| s.SetIsStatusBarEnabled(false));
    }
}

/// Windows without tabs (a site's popup, an extension's): the menu and the link address.
pub fn window<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    let app = w.app_handle().clone();
    let _ = w.with_webview(move |pw| {
        let ctl = pw.controller();
        let Ok(c) = (unsafe { ctl.CoreWebView2() }) else { return };
        unsafe { link_address(&c) };
        on_menu(&c, move |c, args| {
            let mut zoom = 1.0f64;
            let _ = unsafe { ctl.ZoomFactor(&mut zoom) };
            menu(&app, 0, c, zoom, args)
        });
    });
}

/// Seek's own interface: only what a text box needs, elsewhere no menu.
pub fn interface<R: Runtime>(wv: &Webview<R>) {
    let app = wv.app_handle().clone();
    let _ = wv.with_webview(move |pw| {
        let Ok(c) = (unsafe { pw.controller().CoreWebView2() }) else { return };
        let _ = unsafe { c.Settings().and_then(|s| s.SetIsStatusBarEnabled(false)) };
        on_menu(&c, move |c, args| {
            let list = own_items(items(&unsafe { args.MenuItems()? })?);
            if list.iter().all(|i| i["on"] != true) {
                return unsafe { args.SetHandled(true) };
            }
            show_menu(&app, 0, c, 1.0, args, list)
        });
    });
}

fn on_menu(c: &ICoreWebView2, f: impl Fn(&ICoreWebView2, &ICoreWebView2ContextMenuRequestedEventArgs) -> windows::core::Result<()> + 'static) {
    let Ok(c11) = c.cast::<ICoreWebView2_11>() else { return };
    let handler = ContextMenuRequestedEventHandler::create(Box::new(move |c, args| match (c, args) {
        (Some(c), Some(args)) => f(&c, &args),
        _ => Ok(()),
    }));
    let mut token = 0i64;
    let _ = unsafe { c11.add_ContextMenuRequested(&handler, &mut token) };
}

/// The entries for typing, out of the engine's list.
fn own_items(all: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    const KEEP: &[&str] = &["undo", "redo", "cut", "copy", "paste", "pasteAndMatchStyle", "selectAll"];
    all.into_iter().filter(|i| i["line"] == true || KEEP.contains(&i["name"].as_str().unwrap_or(""))).collect()
}

/// Everything but the menu, once per page webview (webview2::prepare).
pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
    let _ = wv.with_webview(move |pw| {
        let Ok(c) = (unsafe { pw.controller().CoreWebView2() }) else { return };
        let mut token = 0i64;
        unsafe {
            link_address(&c);
            // The next page is there (not an error page): the card goes at once.
            let lost = Rc::new(Lost::default());
            let (app2, lost2) = (app.clone(), lost.clone());
            let handler = ContentLoadingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut bad = BOOL(0);
                args.IsErrorPage(&mut bad)?;
                if let Some(why) = lost2.page(bad.as_bool()) {
                    let app = app2.clone();
                    tauri::async_runtime::spawn(async move { crate::browser::page_failed(&app, id, why) });
                }
                Ok(())
            }));
            let _ = c.add_ContentLoading(&handler, &mut token);
            let handler = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else { return Ok(()) };
                let (mut ok, mut why) = (BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS::default());
                args.IsSuccess(&mut ok)?;
                args.WebErrorStatus(&mut why)?;
                let mut why = if ok.as_bool() { None } else { reason(why) };
                // Only over the engine's page: most sites send one of their own.
                if !ok.as_bool() && why.is_none() && lost.error_page.get() {
                    let mut status = 0i32;
                    if args.cast::<ICoreWebView2NavigationCompletedEventArgs2>().and_then(|a| a.HttpStatusCode(&mut status)).is_ok() {
                        why = empty_answer(status);
                    }
                }
                // Typed without https:// and nobody answers there: once with http.
                if let (Some("refused" | "slow"), Some(c)) = (why, sender) {
                    if let Some(http) = crate::omnibox::plain_http(&read(|p| c.Source(p))) {
                        return c.Navigate(&HSTRING::from(http));
                    }
                }
                if let Some(why) = lost.ended(why) {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move { crate::browser::page_failed(&app, id, why) });
                }
                Ok(())
            }));
            let _ = c.add_NavigationCompleted(&handler, &mut token);
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn menu_letters() {
        assert_eq!(super::plain("Copy &link"), "Copy link");
        assert_eq!(super::plain("Save && quit"), "Save & quit");
    }

    #[test]
    fn a_download_is_no_lost_page() {
        let l = super::Lost::default();
        assert_eq!(l.page(false), Some(None));
        assert_eq!(l.ended(Some("refused")), None, "a download: the page is still there");
        assert_eq!(l.page(false), Some(None), "and so is the next one");
        assert_eq!(l.ended(None), Some(None));
        // Really lost, in either order, and again after "Try again".
        assert_eq!(l.ended(Some("refused")), None);
        assert_eq!(l.page(true), Some(Some("refused")));
        assert_eq!(l.ended(Some("slow")), Some(Some("slow")));
        assert_eq!(l.page(false), Some(None));
        assert_eq!(l.page(true), None);
        assert_eq!(l.ended(Some("name")), Some(Some("name")));
    }

    #[test]
    fn a_text_box_of_seeks_own() {
        let i = |n: &str| serde_json::json!({ "name": n, "on": true });
        let line = serde_json::json!({ "line": true });
        let got = super::own_items(vec![i("emoji"), line.clone(), i("cut"), i("copy"), line.clone(), i("inspectElement")]);
        assert_eq!(got, [line.clone(), i("cut"), i("copy"), line]);
    }

    #[test]
    fn links_open_in_tabs() {
        assert_eq!(super::in_tab("Open link in new window"), "Open link in new tab");
        assert_eq!(super::in_tab("Link in neuem Fenster öffnen"), "Link in neuem Tab öffnen");
    }
}

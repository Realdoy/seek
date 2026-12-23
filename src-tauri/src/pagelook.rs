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
use webview2_com::{take_pwstr, CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, StatusBarTextChangedEventHandler};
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
/// (certificate warnings above all: those are never hidden).
fn reason(e: COREWEBVIEW2_WEB_ERROR_STATUS) -> Option<&'static str> {
    Some(match e {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "name",
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "offline",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "slow",
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "refused",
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

/// Everything but the menu, once per page webview (webview2::prepare).
pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
    let _ = wv.with_webview(move |pw| {
        let Ok(c) = (unsafe { pw.controller().CoreWebView2() }) else { return };
        let mut token = 0i64;
        unsafe {
            if let Ok(c12) = c.cast::<ICoreWebView2_12>() {
                let app = app.clone();
                let handler = StatusBarTextChangedEventHandler::create(Box::new(move |sender, _| {
                    let Some(c12) = sender.and_then(|s| s.cast::<ICoreWebView2_12>().ok()) else { return Ok(()) };
                    let text = read(|p| c12.StatusBarText(p));
                    if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
                        let text: String = text.chars().take(400).collect();
                        let _ = wv.eval(format!("({})({});", PILL_JS.trim_end(), serde_json::Value::from(text)));
                    }
                    Ok(())
                }));
                if c12.add_StatusBarTextChanged(&handler, &mut token).is_ok() {
                    let _ = c.Settings().and_then(|s| s.SetIsStatusBarEnabled(false));
                }
            }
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
                let why = if ok.as_bool() { None } else { reason(why) };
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
    fn links_open_in_tabs() {
        assert_eq!(super::in_tab("Open link in new window"), "Open link in new tab");
        assert_eq!(super::in_tab("Link in neuem Fenster öffnen"), "Link in neuem Tab öffnen");
    }
}

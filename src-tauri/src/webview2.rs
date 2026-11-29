// What Tauri doesn't wrap, done on WebView2 directly: memory level, suspend,
// the ad blocker's request check, scripts that run before a page draws,
// icons, sound, password saving, keys, and messages from Seek's own page
// scripts. Each call runs on the main thread through `with_webview`.
// On other systems most of these do nothing, so the app still builds there.

use crate::browser::{self, Shortcut};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager, Runtime, Webview};

const DOC_JS: &str = include_str!("../scripts/doc.js");
const PICKER_JS: &str = include_str!("../scripts/picker.js");
const READABILITY_JS: &str = include_str!("../scripts/Readability.js");
const READER_JS: &str = include_str!("../scripts/reader.js");
const PIP_JS: &str = include_str!("../scripts/pip.js");
pub const FILL_JS: &str = include_str!("../scripts/fill.js");

#[derive(Debug, Clone, Copy)]
pub enum Nav {
    Back,
    Forward,
    Reload,
}

/// The one-time key a page's "hide this" message must carry, per tab.
fn picker_keys() -> &'static Mutex<HashMap<u64, u64>> {
    static KEYS: OnceLock<Mutex<HashMap<u64, u64>>> = OnceLock::new();
    KEYS.get_or_init(Default::default)
}

/// The script every page gets before it draws, with today's site styles.
pub fn doc_script() -> String {
    let map = serde_json::to_string(&crate::sites::css_by_host()).unwrap_or_else(|_| "{}".into());
    let dark = crate::settings::get().dark_pages;
    format!("({DOC_JS})({map}, {dark});")
}

fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Element-hiding rules from the filter lists, put on the page once it loads.
pub fn page_css<R: Runtime>(wv: &Webview<R>, url: &str) {
    let css = crate::shield::cosmetic_css(url);
    if css.is_empty() {
        return;
    }
    let _ = wv.eval(format!(
        "(()=>{{let s=document.getElementById('seek-shield');if(!s){{s=document.createElement('style');s.id='seek-shield';(document.head||document.documentElement).appendChild(s)}}s.textContent={}}})()",
        js_string(&css)
    ));
}

/// Starts "hide anything" on the page in front.
pub fn start_picker<R: Runtime>(app: &AppHandle<R>) {
    let Some((id, wv)) = browser::active_webview(app) else { return };
    let key = crate::history::now() ^ (id << 20) ^ 0x5eed_0000_0000;
    picker_keys().lock().unwrap().insert(id, key);
    let _ = wv.eval(format!("({PICKER_JS})({key})"));
    let _ = wv.set_focus();
}

/// Reading mode on, or off again (by reloading).
pub fn toggle_reader<R: Runtime>(app: &AppHandle<R>) {
    let Some((id, wv)) = browser::active_webview(app) else { return };
    let on = browser::with(app, |b| b.get(id).map(|t| t.reader).unwrap_or(false));
    if on {
        go(&wv, Nav::Reload);
        browser::update_tab(app, id, |t| t.reader = false);
    } else {
        let s = crate::settings::get();
        let dark = s.theme == "dark";
        let _ = wv.eval(format!("{READABILITY_JS}\n;({READER_JS})({dark});"));
        browser::update_tab(app, id, |t| t.reader = true);
    }
}

/// Puts new site styles (hidden elements, own CSS, dark pages) on every open
/// tab: for the next pages through the before-draw script, and now.
pub fn refresh_site_styles<R: Runtime>(app: &AppHandle<R>) {
    let script = doc_script();
    for (label, wv) in app.webviews() {
        if !label.starts_with("tab-") {
            continue;
        }
        set_doc_script(&wv, label.clone(), script.clone());
        let _ = wv.eval(format!(
            "(()=>{{const m={};const c=m[location.hostname.replace(/^www\\./,'')]||'';let s=document.getElementById('seek-site');if(!s){{s=document.createElement('style');s.id='seek-site';(document.head||document.documentElement).appendChild(s)}}s.textContent=c}})()",
            serde_json::to_string(&crate::sites::css_by_host()).unwrap_or_else(|_| "{}".into())
        ));
    }
}

/// Theme and password settings, on every open tab.
pub fn refresh_settings<R: Runtime>(app: &AppHandle<R>) {
    for (label, wv) in app.webviews() {
        if label.starts_with("tab-") {
            apply_settings(&wv);
        }
    }
    refresh_site_styles(app);
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::*;
    use windows::core::{Interface, BOOL, HSTRING, PWSTR};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT};

    fn core(pw: &tauri::webview::PlatformWebview) -> Option<ICoreWebView2> {
        unsafe { pw.controller().CoreWebView2().ok() }
    }

    fn read(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
        let mut p = PWSTR::null();
        if f(&mut p).is_ok() && !p.is_null() {
            take_pwstr(p)
        } else {
            String::new()
        }
    }

    fn doc_ids() -> &'static Mutex<HashMap<String, String>> {
        static IDS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        IDS.get_or_init(Default::default)
    }

    fn set_level(core: &ICoreWebView2, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
        if let Ok(c) = core.cast::<ICoreWebView2_19>() {
            let _ = unsafe { c.SetMemoryUsageTargetLevel(level) };
        }
    }

    pub fn lower<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            if let Some(c) = core(&pw) {
                set_level(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }
        });
    }

    pub fn wake<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            let _ = unsafe { pw.controller().SetIsVisible(true) };
            if let Some(c) = core(&pw) {
                if let Ok(c3) = c.cast::<ICoreWebView2_3>() {
                    let _ = unsafe { c3.Resume() };
                }
                set_level(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
        });
    }

    pub fn suspend<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            let _ = unsafe { pw.controller().SetIsVisible(false) };
            if let Some(c3) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_3>().ok()) {
                let done = TrySuspendCompletedHandler::create(Box::new(|_r, _ok| Ok(())));
                let _ = unsafe { c3.TrySuspend(&done) };
            }
        });
    }

    pub fn playing_audio<R: Runtime>(wv: &Webview<R>) -> bool {
        let (tx, rx) = mpsc::channel();
        let asked = wv.with_webview(move |pw| {
            let mut playing = BOOL(0);
            if let Some(c8) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_8>().ok()) {
                let _ = unsafe { c8.IsDocumentPlayingAudio(&mut playing) };
            }
            let _ = tx.send(playing.as_bool());
        });
        asked.is_ok() && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(true)
    }

    pub fn set_muted<R: Runtime>(wv: &Webview<R>, muted: bool) {
        let _ = wv.with_webview(move |pw| {
            if let Some(c8) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_8>().ok()) {
                let _ = unsafe { c8.SetIsMuted(muted) };
            }
        });
    }

    pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
        let _ = wv.with_webview(move |pw| {
            if let Some(c) = core(&pw) {
                let _ = unsafe {
                    match nav {
                        Nav::Back => c.GoBack(),
                        Nav::Forward => c.GoForward(),
                        Nav::Reload => c.Reload(),
                    }
                };
            }
        });
    }

    /// Floating video. Run through DevTools as if the person clicked, since
    /// the page only allows picture-in-picture after a real gesture.
    pub fn picture_in_picture<R: Runtime>(wv: &Webview<R>) {
        let params = serde_json::json!({ "expression": PIP_JS, "userGesture": true, "awaitPromise": true }).to_string();
        let _ = wv.with_webview(move |pw| {
            if let Some(c) = core(&pw) {
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_r, _json| Ok(())));
                let _ = unsafe {
                    c.CallDevToolsProtocolMethod(&HSTRING::from("Runtime.evaluate"), &HSTRING::from(params), &done)
                };
            }
        });
    }

    pub fn set_doc_script<R: Runtime>(wv: &Webview<R>, label: String, script: String) {
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            if let Some(old) = doc_ids().lock().unwrap().remove(&label) {
                let _ = unsafe { c.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(old)) };
            }
            let done = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_r, id| {
                doc_ids().lock().unwrap().insert(label, id);
                Ok(())
            }));
            let _ = unsafe { c.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &done) };
        });
    }

    /// Runs a DevTools Protocol method in a tab and waits for its JSON answer.
    /// Never call this on the main thread: the answer arrives there.
    pub fn cdp<R: Runtime>(wv: &Webview<R>, method: &str, params: String, timeout: Duration) -> std::result::Result<String, String> {
        let (tx, rx) = mpsc::channel::<std::result::Result<String, String>>();
        let method = method.to_string();
        wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else {
                let _ = tx.send(Err("This tab has no page.".into()));
                return;
            };
            let done = tx.clone();
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, json| {
                let _ = done.send(res.map(|_| json).map_err(|e| e.message().to_string()));
                Ok(())
            }));
            if let Err(e) = unsafe { c.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &handler) } {
                let _ = tx.send(Err(e.message().to_string()));
            }
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(timeout).map_err(|_| "The page didn't answer in time.".to_string())?
    }

    /// Hands a message to Seek's own script in a page (fill.js).
    pub fn post_json<R: Runtime>(wv: &Webview<R>, json: String) {
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let _ = unsafe { c.PostWebMessageAsJson(&HSTRING::from(json)) };
        });
    }

    pub fn apply_settings<R: Runtime>(wv: &Webview<R>) {
        let s = crate::settings::get();
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            unsafe {
                if let Ok(set) = c.Settings().and_then(|x| x.cast::<ICoreWebView2Settings4>()) {
                    // Seek keeps passwords itself (passwords.rs), so there is
                    // one place to see and change them.
                    let _ = set.SetIsPasswordAutosaveEnabled(false);
                    let _ = set.SetIsGeneralAutofillEnabled(true);
                }
                let _ = pw.controller().SetZoomFactor(s.page_zoom / 100.0);
                if let Ok(profile) = c.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()) {
                    let scheme = match s.theme.as_str() {
                        "dark" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
                        "light" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
                        _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
                    };
                    let _ = profile.SetPreferredColorScheme(scheme);
                }
            }
        });
    }

    fn kind(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
        match ctx {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
            _ => "other",
        }
    }

    fn down(key: VIRTUAL_KEY) -> bool {
        unsafe { GetKeyState(key.0 as i32) < 0 }
    }

    /// Seek's shortcuts while a page has the keyboard. Ctrl with Alt is AltGr
    /// on many keyboards (typing @, € ...), so most of those stay the page's.
    fn shortcut_for(vk: u32, shift: bool, alt: bool) -> Option<Shortcut> {
        use Shortcut::*;
        Some(match (vk, shift, alt) {
            (0x54, false, false) => NewTab,          // Ctrl+T
            (0x54, true, false) => ReopenClosed,     // Ctrl+Shift+T
            (0x4E, true, false) => NewPrivateTab,    // Ctrl+Shift+N
            (0x57, false, false) => CloseTab,        // Ctrl+W
            (0x4C, false, false) => Field,           // Ctrl+L
            (0x4B, false, false) => Switcher,        // Ctrl+K
            (0x4A, false, false) => Claude,          // Ctrl+J
            (0x09, false, false) => NextTab,         // Ctrl+Tab
            (0x09, true, false) => PreviousTab,      // Ctrl+Shift+Tab
            (0x53, false, false) => Fold,            // Ctrl+S
            (0x53, true, false) => Layout,           // Ctrl+Shift+S
            (0x44, false, false) => Bookmark,        // Ctrl+D
            (0x44, true, false) => Duplicate,        // Ctrl+Shift+D
            (0x52, true, false) => Reader,           // Ctrl+Shift+R
            (0x48, true, false) => Hide,             // Ctrl+Shift+H
            (0x50, true, false) => Float,            // Ctrl+Shift+P
            (0x43, true, false) => CopyAddress,      // Ctrl+Shift+C
            (0x4D, true, false) => Mute,             // Ctrl+Shift+M
            (0xBF, true, false) => Split,            // Ctrl+Shift+/ (Ctrl+?)
            (0x59, false, false) => History,         // Ctrl+Y
            (0x48, false, false) => History,         // Ctrl+H
            (0xBC, false, false) => Settings,        // Ctrl+,
            (0x26, false, true) => PreviousSpace,    // Ctrl+Alt+Up
            (0x28, false, true) => NextSpace,        // Ctrl+Alt+Down
            (v @ 0x31..=0x39, false, false) => TabAt((v - 0x30) as usize), // Ctrl+1..9
            (v @ 0x31..=0x39, true, false) => SpaceAt((v - 0x31) as usize), // Ctrl+Shift+1..9
            _ => return None,
        })
    }

    /// Everything a page's webview needs once, right after it is made.
    pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
        apply_settings(wv);
        set_doc_script(wv, wv.label().to_string(), doc_script());
        let _ = wv.with_webview(move |pw| {
            let controller = pw.controller();
            let env = pw.environment();
            let Some(c) = core(&pw) else { return };
            let mut token = 0i64;
            unsafe {
                // The ad blocker: every request, from every frame, before it is sent.
                let filter = HSTRING::from("*");
                match c.cast::<ICoreWebView2_22>() {
                    Ok(c22) => {
                        let _ = c22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                            &filter,
                            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                        );
                    }
                    Err(_) => {
                        let _ = c.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
                    }
                }
                let blocker = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
                    let req = args.Request()?;
                    let url = read(|p| req.Uri(p));
                    let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut ctx)?;
                    let page = read(|p| sender.Source(p));
                    if crate::shield::should_block(&url, &page, kind(ctx)) {
                        let empty = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                        args.SetResponse(&empty)?;
                    }
                    Ok(())
                }));
                let _ = c.add_WebResourceRequested(&blocker, &mut token);

                // The site's icon, for the tab.
                if let Ok(c15) = c.cast::<ICoreWebView2_15>() {
                    let app = app.clone();
                    let handler = FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                        let Some(s15) = sender.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                        let icon = read(|p| s15.FaviconUri(p));
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { browser::update_tab(&app, id, |t| t.favicon = icon) });
                        Ok(())
                    }));
                    let _ = c15.add_FaviconChanged(&handler, &mut token);
                }

                // Sound on or off, for the speaker on the tab and for sleeping.
                if let Ok(c8) = c.cast::<ICoreWebView2_8>() {
                    let app = app.clone();
                    let handler = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                        let Some(s8) = sender.and_then(|s| s.cast::<ICoreWebView2_8>().ok()) else { return Ok(()) };
                        let mut playing = BOOL(0);
                        s8.IsDocumentPlayingAudio(&mut playing)?;
                        let on = playing.as_bool();
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { browser::update_tab(&app, id, |t| t.audible = on) });
                        Ok(())
                    }));
                    let _ = c8.add_IsDocumentPlayingAudioChanged(&handler, &mut token);
                }

                // Messages from Seek's own page scripts ("hide this element").
                // Anything without the tab's current one-time key is ignored.
                let app_msg = app.clone();
                let messages = WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
                    let json = read(|p| args.WebMessageAsJson(p));
                    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&json) else { return Ok(()) };
                    // Tauri's page script only lets text through postMessage,
                    // so Seek's scripts send JSON as a string.
                    if let Some(inner) = v.as_str().and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) {
                        v = inner;
                    }
                    let page = read(|p| sender.Source(p));
                    let host = crate::sites::host_of(&page);
                    let secure = page.starts_with("https://") || host == "localhost";
                    // Saved passwords, for the site really showing (the tab's own
                    // address, never one the page names), and only over https.
                    if v["seek"] == "pw" {
                        if !secure || !crate::settings::get().fill_passwords {
                            return Ok(());
                        }
                        let logins = crate::passwords::for_host(&host);
                        if logins.is_empty() {
                            return Ok(());
                        }
                        let list: Vec<_> = logins.iter().map(|l| serde_json::json!({"user": l.user, "pass": l.pass})).collect();
                        let reply = serde_json::json!({ "seekPw": list }).to_string();
                        let _ = sender.PostWebMessageAsJson(&HSTRING::from(reply));
                        return Ok(());
                    }
                    // A sign-in form was sent: offer to save it, in the column.
                    if v["seek"] == "pwsave" {
                        if !secure || !crate::settings::get().save_passwords {
                            return Ok(());
                        }
                        let (user, pass) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
                        if let Some(update) = crate::passwords::offer(id, &host, user, pass) {
                            let _ = tauri::Emitter::emit_to(&app_msg, "ui", "pwsave", serde_json::json!({ "tabId": id, "host": host, "user": user, "update": update }));
                        }
                        return Ok(());
                    }
                    // The page has card fields: Seek's interface offers saved cards.
                    // The page itself never gets a card unless you pick one there.
                    if v["seek"] == "cardfields" {
                        if secure && crate::settings::get().offer_cards {
                            let _ = tauri::Emitter::emit_to(&app_msg, "ui", "cardfields", serde_json::json!({ "tabId": id, "host": host }));
                        }
                        return Ok(());
                    }
                    if v["seek"] != "hide" {
                        return Ok(());
                    }
                    let expected = picker_keys().lock().unwrap().remove(&id);
                    if expected.is_none() || v["nonce"].as_u64() != expected {
                        return Ok(());
                    }
                    let (Some(host), Some(sel)) = (v["host"].as_str(), v["selector"].as_str()) else { return Ok(()) };
                    let (host, sel) = (host.to_string(), sel.to_string());
                    let app = app_msg.clone();
                    tauri::async_runtime::spawn(async move {
                        crate::sites::edit(&host, |s| {
                            if !s.hidden.contains(&sel) {
                                s.hidden.push(sel)
                            }
                        });
                        refresh_site_styles(&app);
                        let _ = tauri::Emitter::emit_to(&app, "ui", "sites", ());
                    });
                    Ok(())
                }));
                let _ = c.add_WebMessageReceived(&messages, &mut token);

                // Keys.
                let app_keys = app.clone();
                let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    let mut vk = 0u32;
                    args.KeyEventKind(&mut kind)?;
                    args.VirtualKey(&mut vk)?;
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || !down(VK_CONTROL) {
                        return Ok(());
                    }
                    let Some(key) = shortcut_for(vk, down(VK_SHIFT), down(VK_MENU)) else { return Ok(()) };
                    args.SetHandled(true)?;
                    let app = app_keys.clone();
                    tauri::async_runtime::spawn(async move { browser::shortcut(&app, key) });
                    Ok(())
                }));
                let _ = controller.add_AcceleratorKeyPressed(&keys, &mut token);
            }
        });
    }

}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn lower<R: Runtime>(_: &Webview<R>) {}
    pub fn post_json<R: Runtime>(_: &Webview<R>, _: String) {}
    pub fn cdp<R: Runtime>(_: &Webview<R>, _: &str, _: String, _: std::time::Duration) -> Result<String, String> {
        Err("Only on Windows.".into())
    }
    pub fn wake<R: Runtime>(_: &Webview<R>) {}
    pub fn suspend<R: Runtime>(_: &Webview<R>) {}
    pub fn playing_audio<R: Runtime>(_: &Webview<R>) -> bool {
        false
    }
    pub fn set_muted<R: Runtime>(_: &Webview<R>, _: bool) {}
    pub fn picture_in_picture<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.eval(PIP_JS);
    }
    pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
        let _ = wv.eval(match nav {
            Nav::Back => "history.back()",
            Nav::Forward => "history.forward()",
            Nav::Reload => "location.reload()",
        });
    }
    pub fn set_doc_script<R: Runtime>(wv: &Webview<R>, _: String, script: String) {
        let _ = wv.eval(script);
    }
    pub fn apply_settings<R: Runtime>(_: &Webview<R>) {}
    pub fn prepare<R: Runtime>(wv: &Webview<R>, _: AppHandle<R>, _: u64) {
        let _ = wv.eval(doc_script());
    }
}

pub use imp::*;

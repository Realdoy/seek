// What Tauri doesn't wrap, done on WebView2 directly: memory level, suspend,
// the ad blocker's request check, scripts that run before a page draws,
// icons, sound, password saving, keys, and messages from Seek's own page
// scripts. Each call runs on the main thread through `with_webview`.
// Linux and the Mac have another engine (WebKit) and do the same jobs in
// webkitgtk.rs and wkwebview.rs; what all share is in this file.

use crate::browser;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager, Runtime, Webview};

const DOC_JS: &str = include_str!("../scripts/doc.js");
const YTADS_JS: &str = include_str!("../scripts/ytads.js");
/// `seekStyle(id, css)`: see with_style.
const STYLE_JS: &str = include_str!("../scripts/style.js");
const PICKER_JS: &str = include_str!("../scripts/picker.js");
const READABILITY_JS: &str = include_str!("../scripts/Readability.js");
const READER_JS: &str = include_str!("../scripts/reader.js");
const PIP_JS: &str = include_str!("../scripts/pip.js");
pub const FILL_JS: &str = include_str!("../scripts/fill.js");
pub const MEDIA_JS: &str = include_str!("../scripts/media.js");
/// Where you are in a video, in every frame (media.js passes it on).
pub const VIDEO_JS: &str = include_str!("../scripts/video.js");
/// Nothing plays yet in a tab opened in the background (let_play ends it).
pub const HOLD_JS: &str = include_str!("../scripts/hold.js");
/// A tab's own volume, in every frame.
const VOLUME_JS: &str = include_str!("../scripts/volume.js");
/// Ctrl+F for Seek's own find box; WebKit's versions listen to the key in Rust.
pub const FINDKEY_JS: &str = if cfg!(windows) { include_str!("../scripts/findkey.js") } else { "" };
/// Only WebView2 freezes pages, so only there they are asked first.
pub const TYPED_JS: &str = if cfg!(windows) { include_str!("../scripts/typed.js") } else { "" };
#[cfg(windows)]
const DRAFT_JS: &str = include_str!("../scripts/draft.js");
#[cfg(windows)]
const LEAVE_JS: &str = include_str!("../scripts/leave.js");
const CARDFRAME_JS: &str = include_str!("../scripts/cardframe.js");

/// Each tab's main frame id (tab id -> frame id), for memory per tab.
static MAIN_FRAMES: Mutex<Option<HashMap<u64, u32>>> = Mutex::new(None);

/// Payment companies whose card boxes Seek may fill inside a shop page
/// (also listed in fill.js, which only uses it to notice such a box).
pub const PAYMENT_HOSTS: &[&str] = &[
    "stripe.com", "braintreegateway.com", "braintree-api.com", "adyen.com", "checkout.com", "squareup.com",
    "squarecdn.com", "paypal.com", "recurly.com", "mollie.com", "worldpay.com", "authorize.net",
    "cybersource.com", "chargebee.com", "paddle.com", "klarna.com", "shopifycs.com", "shopify.com",
];

/// Is this the address of a payment company's page?
pub fn is_payment_page(url: &str) -> bool {
    let Ok(u) = url.parse::<tauri::Url>() else { return false };
    let host = u.host_str().unwrap_or("");
    u.scheme() == "https" && PAYMENT_HOSTS.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

/// The script that fills a card into the payment frames of a page.
pub fn card_frame_script(card: &serde_json::Value) -> String {
    let hosts = serde_json::to_string(PAYMENT_HOSTS).unwrap_or_else(|_| "[]".into());
    format!("({CARDFRAME_JS})({card}, {hosts});")
}

/// The right-click menu's entry for selected text (each engine adds it itself).
const ASK_SELECTION: &str = "Ask AI about selected text";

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

/// An icon inside the address itself can be any size: too big, none.
fn sane_icon(icon: String) -> String {
    if icon.len() <= 32_768 { icon } else { String::new() }
}

/// Is this a private tab? (Nothing about those is written down.)
fn is_private<R: Runtime>(app: &AppHandle<R>, id: u64) -> bool {
    crate::browser::with(app, |b| b.get(id).map_or(false, |t| t.private))
}

/// The tab moves to another page: a "hide this" round ends with the page it was on.
pub fn end_picker(id: u64) {
    picker_keys().lock().unwrap().remove(&id);
}

/// The script every page gets before it draws, with today's site styles.
/// Only for scripts that run before the page's own: it carries every site's
/// styles, and a page that is already running could look into it.
pub fn doc_script() -> String {
    let map = serde_json::to_string(&crate::sites::css_by_host()).unwrap_or_else(|_| "{}".into());
    let dark = crate::settings::get().dark_pages;
    let dark_sites = serde_json::to_string(&crate::sites::dark_hosts()).unwrap_or_else(|_| "[]".into());
    format!("{}\n{}", ytads_script(crate::settings::get().adblock, &crate::sites::adblock_off_hosts()), with_style(&format!("({DOC_JS})({map}, {dark}, {dark_sites})")))
}

/// Keeps YouTube's ads away (ytads.js); does nothing on other sites.
fn ytads_script(on: bool, off_hosts: &[String]) -> String {
    format!("({})({on}, {});", YTADS_JS.trim_end(), serde_json::to_string(off_hosts).unwrap_or_else(|_| "[]".into()))
}

/// Sets how loud a page may be (volume.js).
pub fn volume_script(volume: f64) -> String {
    format!("({})({volume});", VOLUME_JS.trim_end())
}

/// Turns the page a tab shows down or up, now.
pub fn set_volume<R: Runtime>(wv: &Webview<R>, volume: f64) {
    let _ = wv.eval(volume_script(volume));
}

/// The before-draw script of a tab as it is now: also for its next pages.
pub fn renew_doc_script<R: Runtime>(wv: &Webview<R>, app: &AppHandle<R>, id: u64) {
    let (quiet, volume) = browser::with(app, |b| b.get(id).map(|t| (t.quiet, t.volume))).unwrap_or((false, 1.0));
    set_doc_script(wv, wv.label().to_string(), tab_script(quiet, volume));
}

/// doc_script for one tab, with its volume: while nobody has looked at it, its videos wait.
pub fn tab_script(quiet: bool, volume: f64) -> String {
    let doc = format!("{}\n;{VIDEO_JS}\n;{}", volume_script(volume), doc_script());
    if quiet { format!("{HOLD_JS}\n;{doc}") } else { doc }
}

/// A tab opened in the background is looked at: what wanted to play there
/// starts now, with sound (unless the tab is muted). Also the next pages.
/// Doing it twice does no harm.
pub fn let_play<R: Runtime>(wv: &Webview<R>, muted: bool) {
    let volume = wv.label().strip_prefix("tab-").and_then(|n| n.parse().ok()).and_then(|id| browser::with(wv.app_handle(), |b| b.get(id).map(|t| t.volume)));
    set_doc_script(wv, wv.label().to_string(), tab_script(false, volume.unwrap_or(1.0)));
    // Not there yet: then it finds this and stays out.
    let _ = wv.eval("'__seekHold' in window?__seekHold():Object.defineProperty(window,'__seekHold',{value(){}})");
    set_muted(wv, muted);
}

/// A script that uses `seekStyle` (style.js).
fn with_style(js: &str) -> String {
    format!("(()=>{{const seekStyle={};\n{js}}})();", STYLE_JS.trim_end())
}

/// Opens the find box (find.js), or with "next" / "back" goes on in it.
pub fn find_script(go: &str) -> String {
    format!("({})({});", include_str!("../scripts/find.js").trim_end(), js_string(go))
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
    let _ = wv.eval(with_style(&format!("seekStyle('seek-shield',{})", js_string(&css))));
}

/// Starts "hide anything" on the page in front.
pub fn start_picker<R: Runtime>(app: &AppHandle<R>) {
    let Some((id, wv)) = browser::active_webview(app) else { return };
    // Random, and small enough for JavaScript to hold exactly.
    let key = u64::from_le_bytes(crate::sync::rand_bytes()) >> 11;
    picker_keys().lock().unwrap().insert(id, key);
    run_script(&wv, with_style(&format!("({PICKER_JS})({key})")));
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
        let dark = s.effective_theme() == "dark";
        let _ = wv.eval(format!("{READABILITY_JS}\n;({READER_JS})({dark});"));
        browser::update_tab(app, id, |t| t.reader = true);
    }
}

/// Puts new site styles (hidden elements, own CSS, dark pages) on every open
/// tab: for the next pages through the before-draw script, and now.
pub fn refresh_site_styles<R: Runtime>(app: &AppHandle<R>) {
    for (label, wv) in app.webviews() {
        if !label.starts_with("tab-") {
            continue;
        }
        let Some(id) = label.strip_prefix("tab-").and_then(|n| n.parse::<u64>().ok()) else { continue };
        let url = browser::with(app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
        renew_doc_script(&wv, app, id);
        // The open page follows now.
        let _ = wv.eval(own_doc_script(&url));
    }
}

/// The same script for a page that is already there. It gets only what is its
/// own: this runs among the page's scripts, which could look at what passes by.
fn own_doc_script(url: &str) -> String {
    let host = crate::sites::host_of(url);
    let own: HashMap<_, _> = crate::sites::css_by_host().into_iter().filter(|(h, _)| *h == host).collect();
    let dark = crate::settings::get().dark_pages || crate::sites::dark_hosts().contains(&host);
    with_style(&format!("({DOC_JS})({}, {dark}, [])", serde_json::to_string(&own).unwrap_or_else(|_| "{}".into())))
}

/// Theme and password settings, on every open tab.
pub fn refresh_settings<R: Runtime>(app: &AppHandle<R>) {
    for (label, wv) in app.webviews() {
        if label.starts_with("tab-") {
            apply_settings(&wv);
        }
        // One for all of the interface: they share a profile.
        #[cfg(windows)]
        if label == "ui" {
            apply_theme(&wv);
        }
    }
    #[cfg(not(windows))]
    refresh_guards(app);
    refresh_site_styles(app);
}

/// Seek's password messages from a page, one of its frames or a sign-in
/// popup: "pw" (which logins are saved here?), "pwuser" (the name typed on
/// the first step of a two-step sign-in) and "pwsave" (a sign-in was sent).
/// `page` is the address of the document that sent it, `top` the tab's.
/// None if it isn't one of these; otherwise what to answer, if anything.
fn password_message<R: Runtime>(app: &AppHandle<R>, id: u64, v: &serde_json::Value, page: &str, top: &str) -> Option<Option<String>> {
    let kind = v["seek"].as_str()?;
    if !matches!(kind, "pw" | "pwuser" | "pwsave") {
        return None;
    }
    let host = crate::sites::host_of(page);
    if !(page.starts_with("https://") || host == "localhost") {
        return Some(None);
    }
    let settings = crate::settings::get();
    match kind {
        "pw" => {
            if !settings.fill_passwords {
                return Some(None);
            }
            // A frame of another site gets nothing: passwords only go to
            // the site you see in the address bar.
            let top_host = crate::sites::host_of(top);
            if crate::passwords::site_of(&host) != crate::passwords::site_of(&top_host) {
                return Some(None);
            }
            let logins = crate::passwords::for_page(&host);
            if logins.is_empty() {
                return Some(None);
            }
            let list: Vec<_> = logins.iter().map(|l| serde_json::json!({"user": l.user, "pass": l.pass})).collect();
            let hint = crate::passwords::user_hint(id, &host);
            Some(Some(serde_json::json!({ "seekPw": list, "auto": true, "user": hint }).to_string()))
        }
        "pwuser" => {
            crate::passwords::note_user(id, &host, v["user"].as_str().unwrap_or(""));
            Some(None)
        }
        _ => {
            // For tools/smoke/signin.py: only that it came, and from where.
            if std::env::var_os("SEEK_DEBUG_BLOCK").is_some() {
                eprintln!("sign-in sent on {host}");
            }
            if settings.save_passwords {
                let (user, pass) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
                if let Some(update) = crate::passwords::offer(id, &host, user, pass) {
                    let user = crate::passwords::pending_user(id).unwrap_or_default();
                    browser::emit_tab(app, id, "pwsave", serde_json::json!({ "tabId": id, "host": host, "user": user, "update": update }));
                }
            }
            Some(None)
        }
    }
}

/// The other messages from Seek's page scripts: "now playing" (media.js), card
/// fields (fill.js) and "hide anything" (picker.js). `page`: the address the
/// tab really shows.
fn page_message<R: Runtime>(app: &AppHandle<R>, id: u64, v: &serde_json::Value, page: &str) {
    let host = crate::sites::host_of(page);
    let secure = page.starts_with("https://") || host == "localhost";
    // "Now playing": what the page plays, for the card in the column.
    if v["seek"] == "media" {
        let s = |k: &str| v[k].as_str().unwrap_or("").chars().take(200).collect::<String>();
        let media = crate::tab::Media {
            title: s("title"),
            artist: s("artist"),
            actions: v["actions"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).take(12).collect()).unwrap_or_default(),
            state: match v["state"].as_str() { Some("playing") => "playing", Some("paused") => "paused", _ => "" }.to_string(),
            art: v["art"].as_str().filter(|a| a.starts_with("https://") && a.len() < 1000).unwrap_or("").to_string(),
            duration: v["duration"].as_f64().filter(|d| d.is_finite() && *d > 0.0).unwrap_or(0.0),
            position: v["position"].as_f64().filter(|d| d.is_finite() && *d >= 0.0).unwrap_or(0.0),
            position_at: v["positionAt"].as_f64().unwrap_or(0.0),
        };
        let app = app.clone();
        let spotify = host.ends_with("spotify.com");
        tauri::async_runtime::spawn(async move {
            // Unchanged (a page re-reporting the same song): no redraw.
            let before = browser::with(&app, |b| b.get(id).map(|t| t.media.clone()));
            if before.as_ref().map_or(true, |m| *m == media) {
                return;
            }
            if spotify && before.map_or(true, |m| m.title != media.title) && !media.title.is_empty() {
                crate::spotify::song_changed(&app, "Spotify", &media.title);
            }
            // Held back until you look at the tab: it isn't playing anything.
            browser::update_tab(&app, id, |t| if !t.quiet { t.media = media })
        });
        return;
    }
    // Where you are in the page's video (video.js), for after a sleep. No redraw.
    if v["seek"] == "video" {
        // The tab may show the next page by now.
        let url = v["url"].as_str().unwrap_or("");
        if url != page || url.len() > 8000 {
            return;
        }
        let place = crate::tab::Place::new(url, v["at"].as_f64().unwrap_or(0.0), v["length"].as_f64().unwrap_or(0.0));
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            browser::with(&app, |b| {
                if let Some(t) = b.get_mut(id).filter(|t| !t.quiet) {
                    t.video = place;
                }
            });
        });
        return;
    }
    // Ctrl+F on the page (findkey.js).
    #[cfg(windows)]
    if v["seek"] == "find" {
        if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
            let go = v["go"].as_str().filter(|g| matches!(*g, "next" | "back")).unwrap_or("");
            run_script(&wv, find_script(go));
        }
        return;
    }
    // Ctrl+P (findkey.js): Seek's print window, over the tab you're looking at.
    #[cfg(windows)]
    if v["seek"] == "print" {
        if id != crate::assistant::ID && browser::with(app, |b| b.active == Some(id)) {
            browser::emit_tab(app, id, "print", ());
        }
        return;
    }
    // Ctrl+0 (findkey.js): WebView2 would only go back to the site's remembered zoom.
    #[cfg(windows)]
    if v["seek"] == "zoom0" {
        reset_zoom(app, id, page);
        return;
    }
    // The page has card fields: Seek's interface offers saved cards.
    // The page itself never gets a card unless you pick one there.
    if v["seek"] == "cardfields" {
        if secure && crate::settings::get().offer_cards {
            browser::emit_tab(app, id, "cardfields", serde_json::json!({ "tabId": id, "host": host }));
        }
        return;
    }
    // "Hide anything" (picker.js): each thing hidden or shown
    // again is saved at once; the round's key holds until Done.
    let kind = v["seek"].as_str().unwrap_or("");
    if !matches!(kind, "hide" | "unhide" | "hide-end") {
        return;
    }
    let expected = picker_keys().lock().unwrap().get(&id).copied();
    if expected.is_none() || v["nonce"].as_u64() != expected {
        return;
    }
    // The site really showing, never one the page names.
    if host.is_empty() {
        return;
    }
    let app = app.clone();
    // Nothing about a private tab's sites is written down: what you
    // hide there comes back when the page loads again.
    let private = is_private(&app, id);
    if kind == "hide-end" {
        picker_keys().lock().unwrap().remove(&id);
        let count = if private { 0 } else { v["count"].as_u64().unwrap_or(0) };
        tauri::async_runtime::spawn(async move {
            browser::emit_tab(&app, id, "sites", serde_json::json!({ "host": host, "count": count }));
        });
        return;
    }
    if private {
        return;
    }
    let Some(sel) = v["selector"].as_str().map(str::trim).map(String::from) else { return };
    let label = v["label"].as_str().unwrap_or("").to_string();
    let hide = kind == "hide";
    tauri::async_runtime::spawn(async move {
        if hide {
            let Some(entry) = crate::sites::hidden_entry(&label, &sel) else { return };
            crate::sites::edit(&host, |s| {
                if !s.hidden.iter().any(|h| crate::sites::hidden_selector(h) == sel) {
                    s.hidden.push(entry)
                }
            });
        } else {
            crate::sites::edit(&host, |s| s.hidden.retain(|h| crate::sites::hidden_selector(h) != sel));
        }
        refresh_site_styles(&app);
    });
}

/// Tells the tab its zoom (WebView2 only reports changes the person makes).
fn note_zoom<R: Runtime>(wv: &Webview<R>, z: f64) {
    let Some(id) = wv.label().strip_prefix("tab-").and_then(|n| n.parse::<u64>().ok()) else { return };
    let app = wv.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        if browser::with(&app, |b| b.get(id).map_or(false, |t| (t.zoom - z).abs() > 0.001)) {
            browser::update_tab(&app, id, |t| t.zoom = z);
        }
    });
}

/// The zoom a page gets: its site's remembered zoom, or Seek's default.
pub fn zoom_for(url: &str) -> f64 {
    crate::sites::zoom(&crate::sites::host_of(url)).unwrap_or(crate::settings::get().page_zoom / 100.0)
}

/// The person changed a page's zoom: it is remembered for the site.
fn zoom_changed<R: Runtime>(app: &AppHandle<R>, id: u64, page: &str, z: f64) {
    let host = crate::sites::host_of(page);
    if !host.is_empty() && !page.starts_with("tauri:") && !is_private(app, id) {
        let default = crate::settings::get().page_zoom / 100.0;
        let keep = if (z - default).abs() < 0.01 { 0.0 } else { (z * 100.0).round() / 100.0 };
        if crate::sites::zoom(&host).unwrap_or(0.0) != keep {
            crate::sites::edit(&host, |s| s.zoom = keep);
        }
    }
    browser::update_tab(app, id, |t| t.zoom = z);
}

/// Ctrl+0: Seek's default again, for this site too.
#[cfg(windows)]
fn reset_zoom<R: Runtime>(app: &AppHandle<R>, id: u64, page: &str) {
    let (app, page) = (app.clone(), page.to_string());
    tauri::async_runtime::spawn(async move {
        let z = crate::settings::get().page_zoom / 100.0;
        zoom_changed(&app, id, &page, z);
        if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
            let _ = wv.with_webview(move |pw| {
                let _ = unsafe { pw.controller().SetZoomFactor(z) };
            });
        }
    });
}

/// Camera or microphone allowed for a tab: the field shows an icon.
fn media_in_use<R: Runtime>(app: &AppHandle<R>, tab: u64, host: &str, kind: &str) {
    if kind == "camera" || kind == "microphone" {
        browser::with(app, |b| {
            if let Some(t) = b.get_mut(tab) {
                t.live = true;
            }
        });
        browser::emit_tab(app, tab, "media", serde_json::json!({ "tabId": tab, "host": host, "kind": kind }));
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::*;
    use windows::core::{Interface, BOOL, HSTRING, PWSTR};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_SHIFT};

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

    thread_local! {
        /// Downloads in progress (main thread only: COM objects).
        /// Seek itself asked for WebView2's download box.
        static BOX_ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static OPS: std::cell::RefCell<HashMap<u64, (ICoreWebView2DownloadOperation, Option<ICoreWebView2_9>)>> = Default::default();
        /// Programs waiting for Seek's own "Keep this file?" (download id ->
        /// WebView2's security check, held until Keep or Delete).
        static CHECKS: std::cell::RefCell<HashMap<u64, (ICoreWebView2SaveFileSecurityCheckStartingEventArgs, ICoreWebView2Deferral)>> = Default::default();
        /// Checks that came before their download was in the list (file path, lower case).
        static EARLY: std::cell::RefCell<Vec<(String, ICoreWebView2SaveFileSecurityCheckStartingEventArgs, ICoreWebView2Deferral)>> = Default::default();
        /// Permission requests waiting for Allow / Block.
        static PERMS: std::cell::RefCell<HashMap<u64, (ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral)>> = Default::default();
        /// New windows pages asked for, until their tab or popup is there.
        static ASKED: std::cell::RefCell<HashMap<u64, AskedWindow>> = Default::default();
        /// Each tab's frames (iframes), for card boxes from payment companies.
        static FRAMES: std::cell::RefCell<HashMap<u64, Vec<Framed>>> = Default::default();
    }

    // ---- new windows (window.open, links with a target, Ctrl+click)

    /// A page's request for a new window. The page has its window object already,
    /// and goes on; the window itself loads when the deferral is completed.
    struct AskedWindow {
        args: ICoreWebView2NewWindowRequestedEventArgs,
        deferral: ICoreWebView2Deferral,
        env: ICoreWebView2Environment,
    }

    /// An environment on its way to the thread that makes the new page. It is
    /// only handed on there, never called.
    pub struct WindowEnv(pub ICoreWebView2Environment);
    unsafe impl Send for WindowEnv {}

    fn on_main<R: Runtime, T: Send + 'static>(app: &AppHandle<R>, f: impl FnOnce() -> T + Send + 'static) -> std::result::Result<T, String> {
        let (tx, rx) = mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(f());
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "Seek was too busy".to_string())
    }

    /// The environment of the page that asks: the new window must be in the same one.
    pub fn window_env<R: Runtime>(app: &AppHandle<R>, key: u64) -> std::result::Result<WindowEnv, String> {
        on_main(app, move || ASKED.with(|a| a.borrow().get(&key).map(|w| WindowEnv(w.env.clone()))))?.ok_or_else(|| "that page is gone".into())
    }

    /// Makes a new, still empty webview the window the page asked for. Scripts and
    /// settings must be in before; request filters only work when set after.
    /// Not on the main thread.
    pub fn become_window<R: Runtime>(wv: &Webview<R>, key: u64) -> std::result::Result<(), String> {
        let (tx, rx) = mpsc::channel();
        let tab = wv.label().strip_prefix("tab-").and_then(|n| n.parse::<u64>().ok()).map(|id| (wv.app_handle().clone(), id));
        wv.with_webview(move |pw| {
            let done = ASKED.with(|a| {
                let a = a.borrow();
                let w = a.get(&key).ok_or("that page is gone")?;
                let c = core(&pw).ok_or("no page")?;
                first_page_scripts(&c, tab);
                unsafe { w.args.SetNewWindow(&c) }.map_err(|e| e.message())
            });
            let _ = tx.send(done);
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "Seek was too busy".to_string())?
    }

    /// Everything is in place: the new window loads.
    pub fn open_window<R: Runtime>(app: &AppHandle<R>, key: u64) {
        let _ = app.run_on_main_thread(move || {
            if let Some(w) = ASKED.with(|a| a.borrow_mut().remove(&key)) {
                let _ = unsafe { w.deferral.Complete() };
            }
        });
    }

    /// It couldn't be made: the page is told its window is closed.
    pub fn drop_window<R: Runtime>(app: &AppHandle<R>, key: u64) {
        open_window(app, key);
    }

    /// Listens for the windows a page wants to open. `opener`: its tab (for a
    /// popup, the tab that opened it).
    pub fn new_windows<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, opener: u64) {
        let _ = wv.with_webview(move |pw| {
            let (Some(c), env) = (core(&pw), pw.environment()) else { return };
            let handler = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                // Whatever comes: never a bare window of WebView2's own.
                unsafe { args.SetHandled(true) }?;
                let text = read(|p| unsafe { args.Uri(p) });
                let Ok(url) = (if text.is_empty() { "about:blank" } else { &text }).parse::<tauri::Url>() else { return Ok(()) };
                if crate::omnibox::is_internal_str(&text) || !browser::may_open(opener) {
                    return Ok(());
                }
                // PreMiD's "turn this on in chrome://extensions", for one.
                if browser::own_page(&app, &text) {
                    return Ok(());
                }
                let mut yours = BOOL(0);
                unsafe { args.IsUserInitiated(&mut yours) }?;
                let app = app.clone();
                if !yours.as_bool() && !browser::is_extension_window(&url) && !browser::may_pop_up(&app, opener) {
                    tauri::async_runtime::spawn(async move { browser::popup_blocked(&app, opener, url.to_string()) });
                    return Ok(());
                }
                let (mut size, mut at) = (None, None);
                if let Ok(f) = unsafe { args.WindowFeatures() } {
                    let (mut has, mut a, mut b) = (BOOL(0), 0u32, 0u32);
                    unsafe {
                        if f.HasSize(&mut has).is_ok() && has.as_bool() && f.Width(&mut a).is_ok() && f.Height(&mut b).is_ok() {
                            size = Some((a as f64, b as f64));
                        }
                        if f.HasPosition(&mut has).is_ok() && has.as_bool() && f.Left(&mut a).is_ok() && f.Top(&mut b).is_ok() {
                            // Left of the main screen is a negative number.
                            at = Some((a as i32 as f64, b as i32 as f64));
                        }
                    }
                }
                // A link in one of the AI chat's popups: a tab, with Seek's own logins.
                if opener == crate::assistant::ID && matches!(url.scheme(), "http" | "https") {
                    crate::assistant::to_seek(&app, url.to_string());
                    return Ok(());
                }
                static KEY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                let key = KEY.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let deferral = unsafe { args.GetDeferral() }?;
                ASKED.with(|a| a.borrow_mut().insert(key, AskedWindow { args, deferral, env: env.clone() }));
                // Not in here: making a page inside one of WebView2's own events hangs.
                std::thread::spawn(move || browser::window_asked(&app, opener, key, url, size, at));
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { c.add_NewWindowRequested(&handler, &mut token) };
        });
    }

    /// For tests: what pages ask for, and what the blocker says to it.
    fn debug() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("SEEK_DEBUG_BLOCK").is_some())
    }

    /// WebView2 doesn't run Seek's scripts on the page an opened window starts
    /// with (only on a blank one, and on every page after it), so they're put in
    /// once it is there. (As it begins to load they'd still land in the blank one.)
    /// `tab`: it became this tab (a popup window has drain_popup for its messages).
    fn first_page_scripts<R: Runtime>(c: &ICoreWebView2, tab: Option<(AppHandle<R>, u64)>) {
        let first = std::cell::Cell::new(true);
        let ready = DOMContentLoadedEventHandler::create(Box::new(move |sender, _| {
            let Some(c) = sender.filter(|_| first.get()) else { return Ok(()) };
            if read(|p| unsafe { c.Source(p) }).starts_with("about:") {
                return Ok(());
            }
            first.set(false);
            // Each one stops if it is there already.
            let line = if tab.is_some() { include_str!("../scripts/firstpage.js") } else { "" };
            let (quiet, volume) = tab.as_ref().and_then(|(app, id)| browser::with(app, |b| b.get(*id).map(|t| (t.quiet, t.volume)))).unwrap_or((false, 1.0));
            let hold = if quiet { HOLD_JS } else { "" };
            let url = read(|p| unsafe { c.Source(p) });
            let ads = ytads_script(crate::shield::on_for(&url), &[]);
            let all = [hold, line, &volume_script(volume), &ads, FILL_JS, MEDIA_JS, VIDEO_JS, FINDKEY_JS, TYPED_JS, &own_doc_script(&url)].join("\n;\n");
            let (tab, c2) = (tab.clone(), c.clone());
            let there = ExecuteScriptCompletedHandler::create(Box::new(move |_, _| {
                if let Some((app, id)) = tab {
                    listen_first_page(&c2, app, id);
                }
                Ok(())
            }));
            unsafe { c.ExecuteScript(&HSTRING::from(all), &there) }
        }));
        let mut token = 0i64;
        if let Ok(c2) = c.cast::<ICoreWebView2_2>() {
            let _ = unsafe { c2.add_DOMContentLoaded(&ready, &mut token) };
        }
    }

    /// Waits for the next message of a tab's first page (firstpage.js), without
    /// asking again and again. Leaving the page ends it.
    fn listen_first_page<R: Runtime>(c: &ICoreWebView2, app: AppHandle<R>, id: u64) {
        let c2 = c.clone();
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, json| {
            let v = serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default();
            let Some(said) = v["result"]["value"].as_str().filter(|_| res.is_ok()) else { return Ok(()) };
            let said = serde_json::from_str::<serde_json::Value>(said).unwrap_or_default();
            // Only for the page that shows: the tab may have left it just now.
            let shown = read(|p| unsafe { c2.Source(p) });
            let at = said["at"].as_str().unwrap_or("").to_string();
            let same = crate::permissions::origin_of(&at).is_some_and(|o| Some(o) == crate::permissions::origin_of(&shown));
            if !same {
                return Ok(());
            }
            for m in said["m"].as_array().into_iter().flatten() {
                let Some(v) = m.as_str().and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) else { continue };
                if let Some(reply) = heard(&app, id, &v, &at) {
                    let js = format!("chrome.webview.dispatchEvent(new MessageEvent('message',{{data:{reply}}}))");
                    let none = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                    unsafe { c2.ExecuteScript(&HSTRING::from(js), &none) }?;
                }
            }
            listen_first_page(&c2, app, id);
            Ok(())
        }));
        let ask = serde_json::json!({ "expression": "window.__seekLine&&__seekLine()", "awaitPromise": true, "returnByValue": true }).to_string();
        let _ = unsafe { c.CallDevToolsProtocolMethod(&HSTRING::from("Runtime.evaluate"), &HSTRING::from(ask), &done) };
    }

    /// A message from the page a tab shows. What to answer, if anything (JSON).
    fn heard<R: Runtime>(app: &AppHandle<R>, id: u64, v: &serde_json::Value, page: &str) -> Option<String> {
        if debug() {
            eprintln!("message {} from {page}", v["seek"]);
        }
        // Saved passwords, for the site really showing (the tab's own
        // address, never one the page names), and only over https.
        if let Some(reply) = password_message(app, id, v, page, page) {
            return reply;
        }
        page_message(app, id, v, page);
        None
    }

    /// Runs one of Seek's own scripts in a page.
    pub fn run_script<R: Runtime>(wv: &Webview<R>, script: String) {
        let _ = wv.eval(script);
    }

    /// A frame, and the address of the page in it as WebView2 reported it
    /// ("" while it is on its way to another one).
    struct Framed {
        frame: ICoreWebView2Frame,
        page: std::rc::Rc<std::cell::RefCell<String>>,
    }

    impl Framed {
        fn gone(&self) -> bool {
            let mut gone = BOOL(0);
            unsafe { self.frame.IsDestroyed(&mut gone) }.is_err() || gone.as_bool()
        }

        fn new(frame: ICoreWebView2Frame) -> Self {
            let page = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
            if let Ok(f2) = frame.cast::<ICoreWebView2Frame2>() {
                let next = std::rc::Rc::new(std::cell::RefCell::new((0u64, String::new())));
                let (page1, next1) = (page.clone(), next.clone());
                let starting = FrameNavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut nav = 0u64;
                    unsafe { args.NavigationId(&mut nav) }?;
                    *next1.borrow_mut() = (nav, read(|p| unsafe { args.Uri(p) }));
                    page1.borrow_mut().clear();
                    Ok(())
                }));
                let page2 = page.clone();
                let loading = FrameContentLoadingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let (mut nav, mut error) = (0u64, BOOL(0));
                    unsafe { args.NavigationId(&mut nav) }?;
                    unsafe { args.IsErrorPage(&mut error) }?;
                    let next = next.borrow();
                    *page2.borrow_mut() = if next.0 == nav && !error.as_bool() { next.1.clone() } else { String::new() };
                    Ok(())
                }));
                let mut token = 0i64;
                unsafe {
                    let _ = f2.add_NavigationStarting(&starting, &mut token);
                    let _ = f2.add_ContentLoading(&loading, &mut token);
                }
            }
            Framed { frame, page }
        }
    }

    /// Runs the card script in a tab's frames that show a payment company's
    /// page. Decided here, by the frame's real address: what the script finds
    /// inside a frame is up to that frame, so a hostile one could pass itself off.
    pub fn card_frames<R: Runtime>(wv: &Webview<R>, id: u64, script: String) {
        let _ = wv.with_webview(move |_pw| {
            FRAMES.with(|f| {
                let mut f = f.borrow_mut();
                let Some(list) = f.get_mut(&id) else { return };
                list.retain(|fr| !fr.gone());
                for fr in list.iter().filter(|fr| is_payment_page(&fr.page.borrow())) {
                    if let Ok(f2) = fr.frame.cast::<ICoreWebView2Frame2>() {
                        let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = unsafe { f2.ExecuteScript(&HSTRING::from(script.as_str()), &done) };
                    }
                }
            });
        });
    }

    /// The address of the page a message came from, if that is the page showing.
    /// (Frames can be heard here too: they don't speak for the page.)
    fn sender_page(sender: &ICoreWebView2, args: &ICoreWebView2WebMessageReceivedEventArgs) -> Option<String> {
        let page = read(|p| unsafe { args.Source(p) });
        let shown = read(|p| unsafe { sender.Source(p) });
        (crate::permissions::origin_of(&page)? == crate::permissions::origin_of(&shown)?).then_some(page)
    }

    /// A message from a page script, as the JSON value it meant to send.
    fn message_value(args: &ICoreWebView2WebMessageReceivedEventArgs) -> Option<serde_json::Value> {
        let json = read(|p| unsafe { args.WebMessageAsJson(p) });
        let v = serde_json::from_str::<serde_json::Value>(&json).ok()?;
        // Tauri's page script only lets text through postMessage.
        Some(v.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(v))
    }

    /// Password messages from a frame (a sign-in box inside another page).
    fn frame_passwords<R: Runtime>(frame: &ICoreWebView2Frame2, app: AppHandle<R>, id: u64) {
        let handler = FrameWebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
            let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
            let Some(v) = message_value(&args) else { return Ok(()) };
            let page = read(|p| unsafe { args.Source(p) });
            let top = browser::with(&app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
            if v["seek"] == "zoom0" {
                reset_zoom(&app, id, &top);
                return Ok(());
            }
            if let Some(Some(reply)) = password_message(&app, id, &v, &page, &top) {
                if let Ok(f2) = sender.cast::<ICoreWebView2Frame2>() {
                    let _ = unsafe { f2.PostWebMessageAsJson(&HSTRING::from(reply)) };
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        let _ = unsafe { frame.add_WebMessageReceived(&handler, &mut token) };
    }

    /// Saved passwords in a sign-in popup ("Sign in with Google"). It counts
    /// as the tab that opened it: the "Save password?" card shows there.
    pub fn popup_passwords<R: Runtime>(w: &tauri::WebviewWindow<R>, opener: u64) {
        let app = w.app_handle().clone();
        let label = w.label().to_string();
        // Set as soon as the popup starts closing: no more work on its
        // webview from the timer below (WebView2 is being torn down then).
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        {
            let closed = closed.clone();
            w.on_window_event(move |e| {
                if matches!(e, tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed) {
                    closed.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            });
        }
        let _ = w.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let seen = Seen::default();
            let (app_msg, seen_msg) = (app.clone(), seen.clone());
            let handler = WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
                let Some(v) = message_value(&args) else { return Ok(()) };
                if !fresh(&seen_msg, &v) {
                    return Ok(());
                }
                let Some(page) = sender_page(&sender, &args) else { return Ok(()) };
                if let Some(Some(reply)) = password_message(&app_msg, opener, &v, &page, &page) {
                    let _ = unsafe { sender.PostWebMessageAsJson(&HSTRING::from(reply)) };
                }
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { c.add_WebMessageReceived(&handler, &mut token) };
            // A popup that wants the camera...: the same rules, and the card in
            // the window of the page that opened it.
            let app_perm = app.clone();
            let asks = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(a) = args else { return Ok(()) };
                if let Some(w) = app_perm.get_window("main") {
                    let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
                }
                permission_requested(&app_perm, opener, &a)
            }));
            let _ = unsafe { c.add_PermissionRequested(&asks, &mut token) };
            // The popup's first page gets no fill.js and its messages are
            // lost (see drain_popup): Seek puts fill.js in and empties its
            // outbox itself, before each new page (a form sent) and every
            // 200 ms while the popup is open.
            let (app_nav, seen_nav) = (app.clone(), seen.clone());
            let starting = NavigationStartingEventHandler::create(Box::new(move |sender, _| {
                if let Some(c) = sender {
                    drain_popup(&c, app_nav.clone(), opener, seen_nav.clone());
                }
                Ok(())
            }));
            let _ = unsafe { c.add_NavigationStarting(&starting, &mut token) };
            // A sign-in form sent from the first page: the values it really
            // sends (a copy taken while typing could miss the last letter).
            let (app_req, seen_req) = (app.clone(), seen.clone());
            let sent = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let Some(d) = seen_req.draft.lock().unwrap().clone() else { return Ok(()) };
                let req = unsafe { args.Request() }?;
                let url = read(|p| unsafe { req.Uri(p) });
                let query = match read(|p| unsafe { req.Method(p) }).as_str() {
                    "POST" => unsafe { req.Content() }.ok().map(|s| String::from_utf8_lossy(&read_stream(&s)).into_owned()).unwrap_or_default(),
                    _ => tauri::Url::parse(&url).ok().and_then(|u| u.query().map(String::from)).unwrap_or_default(),
                };
                let form: Vec<(String, String)> = tauri::Url::parse(&format!("http://x/?{query}"))
                    .map(|u| u.query_pairs().into_owned().collect())
                    .unwrap_or_default();
                let get = |name: &str| form.iter().find(|(k, _)| !name.is_empty() && k == name).map(|(_, v)| v.clone());
                let Some(pass) = get(&d.pname).filter(|p| !p.is_empty()) else { return Ok(()) };
                seen_req.draft.lock().unwrap().take();
                let user = get(&d.uname).unwrap_or(d.user);
                let v = serde_json::json!({ "seek": "pwsave", "user": user, "pass": pass });
                password_message(&app_req, opener, &v, &d.page, &d.page);
                Ok(())
            }));
            unsafe {
                let _ = c.AddWebResourceRequestedFilter(&HSTRING::from("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT);
                let _ = c.add_WebResourceRequested(&sent, &mut token);
            }
            // Stops when the popup closes, or after 15 minutes.
            std::thread::spawn(move || {
                for _ in 0..(15 * 60 * 5) {
                    std::thread::sleep(Duration::from_millis(200));
                    if closed.load(std::sync::atomic::Ordering::SeqCst) {
                        break;
                    }
                    let Some(w) = app.get_webview_window(&label) else { break };
                    let (app, seen, closed) = (app.clone(), seen.clone(), closed.clone());
                    let _ = w.with_webview(move |pw| {
                        // Checked again on the main thread, where closing happens.
                        if closed.load(std::sync::atomic::Ordering::SeqCst) {
                            return;
                        }
                        if let Some(c) = core(&pw) {
                            drain_popup(&c, app, opener, seen);
                        }
                    });
                }
            });
        });
    }

    /// A popup's state for drain_popup: ids of the messages already handled
    /// (they can come both ways), and the sign-in typed on its first page.
    #[derive(Default)]
    struct PopupState {
        ids: std::sync::Mutex<std::collections::VecDeque<String>>,
        draft: std::sync::Mutex<Option<Draft>>,
    }
    /// Which fields of a popup's first page hold a typed sign-in.
    #[derive(Clone)]
    struct Draft {
        pname: String,
        uname: String,
        user: String,
        page: String,
    }

    /// A request's body (at most 64 KB), put back at the start for sending.
    fn read_stream(s: &windows::Win32::System::Com::IStream) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0u32;
            let hr = unsafe { s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)) };
            if hr.is_err() || n == 0 || out.len() > 65536 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
        let _ = unsafe { s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None) };
        out
    }
    type Seen = std::sync::Arc<PopupState>;
    fn fresh(seen: &Seen, v: &serde_json::Value) -> bool {
        let Some(id) = v["id"].as_str() else { return true };
        let mut s = seen.ids.lock().unwrap();
        if s.iter().any(|x| x == id) {
            return false;
        }
        if s.len() >= 64 {
            s.pop_front();
        }
        s.push_back(id.to_string());
        true
    }

    /// Takes fill.js's waiting messages out of a popup's page and answers them.
    /// WebView2 runs no page scripts on a popup's first page (only on the
    /// blank one window.open makes before it) and drops its messages.
    fn drain_popup<R: Runtime>(c: &ICoreWebView2, app: AppHandle<R>, opener: u64, seen: Seen) {
        let c2 = c.clone();
        let done = ExecuteScriptCompletedHandler::create(Box::new(move |_, json| {
            let v = serde_json::from_str::<serde_json::Value>(&json).unwrap_or_default();
            // Not even the scripts run there: put fill.js in now.
            if v == "missing" {
                let none = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = unsafe { c2.ExecuteScript(&HSTRING::from(FILL_JS), &none) };
                return Ok(());
            }
            let Some(list) = v["m"].as_array().cloned() else { return Ok(()) };
            if list.is_empty() {
                return Ok(());
            }
            // The page they were taken from: the popup may be elsewhere by now.
            let page = v["at"].as_str().unwrap_or("").to_string();
            for m in list {
                let Some(v) = m.as_str().and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) else { continue };
                if v["seek"] == "pwdraft" {
                    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
                    *seen.draft.lock().unwrap() = (!s("pname").is_empty()).then(|| Draft { pname: s("pname"), uname: s("uname"), user: s("user"), page: page.clone() });
                    continue;
                }
                if v["seek"] == "pwsave" {
                    seen.draft.lock().unwrap().take();
                }
                if !fresh(&seen, &v) {
                    continue;
                }
                if let Some(Some(reply)) = password_message(&app, opener, &v, &page, &page) {
                    let js = format!("window.__seekRecv&&__seekRecv({reply})");
                    let none = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                    let _ = unsafe { c2.ExecuteScript(&HSTRING::from(js), &none) };
                }
            }
            Ok(())
        }));
        const DRAIN: &str = "location.protocol!=='https:'&&location.hostname!=='localhost'?null:window.__seekDrain?{at:location.href,m:__seekDrain()}:'missing'";
        let _ = unsafe { c.ExecuteScript(&HSTRING::from(DRAIN), &done) };
    }

    /// Runs a script in a tab's frames (iframes, also other sites' like a
    /// payment box) and returns what each gave back, as JSON, with the frame's
    /// number. `only`: just that frame. Never call on the main thread.
    pub fn eval_frames<R: Runtime>(wv: &Webview<R>, id: u64, script: String, only: Option<usize>, timeout: Duration) -> Vec<(usize, String)> {
        ask_frames(wv, id, script, only, timeout).0
    }

    /// The same, and whether every frame answered.
    fn ask_frames<R: Runtime>(wv: &Webview<R>, id: u64, script: String, only: Option<usize>, timeout: Duration) -> (Vec<(usize, String)>, bool) {
        let (count_tx, count_rx) = mpsc::channel::<usize>();
        let (tx, rx) = mpsc::channel::<(usize, String)>();
        let sent = wv.with_webview(move |_pw| {
            let mut n = 0;
            FRAMES.with(|f| {
                let mut f = f.borrow_mut();
                let Some(list) = f.get_mut(&id) else { return };
                list.retain(|fr| !fr.gone());
                for (i, fr) in list.iter().enumerate() {
                    if only.map_or(false, |o| o != i + 1) {
                        continue;
                    }
                    let Ok(f2) = fr.frame.cast::<ICoreWebView2Frame2>() else { continue };
                    let tx = tx.clone();
                    let done = ExecuteScriptCompletedHandler::create(Box::new(move |res, json| {
                        let _ = tx.send((i + 1, if res.is_ok() { json } else { "null".into() }));
                        Ok(())
                    }));
                    if unsafe { f2.ExecuteScript(&HSTRING::from(script.as_str()), &done) }.is_ok() {
                        n += 1;
                    }
                }
            });
            let _ = count_tx.send(n);
        });
        if sent.is_err() {
            return (vec![], false);
        }
        let Ok(n) = count_rx.recv_timeout(timeout) else { return (vec![], false) };
        let until = std::time::Instant::now() + timeout;
        let mut out = vec![];
        while out.len() < n {
            let left = until.saturating_duration_since(std::time::Instant::now());
            match rx.recv_timeout(left) {
                Ok(r) => out.push(r),
                Err(_) => break,
            }
        }
        out.sort_by_key(|r| r.0);
        let all = out.len() == n;
        (out, all)
    }

    fn kind_name(k: COREWEBVIEW2_PERMISSION_KIND) -> Option<&'static str> {
        Some(match k {
            COREWEBVIEW2_PERMISSION_KIND_CAMERA => "camera",
            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "microphone",
            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "location",
            COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "notifications",
            COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "clipboard",
            COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "sensors",
            COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "downloads",
            COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "files",
            COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "midi",
            COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "fonts",
            COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "windows",
            _ => return None,
        })
    }

    /// Windows' own "Save as" box. None if you cancel.
    pub fn save_dialog(suggested: &str) -> Option<String> {
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
        unsafe {
            let dlg: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let path = std::path::Path::new(suggested);
            if let Some(name) = path.file_name() {
                let _ = dlg.SetFileName(&HSTRING::from(name.to_string_lossy().as_ref()));
            }
            if let Some(dir) = path.parent() {
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir.to_string_lossy().as_ref()), None) {
                    let _ = dlg.SetFolder(&item);
                }
            }
            dlg.Show(None).ok()?;
            let item = dlg.GetResult().ok()?;
            let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    /// Windows' own box to pick a folder. None if you cancel.
    pub fn folder_dialog(owner: Option<windows::Win32::Foundation::HWND>) -> Option<String> {
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
        unsafe {
            let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            dlg.SetOptions(dlg.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            dlg.Show(owner).ok()?;
            let p = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    /// Stops a download (call on the main thread).
    pub fn cancel_download(id: u64) {
        OPS.with(|m| {
            if let Some((op, _)) = m.borrow().get(&id) {
                let _ = unsafe { op.Cancel() };
            }
        });
    }

    /// Is there a page before this one? Never call on the main thread.
    pub fn can_go_back<R: Runtime>(wv: &Webview<R>) -> bool {
        let (tx, rx) = mpsc::channel();
        let _ = wv.with_webview(move |pw| {
            let mut back = BOOL(0);
            if let Some(c) = core(&pw) {
                let _ = unsafe { c.CanGoBack(&mut back) };
            }
            let _ = tx.send(back.as_bool());
        });
        rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }

    /// Nothing has come up in this tab yet.
    fn still_empty(c: &ICoreWebView2) -> bool {
        let mut back = BOOL(0);
        let _ = unsafe { c.CanGoBack(&mut back) };
        !back.as_bool() && matches!(read(|p| unsafe { c.Source(p) }).as_str(), "" | "about:blank")
    }

    /// From a tab that was opened only for it, WebView2 tells nothing more about a
    /// download once it is done with that tab: the file itself does.
    fn unseen_state(did: u64, file: &str, total: i64) -> (&'static str, i64) {
        thread_local!(static GREW: std::cell::RefCell<HashMap<u64, (i64, std::time::Instant)>> = std::cell::RefCell::default());
        let there = std::fs::metadata(file).map_or(0, |m| m.len() as i64);
        let still = GREW.with(|g| {
            let mut g = g.borrow_mut();
            let e = g.entry(did).or_insert((there, std::time::Instant::now()));
            if e.0 != there {
                *e = (there, std::time::Instant::now());
            }
            e.1.elapsed().as_secs()
        });
        let state = match there {
            _ if total > 0 && there == total && still >= 1 => "done",
            // The site didn't say how big it is.
            1.. if total <= 0 && still >= 20 => "done",
            _ if still >= 300 && !crate::downloads::get(did).is_some_and(|d| d.check) => "failed",
            _ => "in_progress",
        };
        if state != "in_progress" {
            GREW.with(|g| g.borrow_mut().remove(&did));
        }
        (state, there)
    }

    /// Reads a download's state and bytes into Seek's list (main thread).
    /// false once it has finished, failed or gone.
    fn poll_download<R: Runtime>(app: &AppHandle<R>, did: u64) -> bool {
        let Some((op, page)) = OPS.with(|m| m.borrow().get(&did).cloned()) else { return false };
        let empty = page.and_then(|c| c.cast::<ICoreWebView2>().ok()).is_some_and(|c| still_empty(&c));
        unsafe {
            let mut s = COREWEBVIEW2_DOWNLOAD_STATE::default();
            if op.State(&mut s).is_err() {
                return true;
            }
            let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
            let _ = op.InterruptReason(&mut reason);
            let state = match s {
                COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => "done",
                COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED => "cancelled",
                COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => "failed",
                _ => "in_progress",
            };
            let file = read(|p| op.ResultFilePath(p));
            let (mut r, mut t) = (0i64, 0i64);
            let _ = op.BytesReceived(&mut r);
            let _ = op.TotalBytesToReceive(&mut t);
            let (state, r) = if empty && state == "in_progress" { unseen_state(did, &file, t) } else { (state, r) };
            if debug() {
                eprintln!("download {did}: {state} {r} of {t}, only that: {empty}");
            }
            let before = crate::downloads::get(did);
            crate::downloads::update(did, |d| {
                d.state = state.to_string();
                d.received = r.max(0) as u64;
                if t > 0 {
                    d.total = t as u64;
                }
                if !file.is_empty() {
                    d.file = file.clone();
                }
            });
            if !file.is_empty() && state == "in_progress" {
                take_early(app, did, &file);
            }
            let after = crate::downloads::get(did);
            if state != "in_progress" {
                OPS.with(|m| m.borrow_mut().remove(&did));
                if let (true, Some(d)) = (debug(), &after) {
                    eprintln!("download in tab {} ended: {}, empty: {empty}", d.tab, d.state);
                }
                if let (true, Some(d)) = (empty, &after) {
                    browser::only_a_download(app, d.tab, true);
                }
            }
            let moved = match (&before, &after) {
                (Some(b), Some(a)) => b.state != a.state || b.received != a.received || b.total != a.total,
                _ => true,
            };
            if moved {
                crate::downloads::changed(app);
            }
            state == "in_progress"
        }
    }

    /// Answers "Keep this file?" for a program (main thread). Keep: Windows' file
    /// type warning is skipped and the download finishes. Delete: it is cancelled.
    /// With no held check (older WebView2), WebView2's own box is the fallback.
    pub fn confirm_download<R: Runtime>(app: &AppHandle<R>, id: u64, keep: bool) {
        if let Some((args, deferral)) = CHECKS.with(|m| m.borrow_mut().remove(&id)) {
            unsafe {
                let _ = if keep { args.SetSuppressDefaultPolicy(true) } else { args.SetCancelSave(true) };
                let _ = deferral.Complete();
            }
            crate::downloads::update(id, |d| d.check = false);
            crate::downloads::changed(app);
            return;
        }
        OPS.with(|m| {
            if let Some((op, wv)) = m.borrow().get(&id) {
                unsafe {
                    if !keep {
                        let _ = op.Cancel();
                    } else if let Some(wv) = wv {
                        BOX_ASKED.with(|b| b.set(true));
                        let _ = wv.OpenDefaultDownloadDialog();
                    }
                }
            }
        });
    }

    fn ext_of(path: &str) -> String {
        std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
    }

    /// File types Windows asks "Keep this file?" about.
    fn is_program(ext: &str) -> bool {
        matches!(
            ext,
            "exe" | "msi" | "msix" | "msixbundle" | "appx" | "appinstaller" | "bat" | "cmd" | "com" | "scr" | "ps1"
                | "vbs" | "vbe" | "js" | "jse" | "wsf" | "hta" | "jar" | "dll" | "reg" | "lnk" | "cpl" | "msc" | "pif"
        )
    }

    /// A held check for this download that came before it was listed.
    fn take_early<R: Runtime>(app: &AppHandle<R>, did: u64, path: &str) {
        let key = path.to_lowercase();
        let found = EARLY.with(|v| {
            let mut v = v.borrow_mut();
            v.iter().position(|(p, ..)| *p == key).map(|i| v.remove(i))
        });
        if let Some((_, args, deferral)) = found {
            CHECKS.with(|m| m.borrow_mut().insert(did, (args, deferral)));
            crate::downloads::update(did, |d| d.check = true);
            crate::downloads::changed(app);
        }
    }

    /// A page asks for the camera, location...: your saved answer, or a card.
    /// WebView2 would also save the answer itself, and then stop asking Seek,
    /// so "once" would last and Settings couldn't take it back: turned off.
    fn permission_requested<R: Runtime>(app: &AppHandle<R>, tab: u64, args: &ICoreWebView2PermissionRequestedEventArgs) -> windows::core::Result<()> {
        unsafe {
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            let Some(k) = kind_name(kind) else { return Ok(()) };
            if let Ok(a) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                a.SetSavesInProfile(false)?;
            }
            let url = read(|p| args.Uri(p));
            let (space, private) = browser::logins_of(app, tab);
            let p = crate::permissions::Pending { origin: crate::permissions::origin_of(&url).unwrap_or_default(), kind: k.into(), space, private, tab };
            let host = crate::sites::host_of(&url);
            match crate::permissions::check(&p) {
                Some(true) => {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                    media_in_use(app, tab, &host, k);
                }
                Some(false) => args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?,
                // The AI chat's window has no column for Seek's card.
                None if tab == crate::assistant::ID && crate::assistant::standalone() => {
                    let deferral = args.GetDeferral()?;
                    let rid = crate::permissions::wait(p.clone());
                    PERMS.with(|m| m.borrow_mut().insert(rid, (args.clone(), deferral)));
                    crate::assistant::ask_permission(app, rid, p);
                }
                None => {
                    let deferral = args.GetDeferral()?;
                    let choices = crate::permissions::choices(&p);
                    let shown = p.origin.strip_prefix("https://").unwrap_or(&p.origin).to_string();
                    let rid = crate::permissions::wait(p);
                    PERMS.with(|m| m.borrow_mut().insert(rid, (args.clone(), deferral)));
                    browser::emit_tab(app, tab, "permission", serde_json::json!({
                        "id": rid, "tabId": tab, "host": shown, "kind": k, "what": crate::permissions::wording(k), "choices": choices, "private": private
                    }));
                }
            }
        }
        Ok(())
    }

    /// Answers waiting requests, and takes their cards away.
    pub fn answer_permissions<R: Runtime>(app: &AppHandle<R>, settled: Vec<(u64, bool, crate::permissions::Pending)>) {
        if settled.is_empty() {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let ids: Vec<u64> = settled.iter().map(|s| s.0).collect();
            for (id, allow, p) in settled {
                let Some((args, deferral)) = PERMS.with(|m| m.borrow_mut().remove(&id)) else { continue };
                unsafe {
                    let _ = args.SetState(if allow { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
                    let _ = deferral.Complete();
                }
                if allow {
                    media_in_use(&handle, p.tab, &crate::sites::host_of(&p.origin), &p.kind);
                }
            }
            browser::emit_all(&handle, "permission-gone", serde_json::json!({ "ids": ids }));
        });
    }

    /// Requests whose page is gone: turned down, cards taken away.
    pub fn drop_permissions<R: Runtime>(app: &AppHandle<R>, ids: Vec<u64>) {
        if ids.is_empty() {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            for id in &ids {
                if let Some((args, deferral)) = PERMS.with(|m| m.borrow_mut().remove(id)) {
                    unsafe {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                        let _ = deferral.Complete();
                    }
                }
            }
            browser::emit_all(&handle, "permission-gone", serde_json::json!({ "ids": ids }));
        });
    }

    /// Spaces (by their logins) whose WebView2 profile holds the same answers as Seek.
    static MIRRORED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// An answer changed: puts it in the WebView2 profile too, now if a tab of
    /// that space is open, else when the next one opens.
    pub fn mirror_permissions<R: Runtime>(app: &AppHandle<R>, space: &str) {
        MIRRORED.lock().unwrap().retain(|s| s != space);
        let open = browser::with(app, |b| b.tabs.iter().map(|t| t.id).chain([crate::assistant::ID]).collect::<Vec<_>>());
        for id in open {
            let (s, private) = browser::logins_of(app, id);
            if private || s != space {
                continue;
            }
            if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
                mirror(&wv, s);
                return;
            }
        }
    }

    /// WebView2's own list of answers, made the same as Seek's. Pages read
    /// "are notifications allowed?" from it before they ask, so saved
    /// notification answers go in; anything else for the kinds Seek asks about
    /// (left there by earlier versions) goes, so that Seek decides.
    fn mirror<R: Runtime>(wv: &Webview<R>, space: String) {
        {
            let mut done = MIRRORED.lock().unwrap();
            if done.contains(&space) {
                return;
            }
            done.push(space.clone());
        }
        let _ = wv.with_webview(move |pw| {
            let Some(p) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_13>().ok()).and_then(|c| unsafe { c.Profile() }.ok()).and_then(|p| p.cast::<ICoreWebView2Profile4>().ok()) else { return };
            let profile = p.clone();
            let put = move |kind: COREWEBVIEW2_PERMISSION_KIND, origin: &str, state: COREWEBVIEW2_PERMISSION_STATE| {
                let h = SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(())));
                let _ = unsafe { profile.SetPermissionState(kind, &HSTRING::from(origin), state, &h) };
            };
            let handler = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
                let wanted = crate::permissions::saved_for(&space, "notifications");
                if let Some(list) = list {
                    let mut n = 0u32;
                    unsafe { list.Count(&mut n)? };
                    for i in 0..n {
                        let Ok(e) = (unsafe { list.GetValueAtIndex(i) }) else { continue };
                        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                        unsafe { e.PermissionKind(&mut kind)? };
                        let origin = read(|p| unsafe { e.PermissionOrigin(p) });
                        let Some(o) = crate::permissions::origin_of(&origin).filter(|o| o.starts_with("http")) else { continue };
                        let keep = kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS && wanted.iter().any(|w| w.0 == o);
                        if kind_name(kind).is_some() && !keep {
                            put(kind, &origin, COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                        }
                    }
                }
                for (origin, allow) in &wanted {
                    put(COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, origin, if *allow { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
                }
                Ok(())
            }));
            let _ = unsafe { p.GetNonDefaultPermissionSettings(&handler) };
        });
    }

    // ---- browser extensions (the profile of your pages: interface.rs)

    fn profile7<R: Runtime>(wv: &Webview<R>, f: impl FnOnce(ICoreWebView2Profile7) + Send + 'static) -> std::result::Result<(), String> {
        wv.with_webview(move |pw| {
            if let Some(p) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_13>().ok()).and_then(|c| unsafe { c.Profile() }.ok()).and_then(|p| p.cast::<ICoreWebView2Profile7>().ok()) {
                f(p);
            }
        })
        .map_err(|e| e.to_string())
    }

    #[derive(Debug, Clone, serde::Serialize)]
    pub struct ExtensionInfo {
        pub id: String,
        pub name: String,
        pub enabled: bool,
    }

    fn info(e: &ICoreWebView2BrowserExtension) -> ExtensionInfo {
        let id = read(|p| unsafe { e.Id(p) });
        let name = read(|p| unsafe { e.Name(p) });
        let mut on = BOOL(0);
        let _ = unsafe { e.IsEnabled(&mut on) };
        ExtensionInfo { id, name, enabled: on.as_bool() }
    }

    /// Installs an unpacked extension folder. Off the main thread only.
    pub fn add_extension<R: Runtime>(wv: &Webview<R>, dir: String) -> std::result::Result<ExtensionInfo, String> {
        let (tx, rx) = mpsc::channel();
        profile7(wv, move |p| {
            let done = tx.clone();
            let h = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |res, ext| {
                let _ = done.send(match (res, ext) {
                    (Ok(()), Some(e)) => Ok(info(&e)),
                    (Err(e), _) => Err(e.message().to_string()),
                    _ => Err("WebView2 didn't add it.".to_string()),
                });
                Ok(())
            }));
            if let Err(e) = unsafe { p.AddBrowserExtension(&HSTRING::from(dir.as_str()), &h) } {
                let _ = tx.send(Err(e.message().to_string()));
            }
        })?;
        rx.recv_timeout(Duration::from_secs(30)).map_err(|_| "WebView2 didn't answer.".to_string())?
    }

    fn with_extensions<R: Runtime, T: Send + 'static>(
        wv: &Webview<R>,
        f: impl FnOnce(Vec<ICoreWebView2BrowserExtension>) -> T + Send + 'static,
    ) -> std::result::Result<T, String> {
        let (tx, rx) = mpsc::channel();
        profile7(wv, move |p| {
            let done = tx.clone();
            let h = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |res, list| {
                let mut v = vec![];
                if let (Ok(()), Some(list)) = (res, list) {
                    let mut n = 0u32;
                    let _ = unsafe { list.Count(&mut n) };
                    for i in 0..n {
                        if let Ok(e) = unsafe { list.GetValueAtIndex(i) } {
                            v.push(e);
                        }
                    }
                }
                let _ = done.send(f(v));
                Ok(())
            }));
            if unsafe { p.GetBrowserExtensions(&h) }.is_err() {
                drop(tx);
            }
        })?;
        rx.recv_timeout(Duration::from_secs(15)).map_err(|_| "Extensions aren't available.".to_string())
    }

    pub fn list_extensions<R: Runtime>(wv: &Webview<R>) -> std::result::Result<Vec<ExtensionInfo>, String> {
        with_extensions(wv, |v| v.iter().map(info).collect())
    }

    pub fn remove_extension<R: Runtime>(wv: &Webview<R>, id: String) -> std::result::Result<(), String> {
        with_extensions(wv, move |v| {
            for e in v {
                if info(&e).id == id {
                    let h = BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(())));
                    let _ = unsafe { e.Remove(&h) };
                }
            }
        })
    }

    pub fn enable_extension<R: Runtime>(wv: &Webview<R>, id: String, on: bool) -> std::result::Result<(), String> {
        with_extensions(wv, move |v| {
            for e in v {
                if info(&e).id == id {
                    let h = BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())));
                    let _ = unsafe { e.Enable(on, &h) };
                }
            }
        })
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

    /// Freezes a page. False if WebView2 wouldn't, which it does for a page that
    /// is busy (a call, a download...). Never call on the main thread.
    pub fn suspend<R: Runtime>(wv: &Webview<R>) -> bool {
        let (tx, rx) = mpsc::channel();
        let asked = wv.with_webview(move |pw| {
            let _ = unsafe { pw.controller().SetIsVisible(false) };
            if let Some(c3) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_3>().ok()) {
                let done = TrySuspendCompletedHandler::create(Box::new(move |r, ok| {
                    let _ = tx.send(r.is_ok() && ok);
                    Ok(())
                }));
                let _ = unsafe { c3.TrySuspend(&done) };
            }
        });
        asked.is_ok() && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }

    /// Whether something is typed on the page (or in its frames) that a reload
    /// would lose; also true when the page doesn't answer. Ask before freezing
    /// it: a frozen page can't. Never call on the main thread.
    pub fn has_draft<R: Runtime>(wv: &Webview<R>, id: u64) -> bool {
        ask_page(wv, id, DRAFT_JS)
    }

    /// Is a call going on (WebRTC)? Windows freezes some of them all the same.
    /// Many sites make a connection and never use it, to tell browsers apart:
    /// only ones that are connected count. A page can't notice being asked.
    /// Never call on the main thread.
    pub fn in_call<R: Runtime>(wv: &Webview<R>) -> bool {
        let ask = |method: &str, params: serde_json::Value| -> Option<serde_json::Value> {
            serde_json::from_str(&cdp(wv, method, params.to_string(), Duration::from_secs(3)).ok()?).ok()
        };
        let none = serde_json::json!({});
        let _ = ask("Performance.enable", none.clone());
        let counts = ask("Performance.getMetrics", none.clone());
        let _ = ask("Performance.disable", none);
        let any = counts.and_then(|c| c["metrics"].as_array()?.iter().find(|m| m["name"] == "RTCPeerConnections")?["value"].as_f64());
        if any.unwrap_or(0.0) < 1.0 {
            return false;
        }
        let group = serde_json::json!({ "objectGroup": "seek-call" });
        let connected = (|| {
            let kind = ask("Runtime.evaluate", serde_json::json!({ "expression": "RTCPeerConnection.prototype", "objectGroup": "seek-call" }))?;
            let all = ask("Runtime.queryObjects", serde_json::json!({ "prototypeObjectId": kind["result"]["objectId"], "objectGroup": "seek-call" }))?;
            let said = ask("Runtime.callFunctionOn", serde_json::json!({ "objectId": all["objects"]["objectId"], "returnByValue": true,
                "functionDeclaration": "function(){return this.some((c)=>c.connectionState==='connected'||c.connectionState==='connecting')}" }))?;
            said["result"]["value"].as_bool()
        })();
        let _ = ask("Runtime.releaseObjectGroup", group);
        connected.unwrap_or(false)
    }

    /// Whether closing the page would lose something: typed text, or the page
    /// itself objects (beforeunload), or a call. Wakes a frozen page to ask it.
    /// Never call on the main thread.
    pub fn wants_to_stay<R: Runtime>(wv: &Webview<R>, id: u64) -> bool {
        let _ = wv.with_webview(|pw| {
            if let Some(c3) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_3>().ok()) {
                let _ = unsafe { c3.Resume() };
            }
        });
        ask_page(wv, id, DRAFT_JS) || ask_page(wv, id, LEAVE_JS) || in_call(wv)
    }

    /// Asks the page and its frames a yes-or-no question; no answer counts as yes.
    fn ask_page<R: Runtime>(wv: &Webview<R>, id: u64, question: &'static str) -> bool {
        let (tx, rx) = mpsc::channel::<String>();
        let asked = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let done = ExecuteScriptCompletedHandler::create(Box::new(move |res, json| {
                let _ = tx.send(if res.is_ok() { json } else { String::new() });
                Ok(())
            }));
            let _ = unsafe { c.ExecuteScript(&HSTRING::from(question), &done) };
        });
        if asked.is_err() || rx.recv_timeout(Duration::from_secs(2)).map_or(true, |a| a != "false") {
            return true;
        }
        let (answers, all) = ask_frames(wv, id, question.into(), None, Duration::from_secs(2));
        !all || answers.iter().any(|(_, a)| a != "false")
    }

    /// Loads the page again and notes what goes wrong on it, for as long as this
    /// webview lives (trouble.rs).
    pub fn reload_watched<R: Runtime>(wv: &Webview<R>, id: u64) {
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let me = (id, this(&c));
            {
                let mut w = WATCHED.lock().unwrap();
                if w.contains(&me) {
                    let _ = unsafe { c.Reload() };
                    return;
                }
                w.retain(|(t, _)| *t != id);
                w.push(me);
            }
            let c3 = c.clone();
            let ready = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| unsafe { c3.Reload() }));
            let _ = unsafe { c.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(include_str!("../scripts/trouble.js")), &ready) };
        });
    }

    // ---- the ad blocker: which page a request belongs to

    /// WebView2 tells neither which frame a request comes from nor whether a
    /// document is the page or a frame in it. So Seek notes where a tab and its
    /// frames go.
    #[derive(Default)]
    struct FrameSites {
        /// Where the tab itself goes.
        top: String,
        /// Frames on their way.
        loading: Vec<String>,
        /// Sites (origins) that have had a frame on this page.
        sites: Vec<String>,
    }

    impl FrameSites {
        /// Is this document a frame's? Unknown ones count as the page's, which
        /// is never blocked.
        fn loads(&self, url: &str) -> bool {
            url != self.top && self.loading.iter().any(|u| u == url)
        }
    }

    fn watch_frames(c: &ICoreWebView2) -> std::rc::Rc<std::cell::RefCell<FrameSites>> {
        let frames = std::rc::Rc::new(std::cell::RefCell::new(FrameSites::default()));
        // As the request has it: without the part after "#".
        let target = |args: &ICoreWebView2NavigationStartingEventArgs| {
            let mut u = read(|p| unsafe { args.Uri(p) });
            u.truncate(u.find('#').unwrap_or(u.len()));
            u
        };
        let f = frames.clone();
        let top = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(args) = args {
                f.borrow_mut().top = target(&args);
            }
            Ok(())
        }));
        // A new page: the old one's frames are gone. (Not when it sets off:
        // it may turn out to be a download.)
        let f = frames.clone();
        let fresh = ContentLoadingEventHandler::create(Box::new(move |_, _| {
            let mut f = f.borrow_mut();
            f.loading.clear();
            f.sites.clear();
            Ok(())
        }));
        let f = frames.clone();
        let frame = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(url) = args.map(|a| target(&a)) else { return Ok(()) };
            let Some(site) = crate::permissions::origin_of(&url) else { return Ok(()) };
            let mut f = f.borrow_mut();
            if !f.sites.contains(&site) {
                f.sites.push(site);
            }
            if !f.loading.contains(&url) {
                // Ad boxes load new frames for as long as the page is open.
                if f.loading.len() >= 64 {
                    f.loading.remove(0);
                }
                f.loading.push(url);
            }
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = c.add_NavigationStarting(&top, &mut token);
            let _ = c.add_ContentLoading(&fresh, &mut token);
            let _ = c.add_FrameNavigationStarting(&frame, &mut token);
        }
        frames
    }

    // ---- uploads: a tab that sends something big stays awake until it's through

    /// Requests smaller than this are over in a moment.
    const BIG: i64 = 256 * 1024;

    /// (tab, address, since when)
    static SENDING: Mutex<Vec<(u64, String, std::time::Instant)>> = Mutex::new(Vec::new());

    /// Tabs that are sending something big. One the page gave up on never
    /// answers, so after an hour it doesn't count any more.
    pub fn sending() -> Vec<u64> {
        let mut s = SENDING.lock().unwrap();
        s.retain(|(_, _, at)| at.elapsed().as_secs() < 3600);
        s.iter().map(|(id, ..)| *id).collect()
    }

    /// How much a request sends, in bytes.
    fn body_size(req: &ICoreWebView2WebResourceRequest) -> i64 {
        use windows::Win32::System::Com::{STATFLAG_NONAME, STATSTG};
        let Ok(body) = (unsafe { req.Content() }) else { return 0 };
        let mut st = STATSTG::default();
        if unsafe { body.Stat(&mut st, STATFLAG_NONAME) }.is_ok() { st.cbSize as i64 } else { 0 }
    }

    /// Notes a big request.
    fn note_upload(id: u64, url: &str) {
        SENDING.lock().unwrap().push((id, url.to_string(), std::time::Instant::now()));
    }

    /// Tabs whose failed requests are noted (trouble.rs), with their webview: a
    /// tab that slept has a new one.
    static WATCHED: Mutex<Vec<(u64, isize)>> = Mutex::new(Vec::new());

    fn this(c: &ICoreWebView2) -> isize {
        windows::core::Interface::as_raw(c) as isize
    }

    /// Hears every answer a page gets: an upload is through, or something failed.
    /// (There from the start: the answer to a request that is already on its way
    /// never comes to a listener added later.)
    fn hear_answers(c: &ICoreWebView2, id: u64) {
        let Ok(c2) = c.cast::<ICoreWebView2_2>() else { return };
        let me = this(c);
        let answered = WebResourceResponseReceivedEventHandler::create(Box::new(move |sender, args| {
            let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
            let sends = SENDING.lock().unwrap().iter().any(|(t, ..)| *t == id);
            let watched = WATCHED.lock().unwrap().contains(&(id, me));
            if !sends && !watched {
                return Ok(());
            }
            let url = read(|p| unsafe { args.Request()?.Uri(p) });
            if sends {
                let mut s = SENDING.lock().unwrap();
                if let Some(i) = s.iter().position(|(t, u, _)| *t == id && *u == url) {
                    s.remove(i);
                }
            }
            if watched {
                let mut status = 0;
                unsafe { args.Response()?.StatusCode(&mut status) }?;
                if status >= 400 {
                    crate::trouble::failed(id, &read(|p| unsafe { sender.Source(p) }), &url, status);
                }
            }
            Ok(())
        }));
        // Another page: the old one's uploads are over, however they ended.
        let left = ContentLoadingEventHandler::create(Box::new(move |_, _| {
            SENDING.lock().unwrap().retain(|(t, ..)| *t != id);
            Ok(())
        }));
        let mut token = 0i64;
        unsafe {
            let _ = c2.add_WebResourceResponseReceived(&answered, &mut token);
            let _ = c.add_ContentLoading(&left, &mut token);
        }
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

    /// A full-size picture of the page as it is on screen now (JPEG, base64),
    /// for the interface to show in its place while a menu covers it.
    pub fn capture<R: Runtime>(wv: &Webview<R>, done: impl FnOnce(Option<String>) + Send + 'static) {
        let params = serde_json::json!({ "format": "jpeg", "quality": 82, "optimizeForSpeed": true, "captureBeyondViewport": false }).to_string();
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return done(None) };
            let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, json| {
                let data = res.ok().and_then(|_| serde_json::from_str::<serde_json::Value>(&json).ok()).and_then(|v| v["data"].as_str().map(String::from));
                done(data);
                Ok(())
            }));
            let _ = unsafe { c.CallDevToolsProtocolMethod(&HSTRING::from("Page.captureScreenshot"), &HSTRING::from(params), &handler) };
        });
    }

    /// Takes a small picture of a tab's page for the hover preview, without
    /// waiting (crate::preview keeps it). `w`, `h`: the page's size in CSS pixels.
    pub fn thumbnail<R: Runtime>(wv: &Webview<R>, id: u64, w: f64, h: f64) {
        if w < 50.0 || h < 50.0 {
            return;
        }
        // No "clip"/"scale": a scaled capture makes Chromium shrink the page for a
        // moment, and that could stay on screen (the page drawn tiny in a corner).
        // The full-size picture is shrunk by the card instead.
        let params = serde_json::json!({ "format": "jpeg", "quality": 45, "optimizeForSpeed": true, "captureBeyondViewport": false }).to_string();
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, json| {
                if res.is_ok() {
                    if let Some(data) = serde_json::from_str::<serde_json::Value>(&json).ok().and_then(|v| v["data"].as_str().map(String::from)) {
                        crate::preview::keep(id, data);
                    }
                }
                Ok(())
            }));
            let _ = unsafe { c.CallDevToolsProtocolMethod(&HSTRING::from("Page.captureScreenshot"), &HSTRING::from(params), &done) };
        });
    }

    /// A small floating webview (the Island dock): rounded to `radius` and kept
    /// above the pages. `size` in physical pixels.
    pub fn float_on_top<R: Runtime>(wv: &Webview<R>, size: (i32, i32), radius: i32) {
        let _ = wv.with_webview(move |pw| unsafe {
            use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
            use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
            let mut hwnd = windows::Win32::Foundation::HWND::default();
            if pw.controller().ParentWindow(&mut hwnd).is_err() || hwnd.0.is_null() {
                return;
            }
            let rgn = CreateRoundRectRgn(0, 0, size.0 + 1, size.1 + 1, radius * 2, radius * 2);
            let _ = SetWindowRgn(hwnd, Some(rgn), true);
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        });
    }

    /// Which WebView2 page process draws each tab (by the tab's main frame),
    /// from WebView2's own process list. Never call on the main thread.
    pub fn page_processes<R: Runtime>(app: &AppHandle<R>) -> HashMap<u64, u32> {
        let frames: HashMap<u32, u64> = MAIN_FRAMES.lock().unwrap().iter().flatten().map(|(t, f)| (*f, *t)).collect();
        let Some(ui) = app.get_webview("ui") else { return HashMap::new() };
        let (tx, rx) = mpsc::channel::<HashMap<u64, u32>>();
        let _ = ui.with_webview(move |pw| {
            let Ok(env) = pw.environment().cast::<ICoreWebView2Environment13>() else {
                let _ = tx.send(HashMap::new());
                return;
            };
            let done = tx.clone();
            let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_res, list| {
                let mut out = HashMap::new();
                if let Some(list) = list { unsafe {
                    let mut n = 0u32;
                    let _ = list.Count(&mut n);
                    for i in 0..n {
                        let Ok(info) = list.GetValueAtIndex(i) else { continue };
                        let mut pid = 0i32;
                        if info.ProcessInfo().and_then(|p| p.ProcessId(&mut pid)).is_err() {
                            continue;
                        }
                        // The collection stays alive while its iterator is used
                        // (the iterator doesn't keep it: dropping it first crashed).
                        let Ok(frames_of) = info.AssociatedFrameInfos() else { continue };
                        let Ok(it) = frames_of.GetIterator() else { continue };
                        let mut has = BOOL(0);
                        while it.HasCurrent(&mut has).is_ok() && has.as_bool() {
                            if let Some(f2) = it.GetCurrent().ok().and_then(|f| f.cast::<ICoreWebView2FrameInfo2>().ok()) {
                                let mut id = 0u32;
                                if f2.FrameId(&mut id).is_ok() {
                                    if let Some(tab) = frames.get(&id) {
                                        out.insert(*tab, pid as u32);
                                    }
                                }
                            }
                            let mut more = BOOL(0);
                            if it.MoveNext(&mut more).is_err() || !more.as_bool() {
                                break;
                            }
                        }
                    }
                } }
                let _ = done.send(out);
                Ok(())
            }));
            if unsafe { env.GetProcessExtendedInfos(&handler) }.is_err() {
                let _ = tx.send(HashMap::new());
            }
        });
        rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default()
    }

    /// A process's private memory in bytes (what Task Manager shows).
    pub fn process_memory(pid: u32) -> u64 {
        use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, false, pid) else { return 0 };
            let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            let ok = K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb).as_bool();
            let _ = windows::Win32::Foundation::CloseHandle(h);
            if ok { c.PrivateUsage as u64 } else { 0 }
        }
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

    /// A popup window closes when its page calls window.close() (otherwise
    /// WebView2 empties the page and leaves a blank window behind).
    pub fn close_with_page<R: Runtime>(w: &tauri::WebviewWindow<R>) {
        let win = w.clone();
        let _ = w.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                let _ = win.close();
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { c.add_WindowCloseRequested(&handler, &mut token) };
        });
    }

    /// What a page of a window that isn't a tab tells Seek (extpopup.js).
    pub fn on_message<R: Runtime>(w: &tauri::WebviewWindow<R>, f: impl Fn(serde_json::Value) + Send + 'static) {
        let _ = w.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(v) = args.as_ref().and_then(message_value) {
                    f(v);
                }
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { c.add_WebMessageReceived(&handler, &mut token) };
        });
    }

    /// Round corners for a window without a frame (Windows 11; 10 has none).
    pub fn rounded<R: Runtime>(w: &tauri::WebviewWindow<R>) {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
        let Ok(h) = w.hwnd() else { return };
        let round = DWMWCP_ROUND;
        let _ = unsafe { DwmSetWindowAttribute(windows::Win32::Foundation::HWND(h.0 as _), DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4) };
    }

    /// Is this window in front, or a dialog of its own (choosing a file)?
    pub fn has_front<R: Runtime>(w: &tauri::WebviewWindow<R>) -> bool {
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindow, GW_OWNER};
        let Ok(mine) = w.hwnd() else { return false };
        let mut at = unsafe { GetForegroundWindow() };
        for _ in 0..8 {
            if at.0 as usize == mine.0 as usize {
                return true;
            }
            match unsafe { GetWindow(at, GW_OWNER) } {
                Ok(owner) if !owner.is_invalid() => at = owner,
                _ => return false,
            }
        }
        false
    }

    /// An extension says where its window goes and how big it is (chrome.windows):
    /// WebView2 then moves the page about inside Seek's window instead, half or all
    /// of it out of sight. So the page goes back to its corner, and the window
    /// takes the size it asked for. For as long as the window is there: it may ask again.
    pub fn stay_in_place<R: Runtime>(w: &tauri::WebviewWindow<R>) {
        use windows::Win32::Foundation::{POINT, RECT};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindow, GetWindowRect, SetWindowPos, GW_CHILD, SWP_NOACTIVATE, SWP_NOZORDER};
        let (app, label) = (w.app_handle().clone(), w.label().to_string());
        // Only the size is off: maybe the window is just being resized. Twice running: no.
        let odd = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        std::thread::spawn(move || {
            for n in 0u32.. {
                std::thread::sleep(Duration::from_millis(if n < 50 { 100 } else { 1000 }));
                let Some(w) = app.get_webview_window(&label) else { return };
                let (win, odd) = (w.clone(), odd.clone());
                let _ = w.with_webview(move |pw| unsafe {
                    let c = pw.controller();
                    let (mut frame, mut room, mut corner) = (Default::default(), RECT::default(), POINT::default());
                    if c.ParentWindow(&mut frame).is_err() || GetClientRect(frame, &mut room).is_err() || !ClientToScreen(frame, &mut corner).as_bool() || room.right == 0 || room.bottom == 0 {
                        return;
                    }
                    // WebView2's windows lie in one another; an inner one is the one that moves.
                    let (mut inner, mut at) = (vec![], frame);
                    while let Ok(next) = GetWindow(at, GW_CHILD) {
                        inner.push(next);
                        at = next;
                    }
                    let off = inner.iter().find_map(|h| {
                        let mut r = RECT::default();
                        GetWindowRect(*h, &mut r).ok()?;
                        let (moved, size) = ((r.left, r.top) != (corner.x, corner.y), (r.right - r.left, r.bottom - r.top));
                        (moved || size != (room.right, room.bottom)).then_some((moved, size))
                    });
                    let Some((moved, (mut width, mut height))) = off else {
                        odd.store(false, std::sync::atomic::Ordering::Relaxed);
                        return;
                    };
                    if !odd.swap(true, std::sync::atomic::Ordering::Relaxed) && !moved {
                        return;
                    }
                    (width, height) = (width.max(260), height.max(180));
                    if let Ok(Some(m)) = win.current_monitor() {
                        width = width.min(m.size().width as i32 - 20);
                        height = height.min(m.size().height as i32 - 90);
                    }
                    let _ = win.set_size(tauri::PhysicalSize::new(width as u32, height as u32));
                    let _ = GetClientRect(frame, &mut room);
                    let _ = c.SetBounds(room);
                    for h in inner {
                        let _ = SetWindowPos(h, None, 0, 0, room.right, room.bottom, SWP_NOACTIVATE | SWP_NOZORDER);
                    }
                });
            }
        });
    }

    /// The full screen key in a window that isn't Seek's own: a popup, an extension's.
    pub fn full_screen_key<R: Runtime>(w: &tauri::WebviewWindow<R>) {
        let (app, label) = (w.app_handle().clone(), w.label().to_string());
        let _ = w.with_webview(move |pw| {
            let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                if let Some((crate::browser::Shortcut::FullScreen, again)) = pressed(&args)? {
                    unsafe { args.SetHandled(true)? };
                    if !again {
                        browser::toggle_full(&app, &label);
                    }
                }
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { pw.controller().add_AcceleratorKeyPressed(&keys, &mut token) };
        });
    }

    fn task_manager_key(args: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> windows::core::Result<bool> {
        let (mut kind, mut vk) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0u32);
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut vk)?;
        }
        Ok(kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && vk == VK_ESCAPE.0 as u32 && down(VK_SHIFT) && !down(VK_CONTROL))
    }

    /// The shortcut (keys.rs) a key press is, and whether the key is only being held down.
    fn pressed(args: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> windows::core::Result<Option<(crate::browser::Shortcut, bool)>> {
        let (mut kind, mut vk, mut state) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0u32, COREWEBVIEW2_PHYSICAL_KEY_STATUS::default());
        unsafe {
            args.KeyEventKind(&mut kind)?;
            args.VirtualKey(&mut vk)?;
            args.PhysicalKeyStatus(&mut state)?;
        }
        // Alt combinations arrive as "system" keys.
        if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
            return Ok(None);
        }
        let mods = (down(VK_CONTROL) as u32) * crate::keys::CTRL
            | (down(VK_SHIFT) as u32) * crate::keys::SHIFT
            | (down(VK_MENU) as u32) * crate::keys::ALT;
        // Your shortcuts (keys.rs); Ctrl with Alt is AltGr on many
        // keyboards, so only exact matches are taken from the page.
        if !crate::keys::could_be(vk, mods) {
            return Ok(None);
        }
        Ok(crate::keys::lookup(vk, mods).map(|key| (key, state.WasKeyDown.as_bool())))
    }

    /// Hands a message to Seek's own script in a page (fill.js).
    pub fn post_json<R: Runtime>(wv: &Webview<R>, json: String) {
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let _ = unsafe { c.PostWebMessageAsJson(&HSTRING::from(json)) };
        });
    }

    /// A password or a card you picked: only if the page there now is `host`'s.
    pub fn post_secret<R: Runtime>(wv: &Webview<R>, json: String, host: String) {
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            if crate::sites::host_of(&read(|p| unsafe { c.Source(p) })) == host {
                let _ = unsafe { c.PostWebMessageAsJson(&HSTRING::from(json)) };
            }
        });
    }

    /// Sets a tab's zoom for the site it's on (after it moved to another site).
    pub fn apply_zoom<R: Runtime>(wv: &Webview<R>, url: &str) {
        let z = zoom_for(url);
        note_zoom(wv, z);
        let _ = wv.with_webview(move |pw| {
            let mut now = 0f64;
            unsafe {
                if pw.controller().ZoomFactor(&mut now).is_ok() && (now - z).abs() > 0.001 {
                    let _ = pw.controller().SetZoomFactor(z);
                }
            }
        });
    }

    pub fn apply_settings<R: Runtime>(wv: &Webview<R>) {
        let s = crate::settings::get();
        let zoom = wv.url().map(|u| zoom_for(u.as_str())).unwrap_or(s.page_zoom / 100.0);
        note_zoom(wv, zoom);
        let _ = wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            unsafe {
                if let Ok(set) = c.Settings().and_then(|x| x.cast::<ICoreWebView2Settings4>()) {
                    // Seek keeps passwords itself (passwords.rs), so there is
                    // one place to see and change them.
                    let _ = set.SetIsPasswordAutosaveEnabled(false);
                    let _ = set.SetIsGeneralAutofillEnabled(true);
                }
                let _ = pw.controller().SetZoomFactor(zoom);
            }
            set_theme(&c);
        });
    }

    /// Light or dark, for a webview's whole profile.
    pub fn apply_theme<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            if let Some(c) = core(&pw) {
                set_theme(&c);
            }
        });
    }

    fn set_theme(c: &ICoreWebView2) {
        let scheme = match crate::settings::get().effective_theme() {
            "dark" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
            "light" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
            _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        };
        unsafe {
            if let Ok(profile) = c.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()) {
                let _ = profile.SetPreferredColorScheme(scheme);
            }
        }
    }

    /// What a script in one of Seek's own pages gives back. Off the main thread only.
    pub fn script_value<R: Runtime>(wv: &Webview<R>, js: &'static str) -> Option<serde_json::Value> {
        let (tx, rx) = mpsc::channel();
        wv.with_webview(move |pw| {
            let Some(c) = core(&pw) else { return };
            let done = ExecuteScriptCompletedHandler::create(Box::new(move |_, json| {
                let _ = tx.send(json);
                Ok(())
            }));
            let _ = unsafe { c.ExecuteScript(&HSTRING::from(js), &done) };
        })
        .ok()?;
        serde_json::from_str(&rx.recv_timeout(Duration::from_secs(5)).ok()?).ok()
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

    /// The built-in right-click item with this name (names don't change with the
    /// language): its place, and whether it can be picked.
    fn built_in(items: &ICoreWebView2ContextMenuItemCollection, name: &str) -> windows::core::Result<Option<(u32, bool)>> {
        let mut n = 0u32;
        unsafe { items.Count(&mut n)? };
        for i in 0..n {
            let item = unsafe { items.GetValueAtIndex(i)? };
            if read(|p| unsafe { item.Name(p) }) == name {
                let mut on = BOOL(0);
                unsafe { item.IsEnabled(&mut on)? };
                return Ok(Some((i, on.as_bool())));
            }
        }
        Ok(None)
    }

    /// Adds an item to the right-click menu that is about to open.
    fn add_item(env: &ICoreWebView2Environment, items: &ICoreWebView2ContextMenuItemCollection, at: u32, label: &str, run: impl Fn() + 'static) -> windows::core::Result<()> {
        unsafe {
            let item = env.cast::<ICoreWebView2Environment9>()?.CreateContextMenuItem(&HSTRING::from(label), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
            let picked = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                run();
                Ok(())
            }));
            let mut token = 0i64;
            item.add_CustomItemSelected(&picked, &mut token)?;
            items.InsertValueAtIndex(at, &item)
        }
    }

    /// Seek's own items in a page's right-click menu, among WebView2's.
    fn page_menu<R: Runtime>(app: &AppHandle<R>, env: &ICoreWebView2Environment, id: u64, args: &ICoreWebView2ContextMenuRequestedEventArgs) -> windows::core::Result<()> {
        let (target, items) = unsafe { (args.ContextMenuTarget()?, args.MenuItems()?) };
        let mut has = BOOL(0);
        unsafe { target.HasSelection(&mut has)? };
        let copy = built_in(&items, "copy")?;
        // Copy is grey in a password field: nothing to ask about there either.
        if has.as_bool() && copy.is_none_or(|c| c.1) && browser::can_ask_selection(app, id) {
            // In a text box the page is asked instead (commands::selected_text),
            // because that never reads a password field.
            let mut editable = BOOL(0);
            unsafe { target.IsEditable(&mut editable)? };
            let text = (!editable.as_bool()).then(|| read(|p| unsafe { target.SelectionText(p) }));
            let app = app.clone();
            add_item(env, &items, copy.map_or(0, |c| c.0 + 1), ASK_SELECTION, move || browser::ask_selection(&app, id, text.clone()))?;
        }
        let mut has = BOOL(0);
        unsafe { target.HasLinkUri(&mut has)? };
        let link = if has.as_bool() { read(|p| unsafe { target.LinkUri(p) }) } else { String::new() };
        if crate::virustotal::can_check(&link) {
            // The name follows Edge's English label, which has changed before.
            let copy = built_in(&items, "copyLink")?.or(built_in(&items, "copyLinkLocation")?);
            let at = copy.map_or(0, |c| c.0 + 1);
            let app = app.clone();
            add_item(env, &items, at, crate::virustotal::CHECK_LINK, move || crate::virustotal::picked(&app, id, &link))?;
        }
        Ok(())
    }

    /// Everything a page's webview needs once, right after it is made.
    pub fn prepare<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>, id: u64) {
        apply_settings(wv);
        if let (space, false) = browser::logins_of(&app, id) {
            mirror(wv, space);
        }
        // Its main frame's id, to find which process draws it (memory per tab).
        let _ = wv.with_webview(move |pw| {
            if let Some(c20) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_20>().ok()) {
                let mut f = 0u32;
                if unsafe { c20.FrameId(&mut f) }.is_ok() {
                    MAIN_FRAMES.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, f);
                }
            }
        });
        renew_doc_script(wv, &app, id);
        crate::pagelook::prepare(wv, app.clone(), id);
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
                let frames = watch_frames(&c);
                hear_answers(&c, id);
                let blocker = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
                    let req = args.Request()?;
                    let url = read(|p| req.Uri(p));
                    let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut ctx)?;
                    let page = read(|p| sender.Source(p));
                    let sent = if matches!(read(|p| req.Method(p)).as_str(), "POST" | "PUT" | "PATCH") { body_size(&req) } else { 0 };
                    if sent >= BIG {
                        note_upload(id, &url);
                    }
                    let mut kind = kind(ctx);
                    let mut from = page.clone();
                    {
                        if kind == "document" && frames.borrow().loads(&url) {
                            kind = "subdocument";
                        }
                        // Without frames it can only be the page itself.
                        let framed = !frames.borrow().sites.is_empty();
                        if framed && kind != "document" {
                            let sender = req.Headers().map(|h| read(|p| h.GetHeader(windows::core::w!("Referer"), p))).unwrap_or_default();
                            if crate::permissions::origin_of(&sender).is_some_and(|o| frames.borrow().sites.contains(&o)) {
                                from = sender;
                            }
                        }
                    }
                    let block = crate::shield::should_block(&url, &page, &from, kind);
                    if debug() {
                        eprintln!("req {url} sent={sent} kind={kind} page={from} block={block}");
                    }
                    if block {
                        crate::trouble::blocked(id, &page, &url);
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
                        let icon = sane_icon(read(|p| s15.FaviconUri(p)));
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { browser::update_tab(&app, id, |t| t.favicon = icon) });
                        Ok(())
                    }));
                    let _ = c15.add_FaviconChanged(&handler, &mut token);
                }

                // The page's address changed without a new page load: sites like
                // YouTube and TikTok move between videos with history.pushState,
                // which fires no page-load event. Without this the address bar,
                // Copy link and bookmarks kept the first page's address.
                {
                    let app = app.clone();
                    let handler = SourceChangedEventHandler::create(Box::new(move |sender, args| {
                        let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
                        let url = read(|p| sender.Source(p));
                        if url.is_empty() || url.starts_with("about:") {
                            return Ok(());
                        }
                        let mut new_doc = BOOL(0);
                        args.IsNewDocument(&mut new_doc)?;
                        let same_page = !new_doc.as_bool();
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { browser::page_moved(&app, id, url, same_page) });
                        Ok(())
                    }));
                    let _ = c.add_SourceChanged(&handler, &mut token);
                }

                // Downloads: Seek's own list instead of WebView2's bubble.
                if let Ok(c4) = c.cast::<ICoreWebView2_4>() {
                    let app = app.clone();
                    let c9 = c.cast::<ICoreWebView2_9>().ok();
                    // Programs: Windows' "Keep this file?" answered in Seek's list.
                    let has_check = match c.cast::<ICoreWebView2_26>() {
                        Ok(c26) => {
                            let app = app.clone();
                            let check = SaveFileSecurityCheckStartingEventHandler::create(Box::new(move |_, args| {
                                let Some(args) = args else { return Ok(()) };
                                // Raised for every download: only programs wait for Keep.
                                let ext = read(|p| args.FileExtension(p)).trim_start_matches('.').to_ascii_lowercase();
                                if debug() {
                                    eprintln!("may {} be kept?", read(|p| args.FilePath(p)));
                                }
                                if !is_program(&ext) {
                                    return Ok(());
                                }
                                let path = read(|p| args.FilePath(p));
                                let deferral = args.GetDeferral()?;
                                let key = path.to_lowercase();
                                let running: Vec<_> = crate::downloads::list().into_iter().filter(|d| d.state == "in_progress" && !d.check).collect();
                                let listed = running.iter().find(|d| d.file.to_lowercase() == key).cloned();
                                match listed {
                                    Some(d) => {
                                        CHECKS.with(|m| m.borrow_mut().insert(d.id, (args, deferral)));
                                        crate::downloads::update(d.id, |x| x.check = true);
                                        crate::downloads::changed(&app);
                                    }
                                    None => {
                                        EARLY.with(|v| v.borrow_mut().push((key.clone(), args, deferral)));
                                        // Not a download after all (Save as...): Windows' usual
                                        // rules after a moment.
                                        let app = app.clone();
                                        std::thread::spawn(move || {
                                            std::thread::sleep(Duration::from_secs(3));
                                            let main = app.clone();
                                            let _ = main.run_on_main_thread(move || {
                                                let asked = key.clone();
                                                let left = EARLY.with(|v| {
                                                    let mut v = v.borrow_mut();
                                                    v.iter().position(|(p, ..)| *p == key).map(|i| v.remove(i))
                                                });
                                                if let Some((_, args, deferral)) = left {
                                                    // Its download may have been renamed ("x (1).exe"):
                                                    // the program that can only be this one. Else Windows'
                                                    // own rules: your Keep must never count for another file.
                                                    let running: Vec<_> = crate::downloads::list().into_iter().filter(|d| d.state == "in_progress" && !d.check).collect();
                                                    let d = crate::downloads::renamed(&asked, running.iter().map(|d| d.file.as_str())).map(|i| running[i].clone());
                                                    match d {
                                                        Some(d) => {
                                                            CHECKS.with(|m| m.borrow_mut().insert(d.id, (args, deferral)));
                                                            crate::downloads::update(d.id, |x| x.check = true);
                                                            crate::downloads::changed(&app);
                                                        }
                                                        None => {
                                                            let _ = deferral.Complete();
                                                        }
                                                    }
                                                }
                                            });
                                        });
                                    }
                                }
                                Ok(())
                            }));
                            let mut t = 0i64;
                            c26.add_SaveFileSecurityCheckStarting(&check, &mut t).is_ok()
                        }
                        Err(_) => false,
                    };
                    let handler = DownloadStartingEventHandler::create(Box::new(move |sender, args| {
                        let Some(args) = args else { return Ok(()) };
                        let only = sender.as_ref().is_some_and(still_empty);
                        if debug() {
                            eprintln!("download in tab {id}, only that: {only}");
                        }
                        let op = args.DownloadOperation()?;
                        let mut path = read(|p| args.ResultFilePath(p));
                        if crate::settings::get().ask_where_to_save {
                            match save_dialog(&path) {
                                Some(p) => {
                                    args.SetResultFilePath(&HSTRING::from(p.as_str()))?;
                                    path = p;
                                }
                                None => {
                                    args.SetCancel(true)?;
                                    if only {
                                        browser::only_a_download(&app, id, true);
                                    }
                                    return Ok(());
                                }
                            }
                        }
                        // Seek's own list, not WebView2's box. A program gets Windows'
                        // "Keep this file?" check: Seek asks it itself, through
                        // SaveFileSecurityCheckStarting (below). A WebView2 too old for
                        // that keeps its own box for programs, or they'd hang (seen).
                        let program = is_program(&ext_of(&path));
                        // The AI chat's window has no column to show Seek's card, so
                        // files get WebView2's box there (and are in Seek's list too).
                        let own_box = id == crate::assistant::ID && crate::assistant::standalone();
                        args.SetHandled(if program { has_check } else { !own_box })?;
                        let url = read(|p| op.Uri(p));
                        let mut total = 0i64;
                        let _ = op.TotalBytesToReceive(&mut total);
                        let did = crate::downloads::add(url, path.clone(), total.max(0) as u64, is_private(&app, id));
                        crate::downloads::update(did, |d| d.tab = id);
                        if only {
                            browser::only_a_download(&app, id, false);
                        }
                        take_early(&app, did, &path);
                        OPS.with(|m| m.borrow_mut().insert(did, (op.clone(), c9.clone())));
                        let mut tok = 0i64;
                        let app_b = app.clone();
                        let mut last = std::time::Instant::now();
                        let bytes = BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            let (mut r, mut t) = (0i64, 0i64);
                            let _ = op.BytesReceived(&mut r);
                            let _ = op.TotalBytesToReceive(&mut t);
                            crate::downloads::update(did, |d| {
                                d.received = r.max(0) as u64;
                                if t > 0 {
                                    d.total = t as u64;
                                }
                            });
                            if last.elapsed() > Duration::from_millis(400) {
                                last = std::time::Instant::now();
                                crate::downloads::changed(&app_b);
                            }
                            Ok(())
                        }));
                        let _ = op.add_BytesReceivedChanged(&bytes, &mut tok);
                        let app_s = app.clone();
                        let state = StateChangedEventHandler::create(Box::new(move |_, _| {
                            poll_download(&app_s, did);
                            Ok(())
                        }));
                        let _ = op.add_StateChanged(&state, &mut tok);
                        // A program waiting for Windows' "Keep" answer sends no events at
                        // all (seen on the owner's PC, 1.7.2 test): look at it now and then
                        // instead, so the list stays right and finishes after "Keep".
                        let app_p = app.clone();
                        std::thread::spawn(move || loop {
                            std::thread::sleep(Duration::from_millis(800));
                            let (tx, rx) = std::sync::mpsc::channel();
                            let a = app_p.clone();
                            if app_p.run_on_main_thread(move || { let _ = tx.send(poll_download(&a, did)); }).is_err() {
                                break;
                            }
                            if !matches!(rx.recv_timeout(Duration::from_secs(10)), Ok(true)) {
                                break;
                            }
                        });
                        crate::downloads::changed(&app);
                        Ok(())
                    }));
                    let _ = c4.add_DownloadStarting(&handler, &mut token);
                    // WebView2 opens its own, empty box over the page when a tab was only
                    // opened for a download. Not where that box is really used (above).
                    if let (Ok(c9), true) = (c.cast::<ICoreWebView2_9>(), has_check && id != crate::assistant::ID) {
                        let shut = IsDefaultDownloadDialogOpenChangedEventHandler::create(Box::new(move |sender, _| {
                            let Some(c9) = sender.and_then(|s| s.cast::<ICoreWebView2_9>().ok()) else { return Ok(()) };
                            let mut open = BOOL(0);
                            c9.IsDefaultDownloadDialogOpen(&mut open)?;
                            if open.as_bool() && !BOX_ASKED.with(|b| b.replace(false)) {
                                c9.CloseDefaultDownloadDialog()?;
                            }
                            Ok(())
                        }));
                        let _ = c9.add_IsDefaultDownloadDialogOpenChanged(&shut, &mut token);
                    }
                }

                // Camera, microphone, location...: Seek asks, per site.
                {
                    let app = app.clone();
                    let handler = PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
                        args.map_or(Ok(()), |a| permission_requested(&app, id, &a))
                    }));
                    let _ = c.add_PermissionRequested(&handler, &mut token);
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
                        tauri::async_runtime::spawn(async move {
                            browser::update_tab(&app, id, |t| t.set_audible(on));
                            crate::music::audio_changed(&app, id, on);
                        });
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
                    let Some(page) = sender_page(&sender, &args) else { return Ok(()) };
                    if let Some(r) = heard(&app_msg, id, &v, &page) {
                        let _ = sender.PostWebMessageAsJson(&HSTRING::from(r));
                    }
                    Ok(())
                }));
                let _ = c.add_WebMessageReceived(&messages, &mut token);

                // Frames, so a card can go into a payment company's box, and
                // saved passwords work on sign-in forms inside a frame.
                if let Ok(c4) = c.cast::<ICoreWebView2_4>() {
                    let app_frames = app.clone();
                    let handler = FrameCreatedEventHandler::create(Box::new(move |_sender, args| {
                        let Some(args) = args else { return Ok(()) };
                        let frame = args.Frame()?;
                        if let Ok(f2) = frame.cast::<ICoreWebView2Frame2>() {
                            frame_passwords(&f2, app_frames.clone(), id);
                        }
                        let framed = Framed::new(frame);
                        FRAMES.with(|f| {
                            let mut f = f.borrow_mut();
                            let list = f.entry(id).or_default();
                            list.retain(|fr| !fr.gone());
                            list.push(framed);
                        });
                        Ok(())
                    }));
                    let _ = c4.add_FrameCreated(&handler, &mut token);
                }

                // Full screen (a video's button): the window goes full screen too.
                {
                    let app = app.clone();
                    let handler = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                        let Some(c) = sender else { return Ok(()) };
                        let mut on = BOOL(0);
                        c.ContainsFullScreenElement(&mut on)?;
                        let on = on.as_bool();
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { browser::page_fullscreen(&app, id, on) });
                        Ok(())
                    }));
                    let _ = c.add_ContainsFullScreenElementChanged(&handler, &mut token);
                }

                // window.close() in a tab a page opened.
                if id != crate::assistant::ID {
                    let app = app.clone();
                    let handler = WindowCloseRequestedEventHandler::create(Box::new(move |sender, _| {
                        let app = app.clone();
                        // WebView2 asks this too for a window that was only opened for a
                        // download. Closing it now would stop the download.
                        let empty = sender.as_ref().is_some_and(still_empty) || crate::downloads::list().iter().any(|d| d.tab == id && d.state == "in_progress");
                        if debug() {
                            eprintln!("tab {id} wants to close, empty: {empty}, at {}", sender.as_ref().map(|c| read(|p| c.Source(p))).unwrap_or_default());
                        }
                        std::thread::spawn(move || if empty { browser::download_window(&app, id) } else { browser::page_closed(&app, id) });
                        Ok(())
                    }));
                    let _ = c.add_WindowCloseRequested(&handler, &mut token);
                }

                // The page's process crashed: instead of a white page, the tab shows
                // "This page crashed" with Reload (browser::page_crashed). One that only
                // doesn't answer for a while stays, and a card asks.
                {
                    let app = app.clone();
                    let handler = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        args.ProcessFailedKind(&mut kind)?;
                        if debug() {
                            eprintln!("process failed {}", kind.0);
                        }
                        if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                            let app = app.clone();
                            tauri::async_runtime::spawn(async move { browser::page_crashed(&app, id) });
                        } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE && id != crate::assistant::ID {
                            // Comes again every few seconds. A script waits in line until
                            // the page is back: its answer takes the card away.
                            if browser::page_hung(&app, id, true) {
                                let app = app.clone();
                                let back = ExecuteScriptCompletedHandler::create(Box::new(move |_, _| {
                                    browser::page_hung(&app, id, false);
                                    Ok(())
                                }));
                                if let Some(c) = sender {
                                    c.ExecuteScript(&HSTRING::from("0"), &back)?;
                                }
                            }
                        }
                        Ok(())
                    }));
                    let _ = c.add_ProcessFailed(&handler, &mut token);
                }

                // Ctrl+plus/minus/0 or Ctrl+wheel: the zoom is remembered for the site.
                {
                    let app = app.clone();
                    let handler = ZoomFactorChangedEventHandler::create(Box::new(move |sender, _| {
                        let Some(ctl) = sender else { return Ok(()) };
                        let mut z = 1.0f64;
                        ctl.ZoomFactor(&mut z)?;
                        // WebView2 drops what you zoomed at the next page, and goes back
                        // to what the app set last: so now that's this.
                        ctl.SetZoomFactor(z)?;
                        let page = ctl.CoreWebView2().map(|c| read(|p| c.Source(p))).unwrap_or_default();
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { zoom_changed(&app, id, &page, z) });
                        Ok(())
                    }));
                    let _ = controller.add_ZoomFactorChanged(&handler, &mut token);
                }

                // The right-click menu: Seek's own items go in, then Seek draws it all.
                if let Ok(c11) = c.cast::<ICoreWebView2_11>() {
                    let (app, ctl) = (app.clone(), controller.clone());
                    let env = pw.environment();
                    let handler = ContextMenuRequestedEventHandler::create(Box::new(move |sender, args| {
                        let (Some(c), Some(args)) = (sender, args) else { return Ok(()) };
                        if let Err(e) = page_menu(&app, &env, id, &args) {
                            eprintln!("right-click menu: {e}"); // the usual menu still opens
                        }
                        let mut zoom = 1.0f64;
                        let _ = ctl.ZoomFactor(&mut zoom);
                        crate::pagelook::menu(&app, id, &c, zoom, &args)
                    }));
                    let _ = c11.add_ContextMenuRequested(&handler, &mut token);
                }

                // Keys.
                let app_keys = app.clone();
                let keys = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                    let Some(args) = args else { return Ok(()) };
                    let Some((key, again)) = pressed(&args)? else {
                        // Shift+Esc opens Edge's own task manager: Seek's page about memory instead.
                        if id != crate::assistant::ID && task_manager_key(&args)? {
                            args.SetHandled(true)?;
                            browser::emit_tab(&app_keys, id, "panel", serde_json::json!({ "panel": "settings", "section": "tabs" }));
                        }
                        return Ok(());
                    };
                    if again && matches!(key, browser::Shortcut::FullScreen) {
                        return args.SetHandled(true); // held down: once is enough
                    }
                    let app = app_keys.clone();
                    if id == crate::assistant::ID {
                        // Most keys in the AI chat's own window are the chat's.
                        return args.SetHandled(crate::assistant::key(&app, key));
                    }
                    args.SetHandled(true)?;
                    // The key was pressed in this tab's window: that window is the one meant.
                    tauri::async_runtime::spawn(async move {
                        browser::focus_tab_window(&app, id);
                        browser::shortcut(&app, key)
                    });
                    Ok(())
                }));
                let _ = controller.add_AcceleratorKeyPressed(&keys, &mut token);
            }
        });
    }

}

// ---------------------------------------------------------------- shared by Linux and the Mac (WebKit)

/// What webkitgtk.rs and wkwebview.rs both need: how Seek's page scripts talk
/// to it there, and the few engine features WebKit leaves to the browser.
#[cfg(not(windows))]
mod webkit {
    use super::*;

    /// The names Seek's scripts send their messages under: from Seek's own
    /// script world, and from among the page's scripts. Never one name for
    /// both: WebKitGTK tells a listener the name and not the world, and a page
    /// must not be able to ask for passwords as if it were Seek's script.
    pub const BRIDGE: &str = "seek";
    pub const PAGE_BRIDGE: &str = "seekPage";

    /// WebKit has no `chrome.webview`, which Seek's scripts are written for:
    /// this is the same thing on top of WebKit's messages, handed to a script
    /// as its own `chrome`, so the page never sees one. A message brings the
    /// address of the frame it came from, and the answer goes back to that
    /// frame alone.
    const CHROME: &str = r#"(() => {
  if (window.__seekBridge) return window.__seekBridge;
  const heard = [];
  const get = (data) => heard.forEach((f) => { try { f({ data }); } catch (e) {} });
  const bridge = { webview: {
    postMessage(m) {
      const to = window.webkit.messageHandlers;
      (to.seek || to.seekPage).postMessage(JSON.stringify({ m, page: location.href, top: window.top === window, site: window.top === window ? location.href : (location.ancestorOrigins || {})[(location.ancestorOrigins || []).length - 1] || "" }))
        .then((r) => { if (r) get(JSON.parse(r)); }, () => {});
    },
    addEventListener(_, f) { heard.push(f); },
  } };
  Object.defineProperty(window, "__seekBridge", { value: bridge });
  Object.defineProperty(window, "__seekGet", { value: get });
  return bridge;
})()"#;

    /// One of Seek's scripts, with that bridge as its `chrome`.
    pub fn bridged(script: &str) -> String {
        format!("(function(chrome){{{}\n}})({CHROME});", script.replace("window.chrome", "chrome"))
    }

    /// A message from one of Seek's scripts, and where it came from by that
    /// script's own word. In Seek's script world a page can't change that word.
    /// The view's address is no help: while a site is still loading it is
    /// already that site's, and the page before it still runs.
    pub struct Message {
        pub v: serde_json::Value,
        /// The address of the document that sent it.
        pub page: String,
        pub top: bool,
        /// The site of the tab's main page around it (just the origin, for a frame).
        pub site: String,
    }

    impl Message {
        pub fn read(outer: &serde_json::Value) -> Option<Message> {
            let page = outer["page"].as_str()?.to_string();
            let top = outer["top"] == true;
            let site = if top { page.clone() } else { outer["site"].as_str().unwrap_or("").to_string() };
            Some(Message { v: serde_json::from_str(outer["m"].as_str()?).ok()?, page, top, site })
        }
    }

    /// Hands passwords or a card to Seek's script, only if the page there now is `host`'s.
    pub fn secret_script(json: &str, host: &str) -> String {
        format!("location.hostname.toLowerCase().replace(/^www\\./,\"\")==={}&&window.__seekGet&&__seekGet({json})", js_string(host))
    }

    pub fn id_of(label: &str) -> Option<u64> {
        label.strip_prefix("tab-")?.parse().ok()
    }

    // ---- scripts into frames (frame.js)

    pub const FRAME_JS: &str = include_str!("../scripts/frame.js");
    type Reply = Box<dyn FnOnce(Option<String>)>;

    /// One frame of a page: its number is its place in the list, for as long
    /// as the page is there.
    struct Frame {
        me: String,
        page: String,
        /// Its open question. None: busy with a script, or gone.
        waits: Option<Reply>,
    }
    type List = std::rc::Rc<std::cell::RefCell<Vec<Frame>>>;
    thread_local! {
        static FRAMES: std::cell::RefCell<HashMap<u64, List>> = Default::default();
    }
    /// Scripts sent, and who waits for what they say.
    static ASKED: Mutex<Option<HashMap<u64, (usize, std::sync::mpsc::Sender<(usize, String)>)>>> = Mutex::new(None);

    /// A tab's frames; its message listener keeps this, and with the tab they go.
    pub struct Frames(u64, List);

    impl Frames {
        pub fn new(id: u64) -> Frames {
            let list = List::default();
            FRAMES.with(|f| f.borrow_mut().insert(id, list.clone()));
            Frames(id, list)
        }

        /// A message of frame.js. The reply is kept until there is work.
        pub fn heard(&self, m: &Message, reply: Reply) {
            let me = m.v["me"].as_str().unwrap_or("");
            if m.top || me.is_empty() {
                return reply(None);
            }
            if let (Some(ask), Some(out)) = (m.v["ask"].as_u64(), m.v["out"].as_str()) {
                if let Some((n, tx)) = ASKED.lock().unwrap().get_or_insert_default().remove(&ask) {
                    let _ = tx.send((n, out.to_string()));
                }
            }
            let mut list = self.1.borrow_mut();
            let at = list.iter().position(|f| f.me == me);
            let old = if m.v["bye"] == true {
                let old = at.and_then(|i| list[i].waits.take());
                drop(list);
                reply(None);
                old
            } else if let Some(i) = at {
                list[i].page = m.page.clone();
                list[i].waits.replace(reply)
            } else {
                list.push(Frame { me: me.into(), page: m.page.clone(), waits: Some(reply) });
                None
            };
            if let Some(old) = old {
                old(None); // every question gets an answer: the Mac insists on it
            }
        }
    }

    impl Drop for Frames {
        fn drop(&mut self) {
            let _ = FRAMES.try_with(|f| {
                let mut f = f.borrow_mut();
                if f.get(&self.0).is_some_and(|l| std::rc::Rc::ptr_eq(l, &self.1)) {
                    f.remove(&self.0);
                }
            });
            forget(&self.1);
        }
    }

    fn forget(list: &List) {
        let old: Vec<Frame> = list.borrow_mut().drain(..).collect();
        for f in old {
            if let Some(reply) = f.waits {
                reply(None);
            }
        }
    }

    /// The tab shows another page now: call on the main thread.
    pub fn frames_left(id: u64) {
        if let Some(l) = FRAMES.with(|f| f.borrow().get(&id).cloned()) {
            forget(&l);
        }
    }

    /// Sends a script to the frames `which` picks (number, address). Main thread.
    fn send_frames(id: u64, script: &str, which: impl Fn(usize, &str) -> bool, tx: &std::sync::mpsc::Sender<(usize, String)>) -> Vec<u64> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let Some(list) = FRAMES.with(|f| f.borrow().get(&id).cloned()) else { return vec![] };
        let mut work = vec![];
        for (i, f) in list.borrow_mut().iter_mut().enumerate() {
            if which(i + 1, &f.page) {
                work.extend(f.waits.take().map(|r| (i + 1, r)));
            }
        }
        let mut asks = vec![];
        for (n, reply) in work {
            let ask = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            ASKED.lock().unwrap().get_or_insert_default().insert(ask, (n, tx.clone()));
            asks.push(ask);
            reply(Some(serde_json::json!({ "ask": ask, "frameJs": script }).to_string()));
        }
        asks
    }

    /// Runs the card script in a tab's frames that show a payment company's
    /// page: by the address Seek's own script world gives, which a page can't change.
    pub fn card_frames<R: Runtime>(wv: &Webview<R>, id: u64, script: String) {
        let _ = wv.with_webview(move |_| {
            let (tx, _) = std::sync::mpsc::channel();
            send_frames(id, &script, |_, page| is_payment_page(page), &tx);
        });
    }

    /// Runs a script in a tab's frames, also other sites', and returns what each
    /// gave back, as JSON, with the frame's number. `only`: just that frame.
    /// Never call on the main thread.
    pub fn eval_frames<R: Runtime>(wv: &Webview<R>, id: u64, script: String, only: Option<usize>, timeout: std::time::Duration) -> Vec<(usize, String)> {
        let (asks_tx, asks_rx) = std::sync::mpsc::channel();
        let (tx, rx) = std::sync::mpsc::channel();
        let sent = wv.with_webview(move |_| {
            let _ = asks_tx.send(send_frames(id, &script, |n, _| only.is_none_or(|o| o == n), &tx));
        });
        let Some(asks) = sent.ok().and_then(|_| asks_rx.recv_timeout(timeout).ok()) else { return vec![] };
        let until = std::time::Instant::now() + timeout;
        let mut out = vec![];
        while out.len() < asks.len() {
            match rx.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
                Ok(r) => out.push(r),
                Err(_) => break,
            }
        }
        // Frames that went away without a word are not waited for again.
        ASKED.lock().unwrap().get_or_insert_default().retain(|a, _| !asks.contains(a));
        out.sort_by_key(|r| r.0);
        out
    }

    // ---- keys WebView2 handles by itself

    #[derive(Debug, PartialEq)]
    pub enum EngineKey {
        Reload,
        ReloadAll,
        Back,
        Forward,
        Print,
        Tools,
        Find,
        FindNext,
        FindBack,
        Zoom(i32),
    }

    pub fn engine_key(vk: u32, mods: u32) -> Option<EngineKey> {
        use crate::keys::{ALT, CTRL, SHIFT};
        const BOTH: u32 = CTRL | SHIFT;
        Some(match (mods, vk) {
            (CTRL, 0x52) | (0, 0x74) => EngineKey::Reload,
            (CTRL | SHIFT, 0x74) => EngineKey::ReloadAll,
            (ALT, 0x25) => EngineKey::Back,
            (ALT, 0x27) => EngineKey::Forward,
            (CTRL, 0x50) => EngineKey::Print,
            (0, 0x7B) | (BOTH, 0x49) => EngineKey::Tools,
            (CTRL, 0x46) => EngineKey::Find,
            (CTRL, 0x47) | (0, 0x72) => EngineKey::FindNext,
            (BOTH, 0x47) | (SHIFT, 0x72) => EngineKey::FindBack,
            (CTRL | BOTH, 0xBB | 0x6B) => EngineKey::Zoom(1),
            (CTRL, 0xBD | 0x6D) => EngineKey::Zoom(-1),
            (CTRL, 0x30 | 0x60) => EngineKey::Zoom(0),
            _ => return None,
        })
    }

    /// The same steps as Chrome. `by` 0: back to Seek's default.
    pub fn next_zoom(now: f64, by: i32) -> f64 {
        const STEPS: [f64; 16] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0, 5.0];
        match by {
            0 => crate::settings::get().page_zoom / 100.0,
            1 => STEPS.into_iter().find(|s| *s > now + 0.005).unwrap_or(5.0),
            _ => STEPS.into_iter().rev().find(|s| *s < now - 0.005).unwrap_or(0.25),
        }
    }

    // ---- permissions

    pub enum Permission {
        Allow,
        Deny,
        /// Seek's card is up; the answer comes under this number.
        Wait(u64),
    }

    /// A page asks for the camera, location...: your saved answer, or a card.
    pub fn ask_permission<R: Runtime>(app: &AppHandle<R>, tab: u64, url: &str, kind: &str) -> Permission {
        let (space, private) = browser::logins_of(app, tab);
        let p = crate::permissions::Pending { origin: crate::permissions::origin_of(url).unwrap_or_default(), kind: kind.into(), space, private, tab };
        match crate::permissions::check(&p) {
            Some(true) => {
                media_in_use(app, tab, &crate::sites::host_of(url), kind);
                Permission::Allow
            }
            Some(false) => Permission::Deny,
            // The AI chat's window has no column for Seek's card.
            None if tab == crate::assistant::ID && crate::assistant::standalone() => {
                let rid = crate::permissions::wait(p.clone());
                crate::assistant::ask_permission(app, rid, p);
                Permission::Wait(rid)
            }
            None => {
                let choices = crate::permissions::choices(&p);
                let shown = p.origin.strip_prefix("https://").unwrap_or(&p.origin).to_string();
                let rid = crate::permissions::wait(p);
                browser::emit_tab(app, tab, "permission", serde_json::json!({
                    "id": rid, "tabId": tab, "host": shown, "kind": kind, "what": crate::permissions::wording(kind), "choices": choices, "private": private
                }));
                Permission::Wait(rid)
            }
        }
    }

    /// The cards of these requests go away.
    pub fn permissions_done<R: Runtime>(app: &AppHandle<R>, ids: Vec<u64>) {
        browser::emit_all(app, "permission-gone", serde_json::json!({ "ids": ids }));
    }

    /// A page's request, and what it asks for that you haven't answered yet
    /// (a video call wants the camera and the microphone at once).
    pub struct Asking {
        pub answer: Box<dyn FnOnce(bool)>,
        pub left: Vec<&'static str>,
        pub url: String,
        pub tab: u64,
    }

    thread_local! {
        /// Requests waiting for Allow / Block (main thread only).
        static PERMS: std::cell::RefCell<HashMap<u64, Asking>> = Default::default();
    }

    /// Goes through what a request still needs, until one must be asked.
    pub fn settle<R: Runtime>(app: &AppHandle<R>, mut a: Asking) {
        while let Some(kind) = a.left.last().copied() {
            match ask_permission(app, a.tab, &a.url, kind) {
                Permission::Allow => {
                    a.left.pop();
                }
                Permission::Deny => return (a.answer)(false),
                Permission::Wait(rid) => {
                    a.left.pop();
                    PERMS.with(|m| m.borrow_mut().insert(rid, a));
                    return;
                }
            }
        }
        (a.answer)(true);
    }

    pub fn answer_permissions<R: Runtime>(app: &AppHandle<R>, settled: Vec<(u64, bool, crate::permissions::Pending)>) {
        if settled.is_empty() {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let ids: Vec<u64> = settled.iter().map(|s| s.0).collect();
            for (id, allow, p) in settled {
                let Some(a) = PERMS.with(|m| m.borrow_mut().remove(&id)) else { continue };
                if allow {
                    media_in_use(&handle, p.tab, &crate::sites::host_of(&a.url), &p.kind);
                    settle(&handle, a);
                } else {
                    (a.answer)(false);
                }
            }
            permissions_done(&handle, ids);
        });
    }

    /// Requests whose page or tab is gone.
    pub fn drop_permissions<R: Runtime>(app: &AppHandle<R>, ids: Vec<u64>) {
        if ids.is_empty() {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            for id in &ids {
                if let Some(a) = PERMS.with(|m| m.borrow_mut().remove(id)) {
                    (a.answer)(false);
                }
            }
            permissions_done(&handle, ids);
        });
    }

    // ---- links

    pub const LINKS_JS: &str = include_str!("../scripts/links.js");

    /// A link clicked with Ctrl or the middle button (links.js).
    /// Only your own files link to files.
    pub fn link_tab<R: Runtime>(app: &AppHandle<R>, from: u64, m: &Message) {
        let Some(url) = m.v["url"].as_str().filter(|u| u.starts_with("http") || u.starts_with("file:") && m.page.starts_with("file:")).map(String::from) else { return };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let (_, private) = browser::logins_of(&app, from);
            browser::open_from_link(&app, from, url, private);
        });
    }

    // ---- "Runtime.evaluate" of Chromium's DevTools

    /// The body of an async function that gives back what `expression` gives.
    pub fn evaluate_body(expression: &str) -> String {
        format!("return await ({}\n);", expression.trim().trim_end_matches(';'))
    }

    pub fn evaluated(json: Option<&str>) -> String {
        let value: serde_json::Value = json.and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
        serde_json::json!({ "result": { "value": value } }).to_string()
    }

    pub fn failed_script(message: &str) -> String {
        serde_json::json!({ "result": {}, "exceptionDetails": { "text": message } }).to_string()
    }

    // ---- Chrome extensions: WebView2 has them, and the Mac (macext.rs)

    #[derive(Debug, Clone, serde::Serialize)]
    pub struct ExtensionInfo {
        pub id: String,
        pub name: String,
        pub enabled: bool,
    }
    #[cfg(target_os = "linux")]
    const NO_EXTENSIONS: &str = "Extensions only work in Seek for Windows and the Mac.";
    #[cfg(target_os = "linux")]
    pub fn add_extension<R: Runtime>(_: &Webview<R>, _: String) -> Result<ExtensionInfo, String> {
        Err(NO_EXTENSIONS.into())
    }
    #[cfg(target_os = "linux")]
    pub fn list_extensions<R: Runtime>(_: &Webview<R>) -> Result<Vec<ExtensionInfo>, String> {
        Ok(vec![])
    }
    #[cfg(target_os = "linux")]
    pub fn remove_extension<R: Runtime>(_: &Webview<R>, _: String) -> Result<(), String> {
        Err(NO_EXTENSIONS.into())
    }
    #[cfg(target_os = "linux")]
    pub fn enable_extension<R: Runtime>(_: &Webview<R>, _: String, _: bool) -> Result<(), String> {
        Err(NO_EXTENSIONS.into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn messages_know_their_frame() {
            let m = |s: &str| Message::read(&serde_json::from_str(s).unwrap());
            let a = m(r#"{"m":"{\"seek\":\"pw\"}","page":"https://evil.example/a","top":true,"site":"https://bank.example"}"#).unwrap();
            assert_eq!((a.page.as_str(), a.site.as_str(), a.v["seek"].as_str()), ("https://evil.example/a", "https://evil.example/a", Some("pw")));
            let f = m(r#"{"m":"{}","page":"https://frame.example/","top":false,"site":"https://top.example"}"#).unwrap();
            assert_eq!((f.page.as_str(), f.site.as_str()), ("https://frame.example/", "https://top.example"));
            // A frame that can't tell where it is belongs to no site.
            assert_eq!(m(r#"{"m":"{}","page":"https://frame.example/","top":false}"#).unwrap().site, "");
            assert!(m(r#"{"page":"x"}"#).is_none());
        }

        #[test]
        fn built_in_keys_and_zoom() {
            use crate::keys::{ALT, CTRL, SHIFT};
            assert_eq!(engine_key(0x46, CTRL), Some(EngineKey::Find));
            assert_eq!(engine_key(0x52, CTRL | SHIFT), None); // reading mode
            assert_eq!(engine_key(0xBB, CTRL | SHIFT), Some(EngineKey::Zoom(1)));
            assert_eq!(engine_key(0x25, ALT), Some(EngineKey::Back));
            assert_eq!(next_zoom(1.0, 1), 1.1);
            assert_eq!(next_zoom(1.0, -1), 0.9);
            assert_eq!(next_zoom(5.0, 1), 5.0);
        }

        #[test]
        fn expressions_become_bodies() {
            assert_eq!(evaluate_body(" (()=>1)(); "), "return await ((()=>1)()\n);");
            assert_eq!(evaluated(Some("[1]")), r#"{"result":{"value":[1]}}"#);
            assert_eq!(evaluated(None), r#"{"result":{"value":null}}"#);
        }
    }
}
#[cfg(not(windows))]
use webkit::*;
#[cfg(not(windows))]
pub use webkit::{card_frames, eval_frames};
/// Only WebView2's pages become another page's window (browser::window_asked).
#[cfg(not(windows))]
pub fn become_window<R: Runtime>(_: &Webview<R>, _: u64) -> Result<(), String> {
    Ok(())
}
/// (What goes wrong on it is only noted on Windows.)
#[cfg(not(windows))]
pub fn reload_watched<R: Runtime>(wv: &Webview<R>, _: u64) {
    go(wv, Nav::Reload);
}
#[cfg(not(windows))]
pub fn open_window<R: Runtime>(_: &AppHandle<R>, _: u64) {}
#[cfg(not(windows))]
pub use webkit::{answer_permissions, drop_permissions, ExtensionInfo};
#[cfg(target_os = "linux")]
pub use webkit::{add_extension, enable_extension, list_extensions, remove_extension};
#[cfg(target_os = "macos")]
pub use crate::macext::{add_extension, enable_extension, list_extensions, remove_extension};

#[cfg(target_os = "linux")]
#[path = "webkitgtk.rs"]
mod imp;

#[cfg(target_os = "macos")]
#[path = "wkwebview.rs"]
mod imp;

pub use imp::*;

#[cfg(test)]
mod tests {
    #[test]
    fn cards_only_go_to_payment_companies() {
        for u in ["https://js.stripe.com/v3/x.html", "https://stripe.com/", "https://checkoutshopper-live.adyen.com/a?b"] {
            assert!(super::is_payment_page(u), "{u}");
        }
        for u in ["", "about:blank", "http://js.stripe.com/", "https://evilstripe.com/", "https://stripe.com.evil.com/", "https://evil.com/?stripe.com", "https://stripe.com@evil.com/"] {
            assert!(!super::is_payment_page(u), "{u}");
        }
    }
}

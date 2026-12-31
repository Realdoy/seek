// Chrome extensions, through WebView2's own extension support.
// You paste a Chrome Web Store link (or an extension's ID); Seek downloads the
// .crx from Google's update server, unpacks it into its folder and hands it to
// WebView2, which keeps it in Seek's profile. WebView2 has no toolbar, so an
// extension's popup opens in a small window at its button in Seek (`at_button`).
// WebView2 supports only part of Chrome's extension APIs: some extensions
// work fully, some partly, some not at all.
// On the Mac WebKit runs them instead (macext.rs), with popups at their button.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

const FILE: &str = "extensions.json";

/// Whether WebView2 runs with extension support. It's fixed for the whole
/// session and every webview must agree, so it's decided once.
pub fn enabled() -> bool {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SEEK_NO_EXT").is_none())
}

/// Slim scroll bars that lie over the page and fade away, instead of Edge's
/// wide ones (Windows). Like the arguments below, the same for every webview,
/// or making one fails.
pub fn scroll_bars() -> tauri::webview::ScrollBarStyle {
    #[cfg(windows)]
    return tauri::webview::ScrollBarStyle::FluentOverlay;
    #[cfg(not(windows))]
    tauri::webview::ScrollBarStyle::Default
}

/// WebView2's start-up switches, the same for every webview (one shared
/// browser process). Tauri's default also turns off SmartScreen, Microsoft's
/// check for dangerous sites and downloads; a browser keeps it on. Only the
/// selection mini-menu and the PDF one are turned off. --accept-lang tells
/// sites your language and country (region.rs), so they don't guess.
pub fn browser_args() -> &'static str {
    use std::sync::OnceLock;
    static ARGS: OnceLock<String> = OnceLock::new();
    ARGS.get_or_init(|| {
        let base = format!("--disable-features=msWebOOUI,msPdfOOUI --accept-lang={}", crate::region::accept_lang());
        // Extra switches to try with bench/flags.ps1, only in a test copy: every
        // webview must agree on them, and some trade safety.
        match std::env::var_os("SEEK_DATA_DIR") {
            Some(_) => merge_args(&base, &std::env::var("SEEK_BROWSER_ARGS").unwrap_or_default()),
            None => base,
        }
    })
}

/// Joins two switch lists. Chromium only reads the last --enable-features and
/// --disable-features, so those lists are merged into one each.
pub fn merge_args(base: &str, extra: &str) -> String {
    let mut lists: Vec<(&str, Vec<String>)> = vec![("--enable-features=", vec![]), ("--disable-features=", vec![])];
    let mut rest: Vec<String> = Vec::new();
    for arg in base.split_whitespace().chain(extra.split_whitespace()) {
        match lists.iter_mut().find(|(k, _)| arg.starts_with(*k)) {
            Some((k, v)) => {
                for f in arg[k.len()..].split(',').filter(|f| !f.is_empty()) {
                    if !v.iter().any(|x| x == f) {
                        v.push(f.to_string());
                    }
                }
            }
            None => rest.push(arg.to_string()),
        }
    }
    let mut out: Vec<String> = lists.into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}{}", v.join(","))).collect();
    out.extend(rest);
    out.join(" ")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    pub store_id: String,
    pub dir: String,
    pub name: String,
    pub version: String,
    pub popup: String,
    pub options: String,
    /// It has a button, with or without a popup.
    pub button: bool,
    /// What you agreed to when you added it.
    pub access: Vec<String>,
    /// Turned off, as last seen (WebView2 keeps the real switch).
    pub off: bool,
    /// Its own button stands beside the puzzle.
    pub pinned: bool,
}

/// A newer version that is here, but wants more than you agreed to.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Newer {
    pub version: String,
    pub access: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub version: String,
    pub store_id: String,
    /// From Seek's own store (shop.rs), not Chrome's.
    pub ours: bool,
    pub has_popup: bool,
    pub has_options: bool,
    pub access: Vec<String>,
    pub newer: Option<Newer>,
    pub about: String,
    /// Its picture as a data: address, or nothing.
    pub icon: String,
    pub pinned: bool,
    /// Seek has it, the engine doesn't (any more): `repair` puts it back.
    pub lost: bool,
    /// Loaded from a folder of yours (developer mode).
    pub unpacked: bool,
    /// Its folder, for one of those.
    pub folder: String,
    /// It asks for Chrome's "user scripts", which WebView2 keeps shut.
    pub user_scripts: bool,
}

impl Meta {
    /// What you agreed to. Added before Seek kept this: read from its files.
    fn agreed(&self) -> Vec<String> {
        if !self.access.is_empty() {
            return self.access.clone();
        }
        read_manifest(std::path::Path::new(&self.dir)).map(|v| access(&v)).unwrap_or_default()
    }
}

fn metas() -> HashMap<String, Meta> {
    crate::store::load(FILE)
}

/// Where extensions are managed: any page of the profile they live in.
#[cfg(windows)]
fn host<R: Runtime>(app: &AppHandle<R>) -> Result<Host<R>, String> {
    if let Some(wv) = crate::browser::plain_page(app) {
        return Ok(Host(wv, None));
    }
    // No such page is awake: an unseen one, just for this.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let label = format!("ext-host-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let blank = "about:blank".parse().map_err(|e| format!("{e}"))?;
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::External(blank))
        .visible(false)
        .focused(false) // or it takes the keyboard, and an open menu closes
        .skip_taskbar(true)
        .browser_extensions_enabled(enabled()).additional_browser_args(browser_args()).scroll_bar_style(scroll_bars());
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    let w = b.build().map_err(|e| e.to_string())?;
    Ok(Host(AsRef::<tauri::Webview<R>>::as_ref(&w).clone(), Some(w)))
}

#[cfg(windows)]
struct Host<R: Runtime>(tauri::Webview<R>, Option<tauri::WebviewWindow<R>>);

#[cfg(windows)]
impl<R: Runtime> Drop for Host<R> {
    fn drop(&mut self) {
        if let Some(w) = self.1.take() {
            // Removing one or switching it off is still under way.
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let _ = w.close();
            });
        }
    }
}

#[cfg(not(windows))]
struct Host<R: Runtime>(tauri::Webview<R>);

#[cfg(not(windows))]
fn host<R: Runtime>(app: &AppHandle<R>) -> Result<Host<R>, String> {
    app.get_webview("ui").map(Host).ok_or_else(|| "Seek's window isn't ready.".to_string())
}

/// The 32-letter ID in a Chrome Web Store link, or the ID itself.
fn store_id(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    (0..bytes.len().saturating_sub(31)).find_map(|i| {
        let s = input.get(i..i + 32)?;
        let edges = (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) && (i + 32 == bytes.len() || !bytes[i + 32].is_ascii_alphanumeric());
        (edges && s.bytes().all(|b| (b'a'..=b'p').contains(&b))).then(|| s.to_string())
    })
}

pub(crate) fn download_crx(id: &str) -> Result<Vec<u8>, String> {
    // Google only hands out an extension to a Chrome new enough for it; an
    // empty answer means "too old", so ask again as a newer Chrome.
    for version in ["146.0.0.0", "140.0.0.0", "131.0.0.0"] {
        let bytes = fetch_crx(id, version)?;
        if !bytes.is_empty() {
            return Ok(bytes);
        }
    }
    Err("The Chrome Web Store didn't give Seek that extension.".into())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(180)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn fetch_crx(id: &str, version: &str) -> Result<Vec<u8>, String> {
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx2,crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
    );
    let mut res = agent().get(&url).call().map_err(|e| format!("Couldn't download it: {e}"))?;
    res.body_mut().with_config().limit(100 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())
}

/// The store's version of an extension, if it's newer than `version`.
pub(crate) fn newest(id: &str, version: &str) -> Result<Option<String>, String> {
    if crate::shop::is_ours(id) {
        return crate::shop::newest(id, version);
    }
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=updatecheck&prodversion=146.0.0.0&acceptformat=crx3&x=id%3D{id}%26v%3D{version}%26uc"
    );
    let mut res = agent().get(&url).call().map_err(|e| e.to_string())?;
    let said = res.body_mut().with_config().limit(1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
    Ok(crate::crx::offered(&said).filter(|v| crate::crx::newer(v, version)))
}

fn read_manifest(dir: &std::path::Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(dir.join("manifest.json")).map_err(|_| "No manifest.json in it.".to_string())?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("Bad manifest: {e}"))
}

/// "__MSG_appName__" → the English (or default) name.
fn localized(dir: &std::path::Path, manifest: &serde_json::Value, s: &str) -> String {
    let Some(key) = s.strip_prefix("__MSG_").and_then(|k| k.strip_suffix("__")) else { return s.to_string() };
    let locale = manifest["default_locale"].as_str().unwrap_or("en");
    for loc in [locale, "en", "en_US"] {
        if let Ok(text) = std::fs::read_to_string(dir.join("_locales").join(loc).join("messages.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) {
                if let Some((_, m)) = v.as_object().and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))) {
                    if let Some(msg) = m["message"].as_str() {
                        return msg.to_string();
                    }
                }
            }
        }
    }
    s.to_string()
}

/// The picture for a button: the smallest that is still sharp at double size.
fn icon(dir: &std::path::Path, manifest: &serde_json::Value) -> String {
    let mut all: Vec<(u32, &str)> = vec![];
    for from in [&manifest["icons"], &manifest["action"]["default_icon"], &manifest["browser_action"]["default_icon"]] {
        match from {
            serde_json::Value::String(p) => all.push((0, p)),
            serde_json::Value::Object(o) => all.extend(o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?)))),
            _ => {}
        }
    }
    all.sort_by_key(|(size, _)| if *size >= 40 { (0, *size) } else { (1, 40 - size) });
    let picture = |name: &str| {
        let name = name.trim_start_matches('/');
        let kind = match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "png" => "png",
            "svg" => "svg+xml",
            "jpg" | "jpeg" => "jpeg",
            "webp" => "webp",
            "gif" => "gif",
            _ => return None,
        };
        // A file of its own folder, nothing else.
        if !std::path::Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return None;
        }
        let file = dir.join(name);
        if std::fs::metadata(&file).ok()?.len() > 150_000 {
            return None;
        }
        Some(format!("data:image/{kind};base64,{}", crate::music::base64(&std::fs::read(file).ok()?, false)))
    };
    all.into_iter().find_map(|(_, name)| picture(name)).unwrap_or_default()
}

/// Its own line about itself.
fn about(dir: &std::path::Path, manifest: &serde_json::Value) -> String {
    let text = localized(dir, manifest, manifest["description"].as_str().unwrap_or(""));
    if text.starts_with("__MSG_") { String::new() } else { text.trim().chars().take(240).collect() }
}

/// What an extension may use, in plain words, from its manifest.
pub fn access(manifest: &serde_json::Value) -> Vec<String> {
    let list = |k: &str| manifest[k].as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(String::from).collect::<Vec<_>>();
    let every = |h: &str| h == "<all_urls>" || h.split_once("://").map_or(false, |(_, r)| r.starts_with("*/") || r == "*");
    let mut hosts = list("host_permissions");
    let mut names = vec![];
    // Older manifests mix sites and features in one list.
    for p in list("permissions") {
        if p.contains("://") || p == "<all_urls>" { hosts.push(p) } else { names.push(p) }
    }
    for c in manifest["content_scripts"].as_array().into_iter().flatten() {
        hosts.extend(c["matches"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(String::from));
    }
    let mut out: Vec<String> = vec![];
    let mut add = |s: String| if !out.contains(&s) { out.push(s) };
    if hosts.iter().any(|h| every(h)) {
        add("Read and change everything on every site".into());
    } else {
        for h in &hosts {
            let site = h.split_once("://").map_or(h.as_str(), |x| x.1).split('/').next().unwrap_or("").trim_start_matches("*.");
            add(format!("Read and change pages on {site}"));
        }
    }
    for n in &names {
        add(match n.as_str() {
            // Nothing a person would need to decide about.
            "storage" | "unlimitedStorage" | "alarms" | "contextMenus" | "menus" | "offscreen" | "sidePanel" | "idle" | "favicon" | "power" => continue,
            "activeTab" => "Use the page in front when you click it".into(),
            "tabs" | "webNavigation" | "tabGroups" | "sessions" | "topSites" | "history" => "See the pages you visit".into(),
            "cookies" => "Read and change cookies".into(),
            "webRequest" | "webRequestBlocking" | "declarativeNetRequest" | "declarativeNetRequestWithHostAccess" | "declarativeNetRequestFeedback" => "Block or change what pages load".into(),
            "scripting" | "userScripts" => "Run its own code on pages it can use".into(),
            "clipboardRead" => "Read what you copy".into(),
            "clipboardWrite" => "Change what you copied".into(),
            "downloads" | "downloads.open" => "Manage your downloads".into(),
            "bookmarks" => "Read and change bookmarks".into(),
            "geolocation" => "Know your location".into(),
            "notifications" => "Show notifications".into(),
            "nativeMessaging" => "Talk to other programs on this PC".into(),
            "management" => "Manage your other extensions".into(),
            "proxy" | "vpnProvider" => "Change your internet connection".into(),
            "debugger" => "Control pages completely".into(),
            "privacy" | "browsingData" | "contentSettings" => "Change privacy settings".into(),
            "identity" | "identity.email" => "Know who you're signed in as".into(),
            "desktopCapture" | "tabCapture" | "pageCapture" => "Record the screen or pages".into(),
            other => format!("Other: {other}"),
        });
    }
    out
}

/// An extension that was downloaded and waits for your yes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub version: String,
    pub access: Vec<String>,
    /// Already added: what this version wants on top of what you agreed to.
    pub added: bool,
    pub new_access: Vec<String>,
    pub about: String,
    pub icon: String,
}

/// Downloaded, and waits for your yes.
fn waiting_dir(id: &str) -> std::path::PathBuf {
    crate::store::path("extensions").join(format!("new-{id}"))
}

/// A newer version that wants nothing new: goes in at the next start.
fn ready_dir(id: &str) -> std::path::PathBuf {
    crate::store::path("extensions").join(format!("ready-{id}"))
}

/// What Seek keeps about the extension unpacked in `dir`.
fn meta_of(id: &str, dir: &std::path::Path, manifest: &serde_json::Value) -> Meta {
    let page = |a: &str, b: &str| manifest[a][b].as_str().unwrap_or("").to_string();
    let mut popup = page("action", "default_popup");
    if popup.is_empty() {
        popup = page("browser_action", "default_popup");
    }
    let mut options = page("options_ui", "page");
    if options.is_empty() {
        options = manifest["options_page"].as_str().unwrap_or("").to_string();
    }
    Meta {
        store_id: id.to_string(),
        dir: dir.to_string_lossy().to_string(),
        name: localized(dir, manifest, manifest["name"].as_str().unwrap_or("")),
        version: manifest["version"].as_str().unwrap_or("").to_string(),
        popup,
        options,
        button: manifest["action"].is_object() || manifest["browser_action"].is_object(),
        access: access(manifest),
        off: false,
        pinned: false,
    }
}

/// What Seek puts before an extension's background script (why: in that file).
const HELP: &str = include_str!("../scripts/extwindows.js");
const HELPED: &str = "\n/* end of Seek's part */\n";

/// The background script that doesn't have it yet (or an older one), and its text with it. Only WebView2
/// needs it, and only a service worker's script can be found for sure.
fn needs_help(dir: &std::path::Path, manifest: &serde_json::Value) -> Option<(std::path::PathBuf, String)> {
    if !cfg!(windows) && !cfg!(test) {
        return None;
    }
    let name = manifest["background"]["service_worker"].as_str()?.trim_start_matches('/');
    // A file of its own folder, nothing else.
    if !std::path::Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return None;
    }
    let file = dir.join(name);
    let text = std::fs::read_to_string(&file).ok()?;
    // Seek's part from an older version goes: the script itself follows it whole.
    let own = text.split_once(HELPED).map_or(text.as_str(), |(_, own)| own).trim_start_matches('\u{feff}');
    // "use strict" only counts at the very start.
    let strict = if own.trim_start().get(1..11) == Some("use strict") { "\"use strict\";\n" } else { "" };
    let helped = format!("{strict}{HELP}{HELPED}{own}");
    (text != helped).then_some((file, helped))
}

/// True if it was put in now.
fn help_windows(dir: &std::path::Path, manifest: &serde_json::Value) -> bool {
    let Some((file, text)) = needs_help(dir, manifest) else { return false };
    std::fs::write(file, text).is_ok()
}

/// Looks for newer versions of your extensions once a day.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    #[cfg(windows)]
    renew(&app);
    // (Test copies: only where a test asks for it.)
    let soon = std::env::var_os("SEEK_TEST_EXT_UPDATES").is_some();
    if crate::bench::data_dir().is_some() && !soon {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(if soon { 5 } else { 90 }));
        if crate::settings::get().auto_update && update_all().asks {
            crate::browser::emit_all(&app, "extensions", ());
        }
        std::thread::sleep(std::time::Duration::from_secs(24 * 3600));
    });
}

#[derive(Debug, Default)]
struct Round {
    /// One of them waits for your yes.
    asks: bool,
    /// Why one couldn't be looked up or fetched.
    failed: Option<String>,
}

fn update_all() -> Round {
    // The daily look and the button in Settings use the same folders.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut round = Round::default();
    for m in metas().into_values() {
        if store_id(&m.store_id).as_deref() != Some(m.store_id.as_str()) {
            continue;
        }
        let id = m.store_id.as_str();
        let v = match newest(id, &m.version) {
            Ok(Some(v)) => v,
            Ok(None) => continue,
            Err(e) => {
                round.failed = Some(e);
                continue;
            }
        };
        let there = |dir: std::path::PathBuf| read_manifest(&dir).is_ok_and(|x| x["version"].as_str() == Some(v.as_str()));
        if there(ready_dir(id)) || there(waiting_dir(id)) {
            continue;
        }
        match check(id) {
            Ok(o) if o.new_access.is_empty() => {
                let _ = std::fs::remove_dir_all(ready_dir(id));
                if let Err(e) = std::fs::rename(waiting_dir(id), ready_dir(id)) {
                    eprintln!("extension {id}: {e}");
                }
            }
            Ok(_) => round.asks = true,
            Err(e) => {
                eprintln!("extension {id}: {e}");
                round.failed = Some(e);
            }
        }
    }
    round
}

/// "Check for updates" in Settings, in one sentence.
pub fn update_now<R: Runtime>(app: &AppHandle<R>) -> Result<String, String> {
    let before = metas();
    let round = update_all();
    #[cfg(windows)]
    if anything_to_renew() {
        renew_now(app)?;
    }
    #[cfg(not(windows))]
    let _ = app;
    let after = metas();
    let names = |f: &dyn Fn(&String, &Meta) -> bool| {
        let mut v: Vec<String> = after.iter().filter(|(id, m)| f(id, m)).map(|(_, m)| m.name.clone()).collect();
        v.sort();
        v.join(", ")
    };
    let done = names(&|id, m| before.get(id).is_some_and(|b| b.version != m.version));
    let later = names(&|_, m| !m.store_id.is_empty() && ready_dir(&m.store_id).exists());
    let mut said = vec![];
    if !done.is_empty() {
        said.push(format!("Updated: {done}."));
    }
    if !later.is_empty() {
        said.push(format!("Ready at Seek's next start: {later}."));
    }
    if round.asks || names(&|_, m| !m.store_id.is_empty() && read_manifest(&waiting_dir(&m.store_id)).is_ok_and(|v| crate::crx::newer(v["version"].as_str().unwrap_or(""), &m.version))) != "" {
        said.push("One wants more access: see below.".into());
    }
    match round.failed {
        Some(e) => said.push(format!("Not all could be checked: {e}")),
        None if said.is_empty() => said.push("Everything is up to date.".into()),
        None => {}
    }
    Ok(said.join(" "))
}

/// Puts newer versions in place of the old ones, before anything runs them.
/// The folder keeps its name: the engine knows an extension by it.
pub fn put_in_place() {
    // WebView2 would go on with the old version's background part (seen): on
    // Windows the ones in use wait for `renew`.
    swap(|m| cfg!(windows) && !m.off);
}

/// The same for the ones in use on Windows, a moment after the start: adding an
/// extension again from its folder is what makes the engine take all of it.
#[cfg(windows)]
fn renew<R: Runtime>(app: &AppHandle<R>) {
    if !anything_to_renew() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if let Err(e) = renew_now(&app) {
            eprintln!("extension: {e}");
        }
    });
}

/// Added by a Seek that didn't help them yet (2.3.0 and before), or not as well as now.
#[cfg(windows)]
fn unhelped() -> Vec<(std::path::PathBuf, serde_json::Value)> {
    let dirs = metas().into_values().filter(|m| !m.off && !m.store_id.is_empty()).map(|m| std::path::PathBuf::from(m.dir));
    dirs.filter_map(|d| read_manifest(&d).ok().map(|v| (d, v))).filter(|(d, v)| needs_help(d, v).is_some()).collect()
}

#[cfg(windows)]
fn anything_to_renew() -> bool {
    !unhelped().is_empty() || metas().values().any(|m| !m.off && !m.store_id.is_empty() && ready_dir(&m.store_id).exists())
}

#[cfg(windows)]
fn renew_now<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    // First a page to add them through: without one they stay as they are.
    let host = host(app)?;
    let mut again = swap(|m| m.off);
    again.extend(unhelped().into_iter().filter(|(d, v)| help_windows(d, v)).map(|(d, _)| d.to_string_lossy().to_string()));
    for dir in again {
        if let Err(e) = crate::webview2::add_extension(&host.0, dir) {
            eprintln!("extension: {e}");
        }
    }
    crate::browser::emit_all(app, "extensions", ());
    Ok(())
}

/// The folders that hold a newer version now.
fn swap(not: impl Fn(&Meta) -> bool) -> Vec<String> {
    let mut all = metas();
    let mut done = Vec::new();
    for m in all.values_mut() {
        let (id, dir) = (m.store_id.clone(), std::path::PathBuf::from(&m.dir));
        let ready = ready_dir(&id);
        if id.is_empty() || !ready.exists() || not(m) {
            continue;
        }
        if let Some(new) = replace(&id, &dir, &ready, m) {
            *m = new;
            done.push(m.dir.clone());
        }
    }
    if !done.is_empty() {
        crate::store::save(FILE, &all);
    }
    done
}

fn replace(id: &str, dir: &std::path::Path, ready: &std::path::Path, old: &Meta) -> Option<Meta> {
    let manifest = read_manifest(ready).ok();
    let good = manifest.filter(|v| crate::crx::newer(v["version"].as_str().unwrap_or(""), &old.version) && access(v).iter().all(|a| old.agreed().contains(a)));
    let Some(manifest) = good else {
        let _ = std::fs::remove_dir_all(ready);
        return None;
    };
    let aside = dir.with_file_name(format!("old-{id}"));
    let _ = std::fs::remove_dir_all(&aside);
    // Still in use somewhere: next time.
    std::fs::rename(dir, &aside).ok()?;
    if std::fs::rename(ready, dir).is_err() {
        let _ = std::fs::rename(&aside, dir);
        return None;
    }
    let _ = std::fs::remove_dir_all(&aside);
    help_windows(dir, &manifest);
    let mut new = meta_of(id, dir, &manifest);
    (new.off, new.pinned) = (old.off, old.pinned);
    Some(new)
}

fn unpack(id: &str, zip: &[u8], dir: &std::path::Path) -> Result<(), String> {
    let zip_path = crate::store::path("extensions").join(format!("{id}.zip"));
    std::fs::write(&zip_path, zip).map_err(|e| e.to_string())?;
    // Windows' own tar unpacks zip files.
    let mut tar = std::process::Command::new("tar");
    tar.arg("-xf").arg(&zip_path).arg("-C").arg(dir);
    #[cfg(windows)]
    tar.creation_flags(0x0800_0000);
    let ok = tar.status().map(|s| s.success()).unwrap_or(false);
    let _ = std::fs::remove_file(&zip_path);
    if ok { Ok(()) } else { Err("Couldn't unpack the extension.".into()) }
}

/// Downloads an extension (a Chrome Web Store link, or an ID from there or from
/// Seek's own store), without adding it.
pub fn check(input: &str) -> Result<Offer, String> {
    let id = store_id(input).ok_or("Paste a Chrome Web Store link, or an extension's 32-letter ID.")?;
    let dir = waiting_dir(&id);
    let empty = || {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())
    };
    if crate::shop::is_ours(&id) {
        empty()?;
        if let Err(e) = crate::shop::download(&id, &dir) {
            let _ = std::fs::remove_dir_all(&dir); // never half of one
            return Err(e);
        }
    } else {
        let crx = download_crx(&id)?;
        let zip = crate::crx::opened(&crx, &id)?;
        empty()?;
        unpack(&id, zip, &dir)?;
    }
    let _ = std::fs::remove_dir_all(dir.join("_metadata"));
    let manifest = read_manifest(&dir)?;
    let access = access(&manifest);
    let old = metas().into_values().find(|m| m.store_id == id);
    Ok(Offer {
        name: localized(&dir, &manifest, manifest["name"].as_str().unwrap_or(&id)),
        version: manifest["version"].as_str().unwrap_or("").to_string(),
        new_access: old.as_ref().map(|m| m.agreed()).map(|had| access.iter().filter(|a| !had.contains(a)).cloned().collect()).unwrap_or_default(),
        added: old.is_some(),
        about: about(&dir, &manifest),
        icon: icon(&dir, &manifest),
        access,
        id,
    })
}

/// Adds exactly the copy `check` showed you.
pub fn add<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<Extension, String> {
    let id = store_id(id).filter(|i| i == id).ok_or("Unknown extension.")?;
    let new = waiting_dir(&id);
    let manifest = read_manifest(&new).map_err(|_| "Look it up again first.".to_string())?;
    let dir = crate::store::path("extensions").join(&id);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&new, &dir).map_err(|e| format!("Couldn't put it in place: {e}"))?;
    help_windows(&dir, &manifest);
    let installed = crate::webview2::add_extension(&host(app)?.0, dir.to_string_lossy().to_string())?;
    let _ = std::fs::remove_dir_all(ready_dir(&id));
    let mut meta = meta_of(&id, &dir, &manifest);
    if meta.name.is_empty() {
        meta.name = installed.name.clone();
    }
    let mut all = metas();
    meta.pinned = all.get(&installed.id).is_some_and(|m| m.pinned);
    all.insert(installed.id.clone(), meta);
    crate::store::save(FILE, &all);
    list(app)?.into_iter().find(|e| e.id == installed.id).ok_or_else(|| "Added, but WebView2 doesn't list it.".to_string())
}

pub fn list<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<Extension>, String> {
    let mut all = metas();
    if all.is_empty() {
        return Ok(vec![]);
    }
    // Without a page to ask: as they were last seen. Making one for this alone
    // would cost memory at every start on an empty new tab.
    #[cfg(windows)]
    let page = crate::browser::plain_page(app);
    #[cfg(not(windows))]
    let page = host(app).ok().map(|h| h.0);
    let there = page.and_then(|wv| crate::webview2::list_extensions(&wv).ok());
    let mut lost = std::collections::HashSet::new();
    if let Some(there) = there {
        // WebView2's own built-ins (PDF viewer, clipboard) aren't yours to manage.
        let mut changed = false;
        for (id, m) in all.iter_mut() {
            // The engine may not have it yet (just started) or not any more. It used
            // to vanish from Seek then, puzzle button and all, with no way back.
            let Some(e) = there.iter().find(|e| &e.id == id) else {
                lost.insert(id.clone());
                continue;
            };
            changed |= m.off == e.enabled;
            m.off = !e.enabled;
            if m.name.is_empty() || m.name.starts_with("__MSG_") {
                m.name = e.name.clone();
            }
        }
        if changed {
            let mut kept = metas();
            for (id, m) in &all {
                if let Some(k) = kept.get_mut(id) {
                    k.off = m.off;
                }
            }
            crate::store::save(FILE, &kept);
        }
    }
    let mut out: Vec<Extension> = all
        .into_iter()
        .map(|(id, m)| {
            let access = m.agreed();
            let dir = std::path::Path::new(&m.dir);
            let manifest = read_manifest(dir).unwrap_or_default();
            // A copy you looked up and left counts too: it is the same question.
            let newer = read_manifest(&waiting_dir(&m.store_id)).ok().filter(|v| !m.store_id.is_empty() && crate::crx::newer(v["version"].as_str().unwrap_or(""), &m.version)).map(|v| Newer {
                version: v["version"].as_str().unwrap_or("").to_string(),
                access: self::access(&v).into_iter().filter(|a| !access.contains(a)).collect(),
            });
            Extension {
                about: about(dir, &manifest),
                icon: icon(dir, &manifest),
                pinned: m.pinned,
                lost: lost.contains(&id),
                unpacked: !in_seeks_folder(dir),
                folder: if in_seeks_folder(dir) { String::new() } else { m.dir.clone() },
                user_scripts: cfg!(windows) && wants_user_scripts(&manifest),
                name: m.name,
                id,
                enabled: !m.off,
                version: m.version,
                ours: crate::shop::is_ours(&m.store_id),
                store_id: m.store_id,
                // On the Mac a button without a popup works too.
                has_popup: !m.popup.is_empty() || (cfg!(target_os = "macos") && m.button),
                has_options: !m.options.is_empty(),
                access,
                newer,
            }
        })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    Ok(out)
}

/// Gives the engine an extension again that it lost.
pub fn repair<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    let mut all = metas();
    let mut m = all.get(id).cloned().ok_or("Unknown extension.")?;
    if read_manifest(std::path::Path::new(&m.dir)).is_err() {
        return Err("Its files are gone. Remove it and add it again.".into());
    }
    let there = crate::webview2::add_extension(&host(app)?.0, m.dir.clone())?;
    m.off = false;
    all.remove(id);
    all.insert(there.id, m);
    crate::store::save(FILE, &all);
    Ok(())
}

/// Seek's own copy, not a folder of yours? Only those may be changed or deleted.
fn in_seeks_folder(dir: &std::path::Path) -> bool {
    inside(dir, &crate::store::path("extensions"))
}

fn inside(dir: &std::path::Path, home: &std::path::Path) -> bool {
    let real = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let (dir, home) = (real(dir), real(home));
    dir != home && dir.starts_with(&home)
}

fn wants_user_scripts(manifest: &serde_json::Value) -> bool {
    ["permissions", "optional_permissions"].iter().any(|k| manifest[k].as_array().is_some_and(|l| l.iter().any(|p| p == "userScripts")))
}

/// Developer mode: an extension straight from a folder of yours. It stays there,
/// and nothing in it is changed.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn load<R: Runtime>(app: &AppHandle<R>, dir: &str) -> Result<Extension, String> {
    if !crate::settings::get().ext_dev {
        return Err("Turn on developer mode first.".into());
    }
    let path = std::path::Path::new(dir);
    if in_seeks_folder(path) {
        return Err("That is Seek's own copy of an extension you already have.".into());
    }
    let manifest = read_manifest(path).map_err(|e| if path.join("manifest.json").exists() { e } else { "There is no manifest.json in that folder. Pick the folder that has it.".into() })?;
    put(app, None, "", path, &manifest)
}

/// Developer mode: the engine reads its files again.
pub fn reload<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<Extension, String> {
    let m = metas().get(id).cloned().ok_or("Unknown extension.")?;
    let dir = std::path::PathBuf::from(&m.dir);
    let manifest = read_manifest(&dir)?;
    close_windows(app, id);
    put(app, Some(id), &m.store_id, &dir, &manifest)
}

/// Hands a folder to the engine and keeps what Seek knows about it. `was`: its
/// ID until now (another "key" in its manifest gives it a new one).
fn put<R: Runtime>(app: &AppHandle<R>, was: Option<&str>, store_id: &str, dir: &std::path::Path, manifest: &serde_json::Value) -> Result<Extension, String> {
    let host = host(app)?;
    let there = crate::webview2::add_extension(&host.0, dir.to_string_lossy().to_string())?;
    let mut all = metas();
    let old = was.and_then(|w| all.remove(w));
    if let Some(w) = was.filter(|w| *w != there.id) {
        let _ = crate::webview2::remove_extension(&host.0, w.to_string());
    }
    let mut meta = meta_of(store_id, dir, manifest);
    if meta.name.is_empty() || meta.name.starts_with("__MSG_") {
        meta.name = there.name.clone();
    }
    meta.pinned = old.or_else(|| all.get(&there.id).cloned()).is_some_and(|m| m.pinned);
    all.insert(there.id.clone(), meta);
    crate::store::save(FILE, &all);
    list(app)?.into_iter().find(|e| e.id == there.id).ok_or_else(|| "Added, but the engine doesn't list it.".to_string())
}

/// Where its files are.
pub fn folder(id: &str) -> Result<std::path::PathBuf, String> {
    let dir = std::path::PathBuf::from(metas().get(id).cloned().ok_or("Unknown extension.")?.dir);
    if dir.is_dir() { Ok(dir) } else { Err("Its folder is gone.".into()) }
}

pub fn pin(id: &str, on: bool) -> Result<(), String> {
    let mut all = metas();
    all.get_mut(id).ok_or("Unknown extension.")?.pinned = on;
    crate::store::save(FILE, &all);
    Ok(())
}

/// Its popup and options window: they would be left with a dead page.
fn close_windows<R: Runtime>(app: &AppHandle<R>, id: &str) {
    for (label, w) in app.webview_windows() {
        if label.starts_with("ext-") && label.contains(id) {
            let _ = w.close();
        }
    }
}

pub fn remove<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    close_windows(app, id);
    // One the engine lost has nothing there to remove.
    #[allow(unused_mut)]
    let mut known = true;
    #[cfg(windows)]
    if let Ok(list) = crate::webview2::list_extensions(&host(app)?.0) {
        known = list.iter().any(|e| e.id == id);
    }
    if !known {
        return forget(id);
    }
    crate::webview2::remove_extension(&host(app)?.0, id.to_string())?;
    forget(id)
}

fn forget(id: &str) -> Result<(), String> {
    let mut all = metas();
    if let Some(m) = all.remove(id) {
        // A folder of yours (developer mode) stays where it is.
        if in_seeks_folder(std::path::Path::new(&m.dir)) {
            let _ = std::fs::remove_dir_all(&m.dir);
        }
        if !m.store_id.is_empty() {
            let _ = std::fs::remove_dir_all(waiting_dir(&m.store_id));
            let _ = std::fs::remove_dir_all(ready_dir(&m.store_id));
        }
    }
    crate::store::save(FILE, &all);
    Ok(())
}

pub fn enable<R: Runtime>(app: &AppHandle<R>, id: &str, on: bool) -> Result<(), String> {
    if !on {
        close_windows(app, id);
    }
    crate::webview2::enable_extension(&host(app)?.0, id.to_string(), on)?;
    let mut all = metas();
    if let Some(m) = all.get_mut(id) {
        m.off = !on;
        crate::store::save(FILE, &all);
    }
    Ok(())
}

/// Where a popup goes: by its button (left, top, right, bottom), below it or
/// above it, and never off the screen (left, top, right, bottom). `edge`: the
/// right side of Seek's window, which it keeps to where it can.
#[cfg_attr(not(windows), allow(dead_code))]
fn popup_place(button: [f64; 4], edge: f64, size: (f64, f64), screen: [f64; 4]) -> (f64, f64) {
    const GAP: f64 = 6.0;
    let (w, h) = size;
    // Lined up with its button's left side, or with its right side where that would stick out.
    let mut x = if button[0] + w > edge { button[2] - w } else { button[0] };
    x = x.min(screen[2] - w - GAP).max(screen[0] + GAP);
    let below = button[3] + GAP;
    let above = button[1] - GAP - h;
    let y = if below + h <= screen[3] - GAP || above < screen[1] + GAP { below } else { above };
    (x, y.min(screen[3] - h - GAP).max(screen[1] + GAP))
}

/// The popup that just closed because you clicked elsewhere: if that was its own
/// button, the click only closes it.
#[cfg(windows)]
static CLOSED: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);

/// Opens an extension's popup at its button (`at`: left, top, right, bottom in
/// `window`), or its options page in a window.
pub fn open<R: Runtime>(app: &AppHandle<R>, window: &tauri::Window<R>, id: &str, which: &str, at: Option<[f64; 4]>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if true {
        return crate::macext::open(id, which);
    }
    let m = metas().get(id).cloned().ok_or("Seek doesn't know that extension's pages.")?;
    let popup = which != "options";
    let page = if popup { &m.popup } else { &m.options };
    if page.is_empty() {
        return Err("This extension has no such page.".into());
    }
    // Numbered: the last one's window may still be closing.
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let kind = if popup { "ext-popup-" } else { "ext-page-" };
    let mut same = false;
    for (label, w) in app.webview_windows() {
        let mine = label.starts_with(&format!("{kind}{id}"));
        if mine && !popup {
            let _ = w.unminimize();
            let _ = w.set_focus();
            return Ok(());
        }
        // One popup at a time; its own button again closes it.
        if popup && label.starts_with(kind) {
            same |= mine;
            let _ = w.close();
        }
    }
    #[cfg(windows)]
    if popup && !same {
        same = CLOSED.lock().unwrap().take().is_some_and(|(of, when)| of == id && when.elapsed().as_millis() < 400);
    }
    if same {
        return Ok(());
    }
    let label = format!("{kind}{id}-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let url: tauri::Url = format!("chrome-extension://{id}/{}", page.trim_start_matches('/')).parse().map_err(|e| format!("{e}"))?;
    // The page you were on, so the popup's "current tab" is that page.
    let front = crate::browser::active_webview(app)
        .and_then(|(tid, _)| crate::browser::with(app, |b| b.get(tid).map(|t| (t.url.clone(), t.title.clone(), t.favicon.clone()))))
        .unwrap_or_default();
    let front = serde_json::json!({ "url": front.0, "title": front.1, "favicon": front.2 });
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(&m.name)
        .on_navigation({
            let app = app.clone();
            move |url| !crate::omnibox::is_internal(url) && !crate::browser::own_page(&app, url.as_str())
        })
        .disable_drag_drop_handler()
        .on_new_window({
            // Its links into new windows: a tab in Seek.
            let app = app.clone();
            move |url, _| {
                let app = app.clone();
                if crate::browser::own_page(&app, url.as_str()) {
                    return tauri::webview::NewWindowResponse::Deny;
                }
                if matches!(url.scheme(), "http" | "https" | "chrome-extension") && !crate::omnibox::is_internal(&url) {
                    tauri::async_runtime::spawn(async move { crate::browser::open(&app, url.to_string(), false, false) });
                }
                tauri::webview::NewWindowResponse::Deny
            }
        })
        .initialization_script(format!("({})({front});", include_str!("../scripts/extpopup.js")))
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    #[cfg(windows)]
    if popup {
        return at_button(b, window, id, at);
    }
    let _ = (window, at);
    let w = b.inner_size(900.0, 700.0).build().map_err(|e| e.to_string())?;
    crate::webview2::close_with_page(&w);
    crate::webview2::full_screen_key(&w);
    #[cfg(windows)]
    crate::pagelook::window(&w);
    Ok(())
}

/// A popup as in Chrome: at its button, as big as its page, gone when you click
/// elsewhere. extpopup.js says how big the page is; until then nothing shows.
#[cfg(windows)]
fn at_button<R: Runtime>(b: WebviewWindowBuilder<R, AppHandle<R>>, window: &tauri::Window<R>, id: &str, at: Option<[f64; 4]>) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let corner = window.inner_position().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let room = window.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    // No button to go by: the top right, where Chrome has it.
    let at = at.filter(|r| r.iter().all(|v| v.is_finite())).unwrap_or([room.width - 60.0, 8.0, room.width - 30.0, 38.0]);
    let button = [corner.x + at[0], corner.y + at[1], corner.x + at[2], corner.y + at[3]];
    let edge = corner.x + room.width;
    let screen = match window.current_monitor() {
        Ok(Some(m)) => {
            let a = m.work_area();
            let (p, s) = (a.position.to_logical::<f64>(scale), a.size.to_logical::<f64>(scale));
            [p.x, p.y, p.x + s.width, p.y + s.height]
        }
        _ => [corner.x, corner.y, edge, corner.y + room.height],
    };
    let fits = move |w: f64, h: f64| {
        let w = w.clamp(120.0, 800.0).min(screen[2] - screen[0] - 12.0);
        let h = h.clamp(40.0, 600.0).min(screen[3] - screen[1] - 12.0);
        (w, h, popup_place(button, edge, (w, h), screen))
    };
    let (_, _, first) = fits(360.0, 400.0);
    let w = b
        .visible(false)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .owner_raw(window.hwnd().map_err(|e| e.to_string())?)
        // Small at first, as in Chrome: a page that fills its window would never shrink.
        .inner_size(200.0, 60.0)
        .position(first.0, first.1)
        .build()
        .map_err(|e| e.to_string())?;
    crate::webview2::close_with_page(&w);
    crate::webview2::rounded(&w);
    let shown = std::sync::Arc::new(AtomicBool::new(false));
    let show = {
        let (w, shown) = (w.clone(), shown.clone());
        move |size: (f64, f64)| {
            let (width, height, (x, y)) = fits(size.0, size.1);
            let _ = w.set_size(tauri::LogicalSize::new(width, height));
            let _ = w.set_position(tauri::LogicalPosition::new(x, y));
            if !shown.swap(true, Ordering::SeqCst) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    };
    {
        let (show, w) = (show.clone(), w.clone());
        crate::webview2::on_message(&w.clone(), move |v| match v["seek"].as_str() {
            Some("popup-size") => show((v["w"].as_f64().unwrap_or(0.0), v["h"].as_f64().unwrap_or(0.0))),
            Some("popup-close") => {
                let _ = w.close();
            }
            _ => {}
        });
    }
    let (app, label, id) = (w.app_handle().clone(), w.label().to_string(), id.to_string());
    std::thread::spawn(move || {
        let begun = std::time::Instant::now();
        let mut was_in_front = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let Some(w) = app.get_webview_window(&label) else { return };
            if !shown.load(Ordering::SeqCst) {
                // It never said its size: the usual one.
                if begun.elapsed().as_millis() > 2500 {
                    show((400.0, 600.0));
                }
                continue;
            }
            if crate::webview2::has_front(&w) {
                was_in_front = true;
            } else if was_in_front {
                *CLOSED.lock().unwrap() = Some((id, std::time::Instant::now()));
                let _ = w.close();
                return;
            }
        }
    });
    Ok(())
}

/// Only in debug builds, for tools/smoke/extensions.py: adds one from the Web
/// Store the way Settings does, and presses its button.
#[cfg(all(debug_assertions, target_os = "macos"))]
pub fn try_one(app: AppHandle) {
    let Ok(ids) = std::env::var("SEEK_TRY_EXTENSION") else { return };
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        for id in ids.split(',') {
            let added = check(id).and_then(|o| add(&app, &o.id));
            eprintln!("added {id}: {added:?}");
            std::thread::sleep(std::time::Duration::from_secs(8));
            eprintln!("popup {id}: {:?}", app.get_window("main").ok_or("no window".to_string()).and_then(|w| open(&app, &w, id, "popup", None)));
            std::thread::sleep(std::time::Duration::from_secs(8));
        }
        eprintln!("tried all");
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn says_what_an_extension_can_do() {
        let v = serde_json::json!({ "permissions": ["storage", "tabs", "history", "brandNew"], "host_permissions": ["https://*.example.com/*"] });
        assert_eq!(super::access(&v), ["Read and change pages on example.com", "See the pages you visit", "Other: brandNew"]);
        for h in ["<all_urls>", "*://*/*", "https://*/*"] {
            assert_eq!(super::access(&serde_json::json!({ "permissions": [h] })), ["Read and change everything on every site"]);
        }
    }

    #[test]
    fn a_folder_of_yours_is_never_seeks_to_delete() {
        let root = std::env::temp_dir().join(format!("seek-dev-{}", std::process::id()));
        let home = root.join("extensions");
        for d in ["extensions/abc", "mine", "extensions-mine"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        assert!(super::inside(&home.join("abc"), &home));
        for d in ["mine", "extensions-mine", "extensions", "extensions/../mine", "."] {
            assert!(!super::inside(&root.join(d), &home), "{d}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn knows_who_wants_user_scripts() {
        assert!(super::wants_user_scripts(&serde_json::json!({ "permissions": ["storage", "userScripts"] })));
        assert!(super::wants_user_scripts(&serde_json::json!({ "optional_permissions": ["userScripts"] })));
        assert!(!super::wants_user_scripts(&serde_json::json!({ "permissions": ["scripting"] })));
    }

    #[test]
    fn a_popup_stays_by_its_button_and_on_the_screen() {
        let screen = [0.0, 0.0, 1920.0, 1040.0];
        // The puzzle at the foot of the column: above it.
        assert_eq!(super::popup_place([150.0, 1000.0, 180.0, 1030.0], 1920.0, (380.0, 600.0), screen), (150.0, 394.0));
        // At the right end of the bar on top: below it, right sides lined up.
        assert_eq!(super::popup_place([1800.0, 8.0, 1830.0, 38.0], 1900.0, (380.0, 600.0), screen), (1450.0, 44.0));
        // Half way down with room on neither side, and a window half off the screen.
        assert_eq!(super::popup_place([150.0, 500.0, 180.0, 530.0], 1920.0, (380.0, 600.0), screen), (150.0, 434.0));
        assert_eq!(super::popup_place([-90.0, 1000.0, -60.0, 1030.0], 900.0, (380.0, 600.0), screen), (6.0, 394.0));
        // A second screen on the left.
        assert_eq!(super::popup_place([-1800.0, 900.0, -1770.0, 930.0], -900.0, (300.0, 200.0), [-1920.0, 0.0, 0.0, 1040.0]), (-1800.0, 694.0));
    }

    #[test]
    fn takes_a_sharp_picture_from_its_own_folder_only() {
        let root = std::env::temp_dir().join(format!("seek-icon-{}", std::process::id()));
        let dir = root.join("x");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("secret.png"), "no").unwrap();
        for (name, text) in [("16.png", "a"), ("48.png", "b"), ("128.png", "c")] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let of = |v| super::icon(&dir, &v);
        assert_eq!(of(serde_json::json!({ "icons": { "128": "128.png", "48": "/48.png", "16": "16.png" } })), "data:image/png;base64,Yg==");
        assert_eq!(of(serde_json::json!({ "icons": { "48": "gone.png", "16": "16.png" } })), "data:image/png;base64,YQ==");
        assert_eq!(of(serde_json::json!({ "action": { "default_icon": "128.png" } })), "data:image/png;base64,Yw==");
        for bad in ["../secret.png", "C:/x.png", "page.html"] {
            assert_eq!(of(serde_json::json!({ "icons": { "48": bad } })), "");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_background_script_gets_seeks_part_once() {
        let dir = std::env::temp_dir().join(format!("seek-help-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = || std::fs::read_to_string(dir.join("bg.js")).unwrap();
        std::fs::write(dir.join("bg.js"), "\"use strict\";run()").unwrap();
        let m = serde_json::json!({ "background": { "service_worker": "/bg.js" } });
        assert!(super::help_windows(&dir, &m));
        let once = read();
        assert!(once.starts_with("\"use strict\";") && once.contains("__seekWindows") && once.ends_with("\"use strict\";run()"));
        assert!(!super::help_windows(&dir, &m));
        assert_eq!(read(), once);
        // One that an older Seek helped gets today's.
        std::fs::write(dir.join("bg.js"), format!("\"use strict\";\nold(){}\"use strict\";run()", super::HELPED)).unwrap();
        assert!(super::help_windows(&dir, &m));
        assert_eq!(read(), once);
        for other in ["../bg.js", "C:/bg.js", "none.js"] {
            assert!(!super::help_windows(&dir, &serde_json::json!({ "background": { "service_worker": other } })));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_version_takes_the_old_ones_place() {
        let root = std::env::temp_dir().join(format!("seek-ext-{}", std::process::id()));
        let (dir, ready) = (root.join("x"), root.join("ready-x"));
        let put = |d: &std::path::Path, version: &str, permission: &str| {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("manifest.json"), format!(r#"{{"name":"X","version":"{version}","permissions":["{permission}"],"action":{{"default_popup":"p.html"}}}}"#)).unwrap();
        };
        put(&dir, "1.9", "tabs");
        let mut old = super::meta_of("x", &dir, &super::read_manifest(&dir).unwrap());
        (old.off, old.pinned) = (true, true);
        put(&ready, "1.10", "tabs");
        let new = super::replace("x", &dir, &ready, &old).unwrap();
        assert_eq!((new.version.as_str(), new.popup.as_str(), new.off, new.pinned), ("1.10", "p.html", true, true));
        assert_eq!(super::read_manifest(&dir).unwrap()["version"], "1.10");
        assert!(!ready.exists() && !root.join("old-x").exists());
        // An older one, one that wants more, and half of one stay out.
        for (version, permission) in [("1.2", "tabs"), ("2.0", "cookies")] {
            put(&ready, version, permission);
            assert!(super::replace("x", &dir, &ready, &new).is_none() && !ready.exists());
        }
        std::fs::create_dir_all(&ready).unwrap();
        assert!(super::replace("x", &dir, &ready, &new).is_none());
        assert_eq!(super::read_manifest(&dir).unwrap()["version"], "1.10");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn finds_ids() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        assert_eq!(super::store_id(&format!("https://chromewebstore.google.com/detail/ublock-origin-lite/{id}")).as_deref(), Some(id));
        assert_eq!(super::store_id(id).as_deref(), Some(id));
        assert_eq!(super::store_id("hello"), None);
    }

    #[test]
    fn merges_feature_lists() {
        let a = super::merge_args("--disable-features=A,B --accept-lang=de-LU,de", "--disable-features=C,A --enable-features=X --foo");
        assert_eq!(a, "--enable-features=X --disable-features=A,B,C --accept-lang=de-LU,de --foo");
        assert_eq!(super::merge_args("--disable-features=A --x", ""), "--disable-features=A --x");
    }
}

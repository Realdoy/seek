// Chrome extensions, through WebView2's own extension support.
// You paste a Chrome Web Store link (or an extension's ID); Seek downloads the
// .crx from Google's update server, unpacks it into its folder and hands it to
// WebView2, which keeps it in Seek's profile. WebView2 has no toolbar, so an
// extension's popup or options page opens in a small window of its own.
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
    pub has_popup: bool,
    pub has_options: bool,
    pub access: Vec<String>,
    pub newer: Option<Newer>,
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
    }
}

/// What Seek puts before an extension's background script (why: in that file).
const HELP: &str = include_str!("../scripts/extwindows.js");
const HELPED: &str = "\n/* end of Seek's part */\n";

/// The background script that doesn't have it yet, and its text. Only WebView2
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
    (!text.contains(HELPED)).then_some((file, text))
}

/// True if it was put in now.
fn help_windows(dir: &std::path::Path, manifest: &serde_json::Value) -> bool {
    let Some((file, text)) = needs_help(dir, manifest) else { return false };
    let text = text.trim_start_matches('\u{feff}');
    // "use strict" only counts at the very start.
    let strict = if text.trim_start().get(1..11) == Some("use strict") { "\"use strict\";\n" } else { "" };
    std::fs::write(file, format!("{strict}{HELP}{HELPED}{text}")).is_ok()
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
        if crate::settings::get().auto_update && update_all() {
            crate::browser::emit_all(&app, "extensions", ());
        }
        std::thread::sleep(std::time::Duration::from_secs(24 * 3600));
    });
}

/// Is one of them waiting for your yes?
fn update_all() -> bool {
    let mut asks = false;
    for m in metas().into_values() {
        if store_id(&m.store_id).as_deref() != Some(m.store_id.as_str()) {
            continue;
        }
        let id = m.store_id.as_str();
        let Ok(Some(v)) = newest(id, &m.version) else { continue };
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
            Ok(_) => asks = true,
            Err(e) => eprintln!("extension {id}: {e}"),
        }
    }
    asks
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
    // Added by a Seek that didn't help them yet (2.3.0 and before).
    let unhelped = || -> Vec<(std::path::PathBuf, serde_json::Value)> {
        let dirs = metas().into_values().filter(|m| !m.off && !m.store_id.is_empty()).map(|m| std::path::PathBuf::from(m.dir));
        dirs.filter_map(|d| read_manifest(&d).ok().map(|v| (d, v))).filter(|(d, v)| needs_help(d, v).is_some()).collect()
    };
    if unhelped().is_empty() && !metas().values().any(|m| !m.off && !m.store_id.is_empty() && ready_dir(&m.store_id).exists()) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        // First a page to add them through: without one they stay as they are.
        let Ok(host) = host(&app) else { return };
        let mut again = swap(|m| m.off);
        again.extend(unhelped().into_iter().filter(|(d, v)| help_windows(d, v)).map(|(d, _)| d.to_string_lossy().to_string()));
        for dir in again {
            if let Err(e) = crate::webview2::add_extension(&host.0, dir) {
                eprintln!("extension: {e}");
            }
        }
        crate::browser::emit_all(&app, "extensions", ());
    });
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
    new.off = old.off;
    Some(new)
}

/// Downloads an extension from a Chrome Web Store link or ID, without adding it.
pub fn check(input: &str) -> Result<Offer, String> {
    let id = store_id(input).ok_or("Paste a Chrome Web Store link, or an extension's 32-letter ID.")?;
    let crx = download_crx(&id)?;
    let zip = crate::crx::opened(&crx, &id)?;
    let root = crate::store::path("extensions");
    let dir = waiting_dir(&id);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let zip_path = root.join(format!("{id}.zip"));
    std::fs::write(&zip_path, zip).map_err(|e| e.to_string())?;
    // Windows' own tar unpacks zip files.
    let mut tar = std::process::Command::new("tar");
    tar.arg("-xf").arg(&zip_path).arg("-C").arg(&dir);
    #[cfg(windows)]
    tar.creation_flags(0x0800_0000);
    let ok = tar
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&zip_path);
    if !ok {
        return Err("Couldn't unpack the extension.".into());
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
    if let Some(there) = there {
        // WebView2's own built-ins (PDF viewer, clipboard) aren't yours to manage.
        let mut changed = false;
        all.retain(|id, m| {
            let Some(e) = there.iter().find(|e| &e.id == id) else { return false };
            changed |= m.off == e.enabled;
            m.off = !e.enabled;
            if m.name.is_empty() || m.name.starts_with("__MSG_") {
                m.name = e.name.clone();
            }
            true
        });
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
            // A copy you looked up and left counts too: it is the same question.
            let newer = read_manifest(&waiting_dir(&m.store_id)).ok().filter(|v| !m.store_id.is_empty() && crate::crx::newer(v["version"].as_str().unwrap_or(""), &m.version)).map(|v| Newer {
                version: v["version"].as_str().unwrap_or("").to_string(),
                access: self::access(&v).into_iter().filter(|a| !access.contains(a)).collect(),
            });
            Extension {
                name: m.name,
                id,
                enabled: !m.off,
                version: m.version,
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

pub fn remove<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    crate::webview2::remove_extension(&host(app)?.0, id.to_string())?;
    let mut all = metas();
    if let Some(m) = all.remove(id) {
        let _ = std::fs::remove_dir_all(&m.dir);
        if !m.store_id.is_empty() {
            let _ = std::fs::remove_dir_all(waiting_dir(&m.store_id));
            let _ = std::fs::remove_dir_all(ready_dir(&m.store_id));
        }
    }
    crate::store::save(FILE, &all);
    Ok(())
}

pub fn enable<R: Runtime>(app: &AppHandle<R>, id: &str, on: bool) -> Result<(), String> {
    crate::webview2::enable_extension(&host(app)?.0, id.to_string(), on)?;
    let mut all = metas();
    if let Some(m) = all.get_mut(id) {
        m.off = !on;
        crate::store::save(FILE, &all);
    }
    Ok(())
}

/// Opens an extension's popup or options page in a small window.
pub fn open<R: Runtime>(app: &AppHandle<R>, id: &str, which: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if true {
        return crate::macext::open(id, which);
    }
    let m = metas().get(id).cloned().ok_or("Seek doesn't know that extension's pages.")?;
    let page = if which == "options" { &m.options } else { &m.popup };
    if page.is_empty() {
        return Err("This extension has no such page.".into());
    }
    let label = format!("ext-{}", &id[..id.len().min(20)]);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.close();
    }
    let url: tauri::Url = format!("chrome-extension://{id}/{}", page.trim_start_matches('/')).parse().map_err(|e| format!("{e}"))?;
    let (w, h) = if which == "options" { (900.0, 700.0) } else { (400.0, 600.0) };
    // The page you were on, so the popup's "current tab" is that page.
    let front = crate::browser::active_webview(app)
        .and_then(|(tid, _)| crate::browser::with(app, |b| b.get(tid).map(|t| (t.url.clone(), t.title.clone(), t.favicon.clone()))))
        .unwrap_or_default();
    let front = serde_json::json!({ "url": front.0, "title": front.1, "favicon": front.2 });
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(&m.name)
        .on_navigation(|url| !crate::omnibox::is_internal(url))
        .inner_size(w, h)
        .disable_drag_drop_handler()
        .on_new_window({
            // Its links into new windows: a tab in Seek.
            let app = app.clone();
            move |url, _| {
                let app = app.clone();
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
    let w = b.build().map_err(|e| e.to_string())?;
    crate::webview2::full_screen_key(&w);
    #[cfg(windows)]
    crate::pagelook::window(&w);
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
            eprintln!("popup {id}: {:?}", open(&app, id, "popup"));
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
        old.off = true;
        put(&ready, "1.10", "tabs");
        let new = super::replace("x", &dir, &ready, &old).unwrap();
        assert_eq!((new.version.as_str(), new.popup.as_str(), new.off), ("1.10", "p.html", true));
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

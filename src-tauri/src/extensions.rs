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

fn ui<R: Runtime>(app: &AppHandle<R>) -> Result<tauri::Webview<R>, String> {
    app.get_webview("ui").ok_or_else(|| "Seek's window isn't ready.".to_string())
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

fn download_crx(id: &str) -> Result<Vec<u8>, String> {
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

fn fetch_crx(id: &str, version: &str) -> Result<Vec<u8>, String> {
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx2,crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
    );
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut res = agent.get(&url).call().map_err(|e| format!("Couldn't download it: {e}"))?;
    res.body_mut().with_config().limit(100 * 1024 * 1024).read_to_vec().map_err(|e| e.to_string())
}

/// The zip inside a .crx (versions 2 and 3).
fn zip_of(crx: &[u8]) -> Result<&[u8], String> {
    let u32_at = |i: usize| crx.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if crx.get(..4) != Some(b"Cr24") {
        return Err("That isn't an extension file (the Web Store may not have it).".into());
    }
    let start = match u32_at(4) {
        Some(3) => 12 + u32_at(8).ok_or("Broken file.")?,
        Some(2) => 16 + u32_at(8).ok_or("Broken file.")? + u32_at(12).ok_or("Broken file.")?,
        _ => return Err("Unknown extension file version.".into()),
    };
    crx.get(start..).ok_or_else(|| "Broken file.".to_string())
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

fn waiting_dir(id: &str) -> std::path::PathBuf {
    crate::store::path("extensions").join(format!("new-{id}"))
}

/// Downloads an extension from a Chrome Web Store link or ID, without adding it.
pub fn check(input: &str) -> Result<Offer, String> {
    let id = store_id(input).ok_or("Paste a Chrome Web Store link, or an extension's 32-letter ID.")?;
    let crx = download_crx(&id)?;
    let zip = zip_of(&crx)?;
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
    let installed = crate::webview2::add_extension(&ui(app)?, dir.to_string_lossy().to_string())?;
    let page = |a: &str, b: &str| manifest[a][b].as_str().unwrap_or("").to_string();
    let mut popup = page("action", "default_popup");
    if popup.is_empty() {
        popup = page("browser_action", "default_popup");
    }
    let mut options = page("options_ui", "page");
    if options.is_empty() {
        options = manifest["options_page"].as_str().unwrap_or("").to_string();
    }
    let name = localized(&dir, &manifest, manifest["name"].as_str().unwrap_or(&installed.name));
    let meta = Meta {
        store_id: id,
        dir: dir.to_string_lossy().to_string(),
        name,
        version: manifest["version"].as_str().unwrap_or("").to_string(),
        popup,
        options,
        button: manifest["action"].is_object() || manifest["browser_action"].is_object(),
        access: access(&manifest),
    };
    let mut all = metas();
    all.insert(installed.id.clone(), meta);
    crate::store::save(FILE, &all);
    list(app)?.into_iter().find(|e| e.id == installed.id).ok_or_else(|| "Added, but WebView2 doesn't list it.".to_string())
}

pub fn list<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<Extension>, String> {
    let all = metas();
    Ok(crate::webview2::list_extensions(&ui(app)?)?
        .into_iter()
        // WebView2's own built-ins (PDF viewer, clipboard) aren't yours to manage.
        .filter(|e| all.contains_key(&e.id))
        .map(|e| {
            let m = all.get(&e.id).cloned().unwrap_or_default();
            let access = m.agreed();
            Extension {
                name: if m.name.is_empty() || m.name.starts_with("__MSG_") { e.name.clone() } else { m.name.clone() },
                id: e.id,
                enabled: e.enabled,
                version: m.version,
                store_id: m.store_id,
                // On the Mac a button without a popup works too.
                has_popup: !m.popup.is_empty() || (cfg!(target_os = "macos") && m.button),
                has_options: !m.options.is_empty(),
                access,
            }
        })
        .collect())
}

pub fn remove<R: Runtime>(app: &AppHandle<R>, id: &str) -> Result<(), String> {
    crate::webview2::remove_extension(&ui(app)?, id.to_string())?;
    let mut all = metas();
    if let Some(m) = all.remove(id) {
        let _ = std::fs::remove_dir_all(&m.dir);
    }
    crate::store::save(FILE, &all);
    Ok(())
}

pub fn enable<R: Runtime>(app: &AppHandle<R>, id: &str, on: bool) -> Result<(), String> {
    crate::webview2::enable_extension(&ui(app)?, id.to_string(), on)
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
            std::thread::sleep(std::time::Duration::from_secs(6));
            crate::macext::look(id);
            std::thread::sleep(std::time::Duration::from_secs(5));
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

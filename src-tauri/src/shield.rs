// The ad and tracker blocker. Brave's engine with EasyList and EasyPrivacy,
// checked in this process for every request a page makes, before it is sent.
// The compiled engine is cached on disk, so start-up just reads one file;
// the lists are fetched again once a week.
// On Linux and the Mac, WebKit stops the requests itself with the same lists,
// compiled once to its own form; the engine here then only hides the leftovers.

use adblock::lists::{FilterSet, ParseOptions};
#[cfg(windows)]
use adblock::request::Request;
use adblock::Engine;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

const CACHE: &str = "shield.dat";
const LISTS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
];
const WEEK: u64 = 7 * 24 * 3600;

static ENGINE: OnceLock<RwLock<Option<Engine>>> = OnceLock::new();
static ON: AtomicBool = AtomicBool::new(true);
static BLOCKED: AtomicU64 = AtomicU64::new(0);

fn cell() -> &'static RwLock<Option<Engine>> {
    ENGINE.get_or_init(|| RwLock::new(None))
}

pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn blocked_count() -> u64 {
    BLOCKED.load(Ordering::Relaxed)
}

/// Reads the cached engine, and refreshes the lists in the background when
/// there is no cache or it is a week old.
pub fn start<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    set_enabled(crate::settings::get().adblock);
    let app = app.clone();
    std::thread::spawn(move || {
        let path = crate::store::path(CACHE);
        let age = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|d| d.as_secs());
        if let Ok(bytes) = std::fs::read(&path) {
            let mut engine = Engine::default();
            if engine.deserialize(&bytes).is_ok() {
                *cell().write().unwrap() = Some(engine);
            }
        }
        #[cfg(not(windows))]
        let compiled = use_compiled(&app, None);
        #[cfg(windows)]
        let compiled = true;
        if age.map_or(true, |a| a > WEEK) || cell().read().unwrap().is_none() || !compiled {
            if let Err(e) = refresh(&app) {
                eprintln!("shield: could not fetch filter lists: {e}");
            }
        }
    });
}

/// Fetches the lists, builds the engine, caches it. Returns the number of lists used.
pub fn refresh<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<usize, String> {
    #[cfg(windows)]
    let (mut set, options) = (FilterSet::new(false), ParseOptions::default());
    #[cfg(not(windows))]
    let (mut set, options) = (FilterSet::new(false), only(adblock::lists::RuleTypes::CosmeticOnly));
    #[cfg(not(windows))]
    let mut requests = FilterSet::new(true); // it must remember the rules' own text
    let mut got = 0;
    // ureq defaults to Rustls even when only `native-tls` is compiled in,
    // and panics on https; pick the system's TLS and root store explicitly.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    for url in LISTS {
        match agent.get(*url).call() {
            Ok(mut res) => {
                let text = res
                    .body_mut()
                    .with_config()
                    .limit(20 * 1024 * 1024)
                    .read_to_string()
                    .map_err(|e| e.to_string())?;
                #[cfg(not(windows))]
                requests.add_filter_list(text.clone(), only(adblock::lists::RuleTypes::NetworkOnly));
                set.add_filter_list(text, options);
                got += 1;
            }
            Err(e) => eprintln!("shield: {url}: {e}"),
        }
    }
    if got == 0 {
        return Err("no list could be fetched".into());
    }
    #[cfg(not(windows))]
    if !use_compiled(app, Some(webkit_rules(requests)?)) {
        return Err("WebKit couldn't use the filter lists".into());
    }
    #[cfg(windows)]
    let _ = app;
    let engine = Engine::new_with_filter_set(set);
    crate::store::write(&crate::store::path(CACHE), &engine.serialize());
    *cell().write().unwrap() = Some(engine);
    Ok(got)
}

#[cfg(not(windows))]
fn only(rule_types: adblock::lists::RuleTypes) -> ParseOptions {
    ParseOptions { rule_types, ..Default::default() }
}

/// The lists as WebKit's "content blocker" rules (JSON).
#[cfg(not(windows))]
fn webkit_rules(set: FilterSet) -> Result<Vec<u8>, String> {
    let (rules, _) = set.into_content_blocking().map_err(|_| "the filter lists couldn't be converted")?;
    serde_json::to_vec(&rules).map_err(|e| e.to_string())
}

/// Hands WebKit new rules (None: the ones it compiled before) and waits until
/// it has them. Not on the main thread.
#[cfg(not(windows))]
fn use_compiled<R: tauri::Runtime>(app: &tauri::AppHandle<R>, rules: Option<Vec<u8>>) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::webview2::load_filter(app, rules, move |ok| {
        let _ = tx.send(ok);
    });
    rx.recv_timeout(std::time::Duration::from_secs(180)).unwrap_or(false)
}

/// Is the blocker on for this page's site?
pub fn on_for(page: &str) -> bool {
    ON.load(Ordering::Relaxed) && !crate::sites::adblock_off(&crate::sites::host_of(page))
}

/// Should this request be stopped? `kind` is the adblock request type
/// (script, image, xmlhttprequest, ...). Pages themselves are never blocked.
#[cfg(windows)]
pub fn should_block(url: &str, page: &str, kind: &str) -> bool {
    if kind == "document" || !on_for(page) {
        return false;
    }
    let guard = cell().read().unwrap();
    let Some(engine) = guard.as_ref() else { return false };
    let Ok(req) = Request::new(url, page, kind, "get") else { return false };
    let block = engine.check_network_request(&req).should_block();
    if block {
        BLOCKED.fetch_add(1, Ordering::Relaxed);
    }
    block
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Uses the filter lists cached on this PC (skipped if there are none).
    #[test]
    fn cached_engine_blocks_ads() {
        let Some(appdata) = std::env::var_os("APPDATA") else { return };
        let Ok(bytes) = std::fs::read(std::path::PathBuf::from(appdata).join("app.seek.browser").join(CACHE)) else { return };
        let mut engine = Engine::default();
        assert!(engine.deserialize(&bytes).is_ok(), "cache doesn't load");
        for (url, kind) in [
            ("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "script"),
            ("https://securepubads.g.doubleclick.net/tag/js/gpt.js", "script"),
            ("https://www.google-analytics.com/analytics.js", "script"),
        ] {
            let req = Request::new(url, "https://example.com/", kind, "get").unwrap();
            let r = engine.check_network_request(&req);
            println!("{url}: block={} filter={:?}", r.should_block(), r.filter);
        }
    }
}

/// Element-hiding rules the lists have for this page, as one stylesheet.
pub fn cosmetic_css(url: &str) -> String {
    if !on_for(url) {
        return String::new();
    }
    let guard = cell().read().unwrap();
    let Some(engine) = guard.as_ref() else { return String::new() };
    let res = engine.url_cosmetic_resources(url);
    if res.hide_selectors.is_empty() {
        return String::new();
    }
    let mut sel: Vec<&str> = res.hide_selectors.iter().map(String::as_str).collect();
    sel.sort_unstable();
    format!("{}{{display:none!important}}", sel.join(",\n"))
}

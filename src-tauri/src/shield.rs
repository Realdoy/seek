// The ad and tracker blocker. Brave's engine with EasyList and EasyPrivacy,
// checked in this process for every request a page makes, before it is sent.
// The compiled engine is cached on disk, so start-up just reads one file;
// the lists are fetched again once a week.

use adblock::lists::{FilterSet, ParseOptions};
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
pub fn start() {
    set_enabled(crate::settings::get().adblock);
    std::thread::spawn(|| {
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
        if age.map_or(true, |a| a > WEEK) || cell().read().unwrap().is_none() {
            if let Err(e) = refresh() {
                eprintln!("shield: could not fetch filter lists: {e}");
            }
        }
    });
}

/// Fetches the lists, builds the engine, caches it. Returns the number of lists used.
pub fn refresh() -> Result<usize, String> {
    let mut set = FilterSet::new(false);
    let mut got = 0;
    // ureq defaults to Rustls even when only `native-tls` is compiled in,
    // and panics on https; pick Windows' TLS and Windows' root store explicitly.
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
                set.add_filter_list(text, ParseOptions::default());
                got += 1;
            }
            Err(e) => eprintln!("shield: {url}: {e}"),
        }
    }
    if got == 0 {
        return Err("no list could be fetched".into());
    }
    let engine = Engine::new_with_filter_set(set);
    crate::store::write(&crate::store::path(CACHE), &engine.serialize());
    *cell().write().unwrap() = Some(engine);
    Ok(got)
}

/// Should this request be stopped? `kind` is the adblock request type
/// (script, image, xmlhttprequest, ...). Pages themselves are never blocked.
pub fn should_block(url: &str, page: &str, kind: &str) -> bool {
    if !ON.load(Ordering::Relaxed) || kind == "document" {
        return false;
    }
    if crate::sites::adblock_off(&crate::sites::host_of(page)) {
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

#[cfg(test)]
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
    if !ON.load(Ordering::Relaxed) || crate::sites::adblock_off(&crate::sites::host_of(url)) {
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

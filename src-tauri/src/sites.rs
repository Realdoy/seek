// What you changed per site: elements you hid, your own CSS (like Arc's
// Boosts), and whether the ad blocker is off there. Put on every page of the
// site by a script that runs before the page draws (see webview2::doc_script).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const FILE: &str = "sites.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Site {
    pub hidden: Vec<String>,
    pub css: String,
    pub adblock_off: bool,
    /// Camera, microphone, location... : "allow" or "block". Missing = ask.
    pub permissions: HashMap<String, String>,
    /// Zoom for this site (1.0 = 100 %), remembered from Ctrl+plus/minus; 0 = Seek's default.
    pub zoom: f64,
    /// Always show this site dark (Seek darkens it if it has no dark look).
    pub dark: bool,
}

/// The zoom remembered for a site, if any.
pub fn zoom(host: &str) -> Option<f64> {
    cell().lock().unwrap().get(host).map(|s| s.zoom).filter(|z| *z > 0.0)
}

/// Sites set to "always dark".
pub fn dark_hosts() -> Vec<String> {
    cell().lock().unwrap().iter().filter(|(_, s)| s.dark).map(|(h, _)| h.clone()).collect()
}

/// What you decided for a site and a kind of permission, if anything.
pub fn permission(host: &str, kind: &str) -> Option<String> {
    cell().lock().unwrap().get(host).and_then(|s| s.permissions.get(kind).cloned())
}

static SITES: OnceLock<Mutex<HashMap<String, Site>>> = OnceLock::new();

fn cell() -> &'static Mutex<HashMap<String, Site>> {
    SITES.get_or_init(|| Mutex::new(crate::store::load(FILE)))
}

/// "www.example.com" and "example.com" are one site.
pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
    host.strip_prefix("www.").map(String::from).unwrap_or(host)
}

pub fn all() -> HashMap<String, Site> {
    cell().lock().unwrap().clone()
}

pub fn adblock_off(host: &str) -> bool {
    cell().lock().unwrap().get(host).map(|s| s.adblock_off).unwrap_or(false)
}

pub fn edit(host: &str, f: impl FnOnce(&mut Site)) {
    let mut m = cell().lock().unwrap();
    let site = m.entry(host.to_string()).or_default();
    f(site);
    if site.hidden.is_empty() && site.css.trim().is_empty() && !site.adblock_off && site.permissions.is_empty() && site.zoom <= 0.0 && !site.dark {
        m.remove(host);
    }
    crate::store::save(FILE, &*m);
}

/// The CSS each site gets: its hidden elements and its own style.
pub fn css_by_host() -> HashMap<String, String> {
    cell()
        .lock()
        .unwrap()
        .iter()
        .map(|(host, s)| {
            let mut css = String::new();
            if !s.hidden.is_empty() {
                css.push_str(&s.hidden.join(",\n"));
                css.push_str("{display:none!important}\n");
            }
            css.push_str(&s.css);
            (host.clone(), css)
        })
        .filter(|(_, css)| !css.trim().is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn hosts() {
        assert_eq!(super::host_of("https://www.Example.com:8080/a?b"), "example.com");
        assert_eq!(super::host_of("http://user@news.site/x"), "news.site");
    }
}

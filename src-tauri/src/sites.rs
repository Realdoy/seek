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
    /// Only read, to move answers from before 2.0 to permissions.rs.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub permissions: HashMap<String, String>,
    /// Zoom for this site (1.0 = 100 %), remembered from Ctrl+plus/minus; 0 = Seek's default.
    pub zoom: f64,
    /// Always show this site dark (Seek darkens it if it has no dark look).
    pub dark: bool,
}

impl Site {
    fn is_empty(&self) -> bool {
        self.hidden.is_empty() && self.css.trim().is_empty() && !self.adblock_off && self.permissions.is_empty() && self.zoom <= 0.0 && !self.dark
    }
}

/// The zoom remembered for a site, if any.
pub fn zoom(host: &str) -> Option<f64> {
    cell().lock().unwrap().get(host).map(|s| s.zoom).filter(|z| *z > 0.0)
}

/// Sites set to "always dark".
pub fn dark_hosts() -> Vec<String> {
    cell().lock().unwrap().iter().filter(|(_, s)| s.dark).map(|(h, _)| h.clone()).collect()
}

/// The camera, location... answers earlier versions kept here, taken out.
pub fn take_permissions() -> Vec<(String, HashMap<String, String>)> {
    let mut m = cell().lock().unwrap();
    let out: Vec<_> = m.iter_mut().filter(|(_, s)| !s.permissions.is_empty()).map(|(h, s)| (h.clone(), std::mem::take(&mut s.permissions))).collect();
    if !out.is_empty() {
        m.retain(|_, s| !s.is_empty());
        crate::store::save(FILE, &*m);
    }
    out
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
    // [::1]:8080 is an address with colons of its own.
    let host = match host.split_once(']') {
        Some((ip, _)) if ip.starts_with('[') => format!("{ip}]"),
        _ => host.split(':').next().unwrap_or(host).to_string(),
    }
    .to_ascii_lowercase();
    host.strip_prefix("www.").map(String::from).unwrap_or(host)
}

pub fn all() -> HashMap<String, Site> {
    cell().lock().unwrap().clone()
}

/// Sites where the ad blocker is off.
pub fn adblock_off_hosts() -> Vec<String> {
    cell().lock().unwrap().iter().filter(|(_, s)| s.adblock_off).map(|(h, _)| h.clone()).collect()
}

pub fn adblock_off(host: &str) -> bool {
    cell().lock().unwrap().get(host).map(|s| s.adblock_off).unwrap_or(false)
}

pub fn edit(host: &str, f: impl FnOnce(&mut Site)) {
    let mut m = cell().lock().unwrap();
    let site = m.entry(host.to_string()).or_default();
    f(site);
    if site.is_empty() {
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
            // One rule each: a selector the browser doesn't understand
            // only loses its own rule, not every hidden thing on the site.
            for h in &s.hidden {
                css.push_str(h);
                css.push_str("{display:none!important}\n");
            }
            css.push_str(&s.css);
            (host.clone(), css)
        })
        .filter(|(_, css)| !css.trim().is_empty())
        .collect()
}

/// A hidden element as kept in sites.json: `/* what it was */ selector`.
/// The name is a CSS comment, so the entry is still plain CSS and older
/// entries (just a selector) keep working. None if the selector could break
/// out of its rule.
pub fn hidden_entry(label: &str, selector: &str) -> Option<String> {
    let sel = selector.trim();
    if sel.is_empty() || sel.len() > 600 || sel.contains(['{', '}', ';', '\\']) || sel.contains("/*") || sel.contains("*/") {
        return None;
    }
    let name: String = label
        .replace("*/", "")
        .replace("/*", "")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '{' | '}' | '\\'))
        .take(90)
        .collect();
    let name = name.trim();
    Some(if name.is_empty() { sel.to_string() } else { format!("/* {name} */ {sel}") })
}

/// The selector part of a hidden entry (without its name).
pub fn hidden_selector(entry: &str) -> &str {
    match entry.trim_start().strip_prefix("/*").and_then(|r| r.split_once("*/")) {
        Some((_, sel)) => sel.trim(),
        None => entry.trim(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hidden_entries() {
        let e = super::hidden_entry("Box “We use */ cookies {x}”", "div.cookie > p").unwrap();
        assert_eq!(e, "/* Box “We use  cookies x” */ div.cookie > p");
        assert_eq!(super::hidden_selector(&e), "div.cookie > p");
        assert_eq!(super::hidden_selector("#ad"), "#ad");
        assert!(super::hidden_entry("x", "a{} body{display:none").is_none());
        assert!(super::hidden_entry("x", "a/**/b").is_none());
    }

    #[test]
    fn hosts() {
        assert_eq!(super::host_of("https://www.Example.com:8080/a?b"), "example.com");
        assert_eq!(super::host_of("http://user@news.site/x"), "news.site");
        assert_eq!(super::host_of("http://[::1]:8080/x"), "[::1]");
    }
}

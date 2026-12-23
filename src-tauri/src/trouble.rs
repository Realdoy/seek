// "Website broken?" in the page menu: the page again without the ad blocker
// (remembered for the site), and a short diagnosis to copy for whoever fixes it.
// It stays on this computer until you paste it somewhere, and has sites' names
// only: no whole addresses, nothing typed, no numbers or quotes out of an error.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Runtime};

type Counts = BTreeMap<String, u32>;

#[derive(Default)]
struct Trouble {
    /// The site this is about.
    host: String,
    /// What the ad blocker stopped, by site.
    blocked: Counts,
    /// Requests answered with an error, like "api.example.com 403".
    failed: Counts,
}

static TABS: Mutex<Option<HashMap<u64, Trouble>>> = Mutex::new(None);

fn note(id: u64, host: &str, f: impl FnOnce(&mut Trouble) -> (&mut Counts, String)) {
    let mut tabs = TABS.lock().unwrap();
    let t = tabs.get_or_insert_with(HashMap::new).entry(id).or_default();
    if t.host != host {
        *t = Trouble { host: host.to_string(), ..Default::default() };
    }
    let (counts, what) = f(t);
    // Enough to find the culprit, without a page growing this forever.
    if counts.len() < 40 || counts.contains_key(&what) {
        *counts.entry(what).or_default() += 1;
    }
}

/// The ad blocker stopped `url` on this tab's page.
#[cfg(windows)]
pub fn blocked(id: u64, page: &str, url: &str) {
    note(id, &crate::sites::host_of(page), |t| (&mut t.blocked, crate::sites::host_of(url)));
}

/// A request of this tab's page came back with an error.
#[cfg(windows)]
pub fn failed(id: u64, page: &str, url: &str, status: i32) {
    note(id, &crate::sites::host_of(page), |t| (&mut t.failed, format!("{} {status}", crate::sites::host_of(url))));
}

/// The tab is gone.
pub fn forget(id: u64) {
    if let Some(t) = TABS.lock().unwrap().as_mut() {
        t.remove(&id);
    }
}

/// The page again, without the ad blocker from now on. Says whether it was on.
pub fn reload_plain<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<bool, String> {
    let url = crate::browser::with(app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
    let host = crate::sites::host_of(&url);
    let wv = app.get_webview(&crate::tab::label(id)).filter(|_| !host.is_empty()).ok_or("There's no website open here.")?;
    let was_on = crate::shield::on_for(&url);
    if was_on {
        crate::sites::edit(&host, |s| s.adblock_off = true);
        crate::webview2::refresh_site_styles(app);
    }
    if let Some(t) = TABS.lock().unwrap().as_mut().and_then(|t| t.get_mut(&id)) {
        t.failed.clear();
    }
    crate::webview2::reload_watched(&wv, id);
    Ok(was_on)
}

/// The diagnosis, as text. Not on the main thread: it asks the page.
pub fn diagnosis<R: Runtime>(app: &AppHandle<R>, id: u64) -> String {
    let url = crate::browser::with(app, |b| b.get(id).map(|t| t.url.clone())).unwrap_or_default();
    let host = crate::sites::host_of(&url);
    let said = app.get_webview(&crate::tab::label(id)).and_then(|wv| {
        let ask = serde_json::json!({ "expression": "window.__seekTrouble ? __seekTrouble() : []", "returnByValue": true }).to_string();
        crate::webview2::cdp(&wv, "Runtime.evaluate", ask, std::time::Duration::from_secs(5)).ok()
    });
    let said: serde_json::Value = said.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut found: [Counts; 3] = Default::default();
    for row in said["result"]["value"].as_array().into_iter().flatten().take(60) {
        let s = |i: usize| row[i].as_str().unwrap_or("").to_string();
        let from = Some(crate::sites::host_of(&s(2))).filter(|h| h.contains('.')).unwrap_or_else(|| "this site".into());
        let (list, what) = match s(0).as_str() {
            "script" => (0, format!("{} ({from})", scrub(&s(1)))),
            "file" => (1, format!("{} from {from}", scrub(&s(1)))),
            _ => (2, format!("{} {from}", scrub(&s(1)))),
        };
        *found[list].entry(what).or_default() += row[3].as_u64().unwrap_or(1) as u32;
    }
    let tabs = TABS.lock().unwrap();
    let none = Trouble::default();
    let t = tabs.as_ref().and_then(|t| t.get(&id)).filter(|t| t.host == host).unwrap_or(&none);
    let mut out = vec![
        format!("Website broken in Seek {} ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS),
        format!("Engine: {}", tauri::webview_version().unwrap_or_else(|_| "unknown".into())),
        format!("Site: {host}"),
        format!("Ad blocker: {}", if crate::shield::on_for(&url) { "on" } else { "off here" }),
    ];
    if cfg!(not(windows)) {
        out.push("(What was stopped or didn't load is only noted on Windows.)".into());
        return out.join("\n");
    }
    for (name, counts) in [("Stopped by the ad blocker", &t.blocked), ("Answered with an error", &t.failed), ("Didn't load", &found[1]), ("Script errors", &found[0]), ("Forbidden by the site's own rules", &found[2])] {
        out.push(format!("{name}: {}", list(counts)));
    }
    out.join("\n")
}

/// "a ×3, b", the most often first.
fn list(counts: &Counts) -> String {
    let mut rows: Vec<_> = counts.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1));
    let text: Vec<String> = rows.iter().take(15).map(|(k, n)| if **n > 1 { format!("{k} ×{n}") } else { k.to_string() }).collect();
    match (text.is_empty(), rows.len() - text.len()) {
        (true, _) => "nothing".into(),
        (_, 0) => text.join(", "),
        (_, more) => format!("{}, and {more} more", text.join(", ")),
    }
}

/// An error's text without what may be yours: addresses become the site's
/// name; quoted text, e-mail addresses and anything with a number in it go.
fn scrub(text: &str) -> String {
    let mut plain = String::new();
    let mut quote = None;
    let mut before = ' ';
    for c in text.chars().take(300) {
        match quote {
            Some(q) if c == q => {
                quote = None;
                plain.push_str("…\"");
            }
            Some(_) => {}
            // Not the one in "can't".
            None if matches!(c, '"' | '`' | '“') || c == '\'' && !before.is_alphanumeric() => {
                quote = Some(if c == '“' { '”' } else { c });
                plain.push('"');
            }
            None => plain.push(c),
        }
        before = c;
    }
    let word = |w: &str| {
        if let Some(i) = w.find("://") {
            let start = w[..i].rfind(|c: char| !c.is_ascii_alphabetic()).map_or(0, |n| n + 1);
            return format!("{}{}", &w[..start], crate::sites::host_of(&w[start..]));
        }
        if w.contains('@') || w.contains('%') || w.chars().any(|c| c.is_ascii_digit()) || w.len() > 60 { "…".into() } else { w.to_string() }
    };
    plain.split_whitespace().map(word).collect::<Vec<_>>().join(" ").chars().take(140).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_private_in_a_diagnosis() {
        assert_eq!(scrub("Cannot read properties of undefined (reading 'token')"), "Cannot read properties of undefined (reading \"…\")");
        assert_eq!(scrub("can't find anna@x.lu in list"), "can't find … in list");
        assert_eq!(scrub("Failed: https://api.site.lu/user/anna?key=hunter2 (at https://a.lu/b)"), "Failed: api.site.lu (at a.lu");
        assert_eq!(scrub("bad token hunter2 \"my secret text"), "bad token … \"");
        assert_eq!(scrub("x is not a function"), "x is not a function");
    }

    #[test]
    fn counts_read_well() {
        let c: Counts = [("a.com".to_string(), 1), ("b.com".to_string(), 4)].into();
        assert_eq!(list(&c), "b.com ×4, a.com");
        assert_eq!(list(&Counts::new()), "nothing");
    }
}

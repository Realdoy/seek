// "Check with VirusTotal": for a link on a page (its right-click menu) and for
// a file in Downloads. Seek only opens VirusTotal's own page in a tab, so
// there is no key, no account and nothing running in the background.
// A link's address is sent to VirusTotal, where others can see it: one that
// looks private is shown first. Of a finished download only its fingerprint
// (SHA-256) is sent; the file itself never leaves the computer.

use crate::browser;
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use tauri::{AppHandle, Runtime, Url};

/// The entry in a page's right-click menu, on a link.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const CHECK_LINK: &str = "Check link with VirusTotal";

/// The address to check: only what is on the internet, and without the part
/// after "#", which a site doesn't get to see either.
fn address(link: &str) -> Option<Url> {
    let mut url = Url::parse(link).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let host = url.host_str()?.trim_matches(['[', ']']);
    let outside = match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified()),
        Ok(IpAddr::V6(ip)) => !(ip.is_loopback() || ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local()),
        Err(_) => host.contains('.') && ![".local", ".localhost", ".internal", ".lan", ".home.arpa"].iter().any(|end| host.ends_with(end)),
    };
    url.set_fragment(None);
    outside.then_some(url)
}

/// Can VirusTotal check this link at all?
pub fn can_check(link: &str) -> bool {
    address(link).is_some()
}

/// Links that may let whoever has them in: a login in the address, a key or
/// code in it, or a page to reset a password, join or confirm something.
fn looks_private(url: &Url) -> bool {
    const NAMES: &[&str] = &[
        "token", "key", "apikey", "sig", "signature", "auth", "code", "otp", "password", "passwd", "pwd", "pass", "secret", "session", "sessionid", "sid",
        "ticket", "jwt", "credential", "hash", "invite", "email",
    ];
    const PAGES: &[&str] = &["reset", "password", "invite", "invitation", "magic", "verify", "verification", "confirm", "activate", "login", "signin", "token", "share"];
    let has = |text: &str, list: &[&str]| text.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| list.contains(&w.to_ascii_lowercase().as_str()));
    // "accessToken" and "X-Amz-Signature" too.
    let ends = |name: &str| ["token", "signature", "password", "secret"].iter().any(|e| name.to_ascii_lowercase().ends_with(e));
    !url.username().is_empty()
        || url.password().is_some()
        || url.query_pairs().any(|(name, _)| has(&name, NAMES) || ends(&name))
        || has(url.path(), PAGES)
}

/// VirusTotal's page about an address. It starts a check by itself when it
/// doesn't know the address yet. Encoded twice: once is not enough for its
/// own page to find the address again (tried).
fn link_page(url: &Url) -> String {
    let once = crate::omnibox::encode(url.as_str());
    format!("https://www.virustotal.com/gui/search/{}", crate::omnibox::encode(&once))
}

fn file_page(file: &std::path::Path) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut std::fs::File::open(file)?, &mut hash)?;
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("https://www.virustotal.com/gui/file/{hex}"))
}

/// Opens VirusTotal's page about a link. `opener`: the tab the link is in, so
/// the new one goes beside it. `sure`: you saw the address and pressed the button.
pub fn check_link<R: Runtime>(app: &AppHandle<R>, opener: Option<u64>, link: &str, sure: bool) -> Result<(), String> {
    let url = address(link).ok_or("VirusTotal can only check links to websites.")?;
    if !sure && looks_private(&url) {
        browser::ui_open(app, "check-link", serde_json::json!(url.as_str()));
        return Ok(());
    }
    match opener {
        Some(tab) => browser::open_beside(app, tab, link_page(&url), false, true),
        None => browser::open(app, link_page(&url), false, false),
    };
    Ok(())
}

/// Picked in a page's right-click menu. Not from inside the menu's own event:
/// a new tab makes a webview, and WebView2 can't do that there.
#[cfg_attr(target_os = "macos", allow(dead_code))] // no entry in the Mac's menu yet
pub fn picked<R: Runtime>(app: &AppHandle<R>, tab: u64, link: &str) {
    let (app, link) = (app.clone(), link.to_string());
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = check_link(&app, Some(tab), &link, false) {
            eprintln!("virustotal: {e}");
        }
    });
}

/// A download: a finished file by its fingerprint. One that isn't there yet
/// (or waits for "Keep this file?") by the address it comes from.
pub fn check_download<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<(), String> {
    let d = crate::downloads::get(id).ok_or("It's gone from the list.")?;
    if d.state != "done" {
        if !can_check(&d.url) {
            return Err("This file has no web address to check.".into());
        }
        return check_link(app, None, &d.url, false);
    }
    let page = file_page(std::path::Path::new(&d.file)).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "The file isn't there any more.".to_string(),
        _ => format!("Couldn't read the file: {e}"),
    })?;
    browser::open(app, page, false, false);
    browser::emit_here(app, "virustotal", serde_json::json!({ "name": d.name }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_checked() {
        for ok in ["https://example.com/a?b=c", "http://93.184.216.34/x.exe", "https://[2606:4700::1111]/"] {
            assert!(can_check(ok), "{ok}");
        }
        for no in ["mailto:a@b.lu", "javascript:alert(1)", "blob:https://a.lu/1", "file:///c:/x", "http://localhost:3000", "http://192.168.1.1/", "http://127.0.0.1/", "http://[::1]/", "http://nas/", "http://nas.local/", ""] {
            assert!(!can_check(no), "{no}");
        }
    }

    #[test]
    fn private_links_are_shown_first() {
        let private = |s: &str| looks_private(&address(s).unwrap());
        for yes in [
            "https://me:pw@example.com/",
            "https://example.com/?token=abc",
            "https://example.com/?accessToken=abc",
            "https://bucket.example.com/f.zip?X-Amz-Signature=1",
            "https://example.com/reset-password/abc",
            "https://example.com/invite/abc",
        ] {
            assert!(private(yes), "{yes}");
        }
        for no in ["https://example.com/", "https://www.google.com/search?q=token&hl=en", "https://example.com/keyboards?keyword=a", "https://youtube.com/watch?v=abc"] {
            assert!(!private(no), "{no}");
        }
    }

    #[test]
    fn pages() {
        let url = address("https://example.com/a?b=c%20d#part").unwrap();
        assert_eq!(link_page(&url), "https://www.virustotal.com/gui/search/https%253A%252F%252Fexample.com%252Fa%253Fb%253Dc%252520d");
        let f = std::env::temp_dir().join(format!("seek-vt-{}", std::process::id()));
        std::fs::write(&f, "abc").unwrap();
        assert_eq!(file_page(&f).unwrap(), "https://www.virustotal.com/gui/file/ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        std::fs::remove_file(f).unwrap();
    }
}

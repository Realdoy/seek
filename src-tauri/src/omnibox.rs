// The one field: an address goes there, anything else is searched.
// Nothing typed leaves the PC until Enter is pressed.

/// Is this one of Seek's own addresses (its interface, or the channel the
/// interface talks to Rust through)? Those only belong in Seek's own webviews:
/// in a tab, the real interface would work there, saved passwords and all.
pub fn is_internal(url: &tauri::Url) -> bool {
    let host = url.host_str().unwrap_or("").trim_end_matches('.').to_ascii_lowercase();
    let name = |n: &str| matches!(n, "tauri" | "ipc" | "asset");
    match url.scheme() {
        s if name(s) => true,
        // WebView2 answers http://tauri.<anything> from Seek's own files.
        "http" => host.split('.').next().is_some_and(name),
        "https" => host.strip_suffix(".localhost").is_some_and(name),
        _ => false,
    }
}

/// The same for text; view-source: and blob: in front don't hide it.
pub fn is_internal_str(url: &str) -> bool {
    let mut u = url.trim();
    while let Some(rest) = ["view-source:", "blob:"].iter().find_map(|p| u.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &u[p.len()..])) {
        u = rest.trim_start();
    }
    u.parse::<tauri::Url>().is_ok_and(|u| is_internal(&u))
}

/// May a webview with Seek's own interface go there? Only to the interface.
/// (Something dropped on it must not take its place.)
pub fn is_interface(url: &tauri::Url) -> bool {
    url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
}

/// "chrome://extensions/?id=..." and the like: another browser's address for
/// something Seek has itself. Its name, and the extension it is about ("" for
/// none). WebView2 has no such pages: they'd only say "can't be reached".
pub fn own_page(url: &str) -> Option<(&'static str, String)> {
    let lower = url.trim().to_ascii_lowercase();
    let (scheme, rest) = lower.split_once(':')?;
    if !["chrome", "edge", "about", "seek"].contains(&scheme) {
        return None;
    }
    let rest = rest.trim_start_matches('/');
    let name = rest.split(['/', '?', '#']).next()?;
    let name = ["settings", "preferences", "history", "downloads", "extensions", "password-manager", "bookmarks"].into_iter().find(|n| *n == name)?;
    let id = rest.split_once('?').map_or("", |q| q.1).split(['&', '#']).find_map(|p| p.strip_prefix("id=")).unwrap_or("");
    let id = if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) { id } else { "" };
    Some((name, id.to_string()))
}

/// Turns what was typed into an address. `search` has %s where the words go.
pub fn resolve(input: &str, search: &str, https_first: bool) -> String {
    let text = input.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    if ["https://", "http://", "file://", "about:", "view-source:"].iter().any(|s| lower.starts_with(s)) {
        if is_internal_str(text) {
            return search.replace("%s", &encode(text));
        }
        return text.to_string();
    }
    if MAIL_OR_PHONE.iter().any(|m| lower.strip_prefix(m).is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))) {
        return text.to_string();
    }
    if let Some(way) = address(text) {
        let scheme = if way == Way::Web && https_first { "https" } else { "http" };
        let url = format!("{scheme}://{text}");
        if !is_internal_str(&url) {
            return url;
        }
    }
    search.replace("%s", &encode(text))
}

/// Addresses that belong to another program (browser::open hands them on).
pub const MAIL_OR_PHONE: [&str; 2] = ["mailto:", "tel:"];

/// Resolves with the current settings.
pub fn resolve_now(input: &str) -> String {
    let s = crate::settings::get();
    let url = resolve(input, &s.search_url(), s.https_first);
    if url.starts_with("https://") && s.https_first && address(input.trim()).is_some() {
        note_guess(&url);
    }
    url
}

/// Whether Seek goes there (true) or searches for it: for the field's own list.
pub fn is_address(text: &str) -> bool {
    !resolve(text, "", true).is_empty()
}

// ---- https that Seek added by itself

/// Addresses typed without https://, to which Seek added it.
static GUESSED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn note_guess(url: &str) {
    // As the engine will write it: "https://example.com/".
    let Ok(url) = url.parse::<tauri::Url>() else { return };
    let mut g = GUESSED.lock().unwrap();
    g.retain(|u| u != url.as_str());
    if g.len() >= 30 {
        g.remove(0);
    }
    g.push(url.into());
}

/// A page couldn't be connected to: the same with http, if the https was only
/// Seek's guess. Once per time you typed it. (Never for a bad certificate:
/// the site has https then, and the warning must stay.)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn plain_http(url: &str) -> Option<String> {
    let mut g = GUESSED.lock().unwrap();
    let i = g.iter().position(|u| u == url)?;
    g.remove(i);
    Some(url.replacen("https://", "http://", 1))
}

/// A page on your own network: a router, a printer, a computer at home.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn is_near(url: &str) -> bool {
    let host = crate::sites::host_of(url);
    !host.is_empty() && (!host.contains('.') && !host.starts_with('[') || address(&host) == Some(Way::Near))
}

// ---- is it an address?

#[derive(Debug, PartialEq)]
enum Way {
    /// A website: https, if that is on.
    Web,
    /// A router, a computer at home, a test server: most of them only know http.
    Near,
}

/// Endings used at home and in offices that aren't on the internet.
const NEAR_ENDINGS: &[&str] = &["local", "lan", "home", "internal", "intranet", "corp", "localdomain", "localhost", "test", "home.arpa"];
/// Routers whose names look like websites.
const ROUTERS: &[&str] = &["fritz.box", "easy.box", "speedport.ip"];

fn address(text: &str) -> Option<Way> {
    if text.contains(char::is_whitespace) {
        return None;
    }
    let end = text.find(['/', '?', '#']).unwrap_or(text.len());
    let (host, rest) = text.split_at(end);
    let host = host.rsplit('@').next().unwrap_or(host);
    // [::1]:3000
    if let Some(v6) = host.strip_prefix('[') {
        let (ip, port) = v6.split_once(']')?;
        let ip: std::net::Ipv6Addr = ip.parse().ok()?;
        if !(port.is_empty() || port.strip_prefix(':').is_some_and(is_port)) {
            return None;
        }
        let near = ip.is_loopback() || matches!(ip.segments()[0], 0xfc00..=0xfdff | 0xfe80..=0xfebf);
        return Some(if near || !port.is_empty() { Way::Near } else { Way::Web });
    }
    let (name, port) = match host.split_once(':') {
        Some((n, p)) if is_port(p) => (n, Some(p)),
        Some(_) => return None,
        None => (host, None),
    };
    let name = name.strip_suffix('.').unwrap_or(name).to_lowercase();
    // A port of its own is a server of its own kind: https is only certain on 443.
    let web = if port.is_some_and(|p| p != "443") { Way::Near } else { Way::Web };
    if let Ok(ip) = name.parse::<std::net::Ipv4Addr>() {
        let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
        return Some(if ip.is_private() || ip.is_loopback() || ip.is_link_local() || shared { Way::Near } else { web });
    }
    let good = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || (!c.is_ascii() && !c.is_control()));
    if !name.split('.').all(good) {
        return None;
    }
    let ends = |e: &str| name == e || name.strip_suffix(e).is_some_and(|n| n.ends_with('.'));
    if name == "localhost" || ROUTERS.iter().any(|e| ends(e)) || (name.contains('.') && NEAR_ENDINGS.iter().any(|e| ends(e))) {
        return Some(Way::Near);
    }
    // "nas:5000" and "router/": a name of your own network, said so by the port or the slash.
    let said = (port.is_some() || rest == "/") && name.starts_with(char::is_alphabetic);
    if !name.contains('.') {
        return said.then_some(Way::Near);
    }
    // A real ending (.lu, .co.uk), or it's a file name or a word: node.js, notes.txt.
    if psl::suffix(name.as_bytes()).is_some_and(|s| s.is_known()) {
        return Some(web);
    }
    said.then_some(Way::Near)
}

fn is_port(p: &str) -> bool {
    p.len() >= 2 && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok()
}

pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{is_internal_str, resolve};

    #[test]
    fn seeks_own_pages_stay_out_of_tabs() {
        for u in ["http://tauri.localhost/index.html", "HTTP://TAURI.LOCALHOST:1234/", "http://a@tauri.localhost/", "http://tauri.localhost./", "https://tauri.localhost/", "http://ipc.localhost/x", "tauri://localhost/", "view-source:http://tauri.localhost/", "View-Source:view-source:http://tauri.localhost/"] {
            assert!(is_internal_str(u), "{u}");
            assert!(resolve(u, DDG, true).starts_with("https://duckduckgo.com/"), "{u}");
        }
        assert!(resolve("tauri.localhost", DDG, false).starts_with("https://duckduckgo.com/"));
        for u in ["https://tauri.app/", "http://localhost:3000/", "https://example.com/?u=http://tauri.localhost/", "about:blank", "é"] {
            assert!(!is_internal_str(u), "{u}");
        }
    }

    #[test]
    fn other_browsers_pages_are_seeks_own() {
        use super::own_page;
        let id = "alcpghflcepghodbeepbignfpokjleab";
        for u in [format!("edge://extensions/?id={id}"), format!("chrome://extensions?id={id}"), format!(" Chrome://Extensions/?x=1&id={id}#top")] {
            assert_eq!(own_page(&u), Some(("extensions", id.to_string())), "{u}");
        }
        for (u, name) in [("chrome://extensions", "extensions"), ("chrome://extensions/shortcuts", "extensions"), ("edge://extensions/?id=<b>", "extensions"), ("chrome://settings/privacy", "settings"), ("about:downloads", "downloads")] {
            assert_eq!(own_page(u), Some((name, String::new())), "{u}");
        }
        for u in ["about:blank", "https://extensions/", "chrome://gpu", "chrome-extension://extensions/", "extensions", "chrome://extensionsx", ""] {
            assert_eq!(own_page(u), None, "{u}");
        }
    }

    const DDG: &str = "https://duckduckgo.com/?q=%s";

    #[test]
    fn addresses_and_words() {
        assert_eq!(resolve("example.com", DDG, true), "https://example.com");
        assert_eq!(resolve("example.com", DDG, false), "http://example.com");
        assert_eq!(resolve("  github.com/tauri-apps ", DDG, true), "https://github.com/tauri-apps");
        assert_eq!(resolve("http://old.site", DDG, true), "http://old.site");
        assert_eq!(resolve("localhost:3000", DDG, true), "http://localhost:3000");
        assert_eq!(resolve("rust borrow checker", DDG, true), "https://duckduckgo.com/?q=rust+borrow+checker");
        assert_eq!(resolve("c++", DDG, true), "https://duckduckgo.com/?q=c%2B%2B");
        assert_eq!(resolve("v1.2", DDG, true), "https://duckduckgo.com/?q=v1.2");
        assert_eq!(resolve("", DDG, true), "");
    }

    #[test]
    fn home_and_test_servers_get_http() {
        for a in ["192.168.1.1", "10.0.0.5/admin", "172.20.1.1", "127.0.0.1:3000", "100.101.1.2", "nas:5000", "nas:5000/photo?x=1", "router/", "[::1]:3000", "[fe80::1]", "nas.local", "server.home.arpa", "fritz.box", "app.localhost:8080", "example.com:8080", "node.js:3000", "LOCALHOST"] {
            assert_eq!(resolve(a, DDG, true), format!("http://{a}"));
        }
    }

    #[test]
    fn websites_get_https() {
        for a in ["orf.at", "bbc.co.uk/news", "пример.рф", "xn--e1afmkfd.xn--p1ai", "müller.de", "8.8.8.8", "user@example.com/x", "example.com:443", "example.com.", "a_b.github.io", "[2001:4860:4860::8888]", "例え.jp?q=1"] {
            assert_eq!(resolve(a, DDG, true), format!("https://{a}"));
        }
    }

    #[test]
    fn words_and_files_are_searched() {
        for a in ["node.js", "notes.txt", "index.html", "and/or", "24/7", "3:30", "c:/users", "std::vec", "v1.2", "1.2.3", "10.5", "e.g.", "...", "a..com", "foo:bar", "router", "[hello]", "[::1", "what?", "note:5", "http:", ".com", "mailto:", "mailto:a b"] {
            assert!(resolve(a, DDG, true).starts_with("https://duckduckgo.com/"), "{a}: {}", resolve(a, DDG, true));
        }
    }

    #[test]
    fn pages_of_your_own_network() {
        for u in ["http://192.168.1.1/", "http://nas:5000/x", "http://fritz.box/", "http://printer.local/"] {
            assert!(super::is_near(u), "{u}");
        }
        assert!(!super::is_near("https://orf.at/") && !super::is_near("https://8.8.8.8/"));
    }

    #[test]
    fn mail_and_phone_stay_themselves() {
        assert_eq!(resolve("mailto:a@b.lu", DDG, true), "mailto:a@b.lu");
        assert_eq!(resolve(" tel:+352123 ", DDG, true), "tel:+352123");
        assert!(super::is_address("orf.at") && !super::is_address("node.js"));
    }

    #[test]
    fn http_is_tried_once_and_only_after_a_guess() {
        use super::{note_guess, plain_http};
        note_guess("https://Old-Site.example");
        assert_eq!(plain_http("https://old-site.example/").as_deref(), Some("http://old-site.example/"));
        assert_eq!(plain_http("https://old-site.example/"), None);
        assert_eq!(plain_http("https://other.example/"), None);
    }
}

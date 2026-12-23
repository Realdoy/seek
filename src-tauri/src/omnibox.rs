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

/// Turns what was typed into an address. `search` has %s where the words go.
pub fn resolve(input: &str, search: &str, https_first: bool) -> String {
    let text = input.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    if ["https://", "http://", "file://", "about:", "edge://", "view-source:"].iter().any(|s| lower.starts_with(s)) {
        if is_internal_str(text) {
            return search.replace("%s", &encode(text));
        }
        return text.to_string();
    }
    if looks_like_address(text) {
        let scheme = if https_first && !lower.starts_with("localhost") { "https" } else { "http" };
        let url = format!("{scheme}://{text}");
        if !is_internal_str(&url) {
            return url;
        }
    }
    search.replace("%s", &encode(text))
}

/// Resolves with the current settings.
pub fn resolve_now(input: &str) -> String {
    let s = crate::settings::get();
    resolve(input, &s.search_url(), s.https_first)
}

fn looks_like_address(text: &str) -> bool {
    if text.contains(char::is_whitespace) {
        return false;
    }
    let host = text.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let name = host.split(':').next().unwrap_or(host);
    if name.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match name.rsplit_once('.') {
        Some((left, tld)) => {
            !left.is_empty()
                && !tld.is_empty()
                && (tld.chars().all(|c| c.is_ascii_alphabetic()) && tld.len() >= 2
                    || name.split('.').all(|p| p.parse::<u8>().is_ok()))
        }
        None => false,
    }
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

    const DDG: &str = "https://duckduckgo.com/?q=%s";

    #[test]
    fn addresses_and_words() {
        assert_eq!(resolve("example.com", DDG, true), "https://example.com");
        assert_eq!(resolve("example.com", DDG, false), "http://example.com");
        assert_eq!(resolve("  github.com/tauri-apps ", DDG, true), "https://github.com/tauri-apps");
        assert_eq!(resolve("http://old.site", DDG, true), "http://old.site");
        assert_eq!(resolve("localhost:3000", DDG, true), "http://localhost:3000");
        assert_eq!(resolve("192.168.1.1", DDG, true), "https://192.168.1.1");
        assert_eq!(resolve("rust borrow checker", DDG, true), "https://duckduckgo.com/?q=rust+borrow+checker");
        assert_eq!(resolve("c++", DDG, true), "https://duckduckgo.com/?q=c%2B%2B");
        assert_eq!(resolve("v1.2", DDG, true), "https://duckduckgo.com/?q=v1.2");
        assert_eq!(resolve("", DDG, true), "");
    }
}

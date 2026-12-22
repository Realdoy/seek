// The one field: an address goes there, anything else is searched.
// Nothing typed leaves the PC until Enter is pressed.

/// Turns what was typed into an address. `search` has %s where the words go.
pub fn resolve(input: &str, search: &str, https_first: bool) -> String {
    let text = input.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    if ["https://", "http://", "file://", "about:", "edge://", "view-source:"].iter().any(|s| lower.starts_with(s)) {
        return text.to_string();
    }
    if looks_like_address(text) {
        let scheme = if https_first && !lower.starts_with("localhost") { "https" } else { "http" };
        return format!("{scheme}://{text}");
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
    use super::resolve;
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

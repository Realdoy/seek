// The one field: an address goes there, anything else is searched.
// Nothing typed leaves the PC until Enter is pressed.

/// Where words are searched. One line to change.
pub const SEARCH: &str = "https://duckduckgo.com/?q=";

/// Turns what was typed into an address. Addresses typed without a scheme
/// are tried over HTTPS first.
pub fn resolve(input: &str) -> String {
    let text = input.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_ascii_lowercase();
    if ["https://", "http://", "file://", "about:", "edge://"].iter().any(|s| lower.starts_with(s)) {
        return text.to_string();
    }
    if looks_like_address(text) {
        return format!("https://{text}");
    }
    format!("{SEARCH}{}", encode(text))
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

fn encode(text: &str) -> String {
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

    #[test]
    fn addresses_and_words() {
        assert_eq!(resolve("example.com"), "https://example.com");
        assert_eq!(resolve("  github.com/tauri-apps "), "https://github.com/tauri-apps");
        assert_eq!(resolve("http://old.site"), "http://old.site");
        assert_eq!(resolve("localhost:3000"), "https://localhost:3000");
        assert_eq!(resolve("192.168.1.1"), "https://192.168.1.1");
        assert_eq!(resolve("rust borrow checker"), "https://duckduckgo.com/?q=rust+borrow+checker");
        assert_eq!(resolve("c++"), "https://duckduckgo.com/?q=c%2B%2B");
        assert_eq!(resolve("v1.2"), "https://duckduckgo.com/?q=v1.2");
        assert_eq!(resolve(""), "");
    }
}

// Where you are and which language you read, so searches and sites answer
// for your country (apple.com/lu, not the US or some other region).
// "auto" asks Windows; Settings can pick one by hand.

use std::sync::OnceLock;

/// Language and country, like ("de", "LU").
pub fn current() -> (String, String) {
    of(&crate::settings::get().region)
}

/// The same for a setting's value ("auto" or "de-LU").
pub fn of(pick: &str) -> (String, String) {
    parse(pick).unwrap_or_else(from_windows)
}

/// "de-LU" -> ("de", "LU"). Anything else (like "auto") -> None.
fn parse(tag: &str) -> Option<(String, String)> {
    let (lang, country) = tag.split_once(['-', '_'])?;
    let ok = |s: &str, n: std::ops::RangeInclusive<usize>| n.contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphabetic());
    (ok(lang, 2..=3) && ok(country, 2..=2)).then(|| (lang.to_ascii_lowercase(), country.to_ascii_uppercase()))
}

/// The Windows language (user locale) and home country (Settings > Time &
/// language > Region). The country wins over the locale's own one: an
/// English Windows bought abroad still says "Luxembourg" there.
#[cfg(windows)]
fn from_windows() -> (String, String) {
    use windows::Win32::Globalization::{GetUserDefaultGeoName, GetUserDefaultLocaleName};
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    let locale = if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { String::new() };
    let mut geo = [0u16; 16];
    let g = unsafe { GetUserDefaultGeoName(&mut geo) };
    let country = if g > 1 { String::from_utf16_lossy(&geo[..g as usize - 1]) } else { String::new() };
    combine(&locale, &country)
}

/// "de_LU.UTF-8" from the environment; the Mac keeps it in its settings
/// (apps opened from the Dock get no LANG).
#[cfg(not(windows))]
fn from_windows() -> (String, String) {
    static ONCE: OnceLock<(String, String)> = OnceLock::new();
    ONCE.get_or_init(|| {
        let set = |v: &str| std::env::var(v).ok().filter(|s| !s.is_empty());
        let locale = if cfg!(target_os = "macos") {
            std::process::Command::new("defaults")
                .args(["read", "-g", "AppleLocale"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        } else {
            set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG")).unwrap_or_default()
        };
        // Only "de_LU": what comes after (.UTF-8, @euro) isn't about the place.
        let locale = locale.split(['.', '@']).next().unwrap_or("");
        combine(if matches!(locale, "C" | "POSIX") { "" } else { locale }, "")
    })
    .clone()
}

fn combine(locale: &str, country: &str) -> (String, String) {
    let (mut lang, mut cc) = parse(locale).unwrap_or(("en".into(), "US".into()));
    if locale.len() >= 2 && parse(locale).is_none() && locale.chars().take(2).all(|c| c.is_ascii_alphabetic()) {
        lang = locale[..2].to_ascii_lowercase();
    }
    // A real two-letter country ("001" is "the world").
    if country.len() == 2 && country.chars().all(|c| c.is_ascii_alphabetic()) {
        cc = country.to_ascii_uppercase();
    }
    (lang, cc)
}

/// Adds the region to a search address, for the engines that take one.
pub fn localize_search(engine: &str, url: String, pick: &str) -> String {
    let (lang, cc) = of(pick);
    let (l, c) = (lang.as_str(), cc.to_ascii_lowercase());
    match engine {
        "google" => format!("{url}&hl={l}&gl={c}"),
        "bing" => format!("{url}&setlang={l}-{cc}&cc={c}"),
        "brave" => format!("{url}&country={c}"),
        "startpage" => format!("{url}&lui={}", startpage_lang(l)),
        _ => url,
    }
}

fn startpage_lang(l: &str) -> &'static str {
    match l {
        "de" => "deutsch",
        "fr" => "francais",
        "nl" => "nederlands",
        "it" => "italiano",
        "es" => "espanol",
        "pt" => "portugues",
        _ => "english",
    }
}

/// The Accept-Language list sites read to pick their country page, like
/// "de-LU,de,en". English comes last: without it, a site that has no German
/// guesses (often by where you are, so French). Read once at start: every webview shares one browser
/// process, so it can't change while Seek runs.
pub fn accept_lang() -> &'static str {
    static LANG: OnceLock<String> = OnceLock::new();
    LANG.get_or_init(|| {
        let (lang, cc) = current();
        lang_list(&lang, &cc)
    })
}

fn lang_list(lang: &str, cc: &str) -> String {
    format!("{lang}-{cc},{lang}{}", if lang == "en" { "" } else { ",en" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_last_resort() {
        assert_eq!(lang_list("de", "LU"), "de-LU,de,en");
        assert_eq!(lang_list("en", "LU"), "en-LU,en");
    }

    #[test]
    fn reads_tags() {
        assert_eq!(parse("de-LU"), Some(("de".into(), "LU".into())));
        assert_eq!(parse("fr_lu"), Some(("fr".into(), "LU".into())));
        assert_eq!(parse("auto"), None);
        assert_eq!(combine("en-US", "LU"), ("en".into(), "LU".into()));
        assert_eq!(combine("de-DE", "001"), ("de".into(), "DE".into()));
        assert_eq!(combine("", ""), ("en".into(), "US".into()));
    }
}

#[cfg(test)]
mod search_tests {
    #[test]
    fn google_gets_the_country() {
        let u = super::localize_search("google", "https://www.google.com/search?q=%s".into(), "de-LU");
        assert_eq!(u, "https://www.google.com/search?q=%s&hl=de&gl=lu");
        let u = super::localize_search("duckduckgo", "https://duckduckgo.com/?q=%s".into(), "de-LU");
        assert_eq!(u, "https://duckduckgo.com/?q=%s");
    }
}

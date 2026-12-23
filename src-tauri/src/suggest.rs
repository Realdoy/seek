// What the field offers as you type: open tabs first, then bookmarks and
// places you've been, ranked by how well they match and how often and how
// recently you went there. All local; nothing typed is sent anywhere.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub kind: &'static str, // tab | bookmark | history | go | search
    pub title: String,
    pub url: String,
    pub tab_id: Option<u64>,
}

/// Lower-cases `s` into `buf`, reusing its memory (no new string per entry).
fn lower_into(buf: &mut String, s: &str) {
    buf.clear();
    if s.is_ascii() {
        buf.extend(s.bytes().map(|b| b.to_ascii_lowercase() as char));
    } else {
        buf.extend(s.chars().flat_map(char::to_lowercase));
    }
}

/// The host part of an already lower-cased address, without "www.".
fn host_part(u: &str) -> &str {
    let rest = u.split("://").nth(1).unwrap_or(u);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    // As sites::host_of: [::1]:8080 has colons of its own.
    let end = if host.starts_with('[') { host.find(']').map(|i| i + 1) } else { host.find(':') };
    let host = &host[..end.unwrap_or(host.len())];
    host.strip_prefix("www.").unwrap_or(host)
}

/// Whether `hay` contains `needle` (already lower-case), ignoring case.
pub fn contains_lower(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.is_ascii() && needle.is_ascii() {
        let n = needle.as_bytes();
        return hay.len() >= n.len() && hay.as_bytes().windows(n.len()).any(|w| w.eq_ignore_ascii_case(n));
    }
    hay.to_lowercase().contains(needle)
}

/// How well `query` matches: every word must appear in the title or address.
/// Matches at the start of the host or of a word count more.
fn score(query: &[String], title: &str, url: &str) -> Option<f64> {
    thread_local! {
        static BUF: std::cell::RefCell<(String, String)> = const { std::cell::RefCell::new((String::new(), String::new())) };
    }
    BUF.with(|b| {
        let (t, u) = &mut *b.borrow_mut();
        lower_into(t, title);
        lower_into(u, url);
        score_lower(query, t, u)
    })
}

fn score_lower(query: &[String], t: &str, u: &str) -> Option<f64> {
    let host = host_part(u);
    let mut s = 0.0;
    for w in query {
        let in_host = host.find(w.as_str());
        let in_title = t.find(w.as_str());
        let in_url = if in_host.is_some() { in_host } else { u.find(w.as_str()) };
        if in_host.is_none() && in_title.is_none() && in_url.is_none() {
            return None;
        }
        s += match in_host {
            Some(0) => 6.0,
            Some(_) => 3.0,
            None => 0.0,
        };
        s += match in_title {
            Some(0) => 3.0,
            Some(i) if t[..i].ends_with(' ') => 2.0,
            Some(_) => 1.0,
            None => 0.0,
        };
        if in_url.is_some() {
            s += 0.5;
        }
    }
    Some(s)
}

pub fn suggest(input: &str, tabs: &[(u64, String, String)]) -> Vec<Suggestion> {
    let query: Vec<String> = input.to_lowercase().split_whitespace().map(String::from).collect();
    let mut out = Vec::new();
    if query.is_empty() {
        return out;
    }

    let mut tab_hits: Vec<(f64, Suggestion)> = tabs
        .iter()
        .filter_map(|(id, title, url)| {
            score(&query, title, url).map(|s| {
                (s, Suggestion { kind: "tab", title: title.clone(), url: url.clone(), tab_id: Some(*id) })
            })
        })
        .collect();
    tab_hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.extend(tab_hits.into_iter().take(3).map(|(_, s)| s));

    let now = crate::history::now() as f64;
    let mut hits: Vec<(f64, Suggestion)> = Vec::new();
    for b in crate::bookmarks::all() {
        if let Some(s) = score(&query, &b.title, &b.url) {
            hits.push((s + 4.0, Suggestion { kind: "bookmark", title: b.title, url: b.url, tab_id: None }));
        }
    }
    // In place: only matches are copied out of the history.
    crate::history::for_each(|v| {
        if let Some(s) = score(&query, &v.title, &v.url) {
            let days = ((now - v.last as f64) / 86_400.0).max(0.0);
            let frecency = (v.count as f64).ln_1p() * 2.0 + 4.0 / (1.0 + days / 3.0);
            hits.push((s + frecency, Suggestion { kind: "history", title: v.title.clone(), url: v.url.clone(), tab_id: None }));
        }
    });
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, s) in hits {
        if out.len() >= 8 {
            break;
        }
        if !out.iter().any(|o: &Suggestion| o.url == s.url) {
            out.push(s);
        }
    }
    out
}

/// Loose matching, as you type in "find a tab": every typed letter appears in
/// order. Higher is better: whole-word and early matches win; -1 when it
/// doesn't match at all. `q` is lower-case with no spaces at the ends.
fn fuzzy(q: &[char], text: &str) -> i64 {
    if q.is_empty() {
        return 0;
    }
    let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    if let Some(at) = (0..=text.len().saturating_sub(q.len())).find(|&i| text.len() >= q.len() && text[i..i + q.len()] == *q) {
        let word_start = at == 0 || !(text[at - 1].is_ascii_alphanumeric() || text[at - 1] == '_');
        return 1000 - at as i64 + if word_start { 200 } else { 0 };
    }
    let (mut score, mut last, mut run) = (0i64, -1i64, 0i64);
    for &ch in q.iter().filter(|c| !c.is_whitespace()) {
        let from = (last + 1) as usize;
        let Some(i) = text.get(from..).and_then(|rest| rest.iter().position(|&c| c == ch)).map(|p| (p + from) as i64) else { return -1 };
        run = if i == last + 1 { run + 1 } else { 0 };
        score += 10 + run * 8 - (i - last - 1).min(9);
        last = i;
    }
    score
}

pub struct OpenTab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub favicon: String,
    pub space: u64,
    pub window: usize,
}

/// Open tabs, then bookmarks (6) and recent history (8) not already open,
/// each best match first. Nothing typed: every open tab.
pub fn find_tabs(query: &str, tabs: Vec<OpenTab>) -> serde_json::Value {
    let q: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    let min = (q.iter().filter(|c| !c.is_whitespace()).count() as i64 * 11).min(500);
    fn rank<T>(q: &[char], min: i64, list: Vec<T>, text: impl Fn(&T) -> String) -> Vec<T> {
        let mut scored: Vec<(i64, T)> = list.into_iter().map(|x| (fuzzy(q, &text(&x)), x)).filter(|(s, _)| *s >= min).collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0)); // stable, like the interface's sort
        scored.into_iter().map(|(_, x)| x).collect()
    }
    let open: std::collections::HashSet<String> = tabs.iter().map(|t| t.url.clone()).collect();
    let tabs = rank(&q, min, tabs, |t| format!("{} {}", t.title, t.url));
    let (marks, hist) = if q.is_empty() {
        (vec![], vec![])
    } else {
        let marks: Vec<_> = crate::bookmarks::all().into_iter().filter(|m| !open.contains(&m.url)).collect();
        let hist = crate::history::recent(400, |_| true).into_iter().filter(|h| !open.contains(&h.url)).collect();
        (rank(&q, min, marks, |m| format!("{} {}", m.title, m.url)), rank(&q, min, hist, |h| format!("{} {}", h.title, h.url)))
    };
    serde_json::json!({
        "tabs": tabs.iter().map(|t| serde_json::json!({ "id": t.id, "title": t.title, "url": t.url, "favicon": t.favicon, "space": t.space, "window": t.window })).collect::<Vec<_>>(),
        "bookmarks": marks.iter().take(6).map(|m| serde_json::json!({ "title": m.title, "url": m.url })).collect::<Vec<_>>(),
        "history": hist.iter().take(8).map(|h| serde_json::json!({ "title": h.title, "url": h.url })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod fuzzy_tests {
    use super::*;
    fn f(q: &str, t: &str) -> i64 {
        fuzzy(&q.chars().collect::<Vec<_>>(), t)
    }
    #[test]
    fn matches_like_the_interface() {
        assert_eq!(f("git", "GitHub"), 1200);
        assert_eq!(f("hub", "GitHub"), 1000 - 3);
        assert_eq!(f("hub", "my hub"), 1000 - 3 + 200);
        // "gthb" in "github": g starts it (18), t after a gap (9), h right behind (18), b after a gap (9)
        assert_eq!(f("gthb", "github"), 18 + 9 + 18 + 9);
        assert_eq!(f("zz", "github"), -1);
        assert_eq!(f("", "x"), 0);
        assert!(contains_lower("Hello World", "lo wo"));
        assert!(!contains_lower("Hello", "hellos"));
        assert!(contains_lower("Ärger", "ärg"));
        for u in ["https://www.github.com:443/x", "http://[::1]:8080/x", "http://a@b.c/?d", "about:blank", "", "file:///c:/x"] {
            assert_eq!(host_part(u), crate::sites::host_of(u), "{u}");
        }
    }
}

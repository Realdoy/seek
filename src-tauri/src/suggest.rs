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

/// How well `query` matches: every word must appear in the title or address.
/// Matches at the start of the host or of a word count more.
fn score(query: &[String], title: &str, url: &str) -> Option<f64> {
    let t = title.to_lowercase();
    let u = url.to_lowercase();
    let host = crate::sites::host_of(&u);
    let mut s = 0.0;
    for w in query {
        let in_host = host.find(w.as_str());
        let in_title = t.find(w.as_str());
        let in_url = u.find(w.as_str());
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
    let found = crate::history::matching(|v| {
        score(&query, &v.title, &v.url).map(|s| {
            let days = ((now - v.last as f64) / 86_400.0).max(0.0);
            s + (v.count as f64).ln_1p() * 2.0 + 4.0 / (1.0 + days / 3.0)
        })
    });
    for (s, v) in found.into_iter().take(40) {
        hits.push((s, Suggestion { kind: "history", title: v.title, url: v.url, tab_id: None }));
    }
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

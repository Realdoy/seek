// Saved passwords: imported from another browser's export file (CSV), kept in
// passwords.bin, encrypted with Windows' own per-user protection (DPAPI) so
// only you, signed in to this PC, can read it. Pages get a site's passwords
// only for the site actually showing in the tab, never for one they name.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

const FILE: &str = "passwords.bin";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Login {
    pub host: String,
    pub user: String,
    pub pass: String,
}

static VAULT: OnceLock<Mutex<Vec<Login>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Login>> {
    VAULT.get_or_init(|| Mutex::new(load()))
}

fn load() -> Vec<Login> {
    std::fs::read(crate::store::path(FILE))
        .ok()
        .and_then(|b| unprotect(&b))
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(list: &[Login]) {
    let Ok(json) = serde_json::to_vec(list) else { return };
    if let Some(sealed) = protect(&json) {
        crate::store::write(&crate::store::path(FILE), &sealed);
    }
}

/// Every saved login (for sync, encrypted there with your passphrase).
pub fn all_logins() -> Vec<Login> {
    cell().lock().unwrap().clone()
}

/// Logins from another PC: new ones are added; a changed password for the
/// same site and user is taken. Returns how many changed.
pub fn merge(list: Vec<Login>) -> usize {
    let mut v = cell().lock().unwrap();
    let mut n = 0;
    for l in list {
        match v.iter_mut().find(|x| x.host == l.host && x.user == l.user) {
            Some(x) if x.pass != l.pass => {
                x.pass = l.pass;
                n += 1;
            }
            Some(_) => {}
            None => {
                v.push(l);
                n += 1;
            }
        }
    }
    if n > 0 {
        save(&v);
    }
    n
}

pub fn count() -> usize {
    cell().lock().unwrap().len()
}

pub fn clear() {
    let mut v = cell().lock().unwrap();
    v.clear();
    save(&v);
}

/// The site a host belongs to: "accounts.google.co.uk" -> "google.co.uk".
/// Hosts on shared services ("me.github.io") and IP addresses stay whole.
pub fn site_of(host: &str) -> String {
    let host = host.trim_start_matches("www.").trim_end_matches('.').to_ascii_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') || !host.contains('.') {
        return host;
    }
    psl::domain_str(&host).map(String::from).unwrap_or(host)
}

/// How a saved login's host relates to a page's host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Match {
    /// The very same host.
    Exact,
    /// Its parent or child (accounts.google.com and google.com).
    Close,
    /// Another host of the same site (login.example.com on app.example.com).
    /// Only offered in Seek's own key menu, never handed to the page by itself.
    Site,
}

pub fn relation(saved: &str, page: &str) -> Option<Match> {
    if saved.is_empty() || page.is_empty() {
        None
    } else if saved == page {
        Some(Match::Exact)
    } else if page.ends_with(&format!(".{saved}")) || saved.ends_with(&format!(".{page}")) {
        Some(Match::Close)
    } else if site_of(saved) == site_of(page) {
        Some(Match::Site)
    } else {
        None
    }
}

/// Explicit key-menu selection needs only this entry, never a sorted copy of every match.
pub fn selected(page: &str, host: &str, user: &str) -> Option<Login> {
    let site = page.trim_start_matches("www.").to_ascii_lowercase();
    if site.is_empty() || relation(host, &site).is_none() { return None; }
    cell().lock().unwrap().iter().find(|l| l.host == host && l.user == user).cloned()
}

/// The logins for a page's host, best match first.
pub fn for_host(host: &str) -> Vec<(Login, Match)> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    if host.is_empty() {
        return vec![];
    }
    let v = cell().lock().unwrap();
    let mut out: Vec<(Login, Match)> = v.iter().filter_map(|l| relation(&l.host, &host).map(|m| (l.clone(), m))).collect();
    out.sort_by_key(|(_, m)| *m);
    out
}

/// The logins a page itself may be given: its own host, its parent or child.
pub fn for_page(host: &str) -> Vec<Login> {
    for_host(host).into_iter().filter(|(_, m)| *m != Match::Site).map(|(l, _)| l).collect()
}

/// Reads an export file from Chrome, Edge, Brave, Opera, Vivaldi or Firefox and
/// adds what it holds. Returns how many new logins were added.
pub fn import_csv(text: &str) -> Result<usize, String> {
    let rows = parse_csv(text.trim_start_matches('\u{feff}'));
    let Some(head) = rows.first() else { return Err("The file is empty.".into()) };
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.trim().to_ascii_lowercase().as_str()));
    let (Some(url), Some(user), Some(pass)) =
        (col(&["url", "origin", "login_uri"]), col(&["username", "login_username"]), col(&["password", "login_password"]))
    else {
        return Err("This doesn't look like a passwords export (no url, username and password columns).".into());
    };
    let list = rows
        .iter()
        .skip(1)
        .map(|row| {
            let get = |i: usize| row.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
            Login { host: crate::sites::host_of(&get(url)), user: get(user), pass: get(pass) }
        })
        .collect();
    Ok(add(list))
}

/// Logins read from another browser: new ones are added, a newer password for
/// the same site and user replaces the old one. Returns how many were new.
pub fn add(list: Vec<Login>) -> usize {
    let mut v = cell().lock().unwrap();
    let mut added = 0;
    for login in list {
        if login.host.is_empty() || login.pass.is_empty() {
            continue;
        }
        if let Some(old) = v.iter_mut().find(|l| l.host == login.host && l.user == login.user) {
            old.pass = login.pass;
        } else {
            v.push(login);
            added += 1;
        }
    }
    save(&v);
    added
}

/// What the Passwords page lists: never the password itself.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub host: String,
    pub user: String,
    /// The site it belongs to, so the key button finds it on any of the site's hosts.
    pub site: String,
}

pub fn list() -> Vec<Entry> {
    let mut v: Vec<Entry> = cell().lock().unwrap().iter().map(|l| Entry { host: l.host.clone(), user: l.user.clone(), site: site_of(&l.host) }).collect();
    v.sort_by(|a, b| a.host.cmp(&b.host).then(a.user.cmp(&b.user)));
    v
}

pub fn reveal(host: &str, user: &str) -> Option<String> {
    cell().lock().unwrap().iter().find(|l| l.host == host && l.user == user).map(|l| l.pass.clone())
}

/// Adds or changes one login. `old_user` is the name it had before an edit.
pub fn upsert(host: &str, user: &str, pass: &str, old_user: Option<&str>) -> Result<(), String> {
    let host = crate::sites::host_of(host.trim());
    if host.is_empty() || pass.is_empty() {
        return Err("A site and a password are needed.".into());
    }
    let mut v = cell().lock().unwrap();
    let find = old_user.unwrap_or(user);
    if let Some(l) = v.iter_mut().find(|l| l.host == host && l.user == find) {
        l.user = user.to_string();
        l.pass = pass.to_string();
    } else {
        v.retain(|l| !(l.host == host && l.user == user));
        v.push(Login { host, user: user.to_string(), pass: pass.to_string() });
    }
    save(&v);
    Ok(())
}

pub fn delete(host: &str, user: &str) {
    let mut v = cell().lock().unwrap();
    v.retain(|l| !(l.host == host && l.user == user));
    save(&v);
}

// ---- "Save this password?" after a sign-in form is sent.

const NEVER: &str = "passwords-never.json";

fn never() -> Vec<String> {
    crate::store::load(NEVER)
}

pub fn never_hosts() -> Vec<String> {
    never()
}

pub fn set_never(host: &str, on: bool) {
    let mut v = never();
    v.retain(|h| h != host);
    if on {
        v.push(host.to_string());
    }
    crate::store::save(NEVER, &v);
}

/// One offer per tab, waiting for Save or Not now in the column.
static PENDING: OnceLock<Mutex<std::collections::HashMap<u64, Login>>> = OnceLock::new();

fn pending() -> &'static Mutex<std::collections::HashMap<u64, Login>> {
    PENDING.get_or_init(Default::default)
}

/// The name typed on the first step of a two-step sign-in (name, then
/// password on the next page), per tab, so the password step knows whose it is.
static STEP_USER: OnceLock<Mutex<std::collections::HashMap<u64, (String, String, std::time::Instant)>>> = OnceLock::new();

pub fn note_user(tab: u64, host: &str, user: &str) {
    let user = user.trim();
    if user.is_empty() || host.is_empty() {
        return;
    }
    let mut m = STEP_USER.get_or_init(Default::default).lock().unwrap();
    m.insert(tab, (site_of(host), user.to_string(), std::time::Instant::now()));
}

/// The name from the first step, if it was on the same site in the last 15 minutes.
pub fn user_hint(tab: u64, host: &str) -> Option<String> {
    let m = STEP_USER.get_or_init(Default::default).lock().unwrap();
    let (site, user, when) = m.get(&tab)?;
    (*site == site_of(host) && when.elapsed().as_secs() < 15 * 60).then(|| user.clone())
}

/// A page sent a sign-in form. Returns (is an update) if Seek should ask.
pub fn offer(tab: u64, host: &str, user: &str, pass: &str) -> Option<bool> {
    if pass.is_empty() || host.is_empty() || never().iter().any(|h| h == host) {
        return None;
    }
    // Two-step sign-in: the name was on the page before.
    let user = match user.trim() {
        "" => user_hint(tab, host).unwrap_or_default(),
        u => u.to_string(),
    };
    let known = for_host(host);
    // Already saved (also under google.com for accounts.google.com): nothing to ask.
    if known.iter().any(|(l, _)| l.user == user && l.pass == pass) {
        return None;
    }
    // A new password for a login Seek has: change that one, not a copy.
    let existing = known.iter().find(|(l, _)| l.user == user).map(|(l, _)| l.host.clone());
    let save_as = existing.clone().unwrap_or_else(|| host.to_string());
    pending().lock().unwrap().insert(tab, Login { host: save_as, user, pass: pass.into() });
    Some(existing.is_some())
}

/// The waiting offer's name (it can come from the step before).
pub fn pending_user(tab: u64) -> Option<String> {
    pending().lock().unwrap().get(&tab).map(|l| l.user.clone())
}

/// "save", "never" or anything else (not now).
pub fn answer(tab: u64, action: &str) {
    let Some(l) = pending().lock().unwrap().remove(&tab) else { return };
    match action {
        "save" => {
            let _ = upsert(&l.host, &l.user, &l.pass, None);
        }
        "never" => set_never(&l.host, true),
        _ => {}
    }
}

/// Comma-separated values with "quoted, fields" and "" for a quote inside.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![];
    let mut row = vec![];
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if field.is_empty() => quoted = true,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            (c, _) => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|f| !f.is_empty()) {
        rows.push(row);
    }
    rows
}

#[cfg(windows)]
pub(crate) fn protect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(data, true)
}

#[cfg(windows)]
pub(crate) fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(data, false)
}

#[cfg(windows)]
fn dpapi(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if seal {
            CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok.is_err() || out.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Some(bytes)
    }
}

// Other systems only exist so the code builds and tests there.
#[cfg(not(windows))]
pub(crate) fn protect(data: &[u8]) -> Option<Vec<u8>> {
    Some(data.to_vec())
}

#[cfg(not(windows))]
pub(crate) fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    Some(data.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_chrome_and_firefox_exports() {
        let chrome = "name,url,username,password,note\r\ngithub.com,https://github.com/session,me,\"p,a\"\"ss\",\r\n";
        let rows = parse_csv(chrome);
        assert_eq!(rows[1][3], "p,a\"ss");
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\"\n\"https://www.reddit.com\",\"bob\",\"x\",\"\"\n";
        let rows = parse_csv(firefox);
        assert_eq!(rows[1], vec!["https://www.reddit.com", "bob", "x", ""]);
    }

    #[test]
    fn hosts_of_one_site() {
        assert_eq!(site_of("accounts.google.co.uk"), "google.co.uk");
        assert_eq!(site_of("www.example.com"), "example.com");
        assert_eq!(site_of("me.github.io"), "me.github.io");
        assert_eq!(site_of("192.168.1.1"), "192.168.1.1");
        assert_eq!(site_of("localhost"), "localhost");
        assert_eq!(relation("github.com", "github.com"), Some(Match::Exact));
        assert_eq!(relation("google.com", "accounts.google.com"), Some(Match::Close));
        assert_eq!(relation("login.example.com", "app.example.com"), Some(Match::Site));
        assert_eq!(relation("me.github.io", "you.github.io"), None);
        assert_eq!(relation("10.0.1.1", "192.168.1.1"), None);
        assert_eq!(relation("example.com", "example.org"), None);
        assert_eq!(relation("bbc.co.uk", "evil.co.uk"), None);
    }
}

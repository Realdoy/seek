// Saved passwords: imported from another browser's export file (CSV), kept in
// passwords.bin, encrypted with Windows' own per-user protection (DPAPI) so
// only you, signed in to this PC, can read it. Pages get a site's passwords
// only for the host actually showing in the tab, never for one they name.

use serde::{Deserialize, Serialize};
use crate::locker::{Gone, Item, Vault};
use std::sync::{Mutex, OnceLock};


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Login {
    pub host: String,
    pub user: String,
    pub pass: String,
    /// When it last changed (seconds since 1970); 0 = before Seek kept this.
    #[serde(default)]
    pub modified: u64,
}

impl Item for Login {
    fn key(&self) -> String {
        format!("{}\n{}", self.host, self.user)
    }
    fn modified(&self) -> u64 {
        self.modified
    }
    fn set_modified(&mut self, at: u64) {
        self.modified = at;
    }
    fn same(&self, other: &Self) -> bool {
        self.pass == other.pass
    }
}

static VAULT: Vault<Login> = Vault::new("passwords.bin", "passwords-gone.bin", "passwords");

/// Every saved login and what was deleted (for sync, encrypted there with your passphrase).
pub fn for_sync() -> (Vec<Login>, Vec<Gone>) {
    VAULT.all()
}

/// Another PC's logins: whichever side changed last counts. Returns how many
/// changed here.
pub fn merge(list: Vec<Login>, gone: Vec<Gone>) -> Result<usize, String> {
    VAULT.change(|v| v.merge(list, gone))
}

/// Err: the file is there but Windows can't open it.
pub fn ready() -> Result<(), String> {
    VAULT.ready()
}

pub fn count() -> usize {
    VAULT.open().items().len()
}

pub fn clear() -> Result<(), String> {
    VAULT.clear()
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
    /// Its parent or child (accounts.google.com and google.com). Like Site,
    /// only offered in Seek's own key menu, never handed to the page by itself.
    Close,
    /// Another host of the same site (login.example.com on app.example.com).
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
    VAULT.open().items().iter().find(|l| l.host == host && l.user == user).cloned()
}

/// The logins for a page's host, best match first.
pub fn for_host(host: &str) -> Vec<(Login, Match)> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    if host.is_empty() {
        return vec![];
    }
    let v = VAULT.open();
    let mut out: Vec<(Login, Match)> = v.items().iter().filter_map(|l| relation(&l.host, &host).map(|m| (l.clone(), m))).collect();
    out.sort_by_key(|(_, m)| *m);
    out
}

/// The logins a page itself may be given: only those saved for its very own
/// host. (On many sites a subdomain is someone else's page.) Others of the same
/// site are in Seek's key menu, where you pick one. With a connected vault
/// (bitwarden.rs) its logins come first, also instead of Seek's own for the same name.
pub fn for_page(host: &str) -> Vec<Login> {
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    let mut out: Vec<Login> = crate::bitwarden::for_page(&host).into_iter().map(|l| Login { host: l.host, user: l.user, pass: l.pass, modified: 0 }).collect();
    let vault = out.len();
    for (l, _) in for_host(&host).into_iter().filter(|(_, m)| *m == Match::Exact) {
        if !out[..vault].iter().any(|v| v.user == l.user) {
            out.push(l);
        }
    }
    out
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
            Login { host: crate::sites::host_of(&get(url)), user: get(user), pass: get(pass), modified: 0 }
        })
        .collect();
    add(list)
}

/// Logins read from another browser: new ones are added, a newer password for
/// the same site and user replaces the old one. Returns how many were new.
pub fn add(list: Vec<Login>) -> Result<usize, String> {
    VAULT.change(|v| {
        let before = v.items().len();
        for login in list.into_iter().filter(|l| !l.host.is_empty() && !l.pass.is_empty()) {
            v.put(login);
        }
        v.items().len() - before
    })
}

/// What the Passwords page lists: never the password itself.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub host: String,
    pub user: String,
    /// The site it belongs to, so the key button finds it on any of the site's hosts.
    pub site: String,
    /// Its name in the connected vault (bitwarden.rs); empty: Seek's own.
    pub vault: String,
}

pub fn list() -> Vec<Entry> {
    let mut v: Vec<Entry> = VAULT.open().items().iter().map(|l| Entry { host: l.host.clone(), user: l.user.clone(), site: site_of(&l.host), vault: String::new() }).collect();
    v.extend(crate::bitwarden::all().into_iter().map(|l| Entry { site: site_of(&l.host), host: l.host, user: l.user, vault: l.id }));
    v.sort_by(|a, b| a.host.cmp(&b.host).then(a.user.cmp(&b.user)));
    v
}

pub fn reveal(host: &str, user: &str) -> Option<String> {
    VAULT.open().items().iter().find(|l| l.host == host && l.user == user).map(|l| l.pass.clone())
}

/// Adds or changes one login. `old_user` is the name it had before an edit.
pub fn upsert(host: &str, user: &str, pass: &str, old_user: Option<&str>) -> Result<(), String> {
    let host = crate::sites::host_of(host.trim());
    if host.is_empty() || pass.is_empty() {
        return Err("A site and a password are needed.".into());
    }
    VAULT.change(|v| {
        if let Some(old) = old_user.filter(|o| *o != user) {
            v.delete(|l| l.host == host && l.user == old);
        }
        v.put(Login { host: host.clone(), user: user.to_string(), pass: pass.to_string(), modified: 0 });
    })
}

pub fn delete(host: &str, user: &str) -> Result<(), String> {
    VAULT.change(|v| v.delete(|l| l.host == host && l.user == user))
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
    if pass.is_empty() || host.is_empty() || never().iter().any(|h| h == host) || !crate::vault::ready() {
        return None;
    }
    // Two-step sign-in: the name was on the page before.
    let user = match user.trim() {
        "" => user_hint(tab, host).unwrap_or_default(),
        u => u.to_string(),
    };
    let known = for_host(host);
    // Already saved (also under google.com for accounts.google.com): nothing to ask.
    let vault = crate::bitwarden::for_host(&host.trim_start_matches("www.").to_ascii_lowercase());
    if known.iter().any(|(l, _)| l.user == user && l.pass == pass) || vault.iter().any(|(l, _)| l.user == user && l.pass == pass) {
        return None;
    }
    // A new password for a login Seek has for this very host: change that one.
    // Never another host's: a page could replace a password that isn't its own.
    let update = known.iter().any(|(l, m)| *m == Match::Exact && l.user == user) || vault.iter().any(|(l, m)| *m == Match::Exact && l.user == user);
    pending().lock().unwrap().insert(tab, Login { host: host.to_string(), user, pass: pass.into(), modified: 0 });
    Some(update)
}

/// The waiting offer's name (it can come from the step before).
pub fn pending_user(tab: u64) -> Option<String> {
    pending().lock().unwrap().get(&tab).map(|l| l.user.clone())
}

/// "save", "here" (into Seek's own list, when the vault can't be reached),
/// "never" or anything else (not now). If saving fails the offer keeps
/// waiting, so Save can be clicked again. Returns true if it went into the
/// connected vault.
pub fn answer(tab: u64, action: &str) -> Result<bool, String> {
    let l = pending().lock().unwrap().remove(&tab);
    match (action, l) {
        ("save" | "here", Some(l)) => if action == "here" { save_here(&l) } else { save_where_it_belongs(&l) }.inspect_err(|_| {
            pending().lock().unwrap().entry(tab).or_insert(l);
        }),
        ("save" | "here", None) => Err("That password isn't waiting any more. Sign in again to save it.".into()),
        ("never", Some(l)) => {
            set_never(&l.host, true);
            Ok(false)
        }
        _ => Ok(false),
    }
}

/// Not for a login the vault has: its old password would go on being filled in.
fn save_here(l: &Login) -> Result<bool, String> {
    if crate::bitwarden::all().iter().any(|v| v.host == l.host && v.user == l.user) {
        return Err("This login is in your Vaultwarden, so the new password has to go there.".into());
    }
    upsert(&l.host, &l.user, &l.pass, None).map(|_| false)
}

/// A new password goes where the login already is; a new login into the vault
/// if you connected one and want that.
fn save_where_it_belongs(l: &Login) -> Result<bool, String> {
    let same = |host: &str, user: &str| host == l.host && user == l.user;
    let there = crate::bitwarden::all().iter().any(|v| same(&v.host, &v.user));
    let here = !there && VAULT.open().items().iter().any(|v| same(&v.host, &v.user));
    if there || (!here && crate::bitwarden::saves()) {
        crate::bitwarden::save(&l.host, &l.user, &l.pass).map(|_| true)
    } else {
        upsert(&l.host, &l.user, &l.pass, None).map(|_| false)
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

    #[test]
    fn a_page_only_gets_its_own_hosts_logins() {
        crate::store::init(std::env::temp_dir().join(format!("seek-test-{}", std::process::id())));
        clear().unwrap();
        VAULT.change(|v| {
            for h in ["tumblr.com", "me.tumblr.com"] {
                v.put(Login { host: h.into(), user: "u".into(), pass: "p".into(), modified: 0 });
            }
        }).unwrap();
        assert_eq!(for_page("tumblr.com").len(), 1);
        assert_eq!(for_page("www.tumblr.com").len(), 1);
        assert!(for_page("attacker.tumblr.com").is_empty());
        // ...but you can still pick it yourself, from the key menu.
        assert!(selected("login.tumblr.com", "tumblr.com", "u").is_some());
        // A page can't replace another host's password.
        assert_eq!(offer(1, "attacker.tumblr.com", "u", "forged"), Some(false));
        answer(1, "save").unwrap();
        assert_eq!(reveal("tumblr.com", "u").as_deref(), Some("p"));
        assert_eq!(offer(1, "tumblr.com", "u", "new"), Some(true));
    }
}

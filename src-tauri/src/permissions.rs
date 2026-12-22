// What you allowed or blocked: websites (camera, location, notifications...)
// and AI apps that work in Seek (read pages, click and type, upload files).
//
// One place decides, and every answer is one of five: once, until Seek closes,
// always, block (until Seek closes), always block. "Always" answers are kept in
// permissions.json in the profile's own folder, so Seek profiles never share
// them. The rest lives only in memory. Settings › Permissions shows, changes
// and removes them all.
//
// Websites are kept per exact origin (https://example.com, port included), per
// space with separate logins, and per kind. Private tabs never write anything:
// their answers go when the last private tab closes. An "always block" you set
// outside counts in private tabs too; an "always allow" doesn't.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const FILE: &str = "permissions.json";
/// Everywhere, in an AI app's list of sites.
pub const ANYWHERE: &str = "*";
/// What an AI app may be allowed. A new one added here is asked for the first
/// time an app needs it: nobody has it from an earlier "yes".
pub const CAPS: [&str; 3] = ["read", "act", "upload"];

/// kind or capability -> "allow" / "block"
type Rules = BTreeMap<String, String>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    version: u32,
    /// space ("" = the shared logins) -> origin -> kind -> answer
    sites: BTreeMap<String, BTreeMap<String, Rules>>,
    /// AI app -> origin or "*" -> capability -> answer
    agents: BTreeMap<String, BTreeMap<String, Rules>>,
}

/// One website request waiting for its card.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub origin: String,
    pub kind: String,
    pub space: String,
    pub private: bool,
    pub tab: u64,
}

struct AgentAsk {
    id: u64,
    agent: String,
    origin: String,
    cap: String,
    /// "Allow once" or "not now", until the waiting call picks it up.
    once: Option<(bool, Instant)>,
}

#[derive(Default)]
struct State {
    saved: Saved,
    /// Until Seek closes. Same shape as the saved ones.
    session: Saved,
    /// Private tabs' answers: origin -> kind -> answer.
    private: BTreeMap<String, Rules>,
    /// "Allow once": for that page in that tab, until it's left.
    once: Vec<Pending>,
    pending: HashMap<u64, Pending>,
    asks: Vec<AgentAsk>,
    next: u64,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();
/// Something tied to a tab is waiting or allowed once (see `keep_tabs`).
static TIED: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.get_or_init(|| Mutex::new(State { saved: load(), ..Default::default() })).lock().unwrap()
}

fn load() -> Saved {
    if crate::store::path(FILE).exists() {
        // A file that can't be read means asking again, never allowing again.
        let mut s: Saved = crate::store::load(FILE);
        s.version = 1;
        return s;
    }
    // First time: the answers earlier versions kept per site, and the AI apps
    // you had already connected.
    let mut s = Saved { version: 1, ..Default::default() };
    for (host, rules) in crate::sites::take_permissions() {
        move_old(&mut s, &host, &rules);
    }
    for agent in crate::agents::connected_names() {
        s.agents.insert(agent.to_string(), everywhere());
    }
    crate::store::save(FILE, &s);
    s
}

/// Earlier versions kept "example.com" for both example.com and www.example.com.
fn move_old(s: &mut Saved, host: &str, rules: &HashMap<String, String>) {
    let mut origins = vec![format!("https://{host}")];
    if psl::domain_str(host) == Some(host) {
        origins.push(format!("https://www.{host}"));
    }
    for (kind, value) in rules.iter().filter(|(k, v)| is_answer(v) && (can_keep(k) || *v == "block")) {
        for o in &origins {
            s.sites.entry(String::new()).or_default().entry(o.clone()).or_default().insert(kind.clone(), value.clone());
        }
    }
}

fn everywhere() -> BTreeMap<String, Rules> {
    BTreeMap::from([(ANYWHERE.to_string(), CAPS.iter().map(|c| (c.to_string(), "allow".to_string())).collect())])
}

fn is_answer(v: &str) -> bool {
    v == "allow" || v == "block"
}

/// Changing files on this PC is asked again each time Seek runs.
fn can_keep(kind: &str) -> bool {
    kind != "files"
}

/// "https://example.com", with the port when it isn't the usual one.
pub fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host).to_ascii_lowercase();
    if scheme == "file" {
        return Some("file://".into());
    }
    if host.is_empty() {
        return None;
    }
    let usual = match scheme.as_str() {
        "https" => ":443",
        "http" => ":80",
        _ => "",
    };
    let host = if usual.is_empty() { &host } else { host.strip_suffix(usual).unwrap_or(&host) };
    Some(format!("{scheme}://{host}"))
}

fn get(map: &BTreeMap<String, Rules>, key: &str, kind: &str) -> Option<bool> {
    map.get(key)?.get(kind).map(|v| v == "allow")
}

fn put(map: &mut BTreeMap<String, Rules>, key: &str, kind: &str, value: Option<bool>) {
    match value {
        Some(allow) => {
            map.entry(key.to_string()).or_default().insert(kind.to_string(), if allow { "allow" } else { "block" }.to_string());
        }
        None => {
            if let Some(r) = map.get_mut(key) {
                r.remove(kind);
                if r.is_empty() {
                    map.remove(key);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- websites

impl State {
    fn check(&self, p: &Pending) -> Option<bool> {
        let saved = self.saved.sites.get(&p.space).and_then(|m| get(m, &p.origin, &p.kind));
        if saved == Some(false) {
            return saved;
        }
        let kept = if p.private {
            get(&self.private, &p.origin, &p.kind)
        } else {
            saved.or_else(|| self.session.sites.get(&p.space).and_then(|m| get(m, &p.origin, &p.kind)))
        };
        kept.or_else(|| self.once.contains(p).then_some(true))
    }

    fn set_site(&mut self, space: &str, origin: &str, kind: &str, value: Option<bool>, keep: bool) {
        put(self.session.sites.entry(space.to_string()).or_default(), origin, kind, value.filter(|_| !keep));
        put(self.saved.sites.entry(space.to_string()).or_default(), origin, kind, value.filter(|_| keep));
        self.saved.sites.retain(|_, m| !m.is_empty());
        self.session.sites.retain(|_, m| !m.is_empty());
    }

    /// The card's answer. Returns every waiting request it settles.
    fn answer(&mut self, id: u64, choice: &str) -> Vec<(u64, bool, Pending)> {
        let Some(p) = self.pending.remove(&id) else { return vec![] };
        let allow = matches!(choice, "once" | "session" | "always");
        let keep = matches!(choice, "always" | "never") && !p.private && can_keep_answer(&p.kind, allow);
        match choice {
            // A page with no address of its own can't be remembered.
            _ if p.origin.is_empty() => {}
            "session" | "always" | "block" | "never" if p.private => put(&mut self.private, &p.origin, &p.kind, Some(allow)),
            "session" | "always" | "block" | "never" => self.set_site(&p.space, &p.origin, &p.kind, Some(allow), keep),
            "once" => self.once.push(p.clone()),
            _ => {} // closed without choosing: no, this time only
        }
        let mut out = vec![(id, allow, p)];
        let same: Vec<(u64, bool)> = self.pending.iter().filter_map(|(i, q)| self.check(q).map(|a| (*i, a))).collect();
        for (i, a) in same {
            if let Some(q) = self.pending.remove(&i) {
                out.push((i, a, q));
            }
        }
        out
    }

    /// Drops what belongs to tabs that are gone (or, with `left`, to a page
    /// that was left). Returns the waiting requests to turn down.
    fn drop_tabs(&mut self, gone: impl Fn(u64) -> bool, private_left: bool) -> Vec<u64> {
        self.once.retain(|p| !gone(p.tab));
        let ids: Vec<u64> = self.pending.iter().filter(|(_, p)| gone(p.tab)).map(|(i, _)| *i).collect();
        for i in &ids {
            self.pending.remove(i);
        }
        if !private_left {
            self.private.clear();
        }
        TIED.store(!self.once.is_empty() || !self.pending.is_empty() || !self.private.is_empty(), Ordering::SeqCst);
        ids
    }
}

fn can_keep_answer(kind: &str, allow: bool) -> bool {
    !allow || can_keep(kind)
}

/// Allowed (true), blocked (false), or not decided: ask.
pub fn check(p: &Pending) -> Option<bool> {
    state().check(p)
}

pub fn wait(p: Pending) -> u64 {
    let mut s = state();
    s.next += 1;
    let id = s.next;
    s.pending.insert(id, p);
    TIED.store(true, Ordering::SeqCst);
    id
}

/// `choice`: once, session, always, block, never; anything else = not now.
pub fn answer(id: u64, choice: &str) -> Vec<(u64, bool, Pending)> {
    let mut s = state();
    let out = s.answer(id, choice);
    if matches!(choice, "always" | "never") {
        crate::store::save(FILE, &s.saved);
    }
    out
}

/// Which answers can be given for this request (the card shows only these).
pub fn choices(p: &Pending) -> Vec<&'static str> {
    if p.origin.is_empty() {
        vec!["once", "dismiss"]
    } else if p.private {
        vec!["once", "session", "block"]
    } else if !can_keep(&p.kind) {
        vec!["once", "session", "block", "never"]
    } else {
        vec!["once", "session", "always", "block", "never"]
    }
}

/// A tab opened another page: "once" ends, and its open questions go.
pub fn left(tab: u64) -> Vec<u64> {
    if !TIED.load(Ordering::SeqCst) {
        return vec![];
    }
    state().drop_tabs(|t| t == tab, true)
}

/// Tabs changed: forgets what belonged to closed ones, and the private
/// answers once no private tab is open. `tabs`: (id, private).
pub fn keep_tabs(tabs: impl FnOnce() -> Vec<(u64, bool)>) -> Vec<u64> {
    if !TIED.load(Ordering::SeqCst) {
        return vec![];
    }
    let open = tabs();
    let private = open.iter().any(|t| t.1);
    state().drop_tabs(|id| !open.iter().any(|t| t.0 == id), private)
}

/// Settings › Permissions: "allow", "block" or "ask" for one kind on one site.
pub fn set_site(space: &str, origin: &str, kind: &str, value: &str) {
    let mut s = state();
    let value = is_answer(value).then_some(value == "allow");
    s.once.retain(|p| !(p.space == space && p.origin == origin && p.kind == kind));
    s.set_site(space, origin, kind, value, value.map_or(true, |a| can_keep_answer(kind, a)));
    crate::store::save(FILE, &s.saved);
}

/// A space with separate logins was removed.
pub fn forget_space(space: &str) {
    if space.is_empty() {
        return;
    }
    let mut s = state();
    s.session.sites.remove(space);
    if s.saved.sites.remove(space).is_some() {
        crate::store::save(FILE, &s.saved);
    }
}

/// The saved answers of one kind in a space: (origin, allow).
pub fn saved_for(space: &str, kind: &str) -> Vec<(String, bool)> {
    state().saved.sites.get(space).map(|m| m.keys().filter_map(|o| get(m, o, kind).map(|a| (o.clone(), a))).collect()).unwrap_or_default()
}

/// Words for the card: "use your camera".
pub fn wording(kind: &str) -> &'static str {
    match kind {
        "camera" => "use your camera",
        "microphone" => "use your microphone",
        "location" => "know your location",
        "notifications" => "show notifications",
        "clipboard" => "read your clipboard",
        "sensors" => "use motion sensors",
        "downloads" => "download several files",
        "files" => "read and change files",
        "midi" => "use MIDI devices",
        "fonts" => "use your fonts",
        "windows" => "manage windows",
        _ => "use a device",
    }
}

// ---------------------------------------------------------------- AI apps

impl State {
    /// The site's own answer first, then the one for every site.
    fn check_agent(&self, agent: &str, origin: &str, cap: &str) -> Option<bool> {
        let look = |o: &str| {
            let of = |s: &Saved| s.agents.get(agent).and_then(|m| get(m, o, cap));
            of(&self.session).or_else(|| of(&self.saved))
        };
        look(origin).or_else(|| look(ANYWHERE))
    }

    fn set_agent(&mut self, agent: &str, origin: &str, cap: &str, value: Option<bool>, keep: bool) {
        put(self.session.agents.entry(agent.to_string()).or_default(), origin, cap, value.filter(|_| !keep));
        if keep {
            // An app you set back to "ask" stays in the list, with nothing allowed.
            put(self.saved.agents.entry(agent.to_string()).or_default(), origin, cap, value);
        }
        self.session.agents.retain(|_, m| !m.is_empty());
    }

    fn answer_agent(&mut self, id: u64, choice: &str, everywhere: bool) -> Vec<u64> {
        let Some(i) = self.asks.iter().position(|a| a.id == id) else { return vec![] };
        let (agent, origin, cap) = (self.asks[i].agent.clone(), self.asks[i].origin.clone(), self.asks[i].cap.clone());
        // Never "every site" by accident: only when you chose it.
        if origin.is_empty() && !everywhere {
            self.asks.remove(i);
            return vec![id];
        }
        let place = if everywhere { ANYWHERE.to_string() } else { origin };
        let allow = matches!(choice, "session" | "always");
        match choice {
            "session" | "block" => self.set_agent(&agent, &place, &cap, Some(allow), false),
            "always" | "never" => self.set_agent(&agent, &place, &cap, Some(allow), true),
            _ => {
                self.asks[i].once = Some((choice == "once", Instant::now()));
                return vec![id];
            }
        }
        // The waiting calls see the new rule by themselves.
        let done: Vec<u64> = self.asks.iter().filter(|a| self.check_agent(&a.agent, &a.origin, &a.cap).is_some()).map(|a| a.id).collect();
        self.asks.retain(|a| !done.contains(&a.id));
        done
    }
}

pub fn check_agent(agent: &str, origin: &str, cap: &str) -> Option<bool> {
    state().check_agent(agent, origin, cap)
}

pub enum Asked {
    Yes,
    No,
    /// The card is open; `true`: it has just been made and must be shown.
    Waiting(u64, bool),
}

/// Asks for one AI app, site and capability, or looks how that question stands.
pub fn ask_agent(agent: &str, origin: &str, cap: &str) -> Asked {
    let mut s = state();
    if let Some(a) = s.check_agent(agent, origin, cap) {
        return if a { Asked::Yes } else { Asked::No };
    }
    // An "allow once" nobody picked up doesn't wait for hours.
    s.asks.retain(|a| a.once.map_or(true, |(_, at)| at.elapsed() < Duration::from_secs(300)));
    if let Some(i) = s.asks.iter().position(|a| a.agent == agent && a.origin == origin && a.cap == cap) {
        return match s.asks[i].once {
            Some((yes, _)) => {
                s.asks.remove(i);
                if yes { Asked::Yes } else { Asked::No }
            }
            None => Asked::Waiting(s.asks[i].id, false),
        };
    }
    s.next += 1;
    let id = s.next;
    s.asks.push(AgentAsk { id, agent: agent.into(), origin: origin.into(), cap: cap.into(), once: None });
    Asked::Waiting(id, true)
}

pub fn drop_ask(id: u64) {
    state().asks.retain(|a| a.id != id);
}

/// The card's answer; returns the cards that are settled.
pub fn answer_agent(id: u64, choice: &str, everywhere: bool) -> Vec<u64> {
    let mut s = state();
    let out = s.answer_agent(id, choice, everywhere);
    if matches!(choice, "always" | "never") {
        crate::store::save(FILE, &s.saved);
    }
    out
}

/// You pressed Connect for this app: that is the approval for what it does today.
pub fn grant_agent(agent: &str) {
    let mut s = state();
    for cap in CAPS {
        if s.check_agent(agent, ANYWHERE, cap).is_none() {
            s.set_agent(agent, ANYWHERE, cap, Some(true), true);
        }
    }
    crate::store::save(FILE, &s.saved);
}

/// Settings › Permissions.
pub fn set_agent(agent: &str, origin: &str, cap: &str, value: &str) {
    let mut s = state();
    s.set_agent(agent, origin, cap, is_answer(value).then_some(value == "allow"), true);
    crate::store::save(FILE, &s.saved);
}

pub fn forget_agent(agent: &str) {
    let mut s = state();
    s.saved.agents.remove(agent);
    s.session.agents.remove(agent);
    crate::store::save(FILE, &s.saved);
}

/// "click and type on example.com"
pub fn agent_wording(cap: &str) -> &'static str {
    match cap {
        "read" => "read pages",
        "act" => "open pages, click and type",
        "upload" => "upload files",
        _ => "do something new",
    }
}

// ---------------------------------------------------------------- Settings

/// Everything decided, for the page. Private tabs' answers are never listed.
pub fn all() -> serde_json::Value {
    let s = state();
    let mut sites = vec![];
    let mut agents: BTreeMap<String, Vec<serde_json::Value>> = s.saved.agents.keys().chain(s.session.agents.keys()).map(|a| (a.clone(), vec![])).collect();
    for (from, lasts) in [(&s.saved, true), (&s.session, false)] {
        for (space, m) in &from.sites {
            for (origin, rules) in m {
                for (kind, value) in rules {
                    sites.push(serde_json::json!({ "space": space, "origin": origin, "kind": kind, "value": value, "saved": lasts }));
                }
            }
        }
        for (agent, m) in &from.agents {
            for (origin, rules) in m {
                for (cap, value) in rules {
                    agents.get_mut(agent).unwrap().push(serde_json::json!({ "origin": origin, "cap": cap, "value": value, "saved": lasts }));
                }
            }
        }
    }
    let agents: Vec<_> = agents.into_iter().map(|(name, rules)| serde_json::json!({ "name": name, "rules": rules })).collect();
    serde_json::json!({ "sites": sites, "agents": agents })
}

/// Forgets every answer: websites and AI apps ask again. Returns the spaces
/// that had answers, whose copies in WebView2 have to go too.
pub fn reset() -> Vec<String> {
    let mut s = state();
    let spaces = s.saved.sites.keys().cloned().collect();
    s.saved = Saved { version: 1, ..Default::default() };
    s.session = Saved::default();
    s.private.clear();
    s.once.clear();
    crate::store::save(FILE, &s.saved);
    spaces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(origin: &str, kind: &str) -> Pending {
        Pending { origin: origin.into(), kind: kind.into(), space: String::new(), private: false, tab: 1 }
    }
    fn waiting(s: &mut State, p: Pending) -> u64 {
        s.next += 1;
        s.pending.insert(s.next, p);
        s.next
    }
    /// Closing and opening Seek: only what is in the file comes back.
    fn restart(s: &State) -> State {
        let file = serde_json::to_vec(&s.saved).unwrap();
        State { saved: serde_json::from_slice(&file).unwrap(), ..Default::default() }
    }

    #[test]
    fn origins_are_exact() {
        assert_eq!(origin_of("https://Example.com:443/a?b").as_deref(), Some("https://example.com"));
        assert_eq!(origin_of("https://example.com:8443/").as_deref(), Some("https://example.com:8443"));
        assert_eq!(origin_of("http://example.com/").as_deref(), Some("http://example.com"));
        assert_eq!(origin_of("https://good.com@evil.com/").as_deref(), Some("https://evil.com"));
        assert_eq!(origin_of("https://evil.com\\@good.com/").as_deref(), Some("https://evil.com"));
        assert_eq!(origin_of("about:blank"), None);
    }

    #[test]
    fn only_always_survives_a_restart() {
        let mut s = State::default();
        for (choice, now, later) in [
            ("once", Some(true), None),
            ("session", Some(true), None),
            ("always", Some(true), Some(true)),
            ("block", Some(false), None),
            ("never", Some(false), Some(false)),
            ("dismiss", None, None),
        ] {
            let p = ask(&format!("https://{choice}.com"), "camera");
            let id = waiting(&mut s, p.clone());
            assert_eq!(s.answer(id, choice).len(), 1);
            assert_eq!(s.check(&p), now, "{choice}");
            assert_eq!(restart(&s).check(&p), later, "{choice} after a restart");
        }
    }

    #[test]
    fn an_answer_covers_only_what_was_asked() {
        let mut s = State::default();
        let p = ask("https://a.com", "camera");
        let id = waiting(&mut s, p.clone());
        s.answer(id, "always");
        assert_eq!(s.check(&p), Some(true));
        assert_eq!(s.check(&ask("https://a.com", "microphone")), None);
        assert_eq!(s.check(&ask("http://a.com", "camera")), None);
        assert_eq!(s.check(&ask("https://www.a.com", "camera")), None);
        assert_eq!(s.check(&Pending { space: "7".into(), ..p }), None);
    }

    #[test]
    fn one_answer_settles_the_same_question_in_other_tabs() {
        let mut s = State::default();
        let a = waiting(&mut s, ask("https://a.com", "camera"));
        let b = waiting(&mut s, Pending { tab: 2, ..ask("https://a.com", "camera") });
        let mic = waiting(&mut s, ask("https://a.com", "microphone"));
        let done: Vec<u64> = s.answer(a, "always").iter().map(|d| d.0).collect();
        assert!(done.contains(&a) && done.contains(&b) && !done.contains(&mic));
        assert!(s.pending.contains_key(&mic));
        // "Once" is for this tab's page only.
        let c = waiting(&mut s, Pending { tab: 3, ..ask("https://a.com", "microphone") });
        assert_eq!(s.answer(mic, "once").len(), 1);
        assert!(s.pending.contains_key(&c));
    }

    #[test]
    fn once_ends_with_the_page() {
        let mut s = State::default();
        let p = ask("https://a.com", "location");
        let id = waiting(&mut s, p.clone());
        s.answer(id, "once");
        s.drop_tabs(|t| t == 2, true);
        assert_eq!(s.check(&p), Some(true));
        s.drop_tabs(|t| t == 1, true);
        assert_eq!(s.check(&p), None);
    }

    #[test]
    fn private_tabs_leave_nothing() {
        let mut s = State::default();
        let p = Pending { private: true, ..ask("https://a.com", "camera") };
        let id = waiting(&mut s, p.clone());
        s.answer(id, "always"); // not offered, and still not kept
        assert_eq!(s.check(&p), Some(true));
        assert_eq!(s.check(&ask("https://a.com", "camera")), None);
        assert!(s.saved.sites.is_empty() && s.session.sites.is_empty());
        s.drop_tabs(|_| false, false);
        assert_eq!(s.check(&p), None);
        // Your usual "always allow" doesn't reach private tabs; "always block" does.
        s.set_site("", "https://a.com", "camera", Some(true), true);
        assert_eq!(s.check(&p), None);
        s.set_site("", "https://a.com", "camera", Some(false), true);
        assert_eq!(s.check(&p), Some(false));
    }

    #[test]
    fn files_are_never_allowed_for_good() {
        let mut s = State::default();
        let p = ask("https://a.com", "files");
        let id = waiting(&mut s, p.clone());
        s.answer(id, "always");
        assert_eq!(s.check(&p), Some(true));
        assert_eq!(restart(&s).check(&p), None);
    }

    #[test]
    fn changing_a_site_in_settings_wins() {
        let mut s = State::default();
        let p = ask("https://a.com", "camera");
        s.set_site("", "https://a.com", "camera", Some(true), false);
        s.set_site("", "https://a.com", "camera", Some(false), true);
        assert_eq!(s.check(&p), Some(false));
        s.set_site("", "https://a.com", "camera", None, true);
        assert_eq!(s.check(&p), None);
        assert!(s.saved.sites.is_empty());
    }

    #[test]
    fn old_answers_move_over() {
        let mut s = Saved::default();
        let old = HashMap::from([("camera".to_string(), "allow".to_string()), ("files".into(), "allow".into()), ("location".into(), "block".into())]);
        move_old(&mut s, "example.com", &old);
        move_old(&mut s, "meet.example.com", &old);
        let m = &s.sites[""];
        assert_eq!(get(m, "https://example.com", "camera"), Some(true));
        assert_eq!(get(m, "https://www.example.com", "location"), Some(false));
        assert_eq!(get(m, "https://meet.example.com", "camera"), Some(true));
        assert_eq!(get(m, "https://example.com", "files"), None);
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn ai_apps_keep_their_answers_and_ask_for_more() {
        let mut s = State::default();
        s.saved.agents.insert("Claude".into(), everywhere());
        let s2 = restart(&s);
        for cap in CAPS {
            assert_eq!(s2.check_agent("Claude", "https://a.com", cap), Some(true));
            assert_eq!(s2.check_agent("Codex", "https://a.com", cap), None);
        }
        // Something a later Seek adds isn't covered by today's yes.
        assert_eq!(s2.check_agent("Claude", "https://a.com", "payments"), None);
        // One site can be blocked while the rest stays allowed, and the other way round.
        s.set_agent("Claude", "https://bank.com", "act", Some(false), true);
        assert_eq!(s.check_agent("Claude", "https://bank.com", "act"), Some(false));
        assert_eq!(s.check_agent("Claude", "https://bank.com", "read"), Some(true));
        assert_eq!(s.check_agent("Claude", "https://a.com", "act"), Some(true));
    }

    #[test]
    fn ai_app_cards() {
        let mut s = State::default();
        let ask = |s: &mut State, origin: &str| {
            s.next += 1;
            s.asks.push(AgentAsk { id: s.next, agent: "Codex".into(), origin: origin.into(), cap: "act".into(), once: None });
            s.next
        };
        let a = ask(&mut s, "https://a.com");
        let b = ask(&mut s, "https://b.com");
        assert_eq!(s.answer_agent(a, "always", false), vec![a]);
        assert_eq!(s.check_agent("Codex", "https://a.com", "act"), Some(true));
        assert_eq!(s.check_agent("Codex", "https://b.com", "act"), None);
        assert_eq!(s.answer_agent(b, "session", true), vec![b]);
        assert_eq!(s.check_agent("Codex", "https://c.com", "act"), Some(true));
        let s2 = restart(&s);
        assert_eq!(s2.check_agent("Codex", "https://a.com", "act"), Some(true));
        assert_eq!(s2.check_agent("Codex", "https://c.com", "act"), None);
    }
}

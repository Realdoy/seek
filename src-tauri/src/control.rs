// Letting Claude control Seek (Settings › Claude › "Let Claude control Seek").
//
// Off unless turned on. When on, Seek listens on 127.0.0.1 only, on a random
// port, and writes the port and a random token to control.json in its own
// folder. Every request must carry that token, name 127.0.0.1 as its Host and
// come with no Origin header, so web pages (even ones in Seek) can't use it.
// The seek-mcp program reads control.json and passes Claude's tool calls here.
// Private tabs are never listed or touched. Only web pages (http and https)
// can be opened, read or used from here: not files on this PC, and not Seek's
// own interface, where saved passwords and cards are.

use crate::browser;
use crate::tab;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

const FILE: &str = "control.json";
static RUNNING: AtomicBool = AtomicBool::new(false);
static PORT: AtomicU16 = AtomicU16::new(0);
static TOKEN: Mutex<String> = Mutex::new(String::new());
/// Connections being answered right now.
static OPEN: AtomicUsize = AtomicUsize::new(0);

/// Starts or stops the endpoint to match the setting.
pub fn sync<R: Runtime>(app: &AppHandle<R>) {
    let on = crate::settings::get().claude_control;
    if on && !RUNNING.load(Ordering::SeqCst) {
        start(app.clone());
    } else if !on && RUNNING.load(Ordering::SeqCst) {
        stop();
    }
}

fn random_token() -> String {
    crate::sync::rand_bytes::<32>().iter().map(|b| format!("{b:02x}")).collect()
}

fn start<R: Runtime>(app: AppHandle<R>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let token = random_token();
    *TOKEN.lock().unwrap() = token.clone();
    PORT.store(port, Ordering::SeqCst);
    RUNNING.store(true, Ordering::SeqCst);
    let info = json!({ "port": port, "token": token, "pid": std::process::id() });
    crate::store::save(FILE, &info);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if !RUNNING.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            // Before the token is checked anyone on this PC can connect: don't
            // let them pile up.
            if OPEN.fetch_add(1, Ordering::SeqCst) >= 64 {
                OPEN.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                let _ = handle(&app, stream);
                OPEN.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
}

fn stop() {
    RUNNING.store(false, Ordering::SeqCst);
    let _ = std::fs::remove_file(crate::store::path(FILE));
    // Wake the accept loop so it sees the flag.
    let _ = TcpStream::connect(("127.0.0.1", PORT.load(Ordering::SeqCst)));
}

/// On exit: the token is useless once Seek is gone, but tidy up.
pub fn shutdown() {
    if RUNNING.load(Ordering::SeqCst) {
        stop();
    }
}

fn respond(mut s: &TcpStream, status: &str, body: &Value) -> std::io::Result<()> {
    let text = body.to_string();
    write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}

/// A request's first line and headers, at most 16 KB and 10 seconds in all.
/// None: too long, too slow or cut off.
fn read_head(reader: &mut impl BufRead) -> Option<Vec<String>> {
    let until = Instant::now() + Duration::from_secs(10);
    let mut head = Vec::new();
    loop {
        let buf = reader.fill_buf().ok()?;
        if buf.is_empty() || Instant::now() > until {
            return None;
        }
        let n = buf.iter().position(|b| *b == b'\n').map_or(buf.len(), |i| i + 1);
        if head.len() + n > 16 * 1024 {
            return None;
        }
        head.extend_from_slice(&buf[..n]);
        reader.consume(n);
        if head.ends_with(b"\n\r\n") || head.ends_with(b"\n\n") {
            return Some(String::from_utf8_lossy(&head).lines().map(str::to_string).collect());
        }
    }
}

fn handle<R: Runtime>(app: &AppHandle<R>, stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(&stream);
    let Some(head) = read_head(&mut reader) else { return Ok(()) };
    let request_line = head.first().map(|l| l.trim().to_string()).unwrap_or_default();
    let (mut host, mut origin, mut auth, mut len) = (String::new(), false, String::new(), 0usize);
    for line in head.iter().skip(1) {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_string());
        match k.as_str() {
            "host" => host = v,
            "origin" | "sec-fetch-site" | "sec-fetch-mode" => origin = true,
            "authorization" => auth = v,
            "content-length" => len = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    let port = PORT.load(Ordering::SeqCst);
    let token = TOKEN.lock().unwrap().clone();
    let expected = format!("Bearer {token}");
    let same = auth.len() == expected.len() && auth.bytes().zip(expected.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
    if request_line != "POST /call HTTP/1.1" || origin || (host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}")) || !same || len > 1 << 20 {
        return respond(&stream, "403 Forbidden", &json!({ "error": "forbidden" }));
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let req: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let tool = req["tool"].as_str().unwrap_or("").to_string();
    // Every tool takes named arguments: anything else counts as none.
    let args = if req["args"].is_object() { req["args"].clone() } else { json!({}) };
    let mut agent = agent_name(req["agent"].as_str().unwrap_or(""));
    // That name is Seek's own, for routines you start: no app can take it.
    if agent == ROUTINE_AGENT {
        agent = "Your agent".into();
    }
    match call(app, &agent, &tool, &args) {
        Ok(v) => respond(&stream, "200 OK", &json!({ "ok": true, "result": v })),
        Err(e) => respond(&stream, "200 OK", &json!({ "ok": false, "error": e })),
    }
}

type Res = Result<Value, String>;

// ---------------------------------------------------------------- what Claude is doing

/// Pressed Stop on the "Claude is working" card: every call is refused until
/// "Let Claude continue" (or Seek restarts).
static STOPPED: AtomicBool = AtomicBool::new(false);
/// The tab Claude used last: where a call with no tabId goes.
static LAST_TAB: Mutex<Option<u64>> = Mutex::new(None);
/// When Claude last did something (for the card's "finished").
static LAST_CALL: Mutex<Option<Instant>> = Mutex::new(None);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// Which agent did the last thing ("Claude", "Codex"...).
static LAST_AGENT: Mutex<String> = Mutex::new(String::new());

/// A friendly name for the agent, from the name its app gives itself when it
/// connects (MCP clientInfo.name, passed on by seek-mcp).
pub fn agent_name(client: &str) -> String {
    let c = client.to_ascii_lowercase();
    let known = [("claude-code", "Claude Code"), ("claude code", "Claude Code"), ("claude", "Claude"), ("local-agent-mode", "Claude"), ("codex", "Codex"), ("cursor", "Cursor"), ("windsurf", "Windsurf"), ("copilot", "Copilot"), ("vscode", "Copilot"), ("visual studio code", "Copilot"), ("gemini", "Gemini"), ("cline", "Cline"), ("zed", "Zed"), ("goose", "Goose"), ("kiro", "Kiro")];
    if let Some((_, name)) = known.iter().find(|(k, _)| c.contains(k)) {
        return name.to_string();
    }
    let word: String = client.split(|ch: char| ch == '-' || ch == '_' || ch == ' ').next().unwrap_or("").chars().filter(|ch| ch.is_alphanumeric()).take(20).collect();
    let mut chars = word.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().chain(chars).collect(),
        None => "Your agent".into(),
    }
}

fn host_of(url: &str) -> String {
    url.parse::<tauri::Url>().ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}

/// Tells every Seek window what Claude is doing (the card in the column).
fn note<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64, doing: String) {
    *LAST_TAB.lock().unwrap() = Some(id);
    *LAST_CALL.lock().unwrap() = Some(Instant::now());
    let own = browser::in_agent_space(app, id);
    let title = browser::with(app, |b| b.get(id).map(|t| t.title.clone())).unwrap_or_default();
    *LAST_AGENT.lock().unwrap() = agent.to_string();
    follow(app, agent, id);
    browser::emit_all(app, "agent", json!({ "working": true, "agent": agent, "color": browser::agent_color(agent), "tabId": id, "doing": doing, "title": title, "ownSpace": own }));
    rest_cursor(app, id, Some(&doing));
    if !WATCHING.swap(true, Ordering::SeqCst) {
        // A new task: what gets written down for "Save as routine" starts over.
        if agent != ROUTINE_AGENT {
            clear_record();
        }
        let app = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(1000));
            let mut last = LAST_CALL.lock().unwrap();
            if last.map_or(true, |t| t.elapsed() >= Duration::from_secs(8)) {
                *last = None;
                WATCHING.store(false, Ordering::SeqCst);
                drop(last);
                let tab = *LAST_TAB.lock().unwrap();
                let agent = LAST_AGENT.lock().unwrap().clone();
                // Stopped: the card keeps saying so (with "Let it continue").
                if !STOPPED.load(Ordering::SeqCst) {
                    let steps = if agent == ROUTINE_AGENT { 0 } else { RECORD.lock().unwrap().len() };
                    browser::emit_all(&app, "agent", json!({ "working": false, "agent": agent, "tabId": tab, "steps": steps }));
                }
                break;
            }
        });
    }
}

/// An agent did something here a moment ago.
pub fn working() -> bool {
    LAST_CALL.lock().unwrap().is_some()
}

/// The card's buttons.
pub fn stop_claude<R: Runtime>(app: &AppHandle<R>) {
    STOPPED.store(true, Ordering::SeqCst);
    crate::ask::stop();
    let followed = FOLLOW.lock().unwrap().take();
    if let Some(id) = followed.and_then(|f| f.tab) {
        drop_later(app, id);
    }
    let agent = LAST_AGENT.lock().unwrap().clone();
    browser::emit_all(app, "agent", json!({ "working": false, "stopped": true, "agent": agent, "tabId": *LAST_TAB.lock().unwrap() }));
}
pub fn resume_claude<R: Runtime>(app: &AppHandle<R>) {
    STOPPED.store(false, Ordering::SeqCst);
    browser::emit_all(app, "agent", json!({ "working": false, "stopped": false, "gone": true }));
}
/// Shows the tab. `follow`: from now on you go along when the agent changes tabs.
pub fn watch_claude<R: Runtime>(app: &AppHandle<R>, id: Option<u64>, follow: bool) {
    let last = *LAST_TAB.lock().unwrap();
    let Some(id) = id.or(last).filter(|id| tab_info(app, *id).is_some()) else { return };
    let agent = LAST_AGENT.lock().unwrap().clone();
    if follow && !agent.is_empty() && !STOPPED.load(Ordering::SeqCst) {
        *FOLLOW.lock().unwrap() = Some(Follow { agent, tab: Some(id), last: Instant::now() });
    }
    browser::select(app, id);
    if follow {
        let app = app.clone();
        std::thread::spawn(move || rest_cursor(&app, id, None));
    }
}

// ---------------------------------------------------------------- watching

/// You pressed Watch: which agent you go along with, the tab you were last
/// shown, and when the agent last did something.
struct Follow {
    agent: String,
    tab: Option<u64>,
    last: Instant,
}
static FOLLOW: Mutex<Option<Follow>> = Mutex::new(None);
/// A quiet agent is still followed for this long (it may only be thinking).
/// Its cursor stays on the page as long (agent_cursor.js).
const FOLLOW_FOR: Duration = Duration::from_secs(120);
/// Where the cursor was last, as a part of the page's width and height: on the
/// next page it is there again.
static CURSOR_AT: Mutex<(f64, f64)> = Mutex::new((0.62, 0.55));
/// The tab and frame (of another site) that has the cursor instead of the page.
static CURSOR_FRAME: Mutex<Option<(u64, usize)>> = Mutex::new(None);

#[derive(Debug, PartialEq)]
enum Along {
    /// Nobody watches this agent.
    No,
    /// Its tab is already in front.
    There,
    /// Its tab comes to the front.
    Go,
    /// You went to another tab yourself, or the agent was quiet for long.
    Over,
}

fn along(f: Option<&Follow>, agent: &str, id: u64, active: Option<u64>) -> Along {
    match f {
        Some(f) if f.agent != agent => Along::No,
        None => Along::No,
        Some(f) if f.last.elapsed() > FOLLOW_FOR => Along::Over,
        _ if active == Some(id) => Along::There,
        Some(f) if f.tab == active => Along::Go,
        Some(_) => Along::Over,
    }
}

/// The agent does something in this tab: if you're watching, you see it.
fn follow<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64) {
    let (active, covered) = browser::with(app, |b| (b.active, b.covered));
    {
        let mut f = FOLLOW.lock().unwrap();
        match along(f.as_ref(), agent, id, active) {
            Along::No => return,
            Along::Over => {
                if let Some(old) = f.take().and_then(|f| f.tab) {
                    drop_later(app, old);
                }
                return;
            }
            // A menu or Ctrl+K is open: that isn't taken from you. The agent's
            // next step tries again.
            Along::Go if covered => return,
            a => {
                if let Some(f) = f.as_mut() {
                    f.tab = Some(id);
                    f.last = Instant::now();
                }
                if a == Along::There {
                    return;
                }
            }
        }
    }
    show_switch(app, agent, id);
    // You may have pressed Stop or another tab meanwhile.
    let still = watched(id) && browser::with(app, |b| b.active == active && !b.covered);
    if still {
        browser::select(app, id);
        if let Some(old) = active {
            drop_later(app, old);
        }
    } else if let Some(f) = FOLLOW.lock().unwrap().as_mut().filter(|f| f.tab == Some(id)) {
        f.tab = active;
    }
}

/// The agent's cursor goes to the tab in Seek's own column or bar and presses it.
fn show_switch<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64) {
    if crate::settings::get().agent_cursor {
        browser::emit_all(app, "agent-goes", json!({ "tab": id, "color": browser::agent_color(agent) }));
        std::thread::sleep(Duration::from_millis(560));
    }
}

/// You are watching an agent, in this tab.
fn watched(id: u64) -> bool {
    FOLLOW.lock().unwrap().as_ref().map_or(false, |f| f.tab == Some(id) && f.last.elapsed() <= FOLLOW_FOR)
}

/// While you watch, the cursor is always there: also when the agent reads,
/// waits or thinks. `doing` None: nothing new, only its name.
fn rest_cursor<R: Runtime>(app: &AppHandle<R>, id: u64, doing: Option<&str>) {
    if !crate::settings::get().agent_cursor || !watched(id) || !browser::with(app, |b| b.on_screen(id)) {
        return;
    }
    if CURSOR_FRAME.lock().unwrap().map_or(false, |(t, _)| t == id) {
        return;
    }
    // Still loading: page_loaded puts it there.
    if tab_info(app, id).map_or(true, |t| t.2) {
        return;
    }
    let Some(wv) = app.get_webview(&tab::label(id)) else { return };
    let Some(agent) = FOLLOW.lock().unwrap().as_ref().map(|f| f.agent.clone()) else { return };
    let (x, y) = *CURSOR_AT.lock().unwrap();
    let js = format!("{CURSOR_JS}.stay(true).rest({x},{y},{},{},{})", js_str(browser::agent_color(&agent)), js_str(&agent), js_str(&small(doing.unwrap_or(""))));
    let _ = crate::webview2::cdp(&wv, "Runtime.evaluate", json!({ "expression": js }).to_string(), Duration::from_secs(2));
}

/// "Reading example.com" -> "reading example.com", to stand after the name.
fn small(doing: &str) -> String {
    let mut c = doing.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

/// A page finished loading: the old page took the cursor with it.
pub fn page_loaded<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if watched(id) {
        CURSOR_FRAME.lock().unwrap().take_if(|(t, _)| *t == id);
        let app = app.clone();
        std::thread::spawn(move || rest_cursor(&app, id, None));
    }
}

const NO_CURSOR_JS: &str = "window.__seekCursor&&window.__seekCursor.gone()";

/// Takes the cursor off a page.
fn drop_cursor<R: Runtime>(app: &AppHandle<R>, id: u64) {
    leave_frame(app, id);
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = crate::webview2::cdp(&wv, "Runtime.evaluate", json!({ "expression": NO_CURSOR_JS }).to_string(), Duration::from_secs(2));
    }
}

/// The same, without waiting for the page.
fn drop_later<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let app = app.clone();
    std::thread::spawn(move || drop_cursor(&app, id));
}

/// The cursor comes back out of a frame: there is only ever one.
fn leave_frame<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let was = CURSOR_FRAME.lock().unwrap().take_if(|(t, _)| *t == id);
    if let (Some((_, frame)), Some(wv)) = (was, app.get_webview(&tab::label(id))) {
        crate::webview2::eval_frames(&wv, id, NO_CURSOR_JS.into(), Some(frame), Duration::from_secs(2));
    }
}

// ---------------------------------------------------------------- tabs and pages

fn tab_info<R: Runtime>(app: &AppHandle<R>, id: u64) -> Option<(String, bool, bool)> {
    browser::with(app, |b| b.get(id).map(|t| (t.url.clone(), t.private, t.loading)))
}

/// The tab to act on: the one named, else the one Claude used last, else the
/// one in front. Never a private tab.
fn target<R: Runtime>(app: &AppHandle<R>, args: &Value) -> Result<u64, String> {
    let last = (*LAST_TAB.lock().unwrap()).filter(|id| tab_info(app, *id).is_some());
    let id = match args["tabId"].as_u64() {
        Some(id) => id,
        None => last.or_else(|| browser::with(app, |b| b.active.filter(|a| b.get(*a).map_or(false, |t| !t.is_start())))).ok_or("No tab is open.")?,
    };
    match tab_info(app, id) {
        None => Err(format!("There's no tab {id}.")),
        Some((_, true, _)) => Err("That's a private tab; Claude can't use it.".into()),
        Some((url, _, _)) if !web_page(&url) => Err("That tab isn't showing a web page (it's a file on this PC or a page of the browser itself); agents can't use it.".into()),
        Some(_) => Ok(id),
    }
}

/// Agents only get pages of the web: never a file on this PC, a page of the
/// browser itself or Seek's own interface. (A tab still opening is about:blank.)
fn web_page(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    l.is_empty() || l == "about:blank" || ((l.starts_with("http://") || l.starts_with("https://")) && !crate::omnibox::is_internal_str(url))
}

// ---------------------------------------------------------------- what an app may do

/// What a call needs: (capability, on which tab or address).
enum Place {
    Tab(u64),
    At(String),
}

fn needs<R: Runtime>(app: &AppHandle<R>, tool: &str, args: &Value) -> Result<Vec<(&'static str, Place)>, String> {
    // Script or page text as an address would act on the page that's there now.
    if matches!(tool, "open_url" | "navigate") {
        let u = args["url"].as_str().unwrap_or("").trim().to_ascii_lowercase();
        let odd = ["javascript:", "data:", "blob:", "file:", "view-source:", "about:", "edge:", "chrome:"].iter().any(|s| u.starts_with(s));
        if odd || !web_page(&crate::omnibox::resolve_now(&u)) || crate::omnibox::is_internal_str(&format!("http://{u}")) {
            return Err("Agents can only open web pages (http or https).".into());
        }
    }
    let there = || crate::permissions::origin_of(&crate::omnibox::resolve_now(args["url"].as_str().unwrap_or(""))).unwrap_or_default();
    Ok(match tool {
        "user_view" => match browser::with(app, |b| b.active.and_then(|id| b.get(id)).filter(|t| !t.private && web_page(&t.url)).map(|t| t.id)) {
            Some(id) => vec![("read", Place::Tab(id))],
            None => vec![],
        },
        "read_page" | "screenshot" | "scroll" => vec![("read", Place::Tab(target(app, args)?))],
        "wait" if args["text"].is_string() => vec![("read", Place::Tab(target(app, args)?))],
        "open_url" | "navigate" => vec![("act", Place::At(there()))],
        "go" | "click" | "type" | "press_key" | "select_tab" | "close_tab" => vec![("act", Place::Tab(target(app, args)?))],
        "upload_file" => vec![("upload", Place::Tab(target(app, args)?))],
        // A routine does its steps under Seek's own name, so the app that
        // starts it needs what those steps need.
        "run_routine" => {
            let Some(r) = crate::routines::find(args["name"].as_str().unwrap_or("")) else { return Ok(vec![]) };
            routine_needs(&r.steps).into_iter().map(|(cap, at)| (cap, Place::At(at))).collect()
        }
        // list_tabs leaves out what the app can't read; run_steps asks per step.
        _ => vec![],
    })
}

fn routine_needs(steps: &[Value]) -> Vec<(&'static str, String)> {
    let mut at = String::new();
    let mut out: Vec<(&'static str, String)> = vec![];
    for s in steps {
        let cap = match s["do"].as_str().unwrap_or("") {
            "navigate" => {
                at = crate::permissions::origin_of(s["url"].as_str().unwrap_or("")).unwrap_or_default();
                "act"
            }
            "upload_file" => "upload",
            _ => "act",
        };
        if !out.iter().any(|o| o.0 == cap && o.1 == at) {
            out.push((cap, at.clone()));
        }
    }
    out
}

/// Goes on only if you let this app do this here. Not decided yet: a card in
/// Seek, and the call waits for it (less than seek-mcp's 60 s).
fn permitted<R: Runtime>(app: &AppHandle<R>, agent: &str, cap: &str, place: &Place) -> Result<(), String> {
    use crate::permissions::{agent_wording, ask_agent, drop_ask, Asked};
    if agent == ROUTINE_AGENT {
        return Ok(());
    }
    let until = Instant::now() + Duration::from_secs(35);
    let mut open: Option<(u64, String)> = None;
    let close = |id: u64| {
        drop_ask(id);
        browser::emit_all(app, "agent-perm-done", json!({ "ids": [id] }));
    };
    loop {
        // Looked up each time: the page may change while the card is open.
        let now = match place {
            Place::Tab(id) => tab_info(app, *id).map(|t| crate::permissions::origin_of(&t.0).unwrap_or_default()),
            Place::At(o) => Some(o.clone()),
        };
        if let Some((id, _)) = open.take_if(|(_, was)| now.as_ref() != Some(was)) {
            close(id);
        }
        let origin = now.ok_or("That tab was closed.")?;
        // No site to ask about: a yes would have counted for every site.
        if origin.is_empty() {
            return Err("That tab has no page yet. Open a web page first.".into());
        }
        let site = format!(" on {}", origin.strip_prefix("https://").unwrap_or(&origin));
        match ask_agent(agent, &origin, cap) {
            Asked::Yes => return Ok(()),
            Asked::No => return Err(format!("The person using Seek doesn't let you {}{site}. Don't try another way around it. They can change this in Seek: Settings \u{203a} Permissions.", agent_wording(cap))),
            Asked::Waiting(id, new) => {
                if STOPPED.load(Ordering::SeqCst) {
                    close(id);
                    return Err("The person using Seek pressed Stop. Don't do anything more in Seek until they say so.".into());
                }
                if new {
                    browser::emit_all(app, "agent-permission", json!({ "id": id, "agent": agent, "color": browser::agent_color(agent), "what": agent_wording(cap), "site": origin.strip_prefix("https://").unwrap_or(&origin) }));
                    for w in app.windows().values() {
                        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
                    }
                }
                open = Some((id, origin));
                if Instant::now() > until {
                    return Err(format!("Seek is asking the user whether you may {}{site}, and they haven't answered yet. The card stays open in Seek: tell them, then make the same call again.", agent_wording(cap)));
                }
                *LAST_CALL.lock().unwrap() = Some(Instant::now());
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// The tab's webview, waiting for it to load. `front`: also put it on screen.
/// Otherwise a tab that isn't on screen runs in the background (unseen) so
/// Claude never takes the page you're looking at.
fn webview<R: Runtime>(app: &AppHandle<R>, id: u64, front: bool) -> Result<tauri::Webview<R>, String> {
    let shown = browser::with(app, |b| b.on_screen(id));
    if front && !(shown && browser::with(app, |b| b.active) == Some(id)) {
        browser::select(app, id);
    } else if !shown {
        browser::run_behind(app, id)?;
    }
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        let wv = app.get_webview(&tab::label(id));
        let loading = tab_info(app, id).map_or(false, |t| t.2);
        if let (Some(wv), false) = (wv.clone(), loading) {
            return Ok(wv);
        }
        if Instant::now() > until {
            return wv.ok_or("The tab didn't open in time.".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn raw_eval<R: Runtime>(wv: &tauri::Webview<R>, js: &str) -> Res {
    let params = json!({ "expression": js, "returnByValue": true, "awaitPromise": true }).to_string();
    let out = crate::webview2::cdp(wv, "Runtime.evaluate", params, Duration::from_secs(20))?;
    let v: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    Ok(v["result"]["value"].clone())
}

/// Waits (up to 10 s) until the page has a real document that has loaded.
fn wait_ready<R: Runtime>(wv: &tauri::Webview<R>) {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        let state = raw_eval(wv, "document.readyState + '|' + location.href").unwrap_or_default();
        let s = state.as_str().unwrap_or("");
        if s.starts_with("complete|") && !s.ends_with("about:blank") {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Runs JavaScript in the page (once it has loaded) and returns its value.
/// `frame`: in that frame (iframe) instead, by its number from read_page.
fn eval_in<R: Runtime>(app: &AppHandle<R>, id: u64, frame: Option<usize>, js: &str) -> Res {
    let wv = webview(app, id, false)?;
    wait_ready(&wv);
    if let Some(f) = frame {
        // Frames run plain scripts (no promises, no thrown errors back), so
        // the script reports its own errors.
        let wrapped = format!("(()=>{{try{{return {{ok:true,v:({js})}}}}catch(e){{return {{ok:false,e:String(e&&e.message||e)}}}}}})()");
        let out = crate::webview2::eval_frames(&wv, id, wrapped, Some(f), Duration::from_secs(10));
        let (_, json) = out.into_iter().next().ok_or(format!("There's no frame {f} on this page any more. Call read_page again."))?;
        let v: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
        return if v["ok"].as_bool() == Some(true) { Ok(v["v"].clone()) } else { Err(v["e"].as_str().unwrap_or("Script error").to_string()) };
    }
    let params = json!({ "expression": js, "returnByValue": true, "awaitPromise": true }).to_string();
    let out = crate::webview2::cdp(&wv, "Runtime.evaluate", params, Duration::from_secs(20))?;
    let v: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if let Some(ex) = v.get("exceptionDetails") {
        return Err(ex["exception"]["description"].as_str().or(ex["text"].as_str()).unwrap_or("Script error").to_string());
    }
    Ok(v["result"]["value"].clone())
}

fn eval<R: Runtime>(app: &AppHandle<R>, id: u64, js: &str) -> Res {
    eval_in(app, id, None, js)
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Every element matching a selector, also inside shadow roots (web components).
const DEEP_JS: &str = r#"((sel) => { const out = []; const walk = (root, d) => { out.push(...root.querySelectorAll(sel)); if (d > 8) return; for (const h of root.querySelectorAll("*")) if (h.shadowRoot) walk(h.shadowRoot, d + 1); }; walk(document, 0); return out; })"#;

/// A ref from read_page: 12 (the page itself) or "f2-12" (element 12 in frame 2).
fn parse_ref(v: &Value) -> Option<(Option<usize>, u64)> {
    if let Some(n) = v.as_u64() {
        return Some((None, n));
    }
    let s = v.as_str()?.trim();
    if let Ok(n) = s.parse::<u64>() {
        return Some((None, n));
    }
    let (f, n) = s.strip_prefix('f')?.split_once('-')?;
    Some((Some(f.parse().ok()?), n.parse().ok()?))
}

/// Finds an element by the ref read_page gave it, a CSS selector, or its
/// text. Returns the frame it's in (None = the page) and the JavaScript.
fn finder(args: &Value) -> Result<(Option<usize>, String), String> {
    if !args["ref"].is_null() {
        let (frame, n) = parse_ref(&args["ref"]).ok_or("ref looks like 12 or \"f2-12\" (from read_page).")?;
        return Ok((frame, format!("(window.__seekRefs||{{}})[{n}]")));
    }
    let frame = args["frame"].as_u64().map(|f| f as usize);
    if let Some(sel) = args["selector"].as_str() {
        return Ok((frame, format!("{DEEP_JS}({})[0]", js_str(sel))));
    }
    if let Some(text) = args["text"].as_str() {
        return Ok((frame, format!(
            "(()=>{{const t={}.toLowerCase();const all={DEEP_JS}('a,button,input[type=submit],input[type=button],[role=button],[role=link],[role=tab],[role=menuitem],[role=option],[role=checkbox],[role=radio],label,summary');const name=e=>(e.innerText||e.value||e.getAttribute('aria-label')||'').trim().toLowerCase();return all.find(e=>name(e)===t)||all.find(e=>name(e).includes(t))}})()",
            js_str(text)
        )));
    }
    Err("Say which element: ref (from read_page), selector or text.".into())
}

const READ_JS: &str = r#"((max, most) => {
  if (!(innerWidth > 1 && innerHeight > 1)) return null;
  const SEL = "a[href],button,input:not([type=hidden]),select,textarea,[role=button],[role=link],[role=tab],[role=menuitem],[role=option],[role=checkbox],[role=radio],[role=switch],[role=combobox],[contenteditable=true],[contenteditable=''],summary";
  const vis = (e) => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== "hidden" && s.display !== "none"; };
  // Passwords, card numbers and one-time codes stay between you and the page.
  const secret = (e) => {
    if (e.type === "password" || e.dataset.seekFill) return true;
    if (/\b(cc-|one-time-code|current-password|new-password)/.test(e.autocomplete || e.getAttribute("autocomplete") || "")) return true;
    const about = [e.name, e.id, e.placeholder, e.getAttribute("aria-label")].join(" ");
    if (/card.?(num|no\b)|cc.?num|\bcv[vc]\d?\b|cvc|cvv|security.?code|\botp\b|one.?time|kartennummer|numero.?carte|pass(word|wort|code)/i.test(about)) return true;
    const d = String(e.value).replace(/[ -]/g, "");
    if (!/^\d{13,19}$/.test(d)) return false;
    let sum = 0;
    [...d].reverse().forEach((c, i) => { let n = +c; if (i % 2 && (n *= 2) > 9) n -= 9; sum += n; });
    return sum % 10 === 0;
  };
  const found = [], extra = [];
  const walk = (root, d) => {
    found.push(...root.querySelectorAll(SEL));
    if (d > 8) return;
    // Frames from this same site can be read from here; other sites' frames
    // are read on their own (read_page's "frames").
    for (const f of root.querySelectorAll("iframe,frame")) {
      let doc = null;
      try { doc = f.contentDocument; } catch (e) {}
      if (doc && doc.body && vis(f)) { walk(doc, d + 1); const t = doc.body.innerText.trim(); if (t) extra.push(t); }
    }
    for (const h of root.querySelectorAll("*")) if (h.shadowRoot) {
      walk(h.shadowRoot, d + 1);
      const t = [...h.shadowRoot.children].map((c) => c.innerText || "").join("\n").trim();
      if (t) extra.push(t);
    }
  };
  walk(document, 0);
  const els = [...new Set(found)].filter(vis).slice(0, most);
  window.__seekRefs = {};
  const elements = els.map((e, i) => {
    window.__seekRefs[i + 1] = e;
    const tag = e.tagName.toLowerCase();
    const o = { ref: i + 1, tag };
    if (e.type && tag === "input") o.type = e.type;
    const role = e.getAttribute("role");
    if (role) o.role = role;
    const lab = e.labels && e.labels[0] ? e.labels[0].innerText : "";
    const label = (e.innerText || e.getAttribute("aria-label") || lab || e.placeholder || e.title || e.name || "").trim().replace(/\s+/g, " ").slice(0, 80);
    if (label) o.label = label;
    if (tag === "a") o.href = e.href;
    if ((tag === "input" || tag === "textarea") && e.value && secret(e)) o.value = "(hidden by Seek)";
    else if ((tag === "input" || tag === "textarea") && e.value) o.value = String(e.value).slice(0, 80);
    if (tag === "input" && (e.type === "checkbox" || e.type === "radio")) o.checked = e.checked;
    if (tag === "select") o.value = e.value;
    if (e.disabled) o.disabled = true;
    return o;
  });
  let text = (document.body ? document.body.innerText : "");
  for (const t of extra) if (!text.includes(t.slice(0, 60))) text += "\n" + t;
  text = text.replace(/\n{3,}/g, "\n\n").trim();
  return { title: document.title, url: location.href, text: text.slice(0, max), truncated: text.length > max, elements };
})"#;

/// Reads a tab's page and its frames (iframes, also other sites' such as a
/// payment box), so Claude sees what you see.
fn read_page<R: Runtime>(app: &AppHandle<R>, id: u64, max: u64) -> Res {
    // A short read also gets a shorter list of elements.
    let most = (max / 40).clamp(40, 250);
    let mut page = eval(app, id, &format!("{READ_JS}({max},{most})"))?;
    let wv = webview(app, id, false)?;
    let mut frames = vec![];
    for (n, json) in crate::webview2::eval_frames(&wv, id, format!("{READ_JS}({},{})", (max / 4).max(500), (most / 2).max(20)), None, Duration::from_secs(5)) {
        let mut v: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
        let has_els = v["elements"].as_array().map_or(false, |a| !a.is_empty());
        let has_text = v["text"].as_str().map_or(false, |t| !t.trim().is_empty());
        if !(has_els || has_text) {
            continue;
        }
        if let Some(list) = v["elements"].as_array_mut() {
            for e in list {
                if let Some(r) = e["ref"].as_u64() {
                    e["ref"] = json!(format!("f{n}-{r}"));
                }
            }
        }
        v["frame"] = json!(n);
        frames.push(v);
        if frames.len() >= 12 {
            break;
        }
    }
    if !frames.is_empty() {
        page["frames"] = json!(frames);
    }
    Ok(page)
}

fn label_of(v: &Value) -> String {
    v.as_str().unwrap_or("").chars().take(40).collect()
}

/// The agent's cursor on the page (setting "Show the agent's cursor").
const CURSOR_JS: &str = include_str!("agent_cursor.js");

/// Moves the agent's cursor to the element `find` points at, with what it's
/// doing beside it. When you can see the tab, it slides there and the action
/// waits for it, so you can follow; otherwise it just appears there.
fn point_at<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64, frame: Option<usize>, find: &str, doing: &str) {
    follow(app, agent, id);
    if !crate::settings::get().agent_cursor {
        return;
    }
    let seen = browser::with(app, |b| b.on_screen(id));
    let stay = watched(id);
    let js = format!(
        "(()=>{{const e={find};if(!e)return false;e.scrollIntoView({{block:'center',behavior:'instant'}});return {CURSOR_JS}.stay({stay}).at(e,{},{},{},{seen})}})()",
        js_str(browser::agent_color(agent)),
        js_str(agent),
        js_str(doing)
    );
    let at = eval_in(app, id, frame, &js).unwrap_or(Value::Null);
    let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) else { return };
    match frame {
        Some(f) if stay => {
            let had = *CURSOR_FRAME.lock().unwrap();
            if had != Some((id, f)) {
                drop_cursor(app, id);
                *CURSOR_FRAME.lock().unwrap() = Some((id, f));
            }
        }
        Some(_) => {}
        None => {
            leave_frame(app, id);
            *CURSOR_AT.lock().unwrap() = (x, y);
        }
    }
    if seen {
        std::thread::sleep(Duration::from_millis(430));
    }
}

/// The agent's cursor somewhere on the page, without an element (scrolling).
fn point_xy<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64, doing: &str) {
    if !crate::settings::get().agent_cursor {
        return;
    }
    let seen = browser::with(app, |b| b.on_screen(id));
    leave_frame(app, id);
    let stay = watched(id);
    let js = format!(
        "{CURSOR_JS}.stay({stay}).to(innerWidth*0.62,innerHeight*0.55,{},{},{},{seen})",
        js_str(browser::agent_color(agent)),
        js_str(agent),
        js_str(doing)
    );
    if eval(app, id, &js).is_ok() {
        *CURSOR_AT.lock().unwrap() = (0.62, 0.55);
    }
}

/// open_url / navigate with read:true: the page comes back too (one call fewer,
/// so one approval prompt fewer in the agent's app).
fn with_read<R: Runtime>(app: &AppHandle<R>, agent: &str, id: u64, args: &Value, out: &mut Value) {
    if args["read"].as_bool() == Some(true) {
        let max = args["maxChars"].as_u64().unwrap_or(20000).clamp(500, 100_000);
        // Asked here, for the page it really ended on.
        out["page"] = permitted(app, agent, "read", &Place::Tab(id)).and_then(|_| read_page(app, id, max)).unwrap_or_else(|e| json!({ "error": e }));
    }
}

/// Selected text on the page, also inside a text box (never a password field).
const SELECTION_JS: &str = "(()=>{let a=document.activeElement;while(a&&a.shadowRoot&&a.shadowRoot.activeElement)a=a.shadowRoot.activeElement;if(a&&(a.tagName==='TEXTAREA'||(a.tagName==='INPUT'&&a.type!=='password'))&&a.selectionEnd>a.selectionStart)return a.value.slice(a.selectionStart,a.selectionEnd).slice(0,8000);return String(getSelection()).slice(0,8000)})()";

// ---------------------------------------------------------------- asking the user

/// Questions an agent asked on a card in Seek (ask_user): id -> answer
/// (null while nobody has answered).
static ASKS: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());
static NEXT_ASK: AtomicU64 = AtomicU64::new(1);

fn ask_user<R: Runtime>(app: &AppHandle<R>, agent: &str, args: &Value) -> Res {
    let secs = args["seconds"].as_f64().unwrap_or(45.0).clamp(5.0, 50.0);
    let id = if let Some(id) = args["askId"].as_u64() {
        if !ASKS.lock().unwrap().iter().any(|(i, _)| *i == id) {
            return Err("There's no open question with that askId (it was answered, or Seek restarted). Ask again.".into());
        }
        id
    } else {
        let question: String = args["question"].as_str().map(str::trim).filter(|q| !q.is_empty()).ok_or("Give a question.")?.chars().take(300).collect();
        let allow_text = args["allowText"].as_bool().unwrap_or(false);
        let mut choices: Vec<String> = args["choices"]
            .as_array()
            .map(|a| a.iter().filter_map(|c| c.as_str()).map(|c| c.trim().chars().take(40).collect::<String>()).filter(|c| !c.is_empty()).take(4).collect())
            .unwrap_or_default();
        if choices.is_empty() && !allow_text {
            choices = vec!["Yes".into(), "No".into()];
        }
        let tab = args["tabId"].as_u64().filter(|t| tab_info(app, *t).map_or(false, |i| !i.1));
        let id = NEXT_ASK.fetch_add(1, Ordering::SeqCst);
        ASKS.lock().unwrap().push((id, Value::Null));
        browser::emit_all(app, "agent-ask", json!({ "id": id, "agent": agent, "color": browser::agent_color(agent), "question": question, "choices": choices, "allowText": allow_text, "tab": tab }));
        // Flash Seek in the taskbar, in case the user is in another app.
        for w in app.windows().values() {
            let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
        }
        id
    };
    let until = Instant::now() + Duration::from_secs_f64(secs);
    loop {
        if STOPPED.load(Ordering::SeqCst) {
            ASKS.lock().unwrap().retain(|(i, _)| *i != id);
            browser::emit_all(app, "agent-ask-done", json!({ "id": id }));
            return Err("The person using Seek pressed Stop. Don't do anything more in Seek until they say so.".into());
        }
        {
            let mut asks = ASKS.lock().unwrap();
            if let Some(pos) = asks.iter().position(|(i, a)| *i == id && !a.is_null()) {
                let (_, answer) = asks.remove(pos);
                return Ok(answer);
            }
        }
        if Instant::now() > until {
            return Ok(json!({ "answered": false, "askId": id, "note": "The user hasn't answered yet; the card is still in Seek. Call ask_user with only this askId to keep waiting, or carry on with something that doesn't need the answer." }));
        }
        // Keeps the "working" card from saying "finished" while waiting.
        *LAST_CALL.lock().unwrap() = Some(Instant::now());
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The ask card's buttons (commands.rs). `answer` None: closed without answering.
pub fn answer_ask<R: Runtime>(app: &AppHandle<R>, id: u64, answer: Option<String>) {
    let value = match answer {
        Some(a) => json!({ "answered": true, "answer": a.chars().take(2000).collect::<String>() }),
        None => json!({ "answered": true, "answer": null, "dismissed": true, "note": "The user closed the card without answering. Don't go ahead with it; ask in the chat instead." }),
    };
    if let Some(a) = ASKS.lock().unwrap().iter_mut().find(|(i, _)| *i == id) {
        a.1 = value;
    }
    browser::emit_all(app, "agent-ask-done", json!({ "id": id }));
}

// ---------------------------------------------------------------- keys

/// (key, code, Windows key code, text it types)
fn key_info(key: &str) -> Option<(String, String, u32, String)> {
    let k = key.trim();
    let named = |key: &str, code: &str, vk: u32, text: &str| Some((key.to_string(), code.to_string(), vk, text.to_string()));
    match k.to_ascii_lowercase().as_str() {
        "enter" | "return" => named("Enter", "Enter", 13, "\r"),
        "escape" | "esc" => named("Escape", "Escape", 27, ""),
        "tab" => named("Tab", "Tab", 9, ""),
        "backspace" => named("Backspace", "Backspace", 8, ""),
        "delete" | "del" => named("Delete", "Delete", 46, ""),
        "space" | " " => named(" ", "Space", 32, " "),
        "arrowup" | "up" => named("ArrowUp", "ArrowUp", 38, ""),
        "arrowdown" | "down" => named("ArrowDown", "ArrowDown", 40, ""),
        "arrowleft" | "left" => named("ArrowLeft", "ArrowLeft", 37, ""),
        "arrowright" | "right" => named("ArrowRight", "ArrowRight", 39, ""),
        "pageup" => named("PageUp", "PageUp", 33, ""),
        "pagedown" => named("PageDown", "PageDown", 34, ""),
        "home" => named("Home", "Home", 36, ""),
        "end" => named("End", "End", 35, ""),
        _ => {
            let mut chars = k.chars();
            let c = chars.next()?;
            if chars.next().is_some() || !c.is_ascii_alphanumeric() {
                return None;
            }
            let up = c.to_ascii_uppercase();
            let code = if c.is_ascii_digit() { format!("Digit{c}") } else { format!("Key{up}") };
            Some((c.to_string(), code, up as u32, c.to_string()))
        }
    }
}

/// The focused element, also inside web components, is a password field.
const IN_PASSWORD_JS: &str = "(()=>{let a=document.activeElement;while(a&&a.shadowRoot&&a.shadowRoot.activeElement)a=a.shadowRoot.activeElement;return !!(a&&a.type==='password')})()";

fn press_key<R: Runtime>(app: &AppHandle<R>, agent: &str, args: &Value) -> Res {
    let id = target(app, args)?;
    let name = args["key"].as_str().ok_or("Give a key, e.g. \"Escape\" or \"Enter\".")?;
    let (key, code, vk, text) = key_info(name).ok_or("key must be Enter, Escape, Tab, Backspace, Delete, Space, an arrow (ArrowUp...), PageUp, PageDown, Home, End, or one letter or digit.")?;
    let mods: Vec<String> = args["modifiers"].as_array().map(|a| a.iter().filter_map(|m| m.as_str().map(|m| m.to_ascii_lowercase())).collect()).unwrap_or_default();
    let has = |m: &str| mods.iter().any(|x| x == m || (m == "ctrl" && x == "control"));
    let bits = if has("alt") { 1 } else { 0 } | if has("ctrl") { 2 } else { 0 } | if has("shift") { 8 } else { 0 };
    let given = !args["ref"].is_null() || args["selector"].is_string() || args["text"].is_string();
    let mut frame = None;
    if given {
        let (f, find) = finder(args)?;
        frame = f;
        point_at(app, agent, id, f, &find, "pressing a key");
        let js = format!("(()=>{{const e={find};if(!e)throw new Error('No such element. Call read_page again for fresh refs.');e.scrollIntoView({{block:'center'}});e.focus&&e.focus();return true}})()");
        eval_in(app, id, f, &js)?;
    }
    // A letter or digit (no Ctrl/Alt) types: never into a password field.
    let types = !text.is_empty() && bits & 3 == 0 && key != "Enter";
    if types && eval_in(app, id, frame, IN_PASSWORD_JS).ok().and_then(|v| v.as_bool()) != Some(false) {
        return Err("Seek does not let agents type into password fields.".into());
    }
    let shown = match (bits, key.as_str()) {
        (0, _) => key.trim().to_string(),
        _ => format!("{}{}{}{}", if bits & 2 != 0 { "Ctrl+" } else { "" }, if bits & 1 != 0 { "Alt+" } else { "" }, if bits & 8 != 0 { "Shift+" } else { "" }, key),
    };
    let shown = if shown.is_empty() { "Space".to_string() } else { shown };
    note(app, agent, id, format!("Pressing {shown}"));
    let wv = webview(app, id, false)?;
    wait_ready(&wv);
    // With Ctrl/Alt held the key types nothing (a shortcut).
    let typed = if bits & 3 == 0 { text.clone() } else { String::new() };
    let down = json!({ "type": if typed.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": bits, "text": typed, "unmodifiedText": typed });
    crate::webview2::cdp(&wv, "Input.dispatchKeyEvent", down.to_string(), Duration::from_secs(5))?;
    let up = json!({ "type": "keyUp", "key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk, "modifiers": bits });
    crate::webview2::cdp(&wv, "Input.dispatchKeyEvent", up.to_string(), Duration::from_secs(5))?;
    std::thread::sleep(Duration::from_millis(if key == "Enter" { 700 } else { 250 }));
    Ok(json!({ "tabId": id, "pressed": shown }))
}

// ---------------------------------------------------------------- recording (saved routines)

/// What the agent did in its current task, as steps that can run again
/// without it (routines.rs). Starts over when a new task starts (the first
/// call after the card said "finished").
static RECORD: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// The tab the last recorded step was in, and the address it was on.
static RECORD_TAB: Mutex<Option<u64>> = Mutex::new(None);
/// Who runs saved routines (their own space and card).
pub const ROUTINE_AGENT: &str = "Routines";
const PATH_JS: &str = include_str!("routine_path.js");

pub fn recorded() -> Vec<Value> {
    RECORD.lock().unwrap().clone()
}
fn clear_record() {
    RECORD.lock().unwrap().clear();
    *RECORD_TAB.lock().unwrap() = None;
}

/// One tool call from an agent. Steps that change things are also written
/// down (refs turned into selectors that work next time).
pub fn call<R: Runtime>(app: &AppHandle<R>, agent: &str, tool: &str, args: &Value) -> Res {
    let recording = agent != ROUTINE_AGENT && matches!(tool, "open_url" | "navigate" | "go" | "click" | "type" | "press_key" | "upload_file" | "scroll" | "wait" | "ask_user");
    if !recording || STOPPED.load(Ordering::SeqCst) {
        return call_inner(app, agent, tool, args);
    }
    let mut step = args.clone();
    let tab = if tool == "open_url" || tool == "ask_user" { None } else { target(app, args).ok() };
    let before_url = tab.and_then(|t| tab_info(app, t)).map(|t| t.0);
    // A ref only means something on this page, now: swap it for a selector.
    if !args["ref"].is_null() {
        if let (Some(t), Ok((frame, find))) = (tab, finder(args)) {
            match eval_in(app, t, frame, &format!("{PATH_JS}({find})")) {
                Ok(Value::String(sel)) if !sel.is_empty() => {
                    step["selector"] = json!(sel);
                    if let Some(f) = frame {
                        step["frame"] = json!(f);
                    }
                }
                _ => {}
            }
            step.as_object_mut().map(|o| o.remove("ref"));
        }
    }
    let out = call_inner(app, agent, tool, args)?;
    let mut rec = RECORD.lock().unwrap();
    if rec.len() >= 200 {
        return Ok(out);
    }
    let Some(o) = step.as_object_mut() else { return Ok(out) };
    o.remove("tabId");
    match tool {
        "open_url" | "navigate" => {
            let url = crate::omnibox::resolve_now(args["url"].as_str().unwrap_or(""));
            rec.push(json!({ "do": "navigate", "url": url }));
            *RECORD_TAB.lock().unwrap() = out["tabId"].as_u64();
            return Ok(out);
        }
        "wait" if !args["text"].is_string() => return Ok(out),
        "ask_user" => {
            // Only a question that got a real answer: next time it asks again
            // and goes on only with the same answer.
            if out["answered"] == true && out["answer"].is_string() {
                rec.push(json!({ "do": "ask_user", "question": args["question"], "choices": args["choices"], "expect": out["answer"] }));
            }
            return Ok(out);
        }
        _ => {}
    }
    // A step in another tab than the last one: go to where that tab was.
    let mut last = RECORD_TAB.lock().unwrap();
    if tab.is_some() && *last != tab {
        if let Some(u) = before_url.filter(|u| u.starts_with("http")) {
            rec.push(json!({ "do": "navigate", "url": u }));
        }
        *last = tab;
    }
    o.insert("do".into(), json!(tool));
    // The button's text too: if its selector is gone next time, the text may still find it.
    if tool == "click" && o.contains_key("selector") {
        if let Some(l) = out["clicked"].as_str().map(str::trim).filter(|l| !l.is_empty() && l.len() < 60 && !l.contains('\n')) {
            o.insert("label".into(), json!(l));
        }
    }
    rec.push(step);
    Ok(out)
}

fn call_inner<R: Runtime>(app: &AppHandle<R>, agent: &str, tool: &str, args: &Value) -> Res {
    if STOPPED.load(Ordering::SeqCst) && tool != "list_tabs" {
        return Err("The person using Seek pressed Stop on what you were doing. Don't do anything more in Seek until they say so (they can press \"Let it continue\" in Seek).".into());
    }
    for (cap, place) in needs(app, tool, args)? {
        permitted(app, agent, cap, &place)?;
    }
    match tool {
        "user_view" => {
            // The tab the user has in front, and what they selected on it.
            let id = browser::with(app, |b| b.active).ok_or("No tab is open.")?;
            let (url, private, _) = tab_info(app, id).ok_or("No tab is open.")?;
            if private {
                return Ok(json!({ "private": true, "note": "The user is in a private tab; Seek doesn't share it." }));
            }
            if !web_page(&url) {
                return Ok(json!({ "note": "The user isn't on a web page right now (a new tab, a file on this PC or a page of the browser itself); Seek doesn't share it." }));
            }
            let title = browser::with(app, |b| b.get(id).map(|t| t.title.clone())).unwrap_or_default();
            let selection = if browser::with(app, |b| b.on_screen(id)) { eval(app, id, SELECTION_JS).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default() } else { String::new() };
            // "This page" from now on: calls with no tabId go here.
            *LAST_TAB.lock().unwrap() = Some(id);
            Ok(json!({ "tabId": id, "title": title, "url": url, "selection": selection, "agentSpace": browser::in_agent_space(app, id) }))
        }
        "ask_user" => ask_user(app, agent, args),
        "save_routine" => {
            let name = args["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).ok_or("Give the routine a name.")?;
            let steps = recorded();
            if steps.is_empty() {
                return Err("Nothing to save yet: a routine is made of the steps you did in Seek in this task (open, click, type...).".into());
            }
            let n = steps.len();
            crate::routines::save(name, args["task"].as_str().unwrap_or(""), steps)?;
            browser::emit_all(app, "routines", json!({}));
            Ok(json!({ "saved": name, "steps": n, "note": "The user can run it again from Ctrl+K (Run routine) or Settings › AI › Agents, without you." }))
        }
        "run_routine" => {
            let name = args["name"].as_str().ok_or("Give the routine's name.")?;
            let r = crate::routines::find(name).ok_or_else(|| format!("There's no routine called \u{201c}{name}\u{201d}. Saved ones: {}.", crate::routines::names().join(", ")))?;
            crate::routines::start(app.clone(), r.id);
            Ok(json!({ "started": r.name, "steps": r.steps.len(), "note": "It runs in Seek's Routines space; the user sees its card and can stop it." }))
        }
        "press_key" => press_key(app, agent, args),
        "list_tabs" => {
            let snap = browser::snapshot(app);
            let who = agent;
            let space_name = |id: u64| snap.spaces.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
            let agent = |id: u64| snap.spaces.iter().any(|s| s.id == id && !s.agent.is_empty());
            let may_read = |url: &str| who == ROUTINE_AGENT || crate::permissions::check_agent(who, &crate::permissions::origin_of(url).unwrap_or_default(), "read") == Some(true);
            let hidden = snap.tabs.iter().filter(|t| !t.private && !t.start && !may_read(&t.url)).count();
            let tabs: Vec<Value> = snap
                .tabs
                .iter()
                .filter(|t| !t.private && !t.start && may_read(&t.url))
                .map(|t| json!({ "tabId": t.id, "title": t.title, "url": t.url, "active": Some(t.id) == snap.active, "pinned": t.pinned, "space": space_name(t.space), "agentSpace": agent(t.space), "state": t.state }))
                .collect();
            let mut out = json!({ "tabs": tabs });
            if hidden > 0 {
                out["note"] = json!(format!("{hidden} more tab(s) aren't listed: the user hasn't let you read those sites. user_view asks them for the page they have in front."));
            }
            Ok(out)
        }
        "open_url" => {
            let url = crate::omnibox::resolve_now(args["url"].as_str().ok_or("Give a url.")?);
            let show = args["show"].as_bool().unwrap_or(false);
            let s = crate::settings::get();
            if s.agents_own_space && !show {
                let space = browser::agent_space(app, agent);
                let id = browser::open_in_space(app, url.clone(), space);
                note(app, agent, id, format!("Opening {}", host_of(&url)));
                let _ = webview(app, id, false);
                let mut out = json!({ "tabId": id, "where": format!("your own space in Seek (\"{agent}\"), in the background: the user isn't shown it unless they choose to watch") });
                with_read(app, agent, id, args, &mut out);
                return Ok(out);
            }
            let bg = args["background"].as_bool().unwrap_or(false);
            let id = browser::open(app, url.clone(), bg, false).ok_or("Nothing to open.")?;
            note(app, agent, id, format!("Opening {}", host_of(&url)));
            let _ = webview(app, id, !bg);
            let mut out = json!({ "tabId": id });
            with_read(app, agent, id, args, &mut out);
            Ok(out)
        }
        "select_tab" => {
            let id = target(app, args)?;
            note(app, agent, id, "Showing a tab".into());
            if browser::with(app, |b| b.active) != Some(id) {
                show_switch(app, agent, id);
            }
            browser::select(app, id);
            Ok(json!({ "tabId": id }))
        }
        "close_tab" => {
            let id = target(app, args)?;
            follow(app, agent, id);
            browser::close(app, id);
            // Watching goes on from the tab you see now.
            let now = browser::with(app, |b| b.active);
            if let Some(f) = FOLLOW.lock().unwrap().as_mut().filter(|f| f.tab == Some(id)) {
                f.tab = now;
            }
            if *LAST_TAB.lock().unwrap() == Some(id) {
                *LAST_TAB.lock().unwrap() = None;
            }
            Ok(json!({ "closed": id }))
        }
        "navigate" => {
            let id = target(app, args)?;
            let url = crate::omnibox::resolve_now(args["url"].as_str().ok_or("Give a url.")?);
            note(app, agent, id, format!("Opening {}", host_of(&url)));
            let wv = webview(app, id, false)?;
            let parsed: tauri::Url = url.parse().map_err(|_| format!("Can't open {url}."))?;
            browser::update_tab(app, id, |t| t.loading = true);
            wv.navigate(parsed).map_err(|e| e.to_string())?;
            std::thread::sleep(Duration::from_millis(400));
            let _ = webview(app, id, false);
            let mut out = json!({ "tabId": id, "url": tab_info(app, id).map(|t| t.0) });
            with_read(app, agent, id, args, &mut out);
            Ok(out)
        }
        "go" => {
            let id = target(app, args)?;
            let to = args["to"].as_str().unwrap_or("");
            let nav = match to {
                "back" => crate::webview2::Nav::Back,
                "forward" => crate::webview2::Nav::Forward,
                "reload" => crate::webview2::Nav::Reload,
                _ => return Err("to must be back, forward or reload.".into()),
            };
            note(app, agent, id, format!("Going {}", if to == "reload" { "again (reload)" } else { to }));
            let wv = webview(app, id, false)?;
            crate::webview2::go(&wv, nav);
            std::thread::sleep(Duration::from_millis(400));
            let _ = webview(app, id, false);
            Ok(json!({ "tabId": id }))
        }
        "read_page" => {
            let id = target(app, args)?;
            note(app, agent, id, format!("Reading {}", tab_info(app, id).map(|t| host_of(&t.0)).unwrap_or_default()));
            let max = args["maxChars"].as_u64().unwrap_or(20000).clamp(500, 100_000);
            Ok(json!({ "tabId": id, "page": read_page(app, id, max)? }))
        }
        "click" => {
            let id = target(app, args)?;
            let (frame, find) = finder(args)?;
            point_at(app, agent, id, frame, &find, "clicking");
            let js = format!("(()=>{{const e={find};if(!e)throw new Error('No such element. Call read_page again for fresh refs.');e.scrollIntoView({{block:'center'}});window.__seekCursor&&window.__seekCursor.click();e.focus&&e.focus();e.click();return (e.innerText||e.value||e.getAttribute('aria-label')||e.tagName).trim().slice(0,80)}})()");
            browser::agent_pressed(id);
            let clicked = eval_in(app, id, frame, &js)?;
            note(app, agent, id, format!("Clicking \u{201c}{}\u{201d}", label_of(&clicked)));
            std::thread::sleep(Duration::from_millis(500));
            Ok(json!({ "tabId": id, "clicked": clicked }))
        }
        "type" => {
            let id = target(app, args)?;
            let (frame, find) = finder(args)?;
            let text = args["text"].as_str().unwrap_or("");
            let submit = args["submit"].as_bool().unwrap_or(false);
            let clear = args["clear"].as_bool().unwrap_or(true);
            let js = format!(
                "(()=>{{const e={find};if(!e)throw new Error('No such element. Call read_page again for fresh refs.');if(e.type==='password')throw new Error('Seek does not let agents type into password fields.');{{const r=e.getBoundingClientRect();if(!(r.width>0&&r.height>0))throw new Error('That field is hidden. Click what opens it first (a search icon, a menu), then type.')}}e.scrollIntoView({{block:'center'}});e.focus();const t={text};if(e.isContentEditable){{if({clear})e.textContent='';document.execCommand('insertText',false,t)}}else if(e.tagName==='SELECT'){{const o=[...e.options].find(o=>o.value===t||o.text.trim().toLowerCase()===t.toLowerCase());if(!o)throw new Error('That list has no option '+t);e.value=o.value;e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}))}}else{{const p=Object.getPrototypeOf(e);const d=Object.getOwnPropertyDescriptor(p,'value');const v=({clear}?'':e.value)+t;d&&d.set?d.set.call(e,v):(e.value=v);e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}))}}if({submit}){{const k={{key:'Enter',code:'Enter',keyCode:13,which:13,bubbles:true}};e.dispatchEvent(new KeyboardEvent('keydown',k));e.dispatchEvent(new KeyboardEvent('keypress',k));e.dispatchEvent(new KeyboardEvent('keyup',k));if(e.form)e.form.requestSubmit?e.form.requestSubmit():e.form.submit()}}return true}})()",
                text = js_str(text)
            );
            note(app, agent, id, format!("Typing on {}", tab_info(app, id).map(|t| host_of(&t.0)).unwrap_or_default()));
            point_at(app, agent, id, frame, &find, "typing");
            if submit {
                browser::agent_pressed(id);
            }
            eval_in(app, id, frame, &js)?;
            if submit {
                std::thread::sleep(Duration::from_millis(800));
            }
            Ok(json!({ "tabId": id, "typed": true }))
        }
        "scroll" => {
            let id = target(app, args)?;
            note(app, agent, id, "Scrolling".into());
            point_xy(app, agent, id, "scrolling");
            let js = match args["direction"].as_str().unwrap_or("down") {
                "up" => "scrollBy(0,-innerHeight*0.8)",
                "top" => "scrollTo(0,0)",
                "bottom" => "scrollTo(0,document.body.scrollHeight)",
                _ => "scrollBy(0,innerHeight*0.8)",
            };
            eval(app, id, &format!("{js},[scrollY,document.body.scrollHeight]"))?;
            Ok(json!({ "tabId": id }))
        }
        "wait" => {
            // For text to show up on the page (up to `seconds`, default 10), or just a pause.
            let id = target(app, args)?;
            let secs = args["seconds"].as_f64().unwrap_or(if args["text"].is_string() { 10.0 } else { 1.0 }).clamp(0.1, 30.0);
            let until = Instant::now() + Duration::from_secs_f64(secs);
            let Some(text) = args["text"].as_str() else {
                std::thread::sleep(Duration::from_secs_f64(secs));
                return Ok(json!({ "tabId": id }));
            };
            note(app, agent, id, "Waiting for the page".into());
            let js = format!("(document.body?document.body.innerText:'').toLowerCase().includes({}.toLowerCase())", js_str(text));
            loop {
                if eval(app, id, &js).ok().and_then(|v| v.as_bool()) == Some(true) {
                    return Ok(json!({ "tabId": id, "found": true }));
                }
                if Instant::now() > until {
                    return Ok(json!({ "tabId": id, "found": false }));
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        }
        "run_steps" => {
            // Several steps in one go: fewer round trips, so Claude is faster.
            let steps = args["steps"].as_array().ok_or("Give steps: a list like [{\"do\":\"type\",\"ref\":3,\"text\":\"hi\"},{\"do\":\"click\",\"text\":\"Send\"}].")?;
            if steps.len() > 30 {
                return Err("At most 30 steps at a time.".into());
            }
            let mut tab = target(app, args).ok();
            let mut results = vec![];
            for (i, step) in steps.iter().enumerate() {
                let what = step["do"].as_str().unwrap_or("");
                if !matches!(what, "navigate" | "go" | "read_page" | "click" | "type" | "press_key" | "upload_file" | "scroll" | "wait") {
                    return Ok(json!({ "done": i, "results": results, "error": format!("Step {}: \"do\" must be navigate, go, read_page, click, type, press_key, upload_file, scroll or wait.", i + 1) }));
                }
                let mut a = step.clone();
                if a["tabId"].is_null() {
                    if let Some(t) = tab {
                        a["tabId"] = json!(t);
                    }
                }
                match call(app, agent, what, &a) {
                    Ok(r) => {
                        tab = r["tabId"].as_u64().or(tab);
                        results.push(json!({ "do": what, "result": r }));
                    }
                    Err(e) => return Ok(json!({ "done": i, "results": results, "error": format!("Step {} ({what}) failed: {e}", i + 1) })),
                }
            }
            Ok(json!({ "done": steps.len(), "results": results }))
        }
        "upload_file" => {
            let id = target(app, args)?;
            let mut paths: Vec<String> = args["paths"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect()).unwrap_or_default();
            if let Some(p) = args["path"].as_str() {
                paths.insert(0, p.to_string());
            }
            let files = crate::upload::allowed_files(&paths, &crate::settings::get().upload_folders)?;
            let given = !args["ref"].is_null() || args["selector"].is_string() || args["text"].is_string();
            let find = if given {
                let (frame, find) = finder(args)?;
                if frame.is_some() {
                    return Err("upload_file works on the page and its same-site frames, not on a frame by number. Leave out ref/selector to use the page's file box.".into());
                }
                Some(find)
            } else {
                None
            };
            let names: Vec<String> = files.iter().map(|f| std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
            note(app, agent, id, format!("Adding {} on {}", if names.len() == 1 { format!("\u{201c}{}\u{201d}", names[0]) } else { format!("{} files", names.len()) }, tab_info(app, id).map(|t| host_of(&t.0)).unwrap_or_default()));
            if let Some(f) = &find {
                point_at(app, agent, id, None, f, "uploading");
            }
            let wv = webview(app, id, false)?;
            wait_ready(&wv);
            let out = crate::upload::set_files(&wv, find.as_deref(), &files)?;
            std::thread::sleep(Duration::from_millis(300));
            Ok(json!({ "tabId": id, "uploaded": out }))
        }
        "screenshot" => {
            let id = target(app, args)?;
            note(app, agent, id, "Looking at the page".into());
            let wv = webview(app, id, false)?;
            wait_ready(&wv);
            // The agent's own cursor stays out of its screenshot.
            let _ = raw_eval(&wv, "window.__seekCursor&&window.__seekCursor.hide()");
            std::thread::sleep(Duration::from_millis(300));
            let out = crate::webview2::cdp(&wv, "Page.captureScreenshot", json!({ "format": "jpeg", "quality": 70 }).to_string(), Duration::from_secs(15));
            let _ = raw_eval(&wv, "window.__seekCursor&&window.__seekCursor.show()");
            let out = out?;
            let v: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
            Ok(json!({ "tabId": id, "mimeType": "image/jpeg", "data": v["data"] }))
        }
        _ => Err(format!("Unknown tool {tool}.")),
    }
}

/// Copies seek-mcp.exe to Seek's own folder, where it can stay put (rebuilding
/// or updating Seek won't fight a copy an agent is running), and returns it.
pub fn mcp_exe() -> Result<std::path::PathBuf, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let src = here.with_file_name(crate::os::exe("seek-mcp"));
    let dst = crate::store::path(&crate::os::exe("seek-mcp"));
    if src.exists() {
        if std::fs::copy(&src, &dst).is_err() && !dst.exists() {
            return Err("Couldn't copy seek-mcp.".into());
        }
    } else if !dst.exists() {
        return Err("seek-mcp is missing next to Seek.".into());
    }
    Ok(dst)
}

/// Puts seek-mcp.exe where it can stay put (rebuilding Seek won't fight a
/// running copy) and tells the Claude desktop app about it.
pub fn connect_claude_app() -> Result<String, String> {
    // A test copy of Seek (SEEK_DATA_DIR) must not point the real Claude app at itself.
    if crate::bench::data_dir().is_some() {
        return Err("This is a test copy of Seek (SEEK_DATA_DIR), so it leaves the Claude app's settings alone.".into());
    }
    let dst = mcp_exe()?;
    let appdata = crate::os::config().ok_or("No settings folder.")?;
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let mut configs = vec![appdata.join("Claude")];
    // The Microsoft Store version of Claude keeps its real settings in
    // %LOCALAPPDATA%\Claude-Data\claude_<id>, and a copy in its package cache.
    if let Some(local) = local {
        if let Ok(dir) = std::fs::read_dir(local.join("Claude-Data")) {
            for e in dir.flatten() {
                if e.file_name().to_string_lossy().starts_with("claude_") {
                    configs.push(e.path());
                }
            }
        }
        if let Ok(dir) = std::fs::read_dir(local.join("Packages")) {
            for e in dir.flatten() {
                if e.file_name().to_string_lossy().starts_with("Claude_") {
                    configs.push(e.path().join("LocalCache").join("Roaming").join("Claude"));
                }
            }
        }
    }
    let mut written = vec![];
    let mut problem = None;
    for dir in configs {
        if !dir.exists() {
            continue;
        }
        let file = dir.join("claude_desktop_config.json");
        // Settings Seek can't read are left as they are, not replaced.
        match crate::agents::add_to_json(file.clone(), "mcpServers", json!({ "command": dst.to_string_lossy() })) {
            Ok(()) => written.push(file.to_string_lossy().to_string()),
            Err(e) => problem = Some(e),
        }
    }
    if let (true, Some(e)) = (written.is_empty(), problem) {
        return Err(e);
    }
    if written.is_empty() {
        return Err("The Claude desktop app doesn't seem to be installed.".into());
    }
    Ok(dst.to_string_lossy().to_string())
}

/// Is the Claude desktop app installed for this user?
pub fn claude_app_installed() -> bool {
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let roaming = crate::os::config();
    roaming.map_or(false, |a| a.join("Claude").exists()) || local.map_or(false, |l| l.join("Claude-Data").exists() || l.join("AnthropicClaude").exists())
}

/// Is seek-mcp registered with the Claude desktop app?
pub fn claude_app_connected() -> bool {
    let has = |file: std::path::PathBuf| {
        std::fs::read(file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .map_or(false, |v| v["mcpServers"]["seek"].is_object())
    };
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) {
        if let Ok(dir) = std::fs::read_dir(local.join("Claude-Data")) {
            let store: Vec<_> = dir.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("claude_")).collect();
            if !store.is_empty() {
                return store.iter().any(|e| has(e.path().join("claude_desktop_config.json")));
            }
        }
    }
    crate::os::config().map_or(false, |a| has(a.join("Claude").join("claude_desktop_config.json")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watching_goes_along_until_you_leave() {
        let f = |tab| Follow { agent: "Claude".into(), tab, last: Instant::now() };
        assert_eq!(along(None, "Claude", 2, Some(1)), Along::No);
        assert_eq!(along(Some(&f(Some(1))), "Codex", 2, Some(1)), Along::No);
        assert_eq!(along(Some(&f(Some(1))), "Claude", 1, Some(1)), Along::There);
        assert_eq!(along(Some(&f(Some(1))), "Claude", 2, Some(1)), Along::Go);
        // You picked tab 7 yourself.
        assert_eq!(along(Some(&f(Some(1))), "Claude", 2, Some(7)), Along::Over);
        // It showed the tab itself (open_url with show).
        assert_eq!(along(Some(&f(Some(1))), "Claude", 2, Some(2)), Along::There);
        // The last tab was closed.
        assert_eq!(along(Some(&f(None)), "Claude", 2, None), Along::Go);
        if let Some(long_ago) = Instant::now().checked_sub(FOLLOW_FOR + Duration::from_secs(1)) {
            let old = Follow { last: long_ago, ..f(Some(1)) };
            assert_eq!(along(Some(&old), "Claude", 2, Some(1)), Along::Over);
        }
        assert_eq!(small("Reading example.com"), "reading example.com");
    }

    #[test]
    fn agents_only_get_web_pages() {
        for u in ["https://example.com/", "http://localhost:3000/", "about:blank", ""] {
            assert!(web_page(u), "{u}");
        }
        for u in ["file:///C:/Users/", "FILE:///C:/", "view-source:https://bank.com/", "edge://settings", "http://tauri.localhost/index.html", "chrome-extension://x/y.html", "seek://start"] {
            assert!(!web_page(u), "{u}");
        }
    }

    #[test]
    fn heads_are_bounded() {
        let ok = b"POST /call HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n{}";
        let mut r = BufReader::new(&ok[..]);
        assert_eq!(read_head(&mut r).unwrap()[1], "Host: 127.0.0.1:1");
        let mut rest = String::new();
        r.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "{}");
        assert!(read_head(&mut BufReader::new(&vec![b'a'; 100_000][..])).is_none());
        assert!(read_head(&mut BufReader::new(&b"POST /call HTTP/1.1\r\n"[..])).is_none());
    }
}

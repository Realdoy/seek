// Letting Claude control Seek (Settings › Claude › "Let Claude control Seek").
//
// Off unless turned on. When on, Seek listens on 127.0.0.1 only, on a random
// port, and writes the port and a random token to control.json in its own
// folder. Every request must carry that token, name 127.0.0.1 as its Host and
// come with no Origin header, so web pages (even ones in Seek) can't use it.
// The seek-mcp program reads control.json and passes Claude's tool calls here.
// Private tabs are never listed or touched, and passwords and cards are not
// reachable from here at all.

use crate::browser;
use crate::tab;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

const FILE: &str = "control.json";
static RUNNING: AtomicBool = AtomicBool::new(false);
static PORT: AtomicU16 = AtomicU16::new(0);
static TOKEN: Mutex<String> = Mutex::new(String::new());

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
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut out = String::new();
    for i in 0..4u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i ^ std::process::id() as u64);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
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
            let app = app.clone();
            std::thread::spawn(move || {
                let _ = handle(&app, stream);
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

fn handle<R: Runtime>(app: &AppHandle<R>, stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let request_line = line.trim().to_string();
    let (mut host, mut origin, mut auth, mut len) = (String::new(), false, String::new(), 0usize);
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line == "\r\n" || line == "\n" {
            break;
        }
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
    let args = req["args"].clone();
    match call(app, &tool, &args) {
        Ok(v) => respond(&stream, "200 OK", &json!({ "ok": true, "result": v })),
        Err(e) => respond(&stream, "200 OK", &json!({ "ok": false, "error": e })),
    }
}

type Res = Result<Value, String>;

fn tab_info<R: Runtime>(app: &AppHandle<R>, id: u64) -> Option<(String, bool, bool)> {
    browser::with(app, |b| b.get(id).map(|t| (t.url.clone(), t.private, t.loading)))
}

/// The tab to act on: the one named, or the one in front. Never a private tab.
fn target<R: Runtime>(app: &AppHandle<R>, args: &Value) -> Result<u64, String> {
    let id = match args["tabId"].as_u64() {
        Some(id) => id,
        None => browser::with(app, |b| b.active).ok_or("No tab is open.")?,
    };
    match tab_info(app, id) {
        None => Err(format!("There's no tab {id}.")),
        Some((_, true, _)) => Err("That's a private tab; Claude can't use it.".into()),
        Some(_) => Ok(id),
    }
}

/// The tab's webview, waking it (and waiting for it to load) if needed.
fn webview<R: Runtime>(app: &AppHandle<R>, id: u64, front: bool) -> Result<tauri::Webview<R>, String> {
    let active = browser::with(app, |b| b.active);
    if front && active != Some(id) || app.get_webview(&tab::label(id)).is_none() {
        browser::select(app, id);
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
fn eval<R: Runtime>(app: &AppHandle<R>, id: u64, js: &str) -> Res {
    let wv = webview(app, id, false)?;
    wait_ready(&wv);
    let params = json!({ "expression": js, "returnByValue": true, "awaitPromise": true }).to_string();
    let out = crate::webview2::cdp(&wv, "Runtime.evaluate", params, Duration::from_secs(20))?;
    let v: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if let Some(ex) = v.get("exceptionDetails") {
        return Err(ex["exception"]["description"].as_str().or(ex["text"].as_str()).unwrap_or("Script error").to_string());
    }
    Ok(v["result"]["value"].clone())
}

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Finds an element by the ref read_page gave it, a CSS selector, or its text.
fn finder(args: &Value) -> Result<String, String> {
    if let Some(r) = args["ref"].as_u64() {
        return Ok(format!("document.querySelector('[data-seek-ref=\"{r}\"]')"));
    }
    if let Some(sel) = args["selector"].as_str() {
        return Ok(format!("document.querySelector({})", js_str(sel)));
    }
    if let Some(text) = args["text"].as_str() {
        return Ok(format!(
            "(()=>{{const t={}.toLowerCase();const all=[...document.querySelectorAll('a,button,input[type=submit],input[type=button],[role=button],[role=link],[role=tab],[role=menuitem],label,summary')];return all.find(e=>(e.innerText||e.value||e.getAttribute('aria-label')||'').trim().toLowerCase()===t)||all.find(e=>(e.innerText||e.value||e.getAttribute('aria-label')||'').toLowerCase().includes(t))}})()",
            js_str(text)
        ));
    }
    Err("Say which element: ref (from read_page), selector or text.".into())
}

const READ_JS: &str = r#"((max) => {
  const vis = (e) => { const r = e.getBoundingClientRect(); const s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== "hidden" && s.display !== "none"; };
  document.querySelectorAll("[data-seek-ref]").forEach((e) => e.removeAttribute("data-seek-ref"));
  const els = [...document.querySelectorAll("a[href],button,input:not([type=hidden]),select,textarea,[role=button],[role=link],[role=tab],[role=menuitem],[contenteditable=true],summary")].filter(vis).slice(0, 200);
  const elements = els.map((e, i) => {
    e.setAttribute("data-seek-ref", String(i + 1));
    const tag = e.tagName.toLowerCase();
    const o = { ref: i + 1, tag };
    if (e.type && tag === "input") o.type = e.type;
    const label = (e.innerText || e.getAttribute("aria-label") || e.placeholder || e.title || e.name || "").trim().replace(/\s+/g, " ").slice(0, 80);
    if (label) o.label = label;
    if (tag === "a") o.href = e.href;
    if ((tag === "input" || tag === "textarea") && e.type !== "password" && e.value) o.value = String(e.value).slice(0, 80);
    if (tag === "select") o.value = e.value;
    return o;
  });
  const text = (document.body ? document.body.innerText : "").replace(/\n{3,}/g, "\n\n").trim();
  return { title: document.title, url: location.href, text: text.slice(0, max), truncated: text.length > max, elements };
})"#;

fn call<R: Runtime>(app: &AppHandle<R>, tool: &str, args: &Value) -> Res {
    match tool {
        "list_tabs" => {
            let snap = browser::snapshot(app);
            let space_name = |id: u64| snap.spaces.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
            let tabs: Vec<Value> = snap
                .tabs
                .iter()
                .filter(|t| !t.private)
                .map(|t| json!({ "tabId": t.id, "title": t.title, "url": t.url, "active": Some(t.id) == snap.active, "pinned": t.pinned, "space": space_name(t.space), "state": t.state }))
                .collect();
            Ok(json!({ "tabs": tabs }))
        }
        "open_url" => {
            let url = args["url"].as_str().ok_or("Give a url.")?;
            let bg = args["background"].as_bool().unwrap_or(false);
            let id = browser::open(app, crate::omnibox::resolve_now(url), bg, false).ok_or("Nothing to open.")?;
            if !bg {
                let _ = webview(app, id, true);
            }
            Ok(json!({ "tabId": id }))
        }
        "select_tab" => {
            let id = target(app, args)?;
            browser::select(app, id);
            Ok(json!({ "tabId": id }))
        }
        "close_tab" => {
            let id = target(app, args)?;
            browser::close(app, id);
            Ok(json!({ "closed": id }))
        }
        "navigate" => {
            let id = target(app, args)?;
            let url = args["url"].as_str().ok_or("Give a url.")?;
            browser::select(app, id);
            browser::navigate(app, url);
            std::thread::sleep(Duration::from_millis(400));
            let _ = webview(app, id, true);
            Ok(json!({ "tabId": id, "url": tab_info(app, id).map(|t| t.0) }))
        }
        "go" => {
            let id = target(app, args)?;
            let nav = match args["to"].as_str().unwrap_or("") {
                "back" => crate::webview2::Nav::Back,
                "forward" => crate::webview2::Nav::Forward,
                "reload" => crate::webview2::Nav::Reload,
                _ => return Err("to must be back, forward or reload.".into()),
            };
            let wv = webview(app, id, false)?;
            crate::webview2::go(&wv, nav);
            std::thread::sleep(Duration::from_millis(400));
            let _ = webview(app, id, false);
            Ok(json!({ "tabId": id }))
        }
        "read_page" => {
            let id = target(app, args)?;
            let max = args["maxChars"].as_u64().unwrap_or(20000).clamp(500, 100_000);
            let v = eval(app, id, &format!("{READ_JS}({max})"))?;
            Ok(json!({ "tabId": id, "page": v }))
        }
        "click" => {
            let id = target(app, args)?;
            let find = finder(args)?;
            let js = format!("(()=>{{const e={find};if(!e)throw new Error('No such element. Call read_page again for fresh refs.');e.scrollIntoView({{block:'center'}});e.focus&&e.focus();e.click();return (e.innerText||e.value||e.tagName).trim().slice(0,80)}})()");
            let clicked = eval(app, id, &js)?;
            std::thread::sleep(Duration::from_millis(500));
            Ok(json!({ "tabId": id, "clicked": clicked }))
        }
        "type" => {
            let id = target(app, args)?;
            let find = finder(args)?;
            let text = args["text"].as_str().unwrap_or("");
            let submit = args["submit"].as_bool().unwrap_or(false);
            let clear = args["clear"].as_bool().unwrap_or(true);
            let js = format!(
                "(()=>{{const e={find};if(!e)throw new Error('No such element. Call read_page again for fresh refs.');if(e.type==='password')throw new Error('Seek does not let Claude type into password fields.');e.scrollIntoView({{block:'center'}});e.focus();const t={text};if(e.isContentEditable){{if({clear})e.textContent='';document.execCommand('insertText',false,t)}}else{{const p=Object.getPrototypeOf(e);const d=Object.getOwnPropertyDescriptor(p,'value');const v=({clear}?'':e.value)+t;d&&d.set?d.set.call(e,v):(e.value=v);e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}))}}if({submit}){{const k={{key:'Enter',code:'Enter',keyCode:13,which:13,bubbles:true}};e.dispatchEvent(new KeyboardEvent('keydown',k));e.dispatchEvent(new KeyboardEvent('keypress',k));e.dispatchEvent(new KeyboardEvent('keyup',k));if(e.form)e.form.requestSubmit?e.form.requestSubmit():e.form.submit()}}return true}})()",
                text = js_str(text)
            );
            eval(app, id, &js)?;
            if submit {
                std::thread::sleep(Duration::from_millis(800));
            }
            Ok(json!({ "tabId": id, "typed": true }))
        }
        "scroll" => {
            let id = target(app, args)?;
            let js = match args["direction"].as_str().unwrap_or("down") {
                "up" => "scrollBy(0,-innerHeight*0.8)",
                "top" => "scrollTo(0,0)",
                "bottom" => "scrollTo(0,document.body.scrollHeight)",
                _ => "scrollBy(0,innerHeight*0.8)",
            };
            eval(app, id, &format!("{js};[scrollY,document.body.scrollHeight]"))?;
            Ok(json!({ "tabId": id }))
        }
        "screenshot" => {
            let id = target(app, args)?;
            let wv = webview(app, id, true)?;
            wait_ready(&wv);
            std::thread::sleep(Duration::from_millis(300));
            let out = crate::webview2::cdp(&wv, "Page.captureScreenshot", json!({ "format": "jpeg", "quality": 70 }).to_string(), Duration::from_secs(15))?;
            let v: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
            Ok(json!({ "tabId": id, "mimeType": "image/jpeg", "data": v["data"] }))
        }
        _ => Err(format!("Unknown tool {tool}.")),
    }
}

/// Puts seek-mcp.exe where it can stay put (rebuilding Seek won't fight a
/// running copy) and tells the Claude desktop app about it.
pub fn connect_claude_app() -> Result<String, String> {
    let here = std::env::current_exe().map_err(|e| e.to_string())?;
    let src = here.with_file_name("seek-mcp.exe");
    let dst = crate::store::path("seek-mcp.exe");
    if src.exists() {
        if std::fs::copy(&src, &dst).is_err() && !dst.exists() {
            return Err("Couldn't copy seek-mcp.exe.".into());
        }
    } else if !dst.exists() {
        return Err("seek-mcp.exe is missing next to seek.exe.".into());
    }
    let appdata = std::env::var_os("APPDATA").ok_or("No APPDATA folder.")?;
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let mut configs = vec![std::path::PathBuf::from(&appdata).join("Claude")];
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
    for dir in configs {
        if !dir.exists() {
            continue;
        }
        let file = dir.join("claude_desktop_config.json");
        let mut v: Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));
        if !v.is_object() {
            continue;
        }
        if !v["mcpServers"].is_object() {
            v["mcpServers"] = json!({});
        }
        v["mcpServers"]["seek"] = json!({ "command": dst.to_string_lossy() });
        if let Ok(text) = serde_json::to_vec_pretty(&v) {
            if std::fs::write(&file, text).is_ok() {
                written.push(file.to_string_lossy().to_string());
            }
        }
    }
    if written.is_empty() {
        return Err("The Claude desktop app doesn't seem to be installed.".into());
    }
    Ok(dst.to_string_lossy().to_string())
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
    std::env::var_os("APPDATA").map_or(false, |a| has(std::path::PathBuf::from(a).join("Claude").join("claude_desktop_config.json")))
}

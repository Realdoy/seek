// seek-mcp: lets Claude see and use Seek's tabs.
//
// A tiny MCP server over stdio (one JSON message per line). The Claude app
// starts it; it passes each tool call to Seek's control endpoint, whose port
// and token Seek writes to %APPDATA%\app.seek.browser\control.json while
// Settings › Claude › "Let Claude control Seek" is on.

use serde_json::{json, Value};
use std::io::{BufRead, Write};

const OFF: &str = "Seek isn't open, or agents aren't allowed to use it. In Seek: Settings › AI agents › turn on \"Let AI agents use Seek\".";

fn tools() -> Value {
    let tab = json!({ "type": "integer", "description": "Tab id from list_tabs or open_url. Leave out for the tab you used last (or the one in front)." });
    let target = json!({
        "ref": { "type": ["integer", "string"], "description": "Element ref from read_page: 12 on the page itself, or \"f2-12\" inside frame 2" },
        "selector": { "type": "string", "description": "CSS selector (also looks inside shadow DOM)" },
        "text": { "type": "string", "description": "Visible text of a button or link" },
        "frame": { "type": "integer", "description": "With selector or text: look in this frame (number from read_page) instead of the page" },
        "tabId": tab,
    });
    let mut type_props = target.clone();
    type_props["text"] = json!({ "type": "string", "description": "What to type" });
    type_props["submit"] = json!({ "type": "boolean", "description": "Press Enter / send the form afterwards" });
    type_props["clear"] = json!({ "type": "boolean", "description": "Clear the field first (default true)" });
    let mut up_props = target.clone();
    up_props["selector"] = json!({ "type": "string", "description": "CSS selector of the file box, or of the upload button or drop area around it (also looks inside shadow DOM). Leave out ref and selector to use the page's file box that takes these files." });
    up_props["text"] = json!({ "type": "string", "description": "Visible text of the upload button/label the file box belongs to" });
    up_props.as_object_mut().unwrap().remove("frame");
    up_props["path"] = json!({ "type": "string", "description": "Full path of one file on this PC, e.g. C:\\Users\\me\\Videos\\clip.mp4" });
    up_props["paths"] = json!({ "type": "array", "items": { "type": "string" }, "description": "Several files at once (the file box must take several)" });
    let mut key_props = target.clone();
    key_props["key"] = json!({ "type": "string", "description": "Enter, Escape, Tab, Backspace, Delete, Space, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, PageUp, PageDown, Home, End, or one letter/digit" });
    key_props["modifiers"] = json!({ "type": "array", "items": { "type": "string", "enum": ["ctrl", "shift", "alt"] }, "description": "Keys held down with it, e.g. [\"ctrl\"] with \"a\"" });
    key_props["text"] = json!({ "type": "string", "description": "Visible text of the element to focus first (optional)" });
    let list = json!([
        { "name": "user_view", "description": "What the user is looking at in Seek right now: the tab in front (id, title, address) and any text they have selected on it. Use this when the user says \"this page\", \"this article\", \"what I selected\" and so on. Private tabs are never shown.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "ask_user", "description": "Ask the user something on a card inside Seek, with buttons (and optionally a text box), and wait for the answer. Use it before anything that buys, sends, posts, publishes or deletes; when you need them to sign in, solve a CAPTCHA or check something on a page (give tabId so the card can show that tab, and a choice like \"Done\"); or when you're unsure which option they want. Waits up to `seconds` (default 45). If they haven't answered yet, you get answered:false and an askId: call ask_user again with only that askId to keep waiting.",
          "inputSchema": { "type": "object", "properties": {
            "question": { "type": "string", "description": "Short question, e.g. \"Publish the video now?\"" },
            "choices": { "type": "array", "items": { "type": "string" }, "description": "Up to 4 button labels, first is the main one (default [\"Yes\", \"No\"])" },
            "allowText": { "type": "boolean", "description": "Also show a text box so they can type an answer" },
            "tabId": tab,
            "seconds": { "type": "number", "description": "How long to wait this time (5-50, default 45)" },
            "askId": { "type": "integer", "description": "Keep waiting for an earlier question" } } } },
        { "name": "list_tabs", "description": "List the tabs open in Seek (the user's browser): id, title, address, which one is in front, and their space. Private tabs are never shown.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "open_url", "description": "Open an address or a search in a new Seek tab. By default it opens in Claude's own space in Seek and loads in the background, so the user keeps their own page; they can choose to watch. Use the returned tabId for the next steps.",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string", "description": "Address or words to search" }, "show": { "type": "boolean", "description": "Open it in front of the user instead (only when they asked to see it)" }, "background": { "type": "boolean", "description": "With show off in settings: open without switching to it" }, "read": { "type": "boolean", "description": "Also return the page as read_page would (saves a call)" } }, "required": ["url"] } },
        { "name": "select_tab", "description": "Bring a tab to the front.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "close_tab", "description": "Close a tab.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "navigate", "description": "Go to an address in a tab (the front one if no tabId).",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string" }, "tabId": tab, "read": { "type": "boolean", "description": "Also return the page as read_page would (saves a call)" } }, "required": ["url"] } },
        { "name": "go", "description": "Back, forward or reload in a tab.",
          "inputSchema": { "type": "object", "properties": { "to": { "type": "string", "enum": ["back", "forward", "reload"] }, "tabId": tab }, "required": ["to"] } },
        { "name": "read_page", "description": "Read a tab's page: title, address, visible text, and a list of links, buttons and fields with refs to use in click and type. Also reads shadow DOM and frames (iframes such as payment boxes, listed under `frames` with refs like \"f2-5\").",
          "inputSchema": { "type": "object", "properties": { "tabId": tab, "currentPage": { "type": "boolean", "description": "Read the user’s current page and selection together. Only when the user asks about this page. Omit tabId." }, "maxChars": { "type": "integer", "description": "Most text to return (default 20000)" } } } },
        { "name": "click", "description": "Click a link or button, by ref from read_page, CSS selector, or its text.",
          "inputSchema": { "type": "object", "properties": target } },
        { "name": "type", "description": "Type into a field (never password fields), or pick an option in a dropdown list, by ref, selector or label text.",
          "inputSchema": { "type": "object", "properties": type_props, "required": ["text"] } },
        { "name": "upload_file", "description": "Put files from this PC into a page's file upload box (<input type=file>) without the Open dialog, like choosing them by hand: the page gets its usual change event. Works on hidden file boxes and ones inside web components (YouTube Studio, TikTok Studio). If the page has no file box yet, click its Upload / Select files button first. Only files in folders the user allowed in Seek (Settings › AI agents) can be used. This only chooses the files: it doesn't press Publish or Send.",
          "inputSchema": { "type": "object", "properties": up_props } },
        { "name": "press_key", "description": "Press a key on the page like a real keyboard: Escape to close a dialog or menu, Enter, Tab, arrow keys to move in a list, or a shortcut such as ctrl+a. Optionally focus an element first (ref, selector or text). Never types into password fields.",
          "inputSchema": { "type": "object", "properties": key_props, "required": ["key"] } },
        { "name": "scroll", "description": "Scroll a page.",
          "inputSchema": { "type": "object", "properties": { "direction": { "type": "string", "enum": ["down", "up", "top", "bottom"] }, "tabId": tab } } },
        { "name": "wait", "description": "Wait for some text to show up on the page (up to `seconds`, default 10), or just pause.",
          "inputSchema": { "type": "object", "properties": { "text": { "type": "string" }, "seconds": { "type": "number" }, "tabId": tab } } },
        { "name": "run_steps", "description": "Do several steps in one call (faster, and only one approval): navigate, go, read_page, click, type, press_key, upload_file, scroll, wait. Each step is an object with \"do\" and that tool's arguments, e.g. [{\"do\":\"type\",\"ref\":3,\"text\":\"socks\",\"submit\":true},{\"do\":\"wait\",\"text\":\"results\"},{\"do\":\"read_page\"}]. Stops at the first step that fails and says which.",
          "inputSchema": { "type": "object", "properties": { "steps": { "type": "array", "items": { "type": "object" } }, "tabId": tab }, "required": ["steps"] } },
        { "name": "save_routine", "description": "Save the steps you did in Seek during this task (open, click, type, press_key, upload_file, the answers the user gave to ask_user...) as a routine the user can run again with one click, without you. Use it when the user asks to keep or repeat what you did. A routine with the same name is replaced.",
          "inputSchema": { "type": "object", "properties": { "name": { "type": "string", "description": "Short name, e.g. \"Upload episode to YouTube\"" }, "task": { "type": "string", "description": "One line on what it's for" } }, "required": ["name"] } },
        { "name": "run_routine", "description": "Start one of the user's saved routines in Seek (it runs by itself in Seek's Routines space; the user sees its card).",
          "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] } },
        { "name": "screenshot", "description": "See what a tab looks like. Works for tabs in the background too, without showing them to the user.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab } } }
    ]);
    annotate(list)
}

/// MCP tool annotations: a title, and whether a tool only looks (readOnlyHint)
/// or can change things on a site (destructiveHint). Agent apps use them to
/// sort tools into "read-only" and "can change things", so the reading ones can
/// be allowed once for good (Claude's "Always allow", Codex's "writes" mode).
fn annotate(mut list: Value) -> Value {
    for t in list.as_array_mut().unwrap() {
        let name = t["name"].as_str().unwrap_or("").to_string();
        // (title, read only, destructive, idempotent)
        let (title, ro, destructive, idem) = match name.as_str() {
            "user_view" => ("See the user's page", true, false, true),
            "ask_user" => ("Ask the user in Seek", true, false, false),
            "list_tabs" => ("List Seek tabs", true, false, true),
            "read_page" => ("Read a page", true, false, true),
            "screenshot" => ("Screenshot a tab", true, false, true),
            "wait" => ("Wait for a page", true, false, true),
            "scroll" => ("Scroll a page", true, false, false),
            "open_url" => ("Open a page", false, false, false),
            "select_tab" => ("Show a tab", false, false, true),
            "navigate" => ("Go to an address", false, false, false),
            "go" => ("Back, forward or reload", false, false, false),
            "close_tab" => ("Close a tab", false, true, true),
            "click" => ("Click", false, true, false),
            "type" => ("Type into a field", false, true, false),
            "press_key" => ("Press a key", false, true, false),
            "upload_file" => ("Choose files to upload", false, true, true),
            "run_steps" => ("Do several steps", false, true, false),
            "save_routine" => ("Save as a routine", false, false, true),
            "run_routine" => ("Run a saved routine", false, true, false),
            _ => ("", false, true, false),
        };
        t["annotations"] = json!({
            "title": title,
            "readOnlyHint": ro,
            "destructiveHint": destructive,
            "idempotentHint": idem,
            "openWorldHint": !matches!(name.as_str(), "user_view" | "ask_user" | "list_tabs" | "select_tab" | "close_tab" | "save_routine"),
        });
        t["title"] = json!(title);
    }
    list
}

fn control() -> Option<(u16, String)> {
    // The copy in a profile's own folder (…\profiles\<id>\seek-mcp.exe) only ever
    // talks to that profile: while it's closed, not to another one instead.
    let own = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf()));
    let own = own.filter(|d| d.parent().and_then(|p| p.file_name()).map_or(false, |n| n == "profiles"));
    let dir = match own {
        Some(d) => d,
        None => std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("app.seek.browser"),
    };
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join("control.json")).ok()?).ok()?;
    Some((v["port"].as_u64()? as u16, v["token"].as_str()?.to_string()))
}

fn call_seek(agent: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let (port, token) = control().ok_or(OFF)?;
    let body = json!({ "tool": tool, "args": args, "agent": agent }).to_string();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .into();
    let mut res = agent
        .post(&format!("http://127.0.0.1:{port}/call"))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(body)
        .map_err(|_| OFF.to_string())?;
    let text = res.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if v["ok"].as_bool() == Some(true) {
        Ok(v["result"].clone())
    } else {
        Err(v["error"].as_str().unwrap_or("Seek said no.").to_string())
    }
}

// Resolve the foreground tab once. Never fall back to another tab on error.
fn read_current(args: &Value, mut call: impl FnMut(&str, &Value) -> Result<Value, String>) -> Result<Value, String> {
    if !args["tabId"].is_null() {
        return Err("Choose currentPage or tabId, not both.".into());
    }
    let view = call("user_view", &json!({}))?;
    if view["private"] == true { return Ok(view); }
    let id = view["tabId"].as_u64().ok_or("No visible tab.")?;
    let mut params = json!({ "tabId": id });
    if let Some(size) = args["maxChars"].as_u64() { params["maxChars"] = json!(size); }
    let mut page = call("read_page", &params)?;
    if page.is_object() { page["selection"] = view["selection"].clone(); }
    Ok(page)
}

#[test]
fn current_page_respects_privacy_and_target() {
    let args = json!({"currentPage": true, "maxChars": 600});
    let private = read_current(&args, |name, _| {
        assert_eq!(name, "user_view");
        Ok(json!({"private": true}))
    }).unwrap();
    assert_eq!(private["private"], true);
    assert!(read_current(&json!({"tabId": 2}), |_, _| unreachable!()).is_err());
    let result = read_current(&args, |name, params| {
        if name == "user_view" { return Ok(json!({"tabId": 7, "selection": "abc"})); }
        assert_eq!(name, "read_page");
        assert_eq!(params, &json!({"tabId": 7, "maxChars": 600}));
        Ok(json!({"text": "page"}))
    }).unwrap();
    assert_eq!(result, json!({"text":"page","selection":"abc"}));
}

fn tool_result(agent: &str, tool: &str, args: &Value) -> Value {
    let result = if tool == "read_page" && args["currentPage"] == true {
        read_current(args, |name, params| call_seek(agent, name, params))
    } else {
        call_seek(agent, tool, args)
    };
    match result {
        Ok(r) if tool == "screenshot" => json!({ "content": [
            { "type": "image", "data": r["data"], "mimeType": r["mimeType"] },
            { "type": "text", "text": format!("Screenshot of tab {}", r["tabId"]) }
        ] }),
        Ok(r) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default() }] }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

/// Plain base64 (for saving screenshots from the command line).
fn unbase64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let (mut out, mut buf, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0u32);
    for v in s.bytes().filter_map(val) {
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}

const USAGE: &str = "Seek from the command line, for AI agents in a terminal (and people).

  seek-mcp tools                      list the tools and what they take
  seek-mcp call <tool> [json-args]    run one tool; prints its JSON answer
  seek-mcp call screenshot '{\"tabId\":3}' --out page.jpg
  seek-mcp call run_steps '{\"steps\":[{\"do\":\"click\",\"text\":\"Next\"},{\"do\":\"read_page\"}]}'
  Add --as <name> to say who's working (shown in Seek's card). json-args can also come on stdin.
  With no arguments it's an MCP server over stdio (what AI apps start).";

/// The command-line mode: `seek-mcp call <tool> [json]`. Exit code 1 on error.
fn cli(args: Vec<String>) -> i32 {
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let agent = flag("--as").unwrap_or_else(|| "terminal".into());
    let out_file = flag("--out");
    let plain: Vec<&String> = {
        let mut v = vec![];
        let mut skip = false;
        for a in &args[1..] {
            if skip { skip = false; continue; }
            if a == "--as" || a == "--out" { skip = true; continue; }
            v.push(a);
        }
        v
    };
    match plain.first().map(|s| s.as_str()) {
        Some("tools") => {
            println!("{}", serde_json::to_string_pretty(&tools()).unwrap_or_default());
            0
        }
        Some("call") => {
            let Some(tool) = plain.get(1) else { eprintln!("{USAGE}"); return 2 };
            let raw = match plain.get(2) {
                Some(j) => j.to_string(),
                None if !std::io::IsTerminal::is_terminal(&std::io::stdin()) => std::io::read_to_string(std::io::stdin()).unwrap_or_default(),
                None => "{}".into(),
            };
            let tool_args: Value = if raw.trim().is_empty() { json!({}) } else {
                match serde_json::from_str(&raw) {
                    Ok(v) => v,
                    Err(e) => { eprintln!("The arguments aren't valid JSON: {e}"); return 2; }
                }
            };
            match call_seek(&agent, tool, &tool_args) {
                Ok(mut r) => {
                    if tool.as_str() == "screenshot" {
                        let data = r["data"].as_str().unwrap_or("").to_string();
                        let file = out_file.unwrap_or_else(|| format!("seek-tab-{}.jpg", r["tabId"]));
                        if let Err(e) = std::fs::write(&file, unbase64(&data)) {
                            eprintln!("Couldn't save {file}: {e}");
                            return 1;
                        }
                        r = json!({ "tabId": r["tabId"], "saved": file });
                    }
                    println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
                    0
                }
                Err(e) => { eprintln!("{e}"); 1 }
            }
        }
        _ => { eprintln!("{USAGE}"); 2 }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        std::process::exit(cli(args));
    }
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    // Which app is using Seek (Claude, Codex, Cursor...), so Seek can say who's working.
    let mut agent = String::new();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue }; // a notification
        let method = msg["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => {
                agent = msg["params"]["clientInfo"]["name"].as_str().unwrap_or("").chars().take(60).collect();
                Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "seek", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Seek is the user's web browser on this PC, signed in where the user is. You work beside them: pages you open go to your own space in Seek and run in the background, so they keep their own page; a card in Seek says what you're doing, and they can watch, take over or stop you.\n- \"This page\" / \"what I selected\" means user_view for selection alone, or read_page with currentPage:true for the page and selection in one call. Reuse a task tab with navigate instead of opening a new tab for each step.\n- list_tabs shows what's open; read_page reads a tab (open_url and navigate take read:true to save a call); click, type and press_key act; run_steps does several steps in one call. Prefer run_steps and read:true: fewer calls is faster and means fewer approval prompts for the user.\n- Before anything that buys, sends, posts, publishes or deletes, use ask_user (a card inside Seek) unless the user already told you to go ahead. Also use ask_user when you need them to sign in, solve a CAPTCHA or pick between options, with tabId so they can see the page.\n- If the user wants to repeat what you did later, save_routine saves your steps as a one-click routine.\n- If Seek says the user pressed Stop, stop and ask them in the chat."
            }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let mut args = msg["params"]["arguments"].clone();
                if args.is_null() {
                    args = json!({});
                }
                Ok(tool_result(&agent, name, &args))
            }
            _ => Err(json!({ "code": -32601, "message": format!("Unknown method {method}") })),
        };
        let reply = match result {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
        };
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
    }
}

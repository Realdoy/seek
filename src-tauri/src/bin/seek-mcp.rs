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
    json!([
        { "name": "list_tabs", "description": "List the tabs open in Seek (the user's browser): id, title, address, which one is in front, and their space. Private tabs are never shown.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "open_url", "description": "Open an address or a search in a new Seek tab. By default it opens in Claude's own space in Seek and loads in the background, so the user keeps their own page; they can choose to watch. Use the returned tabId for the next steps.",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string", "description": "Address or words to search" }, "show": { "type": "boolean", "description": "Open it in front of the user instead (only when they asked to see it)" }, "background": { "type": "boolean", "description": "With show off in settings: open without switching to it" } }, "required": ["url"] } },
        { "name": "select_tab", "description": "Bring a tab to the front.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "close_tab", "description": "Close a tab.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "navigate", "description": "Go to an address in a tab (the front one if no tabId).",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string" }, "tabId": tab }, "required": ["url"] } },
        { "name": "go", "description": "Back, forward or reload in a tab.",
          "inputSchema": { "type": "object", "properties": { "to": { "type": "string", "enum": ["back", "forward", "reload"] }, "tabId": tab }, "required": ["to"] } },
        { "name": "read_page", "description": "Read a tab's page: title, address, visible text, and a list of links, buttons and fields with refs to use in click and type. Also reads shadow DOM and frames (iframes such as payment boxes, listed under `frames` with refs like \"f2-5\").",
          "inputSchema": { "type": "object", "properties": { "tabId": tab, "maxChars": { "type": "integer", "description": "Most text to return (default 20000)" } } } },
        { "name": "click", "description": "Click a link or button, by ref from read_page, CSS selector, or its text.",
          "inputSchema": { "type": "object", "properties": target } },
        { "name": "type", "description": "Type into a field (never password fields), or pick an option in a dropdown list, by ref, selector or label text.",
          "inputSchema": { "type": "object", "properties": type_props, "required": ["text"] } },
        { "name": "upload_file", "description": "Put files from this PC into a page's file upload box (<input type=file>) without the Open dialog, like choosing them by hand: the page gets its usual change event. Works on hidden file boxes and ones inside web components (YouTube Studio, TikTok Studio). If the page has no file box yet, click its Upload / Select files button first. Only files in folders the user allowed in Seek (Settings › AI agents) can be used. This only chooses the files: it doesn't press Publish or Send.",
          "inputSchema": { "type": "object", "properties": up_props } },
        { "name": "scroll", "description": "Scroll a page.",
          "inputSchema": { "type": "object", "properties": { "direction": { "type": "string", "enum": ["down", "up", "top", "bottom"] }, "tabId": tab } } },
        { "name": "wait", "description": "Wait for some text to show up on the page (up to `seconds`, default 10), or just pause.",
          "inputSchema": { "type": "object", "properties": { "text": { "type": "string" }, "seconds": { "type": "number" }, "tabId": tab } } },
        { "name": "run_steps", "description": "Do several steps in one call (faster than one call each): navigate, go, read_page, click, type, upload_file, scroll, wait. Each step is an object with \"do\" and that tool's arguments, e.g. [{\"do\":\"type\",\"ref\":3,\"text\":\"socks\",\"submit\":true},{\"do\":\"wait\",\"text\":\"results\"},{\"do\":\"read_page\"}]. Stops at the first step that fails and says which.",
          "inputSchema": { "type": "object", "properties": { "steps": { "type": "array", "items": { "type": "object" } }, "tabId": tab }, "required": ["steps"] } },
        { "name": "screenshot", "description": "See what a tab looks like. Works for tabs in the background too, without showing them to the user.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab } } }
    ])
}

fn control() -> Option<(u16, String)> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("app.seek.browser");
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

fn tool_result(agent: &str, tool: &str, args: &Value) -> Value {
    match call_seek(agent, tool, args) {
        Ok(r) if tool == "screenshot" => json!({ "content": [
            { "type": "image", "data": r["data"], "mimeType": r["mimeType"] },
            { "type": "text", "text": format!("Screenshot of tab {}", r["tabId"]) }
        ] }),
        Ok(r) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&r).unwrap_or_default() }] }),
        Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
    }
}

fn main() {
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
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "seek", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Seek is the user's web browser on this PC, signed in where the user is. Pages you open go to your own space in Seek and run in the background, so the user keeps working; they see a card saying what you're doing and can watch, take over or stop you. Use list_tabs to see what's open, read_page to read a tab, click/type to act, and run_steps to do several steps at once. Ask before submitting forms that buy, send or delete things. If Seek says the user pressed Stop, stop and ask them."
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

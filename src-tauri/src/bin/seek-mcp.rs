// seek-mcp: lets Claude see and use Seek's tabs.
//
// A tiny MCP server over stdio (one JSON message per line). The Claude app
// starts it; it passes each tool call to Seek's control endpoint, whose port
// and token Seek writes to %APPDATA%\app.seek.browser\control.json while
// Settings › Claude › "Let Claude control Seek" is on.

use serde_json::{json, Value};
use std::io::{BufRead, Write};

const OFF: &str = "Seek isn't open, or Claude control is off. In Seek: Settings › Claude › turn on \"Let Claude control Seek\".";

fn tools() -> Value {
    let tab = json!({ "type": "integer", "description": "Tab id from list_tabs. Leave out for the tab in front." });
    let target = json!({
        "ref": { "type": "integer", "description": "Element number from read_page" },
        "selector": { "type": "string", "description": "CSS selector" },
        "text": { "type": "string", "description": "Visible text of a button or link" },
        "tabId": tab,
    });
    let mut type_props = target.clone();
    type_props["text"] = json!({ "type": "string", "description": "What to type" });
    type_props["submit"] = json!({ "type": "boolean", "description": "Press Enter / send the form afterwards" });
    type_props["clear"] = json!({ "type": "boolean", "description": "Clear the field first (default true)" });
    json!([
        { "name": "list_tabs", "description": "List the tabs open in Seek (the user's browser): id, title, address, which one is in front, and their space. Private tabs are never shown.",
          "inputSchema": { "type": "object", "properties": {} } },
        { "name": "open_url", "description": "Open an address or a search in a new Seek tab.",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string", "description": "Address or words to search" }, "background": { "type": "boolean", "description": "Open without switching to it" } }, "required": ["url"] } },
        { "name": "select_tab", "description": "Bring a tab to the front.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "close_tab", "description": "Close a tab.",
          "inputSchema": { "type": "object", "properties": { "tabId": tab }, "required": ["tabId"] } },
        { "name": "navigate", "description": "Go to an address in a tab (the front one if no tabId).",
          "inputSchema": { "type": "object", "properties": { "url": { "type": "string" }, "tabId": tab }, "required": ["url"] } },
        { "name": "go", "description": "Back, forward or reload in a tab.",
          "inputSchema": { "type": "object", "properties": { "to": { "type": "string", "enum": ["back", "forward", "reload"] }, "tabId": tab }, "required": ["to"] } },
        { "name": "read_page", "description": "Read a tab's page: title, address, visible text, and a numbered list of links, buttons and fields (use the numbers as `ref` for click and type).",
          "inputSchema": { "type": "object", "properties": { "tabId": tab, "maxChars": { "type": "integer", "description": "Most text to return (default 20000)" } } } },
        { "name": "click", "description": "Click a link or button, by ref from read_page, CSS selector, or its text.",
          "inputSchema": { "type": "object", "properties": target } },
        { "name": "type", "description": "Type into a field (never password fields), by ref, selector or label text.",
          "inputSchema": { "type": "object", "properties": type_props, "required": ["text"] } },
        { "name": "scroll", "description": "Scroll a page.",
          "inputSchema": { "type": "object", "properties": { "direction": { "type": "string", "enum": ["down", "up", "top", "bottom"] }, "tabId": tab } } },
        { "name": "screenshot", "description": "See what a tab looks like (brings it to the front).",
          "inputSchema": { "type": "object", "properties": { "tabId": tab } } }
    ])
}

fn control() -> Option<(u16, String)> {
    let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("app.seek.browser");
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join("control.json")).ok()?).ok()?;
    Some((v["port"].as_u64()? as u16, v["token"].as_str()?.to_string()))
}

fn call_seek(tool: &str, args: &Value) -> Result<Value, String> {
    let (port, token) = control().ok_or(OFF)?;
    let body = json!({ "tool": tool, "args": args }).to_string();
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

fn tool_result(tool: &str, args: &Value) -> Value {
    match call_seek(tool, args) {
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
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let Some(id) = msg.get("id").cloned() else { continue }; // a notification
        let method = msg["method"].as_str().unwrap_or("");
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "seek", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Seek is the user's web browser on this PC. Use list_tabs to see what's open, read_page to read a tab, and click/type to act on it. Ask before submitting forms that buy, send or delete things."
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": tools() })),
            "tools/call" => {
                let name = msg["params"]["name"].as_str().unwrap_or("");
                let mut args = msg["params"]["arguments"].clone();
                if args.is_null() {
                    args = json!({});
                }
                Ok(tool_result(name, &args))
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

// Connecting AI agents to Seek (Settings › AI agents). Every agent gets the
// same small plugin, seek-mcp.exe (an MCP server: the standard way AI apps add
// tools), written into that agent's own settings file. Seek only adds or
// replaces its own "seek" entry and leaves everything else in the file alone.

use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    pub id: &'static str,
    pub name: &'static str,
    /// Its settings folder exists (the app is installed for this user).
    pub installed: bool,
    pub connected: bool,
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

fn read_json(file: &PathBuf) -> Option<Value> {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Claude Code keeps its own MCP servers ("user" scope) in ~/.claude.json.
fn claude_code_file() -> Option<PathBuf> {
    Some(home()?.join(".claude.json"))
}
/// Codex: ~/.codex/config.toml (CODEX_HOME if set).
fn codex_file() -> Option<PathBuf> {
    let dir = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(home()?.join(".codex")))?;
    Some(dir.join("config.toml"))
}
/// Cursor: ~/.cursor/mcp.json.
fn cursor_file() -> Option<PathBuf> {
    Some(home()?.join(".cursor").join("mcp.json"))
}

fn json_has_seek(file: Option<PathBuf>) -> bool {
    file.and_then(|f| read_json(&f)).map_or(false, |v| v["mcpServers"]["seek"].is_object())
}

const CODEX_TABLE: &str = "[mcp_servers.seek]";

fn codex_has_seek() -> bool {
    codex_file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(false, |t| t.lines().any(|l| l.trim() == CODEX_TABLE))
}

pub fn status() -> Vec<AgentStatus> {
    let exists = |f: Option<PathBuf>| f.map_or(false, |f| f.exists());
    let parent_exists = |f: Option<PathBuf>| f.and_then(|f| f.parent().map(|p| p.exists())).unwrap_or(false);
    vec![
        AgentStatus { id: "claude-app", name: "Claude app", installed: crate::control::claude_app_installed(), connected: crate::control::claude_app_connected() },
        AgentStatus { id: "claude-code", name: "Claude Code", installed: exists(claude_code_file()), connected: json_has_seek(claude_code_file()) },
        AgentStatus { id: "codex", name: "Codex", installed: parent_exists(codex_file()), connected: codex_has_seek() },
        AgentStatus { id: "cursor", name: "Cursor", installed: parent_exists(cursor_file()), connected: json_has_seek(cursor_file()) },
    ]
}

/// Adds Seek to a JSON settings file's "mcpServers" (Claude Code, Cursor).
fn add_to_json(file: PathBuf, entry: Value) -> Result<(), String> {
    let mut v = if file.exists() {
        read_json(&file).ok_or("Its settings file isn't valid JSON, so Seek left it alone.")?
    } else {
        json!({})
    };
    if !v.is_object() {
        return Err("Its settings file looks unusual, so Seek left it alone.".into());
    }
    if !v["mcpServers"].is_object() {
        v["mcpServers"] = json!({});
    }
    v["mcpServers"]["seek"] = entry;
    if file.exists() {
        let _ = std::fs::copy(&file, file.with_extension("json.before-seek.bak"));
    }
    let text = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    std::fs::write(&file, text).map_err(|e| e.to_string())
}

/// Adds (or replaces) Seek's table in Codex's config.toml, by plain text so
/// the rest of the file (comments too) stays exactly as it was.
fn add_to_codex(file: PathBuf, exe: &str) -> Result<(), String> {
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    // Drop an earlier Seek table: from its header to the next table header.
    let mut kept = vec![];
    let mut skipping = false;
    for line in old.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            skipping = t == CODEX_TABLE || t.starts_with("[mcp_servers.seek.");
        }
        if !skipping {
            kept.push(line);
        }
    }
    let mut text = kept.join("\n");
    while text.ends_with('\n') {
        text.pop();
    }
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    // A TOML literal string ('...') keeps Windows backslashes as they are.
    text.push_str(&format!("{CODEX_TABLE}\ncommand = '{exe}'\n"));
    if file.exists() {
        let _ = std::fs::copy(&file, file.with_extension("toml.before-seek.bak"));
    }
    std::fs::write(&file, text).map_err(|e| e.to_string())
}

/// Connects one agent. Returns what to tell the person.
pub fn connect(id: &str) -> Result<String, String> {
    if id == "claude-app" {
        crate::control::connect_claude_app()?;
        return Ok("Done. Quit the Claude app fully (tray icon › Quit) and open it again.".into());
    }
    let exe = crate::control::mcp_exe()?;
    let exe_s = exe.to_string_lossy().to_string();
    match id {
        "claude-code" => {
            let f = claude_code_file().ok_or("No user folder.")?;
            if !f.exists() {
                return Err("Claude Code doesn't seem to be installed for this user.".into());
            }
            add_to_json(f, json!({ "type": "stdio", "command": exe_s, "args": [] }))?;
            Ok("Done. Start a new Claude Code session; /mcp lists Seek.".into())
        }
        "codex" => {
            let f = codex_file().ok_or("No user folder.")?;
            if !f.parent().map_or(false, |p| p.exists()) {
                return Err("Codex doesn't seem to be installed for this user.".into());
            }
            add_to_codex(f, &exe_s)?;
            Ok("Done. Start Codex again; /mcp lists Seek.".into())
        }
        "cursor" => {
            let f = cursor_file().ok_or("No user folder.")?;
            if !f.parent().map_or(false, |p| p.exists()) {
                return Err("Cursor doesn't seem to be installed for this user.".into());
            }
            add_to_json(f, json!({ "command": exe_s }))?;
            Ok("Done. Restart Cursor; Seek shows under Settings › MCP.".into())
        }
        _ => Err("Unknown agent.".into()),
    }
}

/// For any other agent: what to put in its settings.
pub fn manual() -> Result<Value, String> {
    let exe = crate::control::mcp_exe()?.to_string_lossy().to_string();
    Ok(json!({ "command": exe, "json": serde_json::to_string_pretty(&json!({ "mcpServers": { "seek": { "command": exe } } })).unwrap_or_default() }))
}

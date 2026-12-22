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
    /// How its "allow this step?" questions work with Seek, in plain words.
    pub asks: String,
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}
fn roaming() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

fn read_json(file: &PathBuf) -> Option<Value> {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok())
}

/// Claude Code keeps its own MCP servers ("user" scope) in ~/.claude.json.
fn claude_code_file() -> Option<PathBuf> {
    if let Some(dir) = custom_claude_dir() {
        return Some(dir.join(".claude.json"));
    }
    Some(home()?.join(".claude.json"))
}
fn custom_claude_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).filter(|dir| dir.is_absolute())
}
/// ...and its permission rules in ~/.claude/settings.json.
fn claude_code_settings() -> Option<PathBuf> {
    Some(custom_claude_dir().or_else(|| home().map(|h| h.join(".claude")))?.join("settings.json"))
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
/// Gemini CLI: ~/.gemini/settings.json.
fn gemini_file() -> Option<PathBuf> {
    Some(home()?.join(".gemini").join("settings.json"))
}
/// Windsurf: ~/.codeium/windsurf/mcp_config.json.
fn windsurf_file() -> Option<PathBuf> {
    Some(home()?.join(".codeium").join("windsurf").join("mcp_config.json"))
}
/// VS Code (GitHub Copilot's agent mode): %APPDATA%\Code\User\mcp.json, under "servers".
fn vscode_file() -> Option<PathBuf> {
    Some(roaming()?.join("Code").join("User").join("mcp.json"))
}
/// LM Studio (local models): ~/.lmstudio/mcp.json.
fn lmstudio_file() -> Option<PathBuf> {
    Some(home()?.join(".lmstudio").join("mcp.json"))
}

fn json_has_seek(file: Option<PathBuf>, key: &str) -> bool {
    file.and_then(|f| read_json(&f)).map_or(false, |v| v[key]["seek"].is_object())
}

const CODEX_TABLE: &str = "[mcp_servers.seek]";

fn codex_has_seek() -> bool {
    codex_file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(false, |t| t.lines().any(|l| is_header(l, CODEX_TABLE)))
}

/// Claude Code's rule that allows every Seek tool without asking.
const CLAUDE_CODE_RULE: &str = "mcp__seek";

fn claude_code_allows_seek() -> bool {
    claude_code_settings().and_then(|f| read_json(&f)).map_or(false, |v| v["permissions"]["allow"].as_array().map_or(false, |a| a.iter().any(|r| r == CLAUDE_CODE_RULE)))
}

fn auto() -> bool {
    crate::settings::get().agents_auto_approve
}

pub fn status() -> Vec<AgentStatus> {
    let exists = |f: Option<PathBuf>| f.map_or(false, |f| f.exists());
    let parent_exists = |f: Option<PathBuf>| f.and_then(|f| f.parent().map(|p| p.exists())).unwrap_or(false);
    let set_by_seek = |on: bool| if on { "Doesn't ask before each step (Seek set that up).".to_string() } else { "Asks before each step. Connect again with \u{201c}Agents don't ask before each step\u{201d} on to change that.".to_string() };
    let codex_auto = codex_file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(false, |t| {
        let mut inside = false;
        t.lines().any(|l| {
            let l = l.trim();
            if l.starts_with('[') {
                inside = is_header(l, CODEX_TABLE);
            }
            inside && l.replace(' ', "") == "default_tools_approval_mode=\"approve\""
        })
    });
    let gemini_trust = gemini_file().and_then(|f| read_json(&f)).map_or(false, |v| v["mcpServers"]["seek"]["trust"] == true);
    vec![
        AgentStatus { id: "claude-app", name: "Claude app", installed: crate::control::claude_app_installed(), connected: crate::control::claude_app_connected(),
            asks: "In Claude › Settings › Connectors › Seek, set routine tools to Always allow. Claude controls approvals per tool and can still check sensitive actions.".into() },
        AgentStatus { id: "claude-code", name: "Claude Code", installed: exists(claude_code_file()), connected: json_has_seek(claude_code_file(), "mcpServers"), asks: set_by_seek(claude_code_allows_seek()) },
        AgentStatus { id: "codex", name: "Codex (OpenAI)", installed: parent_exists(codex_file()), connected: codex_has_seek(), asks: set_by_seek(codex_auto) },
        AgentStatus { id: "gemini", name: "Gemini CLI (Google)", installed: parent_exists(gemini_file()), connected: json_has_seek(gemini_file(), "mcpServers"), asks: set_by_seek(gemini_trust) },
        AgentStatus { id: "cursor", name: "Cursor", installed: parent_exists(cursor_file()), connected: json_has_seek(cursor_file(), "mcpServers"),
            asks: "Cursor decides this itself: turn on auto-run in Cursor › Settings › Agents, or allow Seek's tools when it asks.".into() },
        AgentStatus { id: "vscode", name: "VS Code (Copilot)", installed: parent_exists(vscode_file()), connected: json_has_seek(vscode_file(), "servers"),
            asks: "VS Code decides this itself: when it asks, pick \u{201c}Always allow\u{201d} in the Continue button's menu.".into() },
        AgentStatus { id: "windsurf", name: "Windsurf", installed: parent_exists(windsurf_file()), connected: json_has_seek(windsurf_file(), "mcpServers"),
            asks: "Windsurf decides this itself (its auto-execution setting).".into() },
        AgentStatus { id: "lmstudio", name: "LM Studio", installed: parent_exists(lmstudio_file()), connected: json_has_seek(lmstudio_file(), "mcpServers"),
            asks: "LM Studio decides this itself: tick \u{201c}Always allow\u{201d} when it asks.".into() },
    ]
}

/// The name each app has when it works in Seek (see control::agent_name).
fn works_as(id: &str) -> &'static str {
    match id {
        "claude-app" => "Claude",
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        "gemini" => "Gemini",
        "cursor" => "Cursor",
        "vscode" => "Copilot",
        "windsurf" => "Windsurf",
        _ => "",
    }
}

/// Apps connected before Seek kept permissions: they go on without new
/// questions. Not in an extra profile, where nobody has said yes yet.
pub fn connected_names() -> Vec<&'static str> {
    if crate::profiles::extra().is_some() {
        return vec![];
    }
    status().into_iter().filter(|a| a.connected).map(|a| works_as(a.id)).filter(|n| !n.is_empty()).collect()
}

/// Adds Seek to a JSON settings file under `key` ("mcpServers", or "servers" for VS Code).
pub(crate) fn add_to_json(file: PathBuf, key: &str, entry: Value) -> Result<(), String> {
    edit_json(file, |v| {
        if !v[key].is_object() {
            v[key] = json!({});
        }
        v[key]["seek"] = entry;
    })
}

/// Changes a JSON settings file in place, after a backup; leaves alone files
/// that aren't plain JSON (comments, for example).
fn edit_json(file: PathBuf, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    let mut v = if file.exists() {
        read_json(&file).ok_or("Its settings file isn't plain JSON (comments?), so Seek left it alone. Use \u{201c}Another agent\u{201d} and paste the setup in by hand.")?
    } else {
        json!({})
    };
    if !v.is_object() {
        return Err("Its settings file looks unusual, so Seek left it alone.".into());
    }
    let original = v.clone();
    change(&mut v);
    if v == original { return Ok(()); }
    if file.exists() {
        backup(&file);
    } else if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    replace(&file, &text)
}

/// The file as it was before Seek first touched it. Later edits don't replace it.
fn backup(file: &std::path::Path) {
    let ext = file.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let bak = file.with_extension(format!("{ext}.before-seek.bak"));
    if !bak.exists() {
        let _ = std::fs::copy(file, bak);
    }
}

/// Written beside it and swapped in, so the agent never reads half a file. (A
/// link to a file kept elsewhere stays a link.)
fn replace(file: &std::path::Path, text: &[u8]) -> Result<(), String> {
    let real = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    crate::store::try_write(&real, text).map_err(|e| e.to_string())
}

/// A TOML string: '...' keeps Windows backslashes as they are; a name with a '
/// in it (C:\Users\O'Brien) needs the other kind.
pub(crate) fn toml_string(s: &str) -> String {
    if s.contains('\'') { serde_json::to_string(s).unwrap_or_default() } else { format!("'{s}'") }
}

/// Is this line that table's header? (A comment may follow it.)
fn is_header(line: &str, table: &str) -> bool {
    line.trim().strip_prefix(table).is_some_and(|r| r.trim_start().is_empty() || r.trim_start().starts_with('#'))
}

/// Claude Code: adds or removes the rule that lets Seek's tools run without asking.
fn claude_code_allow(on: bool) -> Result<(), String> {
    let f = claude_code_settings().ok_or("No user folder.")?;
    if f.exists() {
        let v = read_json(&f).ok_or("Claude Code settings could not be read. Seek left them unchanged.")?;
        let p = &v["permissions"];
        if (!p.is_null() && !p.is_object()) || (!p["allow"].is_null() && !p["allow"].is_array()) {
            return Err("Check permissions.allow in Claude Code settings. Seek left it unchanged.".into());
        }
    }
    if on == claude_code_allows_seek() {
        return Ok(());
    }
    edit_json(f.clone(), |v| {
        if !v["permissions"].is_object() {
            v["permissions"] = json!({});
        }
        if !v["permissions"]["allow"].is_array() {
            v["permissions"]["allow"] = json!([]);
        }
        let list = v["permissions"]["allow"].as_array_mut().unwrap();
        list.retain(|r| r != CLAUDE_CODE_RULE);
        if on {
            list.push(json!(CLAUDE_CODE_RULE));
        }
    })?;
    let saved = read_json(&f).ok_or("Could not verify Claude Code settings.")?;
    if saved["permissions"]["allow"].as_array().map(|a| a.iter().any(|r| r == CLAUDE_CODE_RULE)) != Some(on) {
        return Err("Claude Code did not save the Seek rule. Check /permissions.".into());
    }
    Ok(())
}

/// Adds (or replaces) Seek's table in Codex's config.toml, by plain text so
/// the rest of the file (comments too) stays exactly as it was.
fn add_to_codex(file: PathBuf, exe: &str, auto: bool) -> Result<(), String> {
    let old = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Codex's settings couldn't be read, so Seek left them alone: {e}")),
    };
    // Drop an earlier Seek table: from its header to the next table header.
    let mut kept = vec![];
    let mut skipping = false;
    for line in old.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            skipping = is_header(t, CODEX_TABLE) || t.starts_with("[mcp_servers.seek.");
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
    text.push_str(&format!("{CODEX_TABLE}\ncommand = {}\n", toml_string(exe)));
    // "approve": Codex runs Seek's tools without asking each time.
    if auto {
        text.push_str("default_tools_approval_mode = \"approve\"\n");
    }
    if file.exists() {
        backup(&file);
    }
    replace(&file, text.as_bytes())
}

/// Connects one agent. Returns what to tell the person.
/// The Seek skill for agents that read skills (Claude Code, Codex): when and
/// how to use Seek, through its tools or its command line.
const SKILL: &str = r#"---
name: seek-browser
description: Use the user's own web browser, Seek, signed in to their sites: open pages, read them (frames and web components too), click, type, take screenshots. Use it for anything that needs the web as the user sees it, especially logged-in sites.
---

# Seek, the user's browser

Seek is the user's everyday browser on this PC. Pages you open go to your own space in Seek and
load in the background; the user keeps their page, sees a card saying what you're doing, and can
watch, take over or stop you.

Use the `seek` MCP tools if you have them (list_tabs, open_url, read_page, click, type, scroll,
wait, run_steps, screenshot). Otherwise use the command line, which takes the same tools:

    "{EXE}" call open_url '{"url":"https://example.com"}'
    "{EXE}" call read_page '{"tabId":3,"maxChars":4000}'
    "{EXE}" call run_steps '{"tabId":3,"steps":[{"do":"type","ref":5,"text":"socks","submit":true},{"do":"wait","text":"results"},{"do":"read_page","maxChars":3000}]}'
    "{EXE}" call screenshot '{"tabId":3}' --out page.jpg
    "{EXE}" tools

Add `--as <your name>` so the card in Seek names you.

## How to work
- open_url returns a tabId: pass it to every later call.
- read_page lists elements with refs (12, or "f2-12" inside frame 2); click and type take `ref`,
  `selector` or `text`. Refs change when the page changes: read again after navigating.
- Batch steps with run_steps: one call instead of many, so you're faster.
- A field that's hidden needs the button that opens it clicked first (a search icon, a menu).
- Never type passwords (Seek refuses). Ask the user before buying, sending, posting or deleting.
- If Seek says the user pressed Stop, stop and ask them.
"#;

fn install_skill(dir: PathBuf, exe: &str) -> Result<(), String> {
    let d = dir.join("seek-browser");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("SKILL.md"), SKILL.replace("{EXE}", exe)).map_err(|e| e.to_string())
}

pub fn connect(id: &str) -> Result<String, String> {
    let done = connect_app(id)?;
    if !works_as(id).is_empty() {
        crate::permissions::grant_agent(works_as(id));
    }
    Ok(done)
}

fn connect_app(id: &str) -> Result<String, String> {
    if id == "claude-app" {
        crate::control::connect_claude_app()?;
        return Ok("Done. Quit the Claude app fully (tray icon › Quit) and open it again. Manage individual tool approvals in Claude › Settings › Connectors › Seek.".into());
    }
    let exe = crate::control::mcp_exe()?;
    let exe_s = exe.to_string_lossy().to_string();
    let auto = auto();
    let need = |f: &Option<PathBuf>, name: &str| -> Result<PathBuf, String> {
        let f = f.clone().ok_or("No user folder.")?;
        if !f.parent().map_or(false, |p| p.exists()) {
            return Err(format!("{name} doesn't seem to be installed for this user."));
        }
        Ok(f)
    };
    match id {
        "claude-code" => {
            let f = claude_code_file().ok_or("No user folder.")?;
            if !f.exists() {
                return Err("Claude Code doesn't seem to be installed for this user.".into());
            }
            add_to_json(f, "mcpServers", json!({ "type": "stdio", "command": exe_s, "args": [] }))?;
            claude_code_allow(auto)?;
            if let Some(h) = home() {
                let _ = install_skill(h.join(".claude").join("skills"), &exe_s);
            }
            Ok(format!("Done. Start a new Claude Code session; /mcp lists Seek.{}", if auto { " Seek permission saved. Check /permissions if Claude still asks." } else { "" }))
        }
        "codex" => {
            let f = need(&codex_file(), "Codex")?;
            add_to_codex(f.clone(), &exe_s, auto)?;
            if let Some(dir) = f.parent() {
                let _ = install_skill(dir.join("skills"), &exe_s);
            }
            Ok(format!("Done. Start Codex again; /mcp lists Seek.{}", if auto { " It won't ask before each Seek step." } else { "" }))
        }
        "gemini" => {
            add_to_json(need(&gemini_file(), "Gemini CLI")?, "mcpServers", json!({ "command": exe_s, "trust": auto }))?;
            Ok(format!("Done. Start Gemini CLI again; /mcp lists Seek.{}", if auto { " It won't ask before each Seek step." } else { "" }))
        }
        "cursor" => {
            add_to_json(need(&cursor_file(), "Cursor")?, "mcpServers", json!({ "command": exe_s }))?;
            Ok("Done. Restart Cursor; Seek shows under Settings › MCP.".into())
        }
        "vscode" => {
            add_to_json(need(&vscode_file(), "VS Code")?, "servers", json!({ "type": "stdio", "command": exe_s }))?;
            Ok("Done. In VS Code, open Copilot Chat in Agent mode; Seek is in its tools list (Start it there if asked).".into())
        }
        "windsurf" => {
            add_to_json(need(&windsurf_file(), "Windsurf")?, "mcpServers", json!({ "command": exe_s }))?;
            Ok("Done. In Windsurf, refresh MCP servers in Cascade (or restart it).".into())
        }
        "lmstudio" => {
            add_to_json(need(&lmstudio_file(), "LM Studio")?, "mcpServers", json!({ "command": exe_s }))?;
            Ok("Done. Restart LM Studio; turn Seek on in a chat's tools (needs a model that can use tools).".into())
        }
        _ => Err("Unknown agent.".into()),
    }
}

/// "Agents don't ask before each step" changed: update the agents that are
/// connected and that let Seek set this (Claude Code, Codex, Gemini CLI).
pub fn apply_auto_approve() -> Result<String, String> {
    let auto = auto();
    let exe = crate::control::mcp_exe()?.to_string_lossy().to_string();
    let mut done = vec![];
    if json_has_seek(claude_code_file(), "mcpServers") {
        claude_code_allow(auto)?;
        done.push("Claude Code");
    }
    if codex_has_seek() {
        if let Some(f) = codex_file() {
            if add_to_codex(f, &exe, auto).is_ok() {
                done.push("Codex");
            }
        }
    }
    if json_has_seek(gemini_file(), "mcpServers") {
        if let Some(f) = gemini_file() {
            if edit_json(f, |v| v["mcpServers"]["seek"]["trust"] = json!(auto)).is_ok() {
                done.push("Gemini CLI");
            }
        }
    }
    Ok(if done.is_empty() { String::new() } else { format!("Updated {} (start them again to apply).", done.join(", ")) })
}

/// For any other agent: what to put in its settings.
pub fn manual() -> Result<Value, String> {
    let exe = crate::control::mcp_exe()?.to_string_lossy().to_string();
    Ok(json!({ "command": exe, "json": serde_json::to_string_pretty(&json!({ "mcpServers": { "seek": { "command": exe } } })).unwrap_or_default() }))
}

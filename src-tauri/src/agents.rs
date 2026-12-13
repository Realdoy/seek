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
            if let Some(h) = home() {
                let _ = install_skill(h.join(".claude").join("skills"), &exe_s);
            }
            Ok("Done. Start a new Claude Code session; /mcp lists Seek.".into())
        }
        "codex" => {
            let f = codex_file().ok_or("No user folder.")?;
            if !f.parent().map_or(false, |p| p.exists()) {
                return Err("Codex doesn't seem to be installed for this user.".into());
            }
            add_to_codex(f.clone(), &exe_s)?;
            if let Some(dir) = f.parent() {
                let _ = install_skill(dir.join("skills"), &exe_s);
            }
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

// ---------------------------------------------------------------- asking an agent from Seek

/// Agents Seek can start itself, for a task typed in the command bar: their
/// command-line programs, given Seek as their only plugin.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Runner {
    pub id: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    pub path: PathBuf,
}

/// Finds a program on PATH (with Windows' usual endings) or in a known folder.
fn find_program(name: &str, extra: &[PathBuf]) -> Option<PathBuf> {
    let exts = ["exe", "cmd", "bat"];
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(extra.iter().cloned());
    for d in dirs {
        for e in exts {
            let f = d.join(format!("{name}.{e}"));
            if f.is_file() {
                return Some(f);
            }
        }
    }
    None
}

pub fn runners() -> Vec<Runner> {
    let h = home().unwrap_or_default();
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    let mut out = vec![];
    if let Some(path) = find_program("claude", &[h.join(".local").join("bin"), appdata.join("npm")]) {
        out.push(Runner { id: "claude-code", name: "Claude Code", path });
    }
    if let Some(path) = find_program("codex", &[appdata.join("npm")]) {
        out.push(Runner { id: "codex", name: "Codex", path });
    }
    out
}

static RUNNING: std::sync::Mutex<Option<u32>> = std::sync::Mutex::new(None);

/// Stops a task started from the command bar (the card's Stop).
pub fn stop_task() {
    if let Some(pid) = RUNNING.lock().unwrap().take() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).status();
        }
        #[cfg(not(windows))]
        let _ = pid;
    }
}

const BRIEF: &str = "You are working in the user's web browser, Seek, through the seek tools (list_tabs, open_url, read_page, click, type, run_steps, screenshot...). The pages you open load in your own space in the background; the user is signed in to their sites there. Do the task below in Seek. Don't buy, send, post or delete anything unless the task clearly asks for it; if you need something only the user can give (a login, a payment, a choice), stop and say so. When done, answer in a few short plain sentences: what you found or did. Write plain text only: no markdown (no **, no # headings, no tables); for a list, put each item on its own line starting with a dash.\n\nTask: ";

/// Runs a task with an agent's command-line program and tells the interface
/// the answer ("agent-answer"). Blocks until it's done (call off the main thread).
pub fn ask(runner: &Runner, task: &str) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    if RUNNING.lock().unwrap().is_some() {
        return Err("An agent is already doing a task. Wait for it or press Stop.".into());
    }
    let exe = crate::control::mcp_exe()?;
    let work = crate::store::path("agent-task");
    let _ = std::fs::create_dir_all(&work);
    let answer_file = work.join("answer.txt");
    let _ = std::fs::remove_file(&answer_file);
    let mut cmd = Command::new(&runner.path);
    match runner.id {
        "claude-code" => {
            let cfg = work.join("mcp.json");
            std::fs::write(&cfg, json!({ "mcpServers": { "seek": { "type": "stdio", "command": exe.to_string_lossy() } } }).to_string()).map_err(|e| e.to_string())?;
            cmd.args(["-p", "--output-format", "json", "--strict-mcp-config", "--mcp-config"]).arg(&cfg).args(["--allowedTools", "mcp__seek"]);
        }
        "codex" => {
            cmd.args(["exec", "--skip-git-repo-check", "--sandbox", "read-only", "-c"])
                .arg(format!("mcp_servers.seek.command='{}'", exe.to_string_lossy()))
                .args(["-c", "mcp_servers.seek.default_tools_approval_mode=\"approve\"", "--output-last-message"])
                .arg(&answer_file)
                .arg("-");
        }
        _ => return Err("Unknown agent.".into()),
    }
    cmd.current_dir(&work).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start {}: {e}", runner.name))?;
    *RUNNING.lock().unwrap() = Some(child.id());
    // The task goes in through stdin, never on the command line.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(format!("{BRIEF}{task}").as_bytes());
    }
    let out = child.wait_with_output();
    let was_running = RUNNING.lock().unwrap().take().is_some();
    let out = out.map_err(|e| e.to_string())?;
    if !was_running {
        return Err("You stopped it.".into());
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let answer = match runner.id {
        "claude-code" => serde_json::from_str::<Value>(stdout.trim()).ok().and_then(|v| v["result"].as_str().map(String::from)),
        _ => std::fs::read_to_string(&answer_file).ok(),
    }
    .map(|a| a.trim().to_string())
    .filter(|a| !a.is_empty());
    match answer {
        Some(a) => Ok(a),
        None => Err(explain_failure(runner.name, &format!("{}\n{}", String::from_utf8_lossy(&out.stderr), stdout))),
    }
}

/// Turns an agent program's error output into one plain sentence.
fn explain_failure(name: &str, output: &str) -> String {
    // The last line that says something; JSON errors give their "message".
    let mut msg = String::new();
    for line in output.lines().rev().map(str::trim).filter(|l| !l.is_empty()) {
        let found = line.find('{').and_then(|i| serde_json::from_str::<Value>(&line[i..]).ok()).and_then(|v| {
            let m = &v["error"]["message"];
            m.as_str().or(v["message"].as_str()).or(v["result"].as_str()).or(v["error"].as_str()).map(String::from)
        });
        msg = found.unwrap_or_else(|| line.to_string());
        break;
    }
    let low = msg.to_lowercase();
    if low.contains("model") && (low.contains("not supported") || low.contains("does not exist") || low.contains("not available")) {
        return format!("{name} couldn't run: the model set in {name}'s own settings isn't available for your account. Pick another model in {name}. ({msg})");
    }
    if low.contains("login") || low.contains("log in") || low.contains("unauthorized") || low.contains("api key") || low.contains("authenticat") {
        return format!("{name} isn't signed in. Open {name} once and sign in, then ask again.");
    }
    let short: String = msg.chars().take(240).collect();
    if short.is_empty() { format!("{name} gave no answer.") } else { format!("{name} stopped: {short}") }
}

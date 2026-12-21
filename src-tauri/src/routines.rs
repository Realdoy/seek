// Saved routines: what an AI agent did in Seek (open, click, type, upload...),
// kept as steps that run again with one click, without the AI. Recorded by
// control.rs; saved from the agent's "finished" card, by the agent itself
// (save_routine), and run from Ctrl+K, Settings › AI agents or run_routine.
// A step that no longer works stops the routine; its card then offers to let
// your AI finish the job.

use crate::control::{self, ROUTINE_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Runtime};

const FILE: &str = "routines.json";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Routine {
    pub id: u64,
    pub name: String,
    /// What it was for (the task given to the AI), if known.
    pub task: String,
    pub steps: Vec<Value>,
    pub created: u64,
    pub runs: u64,
}

static RUNNING: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn list() -> Vec<Routine> {
    crate::store::load(FILE)
}

pub fn names() -> Vec<String> {
    list().into_iter().map(|r| r.name).collect()
}

pub fn find(name: &str) -> Option<Routine> {
    let n = name.trim().to_lowercase();
    let all = list();
    all.iter().find(|r| r.name.to_lowercase() == n).or_else(|| all.iter().find(|r| r.name.to_lowercase().contains(&n))).cloned()
}

/// Saves steps under a name (a routine with the same name is replaced).
pub fn save(name: &str, task: &str, steps: Vec<Value>) -> Result<Routine, String> {
    let name: String = name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    if steps.is_empty() {
        return Err("There are no steps to save.".into());
    }
    let mut all = list();
    let id = all.iter().map(|r| r.id).max().unwrap_or(0) + 1;
    all.retain(|r| r.name.to_lowercase() != name.to_lowercase());
    let r = Routine { id, name, task: task.chars().take(500).collect(), steps, created: now(), runs: 0 };
    all.push(r.clone());
    crate::store::save(FILE, &all);
    Ok(r)
}

pub fn delete(id: u64) {
    let mut all = list();
    all.retain(|r| r.id != id);
    crate::store::save(FILE, &all);
}

pub fn rename(id: u64, name: &str) -> Result<(), String> {
    let name: String = name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err("Give it a name.".into());
    }
    let mut all = list();
    if let Some(r) = all.iter_mut().find(|r| r.id == id) {
        r.name = name;
    }
    crate::store::save(FILE, &all);
    Ok(())
}

/// A short line per step, for Settings and the AI's hand-over.
pub fn describe(step: &Value) -> String {
    let what = step["do"].as_str().unwrap_or("");
    let target = step["text"].as_str().filter(|_| what != "type").map(|t| format!("\u{201c}{t}\u{201d}")).or_else(|| step["selector"].as_str().map(|s| s.chars().take(60).collect())).unwrap_or_default();
    match what {
        "navigate" => format!("Open {}", step["url"].as_str().unwrap_or("")),
        "click" => format!("Click {target}"),
        "type" => format!("Type \u{201c}{}\u{201d}", step["text"].as_str().unwrap_or("").chars().take(40).collect::<String>()),
        "press_key" => format!("Press {}", step["key"].as_str().unwrap_or("")),
        "upload_file" => format!("Upload {}", step["path"].as_str().or(step["paths"][0].as_str()).unwrap_or("files")),
        "scroll" => format!("Scroll {}", step["direction"].as_str().unwrap_or("down")),
        "wait" => format!("Wait for \u{201c}{}\u{201d}", step["text"].as_str().unwrap_or("")),
        "go" => format!("Go {}", step["to"].as_str().unwrap_or("")),
        "ask_user" => format!("Ask you: {}", step["question"].as_str().unwrap_or("")),
        other => other.to_string(),
    }
}

/// Runs a routine in the background, in the Routines space, step by step.
pub fn start<R: Runtime>(app: AppHandle<R>, id: u64) {
    let Some(r) = list().into_iter().find(|r| r.id == id) else { return };
    if RUNNING.swap(true, Ordering::SeqCst) {
        crate::browser::emit_all(&app, "routine", json!({ "state": "busy", "name": r.name }));
        return;
    }
    std::thread::spawn(move || {
        let out = run(&app, &r);
        RUNNING.store(false, Ordering::SeqCst);
        let mut all = list();
        if let Some(x) = all.iter_mut().find(|x| x.id == r.id) {
            x.runs += 1;
        }
        crate::store::save(FILE, &all);
        match out {
            Ok(()) => crate::browser::emit_all(&app, "routine", json!({ "state": "done", "id": r.id, "name": r.name })),
            Err((i, e)) => {
                // Said for a person, not for an AI.
                let e = if e.contains("No such element") || e.contains("no file box") {
                    format!("{}: the page has changed, and what it used there isn't there any more.", describe(&r.steps[i]))
                } else {
                    e
                };
                crate::browser::emit_all(&app, "routine", json!({ "state": "failed", "id": r.id, "name": r.name, "step": i + 1, "error": e, "canAskAi": crate::ask::current_agent().is_some() }))
            }
        }
    });
}

fn run<R: Runtime>(app: &AppHandle<R>, r: &Routine) -> Result<(), (usize, String)> {
    crate::browser::emit_all(app, "routine", json!({ "state": "running", "id": r.id, "name": r.name, "steps": r.steps.len() }));
    let mut tab: Option<u64> = None;
    for (i, step) in r.steps.iter().enumerate() {
        let what = step["do"].as_str().unwrap_or("");
        let mut args = step.clone();
        if let Some(o) = args.as_object_mut() {
            o.remove("do");
        }
        let res = match (what, tab) {
            // The first address opens the routine's tab (in its own space).
            ("navigate", None) => control::call(app, ROUTINE_AGENT, "open_url", &args),
            ("ask_user", _) => ask(app, &args, tab),
            // Uploads: which file this time? (e.g. the newest episode)
            ("upload_file", Some(_)) => match pick_file(app, &args, tab) {
                Ok(a) => {
                    args = a;
                    args["tabId"] = json!(tab);
                    control::call(app, ROUTINE_AGENT, what, &args)
                }
                Err(e) => Err(e),
            },
            _ => {
                let Some(t) = tab else { return Err((i, "The routine doesn't start by opening a page.".into())) };
                args["tabId"] = json!(t);
                // Pages that build themselves after loading: give the element a few seconds.
                let mut res = control::call(app, ROUTINE_AGENT, what, &args);
                for _ in 0..4 {
                    match &res {
                        Err(e) if e.contains("No such element") || e.contains("no file box") => {
                            std::thread::sleep(std::time::Duration::from_millis(1200));
                            res = control::call(app, ROUTINE_AGENT, what, &args);
                        }
                        _ => break,
                    }
                }
                match res {
                    // The page changed since: try the button's text instead.
                    Err(e) if e.contains("No such element") && args["label"].is_string() => {
                        let mut by_text = args.clone();
                        let o = by_text.as_object_mut().unwrap();
                        o.remove("selector");
                        o.insert("text".into(), args["label"].clone());
                        control::call(app, ROUTINE_AGENT, what, &by_text).map_err(|_| e)
                    }
                    r => r,
                }
            }
        };
        match res {
            Ok(v) => {
                if let Some(t) = v["tabId"].as_u64() {
                    tab = Some(t);
                }
            }
            Err(e) => return Err((i, e)),
        }
    }
    Ok(())
}

/// A question the agent asked when the routine was made: asked again, and the
/// routine goes on only with the same answer.
fn ask<R: Runtime>(app: &AppHandle<R>, args: &Value, tab: Option<u64>) -> Result<Value, String> {
    let expect = args["expect"].as_str().unwrap_or("").to_string();
    let mut q = json!({ "question": args["question"], "choices": args["choices"], "seconds": 50 });
    if let Some(t) = tab {
        q["tabId"] = json!(t);
    }
    loop {
        let v = control::call(app, ROUTINE_AGENT, "ask_user", &q)?;
        if v["answered"] == false {
            q = json!({ "askId": v["askId"], "seconds": 50 });
            continue;
        }
        let got = v["answer"].as_str().unwrap_or("");
        if got == expect || expect.is_empty() {
            return Ok(json!({}));
        }
        return Err(format!("Stopped because you answered \u{201c}{}\u{201d}.", if got.is_empty() { "nothing" } else { got }));
    }
}

/// An upload step: the newest files like the one used last time (same folder,
/// same kind) are offered on a card, newest first.
fn pick_file<R: Runtime>(app: &AppHandle<R>, args: &Value, tab: Option<u64>) -> Result<Value, String> {
    let first = args["path"].as_str().or(args["paths"][0].as_str()).unwrap_or("").to_string();
    if first.is_empty() || args["paths"].as_array().map_or(false, |a| a.len() > 1) {
        return Ok(args.clone());
    }
    let p = std::path::Path::new(&first);
    let (Some(dir), ext) = (p.parent(), p.extension().map(|e| e.to_ascii_lowercase())) else { return Ok(args.clone()) };
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().is_file() && e.path().extension().map(|x| x.to_ascii_lowercase()) == ext)
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                .collect()
        })
        .unwrap_or_default();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    files.truncate(4);
    if files.len() < 2 {
        return Ok(args.clone());
    }
    let names: Vec<String> = files.iter().map(|f| f.1.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
    let mut q = json!({ "question": format!("Which file should the routine upload? (newest first, from {})", dir.display()), "choices": names, "seconds": 50 });
    if let Some(t) = tab {
        q["tabId"] = json!(t);
    }
    loop {
        let v = control::call(app, ROUTINE_AGENT, "ask_user", &q)?;
        if v["answered"] == false {
            q = json!({ "askId": v["askId"], "seconds": 50 });
            continue;
        }
        let got = v["answer"].as_str().ok_or("Stopped: no file was picked.")?;
        let i = names.iter().position(|n| n == got).ok_or("Stopped: no file was picked.")?;
        let mut a = args.clone();
        a["path"] = json!(files[i].1.to_string_lossy());
        if let Some(o) = a.as_object_mut() {
            o.remove("paths");
        }
        return Ok(a);
    }
}

/// For the AI that's asked to finish a routine that got stuck.
pub fn handover(id: u64, step: usize, error: &str) -> Option<String> {
    let r = list().into_iter().find(|r| r.id == id)?;
    let steps: Vec<String> = r.steps.iter().enumerate().map(|(i, s)| format!("{}. {}", i + 1, describe(s))).collect();
    Some(format!(
        "Finish the saved routine \u{201c}{}\u{201d}{} in Seek. It ran by itself and got stuck at step {step}: {error}\nIts steps were:\n{}\nPick up from where it stopped (its tab is in Seek's Routines space; list_tabs finds it), do the rest, and say what you did.",
        r.name,
        if r.task.is_empty() { String::new() } else { format!(" (made for: {})", r.task) },
        steps.join("\n")
    ))
}

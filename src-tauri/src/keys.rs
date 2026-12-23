// Keyboard shortcuts you can change (Settings › Shortcuts). The keys are kept
// in keys.json as text ("Ctrl+Shift+T") and turned once into a small table of
// numbers, so a key press is one lookup, both while a page has the keyboard
// (webview2.rs) and while Seek's own interface has it (app.js gets the table).

use crate::browser::Shortcut;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{OnceLock, RwLock};

const FILE: &str = "keys.json";

pub const CTRL: u32 = 1;
pub const SHIFT: u32 = 2;
pub const ALT: u32 = 4;

/// Everything you can give a key to: id, name in Settings, group, default keys.
const ACTIONS: &[(&str, &str, &str, &[&str])] = &[
    ("new-tab", "New tab", "Tabs", &["Ctrl+T"]),
    ("new-private-tab", "New private tab", "Tabs", &["Ctrl+Shift+N"]),
    ("new-window", "New window", "Tabs", &["Ctrl+N"]),
    ("close-tab", "Close tab", "Tabs", &["Ctrl+W"]),
    ("reopen", "Reopen closed tab", "Tabs", &["Ctrl+Shift+T"]),
    ("next-tab", "Next tab", "Tabs", &["Ctrl+Tab"]),
    ("previous-tab", "Previous tab", "Tabs", &["Ctrl+Shift+Tab"]),
    ("duplicate", "Duplicate tab", "Tabs", &["Ctrl+Shift+D"]),
    ("mute", "Mute tab", "Tabs", &["Ctrl+Shift+M"]),
    ("next-space", "Next space", "Spaces and layout", &["Ctrl+Alt+Down"]),
    ("previous-space", "Previous space", "Spaces and layout", &["Ctrl+Alt+Up"]),
    ("fold", "Fold the column", "Spaces and layout", &["Ctrl+S"]),
    ("layout", "Tabs on the side or on top", "Spaces and layout", &["Ctrl+Shift+S"]),
    ("split", "Split view", "Spaces and layout", &["Ctrl+Shift+/"]),
    ("full-screen", "Full screen", "Spaces and layout", &["F11"]),
    ("field", "Address and search", "Search and pages", &["Ctrl+L"]),
    ("switcher", "Search or switch tabs", "Search and pages", &["Ctrl+K"]),
    ("bookmark", "Bookmark this page", "Search and pages", &["Ctrl+D"]),
    ("save-for-later", "Save for later", "Search and pages", &["Ctrl+Shift+L"]),
    ("copy-address", "Copy address", "Search and pages", &["Ctrl+Shift+C"]),
    ("reader", "Reading mode", "Search and pages", &["Ctrl+Shift+R"]),
    ("hide", "Hide something on the page", "Search and pages", &["Ctrl+Shift+H"]),
    ("float", "Floating video", "Search and pages", &["Ctrl+Shift+P"]),
    ("claude", "AI chat", "Seek", &["Ctrl+J"]),
    ("ask-selection", "Ask AI about selected text", "Seek", &["Ctrl+Shift+A"]),
    ("downloads", "Downloads", "Seek", &["Ctrl+Shift+J"]),
    ("profiles", "Switch profile", "Seek", &["Ctrl+Shift+U"]),
    ("history", "History", "Seek", &["Ctrl+H", "Ctrl+Y"]),
    ("settings", "Settings", "Seek", &["Ctrl+,"]),
];

/// Keys that stay as they are: shown in Settings, can't be given away.
pub const FIXED: &[(&str, &str)] = &[
    ("Tab 1 to 8, last tab", "Ctrl+1 … Ctrl+9"),
    ("Space 1 to 9", "Ctrl+Shift+1 … 9"),
    ("Find on page", "Ctrl+F"),
    ("Reload", "Ctrl+R / F5"),
    ("Zoom", "Ctrl+= / Ctrl+- / Ctrl+0"),
    ("Back / forward", "Alt+Left / Alt+Right"),
    ("Print", "Ctrl+P"),
    ("Copy, paste, cut, undo, select all", "Ctrl+C / V / X / Z / A"),
];

/// Keys a page or text box needs, so they can't become Seek shortcuts.
fn reserved(code: u32) -> bool {
    let (vk, m) = (code & 0xFF, code >> 8);
    match m {
        CTRL => matches!(vk, 0x41 | 0x43 | 0x46 | 0x50 | 0x52 | 0x56 | 0x58 | 0x5A | 0x30 | 0xBB | 0xBD | 0x6B | 0x6D),
        x if x == CTRL | SHIFT => matches!(vk, 0x5A | 0x56 | 0x49), // redo, paste as text, developer tools
        ALT => matches!(vk, 0x25 | 0x27 | 0x73), // back, forward, Alt+F4
        0 => matches!(vk, 0x72 | 0x74 | 0x76 | 0x7B), // F3 find next, F5 reload, F7 caret, F12 tools
        _ => false,
    }
}

/// A key's name in a shortcut, from its Windows key code (the same number a
/// page sees as event.keyCode).
fn key_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x41..=0x5A | 0x30..=0x39 => char::from_u32(vk)?.to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x20 => "Space".into(),
        0x08 => "Backspace".into(),
        0x2E => "Delete".into(),
        0x2D => "Insert".into(),
        0x24 => "Home".into(),
        0x23 => "End".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6F => "Num/".into(),
        _ => return None,
    })
}

fn key_code(name: &str) -> Option<u32> {
    // Few names: trying each code is cheap and keeps one table.
    (0x08..=0xDE).find(|&vk| key_name(vk).map_or(false, |n| n.eq_ignore_ascii_case(name)))
}

/// "Ctrl+Shift+T" from a key code and modifiers.
pub fn name(code: u32) -> Option<String> {
    let (vk, m) = (code & 0xFF, code >> 8);
    let mut s = String::new();
    if m & CTRL != 0 {
        s.push_str("Ctrl+");
    }
    if m & ALT != 0 {
        s.push_str("Alt+");
    }
    if m & SHIFT != 0 {
        s.push_str("Shift+");
    }
    s.push_str(&key_name(vk)?);
    Some(s)
}

/// The number for "Ctrl+Shift+T": key code | modifiers << 8.
pub fn parse(text: &str) -> Option<u32> {
    let mut m = 0;
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let (key, mods) = parts.split_last()?;
    for p in mods {
        m |= match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => CTRL,
            "shift" => SHIFT,
            "alt" => ALT,
            _ => return None,
        };
    }
    Some(key_code(key)? | m << 8)
}

fn is_fkey(vk: u32) -> bool {
    (0x70..=0x87).contains(&vk)
}

/// Worth looking up at all: Ctrl or Alt held, or a function key.
pub fn could_be(vk: u32, mods: u32) -> bool {
    mods & (CTRL | ALT) != 0 || is_fkey(vk)
}

fn shortcut_of_index(i: usize) -> Shortcut {
    use Shortcut::*;
    match ACTIONS[i].0 {
        "new-tab" => NewTab,
        "new-private-tab" => NewPrivateTab,
        "new-window" => NewWindow,
        "close-tab" => CloseTab,
        "reopen" => ReopenClosed,
        "next-tab" => NextTab,
        "previous-tab" => PreviousTab,
        "duplicate" => Duplicate,
        "mute" => Mute,
        "next-space" => NextSpace,
        "previous-space" => PreviousSpace,
        "fold" => Fold,
        "layout" => Layout,
        "split" => Split,
        "full-screen" => FullScreen,
        "field" => Field,
        "switcher" => Switcher,
        "bookmark" => Bookmark,
        "save-for-later" => SaveForLater,
        "copy-address" => CopyAddress,
        "reader" => Reader,
        "hide" => Hide,
        "float" => Float,
        "claude" => Claude,
        "ask-selection" => AskSelection,
        "profiles" => Profiles,
        "downloads" => Downloads,
        "history" => History,
        _ => Settings,
    }
}

/// The shortcut for an action id ("new-tab"), as the interface sends them.
pub fn shortcut_of(id: &str) -> Option<Shortcut> {
    ACTIONS.iter().position(|a| a.0 == id).map(shortcut_of_index)
}

// ---------------------------------------------------------------- the table

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Only actions you changed; an empty list = no key.
    changed: BTreeMap<String, Vec<String>>,
}

#[derive(Default)]
struct State {
    saved: Saved,
    /// key code | mods << 8 -> what it does. Tab and space numbers included.
    map: HashMap<u32, Target>,
}

#[derive(Clone, Copy)]
enum Target {
    Action(usize),
    Tab(usize),
    Space(usize),
}

fn state() -> &'static RwLock<State> {
    static S: OnceLock<RwLock<State>> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = State { saved: crate::store::load(FILE), map: HashMap::new() };
        rebuild(&mut s);
        RwLock::new(s)
    })
}

/// The keys an action has now, as numbers.
fn keys_of(saved: &Saved, i: usize) -> Vec<u32> {
    let (id, _, _, defaults) = ACTIONS[i];
    match saved.changed.get(id) {
        Some(list) => list.iter().filter_map(|k| parse(k)).collect(),
        None => defaults.iter().filter_map(|k| parse(k)).collect(),
    }
}

fn rebuild(s: &mut State) {
    let mut map = HashMap::new();
    for n in 1..=9u32 {
        map.insert((0x30 + n) | CTRL << 8, Target::Tab(n as usize));
        map.insert((0x30 + n) | (CTRL | SHIFT) << 8, Target::Space(n as usize - 1));
    }
    // Your keys win over the numbered ones.
    // A key you gave wins over the same key as another action's default (F11 is
    // newer than some people's own keys).
    let yours = |i: &usize| s.saved.changed.contains_key(ACTIONS[*i].0);
    for i in (0..ACTIONS.len()).filter(|i| !yours(i)).chain((0..ACTIONS.len()).filter(yours)) {
        for k in keys_of(&s.saved, i) {
            map.insert(k, Target::Action(i));
        }
    }
    s.map = map;
}

/// What a key press does, if anything (called on every Ctrl/Alt key in a page).
pub fn lookup(vk: u32, mods: u32) -> Option<Shortcut> {
    let st = state().read().ok()?;
    Some(match *st.map.get(&(vk | mods << 8))? {
        Target::Action(i) => shortcut_of_index(i),
        Target::Tab(n) => Shortcut::TabAt(n),
        Target::Space(n) => Shortcut::SpaceAt(n),
    })
}

// ---------------------------------------------------------------- for Settings and app.js

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub keys: Vec<String>,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Keys {
    pub rows: Vec<Row>,
    /// "code" -> action id, or "tab-3" / "space-2": app.js looks keys up here.
    pub map: HashMap<String, String>,
    pub fixed: Vec<(&'static str, &'static str)>,
}

fn view(s: &State) -> Keys {
    let rows = ACTIONS
        .iter()
        .enumerate()
        .map(|(i, (id, label, group, _))| Row {
            id,
            label,
            group,
            keys: keys_of(&s.saved, i).into_iter().filter_map(name).collect(),
            changed: s.saved.changed.contains_key(*id),
        })
        .collect();
    let map = s
        .map
        .iter()
        .map(|(k, t)| {
            let v = match *t {
                Target::Action(i) => ACTIONS[i].0.to_string(),
                Target::Tab(n) => format!("tab-{n}"),
                Target::Space(n) => format!("space-{}", n + 1),
            };
            (k.to_string(), v)
        })
        .collect();
    Keys { rows, map, fixed: FIXED.to_vec() }
}

pub fn get() -> Keys {
    view(&state().read().unwrap())
}

fn save_and_view(s: &mut State) -> Keys {
    rebuild(s);
    crate::store::save(FILE, &s.saved);
    view(s)
}

/// What came of giving a key to an action.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetResult {
    pub keys: Keys,
    /// The action that had this key before (it lost it).
    pub taken_from: Option<&'static str>,
}

/// Gives an action one key (replacing its others), or none (`code` None).
pub fn set(id: &str, code: Option<u32>) -> Result<SetResult, String> {
    let i = ACTIONS.iter().position(|a| a.0 == id).ok_or("No such shortcut")?;
    let mut st = state().write().unwrap();
    let mut taken_from = None;
    match code {
        None => {
            st.saved.changed.insert(id.to_string(), Vec::new());
        }
        Some(code) => {
            let (vk, m) = (code & 0xFF, code >> 8);
            let text = name(code).ok_or("Seek can't use that key")?;
            if m & !(CTRL | SHIFT | ALT) != 0 {
                return Err("Seek can't use that key".into());
            }
            if !could_be(vk, m) {
                return Err("Hold Ctrl or Alt with it (or use a key F1 to F12)".into());
            }
            if reserved(code) {
                return Err(format!("{text} stays as it is: pages and text boxes need it"));
            }
            // Whoever had it loses it.
            for j in 0..ACTIONS.len() {
                if j == i {
                    continue;
                }
                let theirs = keys_of(&st.saved, j);
                if theirs.contains(&code) {
                    let rest = theirs.into_iter().filter(|k| *k != code).filter_map(name).collect();
                    st.saved.changed.insert(ACTIONS[j].0.to_string(), rest);
                    taken_from = Some(ACTIONS[j].1);
                }
            }
            st.saved.changed.insert(id.to_string(), vec![text]);
        }
    }
    // Back to the default keys: no need to keep it as a change.
    let defaults: Vec<String> = ACTIONS[i].3.iter().map(|s| s.to_string()).collect();
    if st.saved.changed.get(id) == Some(&defaults) {
        st.saved.changed.remove(id);
    }
    Ok(SetResult { keys: save_and_view(&mut st), taken_from })
}

/// One action back to its default keys, or all of them (`id` None).
pub fn reset(id: Option<&str>) -> Keys {
    let mut st = state().write().unwrap();
    match id {
        Some(id) => {
            st.saved.changed.remove(id);
            // Its default keys may be someone else's now: they give them back.
            if let Some(i) = ACTIONS.iter().position(|a| a.0 == id) {
                let mine: Vec<u32> = keys_of(&st.saved, i);
                for j in 0..ACTIONS.len() {
                    if j == i {
                        continue;
                    }
                    let theirs = keys_of(&st.saved, j);
                    if theirs.iter().any(|k| mine.contains(k)) {
                        let rest = theirs.into_iter().filter(|k| !mine.contains(k)).filter_map(name).collect();
                        st.saved.changed.insert(ACTIONS[j].0.to_string(), rest);
                    }
                }
            }
        }
        None => st.saved.changed.clear(),
    }
    save_and_view(&mut st)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for (_, _, _, keys) in ACTIONS {
            for k in *keys {
                let code = parse(k).unwrap_or_else(|| panic!("{k}"));
                assert_eq!(name(code).as_deref(), Some(*k));
                assert!(!reserved(code), "{k}");
            }
        }
        assert_eq!(parse("ctrl+shift+t"), Some(0x54 | (CTRL | SHIFT) << 8));
        assert_eq!(parse("Shift+Ctrl+T"), parse("Ctrl+Shift+T"));
        assert!(parse("Ctrl+Nope").is_none());
    }

    #[test]
    fn defaults_dont_clash() {
        let mut seen = std::collections::HashSet::new();
        for (_, _, _, keys) in ACTIONS {
            for k in *keys {
                assert!(seen.insert(parse(k).unwrap()), "{k} twice");
            }
        }
    }
}

// Profiles, like Chrome's: each one is a whole Seek of its own, with its own
// tabs, history, bookmarks, passwords, cards, settings, extensions and logins.
//
// A profile is a separate seek.exe (`--profile <id>`) with its own data and
// WebView2 folders, so nothing can leak from one into another, and a profile
// that isn't open costs no memory at all. The first profile ("main") keeps
// using the folders Seek always had, so nothing moves for existing users.
//
//   %APPDATA%\app.seek.browser\profiles.json        the list, shared by all
//   %APPDATA%\app.seek.browser\profile-last.txt     the one used last
//   %APPDATA%\app.seek.browser\profiles\<id>\       a profile's data
//   %LOCALAPPDATA%\app.seek.browser\profiles\<id>\  its WebView2 folder

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const MAIN: &str = "main";
const APP: &str = "app.seek.browser";
const LIST: &str = "profiles.json";
const LAST: &str = "profile-last.txt";
/// Held open for as long as a profile runs, so the others can tell.
const LOCK: &str = "profile.lock";
const MAX: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub color: String,
    /// An emoji; empty shows the name's first letter.
    pub icon: String,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { id: MAIN.into(), name: "Personal".into(), color: "#5b6cff".into(), icon: String::new() }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    list: Vec<Profile>,
    /// Deleted, but Windows may still have held some of their files: tried again at start.
    gone: Vec<String>,
}

/// One row for the interface.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub profile: Profile,
    pub open: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub current: String,
    pub list: Vec<Row>,
}

struct Here {
    id: String,
    roaming: PathBuf,
    local: PathBuf,
}

static HERE: OnceLock<Here> = OnceLock::new();
static EDIT: Mutex<()> = Mutex::new(());

/// Ids become folder names, so only ones Seek made itself are ever used.
fn valid(id: &str) -> bool {
    id.len() > 1 && id.len() <= 24 && id.starts_with('p') && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn read(root: &Path) -> Saved {
    let mut s: Saved = std::fs::read(root.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    s.list.retain(|p| p.id == MAIN || valid(&p.id));
    s.gone.retain(|id| valid(id));
    if !s.list.iter().any(|p| p.id == MAIN) {
        s.list.insert(0, Profile::default());
    }
    s
}

fn write(root: &Path, s: &Saved) -> Result<(), String> {
    let _ = std::fs::create_dir_all(root);
    let json = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    crate::store::write(&root.join(LIST), &json);
    // store::write is quiet about a full disk or a locked file; here the person should hear.
    if std::fs::read(root.join(LIST)).ok().as_deref() == Some(&json[..]) { Ok(()) } else { Err("Couldn't save the list of profiles.".into()) }
}

/// Which profile to start: the one asked for, else the one used last (so a
/// link clicked in another app lands where you are, like Chrome).
fn choose(args: &[String], saved: &Saved, last: &str) -> String {
    let asked = args.iter().position(|a| a == "--profile").and_then(|i| args.get(i + 1)).map(String::as_str);
    [asked, Some(last.trim())]
        .into_iter()
        .flatten()
        .find(|id| saved.list.iter().any(|p| p.id == *id))
        .unwrap_or(MAIN)
        .to_string()
}

/// Settles which profile this Seek is. First thing in main(), before any file is read.
pub fn init(args: &[String]) {
    let dir = |var: &str| std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(APP);
    let (roaming, local) = (dir("APPDATA"), dir("LOCALAPPDATA"));
    // Test copies (SEEK_DATA_DIR) are always just "main".
    let id = if off() {
        MAIN.to_string()
    } else {
        choose(args, &read(&roaming), &std::fs::read_to_string(roaming.join(LAST)).unwrap_or_default())
    };
    let _ = HERE.set(Here { id, roaming, local });
}

/// A test copy must never touch the real list.
fn off() -> bool {
    crate::bench::data_dir().is_some()
}

pub fn current() -> &'static str {
    HERE.get().map_or(MAIN, |h| h.id.as_str())
}

fn dirs(h: &Here, id: &str) -> (PathBuf, PathBuf) {
    if id == MAIN {
        (h.roaming.clone(), h.local.clone())
    } else {
        (h.roaming.join("profiles").join(id), h.local.join("profiles").join(id))
    }
}

/// This profile's data folder (None: Seek's usual one).
pub fn data_dir() -> Option<PathBuf> {
    HERE.get().filter(|h| h.id != MAIN).map(|h| dirs(h, &h.id).0)
}

/// This profile's WebView2 folder (None: Tauri's usual one).
pub fn webview_dir() -> Option<PathBuf> {
    HERE.get().filter(|h| h.id != MAIN).map(|h| dirs(h, &h.id).1)
}

/// The name single-instance goes by, so each profile can have its own Seek open.
pub fn instance_name() -> Option<String> {
    (current() != MAIN).then(|| format!("{APP}.{}", current()))
}

/// This profile, unless it's the main one.
pub fn extra() -> Option<Profile> {
    let h = HERE.get().filter(|h| h.id != MAIN)?;
    read(&h.roaming).list.into_iter().find(|p| p.id == h.id)
}

// ---------------------------------------------------------------- which ones are open

/// Opens a profile's lock file for this process alone; None while another holds it.
fn lock(dir: &Path) -> Option<File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0);
    }
    o.open(dir.join(LOCK)).ok()
}

fn is_open(h: &Here, id: &str) -> bool {
    if id == h.id {
        return true;
    }
    let dir = dirs(h, id).0;
    dir.join(LOCK).exists() && lock(&dir).is_none()
}

/// After single-instance let this Seek start: marks the profile as open and
/// clears away what deleted profiles left behind.
pub fn started() {
    if off() {
        return;
    }
    let Some(h) = HERE.get() else { return };
    std::thread::spawn(move || {
        static HELD: Mutex<Option<File>> = Mutex::new(None);
        let dir = dirs(h, &h.id).0;
        // Another Seek may be looking at the file this very moment.
        for _ in 0..40 {
            if let Some(f) = lock(&dir) {
                *HELD.lock().unwrap() = Some(f);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let gone = read(&h.roaming).gone;
        if gone.is_empty() {
            return;
        }
        let cleared: Vec<String> = gone.into_iter().filter(|id| wipe(h, id)).collect();
        let _edit = EDIT.lock().unwrap();
        let mut s = read(&h.roaming);
        s.gone.retain(|id| !cleared.contains(id));
        let _ = write(&h.roaming, &s);
    });
}

/// Deletes a profile's two folders. True once both are gone.
fn wipe(h: &Here, id: &str) -> bool {
    if !valid(id) {
        return true;
    }
    let (a, b) = dirs(h, id);
    [a, b].iter().fold(true, |ok, d| (!d.exists() || std::fs::remove_dir_all(d).is_ok()) && ok)
}

/// This window came to the front: a plain start (or a link) opens this profile next time.
pub fn used() {
    if off() {
        return;
    }
    let Some(h) = HERE.get() else { return };
    std::thread::spawn(move || {
        let file = h.roaming.join(LAST);
        let was = std::fs::read_to_string(&file).unwrap_or_default();
        if was.trim() != h.id && !(was.is_empty() && h.id == MAIN) {
            let _ = std::fs::write(&file, &h.id);
        }
    });
}

// ---------------------------------------------------------------- what the interface asks for

fn here() -> Result<&'static Here, String> {
    if off() {
        return Err("This is a test copy of Seek (SEEK_DATA_DIR), so it has no other profiles.".into());
    }
    HERE.get().ok_or_else(|| "Profiles aren't ready yet.".to_string())
}

pub fn view() -> View {
    let Ok(h) = here() else {
        return View { current: MAIN.into(), list: vec![Row { profile: Profile::default(), open: true }] };
    };
    let list = read(&h.roaming).list.into_iter().map(|profile| Row { open: is_open(h, &profile.id), profile }).collect();
    View { current: h.id.clone(), list }
}

/// Opens a profile's Seek, or brings it forward when it's already open
/// (its own single-instance does that).
pub fn open(id: &str) -> Result<(), String> {
    let h = here()?;
    if !read(&h.roaming).list.iter().any(|p| p.id == id) {
        return Err("That profile doesn't exist any more.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).args(["--profile", id]).spawn().map(|_| ()).map_err(|e| format!("Couldn't open it: {e}"))
}

fn tidy(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(30).collect()
}

fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// What a new profile starts with: the look and habits of the one it was made
/// from. Never anything that ties it to that one's data (its sync folder would
/// merge the two profiles' bookmarks), and agents stay out until invited.
fn starting_settings(from: &crate::settings::Settings, color: &str) -> crate::settings::Settings {
    let mut s = from.clone();
    s.accent = color.into();
    s.sync_folder = String::new();
    s.sync_history = false;
    s.claude_control = false;
    s.upload_folders = vec![];
    if s.new_tab_look == "image" {
        s.new_tab_look = "gradient".into(); // the picture itself stays behind
    }
    s
}

pub fn add(name: &str, color: &str, icon: &str) -> Result<Profile, String> {
    let h = here()?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    if s.list.len() >= MAX {
        return Err(format!("{MAX} profiles is the most Seek keeps."));
    }
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let id = (0u128..).map(|n| format!("p{:x}", ms + n)).find(|id| !s.gone.contains(id) && !s.list.iter().any(|p| p.id == *id)).unwrap();
    let name = tidy(name);
    let p = Profile {
        name: if name.is_empty() { format!("Profile {}", s.list.len() + 1) } else { name },
        color: if is_color(color) { color.into() } else { Profile::default().color },
        icon: icon.trim().chars().take(8).collect(),
        id,
    };
    let dir = dirs(h, &p.id).0;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make its folder: {e}"))?;
    if let Ok(json) = serde_json::to_vec_pretty(&starting_settings(&crate::settings::get(), &p.color)) {
        crate::store::write(&dir.join("settings.json"), &json);
    }
    let _ = std::fs::copy(crate::store::path("keys.json"), dir.join("keys.json"));
    s.list.push(p.clone());
    write(&h.roaming, &s)?;
    Ok(p)
}

pub fn edit(id: &str, name: Option<String>, color: Option<String>, icon: Option<String>) -> Result<(), String> {
    let h = here()?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    let p = s.list.iter_mut().find(|p| p.id == id).ok_or("That profile doesn't exist any more.")?;
    if let Some(n) = name.map(|n| tidy(&n)).filter(|n| !n.is_empty()) {
        p.name = n;
    }
    if let Some(c) = color.filter(|c| is_color(c)) {
        p.color = c;
    }
    if let Some(i) = icon {
        p.icon = i.trim().chars().take(8).collect();
    }
    write(&h.roaming, &s)
}

/// Deletes a profile and everything in it. Not the main one, and not one that's open.
pub fn delete(id: &str) -> Result<(), String> {
    let h = here()?;
    if id == MAIN {
        return Err("The first profile can't be deleted.".into());
    }
    if id == h.id {
        return Err("You're using this profile. Delete it from another one.".into());
    }
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    let at = s.list.iter().position(|p| p.id == id).ok_or("That profile doesn't exist any more.")?;
    let dir = dirs(h, id).0;
    // Held until it's off the list, so it can't be started in between.
    let held = lock(&dir);
    if held.is_none() && dir.exists() {
        return Err(format!("\u{201c}{}\u{201d} is open. Close its window first, then delete it.", s.list[at].name));
    }
    s.list.remove(at);
    s.gone.push(id.to_string());
    write(&h.roaming, &s)?;
    drop(held);
    if wipe(h, id) {
        s.gone.retain(|g| g != id);
        write(&h.roaming, &s)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_seeks_own_ids_become_folders() {
        assert!(valid("p19b3f00a1c2"));
        for bad in ["", "p", "main", "..", "p/..", "p..", "p\\x", "P1", "p1 ", "x1"] {
            assert!(!valid(bad), "{bad:?}");
        }
    }

    #[test]
    fn picks_the_asked_then_the_last_then_main() {
        let p = |id: &str| Profile { id: id.into(), ..Default::default() };
        let s = Saved { list: vec![p(MAIN), p("p1"), p("p2")], gone: vec![] };
        assert_eq!(choose(&args(&["seek.exe", "--profile", "p1"]), &s, "p2"), "p1");
        assert_eq!(choose(&args(&["seek.exe", "https://a.b"]), &s, "p2\n"), "p2");
        assert_eq!(choose(&args(&["seek.exe", "--profile", "main"]), &s, "p2"), MAIN);
        // Deleted, or nonsense: never a folder that isn't on the list.
        assert_eq!(choose(&args(&["seek.exe", "--profile", "../x"]), &s, "p9"), MAIN);
        assert_eq!(choose(&args(&["seek.exe", "--profile"]), &s, ""), MAIN);
    }

    #[test]
    fn a_new_profile_shares_the_look_but_no_data() {
        let mut from = crate::settings::Settings::default();
        from.theme = "dark".into();
        from.sync_folder = "C:\\OneDrive\\Seek".into();
        from.claude_control = true;
        from.upload_folders = vec!["C:\\Videos".into()];
        from.new_tab_look = "image".into();
        let s = starting_settings(&from, "#e5484d");
        assert_eq!((s.theme.as_str(), s.accent.as_str(), s.new_tab_look.as_str()), ("dark", "#e5484d", "gradient"));
        assert!(s.sync_folder.is_empty() && !s.claude_control && s.upload_folders.is_empty());
    }

    #[test]
    fn deleting_removes_only_that_profile() {
        let root = std::env::temp_dir().join(format!("seek-profiles-test-{}", std::process::id()));
        let h = Here { id: MAIN.into(), roaming: root.join("r"), local: root.join("l") };
        for id in ["p1", "p2"] {
            let (a, b) = dirs(&h, id);
            std::fs::create_dir_all(a).unwrap();
            std::fs::create_dir_all(b).unwrap();
        }
        assert!(wipe(&h, "p1"));
        assert!(wipe(&h, "..") && wipe(&h, MAIN));
        assert!(!dirs(&h, "p1").0.exists() && !dirs(&h, "p1").1.exists());
        assert!(dirs(&h, "p2").0.exists() && dirs(&h, "p2").1.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_list_always_has_main_and_survives_a_bad_file() {
        let root = std::env::temp_dir().join(format!("seek-profiles-list-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(LIST), b"{ nope").unwrap();
        assert_eq!(read(&root).list, vec![Profile::default()]);
        std::fs::write(root.join(LIST), br#"{"list":[{"id":"../../x","name":"bad"},{"id":"p1","name":"Work"}],"gone":[".."]}"#).unwrap();
        let s = read(&root);
        assert_eq!(s.list.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [MAIN, "p1"]);
        assert!(s.gone.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}

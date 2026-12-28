// Profiles, like Chrome's: each one is a whole Seek of its own, with its own
// tabs, history, bookmarks, passwords, cards, settings, extensions and logins.
//
// A profile is a separate seek.exe (`--profile <id>`) with its own data and
// WebView2 folders, so nothing can leak from one into another, and a profile
// that isn't open costs no memory at all. They take turns in one window (swap.rs). The first profile ("main") keeps
// using the folders Seek always had, so nothing moves for existing users.
//
//   %APPDATA%\app.seek.browser\profiles.json        the list, shared by all
//   %APPDATA%\app.seek.browser\profile-last.txt     the one used last
//   %APPDATA%\app.seek.browser\avatars\<id>.txt     a profile's own photo (small data URL)
//   %APPDATA%\app.seek.browser\profiles\<id>\       a profile's data
//   %LOCALAPPDATA%\app.seek.browser\profiles\<id>\  its WebView2 folder

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const MAIN: &str = "main";
const APP: &str = "app.seek.browser";
const LIST: &str = "profiles.json";
const LAST: &str = "profile-last.txt";
/// Held open for as long as a profile runs, so the others can tell.
const LOCK: &str = "profile.lock";
/// Small files the profiles leave each other when they change places (swap.rs).
const HERE_NOW: &str = "window-here.txt";
const AWAY: &str = "window-away.txt";
const LEAVE: &str = "window-leave.txt";
/// There from the moment a profile's Seek starts to close.
const CLOSING: &str = "closing.txt";
const MAX: usize = 20;
/// The new-tab picture inside a profile's data folder (commands::newtab_image_set).
const WALLPAPER: &str = "newtab-image.txt";
/// A look chosen from another profile, waiting for its owner to pick it up.
const NEXT: &str = "look-next.json";
/// A photo is cropped to 256 px by the interface, so this is generous.
const MAX_PHOTO: usize = 200_000;
const MAX_WALLPAPER: usize = 4_000_000;
const THEMES: &[&str] = &["system", "light", "dark", "time"];
const LOOKS: &[&str] = &["plain", "gradient", "dots", "aurora", "sunset", "paper", "own", "image"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub color: String,
    /// An emoji; empty shows initials.
    pub icon: String,
    /// "" (emoji or initials), "photo", or "art:<name>" (ui/avatars).
    pub avatar: String,
    /// Up to two letters; empty takes the name's first one.
    pub initials: String,
    /// Behind initials: "" (a tint of the colour), "#rrggbb" or "g1".."g8".
    pub bg: String,
    pub about: String,
    pub favorite: bool,
    /// Goes up with every new photo, so windows know to redraw.
    pub pic: u64,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            id: MAIN.into(),
            name: "Personal".into(),
            color: "#5b6cff".into(),
            icon: String::new(),
            avatar: String::new(),
            initials: String::new(),
            bg: String::new(),
            about: String::new(),
            favorite: false,
            pic: 0,
        }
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
    /// Open, but no window of it can be seen.
    pub away: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub current: String,
    pub list: Vec<Row>,
}

/// What the profile editor sends.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Draft {
    pub name: String,
    pub color: String,
    pub icon: String,
    pub avatar: String,
    pub initials: String,
    pub bg: String,
    pub about: String,
    /// A new photo (data URL); none keeps the one there is.
    pub photo: Option<String>,
    /// Only what was changed.
    pub theme: Option<String>,
    pub new_tab_look: Option<String>,
    pub wallpaper: Option<String>,
}

/// The part of a profile's settings the editor changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub theme: Option<String>,
    pub new_tab_look: Option<String>,
    pub accent: Option<String>,
    /// Spaces still wearing this colour take the new accent.
    pub old_accent: Option<String>,
    /// The new-tab picture was replaced.
    pub picture: bool,
}

impl Look {
    pub fn is_empty(&self) -> bool {
        *self == Look::default()
    }

    /// A later choice on top of one still waiting.
    fn then(self, next: Look) -> Look {
        Look {
            theme: next.theme.or(self.theme),
            new_tab_look: next.new_tab_look.or(self.new_tab_look),
            accent: next.accent.or(self.accent),
            old_accent: self.old_accent.or(next.old_accent),
            picture: self.picture || next.picture,
        }
    }

    /// Drops anything that isn't a value Seek knows (the file could be edited).
    fn checked(mut self) -> Look {
        self.theme = self.theme.filter(|t| THEMES.contains(&t.as_str()));
        self.new_tab_look = self.new_tab_look.filter(|l| LOOKS.contains(&l.as_str()));
        self.accent = self.accent.filter(|c| is_color(c));
        self.old_accent = self.old_accent.filter(|c| is_color(c));
        self
    }

    /// As a settings patch.
    pub fn patch(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for (k, v) in [("theme", &self.theme), ("newTabLook", &self.new_tab_look), ("accent", &self.accent)] {
            if let Some(v) = v {
                m.insert(k.into(), v.clone().into());
            }
        }
        m.into()
    }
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
    // Only as the first word: a link clicked elsewhere can't carry it along.
    let asked = args.get(1).filter(|a| *a == "--profile").and_then(|_| args.get(2)).map(String::as_str);
    [asked, Some(last.trim())]
        .into_iter()
        .flatten()
        .find(|id| saved.list.iter().any(|p| p.id == *id))
        .unwrap_or(MAIN)
        .to_string()
}

/// Settles which profile this Seek is. First thing in main(), before any file is read.
pub fn init(args: &[String]) {
    let dir = |d: Option<PathBuf>| d.unwrap_or_else(std::env::temp_dir).join(APP);
    let (roaming, local) = match crate::bench::data_dir() {
        Some(d) => (d.clone(), d.join("local")),
        None => (dir(crate::os::data()), dir(crate::os::local())),
    };
    // Test copies (SEEK_DATA_DIR) are just "main", unless SEEK_TEST_PROFILES is set.
    let id = if off() {
        MAIN.to_string()
    } else {
        choose(args, &read(&roaming), &std::fs::read_to_string(roaming.join(LAST)).unwrap_or_default())
    };
    let _ = HERE.set(Here { id, roaming, local });
}

/// A test copy must never touch the real list.
fn off() -> bool {
    crate::bench::data_dir().is_some() && !crate::bench::test_profiles()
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

/// Where what all profiles share is.
pub fn root() -> Option<PathBuf> {
    HERE.get().map(|h| h.roaming.clone())
}

/// This profile's WebView2 folder (None: Tauri's usual one).
pub fn webview_dir() -> Option<PathBuf> {
    HERE.get().filter(|h| h.id != MAIN).map(|h| dirs(h, &h.id).1)
}

/// The name single-instance goes by, so each profile can have its own Seek open.
pub fn instance_name() -> Option<String> {
    if crate::bench::test_profiles() {
        return Some(format!("{APP}.test.{}", current()));
    }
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
    let f = o.open(dir.join(LOCK)).ok()?;
    // Elsewhere any program may open the file, so the lock is a real lock.
    #[cfg(not(windows))]
    f.try_lock().ok()?;
    Some(f)
}

fn is_open(h: &Here, id: &str) -> bool {
    if id == h.id {
        return true;
    }
    let dir = dirs(h, id).0;
    dir.join(LOCK).exists() && lock(&dir).is_none()
}

fn all_away(h: &Here, id: &str) -> bool {
    std::fs::read_to_string(dirs(h, id).0.join(AWAY)).is_ok_and(|t| t == "all")
}

pub fn runs(id: &str) -> bool {
    here().is_ok_and(|h| is_open(h, id))
}

/// Open, with every window where you left it.
pub fn shows(id: &str) -> bool {
    here().is_ok_and(|h| !dirs(h, id).0.join(AWAY).exists() && is_open(h, id))
}

/// Another profile has a window you can see.
pub fn others_show() -> bool {
    here().is_ok_and(|h| read(&h.roaming).list.iter().any(|p| p.id != h.id && is_open(h, &p.id) && !all_away(h, &p.id)))
}

/// This profile has windows out of sight: all of them, or some still show (true).
pub fn set_away(some_show: Option<bool>) {
    let Ok(h) = here() else { return };
    let file = dirs(h, &h.id).0.join(AWAY);
    match some_show {
        None => drop(std::fs::remove_file(file)),
        Some(some) => {
            let text = if some { "some" } else { "all" };
            if std::fs::read_to_string(&file).ok().as_deref() != Some(text) {
                let _ = std::fs::write(file, text);
            }
        }
    }
}

/// This profile's window is on screen, for the one that asked for it.
pub fn set_here() {
    if let Ok(h) = here() {
        let _ = std::fs::write(dirs(h, &h.id).0.join(HERE_NOW), "");
    }
}

pub fn clear_here(id: &str) {
    if let Ok(h) = here() {
        let _ = std::fs::remove_file(dirs(h, id).0.join(HERE_NOW));
    }
}

pub fn is_here(id: &str) -> bool {
    here().is_ok_and(|h| dirs(h, id).0.join(HERE_NOW).exists())
}

/// Another profile asked this one, out of sight, to close. True once.
pub fn take_leave() -> bool {
    here().is_ok_and(|h| std::fs::remove_file(dirs(h, &h.id).0.join(LEAVE)).is_ok())
}

/// After single-instance let this Seek start: marks the profile as open and
/// clears away what deleted profiles left behind.
pub fn started() {
    if off() {
        return;
    }
    let Some(h) = HERE.get() else { return };
    set_away(None); // left by a crash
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

static GOING: AtomicBool = AtomicBool::new(false);

/// This Seek has started to close. It still answers for its profile until it is
/// gone, so one started now has to wait (`wait_for_last`) instead of handing over to it.
pub fn closing() {
    GOING.store(true, Ordering::SeqCst);
    if let Some(h) = HERE.get().filter(|_| !off()) {
        let _ = std::fs::write(dirs(h, &h.id).0.join(CLOSING), "");
    }
}

pub fn is_closing() -> bool {
    GOING.load(Ordering::SeqCst)
}

/// Opened again right after it was closed: waits until the Seek before is really
/// gone (its tabs written, its lock free). Right after `init`.
pub fn wait_for_last() {
    if let Some(h) = HERE.get().filter(|_| !off()) {
        wait_until_gone(&dirs(h, &h.id).0, std::time::Duration::from_secs(15));
    }
}

fn wait_until_gone(dir: &Path, patience: std::time::Duration) {
    let note = dir.join(CLOSING);
    let since = std::time::Instant::now();
    // Whoever waits beside this one may take the note away: then it's over too.
    while note.exists() && lock(dir).is_none() && since.elapsed() < patience {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let _ = std::fs::remove_file(note);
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
        return View { current: MAIN.into(), list: vec![Row { profile: Profile::default(), open: true, away: false, photo: None }] };
    };
    let list = read(&h.roaming)
        .list
        .into_iter()
        .map(|profile| {
            let photo = (profile.avatar == "photo").then(|| photo_of(&h.roaming, &profile.id)).flatten();
            let open = is_open(h, &profile.id);
            Row { open, away: open && all_away(h, &profile.id), photo, profile }
        })
        .collect();
    View { current: h.id.clone(), list }
}

/// Opens a profile's Seek, or brings it forward when it's already open
/// (its own single-instance does that). `place`: where its window goes.
pub fn open(id: &str, place: Option<crate::swap::Place>) -> Result<(), String> {
    let h = here()?;
    if !read(&h.roaming).list.iter().any(|p| p.id == id) {
        return Err("That profile doesn't exist any more.".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut seek = std::process::Command::new(exe);
    seek.args(["--profile", id]);
    if let Some(p) = place {
        seek.args(["--place", &p.text()]);
    }
    seek.spawn().map(|_| ()).map_err(|e| format!("Couldn't open it: {e}"))
}

fn tidy(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

fn is_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_avatar(a: &str) -> bool {
    a.is_empty() || a == "photo" || a.strip_prefix("art:").map_or(false, |n| !n.is_empty() && n.len() <= 20 && n.bytes().all(|b| b.is_ascii_lowercase()))
}

fn is_bg(b: &str) -> bool {
    b.is_empty() || is_color(b) || matches!(b.as_bytes(), [b'g', b'1'..=b'8'])
}

/// A base64 picture of one of these kinds, and nothing else: it goes straight
/// into the interface.
fn is_picture(data: &str, kinds: &[&str], max: usize) -> bool {
    data.len() <= max
        && kinds.iter().any(|k| {
            data.strip_prefix("data:image/")
                .and_then(|d| d.strip_prefix(k))
                .and_then(|d| d.strip_prefix(";base64,"))
                .map_or(false, |b| !b.is_empty() && b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
        })
}

fn photo_file(root: &Path, id: &str) -> PathBuf {
    root.join("avatars").join(format!("{id}.txt"))
}

fn photo_of(root: &Path, id: &str) -> Option<String> {
    std::fs::read_to_string(photo_file(root, id)).ok().filter(|d| is_picture(d, &["webp", "png", "jpeg"], MAX_PHOTO))
}

fn put(file: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::store::write(file, text.as_bytes());
    if std::fs::read(file).ok().as_deref() == Some(text.as_bytes()) { Ok(()) } else { Err("Couldn't save that. Is the disk full?".into()) }
}

/// Refuses what the interface should never send, before anything is written.
fn check(d: &Draft) -> Result<(), String> {
    if d.photo.as_deref().map_or(false, |p| !is_picture(p, &["webp", "png", "jpeg"], MAX_PHOTO)) {
        return Err("That photo can't be used.".into());
    }
    if d.wallpaper.as_deref().map_or(false, |p| !is_picture(p, &["jpeg"], MAX_WALLPAPER)) {
        return Err("That wallpaper can't be used.".into());
    }
    Ok(())
}

/// The draft's choices onto a profile (photo and look are files, done apart).
fn fill(p: &mut Profile, d: &Draft) {
    let name = tidy(&d.name, 30);
    if !name.is_empty() {
        p.name = name;
    }
    if is_color(&d.color) {
        p.color = d.color.clone();
    }
    p.icon = d.icon.trim().chars().take(16).collect();
    p.avatar = if is_avatar(&d.avatar) { d.avatar.clone() } else { String::new() };
    p.initials = d.initials.chars().filter(|c| !c.is_whitespace()).take(2).collect();
    p.bg = if is_bg(&d.bg) { d.bg.clone() } else { String::new() };
    p.about = tidy(&d.about, 80);
}

/// Writes or removes the photo to match the profile.
fn keep_photo(root: &Path, p: &mut Profile, new: Option<&str>) -> Result<(), String> {
    let file = photo_file(root, &p.id);
    if p.avatar != "photo" {
        let _ = std::fs::remove_file(file);
        return Ok(());
    }
    if let Some(data) = new {
        put(&file, data)?;
        p.pic += 1;
    } else if !file.exists() {
        p.avatar = String::new();
    }
    Ok(())
}

/// What a new profile starts with: the look and habits of the one it was made
/// from. Never anything that ties it to that one's data (its sync folder would
/// merge the two profiles' bookmarks), and agents stay out until invited.
fn starting_settings(from: &crate::settings::Settings, color: &str) -> crate::settings::Settings {
    let mut s = from.clone();
    s.accent = color.into();
    s.skin = String::new(); // its look comes along, taking it off doesn't
    s.sync_folder = String::new();
    s.sync_history = false;
    s.claude_control = false;
    s.upload_folders = vec![];
    s.claude_url = crate::settings::Settings::default().claude_url; // may name a chat of theirs
    if s.new_tab_look == "image" {
        s.new_tab_look = "gradient".into(); // the picture itself stays behind
    }
    s
}

fn new_id(s: &Saved) -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    (0u128..).map(|n| format!("p{:x}", ms + n)).find(|id| !s.gone.contains(id) && !s.list.iter().any(|p| p.id == *id)).unwrap()
}

fn write_settings(dir: &Path, s: &crate::settings::Settings) -> Result<(), String> {
    put(&dir.join("settings.json"), &serde_json::to_string_pretty(s).map_err(|e| e.to_string())?)
}

pub fn add(draft: &Draft) -> Result<Profile, String> {
    let h = here()?;
    check(draft)?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    if s.list.len() >= MAX {
        return Err(format!("{MAX} profiles is the most Seek keeps."));
    }
    let mut p = Profile { id: new_id(&s), name: format!("Profile {}", s.list.len() + 1), ..Default::default() };
    fill(&mut p, draft);
    let dir = dirs(h, &p.id).0;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make its folder: {e}"))?;
    let mut settings = starting_settings(&crate::settings::get(), &p.color);
    if let Some(t) = draft.theme.as_ref().filter(|t| THEMES.contains(&t.as_str())) {
        settings.theme = t.clone();
    }
    if let Some(l) = draft.new_tab_look.as_ref().filter(|l| LOOKS.contains(&l.as_str())) {
        settings.new_tab_look = l.clone();
    }
    if let Some(w) = &draft.wallpaper {
        put(&dir.join(WALLPAPER), w)?;
    } else if settings.new_tab_look == "image" {
        // "Your picture" without choosing one: the one from here.
        if std::fs::copy(crate::store::path(WALLPAPER), dir.join(WALLPAPER)).is_err() {
            settings.new_tab_look = "gradient".into();
        }
    }
    write_settings(&dir, &settings)?;
    let _ = std::fs::copy(crate::store::path("keys.json"), dir.join("keys.json"));
    keep_photo(&h.roaming, &mut p, draft.photo.as_deref())?;
    s.list.push(p.clone());
    write(&h.roaming, &s)?;
    Ok(p)
}

/// Saves the editor's choices. For the profile running here the look comes
/// back to be applied now; for any other it waits in its folder.
pub fn edit(id: &str, draft: &Draft) -> Result<Look, String> {
    let h = here()?;
    check(draft)?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    let p = s.list.iter_mut().find(|p| p.id == id).ok_or("That profile doesn't exist any more.")?;
    let was = p.color.clone();
    fill(p, draft);
    keep_photo(&h.roaming, p, draft.photo.as_deref())?;
    let mut look = Look { theme: draft.theme.clone(), new_tab_look: draft.new_tab_look.clone(), ..Default::default() };
    if p.color != was {
        look.accent = Some(p.color.clone());
        look.old_accent = Some(was);
    }
    let dir = dirs(h, id).0;
    if let Some(w) = &draft.wallpaper {
        put(&dir.join(WALLPAPER), w)?;
        look.picture = true;
    }
    let look = look.checked();
    write(&h.roaming, &s)?;
    if id == h.id {
        return Ok(look);
    }
    if !look.is_empty() {
        leave(&dir, look)?;
    }
    Ok(Look::default())
}

fn waiting(dir: &Path) -> Option<Look> {
    let bytes = std::fs::read(dir.join(NEXT)).ok()?;
    serde_json::from_slice::<Look>(&bytes).ok().map(Look::checked)
}

fn leave(dir: &Path, look: Look) -> Result<(), String> {
    let all = waiting(dir).unwrap_or_default().then(look);
    put(&dir.join(NEXT), &serde_json::to_string(&all).map_err(|e| e.to_string())?)
}

/// A look another profile left for this one, taken once.
pub fn take_look() -> Option<Look> {
    let h = here().ok()?;
    let dir = dirs(h, &h.id).0;
    let look = waiting(&dir);
    let _ = std::fs::remove_file(dir.join(NEXT));
    look.filter(|l| !l.is_empty())
}

/// True when the list changed since the last time this asked.
pub fn list_changed() -> bool {
    static SEEN: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);
    let Ok(h) = here() else { return false };
    let at = std::fs::metadata(h.roaming.join(LIST)).and_then(|m| m.modified()).ok();
    std::mem::replace(&mut *SEEN.lock().unwrap(), at) != at
}

/// A profile's settings as they will be once it has picked up anything waiting.
fn settings_of(h: &Here, id: &str) -> crate::settings::Settings {
    if id == h.id {
        return crate::settings::get();
    }
    let dir = dirs(h, id).0;
    let mut s: crate::settings::Settings =
        std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if let Some(l) = waiting(&dir) {
        s.theme = l.theme.unwrap_or(s.theme);
        s.new_tab_look = l.new_tab_look.unwrap_or(s.new_tab_look);
        s.accent = l.accent.unwrap_or(s.accent);
    }
    s
}

/// What the editor starts from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookView {
    pub theme: String,
    pub new_tab_look: String,
    pub wallpaper: Option<String>,
}

pub fn look(id: &str) -> Result<LookView, String> {
    let h = here()?;
    if !read(&h.roaming).list.iter().any(|p| p.id == id) {
        return Err("That profile doesn't exist any more.".into());
    }
    let s = settings_of(h, id);
    let wallpaper = std::fs::read_to_string(dirs(h, id).0.join(WALLPAPER)).ok().filter(|d| is_picture(d, &["jpeg"], MAX_WALLPAPER));
    Ok(LookView { theme: s.theme, new_tab_look: s.new_tab_look, wallpaper })
}

pub fn favorite(id: &str, on: bool) -> Result<(), String> {
    let h = here()?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    s.list.iter_mut().find(|p| p.id == id).ok_or("That profile doesn't exist any more.")?.favorite = on;
    write(&h.roaming, &s)
}

/// The list in a new order; it has to name every profile exactly once.
fn sorted(list: &[Profile], ids: &[String]) -> Option<Vec<Profile>> {
    if ids.len() != list.len() {
        return None;
    }
    let mut left = list.to_vec();
    ids.iter().map(|id| left.iter().position(|p| p.id == *id).map(|i| left.remove(i))).collect()
}

pub fn reorder(ids: &[String]) -> Result<(), String> {
    let h = here()?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    s.list = sorted(&s.list, ids).ok_or("The profiles changed meanwhile. Try again.")?;
    write(&h.roaming, &s)
}

/// Copies what makes a profile look and behave as it does: its settings (less
/// anything tied to its data), shortcut keys and pictures. These files by name
/// and nothing else, so no cookie, history entry or password can come along.
fn copy_setup(from: &Path, to: &Path, settings: &crate::settings::Settings) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("Couldn't make its folder: {e}"))?;
    let mut s = starting_settings(settings, &settings.accent);
    if settings.new_tab_look == "image" && std::fs::copy(from.join(WALLPAPER), to.join(WALLPAPER)).is_ok() {
        s.new_tab_look = "image".into();
    }
    let _ = std::fs::copy(from.join("keys.json"), to.join("keys.json"));
    write_settings(to, &s)
}

pub fn duplicate(id: &str) -> Result<Profile, String> {
    let h = here()?;
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    if s.list.len() >= MAX {
        return Err(format!("{MAX} profiles is the most Seek keeps."));
    }
    let at = s.list.iter().position(|p| p.id == id).ok_or("That profile doesn't exist any more.")?;
    let mut p = s.list[at].clone();
    p.id = new_id(&s);
    p.name = format!("{} copy", tidy(&p.name, 25));
    p.favorite = false;
    copy_setup(&dirs(h, id).0, &dirs(h, &p.id).0, &settings_of(h, id))?;
    if p.avatar == "photo" {
        let photo = photo_of(&h.roaming, id);
        keep_photo(&h.roaming, &mut p, photo.as_deref())?;
    }
    s.list.insert(at + 1, p.clone());
    write(&h.roaming, &s)?;
    Ok(p)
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
    let dir = dirs(h, id).0;
    // Only waiting out of sight: it closes first.
    if valid(id) && is_open(h, id) && all_away(h, id) {
        let _ = std::fs::write(dir.join(LEAVE), "");
        for _ in 0..80 {
            if !is_open(h, id) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    let _edit = EDIT.lock().unwrap();
    let mut s = read(&h.roaming);
    let at = s.list.iter().position(|p| p.id == id).ok_or("That profile doesn't exist any more.")?;
    // Held until it's off the list, so it can't be started in between.
    let held = lock(&dir);
    if held.is_none() && dir.exists() {
        return Err(format!("\u{201c}{}\u{201d} is open. Close its window first, then delete it.", s.list[at].name));
    }
    s.list.remove(at);
    s.gone.push(id.to_string());
    write(&h.roaming, &s)?;
    drop(held);
    let _ = std::fs::remove_file(photo_file(&h.roaming, id));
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
    fn waits_for_a_seek_that_is_closing() {
        let ms = std::time::Duration::from_millis;
        let dir = std::env::temp_dir().join(format!("seek-closing-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wait = |patience| {
            let t = std::time::Instant::now();
            wait_until_gone(&dir, patience);
            t.elapsed()
        };
        let held = lock(&dir).unwrap();
        // It runs and isn't closing: nothing to wait for (single-instance takes it from there).
        assert!(wait(ms(3000)) < ms(1000));
        // It is closing: until its lock is free.
        std::fs::write(dir.join(CLOSING), "").unwrap();
        let end = std::thread::spawn(move || {
            std::thread::sleep(ms(300));
            drop(held);
        });
        let took = wait(ms(10_000));
        assert!(took >= ms(250) && took < ms(5000), "{took:?}");
        assert!(!dir.join(CLOSING).exists());
        end.join().unwrap();
        // It hangs: not for ever.
        let _held = lock(&dir).unwrap();
        std::fs::write(dir.join(CLOSING), "").unwrap();
        assert!(wait(ms(200)) < ms(3000));
        drop(_held);
        let _ = std::fs::remove_dir_all(dir);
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
    fn a_list_from_1_9_1_still_reads() {
        let p: Profile = serde_json::from_str(r##"{"id":"p1","name":"Work","color":"#e5484d","icon":"x"}"##).unwrap();
        assert_eq!((p.name.as_str(), p.icon.as_str(), p.avatar.as_str(), p.favorite), ("Work", "x", "", false));
    }

    #[test]
    fn only_real_pictures_and_known_choices_are_kept() {
        assert!(is_picture("data:image/webp;base64,UklGRg==", &["webp"], 100));
        for bad in ["data:image/svg+xml;base64,AAAA", "data:image/webp;base64,", "data:image/webp;base64,AA\"onerror=", "https://a.b/c.png", "data:image/webp;base64,AAAAAAAA"] {
            assert!(!is_picture(bad, &["webp"], 30), "{bad}");
        }
        assert!(check(&Draft { photo: Some("data:text/html;base64,AAAA".into()), ..Default::default() }).is_err());
        let mut p = Profile::default();
        fill(&mut p, &Draft { avatar: "art:../x".into(), bg: "url(x)".into(), initials: " a b c ".into(), color: "red".into(), ..Default::default() });
        assert_eq!((p.avatar.as_str(), p.bg.as_str(), p.initials.as_str(), p.name.as_str(), p.color.as_str()), ("", "", "ab", "Personal", "#5b6cff"));
        assert!(is_avatar("art:fox") && is_bg("g8") && !is_bg("g9"));
    }

    #[test]
    fn reordering_keeps_every_profile() {
        let p = |id: &str| Profile { id: id.into(), ..Default::default() };
        let list = vec![p(MAIN), p("p1"), p("p2")];
        let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let got = sorted(&list, &ids(&["p2", MAIN, "p1"])).unwrap();
        assert_eq!(got.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["p2", MAIN, "p1"]);
        for bad in [&["p1", "p2"][..], &["p1", "p1", "p2"], &[MAIN, "p1", "p9"]] {
            assert!(sorted(&list, &ids(bad)).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn duplicating_copies_the_setup_and_no_data() {
        let root = std::env::temp_dir().join(format!("seek-profiles-copy-{}", std::process::id()));
        let (from, to) = (root.join("from"), root.join("to"));
        std::fs::create_dir_all(from.join("extensions")).unwrap();
        for f in ["keys.json", "newtab-image.txt", "history.jsonl", "passwords.bin", "cards.bin", "bookmarks.json", "session.json", "sites.json", "permissions.json", "shortcuts.json", "sync-key.bin"] {
            std::fs::write(from.join(f), b"secret").unwrap();
        }
        let mut s = crate::settings::Settings::default();
        s.new_tab_look = "image".into();
        s.sync_folder = "C:\\OneDrive".into();
        copy_setup(&from, &to, &s).unwrap();
        let mut got: Vec<String> = std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        got.sort();
        assert_eq!(got, ["keys.json", "newtab-image.txt", "settings.json"]);
        let new: crate::settings::Settings = serde_json::from_slice(&std::fs::read(to.join("settings.json")).unwrap()).unwrap();
        assert!(new.sync_folder.is_empty() && new.new_tab_look == "image");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_waiting_look_adds_up_and_is_checked() {
        let dir = std::env::temp_dir().join(format!("seek-profiles-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let some = |s: &str| Some(s.to_string());
        leave(&dir, Look { theme: some("dark"), accent: some("#111111"), old_accent: some("#5b6cff"), ..Default::default() }).unwrap();
        leave(&dir, Look { accent: some("#222222"), old_accent: some("#111111"), ..Default::default() }).unwrap();
        let l = waiting(&dir).unwrap();
        assert_eq!((l.theme.clone(), l.accent.clone(), l.old_accent.clone()), (some("dark"), some("#222222"), some("#5b6cff")));
        assert_eq!(l.patch(), serde_json::json!({ "theme": "dark", "accent": "#222222" }));
        std::fs::write(dir.join(NEXT), br#"{"theme":"pink","accent":"url(x)","syncFolder":"C:"}"#).unwrap();
        assert!(waiting(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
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

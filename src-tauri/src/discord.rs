// Discord Rich Presence: your Discord profile says you're using Seek. Off until
// you turn it on (Settings › Privacy), because everyone on Discord who can see
// your profile sees it.
//
// Discord's own app does the talking to Discord: Seek only hands it a few words
// through the small local pipe it opens on this computer. No login, no key.
//
// What may be said is a list, not a guess: a site is named only if it is in
// SITES, a page's title only on the parts of it given there (a video, a game)
// and only if that is turned on too. Every other page, a private tab or an AI
// agent's tab is "Browsing the web".

use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Runtime};

/// Seek's app at Discord (its name is what Discord shows). Public, not a secret.
const APP_ID: &str = "1588042247377518664";
const LOGO: &str = "https://seek.lu/discord-logo.png";

/// Discord takes about five changes in 20 seconds. Also how long a title has to
/// stay the same: just after a click it can still be the page before's.
const LOOK: Duration = Duration::from_secs(5);
/// How long until Seek looks again whether Discord is open.
const RETRY: Duration = Duration::from_secs(20);
/// How long Discord may take to answer.
const PATIENCE: Duration = Duration::from_secs(3);

// Discord's own numbers for the word in front.
const PLAYING: u8 = 0;
const LISTENING: u8 = 2;
const WATCHING: u8 = 3;

struct Site {
    host: &'static str,
    name: &'static str,
    kind: u8,
    /// The paths whose titles may be shown.
    titles: &'static [&'static str],
}

const fn site(host: &'static str, name: &'static str, kind: u8, titles: &'static [&'static str]) -> Site {
    Site { host, name, kind, titles }
}

/// Hosts without "www.". Only the host itself counts, not what's below it
/// (studio.youtube.com). Nothing here that says something private about you.
const SITES: &[Site] = &[
    site("youtube.com", "YouTube", WATCHING, &["/watch", "/shorts/"]),
    site("twitch.tv", "Twitch", WATCHING, &["/videos/"]),
    site("netflix.com", "Netflix", WATCHING, &[]),
    site("disneyplus.com", "Disney+", WATCHING, &[]),
    site("primevideo.com", "Prime Video", WATCHING, &[]),
    site("crunchyroll.com", "Crunchyroll", WATCHING, &["/watch/", "/series/"]),
    site("music.youtube.com", "YouTube Music", LISTENING, &["/watch"]),
    site("open.spotify.com", "Spotify", LISTENING, &["/track/", "/album/", "/artist/"]),
    site("music.apple.com", "Apple Music", LISTENING, &[]),
    site("soundcloud.com", "SoundCloud", LISTENING, &[]),
    site("chess.com", "Chess.com", PLAYING, &["/game/", "/play", "/puzzles", "/analysis", "/lessons"]),
    site("lichess.org", "Lichess", PLAYING, &["/training", "/analysis"]),
    site("roblox.com", "Roblox", PLAYING, &["/games/"]),
    site("geoguessr.com", "GeoGuessr", PLAYING, &[]),
    site("github.com", "GitHub", PLAYING, &[]),
    site("wikipedia.org", "Wikipedia", PLAYING, &[]),
    site("makerworld.com", "MakerWorld", PLAYING, &[]),
    site("printables.com", "Printables", PLAYING, &[]),
];

/// The page in front, as far as this file needs it.
#[derive(Clone, Default, PartialEq)]
struct Page {
    url: String,
    title: String,
    /// Private, an AI agent's, or not there: nothing about it is said.
    hidden: bool,
    loading: bool,
}

/// What Discord is told, without the time.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    kind: u8,
    details: String,
    state: Option<&'static str>,
}

fn browsing() -> Said {
    Said { kind: PLAYING, details: "Browsing the web".into(), state: None }
}

/// `settled`: the page was the same the last time Seek looked.
fn say(page: &Page, sites: bool, titles: bool, settled: bool) -> Said {
    let Some((site, path)) = known(page).filter(|_| sites) else { return browsing() };
    let title = tidy(&page.title, site.name);
    let may = titles && settled && !page.loading && site.titles.iter().any(|t| path.starts_with(t));
    if may && title.chars().count() >= 2 && title != site.name {
        Said { kind: site.kind, details: title, state: Some(site.name) }
    } else {
        Said { kind: site.kind, details: site.name.into(), state: None }
    }
}

fn known(page: &Page) -> Option<(&'static Site, String)> {
    if page.hidden {
        return None;
    }
    let url = tauri::Url::parse(&page.url).ok()?;
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() {
        return None;
    }
    let host = url.host_str()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    // Wikipedia's languages are hosts of their own.
    let host = host.strip_suffix(".wikipedia.org").map_or(host, |_| "wikipedia.org");
    let site = SITES.iter().find(|s| s.host == host)?;
    Some((site, url.path().to_string()))
}

/// "(514) A video - YouTube" is "A video", at the length Discord takes.
fn tidy(title: &str, site: &str) -> String {
    let mut t = title.trim();
    if let Some((n, rest)) = t.strip_prefix('(').and_then(|r| r.split_once(')')) {
        if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '+') {
            t = rest.trim_start();
        }
    }
    for dash in [" - ", " | ", " – ", " — "] {
        if let Some(rest) = t.strip_suffix(site).and_then(|r| r.strip_suffix(dash)) {
            t = rest.trim_end();
        }
    }
    if t.chars().count() > 120 {
        return t.chars().take(119).collect::<String>() + "…";
    }
    t.into()
}

fn activity(said: &Said, since: u64) -> Value {
    let mut a = json!({
        "type": said.kind,
        "details": said.details,
        "timestamps": { "start": since },
        "assets": { "large_image": LOGO, "large_text": "Seek Browser" },
        // Which line stands behind "Watching" in the list of friends: the app's
        // name (0), the state (1) or the details (2). The site's name if there is one.
        "status_display_type": if said.state.is_some() { 1 } else if *said == browsing() { 0 } else { 2 },
    });
    if let Some(s) = said.state {
        a["state"] = s.into();
    }
    a
}

// ---- Discord's pipe: a number for the kind, a number for the length, JSON

const HELLO: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(not(windows))]
type Pipe = std::os::unix::net::UnixStream;

struct Discord {
    pipe: Pipe,
    count: u64,
}

fn broken(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

impl Discord {
    fn connect() -> io::Result<Self> {
        Self::greet(open()?)
    }

    fn greet(pipe: Pipe) -> io::Result<Self> {
        let mut d = Discord { pipe, count: 0 };
        d.send(HELLO, &json!({ "v": 1, "client_id": APP_ID }))?;
        d.answer(|v| v["evt"] == "READY")?;
        Ok(d)
    }

    /// None takes the status away.
    fn show(&mut self, activity: Option<Value>) -> io::Result<()> {
        self.count += 1;
        let nonce = self.count.to_string();
        self.send(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": nonce, "args": { "pid": std::process::id(), "activity": activity } }))?;
        let v = self.answer(|v| v["nonce"] == nonce.as_str())?;
        if v["evt"] == "ERROR" {
            return Err(broken(v["data"]["message"].as_str().unwrap_or("refused")));
        }
        Ok(())
    }

    fn send(&mut self, kind: u32, v: &Value) -> io::Result<()> {
        let text = v.to_string();
        // In one piece: Discord reads a message at a time.
        let mut all = Vec::with_capacity(8 + text.len());
        all.extend_from_slice(&kind.to_le_bytes());
        all.extend_from_slice(&(text.len() as u32).to_le_bytes());
        all.extend_from_slice(text.as_bytes());
        self.pipe.write_all(&all)
    }

    /// Reads until the message that is waited for.
    fn answer(&mut self, is_it: impl Fn(&Value) -> bool) -> io::Result<Value> {
        for _ in 0..20 {
            let mut head = [0u8; 8];
            self.read(&mut head)?;
            let kind = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
            let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            if len > 64 * 1024 {
                return Err(broken("too long"));
            }
            let mut text = vec![0u8; len];
            self.read(&mut text)?;
            let v: Value = serde_json::from_slice(&text).unwrap_or_default();
            match kind {
                CLOSE => return Err(broken(v["message"].as_str().unwrap_or("closed"))),
                PING => self.send(PONG, &v)?,
                _ if is_it(&v) => return Ok(v),
                _ => {}
            }
        }
        Err(broken("no answer"))
    }

    #[cfg(not(windows))]
    fn read(&mut self, to: &mut [u8]) -> io::Result<()> {
        self.pipe.read_exact(to) // with the time limit from open()
    }

    /// A pipe on Windows has no time limit of its own, so only what has arrived is read.
    #[cfg(windows)]
    fn read(&mut self, to: &mut [u8]) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, System::Pipes::PeekNamedPipe};
        let until = std::time::Instant::now() + PATIENCE;
        let mut done = 0;
        while done < to.len() {
            let mut there = 0u32;
            // SAFETY: the handle is this open pipe's, and `there` outlives the call.
            unsafe { PeekNamedPipe(HANDLE(self.pipe.as_raw_handle()), None, 0, None, Some(&mut there), None) }.map_err(io::Error::other)?;
            if there > 0 {
                let end = to.len().min(done + there as usize);
                match self.pipe.read(&mut to[done..end])? {
                    0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                    n => done += n,
                }
            } else if std::time::Instant::now() > until {
                return Err(io::ErrorKind::TimedOut.into());
            } else {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
fn open() -> io::Result<Pipe> {
    use std::os::windows::fs::OpenOptionsExt;
    // Whoever is at the other end may see who Seek runs as, not act as it.
    const SECURITY_IDENTIFICATION: u32 = 1 << 16;
    let try_one = |n| std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(format!(r"\\.\pipe\discord-ipc-{n}"));
    (0..10).find_map(|n| try_one(n).ok()).ok_or_else(|| io::ErrorKind::NotFound.into())
}

#[cfg(not(windows))]
fn open() -> io::Result<Pipe> {
    let dirs = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(std::env::var_os).map(std::path::PathBuf::from).chain(["/tmp".into()]);
    for dir in dirs {
        // Discord from Flatpak and Snap keeps it in a folder of its own.
        for sub in ["", "app/com.discordapp.Discord", "snap.discord"] {
            for n in 0..10 {
                if let Ok(s) = Pipe::connect(dir.join(sub).join(format!("discord-ipc-{n}"))) {
                    s.set_read_timeout(Some(PATIENCE))?;
                    s.set_write_timeout(Some(PATIENCE))?;
                    return Ok(s);
                }
            }
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

// ---- while it is on

static RUNNING: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();
static ENDING: AtomicBool = AtomicBool::new(false);

fn wanted() -> bool {
    !ENDING.load(Ordering::SeqCst) && !APP_ID.is_empty() && crate::settings::get().discord_presence
}

/// Starts or stops it, as Settings say. While it's off nothing of it runs.
pub fn sync<R: Runtime>(app: &AppHandle<R>) {
    let mut running = RUNNING.lock().unwrap();
    if *running {
        WAKE.notify_all();
    } else if wanted() {
        *running = true;
        let app = app.clone();
        std::thread::spawn(move || run(&app));
    }
}

fn page<R: Runtime>(app: &AppHandle<R>) -> Page {
    crate::browser::with(app, |b| {
        let Some(t) = b.active.and_then(|id| b.get(id)) else { return Page { hidden: true, ..Default::default() } };
        let agents = b.spaces.iter().any(|s| s.id == t.space && !s.agent.is_empty());
        if t.private || agents {
            return Page { hidden: true, ..Default::default() };
        }
        Page { url: t.url.clone(), title: t.title.clone(), hidden: false, loading: t.loading }
    })
}

fn run<R: Runtime>(app: &AppHandle<R>) {
    let mut discord: Option<Discord> = None;
    let mut last = Page::default();
    let mut shown: Option<Said> = None;
    let mut since = (String::new(), 0);
    loop {
        if wanted() {
            let s = crate::settings::get();
            let now = page(app);
            let said = say(&now, s.discord_sites, s.discord_titles, now == last);
            last = now;
            if discord.is_none() {
                discord = Discord::connect().ok();
                shown = None;
            }
            if let Some(d) = discord.as_mut().filter(|_| shown.as_ref() != Some(&said)) {
                // The clock starts again with another site, not with another video.
                let place = said.state.unwrap_or(&said.details).to_string();
                if since.0 != place {
                    since = (place, SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as u64));
                }
                match d.show(Some(activity(&said, since.1))) {
                    Ok(()) => shown = Some(said),
                    Err(_) => discord = None, // closed: Discord took the status away itself
                }
            }
        }
        let running = RUNNING.lock().unwrap();
        if wanted() {
            drop(WAKE.wait_timeout(running, if discord.is_some() { LOOK } else { RETRY }));
            continue;
        }
        let mut running = running;
        *running = false;
        drop(running);
        if let Some(mut d) = discord {
            let _ = d.show(None);
        }
        return;
    }
}

/// Seek closes. (Discord also drops the status when the pipe ends.)
pub fn shutdown() {
    ENDING.store(true, Ordering::SeqCst);
    WAKE.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(url: &str, title: &str) -> Page {
        Page { url: url.into(), title: title.into(), hidden: false, loading: false }
    }

    #[test]
    fn has_an_app() {
        assert!(APP_ID.len() >= 17 && APP_ID.bytes().all(|b| b.is_ascii_digit()), "Discord shows nothing without Seek's app ID");
    }

    #[test]
    fn only_listed_sites_are_named() {
        for url in [
            "https://mybank.lu/account", "http://192.168.1.1/#overview", "https://192.168.1.133:8006/", "http://localhost:3000/", "file:///C:/Users/me/secret.html",
            "seek://start", "", "https://mail.google.com/mail/u/0/", "https://studio.youtube.com/", "https://youtube.com.evil.example/watch",
            "https://evil.example/youtube.com", "https://youtube.com:8443/watch", "http://youtube.com/watch", "https://youtube.com@evil.example/", "https://notchess.com/",
        ] {
            assert_eq!(say(&at(url, "My secret"), true, true, true), browsing(), "{url}");
        }
        assert_eq!(say(&at("https://www.chess.com/home", "Startseite"), true, true, true).details, "Chess.com");
        assert_eq!(say(&at("https://de.wikipedia.org/wiki/X", "X"), true, true, true).details, "Wikipedia");
        // Private and agents' tabs, and with sites turned off.
        let mut p = at("https://www.youtube.com/watch?v=1", "A video - YouTube");
        assert_eq!(say(&p, false, true, true), browsing());
        p.hidden = true;
        assert_eq!(say(&p, true, true, true), browsing());
    }

    #[test]
    fn titles_only_where_they_may() {
        let video = at("https://www.youtube.com/watch?v=1", "(514) A video - YouTube");
        let said = say(&video, true, true, true);
        assert_eq!((said.details.as_str(), said.state, said.kind), ("A video", Some("YouTube"), WATCHING));
        for said in [
            say(&video, true, false, true),
            say(&video, true, true, false), // may still be the page before's title
            say(&Page { loading: true, ..video.clone() }, true, true, true),
            say(&at("https://www.youtube.com/feed/history", "My history - YouTube"), true, true, true),
            say(&at("https://www.youtube.com/watch?v=1", "YouTube"), true, true, true),
        ] {
            assert_eq!((said.details.as_str(), said.state), ("YouTube", None));
        }
        assert_eq!(say(&at("https://github.com/me/hidden", "me/hidden"), true, true, true).details, "GitHub");
        assert_eq!(tidy(&"ä".repeat(300), "X").chars().count(), 120);
        assert_eq!(tidy("(Live) A song", "YouTube"), "(Live) A song");
    }

    #[test]
    fn what_discord_gets() {
        let a = activity(&say(&at("https://www.youtube.com/watch?v=1", "A video - YouTube"), true, true, true), 5);
        assert_eq!((&a["type"], &a["details"], &a["state"], &a["status_display_type"], &a["timestamps"]["start"]), (&json!(3), &json!("A video"), &json!("YouTube"), &json!(1), &json!(5)));
        assert!(activity(&browsing(), 5).get("state").is_none());
        assert!(!a.to_string().contains("watch?v"), "never the address");
    }

    /// A stand-in for Discord at the other end of a real socket.
    #[cfg(not(windows))]
    #[test]
    fn talks_to_discord() {
        fn read(s: &mut Pipe) -> (u32, Value) {
            let mut head = [0u8; 8];
            s.read_exact(&mut head).unwrap();
            let mut text = vec![0; u32::from_le_bytes(head[4..].try_into().unwrap()) as usize];
            s.read_exact(&mut text).unwrap();
            (u32::from_le_bytes(head[..4].try_into().unwrap()), serde_json::from_slice(&text).unwrap())
        }
        let (mine, theirs) = Pipe::pair().unwrap();
        mine.set_read_timeout(Some(PATIENCE)).unwrap();
        let other = std::thread::spawn(move || {
            let mut d = Discord { pipe: theirs, count: 0 };
            let (kind, hello) = read(&mut d.pipe);
            assert_eq!((kind, &hello["v"], &hello["client_id"]), (HELLO, &json!(1), &json!(APP_ID)));
            d.send(FRAME, &json!({ "cmd": "DISPATCH", "evt": "READY" })).unwrap();
            let (_, set) = read(&mut d.pipe);
            assert_eq!((&set["cmd"], &set["args"]["activity"]["details"]), (&json!("SET_ACTIVITY"), &json!("Browsing the web")));
            // Something else first: Seek answers it and waits on.
            d.send(PING, &json!({ "a": 1 })).unwrap();
            assert_eq!(read(&mut d.pipe), (PONG, json!({ "a": 1 })));
            d.send(FRAME, &json!({ "cmd": "SET_ACTIVITY", "nonce": set["nonce"] })).unwrap();
            let (_, set) = read(&mut d.pipe);
            assert!(set["args"]["activity"].is_null());
            d.send(FRAME, &json!({ "evt": "ERROR", "nonce": set["nonce"], "data": { "message": "no" } })).unwrap();
        });
        let mut d = Discord::greet(mine).unwrap();
        d.show(Some(activity(&browsing(), 1))).unwrap();
        assert_eq!(d.show(None).unwrap_err().to_string(), "no");
        other.join().unwrap();
        assert!(d.show(None).is_err(), "Discord closed");
    }
}

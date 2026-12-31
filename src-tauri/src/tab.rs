// One tab and one space. A tab's webview is looked up by label
// (`tab-<id>`) when needed, so a tab without one is just these fields.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// How awake a tab is. See lifecycle.rs for when it moves between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Restored or opened in the background. No webview yet.
    Unloaded,
    /// On screen.
    Awake,
    /// Another tab is in front. Webview hidden, memory target low.
    Hidden,
    /// Hidden a while. Scripts and timers frozen.
    Suspended,
    /// Hidden a long while. Webview closed; only these fields are kept.
    Asleep,
}

impl State {
    pub fn has_webview(self) -> bool {
        matches!(self, State::Awake | State::Hidden | State::Suspended)
    }
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub space: u64,
    pub url: String,
    pub title: String,
    pub favicon: String,
    pub pinned: bool,
    /// Where a pin goes back to when it's closed: the page you pinned ("" = not a pin).
    pub home: String,
    pub private: bool,
    pub state: State,
    pub loading: bool,
    pub audible: bool,
    /// When it last made sound (or stopped): a pause between songs isn't silence yet.
    pub last_sound: Option<Instant>,
    pub muted: bool,
    /// How loud it may be, 0.01 to 1 (scripts/volume.js). Silent is `muted`.
    pub volume: f64,
    pub reader: bool,
    pub keep_awake: bool,
    /// When it last left the screen (for suspend and sleep).
    pub hidden_since: Option<Instant>,
    /// Frozen with nothing to lose (no call, nothing typed): may sleep early
    /// when newer tabs need the room. Found out each time it freezes.
    pub spare: bool,
    /// Closing its page would lose something (typed text, a call, an upload): it
    /// may freeze but doesn't sleep. Forgotten when you look at the tab again.
    pub holds: bool,
    /// The page was let use the camera or microphone: it may be in a call, so it
    /// doesn't sleep either, until another page comes.
    pub live: bool,
    /// Seconds since 1970 when last looked at (for closing old tabs).
    pub last_seen: u64,
    /// "Now playing": what the page says it plays (Media Session), and
    /// which buttons it supports. Cleared when the page changes.
    pub media: Media,
    /// The Seek window this tab lives in ("win-2" ...), or None for the main one.
    pub window: Option<String>,
    /// The tab group it belongs to (within its space), if any.
    pub group: Option<u64>,
    /// The page's zoom (1.0 = 100 %), shown in the field when not the default.
    pub zoom: f64,
    /// Its page crashed; it reloads when you open it (or press Reload).
    pub crashed: bool,
    /// Its page couldn't be reached, and why ("name", "offline", "slow",
    /// "refused"): Seek's card shows instead of the engine's error page.
    pub failed: Option<&'static str>,
    /// The page's language as it says itself (<html lang>), for Translate.
    pub lang: String,
    /// The tab whose link opened this one (keeps link tabs in order).
    pub opener: Option<u64>,
    /// The tab you were on when this one was opened: closing this one goes back there.
    pub back: Option<u64>,
    /// Opened in the background and not looked at yet: it plays nothing so far
    /// (scripts/hold.js) and is silent. Ends with browser::let_play.
    pub quiet: bool,
    /// Where you were in its video: the page starts there again after a sleep,
    /// a restart of Seek or Ctrl+Shift+T.
    pub video: Option<Place>,
}

/// A place in a video (scripts/video.js).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Place {
    /// The page it is on, without what follows "#".
    pub url: String,
    /// Seconds: where you were, and how long the video is.
    pub at: f64,
    pub length: f64,
}

impl Place {
    /// None at the very start: there is nothing to go back to.
    pub fn new(url: &str, at: f64, length: f64) -> Option<Self> {
        (at.is_finite() && length.is_finite() && at >= 5.0 && at < length).then(|| Place { url: without_hash(url).into(), at, length })
    }

    /// Hands the place to the page that opens at `url` (media.js takes it).
    pub fn script(&self, url: &str) -> Option<String> {
        if self.url != without_hash(url) {
            return None;
        }
        let made = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let place = serde_json::json!({ "url": self.url, "at": self.at, "length": self.length, "made": made });
        Some(format!("if(window.top===window)Object.defineProperty(window,'__seekPlace',{{value:{place},configurable:true}});"))
    }
}

fn without_hash(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

#[cfg(test)]
#[test]
fn a_place_is_only_for_its_own_page() {
    let p = Place::new("https://a.b/watch?v=1#x", 61.5, 300.0).unwrap();
    assert!(p.script("https://a.b/watch?v=1").unwrap().contains("61.5"));
    assert!(p.script("https://a.b/watch?v=2").is_none());
    for (at, length) in [(2.0, 300.0), (300.0, 300.0), (f64::NAN, 300.0), (9.0, f64::INFINITY)] {
        assert!(Place::new("https://a.b/", at, length).is_none());
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub actions: Vec<String>,
    /// "playing", "paused" or "" (unknown)
    pub state: String,
    /// The cover (an https address the page gave), or "".
    pub art: String,
    /// Length and where it was (seconds, 0 = unknown), and when (Unix ms).
    pub duration: f64,
    pub position: f64,
    pub position_at: f64,
}

impl Tab {
    pub fn new(id: u64, space: u64, url: String, title: String) -> Self {
        Tab {
            id,
            space,
            url,
            title,
            favicon: String::new(),
            pinned: false,
            home: String::new(),
            private: false,
            state: State::Unloaded,
            loading: false,
            audible: false,
            last_sound: None,
            muted: false,
            volume: 1.0,
            reader: false,
            keep_awake: false,
            hidden_since: None,
            spare: false,
            holds: false,
            live: false,
            last_seen: crate::history::now(),
            media: Media::default(),
            window: None,
            group: None,
            zoom: 0.0,
            crashed: false,
            failed: None,
            lang: String::new(),
            opener: None,
            back: None,
            quiet: false,
            video: None,
        }
    }
}

impl Tab {
    /// Label of the Seek window this tab is in.
    pub fn win(&self) -> &str {
        self.window.as_deref().unwrap_or("main")
    }
}

impl Tab {
    /// Pins the tab (the page it shows now is the pin's own) or unpins it.
    pub fn pin(&mut self, on: bool) {
        self.pinned = on;
        if !on {
            self.home.clear();
        } else if self.home.is_empty() {
            self.home = self.url.clone();
        }
    }

    /// A pin with no page open: only its icon, until you press it.
    pub fn only_icon(&self) -> bool {
        self.pinned && !self.state.has_webview()
    }

    /// Closes a pin's page and keeps its icon, back on the page you pinned.
    pub fn rest(&mut self) {
        if !self.home.is_empty() && self.url != self.home {
            self.url = self.home.clone();
            self.title.clear();
        }
        self.state = State::Asleep;
        self.hidden_since = None;
        self.last_sound = None;
        self.media = Media::default();
        self.lang.clear();
        self.failed = None;
        (self.loading, self.audible, self.reader, self.crashed) = (false, false, false, false);
        (self.spare, self.holds, self.live) = (false, false, false);
    }
}

impl Tab {
    /// Turns it down or up, in whole percent. All the way down is muted, and
    /// unmuting goes back to the volume before that.
    pub fn set_volume(&mut self, to: f64) {
        if !to.is_finite() {
            return;
        }
        let to = (to.clamp(0.0, 1.0) * 100.0).round() / 100.0;
        self.muted = to == 0.0;
        if to > 0.0 {
            self.volume = to;
        }
    }
}

#[cfg(test)]
#[test]
fn volume_down_to_nothing_is_muted() {
    let mut t = Tab::new(1, 1, String::new(), String::new());
    t.set_volume(0.304);
    assert_eq!((t.volume, t.muted), (0.3, false));
    t.set_volume(-2.0);
    assert_eq!((t.volume, t.muted), (0.3, true));
    t.set_volume(f64::NAN);
    assert_eq!((t.volume, t.muted), (0.3, true));
    t.set_volume(7.0);
    assert_eq!((t.volume, t.muted), (1.0, false));
}

impl Tab {
    /// Sound went on or off.
    pub fn set_audible(&mut self, on: bool) {
        self.audible = on;
        self.last_sound = Some(Instant::now());
    }

    /// Making sound, or a music site that says it's playing (between two songs,
    /// loading the next one, volume at zero). Other sites' word isn't enough:
    /// a silent looping video says "playing" too.
    pub fn plays_music(&self) -> bool {
        self.audible || (self.media.state == "playing" && crate::music::is_music_site(&self.url))
    }
}

/// The address of a new, empty tab: Seek's own Start page. It never gets a
/// webview (the interface draws the page), so it costs next to nothing.
pub const START_URL: &str = "seek://start";

impl Tab {
    pub fn is_start(&self) -> bool {
        self.url == START_URL
    }
}

pub fn label(id: u64) -> String {
    format!("tab-{id}")
}

/// What the interface is told about a tab.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabView {
    pub id: u64,
    pub space: u64,
    pub url: String,
    pub title: String,
    pub favicon: String,
    pub pinned: bool,
    pub private: bool,
    pub state: State,
    pub loading: bool,
    pub audible: bool,
    pub muted: bool,
    pub volume: f64,
    pub reader: bool,
    pub keep_awake: bool,
    pub bookmarked: bool,
    pub media: Media,
    pub group: Option<u64>,
    pub zoom: f64,
    pub crashed: bool,
    pub failed: Option<&'static str>,
    pub lang: String,
    /// A new tab showing the Start page.
    pub start: bool,
}

impl From<&Tab> for TabView {
    fn from(t: &Tab) -> Self {
        TabView {
            id: t.id,
            space: t.space,
            url: t.url.clone(),
            title: t.title.clone(),
            // The interface isn't private: a private page's icon or cover asked
            // for from there would leave a trace (one inside the page's own data is fine).
            favicon: if t.private && !t.favicon.starts_with("data:") { String::new() } else { t.favicon.clone() },
            pinned: t.pinned,
            private: t.private,
            state: t.state,
            loading: t.loading,
            audible: t.audible,
            muted: t.muted,
            volume: t.volume,
            reader: t.reader,
            keep_awake: t.keep_awake,
            bookmarked: crate::bookmarks::has(&t.url),
            media: Media { art: if t.private { String::new() } else { t.media.art.clone() }, ..t.media.clone() },
            group: t.group,
            zoom: t.zoom,
            crashed: t.crashed,
            failed: t.failed,
            lang: t.lang.clone(),
            start: t.is_start(),
        }
    }
}

/// A named, coloured bunch of tabs inside a space; folds away in the column.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: u64,
    pub space: u64,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub collapsed: bool,
    /// Made by Seek for a page and the links opened from it, or by dropping
    /// one tab on another: it goes away once a single tab is left. Naming or colouring it keeps it.
    #[serde(default)]
    pub auto: bool,
    /// Links opened from a pinned tab. The pin itself stays out of it, so it
    /// goes away with its last tab, not when one is left.
    #[serde(default)]
    pub from_pin: bool,
}

/// A set of tabs with its own name and colour (Ctrl+1..9 / Alt+1..9).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    pub id: u64,
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub icon: String,
    /// The tab that was in front when you left this space.
    #[serde(default)]
    pub active: Option<u64>,
    /// Two tabs side by side: (left, right, left share of the width).
    #[serde(default)]
    pub split: Option<(u64, u64, f64)>,
    /// Its own logins and cookies (a separate WebView2 profile), so you can be
    /// signed in to another account here. Off by default: it costs memory.
    #[serde(default)]
    pub separate: bool,
    /// An AI agent's own space ("Claude", "Codex"...): where that agent opens
    /// and works in tabs (control.rs), so it never takes the tab you're
    /// looking at. Empty for your own spaces.
    #[serde(default)]
    pub agent: String,
}

impl Space {
    /// The WebView2 profile of a space with separate logins.
    pub fn profile(&self) -> Option<[u8; 16]> {
        self.separate.then(|| {
            let mut id = *b"seek-space-00000";
            id[8..].copy_from_slice(&self.id.to_be_bytes());
            id
        })
    }
}

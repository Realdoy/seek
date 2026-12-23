// Music apps on Linux (Spotify, Rhythmbox, VLC, another browser...): desktops
// know them through MPRIS, the messages behind the media keys. music.rs does
// with these what it does with Windows' media controls.

use crate::music::AppMedia;
use gtk::gio;
use gtk::glib::{Variant, VariantDict};
use gtk::prelude::*;

const NAME: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PATH: &str = "/org/mpris/MediaPlayer2";

fn call(bus: &gio::DBusConnection, to: &str, path: &str, what: &str, method: &str, args: Option<&Variant>) -> Option<Variant> {
    bus.call_sync(Some(to), path, what, method, args, None, gio::DBusCallFlags::NO_AUTO_START, 1500, gio::Cancellable::NONE).ok()
}

fn bus() -> Option<gio::DBusConnection> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()
}

/// Pages in Seek announce themselves too (WebKit does it): those are its own tabs.
fn is_seek(bus: &gio::DBusConnection, name: &str) -> bool {
    let asked = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetConnectionUnixProcessID", Some(&(name,).to_variant()));
    let Some((mut pid,)) = asked.and_then(|v| v.get::<(u32,)>()) else { return true };
    for _ in 0..12 {
        if pid == std::process::id() {
            return true;
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        // "pid (name) state parent": the name may hold anything.
        match stat.rsplit(')').next().and_then(|r| r.split_whitespace().nth(1)).and_then(|p| p.parse().ok()) {
            Some(parent) if parent > 1 => pid = parent,
            _ => return false,
        }
    }
    false
}

/// Every music app there is: its bus name and what it says about itself.
fn players(bus: &gio::DBusConnection) -> Vec<(String, VariantDict)> {
    let names = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", None).and_then(|v| v.get::<(Vec<String>,)>()).map(|v| v.0).unwrap_or_default();
    names
        .into_iter()
        // (playerctld only repeats another one.)
        .filter(|n| n.starts_with(NAME) && !n.ends_with(".playerctld") && !is_seek(bus, n))
        .filter_map(|n| {
            let all = call(bus, &n, PATH, "org.freedesktop.DBus.Properties", "GetAll", Some(&(PLAYER,).to_variant()))?;
            Some((n, VariantDict::new(Some(&all.try_child_value(0)?))))
        })
        .collect()
}

fn text(d: &VariantDict, key: &str) -> String {
    d.lookup_value(key, None).and_then(|v| v.get::<String>()).unwrap_or_default()
}

fn yes(d: &VariantDict, key: &str) -> bool {
    d.lookup_value(key, None).and_then(|v| v.get::<bool>()).unwrap_or(false)
}

/// Microseconds, as seconds. Some apps send them as another kind of number.
fn seconds(d: &VariantDict, key: &str) -> f64 {
    let Some(v) = d.lookup_value(key, None) else { return 0.0 };
    let n = v.get::<i64>().map(|n| n as f64).or_else(|| v.get::<u64>().map(|n| n as f64)).or_else(|| v.get::<f64>());
    n.unwrap_or(0.0).max(0.0) / 1_000_000.0
}

fn playing(d: &VariantDict) -> bool {
    text(d, "PlaybackStatus") == "Playing"
}

fn app_name(name: &str) -> String {
    let n = name.strip_prefix(NAME).unwrap_or(name).split('.').next().unwrap_or("");
    match n.to_ascii_lowercase().as_str() {
        "spotify" => "Spotify".into(),
        "vlc" => "VLC".into(),
        "firefox" => "Firefox".into(),
        "chromium" | "chrome" => "Chrome".into(),
        "tidal-hifi" | "tidal" => "Tidal".into(),
        _ => {
            let first = n.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
            first + &n.chars().skip(1).take(23).collect::<String>()
        }
    }
}

/// The one to show: one that plays, else one that is paused in a song.
fn pick(all: Vec<(String, VariantDict)>) -> Option<(String, VariantDict)> {
    let score = |d: &VariantDict| match text(d, "PlaybackStatus").as_str() {
        "Playing" => 2,
        "Paused" => 1,
        _ => 0,
    };
    all.into_iter().filter(|(_, d)| score(d) > 0).max_by_key(|(_, d)| score(d))
}

/// A cover on this computer as a data: URL, one on the web by its address.
fn cover(url: &str) -> String {
    if url.starts_with("https://") {
        return url.into();
    }
    let Some(file) = url.starts_with("file://").then(|| gio::File::for_uri(url)).and_then(|f| f.path()) else { return String::new() };
    if !std::fs::metadata(&file).is_ok_and(|m| m.is_file() && (1..400 * 1024).contains(&m.len())) {
        return String::new();
    }
    let Ok(b) = std::fs::read(&file) else { return String::new() };
    let kind = match &b[..b.len().min(12)] {
        [0xFF, 0xD8, ..] => "jpeg",
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P'] => "webp",
        _ => return String::new(),
    };
    format!("data:image/{kind};base64,{}", crate::music::base64(&b, false))
}

pub fn read(last: &Option<AppMedia>, now: f64) -> Option<AppMedia> {
    let (name, d) = pick(players(&bus()?))?;
    let song = VariantDict::new(Some(&d.lookup_value("Metadata", None)?));
    let title = text(&song, "xesam:title");
    if title.is_empty() {
        return None;
    }
    let artist = song.lookup_value("xesam:artist", None).and_then(|v| v.get::<Vec<String>>()).map(|a| a.join(", ")).unwrap_or_default();
    let duration = seconds(&song, "mpris:length");
    let mut m = AppMedia {
        app: app_name(&name),
        title,
        artist,
        album: text(&song, "xesam:album"),
        state: if playing(&d) { "playing" } else { "paused" }.into(),
        can_next: yes(&d, "CanGoNext"),
        can_prev: yes(&d, "CanGoPrevious"),
        can_seek: yes(&d, "CanSeek") && duration > 0.0,
        duration,
        position: seconds(&d, "Position").min(duration),
        position_at: now,
        ..Default::default()
    };
    m.art = match last {
        Some(l) if l.key() == m.key() && !l.art.is_empty() => l.art.clone(),
        _ => cover(&text(&song, "mpris:artUrl")),
    };
    Some(m)
}

/// Pauses the apps that play; returns which.
pub fn pause() -> Vec<String> {
    let Some(bus) = bus() else { return vec![] };
    players(&bus).into_iter().filter(|(n, d)| playing(d) && call(&bus, n, PATH, PLAYER, "Pause", None).is_some()).map(|(n, _)| n).collect()
}

/// Starts these again, if they are still paused.
pub fn resume(wanted: &[String]) {
    let Some(bus) = bus() else { return };
    for (n, d) in players(&bus) {
        if wanted.contains(&n) && text(&d, "PlaybackStatus") == "Paused" {
            call(&bus, &n, PATH, PLAYER, "Play", None);
        }
    }
}

pub fn action(action: &str) {
    let Some(bus) = bus() else { return };
    let Some((n, _)) = pick(players(&bus)) else { return };
    let method = match action {
        "next" => "Next",
        "previous" => "Previous",
        _ => "PlayPause",
    };
    call(&bus, &n, PATH, PLAYER, method, None);
}

pub fn seek(seconds: f64) {
    let Some(bus) = bus() else { return };
    let Some((n, d)) = pick(players(&bus)) else { return };
    let Some(track) = d.lookup_value("Metadata", None).and_then(|m| VariantDict::new(Some(&m)).lookup_value("mpris:trackid", None)) else { return };
    // Spotify sends the song's name as plain text, where an object path belongs.
    let Some(track) = track.str().and_then(|t| gtk::glib::variant::ObjectPath::try_from(t.to_string()).ok()) else { return };
    call(&bus, &n, PATH, PLAYER, "SetPosition", Some(&(track, (seconds.max(0.0) * 1_000_000.0) as i64).to_variant()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(app_name("org.mpris.MediaPlayer2.spotify"), "Spotify");
        assert_eq!(app_name("org.mpris.MediaPlayer2.rhythmbox"), "Rhythmbox");
        assert_eq!(app_name("org.mpris.MediaPlayer2.firefox.instance_1_23"), "Firefox");
    }

    /// With tools/smoke/player.py: dbus-run-session -- python3 tools/smoke/player.py
    #[test]
    #[ignore]
    fn a_player() {
        let read = |last: &Option<AppMedia>| super::read(last, 0.0);
        let m = read(&None);
        let was = m.clone().unwrap();
        assert_eq!((was.app.as_str(), was.title.as_str(), was.artist.as_str(), was.state.as_str()), ("Testplayer", "Song 1", "One, Two", "playing"));
        assert_eq!((was.duration, was.position, was.can_next, was.can_prev, was.can_seek), (200.0, 12.5, true, false, true));
        assert!(was.art.starts_with("data:image/png;base64,iVBOR"), "{}", was.art);
        let paused = pause();
        assert_eq!(paused, ["org.mpris.MediaPlayer2.testplayer"]);
        assert_eq!(read(&m).unwrap().state, "paused");
        assert!(pause().is_empty());
        resume(&paused);
        assert_eq!(read(&m).unwrap().state, "playing");
        seek(60.0);
        assert_eq!(read(&m).unwrap().position, 60.0);
        action("next");
        assert_eq!(read(&m).unwrap().title, "Song 2");
        action("playpause");
        assert_eq!(read(&m).unwrap().state, "paused");
    }
}

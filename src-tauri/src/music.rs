// Music: only one thing plays at a time.
// When a tab starts making sound, Seek pauses its other tabs and, through
// Windows' own media controls (the ones behind the volume flyout), the
// Spotify / Apple Music / other apps that are playing. When Seek goes quiet
// again it can start those apps again. (On Linux: mpris.rs.) Plus the music tab (Settings › Music).

use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime};

/// Apps Seek paused, to start again later (their AppUserModelIDs).
static PAUSED_APPS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn service_url(service: &str) -> &'static str {
    match service {
        "applemusic" => "https://music.apple.com/",
        "youtubemusic" => "https://music.youtube.com/",
        "soundcloud" => "https://soundcloud.com/",
        _ => "https://open.spotify.com/",
    }
}

/// Whether an address is a music service's own player.
pub fn is_music_site(url: &str) -> bool {
    const SITES: [&str; 8] =
        ["open.spotify.com", "music.apple.com", "music.youtube.com", "soundcloud.com", "deezer.com", "tidal.com", "music.amazon.com", "qobuz.com"];
    let host = crate::sites::host_of(url);
    SITES.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|sub| sub.ends_with('.')))
}

/// A tab started (or stopped) making sound.
pub fn audio_changed<R: Runtime>(app: &AppHandle<R>, id: u64, on: bool) {
    let s = crate::settings::get();
    if on {
        if s.pause_other_tabs {
            let others: Vec<u64> = crate::browser::with(app, |b| {
                b.tabs.iter().filter(|t| t.id != id && (t.audible || t.media.state == "playing")).map(|t| t.id).collect()
            });
            for other in others {
                if let Some(wv) = app.get_webview(&crate::tab::label(other)) {
                    crate::webview2::post_json(&wv, serde_json::json!({ "seekMedia": "pause" }).to_string());
                }
            }
        }
        if s.pause_other_apps {
            std::thread::spawn(pause_apps);
        }
    } else if s.resume_other_apps {
        // Give a moment: the next video may start right away.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            let quiet = crate::browser::with(&app, |b| !b.tabs.iter().any(|t| t.audible));
            if quiet {
                resume_apps();
            }
        });
    }
}

#[cfg(windows)]
fn is_seek(aumid: &str) -> bool {
    let a = aumid.to_ascii_lowercase();
    a.contains("seek") || a.contains("msedgewebview2")
}

#[cfg(windows)]
fn with_sessions(f: impl FnOnce(Vec<windows::Media::Control::GlobalSystemMediaTransportControlsSession>)) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let Ok(op) = Manager::RequestAsync() else { return };
    let Ok(mgr) = op.join() else { return };
    let Ok(list) = mgr.GetSessions() else { return };
    f(list.into_iter().collect());
}

/// Pauses other apps that are playing (Spotify, Apple Music...), remembering them.
#[cfg(windows)]
fn pause_apps() {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    with_sessions(|sessions| {
        for s in sessions {
            let Ok(aumid) = s.SourceAppUserModelId().map(|h| h.to_string()) else { continue };
            if is_seek(&aumid) {
                continue;
            }
            let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or(false, |st| st == Status::Playing);
            if playing && s.TryPauseAsync().and_then(|op| op.join()).unwrap_or(false) {
                let mut v = PAUSED_APPS.lock().unwrap();
                if !v.contains(&aumid) {
                    v.push(aumid);
                }
            }
        }
    });
}

/// Starts again the apps Seek paused, if they're still paused.
#[cfg(windows)]
fn resume_apps() {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    let wanted = std::mem::take(&mut *PAUSED_APPS.lock().unwrap());
    if wanted.is_empty() {
        return;
    }
    with_sessions(|sessions| {
        for s in sessions {
            let Ok(aumid) = s.SourceAppUserModelId().map(|h| h.to_string()) else { continue };
            let paused = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or(false, |st| st == Status::Paused);
            if wanted.contains(&aumid) && paused {
                let _ = s.TryPlayAsync().and_then(|op| op.join());
            }
        }
    });
}

/// What a music app outside Seek is playing (Spotify, Apple Music, Tidal...),
/// for the Now playing card. Read from Windows' media controls: one cheap call
/// every few seconds, and nothing is sent unless it changed. The cover is read
/// once per song; the position is sent with the time it was taken, so the card
/// moves its bar by itself (a CSS transition, no timer) between reads.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMedia {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub state: String,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// Song length and where it was, in seconds; 0 when the app doesn't say.
    pub duration: f64,
    pub position: f64,
    /// When `position` was true (Unix ms).
    pub position_at: f64,
    /// The cover as a data: URL ("" when the app gives none).
    pub art: String,
}

impl AppMedia {
    pub fn key(&self) -> (&str, &str, &str, &str) {
        (&self.app, &self.title, &self.artist, &self.album)
    }
    /// Where the song is now, going by the last read.
    fn position_now(&self) -> f64 {
        if self.state == "playing" { self.position + (now_ms() - self.position_at) / 1000.0 } else { self.position }
    }
    /// Worth telling the interface: anything but the position moving on as expected.
    fn differs(&self, before: &AppMedia) -> bool {
        let same = self.key() == before.key()
            && self.state == before.state
            && (self.can_next, self.can_prev, self.can_seek) == (before.can_next, before.can_prev, before.can_seek)
            && self.duration == before.duration
            && self.art == before.art;
        !same || (self.position_now() - before.position_now()).abs() > 2.0
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

/// Pressing a button reads again at once instead of waiting for the next poll.
static POKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn app_name(aumid: &str) -> String {
    let a = aumid.to_ascii_lowercase();
    let known = [
        ("spotify", "Spotify"),
        ("applemusic", "Apple Music"),
        ("itunes", "Apple Music"),
        ("tidal", "Tidal"),
        ("deezer", "Deezer"),
        ("amazonmusic", "Amazon Music"),
        ("amazon music", "Amazon Music"),
        ("youtube music", "YouTube Music"),
        ("ytmdesktop", "YouTube Music"),
        ("soundcloud", "SoundCloud"),
        ("qobuz", "Qobuz"),
        ("foobar", "foobar2000"),
        ("musicbee", "MusicBee"),
        ("vlc", "VLC"),
        ("zunemusic", "Media Player"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
    ];
    if let Some((_, name)) = known.iter().find(|(k, _)| a.contains(k)) {
        return name.to_string();
    }
    if a.contains("media") {
        return "Media Player".into();
    }
    let base = aumid.rsplit(['\\', '!', '_']).next().unwrap_or(aumid).trim_end_matches(".exe");
    base.chars().take(24).collect()
}

#[cfg(windows)]
fn is_music_app(aumid: &str) -> bool {
    let a = aumid.to_ascii_lowercase();
    ["spotify", "applemusic", "tidal", "deezer", "amazonmusic", "qobuz", "foobar", "musicbee"].iter().any(|k| a.contains(k))
}

/// The session to show: a playing one first, music apps preferred.
#[cfg(windows)]
fn pick(sessions: Vec<windows::Media::Control::GlobalSystemMediaTransportControlsSession>) -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    let mut best: Option<(i32, windows::Media::Control::GlobalSystemMediaTransportControlsSession)> = None;
    for s in sessions {
        let Ok(aumid) = s.SourceAppUserModelId().map(|h| h.to_string()) else { continue };
        if is_seek(&aumid) {
            continue;
        }
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or(false, |st| st == Status::Playing);
        let score = (playing as i32) * 2 + is_music_app(&aumid) as i32;
        if best.as_ref().map_or(true, |(b, _)| score > *b) {
            best = Some((score, s));
        }
    }
    best.map(|(_, s)| s)
}

/// The cover, as a data: URL. Covers are small (Spotify's is ~300 px);
/// anything over 400 KB is left out rather than sent to the interface.
#[cfg(windows)]
fn read_art(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<String> {
    use windows::Storage::Streams::DataReader;
    let stream = props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 400 * 1024 {
        return None;
    }
    let mime = stream.ContentType().map(|h| h.to_string()).unwrap_or_default();
    let mime = if mime.starts_with("image/") { mime } else { "image/jpeg".into() };
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let got = reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0u8; got as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(format!("data:{mime};base64,{}", base64(&bytes, false)))
}

/// Plain base64 (or the URL-safe kind without padding, for Spotify sign-in).
pub fn base64(data: &[u8], url: bool) -> String {
    let abc: &[u8; 64] = if url {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
    };
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(abc[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else if !url {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(windows)]
fn read_app_media(last: &Option<AppMedia>) -> Option<AppMedia> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
    let mut out = None;
    with_sessions(|sessions| {
        let Some(s) = pick(sessions) else { return };
        let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let Ok(props) = s.TryGetMediaPropertiesAsync().and_then(|op| op.join()) else { return };
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        if title.is_empty() {
            return;
        }
        let info = s.GetPlaybackInfo().ok();
        let state = match info.as_ref().and_then(|i| i.PlaybackStatus().ok()) {
            Some(Status::Playing) => "playing",
            Some(Status::Paused) => "paused",
            _ => "",
        };
        let controls = info.as_ref().and_then(|i| i.Controls().ok());
        let mut m = AppMedia {
            app: app_name(&aumid),
            title,
            artist: props.Artist().map(|h| h.to_string()).unwrap_or_default(),
            album: props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
            state: state.into(),
            can_next: controls.as_ref().and_then(|c| c.IsNextEnabled().ok()).unwrap_or(false),
            can_prev: controls.as_ref().and_then(|c| c.IsPreviousEnabled().ok()).unwrap_or(false),
            can_seek: controls.as_ref().and_then(|c| c.IsPlaybackPositionEnabled().ok()).unwrap_or(false),
            ..Default::default()
        };
        if let Ok(t) = s.GetTimelineProperties() {
            let secs = |ticks: i64| ticks as f64 / 10_000_000.0;
            let start = t.StartTime().map_or(0, |x| x.Duration);
            let end = t.EndTime().map_or(0, |x| x.Duration);
            if end > start {
                m.duration = secs(end - start);
                m.position = secs(t.Position().map_or(0, |x| x.Duration) - start).clamp(0.0, m.duration);
                // Windows time: 100 ns steps since 1601.
                let at = t.LastUpdatedTime().map_or(0, |d| d.UniversalTime);
                m.position_at = if at > 116_444_736_000_000_000 { (at - 116_444_736_000_000_000) as f64 / 10_000.0 } else { now_ms() };
                if m.position_at > now_ms() {
                    m.position_at = now_ms();
                }
            }
        }
        // The same song: keep its cover instead of reading it again.
        m.art = match last {
            Some(l) if l.key() == m.key() && !l.art.is_empty() => l.art.clone(),
            _ => read_art(&props).unwrap_or_default(),
        };
        out = Some(m);
    });
    out
}

/// Watches the music apps and tells the interface when what they play changes.
pub fn watch_apps<R: Runtime>(app: AppHandle<R>) {
    use std::sync::atomic::Ordering;
    std::thread::spawn(move || {
        let mut last: Option<AppMedia> = None;
        loop {
            #[cfg(windows)]
            let now = read_app_media(&last);
            #[cfg(target_os = "linux")]
            let now = crate::mpris::read(&last, now_ms());
            #[cfg(target_os = "macos")]
            let now: Option<AppMedia> = None;
            let changed = match (&now, &last) {
                (Some(a), Some(b)) => a.differs(b),
                (None, None) => false,
                _ => true,
            };
            if changed {
                let new_song = now.as_ref().map(|m| m.key()) != last.as_ref().map(|m| m.key());
                crate::browser::emit_all(&app, "appmedia", &now);
                if new_song {
                    if let Some(m) = &now {
                        crate::spotify::song_changed(&app, &m.app, &m.title);
                    }
                }
                last = now;
            }
            // Every 3 s, or straight away after a button.
            for _ in 0..12 {
                std::thread::sleep(Duration::from_millis(250));
                if POKE.swap(false, Ordering::SeqCst) {
                    break;
                }
            }
        }
    });
}

/// Now playing's buttons for a music app: "playpause", "next", "previous".
/// Skipping fades the app out and back in (Settings › Music › Soft skip),
/// so a song doesn't cut off mid-note.
pub fn app_action(action: &str) {
    #[cfg(windows)]
    with_sessions(|sessions| {
        use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
        let Some(s) = pick(sessions) else { return };
        let skip = action == "next" || action == "previous";
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map_or(false, |st| st == Status::Playing);
        let aumid = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let vols = if skip && playing && crate::settings::get().music_soft_skip { fade::volumes(&aumid) } else { Vec::new() };
        fade::ramp(&vols, 1.0, 0.0, 220);
        let _ = match action {
            "next" => s.TrySkipNextAsync().and_then(|op| op.join()),
            "previous" => s.TrySkipPreviousAsync().and_then(|op| op.join()),
            _ => s.TryTogglePlayPauseAsync().and_then(|op| op.join()),
        };
        if !vols.is_empty() {
            std::thread::sleep(Duration::from_millis(280));
            fade::ramp(&vols, 0.0, 1.0, 450);
        }
    });
    #[cfg(target_os = "linux")]
    crate::mpris::action(action);
    #[cfg(target_os = "macos")]
    let _ = action;
    POKE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Dragging the bar: jump to `seconds` into the song.
pub fn app_seek(seconds: f64) {
    #[cfg(windows)]
    with_sessions(|sessions| {
        let Some(s) = pick(sessions) else { return };
        let start = s.GetTimelineProperties().and_then(|t| t.StartTime()).map_or(0, |x| x.Duration);
        let ticks = start + (seconds.max(0.0) * 10_000_000.0) as i64;
        let _ = s.TryChangePlaybackPositionAsync(ticks).and_then(|op| op.join());
    });
    #[cfg(target_os = "linux")]
    crate::mpris::seek(seconds);
    #[cfg(target_os = "macos")]
    let _ = seconds;
    POKE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The music app's own volume (the one in Windows' volume mixer), for the
/// soft skip. Found by matching the audio session's program to the app.
#[cfg(windows)]
mod fade {
    use windows::core::Interface;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

    fn exe_stem(pid: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len);
            let _ = CloseHandle(h);
            ok.ok()?;
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let file = path.rsplit('\\').next()?.to_ascii_lowercase();
            Some(file.trim_end_matches(".exe").to_string())
        }
    }

    /// Each of the app's audio sessions with its volume now.
    pub fn volumes(aumid: &str) -> Vec<(ISimpleAudioVolume, f32)> {
        let a = aumid.to_ascii_lowercase();
        let mut out = Vec::new();
        unsafe {
            let Ok(devices) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
            let Ok(device) = devices.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return out };
            let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { return out };
            let Ok(list) = mgr.GetSessionEnumerator() else { return out };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = ctl2.GetProcessId() else { continue };
                let Some(stem) = exe_stem(pid) else { continue };
                if stem.len() < 4 || !a.contains(&stem) {
                    continue;
                }
                if let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() {
                    if let Ok(level) = vol.GetMasterVolume() {
                        out.push((vol, level));
                    }
                }
            }
        }
        out
    }

    /// Moves each volume from `from` to `to` (as a share of its own level) over `ms`.
    pub fn ramp(vols: &[(ISimpleAudioVolume, f32)], from: f32, to: f32, ms: u64) {
        if vols.is_empty() {
            return;
        }
        const STEPS: u64 = 12;
        for i in 1..=STEPS {
            let k = from + (to - from) * (i as f32 / STEPS as f32);
            // Ease the ear: a curve sounds even, a straight line drops off suddenly.
            let k = k * k;
            for (v, level) in vols {
                unsafe {
                    let _ = v.SetMasterVolume(level * k, std::ptr::null());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(ms / STEPS));
        }
    }
}

#[cfg(target_os = "linux")]
fn pause_apps() {
    let paused = crate::mpris::pause();
    let mut v = PAUSED_APPS.lock().unwrap();
    for n in paused {
        if !v.contains(&n) {
            v.push(n);
        }
    }
}
#[cfg(target_os = "linux")]
fn resume_apps() {
    let wanted = std::mem::take(&mut *PAUSED_APPS.lock().unwrap());
    if !wanted.is_empty() {
        crate::mpris::resume(&wanted);
    }
}
#[cfg(target_os = "macos")]
fn pause_apps() {}
#[cfg(target_os = "macos")]
fn resume_apps() {}

/// Opens (or brings forward) the music tab: pinned and kept awake, so it
/// keeps playing while you browse, and shows in Now playing.
pub fn open<R: Runtime>(app: &AppHandle<R>) {
    let url = service_url(&crate::settings::get().music_service);
    let host = crate::sites::host_of(url);
    let existing = crate::browser::with(app, |b| b.tabs.iter().find(|t| crate::sites::host_of(&t.url) == host).map(|t| (t.id, t.pinned)));
    let (id, pinned) = match existing {
        Some(x) => x,
        None => match crate::browser::open(app, url.to_string(), false, false) {
            Some(id) => (id, false),
            None => return,
        },
    };
    crate::browser::update_tab(app, id, |t| t.keep_awake = true);
    if !pinned {
        crate::browser::toggle_pin(app, id);
    }
    crate::browser::select(app, id);
}

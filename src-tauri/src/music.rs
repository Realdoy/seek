// Music: only one thing plays at a time.
// When a tab starts making sound, Seek pauses its other tabs and, through
// Windows' own media controls (the ones behind the volume flyout), the
// Spotify / Apple Music / other apps that are playing. When Seek goes quiet
// again it can start those apps again. Plus the music tab (Settings › Music).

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

/// What a music app outside Seek is playing (Spotify, Apple Music...), for the
/// Now playing card. Read from Windows' media controls every few seconds:
/// one cheap call, and nothing is sent unless it changed.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMedia {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub state: String,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub can_seek: bool,
    pub artwork: String,
    pub can_next: bool,
    pub can_prev: bool,
}

#[cfg(windows)]
fn app_name(aumid: &str) -> String {
    let a = aumid.to_ascii_lowercase();
    if a.contains("spotify") {
        "Spotify".into()
    } else if a.contains("applemusic") || a.contains("apple music") || a.contains("itunes") {
        "Apple Music".into()
    } else if a.contains("zunemusic") || a.contains("media") {
        "Media Player".into()
    } else {
        let base = aumid.rsplit(['\\', '!', '_']).next().unwrap_or(aumid).trim_end_matches(".exe");
        base.chars().take(24).collect()
    }
}

/// The session to show: a playing one first, Spotify / Apple Music preferred.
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
        let music = { let a = aumid.to_ascii_lowercase(); a.contains("spotify") || a.contains("applemusic") };
        let score = (playing as i32) * 2 + music as i32;
        if best.as_ref().map_or(true, |(b, _)| score > *b) {
            best = Some((score, s));
        }
    }
    best.map(|(_, s)| s)
}

#[cfg(windows)]
fn read_app_media() -> Option<AppMedia> {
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
        let line = s.GetTimelineProperties().ok();
        let millis = |t:windows::Foundation::TimeSpan| (t.Duration.max(0)/10_000) as u64;
        let duration_ms = line.as_ref().and_then(|l|l.EndTime().ok()).map(millis).unwrap_or_default();
        let position_ms = line.as_ref().and_then(|l|l.Position().ok()).map(millis).unwrap_or_default();
        let artist=props.Artist().map(|h|h.to_string()).unwrap_or_default();
        let key=format!("{aumid}\\{title}\\{artist}");
        static ART: Mutex<(String,String)> = Mutex::new((String::new(),String::new()));
        let mut cache=ART.lock().unwrap();
        if key!=cache.0 {
            let image=(||->Option<String>{
                use base64::{Engine,engine::general_purpose::STANDARD};
                use windows::Storage::Streams::DataReader;
                let stream=props.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
                let size=stream.Size().ok()?;
                if size==0 || size>512*1024{return None}
                let input=stream.GetInputStreamAt(0).ok()?;
                let reader=DataReader::CreateDataReader(&input).ok()?;
                let n=reader.LoadAsync(size as u32).ok()?.join().ok()?;
                let mut data=vec![0;n as usize];
                reader.ReadBytes(&mut data).ok()?;
                let kind=if data.starts_with(&[255,216,255]){"jpeg"}else if data.starts_with(b"\x89PNG"){"png"}else{return None};
                Some(format!("data:image/{kind};base64,{}",STANDARD.encode(data)))
            })();
            *cache=(key,image.unwrap_or_default());
        }
        out = Some(AppMedia {
            position_ms, duration_ms, artwork:cache.1.clone(),
            can_seek:controls.as_ref().and_then(|c|c.IsPlaybackPositionEnabled().ok()).unwrap_or(false),
            app: app_name(&aumid),
            title,
            artist,
            state: state.into(),
            can_next: controls.as_ref().and_then(|c| c.IsNextEnabled().ok()).unwrap_or(false),
            can_prev: controls.as_ref().and_then(|c| c.IsPreviousEnabled().ok()).unwrap_or(false),
        });
    });
    out
}

/// Watches the music apps and tells the interface when what they play changes.
pub fn watch_apps<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let mut last: Option<AppMedia> = None;
        loop {
            #[cfg(windows)]
            let now = read_app_media();
            #[cfg(not(windows))]
            let now: Option<AppMedia> = None;
            if now != last {
                crate::browser::emit_all(&app, "appmedia", &now);
                last = now;
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

/// Now playing's buttons for a music app: "playpause", "next", "previous".
pub fn app_action(action: &str) {
    #[cfg(windows)]
    with_sessions(|sessions| {
        let Some(s) = pick(sessions) else { return };
        let _ = match action {
            "next" => s.TrySkipNextAsync().and_then(|op| op.join()),
            "previous" => s.TrySkipPreviousAsync().and_then(|op| op.join()),
            _ => s.TryTogglePlayPauseAsync().and_then(|op| op.join()),
        };
    });
    #[cfg(not(windows))]
    let _ = action;
}

#[cfg(not(windows))]
fn pause_apps() {}
#[cfg(not(windows))]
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

pub fn seek(ms:u64,title:&str)->Result<(),String>{
    let mut ok=false;
    #[cfg(windows)]
    with_sessions(|sessions|{
        let Some(s)=pick(sessions) else{return};
        let current=s.TryGetMediaPropertiesAsync().and_then(|op|op.join()).and_then(|p|p.Title()).map(|t|t.to_string()).unwrap_or_default();
        if current==title && !title.is_empty(){
            ok=s.TryChangePlaybackPositionAsync((ms*10_000) as i64).and_then(|op|op.join()).unwrap_or(false);
        }
    });
    if ok{Ok(())}else{Err("This player cannot seek right now.".into())}
}

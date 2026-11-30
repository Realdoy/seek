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

// Tabs you aren't looking at give their memory back, in two steps:
//
//   hidden 5 min   -> suspended: scripts and timers frozen, memory may be
//                     dropped by WebView2; coming back is instant.
//   hidden 30 min  -> asleep: the webview is closed, only the address and
//                     title are kept; coming back reloads the page.
//
// Never: the tab on screen, or one playing sound. Pins are suspended but
// never put to sleep. (Calls, downloads and typed-but-unsent text come later.)
//
// For testing, SEEK_SUSPEND_SECS and SEEK_SLEEP_SECS shorten the waits.

use crate::browser::{self, Shared};
use crate::tab::{self, State};
use crate::webview2;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

fn secs(var: &str, default: u64) -> Duration {
    Duration::from_secs(std::env::var(var).ok().and_then(|v| v.parse().ok()).unwrap_or(default))
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Suspend,
    Sleep,
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    let suspend_after = secs("SEEK_SUSPEND_SECS", 5 * 60);
    let sleep_after = secs("SEEK_SLEEP_SECS", 30 * 60);
    // One timer for all tabs, not one per tab.
    let tick = (suspend_after / 4).clamp(Duration::from_secs(1), Duration::from_secs(15));
    std::thread::spawn(move || loop {
        std::thread::sleep(tick);
        run(&app, suspend_after, sleep_after);
    });
}

fn run<R: Runtime>(app: &AppHandle<R>, suspend_after: Duration, sleep_after: Duration) {
    let now = Instant::now();
    let due: Vec<(u64, Step)> = {
        let b = app.state::<Shared>();
        let b = b.0.lock().unwrap();
        b.tabs
            .iter()
            .filter(|t| Some(t.id) != b.active)
            .filter_map(|t| {
                let away = now.duration_since(t.hidden_since?);
                match t.state {
                    State::Hidden | State::Suspended if !t.pinned && away >= sleep_after => {
                        Some((t.id, Step::Sleep))
                    }
                    State::Hidden if away >= suspend_after => Some((t.id, Step::Suspend)),
                    _ => None,
                }
            })
            .collect()
    };

    let mut any = false;
    for (id, step) in due {
        let Some(wv) = app.get_webview(&tab::label(id)) else { continue };
        if webview2::playing_audio(&wv) {
            continue;
        }
        // Check again under the lock: the tab may have been brought to the
        // front since the list was made.
        {
            let b = app.state::<Shared>();
            let mut b = b.0.lock().unwrap();
            if b.active == Some(id) {
                continue;
            }
            let Some(t) = b.get_mut(id) else { continue };
            if !matches!(t.state, State::Hidden | State::Suspended) {
                continue;
            }
            t.state = match step {
                Step::Suspend => State::Suspended,
                Step::Sleep => {
                    t.hidden_since = None;
                    State::Asleep
                }
            };
        }
        match step {
            Step::Suspend => webview2::suspend(&wv),
            Step::Sleep => {
                let _ = wv.close();
            }
        }
        any = true;
    }
    if any {
        browser::changed(app);
    }
}

/// By hand, for testing and from the tab's menu.
pub fn suspend_now<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some(t) = app.state::<Shared>().0.lock().unwrap().get_mut(id) {
        if t.state != State::Hidden {
            return;
        }
        t.state = State::Suspended;
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        webview2::suspend(&wv);
    }
    browser::changed(app);
}

pub fn sleep_now<R: Runtime>(app: &AppHandle<R>, id: u64) {
    {
        let shared = app.state::<Shared>();
        let mut b = shared.0.lock().unwrap();
        if b.active == Some(id) {
            return;
        }
        let Some(t) = b.get_mut(id) else { return };
        if !t.state.has_webview() {
            return;
        }
        t.state = State::Asleep;
        t.hidden_since = None;
    }
    if let Some(wv) = app.get_webview(&tab::label(id)) {
        let _ = wv.close();
    }
    browser::changed(app);
}

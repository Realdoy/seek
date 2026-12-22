// Tabs you aren't looking at give their memory back, in two steps:
//
//   hidden a while     -> suspended: scripts and timers frozen, memory may be
//                         dropped by WebView2; coming back is instant.
//   hidden a long while-> asleep: the webview is closed, only the address and
//                         title are kept; coming back reloads the page.
//
// How long is Settings › Tabs › Sleep (Sooner 30 s/5 min, Normal 1/15 min,
// Later 15 min/2 h, Never). Never touched: the tab on screen, a tab playing
// sound, one you asked to keep awake. Pins in the space on screen are
// suspended but not put to sleep.
//
// Also here: closing tabs you haven't looked at for a long time, if asked
// (Settings › Tabs › Close old tabs). Pins are never closed.
//
// When the PC runs short of memory (85 % in use), tabs pause and sleep sooner.
// Battery saver (on battery, Settings › Tabs): freeze after 30 s, sleep after 5 min.
//
// SEEK_SUSPEND_SECS and SEEK_SLEEP_SECS override the waits, for testing.

use crate::browser;
use crate::tab::{self, State};
use crate::webview2;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

fn override_secs(var: &str) -> Option<u64> {
    std::env::var(var).ok().and_then(|v| v.parse().ok())
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Suspend,
    Sleep,
    Close,
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || loop {
        let test = override_secs("SEEK_SUSPEND_SECS").is_some();
        std::thread::sleep(Duration::from_secs(if test { 2 } else { 15 }));
        run(&app);
    });
}

/// Whether the PC runs on its battery right now (false on desktops).
pub fn on_battery() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut s) }.is_ok() {
            return s.ACLineStatus == 0;
        }
    }
    // A battery that is emptying. (The Mac has no such file: counted as plugged in.)
    #[cfg(not(windows))]
    if let Ok(dir) = std::fs::read_dir("/sys/class/power_supply") {
        return dir.flatten().any(|e| {
            let says = |f: &str| std::fs::read_to_string(e.path().join(f)).unwrap_or_default();
            // "Device": a mouse or headset with its own battery.
            says("type").trim() == "Battery" && says("scope").trim() != "Device" && says("status").trim() == "Discharging"
        });
    }
    false
}

/// Battery saver is working: on battery and turned on in Settings.
pub fn saving_battery() -> bool {
    crate::settings::get().battery_saver && on_battery()
}

/// How full the PC's memory is, in percent (0 if unknown).
fn memory_load() -> u32 {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
            return m.dwMemoryLoad;
        }
    }
    #[cfg(not(windows))]
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        return used_percent(&text);
    }
    0
}

/// How much of the memory /proc/meminfo describes is in use.
#[cfg(not(windows))]
fn used_percent(meminfo: &str) -> u32 {
    let kb = |name: &str| meminfo.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok());
    match (kb("MemTotal:"), kb("MemAvailable:")) {
        (Some(total), Some(free)) if total > 0 => (100 - (free.min(total) * 100 / total)) as u32,
        _ => 0,
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    #[test]
    fn memory_in_use() {
        assert_eq!(super::used_percent("MemTotal:  1000 kB\nMemFree: 1 kB\nMemAvailable:  150 kB\n"), 85);
        assert_eq!(super::used_percent("nothing"), 0);
    }
}

fn run<R: Runtime>(app: &AppHandle<R>) {
    let s = crate::settings::get();
    let pace = match (override_secs("SEEK_SUSPEND_SECS"), override_secs("SEEK_SLEEP_SECS")) {
        (Some(a), Some(b)) => Some((a, b)),
        _ => s.pace(),
    };
    // The PC is short of memory (85 %+ in use): background tabs pause at
    // once and go to sleep after 5 minutes, whatever the setting says
    // (except Never).
    let pace = match pace {
        Some((a, b)) if memory_load() >= 85 => Some((a.min(15), b.min(300))),
        // Battery saver: freeze after 30 s, sleep after 5 min.
        Some((a, b)) if saving_battery() => Some((a.min(30), b.min(300))),
        p => p,
    };
    // Theme "By time": the window, its glass and the pages follow the clock.
    if s.theme == "time" {
        use std::sync::atomic::{AtomicU8, Ordering};
        static LAST: AtomicU8 = AtomicU8::new(2);
        let now = (s.effective_theme() == "dark") as u8;
        let was = LAST.swap(now, Ordering::Relaxed);
        if was != 2 && was != now {
            crate::commands::apply_settings(app, serde_json::json!({}));
        }
    }
    // The interfaces stop their animations while saving battery.
    {
        use std::sync::atomic::{AtomicU8, Ordering};
        static LAST: AtomicU8 = AtomicU8::new(2);
        let now = saving_battery() as u8;
        if LAST.swap(now, Ordering::Relaxed) != now {
            browser::emit_all(app, "power", now == 1);
        }
    }
    let close_after = s.close_after_secs();
    let now = Instant::now();
    let wall = crate::history::now();

    let due: Vec<(u64, Step)> = browser::with(app, |b| {
        b.tabs
            .iter()
            // Tabs on screen in any window are never frozen, slept or closed.
            .filter(|t| !b.on_screen(t.id) && !t.keep_awake && !t.audible)
            .filter_map(|t| {
                if let Some(limit) = close_after {
                    if !t.pinned && t.space == b.active_space && wall.saturating_sub(t.last_seen) > limit {
                        return Some((t.id, Step::Close));
                    }
                }
                let (suspend_after, sleep_after) = pace?;
                let away = now.duration_since(t.hidden_since?).as_secs();
                let pinned_here = t.pinned && t.space == b.active_space;
                match t.state {
                    State::Hidden | State::Suspended if !pinned_here && away >= sleep_after => Some((t.id, Step::Sleep)),
                    State::Hidden if away >= suspend_after => Some((t.id, Step::Suspend)),
                    _ => None,
                }
            })
            .collect()
    });

    let mut any = false;
    for (id, step) in due {
        if let Step::Close = step {
            browser::close(app, id);
            continue;
        }
        let Some(wv) = app.get_webview(&tab::label(id)) else { continue };
        if webview2::playing_audio(&wv) {
            continue;
        }
        let still = browser::with(app, |b| {
            if b.on_screen(id) {
                return false;
            }
            let Some(t) = b.get_mut(id) else { return false };
            if !matches!(t.state, State::Hidden | State::Suspended) {
                return false;
            }
            t.state = match step {
                Step::Suspend => State::Suspended,
                _ => {
                    t.hidden_since = None;
                    State::Asleep
                }
            };
            true
        });
        if !still {
            continue;
        }
        match step {
            Step::Suspend => webview2::suspend(&wv),
            _ => {
                let _ = wv.close();
            }
        }
        any = true;
    }
    if any {
        browser::changed(app);
    }
}

/// By hand, from the tab's menu.
pub fn sleep_now<R: Runtime>(app: &AppHandle<R>, id: u64) {
    let ok = browser::with(app, |b| {
        if b.on_screen(id) {
            return false;
        }
        let Some(t) = b.get_mut(id) else { return false };
        if !t.state.has_webview() {
            return false;
        }
        t.state = State::Asleep;
        t.hidden_since = None;
        true
    });
    if ok {
        if let Some(wv) = app.get_webview(&tab::label(id)) {
            let _ = wv.close();
        }
        browser::changed(app);
    }
}

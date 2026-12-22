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
// Loaded pages are what costs memory, so only the few tabs you used last stay
// loaded: with more, the oldest sleep after 5 min on Normal (3 stay), 2 min on
// Sooner (1 stays). Only ones with nothing to lose (Tab::spare), never private
// ones, and none while a download runs.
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
    0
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
    let low = pace.is_some() && memory_load() >= 85;
    let keep = match s.keep_loaded() {
        _ if override_secs("SEEK_SLEEP_SECS").is_some() => None, // a test sets its own waits
        _ if low => Some((1, 60)),
        k => k,
    };
    let keep = keep.filter(|_| !crate::downloads::list().iter().any(|d| d.state == "in_progress"));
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
        // Pages behind that are loaded, and which of them are too many.
        let behind: Vec<Behind> = b
            .tabs
            .iter()
            .filter(|t| t.state.has_webview() && !b.on_screen(t.id))
            .filter_map(|t| {
                let may = t.state == State::Suspended && t.spare && !t.private && !(t.pinned && t.space == b.active_space);
                Some(Behind { id: t.id, away: now.duration_since(t.hidden_since?).as_secs(), may })
            })
            .collect();
        let extra = keep.map_or(vec![], |(n, after)| too_many(behind, n, after));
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
                    State::Suspended if extra.contains(&t.id) => Some((t.id, Step::Sleep)),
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
        // Asked now: a frozen page can't answer any more.
        let draft = matches!(step, Step::Suspend) && webview2::has_draft(&wv, id);
        let still = browser::with(app, |b| {
            if b.on_screen(id) {
                return false;
            }
            let Some(t) = b.get_mut(id) else { return false };
            if !matches!(t.state, State::Hidden | State::Suspended) {
                return false;
            }
            t.spare = false;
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
            Step::Suspend => {
                let spare = webview2::suspend(&wv) && !draft;
                browser::with(app, |b| {
                    if let Some(t) = b.get_mut(id) {
                        t.spare = spare && t.state == State::Suspended;
                    }
                });
            }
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

/// A loaded page that isn't on screen.
struct Behind {
    id: u64,
    /// Seconds since it was last on screen.
    away: u64,
    /// Nothing is lost if it sleeps.
    may: bool,
}

/// The pages to put to sleep so that about `keep` stay loaded: never one of the
/// `keep` used last, nor one looked at less than `after` seconds ago.
fn too_many(mut behind: Vec<Behind>, keep: usize, after: u64) -> Vec<u64> {
    behind.sort_by_key(|t| t.away);
    behind.into_iter().skip(keep).filter(|t| t.may && t.away >= after).map(|t| t.id).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_pages_with_nothing_to_lose_make_room() {
        let tabs = |busy: &[u64]| (1..=6).map(|id| Behind { id, away: (7 - id) * 100, may: !busy.contains(&id) }).collect::<Vec<_>>();
        // 6 was used last (100 s ago), 1 longest ago (600 s).
        assert_eq!(too_many(tabs(&[]), 3, 300), vec![3, 2, 1]);
        assert_eq!(too_many(tabs(&[]), 3, 500), vec![2, 1]);
        // Something typed in 2: it stays, and nobody else goes in its place.
        assert_eq!(too_many(tabs(&[2]), 3, 300), vec![3, 1]);
        assert!(too_many(tabs(&[]), 6, 0).is_empty());
        assert!(too_many(vec![], 1, 0).is_empty());
    }
}

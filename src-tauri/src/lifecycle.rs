// Tabs you aren't looking at give their memory back, in two steps:
//
//   hidden a while     -> suspended: scripts and timers frozen, memory may be
//                         dropped by WebView2; coming back is instant.
//   hidden a long while-> asleep: the webview is closed, only the address and
//                         title are kept; coming back reloads the page.
//
// How long is Settings › Tabs › Sleep (Sooner 30 s/5 min, Normal 1/15 min,
// Later 15 min/2 h, Never), counted from when you left the tab or, if later,
// from its last sound. Never touched: the tab on screen, a tab playing sound,
// a music site that says it's playing (Tab::plays_music), one you asked to keep awake. Pins in the space on screen are
// suspended but not put to sleep.
//
// Nor (on Windows) one that would lose something: a download or a big upload, a
// call (WebView2 refuses to freeze it), typed text, a page that objects to being
// closed (scripts/leave.js), or a site whose notifications you allowed: that one
// isn't frozen either, or nothing would arrive.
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
use crate::tab::{self, State, Tab};
use crate::webview2;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

pub fn override_secs(var: &str) -> Option<u64> {
    std::env::var(var).ok().and_then(|v| v.parse().ok())
}

#[derive(Clone, Copy, Debug, PartialEq)]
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
pub fn memory_load() -> u32 {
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

/// What a tab that isn't on screen is due for, if anything.
/// `pace`: seconds until it's suspended and until it sleeps; None = never.
fn next_step(t: &Tab, active_space: u64, pace: Option<(u64, u64)>, close_after: Option<u64>, now: Instant, wall: u64) -> Option<Step> {
    if t.keep_awake || (t.state.has_webview() && t.plays_music()) {
        return None;
    }
    // The wait starts when the sound stops, not when you left the tab: else a
    // tab you left an hour ago would be frozen in the silence between two songs.
    let since_sound = t.last_sound.map(|s| now.saturating_duration_since(s).as_secs());
    let pinned_here = t.pinned && t.space == active_space;
    if let Some(limit) = close_after {
        let unseen = wall.saturating_sub(t.last_seen).min(since_sound.unwrap_or(u64::MAX));
        if !t.pinned && t.space == active_space && unseen > limit {
            return Some(Step::Close);
        }
    }
    let (suspend_after, sleep_after) = pace?;
    let away = quiet(t, now)?;
    match t.state {
        State::Hidden | State::Suspended if !pinned_here && !t.holds && !t.live && away >= sleep_after => Some(Step::Sleep),
        State::Hidden if away >= suspend_after => Some(Step::Suspend),
        _ => None,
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

    let busy = must_run(app);

    let due: Vec<(u64, Step)> = browser::with(app, |b| {
        // Pages behind that are loaded, and which of them are too many.
        let loaded: Vec<Behind> = b
            .tabs
            .iter()
            .filter(|t| !b.on_screen(t.id) && !busy.contains(&t.id))
            .filter_map(|t| behind(t, b.active_space, now))
            .collect();
        let extra = keep.map_or(vec![], |(n, after)| too_many(loaded, n, after));
        b.tabs
            .iter()
            // Tabs on screen in any window are never frozen, slept or closed.
            .filter(|t| !b.on_screen(t.id) && !busy.contains(&t.id))
            .filter_map(|t| next_step(t, b.active_space, pace, close_after, now, wall).or_else(|| extra.contains(&t.id).then_some(Step::Sleep)).map(|step| (t.id, step)))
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
            // Heard now, whatever was reported before: the wait starts over.
            browser::with(app, |b| {
                if let Some(t) = b.get_mut(id) {
                    t.last_sound = Some(Instant::now());
                }
            });
            continue;
        }
        // Asked now: a frozen page can't answer any more.
        let freeze = matches!(step, Step::Suspend);
        let draft = freeze && webview2::has_draft(&wv, id);
        let stays = cfg!(windows) && if freeze { webview2::in_call(&wv) } else { webview2::wants_to_stay(&wv, id) };
        let still = browser::with(app, |b| {
            if b.on_screen(id) {
                return false;
            }
            let Some(t) = b.get_mut(id) else { return false };
            // Asking took a moment: the next song may have started.
            if !matches!(t.state, State::Hidden | State::Suspended) || t.keep_awake || t.plays_music() {
                return false;
            }
            t.spare = false;
            if stays {
                // Awake from being asked: the next round freezes it again.
                t.holds = true;
                t.state = State::Hidden;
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
            Step::Suspend => {
                let frozen = webview2::suspend(&wv);
                let seen = browser::with(app, |b| {
                    let seen = b.on_screen(id);
                    if let Some(t) = b.get_mut(id).filter(|t| t.state == State::Suspended) {
                        t.spare = frozen && !draft;
                        // It wouldn't freeze: something is going on there, like a call. (WebKit
                        // never freezes a page, which says nothing about this one.)
                        if cfg!(windows) {
                            t.holds = draft || !frozen;
                            if !frozen {
                                t.state = State::Hidden;
                            }
                        }
                    }
                    seen
                });
                // You came back to it while it froze.
                if seen {
                    webview2::wake(&wv);
                }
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

/// Tabs whose page must go on running: it is loading something down or up, or its
/// site may show you notifications.
fn must_run<R: Runtime>(app: &AppHandle<R>) -> Vec<u64> {
    #[allow(unused_mut)]
    let mut out: Vec<u64> = crate::downloads::list().iter().filter(|d| d.state == "in_progress" && d.tab != 0).map(|d| d.tab).collect();
    #[cfg(windows)]
    {
        out.extend(webview2::sending());
        let loaded: Vec<(u64, String)> = browser::with(app, |b| b.tabs.iter().filter(|t| t.state.has_webview() && !b.on_screen(t.id)).map(|t| (t.id, t.url.clone())).collect());
        for (id, url) in loaded {
            let (space, private) = browser::logins_of(app, id);
            let origin = crate::permissions::origin_of(&url).unwrap_or_default();
            if crate::permissions::check(&crate::permissions::Pending { origin, kind: "notifications".into(), space, private, tab: id }) == Some(true) {
                out.push(id);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = app;
    out
}

/// A loaded page that isn't on screen.
struct Behind {
    id: u64,
    /// Seconds since it was last on screen or made sound.
    away: u64,
    /// Nothing is lost if it sleeps.
    may: bool,
}

/// Seconds since a tab was last on screen or, if later, last made sound.
fn quiet(t: &Tab, now: Instant) -> Option<u64> {
    let left = t.hidden_since?;
    Some(now.saturating_duration_since(t.last_sound.map_or(left, |s| s.max(left))).as_secs())
}

/// How a tab counts for `too_many`; not at all if it plays or must stay awake
/// (it takes no place from the others either).
fn behind(t: &Tab, active_space: u64, now: Instant) -> Option<Behind> {
    if !t.state.has_webview() || t.keep_awake || t.plays_music() {
        return None;
    }
    let may = t.state == State::Suspended && t.spare && !t.holds && !t.live && !t.private && !(t.pinned && t.space == active_space);
    Some(Behind { id: t.id, away: quiet(t, now)?, may })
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
mod room_tests {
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

    #[test]
    fn music_never_makes_room() {
        let t0 = Instant::now();
        let at = |secs| t0 + Duration::from_secs(secs);
        let mut t = Tab::new(1, 1, "https://open.spotify.com/".into(), String::new());
        (t.state, t.spare, t.hidden_since) = (State::Suspended, true, Some(t0));
        assert!(behind(&t, 1, at(600)).is_some_and(|b| b.may && b.away == 600));
        // Between two songs: it still says it's playing.
        t.media.state = "playing".into();
        assert!(behind(&t, 1, at(600)).is_none());
        // Elsewhere, and quiet since 10 s: counted from the last sound.
        t.media.state = String::new();
        t.last_sound = Some(at(590));
        assert_eq!(too_many(behind(&t, 1, at(600)).into_iter().collect(), 0, 300), Vec::<u64>::new());
        assert_eq!(too_many(behind(&t, 1, at(890)).into_iter().collect(), 0, 300), vec![1]);
        t.audible = true;
        assert!(behind(&t, 1, at(9000)).is_none());
        t.audible = false;
        t.keep_awake = true;
        assert!(behind(&t, 1, at(9000)).is_none());
    }
}

#[cfg(test)]
mod step_tests {
    use super::*;
    use std::time::Duration;

    const PACE: Option<(u64, u64)> = Some((60, 900));

    /// A tab left at `t0`.
    fn hidden(url: &str, t0: Instant) -> Tab {
        let mut t = Tab::new(1, 1, url.into(), String::new());
        t.state = State::Hidden;
        t.hidden_since = Some(t0);
        t.last_seen = 0;
        t
    }

    fn step(t: &Tab, t0: Instant, secs: u64) -> Option<Step> {
        next_step(t, 1, PACE, None, t0 + Duration::from_secs(secs), secs)
    }

    #[test]
    fn quiet_tabs_still_freeze_and_sleep() {
        let t0 = Instant::now();
        let t = hidden("https://example.com/", t0);
        assert_eq!(step(&t, t0, 59), None);
        assert_eq!(step(&t, t0, 60), Some(Step::Suspend));
        assert_eq!(step(&t, t0, 900), Some(Step::Sleep));
    }

    #[test]
    fn what_would_be_lost_only_freezes() {
        let t0 = Instant::now();
        let mut t = hidden("https://example.com/", t0);
        t.holds = true;
        assert_eq!(step(&t, t0, 5000), Some(Step::Suspend));
        t.state = State::Suspended;
        assert_eq!(step(&t, t0, 5000), None);
        t.holds = false;
        t.live = true; // had the microphone
        assert_eq!(step(&t, t0, 5000), None);
        t.live = false;
        assert_eq!(step(&t, t0, 5000), Some(Step::Sleep));
    }

    #[test]
    fn silence_between_songs_is_not_idle() {
        let t0 = Instant::now();
        let mut t = hidden("https://example.com/radio", t0);
        // An hour of music in the background, which stopped 5 seconds ago.
        t.last_sound = Some(t0 + Duration::from_secs(3595));
        assert_eq!(step(&t, t0, 3600), None);
        assert_eq!(next_step(&t, 1, PACE, Some(1800), t0 + Duration::from_secs(3600), 3600), None);
        // Stopped for good: the usual waits, from there.
        assert_eq!(step(&t, t0, 3595 + 60), Some(Step::Suspend));
        assert_eq!(step(&t, t0, 3595 + 900), Some(Step::Sleep));
    }

    #[test]
    fn spotify_stays_awake_while_it_plays() {
        let t0 = Instant::now();
        let mut t = hidden("https://open.spotify.com/playlist/1", t0);
        t.media.state = "playing".into();
        assert_eq!(step(&t, t0, 100_000), None);
        t.media.state = "paused".into();
        assert_eq!(step(&t, t0, 100_000), Some(Step::Sleep));
    }

    #[test]
    fn a_silent_video_elsewhere_does_not_count() {
        let t0 = Instant::now();
        let mut t = hidden("https://notspotify.com/", t0);
        t.media.state = "playing".into();
        assert_eq!(step(&t, t0, 900), Some(Step::Sleep));
    }
}

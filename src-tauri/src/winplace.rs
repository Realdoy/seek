// Where Seek's windows are and how big, so they come back that way. Kept with
// the tabs in session.json. A window at full size keeps the place it goes back
// to; minimised or full screen changes nothing.

use crate::browser;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, Window};

/// In screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WinPlace {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub max: bool,
}

/// window -> where it was last seen.
static LAST: Mutex<Vec<(String, WinPlace)>> = Mutex::new(Vec::new());

pub fn of(win: &str) -> Option<WinPlace> {
    LAST.lock().unwrap().iter().find(|(l, _)| l == win).map(|(_, p)| *p)
}

fn set(win: &str, p: WinPlace) {
    let mut last = LAST.lock().unwrap();
    last.retain(|(l, _)| l != win);
    last.push((win.to_string(), p));
}

/// Looks where the Seek windows are now.
pub fn read<R: Runtime>(app: &AppHandle<R>) {
    let wins = browser::with(app, |b| b.windows());
    LAST.lock().unwrap().retain(|(l, _)| wins.contains(l));
    for win in &wins {
        let Some(w) = app.get_window(win) else { continue };
        if w.is_minimized().unwrap_or(false) || w.is_fullscreen().unwrap_or(false) || browser::is_full(win) {
            continue;
        }
        let max = w.is_maximized().unwrap_or(false);
        let (Ok(at), Ok(size)) = (w.outer_position(), w.inner_size()) else { continue };
        let now = WinPlace { x: at.x, y: at.y, w: size.width, h: size.height, max };
        // At full size: the size it had before, if that is known.
        set(win, if max { of(win).map_or(now, |p| WinPlace { max, ..p }) } else { now });
    }
}

/// A window moved or changed its size: looks a moment later, when it has come
/// to rest (Windows reports a move before it says the window is at full size).
pub fn moved<R: Runtime>(app: &AppHandle<R>) {
    static SOON: AtomicBool = AtomicBool::new(false);
    if SOON.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        SOON.store(false, Ordering::SeqCst);
        read(&app);
    });
}

/// Puts a window that isn't shown yet where it was, and shows it.
pub fn put<R: Runtime>(w: &Window<R>, p: WinPlace) {
    let screens: Vec<_> = w.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x, m.position().y, m.size().width, m.size().height)).collect();
    let fits = fit(p, &screens);
    let go = || {
        if let Some(p) = fits {
            let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
            let _ = w.set_size(PhysicalSize::new(p.w, p.h));
        }
    };
    go();
    if let Some(p) = fits {
        set(w.label(), p); // at full size it can't be asked for any more
    }
    if p.max && !cfg!(target_os = "linux") {
        let _ = w.maximize();
    }
    let _ = w.show();
    // Linux only places windows that show.
    if cfg!(target_os = "linux") {
        go();
        if p.max {
            let _ = w.maximize();
        }
    }
}

/// The place on the screens there are now, no bigger than its screen. None: its
/// screen is gone, and the top edge, which you move it by, would be out of reach.
fn fit(p: WinPlace, screens: &[(i32, i32, u32, u32)]) -> Option<WinPlace> {
    let shared = |a: i32, al: i32, b: i32, bl: i32| (a.saturating_add(al)).min(b.saturating_add(bl)) - a.max(b);
    let (_, _, sw, sh) = *screens
        .iter()
        .filter(|(x, y, w, h)| shared(p.x, p.w as i32, *x, *w as i32) >= 120 && shared(p.y, 40, *y, *h as i32) >= 20)
        .max_by_key(|(x, _, w, _)| shared(p.x, p.w as i32, *x, *w as i32))?;
    Some(WinPlace { w: p.w.min(sw).max(200), h: p.h.min(sh).max(200), ..p })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_only_goes_where_there_is_a_screen() {
        let p = |x, y, w, h| WinPlace { x, y, w, h, max: false };
        let two = [(0, 0, 1920, 1080), (1920, 0, 1280, 720)];
        assert_eq!(fit(p(100, 50, 1200, 800), &two), Some(p(100, 50, 1200, 800)));
        // Partly out at a side, as you left it.
        assert_eq!(fit(p(-300, 0, 1200, 800), &two), Some(p(-300, 0, 1200, 800)));
        // Its screen was unplugged.
        assert_eq!(fit(p(2000, 100, 1000, 600), &two[..1]), None);
        assert_eq!(fit(p(100, -500, 1000, 600), &two), None);
        assert_eq!(fit(p(i32::MAX, i32::MIN, 1000, 600), &two), None);
        // A smaller screen than before.
        assert_eq!(fit(p(1950, 10, 2400, 1300), &two), Some(p(1950, 10, 1280, 720)));
        assert_eq!(fit(p(0, 0, 1000, 600), &[]), None);
    }
}

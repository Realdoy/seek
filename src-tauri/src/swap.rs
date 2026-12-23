// Switching profiles inside one window. Each profile is a Seek of its own
// (profiles.rs), so the window can't really be shared: the other profile's
// window appears exactly where this one is, drawn and ready, and then this
// one goes out of sight. It looks like one window that changes.
//
// How the two talk, through small files in a profile's data folder:
//   window-here.txt   written by the profile that was asked for once its window
//                     shows; the one that asked waits for it before it hides
//   window-away.txt   there while a profile has a window out of sight:
//                     "all" of them, or "some" (another one still shows)
//   window-leave.txt  asks a profile that is out of sight to close for good
//
// A profile out of sight keeps running for a few minutes, so going back is
// instant and nothing half-typed is lost. Then it closes (its tabs come back
// next time) and costs nothing. Music, downloads, a working agent, private and
// kept-awake tabs hold it open. It never outlives the last window you can see.

use crate::{assistant, browser, control, downloads, lifecycle, profiles};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, Window};

/// How long a profile out of sight stays ready.
const READY_SECS: u64 = 5 * 60;
/// How long to wait for the other profile's window.
const PATIENCE: Duration = Duration::from_secs(20);

/// Windows of this profile that gave their place to another one.
static HIDDEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where a window is, in screen pixels (`--place x,y,width,height,maximized`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max: bool,
}

impl Place {
    fn of<R: Runtime>(w: &Window<R>) -> Option<Place> {
        let (p, s) = (w.outer_position().ok()?, w.inner_size().ok()?);
        Some(Place { x: p.x, y: p.y, w: s.width, h: s.height, max: w.is_maximized().unwrap_or(false) })
    }

    pub fn text(&self) -> String {
        format!("{},{},{},{},{}", self.x, self.y, self.w, self.h, self.max as u8)
    }

    fn read(text: &str) -> Option<Place> {
        let n: Vec<i32> = text.split(',').map(|v| v.parse().ok()).collect::<Option<_>>()?;
        match n[..] {
            [x, y, w, h, max] if (200..20000).contains(&w) && (200..20000).contains(&h) => Some(Place { x, y, w: w as u32, h: h as u32, max: max == 1 }),
            _ => None,
        }
    }

    /// The place another profile gave this one, if it did.
    pub fn asked(args: &[String]) -> Option<Place> {
        Place::read(args.get(args.iter().position(|a| a == "--place")? + 1)?)
    }

    pub fn put<R: Runtime>(&self, w: &Window<R>) {
        let big = w.is_maximized().unwrap_or(false);
        if !self.max {
            if big {
                let _ = w.unmaximize();
            }
            let _ = w.set_position(PhysicalPosition::new(self.x, self.y));
            let _ = w.set_size(PhysicalSize::new(self.w, self.h));
            return;
        }
        // The same screen, by where the middle is. Out of full size it keeps its own size there.
        let (mx, my) = (self.x + self.w as i32 / 2, self.y + self.h as i32 / 2);
        let same = Place::of(w).is_some_and(|p| (p.x..p.x + p.w as i32).contains(&mx) && (p.y..p.y + p.h as i32).contains(&my));
        if big && same {
            return;
        }
        if big {
            let _ = w.unmaximize();
        }
        let _ = w.set_position(PhysicalPosition::new(self.x + 60, self.y + 60));
        let _ = w.maximize();
    }
}

/// Windows fades new windows in and old ones out; between two profiles that
/// would show that they are two.
#[cfg(windows)]
fn fades<R: Runtime>(w: &Window<R>, on: bool) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    let off = windows::core::BOOL::from(!on);
    if let Ok(h) = w.hwnd() {
        let _ = unsafe { DwmSetWindowAttribute(windows::Win32::Foundation::HWND(h.0 as _), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, 4) };
    }
}
#[cfg(not(windows))]
fn fades<R: Runtime>(_: &Window<R>, _: bool) {}

/// Another program may take the keyboard only if the one that has it says so.
fn let_others_front() {
    #[cfg(windows)]
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY) };
}

/// This window gave its place to another profile: nothing in it needs drawing.
pub fn is_hidden(win: &str) -> bool {
    HIDDEN.lock().unwrap().iter().any(|w| w == win)
}

// ---------------------------------------------------------------- the profile you leave

/// Puts another profile in the place of the window you're in. Waits for it:
/// off the main thread only.
pub fn to<R: Runtime>(app: &AppHandle<R>, win: &str, id: &str) -> Result<(), String> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if id == profiles::current() {
        return Ok(());
    }
    let_others_front();
    // It already shows in a window of its own: that one comes forward.
    if profiles::shows(id) {
        return profiles::open(id, None);
    }
    // From the Settings window: the Seek window you were in before.
    let win = if win == browser::MAIN || win.starts_with("win-") { win.to_string() } else { browser::with(app, |b| b.cur().to_string()) };
    let window = app.get_window(&win).ok_or("That window is gone.")?;
    if BUSY.swap(true, Ordering::SeqCst) {
        return Ok(()); // pressed twice
    }
    // The other profile takes this window's usual place, not the whole screen.
    if browser::is_full(&win) {
        browser::leave_full(app, &win);
    }
    let came = bring(id, Place::of(&window));
    if came.is_ok() {
        leave(app, &window);
    }
    BUSY.store(false, Ordering::SeqCst);
    came
}

fn bring(id: &str, place: Option<Place>) -> Result<(), String> {
    profiles::clear_here(id);
    profiles::open(id, place)?;
    let since = Instant::now();
    let mut again = false;
    while !profiles::is_here(id) {
        if since.elapsed() > PATIENCE {
            return Err("That profile didn't open. Try again.".into());
        }
        // It may have been closing for good at that very moment.
        if !again && since.elapsed() > Duration::from_secs(4) && !profiles::runs(id) {
            again = true;
            profiles::open(id, place)?;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}

fn leave<R: Runtime>(app: &AppHandle<R>, window: &Window<R>) {
    let win = window.label().to_string();
    let first = {
        let mut h = HIDDEN.lock().unwrap();
        h.push(win.clone());
        h.len() == 1
    };
    profiles::set_away(Some(showing(app)));
    fades(window, false);
    let _ = window.hide();
    fades(window, true);
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.close();
    }
    assistant::out_of_sight(app);
    browser::layout_window(app, &win);
    browser::save_now(app);
    if first {
        watch(app.clone());
    }
}

/// Whether any window of this profile can still be seen (or is minimized).
fn showing<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.windows().iter().any(|(label, w)| label != "settings" && label != assistant::WINDOW && !is_hidden(label) && w.is_visible().unwrap_or(false))
}

/// While a window is out of sight: closes this profile when it's no longer needed.
fn watch<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let (mut since, mut alone) = (Instant::now(), 0);
        profiles::take_leave(); // an old one
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if HIDDEN.lock().unwrap().is_empty() {
                return;
            }
            let some = showing(&app);
            profiles::set_away(Some(some));
            if some {
                (since, alone) = (Instant::now(), 0);
                continue;
            }
            // Twice in a row: the last window may be changing hands right now.
            alone = if profiles::others_show() { 0 } else { alone + 1 };
            if alone >= 2 || profiles::take_leave() || (due(since.elapsed()) && !busy(&app)) {
                return quit(&app);
            }
        }
    });
}

/// Ready for a few minutes; less when the PC is short of memory, and for as
/// long as you like when tabs never sleep either.
fn due(away: Duration) -> bool {
    let secs = match lifecycle::override_secs("SEEK_SLEEP_SECS").or(crate::settings::get().pace().map(|p| p.1)) {
        None => return false,
        Some(s) if lifecycle::memory_load() >= 85 => s.min(60),
        Some(s) => s.min(READY_SECS),
    };
    away.as_secs() >= secs
}

/// Something here goes on without a window, or would be lost.
fn busy<R: Runtime>(app: &AppHandle<R>) -> bool {
    control::working()
        || downloads::list().iter().any(|d| d.state == "in_progress")
        || browser::with(app, |b| b.tabs.iter().any(|t| (t.private && !t.is_start()) || (t.state.has_webview() && (t.keep_awake || t.plays_music()))))
}

fn quit<R: Runtime>(app: &AppHandle<R>) {
    // The same way as the X: saves the tabs, then everything closes with it.
    if let Some(w) = app.get_window(browser::MAIN) {
        let _ = w.close();
    }
}

// ---------------------------------------------------------------- the profile that comes

/// Started for another profile's place, its window still unseen.
static COMING: Mutex<Option<Place>> = Mutex::new(None);

/// The first window is built unseen and shows once its interface is drawn.
pub fn coming<R: Runtime>(app: &AppHandle<R>, window: &Window<R>, place: Place) {
    *COMING.lock().unwrap() = Some(place);
    fades(window, false);
    if !place.max {
        place.put(window);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // The profile you leave stays on screen meanwhile; before its PATIENCE runs out.
        std::thread::sleep(Duration::from_secs(12));
        drawn(&app); // whatever happened, there must be a window
    });
}

/// The interface of the first window asked where the page goes: it has drawn.
pub fn drawn<R: Runtime>(app: &AppHandle<R>) {
    let Some(place) = COMING.lock().unwrap().take() else { return };
    let Some(w) = app.get_window(browser::MAIN) else { return };
    show(&w, Some(place));
    arrived(w);
}

fn show<R: Runtime>(w: &Window<R>, place: Option<Place>) {
    if let Some(p) = place {
        p.put(w);
    }
    let _ = w.show();
    // Linux only places windows that show.
    if let (true, Some(p)) = (cfg!(target_os = "linux"), place) {
        p.put(w);
    }
    let _ = w.set_focus();
}

/// Tells the profile that asked, a moment later: it stays underneath until
/// this window has painted, so nothing flickers.
fn arrived<R: Runtime>(w: Window<R>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        profiles::set_here();
        std::thread::sleep(Duration::from_millis(400));
        fades(&w, true);
    });
}

/// Seek was started again for this profile while it runs. Windows out of sight
/// come back, the last one at the place it was given. False: there are none.
pub fn back<R: Runtime>(app: &AppHandle<R>, place: Option<Place>) -> bool {
    let wins = std::mem::take(&mut *HIDDEN.lock().unwrap());
    profiles::set_away(None);
    let Some(last) = wins.last().cloned() else { return false };
    for win in &wins {
        let Some(w) = app.get_window(win) else { continue };
        fades(&w, false);
        show(&w, place.filter(|_| *win == last));
        browser::layout_window(app, win);
        arrived(w);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_survives_the_command_line() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let p = Place { x: -1920, y: 40, w: 1280, h: 820, max: false };
        assert_eq!(Place::asked(&args(&["seek", "--profile", "p1", "--place", &p.text()])), Some(p));
        for bad in ["", "1,2,3", "0,0,10,10,0", "0,0,1280,820,0,1", "a,0,1280,820,0"] {
            assert_eq!(Place::asked(&args(&["seek", "--place", bad])), None, "{bad}");
        }
        assert_eq!(Place::asked(&args(&["seek", "--place"])), None);
        assert_eq!(Place::asked(&args(&["seek", "--profile", "p1"])), None);
    }
}

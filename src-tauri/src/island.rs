// Island layout (Settings › Layout › Island): the page fills the window and
// Seek's controls float over it: a dock at the bottom (back/forward, the
// address pill, the tabs as icons, +, Claude, spaces, Now playing) and the
// window buttons in the top-right corner.
//
// Each floating piece is its own small webview (dock.html), shaped with a
// rounded window region and kept above the page, so the page really shows
// around it. Only these small areas are drawn; nothing is blurred. The dock
// tucks itself away after a few seconds of not being used and comes back
// when the pointer reaches the bottom edge (a cheap cursor check, only while
// it's away), and stays away while a video is full screen.

use crate::browser;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, WebviewBuilder, WebviewUrl};

pub const DOCK_H: f64 = 58.0;
const DOCK_MAX_W: f64 = 860.0;
const CTL_W: f64 = 112.0;
const CTL_H: f64 = 36.0;

pub fn dock_label(win: &str) -> String {
    format!("ui-dock-{win}")
}
fn ctl_label(win: &str) -> String {
    format!("ui-ctl-{win}")
}

/// Windows whose dock is tucked away, and when the pointer last used it.
static AWAY: Mutex<Vec<(String, bool, Instant)>> = Mutex::new(Vec::new());

fn is_away(win: &str) -> bool {
    AWAY.lock().unwrap().iter().any(|(w, away, _)| w == win && *away)
}

fn set_away(win: &str, away: bool) {
    let mut a = AWAY.lock().unwrap();
    a.retain(|(w, _, _)| w != win);
    a.push((win.to_string(), away, Instant::now()));
}

/// F11: the dock and the window buttons go at once; both come back at its edge.
pub fn full<R: Runtime>(app: &AppHandle<R>, win: &str, on: bool) {
    if active() {
        set_away(win, on);
        let _ = app.emit_to(dock_label(win).as_str(), "full-screen", on);
    }
}

/// Whether a window's dock tucks itself away: your setting, or F11.
fn hides(win: &str) -> bool {
    crate::settings::get().island_autohide || browser::is_full(win)
}

pub fn active() -> bool {
    crate::settings::get().layout == "island"
}

fn window_logical<R: Runtime>(app: &AppHandle<R>, win: &str) -> Option<(f64, f64, f64)> {
    let w = app.get_window(win)?;
    let scale = w.scale_factor().ok()?;
    let s = browser::interface_size(app, win);
    Some((s.width, s.height, scale))
}

fn build<R: Runtime>(app: &AppHandle<R>, win: &str, label: &str, page: &str, pos: (f64, f64), size: (f64, f64)) -> Option<tauri::Webview<R>> {
    if let Some(wv) = app.get_webview(label) {
        return Some(wv);
    }
    let window = app.get_window(win)?;
    let mut b = WebviewBuilder::new(label, WebviewUrl::App(page.into()))
        .transparent(true)
        .on_navigation(|url| crate::omnibox::is_interface(url))
        .disable_drag_drop_handler()
        .browser_extensions_enabled(crate::extensions::enabled())
        .additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    if let Some(p) = crate::interface::profile() {
        b = b.profile_identifier(p);
    }
    let wv = window.add_child(b, LogicalPosition::new(pos.0, pos.1), LogicalSize::new(size.0, size.1)).ok()?;
    #[cfg(windows)]
    crate::pagelook::interface(&wv);
    Some(wv)
}

/// Puts a window's floating controls where they belong, or removes them when
/// the layout isn't Island. Call after anything that changes the window or
/// what's on top (a page shown, resize, full screen, settings).
pub fn sync<R: Runtime>(app: &AppHandle<R>, win: &str) {
    let full = browser::with(app, |b| b.fullscreen.map_or(false, |id| b.get(id).map_or(false, |t| t.win() == win)));
    let minimized = crate::swap::is_hidden(win) || app.get_window(win).and_then(|w| w.is_minimized().ok()).unwrap_or(false);
    if !active() {
        for l in [dock_label(win), ctl_label(win)] {
            if let Some(wv) = app.get_webview(&l) {
                let _ = wv.close();
            }
        }
        // Coming back to Island starts with the dock out.
        AWAY.lock().unwrap().retain(|(w, _, _)| w != win);
        return;
    }
    let Some((w, h, scale)) = window_logical(app, win) else { return };
    let top = crate::settings::get().island_top;
    // At the top the dock stays clear of the window buttons in the corner.
    let room = if top { 2.0 * (CTL_W + 20.0) } else { 48.0 };
    let dw = (w - room).min(DOCK_MAX_W).max(320.0);
    let dock_pos = (((w - dw) / 2.0).round(), if top { 10.0 } else { (h - DOCK_H - 14.0).round() });
    let ctl_pos = ((w - CTL_W - 10.0).round(), 10.0);
    let hide_dock = full || minimized || (is_away(win) && hides(win));
    let hide_ctl = full || minimized || (is_away(win) && browser::is_full(win));
    if let Some(d) = build(app, win, &dock_label(win), "dock.html", dock_pos, (dw, DOCK_H)) {
        if hide_dock {
            let _ = d.hide();
        } else {
            let _ = d.set_position(LogicalPosition::new(dock_pos.0, dock_pos.1));
            let _ = d.set_size(LogicalSize::new(dw, DOCK_H));
            let _ = d.show();
            crate::webview2::float_on_top(&d, ((dw * scale) as i32, (DOCK_H * scale) as i32), (18.0 * scale) as i32);
        }
    }
    if let Some(c) = build(app, win, &ctl_label(win), "dock.html?part=controls", ctl_pos, (CTL_W, CTL_H)) {
        if hide_ctl {
            let _ = c.hide();
        } else {
            let _ = c.set_position(LogicalPosition::new(ctl_pos.0, ctl_pos.1));
            let _ = c.show();
            crate::webview2::float_on_top(&c, ((CTL_W * scale) as i32, (CTL_H * scale) as i32), (12.0 * scale) as i32);
        }
    }
}

/// The dock was used (pointer on it, a click): it stays out a while longer.
pub fn touched(win: &str) {
    set_away(win, false);
}

/// Tucks docks away after a few idle seconds and brings them back when the
/// pointer reaches a window's bottom edge. Cheap: one cursor read every 250 ms,
/// and nothing at all when the layout isn't Island.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));
        if !active() {
            continue;
        }
        let Some((cx, cy)) = cursor() else { continue };
        for win in browser::with(&app, |b| b.windows()) {
            let Some(w) = app.get_window(&win) else { continue };
            let (Ok(p), Ok(s), Ok(scale)) = (w.inner_position(), w.inner_size(), w.scale_factor()) else { continue };
            let inside_x = cx >= p.x && cx < p.x + s.width as i32;
            let bottom = p.y + s.height as i32;
            let dock_zone = ((DOCK_H + 28.0) * scale) as i32;
            let strip = (6.0 * scale) as i32;
            let (near, edge) = if crate::settings::get().island_top {
                let below = |reach: i32| inside_x && cy >= p.y && cy <= p.y + reach;
                (below(dock_zone), below(strip))
            } else {
                let above = |reach: i32| inside_x && cy <= bottom && cy >= bottom - reach;
                (above(dock_zone), above(strip))
            };
            let away = is_away(&win);
            // Reached the edge, or "Hide it when not used" was just turned off.
            if away && (edge || !hides(&win)) {
                set_away(&win, false);
                sync(&app, &win);
            } else if !away && near {
                touched(&win);
            } else if !away && hides(&win) {
                let used = AWAY.lock().unwrap().iter().find(|(x, _, _)| *x == win).map(|(_, _, t)| t.elapsed());
                let Some(since) = used else {
                    touched(&win); // just switched to Island: show the dock a while first
                    continue;
                };
                if since > Duration::from_secs(3) && !browser::with(&app, |b| b.state_of_overlay(&win)) {
                    set_away(&win, true);
                    sync(&app, &win);
                }
            }
        }
    });
}

#[cfg(windows)]
fn cursor() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x, p.y))
}

#[cfg(not(windows))]
fn cursor() -> Option<(i32, i32)> {
    None
}

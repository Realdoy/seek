// What the interface may ask for. Async, so they run off the main thread:
// making a webview waits on the main thread, which must stay free.
// Only Seek's own webviews may call these: main.rs checks who is calling.
// (capabilities/default.json only covers Tauri's own commands.)

use crate::browser::{self, Snapshot};
use crate::settings::Settings;
use crate::webview2::{self, Nav};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};

type Res<T> = Result<T, String>;

/// Saves settings and puts them into effect everywhere.
pub fn apply_settings<R: Runtime>(app: &AppHandle<R>, patch: Value) -> Settings {
    let s = crate::settings::update(patch);
    crate::shield::set_enabled(s.adblock);
    crate::glass(app, s.glass);
    browser::layout(app);
    webview2::refresh_settings(app);
    crate::control::sync(app);
    crate::discord::sync(app);
    crate::assistant::settings_changed(app);
    browser::emit_all(app, "settings", s.clone());
    s
}

// ---- the Settings window (Settings, History, Bookmarks in a window of their own)

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct WindowPlace {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

const SETTINGS_PLACE: &str = "settings-window.json";

/// Opens the Settings window (or brings it forward) on a panel and section.
#[tauri::command]
pub async fn open_settings_window(app: AppHandle, panel: Option<String>, section: Option<String>, arg: Option<String>) -> Res<()> {
    settings_window(app, panel, section, arg)
}

/// Off the main thread: it waits for it to make the window.
pub fn settings_window<R: Runtime>(app: AppHandle<R>, panel: Option<String>, section: Option<String>, arg: Option<String>) -> Res<()> {
    let payload = serde_json::json!({ "panel": panel.clone().unwrap_or_else(|| "settings".into()), "section": section, "arg": arg });
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to("settings", "open-panel", payload);
        return Ok(());
    }
    let q = |s: &Option<String>| s.as_deref().map(|v| v.replace(['&', '#', '?', '='], "")).unwrap_or_default();
    let url = format!("index.html?window=settings&panel={}&section={}&arg={}", q(&panel), q(&section), q(&arg));
    let place: WindowPlace = crate::store::load(SETTINGS_PLACE);
    let mut b = tauri::WebviewWindowBuilder::new(&app, "settings", tauri::WebviewUrl::App(url.into()))
        .title("Seek Settings")
        .on_navigation(|url| crate::omnibox::is_interface(url))
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars())
        // As on the main interface: Windows' file-drop catcher would swallow a
        // picture dropped on the profile editor.
        .disable_drag_drop_handler()
        .min_inner_size(640.0, 460.0)
        .inner_size(if place.w > 300.0 { place.w } else { 980.0 }, if place.h > 300.0 { place.h } else { 700.0 });
    b = if place.w > 300.0 { b.position(place.x, place.y) } else { b.center() };
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    if let Some(p) = crate::interface::profile() {
        b = b.profile_identifier(p);
    }
    let w = b.build().map_err(|e| e.to_string())?;
    browser::interface_made(w.as_ref());
    crate::glass(&app, crate::settings::get().glass); // its title bar follows Seek's theme
    let win = w.clone();
    w.on_window_event(move |e| {
        if matches!(e, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) | tauri::WindowEvent::CloseRequested { .. }) {
            let scale = win.scale_factor().unwrap_or(1.0);
            if let (Ok(pos), Ok(size), Ok(false), Ok(false)) = (win.outer_position(), win.inner_size(), win.is_minimized(), win.is_fullscreen()) {
                let (pos, size) = (pos.to_logical::<f64>(scale), size.to_logical::<f64>(scale));
                crate::store::save(SETTINGS_PLACE, &WindowPlace { x: pos.x, y: pos.y, w: size.width, h: size.height });
            }
        }
    });
    Ok(())
}

// ---- now playing

/// The "Now playing" card's buttons: play, pause, nexttrack, previoustrack.
#[tauri::command]
pub async fn media_action(app: AppHandle, id: u64, action: String) {
    if !["play", "pause", "nexttrack", "previoustrack", "pip"].contains(&action.as_str()) {
        return;
    }
    if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
        if action == "pip" {
            webview2::picture_in_picture(&wv);
            return;
        }
        webview2::post_json(&wv, serde_json::json!({ "seekMedia": action }).to_string());
    }
}

/// The hover card's memory line: the page process's memory, and how many
/// open tabs share that process (same site), or None when it has none.
#[tauri::command]
pub async fn tab_memory(app: AppHandle, id: u64) -> Option<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let procs = webview2::page_processes(&app);
        let pid = *procs.get(&id)?;
        let shared = procs.values().filter(|p| **p == pid).count();
        let mb = webview2::process_memory(pid) as f64 / 1_048_576.0;
        Some(serde_json::json!({ "mb": mb.round(), "shared": shared }))
    })
    .await
    .ok()
    .flatten()
}

// ---- new-tab picture

/// Your new-tab picture (made small by the interface first), kept in Seek's folder.
#[tauri::command]
pub async fn newtab_image_set(app: AppHandle, data: String) -> Res<()> {
    if !data.starts_with("data:image/jpeg;base64,") || data.len() > 4_000_000 {
        return Err("That picture can't be used.".into());
    }
    if !crate::store::write(&crate::store::path("newtab-image.txt"), data.as_bytes()) {
        return Err("That picture couldn't be saved. Is the disk full?".into());
    }
    let _ = tauri::Emitter::emit(&app, "newtab-image", ());
    Ok(())
}

#[tauri::command]
pub async fn newtab_image_get() -> Option<String> {
    std::fs::read_to_string(crate::store::path("newtab-image.txt")).ok()
}

// ---- skins (skins.rs)

async fn aside<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn skins_mine() -> Vec<crate::skins::Skin> {
    crate::skins::mine()
}

#[tauri::command]
pub async fn skins_market(again: bool) -> Res<Vec<crate::skins::Skin>> {
    aside(move || crate::skins::market(again)).await
}

#[tauri::command]
pub async fn skin_picture(id: String) -> Option<String> {
    crate::skins::picture(&id)
}

#[tauri::command]
pub async fn skin_get(id: String) -> Res<crate::skins::Skin> {
    aside(move || crate::skins::get(&id)).await
}

/// Puts a skin on, or with no id takes it off.
#[tauri::command]
pub async fn skin_wear(app: AppHandle, id: Option<String>, layout: bool) -> Res<Settings> {
    let patch = aside(move || match id {
        Some(id) => crate::skins::wear(&id, layout),
        None => crate::skins::off(),
    })
    .await?;
    let s = apply_settings(&app, patch);
    let _ = tauri::Emitter::emit(&app, "newtab-image", ());
    Ok(s)
}

#[tauri::command]
pub async fn skin_remove(id: String) {
    crate::skins::remove(&id);
}

#[tauri::command]
pub async fn skin_save(name: String, by: String, about: String, tags: Vec<String>, accent: String, layout: bool) -> Res<crate::skins::Skin> {
    crate::skins::save_mine(&name, &by, &about, tags, &accent, layout)
}

#[tauri::command]
pub async fn skin_import(text: String) -> Res<crate::skins::Skin> {
    aside(move || crate::skins::import(&text)).await
}

/// Saves a skin as a file in Downloads and shows it there.
#[tauri::command]
pub async fn skin_export(id: String) -> Res<()> {
    show_file(&aside(move || crate::skins::export(&id)).await?);
    Ok(())
}

/// Gets a skin of yours ready for GitHub's form; its picture goes to Downloads.
#[tauri::command]
pub async fn skin_share(id: String) -> Res<crate::skins::Sharing> {
    let s = aside(move || crate::skins::share(&id)).await?;
    if let Some(f) = &s.file {
        show_file(f);
    }
    Ok(s)
}

fn show_file(file: &std::path::Path) {
    #[cfg(windows)]
    explorer("/select,", file);
    #[cfg(not(windows))]
    crate::os::show(file);
}

// ---- sync between PCs

#[tauri::command]
pub async fn sync_status() -> crate::sync::Status {
    crate::sync::status()
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> Res<String> {
    let r = tauri::async_runtime::spawn_blocking(crate::sync::sync_now).await.map_err(|e| e.to_string())?;
    browser::changed(&app);
    r
}

/// Sets the sync passphrase ("" removes it).
#[tauri::command]
pub async fn sync_passphrase(passphrase: String) -> Res<()> {
    crate::sync::set_passphrase(&passphrase)
}

/// OneDrive's Seek folder on this PC, if OneDrive is set up.
#[tauri::command]
pub async fn sync_onedrive() -> Option<String> {
    crate::sync::onedrive()
}

// ---- reading list

#[tauri::command]
pub async fn readlist() -> Vec<crate::readlist::Item> {
    crate::readlist::all()
}

/// Saves a page for later: the given one, or the tab in front.
#[tauri::command]
pub async fn readlist_add(app: AppHandle, url: Option<String>, title: Option<String>) -> Res<()> {
    let (url, title) = match url {
        Some(u) => (u, title.unwrap_or_default()),
        None => browser::save_for_later_info(&app).ok_or("Open a page first.")?,
    };
    if crate::readlist::add(&url, &title) { Ok(()) } else { Err("This page can't be saved for later.".into()) }
}

#[tauri::command]
pub async fn readlist_mark(url: String, read: bool) {
    crate::readlist::mark(&url, read);
}

#[tauri::command]
pub async fn readlist_remove(url: String) {
    crate::readlist::remove(&url);
}

/// Whether battery saver is working now (the interface stops animations).
#[tauri::command]
pub async fn power_saving() -> bool {
    crate::lifecycle::saving_battery()
}

/// "Sleep all other tabs": every tab not on screen gives its memory back now.
#[tauri::command]
pub async fn sleep_others(app: AppHandle) -> usize {
    browser::sleep_others(&app)
}

/// The hover preview's picture of a tab, if Seek has one.
#[tauri::command]
pub async fn tab_preview(id: u64) -> Option<String> {
    crate::preview::get(id)
}

/// The pointer came onto the column: picture the tab in front now.
#[tauri::command]
pub async fn picture_front(app: AppHandle, webview: tauri::Webview) {
    let win = webview.window().label().to_string();
    let id = browser::snapshot_for(&app, &win).active;
    if let Some(id) = id {
        browser::picture_soon(&app, id, 0);
    }
}

/// A new Seek window (Ctrl+N, or the menu).
#[tauri::command]
pub async fn new_window(app: AppHandle) -> Res<()> {
    browser::new_window(&app, None, None).map(|_| ())
}

/// A tab into another Seek window, from the tab's menu.
#[tauri::command]
pub async fn move_to_window(app: AppHandle, id: u64, window: String) -> Res<()> {
    browser::move_to_window(&app, id, &window)
}

/// "Move to new window", or a tab dropped outside its column: over another
/// Seek window it joins that one, elsewhere it gets a new window. `x`, `y`:
/// screen pixels where it was dropped.
#[tauri::command]
pub async fn detach_tab(app: AppHandle, id: u64, x: Option<f64>, y: Option<f64>) -> Res<()> {
    // Esc ends a drag while the mouse button is still down: nothing was dropped.
    if x.is_some() && mouse_held() {
        return Ok(());
    }
    // Off the main thread on purpose: making and moving pages waits on it.
    browser::detach(&app, id, x.zip(y))
}

#[cfg(windows)]
fn mouse_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 }
}
#[cfg(not(windows))]
fn mouse_held() -> bool {
    false
}

/// "Move back into this window".
#[tauri::command]
pub async fn attach_tab(app: AppHandle, id: u64) {
    browser::attach(&app, id);
}

/// Settings › About: shows the welcome tour in the main window.
#[tauri::command]
pub async fn open_welcome(app: AppHandle) {
    crate::browser::ui_open(&app, "welcome", serde_json::json!({}));
}

/// Now playing's buttons for a music app outside Seek (Spotify, Apple Music).
#[tauri::command]
pub async fn app_media_action(action: String) {
    let _ = tauri::async_runtime::spawn_blocking(move || crate::music::app_action(&action)).await;
}

/// Now playing's bar for a music app: jump to a point in the song.
#[tauri::command]
pub async fn app_media_seek(seconds: f64) {
    let _ = tauri::async_runtime::spawn_blocking(move || crate::music::app_seek(seconds)).await;
}

/// Now playing's bar for a tab: jump to a point in what it plays.
#[tauri::command]
pub async fn media_seek(app: AppHandle, id: u64, seconds: f64) {
    if let Some(wv) = app.get_webview(&crate::tab::label(id)) {
        webview2::post_json(&wv, serde_json::json!({ "seekMedia": "seekto", "seekTime": seconds.max(0.0) }).to_string());
    }
}

/// Settings › Music › Connect Spotify.
#[tauri::command]
pub async fn spotify_status() -> serde_json::Value {
    crate::spotify::status()
}

#[tauri::command]
pub async fn spotify_connect(app: AppHandle, client_id: String) -> Result<(), String> {
    crate::spotify::connect(&app, client_id)
}

#[tauri::command]
pub async fn spotify_disconnect(app: AppHandle) {
    crate::spotify::disconnect(&app);
}

/// The card's ♥.
#[tauri::command]
pub async fn spotify_like(on: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || crate::spotify::like(on)).await.map_err(|e| e.to_string())?
}

/// The card's Up next.
#[tauri::command]
pub async fn spotify_queue() -> Result<Vec<serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(crate::spotify::queue).await.map_err(|e| e.to_string())?
}

/// Settings › Music / the music button: opens the music tab.
#[tauri::command]
pub async fn open_music(app: AppHandle) {
    crate::music::open(&app);
}

// ---- downloads

#[tauri::command]
pub async fn downloads_list() -> Vec<crate::downloads::Download> {
    crate::downloads::list()
}

#[tauri::command]
pub async fn download_cancel(app: AppHandle, id: u64) {
    let _ = app.run_on_main_thread(move || webview2::cancel_download(id));
}

/// Opens or shows (`/select,`) a file or folder in File Explorer. Quoted by
/// hand: Explorer cuts an unquoted "Invoice, May.pdf" off at the comma.
#[cfg(windows)]
fn explorer(how: &str, file: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer").raw_arg(format!("{how}\"{}\"", file.display())).creation_flags(0x0800_0000).spawn();
}

/// Keep or Delete for a program waiting for Windows' "Keep this file?" question.
#[tauri::command]
pub async fn download_confirm(app: AppHandle, id: u64, keep: Option<bool>) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || webview2::confirm_download(&a, id, keep.unwrap_or(true)));
}

/// The folder downloads go to: where the newest one went, else Downloads.
#[tauri::command]
pub async fn downloads_folder() -> Res<()> {
    let newest = crate::downloads::list().into_iter().find(|d| d.state == "done" && !d.file.is_empty());
    let dir = newest
        .and_then(|d| std::path::Path::new(&d.file).parent().map(|p| p.to_path_buf()))
        .filter(|p| p.exists())
        .or_else(|| crate::os::home().map(|h| h.join("Downloads")))
        .ok_or("Couldn't find the Downloads folder.")?;
    #[cfg(windows)]
    explorer("", &dir);
    #[cfg(not(windows))]
    crate::os::open(dir.as_os_str());
    Ok(())
}

/// Opens a downloaded file with its usual app.
#[tauri::command]
pub async fn download_open(id: u64) -> Res<()> {
    let d = crate::downloads::get(id).ok_or("It's gone from the list.")?;
    if !std::path::Path::new(&d.file).exists() {
        return Err("The file isn't there any more.".into());
    }
    #[cfg(windows)]
    explorer("", d.file.as_ref());
    #[cfg(not(windows))]
    crate::os::open(d.file.as_ref());
    Ok(())
}

/// Shows a downloaded file in File Explorer.
#[tauri::command]
pub async fn download_show(id: u64) -> Res<()> {
    let d = crate::downloads::get(id).ok_or("It's gone from the list.")?;
    #[cfg(windows)]
    {
        if std::path::Path::new(&d.file).exists() {
            explorer("/select,", d.file.as_ref());
        } else if let Some(dir) = std::path::Path::new(&d.file).parent() {
            explorer("", dir);
        }
    }
    #[cfg(not(windows))]
    crate::os::show(std::path::Path::new(&d.file));
    Ok(())
}

#[tauri::command]
pub async fn downloads_clear(app: AppHandle) {
    crate::downloads::clear();
    crate::downloads::changed(&app);
}

#[tauri::command]
pub async fn download_remove(app: AppHandle, id: u64) {
    crate::downloads::remove(id);
    crate::downloads::changed(&app);
}

/// Checks a download with VirusTotal (virustotal.rs). A big file takes a moment to read.
#[tauri::command]
pub async fn download_virustotal(app: AppHandle, id: u64) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || crate::virustotal::check_download(&app, id)).await.map_err(|e| e.to_string())?
}

/// "Check a link": the address you saw and sent.
#[tauri::command]
pub async fn link_virustotal(app: AppHandle, url: String) -> Res<()> {
    crate::virustotal::check_link(&app, None, &url, true)
}

// ---- what a website asks (boxes.rs) and printing (print.rs): only on Windows,
// where the engine's own would look like another browser

#[tauri::command]
pub async fn box_open(app: AppHandle, tab: u64) {
    #[cfg(windows)]
    crate::boxes::opened(&app, tab);
    #[cfg(not(windows))]
    let _ = (app, tab);
}

#[tauri::command]
pub async fn box_answer(app: AppHandle, id: u64, yes: bool, values: Vec<String>, tick: bool) {
    #[cfg(windows)]
    crate::boxes::answer(&app, id, yes, values, tick);
    #[cfg(not(windows))]
    let _ = (app, id, yes, values, tick);
}

/// "This site isn't safe": back to the page before it, or the tab goes.
#[tauri::command]
pub async fn leave_unsafe(app: AppHandle, id: u64) {
    browser::leave_unsafe(&app, id);
}

/// The engine's own page instead of Seek's card: only there can you go on to a
/// site that isn't safe, and see why it isn't.
#[tauri::command]
pub async fn show_engine_page(app: AppHandle, id: u64) {
    browser::page_failed(&app, id, None);
}

#[cfg(windows)]
use crate::print::Options as PrintOptions;
#[cfg(not(windows))]
type PrintOptions = serde_json::Value;

/// Off the main thread: the engine and Windows take their time. Elsewhere the
/// interface never asks for it.
async fn printing<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn print_start(app: AppHandle, id: u64) -> Res<Option<serde_json::Value>> {
    #[cfg(windows)]
    return printing(move || crate::print::start(&app, id)).await;
    #[cfg(not(windows))]
    printing(move || Ok(drop((app, id))).map(|_| None)).await
}

#[tauri::command]
pub async fn print_preview(app: AppHandle, id: u64, o: PrintOptions) -> Res<u32> {
    #[cfg(windows)]
    return printing(move || crate::print::preview(&app, id, o)).await;
    #[cfg(not(windows))]
    printing(move || Ok(drop((app, id, o))).map(|_| 0)).await
}

#[tauri::command]
pub async fn print_page(n: u32) -> Res<String> {
    #[cfg(windows)]
    return printing(move || crate::print::picture(n)).await;
    #[cfg(not(windows))]
    printing(move || Ok(n.to_string())).await
}

#[tauri::command]
pub async fn print_go(app: AppHandle, id: u64, o: PrintOptions) -> Res<()> {
    #[cfg(windows)]
    return printing(move || crate::print::go(&app, id, o)).await;
    #[cfg(not(windows))]
    printing(move || Ok(drop((app, id, o)))).await
}

#[tauri::command]
pub async fn print_save(app: AppHandle, title: String) -> Res<Option<String>> {
    #[cfg(windows)]
    return printing(move || crate::print::save(&app, &title)).await;
    #[cfg(not(windows))]
    printing(move || Ok(drop((app, title))).map(|_| None)).await
}

#[tauri::command]
pub async fn print_engine(app: AppHandle, id: u64) {
    #[cfg(windows)]
    crate::print::windows_box(&app, id);
    #[cfg(not(windows))]
    let _ = (app, id);
}

#[tauri::command]
pub async fn print_end() {
    #[cfg(windows)]
    crate::print::end();
}

// ---- permissions (permissions.rs)

/// The column's "github.com wants to use your camera" card. `choice`: once,
/// session, always, block, never, or dismiss (the X: not now).
#[tauri::command]
pub async fn permission_answer(app: AppHandle, id: u64, choice: String) {
    settle_permission(&app, id, &choice);
}

pub fn settle_permission<R: Runtime>(app: &AppHandle<R>, id: u64, choice: &str) {
    let settled = crate::permissions::answer(id, choice);
    let space = settled.first().map(|s| s.2.space.clone());
    webview2::answer_permissions(app, settled);
    if let (Some(space), "always" | "never") = (space, choice) {
        webview2::mirror_permissions(app, &space);
    }
}

/// The card for a page that doesn't answer: "Reload".
/// "Website broken?": reloads without the ad blocker. Says whether it was on.
#[tauri::command]
pub async fn website_broken(app: AppHandle, id: u64) -> Result<bool, String> {
    crate::trouble::reload_plain(&app, id)
}

#[tauri::command]
pub async fn diagnosis(app: AppHandle, id: u64) -> String {
    tauri::async_runtime::spawn_blocking(move || crate::trouble::diagnosis(&app, id)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn restart_page(app: AppHandle, id: u64) {
    browser::restart_page(&app, id);
}

/// The card for an AI app: the same choices, on this site or on every site.
#[tauri::command]
pub async fn agent_permission_answer(app: AppHandle, id: u64, choice: String, everywhere: bool) {
    let ids = crate::permissions::answer_agent(id, &choice, everywhere);
    browser::emit_all(&app, "agent-perm-done", serde_json::json!({ "ids": ids }));
}

/// Settings › Permissions: every answer, with the names of the spaces.
#[tauri::command]
pub async fn permissions_list(app: AppHandle) -> serde_json::Value {
    let mut all = crate::permissions::all();
    all["spaces"] = browser::with(&app, |b| b.spaces.iter().filter(|s| s.separate).map(|s| (s.id.to_string(), serde_json::json!(s.name))).collect::<serde_json::Map<_, _>>()).into();
    all
}

/// Settings › Permissions: "ask", "allow" or "block".
#[tauri::command]
pub async fn permission_set(app: AppHandle, space: String, origin: String, kind: String, value: String) {
    crate::permissions::set_site(&space, &origin, &kind, &value);
    webview2::mirror_permissions(&app, &space);
}

#[tauri::command]
pub async fn agent_permission_set(agent: String, origin: String, cap: String, value: String) {
    crate::permissions::set_agent(&agent, &origin, &cap, &value);
}

#[tauri::command]
pub async fn agent_permission_forget(agent: String) {
    crate::permissions::forget_agent(&agent);
}

/// "Reset all": websites and AI apps ask again.
#[tauri::command]
pub async fn permissions_reset(app: AppHandle) {
    for space in crate::permissions::reset() {
        webview2::mirror_permissions(&app, &space);
    }
}

// ---- extensions

#[tauri::command]
pub async fn extensions_list(app: AppHandle) -> Res<Vec<crate::extensions::Extension>> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::list(&app)).await.map_err(|e| e.to_string())?
}

/// Seek's own extension store (shop.rs).
#[tauri::command]
pub async fn extensions_store(again: bool) -> Res<crate::shop::Shelf> {
    aside(move || crate::shop::shelf(again)).await
}

/// Downloads an extension and says what it wants to use, before it's added.
#[tauri::command]
pub async fn extension_check(input: String) -> Res<crate::extensions::Offer> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::check(&input)).await.map_err(|e| e.to_string())?
}

/// Adds the extension `extension_check` downloaded, after your yes.
/// The puzzle button in every window: Settings, where this happens, is a window of its own.
fn extensions_changed(app: &AppHandle) {
    browser::emit_all(app, "extensions", ());
}

#[tauri::command]
pub async fn extension_add(app: AppHandle, id: String) -> Res<crate::extensions::Extension> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::add(&app, &id).inspect(|_| extensions_changed(&app))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn extension_remove(app: AppHandle, id: String) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::remove(&app, &id).inspect(|_| extensions_changed(&app))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn extension_enable(app: AppHandle, id: String, on: bool) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::enable(&app, &id, on).inspect(|_| extensions_changed(&app))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn extension_open(app: AppHandle, window: tauri::Window, id: String, page: String, button: Option<[f64; 4]>) -> Res<()> {
    crate::extensions::open(&app, &window, &id, &page, button)
}

/// Its own button beside the puzzle.
#[tauri::command]
pub async fn extension_pin(app: AppHandle, id: String, on: bool) -> Res<()> {
    crate::extensions::pin(&id, on).inspect(|_| extensions_changed(&app))
}

#[tauri::command]
pub async fn extension_repair(app: AppHandle, id: String) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::repair(&app, &id).inspect(|_| extensions_changed(&app))).await.map_err(|e| e.to_string())?
}

/// Developer mode: adds the extension in a folder you pick. None: you closed the box.
#[tauri::command]
pub async fn extension_load(app: AppHandle, window: tauri::Window, path: Option<String>) -> Res<Option<crate::extensions::Extension>> {
    #[cfg(not(windows))]
    {
        let _ = (app, window, path);
        Err("Loading one from a folder only works in Seek for Windows.".into())
    }
    #[cfg(windows)]
    {
        // (A path only from the tests, in their own copy of Seek.)
        let dir = match path.filter(|_| crate::bench::data_dir().is_some()) {
            Some(p) => Some(p),
            None => {
                let (tx, rx) = std::sync::mpsc::channel();
                app.run_on_main_thread(move || {
                    let _ = tx.send(webview2::folder_dialog(window.hwnd().ok()));
                })
                .map_err(|e| e.to_string())?;
                aside(move || Ok(rx.recv().ok().flatten())).await?
            }
        };
        let Some(dir) = dir else { return Ok(None) };
        aside(move || crate::extensions::load(&app, &dir).inspect(|_| extensions_changed(&app))).await.map(Some)
    }
}

/// Developer mode: reads an extension's files again.
#[tauri::command]
pub async fn extension_reload(app: AppHandle, id: String) -> Res<crate::extensions::Extension> {
    aside(move || crate::extensions::reload(&app, &id).inspect(|_| extensions_changed(&app))).await
}

/// Developer mode: its folder in File Explorer.
#[tauri::command]
pub async fn extension_folder(id: String) -> Res<()> {
    let dir = crate::extensions::folder(&id)?;
    #[cfg(windows)]
    explorer("", &dir);
    #[cfg(not(windows))]
    crate::os::open(dir.as_os_str());
    Ok(())
}

#[tauri::command]
pub async fn extensions_update(app: AppHandle) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || crate::extensions::update_now(&app).inspect(|_| extensions_changed(&app))).await.map_err(|e| e.to_string())?
}

/// Settings › About: "Check for updates". Downloads a new version if there is one.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<serde_json::Value> {
    let v = crate::updater::check(&app).await?;
    Ok(serde_json::json!({ "current": app.package_info().version.to_string(), "ready": v, "readyNotes": crate::updater::ready_notes() }))
}

#[tauri::command]
pub async fn update_status(app: AppHandle) -> serde_json::Value {
    serde_json::json!({ "current": app.package_info().version.to_string(), "ready": crate::updater::ready_version(), "readyNotes": crate::updater::ready_notes(), "news": crate::news::fresh(), "notes": crate::news::current(&app) })
}

/// The "New in Seek" card was closed.
#[tauri::command]
pub async fn news_seen(app: AppHandle) {
    crate::news::seen(&app);
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Res<()> {
    // Linux waits for your password meanwhile.
    aside(move || crate::updater::install(&app)).await
}

#[tauri::command]
pub async fn close_settings_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.close();
    }
}

#[tauri::command]
pub async fn snapshot(app: AppHandle, webview: tauri::Webview) -> Snapshot {
    // Each window's interface gets its own window's tabs.
    browser::snapshot_for(&app, webview.window().label())
}

#[tauri::command]
pub async fn get_settings() -> Settings {
    crate::settings::get()
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, webview: tauri::Webview, patch: Value) -> Res<Settings> {
    // Whoever may turn the question off could as well see the passwords.
    if patch["askOwner"] == false && crate::settings::get().ask_owner {
        ask_owner(webview, true, "stop asking before it shows passwords").await?;
    }
    Ok(apply_settings(&app, patch))
}

async fn ask_owner(webview: tauri::Webview, always: bool, why: &'static str) -> Res<()> {
    let window = webview.window();
    aside(move || if always { crate::owner::asked(&window, why) } else { crate::owner::confirm(&window, why) }).await
}

/// Whether this computer can ask if it's you (Settings, Passwords).
#[tauri::command]
pub async fn owner_can_ask() -> bool {
    tauri::async_runtime::spawn_blocking(crate::owner::can_ask).await.unwrap_or(false)
}

#[tauri::command]
pub async fn page_area(app: AppHandle, webview: tauri::Webview) -> (f64, f64, f64, f64) {
    if webview.label() == "ui" {
        crate::swap::drawn(&app);
    }
    browser::page_area_of(&app, webview.window().label())
}

// ---- tabs

#[tauri::command]
pub async fn open_url(app: AppHandle, input: String, private: Option<bool>, background: Option<bool>) {
    if browser::own_page(&app, &input) {
        return;
    }
    browser::open(&app, crate::omnibox::resolve_now(&input), background.unwrap_or(false), private.unwrap_or(false));
}

#[tauri::command]
pub async fn navigate(app: AppHandle, input: String) {
    if browser::own_page(&app, &input) {
        return;
    }
    browser::navigate(&app, &input);
}

#[tauri::command]
pub async fn select_tab(app: AppHandle, id: u64) {
    browser::select(&app, id);
}

#[tauri::command]
pub async fn close_tab(app: AppHandle, id: u64) {
    browser::close(&app, id);
}

#[tauri::command]
pub async fn close_others(app: AppHandle, id: u64, below: bool) {
    browser::close_others(&app, id, below);
}

#[tauri::command]
pub async fn reopen_closed(app: AppHandle) {
    browser::reopen_closed(&app);
}

#[tauri::command]
pub async fn duplicate_tab(app: AppHandle, id: u64) {
    browser::duplicate(&app, id);
}

#[tauri::command]
pub async fn toggle_pin(app: AppHandle, id: u64) {
    browser::toggle_pin(&app, id);
}

#[tauri::command]
/// `setGroup`: also put it in `group` (none = out of any group), from a drop.
pub async fn move_tab(app: AppHandle, id: u64, before: Option<u64>, pinned: bool, set_group: Option<bool>, group: Option<u64>) {
    browser::move_tab(&app, id, before, pinned, set_group.unwrap_or(false).then_some(group));
}

#[tauri::command]
pub async fn group_new(app: AppHandle, tab: u64, name: Option<String>) -> Option<u64> {
    browser::group_new(&app, tab, name.unwrap_or_default())
}

#[tauri::command]
pub async fn group_set(app: AppHandle, tab: u64, group: Option<u64>) {
    browser::group_set(&app, tab, group);
}

#[tauri::command]
pub async fn group_onto(app: AppHandle, tab: u64, onto: u64) {
    browser::group_onto(&app, tab, onto);
}

#[tauri::command]
pub async fn group_edit(app: AppHandle, id: u64, name: Option<String>, color: Option<String>, collapsed: Option<bool>) {
    browser::group_edit(&app, id, name, color, collapsed);
}

#[tauri::command]
pub async fn group_delete(app: AppHandle, id: u64, close_tabs: bool) {
    browser::group_delete(&app, id, close_tabs);
}

#[tauri::command]
pub async fn toggle_mute(app: AppHandle, id: u64) {
    browser::toggle_mute(&app, id);
}

#[tauri::command]
pub async fn set_volume(app: AppHandle, id: u64, volume: f64) {
    browser::set_volume(&app, id, volume);
}

#[tauri::command]
pub async fn toggle_keep_awake(app: AppHandle, id: u64) {
    browser::update_tab(&app, id, |t| t.keep_awake = !t.keep_awake);
}

#[tauri::command]
pub async fn sleep_tab(app: AppHandle, id: u64) {
    crate::lifecycle::sleep_now(&app, id);
}

#[tauri::command]
pub async fn go(app: AppHandle, to: String) {
    let nav = match to.as_str() {
        "back" => Nav::Back,
        "forward" => Nav::Forward,
        "reload" => Nav::Reload,
        _ => return,
    };
    if let Some((_, wv)) = browser::active_webview(&app) {
        webview2::go(&wv, nav);
    }
}

#[tauri::command]
pub async fn shortcut(app: AppHandle, name: String) {
    use browser::Shortcut::*;
    // Wheel on the column and a few buttons use these; the rest are keys.rs ids.
    let key = match name.as_str() {
        "next-space" => NextSpace,
        "previous-space" => PreviousSpace,
        _ => match crate::keys::shortcut_of(&name) {
            Some(k) => k,
            None => return,
        },
    };
    browser::shortcut(&app, key);
}

// ---- profiles (profiles.rs)

#[tauri::command]
pub async fn profiles() -> crate::profiles::View {
    crate::profiles::view()
}

/// Puts a profile in this window's place, or (`separate`) in a window beside it.
#[tauri::command]
pub async fn profile_open(app: AppHandle, webview: tauri::Webview, id: String, separate: Option<bool>) -> Res<()> {
    if separate == Some(true) {
        return crate::profiles::open(&id, None);
    }
    let win = webview.window().label().to_string();
    // It waits for the other window to be there.
    tauri::async_runtime::spawn_blocking(move || crate::swap::to(&app, &win, &id)).await.map_err(|e| e.to_string())?
}

/// Makes a profile; its id, to open it with.
#[tauri::command]
pub async fn profile_add(app: AppHandle, draft: crate::profiles::Draft) -> Res<String> {
    let p = crate::profiles::add(&draft)?;
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(p.id)
}

#[tauri::command]
pub async fn profile_edit(app: AppHandle, id: String, draft: crate::profiles::Draft) -> Res<()> {
    let look = crate::profiles::edit(&id, &draft)?;
    wear(&app, look);
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(())
}

/// Puts a profile's new look on in this Seek.
fn wear<R: Runtime>(app: &AppHandle<R>, look: crate::profiles::Look) {
    if look.is_empty() {
        return;
    }
    if let (Some(old), Some(new)) = (&look.old_accent, &look.accent) {
        browser::recolor_spaces(app, old, new);
    }
    apply_settings(app, look.patch());
    if look.picture {
        let _ = tauri::Emitter::emit(app, "newtab-image", ());
    }
}

/// At start and whenever a window comes to the front: what another profile
/// changed about this one, or about the list, since.
pub fn profile_catch_up<R: Runtime>(app: &AppHandle<R>) {
    if let Some(look) = crate::profiles::take_look() {
        wear(app, look);
    }
    if crate::profiles::list_changed() {
        browser::emit_all(app, "profiles", crate::profiles::view());
    }
}

#[tauri::command]
pub async fn profile_look(id: String) -> Res<crate::profiles::LookView> {
    crate::profiles::look(&id)
}

#[tauri::command]
pub async fn profile_favorite(app: AppHandle, id: String, on: bool) -> Res<()> {
    crate::profiles::favorite(&id, on)?;
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(())
}

#[tauri::command]
pub async fn profile_reorder(app: AppHandle, ids: Vec<String>) -> Res<()> {
    crate::profiles::reorder(&ids)?;
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(())
}

#[tauri::command]
pub async fn profile_duplicate(app: AppHandle, id: String) -> Res<()> {
    crate::profiles::duplicate(&id)?;
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(())
}

#[tauri::command]
pub async fn profile_delete(app: AppHandle, id: String) -> Res<()> {
    // Its WebView2 folder can be hundreds of MB: off the async threads.
    tauri::async_runtime::spawn_blocking(move || crate::profiles::delete(&id)).await.map_err(|e| e.to_string())??;
    browser::emit_all(&app, "profiles", crate::profiles::view());
    Ok(())
}

// ---- keyboard shortcuts you can change (keys.rs)

#[tauri::command]
pub async fn keys_get() -> crate::keys::Keys {
    crate::keys::get()
}

/// Gives an action the key pressed in Settings (`code` = key code | modifiers << 8), or none.
#[tauri::command]
pub async fn keys_set(app: AppHandle, id: String, code: Option<u32>) -> Res<crate::keys::SetResult> {
    let r = crate::keys::set(&id, code)?;
    browser::emit_all(&app, "keys", r.keys.clone());
    Ok(r)
}

#[tauri::command]
pub async fn keys_reset(app: AppHandle, id: Option<String>) -> crate::keys::Keys {
    let k = crate::keys::reset(id.as_deref());
    browser::emit_all(&app, "keys", k.clone());
    k
}

#[tauri::command]
pub async fn split_with(app: AppHandle, id: Option<u64>) {
    browser::split(&app, id);
}

#[tauri::command]
pub async fn unsplit(app: AppHandle) {
    browser::unsplit(&app);
}

#[tauri::command]
pub async fn split_share(app: AppHandle, share: f64) {
    browser::set_split_share(&app, share);
}

// ---- the interface over the page

#[tauri::command]
pub async fn cover(app: AppHandle, on: bool, focus: Option<bool>) {
    if on {
        browser::cover(&app)
    } else {
        browser::uncover(&app, focus.unwrap_or(true))
    }
}

/// The interface has drawn the covered page's picture (see browser::cover).
#[tauri::command]
pub async fn cover_ready(app: AppHandle, gen: u64) {
    browser::cover_ready(&app, gen);
}

#[tauri::command]
pub async fn focus_page(app: AppHandle) {
    browser::focus_page(&app);
}

#[tauri::command]
pub async fn peek(app: AppHandle, webview: tauri::Webview, on: bool) {
    browser::set_peek(&app, webview.window().label(), on);
}

/// A question needs a line of its own beside the page (see browser::set_asking).
#[tauri::command]
pub async fn ask_bar(app: AppHandle, webview: tauri::Webview, on: bool) {
    browser::set_asking(&app, webview.window().label(), on);
}

#[tauri::command]
pub async fn suggest(app: AppHandle, input: String) -> Vec<crate::suggest::Suggestion> {
    let tabs: Vec<(u64, String, String)> =
        browser::with(&app, |b| b.tabs.iter().filter(|t| !t.is_start()).map(|t| (t.id, t.title.clone(), t.url.clone())).collect());
    crate::suggest::suggest(&input, &tabs)
}

/// Does the field go there (true), or search for it?
#[tauri::command]
pub async fn is_address(input: String) -> bool {
    crate::omnibox::is_address(&input)
}

// ---- spaces

#[tauri::command]
pub async fn switch_space(app: AppHandle, id: u64) {
    browser::switch_space(&app, id);
}

#[tauri::command]
pub async fn add_space(app: AppHandle, name: String, color: String) {
    browser::add_space(&app, name, color);
}

#[tauri::command]
pub async fn edit_space(app: AppHandle, id: u64, name: Option<String>, color: Option<String>, icon: Option<String>, separate: Option<bool>) {
    browser::edit_space(&app, id, name, color, icon, separate);
}

#[tauri::command]
pub async fn delete_space(app: AppHandle, id: u64) {
    browser::delete_space(&app, id);
}

/// Middle click on a space in the dock: the interface asks what the column asks.
#[tauri::command]
pub async fn close_space(app: AppHandle, id: u64) {
    browser::ui_open(&app, "close-space", serde_json::json!({ "id": id }));
}

#[tauri::command]
pub async fn move_to_space(app: AppHandle, id: u64, space: u64) {
    browser::move_to_space(&app, id, space);
}

// ---- bookmarks, history, sites

#[tauri::command]
pub async fn bookmarks() -> Vec<crate::bookmarks::Bookmark> {
    crate::bookmarks::all()
}

#[tauri::command]
pub async fn toggle_bookmark(app: AppHandle, url: String, title: String) -> bool {
    let on = crate::bookmarks::toggle(&url, &title);
    browser::changed(&app);
    on
}

#[tauri::command]
pub async fn remove_bookmark(app: AppHandle, url: String) {
    crate::bookmarks::remove(&url);
    browser::changed(&app);
}

#[tauri::command]
pub async fn history(query: String, limit: usize) -> Vec<crate::history::Visit> {
    let q = query.to_lowercase();
    crate::history::recent(limit.min(2000), |v| q.is_empty() || crate::suggest::contains_lower(&v.url, &q) || crate::suggest::contains_lower(&v.title, &q))
}

/// Ctrl+K's tab search: open tabs (every window and space; not private or
/// empty ones), bookmarks and history matched
/// loosely and ranked here, so only the few results cross to the interface.
#[tauri::command]
pub async fn find_tabs(app: AppHandle, query: String) -> serde_json::Value {
    let tabs: Vec<crate::suggest::OpenTab> = browser::with(&app, |b| {
        let wins = b.windows();
        b.tabs
            .iter()
            .filter(|t| !t.private && !t.is_start())
            .map(|t| crate::suggest::OpenTab {
                id: t.id,
                title: t.title.clone(),
                url: t.url.clone(),
                favicon: t.favicon.clone(),
                space: t.space,
                window: wins.iter().position(|w| w == t.win()).unwrap_or(0) + 1,
            })
            .collect()
    });
    crate::suggest::find_tabs(&query, tabs)
}

#[tauri::command]
pub async fn remove_history(url: String) {
    crate::history::remove(&url);
}

#[tauri::command]
pub async fn clear_history() {
    crate::history::clear();
}

#[tauri::command]
pub async fn sites() -> std::collections::HashMap<String, crate::sites::Site> {
    crate::sites::all()
}

#[tauri::command]
pub async fn edit_site(app: AppHandle, host: String, hidden: Option<Vec<String>>, css: Option<String>, adblock_off: Option<bool>, dark: Option<bool>, zoom: Option<f64>) {
    let rezoom = zoom.is_some();
    crate::sites::edit(&host, |s| {
        if let Some(d) = dark {
            s.dark = d;
        }
        if let Some(z) = zoom {
            s.zoom = z;
        }
        if let Some(h) = hidden {
            s.hidden = h;
        }
        if let Some(c) = css {
            s.css = c;
        }
        if let Some(a) = adblock_off {
            s.adblock_off = a;
        }
    });
    webview2::refresh_site_styles(&app);
    if rezoom {
        webview2::refresh_settings(&app);
    }
}

// ---- import and the blocker

#[tauri::command]
pub async fn import_sources() -> Vec<crate::import::Source> {
    crate::import::sources()
}

#[tauri::command]
pub async fn import_run(app: AppHandle, ids: Vec<String>) -> crate::import::Report {
    let report = tauri::async_runtime::spawn_blocking(move || crate::import::import(&ids)).await.unwrap_or_default();
    browser::changed(&app);
    report
}

/// The file Safari exported, as base64.
#[tauri::command]
pub async fn import_safari(app: AppHandle, file: String) -> Res<crate::import::Report> {
    let report = tauri::async_runtime::spawn_blocking(move || crate::safari::import(&crate::import::base64(&file).unwrap_or_default())).await.map_err(|e| e.to_string())?;
    browser::changed(&app);
    report
}

/// Opens Safari's export window, or Safari if macOS can't. True for the first.
#[tauri::command]
pub fn safari_export() -> bool {
    crate::safari::open_export()
}

/// A passwords export (CSV text) from another browser. Returns how many were added.
#[tauri::command]
pub async fn passwords_import(csv: String) -> Res<usize> {
    tauri::async_runtime::spawn_blocking(move || crate::passwords::import_csv(&csv)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn passwords_count() -> usize {
    crate::passwords::count()
}

#[tauri::command]
pub async fn passwords_clear() -> Res<()> {
    crate::passwords::clear()
}

#[tauri::command]
pub async fn refresh_filters(app: AppHandle) -> Res<usize> {
    tauri::async_runtime::spawn_blocking(move || crate::shield::refresh(&app)).await.map_err(|e| e.to_string())?
}

// ---- the window

#[tauri::command]
pub async fn window_action(window: tauri::Window, action: String) {
    let w = window;
    let _ = match action.as_str() {
        "minimize" => w.minimize(),
        // After F11 this button is the way back.
        "maximize" if browser::is_full(w.label()) => return browser::toggle_full(w.app_handle(), w.label()),
        "maximize" => {
            if w.is_maximized().unwrap_or(false) {
                w.unmaximize()
            } else {
                w.maximize()
            }
        }
        "close" => w.close(),
        _ => Ok(()),
    };
}

/// F11 while Seek's own interface has the keyboard (any window that shows it).
#[tauri::command]
pub async fn full_screen(webview: tauri::Webview) {
    browser::toggle_full(webview.app_handle(), webview.window().label());
}

/// Registers Seek with Windows and opens Default apps on Seek's own page.
#[tauri::command]
pub async fn open_default_apps(app: AppHandle) -> Res<()> {
    make_default_browser(app).await
}

#[tauri::command]
pub async fn passwords_list() -> Vec<crate::passwords::Entry> {
    crate::passwords::list()
}

#[tauri::command]
pub async fn password_reveal(webview: tauri::Webview, host: String, user: String, vault: Option<String>) -> Res<Option<String>> {
    let vault = vault.filter(|v| !v.is_empty());
    let always = vault.as_ref().is_some_and(|id| crate::bitwarden::asks(id, &host));
    if always {
        can_reprompt().await?;
    }
    ask_owner(webview, always, "show a saved password").await?;
    if let Some(id) = vault {
        return crate::bitwarden::reveal(&id, &host);
    }
    Ok(crate::passwords::reveal(&host, &user))
}

#[tauri::command]
pub async fn password_save(host: String, user: String, pass: String, old_user: Option<String>) -> Res<()> {
    if !crate::vault::ready() {
        return Err(crate::vault::NOT_READY.into());
    }
    crate::passwords::upsert(&host, &user, &pass, old_user.as_deref())
}

#[tauri::command]
pub async fn password_delete(host: String, user: String) -> Res<()> {
    crate::passwords::delete(&host, &user)
}

/// The column's "Save password?" card: "save", "here", "never" or "dismiss". True: it
/// went into the connected vault.
#[tauri::command]
pub async fn password_answer(tab_id: u64, action: String) -> Res<bool> {
    aside(move || crate::passwords::answer(tab_id, &action)).await
}

// Your own Vaultwarden server (bitwarden.rs).

/// "Master password re-prompt" in the vault: the computer's own question takes
/// its place. Without one, the login isn't given out.
async fn can_reprompt() -> Res<()> {
    if owner_can_ask().await {
        return Ok(());
    }
    Err("Your vault wants the master password again before this login is used, and this computer has nothing to ask with. Use it from your server's own page.".into())
}

#[tauri::command]
pub async fn vault_status() -> Value {
    crate::bitwarden::status()
}

#[tauri::command]
pub async fn vault_connect(server: String, email: String, password: String, code: Option<crate::bitwarden::Code>, keep: bool) -> Res<Value> {
    aside(move || crate::bitwarden::connect(&server, &email, &password, code, keep)).await
}

#[tauri::command]
pub async fn vault_sync() -> Res<Value> {
    aside(|| crate::bitwarden::sync().map(|_| crate::bitwarden::status())).await
}

#[tauri::command]
pub async fn vault_set(keep: Option<bool>, save: Option<bool>) -> Res<Value> {
    crate::bitwarden::set(keep, save)
}

#[tauri::command]
pub async fn vault_disconnect() -> Res<()> {
    crate::bitwarden::disconnect()
}

#[tauri::command]
pub async fn passwords_never() -> Vec<String> {
    crate::passwords::never_hosts()
}

#[tauri::command]
pub async fn passwords_never_remove(host: String) {
    crate::passwords::set_never(&host, false)
}

/// The site really showing in the tab in front, if it's a secure page.
fn front_page(app: &AppHandle) -> Option<(tauri::Webview, String)> {
    let (id, wv) = browser::active_webview(app)?;
    let url = browser::with(app, |b| b.get(id).map(|t| t.url.clone()))?;
    let host = crate::sites::host_of(&url);
    (url.starts_with("https://") || host == "localhost").then_some((wv, host))
}

/// Fills one saved login into the page in front (the key button). Only a
/// login saved for that site (any of its hosts) goes in.
#[tauri::command]
pub async fn fill_login(app: AppHandle, webview: tauri::Webview, host: String, user: String, vault: Option<String>) -> Res<()> {
    let no = "That login isn't for this site.";
    let (_, page_host) = front_page(&app).ok_or("Open the sign-in page first.")?;
    let (user, pass) = match vault.filter(|v| !v.is_empty()) {
        Some(id) => {
            let l = crate::bitwarden::selected(&page_host, &id, &host).ok_or(no)?;
            if l.ask {
                can_reprompt().await?;
                ask_owner(webview, true, "fill in a protected login").await?;
            }
            (l.user, l.pass)
        }
        None => crate::passwords::selected(&page_host, &host, &user).map(|l| (l.user, l.pass)).ok_or(no)?,
    };
    // The page may have changed while you were asked; post_secret checks it too.
    let (wv, _) = front_page(&app).filter(|(_, now)| *now == page_host).ok_or(no)?;
    webview2::post_secret(&wv, serde_json::json!({ "seekFill": { "user": user, "pass": pass } }).to_string(), page_host);
    Ok(())
}

#[tauri::command]
pub async fn cards_list() -> Vec<crate::cards::CardView> {
    crate::cards::list()
}

/// The whole card, for editing it on the Settings page.
#[tauri::command]
pub async fn card_get(webview: tauri::Webview, id: u64) -> Res<Option<crate::cards::Card>> {
    ask_owner(webview, false, "show a saved card").await?;
    Ok(crate::cards::get(id))
}

#[tauri::command]
pub async fn card_save(card: crate::cards::Card) -> Res<u64> {
    if !crate::vault::ready() {
        return Err(crate::vault::NOT_READY.into());
    }
    crate::cards::upsert(card)
}

#[tauri::command]
pub async fn card_delete(id: u64) -> Res<()> {
    crate::cards::delete(id)
}

/// Puts a saved card into the payment form in front, after you picked it in
/// Seek's own interface. The security code is never stored, so you type it.
#[tauri::command]
pub async fn fill_card(app: AppHandle, id: u64) -> Res<()> {
    let (wv, host) = front_page(&app).ok_or("Cards only go into secure (https) pages.")?;
    let c = crate::cards::get(id).ok_or("That card is gone.")?;
    let card = serde_json::json!({ "number": c.number, "name": c.name, "month": c.exp_month, "year": c.exp_year });
    webview2::post_secret(&wv, serde_json::json!({ "seekCard": card }).to_string(), host);
    // Shops that show a payment company's card box (Stripe ...) in a frame:
    // the card goes into those frames too, and only into known companies'
    // (Seek looks at each frame's real address: webview2::card_frames).
    if let Some((id, _)) = browser::active_webview(&app) {
        webview2::card_frames(&wv, id, webview2::card_frame_script(&card));
    }
    Ok(())
}

#[tauri::command]
pub async fn shortcuts_get() -> crate::shortcuts::Tiles {
    tauri::async_runtime::spawn_blocking(crate::shortcuts::get)
        .await
        .unwrap_or(crate::shortcuts::Tiles { custom: false, list: vec![] })
}

#[tauri::command]
pub async fn shortcuts_set(list: Option<Vec<crate::shortcuts::Shortcut>>) -> crate::shortcuts::Tiles {
    crate::shortcuts::set(list)
}

#[tauri::command]
pub async fn shortcuts_import_chrome() -> Res<usize> {
    tauri::async_runtime::spawn_blocking(crate::shortcuts::import_chrome).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn default_browser_status() -> bool {
    tauri::async_runtime::spawn_blocking(crate::defaultbrowser::is_default).await.unwrap_or(false)
}

/// Registers Seek with Windows, then opens Default apps on Seek's own page,
/// where one click on "Set default" finishes it.
#[tauri::command]
pub async fn make_default_browser(app: AppHandle) -> Res<()> {
    apply_settings(&app, serde_json::json!({ "askedDefault": true }));
    tauri::async_runtime::spawn_blocking(crate::defaultbrowser::register).await.map_err(|e| e.to_string())??;
    crate::defaultbrowser::open_settings();
    Ok(())
}

#[tauri::command]
pub async fn open_claude(app: AppHandle) {
    crate::assistant::press(&app);
}

/// Opens the AI chat in one of its places, which it keeps from then on:
/// "window", "compact" or "docked".
#[tauri::command]
pub async fn open_claude_in(app: AppHandle, place: String) {
    if ["window", "compact", "docked"].contains(&place.as_str()) {
        apply_settings(&app, serde_json::json!({ "aiOpen": place }));
        crate::assistant::open(&app);
    }
}

/// Turns on "Let Claude control Seek" and registers seek-mcp with the Claude app.
#[tauri::command]
pub async fn connect_claude_app(app: AppHandle) -> Res<String> {
    apply_settings(&app, serde_json::json!({ "claudeControl": true }));
    tauri::async_runtime::spawn_blocking(|| crate::agents::connect("claude-app")).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn claude_app_connected() -> bool {
    crate::control::claude_app_connected()
}

/// The "Claude is working" card: Watch shows Claude's tab and goes along to its next ones, Stop refuses
/// Claude's next steps, Take over does both.
#[tauri::command]
pub async fn agent_watch(app: AppHandle, tab_id: Option<u64>) {
    crate::control::watch_claude(&app, tab_id, true);
}

#[tauri::command]
pub async fn agent_stop(app: AppHandle, take_over: bool, tab_id: Option<u64>) {
    crate::control::stop_claude(&app);
    if take_over {
        crate::control::watch_claude(&app, tab_id, false);
    }
}

#[tauri::command]
pub async fn agent_continue(app: AppHandle) {
    crate::control::resume_claude(&app);
}

/// The card an agent's ask_user put in the column: a button, the text box, or X (None).
#[tauri::command]
pub async fn agent_answer(app: AppHandle, id: u64, answer: Option<String>) {
    crate::control::answer_ask(&app, id, answer);
}

/// Settings › AI agents › "Agents don't ask before each step" changed: update
/// the agents already connected.
#[tauri::command]
pub async fn agents_apply() -> Res<String> {
    tauri::async_runtime::spawn_blocking(crate::agents::apply_auto_approve).await.map_err(|e| e.to_string())?
}

/// "Your AI" choices (welcome tour, Settings › AI agents) and which one is in use.
#[tauri::command]
pub async fn ai_choices() -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(|| serde_json::json!({ "list": crate::ask::choices(), "current": crate::ask::current().id }))
        .await
        .unwrap_or_default()
}

/// Ctrl+K › Ask: hands a task to the person's AI (ask.rs).
#[tauri::command]
pub async fn ask_ai(app: AppHandle, task: String) -> Res<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || crate::ask::ask(&app, &task, None)).await.map_err(|e| e.to_string())?
}

/// Saved routines (routines.rs).
#[tauri::command]
pub async fn routines_list() -> serde_json::Value {
    let list: Vec<serde_json::Value> = crate::routines::list()
        .into_iter()
        .map(|r| serde_json::json!({ "id": r.id, "name": r.name, "task": r.task, "runs": r.runs, "steps": r.steps.iter().map(crate::routines::describe).collect::<Vec<_>>() }))
        .collect();
    serde_json::json!(list)
}

/// "Save as routine" on an agent's finished card: the steps it just did.
#[tauri::command]
pub async fn routine_save_last(app: AppHandle, name: String, task: Option<String>) -> Res<usize> {
    let steps = crate::control::recorded();
    let n = steps.len();
    crate::routines::save(&name, task.as_deref().unwrap_or(""), steps)?;
    browser::emit_all(&app, "routines", serde_json::json!({}));
    Ok(n)
}

#[tauri::command]
pub async fn routine_run(app: AppHandle, id: u64) {
    crate::routines::start(app, id);
}

#[tauri::command]
pub async fn routine_delete(app: AppHandle, id: u64) {
    crate::routines::delete(id);
    browser::emit_all(&app, "routines", serde_json::json!({}));
}

#[tauri::command]
pub async fn routine_rename(app: AppHandle, id: u64, name: String) -> Res<()> {
    crate::routines::rename(id, &name)?;
    browser::emit_all(&app, "routines", serde_json::json!({}));
    Ok(())
}

/// A routine got stuck: the person's AI picks it up from there.
#[tauri::command]
pub async fn routine_finish_with_ai(app: AppHandle, id: u64, step: usize, error: String) -> Res<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let task = crate::routines::handover(id, step, &error).ok_or("That routine is gone.")?;
        crate::ask::ask(&app, &task, Some(id))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Settings › AI agents: which agent apps are here and connected.
#[tauri::command]
pub async fn agents_status() -> Vec<crate::agents::AgentStatus> {
    tauri::async_runtime::spawn_blocking(crate::agents::status).await.unwrap_or_default()
}

/// Connects one agent app (and lets agents use Seek).
#[tauri::command]
pub async fn agent_connect(app: AppHandle, id: String) -> Res<String> {
    let message = tauri::async_runtime::spawn_blocking(move || crate::agents::connect(&id)).await.map_err(|e| e.to_string())??;
    apply_settings(&app, serde_json::json!({ "claudeControl": true }));
    Ok(message)
}

/// For agents Seek doesn't know: the plugin's path and a settings snippet.
#[tauri::command]
pub async fn agent_manual() -> Res<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(crate::agents::manual).await.map_err(|e| e.to_string())?
}

/// A site's name and icon, for its place in the Windows taskbar.
#[tauri::command]
pub async fn taskbar_look(app: AppHandle, id: u64) -> Res<crate::taskbar::Look> {
    tauri::async_runtime::spawn_blocking(move || crate::taskbar::look(&app, id)).await.map_err(|e| e.to_string())?
}

/// Pins a tab's site to the Windows taskbar, once you say yes to Windows:
/// "pinned", "already", "declined" or "closed".
#[tauri::command]
pub async fn taskbar_pin(app: AppHandle, id: u64, name: String, whole: bool, icons: Vec<String>) -> Res<&'static str> {
    tauri::async_runtime::spawn_blocking(move || crate::taskbar::pin(&app, id, &name, whole, &icons)).await.map_err(|e| e.to_string())?
}

/// Phone preview for one tab: the page gets a phone's (or tablet's) real size,
/// centred in the page area (browser::phone_slot), a phone's user agent and
/// touch, then reloads so sites that look at the user agent send their phone
/// version too. width = height = 0 goes back to the normal desktop page.
#[tauri::command]
pub async fn phone_preview(app: AppHandle, id: u64, width: u32, height: u32) -> Res<()> {
    let wv = app.get_webview(&crate::tab::label(id)).ok_or("Select a loaded tab first.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let send = |name: &str, value: Value| webview2::cdp(&wv, name, value.to_string(), std::time::Duration::from_secs(3));
        // 1.8.0 squeezed the page with a device-metrics override; never again.
        let _ = send("Emulation.clearDeviceMetricsOverride", serde_json::json!({}));
        if width == 0 && height == 0 {
            if let Some(ua) = browser::phone_off(id) {
                let _ = send("Emulation.setUserAgentOverride", serde_json::json!({ "userAgent": ua }));
            }
            let _ = send("Emulation.setEmitTouchEventsForMouse", serde_json::json!({ "enabled": false }));
            let _ = send("Emulation.setTouchEmulationEnabled", serde_json::json!({ "enabled": false }));
        } else {
            if !(280..=1600).contains(&width) || !(280..=1600).contains(&height) {
                return Err("Invalid size".to_string());
            }
            // The page's own user agent, to give back when the preview ends.
            let own = if browser::is_phone(id) {
                None
            } else {
                send("Runtime.evaluate", serde_json::json!({ "expression": "navigator.userAgent", "returnByValue": true }))
                    .ok()
                    .and_then(|j| serde_json::from_str::<Value>(&j).ok())
                    .and_then(|v| v["result"]["value"].as_str().map(String::from))
            };
            let short = width.min(height);
            let (ua, platform) = if short >= 600 {
                ("Mozilla/5.0 (iPad; CPU OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1", "iPad")
            } else if short < 380 {
                ("Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/138.0.0.0 Mobile Safari/537.36", "Android")
            } else {
                ("Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1", "iPhone")
            };
            send("Emulation.setUserAgentOverride", serde_json::json!({ "userAgent": ua, "platform": platform }))?;
            let _ = send("Emulation.setTouchEmulationEnabled", serde_json::json!({ "enabled": true, "maxTouchPoints": 5 }));
            let _ = send("Emulation.setEmitTouchEventsForMouse", serde_json::json!({ "enabled": true, "configuration": "mobile" }));
            browser::phone_on(id, width as f64, height as f64, own);
        }
        browser::layout(&app);
        let _ = send("Page.reload", serde_json::json!({}));
        Ok(())
    }).await.map_err(|e| e.to_string())?
}

/// Explicit user gesture only. Return plain text, never field values from a password input.
#[tauri::command]
pub async fn selected_text(app: AppHandle) -> Res<String> {
    let (id,view)=browser::active_webview(&app).ok_or("Select text in a page first.")?;
    if browser::with(&app,|b|b.get(id).is_none_or(|t|t.private)){return Err("Selection sharing is off in private tabs.".into())}
    tauri::async_runtime::spawn_blocking(move||{
        let js=r#"(()=>{let a=document.activeElement;while(a?.shadowRoot?.activeElement)a=a.shadowRoot.activeElement;
          if(a?.type==='password')return '';
          if((a?.tagName==='INPUT'||a?.tagName==='TEXTAREA')&&a.selectionEnd>a.selectionStart)
            return a.value.slice(a.selectionStart,a.selectionEnd).slice(0,4000);
          return String(getSelection()).slice(0,4000)})()"#;
        let params=serde_json::json!({"expression":js,"returnByValue":true}).to_string();
        let reply=webview2::cdp(&view,"Runtime.evaluate",params,std::time::Duration::from_secs(3))?;
        let data:Value=serde_json::from_str(&reply).map_err(|_|"Could not read the selection.")?;
        let text=data["result"]["value"].as_str().unwrap_or("").trim();
        if text.is_empty(){return Err("Highlight some text on the page first.".into())}
        Ok(text.to_owned())
    }).await.map_err(|e|e.to_string())?
}

/// Only expose cookie metadata for the active page, in the current WebView profile.
#[tauri::command]
pub async fn site_cookies(app: AppHandle, id:u64, origin:String, remove:Option<Vec<String>>) -> Res<Value> {
    let (active,view)=browser::active_webview(&app).ok_or("No active page.")?;
    if active!=id{return Err("The active tab changed.".into())}
    tauri::async_runtime::spawn_blocking(move||{
        let url=view.url().map_err(|e|e.to_string())?;
        if !matches!(url.scheme(),"http"|"https") || url.origin().ascii_serialization()!=origin {
            return Err("The page changed. Reopen Cookies.".into());
        }
        let identify=|name:&str,domain:&str,path:&str|serde_json::json!([name,domain,path]).to_string();
        let get=|| view.cookies_for_url(url.clone()).map_err(|e|e.to_string());
        if let Some(keys)=remove {
            for c in get()? {
                if keys.contains(&identify(c.name(),c.domain().unwrap_or_default(),c.path().unwrap_or("/"))){
                    view.delete_cookie(c).map_err(|e|e.to_string())?;
                }
            }
        }
        let mut rows=Vec::new();
        for c in get()? {
            let domain=c.domain().unwrap_or_default();
            let path=c.path().unwrap_or("/");
            rows.push(serde_json::json!({"key":identify(c.name(),domain,path),"name":c.name(),"domain":domain,
                "path":path,"secure":c.secure().unwrap_or(false),"httpOnly":c.http_only().unwrap_or(false)}));
        }
        Ok(serde_json::json!(rows))
    }).await.map_err(|e|e.to_string())?
}

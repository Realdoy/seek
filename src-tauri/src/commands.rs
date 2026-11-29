// What the interface may ask for. Async, so they run off the main thread:
// making a webview waits on the main thread, which must stay free.
// Only the `ui` webview may call these (capabilities/default.json).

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
    let _ = app.emit_to("ui", "settings", s.clone());
    s
}

#[tauri::command]
pub async fn snapshot(app: AppHandle) -> Snapshot {
    browser::snapshot(&app)
}

#[tauri::command]
pub async fn get_settings() -> Settings {
    crate::settings::get()
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, patch: Value) -> Settings {
    apply_settings(&app, patch)
}

#[tauri::command]
pub async fn page_area(app: AppHandle) -> (f64, f64, f64, f64) {
    browser::page_area(&app)
}

// ---- tabs

#[tauri::command]
pub async fn open_url(app: AppHandle, input: String, private: Option<bool>, background: Option<bool>) {
    browser::open(&app, crate::omnibox::resolve_now(&input), background.unwrap_or(false), private.unwrap_or(false));
}

#[tauri::command]
pub async fn navigate(app: AppHandle, input: String) {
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
pub async fn move_tab(app: AppHandle, id: u64, before: Option<u64>, pinned: bool) {
    browser::move_tab(&app, id, before, pinned);
}

#[tauri::command]
pub async fn toggle_mute(app: AppHandle, id: u64) {
    browser::toggle_mute(&app, id);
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
    let key = match name.as_str() {
        "reader" => Reader,
        "hide" => Hide,
        "float" => Float,
        "split" => Split,
        "bookmark" => Bookmark,
        "fold" => Fold,
        "layout" => Layout,
        "next-space" => NextSpace,
        "previous-space" => PreviousSpace,
        "next-tab" => NextTab,
        "previous-tab" => PreviousTab,
        "reopen" => ReopenClosed,
        _ => return,
    };
    browser::shortcut(&app, key);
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
pub async fn cover(app: AppHandle, on: bool) {
    if on {
        browser::cover(&app)
    } else {
        browser::uncover(&app)
    }
}

#[tauri::command]
pub async fn focus_page(app: AppHandle) {
    browser::focus_page(&app);
}

#[tauri::command]
pub async fn peek(app: AppHandle, on: bool) {
    browser::set_peek(&app, on);
}

#[tauri::command]
pub async fn suggest(app: AppHandle, input: String) -> Vec<crate::suggest::Suggestion> {
    let tabs: Vec<(u64, String, String)> =
        browser::with(&app, |b| b.tabs.iter().map(|t| (t.id, t.title.clone(), t.url.clone())).collect());
    crate::suggest::suggest(&input, &tabs)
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
pub async fn edit_space(app: AppHandle, id: u64, name: Option<String>, color: Option<String>, icon: Option<String>) {
    browser::edit_space(&app, id, name, color, icon);
}

#[tauri::command]
pub async fn delete_space(app: AppHandle, id: u64) {
    browser::delete_space(&app, id);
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
    crate::history::all()
        .into_iter()
        .filter(|v| q.is_empty() || v.url.to_lowercase().contains(&q) || v.title.to_lowercase().contains(&q))
        .take(limit.min(2000))
        .collect()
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
pub async fn edit_site(app: AppHandle, host: String, hidden: Option<Vec<String>>, css: Option<String>, adblock_off: Option<bool>) {
    crate::sites::edit(&host, |s| {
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
pub async fn passwords_clear() {
    crate::passwords::clear()
}

#[tauri::command]
pub async fn refresh_filters() -> Res<usize> {
    tauri::async_runtime::spawn_blocking(crate::shield::refresh).await.map_err(|e| e.to_string())?
}

// ---- the window

#[tauri::command]
pub async fn window_action(app: AppHandle, action: String) {
    let Some(w) = app.get_window("main") else { return };
    let _ = match action.as_str() {
        "minimize" => w.minimize(),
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

/// Opens Windows' Default apps page, where Seek can be made the default browser.
#[tauri::command]
pub async fn open_default_apps() {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg("ms-settings:defaultapps").spawn();
    }
}

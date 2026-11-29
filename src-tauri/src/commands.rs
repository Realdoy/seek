// What the interface may ask for. Async, so they run off the main thread:
// making a webview waits on the main thread, which must stay free.

use crate::browser::{self, Snapshot};
use crate::lifecycle;
use crate::webview2::{self, Nav};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn snapshot(app: AppHandle) -> Snapshot {
    browser::snapshot(&app)
}

#[tauri::command]
pub async fn open_url(app: AppHandle, input: String) {
    browser::open(&app, crate::omnibox::resolve(&input), false);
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
pub async fn reopen_closed(app: AppHandle) {
    browser::reopen_closed(&app);
}

#[tauri::command]
pub async fn toggle_pin(app: AppHandle, id: u64) {
    browser::toggle_pin(&app, id);
}

#[tauri::command]
pub async fn go(app: AppHandle, to: String) {
    let nav = match to.as_str() {
        "back" => Nav::Back,
        "forward" => Nav::Forward,
        "reload" => Nav::Reload,
        _ => return,
    };
    let active = browser::snapshot(&app).active;
    if let Some(wv) = active.and_then(|id| app.get_webview(&crate::tab::label(id))) {
        webview2::go(&wv, nav);
    }
}

#[tauri::command]
pub async fn suspend_tab(app: AppHandle, id: u64) {
    lifecycle::suspend_now(&app, id);
}

#[tauri::command]
pub async fn sleep_tab(app: AppHandle, id: u64) {
    lifecycle::sleep_now(&app, id);
}

#[tauri::command]
pub async fn focus_page(app: AppHandle) {
    browser::focus_page(&app);
}

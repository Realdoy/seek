// Seek: a small, quiet browser for Windows.
//
// One window. On the left, Seek's own interface (a small local page in its
// own webview); on the right, the page of the tab you are on, in a webview of
// its own. Every tab that isn't on screen is hidden, then suspended, then
// closed, keeping only what it takes to come back (see lifecycle.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bench;
mod browser;
mod commands;
mod lifecycle;
mod omnibox;
mod session;
mod tab;
mod webview2;

use tauri::{
    window::WindowBuilder, LogicalPosition, LogicalSize, WebviewBuilder, WebviewUrl,
    WindowEvent,
};

fn main() {
    tauri::Builder::default()
        .manage(browser::Shared::default())
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::open_url,
            commands::navigate,
            commands::select_tab,
            commands::close_tab,
            commands::reopen_closed,
            commands::toggle_pin,
            commands::go,
            commands::suspend_tab,
            commands::sleep_tab,
            commands::focus_page,
        ])
        .setup(|app| {
            let window = WindowBuilder::new(app, "main")
                .title("Seek")
                .inner_size(1280.0, 800.0)
                .min_inner_size(640.0, 400.0)
                .build()?;

            // The interface fills the whole window. Pages sit on top of it,
            // to the right of the column, so the space behind them doubles
            // as the empty new-tab screen.
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
            window.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(size.width, size.height),
            )?;

            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let WindowEvent::Resized(_) = event {
                    browser::layout(&handle);
                }
            });

            // Last session's tabs come back as names only. Only the one you
            // were on gets a webview, so twenty restored tabs cost one page.
            let restored = session::load(app.handle());
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                browser::restore(&handle, restored);
            });

            lifecycle::start(app.handle().clone());
            bench::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Seek could not start");
}

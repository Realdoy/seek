// Seek: a small, quiet browser for Windows.
//
// One frameless window. Seek's own interface (a small local page) fills it;
// the page of the tab in front sits on top of it, beside the column. Tabs
// that aren't on screen are hidden, then suspended, then closed, keeping only
// what it takes to come back (lifecycle.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bench;
mod bookmarks;
mod browser;
mod cards;
mod commands;
mod control;
mod defaultbrowser;
mod downloads;
mod extensions;
mod music;
mod permissions;
mod shortcuts;
mod history;
mod import;
mod passwords;
mod lifecycle;
mod omnibox;
mod session;
mod settings;
mod shield;
mod sites;
mod store;
mod suggest;
mod tab;
mod updater;
mod webview2;

use tauri::{
    window::{Effect, EffectsBuilder, WindowBuilder},
    AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, WebviewBuilder, WebviewUrl, WindowEvent,
};

/// Mica behind the interface (Windows 11), or none.
pub fn glass<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if let Some(w) = app.get_window("main") {
        let _ = if on {
            w.set_effects(EffectsBuilder::new().effect(Effect::Mica).build())
        } else {
            w.set_effects(None)
        };
    }
}

/// An address handed to Seek by Windows (a link clicked in another app).
fn link_in(args: &[String]) -> Option<String> {
    args.iter().skip(1).find_map(|a| {
        let l = a.to_ascii_lowercase();
        if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("file://") {
            Some(a.clone())
        } else if (l.ends_with(".html") || l.ends_with(".htm") || l.ends_with(".pdf")) && std::path::Path::new(a).exists() {
            Some(format!("file:///{}", a.replace('\\', "/")))
        } else {
            None
        }
    })
}

fn main() {
    // `seek.exe --register-browser`: tell Windows about Seek (for Default apps) and stop.
    if std::env::args().any(|a| a == "--register-browser") {
        std::process::exit(if defaultbrowser::register().is_ok() { 0 } else { 1 });
    }
    if std::env::args().any(|a| a == "--unregister-browser") {
        defaultbrowser::unregister();
        std::process::exit(0);
    }
    let benching = bench::data_dir().is_some();
    if !benching {
        std::thread::spawn(defaultbrowser::repair);
    }
    let mut builder = tauri::Builder::default();
    if !benching {
        // A link clicked elsewhere while Seek is open becomes a tab here,
        // not a second Seek.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(w) = app.get_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if let Some(url) = link_in(&args) {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    browser::open(&app, url, false, false);
                });
            }
        }));
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(browser::Shared::default())
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::get_settings,
            commands::set_settings,
            commands::page_area,
            commands::open_url,
            commands::navigate,
            commands::select_tab,
            commands::close_tab,
            commands::close_others,
            commands::reopen_closed,
            commands::duplicate_tab,
            commands::toggle_pin,
            commands::move_tab,
            commands::toggle_mute,
            commands::toggle_keep_awake,
            commands::sleep_tab,
            commands::go,
            commands::shortcut,
            commands::split_with,
            commands::unsplit,
            commands::split_share,
            commands::cover,
            commands::focus_page,
            commands::peek,
            commands::suggest,
            commands::switch_space,
            commands::add_space,
            commands::edit_space,
            commands::delete_space,
            commands::move_to_space,
            commands::bookmarks,
            commands::toggle_bookmark,
            commands::remove_bookmark,
            commands::history,
            commands::remove_history,
            commands::clear_history,
            commands::sites,
            commands::edit_site,
            commands::import_sources,
            commands::import_run,
            commands::passwords_import,
            commands::passwords_count,
            commands::passwords_clear,
            commands::refresh_filters,
            commands::window_action,
            commands::open_default_apps,
            commands::passwords_list,
            commands::password_reveal,
            commands::password_save,
            commands::password_delete,
            commands::password_answer,
            commands::passwords_never,
            commands::passwords_never_remove,
            commands::fill_login,
            commands::cards_list,
            commands::card_get,
            commands::card_save,
            commands::card_delete,
            commands::fill_card,
            commands::shortcuts_get,
            commands::shortcuts_set,
            commands::shortcuts_import_chrome,
            commands::default_browser_status,
            commands::make_default_browser,
            commands::open_claude,
            commands::connect_claude_app,
            commands::claude_app_connected,
            commands::open_settings_window,
            commands::close_settings_window,
            commands::update_check,
            commands::update_status,
            commands::update_install,
            commands::downloads_list,
            commands::download_cancel,
            commands::download_open,
            commands::download_show,
            commands::downloads_clear,
            commands::download_remove,
            commands::permission_answer,
            commands::permission_set,
            commands::extensions_list,
            commands::extension_add,
            commands::extension_remove,
            commands::extension_enable,
            commands::extension_open,
            commands::media_action,
            commands::open_music,
            commands::open_welcome,
        ])
        .setup(|app| {
            store::init(bench::data_dir().unwrap_or(app.path().app_data_dir()?));
            shield::start();
            let s = settings::get();

            let window = WindowBuilder::new(app, "main")
                .title("Seek")
                .inner_size(1280.0, 820.0)
                .min_inner_size(640.0, 420.0)
                .decorations(false)
                .transparent(true)
                .shadow(true)
                .build()?;
            if s.glass {
                glass(app.handle(), true);
            }

            // The interface fills the window. Pages sit on top of it, so the
            // space behind them doubles as the new-tab screen and the place
            // where the command bar and settings appear.
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
            // Every webview must agree on extensions and the profile folder
            // (one WebView2 environment).
            let mut ui = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())).transparent(true).browser_extensions_enabled(true);
            if let Some(dir) = bench::webview_dir() {
                ui = ui.data_directory(dir);
            }
            window.add_child(
                ui,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(size.width, size.height),
            )?;

            let handle = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => browser::layout(&handle),
                WindowEvent::CloseRequested { .. } => {
                    browser::save_now(&handle);
                    control::shutdown();
                    if let Some(w) = handle.get_webview_window("settings") {
                        let _ = w.close();
                    }
                    if settings::get().clear_history_on_exit {
                        history::clear();
                    }
                }
                _ => {}
            });

            // Last session's tabs come back as names only. Only the one you
            // were on gets a webview.
            let restored = session::load();
            let handle = app.handle().clone();
            let link = link_in(&std::env::args().collect::<Vec<_>>());
            tauri::async_runtime::spawn(async move {
                browser::restore(&handle, restored);
                if let Some(url) = link {
                    browser::open(&handle, url, false, false);
                }
            });

            lifecycle::start(app.handle().clone());
            control::sync(app.handle());
            if bench::data_dir().is_none() {
                updater::start(app.handle().clone());
            }
            bench::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Seek could not start");
}

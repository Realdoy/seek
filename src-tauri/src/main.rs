// Seek: a small, quiet browser for Windows.
//
// One frameless window. Seek's own interface (a small local page) fills it;
// the page of the tab in front sits on top of it, beside the column. Tabs
// that aren't on screen are hidden, then suspended, then closed, keeping only
// what it takes to come back (lifecycle.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod backdrop;
mod agents;
mod ask;
mod crx;
mod interface;
mod owner;
mod assistant;
mod bench;
mod bitwarden;
mod bookmarks;
#[cfg(windows)]
mod boxes;
mod browser;
mod cards;
mod commands;
mod control;
mod defaultbrowser;
mod discord;
mod downloads;
mod extensions;
mod music;
#[cfg(target_os = "linux")]
mod mpris;
mod spotify;
mod permissions;
mod preview;
#[cfg(windows)]
mod print;
mod profiles;
mod readlist;
mod routines;
mod safari;
mod region;
mod island;
#[cfg(windows)]
mod pagelook;
mod keys;
#[cfg(target_os = "macos")]
mod macext;
mod shop;
mod skins;
mod sync;
mod shortcuts;
mod history;
mod import;
mod passwords;
mod lifecycle;
mod locker;
mod omnibox;
mod os;
mod session;
mod settings;
mod shield;
mod sites;
mod store;
mod suggest;
mod swap;
mod tab;
mod taskbar;
mod news;
mod updater;
mod trouble;
mod upload;
mod vault;
mod virustotal;
mod webview2;
mod winplace;

use tauri::{
    window::{Effect, EffectsBuilder, WindowBuilder},
    AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, WebviewBuilder, WebviewUrl, WindowEvent,
};

/// Glass behind the interface (Windows 11): frosted Acrylic or subtle Mica.
/// The window's own theme follows Seek's theme first: Windows tints the glass
/// by the window's light/dark mode, so a Light Seek must have a light window,
/// or the column stays dark behind light-mode text.
pub fn glass<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let s = settings::get();
    let theme = match s.effective_theme() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    };
    for (label, w) in app.windows() {
        let browser_window = label == "main" || label.starts_with("win-");
        if browser_window || label == "settings" || label == assistant::WINDOW {
            let _ = w.set_theme(theme);
            if !browser_window {
                continue;
            }
            let effect = if s.glass_style == "mica" { Effect::Mica } else { Effect::Acrylic };
            let _ = if on { w.set_effects(EffectsBuilder::new().effect(effect).build()) } else { w.set_effects(None) };
            #[cfg(windows)]
            backdrop::stay_lit(&w, on);
        }
    }
}

/// The webviews that show Seek's own interface: the column of each window, the
/// Island's dock and buttons, and the Settings window. Never a page.
fn own_webview(label: &str) -> bool {
    label == "ui" || label.starts_with("ui-") || label == "settings"
}

/// Links the Mac gives Seek to open. They can come before last session's tabs
/// are back: those wait until this is called with None.
#[cfg(target_os = "macos")]
fn handed_over(app: &tauri::AppHandle, urls: Option<Vec<tauri::Url>>) {
    static WAITING: std::sync::Mutex<Option<Vec<tauri::Url>>> = std::sync::Mutex::new(Some(vec![]));
    let now = {
        let mut w = WAITING.lock().unwrap();
        match (urls, w.as_mut()) {
            (Some(urls), Some(waiting)) => {
                waiting.extend(urls);
                return;
            }
            (Some(urls), None) => urls,
            (None, _) => w.take().unwrap_or_default(),
        }
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for u in now.into_iter().filter(|u| matches!(u.scheme(), "http" | "https" | "file")) {
            browser::open(&app, u.into(), false, false);
        }
    });
}

/// The bar at the top of the Mac's screen. Copy, paste and the like only work
/// in an app that has them there; everything else is in Seek's window. No
/// "Close window": Command+W closes the tab.
#[cfg(target_os = "macos")]
fn menu(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, SubmenuBuilder};
    let seek = SubmenuBuilder::new(app, "Seek").hide_others().show_all().separator().quit().build()?;
    let edit = SubmenuBuilder::new(app, "Edit").undo().redo().separator().cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().fullscreen().build()?;
    app.set_menu(MenuBuilder::new(app).items(&[&seek, &edit, &window]).build()?)?;
    Ok(())
}

/// An address handed to Seek by Windows (a link clicked in another app).
fn link_in(args: &[String]) -> Option<String> {
    args.iter().skip(1).find_map(|a| {
        let l = a.to_ascii_lowercase();
        if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("file://") {
            (!omnibox::is_internal_str(a)).then(|| a.clone())
        } else if [".html", ".htm", ".pdf", ".shtml", ".xhtml", ".svg", ".webp"].iter().any(|e| l.ends_with(e)) {
            // As a proper address: a # or % in a file's name stays part of the name.
            let path = std::path::Path::new(a).canonicalize().ok()?;
            let path = path.to_string_lossy();
            tauri::Url::from_file_path(path.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC")).unwrap_or(&path)).ok().map(String::from)
        } else {
            None
        }
    })
}

/// Seek's own switches (the installer's) only count as the first word: a link
/// clicked elsewhere could carry one further on.
fn switch(args: &[String], name: &str) -> bool {
    args.get(1).is_some_and(|a| a == name)
}

/// Web pages run in processes that can't touch your files. Chromium always does
/// this; WebKitGTK only when it's told to, and it needs bubblewrap. Systems
/// that don't allow it (some containers, some hardened kernels) and the
/// AppImage, whose own files the sandbox can't see, go without.
#[cfg(target_os = "linux")]
fn sandbox_pages() {
    const ON: &str = "WEBKIT_FORCE_SANDBOX";
    if std::env::var_os(ON).is_some() || std::env::var_os("APPIMAGE").is_some() {
        return;
    }
    let runs = |cmd: &str, args: &[&str]| {
        use std::process::{Command, Stdio};
        Command::new(cmd).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    };
    if runs("bwrap", &["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--unshare-user", "--unshare-pid", "true"]) && runs("xdg-dbus-proxy", &["--version"]) {
        // No other thread runs yet, so nothing else reads the environment now.
        std::env::set_var(ON, "1");
    } else {
        eprintln!("seek: this system can't sandbox web pages (bubblewrap)");
    }
}

fn main() {
    bench::mark("process start");
    // `seek.exe --register-browser`: tell Windows about Seek (for Default apps) and stop.
    // (Not args(): that stops Seek dead on a file name that isn't valid text.)
    let args: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    if switch(&args, "--register-browser") {
        std::process::exit(if defaultbrowser::register().is_ok() { 0 } else { 1 });
    }
    if switch(&args, "--unregister-browser") {
        defaultbrowser::unregister();
        std::process::exit(0);
    }
    #[cfg(target_os = "macos")]
    if switch(&args, vault::TAKE_KEY) {
        std::process::exit(if vault::take_key() { 0 } else { 1 });
    }
    #[cfg(all(debug_assertions, target_os = "macos"))]
    if switch(&args, "--try-keys") {
        println!("{}", vault::try_keys());
        std::process::exit(0);
    }
    // The small second Seek that has Windows ask about a pin (taskbar.rs).
    #[cfg(windows)]
    if switch(&args, taskbar::PIN) {
        std::process::exit(taskbar::helper(&args));
    }
    #[cfg(windows)]
    if taskbar::asked(&args).is_some() {
        taskbar::own_name();
    }
    #[cfg(target_os = "linux")]
    sandbox_pages();
    // Which profile this Seek is decides every folder it uses.
    profiles::init(&args);
    profiles::wait_for_last();
    let mut context = tauri::generate_context!();
    if let Some(name) = profiles::instance_name() {
        context.config_mut().identifier = name; // single-instance: one Seek per profile
    }
    let benching = bench::data_dir().is_some();
    if !benching {
        std::thread::spawn(defaultbrowser::repair);
    }
    let mut builder = tauri::Builder::default();
    if !benching || bench::test_profiles() {
        // A link clicked elsewhere while Seek is open becomes a tab here,
        // not a second Seek.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            // Closing already: no window will come from this one. A new Seek
            // takes over, and waits until this one is gone.
            if profiles::is_closing() {
                let seek = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(args.iter().skip(1)).current_dir(cwd).spawn());
                if let Err(e) = seek {
                    eprintln!("couldn't start again: {e}");
                }
                return;
            }
            // Out of sight because another profile had its place: back again.
            if swap::back(app, swap::Place::asked(&args)) {
            } else if let Some(w) = app.get_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            let app = app.clone();
            if let Some(site) = taskbar::asked(&args) {
                tauri::async_runtime::spawn(async move { taskbar::show(&app, site) });
            } else if let Some(url) = link_in(&args) {
                tauri::async_runtime::spawn(async move {
                    browser::open(&app, url, false, false);
                });
            }
        }));
    }
    builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(browser::Shared::default())
        .invoke_handler({
            let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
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
            commands::set_volume,
            commands::toggle_keep_awake,
            commands::sleep_tab,
            commands::go,
            commands::shortcut,
            commands::split_with,
            commands::unsplit,
            commands::split_share,
            commands::cover,
            commands::cover_ready,
            commands::focus_page,
            commands::peek,
            commands::full_screen,
            commands::ask_bar,
            commands::suggest,
            commands::find_tabs,
            commands::switch_space,
            commands::add_space,
            commands::edit_space,
            commands::delete_space, commands::close_space,
            commands::profiles,
            commands::profile_open,
            commands::profile_add,
            commands::profile_edit,
            commands::profile_delete,
            commands::profile_look,
            commands::profile_favorite,
            commands::profile_reorder,
            commands::profile_duplicate,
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
            commands::import_safari,
            commands::safari_export,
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
            commands::vault_status,
            commands::vault_connect,
            commands::vault_sync,
            commands::vault_set,
            commands::vault_disconnect,
            commands::passwords_never,
            commands::passwords_never_remove,
            commands::fill_login,
            commands::cards_list,
            commands::card_get, commands::owner_can_ask,
            commands::card_save,
            commands::card_delete,
            commands::fill_card,
            commands::shortcuts_get,
            commands::keys_get,
            commands::keys_set,
            commands::keys_reset,
            commands::shortcuts_set,
            commands::shortcuts_import_chrome,
            commands::default_browser_status,
            commands::make_default_browser,
            commands::site_cookies,
            commands::selected_text,
            commands::phone_preview,
            commands::taskbar_look,
            commands::taskbar_pin,
            commands::open_claude,
            commands::open_claude_in,
            commands::connect_claude_app,
            commands::claude_app_connected,
            commands::agent_watch,
            commands::agent_stop,
            commands::agent_answer,
            commands::agents_apply,
            commands::ai_choices,
            commands::ask_ai,
            commands::routines_list,
            commands::routine_save_last,
            commands::routine_run,
            commands::routine_delete,
            commands::routine_rename,
            commands::routine_finish_with_ai,
            commands::agent_continue,
            commands::agents_status,
            commands::agent_connect,
            commands::agent_manual,
            commands::open_settings_window,
            commands::close_settings_window,
            commands::update_check,
            commands::update_status,
            commands::update_install,
            commands::news_seen,
            commands::downloads_list,
            commands::download_cancel,
            commands::download_confirm,
            commands::downloads_folder,
            commands::download_open,
            commands::download_show,
            commands::downloads_clear,
            commands::download_remove,
            commands::download_virustotal,
            commands::link_virustotal,
            commands::permission_answer,
            commands::box_open,
            commands::box_answer,
            commands::leave_unsafe,
            commands::show_engine_page,
            commands::print_start,
            commands::print_preview,
            commands::print_page,
            commands::print_go,
            commands::print_save,
            commands::print_engine,
            commands::print_end,
            commands::permission_set,
            commands::permissions_list,
            commands::permissions_reset,
            commands::agent_permission_answer,
            commands::agent_permission_set,
            commands::agent_permission_forget,
            commands::extensions_list,
            commands::extensions_store,
            commands::extension_check,
            commands::extension_add,
            commands::extension_remove,
            commands::extension_enable,
            commands::extension_open,
            commands::extension_pin,
            commands::extension_repair,
            commands::extensions_update,
            commands::extension_load,
            commands::extension_reload,
            commands::extension_folder,
            commands::media_action,
            commands::open_music,
            commands::open_welcome,
            commands::detach_tab,
            commands::attach_tab,
            commands::app_media_action,
            commands::app_media_seek,
            commands::media_seek,
            commands::spotify_status,
            commands::spotify_connect,
            commands::spotify_disconnect,
            commands::spotify_like,
            commands::spotify_queue,
            commands::new_window,
            commands::move_to_window,
            commands::tab_preview,
            commands::picture_front,
            commands::tab_memory,
            commands::sleep_others,
            commands::power_saving,
            commands::readlist,
            commands::sync_status,
            commands::newtab_image_set,
            commands::newtab_image_get,
            commands::skins_mine,
            commands::skins_market,
            commands::skin_picture,
            commands::skin_get,
            commands::skin_wear,
            commands::skin_remove,
            commands::skin_save,
            commands::skin_import,
            commands::skin_export,
            commands::skin_share,
            commands::sync_now,
            commands::sync_passphrase,
            commands::sync_onedrive,
            commands::group_new,
            commands::group_set,
            commands::group_onto,
            commands::group_edit,
            commands::group_delete,
            commands::readlist_add,
            commands::restart_page,
            commands::website_broken,
            commands::diagnosis,
            commands::is_address,
            commands::readlist_mark,
            commands::readlist_remove,
        ];
            // The window whose column you used becomes the current one, so
            // "the tab in front" means that window's. Not for things that
            // happen without you acting there (hover, reads).
            move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
                // Only Seek's own webviews. Tauri goes by the address alone, so
                // the interface loaded in a tab could otherwise do all of this.
                if !own_webview(invoke.message.webview_ref().label()) {
                    invoke.resolver.reject("Not allowed here.");
                    return true;
                }
                const PASSIVE: &[&str] = &["peek", "snapshot", "page_area", "get_settings", "tab_preview", "tab_memory", "sync_status", "power_saving", "picture_front", "downloads_list", "update_status", "profiles", "profile_look"];
                if !PASSIVE.contains(&invoke.message.command()) {
                    let wv = invoke.message.webview();
                    browser::focus_window(wv.app_handle(), wv.window().label());
                }
                handler(invoke)
            }
        })
        .setup(move |app| {
            bench::mark("setup start");
            store::init(match profiles::data_dir().or_else(bench::data_dir) {
                Some(d) => d,
                None => app.path().app_data_dir()?,
            });
            // Cookies and logins are in this one, on Linux and the Mac.
            if let Some(d) = bench::webview_dir().or_else(|| app.path().app_local_data_dir().ok()) {
                store::only_yours(&d);
            }
            profiles::started();
            shield::start(app.handle());
            let s = settings::get();
            bench::mark("settings read");
            news::start(app.handle());
            let handle = app.handle().clone();
            bitwarden::start(move || browser::emit_all(&handle, "passwords", bitwarden::status()));
            // Warm the vault used by the key menu off the UI thread.
            if s.fill_passwords { std::thread::spawn(|| crate::passwords::list().len()); }

            #[cfg(target_os = "macos")]
            menu(app)?;
            let place = swap::Place::asked(&args);
            let restored = session::load();
            let window = browser::frame(WindowBuilder::new(app, "main"))
                .title("Seek")
                .inner_size(1280.0, 820.0)
                .min_inner_size(640.0, 420.0)
                .visible(place.is_none() && restored.place.is_none())
                .build()?;
            match (place, restored.place) {
                (Some(place), _) => swap::coming(app.handle(), &window, place),
                (None, Some(was)) => winplace::put(&window, was),
                _ => {}
            }
            bench::mark("window built");
            // Always: also sets the window's light/dark theme to Seek's.
            glass(app.handle(), s.glass);
            bench::mark("glass set");

            // The interface fills the window. Pages sit on top of it, so the
            // space behind them doubles as the new-tab screen and the place
            // where the command bar and settings appear.
            let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
            // Every webview must agree on extensions and the profile folder
            // (one WebView2 environment).
            // Tauri's file-drop catcher off: on Windows it swallows the page's own
            // drag and drop, and tabs are dragged with it (reorder, drag out).
            extensions::put_in_place();
            let mut ui = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .transparent(true)
                .on_navigation(|url| omnibox::is_interface(url))
                .disable_drag_drop_handler()
                .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
            if let Some(dir) = bench::webview_dir() {
                ui = ui.data_directory(dir);
            }
            if let Some(p) = interface::profile() {
                ui = ui.profile_identifier(p);
            }
            #[cfg(windows)]
            let first = interface::go_first(&window);
            let ui = window.add_child(
                ui,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(size.width, size.height),
            )?;
            browser::interface_made(&ui);
            #[cfg(windows)]
            if let Some(first) = first {
                let _ = first.close();
            }
            bench::mark("interface webview added");

            let handle = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(_) => winplace::moved(&handle),
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    winplace::moved(&handle);
                    browser::layout_window(&handle, "main");
                }
                WindowEvent::Focused(true) => {
                    profiles::used();
                    browser::focus_window(&handle, "main");
                    let app = handle.clone();
                    tauri::async_runtime::spawn(async move { commands::profile_catch_up(&app) });
                }
                WindowEvent::CloseRequested { .. } => {
                    profiles::closing();
                    browser::save_now(&handle);
                    control::shutdown();
                    discord::shutdown();
                    assistant::shutdown(&handle);
                    if let Some(w) = handle.get_webview_window("settings") {
                        let _ = w.close();
                    }
                    // Tabs in their own windows and sign-in popups close with Seek
                    // (their tabs are saved above and come back in the column).
                    for (label, w) in handle.windows() {
                        if label.starts_with("win-") || label.starts_with("popup-") || label.starts_with("ext-") {
                            let _ = w.destroy();
                        }
                    }
                    if settings::get().clear_history_on_exit {
                        history::clear();
                    }
                }
                _ => {}
            });

            // Last session's tabs come back as names only. Only the one you
            // were on gets a webview.
            #[cfg(target_os = "macos")]
            let extensions = macext::start(app.handle());
            let handle = app.handle().clone();
            let (site, link) = (taskbar::asked(&args), link_in(&args));
            tauri::async_runtime::spawn(async move {
                #[cfg(target_os = "macos")]
                let _ = tauri::async_runtime::spawn_blocking(move || macext::wait(extensions)).await;
                browser::restore(&handle, restored);
                #[cfg(target_os = "macos")]
                handed_over(&handle, None);
                commands::profile_catch_up(&handle);
                if let Some(url) = site {
                    taskbar::show(&handle, url);
                } else if let Some(url) = link {
                    browser::open(&handle, url, false, false);
                }
            });

            lifecycle::start(app.handle().clone());
            control::sync(app.handle());
            discord::sync(app.handle());
            if bench::data_dir().is_none() {
                updater::start(app.handle().clone());
                music::watch_apps(app.handle().clone());
                sync::start(app.handle().clone());
            }
            extensions::start(app.handle().clone());
            #[cfg(windows)]
            interface::bring_old_things(app.handle().clone());
            #[cfg(all(debug_assertions, target_os = "macos"))]
            extensions::try_one(app.handle().clone());
            island::start(app.handle().clone());
            bench::start(app.handle().clone());
            Ok(())
        })
        .build(context)
        .expect("Seek could not start")
        .run(|_app, _event| {
            // The Mac hands links over as an event, and quits without closing windows.
            #[cfg(target_os = "macos")]
            match _event {
                tauri::RunEvent::Opened { urls } => handed_over(_app, Some(urls)),
                tauri::RunEvent::Exit => {
                    browser::save_now(_app);
                    control::shutdown();
                    discord::shutdown();
                    assistant::shutdown(_app);
                    if settings::get().clear_history_on_exit {
                        history::clear();
                    }
                }
                _ => {}
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_call_and_what_opens() {
        for l in ["ui", "ui-win-1", "ui-dock-main", "ui-ctl-win-2", "settings"] {
            assert!(own_webview(l), "{l}");
        }
        for l in ["tab-1", "tab-0", "popup-3", "ext-abc", "uix", "settings2", ""] {
            assert!(!own_webview(l), "{l}");
        }
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(link_in(&args(&["seek", "https://a.b/c"])).as_deref(), Some("https://a.b/c"));
        assert_eq!(link_in(&args(&["seek", "http://tauri.localhost/index.html"])), None);
        assert!(!switch(&args(&["seek", "https://x/", "--unregister-browser"]), "--unregister-browser"));
        assert!(switch(&args(&["seek", "--unregister-browser"]), "--unregister-browser"));
    }
}

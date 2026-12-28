// Seek's own interface (the column, Settings, the dock) keeps to a WebView2
// profile of its own. Extensions live in the profile of your pages, so not even
// one that may "read and change everything on every site" can reach the
// interface, where passwords and cards are shown. Same browser process.
// (WebKit has no such sharing: extensions there only see the tabs they're given.)

#[cfg(windows)]
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// The interface's profile. None: the one of your pages.
pub fn profile() -> Option<[u8; 16]> {
    // For comparing the memory in a test copy.
    let one = std::env::var_os("SEEK_ONE_PROFILE").is_some() && crate::bench::data_dir().is_some();
    (cfg!(windows) && !one).then_some(*b"seek-interface-1")
}

/// When the first webview of all is on a profile other than the engine's own
/// default, WebView2 now and then stands still for 5 seconds before it shows up
/// (35 of 156 starts on GitHub's Windows machines, 0 of 264 this way): Seek
/// was an empty window until then. So an empty page on the pages' profile goes
/// first, and is closed once the interface is there.
#[cfg(windows)]
pub fn go_first<R: Runtime>(window: &tauri::Window<R>) -> Option<tauri::Webview<R>> {
    profile()?;
    let mut b = tauri::WebviewBuilder::new("first", tauri::WebviewUrl::External("about:blank".parse().ok()?))
        .focused(false)
        .disable_drag_drop_handler()
        .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
    if let Some(dir) = crate::bench::webview_dir() {
        b = b.data_directory(dir);
    }
    window.add_child(b, tauri::LogicalPosition::new(0.0, 0.0), tauri::LogicalSize::new(1.0, 1.0)).ok()
}

/// Up to 2.1.4 the interface shared the pages' profile, and kept a few small
/// things there (snow on or off, surprises found): brought along once.
#[cfg(windows)]
pub fn bring_old_things<R: Runtime>(app: AppHandle<R>) {
    const DONE: &str = "interface.json";
    if profile().is_none() || crate::store::path(DONE).exists() {
        return;
    }
    if matches!(crate::settings::get().onboarding_done.as_str(), "" | "0") {
        crate::store::save(DONE, &true); // a new Seek has nothing old
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(6));
        let mut b = tauri::WebviewWindowBuilder::new(&app, "ext-old-things", tauri::WebviewUrl::App("blank.html".into()))
            .visible(false)
            .focused(false) // or it takes the keyboard, and an open menu closes
            .skip_taskbar(true)
            .on_navigation(|url| crate::omnibox::is_interface(url))
            .browser_extensions_enabled(crate::extensions::enabled()).additional_browser_args(crate::extensions::browser_args()).scroll_bar_style(crate::extensions::scroll_bars());
        if let Some(dir) = crate::bench::webview_dir() {
            b = b.data_directory(dir);
        }
        let Ok(w) = b.build() else { return };
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            // `null` until the page is there.
            let said = crate::webview2::script_value(w.as_ref(), "document.title === 'blank' ? Object.assign({}, localStorage) : null");
            if let Some(serde_json::Value::Object(old)) = said {
                if app.get_webview("ui").is_some() && app.emit_to("ui", "old-things", old).is_ok() {
                    crate::store::save(DONE, &true);
                }
                break;
            }
        }
        let _ = w.close();
    });
}

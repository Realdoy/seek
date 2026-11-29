// The WebView2 controls Tauri doesn't wrap: memory level, suspend, audio,
// navigation and keys. Each call runs on the main thread through
// `with_webview`. On other systems these do nothing, so the rest of the app
// still builds and its tests still run there.

use crate::browser::Shortcut;
use tauri::{AppHandle, Runtime, Webview};

#[derive(Debug, Clone, Copy)]
pub enum Nav {
    Back,
    Forward,
    Reload,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{AcceleratorKeyPressedEventHandler, TrySuspendCompletedHandler};
    use windows::core::{Interface, BOOL};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT, VK_TAB};

    fn core(pw: &tauri::webview::PlatformWebview) -> Option<ICoreWebView2> {
        unsafe { pw.controller().CoreWebView2().ok() }
    }

    fn set_level(core: &ICoreWebView2, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) {
        if let Ok(c) = core.cast::<ICoreWebView2_19>() {
            let _ = unsafe { c.SetMemoryUsageTargetLevel(level) };
        }
    }

    /// Hidden: ask WebView2 to keep this page's memory low.
    pub fn lower<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            if let Some(c) = core(&pw) {
                set_level(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }
        });
    }

    /// Back on screen: full memory, and out of suspension if it was.
    pub fn wake<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            let _ = unsafe { pw.controller().SetIsVisible(true) };
            if let Some(c) = core(&pw) {
                if let Ok(c3) = c.cast::<ICoreWebView2_3>() {
                    let _ = unsafe { c3.Resume() };
                }
                set_level(&c, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
        });
    }

    /// Freezes the page. WebView2 only suspends a webview that is not visible.
    pub fn suspend<R: Runtime>(wv: &Webview<R>) {
        let _ = wv.with_webview(|pw| {
            let _ = unsafe { pw.controller().SetIsVisible(false) };
            if let Some(c) = core(&pw) {
                if let Ok(c3) = c.cast::<ICoreWebView2_3>() {
                    let done = TrySuspendCompletedHandler::create(Box::new(|_result, _suspended| Ok(())));
                    let _ = unsafe { c3.TrySuspend(&done) };
                }
            }
        });
    }

    /// Whether the page is making sound. A page that doesn't answer in time
    /// counts as busy, so it is left alone.
    pub fn playing_audio<R: Runtime>(wv: &Webview<R>) -> bool {
        let (tx, rx) = mpsc::channel();
        let asked = wv.with_webview(move |pw| {
            let mut playing = BOOL(0);
            if let Some(c8) = core(&pw).and_then(|c| c.cast::<ICoreWebView2_8>().ok()) {
                let _ = unsafe { c8.IsDocumentPlayingAudio(&mut playing) };
            }
            let _ = tx.send(playing.as_bool());
        });
        asked.is_ok() && rx.recv_timeout(Duration::from_secs(2)).unwrap_or(true)
    }

    pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
        let _ = wv.with_webview(move |pw| {
            if let Some(c) = core(&pw) {
                let _ = unsafe {
                    match nav {
                        Nav::Back => c.GoBack(),
                        Nav::Forward => c.GoForward(),
                        Nav::Reload => c.Reload(),
                    }
                };
            }
        });
    }

    fn down(key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
        unsafe { GetKeyState(key.0 as i32) < 0 }
    }

    /// Seek's shortcuts while a page has the keyboard. Ctrl with Alt is
    /// AltGr on many keyboards (typing @, € ...), so that is left to the page.
    pub fn watch_keys<R: Runtime>(wv: &Webview<R>, app: AppHandle<R>) {
        let _ = wv.with_webview(move |pw| {
            let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                let mut vk = 0u32;
                unsafe {
                    args.KeyEventKind(&mut kind)?;
                    args.VirtualKey(&mut vk)?;
                }
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || !down(VK_CONTROL) || down(VK_MENU) {
                    return Ok(());
                }
                let shift = down(VK_SHIFT);
                let key = match (vk, shift) {
                    (0x54, false) => Shortcut::NewTab,       // Ctrl+T
                    (0x54, true) => Shortcut::ReopenClosed,  // Ctrl+Shift+T
                    (0x57, false) => Shortcut::CloseTab,     // Ctrl+W
                    (0x4C, false) => Shortcut::Field,        // Ctrl+L
                    (v, false) if v == VK_TAB.0 as u32 => Shortcut::NextTab,
                    (v, true) if v == VK_TAB.0 as u32 => Shortcut::PreviousTab,
                    _ => return Ok(()),
                };
                unsafe { args.SetHandled(true)? };
                // Off this handler: the shortcut may make or close webviews.
                let app = app.clone();
                tauri::async_runtime::spawn(async move { crate::browser::shortcut(&app, key) });
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { pw.controller().add_AcceleratorKeyPressed(&handler, &mut token) };
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn lower<R: Runtime>(_: &Webview<R>) {}
    pub fn wake<R: Runtime>(_: &Webview<R>) {}
    pub fn suspend<R: Runtime>(_: &Webview<R>) {}
    pub fn playing_audio<R: Runtime>(_: &Webview<R>) -> bool {
        false
    }
    pub fn go<R: Runtime>(wv: &Webview<R>, nav: Nav) {
        let js = match nav {
            Nav::Back => "history.back()",
            Nav::Forward => "history.forward()",
            Nav::Reload => "location.reload()",
        };
        let _ = wv.eval(js);
    }
    pub fn watch_keys<R: Runtime>(_: &Webview<R>, _: AppHandle<R>) {}
}

pub use imp::*;

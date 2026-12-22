// For measuring only: with SEEK_BENCH_SITES pointing at a text file of
// addresses (one per line), Seek opens each in front in turn, a few seconds
// apart, so every one is really loaded. bench/measure.ps1 then reads memory.

use tauri::{AppHandle, Runtime};

/// For comparisons (bench/compare.ps1): with SEEK_DATA_DIR set, Seek keeps all
/// its data and its WebView2 profile there, skips single-instance (so it runs
/// beside your everyday Seek), and doesn't update or re-register itself.
pub fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("SEEK_DATA_DIR").map(std::path::PathBuf::from)
}

/// SEEK_TEST_PROFILES=1 beside SEEK_DATA_DIR: the test copy also has profiles,
/// all inside that folder, with their own single-instance names. For trying
/// profiles without going near the real ones.
pub fn test_profiles() -> bool {
    data_dir().is_some() && std::env::var_os("SEEK_TEST_PROFILES").is_some()
}

/// SEEK_TIMING=1: prints how long start-up steps take (ms since launch).
pub fn mark(step: &str) {
    use std::sync::OnceLock;
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    let t0 = *T0.get_or_init(std::time::Instant::now);
    if std::env::var_os("SEEK_TIMING").is_some() {
        eprintln!("timing {:>5} ms  {step}", t0.elapsed().as_millis());
    }
}

/// The WebView2 folder every webview must share (None: Tauri's usual one).
pub fn webview_dir() -> Option<std::path::PathBuf> {
    crate::profiles::webview_dir().or_else(|| data_dir().map(|d| d.join("EBWebView")))
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    let Ok(path) = std::env::var("SEEK_BENCH_SITES") else { return };
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("SEEK_BENCH_SITES: could not read {path}");
        return;
    };
    let sites: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(String::from)
        .collect();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        for url in sites {
            crate::browser::open(&app, crate::omnibox::resolve_now(&url), false, false);
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        eprintln!("bench: all sites opened");
    });
}

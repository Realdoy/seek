// For measuring only: with SEEK_BENCH_SITES pointing at a text file of
// addresses (one per line), Seek opens each in front in turn, a few seconds
// apart, so every one is really loaded. bench/measure.ps1 then reads memory.

use tauri::{AppHandle, Runtime};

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

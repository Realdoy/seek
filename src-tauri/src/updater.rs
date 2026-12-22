// Seek updates itself from GitHub Releases (tauri-plugin-updater).
// A little after start and then once a day it checks; a new version is
// downloaded in the background and the column offers "Restart to update".
// Updates are signed; the public key is in tauri.conf.json. Off in
// Settings › About ("Update Seek by itself").

use serde_json::json;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

static READY: Mutex<Option<(Update, Vec<u8>)>> = Mutex::new(None);
static BUSY: Mutex<bool> = Mutex::new(false);

/// The updater leaves each downloaded installer in a "Seek-<version>-updater-…"
/// folder in TEMP; once running, those are no longer needed.
fn tidy_old_installers() {
    let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with("Seek-") && name.contains("-updater-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(tidy_old_installers);
    tauri::async_runtime::spawn(async move {
        tokio_sleep(Duration::from_secs(25)).await;
        loop {
            if crate::settings::get().auto_update {
                let _ = check(&app).await;
            }
            tokio_sleep(Duration::from_secs(24 * 3600)).await;
        }
    });
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// The version waiting to be installed, if one is downloaded.
pub fn ready_version() -> Option<String> {
    READY.lock().unwrap().as_ref().map(|(u, _)| u.version.clone())
}

/// Checks, and downloads a new version if there is one. Returns its version.
pub async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<Option<String>, String> {
    if let Some(v) = ready_version() {
        return Ok(Some(v));
    }
    {
        let mut busy = BUSY.lock().unwrap();
        if *busy {
            return Ok(None);
        }
        *busy = true;
    }
    let result = async {
        let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| match e {
            tauri_plugin_updater::Error::TargetNotFound(_) | tauri_plugin_updater::Error::TargetsNotFound(_) => format!("There is no newer Seek for {} yet.", crate::os::name()),
            e => e.to_string(),
        })?;
        let Some(update) = update else { return Ok(None) };
        let version = update.version.clone();
        let bytes = update.download(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        *READY.lock().unwrap() = Some((update, bytes));
        crate::browser::emit_all(app, "update-ready", json!({ "version": version }));
        Ok(Some(version))
    }
    .await;
    *BUSY.lock().unwrap() = false;
    result
}

/// Installs the downloaded version. Seek closes, the installer runs (a small
/// progress window) and starts the new Seek, which reopens your tabs.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let Some((update, bytes)) = READY.lock().unwrap().take() else { return Err("No update is downloaded yet.".into()) };
    crate::browser::save_now(app);
    crate::control::shutdown();
    update.install(bytes).map_err(|e| e.to_string())
}

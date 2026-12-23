// Seek updates itself from GitHub Releases (tauri-plugin-updater).
// A little after start and then once a day it checks; a new version is
// downloaded in the background and the column offers "Restart to update".
// Updates are signed; the public key is in tauri.conf.json. Off in
// Settings › About ("Update Seek by itself").
// Windows runs the new installer. The Mac puts the new Seek.app in place of the
// old one (tools/mac-update.ps1 signs it and lists it in latest.json) and starts it.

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
                let _found = check(&app).await;
                // Only in debug builds, for .github/workflows/mac-update.yml: nobody is there to click.
                #[cfg(debug_assertions)]
                if std::env::var_os("SEEK_TRY_UPDATE").is_some() {
                    eprintln!("update: {_found:?}");
                    if ready_version().is_some() {
                        eprintln!("installed: {:?}", install(&app));
                    }
                }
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
    #[cfg(target_os = "macos")]
    replaceable()?;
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

/// Opened straight from the disk image, or from Downloads (macOS then runs a
/// read-only copy), Seek can't be replaced by a newer one.
#[cfg(target_os = "macos")]
fn replaceable() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let path = std::ffi::CString::new(exe.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: a valid path that outlives the call, which only reads it.
    let writable = unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0;
    if !writable && std::io::Error::last_os_error().raw_os_error() == Some(libc::EROFS) {
        return Err("Seek can only update itself from the Applications folder. Quit Seek, drag it there, and open it from there.".into());
    }
    Ok(())
}

/// Installs the downloaded version, and the new Seek reopens your tabs.
/// Windows: Seek closes, the installer runs (a small progress window) and
/// starts the new one. Elsewhere the files are replaced first, then Seek restarts.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let Some((update, bytes)) = READY.lock().unwrap().take() else { return Err("No update is downloaded yet.".into()) };
    #[cfg(windows)]
    {
        crate::browser::save_now(app);
        crate::control::shutdown();
    }
    if let Err(e) = update.install(&bytes) {
        // Still there for another try.
        *READY.lock().unwrap() = Some((update, bytes));
        return Err(e.to_string());
    }
    // Tabs are saved on the way out (RunEvent::Exit in main.rs).
    #[cfg(target_os = "macos")]
    if start_when_gone() {
        app.exit(0);
        return Ok(());
    }
    #[cfg(not(windows))]
    app.request_restart();
    Ok(())
}

/// Tauri's own restart opens the new Seek behind the other apps. This opens it
/// in front, once this one is gone.
#[cfg(target_os = "macos")]
fn start_when_gone() -> bool {
    use std::os::unix::process::CommandExt;
    const WAIT: &str = r#"pid=$1 app=$2; shift 2; n=0
while kill -0 "$pid" 2>/dev/null && [ $n -lt 100 ]; do sleep 0.2; n=$((n+1)); done
exec /usr/bin/open -n "$app" --args "$@""#;
    let Ok(exe) = std::env::current_exe() else { return false };
    let Some(bundle) = exe.ancestors().nth(3).filter(|b| b.extension().is_some_and(|e| e == "app")) else { return false };
    let null = std::process::Stdio::null;
    std::process::Command::new("/bin/sh")
        .args(["-c", WAIT, "sh", &std::process::id().to_string()])
        .arg(bundle)
        .args(std::env::args_os().skip(1))
        .stdin(null())
        .stdout(null())
        .stderr(null())
        .process_group(0)
        .spawn()
        .is_ok()
}

// Seek updates itself from GitHub Releases (tauri-plugin-updater).
// A little after start and then once a day it checks; a new version is
// downloaded in the background and the column offers "Restart to update".
// Updates are signed; the public key is in tauri.conf.json. Off in
// Settings › About ("Update Seek by itself").
// Windows runs the new installer. The Mac puts the new Seek.app in place of the
// old one, and Linux installs the new package after your password
// (tools/mac-update.ps1 signs those and lists them in latest.json).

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
                    // As if you had saved a password.
                    #[cfg(target_os = "macos")]
                    eprintln!("vault ready: {}", crate::vault::ready());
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

/// What it brings (latest.json's "notes": the same text on every system).
pub fn ready_notes() -> String {
    READY.lock().unwrap().as_ref().and_then(|(u, _)| u.body.clone()).unwrap_or_default()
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
        crate::browser::emit_all(app, "update-ready", json!({ "version": version, "notes": ready_notes() }));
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
    #[cfg(not(target_os = "linux"))]
    let done = update.install(&bytes).map_err(|e| e.to_string());
    #[cfg(target_os = "linux")]
    let done = install_package(&update.version, &bytes);
    if let Err(e) = done {
        // Still there for another try.
        *READY.lock().unwrap() = Some((update, bytes));
        return Err(e);
    }
    // Tabs are saved on the way out (RunEvent::Exit in main.rs).
    #[cfg(target_os = "macos")]
    if crate::bench::data_dir().is_none() {
        if let Ok(new) = std::env::current_exe() {
            crate::vault::hand_over(&new);
        }
    }
    #[cfg(target_os = "macos")]
    if start_when_gone() {
        app.exit(0);
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        crate::browser::save_now(app);
        crate::control::shutdown();
        crate::assistant::shutdown(app);
    }
    #[cfg(not(windows))]
    app.request_restart();
    Ok(())
}

/// Linux: the system's own package tool, after its own password question.
/// (The updater's way asks again in other windows when you say no, and takes
/// your password itself.) The package's signature was checked when it came.
#[cfg(target_os = "linux")]
fn install_package(version: &str, bytes: &[u8]) -> Result<(), String> {
    use tauri::utils::{config::BundleType, platform::bundle_type};
    let (end, tool): (_, &[&str]) = match bundle_type() {
        // apt also brings packages a newer Seek may need.
        Some(BundleType::Deb) => ("deb", &["apt-get", "install", "-y", "--reinstall"]),
        Some(BundleType::Rpm) => ("rpm", &["rpm", "-U"]),
        _ => return Err("This Seek wasn't installed from a package, so it can't replace itself.".into()),
    };
    let dir = tempfile::Builder::new().prefix("seek-update-").tempdir().map_err(|e| e.to_string())?;
    let file = dir.path().join(format!("seek-{}.{end}", version.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "")));
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let out = std::process::Command::new("pkexec").args(tool).arg(&file).stdin(std::process::Stdio::null()).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "This system has no way to ask for your password (pkexec). Download the new Seek from its website instead.".to_string(),
        _ => e.to_string(),
    })?;
    match out.status.code() {
        Some(0) => Ok(()),
        // pkexec's own answers: said no, or may not.
        Some(126) | Some(127) => Err("Not updated: it needs your password to replace the installed Seek.".into()),
        _ => {
            let said = String::from_utf8_lossy(&out.stderr);
            let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
            Err(format!("Not updated: {last}"))
        }
    }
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

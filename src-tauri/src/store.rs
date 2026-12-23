// Small JSON files in Seek's own folder (%APPDATA%\app.seek.browser).
// Written beside the real file and swapped in, so a crash never leaves half a file.

use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    only_yours(&dir);
    let _ = DIR.set(dir);
}

/// No one else on this computer may look into Seek's folder: your history is
/// there, and the key an AI app uses to drive Seek. (On Windows AppData is.)
pub fn only_yours(dir: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let _ = dir;
}

pub fn path(name: &str) -> PathBuf {
    DIR.get().cloned().unwrap_or_else(std::env::temp_dir).join(name)
}

/// Reads a file. One that is there but can't be understood is kept as
/// "name.bad", so starting fresh never costs you what was in it.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    let Ok(b) = read(name) else { return T::default() };
    match serde_json::from_slice(&b) {
        Ok(v) => v,
        Err(_) => {
            set_aside(name);
            T::default()
        }
    }
}

/// A file's bytes. Windows can hold a file for a moment (a virus scan, a
/// backup): tried again before giving up.
pub fn read(name: &str) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match std::fs::read(path(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && tries < 5 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            r => return r,
        }
    }
}

/// Keeps a copy of a file Seek can't read, the first time it happens.
pub fn set_aside(name: &str) {
    let bad = path(&format!("{name}.bad"));
    if !bad.exists() {
        let _ = std::fs::copy(path(name), bad);
    }
}

pub fn save<T: Serialize>(name: &str, value: &T) {
    let file = path(name);
    if let Ok(json) = serde_json::to_vec_pretty(value) {
        write(&file, &json);
    }
}

/// False if it couldn't be written.
pub fn write(file: &std::path::Path, bytes: &[u8]) -> bool {
    try_write(file, bytes).inspect_err(|e| eprintln!("couldn't save {}: {e}", file.display())).is_ok()
}

/// The same, and says if it didn't work. On the disk before it is swapped in
/// (a power cut can't leave an empty file), under a name no one else is using.
pub fn try_write(file: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = file.with_extension(format!("{}-{n}.tmp", std::process::id()));
    let done = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // A virus scanner or backup may hold the file for a moment on Windows,
        // so it tries a few times.
        let mut done = std::fs::rename(&tmp, file);
        for wait in [20, 60, 150] {
            if done.is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(wait));
            done = std::fs::rename(&tmp, file);
        }
        done
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

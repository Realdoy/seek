// Small JSON files in Seek's own folder (%APPDATA%\app.seek.browser).
// Written beside the real file and swapped in, so a crash never leaves half a file.

use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = DIR.set(dir);
}

pub fn path(name: &str) -> PathBuf {
    DIR.get().cloned().unwrap_or_else(std::env::temp_dir).join(name)
}

pub fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    std::fs::read(path(name))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save<T: Serialize>(name: &str, value: &T) {
    let file = path(name);
    if let Ok(json) = serde_json::to_vec_pretty(value) {
        write(&file, &json);
    }
}

/// False if it couldn't be written. A virus scanner or backup may hold the file
/// for a moment on Windows, so it tries a few times.
pub fn write(file: &std::path::Path, bytes: &[u8]) -> bool {
    let tmp = file.with_extension("tmp");
    for wait in [0, 20, 60, 150] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, file).is_ok() {
            return true;
        }
    }
    false
}

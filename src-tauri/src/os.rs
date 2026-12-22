// The few things that differ between Windows, Linux and the Mac and aren't
// about web pages: where folders are, opening files, a key for the vault.
// (seek-mcp includes this file too, so it only uses the standard library.)

use std::path::PathBuf;

#[cfg(not(windows))]
fn under_home(rest: &str) -> Option<PathBuf> {
    home().map(|h| h.join(rest))
}

/// A folder the XDG rules let you move (they say it must be absolute).
#[cfg(not(any(windows, target_os = "macos")))]
fn xdg(var: &str, usual: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|d| d.is_absolute()).or_else(|| under_home(usual))
}

/// Your own folder.
#[allow(dead_code)] // seek-mcp only needs some of these
pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Where Seek's own folder goes (the same place Tauri picks): %APPDATA%,
/// ~/.local/share or ~/Library/Application Support.
pub fn data() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    return under_home("Library/Application Support");
    #[cfg(not(any(windows, target_os = "macos")))]
    return xdg("XDG_DATA_HOME", ".local/share");
}

/// Where web pages' own storage goes (big, never synced between computers).
#[allow(dead_code)]
pub fn local() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    // One folder for both here: page storage gets its own corner in it.
    #[cfg(not(windows))]
    return data().map(|d| d.join("app.seek.browser").join("web"));
}

/// Where other apps keep their settings: %APPDATA%, ~/.config or
/// ~/Library/Application Support.
#[allow(dead_code)]
pub fn config() -> Option<PathBuf> {
    #[cfg(not(any(windows, target_os = "macos")))]
    return xdg("XDG_CONFIG_HOME", ".config");
    #[cfg(any(windows, target_os = "macos"))]
    return data();
}

/// Opens a file, folder or address with its usual app.
#[cfg(not(windows))]
#[allow(dead_code)]
pub fn open(what: &std::ffi::OsStr) {
    let prog = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    run(std::process::Command::new(prog).arg(what));
}

/// Shows a file in its folder. Not every Linux file manager can point at one
/// file, so there the folder simply opens.
#[cfg(not(windows))]
#[allow(dead_code)]
pub fn show(file: &std::path::Path) {
    if cfg!(target_os = "macos") && file.exists() {
        run(std::process::Command::new("open").arg("-R").arg(file));
    } else if let Some(dir) = file.parent() {
        open(dir.as_os_str());
    }
}

/// Starts a program and waits for it on the side, so none is left behind as a zombie.
#[cfg(not(windows))]
#[allow(dead_code)]
fn run(cmd: &mut std::process::Command) {
    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// "windows", "macos" or "linux", for the interface's wording.
#[allow(dead_code)]
pub fn name() -> &'static str {
    std::env::consts::OS
}

/// A program's file name here: "seek-mcp.exe" on Windows, "seek-mcp" elsewhere.
#[allow(dead_code)]
pub fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

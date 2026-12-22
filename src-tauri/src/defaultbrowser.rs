// Making Seek a browser Windows knows about, so it shows up under Default apps.
// Everything goes in HKEY_CURRENT_USER: no admin rights, nothing for other users.
// Windows then lets you pick it; apps aren't allowed to make themselves default.
// Note: a program started from inside a Microsoft Store app (like the Claude
// app's terminal) writes to that app's private copy of the registry, which
// Windows ignores. Run `seek.exe --register-browser` from Explorer, or let
// install.ps1 do it.

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const NO_WINDOW: u32 = 0x0800_0000;
    const PROG_ID: &str = "SeekHTML";
    const APP_KEY: &str = r"HKCU\Software\Clients\StartMenuInternet\Seek";

    fn reg(args: &[&str]) -> bool {
        Command::new("reg").args(args).creation_flags(NO_WINDOW).output().map_or(false, |o| o.status.success())
    }

    fn set(key: &str, name: Option<&str>, value: &str) -> bool {
        let mut args = vec!["add", key];
        match name {
            Some(n) => args.extend(["/v", n]),
            None => args.push("/ve"),
        }
        args.extend(["/t", "REG_SZ", "/d", value, "/f"]);
        reg(&args)
    }

    pub fn register() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe.to_string_lossy().to_string();
        let open = format!("\"{exe}\" \"%1\"");
        let icon = format!("{exe},0");
        let caps = format!(r"{APP_KEY}\Capabilities");
        let class = format!(r"HKCU\Software\Classes\{PROG_ID}");
        let ok = [
            set(APP_KEY, None, "Seek"),
            set(&format!(r"{APP_KEY}\DefaultIcon"), None, &icon),
            set(&format!(r"{APP_KEY}\shell\open\command"), None, &format!("\"{exe}\"")),
            set(&caps, Some("ApplicationName"), "Seek"),
            set(&caps, Some("ApplicationDescription"), "A small, quiet browser for Windows"),
            set(&caps, Some("ApplicationIcon"), &icon),
            set(&format!(r"{caps}\StartMenu"), Some("StartMenuInternet"), "Seek"),
            set(&format!(r"{caps}\URLAssociations"), Some("http"), PROG_ID),
            set(&format!(r"{caps}\URLAssociations"), Some("https"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".html"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".htm"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".pdf"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".shtml"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".xhtml"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".svg"), PROG_ID),
            set(&format!(r"{caps}\FileAssociations"), Some(".webp"), PROG_ID),
            set(&format!(r"{caps}\URLAssociations"), Some("ftp"), PROG_ID),
            set(r"HKCU\Software\RegisteredApplications", Some("Seek"), r"Software\Clients\StartMenuInternet\Seek\Capabilities"),
            set(&class, None, "Seek HTML Document"),
            set(&class, Some("URL Protocol"), ""),
            set(&format!(r"{class}\DefaultIcon"), None, &icon),
            set(&format!(r"{class}\Application"), Some("ApplicationName"), "Seek"),
            set(&format!(r"{class}\shell\open\command"), None, &open),
        ];
        if ok.iter().all(|b| *b) {
            notify();
            Ok(())
        } else {
            Err("Windows wouldn't let Seek write its registration.".into())
        }
    }

    /// Tells Explorer the list of apps changed.
    fn notify() {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    fn user_choice(what: &str) -> String {
        let key = format!(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{what}\UserChoice");
        Command::new("reg")
            .args(["query", &key, "/v", "ProgId"])
            .creation_flags(NO_WINDOW)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .and_then(|s| s.lines().find(|l| l.contains("ProgId")).map(|l| l.split_whitespace().last().unwrap_or("").to_string()))
            .unwrap_or_default()
    }

    pub fn is_default() -> bool {
        user_choice("https") == PROG_ID
    }

    /// Takes Seek out of Windows' list of browsers (uninstall).
    pub fn unregister() {
        for key in [APP_KEY.to_string(), format!(r"HKCU\Software\Classes\{PROG_ID}")] {
            reg(&["delete", &key, "/f"]);
        }
        reg(&["delete", r"HKCU\Software\RegisteredApplications", "/v", "Seek", "/f"]);
        notify();
    }

    /// If Seek is registered but for another copy of seek.exe (moved, or an
    /// installer put it elsewhere), register this one.
    pub fn repair() {
        let key = format!(r"HKCU\Software\Classes\{PROG_ID}\shell\open\command");
        let Ok(out) = Command::new("reg").args(["query", &key, "/ve"]).creation_flags(NO_WINDOW).output() else { return };
        if !out.status.success() {
            return; // never registered: leave it to the user
        }
        let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !exe.is_empty() && !text.contains(&exe) {
            let _ = register();
        }
    }

    pub fn open_settings() {
        let _ = Command::new("explorer").arg("ms-settings:defaultapps?registeredAppUser=Seek").spawn();
    }
}

// Linux: a small file in ~/.local/share/applications says Seek is a browser,
// and xdg-settings makes it the default. No admin rights either.
#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;
    use std::process::Command;

    /// The same name as the one in the .deb and .rpm, so there is one Seek in the
    /// list of apps, and this one wins.
    const NAME: &str = "Seek.desktop";
    const TYPES: &str = "text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;";

    fn file() -> Option<PathBuf> {
        crate::os::data().map(|d| d.join("applications").join(NAME))
    }

    fn icon() -> Option<PathBuf> {
        crate::os::data().map(|d| d.join("app.seek.browser").join("seek.png"))
    }

    /// The program to start: the AppImage itself, not where it is unpacked now.
    fn program() -> Option<PathBuf> {
        std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok())
    }

    /// A path as the desktop file rules want it in Exec=.
    pub(super) fn quoted(path: &str) -> String {
        let mut out = String::from("\"");
        for c in path.chars() {
            match c {
                // Escaped once for the quotes and once more for the file.
                '\\' => out.push_str("\\\\\\\\"),
                '"' | '`' | '$' => {
                    out.push_str("\\\\");
                    out.push(c);
                }
                '%' => out.push_str("%%"),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    fn text() -> Option<String> {
        let exe = quoted(program()?.to_str()?);
        let icon = icon()?;
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Seek\nGenericName=Web Browser\nComment=A small, quiet browser\nExec={exe} %U\nIcon={}\nTerminal=false\nStartupNotify=true\nCategories=Network;WebBrowser;\nMimeType={TYPES}\nStartupWMClass=seek\n",
            icon.display()
        ))
    }

    pub fn register() -> Result<(), String> {
        let file = file().ok_or("No home folder.")?;
        let text = text().ok_or("Seek couldn't find its own program.")?;
        std::fs::create_dir_all(file.parent().unwrap_or(&file)).map_err(|e| e.to_string())?;
        let icon = icon().ok_or("No home folder.")?;
        let _ = std::fs::create_dir_all(icon.parent().unwrap_or(&icon));
        crate::store::write(&icon, include_bytes!("../icons/icon.png"));
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        // Some desktops only read the list of apps after this.
        let _ = Command::new("update-desktop-database").arg(file.parent().unwrap_or(&file)).output();
        Ok(())
    }

    fn default_for(kind: &str) -> String {
        Command::new("xdg-mime")
            .args(["query", "default", kind])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    }

    pub fn is_default() -> bool {
        default_for("x-scheme-handler/https") == NAME
    }

    /// Linux lets an app do this itself (you pressed the button in Seek).
    pub fn open_settings() {
        for kind in TYPES.split(';').filter(|t| !t.is_empty()) {
            let _ = Command::new("xdg-mime").args(["default", NAME, kind]).output();
        }
        let _ = Command::new("xdg-settings").args(["set", "default-web-browser", NAME]).output();
    }

    pub fn unregister() {
        if let Some(f) = file() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// The AppImage was moved or replaced: point the file at this one.
    pub fn repair() {
        let Some(f) = file().filter(|f| f.exists()) else { return };
        if text().is_some_and(|t| std::fs::read_to_string(&f).unwrap_or_default() != t) {
            let _ = register();
        }
    }
}

// The Mac knows Seek is a browser from the app itself (Info.plist).
#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSBundle, NSString, NSURL};

    pub fn register() -> Result<(), String> {
        Ok(())
    }

    pub fn is_default() -> bool {
        let Some(url) = NSURL::URLWithString(&NSString::from_str("https://example.com")) else { return false };
        let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url);
        app.and_then(|a| a.path()).is_some_and(|p| p.to_string() == NSBundle::mainBundle().bundlePath().to_string())
    }

    /// The Mac asks you itself: "Use Seek as your default browser?"
    pub fn open_settings() {
        let me = NSBundle::mainBundle().bundleURL();
        for scheme in ["http", "https"] {
            NSWorkspace::sharedWorkspace().setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(&me, &NSString::from_str(scheme), None);
        }
    }

    pub fn unregister() {}
    pub fn repair() {}
}

pub use imp::{is_default, open_settings, register, repair, unregister};

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn exec_paths() {
        assert_eq!(super::imp::quoted("/opt/My Seek/seek"), "\"/opt/My Seek/seek\"");
        assert_eq!(super::imp::quoted("/a$b/100%"), "\"/a\\\\$b/100%%\"");
    }
}

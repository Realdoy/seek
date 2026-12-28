// Websites in the Windows taskbar: "Pin to the taskbar" in a tab's menu.
//
// A pin is a shortcut to seek.exe with the site's address, name and icon. It
// has a name of its own for Windows (an AppUserModelID), so it stands beside
// Seek in the taskbar instead of under it. Windows lets no app pin things by
// itself: it asks you first, and only for the program that is in front. So a
// second, tiny seek.exe (`--pin-site`) wears the site's name for a moment,
// with a small window, and has Windows ask. Windows versions that don't let
// apps ask get the way by hand: right-click that window's icon in the taskbar.
//
// The shortcuts are in the Start menu, in "Seek sites": Windows only pins what
// is there. A press on a pin goes to the site's tab when it's open already.
#![cfg_attr(not(windows), allow(dead_code))]

use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, Url};

pub const PIN: &str = "--pin-site";
const SITE: &str = "--site";
/// An icon bigger than this isn't one.
const MAX_ICON: u64 = 600_000;

/// What the small second seek.exe found out (its exit code).
const PINNED: i32 = 10;
const ALREADY: i32 = 11;
const DECLINED: i32 = 12;
/// You closed its window, or were shown the way by hand: nobody knows.
const CLOSED: i32 = 13;

// ---------------------------------------------------------------- a press on a pin

/// The address of a pinned site this Seek was started with:
/// `seek.exe --profile <id> --site <address>`. Only in that order, from the
/// first word on: a link clicked elsewhere can't pose as one.
pub fn asked(args: &[String]) -> Option<String> {
    let site = args.get(1).is_some_and(|a| a == "--profile") && args.get(3).is_some_and(|a| a == SITE);
    site.then(|| args.get(4).and_then(|u| address(u))).flatten()
}

/// Goes to the tab that has the site already, or opens one.
pub fn show<R: Runtime>(app: &AppHandle<R>, url: String) {
    let there = crate::browser::with(app, |b| {
        let on = b.active;
        b.tabs.iter().filter(|t| !t.private && covers(&url, &t.url)).max_by_key(|t| (Some(t.id) == on, t.last_seen)).map(|t| t.id)
    });
    match there {
        Some(id) => crate::browser::select(app, id),
        None => {
            crate::browser::open(app, url, false, false);
        }
    }
}

/// Is this tab what the pin stands for? A site's front page stands for all of
/// the site, a page further in for itself and what's below it.
fn covers(pin: &str, tab: &str) -> bool {
    let (Ok(p), Ok(t)) = (Url::parse(pin), Url::parse(tab)) else { return false };
    if p.origin() != t.origin() {
        return false;
    }
    if p.query().is_some() {
        return p.path() == t.path() && p.query() == t.query();
    }
    let dir = p.path().trim_end_matches('/');
    t.path().strip_prefix(dir).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A web address as it can stand between quotes in a shortcut.
fn address(url: &str) -> Option<String> {
    let u = Url::parse(url).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    if crate::omnibox::is_internal_str(u.as_str()) {
        return None;
    }
    // A backslash in front of the closing quote would swallow it.
    let text = u.as_str().replace('\\', "%5C").replace('"', "%22");
    (text.len() <= 900).then_some(text)
}

// ---------------------------------------------------------------- its name and icon

#[derive(serde::Serialize)]
pub struct Look {
    /// The site's own name, "" when it doesn't say.
    name: String,
    /// The best icon as the site has it (any kind of picture) ...
    icon: Vec<u8>,
    /// ... or written out in the page itself (data:).
    src: String,
}

const ASK_PAGE: &str = r#"(() => {
  const meta = (q) => (document.querySelector(q) || {}).content || "";
  const icons = [...document.querySelectorAll("link[rel~='icon' i], link[rel='apple-touch-icon' i], link[rel='apple-touch-icon-precomposed' i]")].slice(0, 40);
  return JSON.stringify({
    name: String(meta("meta[property='og:site_name']") || meta("meta[name='application-name']") || meta("meta[name='apple-mobile-web-app-title']")).slice(0, 200),
    icons: icons.map((l) => ({ url: String(l.href), sizes: String(l.getAttribute("sizes") || "").slice(0, 100), apple: /apple/i.test(l.rel), svg: /svg/i.test(l.type) || /\.svg($|\?)/i.test(l.href) })),
  });
})()"#;

/// How good an icon will look: its size, up to what Windows ever shows.
fn worth(i: &Value) -> u32 {
    let size = i["sizes"].as_str().unwrap_or("").to_ascii_lowercase().split_whitespace().filter_map(|s| s.split('x').next()?.parse::<u32>().ok()).max();
    match size {
        Some(n) => n.min(256),
        None if i["svg"] == true => 200,
        None if i["apple"] == true => 180,
        None => 32,
    }
}

/// The site's name and icon, asked from its open page. Not on the main thread.
pub fn look<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<Look, String> {
    let (url, favicon) = tab(app, id)?;
    let page = app
        .get_webview(&crate::tab::label(id))
        .and_then(|wv| {
            let ask = serde_json::json!({ "expression": ASK_PAGE, "returnByValue": true });
            crate::webview2::cdp(&wv, "Runtime.evaluate", ask.to_string(), Duration::from_secs(3)).ok()
        })
        .and_then(|j| serde_json::from_str::<Value>(&j).ok())
        .and_then(|v| serde_json::from_str::<Value>(v["result"]["value"].as_str()?).ok())
        .unwrap_or_default();
    let mut icons: Vec<Value> = page["icons"].as_array().cloned().unwrap_or_default();
    icons.sort_by_key(|i| std::cmp::Reverse(worth(i)));
    let mut from: Vec<String> = icons.iter().filter_map(|i| i["url"].as_str()).take(3).map(String::from).collect();
    from.push(favicon);
    if let Ok(u) = Url::parse(&url).and_then(|u| u.join("/favicon.ico")) {
        from.push(u.into());
    }
    let mut look = Look { name: tidy(page["name"].as_str().unwrap_or(""), 40), icon: vec![], src: String::new() };
    for f in from {
        if f.starts_with("data:image/") && (f.len() as u64) < MAX_ICON {
            look.src = f;
            break;
        }
        if let Some(bytes) = fetch(&f) {
            look.icon = bytes;
            break;
        }
    }
    Ok(look)
}

/// The tab's address and icon. Private tabs leave nothing behind, so no pins.
fn tab<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<(String, String), String> {
    crate::browser::with(app, |b| b.get(id).filter(|t| !t.private).map(|t| (t.url.clone(), t.favicon.clone())))
        .filter(|(u, _)| address(u).is_some())
        .ok_or_else(|| "Only websites can go in the taskbar.".into())
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(5)))
        .user_agent("Mozilla/5.0")
        .build()
        .into();
    let bytes = agent.get(url).call().ok()?.body_mut().with_config().limit(MAX_ICON).read_to_vec().ok()?;
    is_picture(&bytes).then_some(bytes)
}

/// A picture the interface can draw, not a page saying "not found".
fn is_picture(b: &[u8]) -> bool {
    let svg = || {
        let start = String::from_utf8_lossy(&b[..b.len().min(2000)]).to_ascii_lowercase();
        start.contains("<svg") && !start.contains("<html")
    };
    b.starts_with(b"\x89PNG") || b.starts_with(b"\0\0\x01\0") || b.starts_with(b"\xFF\xD8\xFF") || b.starts_with(b"GIF8") || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP")) || svg()
}

fn tidy(text: &str, max: usize) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect::<String>().trim().to_string()
}

/// A name Windows takes for a file.
fn file_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let safe = tidy(&safe, 60).trim_matches(['.', ' ']).to_string();
    let stem = safe.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "" | "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if device { format!("Site {safe}").trim().to_string() } else { safe }
}

/// Square PNGs (the interface draws them) into one Windows icon.
fn ico(pngs: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut all = vec![];
    for p in pngs {
        let size = |at: usize| Some(u32::from_be_bytes(p.get(at..at + 4)?.try_into().ok()?));
        let ok = p.starts_with(b"\x89PNG\r\n\x1a\n") && p.get(12..16) == Some(b"IHDR") && p.len() as u64 <= MAX_ICON;
        let (w, h) = (size(16)?, size(20)?);
        if !ok || w != h || !(16..=256).contains(&w) {
            return None;
        }
        all.push((w, p));
    }
    if all.is_empty() || all.len() > 12 {
        return None;
    }
    let mut out = vec![0, 0, 1, 0, all.len() as u8, 0];
    let mut at = 6 + 16 * all.len();
    for (w, p) in &all {
        let side = if *w == 256 { 0 } else { *w as u8 };
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((p.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += p.len();
    }
    all.iter().for_each(|(_, p)| out.extend(*p));
    Some(out)
}

/// The pin's own name for Windows: one per profile and address.
fn app_id(profile: &str, url: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(format!("{profile}\n{url}"));
    format!("app.seek.site.{}", hash.iter().take(10).map(|b| format!("{b:02x}")).collect::<String>())
}

// ---------------------------------------------------------------- pinning

/// Pins a tab's site (`whole`) or exactly its page. `icons`: base64 PNGs.
/// Waits until you answered Windows. Not on the main thread.
#[cfg(windows)]
pub fn pin<R: Runtime>(app: &AppHandle<R>, id: u64, name: &str, whole: bool, icons: &[String]) -> Result<&'static str, String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    let (mut url, _) = tab(app, id)?;
    if whole {
        url = Url::parse(&url).and_then(|u| u.join("/")).map_err(|e| e.to_string())?.into();
    }
    let url = address(&url).ok_or("This address is too long for a shortcut. Pin the whole site instead.")?;
    let name = file_name(name);
    let pngs: Option<Vec<Vec<u8>>> = icons.iter().map(|i| crate::import::base64(i)).collect();
    let icon = pngs.and_then(|p| ico(&p)).ok_or("The site's icon couldn't be used.")?;
    let profile = crate::profiles::current();
    let dir = crate::bench::data_dir().or_else(crate::profiles::root).ok_or("Seek's folder isn't there.")?.join("taskbar");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{}.ico", app_id(profile, &url)));
    std::fs::write(&file, icon).map_err(|e| format!("Couldn't save the icon: {e}"))?;

    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Windows is still asking about the last one.".into());
    }
    let code = std::env::current_exe().and_then(|exe| {
        let mut child = std::process::Command::new(exe).args([PIN, profile, &url, &name]).arg(&file).spawn()?;
        // Seek is in front, so it can hand that on; Windows only asks for the program in front.
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
        child.wait()
    });
    BUSY.store(false, Ordering::SeqCst);
    match code.map_err(|e| e.to_string())?.code() {
        Some(PINNED) => Ok("pinned"),
        Some(ALREADY) => Ok("already"),
        Some(DECLINED) => Ok("declined"),
        Some(CLOSED) => Ok("closed"),
        _ => Err("Windows wouldn't let Seek make the shortcut.".into()),
    }
}

#[cfg(not(windows))]
pub fn pin<R: Runtime>(_: &AppHandle<R>, _: u64, _: &str, _: bool, _: &[String]) -> Result<&'static str, String> {
    Err("Only Windows has this.".into())
}

/// `seek.exe --pin-site <profile> <address> <name> <icon file>`: the small second Seek.
#[cfg(windows)]
pub fn helper(args: &[String]) -> i32 {
    let [profile, url, name, icon] = args.get(2..).unwrap_or_default() else { return 1 };
    let Some(url) = address(url) else { return 1 };
    imp::run(profile, &url, &file_name(name), std::path::Path::new(icon)).unwrap_or_else(|e| {
        eprintln!("seek: pin: {e}");
        1
    })
}

/// Started by a pin while no Seek was open, Seek would stand under that pin in
/// the taskbar, all of it: Windows hands a shortcut's name on to the program.
/// So it takes its own again (the one the installer gives Seek's shortcuts).
#[cfg(windows)]
pub fn own_name() {
    let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows::core::w!("app.seek.browser")) };
}

#[cfg(windows)]
mod imp {
    use super::{app_id, ALREADY, CLOSED, DECLINED, PINNED, SITE};
    use std::cell::{Cell, RefCell};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};
    use windows::core::{w, Interface, Result, HRESULT, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
    use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource};
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
    use windows::Win32::UI::Controls::*;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    use windows::Win32::UI::Shell::{
        FOLDERID_Programs, IShellItem, IShellLinkW, SHChangeNotify, SHCreateItemFromParsingName, SHGetKnownFolderPath, SetCurrentProcessExplicitAppUserModelID, ShellLink, KF_FLAG_CREATE, SHCNE_CREATE,
        SHCNF_PATHW,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::UI::Shell::TaskbarManager;
    use windows_future::{AsyncStatus, IAsyncOperation};

    enum Step {
        /// Until Windows has seen the new shortcut.
        Waiting,
        /// Is it in the taskbar already?
        Looking(TaskbarManager, IAsyncOperation<bool>),
        /// Windows asks you.
        Asking(IAsyncOperation<bool>),
        /// Windows won't ask: you do it by hand.
        ByHand,
    }

    struct Dialog {
        id: String,
        command: String,
        name: String,
        icon: PathBuf,
        small: HICON,
        big: HICON,
        step: RefCell<Step>,
        since: Cell<Instant>,
        result: Cell<i32>,
    }

    pub fn run(profile: &str, url: &str, name: &str, icon: &Path) -> Result<i32> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let id = app_id(profile, url);
            SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&id))?;
            let exe = std::env::current_exe().unwrap_or_default();
            // `address` left no quotes in the url; a profile's id is letters and digits.
            let args = format!("--profile {profile} {SITE} \"{url}\"");
            let (link, new) = shortcut(&exe, &args, name, icon, &id)?;

            let load = |side: i32| LoadImageW(None, &HSTRING::from(icon), IMAGE_ICON, side, side, LR_LOADFROMFILE).map(|h| HICON(h.0)).unwrap_or_default();
            let d = Dialog {
                id,
                command: format!("\"{}\" {args}", exe.display()),
                name: name.into(),
                icon: icon.into(),
                small: load(GetSystemMetrics(SM_CXSMICON)),
                big: load(GetSystemMetrics(SM_CXICON)),
                step: RefCell::new(Step::Waiting),
                since: Cell::new(Instant::now()),
                result: Cell::new(CLOSED),
            };
            let (title, head) = (HSTRING::from(name), HSTRING::from(format!("Pin {name} to the taskbar")));
            let mut c = TASKDIALOGCONFIG {
                cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
                dwFlags: TDF_USE_HICON_MAIN | TDF_CALLBACK_TIMER | TDF_ALLOW_DIALOG_CANCELLATION,
                dwCommonButtons: TDCBF_CLOSE_BUTTON,
                pszWindowTitle: PCWSTR(title.as_ptr()),
                pszMainInstruction: PCWSTR(head.as_ptr()),
                pszContent: w!("Windows asks you in a moment. Choose Yes."),
                pfCallback: Some(callback),
                lpCallbackData: &d as *const Dialog as isize,
                ..Default::default()
            };
            c.Anonymous1.hMainIcon = d.big;
            TaskDialogIndirect(&c, None, None, None)?;
            // You said no: nothing stays behind (unless it was there before).
            if d.result.get() == DECLINED && new {
                let _ = std::fs::remove_file(link);
                let _ = std::fs::remove_file(icon);
            }
            Ok(d.result.get())
        }
    }

    /// Makes the shortcut in the Start menu. The one this site has already is
    /// written again; one of the same name for another site is left alone.
    unsafe fn shortcut(exe: &Path, args: &str, name: &str, icon: &Path, id: &str) -> Result<(PathBuf, bool)> {
        let raw = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_CREATE, None)?;
        let programs = raw.to_string();
        CoTaskMemFree(Some(raw.0 as _));
        let dir = PathBuf::from(programs.unwrap_or_default()).join("Seek sites");
        std::fs::create_dir_all(&dir)?;
        let mut path = dir.join(format!("{name}.lnk"));
        let mut n = 1;
        while path.exists() && owner(&path).as_deref() != Some(id) {
            n += 1;
            path = dir.join(format!("{name} ({n}).lnk"));
        }
        let new = !path.exists();
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe))?;
        link.SetArguments(&HSTRING::from(args))?;
        link.SetDescription(&HSTRING::from(name))?;
        link.SetIconLocation(&HSTRING::from(icon), 0)?;
        if let Some(dir) = exe.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir))?;
        }
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id))?;
        store.Commit()?;
        let file = HSTRING::from(path.as_path());
        link.cast::<IPersistFile>()?.Save(&file, true)?;
        SHChangeNotify(SHCNE_CREATE, SHCNF_PATHW, Some(file.as_ptr() as _), None);
        Ok((path, new))
    }

    /// The name for Windows a shortcut carries.
    unsafe fn owner(path: &Path) -> Option<String> {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
        link.cast::<IPropertyStore>().ok()?.GetValue(&PKEY_AppUserModel_ID).ok().map(|v| v.to_string())
    }

    unsafe extern "system" fn callback(hwnd: HWND, msg: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, data: isize) -> HRESULT {
        let d = &*(data as *const Dialog);
        if msg == TDN_CREATED {
            // Its own icon in the taskbar, and pinned by hand it becomes the same pin.
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(d.small.0 as isize)));
            SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(d.big.0 as isize)));
            if let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(hwnd) {
                let icon = format!("{},0", d.icon.display());
                for (key, value) in [
                    (&PKEY_AppUserModel_RelaunchCommand, &d.command),
                    (&PKEY_AppUserModel_RelaunchDisplayNameResource, &d.name),
                    (&PKEY_AppUserModel_RelaunchIconResource, &icon),
                    (&PKEY_AppUserModel_ID, &d.id), // last: it makes the others count
                ] {
                    let _ = store.SetValue(key, &PROPVARIANT::from(value.as_str()));
                }
            }
            let _ = SetForegroundWindow(hwnd);
        } else if msg == TDN_TIMER {
            tick(hwnd, d);
        }
        S_OK
    }

    unsafe fn tick(hwnd: HWND, d: &Dialog) {
        let waited = d.since.get().elapsed();
        // Windows can run other messages (this timer too) while it is asked.
        let Ok(mut step) = d.step.try_borrow_mut() else { return };
        let next = match &*step {
            Step::Waiting => {
                let seen = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("shell:AppsFolder\\{}", d.id)), None).is_ok();
                if !seen && waited < Duration::from_secs(5) {
                    return;
                }
                let look = TaskbarManager::GetDefault().and_then(|t| {
                    let allowed = t.IsSupported()? && t.IsPinningAllowed()?;
                    eprintln!("seek: pin: start menu {seen}, allowed {allowed}");
                    if !allowed {
                        return Ok(Step::ByHand);
                    }
                    let op = t.IsCurrentAppPinnedAsync()?;
                    Ok(Step::Looking(t, op))
                });
                look.unwrap_or_else(|e| by_hand(&e))
            }
            Step::Looking(t, op) => match answer(op) {
                None if waited < Duration::from_secs(5) => return,
                Some(Ok(true)) => return close(hwnd, d, ALREADY),
                _ => t.RequestPinCurrentAppAsync().map(Step::Asking).unwrap_or_else(|e| by_hand(&e)),
            },
            Step::Asking(op) => match answer(op) {
                None => return,
                Some(Ok(true)) => return close(hwnd, d, PINNED),
                // A no faster than anyone can press it is Windows', not yours.
                Some(Ok(false)) if waited > Duration::from_millis(1200) => return close(hwnd, d, DECLINED),
                Some(Ok(false)) => Step::ByHand,
                Some(Err(e)) => by_hand(&e),
            },
            Step::ByHand => return,
        };
        if matches!(next, Step::ByHand) {
            let how = HSTRING::from(format!("Right-click the {} icon in the taskbar now, choose \"Pin to taskbar\", then close this.", d.name));
            SendMessageW(hwnd, TDM_SET_ELEMENT_TEXT.0 as u32, Some(WPARAM(TDE_CONTENT.0 as usize)), Some(LPARAM(how.as_ptr() as isize)));
        }
        *step = next;
        d.since.set(Instant::now());
    }

    fn by_hand(e: &windows::core::Error) -> Step {
        eprintln!("seek: pin: Windows won't ask: {e}");
        Step::ByHand
    }

    /// None: not answered yet.
    fn answer(op: &IAsyncOperation<bool>) -> Option<Result<bool>> {
        match op.Status() {
            Ok(AsyncStatus::Started) => None,
            Ok(_) => Some(op.GetResults()),
            Err(e) => Some(Err(e)),
        }
    }

    unsafe fn close(hwnd: HWND, d: &Dialog, result: i32) {
        d.result.set(result);
        let _ = PostMessageW(Some(hwnd), TDM_CLICK_BUTTON.0 as u32, WPARAM(IDCLOSE.0 as usize), LPARAM(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_a_pin_is_a_pin() {
        assert_eq!(asked(&args(&["seek", "--profile", "main", "--site", "https://a.b/c"])).as_deref(), Some("https://a.b/c"));
        assert_eq!(asked(&args(&["seek", "https://a.b/", "--site", "https://a.b/c"])), None);
        assert_eq!(asked(&args(&["seek", "--profile", "main", "https://a.b/c"])), None);
        assert_eq!(asked(&args(&["seek", "--profile", "main", "--site", "file:///c:/x"])), None);
        assert_eq!(asked(&args(&["seek", "--profile", "main", "--site", "http://tauri.localhost/index.html"])), None);
    }

    #[test]
    fn nothing_leaves_the_quotes() {
        for u in ["https://a.b/?q=\" --x \"", "https://a.b/?q=\\", "https://a.b/#\"\\", "https://a.b/a b?c d#e f"] {
            let a = address(u).unwrap();
            assert!(!a.contains(['"', '\\', ' ']), "{a}");
        }
        assert_eq!(address(&format!("https://a.b/{}", "x".repeat(1000))), None);
        assert_eq!(address("javascript:alert(1)"), None);
    }

    #[test]
    fn a_pin_finds_its_tab() {
        assert!(covers("https://www.youtube.com/", "https://www.youtube.com/watch?v=1"));
        assert!(!covers("https://www.youtube.com/", "https://music.youtube.com/"));
        assert!(covers("https://a.b/docs", "https://a.b/docs/x"));
        assert!(!covers("https://a.b/docs", "https://a.b/docs2"));
        assert!(covers("https://a.b/watch?v=1", "https://a.b/watch?v=1#t"));
        assert!(!covers("https://a.b/watch?v=1", "https://a.b/watch?v=2"));
    }

    #[test]
    fn names_windows_takes() {
        assert_eq!(file_name("AC/DC: \"Live\" | YouTube"), "AC DC Live YouTube");
        assert_eq!(file_name("con"), "Site con");
        assert_eq!(file_name("..."), "Site");
        assert_eq!(file_name("web.de"), "web.de");
    }

    #[test]
    fn icons_in_one_file() {
        let png = |w: u32| {
            let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            p.extend(w.to_be_bytes());
            p.extend(w.to_be_bytes());
            p.extend([w as u8; 9]);
            p
        };
        let out = ico(&[png(32), png(256)]).unwrap();
        assert_eq!(&out[..8], &[0, 0, 1, 0, 2, 0, 32, 32]);
        assert_eq!(out[22], 0); // 256
        let at = u32::from_le_bytes(out[34..38].try_into().unwrap()) as usize;
        assert_eq!(&out[at..], &png(256)[..]);
        assert!(ico(&[b"GIF89a".to_vec()]).is_none());
        assert!(ico(&[png(512)]).is_none());
        assert!(ico(&[]).is_none());
    }

    #[test]
    fn the_best_icon_wins() {
        let i = |sizes: &str, apple: bool, svg: bool| worth(&serde_json::json!({ "sizes": sizes, "apple": apple, "svg": svg }));
        assert!(i("192x192", false, false) > i("", true, false));
        assert!(i("", false, true) > i("32x32 48X48", false, false));
        assert!(i("", true, false) > i("", false, false));
        assert!(is_picture(b"<?xml version='1.0'?><svg/>") && !is_picture(b"<!doctype html><html><svg>"));
    }
}

// "Is it you?" before Seek shows a saved password or a whole card number:
// Windows Hello or its PIN, Touch ID or the Mac's password. A good answer
// counts for a few minutes. Filling passwords in on their sites doesn't ask.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Runtime;

const LASTS: Duration = Duration::from_secs(5 * 60);
static SEEN: Mutex<Option<Instant>> = Mutex::new(None);
/// One question at a time.
static ASKING: Mutex<()> = Mutex::new(());

/// What the system said.
#[cfg_attr(target_os = "linux", allow(dead_code))]
enum Answer {
    Yes,
    No,
    /// This computer has nothing to ask with (no PIN set up).
    Cannot,
}

/// Waits for you: never on the main thread. `why` ends "Seek wants to ...".
pub fn confirm<R: Runtime>(window: &tauri::Window<R>, why: &str) -> Result<(), String> {
    if !crate::settings::get().ask_owner {
        return Ok(());
    }
    asked(window, why)
}

/// The same for turning the question itself off.
pub fn asked<R: Runtime>(window: &tauri::Window<R>, why: &str) -> Result<(), String> {
    // A test copy has nobody to answer, and no real passwords.
    if crate::bench::data_dir().is_some() && std::env::var_os("SEEK_TEST_OWNER").is_none() {
        return Ok(());
    }
    let _one = ASKING.lock().unwrap_or_else(|e| e.into_inner());
    if SEEN.lock().unwrap().is_some_and(|t| t.elapsed() < LASTS) {
        return Ok(());
    }
    match ask(window, why) {
        Answer::Yes => {
            *SEEN.lock().unwrap() = Some(Instant::now());
            Ok(())
        }
        Answer::Cannot => Ok(()),
        Answer::No => Err("Not shown: it wasn't confirmed that it's you.".into()),
    }
}

/// Can this computer ask? (Settings says what is missing if not.)
#[cfg(windows)]
pub fn can_ask() -> bool {
    use windows::Security::Credentials::UI::{UserConsentVerifier, UserConsentVerifierAvailability as A};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // Busy: another program is asking; that is not "there is no PIN".
    UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.join()).is_ok_and(|a| matches!(a, A::Available | A::DeviceBusy))
}

#[cfg(windows)]
fn ask<R: Runtime>(window: &tauri::Window<R>, why: &str) -> Answer {
    use windows::Security::Credentials::UI::{UserConsentVerificationResult as R2, UserConsentVerifier};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
    if !can_ask() {
        return Answer::Cannot;
    }
    let Ok(hwnd) = window.hwnd() else { return Answer::No };
    let said = windows_core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
        // SAFETY: the window is one of Seek's own and stays while its command runs.
        .and_then(|f| unsafe { f.RequestVerificationForWindowAsync::<windows_future::IAsyncOperation<R2>>(HWND(hwnd.0 as _), &windows_core::HSTRING::from(format!("Seek wants to {why}."))) })
        .and_then(|op| op.join());
    if said.is_ok_and(|r| r == R2::Verified) { Answer::Yes } else { Answer::No }
}

#[cfg(target_os = "macos")]
fn context() -> objc2::rc::Retained<objc2_local_authentication::LAContext> {
    unsafe { objc2_local_authentication::LAContext::new() }
}

#[cfg(target_os = "macos")]
pub fn can_ask() -> bool {
    unsafe { context().canEvaluatePolicy_error(objc2_local_authentication::LAPolicy::DeviceOwnerAuthentication) }.is_ok()
}

#[cfg(target_os = "macos")]
fn ask<R: Runtime>(_: &tauri::Window<R>, why: &str) -> Answer {
    if !can_ask() {
        return Answer::Cannot;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let done = block2::RcBlock::new(move |ok: objc2::runtime::Bool, _: *mut objc2_foundation::NSError| {
        let _ = tx.send(ok.as_bool());
    });
    let c = context();
    // macOS writes "Seek is trying to" in front itself.
    unsafe { c.evaluatePolicy_localizedReason_reply(objc2_local_authentication::LAPolicy::DeviceOwnerAuthentication, &objc2_foundation::NSString::from_str(why), &done) };
    if rx.recv_timeout(Duration::from_secs(120)) == Ok(true) { Answer::Yes } else { Answer::No }
}

/// Linux has no question of this kind that every desktop knows.
#[cfg(target_os = "linux")]
pub fn can_ask() -> bool {
    false
}

#[cfg(target_os = "linux")]
fn ask<R: Runtime>(_: &tauri::Window<R>, _: &str) -> Answer {
    Answer::Cannot
}

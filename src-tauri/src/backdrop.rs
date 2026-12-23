// Windows paints its glass (Acrylic, Mica) only behind the window in use. In
// any other window it becomes one flat, darker colour: the column went dark
// when you clicked into another app and light again when you came back.
// The frame is told it is still in use; Seek itself still hears the truth.

use tauri::{Runtime, Window};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_NCACTIVATE};

const ID: usize = 0x5EEC;

/// `on`: this window has Windows' glass behind it.
pub fn stay_lit<R: Runtime>(w: &Window<R>, on: bool) {
    let w2 = w.clone();
    // A window's messages belong to the thread that made it.
    let _ = w.run_on_main_thread(move || {
        if let Ok(h) = w2.hwnd() {
            let h = HWND(h.0 as *mut _);
            unsafe {
                // Again with the same id: only `on` changes.
                let _ = SetWindowSubclass(h, Some(on_message), ID, on as usize);
                // Glass turned on from another window: this one already stopped being in use.
                if on {
                    lit(h);
                }
            }
        }
    });
}

/// -1: nothing of the frame is drawn again, Seek has none.
unsafe fn lit(h: HWND) {
    DefWindowProcW(h, WM_NCACTIVATE, WPARAM(1), LPARAM(-1));
}

unsafe extern "system" fn on_message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, on: usize) -> LRESULT {
    let done = DefSubclassProc(h, msg, wp, lp);
    if msg == WM_NCACTIVATE && wp.0 == 0 && on != 0 {
        lit(h);
    }
    done
}

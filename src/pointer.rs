//! Hearing from Windows that the mouse moved again, once it has been still.
//!
//! A few things follow the pointer while it's not over Nookly: the mascot's
//! eyes, a notch that lets clicks through, a taskbar that slides out at the
//! screen's edge. They look where it is a few times a second, but only while
//! it moves. When it has been still for a moment they stop, and ask Windows
//! to say when there's any mouse input (WM_INPUT). At the first word from it
//! that's switched off again, so a moving mouse isn't listened to.
//!
//! Only that there was input is used: no position, button or key is read.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::*;

static LISTENING: AtomicBool = AtomicBool::new(false);

pub fn listening() -> bool {
    LISTENING.load(Ordering::Relaxed)
}

/// Tell `hwnd` (WM_INPUT) when the mouse is used. True: it will.
pub fn listen(hwnd: HWND) -> bool {
    if !LISTENING.swap(true, Ordering::Relaxed) && !register(RIDEV_INPUTSINK, hwnd) {
        LISTENING.store(false, Ordering::Relaxed);
    }
    listening()
}

/// Enough. True if it was listening.
pub fn stop() -> bool {
    let was = LISTENING.swap(false, Ordering::Relaxed);
    if was {
        register(RIDEV_REMOVE, HWND::default());
    }
    was
}

fn register(flags: RAWINPUTDEVICE_FLAGS, hwnd: HWND) -> bool {
    // Generic desktop, mouse.
    let dev = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: hwnd };
    unsafe { RegisterRawInputDevices(&[dev], std::mem::size_of::<RAWINPUTDEVICE>() as u32) }.is_ok()
}

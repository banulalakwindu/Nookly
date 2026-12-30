//! The number on the bell: notifications that arrived since the
//! notification centre was last opened.
//!
//! Only counted: their text, sender and app are never read. Windows doesn't
//! tell an ordinary app about new ones, but its notification files change
//! with each: the list is asked for only then.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU32, Ordering};
use std::time::Duration;

use nookly_core::watch::{self, Bell, Notes, Woke};

use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sent to the bar when the count changed.
pub const WM_UNREAD: u32 = WM_APP + 41;
const SEEN_FILE: &str = "taskbar_seen.txt";

static COUNT: AtomicU32 = AtomicU32::new(0);
static SEEN: AtomicI64 = AtomicI64::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
/// Rung when the bell goes on the bar.
static CALL: std::sync::LazyLock<Bell> = std::sync::LazyLock::new(Bell::new);
static BAR: AtomicIsize = AtomicIsize::new(0);

fn now() -> i64 {
    let f = unsafe { GetSystemTimeAsFileTime() };
    ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64
}

/// The pictures' number.
pub fn demo(n: u32) {
    COUNT.store(n, Ordering::Relaxed);
}

pub fn count() -> u32 {
    COUNT.load(Ordering::Relaxed)
}

/// Opened: nothing is new any more.
pub fn mark_seen() {
    let t = now();
    SEEN.store(t, Ordering::Relaxed);
    COUNT.store(0, Ordering::Relaxed);
    nookly_core::store::write(SEEN_FILE, &t.to_string());
}

/// How many of these times (100 ns since 1601) are after `seen`.
fn newer(times: impl Iterator<Item = i64>, seen: i64) -> u32 {
    times.filter(|&t| t > seen).count() as u32
}

/// The screen is back (or off): look now.
pub fn look() {
    CALL.ring();
}

/// Count while the bell is on the bar.
pub fn enable(bar: HWND, on: bool) {
    BAR.store(bar.0 as isize, Ordering::Relaxed);
    if ON.swap(on, Ordering::Relaxed) == on {
        return;
    }
    if !on {
        COUNT.store(0, Ordering::Relaxed);
        return;
    }
    AGAIN.store(true, Ordering::Relaxed);
    CALL.ring();
    if !STARTED.swap(true, Ordering::Relaxed) {
        // The first time, what's already there isn't new.
        match nookly_core::store::read(SEEN_FILE).trim().parse() {
            Ok(t) => SEEN.store(t, Ordering::Relaxed),
            Err(_) => mark_seen(),
        }
        std::thread::spawn(watch);
    }
}

fn watch() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut listener: Option<UserNotificationListener> = None;
    let mut notes = Notes::default();
    // Changed: once more a little later (that can come before the list has
    // the new one).
    let mut again = false;
    loop {
        if !ON.load(Ordering::Relaxed) {
            watch::wait(&CALL, u32::MAX);
        } else if again {
            std::thread::sleep(Duration::from_millis(1500));
            again = false;
        } else if !AGAIN.swap(false, Ordering::Relaxed) {
            again = notes.wait(&CALL, 2000) == Woke::Changed;
            // (Several writes for each one.)
            std::thread::sleep(Duration::from_millis(200));
        }
        if !ON.load(Ordering::Relaxed) {
            continue;
        }
        if listener.is_none() {
            listener = UserNotificationListener::Current().ok();
        }
        let Some(l) = listener.as_ref() else { continue };
        // Turned off in Windows' privacy settings: no number.
        if !l.GetAccessStatus().is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed) {
            continue;
        }
        let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()) else { continue };
        let n = newer(list.into_iter().filter_map(|n| n.CreationTime().ok()).map(|t| t.UniversalTime), SEEN.load(Ordering::Relaxed));
        if COUNT.swap(n, Ordering::Relaxed) != n {
            unsafe {
                let _ = PostMessageW(Some(HWND(BAR.load(Ordering::Relaxed) as *mut _)), WM_UNREAD, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_newer_count() {
        assert_eq!(super::newer([1, 5, 9, 12].into_iter(), 5), 2);
        assert_eq!(super::newer([].into_iter(), 5), 0);
    }
}

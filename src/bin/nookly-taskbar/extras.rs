//! Small things of the bar, each with a switch of its own (Settings >
//! Taskbar > General), all off to start with: a solid bar while a window is
//! maximized, the wheel over an app for its volume. Switched off they do
//! nothing at all.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

use nookly_core::barcfg::{self, Style};
use nookly_core::gfx::*;
use nookly_core::ui::Ui;
use nookly_core::volume;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::{Bar, apps};

// ------------------------------------------------------------ a solid bar

/// A window was maximized, or isn't any more: look which screens have one.
pub static LOOK: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The front window's moves (heard of only while a bar can turn solid):
    /// the hook, and the window's state when last looked at.
    static HOOK: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static WAS: Cell<(isize, bool, isize)> = const { Cell::new((0, false, 0)) };
}

fn state(h: HWND) -> (isize, bool, isize) {
    unsafe { (h.0 as isize, IsZoomed(h).as_bool() && !IsIconic(h).as_bool(), MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize) }
}

/// Hear when the front window is maximized (Windows only tells that a
/// window's place changed). Of its thread alone: hearing all of them would
/// wake the bar with every move of the pointer.
pub fn hear_places(on: bool) {
    ON.set(on);
    follow_front(if on { unsafe { GetForegroundWindow() } } else { HWND::default() });
}

pub fn follow_front(h: HWND) {
    unsafe {
        if let Some(old) = HOOK.take() {
            let _ = UnhookWinEvent(old);
        }
        if !ON.get() || h.is_invalid() {
            return;
        }
        WAS.set(state(h));
        LOOK.store(true, Relaxed);
        let mut pid = 0u32;
        let thread = GetWindowThreadProcessId(h, Some(&mut pid));
        if thread != 0 && pid != std::process::id() {
            HOOK.set(Some(SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_place), pid, thread, WINEVENT_OUTOFCONTEXT)));
        }
    }
}

unsafe extern "system" fn on_place(_: HWINEVENTHOOK, _: u32, h: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object != OBJID_WINDOW.0 || id_child != 0 || h.0 as isize != WAS.get().0 {
        return;
    }
    let now = state(h);
    if now != WAS.replace(now) {
        LOOK.store(true, Relaxed);
    }
}

/// Which styles can turn solid (the others are along the edge already).
pub fn can_solid(st: &nookly_core::store::Settings, style: Style) -> bool {
    matches!(style, Style::Islands | Style::Floating | Style::Bare) && barcfg::flag(st, "bar_solid", false)
}

impl Bar {
    pub fn can_solid(&self) -> bool {
        can_solid(&self.settings, self.shape.style)
    }

    /// Is a window maximized on this screen? (One of those with a button
    /// on the taskbar, on the desktop you're on.)
    fn maximized_here(&self, m: HMONITOR) -> bool {
        self.apps.list.iter().flat_map(|a| &a.windows).any(|&h| unsafe { IsZoomed(h).as_bool() && !IsIconic(h).as_bool() && MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == m })
    }

    pub fn look_solid(&mut self) {
        let on = self.can_solid() && if crate::sample() { self.solid() } else { self.maximized_here(self.monitor()) };
        self.set_solid(on);
    }
}

// ------------------------------------------------------------ the wheel

/// Does the wheel change the volume here (else it scrolls, or nothing)?
/// Over an app; where its section scrolls, with Ctrl.
pub fn wheel_is_volume(on: bool, app: bool, scrolls: bool, ctrl: bool) -> bool {
    on && app && (ctrl || !scrolls)
}

/// How long the level stays on the button.
const SHOWN: f32 = 1.4;

/// The app whose volume the wheel last changed.
pub struct Turned {
    key: String,
    at: Instant,
    list: Vec<volume::Session>,
    /// None: it has no sound.
    level: Option<f32>,
}

/// The program behind a window (behind the frame, for Windows' own apps).
fn program_of(h: HWND) -> Option<String> {
    let pid = |h: HWND| {
        let mut p = 0u32;
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut p));
        }
        p
    };
    let e = apps::exe_of(pid(h))?.to_lowercase();
    if !e.ends_with("applicationframehost.exe") {
        return Some(e);
    }
    let inner = unsafe { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) }.ok()?;
    apps::exe_of(pid(inner)).map(|e| e.to_lowercase())
}

impl Bar {
    /// The wheel over the bar: true when it was for an app's volume.
    pub fn wheel_volume(&mut self, notches: f32, ctrl: bool) -> bool {
        use crate::items::APP;
        if !barcfg::flag(&self.settings, "bar_wheel", false) || !(0.0..self.h).contains(&self.mouse.1) {
            return false;
        }
        let id = self.hit_at(self.mouse.0, self.mouse.1);
        let app = id.filter(|i| (APP..APP + 900).contains(i)).and_then(|i| self.apps.list.get((i - APP) as usize)).cloned();
        if !wheel_is_volume(true, app.is_some(), self.scrolls_at(self.mouse.0).is_some(), ctrl) {
            return false;
        }
        let Some(app) = app else { return false };
        if self.turned.as_ref().is_none_or(|t| t.key != app.key) {
            let mut exes: Vec<String> = app.windows.iter().filter_map(|&h| program_of(h)).chain(app.target.clone()).collect();
            exes.dedup();
            let all = if crate::sample() { Vec::new() } else { volume::device().map(|d| volume::sessions(&d)).unwrap_or_default() };
            let list = all.into_iter().filter(|s| s.exe.as_ref().is_some_and(|e| exes.contains(&e.to_lowercase()))).collect();
            self.turned = Some(Turned { key: app.key, at: Instant::now(), list, level: crate::sample().then_some(0.6) });
        }
        if let Some(t) = self.turned.as_mut() {
            t.at = Instant::now();
            t.level = if crate::sample() { t.level.map(|l| volume::turned(l, notches)) } else { volume::turn(&t.list, notches) };
            self.dirty = true;
        }
        true
    }

    /// The level goes again; how long until then (ms).
    pub fn step_turned(&mut self) {
        if self.turned.as_ref().is_some_and(|t| t.at.elapsed().as_secs_f32() >= SHOWN) {
            self.turned = None;
            self.dirty = true;
        }
    }

    pub fn turned_in(&self) -> Option<u32> {
        self.turned.as_ref().map(|t| ((SHOWN - t.at.elapsed().as_secs_f32()).max(0.0) * 1000.0) as u32 + 2)
    }

    /// The level on the app's button, in the place of the line under it.
    /// False: there's none to show.
    pub fn draw_turned(&self, ui: &mut Ui, t: Rect, key: &str) -> bool {
        let Some(level) = self.turned.as_ref().filter(|v| v.key == key).and_then(|v| v.level) else { return false };
        let track = Rect::new(t.x + 5.0, t.b() - 4.5, t.w - 10.0, 4.0);
        ui.fill_rr(track, 2.0, col::TEXT.with_a(0.2));
        if level > 0.0 {
            ui.fill_rr(Rect::new(track.x, track.y, (track.w * level).max(4.0), track.h), 2.0, col::ACCENT);
        }
        let label = format!("{:.0}", level * 100.0);
        let w = (ui.measure(&label, 9.5, Weight::Bold) + 8.0).max(15.0);
        let b = Rect::new(t.r() - w + 1.0, t.y + 1.0, w, 15.0);
        ui.fill_rr(b.inset(-1.5), 9.0, col::NOTCH.with_a(0.55));
        ui.fill_rr(b, 7.5, col::ACCENT);
        ui.text(&label, b, 9.5, hex(0x1A1A1A), Weight::Bold, Align::Center);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_scrolls_or_turns() {
        // Off: never. On: over an app, unless it scrolls there; Ctrl always.
        assert!(!wheel_is_volume(false, true, false, true));
        assert!(wheel_is_volume(true, true, false, false));
        assert!(!wheel_is_volume(true, true, true, false));
        assert!(wheel_is_volume(true, true, true, true));
        assert!(!wheel_is_volume(true, false, false, true));
    }

    #[test]
    fn solid_only_where_there_are_gaps() {
        let mut st = nookly_core::store::Settings::load();
        st.extra.insert("bar_solid".into(), "1".into());
        let on: Vec<Style> = Style::ALL.into_iter().filter(|&s| can_solid(&st, s)).collect();
        assert_eq!(on, [Style::Islands, Style::Floating, Style::Bare]);
        st.extra.remove("bar_solid");
        assert!(!Style::ALL.into_iter().any(|s| can_solid(&st, s)));
    }

    /// With a window of another program (its handle in NOOKLY_TEST_WINDOW)
    /// that's maximized and put back: each time is heard, its moves aren't.
    #[test]
    #[ignore]
    fn hears_a_window_maximize() {
        let h = HWND(std::env::var("NOOKLY_TEST_WINDOW").unwrap().parse::<isize>().unwrap() as *mut _);
        ON.set(true);
        follow_front(h);
        LOOK.store(false, Relaxed);
        let (t, mut heard) = (Instant::now(), Vec::new());
        while t.elapsed().as_secs_f32() < 5.0 {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            if LOOK.swap(false, Relaxed) {
                heard.push(WAS.get().1);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(heard, [true, false]);
    }
}

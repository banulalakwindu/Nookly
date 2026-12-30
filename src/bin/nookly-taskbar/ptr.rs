//! Where the mouse is. The self-test build can walk a pretend one over a bar
//! that's being tried out (`--beside --walk`): Windows still says which
//! window is under each point, and nobody's real pointer moves.

use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn at() -> Option<POINT> {
    #[cfg(feature = "selftest")]
    if let Some(p) = walk::at() {
        return Some(p);
    }
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| p)
}

/// Say when the mouse leaves this window (WM_MOUSELEAVE, once).
pub fn track(hwnd: HWND) {
    #[cfg(feature = "selftest")]
    if walk::track(hwnd) {
        return;
    }
    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
    unsafe {
        let _ = TrackMouseEvent(&mut t);
    }
}

/// Is the mouse on a window of ours, and will Windows say when it leaves?
///
/// Between two islands the mouse is on another program's window, and Windows
/// says "left" only once that program has noticed: the mouse can be on the
/// next island by then. Asking to be told again right there is a trap: until
/// our own next move has been read Windows answers "left" at once, that's
/// answered by asking again, and as those messages come before any real
/// input, no move is ever read. So only a move asks.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Over {
    pub inside: bool,
    asked: bool,
}

impl Over {
    /// The mouse moved on it. True: ask Windows to say when it leaves.
    pub fn moved(&mut self) -> bool {
        self.inside = true;
        !std::mem::replace(&mut self.asked, true)
    }

    /// Windows says it left (`still`: it's on it all the same).
    pub fn left(&mut self, still: bool) {
        *self = Over { inside: still, asked: false };
    }
}

/// Is the mouse really on this window?
pub fn on(hwnd: HWND) -> bool {
    at().is_some_and(|p| unsafe { WindowFromPoint(p) } == hwnd)
}

/// The mouse left the bar (this many seconds ago) and it may still have to
/// slide away. After that it isn't a reason to look any more.
pub fn just_left(left: Option<f32>) -> bool {
    left.is_some_and(|s| s <= 1.0)
}

/// Auto-hide: look where the mouse is (it's hidden, or about to be)?
pub fn watches_edge(left: Option<f32>, shown: f32) -> bool {
    just_left(left) || shown < 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_bar_rests() {
        // Just left: it's about to slide away.
        assert!(just_left(Some(0.3)) && watches_edge(Some(0.3), 1.0));
        // Hidden, and left long ago: only the edge is watched, no longer
        // because of that.
        assert!(!just_left(Some(5.0)) && watches_edge(Some(5.0), 0.0));
        // Out, with nobody leaving.
        assert!(!watches_edge(None, 1.0) && !watches_edge(Some(5.0), 1.0));
    }

    #[test]
    fn a_late_leave_is_not_answered_by_asking_again() {
        let mut o = Over::default();
        assert!(o.moved() && !o.moved());
        // "Left", but it's on the next island already: still on the bar, and
        // nothing asked until it moves.
        o.left(true);
        assert!(o.inside);
        assert!(o.moved() && !o.moved());
        o.left(false);
        assert!(!o.inside && o.moved());
    }
}

#[cfg(feature = "selftest")]
pub mod walk {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    pub static LATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static AT: Mutex<Option<(i32, i32)>> = Mutex::new(None);
    static TRACKED: Mutex<isize> = Mutex::new(0);

    pub fn at() -> Option<POINT> {
        AT.lock().ok()?.map(|(x, y)| POINT { x, y })
    }

    /// The window that last took a move of the mouse, as Windows keeps it.
    static OVER: Mutex<isize> = Mutex::new(0);
    /// A move that waits (a window, the point): like real ones it comes
    /// after all posted messages.
    static MOVE: Mutex<Option<(isize, i32, i32)>> = Mutex::new(None);

    /// As Windows does: asked for a window the mouse isn't known to be on
    /// (yet), it says "left" at once.
    pub fn track(hwnd: HWND) -> bool {
        let on = at().is_some();
        if on && *OVER.lock().unwrap() != hwnd.0 as isize {
            unsafe {
                let _ = PostMessageW(Some(hwnd), crate::WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
            }
        } else if on {
            *TRACKED.lock().unwrap() = hwnd.0 as isize;
        }
        on
    }

    /// The window's thread has nothing else to do: a waiting move.
    pub fn deliver() {
        let Some((h, x, y)) = MOVE.lock().unwrap().take() else { return };
        over(h);
        unsafe {
            SendMessageW(HWND(h as *mut _), WM_MOUSEMOVE, None, Some(LPARAM(((x & 0xFFFF) | (y << 16)) as isize)));
        }
    }

    /// This window has the mouse now: the one that had it hears it left.
    fn over(h: isize) {
        let mut o = OVER.lock().unwrap();
        let was = std::mem::replace(&mut *o, h);
        let mut t = TRACKED.lock().unwrap();
        if was != h && *t != 0 && *t != h {
            unsafe {
                let _ = PostMessageW(Some(HWND(*t as *mut _)), crate::WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
            }
            *t = 0;
        }
    }

    /// The window that was pressed, until the button is up (`d`, `u`): it
    /// gets the mouse wherever it goes.
    static HELD: Mutex<isize> = Mutex::new(0);

    fn window_at(x: i32, y: i32) -> HWND {
        let held = *HELD.lock().unwrap();
        if held != 0 { HWND(held as *mut _) } else { unsafe { WindowFromPoint(POINT { x, y }) } }
    }

    /// The pointer goes to this point of the screen: what Windows would send.
    fn go(x: i32, y: i32) {
        *AT.lock().unwrap() = Some((x, y));
        unsafe {
            let under = window_at(x, y);
            let mut pid = 0u32;
            GetWindowThreadProcessId(under, Some(&mut pid));
            if pid == std::process::id() {
                let mut p = POINT { x, y };
                let _ = windows::Win32::Graphics::Gdi::ScreenToClient(under, &mut p);
                *MOVE.lock().unwrap() = Some((under.0 as isize, p.x, p.y));
                let _ = PostMessageW(Some(under), WM_NULL, WPARAM(0), LPARAM(0));
            } else {
                // Another program's: it takes the move when it gets to it
                // (`--late <ms>`).
                let h = under.0 as isize;
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(LATE.load(std::sync::atomic::Ordering::Relaxed)));
                    over(h);
                });
            }
        }
    }

    /// `x,y,ms;...`: to each point of the screen in turn (in steps of 6
    /// pixels every 8 ms when `ms` begins with "~", else at once), staying
    /// so long.
    /// (`#k` for x: the middle of the k-th part of the bar from the left,
    /// `#k+n` that far from its left end; y then counts from the bar's top.)
    pub fn start(path: &str) {
        let path = path.to_string();
        std::thread::spawn(move || {
            for s in path.split(';') {
                let p: Vec<&str> = s.split(',').collect();
                let (Some(x), Some(y), Some(ms)) = (p.first(), p.get(1).and_then(|v| v.parse::<i32>().ok()), p.get(2)) else { continue };
                let slow = ms.starts_with('~');
                let ms = ms.trim_start_matches('~').parse().unwrap_or(500);
                let Some((x, y)) = place(x, y) else { continue };
                visit(x, y, ms, slow);
                if let Some(what) = p.get(3) {
                    press(x, y, what);
                    std::thread::sleep(Duration::from_millis(ms));
                    crate::dbg_log(&format!("walk: did {what}"));
                }
            }
        });
    }

    /// `w-3`: the wheel, three notches down; `l`, `r`: a click; `d`, `u`: the
    /// button down and up; `e`: Esc. Only on a window of our own.
    fn press(x: i32, y: i32, what: &str) {
        unsafe {
            let h = window_at(x, y);
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != std::process::id() {
                return;
            }
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let at = LPARAM((((x - r.left) & 0xFFFF) | ((y - r.top) << 16)) as isize);
            let post = |m: u32, w: usize| {
                let _ = PostMessageW(Some(h), m, WPARAM(w), at);
            };
            match what {
                "l" => {
                    post(WM_LBUTTONDOWN, 0);
                    post(WM_LBUTTONUP, 0);
                }
                "d" => {
                    *HELD.lock().unwrap() = h.0 as isize;
                    post(WM_LBUTTONDOWN, 0);
                }
                "u" => {
                    post(WM_LBUTTONUP, 0);
                    *HELD.lock().unwrap() = 0;
                }
                "e" => post(WM_HOTKEY, 1),
                "r" => post(WM_RBUTTONUP, 0),
                w => {
                    let n: i32 = w.trim_start_matches('w').parse().unwrap_or(0);
                    post(WM_MOUSEWHEEL, (((n * 120) & 0xFFFF) as usize) << 16);
                }
            }
        }
    }

    fn place(x: &str, y: i32) -> Option<(i32, i32)> {
        let Some(k) = x.strip_prefix('#') else { return Some((x.parse().ok()?, y)) };
        let (k, off) = k.split_once('+').map_or((k, None), |(k, o)| (k, o.parse::<i32>().ok()));
        unsafe {
            let bar = FindWindowW(crate::class_of(std::env::var("WALK_SECOND").is_err()), windows::core::PCWSTR::null()).ok()?;
            let mut r = RECT::default();
            GetWindowRect(bar, &mut r).ok()?;
            let y = r.top + y;
            let (mut parts, mut from) = (Vec::new(), None);
            for x in r.left..=r.right {
                let on = x < r.right && WindowFromPoint(POINT { x, y }) == bar;
                match (on, from) {
                    (true, None) => from = Some(x),
                    (false, Some(a)) => {
                        parts.push((a, x));
                        from = None;
                    }
                    _ => {}
                }
            }
            crate::dbg_log(&format!("walk: parts {parts:?} for {k}"));
            let (a, b) = *parts.get(k.parse::<usize>().ok()?)?;
            Some((off.map_or((a + b) / 2, |o| a + o), y))
        }
    }

    fn visit(x: i32, y: i32, ms: u64, slow: bool) {
        if let Some(p) = at().filter(|_| slow) {
            let n = ((x - p.x).abs().max((y - p.y).abs()) / 6).max(1);
            for i in 1..n {
                go(p.x + (x - p.x) * i / n, p.y + (y - p.y) * i / n);
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        go(x, y);
        std::thread::sleep(Duration::from_millis(ms));
        let mut c = [0u16; 64];
        let n = unsafe { GetClassNameW(WindowFromPoint(POINT { x, y }), &mut c) };
        crate::dbg_log(&format!("walk: rested at {x},{y} on {}", String::from_utf16_lossy(&c[..n.max(0) as usize])));
    }
}

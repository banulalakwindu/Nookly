//! Where things can land: the parts of window top edges you can see, the
//! sides of windows (walls), Nookly's own bars and the Windows taskbar. Read again only when windows change (WinEvent
//! hooks set a flag), never polled.
//!
//! Coordinates are the overlay's: pixels from its screen's top-left corner.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Column bucket width for the landing lookup.
pub const BUCKET: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    /// Whose top edge it is (the pile it feeds).
    pub owner: isize,
    pub x0: i32,
    pub x1: i32,
    pub y: i32,
    /// How far back it is (0: nothing nearer). Windows are panes at
    /// different depths: something falling at a depth nearer than this
    /// passes in front of the edge, down to a nearer window's edge below.
    pub depth: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// Whose side it is.
    pub owner: isize,
    pub x: i32,
    pub y0: i32,
    pub y1: i32,
    /// Which way it faces: -1 the left side of a window, 1 its right side.
    pub face: i8,
}

/// A window as last seen: where it is (for piles riding along).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub owner: isize,
    pub rect: RECT,
    pub round: f32,
}

/// A window, bar or menu on the screen, as `Scene::build` takes it.
#[derive(Clone, Copy, Debug)]
pub struct Win {
    pub owner: isize,
    pub rect: RECT,
    /// Things land on it (not on menus and the Start menu: they only hide
    /// what's behind them).
    pub holds: bool,
    /// Never drawn across, also when things fall in front of windows:
    /// Nookly's own windows and bars, menus, the Start menu.
    pub clear: bool,
    /// How rounded its corners are (pixels at 96 dpi).
    pub round: f32,
}

/// Windows 11's own rounding.
const ROUND: f32 = 8.0;

/// How deep things lie on an edge at most (pixels at 96 dpi): a nearer
/// window ending this close above the edge leaves no room for them.
const DEEP: i32 = 14;

#[derive(Default)]
pub struct Scene {
    pub w: i32,
    pub ledges: Vec<Ledge>,
    pub walls: Vec<Wall>,
    /// Every counted window, topmost first: "around windows" draws nothing
    /// over them (things still fall there unseen, and land on edges); and
    /// whether nothing is ever drawn over it (`Win::clear`).
    pub windows: Vec<(RECT, bool)>,
    pub seen: Vec<Seen>,
    /// Per column bucket: indexes into `ledges`.
    buckets: Vec<Vec<u16>>,
}

/// Intervals of [a, b) not covered by `cover` (each [c0, c1)).
fn subtract(a: i32, b: i32, cover: &mut Vec<(i32, i32)>, out: &mut Vec<(i32, i32)>) {
    out.clear();
    cover.sort_unstable();
    let mut x = a;
    for &(c0, c1) in cover.iter() {
        if c1 <= x || c0 >= b {
            continue;
        }
        if c0 > x {
            out.push((x, c0.min(b)));
        }
        x = x.max(c1);
        if x >= b {
            break;
        }
    }
    if x < b {
        out.push((x, b));
    }
}

impl Scene {
    /// Build from rectangles, topmost first (the window list, plus fixed
    /// ledges). Separate from reading windows so it can be tested.
    pub fn build(w: i32, h: i32, wins: &[Win], extra: &[Ledge]) -> Scene {
        let mut s = Scene { w, ..Default::default() };
        let mut cover = Vec::new();
        let mut free = Vec::new();
        for (i, &Win { owner, rect: r, holds, clear, round }) in wins.iter().enumerate() {
            let above = &wins[..i];
            s.windows.push((r, clear));
            if !holds {
                continue;
            }
            s.seen.push(Seen { owner, rect: r, round });
            // Top edge: covered where a window above reaches the row just
            // over it (where the snow would sit), or starts level with it. A
            // top at the screen's own top (maximized) holds nothing.
            if r.top > 8 && r.top < h {
                cover.clear();
                for &Win { rect: o, .. } in above {
                    if o.top <= r.top && o.bottom > r.top - DEEP {
                        cover.push((o.left, o.right));
                    }
                }
                subtract(r.left.max(0), r.right.min(w), &mut cover, &mut free);
                for &(x0, x1) in &free {
                    if x1 - x0 >= 4 {
                        // Nearer windows whose top is below this edge here:
                        // each takes its share of what falls.
                        let nearer = above.iter().filter(|o| o.holds && o.rect.top > r.top && o.rect.left < x1 && o.rect.right > x0).count();
                        s.ledges.push(Ledge {
                            owner,
                            x0,
                            x1,
                            y: r.top,
                            depth: nearer as f32 / (nearer + 1) as f32,
                        });
                    }
                }
            }
            // Sides: covered where a window above reaches the column just
            // outside.
            for (x, face) in [(r.left, -1i8), (r.right, 1)] {
                if x <= 0 || x >= w {
                    continue;
                }
                let probe = if face < 0 { x - 1 } else { x };
                cover.clear();
                for &Win { rect: o, .. } in above {
                    if o.left <= probe && o.right > probe {
                        cover.push((o.top, o.bottom));
                    }
                }
                subtract(r.top.max(0), r.bottom.min(h), &mut cover, &mut free);
                for &(y0, y1) in &free {
                    if y1 - y0 >= 8 {
                        s.walls.push(Wall { owner, x, y0, y1, face });
                    }
                }
            }
        }
        // Fixed ledges (bars, the floor), cut where windows cover them.
        for l in extra {
            cover.clear();
            for &Win { rect: o, .. } in wins {
                if o.top < l.y && o.bottom >= l.y {
                    cover.push((o.left, o.right));
                }
            }
            subtract(l.x0, l.x1, &mut cover, &mut free);
            for &(x0, x1) in &free {
                s.ledges.push(Ledge { x0, x1, ..*l });
            }
        }
        let n = (w / BUCKET + 1) as usize;
        s.buckets = vec![Vec::new(); n];
        for (i, l) in s.ledges.iter().enumerate() {
            for b in (l.x0.max(0) / BUCKET)..=((l.x1 - 1).clamp(0, w - 1) / BUCKET) {
                s.buckets[b as usize].push(i as u16);
            }
        }
        s
    }

    /// The ledges that might be under column `x`.
    pub fn near(&self, x: f32) -> impl Iterator<Item = &Ledge> {
        let b = ((x as i32).clamp(0, self.w - 1) / BUCKET) as usize;
        self.buckets.get(b).into_iter().flatten().map(|&i| &self.ledges[i as usize])
    }

    /// Is this point over a window (where "around windows" draws nothing)?
    pub fn over_window(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x as i32, y as i32);
        self.windows
            .iter()
            .any(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
    }

    /// Is what's in front at this point never drawn over (`Win::clear`)?
    pub fn over_clear(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x as i32, y as i32);
        self.windows
            .iter()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .is_some_and(|w| w.1)
    }
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn frame_of(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    r
}

/// Nookly's own windows and pop-ups.
fn is_ours(class: &str) -> bool {
    matches!(class, "NooklySettings" | "NooklyTaskbarPop" | "NooklyDialog" | "NooklyColorPicker" | "NooklyTaskbarPet")
}

/// Menus, the Start menu, search and Windows' own panels: nothing lands on
/// them, and nothing is drawn across them while they're open.
fn is_popup(h: HWND, class: &str) -> bool {
    if !matches!(class, "#32768" | "Windows.UI.Core.CoreWindow" | "TopLevelWindowForOverflowXamlIsland" | "ControlCenterWindow" | "Xaml_WindowedPopupClass") {
        return false;
    }
    unsafe { IsWindowVisible(h).as_bool() && !is_cloaked(h) }
}

fn is_cloaked(h: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut core::ffi::c_void, 4);
    }
    cloaked != 0
}

/// A window that holds things on top: visible, not minimized or cloaked,
/// not a tool window, overlay or part of the shell, not tiny. (As the
/// notch's own "window under" test, but Nookly's own windows count.)
fn counts(h: HWND, class: &str, me: u32) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == me {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        // Nookly's own pop-ups (the taskbar's bubbles and menus, dialogs,
        // the colour picker) are tool windows, but nothing is drawn across
        // them either.
        let ours = is_ours(class);
        if !ours && (ex & WS_EX_TOOLWINDOW.0 as isize != 0 || (ex & WS_EX_TRANSPARENT.0 as isize != 0 && ex & WS_EX_LAYERED.0 as isize != 0)) {
            return false;
        }
        if is_cloaked(h) {
            return false;
        }
        !matches!(
            class,
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "NooklyNotch"
        )
    }
}

struct Walk {
    me: u32,
    list: Vec<Win>,
}

unsafe extern "system" fn walk_cb(h: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let w = &mut *(lp.0 as *mut Walk);
        let class = class_of(h);
        let popup = is_popup(h, &class);
        if popup || counts(h, &class, w.me) {
            let r = frame_of(h);
            if r.right - r.left >= 80 && r.bottom - r.top >= 40 {
                w.list.push(Win {
                    owner: h.0 as isize,
                    rect: r,
                    holds: !popup,
                    clear: popup || is_ours(&class),
                    // (Settings: SW_W's window, src/app/settings.rs.)
                    round: if class == "NooklySettings" { 22.0 } else { ROUND },
                });
            }
        }
        TRUE
    }
}

/// The windows on every screen, topmost first (screen pixels).
pub fn windows_now() -> Vec<Win> {
    let mut walk = Walk {
        me: unsafe { windows::Win32::System::Threading::GetCurrentProcessId() },
        list: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(walk_cb), LPARAM(&mut walk as *mut Walk as isize));
    }
    walk.list
}

/// The window showing on all of the screen `mon` isn't merely maximized: a
/// video or game there (also while you work on another screen).
pub fn filled(mon: RECT, now: &[Win]) -> bool {
    now.iter()
        .find(|w| w.holds && covers(w.rect, mon))
        .is_some_and(|w| !unsafe { IsZoomed(HWND(w.owner as *mut core::ffi::c_void)) }.as_bool())
}

/// The visible part of a bar (Nookly's notch or taskbar, Windows' own
/// taskbar): the shape it publishes (`shell::set_shape`) if it does,
/// otherwise its window. Nothing for a bar
/// that can't be seen: hidden, fully see-through (the Nookly taskbar leaves
/// Windows' one "visible" but transparent), or slid off the screen
/// (auto-hide).
fn bar_shape(h: HWND, screen: RECT) -> Option<RECT> {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return None;
        }
        if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0 {
            let (mut alpha, mut flags) = (255u8, LAYERED_WINDOW_ATTRIBUTES_FLAGS(0));
            if GetLayeredWindowAttributes(h, None, Some(&mut alpha), Some(&mut flags)).is_ok() && flags.0 & LWA_ALPHA.0 != 0 && alpha < 16 {
                return None;
            }
        }
        let r = match nookly_core::shell::shape(h) {
            Some(r) => r,
            // Says it shows nothing (slid away).
            None if nookly_core::shell::tells_shape(h) => return None,
            // The notch's window is a larger canvas than what shows; without
            // its shape it holds nothing.
            None if class_of(h) == "NooklyNotch" => return None,
            None => frame_of(h),
        };
        // Mostly on the screen (an auto-hidden taskbar leaves a sliver).
        let inside = r.bottom.min(screen.bottom) - r.top.max(screen.top);
        let across = r.right.min(screen.right) - r.left.max(screen.left);
        if r.bottom - r.top < 8 || inside * 10 < (r.bottom - r.top) * 6 || across < 8 {
            return None;
        }
        Some(r)
    }
}

fn covers(r: RECT, mon: RECT) -> bool {
    r.left <= mon.left && r.top <= mon.top && r.right >= mon.right && r.bottom >= mon.bottom
}

/// The screen `mon` (its rectangle in screen pixels), with the windows there
/// are now (`windows_now`).
pub fn read(mon: RECT, now: &[Win]) -> Scene {
    let (ox, oy) = (mon.left, mon.top);
    let (w, h) = (mon.right - mon.left, mon.bottom - mon.top);
    let local = |r: RECT| RECT {
        left: r.left - ox,
        top: r.top - oy,
        right: r.right - ox,
        bottom: r.bottom - oy,
    };
    let wins: Vec<Win> = now
        .iter()
        .copied()
        // (A menu-like window over a whole screen counts only while it's in
        // use: Windows keeps some that show nothing.)
        .filter(|v| v.holds || !covers(v.rect, mon) || unsafe { GetForegroundWindow() }.0 as isize == v.owner)
        .map(|v| Win { rect: local(v.rect), ..v })
        .filter(|Win { rect: r, .. }| r.right > 0 && r.left < w && r.bottom > 0 && r.top < h)
        .collect();
    // Bars: Nookly's notch and taskbars, the Windows taskbar. (Nothing
    // holds at the screen's bottom: with no taskbar showing, things fall
    // out of sight.)
    let extra: Vec<Ledge> = Vec::new();
    let mut bars: Vec<HWND> = Vec::new();
    unsafe {
        for class in [w!("NooklyNotch"), w!("NooklyTaskbar")] {
            if let Ok(b) = FindWindowW(class, PCWSTR::null()) {
                bars.push(b);
            }
        }
        // Windows' own taskbars (never the add-on's tray window, which
        // borrows their class name).
        bars.extend(nookly_core::shell::trays());
        for class in [w!("NooklyTaskbarMore")] {
            let mut after = None;
            while let Ok(b) = FindWindowExW(None, after, class, PCWSTR::null()) {
                bars.push(b);
                after = Some(b);
            }
        }
    }
    // The bars are in front of every window (they stay on top): what's
    // behind them is hidden, and their tops hold things like a window's.
    let mut all: Vec<Win> = Vec::new();
    for b in bars {
        if let Some(r) = bar_shape(b, mon) {
            let r = local(r);
            if r.bottom > 0 && r.top < h && r.right > 0 && r.left < w {
                all.push(Win {
                    owner: b.0 as isize,
                    rect: r,
                    holds: true,
                    clear: true,
                    round: ROUND,
                });
            }
        }
    }
    all.extend(wins);
    Scene::build(w, h, &all, &extra)
}

/// A made-up desktop, to measure on (main.rs, `--stage`).
#[derive(Clone, Copy)]
pub enum Stage {
    /// A window in the middle, another half behind it, and a taskbar.
    Desk,
    /// A maximized window, and the taskbar.
    Covered,
}

pub fn staged(mon: RECT, stage: Stage) -> Scene {
    let (w, h) = (mon.right - mon.left, mon.bottom - mon.top);
    let bar = h - h * 48 / 1080;
    let at = |l: i32, t: i32, r: i32, b: i32| RECT {
        left: w * l / 100,
        top: h * t / 100,
        right: w * r / 100,
        bottom: h * b / 100,
    };
    let win = |owner, rect, clear| Win {
        owner,
        rect,
        holds: true,
        clear,
        round: ROUND,
    };
    let bar = win(
        1,
        RECT {
            left: 0,
            top: bar,
            right: w,
            bottom: h,
        },
        true,
    );
    let wins = match stage {
        Stage::Desk => vec![bar, win(2, at(25, 35, 65, 80), false), win(3, at(50, 20, 85, 65), false)],
        Stage::Covered => vec![bar, win(2, RECT { bottom: bar.rect.top, ..at(0, 0, 100, 100) }, false)],
    };
    Scene::build(w, h, &wins, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: i32, t: i32, rr: i32, b: i32) -> RECT {
        RECT {
            left: l,
            top: t,
            right: rr,
            bottom: b,
        }
    }

    fn win(owner: isize, rect: RECT) -> Win {
        Win {
            owner,
            rect,
            holds: true,
            clear: false,
            round: ROUND,
        }
    }

    #[test]
    fn top_edge_cut_by_window_above() {
        // Window 2 (below) has its top edge half covered by window 1.
        let s = Scene::build(1000, 800, &[win(1, r(100, 50, 400, 300)), win(2, r(300, 200, 700, 500))], &[]);
        let two: Vec<_> = s.ledges.iter().filter(|l| l.owner == 2).collect();
        assert_eq!(two.len(), 1);
        assert_eq!((two[0].x0, two[0].x1, two[0].y), (400, 700, 200));
        // Window 1's top is whole.
        assert!(s.ledges.iter().any(|l| l.owner == 1 && l.x0 == 100 && l.x1 == 400));
    }

    #[test]
    fn top_edge_split_in_two() {
        let s = Scene::build(1000, 800, &[win(1, r(300, 100, 400, 600)), win(2, r(100, 200, 700, 500))], &[]);
        let two: Vec<_> = s.ledges.iter().filter(|l| l.owner == 2).map(|l| (l.x0, l.x1)).collect();
        assert_eq!(two, vec![(100, 300), (400, 700)]);
    }

    #[test]
    fn maximized_top_holds_nothing_and_bar_is_cut() {
        const BAR: isize = 9;
        let s = Scene::build(
            1000,
            800,
            &[win(1, r(0, 0, 1000, 700))],
            &[Ledge {
                owner: BAR,
                x0: 0,
                x1: 1000,
                y: 760,
                depth: 0.0,
            }],
        );
        assert!(!s.ledges.iter().any(|l| l.owner == 1));
        // The window stops above the bar: the bar is whole.
        assert!(s.ledges.iter().any(|l| l.owner == BAR && l.x0 == 0 && l.x1 == 1000));
        let s = Scene::build(
            1000,
            800,
            &[win(1, r(200, 300, 500, 900))],
            &[Ledge {
                owner: BAR,
                x0: 0,
                x1: 1000,
                y: 760,
                depth: 0.0,
            }],
        );
        let bar: Vec<_> = s.ledges.iter().filter(|l| l.owner == BAR).map(|l| (l.x0, l.x1)).collect();
        assert_eq!(bar, vec![(0, 200), (500, 1000)]);
    }

    #[test]
    fn edge_behind_a_nearer_window_shares() {
        // Window 1 is in front and lower; window 2's top is above it.
        let s = Scene::build(1000, 800, &[win(1, r(100, 300, 600, 700)), win(2, r(50, 100, 900, 600))], &[]);
        let two = s.ledges.iter().find(|l| l.owner == 2).unwrap();
        assert_eq!(two.depth, 0.5);
        assert_eq!(s.ledges.iter().find(|l| l.owner == 1).unwrap().depth, 0.0);
    }

    #[test]
    fn windows_level_with_each_other() {
        // Same top: only the front one's edge counts where they overlap.
        let s = Scene::build(1000, 800, &[win(1, r(100, 200, 500, 600)), win(2, r(300, 200, 800, 600))], &[]);
        let two: Vec<_> = s.ledges.iter().filter(|l| l.owner == 2).map(|l| (l.x0, l.x1)).collect();
        assert_eq!(two, vec![(500, 800)]);
        // One ending just above another's top leaves no room for snow.
        let s = Scene::build(1000, 800, &[win(1, r(100, 100, 500, 395)), win(2, r(100, 400, 500, 700))], &[]);
        assert!(!s.ledges.iter().any(|l| l.owner == 2));
    }

    #[test]
    fn menus_hide_but_hold_nothing() {
        let menu = Win { holds: false, clear: true, ..win(1, r(200, 50, 400, 300)) };
        let s = Scene::build(1000, 800, &[menu, win(2, r(100, 100, 700, 500))], &[]);
        assert!(!s.ledges.iter().any(|l| l.owner == 1) && !s.walls.iter().any(|w| w.owner == 1));
        assert!(s.over_clear(300.0, 200.0) && !s.over_clear(600.0, 200.0));
        // Cut where the menu lies over it.
        let two: Vec<_> = s.ledges.iter().filter(|l| l.owner == 2).map(|l| (l.x0, l.x1)).collect();
        assert_eq!(two, vec![(100, 200), (400, 700)]);
        // A window in front of one that's kept clear isn't kept clear itself.
        let own = Win { clear: true, ..win(2, r(100, 100, 700, 500)) };
        let s = Scene::build(1000, 800, &[win(1, r(300, 200, 500, 400)), own], &[]);
        assert!(!s.over_clear(400.0, 300.0) && s.over_clear(150.0, 150.0));
    }

    #[test]
    fn walls_and_buckets() {
        let s = Scene::build(1000, 800, &[win(1, r(100, 100, 300, 400))], &[]);
        assert_eq!(s.walls.len(), 2);
        assert!(s.near(150.0).any(|l| l.owner == 1));
        assert!(!s.near(600.0).any(|l| l.owner == 1));
        assert!(s.over_window(200.0, 200.0) && !s.over_window(50.0, 50.0));
    }
}

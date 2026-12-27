//! A drawing test, never shipped: one floating island, drawn either as the
//! taskbar draws today (Direct2D into a picture, handed to Windows with
//! UpdateLayeredWindowIndirect frame by frame: the taskbar's own `Gfx`) or by
//! Windows' compositor (comp.rs). Same window, look, springs and movements,
//! so the two can be measured against each other (measure.ps1).
//!
//!   cargo run --release --example island -- --draw dib|comp [--glass]
//!       [--move] [--mark] [--hw] [--rgn] [--hit] [--flat]
//!       [--repaint] [--clock] [--trim] [--stop 5] [--secs 20] [--out file]
//!   ... -- --watch 10 --out file.csv    follow the marked island on screen
//!
//! It takes no clicks, is never activated, reads no settings, writes only
//! `--out`, and leaves Nookly and Windows' taskbar alone (it sits above it).
//!
//! The compositor's live backdrop is switched on with
//! DWMWA_USE_HOSTBACKDROPBRUSH, which is Windows 11 only.
#![windows_subsystem = "windows"]

mod comp;
mod watch;

use std::time::{Duration, Instant};

use nookly_core::gfx::*;
use nookly_core::{glass, time};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// The window (DIPs): the screen's width, and room for the shadow.
const WIN_H: f32 = 80.0;
const TOP: f32 = 14.0;
const ISLAND_H: f32 = 48.0;
const RAD: f32 = 20.0;
const MARK: f32 = 6.0;
const SOLID: u32 = 0x0B0B0D;
/// The taskbar's width spring (stiffness, damping).
const SPRING: (f32, f32) = (19.0, 0.55);
/// It sets out for its other place this often (--move).
const BEAT: Duration = Duration::from_millis(1200);

/// Where the island is (DIPs): its middle and its width.
#[derive(Clone, Copy)]
pub struct Pose {
    cx: f32,
    w: f32,
}

pub struct Args {
    comp: bool,
    glass: bool,
    moves: bool,
    mark: bool,
    warp: bool,
    rgn: bool,
    hit: bool,
    flat: bool,
    /// Its icons painted anew at every move (the compositor's version).
    repaint: bool,
    /// Frames by the compositor's clock instead of the taskbar's own wait.
    clock: bool,
    /// What drawing holds is given back 3 s after the last of it.
    trim: bool,
    /// Moves for this long, then rests.
    stop: f32,
    secs: f32,
    out: Option<String>,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().collect();
    let has = |n: &str| a.iter().any(|x| x == n);
    let val = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    Args {
        comp: val("--draw").as_deref() == Some("comp"),
        glass: has("--glass"),
        moves: has("--move"),
        mark: has("--mark"),
        warp: !has("--hw"),
        rgn: has("--rgn"),
        hit: has("--hit"),
        flat: has("--flat"),
        repaint: has("--repaint"),
        clock: has("--clock"),
        trim: has("--trim"),
        stop: val("--stop").and_then(|v| v.parse().ok()).unwrap_or(1e6),
        secs: val("--secs").and_then(|v| v.parse().ok()).unwrap_or(10.0),
        out: val("--out"),
    }
}

/// Ten made-up icons and a clock, in the middle of `r`.
fn content(g: &mut Gfx, r: Rect) {
    const COLORS: [u32; 10] = [0x3B82F6, 0xF59E0B, 0x10B981, 0xEF4444, 0x7C3AED, 0x0EA5E9, 0xEC4899, 0x84CC16, 0xF97316, 0x14B8A6];
    const GLYPHS: [&str; 10] = ["\u{E80F}", "\u{E8B7}", "\u{E715}", "\u{E8D6}", "\u{E722}", "\u{E774}", "\u{E77B}", "\u{E787}", "\u{E713}", "\u{E8A5}"];
    let x0 = r.cx() - COLORS.len() as f32 * 44.0 / 2.0;
    for (i, (c, s)) in COLORS.iter().zip(GLYPHS).enumerate() {
        let b = Rect::new(x0 + i as f32 * 44.0 + 6.0, r.cy() - 16.0, 32.0, 32.0);
        g.fill_rr_grad(b, 9.0, hex(*c), hex(*c).lerp(hex(0x000000), 0.35), true);
        g.icon(s, b, 16.0, hex(0xFFFFFF));
    }
}

/// Today's way: every frame drawn here and sent to Windows.
struct Dib {
    g: Gfx,
    pos: [f32; 2],
    vel: [f32; 2],
    backdrop: Option<ID2D1Bitmap>,
    probe: Option<u64>,
    next_probe: Instant,
    next_grab: Instant,
}

impl Dib {
    /// Liquid Glass as the taskbar does it: look at what's above twice a
    /// second, and grab what's behind when that changed (or every 8 s).
    fn look(&mut self, hwnd: HWND, r: RECT) -> bool {
        let now = Instant::now();
        let mut grab = self.backdrop.is_none() || now >= self.next_grab;
        if now >= self.next_probe {
            self.next_probe = now + Duration::from_millis(500);
            let p = glass::probe(&[RECT { top: r.top - 6, bottom: r.top - 2, ..r }]);
            grab |= p != self.probe;
            self.probe = p;
        }
        if !grab {
            return false;
        }
        self.next_grab = now + Duration::from_secs(8);
        let Some((w, h, mut px, _)) = glass::capture_behind(hwnd, r) else { return false };
        glass::tame(&mut px, false);
        self.backdrop = self.g.make_bitmap(w, h, &px);
        true
    }

    /// The taskbar's spring. True while it still moves.
    fn step(&mut self, to: Pose, dt: f32) -> bool {
        let (w, z) = SPRING;
        let mut left = dt.min(0.05);
        while left > 0.0 {
            let d = left.min(1.0 / 240.0);
            for (i, t) in [to.cx, to.w].into_iter().enumerate() {
                self.vel[i] += (w * w * (t - self.pos[i]) - 2.0 * z * w * self.vel[i]) * d;
                self.pos[i] += self.vel[i] * d;
            }
            left -= d;
        }
        let still = (self.pos[0] - to.cx).abs() + (self.pos[1] - to.w).abs() < 0.1 && self.vel[0].abs() + self.vel[1].abs() < 1.0;
        if still {
            self.pos = [to.cx, to.w];
            self.vel = [0.0; 2];
        }
        !still
    }

    fn draw(&mut self, a: &Args, hwnd: HWND, at: RECT, k: f32) {
        let g = &mut self.g;
        let r = Rect::new(self.pos[0] - self.pos[1] / 2.0, TOP, self.pos[1], ISLAND_H);
        g.begin(k);
        // (--flat: no shadow, as the taskbar has none today.)
        for i in 0..if a.flat { 0 } else { 12 } {
            let d = (12 - i) as f32 * 1.1;
            g.fill_rr_raw(Rect::new(r.x - d, r.y - d + 3.0, r.w + d * 2.0, r.h + d * 2.0), RAD + d, hex(0x000000).with_a(0.028));
        }
        let Some(geo) = g.round_geometry(r, RAD) else { return };
        if a.glass {
            if let Some(b) = &self.backdrop {
                g.push_layer(Some(&geo), 1.0);
                g.image_rr(b, Rect::new(0.0, 0.0, (at.right - at.left) as f32 / k, WIN_H), 0.0);
                g.pop_layer();
            }
            g.fill_rr_raw(r, RAD, hex(0x000000).with_a(0.26));
            g.push_layer(Some(&geo), 1.0);
            g.glass_rim(&geo, false, ISLAND_H);
            g.glass_sheen(Rect::new(r.x, r.y, r.w, r.h * 0.4), 0.07);
            g.pop_layer();
        } else {
            g.fill_rr_raw(r, RAD, hex(SOLID));
        }
        g.push_layer(Some(&geo), 1.0);
        content(g, r);
        if a.mark {
            g.fill_rr_raw(Rect::new(r.r() - 20.0, r.cy() - MARK / 2.0, MARK, MARK), 0.0, hex(0xFF00FF));
        }
        g.pop_layer();
        g.end_and_present(hwnd, at.left, at.top);
    }
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_DESTROY {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn cycles() -> u64 {
    let mut c = 0;
    unsafe {
        let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut c);
    }
    c
}

fn memory() -> PROCESS_MEMORY_COUNTERS_EX2 {
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    unsafe {
        let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
    }
    m
}

/// Wait for the compositor's next frame (every second one on a fast display,
/// as `wait_refresh` does). Windows 11 has a clock for it; Windows 10: DwmFlush.
fn wait_clock() {
    use std::sync::OnceLock;
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    type Wait = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;
    static CLOCK: OnceLock<Option<Wait>> = OnceLock::new();
    unsafe {
        let f = CLOCK.get_or_init(|| {
            let dll = LoadLibraryW(w!("dcomp.dll")).ok()?;
            GetProcAddress(dll, s!("DCompositionWaitForCompositorClock")).map(|p| std::mem::transmute::<_, Wait>(p))
        });
        for _ in 0..2 {
            match f {
                Some(f) => {
                    f(0, std::ptr::null(), 100);
                }
                None => {
                    let _ = DwmFlush();
                }
            }
        }
    }
}

fn icons(k: f32) -> Result<(u32, u32, Vec<u8>)> {
    let (cw, ch) = ((440.0 * k).ceil() as i32, (ISLAND_H * k).ceil() as i32);
    let mut g = Gfx::small(cw, ch)?;
    g.begin(k);
    content(&mut g, Rect::new(0.0, 0.0, cw as f32 / k, ISLAND_H));
    g.end();
    Ok((cw as u32, ch as u32, g.pixels()))
}

/// Handle what's waiting; false at the end.
fn pump() -> bool {
    let mut m = MSG::default();
    unsafe {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return false;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    true
}

fn run(a: &Args) -> Result<()> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        let class = w!("NooklyIslandTest");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        // The main screen, just above Windows' taskbar (or where it slides out).
        let mon = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)?;
        let k = dx as f32 / 96.0;
        let bottom = mi.rcWork.bottom.min(mi.rcMonitor.bottom - (52.0 * k) as i32);
        let at = RECT { left: mi.rcMonitor.left, top: bottom - (WIN_H * k) as i32, right: mi.rcMonitor.right, bottom };
        let (pw, ph) = (at.right - at.left, at.bottom - at.top);

        let kind = if a.comp { WS_EX_NOREDIRECTIONBITMAP } else { WINDOW_EX_STYLE(0) };
        let through = if a.rgn { WINDOW_EX_STYLE(0) } else { WS_EX_TRANSPARENT };
        let layered = if a.comp && a.rgn { WINDOW_EX_STYLE(0) } else { WS_EX_LAYERED };
        let ex = kind | through | layered | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, class, w!("Nookly drawing test"), WS_POPUP, at.left, at.top, pw, ph, None, None, Some(inst.into()), None)?;

        let mid = pw as f32 / k / 2.0;
        let poses = [Pose { cx: mid - 90.0, w: 470.0 }, Pose { cx: mid + 90.0, w: 640.0 }];
        let mut now = 0;
        let start = Instant::now();
        let mut turn = start + BEAT;
        let end = start + Duration::from_secs_f32(a.secs);
        // Counted once it's settled in.
        let mut from: Option<(u64, Instant)> = None;
        let mut frames = 0u64;

        let island = if a.comp {
            if a.rgn {
                // Does a window region cut only the mouse, or the picture too?
                let p = poses[0];
                let (l, r) = (((p.cx - p.w / 2.0) * k) as i32, ((p.cx + p.w / 2.0) * k) as i32);
                let rgn = CreateRectRgn(l, (TOP * k) as i32, r, ((TOP + ISLAND_H) * k) as i32);
                SetWindowRgn(hwnd, Some(rgn), true);
            }
            Some(comp::Island::new(hwnd, a, k, (pw as f32, ph as f32), icons(k)?, poses[0])?)
        } else {
            None
        };
        let mut dib = if a.comp {
            None
        } else {
            let t = Instant::now();
            Some(Dib { g: Gfx::new(pw, ph)?, pos: [poses[0].cx, poses[0].w], vel: [0.0; 2], backdrop: None, probe: None, next_probe: t, next_grab: t })
        };
        if let Some(d) = &mut dib {
            d.draw(a, hwnd, at, k);
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        if a.rgn || a.hit {
            // Who gets the mouse, asked without moving it.
            pump();
            std::thread::sleep(Duration::from_millis(500));
            pump();
            let y = at.top + ph / 2;
            let own = |x: f32| WindowFromPoint(POINT { x: at.left + (x * k) as i32, y }) == hwnd;
            let s = format!("on the island: {}, beside it: {}", own(poses[0].cx), own(30.0));
            if let Some(o) = &a.out {
                let _ = std::fs::write(o, &s);
            }
        }

        let mut last = Instant::now();
        let mut moving = false;
        let stop = start + Duration::from_secs_f32(a.stop);
        // (One look, 3 s after the last drawing; nothing repeats.)
        let mut trim_at = a.trim.then(|| stop.min(end) + Duration::from_secs(3));
        while Instant::now() < end {
            if !pump() {
                break;
            }
            let t = Instant::now();
            if from.is_none() && t >= start + Duration::from_secs(3) {
                from = Some((cycles(), t));
                frames = 0;
            }
            if trim_at.is_some_and(|x| t >= x) {
                trim_at = None;
                match &island {
                    Some(i) => i.trim(),
                    // (The device behind today's drawing is out of reach:
                    // all of it goes, the picture stays on the screen.)
                    None => dib = None,
                }
            }
            if a.moves && t < stop && t >= turn {
                turn += BEAT;
                now = 1 - now;
                match &island {
                    Some(i) => {
                        i.go(poses[now])?;
                        if a.repaint {
                            i.paint(icons(k)?)?;
                        }
                    }
                    None => {
                        last = t;
                        moving = true;
                    }
                }
            }
            let mut wait = end;
            if from.is_none() {
                wait = wait.min(start + Duration::from_secs(3));
            }
            if a.moves && t < stop {
                wait = wait.min(turn);
            }
            if let Some(x) = trim_at {
                wait = wait.min(x);
            }
            if let Some(d) = &mut dib {
                let fresh = a.glass && d.look(hwnd, at);
                if moving {
                    let t = Instant::now();
                    moving = d.step(poses[now], (t - last).as_secs_f32());
                    last = t;
                }
                if moving || fresh {
                    d.draw(a, hwnd, at, k);
                    frames += 1;
                }
                if moving {
                    if a.clock { wait_clock() } else { time::wait_refresh() }
                    continue;
                }
                // (The last frame, where it comes to rest.)
                d.draw(a, hwnd, at, k);
                if a.glass {
                    wait = wait.min(d.next_probe);
                }
            }
            let ms = wait.saturating_duration_since(Instant::now()).as_millis() as u32 + 1;
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        if let (Some((c0, t0)), Some(o), false) = (from, &a.out, a.rgn || a.hit) {
            let c = cycles() - c0;
            let m = memory();
            let s = format!(
                "secs {:.2} cycles {c} private_kb {} private_ws_kb {} frames {frames}\n",
                t0.elapsed().as_secs_f32(),
                m.PrivateUsage / 1024,
                m.PrivateWorkingSetSize / 1024
            );
            let _ = std::fs::write(o, s);
        }
        let _ = DestroyWindow(hwnd);
        Ok(())
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let a = args();
    let all: Vec<String> = std::env::args().collect();
    let res = match all.iter().position(|x| x == "--watch") {
        Some(i) => watch::run(all.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(10.0), a.out.as_deref().unwrap_or("watch.csv")),
        None => run(&a),
    };
    if let Err(e) = res {
        let _ = std::fs::write(a.out.as_deref().unwrap_or("island-error.txt"), format!("error {e}\n"));
    }
    // As the taskbar ends: Windows' own unloading of the drawing libraries
    // raises a crash on the way out otherwise.
    unsafe {
        let _ = windows::Win32::System::Threading::TerminateProcess(GetCurrentProcess(), 0);
    }
}

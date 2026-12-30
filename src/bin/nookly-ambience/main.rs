//! Nookly Ambience: snow, rain, petals, leaves and sand over the desktop,
//! landing on window edges. An optional add-on, downloaded from the notch's
//! Settings like the taskbar; the notch starts and stops it, and its
//! settings live with the notch's (config.rs).
//!
//! Drawing: a click-through window with no redirection surface, its picture
//! a premultiplied-alpha flip swap chain composed by DirectComposition, so
//! the GPU blends it with the desktop and the CPU only issues one sprite
//! batch a frame (gpu.rs). Where things land is read from the windows when
//! they change (ledges.rs); the particles and what has settled are world.rs.
//!
//! It rests (draws nothing, does next to nothing) while a full-screen app or
//! game runs, while the display is off or the PC locked, and on battery
//! power if asked to. On a screen where windows cover all that falls it
//! moves things on just a few times a second.
//!
//! For testing: `--spike <seconds>` runs that long and writes
//! ambience_spike.txt next to the exe; `--snow N --rain N --petals N
//! --leaves N --sand N --wind still|left|right|storm --over --fps N` stand
//! in for the settings. In the self-test build (`--features selftest`)
//! `--beside` runs it next to the one in use, and `--stage desk|covered`
//! lets things fall on a made-up desktop, the same each time
//! (tools/ambience measures with both).
#![windows_subsystem = "windows"]

mod config;
mod gpu;
mod ledges;
mod world;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{GetSystemPowerStatus, POWERBROADCAST_SETTING, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::{QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Trying it out: next to the one in use, which the notch then leaves alone.
fn beside() -> bool {
    cfg!(feature = "selftest") && std::env::args().any(|a| a == "--beside")
}

fn class() -> PCWSTR {
    if beside() { w!("NooklyAmbienceBeside") } else { w!("NooklyAmbience") }
}

/// The made-up desktop to measure on, if asked for: a window in the middle
/// of the screen and a taskbar, or a maximized window over all of it.
fn stage(args: &[String]) -> Option<ledges::Stage> {
    if !cfg!(feature = "selftest") {
        return None;
    }
    match arg::<String>(args, "--stage").as_deref() {
        Some("desk") => Some(ledges::Stage::Desk),
        Some("covered") => Some(ledges::Stage::Covered),
        _ => None,
    }
}

/// Tell a window of ours what Windows tells it when the display goes off or
/// on (testing).
fn say_display(hwnd: HWND, on: bool) {
    let p = POWERBROADCAST_SETTING {
        PowerSetting: GUID_CONSOLE_DISPLAY_STATE,
        DataLength: 4,
        Data: [on as u8],
    };
    unsafe {
        SendMessageW(hwnd, WM_POWERBROADCAST, Some(WPARAM(PBT_POWERSETTINGCHANGE as usize)), Some(LPARAM(&p as *const _ as isize)));
    }
}

/// Processor cycles this thread has used (not while it waits).
fn cycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> BOOL;
    }
    let mut c = 0u64;
    if cfg!(feature = "selftest") {
        unsafe {
            let _ = QueryThreadCycleTime(GetCurrentThread(), &mut c);
        }
    }
    c
}

/// How often things are moved on where nothing that moves can be seen.
const CALM: Duration = Duration::from_millis(200);

/// Windows moved, opened, closed...: read the ledges again.
static SCENE_DIRTY: AtomicBool = AtomicBool::new(true);
/// The notch saved its settings: read ours again.
static CONFIG_DIRTY: AtomicBool = AtomicBool::new(false);
/// Screens added, removed or changed: make the overlays again.
static SCREENS_DIRTY: AtomicBool = AtomicBool::new(false);
/// The display is off.
static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);
/// Windows changed since full-screen apps were last looked for.
static LOOK_AGAIN: AtomicBool = AtomicBool::new(true);
/// Closing an overlay ourselves (screens changed), not quitting.
static QUIET_DESTROY: AtomicBool = AtomicBool::new(false);

/// "Nookly.ShapeChanged": a Nookly bar slid in or out, or changed size.
static SHAPE_CHANGED: AtomicU32 = AtomicU32::new(0);
/// "Nookly.SettingsChanged".
static SETTINGS_CHANGED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                if !QUIET_DESTROY.load(Ordering::Relaxed) {
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            // Never take a click (WS_EX_TRANSPARENT does; this is belt and braces).
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                SCREENS_DIRTY.store(true, Ordering::Relaxed);
                SCENE_DIRTY.store(true, Ordering::Relaxed);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            WM_POWERBROADCAST => {
                if wp.0 as u32 == PBT_POWERSETTINGCHANGE
                    && let Some(p) = (lp.0 as *const POWERBROADCAST_SETTING).as_ref()
                    && p.PowerSetting == GUID_CONSOLE_DISPLAY_STATE
                {
                    DISPLAY_OFF.store(p.Data[0] == 0, Ordering::Relaxed);
                }
                LRESULT(1)
            }
            WM_SETTINGCHANGE => {
                SCENE_DIRTY.store(true, Ordering::Relaxed);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
            m if m != 0 && m == SHAPE_CHANGED.load(Ordering::Relaxed) => {
                SCENE_DIRTY.store(true, Ordering::Relaxed);
                LRESULT(0)
            }
            m if m != 0 && m == SETTINGS_CHANGED.load(Ordering::Relaxed) => {
                CONFIG_DIRTY.store(true, Ordering::Relaxed);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

/// A top-level window changed (only whole windows count: the cursor and
/// caret also report moving).
extern "system" fn on_window(_h: HWINEVENTHOOK, _e: u32, hwnd: HWND, obj: i32, child: i32, _t: u32, _ms: u32) {
    if obj == OBJID_WINDOW.0 && child == CHILDID_SELF as i32 && !hwnd.is_invalid() && unsafe { GetAncestor(hwnd, GA_ROOT) } == hwnd {
        SCENE_DIRTY.store(true, Ordering::Relaxed);
        LOOK_AGAIN.store(true, Ordering::Relaxed);
    }
}

fn watch_windows() {
    let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
    unsafe {
        for (a, b) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            SetWinEventHook(a, b, None, Some(on_window), 0, 0, flags);
        }
    }
}

fn create_window(r: RECT) -> Result<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: class(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            ex,
            class(),
            w!("Nookly Ambience"),
            WS_POPUP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(inst.into()),
            None,
        )?;
        // A layered window shows only once it has attributes; fully opaque
        // here, the swap chain's own alpha does the blending.
        SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
        // (Says at once how it is now, too. It ends with the window.)
        let _ = RegisterPowerSettingNotification(HANDLE(hwnd.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Ok(hwnd)
    }
}

/// Every screen: its rectangle and scale (1.0 at 96 dpi), the main one
/// first.
fn monitors() -> Vec<(RECT, f32)> {
    unsafe extern "system" fn each(m: HMONITOR, _dc: HDC, _r: *mut RECT, lp: LPARAM) -> BOOL {
        unsafe {
            let list = &mut *(lp.0 as *mut Vec<(RECT, f32, bool)>);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(m, &mut mi).as_bool() {
                let (mut dx, mut dy) = (96u32, 96u32);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                list.push((mi.rcMonitor, dx as f32 / 96.0, mi.dwFlags & MONITORINFOF_PRIMARY != 0));
            }
            TRUE
        }
    }
    let mut list: Vec<(RECT, f32, bool)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list.sort_by_key(|m| !m.2);
    list.into_iter().map(|(r, s, _)| (r, s)).collect()
}

/// One screen's overlay: its window and picture, what can be landed on
/// there, and what falls there.
struct Screen {
    mon: RECT,
    scale: f32,
    hwnd: HWND,
    /// What it draws with. None while it has rested for a while: a graphics
    /// driver takes tens of megabytes.
    gpu: Option<gpu::Surface>,
    rested: Option<Instant>,
    /// Nothing falls, lies or moves there.
    idle: bool,
    scene: ledges::Scene,
    world: world::World,
    last_ptr: Option<(f32, f32)>,
    resting: bool,
    /// Something full-screen is there.
    filled: bool,
    /// When it was last moved on, and whether nothing seen moves there.
    last: Instant,
    calm: bool,
    /// Frames in a row that couldn't be drawn.
    failed: u32,
}

/// As much as falls on a 1080p screen, for this screen's size.
fn for_screen(c: world::Counts, mon: RECT) -> world::Counts {
    let k = (((mon.right - mon.left) as f32 * (mon.bottom - mon.top) as f32) / (1920.0 * 1080.0)).clamp(0.4, 2.5);
    let f = |n: usize| (n as f32 * k).round() as usize;
    world::Counts {
        snow: f(c.snow),
        rain: f(c.rain),
        petals: f(c.petals),
        leaves: f(c.leaves),
        sand: f(c.sand),
    }
}

/// How long a screen rests before what it draws with is let go.
const LET_GO: Duration = Duration::from_secs(5);

/// What a screen's overlay draws with, on the device the others are on.
///
/// (One device for all, on the graphics card Windows gives first, also when
/// screens are plugged into different ones. Each on its own card halves
/// Windows' graphics work while something falls, but tried on a laptop with
/// two, the second card then took as much more power as that saved, and more
/// than that with windows covering it all, and its driver 50 MB.)
fn surface(mon: RECT, hwnd: HWND, card: &mut Option<std::rc::Rc<gpu::Card>>) -> Result<gpu::Surface> {
    let c = match card {
        Some(c) => c,
        None => card.insert(gpu::Card::new()?),
    };
    gpu::Surface::new(c, hwnd, (mon.right - mon.left) as u32, (mon.bottom - mon.top) as u32)
}

/// The overlays, one a screen. What was falling and lying on a screen that
/// hasn't changed (`old`) goes on there.
fn make_screens(cfg: &config::Config, mut old: Vec<Screen>) -> Vec<Screen> {
    for sc in &old {
        close_quietly(sc.hwnd);
    }
    LOOK_AGAIN.store(true, Ordering::Relaxed);
    let mut out = Vec::new();
    let mut card = None;
    for (mon, scale) in monitors() {
        let (w, h) = ((mon.right - mon.left) as u32, (mon.bottom - mon.top) as u32);
        let hwnd = match create_window(mon) {
            Ok(h) => h,
            Err(e) => {
                nookly_core::store::write("ambience_crash.txt", &format!("window: {e}\n"));
                continue;
            }
        };
        let gpu = match surface(mon, hwnd, &mut card) {
            Ok(g) => g,
            Err(e) => {
                nookly_core::store::write("ambience_crash.txt", &format!("gpu: {e}\n"));
                close_quietly(hwnd);
                continue;
            }
        };
        let world = match old.iter().position(|o| o.mon == mon && o.scale == scale) {
            Some(i) => old.swap_remove(i).world,
            None => world::World::new(for_screen(cfg.counts, mon), w as f32, h as f32, scale, cfg.options()),
        };
        out.push(Screen {
            mon,
            scale,
            hwnd,
            gpu: Some(gpu),
            rested: None,
            idle: false,
            scene: ledges::Scene::default(),
            world,
            last_ptr: None,
            resting: false,
            filled: false,
            last: Instant::now(),
            calm: false,
            failed: 0,
        });
    }
    out
}

/// New settings, on every screen.
fn remake(screens: &mut [Screen], cfg: &config::Config) {
    for sc in screens {
        let world = std::mem::replace(&mut sc.world, world::World::new(Default::default(), 1.0, 1.0, 1.0, cfg.options()));
        sc.world = world.remade(for_screen(cfg.counts, sc.mon), cfg.options());
    }
}

fn close_quietly(hwnd: HWND) {
    QUIET_DESTROY.store(true, Ordering::Relaxed);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    QUIET_DESTROY.store(false, Ordering::Relaxed);
}

/// Process CPU time so far (kernel + user), for the spike's report.
fn cpu_time() -> Duration {
    unsafe {
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let _ = GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) * 100;
        Duration::from_nanos(t(k) + t(u))
    }
}

/// Where Windows' taskbars are and whether they show, as one number.
fn tray_signature() -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for t in nookly_core::shell::trays() {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(t, &mut r);
            let v = IsWindowVisible(t).as_bool() as i32;
            for x in [r.left, r.top, r.right, r.bottom, v] {
                h = (h ^ x as u32 as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    h
}

/// Nothing to be shown on any screen: the display is off, the PC is locked
/// or shows its screen saver (nobody to see it), or, if `full` counts,
/// Windows says a game or presentation runs.
fn away(full: bool) -> bool {
    DISPLAY_OFF.load(Ordering::Relaxed)
        || unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_NOT_PRESENT || full && (s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE))
}

/// A full-screen app, game or presentation on this screen (Ambience rests).
/// As the notch tells: the window in front covers the whole screen without
/// being merely maximized; or one does on this screen while you work on
/// another. (Or Windows says so: `away`.)
fn fullscreen(mon: RECT, now: &[ledges::Win]) -> bool {
    unsafe {
        if ledges::filled(mon, now) {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg.is_invalid() || IsZoomed(fg).as_bool() {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf) as usize;
        let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        if matches!(
            class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        ) {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(fg, &mut r).is_ok() && r.left <= mon.left && r.top <= mon.top && r.right >= mon.right && r.bottom >= mon.bottom
    }
}

fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

fn arg<T: std::str::FromStr>(args: &[String], name: &str) -> Option<T> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
}

/// Settings from the command line (testing), if any were given.
fn test_config(args: &[String]) -> Option<config::Config> {
    let names = [
        "--snow", "--count", "--rain", "--petals", "--leaves", "--sand", "--wind", "--over", "--fps",
    ];
    if !args.iter().any(|a| names.contains(&a.as_str())) {
        return None;
    }
    let n = |k: &str| arg::<usize>(args, k).unwrap_or(0);
    let counts = world::Counts {
        snow: arg(args, "--snow").or_else(|| arg(args, "--count")).unwrap_or(0),
        rain: n("--rain"),
        petals: n("--petals"),
        leaves: n("--leaves"),
        sand: n("--sand"),
    };
    let wind = match arg::<String>(args, "--wind").as_deref() {
        Some("left") => world::Wind::Breeze(-1.0),
        Some("right") => world::Wind::Breeze(1.0),
        Some("storm") => world::Wind::Storm,
        Some(v) => v.parse::<f32>().map_or(world::Wind::Still, |f| {
            if f == 0.0 {
                world::Wind::Still
            } else {
                world::Wind::Breeze(f.clamp(-1.0, 1.0) / 0.4)
            }
        }),
        None => world::Wind::Still,
    };
    Some(config::Config {
        counts,
        wind,
        around: !args.iter().any(|a| a == "--over"),
        settle: true,
        pointer: true,
        fps: arg(args, "--fps").unwrap_or(30.0),
        pause_fullscreen: false,
        pause_battery: false,
    })
}

/// Where the pointer is (overlay pixels, on this screen) and its button.
fn pointer_now(mon: RECT) -> Option<(f32, f32, bool, bool)> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        if p.x < mon.left || p.x >= mon.right || p.y < mon.top || p.y >= mon.bottom {
            return None;
        }
        // (Read, not hooked: the button's state now, and whether it went
        // down since we last asked. Clicks still go to whatever is under
        // the pointer.)
        let k = GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16;
        Some(((p.x - mon.left) as f32, (p.y - mon.top) as f32, k & 0x8000 != 0, k & 1 != 0))
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let args: Vec<String> = std::env::args().collect();
        let spike: Option<u64> = arg(&args, "--spike");
        let test = test_config(&args);
        let _mutex = CreateMutexW(None, true, if beside() { w!("Local\\Nookly.Ambience.Beside") } else { w!("Local\\Nookly.Ambience") });
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        // Which version this add-on is (the notch replaces one that doesn't
        // match it, after an update).
        if test.is_none() {
            nookly_core::store::write("ambience_version.txt", env!("CARGO_PKG_VERSION"));
        }
        SHAPE_CHANGED.store(RegisterWindowMessageW(nookly_core::shell::SHAPE_MSG), Ordering::Relaxed);
        SETTINGS_CHANGED.store(RegisterWindowMessageW(w!("Nookly.SettingsChanged")), Ordering::Relaxed);
        let mut cfg = test.unwrap_or_else(config::Config::load);
        let mut screens = make_screens(&cfg, Vec::new());
        // Make the overlays again then (there was no screen to show on, or
        // the graphics driver restarted), and how often that's been tried.
        let mut again: Option<Instant> = None;
        let mut tries = 0u32;
        watch_windows();
        let start = Instant::now();
        // When the next frame is due.
        let mut next = Instant::now();
        let (cpu0, mut frames, mut scans) = (cpu_time(), 0u64, 0u64);
        let mut last_bars = 0u64;
        let stage = stage(&args);
        // Cycles spent moving things, listing what to draw, and drawing.
        let mut spent_on = [0u64; 3];
        let mut drawn = 0u64;
        let display_off: Option<u32> = arg(&args, "--display-off");
        let (mut told, mut frames_at) = (0, Vec::new());
        // (`--warm <seconds>`: as if it had been falling that long.)
        if let (Some(st), Some(warm)) = (stage, arg::<u32>(&args, "--warm")) {
            for sc in screens.iter_mut() {
                sc.scene = ledges::staged(sc.mon, st);
                sc.world.sync(&sc.scene);
                for _ in 0..warm * 30 {
                    sc.world.step(1.0 / 30.0, &sc.scene);
                }
            }
        }
        // Resting (full screen, battery): checked about once a second.
        let mut looked = Instant::now() - Duration::from_secs(5);
        let mut looks = 0u32;
        let mut fine = Instant::now();
        let mut msg = MSG::default();
        'run: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'run;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if SCREENS_DIRTY.swap(false, Ordering::Relaxed) || again.is_some_and(|t| Instant::now() >= t) {
                again = None;
                if test.is_none() {
                    let new = config::Config::load();
                    if new != cfg {
                        cfg = new;
                        CONFIG_DIRTY.store(false, Ordering::Relaxed);
                        remake(&mut screens, &cfg);
                    }
                }
                screens = make_screens(&cfg, std::mem::take(&mut screens));
                SCENE_DIRTY.store(true, Ordering::Relaxed);
                looked = Instant::now() - Duration::from_secs(5);
            }
            if screens.is_empty() {
                // No screen (all off or unplugged), or no graphics just now:
                // try again shortly, then less and less often.
                if again.is_none() {
                    again = Some(Instant::now() + Duration::from_secs(1 << tries.min(5)));
                    tries += 1;
                }
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            if CONFIG_DIRTY.swap(false, Ordering::Relaxed) && test.is_none() {
                let new = config::Config::load();
                if new != cfg {
                    cfg = new;
                    remake(&mut screens, &cfg);
                    // (Letting go drops the piles: make them again.)
                    SCENE_DIRTY.store(true, Ordering::Relaxed);
                    looked = Instant::now() - Duration::from_secs(5);
                }
            }
            // (`--display-off <s>`: from then on, for nine seconds, as if
            // Windows said the display went off.)
            if let Some(at) = display_off
                && stage.is_some()
            {
                let s = start.elapsed().as_secs_f32() - at as f32;
                let phase = if s < 0.0 { 0 } else if s < 9.0 { 1 } else { 2 };
                if phase != told {
                    told = phase;
                    frames_at.push((frames, cpu_time()));
                    say_display(screens[0].hwnd, phase != 1);
                }
            }
            if looked.elapsed() >= Duration::from_secs(1) {
                looked = Instant::now();
                let none = away(cfg.pause_fullscreen) || (cfg.pause_battery && on_battery());
                // (What's full-screen changes only when windows do; now and
                // then anyway, should Windows not have said so.)
                looks = looks.wrapping_add(1);
                if !none && cfg.pause_fullscreen && (LOOK_AGAIN.swap(false, Ordering::Relaxed) || looks % 5 == 0) {
                    let now = ledges::windows_now();
                    for sc in screens.iter_mut() {
                        sc.filled = fullscreen(sc.mon, &now);
                    }
                }
                for i in 0..screens.len() {
                    let mut card = screens.iter().find_map(|s| s.gpu.as_ref()).map(|g| g.card());
                    let sc = &mut screens[i];
                    sc.idle &= sc.world.nothing();
                    let rest = none || (cfg.pause_fullscreen && sc.filled) || sc.idle;
                    if rest != sc.resting {
                        // Clear the screen once, then do (next to) nothing. The
                        // window goes too, so a game has the screen to itself.
                        if rest {
                            if let Some(g) = &mut sc.gpu {
                                let _ = g.draw(&[]);
                            }
                            sc.rested = Some(Instant::now());
                        } else if sc.gpu.is_none() {
                            // (No graphics just now: it's tried again below.)
                            sc.gpu = surface(sc.mon, sc.hwnd, &mut card).ok();
                        }
                        let _ = ShowWindow(sc.hwnd, if rest { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    }
                    sc.resting = rest;
                    // (Not at once: some things fill the screen for a moment.)
                    if rest && sc.rested.is_some_and(|t| t.elapsed() > LET_GO) {
                        sc.gpu = None;
                        sc.rested = None;
                    }
                }
            }
            if screens.iter().all(|sc| sc.resting) {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            let frame = Duration::from_secs_f64(1.0 / cfg.fps);
            let now = Instant::now();
            // Windows' taskbar sliding in and out (auto-hide) may move its
            // window without an event reaching us: compare where it is now
            // (a few cheap calls a frame).
            let bars = tray_signature();
            if bars != last_bars {
                last_bars = bars;
                SCENE_DIRTY.store(true, Ordering::Relaxed);
            }
            // (At most once a frame however many events came.)
            let read = SCENE_DIRTY.swap(false, Ordering::Relaxed);
            let wins = if read && stage.is_none() { ledges::windows_now() } else { Vec::new() };
            let (mut busy, mut calm) = (false, true);
            for sc in screens.iter_mut() {
                if read {
                    sc.scene = stage.map_or_else(|| ledges::read(sc.mon, &wins), |st| ledges::staged(sc.mon, st));
                    sc.world.sync(&sc.scene);
                    scans += 1;
                }
                if sc.resting {
                    sc.last = now;
                    continue;
                }
                // (Another screen may be drawn more often.)
                if sc.calm && !read && now - sc.last + frame / 2 < CALM {
                    busy |= sc.world.busy();
                    continue;
                }
                let dt = (now - sc.last).as_secs_f32().min(if sc.calm { 0.3 } else { 0.1 });
                sc.last = now;
                let ptr = if cfg.pointer { pointer_now(sc.mon) } else { None };
                sc.world.pointer = ptr.map(|(x, y, down, pressed)| {
                    let (vx, vy) = match sc.last_ptr {
                        Some((lx, ly)) if dt > 0.0 => ((x - lx) / dt, (y - ly) / dt),
                        _ => (0.0, 0.0),
                    };
                    world::Pointer {
                        x,
                        y,
                        vx,
                        vy,
                        down,
                        pressed,
                    }
                });
                sc.last_ptr = ptr.map(|p| (p.0, p.1));
                let c0 = cycles();
                // (Never far in one go: it would jump past what's there.)
                let steps = (dt / 0.1).ceil().max(1.0);
                for _ in 0..steps as u32 {
                    sc.world.step(dt / steps, &sc.scene);
                    if let Some(p) = &mut sc.world.pointer {
                        p.pressed = false;
                    }
                }
                let c1 = cycles();
                let list = sc.world.sprites(&sc.scene);
                drawn += list.len() as u64;
                let c2 = cycles();
                // (Lost: the graphics driver restarted or was updated.)
                sc.idle = list.is_empty();
                let shown = sc.gpu.as_mut().map_or(Err(Error::from(E_FAIL)), |g| g.draw(list));
                for (sum, c) in spent_on.iter_mut().zip([c1 - c0, c2 - c1, cycles() - c2]) {
                    *sum += c;
                }
                match shown {
                    Ok(()) => sc.failed = 0,
                    Err(_) => sc.failed += 1,
                }
                if sc.failed >= 3 && again.is_none() {
                    again = Some(Instant::now() + Duration::from_secs(1 << tries.min(5)));
                    tries += 1;
                }
                busy |= sc.world.busy();
                sc.idle &= !sc.world.busy();
                sc.calm = sc.world.calm();
                calm &= sc.calm;
            }
            frames += 1;
            // Drawing well for a while: the next trouble is a new one.
            if again.is_some() || screens.iter().any(|sc| sc.failed > 0) {
                fine = Instant::now();
            } else if fine.elapsed() >= Duration::from_secs(60) {
                tries = 0;
            }
            if let Some(s) = spike
                && start.elapsed().as_secs() >= s
            {
                let secs = start.elapsed().as_secs_f64();
                let cpu = (cpu_time() - cpu0).as_secs_f64();
                let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
                let sc = &screens[0];
                let mut report = format!(
                    "{:?} wind {:?} fps {}\nscreens {} (main {}x{} scale {})\nseconds {secs:.1}\nframes {frames} ({:.1} fps), presented {}, nothing to present {}\nscene reads {scans}, ledges {}, walls {}\ncpu {cpu:.3} s = {:.2}% of one core, {:.3}% of all {cores} cores\n",
                    cfg.counts,
                    cfg.wind,
                    cfg.fps,
                    screens.len(),
                    sc.mon.right - sc.mon.left,
                    sc.mon.bottom - sc.mon.top,
                    sc.scale,
                    frames as f64 / secs,
                    sc.gpu.as_ref().map_or(0, |g| g.presents),
                    sc.gpu.as_ref().map_or(0, |g| g.skipped),
                    sc.scene.ledges.len(),
                    sc.scene.walls.len(),
                    cpu / secs * 100.0,
                    cpu / secs * 100.0 / cores
                );
                let t = Instant::now();
                for _ in 0..50 {
                    std::hint::black_box(ledges::read(sc.mon, &ledges::windows_now()));
                }
                let k = |c: u64| c as f64 / frames.max(1) as f64 / 1000.0;
                report += &format!(
                    "thousand cycles a frame: moving {:.1}, listing {:.1}, drawing {:.1}; sprites a frame {:.0}, tiles drawn {:.0}\none read of the windows {:.2} ms\n",
                    k(spent_on[0]),
                    k(spent_on[1]),
                    k(spent_on[2]),
                    drawn as f64 / frames.max(1) as f64,
                    screens.iter().map(|s| s.gpu.as_ref().map_or(0, |g| g.tiles)).sum::<u64>() as f64 / frames.max(1) as f64,
                    t.elapsed().as_secs_f64() * 20.0
                );
                for w in frames_at.windows(2) {
                    report += &format!("display off: {} frames, {:?} of processor time in 9 s\n", w[1].0 - w[0].0, w[1].1 - w[0].1);
                }
                let wd = &sc.world;
                report += &format!(
                    "landings {}, side touches {}, shakes {}, splashes {}, runs down sides {}, scooped {}\npresent failed {} last {:#x}\n{}",
                    wd.landings,
                    wd.touches,
                    wd.shakes,
                    wd.splashes,
                    wd.runs,
                    wd.scoops,
                    sc.gpu.as_ref().map_or(0, |g| g.failed),
                    sc.gpu.as_ref().map_or(0, |g| g.last_hr),
                    wd.report()
                );
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::fs::write(exe.with_file_name("ambience_spike.txt"), report);
                }
                break;
            }
            // Sleep until the next frame is due (or now, when it's late).
            // Nothing falling or moving (every effect off, the water dried):
            // just look now and then (the pointer, windows moving). The same,
            // more often, where windows hide all that moves.
            let wait = if !busy { Duration::from_millis(500) } else if calm { CALM } else { frame };
            next = (next + wait).min(now + wait).max(Instant::now());
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
        for sc in screens.drain(..) {
            close_quietly(sc.hwnd);
        }
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
}

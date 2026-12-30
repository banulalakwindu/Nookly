//! The Settings window: a small rounded window of its own, in the notch's
//! style and theme, instead of a big panel inside the notch. Three tabs, each
//! with a master switch: Notch (every setting, in sections, plus the Widgets
//! panel), Taskbar (the optional taskbar add-on: get it, switch it on, and
//! its own sections) and Ambience (the optional desktop effect add-on).
//!
//! Kept cheap: the window and its drawing surface exist only while it is
//! open (closing frees both), it draws only when something changes (a click,
//! the mouse moving onto another control), and its only timers run while
//! the Mascot tiles or the Widgets section are on screen, or, with Liquid
//! Glass, to look now and then whether what's behind it changed.

use super::*;
use windows::Win32::UI::Input::Ime::{CFS_POINT, COMPOSITIONFORM, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow};

/// Window size (DIPs).
pub(super) const SW_W: f32 = 760.0;
pub(super) const SW_H: f32 = 560.0;
/// Outer padding, and the header strip you can drag the window by.
const SW_PAD: f32 = 20.0;
const HEAD_H: f32 = 74.0;
const SIDE_W: f32 = 180.0;
/// Height of a setting row (title, a line of explanation, a switch).
const ROW_H: f32 = 46.0;

// Settings action ids (the hits' module index is `SETTINGS`).
pub(super) const S_CLOSE: u32 = 1;
pub(super) const S_TAB: u32 = 2; // + 0 Notch, 1 Taskbar
pub(super) const S_MASTER: u32 = 4;
pub(super) const S_MASTER_TASKBAR: u32 = 5;
pub(super) const S_MINIMIZE: u32 = 6;
pub(super) const S_TAB_AMBIENCE: u32 = 7;
pub(super) const S_MASTER_AMBIENCE: u32 = 8;
pub(super) const S_STYLE: u32 = 10; // + index into NotchStyle::ALL
pub(super) const S_EDGE: u32 = 20; // + index into Edge::ALL
pub(super) const S_CENTER: u32 = 30;
pub(super) const S_MASCOT: u32 = 40; // 0 = clock only, 1.. = Mascot::ALL[i - 1]
pub(super) const S_STARTUP: u32 = 60;
pub(super) const S_VOLUME: u32 = 61;
pub(super) const S_UPDATES: u32 = 62;
pub(super) const S_DATA: u32 = 63;
pub(super) const S_GITHUB: u32 = 64;
pub(super) const S_QUIT: u32 = 65;
pub(super) const S_CLIP_ON: u32 = 66;
pub(super) const S_PRIVACY: u32 = 67;
pub(super) const S_CLIP_MODE: u32 = 70; // + index into ClipMode::ALL
pub(super) const S_SOUND: u32 = 80; // + index into Sound::ALL
pub(super) const S_NOTIF_ON: u32 = 100;
pub(super) const S_NOTIF_TEXT: u32 = 101;
pub(super) const S_NOTIF_BANNERS: u32 = 102;
pub(super) const S_NOTIF_UNMUTE: u32 = 103;
pub(super) const S_POLICY: u32 = 104;
pub(super) const S_MASCOT_ALWAYS: u32 = 105;
pub(super) const S_MASCOT_POS: u32 = 106; // + 0 left, 1 centre, 2 right
pub(super) const S_UPDATE_AUTO: u32 = 109;
pub(super) const S_CLOCK12: u32 = 110;
pub(super) const S_MAKE_ROOM: u32 = 111;
pub(super) const S_COPY_TOAST: u32 = 112;
pub(super) const S_TASKBAR_PET: u32 = 113;
pub(super) const S_TOUR: u32 = 114;
pub(super) const S_GOTO_MASCOT: u32 = 115;
pub(super) const S_TURN_ON_WIDGETS: u32 = 116;
pub(super) const S_THEME: u32 = 200; // + index into THEMES
/// Settings > Taskbar.
/// Settings > Ambience (keys: see src/bin/nookly-ambience/config.rs).
pub(super) const S_AMB_FX: u32 = 600; // + index into AMB_FX
pub(super) const S_AMB_AMOUNT: u32 = 610; // + 0 light, 1 normal, 2 heavy
pub(super) const S_AMB_WIND: u32 = 615; // + index into AMB_WIND
pub(super) const S_AMB_SETTLE: u32 = 620;
pub(super) const S_AMB_AROUND: u32 = 621;
pub(super) const S_AMB_POINTER: u32 = 622;
pub(super) const S_AMB_FULLSCREEN: u32 = 623;
pub(super) const S_AMB_BATTERY: u32 = 624;
pub(super) const S_AMB_FPS: u32 = 625; // + 0 30 fps, 1 60 fps
pub(super) const S_AMB_GET: u32 = 690;
pub(super) const S_AMB_REMOVE: u32 = 691;
pub(super) const S_BAR_SECTION: u32 = 700; // + index into BAR_SECTIONS
pub(super) const S_BAR_GET: u32 = 710;
pub(super) const S_BAR_REMOVE: u32 = 711;
pub(super) const S_BAR_AUTOHIDE: u32 = 712;
pub(super) const S_BAR_HOVER: u32 = 713;
pub(super) const S_BAR_FOLLOW: u32 = 714;
pub(super) const S_BAR_SOLID: u32 = 715;
pub(super) const S_BAR_WHEEL: u32 = 716;
pub(super) const S_BAR_DESKTOP: u32 = 717;
pub(super) const S_BAR_SCREENS: u32 = 718;
pub(super) const S_BAR_EACH: u32 = 719;
pub(super) const S_BAR_SIZE: u32 = 720; // + 0 smaller, 1 normal, 2 larger
pub(super) const S_BAR_SHOW: u32 = 750; // + index into barcfg::ITEMS
pub(super) const S_BAR_THEME: u32 = 760; // + index into THEMES
pub(super) const S_BAR_VIEW: u32 = 780; // + 0 previews, 1 list
pub(super) const S_BAR_MAX: u32 = 785; // + 0 Fit, 1 fewer, 2 more
pub(super) const S_BAR_MORE: u32 = 795; // + 0 dots, 1 stacked icons
/// Settings > Taskbar > Widgets: + index into the widget catalog.
pub(super) const S_BAR_WID_UP: u32 = 800;
pub(super) const S_BAR_WID_DOWN: u32 = 850;
pub(super) const S_BAR_WID_SHOW: u32 = 900; // (+ position: take it off)
/// + position x 4 + size (Small, Medium, Large, Wide).
pub(super) const S_BAR_WID_SIZE: u32 = 4000;
/// + index into barcfg::CATALOG.
pub(super) const S_BAR_WID_ADD: u32 = 4300;
/// + index into barcfg::GROUPS (the Add widgets page's filter).
pub(super) const S_BAR_WID_GROUP: u32 = 4400;
/// The grips to drag by: + row in Settings > Taskbar > Sections' list, and
/// + place in Widgets' list.
pub(super) const S_BAR_GRIP: u32 = 4700;
/// Settings > Taskbar > Apps > most apps shown: Fit (as many as fit, the
/// default) or any number from 1 to 60; leaving Fit starts at 8.
const BAR_MAX_START: usize = 8;
const BAR_MAX_TOP: usize = 60;
/// The Taskbar tab's sections.
/// Settings > Taskbar > Other screens: + index into barcfg::ITEMS, and (from
/// 20) + a widget's place.
pub(super) const S_BAR_OTHER: u32 = 5400;
pub(super) const BAR_OTHER: u8 = 5;
pub(super) const BAR_STYLE: u8 = 6;
pub(super) const BAR_PARTS: u8 = 1;
/// Settings > Taskbar > Sections: + where the style puts them, the line
/// between them, one more, back to how it comes; and for a section (+ its
/// place) narrower, wider, automatic, what more than fits does (x 2 + 0
/// scroll, 1 shrink), and taking its break away.
pub(super) const S_SEC_ALIGN: u32 = 5600;
pub(super) const S_SEC_LINE: u32 = 5610;
pub(super) const S_SEC_ADD: u32 = 5611;
pub(super) const S_SEC_RESET: u32 = 5612;
pub(super) const S_SEC_LESS: u32 = 5620;
pub(super) const S_SEC_MORE: u32 = 5630;
pub(super) const S_SEC_AUTO: u32 = 5640;
pub(super) const S_SEC_FIT: u32 = 5650;
pub(super) const S_SEC_JOIN: u32 = 5670;
/// Its name: rename it.
pub(super) const S_SEC_NAME: u32 = 5680;
/// Split apps between sections; and an app's row: back with the others.
pub(super) const S_SEC_SPLIT: u32 = 5613;
pub(super) const S_APP_BACK: u32 = 5700;
/// Settings > Notch > Appearance: the options of the styles away from the
/// edge (+ index into free::OPTIONS x 10 + choice), and copying the taskbar's.
pub(super) const S_NOTCH_OPTION: u32 = 6000;
pub(super) const S_NOTCH_MATCH: u32 = 6050;
const RESET_NOTE: &str = "Click Reset again to put the sections back as they come (your widgets stay)";
/// The order the sections are listed in (Style right after General).
const BAR_LISTED: [u8; 7] = [0, BAR_STYLE, 1, 2, 3, 4, BAR_OTHER];
pub(super) const BAR_SECTIONS: [(&str, &str, &str); 7] = [
    (glyph::SETTINGS, "General", "How the taskbar shows and behaves"),
    ("\u{E8FD}", "Sections", "Everything on the taskbar, in order, in sections of your own"),
    ("\u{ECAA}", "Apps", "Hovering an app, how many show, and collections"),
    ("\u{E790}", "Theme", "The same as the notch, or a theme of the taskbar's own"),
    ("\u{E710}", "Add widgets", "Every widget there is: click one to put it on the taskbar, again to take it off"),
    ("\u{E7F4}", "Other screens", "A taskbar on your other screens, and what it shows there"),
    ("\u{E771}", "Style", "The taskbar's shape, and where it sits"),
];
/// Settings > Taskbar > Style: + index into barcfg::Style::ALL, and into
/// each option's choices (`BAR_OPTIONS`, ten to an option).
pub(super) const S_BAR_STYLE: u32 = 3940;
pub(super) const S_BAR_OPTION: u32 = 3950;
/// Settings > Taskbar > Theme: colours from the wallpaper.
pub(super) const S_BAR_WALL: u32 = 3935;
/// The options of the styles but Notch: setting, label, its choices.
type BarOption = (&'static str, &'static str, &'static [(&'static str, &'static str)]);
pub(super) const BAR_OPTIONS: [BarOption; 5] = [
    ("bar_edge", "Screen edge", &[("bottom", "Bottom"), ("top", "Top"), ("left", "Left"), ("right", "Right")]),
    ("bar_thick", "Thickness", &[("s", "Slim"), ("m", "Normal"), ("l", "Thick")]),
    ("bar_corners", "Corners", &[("round", "Round"), ("soft", "Soft"), ("square", "Square")]),
    ("bar_gap", "Gap from the edge", &[("0", "None"), ("4", "Small"), ("8", "Normal"), ("14", "Large")]),
    ("bar_opacity", "Background", &[("100", "Solid"), ("85", "85%"), ("70", "70%"), ("50", "50%")]),
];
/// Settings > Taskbar > Theme: Yours, its colours, and making them readable.
pub(super) const S_BAR_CUSTOM: u32 = 3900;
pub(super) const S_BAR_CBG: u32 = 3910; // + index into CUSTOM_BG
pub(super) const S_BAR_CTEXT: u32 = 3920; // + index into CUSTOM_TEXT
pub(super) const S_BAR_CFIX: u32 = 3930;
pub(super) const S_SECONDS: u32 = 210;
pub(super) const S_CUSTOM: u32 = 230;
pub(super) const S_GLOW: u32 = 231;
pub(super) const S_MOTION: u32 = 232;
pub(super) const S_SIZE: u32 = 233; // + 0 smaller, 1 normal, 2 larger
pub(super) const S_CFIX: u32 = 236;
pub(super) const S_TAB_HOVER: u32 = 237;
pub(super) const S_CBG: u32 = 240; // + index into CUSTOM_BG
pub(super) const S_CTEXT: u32 = 250; // + index into CUSTOM_TEXT
pub(super) const S_HIDEAPP_ADD: u32 = 260;
pub(super) const S_HIDEAPP: u32 = 261; // + index
pub(super) const S_PROFILE: u32 = 280; // + index into features::PROFILES
pub(super) const S_PROFILE_AUTO: u32 = 285;
pub(super) const S_FEATURE: u32 = 300; // + index into features::FEATURES
pub(super) const S_PRESET: u32 = 330; // + index into features::PRESETS
pub(super) const S_HOTKEY: u32 = 340; // + index into features::HOTKEYS
pub(super) const S_EXPORT: u32 = 350;
pub(super) const S_IMPORT: u32 = 351;
pub(super) const S_IMPORT_OK: u32 = 352;
pub(super) const S_IMPORT_NO: u32 = 353;
pub(super) const S_MOUSE: u32 = 360; // + 0.. wheel, + 10.. middle, + 20.. double-click
pub(super) const S_SECTION: u32 = 400; // + index into SECTIONS
pub(super) const CUSTOM_BG: [u32; 8] = [0x000000, 0x1B1B2F, 0x0F3D3E, 0x3B1F2B, 0x2E2A24, 0xF2F2F2, 0xFFF4E0, 0xE6F0FF];
pub(super) const CUSTOM_TEXT: [u32; 8] = [0xFFFFFF, 0xF5F5F7, 0xFFE7B3, 0xCFFAF0, 0x111111, 0x2B2B2B, 0x3A2E1C, 0x0B2545];

/// The Notch tab's sections: (icon, name, what's in it).
pub(super) const SECTIONS: [(&str, &str, &str); 11] = [
    ("\u{E771}", "Appearance", "Style, place and size of the notch"),
    ("\u{E790}", "Theme", "Colours, the clock, and the song's glow while music plays"),
    ("\u{E76E}", "Mascot", "A little friend for the idle notch, or your taskbar"),
    ("\u{E8FD}", "Panels", "The order of the panels in the notch: drag them where you like"),
    ("\u{E8A9}", "Features", "Switch on what you use. What's off doesn't run at all."),
    ("\u{ECA5}", "Live & status", "What the closed notch shows: live activities while they happen, and status values"),
    (glyph::BELL, "Alerts", "Sounds, notifications, and how each alert shows"),
    ("\u{E707}", "Location", "Your place, for the weather and (if you like) prayer times"),
    ("\u{E72E}", "Privacy", "Mic & camera dots, clipboard history, apps to hide for"),
    ("\u{E765}", "Shortcuts", "Keyboard shortcuts anywhere in Windows, and the mouse on the notch"),
    (glyph::SETTINGS, "General", "Startup, updates, moving to another PC, and about"),
];
pub(super) const SEC_THEME: u8 = 1;
pub(super) const SEC_MASCOT: u8 = 2;
pub(super) const SEC_PANELS: u8 = 3;
pub(super) const SEC_FEATURES: u8 = 4;
pub(super) const SEC_WIDGETS: u8 = 5;
pub(super) const SEC_ALERTS: u8 = 6;
pub(super) const SEC_LOCATION: u8 = 7;
pub(super) const SEC_PRIVACY: u8 = 8;
pub(super) const SEC_SHORTCUTS: u8 = 9;
pub(super) const SEC_GENERAL: u8 = 10;
/// Settings > Panels: a panel card (+ its place in the order), and reset.
pub(super) const S_ORDER: u32 = 500;
pub(super) const S_ORDER_RESET: u32 = 470;
/// Settings > Alerts: its two pages (+ 0 sounds & notifications, 1 each alert).
pub(super) const S_ALERT_VIEW: u32 = 480;

const TIMER_ANIM: usize = 1;
/// One-shot redraw (the "Checking..." label goes back after a few seconds).
const TIMER_REDRAW: usize = 2;
/// Liquid Glass: a look at the pixels around the window. Something moving
/// there: often; else twice a second, less with nobody at the PC.
const TIMER_BEHIND: usize = 3;
/// While a row is dragged: the list scrolls near its ends.
const TIMER_DRAG: usize = 4;
const BEHIND_LIVE_MS: u32 = 100;
const BEHIND_MS: u32 = 500;
const BEHIND_IDLE_MS: u32 = 1500;
/// ...and a fresh picture this often (s) whatever the look says.
const BEHIND_EVERY: f32 = 8.0;

/// Liquid Glass: what's behind the window, blurred, as last drawn.
struct Behind {
    bmp: windows::Win32::Graphics::Direct2D::ID2D1Bitmap,
    generation: u32,
    /// Where the window was (px), and the picture's place in it (DIPs).
    pos: (i32, i32),
    at: Rect,
}

/// A section's name being typed.
#[derive(Clone, Default)]
struct Rename {
    sec: usize,
    text: String,
    /// The caret (a byte in `text`), or all of it is selected.
    at: usize,
    all: bool,
    /// Clicked there: the caret goes to the letter nearest.
    click: Option<f32>,
    /// The first half of a character that comes in two (WM_CHAR).
    half: Option<u16>,
    /// Where the caret was drawn, for the window an input method opens.
    caret: (f32, f32),
}

impl Rename {
    fn put(&mut self, c: &str) {
        if self.all {
            self.text.clear();
            (self.at, self.all) = (0, false);
        }
        for c in c.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() < crate::barcfg::NAME_MAX {
                self.text.insert(self.at, c);
                self.at += c.len_utf8();
            }
        }
    }
    fn unit(&mut self, u: u16) {
        let units: Vec<u16> = self.half.take().into_iter().chain([u]).collect();
        if (0xD800..0xDC00).contains(&u) {
            self.half = Some(u);
        } else if let Ok(c) = String::from_utf16(&units) {
            self.put(&c);
        }
    }
    /// Left, right, Home, End, Backspace, Delete, and Ctrl+A.
    fn key(&mut self, vk: u16, ctrl: bool) {
        let before = self.text[..self.at].chars().next_back().map_or(0, char::len_utf8);
        let after = self.text[self.at..].chars().next().map_or(0, char::len_utf8);
        match vk {
            0x41 if ctrl => self.all = true,
            0x08 | 0x2E if self.all => self.put(""),
            0x08 => {
                self.at -= before;
                self.text.drain(self.at..self.at + before);
            }
            0x2E => drop(self.text.drain(self.at..self.at + after)),
            0x25 => (self.at, self.all) = (if self.all { 0 } else { self.at - before }, false),
            0x27 => (self.at, self.all) = (if self.all { self.text.len() } else { self.at + after }, false),
            0x24 => (self.at, self.all) = (0, false),
            0x23 => (self.at, self.all) = (self.text.len(), false),
            _ => {}
        }
    }
}

/// What the Sections list keeps from one drawing to the next.
struct ListState<'a> {
    view: &'a mut Rect,
    rows: &'a mut Vec<Rect>,
    at: Option<usize>,
    show: Option<usize>,
    rename: &'a mut Option<Rename>,
}

/// The Sections list: the layout, its rows, and the pinned apps among them
/// that are with the other apps (none unless they're split).
pub(super) fn bar_rows(st: &Settings) -> (crate::barcfg::Layout, Vec<crate::barcfg::Row>, Vec<crate::barcfg::Pin>) {
    use crate::barcfg::*;
    let l = sections(st);
    let pins = if split_apps(st) { loose_pins(&l, &read_pins()) } else { Vec::new() };
    let rows = rows_with(&l, pins.len());
    (l, rows, pins)
}

/// Move a thing's row (or a pinned app's): where it is then.
fn move_bar_row(st: &mut Settings, from: usize, to: usize) -> usize {
    let keys: Vec<String> = bar_rows(st).2.into_iter().map(|p| p.key).collect();
    crate::barcfg::move_row_with(st, &keys, from, to)
}

/// The place in `cells` (one under the other) a drag at `y` is over.
fn drop_at(cells: &[Rect], y: f32) -> usize {
    cells.iter().rposition(|c| c.y - 2.0 <= y).unwrap_or(0)
}

pub struct SettingsWin {
    pub hwnd: HWND,
    pub gfx: Gfx,
    pub hits: Vec<Hit>,
    mouse: (f32, f32),
    tracking: bool,
    /// The control pressed, and where.
    press: Option<(Hit, (f32, f32))>,
    /// A drag inside the Widgets panel (its Order list) is running.
    dragging: bool,
    /// Settings > Panels: the card being dragged, and where each card was
    /// drawn (to find where it's dropped).
    order_drag: Option<usize>,
    order_cells: Vec<Rect>,
    /// Settings > Taskbar > Sections or Widgets: the row being dragged by its
    /// grip (which list, its place), and where each row was drawn.
    list_drag: Option<(u32, usize)>,
    list_cells: Vec<Rect>,
    /// Which row each of those is (barcfg::rows).
    list_slots: Vec<usize>,
    /// The Sections list: where it was drawn, and every row of it; the row
    /// the keys are on (and whether to show that); one to scroll to; a
    /// section being renamed.
    list_view: Rect,
    list_rows: Vec<Rect>,
    list_at: Option<usize>,
    list_keys: bool,
    list_show: Option<usize>,
    rename: Option<Rename>,
    /// A note under the Sections list and when it was said.
    bar_note: Option<(&'static str, f64)>,
    /// Settings > Taskbar > Widgets: how far its list is scrolled, and how
    /// far it can go.
    pub(super) list_scroll: f32,
    list_max: f32,
    /// Settings > Alerts: 0 sounds & notifications, 1 how each alert shows.
    pub alert_view: u8,
    /// Control under the mouse when last drawn (redraw only when it changes).
    hover_id: Option<(usize, u32)>,
    /// Window position on screen (px).
    pos: (i32, i32),
    scale: f32,
    /// 0 Notch, 1 Taskbar, 2 Ambience.
    pub tab: u8,
    pub section: u8,
    /// The Taskbar tab's section (index into BAR_SECTIONS).
    pub bar_section: u8,
    /// Settings > Taskbar > Add widgets: which kind it lists.
    pub bar_group: u8,
    animating: u32,
    /// Liquid Glass: the picture behind the window, whether it's bright
    /// (light glass), whether to take a new one and when it was taken, the
    /// last look around the window and the timer's pace.
    behind: Option<Behind>,
    glass_light: bool,
    behind_due: bool,
    behind_at: std::time::Instant,
    behind_look: Option<u64>,
    behind_ms: u32,
    /// The window is being dragged: the whole desktop once, blurred, and
    /// each step shows its part (taken with the first step).
    moving: bool,
    desktop: Option<(RECT, crate::glass::Backdrop)>,
    /// Self-test: space left at the bottom of each section, and labels that
    /// don't fit their control (only measured in test and docs runs).
    pub room: [f32; SECTIONS.len()],
    pub tight: Vec<String>,
}

impl SettingsWin {
    /// Create the (still hidden) window, centred on the screen with the mouse.
    fn create() -> Option<SettingsWin> {
        unsafe {
            static REG: std::sync::Once = std::sync::Once::new();
            let hinst = GetModuleHandleW(None).ok()?;
            REG.call_once(|| {
                let hi: HINSTANCE = hinst.into();
                // The exe's own icon (stamped by build.ps1), else the tray icon.
                let icon = LoadIconW(Some(hi), PCWSTR(1 as *const u16)).unwrap_or_else(|_| make_tray_icon());
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(settings_proc),
                    hInstance: hi,
                    lpszClassName: w!("NooklySettings"),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    hIcon: icon,
                    hIconSm: icon,
                    ..Default::default()
                };
                RegisterClassExW(&wc);
            });
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let scale = dx as f32 / 96.0;
            let (pw, ph) = ((SW_W * scale).ceil() as i32, (SW_H * scale).ceil() as i32);
            let r = mi.rcWork;
            let x = r.left + ((r.right - r.left) - pw).max(0) / 2;
            let y = r.top + ((r.bottom - r.top) - ph).max(0) / 2;
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_APPWINDOW,
                w!("NooklySettings"),
                w!("Nookly Settings"),
                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                x,
                y,
                pw,
                ph,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?;
            let Ok(gfx) = Gfx::new(pw, ph) else {
                let _ = DestroyWindow(hwnd);
                return None;
            };
            Some(SettingsWin {
                hwnd,
                gfx,
                hits: Vec::new(),
                mouse: (-1e4, -1e4),
                tracking: false,
                press: None,
                dragging: false,
                order_drag: None,
                order_cells: Vec::new(),
                list_drag: None,
                list_cells: Vec::new(),
                list_slots: Vec::new(),
                list_view: Rect::default(),
                list_rows: Vec::new(),
                list_at: None,
                list_keys: false,
                list_show: None,
                rename: None,
                bar_note: None,
                list_scroll: 0.0,
                list_max: 0.0,
                alert_view: 0,
                hover_id: None,
                pos: (x, y),
                scale,
                tab: 0,
                section: 0,
                bar_section: 0,
                bar_group: 0,
                animating: 0,
                behind: None,
                glass_light: false,
                behind_due: false,
                behind_at: std::time::Instant::now(),
                behind_look: None,
                behind_ms: 0,
                moving: false,
                desktop: None,
                room: [0.0; SECTIONS.len()],
                tight: Vec::new(),
            })
        }
    }

    /// Change the drawing scale (DPI change, docs renders).
    pub(super) fn set_scale(&mut self, s: f32) {
        self.scale = s;
        let _ = self.gfx.resize((SW_W * s).ceil() as i32, (SW_H * s).ceil() as i32);
    }

    /// The window's place on the screen (px).
    fn area(&self) -> RECT {
        RECT { left: self.pos.0, top: self.pos.1, right: self.pos.0 + self.gfx.pw, bottom: self.pos.1 + self.gfx.ph }
    }

    /// Liquid Glass: have the picture of what's behind the window (a new one
    /// when it's due, or the window moved), and pick light or dark glass.
    fn look_behind(&mut self) {
        let fresh = self.behind.as_ref().is_some_and(|b| b.generation == self.gfx.generation && b.pos == self.pos);
        if fresh && !self.behind_due {
            return;
        }
        self.behind_due = false;
        self.behind_at = std::time::Instant::now();
        let all = desktop_area();
        let win = self.area();
        // Only what's on a screen: past it a grab is black.
        let r = RECT { left: win.left.max(all.left), top: win.top.max(all.top), right: win.right.min(all.right), bottom: win.bottom.min(all.bottom) };
        let (w, h, mut px, lum, r) = if crate::modules::agents::ISOLATED.load(std::sync::atomic::Ordering::Relaxed) {
            // Renders and tests: a made-up background, as for the notch.
            let (w, h) = ((self.gfx.pw / 4).max(2) as u32, (self.gfx.ph / 4).max(2) as u32);
            let kind = std::env::var("NOOKLY_RENDER_BACKDROP").unwrap_or_else(|_| "color".into());
            let got = if kind.ends_with(".raw") { crate::glass::from_raw_file(&kind, w, h) } else { Some(crate::glass::sample(&kind, w, h)) };
            let Some((w, h, px, lum)) = got else { return };
            (w, h, px, lum, win)
        } else if self.moving {
            if self.desktop.is_none() {
                self.desktop = crate::glass::capture_behind(self.hwnd, all).map(|b| (all, b));
            }
            let Some((from, b)) = &self.desktop else { return };
            let Some(part) = crate::glass::part(b, *from, r) else { return };
            part
        } else {
            let Some((w, h, px, lum)) = crate::glass::capture_behind(self.hwnd, r) else { return };
            (w, h, px, lum, r)
        };
        // (A little hysteresis: no flicker between the two.)
        if lum > 0.62 {
            self.glass_light = true;
        } else if lum < 0.5 {
            self.glass_light = false;
        }
        crate::glass::tame(&mut px, self.glass_light);
        let k = self.scale;
        let at = Rect::new((r.left - win.left) as f32 / k, (r.top - win.top) as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k);
        let generation = self.gfx.generation;
        if let Some(b) = self.behind.as_mut().filter(|b| b.generation == generation) {
            if crate::gfx::refill_bitmap(&b.bmp, w, h, &px) {
                (b.pos, b.at) = (self.pos, at);
                return;
            }
        }
        self.behind = self.gfx.make_bitmap(w, h, &px).map(|bmp| Behind { bmp, generation, pos: self.pos, at });
    }

    /// Liquid Glass, on its timer: did anything change around the window?
    /// (What's around it can be seen without hiding it, so that's cheap.)
    /// True: draw it again. Sets the timer's pace.
    fn check_behind(&mut self, idle: bool) -> bool {
        let w = self.area();
        let (gap, th) = (6, 4);
        let look = crate::glass::probe(&[
            RECT { left: w.left, top: w.top - gap - th, right: w.right, bottom: w.top - gap },
            RECT { left: w.left, top: w.bottom + gap, right: w.right, bottom: w.bottom + gap + th },
            RECT { left: w.left - gap - th, top: w.top, right: w.left - gap, bottom: w.bottom },
            RECT { left: w.right + gap, top: w.top, right: w.right + gap + th, bottom: w.bottom },
        ]);
        let changed = self.behind_look.is_some() && look != self.behind_look;
        self.behind_look = look;
        let ms = if changed { BEHIND_LIVE_MS } else if idle { BEHIND_IDLE_MS } else { BEHIND_MS };
        // Just stopped: one more, for what the last picture missed.
        let settled = !changed && self.behind_ms == BEHIND_LIVE_MS;
        self.pace_behind(ms);
        self.behind_due |= changed || settled || self.behind_at.elapsed().as_secs_f32() > BEHIND_EVERY;
        self.behind_due
    }

    /// Set the glass timer's pace (0: stop it).
    fn pace_behind(&mut self, ms: u32) {
        if ms == self.behind_ms {
            return;
        }
        self.behind_ms = ms;
        unsafe {
            if ms > 0 {
                SetTimer(Some(self.hwnd), TIMER_BEHIND, ms, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_BEHIND);
                self.behind_look = None;
            }
        }
    }

    pub(super) fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().rev().find(|h| h.rect.contains(x, y)).copied()
    }
}

/// All the screens together (px).
fn desktop_area() -> RECT {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
    }
}

extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let res = with_app(|a| {
        let r = a.settings_msg(hwnd, msg, wp, lp);
        (r, std::mem::take(&mut a.deferred))
    });
    if let Some((r, deferred)) = res {
        run_deferred(deferred);
        run_open_later();
        if let Some(r) = r {
            return r;
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

impl App {
    /// The notch's master switch (Settings > Notch). Off: the notch is
    /// hidden and none of its features run.
    pub fn notch_on(&self) -> bool {
        self.settings.extra.get("notch_on").map_or(true, |v| v != "0")
    }

    /// Open the Settings window (gear, right-click on the notch or the
    /// taskbar mascot, tray icon), or bring it forward if it is open.
    pub fn open_settings(&mut self) {
        self.open_settings_at(None);
    }

    /// Open Settings on the Taskbar tab.
    pub fn open_settings_taskbar(&mut self) {
        self.open_settings();
        if let Some(sw) = self.swin.as_mut() {
            sw.tab = 1;
        }
        self.sw_render();
    }

    /// Open Settings on a section of the Notch tab.
    pub fn open_settings_at(&mut self, section: Option<u8>) {
        self.startup_cache = tray::startup_enabled();
        // The notch closes; the mouse may still be on it, so it must not
        // reopen until the mouse has left once.
        if self.onboarding.is_none() {
            if let Some(k) = self.keyboard {
                self.modules[k].blur();
                self.release_keyboard();
            }
            self.expanded = false;
            self.more_open = false;
            self.leave_at = None;
            if self.hover {
                self.hover_block = true;
            }
        }
        if self.swin.is_none() {
            self.swin = SettingsWin::create();
        }
        let Some(sw) = self.swin.as_mut() else { return };
        if let Some(s) = section {
            sw.tab = 0;
            sw.section = s.min(SECTIONS.len() as u8 - 1);
        }
        let h = sw.hwnd;
        self.sw_render();
        // Self-test and docs renders never show it.
        if !crate::modules::agents::ISOLATED.load(std::sync::atomic::Ordering::Relaxed) {
            unsafe {
                let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
                let _ = SetForegroundWindow(h);
                // Restored, Windows may have put it elsewhere (its screen is
                // gone), and WM_MOVE can't reach us in here.
                let mut r = RECT::default();
                if GetWindowRect(h, &mut r).is_ok() {
                    if let Some(sw) = self.swin.as_mut() {
                        sw.pos = (r.left, r.top);
                    }
                }
            }
            // Now that it shows, the timers can start.
            self.sw_render();
        }
        self.request_frame();
    }

    /// Close the window and free everything it held.
    pub fn close_settings(&mut self) {
        self.sw_name_done(true);
        self.sw_blur();
        self.stop_recording();
        if let Some(sw) = self.swin.take() {
            unsafe {
                let _ = KillTimer(Some(sw.hwnd), TIMER_ANIM);
                let _ = KillTimer(Some(sw.hwnd), TIMER_REDRAW);
                let _ = KillTimer(Some(sw.hwnd), TIMER_BEHIND);
                let _ = DestroyWindow(sw.hwnd);
            }
        }
    }

    /// The Widgets panel, when Settings shows it.
    fn widgets_index(&self) -> Option<usize> {
        self.modules.iter().position(|m| m.title() == "Widgets")
    }

    /// Settings is showing module `i` (the Widgets panel) right now.
    pub(super) fn sw_hosts(&self, i: usize) -> bool {
        self.swin.as_ref().and_then(sw_widgets_view).is_some() && self.widgets_index() == Some(i)
    }

    /// Move a panel in the tab bar's order (Settings > Panels).
    pub(super) fn move_panel(&mut self, from: usize, to: usize) {
        let mut v: Vec<String> = self.tab_list().iter().map(|&i| self.modules[i].title().to_string()).collect();
        if from >= v.len() {
            return;
        }
        let t = v.remove(from);
        v.insert(to.min(v.len()), t);
        // Panels that are off keep their place after the ones that are on.
        for t in panel_order(&self.settings) {
            if !v.contains(&t) {
                v.push(t);
            }
        }
        self.settings.extra.insert("panel_order".into(), v.join("|"));
        self.settings.save();
        self.request_frame();
    }

    /// Done renaming a section: keep what's typed, or not.
    pub(super) fn sw_name_done(&mut self, keep: bool) {
        let Some(r) = self.swin.as_mut().and_then(|sw| sw.rename.take()) else { return };
        if keep {
            crate::barcfg::rename_section(&mut self.settings, r.sec, &r.text);
            self.settings.save();
            self.bar_notify();
        }
    }

    fn sw_name_start(&mut self, sec: usize) {
        let l = crate::barcfg::sections(&self.settings);
        let (Some(sw), Some(s)) = (self.swin.as_mut(), l.secs.get(sec)) else { return };
        let text = s.label(sec);
        sw.rename = Some(Rename { sec, at: text.len(), text, all: true, ..Default::default() });
        sw.list_show = bar_rows(&self.settings).1.iter().position(|r| *r == crate::barcfg::Row::Section(sec));
        sw.list_at = sw.list_show;
    }

    /// The notch's Order list (the Widgets panel's), the same way.
    fn sw_order_key(&mut self, vk: u16, alt: bool) -> bool {
        self.widgets_index().is_some_and(|w| self.call(w, |m, c| m.list_key(vk, alt, c)))
    }

    /// The Sections list by keyboard: the arrows go from row to row, with
    /// Alt they move the row, Enter or F2 renames a section.
    fn sw_list_key(&mut self, vk: u16, alt: bool) -> bool {
        use crate::barcfg::{Row, Thing, move_section};
        let Some(sw) = self.swin.as_mut().filter(|sw| sw.tab == 1 && sw.bar_section == BAR_PARTS && sw.list_drag.is_none()) else { return false };
        let (l, v, _) = bar_rows(&self.settings);
        let (up, down) = (vk == VK_UP.0, vk == VK_DOWN.0);
        let at = sw.list_at.map(|a| a.min(v.len() - 1));
        let to = match (at, at.map(|a| v[a])) {
            (Some(k), Some(Row::Section(s))) if alt && (up || down) => {
                let to = if up { s.saturating_sub(1) } else { s + 1 };
                if !move_section(&mut self.settings, s, to) {
                    return true;
                }
                let new = bar_rows(&self.settings).1;
                self.settings.save();
                self.bar_notify();
                new.iter().position(|r| *r == Row::Section(to)).unwrap_or(k)
            }
            (Some(k), _) if alt && (up || down) => {
                // (The other apps' place has their rows under it: past them.)
                let apps = v.iter().position(|r| matches!(r, Row::Thing(i) if l.items[*i].thing == Thing::Item("apps"))).unwrap_or(0);
                let end = v.iter().rposition(|r| matches!(r, Row::Pin(_))).unwrap_or(apps);
                let pin = matches!(v[k], Row::Pin(_));
                let to = match up {
                    true if pin => apps,
                    true => k.saturating_sub(1),
                    false if pin || k == apps => end + 1,
                    false => k + 1,
                };
                let k = move_bar_row(&mut self.settings, k, to);
                self.settings.save();
                self.bar_notify();
                k
            }
            (Some(_), Some(Row::Section(s))) if !alt && (vk == VK_RETURN.0 || vk == VK_F2.0) => {
                self.sw_name_start(s);
                return true;
            }
            (None, _) if up || down => 0,
            (Some(k), _) if up => k.saturating_sub(1),
            (Some(k), _) if down => (k + 1).min(v.len() - 1),
            _ => return false,
        };
        if let Some(sw) = self.swin.as_mut() {
            (sw.list_at, sw.list_show, sw.list_keys) = (Some(to), Some(to), true);
        }
        true
    }

    /// The hosted panel loses the keyboard (section change, close).
    fn sw_blur(&mut self) {
        if let Some(k) = self.sw_keyboard.take() {
            self.modules[k].blur();
        }
    }

    /// Draw the window and push it to the screen.
    pub(super) fn sw_render(&mut self) {
        let Some(mut sw) = self.swin.take() else { return };
        // Minimized: nothing is drawn, as sending a picture to the screen
        // would also put the window back on it. Its timers stop.
        if unsafe { IsIconic(sw.hwnd).as_bool() } {
            sw.pace_behind(0);
            sw.behind_due = true;
            if sw.animating > 0 {
                sw.animating = 0;
                unsafe {
                    let _ = KillTimer(Some(sw.hwnd), TIMER_ANIM);
                }
            }
            self.swin = Some(sw);
            return;
        }
        self.sw_draw(&mut sw);
        sw.gfx.end_and_present(sw.hwnd, sw.pos.0, sw.pos.1);
        // The mascot tiles blink and watch the cursor, and the Widgets panel
        // shows live values: a slow timer, only while they are on screen.
        let visible = unsafe { IsWindowVisible(sw.hwnd).as_bool() };
        match (visible && sw.gfx.theme.glass, sw.behind_ms) {
            (true, 0) => sw.pace_behind(BEHIND_MS),
            (false, _) => sw.pace_behind(0),
            _ => {}
        }
        // (20 fps for the mascots; once a second is plenty for widget values.)
        let anim = match (visible && sw.tab == 0, sw.section) {
            (true, SEC_MASCOT) => 50,
            (true, SEC_WIDGETS | SEC_LOCATION) if !sw.dragging => 1000,
            (true, SEC_ALERTS) if sw.alert_view == 1 => 1000,
            _ => 0,
        };
        if anim != sw.animating {
            sw.animating = anim;
            unsafe {
                if anim > 0 {
                    SetTimer(Some(sw.hwnd), TIMER_ANIM, anim, None);
                } else {
                    let _ = KillTimer(Some(sw.hwnd), TIMER_ANIM);
                }
            }
        }
        self.swin = Some(sw);
    }

    /// A click on a control in the window (also used by the self-test).
    pub(super) fn sw_click(&mut self, x: f32, y: f32) {
        let Some(h) = self.swin.as_ref().and_then(|sw| sw.hit_at(x, y)) else { return };
        self.sw_hit(h, x, y);
    }

    /// Self-test and docs: show a tab and section, drawn.
    pub(super) fn sw_view(&mut self, tab: u8, sec: u8) {
        if self.swin.is_none() {
            self.open_settings();
        }
        if let Some(sw) = self.swin.as_mut() {
            sw.tab = tab;
            sw.section = sec;
        }
        self.sw_render();
    }

    /// Self-test: the window's controls as last drawn.
    pub(super) fn sw_hits(&self) -> Vec<Hit> {
        self.swin.as_ref().map(|sw| sw.hits.clone()).unwrap_or_default()
    }

    /// Self-test: the window shows Settings control `id`.
    pub(super) fn sw_has(&self, id: u32) -> bool {
        self.swin.as_ref().map_or(false, |sw| sw.hits.iter().any(|h| h.module == SETTINGS && h.id == id))
    }

    /// Self-test: the theme the window was last drawn in, and whether it
    /// had a picture of what's behind it.
    pub(super) fn sw_theme(&self) -> Option<(crate::gfx::Theme, bool)> {
        self.swin.as_ref().map(|sw| (sw.gfx.theme, sw.behind.is_some()))
    }

    /// Self-test: a line about the last drawn window, like `snap`.
    pub(super) fn sw_snap(&self, label: &str) -> String {
        let Some(sw) = &self.swin else { return format!("FAIL {label}: no window\n") };
        format!(
            "{:<4} {label:<34} size={:>3.0}x{:<3.0} opaque_px={:<7} bright_px={:<6} hits={}\n",
            if sw.gfx.last_err.is_none() && sw.gfx.coverage() > 0 { "OK" } else { "FAIL" },
            SW_W,
            SW_H,
            sw.gfx.coverage(),
            sw.gfx.bright(),
            sw.hits.len()
        )
    }

    /// Self-test: drag row `from` of the Sections list onto row `to` with the
    /// mouse's own messages; what's drawn halfway, too.
    /// (`to`: a section's place, when a section is dragged.)
    pub(super) fn sw_drag_row(&mut self, from: usize, to: usize) -> bool {
        let Some(sw) = &self.swin else { return false };
        let (hwnd, k) = (sw.hwnd, sw.scale);
        let Some(g) = sw.hits.iter().find(|h| h.id == S_BAR_GRIP + from as u32).map(|h| h.rect) else { return false };
        let at = |y: f32| LPARAM((((g.cx() * k) as i32 & 0xFFFF) | (((y * k) as i32) << 16)) as isize);
        for (m, y) in [(WM_LBUTTONDOWN, g.cy()), (WM_MOUSEMOVE, g.cy() + 8.0)] {
            let _ = self.settings_msg(hwnd, m, WPARAM(0), at(y));
        }
        // Over its place, or as near as the list shows: then it scrolls.
        for _ in 0..400 {
            let Some(sw) = &self.swin else { return false };
            let Some(t) = sw.list_slots.iter().position(|s| *s == to).map(|i| sw.list_cells[i]) else { return false };
            let (y, v) = (t.y + 12.0, sw.list_view);
            let seen = y.clamp(v.y + 1.0, v.b() - 1.0);
            let _ = self.settings_msg(hwnd, WM_MOUSEMOVE, WPARAM(0), at(seen));
            if y == seen {
                let _ = self.settings_msg(hwnd, WM_LBUTTONUP, WPARAM(0), at(y));
                return true;
            }
            let _ = self.settings_msg(hwnd, WM_TIMER, WPARAM(TIMER_DRAG), LPARAM(0));
        }
        false
    }

    /// Pictures: row `from` held `by` lower than it was.
    pub(super) fn sw_grab_row(&mut self, from: usize, by: f32) {
        let Some(sw) = &self.swin else { return };
        let (hwnd, k) = (sw.hwnd, sw.scale);
        let Some(g) = sw.hits.iter().find(|h| h.id == S_BAR_GRIP + from as u32).map(|h| h.rect) else { return };
        let at = |y: f32| LPARAM((((g.cx() * k) as i32 & 0xFFFF) | (((y * k) as i32) << 16)) as isize);
        for (m, y) in [(WM_LBUTTONDOWN, g.cy()), (WM_MOUSEMOVE, g.cy() + 8.0), (WM_MOUSEMOVE, g.cy() + by)] {
            let _ = self.settings_msg(hwnd, m, WPARAM(0), at(y));
        }
    }

    /// Self-test: the mouse is taken away while a row is dragged. Was one,
    /// and is it over?
    pub(super) fn sw_drag_cut(&mut self) -> bool {
        let Some(sw) = self.swin.as_ref() else { return false };
        let (hwnd, was) = (sw.hwnd, sw.list_drag.is_some());
        let _ = self.settings_msg(hwnd, WM_CAPTURECHANGED, WPARAM(0), LPARAM(0));
        was && self.swin.as_ref().is_some_and(|sw| sw.list_drag.is_none())
    }

    /// Self-test: keys (with Alt: true) and typing, by the window's messages.
    pub(super) fn sw_keys(&mut self, keys: &[(u16, bool)], text: &str) {
        let Some(hwnd) = self.swin.as_ref().map(|sw| sw.hwnd) else { return };
        for (vk, alt) in keys {
            let _ = self.settings_msg(hwnd, if *alt { WM_SYSKEYDOWN } else { WM_KEYDOWN }, WPARAM(*vk as usize), LPARAM(0));
        }
        for u in text.encode_utf16() {
            let _ = self.settings_msg(hwnd, WM_CHAR, WPARAM(u as usize), LPARAM(0));
        }
    }

    /// Self-test: click control `id` on whichever section has it.
    pub(super) fn sw_click_id(&mut self, id: u32) -> bool {
        if self.swin.is_none() {
            self.open_settings();
        }
        let start = self.swin.as_ref().map_or((0, 0), |sw| (sw.tab, sw.section));
        // The tab and section showing first, then every section.
        let views: Vec<(u8, u8)> = std::iter::once(start).chain((0..SECTIONS.len() as u8).map(|s| (0, s))).collect();
        for (tab, sec) in views {
            if let Some(sw) = self.swin.as_mut() {
                sw.tab = tab;
                sw.section = sec;
            }
            self.sw_render();
            if let Some(h) = self.swin.as_ref().and_then(|sw| sw.hits.iter().find(|h| h.module == SETTINGS && h.id == id).copied()) {
                self.sw_click(h.rect.cx(), h.rect.cy());
                return true;
            }
        }
        false
    }

    fn sw_hit(&mut self, h: Hit, x: f32, y: f32) {
        if h.module < self.modules.len() {
            // A control of the hosted Widgets panel.
            let rel = ((x - h.rect.x) / h.rect.w.max(1.0), (y - h.rect.y) / h.rect.h.max(1.0));
            self.call(h.module, |m, c| m.action(h.id, rel, c));
            self.sw_render();
        } else {
            self.sw_action(h.id);
        }
    }

    fn sw_action(&mut self, id: u32) {
        let Some(sw) = self.swin.as_mut() else { return };
        match id {
            S_CLOSE => {
                self.close_settings();
                return;
            }
            S_MINIMIZE => {
                let h = sw.hwnd;
                unsafe {
                    let _ = ShowWindow(h, SW_MINIMIZE);
                }
                // (minimized: the draw below only stops its timers)
            }
            S_TOUR => {
                self.close_settings();
                self.start_onboarding();
                return;
            }
            i if (S_SEC_NAME..S_SEC_NAME + 8).contains(&i) => {
                let sec = (i - S_SEC_NAME) as usize;
                if sw.rename.as_ref().is_none_or(|r| r.sec != sec) {
                    self.sw_name_start(sec);
                }
            }
            i if (S_BAR_SECTION..S_BAR_SECTION + BAR_SECTIONS.len() as u32).contains(&i) => {
                (sw.list_at, sw.list_keys) = (None, false);
                sw.bar_section = (i - S_BAR_SECTION) as u8;
                sw.list_scroll = 0.0;
            }
            i if (S_BAR_WID_GROUP..S_BAR_WID_GROUP + crate::barcfg::GROUPS.len() as u32).contains(&i) => sw.bar_group = (i - S_BAR_WID_GROUP) as u8,
            i if (S_TAB..S_TAB + 2).contains(&i) => (sw.tab, sw.list_scroll) = ((i - S_TAB) as u8, 0.0),
            S_TAB_AMBIENCE => sw.tab = 2,
            i if (S_SECTION..S_SECTION + SECTIONS.len() as u32).contains(&i) => {
                sw.tab = 0;
                sw.section = (i - S_SECTION) as u8;
                sw.list_scroll = 0.0;
                self.sw_blur();
                self.stop_recording();
            }
            S_GOTO_MASCOT => {
                sw.tab = 0;
                sw.section = SEC_MASCOT;
            }
            i if (S_ALERT_VIEW..S_ALERT_VIEW + 2).contains(&i) => {
                sw.alert_view = (i - S_ALERT_VIEW) as u8;
                self.sw_blur();
            }
            // A card clicked without dragging: nothing to do.
            i if (S_ORDER..S_ORDER + 64).contains(&i) => {}
            S_TURN_ON_WIDGETS => {
                crate::features::set_on(&mut self.settings, "Widgets", true);
                self.settings.save();
                self.tick();
            }
            _ => {
                if id == S_UPDATES {
                    unsafe {
                        SetTimer(Some(sw.hwnd), TIMER_REDRAW, 4100, None);
                    }
                }
                self.settings_action(id);
            }
        }
        self.sw_render();
    }

    /// Messages for the Settings window.
    pub(super) fn settings_msg(&mut self, hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let sw = self.swin.as_mut().filter(|s| s.hwnd == hwnd)?;
        let scale = sw.scale;
        let xy = (((lp.0 & 0xffff) as i16) as f32 / scale, (((lp.0 >> 16) & 0xffff) as i16) as f32 / scale);
        match msg {
            WM_NCHITTEST => {
                // Drag the window by its header (anywhere but a control).
                let (x, y) = (xy.0 - sw.pos.0 as f32 / scale, xy.1 - sw.pos.1 as f32 / scale);
                let caption = y >= 0.0 && y < HEAD_H && sw.hit_at(x, y).is_none();
                Some(LRESULT((if caption { HTCAPTION } else { HTCLIENT }) as isize))
            }
            // No maximizing by double-clicking the header.
            WM_NCLBUTTONDBLCLK => Some(LRESULT(0)),
            WM_MOUSEMOVE => {
                sw.mouse = xy;
                if !sw.tracking {
                    sw.tracking = true;
                    unsafe {
                        let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                if sw.dragging {
                    if let Some(w) = self.widgets_index() {
                        self.modules[w].drag_to(xy.0, xy.1);
                    }
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                if sw.order_drag.is_some() || sw.list_drag.is_some() {
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                // A grip in Settings > Taskbar that moves: drag its row.
                if let Some((h, p0)) = sw.press {
                    let grip = Some(S_BAR_GRIP).filter(|b| (*b..*b + 256).contains(&h.id));
                    if let Some(base) = grip.filter(|_| h.module == SETTINGS && (xy.1 - p0.1).abs() + (xy.0 - p0.0).abs() > 4.0) {
                        sw.press = None;
                        sw.list_drag = Some((base, (h.id - base) as usize));
                        unsafe {
                            SetCapture(hwnd);
                            SetTimer(Some(hwnd), TIMER_DRAG, 16, None);
                        }
                        self.sw_render();
                        return Some(LRESULT(0));
                    }
                }
                // A panel card in Settings > Panels that moves: drag it.
                if let Some((h, p0)) = sw.press {
                    if h.module == SETTINGS && (S_ORDER..S_ORDER + 64).contains(&h.id) && (xy.0 - p0.0).abs() + (xy.1 - p0.1).abs() > 5.0 {
                        sw.press = None;
                        sw.order_drag = Some((h.id - S_ORDER) as usize);
                        unsafe {
                            SetCapture(hwnd);
                        }
                        self.sw_render();
                        return Some(LRESULT(0));
                    }
                }
                // A press on the Widgets panel's order list that moves: drag it.
                if let Some((h, p0)) = sw.press {
                    if h.module < self.modules.len() && (xy.0 - p0.0).abs() + (xy.1 - p0.1).abs() > 5.0 && self.modules[h.module].drag_begin(h.id, p0.0, p0.1) {
                        self.modules[h.module].drag_to(xy.0, xy.1);
                        if let Some(sw) = self.swin.as_mut() {
                            sw.press = None;
                            sw.dragging = true;
                        }
                        unsafe {
                            SetCapture(hwnd);
                        }
                        self.sw_render();
                        return Some(LRESULT(0));
                    }
                }
                let sw = self.swin.as_mut()?;
                let id = sw.hit_at(xy.0, xy.1).map(|h| (h.module, h.id));
                if id != sw.hover_id {
                    sw.hover_id = id;
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            WM_MOUSELEAVE => {
                sw.tracking = false;
                if !sw.dragging {
                    sw.mouse = (-1e4, -1e4);
                    sw.press = None;
                }
                if sw.hover_id.take().is_some() {
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN => {
                sw.press = sw.hit_at(xy.0, xy.1).map(|h| (h, xy));
                if let Some(k) = sw.list_rows.iter().position(|r| r.contains(xy.0, xy.1)).filter(|_| sw.list_view.contains(xy.0, xy.1)) {
                    sw.list_at = Some(k);
                }
                let ring = std::mem::take(&mut sw.list_keys);
                // In the name being typed: the caret goes there. Anywhere
                // else keeps the name.
                let typing = sw.rename.is_some();
                let id = sw.press.map(|p| p.0.id);
                match sw.rename.as_mut().filter(|r| id == Some(S_SEC_NAME + r.sec as u32)) {
                    Some(r) => r.click = Some(xy.0),
                    None => self.sw_name_done(true),
                }
                if typing || ring {
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            // Something else took the mouse in the middle of a drag (Alt+Tab,
            // a prompt): it never was.
            WM_CAPTURECHANGED => {
                let row = sw.list_drag.take().is_some();
                let held = std::mem::take(&mut sw.dragging);
                if row {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_DRAG);
                    }
                }
                if sw.order_drag.take().is_some() || row || held {
                    if let Some(w) = self.widgets_index().filter(|_| held) {
                        self.call(w, |m, c| m.drag_drop(-1e4, -1e4, c));
                    }
                    self.sw_render();
                }
                None
            }
            WM_LBUTTONUP => {
                if let Some((_, from)) = sw.list_drag.take() {
                    unsafe {
                        let _ = ReleaseCapture();
                        let _ = KillTimer(Some(hwnd), TIMER_DRAG);
                    }
                    // Dropped: it takes the place of the row (a section: of
                    // the section) under the mouse.
                    use crate::barcfg::{Row, move_section};
                    let to = sw.list_slots.get(drop_at(&sw.list_cells, xy.1)).copied();
                    let is = |st: &Settings, k: usize| bar_rows(st).1.get(k).copied();
                    let at = match (is(&self.settings, from), to) {
                        (Some(Row::Section(s)), Some(to)) => {
                            move_section(&mut self.settings, s, to);
                            bar_rows(&self.settings).1.iter().position(|r| *r == Row::Section(to))
                        }
                        (Some(_), Some(to)) => Some(move_bar_row(&mut self.settings, from, to)),
                        _ => None,
                    };
                    (sw.list_at, sw.list_show) = (at, at);
                    self.settings.save();
                    self.bar_notify();
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                if let Some(from) = sw.order_drag.take() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    // Dropped on (nearest to) another card's place.
                    let to = sw
                        .order_cells
                        .iter()
                        .enumerate()
                        .min_by(|a, b| {
                            let d = |r: &Rect| (r.cx() - xy.0).powi(2) + (r.cy() - xy.1).powi(2);
                            d(a.1).partial_cmp(&d(b.1)).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|(k, _)| k);
                    if let Some(to) = to.filter(|t| *t != from) {
                        self.move_panel(from, to);
                    }
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                if sw.dragging {
                    sw.dragging = false;
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    if let Some(w) = self.widgets_index() {
                        self.call(w, |m, c| m.drag_drop(xy.0, xy.1, c));
                    }
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                if let Some((h, _)) = sw.press.take().filter(|(h, _)| h.rect.contains(xy.0, xy.1)) {
                    self.sw_hit(h, xy.0, xy.1);
                }
                Some(LRESULT(0))
            }
            WM_MOUSEWHEEL => {
                let d = ((wp.0 >> 16) & 0xffff) as i16 as f32 / 120.0;
                // Settings > Taskbar > Widgets: its list scrolls.
                if (sw.tab == 1 && matches!(sw.bar_section, 1 | BAR_OTHER) || sw.tab == 0 && sw.section == 0) && sw.list_max > 0.0 {
                    sw.list_scroll = (sw.list_scroll - d * 82.0).clamp(0.0, sw.list_max);
                    self.sw_render();
                    return Some(LRESULT(0));
                }
                if sw_widgets_view(sw).is_some() {
                    if let Some(w) = self.widgets_index() {
                        if self.modules[w].scroll(d) {
                            self.sw_render();
                        }
                    }
                }
                Some(LRESULT(0))
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if self.recording.is_some() => {
                self.record_key(wp.0 as u32);
                self.sw_render();
                Some(LRESULT(0))
            }
            // (Esc: the drag never was.)
            WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 && sw.list_drag.is_some() => {
                sw.list_drag = None;
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = KillTimer(Some(hwnd), TIMER_DRAG);
                }
                self.sw_render();
                Some(LRESULT(0))
            }
            WM_KEYDOWN if sw.rename.is_some() => {
                let vk = wp.0 as u16;
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                if vk == VK_RETURN.0 || vk == VK_ESCAPE.0 {
                    self.sw_name_done(vk == VK_RETURN.0);
                } else if let Some(r) = sw.rename.as_mut() {
                    if ctrl && vk == 0x56 {
                        r.put(&crate::ui::clipboard_text().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "));
                    } else {
                        r.key(vk, ctrl);
                    }
                }
                self.sw_render();
                Some(LRESULT(0))
            }
            WM_CHAR if sw.rename.is_some() => {
                if let Some(r) = sw.rename.as_mut() {
                    r.unit(wp.0 as u16);
                }
                self.sw_render();
                Some(LRESULT(0))
            }
            WM_IME_STARTCOMPOSITION if sw.rename.is_some() => {
                let (x, y) = sw.rename.as_ref().map_or((0.0, 0.0), |r| r.caret);
                unsafe {
                    let imc = ImmGetContext(hwnd);
                    let pos = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
                    let _ = ImmSetCompositionWindow(imc, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: pos, ..Default::default() });
                    let _ = ImmReleaseContext(hwnd, imc);
                }
                None
            }
            WM_SYSKEYDOWN if matches!(wp.0 as u16, k if k == VK_UP.0 || k == VK_DOWN.0) => {
                let vk = wp.0 as u16;
                let order = sw_widgets_view(sw) == Some(0);
                let used = sw.rename.is_none() && (self.sw_list_key(vk, true) || (order && self.sw_order_key(vk, true)));
                if used {
                    self.sw_render();
                }
                used.then_some(LRESULT(0))
            }
            WM_KEYDOWN => {
                let vk = wp.0 as u16;
                let order = sw_widgets_view(sw) == Some(0);
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                let used = match self.sw_keyboard {
                    Some(k) => self.call(k, |m, c| m.key(vk, ctrl, c)),
                    None => self.sw_list_key(vk, false) || (order && self.sw_order_key(vk, false)),
                };
                if !used && vk == VK_ESCAPE.0 {
                    self.close_settings();
                } else {
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            WM_CHAR => {
                if let (Some(k), Some(c)) = (self.sw_keyboard, char::from_u32(wp.0 as u32)) {
                    if !c.is_control() {
                        self.call(k, |m, cx| m.chr(c, cx));
                        self.sw_render();
                    }
                }
                Some(LRESULT(0))
            }
            WM_CLOSE => {
                self.close_settings();
                Some(LRESULT(0))
            }
            WM_TIMER if wp.0 == TIMER_DRAG => {
                // Near an end of the list (or past it): it scrolls, faster
                // the closer.
                const NEAR: f32 = 34.0;
                let (y, v) = (sw.mouse.1, sw.list_view);
                let by = ((y - (v.b() - NEAR)).clamp(0.0, NEAR) - (v.y + NEAR - y).clamp(0.0, NEAR)) / NEAR * 9.0;
                let to = (sw.list_scroll + by).clamp(0.0, sw.list_max);
                if sw.list_drag.is_some() && to != sw.list_scroll {
                    sw.list_scroll = to;
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            WM_TIMER if wp.0 == TIMER_BEHIND => {
                if !sw.moving && sw.check_behind(Self::system_idle_secs() > 3.0) {
                    self.sw_render();
                }
                Some(LRESULT(0))
            }
            WM_ENTERSIZEMOVE => {
                sw.moving = true;
                None
            }
            WM_EXITSIZEMOVE => {
                sw.moving = false;
                if sw.desktop.take().is_some() {
                    sw.behind_due = true;
                    self.sw_render();
                }
                None
            }
            WM_TIMER => {
                if wp.0 == TIMER_REDRAW {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_REDRAW);
                    }
                }
                self.sw_render();
                Some(LRESULT(0))
            }
            // (Minimized, Windows parks it far off the screen: not a place to
            // come back to.)
            WM_MOVE if unsafe { IsIconic(hwnd).as_bool() } => None,
            WM_MOVE => {
                sw.pos = (((lp.0 & 0xffff) as i16) as i32, (((lp.0 >> 16) & 0xffff) as i16) as i32);
                // Glass shows what's behind its new place.
                if sw.gfx.theme.glass {
                    self.sw_render();
                }
                None
            }
            // Coming back to the window (or restoring it): settings may have
            // changed meanwhile (the notch was dragged to another edge).
            WM_ACTIVATE | WM_SIZE => {
                sw.behind_due = true;
                if msg == WM_ACTIVATE && wp.0 & 0xffff == 0 {
                    self.sw_name_done(true);
                }
                self.sw_render();
                None
            }
            WM_DPICHANGED => {
                let r = unsafe { *(lp.0 as *const RECT) };
                sw.set_scale((wp.0 & 0xffff) as f32 / 96.0);
                sw.pos = (r.left, r.top);
                let (pw, ph) = (sw.gfx.pw, sw.gfx.ph);
                unsafe {
                    let _ = SetWindowPos(hwnd, None, r.left, r.top, pw, ph, SWP_NOZORDER | SWP_NOACTIVATE);
                }
                self.sw_render();
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn sw_draw(&mut self, sw: &mut SettingsWin) {
        use crate::features::{background, current_preset, hotkey, hotkey_label, is_on, FEATURES, GROUPS, HOTKEYS, PRESETS, PROFILES};
        let t = self.t();
        let st = self.settings.clone();
        let startup = self.startup_cache;
        let checking = t - self.updates_clicked < 4.0;
        // A new version waits: a dot on the way to its button in General.
        let waiting = crate::modules::update::waiting(&st);
        let muted = crate::modules::notifs::muted(&st.extra).len();
        let on_taskbar = st.extra.get("taskbar_pet").map_or(false, |v| v == "1");
        let notch_on = self.notch_on();
        let x = |k: &str| st.extra.get(k).map_or(false, |v| v == "1");
        let features: Vec<(usize, &'static str, &'static str, u8, bool)> = FEATURES
            .iter()
            .enumerate()
            .filter_map(|(k, f)| {
                let (name, icon) = match background(f.key) {
                    Some(b) => b,
                    None => {
                        let m = self.modules.iter().find(|m| m.title() == f.key && m.has_tab())?;
                        (feature_name(m.title()), m.icon())
                    }
                };
                Some((k, name, icon, f.group, is_on(&st, f.key)))
            })
            .collect();
        let importing = self.import_pending.as_ref().map(|f| f.iter().map(|(n, _)| n.trim_end_matches(".txt")).collect::<Vec<_>>().join(", "));
        let last_front = if crate::time::demo() { String::new() } else { self.last_front.clone() };
        let (recording, fail) = (self.recording, self.hotkey_fail);
        let widgets = self.widgets_index().filter(|&w| self.enabled(w));
        let (tab, section, bar_section, bar_group) = (sw.tab, sw.section, sw.bar_section, sw.bar_group);
        let bar_installed = bar_exe().is_some();
        let bar_on = bar_installed && x("taskbar_on");
        let amb_installed = amb_exe().is_some();
        let amb_on = amb_installed && x("ambience_on");
        let bar_widgets = if tab == 1 && bar_section >= 3 { self.bar_features_off() } else { Vec::new() };
        let alert_view = sw.alert_view;
        // The Widgets panel shows in Widgets (on only), Alerts and Location.
        let view = sw_widgets_view(sw);
        let host = self.widgets_index().filter(|&w| view.is_some() && (view != Some(0) || self.enabled(w)));
        if let (Some(w), Some(v)) = (host, view) {
            self.modules[w].set_view(v);
            self.refresh_shown();
            let cat = self.notch_catalog();
            let showing = self.showing_ids();
            self.modules[w].set_widget_catalog(cat, &st, showing);
        }
        // Settings > Panels: the panels that are on, in the tab bar's order.
        let order: Vec<(&'static str, &'static str, Color)> = self.tab_list().iter().map(|&i| (panel_name(self.modules[i].title()), self.modules[i].icon(), self.modules[i].accent())).collect();
        let order_drag = sw.order_drag;
        let list_drag = sw.list_drag;
        let mut list_scroll = sw.list_scroll;
        let mut list_max = 0.0f32;
        let mut list_cells: Vec<Rect> = Vec::new();
        let mut list_slots: Vec<usize> = Vec::new();
        let (mut list_view, mut list_rows) = (Rect::default(), Vec::new());
        let (list_at, list_show) = (sw.list_at.filter(|_| sw.list_keys), sw.list_show.take());
        let mut rename = sw.rename.take();
        let bar_note = sw.bar_note.filter(|n| crate::time::unix_now() - n.1 < 5.0).map(|n| n.0);
        let mut order_cells = Vec::new();
        let mut tight: Tight = crate::modules::agents::ISOLATED.load(std::sync::atomic::Ordering::Relaxed).then(Vec::new);
        let accent = col::ACCENT;
        let mouse = sw.mouse;
        let mut room = None;
        // The window wears the notch's theme.
        let mut theme = crate::gfx::pick_theme(&st, &st.theme, false);
        if theme.glass {
            sw.look_behind();
            theme = if sw.behind.is_some() { sheet_glass(crate::gfx::pick_theme(&st, &st.theme, sw.glass_light)) } else { crate::gfx::THEMES[0] };
        } else {
            sw.behind = None;
        }
        sw.gfx.theme = theme;
        sw.hits.clear();
        sw.gfx.begin(sw.scale);
        {
            let mut ui = Ui { g: &mut sw.gfx, hits: &mut sw.hits, module: SETTINGS, mouse, t };
            let win = Rect::new(0.0, 0.0, SW_W, SW_H);
            match sw.behind.as_ref().zip(ui.round_geometry(win, 22.0)) {
                // Liquid Glass, as on the notch: what's behind, a tint, light.
                Some((b, shape)) => {
                    ui.push_layer(Some(&shape), 1.0);
                    ui.image_rr(&b.bmp, b.at, 0.0);
                    ui.fill_rect(win, col::NOTCH);
                    ui.glass_rim(&shape, sw.glass_light, 40.0);
                    ui.glass_sheen(Rect::new(win.x, win.y, win.w, 120.0), if sw.glass_light { 0.14 } else { 0.07 });
                    ui.pop_layer();
                }
                None => {
                    ui.fill_rr(win, 22.0, col::NOTCH);
                    ui.stroke_rr(win.inset(0.5), 21.5, col::TEXT.with_a(0.12), 1.0);
                }
            }
            let mut body = win.inset(SW_PAD);

            // Header: logo and name, the two tabs, minimize and close.
            let mut head = body.cut_top(38.0, 16.0);
            let close = head.cut_right(32.0, 8.0).centered(32.0, 32.0);
            let min = head.cut_right(32.0, 0.0).centered(32.0, 32.0);
            ui.icon_btn(min, "\u{E921}", S_MINIMIZE, 10.0, col::DIM, Some(col::BTN), "");
            ui.icon_btn(close, glyph::CLOSE, S_CLOSE, 11.0, col::DIM, Some(col::BTN), "");
            draw_logo(&mut ui, head.cut_left(36.0, 12.0).centered(36.0, 36.0));
            ui.text("Nookly", Rect::new(head.x, head.y, 170.0, 21.0), 16.0, col::TEXT, Weight::Semi, Align::Left);
            ui.text(&format!("Settings  \u{00B7}  {}", crate::modules::update::VERSION), Rect::new(head.x, head.y + 21.0, 170.0, 16.0), 11.5, col::DIM, Weight::Regular, Align::Left);
            let seg = Rect::new(win.cx() - 188.0, head.y + 1.0, 376.0, 36.0);
            ui.fill_rr(seg, 18.0, col::BTN);
            // Each tab as wide as what's in it, with the same room around.
            let names = ["Notch", "Taskbar", "Ambience"];
            // Ambience is new: a small Beta tag beside its name.
            let badge = beta_width(&mut ui) + 5.0;
            let wide: Vec<f32> = names.iter().enumerate().map(|(k, n)| 18.0 + 7.0 + ui.measure(n, 12.5, Weight::Semi) + 1.0 + if k == 2 { badge } else { 0.0 }).collect();
            let mut cells = seg.inset(3.0);
            let spare = (cells.w - 8.0 - wide.iter().sum::<f32>()) / 3.0;
            if let Some(v) = tight.as_mut().filter(|_| spare < 20.0) {
                v.push("the tabs".into());
            }
            for (k, name) in names.into_iter().enumerate() {
                let cell = cells.cut_left(wide[k] + spare, 4.0);
                let sel = tab == k as u8;
                if sel {
                    ui.fill_rr(cell, cell.h / 2.0, col::TEXT.with_a(0.16));
                } else if ui.hovered(cell) {
                    ui.fill_rr(cell, cell.h / 2.0, col::TEXT.with_a(0.06));
                }
                let fg = if sel { col::TEXT } else { col::DIM };
                let lw = ui.measure(name, 12.5, Weight::Semi);
                let mut r = cell.centered(wide[k], cell.h);
                mini_screen(&mut ui, r.cut_left(18.0, 7.0).centered(18.0, 13.0), k as u8, if sel { accent } else { fg });
                ui.text(name, r.cut_left(lw + 1.0, 5.0), 12.5, fg, Weight::Semi, Align::Left);
                if k == 2 {
                    beta_tag(&mut ui, r.x, r.cy());
                }
                if k == 0 && !sel && waiting.is_some() {
                    ui.circle(cell.r() - 9.0, cell.y + 9.0, 3.0, col::GREEN);
                }
                ui.hit_tip(cell, if k == 2 { S_TAB_AMBIENCE } else { S_TAB + k as u32 }, "");
            }

            // Sidebar: the tab's master switch, then the sections.
            let side = body.cut_left(SIDE_W, 20.0);
            ui.fill_rr(side, 16.0, col::TEXT.with_a(0.035));
            let mut list = side.inset(8.0);
            let card = list.cut_top(56.0, 10.0);
            if tab == 0 {
                master_card(&mut ui, card, "Notch", if notch_on { "On" } else { "Off: hidden, nothing runs" }, notch_on, true, S_MASTER);
            } else if tab == 2 {
                let state = if !amb_installed {
                    "Not installed"
                } else if amb_on {
                    "On"
                } else {
                    "Off: a plain desktop"
                };
                master_card(&mut ui, card, "Ambience", state, amb_on, amb_installed, S_MASTER_AMBIENCE);
            } else {
                let state = if !bar_installed {
                    "Not installed"
                } else if bar_on {
                    "On"
                } else {
                    "Off: Windows' own taskbar"
                };
                master_card(&mut ui, card, "Taskbar", state, bar_on, bar_installed, S_MASTER_TASKBAR);
            }
            if tab == 1 {
                if bar_installed {
                    for k in BAR_LISTED {
                        let (g, name, _) = &BAR_SECTIONS[k as usize];
                        let r = list.cut_top(31.0, 2.0);
                        let sel = bar_section == k;
                        if sel {
                            ui.fill_rr(r, 11.0, col::TEXT.with_a(0.10));
                        } else if ui.hovered(r) {
                            ui.fill_rr(r, 11.0, col::TEXT.with_a(0.05));
                        }
                        let mut c = r.inset_xy(8.0, 0.0);
                        let ic = c.cut_left(24.0, 9.0);
                        if sel {
                            ui.circle(ic.cx(), ic.cy(), 12.0, accent.with_a(0.18));
                        }
                        ui.icon(g, ic, 12.0, if sel { accent } else { col::DIM });
                        ui.text(name, c, 12.5, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
                        ui.hit_tip(r, S_BAR_SECTION + k as u32, "");
                    }
                    draw_taskbar_tab(&mut ui, &mut tight, body, &st, bar_section, bar_on, &bar_widgets, bar_group, list_drag, (&mut list_cells, &mut list_slots), (&mut list_scroll, &mut list_max), ListState { view: &mut list_view, rows: &mut list_rows, at: list_at, show: list_show, rename: &mut rename }, bar_note);
                } else {
                    ui.text_wrap("An optional add-on: get it on the right if you'd like it.", list.inset_xy(6.0, 4.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
                    draw_taskbar_get(&mut ui, body);
                }
            } else if tab == 2 {
                if amb_installed {
                    ui.text_wrap("It runs only while it's on, and never takes a click.", list.inset_xy(6.0, 4.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
                    draw_ambience_tab(&mut ui, &mut tight, body, &st, amb_on);
                } else {
                    ui.text_wrap("An optional add-on: get it on the right if you'd like it.", list.inset_xy(6.0, 4.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
                    draw_ambience_get(&mut ui, body);
                }
            } else {
                for (k, (g, name, _)) in SECTIONS.iter().enumerate() {
                    let r = list.cut_top(31.0, 2.0);
                    let sel = section == k as u8;
                    if sel {
                        ui.fill_rr(r, 11.0, col::TEXT.with_a(0.10));
                    } else if ui.hovered(r) {
                        ui.fill_rr(r, 11.0, col::TEXT.with_a(0.05));
                    }
                    let mut c = r.inset_xy(8.0, 0.0);
                    let ic = c.cut_left(24.0, 9.0);
                    if sel {
                        ui.circle(ic.cx(), ic.cy(), 12.0, accent.with_a(0.18));
                    }
                    ui.icon(g, ic, 12.0, if sel { accent } else { col::DIM });
                    ui.text(name, c, 12.5, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
                    fit(&mut ui, &mut tight, name, 12.5, Weight::Semi, c.w);
                    if k == SEC_GENERAL as usize && waiting.is_some() {
                        ui.circle(r.r() - 14.0, r.cy(), 3.5, col::GREEN);
                    }
                    ui.hit_tip(r, S_SECTION + k as u32, "");
                }

                // The section.
                let mut c = body;
                let (_, title, sub) = SECTIONS[section as usize];
                ui.text(title, c.cut_top(26.0, 0.0), 19.0, col::TEXT, Weight::Semi, Align::Left);
                let subr = c.cut_top(18.0, 14.0);
                if notch_on {
                    ui.text(sub, subr, 11.5, col::DIM, Weight::Regular, Align::Left);
                    fit(&mut ui, &mut tight, sub, 11.5, Weight::Regular, c.w);
                } else {
                    ui.text("The notch is off. These apply when you turn it on (switch on the left).", subr, 11.5, col::RED, Weight::Regular, Align::Left);
                }
                let hint = c.cut_bottom(18.0, 10.0);
                let bottom = c.b();
                // (Appearance has more than fits: it scrolls.)
                let view = c;
                let hits_from = ui.hits.len();
                if section == 0 {
                    ui.push_clip(Rect::new(view.x - 4.0, view.y, view.w + 8.0, view.h));
                    c = Rect::new(view.x, view.y - list_scroll, view.w - 10.0, 2000.0);
                }
                let top = c.y;
                let cols = |c: &mut Rect, n: usize, h: f32, gap: f32| c.cut_top(h, gap).columns(n, 8.0);
                match section {
                    0 => {
                        group(&mut ui, &mut c, "Style");
                        for (k, four) in NotchStyle::ALL.chunks(4).enumerate() {
                            let row = c.cut_top(84.0, if k == 0 { 8.0 } else { 14.0 });
                            for (i, (cell, s)) in row.columns(4, 8.0).into_iter().zip(four).enumerate() {
                                style_tile(&mut ui, cell, *s, st.style == *s, S_STYLE + (k * 4 + i) as u32);
                            }
                        }
                        if st.style.free() {
                            notch_options(&mut ui, &mut tight, &mut c, &st);
                        }
                        group(&mut ui, &mut c, "Position  \u{00B7}  or right-drag the notch to any edge");
                        let mut row = c.cut_top(30.0, 14.0);
                        let center = row.cut_right(96.0, 8.0);
                        for (i, (cell, e)) in row.columns(4, 8.0).into_iter().zip(Edge::ALL).enumerate() {
                            ui.chip(cell, e.label(), S_EDGE + i as u32, st.edge == e, accent);
                        }
                        ui.button(center, "Center", S_CENTER);
                        group(&mut ui, &mut c, "Size of the notch and panels");
                        let size = st.extra.get("ui_size").cloned().unwrap_or_else(|| "m".into());
                        let row = c.cut_top(30.0, 14.0);
                        for (k, (cell, (key, label))) in row.columns(3, 8.0).into_iter().zip([("s", "Smaller"), ("m", "Normal"), ("l", "Larger")]).enumerate() {
                            ui.chip(cell, label, S_SIZE + k as u32, size == key, accent);
                        }
                        let r = c.cut_top(ROW_H, 8.0).columns(2, 8.0);
                        switch_row(&mut ui, &mut tight, r[0], "Step aside for windows", "Slim, click-through bar over them", st.make_room, S_MAKE_ROOM);
                        switch_row(&mut ui, &mut tight, r[1], "Reduce motion", "No springy animations", x("reduce_motion"), S_MOTION);
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 0.0), "Switch panels on hover", "Rest on an icon at the top of the open notch, no click needed", x("tab_hover"), S_TAB_HOVER);
                    }
                    1 => {
                        group(&mut ui, &mut c, "Theme  \u{00B7}  the notch and every panel");
                        theme_picker(&mut ui, &mut tight, &mut c, &st, &st.theme, NOTCH_PICK);
                        let r = c.cut_top(ROW_H, 8.0).columns(2, 8.0);
                        switch_row(&mut ui, &mut tight, r[0], "12-hour clock", "4:20 PM instead of 16:20", st.clock12, S_CLOCK12);
                        switch_row(&mut ui, &mut tight, r[1], "Seconds on the clock", "The notch gets a bit wider", st.seconds, S_SECONDS);
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 0.0), "Song colour around the notch", "The album's colour glows to the beat while music plays", x("album_glow"), S_GLOW);
                    }
                    2 => {
                        group(&mut ui, &mut c, "Character  \u{00B7}  hover one to say hi");
                        let grid = c.cut_top(116.0, 14.0);
                        // Tile 0 is "Clock" (no mascot), then every mascot.
                        let mut k = 0usize;
                        for row in grid.rows(2, 8.0) {
                            for cell in row.columns(5, 8.0) {
                                if k > Mascot::ALL.len() {
                                    break;
                                }
                                mascot_tile(&mut ui, &mut tight, cell, k, &st, t, mouse);
                                k += 1;
                            }
                        }
                        group(&mut ui, &mut c, "Where it sits in the notch (Full style)");
                        let mut row = c.cut_top(30.0, 14.0);
                        for (k, (cell, name)) in row.cut_left(300.0, 0.0).columns(3, 8.0).into_iter().zip(["Left", "Center", "Right"]).enumerate() {
                            ui.chip(cell, name, S_MASCOT_POS + k as u32, st.mascot_pos == k as u8, accent);
                        }
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 8.0), "Always out", "Show it all the time, even while something plays", st.mascot_always, S_MASCOT_ALWAYS);
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 0.0), "On the taskbar", "It moves to the taskbar corner; the panel opens above it", on_taskbar, S_TASKBAR_PET);
                    }
                    SEC_PANELS => {
                        let mut foot = c.cut_bottom(30.0, 12.0);
                        ui.button(foot.cut_right(130.0, 0.0), "Reset order", S_ORDER_RESET);
                        ui.text("Drag a panel to its new place. Switch panels on or off in Features.", foot, 11.0, col::DIM, Weight::Regular, Align::Left);
                        let n = order.len();
                        let cols = if n > 21 { 4 } else { 3 };
                        let rows = ((n + cols - 1) / cols).max(1);
                        let pitch = ((c.h + 8.0) / rows as f32).min(50.0);
                        let cw = (c.w - 8.0 * (cols as f32 - 1.0)) / cols as f32;
                        for k in 0..n {
                            order_cells.push(Rect::new(c.x + (k % cols) as f32 * (cw + 8.0), c.y + (k / cols) as f32 * pitch, cw, pitch - 8.0));
                        }
                        // While dragging: where it would land.
                        let target = order_drag.and_then(|_| {
                            order_cells.iter().enumerate().min_by(|a, b| {
                                let d = |r: &Rect| (r.cx() - mouse.0).powi(2) + (r.cy() - mouse.1).powi(2);
                                d(a.1).partial_cmp(&d(b.1)).unwrap_or(std::cmp::Ordering::Equal)
                            }).map(|(k, _)| k)
                        });
                        for (k, &(name, icon, acc)) in order.iter().enumerate() {
                            let cell = order_cells[k];
                            if order_drag == Some(k) {
                                ui.stroke_rr(cell.inset(0.5), 12.0, col::TEXT.with_a(0.18), 1.0);
                            } else {
                                order_card(&mut ui, &mut tight, cell, k + 1, name, icon, acc, 1.0);
                            }
                            if target == Some(k) && order_drag != Some(k) {
                                ui.stroke_rr(cell.inset(-1.0), 13.0, accent, 2.0);
                            }
                            ui.hit_tip(cell, S_ORDER + k as u32, "");
                        }
                        // The dragged card follows the mouse.
                        if let Some(k) = order_drag.filter(|k| *k < n) {
                            let (name, icon, acc) = order[k];
                            let cell = order_cells[k];
                            let r = Rect::new(mouse.0 - cell.w / 2.0, mouse.1 - cell.h / 2.0, cell.w, cell.h);
                            order_card(&mut ui, &mut tight, r, target.map_or(k, |t| t) + 1, name, icon, acc, 0.92);
                        }
                        c.y = c.y.max(c.y + rows as f32 * pitch - 8.0);
                    }
                    SEC_FEATURES => {
                        let preset = current_preset(&st);
                        let mut row = c.cut_top(30.0, 12.0);
                        ui.text("Start from", row.cut_left(70.0, 6.0), 11.5, col::DIM, Weight::Semi, Align::Left);
                        for (k, cell) in row.columns(PRESETS.len(), 6.0).into_iter().enumerate() {
                            ui.chip(cell, PRESETS[k].0, S_PRESET + k as u32, preset == Some(k), accent);
                            fit(&mut ui, &mut tight, PRESETS[k].0, 11.5, Weight::Semi, cell.w - 10.0);
                        }
                        let mut foot = c.cut_bottom(30.0, 12.0);
                        ui.text("Profile", foot.cut_left(52.0, 6.0), 11.5, col::DIM, Weight::Semi, Align::Left);
                        let active = crate::features::active_profile(&st);
                        for (k, name) in PROFILES.iter().enumerate() {
                            ui.chip(foot.cut_left(72.0, 6.0), name, S_PROFILE + k as u32, active == *name, accent);
                        }
                        ui.chip(foot.cut_left(140.0, 0.0), "Auto (work hours)", S_PROFILE_AUTO, x("profile_auto"), accent);
                        let grid = c;
                        for (g, mut col_r) in grid.columns(GROUPS.len(), 8.0).into_iter().enumerate() {
                            ui.text(GROUPS[g], col_r.cut_top(15.0, 4.0), 11.5, col::DIM, Weight::Semi, Align::Left);
                            for &(k, name, icon, _, on) in features.iter().filter(|it| it.3 == g as u8) {
                                let row = col_r.cut_top(24.0, 3.0);
                                feature_row(&mut ui, &mut tight, row, name, icon, on, S_FEATURE + k as u32);
                            }
                            c.y = c.y.max(col_r.y);
                        }
                        c.y = c.y.max(grid.y);
                    }
                    SEC_WIDGETS => match (widgets, self.widgets_index()) {
                        (Some(w), _) => {
                            ui.module = w;
                            self.modules[w].draw(&mut ui, c);
                            ui.module = SETTINGS;
                        }
                        (None, Some(_)) => {
                            let mut m = c.centered(380.0, 110.0);
                            ui.text("Live & status is off", m.cut_top(24.0, 4.0), 15.0, col::TEXT, Weight::Semi, Align::Center);
                            ui.text_wrap("Switch it on to pick what the closed notch shows: songs and timers while they happen, battery, weather, Wi-Fi and more.", m.cut_top(36.0, 10.0), 11.5, col::DIM, Weight::Regular, Align::Center);
                            ui.button_accent(m.cut_top(30.0, 0.0).centered(180.0, 30.0), "Turn it on", S_TURN_ON_WIDGETS, accent);
                        }
                        _ => {}
                    },
                    SEC_ALERTS => {
                        let tabs = c.cut_top(30.0, 14.0);
                        let mut tabs = tabs;
                        for (k, label) in ["Sounds & notifications", "How each alert shows"].iter().enumerate() {
                            let w = ui.measure(label, 11.5, Weight::Semi) + 32.0;
                            ui.chip(tabs.cut_left(w, 8.0), label, S_ALERT_VIEW + k as u32, alert_view == k as u8, accent);
                        }
                        if alert_view == 1 {
                            if let Some(w) = host {
                                ui.module = w;
                                self.modules[w].draw(&mut ui, c);
                                ui.module = SETTINGS;
                            }
                            c.y = c.b();
                        } else {
                        group(&mut ui, &mut c, "Reminder sound  \u{00B7}  click one to hear it");
                        let row = c.cut_top(30.0, 14.0);
                        for (i, (cell, s)) in row.columns(Sound::ALL.len(), 6.0).into_iter().zip(Sound::ALL).enumerate() {
                            ui.chip(cell, s.label(), S_SOUND + i as u32, st.sound == s, accent);
                            fit(&mut ui, &mut tight, s.label(), 11.5, Weight::Semi, cell.w - 10.0);
                        }
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 14.0), "Volume overlay", "A bar in the notch when you change the volume", st.volume_overlay, S_VOLUME);
                        group(&mut ui, &mut c, "Windows notifications");
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 8.0), "Show them in the notch", "Other apps' notifications drop out of the notch", st.notif_on, S_NOTIF_ON);
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 8.0), "Include message text", "Off: only the app name shows", st.notif_text, S_NOTIF_TEXT);
                        let b = cols(&mut c, 2, 30.0, 0.0);
                        let unmute = if muted == 0 { "No muted apps".to_string() } else { format!("Unmute {muted} app{}", if muted == 1 { "" } else { "s" }) };
                        ui.button(b[0], "Windows banners", S_NOTIF_BANNERS);
                        ui.button(b[1], &unmute, S_NOTIF_UNMUTE);
                        }
                    }
                    SEC_LOCATION => {
                        if let Some(w) = host {
                            ui.module = w;
                            self.modules[w].draw(&mut ui, c);
                            ui.module = SETTINGS;
                        }
                        c.y = c.b();
                    }
                    SEC_PRIVACY => {
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 14.0), "Mic & camera dots", "A dot beside the notch while an app uses them", st.privacy_dots, S_PRIVACY);
                        group(&mut ui, &mut c, "Clipboard history");
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 8.0), "Record what I copy", "Search it and paste it again from the Clipboard panel", st.clip_on, S_CLIP_ON);
                        let row = c.cut_top(30.0, 8.0);
                        for (i, (cell, m)) in row.columns(3, 8.0).into_iter().zip(ClipMode::ALL).enumerate() {
                            ui.chip(cell, clip_mode_short(m), S_CLIP_MODE + i as u32, st.clip_mode == m, accent);
                        }
                        switch_row(&mut ui, &mut tight, c.cut_top(ROW_H, 14.0), "Show what I copy", "A quick toast of what you copied; nothing is kept", st.copy_toast, S_COPY_TOAST);
                        group(&mut ui, &mut c, "Hide the notch while these apps are in front");
                        let mut row = c.cut_top(30.0, 0.0);
                        if !last_front.is_empty() && !hidden_apps(&st).iter().any(|a| a.eq_ignore_ascii_case(&last_front)) {
                            let label = format!("+ {}", crate::modules::health::friendly(&last_front));
                            let w = (ui.measure(&label, 12.0, Weight::Semi) + 28.0).min(200.0);
                            ui.button(row.cut_right(w, 8.0), &label, S_HIDEAPP_ADD);
                        }
                        let apps = hidden_apps(&st);
                        for (k, a) in apps.iter().enumerate().take(6) {
                            let name = format!("{}  \u{00D7}", crate::modules::health::friendly(a));
                            let w = ui.measure(&name, 11.5, Weight::Semi) + 26.0;
                            if w > row.w {
                                break;
                            }
                            ui.chip(row.cut_left(w, 6.0), &name, S_HIDEAPP + k as u32, true, accent);
                        }
                        if apps.is_empty() {
                            ui.text("None yet. Switch to an app, then come back and add it.", row, 11.0, col::FAINT, Weight::Regular, Align::Left);
                        }
                    }
                    SEC_SHORTCUTS => {
                        group(&mut ui, &mut c, "Keyboard  \u{00B7}  works anywhere in Windows");
                        for k in 0..HOTKEYS.len() {
                            let mut row = c.cut_top(30.0, 6.0);
                            let chip = row.cut_right(170.0, 0.0);
                            ui.text(HOTKEYS[k].1, row, 12.5, col::TEXT, Weight::Regular, Align::Left);
                            fit(&mut ui, &mut tight, HOTKEYS[k].1, 12.5, Weight::Regular, row.w);
                            let (label, sel) = if recording == Some(k) {
                                ("Press keys...".to_string(), true)
                            } else if fail[k] {
                                ("In use by another app".to_string(), false)
                            } else {
                                (hotkey(&st, k).map_or("Add".to_string(), |(m, v)| hotkey_label(m, v)), false)
                            };
                            ui.chip(chip, &label, S_HOTKEY + k as u32, sel, accent);
                            if fail[k] && recording != Some(k) {
                                ui.stroke_rr(chip, chip.h / 2.0, col::RED.with_a(0.7), 1.0);
                            }
                        }
                        c.cut_top(8.0, 0.0);
                        group(&mut ui, &mut c, "Mouse on the closed notch  \u{00B7}  Shift + scroll is always brightness");
                        let val = |k: &str, d: &str| st.extra.get(k).cloned().unwrap_or_else(|| d.to_string());
                        let rows: [(&str, &str, &str, &[(&str, &str)], u32); 3] = [
                            ("Scroll wheel", "mouse_wheel", "off", &[("off", "Nothing"), ("volume", "Volume"), ("brightness", "Brightness")], S_MOUSE),
                            ("Middle click", "mouse_middle", "play", &[("off", "Nothing"), ("play", "Play / pause")], S_MOUSE + 10),
                            ("Double-click", "mouse_double", "off", &[("off", "Nothing"), ("shot", "Screenshot"), ("clip", "Clipboard"), ("note", "Note")], S_MOUSE + 20),
                        ];
                        for (k, (name, key, def, opts, base)) in rows.into_iter().enumerate() {
                            let mut row = c.cut_top(30.0, if k == 2 { 0.0 } else { 6.0 });
                            ui.text(name, row.cut_left(110.0, 8.0), 12.5, col::TEXT, Weight::Regular, Align::Left);
                            let cur = val(key, def);
                            for (j, (cell, (v, label))) in row.columns(4, 6.0).into_iter().zip(opts.iter()).enumerate() {
                                ui.chip(cell, label, base + j as u32, cur == *v, accent);
                                fit(&mut ui, &mut tight, label, 11.5, Weight::Semi, cell.w - 10.0);
                            }
                        }
                    }
                    _ => {
                        if let Some(names) = importing {
                            group(&mut ui, &mut c, "Import settings");
                            ui.text_wrap("Replace your settings and data on this PC with the ones in the file? Nookly starts again to load them.", c.cut_top(36.0, 4.0), 12.0, col::TEXT, Weight::Regular, Align::Left);
                            ui.text_wrap(&format!("In the file: {names}"), c.cut_top(30.0, 8.0), 10.5, col::DIM, Weight::Regular, Align::Left);
                            let b = cols(&mut c, 2, 30.0, 14.0);
                            ui.button_accent(b[0], "Replace", S_IMPORT_OK, accent);
                            ui.button(b[1], "Cancel", S_IMPORT_NO);
                        } else {
                            let r = c.cut_top(ROW_H, 14.0).columns(2, 8.0);
                            switch_row(&mut ui, &mut tight, r[0], "Start with Windows", "Open Nookly when you sign in", startup, S_STARTUP);
                            let how = if crate::packaged::is() { "Twice a day, in the Microsoft Store" } else { "Twice a day, automatically" };
                            switch_row(&mut ui, &mut tight, r[1], "Check for updates", how, st.update_check, S_UPDATE_AUTO);
                            let b = cols(&mut c, 3, 32.0, 8.0);
                            match waiting {
                                Some(_) if checking => ui.button(b[0], "One moment...", S_UPDATES),
                                Some(v) => {
                                    let label = if v.is_empty() { "Update Nookly".to_string() } else { format!("Update to {v}") };
                                    ui.button_accent(b[0], &label, S_UPDATES, accent);
                                }
                                None => ui.button(b[0], if checking { "Checking..." } else { "Check for updates" }, S_UPDATES),
                            }
                            ui.button(b[1], "Open data folder", S_DATA);
                            ui.button(b[2], "Welcome tour", S_TOUR);
                            let b = cols(&mut c, 2, 32.0, 14.0);
                            ui.button(b[0], "Export settings", S_EXPORT);
                            ui.button(b[1], "Import settings", S_IMPORT);
                            for s in ["Check for updates", "Open data folder", "Welcome tour", "Export settings", "Import settings"] {
                                fit(&mut ui, &mut tight, s, 12.0, Weight::Semi, b[0].w.min((c.w - 16.0) / 3.0) - 16.0);
                            }
                        }
                        group(&mut ui, &mut c, "About");
                        let card = c.cut_top(100.0, 0.0);
                        ui.fill_rr(card, 14.0, col::TEXT.with_a(0.045));
                        let mut inner = card.inset(14.0);
                        let buttons = inner.cut_bottom(28.0, 0.0);
                        draw_logo(&mut ui, inner.cut_left(40.0, 12.0).centered(40.0, 40.0));
                        let v = format!("Nookly {}", crate::modules::update::VERSION);
                        ui.text(&v, inner.cut_top(20.0, 0.0), 14.0, col::TEXT, Weight::Semi, Align::Left);
                        ui.text("A living notch for Windows. Free and open source.", inner, 11.5, col::DIM, Weight::Regular, Align::Left);
                        let b = buttons.columns(3, 8.0);
                        ui.button(b[0], "GitHub page", S_GITHUB);
                        ui.button(b[1], "Privacy policy", S_POLICY);
                        ui.button_c(b[2], "Quit Nookly", S_QUIT, col::RED.with_a(0.18), col::RED);
                    }
                }
                if section == 0 {
                    ui.pop_clip();
                    for h in ui.hits[hits_from..].iter_mut() {
                        let (y0, y1) = (h.rect.y.max(view.y), h.rect.b().min(view.b()));
                        h.rect = Rect::new(h.rect.x, y0, h.rect.w, (y1 - y0).max(0.0));
                    }
                    let content = c.y - top;
                    list_max = (content - view.h).max(0.0);
                    // (Fewer options than before: up to the new end.)
                    list_scroll = list_scroll.clamp(0.0, list_max);
                    if list_max > 0.0 {
                        let track = Rect::new(view.r() - 3.0, view.y, 3.0, view.h);
                        let th = (view.h * view.h / content).max(24.0);
                        let ty = track.y + (list_scroll / list_max) * (track.h - th);
                        ui.fill_rr(track, 1.5, col::TEXT.with_a(0.06));
                        ui.fill_rr(Rect::new(track.x, ty, 3.0, th), 1.5, col::TEXT.with_a(0.3));
                    }
                    c.y = c.y.min(bottom);
                }
                room = Some(bottom - c.y);

                // What the control under the mouse does.
                let under = ui.hits.iter().rev().find(|h| h.rect.contains(mouse.0, mouse.1)).copied();
                let tip = under
                    .map(|h| {
                        if !h.tip.is_empty() {
                            h.tip
                        } else if h.module < self.modules.len() {
                            self.modules[h.module].tip(h.id)
                        } else {
                            settings_tip(h.id)
                        }
                    })
                    .filter(|s| !s.is_empty());
                let mut hr = hint;
                ui.icon("\u{E946}", hr.cut_left(14.0, 6.0), 10.5, col::FAINT);
                ui.text(tip.unwrap_or("Changes apply and save straight away."), hr, 11.0, if tip.is_some() { col::DIM } else { col::FAINT }, Weight::Regular, Align::Left);
            }
        }
        if let Some(r) = room {
            sw.room[section as usize] = r;
        }
        sw.order_cells = order_cells;
        sw.list_cells = list_cells;
        sw.list_slots = list_slots;
        sw.list_view = list_view;
        sw.list_rows = list_rows;
        sw.rename = rename;
        sw.list_scroll = list_scroll;
        sw.list_max = list_max;
        for s in tight.unwrap_or_default() {
            if !sw.tight.contains(&s) {
                sw.tight.push(s);
            }
        }
    }

    /// Apply a settings click.
    pub(super) fn settings_action(&mut self, id: u32) {
        match id {
            S_ORDER_RESET => {
                self.settings.extra.remove("panel_order");
            }
            S_MASTER => {
                let on = self.notch_on();
                self.settings.extra.insert("notch_on".into(), if on { "0" } else { "1" }.into());
                self.settings.save();
                self.check_fullscreen();
                self.sync_pet();
            }
            i if (S_STYLE..S_STYLE + NotchStyle::ALL.len() as u32).contains(&i) => {
                self.undock();
                self.settings.style = NotchStyle::ALL[(i - S_STYLE) as usize];
            }
            i if (S_EDGE..S_EDGE + Edge::ALL.len() as u32).contains(&i) => {
                self.set_edge(Edge::ALL[(i - S_EDGE) as usize], false);
            }
            i if (S_NOTCH_OPTION..S_NOTCH_OPTION + 10 * free::OPTIONS.len() as u32).contains(&i) => {
                let (o, v) = (((i - S_NOTCH_OPTION) / 10) as usize, ((i - S_NOTCH_OPTION) % 10) as usize);
                if let Some((v, _)) = free::OPTIONS[o].3.get(v) {
                    self.settings.extra.insert(free::OPTIONS[o].0.into(), v.to_string());
                }
                self.place();
            }
            S_NOTCH_MATCH => {
                let on = free::matches_bar(&self.settings);
                self.settings.extra.insert("notch_match".into(), if on { "0" } else { "1" }.into());
                self.place();
            }
            S_CENTER => {
                let e = self.edge();
                self.set_edge(e, true);
            }
            S_MASCOT => self.settings.personality = false,
            i if (S_MASCOT + 1..=S_MASCOT + Mascot::ALL.len() as u32).contains(&i) => {
                self.settings.personality = true;
                self.settings.mascot = Mascot::ALL[(i - S_MASCOT - 1) as usize];
            }
            S_STARTUP => {
                tray::set_startup(!tray::startup_enabled());
                self.startup_cache = tray::startup_enabled();
            }
            S_VOLUME => self.settings.volume_overlay = !self.settings.volume_overlay,
            S_UPDATE_AUTO => self.settings.update_check = !self.settings.update_check,
            S_PRIVACY => self.settings.privacy_dots = !self.settings.privacy_dots,
            i if (S_SOUND..S_SOUND + Sound::ALL.len() as u32).contains(&i) => {
                let s = Sound::ALL[(i - S_SOUND) as usize];
                self.settings.sound = s;
                sound::set(s);
                sound::play(s);
            }
            S_CLIP_ON => self.settings.clip_on = !self.settings.clip_on,
            S_COPY_TOAST => self.settings.copy_toast = !self.settings.copy_toast,
            S_CLOCK12 => {
                self.settings.clock12 = !self.settings.clock12;
                crate::time::H12.store(self.settings.clock12, std::sync::atomic::Ordering::Relaxed);
            }
            S_MAKE_ROOM => {
                self.settings.make_room = !self.settings.make_room;
                self.sync_passthrough();
            }
            i if (S_THEME..S_THEME + crate::gfx::THEMES.len() as u32).contains(&i) => {
                self.settings.theme = crate::gfx::THEMES[(i - S_THEME) as usize].key.to_string();
                self.backdrop = None;
            }
            S_CUSTOM => {
                self.settings.theme = "custom".into();
                self.backdrop = None;
            }
            i if (S_CBG..S_CBG + 8).contains(&i) => {
                self.settings.extra.insert("custom_bg".into(), format!("{:06X}", CUSTOM_BG[(i - S_CBG) as usize]));
            }
            i if (S_CTEXT..S_CTEXT + 8).contains(&i) => {
                self.settings.extra.insert("custom_text".into(), format!("{:06X}", CUSTOM_TEXT[(i - S_CTEXT) as usize]));
            }
            S_CFIX => {
                // The readable one of white and near-black.
                let (bg, _) = custom_colors(&self.settings);
                let w = crate::gfx::contrast(hex(bg), hex(0xFFFFFF));
                let b = crate::gfx::contrast(hex(bg), hex(0x111111));
                self.settings.extra.insert("custom_text".into(), if w >= b { "FFFFFF" } else { "111111" }.into());
            }
            S_GLOW | S_MOTION | S_TAB_HOVER => {
                let k = match id {
                    S_GLOW => "album_glow",
                    S_MOTION => "reduce_motion",
                    _ => "tab_hover",
                };
                let on = self.settings.extra.get(k).map_or(false, |v| v == "1");
                self.settings.extra.insert(k.into(), if on { "0" } else { "1" }.into());
            }
            i if (S_SIZE..S_SIZE + 3).contains(&i) => {
                self.settings.extra.insert("ui_size".into(), ["s", "m", "l"][(i - S_SIZE) as usize].into());
                self.settings.save();
                self.place();
            }
            S_HIDEAPP_ADD => {
                let mut v = hidden_apps(&self.settings);
                if !self.last_front.is_empty() && !v.contains(&self.last_front) {
                    v.push(self.last_front.clone());
                }
                self.settings.extra.insert("hide_apps".into(), v.join("|"));
            }
            i if (S_HIDEAPP..S_HIDEAPP + 10).contains(&i) => {
                let mut v = hidden_apps(&self.settings);
                let k = (i - S_HIDEAPP) as usize;
                if k < v.len() {
                    v.remove(k);
                }
                self.settings.extra.insert("hide_apps".into(), v.join("|"));
            }
            i if (S_PROFILE..S_PROFILE + 3).contains(&i) => {
                crate::features::switch_profile(&mut self.settings, crate::features::PROFILES[(i - S_PROFILE) as usize]);
                crate::time::SECONDS.store(self.settings.seconds, std::sync::atomic::Ordering::Relaxed);
                self.backdrop = None;
            }
            S_PROFILE_AUTO => {
                let on = self.settings.extra.get("profile_auto").map_or(false, |v| v == "1");
                self.settings.extra.insert("profile_auto".into(), if on { "0" } else { "1" }.into());
            }
            S_SECONDS => {
                self.settings.seconds = !self.settings.seconds;
                crate::time::SECONDS.store(self.settings.seconds, std::sync::atomic::Ordering::Relaxed);
            }
            S_MASCOT_ALWAYS => self.settings.mascot_always = !self.settings.mascot_always,
            S_TASKBAR_PET => {
                let on = self.settings.extra.get("taskbar_pet").map_or(false, |v| v == "1");
                self.settings.extra.insert("taskbar_pet".into(), if on { "0" } else { "1" }.into());
                self.sync_pet();
            }
            i if (S_MASCOT_POS..S_MASCOT_POS + 3).contains(&i) => self.settings.mascot_pos = (i - S_MASCOT_POS) as u8,
            i if (S_FEATURE..S_FEATURE + crate::features::FEATURES.len() as u32).contains(&i) => {
                let key = crate::features::FEATURES[(i - S_FEATURE) as usize].key;
                let on = crate::features::is_on(&self.settings, key);
                let panel = crate::features::background(key).is_none() && key != "Widgets";
                // At least one panel always stays.
                if on && panel && self.tab_list().len() <= 1 {
                    return;
                }
                crate::features::set_on(&mut self.settings, key, !on);
            }
            i if (S_PRESET..S_PRESET + crate::features::PRESETS.len() as u32).contains(&i) => {
                crate::features::apply_preset(&mut self.settings, (i - S_PRESET) as usize);
            }
            i if (S_HOTKEY..S_HOTKEY + crate::features::HOTKEYS.len() as u32).contains(&i) => {
                let k = (i - S_HOTKEY) as usize;
                if self.recording == Some(k) {
                    self.stop_recording();
                } else {
                    self.start_recording(k);
                }
                self.request_frame();
                return;
            }
            i if (S_MOUSE..S_MOUSE + 30).contains(&i) => {
                let (key, opts): (&str, &[&str]) = match (i - S_MOUSE) / 10 {
                    0 => ("mouse_wheel", &["off", "volume", "brightness"]),
                    1 => ("mouse_middle", &["off", "play"]),
                    _ => ("mouse_double", &["off", "shot", "clip", "note"]),
                };
                if let Some(v) = opts.get(((i - S_MOUSE) % 10) as usize) {
                    self.settings.extra.insert(key.into(), v.to_string());
                }
            }
            S_EXPORT => self.deferred.push(Deferred::Export),
            S_IMPORT => self.deferred.push(Deferred::Import),
            S_IMPORT_NO => self.import_pending = None,
            S_IMPORT_OK => {
                if let Some(files) = self.import_pending.take() {
                    for (name, body) in files {
                        crate::store::write(&name, &body);
                    }
                    // Start again on the imported data.
                    self.deferred.push(Deferred::Restart);
                    return;
                }
            }
            S_POLICY => open_later("https://github.com/banulalakwindu/Nookly/blob/main/PRIVACY.md"),
            S_NOTIF_ON => self.settings.notif_on = !self.settings.notif_on,
            S_NOTIF_TEXT => self.settings.notif_text = !self.settings.notif_text,
            S_NOTIF_BANNERS => open_later("ms-settings:notifications"),
            S_NOTIF_UNMUTE => {
                self.settings.extra.remove(crate::modules::notifs::MUTED_KEY);
            }
            i if (S_CLIP_MODE..S_CLIP_MODE + ClipMode::ALL.len() as u32).contains(&i) => {
                self.settings.clip_mode = ClipMode::ALL[(i - S_CLIP_MODE) as usize];
            }
            S_UPDATES => {
                self.updates_clicked = self.t();
                if let Some(i) = self.modules.iter().position(|m| m.title() == "Updates") {
                    let what = if crate::modules::update::waiting(&self.settings).is_some() { crate::modules::update::A_INSTALL } else { crate::modules::update::A_CHECK_NOW };
                    self.call(i, |m, c| m.action(what, (0.0, 0.0), c));
                }
            }
            S_MASTER_TASKBAR => self.toggle_addon(BAR),
            S_MASTER_AMBIENCE => self.toggle_addon(AMB),
            S_BAR_AUTOHIDE => crate::barcfg::toggle_autohide(&mut self.settings, 0),
            S_BAR_HOVER | S_BAR_SCREENS | S_BAR_EACH | S_BAR_SOLID | S_BAR_WHEEL | S_BAR_DESKTOP => {
                let (key, default) = match id {
                    S_BAR_HOVER => ("bar_hover", true),
                    S_BAR_EACH => ("bar_autohide_each", false),
                    S_BAR_SOLID => ("bar_solid", false),
                    S_BAR_WHEEL => ("bar_wheel", false),
                    S_BAR_DESKTOP => ("bar_desktop", false),
                    _ => ("bar_screens", true),
                };
                let on = crate::barcfg::flag(&self.settings, key, default);
                self.settings.extra.insert(key.into(), if on { "0" } else { "1" }.into());
            }
            S_BAR_FOLLOW => {
                let follow = !self.settings.extra.get("bar_theme").is_some_and(|k| !k.is_empty() && k != "follow");
                let v = if follow { self.settings.theme.clone() } else { "follow".to_string() };
                self.settings.extra.insert("bar_theme".into(), v);
            }
            i if (S_BAR_THEME..S_BAR_THEME + crate::gfx::THEMES.len() as u32).contains(&i) => {
                self.settings.extra.insert("bar_theme".into(), crate::gfx::THEMES[(i - S_BAR_THEME) as usize].key.into());
            }
            S_BAR_WALL => {
                let on = self.settings.extra.get("bar_theme").is_some_and(|k| k == "wallpaper");
                let v = if on { "follow" } else { "wallpaper" };
                self.settings.extra.insert("bar_theme".into(), v.into());
                crate::wallpaper::check(&self.settings);
            }
            i if (S_BAR_STYLE..S_BAR_STYLE + crate::barcfg::Style::ALL.len() as u32).contains(&i) => {
                let s = crate::barcfg::Style::ALL[(i - S_BAR_STYLE) as usize];
                self.settings.extra.insert("bar_style".into(), s.key().into());
                // (The notch gives way when they'd share an edge.)
                self.place();
            }
            i if (S_BAR_OPTION..S_BAR_OPTION + 50).contains(&i) => {
                let (o, v) = (((i - S_BAR_OPTION) / 10) as usize, ((i - S_BAR_OPTION) % 10) as usize);
                if let Some((v, _)) = BAR_OPTIONS[o].2.get(v) {
                    self.settings.extra.insert(BAR_OPTIONS[o].0.into(), (*v).into());
                    self.place();
                }
            }
            S_BAR_CUSTOM => {
                // Yours starts from the notch's own colours.
                if !self.settings.extra.contains_key("bar_custom_bg") {
                    let (bg, text) = super::custom_colors(&self.settings);
                    self.settings.extra.insert("bar_custom_bg".into(), format!("{bg:06X}"));
                    self.settings.extra.insert("bar_custom_text".into(), format!("{text:06X}"));
                }
                self.settings.extra.insert("bar_theme".into(), "custom_bar".into());
            }
            i if (S_BAR_CBG..S_BAR_CBG + 8).contains(&i) => {
                self.settings.extra.insert("bar_custom_bg".into(), format!("{:06X}", CUSTOM_BG[(i - S_BAR_CBG) as usize]));
            }
            i if (S_BAR_CTEXT..S_BAR_CTEXT + 8).contains(&i) => {
                self.settings.extra.insert("bar_custom_text".into(), format!("{:06X}", CUSTOM_TEXT[(i - S_BAR_CTEXT) as usize]));
            }
            S_BAR_CFIX => {
                let (bg, _) = super::custom_colors_of(&self.settings, "bar_");
                let w = crate::gfx::contrast(hex(bg), hex(0xFFFFFF));
                let b = crate::gfx::contrast(hex(bg), hex(0x111111));
                self.settings.extra.insert("bar_custom_text".into(), if w >= b { "FFFFFF" } else { "111111" }.into());
            }
            i if (S_SEC_ALIGN..S_SEC_ALIGN + 5).contains(&i) => crate::barcfg::set_align(&mut self.settings, crate::barcfg::Align::ALL[(i - S_SEC_ALIGN) as usize]),
            S_SEC_SPLIT => {
                let on = crate::barcfg::split_apps(&self.settings);
                if let Some(sw) = self.swin.as_mut() {
                    sw.list_at = None;
                }
                crate::barcfg::set_split(&mut self.settings, !on);
                self.settings.save();
                self.bar_notify();
            }
            i if (S_APP_BACK..S_APP_BACK + 256).contains(&i) => {
                let (l, rows, _) = bar_rows(&self.settings);
                if let Some(crate::barcfg::Row::Thing(k)) = rows.get((i - S_APP_BACK) as usize) {
                    if let crate::barcfg::Thing::App(key) = &l.items[*k].thing {
                        crate::barcfg::unplace_app(&mut self.settings, key);
                        self.settings.save();
                        self.bar_notify();
                    }
                }
            }
            S_SEC_LINE => {
                let on = crate::barcfg::flag(&self.settings, "bar_divider", false);
                self.settings.extra.insert("bar_divider".into(), if on { "0" } else { "1" }.into());
            }
            S_SEC_ADD => {
                let n = crate::barcfg::layout(&self.settings).len();
                let more = crate::barcfg::add_break(&mut self.settings, n);
                if let Some(sw) = self.swin.as_mut() {
                    // (In sight: it's the last.)
                    sw.list_scroll = 1e6;
                    sw.bar_note = (!more).then(|| ("That's as many sections as there can be", crate::time::unix_now()));
                }
            }
            S_SEC_RESET => {
                let now = crate::time::unix_now();
                let sure = self.swin.as_ref().and_then(|sw| sw.bar_note).is_some_and(|n| n.0 == RESET_NOTE && now - n.1 < 5.0);
                if sure {
                    crate::barcfg::reset_sections(&mut self.settings);
                }
                if let Some(sw) = self.swin.as_mut() {
                    sw.bar_note = (!sure).then_some((RESET_NOTE, now));
                }
            }
            i if (S_SEC_LESS..S_SEC_LESS + 8).contains(&i) => crate::barcfg::step_width(&mut self.settings, (i - S_SEC_LESS) as usize, -1),
            i if (S_SEC_MORE..S_SEC_MORE + 8).contains(&i) => crate::barcfg::step_width(&mut self.settings, (i - S_SEC_MORE) as usize, 1),
            i if (S_SEC_AUTO..S_SEC_AUTO + 8).contains(&i) => crate::barcfg::step_width(&mut self.settings, (i - S_SEC_AUTO) as usize, 0),
            i if (S_SEC_FIT..S_SEC_FIT + 16).contains(&i) => {
                use crate::barcfg::Fit;
                let k = i - S_SEC_FIT;
                crate::barcfg::set_fit(&mut self.settings, (k / 2) as usize, if k % 2 == 0 { Fit::Scroll } else { Fit::Shrink });
            }
            i if (S_SEC_JOIN..S_SEC_JOIN + 8).contains(&i) => crate::barcfg::join_section(&mut self.settings, (i - S_SEC_JOIN) as usize),
            i if (S_BAR_WID_SHOW..S_BAR_WID_SHOW + 50).contains(&i) => crate::barcfg::remove_widget(&mut self.settings, (i - S_BAR_WID_SHOW) as usize),
            i if (S_BAR_WID_SIZE..S_BAR_WID_SIZE + 256).contains(&i) => {
                let k = i - S_BAR_WID_SIZE;
                crate::barcfg::resize_widget(&mut self.settings, (k / 4) as usize, crate::barcfg::Size::ALL[(k % 4) as usize]);
            }
            i if (S_BAR_WID_ADD..S_BAR_WID_ADD + crate::barcfg::CATALOG.len() as u32).contains(&i) => {
                // Click to put it on; click again to take it off.
                let d = &crate::barcfg::CATALOG[(i - S_BAR_WID_ADD) as usize];
                match crate::barcfg::placed(&self.settings).iter().position(|p| p.id == d.id) {
                    Some(pos) => crate::barcfg::remove_widget(&mut self.settings, pos),
                    None if !self.bar_features_off().contains(&d.feature) => crate::barcfg::add_widget(&mut self.settings, d.id),
                    None => {}
                }
            }
            i if (S_BAR_VIEW..S_BAR_VIEW + 2).contains(&i) => {
                self.settings.extra.insert("bar_hover_view".into(), if i == S_BAR_VIEW { "preview" } else { "list" }.into());
            }
            i if (S_BAR_MAX..S_BAR_MAX + 4).contains(&i) => {
                let now: usize = self.settings.extra.get("bar_max_apps").and_then(|v| v.parse().ok()).unwrap_or(0);
                let n = match i - S_BAR_MAX {
                    0 => 0,
                    1 if now == 0 => BAR_MAX_START,
                    1 => now.saturating_sub(1).max(1),
                    2 if now == 0 => BAR_MAX_START,
                    2 => (now + 1).min(BAR_MAX_TOP),
                    _ if now == 0 => BAR_MAX_START,
                    _ => now,
                };
                self.settings.extra.insert("bar_max_apps".into(), n.to_string());
            }
            i if (S_BAR_MORE..S_BAR_MORE + 2).contains(&i) => {
                self.settings.extra.insert("bar_overflow".into(), if i == S_BAR_MORE { "dots" } else { "stack" }.into());
            }
            i if (S_BAR_SIZE..S_BAR_SIZE + 3).contains(&i) => {
                self.settings.extra.insert("bar_size".into(), ["s", "m", "l"][(i - S_BAR_SIZE) as usize].into());
            }
            i if (S_BAR_SHOW..S_BAR_SHOW + crate::barcfg::ITEMS.len() as u32).contains(&i) => {
                let key = crate::barcfg::ITEMS[(i - S_BAR_SHOW) as usize].0;
                let on = crate::barcfg::order(&self.settings).iter().any(|x| x.0 == key && x.1);
                crate::barcfg::set_shown(&mut self.settings, key, !on);
            }
            i if (S_BAR_OTHER..S_BAR_OTHER + 20).contains(&i) => {
                if let Some(x) = crate::barcfg::ITEMS.get((i - S_BAR_OTHER) as usize) {
                    crate::barcfg::other_toggle(&mut self.settings, x.0);
                }
            }
            i if (S_BAR_OTHER + 20..S_BAR_OTHER + 100).contains(&i) => {
                if let Some(p) = crate::barcfg::placed(&self.settings).get((i - S_BAR_OTHER - 20) as usize).cloned() {
                    crate::barcfg::other_toggle(&mut self.settings, &format!("@{}", p.id));
                }
            }
            S_BAR_GET => self.get_bar(),
            S_BAR_REMOVE => self.remove_bar(),
            i if (S_AMB_FX..S_AMB_FX + AMB_FX.len() as u32).contains(&i) => {
                let key = AMB_FX[(i - S_AMB_FX) as usize].0;
                let on = amb_on(&self.settings, key);
                self.settings.extra.insert(key.into(), if on { "0" } else { "1" }.into());
            }
            i if (S_AMB_AMOUNT..S_AMB_AMOUNT + 3).contains(&i) => {
                self.settings.extra.insert("amb_amount".into(), ["light", "normal", "heavy"][(i - S_AMB_AMOUNT) as usize].into());
            }
            i if (S_AMB_WIND..S_AMB_WIND + AMB_WIND.len() as u32).contains(&i) => {
                self.settings.extra.insert("amb_wind".into(), AMB_WIND[(i - S_AMB_WIND) as usize].0.into());
            }
            S_AMB_SETTLE | S_AMB_AROUND | S_AMB_POINTER | S_AMB_FULLSCREEN | S_AMB_BATTERY => {
                let key = match id {
                    S_AMB_SETTLE => "amb_settle",
                    S_AMB_AROUND => "amb_around",
                    S_AMB_POINTER => "amb_pointer",
                    S_AMB_FULLSCREEN => "amb_fullscreen",
                    _ => "amb_battery",
                };
                let on = amb_on(&self.settings, key);
                self.settings.extra.insert(key.into(), if on { "0" } else { "1" }.into());
            }
            i if (S_AMB_FPS..S_AMB_FPS + 2).contains(&i) => {
                self.settings.extra.insert("amb_fps".into(), if i == S_AMB_FPS { "30" } else { "60" }.into());
            }
            S_AMB_GET => self.get_addon(AMB),
            S_AMB_REMOVE => self.remove_addon(AMB),
            S_DATA => open_later(crate::store::dir().display().to_string()),
            S_GITHUB => open_later(format!("https://github.com/{}", crate::modules::update::REPO)),
            S_QUIT => self.deferred.push(Deferred::Quit),
            _ => {}
        }
        self.settings.save();
        self.bar_notify();
        // Modules that mirror settings (clipboard, privacy dots) pick it up now.
        self.tick();
        self.request_frame();
    }
}

// ------------------------------------------------------------ drawing bits

/// Labels that don't fit (self-test and docs runs only; None = don't measure).
type Tight = Option<Vec<String>>;

fn fit(ui: &mut Ui, tight: &mut Tight, s: &str, size: f32, w: Weight, room: f32) {
    if let Some(v) = tight {
        if ui.measure(s, size, w) > room {
            v.push(s.to_string());
        }
    }
}

/// A small grey heading over a group of controls.
fn group(ui: &mut Ui, c: &mut Rect, label: &str) {
    ui.text(label, c.cut_top(16.0, 6.0), 11.5, col::DIM, Weight::Semi, Align::Left);
}

/// An on/off switch (a dark knob that themes don't recolour).
fn switch(ui: &mut Ui, sw: Rect, on: bool, enabled: bool) {
    let r = sw.h / 2.0;
    if !enabled {
        ui.stroke_rr(sw.inset(0.6), r - 0.6, col::FAINT, 1.2);
        ui.circle(sw.x + r, sw.cy(), r - 4.0, col::FAINT);
    } else if on {
        ui.fill_rr(sw, r, col::ACCENT);
        ui.circle(sw.r() - r, sw.cy(), r - 2.0, hex(0x010101));
    } else {
        ui.fill_rr(sw, r, col::TEXT.with_a(0.18));
        ui.circle(sw.x + r, sw.cy(), r - 2.0, col::TEXT);
    }
}

/// The tab's master switch, at the top of the sidebar.
fn master_card(ui: &mut Ui, r: Rect, name: &str, state: &str, on: bool, enabled: bool, id: u32) {
    let hov = enabled && ui.hovered(r);
    let bg = if on { col::ACCENT.with_a(if hov { 0.2 } else { 0.14 }) } else { col::TEXT.with_a(if hov { 0.08 } else { 0.05 }) };
    ui.fill_rr(r, 12.0, bg);
    let mut c = r.inset_xy(12.0, 0.0);
    let sw = c.cut_right(38.0, 8.0).centered(38.0, 22.0);
    ui.text(name, Rect::new(c.x, r.y + 9.0, c.w, 19.0), 13.5, if enabled { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
    ui.text(state, Rect::new(c.x, r.y + 28.0, c.w, 16.0), 10.5, if on { col::ACCENT } else { col::DIM }, Weight::Regular, Align::Left);
    switch(ui, sw, on, enabled);
    ui.hit_tip(r, id, "");
}

/// Tab icon: a tiny screen with a notch on top (0), a taskbar along the
/// bottom (1), or flakes falling (2).
fn mini_screen(ui: &mut Ui, r: Rect, kind: u8, c: Color) {
    ui.stroke_rr(r.inset(0.6), 2.5, c, 1.2);
    match kind {
        1 => ui.fill_rr(Rect::new(r.x + 2.0, r.b() - 4.5, r.w - 4.0, 2.5), 1.0, c),
        2 => {
            for (dx, dy) in [(-4.5, -2.0), (0.5, 1.5), (4.5, -1.0)] {
                ui.circle(r.cx() + dx, r.cy() + dy, 1.3, c);
            }
        }
        _ => ui.fill_rr(Rect::new(r.cx() - 3.5, r.y, 7.0, 3.5), 1.5, c),
    }
}

/// A setting with a line of explanation under it and a switch on the right;
/// the whole row is clickable.
fn switch_row(ui: &mut Ui, tight: &mut Tight, r: Rect, label: &str, desc: &str, on: bool, id: u32) {
    let hov = ui.hovered(r);
    ui.fill_rr(r, 12.0, col::TEXT.with_a(if hov { 0.075 } else { 0.045 }));
    let mut row = r.inset_xy(14.0, 0.0);
    let sw = row.cut_right(36.0, 10.0).centered(36.0, 20.0);
    ui.text(label, Rect::new(row.x, r.y + 5.0, row.w, 19.0), 13.0, col::TEXT, Weight::Semi, Align::Left);
    ui.text(desc, Rect::new(row.x, r.y + 23.0, row.w, 16.0), 11.0, col::DIM, Weight::Regular, Align::Left);
    fit(ui, tight, label, 13.0, Weight::Semi, row.w);
    fit(ui, tight, desc, 11.0, Weight::Regular, row.w);
    switch(ui, sw, on, true);
    ui.hit_tip(r, id, "");
}

/// Settings > Features: one row per feature, its icon in colour while on.
fn feature_row(ui: &mut Ui, tight: &mut Tight, row: Rect, name: &str, icon: &str, on: bool, id: u32) {
    let accent = col::ACCENT;
    let hov = ui.hovered(row);
    let bg = match (on, hov) {
        (true, false) => accent.with_a(0.13),
        (true, true) => accent.with_a(0.2),
        (false, false) => col::BTN,
        (false, true) => col::BTN_HOVER,
    };
    ui.fill_rr(row, 12.0, bg);
    // On: a warm tint, the icon in colour and a ring; off: plain and grey.
    // (No switch: the columns are narrow and the names need the room.)
    if on {
        ui.stroke_rr(row, 12.0, accent.with_a(0.45), 1.0);
    }
    let mut c = row.inset_xy(8.0, 0.0);
    ui.icon(icon, c.cut_left(14.0, 6.0), 11.0, if on { accent } else { col::DIM });
    ui.text(name, c, 11.5, if on { col::TEXT } else { col::DIM }, if on { Weight::Semi } else { Weight::Regular }, Align::Left);
    fit(ui, tight, name, 11.5, Weight::Semi, c.w);
    ui.hit_tip(row, id, "");
}

/// Which theme picker: the notch's or the taskbar's (their ids, the key
/// "Yours" saves as, and where its colours are kept).
#[derive(Clone, Copy)]
struct Pick {
    theme: u32,
    custom: u32,
    bg: u32,
    text: u32,
    fix: u32,
    custom_key: &'static str,
    prefix: &'static str,
}

const NOTCH_PICK: Pick = Pick { theme: S_THEME, custom: S_CUSTOM, bg: S_CBG, text: S_CTEXT, fix: S_CFIX, custom_key: "custom", prefix: "" };
const BAR_PICK: Pick = Pick { theme: S_BAR_THEME, custom: S_BAR_CUSTOM, bg: S_BAR_CBG, text: S_BAR_CTEXT, fix: S_BAR_CFIX, custom_key: "custom_bar", prefix: "bar_" };

/// Liquid Glass for a whole window of small text: a deeper tint than the
/// notch's, and its faintest text nearer the dim one.
fn sheet_glass(mut t: crate::gfx::Theme) -> crate::gfx::Theme {
    if t.tint < 1.0 {
        // (Coloured labels as dark as on the Light theme.)
        (t.bg.a, t.tint) = (0.62, 0.6);
    } else {
        t.bg.a = 0.5;
    }
    t.faint = t.faint.lerp(t.dim, 0.5);
    t
}

/// A shape in the notch's colour, solid also with Liquid Glass (little pictures of the
/// notch, a row that covers others).
fn solid_notch(ui: &mut Ui, r: Rect, rad: f32) {
    let c = ui.themed(col::NOTCH).with_a(1.0);
    ui.fill_rr_raw(r, rad, c);
}

/// The theme cards (every theme, then Yours), and with Yours its colours
/// and how readable they are: the same picker for the notch and the taskbar.
fn theme_picker(ui: &mut Ui, tight: &mut Tight, c: &mut Rect, st: &Settings, sel: &str, p: Pick) {
    let accent = col::ACCENT;
    let per = 6;
    let n = crate::gfx::THEMES.len() + 1;
    let n_rows = n.div_ceil(per);
    let grid = c.cut_top(n_rows as f32 * 50.0 + (n_rows - 1) as f32 * 6.0, 12.0);
    let rows = grid.rows(n_rows, 6.0);
    for i in 0..n {
        let cell = rows[i / per].columns(per, 6.0)[i % per];
        theme_tile(ui, tight, cell, i, st, sel, p);
    }
    if sel == p.custom_key {
        let (bg, text) = super::custom_colors_of(st, p.prefix);
        for (label, list, base, cur) in [("Background", &CUSTOM_BG, p.bg, bg), ("Text", &CUSTOM_TEXT, p.text, text)] {
            let mut row = c.cut_top(24.0, 4.0);
            ui.text(label, row.cut_left(80.0, 4.0), 11.0, col::DIM, Weight::Semi, Align::Left);
            for (k, cell) in row.columns(list.len(), 4.0).into_iter().enumerate() {
                let d = cell.centered(20.0, 20.0);
                ui.fill_rr_raw(d, 10.0, hex(list[k]));
                ui.stroke_rr(d, 10.0, if cur == list[k] { accent } else { col::TEXT.with_a(0.25) }, if cur == list[k] { 2.0 } else { 1.0 });
                ui.hit(cell, base + k as u32);
            }
        }
        let ratio = crate::gfx::contrast(hex(bg), hex(text));
        let mut row = c.cut_top(24.0, 10.0);
        if ratio < 4.5 {
            ui.button_c(row.cut_right(70.0, 6.0), "Fix it", p.fix, col::RED.with_a(0.2), col::RED);
        }
        let verdict = if ratio >= 7.0 { "(great)" } else if ratio >= 4.5 { "(readable)" } else { "(too low to read well)" };
        ui.text(&format!("Contrast {ratio:.1}:1 {verdict}"), row, 11.0, if ratio >= 4.5 { col::DIM } else { col::RED }, Weight::Regular, Align::Left);
    }
}

/// Settings > Theme: tile `i` (the last one is your own colours).
fn theme_tile(ui: &mut Ui, tight: &mut Tight, cell: Rect, i: usize, st: &Settings, sel_key: &str, p: Pick) {
    let accent = col::ACCENT;
    let custom = i == crate::gfx::THEMES.len();
    let th = if custom {
        let (bg, text) = super::custom_colors_of(st, p.prefix);
        crate::gfx::custom_theme(bg, text)
    } else {
        crate::gfx::THEMES[i]
    };
    let sel = if custom { sel_key == p.custom_key } else { sel_key == th.key };
    let saved = ui.theme;
    ui.theme = crate::gfx::THEMES[0];
    let bg = if sel { accent.with_a(0.22) } else if ui.hovered(cell) { col::BTN_HOVER } else { col::BTN };
    ui.fill_rr(cell, 10.0, bg);
    if sel {
        ui.stroke_rr(cell, 10.0, accent.with_a(0.85), 1.4);
    }
    let mut c = cell.inset(5.0);
    let screen = c.cut_top(24.0, 3.0);
    if th.glass {
        for (k, colr) in [0x7B5CFF, 0xFF8A5B, 0x3CC8C8].into_iter().enumerate() {
            let w = screen.w / 3.0;
            ui.fill_rr_raw(Rect::new(screen.x + k as f32 * w, screen.y, w + 0.5, screen.h), 0.0, hex(colr));
        }
    } else {
        ui.fill_rr_raw(screen, 5.0, hex(0x4A4A52));
    }
    let nr = Rect::new(screen.cx() - 18.0, screen.y + 4.0, 36.0, 14.0);
    ui.fill_rr_raw(nr, 7.0, th.bg);
    ui.theme = th;
    ui.text("4:20", nr, 8.0, col::TEXT, Weight::Semi, Align::Center);
    ui.theme = saved;
    let name = if custom { "Yours" } else { th.name };
    ui.text(name, c, 10.0, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Center);
    fit(ui, tight, name, 10.0, Weight::Semi, c.w);
    ui.hit_tip(cell, if custom { p.custom } else { p.theme + i as u32 }, "");
}

/// What Settings shows of the Widgets panel now (its view), if anything.
fn sw_widgets_view(sw: &SettingsWin) -> Option<u8> {
    match (sw.tab, sw.section) {
        (0, SEC_WIDGETS) => Some(0),
        (0, SEC_ALERTS) if sw.alert_view == 1 => Some(1),
        (0, SEC_LOCATION) => Some(2),
        _ => None,
    }
}

/// Settings > Panels: a panel's card, with its place in the order.
fn order_card(ui: &mut Ui, tight: &mut Tight, r: Rect, n: usize, name: &str, icon: &str, acc: Color, alpha: f32) {
    let saved = ui.g.alpha;
    ui.g.alpha = saved * alpha;
    let hov = ui.hovered(r);
    ui.fill_rr(r, 12.0, col::TEXT.with_a(if hov { 0.085 } else { 0.05 }));
    if alpha < 1.0 {
        ui.fill_rr(r, 12.0, col::NOTCH.with_a(0.7));
        ui.stroke_rr(r, 12.0, col::ACCENT, 1.5);
    }
    let mut c = r.inset_xy(10.0, 0.0);
    let num = c.cut_left(14.0, 4.0);
    ui.text(&n.to_string(), num, 11.0, col::FAINT, Weight::Semi, Align::Center);
    let ic = c.cut_left(26.0, 8.0).centered(26.0, 26.0);
    ui.circle(ic.cx(), ic.cy(), 13.0, acc.with_a(0.2));
    ui.icon(icon, ic, 12.0, acc);
    ui.icon("\u{E76F}", c.cut_right(14.0, 4.0), 11.0, col::FAINT);
    ui.text(name, c, 12.5, col::TEXT, Weight::Semi, Align::Left);
    fit(ui, tight, name, 12.5, Weight::Semi, c.w);
    ui.g.alpha = saved;
}

/// Settings > Mascot: tile `k` (0 = Clock, then each mascot).
fn mascot_tile(ui: &mut Ui, tight: &mut Tight, cell: Rect, k: usize, st: &Settings, t: f64, mouse: (f32, f32)) {
    let accent = col::ACCENT;
    let selected = if k == 0 { !st.personality } else { st.personality && st.mascot == Mascot::ALL[k - 1] };
    let hov = ui.hovered(cell);
    let bg = if selected {
        accent.with_a(0.22)
    } else if hov {
        col::BTN_HOVER
    } else {
        col::BTN
    };
    ui.fill_rr(cell, 12.0, bg);
    if selected {
        ui.stroke_rr(cell, 12.0, accent.with_a(0.8), 1.2);
    }
    let mut c = cell;
    let name_r = c.cut_bottom(16.0, 0.0);
    let pic = c.inset_xy(6.0, 4.0);
    if k == 0 {
        ui.text(&Now::get().hhmm(), pic, 13.0, col::TEXT, Weight::Semi, Align::Center);
        ui.text("Clock", name_r, 10.5, if selected { col::TEXT } else { col::DIM }, Weight::Regular, Align::Center);
    } else {
        let m = Mascot::ALL[k - 1];
        let mood = if hov { Mood::Wave } else { Mood::Eyes };
        let look = gaze(pic.cx(), pic.cy(), mouse, 80.0);
        ui.push_clip(cell);
        mascot::draw(ui, pic, m, mood, t, look);
        ui.pop_clip();
        ui.text(m.label(), name_r, 10.5, if selected { col::TEXT } else { col::DIM }, Weight::Regular, Align::Center);
        fit(ui, tight, m.label(), 10.5, Weight::Regular, cell.w - 6.0);
    }
    ui.hit_tip(cell, S_MASCOT + k as u32, "");
}

/// A notch-style tile (welcome tour and Settings): a tiny screen showing
/// that style, its name and a few words.
pub(super) fn style_tile(ui: &mut Ui, cell: Rect, s: NotchStyle, sel: bool, id: u32) {
    let accent = col::ACCENT;
    let hov = ui.hovered(cell);
    let bg = if sel { accent.with_a(0.2) } else if hov { col::BTN_HOVER } else { col::BTN };
    ui.fill_rr(cell, 12.0, bg);
    if sel {
        ui.stroke_rr(cell, 12.0, accent.with_a(0.85), 1.4);
    }
    let mut c = cell.inset(7.0);
    let screen = c.cut_top(30.0, 4.0);
    ui.fill_rr(screen, 6.0, hex(0x3A3A40));
    let cx = screen.cx();
    match s {
        NotchStyle::Full => {
            let n = Rect::new(cx - 30.0, screen.y, 60.0, 13.0);
            solid_notch(ui, n, 5.0);
            ui.text("12:30", n, 8.0, col::TEXT, Weight::Semi, Align::Center);
        }
        NotchStyle::Slim => {
            let n = Rect::new(cx - 20.0, screen.y, 40.0, 13.0);
            solid_notch(ui, n, 5.0);
            ui.text("12:30", n, 8.0, col::TEXT, Weight::Semi, Align::Center);
        }
        NotchStyle::Compact => solid_notch(ui, Rect::new(cx - 17.0, screen.y, 34.0, 8.0), 4.0),
        NotchStyle::Pill => ui.fill_rr(Rect::new(cx - 15.0, screen.y + 3.0, 30.0, 3.0), 1.5, col::TEXT.with_a(0.8)),
        NotchStyle::Hidden => {
            for k in 0..5 {
                ui.fill_rect(Rect::new(cx - 18.0 + k as f32 * 8.0, screen.y + 2.0, 4.0, 1.0), col::TEXT.with_a(0.25));
            }
        }
        NotchStyle::Floating => {
            let n = Rect::new(cx - 24.0, screen.y + 4.0, 48.0, 13.0);
            solid_notch(ui, n, 6.5);
            ui.text("12:30", n, 8.0, col::TEXT, Weight::Semi, Align::Center);
        }
        NotchStyle::Islands => {
            let n = Rect::new(cx - 15.0, screen.y + 4.0, 30.0, 13.0);
            for (r, dot) in [(Rect::new(n.x - 20.0, n.y, 17.0, 13.0), col::GREEN), (Rect::new(n.r() + 3.0, n.y, 22.0, 13.0), col::PINK)] {
                solid_notch(ui, r, 6.5);
                ui.circle(r.cx(), r.cy(), 2.2, dot);
            }
            solid_notch(ui, n, 6.5);
            ui.text("12:30", n, 8.0, col::TEXT, Weight::Semi, Align::Center);
        }
        NotchStyle::Bare => ui.text("12:30", Rect::new(cx - 24.0, screen.y + 4.0, 48.0, 13.0), 9.0, hex(0xFFFFFF), Weight::Semi, Align::Center),
    }
    let (name, desc) = match s {
        NotchStyle::Full => ("Full", "Clock, music, mascot"),
        NotchStyle::Slim => ("Slim", "Full, but narrower"),
        NotchStyle::Compact => ("Compact", "A smaller notch"),
        NotchStyle::Pill => ("Pill", "Just a thin bar"),
        NotchStyle::Hidden => ("Hidden", "Invisible until hovered"),
        NotchStyle::Floating => ("Floating", "A rounded pill"),
        NotchStyle::Islands => ("Islands", "One for each thing"),
        NotchStyle::Bare => ("Bare", "No background"),
    };
    ui.text(name, c.cut_top(16.0, 0.0), 12.5, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Center);
    ui.text_wrap(desc, c, 10.0, col::FAINT, Weight::Regular, Align::Center);
    ui.hit_tip(cell, id, "");
}

/// Settings > Notch > Appearance: the options of the styles away from the edge.
fn notch_options(ui: &mut Ui, tight: &mut Tight, c: &mut Rect, st: &Settings) {
    let bar = crate::barcfg::shape(st).style;
    let on = free::matches_bar(st);
    // (The taskbar's Notch style has no gap or corners to copy.)
    let copied = on && bar != crate::barcfg::Style::Notch;
    for (o, (key, label, usual, list, isles)) in free::OPTIONS.iter().enumerate() {
        if *isles && st.style != NotchStyle::Islands || !*isles && copied {
            continue;
        }
        let mut row = c.cut_top(28.0, 8.0);
        let name = row.cut_left(150.0, 10.0);
        ui.text(label, name, 12.5, col::TEXT, Weight::Semi, Align::Left);
        fit(ui, tight, label, 12.5, Weight::Semi, name.w);
        let is = st.extra.get(*key).filter(|v| list.iter().any(|l| l.0 == **v)).map_or(*usual, String::as_str);
        for (i, (cell, (v, name))) in row.columns(list.len(), 6.0).into_iter().zip(list.iter()).enumerate() {
            ui.chip(cell, name, S_NOTCH_OPTION + o as u32 * 10 + i as u32, is == *v, col::ACCENT);
            fit(ui, tight, name, 12.0, Weight::Semi, cell.w - 10.0);
        }
    }
    let desc = if on && !copied { "Colours only: the taskbar's Notch style has no gap or corners" } else { "Its theme, corners, distance and background" };
    switch_row(ui, tight, c.cut_top(ROW_H, 14.0), "Match my taskbar", desc, on, S_NOTCH_MATCH);
}

/// A little screen with the notch on top and a Nookly taskbar below.
fn taskbar_picture(ui: &mut Ui, ill: Rect) {
    let accent = col::ACCENT;
    ui.fill_rr_raw(ill, 16.0, hex(0x232327));
    ui.stroke_rr(ill, 16.0, col::TEXT.with_a(0.1), 1.0);
    let notch = Rect::new(ill.cx() - 34.0, ill.y, 68.0, 14.0);
    solid_notch(ui, notch, 7.0);
    ui.ellipse(notch.cx() - 6.0, notch.cy(), 1.6, 2.6, col::TEXT);
    ui.ellipse(notch.cx() + 6.0, notch.cy(), 1.6, 2.6, col::TEXT);
    let bar = Rect::new(ill.cx() - 80.0, ill.b() - 22.0, 160.0, 22.0);
    solid_notch(ui, bar, 9.0);
    solid_notch(ui, Rect::new(bar.x, bar.b() - 9.0, bar.w, 9.0), 0.0);
    for k in 0..6 {
        let x = bar.x + 14.0 + k as f32 * 23.0;
        let ic = Rect::new(x, bar.cy() - 5.0, 11.0, 11.0);
        ui.fill_rr(ic, 3.0, if k == 0 { col::BLUE } else if k == 3 { accent } else { col::TEXT.with_a(0.35) });
    }
}

/// Settings > Taskbar > Style: a style's card, a little screen with the
/// taskbar on it as your options and theme make it.
fn style_card(ui: &mut Ui, tight: &mut Tight, cell: Rect, s: &crate::barcfg::Shape, th: &crate::gfx::Theme, align: crate::barcfg::Align, sel: bool, id: u32) {
    use crate::barcfg::Style;
    let accent = col::ACCENT;
    let bg = if sel { accent.with_a(0.18) } else if ui.hovered(cell) { col::BTN_HOVER } else { col::BTN };
    ui.fill_rr(cell, 12.0, bg);
    if sel {
        ui.stroke_rr(cell, 12.0, accent.with_a(0.85), 1.4);
    }
    let mut c = cell.inset(6.0);
    let screen = c.cut_top(72.0, 4.0);
    ui.push_clip(screen);
    // A desktop, with a window.
    ui.fill_rr_raw(screen, 7.0, hex(0x2B3557));
    for (r, a) in [(34.0, 0.5), (24.0, 0.5)] {
        ui.fill_rr_raw(Rect::new(screen.r() - r * 1.3, screen.cy() - r, r * 2.0, r * 2.0), r, hex(0x5A3F70).with_a(a));
    }
    ui.fill_rr_raw(Rect::new(screen.x + 12.0, screen.y + 18.0, screen.w - 34.0, 30.0), 4.0, hex(0xFFFFFF).with_a(0.13));
    ui.fill_rr_raw(Rect::new(screen.x + 18.0, screen.y + 24.0, 26.0, 3.0), 1.5, hex(0xFFFFFF).with_a(0.25));
    // The taskbar: about a quarter of its size.
    let k = 0.25;
    let h = s.height * k;
    let gap = s.gap * k;
    // (On a side edge it's all turned: down is along, across is out.)
    let (long, deep) = if s.side { (screen.h, screen.w) } else { (screen.w, screen.h) };
    let turn = |r: Rect| if s.side { Rect::new(screen.x + r.y, screen.y + r.x, r.h, r.w) } else { Rect::new(screen.x + r.x, screen.y + r.y, r.w, r.h) };
    let y = if s.top { gap } else { deep - gap - h };
    // Start, the apps, the right end.
    let parts = if s.side { [(10.0, 1), (32.0, 4), (10.0, 1)] } else { [(16.0, 2), (36.0, 5), (16.0, 2)] };
    let space = match s.style {
        Style::Islands => 3.0,
        _ => 1.0,
    };
    let total: f32 = parts.iter().map(|p| p.0).sum::<f32>() + space * 2.0;
    // (Where they go, as the taskbar works it out.)
    let span = long - 8.0;
    let at = crate::barcfg::place(align, &parts.map(|p| p.0), space, span, Some(space));
    let wide = align.wide();
    let from = 4.0 + if wide { 0.0 } else { at[0] };
    let fill = if th.glass { hex(0xFFFFFF).with_a(0.24) } else { th.bg.with_a(s.opacity) };
    let rad = (s.radius * k).min(h / 2.0);
    let shape = |ui: &mut Ui, r: Rect, rad: f32| {
        let r = turn(r);
        ui.fill_rr_raw(r, rad, fill);
        ui.stroke_rr_raw(r, rad, hex(0xFFFFFF).with_a(if th.glass { 0.5 } else { 0.16 }), 0.8);
    };
    let whole = Rect::new(from, y, if wide { span } else { total }, h);
    match s.style {
        Style::Notch => {
            // (Its flat side is off the picture.)
            shape(ui, Rect::new(whole.x, whole.y, whole.w, h + 8.0), 4.0);
        }
        Style::Floating => shape(ui, whole, rad),
        Style::Classic => shape(ui, Rect::new(-2.0, y + if s.top { -2.0 } else { 0.0 }, long + 4.0, h + 2.0), 0.0),
        Style::Islands | Style::Bare => {}
    }
    for (p, (w, n)) in parts.into_iter().enumerate() {
        let r = Rect::new(4.0 + at[p], y, w, h);
        if s.style == Style::Islands {
            shape(ui, r, rad);
        }
        let step = (w - 4.0) / n as f32;
        for i in 0..n {
            let ic = turn(Rect::new(r.x + 2.0 + step * i as f32 + (step - 4.0) / 2.0, r.cy() - 2.0, 4.0, 4.0));
            let color = match (p, i) {
                (0, 0) => hex(0x4AA8FF),
                (1, 1) => hex(0xFFB43C),
                (1, 3) => hex(0x5CE1D2),
                _ => if th.glass { hex(0xFFFFFF).with_a(0.8) } else { th.text.with_a(0.6) },
            };
            ui.fill_rr_raw(ic, 1.3, color);
        }
    }
    ui.pop_clip();
    let name = s.style.name();
    ui.text(name, c, 12.0, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Center);
    fit(ui, tight, name, 12.0, Weight::Semi, c.w);
    ui.hit_tip(cell, id, "");
}

/// An add-on's tab before it's installed: a picture, what it is, and a
/// button to get it (then how the download went).
fn draw_addon_get(ui: &mut Ui, body: Rect, picture: fn(&mut Ui, Rect), name: &str, about: &str, get: &str, note: &str, state: crate::modules::update::AddOn, id: u32) {
    let accent = col::ACCENT;
    let mut c = body.centered(440.0, 380.0);
    picture(ui, c.cut_top(140.0, 22.0).centered(260.0, 140.0));
    ui.text(name, c.cut_top(28.0, 8.0), 20.0, col::TEXT, Weight::Semi, Align::Center);
    let badge = c.cut_top(22.0, 12.0).centered(118.0, 22.0);
    ui.fill_rr(badge, 11.0, accent.with_a(0.2));
    ui.text("Optional add-on", badge, 11.0, accent, Weight::Semi, Align::Center);
    ui.text_wrap(about, c.cut_top(64.0, 14.0), 12.0, col::DIM, Weight::Regular, Align::Center);
    let b = c.cut_top(34.0, 10.0).centered(200.0, 34.0);
    match state {
        crate::modules::update::AddOn::Busy => {
            ui.fill_rr(b, 17.0, accent.with_a(0.2));
            ui.text("Downloading\u{2026}", b, 12.5, accent, Weight::Semi, Align::Center);
        }
        crate::modules::update::AddOn::Failed(why) => {
            ui.button_accent(b, "Try again", id, accent);
            ui.text(&format!("Couldn't get it: {why}"), c.cut_top(18.0, 0.0), 11.0, col::RED, Weight::Regular, Align::Center);
        }
        crate::modules::update::AddOn::Idle => {
            ui.button_accent(b, get, id, accent);
            ui.text(note, c.cut_top(18.0, 0.0), 11.0, col::FAINT, Weight::Regular, Align::Center);
        }
    }
}

/// The Taskbar tab before the add-on is installed.
fn draw_taskbar_get(ui: &mut Ui, body: Rect) {
    draw_addon_get(
        ui,
        body,
        taskbar_picture,
        "Nookly Taskbar",
        "A taskbar in the notch's shape and theme: Start, search, your apps, widgets (clock, date, weather, music, system...) and notifications. It's not part of the Nookly download, so Nookly stays small: get it only if you want it. It runs only while it's switched on.",
        "Download taskbar",
        "Under 1 MB, from this version's GitHub release (checked before it's installed)",
        crate::modules::update::TASKBAR.state(),
        S_BAR_GET,
    );
}

/// A little screen with a window, flakes falling and a few resting on the
/// window's top edge.
fn ambience_picture(ui: &mut Ui, ill: Rect) {
    let accent = col::ACCENT;
    ui.fill_rr_raw(ill, 16.0, hex(0x232327));
    ui.stroke_rr(ill, 16.0, col::TEXT.with_a(0.1), 1.0);
    let win = Rect::new(ill.x + 60.0, ill.y + 62.0, 140.0, 62.0);
    solid_notch(ui, win, 8.0);
    ui.fill_rr(Rect::new(win.x + 10.0, win.y + 10.0, 50.0, 6.0), 3.0, col::TEXT.with_a(0.3));
    ui.fill_rr(Rect::new(win.x + 10.0, win.y + 22.0, 90.0, 5.0), 2.5, col::TEXT.with_a(0.15));
    // Falling (raw white, as below).
    for (x, y, r) in [(24.0, 18.0, 2.2), (52.0, 40.0, 1.8), (88.0, 22.0, 2.4), (122.0, 44.0, 1.6), (150.0, 14.0, 2.0), (186.0, 34.0, 2.3), (222.0, 20.0, 1.8), (236.0, 70.0, 2.0), (30.0, 96.0, 2.2), (214.0, 112.0, 1.7)] {
        ui.fill_rr_raw(Rect::new(ill.x + x - r, ill.y + y - r, r * 2.0, r * 2.0), r, hex(0xF5F5F7).with_a(0.75));
    }
    // Settled on the window's top edge. (Raw white in every theme: the
    // picture's backdrop is always dark.)
    for (k, dx) in [8.0, 15.0, 21.0, 70.0, 76.0, 112.0, 118.0, 125.0].iter().enumerate() {
        let flake = Rect::new(win.x + dx - 2.2, win.y - 3.7, 4.4, 4.4);
        if k == 4 {
            ui.circle(flake.cx(), flake.cy(), 2.2, accent);
        } else {
            ui.fill_rr_raw(flake, 2.2, hex(0xF5F5F7));
        }
    }
}

/// The Ambience tab before the add-on is installed.
fn draw_ambience_get(ui: &mut Ui, body: Rect) {
    draw_addon_get(
        ui,
        body,
        ambience_picture,
        "Nookly Ambience",
        "Snow, rain, petals, leaves or sand drifting over your desktop and settling on the edges of your windows. It never takes a click, and it's not part of the Nookly download: get it only if you want it. It runs only while it's switched on.",
        "Download Ambience",
        "From this version's GitHub release (checked before it's installed)",
        crate::modules::update::AMBIENCE.state(),
        S_AMB_GET,
    );
}

/// What can fall (setting key, name), and the winds (value, name).
const AMB_FX: [(&str, &str); 5] = [("amb_snow", "Snow"), ("amb_rain", "Rain"), ("amb_petals", "Petals"), ("amb_leaves", "Leaves"), ("amb_sand", "Sand")];
const AMB_WIND: [(&str, &str); 4] = [("still", "Still"), ("left", "\u{2190} Left"), ("right", "Right \u{2192}"), ("storm", "Stormy")];

/// An Ambience setting that's on or off ("1"/"0"), with its default.
fn amb_on(st: &Settings, key: &str) -> bool {
    let default = matches!(key, "amb_snow" | "amb_around" | "amb_settle" | "amb_pointer" | "amb_fullscreen");
    crate::barcfg::flag(st, key, default)
}

/// The "Beta" tag's width, and the tag itself (its left edge at x,
/// centred on cy): Ambience is new, and still settling in.
fn beta_width(ui: &mut Ui) -> f32 {
    ui.measure("Beta", 9.5, Weight::Semi) + 12.0
}
fn beta_tag(ui: &mut Ui, x: f32, cy: f32) {
    let r = Rect::new(x, cy - 8.0, beta_width(ui), 16.0);
    ui.fill_rr(r, 8.0, col::ACCENT.with_a(0.18));
    ui.text("Beta", r, 9.5, col::ACCENT, Weight::Semi, Align::Center);
}

/// The Ambience tab once the add-on is installed.
fn draw_ambience_tab(ui: &mut Ui, tight: &mut Tight, body: Rect, st: &Settings, on: bool) {
    let accent = col::ACCENT;
    let mut c = body;
    let title = c.cut_top(26.0, 0.0);
    ui.text("Ambience", title, 19.0, col::TEXT, Weight::Semi, Align::Left);
    let tw = ui.measure("Ambience", 19.0, Weight::Semi);
    beta_tag(ui, title.x + tw + 8.0, title.cy());
    let subr = c.cut_top(18.0, 14.0);
    if on {
        let sub = "Weather on your desktop that settles on your windows' edges";
        ui.text(sub, subr, 11.5, col::DIM, Weight::Regular, Align::Left);
        fit(ui, tight, sub, 11.5, Weight::Regular, c.w);
    } else {
        ui.text("Ambience is off. These apply when you turn it on (switch on the left).", subr, 11.5, col::RED, Weight::Regular, Align::Left);
    }
    group(ui, &mut c, "What falls  \u{00B7}  pick one or more");
    for (i, (cell, (key, name))) in c.cut_top(30.0, 12.0).columns(5, 6.0).into_iter().zip(AMB_FX).enumerate() {
        ui.chip(cell, name, S_AMB_FX + i as u32, amb_on(st, key), accent);
    }
    let mut row = c.cut_top(52.0, 12.0);
    let mut left = row.cut_left((row.w - 16.0) * 0.42, 16.0);
    group(ui, &mut left, "How much");
    let amount = match st.extra.get("amb_amount").map(String::as_str) {
        Some("light") => 0,
        Some("heavy") => 2,
        _ => 1,
    };
    for (i, (cell, name)) in left.cut_top(30.0, 0.0).columns(3, 6.0).into_iter().zip(["Light", "Normal", "Heavy"]).enumerate() {
        ui.chip(cell, name, S_AMB_AMOUNT + i as u32, amount == i, accent);
    }
    group(ui, &mut row, "Wind");
    let wind = st.extra.get("amb_wind").map(String::as_str).unwrap_or("still");
    for (i, (cell, (key, name))) in row.cut_top(30.0, 0.0).columns(4, 6.0).into_iter().zip(AMB_WIND).enumerate() {
        ui.chip(cell, name, S_AMB_WIND + i as u32, wind == key, accent);
    }
    switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Settles on window edges", "Snow and sand pile up, water runs off, petals and leaves come to rest", amb_on(st, "amb_settle"), S_AMB_SETTLE);
    let mut pair = c.cut_top(ROW_H, 8.0);
    let a = pair.cut_left((pair.w - 8.0) / 2.0, 8.0);
    switch_row(ui, tight, a, "Only over the desktop", "Off: it falls in front of windows too", amb_on(st, "amb_around"), S_AMB_AROUND);
    switch_row(ui, tight, pair, "Your pointer stirs it", "Move, click, or drag along an edge", amb_on(st, "amb_pointer"), S_AMB_POINTER);
    let mut pair = c.cut_top(ROW_H, 8.0);
    let a = pair.cut_left((pair.w - 8.0) / 2.0, 8.0);
    switch_row(ui, tight, a, "Rests in full screen", "Games, videos and slides", amb_on(st, "amb_fullscreen"), S_AMB_FULLSCREEN);
    switch_row(ui, tight, pair, "Rests on battery", "Saves power while unplugged", amb_on(st, "amb_battery"), S_AMB_BATTERY);
    let b = c.cut_bottom(30.0, 0.0);
    let rm = Rect::new(b.r() - 150.0, b.y, 150.0, 30.0);
    // (In the Store's package it can't be deleted on its own.)
    if !crate::packaged::is() {
        ui.button(rm, "Remove Ambience", S_AMB_REMOVE);
    }
    let fps60 = st.extra.get("amb_fps").is_some_and(|v| v == "60");
    for (i, (cell, name)) in Rect::new(b.x, b.y, 250.0_f32.min(b.w - 170.0), 30.0).columns(2, 6.0).into_iter().zip(["30 fps \u{00B7} lighter", "60 fps \u{00B7} smoother"]).enumerate() {
        ui.chip(cell, name, S_AMB_FPS + i as u32, fps60 == (i == 1), accent);
    }
}

/// The Taskbar tab's sections, once the add-on is installed.
/// A row's grip (six dots) to drag it by.
fn grip(ui: &mut Ui, r: Rect, id: u32, active: bool) {
    let c = if active || ui.hovered(r) { col::TEXT } else { col::FAINT };
    for (dx, dy) in [(-2.5, -4.5), (2.5, -4.5), (-2.5, 0.0), (2.5, 0.0), (-2.5, 4.5), (2.5, 4.5)] {
        ui.circle(r.cx() + dx, r.cy() + dy, 1.4, c);
    }
    ui.hit_tip(r, id, "");
}

/// While a row is dragged: where it would land (a line in the accent
/// colour) and the row itself (`h` high) following the mouse, drawn by `row`.
fn drag_ghost(ui: &mut Ui, cells: &[Rect], from: usize, h: f32, accent: Color, row: impl FnOnce(&mut Ui, Rect)) {
    let my = ui.mouse.1;
    let to = drop_at(cells, my);
    let Some(src) = cells.get(from) else { return };
    if to != from {
        let t = cells[to];
        let y = if to > from { t.b() + 2.0 } else { t.y - 3.0 };
        ui.fill_rr(Rect::new(t.x + 4.0, y - 1.0, t.w - 8.0, 2.5), 1.25, accent);
    }
    let r = Rect::new(src.x, (my - h / 2.0).clamp(cells[0].y - 10.0, cells[cells.len() - 1].b() - h + 10.0), src.w, h);
    // Solid underneath (it covers the rows it passes over), with a soft
    // shadow.
    ui.fill_rr(Rect::new(r.x, r.y + 3.0, r.w, r.h), 13.0, hex(0x000000).with_a(0.35));
    solid_notch(ui, r, 11.0);
    row(ui, r);
}

fn draw_taskbar_tab(ui: &mut Ui, tight: &mut Tight, body: Rect, st: &Settings, section: u8, on: bool, off: &[&'static str], group_sel: u8, drag: Option<(u32, usize)>, (cells, slots): (&mut Vec<Rect>, &mut Vec<usize>), scroll: (&mut f32, &mut f32), list: ListState, note: Option<&str>) {
    let accent = col::ACCENT;
    let mut c = body;
    let (_, title, sub) = BAR_SECTIONS[section as usize % BAR_SECTIONS.len()];
    ui.text(title, c.cut_top(26.0, 0.0), 19.0, col::TEXT, Weight::Semi, Align::Left);
    let subr = c.cut_top(18.0, 14.0);
    if on {
        ui.text(sub, subr, 11.5, col::DIM, Weight::Regular, Align::Left);
    } else {
        ui.text("The taskbar is off. These apply when you turn it on (switch on the left).", subr, 11.5, col::RED, Weight::Regular, Align::Left);
    }
    match section {
        0 => {
            let autohide = crate::barcfg::autohide(st, 0);
            let each = crate::barcfg::other_screens(st) && crate::barcfg::flag(st, "bar_autohide_each", false);
            let hover = crate::barcfg::flag(st, "bar_hover", true);
            switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Auto-hide", if each { "On the main screen. The others: right-click the taskbar there" } else { "Slides away; touch its edge of the screen to bring it back" }, autohide, S_BAR_AUTOHIDE);
            switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Open on hover", "Off: lists and pop-ups open only when you click", hover, S_BAR_HOVER);
            let is = |k: &str| crate::barcfg::flag(st, k, false);
            switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Volume with the wheel", "Over an app: only that app's volume. Where the apps scroll, hold Ctrl", is("bar_wheel"), S_BAR_WHEEL);
            // (Only where they mean anything.)
            use crate::barcfg::Style;
            let style = crate::barcfg::shape(st).style;
            if matches!(style, Style::Islands | Style::Floating | Style::Bare) {
                switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Solid bar when a window is maximized", "Full width on that screen, joined to its edge", is("bar_solid"), S_BAR_SOLID);
            }
            if style != Style::Notch && !(style == Style::Classic && !autohide && !each) {
                switch_row(ui, tight, c.cut_top(ROW_H, 8.0), "Show-desktop button", "In the far corner. Click again to bring your windows back", is("bar_desktop"), S_BAR_DESKTOP);
            }
            c.cut_top(6.0, 0.0);
            group(ui, &mut c, "Size");
            let row = c.cut_top(30.0, 10.0);
            let size = match st.extra.get("bar_size").map(String::as_str) {
                Some("s") => 0,
                Some("l") => 2,
                _ => 1,
            };
            for (i, (cell, name)) in row.columns(3, 6.0).into_iter().zip(["Smaller", "Normal", "Larger"]).enumerate() {
                ui.chip(cell, name, S_BAR_SIZE + i as u32, size == i, accent);
            }
            let b = c.cut_bottom(30.0, 0.0);
            let rm = Rect::new(b.r() - 150.0, b.y, 150.0, 30.0);
            if !crate::packaged::is() {
                ui.button(rm, "Remove taskbar", S_BAR_REMOVE);
            }
            ui.text("The add-on runs only while it's on.", Rect::new(b.x, b.y, b.w - 160.0, 30.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
        }
        3 => {
            // The theme: the notch's, or one of its own (the same picker).
            let own = st.extra.get("bar_theme").filter(|k| !k.is_empty() && *k != "follow").cloned();
            switch_row(ui, tight, c.cut_top(ROW_H, 14.0), "Same theme as the notch", "Off: pick the taskbar's own theme below", own.is_none(), S_BAR_FOLLOW);
            let wall = own.as_deref() == Some("wallpaper");
            switch_row(ui, tight, c.cut_top(ROW_H, 14.0), "Colours from your wallpaper", "A deep shade of its strongest colour, new with every wallpaper", wall, S_BAR_WALL);
            match own {
                Some(_) if wall => {}
                Some(k) => {
                    group(ui, &mut c, "Theme  \u{00B7}  the taskbar and its pop-ups");
                    theme_picker(ui, tight, &mut c, st, &k, BAR_PICK);
                }
                None => {
                    let name = if st.theme == "custom" { "Yours" } else { crate::gfx::THEMES.iter().find(|t| t.key == st.theme).map_or("Default", |t| t.name) };
                    ui.text(&format!("Now: {name}, as the notch (Settings > Notch > Theme)."), c.cut_top(20.0, 0.0), 11.5, col::DIM, Weight::Regular, Align::Left);
                }
            }
        }
        BAR_STYLE => {
            let now = crate::barcfg::shape(st);
            let theme = crate::gfx::pick_theme(st, &crate::barcfg::theme_key(st), false);
            for (k, cell) in c.cut_top(112.0, 14.0).columns(5, 8.0).into_iter().enumerate() {
                let s = crate::barcfg::Style::ALL[k];
                let mut st = st.clone();
                st.extra.insert("bar_style".into(), s.key().into());
                style_card(ui, tight, cell, &crate::barcfg::shape(&st), &theme, crate::barcfg::align(&st, s), now.style == s, S_BAR_STYLE + k as u32);
            }
            if now.style == crate::barcfg::Style::Notch {
                ui.text_wrap("Grown out of the edge of the screen, like the notch. The other styles have options here: corners, thickness, the gap from the edge and more.", c.cut_top(40.0, 0.0), 11.5, col::DIM, Weight::Regular, Align::Left);
            }
            for (o, (key, label, list)) in BAR_OPTIONS.iter().enumerate() {
                // (Glass has its own see-through look.)
                if now.style == crate::barcfg::Style::Notch || !now.style.has(key) || (*key == "bar_opacity" && theme.glass) {
                    continue;
                }
                let mut row = c.cut_top(30.0, 10.0);
                let name = row.cut_left(130.0, 10.0);
                ui.text(label, name, 12.5, col::TEXT, Weight::Semi, Align::Left);
                fit(ui, tight, label, 12.5, Weight::Semi, name.w);
                let is = crate::barcfg::option(st, now.style, key);
                for (i, (cell, (v, name))) in row.columns(list.len(), 6.0).into_iter().zip(list.iter()).enumerate() {
                    ui.chip(cell, name, S_BAR_OPTION + o as u32 * 10 + i as u32, is == *v, accent);
                    fit(ui, tight, name, 12.0, Weight::Semi, cell.w - 10.0);
                }
            }
            if now.side || now.top {
                let say = if now.side { "Widgets are small on a side, and open their full view beside it. If the notch has the same side, it moves across." } else { "The notch moves to the bottom while the taskbar has the top." };
                ui.text_wrap(say, c.cut_top(30.0, 0.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
            }
        }
        BAR_OTHER => {
            use crate::barcfg::{ITEMS, def, other_screens, other_shows, placed};
            let on = other_screens(st);
            switch_row(ui, tight, c.cut_top(ROW_H, 12.0), "Taskbar on other screens", "Off: only on the main screen", on, S_BAR_SCREENS);
            if on {
                switch_row(ui, tight, c.cut_top(ROW_H, 12.0), "Auto-hide each screen by itself", "Right-click a taskbar, then Auto-hide: only that one", crate::barcfg::flag(st, "bar_autohide_each", false), S_BAR_EACH);
            }
            let foot = c.cut_bottom(32.0, 8.0);
            let view = c;
            // Two columns of switches: the taskbar's own things, the widgets.
            let w = placed(st);
            let row_h = 40.0;
            let n_items = ITEMS.len().div_ceil(2) as f32;
            let content = 22.0 + n_items * row_h + 8.0 + 22.0 + (w.len().div_ceil(2).max(1)) as f32 * row_h;
            *scroll.1 = (content - view.h).max(0.0);
            *scroll.0 = scroll.0.clamp(0.0, *scroll.1);
            let hits_from = ui.hits.len();
            ui.push_clip(Rect::new(view.x - 4.0, view.y, view.w + 8.0, view.h));
            let mut y = Rect::new(view.x, view.y - *scroll.0, view.w - 10.0, content);
            let cell = |ui: &mut Ui, r: Rect, icon: &str, name: &str, sel: bool, id: u32| {
                let sel = sel && on;
                let bg = if sel {
                    accent.with_a(0.13)
                } else if ui.hovered(r) {
                    col::BTN_HOVER
                } else {
                    col::BTN
                };
                ui.fill_rr(r, 11.0, bg);
                let mut i = r.inset_xy(12.0, 0.0);
                ui.icon(icon, i.cut_left(20.0, 10.0), 13.0, if sel { accent } else { col::FAINT });
                let s = i.cut_right(36.0, 8.0).centered(36.0, 20.0);
                switch(ui, s, sel, on);
                ui.text(name, i, 12.0, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
                if on {
                    ui.hit_tip(r, id, "");
                }
            };
            group(ui, &mut y, "From the taskbar");
            for (k, chunk) in ITEMS.chunks(2).enumerate() {
                for (j, (r, it)) in y.cut_top(row_h - 6.0, 6.0).columns(2, 6.0).into_iter().zip(chunk).enumerate() {
                    cell(ui, r, it.2, it.1, other_shows(st, it.0), S_BAR_OTHER + (k * 2 + j) as u32);
                }
            }
            y.cut_top(8.0, 0.0);
            group(ui, &mut y, "Widgets on the taskbar");
            if w.is_empty() {
                ui.text("None yet: pick some in Add widgets.", y.cut_top(row_h - 6.0, 6.0), 11.5, col::FAINT, Weight::Regular, Align::Left);
            }
            for (k, chunk) in w.chunks(2).enumerate() {
                for (j, (r, p)) in y.cut_top(row_h - 6.0, 6.0).columns(2, 6.0).into_iter().zip(chunk).enumerate() {
                    let (icon, name) = def(&p.id).map_or(("", ""), |d| (d.icon, d.name));
                    cell(ui, r, icon, name, other_shows(st, &format!("@{}", p.id)), S_BAR_OTHER + 20 + (k * 2 + j) as u32);
                }
            }
            ui.pop_clip();
            for h in ui.hits[hits_from..].iter_mut() {
                let (y0, y1) = (h.rect.y.max(view.y), h.rect.b().min(view.b()));
                h.rect = Rect::new(h.rect.x, y0, h.rect.w, (y1 - y0).max(0.0));
            }
            if *scroll.1 > 0.0 {
                let track = Rect::new(view.r() - 4.0, view.y, 3.0, view.h);
                let th = (view.h * view.h / content).max(24.0);
                let ty = track.y + (*scroll.0 / *scroll.1) * (track.h - th);
                ui.fill_rr(track, 1.5, col::TEXT.with_a(0.06));
                ui.fill_rr(Rect::new(track.x, ty, 3.0, th), 1.5, col::TEXT.with_a(0.3));
            }
            ui.text_wrap("The order and sizes are the main taskbar's (Layout). Start, hidden icons and the rest can be off on the main one and on here, or the other way round.", foot, 11.0, col::FAINT, Weight::Regular, Align::Left);
        }
        4 => {
            // Every widget there is, by kind: click to add.
            use crate::barcfg::{CATALOG, GROUPS};
            let g = GROUPS[group_sel as usize % GROUPS.len()];
            let row = c.cut_top(28.0, 12.0);
            for (k, (cell, name)) in row.columns(GROUPS.len(), 6.0).into_iter().zip(GROUPS).enumerate() {
                ui.chip(cell, name, S_BAR_WID_GROUP + k as u32, name == g, accent);
            }
            let placed = crate::barcfg::placed(st);
            let items: Vec<(usize, &crate::barcfg::Def)> = CATALOG.iter().enumerate().filter(|(_, d)| d.group == g).collect();
            for chunk in items.chunks(2) {
                let row = c.cut_top(46.0, 6.0);
                for (cell, (k, d)) in row.columns(2, 6.0).into_iter().zip(chunk.iter()) {
                    let missing = off.contains(&d.feature);
                    let count = placed.iter().filter(|p| p.id == d.id).count();
                    let hov = ui.hovered(cell);
                    ui.fill_rr(cell, 11.0, if hov && !missing { col::BTN_HOVER } else { col::BTN });
                    let mut inner = cell.inset_xy(12.0, 0.0);
                    ui.icon(d.icon, inner.cut_left(20.0, 10.0), 14.0, if missing { col::FAINT } else { accent });
                    let sizes: String = d.sizes.iter().map(|s| s.letter()).collect::<Vec<_>>().join(" ");
                    let tag = inner.cut_right(if count > 0 { 64.0 } else { 52.0 }, 6.0);
                    if count > 0 {
                        ui.text("\u{2713} added", Rect::new(tag.x, tag.cy() - 15.0, tag.w, 15.0), 10.0, col::GREEN, Weight::Semi, Align::Right);
                    } else if !missing {
                        ui.icon("\u{E710}", Rect::new(tag.r() - 16.0, tag.cy() - 16.0, 16.0, 16.0), 10.0, col::DIM);
                    }
                    ui.text(&sizes, Rect::new(tag.x, tag.cy() + 1.0, tag.w, 14.0), 10.0, col::FAINT, Weight::Semi, Align::Right);
                    let sub = if missing { "Not in this version of Nookly".to_string() } else { d.about.to_string() };
                    ui.text(d.name, Rect::new(inner.x, inner.cy() - 16.0, inner.w, 17.0), 12.5, if missing { col::DIM } else { col::TEXT }, Weight::Semi, Align::Left);
                    ui.text(&sub, Rect::new(inner.x, inner.cy() + 1.0, inner.w, 14.0), 10.5, if missing { col::RED.with_a(0.8) } else { col::DIM }, Weight::Regular, Align::Left);
                    fit(ui, tight, d.about, 10.5, Weight::Regular, inner.w);
                    ui.hit_tip(cell, S_BAR_WID_ADD + *k as u32, "");
                }
            }
            c.cut_top(4.0, 0.0);
            ui.text_wrap("Widgets are the taskbar's. The notch has panels (its tabs), live activities (a song, a timer, while they happen) and status (small values on its sides).", c.cut_top(36.0, 0.0), 11.0, col::FAINT, Weight::Regular, Align::Left);
        }
        2 => {
            group(ui, &mut c, "Hovering an open app shows");
            let list = st.extra.get("bar_hover_view").is_some_and(|v| v == "list");
            for (i, (cell, name)) in c.cut_top(30.0, 14.0).columns(2, 8.0).into_iter().zip(["Previews of its windows", "A list of its windows"]).enumerate() {
                ui.chip(cell, name, S_BAR_VIEW + i as u32, list == (i == 1), accent);
            }
            group(ui, &mut c, "Most apps shown  \u{00B7}  the rest go in a \u{22EF} tile");
            let max: usize = st.extra.get("bar_max_apps").and_then(|v| v.parse().ok()).unwrap_or(0);
            let mut row = c.cut_top(30.0, 14.0);
            ui.chip(row.cut_left(110.0, 12.0), "Fit", S_BAR_MAX, max == 0, accent);
            // Or a number of your own: - n +
            let minus = row.cut_left(30.0, 6.0).centered(30.0, 30.0);
            let val = row.cut_left(70.0, 6.0);
            let plus = row.cut_left(30.0, 0.0).centered(30.0, 30.0);
            ui.icon_btn(minus, "\u{E738}", S_BAR_MAX + 1, 11.0, col::TEXT, Some(col::BTN), "");
            ui.fill_rr(val, 15.0, if max > 0 { accent.with_a(0.16) } else { col::TEXT.with_a(0.05) });
            let shown = if max > 0 { max.to_string() } else { BAR_MAX_START.to_string() };
            ui.text(&shown, val, 13.0, if max > 0 { accent } else { col::FAINT }, Weight::Semi, Align::Center);
            ui.hit_tip(val, S_BAR_MAX + 3, "");
            ui.icon_btn(plus, glyph::ADD, S_BAR_MAX + 2, 11.0, col::TEXT, Some(col::BTN), "");
            group(ui, &mut c, "The \u{22EF} tile looks like");
            let stack = st.extra.get("bar_overflow").is_some_and(|v| v == "stack");
            for (i, (cell, name)) in c.cut_top(30.0, 18.0).columns(2, 8.0).into_iter().zip(["Three dots", "Its apps' icons, stacked"]).enumerate() {
                ui.chip(cell, name, S_BAR_MORE + i as u32, stack == (i == 1), accent);
            }
            group(ui, &mut c, "Collections");
            ui.text_wrap(
                "Drag an app between others to move it (into and out of the \u{22EF} tile too), or onto another to put them in a collection; drag more apps onto it to add them. Collections sit after your apps; hover one to see its apps. Right-click a collection to undo it, or an app in it to take it out.",
                c.cut_top(80.0, 0.0),
                11.5,
                col::DIM,
                Weight::Regular,
                Align::Left,
            );
        }
        _ => {
            use crate::barcfg::{Row, Thing};
            let (l, rows, pins) = bar_rows(st);
            let split = crate::barcfg::split_apps(st);
            let known = if split { crate::barcfg::read_pins() } else { Vec::new() };
            let entries = &l.items;
            let crate::barcfg::Shape { style, side, .. } = crate::barcfg::shape(st);
            let is = crate::barcfg::align(st, style);
            let mut row = c.cut_top(28.0, 8.0);
            let name = row.cut_left(96.0, 8.0);
            let label = format!("{} sits", style.name());
            ui.text(&label, name, 12.5, col::TEXT, Weight::Semi, Align::Left);
            let last = row.cut_right(94.0, 5.0);
            for (i, (cell, a)) in row.columns(4, 5.0).into_iter().chain([last]).zip(crate::barcfg::Align::ALL).enumerate() {
                let name = a.name_on(side);
                ui.chip(cell, name, S_SEC_ALIGN + i as u32, a == is, accent);
                fit(ui, tight, name, 11.5, Weight::Semi, cell.w - 8.0);
            }
            let mut row = c.cut_top(28.0, 8.0);
            ui.button(row.cut_right(78.0, 6.0), "Reset", S_SEC_RESET);
            ui.button(row.cut_right(118.0, 12.0), "Add a section", S_SEC_ADD);
            if style != crate::barcfg::Style::Islands {
                let sw = row.cut_left(36.0, 10.0).centered(36.0, 20.0);
                switch(ui, sw, crate::barcfg::divider(st), true);
                ui.hit_tip(sw.inset(-4.0), S_SEC_LINE, "");
                ui.text("A thin line between sections", row, 12.0, col::TEXT, Weight::Regular, Align::Left);
            } else {
                ui.text("Each section is an island", row, 12.0, col::DIM, Weight::Regular, Align::Left);
            }
            let mut row = c.cut_top(24.0, 8.0);
            let sw = row.cut_left(36.0, 10.0).centered(36.0, 20.0);
            switch(ui, sw, split, true);
            ui.hit_tip(sw.inset(-4.0), S_SEC_SPLIT, "");
            ui.text("Split apps between sections", row, 12.0, col::TEXT, Weight::Regular, Align::Left);
            let dragging = drag.filter(|d| d.0 == S_BAR_GRIP).map(|d| d.1);
            let foot = c.cut_bottom(30.0, 6.0);
            let view = c;
            // A row for each section, then its things.
            let row_h = |r: &Row| match r {
                Row::Section(_) => 34.0,
                Row::Thing(_) => 38.0,
                Row::Pin(_) => 32.0,
            };
            let content: f32 = rows.iter().map(row_h).sum();
            *scroll.1 = (content - view.h).max(0.0);
            if let Some(k) = list.show.filter(|k| *k < rows.len()) {
                let top: f32 = rows[..k].iter().map(row_h).sum();
                *scroll.0 = scroll.0.clamp((top + row_h(&rows[k]) - view.h).max(0.0), top);
            }
            *scroll.0 = scroll.0.clamp(0.0, *scroll.1);
            *list.view = view;
            // A section's start is dragged with all that's in it.
            let whole = dragging.and_then(|k| rows.get(k)).and_then(|r| if let Row::Section(s) = r { Some(*s) } else { None });
            let hits_from = ui.hits.len();
            ui.push_clip(Rect::new(view.x - 4.0, view.y, view.w + 8.0, view.h));
            let mut y = view.y - *scroll.0;
            let mut widget_pos = 0usize;
            let mut ghost: Option<usize> = None;
            let mut sec_now = 0;
            for (k, row) in rows.iter().copied().enumerate() {
                let h = row_h(&row);
                let r = Rect::new(view.x, y, view.w - 10.0, h - 4.0);
                y += h;
                list.rows.push(r);
                if let Row::Section(s) = row {
                    sec_now = s;
                }
                match (whole, row) {
                    // Sections change places with sections.
                    (Some(_), Row::Section(s)) => {
                        cells.push(r);
                        slots.push(s);
                    }
                    (Some(_), _) => {
                        if let Some(c) = cells.last_mut() {
                            c.h = r.b() - c.y;
                        }
                    }
                    // (The first section starts the bar: no thing goes
                    // before it.)
                    _ if k > 0 => {
                        cells.push(r);
                        slots.push(k);
                    }
                    _ => {}
                }
                let wpos = match row {
                    Row::Thing(i) if matches!(entries[i].thing, Thing::Widget(..)) => {
                        widget_pos += 1;
                        Some(widget_pos - 1)
                    }
                    _ => None,
                };
                if dragging == Some(k) {
                    ui.stroke_rr(r.inset(0.5), 10.5, col::TEXT.with_a(0.18), 1.0);
                    ghost = Some(k);
                    continue;
                }
                if whole == Some(sec_now) {
                    ui.stroke_rr(r.inset(0.5), 10.5, col::TEXT.with_a(0.10), 1.0);
                    continue;
                }
                match row {
                    Row::Section(s) => {
                        let empty = !entries.iter().any(|e| e.sec == s);
                        section_row(ui, r, &l.secs[s], s, k, empty, list.rename.as_mut().filter(|n| n.sec == s), accent);
                    }
                    Row::Thing(i) => layout_row(ui, r, &entries[i], k, wpos, split.then_some(&known[..]), dragging.is_none(), accent),
                    Row::Pin(i) => {
                        let r = Rect::new(r.x + 24.0, r.y, r.w - 24.0, r.h);
                        let over = dragging.is_none() && ui.hovered(r);
                        ui.fill_rr(r, 9.0, col::TEXT.with_a(if over { 0.06 } else { 0.025 }));
                        let mut row = r.inset_xy(6.0, 0.0);
                        grip(ui, row.cut_left(18.0, 6.0), S_BAR_GRIP + k as u32, false);
                        ui.text(&pins[i].name, row, 12.0, col::TEXT, Weight::Regular, Align::Left);
                    }
                }
                if list.at == Some(k) {
                    ui.stroke_rr(r.inset(0.75), 10.5, accent, 1.5);
                }
            }
            ui.pop_clip();
            // Hits of rows only partly in sight: just the part that shows.
            for h in ui.hits[hits_from..].iter_mut() {
                let (y0, y1) = (h.rect.y.max(view.y), h.rect.b().min(view.b()));
                h.rect = Rect::new(h.rect.x, y0, h.rect.w, (y1 - y0).max(0.0));
            }
            if *scroll.1 > 0.0 {
                let track = Rect::new(view.r() - 4.0, view.y, 3.0, view.h);
                let th = (view.h * view.h / content).max(24.0);
                let ty = track.y + (*scroll.0 / *scroll.1) * (track.h - th);
                ui.fill_rr(track, 1.5, col::TEXT.with_a(0.06));
                ui.fill_rr(Rect::new(track.x, ty, 3.0, th), 1.5, col::TEXT.with_a(0.3));
            }
            if let Some(k) = ghost {
                let cells_now = cells.clone();
                let from = slots.iter().position(|s| *s == whole.unwrap_or(k)).unwrap_or(0);
                let (icon, name) = match rows[k] {
                    Row::Thing(i) => thing_label(&entries[i].thing, &known),
                    Row::Pin(i) => ("\u{ECAA}", pins[i].name.clone()),
                    Row::Section(s) => {
                        let n = entries.iter().filter(|e| e.sec == s).count();
                        ("\u{E8FD}", format!("{}  \u{00B7}  {n} {}", l.secs[s].label(s), if n == 1 { "thing" } else { "things" }))
                    }
                };
                drag_ghost(ui, &cells_now, from, 34.0, accent, |ui, r| {
                    ui.fill_rr(r, 11.0, col::TEXT.with_a(0.12));
                    ui.stroke_rr(r.inset(0.5), 10.5, accent.with_a(0.6), 1.0);
                    let mut row = r.inset_xy(6.0, 0.0);
                    grip(ui, row.cut_left(18.0, 6.0), 0, true);
                    ui.icon(icon, row.cut_left(20.0, 10.0), 13.0, accent);
                    ui.text(&name, row, 12.5, col::TEXT, Weight::Semi, Align::Left);
                });
            }
            match note {
                Some(n) => ui.text_wrap(n, foot, 11.5, col::RED, Weight::Semi, Align::Left),
                None if split && known.is_empty() => ui.text_wrap("Your pinned apps show here while the taskbar is on. Then drag them by the six dots to any section.", foot, 11.0, col::FAINT, Weight::Regular, Align::Left),
                None if style == crate::barcfg::Style::Islands => ui.text_wrap("Drag by the six dots, or drag an island on the taskbar by an empty part of it. Click a section's name to rename it. Keyboard: the arrows, and Alt with them to move.", foot, 11.0, col::FAINT, Weight::Regular, Align::Left),
                None => ui.text_wrap("Drag by the six dots: a section takes everything in it along. Click its name to rename it. With the keyboard: the arrows, and Alt with them to move.", foot, 11.0, col::FAINT, Weight::Regular, Align::Left),
            }
        }
    }
}

/// A thing's symbol and name in Settings (`pins`: the pinned apps).
fn thing_label(t: &crate::barcfg::Thing, pins: &[crate::barcfg::Pin]) -> (&'static str, String) {
    let of = |x: Option<(&'static str, &'static str)>| x.map_or(("", String::new()), |x| (x.0, x.1.to_string()));
    match t {
        crate::barcfg::Thing::Item(k) => of(crate::barcfg::ITEMS.iter().find(|i| i.0 == *k).map(|i| (i.2, i.1))),
        crate::barcfg::Thing::Widget(id, _) => of(crate::barcfg::def(id).map(|d| (d.icon, d.name))),
        // (Not pinned any more: as much of its key as says something.)
        crate::barcfg::Thing::App(k) => ("\u{ECAA}", pins.iter().find(|p| p.key == *k).map_or_else(|| k.rsplit('\\').next().unwrap_or(k).to_string(), |p| p.name.clone())),
    }
}

/// A section's start in Settings > Taskbar > Sections: its name, its widest width,
/// what it does with more than fits, and taking its break away.
fn section_row(ui: &mut Ui, r: Rect, s: &crate::barcfg::Section, sec: usize, row: usize, empty: bool, rename: Option<&mut Rename>, accent: Color) {
    use crate::barcfg::Fit;
    let id = sec as u32;
    let mut c = r.inset_xy(6.0, 0.0);
    grip(ui, c.cut_left(18.0, 6.0), S_BAR_GRIP + row as u32, false);
    let x = c.cut_right(26.0, 8.0).centered(26.0, 26.0);
    if sec > 0 {
        ui.icon_btn(x, "\u{E711}", S_SEC_JOIN + id, 10.0, col::DIM, Some(col::BTN), "");
    }
    let fits = c.cut_right(2.0 * 52.0 + 2.0, 12.0);
    for (i, (cell, (f, name))) in fits.columns(2, 2.0).into_iter().zip([(Fit::Scroll, "Scroll"), (Fit::Shrink, "Shrink")]).enumerate() {
        let cell = cell.centered(cell.w, 22.0);
        small_chip(ui, cell, name, s.fit == f, S_SEC_FIT + id * 2 + i as u32, accent);
    }
    let more = c.cut_right(22.0, 2.0).centered(22.0, 22.0);
    let val = c.cut_right(58.0, 2.0);
    let less = c.cut_right(22.0, 6.0).centered(22.0, 22.0);
    ui.icon_btn(less, "\u{E738}", S_SEC_LESS + id, 9.0, col::DIM, Some(col::BTN), "");
    ui.icon_btn(more, glyph::ADD, S_SEC_MORE + id, 9.0, col::DIM, Some(col::BTN), "");
    let width = s.max.map_or("Auto".to_string(), |w| w.to_string());
    small_chip(ui, val.centered(val.w, 22.0), &width, s.max.is_some(), S_SEC_AUTO + id, accent);
    ui.text("Widest", c.cut_right(44.0, 6.0), 10.5, col::FAINT, Weight::Regular, Align::Right);
    let c = c.inset_xy(0.0, 3.0);
    if let Some(n) = rename {
        name_field(ui, c, n, id, accent);
        return;
    }
    let over = ui.hovered(c);
    let mut t = c;
    if over {
        ui.fill_rr(Rect::new(c.x - 6.0, c.y, c.w + 6.0, c.h), 8.0, col::TEXT.with_a(0.06));
        ui.icon("\u{E70F}", t.cut_right(20.0, 2.0), 10.0, col::DIM);
    }
    let name = format!("{}{}", s.label(sec), if empty { "  \u{00B7}  empty" } else { "" });
    ui.text(&name, t, 12.0, if over || !s.name.is_empty() { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
    ui.hit_tip(c, S_SEC_NAME + id, "");
}

/// The box a section's name is typed in.
fn name_field(ui: &mut Ui, r: Rect, n: &mut Rename, id: u32, accent: Color) {
    let r = Rect::new(r.x - 6.0, r.y, r.w + 6.0, r.h);
    ui.fill_rr(r, 8.0, col::TEXT.with_a(0.08));
    ui.stroke_rr(r.inset(0.5), 7.5, accent.with_a(0.8), 1.0);
    ui.hit_tip(r, S_SEC_NAME + id, "");
    let t = r.inset_xy(6.0, 0.0);
    let width = |ui: &mut Ui, to: usize| ui.measure(&n.text[..to], 12.0, Weight::Semi);
    let shift = |x: f32| (x - (t.w - 3.0)).max(0.0);
    if let Some(x) = n.click.take() {
        let off = shift(if n.all { 0.0 } else { width(ui, n.at) });
        let ends: Vec<usize> = n.text.char_indices().map(|c| c.0).chain([n.text.len()]).collect();
        let near = ends.into_iter().map(|e| ((t.x + width(ui, e) - off - x).abs(), e)).min_by(|a, b| a.0.total_cmp(&b.0));
        (n.at, n.all) = (near.map_or(0, |e| e.1), false);
    }
    let caret = if n.all { 0.0 } else { width(ui, n.at) };
    let w = width(ui, n.text.len());
    let x = t.x - shift(caret);
    ui.push_clip(t.inset(-1.0));
    if n.all {
        ui.fill_rr(Rect::new(x - 1.0, r.y + 4.0, w + 2.0, r.h - 8.0), 3.0, accent.with_a(0.35));
    }
    ui.text(&n.text, Rect::new(x, t.y, w + 40.0, t.h), 12.0, col::TEXT, Weight::Semi, Align::Left);
    if !n.all {
        ui.line(x + caret + 0.5, t.cy() - 7.0, x + caret + 0.5, t.cy() + 7.0, accent, 1.5);
    }
    ui.pop_clip();
    n.caret = (x + caret, t.y);
}

fn small_chip(ui: &mut Ui, r: Rect, label: &str, sel: bool, id: u32, accent: Color) {
    let bg = if sel { accent.with_a(0.28) } else if ui.hovered(r) { col::BTN_HOVER } else { col::BTN };
    ui.fill_rr(r, 7.0, bg);
    ui.text(label, r, 10.0, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Center);
    ui.hit_tip(r, id, "");
}

/// A thing's row there: the grip, what it is, and its controls (sizes for a
/// widget, on/off or take off). `split`: the pinned apps, while they can go
/// to any section.
fn layout_row(ui: &mut Ui, r: Rect, e: &crate::barcfg::Entry, k: usize, wpos: Option<usize>, split: Option<&[crate::barcfg::Pin]>, hoverable: bool, accent: Color) {
    use crate::barcfg::{Size, Thing};
    let hov = hoverable && ui.hovered(r);
    ui.fill_rr(r, 11.0, col::TEXT.with_a(if hov { 0.075 } else { 0.045 }));
    let mut row = r.inset_xy(6.0, 0.0);
    grip(ui, row.cut_left(18.0, 6.0), S_BAR_GRIP + k as u32, false);
    let (icon, mut name) = thing_label(&e.thing, split.unwrap_or(&[]));
    if split.is_some() && e.thing == Thing::Item("apps") {
        name = "Other apps".into();
    }
    ui.icon(icon, row.cut_left(20.0, 10.0), 13.0, if e.on { accent } else { col::FAINT });
    // On / off (items) or take off (widgets).
    match (&e.thing, wpos) {
        (Thing::Widget(..), Some(p)) => {
            let rm = row.cut_right(26.0, 8.0).centered(26.0, 26.0);
            ui.icon_btn(rm, "\u{E711}", S_BAR_WID_SHOW + p as u32, 10.0, col::DIM, Some(col::BTN), "");
        }
        (Thing::Item("apps"), _) => {
            ui.text("Always on", row.cut_right(60.0, 8.0), 10.5, col::FAINT, Weight::Regular, Align::Right);
        }
        (Thing::App(_), _) => {
            let back = row.cut_right(26.0, 8.0).centered(26.0, 26.0);
            ui.icon_btn(back, "\u{E711}", S_APP_BACK + k as u32, 10.0, col::DIM, Some(col::BTN), "");
        }
        (Thing::Item(key), _) => {
            let sw = row.cut_right(36.0, 8.0).centered(36.0, 20.0);
            switch(ui, sw, e.on, true);
            if let Some(idx) = crate::barcfg::ITEMS.iter().position(|x| x.0 == *key) {
                ui.hit_tip(sw.inset(-4.0), S_BAR_SHOW + idx as u32, "");
            }
        }
        _ => {}
    }
    // A widget's sizes.
    if let (Thing::Widget(id, size), Some(p)) = (&e.thing, wpos) {
        let d = crate::barcfg::def(id);
        let chips = row.cut_right(4.0 * 22.0 + 3.0 * 2.0, 10.0);
        for (s, (cell, sz)) in chips.columns(4, 2.0).into_iter().zip(Size::ALL).enumerate() {
            let cell = cell.centered(22.0, 22.0);
            if d.is_some_and(|d| d.sizes.contains(&sz)) {
                let sel = *size == sz;
                let bg = if sel { accent.with_a(0.28) } else if ui.hovered(cell) { col::BTN_HOVER } else { col::BTN };
                ui.fill_rr(cell, 7.0, bg);
                ui.text(sz.letter(), cell, 10.0, if sel { col::TEXT } else { col::DIM }, Weight::Semi, Align::Center);
                ui.hit_tip(cell, S_BAR_WID_SIZE + p as u32 * 4 + s as u32, "");
            } else {
                ui.text(sz.letter(), cell, 10.0, col::FAINT.with_a(0.4), Weight::Regular, Align::Center);
            }
        }
    }
    let sub = match &e.thing {
        Thing::Widget(id, size) => format!("{} widget  \u{00B7}  {}", size.name(), crate::barcfg::def(id).map_or("", |d| d.about)),
        Thing::App(key) if split.is_some_and(|p| p.iter().any(|p| p.key == *key)) => "Pinned app".into(),
        Thing::App(_) => "Not pinned now: when it's open, it's with the other apps".into(),
        Thing::Item("apps") if split.is_some() => "Pinned apps you haven't moved, and open ones that aren't pinned".into(),
        Thing::Item(_) => if e.on { "On the taskbar".into() } else { "Off".into() },
    };
    ui.text(&name, Rect::new(row.x, row.cy() - 15.0, row.w, 17.0), 12.5, if e.on { col::TEXT } else { col::DIM }, Weight::Semi, Align::Left);
    ui.text(&sub, Rect::new(row.x, row.cy() + 1.0, row.w, 14.0), 10.5, col::DIM, Weight::Regular, Align::Left);
}

/// What each Settings control does (shown at the bottom of the window).
pub(super) fn settings_tip(id: u32) -> &'static str {
    match id {
        S_CLOSE => "Close Settings (Esc)",
        S_MINIMIZE => "Minimize to the taskbar",
        i if (S_ORDER..S_ORDER + 64).contains(&i) => "Drag to change where this panel sits in the notch",
        S_ORDER_RESET => "Back to the original order",
        S_ALERT_VIEW => "Reminder sound, volume bar and Windows notifications",
        481 => "Off, small inside the closed notch, or a pop-up, for each kind of alert",
        S_TAB => "Everything about the notch",
        3 => "Nookly's own taskbar, in the notch's style (an optional add-on)",
        S_MASTER => "Turn the whole notch on or off. Off: it hides and none of its features run",
        S_MASTER_TASKBAR => "Use Nookly's taskbar instead of Windows' own (off: Windows' taskbar comes back)",
        S_BAR_GET => "Download the taskbar add-on (under 1 MB) and install it on this PC",
        S_BAR_REMOVE => "Turn the taskbar off and delete the add-on from this PC",
        S_TAB_AMBIENCE => "Snow, rain, petals, leaves or sand on your desktop (an optional add-on)",
        S_MASTER_AMBIENCE => "Show the Ambience effect on your desktop, or not",
        S_AMB_GET => "Download the Ambience add-on and install it on this PC",
        S_AMB_REMOVE => "Turn Ambience off and delete the add-on from this PC",
        i if (S_AMB_FX..S_AMB_FX + AMB_FX.len() as u32).contains(&i) => "Let this fall on your desktop, or not (pick as many as you like)",
        i if (S_AMB_AMOUNT..S_AMB_AMOUNT + 3).contains(&i) => "How much falls at once",
        i if (S_AMB_WIND..S_AMB_WIND + AMB_WIND.len() as u32).contains(&i) => "Which way the wind blows (stormy: strong gusts that turn about)",
        S_AMB_SETTLE => "Things land on your windows' top edges and stay a while (off: they fall past)",
        S_AMB_AROUND => "Draw only over the desktop, never across your windows (off: some of it falls in front of them)",
        S_AMB_POINTER => "Moving your pointer stirs it, a click sends a gust, moving along an edge pushes the snow there (your clicks still reach your apps)",
        S_AMB_FULLSCREEN => "Stop while a game, video or presentation fills the screen",
        S_AMB_BATTERY => "Stop while this PC runs on battery",
        i if (S_AMB_FPS..S_AMB_FPS + 2).contains(&i) => "Frames a second: 30 uses less power, 60 is smoother",
        S_BAR_AUTOHIDE => "Slide the taskbar away; touch its edge of the screen to bring it back",
        S_BAR_HOVER => "Off: lists and pop-ups open only when you click",
        S_BAR_SOLID => "One bar along the whole edge while a window is maximized; your sections stay where they are",
        S_BAR_WHEEL => "Turn the wheel over an app to change only its volume (where the apps scroll, hold Ctrl)",
        S_BAR_DESKTOP => "A small button in the corner of the screen that shows the desktop",
        S_BAR_EACH => "Off: auto-hide is the same on every screen",
        S_BAR_SCREENS => "A taskbar on every screen, or only on the main one",
        i if (S_BAR_OTHER..S_BAR_OTHER + 100).contains(&i) => "Show it on your other screens' taskbars, or not",
        S_BAR_FOLLOW => "Use the same theme as the notch",
        S_BAR_WALL => "Colour the taskbar after your wallpaper. The picture stays on this PC",
        S_BAR_STYLE => "Grown out of the screen's edge, like the notch",
        i if i == S_BAR_STYLE + 1 => "A few rounded islands: Start, your apps, widgets, the right end. Clicks between them reach what's behind",
        i if i == S_BAR_STYLE + 2 => "One rounded bar, a little off the edge",
        i if i == S_BAR_STYLE + 3 => "Along the whole edge, like Windows' own",
        i if i == S_BAR_STYLE + 4 => "No background: just your apps and widgets on the desktop",
        i if (S_BAR_OPTION..S_BAR_OPTION + 10).contains(&i) => "Which edge of the screen the taskbar has",
        i if (S_BAR_OPTION + 10..S_BAR_OPTION + 20).contains(&i) => "How tall the taskbar is",
        i if (S_BAR_OPTION + 20..S_BAR_OPTION + 30).contains(&i) => "How round its corners are",
        i if (S_BAR_OPTION + 30..S_BAR_OPTION + 40).contains(&i) => "How far it floats from the edge",
        i if (S_BAR_OPTION + 40..S_BAR_OPTION + 50).contains(&i) => "How solid its background is",
        i if (S_BAR_THEME..S_BAR_THEME + 10).contains(&i) => "Use this theme for the taskbar",
        S_BAR_CUSTOM => "The taskbar's own colours: pick a background and a text colour",
        S_BAR_CFIX => "Make the text readable on this background",
        i if (S_SEC_ALIGN..S_SEC_ALIGN + 5).contains(&i) => match i - S_SEC_ALIGN {
            0 => "All sections at the start. Each style remembers its own",
            1 => "All sections in the middle. Each style remembers its own",
            2 => "All sections at the end. Each style remembers its own",
            3 => "The first at one end, the last at the other, the rest spread between",
            _ => "In the middle, with the last section at the far end",
        },
        S_SEC_SPLIT => "Put pinned apps in any section, one by one (off: all your apps stay in one place)",
        i if (S_APP_BACK..S_APP_BACK + 256).contains(&i) => "Put it back with the other apps (it stays pinned)",
        S_SEC_LINE => "Show where each section starts, or just leave a gap",
        S_SEC_ADD => "An empty section at the end: drag things into it, or drag its start up",
        S_SEC_RESET => "The sections it comes with, in their usual places (your widgets stay)",
        i if (S_SEC_LESS..S_SEC_LESS + 8).contains(&i) => "Let this section get less wide",
        i if (S_SEC_MORE..S_SEC_MORE + 8).contains(&i) => "Let this section get wider",
        i if (S_SEC_AUTO..S_SEC_AUTO + 8).contains(&i) => "Auto: as wide as what's in it. Or a widest width of your own",
        i if (S_SEC_FIT..S_SEC_FIT + 16).contains(&i) && (i - S_SEC_FIT) % 2 == 0 => "More than fits: scroll this section with the wheel",
        i if (S_SEC_FIT..S_SEC_FIT + 16).contains(&i) => "More than fits: smaller widgets, and the last apps under one tile",
        i if (S_SEC_JOIN..S_SEC_JOIN + 8).contains(&i) => "Join it with the section before (nothing leaves the taskbar)",
        i if (S_SEC_NAME..S_SEC_NAME + 8).contains(&i) => "Click to rename it. Enter keeps the name, Esc doesn't",
        i if (S_BAR_SIZE..S_BAR_SIZE + 3).contains(&i) => "Make the taskbar a little smaller or larger",
        i if (S_BAR_SHOW..S_BAR_SHOW + 8).contains(&i) => "Show or hide it in the taskbar",
        S_BAR_VIEW => "Hovering an open app shows live previews of its windows",
        i if (S_BAR_WID_SHOW..S_BAR_WID_SHOW + 50).contains(&i) => "Take it off the taskbar",
        i if (S_BAR_GRIP..S_BAR_GRIP + 256).contains(&i) => "Drag it where you like. A section takes everything in it along",
        i if (S_BAR_WID_SIZE..S_BAR_WID_SIZE + 256).contains(&i) => "Show it at this size (S Small, M Medium, L Large, W Wide)",
        i if (S_BAR_WID_ADD..S_BAR_WID_ADD + 100).contains(&i) => "Put it on the taskbar, or take it off (pick its size in Widgets)",
        i if (S_BAR_WID_GROUP..S_BAR_WID_GROUP + 4).contains(&i) => "Show this kind of widget",
        781 => "Hovering an open app lists its windows by title",
        S_BAR_MAX => "As many apps as fit on the screen",
        786 => "Fewer apps on the taskbar; the rest go in the \u{22EF} tile",
        787 => "More apps on the taskbar",
        788 => "At most this many apps on the taskbar; the rest go in the \u{22EF} tile",
        S_BAR_MORE => "The tile for the apps that don't fit shows three dots",
        796 => "The tile for the apps that don't fit shows their icons, stacked",
        S_TURN_ON_WIDGETS => "Switch Live & status on",
        S_GOTO_MASCOT => "Settings > Mascot > On the taskbar",
        S_TOUR => "Show the welcome tour again",
        i if (S_THEME..S_THEME + 10).contains(&i) => "Use this theme for the notch and every panel",
        S_SECONDS => "Show seconds on the clock (the notch gets a little wider)",
        S_STYLE => "Clock, music and mascot in a notch",
        11 => "Like Full, but narrower; the open panel is smaller too",
        12 => "A smaller notch",
        13 => "Just a thin bar until you hover",
        14 => "Invisible until you hover the edge",
        15 => "A rounded pill, a little away from the edge; opens as a rounded panel",
        16 => "The clock, and an island beside it for each thing that runs",
        17 => "Only the text while it's closed; opens as a normal panel",
        i if (S_NOTCH_OPTION..S_NOTCH_OPTION + 10).contains(&i) => "How far the notch floats from the edge of the screen",
        i if (S_NOTCH_OPTION + 10..S_NOTCH_OPTION + 20).contains(&i) => "How round the notch and its open panel are",
        i if (S_NOTCH_OPTION + 20..S_NOTCH_OPTION + 30).contains(&i) => "The space between two islands",
        i if (S_NOTCH_OPTION + 30..S_NOTCH_OPTION + 40).contains(&i) => "More than this wait behind a small +N: rest on it to see them",
        S_NOTCH_MATCH => "Look like the taskbar: its theme, corners, distance and background",
        i if (S_EDGE..S_EDGE + 4).contains(&i) => "Put the notch on this screen edge",
        S_CENTER => "Move it back to the middle of the edge",
        S_MASCOT => "Show the clock instead of a mascot",
        i if (S_MASCOT + 1..S_MASCOT + 20).contains(&i) => "Use this mascot when the notch is idle",
        S_MASCOT_ALWAYS => "Keep the mascot out all the time (Full style)",
        S_TASKBAR_PET => "Move the mascot to the taskbar corner; the notch hides and its panel opens above the mascot",
        i if (S_MASCOT_POS..S_MASCOT_POS + 3).contains(&i) => "Where the mascot sits in the notch",
        i if (S_SOUND..S_SOUND + 10).contains(&i) => "Use this sound for reminders (plays it once)",
        S_STARTUP => "Start Nookly when you sign in to Windows",
        S_VOLUME => "Show a bar when you change the volume",
        S_UPDATE_AUTO => "Look for new versions twice a day",
        S_UPDATES => "Look for a new version now, or install the one that's waiting",
        S_DATA => "Open the folder where your data is kept",
        S_GITHUB => "Source code, releases and issues",
        S_POLICY => "What Nookly keeps and reads",
        S_QUIT => "Close Nookly (start it again from the Start menu)",
        S_NOTIF_ON => "Show other apps' Windows notifications in the notch",
        S_NOTIF_TEXT => "Off: only the app name shows",
        S_NOTIF_BANNERS => "Windows' own notification settings",
        S_NOTIF_UNMUTE => "Show the apps you muted again",
        S_PRIVACY => "A dot while an app uses the mic or camera",
        S_CLIP_ON => "Keep a history of what you copy",
        S_COPY_TOAST => "A small toast shows what you just copied (nothing is kept)",
        S_CLOCK12 => "4:20 PM instead of 16:20",
        S_MAKE_ROOM => "Over a window under it the notch slims to a thin bar you can click through, so browser tabs stay reachable",
        S_CLIP_MODE => "Record copied text only",
        71 => "Record copied text and files",
        72 => "Record text, files and pictures",
        i if (S_FEATURE..S_FEATURE + crate::features::FEATURES.len() as u32).contains(&i) => crate::features::FEATURES[(i - S_FEATURE) as usize].what,
        i if (S_PRESET..S_PRESET + crate::features::PRESETS.len() as u32).contains(&i) => crate::features::PRESETS[(i - S_PRESET) as usize].1,
        i if (S_HOTKEY..S_HOTKEY + 5).contains(&i) => "Click, then press the keys (Backspace removes it, Esc cancels)",
        S_CUSTOM => "Your own theme: pick a background and a text colour",
        i if (S_CBG..S_CBG + 8).contains(&i) => "Background colour",
        i if (S_CTEXT..S_CTEXT + 8).contains(&i) => "Text colour",
        S_CFIX => "Pick a text colour that's easy to read",
        S_GLOW => "The song's colour around the closed notch while music plays",
        S_TAB_HOVER => "Off: click an icon to open its panel (Mirror always takes a click: it turns on the camera)",
        S_MOTION => "No springy animations: the notch and panels change at once",
        i if (S_SIZE..S_SIZE + 3).contains(&i) => "Make the notch and panels smaller or larger",
        S_HIDEAPP_ADD => "The notch hides while this app is in front",
        i if (S_HIDEAPP..S_HIDEAPP + 10).contains(&i) => "Stop hiding for this app",
        i if (S_PROFILE..S_PROFILE + 3).contains(&i) => "Switch profile: its own features, notch sides and theme",
        S_PROFILE_AUTO => "Work on weekdays 9 to 5, Home otherwise",
        i if (S_MOUSE..S_MOUSE + 30).contains(&i) => "What this does on the closed notch",
        S_EXPORT => "Save your settings and data in one file, for another PC",
        S_IMPORT => "Load settings and data saved with Export",
        S_IMPORT_OK => "Replace this PC's settings and data with the file's, and restart",
        S_IMPORT_NO => "Keep everything as it is",
        i if (S_SECTION..S_SECTION + SECTIONS.len() as u32).contains(&i) => SECTIONS[(i - S_SECTION) as usize].2,
        i if (S_BAR_SECTION..S_BAR_SECTION + BAR_SECTIONS.len() as u32).contains(&i) => BAR_SECTIONS[(i - S_BAR_SECTION) as usize].2,
        _ => "",
    }
}

//! Right-click menus in the taskbar's own look: a bubble that grows out of
//! the bar, like every other pop-up. For an app, an app in a collection, a
//! collection, or the bar itself.
//!
//! It stays until you pick something, click anywhere else or press Esc (or,
//! in case none of that is heard, until it's been left alone for long). The
//! bar never takes the focus, so while a menu is open it listens for the
//! mouse buttons (raw input: told about them, never in their way) and takes
//! Esc, and the arrows and Enter while the mouse is on it; all of it ends
//! with the menu.

use nookly_core::gfx::*;
use nookly_core::shell;
use nookly_core::surfaces::{COMMAND_APP, COMMAND_AUTOHIDE, COMMAND_BREAK, COMMAND_JOIN, COMMAND_MSG, COMMAND_SECTIONS, COMMAND_SETTINGS};
use nookly_core::ui::Ui;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{Bar, Pop, apps, items, jump};

/// A menu row: + its index.
pub const ID: u32 = 9000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    New,
    Show,
    Admin,
    Location,
    Pin,
    TakeOut,
    Undo,
    Close,
    End,
    EndNow,
    Settings,
    TaskManager,
    Desktop,
    AutoHide,
    /// A new section from this place in the layout on.
    Break(usize),
    /// This section joins the one before it.
    Join(usize),
    Sections,
    /// Grips at the section breaks, to drag them.
    Breaks,
    /// Which section the app goes to, and one of them (None: with the other
    /// apps).
    Where,
    To(Option<usize>),
    /// One of the app's recent files or tasks.
    Jump(usize),
}

#[derive(Clone)]
pub struct Row {
    icon: &'static str,
    label: String,
    /// None: a line between groups, or (with a label) a heading.
    cmd: Option<Cmd>,
    /// A switch, on or off (a tick).
    on: Option<bool>,
}

fn row(icon: &'static str, label: &str, cmd: Cmd) -> Row {
    Row { icon, label: label.to_string(), cmd: Some(cmd), on: None }
}

fn line() -> Row {
    Row { icon: "", label: String::new(), cmd: None, on: None }
}

fn heading(label: &str) -> Row {
    Row { icon: "", label: label.to_string(), cmd: None, on: None }
}

#[derive(Clone)]
pub struct Menu {
    /// The app it's for (its icon and name on top).
    pub app: Option<apps::App>,
    /// Its collection, when it's for one, or for an app in one.
    group: Option<usize>,
    rows: Vec<Row>,
    /// The row the arrow keys are on.
    sel: Option<usize>,
    /// The app's recent files and tasks (once they're read).
    jump: Vec<jump::Entry>,
    /// The sections its app can go to, and whether it's there.
    to: Vec<(String, Option<usize>, bool)>,
}

const W: f32 = 228.0;
const PAD: f32 = 8.0;
const HEAD: f32 = 34.0;
const ROW: f32 = 32.0;
const LINE: f32 = 9.0;
/// A heading, and the width with files in it.
const TITLE: f32 = 24.0;
const WIDE: f32 = 290.0;

impl Row {
    fn height(&self) -> f32 {
        match self.cmd {
            Some(_) => ROW,
            None if self.label.is_empty() => LINE,
            None => TITLE,
        }
    }
}

impl Menu {
    pub fn for_app(app: apps::App, group: Option<usize>) -> Menu {
        // A permission prompt (or another window Nookly can't look into):
        // only to be shown.
        if app.launch.is_empty() {
            return Menu { app: Some(app), group: None, rows: vec![row("\u{E8A7}", "Show", Cmd::Show)], sel: None, jump: Vec::new(), to: Vec::new() };
        }
        let mut rows = vec![row("\u{E8A7}", if app.windows.is_empty() { "Open" } else { "New window" }, Cmd::New)];
        if apps::exe(&app).is_some() {
            rows.push(row("\u{E7EF}", "Run as administrator", Cmd::Admin));
            rows.push(row(glyph::FOLDER, "Open file location", Cmd::Location));
        }
        rows.push(if app.pinned { row("\u{E77A}", "Unpin from taskbar", Cmd::Pin) } else { row(glyph::PIN, "Pin to taskbar", Cmd::Pin) });
        if group.is_some() {
            rows.push(row(glyph::BACK, "Take out of collection", Cmd::TakeOut));
        }
        if !app.windows.is_empty() {
            rows.push(line());
            rows.push(row(glyph::CLOSE, if app.windows.len() > 1 { "Close all windows" } else { "Close window" }, Cmd::Close));
            if apps::can_end(&app) {
                rows.push(row("\u{E7E8}", "End task", Cmd::End));
            }
        }
        Menu { app: Some(app), group, rows, sel: None, jump: Vec::new(), to: Vec::new() }
    }

    /// The app's recent files and tasks come on top (the menu grows up: what
    /// it had stays where it was).
    pub fn add_jump(&mut self, list: Vec<jump::Entry>) {
        if list.is_empty() || !self.jump.is_empty() || self.rows.iter().any(|r| matches!(r.cmd, Some(Cmd::To(_)))) {
            return;
        }
        let mut rows = Vec::new();
        for recent in [true, false] {
            let mut first = true;
            for (i, e) in list.iter().enumerate().filter(|(_, e)| e.recent == recent) {
                if std::mem::take(&mut first) {
                    rows.push(heading(if recent { "Recent" } else { "Tasks" }));
                }
                let icon = match (recent, e.folder) {
                    (true, true) => glyph::FOLDER,
                    (true, false) => glyph::FILE,
                    _ => "\u{E8A7}",
                };
                rows.push(row(icon, &e.label, Cmd::Jump(i)));
            }
        }
        rows.push(line());
        if let Some(s) = self.sel.as_mut() {
            *s += rows.len();
        }
        rows.append(&mut self.rows);
        self.rows = rows;
        self.jump = list;
    }

    /// It can go to these sections.
    fn with_sections(mut self, to: Vec<(String, Option<usize>, bool)>) -> Menu {
        if let Some(k) = self.rows.iter().position(|r| r.cmd == Some(Cmd::Pin)).filter(|_| to.len() > 1) {
            self.rows.insert(k + 1, row("\u{E8FD}", "Move to section\u{2026}", Cmd::Where));
            self.to = to;
        }
        self
    }

    /// The sections, instead of what it had.
    fn show_sections(&mut self) {
        self.rows = std::iter::once(heading("Move to section"))
            .chain(self.to.iter().map(|(name, sec, here)| Row { on: Some(*here), ..row("\u{E8FD}", name, Cmd::To(*sec)) }))
            .collect();
        self.sel = None;
        self.jump.clear();
    }

    fn for_group(g: usize) -> Menu {
        Menu { app: None, group: Some(g), rows: vec![row("\u{E7A7}", "Undo collection", Cmd::Undo)], sel: None, jump: Vec::new(), to: Vec::new() }
    }

    /// `here`: the breaks there can be at the thing it was opened on;
    /// `before`: what the section before that thing's is called; `sections`:
    /// how many show.
    fn for_bar(autohide: bool, here: Breaks, before: &str, sections: usize) -> Menu {
        let mut hide = row("\u{E70D}", "Auto-hide", Cmd::AutoHide);
        hide.on = Some(autohide);
        let mut rows = Vec::new();
        if let Some(k) = here.before {
            rows.push(row("\u{E710}", "Start a section here", Cmd::Break(k)));
        }
        if let Some(k) = here.after {
            rows.push(row("\u{E710}", "Start a section after this", Cmd::Break(k)));
        }
        if let Some(k) = here.join {
            rows.push(row("\u{E711}", &format!("Join with {before}"), Cmd::Join(k)));
        }
        if sections > 1 {
            rows.push(row("\u{E76F}", "Move the section breaks", Cmd::Breaks));
        }
        rows.push(row("\u{E8FD}", "Sections\u{2026}", Cmd::Sections));
        rows.push(line());
        rows.extend([
            row(glyph::SETTINGS, "Taskbar settings", Cmd::Settings),
            row("\u{E9D9}", "Task Manager", Cmd::TaskManager),
            row("\u{E7F4}", "Show desktop", Cmd::Desktop),
            line(),
            hide,
        ]);
        Menu { app: None, group: None, rows, sel: None, jump: Vec::new(), to: Vec::new() }
    }

    pub fn size(&self) -> (f32, f32) {
        let rows: f32 = self.rows.iter().map(Row::height).sum();
        (if self.jump.is_empty() { W } else { WIDE }, PAD * 2.0 + if self.app.is_some() { HEAD } else { 0.0 } + rows)
    }

    /// The next row the arrows land on (they skip the lines, and go round).
    fn next(&self, down: bool) -> Option<usize> {
        let n = self.rows.len();
        let step = if down { 1 } else { n - 1 };
        let mut i = self.sel.unwrap_or(if down { n - 1 } else { 0 });
        for _ in 0..n {
            i = (i + step) % n;
            if self.rows[i].cmd.is_some() {
                return Some(i);
            }
        }
        None
    }
}

/// Where a break could go, or go away, at a thing on the bar.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Breaks {
    before: Option<usize>,
    after: Option<usize>,
    join: Option<usize>,
}

/// At the thing at `x` on the bar (or the nearest one), in the layout `v`.
fn breaks(v: &[(items::Item, usize)], it: items::Item, sections: usize) -> Breaks {
    use nookly_core::barcfg::MAX_SECTIONS;
    let Some(k) = v.iter().position(|e| e.0 == it) else { return Breaks::default() };
    let sec = v[k].1;
    let same = |j: usize| v.get(j).is_some_and(|e| e.1 == sec);
    let more = sections < MAX_SECTIONS;
    Breaks {
        before: (more && k > 0 && same(k - 1)).then_some(k),
        after: (more && same(k + 1)).then_some(k + 1),
        join: (sec > 0 && (k == 0 || !same(k - 1))).then_some(sec),
    }
}

/// The sections a pinned app can go to, while the apps are split: (what it's
/// called, which: None where the other apps are, it's there).
fn sections_for(bar: &Bar, a: &apps::App) -> Vec<(String, Option<usize>, bool)> {
    use nookly_core::barcfg::{Thing, sections, split_apps};
    if !a.pinned || !split_apps(&bar.settings) {
        return Vec::new();
    }
    let l = sections(&bar.settings);
    let of = |t: &Thing| l.items.iter().find(|e| e.thing == *t).map(|e| e.sec);
    let (others, own) = (of(&Thing::Item("apps")), of(&Thing::App(a.key.clone())));
    let here = own.or(others);
    l.secs.iter().enumerate().map(|(k, s)| (s.label(k), Some(k).filter(|k| Some(*k) != others), here == Some(k))).collect()
}

/// The menu for what's under the mouse (hit `id`; None: the bar itself).
pub fn open(bar: &mut Bar, id: Option<u32>, x: f32) {
    let m = match id {
        Some(i) if (items::GROUP..items::GROUP + 100).contains(&i) => Menu::for_group((i - items::GROUP) as usize),
        Some(i) if (items::POP_MEMBER..items::POP_MEMBER + 100).contains(&i) => match (items::grid_app(bar, i), bar.popup) {
            (Some(a), Some(Pop::Group(g, _))) => Menu::for_app(a, Some(g)),
            _ => return,
        },
        Some(i) if (items::APP..items::APP + 900).contains(&i) => match bar.apps.list.get((i - items::APP) as usize) {
            Some(a) => Menu::for_app(a.clone(), None).with_sections(sections_for(bar, a)),
            None => return,
        },
        Some(i) if (items::POP_APP..items::POP_APP + 1000).contains(&i) => match items::grid_app(bar, i) {
            Some(a) => {
                let to = sections_for(bar, &a);
                Menu::for_app(a, None).with_sections(to)
            }
            None => return,
        },
        // Inside a pop-up: nothing of its own.
        Some(0) | Some(items::FULL_VIEW) => return,
        // An app's windows: the app's menu.
        Some(i) if (items::POP_ROW..=items::POP_OPEN).contains(&i) => match bar.popup {
            Some(Pop::App(k, _)) => match bar.apps.list.get(k) {
                Some(a) => Menu::for_app(a.clone(), None),
                None => return,
            },
            _ => return,
        },
        Some(i) if (items::SUB_ROW..=items::SUB_OPEN).contains(&i) => match bar.sub_app.clone() {
            Some((a, _)) => Menu::for_app(a, None),
            None => return,
        },
        // A row of the menu itself.
        Some(i) if (ID..ID + 100).contains(&i) => return,
        _ => {
            let v: Vec<_> = items::entries(&bar.settings).into_iter().map(|(it, e)| (it, e.sec)).collect();
            let here = bar.thing_at(x).map(|it| bar.first_of(it)).map_or(Breaks::default(), |it| breaks(&v, it, bar.sections.list.len()));
            let before = here.join.map_or(String::new(), |k| bar.sections.list[k - 1].label(k - 1));
            Menu::for_bar(bar.autohide(), here, &before, bar.plan.as_ref().map_or(0, |p| p.secs.len()))
        }
    };
    // Over its tile, when it's a tile's.
    let tile = id.is_some_and(|i| i >= items::APP && !(items::WIDGET..items::WIDGET + 500).contains(&i));
    let x = id.filter(|_| tile).and_then(|i| bar.hits.iter().find(|h| h.id == i)).map_or(x, |h| h.rect.cx());
    if let Some(a) = m.app.as_ref().filter(|a| !a.launch.is_empty()) {
        jump::read(a, bar.hwnd);
    }
    bar.menu = Some(m);
    bar.set_pop(Some(Pop::Menu(x)));
}

pub fn draw(bar: &mut Bar, ui: &mut Ui, r: Rect) {
    let Some(m) = bar.menu.clone() else { return };
    let mut c = r.inset(PAD);
    if let Some(app) = &m.app {
        let mut head = c.cut_top(HEAD, 0.0).inset_xy(8.0, 0.0);
        head.h -= 4.0;
        items::app_icon(&mut bar.icons, ui, app, head.cut_left(18.0, 10.0).centered(18.0, 18.0), &mut bar.apps);
        let name = if app.name.is_empty() { "App" } else { app.name.as_str() };
        ui.text(name, head, 12.5, col::TEXT, Weight::Semi, Align::Left);
    }
    for (i, row) in m.rows.iter().enumerate() {
        let Some(cmd) = row.cmd else {
            let l = c.cut_top(row.height(), 0.0);
            if !row.label.is_empty() {
                ui.text(&row.label, l.inset_xy(8.0, 0.0), 10.5, col::FAINT, Weight::Semi, Align::Left);
                continue;
            }
            ui.fill_rr(Rect::new(l.x + 8.0, l.cy() - 0.5, l.w - 16.0, 1.0), 0.5, col::TEXT.with_a(0.10));
            continue;
        };
        let cell = c.cut_top(ROW, 0.0);
        let id = ID + i as u32;
        let hot = cmd == Cmd::EndNow;
        if ui.hovered(cell) || m.sel == Some(i) {
            let bg = if hot {
                col::RED.with_a(0.30)
            } else if bar.down == Some(id) {
                col::BTN_HOVER.with_a(0.24)
            } else {
                col::BTN_HOVER
            };
            ui.fill_rr(cell, 9.0, bg);
        } else if hot {
            ui.fill_rr(cell, 9.0, col::RED.with_a(0.18));
        }
        let mut inner = cell.inset_xy(8.0, 0.0);
        let ic = inner.cut_left(18.0, 10.0);
        ui.icon(row.icon, ic, 13.0, if hot { col::RED } else { col::DIM });
        if row.on == Some(true) {
            let t = inner.cut_right(16.0, 4.0);
            ui.icon(glyph::CHECK, t, 11.0, col::ACCENT);
        }
        ui.text(&row.label, inner, 12.0, if hot { col::RED } else { col::TEXT }, Weight::Regular, Align::Left);
        ui.hit(cell, id);
    }
}

fn pick(bar: &mut Bar, i: usize) {
    let Some(m) = bar.menu.clone() else { return };
    let Some(cmd) = m.rows.get(i).and_then(|r| r.cmd) else { return };
    // Ending an app loses what isn't saved: asked once more, in place.
    if cmd == Cmd::End {
        if let Some(menu) = bar.menu.as_mut() {
            menu.rows[i] = row("\u{E7BA}", "End it? Unsaved work is lost", Cmd::EndNow);
        }
        bar.dirty = true;
        return;
    }
    if cmd == Cmd::Where {
        if let (Some(menu), Some(Pop::Menu(x))) = (bar.menu.as_mut(), bar.popup) {
            menu.show_sections();
            bar.set_pop(Some(Pop::Menu(x)));
        }
        return;
    }
    bar.set_pop(None);
    let rescan = |bar: &mut Bar| {
        let st = bar.settings.clone();
        bar.apps.scan(&st);
        bar.dirty = true;
    };
    match (cmd, &m.app) {
        (Cmd::New, Some(a)) => apps::launch(&a.launch),
        (Cmd::Show, Some(a)) => {
            if let Some(&h) = a.windows.first() {
                apps::activate(h);
            }
        }
        (Cmd::Admin, Some(a)) => apps::launch_admin(a),
        (Cmd::Location, Some(a)) => apps::open_location(a),
        (Cmd::Pin, Some(a)) => {
            apps::set_pinned(a, !a.pinned);
            rescan(bar);
        }
        (Cmd::TakeOut, Some(a)) => {
            if let Some(g) = m.group {
                apps::group_remove(g, &a.key);
                rescan(bar);
            }
        }
        (Cmd::Undo, _) => {
            if let Some(g) = m.group {
                apps::group_delete(g);
                rescan(bar);
            }
        }
        (Cmd::Close, Some(a)) => a.windows.iter().for_each(|&h| apps::close(h)),
        (Cmd::EndNow, Some(a)) => apps::end(a),
        (Cmd::Jump(i), _) => {
            if let Some(e) = m.jump.get(i) {
                jump::open(e);
            }
        }
        (Cmd::Breaks, _) => bar.move_breaks(true),
        (Cmd::To(sec), Some(a)) => {
            if let Some(pin) = bar.apps.told.iter().position(|p| p.key == a.key) {
                bar.ask(COMMAND_APP, nookly_core::barcfg::app_to(pin, sec, None));
            }
        }
        (Cmd::Settings, _) => command(COMMAND_SETTINGS, 0),
        (Cmd::Sections, _) => command(COMMAND_SECTIONS, 0),
        (Cmd::Break(k), _) => bar.ask(COMMAND_BREAK, k),
        (Cmd::Join(k), _) => bar.ask(COMMAND_JOIN, k),
        (Cmd::AutoHide, _) => bar.ask(COMMAND_AUTOHIDE, bar.screen()),
        (Cmd::TaskManager, _) => apps::launch("taskmgr.exe"),
        (Cmd::Desktop, _) => show_desktop(),
        _ => {}
    }
}

pub fn show_desktop() {
    shell::press(&[VK_LWIN, VK_D]);
}

/// The settings are the notch's: it does it.
pub fn command(what: usize, at: usize) {
    unsafe {
        if let Some(notch) = crate::notch_window() {
            let msg = RegisterWindowMessageW(COMMAND_MSG);
            // Its Settings window may come to the front.
            let mut pid = 0u32;
            GetWindowThreadProcessId(notch, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(notch), msg, WPARAM(what), LPARAM(at as isize));
        }
    }
}

pub fn action(bar: &mut Bar, id: u32) {
    pick(bar, (id - ID) as usize);
}

const ESC: (i32, VIRTUAL_KEY) = (1, VK_ESCAPE);
const KEYS: [(i32, VIRTUAL_KEY); 3] = [(2, VK_UP), (3, VK_DOWN), (4, VK_RETURN)];

/// A key while the menu is open (WM_HOTKEY).
pub fn key(bar: &mut Bar, id: i32) {
    if !matches!(bar.popup, Some(Pop::Menu(_))) {
        if id == ESC.0 {
            bar.breaks_esc();
        }
        return;
    }
    bar.dirty = true;
    bar.pop_leave = None;
    match id {
        1 => bar.set_pop(None),
        2 | 3 => {
            if let Some(m) = bar.menu.as_mut() {
                m.sel = m.next(id == 3);
            }
        }
        _ => {
            if let Some(i) = bar.menu.as_ref().and_then(|m| m.sel) {
                pick(bar, i);
            }
        }
    }
}

fn hotkey(hwnd: HWND, (id, vk): (i32, VIRTUAL_KEY), on: bool) {
    unsafe {
        if on {
            let _ = RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(0), vk.0 as u32);
        } else {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
    }
}

/// Take the arrows and Enter (while the mouse is on the menu or the bar: away
/// from them they're for what you're typing in).
pub fn take_keys(hwnd: HWND, on: bool) {
    if crate::DEMO.load(std::sync::atomic::Ordering::Relaxed) || crate::beside() {
        return;
    }
    for k in KEYS {
        hotkey(hwnd, k, on);
    }
}

/// Listen (or stop listening) for what closes the menu.
pub fn listen(hwnd: HWND, on: bool) {
    if crate::DEMO.load(std::sync::atomic::Ordering::Relaxed) || crate::beside() {
        return;
    }
    unsafe {
        hotkey(hwnd, ESC, on);
        let dev = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { hwnd } else { HWND::default() } };
        let _ = RegisterRawInputDevices(&[dev], std::mem::size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// Raw input: was a mouse button just pressed?
pub fn pressed(lp: LPARAM) -> bool {
    let mut raw = RAWINPUT::default();
    let mut n = std::mem::size_of::<RAWINPUT>() as u32;
    unsafe {
        let got = GetRawInputData(HRAWINPUT(lp.0 as *mut _), RID_INPUT, Some(&mut raw as *mut _ as *mut _), &mut n, std::mem::size_of::<RAWINPUTHEADER>() as u32);
        if got == u32::MAX || got == 0 || raw.header.dwType != RIM_TYPEMOUSE.0 {
            return false;
        }
        // Left, right or middle down.
        raw.data.mouse.Anonymous.Anonymous.usButtonFlags & (0x1 | 0x4 | 0x10) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_skip_lines_and_go_round() {
        // Sections | settings, Task Manager, desktop | auto-hide.
        let mut m = Menu::for_bar(false, Breaks::default(), "", 1);
        assert_eq!(m.next(true), Some(0));
        m.sel = Some(4);
        assert_eq!(m.next(true), Some(6));
        m.sel = Some(6);
        assert_eq!(m.next(true), Some(0));
        assert_eq!(m.next(false), Some(4));
        m.sel = None;
        assert_eq!(m.next(false), Some(6));
    }

    #[test]
    fn breaks_where_they_make_sense() {
        use items::Item;
        let v = [(Item::Start, 0), (Item::Search, 0), (Item::Apps, 1), (Item::Clock, 3)];
        let at = |it| breaks(&v, it, 4);
        assert_eq!(at(Item::Start), Breaks { before: None, after: Some(1), join: None });
        assert_eq!(at(Item::Search), Breaks { before: Some(1), after: None, join: None });
        assert_eq!(at(Item::Apps), Breaks { before: None, after: None, join: Some(1) });
        assert_eq!(at(Item::Clock), Breaks { before: None, after: None, join: Some(3) });
        assert_eq!(at(Item::Tray), Breaks::default());
        assert_eq!(breaks(&v, Item::Search, 8), Breaks::default());
    }

    #[test]
    fn height_counts_rows_and_lines() {
        let m = Menu::for_bar(true, Breaks { before: Some(1), after: None, join: None }, "", 1);
        assert_eq!(m.size().1, PAD * 2.0 + 6.0 * ROW + 2.0 * LINE);
    }
}

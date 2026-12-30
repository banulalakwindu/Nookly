//! What the bar holds, in order (Settings > Taskbar > Layout), and how each
//! item measures, draws and handles a click; and the pop-ups above the bar
//! (an app's windows as live previews or a list, the apps that didn't fit,
//! a collection's apps).

use nookly_core::gfx::*;
use nookly_core::shell;
use nookly_core::store::Settings;
use nookly_core::ui::Ui;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

use crate::apps;
use crate::layout::{self, Fit};
use nookly_core::barcfg::{self, Entry, Section, Size, Thing};
use crate::{Bar, Pop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Start,
    Search,
    Apps,
    Tray,
    Lang,
    Quick,
    Clock,
    Notifs,
    /// A widget (its place among the widgets, barcfg::placed).
    Widget(usize),
    /// A pinned app put in a section (its place among those, `Bar::own`).
    App(usize),
    /// Those of them side by side, as the bar shows them (`Plan::blocks`).
    Run(usize),
}

impl Item {
    pub const ALL: [Item; 8] = [Item::Start, Item::Search, Item::Apps, Item::Tray, Item::Lang, Item::Quick, Item::Clock, Item::Notifs];

    pub fn key(self) -> &'static str {
        match self {
            Item::Start => "start",
            Item::Search => "search",
            Item::Apps => "apps",
            Item::Tray => "tray",
            Item::Lang => "lang",
            Item::Quick => "quick",
            Item::Clock => "clock",
            Item::Notifs => "notifs",
            Item::Widget(_) | Item::App(_) | Item::Run(_) => "",
        }
    }

    /// Its apps (a place in `Plan::blocks`), if that's what it is.
    fn block(self) -> Option<usize> {
        match self {
            Item::Apps => Some(0),
            Item::Run(b) => Some(b),
            _ => None,
        }
    }

    fn from_key(k: &str) -> Option<Item> {
        Item::ALL.into_iter().find(|i| i.key() == k)
    }
}

/// Click ids.
pub const START: u32 = 1;
pub const SEARCH: u32 = 2;
pub const TRAY: u32 = 3;
pub const NOTIFS: u32 = 5;
pub const LANG: u32 = 6;
pub const QUICK: u32 = 7;
pub const CLOCK: u32 = 8;
pub const OVERFLOW: u32 = 9;
/// The screen's far corner (fixed bar): the desktop.
pub const DESKTOP: u32 = 10;
/// The "more" tile of apps in a section of their own: + place in `bar.blocks`.
const MORE: u32 = 20;
const MORE_MAX: usize = 60;
/// + index into `bar.apps.list`.
pub const APP: u32 = 100;
/// An app's pop-up: + index of the window in the app's list.
pub const POP_ROW: u32 = 1000;
pub const POP_CLOSE: u32 = 1100;
pub const POP_OPEN: u32 = 1200;
/// The "more apps" list: + index into `bar.apps.list`.
pub const POP_APP: u32 = 2000;
/// A collection's tile: + index into `bar.apps.groups`.
pub const GROUP: u32 = 3500;
/// A collection's pop-up: + index of the app in the collection.
pub const POP_MEMBER: u32 = 4000;
/// The windows bubble grown out of a grid (the "more apps" tile's or a
/// collection's): + index of the window; and its "New".
pub const SUB_ROW: u32 = 6000;
pub const SUB_CLOSE: u32 = 6100;
pub const SUB_OPEN: u32 = 6200;
/// A break between two sections, while they're moved: + its place.
pub const BREAK_AT: u32 = 9500;
/// A widget: + its place on the bar (barcfg::placed).
pub const WIDGET: u32 = 7000;
/// An open widget's full view (its input goes to the notch).
pub const FULL_VIEW: u32 = 7900;
/// The hidden icons' bubble: + index into tray::icons().
pub const TRAY_ICON: u32 = 8000;

/// Square button size, app tile size and gap, gap between items, padding
/// inside the bar, and the extra space between groups.
const BTN: f32 = 38.0;
pub const TILE: f32 = 40.0;
pub const TILE_GAP: f32 = 2.0;
const GAP: f32 = 4.0;
pub const PAD: f32 = 10.0;
const SPACE: f32 = 8.0;
/// App icon size (DIPs).
const ICON: f32 = 24.0;
/// A window preview card (title over a live thumbnail).
const CARD_W: f32 = 220.0;
const CARD_H: f32 = 156.0;
const CARD_GAP: f32 = 8.0;

/// Apps side by side on the bar, the rest of them under a "more" tile. The
/// first block has the apps without a place of their own (all of them,
/// unless they're split between sections).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    /// Indexes into `bar.apps.list`.
    pub items: Vec<usize>,
    /// In the others: each one's place in the layout.
    pub at: Vec<usize>,
    pub fit: Fit,
}

/// A block's "more" tile, and back.
pub fn more_id(block: usize) -> u32 {
    if block == 0 { OVERFLOW } else { MORE + block as u32 }
}

pub fn more_block(id: u32) -> Option<usize> {
    match id {
        OVERFLOW => Some(0),
        i if (MORE + 1..=MORE + MORE_MAX as u32).contains(&i) => Some((i - MORE) as usize),
        _ => None,
    }
}

/// The pinned apps put in sections (their keys), with their places in the
/// layout.
pub fn own(st: &Settings) -> Vec<(String, usize)> {
    let app = |(i, e): (usize, Entry)| if let Thing::App(k) = e.thing { Some((k, i)) } else { None };
    barcfg::layout(st).into_iter().enumerate().filter_map(app).collect()
}

/// What the bar shows, in order, each with its section (Settings > Taskbar >
/// Sections): the items switched on and every widget.
pub fn order(st: &Settings) -> Vec<(Item, usize)> {
    entries(st).into_iter().filter(|(_, e)| e.on).map(|(it, e)| (it, e.sec)).collect()
}

/// Everything in the layout, as what it is on the bar.
pub fn entries(st: &Settings) -> Vec<(Item, Entry)> {
    let (mut w, mut own) = (0, 0);
    barcfg::layout(st)
        .into_iter()
        .filter_map(|e| {
            let it = match e.thing {
                Thing::Item(k) => Item::from_key(k)?,
                Thing::Widget(..) => {
                    w += 1;
                    Item::Widget(w - 1)
                }
                Thing::App(_) => {
                    own += 1;
                    Item::App(own - 1)
                }
            };
            Some((it, e))
        })
        .collect()
}

/// What a bar on another screen shows (Settings > Taskbar > Other screens),
/// in the same order.
pub fn other_order(st: &Settings) -> Vec<(Item, usize)> {
    let shows = |e: &Entry| match &e.thing {
        Thing::Item(k) => barcfg::other_shows(st, k),
        Thing::Widget(id, _) => barcfg::other_shows(st, &format!("@{id}")),
        Thing::App(_) => barcfg::other_shows(st, "apps"),
    };
    entries(st).into_iter().filter(|(_, e)| shows(e)).map(|(it, e)| (it, e.sec)).collect()
}

/// The sections as the bar uses them.
#[derive(Clone, Default)]
pub struct Sections {
    pub list: Vec<Section>,
    /// The last one with anything in it (the right end, as Windows has it).
    pub end: usize,
    pub line: bool,
}

impl Sections {
    pub fn read(st: &Settings) -> Sections {
        let l = barcfg::sections(st);
        let end = l.items.iter().filter(|e| e.on).map(|e| e.sec).max().unwrap_or(0);
        Sections { list: l.secs, end, line: barcfg::divider(st) }
    }
}

/// Settings > Taskbar > Apps > most apps to show (0 = as many as fit).
fn max_apps(st: &Settings) -> usize {
    st.extra.get("bar_max_apps").and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Settings > Taskbar > Apps > hovering an app shows previews (default)
/// or a list of its windows.
pub fn previews(st: &Settings) -> bool {
    st.extra.get("bar_hover_view").is_none_or(|v| v != "list")
}

/// A section as it's laid out: where what it shows starts, how much of it
/// shows, and how wide all it holds is (more than that: it scrolls).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sec {
    /// Its place in the settings.
    pub id: usize,
    pub x: f32,
    pub view: f32,
    pub content: f32,
}

impl Sec {
    /// How far it can scroll.
    pub fn room(&self) -> f32 {
        if self.content > self.view + 0.5 { self.content - self.view } else { 0.0 }
    }
    pub fn holds(&self, x: f32) -> bool {
        x >= self.x && x < self.x + self.view
    }
}

/// Where everything goes: each thing's x (from the content's left, before
/// any scrolling) and width, its section, how the apps fit, and the width of
/// it all.
pub struct Plan {
    pub slots: Vec<(Item, f32, f32)>,
    /// Each one's place in `secs`.
    pub of: Vec<usize>,
    pub secs: Vec<Sec>,
    pub blocks: Vec<Block>,
    pub width: f32,
    /// Widgets shown smaller, for their section to fit.
    pub small: Vec<(usize, Size)>,
    /// The lines at the breaks (their x).
    pub lines: Vec<f32>,
    /// The shapes it all sits on in the styles but Notch (free.rs): a key
    /// that stays the same as they move, x and width.
    pub isles: Vec<(u32, f32, f32)>,
}

const WIDGET_GAP: f32 = 3.0;
/// Between two sections of a bar in one piece, and with a line there.
const BREAK: f32 = GAP + SPACE;
const BREAK_LINE: f32 = 17.0;
/// The section with the apps keeps this much (four apps and a bit), the
/// others this much, before they all get narrower.
const APPS_FLOOR: f32 = 4.0 * (TILE + TILE_GAP) + 2.0 * TILE;
const FLOOR: f32 = 2.0 * TILE;

/// The space between two neighbours: widgets sit close (one row of
/// cards), the small buttons and the right end's items close too (like
/// Windows'), the apps get a little air.
fn gap_between(a: Item, b: Item) -> f32 {
    let w = |it: Item| matches!(it, Item::Widget(_));
    if w(a) && w(b) {
        WIDGET_GAP
    } else if a.block().is_some() || b.block().is_some() {
        GAP + SPACE
    } else if w(a) || w(b) {
        GAP + 4.0
    } else {
        GAP
    }
}

/// The face a right-end item shows (its language, Wi-Fi / sound /
/// battery, clock).
fn sys_face(it: Item, side: bool) -> Option<&'static str> {
    match it {
        Item::Lang => Some("sys_lang@s"),
        Item::Quick => Some(if side { "sys_quickn@s" } else { "sys_quick@s" }),
        Item::Clock => Some(if side { "sys_clockn@s" } else { "sys_clock@s" }),
        _ => None,
    }
}

/// Width of a thing other than the apps (0: nothing to show yet).
fn item_w(bar: &Bar, _g: &mut Gfx, it: Item) -> f32 {
    // On a side edge: how tall it is.
    if bar.shape.side {
        let there = match it {
            Item::Lang | Item::Quick | Item::Clock => sys_face(it, true).is_some_and(|f| bar.faces.get(f).is_some()),
            Item::Widget(pos) => bar.placed.get(pos).is_some_and(|p| !barcfg::narrow(&p.id) || bar.faces.get(&p.face()).is_some()),
            _ => false,
        };
        if matches!(it, Item::Lang | Item::Quick | Item::Clock | Item::Widget(_)) {
            return if there { nookly_core::surfaces::FACE_H } else { 0.0 };
        }
    }
    match it {
        Item::Start | Item::Search | Item::Notifs => BTN,
        Item::Tray => 28.0,
        Item::Lang | Item::Quick | Item::Clock => sys_face(it, false).and_then(|f| bar.faces.get(f)).map_or(0.0, |f| f.dip_w),
        Item::Widget(pos) => bar.placed.get(pos).and_then(|p| bar.faces.get(&p.face())).map_or(0.0, |f| f.dip_w),
        Item::Apps | Item::App(_) | Item::Run(_) => 0.0,
    }
}

/// Width of the collections after the apps (with the space before them).
fn groups_w(n: usize, has_apps: bool) -> f32 {
    if n == 0 {
        0.0
    } else {
        n as f32 * TILE + (n - 1) as f32 * TILE_GAP + if has_apps { SPACE } else { 0.0 }
    }
}

/// Smaller widgets (the widest first) until these things are at most `to`
/// wide together; the apps aside. What the notch hasn't drawn that small
/// stays.
fn shrink(bar: &Bar, things: &mut [(Item, f32)], to: f32, small: &mut Vec<(usize, Size)>) {
    let sum = |v: &[(Item, f32)]| v.iter().map(|x| x.1).sum::<f32>();
    let next = |it: Item, w: f32| -> Option<(usize, Size, f32)> {
        let Item::Widget(pos) = it else { return None };
        let p = bar.placed.get(pos)?;
        barcfg::smaller(&p.id, p.size).into_iter().find_map(|size| {
            let f = bar.faces.get(&barcfg::Placed { id: p.id.clone(), size }.face())?;
            (f.dip_w < w - 0.5).then_some((pos, size, f.dip_w))
        })
    };
    while sum(things) > to + 0.5 {
        let Some((i, (pos, size, w))) = things.iter().enumerate().filter_map(|(i, t)| Some((i, next(t.0, t.1)?))).max_by(|a, b| things[a.0].1.total_cmp(&things[b.0].1)) else { return };
        things[i].1 = w;
        small.retain(|s| s.0 != pos);
        small.push((pos, size));
    }
}

/// Lay the bar out in at most `max_w` DIPs: its sections, as Settings >
/// Taskbar > Sections has them, each at most as wide as it may be. When they
/// don't all fit they share the room (layout::share), and what's more than a
/// section shows scrolls in it, or gets smaller first.
pub fn plan(bar: &mut Bar, g: &mut Gfx, max_w: f32) -> Plan {
    let n_groups = bar.apps.groups.len();
    // The apps by block: a pinned one put in a section is there, any other
    // with the rest of them.
    let place = |a: &apps::App| bar.own.iter().position(|o| a.pinned && o.0 == a.key);
    let mut at_own: Vec<Option<usize>> = vec![None; bar.own.len()];
    let mut blocks = vec![Block::default()];
    for (i, a) in bar.apps.list.iter().enumerate() {
        match place(a) {
            Some(k) => at_own[k] = Some(i),
            None => blocks[0].items.push(i),
        }
    }
    let n = blocks[0].items.len();
    let gw = groups_w(n_groups, n > 0);
    let max = max_apps(&bar.settings);
    let shape = bar.shape;
    let split = shape.split();
    let pad = shape.pad(PAD);
    // What there is to show, by section (one with nothing isn't there).
    let mut parts: Vec<(usize, Vec<(Item, f32)>)> = Vec::new();
    // (One that's carried is where it would go.)
    let mut things = bar.order.clone();
    let carried = bar.carry_order().map(<[usize]>::to_vec);
    if let Some(o) = &carried {
        things.sort_by_key(|t| o.iter().position(|k| *k == t.1).unwrap_or(o.len()));
    }
    let end = carried.and_then(|o| o.last().copied()).unwrap_or(bar.sections.end);
    for (it, sec) in things {
        if let Item::App(k) = it {
            let Some(i) = at_own.get(k).copied().flatten() else { continue };
            let last = parts.last().filter(|p| p.0 == sec).and_then(|p| p.1.last()).map(|x| x.0);
            let b = match last {
                Some(Item::Run(b)) => b,
                _ if blocks.len() <= MORE_MAX => {
                    blocks.push(Block::default());
                    let run = (Item::Run(blocks.len() - 1), 0.0);
                    match parts.last_mut().filter(|p| p.0 == sec) {
                        Some(p) => p.1.push(run),
                        None => parts.push((sec, vec![run])),
                    }
                    blocks.len() - 1
                }
                _ => continue,
            };
            blocks[b].items.push(i);
            blocks[b].at.push(bar.own[k].1);
            continue;
        }
        let w = item_w(bar, g, it);
        if w <= 0.0 && !(it == Item::Apps && (n > 0 || n_groups > 0)) {
            continue;
        }
        match parts.last_mut().filter(|p| p.0 == sec) {
            Some(p) => p.1.push((it, w)),
            None => parts.push((sec, vec![(it, w)])),
        }
    }
    let of = |sec: usize| bar.sections.list.get(sec).map_or((None, barcfg::Fit::Scroll), |s| (s.max, s.fit));
    let gaps = |v: &[(Item, f32)]| v.windows(2).map(|p| gap_between(p[0].0, p[1].0)).sum::<f32>();
    let has_apps = |v: &[(Item, f32)]| v.iter().any(|x| x.0 == Item::Apps);
    // All but the apps' tiles.
    let rest = |v: &[(Item, f32)]| v.iter().map(|x| x.1).sum::<f32>() + gaps(v) + if has_apps(v) { gw } else { 0.0 };
    let tiles = |f: Fit| layout::apps_width(f, TILE, TILE_GAP);
    // The blocks among a section's things, and all their tiles.
    let in_part = |v: &[(Item, f32)]| v.iter().filter_map(|x| x.0.block()).collect::<Vec<_>>();
    let counts: Vec<usize> = blocks.iter().map(|b| b.items.len()).collect();
    let all_of = |b: usize| layout::fit_apps(counts[b], max, 1e6, TILE, TILE_GAP);
    let all = |v: &[(Item, f32)]| in_part(v).into_iter().map(|b| tiles(all_of(b))).sum::<f32>();
    // What each would like, and what they get.
    let apps_in = parts.iter().position(|p| has_apps(&p.1));
    let want: Vec<f32> = parts
        .iter()
        .map(|(sec, v)| {
            let w = rest(v) + all(v);
            of(*sec).0.map_or(w, |m| w.min(m as f32))
        })
        .collect();
    let floor: Vec<f32> = (0..parts.len()).map(|i| if Some(i) == apps_in { APPS_FLOOR } else { FLOOR }).collect();
    // Around a section: an island's ends, or the bar's own.
    let (around, ends) = if split { (pad, 0.0) } else { (0.0, pad) };
    let gap = match (split, bar.sections.line) {
        (true, _) => crate::free::ISLE_GAP,
        (false, true) => BREAK_LINE,
        (false, false) => BREAK,
    };
    let k = parts.len();
    let taken = 2.0 * ends + 2.0 * around * k as f32 + gap * k.saturating_sub(1) as f32;
    let got = layout::share(&want, &floor, apps_in, max_w - taken);
    let mut small = Vec::new();
    let mut p = Plan { slots: Vec::new(), of: Vec::new(), secs: Vec::new(), blocks: Vec::new(), width: 0.0, small: Vec::new(), lines: Vec::new(), isles: Vec::new() };
    for (i, (sec, v)) in parts.iter_mut().enumerate() {
        let s = of(*sec);
        let shrinks = s.1 == barcfg::Fit::Shrink;
        let here = in_part(v);
        let groups = if has_apps(v) { gw } else { 0.0 };
        if shrinks && !bar.shape.side {
            let keep = if here.is_empty() { 0.0 } else { groups + all(v).min(4.0 * (TILE + TILE_GAP)) };
            let to = got[i] - gaps(v) - keep;
            shrink(bar, v, to, &mut small);
        }
        if !here.is_empty() {
            // As many as fit beside the rest, never fewer than a few; or
            // the number you set, or all there are in a width you set (they
            // scroll).
            let few = if shrinks { 2.0 } else { 4.0 } * (TILE + TILE_GAP);
            let fits = if !shrinks && (max > 0 || s.0.is_some()) {
                here.iter().map(|&b| all_of(b)).collect()
            } else {
                let ns: Vec<usize> = here.iter().map(|&b| counts[b]).collect();
                layout::fit_rows(&ns, max, (got[i] - rest(v) + 0.5).max(few), TILE, TILE_GAP)
            };
            for (&b, fit) in here.iter().zip(fits) {
                blocks[b].fit = fit;
            }
        }
        let mut x = 0.0;
        for (j, &(it, w)) in v.iter().enumerate() {
            if j > 0 {
                x += gap_between(v[j - 1].0, it);
            }
            let w = it.block().map_or(w, |b| {
                let f = blocks[b].fit;
                tiles(f) + if b == 0 { groups_w(n_groups, f.shown + f.overflow as usize > 0) } else { 0.0 }
            });
            p.slots.push((it, x, w));
            p.of.push(i);
            x += w;
        }
        p.secs.push(Sec { id: *sec, x: 0.0, view: if x > got[i] + 0.5 { got[i] } else { x }, content: x });
    }
    p.blocks = blocks;
    p.small = small;
    // Where they go.
    let align = bar.align();
    let widths: Vec<f32> = p.secs.iter().map(|s| s.view + 2.0 * around).collect();
    let total = widths.iter().sum::<f32>() + gap * k.saturating_sub(1) as f32;
    let wide = align.wide() && k > 1;
    let span = if wide || split { max_w - 2.0 * ends } else { total };
    let at = layout::place(align, &widths, gap, span, p.secs.last().filter(|s| s.id == end).map(|_| 2.0 * ends + crate::free::ISLE_GAP));
    p.width = if wide { max_w } else { (total + 2.0 * ends).max(120.0) };
    let free = bar.is_free();
    // (In several shapes they're placed on the screen, else in the bar.)
    let x0 = match align {
        _ if !free => 0.0,
        _ if split || wide => crate::free::SIDE,
        barcfg::Align::Left => crate::free::SIDE,
        barcfg::Align::Right => bar.w - crate::free::SIDE - p.width,
        _ => (bar.w - p.width) / 2.0,
    };
    let snap = |v: f32| if free { (v * bar.scale).round() / bar.scale } else { v };
    for (s, a) in p.secs.iter_mut().zip(at) {
        s.x = snap(x0 + ends + a + around);
    }
    for (s, of) in p.slots.iter_mut().zip(&p.of) {
        s.1 += p.secs[*of].x;
    }
    if bar.sections.line {
        p.lines = p.secs.windows(2).map(|w| snap((w[0].x + w[0].view + w[1].x) / 2.0)).collect();
    }
    if free {
        p.isles = crate::free::shapes(&p, x0, around, shape.style, bar.w, bar.scale);
    }
    p
}

/// A face the notch drew, centred on `cy`, on whole pixels (it was drawn
/// for them: anything else would blur it).
fn face(ui: &mut Ui, bmp: &ID2D1Bitmap, x: f32, cy: f32, w: f32) {
    let s = ui.scale;
    let h = nookly_core::surfaces::FACE_H;
    let px = (x * s).round() / s;
    let py = ((cy - h / 2.0) * s).round() / s;
    let sz = unsafe { bmp.GetPixelSize() };
    let own = (sz.width as f32 / s, sz.height as f32 / s);
    // (Drawn for the main screen's scale: on a screen with another, at its size.)
    let (bw, bh) = if (own.0 - w).abs() > 1.0 && w > 0.0 { (w, h) } else { own };
    ui.image_rr(bmp, Rect::new(px, py, bw, bh), 0.0);
}

/// A face as the notch drew it last (a change shows at once).
fn draw_face(bar: &mut Bar, ui: &mut Ui, id: &str, x: f32, cy: f32, w: f32) {
    if let Some((bmp, _)) = bar.faces.bitmap(ui.g, id) {
        face(ui, &bmp, x, cy, w);
    }
}

/// The same in the middle of its place (as wide as that, or as it is where
/// the bar runs down a side).
fn put_face(bar: &mut Bar, ui: &mut Ui, id: &str, r: Rect) {
    let w = if bar.shape.side { bar.faces.get(id).map_or(r.w, |f| f.dip_w) } else { r.w };
    draw_face(bar, ui, id, r.cx() - w / 2.0, r.cy(), w);
}

/// A hover/press highlight behind a button.
fn highlight(ui: &mut Ui, r: Rect, id: u32, down: Option<u32>) {
    if down == Some(id) && ui.hovered(r) {
        ui.fill_rr(r, 10.0, col::BTN_HOVER.with_a(0.24));
    } else if ui.hovered(r) {
        ui.fill_rr(r, 10.0, col::BTN_HOVER);
    }
}

/// The Windows logo as four small squares.
fn start_logo(ui: &mut Ui, r: Rect, c: Color) {
    let s = 7.5;
    let gap = 1.6;
    let x0 = r.cx() - s - gap / 2.0;
    let y0 = r.cy() - s - gap / 2.0;
    for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        ui.fill_rr(Rect::new(x0 + dx * (s + gap), y0 + dy * (s + gap), s, s), 1.5, c);
    }
}

/// An app's icon (or its first letter while there's none).
pub fn app_icon(bar_icons: &mut crate::Icons, ui: &mut Ui, app: &apps::App, r: Rect, list: &mut apps::Apps) {
    let px = (r.w * ui.scale).round().max(16.0) as u32;
    if let Some(bmp) = bar_icons.get(ui.g, list, app, px) {
        ui.image_rr(&bmp, r, 0.0);
    } else {
        ui.fill_rr(r, 6.0, col::TEXT.with_a(0.14));
        let ch: String = app.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        ui.text(&ch, r, 12.0, col::TEXT, Weight::Semi, Align::Center);
    }
}

pub fn draw(bar: &mut Bar, ui: &mut Ui, body: Rect, plan: &Plan) {
    let cy = body.y + body.h / 2.0;
    let down = bar.down;
    // A section scrolls inside its window when it doesn't fit: drawn moved
    // by the scroll, clipped, and only what shows can be hovered or clicked.
    for x in &plan.lines {
        ui.fill_rr(bar.turn(Rect::new(body.x + x - 0.5, cy - 10.0, 1.0, 20.0)), 0.5, col::TEXT.with_a(0.22));
    }
    // (What's carried last, over the others.)
    let held = bar.carried();
    let (over, under): (Vec<_>, Vec<_>) = plan.secs.iter().enumerate().partition(|(_, s)| Some(s.id) == held);
    let lifted = bar.live() && bar.shape.split();
    for (i, sec) in under.into_iter().chain(over) {
        let off = if lifted { 0.0 } else { bar.off(sec.id) };
        let sec = &Sec { x: sec.x + off, ..*sec };
        if Some(sec.id) == held {
            let pad = if bar.shape.split() { bar.shape.pad(PAD) } else { 8.0 };
            let r = Rect::new(body.x + sec.x - pad, body.y, sec.view + 2.0 * pad, body.h).inset_xy(0.0, if bar.shape.split() { 0.0 } else { 5.0 });
            let r = bar.turn(r);
            if !lifted {
                // (Solid on glass too: what it's over would show through.)
                let solid = ui.g.theme.bg.with_a(0.96);
                ui.g.fill_rr_raw(r, 14.0, solid);
            }
            ui.fill_rr(r, if bar.shape.split() { bar.shape.radius.min(r.h.min(r.w) / 2.0) } else { 14.0 }, col::TEXT.with_a(0.12));
        }
        let room = sec.room();
        let at = if room > 0.0 { bar.scroll[sec.id] } else { 0.0 } - off;
        let turned = at + off;
        let clip = (room > 0.0).then(|| bar.turn(Rect::new(body.x + sec.x - 1.0, body.y, sec.view + 2.0, body.h)));
        let from = ui.hits.len();
        if let Some(c) = clip {
            // Fade out at an edge only where more is hidden past it.
            let hint = 26.0f32.min(sec.view / 3.0);
            ui.push_fade_along(c, if turned > 0.5 { hint } else { 0.0 }, if turned < room - 0.5 { hint } else { 0.0 }, bar.shape.side);
        }
        for (_, &(it, x, w)) in plan.of.iter().zip(&plan.slots).filter(|(of, _)| **of == i) {
            draw_item(bar, ui, body, plan, it, x - at, w, down);
        }
        if clip.is_none() {
            continue;
        }
        end_strip(ui, clip, from);
        // More that way: a small arrow on the faded end.
        for (more, x, icon) in [(turned > 0.5, sec.x, if bar.shape.side { "\u{E70E}" } else { "\u{E76B}" }), (turned < room - 0.5, sec.x + sec.view - 8.0, if bar.shape.side { "\u{E70D}" } else { "\u{E76C}" })] {
            if more {
                ui.icon(icon, bar.turn(Rect::new(body.x + x, cy - 8.0, 8.0, 16.0)), 8.0, col::TEXT.with_a(0.7));
            }
        }
        // Where it's scrolled to: a thin line under it, only while the mouse
        // is on it (or it's still gliding).
        if ui.hovered(bar.turn(Rect::new(body.x + sec.x, body.y, sec.view, body.h))) || (turned - bar.scroll_to[sec.id]).abs() > 0.3 {
            let thumb = (sec.view * sec.view / sec.content).max(24.0f32.min(sec.view));
            let tx = body.x + sec.x + (turned / room).clamp(0.0, 1.0) * (sec.view - thumb);
            ui.fill_rr(bar.turn(Rect::new(body.x + sec.x, body.b() - 3.5, sec.view, 2.0)), 1.0, col::TEXT.with_a(0.08));
            ui.fill_rr(bar.turn(Rect::new(tx, body.b() - 3.5, thumb, 2.0)), 1.0, col::TEXT.with_a(0.35));
        }
    }
    // Where a dragged app would go in a section without apps beside it.
    if let Some(crate::Drop::Spot { x, .. }) = bar.drop_at() {
        drop_line(ui, bar.turn(Rect::new(x, cy - TILE / 2.0, 0.0, TILE)));
    }
    draw_breaks(bar, ui, cy);
    draw_dragged(bar, ui);
    draw_focus(bar, ui);
}

/// While the breaks are moved: a grip at each, and where the one being
/// dragged would go.
fn draw_breaks(bar: &mut Bar, ui: &mut Ui, cy: f32) {
    let Some(drag) = bar.breaks else { return };
    let side = bar.shape.side;
    let turn = |r: Rect| crate::bubble::turned(side, r);
    let pill = |ui: &mut Ui, r: Rect, on: bool| {
        let r = turn(r);
        let half = r.w.min(r.h) / 2.0;
        ui.fill_rr(r.inset(-1.5), half + 1.5, hex(0x000000).with_a(0.45));
        ui.fill_rr(r, half, col::ACCENT.with_a(if on { 1.0 } else { 0.85 }));
        for k in -1..=1 {
            let off = k as f32 * 5.0;
            ui.circle(r.cx() + if side { off } else { 0.0 }, r.cy() + if side { 0.0 } else { off }, 1.2, hex(0x000000).with_a(0.75));
        }
    };
    for (k, (left, right, x)) in bar.break_grips().into_iter().enumerate() {
        let r = Rect::new(x - 5.0, cy - 14.0, 10.0, 28.0);
        if drag == Some((left, right)) {
            ui.fill_rr(turn(Rect::new(x - 1.0, cy - 14.0, 2.0, 28.0)), 1.0, col::ACCENT.with_a(0.35));
            continue;
        }
        let hit = turn(r.inset(-3.0));
        pill(ui, r, ui.hovered(hit));
        ui.hit(hit, BREAK_AT + k as u32);
    }
    if drag.is_some() {
        if let Some((_, x)) = bar.break_target() {
            ui.fill_rr(turn(Rect::new(x - 2.5, cy - 20.0, 5.0, 40.0)), 2.5, hex(0x000000).with_a(0.45));
            ui.fill_rr(turn(Rect::new(x - 1.5, cy - 19.0, 3.0, 38.0)), 1.5, col::ACCENT);
        }
        let mx = if side { ui.mouse.1 } else { ui.mouse.0 };
        pill(ui, Rect::new(mx - 5.0, cy - 14.0, 10.0, 28.0), true);
    }
}

/// One thing on the bar, its left at `x`.
fn draw_item(bar: &mut Bar, ui: &mut Ui, body: Rect, plan: &Plan, it: Item, x: f32, w: f32, down: Option<u32>) {
    let cy = body.y + body.h / 2.0;
    let r = bar.turn(Rect::new(body.x + x, cy - BTN / 2.0, w, BTN));
    match it {
        Item::Start => {
            highlight(ui, r, START, down);
            start_logo(ui, r, col::BLUE.lerp(col::CYAN, 0.35));
            ui.hit(r, START);
        }
        Item::Search => {
            highlight(ui, r, SEARCH, down);
            ui.icon("\u{E721}", r, 16.0, col::TEXT);
            ui.hit(r, SEARCH);
        }
        Item::Tray => {
            highlight(ui, r, TRAY, down);
            // (Toward where they open.)
            let icon = match (bar.shape.side, bar.shape.top) {
                (false, _) => "\u{E70E}",
                (true, true) => "\u{E76C}",
                (true, false) => "\u{E76B}",
            };
            ui.icon(icon, r, 12.0, col::DIM);
            ui.hit(r, TRAY);
        }
        Item::Notifs => {
            highlight(ui, r, NOTIFS, down);
            ui.icon(glyph::BELL, r, 15.0, col::TEXT);
            badge(ui, r.centered(TILE, TILE), crate::unread::count() as usize);
            ui.hit(r, NOTIFS);
        }
        Item::Lang | Item::Quick | Item::Clock => {
            let id = match it {
                Item::Lang => LANG,
                Item::Quick => QUICK,
                _ => CLOCK,
            };
            highlight(ui, r, id, down);
            if let Some(f) = sys_face(it, bar.shape.side) {
                put_face(bar, ui, f, r);
            }
            ui.hit(r, id);
        }
        Item::Apps => draw_apps(bar, ui, Rect::new(body.x + x, cy - TILE / 2.0, w, TILE), 0, &plan.blocks[0]),
        Item::Run(b) => draw_apps(bar, ui, Rect::new(body.x + x, cy - TILE / 2.0, w, TILE), b, &plan.blocks[b]),
        Item::App(_) => {}
        Item::Widget(pos) => draw_widget(bar, ui, pos, plan.small.iter().find(|s| s.0 == pos).map(|s| s.1), body.x + x, cy, w),
    }
}

/// Used from the keyboard: a ring around the thing it's on.
fn draw_focus(bar: &Bar, ui: &mut Ui) {
    let Some(id) = bar.key_on() else { return };
    if let Some(r) = ui.hits.iter().rev().find(|h| h.id == id).map(|h| h.rect) {
        ui.stroke_rr(r.inset(1.0), 10.0, col::ACCENT, 2.0);
    }
}

/// What a thing is called (read out when it's reached from the keyboard).
pub fn name(bar: &Bar, id: u32) -> String {
    let app = |a: &apps::App| match a.windows.len() {
        0 => format!("{}, not open", a.name),
        1 => format!("{}, open", a.name),
        n => format!("{}, {n} windows", a.name),
    };
    let title = |id: u32| pop_window(bar, id).map(apps::title).unwrap_or_default();
    match id {
        START => "Start".into(),
        SEARCH => "Search".into(),
        TRAY => "Hidden icons".into(),
        NOTIFS => match crate::unread::count() {
            0 => "Notifications".into(),
            n => format!("Notifications, {n} new"),
        },
        LANG => "Keyboard language".into(),
        QUICK => "Wi-Fi, sound and battery".into(),
        CLOCK => "Date and time".into(),
        i if more_block(i).is_some() => format!("More apps, {}", more_block(i).and_then(|b| bar.blocks.get(b)).map_or(0, |b| b.items.len().saturating_sub(b.fit.shown))),
        i if (BREAK_AT..BREAK_AT + 8).contains(&i) => "Section break".into(),
        i if (APP..APP + 900).contains(&i) => bar.apps.list.get((i - APP) as usize).map(app).unwrap_or_default(),
        i if (POP_APP..POP_APP + 1000).contains(&i) || (POP_MEMBER..POP_MEMBER + 100).contains(&i) => grid_app(bar, i).as_ref().map(app).unwrap_or_default(),
        i if (GROUP..GROUP + 100).contains(&i) => bar.apps.groups.get((i - GROUP) as usize).map(|g| format!("Collection {}", g.name)).unwrap_or_default(),
        i if (WIDGET..WIDGET + 500).contains(&i) => bar.placed.get((i - WIDGET) as usize).and_then(|p| nookly_core::barcfg::def(&p.id)).map(|d| d.name.to_string()).unwrap_or_default(),
        i if (TRAY_ICON..TRAY_ICON + 200).contains(&i) => crate::tray::icons().get((i - TRAY_ICON) as usize).map(|t| t.tip.clone()).unwrap_or_default(),
        POP_OPEN | SUB_OPEN => "New window".into(),
        i if (POP_CLOSE..POP_CLOSE + 100).contains(&i) || (SUB_CLOSE..SUB_CLOSE + 100).contains(&i) => format!("Close {}", title(i)),
        i if (POP_ROW..POP_ROW + 100).contains(&i) || (SUB_ROW..SUB_ROW + 100).contains(&i) => title(i),
        FULL_VIEW => "Widget".into(),
        _ => String::new(),
    }
}

/// Where the arrows go from `from` in a row of things (their rects): the
/// next one along, or (up and down) the nearest in the next row.
pub fn key_step(rects: &[(u32, Rect)], from: Option<u32>, dx: i32, dy: i32) -> Option<u32> {
    if rects.is_empty() {
        return None;
    }
    let mut v: Vec<(u32, Rect)> = rects.to_vec();
    v.sort_by(|a, b| ((a.1.cy() / 12.0).round(), a.1.x).partial_cmp(&((b.1.cy() / 12.0).round(), b.1.x)).unwrap_or(std::cmp::Ordering::Equal));
    let Some(k) = from.and_then(|f| v.iter().position(|x| x.0 == f)) else { return Some(v[0].0) };
    if dy != 0 {
        let c = v[k].1;
        let next = v
            .iter()
            .filter(|x| (x.1.cy() - c.cy()) * dy as f32 > 8.0)
            .min_by(|a, b| {
                let d = |r: &Rect| (r.cy() - c.cy()).abs() * 4.0 + (r.cx() - c.cx()).abs();
                d(&a.1).total_cmp(&d(&b.1))
            })
            .map(|x| x.0);
        return next.or(Some(v[k].0));
    }
    let n = v.len() as i32;
    Some(v[((k as i32 + dx).rem_euclid(n)) as usize].0)
}

/// The app being dragged follows the mouse (drawn by the bar and by the
/// pop-up it came from: each shows its part).
fn draw_dragged(bar: &mut Bar, ui: &mut Ui) {
    let Some(app) = bar.dragging().and_then(|k| bar.apps.list.get(k)).cloned() else { return };
    let (mx, my) = ui.mouse;
    let r = Rect::new(mx - 14.0, my - 14.0, 28.0, 28.0);
    let old = ui.alpha;
    ui.alpha = 0.85;
    ui.fill_rr(r.inset(-4.0), 10.0, col::BTN_HOVER);
    app_icon(&mut bar.icons, ui, &app, r, &mut bar.apps);
    ui.alpha = old;
}

/// A line where a dragged app would go (centre x, the tiles' row).
fn drop_line(ui: &mut Ui, at: Rect) {
    let r = if at.w > at.h { Rect::new(at.x + 5.0, at.y - 1.5, at.w - 10.0, 3.0) } else { Rect::new(at.x - 1.5, at.y + 5.0, 3.0, at.h - 10.0) };
    ui.fill_rr(r, 1.5, col::ACCENT);
}

/// The strip's end: stop clipping, and keep only the parts of its hits
/// that show (a tile scrolled out of sight can't be hovered or clicked).
fn end_strip(ui: &mut Ui, clip: Option<Rect>, from: usize) {
    let Some(c) = clip else { return };
    ui.pop_layer();
    let mut k = from;
    while k < ui.hits.len() {
        let r = ui.hits[k].rect;
        let (x0, x1) = (r.x.max(c.x), r.r().min(c.r()));
        let (y0, y1) = if c.h > c.w { (r.y.max(c.y), r.b().min(c.b())) } else { (r.y, r.b()) };
        if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
            ui.hits.remove(k);
        } else {
            ui.hits[k].rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
            k += 1;
        }
    }
}

/// A widget: the picture the notch drew, at its size (or a smaller one).
fn draw_widget(bar: &mut Bar, ui: &mut Ui, pos: usize, small: Option<Size>, x: f32, cy: f32, w: f32) {
    let Some(mut p) = bar.placed.get(pos).cloned() else { return };
    p.size = small.unwrap_or(p.size);
    let r = bar.turn(Rect::new(x, cy - nookly_core::surfaces::FACE_H / 2.0, w, nookly_core::surfaces::FACE_H));
    let id = WIDGET + pos as u32;
    // The card is in the picture: the hover only lifts it a little.
    if ui.hovered(r) {
        ui.fill_rr(Rect::new(r.x + 1.0, r.y + 3.0, r.w - 2.0, r.h - 6.0), 11.0, col::TEXT.with_a(if bar.down == Some(id) { 0.03 } else { 0.07 }));
    }
    if bar.shape.side && !barcfg::narrow(&p.id) {
        // (None so small: its icon. Its full view has the rest.)
        if let Some(d) = barcfg::def(&p.id) {
            ui.icon(d.icon, r, 16.0, col::TEXT);
        }
    } else {
        put_face(bar, ui, &p.face(), r);
    }
    ui.hit(r, id);
}

/// The app tile under a drag that it would be dropped on (to make or
/// grow a collection).
fn drop_target(bar: &Bar, id: u32) -> bool {
    matches!(bar.drop_at(), Some(crate::Drop::Onto(i)) if i == id)
}

fn tile_state(bar: &Bar, ui: &mut Ui, t: Rect, id: u32, open: bool) {
    if drop_target(bar, id) {
        ui.fill_rr(t, 10.0, col::ACCENT.with_a(0.22));
        ui.stroke_rr(t.inset(0.5), 9.5, col::ACCENT, 1.5);
    } else if open {
        ui.fill_rr(t, 10.0, col::BTN_HOVER);
    } else {
        highlight(ui, t, id, bar.down);
    }
}

/// A number in a solid accent pill at a tile's top right (0: none).
fn badge(ui: &mut Ui, t: Rect, n: usize) {
    if n == 0 {
        return;
    }
    let label = if n > 99 { "99+".to_string() } else { n.to_string() };
    let bw = (ui.measure(&label, 9.5, Weight::Bold) + 8.0).max(15.0);
    let b = Rect::new(t.r() - bw + 1.0, t.y + 1.0, bw, 15.0);
    ui.fill_rr(b.inset(-1.5), 9.0, col::NOTCH.with_a(0.55));
    ui.fill_rr(b, 7.5, col::ACCENT);
    ui.text(&label, b, 9.5, hex(0x1A1A1A), Weight::Bold, Align::Center);
}

/// An app that wants to be looked at: a red glow behind its tile (a few
/// beats, then steady), and its dot a red bar.
fn attention_glow(bar: &Bar, ui: &mut Ui, t: Rect) {
    ui.fill_rr(t, 10.0, col::RED.with_a(0.16 + 0.22 * bar.attention_beat()));
}

/// The line under an app's icon: a dot while it's open, an accent bar while
/// it's in front, a red one when it wants to be looked at.
fn app_mark(bar: &mut Bar, ui: &mut Ui, t: Rect, app: &apps::App) {
    if app.windows.is_empty() {
        return;
    }
    // A badge the app put on its icon.
    if let Some((ver, icon)) = crate::band::badge(&app.windows) {
        if let Some(b) = bar.icons.badge(ui.g, ver, &icon) {
            let z = 15.0;
            let r = Rect::new(t.cx() + 4.0, t.cy() + 2.0, z, z);
            ui.image_rr(&b, r, 0.0);
        }
    }
    // Its progress, in the place of the line.
    if draw_progress(ui, t, &app.windows) {
        return;
    }
    let front = app.windows.contains(&bar.apps.active);
    let wants = bar.apps.wants(app);
    let w = if front || wants { 14.0 } else { 5.0 };
    let c = if wants {
        col::RED
    } else if front {
        col::ACCENT
    } else {
        col::DIM
    };
    ui.fill_rr(Rect::new(t.cx() - w / 2.0, t.b() - 3.5, w, 3.0), 1.5, c);
}

/// The progress of these windows along a tile's bottom, if there is any.
fn draw_progress(ui: &mut Ui, t: Rect, windows: &[HWND]) -> bool {
    if let Some((state, v)) = crate::band::progress(windows) {
        use crate::band::State;
        let track = Rect::new(t.x + 6.0, t.b() - 4.5, t.w - 12.0, 4.0);
        ui.fill_rr(track, 2.0, col::TEXT.with_a(0.18));
        let c = match state {
            State::Error => col::RED,
            State::Paused => col::YELLOW,
            _ => col::GREEN,
        };
        let fill = match state {
            State::Busy => {
                // Not known how much: a part of it goes to and fro.
                let k = ((ui.t * 2.4).sin() * 0.5 + 0.5) as f32;
                Rect::new(track.x + k * (track.w - 10.0), track.y, 10.0, track.h)
            }
            _ => Rect::new(track.x, track.y, (track.w * v).max(4.0), track.h),
        };
        ui.fill_rr(fill, 2.0, c);
        return true;
    }
    false
}

fn draw_apps(bar: &mut Bar, ui: &mut Ui, r: Rect, block: usize, b: &Block) {
    let fit = b.fit;
    let list: Vec<(usize, apps::App)> = b.items.iter().filter_map(|&i| Some((i, bar.apps.list.get(i)?.clone()))).collect();
    let dragging = bar.dragging();
    // The app whose menu is open stays lit.
    let menu_key = bar.menu_app();
    for (k, (i, app)) in list.iter().take(fit.shown).enumerate() {
        let i = *i;
        let t = bar.turn(Rect::new(r.x + k as f32 * (TILE + TILE_GAP), r.y, TILE, TILE));
        let id = APP + i as u32;
        let open = matches!(bar.popup, Some(Pop::App(k, _)) if k == i) || menu_key.as_deref() == Some(app.key.as_str());
        if bar.apps.wants(app) {
            attention_glow(bar, ui, t);
        }
        tile_state(bar, ui, t, id, open);
        let old = ui.alpha;
        if dragging == Some(i) {
            ui.alpha = old * 0.35;
        }
        app_icon(&mut bar.icons, ui, app, t.centered(ICON, ICON), &mut bar.apps);
        ui.alpha = old;
        if !bar.draw_turned(ui, t, &app.key) {
            app_mark(bar, ui, t, app);
        }
        ui.alpha = old;
        ui.hit(t, id);
    }
    // Where a dragged app would go: a line between the tiles.
    if let Some(crate::Drop::Between(k, true)) = bar.drop_at().filter(|_| bar.drop_block() == Some(block)) {
        drop_line(ui, bar.turn(Rect::new(r.x + k as f32 * (TILE + TILE_GAP) - TILE_GAP / 2.0, r.y, 0.0, TILE)));
    }
    let mut x = r.x + fit.shown as f32 * (TILE + TILE_GAP);
    if fit.overflow {
        let t = bar.turn(Rect::new(x, r.y, TILE, TILE));
        x += TILE + TILE_GAP;
        let id = more_id(block);
        let open = matches!(bar.popup, Some(Pop::Overflow(k, _)) if k == block);
        let rest: Vec<&apps::App> = list.iter().skip(fit.shown).map(|x| &x.1).collect();
        if rest.iter().any(|a| bar.apps.wants(a)) {
            attention_glow(bar, ui, t);
        }
        tile_state(bar, ui, t, id, open);
        if bar.settings.extra.get("bar_overflow").is_some_and(|v| v == "stack") && !rest.is_empty() {
            // Up to three of the hidden apps' icons, stacked, the group
            // centred in the tile.
            let k = rest.len().min(3);
            let (sz, dx, dy) = (18.0, 4.0, 1.5);
            let (gw, gh) = (sz + dx * (k - 1) as f32, sz + dy * (k - 1) as f32);
            let (x0, y0) = (t.cx() - gw / 2.0, t.cy() - gh / 2.0 + dy * (k - 1) as f32);
            for (j, app) in rest.iter().take(3).enumerate().rev() {
                app_icon(&mut bar.icons, ui, app, Rect::new(x0 + j as f32 * dx, y0 - j as f32 * dy, sz, sz), &mut bar.apps);
            }
        } else {
            // Three dots, drawn (a font glyph sits off centre).
            for k in -1..=1 {
                ui.circle(t.cx() + k as f32 * 5.5, t.cy(), 1.9, col::TEXT);
            }
        }
        // How many are hidden, and how far what they're doing is.
        badge(ui, t, rest.len());
        let windows: Vec<HWND> = rest.iter().flat_map(|a| a.windows.iter().copied()).collect();
        draw_progress(ui, t, &windows);
        ui.hit(t, id);
    }
    if block > 0 {
        return;
    }
    // Collections, after the apps: a tile with up to four of their icons.
    let groups = bar.apps.groups.clone();
    if !groups.is_empty() && fit.shown + fit.overflow as usize > 0 {
        x += SPACE - TILE_GAP;
    }
    for (g, grp) in groups.iter().enumerate() {
        let t = bar.turn(Rect::new(x + g as f32 * (TILE + TILE_GAP), r.y, TILE, TILE));
        let id = GROUP + g as u32;
        let open = matches!(bar.popup, Some(Pop::Group(k, _)) if k == g);
        // (Its open apps also have tiles of their own: they do the asking.)
        tile_state(bar, ui, t, id, open);
        let inner = t.centered(28.0, 28.0);
        ui.fill_rr(inner, 8.0, col::TEXT.with_a(0.10));
        for (k, app) in grp.members.iter().take(4).enumerate() {
            let (cx, cy) = ((k % 2) as f32, (k / 2) as f32);
            app_icon(&mut bar.icons, ui, app, Rect::new(inner.x + 3.0 + cx * 11.5, inner.y + 3.0 + cy * 11.5, 10.5, 10.5), &mut bar.apps);
        }
        if grp.members.iter().any(|a| !a.windows.is_empty()) {
            ui.fill_rr(Rect::new(t.cx() - 2.5, t.b() - 3.5, 5.0, 3.0), 1.5, col::DIM);
        }
        ui.hit(t, id);
    }
}

/// The apps in a block's "more apps" grid.
pub fn more_apps(bar: &Bar, block: usize) -> Vec<(usize, apps::App)> {
    let Some(b) = bar.blocks.get(block) else { return Vec::new() };
    b.items.iter().skip(b.fit.shown).take(36).filter_map(|&i| Some((i, bar.apps.list.get(i)?.clone()))).collect()
}

/// Previews (live thumbnails) for this app's windows, or a list: the
/// setting, and the list when there are more windows than fit side by side.
fn use_previews(bar: &Bar, app: &apps::App) -> bool {
    // Room inside the widest bar, with space for a bubble inside a bubble.
    let room = bar.max_bar_w() - 4.0 * crate::HOLD - 20.0;
    let fits = ((room + CARD_GAP) / (CARD_W + CARD_GAP)).floor().max(1.0) as usize;
    previews(&bar.settings) && !app.windows.is_empty() && app.windows.len() <= fits.min(6)
}

/// Size of an app's windows pop-up: a header, then previews or a list.
pub fn windows_size(bar: &Bar, app: &apps::App) -> (f32, f32) {
    if use_previews(bar, app) {
        let n = app.windows.len() as f32;
        ((n * (CARD_W + CARD_GAP) - CARD_GAP + 20.0).max(240.0), 20.0 + 34.0 + CARD_H)
    } else {
        (300.0, 20.0 + 34.0 + app.windows.len().min(8).max(1) as f32 * 36.0)
    }
}

/// A strip of `n` app icons above the bar, like a second row of it: one
/// row as wide as the bar (less room for the flares), wrapping onto more
/// rows only when there are more apps than that.
fn grid(bar: &Bar, n: usize) -> (usize, usize) {
    let room = if bar.is_free() { bar.max_bar_w() * 0.6 } else { bar.content_w() - 2.0 * crate::HOLD - 20.0 };
    let fit = ((room / CELL_W).floor() as usize).max(1);
    let cols = n.max(1).min(fit);
    (cols, n.max(1).div_ceil(cols))
}
/// Grid cells: the same tiles as on the bar (icon only, no names).
const CELL_W: f32 = TILE + 6.0;
const CELL_H: f32 = TILE + 6.0;

/// How wide a grid's bubble is from the start so the windows bubble of any
/// of its apps stands on it whole: it never has to widen while open (its
/// cells would slide under the mouse onto another app).
fn room_for_windows(bar: &Bar, list: &[apps::App]) -> f32 {
    // (A floating one stands on its own.)
    if bar.is_free() {
        return 0.0;
    }
    list.iter().map(|a| windows_size(bar, a).0 + 2.0 * crate::HOLD).fold(0.0, f32::max)
}

/// A pop-up's size (DIPs).
pub fn pop_size(bar: &Bar, pop: Pop) -> (f32, f32) {
    match pop {
        Pop::App(i, _) => bar.apps.list.get(i).map_or((240.0, 60.0), |a| windows_size(bar, a)),
        Pop::Overflow(b, _) => {
            let list: Vec<apps::App> = more_apps(bar, b).into_iter().map(|x| x.1).collect();
            let (c, r) = grid(bar, list.len());
            ((c as f32 * CELL_W + 20.0).max(room_for_windows(bar, &list)), r as f32 * CELL_H + 20.0)
        }
        Pop::Menu(_) => bar.menu.as_ref().map_or((228.0, 60.0), |m| m.size()),
        Pop::Tray(_) => {
            let n = crate::tray::icons().len();
            let (c, r) = tray_grid(n);
            ((c as f32 * TRAY_CELL + 20.0).max(180.0), r as f32 * TRAY_CELL + 20.0 + TRAY_TIP)
        }
        Pop::Widget(..) => match full_face(bar).and_then(|n| bar.faces.get(&n).cloned()) {
            Some(f) => (f.dip_w + 2.0 * FULL_PAD, f.h as f32 * f.dip_w / f.w.max(1) as f32 + 2.0 * FULL_PAD),
            None => (240.0, 80.0),
        },
        Pop::Group(g, _) => {
            let list: Vec<apps::App> = bar.apps.groups.get(g).map_or(Vec::new(), |x| x.members.clone());
            let (c, r) = grid(bar, list.len().max(1));
            ((c as f32 * CELL_W + 20.0).max(170.0).max(room_for_windows(bar, &list)), 30.0 + r as f32 * CELL_H + 20.0)
        }
    }
}

/// Ids for one window list: rows, close buttons and "New".
#[derive(Clone, Copy)]
pub struct Ids {
    pub row: u32,
    pub close: u32,
    pub open: u32,
}
pub const POP_IDS: Ids = Ids { row: POP_ROW, close: POP_CLOSE, open: POP_OPEN };
pub const SUB_IDS: Ids = Ids { row: SUB_ROW, close: SUB_CLOSE, open: SUB_OPEN };

/// A window's title, and a close button while hovered. (The row's own hit
/// goes first, so the close button, registered after it, wins.)
fn title_row(bar: &Bar, ui: &mut Ui, row: Rect, h: HWND, close_id: u32, size: f32) {
    let front = h == bar.apps.active;
    let mut inner = row.inset_xy(8.0, 0.0);
    if ui.hovered(row) {
        let x = inner.cut_right(22.0, 6.0).centered(22.0, 22.0);
        ui.icon_btn(x, glyph::CLOSE, close_id, 8.5, col::DIM, Some(col::BTN), "");
    }
    ui.text(&apps::title(h), inner, size, if front { col::TEXT } else { col::DIM }, Weight::Regular, Align::Left);
}

/// An app's windows: its name and "New", then a live preview of each
/// window (or a list of them).
pub fn draw_windows(bar: &mut Bar, ui: &mut Ui, app: &apps::App, r: Rect, ids: Ids) {
    let mut c = r.inset(10.0);
    let mut head = c.cut_top(30.0, 4.0).inset_xy(4.0, 0.0);
    app_icon(&mut bar.icons, ui, app, head.cut_left(18.0, 10.0).centered(18.0, 18.0), &mut bar.apps);
    let name = if app.name.is_empty() { "App" } else { app.name.as_str() };
    if app.launch.is_empty() {
        ui.text(name, head, 12.5, col::TEXT, Weight::Semi, Align::Left);
    } else {
        let open = head.cut_right(60.0, 0.0).centered(60.0, 24.0);
        ui.text(name, head, 12.5, col::TEXT, Weight::Semi, Align::Left);
        ui.button(open, "New", ids.open);
    }
    if app.windows.is_empty() {
        ui.text("Not open", c.cut_top(30.0, 0.0).inset_xy(6.0, 0.0), 12.0, col::DIM, Weight::Regular, Align::Left);
    } else if use_previews(bar, app) {
        for (j, &h) in app.windows.iter().enumerate() {
            let card = Rect::new(c.x + j as f32 * (CARD_W + CARD_GAP), c.y, CARD_W, CARD_H);
            let front = h == bar.apps.active;
            if ui.hovered(card) {
                ui.fill_rr(card, 12.0, col::BTN_HOVER);
            } else if front {
                ui.fill_rr(card, 12.0, col::BTN);
            }
            ui.hit(card, ids.row + j as u32);
            let mut inner = card.inset(6.0);
            title_row(bar, ui, inner.cut_top(24.0, 4.0), h, ids.close + j as u32, 11.5);
            let slot = inner;
            let iconic = crate::render::minimized(h) || unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(h).as_bool() };
            if iconic {
                // Minimized windows have no picture: the app's icon.
                ui.fill_rr(slot, 8.0, col::TEXT.with_a(0.05));
                app_icon(&mut bar.icons, ui, app, slot.centered(36.0, 36.0), &mut bar.apps);
                ui.text("Minimized", Rect::new(slot.x, slot.b() - 22.0, slot.w, 18.0), 10.0, col::FAINT, Weight::Regular, Align::Center);
            } else if crate::render::title(h).is_some() {
                crate::render::preview(ui, slot, h);
            } else {
                bar.thumb_slots.push((h, slot));
            }
        }
    } else {
        for (j, &h) in app.windows.iter().take(8).enumerate() {
            let row = c.cut_top(34.0, 2.0);
            let front = h == bar.apps.active;
            if ui.hovered(row) {
                ui.fill_rr(row, 10.0, col::BTN_HOVER);
            } else if front {
                ui.fill_rr(row, 10.0, col::BTN);
            }
            ui.hit(row, ids.row + j as u32);
            title_row(bar, ui, row.inset_xy(2.0, 0.0), h, ids.close + j as u32, 12.0);
        }
    }
}

/// A grid of app icons (the "more apps" tile's, or a collection's).
fn draw_grid(bar: &mut Bar, ui: &mut Ui, list: &[(u32, apps::App)], c: Rect) {
    let (cols, _) = grid(bar, list.len());
    // Centred (the bubble may be wider, holding a bubble grown out of it).
    let gw = cols as f32 * CELL_W;
    let c = Rect::new(c.x + ((c.w - gw) / 2.0).max(0.0), c.y, gw, c.h);
    let hot = bar.sub_app.as_ref().map(|(a, _)| a.key.clone());
    let dragging = bar.dragging().map(|k| POP_APP + k as u32);
    let drop = bar.drop_at();
    for (k, (id, app)) in list.iter().enumerate() {
        let (cx, cy) = ((k % cols) as f32, (k / cols) as f32);
        let t = Rect::new(c.x + cx * CELL_W, c.y + cy * CELL_H, CELL_W, CELL_H).centered(TILE, TILE);
        if bar.apps.wants(app) {
            attention_glow(bar, ui, t);
        }
        if drop == Some(crate::Drop::Onto(*id)) {
            ui.fill_rr(t, 10.0, col::ACCENT.with_a(0.22));
            ui.stroke_rr(t.inset(0.5), 9.5, col::ACCENT, 1.5);
        } else if ui.hovered(t) || hot.as_deref() == Some(app.key.as_str()) {
            ui.fill_rr(t, 10.0, col::BTN_HOVER);
        }
        let old = ui.alpha;
        if dragging == Some(*id) {
            ui.alpha = old * 0.35;
        }
        app_icon(&mut bar.icons, ui, app, t.centered(ICON, ICON), &mut bar.apps);
        ui.alpha = old;
        // Where a dragged app would go: a line on this cell's side.
        if let Some(crate::Drop::Between(n, false)) = drop {
            let me = bar.block_of((*id - POP_APP.min(*id)) as usize).map_or(usize::MAX, |b| b.1);
            let here = me == n;
            let after = me.wrapping_add(1) == n && k + 1 == list.len();
            if here || after {
                let side = (CELL_W - TILE) / 2.0;
                drop_line(ui, Rect::new(if here { t.x - side } else { t.r() + side }, t.y, 0.0, TILE));
            }
        }
        app_mark(bar, ui, t, app);
        ui.hit_tip(t, *id, "");
    }
}

/// A pop-up's content, in `r` (the bubble draws its shape around it).
pub fn draw_pop(bar: &mut Bar, ui: &mut Ui, pop: Pop, r: Rect) {
    bar.thumb_slots.clear();
    match pop {
        Pop::App(i, _) => {
            if let Some(app) = bar.apps.list.get(i).cloned() {
                draw_windows(bar, ui, &app, r, POP_IDS);
            }
        }
        Pop::Overflow(b, _) => {
            let list: Vec<(u32, apps::App)> = more_apps(bar, b).into_iter().map(|(i, a)| (POP_APP + i as u32, a)).collect();
            draw_grid(bar, ui, &list, r.inset(10.0));
            draw_dragged(bar, ui);
        }
        Pop::Group(g, _) => {
            let Some(grp) = bar.apps.groups.get(g).cloned() else { return };
            let mut c = r.inset(10.0);
            ui.text(&grp.name, c.cut_top(26.0, 4.0).inset_xy(6.0, 0.0), 12.5, col::TEXT, Weight::Semi, Align::Left);
            let list: Vec<(u32, apps::App)> = grp.members.iter().cloned().enumerate().map(|(k, a)| (POP_MEMBER + k as u32, a)).collect();
            draw_grid(bar, ui, &list, c);
        }
        Pop::Tray(_) => draw_tray(bar, ui, r),
        Pop::Menu(_) => crate::menu::draw(bar, ui, r),
        Pop::Widget(..) => {
            // The full view the notch drew, on whole pixels.
            let Some(name) = full_face(bar) else { return };
            match bar.faces.bitmap(ui.g, &name) {
                Some((bmp, w)) => {
                    let f = bar.faces.get(&name).cloned().unwrap_or_default();
                    let h = f.h as f32 * w / f.w.max(1) as f32;
                    let s = ui.scale;
                    let at = Rect::new(((r.cx() - w / 2.0) * s).round() / s, ((r.cy() - h / 2.0) * s).round() / s, w, h);
                    ui.image_rr(&bmp, at, 0.0);
                    ui.hit(at, FULL_VIEW);
                }
                None => ui.text("\u{2026}", r, 14.0, col::DIM, Weight::Semi, Align::Center),
            }
        }
    }
    draw_focus(bar, ui);
}

/// The app behind a grid cell id (the "more apps" grid or a collection).
pub fn grid_app(bar: &Bar, id: u32) -> Option<apps::App> {
    match id {
        i if (POP_APP..POP_APP + 1000).contains(&i) => bar.apps.list.get((i - POP_APP) as usize).cloned(),
        i if (POP_MEMBER..POP_MEMBER + 100).contains(&i) => match bar.popup {
            Some(Pop::Group(g, _)) => bar.apps.groups.get(g)?.members.get((i - POP_MEMBER) as usize).cloned(),
            _ => None,
        },
        _ => None,
    }
}

/// Open or bring forward an app: start it, bring its front window
/// forward, or (already in front) minimize it.
fn open_app(app: &apps::App, _cached: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOTOWNER, GetAncestor, GetForegroundWindow, IsIconic};
    match app.front.as_ref().or(app.windows.first()) {
        None => apps::launch(&app.launch),
        Some(&h) => {
            // The window in front right now (not the one seen at the last
            // scan, which can be out of date): if it's one of this app's
            // (or a dialog of one), minimize it; else bring the app forward.
            let front = unsafe {
                let f = GetForegroundWindow();
                let root = GetAncestor(f, GA_ROOTOWNER);
                app.windows.iter().copied().find(|&w| w == f || w == root).filter(|&w| !IsIconic(w).as_bool())
            };
            crate::dbg_log(&format!("open {}: first {:?} front {:?}", app.name, h.0, front.map(|w| w.0)));
            match front {
                Some(w) => apps::minimize(w),
                None => apps::activate(h),
            }
        }
    }
}

/// Click an app's tile. With several windows and click-to-open, list them
/// instead.
fn click_app(bar: &mut Bar, i: usize, x: f32) {
    let Some(app) = bar.apps.list.get(i).cloned() else { return };
    if app.windows.len() > 1 && !bar.hover_opens() {
        bar.toggle_pop(Pop::App(i, x));
        return;
    }
    bar.set_pop(None);
    open_app(&app, bar.apps.active);
}

/// The window behind a row or close-button id (the app's pop-up, or the
/// windows bubble grown out of a grid).
pub fn pop_window(bar: &Bar, id: u32) -> Option<HWND> {
    let (app, base) = if (SUB_ROW..SUB_OPEN).contains(&id) {
        (bar.sub_app.as_ref()?.0.clone(), if id >= SUB_CLOSE { SUB_CLOSE } else { SUB_ROW })
    } else {
        match bar.popup? {
            Pop::App(k, _) => (bar.apps.list.get(k)?.clone(), if id >= POP_CLOSE { POP_CLOSE } else { POP_ROW }),
            _ => return None,
        }
    };
    app.windows.get((id - base) as usize).copied()
}

pub fn action(bar: &mut Bar, id: u32, x: f32) {
    match id {
        START => shell::open_start(),
        SEARCH => shell::open_search(),
        TRAY => {
            if crate::tray::running() {
                let p = Pop::Tray(x);
                if bar.hover_opens() && Pop::same(bar.popup, p) {
                    bar.hover_block = None;
                } else {
                    bar.toggle_pop(p);
                }
            } else {
                shell::open_hidden_icons();
            }
        }
        i if (TRAY_ICON..TRAY_ICON + 200).contains(&i) => tray_click(bar, i, false),
        NOTIFS => {
            crate::unread::mark_seen();
            shell::open_notifications();
        }
        LANG => shell::press(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_LWIN, windows::Win32::UI::Input::KeyboardAndMouse::VK_SPACE]),
        QUICK => shell::open_quick_settings(),
        CLOCK => {
            crate::unread::mark_seen();
            shell::open_notifications();
        }
        DESKTOP => crate::menu::show_desktop(),
        i if (crate::menu::ID..crate::menu::ID + 100).contains(&i) => crate::menu::action(bar, i),
        i if more_block(i).is_some() => bar.toggle_pop(Pop::Overflow(more_block(i).unwrap_or(0), x)),
        POP_OPEN => {
            if let Some(Pop::App(i, _)) = bar.popup {
                if let Some(a) = bar.apps.list.get(i) {
                    apps::launch(&a.launch);
                }
            }
            bar.set_pop(None);
        }
        SUB_OPEN => {
            if let Some((a, _)) = bar.sub_app.clone() {
                apps::launch(&a.launch);
            }
            bar.set_pop(None);
        }
        i if (POP_ROW..POP_ROW + 100).contains(&i) || (SUB_ROW..SUB_ROW + 100).contains(&i) => {
            if let Some(h) = pop_window(bar, i) {
                apps::activate(h);
            }
            bar.set_pop(None);
        }
        i if (POP_CLOSE..POP_CLOSE + 100).contains(&i) || (SUB_CLOSE..SUB_CLOSE + 100).contains(&i) => {
            if let Some(h) = pop_window(bar, i) {
                apps::close(h);
            }
        }
        i if (POP_APP..POP_APP + 1000).contains(&i) => {
            // A "more apps" row: open it (its windows list under it).
            if let Some(app) = bar.apps.list.get((i - POP_APP) as usize).cloned() {
                bar.set_pop(None);
                open_app(&app, bar.apps.active);
            }
        }
        i if (POP_MEMBER..POP_MEMBER + 100).contains(&i) => {
            if let Some(Pop::Group(g, _)) = bar.popup {
                if let Some(app) = bar.apps.groups.get(g).and_then(|grp| grp.members.get((i - POP_MEMBER) as usize)).cloned() {
                    bar.set_pop(None);
                    open_app(&app, bar.apps.active);
                }
            }
        }
        i if (GROUP..GROUP + 100).contains(&i) => bar.toggle_pop(Pop::Group((i - GROUP) as usize, x)),
        i if (WIDGET..WIDGET + 500).contains(&i) => {
            let pos = (i - WIDGET) as usize;
            if widget_panel(bar, pos) {
                // Its bubble: a click opens it (and keeps a hover-opened one).
                let p = Pop::Widget(pos, x);
                if bar.hover_opens() && Pop::same(bar.popup, p) {
                    bar.hover_block = None;
                } else {
                    bar.toggle_pop(p);
                }
            } else if let Some(p) = nookly_core::barcfg::placed(&bar.settings).get(pos) {
                widget_click(&p.id);
            }
        }
        i if (APP..APP + 900).contains(&i) => click_app(bar, (i - APP) as usize, x),
        _ => {}
    }
}

/// The widget at this place on the bar opens its feature's full view in a
/// bubble (the others do their one thing on a click).
pub fn widget_panel(bar: &Bar, pos: usize) -> bool {
    nookly_core::barcfg::placed(&bar.settings).get(pos).is_some_and(|p| nookly_core::barcfg::full_for(&p.id).is_some())
}

/// Tell the notch which widget's full view is open (None: none).
pub fn tell_full(bar: &Bar, pos: Option<usize>) {
    if crate::DEMO.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // (Of several bars, the one that opened it closes it.)
    static OWNER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    let me = bar.hwnd.0 as isize;
    if pos.is_some() {
        OWNER.store(me, std::sync::atomic::Ordering::Relaxed);
    } else if OWNER.load(std::sync::atomic::Ordering::Relaxed) != me {
        return;
    }
    let k = pos
        .and_then(|p| nookly_core::barcfg::placed(&bar.settings).get(p).cloned())
        .and_then(|p| nookly_core::barcfg::CATALOG.iter().position(|d| d.id == p.id))
        .map_or(0, |k| k + 1);
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, RegisterWindowMessageW};
        if let Some(notch) = crate::notch_window() {
            let msg = RegisterWindowMessageW(nookly_core::surfaces::OPEN_MSG);
            let _ = PostMessageW(Some(notch), msg, windows::Win32::Foundation::WPARAM(k), windows::Win32::Foundation::LPARAM(0));
        }
    }
}

/// The open widget's full view: its face name.
fn full_face(bar: &Bar) -> Option<String> {
    match bar.popup {
        Some(Pop::Widget(k, _)) => nookly_core::barcfg::placed(&bar.settings).get(k).map(|p| nookly_core::surfaces::full_face(&p.id)),
        _ => None,
    }
}

/// Room around a full view inside its bubble.
const FULL_PAD: f32 = 12.0;

/// Where the open full view is (bar coordinates), once the notch drew it.
pub fn full_rect(bar: &Bar) -> Option<Rect> {
    let f = bar.faces.get(&full_face(bar)?)?;
    let c = bar.turn(bar.pop_content()?);
    let h = f.h as f32 * f.dip_w / f.w.max(1) as f32;
    Some(Rect::new(c.cx() - f.dip_w / 2.0, c.cy() - h / 2.0, f.dip_w, h))
}

/// The hidden icons' grid: a cell, and the line under it for the name of
/// the icon under the mouse.
const TRAY_CELL: f32 = 36.0;
const TRAY_TIP: f32 = 24.0;

/// Columns and rows for `n` icons.
fn tray_grid(n: usize) -> (usize, usize) {
    let cols = n.clamp(1, 8);
    (cols, n.max(1).div_ceil(cols))
}

thread_local! {
    /// Tray icons as bitmaps: key -> (icon version, surface generation, bitmap).
    static TRAY_BMPS: std::cell::RefCell<std::collections::HashMap<String, (u32, u32, usize, ID2D1Bitmap)>> = Default::default();
}

/// The hidden icons: every app's tray icon; the name of the one under the
/// mouse below them.
fn draw_tray(bar: &mut Bar, ui: &mut Ui, r: Rect) {
    let list = crate::tray::icons();
    if list.is_empty() {
        ui.text("No icons", r, 12.0, col::DIM, Weight::Regular, Align::Center);
        return;
    }
    let (cols, _) = tray_grid(list.len());
    // The name of the icon under the mouse on top (the icons sit right
    // above the bar, like Windows').
    let mut c = r.inset(10.0);
    let tip_r = c.cut_top(TRAY_TIP - 4.0, 4.0);
    let gw = cols as f32 * TRAY_CELL;
    let c = Rect::new(c.x + ((c.w - gw) / 2.0).max(0.0), c.y, gw, c.h);
    let mut tip = String::new();
    let s = ui.scale;
    for (k, icon) in list.iter().enumerate() {
        let cell = Rect::new(c.x + (k % cols) as f32 * TRAY_CELL, c.y + (k / cols) as f32 * TRAY_CELL, TRAY_CELL, TRAY_CELL).centered(TRAY_CELL - 4.0, TRAY_CELL - 4.0);
        let id = TRAY_ICON + k as u32;
        if ui.hovered(cell) {
            ui.fill_rr(cell, 9.0, if bar.down == Some(id) { col::BTN_HOVER.with_a(0.24) } else { col::BTN_HOVER });
            tip = icon.tip.lines().next().unwrap_or("").to_string();
        }
        if let Some((size, px)) = &icon.icon {
            let key = icon.key();
            let surf_gen = ui.g.generation;
            let gid = ui.g.id as usize;
            let cached = TRAY_BMPS.with(|m| m.borrow().get(&key).filter(|e| e.0 == icon.icon_ver && e.1 == surf_gen && e.2 == gid).map(|e| e.3.clone()));
            let bmp = cached.or_else(|| {
                let b = ui.g.make_bitmap(*size, *size, px)?;
                TRAY_BMPS.with(|m| m.borrow_mut().insert(key.clone(), (icon.icon_ver, surf_gen, gid, b.clone())));
                Some(b)
            });
            if let Some(b) = bmp {
                let z = 18.0;
                let at = Rect::new(((cell.cx() - z / 2.0) * s).round() / s, ((cell.cy() - z / 2.0) * s).round() / s, z, z);
                ui.image_rr(&b, at, 0.0);
            }
        }
        ui.hit(cell, id);
    }
    let (tip, c) = if tip.is_empty() { ("Hidden icons".to_string(), col::FAINT) } else { (tip, col::TEXT) };
    ui.text(&tip, tip_r, 11.5, c, Weight::Semi, Align::Center);
}

/// A click on a hidden icon: to its app, as Windows sends it (the app shows
/// its window, or its menu).
pub fn tray_click(bar: &mut Bar, id: u32, right: bool) {
    let list = crate::tray::icons();
    let Some(icon) = list.get((id - TRAY_ICON) as usize) else { return };
    // Where it is on the screen (apps put their menu there).
    let at = bar.hits.iter().find(|h| h.id == id).map(|h| bar.to_screen(h.rect.cx(), h.rect.y)).unwrap_or((0, 0));
    // Its menu (or window) comes: the bar waits for it, and with a menu so
    // do the icons.
    bar.hold_for_tray(icon.pid);
    if !right {
        bar.set_pop(None);
    }
    crate::tray::click(icon, right, at);
}

/// A click on a widget without a full view: what Windows has for it.
fn widget_click(id: &str) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    match id {
        "wifi" | "volume" | "battery" | "bluetooth" | "mic" => shell::open_quick_settings(),
        "clock" | "date" | "datetime" | "dayprog" | "yearprog" => {
            crate::unread::mark_seen();
            shell::open_notifications();
        }
        "media" => shell::press(&[VK_MEDIA_PLAY_PAUSE]),
        "lang" => shell::press(&[VK_LWIN, VK_SPACE]),
        "cpu" | "ram" | "net" | "disk" | "uptime" => shell::press(&[VK_CONTROL, VK_SHIFT, VK_ESCAPE]),
        "recycle" => apps::launch("shell:RecycleBinFolder"),
        "mode" => shell::toggle_dark_mode(),
        _ => {}
    }
}

/// Middle click: a new window of the app (on Now playing: play / pause).
pub fn middle(bar: &mut Bar, id: u32) {
    if (WIDGET..WIDGET + 500).contains(&id) {
        if nookly_core::barcfg::placed(&bar.settings).get((id - WIDGET) as usize).is_some_and(|p| p.id == "media") {
            shell::press(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_MEDIA_PLAY_PAUSE]);
        }
        return;
    }
    let app = match id {
        i if (APP..APP + 900).contains(&i) => bar.apps.list.get((i - APP) as usize),
        i if (POP_APP..POP_APP + 1000).contains(&i) => bar.apps.list.get((i - POP_APP) as usize),
        i if (POP_MEMBER..POP_MEMBER + 100).contains(&i) => match bar.popup {
            Some(Pop::Group(g, _)) => bar.apps.groups.get(g).and_then(|grp| grp.members.get((i - POP_MEMBER) as usize)),
            _ => None,
        },
        _ => None,
    };
    if let Some(a) = app {
        apps::launch(&a.launch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_along_and_between_rows() {
        let r = |x: f32, y: f32| Rect::new(x, y, 10.0, 10.0);
        // Two rows: 1 2 3 / 4 5.
        let v = [(2, r(20.0, 0.0)), (1, r(0.0, 0.0)), (3, r(40.0, 1.0)), (4, r(0.0, 40.0)), (5, r(22.0, 40.0))];
        assert_eq!(key_step(&v, None, 1, 0), Some(1));
        assert_eq!(key_step(&v, Some(1), 1, 0), Some(2));
        assert_eq!(key_step(&v, Some(3), 1, 0), Some(4));
        assert_eq!(key_step(&v, Some(1), -1, 0), Some(5));
        assert_eq!(key_step(&v, Some(2), 0, 1), Some(5));
        assert_eq!(key_step(&v, Some(5), 0, -1), Some(2));
        assert_eq!(key_step(&v, Some(1), 0, -1), Some(1));
        // Gone meanwhile: from the start.
        assert_eq!(key_step(&v, Some(99), 1, 0), Some(1));
        assert_eq!(key_step(&[], Some(1), 1, 0), None);
    }
}

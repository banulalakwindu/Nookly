//! The notch's styles that float free of the screen's edge: Floating (one
//! rounded pill), Islands (the clock and, beside it, an island for each
//! running thing and widget) and Bare (no background while it's closed).
//!
//! Windows' compositor draws them (comp.rs): the springs run inside DWM, and
//! here only the content is painted, when it changes. Where it can't be had
//! (Windows 10 with Liquid Glass, tests, pictures) the notch draws them
//! itself, frame by frame, as it does its other styles. Those (Full, Slim,
//! Compact, Pill and Hidden) don't come through here at all.

use super::*;
use crate::comp;

const CLOCK: u32 = 1;
const ALERT: u32 = 2;
const MORE_ISLE: u32 = 3;
const PANEL: u32 = 4;
const TIP: u32 = 5;
const DOTS: u32 = 6;
const LINE: u32 = 7;
const TOAST: u32 = 8;

/// (stiffness, damping ratio) along the edge, of the length and the depth:
/// the notch's.
const SPRINGS: comp::Springs = [(22.0, 0.8), (19.0, 0.55), (16.0, 0.62)];
/// Room around the shapes for their shadow, inside the window.
const SHADE: f32 = 14.0;
/// How long an island that ends takes to melt back into the clock.
const MELT: f64 = 0.45;
/// How long before the light behind is looked at again.
const LOOK_EVERY: f64 = 2.0;

/// The options of these styles (Settings > Notch > Appearance).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    /// From the screen's edge, and between islands.
    pub gap: f32,
    pub between: f32,
    /// Of the closed notch and the open panel, at most.
    pub radius: f32,
    /// Islands beside the clock.
    pub most: usize,
    /// How solid the background is.
    pub opacity: f32,
}

/// The settings behind them: key, name, what it is unless you say otherwise,
/// the choices, and whether only Islands has it.
type Choice = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)], bool);
pub const OPTIONS: [Choice; 4] = [
    ("notch_gap", "Distance from the edge", "8", &[("4", "Small"), ("8", "Normal"), ("12", "Large"), ("18", "Larger")], false),
    ("notch_corners", "Corners", "round", &[("round", "Round"), ("soft", "Soft"), ("square", "Square")], false),
    ("notch_between", "Gap between islands", "6", &[("3", "Small"), ("6", "Normal"), ("10", "Large"), ("16", "Larger")], true),
    ("notch_most", "Most islands at once", "4", &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6")], true),
];
pub const MOST: std::ops::RangeInclusive<usize> = 1..=6;

pub fn matches_bar(st: &Settings) -> bool {
    st.extra.get("notch_match").is_some_and(|v| v == "1")
}

pub fn shape(st: &Settings) -> Shape {
    let num = |k: &str, d: f32, lo: f32, hi: f32| st.extra.get(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(d).clamp(lo, hi);
    let mut s = Shape {
        gap: num("notch_gap", 8.0, 0.0, 24.0),
        between: num("notch_between", 6.0, 2.0, 24.0),
        radius: match st.extra.get("notch_corners").map(String::as_str) {
            Some("soft") => 12.0,
            Some("square") => 0.0,
            _ => 26.0,
        },
        most: num("notch_most", 4.0, *MOST.start() as f32, *MOST.end() as f32) as usize,
        opacity: 1.0,
    };
    let bar = crate::barcfg::shape(st);
    // (Its Notch style has no gap or corners to copy.)
    if matches_bar(st) && bar.style != crate::barcfg::Style::Notch {
        s.gap = bar.gap;
        s.radius = if bar.radius >= bar.height / 2.0 { 26.0 } else { bar.radius };
        s.opacity = bar.opacity;
    }
    s
}

/// What's in a shape.
#[derive(Clone, Debug)]
enum What {
    Closed,
    Clock,
    Item(ShownItem),
    More(usize),
    /// A short alert: a symbol, a bar or a word, and the value.
    Pill(Widget),
    /// What's in use: the microphone, the camera.
    Dots(Vec<Color>),
    Panel,
    Toast,
    Line,
}

#[derive(Clone, Debug)]
struct Isle {
    key: u32,
    rect: Rect,
    what: What,
    /// No background.
    plain: bool,
    /// How far below the row it hangs (0: it's in it).
    off: f32,
}

/// What an island opens: its own view alone, without the other panels.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Card {
    key: u32,
    pub(super) id: String,
    pub(super) src: FullSrc,
    pub(super) module: usize,
}

/// A card's margins, and the row with its name.
const CARD_PAD: f32 = 16.0;
const CARD_HEAD: f32 = 24.0;
/// How near the screen's edge the mouse counts as pushed against it.
const AT_EDGE: f32 = 3.0;
/// The alerts short enough to be a pill in the row.
const PILLS: [&str; 10] = ["volume", "brightness", "power", "net", "caps", "lang", "bt", "copy", "notes", "privacy"];

/// A short alert as a pill: its word (`label`), its value, and what's left
/// of that on a side edge (`short`). None: it has more to say than that.
pub(super) fn pill(t: &Toast) -> Option<Widget> {
    if !PILLS.contains(&t.key) || !t.actions.is_empty() {
        return None;
    }
    let (label, value, short) = match t.key {
        "volume" if t.sub == "Muted" => ("", "Muted", "Off"),
        "volume" | "brightness" if !t.right.is_empty() => ("", t.right.as_str(), t.right.as_str()),
        "brightness" => ("Brightness", "Can't be changed", "\u{2013}"),
        "power" => (t.title.as_str(), t.right.as_str(), t.right.as_str()),
        "caps" => (t.title.as_str(), t.sub.as_str(), t.sub.as_str()),
        "lang" => (t.title.as_str(), t.right.as_str(), t.right.as_str()),
        "bt" => (t.title.as_str(), t.sub.as_str(), if t.sub == "Connected" { "On" } else { "Off" }),
        _ => ("", t.title.as_str(), ""),
    };
    let mut w = Widget::new("alert", "Alert", t.icon, t.color, value).label(label).short(short);
    // (A bar for a level you set; the battery's is its percentage.)
    if let Some(p) = t.progress.filter(|_| matches!(t.key, "volume" | "brightness")) {
        w = w.ring(p);
    }
    Some(w)
}

/// The panel nearest to what an item shows (by its title; empty: none).
pub(super) fn near_panel(id: &str) -> &'static str {
    match id {
        "cpu" | "ram" | "net" | "system" | "uptime" | "disk" => "System Monitor",
        "wifi" | "bluetooth" | "mic" => "Toggles",
        "battery" => "Health",
        "meeting" => "Calendar",
        _ => crate::barcfg::panel_for(id).unwrap_or(""),
    }
}

/// What the notch keeps for these styles.
#[derive(Default)]
pub struct Free {
    /// Set up for them, and for which.
    on: bool,
    style: Option<NotchStyle>,
    stage: Option<comp::Stage>,
    /// The compositor can't be had.
    failed: bool,
    /// Where the notch's window takes the mouse now.
    caught: Option<(RECT, Vec<(Rect, f32)>)>,
    /// The shapes as laid out, and those melting away (until then).
    isles: Vec<Isle>,
    leaving: Vec<(Isle, f64)>,
    /// One of them is gone: to be taken away.
    pub(super) gone: bool,
    /// Drawn by the notch itself: (key, [middle along, length, depth], their
    /// speeds).
    springs: Vec<(u32, [f32; 3], [f32; 3])>,
    /// Islands: what runs, in your order, with its id.
    items: Vec<(String, ShownItem)>,
    /// The card that's open (None with the notch open: all the panels).
    pub(super) card: Option<Card>,
    /// The middle of the island it hangs from.
    mid: f32,
    /// How long the clock's island was when it was last closed.
    clock_w: f32,
    /// The closed notch, or the islands' row, as it is when nothing makes it
    /// step aside.
    row: Vec<Isle>,
    /// Working that out.
    pub(super) as_closed: bool,
    /// The side of the clock each island is on (true: right, or below).
    sides: Vec<(String, bool)>,
    /// How wide what each live activity shows is (by its module).
    live_w: Vec<(usize, f32)>,
    /// Resting on "+N": all of them.
    all: bool,
    /// Just out of "+N": nothing opens before this.
    calm: f64,
    /// Much going on behind (text, a busy picture): Bare's text gets a
    /// thicker backing.
    busy: bool,
    /// Bright behind (Bare: dark text; Liquid Glass: light glass).
    looked: f64,
    /// (Tests.) The islands are the test's own.
    #[cfg(feature = "selftest")]
    held: bool,
    /// Where the last tooltip was drawn.
    pub tip: Option<Rect>,
}

fn key_of(id: &str) -> u32 {
    id.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) | 0x8000_0000
}

/// The middles of `lens` side by side (`gap` between), the one at `main`
/// around `c`, all inside `span` (`pad` from its ends) if they fit. None:
/// there's no room for that one.
pub fn seats(lens: &[f32], main: usize, c: f32, gap: f32, span: f32, pad: f32) -> Vec<Option<f32>> {
    let mut out = vec![None; lens.len()];
    let Some(&own) = lens.get(main) else { return out };
    let whole = lens.iter().sum::<f32>() + gap * (lens.len() - 1) as f32;
    let before = lens[..main].iter().sum::<f32>() + gap * main as f32;
    let left = c - own / 2.0;
    // All of them, moved in from the ends; or as many as there's room for.
    let left = if whole <= span - 2.0 * pad {
        (left - before).clamp(pad, span - pad - whole) + before
    } else {
        // (Too big for the edge, it's in the middle of it.)
        let mid = (span - own) / 2.0;
        left.clamp(pad.min(mid), (span - pad - own).max(mid))
    };
    out[main] = Some(left + own / 2.0);
    let mut x = left;
    for k in (0..main).rev() {
        x -= gap + lens[k];
        if x < pad - 0.01 {
            break;
        }
        out[k] = Some(x + lens[k] / 2.0);
    }
    let mut x = left + own;
    for k in main + 1..lens.len() {
        if x + gap + lens[k] > span - pad + 0.01 {
            break;
        }
        out[k] = Some(x + gap + lens[k] / 2.0);
        x += gap + lens[k];
    }
    out
}

/// Which side of the clock each one goes (true: right), so that both are as
/// long as their lengths allow. One that's there already (`was`) stays on its
/// side, unless that leaves the row lopsided; a new one goes on the shorter.
pub fn balance(lens: &[f32], was: &[Option<bool>]) -> Vec<bool> {
    let sum = |s: &[bool]| lens.iter().zip(s).map(|(l, r)| if *r { *l } else { -*l }).sum::<f32>();
    let known = |k: usize| was.get(k).copied().flatten();
    let mut d: f32 = (0..lens.len()).filter_map(|k| known(k).map(|r| if r { lens[k] } else { -lens[k] })).sum();
    let keep: Vec<bool> = (0..lens.len())
        .map(|k| {
            known(k).unwrap_or_else(|| {
                let right = d <= 0.0;
                d += if right { lens[k] } else { -lens[k] };
                right
            })
        })
        .collect();
    let bear = if was.iter().any(Option::is_some) { 48.0 } else { 4.0 };
    if lens.len() < 2 || lens.len() > 10 || sum(&keep).abs() <= bear {
        return keep;
    }
    // (Of the evenest, the one that moves the fewest.)
    let moved = |s: &[bool]| s.iter().zip(&keep).filter(|(a, b)| a != b).count() as f32;
    let cost = |s: &[bool]| sum(s).abs() + 6.0 * moved(s);
    let best = (0..1u32 << lens.len()).map(|m| (0..lens.len()).map(|k| m >> k & 1 == 1).collect::<Vec<bool>>()).min_by(|a, b| cost(a).total_cmp(&cost(b)));
    best.filter(|b| sum(b).abs() + bear < sum(&keep).abs() || bear < 10.0).unwrap_or(keep)
}

impl App {
    /// One of these styles is on (stepping aside or not).
    pub(super) fn is_free(&self) -> bool {
        self.settings.style.free() && self.dock_x.is_none()
    }

    /// The compositor draws it.
    pub(super) fn free_live(&self) -> bool {
        self.free.stage.is_some()
    }

    /// How far the closed or open notch is from the edge.
    pub(super) fn edge_gap(&self) -> f32 {
        if self.is_free() { shape(&self.settings).gap } else { 0.0 }
    }

    /// The window's size (DIPs) for the style: islands need room beside the
    /// open panel.
    pub(super) fn canvas_for(&self, room: (f32, f32)) -> (f32, f32) {
        if !self.is_free() {
            return (CANVAS_W, CANVAS_H);
        }
        let deep = self.edge_gap();
        // (Islands: the cards hang below the row.)
        let below = shape(&self.settings).between + SHADE;
        let (w, h) = match (self.settings.style, self.edge().vertical()) {
            (NotchStyle::Islands, false) => (1160.0, CANVAS_H + deep + 34.0 + below),
            (NotchStyle::Islands, true) => (CANVAS_W + deep + 46.0 + below, 760.0),
            (_, false) => (CANVAS_W, CANVAS_H + deep),
            (_, true) => (CANVAS_W, CANVAS_H + 2.0 * SHADE),
        };
        (w.min(room.0.max(CANVAS_W)), h.min(room.1.max(CANVAS_H)))
    }

    /// Set up what the style is drawn with, or put it away.
    pub(super) fn sync_free(&mut self) {
        let on = self.is_free();
        if !on && !self.free.on {
            return;
        }
        let testing = crate::modules::agents::ISOLATED.load(std::sync::atomic::Ordering::Relaxed);
        let live = on && !testing && !self.free.failed && !PLAIN.load(std::sync::atomic::Ordering::Relaxed) && (self.free_theme() != "glass" || comp::live_glass());
        let style = Some(self.settings.style);
        if on == self.free.on && live == self.free_live() {
            // (Islands need more room than the others.)
            if style != std::mem::replace(&mut self.free.style, style) {
                self.place();
            }
            return;
        }
        self.free = Free { on, style, failed: self.free.failed, looked: -10.0, ..Default::default() };
        if live {
            let _ = comp::LOG.set(|s| dlog(s));
            comp::register();
            self.free.stage = comp::Stage::new();
            self.free.failed = self.free.stage.is_none();
        }
        self.backdrop = None;
        self.place();
        self.sync_glass_probe();
        self.mascot_drawn = None;
        self.closed_drawn = None;
    }

    fn no_stage(&mut self, e: windows::core::Error) {
        dlog(format!("compositor: {e}"));
        self.free.failed = true;
        self.sync_free();
        self.request_frame();
    }

    /// The theme's key: the taskbar's, if the notch is to match it.
    pub(super) fn free_theme(&self) -> String {
        if self.is_free() && matches_bar(&self.settings) { crate::barcfg::theme_key(&self.settings) } else { self.settings.theme.clone() }
    }

    /// The compositor's window: with the notch's, right under it.
    pub(super) fn place_stage(&mut self) {
        self.free.caught = None;
        let r = self.window_rect();
        let (hwnd, on) = (self.hwnd, !self.hidden);
        if let Some(s) = self.free.stage.as_mut() {
            s.place(r, hwnd);
            s.show(on);
        }
    }

    pub(super) fn raise_stage(&self) {
        if let Some(s) = &self.free.stage {
            unsafe {
                let _ = SetWindowPos(s.hwnd, Some(self.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn window_rect(&self) -> RECT {
        RECT { left: self.origin.0, top: self.origin.1, right: self.origin.0 + self.gfx.pw, bottom: self.origin.1 + self.gfx.ph }
    }

    pub(super) fn has_isles(&self) -> bool {
        self.settings.style == NotchStyle::Islands && self.dock_x.is_none()
    }

    /// Islands: what runs, in your order (see refresh_shown).
    pub(super) fn set_isles(&mut self, items: Vec<(String, ShownItem)>) {
        #[cfg(feature = "selftest")]
        if self.free.held {
            return;
        }
        self.free.items = items;
    }

    pub(super) fn isle_items(&self) -> Vec<ShownItem> {
        self.free.items.iter().map(|i| i.1.clone()).collect()
    }

    pub(super) fn isle_ids(&self) -> Vec<String> {
        self.free.items.iter().map(|i| i.0.clone()).collect()
    }

    /// The closed clock's length (Islands).
    pub(super) fn clock_len(&self) -> f32 {
        let sec = if self.settings.seconds { SECONDS_W } else { 0.0 };
        if self.edge().vertical() {
            return 62.0 + sec / 2.0;
        }
        match self.mascot_side() {
            Some(1) => 100.0 + sec,
            Some(_) => 142.0 + sec,
            None => 72.0 + sec,
        }
    }

    fn isle_len(&mut self, it: &ShownItem) -> f32 {
        if self.edge().vertical() {
            return 62.0;
        }
        match it {
            ShownItem::Live(m) => self.free.live_w.iter().find(|l| l.0 == *m).map_or(84.0, |l| (l.1 + 27.0).ceil().clamp(56.0, 150.0)),
            ShownItem::W(w, _) => (24.0 + 23.0 + self.gfx.measure(&w.value, 13.0, Weight::Semi)).ceil().clamp(48.0, 150.0),
        }
    }

    fn pill_len(&mut self, w: &Widget) -> f32 {
        if self.edge().vertical() {
            return if w.short.is_empty() { 40.0 } else { 62.0 };
        }
        let value = self.gfx.measure(&w.value, 13.0, Weight::Semi);
        let word = match w.ring {
            Some(_) => 60.0,
            None if w.label.is_empty() => 0.0,
            None => self.gfx.measure(&w.label, 13.0, Weight::Regular).min(130.0) + 7.0,
        };
        // (As wide for 5% as for 100%: it doesn't twitch as you turn it.)
        let value = if w.ring.is_some() { value.max(self.gfx.measure("100%", 13.0, Weight::Semi)) } else { value };
        (24.0 + 24.0 + word + value).ceil().clamp(48.0, 280.0)
    }

    /// A shape `along` x `depth` around `c` on the edge, off it by the gap.
    pub(super) fn free_rect(&self, c: f32, along: f32, depth: f32) -> Rect {
        self.free_rect_off(c, along, depth, 0.0)
    }

    fn free_rect_off(&self, c: f32, along: f32, depth: f32, off: f32) -> Rect {
        let (cw, ch) = self.canvas;
        let g = self.edge_gap() + off;
        match self.edge() {
            Edge::Top => Rect::new(c - along / 2.0, g, along, depth),
            Edge::Bottom => Rect::new(c - along / 2.0, ch - g - depth, along, depth),
            Edge::Left => Rect::new(g, c - along / 2.0, depth, along),
            Edge::Right => Rect::new(cw - g - depth, c - along / 2.0, depth, along),
        }
    }

    /// Where everything goes now; and the size of the main one.
    fn free_layout(&mut self) -> (Vec<Isle>, (f32, f32, f32)) {
        if self.has_isles() {
            // (While it's open too: the islands stay, and stay true.)
            if self.mode() != Mode::Collapsed {
                self.refresh_shown();
            }
            self.check_card();
        }
        let target = self.target();
        let (along, depth, _) = target;
        let mode = self.mode();
        let closed = mode == Mode::Collapsed;
        let bare = self.settings.style == NotchStyle::Bare;
        let vertical = self.edge().vertical();
        let span = if vertical { self.canvas.1 } else { self.canvas.0 };
        let seat = |along: f32, c: f32| c.clamp(along / 2.0 + SHADE, (span - along / 2.0 - SHADE).max(along / 2.0 + SHADE));
        if closed && self.look() == NotchStyle::Pill {
            // Stepping aside: a thin line. (Pushing the mouse against the
            // edge above what was there brings it back.)
            self.free.as_closed = true;
            let (long, depth, _) = self.target();
            self.free.row = if self.has_isles() { self.isles_row(span, depth) } else { vec![Isle { key: CLOCK, rect: self.free_rect(seat(long, self.anchor), long, depth), what: What::Closed, plain: bare, off: 0.0 }] };
            self.free.as_closed = false;
            let r = self.free_rect(self.anchor, along, 5.0);
            return (vec![Isle { key: if bare { LINE } else { CLOCK }, rect: r, what: What::Line, plain: bare, off: 0.0 }], target);
        }
        if !self.has_isles() {
            let what = match mode {
                Mode::Expanded => What::Panel,
                Mode::Toast => What::Toast,
                Mode::Collapsed => What::Closed,
            };
            // (Bare opens into a shape of its own.)
            let key = if bare && !closed { PANEL } else { CLOCK };
            let v = vec![Isle { key, rect: self.free_rect(seat(along, self.anchor), along, depth), what, plain: bare && closed, off: 0.0 }];
            if closed {
                self.free.row = v.clone();
            }
            return (v, target);
        }
        let depth0 = if vertical { 46.0 } else { 34.0 };
        let mut isles = self.isles_row(span, depth0);
        self.free.row = isles.clone();
        // A card, all the panels or an alert with more to say: below the
        // row, under what it belongs to. The row stays as it is.
        let hangs = match mode {
            Mode::Expanded => Some((PANEL, What::Panel, self.free.card.as_ref().map_or(CLOCK, |c| c.key))),
            Mode::Toast => Some((TOAST, What::Toast, CLOCK)),
            Mode::Collapsed => None,
        };
        if let Some((key, what, under)) = hangs {
            // (Its island is under "+N" now: it stays where it was.)
            if let Some(i) = isles.iter().find(|i| i.key == under) {
                self.free.mid = if vertical { i.rect.cy() } else { i.rect.cx() };
            }
            let off = depth0 + shape(&self.settings).between;
            isles.push(Isle { key, rect: self.free_rect_off(seat(along, self.free.mid), along, depth, off), what, plain: false, off });
        }
        (isles, target)
    }

    /// The clock, exactly at its place, and the islands on both sides of it.
    fn isles_row(&mut self, span: f32, depth: f32) -> Vec<Isle> {
        let vertical = self.edge().vertical();
        let gap = shape(&self.settings).between;
        let most = if self.free.all { usize::MAX } else { shape(&self.settings).most };
        let items: Vec<(String, ShownItem)> = self.free.items.iter().filter(|i| !i.0.is_empty()).cloned().collect();
        let alert = self.free.items.iter().find(|i| i.0.is_empty()).and_then(|i| if let ShownItem::W(w, _) = &i.1 { Some(w.clone()) } else { None });
        let alert = alert.map(|w| (ALERT, String::new(), self.pill_len(&w), What::Pill(w)));
        let dots = self.indicators();
        let dots = (!dots.is_empty()).then(|| (DOTS, ".".to_string(), dots.len() as f32 * 13.0 + 15.0, What::Dots(dots)));
        // (The mascot goes when something opens: the clock keeps the room it
        // had, or the row would move under the mouse.)
        let mut clock = self.clock_len();
        if self.mode() == Mode::Collapsed {
            self.free.clock_w = clock;
        } else if !vertical && self.free.clock_w > 0.0 {
            clock = self.free.clock_w;
        }
        let mut lens: Vec<f32> = items.iter().take(most).map(|i| self.isle_len(&i.1)).collect();
        // As many as there's room for (beside a full screen width, that's
        // all of them), the rest behind "+N".
        let usual = shape(&self.settings).most;
        let list = loop {
            let hidden = items.len() - lens.len();
            let mut v: Vec<(u32, String, f32, What)> = lens.iter().zip(&items).map(|(l, i)| (key_of(&i.0), i.0.clone(), *l, What::Item(i.1.clone()))).collect();
            if hidden > 0 {
                // (Among those that always stay: it doesn't change sides as
                // it opens and closes.)
                v.insert(usual.min(v.len()), (MORE_ISLE, "+".into(), if vertical { 34.0 } else { 40.0 }, What::More(hidden)));
            }
            v.extend(dots.clone());
            let long = v.iter().map(|i| i.2 + gap).sum::<f32>() + clock + alert.as_ref().map_or(0.0, |a| a.2 + gap);
            if long <= span - 2.0 * SHADE || lens.pop().is_none() {
                break v;
            }
        };
        let was = |id: &str, a: &App| a.free.sides.iter().find(|s| s.0 == id).map(|s| s.1);
        let known: Vec<Option<bool>> = list.iter().map(|i| was(&i.1, self)).collect();
        let long: Vec<f32> = list.iter().map(|i| i.2 + gap).collect();
        let mut sides = balance(&long, &known);
        let mut list = list;
        // An alert goes outside, on the shorter side: nothing else moves.
        if let Some(a) = alert {
            let d: f32 = long.iter().zip(&sides).map(|(l, r)| if *r { *l } else { -*l }).sum();
            sides.push(was("", self).unwrap_or(d <= 0.0));
            list.push(a);
        }
        self.free.sides = list.iter().zip(&sides).map(|(i, s)| (i.1.clone(), *s)).collect();
        let mut row: Vec<(u32, f32, What)> = Vec::with_capacity(list.len() + 1);
        for (i, _) in list.iter().zip(&sides).filter(|x| !*x.1).rev() {
            row.push((i.0, i.2, i.3.clone()));
        }
        let at = row.len();
        row.push((CLOCK, clock, What::Clock));
        for (i, _) in list.iter().zip(&sides).filter(|x| *x.1) {
            row.push((i.0, i.2, i.3.clone()));
        }
        let lens: Vec<f32> = row.iter().map(|r| r.1).collect();
        let seats = seats(&lens, at, self.anchor, gap, span, SHADE);
        row.into_iter().zip(seats).filter_map(|((key, len, what), c)| Some(Isle { key, rect: self.free_rect(c?, len, depth), what, plain: false, off: 0.0 })).collect()
    }

    // ------------------------------------------------------------ the cards

    /// The open card, while that's what the notch shows.
    pub(super) fn card(&self) -> Option<&Card> {
        self.free.card.as_ref().filter(|_| self.mode() == Mode::Expanded && self.has_isles() && self.onboarding.is_none() && !self.drag_files)
    }

    /// Closed, or its island is gone (switched off, or it ended while the
    /// mouse is elsewhere): no card.
    fn check_card(&mut self) {
        let Some(c) = &self.free.card else { return };
        if self.mode() != Mode::Expanded {
            self.free.card = None;
            return;
        }
        let there = self.free.items.iter().any(|i| i.0 == c.id);
        let off = !self.settings.layout.contains(&c.id) && !there;
        if off || !there && !self.hover && self.keyboard.is_none() {
            self.free.card = None;
            self.expanded = false;
            if self.keyboard.is_some() {
                self.release_keyboard();
            }
        }
    }

    /// Where an item's own view comes from: the feature itself, its panel,
    /// or a view made for the widget (the taskbar's bubbles show the same).
    fn view_for(&self, id: &str, it: &ShownItem) -> Option<(FullSrc, usize)> {
        let own = self.modules.iter().position(|m| m.full_size(id).is_some());
        let panel = |m: usize| (m < self.modules.len() && self.modules[m].has_tab() && self.modules[m].title() != "Widgets").then_some((FullSrc::Panel, m));
        match it {
            ShownItem::Live(m) => own.map(|m| (FullSrc::Module, m)).or(panel(*m)),
            ShownItem::W(_, m) => match crate::barcfg::panel_for(id) {
                Some(t) => self.modules.iter().position(|m| m.title() == t).map(|m| (FullSrc::Panel, m)),
                None => own.map(|m| (FullSrc::Module, m)).or(crate::fullviews::size(id).map(|_| (FullSrc::BuiltIn, 0))).or(panel(*m)),
            },
        }
    }

    /// The panel its button opens in the full notch, if that's on.
    fn card_panel(&self, c: &Card) -> Option<usize> {
        let title = if c.src == FullSrc::Panel { self.modules[c.module].title() } else { near_panel(&c.id) };
        self.tab_list().into_iter().find(|&i| self.modules[i].title() == title)
    }

    /// How big the open card is (upright).
    pub(super) fn card_size(&self) -> Option<(f32, f32)> {
        let c = self.card()?;
        Some(match c.src {
            FullSrc::Panel => {
                let (w, h) = self.modules[c.module].size();
                // (The widest ones have a little more room in the notch.)
                let w = if w >= crate::modules::PANEL.0 { w.max(580.0) } else { w };
                ((w + 2.0 * CARD_PAD).min(CANVAS_W - 40.0), h.clamp(40.0, TALL_PANEL) + 10.0 + CARD_HEAD + 8.0 + 14.0)
            }
            FullSrc::Module => self.modules[c.module].full_size(&c.id).unwrap_or((360.0, 180.0)),
            FullSrc::BuiltIn => crate::fullviews::size(&c.id).unwrap_or((360.0, 180.0)),
        })
    }

    fn draw_card(&mut self, r: Rect, t: f64) {
        let Some(c) = self.card().cloned() else { return };
        let to = self.card_panel(&c);
        let mouse = self.mouse;
        let base = self.gfx.alpha;
        self.gfx.alpha = base * self.switch_alpha(t);
        let button = Rect::new(r.r() - 12.0 - CARD_HEAD, r.y + 10.0, CARD_HEAD, CARD_HEAD);
        match c.src {
            FullSrc::Panel => {
                let m = &self.modules[c.module];
                let (icon, tint, name) = (m.icon(), m.accent(), panel_name(m.title()));
                let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: c.module, mouse, t };
                let mut head = Rect::new(r.x + CARD_PAD, button.y, button.x - r.x - CARD_PAD - 8.0, CARD_HEAD);
                ui.icon(icon, head.cut_left(18.0, 8.0), 14.0, tint);
                ui.text(name, head, 13.0, col::TEXT, Weight::Semi, Align::Left);
                let top = 10.0 + CARD_HEAD + 8.0;
                self.modules[c.module].draw(&mut ui, Rect::new(r.x + CARD_PAD, r.y + top, r.w - 2.0 * CARD_PAD, r.h - top - 14.0));
            }
            src => {
                let values = if src == FullSrc::BuiltIn {
                    self.face_info.refresh(crate::time::unix_now());
                    self.notch_items().1.into_iter().map(|x| x.0).collect()
                } else {
                    Vec::new()
                };
                // (Room for the button, at the end of its first row.)
                crate::fullviews::CORNER.set(if to.is_some() { CARD_HEAD + 4.0 } else { 0.0 });
                let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: CARD_HIT, mouse, t };
                if src == FullSrc::Module {
                    self.modules[c.module].draw_full(&c.id, &mut ui, r);
                } else {
                    crate::fullviews::draw(&mut ui, r, &c.id, &self.face_info, &values, &self.settings);
                }
                crate::fullviews::CORNER.set(0.0);
            }
        }
        if to.is_some() {
            let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: APP_HIT, mouse, t };
            ui.icon_btn(button, "\u{E740}", OPEN_FULL, 11.0, col::DIM, None, "Open in the full notch");
        }
        self.gfx.alpha = base;
    }

    /// A click in a card whose view isn't a panel.
    pub(super) fn card_click(&mut self, hit: u32) {
        let Some(c) = self.card().cloned() else { return };
        if c.src == FullSrc::Module {
            self.call(c.module, |m, ctx| m.full_action(&c.id, hit, ctx));
            return;
        }
        match crate::fullviews::action(&c.id, hit, &mut self.settings) {
            crate::fullviews::Act::Saved => {
                self.settings.save();
                self.face_info.settings(&self.settings);
            }
            crate::fullviews::Act::Panel(title) => {
                if let Some(i) = self.tab_list().into_iter().find(|&i| self.modules[i].title() == title) {
                    self.open_whole(Some(i));
                }
            }
            crate::fullviews::Act::None => {}
        }
        self.face_info.stale();
    }

    /// From the card to the same thing in the full notch.
    pub(super) fn card_to_panel(&mut self) {
        if let Some(i) = self.card().cloned().and_then(|c| self.card_panel(&c)) {
            self.open_whole(Some(i));
            self.remember_tab();
        }
    }

    /// The full notch, with all the panels: on this one, or the last.
    fn open_whole(&mut self, tab: Option<usize>) {
        let tabs = self.tab_list();
        let to = tab.filter(|i| tabs.contains(i)).or_else(|| self.remembered_tab()).or_else(|| tabs.first().copied());
        self.leave_view();
        self.free.card = None;
        if let Some(i) = to {
            self.tab = i;
        }
        self.fresh_view();
    }

    /// What's open goes: nothing is typed there any more.
    fn leave_view(&mut self) {
        let m = self.free.card.as_ref().map_or(self.tab, |c| c.module);
        if self.expanded && m < self.modules.len() {
            self.modules[m].blur();
        }
    }

    /// Something else is open now: it fades in (it doesn't slide).
    fn fresh_view(&mut self) {
        self.shown = (self.tab, false);
        self.prev_shown = self.shown;
        self.switch_t = self.t();
        self.more_open = false;
        self.request_frame();
    }

    /// This feature has an island that's switched on (its panel can be off),
    /// or its card is open: it runs.
    pub(super) fn isle_uses(&self, i: usize) -> bool {
        if self.settings.style != NotchStyle::Islands {
            return false;
        }
        if self.free.card.as_ref().is_some_and(|c| c.src != FullSrc::BuiltIn && c.module == i) {
            return true;
        }
        let (l, m) = (&self.settings.layout, &self.modules[i]);
        let title = m.title();
        let id = m.live_id();
        // (The prayer countdown is on for everyone until they switch the
        // feature off: that has to be enough. The widget is a choice.)
        !id.is_empty() && id != "prayer" && l.contains(id)
            || title == "Weather" && l.contains("weather")
            || l.picked.iter().any(|p| crate::barcfg::def(p).is_some_and(|d| !d.feature.is_empty() && d.feature == title))
    }

    /// It can be on the closed notch: its panel is on, or its island is.
    pub(super) fn on_notch(&self, i: usize) -> bool {
        self.enabled(i) || self.isle_uses(i)
    }

    /// Lay it out, and move it (unless the compositor does). Returns how far
    /// there is to go.
    pub(super) fn step_free(&mut self, dt: f32) -> f32 {
        let t = self.t();
        let (isles, target) = self.free_layout();
        (self.cur, self.vel) = (target, (0.0, 0.0, 0.0));
        let still = reduce_motion(&self.settings);
        let n = self.free.leaving.len();
        self.free.leaving.retain(|l| l.1 > t && !isles.iter().any(|i| i.key == l.0.key));
        self.free.gone |= self.free.leaving.len() < n;
        if !still {
            let old: Vec<Isle> = self.free.isles.iter().filter(|o| !isles.iter().any(|i| i.key == o.key)).cloned().collect();
            self.free.leaving.extend(old.into_iter().map(|o| (o, t + MELT)));
        }
        self.free.isles = isles;
        if self.free_live() {
            return 0.0;
        }
        let vertical = self.edge().vertical();
        let goal = |r: Rect| if vertical { [r.cy(), r.h, r.w] } else { [r.cx(), r.w, r.h] };
        let clock = self.free.isles.iter().find(|i| i.key == CLOCK).or(self.free.isles.first()).map_or(0.0, |i| goal(i.rect)[0]);
        // (What hangs below the row comes out of its island, and goes back.)
        let hung = |i: &Isle| i.off > 0.0;
        let goals: Vec<(u32, [f32; 3], bool)> = self
            .free
            .isles
            .iter()
            .map(|i| (i.key, goal(i.rect), hung(i)))
            .chain(self.free.leaving.iter().map(|l| {
                let g = goal(l.0.rect);
                (l.0.key, if hung(&l.0) { [g[0], g[1] * 0.4, 0.0] } else { [clock, 0.0, g[2] * 0.6] }, hung(&l.0))
            }))
            .collect();
        let n = ((dt * 240.0).ceil() as usize).clamp(1, 32);
        let h = dt / n as f32;
        let mut far = 0.0f32;
        let first = self.free.springs.is_empty();
        let mut next = Vec::with_capacity(goals.len());
        let mid = self.free.mid;
        for (key, g, hung) in goals {
            let was = self.free.springs.iter().find(|s| s.0 == key).copied();
            let (_, mut x, mut v) = was.unwrap_or((key, if first { g } else if hung { [mid, 60.0, 6.0] } else { [clock, g[2], g[2]] }, [0.0; 3]));
            if still {
                (x, v) = (g, [0.0; 3]);
            }
            for _ in 0..n {
                for i in 0..3 {
                    let (w, z) = SPRINGS[i];
                    v[i] += (w * w * (g[i] - x[i]) - 2.0 * z * w * v[i]) * h;
                    x[i] += v[i] * h;
                }
            }
            let d: f32 = (0..3).map(|i| (x[i] - g[i]).abs()).sum();
            if d < 0.3 && v.iter().map(|v| v.abs()).sum::<f32>() < 6.0 {
                (x, v) = (g, [0.0; 3]);
            } else {
                far = far.max(d.max(0.31));
            }
            x[1] = x[1].max(0.0);
            x[2] = x[2].max(0.0);
            next.push((key, x, v));
        }
        self.free.springs = next;
        far
    }

    /// The notch's own rect in the canvas (the panel, or the clock).
    fn main_rect(&self) -> Rect {
        self.free.isles.iter().find(|i| matches!(i.what, What::Panel | What::Toast)).or(self.free.isles.iter().find(|i| i.key == CLOCK)).or(self.free.isles.first()).map_or(Rect::default(), |i| i.rect)
    }

    /// All of it, for what's asked about the notch's place.
    pub(super) fn free_bounds(&self) -> Option<Rect> {
        let mut v = self.free.isles.iter().map(|i| i.rect);
        let r = v.next()?;
        Some(v.fold(r, join))
    }

    pub(super) fn render_free(&mut self) {
        let t = self.t();
        self.free.gone = false;
        let live = self.free_live();
        let main = self.main_rect();
        let (ox, oy, k) = (self.origin.0, self.origin.1, self.scale);
        let px = |r: Rect| RECT { left: ox + (r.x * k).round() as i32, top: oy + (r.y * k).round() as i32, right: ox + (r.r() * k).round() as i32, bottom: oy + (r.b() * k).round() as i32 };
        crate::shell::set_shape(self.hwnd, (!self.hidden && self.settings.style != NotchStyle::Bare).then(|| px(main)));
        self.hits.clear();
        crate::ui::clear_text_areas();
        self.look_behind_free(t);
        self.apply_theme();
        let bare = self.settings.style == NotchStyle::Bare && self.mode() == Mode::Collapsed;
        if bare {
            // Light text on dark, dark on light: with a soft edge in the
            // other, it reads on anything.
            self.gfx.theme = if self.glass_light { crate::gfx::custom_theme(0xFFFFFF, 0x0B0B0D) } else { crate::gfx::custom_theme(0x000000, 0xFFFFFF) };
        }
        let isles = self.free.isles.clone();
        // (Islands: an island of their own.)
        let dots = if self.mode() != Mode::Expanded && !self.has_isles() { self.indicators() } else { Vec::new() };
        let vertical = self.edge().vertical();
        let dots_r = (!dots.is_empty()).then(|| {
            let (b, n) = (self.free_bounds().unwrap_or(main), dots.len() as f32 * 12.0 + 2.0);
            let r = if vertical { Rect::new(b.cx() - 7.0, b.b() + 4.0, 14.0, n) } else { Rect::new(b.r() + 4.0, b.cy() - 7.0, n, 14.0) };
            // (On its other side at the window's end.)
            let (cw, ch) = self.canvas;
            if r.r() > cw { Rect::new(b.x - 4.0 - n, r.y, n, 14.0) } else if r.b() > ch { Rect::new(r.x, b.y - 4.0 - n, 14.0, n) } else { r }
        });
        self.free.tip = None;
        let bounds = self.free_bounds().unwrap_or(main);
        // Only the part with something in it (and a tooltip, maybe).
        let mut part = dots_r.map_or(bounds, |d| join(bounds, d));
        if self.tip.is_some() {
            part = Rect::new(part.x - 120.0, part.y - 34.0, part.w + 240.0, part.h + 68.0);
        }
        self.gfx.set_view(if live { Some(part) } else { None }, k);
        self.gfx.begin(k);
        crate::ui::note_hovers(true);
        let glow = self.glow_isle().map(|(k, c)| (k, c, self.glow_level(t)));
        // (The panel over the others.)
        let (over, under): (Vec<&Isle>, Vec<&Isle>) = isles.iter().partition(|i| matches!(i.what, What::Panel));
        if !live {
            // (Too faint to see: the window takes the mouse there.)
            for r in self.mouse_parts() {
                self.gfx.fill_rect(r, hex(0x000000).with_a(1.0 / 255.0));
            }
        }
        if let Some((key, c, level)) = glow.filter(|_| !live) {
            self.draw_glow_plain(key, c, level);
        }
        for i in under.into_iter().chain(over) {
            self.hits.push(Hit { rect: i.rect, module: APP_HIT, id: u32::MAX, tip: "" });
            if live {
                self.draw_isle(i, t);
            } else {
                self.draw_isle_plain(i, t);
            }
        }
        if !live {
            for (i, _) in self.free.leaving.clone() {
                self.draw_isle_plain(&i, -1.0);
            }
        }
        if let Some(d) = dots_r {
            for (n, c) in dots.iter().enumerate() {
                let o = 7.0 + n as f32 * 12.0;
                let (x, y) = if vertical { (d.cx(), d.y + o) } else { (d.x + o, d.cy()) };
                self.gfx.circle(x, y, 5.4, col::NOTCH.with_a(0.55));
                self.gfx.circle(x, y, 4.0, *c);
            }
        }
        self.draw_tooltip(t);
        self.hovers = crate::ui::note_hovers(false);
        if !live {
            self.glass_shape = Some(bounds);
            self.gfx.end_and_present(self.hwnd, ox, oy);
            return;
        }
        if !self.gfx.end() {
            self.request_frame();
            return;
        }
        if let Err(e) = self.show_free(part, dots_r, bare, glow) {
            self.no_stage(e);
        }
    }

    /// Hand the painted part to the compositor, and send the shapes where
    /// they go.
    fn show_free(&mut self, part: Rect, dots: Option<Rect>, bare: bool, glow: Option<(u32, Color, f32)>) -> windows::core::Result<()> {
        let k = self.scale;
        let (pw, ph) = (self.gfx.pw, self.gfx.ph);
        let x0 = ((part.x * k).floor() as i32 - 4).clamp(0, pw - 1);
        let y0 = ((part.y * k).floor() as i32 - 4).clamp(0, ph - 1);
        let x1 = ((part.r() * k).ceil() as i32 + 4).clamp(x0 + 1, pw);
        let y1 = ((part.b() * k).ceil() as i32 + 4).clamp(y0 + 1, ph);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut px = self.gfx.pixels_in(x0, y0, w, h);
        let theme = self.gfx.theme;
        if bare {
            // (A soft cloud wide enough to calm what's behind the text.)
            let (r, gain, most) = if self.free.busy { (6.0, 12.0, 0.95) } else { (2.0, 3.0, 0.6) };
            comp::halo_as(&mut px, w as usize, h as usize, (r * k).round().max(2.0) as usize, theme.bg.with_a(1.0), gain, most);
        }
        let s = shape(&self.settings);
        let look = comp::Look {
            radius: (s.radius * k).round(),
            fill: if bare { self.closed_fill() } else { theme.bg.with_a(theme.bg.a * s.opacity) },
            glass: self.free_theme() == "glass",
            light: self.glass_light,
            bare: false,
            shadow: true,
            line: 0,
            scale: k,
        };
        let (up, hold) = match self.edge() {
            Edge::Top => (0.0, 0.0),
            Edge::Bottom => (1.0, 0.0),
            Edge::Left => (0.5, -1.0),
            Edge::Right => (0.5, 1.0),
        };
        let vertical = up == 0.5;
        let goal = |key: u32, r: Rect| {
            let (x, y) = ((r.x * k).round(), (r.y * k).round());
            let (w, h) = ((r.r() * k).round() - x, (r.b() * k).round() - y);
            comp::Goal { key, x, w, h, base: y + h * up, up, hold, ..Default::default() }
        };
        let mid = |g: &comp::Goal| if vertical { g.base } else { g.x + g.w / 2.0 };
        let clock = goal(CLOCK, self.free.isles.iter().find(|i| i.key == CLOCK).map_or(self.main_rect(), |i| i.rect));
        let mut goals = Vec::with_capacity(self.free.isles.len() + 3);
        // (Behind the ones that stay.)
        for (i, _) in self.free.leaving.iter().filter(|l| !l.0.plain) {
            let was = goal(i.key, i.rect);
            let melts = i.key != PANEL && i.key != LINE && i.off == 0.0;
            let from = match (melts, vertical) {
                (true, false) => (0.0, was.h * 0.6),
                (true, true) => (was.w * 0.6, 0.0),
                (false, false) => (was.w * 0.4, 0.0),
                (false, true) => (0.0, was.h * 0.4),
            };
            let mut g = comp::Goal { from, closing: true, ..was };
            if melts {
                if vertical { g.base = clock.base } else { g.x = clock.x + clock.w / 2.0 - g.w / 2.0 }
            }
            goals.push(g);
        }
        for i in &self.free.isles {
            let g = goal(i.key, i.rect);
            let deep = if vertical { g.w } else { g.h };
            let (from, at) = match i.key {
                // (Out of its island.)
                _ if i.off > 0.0 && vertical => ((6.0 * k, 60.0 * k), Some(self.free.mid * k)),
                _ if i.off > 0.0 => ((60.0 * k, 6.0 * k), Some(self.free.mid * k)),
                CLOCK if vertical => ((g.w, g.h * 0.6), None),
                CLOCK => ((g.w * 0.6, g.h), None),
                PANEL if vertical => ((40.0 * k, 100.0 * k), None),
                PANEL => ((200.0 * k, 32.0 * k), None),
                _ => ((deep, deep), Some(mid(&clock))),
            };
            goals.push(comp::Goal { plain: i.plain, from, at, ..g });
        }
        for (key, r) in [(DOTS, dots), (TIP, self.free.tip)] {
            if let Some(r) = r {
                let g = goal(key, r);
                goals.push(comp::Goal { plain: true, from: (g.w, g.h), ..g });
            }
        }
        let springs = if vertical { [SPRINGS[0], SPRINGS[2], SPRINGS[1]] } else { SPRINGS };
        let still = reduce_motion(&self.settings);
        if let Some(s) = self.free.stage.as_mut() {
            s.paint(w as u32, h as u32, &px, (x0 as f32, y0 as f32))?;
            s.go(look, &goals, &springs, still)?;
            s.glow(glow)?;
        }
        // (What another style had under the window would stay, and move with it.)
        self.gfx.no_pane();
        // The notch's own window: the mouse.
        let snap = |r: Rect| {
            let (x, y) = ((r.x * k).round(), (r.y * k).round());
            (Rect::new(x, y, (r.r() * k).round() - x, (r.b() * k).round() - y), 0.0)
        };
        let parts = self.mouse_parts().into_iter().map(snap).collect();
        let now = Some((self.window_rect(), parts));
        if now != self.free.caught {
            if let Some((r, p)) = &now {
                comp::catch_mouse(self.hwnd, *r, p);
            }
            self.free.caught = now;
        }
        Ok(())
    }

    /// The song's colour around what shows it: around which, and the colour.
    /// (Not in Bare: there's no shape for it to be around.)
    pub(super) fn glow_isle(&self) -> Option<(u32, Color)> {
        if self.settings.extra.get("album_glow").is_none_or(|v| v != "1") || self.settings.style == NotchStyle::Bare || self.mode() == Mode::Expanded {
            return None;
        }
        let music = self.modules.iter().position(|m| m.live_id() == "music")?;
        let key = if self.has_isles() {
            self.free.isles.iter().find(|i| matches!(&i.what, What::Item(ShownItem::Live(m) | ShownItem::W(_, m)) if *m == music))?.key
        } else {
            self.free.isles.iter().find(|i| i.key == CLOCK && matches!(i.what, What::Closed)).filter(|_| self.shown_owner() == Some(music))?.key
        };
        Some((key, (*crate::modules::music::ART_COLOR.lock().unwrap())?))
    }

    /// How strong it is now: with the beat, and steady when nothing plays.
    fn glow_level(&mut self, t: f64) -> f32 {
        let playing = self.modules.iter().any(|m| m.live_id() == "music" && m.animating());
        if playing && !reduce_motion(&self.settings) { self.beat_level(t) } else { 0.3 }
    }

    /// The same, drawn by the notch.
    fn draw_glow_plain(&mut self, key: u32, c: Color, level: f32) {
        let Some((_, x, _)) = self.free.springs.iter().find(|s| s.0 == key).copied() else { return };
        let r = self.free_rect(x[0], x[1], x[2]);
        let rad = shape(&self.settings).radius.min(r.w / 2.0).min(r.h / 2.0);
        for k in 0..8 {
            let f = 1.0 - k as f32 / 8.0;
            self.gfx.stroke_rr_raw(r, rad, c.with_a((0.5 + 0.5 * level) * 0.2 * f * f), 3.0 + k as f32 * 6.0);
        }
    }

    /// The panel's background, while Bare is closed (so the look, and all
    /// that's made for it, stays the same).
    fn closed_fill(&self) -> Color {
        let th = crate::gfx::pick_theme(&self.settings, &self.free_theme(), self.glass_light);
        th.bg.with_a(th.bg.a * shape(&self.settings).opacity)
    }

    /// Drawn by the notch: a shape on its way, and its content once it's
    /// about there. (`t` < 0: it's melting away, empty.)
    fn draw_isle_plain(&mut self, i: &Isle, t: f64) {
        let Some((_, x, _)) = self.free.springs.iter().find(|s| s.0 == i.key).copied() else { return };
        let r = self.free_rect_off(x[0], x[1], x[2], i.off);
        if r.w < 1.0 || r.h < 1.0 {
            return;
        }
        let s = shape(&self.settings);
        let rad = s.radius.min(r.w / 2.0).min(r.h / 2.0);
        let Some(geo) = self.gfx.round_geometry(r, rad) else { return };
        if !i.plain {
            if self.gfx.theme.glass {
                let edge = self.edge();
                let main = self.free_bounds().unwrap_or(r);
                self.update_backdrop(main, main, self.t(), 0.0, SHADE, edge);
                if let Some((b, _, _, at)) = self.backdrop.clone() {
                    self.gfx.push_layer(Some(&geo), 1.0);
                    self.gfx.image_rr(&b, at, 0.0);
                    self.gfx.pop_layer();
                }
            }
            self.gfx.fill_geometry(&geo, col::NOTCH.with_a(s.opacity));
            self.gfx.push_layer(Some(&geo), 1.0);
            if self.gfx.theme.glass {
                let light = self.glass_light;
                self.gfx.glass_rim(&geo, light, r.h.min(r.w));
                self.gfx.glass_sheen(Rect::new(r.x, r.y, r.w, r.h * 0.4), if light { 0.14 } else { 0.07 });
            } else {
                self.gfx.stroke_geometry_raw(&geo, hex(0xFFFFFF).with_a(0.10), 2.0);
            }
            self.gfx.pop_layer();
        }
        if t < 0.0 {
            return;
        }
        let far = (r.w - i.rect.w).abs() + (r.h - i.rect.h).abs();
        self.gfx.push_layer(Some(&geo), (1.0 - far / 50.0).clamp(0.0, 1.0));
        self.draw_isle(i, t);
        self.gfx.pop_layer();
    }

    fn draw_isle(&mut self, i: &Isle, t: f64) {
        let r = i.rect;
        match &i.what {
            What::Panel if self.onboarding.is_some() => self.draw_onboarding(r, t),
            What::Panel if self.card().is_some() => self.draw_card(r, t),
            What::Panel => self.draw_expanded(r, r, t),
            What::Toast => self.draw_toast(r, t),
            What::Closed | What::Clock => self.draw_collapsed(r, t),
            What::Line => {
                let c = self.line_color();
                self.gfx.fill_rr(r, 2.5, c);
            }
            What::More(n) => {
                let (mouse, s) = (self.mouse, format!("+{n}"));
                let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: APP_HIT, mouse, t };
                ui.text(&s, r, 12.5, col::DIM, Weight::Semi, Align::Center);
            }
            What::Dots(v) => {
                let vertical = self.edge().vertical();
                for (n, c) in v.iter().enumerate() {
                    let o = (n as f32 - (v.len() - 1) as f32 / 2.0) * 13.0;
                    let (x, y) = if vertical { (r.cx(), r.cy() + o) } else { (r.cx() + o, r.cy()) };
                    self.gfx.circle(x, y, 4.0, *c);
                }
            }
            What::Pill(w) if self.edge().vertical() => {
                let icon = if w.short.is_empty() { r } else { Rect::new(r.x, r.y + 9.0, r.w, 20.0) };
                self.gfx.icon(w.icon, icon, 14.0, w.color);
                self.gfx.text(&w.short, Rect::new(r.x + 2.0, r.b() - 27.0, r.w - 4.0, 18.0), 12.0, col::TEXT, Weight::Semi, Align::Center);
            }
            What::Pill(w) => {
                let mut c = r.inset_xy(12.0, 2.0);
                self.gfx.icon(w.icon, c.cut_left(17.0, 7.0), 14.0, w.color);
                if let Some(p) = w.ring {
                    let bar = c.cut_left(52.0, 8.0).centered(52.0, 4.0);
                    self.gfx.fill_rr(bar, 2.0, col::TEXT.with_a(0.18));
                    if p > 0.0 {
                        self.gfx.fill_rr(Rect::new(bar.x, bar.y, (bar.w * p.min(1.0)).max(4.0), bar.h), 2.0, w.color);
                    }
                    self.gfx.text(&w.value, c, 13.0, col::TEXT, Weight::Semi, Align::Right);
                } else {
                    if !w.label.is_empty() {
                        let lw = self.gfx.measure(&w.label, 13.0, Weight::Regular).min(130.0) + 1.0;
                        self.gfx.text(&w.label, c.cut_left(lw, 6.0), 13.0, col::DIM, Weight::Regular, Align::Left);
                    }
                    self.gfx.text(&w.value, c, 13.0, col::TEXT, Weight::Semi, Align::Left);
                }
            }
            What::Item(it) => {
                let vertical = self.edge().vertical();
                // (The one whose card is open.)
                if self.card().is_some_and(|c| c.key == i.key) {
                    let rad = shape(&self.settings).radius.min(r.w / 2.0).min(r.h / 2.0);
                    self.gfx.fill_rr(r, rad, col::TEXT.with_a(0.10));
                }
                let n = self.hits.len();
                let (left, right) = if vertical {
                    (Rect::new(r.cx() - 10.0, r.y + 9.0, 20.0, 20.0), Rect::new(r.x + 2.0, r.b() - 27.0, r.w - 4.0, 18.0))
                } else {
                    (Rect::new(r.x + 11.0, r.y + 2.0, 26.0, r.h - 4.0), Rect::new(r.x + 38.0, r.y + 2.0, r.w - 50.0, r.h - 4.0))
                };
                match it {
                    ShownItem::W(w, _) if !vertical => {
                        let mouse = self.mouse;
                        let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: APP_HIT, mouse, t };
                        draw_widget_side(&mut ui, w, r.inset_xy(12.0, 2.0), false);
                    }
                    ShownItem::Live(m) if !vertical => {
                        let mouse = self.mouse;
                        let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: *m, mouse, t };
                        crate::modules::SIDE_W.set(57.0);
                        self.modules[*m].draw_live_side(&mut ui, r.inset_xy(13.0, 2.0), false);
                        let w = crate::modules::SIDE_W.get();
                        match self.free.live_w.iter_mut().find(|l| l.0 == *m) {
                            Some(l) if (l.1 - w).abs() < 1.0 => {}
                            Some(l) => {
                                l.1 = w;
                                self.request_frame();
                            }
                            None => {
                                self.free.live_w.push((*m, w));
                                self.request_frame();
                            }
                        }
                    }
                    ShownItem::Live(m) => {
                        let mouse = self.mouse;
                        let mut ui = Ui { g: &mut self.gfx, hits: &mut self.hits, module: *m, mouse, t };
                        crate::modules::STACKED.set(Some(right.cy()));
                        self.modules[*m].draw_live_side(&mut ui, Rect::new(r.x + 2.0, left.y, r.w - 4.0, 20.0), false);
                        crate::modules::STACKED.set(None);
                    }
                    _ => self.draw_shown(&Shown::Wide(it.clone()), left, right, vertical, false, t),
                }
                // (Display only: a click anywhere opens it.)
                self.hits.truncate(n);
            }
        }
    }

    // ------------------------------------------------------------ the mouse

    /// This far along the edge around the notch, and this deep from the
    /// notch's near side: with the gap between it and the edge.
    pub(super) fn from_edge(&self, along: f32, depth: f32) -> Rect {
        let (r, g) = (self.free_rect(self.anchor, along, depth), self.edge_gap());
        match self.edge() {
            Edge::Top => Rect::new(r.x, 0.0, r.w, r.h + g),
            Edge::Bottom => Rect::new(r.x, r.y, r.w, r.h + g),
            Edge::Left => Rect::new(0.0, r.y, r.w + g, r.h),
            Edge::Right => Rect::new(r.x, r.y, r.w + g, r.h),
        }
    }

    /// The very edge of the screen, along the whole notch or row.
    fn edge_strip(&self) -> Option<Rect> {
        // (At least as long as for the styles on the edge.)
        let r = join(self.free.row.iter().map(|i| i.rect).reduce(join)?, self.free_rect(self.anchor, 240.0, 1.0));
        let (cw, ch) = self.canvas;
        Some(match self.edge() {
            Edge::Top => Rect::new(r.x, 0.0, r.w, AT_EDGE),
            Edge::Bottom => Rect::new(r.x, ch - AT_EDGE, r.w, AT_EDGE),
            Edge::Left => Rect::new(0.0, r.y, AT_EDGE, r.h),
            Edge::Right => Rect::new(cw - AT_EDGE, r.y, AT_EDGE, r.h),
        })
    }

    /// The mouse is pushed against the screen's edge at the notch.
    pub(super) fn at_edge(&self, x: f32, y: f32) -> bool {
        self.edge_strip().is_some_and(|r| r.contains(x, y))
    }

    /// Around the notch or row: near enough to step aside for.
    pub(super) fn near_free(&self) -> Rect {
        let v = self.edge().vertical();
        let long = self.edge_strip().map_or(0.0, |r| if v { r.h } else { r.w });
        self.from_edge(460.0f32.max(long + 120.0), 120.0)
    }

    /// The mouse is at (x, y), stepped aside or not: would that open it? If
    /// so, the row is there again to be opened from. (Where the mouse is now:
    /// between two islands it goes to the nearer one.)
    pub(super) fn poll_free(&mut self, x: f32, y: f32, rested: bool) -> Option<(f32, f32)> {
        let isles = std::mem::replace(&mut self.free.isles, self.free.row.clone());
        let was = std::mem::replace(&mut self.mouse, (x, y));
        if self.has_isles() && self.isle_under(x, y).is_none() {
            self.mouse = match self.edge() {
                Edge::Top => (x, 0.0),
                Edge::Bottom => (x, self.canvas.1 - 1.0),
                Edge::Left => (0.0, y),
                Edge::Right => (self.canvas.0 - 1.0, y),
            };
        }
        let (at, opens) = (self.mouse, self.can_hover_open());
        self.mouse = was;
        if !opens || !rested {
            self.free.isles = isles;
        }
        opens.then_some(at)
    }

    /// Where the notch's window takes the mouse: on the shapes, from there
    /// to the edge, and all along the edge itself.
    fn mouse_parts(&self) -> Vec<Rect> {
        let edge = self.edge();
        let (cw, ch) = self.canvas;
        let between = shape(&self.settings).between;
        let mut v: Vec<Rect> = self
            .free
            .isles
            .iter()
            .map(|i| {
                let r = i.rect;
                // (What hangs below the row: to the row.)
                match edge {
                    _ if matches!(i.what, What::Line) => self.from_edge(240.0, 16.0),
                    Edge::Top if i.off > 0.0 => Rect::new(r.x, r.y - between, r.w, r.h + between),
                    Edge::Bottom if i.off > 0.0 => Rect::new(r.x, r.y, r.w, r.h + between),
                    Edge::Left if i.off > 0.0 => Rect::new(r.x - between, r.y, r.w + between, r.h),
                    Edge::Right if i.off > 0.0 => Rect::new(r.x, r.y, r.w + between, r.h),
                    Edge::Top => Rect::new(r.x, 0.0, r.w, r.b()),
                    Edge::Bottom => Rect::new(r.x, r.y, r.w, ch - r.y),
                    Edge::Left => Rect::new(0.0, r.y, r.r(), r.h),
                    Edge::Right => Rect::new(r.x, r.y, cw - r.x, r.h),
                }
            })
            .collect();
        v.extend(self.edge_strip());
        v
    }

    fn isle_under(&self, x: f32, y: f32) -> Option<&Isle> {
        // (From the shape to the edge too, or to the row it hangs from.)
        let (gap, between) = (self.edge_gap(), shape(&self.settings).between);
        let grown = |r: Rect, off: f32| {
            let g = if off > 0.0 { between } else { gap };
            match self.edge() {
                Edge::Top => Rect::new(r.x, r.y - g, r.w, r.h + g),
                Edge::Bottom => Rect::new(r.x, r.y, r.w, r.h + g),
                Edge::Left => Rect::new(r.x - g, r.y, r.w + g, r.h),
                Edge::Right => Rect::new(r.x, r.y, r.w + g, r.h),
            }
        };
        let on = self.free.isles.iter().find(|i| grown(i.rect, i.off).contains(x, y));
        if on.is_some() || !self.has_isles() || !self.at_edge(x, y) {
            return on;
        }
        // (Between two islands, right at the edge: the nearer one.)
        let away = |r: Rect| if self.edge().vertical() { (r.y - y).max(y - r.b()) } else { (r.x - x).max(x - r.r()) };
        self.free.isles.iter().filter(|i| i.off == 0.0 && matches!(i.what, What::Clock | What::Item(_))).min_by(|a, b| away(a.rect).total_cmp(&away(b.rect)))
    }

    /// The panel of the island under the mouse.
    pub(super) fn isle_owner(&self) -> Option<usize> {
        match &self.isle_under(self.mouse.0, self.mouse.1)?.what {
            What::Item(ShownItem::Live(i) | ShownItem::W(_, i)) => Some(*i),
            _ => None,
        }
    }

    /// Nothing opens now: it's on "+N" or an alert, or what came out of "+N"
    /// just did.
    pub(super) fn isles_calm(&self) -> bool {
        self.has_isles() && (self.t() < self.free.calm || !self.isle_under(self.mouse.0, self.mouse.1).is_some_and(|i| matches!(i.what, What::Clock | What::Item(_) | What::Line)))
    }

    /// What the island under the mouse opens: its own card, or (the clock)
    /// the full notch.
    pub(super) fn pick_isle(&mut self) {
        if !self.has_isles() {
            return;
        }
        let Some(i) = self.isle_under(self.mouse.0, self.mouse.1).cloned() else { return };
        match &i.what {
            What::Clock | What::Line => self.open_whole(None),
            What::Item(it) => {
                let Some(id) = self.free.items.iter().find(|x| key_of(&x.0) == i.key).map(|x| x.0.clone()) else { return };
                let Some((src, module)) = self.view_for(&id, it) else {
                    // (Nothing of its own: the nearest panel.)
                    let near = self.tab_list().into_iter().find(|&m| self.modules[m].title() == near_panel(&id));
                    return self.open_whole(near);
                };
                self.leave_view();
                self.free.card = Some(Card { key: i.key, id, src, module });
                // (The panel's own tab, for when it's opened in full.)
                if src == FullSrc::Panel && self.tab_list().contains(&module) {
                    self.tab = module;
                }
                // It runs now, with its panel off too.
                if src != FullSrc::BuiltIn {
                    self.call(module, |m, c| m.tick(c));
                }
                self.fresh_view();
            }
            _ => {}
        }
    }

    /// The mouse moved: from an open island straight to the next one, and
    /// out of "+N" all of them.
    pub(super) fn hover_isles(&mut self) {
        if !self.has_isles() || self.look() == NotchStyle::Pill {
            return;
        }
        let Some(i) = self.isle_under(self.mouse.0, self.mouse.1) else { return };
        let (key, opens) = (i.key, matches!(i.what, What::Item(_) | What::Clock));
        if key == MORE_ISLE {
            if !self.free.all {
                self.free.all = true;
                self.free.calm = self.t() + 0.5;
                self.request_frame();
            }
        } else if self.expanded {
            let busy = self.keyboard.is_some() || self.onboarding.is_some() || self.drag_files || self.press.is_some() || self.inner_drag.is_some() || self.t() < self.free.calm;
            let open = self.free.card.as_ref().map_or(CLOCK, |c| c.key) == key;
            if opens && !open && !busy {
                self.pick_isle();
            }
        } else if self.can_hover_open() && self.look().hover_delay() <= 0.0 {
            self.open_from_hover();
        }
    }

    pub(super) fn leave_isles(&mut self) {
        self.free.all = false;
    }

    /// Is it bright behind the notch (Bare: dark text; glass: light glass)?
    /// Looked at when a window came, went or moved there, and as it opens;
    /// never just because time passes.
    fn look_behind_free(&mut self, t: f64) {
        if !self.looks_behind() || !self.free_live() || self.hidden || !(self.glass_dirty || self.free.looked < 0.0) || t - self.free.looked < LOOK_EVERY {
            return;
        }
        self.glass_dirty = false;
        self.free.looked = t;
        let r = self.main_rect();
        let covers: Vec<RECT> = self.free.isles.iter().map(|i| self.on_screen(i.rect)).collect();
        if let Some((lum, unrest)) = crate::glass::look_around(self.on_screen(r), &covers) {
            dlog(format!("behind: {lum:.2} {unrest:.1}"));
            self.free.busy = unrest > 9.0;
            // (A little hysteresis: no flicker.)
            if lum > 0.62 {
                self.glass_light = true;
            } else if lum < 0.5 {
                self.glass_light = false;
            }
        }
    }

    /// It looks different over something else (glass, and Bare's text).
    pub(super) fn looks_behind(&self) -> bool {
        self.free_theme() == "glass" || self.settings.style == NotchStyle::Bare
    }

    /// It was too soon to look: when to.
    pub(super) fn look_again(&self, t: f64) -> Option<f64> {
        (self.free_live() && self.looks_behind() && self.glass_dirty && !self.hidden).then(|| (self.free.looked + LOOK_EVERY).max(t))
    }

    /// Something still melts away: a frame once it's gone.
    pub(super) fn melted_at(&self) -> Option<f64> {
        self.free.leaving.iter().map(|l| l.1).reduce(f64::max).filter(|_| self.free_live())
    }
}

fn join(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.r().max(b.r()) - x, a.b().max(b.b()) - y)
}

#[cfg(feature = "selftest")]
impl App {
    /// (Tests, pictures.) Set up and at rest, at this scale.
    pub(super) fn settle_free(&mut self, scale: f32) {
        self.sync_free();
        self.scale = scale;
        self.canvas = self.canvas_for((1900.0, 1000.0));
        let _ = self.gfx.resize((self.canvas.0 * scale) as i32, (self.canvas.1 * scale) as i32);
        self.anchor = if self.edge().vertical() { self.canvas.1 / 2.0 } else { self.canvas.0 / 2.0 };
        for _ in 0..90 {
            self.step_free(1.0 / 60.0);
        }
        // (A few frames so smoothed things settle.)
        for _ in 0..30 {
            self.render_free();
        }
    }

    pub(super) fn free_checks(&mut self) -> String {
        let mut out = String::new();
        let saved = (self.settings.clone(), self.expanded, self.tab, self.scale, self.anchor);
        (self.expanded, self.toast, self.settings.make_room, self.hover_block) = (false, None, false, false);
        self.queue.clear();
        let mut say = |ok: bool, what: &str| out += &format!("{:<4} {what}\n", if ok { "OK" } else { "FAIL" });
        // Every style on every edge: off it by the gap, all of it inside the
        // window, closed and open.
        let mut bad = Vec::new();
        for style in [NotchStyle::Floating, NotchStyle::Islands, NotchStyle::Bare] {
            for edge in Edge::ALL {
                for open in [false, true] {
                    (self.settings.style, self.settings.edge, self.expanded) = (style, edge, open);
                    self.settle_free(1.0);
                    let (r, g, (cw, ch)) = (self.main_rect(), self.edge_gap(), self.canvas);
                    let off = match edge {
                        Edge::Top => r.y,
                        Edge::Bottom => ch - r.b(),
                        Edge::Left => r.x,
                        Edge::Right => cw - r.r(),
                    };
                    // (With islands the panel is below their row.)
                    let row = if edge.vertical() { 46.0 } else { 34.0 };
                    let g = if open && style == NotchStyle::Islands { g + row + 6.0 } else { g };
                    let b = self.free_bounds().unwrap_or_default();
                    if (off - g).abs() > 0.1 || b.x < 0.0 || b.y < 0.0 || b.r() > cw || b.b() > ch || r.w < 20.0 {
                        bad.push(format!("{style:?} {edge:?} {open}: {r:?} in {cw}x{ch}"));
                    }
                }
            }
        }
        say(bad.is_empty(), &format!("floating styles: off the edge by the gap and whole, on all four edges {bad:?}"));

        // Islands.
        (self.settings.style, self.settings.edge, self.expanded) = (NotchStyle::Islands, Edge::Top, false);
        let tabs = self.tab_list();
        let w = |k: usize| Widget::new("x", "Test", glyph::BELL, col::GREEN, format!("{k}0%"));
        let items = (0..6).map(|k| (format!("w{k}"), ShownItem::W(w(k), tabs[k % tabs.len()]))).collect::<Vec<_>>();
        self.settings.layout.picked.extend((0..6).map(|k| format!("w{k}")));
        self.sync_free();
        self.set_isles(items);
        self.free.held = true;
        self.settle_free(1.0);
        let row_of = |a: &App| {
            let mut row: Vec<Isle> = a.free.isles.iter().filter(|i| i.off == 0.0).cloned().collect();
            row.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
            row
        };
        // The clock is where the notch is, both sides as even as they can
        // be, all as tall and as far apart as the others.
        let neat = |a: &App| {
            let row = row_of(a);
            let clock = row.iter().find(|i| i.key == CLOCK).map_or(Rect::default(), |i| i.rect);
            row.windows(2).all(|p| (p[1].rect.x - p[0].rect.r() - 6.0).abs() < 0.1) && (clock.cx() - a.anchor).abs() < 0.1 && row.iter().all(|i| i.rect.h == 34.0 && i.rect.y == row[0].rect.y)
        };
        let lopsided = |a: &App| {
            let row = row_of(a);
            (row[0].rect.x + row[row.len() - 1].rect.r() - 2.0 * a.anchor).abs()
        };
        let row = row_of(self);
        let gaps = row.windows(2).all(|p| self.isle_under(p[0].rect.r() + 3.0, 20.0).is_none());
        let four = row.iter().filter(|i| matches!(i.what, What::Item(_))).count() == 4 && row.iter().any(|i| matches!(i.what, What::More(2)));
        say(four && neat(self) && gaps && lopsided(self) < 80.0, &format!("islands: four around the clock, the rest behind +N, the clock in the middle, and nothing takes the mouse between them ({:.0} px uneven)", lopsided(self)));
        let at = |a: &App, key: u32| a.free.isles.iter().find(|i| i.key == key).map_or((-1e4, -1e4), |i| (i.rect.cx(), i.rect.cy()));
        let go = |a: &mut App, key: u32| {
            a.mouse = at(a, key);
            a.hover = true;
            a.hover_isles();
            for _ in 0..120 {
                a.step_free(1.0 / 60.0);
            }
        };
        let places = |a: &App| row_of(a).iter().map(|i| (i.key, i.rect.x.round() as i32)).collect::<Vec<_>>();
        let still = places(self);
        let hangs = |a: &App, key: u32| {
            let Some(p) = a.free.isles.iter().find(|i| i.key == PANEL) else { return false };
            let under = a.free.isles.iter().find(|i| i.key == key).map_or(-1e4, |i| i.rect.cx());
            (p.rect.cx() - under).abs() < 0.6 && (p.rect.y - 8.0 - 34.0 - 6.0).abs() < 0.6
        };
        go(self, key_of("w0"));
        let first = self.expanded && self.card().is_some_and(|c| c.id == "w0" && c.module == tabs[0]) && hangs(self, key_of("w0")) && places(self) == still;
        let seen = (self.card().map(|c| (c.id.clone(), c.module)), at(self, PANEL), at(self, key_of("w0")), self.free.isles.iter().find(|i| i.key == PANEL).map(|i| i.rect), still.clone(), places(self));
        // (The mouse stays on: straight on to the next one.)
        go(self, key_of("w1"));
        let next = self.card().is_some_and(|c| c.id == "w1") && hangs(self, key_of("w1")) && places(self) == still;
        // From the island down onto its card: it stays.
        self.mouse.1 += 30.0;
        self.hover_isles();
        let down = self.card().is_some_and(|c| c.id == "w1") && self.isle_under(self.mouse.0, self.mouse.1).is_some_and(|i| i.key == PANEL);
        say(first && next && down, &format!("islands: hovering one opens its own card below it ({first}), straight on to the next one opens that ({next}), it stays under the mouse ({down}), and the row stays as it is{}", if first { String::new() } else { format!(" {seen:?}") }));
        self.render_free();
        let button = self.hits.iter().find(|h| h.module == APP_HIT && h.id == OPEN_FULL).copied();
        if let Some(h) = button {
            self.on_down(h.rect.cx(), h.rect.cy());
            self.on_up(h.rect.cx(), h.rect.cy());
        }
        let full = button.is_some() && self.expanded && self.card().is_none() && self.tab == tabs[1 % tabs.len()];
        go(self, key_of("w2"));
        let back = self.card().is_some();
        go(self, CLOCK);
        self.render_free();
        say(full && back && self.expanded && self.card().is_none() && hangs(self, CLOCK) && self.hits.iter().any(|h| h.module == APP_HIT && h.id == GEAR), "islands: a card's button and the clock open the full notch, with all its panels");
        self.expanded = false;
        self.leave_isles();
        self.step_free(1.0);
        go(self, MORE_ISLE);
        let all = !self.expanded && self.free.all && self.free.isles.iter().filter(|i| matches!(i.what, What::Item(_))).count() == 6 && neat(self);
        self.leave_isles();
        self.step_free(1.0);
        let back = self.free.isles.iter().any(|i| i.key == MORE_ISLE);
        say(all && back, "islands: resting on +N shows all of them, leaving puts them back");
        // Alerts: a short one is a pill in the row, one with more to say a
        // card under the clock. Neither moves anything.
        let still = places(self);
        let mut bad = Vec::new();
        for t in sample_alerts() {
            let short = pill(&t);
            let key = t.key;
            if let Some(w) = &short {
                self.free.items.push((String::new(), ShownItem::W(w.clone(), usize::MAX)));
            } else {
                self.toast = Some((t, f64::MAX));
            }
            self.step_free(1.0);
            let kept = places(self).iter().filter(|p| p.0 != ALERT).copied().collect::<Vec<_>>() == still;
            let fine = match short {
                Some(_) => self.free.isles.iter().any(|i| i.key == ALERT) && row_of(self).len() == still.len() + 1,
                None => self.free.isles.iter().any(|i| i.key == TOAST && (i.rect.cx() - self.anchor).abs() < 0.1 && i.rect.y > 47.0),
            };
            if !kept || !fine || !neat(self) {
                bad.push(key);
            }
            if short.is_some() {
                self.free.items.pop();
            }
            self.toast = None;
            self.step_free(1.0);
        }
        say(bad.is_empty(), &format!("islands: a short alert is a pill in the row, a longer one a card under the clock, and the row stays {bad:?}"));
        self.free.items.clear();
        self.free.leaving.clear();
        self.step_free(1.0);
        let melted = self.free.leaving.len() == 5 && self.free.isles.len() == 1;
        self.settings.extra.insert("reduce_motion".into(), "1".into());
        self.free.leaving.clear();
        self.step_free(1.0);
        say(melted && self.free.leaving.is_empty(), "islands: ones that end melt back into the clock");
        out += &self.view_checks();
        out += &self.edge_checks();

        (self.settings, self.expanded, self.tab) = (saved.0, saved.1, saved.2);
        (self.mouse, self.hover, self.free.held) = ((-1e4, -1e4), false, false);
        self.sync_free();
        self.canvas = (CANVAS_W, CANVAS_H);
        (self.scale, self.anchor) = (saved.3, saved.4);
        self.place();
        out
    }
}

/// (Tests, pictures.) One of each alert there is.
#[cfg(feature = "selftest")]
pub(super) fn sample_alerts() -> Vec<Toast> {
    let t = |k, i, c, a: &str, b: &str| Toast::new(k, i, c, a, b);
    vec![
        t("volume", glyph::VOLUME, col::TEXT, "Volume", "Output").right("60%").progress(0.6),
        t("volume", glyph::MUTE, col::TEXT, "Volume", "Muted").right("60%").progress(0.0),
        t("brightness", "\u{E706}", col::TEXT, "Brightness", "Screen").right("100%").progress(1.0),
        t("brightness", "\u{E706}", col::DIM, "Brightness", "This screen doesn't let apps change it"),
        t("power", glyph::CHARGING, col::GREEN, "Charging", "Charger connected").right("80%").progress(0.8),
        t("power", glyph::BATTERY, col::RED, "Battery critical", "Plug in now").right("9%"),
        t("net", glyph::WIFI, col::GREEN, "Connected", "You're back online"),
        t("net", glyph::NO_NET, col::YELLOW, "No internet access", "Connected to a network without internet"),
        t("caps", glyph::CAPS, col::ACCENT, "Caps Lock", "On"),
        t("lang", glyph::KEYBOARD, col::BLUE, "English (United States)", "Keyboard language").right("EN"),
        t("bt", glyph::HEADPHONE, col::BLUE, "Headphones", "Connected"),
        t("bt", glyph::BLUETOOTH, col::DIM, "A very long name of a speaker", "Disconnected"),
        t("copy", glyph::PASTE, col::BLUE, "Copied", "Some words that were copied"),
        t("privacy", glyph::MIC, hex(0xFF9F0A), "Microphone in use", "Recorder"),
        t("notif", glyph::BELL, col::ACCENT, "Sam", "Are we still on for lunch at one?"),
        t("timer", "\u{E121}", col::GREEN, "Time's up!", "5 minute timer finished").action("Restart", 1).action("Dismiss", 2),
        t("agent", "\u{E99A}", col::YELLOW, "Agent needs you", "Run the tests?").action("Allow", 1).action("Deny", 2).action("Open", 3),
        t("battery_care", glyph::CHARGING, col::GREEN, "Unplug at 80%", "Your battery lasts longer when it isn't kept full").right("80%"),
    ]
}

#[cfg(feature = "selftest")]
impl App {
    /// (Tests, pictures.) Everything that can be an island, with its id.
    pub(super) fn every_isle(&mut self) -> Vec<(String, ShownItem)> {
        let (live, widgets) = self.notch_items_of(&|_, _| true);
        let mut v: Vec<(String, ShownItem)> = live.iter().map(|l| (l.0.to_string(), ShownItem::Live(l.1))).collect();
        v.extend(widgets.into_iter().map(|(w, m)| (w.id.to_string(), ShownItem::W(w, m))));
        v
    }

    /// (Tests, pictures.) These islands and no others.
    pub(super) fn hold_isles(&mut self, items: Vec<(String, ShownItem)>) {
        self.expanded = false;
        self.sync_free();
        self.free.held = true;
        self.free.items = items;
        self.free.sides.clear();
        self.free.leaving.clear();
        self.free.springs.clear();
    }

    /// (Tests, pictures.) Open this island's card, as by hovering it.
    pub(super) fn show_card(&mut self, id: &str, it: &ShownItem) {
        self.expanded = false;
        self.free.held = true;
        self.free.items = vec![(id.to_string(), it.clone())];
        self.step_free(1.0);
        self.mouse = self.free.isles.iter().find(|i| i.key == key_of(id)).map_or((-1e4, -1e4), |i| (i.rect.cx(), i.rect.cy()));
        self.hover = true;
        self.open_from_hover();
        self.switch_t = self.t() - 5.0;
        for _ in 0..90 {
            self.step_free(1.0 / 60.0);
        }
        self.render_free();
    }

    /// Over a maximized window: resting the mouse on the very edge of the
    /// screen brings these styles back and opens them, all along them and on
    /// every edge; just below it, beside them, it doesn't.
    fn edge_checks(&mut self) -> String {
        let o = std::sync::atomic::Ordering::Relaxed;
        let was = (super::MAXIMIZED_OVERRIDE.swap(1, o), self.settings.make_room);
        let tabs = self.tab_list();
        let items: Vec<_> = (0..4).map(|k| (format!("w{k}"), ShownItem::W(Widget::new("x", "Test", glyph::BELL, col::GREEN, format!("{k}0%")), tabs[k % tabs.len()]))).collect();
        self.settings.layout.picked.extend(items.iter().map(|i| i.0.clone()));
        self.settings.make_room = true;
        let rest = |a: &mut App, p: (f32, f32)| {
            a.expanded = false;
            a.sync_passthrough();
            (a.poll_since, a.free.calm) = (None, 0.0);
            a.poll_at(p.0, p.1);
            let early = a.expanded;
            if let Some(s) = a.poll_since.as_mut() {
                *s -= 0.4;
            }
            a.poll_at(p.0, p.1);
            (early, a.expanded)
        };
        let mut bad = Vec::new();
        for style in [NotchStyle::Floating, NotchStyle::Islands, NotchStyle::Bare] {
            for edge in Edge::ALL {
                for aside in [true, false] {
                    (self.settings.style, self.settings.edge) = (style, edge);
                    self.hold_isles(items.clone());
                    self.settle_free(1.0);
                    (self.near_until, self.moving) = (-10.0, false);
                    self.update_make_room();
                    self.covered_since = if aside { self.t() } else { self.t() - 10.0 };
                    self.step_free(1.0);
                    self.sync_passthrough();
                    let row = self.free.row.clone();
                    let ends = row.iter().map(|i| i.rect).reduce(join).unwrap_or_default();
                    let v = edge.vertical();
                    let place = |c: f32, deep: f32| match edge {
                        Edge::Top => (c, deep),
                        Edge::Bottom => (c, self.canvas.1 - 1.0 - deep),
                        Edge::Left => (deep, c),
                        Edge::Right => (self.canvas.0 - 1.0 - deep, c),
                    };
                    let mut spots: Vec<(f32, Option<u32>)> = row.iter().filter(|i| matches!(i.what, What::Closed | What::Clock | What::Item(_))).map(|i| (if v { i.rect.cy() } else { i.rect.cx() }, Some(i.key))).collect();
                    let (from, to) = if v { (ends.y, ends.b()) } else { (ends.x, ends.r()) };
                    spots.extend([(from + 1.0, None), (to - 1.0, None)]);
                    if style == NotchStyle::Islands {
                        // (A gap, nearer to the first of the two.)
                        let mut r: Vec<&Isle> = row.iter().collect();
                        let start = |i: &Isle| if v { i.rect.y } else { i.rect.x };
                        r.sort_by(|a, b| start(a).total_cmp(&start(b)));
                        let i = r[0];
                        spots.push((if v { i.rect.b() } else { i.rect.r() } + 1.0, Some(i.key)));
                    }
                    let spots: Vec<((f32, f32), Option<u32>)> = spots.into_iter().map(|s| (place(s.0, 0.0), s.1)).collect();
                    let below = place(to - 1.0, self.edge_gap() + 44.0);
                    if (self.look() == NotchStyle::Pill) != aside || !self.passthrough {
                        bad.push(format!("{style:?} {edge:?}: not as it should be to start with"));
                    }
                    for (p, key) in spots {
                        let caught = self.mouse_parts().iter().any(|r| r.contains(p.0, p.1));
                        let (early, open) = rest(self, p);
                        let card = self.free.card.as_ref().map_or(CLOCK, |c| c.key);
                        if early || !open || !caught || self.passthrough || style == NotchStyle::Islands && key.is_some_and(|k| k != card) {
                            bad.push(format!("{style:?} {edge:?} aside {aside} at {p:?}: early {early}, open {open}, takes the mouse {caught}, the right one {}", key.is_none_or(|k| k == card)));
                        }
                        self.expanded = false;
                        self.near_until = -10.0;
                        self.step_free(1.0);
                    }
                    if rest(self, below).1 {
                        bad.push(format!("{style:?} {edge:?} aside {aside}: opens below it"));
                    }
                    self.expanded = false;
                }
            }
        }
        super::MAXIMIZED_OVERRIDE.store(was.0, o);
        self.settings.make_room = was.1;
        self.near_until = -10.0;
        self.on_mouse_leave();
        self.leave_at = None;
        self.update_make_room();
        format!("{:<4} floating styles: over a maximized window, resting on the screen's edge opens them (the nearest island's card), below it doesn't {bad:?}\n", if bad.is_empty() { "OK" } else { "FAIL" })
    }

    /// How much there is to see in what hangs below the row (pixels).
    fn drawn_in_card(&self) -> usize {
        let Some(r) = self.free.isles.iter().find(|i| i.key == PANEL).map(|i| i.rect) else { return 0 };
        let px = self.gfx.pixels_in(r.x as i32 + 12, r.y as i32 + 40, r.w as i32 - 24, r.h as i32 - 50);
        px.chunks_exact(4).filter(|p| p[0].max(p[1]).max(p[2]) > 70).count()
    }

    /// Nothing on the closed notch opens an empty view, or a panel that's
    /// off: every item, with its panel on and off, and what has no data.
    fn view_checks(&mut self) -> String {
        let mut out = String::new();
        let mut say = |ok: bool, what: &str| out += &format!("{:<4} {what}\n", if ok { "OK" } else { "FAIL" });
        let hidden = self.settings.hidden_panels.clone();
        let layout = self.settings.layout.clone();
        let titles: Vec<String> = self.modules.iter().filter(|m| m.has_tab() && m.title() != "Widgets").map(|m| m.title().to_string()).collect();
        self.settings.theme = "default".into();
        let all = self.every_isle();
        let (mut bad, mut n) = (Vec::new(), 0);
        for off in [false, true] {
            self.settings.hidden_panels = if off { titles.clone() } else { Vec::new() };
            for (id, it) in &all {
                self.settings.layout.picked = vec![id.clone()];
                self.show_card(id, it);
                n += 1;
                let card = self.card().cloned();
                let button = self.hits.iter().any(|h| h.module == APP_HIT && h.id == OPEN_FULL);
                let (own, seen) = (card.as_ref().is_some_and(|c| c.id == *id), self.drawn_in_card());
                let runs = card.as_ref().is_some_and(|c| c.src == FullSrc::BuiltIn || self.runs(c.module));
                if !own || seen < 150 || !runs || off && button {
                    bad.push(format!("{id} (panel off {off}): own {own}, {seen} px, runs {runs}, button {button}"));
                }
            }
        }
        say(bad.is_empty() && n > 30, &format!("islands: every one opens a card of its own with something in it, its panel on or off ({n}) {bad:?}"));
        // It works while its island is on, and rests when that's off too.
        self.expanded = false;
        self.free.card = None;
        self.settings.extra.insert("taskbar_on".into(), "0".into());
        let mut bad = Vec::new();
        for (id, title) in [("timer", "Timer"), ("water", "Water Reminder"), ("cpu", "System Monitor"), ("weather", "Weather"), ("agents", "AI Agents")] {
            let Some(i) = self.modules.iter().position(|m| m.title() == title) else { continue };
            self.settings.layout.picked = vec![id.to_string()];
            let with = self.runs(i);
            self.settings.layout.picked.clear();
            if !with || self.runs(i) {
                bad.push(id);
            }
        }
        say(bad.is_empty(), &format!("islands: with its panel off a feature runs for its island only {bad:?}"));
        // The styles without cards: a click opens the nearest panel that's
        // on; and with none on, the notch says so.
        self.free.held = false;
        let mut bad = Vec::new();
        for style in NotchStyle::ALL {
            self.settings.style = style;
            self.expanded = false;
            for off in ["", "Weather", "System Monitor", "Timer"] {
                self.settings.hidden_panels = vec![off.to_string()];
                let tabs = self.tab_list();
                for (id, it) in &all {
                    self.notch_shown = Some(Shown::Wide(it.clone()));
                    if self.shown_panel().is_some_and(|i| !tabs.contains(&i)) {
                        bad.push(format!("{style:?} {id} without {off}"));
                    }
                }
            }
            self.settings.hidden_panels = titles.clone();
            self.expanded = true;
            self.sync_free();
            self.hits.clear();
            let r = Rect::new(20.0, 20.0, 500.0, 240.0);
            self.gfx.begin(1.0);
            let t = self.t();
            self.draw_expanded(r, r, t);
            self.gfx.end();
            if self.hits.iter().any(|h| h.module != APP_HIT || h.id != GEAR) || self.hits.len() != 1 {
                bad.push(format!("{style:?} with no panels: {} hits", self.hits.len()));
            }
        }
        say(bad.is_empty(), &format!("no style opens a panel that's off {bad:?}"));
        (self.settings.hidden_panels, self.settings.layout) = (hidden, layout);
        self.expanded = false;
        out
    }
}

/// Trying it out as if the compositor couldn't be had.
pub static PLAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_as_even_as_they_can_be() {
        assert_eq!(balance(&[], &[]), Vec::<bool>::new());
        // One after the other, the first on the right.
        assert_eq!(balance(&[60.0, 60.0, 60.0, 60.0], &[None; 4]), [true, false, true, false]);
        // A long one on one side, the short ones on the other.
        let v = balance(&[60.0, 60.0, 60.0, 180.0], &[None; 4]);
        assert!(v[0] == v[1] && v[1] == v[2] && v[2] != v[3], "{v:?}");
        // One more: none of the others changes sides, and it goes on the
        // shorter one.
        assert_eq!(balance(&[90.0, 60.0, 70.0], &[Some(true), Some(false), None]), [true, false, false]);
        // A value that gets a little longer moves nothing.
        assert_eq!(balance(&[90.0, 60.0], &[Some(true), Some(false)]), [true, false]);
        // One ends, and both that stay are on one side: it's put right.
        let v = balance(&[90.0, 80.0], &[Some(true), Some(true)]);
        assert!(v[0] != v[1]);
    }

    #[test]
    fn short_alerts_are_pills() {
        let t = |k: &'static str, a: &str, b: &str| Toast::new(k, "", col::TEXT, a, b);
        let of = |t: &Toast| pill(t).map(|w| (w.label, w.value));
        assert_eq!(of(&t("volume", "Volume", "Output").right("60%")), Some((String::new(), "60%".into())));
        assert_eq!(of(&t("volume", "Volume", "Muted").right("60%")), Some((String::new(), "Muted".into())));
        assert_eq!(of(&t("caps", "Caps Lock", "On")), Some(("Caps Lock".into(), "On".into())));
        assert_eq!(of(&t("caps", "Caps Lock", "On").action("OK", 1)), None);
        assert_eq!(of(&t("notif", "Sam", "Hello")), None);
    }

    #[test]
    fn seats_in_a_row() {
        // The clock stays in the middle.
        assert_eq!(seats(&[100.0, 80.0, 60.0], 1, 500.0, 10.0, 1000.0, 14.0), [Some(400.0), Some(500.0), Some(580.0)]);
        // Near an end, all of them move in.
        let v = seats(&[100.0, 80.0, 60.0], 1, 20.0, 10.0, 1000.0, 14.0);
        assert_eq!(v, [Some(64.0), Some(164.0), Some(244.0)]);
        let v = seats(&[100.0, 80.0, 60.0], 1, 990.0, 10.0, 1000.0, 14.0);
        assert_eq!(v[2], Some(1000.0 - 14.0 - 30.0));
        // An open panel: those beside it that there's room for.
        let v = seats(&[100.0, 100.0, 600.0, 100.0, 100.0], 2, 500.0, 10.0, 1000.0, 14.0);
        assert_eq!(v, [None, Some(140.0), Some(500.0), Some(860.0), None]);
        // One that hardly fits is there anyway.
        assert!(seats(&[600.0], 0, 10.0, 6.0, 400.0, 14.0)[0].is_some());
        assert!(seats(&[], 0, 10.0, 6.0, 400.0, 14.0).is_empty());
    }

    #[test]
    fn options_and_the_taskbars() {
        let mut st = Settings::load();
        st.extra.clear();
        assert_eq!(shape(&st), Shape { gap: 8.0, between: 6.0, radius: 26.0, most: 4, opacity: 1.0 });
        let mut set = |k: &str, v: &str| {
            st.extra.insert(k.into(), v.into());
            shape(&st)
        };
        assert_eq!(set("notch_gap", "nonsense").gap, 8.0);
        assert_eq!(set("notch_gap", "900").gap, 24.0);
        assert_eq!(set("notch_most", "99").most, 6);
        assert_eq!(set("notch_corners", "soft").radius, 12.0);
        // The taskbar's: only if you say so, and it has some.
        set("bar_corners", "square");
        set("bar_opacity", "70");
        assert_eq!(set("bar_gap", "4").gap, 24.0);
        assert_eq!(set("notch_match", "1").gap, 24.0);
        let s = set("bar_style", "floating");
        assert_eq!((s.gap, s.radius, s.opacity), (4.0, 0.0, 0.7));
    }
}

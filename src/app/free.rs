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
}

/// What the notch keeps for these styles.
#[derive(Default)]
pub struct Free {
    /// Set up for them.
    on: bool,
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
    /// The island the panel grew out of, and its middle along the edge.
    open: Option<(u32, f32)>,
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

/// Around the clock (`None`), the first on its right, the next on its left,
/// and so on outward: so none changes sides when another comes or goes
/// behind it. "+N" (`more`) is at the right end.
pub fn around(n: usize, more: bool) -> Vec<Option<usize>> {
    let left = (0..n).filter(|k| k % 2 == 1).rev().map(Some);
    let right = (0..n).filter(|k| k % 2 == 0).map(Some);
    left.chain([None]).chain(right).chain(more.then_some(Some(usize::MAX))).collect()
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
        let (w, h) = match (self.settings.style, self.edge().vertical()) {
            (NotchStyle::Islands, false) => (1160.0, CANVAS_H + deep),
            (NotchStyle::Islands, true) => (CANVAS_W, 760.0),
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
        if on == self.free.on && live == self.free_live() {
            return;
        }
        self.free = Free { on, failed: self.free.failed, looked: -10.0, ..Default::default() };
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
            ShownItem::Live(_) => 94.0,
            ShownItem::W(w, _) => (24.0 + 23.0 + self.gfx.measure(&w.value, 13.0, Weight::Semi)).ceil().clamp(48.0, 150.0),
        }
    }

    /// A shape `along` x `depth` around `c` on the edge, off it by the gap.
    pub(super) fn free_rect(&self, c: f32, along: f32, depth: f32) -> Rect {
        let (cw, ch) = self.canvas;
        let g = self.edge_gap();
        match self.edge() {
            Edge::Top => Rect::new(c - along / 2.0, g, along, depth),
            Edge::Bottom => Rect::new(c - along / 2.0, ch - g - depth, along, depth),
            Edge::Left => Rect::new(g, c - along / 2.0, depth, along),
            Edge::Right => Rect::new(cw - g - depth, c - along / 2.0, depth, along),
        }
    }

    /// Where everything goes now; and the size of the main one.
    fn free_layout(&mut self) -> (Vec<Isle>, (f32, f32, f32)) {
        let target = self.target();
        let (along, depth, _) = target;
        let mode = self.mode();
        // (Islands: an alert is an island of its own, beside the clock.)
        let closed = mode == Mode::Collapsed || mode == Mode::Toast && self.has_isles();
        let bare = self.settings.style == NotchStyle::Bare;
        let vertical = self.edge().vertical();
        let span = if vertical { self.canvas.1 } else { self.canvas.0 };
        if closed {
            self.free.open = None;
        }
        if mode == Mode::Collapsed && self.look() == NotchStyle::Pill {
            // Stepping aside: a thin line.
            let r = self.free_rect(self.anchor, along, 5.0);
            return (vec![Isle { key: if bare { LINE } else { CLOCK }, rect: r, what: What::Line, plain: bare }], target);
        }
        let main = match mode {
            Mode::Expanded => What::Panel,
            Mode::Toast => What::Toast,
            Mode::Collapsed if self.has_isles() => What::Clock,
            Mode::Collapsed => What::Closed,
        };
        if !self.has_isles() {
            let c = self.anchor.clamp(along / 2.0 + SHADE, (span - along / 2.0 - SHADE).max(along / 2.0 + SHADE));
            // (Bare opens into a shape of its own.)
            let key = if bare && !closed { PANEL } else { CLOCK };
            return (vec![Isle { key, rect: self.free_rect(c, along, depth), what: main, plain: bare && closed }], target);
        }
        // The islands: which, and how long each is.
        let most = if self.free.all { usize::MAX } else { shape(&self.settings).most };
        let small = self.free.items.last().filter(|i| i.0.is_empty()).cloned();
        let alert = match small {
            _ if mode == Mode::Toast => Some((TOAST, What::Toast, along, depth)),
            Some(a) if closed => Some((ALERT, What::Item(a.1.clone()), self.isle_len(&a.1), if vertical { 46.0 } else { 34.0 })),
            _ => None,
        };
        let items: Vec<(String, ShownItem)> = self.free.items.iter().filter(|i| !i.0.is_empty()).cloned().collect();
        let depth0 = if vertical { 46.0 } else { 34.0 };
        let clock = self.clock_len();
        // (An alert takes the last one's place when there are as many as you
        // let it have; never the clock's.)
        let usual = items.len().min(most);
        let mut n = usual.min(if alert.is_some() { most - 1 } else { most });
        let more = items.len() > usual;
        let mut lens: Vec<f32> = items.iter().take(n).map(|i| self.isle_len(&i.1)).collect();
        let gap = shape(&self.settings).between;
        let extra = alert.as_ref().map_or(0.0, |a| a.2).max(160.0);
        while n > usize::from(alert.is_none()) && closed && lens.iter().sum::<f32>() + clock + gap * (n + 2) as f32 + extra > span - 2.0 * SHADE {
            n -= 1;
            lens.pop();
        }
        let hidden = items.len() - n;
        let mut row: Vec<(u32, What, f32, f32)> = Vec::new();
        for s in around(n, hidden > 0 && (more || alert.is_none())) {
            row.push(match s {
                None => (CLOCK, What::Clock, clock, depth0),
                Some(usize::MAX) => (MORE_ISLE, What::More(hidden), if vertical { 34.0 } else { 40.0 }, depth0),
                Some(k) => (key_of(&items[k].0), What::Item(items[k].1.clone()), lens[k], depth0),
            });
        }
        row.extend(alert);
        let mut at = row.iter().position(|r| r.0 == CLOCK).unwrap_or(0);
        let mut c = self.anchor;
        if !closed {
            let (key, oc) = self.free.open.unwrap_or((CLOCK, self.anchor));
            if let Some(k) = row.iter().position(|r| r.0 == key) {
                at = k;
            }
            c = oc;
            (row[at].1, row[at].2, row[at].3) = (main, along, depth);
        }
        let lens: Vec<f32> = row.iter().map(|r| r.2).collect();
        let seats = seats(&lens, at, c, gap, span, SHADE);
        let isles = row
            .into_iter()
            .zip(seats)
            .filter_map(|((key, what, len, deep), c)| Some(Isle { key, rect: self.free_rect(c?, len, deep), what, plain: false }))
            .collect();
        (isles, target)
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
        let goals: Vec<(u32, [f32; 3])> = self
            .free
            .isles
            .iter()
            .map(|i| (i.key, goal(i.rect)))
            .chain(self.free.leaving.iter().map(|l| (l.0.key, [clock, 0.0, goal(l.0.rect)[2] * 0.6])))
            .collect();
        let n = ((dt * 240.0).ceil() as usize).clamp(1, 32);
        let h = dt / n as f32;
        let mut far = 0.0f32;
        let first = self.free.springs.is_empty();
        let mut next = Vec::with_capacity(goals.len());
        for (key, g) in goals {
            let was = self.free.springs.iter().find(|s| s.0 == key).copied();
            let (_, mut x, mut v) = was.unwrap_or((key, if first { g } else { [clock, g[2], g[2]] }, [0.0; 3]));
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
        let dots = if self.mode() != Mode::Expanded { self.indicators() } else { Vec::new() };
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
            let melts = i.key != PANEL && i.key != LINE;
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
                CLOCK if vertical => ((g.w, g.h * 0.6), None),
                CLOCK => ((g.w * 0.6, g.h), None),
                PANEL if vertical => ((40.0 * k, 100.0 * k), None),
                PANEL => ((200.0 * k, 32.0 * k), None),
                TOAST if vertical => ((clock.w, clock.w), Some(mid(&clock))),
                TOAST => ((clock.h, clock.h), Some(mid(&clock))),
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
        // The notch's own window: the mouse, on the shapes and from there to
        // the edge.
        let edge = self.edge();
        let (cw, ch) = (pw as f32, ph as f32);
        let parts = self
            .free
            .isles
            .iter()
            .map(|i| {
                let r = if matches!(i.what, What::Line) { self.free_rect(self.anchor, 200.0, 8.0) } else { i.rect };
                let (x, y, r1, b) = ((r.x * k).round(), (r.y * k).round(), (r.r() * k).round(), (r.b() * k).round());
                let r = match edge {
                    Edge::Top => Rect::new(x, 0.0, r1 - x, b),
                    Edge::Bottom => Rect::new(x, y, r1 - x, ch - y),
                    Edge::Left => Rect::new(0.0, y, r1, b - y),
                    Edge::Right => Rect::new(x, y, cw - x, b - y),
                };
                (r, 0.0)
            })
            .collect();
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
        let r = self.free_rect(x[0], x[1], x[2]);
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
            What::Item(it) => {
                let vertical = self.edge().vertical();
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
                    _ => self.draw_shown(&Shown::Wide(it.clone()), left, right, vertical, false, t),
                }
                // (Display only: a click anywhere opens it.)
                self.hits.truncate(n);
            }
        }
    }

    // ------------------------------------------------------------ the mouse

    fn isle_under(&self, x: f32, y: f32) -> Option<&Isle> {
        // (From the shape to the edge too.)
        let g = self.edge_gap();
        let grown = |r: Rect| match self.edge() {
            Edge::Top => Rect::new(r.x, r.y - g, r.w, r.h + g),
            Edge::Bottom => Rect::new(r.x, r.y, r.w, r.h + g),
            Edge::Left => Rect::new(r.x - g, r.y, r.w + g, r.h),
            Edge::Right => Rect::new(r.x, r.y, r.w + g, r.h),
        };
        self.free.isles.iter().find(|i| grown(i.rect).contains(x, y))
    }

    /// The panel of the island under the mouse.
    pub(super) fn isle_owner(&self) -> Option<usize> {
        match &self.isle_under(self.mouse.0, self.mouse.1)?.what {
            What::Item(ShownItem::Live(i) | ShownItem::W(_, i)) => Some(*i),
            _ => None,
        }
    }

    /// Nothing opens now: it's on "+N", or what came out of it just did.
    pub(super) fn isles_calm(&self) -> bool {
        self.has_isles() && (self.t() < self.free.calm || self.isle_under(self.mouse.0, self.mouse.1).is_some_and(|i| i.key == MORE_ISLE))
    }

    /// The island under the mouse is the one that opens, on its own panel
    /// (the clock: the last one).
    pub(super) fn pick_isle(&mut self) {
        if !self.has_isles() {
            return;
        }
        let (x, y) = self.mouse;
        let Some(i) = self.isle_under(x, y).filter(|i| i.key != MORE_ISLE).cloned() else { return };
        let vertical = self.edge().vertical();
        let (c, m) = if vertical { (i.rect.cy(), y) } else { (i.rect.cx(), x) };
        let owner = self.isle_owner().filter(|&m| m < self.modules.len() && self.tab_list().contains(&m));
        if let Some(m) = owner.or_else(|| self.remembered_tab().filter(|_| i.key == CLOCK)) {
            if m != self.tab {
                self.modules[self.tab].blur();
                self.tab = m;
            }
        }
        // The mouse stays on the panel, wherever that has to go.
        let half = if vertical { 80.0 } else { 170.0 };
        // From another island: the panel goes over there, with what's in it,
        // and the island it leaves takes this one's shape.
        if let Some(from) = self.free.isles.iter().find(|p| matches!(p.what, What::Panel)).map(|p| p.key).filter(|&k| self.expanded && k != i.key) {
            for s in self.free.springs.iter_mut() {
                s.0 = if s.0 == from { i.key } else if s.0 == i.key { from } else { s.0 };
            }
            let still = reduce_motion(&self.settings);
            if let Some(Err(e)) = self.free.stage.as_mut().map(|s| s.swap(from, i.key, still)) {
                dlog(format!("compositor: {e}"));
            }
        }
        self.free.open = Some((i.key, c.clamp(m - half, m + half)));
    }

    /// The mouse moved: from an open island straight to the next one, and
    /// out of "+N" all of them.
    pub(super) fn hover_isles(&mut self) {
        if !self.has_isles() || self.look() == NotchStyle::Pill {
            return;
        }
        let Some(i) = self.isle_under(self.mouse.0, self.mouse.1) else { return };
        let (key, open) = (i.key, matches!(i.what, What::Panel | What::Toast));
        if key == MORE_ISLE {
            if !self.free.all {
                self.free.all = true;
                self.free.calm = self.t() + 0.5;
                self.request_frame();
            }
        } else if self.expanded {
            let busy = self.keyboard.is_some() || self.onboarding.is_some() || self.drag_files || self.press.is_some() || self.inner_drag.is_some();
            if !open && !busy {
                self.pick_isle();
                self.request_frame();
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
        let (ox, oy, k) = (self.origin.0 as f32, self.origin.1 as f32, self.scale);
        let r = RECT { left: (ox + r.x * k) as i32, top: (oy + r.y * k) as i32, right: (ox + r.r() * k) as i32, bottom: (oy + r.b() * k) as i32 };
        let Some(hwnd) = self.free.stage.as_ref().map(|s| s.hwnd) else { return };
        if let Some((lum, unrest)) = crate::glass::look_behind(hwnd, r) {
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
        self.sync_free();
        self.set_isles(items);
        self.free.held = true;
        self.settle_free(1.0);
        let mut row = self.free.isles.clone();
        row.sort_by(|a, b| a.rect.x.total_cmp(&b.rect.x));
        let apart = row.windows(2).all(|p| (p[1].rect.x - p[0].rect.r() - 6.0).abs() < 0.1);
        let gaps = row.windows(2).all(|p| self.isle_under(p[0].rect.r() + 3.0, 20.0).is_none());
        let keys: Vec<u32> = row.iter().map(|i| i.key).collect();
        let want: Vec<u32> = [key_of("w3"), key_of("w1"), CLOCK, key_of("w0"), key_of("w2"), MORE_ISLE].into();
        say(keys == want && apart && gaps && matches!(row[5].what, What::More(2)), &format!("islands: four around the clock, the rest behind +N, and nothing takes the mouse between them {}", if keys == want && apart && gaps { String::new() } else { format!("{apart} {gaps} {:?} {row:?}", self.look()) }));
        let at = |a: &App, key: u32| a.free.isles.iter().find(|i| i.key == key).map_or((-1e4, -1e4), |i| (i.rect.cx(), i.rect.cy()));
        let go = |a: &mut App, key: u32| {
            a.mouse = at(a, key);
            a.hover = true;
            a.hover_isles();
            a.step_free(1.0);
        };
        go(self, key_of("w0"));
        let first = self.expanded && self.tab == tabs[0] && self.free.open.is_some_and(|o| o.0 == key_of("w0")) && self.isle_under(self.mouse.0, self.mouse.1).is_some_and(|i| matches!(i.what, What::Panel));
        // (The mouse stays on: straight on to the next one.)
        let near = self.free.isles.iter().find(|i| matches!(i.what, What::Item(_))).map(|i| i.key);
        let next = near.is_some_and(|k| {
            go(self, k);
            self.expanded && self.free.open.is_some_and(|o| o.0 == k) && self.isle_under(self.mouse.0, self.mouse.1).is_some_and(|i| matches!(i.what, What::Panel))
        });
        say(first && next, "islands: hovering one opens its own panel, and straight on to the next island opens that one");
        self.expanded = false;
        self.leave_isles();
        self.step_free(1.0);
        go(self, MORE_ISLE);
        let all = !self.expanded && self.free.all && self.free.isles.iter().filter(|i| matches!(i.what, What::Item(_))).count() == 6;
        self.leave_isles();
        self.step_free(1.0);
        let back = self.free.isles.iter().any(|i| i.key == MORE_ISLE);
        say(all && back, "islands: resting on +N shows all of them, leaving puts them back");
        // An alert: an island of its own, in the last one's place; the clock
        // stays. A small one too.
        let count = |a: &App| a.free.isles.iter().filter(|i| matches!(i.what, What::Item(_)) && i.key != ALERT).count();
        let card = Toast::new("demo", glyph::BELL, col::ACCENT, "Test", "An alert");
        self.toast = Some((card, f64::MAX));
        self.step_free(1.0);
        let clock = self.free.isles.iter().any(|i| i.key == CLOCK && matches!(i.what, What::Clock) && i.rect.w == self.clock_len());
        let big = self.free.isles.iter().find(|i| i.key == TOAST).is_some_and(|i| matches!(i.what, What::Toast) && i.rect.w == 380.0 && i.rect.r() < self.canvas.0);
        let three = count(self) == 3;
        self.toast = None;
        self.free.items.push((String::new(), ShownItem::W(w(9), usize::MAX)));
        self.step_free(1.0);
        let small = self.free.isles.iter().any(|i| i.key == ALERT) && self.free.isles.iter().any(|i| matches!(i.what, What::Clock)) && count(self) == 3;
        self.free.items.pop();
        self.step_free(1.0);
        say(clock && big && three && small && count(self) == 4, "islands: an alert is an island of its own, in the last one's place, and the clock stays");
        self.free.items.clear();
        self.free.leaving.clear();
        self.step_free(1.0);
        let melted = self.free.leaving.len() == 5 && self.free.isles.len() == 1;
        self.settings.extra.insert("reduce_motion".into(), "1".into());
        self.free.leaving.clear();
        self.step_free(1.0);
        say(melted && self.free.leaving.is_empty(), "islands: ones that end melt back into the clock");

        (self.settings, self.expanded, self.tab) = (saved.0, saved.1, saved.2);
        (self.mouse, self.hover, self.free.held) = ((-1e4, -1e4), false, false);
        self.sync_free();
        self.canvas = (CANVAS_W, CANVAS_H);
        (self.scale, self.anchor) = (saved.3, saved.4);
        self.place();
        out
    }
}

/// Trying it out as if the compositor couldn't be had.
pub static PLAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn islands_sit_around_the_clock() {
        assert_eq!(around(0, false), [None]);
        assert_eq!(around(1, false), [None, Some(0)]);
        assert_eq!(around(4, true), [Some(3), Some(1), None, Some(0), Some(2), Some(usize::MAX)]);
        // One more behind them: none of the others changes sides.
        for n in 0..6 {
            let (a, b) = (around(n, false), around(n + 1, false));
            assert_eq!(a, b.into_iter().filter(|k| *k != Some(n)).collect::<Vec<_>>());
        }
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

//! The bar in the styles but Notch (Settings > Taskbar > Style): islands,
//! one floating bar, Windows' own shape along the edge, or no background at
//! all; at the bottom or the top of the screen.
//!
//! What's in it, its clicks and its pop-ups are the same (items.rs); only
//! where things sit and how the shapes are drawn differ. Windows' compositor
//! draws them (comp.rs): this program paints the content when it changes and
//! says where the shapes go, and nothing of it runs while they move. The
//! bar's own window lies over that, unseen, and takes the mouse on the
//! shapes only: between them it reaches the window underneath.
//!
//! Without the compositor (or Liquid Glass before Windows 11) the bar draws
//! the shapes itself, on springs of its own, as the notch style does.
//!
//! `--beside` tries it all out next to Windows' own taskbar.

use std::time::{Duration, Instant};

use nookly_core::barcfg::Style;
use nookly_core::gfx::*;
use nookly_core::ui::{Hit, Ui};
use nookly_core::glass;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, ID2D1PathGeometry};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{Bar, Pop, Spring, bubble, comp, items};

/// Room at the screen's sides.
pub const SIDE: f32 = 8.0;
/// Between two islands.
pub const ISLE_GAP: f32 = 8.0;
/// Between the bar and a pop-up, and between two pop-ups.
const POP_GAP: f32 = 8.0;
const SUB_GAP: f32 = 6.0;
/// Room for the shadow (past the bar, toward the windows).
const SHADE: f32 = 18.0;
const POP_RAD: f32 = 16.0;
/// Painting's memory is given back this long after the last picture.
const TRIM_MS: u128 = 3000;

/// (stiffness, damping ratio) of the centre, the width and the height: the
/// notch's.
/// The first grip's key on the stage (the islands' are their sections).
const GRIPS: u32 = 1000;
/// The solid bar's, under the rest, and the show-desktop button's.
const SOLID: u32 = 900;
const CORNER: u32 = 901;
/// How wide the button in the corner is.
const CORNER_W: f32 = 8.0;
const BAR_SPRINGS: comp::Springs = [(22.0, 0.8), (19.0, 0.55), (16.0, 0.62)];
const SLIDE: (f32, f32) = (16.0, 0.72);

/// What the bar keeps for these styles.
#[derive(Default)]
pub struct Free {
    /// Set up for them.
    on: bool,
    stage: Option<comp::Stage>,
    /// The compositor can't be had.
    failed: bool,
    /// Where its window takes the mouse now.
    caught: Option<(RECT, Vec<(Rect, f32)>)>,
    /// The shapes as last drawn: (key, x, width).
    drawn: Vec<(u32, f32, f32)>,
    /// Their springs when the bar draws them itself: (key, centre, width).
    springs: Vec<(u32, Spring, Spring)>,
    /// All of the strip is one bar now (a window is maximized), or was until
    /// then: it sinks into the edge.
    solid: bool,
    sinks: Option<Instant>,
    /// The edge it was set up for.
    edge: (bool, bool),
    /// When it was last painted (None: the memory for it is given back).
    painted: Option<Instant>,
}

/// The shapes under what `plan` laid out: an island for each section, one
/// bar from `x0` on, or along the whole edge (`w` wide). Whole pixels (`k`
/// to a DIP), so nothing is soft at rest.
pub fn shapes(p: &items::Plan, x0: f32, around: f32, style: Style, w: f32, k: f32) -> Vec<(u32, f32, f32)> {
    let snap = |v: f32| (v * k).round() / k;
    match style {
        Style::Classic => vec![(0, 0.0, w)],
        Style::Islands | Style::Bare => p.secs.iter().map(|s| (s.id as u32, snap(s.x - around), snap(s.view + 2.0 * around))).collect(),
        _ => vec![(0, snap(x0), snap(p.width))],
    }
}

/// The same shape for a bar on a side edge: laid out as if along the top or
/// bottom, with across and down changed.
fn turn_goal(g: comp::Goal) -> comp::Goal {
    let across = g.base - g.up * g.h;
    comp::Goal {
        x: across,
        w: g.h,
        h: g.w,
        base: g.x + g.w / 2.0,
        up: 0.5,
        // What stood on its base does so sideways.
        hold: g.up * 2.0 - 1.0,
        from: (g.from.1, g.from.0),
        ..g
    }
}

/// A shape of these styles drawn by this program (not the compositor).
/// `behind`: what's behind it, for glass, and where that goes.
pub fn draw_shape(g: &mut Gfx, geo: &ID2D1PathGeometry, r: Rect, theme: &Theme, light: bool, opacity: f32, behind: Option<(ID2D1Bitmap, Rect)>) {
    if let Some((bmp, at)) = behind {
        g.push_layer(Some(geo), 1.0);
        g.image_rr(&bmp, at, 0.0);
        g.pop_layer();
    }
    g.fill_geometry(geo, col::NOTCH.with_a(opacity));
    g.push_layer(Some(geo), 1.0);
    if theme.glass {
        g.glass_rim(geo, light, r.h);
        g.glass_sheen(Rect::new(r.x, r.y, r.w, r.h * 0.4), if light { 0.14 } else { 0.07 });
    } else {
        g.stroke_geometry_raw(geo, hex(0xFFFFFF).with_a(0.10), 2.0);
    }
    g.pop_layer();
}

impl Bar {
    /// Any style but Notch.
    pub fn is_free(&self) -> bool {
        self.shape.style != Style::Notch
    }

    /// Windows' compositor draws it.
    pub fn live(&self) -> bool {
        self.free.stage.is_some()
    }

    /// The top of the bar in its window (DIPs): off the edge by its gap.
    pub fn bar_y(&self) -> f32 {
        if self.shape.top { (self.shape.gap * self.scale).round() / self.scale } else { 0.0 }
    }

    /// How tall its window is: the bar and its gap to the edge.
    pub fn strip_px(&self) -> i32 {
        if !self.is_free() {
            return (crate::BAR_H * self.scale).ceil() as i32;
        }
        (self.shape.height * self.scale).round() as i32 + (self.shape.gap * self.scale).round() as i32
    }

    /// What a fixed bar keeps free of windows: as much on its other side as
    /// on the edge's.
    pub fn reserve_px(&self) -> i32 {
        if !self.is_free() {
            return (crate::BAR_H * self.scale).round() as i32;
        }
        self.strip_px() + (self.shape.gap * self.scale).round() as i32
    }

    /// On a side edge everything here goes on as if it were along the top (the
    /// left one) or the bottom (the right one): x runs down, y across. This
    /// turns a place on the bar to where it is in its window, and back.
    pub fn turn(&self, r: Rect) -> Rect {
        bubble::turned(self.shape.side, r)
    }

    pub fn turn_pt(&self, p: (f32, f32)) -> (f32, f32) {
        if self.shape.side { (p.1, p.0) } else { p }
    }

    /// Its window's size (pixels).
    pub fn window_px(&self) -> (i32, i32) {
        let (w, h) = (self.mon.right - self.mon.left, self.mon.bottom - self.mon.top);
        if self.shape.side { (self.strip_px(), h) } else { (w, self.strip_px()) }
    }

    /// This much of the screen along the bar's edge (pixels).
    pub fn edge_px(&self, n: i32) -> RECT {
        let m = self.mon;
        match (self.shape.side, self.shape.top) {
            (false, true) => RECT { bottom: m.top + n, ..m },
            (false, false) => RECT { top: m.bottom - n, ..m },
            (true, true) => RECT { right: m.left + n, ..m },
            (true, false) => RECT { left: m.right - n, ..m },
        }
    }

    /// Its window's top left on the screen.
    pub fn origin(&self) -> (i32, i32) {
        let r = self.edge_px(self.strip_px());
        (r.left, r.top)
    }

    /// The strip of the screen it's on.
    pub fn strip(&self) -> RECT {
        let hpx = if self.is_free() { self.strip_px() } else { (crate::BAR_H * self.scale).round() as i32 };
        self.edge_px(hpx)
    }

    /// A line of the screen just past a strip (to see if anything changed).
    pub fn past(&self, r: RECT) -> RECT {
        match (self.shape.side, self.shape.top) {
            (false, true) => RECT { top: r.bottom + 2, bottom: r.bottom + 6, ..r },
            (false, false) => RECT { top: r.top - 6, bottom: r.top - 2, ..r },
            (true, true) => RECT { left: r.right + 2, right: r.right + 6, ..r },
            (true, false) => RECT { left: r.left - 6, right: r.left - 2, ..r },
        }
    }

    /// Set up (or put away) what the style is drawn with.
    pub fn sync_drawing(&mut self) {
        let on = self.is_free();
        let glass = self.theme().glass;
        let live = on && !crate::demo() && !self.free.failed && (!glass || comp::live_glass());
        let edge = (self.shape.side, self.shape.top);
        if on != self.free.on || live != self.live() || on && edge != self.free.edge {
            self.free.edge = edge;
            self.drop_pops();
            self.free.on = on;
            self.free.caught = None;
            self.free.drawn.clear();
            self.free.springs.clear();
            self.free.stage = None;
            if live {
                self.free.stage = comp::Stage::new();
                self.free.failed = self.free.stage.is_none();
            }
            self.new_gfx(10, 10);
            self.width = Spring::default();
            self.depth = Spring::default();
        }
    }

    /// Another drawing surface (and nothing kept for the last).
    fn new_gfx(&mut self, w: i32, h: i32) {
        // (Small pictures: painted without the GPU.)
        if let Ok(g) = if self.is_free() { Gfx::small(w, h) } else { Gfx::new(w, h) } {
            self.gfx = Some(g);
            self.icons = crate::Icons::default();
            self.faces.forget_bitmaps();
            self.backdrop = None;
        }
    }

    /// The compositor let us down: the bar draws itself from now on.
    fn no_stage(&mut self, e: windows::core::Error) {
        crate::dbg_log(&format!("compositor: {e}"));
        self.free.failed = true;
        self.sync_drawing();
        self.size_window();
        self.dirty = true;
    }

    /// Close what's open and give its windows back.
    pub fn drop_pops(&mut self) {
        self.set_pop(None);
        for b in [self.pop_b.take(), self.sub_b.take()].into_iter().flatten() {
            let mut b = b;
            b.clear_thumbs();
            unsafe {
                let _ = windows::Win32::System::Ole::RevokeDragDrop(b.hwnd);
                let _ = DestroyWindow(b.hwnd);
            }
        }
    }

    /// The compositor's window, under the bar's own: the strip and room for
    /// the shadow.
    pub fn place_stage(&mut self) {
        let mut r = self.strip();
        let shade = self.shade();
        match (self.shape.side, self.shape.top) {
            (false, true) => r.bottom += shade,
            (false, false) => r.top -= shade,
            (true, true) => r.right += shade,
            (true, false) => r.left -= shade,
        }
        let above = self.hwnd;
        if let Some(s) = self.free.stage.as_mut() {
            s.place(r, above);
            s.show(true);
        }
    }

    fn shade(&self) -> i32 {
        // (The solid bar reaches the windows, past the gap.)
        let far = if self.can_solid() { SHADE.max(self.shape.gap) } else { SHADE };
        (far * self.scale).round() as i32
    }

    /// Its shapes go by other keys (sections changed places).
    pub fn rekey(&mut self, f: &dyn Fn(u32) -> u32) {
        if !self.shape.split() {
            return;
        }
        if let Some(s) = self.free.stage.as_mut() {
            s.rekey(f);
        }
        for s in self.free.springs.iter_mut() {
            s.0 = f(s.0);
        }
    }

    pub fn solid(&self) -> bool {
        self.free.solid
    }

    /// Along the whole edge, over all it keeps free of windows (so nothing
    /// but the background changes: not the windows, nor what's on the bar).
    pub fn set_solid(&mut self, on: bool) {
        if on != self.free.solid {
            self.free.solid = on;
            self.free.sinks = (!on).then(Instant::now);
            self.dirty = true;
        }
    }

    /// The show-desktop button in the screen's far corner, in the styles
    /// that have none of their own there.
    fn corner(&self) -> Option<Rect> {
        let own = self.shape.style == Style::Classic && !self.autohide();
        (self.is_free() && !own && nookly_core::barcfg::flag(&self.settings, "bar_desktop", false)).then(|| Rect::new(self.w - CORNER_W, 0.0, CORNER_W, self.h))
    }

    /// What's seen of it: a small upright pill, longer under the mouse.
    fn corner_mark(&self, r: Rect) -> Rect {
        let h = if r.contains(self.mouse.0, self.mouse.1) { 34.0 } else { 24.0 };
        Rect::new(r.r() - 6.0, self.bar_y() + (self.shape.height - h) / 2.0, 5.0, h)
    }

    /// The bar's shape (all of it, or its widest island), for Ambience.
    pub fn free_body(&self) -> Rect {
        if self.free.solid {
            let g = self.shape.gap;
            return Rect::new(0.0, self.bar_y() - g, self.w, self.shape.height + 2.0 * g);
        }
        let v: &[(u32, f32, f32)] = self.plan.as_ref().map_or(&[], |p| &p.isles);
        let (x, w) = v.iter().filter(|_| self.shape.style != Style::Bare).max_by(|a, b| a.2.total_cmp(&b.2)).map_or((0.0, 0.0), |i| (i.1, i.2));
        Rect::new(x, self.bar_y(), w, self.shape.height)
    }

    /// Does the mouse moving here change anything that's drawn?
    pub fn sees_move(&self, to: (f32, f32)) -> bool {
        self.drag.is_some() || self.carrying() || matches!(self.breaks, Some(Some(_))) || self.scrolls_at(to.0) != self.scrolls_at(self.mouse.0) || self.hit_at(to.0, to.1) != self.hit_at(self.mouse.0, self.mouse.1)
    }

    pub fn step_free(&mut self, dt: f32, out: bool) -> bool {
        let reduce = self.reduce_motion();
        let mut moving = false;
        for b in [self.pop_b.as_mut(), self.sub_b.as_mut()].into_iter().flatten() {
            if b.active() {
                moving |= b.step(dt, reduce);
            }
        }
        let want = if out { self.shape.height } else { 0.0 };
        let mut isles = self.plan.as_ref().map(|p| p.isles.clone()).unwrap_or_default();
        if isles != self.free.drawn {
            self.dirty = true;
        }
        if self.free.solid {
            isles = vec![(SOLID, 0.0, self.w)];
        }
        if self.live() || reduce {
            // (DWM moves it.)
            if self.depth.pos != want {
                self.depth = Spring { pos: want, vel: 0.0 };
                self.dirty = true;
            }
            self.free.springs = isles.iter().map(|&(k, x, w)| (k, Spring { pos: x + w / 2.0, vel: 0.0 }, Spring { pos: w, vel: 0.0 })).collect();
        } else {
            let mut next = Vec::with_capacity(isles.len());
            let n = ((dt * 240.0).ceil() as usize).clamp(1, 32);
            let h = dt / n as f32;
            for &(key, x, w) in &isles {
                let c = x + w / 2.0;
                let (mut sx, mut sw) = self.free.springs.iter().find(|s| s.0 == key).map_or((Spring { pos: c, vel: 0.0 }, Spring { pos: w * 0.6, vel: 0.0 }), |s| (s.1, s.2));
                for _ in 0..n {
                    sx.step(c, h, BAR_SPRINGS[0].0, BAR_SPRINGS[0].1);
                    sw.step(w, h, BAR_SPRINGS[1].0, BAR_SPRINGS[1].1);
                }
                if (sx.pos - c).abs() + (sw.pos - w).abs() < 0.3 && sx.vel.abs() + sw.vel.abs() < 6.0 {
                    (sx, sw) = (Spring { pos: c, vel: 0.0 }, Spring { pos: w, vel: 0.0 });
                } else {
                    moving = true;
                }
                next.push((key, sx, sw));
            }
            self.free.springs = next;
            if self.depth.pos != want {
                for _ in 0..n {
                    self.depth.step(want, h, SLIDE.0, SLIDE.1);
                }
                self.depth.pos = self.depth.pos.max(0.0);
                if (self.depth.pos - want).abs() < 0.3 && self.depth.vel.abs() < 6.0 {
                    self.depth = Spring { pos: want, vel: 0.0 };
                }
                self.dirty = true;
                moving = true;
            }
        }
        let before = self.popup;
        moving |= self.step_hover();
        moving |= self.step_peek();
        if self.attention_moving() {
            self.dirty = true;
            moving = true;
        }
        moving || self.popup != before
    }

    /// Point the pop-up at `p`: over its tile, a little off the bar, on the
    /// screen.
    pub fn aim_pop_free(&mut self, p: Pop) {
        // (Beside a bar on a side edge: as long as it's tall, and as far out
        // as it's wide.)
        let (w, h) = self.turn_pt(items::pop_size(self, p));
        let ax = match p {
            Pop::App(_, x) | Pop::Overflow(_, x) | Pop::Group(_, x) | Pop::Widget(_, x) | Pop::Tray(x) | Pop::Menu(x) => x,
        };
        let up = !self.shape.top;
        let off = POP_GAP + if self.free.solid { self.shape.gap } else { 0.0 };
        let base = if up { self.bar_y() - off } else { self.bar_y() + self.shape.height + off };
        let g = self.pop_goal(ax, w, h, base, items::TILE, up);
        self.make_pop();
        if let Some(b) = self.pop_b.as_mut() {
            if b.goal != Some(g) {
                b.open(g);
                self.dirty = true;
            }
        }
    }

    /// The windows of an app in a grid: on the far side of the grid.
    pub fn aim_sub_free(&mut self, main: bubble::Goal, cell_x: f32) {
        let Some(g) = self.sub_b.as_ref().and_then(|b| b.goal) else { return };
        let up = !self.shape.top;
        let base = if up { main.base - main.h - SUB_GAP } else { main.base + main.h + SUB_GAP };
        let g = self.pop_goal(cell_x, g.w, g.h, base, g.from_w, up);
        if let Some(b) = self.sub_b.as_mut() {
            if b.goal != Some(g) {
                b.open(g);
                self.dirty = true;
            }
        }
    }

    /// On whole pixels, and on the screen.
    fn pop_goal(&self, ax: f32, w: f32, h: f32, base: f32, from_w: f32, up: bool) -> bubble::Goal {
        let snap = |v: f32| (v * self.scale).round() / self.scale;
        let w = snap(w.min(self.max_bar_w()));
        let x = snap((ax - w / 2.0).clamp(SIDE, (self.w - SIDE - w).max(SIDE)));
        bubble::Goal { cx: x + w / 2.0, w, h: snap(h), base: snap(base), from_w, float: Some(up) }
    }

    pub fn render_free(&mut self, theme: Theme) {
        let isles = self.plan.as_ref().map(|p| p.isles.clone()).unwrap_or_default();
        self.free.drawn = isles.clone();
        let body = self.free_body();
        self.tell_shape(body);
        let t = self.t();
        if self.live() {
            if let Err(e) = self.render_live(theme, &isles, t) {
                return self.no_stage(e);
            }
        } else {
            self.render_plain(theme, t);
        }
        self.render_bubble(false, theme, t);
        self.render_bubble(true, theme, t);
    }

    /// The content (and what can be clicked) into the drawing surface.
    fn draw_content(&mut self, g: &mut Gfx, t: f64) {
        let mut hits = Vec::new();
        let content = self.content();
        // (Nothing lights up under a section on its way.)
        let mouse = if self.carried().is_some() { (-1e4, -1e4) } else { self.turn_pt(self.mouse) };
        let plan = self.plan.clone();
        if let Some(p) = &plan {
            let mut ui = Ui { g: &mut *g, hits: &mut hits, module: 0, mouse, t };
            items::draw(self, &mut ui, content, p);
        }
        // The screen's far corner, as Windows' own has it: the desktop.
        if self.shape.style == Style::Classic && !self.autohide() {
            let r = self.turn(Rect::new(self.w - 8.0, 0.0, 8.0, self.h));
            if r.contains(mouse.0, mouse.1) {
                g.fill_rr_raw(self.turn(Rect::new(self.w - 4.0, self.h / 2.0 - 10.0, 2.0, 20.0)), 1.0, g.theme.text.with_a(0.7));
            }
            hits.push(Hit { rect: r, module: 0, id: items::DESKTOP, tip: "" });
        }
        if let Some(r) = self.corner() {
            let m = self.corner_mark(r);
            let r = self.turn(r);
            let hot = r.contains(mouse.0, mouse.1);
            g.fill_rr_raw(self.turn(Rect::new(m.cx() - 1.0, m.y + 5.0, 2.0, m.h - 10.0)), 1.0, g.theme.text.with_a(if hot { 0.95 } else { 0.5 }));
            hits.push(Hit { rect: r, module: 0, id: items::DESKTOP, tip: "" });
        }
        for h in hits.iter_mut() {
            h.rect = self.turn(h.rect);
        }
        self.hits = hits;
    }

    fn fit_gfx(&mut self) -> Gfx {
        let (w, h) = self.window_px();
        let mut g = self.gfx.take().expect("gfx");
        let _ = g.resize(w, h);
        g
    }

    fn render_live(&mut self, theme: Theme, isles: &[(u32, f32, f32)], t: f64) -> windows::core::Result<()> {
        let k = self.scale;
        let out = self.depth.pos > 0.0;
        let still = self.reduce_motion();
        let shade = self.shade();
        // The content's place on the stage.
        let top = if self.shape.top { 0.0 } else { shade as f32 };
        let bar_y = top + (self.bar_y() * k).round();
        let bh = (self.shape.height * k).round();
        let classic = self.shape.style == Style::Classic;
        let bare = self.shape.style == Style::Bare;
        let grips: Vec<f32> = if self.breaks.is_some() { self.break_grips().into_iter().map(|g| g.2).collect() } else { Vec::new() };
        if out {
            let mut g = self.fit_gfx();
            g.theme = theme;
            g.begin(k);
            self.draw_content(&mut g, t);
            let ok = g.end();
            let (w, h) = (g.pw as u32, g.ph as u32);
            let mut px = g.pixels();
            self.gfx = Some(g);
            self.free.painted = Some(Instant::now());
            if !ok {
                self.dirty = true;
                return Ok(());
            }
            // (Bare that can turn solid: each part is content only, rather
            // than all of the stage, so that one bar can come under them.)
            let solid = self.free.solid;
            let turns = self.can_solid();
            if bare && !solid {
                comp::halo(&mut px, w as usize, h as usize, (1.5 * k).round() as usize, theme.bg.with_a(1.0));
            }
            let look = comp::Look {
                radius: (self.shape.radius * k).round(),
                fill: theme.bg.with_a(theme.bg.a * self.shape.opacity),
                glass: theme.glass,
                light: self.glass_light,
                bare: bare && !turns,
                shadow: !classic,
                line: match (classic, self.shape.top) {
                    (false, _) => 0,
                    (true, true) => -1,
                    (true, false) => 1,
                } * if self.shape.side { 2 } else { 1 },
                scale: k,
            };
            // (Classic's sides are off the screen.)
            let over = if classic { 40.0 } else { 0.0 };
            let sinks = self.free.sinks.is_some_and(|t| t.elapsed().as_secs_f32() < 1.0);
            let whole = solid || sinks || turns && bare;
            let held = self.carried().filter(|_| self.shape.split());
            let mut goals: Vec<comp::Goal> = isles
                .iter()
                .map(|&(key, x, w)| {
                    let shift = held.filter(|h| *h as u32 == key).map_or(0.0, |h| (self.off(h) * k).round());
                    let x = x + shift / k;
                    let (x, w) = ((x * k).round() - over, (w * k).round() + over * 2.0);
                    comp::Goal { key, x, w, h: bh, base: bar_y, from: (if whole { w } else { w * 0.6 }, bh), plain: solid || turns && bare, shift, ..Default::default() }
                })
                .collect();
            if solid || sinks {
                goals.push(self.solid_goal(isles, bar_y, bh, look.radius, solid));
            }
            if let Some(m) = self.corner().map(|r| self.corner_mark(r)) {
                let (x, w, h) = ((m.x * k).round(), (m.w * k).round(), (m.h * k).round());
                goals.push(comp::Goal { key: CORNER, x, w, h, base: bar_y + (bh / 2.0).round(), up: 0.5, from: (w, h), plain: solid || turns && bare, ..Default::default() });
            }
            // (The grips at the breaks are between the islands: each on a
            // small one of its own.)
            if isles.len() > 1 {
                let (gw, gh) = ((18.0 * k).round(), (36.0 * k).round());
                goals.extend(grips.iter().zip(GRIPS..).map(|(x, key)| {
                    let base = bar_y + ((bh - gh) / 2.0).round();
                    comp::Goal { key, x: (x * k - gw / 2.0).round(), w: gw, h: gh, base, from: (gw * 0.4, gh), ..Default::default() }
                }));
            }
            if self.shape.side {
                goals = goals.into_iter().map(turn_goal).collect();
            }
            let at = self.turn_pt((0.0, top));
            if let Some(s) = self.free.stage.as_mut() {
                s.settled = turns;
                s.paint(w, h, &px, at)?;
                s.go(look, &goals, &BAR_SPRINGS, still)?;
            }
        } else {
            self.hits.clear();
        }
        let away = (self.strip_px() + shade) as f32 * if self.shape.top { -1.0 } else { 1.0 };
        if let Some(s) = self.free.stage.as_mut() {
            s.slide(if out { 0.0 } else { away }, SLIDE, still, self.shape.side)?;
        }
        // Its own window: the mouse, on the shapes and from there to the edge.
        let strip = self.strip();
        let (long, h) = self.turn_pt(((strip.right - strip.left) as f32, (strip.bottom - strip.top) as f32));
        // (The breaks too, while they're moved.)
        let parts: Vec<(Rect, f32)> = if out && self.free.solid {
            vec![(Rect::new(0.0, 0.0, long, h), 0.0)]
        } else if out {
            let corner = self.corner().map(|r| {
                let x = (r.x * k).floor();
                (Rect::new(x, 0.0, long - x, h), 0.0)
            });
            isles.iter().map(|&(_, x, w)| (Rect::new((x * k).round(), 0.0, (w * k).round(), h), 0.0)).chain(grips.iter().map(|x| (Rect::new(((x - 8.0) * k).round(), 0.0, (16.0 * k).round(), h), 0.0))).chain(corner).collect()
        } else if self.fullscreen {
            Vec::new()
        } else {
            let span = isles.iter().fold((f32::MAX, 0.0f32), |s, i| (s.0.min(i.1), s.1.max(i.1 + i.2)));
            vec![(Rect::new(span.0 * k, if self.shape.top { 0.0 } else { h - 2.0 }, (span.1 - span.0).max(0.0) * k, 2.0), 0.0)]
        };
        let parts = parts.into_iter().map(|p| (self.turn(p.0), p.1)).collect();
        let now = Some((strip, parts));
        if now != self.free.caught {
            crate::dbg_log(&format!("catches {:?} (out {out}, depth {:.1})", now.as_ref().map(|n| n.1.iter().map(|p| (p.0.x, p.0.w)).collect::<Vec<_>>()), self.depth.pos));
            if let Some((r, p)) = &now {
                comp::catch_mouse(self.hwnd, *r, p);
            }
            self.free.caught = now;
        }
        Ok(())
    }

    /// The solid bar on the stage: from as wide as what's on it to past the
    /// screen's sides, and from the edge to the windows. Leaving, it sinks
    /// into the edge.
    fn solid_goal(&self, isles: &[(u32, f32, f32)], bar_y: f32, bh: f32, radius: f32, on: bool) -> comp::Goal {
        let k = self.scale;
        let (over, gap) = (radius + (4.0 * k).round(), (self.shape.gap * k).round());
        let (w, h) = ((self.w * k).round() + 2.0 * over, bh + 2.0 * gap + over);
        let (base, up) = if self.shape.top { (bar_y - gap - over, 0.0) } else { (bar_y + bh + gap + over, 1.0) };
        let (a, b) = isles.iter().fold((f32::MAX, 0.0f32), |s, i| (s.0.min(i.1), s.1.max(i.1 + i.2)));
        let from = if on { (((b - a).max(0.0) * k).round(), bh + gap + over) } else { (w, over * 0.5) };
        comp::Goal { key: SOLID, x: -over, w, h, base, up, from, at: Some(((a + b) / 2.0 * k).round()).filter(|_| on), flat: true, closing: !on, ..Default::default() }
    }

    /// Drawn by the bar itself, all of it into its own window.
    fn render_plain(&mut self, theme: Theme, t: f64) {
        let k = self.scale;
        let mut g = self.fit_gfx();
        g.theme = theme;
        g.begin(k);
        let away = (1.0 - self.depth.pos / self.shape.height) * self.h * if self.shape.top { -1.0 } else { 1.0 };
        let shapes: Vec<Rect> = self.free.springs.iter().map(|(key, c, w)| Rect::new(c.pos - w.pos / 2.0 + self.carried().filter(|h| self.shape.split() && *h as u32 == *key).map_or(0.0, |h| self.off(h)), self.bar_y() + away, w.pos.max(0.0), self.shape.height)).collect();
        if self.depth.pos < 0.5 {
            self.hits.clear();
            if let (false, Some(a), Some(b)) = (self.fullscreen, shapes.first(), shapes.last()) {
                let y = if self.shape.top { 0.0 } else { self.h - 2.0 };
                g.fill_rect(self.turn(Rect::new(a.x, y, b.r() - a.x, 2.0)), hex(0x000000).with_a(0.012));
            }
        } else {
            for r in &shapes {
                // (From the shape to the edge, for the mouse.)
                g.fill_rect(self.turn(Rect::new(r.x, 0.0, r.w, self.h)), hex(0x000000).with_a(0.012));
                let classic = self.shape.style == Style::Classic;
                let r = if self.free.solid {
                    // (Its corners off the screen; as far up as the window is.)
                    let (over, g) = (self.shape.radius + 2.0, self.shape.gap);
                    Rect::new(r.x - over, r.y - g - over * (!self.shape.top) as u8 as f32, r.w + 2.0 * over, r.h + 2.0 * g + over)
                } else if classic {
                    Rect::new(r.x - 10.0, r.y, r.w + 20.0, r.h)
                } else {
                    *r
                };
                let r = self.turn(r);
                let rad = self.shape.radius.min(r.h / 2.0).min(r.w / 2.0);
                let Some(geo) = g.round_geometry(r, rad) else { continue };
                if self.shape.style == Style::Bare && !self.free.solid {
                    g.fill_geometry(&geo, col::NOTCH.with_a(0.30));
                    continue;
                }
                let behind = self.backdrop.clone().filter(|_| theme.glass).map(|b| (b, self.turn(Rect::new(0.0, 0.0, self.w, self.h))));
                draw_shape(&mut g, &geo, r, &theme, self.glass_light, self.shape.opacity, behind);
            }
            if let Some(m) = self.corner().filter(|_| !self.free.solid) {
                g.fill_rect(self.turn(m), hex(0x000000).with_a(0.012));
                let m = self.corner_mark(m);
                g.fill_rr_raw(self.turn(Rect::new(m.x, m.y + away, m.w, m.h)), 2.5, col::NOTCH.with_a(self.shape.opacity.max(0.5)));
            }
            g.push_layer(None, self.shown().powi(2));
            self.draw_content(&mut g, t);
            g.pop_layer();
        }
        let at = self.origin();
        g.end_and_present(self.hwnd, at.0, at.1);
        self.gfx = Some(g);
    }

    /// A pop-up (or the windows grown out of one), by the compositor.
    pub fn render_bubble_live(&mut self, sub: bool, theme: Theme, t: f64) {
        let taken = if sub { self.sub_b.take() } else { self.pop_b.take() };
        let Some(mut b) = taken else { return };
        if !b.active() {
            b.hide();
        } else {
            if b.stage.is_none() {
                b.stage = comp::Stage::new();
            }
            if let Err(e) = self.paint_bubble(&mut b, sub, theme, t) {
                crate::dbg_log(&format!("pop-up: {e}"));
                b.hide();
                b.stage = None;
            }
        }
        if sub {
            self.sub_b = Some(b);
        } else {
            self.pop_b = Some(b);
        }
    }

    fn paint_bubble(&mut self, b: &mut bubble::Bubble, sub: bool, theme: Theme, t: f64) -> windows::core::Result<()> {
        let k = self.scale;
        let g = b.last;
        let up = g.float != Some(false);
        let side = self.shape.side;
        let r = self.turn(Rect::new(g.cx - g.w / 2.0, if up { g.base - g.h } else { g.base }, g.w, g.h));
        let at = self.origin();
        let px = RECT {
            left: at.0 + (r.x * k).round() as i32,
            top: at.1 + (r.y * k).round() as i32,
            right: at.0 + (r.x * k).round() as i32 + (r.w * k).round() as i32,
            bottom: at.1 + (r.y * k).round() as i32 + (r.h * k).round() as i32,
        };
        let open = b.goal.is_some();
        // On the whole screen (it costs nothing: only the shapes are kept).
        let on_stage = |x: i32, y: i32| ((x - self.mon.left) as f32, (y - self.mon.top) as f32);
        let (sx, sy) = on_stage(px.left, px.top);
        if open {
            let (w, h) = (px.right - px.left, px.bottom - px.top);
            b.gfx.resize(w, h)?;
            b.origin = (r.x, r.y);
            b.gfx.theme = theme;
            b.gfx.begin(k);
            let mut hits = Vec::new();
            let mouse = self.turn_pt(self.mouse);
            let mouse = (mouse.0 - r.x, mouse.1 - r.y);
            let whole = Rect::new(0.0, 0.0, r.w, r.h);
            {
                let mut ui = Ui { g: &mut b.gfx, hits: &mut hits, module: 0, mouse, t };
                // The shape catches clicks (they don't fall through).
                ui.hit(whole, 0);
                self.thumb_slots.clear();
                if sub {
                    if let Some((app, _)) = self.sub_app.clone() {
                        items::draw_windows(self, &mut ui, &app, whole, items::SUB_IDS);
                    }
                } else if let Some(p) = self.popup {
                    items::draw_pop(self, &mut ui, p, whole);
                }
            }
            b.slots = std::mem::take(&mut self.thumb_slots);
            if b.gfx.end() {
                let pic = b.gfx.pixels();
                if let Some(s) = b.stage.as_mut() {
                    s.paint(w as u32, h as u32, &pic, (sx, sy))?;
                }
            }
            for mut h in hits {
                h.rect = self.turn(Rect::new(h.rect.x + r.x, h.rect.y + r.y, h.rect.w, h.rect.h));
                self.hits.push(h);
            }
            if b.caught != Some(px) {
                b.caught = Some(px);
                comp::catch_mouse(b.hwnd, px, &[(Rect::new(0.0, 0.0, w as f32, h as f32), POP_RAD * k)]);
            }
        }
        let look = comp::Look {
            radius: (POP_RAD * k).round(),
            fill: theme.bg,
            glass: theme.glass,
            light: self.glass_light,
            bare: false,
            shadow: true,
            line: 0,
            scale: k,
        };
        let goal = comp::Goal {
            key: 0,
            x: sx,
            w: (px.right - px.left) as f32,
            h: (px.bottom - px.top) as f32,
            base: if up { sy + (px.bottom - px.top) as f32 } else { sy },
            up: if up { 1.0 } else { 0.0 },
            from: ((g.from_w * k).round(), 0.0),
            closing: !open,
            ..Default::default()
        };
        // Out of the bar sideways: the side toward it stays put.
        let goal = if side {
            comp::Goal { base: sy + goal.h / 2.0, up: 0.5, hold: if up { 1.0 } else { -1.0 }, from: (0.0, goal.from.0), ..goal }
        } else {
            goal
        };
        let still = self.reduce_motion();
        let (mon, above) = (self.mon, b.hwnd);
        unsafe {
            let _ = ShowWindow(b.hwnd, if open { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if !b.visible {
                let _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
        let first = !b.visible;
        b.visible = true;
        if let Some(s) = b.stage.as_mut() {
            if first {
                s.place(mon, above);
            }
            s.go(look, &[goal], &bubble::SPRINGS, still)?;
            s.show(true);
        }
        Ok(())
    }

    /// Live previews go in once their pop-up has grown.
    pub fn follow(&mut self) {
        if !self.live() || crate::demo() {
            return;
        }
        for sub in [false, true] {
            let taken = if sub { self.sub_b.take() } else { self.pop_b.take() };
            let Some(mut b) = taken else { continue };
            if !b.slots.is_empty() || !b.thumbs.is_empty() {
                let alpha = b.content_alpha();
                if alpha > 0.9 {
                    let slots = std::mem::take(&mut b.slots);
                    self.sync_thumbs(&mut b, &slots, alpha);
                    b.slots = slots;
                } else {
                    b.clear_thumbs();
                }
            }
            if sub {
                self.sub_b = Some(b);
            } else {
                self.pop_b = Some(b);
            }
        }
    }

    /// Is it bright behind the bar (dark text on light glass)? The glass
    /// itself is live and needs no picture: only a look, when something past
    /// the bar changed, every two seconds at most.
    pub fn look_behind(&mut self, theme: &Theme) {
        let now = Instant::now();
        if !theme.glass || self.shown() < 0.5 || now < self.next_probe {
            return;
        }
        self.next_probe = now + Duration::from_millis(2000.max(crate::glass_ms() as u64));
        let strip = self.strip();
        let p = glass::probe(&[self.past(strip)]);
        if p == self.probe {
            return;
        }
        self.probe = p;
        let Some(hwnd) = self.free.stage.as_ref().map(|s| s.hwnd) else { return };
        let Some((_, _, _, lum)) = glass::capture_behind(hwnd, strip) else { return };
        let light = if lum > 0.62 { true } else if lum < 0.5 { false } else { self.glass_light };
        if light != self.glass_light {
            self.glass_light = light;
            self.dirty = true;
            sample_faces(self);
            if self.is_main() {
                crate::want_faces(light, self.scale);
            }
        }
    }

    /// How long until painting's memory can go (ms), if there's any.
    pub fn trim_in(&self) -> Option<u32> {
        let at = self.free.painted.filter(|_| self.live() && !self.over.inside && self.popup.is_none())?;
        Some(TRIM_MS.saturating_sub(at.elapsed().as_millis()) as u32)
    }

    pub fn trim_drawing(&mut self) {
        if self.trim_in() != Some(0) {
            return;
        }
        self.free.painted = None;
        self.new_gfx(1, 1);
        if let Some(s) = self.free.stage.as_ref() {
            s.trim();
        }
    }
}

// ------------------------------------------------------------ trying it out

/// `--beside`: the real bar next to Windows' own taskbar, for checking the
/// styles. Windows' taskbar isn't touched, no strip of the screen or tray
/// icon is taken, no key is registered and the notch isn't told anything.
/// Only with a data folder of its own (NOOKLY_DATA_DIR). With it:
/// `--sample <dir>` the made-up apps and the faces from a docs render in
/// that folder, `--plain` drawn without the compositor, `--open <what>` a pop-up open (app0, group, tray...; `--after <ms>`), `--secs <n>` ends by itself.
pub fn beside_args(args: &[String]) -> bool {
    if std::env::var("NOOKLY_DATA_DIR").map_or(true, |d| d.trim().is_empty()) {
        return false;
    }
    use std::sync::atomic::Ordering::Relaxed;
    crate::BESIDE.store(true, Relaxed);
    comp::PLAIN.store(args.iter().any(|a| a == "--plain"), Relaxed);
    if let Some(d) = arg(args, "--sample") {
        crate::SAMPLE.store(true, Relaxed);
        let _ = FACES.set(d.into());
    }
    true
}

static FACES: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static OPEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Pop-ups opened by the flag stay open, wherever the mouse is.
pub fn held() -> bool {
    OPEN.get().is_some()
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

pub fn beside_start(args: &[String]) {
    if !crate::beside() {
        return;
    }
    // `--guarded`: with a guard that only writes down that it would act.
    if args.iter().any(|a| a == "--guarded") {
        crate::guard::start(true);
    }
    if let Some(s) = arg(args, "--secs").and_then(|s| s.parse::<u64>().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(s));
            crate::post_bar(WM_CLOSE);
        });
    }
    // `--walk`: a pretend mouse (ptr.rs).
    #[cfg(feature = "selftest")]
    use std::sync::atomic::Ordering::Relaxed;
    #[cfg(feature = "selftest")]
    if let Some(p) = arg(args, "--walk") {
        if let Some(ms) = arg(args, "--late").and_then(|v| v.parse().ok()) {
            crate::ptr::walk::LATE.store(ms, Relaxed);
        }
        crate::ptr::walk::start(p);
    }
    if let Some(o) = arg(args, "--open") {
        let _ = OPEN.set(o.to_string());
        unsafe {
            SetTimer(None, 0, arg(args, "--after").and_then(|s| s.parse().ok()).unwrap_or(1200), Some(open_one));
        }
    }
}

/// The pop-up asked for, over its tile. (`swap`: from one to another and
/// back all the time, to measure it moving.)
unsafe extern "system" fn open_one(_: HWND, _: u32, id: usize, _: u32) {
    let what = OPEN.get().map_or("", String::as_str);
    if what != "swap" && what != "hide" && what != "solid" {
        unsafe {
            let _ = KillTimer(None, id);
        }
    }
    crate::with_bar(|b| {
        let x = |b: &Bar, id: u32| b.hits.iter().find(|h| h.id == id).map_or(b.w / 2.0, |h| h.rect.cx());
        let p = match what {
            w if w.starts_with("app") => {
                let k = w[3..].parse::<usize>().unwrap_or(0);
                Pop::App(k, x(b, items::APP + k as u32))
            }
            "more" => Pop::Overflow(0, x(b, items::OVERFLOW)),
            "group" | "sub" => Pop::Group(0, x(b, items::GROUP)),
            "tray" => Pop::Tray(x(b, items::TRAY)),
            "menu" => {
                let at = x(b, items::APP);
                return crate::menu::open(b, Some(items::APP), at);
            }
            "widget" => {
                let Some(k) = b.placed.iter().position(|p| p.id == "weather") else { return };
                Pop::Widget(k, x(b, items::WIDGET + k as u32))
            }
            "swap" => {
                let k = if matches!(b.popup, Some(Pop::App(0, _))) { 4 } else { 0 };
                Pop::App(k, x(b, items::APP + k as u32))
            }
            // As if a window were maximized, and not, in turn.
            "solid" => return b.set_solid(!b.solid()),
            "breaks" => return b.move_breaks(true),
            "hide" => {
                b.fullscreen = !b.fullscreen;
                b.dirty = true;
                return;
            }
            _ => return,
        };
        b.set_pop(Some(p));
        if what == "sub" {
            if let Some(a) = (0..4).filter_map(|k| items::grid_app(b, items::POP_MEMBER + k)).find(|a| !a.windows.is_empty()) {
                let c = b.pop_content().map_or(0.0, |r| r.cx());
                b.open_sub(a, c);
            }
        }
    });
}

/// The bar's apps when trying it out.
pub fn try_out(b: &mut Bar) {
    if crate::sample() {
        crate::render::demo_apps(b);
    } else {
        let st = b.settings.clone();
        b.apps.scan(&st);
    }
}

/// The faces the docs render drew, for the made-up bar.
pub fn sample_faces(b: &mut Bar) {
    if let Some(dir) = FACES.get() {
        let theme = b.theme();
        b.faces.list = crate::render::faces(dir, &format!("{}{}", theme.key, if theme.glass && b.glass_light { "_light" } else { "" }));
        b.faces.forget_bitmaps();
        b.feed = std::fs::read_to_string(dir.join("bar_feed.txt")).map(|s| nookly_core::feed::decode(&s)).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use items::{Plan, Sec};

    #[test]
    fn a_shape_for_each_section_or_one() {
        let secs = vec![Sec { id: 0, x: 106.3, view: 80.0, content: 80.0 }, Sec { id: 3, x: 206.3, view: 300.0, content: 700.0 }];
        let p = Plan { slots: Vec::new(), of: Vec::new(), secs, blocks: Vec::new(), width: 420.0, small: Vec::new(), lines: Vec::new(), isles: Vec::new() };
        // On whole pixels, holding what the section shows, known by its place.
        let v = shapes(&p, 100.0, 6.0, Style::Islands, 1000.0, 1.25);
        assert_eq!(v.iter().map(|i| i.0).collect::<Vec<_>>(), [0, 3]);
        assert!(v.iter().all(|i| ((i.1 * 1.25).round() - i.1 * 1.25).abs() < 0.01 && ((i.2 * 1.25).round() - i.2 * 1.25).abs() < 0.01));
        assert!((v[1].1 - 200.3).abs() < 0.5 && (v[1].2 - 312.0).abs() < 0.5);
        assert_eq!(shapes(&p, 100.0, 0.0, Style::Floating, 1000.0, 1.0), [(0, 100.0, 420.0)]);
        assert_eq!(shapes(&p, 100.0, 0.0, Style::Classic, 1000.0, 1.0), [(0, 0.0, 1000.0)]);
    }

    #[test]
    fn halo_goes_around_not_over() {
        let mut px = vec![0u8; 9 * 9 * 4];
        px[(4 * 9 + 4) * 4..(4 * 9 + 4) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        comp::halo(&mut px, 9, 9, 1, hex(0x000000));
        assert_eq!(&px[(4 * 9 + 4) * 4..(4 * 9 + 4) * 4 + 4], [255, 255, 255, 255]);
        assert!(px[(4 * 9 + 5) * 4 + 3] > 0 && px[(4 * 9 + 5) * 4] == 0);
        assert_eq!(px[3], 0);
    }
}

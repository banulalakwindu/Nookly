//! A whole section carried to another place on the bar: an island by an
//! empty part of it, and in any style a section by any part of it while the
//! breaks are moved (the bar's menu > Move the section breaks). The others
//! move aside as it passes their middles; Esc puts it back. It changes the
//! same order as Settings > Taskbar > Sections.

use std::time::Instant;

use nookly_core::barcfg::{MAX_SECTIONS, Style};
use nookly_core::surfaces::COMMAND_MOVE_SECTION;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

use crate::{Bar, items, menu};

/// How far it's pulled before it comes along: by an empty part of an island
/// (so a click that slips doesn't), and while the breaks are moved.
const PULL: f32 = 14.0;
const PULL_EASY: f32 = 6.0;
/// The notch has the settings changed by then.
const WAIT: f32 = 1.5;

pub struct Carry {
    /// The section (its place in the settings).
    id: usize,
    start: (f32, f32),
    /// From its left to the mouse.
    grab: f32,
    active: bool,
    /// The sections that show, in the order they'd be in.
    order: Vec<usize>,
    /// Let go: it stays so until the settings are read again.
    left: Option<Instant>,
}

/// The order with `id` moved past every other whose middle its nearer end
/// passed: `at` where it's held now (from, to), `mids` the sections as they
/// show, in order.
fn passed(mids: &[(usize, f32)], id: usize, at: (f32, f32)) -> Vec<usize> {
    let mut v: Vec<usize> = mids.iter().map(|m| m.0).filter(|&k| k != id).collect();
    let own = mids.iter().position(|m| m.0 == id).unwrap_or(0);
    let to = mids.iter().enumerate().filter(|(i, m)| m.0 != id && m.1 < if *i < own { at.0 } else { at.1 }).count();
    v.insert(to, id);
    v
}

/// Where among all `n` sections (some with nothing to show) it goes, for
/// those that show to be in this order (barcfg::move_section's `to`).
fn place(n: usize, order: &[usize], id: usize) -> usize {
    let all: Vec<usize> = (0..n).filter(|&k| k != id).collect();
    let at = |k: usize| all.iter().position(|&x| x == k).unwrap_or(0);
    match order.iter().position(|&k| k == id) {
        Some(0) | None => order.get(1).map_or(0, |&k| at(k)),
        Some(i) => at(order[i - 1]) + 1,
    }
}

impl Bar {
    pub fn carrying(&self) -> bool {
        self.carry.as_ref().is_some_and(|c| c.active)
    }

    /// The one carried now (still held).
    pub fn carried(&self) -> Option<usize> {
        self.carry.as_ref().filter(|c| c.active && c.left.is_none()).map(|c| c.id)
    }

    /// The sections' order while one is carried.
    pub fn carry_order(&self) -> Option<&[usize]> {
        self.carry.as_ref().filter(|c| c.active).map(|c| &c.order[..])
    }

    /// A press on no button: on a section, it may be carried.
    pub fn start_carry(&mut self, x: f32, y: f32) {
        let easy = self.breaks.is_some();
        if self.carry.is_some() || !easy && self.shape.style != Style::Islands {
            return;
        }
        let Some(p) = self.plan.clone() else { return };
        // (An island's ends are its own too.)
        let (x0, pad) = (self.content().x, self.shape.pad(items::PAD));
        let Some(s) = p.secs.iter().find(|s| x >= x0 + s.x - pad && x < x0 + s.x + s.view + pad).filter(|_| p.secs.len() > 1) else { return };
        self.carry = Some(Carry { id: s.id, start: (x, y), grab: x - x0 - s.x, active: false, order: p.secs.iter().map(|s| s.id).collect(), left: None });
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    pub fn carry_move(&mut self) {
        let pull = if self.breaks.is_some() { PULL_EASY } else { PULL };
        let x = self.mouse.0;
        let Some(c) = self.carry.as_mut().filter(|c| !c.active && (x - c.start.0).abs() > pull) else { return };
        c.active = true;
        self.down = None;
        self.set_pop(None);
        self.end_peek();
        self.dirty = true;
        menu::listen(self.hwnd, true);
    }

    /// The mouse was let go: true when that was all it was for.
    pub fn end_carry(&mut self) -> bool {
        let Some(mut c) = self.carry.take_if(|c| c.left.is_none()) else { return false };
        unsafe {
            let _ = ReleaseCapture();
        }
        if !c.active {
            return false;
        }
        self.settle(c.id, c.grab);
        self.down = None;
        self.dirty = true;
        menu::listen(self.hwnd, self.breaks.is_some());
        let to = place(self.sections.list.len(), &c.order, c.id);
        if to != c.id {
            let what = c.id | to << 4;
            c.left = Some(Instant::now());
            self.carry = Some(c);
            self.ask(COMMAND_MOVE_SECTION, what);
        }
        true
    }

    /// Esc, or something took the mouse: it was never carried.
    pub fn cancel_carry(&mut self) -> bool {
        let Some(c) = self.carry.take_if(|c| c.left.is_none()) else { return false };
        if c.active {
            self.settle(c.id, c.grab);
            menu::listen(self.hwnd, self.breaks.is_some());
        }
        self.down = None;
        self.dirty = true;
        unsafe {
            let _ = ReleaseCapture();
        }
        c.active
    }

    /// From where it's held it glides to its place.
    fn settle(&mut self, id: usize, grab: f32) {
        self.slip[id] = self.held_off(id, grab);
    }

    fn held_off(&self, id: usize, grab: f32) -> f32 {
        let (Some(p), x0) = (self.plan.as_ref(), self.content().x) else { return 0.0 };
        let (Some(s), Some(a), Some(b)) = (p.secs.iter().find(|s| s.id == id), p.secs.first(), p.secs.last()) else { return 0.0 };
        (self.mouse.0 - grab - x0).clamp(a.x, (b.x + b.view - s.view).max(a.x)) - s.x
    }

    /// How far from its place a section shows now.
    pub fn off(&self, id: usize) -> f32 {
        match self.carry.as_ref().filter(|c| c.active && c.left.is_none() && c.id == id) {
            Some(c) => self.held_off(id, c.grab),
            // (Windows' compositor moves the islands itself.)
            None if self.live() && self.shape.split() => 0.0,
            None => self.slip[id],
        }
    }

    /// Before the bar is laid out: which it has passed.
    pub fn step_carry(&mut self) {
        if self.carry.as_ref().and_then(|c| c.left).is_some_and(|t| t.elapsed().as_secs_f32() > WAIT) {
            self.carry = None;
            self.dirty = true;
        }
        let Some(id) = self.carried() else { return };
        let Some(p) = self.plan.clone() else { return };
        let Some(s) = p.secs.iter().find(|s| s.id == id) else { return };
        let mids: Vec<(usize, f32)> = p.secs.iter().map(|s| (s.id, s.x + s.view / 2.0)).collect();
        let order = passed(&mids, id, (s.x + self.off(id), s.x + self.off(id) + s.view));
        if let Some(c) = self.carry.as_mut().filter(|c| c.order != order) {
            c.order = order;
            self.dirty = true;
        }
    }

    /// After it is: those that moved aside glide there. True while they do.
    pub fn step_slip(&mut self, was: Option<&items::Plan>, dt: f32) -> bool {
        if let (Some(was), Some(p), true) = (was, self.plan.clone(), self.carrying()) {
            for s in &p.secs {
                if let Some(o) = was.secs.iter().find(|o| o.id == s.id && o.x != s.x) {
                    self.slip[s.id] += o.x - s.x;
                }
            }
        }
        let still = self.reduce_motion();
        let mut moving = self.carrying();
        for v in self.slip.iter_mut().filter(|v| **v != 0.0) {
            *v = if still || v.abs() < 0.3 { 0.0 } else { *v * (1.0 - (dt * 14.0).min(1.0)) };
            self.dirty = true;
            moving = true;
        }
        moving
    }

    /// The settings were read again: what was carried has its new place, and
    /// all that's kept by section goes with it.
    pub fn carry_done(&mut self) {
        let Some(c) = self.carry.take_if(|c| c.left.is_some()) else { return };
        let n = self.sections.list.len();
        let to = place(n, &c.order, c.id);
        let mut all: Vec<usize> = (0..n).filter(|&k| k != c.id).collect();
        all.insert(to.min(all.len()), c.id);
        let (scroll, scroll_to, slip) = (self.scroll, self.scroll_to, self.slip);
        for (new, &old) in all.iter().enumerate().take(MAX_SECTIONS) {
            self.scroll[new] = scroll[old];
            self.scroll_to[new] = scroll_to[old];
            self.slip[new] = slip[old];
        }
        self.rekey(&|k| all.iter().position(|&o| o as u32 == k).map_or(k, |i| i as u32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nookly_core::barcfg;

    #[test]
    fn moves_past_middles() {
        let m = [(0, 50.0), (1, 200.0), (4, 400.0)];
        assert_eq!(passed(&m, 0, (20.0, 120.0)), [0, 1, 4]);
        assert_eq!(passed(&m, 0, (110.0, 210.0)), [1, 0, 4]);
        assert_eq!(passed(&m, 0, (800.0, 900.0)), [1, 4, 0]);
        assert_eq!(passed(&m, 4, (10.0, 210.0)), [4, 0, 1]);
        assert_eq!(passed(&m, 4, (290.0, 490.0)), [0, 1, 4]);
        // (One that just moved aside doesn't come back at once.)
        assert_eq!(passed(&[(1, 90.0), (0, 250.0)], 0, (110.0, 210.0)), [1, 0]);
    }

    /// Those that show end up in the order they were in on the bar, wherever
    /// the empty ones are.
    #[test]
    fn the_settings_agree() {
        let shown = [0usize, 2, 3, 5];
        for id in shown {
            for to in 0..shown.len() {
                let mut order: Vec<usize> = shown.iter().copied().filter(|&k| k != id).collect();
                order.insert(to, id);
                let mut st = nookly_core::store::Settings::load();
                st.extra.insert("bar_sections".into(), "%nA|%nB|%nC|%nD|%nE|%nF".into());
                barcfg::command(&mut st, COMMAND_MOVE_SECTION, id | place(6, &order, id) << 4, &[]);
                let now: Vec<String> = barcfg::sections(&st).secs.into_iter().map(|s| s.name).filter(|n| "ACDF".contains(n.as_str())).collect();
                let want: Vec<String> = order.iter().map(|&k| "ABCDEF"[k..k + 1].to_string()).collect();
                assert_eq!(now, want);
            }
        }
    }
}
